#[test]
fn generated_layers_have_transparent_background_and_all_atlas_cells_have_art() {
    let day = image::load_from_memory(puwdesk::themes::floating_garden::TEXTURES[0]).unwrap();
    let night = image::load_from_memory(puwdesk::themes::floating_garden::TEXTURES[5]).unwrap();
    assert_eq!((day.width(), day.height()), (night.width(), night.height()));
    let ground = image::load_from_memory(puwdesk::themes::floating_garden::TEXTURES[1])
        .unwrap()
        .into_rgba8();
    assert_eq!(ground.get_pixel(0, 0).0[3], 0);
    assert_eq!(ground.get_pixel(ground.width() - 1, 0).0[3], 0);
    let atlas = image::load_from_memory(puwdesk::themes::floating_garden::TEXTURES[4])
        .unwrap()
        .into_rgba8();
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
    use puwdesk::themes::floating_garden::{
        TEXTURES,
        habitat::{FLORA_COUNT, sprites},
    };
    let ground = image::load_from_memory(TEXTURES[1]).unwrap().into_rgba8();
    let data = sprites(0., 0., false, [-1.; 3], [0., 1.]);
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
