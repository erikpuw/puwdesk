use crate::i18n::Language;
use serde::{Deserialize, Serialize};
use std::{
    error::Error,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

pub type SettingsError = Box<dyn Error + Send + Sync>;
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Wallpaper {
    #[default]
    Theme,
    Video {
        path: PathBuf,
    },
}

pub fn validate_video(path: &Path) -> Result<(), SettingsError> {
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("mp4"))
        || !path.is_file()
        || path.metadata()?.len() == 0
    {
        return Err("Choose an existing, nonempty local .mp4 file using an absolute path".into());
    }
    Ok(())
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub language: Language,
    pub interaction: bool,
    pub reduced_motion: bool,
    pub wallpaper: Wallpaper,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::Vi,
            interaction: true,
            reduced_motion: false,
            wallpaper: Wallpaper::Theme,
        }
    }
}
pub fn load_settings(path: &Path) -> Result<Settings, SettingsError> {
    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Settings::default()),
        Err(e) => return Err(e.into()),
    };
    let mut bytes = Vec::new();
    file.take(65537).read_to_end(&mut bytes)?;
    if bytes.len() > 65536 {
        return Err("Settings file exceeds 64 KiB".into());
    }
    Ok(serde_json::from_slice(&bytes)?)
}
pub fn save_settings(path: &Path, settings: &Settings) -> Result<(), SettingsError> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    // Preserve an existing malformed file so a normal UI toggle cannot destroy it.
    if path.exists() {
        load_settings(path)?;
    }
    let parent = path.parent().ok_or("Settings path has no parent")?;
    fs::create_dir_all(parent)?;
    let temp = parent.join(format!(
        ".settings-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| -> Result<(), SettingsError> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(&serde_json::to_vec_pretty(settings)?)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        drop(file);
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            use windows_sys::Win32::{
                Foundation::GetLastError,
                Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW, ReplaceFileW},
            };
            let target: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            let source: Vec<u16> = temp.as_os_str().encode_wide().chain(Some(0)).collect();
            let ok = unsafe {
                if path.exists() {
                    ReplaceFileW(
                        target.as_ptr(),
                        source.as_ptr(),
                        std::ptr::null(),
                        0,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                    )
                } else {
                    MoveFileExW(source.as_ptr(), target.as_ptr(), MOVEFILE_WRITE_THROUGH)
                }
            };
            if ok == 0 {
                return Err(
                    std::io::Error::from_raw_os_error(unsafe { GetLastError() } as i32).into(),
                );
            }
        }
        #[cfg(not(windows))]
        {
            fs::rename(&temp, path)?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}
