pub mod daylight;
pub mod game;
pub mod habitat;
pub mod loot;
pub mod scene;
pub mod sky;

/// File stem of this theme's pack in the `themes` folder next to puwdesk.exe.
pub const PACK: &str = "floating-garden";
/// Textures in shader register order (t0..t7); the pack stores them under these names.
pub const TEXTURES: [&str; 8] = [
    "sky-day",
    "ground",
    "tree",
    "clouds",
    "garden-atlas",
    "sky-night",
    "loot",
    "sky-atlas",
];
/// Shader entry points and their targets, compiled into the pack.
pub const SHADERS: [(&str, &str); 15] = [
    ("vs_main", "vs_5_0"),
    ("fs_day", "ps_5_0"),
    ("fs_night", "ps_5_0"),
    ("fs_rare", "ps_5_0"),
    ("vs_cloud", "vs_5_0"),
    ("fs_cloud", "ps_5_0"),
    ("fs_shafts", "ps_5_0"),
    ("vs_island", "vs_5_0"),
    ("fs_island", "ps_5_0"),
    ("fs_bank", "ps_5_0"),
    ("fs_rain", "ps_5_0"),
    ("vs_sprite", "vs_5_0"),
    ("fs_sprite", "ps_5_0"),
    ("vs_particle", "vs_5_0"),
    ("fs_particle", "ps_5_0"),
];
