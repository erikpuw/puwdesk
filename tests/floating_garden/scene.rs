use puwdesk::themes::floating_garden::scene::{
    PointerInput, Scene, SceneUniform, Sky as SkyLook, art_rect, scene_uv,
};
use puwdesk::themes::weather::{Kind, Weather};
use puwdesk::{
    audio::Cue,
    mood::{Sky, TimeOfDay},
};
use std::time::Duration;

#[test]
fn tree_releases_a_few_falling_leaves_and_reduced_motion_hides_them() {
    let mut scene = Scene::new();
    // No wind, so only the clicked leaves fall.
    scene.set_weather(Weather::starting(1, Kind::Clear));
    scene.click([0.63, 0.30]);
    // A repeated press during cooldown or while loot exists must not emit more leaves.
    scene.click([0.63, 0.30]);
    scene.update(Duration::from_millis(100), None);
    let first = scene.uniform(1920, 1080);
    let leaves: Vec<_> = first
        .particles
        .iter()
        .filter(|p| p[3] < 0. && p[2] > 0.)
        .collect();
    assert_eq!(leaves.len(), 4);
    for _ in 0..10 {
        scene.update(Duration::from_millis(100), None);
    }
    let later = scene.uniform(1920, 1080);
    for (before, after) in first.particles.iter().zip(later.particles) {
        if before[3] < 0. && before[2] > 0. {
            assert!(after[1] > before[1], "Leaf should drift downward");
        }
    }
    for _ in 0..60 {
        scene.update(Duration::from_millis(100), None);
    }
    assert!(
        scene
            .uniform(1920, 1080)
            .particles
            .iter()
            .all(|p| p[2] <= 0.)
    );

    let mut reduced = Scene::new();
    reduced.reduced_motion = true;
    reduced.click([0.63, 0.30]);
    assert!(
        reduced
            .uniform(1920, 1080)
            .particles
            .iter()
            .all(|p| p[2] <= 0.)
    );
    let mut toggled = Scene::new();
    toggled.click([0.63, 0.30]);
    toggled.reduced_motion = true;
    toggled.update(Duration::ZERO, None);
    assert!(
        toggled
            .uniform(1920, 1080)
            .particles
            .iter()
            .all(|p| p[2] <= 0.)
    );
}

#[test]
fn ambient_clock_advances_without_pointer_input() {
    let mut scene = Scene::new();
    for _ in 0..120 {
        scene.update(Duration::from_millis(50), None);
    }
    let uniform = scene.uniform(1920, 1080);
    assert!((uniform.canvas[2] - 6.).abs() < 0.001);
    assert_eq!(uniform.pointer, [0.5, 0.5, 0., 0.]);
}

#[test]
fn click_uses_bounded_reusable_particles_and_expired_particles_disappear() {
    let mut scene = Scene::new();
    // No wind, so no leaves appear after the click particles expire.
    scene.set_weather(Weather::starting(1, Kind::Clear));
    for _ in 0..100 {
        scene.click([0.5, 0.5]);
    }
    let data = scene.uniform(1920, 1080);
    let alive = data.particles.iter().filter(|p| p[2] > 0.).count();
    assert_eq!(alive, 96);
    for _ in 0..100 {
        scene.update(Duration::from_millis(50), None);
    }
    assert!(
        scene
            .uniform(1920, 1080)
            .particles
            .iter()
            .all(|p| p[2] <= 0.)
    );
    scene.click([0.2, 0.3]);
    assert!(
        scene
            .uniform(1920, 1080)
            .particles
            .iter()
            .any(|p| p[2] > 0.)
    );
}

#[test]
fn nonfinite_input_cannot_poison_gpu_uniforms() {
    let mut scene = Scene::new();
    scene.click([f32::NAN, f32::INFINITY]);
    scene.update(
        Duration::from_millis(16),
        Some(PointerInput {
            position: [f32::NAN, 0.5],
            velocity: [f32::INFINITY, 0.],
        }),
    );
    let u = scene.uniform(1920, 1080);
    assert!(u.particles.iter().all(|p| p[2] <= 0.));
    assert!(
        bytemuck::cast_slice::<SceneUniform, f32>(&[u])
            .iter()
            .all(|x| x.is_finite())
    );
}

#[test]
fn pointer_wind_decays_without_new_input() {
    let mut scene = Scene::new();
    scene.update(
        Duration::from_millis(16),
        Some(PointerInput {
            position: [0.5, 0.4],
            velocity: [2., 0.],
        }),
    );
    let wind = scene.uniform(1920, 1080).pointer[2];
    assert!(wind > 0.);
    for _ in 0..100 {
        scene.update(Duration::from_millis(50), None);
    }
    assert!(scene.uniform(1920, 1080).pointer[2].abs() < wind * 0.01);
}

#[test]
fn art_rests_on_the_bottom_edge_and_never_crops_the_island() {
    for (w, h) in [
        (1920, 1080),
        (2560, 1440),
        (3840, 2160),
        (2568, 768),
        (1920, 1200),
        (1080, 1920),
    ] {
        let art = art_rect(w, h);
        assert!(
            (art[1] + art[3] * 0.5 - h as f32).abs() < 0.01,
            "{w}x{h} floats off the bottom"
        );
        assert!(art[3] <= h as f32 + 0.01);
        // The island spans painting u 0.31..0.85; it must stay on screen.
        let [left, _] = scene_uv(w, h, [0., h as f32 - 1.]).unwrap();
        let [right, _] = scene_uv(w, h, [w as f32 - 1., h as f32 - 1.]).unwrap();
        assert!(left <= 0.31 && right >= 0.85, "{w}x{h} crops the island");
    }
    // 16:9 shows exactly the painting.
    assert_eq!(scene_uv(1920, 1080, [960., 540.]), Some([0.5, 0.5]));
    // Wide screens show sky beyond the painting's sides; tall screens show sky above it.
    let [left, _] = scene_uv(2568, 768, [0., 384.]).unwrap();
    assert!(left < -0.3);
    let [_, top] = scene_uv(1080, 1920, [540., 0.]).unwrap();
    assert!(top < -0.5);
}

#[test]
fn invalid_viewport_and_points_are_rejected() {
    assert!(scene_uv(0, 1080, [0., 0.]).is_none());
    assert!(scene_uv(1920, 1080, [-1., 20.]).is_none());
    assert!(scene_uv(1920, 1080, [f32::NAN, 20.]).is_none());
}

#[test]
fn the_garden_sounds_like_what_it_shows_and_tells_each_event_once() {
    let mut scene = Scene::new();
    scene.mood.time = TimeOfDay::Noon;
    scene.mood.sky = Sky::Clear;
    let play = |scene: &mut Scene, seconds: u32| {
        let mut cues = Vec::new();
        for _ in 0..seconds * 20 {
            scene.update(Duration::from_millis(50), None);
            cues.extend(scene.take_sounds().cues);
        }
        cues
    };
    assert_eq!(play(&mut scene, 60), []);
    let air = scene.take_sounds().air;
    assert_eq!((air.wind, air.rain, air.day), (0., 0., 1.));

    scene.click([0.63, 0.30]);
    assert_eq!(scene.take_sounds().cues, [Cue::Rustle]);
    assert_eq!(scene.take_sounds().cues, []);

    scene.mood.sky = Sky::Storm;
    let cues = play(&mut scene, 60);
    assert!(cues.contains(&Cue::Thunder));
    let air = scene.take_sounds().air;
    assert!(air.wind > 0.8 && air.rain == 1. && air.bees == 0.);

    // Shaken until something falls out of the tree and lands, with a softer bounce or two.
    scene.mood.sky = Sky::Clear;
    let mut landings = Vec::new();
    for _ in 0..200 {
        scene.click([0.63, 0.30]);
        landings.extend(play(&mut scene, 4).into_iter().filter_map(|cue| match cue {
            Cue::Drop(speed) => Some(speed),
            _ => None,
        }));
        if !landings.is_empty() {
            break;
        }
    }
    assert!((1..=4).contains(&landings.len()), "{landings:?}");
    assert!(
        landings[0] > 0.5 && landings.windows(2).all(|w| w[1] < w[0]),
        "{landings:?}"
    );
}

#[test]
fn only_layers_that_show_something_are_painted() {
    let mut scene = Scene::new();
    scene.set_weather(Weather::starting(1, Kind::Clear));
    let look = |scene: &Scene| {
        let data = scene.uniform(1920, 1080);
        (data.sky(), data.sun_shafts(), data.raining())
    };
    scene.mood.time = TimeOfDay::Noon;
    scene.update(Duration::from_millis(33), None);
    assert_eq!(look(&scene), (SkyLook::Day, true, false));
    scene.mood.time = TimeOfDay::Night;
    scene.update(Duration::from_millis(33), None);
    assert_eq!(look(&scene), (SkyLook::Night, false, false));

    // Lightning strikes within a minute of storm.
    scene.set_weather(Weather::starting(1, Kind::Storm));
    let mut struck = false;
    for _ in 0..1800 {
        scene.update(Duration::from_millis(33), None);
        assert!(look(&scene).2);
        struck |= scene.uniform(1920, 1080).bolt[2] >= 0. && look(&scene).0 == SkyLook::Rare;
    }
    assert!(struck);
    scene.reduced_motion = true;
    scene.update(Duration::from_millis(33), None);
    assert!(!look(&scene).2);
}
