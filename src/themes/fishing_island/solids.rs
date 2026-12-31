//! The shapes that cast shadows: one for each picture of something solid. They come with the
//! pack as one block: how many shapes, corners and indices there are, a table, then the corners
//! (four 16-bit numbers each, along the sides of the shape's own box) and the indices.

use std::collections::HashMap;

/// Bytes of one corner.
pub const CORNER: usize = 8;

/// Where a shape lies in the block, and its box relative to the picture's anchor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub first_corner: u32,
    pub first_index: u32,
    pub indices: u32,
    pub low: [f32; 3],
    pub size: [f32; 3],
}
pub struct Solids<'a> {
    pub shapes: HashMap<String, Solid>,
    pub corners: &'a [u8],
    pub indices: &'a [u8],
}

pub fn read(bytes: &[u8]) -> Option<Solids<'_>> {
    let mut rest = bytes;
    let mut take = |count: usize| {
        let (part, after) = rest.split_at_checked(count)?;
        rest = after;
        Some(part)
    };
    let number = |part: &[u8], i: usize| {
        let bytes = part[i * 4..i * 4 + 4].try_into().expect("four bytes");
        u32::from_le_bytes(bytes)
    };
    let head = take(12)?;
    let [count, corners, indices] = [0, 1, 2].map(|i| number(head, i));
    let mut shapes = HashMap::new();
    for _ in 0..count {
        let length = take(1)?[0].into();
        let name = std::str::from_utf8(take(length)?).ok()?.to_owned();
        let part = take(36)?;
        let solid = Solid {
            first_corner: number(part, 0),
            first_index: number(part, 1),
            indices: number(part, 2),
            low: [3, 4, 5].map(|i| f32::from_bits(number(part, i))),
            size: [6, 7, 8].map(|i| f32::from_bits(number(part, i))),
        };
        let end = solid.first_index.checked_add(solid.indices)?;
        if solid.first_corner >= corners || end > indices {
            return None;
        }
        shapes.insert(name, solid);
    }
    let corners = take((corners as usize).checked_mul(CORNER)?)?;
    let indices = take((indices as usize).checked_mul(2)?)?;
    rest.is_empty().then_some(Solids {
        shapes,
        corners,
        indices,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(first_index: u32) -> Vec<u8> {
        let mut out = Vec::new();
        for n in [1u32, 3, 3] {
            out.extend(n.to_le_bytes());
        }
        out.extend(b"\x04crab");
        for n in [0u32, first_index, 3] {
            out.extend(n.to_le_bytes());
        }
        for n in [-1f32, 0., -2., 2., 5., 4.] {
            out.extend(n.to_le_bytes());
        }
        out.extend([0; 3 * CORNER + 3 * 2]);
        out
    }

    #[test]
    fn a_block_is_read_and_a_damaged_one_refused() {
        let whole = block(0);
        let solids = read(&whole).unwrap();
        let crab = solids.shapes["crab"];
        assert_eq!((crab.indices, crab.low[2], crab.size[1]), (3, -2., 5.));
        assert_eq!((solids.corners.len(), solids.indices.len()), (24, 6));
        for length in 0..whole.len() {
            assert!(read(&whole[..length]).is_none(), "{length}");
        }
        assert!(read(&block(1)).is_none());
    }
}
