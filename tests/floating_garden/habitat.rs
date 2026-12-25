use puwdesk::themes::floating_garden::habitat::{
    self, FLORA_COUNT, SPRITE_COUNT, SpriteUniform, Wildlife, sprite_point,
};

// Fixed arrival times are a test fixture; production uses the randomized Wildlife schedule.
fn sprites(time: f32, wind: f32, reduced: bool) -> [SpriteUniform; SPRITE_COUNT] {
    habitat::sprites(
        time,
        wind,
        reduced,
        [time - 6., time - 2., time - 5.],
        7,
        [0., 1.],
    )
}

#[test]
fn wildlife_reschedules_independently_with_varying_gaps_and_orders() {
    let mut orders = std::collections::BTreeSet::new();
    for index in 1u32..=32 {
        let mut wildlife = Wildlife::new(index.wrapping_mul(0x9e3779b9));
        let initial = wildlife.phases(0.);
        assert!(initial.iter().all(|p| (-30. ..=-4.).contains(p)));
        let mut order = [0, 1, 2];
        order.sort_by(|a, b| initial[*b].partial_cmp(&initial[*a]).unwrap());
        orders.insert(order);
        let mut intervals = Vec::new();
        let mut time = -initial[0] + habitat::VISITS[0] + 0.01;
        for _ in 0..8 {
            wildlife.update(time);
            let wait = -wildlife.phases(time)[0];
            assert!((25. ..=90.).contains(&wait));
            intervals.push(wait.to_bits());
            time += wait + habitat::VISITS[0] + 0.01;
        }
        assert!(intervals.windows(2).any(|v| v[0] != v[1]));
    }
    assert!(
        orders.len() > 1,
        "Species must not always arrive in the same order"
    );
}

#[test]
fn plant_roots_stay_fixed_while_free_ends_move() {
    let still = sprites(0., 0., false);
    let gust = sprites(8., 0.02, false);
    let mut moving = 0;
    for index in 0..FLORA_COUNT {
        let a = still[index];
        let b = gust[index];
        assert_eq!(a.bounds, b.bounds);
        assert_eq!(
            sprite_point(&a, [a.pivot[0], a.pivot[1]]),
            [a.bounds[0], a.bounds[1]]
        );
        assert_eq!(
            sprite_point(&b, [b.pivot[0], b.pivot[1]]),
            [b.bounds[0], b.bounds[1]]
        );
        moving += usize::from(a.atlas[3] != b.atlas[3]);
    }
    assert_eq!(moving, FLORA_COUNT);
}

#[test]
fn butterfly_faces_its_direction_of_flight_on_arrival_and_departure() {
    for time in [3., 4., 16., 17.] {
        let before = sprites(time, 0., false)[13];
        let after = sprites(time + 0.05, 0., false)[13];
        let velocity_x = after.bounds[0] - before.bounds[0];
        assert!(
            velocity_x * before.atlas[1] > 0.,
            "Butterfly flies backwards at {time}s"
        );
    }
}

#[test]
fn visitors_fly_slowly_enough_for_thirty_frames_a_second_and_ease_their_wings() {
    for (index, tiles) in [(0, [8., 9.]), (1, [12., 13.]), (2, [11., 14.])] {
        let mut last: Option<SpriteUniform> = None;
        let mut between = 0;
        for frame in 0..(habitat::VISITS[index] * 30.) as u32 {
            let phase = frame as f32 / 30.;
            let mut phases = [-1.; 3];
            phases[index] = phase;
            let animal = habitat::sprites(phase, 0., false, phases, 7, [0., 1.])[12 + index];
            if animal.pivot[3] > 0. {
                assert_eq!([animal.atlas[0], animal.pivot[3].floor()], tiles);
                between += usize::from((0.1..0.9).contains(&animal.pivot[3].fract()));
                if let Some(before) = last {
                    let step = (animal.bounds[0] - before.bounds[0]).abs() * 1920.;
                    assert!(
                        step < 9.,
                        "{index}: moves {step} pixels in one frame at {phase}s"
                    );
                }
                last = Some(animal);
            } else {
                last = None;
            }
        }
        assert!(
            between > 40,
            "{index}: wings snap between pictures ({between})"
        );
    }
}

#[test]
fn plants_sway_visibly_even_without_a_gust() {
    let tips: Vec<f32> = (0..300)
        .map(|frame| sprites(frame as f32 / 30., 0., false)[0].atlas[3] * 1920.)
        .collect();
    let reach = tips.iter().copied().fold(f32::MIN, f32::max);
    assert!(reach > 3., "only {reach} pixels");
    let fastest = tips
        .windows(2)
        .map(|t| (t[1] - t[0]).abs())
        .fold(0., f32::max);
    assert!(fastest < 2., "jerks by {fastest} pixels in one frame");
}

#[test]
fn waterfall_source_is_fixed_and_reduced_motion_keeps_the_water_visible() {
    let initial = sprites(0., 0., false);
    let later = sprites(20., 0.02, false);
    assert_eq!(initial[15].bounds, later[15].bounds);
    assert_eq!(initial[15].atlas[0], 16.);
    assert_eq!(sprites(20., 0.02, true)[15].atlas[2], 1.);
}

#[test]
fn bee_lands_on_the_moving_flower_and_bird_visits_only_sometimes() {
    for time in [14., 16., 17.] {
        let data = sprites(time, 0.01, false);
        let flower = sprite_point(&data[5], [0.5, 0.42]);
        let bee = data[14];
        assert_eq!(bee.atlas[0], 15.);
        assert_eq!([bee.bounds[0], bee.bounds[1]], flower);
        assert_eq!(data[12].atlas[0], 10.);
    }
    for time in [0., 40., 45.] {
        assert_eq!(sprites(time, 0., false)[12].atlas[2], 0.);
    }
}

#[test]
fn reduced_motion_stops_flexing_and_wildlife_and_all_frames_remain_finite() {
    for tick in 0..1000 {
        let time = tick as f32 * 0.37;
        let data = sprites(time, 0.025, false);
        assert!(
            bytemuck::cast_slice::<_, f32>(&data)
                .iter()
                .all(|v| v.is_finite())
        );
        assert!(data.iter().all(|s| (0. ..=16.).contains(&s.atlas[0])));
        let reduced = sprites(time, 0.025, true);
        assert!(reduced[..FLORA_COUNT].iter().all(|s| s.atlas[3] == 0.));
        assert!(
            reduced[FLORA_COUNT..FLORA_COUNT + 3]
                .iter()
                .all(|s| s.atlas[2] == 0.)
        );
    }
}

#[test]
fn bird_enters_and_leaves_beyond_the_visible_sky_on_wide_screens() {
    let wide = [-0.6, 1.6];
    let arriving = habitat::sprites(0., 0., false, [0., -1., -1.], 7, wide)[12];
    assert!(
        arriving.bounds[0] < wide[0],
        "Bird pops in mid-sky: {}",
        arriving.bounds[0]
    );
    let leaving = habitat::sprites(
        0.,
        0.,
        false,
        [habitat::VISITS[0] - 0.01, -1., -1.],
        7,
        wide,
    )[12];
    assert!(
        leaving.bounds[0] > wide[1],
        "Bird vanishes mid-sky: {}",
        leaving.bounds[0]
    );
}

#[test]
fn bird_hops_and_pecks_on_the_grass_and_never_jumps_between_frames() {
    for seed in [1u32, 7, 99, 12345, 0xdead_beef] {
        let mut hopped = false;
        let mut pecked = false;
        let mut last: Option<SpriteUniform> = None;
        let mut tick = 0;
        while tick as f32 / 60. < habitat::VISITS[0] {
            let phase = tick as f32 / 60.;
            let bird = habitat::sprites(100., 0., false, [phase, -1., -1.], seed, [0., 1.])[12];
            if bird.atlas[0] == 10. {
                assert!(
                    (0.53..=0.595).contains(&bird.bounds[0]),
                    "{seed}: off the grass"
                );
                assert!(
                    (0.55..=0.566).contains(&bird.bounds[1]),
                    "{seed}: floats away"
                );
                assert!(
                    bird.pivot[2] * bird.atlas[1] >= 0.,
                    "{seed}: pecks backwards"
                );
                pecked |= bird.pivot[2].abs() > 0.4;
            }
            if let Some(before) = last {
                let step = (bird.bounds[0] - before.bounds[0]).abs()
                    + (bird.bounds[1] - before.bounds[1]).abs();
                assert!(step < 0.02, "{seed}: jump of {step} at {phase}s");
                if before.atlas[0] == 10. && bird.atlas[0] == 10. {
                    let moved = bird.bounds[0] - before.bounds[0];
                    hopped |= moved.abs() > 0.;
                    assert!(moved * bird.atlas[1] >= 0., "{seed}: hops backwards");
                }
            }
            last = Some(bird);
            tick += 1;
        }
        assert!(pecked, "{seed}: never pecks");
        assert!(hopped, "{seed}: never hops");
    }
}
