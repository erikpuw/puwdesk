use puwdesk::theme_pack::{Format, Pack};

#[test]
fn alpha_dust_is_removed_while_soft_and_solid_edges_keep_their_order() {
    let mut image = image::RgbaImage::from_fn(5, 1, |x, _| {
        image::Rgba([200, 200, 200, [0, 9, 16, 128, 255][x as usize]])
    });
    puwdesk_pack::drop_alpha_dust(&mut image);
    let alpha: Vec<u8> = image.pixels().map(|p| p[3]).collect();
    assert_eq!(&alpha[..3], &[0, 0, 0]);
    assert!(alpha[3] > 100 && alpha[3] < 128);
    assert_eq!(alpha[4], 255);
}

#[test]
fn transparent_pixels_take_neighbour_colour_but_stay_transparent() {
    let mut image = image::RgbaImage::from_pixel(4, 1, image::Rgba([0, 0, 0, 0]));
    image.put_pixel(0, 0, image::Rgba([200, 220, 240, 255]));
    puwdesk_pack::bleed_into_transparent(&mut image, 2);
    assert_eq!(image.get_pixel(1, 0).0, [200, 220, 240, 0]);
    assert_eq!(image.get_pixel(2, 0).0, [200, 220, 240, 0]);
    // Beyond the bleed distance nothing is touched.
    assert_eq!(image.get_pixel(3, 0).0, [0, 0, 0, 0]);
}

#[test]
fn unaligned_art_is_scaled_to_whole_blocks_with_a_full_mip_chain() {
    let image = image::RgbaImage::from_fn(10, 6, |x, y| {
        image::Rgba([x as u8 * 20, y as u8 * 30, 90, 255])
    });
    let texture = puwdesk_pack::bc7_texture("test", &image);
    assert_eq!((texture.width, texture.height), (12, 8));
    assert_eq!(texture.format, Format::Bc7Srgb);
    // 12x8, 6x4, 3x2, 1x1
    assert_eq!(texture.mips.len(), 4);
    let pack = Pack {
        theme: "test".into(),
        textures: vec![texture],
        shaders: Vec::new(),
    };
    assert_eq!(Pack::decode(&pack.encode().unwrap()).unwrap(), pack);
}
