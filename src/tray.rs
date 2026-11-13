use crate::desktop::wide;
use puwdesk::i18n::{Language, TextKey, text};
use std::{
    ptr::{null, null_mut},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicIsize, Ordering},
    },
    thread::{self, JoinHandle},
};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};

pub const CALLBACK: u32 = WM_APP + 3;
pub const MENU_COMMAND: u32 = WM_APP + 10;
const CLOSE_MENU: u32 = WM_APP + 11;
pub enum Action {
    Settings,
    Exit,
}
impl Action {
    pub fn from_command(command: usize) -> Option<Self> {
        match command {
            1 => Some(Self::Settings),
            2 => Some(Self::Exit),
            _ => None,
        }
    }
}

unsafe extern "system" fn menu_proc(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == CLOSE_MENU {
        unsafe {
            EndMenu();
        }
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, message, w, l) }
}

struct MenuWorker {
    thread: Option<JoinHandle<()>>,
    owner: Arc<AtomicIsize>,
    closing: Arc<AtomicBool>,
}
impl MenuWorker {
    fn new(controller: HWND, language: Language) -> Result<Self, String> {
        let owner = Arc::new(AtomicIsize::new(0));
        let closing = Arc::new(AtomicBool::new(false));
        let shared_owner = owner.clone();
        let shared_closing = closing.clone();
        let controller = controller as usize;
        let thread = thread::Builder::new()
            .name("puwdesk.menu".into())
            .stack_size(256 * 1024)
            .spawn(move || unsafe {
                let instance = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null());
                let class = wide("PuwDesk.TrayMenu");
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(menu_proc),
                    hInstance: instance,
                    lpszClassName: class.as_ptr(),
                    ..std::mem::zeroed()
                };
                if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                    return;
                }
                let hwnd = CreateWindowExW(
                    WS_EX_TOOLWINDOW,
                    class.as_ptr(),
                    wide("puwdesk").as_ptr(),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    null_mut(),
                    null_mut(),
                    instance,
                    null(),
                );
                if hwnd.is_null() {
                    UnregisterClassW(class.as_ptr(), instance);
                    return;
                }
                shared_owner.store(hwnd as isize, Ordering::Release);
                let menu = CreatePopupMenu();
                if !menu.is_null() && !shared_closing.load(Ordering::Acquire) {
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
                    SetForegroundWindow(hwnd);
                    let command = TrackPopupMenu(
                        menu,
                        TPM_RETURNCMD | TPM_RIGHTBUTTON,
                        point.x,
                        point.y,
                        0,
                        hwnd,
                        null(),
                    );
                    if command > 0 {
                        PostMessageW(controller as HWND, MENU_COMMAND, command as usize, 0);
                    }
                }
                if !menu.is_null() {
                    DestroyMenu(menu);
                }
                shared_owner.store(0, Ordering::Release);
                DestroyWindow(hwnd);
                UnregisterClassW(class.as_ptr(), instance);
            })
            .map_err(|error| error.to_string())?;
        Ok(Self {
            thread: Some(thread),
            owner,
            closing,
        })
    }
}
impl Drop for MenuWorker {
    fn drop(&mut self) {
        self.closing.store(true, Ordering::Release);
        let hwnd = self.owner.load(Ordering::Acquire) as HWND;
        if !hwnd.is_null() {
            unsafe {
                PostMessageW(hwnd, CLOSE_MENU, 0, 0);
            }
        }
        // A UI worker may be waiting for foreground messages on this thread.
        self.thread.take();
    }
}
pub struct Tray {
    data: NOTIFYICONDATAW,
    menu_worker: Option<MenuWorker>,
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
            let mut tray = Self {
                data,
                menu_worker: None,
            };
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
    pub fn menu(&mut self, language: Language) -> Result<(), String> {
        if self.menu_worker.as_ref().is_some_and(|worker| {
            worker
                .thread
                .as_ref()
                .is_some_and(|thread| !thread.is_finished())
        }) {
            return Ok(());
        }
        self.menu_worker.take();
        self.menu_worker = Some(MenuWorker::new(self.data.hWnd, language)?);
        Ok(())
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        self.menu_worker.take();
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.data);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn menu_commands_are_bounded_and_unknown_commands_are_ignored() {
        assert!(matches!(Action::from_command(1), Some(Action::Settings)));
        assert!(matches!(Action::from_command(2), Some(Action::Exit)));
        for command in [0, 3, usize::MAX] {
            assert!(Action::from_command(command).is_none());
        }
    }
}
