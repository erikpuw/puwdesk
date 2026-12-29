use std::{
    cell::RefCell,
    collections::VecDeque,
    ptr::{null, null_mut},
    sync::atomic::{AtomicIsize, Ordering},
    sync::{Arc, Condvar, Mutex, PoisonError, mpsc},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows::Win32::{
    System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    },
    UI::Accessibility::{CUIAutomation, IUIAutomation},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::WindowsAndMessaging::*,
};

static TARGET: AtomicIsize = AtomicIsize::new(0);
static BUTTONS: Mutex<VecDeque<PointerEvent>> = Mutex::new(VecDeque::new());

#[derive(Clone, Copy)]
pub struct PointerEvent {
    pub point: POINT,
    pub down: bool,
}

fn class_name(hwnd: HWND) -> String {
    let mut class = [0u16; 128];
    let count = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) };
    String::from_utf16_lossy(&class[..count.max(0) as usize])
}

fn particle_target(class: &str, control_type: Option<i32>) -> bool {
    match class {
        "Progman" | "WorkerW" | "SHELLDLL_DefView" | "PuwDesk.Wallpaper" => true,
        "SysListView32" => control_type == Some(50008),
        _ => false,
    }
}

unsafe extern "system" fn mouse_callback(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 && (w == WM_LBUTTONDOWN as usize || w == WM_LBUTTONUP as usize) {
        let event = unsafe { &*(l as *const MSLLHOOKSTRUCT) };
        if let Ok(mut queue) = BUTTONS.lock() {
            if queue.len() >= 32 {
                queue.pop_front();
            }
            queue.push_back(PointerEvent {
                point: event.pt,
                down: w == WM_LBUTTONDOWN as usize,
            });
        }
        let target = TARGET.load(Ordering::Relaxed);
        if target != 0 {
            unsafe {
                PostMessageW(target as HWND, WM_APP + 2, 0, 0);
            }
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, w, l) }
}

struct MouseObserver {
    thread: Option<JoinHandle<()>>,
    thread_id: u32,
    exited: Arc<(Mutex<bool>, Condvar)>,
}

struct ExitSignal(Arc<(Mutex<bool>, Condvar)>);
impl Drop for ExitSignal {
    fn drop(&mut self) {
        let mut exited = self.0.0.lock().unwrap_or_else(PoisonError::into_inner);
        *exited = true;
        self.0.1.notify_all();
    }
}

impl MouseObserver {
    fn new() -> Result<Self, String> {
        let (ready, receiver) = mpsc::sync_channel(1);
        let exited = Arc::new((Mutex::new(false), Condvar::new()));
        let thread_exited = exited.clone();
        let thread = thread::Builder::new()
            .name("puwdesk.mouse".into())
            .stack_size(128 * 1024)
            .spawn(move || unsafe {
                let _exit = ExitSignal(thread_exited);
                let mut msg: MSG = std::mem::zeroed();
                PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
                let hook = SetWindowsHookExW(
                    WH_MOUSE_LL,
                    Some(mouse_callback),
                    GetModuleHandleW(null()),
                    0,
                );
                if hook.is_null() {
                    let _ = ready.send(Err(format!("Mouse observer: {}", GetLastError())));
                    return;
                }
                // Rendering and accessibility calls must never block the hook's message pump.
                if ready.send(Ok(GetCurrentThreadId())).is_ok() {
                    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
                UnhookWindowsHookEx(hook);
            })
            .map_err(|error| error.to_string())?;
        match receiver.recv() {
            Ok(Ok(thread_id)) => Ok(Self {
                thread: Some(thread),
                thread_id,
                exited,
            }),
            result => {
                let _ = thread.join();
                Err(match result {
                    Ok(Err(error)) => error,
                    _ => "Mouse observer stopped during initialization".into(),
                })
            }
        }
    }
}

impl Drop for MouseObserver {
    fn drop(&mut self) {
        let deadline = Instant::now() + Duration::from_millis(500);
        let mut posted = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0) } != 0;
        let mut guard = self.exited.0.lock().unwrap_or_else(PoisonError::into_inner);
        while !*guard {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            let wait = if posted {
                remaining
            } else {
                remaining.min(Duration::from_millis(10))
            };
            let (next, _) = self
                .exited
                .1
                .wait_timeout(guard, wait)
                .unwrap_or_else(PoisonError::into_inner);
            guard = next;
            if !*guard && !posted {
                posted = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0) } != 0;
            }
        }
        let exited = *guard;
        drop(guard);
        if let Some(thread) = self.thread.take()
            && exited
        {
            let _ = thread.join();
        }
    }
}

pub struct Input {
    uia: RefCell<Option<IUIAutomation>>,
    observer: Option<MouseObserver>,
}
impl Input {
    pub fn new(controller: HWND) -> Result<Self, String> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(|e| e.to_string())?;
            let mut input = Self {
                uia: RefCell::new(None),
                observer: None,
            };
            TARGET.store(controller as isize, Ordering::Relaxed);
            if let Ok(mut queue) = BUTTONS.lock() {
                queue.clear();
                queue.reserve(32);
            }
            input.observer = Some(MouseObserver::new()?);
            Ok(input)
        }
    }
    pub fn position(&self) -> Option<POINT> {
        let mut p = POINT { x: 0, y: 0 };
        (unsafe { GetCursorPos(&mut p) } != 0).then_some(p)
    }
    pub fn release_uia(&self) {
        self.uia.borrow_mut().take();
    }
    pub fn take_event(&self, preview: Option<HWND>, enabled: bool) -> Option<PointerEvent> {
        loop {
            let event = BUTTONS.lock().ok()?.pop_front()?;
            if !enabled {
                continue;
            }
            if !event.down || self.background_point(event.point, preview).is_some() {
                return Some(event);
            }
        }
    }

    fn background_point(&self, p: POINT, preview: Option<HWND>) -> Option<POINT> {
        unsafe {
            let hwnd = WindowFromPoint(p);
            if let Some(preview) = preview {
                return (hwnd == preview).then_some(p);
            }
            let class = class_name(hwnd);
            if particle_target(&class, None) {
                return Some(p);
            }
            if class != "SysListView32" {
                return None;
            }
            // Accessibility is needed only to distinguish an icon from empty desktop on click.
            if self.uia.borrow().is_none() {
                *self.uia.borrow_mut() =
                    Some(CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?);
            }
            let automation = self.uia.borrow().as_ref()?.clone();
            let element = automation
                .ElementFromPoint(windows::Win32::Foundation::POINT { x: p.x, y: p.y })
                .ok()?;
            // Desktop icons are ListItem; only the empty List surface may spawn particles.
            particle_target(&class, Some(element.CurrentControlType().ok()?.0)).then_some(p)
        }
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        unsafe {
            TARGET.store(0, Ordering::Relaxed);
            self.observer.take();
            self.uia.get_mut().take();
            CoUninitialize();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn particles_work_with_icons_hidden_but_never_on_an_icon_or_an_app() {
        for class in [
            "Progman",
            "WorkerW",
            "SHELLDLL_DefView",
            "PuwDesk.Wallpaper",
        ] {
            assert!(particle_target(class, None));
        }
        assert!(particle_target("SysListView32", Some(50008)));
        assert!(!particle_target("SysListView32", Some(50007)));
        assert!(!particle_target("SysListView32", None));
        assert!(!particle_target("Chrome_WidgetWin_1", Some(50008)));
    }

    #[test]
    fn mouse_observer_owns_a_separate_message_thread_and_shuts_down() {
        let observer = MouseObserver::new().expect("Install native mouse observer");
        assert_ne!(observer.thread_id, unsafe { GetCurrentThreadId() });
        drop(observer);
    }

    #[test]
    fn background_window_can_take_and_release_capture_without_activation() {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            GetCapture, ReleaseCapture, SetCapture,
        };
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                class.as_ptr(),
                class.as_ptr(),
                WS_POPUP,
                0,
                0,
                10,
                10,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!hwnd.is_null());
            struct Guard(HWND);
            impl Drop for Guard {
                fn drop(&mut self) {
                    unsafe {
                        DestroyWindow(self.0);
                    }
                }
            }
            let _guard = Guard(hwnd);
            SetCapture(hwnd);
            assert_eq!(GetCapture(), hwnd);
            ReleaseCapture();
            assert!(GetCapture().is_null());
        }
    }
}
