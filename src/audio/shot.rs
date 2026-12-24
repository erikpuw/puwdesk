//! Short sounds of things that happen, for all themes.

use super::dsp::{Low, Near, follow, hump};
use std::f32::consts::TAU;

/// Something that just happened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Thunder,
    Rustle,
    /// A thing hit the ground this hard, from 0 to 1.
    Drop(f32),
    Chirp,
    Cast,
    /// Fish break the water.
    Splash,
    Harvest,
    /// One foot set down, on planks or on grass.
    Step {
        wood: bool,
    },
    DoorOpens,
    DoorCloses,
}

/// A drop of water: the pitch climbs as the bubble closes.
fn plop(t: f32, hz: f32) -> f32 {
    if t < 0. {
        return 0.;
    }
    let turns = hz * (t + t * t * 7.);
    (turns * TAU).sin() * (-t * 26.).exp() * (1. - (-t * 500.).exp())
}

pub struct Shot {
    cue: Cue,
    age: f32,
    low: Low,
    near: [Near; 2],
    phase: f32,
}
impl Shot {
    pub fn new(cue: Cue) -> Self {
        Self {
            cue,
            age: 0.,
            low: Low::default(),
            near: Default::default(),
            phase: 0.,
        }
    }
    fn length(&self) -> f32 {
        match self.cue {
            Cue::Thunder => 7.,
            Cue::Rustle => 1.2,
            Cue::Drop(_) => 0.5,
            Cue::Chirp => 0.,
            Cue::Cast | Cue::Splash => 1.6,
            Cue::Harvest | Cue::DoorOpens | Cue::DoorCloses => 1.3,
            Cue::Step { .. } => 0.3,
        }
    }
    pub fn is_over(&self) -> bool {
        self.age >= self.length()
    }
    /// Old hinges: they stick and slip `hz` times a second, and the wood rings.
    fn creak(&mut self, hz: f32, dt: f32) -> f32 {
        self.phase += hz * dt;
        let slip = if self.phase >= 1. {
            self.phase -= 1.;
            1.
        } else {
            0.
        };
        let [a, b] = &mut self.near;
        a.step(slip, 640., 0.09) * 9. + b.step(slip, 1480., 0.07) * 5.
    }
    pub fn step(&mut self, white: f32, dt: f32) -> f32 {
        self.age += dt;
        let t = self.age;
        match self.cue {
            // Light arrives first; the crack and then the long roll follow.
            Cue::Thunder => {
                let t = t - 0.9;
                if t < 0. {
                    return 0.;
                }
                let swell = 0.6 + 0.4 * (t * 5.1).sin() * (t * 2.3 + 1.).sin();
                let roll = (1. - (-t * 9.).exp()) * (-t * 0.75).exp() * swell;
                let crack = (-t * 7.).exp() * (1. - (-t * 120.).exp());
                self.low.step(white, follow(95.)) * roll * 4.2
                    + self.near[0].step(white, 620., 0.6) * crack * 0.35
            }
            Cue::Rustle => {
                let shake = (t * 26.).sin().powi(2) * 0.7 + 0.3;
                (white - self.low.step(white, 0.25)) * shake * (-t * 4.5).exp() * 0.11
            }
            Cue::Drop(speed) => {
                let hz = 62. + 95. * (-t * 24.).exp();
                let thud = (t * hz * TAU).sin() * (-t * 15.).exp();
                let tick = self.low.step(white, follow(1400.)) * (-t * 70.).exp();
                (thud * 0.34 + tick * 0.3) * (0.25 + 0.75 * speed)
            }
            Cue::Chirp => 0.,
            // The rod whips, the line runs out, the float lands.
            Cue::Cast => {
                let whip = hump(t, 0.02, 0.34);
                let air = self.near[0].step(white, 500. + 1500. * whip, 0.45) * whip * 0.5;
                self.phase = (self.phase + (52. - 26. * t) * dt).fract();
                let tick =
                    self.near[1].step(if self.phase < 0.03 { white } else { 0. }, 3100., 0.3);
                let line = tick * hump(t, 0.2, 0.95) * 0.35;
                let landed = (t - 0.95).max(0.);
                let spray = (white - self.low.step(white, 0.3))
                    * (-landed * 24.).exp()
                    * if t > 0.95 { 0.05 } else { 0. };
                air + line + plop(t - 0.95, 420.) * 0.2 + spray
            }
            Cue::Splash => {
                let body = self.near[0].step(white, 700. + 500. * (-t * 6.).exp(), 0.8);
                let spray = white - self.low.step(white, 0.2);
                let rise = 1. - (-t * 90.).exp();
                let water =
                    rise * (body * (-t * 6.5).exp() * 0.34 + spray * (-t * 5.).exp() * 0.08);
                let falling: f32 = [
                    (0.28, 610.),
                    (0.41, 480.),
                    (0.5, 760.),
                    (0.68, 540.),
                    (0.9, 680.),
                ]
                .iter()
                .map(|(at, hz)| plop(t - at, *hz) * (0.13 - at * 0.09))
                .sum();
                water + falling
            }
            // Leaves rustle, then the stem gives; three plants.
            Cue::Harvest => {
                let leaf = white - self.low.step(white, 0.35);
                [0., 0.42, 0.8]
                    .iter()
                    .map(|at| {
                        let q = t - at;
                        if q < 0. {
                            return 0.;
                        }
                        let pull = hump(q, 0., 0.26) * (0.55 + 0.45 * (q * 130.).sin());
                        let snap = (q - 0.24).max(0.);
                        let stem = (snap * (170. + 260. * (-snap * 40.).exp()) * TAU).sin()
                            * (-snap * 34.).exp();
                        leaf * pull * 0.1 + stem * if q > 0.24 { 0.17 } else { 0. }
                    })
                    .sum()
            }
            Cue::Step { wood: true } => {
                let knock = (t * 128. * TAU).sin() * (-t * 30.).exp()
                    + (t * 317. * TAU).sin() * (-t * 48.).exp() * 0.45;
                let scuff = self.low.step(white, follow(1700.)) * (-t * 60.).exp();
                (knock * 0.12 + scuff * 0.16) * (1. - (-t * 900.).exp())
            }
            Cue::Step { wood: false } => {
                let press = self.near[0].step(white, 1150., 0.9) * hump(t, 0., 0.13);
                let heel = self.low.step(white, follow(260.)) * (-t * 34.).exp();
                press * 0.1 + heel * 0.4 * (1. - (-t * 500.).exp())
            }
            Cue::DoorOpens => {
                let latch = self.low.step(white, follow(2600.));
                let click = (-t * 95.).exp()
                    + (-(t - 0.07).max(0.) * 110.).exp() * if t > 0.07 { 0.8 } else { 0. };
                let hz = 34. + 46. * hump(t, 0.1, 1.2) + 5. * (t * 21.).sin();
                latch * click * 0.2 + self.creak(hz, dt) * hump(t, 0.14, 1.05) * 0.8
            }
            Cue::DoorCloses => {
                let hz = 66. - 26. * t + 4. * (t * 17.).sin();
                let creak = self.creak(hz, dt) * hump(t, 0., 0.72) * 0.7;
                let shut = t - 0.66;
                if shut < 0. {
                    return creak;
                }
                let thud =
                    (shut * (78. + 60. * (-shut * 45.).exp()) * TAU).sin() * (-shut * 17.).exp();
                let wood = self.low.step(white, follow(900.)) * (-shut * 42.).exp();
                creak + thud * 0.3 + wood * 0.5
            }
        }
    }
}
