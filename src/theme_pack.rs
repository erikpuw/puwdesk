//! `.pdtheme` files: a theme's GPU-ready textures and compiled shaders, loaded at run time.
//!
//! Layout: `PDTHEME\0`, format version (u32 LE), nonce, tag, then an encrypted gzip stream (see
//! `theme_cipher`) holding the theme id, textures with every mip level, and shader bytecode.
//! Packs come from outside the executable, so `decode` checks every length and size.

use crate::theme_cipher::{self as cipher, NONCE, TAG};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::io::{Read, Write};

pub const MAGIC: &[u8; 8] = b"PDTHEME\0";
pub const VERSION: u32 = 2;
pub const EXTENSION: &str = "pdtheme";
/// Magic, version and nonce: readable, but guarded by the tag that follows them.
const HEADER: usize = 12 + NONCE;
const MAX_BODY: u64 = 512 << 20;
const MAX_SIDE: u32 = 16384;
const MAX_NAME: usize = 64;
const MAX_ITEMS: u32 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Rgba8Srgb = 1,
    Bc7Srgb = 2,
    /// Colours a shader linearizes itself, or plain numbers.
    Bc7 = 3,
    /// Two channels of plain numbers.
    Bc5 = 4,
    /// Plain numbers that block formats would spoil.
    Rgba8 = 5,
    /// One channel of fine numbers.
    R16 = 6,
}

impl Format {
    fn from_u32(value: u32) -> Option<Self> {
        match value {
            1 => Some(Self::Rgba8Srgb),
            2 => Some(Self::Bc7Srgb),
            3 => Some(Self::Bc7),
            4 => Some(Self::Bc5),
            5 => Some(Self::Rgba8),
            6 => Some(Self::R16),
            _ => None,
        }
    }
    /// Stored pixel by pixel instead of in blocks of 4x4.
    fn is_plain(self) -> bool {
        matches!(self, Self::Rgba8Srgb | Self::Rgba8 | Self::R16)
    }
    /// Bytes per row of a level `width` pixels wide (block formats store rows of 4x4 blocks).
    pub fn row_pitch(self, width: u32) -> usize {
        if self.is_plain() {
            width as usize * if self == Self::R16 { 2 } else { 4 }
        } else {
            width.div_ceil(4) as usize * 16
        }
    }
    pub fn level_size(self, width: u32, height: u32) -> usize {
        let rows = if self.is_plain() {
            height
        } else {
            height.div_ceil(4)
        };
        self.row_pitch(width) * rows as usize
    }
}

/// Whether packs made by this build can be read only by apps with the author's key.
pub fn has_private_key() -> bool {
    cipher::has_private_key()
}

pub fn level_extent(size: u32, level: usize) -> u32 {
    (size >> level).max(1)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Texture {
    pub name: String,
    pub format: Format,
    pub width: u32,
    pub height: u32,
    /// Level 0 first; each level halves the previous one.
    pub mips: Vec<Vec<u8>>,
}

/// A compiled shader, or another block of data the theme reads itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shader {
    pub name: String,
    pub bytecode: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pack {
    pub theme: String,
    pub textures: Vec<Texture>,
    pub shaders: Vec<Shader>,
}

impl Pack {
    pub fn texture(&self, name: &str) -> Option<&Texture> {
        self.textures.iter().find(|t| t.name == name)
    }
    pub fn shader(&self, name: &str) -> Option<&[u8]> {
        self.shaders
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.bytecode.as_slice())
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let mut body = Vec::new();
        put_name(&mut body, &self.theme)?;
        body.extend((self.textures.len() as u32).to_le_bytes());
        for texture in &self.textures {
            check_texture(texture)?;
            put_name(&mut body, &texture.name)?;
            for value in [
                texture.format as u32,
                texture.width,
                texture.height,
                texture.mips.len() as u32,
            ] {
                body.extend(value.to_le_bytes());
            }
            for level in &texture.mips {
                body.extend(level);
            }
        }
        body.extend((self.shaders.len() as u32).to_le_bytes());
        for shader in &self.shaders {
            put_name(&mut body, &shader.name)?;
            body.extend((shader.bytecode.len() as u32).to_le_bytes());
            body.extend(&shader.bytecode);
        }
        let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
        encoder.write_all(&body).map_err(|e| e.to_string())?;
        let mut sealed = encoder.finish().map_err(|e| e.to_string())?;
        let nonce = cipher::nonce()?;
        let mut out = Vec::from(&MAGIC[..]);
        out.extend(VERSION.to_le_bytes());
        out.extend(nonce);
        let tag = cipher::seal(&mut sealed, &nonce, &out)?;
        out.extend(tag);
        out.extend(sealed);
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let header = bytes.get(..12).ok_or("Not a puwdesk theme file")?;
        if &header[..8] != MAGIC {
            return Err("Not a puwdesk theme file".into());
        }
        let version = u32::from_le_bytes(header[8..12].try_into().unwrap());
        if version != VERSION {
            return Err(format!(
                "Theme file version {version} is not supported (this puwdesk reads version {VERSION})"
            ));
        }
        let (header, rest) = bytes
            .split_at_checked(HEADER)
            .ok_or("Theme file is truncated")?;
        let (tag, sealed) = rest
            .split_first_chunk::<TAG>()
            .ok_or("Theme file is truncated")?;
        let nonce = header[12..].try_into().unwrap();
        let mut packed = sealed.to_vec();
        cipher::open(&mut packed, nonce, header, tag).map_err(|e| {
            format!("Theme file is damaged or made for another build of puwdesk ({e})")
        })?;
        let decoder = GzDecoder::new(&packed[..]).take(MAX_BODY + 1);
        let mut r = StreamReader::new(decoder);
        let theme = r.name()?;
        let mut textures = Vec::new();
        for _ in 0..r.count()? {
            let name = r.name()?;
            let format = Format::from_u32(r.u32()?).ok_or("Unknown texture format")?;
            let (width, height) = (r.u32()?, r.u32()?);
            let levels = r.u32()? as usize;
            if levels == 0 || levels > 15 {
                return Err(format!("Texture {name} has an invalid mip count"));
            }
            let mut mips = Vec::with_capacity(levels);
            for level in 0..levels {
                let size = format.level_size(
                    level_extent(width.min(MAX_SIDE), level),
                    level_extent(height.min(MAX_SIDE), level),
                );
                mips.push(r.bytes(size)?);
            }
            let texture = Texture {
                name,
                format,
                width,
                height,
                mips,
            };
            check_texture(&texture)?;
            textures.push(texture);
        }
        let mut shaders = Vec::new();
        for _ in 0..r.count()? {
            let name = r.name()?;
            let size = r.u32()? as usize;
            shaders.push(Shader {
                name,
                bytecode: r.bytes(size)?,
            });
        }
        r.finish()?;
        drop(packed);
        Ok(Self {
            theme,
            textures,
            shaders,
        })
    }
}

fn check_texture(t: &Texture) -> Result<(), String> {
    let bad = |what: &str| Err(format!("Texture {} {what}", t.name));
    if t.width == 0 || t.height == 0 || t.width > MAX_SIDE || t.height > MAX_SIDE {
        return bad("has an invalid size");
    }
    if !t.format.is_plain() && (!t.width.is_multiple_of(4) || !t.height.is_multiple_of(4)) {
        return bad("must be a multiple of 4 pixels to be compressed");
    }
    let full = 1 + t.width.max(t.height).ilog2() as usize;
    if t.mips.is_empty() || t.mips.len() > full {
        return bad("has an invalid mip count");
    }
    for (level, data) in t.mips.iter().enumerate() {
        let expected = t
            .format
            .level_size(level_extent(t.width, level), level_extent(t.height, level));
        if data.len() != expected {
            return bad("has a mip level of the wrong size");
        }
    }
    Ok(())
}

fn put_name(out: &mut Vec<u8>, name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > MAX_NAME {
        return Err(format!("Invalid name {name:?}"));
    }
    out.extend((name.len() as u16).to_le_bytes());
    out.extend(name.as_bytes());
    Ok(())
}

struct StreamReader<R> {
    inner: R,
    read: u64,
}
impl<R: Read> StreamReader<R> {
    fn new(inner: R) -> Self {
        Self { inner, read: 0 }
    }
    fn read_into(&mut self, buf: &mut [u8]) -> Result<(), String> {
        let len = buf.len() as u64;
        if len > MAX_BODY.saturating_sub(self.read) {
            return Err("Theme file is too large".into());
        }
        self.inner.read_exact(buf).map_err(|e| {
            if e.kind() == std::io::ErrorKind::UnexpectedEof {
                "Theme file is truncated".into()
            } else {
                format!("Theme file is damaged: {e}")
            }
        })?;
        self.read += len;
        Ok(())
    }
    fn bytes(&mut self, len: usize) -> Result<Vec<u8>, String> {
        if len as u64 > MAX_BODY.saturating_sub(self.read) {
            return Err("Theme file is too large".into());
        }
        let mut buf = vec![0u8; len];
        self.read_into(&mut buf)?;
        Ok(buf)
    }
    fn u16(&mut self) -> Result<u16, String> {
        let mut buf = [0u8; 2];
        self.read_into(&mut buf)?;
        Ok(u16::from_le_bytes(buf))
    }
    fn u32(&mut self) -> Result<u32, String> {
        let mut buf = [0u8; 4];
        self.read_into(&mut buf)?;
        Ok(u32::from_le_bytes(buf))
    }
    fn count(&mut self) -> Result<u32, String> {
        let count = self.u32()?;
        if count > MAX_ITEMS {
            return Err("Theme file lists too many items".into());
        }
        Ok(count)
    }
    fn name(&mut self) -> Result<String, String> {
        let len = self.u16()? as usize;
        if len == 0 || len > MAX_NAME {
            return Err("Theme file has an invalid name".into());
        }
        String::from_utf8(self.bytes(len)?).map_err(|_| "Theme file has an invalid name".into())
    }
    fn finish(&mut self) -> Result<(), String> {
        let mut extra = [0u8; 1];
        match self.inner.read(&mut extra) {
            Ok(0) => Ok(()),
            Ok(_) if self.read >= MAX_BODY => Err("Theme file is too large".into()),
            Ok(_) => Err("Theme file has trailing data".into()),
            Err(e) => Err(format!("Theme file is damaged: {e}")),
        }
    }
}
