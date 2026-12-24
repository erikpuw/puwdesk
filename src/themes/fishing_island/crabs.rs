//! Crabs that come out of the sea, scuttle about on the sand and go back into the water.

use super::{
    game::{Swimmer, angle},
    terrain::{self as land, KZ, Point},
};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

/// The stretches of beach they come up on, north and south of the pier.
const BEACHES: [[f32; 2]; 2] = [[230., 470.], [700., 1010.]];
/// How far out from the water's edge they are out of sight.
const HIDDEN: f32 = -24.;
const PACE: f32 = 34.;

#[derive(Default)]
pub struct Crab {
    /// `heading` is where it goes; it looks across that, as crabs walk sideways.
    pub body: Swimmer,
    face: f32,
    /// How far up the beach it wants to be, and which way along it.
    aim: f32,
    side: f32,
    /// Runs left before it goes home.
    runs: f32,
    moving: bool,
    /// It did not find the way home and looks for another.
    lost: bool,
    way: f32,
}
impl Crab {
    /// The number of its direction and of its pose in the names of its pictures.
    pub fn picture(&self) -> [usize; 2] {
        let side = ((FRAC_PI_2 - self.face) / FRAC_PI_4).round().rem_euclid(8.);
        let pose = if self.moving {
            1 + (self.way / 4.) as usize % 2
        } else {
            0
        };
        [side as usize, pose]
    }
    /// How much of it shows through the water.
    pub fn visible(&self) -> f32 {
        land::smooth(HIDDEN + 4., -5., shore(self.body.at))
    }
}

pub struct Crabs {
    pub all: [Crab; 4],
    seed: u32,
}
impl Crabs {
    pub fn new(seed: u32) -> Self {
        let mut crabs = Self {
            all: Default::default(),
            seed: seed.max(1),
        };
        for i in 0..crabs.all.len() {
            crabs.all[i].body.at = crabs.landing(i);
            crabs.all[i].body.next = crabs.between(0.5, 6.);
        }
        crabs
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        land::lerp(a, b, crate::themes::random_unit(&mut self.seed))
    }
    /// A point under water off this crab's beach.
    fn landing(&mut self, i: usize) -> Point {
        let [top, bottom] = BEACHES[i % 2];
        loop {
            let y = self.between(top, bottom);
            let (mut sea, mut sand) = (850., 1420.);
            for _ in 0..16 {
                let x = (sea + sand) / 2.;
                if shore([x, y]) < HIDDEN {
                    sea = x;
                } else {
                    sand = x;
                }
            }
            if on_sand([sea, y]) {
                return [sea, y];
            }
        }
    }
    /// They stay in the water while `resting`, and flee into it from `man`.
    pub fn update(&mut self, dt: f32, resting: bool, man: Option<Point>) {
        for i in 0..self.all.len() {
            let (climb, along) = (self.between(16., 78.), self.between(-1., 1.).signum());
            let (run, pause) = (self.between(0.8, 2.4), self.between(0.5, 2.6));
            let (runs, away) = (self.between(4., 9.).floor(), self.between(4., 13.));
            let height = shore(self.all[i].body.at);
            if self.all[i].aim < 0. && height <= HIDDEN {
                // Home. The next time it comes up somewhere else.
                let landing = self.landing(i);
                let crab = &mut self.all[i];
                crab.body.at = landing;
                (crab.aim, crab.moving, crab.lost) = (0., false, false);
                crab.body.next = away;
                continue;
            }
            let crab = &mut self.all[i];
            let [x, y] = crab.body.at;
            let scared =
                man.is_some_and(|[mx, my]| (mx - x).hypot((my - y) / KZ) < 70. && height > 0.);
            crab.body.next -= dt;
            if (resting || scared) && crab.aim > 0. {
                (crab.aim, crab.moving) = (HIDDEN * 2., true);
                crab.body.next = 5.;
            }
            if crab.aim < 0. && crab.body.next < 0. {
                // Caught between rocks: back up and along the beach, then down again.
                crab.lost = !crab.lost;
                if crab.lost {
                    crab.side = -crab.side;
                }
                crab.body.next = 3.;
            }
            if crab.aim >= 0. && crab.body.next < 0. {
                if crab.aim == 0. {
                    if resting {
                        crab.body.next = away;
                        continue;
                    }
                    (crab.aim, crab.side, crab.runs) = (climb, along, runs);
                    (crab.moving, crab.body.next) = (true, 3.);
                } else if crab.moving {
                    (crab.moving, crab.body.next) = (false, pause);
                } else {
                    crab.runs -= 1.;
                    let home = crab.runs < 0.;
                    (crab.aim, crab.side) = (if home { HIDDEN * 2. } else { climb }, along);
                    (crab.moving, crab.body.next) = (true, if home { 5. } else { run });
                }
            }
            if !crab.moving {
                continue;
            }
            let [top, bottom] = BEACHES[i % 2];
            if y < top {
                crab.side = 1.;
            } else if y > bottom {
                crab.side = -1.;
            }
            // Up the beach, and along it to the south.
            let up =
                ((shore([x, y + 4. * KZ]) - height) / 4.).atan2((shore([x + 4., y]) - height) / 4.);
            let climbing = if crab.lost && crab.aim < 0. {
                0.4
            } else {
                ((crab.aim - height) / 16.).clamp(-1., 1.)
            };
            let aside = crab.side * (1. - climbing.abs() * 0.75);
            let want = up + aside.atan2(climbing);
            // Straight on, or around a rock with the rock always on the same side.
            let free = |a: f32| {
                [5., 13.]
                    .iter()
                    .all(|far| on_sand([x + a.cos() * far, y + a.sin() * far * KZ]))
            };
            crab.body.want = (0..18)
                .map(|i| want + i as f32 * 0.35 * crab.side)
                .find(|a| free(*a))
                .unwrap_or(want);
            let speed = if scared { PACE * 2. } else { PACE };
            crab.body.swim(dt, 9., speed, KZ);
            crab.body.heading = angle(crab.body.heading);
            if on_sand(crab.body.at) {
                crab.way += speed * dt;
            } else {
                crab.body.at = [x, y];
            }
            let look = angle(crab.body.heading + FRAC_PI_2 - crab.face);
            let look = if look.abs() > FRAC_PI_2 {
                angle(look + 2. * FRAC_PI_2)
            } else {
                look
            };
            crab.face = angle(crab.face + look * (dt * 6.).min(1.));
        }
    }
}
fn shore([x, y]: Point) -> f32 {
    land::shore_distance(x, y / KZ)
}
/// Below the lawn and clear of rocks and trunks.
fn on_sand([x, y]: Point) -> bool {
    land::ground(x, y / KZ).step < 0.03 && !land::is_blocked(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crabs_come_up_the_beach_and_go_back_into_the_sea() {
        for seed in [1, 7, 99, 1234, 777] {
            let mut crabs = Crabs::new(seed);
            let (mut ashore, mut trips) = ([false; 4], [0; 4]);
            for _ in 0..30 * 300 {
                let before = crabs.all.each_ref().map(|c| (c.body.at, c.visible()));
                crabs.update(1. / 30., false, None);
                for (i, crab) in crabs.all.iter().enumerate() {
                    let ([x, y], seen) = before[i];
                    let moved = (crab.body.at[0] - x).hypot(crab.body.at[1] - y);
                    assert!(moved < 3. || seen == 0., "crab {i} jumped {moved}");
                    assert!(on_sand(crab.body.at), "crab {i} at {:?}", crab.body.at);
                    if shore(crab.body.at) > 12. {
                        ashore[i] = true;
                    } else if crab.visible() == 0. && ashore[i] {
                        ashore[i] = false;
                        trips[i] += 1;
                    }
                }
            }
            assert!(trips.iter().all(|t| *t > 1), "{trips:?}");
            for _ in 0..30 * 40 {
                crabs.update(1. / 30., true, None);
            }
            assert!(crabs.all.iter().all(|c| c.visible() == 0.), "seed {seed}");
        }
    }
}
