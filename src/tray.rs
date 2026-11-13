use crate::desktop::wide;
use puwdesk::i18n::{Language, TextKey, text};
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};

pub const CALLBACK: u32 = WM_APP + 3;
pub enum Action {
    Settings,
    Exit,
}
pub struct Tray {
    data: NOTIFYICONDATAW,
}
impl Tray {
    pub fn new(hwnd: HWND) -> Result<Self, String> {
        unsafe {
            let mut data: NOTIFYICONDATAW = std::mem::zeroed();
            data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            data.hWnd = hwnd;
            data.uID = 1;
            data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
            data.uCallbackMessage = CALLBACK;
            data.hIcon = LoadIconW(
                windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null()),
                101usize as *const u16,
            );
            for (out, c) in data.szTip.iter_mut().zip(wide("puwdesk")) {
                *out = c;
            }
            let mut tray = Self { data };
            tray.readd()?;
            Ok(tray)
        }
    }
    pub fn readd(&mut self) -> Result<(), String> {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.data);
            if Shell_NotifyIconW(NIM_ADD, &self.data) == 0 {
                return Err("Cannot create PuwDesk tray icon".into());
            }
            self.data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            if Shell_NotifyIconW(NIM_SETVERSION, &self.data) == 0 {
                return Err("Cannot configure tray notifications".into());
            }
        }
        Ok(())
    }
    pub fn menu(&self, language: Language) -> Option<Action> {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return None;
            }
            AppendMenuW(
                menu,
                MF_STRING,
                1,
                wide(text(TextKey::OpenSettings, language)).as_ptr(),
            );
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(
                menu,
                MF_STRING,
                2,
                wide(text(TextKey::Exit, language)).as_ptr(),
            );
            let mut point = POINT { x: 0, y: 0 };
            GetCursorPos(&mut point);
            SetForegroundWindow(self.data.hWnd);
            let result = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                0,
                self.data.hWnd,
                null(),
            );
            PostMessageW(self.data.hWnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
            match result {
                1 => Some(Action::Settings),
                2 => Some(Action::Exit),
                _ => None,
            }
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.data);
        }
    }
}
