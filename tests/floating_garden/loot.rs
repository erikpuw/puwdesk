use puwdesk::themes::floating_garden::loot;

#[test]
fn catalog_has_100_distinct_cutouts_and_safe_hit_masks() {
    assert_eq!(loot::NAMES.len(), 100);
    let unique: std::collections::BTreeSet<_> = loot::NAMES.iter().collect();
    assert_eq!(unique.len(), 100);
    assert_eq!(loot::NAMES[35], "hao_hao");
    let image = image::load_from_memory(loot::ATLAS).unwrap().into_rgba8();
    assert_eq!(image.dimensions(), (1040, 1040));
    for kind in 0..100 {
        let mut opaque = 0;
        for y in 0..16 {
            for x in 0..16 {
                opaque += usize::from(loot::hit(
                    kind,
                    [(x as f32 + 0.5) / 16., (y as f32 + 0.5) / 16.],
                ));
            }
        }
        assert!(opaque > 0, "Missing item {kind}");
        assert!(!loot::hit(kind, [0., 0.]));
    }
    assert!(!loot::hit(100, [0.5, 0.5]));
    assert!(!loot::hit(0, [f32::NAN, 0.5]));
    assert!(loot::tree_hit([0.63, 0.30]));
    assert!(!loot::tree_hit([0.5, 0.80]));
}
