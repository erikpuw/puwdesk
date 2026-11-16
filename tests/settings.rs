use puwdesk::{
    i18n::{Language, TextKey, text},
    settings::{Settings, Wallpaper, load_settings, save_settings},
};
use std::{fs, path::PathBuf};
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "puwdesk-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn file(&self) -> PathBuf {
        self.0.join("settings.json")
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let base = std::env::temp_dir().canonicalize().unwrap();
        let target = self.0.canonicalize().unwrap();
        assert!(target.starts_with(base));
        fs::remove_dir_all(target).unwrap();
    }
}

#[test]
fn first_run_defaults_to_vietnamese_and_roundtrips_english_and_options() {
    let f = Fixture::new();
    assert_eq!(load_settings(&f.file()).unwrap(), Settings::default());
    let s = Settings {
        language: Language::En,
        interaction: false,
        reduced_motion: true,
        wallpaper: Wallpaper::Theme,
    };
    save_settings(&f.file(), &s).unwrap();
    assert_eq!(load_settings(&f.file()).unwrap(), s);
    save_settings(&f.file(), &Settings::default()).unwrap();
    assert_eq!(load_settings(&f.file()).unwrap(), Settings::default());
}

#[test]
fn old_settings_keep_theme_and_video_path_roundtrips_without_copying_the_clip() {
    let f = Fixture::new();
    fs::write(
        f.file(),
        br#"{"language":"en","interaction":false,"reduced_motion":true}"#,
    )
    .unwrap();
    assert_eq!(
        load_settings(&f.file()).unwrap().wallpaper,
        Wallpaper::Theme
    );
    let clip = f.0.join("vườn trên mây.MP4");
    fs::write(&clip, b"test path only").unwrap();
    let s = Settings {
        wallpaper: Wallpaper::Video { path: clip.clone() },
        ..Settings::default()
    };
    save_settings(&f.file(), &s).unwrap();
    assert_eq!(load_settings(&f.file()).unwrap(), s);
    assert!(puwdesk::settings::validate_video(&clip).is_ok());
    assert!(puwdesk::settings::validate_video(&f.0).is_err());
    assert!(puwdesk::settings::validate_video(std::path::Path::new("relative.mp4")).is_err());
    assert!(puwdesk::settings::validate_video(&f.0.join("missing.mp4")).is_err());
    let wrong = f.0.join("clip.txt");
    fs::write(&wrong, b"not a video").unwrap();
    assert!(puwdesk::settings::validate_video(&wrong).is_err());
}
#[test]
fn malformed_and_future_language_config_are_preserved() {
    let f = Fixture::new();
    for original in [
        b"broken json".as_slice(),
        br#"{"language":"xx"}"#.as_slice(),
    ] {
        fs::write(f.file(), original).unwrap();
        assert!(load_settings(&f.file()).is_err());
        assert!(save_settings(&f.file(), &Settings::default()).is_err());
        assert_eq!(fs::read(f.file()).unwrap(), original);
    }
}
#[test]
fn unwritable_parent_does_not_destroy_existing_file() {
    let f = Fixture::new();
    let parent = f.0.join("not-a-directory");
    fs::write(&parent, b"keep me").unwrap();
    assert!(save_settings(&parent.join("settings.json"), &Settings::default()).is_err());
    assert_eq!(fs::read(parent).unwrap(), b"keep me");
}
#[test]
fn oversized_config_is_rejected() {
    let f = Fixture::new();
    fs::write(f.file(), vec![b' '; 65537]).unwrap();
    assert!(load_settings(&f.file()).is_err());
}

#[test]
fn ui_has_readable_distinct_translations_in_both_languages() {
    for key in [
        TextKey::Title,
        TextKey::Language,
        TextKey::Interaction,
        TextKey::ReducedMotion,
        TextKey::StartWithWindows,
        TextKey::StartupFailed,
        TextKey::Hint,
        TextKey::SettingsPause,
        TextKey::OpenSettings,
        TextKey::Exit,
        TextKey::Close,
        TextKey::Error,
        TextKey::SaveFailed,
        TextKey::LoadFailed,
        TextKey::WallpaperSource,
        TextKey::Theme,
        TextKey::Video,
        TextKey::BrowseVideo,
        TextKey::NoVideo,
        TextKey::VideoFailed,
    ] {
        assert!(!text(key, Language::Vi).is_empty());
        assert!(!text(key, Language::En).is_empty());
        if !matches!(key, TextKey::Title | TextKey::Error) {
            assert_ne!(text(key, Language::Vi), text(key, Language::En));
        }
    }
}

#[test]
fn application_title_is_only_puwdesk_in_both_languages() {
    assert_eq!(text(TextKey::Title, Language::Vi), "puwdesk");
    assert_eq!(text(TextKey::Title, Language::En), "puwdesk");
}
