//! Turns theme art in `assets/themes/<theme>/` into a `.pdtheme` pack: BC7 textures with
//! mipmaps (sky gradients stay uncompressed), compiled shaders, plus the hit masks the app keeps
//! in its source tree.

pub mod loot;

use image::{RgbaImage, imageops};
use puwdesk::theme_pack::{Format, Pack, Shader, Texture};
use puwdesk::themes::floating_garden as garden;
use std::path::{Path, PathBuf};
use windows::{
    Win32::Graphics::Direct3D::{Fxc::*, ID3DBlob},
    core::PCSTR,
};

/// Smooth gradients band under BC7; these small plates stay RGBA.
const UNCOMPRESSED: [&str; 2] = ["sky-day", "sky-night"];

/// Painted layers whose cut-outs carry scattered near-transparent specks. The garden and loot
/// atlases are skipped: the shader already thresholds their alpha.
const DUSTY: [&str; 4] = ["ground", "tree", "clouds", "sky-atlas"];

/// Alpha at or below this is cut-out dust, not part of the painting.
const DUST: u32 = 16;

/// Removes speck dust left around the cut-out edges, which shows as dotted fringes once filtered
/// and block-compressed. Alpha is remapped rather than thresholded so soft cloud edges stay smooth.
pub fn drop_alpha_dust(image: &mut RgbaImage) {
    for pixel in image.pixels_mut() {
        let alpha = pixel[3] as u32;
        pixel[3] = (alpha.saturating_sub(DUST) * 255 / (255 - DUST)) as u8;
    }
}

pub fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn art_dir() -> PathBuf {
    workspace().join("assets/themes").join(garden::PACK)
}

/// Source pixels of one texture, before alignment and compression.
pub fn source(art: &Path, name: &str, loot: &loot::Loot) -> Result<RgbaImage, String> {
    if name == "loot" {
        return Ok(loot.atlas.clone());
    }
    let path = art.join(format!("{name}.png"));
    image::open(&path)
        .map(|image| image.into_rgba8())
        .map_err(|e| format!("{}: {e}", path.display()))
}

pub struct Built {
    pub pack: Pack,
    pub loot: loot::Loot,
}

pub fn build(art: &Path) -> Result<Built, String> {
    if !art.is_dir() {
        return Err(format!(
            "Theme art not found at {} (assets/themes is kept outside the repository)",
            art.display()
        ));
    }
    let loot = loot::build(art);
    let mut textures = Vec::new();
    for name in garden::TEXTURES {
        let image = source(art, name, &loot)?;
        textures.push(if UNCOMPRESSED.contains(&name) {
            Texture {
                name: name.into(),
                format: Format::Rgba8Srgb,
                width: image.width(),
                height: image.height(),
                mips: vec![image.into_raw()],
            }
        } else {
            let mut image = image;
            if DUSTY.contains(&name) {
                drop_alpha_dust(&mut image);
            }
            bc7_texture(name, &image)
        });
    }
    let hlsl = std::fs::read(art.join("scene.hlsl"))
        .map_err(|e| format!("{}: {e}", art.join("scene.hlsl").display()))?;
    let shaders = compile_shaders(&hlsl)?;
    Ok(Built {
        pack: Pack {
            theme: garden::PACK.into(),
            textures,
            shaders,
        },
        loot,
    })
}

/// Scales to a multiple of 4 pixels (BC7 blocks), then stores every mip level down to 1x1.
/// The art is sampled by normalized coordinates, so the few pixels of rescale move nothing.
pub fn bc7_texture(name: &str, image: &RgbaImage) -> Texture {
    let (width, height) = (
        image.width().next_multiple_of(4),
        image.height().next_multiple_of(4),
    );
    let mut level = if (width, height) == image.dimensions() {
        image.clone()
    } else {
        resize(image, width, height, imageops::FilterType::Lanczos3)
    };
    let settings = intel_tex_2::bc7::alpha_basic_settings();
    let mut mips = Vec::new();
    loop {
        let padded = pad_to_blocks(&level);
        mips.push(intel_tex_2::bc7::compress_blocks(
            &settings,
            &intel_tex_2::RgbaSurface {
                data: padded.as_raw(),
                width: padded.width(),
                height: padded.height(),
                stride: padded.width() * 4,
            },
        ));
        if level.width() == 1 && level.height() == 1 {
            break;
        }
        let (w, h) = ((level.width() / 2).max(1), (level.height() / 2).max(1));
        level = resize(&level, w, h, imageops::FilterType::Triangle);
    }
    Texture {
        name: name.into(),
        format: Format::Bc7Srgb,
        width,
        height,
        mips,
    }
}

/// Resizes with premultiplied alpha so transparent pixels do not bleed dark fringes.
fn resize(image: &RgbaImage, width: u32, height: u32, filter: imageops::FilterType) -> RgbaImage {
    let mut premultiplied = image.clone();
    for pixel in premultiplied.pixels_mut() {
        let alpha = pixel[3] as u32;
        for channel in &mut pixel.0[..3] {
            *channel = (*channel as u32 * alpha / 255) as u8;
        }
    }
    let mut out = imageops::resize(&premultiplied, width, height, filter);
    for pixel in out.pixels_mut() {
        let alpha = pixel[3] as u32;
        if alpha == 0 {
            pixel.0 = [0; 4];
        } else {
            for channel in &mut pixel.0[..3] {
                *channel = (*channel as u32 * 255 / alpha).min(255) as u8;
            }
        }
    }
    out
}

/// Small mips (2x2, 1x1) still fill whole 4x4 blocks; repeat the edge pixels.
fn pad_to_blocks(image: &RgbaImage) -> RgbaImage {
    let (w, h) = image.dimensions();
    let (pw, ph) = (w.next_multiple_of(4), h.next_multiple_of(4));
    if (pw, ph) == (w, h) {
        return image.clone();
    }
    RgbaImage::from_fn(pw, ph, |x, y| *image.get_pixel(x.min(w - 1), y.min(h - 1)))
}

pub fn compile_shaders(source: &[u8]) -> Result<Vec<Shader>, String> {
    garden::SHADERS
        .iter()
        .map(|(entry, target)| {
            Ok(Shader {
                name: (*entry).into(),
                bytecode: compile(source, entry, target).map_err(|e| format!("{entry}: {e}"))?,
            })
        })
        .collect()
}

fn compile(source: &[u8], entry: &str, target: &str) -> Result<Vec<u8>, String> {
    let entry = format!("{entry}\0");
    let target = format!("{target}\0");
    let mut code: Option<ID3DBlob> = None;
    let mut errors: Option<ID3DBlob> = None;
    let result = unsafe {
        D3DCompile(
            source.as_ptr().cast(),
            source.len(),
            windows::core::s!("puwdesk"),
            None,
            None,
            PCSTR(entry.as_ptr()),
            PCSTR(target.as_ptr()),
            D3DCOMPILE_ENABLE_STRICTNESS | D3DCOMPILE_OPTIMIZATION_LEVEL3,
            0,
            &mut code,
            Some(&mut errors),
        )
    };
    let blob = |blob: &ID3DBlob| unsafe {
        std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize())
            .to_vec()
    };
    if let Err(error) = result {
        return Err(errors
            .map(|e| {
                String::from_utf8_lossy(&blob(&e))
                    .trim_end_matches('\0')
                    .to_owned()
            })
            .unwrap_or_else(|| error.to_string()));
    }
    code.map(|c| blob(&c)).ok_or_else(|| "no bytecode".into())
}
