use std::time::{Duration, Instant};

pub struct FrameClock {
    next: Instant,
    previous: Instant,
    was_running: bool,
}
impl FrameClock {
    pub fn new(now: Instant) -> Self {
        Self {
            next: now,
            previous: now,
            was_running: false,
        }
    }
    pub fn tick(&mut self, now: Instant, running: bool, interactive: bool) -> Option<Duration> {
        if !running {
            self.was_running = false;
            return None;
        }
        if !self.was_running {
            self.previous = now;
            self.next = now;
            self.was_running = true;
        }
        if now < self.next {
            return None;
        }
        let dt = now
            .saturating_duration_since(self.previous)
            .min(Duration::from_millis(100));
        self.previous = now;
        self.next = now + Duration::from_secs_f64(1. / if interactive { 60. } else { 30. });
        Some(dt)
    }
    pub fn wait(&self, now: Instant, running: bool) -> Option<Duration> {
        running.then(|| self.next.saturating_duration_since(now))
    }
}
