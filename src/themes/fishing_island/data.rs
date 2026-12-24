//! What can be caught and grown. Saved progress refers to fish and goods by their place in these
//! lists, so new entries go at the end.

use crate::i18n::Language;

pub type Name = (&'static str, &'static str);
pub fn say(name: Name, language: Language) -> &'static str {
    match language {
        Language::Vi => name.0,
        Language::En => name.1,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rarity {
    Common,
    Fair,
    Rare,
    VeryRare,
    Drift,
    /// Raised in the pond, never on the hook.
    Pond,
}
impl Rarity {
    pub fn name(self) -> Name {
        match self {
            Self::Common => ("Thường", "Common"),
            Self::Fair => ("Khá", "Uncommon"),
            Self::Rare => ("Hiếm", "Rare"),
            Self::VeryRare => ("Cực hiếm", "Very rare"),
            Self::Drift => ("Trôi dạt", "Drifted in"),
            Self::Pond => ("Cá ao", "Pond fish"),
        }
    }
    pub fn color(self) -> u32 {
        match self {
            Self::Common => 0x6d8f5a,
            Self::Fair => 0x3e8fb3,
            Self::Rare => 0xa565c4,
            Self::VeryRare => 0xe0922b,
            Self::Drift => 0x8a7a66,
            Self::Pond => 0x4b8d72,
        }
    }
    /// Chance of one kind of this rarity to bite, before the hour is taken into account.
    pub fn weight(self) -> f32 {
        match self {
            Self::Common => 100. / 5.,
            Self::Fair => 46. / 4.,
            Self::Rare => 17. / 4.,
            Self::VeryRare => 5. / 2.,
            Self::Drift => 14. / 2.,
            Self::Pond => 0.,
        }
    }
}

pub struct Fish {
    pub name: Name,
    pub rarity: Rarity,
    /// Smallest and largest size in centimetres.
    pub size: [f32; 2],
    /// The hours it prefers; it is rare outside them.
    pub hours: Option<[f32; 2]>,
}
const fn fish(name: Name, rarity: Rarity, size: [f32; 2]) -> Fish {
    Fish {
        name,
        rarity,
        size,
        hours: None,
    }
}
const fn timed(name: Name, rarity: Rarity, size: [f32; 2], hours: [f32; 2]) -> Fish {
    Fish {
        name,
        rarity,
        size,
        hours: Some(hours),
    }
}
use Rarity::*;
pub const FISH: [Fish; 20] = [
    fish(("Cá nục", "Scad"), Common, [18., 35.]),
    fish(("Cá trích", "Herring"), Common, [12., 25.]),
    fish(("Cá đối", "Mullet"), Common, [20., 45.]),
    fish(("Cá bống biển", "Goby"), Common, [8., 20.]),
    fish(("Cá chim", "Pomfret"), Common, [18., 40.]),
    fish(("Cá hồng", "Red snapper"), Fair, [30., 80.]),
    fish(("Cá mú", "Grouper"), Fair, [35., 95.]),
    fish(("Cá thu", "Mackerel"), Fair, [40., 110.]),
    timed(("Mực ống", "Squid"), Fair, [15., 40.], [16., 19.]),
    fish(("Cá ngừ", "Tuna"), Rare, [60., 180.]),
    fish(("Cá nóc", "Pufferfish"), Rare, [12., 35.]),
    timed(("Cá đuối", "Stingray"), Rare, [50., 140.], [15., 19.]),
    timed(("Cá hề", "Clownfish"), Rare, [6., 12.], [9., 15.]),
    timed(("Cá cờ", "Sailfish"), VeryRare, [150., 300.], [8., 13.]),
    timed(
        ("Cá mặt trăng", "Ocean sunfish"),
        VeryRare,
        [120., 260.],
        [5.5, 8.],
    ),
    fish(("Chai thư", "Bottled letter"), Drift, [22., 22.]),
    fish(("Ủng cũ", "Old boot"), Drift, [28., 28.]),
    fish(("Cá rô phi", "Tilapia"), Pond, [18., 35.]),
    fish(("Cá chép", "Carp"), Pond, [30., 60.]),
    fish(("Cá diêu hồng", "Red tilapia"), Pond, [20., 40.]),
];
/// The sailfish hangs from its bill, longer than the mouth of any other fish.
pub const SAILFISH: usize = 13;
/// The first of the three kinds raised in the pond.
pub const POND_FISH: usize = 17;
pub const POND_KINDS: usize = 3;

pub const CROPS: usize = 5;
/// What each kind of fruit tree bears, by place in `GOODS`.
pub const TREE_GOODS: [usize; 5] = [5, 6, 8, 9, 10];
pub const TREE_KINDS: usize = TREE_GOODS.len();
pub const COCONUT: usize = 7;
pub const GOODS: [Name; 11] = [
    ("cà rốt", "carrot"),
    ("cà chua", "tomato"),
    ("bắp cải", "cabbage"),
    ("cà tím", "eggplant"),
    ("bí đỏ", "pumpkin"),
    ("xoài", "mango"),
    ("cam", "orange"),
    ("dừa", "coconut"),
    ("mận", "rose apple"),
    ("bưởi", "pomelo"),
    ("vú sữa", "star apple"),
];
