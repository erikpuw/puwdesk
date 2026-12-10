use puwdesk::themes::floating_garden::{
    game::{Action, Game},
    habitat,
};

fn world() -> [habitat::SpriteUniform; habitat::SPRITE_COUNT] {
    habitat::sprites(10., 0., false, [5., 5., 5.], 7, [0., 1.])
}

#[test]
fn tree_press_compresses_rebounds_and_settles_without_repeat_impulses() {
    let mut game = Game::default();
    let mut seed = 1;
    assert_eq!(game.press([0.63, 0.30], &world(), &mut seed), Action::Tree);
    let mut peak = 0f32;
    let mut rebound = 0f32;
    for _ in 0..360 {
        game.update(1. / 120., None, false);
        peak = peak.max(game.shake());
        rebound = rebound.min(game.shake());
    }
    assert!(
        (0.015..0.06).contains(&peak),
        "Invisible or excessive compression: {peak}"
    );
    assert!(rebound < -0.002, "Spring must rebound: {rebound}");
    assert!(game.shake().abs() < 0.0002, "Spring did not settle");
}

fn drop_item(game: &mut Game, seed: &mut u32) {
    for _ in 0..100 {
        game.press([0.63, 0.30], &world(), seed);
        if game.item().is_some() {
            return;
        }
        game.update(0.4, None, false);
    }
    panic!("No loot after 100 attempts");
}

#[test]
fn tree_can_miss_and_locks_until_the_only_item_expires() {
    let mut drops = 0;
    let mut misses = 0;
    for index in 1u32..=100 {
        let mut game = Game::default();
        let mut seed = index.wrapping_mul(0x9e3779b9);
        game.press([0.63, 0.30], &world(), &mut seed);
        if game.item().is_some() {
            drops += 1;
        } else {
            misses += 1;
        }
    }
    assert!(drops > 0 && misses > 0);
    let mut game = Game::default();
    let mut seed = 54;
    drop_item(&mut game, &mut seed);
    let kind = game.item().unwrap().kind;
    assert_eq!(
        game.press([0.63, 0.30], &world(), &mut seed),
        Action::TreeLocked
    );
    assert_eq!(game.item().unwrap().kind, kind);
    for _ in 0..610 {
        game.update(0.05, None, false);
    }
    assert!(game.item().is_none());
}

#[test]
fn touch_resets_idle_lifetime_and_throw_releases_tree() {
    let mut game = Game::default();
    let mut seed = 53;
    drop_item(&mut game, &mut seed);
    for _ in 0..400 {
        game.update(0.05, None, false);
    }
    let point = game.item().unwrap().position;
    assert_eq!(game.press(point, &world(), &mut seed), Action::Grab);
    for _ in 0..600 {
        game.update(0.05, Some(point), false);
    }
    assert!(game.item().is_some() && game.item().unwrap().idle == 0.);
    game.release(None);
    assert!(!game.dragging());
    for _ in 0..280 {
        game.update(0.05, None, false);
    }
    assert!(game.item().is_some() && game.item().unwrap().idle < 15.);
    for _ in 0..340 {
        game.update(0.05, None, false);
    }
    assert!(game.item().is_none());
    game.cancel_drag();
    assert!(!game.dragging());
}

#[test]
fn loot_lands_with_large_steps_and_drag_throw_clears_the_single_slot() {
    let mut game = Game::default();
    let mut seed = 53;
    drop_item(&mut game, &mut seed);
    for _ in 0..20 {
        game.update(0.4, None, false);
    }
    let point = game.item().unwrap().position;
    assert!((0.49..0.64).contains(&point[1]));
    for _ in 0..10 {
        game.update(0.1, None, false);
    }
    assert!((game.item().unwrap().position[1] - point[1]).abs() < 0.002);
    assert_eq!(game.press(point, &world(), &mut seed), Action::Grab);
    game.update(0.05, Some([point[0] + 0.20, point[1] - 0.05]), false);
    game.release(None);
    for _ in 0..30 {
        game.update(0.1, None, false);
    }
    assert!(game.item().is_none());
    assert_ne!(
        game.press([0.63, 0.30], &world(), &mut seed),
        Action::TreeLocked
    );
}

#[test]
fn reduced_motion_keeps_item_rotation_and_picking_in_agreement() {
    use puwdesk::themes::floating_garden::loot;
    let mut game = Game::default();
    let mut seed = 53;
    drop_item(&mut game, &mut seed);
    game.update(0.2, None, false);
    game.update(0., None, true);
    let mut sprites = world();
    game.apply(&mut sprites, 0., false, [0., 1.]);
    assert_eq!(sprites[16].pivot[2], 0.);
    let item = *game.item().unwrap();
    let local = (0..256)
        .map(|p| [((p % 16) as f32 + 0.5) / 16., ((p / 16) as f32 + 0.5) / 16.])
        .find(|point| loot::hit(item.kind, *point))
        .unwrap();
    let point = [
        item.position[0] + (local[0] - 0.5) * 0.045,
        item.position[1] + (local[1] - 0.5) * 0.080,
    ];
    assert_eq!(game.press(point, &sprites, &mut seed), Action::Grab);
}

#[test]
fn visible_animals_react_and_repeated_bee_pokes_create_a_bounded_swarm() {
    let mut game = Game::default();
    let mut seed = 78;
    let mut sprites = world();
    assert_eq!(
        game.press(
            [sprites[12].bounds[0], sprites[12].bounds[1] - 0.02],
            &sprites,
            &mut seed
        ),
        Action::Bird
    );
    let point = [sprites[14].bounds[0], sprites[14].bounds[1] - 0.01];
    for _ in 0..3 {
        assert_eq!(game.press(point, &sprites, &mut seed), Action::Bee);
    }
    assert_eq!(game.press(point, &sprites, &mut seed), Action::Swarm);
    sprites = habitat::sprites(10., 0., false, [-1.; 3], 7, [0., 1.]);
    game.apply(&mut sprites, 0., false, [0., 1.]);
    assert!(sprites[12].bounds[2] > 0. && sprites[12].atlas[2] > 0.);
    assert_eq!(
        sprites[17..25].iter().filter(|s| s.atlas[2] > 0.).count(),
        8
    );
    sprites[12].atlas[2] = 0.;
    sprites[14].atlas[2] = 0.;
    let mut hidden_game = Game::default();
    assert_ne!(hidden_game.press(point, &sprites, &mut seed), Action::Bee);
}

#[test]
fn startled_bird_flies_past_the_visible_sky_edge_on_wide_screens() {
    let wide = [-0.6, 1.6];
    let mut game = Game::default();
    let mut seed = 1;
    let mut sprites = habitat::sprites(10., 0., false, [5., 5., 5.], 7, wide);
    let point = [sprites[12].bounds[0], sprites[12].bounds[1] - 0.02];
    assert_eq!(game.press(point, &sprites, &mut seed), Action::Bird);
    for _ in 0..24 {
        game.update(0.1, None, false);
    }
    game.apply(&mut sprites, 0., false, wide);
    assert!(
        sprites[12].bounds[0] > wide[1],
        "Bird fades out mid-sky: {}",
        sprites[12].bounds[0]
    );
}
