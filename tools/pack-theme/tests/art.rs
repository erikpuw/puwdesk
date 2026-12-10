//! Checks on the private theme art in assets/themes; they run where that folder is present.

use puwdesk::themes::floating_garden::sky::{ATLAS_SIZE, SLOTS, layers, sun_rect};
use puwdesk_pack::{art_dir, build, loot, source};

fn art(name: &str) -> image::RgbaImage {
    let loot = loot::Loot {
        atlas: image::RgbaImage::new(1, 1),
        masks: Vec::new(),
        tree_mask: Vec::new(),
    };
    source(&art_dir(), name, &loot).unwrap()
}

fn slots(data: &[[f32; 4]; SLOTS * 2]) -> impl Iterator<Item = ([f32; 4], [f32; 4])> + '_ {
    (0..SLOTS)
        .map(|i| (data[i * 2], data[i * 2 + 1]))
        .filter(|(rect, _)| rect[2] > 0.)
}

#[test]
fn loot_atlas_is_ten_by_ten_cells_and_masks_match_the_committed_ones() {
    let built = loot::build(&art_dir());
    assert_eq!(built.atlas.dimensions(), (1040, 1040));
    let committed = puwdesk_pack::workspace().join("src/themes/floating_garden");
    assert_eq!(
        std::fs::read(committed.join("loot-mask.bin")).unwrap(),
        built.masks
    );
    assert_eq!(
        std::fs::read(committed.join("tree-mask.bin")).unwrap(),
        built.tree_mask
    );
}

#[test]
fn shaders_compile_with_system_fxc() {
    let hlsl = std::fs::read(art_dir().join("scene.hlsl")).unwrap();
    let shaders = puwdesk_pack::compile_shaders(&hlsl).unwrap();
    assert_eq!(shaders.len(), 6);
    assert!(shaders.iter().all(|s| !s.bytecode.is_empty()));
}

#[test]
fn missing_art_folder_is_reported_not_panicked() {
    assert!(build(std::path::Path::new("Z:/no/such/art")).is_err());
}

#[test]
fn generated_layers_have_transparent_background_and_all_atlas_cells_have_art() {
    let day = art("sky-day");
    let night = art("sky-night");
    assert_eq!((day.width(), day.height()), (night.width(), night.height()));
    let ground = art("ground");
    assert_eq!(ground.get_pixel(0, 0).0[3], 0);
    assert_eq!(ground.get_pixel(ground.width() - 1, 0).0[3], 0);
    let atlas = art("garden-atlas");
    assert_eq!(atlas.width(), atlas.height());
    let empty = atlas.pixels().filter(|pixel| pixel.0[3] < 26).count();
    assert!(
        empty > atlas.pixels().len() / 2,
        "Atlas must not contain an opaque paper backdrop"
    );
    for row in 0..4 {
        for column in 0..4 {
            let mut solid = 0;
            for y in row * atlas.height() / 4..(row + 1) * atlas.height() / 4 {
                for x in column * atlas.width() / 4..(column + 1) * atlas.width() / 4 {
                    solid += usize::from(atlas.get_pixel(x, y).0[3] > 230);
                }
            }
            assert!(solid > 100, "Missing artwork in atlas cell {column},{row}");
        }
    }
}

#[test]
fn waterfall_begins_at_visible_pond_outlet_and_plants_stay_on_the_bank() {
    use puwdesk::themes::floating_garden::habitat::{FLORA_COUNT, sprites};
    let ground = art("ground");
    let data = sprites(0., 0., false, [-1.; 3], 1, [0., 1.]);
    let source = data[15].bounds;
    let x = (source[0] * ground.width() as f32).round() as i32;
    let y = (source[1] * ground.height() as f32).round() as i32;
    let mut water_at_outlet = false;
    for dy in -5..=0 {
        for dx in -4..=4 {
            let [r, g, b, a] = ground.get_pixel((x + dx) as u32, (y + dy) as u32).0;
            water_at_outlet |= a > 220 && g as i16 - r as i16 > 8 && b as i16 - r as i16 > 8;
        }
    }
    assert!(
        water_at_outlet,
        "Falling water must touch the painted overflow, not dry grass"
    );
    let mut pond_pixels = 0;
    for py in 720..755 {
        for px in 880..1020 {
            let [r, g, b, a] = ground.get_pixel(px, py).0;
            pond_pixels +=
                usize::from(a > 220 && g as i16 - r as i16 > 8 && b as i16 - r as i16 > 8);
        }
    }
    assert!(pond_pixels > 500, "Waterfall needs a visible pond upstream");
    for plant in &data[..FLORA_COUNT] {
        let px = plant.bounds[0] * ground.width() as f32;
        let py = plant.bounds[1] * ground.height() as f32;
        assert!(
            !((880. ..1020.).contains(&px) && (720. ..755.).contains(&py)),
            "Plant rooted in the pond"
        );
    }
}

#[test]
fn atlas_matches_the_packed_rectangles_and_every_slot_has_art() {
    let atlas = art("sky-atlas");
    assert_eq!([atlas.width() as f32, atlas.height() as f32], ATLAS_SIZE);
    let mut rects: Vec<[f32; 4]> = slots(&layers(0., [0., 1.], false))
        .map(|(_, a)| a)
        .collect();
    rects.push(sun_rect());
    for rect in rects {
        assert!(
            rect[1] >= 0. && rect[3] <= 0.5,
            "Day art must sit in the top half"
        );
        let solid = (0..64)
            .filter(|i| {
                let x = rect[0] + (rect[2] - rect[0]) * ((i % 8) as f32 + 0.5) / 8.;
                let y = rect[1] + (rect[3] - rect[1]) * ((i / 8) as f32 + 0.5) / 8.;
                let column = (x * atlas.width() as f32) as u32;
                let day = atlas
                    .get_pixel(column, (y * atlas.height() as f32) as u32)
                    .0[3];
                let night = atlas
                    .get_pixel(column, ((y + 0.5) * atlas.height() as f32) as u32)
                    .0[3];
                day > 60 && night > 60
            })
            .count();
        assert!(solid > 3, "Empty atlas rectangle {rect:?}");
    }
}
