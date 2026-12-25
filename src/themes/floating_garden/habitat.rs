pub const FLORA_COUNT: usize = 12;
pub const SPRITE_COUNT: usize = 25;
/// Seconds one visit of the bird, butterfly and bee lasts.
pub const VISITS: [f32; 3] = [
    BIRD_FLIGHT + BIRD_GROUND + BIRD_FLIGHT,
    FLIGHT + REST + FLIGHT,
    FLIGHT + REST + FLIGHT,
];
/// The butterfly and the bee fly in for `FLIGHT` seconds, sit for `REST`, then fly off. At 30 frames
/// per second anything faster is seen moving in steps.
const FLIGHT: f32 = 7.;
const REST: f32 = 6.;
/// The bird flies in for this long, forages on the grass for `BIRD_GROUND` seconds and flies off as slowly.
const BIRD_FLIGHT: f32 = 8.;
const BIRD_GROUND: f32 = 12.;
/// Where the bird lands, and how far along the grass it may hop either side.
const BIRD_LANDING: [f32; 2] = [0.56, 0.565];
const BIRD_HOP_RANGE: [f32; 2] = [0.535, 0.59];
/// Each foraging beat lasts this long: a hop or a couple of pecks, then a look round.
const BIRD_BEAT: f32 = 1.5;

pub(super) use crate::themes::random_unit;

#[derive(Clone)]
pub struct Wildlife {
    starts: [f32; 3],
    seed: u32,
    /// Drawn afresh for each bird visit, so its foraging differs from the last one.
    bird_seed: u32,
}

impl Wildlife {
    pub fn new(seed: u32) -> Self {
        let mut seed = seed.max(1);
        let starts = std::array::from_fn(|_| 4. + random_unit(&mut seed) * 26.);
        let bird_seed = (random_unit(&mut seed) * u32::MAX as f32) as u32;
        Self {
            starts,
            seed,
            bird_seed,
        }
    }

    pub fn update(&mut self, time: f32) {
        for (index, visit) in VISITS.iter().enumerate() {
            if time >= self.starts[index] + visit {
                self.postpone(index, time);
            }
        }
    }

    pub fn postpone(&mut self, index: usize, time: f32) {
        if let Some(start) = self.starts.get_mut(index) {
            let (minimum, range) = [(25., 65.), (12., 38.), (10., 35.)][index];
            *start = time + minimum + random_unit(&mut self.seed) * range;
        }
        if index == 0 {
            self.bird_seed = (random_unit(&mut self.seed) * u32::MAX as f32) as u32;
        }
    }

    pub fn phases(&self, time: f32) -> [f32; 3] {
        self.starts.map(|start| time - start)
    }

    pub fn bird_seed(&self) -> u32 {
        self.bird_seed
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SpriteUniform {
    pub bounds: [f32; 4],
    pub atlas: [f32; 4],
    pub pivot: [f32; 4],
}

fn sprite(tile: u32, point: [f32; 2], size: [f32; 2], anchor_y: f32) -> SpriteUniform {
    SpriteUniform {
        bounds: [point[0], point[1], size[0], size[1]],
        atlas: [tile as f32, 1., 1., 0.],
        pivot: [0.5, anchor_y, 0., 0.],
    }
}

/// Moves an animal's wings between its two pictures, one whole swing per beat; the shader folds them
/// through the poses between. `pivot[3]` carries the second picture and, after the point, the swing.
pub(super) fn flap(animal: &mut SpriteUniform, tiles: [u32; 2], beats: f32) {
    let swing = 0.5 - 0.5 * (beats * std::f32::consts::PI).cos();
    animal.atlas[0] = tiles[0] as f32;
    animal.pivot[3] = tiles[1] as f32 + swing * 0.99;
}

/// Gentle float of the whole island in art uv: two slow swells so it never looks like a loop.
/// Everything attached to the island (terrain, tree, plants, pond, loot ground) moves by this.
pub fn island_offset(time: f32, reduced_motion: bool) -> [f32; 2] {
    if reduced_motion {
        return [0., 0.];
    }
    let tau = std::f32::consts::TAU;
    [
        (time * tau / 11.).sin() / 1672.,
        ((time * tau / 7.5).sin() * 3.2 + (time * tau / 13.).sin() * 1.1) / 941.,
    ]
}

pub fn sprite_point(sprite: &SpriteUniform, local: [f32; 2]) -> [f32; 2] {
    let anchor = sprite.pivot[1];
    let freedom = if anchor < 0.5 {
        ((local[1] - anchor) / (1. - anchor)).clamp(0., 1.)
    } else {
        ((anchor - local[1]) / anchor).clamp(0., 1.)
    };
    [
        sprite.bounds[0]
            + (local[0] - sprite.pivot[0]) * sprite.bounds[2]
            + sprite.atlas[3] * freedom * freedom,
        sprite.bounds[1] + (local[1] - anchor) * sprite.bounds[3],
    ]
}

fn flight(from: [f32; 2], to: [f32; 2], progress: f32) -> [f32; 2] {
    let eased = progress * progress * (3. - 2. * progress);
    [
        from[0] + (to[0] - from[0]) * eased,
        from[1] + (to[1] - from[1]) * eased - (progress * std::f32::consts::PI).sin() * 0.06,
    ]
}

fn visit(
    phase: f32,
    from: [f32; 2],
    perch: [f32; 2],
    to: [f32; 2],
) -> Option<([f32; 2], bool, f32)> {
    let total = FLIGHT + REST + FLIGHT;
    if !(0. ..total).contains(&phase) {
        None
    } else if phase < FLIGHT {
        Some((
            flight(from, perch, phase / FLIGHT),
            false,
            (phase * 3.).min(1.),
        ))
    } else if phase < FLIGHT + REST {
        Some((perch, true, 1.))
    } else {
        Some((
            flight(perch, to, (phase - FLIGHT - REST) / FLIGHT),
            false,
            ((total - phase) * 3.).min(1.),
        ))
    }
}

/// The bird on the ground: x, lift above the grass, facing (1 = right) and forward tilt (radians,
/// positive pecks toward where it faces). Beats are drawn from the visit's own seed, so every
/// visit forages differently but a frame is a pure function of time.
fn forage(local: f32, seed: u32) -> ([f32; 2], f32, f32) {
    let mut x = BIRD_LANDING[0];
    let mut facing = 1.;
    let beat = (local / BIRD_BEAT).floor().max(0.) as u32;
    let mut state = seed.max(1);
    for index in 0..=beat {
        let roll = random_unit(&mut state);
        let at = local - index as f32 * BIRD_BEAT;
        // The first beat is always a peck: it lands, then looks for food.
        let hop = index > 0 && roll < 0.55;
        if hop {
            if roll < 0.18 {
                facing = -facing;
            }
            let step = (0.008 + random_unit(&mut state) * 0.008) * facing;
            let target = x + step;
            let (target, turned) = if (BIRD_HOP_RANGE[0]..=BIRD_HOP_RANGE[1]).contains(&target) {
                (target, false)
            } else {
                (x - step, true)
            };
            if turned {
                facing = -facing;
            }
            if index == beat {
                // A quick hop over the first third of the beat.
                let t = (at / 0.35).clamp(0., 1.);
                let lift = (t * std::f32::consts::PI).sin() * 0.012;
                return ([x + (target - x) * t, lift], facing, 0.);
            }
            x = target;
        } else if index == beat {
            let peck = |start: f32| {
                let u = ((at - start) / 0.25).clamp(0., 1.);
                (u * std::f32::consts::PI).sin().max(0.)
            };
            let tilt = (peck(0.2) + peck(0.7)).min(1.) * 0.55;
            return ([x, 0.], facing, tilt);
        }
    }
    ([x, 0.], facing, 0.)
}

pub fn sprites(
    time: f32,
    pointer_wind: f32,
    reduced_motion: bool,
    phases: [f32; 3],
    bird_seed: u32,
    span: [f32; 2],
) -> [SpriteUniform; SPRITE_COUNT] {
    let mut data = [SpriteUniform::default(); SPRITE_COUNT];
    // Each bounds origin is a physical attachment point, not the texture centre.
    let flora = [
        (0, [0.342, 0.641], [0.075, 0.19], 0.07),
        (1, [0.418, 0.651], [0.083, 0.25], 0.07),
        (2, [0.725, 0.694], [0.070, 0.21], 0.07),
        (3, [0.780, 0.698], [0.070, 0.20], 0.07),
        (4, [0.402, 0.637], [0.106, 0.15], 0.84),
        (4, [0.727, 0.700], [0.092, 0.13], 0.84),
        (6, [0.639, 0.789], [0.065, 0.10], 0.84),
        (6, [0.677, 0.824], [0.060, 0.09], 0.84),
        (5, [0.482, 0.584], [0.089, 0.15], 0.84),
        (7, [0.747, 0.599], [0.090, 0.15], 0.84),
        (5, [0.626, 0.770], [0.045, 0.08], 0.84),
        (7, [0.811, 0.647], [0.055, 0.09], 0.84),
    ];
    for (index, (tile, point, size, anchor)) in flora.into_iter().enumerate() {
        let mut plant = sprite(tile, point, size, anchor);
        if !reduced_motion {
            let front = (time * 0.06).fract() * 1.4 - 0.2;
            let envelope = (1. - (point[0] - front).abs() / 0.28).max(0.).powi(2);
            let gust = (time * 2.4 - point[0] * 6.).sin() * envelope * 0.009;
            plant.atlas[3] =
                (gust + (time * 1.1 + index as f32).sin() * 0.0022 + pointer_wind * 0.25)
                    * if anchor < 0.5 { 1. } else { 0.5 };
        }
        data[index] = plant;
    }
    // Match the painted pond's overflow at pixel (864.5, 774), not the grass above it.
    // The sprite starts at the pond's mouth (16 px above the lip) so the water is seen leaving
    // the pond and running over the edge, not starting on a hard line at the lip.
    // Wide enough for the mist and spray around the base of the drop.
    data[15] = sprite(16, [864.5 / 1671., 758. / 941.], [0.060, 0.20], 0.0);
    if reduced_motion {
        return data;
    }
    // The bird crosses the whole visible sky, so it enters and leaves past the screen edges
    // (`span` is the visible range in painting widths; wide screens show sky beyond 0..1).
    let bird_phase = phases[0];
    let ground_end = BIRD_FLIGHT + BIRD_GROUND;
    let departure = forage(BIRD_GROUND - 0.001, bird_seed).0;
    let perch = [departure[0], BIRD_LANDING[1]];
    if (0. ..VISITS[0]).contains(&bird_phase) {
        let (point, flying, facing, tilt, opacity) = if bird_phase < BIRD_FLIGHT {
            let point = flight(
                [span[0] - 0.08, 0.28],
                BIRD_LANDING,
                bird_phase / BIRD_FLIGHT,
            );
            (point, true, 1., 0., (bird_phase * 3.).min(1.))
        } else if bird_phase < ground_end {
            let ([x, lift], facing, tilt) = forage(bird_phase - BIRD_FLIGHT, bird_seed);
            ([x, BIRD_LANDING[1] - lift], false, facing, tilt, 1.)
        } else {
            let progress = (bird_phase - ground_end) / (VISITS[0] - ground_end);
            let point = flight(perch, [span[1] + 0.08, 0.26], progress);
            (point, true, 1., 0., ((VISITS[0] - bird_phase) * 3.).min(1.))
        };
        data[12] = sprite(10, point, [0.065, 0.116], 0.73);
        if flying {
            flap(&mut data[12], [8, 9], time * 6.);
        }
        data[12].atlas[1] = facing;
        data[12].atlas[2] = opacity;
        data[12].pivot[2] = tilt * facing;
    }
    let butterfly_perch = sprite_point(&data[4], [0.46, 0.37]);
    if let Some((point, perched, opacity)) =
        visit(phases[1], [0.12, 0.43], butterfly_perch, [0.05, 0.28])
    {
        data[13] = sprite(13, point, [0.026, 0.046], 0.7);
        if !perched {
            flap(&mut data[13], [12, 13], time * 5.);
        }
        data[13].atlas[1] = if phases[1] < FLIGHT + REST { 1. } else { -1. };
        data[13].atlas[2] = opacity;
    }
    let bee_perch = sprite_point(&data[5], [0.5, 0.42]);
    if let Some((point, perched, opacity)) = visit(phases[2], [0.96, 0.40], bee_perch, [1.06, 0.34])
    {
        data[14] = sprite(15, point, [0.023, 0.041], 0.73);
        if !perched {
            flap(&mut data[14], [11, 14], time * 12.);
        }
        data[14].atlas[1] = if phases[2] < FLIGHT + REST { -1. } else { 1. };
        data[14].atlas[2] = opacity;
    }
    data
}
