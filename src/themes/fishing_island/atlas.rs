//! Where each baked picture lies in the pack's atlases. `pack-theme` writes both files beside this
//! one whenever the art changes.

use super::terrain::Point;
use std::{collections::HashMap, sync::LazyLock};

const TABLE: &str = include_str!("sprites.txt");
/// One bit per 4 x 4 pixels of every picture in `SOLID`, one after the other.
const MASKS: &[u8] = include_bytes!("hit-masks.bin");
pub const MASK_STEP: usize = 4;
/// The pictures that can be clicked on their painted parts.
pub const SOLID: [&str; 26] = [
    "board_fish",
    "board_crop",
    "crown0",
    "crown1",
    "trunk0",
    "trunk1",
    "tree00",
    "tree01",
    "tree02",
    "tree03",
    "tree11",
    "tree12",
    "tree13",
    "tree21",
    "tree22",
    "tree23",
    "tree31",
    "tree32",
    "tree33",
    "tree41",
    "tree42",
    "tree43",
    "house",
    "deck",
    "coop",
    "duckHouse",
];

#[derive(Clone, Copy, Debug)]
pub struct Sprite {
    /// Left top corner relative to the anchor, in scene pixels.
    pub at: Point,
    /// Size in atlas pixels.
    pub size: Point,
    /// Atlas pixels per scene pixel.
    pub detail: f32,
    /// Left top corner in the atlas, in pixels.
    pub atlas: Point,
    /// Where the man's right hand is, for his frames.
    pub hand: Point,
}
struct Table {
    /// Sizes of the colour and of the shadow atlas.
    sizes: [Point; 2],
    sprites: HashMap<&'static str, Sprite>,
    masks: HashMap<&'static str, usize>,
}
static ATLAS: LazyLock<Table> = LazyLock::new(|| {
    let mut lines = TABLE.lines();
    let numbers = |line: &str| -> Vec<f32> {
        line.split(' ')
            .map(|n| n.parse().expect("sprites.txt holds numbers"))
            .collect()
    };
    let sizes = numbers(
        lines
            .next()
            .expect("sprites.txt starts with the atlas sizes"),
    );
    let sprites: HashMap<_, _> = lines
        .map(|line| {
            let (name, rest) = line.split_once(' ').expect("a name, then numbers");
            let n = numbers(rest);
            let sprite = Sprite {
                at: [n[0], n[1]],
                size: [n[2], n[3]],
                detail: n[4],
                atlas: [n[5], n[6]],
                hand: [n[7], n[8]],
            };
            (name, sprite)
        })
        .collect();
    let mut start = 0;
    let masks = SOLID
        .iter()
        .map(|name| {
            let [columns, rows] = mask_size(sprites[name].size);
            let from = start;
            start += columns * rows;
            (*name, from)
        })
        .collect();
    Table {
        sizes: [[sizes[0], sizes[1]], [sizes[2], sizes[3]]],
        sprites,
        masks,
    }
});

pub fn mask_size(size: Point) -> [usize; 2] {
    size.map(|v| (v as usize).div_ceil(MASK_STEP))
}
pub fn sprite(name: &str) -> Option<&'static Sprite> {
    ATLAS.sprites.get(name)
}
/// Size in pixels of the colour atlas, or of the shadow atlas.
pub fn size(shadows: bool) -> Point {
    ATLAS.sizes[usize::from(shadows)]
}
/// Whether the screen point `p` is on a painted part of the picture anchored at `at`.
pub fn covers(name: &str, at: Point, p: Point) -> bool {
    let (Some(sprite), Some(start)) = (sprite(name), ATLAS.masks.get(name)) else {
        return false;
    };
    let local = [0, 1].map(|i| (p[i] - at[i] - sprite.at[i]) * sprite.detail);
    if !(0..2).all(|i| (0. ..sprite.size[i]).contains(&local[i])) {
        return false;
    }
    let [columns, _] = mask_size(sprite.size);
    let [x, y] = local.map(|v| v as usize / MASK_STEP);
    let bit = start + y * columns + x;
    MASKS[bit / 8] & (1 << (bit % 8)) != 0
}
