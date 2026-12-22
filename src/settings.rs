use crate::i18n::Language;
use serde::{Deserialize, Serialize};
use std::{
    error::Error,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_FILE: usize = 65536;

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
            .is_some_and(|e| e.eq_ignore_ascii_case("mp4") || e.eq_ignore_ascii_case("mkv"))
        || !path.is_file()
        || path.metadata()?.len() == 0
    {
        return Err(
            "Choose an existing, nonempty local .mp4 or .mkv file using an absolute path".into(),
        );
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
    /// Videos offered in the settings window; the files stay where the user keeps them.
    pub videos: Vec<PathBuf>,
}
impl Settings {
    /// Puts `path` on the wallpaper, listing it once.
    pub fn use_video(&mut self, path: PathBuf) {
        if !self.videos.contains(&path) {
            self.videos.push(path.clone());
        }
        self.wallpaper = Wallpaper::Video { path };
    }
    /// Unlists `path` without touching the file. The theme takes over if it was playing.
    pub fn remove_video(&mut self, path: &Path) {
        self.videos.retain(|v| v != path);
        if matches!(&self.wallpaper, Wallpaper::Video { path: current } if current == path) {
            self.wallpaper = Wallpaper::Theme;
        }
    }
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::Vi,
            interaction: true,
            reduced_motion: false,
            wallpaper: Wallpaper::Theme,
            videos: Vec::new(),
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
    file.take(MAX_FILE as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_FILE {
        return Err("Settings file exceeds 64 KiB".into());
    }
    let mut settings: Settings = serde_json::from_slice(&bytes)?;
    // Files written before the video list existed only name the current video.
    if let Wallpaper::Video { path } = settings.wallpaper.clone() {
        settings.use_video(path);
    }
    Ok(settings)
}
pub fn save_settings(path: &Path, settings: &Settings) -> Result<(), SettingsError> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    // Preserve an existing malformed file so a normal UI toggle cannot destroy it.
    if path.exists() {
        load_settings(path)?;
    }
    let mut bytes = serde_json::to_vec_pretty(settings)?;
    bytes.push(b'\n');
    if bytes.len() > MAX_FILE {
        return Err("The video list is too long to save".into());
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
        file.write_all(&bytes)?;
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
