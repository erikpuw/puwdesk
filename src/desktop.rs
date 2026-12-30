use crate::input::Input;
use crate::renderer::Renderer;
use crate::speaker::Speaker;
use crate::{
    settings_window::SettingsWindow,
    tray::{Action, Tray},
};
use puwdesk::themes::{FRAME_RATE, Scene, ThemeId, Touch};
use puwdesk::{
    audio::{Cue, Heard},
    i18n::{Language, TextKey, text},
    settings::{PictureFit, Settings, Wallpaper, load_settings},
};
use puwdesk::{
    frame_clock::FrameClock,
    run_state::{
        RunInputs, WindowState, blocks_desktop, needs_live_renderer, notification_blocks_desktop,
        should_animate, stays_ready,
    },
};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};
use std::{
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering},
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{
            LibraryLoader::GetModuleHandleW,
            Power::*,
            RemoteDesktop::*,
            StationsAndDesktops::*,
            Threading::{
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, SetWaitableTimerEx,
                TIMER_ALL_ACCESS,
            },
        },
        UI::{
            Accessibility::*,
            Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture},
            WindowsAndMessaging::*,
        },
    },
    core::GUID,
};

const STATE_MESSAGE: u32 = WM_APP + 1;
const SHOW_SETTINGS: u32 = WM_APP + 5;
const TRAY_DISPATCH: u32 = WM_APP + 6;
const DISPLAY_GUID: GUID = GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);
const DIRTY_SCAN_INTERVAL: Duration = Duration::from_millis(80);
static CONTROLLER: AtomicIsize = AtomicIsize::new(0);
static DIRTY: AtomicBool = AtomicBool::new(true);
static LOCKED: AtomicBool = AtomicBool::new(false);
static DISPLAY_ACTIVE: AtomicBool = AtomicBool::new(true);
static REBUILD: AtomicBool = AtomicBool::new(false);
static DESKTOP_RECHECK: AtomicBool = AtomicBool::new(false);
static SHELL_RESTART: AtomicU32 = AtomicU32::new(0);

fn is_wallpaper_setting_change(w: usize, area: Option<&str>) -> bool {
    w == SPI_SETDESKWALLPAPER as usize
        || area.is_some_and(|s| {
            s.eq_ignore_ascii_case("Control Panel\\Desktop")
                || s.eq_ignore_ascii_case("WindowsThemeElement")
        })
}

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn arm_exit_watchdog(timeout: Duration) {
    let _ = std::thread::Builder::new()
        .name("puwdesk.exit".into())
        .stack_size(64 * 1024)
        .spawn(move || {
            std::thread::sleep(timeout);
            unsafe {
                use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
                TerminateProcess(GetCurrentProcess(), 0);
            }
        });
}

pub(crate) fn clear_ram() {
    unsafe {
        use windows_sys::Win32::System::{
            Memory::{GetProcessHeap, HeapCompact},
            Threading::{GetCurrentProcess, SetProcessWorkingSetSize},
        };
        windows::Win32::System::Com::CoFreeUnusedLibraries();
        HeapCompact(GetProcessHeap(), 0);
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

struct StillBitmap {
    handle: HBITMAP,
}
impl StillBitmap {
    fn from_bgra(width: u32, height: u32, bgra: &[u8]) -> Result<Self, String> {
        let expected = width as usize * height as usize * 4;
        if width == 0 || height == 0 || bgra.len() != expected {
            return Err("Invalid bitmap dimensions".into());
        }
        unsafe {
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = width as i32;
            info.bmiHeader.biHeight = -(height as i32);
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut std::ffi::c_void = null_mut();
            let handle =
                CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if handle.is_null() || bits.is_null() {
                if !handle.is_null() {
                    DeleteObject(handle);
                }
                return Err(format!("CreateDIBSection: {}", GetLastError()));
            }
            std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits.cast::<u8>(), expected);
            Ok(Self { handle })
        }
    }
}
impl Drop for StillBitmap {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.handle);
        }
    }
}

fn signal_state() {
    if !DIRTY.swap(true, Ordering::Relaxed) {
        unsafe {
            PostMessageW(
                CONTROLLER.load(Ordering::Relaxed) as HWND,
                STATE_MESSAGE,
                0,
                0,
            );
        }
    }
}

unsafe extern "system" fn event_callback(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if event == EVENT_OBJECT_LOCATIONCHANGE
        && !hwnd.is_null()
        && puwdesk::run_state::is_passive_overlay(
            unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32,
            unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32,
        )
    {
        return;
    }
    if event == EVENT_SYSTEM_FOREGROUND
        || event == EVENT_SYSTEM_MINIMIZESTART
        || event == EVENT_SYSTEM_MINIMIZEEND
        || (object == OBJID_WINDOW
            && matches!(
                event,
                EVENT_OBJECT_SHOW
                    | EVENT_OBJECT_HIDE
                    | EVENT_OBJECT_DESTROY
                    | EVENT_OBJECT_LOCATIONCHANGE
                    | EVENT_OBJECT_CLOAKED
                    | EVENT_OBJECT_UNCLOAKED
            ))
    {
        signal_state();
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg != 0 && msg == SHELL_RESTART.load(Ordering::Relaxed) {
        REBUILD.store(true, Ordering::Relaxed);
        signal_state();
    }
    match msg {
        crate::tray::CALLBACK => {
            // Shell callbacks can be sent synchronously and never appear in PeekMessage.
            unsafe {
                PostMessageW(hwnd, TRAY_DISPATCH, (l as u32 & 0xffff) as usize, 0);
            }
            0
        }
        crate::tray::MENU_COMMAND if matches!(Action::from_command(w), Some(Action::Exit)) => {
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        STATE_MESSAGE => {
            DIRTY.store(true, Ordering::Relaxed);
            0
        }
        WM_CLOSE => {
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        WM_ENDSESSION if w != 0 => {
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let bmp = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as HBITMAP;
            if !hdc.is_null() && !bmp.is_null() {
                let mem = CreateCompatibleDC(hdc);
                if !mem.is_null() {
                    let prev = SelectObject(mem, bmp);
                    let mut bm: BITMAP = std::mem::zeroed();
                    if GetObjectW(
                        bmp,
                        std::mem::size_of::<BITMAP>() as i32,
                        (&mut bm as *mut BITMAP).cast(),
                    ) > 0
                    {
                        BitBlt(hdc, 0, 0, bm.bmWidth, bm.bmHeight, mem, 0, 0, SRCCOPY);
                    }
                    SelectObject(mem, prev);
                    DeleteDC(mem);
                }
            }
            EndPaint(hwnd, &ps);
            0
        },
        WM_NCHITTEST if unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32 & WS_CHILD != 0 => {
            HTTRANSPARENT as LRESULT
        }
        WM_DISPLAYCHANGE => {
            REBUILD.store(true, Ordering::Relaxed);
            signal_state();
            0
        }
        WM_DPICHANGED => {
            REBUILD.store(true, Ordering::Relaxed);
            signal_state();
            0
        }
        WM_SETTINGCHANGE => {
            let area = if l != 0 {
                let mut len = 0usize;
                unsafe {
                    let ptr = l as *const u16;
                    while len < 128 && *ptr.add(len) != 0 {
                        len += 1;
                    }
                    Some(String::from_utf16_lossy(std::slice::from_raw_parts(
                        ptr, len,
                    )))
                }
            } else {
                None
            };
            if is_wallpaper_setting_change(w, area.as_deref()) {
                REBUILD.store(true, Ordering::Relaxed);
                DESKTOP_RECHECK.store(true, Ordering::Relaxed);
                signal_state();
            }
            0
        }
        WM_WTSSESSION_CHANGE => {
            if w == WTS_SESSION_LOCK as usize {
                LOCKED.store(true, Ordering::Relaxed);
            }
            if w == WTS_SESSION_UNLOCK as usize {
                LOCKED.store(false, Ordering::Relaxed);
            }
            signal_state();
            0
        }
        WM_POWERBROADCAST => {
            if w == PBT_APMSUSPEND as usize {
                DISPLAY_ACTIVE.store(false, Ordering::Relaxed);
            }
            if w == PBT_APMRESUMEAUTOMATIC as usize {
                REBUILD.store(true, Ordering::Relaxed);
                DISPLAY_ACTIVE.store(true, Ordering::Relaxed);
            }
            if w == PBT_POWERSETTINGCHANGE as usize && l != 0 {
                let setting = unsafe { &*(l as *const POWERBROADCAST_SETTING) };
                if (
                    setting.PowerSetting.data1,
                    setting.PowerSetting.data2,
                    setting.PowerSetting.data3,
                    setting.PowerSetting.data4,
                ) == (
                    DISPLAY_GUID.data1,
                    DISPLAY_GUID.data2,
                    DISPLAY_GUID.data3,
                    DISPLAY_GUID.data4,
                ) && setting.DataLength >= 4
                {
                    let state =
                        unsafe { std::ptr::read_unaligned(setting.Data.as_ptr() as *const u32) };
                    DISPLAY_ACTIVE.store(state != 0, Ordering::Relaxed);
                }
            }
            signal_state();
            1
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
}

struct Controller {
    hwnd: HWND,
    system_hook: HWINEVENTHOOK,
    object_hook: HWINEVENTHOOK,
    power: HPOWERNOTIFY,
}
impl Controller {
    unsafe fn new(instance: HINSTANCE) -> Result<Self, String> {
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                wide("PuwDesk.Controller").as_ptr(),
                wide("puwdesk").as_ptr(),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            )
        };
        if hwnd.is_null() {
            return Err(format!("Controller window: {}", unsafe { GetLastError() }));
        }
        unsafe {
            ChangeWindowMessageFilterEx(hwnd, SHOW_SETTINGS, MSGFLT_ALLOW, null_mut());
        }
        let mut controller = Self {
            hwnd,
            system_hook: null_mut(),
            object_hook: null_mut(),
            power: 0,
        };
        CONTROLLER.store(hwnd as isize, Ordering::Relaxed);
        SHELL_RESTART.store(
            unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) },
            Ordering::Relaxed,
        );
        controller.system_hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_MINIMIZEEND,
                null_mut(),
                Some(event_callback),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        controller.object_hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_DESTROY,
                EVENT_OBJECT_UNCLOAKED,
                null_mut(),
                Some(event_callback),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if controller.system_hook.is_null() || controller.object_hook.is_null() {
            return Err("Cannot monitor desktop window events".into());
        }
        if unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) } == 0 {
            return Err("Cannot monitor session lock".into());
        }
        controller.power = unsafe {
            RegisterPowerSettingNotification(hwnd, &DISPLAY_GUID, DEVICE_NOTIFY_WINDOW_HANDLE)
        };
        if controller.power == 0 {
            return Err("Cannot monitor display power".into());
        }
        let desk = unsafe { OpenInputDesktop(0, 0, DESKTOP_READOBJECTS) };
        let mut name = [0u16; 64];
        let mut needed = 0;
        let unlocked = !desk.is_null()
            && unsafe {
                GetUserObjectInformationW(
                    desk,
                    UOI_NAME,
                    name.as_mut_ptr().cast(),
                    std::mem::size_of_val(&name) as u32,
                    &mut needed,
                )
            } != 0
            && String::from_utf16_lossy(
                &name[..name.iter().position(|c| *c == 0).unwrap_or(name.len())],
            )
            .eq_ignore_ascii_case("Default");
        if !desk.is_null() {
            unsafe {
                CloseDesktop(desk);
            }
        }
        LOCKED.store(!unlocked, Ordering::Relaxed);
        DIRTY.store(true, Ordering::Relaxed);
        Ok(controller)
    }
}
impl Drop for Controller {
    fn drop(&mut self) {
        unsafe {
            CONTROLLER.store(0, Ordering::Relaxed);
            if !self.system_hook.is_null() {
                UnhookWinEvent(self.system_hook);
            }
            if !self.object_hook.is_null() {
                UnhookWinEvent(self.object_hook);
            }
            if self.power != 0 {
                UnregisterPowerSettingNotification(self.power);
            }
            WTSUnRegisterSessionNotification(self.hwnd);
            DestroyWindow(self.hwnd);
        }
    }
}

#[derive(Clone, Copy)]
struct Screen {
    rect: RECT,
    work: RECT,
}
unsafe extern "system" fn collect_screen(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if unsafe { GetMonitorInfoW(monitor, &mut info) } != 0 {
        unsafe {
            (*(data as *mut Vec<Screen>)).push(Screen {
                rect: info.rcMonitor,
                work: info.rcWork,
            });
        }
    }
    1
}
/// Every screen has weather of its own, so only the main one is heard, along with whatever the user
/// touches on the others. It is asked first: screens that share one island share its sounds too.
fn heard(walls: &mut [Wall]) -> Heard {
    let main = walls
        .iter()
        .position(|w| (w.rect.left, w.rect.top) == (0, 0))
        .unwrap_or(0);
    let Some(wall) = walls.get_mut(main) else {
        return Heard::default();
    };
    let Some(scene) = wall.scene.as_mut() else {
        return Heard::default();
    };
    let mut all = scene.take_sounds();
    for (index, wall) in walls.iter_mut().enumerate() {
        if index != main
            && let Some(scene) = wall.scene.as_mut()
        {
            let mut heard = scene.take_sounds();
            heard.cues.retain(|cue| *cue != Cue::Thunder);
            all.cues.append(&mut heard.cues);
        }
    }
    all
}

fn screens() -> Result<Vec<Screen>, String> {
    let mut result = Vec::new();
    if unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(collect_screen),
            &mut result as *mut Vec<Screen> as LPARAM,
        )
    } == 0
        || result.is_empty()
    {
        return Err("No active display".into());
    }
    Ok(result)
}

struct WindowScan<'a> {
    screens: &'a [Screen],
    blocker: Option<String>,
}
unsafe extern "system" fn scan_window(hwnd: HWND, data: LPARAM) -> BOOL {
    let scan = unsafe { &mut *(data as *mut WindowScan<'_>) };
    if unsafe { IsWindowVisible(hwnd) } == 0 || unsafe { IsIconic(hwnd) } != 0 {
        return 1;
    }
    let mut name = [0u16; 128];
    let count = unsafe { GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32) };
    let class = String::from_utf16_lossy(&name[..count.max(0) as usize]);
    let shell = matches!(
        class.as_str(),
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "NotifyIconOverflowWindow"
            | "tooltips_class32"
            | "#32768"
    );
    let wallpaper = class == "PuwDesk.Wallpaper" || class == "PuwDesk.Controller";
    if shell || wallpaper {
        return 1;
    }
    let mut cloaked = 0u32;
    if unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            (&mut cloaked as *mut u32).cast(),
            4,
        )
    } < 0
    {
        return 1;
    }
    let mut r: RECT = unsafe { std::mem::zeroed() };
    if unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&mut r as *mut RECT).cast(),
            std::mem::size_of::<RECT>() as u32,
        )
    } < 0
        && unsafe { GetWindowRect(hwnd, &mut r) } == 0
    {
        return 1;
    }
    let intersects = scan.screens.iter().any(|s| {
        r.left < s.rect.right
            && r.right > s.rect.left
            && r.top < s.rect.bottom
            && r.bottom > s.rect.top
    });
    let blocked = blocks_desktop(WindowState {
        visible: true,
        minimized: false,
        cloaked: cloaked != 0,
        shell,
        wallpaper,
        intersects_display: intersects,
        covers_display: scan.screens.iter().any(|s| {
            let win = [r.left, r.top, r.right, r.bottom];
            puwdesk::run_state::covers_rect(
                win,
                [s.rect.left, s.rect.top, s.rect.right, s.rect.bottom],
            ) || puwdesk::run_state::covers_rect(
                win,
                [s.work.left, s.work.top, s.work.right, s.work.bottom],
            )
        }),
        style: unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32,
        extended_style: unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32,
    });
    if blocked {
        scan.blocker = Some(format!(
            "{class} style={:#x} ex={:#x}",
            unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) },
            unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) }
        ));
    }
    if blocked { 0 } else { 1 }
}
fn visible_app(screens: &[Screen]) -> Option<String> {
    let mut state = 0i32;
    if unsafe { windows_sys::Win32::UI::Shell::SHQueryUserNotificationState(&mut state) } >= 0
        && notification_blocks_desktop(state)
    {
        return Some(format!("notification-state({state})"));
    }
    let mut scan = WindowScan {
        screens,
        blocker: None,
    };
    unsafe {
        EnumWindows(
            Some(scan_window),
            &mut scan as *mut WindowScan<'_> as LPARAM,
        );
    }
    scan.blocker
}

pub fn diagnose() -> Result<(), String> {
    eprintln!("Desktop blocker: {:?}", visible_app(&screens()?));
    Ok(())
}

struct Wall {
    renderer: Option<Renderer>,
    still: Option<StillBitmap>,
    /// The theme `still` was taken from when the wallpaper last paused.
    still_of: Option<ThemeId>,
    shown_image: Option<(PathBuf, PictureFit, u32, u32)>,
    hwnd: HWND,
    rect: RECT,
    scene: Option<Scene>,
}
impl Wall {
    /// Where the screen point `at` is on this wall.
    fn touch(&self, mut at: POINT) -> Touch {
        unsafe { ScreenToClient(self.hwnd, &mut at) };
        let side = |from: i32, to: i32| (to - from).max(1) as u32;
        Touch {
            size: [
                side(self.rect.left, self.rect.right),
                side(self.rect.top, self.rect.bottom),
            ],
            at: [at.x as f32, at.y as f32],
        }
    }
    /// Matches the renderer to the window's client area, and returns that area.
    fn fit(&mut self) -> Result<RECT, String> {
        unsafe {
            let mut rect: RECT = std::mem::zeroed();
            GetClientRect(self.hwnd, &mut rect);
            if (rect.right - rect.left, rect.bottom - rect.top)
                != (
                    self.rect.right - self.rect.left,
                    self.rect.bottom - self.rect.top,
                )
                && rect.right > 0
                && rect.bottom > 0
            {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer
                        .resize(rect.right as u32, rect.bottom as u32)
                        .map_err(|e| e.to_string())?;
                }
                self.rect.right = self.rect.left + rect.right;
                self.rect.bottom = self.rect.top + rect.bottom;
            }
            Ok(rect)
        }
    }
    fn set_still(&mut self, bmp: Option<StillBitmap>) {
        unsafe {
            let raw = bmp.as_ref().map_or(0, |b| b.handle as isize);
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, raw);
            self.still = bmp;
            if self.still.is_some() {
                InvalidateRect(self.hwnd, null(), 0);
                UpdateWindow(self.hwnd);
            }
        }
    }
}
impl Drop for Wall {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.hwnd) != 0 {
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            }
        }
        self.renderer.take();
        self.still.take();
        if unsafe { IsWindow(self.hwnd) } != 0 {
            unsafe {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

fn window_class(hwnd: HWND) -> String {
    let mut name = [0u16; 64];
    let count = unsafe { GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32) };
    String::from_utf16_lossy(&name[..count.max(0) as usize])
}

unsafe extern "system" fn find_worker(hwnd: HWND, result: LPARAM) -> BOOL {
    let class = window_class(hwnd);
    if class != "Progman" && class != "WorkerW" {
        return 1;
    }
    if !unsafe { FindWindowExW(hwnd, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null()) }
        .is_null()
    {
        let worker = unsafe { FindWindowExW(null_mut(), hwnd, wide("WorkerW").as_ptr(), null()) };
        if !worker.is_null() && unsafe { IsWindowVisible(worker) } != 0 {
            unsafe {
                *(result as *mut HWND) = worker;
            }
            return 0;
        }
    }
    1
}

fn desktop_parent() -> Result<(HWND, HWND), String> {
    unsafe {
        let progman = FindWindowW(wide("Progman").as_ptr(), null());
        if progman.is_null() {
            return Err("Explorer desktop not found".into());
        }
        let icons = FindWindowExW(
            progman,
            null_mut(),
            wide("SHELLDLL_DefView").as_ptr(),
            null(),
        );
        let child_worker = FindWindowExW(progman, null_mut(), wide("WorkerW").as_ptr(), null());
        if !icons.is_null() && !child_worker.is_null() {
            return Ok((progman, icons));
        }
        let mut result = 0usize;
        SendMessageTimeoutW(progman, 0x052c, 0, 0, SMTO_ABORTIFHUNG, 1000, &mut result);
        let mut worker: HWND = null_mut();
        EnumWindows(Some(find_worker), &mut worker as *mut HWND as LPARAM);
        if !worker.is_null() {
            return Ok((worker, HWND_BOTTOM));
        }
        if !icons.is_null() {
            return Ok((progman, icons));
        }
        Err("Compatible desktop host not found".into())
    }
}

enum WallHealth {
    Attached,
    NeedsReorder(HWND),
    Detached,
}

fn walls_health(walls: &[Wall], preview: bool) -> WallHealth {
    unsafe {
        if walls.iter().any(|w| IsWindow(w.hwnd) == 0) {
            return WallHealth::Detached;
        }
        if preview || walls.is_empty() {
            return WallHealth::Attached;
        }
        let progman = FindWindowW(wide("Progman").as_ptr(), null());
        if progman.is_null() {
            return WallHealth::Detached;
        }
        let icons = FindWindowExW(
            progman,
            null_mut(),
            wide("SHELLDLL_DefView").as_ptr(),
            null(),
        );
        let child_worker = FindWindowExW(progman, null_mut(), wide("WorkerW").as_ptr(), null());
        if !icons.is_null() && !child_worker.is_null() {
            if !walls.iter().all(|w| GetParent(w.hwnd) == progman) {
                return WallHealth::Detached;
            }
            let mut remaining = walls.len();
            let mut cursor = GetWindow(icons, GW_HWNDNEXT);
            while !cursor.is_null() {
                if walls.iter().any(|w| w.hwnd == cursor) {
                    remaining = remaining.saturating_sub(1);
                    if remaining == 0 {
                        return WallHealth::Attached;
                    }
                } else if window_class(cursor) == "WorkerW" {
                    return WallHealth::NeedsReorder(icons);
                }
                cursor = GetWindow(cursor, GW_HWNDNEXT);
            }
            return WallHealth::NeedsReorder(icons);
        }
        let mut worker: HWND = null_mut();
        EnumWindows(Some(find_worker), &mut worker as *mut HWND as LPARAM);
        if !worker.is_null() && walls.iter().all(|w| GetParent(w.hwnd) == worker) {
            WallHealth::Attached
        } else {
            WallHealth::Detached
        }
    }
}

fn create_walls(
    instance: HINSTANCE,
    preview: bool,
    screens: &[Screen],
    theme: Option<ThemeId>,
    progress: &Path,
) -> Result<Vec<Wall>, String> {
    unsafe {
        let (parent, after) = if preview {
            (null_mut(), HWND_TOP)
        } else {
            desktop_parent()?
        };
        let bounds = if preview {
            let rect = RECT {
                left: 60,
                top: 60,
                right: 1160,
                bottom: 680,
            };
            vec![Screen { rect, work: rect }]
        } else {
            screens.to_vec()
        };
        let mut walls: Vec<Wall> = Vec::new();
        let mut base_scene: Option<Scene> = None;
        for screen in bounds {
            let r = screen.rect;
            let mut point = POINT {
                x: r.left,
                y: r.top,
            };
            if !preview {
                MapWindowPoints(null_mut(), parent, &mut point, 1);
            }
            let hwnd = CreateWindowExW(
                if preview {
                    0
                } else {
                    WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_LAYERED
                },
                wide(if preview {
                    "PuwDesk.Preview"
                } else {
                    "PuwDesk.Wallpaper"
                })
                .as_ptr(),
                wide("puwdesk").as_ptr(),
                if preview {
                    WS_OVERLAPPEDWINDOW | WS_VISIBLE
                } else {
                    WS_CHILD | WS_VISIBLE
                },
                point.x,
                point.y,
                r.right - r.left,
                r.bottom - r.top,
                parent,
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                return Err(format!("Wallpaper window: {}", GetLastError()));
            }
            let scene = theme.map(|id| match &base_scene {
                Some(first) => first.beside(),
                None => {
                    let first = Scene::new(id, progress);
                    base_scene = Some(first.clone());
                    first
                }
            });
            let wall = Wall {
                renderer: None,
                still: None,
                still_of: None,
                shown_image: None,
                hwnd,
                rect: r,
                scene,
            };
            if !preview {
                SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
            }
            if !preview {
                SetWindowPos(
                    hwnd,
                    after,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
            walls.push(wall);
        }
        Ok(walls)
    }
}

struct SingleInstance(HANDLE);
impl Drop for SingleInstance {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn signal_existing_instance() {
    unsafe {
        let hwnd = FindWindowW(wide("PuwDesk.Controller").as_ptr(), null());
        if !hwnd.is_null() {
            PostMessageW(hwnd, SHOW_SETTINGS, 0, 0);
        }
    }
}
fn singleton() -> Result<Option<SingleInstance>, String> {
    unsafe {
        let handle = windows_sys::Win32::System::Threading::CreateMutexW(
            null(),
            0,
            wide("Local\\PuwDesk.singleton").as_ptr(),
        );
        if handle.is_null() {
            let err = GetLastError();
            if err == ERROR_ACCESS_DENIED {
                // An elevated instance in the same session owns the mutex.
                signal_existing_instance();
                return Ok(None);
            }
            return Err(format!("Single-instance guard: {err}"));
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(handle);
            signal_existing_instance();
            return Ok(None);
        }
        Ok(Some(SingleInstance(handle)))
    }
}

struct FrameTimer(HANDLE);
impl FrameTimer {
    fn new() -> Result<Self, String> {
        unsafe {
            let mut handle = CreateWaitableTimerExW(
                null(),
                null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            );
            if handle.is_null() {
                handle = CreateWaitableTimerExW(null(), null(), 0, TIMER_ALL_ACCESS);
            }
            if handle.is_null() {
                return Err(format!("Frame timer: {}", GetLastError()));
            }
            Ok(Self(handle))
        }
    }
    fn wait(&self, duration: Option<Duration>) -> Result<(), String> {
        unsafe {
            let result = if let Some(duration) = duration {
                if duration.is_zero() {
                    return Ok(());
                }
                let due = -(duration.as_nanos().div_ceil(100).clamp(1, i64::MAX as u128) as i64);
                if SetWaitableTimerEx(self.0, &due, 0, None, null(), null(), 0) == 0 {
                    return Err(format!("Arm frame timer: {}", GetLastError()));
                }
                MsgWaitForMultipleObjectsEx(1, &self.0, u32::MAX, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
            } else {
                MsgWaitForMultipleObjectsEx(0, null(), u32::MAX, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
            };
            if result == WAIT_FAILED {
                return Err(format!("Wait for frame: {}", GetLastError()));
            }
        }
        Ok(())
    }
}
impl Drop for FrameTimer {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

pub fn run(preview: bool, seconds: Option<u64>, show_settings: bool) -> Result<(), String> {
    unsafe {
        let _single = if preview {
            None
        } else {
            match singleton()? {
                Some(guard) => Some(guard),
                None => return Ok(()),
            }
        };
        let instance = GetModuleHandleW(null());
        for name in ["PuwDesk.Controller", "PuwDesk.Wallpaper", "PuwDesk.Preview"] {
            let class = wide(name);
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                hIcon: LoadIconW(instance, 101usize as *const u16),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..std::mem::zeroed()
            };
            if RegisterClassW(&wc) == 0 {
                return Err(format!("RegisterClassW: {}", GetLastError()));
            }
        }
        let controller = Controller::new(instance)?;
        let input = Input::new(controller.hwnd)?;
        let config_path =
            PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is unavailable")?)
                .join("PuwDesk/settings.json");
        let first_run = !config_path.exists();
        let settings = Rc::new(RefCell::new(match load_settings(&config_path) {
            Ok(_) if first_run => {
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                Settings::first_run(exe.parent().ok_or("Cannot locate the puwdesk folder")?)
            }
            Ok(s) => s,
            Err(e) => {
                let message = format!(
                    "{}\n\n{}\n{e}",
                    text(TextKey::LoadFailed, Language::Vi),
                    config_path.display()
                );
                MessageBoxW(
                    null_mut(),
                    wide(&message).as_ptr(),
                    wide(text(TextKey::Error, Language::Vi)).as_ptr(),
                    MB_OK | MB_ICONERROR,
                );
                Settings::default()
            }
        }));
        let mut tray = Tray::new(controller.hwnd)?;
        let mut ui: Option<SettingsWindow> = None;
        let mut open_settings = show_settings || (!preview && seconds.is_none() && first_run);
        let mut displays = screens()?;
        let progress = config_path.parent().unwrap_or(Path::new("")).to_owned();
        let theme = settings.borrow().wallpaper.theme_id();
        // Only construct a theme scene when a theme wallpaper is selected.
        let mut walls = create_walls(instance, preview, &displays, theme, &progress)?;
        let mut speaker = Speaker::default();
        let start = Instant::now();
        let mut clock = FrameClock::new(start);
        let frame_timer = FrameTimer::new()?;
        let mut running = false;
        let mut ready = false;
        let mut previous_running = None;
        let mut previous_blocker: Option<String> = None;
        let mut total_frames = 0u64;
        let mut theme_error_shown: Option<ThemeId> = None;
        let mut video_resume_time: Option<f64> = None;
        let mut last_video_path: Option<PathBuf> = None;
        let mut recheck_at: Option<Instant> = None;
        let mut last_state_scan: Option<Instant> = None;
        let mut deferred_scan_at: Option<Instant> = None;
        'main: loop {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    break 'main;
                }
                if msg.hwnd == controller.hwnd && msg.message == SHOW_SETTINGS {
                    open_settings = true;
                    continue;
                }
                if msg.hwnd == controller.hwnd && msg.message == TRAY_DISPATCH {
                    match puwdesk::tray_event::decode(msg.wParam as isize) {
                        Some(puwdesk::tray_event::TrayEvent::Settings) => open_settings = true,
                        Some(puwdesk::tray_event::TrayEvent::Menu) => {
                            if let Err(error) = tray.menu(settings.borrow().language) {
                                eprintln!("Tray menu: {error}");
                            }
                        }
                        None => {}
                    }
                    continue;
                }
                if msg.hwnd == controller.hwnd && msg.message == crate::tray::MENU_COMMAND {
                    match Action::from_command(msg.wParam) {
                        Some(Action::Settings) => open_settings = true,
                        Some(Action::Exit) => PostQuitMessage(0),
                        None => {}
                    }
                    continue;
                }
                if let Some(window) = &ui
                    && IsDialogMessageW(window.hwnd, &msg) != 0
                {
                    continue;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if ui.as_ref().is_some_and(|window| IsWindow(window.hwnd) == 0) {
                ui.take();
                DIRTY.store(true, Ordering::Relaxed);
                clear_ram();
            }
            if open_settings {
                if let Some(window) = &ui {
                    window.show();
                } else {
                    ui = Some(SettingsWindow::new(
                        settings.clone(),
                        config_path.clone(),
                        controller.hwnd,
                    )?);
                }
                open_settings = false;
                DIRTY.store(true, Ordering::Relaxed);
            }
            if seconds.is_some_and(|s| start.elapsed() >= Duration::from_secs(s)) {
                break 'main;
            }
            if DESKTOP_RECHECK.swap(false, Ordering::Relaxed) {
                recheck_at = Some(Instant::now() + Duration::from_millis(350));
            }
            if recheck_at.is_some_and(|at| Instant::now() >= at) {
                recheck_at = None;
                DIRTY.store(true, Ordering::Relaxed);
            }
            if deferred_scan_at.is_some_and(|at| Instant::now() >= at) {
                deferred_scan_at = None;
                DIRTY.store(true, Ordering::Relaxed);
            }
            let health = if !walls.is_empty() && DIRTY.load(Ordering::Relaxed) {
                walls_health(&walls, preview)
            } else {
                WallHealth::Attached
            };
            if let WallHealth::NeedsReorder(icons) = health {
                for wall in &walls {
                    SetWindowPos(
                        wall.hwnd,
                        icons,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
            let rebuilt = REBUILD.swap(false, Ordering::Relaxed)
                || matches!(health, WallHealth::Detached)
                || (walls.is_empty() && DIRTY.load(Ordering::Relaxed));
            if rebuilt {
                let retained: Vec<_> = walls
                    .iter()
                    .filter_map(|w| {
                        w.scene
                            .as_ref()
                            .map(|scene| ((w.rect.left, w.rect.top), scene.clone()))
                    })
                    .collect();
                walls.clear();
                if let Ok(current) = screens() {
                    displays = current;
                }
                let active_theme = settings.borrow().wallpaper.theme_id();
                match create_walls(instance, preview, &displays, active_theme, &progress) {
                    Ok(mut created) => {
                        for wall in &mut created {
                            if let Some((_, scene)) = retained
                                .iter()
                                .find(|(origin, _)| *origin == (wall.rect.left, wall.rect.top))
                                && Some(scene.theme()) == active_theme
                            {
                                wall.scene = Some(scene.clone());
                            }
                        }
                        walls = created;
                    }
                    Err(e) => eprintln!("Desktop unavailable; waiting for shell events: {e}"),
                }
                if let Err(e) = tray.readd() {
                    eprintln!("Tray restore pending: {e}");
                }
                DIRTY.store(true, Ordering::Relaxed);
            }
            if DIRTY.swap(false, Ordering::Relaxed) {
                let now = Instant::now();
                let due = rebuilt
                    || walls.is_empty()
                    || last_state_scan.is_none_or(|last| {
                        now.saturating_duration_since(last) >= DIRTY_SCAN_INTERVAL
                    });
                if due {
                    last_state_scan = Some(now);
                    deferred_scan_at = None;
                    let blocker = if preview {
                        None
                    } else {
                        visible_app(&displays)
                    };
                    if blocker != previous_blocker {
                        eprintln!("Desktop blocker: {}", blocker.as_deref().unwrap_or("none"));
                        previous_blocker = blocker.clone();
                    }
                    let inputs = RunInputs {
                        visible_app: blocker.is_some(),
                        session_locked: LOCKED.load(Ordering::Relaxed),
                        display_active: DISPLAY_ACTIVE.load(Ordering::Relaxed),
                    };
                    running = !walls.is_empty() && should_animate(inputs);
                    ready = stays_ready(inputs);
                } else if let Some(last) = last_state_scan {
                    deferred_scan_at = Some(last + DIRTY_SCAN_INTERVAL);
                }
            }
            if previous_running != Some(running) {
                eprintln!(
                    "Animation: {}",
                    if running {
                        "running"
                    } else {
                        "paused (application, session or display)"
                    }
                );
                previous_running = Some(running);
                if ready {
                    clear_ram();
                }
            }
            let current_settings = settings.borrow().clone();
            let theme = current_settings.wallpaper.theme_id();
            let current_theme = walls
                .iter()
                .find_map(|w| w.scene.as_ref().map(Scene::theme));
            let needs_scene_sync = current_theme != theme
                || (theme.is_some() && walls.iter().any(|w| w.scene.is_none()));
            if needs_scene_sync {
                for wall in &mut walls {
                    if let Some(scene) = wall.scene.as_mut() {
                        scene.pause();
                        scene.cancel_drag();
                    }
                    if GetCapture() == wall.hwnd {
                        ReleaseCapture();
                    }
                    wall.scene = None;
                }
                if let Some(new_theme) = theme {
                    let mut base_scene: Option<Scene> = None;
                    for wall in &mut walls {
                        wall.scene = Some(match &base_scene {
                            Some(first) => first.beside(),
                            None => {
                                let first = Scene::new(new_theme, &progress);
                                base_scene = Some(first.clone());
                                first
                            }
                        });
                    }
                } else if current_theme.is_some() {
                    clear_ram();
                }
            }
            clock.set_rate(theme.map_or(60, |_| FRAME_RATE));
            let mut file_error = None;
            if let Wallpaper::Video { path } = &current_settings.wallpaper {
                if last_video_path.as_deref() != Some(path.as_path()) {
                    video_resume_time = None;
                    last_video_path = Some(path.clone());
                }
            } else {
                video_resume_time = None;
                last_video_path = None;
            }
            let still = matches!(current_settings.wallpaper, Wallpaper::Image { .. });
            let live = needs_live_renderer(running, still);
            if !still {
                let mut cleared = false;
                for wall in &mut walls {
                    if wall.shown_image.is_some()
                        || (wall.still_of.is_some() && wall.still_of != theme)
                    {
                        wall.set_still(None);
                        wall.still_of = None;
                        wall.shown_image = None;
                        cleared = true;
                    }
                }
                if cleared {
                    clear_ram();
                }
            }
            if still {
                let mut cleared = false;
                if walls.iter().any(|w| w.renderer.is_some()) {
                    for wall in &mut walls {
                        wall.renderer = None;
                    }
                    input.release_uia();
                    cleared = true;
                }
                if let Wallpaper::Image { path } = &current_settings.wallpaper {
                    for wall in &mut walls {
                        let client = wall.fit()?;
                        let w = client.right.max(1) as u32;
                        let h = client.bottom.max(1) as u32;
                        let desired = Some((path.clone(), current_settings.picture_fit, w, h));
                        if wall.shown_image != desired {
                            // Release the previous bitmap before decoding the next picture.
                            wall.set_still(None);
                            wall.still_of = None;
                            wall.shown_image = None;
                            match crate::picture::load(path, w, h, current_settings.picture_fit) {
                                Ok(pixels) => {
                                    let bmp = StillBitmap::from_bgra(w, h, &pixels)?;
                                    drop(pixels);
                                    wall.set_still(Some(bmp));
                                    wall.still_of = None;
                                    wall.shown_image = desired;
                                    cleared = true;
                                }
                                Err(error) => {
                                    file_error = Some(error.to_string());
                                    break;
                                }
                            }
                        }
                    }
                }
                if cleared && file_error.is_none() {
                    clear_ram();
                }
            } else if !live && ready {
                let mismatch = walls.iter().any(|w| {
                    w.renderer.as_ref().is_some_and(|r| {
                        !r.matches_wallpaper(
                            &current_settings.wallpaper,
                            current_settings.video_sound,
                        )
                    })
                });
                if mismatch {
                    for wall in &mut walls {
                        wall.renderer = None;
                    }
                    input.release_uia();
                    clear_ram();
                } else {
                    for wall in &walls {
                        if let Some(renderer) = &wall.renderer {
                            renderer.pause().map_err(|e| e.to_string())?;
                        }
                    }
                }
            } else if !live {
                if walls.iter().any(|w| w.renderer.is_some()) {
                    if matches!(current_settings.wallpaper, Wallpaper::Video { .. }) {
                        video_resume_time = walls
                            .iter()
                            .find_map(|w| w.renderer.as_ref().and_then(Renderer::video_position))
                            .or(video_resume_time);
                    }
                    for wall in &mut walls {
                        if let Some(renderer) = &mut wall.renderer
                            && let Ok(Some((w, h, pixels))) =
                                renderer.capture_still(wall.scene.as_ref())
                            && let Ok(bmp) = StillBitmap::from_bgra(w, h, &pixels)
                        {
                            wall.set_still(Some(bmp));
                            wall.still_of = theme;
                        }
                    }
                    for wall in &mut walls {
                        wall.renderer = None;
                        wall.shown_image = None;
                    }
                    input.release_uia();
                    clear_ram();
                }
            } else {
                // A GPU that was reset while the wallpaper was paused is opened anew.
                if walls
                    .iter()
                    .any(|w| w.renderer.as_ref().is_some_and(Renderer::gpu_lost))
                {
                    for wall in &mut walls {
                        wall.renderer = None;
                    }
                    clear_ram();
                }
                if walls.iter().any(|w| {
                    w.renderer.as_ref().is_some_and(|r| {
                        !r.matches_wallpaper(
                            &current_settings.wallpaper,
                            current_settings.video_sound,
                        )
                    })
                }) {
                    video_resume_time = match &current_settings.wallpaper {
                        Wallpaper::Video { path } => walls
                            .iter()
                            .find_map(|w| {
                                w.renderer.as_ref().and_then(|r| {
                                    (r.video_path() == Some(path.as_path()))
                                        .then(|| r.video_position())
                                        .flatten()
                                })
                            })
                            .or(video_resume_time),
                        _ => None,
                    };
                    if matches!(current_settings.wallpaper, Wallpaper::Video { .. }) {
                        for wall in &mut walls {
                            if let Some(renderer) = &mut wall.renderer
                                && let Ok(Some((w, h, pixels))) =
                                    renderer.capture_still(wall.scene.as_ref())
                                && let Ok(bmp) = StillBitmap::from_bgra(w, h, &pixels)
                            {
                                wall.set_still(Some(bmp));
                                wall.still_of = None;
                            }
                        }
                    }
                    for wall in &mut walls {
                        wall.renderer = None;
                    }
                    clear_ram();
                }
                if walls.iter().any(|w| w.renderer.is_none()) {
                    for i in 0..walls.len() {
                        if walls[i].renderer.is_some() {
                            continue;
                        }
                        let mut client: RECT = std::mem::zeroed();
                        GetClientRect(walls[i].hwnd, &mut client);
                        let (left, right) = walls.split_at_mut(i);
                        let shared = left
                            .iter()
                            .find_map(|w| w.renderer.as_ref())
                            .or_else(|| right[1..].iter().find_map(|w| w.renderer.as_ref()));
                        let renderer = Renderer::new(
                            right[0].hwnd as isize,
                            client.right as u32,
                            client.bottom as u32,
                            shared,
                        )
                        .map_err(|e| e.to_string())?;
                        eprintln!(
                            "Surface {}x{}: {} (D3D11/DirectComposition)",
                            client.right, client.bottom, renderer.adapter_name
                        );
                        right[0].renderer = Some(renderer);
                    }
                }
                let mut sent_resume = false;
                for wall in &mut walls {
                    if let Some(renderer) = &mut wall.renderer {
                        match renderer.set_wallpaper(
                            &current_settings.wallpaper,
                            true,
                            video_resume_time,
                            current_settings.video_sound,
                        ) {
                            Ok(()) => {
                                if matches!(current_settings.wallpaper, Wallpaper::Video { .. }) {
                                    sent_resume = true;
                                }
                            }
                            Err(error) => {
                                file_error = Some(error.to_string());
                                break;
                            }
                        }
                    }
                }
                if sent_resume {
                    video_resume_time = None;
                }
            }
            let animated = live;
            if let Some(theme) = theme
                && theme_error_shown != Some(theme)
                && let Some((failed, error)) = walls
                    .first()
                    .and_then(|w| w.renderer.as_ref())
                    .and_then(|r| r.theme_error())
                && failed == theme
            {
                theme_error_shown = Some(theme);
                MessageBoxW(
                    controller.hwnd,
                    wide(&format!(
                        "{}

{error}",
                        text(TextKey::ThemeMissing, current_settings.language)
                    ))
                    .as_ptr(),
                    wide("puwdesk").as_ptr(),
                    MB_OK | MB_ICONERROR,
                );
            }
            let options = theme.map(|theme| current_settings.options(theme));
            let interaction = options.is_some_and(|options| options.interaction);
            let preview_window = if preview {
                walls.first().map(|w| w.hwnd)
            } else {
                None
            };
            if !running || !interaction {
                for wall in &mut walls {
                    if let Some(scene) = wall.scene.as_mut() {
                        scene.cancel_drag();
                    }
                    if GetCapture() == wall.hwnd {
                        ReleaseCapture();
                    }
                }
            }
            while let Some(event) = input.take_event(preview_window, running && interaction) {
                for wall in &mut walls {
                    let touch = wall.touch(event.point);
                    let Some(scene) = wall.scene.as_mut() else {
                        continue;
                    };
                    if event.down {
                        if touch.inside() && scene.click(touch) {
                            SetCapture(wall.hwnd);
                            if GetCapture() != wall.hwnd {
                                scene.release(touch);
                            }
                        }
                    } else if scene.dragging() {
                        scene.release(touch);
                        if GetCapture() == wall.hwnd {
                            ReleaseCapture();
                        }
                    }
                }
            }
            if let Some(dt) = clock.tick(Instant::now(), animated) {
                let pointer = input.position().filter(|_| interaction);
                for wall in &mut walls {
                    let dragging = wall.scene.as_ref().is_some_and(Scene::dragging);
                    if dragging
                        && GetCapture() != wall.hwnd
                        && let Some(scene) = wall.scene.as_mut()
                    {
                        scene.cancel_drag();
                    }
                    wall.fit()?;
                    if let Some(options) = options {
                        let touch = pointer.map(|p| wall.touch(p));
                        if let Some(scene) = wall.scene.as_mut() {
                            scene.update(dt, touch, options, current_settings.language);
                        }
                    }
                    if !wall.scene.as_ref().is_some_and(Scene::dragging)
                        && GetCapture() == wall.hwnd
                    {
                        ReleaseCapture();
                    }
                    let renderer = wall.renderer.as_mut().unwrap();
                    let before = renderer.frames;
                    let resumes = wall.still.is_some() && wall.still_of == theme;
                    if let Err(error) = renderer.draw(wall.scene.as_ref(), resumes) {
                        if current_settings.wallpaper.file().is_some() {
                            file_error = Some(error.to_string());
                            break;
                        }
                        return Err(error.to_string());
                    }
                    total_frames += renderer.frames - before;
                    if renderer.frames > 0 && wall.still.is_some() {
                        wall.set_still(None);
                        wall.still_of = None;
                        wall.shown_image = None;
                        clear_ram();
                    }
                }
                if let Some((theme, options)) = theme.zip(options) {
                    speaker.play(theme, options.mood, heard(&mut walls));
                }
            } else if !running {
                for wall in &mut walls {
                    if let Some(scene) = wall.scene.as_mut() {
                        scene.pause();
                    }
                }
            }
            if !running || theme.is_none() {
                speaker.hush();
            }
            if let Some(error) = file_error {
                settings.borrow_mut().wallpaper = Wallpaper::default();
                for wall in &mut walls {
                    wall.shown_image = None;
                    if let Some(renderer) = &mut wall.renderer {
                        renderer
                            .set_wallpaper(&Wallpaper::default(), false, None, false)
                            .map_err(|e| e.to_string())?;
                    }
                }
                if let Some(window) = &ui {
                    window.refresh();
                }
                MessageBoxW(
                    controller.hwnd,
                    wide(&format!(
                        "{}\n\n{error}",
                        text(
                            if still {
                                TextKey::ImageFailed
                            } else {
                                TextKey::VideoFailed
                            },
                            current_settings.language
                        )
                    ))
                    .as_ptr(),
                    wide("puwdesk").as_ptr(),
                    MB_OK | MB_ICONERROR,
                );
            }
            let mut wait = clock.wait(Instant::now(), animated);
            if let Some(at) = recheck_at {
                let delay = at.saturating_duration_since(Instant::now());
                wait = Some(wait.map_or(delay, |current| current.min(delay)));
            }
            if let Some(at) = deferred_scan_at {
                let delay = at.saturating_duration_since(Instant::now());
                wait = Some(wait.map_or(delay, |current| current.min(delay)));
            }
            if let Some(s) = seconds {
                let remaining = Duration::from_secs(s).saturating_sub(start.elapsed());
                wait = Some(wait.map_or(remaining, |delay| delay.min(remaining)));
            }
            frame_timer.wait(wait)?;
        }
        arm_exit_watchdog(Duration::from_secs(2));
        for wall in &mut walls {
            if let Some(scene) = wall.scene.as_mut() {
                scene.pause();
            }
        }
        drop(ui);
        drop(tray);
        drop(speaker);
        drop(walls);
        drop(input);
        drop(controller);
        drop(frame_timer);
        drop(_single);
        eprintln!("Exit: {total_frames} frames; paused state submits no frames");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wallpaper_setting_change_detects_desktop_background_updates() {
        assert!(is_wallpaper_setting_change(
            SPI_SETDESKWALLPAPER as usize,
            None
        ));
        assert!(is_wallpaper_setting_change(
            0,
            Some("Control Panel\\Desktop")
        ));
        assert!(is_wallpaper_setting_change(
            0,
            Some("control panel\\desktop")
        ));
        assert!(is_wallpaper_setting_change(0, Some("WindowsThemeElement")));
        assert!(!is_wallpaper_setting_change(0, Some("Environment")));
        assert!(!is_wallpaper_setting_change(0, Some("intl")));
        assert!(!is_wallpaper_setting_change(0, None));
    }
    #[test]
    fn still_bitmap_creates_and_clears_ram_cleanly() {
        let bmp = StillBitmap::from_bgra(4, 4, &[255; 64]).expect("create DIB bitmap");
        assert!(!bmp.handle.is_null());
        drop(bmp);
        clear_ram();
        assert!(StillBitmap::from_bgra(0, 4, &[]).is_err());
        assert!(StillBitmap::from_bgra(4, 4, &[0; 4]).is_err());
    }
    #[test]
    fn sent_tray_notification_reaches_queued_event_loop() {
        unsafe {
            let instance = GetModuleHandleW(null());
            let class = wide(&format!("puwdesk.tray.test.{}", std::process::id()));
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            assert_ne!(RegisterClassW(&wc), 0);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class.as_ptr(),
                wide("").as_ptr(),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            assert!(!hwnd.is_null());
            struct Guard(HWND, HINSTANCE, Vec<u16>);
            impl Drop for Guard {
                fn drop(&mut self) {
                    unsafe {
                        DestroyWindow(self.0);
                        UnregisterClassW(self.2.as_ptr(), self.1);
                    }
                }
            }
            let _guard = Guard(hwnd, instance, class);
            SendMessageW(
                hwnd,
                crate::tray::CALLBACK,
                0,
                ((1u32 << 16) | WM_CONTEXTMENU) as isize,
            );
            let mut msg: MSG = std::mem::zeroed();
            assert_ne!(
                PeekMessageW(&mut msg, hwnd, TRAY_DISPATCH, TRAY_DISPATCH, PM_REMOVE),
                0,
                "Win32 sends tray callbacks directly to WndProc; they must be forwarded to the state-owning event loop"
            );
            assert_eq!(msg.wParam, WM_CONTEXTMENU as usize);
        }
    }
    #[test]
    fn tray_exit_command_posts_quit_even_when_dispatched_directly() {
        unsafe {
            let instance = GetModuleHandleW(null());
            let class = wide(&format!("puwdesk.exit.test.{}", std::process::id()));
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            assert_ne!(RegisterClassW(&wc), 0);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class.as_ptr(),
                wide("").as_ptr(),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            assert!(!hwnd.is_null());
            struct Guard(HWND, HINSTANCE, Vec<u16>);
            impl Drop for Guard {
                fn drop(&mut self) {
                    unsafe {
                        DestroyWindow(self.0);
                        UnregisterClassW(self.2.as_ptr(), self.1);
                    }
                }
            }
            let _guard = Guard(hwnd, instance, class);
            SendMessageW(hwnd, crate::tray::MENU_COMMAND, 2, 0);
            let mut msg: MSG = std::mem::zeroed();
            let mut saw_quit = false;
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    saw_quit = true;
                    break;
                }
            }
            assert!(
                saw_quit,
                "Tray Exit must post WM_QUIT even when dispatched directly by a modal loop"
            );
        }
    }
}
