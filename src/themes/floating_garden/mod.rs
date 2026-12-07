pub mod daylight;
pub mod game;
pub mod habitat;
pub mod loot;
pub mod scene;
pub mod sky;

pub const SHADER: &[u8] = include_bytes!("../../../assets/themes/floating-garden/scene.hlsl");
pub const TEXTURES: [&[u8]; 8] = [
    include_bytes!("../../../assets/themes/floating-garden/sky-day.png"),
    include_bytes!("../../../assets/themes/floating-garden/ground.png"),
    include_bytes!("../../../assets/themes/floating-garden/tree.png"),
    include_bytes!("../../../assets/themes/floating-garden/clouds.png"),
    include_bytes!("../../../assets/themes/floating-garden/garden-atlas.png"),
    include_bytes!("../../../assets/themes/floating-garden/sky-night.png"),
    loot::ATLAS,
    include_bytes!("../../../assets/themes/floating-garden/sky-atlas.png"),
];
