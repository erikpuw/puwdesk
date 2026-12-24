use crate::{i18n::Language, mood::Mood, themes::ThemeId};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

/// Room for lists of several thousand files.
const MAX_FILE: usize = 1 << 20;
/// How much of two files is compared at a time.
const BLOCK: usize = 1 << 16;

pub type SettingsError = Box<dyn Error + Send + Sync>;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Wallpaper {
    Theme {
        /// Files written before there was a second theme do not name one.
        #[serde(default)]
        id: ThemeId,
    },
    Video {
        path: PathBuf,
    },
    Image {
        path: PathBuf,
    },
}
impl Default for Wallpaper {
    fn default() -> Self {
        Self::theme(ThemeId::default())
    }
}
impl Wallpaper {
    pub fn theme(id: ThemeId) -> Self {
        Self::Theme { id }
    }
    pub fn theme_id(&self) -> Option<ThemeId> {
        match self {
            Self::Theme { id } => Some(*id),
            _ => None,
        }
    }
    /// The user's file on the wallpaper; a theme has none.
    pub fn file(&self) -> Option<(Media, &Path)> {
        match self {
            Wallpaper::Theme { .. } => None,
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

impl Wallpaper {
    /// A theme is a small game drawn by shaders, so it runs on the high-performance GPU (a discrete card when
    /// there is one); a video is decoded by fixed-function hardware and stays on the power-saving GPU.
    pub fn wants_fast_gpu(&self) -> bool {
        self.theme_id().is_some()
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
/// The files directly inside `folder` that `media` can use, by name.
pub fn folder_files(media: Media, folder: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = fs::read_dir(folder)?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| validate_file(media, path).is_ok())
        .collect();
    files.sort_by_cached_key(|path| path.to_string_lossy().to_lowercase());
    Ok(files)
}
fn same_content(a: &Path, b: &Path) -> std::io::Result<bool> {
    let (mut a, mut b) = (
        BufReader::with_capacity(BLOCK, File::open(a)?),
        BufReader::with_capacity(BLOCK, File::open(b)?),
    );
    loop {
        let (left, right) = (a.fill_buf()?, b.fill_buf()?);
        let count = left.len().min(right.len());
        if left[..count] != right[..count] || (count == 0 && left.len() != right.len()) {
            return Ok(false);
        }
        if count == 0 {
            return Ok(true);
        }
        a.consume(count);
        b.consume(count);
    }
}
/// The files a list already holds, to recognize copies under any name.
pub struct Known {
    paths: HashSet<String>,
    by_size: HashMap<u64, Vec<PathBuf>>,
}
impl Known {
    pub fn new(listed: &[PathBuf]) -> Self {
        let mut known = Self {
            paths: HashSet::new(),
            by_size: HashMap::new(),
        };
        for path in listed {
            known.insert(path);
        }
        known
    }
    fn insert(&mut self, path: &Path) {
        self.paths.insert(path.to_string_lossy().to_lowercase());
        if let Ok(info) = path.metadata() {
            let same_size = self.by_size.entry(info.len()).or_default();
            same_size.push(path.to_path_buf());
        }
    }
    /// The listed file with the same content as `path`.
    pub fn copy_of(&self, path: &Path) -> Option<&Path> {
        let same_size = self.by_size.get(&path.metadata().ok()?.len())?;
        same_size
            .iter()
            .find(|listed| same_content(listed, path).unwrap_or(false))
            .map(PathBuf::as_path)
    }
    /// True the first time a file with this content is seen.
    pub fn add(&mut self, path: &Path) -> bool {
        let listed = self.paths.contains(&path.to_string_lossy().to_lowercase());
        if listed || self.copy_of(path).is_some() {
            return false;
        }
        self.insert(path);
        true
    }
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

/// The choices each theme keeps for itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ThemeOptions {
    pub interaction: bool,
    pub reduced_motion: bool,
    /// The old man of Fishing Island finds work by himself; other themes have no use for it.
    pub auto_work: bool,
    pub mood: Mood,
}
impl Default for ThemeOptions {
    fn default() -> Self {
        Self {
            interaction: true,
            reduced_motion: false,
            auto_work: true,
            mood: Mood::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub language: Language,
    /// Floating Garden's options; they sit here because they predate the other themes.
    pub interaction: bool,
    pub reduced_motion: bool,
    pub floating_garden: Mood,
    pub fishing_island: ThemeOptions,
    pub wallpaper: Wallpaper,
    /// Videos offered in the settings window; the files stay where the user keeps them.
    pub videos: Vec<PathBuf>,
    /// The same for still pictures.
    pub images: Vec<PathBuf>,
    pub picture_fit: PictureFit,
}
impl Settings {
    /// What a new user starts with: the picture shipped in `app_folder` is already in the list.
    pub fn first_run(app_folder: &Path) -> Self {
        let mut settings = Self::default();
        let picture = app_folder.join("pictures").join("Saigon.jpg");
        if validate_file(Media::Image, &picture).is_ok() {
            settings.images.push(picture);
        }
        settings
    }
    pub fn options(&self, theme: ThemeId) -> ThemeOptions {
        match theme {
            ThemeId::FloatingGarden => ThemeOptions {
                interaction: self.interaction,
                reduced_motion: self.reduced_motion,
                mood: self.floating_garden,
                ..ThemeOptions::default()
            },
            ThemeId::FishingIsland => self.fishing_island,
        }
    }
    pub fn set_options(&mut self, theme: ThemeId, options: ThemeOptions) {
        match theme {
            ThemeId::FloatingGarden => {
                self.interaction = options.interaction;
                self.reduced_motion = options.reduced_motion;
                self.floating_garden = options.mood;
            }
            ThemeId::FishingIsland => self.fishing_island = options,
        }
    }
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
    /// Lists `paths` without the ones already there; the wallpaper stays.
    pub fn add_files(&mut self, media: Media, paths: Vec<PathBuf>) {
        let files = self.files_mut(media);
        let known: HashSet<PathBuf> = files.iter().cloned().collect();
        files.extend(paths.into_iter().filter(|path| !known.contains(path)));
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
    /// Unlists `path` without touching the file. The first theme takes over if it was in use.
    pub fn remove_file(&mut self, media: Media, path: &Path) {
        self.files_mut(media).retain(|file| file != path);
        if self.wallpaper.file() == Some((media, path)) {
            self.wallpaper = Wallpaper::default();
        }
    }
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::Vi,
            interaction: true,
            reduced_motion: false,
            floating_garden: Mood::default(),
            fishing_island: ThemeOptions::default(),
            wallpaper: Wallpaper::default(),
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
        return Err("Settings file exceeds 1 MiB".into());
    }
    let mut settings: Settings = serde_json::from_slice(&bytes)?;
    // Files written before the video list existed only name the current video.
    if let Some((media, path)) = settings.wallpaper.clone().file() {
        settings.use_file(media, path.to_path_buf());
    }
    Ok(settings)
}
pub fn save_settings(path: &Path, settings: &Settings) -> Result<(), SettingsError> {
    // Preserve an existing malformed file so a normal UI toggle cannot destroy it.
    if path.exists() {
        load_settings(path)?;
    }
    let mut bytes = serde_json::to_vec_pretty(settings)?;
    bytes.push(b'\n');
    if bytes.len() > MAX_FILE {
        return Err("The lists of videos and pictures are too long to save".into());
    }
    replace_file(path, &bytes)
}
/// Writes `bytes` beside `path` first, so a crash never leaves a half-written file in its place.
pub(crate) fn replace_file(path: &Path, bytes: &[u8]) -> Result<(), SettingsError> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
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
        file.write_all(bytes)?;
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
