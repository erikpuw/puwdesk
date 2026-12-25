//! The lie of the land: where everything stands and how high the ground is.
//!
//! The scene is seen in parallel projection from 38 degrees above: a ground point (X, height Y, Z)
//! lands on screen at x = X, y = Z * KZ - Y * KY. Game points (x, y) are points of the plane at
//! height 0, in pixels of the 1920 x 1080 scene. The art was rendered from these same numbers.

use std::{f32::consts::TAU, sync::LazyLock};

pub type Point = [f32; 2];

pub const W: f32 = 1920.;
pub const H: f32 = 1080.;
pub const KZ: f32 = 0.615_661_5;
pub const KY: f32 = 0.788_010_8;

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub struct Pier {
    pub root: Point,
    pub end: Point,
    pub half: f32,
    pub top: f32,
    pub seat: Point,
    pub lantern: Point,
}
pub const PIER: Pier = Pier {
    root: [1212., 572.],
    end: [728., 640.],
    half: 42.,
    top: 30.,
    seat: [748., 640.],
    lantern: [762., 612.],
};
pub const BUCKET: Point = [806., 620.];
/// How far the lamp hangs above and beside the foot of its post.
pub const LAMP_UP: f32 = 84.;
pub const LAMP_OUT: f32 = -17.;

pub struct House {
    pub at: Point,
    pub yaw: f32,
    pub w: f32,
    pub d: f32,
    pub porch: f32,
    pub wall: f32,
}
pub const HOUSE: House = House {
    at: [1648., 338.],
    yaw: 28. * TAU / 360.,
    w: 268.,
    d: 150.,
    porch: 56.,
    wall: 122.,
};
/// One tree of every kind, clear of the edges of the screen.
pub const TREES: [Point; 5] = [
    [1664., 606.],
    [1778., 584.],
    [1430., 532.],
    [1216., 969.],
    [1366., 411.],
];
/// Clumps of bamboo behind the house, clear of its roof.
pub const BAMBOO: [Point; 3] = [[1862., 206.], [1776., 152.], [1470., 200.]];
pub struct Palm {
    pub at: Point,
    pub height: f32,
    pub lean: f32,
}
pub const PALMS: [Palm; 2] = [
    Palm {
        at: [1296., 272.],
        height: 236.,
        lean: -54.,
    },
    Palm {
        at: [1062., 958.],
        height: 246.,
        lean: -46.,
    },
];
pub const FISH_BOARD: Point = [1236., 668.];
pub const CROP_BOARD: Point = [1306., 806.];

pub struct Pond {
    pub at: Point,
    /// Half width and half depth on the ground.
    pub radius: Point,
    pub top: f32,
    pub water: f32,
    pub deep: f32,
}
pub const POND: Pond = Pond {
    at: [1440., 1018.],
    radius: [188., 96.],
    top: 57.,
    water: 50.,
    deep: 34.,
};
/// A small house for birds; its door is in the middle of the front.
pub struct Shed {
    pub at: Point,
    pub yaw: f32,
    pub w: f32,
    pub d: f32,
}
/// The chickens' house beside his own.
pub const COOP: Shed = Shed {
    at: [1856., 384.],
    yaw: 0.5,
    w: 76.,
    d: 54.,
};
/// The ducks' house beside the pond.
pub const DUCK_HOUSE: Shed = Shed {
    at: [1750., 1000.],
    yaw: 0.8,
    w: 78.,
    d: 54.,
};
/// Both of them, in the order of their eggs.
pub const SHEDS: [&Shed; 2] = [&COOP, &DUCK_HOUSE];
/// The plank the ducks walk on over the pond's stones: x, y and height, from the water to the grass.
pub const PLANK: [[f32; 3]; 3] = [
    [1618., 1010., 46.],
    [1644., 1011., 66.],
    [1676., 1013., 58.],
];
/// The small deck he stands on to feed the pond.
pub struct Deck {
    pub x: f32,
    pub y0: f32,
    pub y1: f32,
    pub half: f32,
    pub top: f32,
}
pub const DECK: Deck = Deck {
    x: 1402.,
    y0: 940.,
    y1: 996.,
    half: 18.,
    top: 60.,
};
/// x, y and radius.
const ROCKS: [[f32; 3]; 13] = [
    [1352., 176., 30.],
    [1384., 158., 19.],
    [1322., 214., 17.],
    [1216., 372., 24.],
    [1196., 398., 13.],
    [1088., 722., 26.],
    [1112., 744., 15.],
    [1058., 760., 14.],
    [986., 1010., 28.],
    [962., 1046., 17.],
    [1236., 780., 15.],
    [1560., 66., 24.],
    [1530., 84., 14.],
];
pub const PLANT_SPOTS: [Point; 7] = [
    [-44., -12.],
    [-15., -13.],
    [15., -12.],
    [44., -12.],
    [-31., 12.],
    [0., 13.],
    [31., 12.],
];
pub const FRUIT_SPOTS: [Point; 7] = [
    [-46., -84.],
    [-14., -72.],
    [24., -80.],
    [50., -96.],
    [-34., -122.],
    [8., -112.],
    [36., -132.],
];
pub const FENCE_Y: f32 = 706.;
const FENCE_X: f32 = 1420.;
const RAMP: Point = [1306., 582.];
const TERRACE: f32 = 40.;
pub const BEDS: [Point; 6] = [
    [1484., 772.],
    [1644., 772.],
    [1804., 772.],
    [1484., 896.],
    [1644., 896.],
    [1804., 896.],
];
/// Half the size of a vegetable bed on screen.
pub const BED: Point = [66., 27.];
/// What the baked ground pictures cover, as left, top, right, bottom.
pub const LAND_RECT: [f32; 4] = [360., -10., 1930., 1090.];
/// What the map of distances to the shore covers.
pub const SHORE_RECT: [f32; 4] = [330., -60., 1950., 1140.];

fn lattice(x: i32, y: i32) -> f32 {
    let h = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263));
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) as f64 / 4_294_967_296.) as f32
}
fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let ease = |v: f32| v * v * (3. - 2. * v);
    let (a, b) = (ease(x - i), ease(y - j));
    let (i, j) = (i as i32, j as i32);
    lerp(
        lerp(lattice(i, j), lattice(i + 1, j), a),
        lerp(lattice(i, j + 1), lattice(i + 1, j + 1), a),
        b,
    )
}
fn layered(mut x: f32, mut y: f32, octaves: i32) -> f32 {
    let (mut sum, mut weight) = (0., 0.5);
    for _ in 0..octaves {
        sum += weight * noise(x, y);
        (x, y) = (x * 2.03 + 17.1, y * 2.03 + 9.7);
        weight *= 0.5;
    }
    sum / (1. - 0.5f32.powi(octaves))
}

/// A smooth line through `points`, turned from scene points into ground points.
fn curve(points: &[Point], per: usize) -> Vec<Point> {
    let mut out = Vec::with_capacity(points.len() * per);
    for i in 0..points.len() - 1 {
        let (p1, p2) = (points[i], points[i + 1]);
        let p0 = points[i.saturating_sub(1)];
        let p3 = points[(i + 2).min(points.len() - 1)];
        for j in 0..per {
            let t = j as f32 / per as f32;
            out.push([0, 1].map(|k| {
                0.5 * (2. * p1[k]
                    + (p2[k] - p0[k]) * t
                    + (2. * p0[k] - 5. * p1[k] + 4. * p2[k] - p3[k]) * t * t
                    + (3. * p1[k] - p0[k] - 3. * p2[k] + p3[k]) * t * t * t)
            }));
        }
    }
    out.push(points[points.len() - 1]);
    out.into_iter().map(|[x, y]| [x, y / KZ]).collect()
}
fn distance(line: &[Point], x: f32, z: f32) -> f32 {
    line.windows(2)
        .map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let along = ((x - a[0]) * dx + (z - a[1]) * dz) / (dx * dx + dz * dz).max(1e-9);
            let t = along.clamp(0., 1.);
            let (ex, ez) = (x - a[0] - dx * t, z - a[1] - dz * t);
            ex * ex + ez * ez
        })
        .fold(f32::MAX, f32::min)
        .sqrt()
}
fn inside(line: &[Point], x: f32, z: f32) -> bool {
    let corner = [2080., 1200. / KZ];
    let mut previous = corner;
    let mut hit = false;
    for &a in line.iter().chain([&corner]) {
        let b = previous;
        if (a[1] > z) != (b[1] > z) && x < (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]) + a[0] {
            hit = !hit;
        }
        previous = a;
    }
    hit
}

struct Lines {
    shore: Vec<Point>,
    lawn: Vec<Point>,
    paths: [Vec<Point>; 3],
}
static LINES: LazyLock<Lines> = LazyLock::new(|| Lines {
    shore: curve(
        &[
            [2080., 64.],
            [1920., 50.],
            [1740., 44.],
            [1570., 60.],
            [1420., 104.],
            [1312., 180.],
            [1240., 286.],
            [1196., 400.],
            [1150., 520.],
            [1082., 650.],
            [1010., 785.],
            [966., 925.],
            [936., 1060.],
            [920., 1200.],
        ],
        8,
    ),
    lawn: curve(
        &[
            [2080., 126.],
            [1920., 112.],
            [1740., 106.],
            [1600., 118.],
            [1490., 154.],
            [1408., 226.],
            [1358., 326.],
            [1330., 436.],
            [1312., 540.],
            [1268., 668.],
            [1212., 800.],
            [1180., 940.],
            [1160., 1070.],
            [1150., 1200.],
        ],
        8,
    ),
    paths: [
        curve(
            &[
                [1206., 578.],
                [1306., 582.],
                [1396., 594.],
                [1480., 566.],
                [1540., 506.],
                [1562., 452.],
                [1574., 424.],
            ],
            10,
        ),
        curve(
            &[
                [1372., 592.],
                [1384., 680.],
                [1386., 780.],
                [1392., 870.],
                [1402., 948.],
            ],
            10,
        ),
        curve(
            &[[1386., 834.], [1500., 838.], [1680., 834.], [1880., 836.]],
            10,
        ),
    ],
});

fn signed(line: &[Point], x: f32, z: f32) -> f32 {
    distance(line, x, z) * if inside(line, x, z) { 1. } else { -1. }
}
/// Distance to the water's edge on the ground, positive on land.
pub fn shore_distance(x: f32, z: f32) -> f32 {
    signed(&LINES.shore, x, z)
}
fn path_distance(x: f32, z: f32) -> f32 {
    let [main, garden, beds] = &LINES.paths;
    distance(main, x, z)
        .min(distance(garden, x, z))
        .min(distance(beds, x, z) * 1.5)
}
fn pond_shape(a: f32) -> f32 {
    1. + 0.07 * (a * 2. + 0.6).sin() + 0.05 * (a * 3. + 2.1).sin()
}
/// A ground point at angle `a` of the pond, `k` of the way to its edge.
pub fn pond_edge(a: f32, k: f32) -> Point {
    let q = pond_shape(a) * k;
    [
        POND.at[0] + a.cos() * POND.radius[0] * q,
        POND.at[1] / KZ + a.sin() * POND.radius[1] * q,
    ]
}
/// About how far the ground point is from the pond's edge, positive inside. The shader has its twin.
pub fn pond_distance(x: f32, z: f32) -> f32 {
    let ex = (x - POND.at[0]) / POND.radius[0];
    let ez = (z - POND.at[1] / KZ) / POND.radius[1];
    let q = ex.hypot(ez);
    let slope = (ex / POND.radius[0]).hypot(ez / POND.radius[1]).max(1e-5);
    (pond_shape(ez.atan2(ex)) - q) * q / slope
}
/// Game points of the reeds on the pond's rim.
pub fn reeds() -> [Point; 3] {
    [[-0.42, 0.98], [0.5, 0.97], [2.72, 0.98]].map(|[a, k]| {
        let [x, z] = pond_edge(a, k);
        [x, z * KZ]
    })
}

pub struct Ground {
    pub height: f32,
    /// Distance to the water's edge, positive on land.
    pub shore: f32,
    /// How much of the step up to the lawn is behind this point, 0 to 1.
    pub step: f32,
}
pub fn ground(x: f32, z: f32) -> Ground {
    let shore = shore_distance(x, z);
    let lawn = signed(&LINES.lawn, x, z);
    let mut base = if shore < 0. {
        -96. * (1. - (-(-shore / 330.).powf(1.12)).exp())
    } else {
        17. * (1. - (-shore / 95.).exp())
    };
    base += (layered(x * 0.012, z * 0.012, 3) - 0.5)
        * if shore < 0. {
            9. * smooth(0., 160., -shore)
        } else {
            5.
        };
    let ramp = if (x - RAMP[0]).abs() < 140. {
        1. - smooth(30., 50., (z - RAMP[1] / KZ).abs())
    } else {
        0.
    };
    let ragged = (layered(x * 0.035, z * 0.035, 3) - 0.5) * 26.;
    let step = lerp(
        smooth(-7., 7., lawn + ragged * 0.8),
        smooth(-58., 26., lawn),
        ramp,
    );
    let roll = (layered(x * 0.006 + 4., z * 0.006, 2) - 0.5) * 14. * smooth(10., 90., lawn);
    let mut height = base + TERRACE * step + roll * step;
    if (x - POND.at[0]).abs() < 320. {
        let p = pond_distance(x, z);
        if p > -80. {
            height =
                lerp(height, POND.top, smooth(-80., -14., p)) - POND.deep * smooth(-4., 44., p);
        }
    }
    Ground {
        height,
        shore,
        step,
    }
}

pub fn on_deck(x: f32, y: f32, pad: f32) -> bool {
    (x - DECK.x).abs() < DECK.half - pad && y > DECK.y0 && y < DECK.y1 - pad
}
/// Along the pier from its end, across it, and its length.
fn pier_local(x: f32, y: f32) -> [f32; 3] {
    let start = PIER.end[1] / KZ;
    let (dx, dz) = (PIER.root[0] - PIER.end[0], PIER.root[1] / KZ - start);
    let length = dx.hypot(dz);
    let (px, pz) = (x - PIER.end[0], y / KZ - start);
    [
        (px * dx + pz * dz) / length,
        (pz * dx - px * dz) / length,
        length,
    ]
}
pub fn on_pier(x: f32, y: f32, pad: f32) -> bool {
    let [u, v, length] = pier_local(x, y);
    u > pad && u < length + 8. && v.abs() < PIER.half - pad
}
/// Feet of the piles that carry the pier.
pub fn piles() -> [Point; 12] {
    let a = ((PIER.root[1] - PIER.end[1]) / KZ).atan2(PIER.root[0] - PIER.end[0]);
    std::array::from_fn(|i| {
        let u = 10. + (i / 2) as f32 * 88.;
        let v = if i % 2 == 0 { -41. } else { 41. };
        [
            PIER.end[0] + u * a.cos() - v * a.sin(),
            PIER.end[1] + (u * a.sin() + v * a.cos()) * KZ,
        ]
    })
}

/// The way of the swell that runs through the piles, on the plane, and the length of its waves.
pub const SWELL: Point = [0.96, 0.28];
pub const SWELL_LENGTH: f32 = 150.;
/// Seconds between two waves.
const SWELL_EVERY: f32 = 3.1;
/// How many waves have gone past a point at sea level; one arrives at every whole number.
pub fn swell(time: f32, [x, y]: Point) -> f32 {
    time / SWELL_EVERY - (x * SWELL[0] + y / KZ * SWELL[1]) / SWELL_LENGTH
}
/// How hard the waves strike each pile: 1 in deep water, 0 on the beach.
pub static PILE_DEPTHS: LazyLock<[f32; 12]> =
    LazyLock::new(|| piles().map(|[x, y]| smooth(3., 26., -ground(x, y / KZ).height)));

/// Along the front of a building, and out from it, from its middle.
fn local(at: Point, yaw: f32, [x, y]: Point) -> Point {
    let (s, c) = yaw.sin_cos();
    let (dx, dz) = (x - at[0], (y - at[1]) / KZ);
    [dx * c + dz * s, -dx * s + dz * c]
}
fn placed(at: Point, yaw: f32, [u, v]: Point) -> Point {
    let (s, c) = yaw.sin_cos();
    [at[0] + u * c - v * s, at[1] + (u * s + v * c) * KZ]
}
pub fn house_local(x: f32, y: f32) -> Point {
    local(HOUSE.at, HOUSE.yaw, [x, y])
}
pub fn house_at(u: f32, v: f32) -> Point {
    placed(HOUSE.at, HOUSE.yaw, [u, v])
}
impl Shed {
    /// The point `out` in front of its door, or behind it when negative.
    pub fn door(&self, out: f32) -> Point {
        placed(self.at, self.yaw, [0., self.d / 2. + out])
    }
    /// Where he stands to gather the eggs, out of the birds' way.
    pub fn beside_door(&self, side: f32) -> Point {
        placed(self.at, self.yaw, [side, self.d / 2. + 26.])
    }
    /// How much is still to be seen of somebody at the point who goes in: 1 outside, 0 inside.
    pub fn shows(&self, p: Point) -> f32 {
        let [u, v] = local(self.at, self.yaw, p);
        if u.abs() < self.w / 2. && v.abs() < self.d / 2. {
            smooth(-14., -1., v - self.d / 2.)
        } else {
            1.
        }
    }
    fn is_near(&self, p: Point) -> bool {
        let [u, v] = local(self.at, self.yaw, p);
        u.abs() < self.w / 2. + 14. && v.abs() < self.d / 2. + 14.
    }
}
/// How high the plank is at the point, if it is on it.
fn plank([x, y]: Point) -> Option<f32> {
    PLANK.windows(2).find_map(|ends| {
        let ([ax, ay, from], [bx, by, to]) = (ends[0], ends[1]);
        let t = (x - ax) / (bx - ax);
        let on = (0. ..=1.).contains(&t) && (y - lerp(ay, by, t)).abs() < 8.;
        on.then(|| lerp(from, to, t))
    })
}
/// Where he stands in front of his door.
pub fn door() -> Point {
    house_at(-10., HOUSE.d / 2. + 16.)
}
/// A screen point of the house, `up` above its floor.
pub fn house_top(u: f32, v: f32, up: f32) -> Point {
    let [x, y] = house_at(u, v);
    [x, foot(HOUSE.at)[1] - HOUSE.at[1] + y - up * KY]
}

/// How high somebody at the game point stands, decks and porch included.
pub fn stand(x: f32, y: f32) -> f32 {
    if on_deck(x, y, 0.) {
        return DECK.top;
    }
    if let Some(height) = plank([x, y]) {
        return height;
    }
    let [u, v, length] = pier_local(x, y);
    let height = ground(x, y / KZ).height;
    if v.abs() < PIER.half + 4. && u > -6. && u < length + 26. {
        return height.max(lerp(PIER.top, height, smooth(length - 6., length + 26., u)));
    }
    let [u, v] = house_local(x, y);
    if u.abs() < HOUSE.w / 2. && v > 0. && v < HOUSE.d / 2. + HOUSE.porch {
        height + 12.
    } else {
        height
    }
}
/// Screen point of somebody at the game point, raised by `up`.
pub fn lift([x, y]: Point, up: f32) -> Point {
    [x, y - (stand(x, y) + up) * KY]
}
/// Screen point of the bare ground under a game point.
pub fn foot([x, y]: Point) -> Point {
    [x, y - ground(x, y / KZ).height * KY]
}
/// Screen point on the pond's surface.
pub fn pool([x, y]: Point) -> Point {
    [x, y - POND.water * KY]
}
/// Screen point of a palm's crown.
pub fn crown(palm: usize) -> Point {
    let Palm { at, height, lean } = PALMS[palm];
    let [x, y] = foot(at);
    [x + lean, y - 8. * KZ - height * KY]
}
/// The game point under a screen point.
pub fn pick([x, seen]: Point) -> Point {
    let mut y = seen;
    for _ in 0..12 {
        y = lerp(y, seen + stand(x, y).max(0.) * KY, 0.7);
    }
    [x, y]
}

fn near(x: f32, y: f32, p: Point, rx: f32, ry: f32) -> bool {
    ((x - p[0]) / rx).powi(2) + ((y - p[1]) / ry).powi(2) < 1.
}
/// Whether he can stand at the game point.
pub fn is_free(x: f32, y: f32) -> bool {
    if near(x, y, PIER.lantern, 15., 10.) || near(x, y, BUCKET, 19., 13.) {
        return false;
    }
    if on_pier(x, y, 12.) || on_deck(x, y, 6.) {
        return true;
    }
    if pond_distance(x, y / KZ) > -14. || !(150. ..=1046.).contains(&y) || x > 1896. {
        return false;
    }
    let [u, v] = house_local(x, y);
    if u.abs() < HOUSE.w / 2. + 20.
        && v > -HOUSE.d / 2. - 16.
        && v < HOUSE.d / 2. + HOUSE.porch + 16.
        && !((u + 10.).abs() < 28. && v > HOUSE.d / 2. + 10.)
    {
        return false;
    }
    let ground = ground(x, y / KZ);
    let way = (x - RAMP[0]).abs() < 120. && path_distance(x, y / KZ) < 21.;
    if ground.shore < 34. || (!way && ground.step > 0.03 && ground.step < 0.985) {
        return false;
    }
    !is_blocked(x, y)
}
/// Something stands on this ground point: a bed, a trunk, a rock, a board, a shed or the fence.
pub fn is_blocked(x: f32, y: f32) -> bool {
    BEDS.iter()
        .any(|b| (x - b[0]).abs() < BED[0] + 13. && (y - b[1]).abs() < BED[1] + 12.)
        || TREES.iter().any(|t| near(x, y, *t, 24., 15.))
        || PALMS.iter().any(|p| near(x, y, p.at, 24., 15.))
        || BAMBOO.iter().any(|b| near(x, y, *b, 32., 20.))
        || ROCKS
            .iter()
            .any(|[rx, ry, r]| near(x, y, [*rx, *ry], r + 11., (r + 11.) * KZ))
        || near(x, y, FISH_BOARD, 50., 15.)
        || [COOP, DUCK_HOUSE].iter().any(|shed| shed.is_near([x, y]))
        || near(x, y, [CROP_BOARD[0], CROP_BOARD[1] + 8.], 50., 24.)
        || (x > FENCE_X - 12. && (y - FENCE_Y).abs() < 11.)
}

pub fn is_near(p: Point, middle: Point, rx: f32, ry: f32) -> bool {
    near(p[0], p[1], middle, rx, ry)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The art was baked from the mock's ground; the game must stand on the same one.
    #[test]
    fn the_ground_is_the_one_the_art_was_baked_from() {
        for [x, y, height, shore, stands] in [
            [600., 500., -76.795, -534.234, -76.795],
            [1100., 700., 6.493, 43.32, 6.493],
            [1306., 582., 48.54, 178.268, 48.54],
            [1440., 1018., 56.331, 491.68, 56.331],
            [1402., 960., 56.645, 439.437, 60.],
            [1850., 200., 58.522, 249.167, 58.522],
            [900., 618., -40.611, -189.094, 30.],
        ] {
            let ground = ground(x, y / KZ);
            assert!(
                (ground.height - height).abs() < 0.05,
                "{x} {y} {}",
                ground.height
            );
            assert!(
                (ground.shore - shore).abs() < 0.05,
                "{x} {y} {}",
                ground.shore
            );
            assert!((stand(x, y) - stands).abs() < 0.05, "{x} {y}");
        }
    }
}
