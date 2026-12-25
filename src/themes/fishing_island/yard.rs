//! The chickens, the dog and the cat on the lawn and the ducks on the pond. They live their own
//! life: they only come when food is put out, and nothing about them is saved.

use super::{
    game::{Swimmer, angle},
    route::Walk,
    terrain::{self as land, DECK, HOUSE, KZ, POND, Point},
};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

/// How deep into the pond the ducks keep, away from its stones.
const SHALLOWS: f32 = 26.;

/// Poses of the pictures, by their number.
const STAND: usize = 0;
const SWIM: usize = 0;
const BOW: usize = 1;
const DABBLE: usize = 2;
const SLEEP: usize = 3;

/// Seconds of one dip of the bill: down, under water, up again, and a look around.
const DIP: [f32; 4] = [0.16, 0.8, 0.16, 0.38];
/// From the middle of a duck to its bill when it is in the water.
const BILL: f32 = 23.;

/// Who is fed together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flock {
    Hens,
    /// The dog and the cat.
    Pets,
}
impl Flock {
    pub const ALL: [Self; 2] = [Self::Hens, Self::Pets];
}
/// Where the grain for the chickens is scattered.
pub const GRAIN: Point = [1545., 614.];
/// Where each chicken pecks at it, seen from the grain. The old man stands behind it.
const SEATS: [Point; 4] = [[-29., -4.], [-15., 26.], [18., 26.], [30., -4.]];
/// Seconds until the grain or a bowl is eaten up.
const EATEN: f32 = 12.;
/// Seconds after a meal before they are hungry again.
const FULL: f32 = 900.;

/// How one kind of animal lives on the lawn.
struct Habit {
    name: &'static str,
    /// Where it strolls, and how fast.
    lawn: [Point; 2],
    pace: f32,
    /// Its pictures of walking, and how far it gets in each.
    steps: usize,
    stride: f32,
    /// What it does when it stops: the chickens peck, the others sit down.
    busy: usize,
    asleep: usize,
    /// Seconds it stays in one place.
    stay: [f32; 2],
    /// How much room it takes.
    size: f32,
    /// The way from the door step to its place under the eaves, along the front of the house and
    /// out from the wall.
    nook: &'static [Point],
    /// How far in front of that place its bowl stands.
    bowl: f32,
}
const HEN: Habit = Habit {
    name: "hen0",
    lawn: [[1370., 430.], [1620., 640.]],
    pace: 26.,
    steps: 2,
    stride: 7.,
    busy: 3,
    asleep: 4,
    stay: [1.2, 3.8],
    size: 15.,
    nook: &[],
    bowl: 0.,
};
const HABITS: [Habit; 4] = [
    HEN,
    Habit {
        name: "hen1",
        pace: 24.,
        ..HEN
    },
    Habit {
        name: "dog",
        lawn: [[1330., 440.], [1640., 690.]],
        pace: 46.,
        steps: 4,
        stride: 6.5,
        busy: 5,
        asleep: 6,
        stay: [3., 9.],
        size: 24.,
        nook: &[[-30., 44.], [-58., 17.]],
        bowl: 29.,
    },
    Habit {
        name: "cat",
        lawn: [[1240., 740.], [1420., 900.]],
        pace: 34.,
        steps: 4,
        stride: 4.6,
        busy: 5,
        asleep: 6,
        stay: [4., 12.],
        size: 17.,
        nook: &[[8., 42.], [44., 30.], [72., 16.]],
        bowl: 20.,
    },
];
/// The foot of the door steps, along the house and out from its front wall.
const STEPS: Point = [-10., 84.];

fn by_house([u, v]: Point) -> Point {
    land::house_at(u, HOUSE.d / 2. + v)
}

/// Where the bowls of the dog and of the cat stand, under the eaves.
pub fn bowls() -> [Point; 2] {
    [2, 3].map(|kind: usize| {
        let habit: &Habit = &HABITS[kind];
        let [u, v] = habit.nook[habit.nook.len() - 1];
        by_house([u, v + habit.bowl])
    })
}

/// On its way to its place under the eaves, there, or on the way back to the lawn.
#[derive(Clone, Copy, PartialEq)]
enum Shelter {
    Out,
    Seeking,
    Under,
    Leaving,
}

pub struct Bird {
    pub kind: usize,
    pub body: Swimmer,
    /// Moving on, or busy where it is.
    moving: bool,
    busy: bool,
    shelter: Shelter,
    /// The corners left on the way to its food, or to or from its shelter.
    path: Vec<Point>,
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
            busy: false,
            shelter: Shelter::Out,
            path: Vec::new(),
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
    /// The name of a land animal's picture, and of its shadow.
    pub fn names(&self) -> [String; 2] {
        let habit = &HABITS[self.kind];
        let [side, pose] = self.picture();
        let shadow = if habit.nook.is_empty() {
            format!("henShadow{}", self.kind)
        } else {
            let low = pose == habit.busy || pose == habit.asleep;
            let pose = if low { pose } else { STAND };
            format!("{}Shadow{side}_{pose}", habit.name)
        };
        [format!("{}{side}_{pose}", habit.name), shadow]
    }
    pub fn on_porch(&self) -> bool {
        let [x, y] = self.body.at;
        let [u, v] = land::house_local(x, y);
        u.abs() < HOUSE.w / 2. && (0. ..HOUSE.d / 2. + 74.).contains(&v)
    }
    /// Walks on by `pace` a second in the direction it looks.
    fn stroll(&mut self, dt: f32, eager: f32, pace: f32) {
        let habit = &HABITS[self.kind];
        self.body.swim(dt, eager, pace, KZ);
        self.way += pace * dt;
        self.pose = 1 + (self.way / habit.stride) as usize % habit.steps;
    }
    /// Goes on towards the next corner of its path.
    fn follow(&mut self, dt: f32, pace: f32) {
        let Some(&[x, y]) = self.path.first() else {
            return;
        };
        let (dx, dy) = (x - self.body.at[0], (y - self.body.at[1]) / KZ);
        self.body.want = dy.atan2(dx);
        let left = dx.hypot(dy);
        if left > pace * dt {
            self.body.heading += angle(self.body.want - self.body.heading) * (dt * 10.).min(1.);
            let step = pace * dt / left;
            self.body.at[0] += dx * step;
            self.body.at[1] += dy * step * KZ;
            self.stroll(dt, 0., 0.);
            self.way += pace * dt;
        } else {
            self.body.at = [x, y];
            self.path.remove(0);
        }
    }
    /// Runs to its seat round the grain and pecks at it. True while it eats.
    fn feast(&mut self, dt: f32, seat: Point, walk: &mut Walk) -> bool {
        let [x, y] = self.body.at;
        if (seat[0] - x).hypot((seat[1] - y) / KZ) > 7. {
            if self.path.is_empty() && self.body.next < 0. {
                self.path = walk.route(self.body.at, seat);
                self.body.next = 0.5;
            }
            self.pose = STAND;
            self.follow(dt, HABITS[self.kind].pace * 3.);
            return false;
        }
        self.path.clear();
        self.body.want = ((GRAIN[1] - y) / KZ).atan2(GRAIN[0] - x);
        self.body.swim(dt, 8., 0., KZ);
        // Between two pecks the head comes up.
        self.pose = if (self.body.next + seat[0]).rem_euclid(0.7) < 0.45 {
            HABITS[self.kind].busy
        } else {
            STAND
        };
        true
    }
    /// The dog and the cat know where it is dry, and that is where their bowls are. True while
    /// that keeps this one busy.
    fn hide(&mut self, dt: f32, hiding: bool, night: bool, walk: &mut Walk) -> bool {
        let habit = &HABITS[self.kind];
        let Some(&nook) = habit.nook.last() else {
            return false;
        };
        if hiding && matches!(self.shelter, Shelter::Out | Shelter::Leaving) {
            self.path = if self.on_porch() {
                Vec::new()
            } else {
                walk.route(self.body.at, by_house(STEPS))
            };
            // Without a way it tries again from wherever it strolls to.
            if !self.path.is_empty() || self.on_porch() {
                self.path.extend(habit.nook.iter().map(|p| by_house(*p)));
                self.shelter = Shelter::Seeking;
            }
        } else if !hiding && matches!(self.shelter, Shelter::Seeking | Shelter::Under) {
            self.path.clear();
            self.shelter = Shelter::Out;
            if self.on_porch() {
                let back = habit.nook.iter().rev().skip(1).chain([&STEPS]);
                self.path.extend(back.map(|p| by_house(*p)));
                self.shelter = Shelter::Leaving;
            }
        }
        if self.shelter == Shelter::Out {
            return false;
        }
        if !self.path.is_empty() {
            // It runs home and strolls out again.
            let hurry = if self.shelter == Shelter::Seeking {
                2.2
            } else {
                1.
            };
            self.follow(dt, habit.pace * hurry);
            return true;
        }
        if self.shelter == Shelter::Leaving {
            self.shelter = Shelter::Out;
            self.plan(0., false, STAND);
            return false;
        }
        // Under the eaves it looks out over the yard.
        self.shelter = Shelter::Under;
        debug_assert_eq!(self.body.at, by_house(nook));
        self.body.want = FRAC_PI_2 + HOUSE.yaw;
        self.body.swim(dt, 5., 0., KZ);
        self.pose = if night { habit.asleep } else { habit.busy };
        true
    }
    /// Where a duck's bill touches the water.
    fn bill(&self) -> Point {
        let ([x, y], (sin, cos)) = (self.body.at, self.body.heading.sin_cos());
        [x + cos * BILL, y + sin * BILL * KZ]
    }
    /// Eats from the bowl in front of its place, of which `left` is still there.
    fn eat(&mut self, left: f32) -> bool {
        let there = self.shelter == Shelter::Under
            && angle(self.body.want - self.body.heading).abs() < 0.3
            && left > 0.;
        if there {
            self.pose = HABITS[self.kind].asleep + 1 + (left * EATEN * 3.) as usize % 2;
        }
        there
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
    /// Four chickens, the dog and the cat.
    pub herd: [Bird; 6],
    pub ducks: [Bird; 3],
    /// Where a bill has just broken the water, and how strongly.
    pub splashes: Vec<(Point, f32)>,
    /// How much of the last grain, and of what was in each bowl, is left: 1 to 0.
    pub grain: f32,
    pub food: [f32; 2],
    /// Seconds before each flock is hungry again.
    full: [f32; 2],
    /// Where the old man was a moment ago.
    man: Option<Point>,
    settled: bool,
    seed: u32,
}
impl Yard {
    pub fn new(seed: u32) -> Self {
        Self {
            herd: [
                Bird::new(1, [1500., 470.], 2.6),
                Bird::new(0, [1460., 500.], 0.4),
                Bird::new(0, [1530., 540.], 3.4),
                Bird::new(0, [1450., 610.], 5.6),
                Bird::new(2, [1400., 660.], 0.6),
                Bird::new(3, [1330., 850.], 1.2),
            ],
            ducks: [
                Bird::new(0, [1520., 1000.], 2.8),
                Bird::new(1, [1492., 1024.], 3.),
                Bird::new(0, [1340., 1010.], 0.5),
            ],
            splashes: Vec::new(),
            grain: 0.,
            food: [0.; 2],
            full: [0.; 2],
            man: None,
            settled: false,
            seed: seed.max(1),
        }
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        land::lerp(a, b, crate::themes::random_unit(&mut self.seed))
    }
    /// Puts food out for them; they come for it whatever they are doing.
    pub fn feed(&mut self, flock: Flock) {
        match flock {
            Flock::Hens => self.grain = 1.,
            Flock::Pets => self.food = [1.; 2],
        }
        self.full[flock as usize] = FULL;
    }
    pub fn is_hungry(&self, flock: Flock) -> bool {
        self.full[flock as usize] <= 0.
    }
    /// Whose animal or bowl is at the screen point.
    pub fn hit(&self, p: Point) -> Option<Flock> {
        let covers = |at: Point, wide: f32, tall: f32| {
            let [x, y] = land::lift(at, 0.);
            (p[0] - x).abs() < wide && (y - tall..y + 7.).contains(&p[1])
        };
        let animal = self.herd.iter().find(|animal| {
            let size = HABITS[animal.kind].size;
            covers(animal.body.at, size, size * 1.9)
        });
        match animal {
            Some(animal) if HABITS[animal.kind].nook.is_empty() => Some(Flock::Hens),
            Some(_) => Some(Flock::Pets),
            None => (bowls().into_iter())
                .any(|bowl| covers(bowl, 13., 12.))
                .then_some(Flock::Pets),
        }
    }
    /// `resting` at night and in a storm: the chickens sit down and the ducks sleep afloat.
    /// `hiding` from the dark and the rain, the dog and the cat go under the eaves. All of them
    /// step out of the way of `man`.
    pub fn update(
        &mut self,
        dt: f32,
        resting: bool,
        hiding: bool,
        man: Option<Point>,
        walk: &mut Walk,
    ) {
        let going = match (man, self.man) {
            (Some(now), Some(before)) => [0, 1].map(|k| (now[k] - before[k]) / dt.max(1e-3)),
            _ => [0.; 2],
        };
        self.man = man;
        self.full = self.full.map(|left| (left - dt).max(0.));
        if !std::mem::replace(&mut self.settled, true) && hiding {
            for pet in &mut self.herd {
                if let Some(nook) = HABITS[pet.kind].nook.last() {
                    pet.body.at = by_house(*nook);
                    pet.shelter = Shelter::Under;
                }
            }
        }
        for i in 0..self.herd.len() {
            let habit = &HABITS[self.herd[i].kind];
            let turn = self.between(-1.9, 1.9);
            let (wait, walking) = (
                self.between(habit.stay[0], habit.stay[1]),
                self.between(1., 3.4),
            );
            let hungry = self.between(0., 1.) < 0.7;
            let animal = &mut self.herd[i];
            if let Some(food) = animal.kind.checked_sub(2).map(|pet| &mut self.food[pet]) {
                let busy = animal.hide(dt, hiding || *food > 0., resting, walk);
                if animal.eat(*food) {
                    *food = (*food - dt / EATEN).max(0.);
                }
                if busy {
                    continue;
                }
            }
            animal.body.next -= dt;
            let [x, y] = animal.body.at;
            let room = habit.size + if going == [0.; 2] { 12. } else { 32. };
            let aside = man.and_then(|man| sidestep([x, y], animal.body.heading, man, going, room));
            if let Some(aside) = aside {
                animal.plan(0.3, true, STAND);
                animal.path.clear();
                animal.body.want = aside;
                animal.stroll(dt, 14., 88.);
                if !land::is_free(animal.body.at[0], animal.body.at[1]) {
                    animal.body.at = [x, y];
                }
                continue;
            }
            if self.grain > 0. && habit.nook.is_empty() {
                let seat = [0, 1].map(|k| GRAIN[k] + SEATS[i][k]);
                if animal.feast(dt, seat, walk) {
                    self.grain = (self.grain - dt / EATEN / SEATS.len() as f32).max(0.);
                }
                continue;
            }
            animal.path.clear();
            if resting {
                animal.plan(turn.abs(), false, habit.asleep);
                continue;
            }
            if animal.body.next < 0. {
                if animal.moving {
                    animal.plan(wait, false, STAND);
                    animal.busy = hungry;
                } else {
                    animal.body.want = animal.body.heading + turn;
                    animal.plan(walking, true, STAND);
                }
            }
            if !animal.moving {
                // Between two pecks the head comes up.
                let down = !habit.nook.is_empty() || animal.body.next.fract() < 0.6;
                animal.pose = if animal.busy && down {
                    habit.busy
                } else {
                    STAND
                };
                continue;
            }
            let middle = [0, 1].map(|k| (habit.lawn[0][k] + habit.lawn[1][k]) / 2.);
            let (sin, cos) = animal.body.heading.sin_cos();
            let ahead = [x + cos * 16., y + sin * 16. * KZ];
            // Whoever had to leave the lawn may walk back to it.
            let inside = (0..2).all(|k| {
                (habit.lawn[0][k]..habit.lawn[1][k]).contains(&ahead[k])
                    || (ahead[k] - middle[k]).abs() < (animal.body.at[k] - middle[k]).abs()
            });
            if inside && land::is_free(ahead[0], ahead[1]) {
                animal.stroll(dt, 4., habit.pace);
                if !land::is_free(animal.body.at[0], animal.body.at[1]) {
                    animal.body.at = [x, y]; // It brushed past a corner.
                }
            } else {
                // Something is in the way: turn on the spot towards the middle of the lawn.
                animal.body.want = ((middle[1] - y) / KZ).atan2(middle[0] - x) + turn * 0.6;
                animal.body.swim(dt, 6., 0., KZ);
                animal.pose = STAND;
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
        spread(
            &mut self.herd,
            |bird| HABITS[bird.kind].size,
            |[x, y]| land::is_free(x, y),
        );
        spread(&mut self.ducks, |_| 23., open_water);
        for bird in self.herd.iter_mut().chain(&mut self.ducks) {
            bird.body.heading = angle(bird.body.heading).rem_euclid(TAU);
        }
    }
}
/// The heading that takes somebody at `at` out of the way of a man who covers `going` within the
/// next second, when he comes closer than `room`.
fn sidestep(at: Point, heading: f32, man: Point, going: Point, room: f32) -> Option<f32> {
    let clearance = |p: Point| {
        let (dx, dz) = (going[0], going[1] / KZ);
        let (px, pz) = (p[0] - man[0], (p[1] - man[1]) / KZ);
        let t = ((px * dx + pz * dz) / (dx * dx + dz * dz).max(0.01)).clamp(0., 1.);
        (px - dx * t).hypot(pz - dz * t)
    };
    if clearance(at) >= room {
        return None;
    }
    let step = |a: f32, far: f32| [at[0] + a.cos() * far, at[1] + a.sin() * far * KZ];
    (0..16)
        .map(|i| i as f32 / 16. * TAU)
        .filter(|a| {
            [10., 24.].iter().all(|far| {
                let [x, y] = step(*a, *far);
                land::is_free(x, y)
            })
        })
        .max_by(|a, b| {
            // Rather on along its own way than back.
            let worth = |a: f32| clearance(step(a, 24.)) + (a - heading).cos() * 5.;
            worth(*a).total_cmp(&worth(*b))
        })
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
/// Pushes animals apart that are closer than their sizes, as long as the new place is allowed.
fn spread(birds: &mut [Bird], size: fn(&Bird) -> f32, allowed: fn(Point) -> bool) {
    for i in 1..birds.len() {
        let (before, rest) = birds.split_at_mut(i);
        for other in before {
            if rest[0].shelter != Shelter::Out || other.shelter != Shelter::Out {
                continue;
            }
            let room = size(other) + size(&rest[0]);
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
            let (mut yard, mut walk) = (Yard::new(seed), Walk::default());
            let starts: Vec<_> = yard.herd.iter().map(|h| h.body.at).collect();
            let (mut dabbled, mut busy, mut farthest) = (false, [false; 6], [0f32; 6]);
            let mut swum = [0f32; 3];
            let (mut rocked, mut splashes, mut fastest) = (0f32, 0, 0f32);
            for _ in 0..30 * 600 {
                let speeds = yard.ducks.each_ref().map(|d| d.body.speed);
                yard.update(1. / 30., false, false, None, &mut walk);
                for (at, _) in yard.splashes.drain(..) {
                    assert!(
                        land::pond_distance(at[0], at[1] / KZ) > 8.,
                        "splash at {at:?}"
                    );
                    splashes += 1;
                }
                for (i, animal) in yard.herd.iter().enumerate() {
                    let ([x, y], start) = (animal.body.at, starts[i]);
                    assert!(land::is_free(x, y), "animal {i} at {x} {y}");
                    busy[i] |= animal.pose == HABITS[animal.kind].busy;
                    farthest[i] = farthest[i].max((x - start[0]).hypot(y - start[1]));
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
            assert!(dabbled && busy == [true; 6]);
            assert!(farthest.iter().all(|far| *far > 45.), "{farthest:?}");
            assert!(swum.iter().all(|far| *far > 60.), "{swum:?}");
            assert!((0.3..3.).contains(&rocked), "{rocked}");
            assert!(splashes > 100 && (12. ..30.).contains(&fastest));
            yard.update(1. / 30., true, false, None, &mut walk);
            assert!(yard.herd.iter().all(|a| a.pose == HABITS[a.kind].asleep));
            assert!(yard.ducks.iter().all(|d| d.pose == SLEEP));
            yard.update(4., false, false, None, &mut walk);
            assert!(yard.herd[..4].iter().all(|h| h.pose != HEN.asleep));
        }
    }
    #[test]
    fn the_dog_and_the_cat_wait_under_the_eaves_until_it_is_dry_and_light() {
        for seed in [1, 7, 99] {
            let (mut yard, mut walk) = (Yard::new(seed), Walk::default());
            let mut run = |yard: &mut Yard, seconds: i32, resting, hiding| {
                for _ in 0..30 * seconds {
                    let before = yard.herd.each_ref().map(|a| a.body.at);
                    yard.update(1. / 30., resting, hiding, None, &mut walk);
                    for (animal, [x, y]) in yard.herd.iter().zip(before) {
                        let [ax, ay] = animal.body.at;
                        assert!((ax - x).hypot(ay - y) < 6., "{} jumped", animal.kind);
                    }
                }
            };
            let nook = |i: usize| by_house(*HABITS[yard_kind(i)].nook.last().unwrap());
            run(&mut yard, 20, false, false);
            run(&mut yard, 15, false, true);
            for i in [4, 5] {
                assert_eq!(yard.herd[i].body.at, nook(i));
                assert_eq!(yard.herd[i].pose, HABITS[yard.herd[i].kind].busy);
            }
            run(&mut yard, 1, true, true);
            assert!(yard.herd.iter().all(|a| a.pose == HABITS[a.kind].asleep));
            // Called back into the rain on the way out.
            run(&mut yard, 1, false, false);
            run(&mut yard, 5, false, true);
            assert!([4, 5].iter().all(|i| yard.herd[*i].body.at == nook(*i)));
            run(&mut yard, 60, false, false);
            for animal in &yard.herd[4..] {
                let [x, y] = animal.body.at;
                assert!(!animal.on_porch() && land::is_free(x, y));
            }
        }
        let mut yard = Yard::new(5);
        yard.update(1. / 30., true, true, None, &mut Walk::default());
        assert!(yard.herd[4..].iter().all(|a| a.shelter == Shelter::Under));
    }
    #[test]
    fn they_come_for_their_food_by_day_and_at_night_and_eat_it_up() {
        for (seed, night) in [(1, false), (7, true), (99, false), (5, true)] {
            let (mut yard, mut walk) = (Yard::new(seed), Walk::default());
            let mut ate = [false; 6];
            let mut run = |yard: &mut Yard, seconds: i32, ate: &mut [bool; 6]| {
                for _ in 0..30 * seconds {
                    let before = yard.herd.each_ref().map(|a| a.body.at);
                    yard.update(1. / 30., night, night, None, &mut walk);
                    for (i, animal) in yard.herd.iter().enumerate() {
                        let ([x, y], [ax, ay]) = (before[i], animal.body.at);
                        assert!((ax - x).hypot(ay - y) < 6., "{i} jumped");
                        let pet = animal.pose > HABITS[animal.kind].asleep;
                        ate[i] |= if i < 4 { animal.pose == HEN.busy } else { pet };
                    }
                }
            };
            yard.update(1. / 30., night, night, None, &mut Walk::default());
            run(&mut yard, 20, &mut [false; 6]);
            assert!(Flock::ALL.iter().all(|flock| yard.is_hungry(*flock)));
            yard.feed(Flock::Hens);
            yard.feed(Flock::Pets);
            assert!(!Flock::ALL.iter().any(|flock| yard.is_hungry(*flock)));
            run(&mut yard, 40, &mut ate);
            assert_eq!(ate, [true; 6], "seed {seed}");
            assert_eq!((yard.grain, yard.food), (0., [0.; 2]), "seed {seed}");
            run(&mut yard, 20, &mut ate);
            let asleep = yard.herd.iter().all(|a| a.pose == HABITS[a.kind].asleep);
            assert_eq!(asleep, night, "seed {seed}");
        }
        for seat in SEATS {
            assert!(land::is_free(GRAIN[0] + seat[0], GRAIN[1] + seat[1]));
        }
    }
    fn yard_kind(i: usize) -> usize {
        i - 2
    }
    #[test]
    fn animals_step_aside_when_the_old_man_walks_by() {
        let way = [
            [1562., 470.],
            [1530., 520.],
            [1480., 566.],
            [1396., 594.],
            [1306., 582.],
        ];
        for seed in 1..=12 {
            let (mut yard, mut walk) = (Yard::new(seed), Walk::default());
            let (mut man, mut next, mut closest) = (way[0], 1i32, f32::MAX);
            let mut turn = 1;
            for _ in 0..30 * 120 {
                let [x, y]: Point = way[next as usize];
                let (dx, dy) = (x - man[0], y - man[1]);
                let left = dx.hypot(dy / KZ);
                let step = (112. / 30f32).min(left);
                man = [man[0] + dx / left * step, man[1] + dy / left * step];
                if left < 4. {
                    man = [x, y];
                    if next == 0 || next == 4 {
                        turn = -turn;
                    }
                    next = if next == 4 {
                        3
                    } else if next == 0 {
                        1
                    } else {
                        next + turn
                    };
                }
                yard.update(1. / 30., false, false, Some(man), &mut walk);
                for animal in &yard.herd {
                    let [ax, ay] = animal.body.at;
                    closest = closest.min((ax - man[0]).hypot((ay - man[1]) / KZ));
                }
            }
            assert!(closest > 16., "seed {seed}: {closest}");
        }
    }
}
