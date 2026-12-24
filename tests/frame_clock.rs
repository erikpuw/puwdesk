use puwdesk::frame_clock::FrameClock;
use std::time::{Duration, Instant};

#[test]
fn message_storm_cannot_exceed_frame_budget() {
    let now = Instant::now();
    let mut clock = FrameClock::new(now);
    let frames = (0..1000)
        .filter(|ms| clock.tick(now + Duration::from_millis(*ms), true).is_some())
        .count();
    assert!((58..=61).contains(&frames), "60 FPS expected, got {frames}");
}

#[test]
fn a_heavier_theme_runs_at_half_the_rate() {
    let now = Instant::now();
    let mut clock = FrameClock::new(now);
    clock.set_rate(30);
    let frames = (0..1000)
        .filter(|ms| clock.tick(now + Duration::from_millis(*ms), true).is_some())
        .count();
    assert!((29..=31).contains(&frames), "30 FPS expected, got {frames}");
}

#[test]
fn pause_disables_timer_and_resume_does_not_catch_up() {
    let now = Instant::now();
    let mut clock = FrameClock::new(now);
    assert!(clock.tick(now, true).is_some());
    assert!(clock.tick(now + Duration::from_secs(1), false).is_none());
    assert_eq!(clock.wait(now, false), None);
    let resumed = clock.tick(now + Duration::from_secs(3600), true).unwrap();
    assert_eq!(resumed, Duration::ZERO);
}

#[test]
fn small_oversleep_does_not_accumulate_into_a_lower_frame_rate() {
    let start = Instant::now();
    let mut now = start;
    let mut clock = FrameClock::new(start);
    assert!(clock.tick(now, true).is_some());
    for _ in 0..59 {
        now += clock.wait(now, true).unwrap() + Duration::from_millis(2);
        assert!(clock.tick(now, true).is_some());
    }
    assert!(now.duration_since(start) < Duration::from_millis(1020));
}

#[test]
fn a_long_stall_drops_missed_frames_instead_of_rendering_a_burst() {
    let start = Instant::now();
    let mut clock = FrameClock::new(start);
    clock.tick(start, true).unwrap();
    let delayed = start + Duration::from_millis(250);
    clock.tick(delayed, true).unwrap();
    assert!(clock.tick(delayed, true).is_none());
    assert!(clock.wait(delayed, true).unwrap() >= Duration::from_millis(16));
}
