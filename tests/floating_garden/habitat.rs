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
        let mut time = -initial[0] + 14.01;
        for _ in 0..8 {
            wildlife.update(time);
            let wait = -wildlife.phases(time)[0];
            assert!((25. ..=90.).contains(&wait));
            intervals.push(wait.to_bits());
            time += wait + 14.01;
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
    for time in [3., 4., 13., 14.] {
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
fn waterfall_source_is_fixed_and_reduced_motion_keeps_the_water_visible() {
    let initial = sprites(0., 0., false);
    let later = sprites(20., 0.02, false);
    assert_eq!(initial[15].bounds, later[15].bounds);
    assert_eq!(initial[15].atlas[0], 16.);
    assert_eq!(sprites(20., 0.02, true)[15].atlas[2], 1.);
}

#[test]
fn bee_lands_on_the_moving_flower_and_bird_visits_only_sometimes() {
    for time in [10., 12., 14.] {
        let data = sprites(time, 0.01, false);
        let flower = sprite_point(&data[5], [0.5, 0.42]);
        let bee = data[14];
        assert_eq!(bee.atlas[0], 15.);
        assert_eq!([bee.bounds[0], bee.bounds[1]], flower);
        assert_eq!(data[12].atlas[0], 10.);
    }
    for time in [0., 30., 45.] {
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
    let arriving = habitat::sprites(0., 0., false, [0., -1., -1.], wide)[12];
    assert!(
        arriving.bounds[0] < wide[0],
        "Bird pops in mid-sky: {}",
        arriving.bounds[0]
    );
    let leaving = habitat::sprites(0., 0., false, [13.99, -1., -1.], wide)[12];
    assert!(
        leaving.bounds[0] > wide[1],
        "Bird vanishes mid-sky: {}",
        leaving.bounds[0]
    );
}
