//! Local weather cycle: clear, windy or foggy, rain and storm spells of 8-20 minutes that cross-fade
//! over a minute. Nothing is fetched; the cycle runs from a seed on this machine.

use super::random_unit;
use crate::mood::Sky;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Clear,
    Windy,
    Fog,
    Rain,
    Storm,
}

impl Kind {
    /// Wind, rain, storm and fog strength of a settled spell.
    fn levels(self) -> [f32; 4] {
        match self {
            Kind::Clear => [0., 0., 0., 0.],
            Kind::Windy => [1., 0., 0., 0.],
            Kind::Fog => [0., 0., 0., 1.],
            Kind::Rain => [0.45, 1., 0., 0.],
            Kind::Storm => [0.9, 1., 1., 0.],
        }
    }
}

/// Seconds a spell lasts at least, and how much longer it may run.
const SPELL: (f32, f32) = (480., 720.);
/// Seconds one spell takes to turn into the next.
pub const CHANGE: f32 = 60.;
/// The same when the user picks the weather and waits to see it.
pub const QUICK_CHANGE: f32 = 4.;
/// Lightning waits at least this long between strikes, so flashes stay rare.
pub const FLASH_GAP: (f32, f32) = (25., 45.);
/// Seconds a strike lights the sky: two soft pulses.
pub const FLASH_TIME: f32 = 0.7;

#[derive(Clone)]
pub struct Weather {
    seed: u32,
    /// What comes round between clear and rain: wind, or fog.
    mild: Kind,
    /// Strengths the current spell grew out of.
    from: [f32; 4],
    kind: Kind,
    held: bool,
    started: f32,
    change: f32,
    ends: f32,
    next_flash: f32,
    flash_started: f32,
    bolt: [f32; 2],
}

impl Weather {
    pub fn new(seed: u32) -> Self {
        Self::with_mild(seed, Kind::Windy)
    }
    /// A cycle that has foggy spells where others have windy ones.
    pub fn with_fog(seed: u32) -> Self {
        Self::with_mild(seed, Kind::Fog)
    }
    fn with_mild(seed: u32, mild: Kind) -> Self {
        let mut seed = seed.max(1);
        let kind = pick(&mut seed, mild);
        Self {
            mild,
            ..Self::starting(seed, kind)
        }
    }

    /// A cycle that opens on a given spell, already settled.
    pub fn starting(seed: u32, kind: Kind) -> Self {
        let mut seed = seed.max(1);
        let ends = SPELL.0 + random_unit(&mut seed) * SPELL.1;
        Self {
            seed,
            mild: Kind::Windy,
            from: kind.levels(),
            kind,
            held: false,
            // Already settled at launch: no fade in from clear.
            started: -CHANGE,
            change: CHANGE,
            ends,
            // A storm met at launch still waits a little before its first strike.
            next_flash: FLASH_GAP.0 * 0.5,
            flash_started: f32::NEG_INFINITY,
            bolt: [0.5, 0.],
        }
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// Keeps to the weather the user chose, or takes up the cycle again.
    pub fn choose(&mut self, sky: Sky, time: f32) {
        let kind = match sky {
            Sky::Auto => {
                if self.held {
                    self.held = false;
                    self.ends = time;
                }
                return;
            }
            Sky::Clear => Kind::Clear,
            Sky::Windy => Kind::Windy,
            Sky::Fog => Kind::Fog,
            Sky::Rain => Kind::Rain,
            Sky::Storm => Kind::Storm,
        };
        self.held = true;
        if kind != self.kind {
            self.turn(kind, time, QUICK_CHANGE);
        }
    }
    fn turn(&mut self, kind: Kind, time: f32, change: f32) {
        self.from = self.levels(time);
        self.kind = kind;
        self.started = time;
        self.change = change;
    }

    pub fn update(&mut self, time: f32, reduced_motion: bool) {
        if time >= self.ends && !self.held {
            let kind = pick(&mut self.seed, self.mild);
            self.turn(kind, time, CHANGE);
            self.ends = time + SPELL.0 + random_unit(&mut self.seed) * SPELL.1;
        }
        let storm = self.levels(time)[2];
        if reduced_motion || storm < 0.5 {
            // Hold the first strike back until the storm has properly arrived.
            self.next_flash = self.next_flash.max(time + FLASH_GAP.0 * 0.5);
        } else if time >= self.next_flash {
            self.flash_started = time;
            self.bolt = [
                0.08 + random_unit(&mut self.seed) * 0.84,
                random_unit(&mut self.seed) * 100.,
            ];
            self.next_flash = time + FLASH_GAP.0 + random_unit(&mut self.seed) * FLASH_GAP.1;
        }
    }

    /// Follows a clock that was set back by `seconds`.
    pub fn rewind(&mut self, seconds: f32) {
        for at in [
            &mut self.started,
            &mut self.ends,
            &mut self.next_flash,
            &mut self.flash_started,
        ] {
            *at -= seconds;
        }
    }

    /// Wind, rain, storm and fog strength now, cross-faded between spells.
    pub fn levels(&self, time: f32) -> [f32; 4] {
        let t = ((time - self.started) / self.change).clamp(0., 1.);
        let t = t * t * (3. - 2. * t);
        let (from, to) = (self.from, self.kind.levels());
        std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t)
    }

    /// Brightness of the current lightning flash, 0 when none. Two pulses, the second softer.
    pub fn flash(&self, time: f32, reduced_motion: bool) -> f32 {
        let age = time - self.flash_started;
        if reduced_motion || !(0. ..FLASH_TIME).contains(&age) {
            return 0.;
        }
        let pulse = |at: f32, width: f32| (1. - ((age - at) / width).abs()).max(0.);
        (pulse(0.08, 0.08) + pulse(0.36, 0.14) * 0.6).min(1.)
    }

    /// When the last strike lit the sky.
    pub fn struck(&self) -> f32 {
        self.flash_started
    }

    /// Bolt x (art uv), shape seed, strike progress 0..1, or -1 progress when no bolt shows.
    pub fn bolt(&self, time: f32, reduced_motion: bool) -> [f32; 4] {
        let age = time - self.flash_started;
        if reduced_motion || !(0. ..FLASH_TIME).contains(&age) {
            return [0., 0., -1., 0.];
        }
        [self.bolt[0], self.bolt[1], age / FLASH_TIME, 0.]
    }
}

/// Clear 55%, windy or foggy 25%, rain 15%, storm 5%.
fn pick(seed: &mut u32, mild: Kind) -> Kind {
    match random_unit(seed) {
        r if r < 0.55 => Kind::Clear,
        r if r < 0.80 => mild,
        r if r < 0.95 => Kind::Rain,
        _ => Kind::Storm,
    }
}
