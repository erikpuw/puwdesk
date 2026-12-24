//! The chickens on the lawn and the ducks on the pond. They live their own life: nobody orders
//! them about, and nothing about them is saved.

use super::{
    game::{Swimmer, angle},
    terrain::{self as land, DECK, KZ, POND, Point},
};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

/// The lawn between the house and the garden, where the chickens look for food.
const LAWN: [Point; 2] = [[1370., 430.], [1620., 640.]];
/// How deep into the pond the ducks keep, away from its stones.
const SHALLOWS: f32 = 26.;

/// Poses of the pictures, by their number.
const STAND: usize = 0;
const PECK: usize = 3;
const SIT: usize = 4;
const SWIM: usize = 0;
const BOW: usize = 1;
const DABBLE: usize = 2;
const SLEEP: usize = 3;

/// Seconds of one dip of the bill: down, under water, up again, and a look around.
const DIP: [f32; 4] = [0.16, 0.8, 0.16, 0.38];
/// From the middle of a duck to its bill when it is in the water.
const BILL: f32 = 23.;

pub struct Bird {
    pub kind: usize,
    pub body: Swimmer,
    /// Moving on, or busy where it is.
    moving: bool,
    pecking: bool,
    pose: usize,
    /// Length of its way so far.
    way: f32,
    /// How fast a duck is turning, in radians per second.
    pub turning: f32,
    /// How far a duck has been pushed out of the water, and how fast it is moving up.
    pub heave: f32,
    rise: f32,
}
impl Bird {
    fn new(kind: usize, at: Point, heading: f32) -> Self {
        let body = Swimmer {
            at,
            heading,
            want: heading,
            ..Swimmer::default()
        };
        Self {
            kind,
            body,
            moving: false,
            pecking: false,
            pose: STAND,
            way: 0.,
            turning: 0.,
            heave: 0.,
            rise: 0.,
        }
    }
    /// The number of its direction and of its pose in the names of its pictures.
    pub fn picture(&self) -> [usize; 2] {
        let face = FRAC_PI_2 - self.body.heading;
        [
            (face / FRAC_PI_4).round().rem_euclid(8.) as usize,
            self.pose,
        ]
    }
    /// Where a duck's bill touches the water.
    fn bill(&self) -> Point {
        let ([x, y], (sin, cos)) = (self.body.at, self.body.heading.sin_cos());
        [x + cos * BILL, y + sin * BILL * KZ]
    }
    /// A duck floats like a cork: pushed down or up, it rocks until the water has calmed it.
    fn float(&mut self, dt: f32) {
        let dt = dt.min(0.05); // A longer step would throw it out of the water.
        self.rise += (-55. * self.heave - 3.2 * self.rise) * dt;
        self.heave += self.rise * dt;
    }
    /// Its next plan once `body.next` seconds have passed.
    fn plan(&mut self, seconds: f32, moving: bool, pose: usize) {
        self.body.next = seconds;
        self.moving = moving;
        self.pose = pose;
    }
}

pub struct Yard {
    pub hens: [Bird; 4],
    pub ducks: [Bird; 3],
    /// Where a bill has just broken the water, and how strongly.
    pub splashes: Vec<(Point, f32)>,
    seed: u32,
}
impl Yard {
    pub fn new(seed: u32) -> Self {
        Self {
            hens: [
                Bird::new(1, [1500., 470.], 2.6),
                Bird::new(0, [1460., 500.], 0.4),
                Bird::new(0, [1530., 540.], 3.4),
                Bird::new(0, [1450., 610.], 5.6),
            ],
            ducks: [
                Bird::new(0, [1520., 1000.], 2.8),
                Bird::new(1, [1492., 1024.], 3.),
                Bird::new(0, [1340., 1010.], 0.5),
            ],
            splashes: Vec::new(),
            seed: seed.max(1),
        }
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        land::lerp(a, b, crate::themes::random_unit(&mut self.seed))
    }
    /// `resting` at night and in a storm: the chickens sit down and the ducks sleep afloat.
    pub fn update(&mut self, dt: f32, resting: bool) {
        for i in 0..self.hens.len() {
            let turn = self.between(-1.9, 1.9);
            let (wait, walk) = (self.between(1.2, 3.8), self.between(1., 3.4));
            let hungry = self.between(0., 1.) < 0.7;
            let hen = &mut self.hens[i];
            hen.body.next -= dt;
            if resting {
                hen.plan(turn.abs(), false, SIT);
                continue;
            }
            if hen.body.next < 0. {
                if hen.moving {
                    hen.plan(wait, false, STAND);
                    hen.pecking = hungry;
                } else {
                    hen.body.want = hen.body.heading + turn;
                    hen.plan(walk, true, STAND);
                }
            }
            if !hen.moving {
                // Between two pecks the head comes up.
                let down = hen.pecking && hen.body.next.fract() < 0.6;
                hen.pose = if down { PECK } else { STAND };
                continue;
            }
            let pace = 24. + i as f32 * 2.;
            let [x, y] = hen.body.at;
            let (sin, cos) = hen.body.heading.sin_cos();
            let ahead = [x + cos * 16., y + sin * 16. * KZ];
            let inside = (0..2).all(|k| (LAWN[0][k]..LAWN[1][k]).contains(&ahead[k]));
            if inside && land::is_free(ahead[0], ahead[1]) {
                hen.body.swim(dt, 4., pace, KZ);
                if !land::is_free(hen.body.at[0], hen.body.at[1]) {
                    hen.body.at = [x, y]; // It brushed past a corner.
                }
                hen.way += pace * dt;
                hen.pose = 1 + (hen.way / 7.) as usize % 2;
            } else {
                // Something is in the way: turn on the spot towards the middle of the lawn.
                let middle = [0, 1].map(|k| (LAWN[0][k] + LAWN[1][k]) / 2.);
                hen.body.want = ((middle[1] - y) / KZ).atan2(middle[0] - x) + turn * 0.6;
                hen.body.swim(dt, 6., 0., KZ);
                hen.pose = STAND;
            }
        }
        for i in 0..self.ducks.len() {
            let turn = self.between(-1.4, 1.4);
            let (dips, swim) = (self.between(1., 4.).floor(), self.between(4., 9.));
            let stroke = (self.ducks[i].way * 0.42).sin();
            let others = self.ducks.each_ref().map(|d| d.body.at);
            let duck = &mut self.ducks[i];
            duck.body.next -= dt;
            duck.float(dt);
            if resting {
                duck.plan(turn.abs(), false, SLEEP);
            }
            if !resting && duck.body.next < 0. {
                let bill = duck.bill();
                if duck.moving && !open_water(bill) {
                    duck.plan(0.5, true, SWIM); // Not on the stones or the deck.
                } else if duck.moving {
                    duck.plan(dips * DIP.iter().sum::<f32>(), false, SWIM);
                } else {
                    duck.body.want = duck.body.heading + turn;
                    duck.plan(swim, true, SWIM);
                }
            }
            if !duck.moving && !resting && duck.body.speed < 6. {
                let bill = duck.bill();
                let wet = land::pond_distance(bill[0], bill[1] / KZ) > 8.;
                let pose = if wet { dip(duck.body.next) } else { SWIM };
                if wet && pose != duck.pose && DABBLE == pose.max(duck.pose) {
                    let (strength, push) = if pose == DABBLE {
                        (0.55, -9.)
                    } else {
                        (0.4, 6.)
                    };
                    self.splashes.push((bill, strength));
                    duck.rise += push;
                }
                duck.pose = pose;
            }
            let [x, y] = duck.body.at;
            let near = (0..others.len()).find(|&k| {
                let [ox, oy] = others[k];
                k != i && (ox - x).hypot((oy - y) / KZ) < 62.
            });
            let away = if depth(duck.body.at) < SHALLOWS + 14. {
                Some(POND.at)
            } else if (x - DECK.x).abs() < DECK.half + 34. && y < DECK.y1 + 20. {
                // Round the little deck, not through its posts.
                Some([x + (x - DECK.x).signum() * 40., y + 60.])
            } else {
                near.map(|k| [x * 2. - others[k][0], y * 2. - others[k][1]])
            };
            if let (Some([ax, ay]), true) = (away, duck.moving) {
                duck.body.want = ((ay - y) / KZ).atan2(ax - x);
            }
            // Its feet push in strokes; without them it glides on until the water stops it.
            let (pace, grip) = if duck.moving {
                ((15. + i as f32 * 2.) * (1. + 0.22 * stroke), 1.6)
            } else {
                (0., 1.1)
            };
            duck.body.speed += (pace - duck.body.speed) * (dt * grip).min(1.);
            let (speed, before) = (duck.body.speed, duck.body.heading);
            // It needs way on to turn.
            duck.body.swim(dt, 1.5 * (speed / 14.).min(1.), speed, KZ);
            duck.way += speed * dt;
            let turning = angle(duck.body.heading - before) / dt.max(1e-3);
            duck.turning += (turning - duck.turning) * (dt * 3.).min(1.);
            if !open_water(duck.body.at) {
                duck.body.at = [x, y];
            }
        }
        // Nobody walks or swims through another.
        spread(&mut self.hens, 30., |[x, y]| land::is_free(x, y));
        spread(&mut self.ducks, 46., open_water);
        for bird in self.hens.iter_mut().chain(&mut self.ducks) {
            bird.body.heading = angle(bird.body.heading).rem_euclid(TAU);
        }
    }
}
/// The pose of a duck that has this many seconds of dabbling left.
fn dip(left: f32) -> usize {
    let mut at = DIP.iter().sum::<f32>() - left.max(0.).rem_euclid(DIP.iter().sum());
    for (seconds, pose) in DIP.into_iter().zip([BOW, DABBLE, BOW, SWIM]) {
        if at < seconds {
            return pose;
        }
        at -= seconds;
    }
    SWIM
}
/// How far a duck is from the rim. The stones in front stand up and hide the water behind them.
fn depth([x, y]: Point) -> f32 {
    land::pond_distance(x, y / KZ).min(land::pond_distance(x, (y + 12.) / KZ))
}
/// Where a duck may be: off the pond's stones and clear of the little deck.
fn open_water([x, y]: Point) -> bool {
    depth([x, y]) > SHALLOWS && ((x - DECK.x).abs() > DECK.half + 12. || y > DECK.y1 + 8.)
}
/// Pushes birds apart that are closer than `room`, as long as the new place is allowed.
fn spread(birds: &mut [Bird], room: f32, allowed: fn(Point) -> bool) {
    for i in 1..birds.len() {
        let (before, rest) = birds.split_at_mut(i);
        for other in before {
            let ([ax, ay], [bx, by]) = (other.body.at, rest[0].body.at);
            let (dx, dy) = (bx - ax, (by - ay) / KZ);
            let distance = dx.hypot(dy).max(0.1);
            if distance < room {
                let push = (room - distance) * 0.12 / distance;
                let to = [bx + dx * push, by + dy * push * KZ];
                if allowed(to) {
                    rest[0].body.at = to;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn birds_keep_to_their_places_and_rest_when_told() {
        for seed in [1, 7, 99] {
            let mut yard = Yard::new(seed);
            let starts: Vec<_> = yard.hens.iter().map(|h| h.body.at).collect();
            let (mut pecked, mut dabbled, mut farthest) = (false, false, 0f32);
            let mut swum = [0f32; 3];
            let (mut rocked, mut splashes, mut fastest) = (0f32, 0, 0f32);
            for _ in 0..30 * 600 {
                let speeds = yard.ducks.each_ref().map(|d| d.body.speed);
                yard.update(1. / 30., false);
                for (at, _) in yard.splashes.drain(..) {
                    assert!(
                        land::pond_distance(at[0], at[1] / KZ) > 8.,
                        "splash at {at:?}"
                    );
                    splashes += 1;
                }
                for (hen, start) in yard.hens.iter().zip(&starts) {
                    let [x, y] = hen.body.at;
                    assert!(land::is_free(x, y), "hen at {x} {y}");
                    pecked |= hen.pose == PECK;
                    farthest = farthest.max((x - start[0]).hypot(y - start[1]));
                }
                for (duck, swum) in yard.ducks.iter().zip(&mut swum) {
                    let [x, y] = duck.body.at;
                    *swum = swum.max((x - POND.at[0]).abs());
                    assert!(
                        open_water([x, y]) && !land::on_deck(x, y, 0.),
                        "duck at {x} {y}"
                    );
                    dabbled |= duck.pose == DABBLE;
                    rocked = rocked.max(duck.heave.abs());
                    fastest = fastest.max(duck.body.speed);
                }
                for (duck, speed) in yard.ducks.iter().zip(speeds) {
                    // The water neither stops nor starts a duck at once.
                    assert!((duck.body.speed - speed).abs() < 1.5);
                }
            }
            assert!(pecked && dabbled && farthest > 60., "{farthest}");
            assert!(swum.iter().all(|far| *far > 60.), "{swum:?}");
            assert!((0.3..3.).contains(&rocked), "{rocked}");
            assert!(splashes > 100 && (12. ..30.).contains(&fastest));
            yard.update(1. / 30., true);
            assert!(yard.hens.iter().all(|h| h.pose == SIT));
            assert!(yard.ducks.iter().all(|d| d.pose == SLEEP));
            yard.update(4., false);
            assert!(yard.hens.iter().all(|h| h.pose != SIT));
        }
    }
}
