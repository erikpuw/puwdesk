pub mod daylight;
pub mod habitat;
pub mod scene;

pub const SHADER: &[u8] = include_bytes!("../../../assets/themes/floating-garden/scene.hlsl");
pub const TEXTURES: [&[u8]; 6] = [
    include_bytes!("../../../assets/themes/floating-garden/background.png"),
    include_bytes!("../../../assets/themes/floating-garden/ground.png"),
    include_bytes!("../../../assets/themes/floating-garden/tree.png"),
    include_bytes!("../../../assets/themes/floating-garden/clouds.png"),
    include_bytes!("../../../assets/themes/floating-garden/garden-atlas.png"),
    include_bytes!("../../../assets/themes/floating-garden/background-night.png"),
];
