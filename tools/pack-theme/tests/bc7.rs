use puwdesk::theme_pack::{Format, Pack};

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
