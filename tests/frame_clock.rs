use puwdesk::frame_clock::FrameClock;
use std::time::{Duration, Instant};

#[test]
fn message_storm_cannot_exceed_frame_budget() {
    let now = Instant::now();
    let mut clock = FrameClock::new(now);
    let frames = (0..1000)
        .filter(|ms| {
            clock
                .tick(now + Duration::from_millis(*ms), true, false)
                .is_some()
        })
        .count();
    assert!((29..=31).contains(&frames), "30 FPS expected, got {frames}");
}

#[test]
fn pause_disables_timer_and_resume_does_not_catch_up() {
    let now = Instant::now();
    let mut clock = FrameClock::new(now);
    assert!(clock.tick(now, true, false).is_some());
    assert!(
        clock
            .tick(now + Duration::from_secs(1), false, false)
            .is_none()
    );
    assert_eq!(clock.wait(now, false), None);
    let resumed = clock
        .tick(now + Duration::from_secs(3600), true, false)
        .unwrap();
    assert_eq!(resumed, Duration::ZERO);
}

#[test]
fn interaction_has_sixty_frame_budget() {
    let now = Instant::now();
    let mut clock = FrameClock::new(now);
    let frames = (0..1000)
        .filter(|ms| {
            clock
                .tick(now + Duration::from_millis(*ms), true, true)
                .is_some()
        })
        .count();
    assert!((58..=61).contains(&frames), "60 FPS expected, got {frames}");
}
