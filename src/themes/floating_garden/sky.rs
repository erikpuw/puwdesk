//! Sky layers that move on their own: painted cloud cut-outs drifting across the
//! whole screen width, the two distant islands, and the rare meteor or comet.
//! Rectangles come from `scripts/build-sky-assets.py`.

use super::habitat::random_unit;
use std::f32::consts::PI;

const ART: [f32; 2] = [1672., 941.];
pub const ATLAS_SIZE: [f32; 2] = [2048., 1096.];
/// Atlas pixel rectangles (x, y, w, h) of the day art; night art sits half the atlas lower.
const CLOUD_ART: [[f32; 4]; 5] = [
    [562., 0., 840., 226.],
    [677., 422., 276., 52.],
    [1404., 0., 621., 191.],
    [168., 422., 416., 114.],
    [955., 422., 189., 35.],
];
const MINI_ART: [([f32; 4], [f32; 2], f32); 2] = [
    ([586., 422., 89., 68.], [1541., 321.], 0.),
    ([0., 422., 166., 124.], [1367., 349.], 2.1),
];
const SUN_ART: [f32; 4] = [0., 0., 560., 420.];

/// Far clouds fill slots 0..FAR_SLOTS, the distant islands the next two, near clouds the rest.
pub const FAR_SLOTS: usize = 6;
pub const SLOTS: usize = 14;

struct Cloud {
    art: usize,
    origin: [f32; 2],
    scale: f32,
    /// Visible span, in painting widths, from which this extra cloud joins the sky.
    needs_span: f32,
}
const fn cloud(art: usize, x: f32, y: f32, scale: f32, needs_span: f32) -> Cloud {
    Cloud {
        art,
        origin: [x, y],
        scale,
        needs_span,
    }
}
// The first clouds of each layer sit where the painting put them; the rest only appear on wider screens.
const FAR: [Cloud; FAR_SLOTS] = [
    cloud(1, 1396., 240., 1., 0.),
    cloud(4, 399., 572., 1., 0.),
    cloud(3, 120., 250., 0.5, 0.),
    cloud(1, 300., 120., 0.8, 0.),
    cloud(4, -300., 180., 1., 1.25),
    cloud(3, 1900., 140., 0.5, 1.5),
];
const NEAR: [Cloud; SLOTS - FAR_SLOTS - 2] = [
    cloud(0, 832., 0., 1., 0.),
    cloud(2, 1051., 349., 1., 0.),
    cloud(3, 479., 391., 1., 0.),
    cloud(0, -700., 60., 0.8, 1.3),
    cloud(2, 2000., 300., 0.9, 1.6),
    cloud(3, -350., 420., 1., 1.9),
];
/// Drift speeds in painting widths per second.
const FAR_SPEED: f32 = 3.2 / 1672.;
const NEAR_SPEED: f32 = 7. / 1672.;

fn atlas_uv(rect: [f32; 4]) -> [f32; 4] {
    [
        rect[0] / ATLAS_SIZE[0],
        rect[1] / ATLAS_SIZE[1],
        (rect[0] + rect[2]) / ATLAS_SIZE[0],
        (rect[1] + rect[3]) / ATLAS_SIZE[1],
    ]
}

pub fn sun_rect() -> [f32; 4] {
    atlas_uv(SUN_ART)
}

fn hash(cycle: i32, slot: usize) -> f32 {
    let mut x = (cycle as u32).wrapping_mul(0x9e37_79b9) ^ (slot as u32).wrapping_mul(0x85eb_ca6b);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x & 0xffff) as f32 / 65535.
}

fn place(cloud: &Cloud, slot: usize, speed: f32, time: f32, span: [f32; 2]) -> [[f32; 4]; 2] {
    let art = CLOUD_ART[cloud.art];
    let size = [art[2] * cloud.scale / ART[0], art[3] * cloud.scale / ART[1]];
    let start = [cloud.origin[0] / ART[0], cloud.origin[1] / ART[1]];
    // Enter fully hidden on the right, leave fully hidden on the left.
    let left = span[0] - size[0] - 0.03;
    let length = span[1] + 0.03 - left;
    let speed = speed * (0.85 + 0.3 * hash(0, slot));
    let travelled = start[0] - speed * time - left;
    let laps = (travelled / length).floor() - ((start[0] - left) / length).floor();
    let y = if laps == 0. {
        start[1]
    } else {
        (start[1] + (hash(laps as i32, slot) - 0.5) * 0.12).clamp(-0.02, 0.62)
    };
    [
        [left + travelled.rem_euclid(length), y, size[0], size[1]],
        atlas_uv(art),
    ]
}

/// Cloud and distant-island slots for the shader: art-uv rectangle, then atlas rectangle.
/// `span` is the visible range of painting u across the screen; reduced motion freezes the drift.
pub fn layers(time: f32, span: [f32; 2], reduced: bool) -> [[f32; 4]; SLOTS * 2] {
    let time = if reduced { 0. } else { time };
    let visible = span[1] - span[0];
    let mut out = [[0.; 4]; SLOTS * 2];
    let mut put = |slot: usize, data: [[f32; 4]; 2]| {
        out[slot * 2] = data[0];
        out[slot * 2 + 1] = data[1];
    };
    for (index, cloud) in FAR.iter().enumerate() {
        if visible >= cloud.needs_span {
            put(index, place(cloud, index, FAR_SPEED, time, span));
        }
    }
    for (index, (art, origin, phase)) in MINI_ART.iter().enumerate() {
        let bob = (time * 0.7 + phase).sin() * 2.2;
        put(
            FAR_SLOTS + index,
            [
                [
                    origin[0] / ART[0],
                    (origin[1] + bob) / ART[1],
                    art[2] / ART[0],
                    art[3] / ART[1],
                ],
                atlas_uv(*art),
            ],
        );
    }
    for (index, cloud) in NEAR.iter().enumerate() {
        let slot = FAR_SLOTS + 2 + index;
        if visible >= cloud.needs_span {
            put(slot, place(cloud, slot, NEAR_SPEED, time, span));
        }
    }
    out
}

#[derive(Clone, Copy)]
struct Streak {
    start: f32,
    duration: f32,
    from: [f32; 2],
    to: [f32; 2],
}

/// Meteors every minute or two and a comet every ten minutes or so, only while it is dark.
#[derive(Clone)]
pub struct Events {
    seed: u32,
    next_meteor: f32,
    next_comet: f32,
    meteor: Option<Streak>,
    comet: Option<Streak>,
}

impl Events {
    pub fn new(seed: u32) -> Self {
        let mut seed = seed.max(1);
        let next_meteor = 20. + random_unit(&mut seed) * 60.;
        let next_comet = 300. + random_unit(&mut seed) * 600.;
        Self {
            seed,
            next_meteor,
            next_comet,
            meteor: None,
            comet: None,
        }
    }

    pub fn update(&mut self, time: f32, night: f32, reduced: bool) {
        if reduced {
            self.meteor = None;
            self.comet = None;
            return;
        }
        for streak in [&mut self.meteor, &mut self.comet] {
            if streak.is_some_and(|s| time >= s.start + s.duration) {
                *streak = None;
            }
        }
        let dark = night > 0.5;
        if time >= self.next_meteor {
            if dark && self.meteor.is_none() {
                self.meteor = Some(self.new_meteor(time));
            }
            self.next_meteor = time
                + if dark {
                    45. + random_unit(&mut self.seed) * 105.
                } else {
                    30.
                };
        }
        if time >= self.next_comet {
            if dark && self.comet.is_none() {
                self.comet = Some(self.new_comet(time));
            }
            self.next_comet = time
                + if dark {
                    480. + random_unit(&mut self.seed) * 720.
                } else {
                    60.
                };
        }
    }

    fn new_meteor(&mut self, time: f32) -> Streak {
        let r = |seed: &mut u32| random_unit(seed);
        let heading = 0.49 + (r(&mut self.seed) - 0.5) * 0.24;
        let heading = if r(&mut self.seed) < 0.5 {
            heading
        } else {
            PI - heading
        };
        let from = [
            0.15 + r(&mut self.seed) * 0.7,
            0.04 + r(&mut self.seed) * 0.24,
        ];
        // 570 art px of travel, in art uv.
        let to = [
            from[0] + heading.cos() * 570. / ART[0],
            from[1] + heading.sin() * 570. / ART[1],
        ];
        Streak {
            start: time,
            duration: 0.9 + r(&mut self.seed) * 0.4,
            from,
            to,
        }
    }

    fn new_comet(&mut self, time: f32) -> Streak {
        let high = 0.10 + random_unit(&mut self.seed) * 0.08;
        let low = 0.17 + random_unit(&mut self.seed) * 0.10;
        let (from, to) = if random_unit(&mut self.seed) < 0.5 {
            ([-0.05, high], [1.05, low])
        } else {
            ([1.05, high], [-0.05, low])
        };
        Streak {
            start: time,
            duration: 26.,
            from,
            to,
        }
    }

    /// Meteor (start xy, heading, progress) and comet (start xy, end xy) plus comet progress;
    /// a progress of -1 means nothing is in the sky.
    pub fn uniform(&self, time: f32) -> ([f32; 4], [f32; 4], f32) {
        let progress = |s: &Streak| ((time - s.start) / s.duration).clamp(0., 1.);
        let meteor = self.meteor.map_or([0., 0., 0., -1.], |s| {
            let heading = ((s.to[1] - s.from[1]) * ART[1]).atan2((s.to[0] - s.from[0]) * ART[0]);
            [s.from[0], s.from[1], heading, progress(&s)]
        });
        let (comet, comet_progress) = self.comet.map_or(([0.; 4], -1.), |s| {
            ([s.from[0], s.from[1], s.to[0], s.to[1]], progress(&s))
        });
        (meteor, comet, comet_progress)
    }
}
