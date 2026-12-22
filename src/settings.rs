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
    Image {
        path: PathBuf,
    },
}
impl Wallpaper {
    /// The user's file on the wallpaper; the theme has none.
    pub fn file(&self) -> Option<(Media, &Path)> {
        match self {
            Wallpaper::Theme => None,
            Wallpaper::Video { path } => Some((Media::Video, path)),
            Wallpaper::Image { path } => Some((Media::Image, path)),
        }
    }
}

/// The kinds of files a user can put on the wallpaper, each with its own list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Media {
    Video,
    Image,
}
impl Media {
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Media::Video => &["mp4", "mkv"],
            Media::Image => &["jpg", "jpeg", "png"],
        }
    }
}

pub fn validate_file(media: Media, path: &Path) -> Result<(), SettingsError> {
    if !path.is_absolute()
        || !path.extension().is_some_and(|e| {
            media
                .extensions()
                .iter()
                .any(|known| e.eq_ignore_ascii_case(known))
        })
        || !path.is_file()
        || path.metadata()?.len() == 0
    {
        return Err(format!(
            "Choose an existing, nonempty local .{} file using an absolute path",
            media.extensions().join(", .")
        )
        .into());
    }
    Ok(())
}
/// How a still picture is placed on a screen with a different shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PictureFit {
    /// Covers the screen and crops what sticks out.
    #[default]
    Fill,
    /// Shows the whole picture with black bars.
    Fit,
    /// Covers the screen by changing the picture's proportions.
    Stretch,
    /// Keeps the picture's own pixels, cropped or surrounded by black.
    Center,
}
impl PictureFit {
    pub const ALL: [Self; 4] = [Self::Fill, Self::Fit, Self::Stretch, Self::Center];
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
    /// The same for still pictures.
    pub images: Vec<PathBuf>,
    pub picture_fit: PictureFit,
}
impl Settings {
    pub fn files(&self, media: Media) -> &[PathBuf] {
        match media {
            Media::Video => &self.videos,
            Media::Image => &self.images,
        }
    }
    fn files_mut(&mut self, media: Media) -> &mut Vec<PathBuf> {
        match media {
            Media::Video => &mut self.videos,
            Media::Image => &mut self.images,
        }
    }
    /// Puts `path` on the wallpaper, listing it once.
    pub fn use_file(&mut self, media: Media, path: PathBuf) {
        let files = self.files_mut(media);
        if !files.contains(&path) {
            files.push(path.clone());
        }
        self.wallpaper = match media {
            Media::Video => Wallpaper::Video { path },
            Media::Image => Wallpaper::Image { path },
        };
    }
    /// Unlists `path` without touching the file. The theme takes over if it was in use.
    pub fn remove_file(&mut self, media: Media, path: &Path) {
        self.files_mut(media).retain(|file| file != path);
        if self.wallpaper.file() == Some((media, path)) {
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
            images: Vec::new(),
            picture_fit: PictureFit::Fill,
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
    if let Some((media, path)) = settings.wallpaper.clone().file() {
        settings.use_file(media, path.to_path_buf());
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
        return Err("The lists of videos and pictures are too long to save".into());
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
