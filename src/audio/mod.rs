//! Music and sounds, computed while they play: nothing to ship, and they follow the scene.

mod dsp;
mod garden;
mod music;

use crate::{mood::Mood, themes::ThemeId};
use dsp::{Low, Near, Noise, follow};
use std::f32::consts::TAU;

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
/// Something that just happened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Thunder,
    Rustle,
    /// A thing hit the ground this hard, from 0 to 1.
    Drop(f32),
    Chirp,
}
#[derive(Clone, Debug, Default)]
pub struct Heard {
    pub air: Air,
    pub cues: Vec<Cue>,
}

struct Shot {
    cue: Cue,
    age: f32,
    low: Low,
    near: Near,
}
impl Shot {
    fn new(cue: Cue) -> Self {
        Self {
            cue,
            age: 0.,
            low: Low::default(),
            near: Near::default(),
        }
    }
    fn length(&self) -> f32 {
        match self.cue {
            Cue::Thunder => 7.,
            Cue::Rustle => 1.2,
            Cue::Drop(_) => 0.5,
            Cue::Chirp => 0.,
        }
    }
    fn step(&mut self, white: f32, dt: f32) -> f32 {
        self.age += dt;
        let t = self.age;
        match self.cue {
            // Light arrives first; the crack and then the long roll follow.
            Cue::Thunder => {
                let t = t - 0.9;
                if t < 0. {
                    return 0.;
                }
                let swell = 0.6 + 0.4 * (t * 5.1).sin() * (t * 2.3 + 1.).sin();
                let roll = (1. - (-t * 9.).exp()) * (-t * 0.75).exp() * swell;
                let crack = (-t * 7.).exp() * (1. - (-t * 120.).exp());
                self.low.step(white, follow(95.)) * roll * 4.2
                    + self.near.step(white, 620., 0.6) * crack * 0.35
            }
            Cue::Rustle => {
                let shake = (t * 26.).sin().powi(2) * 0.7 + 0.3;
                (white - self.low.step(white, 0.25)) * shake * (-t * 4.5).exp() * 0.11
            }
            Cue::Drop(speed) => {
                let hz = 62. + 95. * (-t * 24.).exp();
                let thud = (t * hz * TAU).sin() * (-t * 15.).exp();
                let tick = self.low.step(white, follow(1400.)) * (-t * 70.).exp();
                (thud * 0.34 + tick * 0.3) * (0.25 + 0.75 * speed)
            }
            Cue::Chirp => 0.,
        }
    }
}

/// Everything one theme plays.
pub struct Synth {
    theme: ThemeId,
    player: music::Player,
    nature: garden::Nature,
    shots: Vec<Shot>,
    noise: Noise,
    /// Loudness of the music and of the sounds, faded so that switching never clicks.
    music: f32,
    sound: f32,
}
impl Synth {
    /// None for a theme that has no sound yet.
    pub fn new(theme: ThemeId) -> Option<Self> {
        let tune = match theme {
            ThemeId::FloatingGarden => garden::tune(),
            ThemeId::FishingIsland => return None,
        };
        Some(Self {
            theme,
            player: music::Player::new(tune),
            nature: garden::Nature::default(),
            shots: Vec::new(),
            noise: Noise(0x2c9d_7f11),
            music: 0.,
            sound: 0.,
        })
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
                match cue {
                    Cue::Chirp => self.nature.chirp(),
                    cue if self.shots.len() < 8 => self.shots.push(Shot::new(*cue)),
                    _ => {}
                }
            }
        }
        self.shots.retain(|shot| shot.age < shot.length());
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
        let mut synth = Synth::new(ThemeId::FloatingGarden).unwrap();
        // One full round and the start of the next.
        let (level, peak) = loudness(&play(&mut synth, MUSIC, &Heard::default(), 75.));
        assert!(
            (0.02..0.15).contains(&level) && peak < 0.8,
            "{level} {peak}"
        );
        play(&mut synth, Mood::default(), &Heard::default(), 3.);
        assert!(synth.is_silent());
        let after = play(&mut synth, Mood::default(), &Heard::default(), 1.);
        assert!(loudness(&after).1 < 0.001);
    }

    #[test]
    fn a_storm_is_louder_than_a_calm_day_and_never_harsh() {
        let level = |air, cues| {
            let mut synth = Synth::new(ThemeId::FloatingGarden).unwrap();
            loudness(&play(&mut synth, SOUND, &Heard { air, cues }, 8.))
        };
        let calm = level(
            Air {
                day: 1.,
                ..Air::default()
            },
            vec![],
        );
        let storm = Air {
            wind: 0.9,
            rain: 1.,
            ..Air::default()
        };
        let storm = level(
            storm,
            vec![Cue::Thunder, Cue::Rustle, Cue::Drop(1.), Cue::Chirp],
        );
        assert!(
            calm.0 > 0.0005 && storm.0 > calm.0 * 3.,
            "{calm:?} {storm:?}"
        );
        assert!(storm.0 < 0.2 && storm.1 < 0.95, "{storm:?}");
    }

    /// `PUWDESK_SOUNDS` names the folder for the recordings.
    #[test]
    #[ignore = "writes recordings for a person to listen to"]
    fn record_the_garden() {
        let folder = std::path::PathBuf::from(std::env::var("PUWDESK_SOUNDS").unwrap());
        let day = Air {
            day: 1.,
            ..Air::default()
        };
        let air = |wind, rain, day| Air {
            wind,
            rain,
            day,
            bees: 0.,
        };
        let both = Mood {
            music: true,
            ..SOUND
        };
        for (name, mood, air, cues, seconds) in [
            ("1-nhac-nen", MUSIC, day, vec![], 68.),
            ("2-ban-ngay", SOUND, day, vec![], 20.),
            ("3-ban-dem", SOUND, air(0., 0., 0.), vec![], 12.),
            ("4-gio", SOUND, air(1., 0., 1.), vec![], 15.),
            ("5-mua", SOUND, air(0.45, 1., 1.), vec![], 15.),
            (
                "6-bao-sam",
                SOUND,
                air(0.9, 1., 1.),
                vec![Cue::Thunder],
                12.,
            ),
            ("7-ong", SOUND, Air { bees: 1., ..day }, vec![], 6.),
            ("8-rung-cay", SOUND, day, vec![Cue::Rustle], 3.),
            ("9-do-roi", SOUND, day, vec![Cue::Drop(1.)], 3.),
            ("10-nhac-va-am-thanh", both, day, vec![Cue::Chirp], 40.),
        ] {
            let mut synth = Synth::new(ThemeId::FloatingGarden).unwrap();
            play(&mut synth, mood, &Heard { air, cues: vec![] }, 2.);
            let start = std::time::Instant::now();
            let out = play(&mut synth, mood, &Heard { air, cues }, seconds);
            let share = start.elapsed().as_secs_f32() / seconds * 100.;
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
