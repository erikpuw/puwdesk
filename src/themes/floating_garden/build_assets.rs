use image::{Rgba, RgbaImage, imageops};
use std::{collections::VecDeque, path::Path};

const CELL: u32 = 104;

pub fn build(root: &Path, output: &Path) {
    let mut atlas = RgbaImage::new(CELL * 10, CELL * 10);
    for (sheet, name) in ["tech", "food", "daily", "toys"].iter().enumerate() {
        let relative = format!("assets/themes/floating-garden/loot/{name}.png");
        println!("cargo:rerun-if-changed={relative}");
        let source = image::open(root.join(&relative))
            .expect("Open loot sheet")
            .into_rgba8();
        for row in 0..5 {
            for column in 0..5 {
                let x = column * source.width() / 5;
                let y = row * source.height() / 5;
                let cell = imageops::crop_imm(
                    &source,
                    x,
                    y,
                    (column + 1) * source.width() / 5 - x,
                    (row + 1) * source.height() / 5 - y,
                )
                .to_image();
                let trimmed = trim(&cell);
                let scale = 94. / trimmed.width().max(trimmed.height()) as f32;
                let width = (trimmed.width() as f32 * scale).round().max(1.) as u32;
                let height = (trimmed.height() as f32 * scale).round().max(1.) as u32;
                let mut pixels = trimmed;
                for pixel in pixels.pixels_mut() {
                    let alpha = pixel[3] as u32;
                    for channel in &mut pixel.0[..3] {
                        *channel = (*channel as u32 * alpha / 255) as u8;
                    }
                }
                let mut resized =
                    imageops::resize(&pixels, width, height, imageops::FilterType::Lanczos3);
                for pixel in resized.pixels_mut() {
                    if pixel[3] == 0 {
                        *pixel = Rgba([0; 4]);
                    } else {
                        let alpha = pixel[3] as u32;
                        for channel in &mut pixel.0[..3] {
                            *channel = (*channel as u32 * 255 / alpha).min(255) as u8;
                        }
                    }
                }
                let target_x = (sheet as u32 % 2 * 5 + column) * CELL + (CELL - width) / 2;
                let target_y = (sheet as u32 / 2 * 5 + row) * CELL + 98 - height;
                imageops::overlay(&mut atlas, &resized, target_x as i64, target_y as i64);
            }
        }
    }
    atlas
        .save(output.join("floating-garden-loot.png"))
        .expect("Write packed loot atlas");
    let mut masks = Vec::with_capacity(100 * 32);
    for kind in 0..100u32 {
        let sheet = kind / 25;
        let tile = kind % 25;
        let x = (sheet % 2 * 5 + tile % 5) * CELL;
        let y = (sheet / 2 * 5 + tile / 5) * CELL;
        let mut mask = [0u8; 32];
        for py in 0..16 {
            for px in 0..16 {
                if atlas.get_pixel(
                    x + (px * CELL + CELL / 2) / 16,
                    y + (py * CELL + CELL / 2) / 16,
                )[3] > 96
                {
                    let bit = (py * 16 + px) as usize;
                    mask[bit / 8] |= 1 << (bit % 8);
                }
            }
        }
        assert!(mask.iter().any(|b| *b != 0), "Empty loot item {kind}");
        masks.extend_from_slice(&mask);
    }
    std::fs::write(output.join("floating-garden-loot-mask.bin"), masks)
        .expect("Write loot hit masks");
    let relative = "assets/themes/floating-garden/tree.png";
    println!("cargo:rerun-if-changed={relative}");
    let tree = image::open(root.join(relative))
        .expect("Open tree hit mask source")
        .into_rgba8();
    let tree = imageops::resize(&tree, 256, 144, imageops::FilterType::Triangle);
    let mut mask = vec![0u8; 256 * 144 / 8];
    for (index, pixel) in tree.pixels().enumerate() {
        if pixel[3] > 96 {
            mask[index / 8] |= 1 << (index % 8);
        }
    }
    std::fs::write(output.join("floating-garden-tree-mask.bin"), mask)
        .expect("Write tree hit mask");
}

fn trim(source: &RgbaImage) -> RgbaImage {
    let width = source.width();
    let height = source.height();
    let mut visited = vec![false; (width * height) as usize];
    let mut groups = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let index = (y * width + x) as usize;
            if visited[index] || source.get_pixel(x, y)[3] < 180 {
                continue;
            }
            visited[index] = true;
            let mut queue = VecDeque::from([(x, y)]);
            let mut group = Vec::new();
            while let Some((px, py)) = queue.pop_front() {
                group.push((px, py));
                for (nx, ny) in [
                    (px as i32 - 1, py as i32),
                    (px as i32 + 1, py as i32),
                    (px as i32, py as i32 - 1),
                    (px as i32, py as i32 + 1),
                ] {
                    if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                        continue;
                    }
                    let index = ny as usize * width as usize + nx as usize;
                    if !visited[index] && source.get_pixel(nx as u32, ny as u32)[3] >= 180 {
                        visited[index] = true;
                        queue.push_back((nx as u32, ny as u32));
                    }
                }
            }
            groups.push(group);
        }
    }
    let largest = groups
        .iter()
        .map(Vec::len)
        .max()
        .expect("Missing atlas artwork");
    assert!(largest > 100, "Loot cell contains no usable object");
    let mut keep = vec![false; (width * height) as usize];
    for group in groups.iter().filter(|group| group.len() >= largest / 20) {
        for &(x, y) in group {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx >= 0 && ny >= 0 && nx < width as i32 && ny < height as i32 {
                        keep[ny as usize * width as usize + nx as usize] = true;
                    }
                }
            }
        }
    }
    let mut clean = RgbaImage::new(width, height);
    let mut bounds = [width, height, 0, 0];
    for y in 0..height {
        for x in 0..width {
            if keep[(y * width + x) as usize] && source.get_pixel(x, y)[3] > 25 {
                clean.put_pixel(x, y, *source.get_pixel(x, y));
                bounds[0] = bounds[0].min(x);
                bounds[1] = bounds[1].min(y);
                bounds[2] = bounds[2].max(x);
                bounds[3] = bounds[3].max(y);
            }
        }
    }
    imageops::crop_imm(
        &clean,
        bounds[0],
        bounds[1],
        bounds[2] - bounds[0] + 1,
        bounds[3] - bounds[1] + 1,
    )
    .to_image()
}
