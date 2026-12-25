//! "Câu cá": an old man, his pier, his garden and his pond on an island.

pub mod atlas;
mod crabs;
pub mod data;
pub mod game;
pub mod maps;
mod route;
pub mod save;
pub mod terrain;
pub mod view;
mod yard;

use super::Touch;
use crate::{
    audio::{Air, Heard},
    i18n::Language,
    mood::TimeOfDay,
    settings::ThemeOptions,
};
use game::{Game, Now};
use save::Progress;
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use terrain::{H, Point, W};
use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};

pub const PACK: &str = "fishing-island";
/// Shader entry points and their targets.
pub const SHADERS: [(&str, &str); 9] = [
    ("vs_full", "vs_5_0"),
    ("fs_ground", "ps_5_0"),
    ("fs_sea", "ps_5_0"),
    ("fs_spread", "ps_5_0"),
    ("vs_quad", "vs_5_0"),
    ("fs_sprite", "ps_5_0"),
    ("fs_shade", "ps_5_0"),
    ("fs_glow", "ps_5_0"),
    ("fs_pond", "ps_5_0"),
];
/// Pictures of the pack: the ground, its light and its height, then the atlases.
pub const TEXTURES: [&str; 6] = [
    "land",
    "landLight",
    "landHeight",
    "color",
    "light",
    "shadow",
];

struct Shared {
    game: Game,
    /// How long the island has been played, in seconds.
    clock: f64,
    file: PathBuf,
}
/// One screen's view of the island, which all screens share.
#[derive(Clone)]
pub struct Scene {
    shared: Rc<RefCell<Shared>>,
    /// This view's own clock: whichever is ahead moves the island, so it never runs twice as fast.
    clock: f64,
    /// Where the pointer is, in scene points.
    pointer: Option<Point>,
}
impl Scene {
    pub fn open(data: &Path) -> Self {
        let file = data.join(save::FILE);
        let now = now();
        Self {
            shared: Rc::new(RefCell::new(Shared {
                game: Game::new(Progress::load(&file), now, now.unix as u32),
                clock: 0.,
                file,
            })),
            clock: 0.,
            pointer: None,
        }
    }
    pub fn beside(&self) -> Self {
        Self {
            shared: self.shared.clone(),
            clock: self.shared.borrow().clock,
            pointer: None,
        }
    }
    pub fn update(
        &mut self,
        dt: Duration,
        pointer: Option<Touch>,
        options: ThemeOptions,
        language: Language,
    ) {
        self.pointer = pointer.map(scene_point);
        self.clock += dt.as_secs_f64();
        let mut shared = self.shared.borrow_mut();
        let ahead = self.clock - shared.clock;
        if ahead <= 0. {
            return;
        }
        shared.clock = self.clock;
        shared.game.language = language;
        shared.game.reduced_motion = options.reduced_motion;
        shared.game.auto_work = options.auto_work;
        shared.game.sky = options.mood.sky;
        let mut now = now();
        // Only the light and his day follow the choice; plants keep to the real clock.
        now.hour = hour(options.mood.time).unwrap_or(now.hour);
        shared.game.update(ahead as f32, now);
        if shared.game.unsaved {
            shared.save();
        }
    }
    /// What this screen shows now; `measure` tells how wide a text will be.
    pub fn frame(
        &self,
        size: [u32; 2],
        measure: &mut dyn FnMut(&str, view::Font) -> f32,
    ) -> view::Frame {
        view::draw(
            &mut self.shared.borrow_mut().game,
            size,
            self.pointer,
            measure,
        )
    }
    pub fn language(&self) -> Language {
        self.shared.borrow().game.language
    }
    /// How the island sounds now, and what happened on it since any screen last asked.
    pub fn take_sounds(&mut self) -> Heard {
        let game = &mut self.shared.borrow_mut().game;
        let [wind, rain, ..] = game.air();
        Heard {
            air: Air {
                wind,
                rain,
                ..Air::default()
            },
            cues: std::mem::take(&mut game.cues),
        }
    }
    pub fn click(&mut self, touch: Touch) {
        self.shared.borrow_mut().game.press(scene_point(touch));
    }
    pub fn pause(&mut self) {
        self.pointer = None;
        let mut shared = self.shared.borrow_mut();
        if shared.game.unsaved {
            shared.save();
        }
    }
}
impl Shared {
    fn save(&mut self) {
        self.game.unsaved = false;
        if let Err(error) = self.game.progress.save(&self.file) {
            eprintln!("Fishing island: {error}");
        }
    }
}

/// The hour a chosen time of day stands still at; none while it follows the clock. In the evening
/// he is home cooking, at night he sleeps.
fn hour(time: TimeOfDay) -> Option<f32> {
    match time {
        TimeOfDay::Clock => None,
        TimeOfDay::Morning => Some(8.),
        TimeOfDay::Noon => Some(12.),
        TimeOfDay::Afternoon => Some(17.2),
        TimeOfDay::Evening => Some(19.2),
        TimeOfDay::Night => Some(23.),
    }
}

/// Scene pixels per screen pixel and the screen point of the scene's left top corner. The scene
/// keeps to the right bottom corner, so wider screens show more sea on the left.
pub fn frame([width, height]: [u32; 2]) -> (f32, Point) {
    let (width, height) = (width.max(1) as f32, height.max(1) as f32);
    let scale = (height / H).min(width / 1240.);
    (scale, [width - W * scale, height - H * scale])
}
fn scene_point(touch: Touch) -> Point {
    let (scale, corner) = frame(touch.size);
    [0, 1].map(|i| (touch.at[i] - corner[i]) / scale)
}
fn now() -> Now {
    let unix = SystemTime::now().duration_since(UNIX_EPOCH);
    let mut local: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut local) };
    Now {
        unix: unix.map_or(0., |t| t.as_secs_f64()),
        hour: local.wHour as f32 + local.wMinute as f32 / 60. + local.wSecond as f32 / 3600.,
    }
}
