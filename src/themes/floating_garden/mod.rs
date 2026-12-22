pub mod daylight;
pub mod game;
pub mod habitat;
pub mod loot;
pub mod scene;
pub mod sky;
pub mod weather;

/// File stem of this theme's pack in the `themes` folder next to puwdesk.exe.
pub const PACK: &str = "floating-garden";
/// Where this theme's `extension` file ships: the pack itself, or its `png` preview.
pub fn file(extension: &str) -> Result<std::path::PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(exe
        .parent()
        .ok_or("Cannot locate the puwdesk folder")?
        .join("themes")
        .join(format!("{PACK}.{extension}")))
}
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
pub const SHADERS: [(&str, &str); 6] = [
    ("vs_main", "vs_5_0"),
    ("fs_main", "ps_5_0"),
    ("vs_sprite", "vs_5_0"),
    ("fs_sprite", "ps_5_0"),
    ("vs_particle", "vs_5_0"),
    ("fs_particle", "ps_5_0"),
];
