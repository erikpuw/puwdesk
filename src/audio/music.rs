//! A small player for tunes written as notes.

use super::{
    RATE,
    dsp::{Room, Tone, follow},
};

#[derive(Clone, Copy, PartialEq)]
pub enum Voice {
    /// Swells slowly and holds.
    Pad,
    Bass,
    Harp,
    Bell,
    Guitar,
    Flute,
}
/// Beat, length in beats, pitch (60 is middle C), loudness.
pub type Note = (f32, f32, u8, f32);
pub struct Tune {
    pub beats: f32,
    pub seconds_per_beat: f32,
    pub notes: Vec<(Voice, Note)>,
}

struct Sounding {
    tones: [Tone; 4],
    level: f32,
    rise: f32,
    fall: f32,
    /// Samples until it is let go.
    held: u32,
    pan: f32,
    room: f32,
}
impl Sounding {
    fn new(voice: Voice, (_, length, pitch, gain): Note, beat: f32) -> Self {
        let hz = 440. * 2f32.powf((pitch as f32 - 69.) / 12.);
        // How long until a partial has faded to a thousandth.
        let keep = |seconds: f32| (-6.9 / (seconds * RATE as f32)).exp();
        let tones = |parts: [(f32, f32, f32); 4]| {
            parts.map(|(ratio, share, last)| Tone::new(hz * ratio, gain * share, last))
        };
        let (tones, rise, fall, room) = match voice {
            Voice::Pad => (
                tones([
                    (0.9988, 0.42, 1.),
                    (1.0013, 0.42, 1.),
                    (2.001, 0.12, 1.),
                    (2.997, 0.04, 1.),
                ]),
                0.45,
                0.3,
                0.6,
            ),
            Voice::Bass => (
                tones([(1., 0.8, 1.), (2., 0.16, 1.), (3., 0.04, 1.), (1., 0., 1.)]),
                4.,
                0.8,
                0.15,
            ),
            Voice::Harp => (
                tones([
                    (1., 0.6, keep(3.2)),
                    (2., 0.25, keep(1.8)),
                    (3.002, 0.1, keep(0.9)),
                    (4.01, 0.05, keep(0.4)),
                ]),
                60.,
                1.2,
                0.45,
            ),
            Voice::Bell => (
                tones([
                    (1., 0.66, keep(4.)),
                    (3.01, 0.16, keep(1.1)),
                    (2., 0.14, keep(2.2)),
                    (5.4, 0.04, keep(0.3)),
                ]),
                90.,
                0.9,
                0.7,
            ),
            Voice::Guitar => (
                tones([
                    (1., 0.56, keep(2.6)),
                    (2., 0.27, keep(1.3)),
                    (3.001, 0.12, keep(0.7)),
                    (4.003, 0.05, keep(0.35)),
                ]),
                110.,
                2.2,
                0.3,
            ),
            // The two close partials beat slowly against each other, like breath.
            Voice::Flute => (
                tones([
                    (0.9985, 0.42, 1.),
                    (1.0015, 0.36, 1.),
                    (2., 0.17, 1.),
                    (3., 0.05, 1.),
                ]),
                2.6,
                1.6,
                0.75,
            ),
        };
        Self {
            tones,
            level: 0.,
            rise: follow(rise),
            fall: follow(fall),
            held: (length * beat) as u32,
            // Neighbouring pitches come from different places.
            pan: match voice {
                Voice::Bass => 0.5,
                _ => 0.28 + (pitch as f32 * 0.618).fract() * 0.44,
            },
            room,
        }
    }
    fn step(&mut self) -> f32 {
        if self.held > 0 {
            self.held -= 1;
            self.level += (1. - self.level) * self.rise;
        } else {
            self.level -= self.level * self.fall;
        }
        self.level * self.tones.iter_mut().map(Tone::step).sum::<f32>()
    }
}

/// Plays a tune over and over; what still sounds at the end rings on into the next round.
pub struct Player {
    beat: f32,
    length: u32,
    notes: Vec<(u32, Voice, Note)>,
    at: u32,
    next: usize,
    sounding: Vec<Sounding>,
    room: Room,
}
impl Player {
    pub fn new(tune: Tune) -> Self {
        let beat = tune.seconds_per_beat * RATE as f32;
        let mut notes: Vec<_> = tune
            .notes
            .into_iter()
            .map(|(voice, note)| ((note.0 * beat) as u32, voice, note))
            .collect();
        notes.sort_by_key(|note| note.0);
        Self {
            beat,
            length: (tune.beats * beat) as u32,
            notes,
            at: 0,
            next: 0,
            sounding: Vec::new(),
            room: Room::default(),
        }
    }
    pub fn step(&mut self) -> [f32; 2] {
        while let Some((_, voice, note)) = self.notes.get(self.next).filter(|n| n.0 <= self.at) {
            // Voices that have died away make room for the new one.
            self.sounding.retain(|s| s.held > 0 || s.level > 0.0005);
            self.sounding.push(Sounding::new(*voice, *note, self.beat));
            self.next += 1;
        }
        self.at += 1;
        if self.at >= self.length {
            self.at = 0;
            self.next = 0;
        }
        let (mut dry, mut wet) = ([0.; 2], 0.);
        for sounding in &mut self.sounding {
            let x = sounding.step();
            dry[0] += x * (1. - sounding.pan);
            dry[1] += x * sounding.pan;
            wet += x * sounding.room;
        }
        let room = self.room.step(wet);
        [0, 1].map(|side| dry[side] + room[side] * 0.5)
    }
}
