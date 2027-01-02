use puwdesk::{
    i18n::{Language, TextKey, text},
    mood::{Mood, Sky, TimeOfDay},
    settings::{
        Known, Media, PictureFit, Settings, ThemeOptions, Wallpaper, folder_files, load_settings,
        save_settings, validate_file,
    },
    themes::ThemeId,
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
        floating_garden: Mood {
            time: TimeOfDay::Evening,
            sky: Sky::Storm,
            music: true,
            sound: false,
        },
        ba_na_hills: ThemeOptions {
            mood: Mood {
                sky: Sky::Fog,
                ..Mood::default()
            },
            ..ThemeOptions::default()
        },
        fishing_island: ThemeOptions {
            interaction: true,
            reduced_motion: true,
            auto_work: false,
            mood: Mood::default(),
        },
        wallpaper: Wallpaper::theme(ThemeId::FishingIsland),
        videos: vec!["C:/clips/one.mp4".into()],
        images: vec!["C:/pictures/one.png".into()],
        picture_fit: PictureFit::Center,
        video_sound: true,
    };
    save_settings(&f.file(), &s).unwrap();
    assert_eq!(load_settings(&f.file()).unwrap(), s);
    save_settings(&f.file(), &Settings::default()).unwrap();
    assert_eq!(load_settings(&f.file()).unwrap(), Settings::default());
}

#[test]
fn a_theme_saved_before_there_was_a_second_one_is_floating_garden() {
    let f = Fixture::new();
    fs::write(f.file(), br#"{"wallpaper":{"kind":"theme"}}"#).unwrap();
    let mut s = load_settings(&f.file()).unwrap();
    assert_eq!(s.wallpaper.theme_id(), Some(ThemeId::FloatingGarden));
    s.wallpaper = Wallpaper::theme(ThemeId::FishingIsland);
    save_settings(&f.file(), &s).unwrap();
    assert_eq!(load_settings(&f.file()).unwrap(), s);
    fs::write(
        f.file(),
        br#"{"wallpaper":{"kind":"theme","id":"no-such-theme"}}"#,
    )
    .unwrap();
    assert!(load_settings(&f.file()).is_err());
}

#[test]
fn an_island_saved_before_the_old_man_worked_by_himself_lets_him_work() {
    let f = Fixture::new();
    fs::write(
        f.file(),
        br#"{"fishing_island":{"interaction":false,"reduced_motion":true}}"#,
    )
    .unwrap();
    let options = load_settings(&f.file())
        .unwrap()
        .options(ThemeId::FishingIsland);
    assert!(options.auto_work && options.reduced_motion && !options.interaction);
}

#[test]
fn each_theme_keeps_its_own_options() {
    let mut s = Settings::default();
    let calm = ThemeOptions {
        interaction: false,
        reduced_motion: true,
        auto_work: false,
        mood: Mood {
            sky: Sky::Rain,
            ..Mood::default()
        },
    };
    s.set_options(ThemeId::FishingIsland, calm);
    assert_eq!(s.options(ThemeId::FishingIsland), calm);
    assert_eq!(s.options(ThemeId::FloatingGarden), ThemeOptions::default());
    s.set_options(ThemeId::FloatingGarden, calm);
    assert!(!s.interaction && s.reduced_motion);
}

#[test]
fn a_new_user_finds_the_shipped_picture_in_the_list_and_the_theme_running() {
    let f = Fixture::new();
    assert_eq!(Settings::first_run(&f.0), Settings::default());
    let picture = f.0.join("pictures").join("Saigon.jpg");
    fs::create_dir(f.0.join("pictures")).unwrap();
    fs::write(&picture, b"test path only").unwrap();
    let s = Settings::first_run(&f.0);
    assert_eq!(s.files(Media::Image), [picture]);
    assert_eq!(s.wallpaper, Wallpaper::default());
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
        load_settings(&f.file()).unwrap().picture_fit,
        PictureFit::Fill
    );
    assert_eq!(
        load_settings(&f.file()).unwrap().wallpaper,
        Wallpaper::default()
    );
    let clip = f.0.join("vườn trên mây.MP4");
    fs::write(&clip, b"test path only").unwrap();
    let mut s = Settings::default();
    s.use_file(Media::Video, clip.clone());
    save_settings(&f.file(), &s).unwrap();
    assert_eq!(load_settings(&f.file()).unwrap(), s);
    assert!(validate_file(Media::Video, &clip).is_ok());
    assert!(validate_file(Media::Video, &f.0).is_err());
    assert!(validate_file(Media::Video, std::path::Path::new("relative.mp4")).is_err());
    assert!(validate_file(Media::Video, &f.0.join("missing.mp4")).is_err());
    let mkv = f.0.join("clip.mkv");
    fs::write(&mkv, b"test path only").unwrap();
    assert!(validate_file(Media::Video, &mkv).is_ok());
    let wrong = f.0.join("clip.txt");
    fs::write(&wrong, b"not a video").unwrap();
    assert!(validate_file(Media::Video, &wrong).is_err());
}

#[test]
fn a_video_saved_before_the_list_existed_is_listed_on_load() {
    let f = Fixture::new();
    fs::write(
        f.file(),
        br#"{"wallpaper":{"kind":"video","path":"C:/clips/old.mp4"}}"#,
    )
    .unwrap();
    assert_eq!(
        load_settings(&f.file()).unwrap().videos,
        [PathBuf::from("C:/clips/old.mp4")]
    );
}

#[test]
fn videos_are_listed_once_and_removing_the_playing_one_returns_to_the_theme() {
    let (a, b) = (PathBuf::from("C:/a.mp4"), PathBuf::from("C:/b.mp4"));
    let mut s = Settings::default();
    s.use_file(Media::Video, a.clone());
    s.use_file(Media::Video, b.clone());
    s.use_file(Media::Video, a.clone());
    assert_eq!(s.videos, [a.clone(), b.clone()]);
    s.remove_file(Media::Video, &b);
    assert_eq!(s.wallpaper, Wallpaper::Video { path: a.clone() });
    s.remove_file(Media::Video, &a);
    assert_eq!(s.wallpaper, Wallpaper::default());
    assert!(s.videos.is_empty());
}

#[test]
fn pictures_have_their_own_list_and_file_types() {
    let f = Fixture::new();
    let (picture, clip) = (f.0.join("đồi chè.JPEG"), f.0.join("clip.mp4"));
    for path in [&picture, &clip] {
        fs::write(path, b"test path only").unwrap();
    }
    assert!(validate_file(Media::Image, &picture).is_ok());
    assert!(validate_file(Media::Video, &picture).is_err());
    assert!(validate_file(Media::Image, &clip).is_err());
    let mut s = Settings::default();
    s.use_file(Media::Video, clip.clone());
    s.use_file(Media::Image, picture.clone());
    assert_eq!(s.wallpaper.file(), Some((Media::Image, picture.as_path())));
    save_settings(&f.file(), &s).unwrap();
    assert_eq!(load_settings(&f.file()).unwrap(), s);
    s.remove_file(Media::Image, &picture);
    assert_eq!(s.wallpaper, Wallpaper::default());
    assert_eq!(
        (s.files(Media::Video), s.files(Media::Image)),
        ([clip].as_slice(), [].as_slice())
    );
}

#[test]
fn a_folder_adds_its_usable_files_once_by_name_and_keeps_the_wallpaper() {
    let f = Fixture::new();
    for name in ["b.PNG", "A.jpg", "clip.mp4", "notes.txt"] {
        fs::write(f.0.join(name), b"x").unwrap();
    }
    fs::write(f.0.join("empty.jpg"), b"").unwrap();
    fs::create_dir(f.0.join("inner.jpg")).unwrap();
    fs::write(f.0.join("inner.jpg/deep.jpg"), b"x").unwrap();
    let found = folder_files(Media::Image, &f.0).unwrap();
    assert_eq!(found, [f.0.join("A.jpg"), f.0.join("b.PNG")]);
    let mut s = Settings::default();
    s.use_file(Media::Image, f.0.join("b.PNG"));
    let before = s.wallpaper.clone();
    s.add_files(Media::Image, found);
    assert_eq!(s.images, [f.0.join("b.PNG"), f.0.join("A.jpg")]);
    assert_eq!(s.wallpaper, before);
    assert!(folder_files(Media::Image, &f.0.join("missing")).is_err());
}

#[test]
fn copies_are_recognized_by_content_under_any_name() {
    let f = Fixture::new();
    let file = |name: &str, content: &[u8]| {
        let path = f.0.join(name);
        fs::write(&path, content).unwrap();
        path
    };
    let long = vec![7u8; 200_000];
    let mut changed_end = long.clone();
    changed_end[199_999] = 8;
    let listed = file("one.jpg", &long);
    let gone = f.0.join("gone.jpg");
    let mut known = Known::new(&[listed.clone(), gone]);
    assert!(!known.add(&f.0.join("ONE.JPG")));
    assert_eq!(
        known.copy_of(&file("copy.png", &long)),
        Some(listed.as_path())
    );
    assert!(!known.add(&f.0.join("copy.png")));
    let other = file("other.jpg", &changed_end);
    assert!(known.add(&other));
    assert!(!known.add(&file("other copy.jpg", &changed_end)));
    assert!(known.add(&file("short.jpg", &long[1..])));
}

#[test]
fn a_list_too_long_to_read_back_is_not_saved() {
    let f = Fixture::new();
    save_settings(&f.file(), &Settings::default()).unwrap();
    let s = Settings {
        videos: vec!["x".repeat(1_100_000).into()],
        ..Settings::default()
    };
    assert!(save_settings(&f.file(), &s).is_err());
    assert_eq!(load_settings(&f.file()).unwrap(), Settings::default());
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
    fs::write(f.file(), vec![b' '; (1 << 20) + 1]).unwrap();
    assert!(load_settings(&f.file()).is_err());
}

#[test]
fn ui_has_readable_distinct_translations_in_every_language() {
    for key in [
        TextKey::Title,
        TextKey::Language,
        TextKey::Interaction,
        TextKey::ReducedMotion,
        TextKey::StartWithWindows,
        TextKey::StartupFailed,
        TextKey::Hint,
        TextKey::General,
        TextKey::OpenSettings,
        TextKey::Exit,
        TextKey::Error,
        TextKey::SaveFailed,
        TextKey::LoadFailed,
        TextKey::AddVideo,
        TextKey::Image,
        TextKey::AddImage,
        TextKey::AddFolder,
        TextKey::EmptyFolder,
        TextKey::NothingNew,
        TextKey::RemoveFile,
        TextKey::NoVideos,
        TextKey::NoImages,
        TextKey::InUse,
        TextKey::FileMissing,
        TextKey::NoPreview,
        TextKey::VideoFailed,
        TextKey::ImageFailed,
    ] {
        for language in Language::ALL {
            assert!(!text(key, language).is_empty());
            if language != Language::En
                && !matches!(key, TextKey::Title | TextKey::Error)
                && !matches!((key, language), (TextKey::General, Language::Es))
            {
                assert_ne!(text(key, language), text(key, Language::En));
            }
        }
    }
}

#[test]
fn application_title_is_only_puwdesk_in_every_language() {
    for language in Language::ALL {
        assert_eq!(text(TextKey::Title, language), "puwdesk");
    }
}
#[test]
fn every_language_is_listed_in_order_and_survives_a_restart() {
    let f = Fixture::new();
    for (index, language) in Language::ALL.into_iter().enumerate() {
        assert_eq!(language as usize, index);
        let settings = Settings {
            language,
            ..Settings::default()
        };
        save_settings(&f.file(), &settings).unwrap();
        assert_eq!(load_settings(&f.file()).unwrap(), settings);
    }
}
