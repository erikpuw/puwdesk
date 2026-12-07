pub const FLORA_COUNT: usize = 12;
pub const SPRITE_COUNT: usize = 25;

pub(super) fn random_unit(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed as f32 / u32::MAX as f32
}

#[derive(Clone)]
pub struct Wildlife {
    starts: [f32; 3],
    seed: u32,
}

impl Wildlife {
    pub fn new(seed: u32) -> Self {
        let mut seed = seed.max(1);
        let starts = std::array::from_fn(|_| 4. + random_unit(&mut seed) * 26.);
        Self { starts, seed }
    }

    pub fn update(&mut self, time: f32) {
        for index in 0..self.starts.len() {
            if time >= self.starts[index] + 14. {
                self.postpone(index, time);
            }
        }
    }

    pub fn postpone(&mut self, index: usize, time: f32) {
        if let Some(start) = self.starts.get_mut(index) {
            let (minimum, range) = [(25., 65.), (12., 38.), (10., 35.)][index];
            *start = time + minimum + random_unit(&mut self.seed) * range;
        }
    }

    pub fn phases(&self, time: f32) -> [f32; 3] {
        self.starts.map(|start| time - start)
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
    if !(0. ..14.).contains(&phase) {
        None
    } else if phase < 4. {
        Some((flight(from, perch, phase / 4.), false, (phase * 3.).min(1.)))
    } else if phase < 10. {
        Some((perch, true, 1.))
    } else {
        Some((
            flight(perch, to, (phase - 10.) / 4.),
            false,
            ((14. - phase) * 3.).min(1.),
        ))
    }
}

pub fn sprites(
    time: f32,
    pointer_wind: f32,
    reduced_motion: bool,
    phases: [f32; 3],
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
            let gust = (time * 2.4 - point[0] * 6.).sin() * envelope * 0.007;
            plant.atlas[3] =
                (gust + (time * 1.1 + index as f32).sin() * 0.0006 + pointer_wind * 0.25)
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
    if let Some((point, perched, opacity)) = visit(
        bird_phase,
        [span[0] - 0.08, 0.28],
        [0.56, 0.565],
        [span[1] + 0.08, 0.26],
    ) {
        let tile = if perched {
            10
        } else {
            8 + ((time * 8.) as u32 & 1)
        };
        data[12] = sprite(tile, point, [0.065, 0.116], 0.73);
        data[12].atlas[2] = opacity;
    }
    let butterfly_perch = sprite_point(&data[4], [0.46, 0.37]);
    if let Some((point, perched, opacity)) =
        visit(phases[1], [0.12, 0.43], butterfly_perch, [0.05, 0.28])
    {
        let tile = if perched {
            13
        } else {
            12 + ((time * 5.) as u32 & 1)
        };
        data[13] = sprite(tile, point, [0.026, 0.046], 0.7);
        data[13].atlas[1] = if phases[1] < 10. { 1. } else { -1. };
        data[13].atlas[2] = opacity;
    }
    let bee_perch = sprite_point(&data[5], [0.5, 0.42]);
    if let Some((point, perched, opacity)) = visit(phases[2], [0.96, 0.40], bee_perch, [1.06, 0.34])
    {
        let tile = if perched {
            15
        } else if (time * 12.) as u32 & 1 == 0 {
            11
        } else {
            14
        };
        data[14] = sprite(tile, point, [0.023, 0.041], 0.73);
        data[14].atlas[1] = if phases[2] < 10. { -1. } else { 1. };
        data[14].atlas[2] = opacity;
    }
    data
}
