use crate::desktop::wide;
use puwdesk::{
    i18n::{Language, TextKey, text},
    settings::{Settings, Wallpaper, save_settings},
};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    ptr::{null, null_mut},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{BST_CHECKED, BST_UNCHECKED, Dialogs::*},
        HiDpi::*,
        Input::KeyboardAndMouse::EnableWindow,
        WindowsAndMessaging::*,
    },
};

const LANG: i32 = 102;
const INTERACTION: i32 = 103;
const REDUCED: i32 = 104;
const CLOSE: i32 = 105;
const EXIT: i32 = 106;
const STARTUP: i32 = 108;
const SOURCE: i32 = 109;
const BROWSE: i32 = 110;
const SOURCE_LABEL: i32 = 111;
const VIDEO_PATH: i32 = 112;
const PICKER_DONE: u32 = WM_APP + 40;
type PickResult = Result<Option<PathBuf>, String>;
type PendingPicker = (usize, Receiver<PickResult>, Arc<AtomicBool>);

struct PickerOwner(HWND);
impl PickerOwner {
    fn new(bounds: RECT) -> Result<Self, String> {
        unsafe {
            use windows::Win32::System::Com::{
                COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize,
            };
            CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                .ok()
                .map_err(|e| e.to_string())?;
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                wide("STATIC").as_ptr(),
                wide("puwdesk").as_ptr(),
                WS_POPUP,
                bounds.left,
                bounds.top,
                (bounds.right - bounds.left).max(1),
                (bounds.bottom - bounds.top).max(1),
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if hwnd.is_null() {
                let error = format!("Video picker window: {}", GetLastError());
                CoUninitialize();
                return Err(error);
            }
            Ok(Self(hwnd))
        }
    }
}
impl Drop for PickerOwner {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
            windows::Win32::System::Com::CoUninitialize();
        }
    }
}

unsafe extern "system" fn picker_hook(hwnd: HWND, msg: u32, _: WPARAM, param: LPARAM) -> usize {
    unsafe {
        if msg == WM_INITDIALOG {
            let dialog = &*(param as *const OPENFILENAMEW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, dialog.lCustData);
            SetTimer(hwnd, 1, 50, None);
        } else if msg == WM_TIMER {
            let cancel = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const AtomicBool;
            // The worker owns the Arc until GetOpenFileNameW returns and destroys the hook window.
            if !cancel.is_null() && (*cancel).load(Ordering::Acquire) {
                PostMessageW(GetParent(hwnd), WM_CLOSE, 0, 0);
            }
        }
    }
    0
}
struct UiState {
    settings: Rc<RefCell<Settings>>,
    path: PathBuf,
    controller: HWND,
    font: Cell<HFONT>,
    startup: Cell<bool>,
    picker: RefCell<Option<PendingPicker>>,
    close_pending: Cell<bool>,
}
impl UiState {
    fn refresh(&self, hwnd: HWND) {
        unsafe {
            let s = self.settings.borrow().clone();
            SetWindowTextW(hwnd, wide(text(TextKey::Title, s.language)).as_ptr());
            for (id, key) in [
                (100, TextKey::SettingsPause),
                (101, TextKey::Language),
                (INTERACTION, TextKey::Interaction),
                (REDUCED, TextKey::ReducedMotion),
                (STARTUP, TextKey::StartWithWindows),
                (SOURCE_LABEL, TextKey::WallpaperSource),
                (BROWSE, TextKey::BrowseVideo),
                (107, TextKey::Hint),
                (CLOSE, TextKey::Close),
                (EXIT, TextKey::Exit),
            ] {
                SetWindowTextW(GetDlgItem(hwnd, id), wide(text(key, s.language)).as_ptr());
            }
            SendMessageW(
                GetDlgItem(hwnd, LANG),
                CB_SETCURSEL,
                if s.language == Language::Vi { 0 } else { 1 },
                0,
            );
            SendMessageW(
                GetDlgItem(hwnd, INTERACTION),
                BM_SETCHECK,
                if s.interaction {
                    BST_CHECKED as usize
                } else {
                    BST_UNCHECKED as usize
                },
                0,
            );
            SendMessageW(
                GetDlgItem(hwnd, REDUCED),
                BM_SETCHECK,
                if s.reduced_motion {
                    BST_CHECKED as usize
                } else {
                    BST_UNCHECKED as usize
                },
                0,
            );
            SendMessageW(
                GetDlgItem(hwnd, STARTUP),
                BM_SETCHECK,
                if self.startup.get() {
                    BST_CHECKED as usize
                } else {
                    BST_UNCHECKED as usize
                },
                0,
            );
            SendMessageW(GetDlgItem(hwnd, SOURCE), CB_RESETCONTENT, 0, 0);
            for key in [TextKey::Theme, TextKey::Video] {
                SendMessageW(
                    GetDlgItem(hwnd, SOURCE),
                    CB_ADDSTRING,
                    0,
                    wide(text(key, s.language)).as_ptr() as isize,
                );
            }
            let video = matches!(s.wallpaper, Wallpaper::Video { .. });
            SendMessageW(
                GetDlgItem(hwnd, SOURCE),
                CB_SETCURSEL,
                usize::from(video),
                0,
            );
            let label = match &s.wallpaper {
                Wallpaper::Video { path } => path.to_string_lossy().into_owned(),
                Wallpaper::Theme => text(TextKey::NoVideo, s.language).to_owned(),
            };
            SetWindowTextW(GetDlgItem(hwnd, VIDEO_PATH), wide(&label).as_ptr());
            EnableWindow(GetDlgItem(hwnd, INTERACTION), i32::from(!video));
            EnableWindow(GetDlgItem(hwnd, REDUCED), i32::from(!video));
        }
    }
    fn layout(&self, hwnd: HWND) {
        unsafe {
            let dpi = GetDpiForWindow(hwnd).max(96);
            let scale = |v: i32| v * dpi as i32 / 96;
            let font = CreateFontW(
                -scale(15),
                0,
                0,
                0,
                FW_NORMAL as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                DEFAULT_PITCH as u32,
                wide("Segoe UI").as_ptr(),
            );
            for (id, x, y, w, h) in [
                (100, 20, 18, 460, 36),
                (101, 20, 66, 130, 24),
                (LANG, 168, 62, 292, 160),
                (INTERACTION, 20, 108, 460, 28),
                (REDUCED, 20, 146, 460, 28),
                (STARTUP, 20, 184, 460, 28),
                (SOURCE_LABEL, 20, 228, 130, 24),
                (SOURCE, 168, 224, 292, 160),
                (BROWSE, 20, 266, 218, 30),
                (VIDEO_PATH, 20, 308, 460, 26),
                (107, 20, 346, 460, 64),
                (CLOSE, 20, 428, 218, 34),
                (EXIT, 252, 428, 218, 34),
            ] {
                let child = GetDlgItem(hwnd, id);
                MoveWindow(child, scale(x), scale(y), scale(w), scale(h), 1);
                if !font.is_null() {
                    SendMessageW(child, WM_SETFONT, font as usize, 1);
                }
            }
            if !font.is_null() {
                let old = self.font.replace(font);
                if !old.is_null() {
                    DeleteObject(old);
                }
            }
        }
    }
    fn changed(&self, hwnd: HWND, id: i32) {
        unsafe {
            if id == BROWSE
                || (id == SOURCE
                    && SendMessageW(GetDlgItem(hwnd, SOURCE), CB_GETCURSEL, 0, 0) == 1
                    && matches!(self.settings.borrow().wallpaper, Wallpaper::Theme))
            {
                self.begin_picker(hwnd);
                return;
            }
            if id == STARTUP {
                let next = SendMessageW(GetDlgItem(hwnd, STARTUP), BM_GETCHECK, 0, 0)
                    == BST_CHECKED as isize;
                if let Err(error) = puwdesk::autostart::set_enabled(next) {
                    let language = self.settings.borrow().language;
                    MessageBoxW(
                        hwnd,
                        wide(&format!(
                            "{}\n\n{error}",
                            text(TextKey::StartupFailed, language)
                        ))
                        .as_ptr(),
                        wide(text(TextKey::Error, language)).as_ptr(),
                        MB_OK | MB_ICONERROR,
                    );
                } else {
                    self.startup.set(next);
                }
                self.refresh(hwnd);
                return;
            }
            let mut settings = self.settings.borrow().clone();
            match id {
                SOURCE => {
                    if SendMessageW(GetDlgItem(hwnd, SOURCE), CB_GETCURSEL, 0, 0) == 0 {
                        settings.wallpaper = Wallpaper::Theme;
                    } else {
                        return;
                    }
                }
                LANG => {
                    settings.language =
                        if SendMessageW(GetDlgItem(hwnd, LANG), CB_GETCURSEL, 0, 0) == 1 {
                            Language::En
                        } else {
                            Language::Vi
                        }
                }
                INTERACTION => {
                    settings.interaction =
                        SendMessageW(GetDlgItem(hwnd, INTERACTION), BM_GETCHECK, 0, 0)
                            == BST_CHECKED as isize
                }
                REDUCED => {
                    settings.reduced_motion =
                        SendMessageW(GetDlgItem(hwnd, REDUCED), BM_GETCHECK, 0, 0)
                            == BST_CHECKED as isize
                }
                _ => return,
            }
            self.apply(hwnd, settings);
        }
    }
    fn apply(&self, hwnd: HWND, settings: Settings) {
        unsafe {
            *self.settings.borrow_mut() = settings.clone();
            self.refresh(hwnd);
            PostMessageW(self.controller, WM_APP + 1, 0, 0);
            if let Err(e) = save_settings(&self.path, &settings) {
                let message = format!(
                    "{}\n\n{}\n{e}",
                    text(TextKey::SaveFailed, settings.language),
                    self.path.display()
                );
                MessageBoxW(
                    hwnd,
                    wide(&message).as_ptr(),
                    wide(text(TextKey::Error, settings.language)).as_ptr(),
                    MB_OK | MB_ICONERROR,
                );
            }
        }
    }
    fn begin_picker(&self, hwnd: HWND) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        if self.picker.borrow().is_some() {
            return;
        }
        let (send, receive) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let token = NEXT.fetch_add(1, Ordering::Relaxed);
        let owner = hwnd as isize;
        let mut bounds: RECT = unsafe { std::mem::zeroed() };
        unsafe {
            GetWindowRect(hwnd, &mut bounds);
        }
        let title = text(TextKey::BrowseVideo, self.settings.borrow().language).to_owned();
        let spawned = std::thread::Builder::new()
            .name("puwdesk-video-picker".into())
            .spawn(move || {
                let result = (|| unsafe {
                    // Own the modal dialog and its COM apartment on the same worker thread.
                    let dialog_owner = PickerOwner::new(bounds)?;
                    let mut file = vec![0u16; 32768];
                    let filter = wide("MP4 video\0*.mp4\0");
                    let title = wide(&title);
                    let mut dialog: OPENFILENAMEW = std::mem::zeroed();
                    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
                    dialog.hwndOwner = dialog_owner.0;
                    dialog.lpstrFilter = filter.as_ptr();
                    dialog.lpstrFile = file.as_mut_ptr();
                    dialog.nMaxFile = file.len() as u32;
                    dialog.lpstrTitle = title.as_ptr();
                    dialog.lpfnHook = Some(picker_hook);
                    dialog.lCustData = Arc::as_ptr(&worker_cancel) as isize;
                    dialog.Flags = OFN_ENABLEHOOK
                        | OFN_FILEMUSTEXIST
                        | OFN_PATHMUSTEXIST
                        | OFN_NOCHANGEDIR
                        | OFN_EXPLORER;
                    if GetOpenFileNameW(&mut dialog) != 0 {
                        use std::os::windows::ffi::OsStringExt;
                        let end = file.iter().position(|v| *v == 0).unwrap_or(file.len());
                        let path = PathBuf::from(std::ffi::OsString::from_wide(&file[..end]));
                        puwdesk::settings::validate_video(&path)
                            .map(|_| Some(path))
                            .map_err(|e| e.to_string())
                    } else {
                        let error = CommDlgExtendedError();
                        if error == 0 {
                            Ok(None)
                        } else {
                            Err(format!("File dialog error: {error}"))
                        }
                    }
                })();
                let _ = send.send(result);
                unsafe {
                    PostMessageW(owner as HWND, PICKER_DONE, token, 0);
                }
            });
        match spawned {
            Ok(_) => {
                *self.picker.borrow_mut() = Some((token, receive, cancel));
                unsafe {
                    EnableWindow(GetDlgItem(hwnd, SOURCE), 0);
                    EnableWindow(GetDlgItem(hwnd, BROWSE), 0);
                }
            }
            Err(e) => self.video_error(hwnd, &e.to_string()),
        }
    }
    fn picked(&self, hwnd: HWND, token: usize) {
        if !self
            .picker
            .borrow()
            .as_ref()
            .is_some_and(|(pending, _, _)| *pending == token)
        {
            return;
        }
        let result = self
            .picker
            .borrow_mut()
            .take()
            .and_then(|(_, r, _)| r.try_recv().ok());
        if self.close_pending.get() {
            unsafe {
                DestroyWindow(hwnd);
            }
            return;
        }
        unsafe {
            EnableWindow(GetDlgItem(hwnd, SOURCE), 1);
            EnableWindow(GetDlgItem(hwnd, BROWSE), 1);
        }
        match result {
            Some(Ok(Some(path))) => {
                let mut settings = self.settings.borrow().clone();
                settings.wallpaper = Wallpaper::Video { path };
                self.apply(hwnd, settings);
            }
            Some(Err(e)) => self.video_error(hwnd, &e),
            _ => self.refresh(hwnd),
        }
    }
    fn video_error(&self, hwnd: HWND, error: &str) {
        let language = self.settings.borrow().language;
        unsafe {
            MessageBoxW(
                hwnd,
                wide(&format!(
                    "{}\n\n{error}",
                    text(TextKey::VideoFailed, language)
                ))
                .as_ptr(),
                wide("puwdesk").as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
        self.refresh(hwnd);
    }
}
impl Drop for UiState {
    fn drop(&mut self) {
        if let Some((_, _, cancel)) = self.picker.get_mut().as_ref() {
            cancel.store(true, Ordering::Release);
        }
        let font = self.font.get();
        if !font.is_null() {
            unsafe {
                DeleteObject(font);
            }
        }
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const UiState };
    match msg {
        PICKER_DONE if !data.is_null() => {
            unsafe {
                (*data).picked(hwnd, w);
            }
            0
        }
        WM_CLOSE => {
            unsafe {
                let pending = if data.is_null() {
                    None
                } else {
                    (*data)
                        .picker
                        .borrow()
                        .as_ref()
                        .map(|(_, _, cancel)| cancel.clone())
                };
                if let Some(cancel) = pending {
                    (*data).close_pending.set(true);
                    cancel.store(true, Ordering::Release);
                } else {
                    DestroyWindow(hwnd);
                }
            }
            0
        }
        WM_COMMAND if !data.is_null() => {
            let id = (w & 0xffff) as i32;
            if id == CLOSE {
                unsafe {
                    SendMessageW(hwnd, WM_CLOSE, 0, 0);
                }
            } else if id == EXIT {
                unsafe {
                    PostQuitMessage(0);
                }
            } else if ((id == LANG || id == SOURCE) && (w >> 16) == CBN_SELCHANGE as usize)
                || ((id == INTERACTION || id == REDUCED || id == STARTUP || id == BROWSE)
                    && (w >> 16) == BN_CLICKED as usize)
            {
                unsafe {
                    (*data).changed(hwnd, id);
                }
            }
            0
        }
        WM_DPICHANGED if !data.is_null() => {
            unsafe {
                let r = &*(l as *const RECT);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
                (*data).layout(hwnd);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
}

pub struct SettingsWindow {
    pub hwnd: HWND,
    data: Box<UiState>,
}
impl SettingsWindow {
    pub fn new(
        settings: Rc<RefCell<Settings>>,
        path: PathBuf,
        controller: HWND,
    ) -> Result<Self, String> {
        unsafe {
            let instance = GetModuleHandleW(null());
            let class = wide("PuwDesk.Settings");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                hIcon: LoadIconW(instance, 101usize as *const u16),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hbrBackground: (COLOR_WINDOW + 1) as HBRUSH,
                ..std::mem::zeroed()
            };
            if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err("Cannot register settings window".into());
            }
            let hwnd = CreateWindowExW(
                WS_EX_CONTROLPARENT,
                class.as_ptr(),
                wide("puwdesk").as_ptr(),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                520,
                380,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                return Err(format!("Settings window: {}", GetLastError()));
            }
            let dpi = GetDpiForWindow(hwnd).max(96);
            let mut bounds = RECT {
                left: 0,
                top: 0,
                right: 500 * dpi as i32 / 96,
                bottom: 486 * dpi as i32 / 96,
            };
            AdjustWindowRectExForDpi(
                &mut bounds,
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                0,
                WS_EX_CONTROLPARENT,
                dpi,
            );
            SetWindowPos(
                hwnd,
                null_mut(),
                0,
                0,
                bounds.right - bounds.left,
                bounds.bottom - bounds.top,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            let startup = puwdesk::autostart::enabled();
            let state = Self {
                hwnd,
                data: Box::new(UiState {
                    settings,
                    path,
                    controller,
                    font: Cell::new(null_mut()),
                    startup: Cell::new(startup.as_ref().copied().unwrap_or(false)),
                    picker: RefCell::new(None),
                    close_pending: Cell::new(false),
                }),
            };
            SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                state.data.as_ref() as *const UiState as isize,
            );
            for (id, class, style) in [
                (100, "STATIC", 0),
                (101, "STATIC", 0),
                (
                    LANG,
                    "COMBOBOX",
                    CBS_DROPDOWNLIST as u32 | WS_TABSTOP | WS_VSCROLL,
                ),
                (INTERACTION, "BUTTON", BS_AUTOCHECKBOX as u32 | WS_TABSTOP),
                (REDUCED, "BUTTON", BS_AUTOCHECKBOX as u32 | WS_TABSTOP),
                (STARTUP, "BUTTON", BS_AUTOCHECKBOX as u32 | WS_TABSTOP),
                (SOURCE_LABEL, "STATIC", 0),
                (
                    SOURCE,
                    "COMBOBOX",
                    CBS_DROPDOWNLIST as u32 | WS_TABSTOP | WS_VSCROLL,
                ),
                (BROWSE, "BUTTON", BS_PUSHBUTTON as u32 | WS_TABSTOP),
                (
                    VIDEO_PATH,
                    "EDIT",
                    ES_READONLY as u32 | ES_AUTOHSCROLL as u32 | WS_TABSTOP,
                ),
                (107, "STATIC", 0),
                (CLOSE, "BUTTON", BS_DEFPUSHBUTTON as u32 | WS_TABSTOP),
                (EXIT, "BUTTON", BS_PUSHBUTTON as u32 | WS_TABSTOP),
            ] {
                if CreateWindowExW(
                    0,
                    wide(class).as_ptr(),
                    wide("").as_ptr(),
                    WS_CHILD | WS_VISIBLE | style,
                    0,
                    0,
                    0,
                    0,
                    hwnd,
                    id as usize as HMENU,
                    instance,
                    null(),
                )
                .is_null()
                {
                    return Err("Cannot create settings controls".into());
                }
            }
            SendMessageW(
                GetDlgItem(hwnd, LANG),
                CB_ADDSTRING,
                0,
                wide("Tiếng Việt").as_ptr() as isize,
            );
            SendMessageW(
                GetDlgItem(hwnd, LANG),
                CB_ADDSTRING,
                0,
                wide("English").as_ptr() as isize,
            );
            state.data.layout(hwnd);
            state.data.refresh(hwnd);
            state.show();
            if let Err(error) = startup {
                EnableWindow(GetDlgItem(hwnd, STARTUP), 0);
                let language = state.data.settings.borrow().language;
                MessageBoxW(
                    hwnd,
                    wide(&format!(
                        "{}\n\n{error}",
                        text(TextKey::StartupFailed, language)
                    ))
                    .as_ptr(),
                    wide(text(TextKey::Error, language)).as_ptr(),
                    MB_OK | MB_ICONERROR,
                );
            }
            Ok(state)
        }
    }
    pub fn show(&self) {
        unsafe {
            ShowWindow(self.hwnd, SW_RESTORE);
            SetForegroundWindow(self.hwnd);
        }
    }
    pub fn refresh(&self) {
        self.data.refresh(self.hwnd);
    }
}
impl Drop for SettingsWindow {
    fn drop(&mut self) {
        if let Some((_, _, cancel)) = self.data.picker.borrow().as_ref() {
            cancel.store(true, Ordering::Release);
        }
        unsafe {
            if IsWindow(self.hwnd) != 0 {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires an interactive Windows desktop; opens and automatically cancels a test dialog"]
    fn native_picker_cancel_preserves_settings_and_keeps_owner_responsive() {
        use std::time::{Duration, Instant};
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
        unsafe {
            let settings = Rc::new(RefCell::new(Settings::default()));
            let ui = SettingsWindow::new(
                settings,
                std::env::temp_dir().join("puwdesk-cancel-must-not-save.json"),
                null_mut(),
            )
            .unwrap();
            let hwnd = ui.hwnd;
            let state = &ui.data;
            SendMessageW(GetDlgItem(hwnd, SOURCE), CB_SETCURSEL, 1, 0);
            state.changed(hwnd, SOURCE);
            let start = Instant::now();
            let mut disabled = false;
            let mut done = false;
            while start.elapsed() < Duration::from_secs(5) {
                disabled |= IsWindowEnabled(hwnd) == 0;
                if start.elapsed() >= Duration::from_millis(600)
                    && let Some((_, _, cancel)) = state.picker.borrow().as_ref()
                {
                    cancel.store(true, Ordering::Release);
                }
                let mut msg: MSG = std::mem::zeroed();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == PICKER_DONE {
                        state.picked(hwnd, msg.wParam);
                        done = true;
                    } else {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
                if done {
                    break;
                }
                MsgWaitForMultipleObjectsEx(0, null(), 10, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
            assert!(
                done,
                "Cancel did not complete without blocking the owner loop"
            );
            assert_eq!(state.settings.borrow().wallpaper, Wallpaper::Theme);
            assert!(state.picker.borrow().is_none());
            assert_eq!(
                SendMessageW(GetDlgItem(hwnd, SOURCE), CB_GETCURSEL, 0, 0),
                0
            );
            assert_ne!(IsWindowEnabled(GetDlgItem(hwnd, BROWSE)), 0);
            DestroyWindow(hwnd);
            assert!(
                !disabled,
                "A dialog on the worker thread disabled the settings thread's owner"
            );
        }
    }

    fn state(token: usize, receive: Receiver<PickResult>, cancel: Arc<AtomicBool>) -> UiState {
        UiState {
            settings: Rc::new(RefCell::new(Settings::default())),
            path: PathBuf::new(),
            controller: null_mut(),
            font: Cell::new(null_mut()),
            startup: Cell::new(false),
            picker: RefCell::new(Some((token, receive, cancel))),
            close_pending: Cell::new(false),
        }
    }

    #[test]
    fn stale_picker_result_cannot_consume_a_new_windows_selection() {
        let (_send, receive) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let state = state(2, receive, cancel.clone());
        state.picked(null_mut(), 1);
        assert!(state.picker.borrow().is_some());
        drop(state);
        assert!(cancel.load(Ordering::Acquire));
    }

    #[test]
    fn closing_settings_discards_a_completed_video_selection() {
        let (send, receive) = mpsc::channel();
        send.send(Ok(Some(PathBuf::from("C:/must-not-be-saved.mp4"))))
            .unwrap();
        let state = state(3, receive, Arc::new(AtomicBool::new(true)));
        state.close_pending.set(true);
        state.picked(null_mut(), 3);
        assert_eq!(state.settings.borrow().wallpaper, Wallpaper::Theme);
        assert!(state.picker.borrow().is_none());
    }
}
