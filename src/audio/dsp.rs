//! The few building blocks every sound is made of.

use super::RATE;
use std::f32::consts::{PI, TAU};

/// How far a one-pole filter moves per sample to follow what is slower than `hz`.
pub fn follow(hz: f32) -> f32 {
    1. - (-TAU * hz / RATE as f32).exp()
}

/// A smooth hump that starts and ends at 0 over `from..to`.
pub fn hump(t: f32, from: f32, to: f32) -> f32 {
    let q = (t - from) / (to - from);
    if (0. ..1.).contains(&q) {
        (q * PI).sin().powi(2)
    } else {
        0.
    }
}

pub struct Noise(pub u32);
impl Noise {
    pub fn next(&mut self) -> f32 {
        self.unit() * 2. - 1.
    }
    pub fn unit(&mut self) -> f32 {
        crate::themes::random_unit(&mut self.0)
    }
}

/// Keeps what is slower than its frequency.
#[derive(Clone, Copy, Default)]
pub struct Low(f32);
impl Low {
    pub fn step(&mut self, input: f32, follow: f32) -> f32 {
        self.0 += (input - self.0) * follow;
        self.0
    }
}

/// Keeps what is near its frequency; a smaller `damp` keeps a narrower band.
#[derive(Clone, Copy, Default)]
pub struct Near {
    low: f32,
    band: f32,
}
impl Near {
    pub fn step(&mut self, input: f32, hz: f32, damp: f32) -> f32 {
        let f = (TAU * hz / RATE as f32).min(1.);
        self.low += f * self.band;
        self.band += f * (input - self.low - damp * self.band);
        self.band * damp
    }
}

/// A sine that turns by a fixed angle per sample, and fades by `keep` per sample.
#[derive(Clone, Copy)]
pub struct Tone {
    at: [f32; 2],
    turn: [f32; 2],
}
impl Tone {
    pub fn new(hz: f32, gain: f32, keep: f32) -> Self {
        let (sin, cos) = (TAU * hz / RATE as f32).sin_cos();
        Self {
            at: [gain, 0.],
            turn: [cos * keep, sin * keep],
        }
    }
    pub fn step(&mut self) -> f32 {
        let ([x, y], [c, s]) = (self.at, self.turn);
        self.at = [x * c - y * s, x * s + y * c];
        self.at[1]
    }
}

struct Echo {
    line: Vec<f32>,
    at: usize,
    damp: Low,
}
impl Echo {
    fn new(length: usize) -> Self {
        Self {
            line: vec![0.; length],
            at: 0,
            damp: Low::default(),
        }
    }
    fn swap(&mut self, input: f32) -> f32 {
        let old = std::mem::replace(&mut self.line[self.at], input);
        self.at = (self.at + 1) % self.line.len();
        old
    }
    fn comb(&mut self, input: f32) -> f32 {
        let old = self.line[self.at];
        let back = self.damp.step(old, 0.55) * 0.86;
        self.swap(input + back)
    }
    fn blur(&mut self, input: f32) -> f32 {
        let old = self.line[self.at];
        self.swap(input + old * 0.5) - (input + old * 0.5) * 0.5
    }
}
/// A soft, wide room.
pub struct Room {
    sides: [([Echo; 4], [Echo; 2]); 2],
}
impl Default for Room {
    fn default() -> Self {
        Self {
            sides: [0, 37].map(|wider| {
                (
                    [1687, 1931, 2203, 2399].map(|n| Echo::new(n + wider)),
                    [605, 241].map(|n| Echo::new(n + wider)),
                )
            }),
        }
    }
}
impl Room {
    pub fn step(&mut self, input: f32) -> [f32; 2] {
        self.sides.each_mut().map(|(combs, blurs)| {
            let sum = combs.iter_mut().map(|c| c.comb(input)).sum::<f32>() * 0.25;
            blurs.iter_mut().fold(sum, |x, blur| blur.blur(x))
        })
    }
}
