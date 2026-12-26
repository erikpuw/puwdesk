//! Music and sounds, computed while they play: nothing to ship, and they follow the scene.

mod dsp;
mod garden;
mod island;
mod music;
mod shot;

use crate::{mood::Mood, themes::ThemeId};
use dsp::{Noise, follow};
use shot::Shot;

pub use shot::Cue;

/// Frames per second; a frame is one number for each ear.
pub const RATE: u32 = 48_000;

/// What the scene's air sounds like, each from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Air {
    pub wind: f32,
    pub rain: f32,
    pub day: f32,
    pub bees: f32,
}
impl Air {
    fn approach(&mut self, to: &Self, by: f32) {
        for (now, to) in [
            (&mut self.wind, to.wind),
            (&mut self.rain, to.rain),
            (&mut self.day, to.day),
            (&mut self.bees, to.bees),
        ] {
            *now += (to - *now) * by.min(1.);
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct Heard {
    pub air: Air,
    pub cues: Vec<Cue>,
}

/// What is always in a theme's air.
enum Nature {
    Garden(garden::Nature),
    Island(island::Nature),
}
impl Nature {
    fn step(&mut self, air: &Air, dt: f32) -> [f32; 2] {
        match self {
            Self::Garden(nature) => nature.step(air, dt),
            Self::Island(nature) => nature.step(air, dt),
        }
    }
}

/// Everything one theme plays.
pub struct Synth {
    theme: ThemeId,
    player: music::Player,
    nature: Nature,
    shots: Vec<Shot>,
    noise: Noise,
    /// Loudness of the music and of the sounds, faded so that switching never clicks.
    music: f32,
    sound: f32,
}
impl Synth {
    pub fn new(theme: ThemeId) -> Self {
        let (tune, nature) = match theme {
            ThemeId::FloatingGarden => (garden::tune(), Nature::Garden(Default::default())),
            ThemeId::BaNaHills => (garden::tune(), Nature::Garden(garden::Nature::dry())),
            ThemeId::FishingIsland => (island::tune(), Nature::Island(Default::default())),
        };
        Self {
            theme,
            player: music::Player::new(tune),
            nature,
            shots: Vec::new(),
            noise: Noise(0x2c9d_7f11),
            music: 0.,
            sound: 0.,
        }
    }
    pub fn theme(&self) -> ThemeId {
        self.theme
    }
    pub fn is_silent(&self) -> bool {
        self.music + self.sound < 0.001
    }
    /// Fills `out`, left and right in turn, with what comes next.
    pub fn render(&mut self, mood: Mood, heard: &Heard, out: &mut [i16]) {
        let dt = 1. / RATE as f32;
        if self.sound > 0.001 || mood.sound {
            for cue in &heard.cues {
                match (cue, &mut self.nature) {
                    (Cue::Chirp, Nature::Garden(nature)) => nature.chirp(),
                    (cue, _) if self.shots.len() < 8 => self.shots.push(Shot::new(*cue)),
                    _ => {}
                }
            }
        }
        self.shots.retain(|shot| !shot.is_over());
        let fade = follow(0.9);
        let wanted = |on: bool| if on { 1. } else { 0. };
        for frame in out.as_chunks_mut::<2>().0 {
            self.music += (wanted(mood.music) - self.music) * fade;
            self.sound += (wanted(mood.sound) - self.sound) * fade;
            let mut mix = [0.; 2];
            if self.music > 0.0005 {
                let music = self.player.step();
                for (mix, x) in mix.iter_mut().zip(music) {
                    *mix += x * self.music * 0.8;
                }
            }
            if self.sound > 0.0005 {
                let nature = self.nature.step(&heard.air, dt);
                let white = self.noise.next();
                let shots: f32 = self.shots.iter_mut().map(|s| s.step(white, dt)).sum();
                for (mix, x) in mix.iter_mut().zip(nature) {
                    *mix += (x + shots) * self.sound;
                }
            }
            for (out, x) in frame.iter_mut().zip(mix) {
                *out = (x.tanh() * 32000.) as i16;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MUSIC: Mood = Mood {
        time: crate::mood::TimeOfDay::Clock,
        sky: crate::mood::Sky::Auto,
        music: true,
        sound: false,
    };
    const SOUND: Mood = Mood {
        music: false,
        sound: true,
        ..MUSIC
    };
    fn play(synth: &mut Synth, mood: Mood, heard: &Heard, seconds: f32) -> Vec<i16> {
        let mut out = vec![0; (seconds * RATE as f32) as usize * 2];
        let mut heard = heard.clone();
        for block in out.chunks_mut(2880) {
            synth.render(mood, &heard, block);
            heard.cues.clear();
        }
        out
    }
    /// Average loudness from 0 to 1, and the loudest moment.
    fn loudness(out: &[i16]) -> (f32, f32) {
        let square = |x: &i16| (*x as f64 / 32768.).powi(2);
        let mean = out.iter().map(square).sum::<f64>() / out.len() as f64;
        let peak = out.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0);
        (mean.sqrt() as f32, peak as f32 / 32768.)
    }

    #[test]
    fn music_is_gentle_and_goes_quiet_when_switched_off() {
        for theme in ThemeId::ALL {
            let mut synth = Synth::new(theme);
            // One full round and the start of the next.
            let (level, peak) = loudness(&play(&mut synth, MUSIC, &Heard::default(), 75.));
            assert!(
                (0.02..0.15).contains(&level) && peak < 0.8,
                "{theme:?} {level} {peak}"
            );
            play(&mut synth, Mood::default(), &Heard::default(), 3.);
            assert!(synth.is_silent());
            let after = play(&mut synth, Mood::default(), &Heard::default(), 1.);
            assert!(loudness(&after).1 < 0.001);
        }
    }

    #[test]
    fn a_storm_is_louder_than_a_calm_day_and_never_harsh() {
        let garden = vec![Cue::Thunder, Cue::Rustle, Cue::Drop(1.), Cue::Chirp];
        let island = vec![Cue::Thunder, Cue::Splash, Cue::Cast, Cue::DoorCloses];
        let bridge = vec![Cue::Thunder];
        for (theme, cues) in ThemeId::ALL.into_iter().zip([garden, bridge, island]) {
            let level = |air, cues| {
                let mut synth = Synth::new(theme);
                loudness(&play(&mut synth, SOUND, &Heard { air, cues }, 8.))
            };
            let calm = Air {
                day: 1.,
                ..Air::default()
            };
            let storm = Air {
                wind: 0.9,
                rain: 1.,
                ..Air::default()
            };
            let (calm, storm) = (level(calm, vec![]), level(storm, cues));
            assert!(
                calm.0 > 0.0005 && storm.0 > calm.0 * 2.,
                "{theme:?} {calm:?} {storm:?}"
            );
            assert!(storm.0 < 0.2 && storm.1 < 0.95, "{theme:?} {storm:?}");
        }
    }

    #[test]
    fn everything_that_happens_on_the_island_is_heard_and_then_over() {
        for cue in [
            Cue::Cast,
            Cue::Splash,
            Cue::Harvest,
            Cue::Step { wood: true },
            Cue::Step { wood: false },
            Cue::DoorOpens,
            Cue::DoorCloses,
        ] {
            let (mut shot, mut noise) = (Shot::new(cue), Noise(7));
            let (mut peak, mut last) = (0f32, 0f32);
            while !shot.is_over() {
                last = shot.step(noise.next(), 1. / RATE as f32).abs();
                peak = peak.max(last);
            }
            assert!((0.04..0.7).contains(&peak), "{cue:?} {peak}");
            assert!(last < 0.004, "{cue:?} is cut off at {last}");
        }
    }

    /// `PUWDESK_SOUNDS` names the folder for the recordings.
    #[test]
    #[ignore = "writes recordings for a person to listen to"]
    fn record_the_themes() {
        use Cue::*;
        let folder = std::path::PathBuf::from(std::env::var("PUWDESK_SOUNDS").unwrap());
        let air = |wind, rain, day| Air {
            wind,
            rain,
            day,
            bees: 0.,
        };
        let day = air(0., 0., 1.);
        let bees = Air { bees: 1., ..day };
        let both = Mood {
            music: true,
            ..SOUND
        };
        let steps = |wood, from: f32| (0..6).map(move |i| (from + i as f32 * 0.4, Step { wood }));
        let walk: Vec<_> = steps(false, 0.3).chain(steps(true, 3.2)).collect();
        let mut morning = vec![(3., DoorOpens), (5., DoorCloses), (10., Harvest)];
        morning.extend(steps(false, 6.).chain(steps(true, 16.)));
        morning.extend([(22., Cast), (33., Splash)]);
        let garden = [
            ("nhac-nen", MUSIC, day, vec![], 68.),
            ("ban-ngay", SOUND, day, vec![], 20.),
            ("ban-dem", SOUND, air(0., 0., 0.), vec![], 12.),
            ("gio", SOUND, air(1., 0., 1.), vec![], 15.),
            ("mua", SOUND, air(0.45, 1., 1.), vec![], 15.),
            ("bao", SOUND, air(0.9, 1., 1.), vec![(0., Thunder)], 12.),
            ("ong", SOUND, bees, vec![], 6.),
            ("rung-cay", SOUND, day, vec![(0., Rustle)], 3.),
            ("do-roi", SOUND, day, vec![(0., Drop(1.))], 3.),
            ("tat-ca", both, day, vec![(0., Chirp)], 40.),
        ];
        let island = [
            ("nhac-nen", MUSIC, day, vec![], 74.),
            ("song-bien", SOUND, day, vec![], 30.),
            ("gio", SOUND, air(1., 0., 1.), vec![], 20.),
            ("mua", SOUND, air(0.45, 1., 1.), vec![], 20.),
            ("bao", SOUND, air(0.9, 1., 1.), vec![(3., Thunder)], 20.),
            ("quang-cau", SOUND, day, vec![(1., Cast)], 4.),
            ("ca-quay", SOUND, day, vec![(1., Splash)], 4.),
            ("thu-hoach", SOUND, day, vec![(1., Harvest)], 4.),
            ("buoc-chan", SOUND, day, walk, 7.),
            (
                "cua",
                SOUND,
                day,
                vec![(1., DoorOpens), (3., DoorCloses)],
                6.,
            ),
            ("tat-ca", both, day, morning, 40.),
        ];
        let all = (garden.into_iter().map(|r| (ThemeId::FloatingGarden, r)))
            .chain(island.into_iter().map(|r| (ThemeId::FishingIsland, r)));
        for (theme, (name, mood, air, cues, seconds)) in all {
            let mut synth = Synth::new(theme);
            play(&mut synth, mood, &Heard { air, cues: vec![] }, 2.);
            let mut out = vec![0; (seconds * RATE as f32) as usize * 2];
            let start = std::time::Instant::now();
            for (index, block) in out.chunks_mut(960).enumerate() {
                let now = |at: f32| (at * RATE as f32 / 480.) as usize == index;
                let cues = cues.iter().filter(|c| now(c.0)).map(|c| c.1).collect();
                synth.render(mood, &Heard { air, cues }, block);
            }
            let share = start.elapsed().as_secs_f32() / seconds * 100.;
            let name = format!("{}-{name}", theme.pack());
            eprintln!("{name}: {:?}, {share:.1}% of a core", loudness(&out));
            let bytes = out.len() as u32 * 2;
            let mut file = b"RIFF".to_vec();
            file.extend((36 + bytes).to_le_bytes());
            file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
            file.extend(RATE.to_le_bytes());
            file.extend((RATE * 4).to_le_bytes());
            file.extend(b"\x04\0\x10\0data");
            file.extend(bytes.to_le_bytes());
            file.extend(out.iter().flat_map(|x| x.to_le_bytes()));
            std::fs::write(folder.join(format!("{name}.wav")), file).unwrap();
        }
    }
}
