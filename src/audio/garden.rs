//! Floating Garden's music and sounds.

use super::{
    Air,
    dsp::{Low, Near, Noise, follow},
    music::{Tune, Voice},
};
use std::f32::consts::TAU;

/// Sixteen slow bars in D major: a harp under a bell that leaves long gaps.
pub fn tune() -> Tune {
    // Bass, then the four notes the pad holds and the harp walks through.
    let chords: [(u8, [u8; 4]); 16] = [
        (38, [57, 61, 64, 66]),
        (35, [57, 62, 66, 69]),
        (43, [59, 62, 66, 69]),
        (45, [57, 62, 64, 69]),
        (42, [57, 62, 64, 69]),
        (40, [55, 59, 66, 67]),
        (43, [57, 59, 62, 66]),
        (45, [57, 61, 64, 71]),
        (35, [54, 59, 61, 66]),
        (43, [59, 62, 66, 69]),
        (38, [57, 62, 64, 66]),
        (45, [57, 61, 64, 69]),
        (40, [55, 59, 62, 66]),
        (35, [57, 62, 66, 69]),
        (43, [55, 59, 62, 69]),
        (45, [57, 62, 64, 67]),
    ];
    let bell = [
        (0., 78, 0.9),
        (2., 81, 0.7),
        (3., 76, 0.6),
        (6., 74, 0.8),
        (8.5, 78, 0.7),
        (10., 73, 0.6),
        (11., 74, 0.8),
        (14., 69, 0.6),
        (17., 76, 0.8),
        (18., 78, 0.7),
        (19., 81, 0.9),
        (22., 79, 0.7),
        (23., 78, 0.6),
        (25., 74, 0.8),
        (28., 76, 0.6),
        (33., 78, 0.8),
        (34., 85, 0.6),
        (35., 83, 0.8),
        (38., 81, 0.7),
        (41., 78, 0.8),
        (42.5, 76, 0.6),
        (45., 73, 0.7),
        (49., 74, 0.8),
        (50., 71, 0.6),
        (53., 78, 0.8),
        (54., 81, 0.7),
        (57., 79, 0.7),
        (58., 74, 0.8),
        (61., 76, 0.6),
    ];
    let mut notes: Vec<_> = bell
        .iter()
        .map(|&(at, pitch, gain)| (Voice::Bell, (at, 2.5, pitch, gain * 0.1)))
        .collect();
    for (bar, (bass, held)) in chords.into_iter().enumerate() {
        let start = bar as f32 * 4.;
        notes.push((Voice::Bass, (start, 3.6, bass, 0.12)));
        for pitch in held {
            notes.push((Voice::Pad, (start, 3.9, pitch, 0.05)));
        }
        // Up and back down; every other bar rests on its last beat.
        for (step, index) in [0, 1, 2, 3, 2, 1, 3, 2].into_iter().enumerate() {
            if step >= 6 && bar % 2 == 1 {
                break;
            }
            let gain = if step == 0 { 0.075 } else { 0.055 };
            let at = start + step as f32 * 0.5;
            notes.push((Voice::Harp, (at, 1.5, held[index] + 12, gain)));
        }
    }
    Tune {
        beats: 64.,
        seconds_per_beat: 1.05,
        notes,
    }
}

/// A bird's song: how many calls, how high, and how far each one swoops.
#[derive(Clone, Copy)]
struct Song {
    age: f32,
    calls: f32,
    hz: f32,
    swoop: f32,
    pan: f32,
}
/// What is always in the air: wind, rain, the waterfall, birds by day and crickets by night.
pub struct Nature {
    noise: Noise,
    now: Air,
    time: f32,
    wind: [Near; 2],
    rain: [Low; 2],
    fall: [Low; 2],
    /// How loud the waterfall is.
    water: f32,
    drops: [Near; 2],
    drop: [f32; 2],
    song: Option<Song>,
    until_song: f32,
    phase: f32,
    bees: [f32; 2],
    hum: Low,
}
impl Default for Nature {
    fn default() -> Self {
        Self {
            noise: Noise(0x51f1_5e3d),
            now: Air::default(),
            time: 0.,
            wind: Default::default(),
            rain: Default::default(),
            fall: Default::default(),
            water: 0.035,
            drops: Default::default(),
            drop: [0.; 2],
            song: None,
            until_song: 3.,
            phase: 0.,
            bees: [0.; 2],
            hum: Low::default(),
        }
    }
}
impl Nature {
    /// The same air where no water falls.
    pub fn dry() -> Self {
        Self {
            water: 0.,
            ..Self::default()
        }
    }
    /// A bird calls out, as when it is chased off.
    pub fn chirp(&mut self) {
        self.sing(4.);
    }
    fn sing(&mut self, calls: f32) {
        self.song = Some(Song {
            age: 0.,
            calls,
            hz: 2600. + self.noise.unit() * 1100.,
            swoop: 500. + self.noise.unit() * 900.,
            pan: 0.2 + self.noise.unit() * 0.6,
        });
        self.until_song = 4. + self.noise.unit() * 9.;
    }
    pub fn step(&mut self, air: &Air, dt: f32) -> [f32; 2] {
        self.time += dt;
        if self.time > 3600. {
            self.time = 0.;
        }
        self.now.approach(air, dt * 1.5);
        let Air {
            wind,
            rain,
            day,
            bees,
        } = self.now;
        let t = self.time;
        // Gusts: two slow swells that never line up.
        let gust = 0.6 + 0.25 * (t * 0.43).sin() + 0.15 * (t * 1.07 + 1.).sin();
        let mut out = [0.; 2];
        for (side, out) in out.iter_mut().enumerate() {
            let white = self.noise.next();
            let hz = 260. + 330. * gust * (0.4 + wind) + 40. * side as f32;
            *out += self.wind[side].step(white, hz, 0.35) * (0.05 + 0.5 * wind) * gust;
            // Water falling from the pond: a dull, steady hiss.
            *out += self.fall[side].step(white, 0.11) * self.water;
            if rain > 0.001 {
                let hiss = white - self.rain[side].step(white, 0.22);
                *out += hiss * 0.075 * rain;
                if self.noise.unit() < 22. * dt * rain {
                    self.drop[side] = 0.3 + self.noise.unit() * 0.7;
                }
                self.drop[side] *= 1. - 260. * dt;
                *out += self.drops[side].step(white * self.drop[side], 2100., 0.25) * 0.5 * rain;
            }
        }
        // Birds keep quiet at night and in the rain.
        self.until_song -= dt;
        if self.until_song <= 0. {
            if day > 0.5 && rain < 0.3 {
                let calls = 2. + (self.noise.unit() * 4.).floor();
                self.sing(calls);
            } else {
                self.until_song = 2.;
            }
        }
        if let Some(song) = &mut self.song {
            song.age += dt;
            let call = song.age / 0.17;
            let part = call.fract() / 0.62;
            if call >= song.calls {
                self.song = None;
            } else if part < 1. {
                let hz = song.hz + song.swoop * (part * 3.6 + call.floor()).sin();
                self.phase = (self.phase + hz * dt).fract();
                let x = (self.phase * TAU).sin() * (part * std::f32::consts::PI).sin().powi(2);
                out[0] += x * 0.045 * (1. - song.pan);
                out[1] += x * 0.045 * song.pan;
            }
        }
        let night = (1. - day * 2.).max(0.) * (1. - rain) * (1. - wind * 0.6);
        if night > 0.001 {
            // Three pulses, then a rest; a second cricket answers further right.
            for (hz, beat, pan) in [(4150., 0.9, 0.3), (4480., 1.13, 0.75)] {
                let at = (t / beat).fract() * beat;
                if at < 0.18 {
                    let pulse = (at / 0.06).fract();
                    let x = (at * hz * TAU).sin() * (pulse * std::f32::consts::PI).sin().powi(2);
                    out[0] += x * 0.011 * night * (1. - pan);
                    out[1] += x * 0.011 * night * pan;
                }
            }
        }
        if bees > 0.001 {
            let mut buzz = 0.;
            for (phase, hz) in self.bees.iter_mut().zip([208., 231.]) {
                *phase = (*phase + (hz + 9. * (t * 5.3 + hz).sin()) * dt).fract();
                buzz += *phase - 0.5;
            }
            let x = self.hum.step(buzz, follow(900.)) * (0.75 + 0.25 * (t * 2.1).sin());
            out[0] += x * 0.05 * bees;
            out[1] += x * 0.05 * bees;
        }
        out
    }
}
