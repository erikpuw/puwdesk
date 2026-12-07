use std::time::{Duration, Instant};
use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};

pub fn fade_firefly_groups(visibility: &mut [f32; 3], dt: f32, point: Option<[f32; 2]>) {
    let point = point.filter(|point| point.iter().all(|v| v.is_finite()));
    let areas = [
        [0.43, 0.19, 0.77, 0.42],
        [0.35, 0.50, 0.56, 0.65],
        [0.62, 0.59, 0.80, 0.81],
    ];
    for (opacity, area) in visibility.iter_mut().zip(areas) {
        let nearby = point.is_some_and(|p| {
            p[0] >= area[0] - 0.025
                && p[0] <= area[2] + 0.025
                && p[1] >= area[1] - 0.025
                && p[1] <= area[3] + 0.025
        });
        let target = if nearby { 0. } else { 1. };
        let rate = if nearby { 14. } else { 5. };
        *opacity += (target - *opacity) * (1. - (-dt.clamp(0., 0.1) * rate).exp());
    }
}

pub fn lighting_at(local_seconds: u32) -> [f32; 4] {
    let fraction = (local_seconds % 86400) as f32 / 86400.;
    let elevation = ((fraction - 0.25) * std::f32::consts::TAU).sin();
    let transition = ((elevation + 0.16) / 0.36).clamp(0., 1.);
    let day = transition * transition * (3. - 2. * transition);
    let twilight = (1. - elevation.abs() / 0.35).clamp(0., 1.);
    [day, twilight, (1. - day).powi(2), fraction]
}

/// Animals visit only in daylight. Scaling them by the light itself left half-transparent
/// ghosts through the long dusk, so they switch over a narrow band of a few minutes instead.
pub fn animal_visibility(day: f32) -> f32 {
    let t = ((day - 0.5) / 0.05).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[derive(Clone)]
pub struct LightingClock {
    sampled_at: Instant,
    pub light: [f32; 4],
}

impl Default for LightingClock {
    fn default() -> Self {
        let mut clock = Self {
            sampled_at: Instant::now(),
            light: [0.; 4],
        };
        clock.sample();
        clock
    }
}

impl LightingClock {
    fn sample(&mut self) {
        let mut local: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe {
            GetLocalTime(&mut local);
        }
        self.light = lighting_at(
            local.wHour as u32 * 3600 + local.wMinute as u32 * 60 + local.wSecond as u32,
        );
        self.sampled_at = Instant::now();
    }

    pub fn refresh(&mut self) {
        if self.sampled_at.elapsed() >= Duration::from_secs(1) {
            self.sample();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_after_pause_reads_windows_local_clock() {
        let mut clock = LightingClock {
            sampled_at: Instant::now() - Duration::from_secs(2),
            light: [-1.; 4],
        };
        clock.refresh();
        let mut local: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe {
            GetLocalTime(&mut local);
        }
        let expected = lighting_at(
            local.wHour as u32 * 3600 + local.wMinute as u32 * 60 + local.wSecond as u32,
        );
        for (actual, expected) in clock.light[..3].iter().zip(expected) {
            assert!((*actual - expected).abs() < 0.002);
        }
    }
}
