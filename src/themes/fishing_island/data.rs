//! What can be caught and grown. Saved progress refers to fish and goods by their place in these
//! lists, so new entries go at the end.

use crate::i18n::Words;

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
    pub fn name(self) -> Words {
        match self {
            Self::Common => ["Thường", "Common", "普通", "일반", "ふつう", "ทั่วไป"],
            Self::Fair => ["Khá", "Uncommon", "少见", "고급", "やや珍しい", "ไม่ค่อยพบ"],
            Self::Rare => ["Hiếm", "Rare", "稀有", "희귀", "珍しい", "หายาก"],
            Self::VeryRare => [
                "Cực hiếm",
                "Very rare",
                "极稀有",
                "매우 희귀",
                "とても珍しい",
                "หายากมาก",
            ],
            Self::Drift => [
                "Trôi dạt",
                "Drifted in",
                "漂流物",
                "표류물",
                "漂着物",
                "ลอยมา",
            ],
            Self::Pond => [
                "Cá ao",
                "Pond fish",
                "塘鱼",
                "연못 물고기",
                "池の魚",
                "ปลาบ่อ",
            ],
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
    pub name: Words,
    pub rarity: Rarity,
    /// Smallest and largest size in centimetres.
    pub size: [f32; 2],
    /// The hours it prefers; it is rare outside them.
    pub hours: Option<[f32; 2]>,
}
const fn fish(name: Words, rarity: Rarity, size: [f32; 2]) -> Fish {
    Fish {
        name,
        rarity,
        size,
        hours: None,
    }
}
const fn timed(name: Words, rarity: Rarity, size: [f32; 2], hours: [f32; 2]) -> Fish {
    Fish {
        name,
        rarity,
        size,
        hours: Some(hours),
    }
}
use Rarity::*;
pub const FISH: [Fish; 20] = [
    fish(
        ["Cá nục", "Scad", "鲹鱼", "전갱이", "ムロアジ", "ปลาทูแขก"],
        Common,
        [18., 35.],
    ),
    fish(
        ["Cá trích", "Herring", "鲱鱼", "청어", "ニシン", "ปลาเฮร์ริง"],
        Common,
        [12., 25.],
    ),
    fish(
        ["Cá đối", "Mullet", "鲻鱼", "숭어", "ボラ", "ปลากระบอก"],
        Common,
        [20., 45.],
    ),
    fish(
        ["Cá bống biển", "Goby", "虾虎鱼", "망둑어", "ハゼ", "ปลาบู่"],
        Common,
        [8., 20.],
    ),
    fish(
        [
            "Cá chim",
            "Pomfret",
            "鲳鱼",
            "병어",
            "マナガツオ",
            "ปลาจาระเม็ด",
        ],
        Common,
        [18., 40.],
    ),
    fish(
        [
            "Cá hồng",
            "Red snapper",
            "红鲷鱼",
            "적도미",
            "フエダイ",
            "ปลากะพงแดง",
        ],
        Fair,
        [30., 80.],
    ),
    fish(
        ["Cá mú", "Grouper", "石斑鱼", "능성어", "ハタ", "ปลาเก๋า"],
        Fair,
        [35., 95.],
    ),
    fish(
        ["Cá thu", "Mackerel", "马鲛鱼", "삼치", "サワラ", "ปลาอินทรี"],
        Fair,
        [40., 110.],
    ),
    timed(
        ["Mực ống", "Squid", "鱿鱼", "오징어", "イカ", "หมึกกล้วย"],
        Fair,
        [15., 40.],
        [16., 19.],
    ),
    fish(
        ["Cá ngừ", "Tuna", "金枪鱼", "참치", "マグロ", "ปลาทูน่า"],
        Rare,
        [60., 180.],
    ),
    fish(
        ["Cá nóc", "Pufferfish", "河豚", "복어", "フグ", "ปลาปักเป้า"],
        Rare,
        [12., 35.],
    ),
    timed(
        ["Cá đuối", "Stingray", "魟鱼", "가오리", "エイ", "ปลากระเบน"],
        Rare,
        [50., 140.],
        [15., 19.],
    ),
    timed(
        [
            "Cá hề",
            "Clownfish",
            "小丑鱼",
            "흰동가리",
            "クマノミ",
            "ปลาการ์ตูน",
        ],
        Rare,
        [6., 12.],
        [9., 15.],
    ),
    timed(
        [
            "Cá cờ",
            "Sailfish",
            "旗鱼",
            "돛새치",
            "カジキ",
            "ปลากระโทงร่ม",
        ],
        VeryRare,
        [150., 300.],
        [8., 13.],
    ),
    timed(
        [
            "Cá mặt trăng",
            "Ocean sunfish",
            "翻车鱼",
            "개복치",
            "マンボウ",
            "ปลาพระอาทิตย์",
        ],
        VeryRare,
        [120., 260.],
        [5.5, 8.],
    ),
    fish(
        [
            "Chai thư",
            "Bottled letter",
            "漂流瓶",
            "유리병 편지",
            "ボトルメール",
            "ขวดจดหมาย",
        ],
        Drift,
        [22., 22.],
    ),
    fish(
        [
            "Ủng cũ",
            "Old boot",
            "旧靴子",
            "낡은 장화",
            "古い長靴",
            "รองเท้าบูตเก่า",
        ],
        Drift,
        [28., 28.],
    ),
    fish(
        [
            "Cá rô phi",
            "Tilapia",
            "罗非鱼",
            "틸라피아",
            "ティラピア",
            "ปลานิล",
        ],
        Pond,
        [18., 35.],
    ),
    fish(
        ["Cá chép", "Carp", "鲤鱼", "잉어", "コイ", "ปลาไน"],
        Pond,
        [30., 60.],
    ),
    fish(
        [
            "Cá diêu hồng",
            "Red tilapia",
            "红罗非鱼",
            "붉은 틸라피아",
            "赤ティラピア",
            "ปลาทับทิม",
        ],
        Pond,
        [20., 40.],
    ),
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
/// The eggs of the chickens and of the ducks.
pub const EGGS: [usize; 2] = [11, 12];
pub const GOODS: [Words; 13] = [
    ["cà rốt", "carrot", "胡萝卜", "당근", "にんじん", "แครอท"],
    ["cà chua", "tomato", "番茄", "토마토", "トマト", "มะเขือเทศ"],
    [
        "bắp cải",
        "cabbage",
        "卷心菜",
        "양배추",
        "キャベツ",
        "กะหล่ำปลี",
    ],
    ["cà tím", "eggplant", "茄子", "가지", "なす", "มะเขือยาว"],
    ["bí đỏ", "pumpkin", "南瓜", "호박", "かぼちゃ", "ฟักทอง"],
    ["xoài", "mango", "芒果", "망고", "マンゴー", "มะม่วง"],
    ["cam", "orange", "橙子", "오렌지", "オレンジ", "ส้ม"],
    ["dừa", "coconut", "椰子", "코코넛", "ココナッツ", "มะพร้าว"],
    ["mận", "rose apple", "莲雾", "로즈애플", "レンブ", "ชมพู่"],
    ["bưởi", "pomelo", "柚子", "포멜로", "ポメロ", "ส้มโอ"],
    [
        "vú sữa",
        "star apple",
        "星苹果",
        "스타애플",
        "スターアップル",
        "สตาร์แอปเปิล",
    ],
    ["trứng gà", "chicken eggs", "鸡蛋", "달걀", "鶏の卵", "ไข่ไก่"],
    [
        "trứng vịt",
        "duck eggs",
        "鸭蛋",
        "오리알",
        "アヒルの卵",
        "ไข่เป็ด",
    ],
];
