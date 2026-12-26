//! "Bà Nà Hills – Cầu Vàng": the bridge on its two stone hands, through the day and the weather.

pub mod light;

use super::{Touch, random_unit, weather::Weather};
use crate::{
    audio::{Air, Cue, Heard},
    mood::TimeOfDay,
    settings::ThemeOptions,
};
use bytemuck::{Pod, Zeroable};
use light::{Light, mix};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// File stem of this theme's pack in the `themes` folder next to puwdesk.exe.
pub const PACK: &str = "ba-na-hills";
/// Shader entry points and their targets.
pub const SHADERS: [(&str, &str); 4] = [
    ("vs_full", "vs_5_0"),
    ("fs_cloud", "ps_5_0"),
    ("fs_scene", "ps_5_0"),
    ("fs_copy", "ps_5_0"),
];
/// Pictures of the pack in shader register order. What one pass draws for the next takes the
/// register after them.
pub const TEXTURES: [&str; 9] = [
    "day", "flat", "far", "mask", "form", "lamp", "extra", "noise", "bolt",
];

/// Seconds after which the shader's clocks start over. Its speeds are chosen so that nobody sees it.
const ROUND: f32 = 10_000.;
/// How many strikes the lightning picture holds.
const STRIKES: f32 = 4.;

/// What the shader reads each frame, in the order of `scene.hlsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Uniform {
    size: [f32; 2],
    corner: [f32; 2],
    zoom: f32,
    blur: f32,
    time: f32,
    drift: f32,
    air: [f32; 4],
    cover: f32,
    streaks: f32,
    lean: [f32; 2],
    sway: [f32; 4],
    sun: [f32; 3],
    lamps: f32,
    sun_color: [f32; 3],
    evened: f32,
    sky_top: [f32; 3],
    photo_sky: f32,
    horizon: [f32; 3],
    stars: f32,
    haze: [f32; 3],
    rays: f32,
    near: [f32; 3],
    flash: f32,
    far: [f32; 3],
    bolt_at: f32,
    cloud_lit: [f32; 3],
    bolt_kind: f32,
    cloud_shade: [f32; 3],
    unused: f32,
    key: [f32; 4],
}

#[derive(Clone)]
pub struct Scene {
    weather: Weather,
    /// Seconds, for the weather and for what moves; the second stands still for reduced motion.
    clock: f32,
    time: f32,
    /// Runs faster while the wind blows.
    drift: f32,
    /// How far gusts and rustling have moved. Summed up, for with the hours a change of wind would
    /// otherwise throw the trees about.
    gusts: f32,
    rustle: f32,
    lean: [f32; 2],
    hour: f32,
    calm: bool,
    cues: Vec<Cue>,
}
impl Default for Scene {
    fn default() -> Self {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        Self::new(since.map_or(1, |t| t.as_nanos() as u32))
    }
}
impl Scene {
    pub fn new(seed: u32) -> Self {
        let mut seed = seed.max(1);
        let start = random_unit(&mut seed) * ROUND;
        Self {
            weather: Weather::with_fog(seed),
            clock: 0.,
            time: start,
            drift: start,
            gusts: 0.,
            rustle: 0.,
            lean: [0.; 2],
            hour: super::local_hour(),
            calm: false,
            cues: Vec::new(),
        }
    }
    pub fn update(&mut self, dt: Duration, pointer: Option<Touch>, options: ThemeOptions) {
        let dt = dt.as_secs_f32().min(0.1);
        self.calm = options.reduced_motion;
        self.hour = hour(options.mood.time).unwrap_or_else(super::local_hour);
        self.clock += dt;
        if self.clock >= ROUND {
            self.clock -= ROUND;
            self.weather.rewind(ROUND);
        }
        self.weather.choose(options.mood.sky, self.clock);
        let struck = self.weather.struck();
        self.weather.update(self.clock, self.calm);
        // A clock that starts over moves the last strike too, but only backwards.
        if self.weather.struck() > struck {
            self.cues.push(Cue::Thunder);
        }
        if self.calm {
            self.lean = [0.; 2];
            return;
        }
        let [wind, ..] = self.air();
        self.time = (self.time + dt) % ROUND;
        self.drift = (self.drift + dt * (1. + wind * 5.)) % ROUND;
        self.gusts = (self.gusts + dt * (0.018 + 0.05 * wind)).fract();
        self.rustle = (self.rustle + dt * (1. + wind * 2.2)) % ROUND;
        let aim = match pointer {
            Some(touch) if touch.inside() => {
                let at = |i: usize| touch.at[i] / touch.size[i] as f32 - 0.5;
                [at(0) * 14., at(1) * 5.]
            }
            // It is on another screen.
            Some(_) => self.lean,
            None => [0.; 2],
        };
        let follow = 1. - (-dt / 0.7).exp();
        for (lean, aim) in self.lean.iter_mut().zip(aim) {
            *lean += (aim - *lean) * follow;
        }
    }
    /// Wind, rain, storm and fog as they look here: the air never stands quite still up on the
    /// mountain, and rain brings a little mist along.
    fn air(&self) -> [f32; 4] {
        let [_, rain, storm, fog] = self.weather.levels(self.clock);
        [
            0.18 - 0.06 * fog + 0.24 * rain + 0.58 * storm,
            rain,
            storm,
            fog + 0.16 * rain + 0.04 * storm,
        ]
    }
    /// What a screen of `size` pixels shows now.
    pub fn uniform(&self, size: [u32; 2]) -> Uniform {
        let (zoom, corner) = view(size);
        let air = self.air();
        let [_, rain, storm, fog] = self.weather.levels(self.clock);
        let light = Light::at(self.hour).under(air);
        let [bolt, shape, ..] = self.weather.bolt(self.clock, self.calm);
        Uniform {
            size: size.map(|v| v.max(1) as f32),
            corner,
            zoom,
            // Only a screen clearly smaller than the photograph needs its smaller levels.
            blur: (zoom.log2() - 0.1).max(0.),
            time: self.time,
            drift: self.drift,
            air,
            cover: 0.4 + 0.34 * fog + 0.28 * rain + 0.22 * storm,
            streaks: if self.calm { 0. } else { rain },
            lean: self.lean,
            sway: [
                self.gusts,
                (self.rustle * 0.031).fract(),
                (self.rustle * 0.023).fract(),
                0.,
            ],
            sun: light.sun,
            lamps: light.lamps,
            sun_color: light.sun_color,
            evened: light.evened,
            sky_top: light.sky_top,
            photo_sky: light.photo_sky,
            horizon: light.horizon,
            stars: light.stars,
            haze: light.haze,
            rays: light.rays,
            near: light.near,
            flash: self.weather.flash(self.clock, self.calm),
            far: light.far,
            bolt_at: mix(155., 1345., bolt),
            cloud_lit: light.cloud_lit,
            bolt_kind: shape.floor() % STRIKES,
            cloud_shade: light.cloud_shade,
            unused: 0.,
            key: [light.key[0], light.key[1], light.key[2], 0.],
        }
    }
    /// How the mountain sounds now, and what happened since the last call.
    pub fn take_sounds(&mut self) -> Heard {
        let [wind, rain, ..] = self.weather.levels(self.clock);
        Heard {
            air: Air {
                wind,
                rain,
                day: 1. - Light::at(self.hour).lamps,
                bees: 0.,
            },
            cues: std::mem::take(&mut self.cues),
        }
    }
}

/// The hour a chosen time of day stands still at; none while it follows the clock.
fn hour(time: TimeOfDay) -> Option<f32> {
    match time {
        TimeOfDay::Clock => None,
        TimeOfDay::Morning => Some(8.),
        TimeOfDay::Noon => Some(12.),
        TimeOfDay::Afternoon => Some(17.5),
        TimeOfDay::Evening => Some(18.6),
        TimeOfDay::Night => Some(22.),
    }
}

/// The size to draw at for a screen of `size` pixels. The photograph holds no more detail than this,
/// so larger screens get it enlarged.
pub fn drawn_size(size: [u32; 2]) -> [u32; 2] {
    const LONGEST: u32 = 2560;
    let longest = size[0].max(size[1]);
    if longest <= LONGEST {
        return size;
    }
    size.map(|side| (side * LONGEST / longest).max(1))
}

/// Photo pixels per screen pixel, and the place in the photograph at the screen's left top corner.
/// The photograph covers the screen; tall screens keep both hands in view.
fn view([width, height]: [u32; 2]) -> (f32, [f32; 2]) {
    let (width, height) = (width.max(1) as f32, height.max(1) as f32);
    let zoom = (1926. / width).min(1126. / height);
    let left = if width * zoom < 1500. {
        (1130. - width * zoom / 2.).max(4.)
    } else {
        1928. - width * zoom
    };
    (zoom, [left, (1131. - height * zoom).clamp(8., 60.)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mood::{Mood, Sky};

    fn options(sky: Sky) -> ThemeOptions {
        ThemeOptions {
            mood: Mood {
                time: TimeOfDay::Noon,
                sky,
                ..Mood::default()
            },
            ..ThemeOptions::default()
        }
    }
    const TICK: Duration = Duration::from_millis(33);

    #[test]
    fn the_photograph_covers_screens_of_every_shape() {
        for size in [
            [1920, 1080],
            [3440, 1440],
            [1080, 1920],
            [1366, 768],
            [3840, 2160],
        ] {
            let (zoom, [left, top]) = view(size);
            let [right, bottom] = [left + size[0] as f32 * zoom, top + size[1] as f32 * zoom];
            assert!(
                left >= 0. && top >= 0. && right <= 2000. && bottom <= 1332.,
                "{size:?}"
            );
        }
    }

    #[test]
    fn only_screens_finer_than_the_photograph_are_drawn_smaller() {
        for (size, drawn) in [
            ([1920, 1080], [1920, 1080]),
            ([1080, 1920], [1080, 1920]),
            ([2560, 1440], [2560, 1440]),
            ([3440, 1440], [2560, 1071]),
            ([3840, 2160], [2560, 1440]),
            ([2160, 3840], [1440, 2560]),
        ] {
            assert_eq!(drawn_size(size), drawn);
        }
    }

    #[test]
    fn each_weather_looks_as_it_was_designed() {
        // Wind, rain, storm, fog and how much of the sky is covered.
        for (sky, look) in [
            (Sky::Clear, [0.18, 0., 0., 0., 0.40]),
            (Sky::Fog, [0.12, 0., 0., 1., 0.74]),
            (Sky::Rain, [0.42, 1., 0., 0.16, 0.68]),
            (Sky::Storm, [1., 1., 1., 0.20, 0.90]),
        ] {
            let mut scene = Scene::new(3);
            for _ in 0..200 {
                scene.update(TICK, None, options(sky));
            }
            let now = scene.uniform([1920, 1080]);
            let [a, b, c, d] = now.air;
            for (now, look) in [a, b, c, d, now.cover].into_iter().zip(look) {
                assert!((now - look).abs() < 1e-4, "{sky:?}: {now} is not {look}");
            }
        }
    }

    #[test]
    fn a_change_of_wind_never_throws_the_trees_about() {
        let mut scene = Scene::new(3);
        for _ in 0..40_000 {
            scene.update(Duration::from_millis(100), None, options(Sky::Clear));
        }
        let mut last = scene.uniform([1920, 1080]).sway;
        for _ in 0..300 {
            scene.update(TICK, None, options(Sky::Storm));
            let now = scene.uniform([1920, 1080]).sway;
            for (a, b) in last.iter().zip(now) {
                let step = (b - a).abs();
                assert!(step.min(1. - step) < 0.005, "{last:?} to {now:?}");
            }
            last = now;
        }
    }

    #[test]
    fn reduced_motion_holds_the_view_still_in_a_storm() {
        let calm = ThemeOptions {
            reduced_motion: true,
            ..options(Sky::Storm)
        };
        let mut scene = Scene::new(3);
        let pointer = Touch {
            size: [1920, 1080],
            at: [1900., 1000.],
        };
        for _ in 0..200 {
            scene.update(TICK, Some(pointer), calm);
        }
        let before = scene.uniform([1920, 1080]);
        for _ in 0..3000 {
            scene.update(TICK, Some(pointer), calm);
            let now = scene.uniform([1920, 1080]);
            assert_eq!(bytemuck::bytes_of(&now), bytemuck::bytes_of(&before));
        }
        assert_eq!(before.streaks, 0.);
        assert!(scene.take_sounds().cues.is_empty());
    }

    #[test]
    fn thunder_follows_lightning_and_the_clocks_start_over_unnoticed() {
        let mut scene = Scene::new(3);
        let (mut flashes, mut thunder, mut lit) = (0, 0, false);
        // Long enough for every clock to pass the seam.
        for _ in 0..110_000 {
            scene.update(Duration::from_millis(100), None, options(Sky::Storm));
            let now = scene.uniform([1920, 1080]);
            assert!((0. ..ROUND).contains(&now.time) && (0. ..ROUND).contains(&now.drift));
            assert!((0. ..STRIKES).contains(&now.bolt_kind));
            flashes += (now.flash > 0. && !lit) as usize;
            lit = now.flash > 0.;
            thunder += scene.take_sounds().cues.len();
        }
        assert!(thunder > 100 && flashes >= thunder, "{flashes} {thunder}");
    }

    #[test]
    fn the_distance_follows_the_pointer_and_returns() {
        let mut scene = Scene::new(3);
        let touch = |x| Touch {
            size: [1920, 1080],
            at: [x, 540.],
        };
        for _ in 0..200 {
            scene.update(TICK, Some(touch(1919.)), options(Sky::Clear));
        }
        let leaned = scene.lean[0];
        assert!((leaned - 7.).abs() < 0.1);
        // On another screen the pointer moves nothing here.
        scene.update(TICK, Some(touch(2500.)), options(Sky::Clear));
        assert_eq!(scene.lean[0], leaned);
        for _ in 0..200 {
            scene.update(TICK, None, options(Sky::Clear));
        }
        assert!(scene.lean[0].abs() < 0.1);
    }
}
