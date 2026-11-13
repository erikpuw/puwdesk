use crate::desktop::wide;
use puwdesk::{
    i18n::{Language, TextKey, text},
    settings::{Settings, save_settings},
};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    ptr::{null, null_mut},
    rc::Rc,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{BST_CHECKED, BST_UNCHECKED},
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
struct UiState {
    settings: Rc<RefCell<Settings>>,
    path: PathBuf,
    controller: HWND,
    font: Cell<HFONT>,
    startup: Cell<bool>,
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
                (107, 20, 230, 460, 64),
                (CLOSE, 20, 312, 218, 34),
                (EXIT, 252, 312, 218, 34),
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
}
impl Drop for UiState {
    fn drop(&mut self) {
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
        WM_CLOSE => {
            unsafe {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_COMMAND if !data.is_null() => {
            let id = (w & 0xffff) as i32;
            if id == CLOSE {
                unsafe {
                    DestroyWindow(hwnd);
                }
            } else if id == EXIT {
                unsafe {
                    PostQuitMessage(0);
                }
            } else if (id == LANG && (w >> 16) == CBN_SELCHANGE as usize)
                || ((id == INTERACTION || id == REDUCED || id == STARTUP)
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
                bottom: 370 * dpi as i32 / 96,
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
}
impl Drop for SettingsWindow {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.hwnd) != 0 {
                DestroyWindow(self.hwnd);
            }
        }
    }
}
