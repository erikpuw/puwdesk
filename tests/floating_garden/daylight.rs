use puwdesk::themes::floating_garden::daylight::lighting_at;

#[test]
fn windows_local_time_drives_day_twilight_and_moon() {
    let midnight = lighting_at(0);
    let noon = lighting_at(12 * 3600);
    assert_eq!(midnight[0], 0.);
    assert_eq!(midnight[2], 1.);
    assert_eq!(noon[0], 1.);
    assert_eq!(noon[2], 0.);
    for hour in [6, 18] {
        let light = lighting_at(hour * 3600);
        assert!(light[0] > 0. && light[0] < 1.);
        assert!(light[1] > 0.9);
    }
    for second in 0..86400 {
        let light = lighting_at(second);
        assert!(light.iter().all(|v| (0. ..=1.).contains(v)));
        if second > 0 {
            assert!((light[0] - lighting_at(second - 1)[0]).abs() < 0.002);
        }
    }
    assert_eq!(lighting_at(86400), midnight);
}

#[test]
fn fireflies_only_draw_at_night_and_leave_click_particle_capacity_unchanged() {
    use puwdesk::themes::floating_garden::scene::{FIREFLY_COUNT, Scene};
    use puwdesk::themes::floating_garden::weather::{Kind, Weather};
    let mut scene = Scene::new();
    // Fireflies shelter from rain, so this checks them under a clear sky.
    scene.set_weather(Weather::starting(1, Kind::Clear));
    let mut data = scene.uniform(1920, 1080);
    data.lighting = lighting_at(12 * 3600);
    assert_eq!(data.particle_instances(), 0);
    data.lighting = lighting_at(0);
    assert_eq!(data.particle_instances(), 96 + FIREFLY_COUNT);
    data.canvas[3] = 1.;
    assert_eq!(data.particle_instances(), 0);
    data.particles[0][2] = 1.;
    assert_eq!(data.particle_instances(), 96);
    data.canvas[3] = 0.;
    assert_eq!(data.particle_instances(), 96 + FIREFLY_COUNT);
    data.lighting = lighting_at(12 * 3600);
    assert_eq!(data.particle_instances(), 96);
}

#[test]
fn approaching_fireflies_hides_only_the_nearby_group_and_leaving_restores_it() {
    use puwdesk::themes::floating_garden::daylight::fade_firefly_groups;
    let mut visibility = [1.; 3];
    for _ in 0..10 {
        fade_firefly_groups(&mut visibility, 0.05, Some([0.60, 0.30]));
    }
    assert!(visibility[0] < 0.01);
    assert!(visibility[1] > 0.99 && visibility[2] > 0.99);
    for _ in 0..25 {
        fade_firefly_groups(&mut visibility, 0.05, Some([0.1, 0.9]));
    }
    assert!(visibility.iter().all(|v| *v > 0.99));
    for _ in 0..10 {
        fade_firefly_groups(&mut visibility, 0.05, Some([0.71, 0.69]));
    }
    assert!(visibility[2] < 0.01 && visibility[0] > 0.99);
    for _ in 0..25 {
        fade_firefly_groups(&mut visibility, 0.05, None);
    }
    assert!(visibility.iter().all(|v| *v > 0.99));
}

#[test]
fn animals_are_either_visible_or_gone_through_most_of_dusk() {
    use puwdesk::themes::floating_garden::daylight::{animal_visibility, lighting_at};
    assert_eq!(animal_visibility(0.), 0.);
    assert_eq!(animal_visibility(1.), 1.);
    // Walk the evening minute by minute: half-transparent animals last only a few minutes.
    let ghost_minutes = (17 * 60..21 * 60)
        .filter(|minute| {
            let visible = animal_visibility(lighting_at(minute * 60)[0]);
            visible > 0.05 && visible < 0.95
        })
        .count();
    assert!(
        ghost_minutes <= 6,
        "Ghost birds for {ghost_minutes} minutes"
    );
}
