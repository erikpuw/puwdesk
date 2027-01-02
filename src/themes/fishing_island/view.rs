//! Turns the state of the island into things to draw: uniforms, picture quads in painting order,
//! and the fine strokes and words that go on top.

use super::{
    atlas,
    data::{EGGS, FISH, GOODS, Rarity, SAILFISH},
    frame,
    game::{
        Act, BitKind, Board, CLICK, FIGHT, FULL_TREE, Game, LANDED, LEAP, PUFF_LIFE, Phase, RINGS,
        TAG_LIFE,
    },
    terrain::{
        self as land, BAMBOO, BEDS, BUCKET, FENCE_Y, FRUIT_SPOTS, H, HOUSE, KY, KZ, LAMP_OUT,
        LAMP_UP, LAND_RECT, PALMS, PIER, POND, Point, SHEDS, SHORE_RECT, SWELL, SWELL_LENGTH,
        TREES, W, lerp, smooth,
    },
    yard::{Bird, GRAIN, bowls},
};
use crate::{i18n::Words, themes::random_unit};
use std::f32::consts::{FRAC_PI_4, PI};

type Rgb = [f32; 3];
pub type Color = [f32; 4];

/// Rows of the sea's own picture; larger screens stretch it.
pub const SEA_ROWS: u32 = 540;
/// Atlas pixels of the ground per scene pixel.
const LAND_DETAIL: f32 = 2.;
/// The most raindrops at once, which leaves room for the scene in the renderer's buffer.
const MAX_DROPS: f32 = 780.;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Uniform {
    frame: [f32; 4],
    /// Time, exposure, cloud strength, cloud time.
    time: [f32; 4],
    light: [[f32; 4]; 4],
    lamps: [f32; 4],
    sky: [f32; 4],
    rings: [[f32; 4]; RINGS],
    shoal: [[f32; 4]; 8],
    school: [[f32; 4]; 8],
    /// Point on the water, heading, speed.
    ducks: [[f32; 4]; 3],
    /// How the path behind each duck bends, and how hard it rocks.
    wakes: [[f32; 4]; 3],
    /// Where the swimming fish lie in the atlas: two kinds of the sea, then the pond's.
    swim: [[f32; 4]; 3],
    /// Foot of each post, how hard waves strike it, and the part of a wave gone by since the last.
    piles: [[f32; 4]; 12],
    /// The way of the swell, waves per unit of length, and waves so far.
    swell: [f32; 4],
    land: [f32; 4],
    shore: [f32; 4],
    lamp_at: [f32; 4],
    /// Wind, rain and storm strength, and the light of a lightning flash.
    weather: [f32; 4],
    /// The way to the sun or the moon, and whether things cast shadows.
    sun: [f32; 4],
    /// What it gives to a surface that faces it.
    beam: [f32; 4],
    /// Turns a point of the scene into one of the shadow map: across, down, away from the sun.
    shade: [[f32; 4]; 3],
}
/// One picture: a corner and two edges in scene points, a part of the atlas, and a tint.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Quad {
    origin: [f32; 2],
    ex: [f32; 2],
    ey: [f32; 2],
    uv: [f32; 4],
    color: Color,
    /// How high the anchor of the picture lies.
    up: f32,
}
/// Something solid that keeps the sun off what is behind it: the shape of the picture `name`.
pub struct Cast {
    pub name: String,
    pub at: [f32; 3],
    pub grow: Point,
    /// How far its top leans to the right, per unit of height.
    pub lean: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pond,
    Shade,
    Sprite,
    Glow,
}
/// Quads of one kind that follow each other.
#[derive(Clone, Copy)]
pub struct Run {
    pub kind: Kind,
    pub first: u32,
    pub count: u32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}
/// The look of a line of text: size in scene pixels and weight.
#[derive(Clone, Copy, PartialEq)]
pub struct Font {
    pub size: f32,
    pub weight: i32,
}
/// A stroke, a shape or a word, in scene points.
pub enum Ink {
    /// A bent line: from, the point that pulls it, to.
    Curve {
        points: [Point; 3],
        width: f32,
        color: Color,
    },
    Oval {
        at: Point,
        radius: Point,
        turn: f32,
        color: Color,
    },
    /// The line of an oval.
    Ring {
        at: Point,
        radius: Point,
        width: f32,
        color: Color,
    },
    /// A ball lit from the left top, of which only the part inside `clip` shows.
    Ball {
        at: Point,
        radius: Point,
        colors: [Color; 2],
        clip: [f32; 4],
    },
    /// Left, top, right, bottom.
    Box {
        rect: [f32; 4],
        radius: f32,
        color: Color,
    },
    /// A sheet of paper with a border and a soft shadow.
    Paper {
        rect: [f32; 4],
        radius: f32,
        opacity: f32,
    },
    /// `at` is the middle of the line's height.
    Text {
        text: String,
        at: Point,
        font: Font,
        align: Align,
        color: Color,
    },
}
pub struct Frame {
    pub uniform: Uniform,
    /// The light of the pictures on an open board, which is always that of noon.
    pub noon: Uniform,
    pub quads: Vec<Quad>,
    pub runs: Vec<Run>,
    pub casts: Vec<Cast>,
    pub ink: Vec<Ink>,
    /// Pictures on the open board, drawn over the ink.
    pub pictures: Option<Run>,
    /// Size of the sea's own picture.
    pub sea: [u32; 2],
    /// Screen pixels per scene pixel, and the screen point of the scene's left top corner.
    pub scale: f32,
    pub corner: Point,
}

// ---------- Light by the hour ----------

/// Hour, sky, sun (the moon at night), low sun.
type Light = (f32, Rgb, Rgb, Rgb);
const NIGHT: [Rgb; 3] = [[0.5, 0.66, 0.92], [0.5, 0.62, 0.84], [0.; 3]];
const DAY: [Light; 12] = [
    (0.0, NIGHT[0], NIGHT[1], NIGHT[2]),
    (4.7, NIGHT[0], NIGHT[1], NIGHT[2]),
    (5.7, [0.75, 0.8, 1.25], [0.12, 0.12, 0.16], [1.3, 0.75, 0.5]),
    (7.0, [1.1, 1.25, 1.5], [0.6, 0.5, 0.45], [1.9, 1.35, 0.8]),
    (
        9.0,
        [1.05, 1.42, 1.82],
        [1.8, 1.48, 1.5],
        [0.15, 0.12, 0.07],
    ),
    (
        12.0,
        [1.04, 1.45, 1.87],
        [2.02, 1.65, 1.75],
        [0.0, 0.0, 0.0],
    ),
    (
        15.5,
        [1.03, 1.36, 1.7],
        [1.8, 1.42, 1.35],
        [0.25, 0.17, 0.09],
    ),
    (17.2, [1.2, 1.45, 1.7], [0.6, 0.42, 0.3], [2.4, 1.55, 0.7]),
    (
        18.4,
        [0.95, 1.0, 1.4],
        [0.08, 0.08, 0.14],
        [2.2, 1.05, 0.45],
    ),
    (19.6, [0.7, 0.85, 1.4], [0.4, 0.45, 0.8], [0.05, 0.03, 0.04]),
    (21.0, NIGHT[0], NIGHT[1], NIGHT[2]),
    (24.0, NIGHT[0], NIGHT[1], NIGHT[2]),
];
fn sunlight(hour: f32) -> [Rgb; 3] {
    let next = DAY.iter().position(|d| d.0 >= hour).unwrap_or(11).max(1);
    let (a, b) = (DAY[next - 1], DAY[next]);
    let q = ((hour - a.0) / (b.0 - a.0)).clamp(0., 1.);
    let mix = |a: Rgb, b: Rgb| [0, 1, 2].map(|i| lerp(a[i], b[i], q));
    // Between sun and moon neither shines, so that shadows never jump from one side to the other.
    let shines = smooth(0., 0.5, (hour - DAWN).abs()) * smooth(0., 0.5, (hour - DUSK).abs());
    let [sun, low] = [mix(a.2, b.2), mix(a.3, b.3)].map(|c| c.map(|v| v * shines));
    [mix(a.1, b.1), sun, low]
}
/// The hours at which sun and moon take turns.
const DAWN: f32 = 5.1;
const DUSK: f32 = 19.1;
/// The way to the sun, or at night to the moon: up on the right, over the sea in front of the
/// island, down on the left. It never gets so low that shadows cover everything. It moves every
/// half minute, too little to be seen, so that the edges of shadows keep still in between.
fn toward_sun(hour: f32) -> [f32; 3] {
    let hour = (hour * 120.).floor() / 120.;
    let part = if (DAWN..DUSK).contains(&hour) {
        (hour - DAWN) / (DUSK - DAWN)
    } else {
        (hour - DUSK).rem_euclid(24.) / (24. - DUSK + DAWN)
    };
    let (s, c) = (PI * part).sin_cos();
    unit([c, 0.34 + 0.8 * s, 0.16 + 0.42 * s])
}
fn unit(v: [f32; 3]) -> [f32; 3] {
    let length = v.iter().map(|v| v * v).sum::<f32>().sqrt();
    v.map(|v| v / length)
}
/// Looks at the island from the sun: the map covers whatever can be seen of it.
fn shade_map(to: [f32; 3]) -> [[f32; 4]; 3] {
    let [x, y, z] = to;
    let across = unit([z, 0., -x]);
    let down = [
        across[1] * z - across[2] * y,
        across[2] * x - across[0] * z,
        across[0] * y - across[1] * x,
    ];
    let row = |axis: [f32; 3], [bottom, top]: [f32; 2]| {
        // The garden lies above the sea, so the lower edge of the picture is further in front.
        let reach = [[330., 1990.], [bottom, top], [-30., 1145. / KZ]];
        let ends = [f32::min, f32::max].map(|pick| {
            (0..3)
                .map(|i| pick(axis[i] * reach[i][0], axis[i] * reach[i][1]))
                .sum::<f32>()
        });
        let size = ends[1] - ends[0];
        [
            axis[0] / size,
            axis[1] / size,
            axis[2] / size,
            -ends[0] / size,
        ]
    };
    [
        row(across, [0., 260.]),
        row(down, [0., 260.]),
        row(to.map(|v| -v), [-110., 700.]),
    ]
}
/// The same light under rain clouds: grey, dim and without sunshine; lightning whitens it.
fn overcast([sky, sun, low]: [Rgb; 3], [_, rain, storm, flash]: [f32; 4]) -> [Rgb; 3] {
    let luma = |c: Rgb| c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
    let gray = rain * 0.8 + storm * 0.2;
    let dark = 1. - rain * 0.1 - storm * 0.25;
    let scattered = luma(sky) + luma(sun) * 0.05 + luma(low) * 0.12;
    [
        [0, 1, 2].map(|i| {
            lerp(sky[i], scattered * [0.8, 1., 1.36][i], gray) * dark + flash * [1.1, 1.25, 1.6][i]
        }),
        sun.map(|v| v * (1. - gray * 0.9) * dark),
        low.map(|v| v * (1. - gray * 0.85) * dark),
    ]
}
fn nightness(hour: f32) -> f32 {
    if hour < 12. {
        1. - smooth(5., 6.6, hour)
    } else {
        smooth(17.9, 19.6, hour)
    }
}
fn wide([r, g, b]: Rgb) -> [f32; 4] {
    [r, g, b, 0.]
}
fn hex(color: u32) -> Rgb {
    [16, 8, 0].map(|shift| ((color >> shift) & 255) as f32 / 255.)
}
fn paint(color: u32, alpha: f32) -> Color {
    let [r, g, b] = hex(color);
    [r, g, b, alpha]
}

// ---------- Pictures ----------

struct Put {
    grow: Point,
    /// How far the top leans to the right, per pixel of height.
    lean: f32,
    turn: f32,
    pivot: Point,
    alpha: f32,
    /// Atlas pixels left out along each side, for patches that must fit without a seam.
    inset: f32,
}
const PUT: Put = Put {
    grow: [1., 1.],
    lean: 0.,
    turn: 0.,
    pivot: [0.; 2],
    alpha: 1.,
    inset: 0.,
};
/// The frame of the man and, while he holds it, how the rod is raised and bent.
struct Pose {
    name: String,
    rod: Option<[f32; 2]>,
}
/// Things with a height, drawn from the back to the front.
enum Thing {
    House,
    Tree(usize),
    Palm(usize),
    Crop(usize),
    Fence,
    /// The house of the chickens or of the ducks.
    Shed(usize),
    Board(Board),
    Reed(usize),
    Bamboo(usize),
    Animal(usize),
    Bowl(usize),
    Crab(usize),
    Duck(usize),
    Bucket,
    Lantern,
    Man,
}

/// Where the anchor of a picture is: a point on the screen, and how high it lies.
#[derive(Clone, Copy)]
struct Spot {
    at: Point,
    up: f32,
}
impl From<Point> for Spot {
    /// For pictures whose shape already knows its height.
    fn from(at: Point) -> Self {
        Self { at, up: 0. }
    }
}
/// The spot `up` above the sea and over the game point.
fn above([x, y]: Point, up: f32) -> Spot {
    Spot {
        at: [x, y - up * KY],
        up,
    }
}
fn foot(p: Point) -> Spot {
    above(p, land::ground(p[0], p[1] / KZ).height)
}
fn lift(p: Point) -> Spot {
    above(p, land::stand(p[0], p[1]))
}
fn pool(p: Point) -> Spot {
    above(p, POND.water)
}

struct Painter<'a> {
    game: &'a Game,
    /// Everything that sways follows this clock, which stands still under reduced motion.
    sway: f32,
    shine: Rgb,
    night: f32,
    quads: Vec<Quad>,
    runs: Vec<Run>,
    casts: Vec<Cast>,
    /// Whether what is put into the scene now casts a shadow.
    casting: bool,
    ink: Vec<Ink>,
    air: [f32; 4],
    /// Left, top, width and height of what the screen shows, in scene points.
    view: [f32; 4],
}

/// `measure` tells how wide a text will be.
pub fn draw(game: &Game, size: [u32; 2], measure: &mut dyn FnMut(&str, Font) -> f32) -> Frame {
    let (scale, corner) = frame(size);
    let calm = game.reduced_motion;
    let sway = if calm { 0. } else { game.time };
    let air = game.air();
    let [wind, rain, storm, _] = air;
    let [sky, sun, low] = overcast(sunlight(game.hour), air);
    let night = nightness(game.hour);
    let lamp = [9., 4.7, 1.9].map(|v| v * night);
    let shine = [0, 1, 2].map(|i| {
        let light = sky[i] * 0.9 + sun[i] + low[i] * 0.6 + lamp[i] * 0.02;
        (light / [2.95, 2.95, 3.43][i]).powf(0.45).clamp(0.2, 1.05)
    });
    let flicker = 1. + (sway * 7.).sin() * 0.03 + (sway * 13.7).sin() * 0.03;
    let sea_scale = (SEA_ROWS as f32 / size[1].max(1) as f32).min(1.);
    let sea = size.map(|v| ((v as f32 * sea_scale).ceil() as u32).max(1));
    let detail = |scale: f32| (LAND_DETAIL / scale).log2().clamp(0., 2.);

    let view = [
        -corner[0] / scale,
        -corner[1] / scale,
        size[0] as f32 / scale,
        size[1] as f32 / scale,
    ];
    // The sea mirrors a deep blue sky, or grey clouds.
    let mirror = |i: usize| {
        let blue = lerp([0.5, 0.72, 0.92][i], [0.64, 0.72, 0.78][i], rain);
        sky[i] * blue * 0.45 + low[i] * 0.2
    };

    let porch = porch_lamp();
    let to = toward_sun(game.hour);
    let beam = |sun: Rgb, low: Rgb| wide([0, 1, 2].map(|i| sun[i] * 1.3 + low[i] * 2.2));
    let mut uniform = Uniform {
        frame: view,
        time: [
            if calm { game.time * 0.3 } else { game.time },
            0.66,
            1. - rain,
            sway,
        ],
        light: [sky, sun, lamp, low].map(wide),
        lamps: [
            flicker,
            if game.is_asleep() { 0. } else { 1. },
            detail(scale),
            detail(scale * sea_scale),
        ],
        sky: [
            mirror(0),
            mirror(1),
            mirror(2),
            if calm {
                0.
            } else {
                1. + wind * 0.25 + storm * 0.35
            },
        ],
        rings: [[0.; 4]; RINGS],
        shoal: game.shoal.map(|f| [f.at[0], f.at[1], f.heading, f.size]),
        school: [[0.; 4]; 8],
        ducks: [[0.; 4]; 3],
        wakes: [[0.; 4]; 3],
        swim: [0, 1, 2 + game.progress.pond.kind].map(swim_sheet),
        piles: strikes(game),
        swell: [
            SWELL[0],
            SWELL[1],
            1. / SWELL_LENGTH,
            land::swell(game.time, [0.; 2]),
        ],
        land: LAND_RECT,
        shore: SHORE_RECT,
        lamp_at: [
            PIER.lantern[0] + LAMP_OUT,
            PIER.lantern[1] + (PIER.top + LAMP_UP) * KY,
            porch[0],
            porch[1],
        ],
        weather: air,
        sun: [to[0], to[1], to[2], 1.],
        beam: beam(sun, low),
        shade: shade_map(to),
    };
    for (slot, ring) in uniform.rings.iter_mut().zip(&game.rings) {
        *slot = [ring.at[0], ring.at[1], ring.strength, ring.age];
    }
    let grown = game.pond_size();
    for (slot, fish) in uniform.school.iter_mut().zip(&game.school) {
        let [x, y] = land::pool(fish.at);
        *slot = [x, y, fish.heading, grown];
    }
    for (i, duck) in game.yard.ducks.iter().enumerate() {
        let ([x, y], speed) = (land::pool(duck.body.at), duck.body.speed);
        // On land it leaves the water alone.
        let x = if duck.is_afloat() { x } else { -9999. };
        uniform.ducks[i] = [x, y, duck.body.heading, speed];
        let bend = (duck.turning / speed.max(4.)).clamp(-0.03, 0.03);
        uniform.wakes[i] = [bend, duck.heave.abs().min(1.5), 0., 0.];
    }
    let [sky, sun, low] = sunlight(12.);
    let noon = Uniform {
        time: [0., 0.72, 0., 0.],
        light: [sky, sun, [0.; 3], low].map(wide),
        lamps: [0.; 4],
        weather: [0.; 4],
        sun: [-0.59, 0.73, 0.35, 0.],
        beam: beam(sun, low),
        ..uniform
    };

    let mut painter = Painter {
        game,
        sway,
        shine,
        night,
        quads: Vec::with_capacity(256),
        runs: Vec::new(),
        casts: Vec::with_capacity(96),
        casting: true,
        ink: Vec::new(),
        air,
        view,
    };
    let pictures = painter.scene(measure);
    let Painter {
        quads,
        runs,
        casts,
        ink,
        ..
    } = painter;
    Frame {
        uniform,
        noon,
        quads,
        runs,
        casts,
        ink,
        pictures,
        sea,
        scale,
        corner,
    }
}

fn porch_lamp() -> Point {
    land::house_top(30., HOUSE.d / 2. + 11., 82.)
}
/// Where a fish hangs that nobody holds: above the bucket on the pier.
fn over_bucket() -> Point {
    land::lift(BUCKET, 88.)
}
/// Corner of a sheet of swimming fish in the atlas and the size of one of its pictures.
/// Across are the headings, down are the beats of the tail.
const SWIM_SHEET: [f32; 2] = [16., 6.];
fn swim_sheet(kind: usize) -> [f32; 4] {
    let size = atlas::size(false);
    atlas::sprite(&format!("swim{kind}")).map_or([0.; 4], |s| {
        [
            s.atlas[0] / size[0],
            s.atlas[1] / size[1],
            s.size[0] / SWIM_SHEET[0] / size[0],
            s.size[1] / SWIM_SHEET[1] / size[1],
        ]
    })
}
/// The posts of the pier for the shader. No two waves strike with the same force.
fn strikes(game: &Game) -> [[f32; 4]; 12] {
    let mut out = [[0.; 4]; 12];
    for (i, (slot, [x, y])) in out.iter_mut().zip(land::piles()).enumerate() {
        let waves = land::swell(game.time, [x, y]);
        let uneven = 0.8 + 0.2 * (waves.floor() * 2.4 + i as f32 * 1.7).sin();
        *slot = [x, y, land::PILE_DEPTHS[i] * uneven, waves.rem_euclid(1.)];
    }
    out
}

impl Painter<'_> {
    fn dim(&self, color: u32, alpha: f32) -> Color {
        let [r, g, b] = hex(color);
        let [x, y, z] = self.shine;
        [(r * x).min(1.), (g * y).min(1.), (b * z).min(1.), alpha]
    }
    fn wind(&self, i: usize) -> f32 {
        let i = i as f32;
        let blow = self.air[0] + self.air[2] * 0.4;
        let swing = (self.sway * 0.9 + i * 2.1).sin() * 0.010 * (1. + blow * 1.2)
            + (self.sway * 2.3 + i).sin() * 0.004 * (1. + blow * 2.5);
        // Gusts come in from the sea and bend everything to the right.
        swing + blow * (0.075 + 0.030 * (self.sway * 0.5 + i * 0.4).sin())
    }
    fn push(&mut self, kind: Kind, quad: Quad) {
        let first = self.quads.len() as u32;
        match self.runs.last_mut() {
            Some(run) if run.kind == kind => run.count += 1,
            _ => self.runs.push(Run {
                kind,
                first,
                count: 1,
            }),
        }
        self.quads.push(quad);
    }
    fn put(&mut self, name: &str, at: impl Into<Spot>) {
        self.put_with(name, at, PUT);
    }
    fn put_with(&mut self, name: &str, spot: impl Into<Spot>, put: Put) {
        let Spot { at: [x, y], up } = spot.into();
        let Some(sprite) = atlas::sprite(name) else {
            return;
        };
        let shadow = name.contains("hadow");
        if self.casting && !shadow && put.alpha > 0.5 {
            self.casts.push(Cast {
                name: name.into(),
                at: [x, up, (y + up * KY) / KZ],
                grow: put.grow,
                lean: put.lean * KY,
            });
        }
        let (s, c) = put.turn.sin_cos();
        let place = |i: f32, j: f32| {
            let a = (sprite.at[0] + i / sprite.detail - put.pivot[0]) * put.grow[0];
            let b = (sprite.at[1] + j / sprite.detail - put.pivot[1]) * put.grow[1];
            [x + a * c - b * s - b * put.lean, y + a * s + b * c]
        };
        let (near, far) = (put.inset, sprite.size.map(|v| v - put.inset));
        let origin = place(near, near);
        let (right, below) = (place(far[0], near), place(near, far[1]));
        let atlas = atlas::size(shadow);
        let uv = |i: usize, v: f32| (sprite.atlas[i] + v) / atlas[i];
        self.push(
            if shadow { Kind::Shade } else { Kind::Sprite },
            Quad {
                origin,
                ex: [right[0] - origin[0], right[1] - origin[1]],
                ey: [below[0] - origin[0], below[1] - origin[1]],
                uv: [uv(0, near), uv(1, near), uv(0, far[0]), uv(1, far[1])],
                color: [1., 1., 1., put.alpha],
                up,
            },
        );
    }
    fn glow(&mut self, [x, y]: Point, r: f32, [red, green, blue]: Rgb, alpha: f32) {
        self.push(
            Kind::Glow,
            Quad {
                origin: [x - r, y - r],
                ex: [r * 2., 0.],
                ey: [0., r * 2.],
                uv: [-1., -1., 1., 1.],
                color: [red, green, blue, alpha],
                up: 0.,
            },
        );
    }

    fn scene(&mut self, measure: &mut dyn FnMut(&str, Font) -> f32) -> Option<Run> {
        let game = self.game;
        let pose = self.pose();
        self.ground(&pose);
        self.things(&pose);
        self.casting = false;
        let man = land::lift(game.man.at, 0.);
        let hand = atlas::sprite(&format!("act_{}", pose.name)).map_or(man, |sprite| {
            [man[0] + sprite.hand[0], man[1] + sprite.hand[1]]
        });
        self.flying();
        self.lights();
        self.smoke();
        self.rain();
        self.lightning();
        self.line(&pose, hand);
        self.drops();
        self.marks();
        self.words(measure);
        game.board.map(|board| self.board(board))
    }

    fn pose(&self) -> Pose {
        let game = self.game;
        let (man, line) = (&game.man, &game.line);
        let cycle = |v: f32, n: usize| (v.max(0.) as usize) % n;
        let side = (man.face / FRAC_PI_4).round().rem_euclid(8.) as usize;
        let still = |name: String| Pose { name, rod: None };
        let walk = || still(format!("walk{side}_{}", cycle(man.step * 8., 8)));
        if !man.path.is_empty() {
            return walk();
        }
        if line.on {
            let (time, since) = (game.time, line.since);
            let (name, rod) = match line.phase {
                Phase::Wait => (
                    if time % 4.3 < 0.14 {
                        "nap_0".into()
                    } else {
                        format!("sit_{}", cycle(time * 2.2, 4))
                    },
                    [0.5 + (time * 1.1).sin() * 0.02, 7.],
                ),
                Phase::Bite => (
                    format!("bite_{}", cycle(time * 11., 2)),
                    [
                        0.56 + (time * 26.).sin() * 0.025,
                        26. + (time * 22.).sin() * 5.,
                    ],
                ),
                Phase::Cast => {
                    let q = since / 1.25;
                    let back = smooth(0., 0.42, q) * (1. - smooth(0.5, 0.66, q));
                    let whip = smooth(0.46, 0.56, q) * (1. - smooth(0.62, 0.8, q));
                    (
                        format!("cast_{}", ((q * 8.).round() as usize).min(8)),
                        [lerp(0.5, 2.3, back), lerp(4., -16., whip)],
                    )
                }
                Phase::Reel => (
                    format!("reel_{}", cycle(time * 9., 4)),
                    [
                        lerp(0.5, 1.08, smooth(0., 0.5, since)),
                        (34. + (line.pull[0] * 0.09 + time * 19.).sin() * 6.)
                            * (1. - smooth(FIGHT + 0.5, LANDED, since))
                            + 4.,
                    ],
                ),
                Phase::Show => return still("show_0".into()),
            };
            return Pose {
                name,
                rod: Some(rod),
            };
        }
        let since = man.since;
        still(match man.act {
            Some(Act::Enter | Act::Leave) if (0.5..1.45).contains(&since) => return walk(),
            Some(Act::Stock | Act::Feed | Act::Serve(_)) => {
                format!("feed_{}", cycle(since * 8., 6))
            }
            Some(Act::Net) => format!("net_{}", ((since / 2.2 * 6.) as usize).min(5)),
            Some(Act::Sow(_) | Act::Pick(_) | Act::PlantTree(_) | Act::Gather(_)) => {
                format!("plant_{}", cycle(since * 6., 4))
            }
            Some(Act::Water(_) | Act::WaterTree(_)) => format!("water_{}", cycle(since * 4., 4)),
            Some(Act::ShakeTree(_)) => format!("shakeR_{}", cycle(since * 11., 4)),
            Some(Act::ShakePalm(_)) => format!("shakeL_{}", cycle(since * 11., 4)),
            Some(Act::Wave) => format!("wave_{}", cycle(since * 10., 6)),
            _ => format!("idle{side}_0"),
        })
    }

    /// Everything flat: the pond, the pier's floor, shadows and beds.
    fn ground(&mut self, pose: &Pose) {
        let game = self.game;
        const FIXED: Point = [0.; 2];
        let half = [POND.radius[0] * 1.2, POND.radius[1] * KZ * 1.2];
        self.push(
            Kind::Pond,
            Quad {
                origin: [POND.at[0] - half[0], POND.at[1] - POND.water * KY - half[1]],
                ex: [half[0] * 2., 0.],
                ey: [0., half[1] * 2.],
                uv: [0.; 4],
                color: [1.; 4],
                up: 0.,
            },
        );
        for name in [
            "pondShadow",
            "pond",
            "deck",
            "pierShadow",
            "pier",
            "houseShadow",
            "palmShadow0",
            "palmShadow1",
            "fenceShadow",
            "coopShadow",
            "duckHouseShadow",
            "plankShadow",
            "plank",
            "boardShadow_fish",
            "boardShadow_crop",
        ] {
            self.put(name, FIXED);
            if name == "pier" {
                self.spray();
            }
        }
        for part in 0..3 {
            let alpha = (game.yard.grain * 3. - part as f32).clamp(0., 1.);
            if alpha > 0. {
                let name = format!("grain{part}");
                self.put_with(&name, foot(GRAIN), Put { alpha, ..PUT });
            }
        }
        for (i, tree) in TREES.iter().enumerate() {
            let name = game.tree_picture(i).replace("tree", "treeShadow");
            self.put(&name, foot(*tree));
        }
        for (i, at) in BAMBOO.iter().enumerate() {
            self.put(&format!("bambooShadow{i}"), foot(*at));
        }
        for animal in game.yard.herd.iter().filter(|a| !a.on_porch()) {
            let alpha = animal.shows();
            let at = foot(animal.body.at);
            self.put_with(&animal.names()[1], at, Put { alpha, ..PUT });
        }
        for duck in game.yard.ducks.iter().filter(|duck| !duck.is_afloat()) {
            let alpha = duck.shows();
            let at = lift(duck.body.at);
            self.put_with("duckShadow", at, Put { alpha, ..PUT });
        }
        for crab in &game.crabs.all {
            let alpha = crab.visible();
            self.put_with("crabShadow", foot(crab.body.at), Put { alpha, ..PUT });
        }
        let beds = BEDS.map(foot);
        for at in beds {
            self.put("bedShadow", at);
        }
        for (at, bed) in beds.iter().zip(&game.progress.beds) {
            self.put("bed", *at);
            if bed.care > 0. {
                let alpha = (bed.care * 3.).min(1.);
                self.put_with("bedWet", *at, Put { alpha, ..PUT });
            }
        }
        for (at, bed) in beds.iter().zip(&game.progress.beds) {
            if bed.stage > 0 {
                self.put(&format!("cropShadow{}{}", bed.kind, bed.stage), *at);
            }
        }
        if !game.man.inside {
            let at = lift(game.man.at);
            self.put(&format!("actShadow_{}", pose.name), at);
        }
    }

    /// White water that climbs the front posts of the pier when a wave strikes.
    fn spray(&mut self) {
        let calm = self.game.reduced_motion;
        for [x, y, force, gone] in strikes(self.game).into_iter().skip(1).step_by(2) {
            let burst = smooth(0., 0.05, gone) * (1. - smooth(0.05, 0.34, gone)) * force;
            if calm || burst < 0.02 {
                continue;
            }
            let color = self.dim(0xe9fbff, burst * 0.8);
            for (dx, up, wide, tall) in [(-7., 5., 11., 13.), (-2., 2., 17., 8.), (6., 1., 11., 6.)]
            {
                let k = 0.6 + burst * 0.6;
                self.streak([x + dx, y - up * k], [0., tall * k], [wide * k, 0.], color);
            }
        }
    }

    fn things(&mut self, pose: &Pose) {
        let game = self.game;
        let house = HOUSE.at[1];
        let mut things = vec![
            (house, Thing::House),
            (FENCE_Y, Thing::Fence),
            (SHEDS[0].at[1], Thing::Shed(0)),
            (SHEDS[1].at[1], Thing::Shed(1)),
            (BUCKET[1], Thing::Bucket),
            (PIER.lantern[1], Thing::Lantern),
        ];
        things.extend(
            TREES
                .iter()
                .enumerate()
                .map(|(i, t)| (t[1], Thing::Tree(i))),
        );
        things.extend(
            PALMS
                .iter()
                .enumerate()
                .map(|(i, p)| (p.at[1], Thing::Palm(i))),
        );
        things.extend(
            BEDS.iter()
                .enumerate()
                .filter(|(i, _)| game.progress.beds[*i].stage > 0)
                .map(|(i, b)| (b[1] + 8., Thing::Crop(i))),
        );
        things.extend(Board::ALL.map(|b| (b.at()[1], Thing::Board(b))));
        let reeds = land::reeds();
        things.extend(
            reeds
                .iter()
                .enumerate()
                .map(|(i, r)| (r[1], Thing::Reed(i))),
        );
        things.extend(
            BAMBOO
                .iter()
                .enumerate()
                .map(|(i, b)| (b[1], Thing::Bamboo(i))),
        );
        let row = |bird: &Bird| bird.body.at[1];
        let yard = &game.yard;
        things.extend((yard.herd.iter().enumerate()).map(|(i, b)| {
            let y = if b.is_eating() {
                bowls()[b.kind - 2][1].max(house + 2.) + 0.5 // Its head hangs over the bowl.
            } else if b.on_porch() {
                row(b).max(house + 1.)
            } else {
                row(b)
            };
            (y, Thing::Animal(i))
        }));
        things.extend(bowls().into_iter().enumerate().map(|(i, [_, y])| {
            // On the boards of the porch, in front of the house and of who eats from it.
            (y.max(house + 2.), Thing::Bowl(i))
        }));
        things.extend(
            (game.crabs.all.iter().enumerate()).map(|(i, c)| (c.body.at[1], Thing::Crab(i))),
        );
        things.extend((yard.ducks.iter().enumerate()).map(|(i, b)| (row(b), Thing::Duck(i))));
        if !game.man.inside {
            let [x, y] = game.man.at;
            let [u, v] = land::house_local(x, y);
            let front = game.man.in_doorway() || v > HOUSE.d / 2. || u > HOUSE.w / 2.;
            let depth = if (x - HOUSE.at[0]).abs() >= 230. {
                y
            } else if front {
                y.max(house + 1.)
            } else {
                y.min(house - 1.)
            };
            things.push((depth + if game.line.on { 1. } else { 0. }, Thing::Man));
        }
        things.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, thing) in things {
            match thing {
                Thing::House => {
                    self.put("house", [0.; 2]);
                    let open = (game.man.door * 4.).round() as i32;
                    if open > 0 {
                        self.put_with(&format!("door{open}"), [0.; 2], Put { inset: 4., ..PUT });
                    }
                }
                Thing::Tree(i) => self.tree(i),
                Thing::Palm(i) => {
                    let (spot, top) = (foot(PALMS[i].at), land::crown(i));
                    let shake = (game.time * 24.).sin() * 0.02 * game.palm_shake[i];
                    let lean = self.wind(i + 4) * 1.5 + shake;
                    self.put_with(["trunk0", "trunk1"][i], spot, Put { lean, ..PUT });
                    self.put_with(
                        ["crown0", "crown1"][i],
                        Spot {
                            at: [top[0] + (spot.at[1] - top[1]) * lean, top[1]],
                            up: spot.up + PALMS[i].height,
                        },
                        Put {
                            turn: lean * 1.8,
                            ..PUT
                        },
                    );
                }
                Thing::Crop(i) => {
                    let bed = game.progress.beds[i];
                    let put = Put {
                        grow: [1., 1. + (game.hop[i] * PI).sin() * 0.12],
                        lean: self.wind(i) * 1.6,
                        ..PUT
                    };
                    let name = format!("crop{}{}", bed.kind, bed.stage);
                    self.put_with(&name, foot(BEDS[i]), put);
                }
                Thing::Fence => self.put("fence", [0.; 2]),
                Thing::Shed(i) => {
                    let [name, eggs] = [["coop", "coopEggs"], ["duckHouse", "duckHouseEggs"]][i];
                    self.put(name, [0.; 2]);
                    if game.has_eggs(i) {
                        self.put(eggs, [0.; 2]);
                    }
                }
                Thing::Board(board) => self.put(board.picture(), foot(board.at())),
                Thing::Reed(i) => {
                    let lean = self.wind(i + 9) * 2.4;
                    let name = ["reed0", "reed1", "reed2"][i];
                    self.put_with(name, pool(reeds[i]), Put { lean, ..PUT });
                }
                Thing::Bamboo(i) => {
                    let lean = self.wind(i + 14) * 1.5;
                    let put = Put { lean, ..PUT };
                    self.put_with(&format!("bamboo{i}"), foot(BAMBOO[i]), put);
                }
                Thing::Animal(i) => {
                    let animal = &yard.herd[i];
                    let ([name, shadow], at) = (animal.names(), lift(animal.body.at));
                    if animal.on_porch() {
                        self.put(&shadow, at); // The boards would hide it below.
                    }
                    let alpha = animal.shows();
                    self.put_with(&name, at, Put { alpha, ..PUT });
                }
                Thing::Bowl(i) => {
                    let at = lift(bowls()[i]);
                    self.put(&format!("bowlShadow{i}"), at);
                    self.put(&format!("bowl{i}_0"), at);
                    let alpha = (yard.food[i] * 4.).min(1.);
                    if alpha > 0. {
                        self.put_with(&format!("bowl{i}_1"), at, Put { alpha, ..PUT });
                    }
                }
                Thing::Crab(i) => {
                    let crab = &game.crabs.all[i];
                    let ([side, pose], alpha) = (crab.picture(), crab.visible());
                    let name = format!("crab{side}_{pose}");
                    self.put_with(&name, foot(crab.body.at), Put { alpha, ..PUT });
                }
                Thing::Duck(i) => {
                    let duck = &yard.ducks[i];
                    let [side, pose] = duck.picture();
                    let name = format!("duck{}{side}_{pose}", duck.kind);
                    if !duck.is_afloat() {
                        let (at, alpha) = (lift(duck.body.at), duck.shows());
                        self.put_with(&name, at, Put { alpha, ..PUT });
                        continue;
                    }
                    let Spot { at: [x, y], up } = pool(duck.body.at);
                    // It rides the pond's small waves and rocks with its strokes.
                    let clock = self.sway * 1.9 + i as f32 * 2.;
                    let bob = (clock + x * 0.05).sin() * 0.8 - duck.heave;
                    let turn = (clock * 0.8 + 1.).sin() * 0.035 + duck.turning * 0.05;
                    let mirrored = Put {
                        grow: [1., -0.55],
                        lean: (self.sway * 2.6 + i as f32).sin() * 0.10,
                        alpha: 0.20,
                        ..PUT
                    };
                    self.put_with(&name, [x, y - bob * 0.5 + 2.], mirrored);
                    let at = [x, y + bob];
                    self.put_with(&name, Spot { at, up }, Put { turn, ..PUT });
                }
                Thing::Bucket => self.bucket(),
                Thing::Lantern => {
                    self.put("lantern", above(PIER.lantern, PIER.top));
                }
                Thing::Man => self.man(pose),
            }
        }
    }
    fn tree(&mut self, i: usize) {
        let game = self.game;
        let tree = game.progress.trees[i];
        let spot = foot(TREES[i]);
        let at = spot.at;
        let lean = if tree.plot.stage > 1 {
            self.wind(i) + (game.time * 26.).sin() * 0.03 * game.tree_shake[i]
        } else {
            0.
        };
        self.put_with(&game.tree_picture(i), spot, Put { lean, ..PUT });
        if tree.plot.stage < 3 {
            return;
        }
        let fruit = format!("fruit{}", tree.plot.kind);
        for (j, [x, y]) in FRUIT_SPOTS.into_iter().enumerate() {
            let size = (tree.fruit.min(FULL_TREE) - j as f32).clamp(0., 1.);
            if size > 0.12 {
                self.put_with(
                    &fruit,
                    Spot {
                        at: [at[0] + x - y * lean, at[1] + y],
                        up: spot.up - y / KY,
                    },
                    Put {
                        grow: [size; 2],
                        turn: (self.sway * 1.6 + j as f32).sin() * 0.06,
                        ..PUT
                    },
                );
            }
        }
    }
    /// The bucket on the pier, with up to three kinds of fish looking out.
    fn bucket(&mut self) {
        let spot = above(BUCKET, PIER.top);
        let at = spot.at;
        let caught = self.game.progress.caught.iter().zip(&FISH).enumerate();
        let kinds: Vec<usize> = caught
            .filter(|(_, (catch, fish))| {
                catch.count > 0 && !matches!(fish.rarity, Rarity::Pond | Rarity::Drift)
            })
            .map(|(i, _)| i)
            .collect();
        for (i, fish) in kinds.iter().rev().take(3).enumerate() {
            self.put_with(
                &format!("fish{fish}"),
                Spot {
                    at: [at[0] - 5. + i as f32 * 5., at[1] - 20.],
                    up: PIER.top + 20. / KY,
                },
                Put {
                    grow: [0.2; 2],
                    turn: 1.45 + i as f32 * 0.18,
                    pivot: [30., 0.],
                    ..PUT
                },
            );
        }
        self.put("bucket", spot);
    }
    fn man(&mut self, pose: &Pose) {
        let game = self.game;
        let spot = lift(game.man.at);
        let at = spot.at;
        let [u, v] = land::house_local(game.man.at[0], game.man.at[1]);
        let deep = v - HOUSE.d / 2.;
        let porch = (u + 10.).abs() < 30. && deep < HOUSE.porch && deep > -40.;
        let name = format!("act_{}", pose.name);
        let alpha = if porch { smooth(-27., -8., deep) } else { 1. };
        self.put_with(&name, spot, Put { alpha, ..PUT });
        if porch {
            let cover = if deep < -16. {
                "door_front"
            } else {
                "door_eave"
            };
            self.put_with(cover, [0.; 2], Put { inset: 4., ..PUT });
        }
        let line = &game.line;
        if line.on && line.phase == Phase::Show {
            let hand = atlas::sprite(&name).map_or([0.; 2], |sprite| sprite.hand);
            let swing = (game.time * 6.).sin() * 0.1 * (1. - smooth(0.6, 2., line.since));
            self.put_with(
                &format!("fish{}", line.fish),
                Spot {
                    at: [at[0] + hand[0], at[1] + hand[1] + 3.],
                    up: spot.up - hand[1] / KY,
                },
                Put {
                    grow: [fish_length(line.size) / 130. * smooth(0., 0.25, line.since); 2],
                    turn: -PI / 2. + swing,
                    pivot: [if line.fish == SAILFISH { 84. } else { 59. }, 0.],
                    ..PUT
                },
            );
        }
    }
    /// Fruit, vegetables and fish in the air.
    fn flying(&mut self) {
        let game = self.game;
        for bit in &game.bits {
            let name = match bit.kind {
                BitKind::Fruit(kind) => format!("fruit{kind}"),
                BitKind::Coconut => "nut".into(),
                BitKind::Egg(i) => format!("good{}", EGGS[i]),
                BitKind::Crop(kind) => format!("item{kind}"),
                BitKind::Catch(fish) => format!("fish{fish}"),
                BitKind::Drop | BitKind::Pellet | BitKind::Leaf => continue,
            };
            let mut put = Put {
                alpha: (bit.life * 3.).clamp(0., 1.),
                ..PUT
            };
            if matches!(bit.kind, BitKind::Catch(_)) {
                put.grow = [0.3; 2];
                put.turn = bit.turn;
            }
            self.put_with(&name, bit.at, put);
        }
        let line = &game.line;
        let name = format!("fish{}", line.fish);
        let grow = fish_length(line.size) / 130.;
        if game.is_alone() && line.phase == Phase::Show {
            // With nobody to hold it up, it hangs over the bucket and then drops in.
            let [x, y] = over_bucket();
            let put = Put {
                grow: [grow; 2],
                turn: -PI / 2. + (game.time * 9.).sin() * 0.12,
                alpha: 1. - smooth(2.7, 3., line.since),
                pivot: [59., 0.],
                ..PUT
            };
            return self.put_with(&name, [x, y + smooth(2.3, 3., line.since) * 40.], put);
        }
        if !line.on || line.phase != Phase::Reel {
            return;
        }
        let put = if line.since > FIGHT {
            Put {
                grow: [grow; 2],
                turn: -1.2 + (game.time * 20.).sin() * 0.25,
                pivot: [59., 0.],
                ..PUT
            }
        } else if line.leap < LEAP {
            // Out of the water head first, back in the same way.
            let q = line.leap / LEAP;
            let steep = 0.9 * (q * PI).cos() + (game.time * 34.).sin() * 0.16;
            let left = line.side < 0.;
            Put {
                grow: [if left { -grow } else { grow }, grow],
                turn: if left { steep } else { -steep },
                alpha: smooth(0., 0.12, q) * (1. - smooth(0.86, 1., q)),
                pivot: [59., 0.],
                ..PUT
            }
        } else {
            return;
        };
        self.put_with(&name, self.line_end([0.; 2]), put);
    }

    // ---------- Light and smoke ----------

    fn lights(&mut self) {
        let n = self.night;
        if n < 0.03 {
            return;
        }
        let flame = hex(0xffe296);
        let warm = hex(0xffaa46);
        let f = 1. + (self.sway * 7.).sin() * 0.03 + (self.sway * 13.7).sin() * 0.03;
        let lamp = [
            PIER.lantern[0] + LAMP_OUT,
            PIER.lantern[1] - (PIER.top + LAMP_UP) * KY,
        ];
        self.glow(lamp, 26., flame, n * f * 0.85);
        self.glow(lamp, 120., warm, n * f * 0.38);
        if !self.game.is_asleep() {
            let porch = porch_lamp();
            self.glow(porch, 24., flame, n * 0.8);
            self.glow(porch, 110., warm, n * 0.3);
            for u in [-88., 74.] {
                let window = land::house_top(u, HOUSE.d / 2., 70.);
                self.glow(window, 90., warm, n * 0.2);
            }
        }
    }
    fn smoke(&mut self) {
        let chimney = land::house_top(78., -34., HOUSE.wall + 106.);
        for puff in &self.game.smoke {
            let q = puff.age / PUFF_LIFE;
            let (spread, drift, rise, light, thick) = if puff.supper {
                (30., -q.powf(1.4) * 170., 74., 0.3, 0.75)
            } else {
                (20., q * 34., 88. * puff.size, 0.2, 0.6)
            };
            let at = [
                chimney[0] + (puff.age * 1.1 + puff.sway).sin() * 6. + drift,
                chimney[1] - q * rise,
            ];
            let color = [0, 1, 2].map(|i| hex(0xf0eeea)[i] * (self.shine[i] + light).min(1.));
            let alpha = (PI * (q * 1.4 + 0.05).min(1.)).sin() * thick * (1. - q);
            self.glow(at, (6. + q * spread) * puff.size * 1.5, color, alpha);
        }
    }

    // ---------- Rain ----------

    /// A soft stroke around the point: `along` and `across` reach from its middle to its edges.
    fn streak(&mut self, at: Point, along: Point, across: Point, color: Color) {
        self.push(
            Kind::Glow,
            Quad {
                origin: [0, 1].map(|i| at[i] - along[i] - across[i]),
                ex: across.map(|v| v * 2.),
                ey: along.map(|v| v * 2.),
                uv: [-1., -1., 1., 1.],
                color,
                up: 0.,
            },
        );
    }
    /// Every drop falls onto a point of its own and splashes there; on the sea the shader draws
    /// rings instead. Which point it is follows from the drop's number and the time alone.
    fn rain(&mut self) {
        let [wind, rain, storm, _] = self.air;
        if rain < 0.01 || self.game.reduced_motion {
            return;
        }
        const FALL: f32 = 560.;
        /// The part of its time a drop spends falling.
        const AIR: f32 = 0.78;
        let [left, top, width, height] = self.view;
        let slant = 0.1 + wind * 0.3;
        let share = width * height / (W * H);
        let count = ((rain * 420. + storm * 220.) * share).min(MAX_DROPS);
        let light = [0.86, 0.91, 1.];
        let color = |shine: Rgb, alpha: f32| {
            let [r, g, b] = [0, 1, 2].map(|i| light[i] * (shine[i] + 0.2).min(1.));
            [r, g, b, alpha]
        };
        for i in 1..=count as u32 {
            let mut seed = i.wrapping_mul(0x9e37_79b1);
            let mut unit = || random_unit(&mut seed);
            unit();
            let (period, phase, far) = (0.62 + unit() * 0.22, unit(), unit());
            let turn = self.game.time / period + phase;
            let mut seed = (i ^ (turn as u32).wrapping_mul(0x85eb_ca6b)).max(1);
            let mut unit = || random_unit(&mut seed);
            unit();
            let end = [
                left + unit() * (width + slant * FALL),
                top + unit() * (height + FALL),
            ];
            let q = turn.fract() / AIR;
            if q < 1. {
                let up = (1. - q) * FALL + 32.;
                let at = [end[0] - slant * up, end[1] - up];
                let half = 30. + far * 18.;
                self.streak(
                    at,
                    [slant * half, half],
                    [2. + far * 0.9, 0.],
                    color(self.shine, 0.5 + far * 0.4),
                );
            } else if end[1] < top + height && land::shore_distance(end[0], end[1] / KZ) > 0. {
                let k = (turn.fract() - AIR) / (1. - AIR);
                let r = 3. + k * 8.;
                self.streak(
                    end,
                    [0., r * KZ],
                    [r, 0.],
                    color(self.shine, (1. - k) * 0.55),
                );
            }
        }
    }
    /// A bolt that strikes the open sea.
    fn lightning(&mut self) {
        let game = self.game;
        let [x, shape, age, _] = game.weather.bolt(game.time, game.reduced_motion);
        if age < 0. {
            return;
        }
        let alpha = 1. - smooth(0.4, 1., age);
        let [left, top, ..] = self.view;
        let hit = [lerp(left + 90., 880., x), lerp(170., 330., shape.fract())];
        self.glow(hit, 90., [0.8, 0.88, 1.], alpha * 0.7);
        let mut seed = 1 + (shape * 1000.) as u32;
        let mut unit = || random_unit(&mut seed);
        const BENDS: usize = 10;
        let start = [hit[0] + 70. - unit() * 140., top - 12.];
        let points: Vec<Point> = (0..=BENDS)
            .map(|i| {
                let q = i as f32 / BENDS as f32;
                let stray = if i == BENDS { 0. } else { 44. * (unit() - 0.5) };
                [lerp(start[0], hit[0], q) + stray, lerp(start[1], hit[1], q)]
            })
            .collect();
        for (width, strength) in [(9., 0.16), (4.5, 0.3), (1.8, 1.)] {
            for pair in points.windows(2) {
                let color = paint(0xeaf1ff, alpha * strength);
                self.straight(pair[0], pair[1], width, color);
            }
        }
    }

    // ---------- Strokes ----------

    fn straight(&mut self, from: Point, to: Point, width: f32, color: Color) {
        let middle = [0, 1].map(|i| (from[i] + to[i]) / 2.);
        self.ink.push(Ink::Curve {
            points: [from, middle, to],
            width,
            color,
        });
    }
    /// The rod held at a point and reaching to the left; returns its tip.
    fn rod(&mut self, [x, y]: Point, [angle, bend]: [f32; 2], length: f32) -> Point {
        let (s, c) = angle.sin_cos();
        let tip = [x - c * length, y - s * length + bend];
        let pull = [x - c * length * 0.6, y - s * length * 0.6 - bend * 0.12];
        for (width, color, up) in [
            (4.4, 0x4a2f1d, 0.),
            (2.6, 0xb98544, 0.),
            (0.9, 0xf0cf8c, 0.8),
        ] {
            let color = self.dim(color, 1.);
            self.straight(
                [x + c * 19., y + s * 19. - up],
                [x - c * 15., y - s * 15. - up],
                width,
                color,
            );
        }
        for (width, color, up) in [
            (2.9, 0x4a2f1d, 0.),
            (1.7, 0xc89a52, 0.),
            (0.6, 0xf6e0a8, 0.5),
        ] {
            let color = self.dim(color, 1.);
            self.ink.push(Ink::Curve {
                points: [[x, y - up], [pull[0], pull[1] - up], [tip[0], tip[1] - up]],
                width,
                color,
            });
        }
        for (radius, color) in [(4.15, 0x3b4047), (3.05, 0x8d949c)] {
            let color = self.dim(color, 1.);
            self.ink.push(Ink::Oval {
                at: [x + c * 5., y + s * 5. + 4.],
                radius: [radius; 2],
                turn: 0.,
                color,
            });
        }
        tip
    }
    /// Where the float, or the fish that took it, is right now; `tip` is that of the rod.
    fn line_end(&self, tip: Point) -> Point {
        let game = self.game;
        let line = &game.line;
        let [x, y] = game.hook_at();
        match line.phase {
            Phase::Cast if line.since < 0.72 => [tip[0], tip[1] + 16.],
            Phase::Cast => {
                let q = ((line.since - 0.72) / 0.53).min(1.);
                [
                    lerp(tip[0], x, q),
                    lerp(tip[1], y, q) - (q * PI).sin() * 70.,
                ]
            }
            Phase::Bite => [x, y + 5. + (game.time * 20.).sin() * 4.],
            Phase::Reel => {
                let q = smooth(FIGHT, LANDED, line.since);
                let man = land::lift(game.man.at, 0.);
                let to = if game.is_alone() {
                    over_bucket()
                } else {
                    [man[0] - 34., man[1] - 62.]
                };
                let jump = (line.leap / LEAP).min(1.);
                [
                    lerp(x, to[0], q),
                    lerp(y, to[1], q) - (q * PI).sin() * 96. - (jump * PI).sin() * 34.,
                ]
            }
            Phase::Wait | Phase::Show => [x, y + (game.time * 1.8).sin() * 1.6],
        }
    }
    fn line(&mut self, pose: &Pose, hand: Point) {
        let line = &self.game.line;
        let [x, y] = PIER.end;
        let floor = y - PIER.top * KY;
        let Some(rod) = pose.rod else {
            if line.on && line.phase == Phase::Show && !self.game.is_alone() {
                // Laid on the pier while he holds up the fish.
                self.rod([x + 192., floor - 8.], [-0.14, 0.], 112.);
            } else {
                // Leaning on the corner post.
                self.rod([x - 7., floor + 3.], [0.62, 6.], 108.);
            }
            return;
        };
        let tip = if self.game.is_alone() {
            // Leaning there it still nods with every pull.
            let [angle, bend] = rod;
            self.rod(
                [x - 7., floor + 3.],
                [0.62 + (angle - 0.5) * 0.4, bend],
                108.,
            )
        } else {
            self.rod(hand, rod, 118.)
        };
        let [bx, by] = self.line_end(tip);
        let sag = match line.phase {
            Phase::Wait => 34.,
            Phase::Bite => 6.,
            Phase::Reel => 2.,
            _ => 14.,
        };
        let color = self.dim(0xfbfbf4, 0.85);
        self.ink.push(Ink::Curve {
            points: [
                tip,
                [(tip[0] + bx) / 2., (tip[1] + by) / 2. + sag],
                [bx, by - 6.],
            ],
            width: 1.1,
            color,
        });
        if line.phase == Phase::Reel {
            return;
        }
        // The float; the water hides its lower part.
        let water = if line.phase == Phase::Cast {
            by + 9.
        } else {
            self.game.hook_at()[1] + 3.
        };
        let white = [self.dim(0xffffff, 1.), self.dim(0xb9c3cc, 1.)];
        let red = [self.dim(0xff8f77, 1.), self.dim(0xb32a20, 1.)];
        for (colors, below) in [(white, water), (red, water.min(by))] {
            self.ink.push(Ink::Ball {
                at: [bx, by],
                radius: [5.2, 6.],
                colors,
                clip: [bx - 20., by - 40., bx + 20., below],
            });
        }
        let color = self.dim(0xf4efe0, 1.);
        self.straight([bx, by - 6.], [bx, by - 11.], 1.4, color);
    }
    /// Water drops, fish food and leaves.
    fn drops(&mut self) {
        for bit in &self.game.bits {
            let alpha = (bit.life * 3.).clamp(0., 1.);
            let (radius, color) = match bit.kind {
                // The turn of a drop, which is round, is its size instead.
                BitKind::Drop => (
                    [1.7, 2.5].map(|v| v * bit.turn),
                    self.dim(0xe9fbff, alpha * 0.9),
                ),
                BitKind::Pellet => ([1.7, 2.5], self.dim(0x7a4a26, alpha)),
                BitKind::Leaf => ([6., 2.2], self.dim(0x86a850, alpha)),
                _ => continue,
            };
            let turn = if bit.kind == BitKind::Leaf {
                bit.turn
            } else {
                0.
            };
            self.ink.push(Ink::Oval {
                at: bit.at,
                radius,
                turn,
                color,
            });
            if bit.kind == BitKind::Leaf {
                let vein = self.dim(0xc3d387, alpha);
                let (s, c) = (turn.sin() * 6., turn.cos() * 6.);
                let [x, y] = bit.at;
                self.straight([x - c, y - s], [x + c, y + s], 0.7, vein);
            }
        }
    }

    /// Where the user clicked, and where the old man is going because of it.
    fn marks(&mut self) {
        let game = self.game;
        let (gold, dark) = (0xffd84f, 0x3a2716);
        let (at, age) = game.click;
        if age < CLICK {
            let q = age / CLICK;
            for (width, color) in [(4.2, dark), (2.2, gold)] {
                let strength = if color == dark { 0.35 } else { 1. };
                self.ink.push(Ink::Ring {
                    at,
                    radius: [4. + q * 15.; 2],
                    width,
                    color: paint(color, (1. - q) * strength),
                });
            }
        }
        let Some(goal) = &game.goal else { return };
        let [x, y] = land::lift(goal.at, 0.);
        let glow = goal.glow.clamp(0., 1.) * smooth(0., 0.15, goal.age);
        let beat = if game.reduced_motion {
            0.5
        } else {
            (goal.age * 0.9).fract()
        };
        for (r, alpha) in [(13., 1.), (13. + beat * 17., 1. - beat)] {
            for (width, color, strength) in [(5., dark, 0.35), (2.6, gold, 1.)] {
                self.ink.push(Ink::Ring {
                    at: [x, y],
                    radius: [r, r * KZ],
                    width,
                    color: paint(color, glow * alpha * strength),
                });
            }
        }
        // An arrow that hops above the spot.
        let tip = y - 16. - (beat * PI).sin() * 9.;
        for (width, color, strength) in [(9., dark, 0.45), (5., gold, 1.)] {
            let color = paint(color, glow * strength);
            self.straight([x, tip - 26.], [x, tip], width, color);
            self.straight([x - 10., tip - 11.], [x, tip], width, color);
            self.straight([x + 10., tip - 11.], [x, tip], width, color);
        }
    }

    // ---------- Words ----------

    fn text(&mut self, text: impl Into<String>, at: Point, size: f32, weight: i32, color: Color) {
        self.text_to(text, at, Font { size, weight }, Align::Center, color);
    }
    fn text_to(
        &mut self,
        text: impl Into<String>,
        at: Point,
        font: Font,
        align: Align,
        color: Color,
    ) {
        self.ink.push(Ink::Text {
            text: text.into(),
            at,
            font,
            align,
            color,
        });
    }
    fn words(&mut self, measure: &mut dyn FnMut(&str, Font) -> f32) {
        let game = self.game;
        if game.is_asleep() {
            let [x, y] = land::house_top(0., 0., HOUSE.wall + 128.);
            for i in 0..3 {
                let q = (game.time * 0.22 + i as f32 / 3.).fract();
                let at = [x - 20. + q * 46. + (q * 7.).sin() * 7., y + 34. - q * 96.];
                let color = paint(0xdfe8ff, (q * PI).sin() * 0.9);
                // Steps of a pixel, so that only a few sizes of the letter are ever prepared.
                self.text("z", at, (17. + q * 17.).round(), 700, color);
            }
        }
        if game.line.on && game.line.phase == Phase::Bite {
            let [x, y] = if game.is_alone() {
                let [x, y] = game.hook_at();
                [x, y - 62.]
            } else {
                land::lift(game.man.at, 104.)
            };
            let y = y + 24. + (game.time * 12.).sin() * 3.;
            self.ink.push(Ink::Paper {
                rect: [x - 14., y - 19., x + 14., y + 17.],
                radius: 14.,
                opacity: 1.,
            });
            self.text("!", [x, y], 26., 800, paint(0xd5402f, 1.));
        }
        for tag in &game.tags {
            let q = tag.age / TAG_LIFE;
            let [x, y] = [tag.at[0], tag.at[1] - smooth(0., 0.3, q) * 20.];
            let font = Font {
                size: 17.,
                weight: 600,
            };
            let half = measure(&tag.text, font) / 2. + 13.;
            // Kept on the screen even when what it speaks of stands at the edge.
            let x = x.min(W - half - 6.);
            let opacity = ((1. - q) * 4.).min(q * 12.).clamp(0., 1.);
            self.ink.push(Ink::Paper {
                rect: [x - half, y - 15., x + half, y + 15.],
                radius: 15.,
                opacity,
            });
            self.text(
                tag.text.as_str(),
                [x, y],
                17.,
                600,
                paint(0x4a3322, opacity),
            );
        }
        if game.line.on && game.line.phase == Phase::Show {
            self.catch(measure);
        }
    }
    /// The card above him that names the fish he holds up.
    fn catch(&mut self, measure: &mut dyn FnMut(&str, Font) -> f32) {
        let game = self.game;
        let line = &game.line;
        let fish = &FISH[line.fish];
        let name = game.language.pick(fish.name);
        let new = game.language.pick([
            "Mới",
            "New",
            "新",
            "신규",
            "新",
            "ใหม่",
            "Nuevo",
            "Novo",
            "Neu",
            "Новая",
            "Nouveau",
        ]);
        let [x, y] = if game.is_alone() {
            let [x, y] = over_bucket();
            [x, y - 48.]
        } else {
            land::lift(game.man.at, 162.)
        };
        let opacity = smooth(0.1, 0.4, line.since);
        let font = Font {
            size: 21.,
            weight: 700,
        };
        let extra = if line.fresh { 74. } else { 40. };
        let half = (measure(name, font) + extra).max(158.) / 2.;
        self.ink.push(Ink::Paper {
            rect: [x - half, y - 30., x + half, y + 30.],
            radius: 9.,
            opacity,
        });
        let left = if line.fresh { 20. } else { 0. };
        self.text(
            name,
            [x - left, y - 11.],
            21.,
            700,
            paint(0x4a3322, opacity),
        );
        if line.fresh {
            self.ink.push(Ink::Box {
                rect: [x + half - 47., y - 22., x + half - 9., y],
                radius: 11.,
                color: paint(0xd5402f, opacity),
            });
            let at = [x + half - 28., y - 11.];
            self.text(new, at, 13., 700, paint(0xffffff, opacity));
        }
        let rarity = game.language.pick(fish.rarity.name());
        self.text(
            format!("{} cm · {rarity}", line.size),
            [x, y + 14.],
            14.5,
            600,
            paint(fish.rarity.color(), opacity),
        );
    }
    /// Both boards open as the same kind of page.
    fn board(&mut self, board: Board) -> Run {
        let game = self.game;
        let tell = |words: Words| game.language.pick(words);
        struct Item {
            picture: String,
            met: bool,
            name: String,
            note: String,
            color: u32,
        }
        let fish = board == Board::Fish;
        let items: Vec<Item> = if fish {
            FISH.iter()
                .zip(&game.progress.caught)
                .enumerate()
                .map(|(i, (fish, caught))| Item {
                    picture: format!("fish{i}"),
                    met: caught.count > 0,
                    name: if caught.count > 0 {
                        tell(fish.name).into()
                    } else {
                        "???".into()
                    },
                    note: if caught.count > 0 {
                        format!("{} cm · ×{}", caught.best, caught.count)
                    } else {
                        tell(fish.rarity.name()).into()
                    },
                    color: fish.rarity.color(),
                })
                .collect()
        } else {
            GOODS
                .iter()
                .zip(&game.progress.goods)
                .enumerate()
                .map(|(i, (name, count))| Item {
                    picture: format!("good{i}"),
                    met: *count > 0,
                    name: capital(tell(*name)),
                    note: if *count > 0 {
                        format!(
                            "{} ×{count}",
                            tell([
                                "Đã thu",
                                "Gathered",
                                "已收",
                                "수확",
                                "収穫",
                                "เก็บแล้ว",
                                "Recogido",
                                "Colhido",
                                "Gesammelt",
                                "Собрано",
                                "Récolté",
                            ])
                        )
                    } else {
                        tell([
                            "Chưa có",
                            "None yet",
                            "还没有",
                            "아직 없음",
                            "まだなし",
                            "ยังไม่มี",
                            "Aún nada",
                            "Ainda nada",
                            "Noch nichts",
                            "Пока нет",
                            "Pas encore",
                        ])
                        .into()
                    },
                    color: if *count > 0 { 0x4f8a3c } else { 0x8a7a66 },
                })
                .collect()
        };
        let columns = if fish { 6 } else { 5 };
        let (cell, row) = (112., 132.);
        let width = columns as f32 * cell + 28.;
        let height = 68. + row * items.len().div_ceil(columns) as f32;
        let (x, y) = (1890. - width, (520. - height / 2.).min(H - height - 20.));
        self.ink.push(Ink::Paper {
            rect: [x, y, x + width, y + height],
            radius: 14.,
            opacity: 1.,
        });
        let (title, total) = if fish {
            let (met, all) = game.met();
            let total = tell([
                "Đã gặp {met}/{all} loài",
                "{met} of {all} kinds met",
                "已遇到 {met}/{all} 种",
                "{all}종 중 {met}종 발견",
                "{all}種中{met}種を発見",
                "พบแล้ว {met}/{all} ชนิด",
                "{met} de {all} especies",
                "{met} de {all} espécies",
                "{met} von {all} Arten",
                "Найдено {met} из {all}",
                "{met} sur {all} espèces",
            ])
            .replace("{met}", &met.to_string())
            .replace("{all}", &all.to_string());
            (
                tell([
                    "Bảng cá",
                    "Fish board",
                    "鱼类图鉴",
                    "물고기 도감",
                    "魚の図鑑",
                    "กระดานปลา",
                    "Tablero de peces",
                    "Quadro de peixes",
                    "Fischübersicht",
                    "Доска рыбы",
                    "Tableau des poissons",
                ]),
                total,
            )
        } else {
            let sum: u32 = game.progress.goods.iter().sum();
            (
                tell([
                    "Bảng rau củ quả",
                    "Harvest board",
                    "收成一览",
                    "수확 기록",
                    "収穫の記録",
                    "กระดานผลผลิต",
                    "Tablero de cosecha",
                    "Quadro da colheita",
                    "Ernteübersicht",
                    "Доска урожая",
                    "Tableau des récoltes",
                ]),
                format!(
                    "{} {sum}",
                    tell([
                        "Tổng",
                        "Total",
                        "总计",
                        "합계",
                        "合計",
                        "รวม",
                        "Total",
                        "Total",
                        "Gesamt",
                        "Всего",
                        "Total",
                    ])
                ),
            )
        };
        let head = |size, weight| Font { size, weight };
        self.text_to(
            title,
            [x + 24., y + 33.],
            head(25., 700),
            Align::Left,
            paint(0x4a3322, 1.),
        );
        self.text_to(
            total,
            [x + width - 24., y + 34.],
            head(16., 600),
            Align::Right,
            paint(0x6f553c, 1.),
        );
        let first = self.quads.len() as u32;
        let runs = self.runs.len();
        for (i, item) in items.into_iter().enumerate() {
            let at = [
                x + 14. + cell * (i % columns) as f32 + cell / 2.,
                y + 104. + row * (i / columns) as f32,
            ];
            self.ink.push(Ink::Box {
                rect: [at[0] - 51., at[1] - 44., at[0] + 51., at[1] + 78.],
                radius: 9.,
                color: paint(0xbe9660, 0.16),
            });
            if let Some(sprite) = atlas::sprite(&item.picture) {
                let size = sprite.size.map(|v| v / sprite.detail);
                let most: f32 = if fish { 0.66 } else { 5.94 };
                let grow = most.min(62. / size[1]).min(92. / size[0]);
                let pivot = [0, 1].map(|k| sprite.at[k] + size[k] / 2.);
                let put = Put {
                    grow: [grow; 2],
                    pivot,
                    ..PUT
                };
                self.put_with(&item.picture, [at[0], at[1] - 4.], put);
                if !item.met
                    && let Some(quad) = self.quads.last_mut()
                {
                    quad.color = [0., 0., 0., 0.2];
                }
            }
            let color = if item.met { 0x4a3322 } else { 0x7d6750 };
            self.text(item.name, [at[0], at[1] + 43.], 14.5, 700, paint(color, 1.));
            self.text(
                item.note,
                [at[0], at[1] + 62.],
                12.5,
                600,
                paint(item.color, 1.),
            );
        }
        // These quads belong to the board, not to the scene below it.
        if self.runs.len() > runs {
            self.runs.truncate(runs);
        } else if let Some(run) = self.runs.last_mut() {
            run.count = first - run.first;
        }
        Run {
            kind: Kind::Sprite,
            first,
            count: self.quads.len() as u32 - first,
        }
    }
}

/// How long a fish of so many centimetres is drawn.
fn fish_length(size: u32) -> f32 {
    (40. + size as f32 * 0.42).clamp(44., 128.)
}
fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or(String::new(), |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

const _: () = assert!(size_of::<Uniform>().is_multiple_of(16) && size_of::<Quad>() == 60);

#[cfg(test)]
mod tests {
    use super::super::{
        data::{CROPS, POND_KINDS, TREE_KINDS},
        game::Now,
        save::Progress,
    };
    use super::*;

    /// A name with a typo would silently leave a hole in the scene.
    #[test]
    fn every_picture_the_scene_names_is_in_the_atlas() {
        let mut names: Vec<String> =
            "pondShadow pond deck pierShadow pier houseShadow fenceShadow \
            boardShadow_fish boardShadow_crop bedShadow bed bedWet house fence bucket lantern nut \
            door_front door_eave crabShadow nap_0"
                .split_whitespace()
                .map(|n| if n == "nap_0" { "act_nap_0" } else { n }.into())
                .collect();
        let mut add = |stem: &str, count: usize| {
            names.extend((0..count).map(|i| format!("{stem}{i}")));
        };
        add("fish", FISH.len());
        add("good", GOODS.len());
        add("item", CROPS);
        add("fruit", TREE_KINDS);
        add("reed", 3);
        add("swim", 2 + POND_KINDS);
        add("palmShadow", 2);
        add("bamboo", BAMBOO.len());
        add("bambooShadow", BAMBOO.len());
        add("henShadow", 2);
        for side in 0..8 {
            add(&format!("crab{side}_"), 3);
            for pet in ["dog", "cat"] {
                add(&format!("{pet}{side}_"), 7);
            }
            for kind in 0..2 {
                add(&format!("hen{kind}{side}_"), 4);
                add(&format!("duck{kind}{side}_"), 5);
            }
        }
        for (stem, count) in [
            ("sit", 4),
            ("bite", 2),
            ("cast", 9),
            ("reel", 4),
            ("show", 1),
            ("feed", 6),
            ("net", 6),
            ("plant", 4),
            ("water", 4),
            ("shakeR", 4),
            ("shakeL", 4),
            ("wave", 6),
        ] {
            add(&format!("act_{stem}_"), count);
            add(&format!("actShadow_{stem}_"), count);
        }
        for side in 0..8 {
            add(&format!("act_walk{side}_"), 8);
            add(&format!("act_idle{side}_"), 1);
        }
        for (side, pose) in (0..8).flat_map(|side| [0, 5, 6].map(|pose| (side, pose))) {
            names.extend(["dog", "cat"].map(|pet| format!("{pet}Shadow{side}_{pose}")));
        }
        for kind in 0..CROPS {
            for stage in 1..=3 {
                names.push(format!("crop{kind}{stage}"));
                names.push(format!("cropShadow{kind}{stage}"));
            }
        }
        names.extend(["tree00".into(), "treeShadow00".into()]);
        for kind in 0..TREE_KINDS {
            for stage in 1..=3 {
                names.push(format!("tree{kind}{stage}"));
                names.push(format!("treeShadow{kind}{stage}"));
            }
        }
        names.extend((1..=4).map(|i| format!("door{i}")));
        for name in ["coop", "duckHouse"] {
            names.extend(["", "Shadow", "Eggs"].map(|part| format!("{name}{part}")));
        }
        names.extend(["plank", "plankShadow", "duckShadow"].map(String::from));
        let missing: Vec<_> = names
            .iter()
            .filter(|n| atlas::sprite(n).is_none())
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn the_sun_crosses_the_sky_and_the_shadow_map_holds_the_island() {
        for (hour, side) in [(6.5, 1.), (17.5, -1.), (20.5, 1.), (3.5, -1.)] {
            let [x, up, front] = toward_sun(hour);
            assert!(x * side > 0.3 && up > 0.3 && front > 0., "{hour}");
        }
        assert!(toward_sun(12.)[1] > toward_sun(8.)[1]);
        for hour in [DAWN, DUSK] {
            let [_, sun, low] = sunlight(hour);
            assert_eq!([sun, low], [[0.; 3]; 2], "{hour}");
        }
        for hour in 0..24 {
            let map = shade_map(toward_sun(hour as f32));
            for [x, y] in [[1300., 0.], [1920., 0.], [700., 1080.], [1920., 1080.]] {
                let p = [x, 60., (y + 60. * KY) / KZ, 1.];
                for row in map {
                    let v: f32 = (0..4).map(|i| row[i] * p[i]).sum();
                    assert!((0. ..=1.).contains(&v), "{hour} {x} {y}: {v}");
                }
            }
        }
    }

    #[test]
    fn a_frame_keeps_the_board_pictures_apart_and_fits_the_buffer() {
        let now = Now {
            unix: 0.,
            hour: 10.,
        };
        let mut game = Game::new(Progress::default(), now, 3);
        let plain = draw(&game, [1920, 1080], &mut |_, _| 50.);
        assert!(plain.pictures.is_none());
        let covered: u32 = plain.runs.iter().map(|r| r.count).sum();
        assert_eq!(covered as usize, plain.quads.len());
        game.board = Some(Board::Fish);
        let open = draw(&game, [3440, 1440], &mut |_, _| 50.);
        assert_eq!(open.pictures.unwrap().count as usize, FISH.len());
        let below: u32 = open.runs.iter().map(|r| r.count).sum();
        assert_eq!(below, open.pictures.unwrap().first);
        assert_eq!(open.sea[1], SEA_ROWS);
    }
}
