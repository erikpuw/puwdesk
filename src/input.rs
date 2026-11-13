use std::{
    cell::RefCell,
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering},
};
use windows::Win32::{
    System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    },
    UI::Accessibility::{CUIAutomation, IUIAutomation},
};
use windows_sys::Win32::{
    Foundation::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*,
};

static TARGET: AtomicIsize = AtomicIsize::new(0);
static LEFT_DOWN: AtomicBool = AtomicBool::new(false);
static CLICK_PENDING: AtomicBool = AtomicBool::new(false);
static CLICK_POINT: AtomicU64 = AtomicU64::new(0);

fn particle_target(class: &str, control_type: Option<i32>) -> bool {
    match class {
        "Progman" | "WorkerW" | "PuwDesk.Wallpaper" => true,
        "SysListView32" => control_type == Some(50008),
        _ => false,
    }
}

unsafe extern "system" fn mouse_callback(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 {
        if w == WM_LBUTTONDOWN as usize && !LEFT_DOWN.swap(true, Ordering::Relaxed) {
            let event = unsafe { &*(l as *const MSLLHOOKSTRUCT) };
            CLICK_POINT.store(
                event.pt.x as u32 as u64 | ((event.pt.y as u32 as u64) << 32),
                Ordering::Relaxed,
            );
            CLICK_PENDING.store(true, Ordering::Release);
            unsafe {
                PostMessageW(TARGET.load(Ordering::Relaxed) as HWND, WM_APP + 2, 0, 0);
            }
        } else if w == WM_LBUTTONUP as usize {
            LEFT_DOWN.store(false, Ordering::Relaxed);
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, w, l) }
}

pub struct Input {
    uia: RefCell<Option<IUIAutomation>>,
    hook: HHOOK,
}
impl Input {
    pub fn new(controller: HWND) -> Result<Self, String> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(|e| e.to_string())?;
            let mut input = Self {
                uia: RefCell::new(None),
                hook: null_mut(),
            };
            TARGET.store(controller as isize, Ordering::Relaxed);
            input.hook = SetWindowsHookExW(
                WH_MOUSE_LL,
                Some(mouse_callback),
                GetModuleHandleW(null()),
                0,
            );
            if input.hook.is_null() {
                return Err(format!("Mouse observer: {}", GetLastError()));
            }
            Ok(input)
        }
    }
    pub fn position(&self) -> Option<POINT> {
        let mut p = POINT { x: 0, y: 0 };
        (unsafe { GetCursorPos(&mut p) } != 0).then_some(p)
    }
    pub fn take_click(&self, preview: Option<HWND>, enabled: bool) -> Option<POINT> {
        if !CLICK_PENDING.swap(false, Ordering::Acquire) {
            return None;
        }
        if !enabled {
            return None;
        }
        let packed = CLICK_POINT.load(Ordering::Relaxed);
        let p = POINT {
            x: packed as u32 as i32,
            y: (packed >> 32) as u32 as i32,
        };
        unsafe {
            let hwnd = WindowFromPoint(p);
            if let Some(preview) = preview {
                return (hwnd == preview).then_some(p);
            }
            let mut class = [0u16; 128];
            let count = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
            let class = String::from_utf16_lossy(&class[..count.max(0) as usize]);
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
            if !self.hook.is_null() {
                UnhookWindowsHookEx(self.hook);
            }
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
        for class in ["Progman", "WorkerW", "PuwDesk.Wallpaper"] {
            assert!(particle_target(class, None));
        }
        assert!(particle_target("SysListView32", Some(50008)));
        assert!(!particle_target("SysListView32", Some(50007)));
        assert!(!particle_target("SysListView32", None));
        assert!(!particle_target("Chrome_WidgetWin_1", Some(50008)));
    }
}
