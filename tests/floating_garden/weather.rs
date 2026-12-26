use puwdesk::{
    mood::Sky,
    themes::weather::{CHANGE, FLASH_GAP, Kind, QUICK_CHANGE, Weather},
};

#[test]
fn spells_last_eight_to_twenty_minutes_and_every_kind_comes_round() {
    for (start, kinds) in [
        (Weather::new as fn(u32) -> Weather, "Clear Rain Storm Windy"),
        (Weather::with_fog, "Clear Fog Rain Storm"),
    ] {
        assert_eq!(kinds_of_a_long_run(start), kinds);
    }
}
fn kinds_of_a_long_run(start: fn(u32) -> Weather) -> String {
    let mut seen = std::collections::BTreeSet::new();
    let mut changes = Vec::new();
    for seed in 1..=8u32 {
        let mut weather = start(seed.wrapping_mul(0x9e3779b9));
        let mut kind = weather.kind();
        let mut since = 0.;
        for tick in 0..(12 * 3600) {
            let time = tick as f32;
            weather.update(time, false);
            if weather.kind() != kind {
                changes.push(time - since);
                kind = weather.kind();
                since = time;
            }
            seen.insert(format!("{:?}", weather.kind()));
        }
    }
    // Two spells in a row may be the same kind, so a change can span several spells; the first
    // gap is cut short by the start of the run.
    assert!(
        changes.iter().skip(1).all(|gap| *gap >= 479.),
        "{changes:?}"
    );
    Vec::from_iter(seen).join(" ")
}

#[test]
fn spells_cross_fade_over_a_minute_without_jumps() {
    let mut weather = Weather::starting(7, Kind::Clear);
    let mut last = weather.levels(0.);
    for tick in 1..(6 * 3600 * 10) {
        let time = tick as f32 * 0.1;
        weather.update(time, false);
        let now = weather.levels(time);
        for (a, b) in last.iter().zip(now) {
            assert!((a - b).abs() <= 0.1 / CHANGE * 1.6, "jump at {time}s");
            assert!((0. ..=1.).contains(&b));
        }
        last = now;
    }
}

#[test]
fn lightning_only_strikes_in_storms_and_stays_rare() {
    let mut weather = Weather::starting(3, Kind::Storm);
    let mut strikes = Vec::new();
    let mut was_lit = false;
    for tick in 0..(400 * 20) {
        let time = tick as f32 / 20.;
        weather.update(time, false);
        let lit = weather.flash(time, false) > 0.;
        let bolt = weather.bolt(time, false)[2] >= 0.;
        assert!(!lit || bolt, "flash without a bolt at {time}s");
        if bolt && !was_lit {
            strikes.push(time);
        }
        was_lit = bolt;
        assert_eq!(weather.flash(time, true), 0.);
        assert!(weather.bolt(time, true)[2] < 0.);
    }
    assert!(strikes.len() >= 3, "{strikes:?}");
    assert!(
        strikes.windows(2).all(|w| w[1] - w[0] >= FLASH_GAP.0),
        "{strikes:?}"
    );

    let mut calm = Weather::starting(3, Kind::Clear);
    for tick in 0..(400 * 20) {
        let time = tick as f32 / 20.;
        calm.update(time, false);
        if calm.kind() == Kind::Clear && calm.levels(time)[2] == 0. {
            assert_eq!(calm.flash(time, false), 0.);
        }
    }
}

#[test]
fn reduced_motion_never_flashes_even_in_a_storm() {
    let mut weather = Weather::starting(11, Kind::Storm);
    for tick in 0..(600 * 10) {
        let time = tick as f32 / 10.;
        weather.update(time, true);
        assert_eq!(weather.flash(time, true), 0.);
        assert_eq!(weather.flash(time, false), 0.);
    }
}

#[test]
fn chosen_weather_arrives_smoothly_and_stays_until_the_cycle_returns() {
    let mut weather = Weather::starting(5, Kind::Clear);
    let mut last = weather.levels(0.);
    for tick in 1..(3 * 3600 * 10) {
        let time = tick as f32 * 0.1;
        // The choice changes again before the first one has settled.
        let sky = if time < 2. { Sky::Rain } else { Sky::Storm };
        weather.choose(sky, time);
        weather.update(time, false);
        let now = weather.levels(time);
        for (a, b) in last.iter().zip(now) {
            assert!((a - b).abs() <= 0.1 / QUICK_CHANGE * 1.6, "jump at {time}s");
        }
        if time > 2. + QUICK_CHANGE {
            assert_eq!(weather.kind(), Kind::Storm);
            assert_eq!(now[2], 1.);
        }
        last = now;
    }
    let mut kinds = std::collections::BTreeSet::new();
    for tick in (3 * 3600)..(15 * 3600) {
        weather.choose(Sky::Auto, tick as f32);
        weather.update(tick as f32, false);
        kinds.insert(format!("{:?}", weather.kind()));
    }
    assert!(kinds.len() > 1);
}
