use puwdesk::themes::floating_garden::{
    TEXTURES,
    scene::Scene,
    sky::{ATLAS_SIZE, Events, SLOTS, layers, sun_rect},
};
use std::time::Duration;

fn slots(data: &[[f32; 4]; SLOTS * 2]) -> impl Iterator<Item = ([f32; 4], [f32; 4])> + '_ {
    (0..SLOTS)
        .map(|i| (data[i * 2], data[i * 2 + 1]))
        .filter(|(rect, _)| rect[2] > 0.)
}

#[test]
fn atlas_matches_the_packed_rectangles_and_every_slot_has_art() {
    let atlas = image::load_from_memory(TEXTURES[7]).unwrap().into_rgba8();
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

#[test]
fn clouds_drift_left_wrap_inside_the_visible_span_and_freeze_for_reduced_motion() {
    let span = [-0.4, 1.4];
    let start = layers(0., span, false);
    let later = layers(30., span, false);
    let mut drifted = 0;
    for ((a, _), (b, _)) in slots(&start).zip(slots(&later)) {
        drifted += usize::from(b[0] < a[0]);
    }
    assert!(drifted >= 10, "Clouds must move left, not sway");
    for tick in 0..2000 {
        let data = layers(tick as f32 * 7.3, span, false);
        for (rect, _) in slots(&data) {
            assert!(rect.iter().all(|v| v.is_finite()));
            assert!(rect[0] + rect[2] >= span[0] - 0.04 && rect[0] <= span[1] + 0.04);
            assert!((-0.03..=0.63).contains(&rect[1]));
        }
    }
    assert_eq!(layers(500., span, true), layers(0., span, true));
}

#[test]
fn wide_screens_get_extra_clouds_and_the_first_frame_matches_the_painting() {
    let narrow = slots(&layers(0., [0., 1.], false)).count();
    let wide = slots(&layers(0., [-0.45, 1.45], false)).count();
    assert!(wide > narrow, "{wide} <= {narrow}");
    let first = layers(0., [0., 1.], false);
    // The big painted cloud starts where the painting put it.
    let big = first[(6 + 2) * 2];
    assert!((big[0] - 832. / 1672.).abs() < 1e-5 && big[1].abs() < 1e-5);
}

#[test]
fn meteors_and_comets_only_appear_at_night_and_stay_finite() {
    let mut day = Events::new(7);
    for tick in 0..20_000 {
        let time = tick as f32 * 0.5;
        day.update(time, 0., false);
        let (meteor, _, comet) = day.uniform(time);
        assert_eq!((meteor[3], comet), (-1., -1.));
    }
    let mut night = Events::new(7);
    let (mut meteors, mut comets) = (0, 0);
    for tick in 0..20_000 {
        let time = tick as f32 * 0.5;
        night.update(time, 1., false);
        let (meteor, path, comet) = night.uniform(time);
        assert!(meteor.iter().chain(&path).all(|v| v.is_finite()));
        meteors += usize::from((0. ..=1.).contains(&meteor[3]));
        comets += usize::from((0. ..=1.).contains(&comet));
    }
    assert!(meteors > 0 && comets > 0);
    let mut reduced = Events::new(7);
    for tick in 0..20_000 {
        let time = tick as f32 * 0.5;
        reduced.update(time, 1., true);
        assert_eq!(reduced.uniform(time).0[3], -1.);
    }
}

#[test]
fn island_drift_moves_plants_with_the_ground_and_reduced_motion_holds_still() {
    let mut scene = Scene::new();
    let rest = scene.uniform(1920, 1080);
    for _ in 0..19 {
        scene.update(Duration::from_millis(100), None);
    }
    let moved = scene.uniform(1920, 1080);
    assert!(moved.island[1].abs() > 0.001);
    let shift = moved.sprites[0].bounds[1] - rest.sprites[0].bounds[1];
    assert!((shift - (moved.island[1] - rest.island[1])).abs() < 1e-6);
    let mut still = Scene::new();
    still.reduced_motion = true;
    still.update(Duration::from_millis(1900), None);
    assert_eq!(still.uniform(1920, 1080).island[..2], [0., 0.]);
}
