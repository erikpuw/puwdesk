//! The two small textures that are computed instead of shipped.

use super::terrain::{KZ, SHORE_RECT, lerp, shore_distance};

pub const NOISE_SIDE: u32 = 256;
/// Random heights the shader smooths into clouds, waves and foam.
pub fn noise() -> Vec<u16> {
    let mut seed = 0x9e37_79b9;
    (0..NOISE_SIDE * NOISE_SIDE)
        .map(|_| (crate::themes::random_unit(&mut seed) * 65535.) as u16)
        .collect()
}

pub const SHORE_SIZE: [u32; 2] = [324, 240];
/// The distance that the largest number of the map stands for; the shader has the same.
const SHORE_REACH: f32 = 2048.;
/// Distances to the water's edge over `SHORE_RECT`, positive on land.
pub fn shore() -> Vec<i16> {
    let [columns, rows] = SHORE_SIZE;
    let [left, top, right, bottom] = SHORE_RECT;
    let middle = |i: u32, count: u32| (i as f32 + 0.5) / count as f32;
    (0..rows)
        .flat_map(|j| (0..columns).map(move |i| (i, j)))
        .map(|(i, j)| {
            let x = lerp(left, right, middle(i, columns));
            let y = lerp(top, bottom, middle(j, rows));
            (shore_distance(x, y / KZ) / SHORE_REACH * 32767.) as i16
        })
        .collect()
}
