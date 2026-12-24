pub mod fishing_island;
pub mod floating_garden;
pub mod weather;

use crate::{audio::Heard, i18n::Language, settings::ThemeOptions};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

/// The themes shipped with puwdesk, in the order the settings window lists them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeId {
    #[default]
    FloatingGarden,
    FishingIsland,
}
impl ThemeId {
    pub const ALL: [Self; 2] = [Self::FloatingGarden, Self::FishingIsland];

    /// File stem of the theme's pack in the `themes` folder next to puwdesk.exe.
    pub fn pack(self) -> &'static str {
        match self {
            Self::FloatingGarden => floating_garden::PACK,
            Self::FishingIsland => fishing_island::PACK,
        }
    }
    /// Shader entry points and their targets, compiled into the pack.
    pub fn shaders(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::FloatingGarden => &floating_garden::SHADERS,
            Self::FishingIsland => &fishing_island::SHADERS,
        }
    }
    /// Where the theme's `extension` file ships: the pack itself, or its `png` preview.
    pub fn file(self, extension: &str) -> Result<PathBuf, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        Ok(exe
            .parent()
            .ok_or("Cannot locate the puwdesk folder")?
            .join("themes")
            .join(format!("{}.{extension}", self.pack())))
    }
    /// Frames per second. The island covers the whole screen with water, which costs far more per
    /// frame than the garden, and its slow motion looks the same at half the rate.
    pub fn frame_rate(self) -> u32 {
        match self {
            Self::FloatingGarden => 60,
            Self::FishingIsland => 30,
        }
    }
}

/// A screen in pixels, with a point on it.
#[derive(Clone, Copy)]
pub struct Touch {
    pub size: [u32; 2],
    pub at: [f32; 2],
}
impl Touch {
    pub fn inside(&self) -> bool {
        (0..2).all(|i| (0. ..self.size[i] as f32).contains(&self.at[i]))
    }
}

/// What one screen plays.
#[derive(Clone)]
pub enum Scene {
    Garden {
        scene: Box<floating_garden::scene::Scene>,
        /// Where the pointer was last frame, in painting coordinates.
        last: Option<[f32; 2]>,
    },
    Island(fishing_island::Scene),
}
impl Scene {
    /// `data` is the folder a theme may keep its progress in.
    pub fn new(theme: ThemeId, data: &Path) -> Self {
        match theme {
            ThemeId::FloatingGarden => Self::Garden {
                scene: Box::default(),
                last: None,
            },
            ThemeId::FishingIsland => Self::Island(fishing_island::Scene::open(data)),
        }
    }
    /// The same theme on one more screen: a garden of its own, or another view of the one island.
    pub fn beside(&self) -> Self {
        match self {
            Self::Garden { .. } => Self::Garden {
                scene: Box::default(),
                last: None,
            },
            Self::Island(island) => Self::Island(island.beside()),
        }
    }
    pub fn theme(&self) -> ThemeId {
        match self {
            Self::Garden { .. } => ThemeId::FloatingGarden,
            Self::Island(_) => ThemeId::FishingIsland,
        }
    }
    pub fn update(
        &mut self,
        dt: Duration,
        pointer: Option<Touch>,
        options: ThemeOptions,
        language: Language,
    ) {
        match self {
            Self::Garden { scene, last } => {
                let position = pointer.and_then(garden_point);
                let seconds = dt.as_secs_f32();
                let velocity = position
                    .zip(*last)
                    .filter(|_| seconds > 0.0001)
                    .map(|(now, last)| [0, 1].map(|i| (now[i] - last[i]) / seconds))
                    .unwrap_or_default();
                *last = position;
                scene.reduced_motion = options.reduced_motion;
                scene.mood = options.mood;
                scene.update(
                    dt,
                    position.map(|position| floating_garden::scene::PointerInput {
                        position,
                        velocity,
                    }),
                );
            }
            Self::Island(island) => {
                island.update(dt, pointer.filter(Touch::inside), options, language)
            }
        }
    }
    /// How this screen sounds now, and what happened on it since the last call.
    pub fn take_sounds(&mut self) -> Heard {
        match self {
            Self::Garden { scene, .. } => scene.take_sounds(),
            Self::Island(island) => island.take_sounds(),
        }
    }
    /// A left click; true while it started a drag that must be captured.
    pub fn click(&mut self, touch: Touch) -> bool {
        match self {
            Self::Garden { scene, .. } => garden_point(touch).is_some_and(|uv| scene.click(uv)),
            Self::Island(island) => {
                island.click(touch);
                false
            }
        }
    }
    pub fn release(&mut self, touch: Touch) {
        if let Self::Garden { scene, .. } = self {
            scene.release(garden_point(touch));
        }
    }
    pub fn dragging(&self) -> bool {
        matches!(self, Self::Garden { scene, .. } if scene.dragging())
    }
    pub fn cancel_drag(&mut self) {
        if let Self::Garden { scene, .. } = self {
            scene.cancel_drag();
        }
    }
    /// The wallpaper stopped moving: forget the pointer and keep what was earned.
    pub fn pause(&mut self) {
        match self {
            Self::Garden { last, .. } => *last = None,
            Self::Island(island) => island.pause(),
        }
    }
}

fn garden_point(touch: Touch) -> Option<[f32; 2]> {
    floating_garden::scene::scene_uv(touch.size[0], touch.size[1], touch.at)
}

/// The next number from 0 to 1 of a small random sequence; `seed` must not be 0.
pub(crate) fn random_unit(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed as f32 / u32::MAX as f32
}
