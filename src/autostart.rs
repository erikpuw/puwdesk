use std::{
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
    System::Registry::*,
};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "puwdesk";

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
fn error(code: u32) -> String {
    std::io::Error::from_raw_os_error(code as i32).to_string()
}

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

fn open_key(path: &str, create: bool, write: bool) -> Result<Option<Key>, String> {
    let mut key = null_mut();
    let access = KEY_QUERY_VALUE | if write { KEY_SET_VALUE } else { 0 };
    let status = unsafe {
        if create {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                wide(path).as_ptr(),
                0,
                null(),
                REG_OPTION_NON_VOLATILE,
                access,
                null(),
                &mut key,
                null_mut(),
            )
        } else {
            RegOpenKeyExW(HKEY_CURRENT_USER, wide(path).as_ptr(), 0, access, &mut key)
        }
    };
    match status {
        ERROR_SUCCESS => Ok(Some(Key(key))),
        ERROR_FILE_NOT_FOUND => Ok(None),
        code => Err(error(code)),
    }
}

fn value_enabled(key: &Key) -> Result<bool, String> {
    let mut kind = 0;
    let mut size = 0;
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            wide(VALUE_NAME).as_ptr(),
            null(),
            &mut kind,
            null_mut(),
            &mut size,
        )
    };
    match status {
        ERROR_FILE_NOT_FOUND => Ok(false),
        ERROR_SUCCESS => Ok(kind == REG_SZ && size > 2),
        code => Err(error(code)),
    }
}

fn command(path: &Path) -> Vec<u16> {
    std::iter::once(b'"' as u16)
        .chain(path.as_os_str().encode_wide())
        .chain([b'"' as u16, 0])
        .collect()
}

fn write_value(key: &Key, command: Option<&[u16]>) -> Result<(), String> {
    let status = unsafe {
        if let Some(command) = command {
            RegSetValueExW(
                key.0,
                wide(VALUE_NAME).as_ptr(),
                0,
                REG_SZ,
                command.as_ptr().cast(),
                std::mem::size_of_val(command) as u32,
            )
        } else {
            RegDeleteValueW(key.0, wide(VALUE_NAME).as_ptr())
        }
    };
    if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        Err(error(status))
    }
}

pub fn enabled() -> Result<bool, String> {
    match open_key(RUN_KEY, false, false)? {
        Some(key) => value_enabled(&key),
        None => Ok(false),
    }
}

pub fn set_enabled(enabled: bool) -> Result<(), String> {
    let Some(key) = open_key(RUN_KEY, enabled, true)? else {
        return Ok(());
    };
    if enabled {
        let path = std::env::current_exe().map_err(|e| e.to_string())?;
        write_value(&key, Some(&command(&path)))
    } else {
        write_value(&key, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_path_is_quoted_and_preserves_unicode() {
        let path = Path::new("E:\\Ứng dụng của anh\\puwdesk.exe");
        let value = command(path);
        assert_eq!(value.last(), Some(&0));
        assert_eq!(
            String::from_utf16(&value[..value.len() - 1]).unwrap(),
            format!("\"{}\"", path.display())
        );
    }

    #[test]
    fn startup_value_roundtrips_without_touching_the_real_run_key() {
        let path = format!(
            "Software\\puwdesk\\Tests\\autostart-{}-{}",
            std::process::id(),
            unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
        );
        struct Cleanup(String);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                unsafe {
                    RegDeleteTreeW(HKEY_CURRENT_USER, wide(&self.0).as_ptr());
                }
            }
        }
        let _cleanup = Cleanup(path.clone());
        let key = open_key(&path, true, true).unwrap().unwrap();
        assert!(!value_enabled(&key).unwrap());
        write_value(&key, Some(&command(Path::new("E:\\Ứng dụng\\puwdesk.exe")))).unwrap();
        assert!(value_enabled(&key).unwrap());
        write_value(&key, None).unwrap();
        assert!(!value_enabled(&key).unwrap());
        write_value(&key, None).unwrap();
    }
}
