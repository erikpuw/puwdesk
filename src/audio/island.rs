//! Fishing Island's music and sounds.

use super::{
    Air,
    dsp::{Low, Near, Noise, follow, hump},
    music::{Tune, Voice},
};

/// Thirty-two bars of a slow waltz in G: a picked guitar under a flute, like a boat at anchor.
pub fn tune() -> Tune {
    const G: [u8; 4] = [55, 59, 62, 67];
    const BM: [u8; 4] = [54, 59, 62, 66];
    const C: [u8; 4] = [55, 60, 64, 67];
    const EM: [u8; 4] = [55, 59, 64, 67];
    const AM: [u8; 4] = [55, 60, 64, 69];
    const D: [u8; 4] = [54, 60, 62, 69];
    #[rustfmt::skip]
    let chords: [(u8, [u8; 4]); 32] = [
        (43, G), (47, G), (48, C), (43, G), (40, EM), (48, C), (45, AM), (38, D),
        (43, G), (47, BM), (48, C), (43, G), (45, AM), (38, D), (43, G), (43, G),
        (40, EM), (47, BM), (48, C), (43, G), (48, C), (47, G), (45, AM), (38, D),
        (43, G), (47, BM), (48, C), (40, EM), (45, AM), (38, D), (43, G), (43, G),
    ];
    // Beat, length and pitch.
    #[rustfmt::skip]
    let flute = [
        (0., 2., 74), (2., 1., 71), (3., 2.6, 74), (6., 1.5, 76), (7.5, 0.5, 74), (8., 1., 72),
        (9., 2.6, 71), (12., 2., 67), (14., 1., 71), (15., 2., 72), (17., 1., 76),
        (18., 1.5, 74), (19.5, 0.5, 72), (20., 1., 71), (21., 2.5, 69),
        (24., 2., 74), (26., 1., 71), (27., 2., 74), (29., 1., 78), (30., 1.5, 79),
        (31.5, 0.5, 76), (32., 1., 72), (33., 2.6, 74), (36., 1.5, 72), (37.5, 0.5, 74),
        (38., 1., 76), (39., 1.5, 74), (40.5, 0.5, 72), (41., 1., 69), (42., 4., 67),
        (48., 2., 79), (50., 1., 76), (51., 2.6, 74), (54., 2., 76), (56., 1., 79),
        (57., 2.6, 74), (60., 1.5, 72), (61.5, 0.5, 74), (62., 1., 76), (63., 2., 74),
        (65., 1., 71), (66., 1.5, 72), (67.5, 0.5, 71), (68., 1., 69), (69., 2.4, 74),
        (72., 2., 74), (74., 1., 71), (75., 2., 74), (77., 1., 78), (78., 1.5, 79),
        (79.5, 0.5, 76), (80., 1., 72), (81., 2., 71), (83., 1., 67), (84., 1.5, 69),
        (85.5, 0.5, 71), (86., 1., 72), (87., 1.5, 71), (88.5, 0.5, 69), (89., 1., 66),
        (90., 4., 67),
    ];
    let mut notes: Vec<_> = flute
        .iter()
        .map(|&(at, length, pitch)| (Voice::Flute, (at, length * 0.94, pitch, 0.075)))
        .collect();
    for (bar, (bass, held)) in chords.into_iter().enumerate() {
        let start = bar as f32 * 3.;
        notes.push((Voice::Bass, (start, 2.7, bass, 0.1)));
        for pitch in held {
            notes.push((Voice::Pad, (start, 2.9, pitch, 0.022)));
        }
        // One, then a lazy roll over two and three; the last eighth is left out now and then.
        for (at, index, gain) in [
            (0., 0, 0.085),
            (1., 2, 0.07),
            (1.56, 1, 0.05),
            (2., 3, 0.066),
            (2.56, 2, 0.046),
        ] {
            if at > 2.5 && bar % 4 == 3 {
                continue;
            }
            notes.push((Voice::Guitar, (start + at, 2., held[index], gain)));
        }
    }
    Tune {
        beats: 96.,
        seconds_per_beat: 0.74,
        notes,
    }
}

/// Seconds from one wave to the next.
const WAVE: f32 = 9.5;
/// What is always in the air: the sea, wind and rain.
pub struct Nature {
    noise: Noise,
    now: Air,
    time: f32,
    wind: [Near; 2],
    /// For each wave and ear: the breaking water, and the foam that runs back.
    waves: [[(Low, Low, Low); 2]; 2],
    /// How strong each wave is, drawn anew while it is silent.
    strength: [f32; 2],
    far: [Low; 2],
    rain: [Low; 2],
    drops: [Near; 2],
    drop: [f32; 2],
}
impl Default for Nature {
    fn default() -> Self {
        Self {
            noise: Noise(0x7a31_c0d5),
            now: Air::default(),
            time: 0.,
            wind: Default::default(),
            waves: Default::default(),
            strength: [0.9, 0.7],
            far: Default::default(),
            rain: Default::default(),
            drops: Default::default(),
            drop: [0.; 2],
        }
    }
}
impl Nature {
    pub fn step(&mut self, air: &Air, dt: f32) -> [f32; 2] {
        self.time = (self.time + dt) % (WAVE * 400.);
        self.now.approach(air, dt * 1.5);
        let Air { wind, rain, .. } = self.now;
        let t = self.time;
        let gust = 0.6 + 0.25 * (t * 0.43).sin() + 0.15 * (t * 1.07 + 1.).sin();
        let mut out = [0.; 2];
        let white = [self.noise.next(), self.noise.next()];
        for (k, wave) in self.waves.iter_mut().enumerate() {
            let q = (t / WAVE + k as f32 * 0.56).fract();
            if q > 0.995 {
                self.strength[k] += (0.55 + 0.45 * self.noise.unit() - self.strength[k]) * 0.01;
            }
            // It gathers, breaks, rushes up the sand and drains away.
            let gather = (q / 0.2).min(1.).powi(3);
            let drain = (-(q - 0.2).max(0.) * 3.8).exp() * (1. - q);
            let body = gather * drain;
            let foam = hump(q, 0.16, 0.92) * (1. - q);
            let bright = follow(260. + 1500. * body * body + 500. * wind * body);
            // The first wave comes in from the left, the second further right.
            let pan = [[0.62, 0.38], [0.42, 0.58]][k];
            let loud = self.strength[k] * (1.5 + 0.7 * wind);
            for (side, (first, second, hiss)) in wave.iter_mut().enumerate() {
                let x = first.step(white[side], bright);
                let roll = second.step(x, bright) * body * 0.95;
                let fizz = (white[side] - hiss.step(white[side], 0.42)) * foam * 0.032;
                out[side] += (roll + fizz) * loud * pan[side];
            }
        }
        for (side, out) in out.iter_mut().enumerate() {
            let white = white[side];
            // The open sea never falls silent.
            *out += self.far[side].step(white, 0.02) * (0.1 + 0.16 * wind);
            let hz = 230. + 300. * gust * (0.4 + wind) + 40. * side as f32;
            *out += self.wind[side].step(white, hz, 0.35) * (0.02 + 0.42 * wind) * gust;
            if rain > 0.001 {
                let hiss = white - self.rain[side].step(white, 0.2);
                *out += hiss * 0.06 * rain;
                if self.noise.unit() < 26. * dt * rain {
                    self.drop[side] = 0.3 + self.noise.unit() * 0.7;
                }
                self.drop[side] *= 1. - 220. * dt;
                *out += self.drops[side].step(white * self.drop[side], 1350., 0.2) * 0.55 * rain;
            }
        }
        out
    }
}
