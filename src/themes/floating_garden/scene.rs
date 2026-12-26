use crate::{
    audio::{Air, Cue, Heard},
    mood::Mood,
};
use std::time::Duration;

pub const FIREFLY_COUNT: u32 = 12;
/// Narrowest slice of the painting a screen may show, so the island is never cut off.
const MIN_ART_WIDTH: f32 = 1100. / 1672.;
/// Horizontal centre of the island in the painting; narrow screens slide toward it.
const ISLAND_CENTRE: f32 = 0.578;

#[derive(Clone, Copy)]
pub struct PointerInput {
    pub position: [f32; 2],
    pub velocity: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SceneUniform {
    pub canvas: [f32; 4],
    pub pointer: [f32; 4],
    pub particles: [[f32; 4]; 96],
    pub sprites: [super::habitat::SpriteUniform; super::habitat::SPRITE_COUNT],
    pub lighting: [f32; 4],
    pub effects: [f32; 4],
    /// Painting centre xy and size zw in pixels, from `art_rect`.
    pub art: [f32; 4],
    /// Island drift xy (art uv), comet progress, unused.
    pub island: [f32; 4],
    pub meteor: [f32; 4],
    pub comet: [f32; 4],
    pub sun: [f32; 4],
    pub clouds: [[f32; 4]; super::sky::SLOTS * 2],
    /// Weather gust (tree lean, art uv), rain, storm, lightning flash.
    pub weather: [f32; 4],
    /// Lightning bolt x (art uv), shape seed, strike progress (<0 = none), unused.
    pub bolt: [f32; 4],
}

/// How much the sky holds; each has a shader of its own that skips what is not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Day,
    Night,
    /// A meteor, a comet or a bolt of lightning is on its way.
    Rare,
}

impl SceneUniform {
    pub fn sky(&self) -> Sky {
        if [self.meteor[3], self.island[2], self.bolt[2]]
            .iter()
            .any(|progress| *progress >= 0.)
        {
            Sky::Rare
        } else if self.lighting[2] > 0.01 {
            Sky::Night
        } else {
            Sky::Day
        }
    }
    /// Whether the sun reaches through the sky; clouds of a full rain hide it.
    pub fn sun_shafts(&self) -> bool {
        self.canvas[3] < 0.5 && self.lighting[0] > 0. && self.weather[1] < 1.
    }
    /// Whether rain falls on screen; reduced motion leaves only its grey sky.
    pub fn raining(&self) -> bool {
        self.canvas[3] < 0.5 && self.weather[1] >= 0.01
    }
    pub fn particle_instances(&self) -> u32 {
        if self.lighting[2] > 0.001
            && self.canvas[3] < 0.5
            && self.effects[1..].iter().any(|v| *v > 0.001)
        {
            self.particles.len() as u32 + FIREFLY_COUNT
        } else if self.particles.iter().any(|particle| particle[2] > 0.) {
            self.particles.len() as u32
        } else {
            0
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Particle {
    position: [f32; 2],
    velocity: [f32; 2],
    life: f32,
    duration: f32,
    leaf: bool,
}

#[derive(Clone)]
pub struct Scene {
    pub reduced_motion: bool,
    pub mood: Mood,
    time: f32,
    pointer: [f32; 2],
    wind: [f32; 2],
    particles: [Particle; 96],
    seed: u32,
    wildlife: super::habitat::Wildlife,
    clock: super::daylight::LightingClock,
    firefly_visibility: [f32; 3],
    game: super::game::Game,
    events: super::sky::Events,
    weather: crate::themes::weather::Weather,
    /// Cloud drift clock: runs faster while the wind blows.
    cloud_time: f32,
    /// Seconds until the wind tears the next leaf off the canopy.
    next_leaf: f32,
    /// What happened since the sounds were last asked for.
    cues: Vec<Cue>,
}
impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}
impl Scene {
    pub fn new() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos() as u32)
            .unwrap_or(0x5729ab41)
            ^ std::process::id();
        Self {
            reduced_motion: false,
            mood: Mood::default(),
            time: 0.,
            pointer: [0.5, 0.5],
            wind: [0., 0.],
            particles: [Particle::default(); 96],
            seed: seed.max(1),
            wildlife: super::habitat::Wildlife::new(seed.rotate_left(13)),
            clock: super::daylight::LightingClock::default(),
            firefly_visibility: [1.; 3],
            game: super::game::Game::default(),
            events: super::sky::Events::new(seed.rotate_left(7)),
            weather: crate::themes::weather::Weather::new(seed.rotate_left(21)),
            cloud_time: 0.,
            next_leaf: 3.,
            cues: Vec::new(),
        }
    }
    pub fn update(&mut self, dt: Duration, pointer: Option<PointerInput>) {
        let dt = dt.as_secs_f32().min(0.1);
        self.time += dt;
        self.clock.refresh(self.mood.time);
        self.weather.choose(self.mood.sky, self.time);
        let struck = self.weather.struck();
        self.weather.update(self.time, self.reduced_motion);
        if self.weather.struck() != struck {
            self.cues.push(Cue::Thunder);
        }
        let [wind, ..] = self.weather.levels(self.time);
        self.cloud_time += dt * (1. + 2.5 * wind);
        self.next_leaf -= dt;
        if self.next_leaf <= 0. {
            let random = super::habitat::random_unit(&mut self.seed);
            self.next_leaf = 2. + random * 3.;
            if wind > 0.4 && !self.reduced_motion {
                self.wind_leaf(wind);
            }
        }
        self.wildlife.update(self.time);
        self.events
            .update(self.time, self.clock.light[2], self.reduced_motion);
        self.game.set_island(super::habitat::island_offset(
            self.time,
            self.reduced_motion,
        ));
        self.game
            .update(dt, pointer.map(|p| p.position), self.reduced_motion);
        if let Some(speed) = self.game.take_landing() {
            self.cues.push(Cue::Drop(speed));
        }
        super::daylight::fade_firefly_groups(
            &mut self.firefly_visibility,
            dt,
            pointer.map(|p| p.position),
        );
        let mut target = [0., 0.];
        if let Some(p) = pointer.filter(|p| {
            p.position
                .iter()
                .chain(p.velocity.iter())
                .all(|x| x.is_finite())
        }) {
            self.pointer = p.position.map(|x| x.clamp(-4., 4.));
            if !self.reduced_motion {
                target = p.velocity.map(|x| (x * 0.014).clamp(-0.025, 0.025));
            }
        }
        let blend = 1. - (-dt * 5.).exp();
        for (wind, target) in self.wind.iter_mut().zip(target) {
            *wind += (target - *wind) * blend;
        }
        let breeze = self.wind[0] + self.gust() * 3.;
        for (index, p) in self.particles.iter_mut().enumerate() {
            if p.leaf && self.reduced_motion {
                p.life = 0.;
            }
            if p.life <= 0. {
                continue;
            }
            p.life = (p.life - dt).max(0.);
            if !self.reduced_motion {
                let flutter = if p.leaf {
                    (self.time * 2.1 + index as f32 * 2.39996).sin() * 0.009
                } else {
                    0.
                };
                p.position[0] += (p.velocity[0] + breeze * 0.7 + flutter) * dt;
                p.position[1] += p.velocity[1] * dt;
                p.velocity[0] *= (-dt * 0.8).exp();
                p.velocity[1] += dt * if p.leaf { 0.004 } else { -0.008 };
            }
        }
    }
    pub fn click(&mut self, position: [f32; 2]) -> bool {
        if !position.iter().all(|x| x.is_finite() && x.abs() <= 4.) {
            return false;
        }
        let sprites = self.uniform(1, 1).sprites;
        let action = self.game.press(position, &sprites, &mut self.seed);
        match action {
            super::game::Action::Tree => self.cues.push(Cue::Rustle),
            super::game::Action::Bird => self.cues.push(Cue::Chirp),
            _ => {}
        }
        match action {
            super::game::Action::Tree if !self.reduced_motion => self.falling_leaves(),
            super::game::Action::Bird => self.wildlife.postpone(0, self.time),
            super::game::Action::Swarm => self.wildlife.postpone(2, self.time),
            _ => {}
        }
        if action != super::game::Action::None {
            return self.game.dragging();
        }
        let mut remaining = if self.reduced_motion { 6 } else { 14 };
        for p in &mut self.particles {
            if remaining == 0 {
                break;
            }
            if p.life > 0. {
                continue;
            }
            let random = super::habitat::random_unit(&mut self.seed);
            let angle = random * std::f32::consts::TAU;
            let duration = 0.8 + random * 1.4;
            *p = Particle {
                position,
                velocity: [angle.cos() * 0.04, angle.sin() * 0.03 - 0.02],
                life: duration,
                duration,
                leaf: false,
            };
            remaining -= 1;
        }
        false
    }
    /// How the scene sounds now, and what happened since the last call.
    pub fn take_sounds(&mut self) -> Heard {
        let [wind, rain, ..] = self.weather.levels(self.time);
        let day = self.clock.light[0];
        let visit = self.wildlife.phases(self.time)[2];
        let bees = if self.game.swarming() {
            1.
        } else if (0. ..super::habitat::VISITS[2]).contains(&visit) {
            0.35
        } else {
            0.
        };
        Heard {
            air: Air {
                wind,
                rain,
                day,
                bees: bees * self.animal_light(rain),
            },
            cues: std::mem::take(&mut self.cues),
        }
    }
    /// How well animals show; they shelter from the rain.
    fn animal_light(&self, rain: f32) -> f32 {
        if self.reduced_motion {
            0.
        } else {
            super::daylight::animal_visibility(self.clock.light[0]) * (1. - rain)
        }
    }
    /// How far the weather leans the tree and plants right now, in art uv; gusts come and go.
    fn gust(&self) -> f32 {
        if self.reduced_motion {
            return 0.;
        }
        let [wind, ..] = self.weather.levels(self.time);
        let t = self.time;
        wind * (0.006 + 0.004 * (t * 0.9).sin() + 0.0025 * (t * 2.3 + 1.).sin())
    }
    /// One leaf torn from a random spot of the canopy and carried off downwind.
    fn wind_leaf(&mut self, wind: f32) {
        let canopy = [[0.48, 0.38], [0.56, 0.34], [0.65, 0.24], [0.73, 0.31]];
        let random = super::habitat::random_unit(&mut self.seed);
        let origin = canopy[(random * 4.) as usize % 4];
        if let Some(p) = self.particles.iter_mut().find(|p| p.life <= 0.) {
            let duration = 4. + random * 2.;
            *p = Particle {
                position: [origin[0] + (random - 0.5) * 0.04, origin[1]],
                velocity: [0.03 + wind * 0.05, 0.018 + random * 0.012],
                life: duration,
                duration,
                leaf: true,
            };
        }
    }
    fn falling_leaves(&mut self) {
        let canopy = [[0.48, 0.38], [0.56, 0.34], [0.65, 0.24], [0.73, 0.31]];
        for (p, origin) in self
            .particles
            .iter_mut()
            .filter(|p| p.life <= 0.)
            .zip(canopy)
        {
            let random = super::habitat::random_unit(&mut self.seed);
            let duration = 3.5 + random * 1.5;
            *p = Particle {
                position: [origin[0] + (random - 0.5) * 0.014, origin[1]],
                velocity: [(random - 0.5) * 0.016, 0.028 + random * 0.014],
                life: duration,
                duration,
                leaf: true,
            };
        }
    }
    /// Replaces the weather cycle, for a scene that must open on a chosen spell.
    pub fn set_weather(&mut self, weather: crate::themes::weather::Weather) {
        self.weather = weather;
    }
    pub fn release(&mut self, position: Option<[f32; 2]>) {
        self.game.release(position);
    }
    pub fn dragging(&self) -> bool {
        self.game.dragging()
    }
    pub fn cancel_drag(&mut self) {
        self.game.cancel_drag();
    }
    pub fn uniform(&self, width: u32, height: u32) -> SceneUniform {
        // The visible stretch of sky in painting widths; wider than 0..1 on wide screens.
        let art = art_rect(width, height);
        let span = [
            0.5 - art[0] / art[2],
            0.5 + (width.max(1) as f32 - art[0]) / art[2],
        ];
        let gust = self.gust();
        let mut sprites = super::habitat::sprites(
            self.time,
            self.wind[0] + gust,
            self.reduced_motion,
            self.wildlife.phases(self.time),
            self.wildlife.bird_seed(),
            span,
        );
        // Plants, the waterfall and visiting animals ride on the floating island.
        let island = super::habitat::island_offset(self.time, self.reduced_motion);
        for sprite in &mut sprites[..16] {
            sprite.bounds[0] += island[0];
            sprite.bounds[1] += island[1];
        }
        self.game
            .apply(&mut sprites, self.time, self.reduced_motion, span);
        let [_, rain, storm, _] = self.weather.levels(self.time);
        let animal_light = self.animal_light(rain);
        for animal in &mut sprites[super::habitat::FLORA_COUNT..super::habitat::FLORA_COUNT + 3] {
            animal.atlas[2] *= animal_light;
        }
        for bee in &mut sprites[17..] {
            bee.atlas[2] *= animal_light;
        }
        let mut particles = [[0.; 4]; 96];
        for (out, p) in particles.iter_mut().zip(&self.particles) {
            *out = [
                p.position[0],
                p.position[1],
                if p.life <= 0. {
                    0.
                } else if p.leaf {
                    ((p.duration - p.life) / 0.15).min(1.) * (p.life / 0.9).min(1.)
                } else {
                    p.life / p.duration
                },
                if p.leaf { -5.5 } else { 3.0 },
            ];
        }
        let (meteor, comet, comet_progress) = self.events.uniform(self.time);
        SceneUniform {
            canvas: [
                width.max(1) as f32,
                height.max(1) as f32,
                self.time,
                if self.reduced_motion { 1. } else { 0. },
            ],
            pointer: [self.pointer[0], self.pointer[1], self.wind[0], self.wind[1]],
            particles,
            sprites,
            lighting: self.clock.light,
            effects: [
                self.game.shake() * if self.reduced_motion { 0.2 } else { 1. },
                // Fireflies shelter from the rain like the other animals.
                self.firefly_visibility[0] * (1. - rain),
                self.firefly_visibility[1] * (1. - rain),
                self.firefly_visibility[2] * (1. - rain),
            ],
            art,
            island: [island[0], island[1], comet_progress, 0.],
            meteor,
            comet,
            sun: super::sky::sun_rect(),
            clouds: super::sky::layers(self.cloud_time, span, self.reduced_motion),
            weather: [
                gust,
                rain,
                storm,
                self.weather.flash(self.time, self.reduced_motion),
            ],
            bolt: self.weather.bolt(self.time, self.reduced_motion),
        }
    }
}
/// Where the painting sits on screen: centre x, centre y, width, height in pixels.
/// It fits the screen height (never narrower than `MIN_ART_WIDTH` of the painting) and rests on
/// the bottom edge, so wide screens widen the sky sideways and tall screens extend it upward.
/// Screens narrower than 16:9 slide toward the island so it is never cut off.
pub fn art_rect(width: u32, height: u32) -> [f32; 4] {
    let (width, height) = (width.max(1) as f32, height.max(1) as f32);
    let art_height = height.min(width * 9. / 16. / MIN_ART_WIDTH);
    let art_width = art_height * 16. / 9.;
    let narrowing = ((1. - width / art_width) / (1. - MIN_ART_WIDTH)).clamp(0., 1.);
    [
        width * 0.5 - (ISLAND_CENTRE - 0.5) * narrowing * art_width,
        height - art_height * 0.5,
        art_width,
        art_height,
    ]
}
pub fn scene_uv(width: u32, height: u32, point: [f32; 2]) -> Option<[f32; 2]> {
    if width == 0
        || height == 0
        || !point.iter().all(|x| x.is_finite())
        || point[0] < 0.
        || point[1] < 0.
        || point[0] >= width as f32
        || point[1] >= height as f32
    {
        return None;
    }
    let art = art_rect(width, height);
    Some([
        (point[0] - art[0]) / art[2] + 0.5,
        (point[1] - art[1]) / art[3] + 0.5,
    ])
}
