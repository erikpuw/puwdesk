//! Light through the day. The camera looks east over Đà Nẵng, so the sun rises in view and sets
//! behind it.

type Rgb = [f32; 3];

/// How everything is lit at one hour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Place in the photograph, and strength.
    pub sun: [f32; 3],
    pub sun_color: Rgb,
    pub sky_top: Rgb,
    pub horizon: Rgb,
    pub haze: Rgb,
    /// What falls on the hands and the trees, and on the valley.
    pub near: Rgb,
    pub far: Rgb,
    /// Clouds where the sun reaches them, and where it does not.
    pub cloud_lit: Rgb,
    pub cloud_shade: Rgb,
    /// How much of the photograph's own sunlight is taken out, and how much of its sky is kept.
    pub evened: f32,
    pub photo_sky: f32,
    pub lamps: f32,
    pub stars: f32,
    pub rays: f32,
    /// Where the light on the hands comes from.
    pub key: [f32; 3],
}

/// Light at some hours; between two of them it blends.
#[rustfmt::skip]
const HOURS: [(f32, Light); 12] = [
    (0., NIGHT),
    (4.7, Light {
        sky_top: [0.015, 0.035, 0.095], horizon: [0.080, 0.125, 0.230], haze: [0.070, 0.115, 0.215],
        near: [0.115, 0.160, 0.270], far: [0.085, 0.140, 0.255],
        cloud_lit: [0.170, 0.225, 0.355], cloud_shade: [0.040, 0.068, 0.135],
        stars: 0.8, key: [0.2, -0.8, 0.5], ..NIGHT
    }),
    (5.35, Light {
        sun: [690., 215., 0.55], sun_color: [1., 0.48, 0.20],
        sky_top: [0.115, 0.180, 0.360], horizon: [0.780, 0.430, 0.290], haze: [0.520, 0.380, 0.380],
        near: [0.330, 0.315, 0.400], far: [0.360, 0.330, 0.420],
        cloud_lit: [0.860, 0.560, 0.460], cloud_shade: [0.220, 0.220, 0.340],
        evened: 0.9, photo_sky: 0., lamps: 0.8, stars: 0.1, rays: 0.5, key: [-0.5, -0.7, -0.1],
    }),
    (5.9, Light {
        sun: [700., 128., 1.], sun_color: [1., 0.66, 0.26],
        sky_top: [0.400, 0.430, 0.500], horizon: [1.00, 0.720, 0.360], haze: [0.930, 0.660, 0.360],
        near: [0.800, 0.680, 0.540], far: [0.880, 0.640, 0.390],
        cloud_lit: [1.02, 0.800, 0.540], cloud_shade: [0.560, 0.430, 0.380],
        evened: 0.5, photo_sky: 0.35, lamps: 0.15, stars: 0., rays: 1., key: [-0.5, -0.7, -0.1],
    }),
    (7.2, Light {
        sun: [770., 40., 0.7], sun_color: [1., 0.86, 0.62],
        sky_top: [0.480, 0.640, 0.860], horizon: [0.950, 0.930, 0.860], haze: [0.820, 0.860, 0.890],
        near: [1.00, 0.970, 0.900], far: [0.970, 0.950, 0.930],
        cloud_lit: [1.00, 0.980, 0.940], cloud_shade: [0.620, 0.690, 0.800],
        evened: 0.1, photo_sky: 0.75, lamps: 0., stars: 0., rays: 0.35, key: [-0.4, -0.8, 0.2],
    }),
    (9.5, Light {
        sun: [850., -90., 0.45], sun_color: [1., 0.95, 0.84],
        sky_top: [0.330, 0.570, 0.900], horizon: [0.840, 0.920, 0.980], haze: [0.760, 0.860, 0.950],
        near: [1.06, 1.04, 1.00], far: [0.960, 0.980, 1.00],
        cloud_lit: [1.00, 1.00, 1.00], cloud_shade: [0.620, 0.720, 0.850],
        evened: 0.1, photo_sky: 0.55, lamps: 0., stars: 0., rays: 0., key: [-0.2, -0.9, 0.4],
    }),
    (12., Light {
        sun: [1000., -260., 0.3], sun_color: [1., 0.98, 0.92],
        sky_top: [0.215, 0.480, 0.870], horizon: [0.760, 0.890, 0.990], haze: [0.700, 0.830, 0.960],
        near: [1.16, 1.14, 1.08], far: [0.920, 0.980, 1.04],
        cloud_lit: [1.02, 1.02, 1.02], cloud_shade: [0.600, 0.710, 0.860],
        evened: 0.35, photo_sky: 0.15, lamps: 0., stars: 0., rays: 0., key: [0., -1., 0.5],
    }),
    (15.5, Light {
        sun: [1000., -260., 0.2], sun_color: [1., 0.92, 0.76],
        sky_top: [0.260, 0.500, 0.840], horizon: [0.830, 0.890, 0.930], haze: [0.740, 0.830, 0.910],
        near: [1.12, 1.06, 0.960], far: [0.960, 0.960, 0.960],
        cloud_lit: [1.02, 0.990, 0.950], cloud_shade: [0.600, 0.680, 0.810],
        evened: 0.4, photo_sky: 0.15, lamps: 0., stars: 0., rays: 0., key: [0.6, -0.6, 0.6],
    }),
    (17.3, Light {
        sun: [1000., -260., 0.], sun_color: [1., 0.62, 0.34],
        sky_top: [0.330, 0.420, 0.660], horizon: [0.980, 0.740, 0.640], haze: [0.830, 0.680, 0.690],
        near: [1.34, 1.05, 0.780], far: [0.920, 0.740, 0.690],
        cloud_lit: [1.05, 0.800, 0.680], cloud_shade: [0.500, 0.480, 0.640],
        evened: 0.9, photo_sky: 0.15, lamps: 0.08, stars: 0., rays: 0., key: [0.40, -0.52, 0.75],
    }),
    (18., Light {
        sun: [1000., -260., 0.], sun_color: [1., 0.45, 0.30],
        sky_top: [0.180, 0.235, 0.470], horizon: [0.740, 0.490, 0.540], haze: [0.500, 0.430, 0.560],
        near: [0.560, 0.450, 0.500], far: [0.480, 0.430, 0.560],
        cloud_lit: [0.780, 0.560, 0.620], cloud_shade: [0.260, 0.270, 0.430],
        evened: 0.85, photo_sky: 0.1, lamps: 0.85, stars: 0.05, rays: 0., key: [0.42, -0.12, 0.88],
    }),
    (18.6, Light {
        sun: [1000., -260., 0.],
        sky_top: [0.055, 0.115, 0.300], horizon: [0.250, 0.340, 0.560], haze: [0.180, 0.275, 0.480],
        near: [0.260, 0.310, 0.440], far: [0.200, 0.290, 0.490],
        cloud_lit: [0.360, 0.430, 0.620], cloud_shade: [0.090, 0.140, 0.275],
        stars: 0.35, key: [0.5, -0.6, 0.5], ..NIGHT
    }),
    (19.8, Light {
        sky_top: [0.012, 0.028, 0.080], horizon: [0.060, 0.105, 0.215], haze: [0.060, 0.108, 0.210],
        near: [0.120, 0.168, 0.290], far: [0.082, 0.135, 0.255],
        cloud_lit: [0.170, 0.225, 0.360], cloud_shade: [0.035, 0.062, 0.130],
        stars: 0.9, ..NIGHT
    }),
];
#[rustfmt::skip]
const NIGHT: Light = Light {
    sun: [700., 260., 0.], sun_color: [0.; 3],
    sky_top: [0.010, 0.022, 0.065], horizon: [0.045, 0.085, 0.175], haze: [0.050, 0.092, 0.180],
    near: [0.105, 0.150, 0.265], far: [0.070, 0.120, 0.230],
    cloud_lit: [0.150, 0.205, 0.335], cloud_shade: [0.030, 0.055, 0.115],
    evened: 1., photo_sky: 0., lamps: 1., stars: 1., rays: 0., key: [0.4, -0.8, 0.5],
};

pub(super) fn mix(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}
fn mix3(from: Rgb, to: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| mix(from[i], to[i], t))
}
impl Light {
    /// `hour` runs from 0 to 24; the last hours lead back to midnight.
    pub fn at(hour: f32) -> Self {
        let next = HOURS.iter().position(|(h, _)| *h > hour);
        let (from, a) = HOURS[next.unwrap_or(HOURS.len()).max(1) - 1];
        let (to, b) = next.map_or((24., NIGHT), |i| HOURS[i]);
        let t = ((hour - from) / (to - from)).clamp(0., 1.);
        let t = t * t * (3. - 2. * t);
        Self {
            sun: mix3(a.sun, b.sun, t),
            sun_color: mix3(a.sun_color, b.sun_color, t),
            sky_top: mix3(a.sky_top, b.sky_top, t),
            horizon: mix3(a.horizon, b.horizon, t),
            haze: mix3(a.haze, b.haze, t),
            near: mix3(a.near, b.near, t),
            far: mix3(a.far, b.far, t),
            cloud_lit: mix3(a.cloud_lit, b.cloud_lit, t),
            cloud_shade: mix3(a.cloud_shade, b.cloud_shade, t),
            evened: mix(a.evened, b.evened, t),
            photo_sky: mix(a.photo_sky, b.photo_sky, t),
            lamps: mix(a.lamps, b.lamps, t),
            stars: mix(a.stars, b.stars, t),
            rays: mix(a.rays, b.rays, t),
            key: mix3(a.key, b.key, t),
        }
    }
    /// The same hour under rain, fog or a storm: colours fade towards grey, the sun and the stars
    /// go, and by day the lamps come on dimly.
    pub fn under(self, [_, rain, storm, fog]: [f32; 4]) -> Self {
        let g = ((rain * 0.8).max(fog * 0.85) + storm * 0.2).min(1.);
        let dim = mix(1., 1. - 0.3 * g - 0.3 * storm, g);
        let gray = |c: Rgb, share: f32| {
            let luma = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
            let plain = [0.93, 1., 1.08].map(|tint| luma * tint);
            mix3(c, plain, g * share).map(|x| x * dim)
        };
        let [x, y, strength] = self.sun;
        Self {
            sun: [x, y, strength * (1. - g * 0.92)],
            sky_top: gray(self.sky_top, 0.95),
            horizon: gray(self.horizon, 0.95),
            haze: gray(self.haze, 0.9),
            near: (self.near).map(|c| c * (1. - storm * 0.28) * (1. + self.stars * 0.35)),
            far: gray(self.far, 0.4),
            cloud_lit: gray(self.cloud_lit, 0.82),
            cloud_shade: gray(self.cloud_shade, 0.82).map(|c| c * (1. - storm * 0.25)),
            photo_sky: self.photo_sky * (1. - g),
            lamps: self.lamps.max(g * 0.45 * (1. - self.lamps)),
            stars: self.stars * (1. - g),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_changes_smoothly_all_day_and_across_midnight() {
        let step = 1. / 120.;
        let mut last = Light::at(24. - step);
        for i in 0..24 * 120 {
            let now = Light::at(i as f32 * step);
            let pairs = [
                (last.near, now.near),
                (last.horizon, now.horizon),
                (
                    [last.lamps, last.stars, last.evened],
                    [now.lamps, now.stars, now.evened],
                ),
            ];
            for (a, b) in pairs {
                assert!(
                    (0..3).all(|k| (a[k] - b[k]).abs() < 0.03),
                    "jump at {}",
                    i as f32 * step
                );
            }
            last = now;
        }
        assert_eq!(Light::at(0.), NIGHT);
        assert_eq!(Light::at(24.), NIGHT);
        assert_eq!(Light::at(12.), HOURS[6].1);
    }

    #[test]
    fn bad_weather_hides_sun_and_stars_and_lights_the_lamps_by_day() {
        let (noon, night) = (Light::at(12.), Light::at(0.));
        assert_eq!(noon.under([0.; 4]), noon);
        for air in [[0.4, 1., 0., 0.16], [1., 1., 1., 0.2], [0.1, 0., 0., 1.]] {
            let (day, dark) = (noon.under(air), night.under(air));
            assert!(day.sun[2] < noon.sun[2] * 0.3 && dark.stars < 0.25);
            assert!(day.lamps > 0.3 && dark.lamps == 1.);
            assert!(day.horizon[2] < noon.horizon[2]);
        }
    }
}
