//! The rules of the island: what the old man does, what grows, what bites. Nothing here draws.

use super::{
    atlas,
    crabs::Crabs,
    data::{COCONUT, CROPS, EGGS, FISH, GOODS, POND_FISH, POND_KINDS, Rarity, TREE_GOODS},
    route::Walk,
    save::{Catch, Progress},
    terrain::{
        self as land, BED, BEDS, CROP_BOARD, DECK, FISH_BOARD, FRUIT_SPOTS, HOUSE, KY, KZ, PALMS,
        PIER, PLANT_SPOTS, POND, Point, SHEDS, TREES, lerp, smooth,
    },
    yard::{Flock, GRAIN, Yard, bowls},
};
use crate::{
    audio::Cue,
    i18n::{Language, Words},
    mood::Sky,
    themes::weather::Weather,
};
use std::f32::consts::{PI, TAU};

/// Seconds a vegetable bed or a school of pond fish needs for each stage.
const BED_STAGE: f32 = 600.;
/// Seconds a fruit tree needs for each stage.
const TREE_STAGE: f32 = 3600.;
/// Seconds until a shaken tree is full of ripe fruit again.
const FRUIT_BACK: f32 = 1800.;
/// How much faster watered plants and fed fish grow, while one stage's time lasts.
const CARE: f32 = 2.4;
pub const RIPE: u8 = 3;
pub const FULL_TREE: f32 = FRUIT_SPOTS.len() as f32;

const DOOR_TIME: f32 = 2.;
/// Seconds into passing the door when it starts to swing shut.
const DOOR_SHUTS: f32 = 1.3;
/// Seconds into a cast when the rod swings, so that its sound ends as the float lands.
const ROD_SWINGS: f32 = 0.3;
/// A board left open closes by itself, so it never covers the desktop for good.
const BOARD_TIME: f32 = 90.;
/// Where he casts when the pier itself is clicked.
const USUAL_CAST: Point = [590., 700.];
/// Places he likes to stroll to between chores and fishing spells.
const STROLL_SPOTS: [Point; 6] = [
    [1170., 660.],
    [1420., 560.],
    [1350., 920.],
    [1540., 460.],
    [1400., 760.],
    [1240., 580.],
];

/// Hours at which the animals get their two meals.
const MEALS: [f32; 2] = [6., 15.];
/// The hour at which the birds have laid, and how many eggs chickens and ducks lay a day.
const LAID: f32 = 6.;
const LAYERS: [u32; 2] = [3, 2];

/// The moment on the user's clock.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    /// Seconds since 1970, for what grows while the wallpaper is not shown.
    pub unix: f64,
    /// Local time of day, 0 to 24.
    pub hour: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Board {
    Fish,
    Goods,
}
impl Board {
    pub const ALL: [Self; 2] = [Self::Fish, Self::Goods];
    pub fn at(self) -> Point {
        match self {
            Self::Fish => FISH_BOARD,
            Self::Goods => CROP_BOARD,
        }
    }
    pub fn picture(self) -> &'static str {
        match self {
            Self::Fish => "board_fish",
            Self::Goods => "board_crop",
        }
    }
}

/// Something he can be sent to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Job {
    Fish,
    Bed(usize),
    Tree(usize),
    Palm(usize),
    House,
    Pond,
    Animals(Flock),
    /// The eggs of the chickens or of the ducks, by place in `SHEDS`.
    Eggs(usize),
    Walk(Point),
}
impl Job {
    fn spot(self) -> Point {
        match self {
            Self::Fish => PIER.seat,
            Self::Bed(i) => [BEDS[i][0] - 34., BEDS[i][1] + BED[1] + 17.],
            Self::Tree(i) => [TREES[i][0] - 37., TREES[i][1] + 5.],
            Self::Palm(i) => [PALMS[i].at[0] + 37., PALMS[i].at[1] + 4.],
            Self::House => land::door(),
            Self::Pond => [DECK.x, DECK.y1 - 9.],
            Self::Animals(Flock::Hens) => [GRAIN[0] + 10., GRAIN[1] - 36.],
            Self::Animals(Flock::Pets) => land::door(),
            Self::Eggs(i) => SHEDS[i].beside_door([-32., 32.][i]),
            Self::Walk(to) => to,
        }
    }
}

/// What a point of the screen belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    OpenBoard,
    Board(Board),
    Man,
    Pier,
    Sea,
    /// The water kept calm for the desktop icons.
    Calm,
    Job(Job),
}

/// What he is busy with, standing in one place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Enter,
    Leave,
    Rest,
    Sow(usize),
    Water(usize),
    Pick(usize),
    PlantTree(usize),
    WaterTree(usize),
    ShakeTree(usize),
    ShakePalm(usize),
    Stock,
    Feed,
    Net,
    Serve(Flock),
    Gather(usize),
    Wave,
    Pause,
}
impl Act {
    fn length(self) -> f32 {
        match self {
            Self::Enter | Self::Leave => DOOR_TIME,
            Self::Rest => 9.,
            Self::Sow(_) | Self::Pick(_) | Self::PlantTree(_) | Self::Gather(_) => 1.6,
            Self::Water(_) | Self::WaterTree(_) | Self::Net => 2.2,
            Self::ShakeTree(_) => 1.5,
            Self::ShakePalm(_) => 1.4,
            Self::Stock => 1.8,
            Self::Serve(_) => 2.4,
            Self::Feed => 3.2,
            Self::Wave => 1.7,
            Self::Pause => 4.5,
        }
    }
}

/// A bed, a tree or the pond: empty at stage 0, ripe at stage 3.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Plot {
    pub kind: usize,
    pub stage: u8,
    /// How far into the stage it is, 0 to 1.
    pub grown: f32,
    /// How much of the last watering or feeding is left, 0 to 1.
    pub care: f32,
}
impl Plot {
    pub fn new(kind: usize, stage: u8) -> Self {
        Self {
            kind,
            stage,
            ..Self::default()
        }
    }
    /// Lets `seconds` pass; true when it reached another stage.
    pub fn ripen(&mut self, mut seconds: f32, stage: f32) -> bool {
        let before = self.stage;
        while seconds > 0. && (1..RIPE).contains(&self.stage) {
            let rate = if self.care > 0. { CARE } else { 1. };
            let mut step = seconds.min((1. - self.grown) * stage / rate);
            if self.care > 0. {
                step = step.min(self.care * stage);
            }
            self.grown += step * rate / stage;
            self.care = fade(self.care, step / stage);
            seconds -= step;
            if self.grown > 0.9999 {
                self.stage += 1;
                self.grown = 0.;
            }
        }
        self.care = fade(self.care, seconds.max(0.) / stage);
        self.stage != before
    }
}
/// Counts down to exactly 0, so leftovers of rounding never keep a loop going.
fn fade(value: f32, by: f32) -> f32 {
    let left = value - by;
    if left < 1e-4 { 0. } else { left }
}

#[derive(Default)]
pub struct Man {
    /// The game point he stands on.
    pub at: Point,
    /// Which way he looks; 0 faces the viewer.
    pub face: f32,
    pub path: Vec<Point>,
    /// Length of his way so far, in double steps.
    pub step: f32,
    pub act: Option<Act>,
    /// Seconds into `act`.
    pub since: f32,
    pub task: Option<Job>,
    pub inside: bool,
    /// How far the door is open, 0 to 1.
    pub door: f32,
}
impl Man {
    pub fn in_doorway(&self) -> bool {
        matches!(self.act, Some(Act::Enter | Act::Leave))
    }
    fn turn(&mut self, to: f32, by: f32) {
        self.face += angle(to - self.face) * by.min(1.);
    }
}
/// The same angle between -PI and PI.
pub fn angle(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Cast,
    Wait,
    Bite,
    Reel,
    Show,
}
/// The line in the water.
#[derive(Default)]
pub struct Angling {
    pub on: bool,
    pub phase: Phase,
    /// Seconds into the phase.
    pub since: f32,
    pub float: Point,
    /// How far the fish has pulled the float from its place, and where it is running to.
    pub pull: Point,
    run: Point,
    /// Seconds before it turns, and the side it runs to: 1 or -1.
    turns: f32,
    pub side: f32,
    /// Seconds since it last jumped out of the water.
    pub leap: f32,
    /// Seconds before the float sends out its next ring.
    ripple: f32,
    /// Seconds of waiting before the next bite.
    pub bite: f32,
    pub fish: usize,
    pub size: u32,
    /// The first of its kind.
    pub fresh: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BitKind {
    Crop(usize),
    Fruit(usize),
    Coconut,
    Egg(usize),
    Catch(usize),
    Drop,
    Pellet,
    Leaf,
}
/// Something flying through the air, in screen points.
pub struct Bit {
    pub kind: BitKind,
    pub at: Point,
    pub speed: Point,
    pub pull: f32,
    pub life: f32,
    pub turn: f32,
    pub floor: Option<f32>,
}
pub struct Ring {
    pub at: Point,
    pub strength: f32,
    pub age: f32,
}
/// Shows where he is going after a click.
pub struct Goal {
    /// The game point he will stand on.
    pub at: Point,
    pub age: f32,
    /// Fades from 1 to 0 once he is there.
    pub glow: f32,
}
/// Seconds the mark of a click is seen.
pub const CLICK: f32 = 0.5;
pub struct Tag {
    pub at: Point,
    pub text: String,
    pub age: f32,
}
pub const TAG_LIFE: f32 = 2.1;
pub struct Puff {
    pub age: f32,
    pub size: f32,
    pub sway: f32,
    /// Smoke of the evening meal is thicker than that of a day's rest.
    pub supper: bool,
}
pub const PUFF_LIFE: f32 = 4.5;
/// Seconds after which the scene's clock starts over, to stay precise.
const TIME_LOOP: f32 = 4. * 3600.;
pub const RINGS: usize = 12;
/// Where he throws the food for the pond fish.
const MEAL: Point = [DECK.x, DECK.y1 + 34.];
/// Seconds a hooked fish fights in the water, and until it hangs from the rod on the pier.
pub const FIGHT: f32 = 2.6;
pub const LANDED: f32 = 3.6;
/// Seconds a jump of the hooked fish takes.
pub const LEAP: f32 = 0.5;

#[derive(Clone, Copy, Default)]
pub struct Swimmer {
    pub at: Point,
    pub heading: f32,
    pub want: f32,
    pub next: f32,
    pub speed: f32,
    pub size: f32,
}
impl Swimmer {
    pub fn swim(&mut self, dt: f32, eager: f32, speed: f32, squash: f32) {
        self.heading += angle(self.want - self.heading) * (dt * eager).min(1.);
        self.at[0] += self.heading.cos() * speed * dt;
        self.at[1] += self.heading.sin() * speed * dt * squash;
    }
}

pub struct Game {
    pub language: Language,
    pub reduced_motion: bool,
    /// He looks for work by himself; otherwise he stays in the house until he is called.
    auto_work: bool,
    /// The weather the user asked for.
    pub sky: Sky,
    pub weather: Weather,
    /// Seconds the scene has been moving, up to `TIME_LOOP`.
    pub time: f32,
    pub hour: f32,
    /// The real local time of day, whatever time was chosen for the island.
    pub clock: f32,
    /// When the garden last grew.
    grown_at: Option<f64>,
    idle: f32,
    /// He has been sent somewhere, so he waits longer before he does something by himself.
    ordered: bool,
    /// Remaining fishing turns in the current spell before he takes a break.
    fish_left: u8,
    /// True right after a fishing spell ends so he does something else before casting again.
    just_fished: bool,
    pub man: Man,
    pub line: Angling,
    pub goal: Option<Goal>,
    /// The screen point clicked last, and how long ago.
    pub click: (Point, f32),
    pub board: Option<Board>,
    pub progress: Progress,
    /// Something worth saving has happened.
    pub unsaved: bool,
    /// The little jump of each bed when it grows.
    pub hop: [f32; BEDS.len()],
    pub tree_shake: [f32; TREES.len()],
    pub palm_shake: [f32; PALMS.len()],
    /// Seconds the pond fish still have food to come for.
    food: f32,
    pub school: [Swimmer; 6],
    pub shoal: [Swimmer; 8],
    pub yard: Yard,
    pub crabs: Crabs,
    pub bits: Vec<Bit>,
    pub rings: Vec<Ring>,
    pub tags: Vec<Tag>,
    pub smoke: Vec<Puff>,
    /// What made a sound since this was last emptied.
    pub cues: Vec<Cue>,
    walk: Walk,
    seed: u32,
}

impl Game {
    pub fn new(progress: Progress, now: Now, seed: u32) -> Self {
        let mut game = Self {
            language: Language::default(),
            reduced_motion: false,
            auto_work: false,
            sky: Sky::default(),
            weather: Weather::new(seed.rotate_left(21)),
            time: 0.,
            hour: now.hour,
            clock: now.hour,
            grown_at: progress.saved_at.map(|at| at as f64),
            idle: 0.,
            ordered: false,
            fish_left: 0,
            just_fished: false,
            man: Man {
                at: land::door(),
                ..Man::default()
            },
            line: Angling {
                float: USUAL_CAST,
                ..Angling::default()
            },
            goal: None,
            click: ([0.; 2], CLICK),
            board: None,
            progress,
            unsaved: false,
            hop: Default::default(),
            tree_shake: Default::default(),
            palm_shake: Default::default(),
            food: 0.,
            school: Default::default(),
            shoal: Default::default(),
            yard: Yard::new(seed.rotate_left(9)),
            crabs: Crabs::new(seed.rotate_left(17)),
            bits: Vec::new(),
            rings: Vec::new(),
            tags: Vec::new(),
            smoke: Vec::new(),
            cues: Vec::new(),
            walk: Walk::default(),
            seed: seed.max(1),
        };
        for i in 0..game.school.len() {
            game.school[i] = Swimmer {
                at: [
                    POND.at[0] + game.between(-90., 90.),
                    POND.at[1] + game.between(-22., 22.),
                ],
                heading: game.between(0., TAU),
                want: game.between(0., TAU),
                next: game.between(0., 3.),
                speed: 13. + i as f32,
                size: 1.,
            };
        }
        for i in 0..game.shoal.len() {
            game.shoal[i] = Swimmer {
                at: [game.between(470., 900.), game.between(200., 1000.)],
                heading: game.between(0., TAU),
                want: game.between(0., TAU),
                next: game.between(1., 5.),
                speed: game.between(12., 26.),
                size: game.between(0.7, 1.35),
            };
        }
        game.grow(now);
        if game.is_home_time() {
            game.rest();
        }
        game
    }

    fn unit(&mut self) -> f32 {
        crate::themes::random_unit(&mut self.seed)
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        lerp(a, b, self.unit())
    }
    fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }
    fn say(&self, words: Words) -> String {
        self.language.pick(words).into()
    }
    /// `{}` in `words` stands for `name`, whose place depends on the language.
    fn say_of(&self, words: Words, name: &str) -> String {
        self.language.pick(words).replace("{}", name)
    }

    /// Evenings are for home, and nobody works before dawn.
    pub fn is_home_time(&self) -> bool {
        !(5.5..19.).contains(&self.hour)
    }
    pub fn is_asleep(&self) -> bool {
        self.man.inside && !(5.5..21.).contains(&self.hour)
    }

    /// Wind, rain and storm strength, and the light of a lightning flash.
    pub fn air(&self) -> [f32; 4] {
        let [wind, rain, storm, _] = self.weather.levels(self.time);
        let flash = self.weather.flash(self.time, self.reduced_motion);
        [wind, rain, storm, flash]
    }
    /// It rains or storms.
    fn is_wet(&self) -> bool {
        let [_, rain, storm, _] = self.weather.levels(self.time);
        rain.max(storm) > 0.3
    }
    /// At night and in a storm he keeps to the house; rain alone does not stop him.
    fn stays_home(&self) -> bool {
        let [_, _, storm, _] = self.weather.levels(self.time);
        self.is_home_time() || storm > 0.5
    }
    /// Whether the user acts on the island directly instead of sending the old man.
    fn hands_on(&self) -> bool {
        self.stays_home() || !self.auto_work
    }

    // ---------- What he does ----------

    /// Whether he works on his own. Switched off, he drops what he is about and goes home.
    pub fn set_auto_work(&mut self, on: bool) {
        if self.auto_work && !on {
            self.ordered = false;
            self.goal = None;
            if self.line.on
                && !self.is_alone()
                && matches!(self.line.phase, Phase::Cast | Phase::Wait)
            {
                self.line.on = false;
            }
        }
        self.auto_work = on;
    }

    /// Everything on the island that waits for a hand right now.
    fn chores(&self) -> Vec<Job> {
        let Progress {
            beds, trees, pond, ..
        } = &self.progress;
        let wet = self.is_wet();
        let mut jobs = Vec::new();
        for (i, bed) in beds.iter().enumerate() {
            let needs_water = (1..RIPE).contains(&bed.stage) && bed.care == 0. && !wet;
            if matches!(bed.stage, 0 | RIPE) || needs_water {
                jobs.push(Job::Bed(i));
            }
        }
        for (i, tree) in trees.iter().enumerate() {
            let needs_water = (1..RIPE).contains(&tree.plot.stage) && tree.plot.care == 0. && !wet;
            if tree.plot.stage == 0
                || (tree.plot.stage == RIPE && tree.fruit >= FULL_TREE)
                || needs_water
            {
                jobs.push(Job::Tree(i));
            }
        }
        if matches!(pond.stage, 0 | RIPE) || pond.care == 0. {
            jobs.push(Job::Pond);
        }
        for flock in Flock::ALL {
            if !self.is_full(flock) {
                jobs.push(Job::Animals(flock));
            }
        }
        for i in 0..SHEDS.len() {
            if self.has_eggs(i) {
                jobs.push(Job::Eggs(i));
            }
        }
        jobs
    }
    /// Whether something was done `at` that time, since the last of these hours of the day. Never
    /// when the clock was set back.
    fn is_done(&self, at: Option<u64>, hours: &[f32]) -> bool {
        let past = hours.iter().map(|hour| (self.clock - hour).rem_euclid(24.));
        // A minute more, for the one that is done right on time.
        let begun = f64::from(past.fold(24., f32::min)) * 3600. + 60.;
        let (Some(now), Some(at)) = (self.grown_at, at) else {
            return false;
        };
        (-1. ..begun).contains(&(now - at as f64))
    }
    /// The birds have laid this morning and nobody has gathered it yet.
    pub fn has_eggs(&self, shed: usize) -> bool {
        !self.is_done(self.progress.gathered[shed], &[LAID])
    }
    /// They have had this morning's or this afternoon's meal and want nothing until the next.
    fn is_full(&self, flock: Flock) -> bool {
        self.is_done(self.progress.fed[flock as usize], &MEALS)
    }
    fn has_chore(&self) -> bool {
        !self.chores().is_empty()
    }
    /// Picks a nearby chore with a small bit of variety so he waters right after sowing too.
    fn pick_chore(&mut self) -> Option<Job> {
        let jobs = self.chores();
        let from = self.man.at;
        jobs.into_iter()
            .map(|job| {
                let to = job.spot();
                let dist = (to[0] - from[0]).hypot((to[1] - from[1]) / KZ);
                (job, dist * self.between(0.75, 1.25))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(job, _)| job)
    }
    /// What he does when no chores wait: fishes for a spell, strolls, shakes a palm or rests.
    fn next_leisure(&mut self) -> Job {
        if !self.just_fished && self.chance(0.45) {
            self.fish_left = 2 + (self.unit() * 3.) as u8;
            return Job::Fish;
        }
        self.just_fished = false;
        let r = self.unit();
        if r < 0.22 {
            Job::House
        } else if r < 0.36 {
            Job::Palm(usize::from(self.chance(0.5)))
        } else {
            let from = self.man.at;
            let far: Vec<Point> = STROLL_SPOTS
                .into_iter()
                .filter(|spot| (spot[0] - from[0]).hypot(spot[1] - from[1]) > 80.)
                .collect();
            let pick = (self.unit() * far.len() as f32) as usize % far.len().max(1);
            Job::Walk(far.get(pick).copied().unwrap_or(STROLL_SPOTS[0]))
        }
    }

    /// Sends him to do `job`, dropping what he is doing.
    pub fn order(&mut self, job: Job) {
        self.line.on = false;
        self.goal = None;
        self.ordered = true;
        if job == Job::Fish {
            self.fish_left = 2 + (self.unit() * 3.) as u8;
        }
        self.man.task = Some(job);
        if self.man.in_doorway() {
            return; // First through the door, then to the new job.
        }
        if self.man.inside {
            self.leave();
        } else {
            self.go();
        }
    }
    fn go(&mut self) {
        self.man.act = None;
        let Some(job) = self.man.task else { return };
        let from = self.man.at;
        let to = self.walk.nearest(job.spot(), from);
        self.man.path = if (to[0] - from[0]).hypot(to[1] - from[1]) < 3. {
            Vec::new()
        } else {
            self.walk.route(from, to)
        };
        if self.man.path.is_empty() {
            self.arrive();
        }
    }
    fn begin(&mut self, act: Act) {
        self.man.act = Some(act);
        self.man.since = 0.;
        self.sound(act);
    }
    fn sound(&mut self, act: Act) {
        match act {
            Act::Enter | Act::Leave => self.cues.push(Cue::DoorOpens),
            Act::Pick(_) | Act::ShakeTree(_) | Act::ShakePalm(_) | Act::Gather(_) => {
                self.cues.push(Cue::Harvest);
            }
            _ => {}
        }
    }
    fn rest(&mut self) {
        self.man.inside = true;
        self.begin(Act::Rest);
    }
    fn leave(&mut self) {
        self.man.inside = false;
        self.begin(Act::Leave);
    }
    fn arrive(&mut self) {
        let Some(job) = self.man.task.take() else {
            return;
        };
        if let Some(act) = self.work_of(job) {
            return self.begin(act);
        }
        match job {
            Job::Fish => {
                self.line.on = true;
                self.cast(self.line.float);
            }
            Job::House => self.begin(Act::Enter),
            Job::Walk(_) if !self.ordered => self.begin(Act::Pause),
            _ => {}
        }
    }
    /// What there is to do at a job now, when it is work for the hands.
    fn work_of(&self, job: Job) -> Option<Act> {
        let by_stage = |stage: u8, empty: Act, growing: Act, ripe: Act| match stage {
            0 => empty,
            RIPE.. => ripe,
            _ => growing,
        };
        let Progress {
            beds, trees, pond, ..
        } = &self.progress;
        Some(match job {
            Job::Bed(i) => by_stage(beds[i].stage, Act::Sow(i), Act::Water(i), Act::Pick(i)),
            Job::Tree(i) => by_stage(
                trees[i].plot.stage,
                Act::PlantTree(i),
                Act::WaterTree(i),
                Act::ShakeTree(i),
            ),
            Job::Palm(i) => Act::ShakePalm(i),
            Job::Pond => by_stage(pond.stage, Act::Stock, Act::Feed, Act::Net),
            Job::Animals(flock) => Act::Serve(flock),
            Job::Eggs(i) if self.has_eggs(i) => Act::Gather(i),
            Job::Eggs(_) | Job::Fish | Job::House | Job::Walk(_) => return None,
        })
    }
    /// While he rests, the user's own click does his work at once. False when there is none.
    fn by_hand(&mut self, job: Job) -> bool {
        let Some(act) = self.work_of(job) else {
            return false;
        };
        if self.man.act == Some(act) {
            self.man.act = None; // He was at it himself, and now it is done.
        }
        self.sound(act);
        match act {
            Act::Water(i) => self.shower(land::foot(BEDS[i]), [BED[0] - 8., BED[1] - 6.]),
            Act::WaterTree(i) => self.shower(land::foot(TREES[i]), [30., 9.]),
            Act::Feed => {
                self.food = 4.;
                for _ in 0..16 {
                    self.toss(raise(land::pool(MEAL), 70.), land::pool(MEAL));
                }
            }
            Act::Serve(flock) => {
                for _ in 0..22 {
                    let to = self.dish(flock);
                    self.toss(raise(to, 70.), to);
                }
            }
            _ => {}
        }
        self.finish(act);
        true
    }
    /// Water sprinkled over a place `half` as wide and as deep.
    fn shower(&mut self, [x, y]: Point, half: Point) {
        for _ in 0..46 {
            let (dx, dy) = (self.between(-1., 1.), self.between(-1., 1.));
            let up = self.between(70., 150.);
            let bit = Bit {
                kind: BitKind::Drop,
                at: [x + dx * half[0], y + dy * half[1] - up],
                speed: [0., 60.],
                pull: 300.,
                life: (up / 190.).max(0.36),
                turn: 1.,
                floor: Some(y + dy * half[1]),
            };
            self.bits.push(bit);
        }
    }
    /// Where a handful of food for the flock lands, on the screen.
    fn dish(&mut self, flock: Flock) -> Point {
        match flock {
            Flock::Hens => {
                let (dx, dy) = (self.between(-17., 17.), self.between(-9., 9.));
                land::foot([GRAIN[0] + dx, GRAIN[1] + dy])
            }
            Flock::Pets => {
                let bowl = bowls()[usize::from(self.chance(0.5))];
                raise(land::lift(bowl, 0.), 5.)
            }
        }
    }
    /// A crumb of food thrown from one screen point to another.
    fn toss(&mut self, from: Point, to: Point) {
        const PULL: f32 = 300.;
        let time = self.between(0.45, 0.62);
        let wide = self.between(-6., 6.);
        self.bits.push(Bit {
            kind: BitKind::Pellet,
            at: from,
            speed: [
                (to[0] + wide - from[0]) / time,
                (to[1] - from[1]) / time - PULL * time / 2.,
            ],
            pull: PULL,
            life: time,
            turn: 0.,
            floor: None,
        });
    }
    /// `act` has taken its time: this is what comes of it.
    fn finish(&mut self, act: Act) {
        match act {
            Act::Enter => {
                self.rest();
                match self.man.task.take() {
                    None | Some(Job::House) => {}
                    Some(job) => self.order(job),
                }
            }
            Act::Leave => self.go(),
            Act::Rest => self.leave(),
            Act::Sow(i) => {
                let bed = &mut self.progress.beds[i];
                *bed = Plot::new((bed.kind + 1) % CROPS, 1);
                let kind = bed.kind;
                let name = self.good(kind);
                self.hop[i] = 1.;
                let text = self.say_of(
                    [
                        "Gieo {}",
                        "Sowed {}",
                        "播下{}种子",
                        "{} 씨를 뿌렸어요",
                        "{}の種をまいた",
                        "หว่านเมล็ด{}",
                        "Sembró {}",
                        "Semeou {}",
                        "{} gesät",
                        "Посадил: {}",
                        "A semé : {}",
                    ],
                    name,
                );
                self.tag(raise(land::foot(BEDS[i]), 40.), text);
            }
            Act::Water(i) => {
                self.progress.beds[i].care = 1.;
                let name = self.good(self.progress.beds[i].kind);
                let text = self.say_of(
                    [
                        "Đã tưới {}",
                        "Watered {}",
                        "给{}浇了水",
                        "{}에 물을 줬어요",
                        "{}に水をやった",
                        "รดน้ำ{}แล้ว",
                        "Regó {}",
                        "Regou {}",
                        "{} gegossen",
                        "Полил: {}",
                        "A arrosé : {}",
                    ],
                    name,
                );
                self.tag(raise(land::foot(BEDS[i]), 56.), text);
            }
            Act::Pick(i) => {
                let kind = self.progress.beds[i].kind;
                let [x, y] = land::foot(BEDS[i]);
                self.progress.beds[i].stage = 0;
                for [dx, dy] in PLANT_SPOTS {
                    self.bits.push(Bit {
                        kind: BitKind::Crop(kind),
                        at: [x + dx, y + dy],
                        speed: [(self.man.at[0] - x - dx) * 1.1, -170.],
                        pull: 330.,
                        life: 0.95,
                        turn: 0.,
                        floor: None,
                    });
                }
                self.earn(kind, PLANT_SPOTS.len() as u32, [x, y - 56.]);
            }
            Act::PlantTree(i) => {
                let plot = &mut self.progress.trees[i].plot;
                *plot = Plot::new(plot.kind, 1);
                let name = self.good(TREE_GOODS[self.progress.trees[i].plot.kind]);
                let text = self.say_of(
                    [
                        "Trồng cây {}",
                        "Planted {} tree",
                        "种下{}树",
                        "{}나무를 심었어요",
                        "{}の木を植えた",
                        "ปลูกต้น{}",
                        "Plantó un árbol de {}",
                        "Plantou um pé de {}",
                        "{}-Baum gepflanzt",
                        "Посадил дерево: {}",
                        "A planté un arbre de {}",
                    ],
                    name,
                );
                self.tag(raise(land::foot(TREES[i]), 60.), text);
            }
            Act::WaterTree(i) => {
                self.progress.trees[i].plot.care = 1.;
                let name = self.good(TREE_GOODS[self.progress.trees[i].plot.kind]);
                let text = self.say_of(
                    [
                        "Đã tưới cây {}",
                        "Watered the {} tree",
                        "给{}树浇了水",
                        "{}나무에 물을 줬어요",
                        "{}の木に水をやった",
                        "รดน้ำต้น{}แล้ว",
                        "Regó el árbol de {}",
                        "Regou o pé de {}",
                        "{}-Baum gegossen",
                        "Полил дерево: {}",
                        "A arrosé l'arbre de {}",
                    ],
                    name,
                );
                self.tag(raise(land::foot(TREES[i]), 110.), text);
            }
            Act::ShakeTree(i) => self.shake_tree(i),
            Act::ShakePalm(i) => {
                let (top, foot) = (land::crown(i), land::foot(PALMS[i].at));
                self.palm_shake[i] = 1.;
                self.bits.push(Bit {
                    kind: BitKind::Coconut,
                    at: [top[0] + 6., top[1] + 14.],
                    speed: [10., 0.],
                    pull: 460.,
                    life: 2.4,
                    turn: 0.,
                    floor: Some(foot[1] + 10.),
                });
                self.earn(COCONUT, 1, [top[0], foot[1] - 110.]);
            }
            Act::Stock => {
                let pond = &mut self.progress.pond;
                *pond = Plot::new((pond.kind + 1) % POND_KINDS, 1);
                for i in 0..self.school.len() {
                    self.school[i].at = [
                        DECK.x + self.between(-26., 26.),
                        DECK.y1 + self.between(16., 36.),
                    ];
                }
                self.splash(land::pool([DECK.x, DECK.y1 + 26.]), 10, 0.5);
                self.cues.push(Cue::Splash);
                let name = self.pond_fish();
                let text = self.say_of(
                    [
                        "Thả {} con",
                        "Released young {}",
                        "放养了{}苗",
                        "어린 {}를 풀어줬어요",
                        "{}の稚魚を放した",
                        "ปล่อยลูก{}",
                        "Soltó crías de {}",
                        "Soltou filhotes de {}",
                        "Junge {} ausgesetzt",
                        "Выпустил мальков: {}",
                        "A lâché de jeunes {}",
                    ],
                    &name,
                );
                self.tag(land::lift(Job::Pond.spot(), 118.), text);
            }
            Act::Feed => {
                self.progress.pond.care = 1.;
                let text = self.say([
                    "Đã cho cá ăn",
                    "Fed the fish",
                    "喂过鱼了",
                    "물고기에게 먹이를 줬어요",
                    "魚にエサをやった",
                    "ให้อาหารปลาแล้ว",
                    "Alimentó a los peces",
                    "Alimentou os peixes",
                    "Fische gefüttert",
                    "Покормил рыб",
                    "A nourri les poissons",
                ]);
                self.tag(land::lift(Job::Pond.spot(), 118.), text);
            }
            Act::Net => self.empty_pond(),
            Act::Gather(i) => {
                self.progress.gathered[i] = self.stamp();
                let [x, y] = land::foot(SHEDS[i].door(0.));
                let count = LAYERS[i];
                for n in 0..count {
                    self.bits.push(Bit {
                        kind: BitKind::Egg(i),
                        at: [x + (n as f32 - (count - 1) as f32 / 2.) * 9., y - 6.],
                        speed: [
                            (self.man.at[0] - x).clamp(-40., 40.),
                            -150. - n as f32 * 14.,
                        ],
                        pull: 330.,
                        life: 0.95,
                        turn: 0.,
                        floor: None,
                    });
                }
                self.earn(EGGS[i], count, [x, y - 84.]);
            }
            Act::Serve(flock) => {
                self.yard.feed(flock);
                self.progress.fed[flock as usize] = self.stamp();
                self.tag_flock(
                    flock,
                    match flock {
                        Flock::Hens => [
                            "Đã cho gà ăn",
                            "Fed the chickens",
                            "喂过鸡了",
                            "닭에게 모이를 줬어요",
                            "ニワトリにエサをやった",
                            "ให้อาหารไก่แล้ว",
                            "Alimentó a las gallinas",
                            "Alimentou as galinhas",
                            "Hühner gefüttert",
                            "Покормил кур",
                            "A nourri les poules",
                        ],
                        Flock::Pets => [
                            "Đã cho chó mèo ăn",
                            "Fed the dog and the cat",
                            "喂过狗和猫了",
                            "개와 고양이에게 밥을 줬어요",
                            "犬と猫にごはんをあげた",
                            "ให้อาหารหมากับแมวแล้ว",
                            "Alimentó al perro y al gato",
                            "Alimentou o cão e o gato",
                            "Hund und Katze gefüttert",
                            "Покормил собаку и кота",
                            "A nourri le chien et le chat",
                        ],
                    },
                );
            }
            Act::Wave | Act::Pause => return,
        }
        self.unsaved |= !matches!(act, Act::Enter | Act::Leave | Act::Rest);
    }
    /// This moment, as it is saved.
    fn stamp(&self) -> Option<u64> {
        self.grown_at.map(|at| at.max(0.) as u64)
    }
    /// Writes above the place where they eat.
    fn tag_flock(&mut self, flock: Flock, words: Words) {
        let at = match flock {
            Flock::Hens => raise(land::foot(GRAIN), 84.),
            Flock::Pets => land::lift(land::door(), 118.),
        };
        let text = self.say(words);
        self.tag(at, text);
    }
    fn shake_tree(&mut self, i: usize) {
        let [x, y] = land::foot(TREES[i]);
        self.tree_shake[i] = 1.;
        if !self.reduced_motion {
            for _ in 0..10 {
                let bit = Bit {
                    kind: BitKind::Leaf,
                    at: [
                        x + self.between(-50., 50.),
                        y - 78. + self.between(-20., 20.),
                    ],
                    speed: [self.between(-20., 20.), self.between(12., 40.)],
                    pull: 12.,
                    life: self.between(1.6, 2.6),
                    turn: self.between(0., TAU),
                    floor: None,
                };
                self.bits.push(bit);
            }
        }
        let tree = &mut self.progress.trees[i];
        let (kind, count) = (tree.plot.kind, tree.fruit as usize);
        if count == 0 {
            let text = self.say([
                "Quả chưa chín lại",
                "No ripe fruit yet",
                "果子还没熟",
                "아직 익은 열매가 없어요",
                "まだ実が熟していない",
                "ผลไม้ยังไม่สุก",
                "Aún no hay fruta madura",
                "Ainda não há fruta madura",
                "Noch kein reifes Obst",
                "Фрукты ещё не созрели",
                "Pas encore de fruits mûrs",
            ]);
            return self.tag([x, y - 130.], text);
        }
        tree.fruit = 0.;
        for [dx, dy] in &FRUIT_SPOTS[..count] {
            let bit = Bit {
                kind: BitKind::Fruit(kind),
                at: [x + dx, y + dy],
                speed: [self.between(-14., 14.), 0.],
                pull: 420.,
                life: 1.9,
                turn: 0.,
                floor: Some(y + self.between(4., 22.)),
            };
            self.bits.push(bit);
        }
        self.earn(TREE_GOODS[kind], count as u32, [x, y - 130.]);
    }
    fn empty_pond(&mut self) {
        let fish = POND_FISH + self.progress.pond.kind;
        let [x, y] = land::pool([DECK.x + 24., DECK.y1 + 24.]);
        let count = self.school.len();
        let name = self.pond_fish();
        for i in 0..count {
            let [small, large] = FISH[fish].size;
            let size = self.between(small, large).round() as u32;
            self.progress.caught[fish].add(size);
            let bit = Bit {
                kind: BitKind::Catch(fish),
                at: [x + (i as f32 - 2.5) * 11., y + self.between(-8., 8.)],
                speed: [(i as f32 - 3.6) * 24., self.between(-235., -150.)],
                pull: 330.,
                life: self.between(1., 1.25),
                turn: self.between(-1.5, -0.2),
                floor: None,
            };
            self.bits.push(bit);
        }
        self.splash([x, y], 18, 0.8);
        self.cues.push(Cue::Splash);
        self.progress.pond.stage = 0;
        self.tag(
            land::lift(Job::Pond.spot(), 118.),
            format!("+{count} {name}"),
        );
    }
    fn good(&self, good: usize) -> &'static str {
        self.language.pick(GOODS[good])
    }
    fn pond_fish(&self) -> String {
        let name = FISH[POND_FISH + self.progress.pond.kind].name;
        self.language.pick(name).to_lowercase()
    }
    fn earn(&mut self, good: usize, count: u32, at: Point) {
        let total = &mut self.progress.goods[good];
        *total = total.saturating_add(count);
        let text = format!("+{count} {}", self.good(good));
        self.tag(at, text);
    }
    fn tag(&mut self, at: Point, text: String) {
        self.tags.push(Tag { at, text, age: 0. });
    }
    fn splash(&mut self, at: Point, drops: usize, k: f32) {
        for _ in 0..drops {
            let bit = Bit {
                kind: BitKind::Drop,
                at,
                speed: [self.between(-60., 60.) * k, self.between(-150., -60.) * k],
                pull: 420.,
                life: self.between(0.4, 0.7) * k.max(1.),
                turn: self.between(0.6, 1.5),
                floor: None,
            };
            self.bits.push(bit);
        }
        self.ring(at, 1.3 * k.min(1.));
    }
    fn ring(&mut self, at: Point, strength: f32) {
        self.rings.push(Ring {
            at,
            strength,
            age: 0.,
        });
    }

    // ---------- Fishing ----------

    fn cast(&mut self, float: Point) {
        self.line.float = float;
        self.line.pull = [0.; 2];
        self.line.bite = self.between(3.5, 8.);
        self.phase(Phase::Cast);
    }
    fn phase(&mut self, phase: Phase) {
        self.line.phase = phase;
        self.line.since = 0.;
        self.line.turns = 0.;
        self.line.ripple = 0.;
        self.line.leap = LEAP;
    }
    /// Which fish is on the hook. A quick pull doubles the chance of the rare ones.
    fn roll(&mut self, quick: bool) -> usize {
        let weights = FISH.each_ref().map(|fish| {
            let mut weight = fish.rarity.weight();
            if let Some([from, to]) = fish.hours {
                weight *= if (from..to).contains(&self.hour) {
                    2.
                } else {
                    0.08
                };
            }
            if quick && matches!(fish.rarity, Rarity::Rare | Rarity::VeryRare) {
                weight *= 2.;
            }
            weight
        });
        let mut left = self.unit() * weights.iter().sum::<f32>();
        weights
            .iter()
            .position(|weight| {
                left -= weight;
                left <= 0. && *weight > 0.
            })
            .unwrap_or(0)
    }
    /// Pulls the rod: `quick` within the first moments of a bite.
    fn hook(&mut self, quick: bool) {
        self.line.fish = self.roll(quick);
        let [small, large] = FISH[self.line.fish].size;
        self.line.size = lerp(small, large, self.unit().powf(1.6)).round() as u32;
        self.phase(Phase::Reel);
        self.splash(self.hook_at(), 26, 1.6);
        self.cues.push(Cue::Splash);
    }
    fn fish(&mut self, dt: f32) {
        let before = self.line.since;
        self.line.since += dt;
        let since = self.line.since;
        if self.line.phase == Phase::Cast && (before..since).contains(&ROD_SWINGS) {
            self.cues.push(Cue::Cast);
        }
        match self.line.phase {
            Phase::Cast if since > 1.25 => {
                self.phase(Phase::Wait);
                self.splash(self.line.float, 7, 0.6);
            }
            Phase::Wait if since > self.line.bite => {
                self.phase(Phase::Bite);
                self.ring(self.line.float, 1.);
            }
            Phase::Wait => {
                self.line.pull = self.line.pull.map(|v| v * (1. - dt * 4.).max(0.));
                self.lap(dt, 0.7, 0.32);
            }
            Phase::Bite => {
                self.tug(dt, false);
                self.lap(dt, 0.3, 0.5);
                if since > 2.6 {
                    if !self.is_alone() && self.chance(0.5) {
                        self.hook(false);
                    } else {
                        let text = self.say([
                            "Sẩy rồi!",
                            "It got away!",
                            "跑掉了！",
                            "놓쳤어요!",
                            "逃げられた！",
                            "หลุดไปแล้ว!",
                            "¡Se escapó!",
                            "Escapou!",
                            "Entwischt!",
                            "Сорвалась!",
                            "Il s'est échappé !",
                        ]);
                        self.tag(raise(self.line.float, 40.), text);
                        self.phase(Phase::Wait);
                        self.line.bite = self.between(3.5, 8.);
                        // Nobody is there to wait for another bite.
                        if self.is_alone() {
                            self.line.on = false;
                        } else if self.auto_work {
                            self.fish_left = self.fish_left.saturating_sub(1);
                            if self.fish_left == 0 {
                                self.line.on = false;
                                self.just_fished = true;
                            }
                        }
                    }
                }
            }
            Phase::Reel if since > LANDED => {
                self.phase(Phase::Show);
                let caught = &mut self.progress.caught[self.line.fish];
                self.line.fresh = caught.count == 0;
                caught.add(self.line.size);
                self.unsaved = true;
            }
            Phase::Reel if since < FIGHT => self.tug(dt, true),
            Phase::Reel if before < FIGHT => {
                self.splash(self.hook_at(), 30, 1.8);
                self.cues.push(Cue::Splash);
            }
            // Between two fish he looks after the island, stops after his spell, or goes home.
            Phase::Show if since > 3.2 => {
                if !self.is_alone() && self.auto_work {
                    self.fish_left = self.fish_left.saturating_sub(1);
                    if self.fish_left > 0 && !self.has_chore() {
                        self.cast(self.line.float);
                    } else {
                        self.line.on = false;
                        self.just_fished = true;
                    }
                } else {
                    self.line.on = false;
                }
            }
            _ => {}
        }
    }
    /// The user fishes while he is at home: the rod leans on the pier.
    pub fn is_alone(&self) -> bool {
        self.line.on && self.man.inside
    }
    /// Where the line meets the water.
    pub fn hook_at(&self) -> Point {
        [0, 1].map(|k| self.line.float[k] + self.line.pull[k])
    }
    /// The float bobs and sends out small rings, one every `every` seconds.
    fn lap(&mut self, dt: f32, every: f32, strength: f32) {
        self.line.ripple -= dt;
        if self.line.ripple < 0. {
            self.line.ripple = every;
            self.ring(self.hook_at(), strength);
        }
    }
    /// The fish runs from side to side with the line, nibbling at first and thrashing once hooked.
    fn tug(&mut self, dt: f32, hooked: bool) {
        self.line.leap += dt;
        self.line.turns -= dt;
        if self.line.turns < 0. {
            let [x, y] = self.line.float;
            let (dx, dy) = (x - PIER.end[0], y - PIER.end[1]);
            let far = dx.hypot(dy).max(1.);
            let away = [dx / far, dy / far];
            self.line.side = if self.line.side > 0. { -1. } else { 1. };
            let (out, across);
            if hooked {
                // Every run ends a little closer to the pier.
                let tired = self.line.since / FIGHT;
                out = self.between(8., 26.) - tired * 44.;
                across = self.between(30., 48.) * self.line.side;
                self.line.turns = self.between(0.5, 0.75);
                self.line.leap = 0.;
                self.splash(self.hook_at(), 26, 1.7);
                self.cues.push(Cue::Splash);
            } else {
                out = self.between(8., 20.);
                across = self.between(5., 14.) * self.line.side;
                self.line.turns = self.between(0.3, 0.5);
                self.splash(self.hook_at(), 4, 0.5);
            }
            // Left and right as it is seen, and a little nearer or farther.
            let deep = self.between(-14., 14.);
            self.line.run = [away[0] * out + across, (away[1] * out + deep) * KZ];
        }
        let quick = (dt * if hooked { 5. } else { 9. }).min(1.);
        for k in 0..2 {
            self.line.pull[k] += (self.line.run[k] - self.line.pull[k]) * quick;
        }
        if hooked && self.chance(dt * 7.) {
            let [x, y] = self.hook_at();
            let at = [x + self.between(-16., 16.), y + self.between(-7., 7.)];
            let strength = self.between(0.8, 1.5);
            self.splash(at, 8, strength);
        }
    }

    // ---------- The mouse ----------

    /// What the screen point belongs to.
    pub fn hit(&self, p: Point) -> Hit {
        if self.board.is_some() {
            return Hit::OpenBoard;
        }
        let man = land::lift(self.man.at, 0.);
        let biting = self.line.on && self.line.phase == Phase::Bite;
        if !self.man.inside
            && !biting
            && (p[0] - man[0]).abs() < 24.
            && (man[1] - 84.0..man[1] + 8.).contains(&p[1])
        {
            return Hit::Man;
        }
        for board in Board::ALL {
            if atlas::covers(board.picture(), land::foot(board.at()), p) {
                return Hit::Board(board);
            }
        }
        if let Some(flock) = self.yard.hit(p) {
            return Hit::Job(Job::Animals(flock));
        }
        for i in [3, 4, 5, 0, 1, 2] {
            let [x, y] = land::foot(BEDS[i]);
            let leaves = if self.progress.beds[i].stage > 1 {
                24.
            } else {
                10.
            };
            if (p[0] - x).abs() < BED[0] + 6.
                && (y - BED[1] - leaves..y + BED[1] + 6.).contains(&p[1])
            {
                return Hit::Job(Job::Bed(i));
            }
        }
        for i in [1, 0] {
            if atlas::covers(["crown0", "crown1"][i], land::crown(i), p)
                || atlas::covers(["trunk0", "trunk1"][i], land::foot(PALMS[i].at), p)
            {
                return Hit::Job(Job::Palm(i));
            }
        }
        for i in [3, 0, 1, 2, 4] {
            let foot = land::foot(TREES[i]);
            if land::is_near(p, foot, 34., 20.) || atlas::covers(&self.tree_picture(i), foot, p) {
                return Hit::Job(Job::Tree(i));
            }
        }
        for (i, name) in ["coop", "duckHouse"].into_iter().enumerate() {
            if atlas::covers(name, [0.; 2], p) {
                return Hit::Job(Job::Eggs(i));
            }
        }
        if atlas::covers("house", [0.; 2], p) {
            return Hit::Job(Job::House);
        }
        if land::pond_distance(p[0], (p[1] + POND.water * KY) / KZ) > 4.
            || atlas::covers("deck", [0.; 2], p)
        {
            return Hit::Job(Job::Pond);
        }
        let ground = land::pick(p);
        if land::on_pier(ground[0], ground[1], 0.) {
            Hit::Pier
        } else if land::shore_distance(ground[0], ground[1] / KZ) > 16. {
            Hit::Job(Job::Walk(ground))
        } else if p[0] < 470. {
            Hit::Calm
        } else {
            Hit::Sea
        }
    }
    pub fn tree_picture(&self, i: usize) -> String {
        let plot = self.progress.trees[i].plot;
        // An empty hole looks the same whatever is planted next.
        let kind = if plot.stage == 0 { 0 } else { plot.kind };
        format!("tree{kind}{}", plot.stage)
    }
    /// Where the float lands when the screen point is clicked: within reach, clear of pier and shore.
    fn reach([x, y]: Point) -> Point {
        let (dx, dy) = (x.min(690.) - 748., y - 640.);
        let distance = dx.hypot(dy).max(1.);
        let far = distance.clamp(90., 285.);
        [
            (748. + dx / distance * far).min(690.),
            (640. + dy / distance * far).clamp(430., 900.),
        ]
    }
    pub fn press(&mut self, p: Point) {
        let hit = self.hit(p);
        self.idle = 0.;
        if !matches!(hit, Hit::OpenBoard | Hit::Calm) {
            self.click = (p, 0.);
        }
        match hit {
            Hit::OpenBoard => return self.close_board(),
            Hit::Board(board) => {
                self.board = Some(board);
                return;
            }
            Hit::Job(Job::Animals(flock)) if self.is_full(flock) => {
                return self.tag_flock(
                    flock,
                    match flock {
                        Flock::Hens => [
                            "Gà no rồi",
                            "The chickens are full",
                            "鸡已经吃饱了",
                            "닭이 배불러요",
                            "ニワトリはおなかいっぱい",
                            "ไก่อิ่มแล้ว",
                            "Las gallinas están llenas",
                            "As galinhas estão cheias",
                            "Die Hühner sind satt",
                            "Куры сыты",
                            "Les poules sont rassasiées",
                        ],
                        Flock::Pets => [
                            "Chó mèo no rồi",
                            "The dog and the cat are full",
                            "狗和猫已经吃饱了",
                            "개와 고양이가 배불러요",
                            "犬と猫はおなかいっぱい",
                            "หมากับแมวอิ่มแล้ว",
                            "El perro y el gato están llenos",
                            "O cão e o gato estão cheios",
                            "Hund und Katze sind satt",
                            "Собака и кот сыты",
                            "Le chien et le chat sont rassasiés",
                        ],
                    },
                );
            }
            Hit::Job(Job::Eggs(i)) if !self.has_eggs(i) => {
                let text = self.say([
                    "Sáng mai mới có trứng",
                    "No eggs until tomorrow morning",
                    "明天早上才有蛋",
                    "알은 내일 아침에 나와요",
                    "卵は明日の朝までありません",
                    "พรุ่งนี้เช้าถึงจะมีไข่",
                    "No hay huevos hasta mañana",
                    "Só haverá ovos amanhã de manhã",
                    "Erst morgen früh gibt es Eier",
                    "Яйца будут завтра утром",
                    "Pas d'œufs avant demain matin",
                ]);
                let [x, y] = land::foot(SHEDS[i].door(0.));
                return self.tag([x, y - 84.], text);
            }
            Hit::Sea | Hit::Pier | Hit::Man if self.line.on && self.line.phase == Phase::Bite => {
                return self.hook(self.line.since < 1.2);
            }
            Hit::Calm => {
                self.ring(p, 1.);
                return self.ring(p, 0.6);
            }
            _ => {}
        }
        if self.hands_on() {
            // Nobody comes out when he is resting or auto work is off: the user does it directly.
            match hit {
                Hit::Job(job) if self.by_hand(job) => return,
                Hit::Sea | Hit::Pier if self.man.inside => return self.throw(hit, p),
                Hit::Sea => self.ring(p, 0.7),
                _ => {}
            }
            if !self.stays_home() {
                return;
            }
            let text = if self.is_asleep() {
                self.say([
                    "Suỵt, ông đang ngủ",
                    "Shh, he is asleep",
                    "嘘，老爷爷睡着了",
                    "쉿, 할아버지가 주무세요",
                    "しーっ、おじいさんは寝ています",
                    "ชู่ว์ คุณตาหลับอยู่",
                    "Chist, está durmiendo",
                    "Shh, ele está dormindo",
                    "Pst, er schläft",
                    "Тсс, он спит",
                    "Chut, il dort",
                ])
            } else if !self.is_home_time() {
                self.say([
                    "Bão lớn, ông trú trong nhà",
                    "He is sheltering from the storm",
                    "暴风雨太大，老爷爷在屋里躲着",
                    "폭풍이 심해서 할아버지가 집에 계세요",
                    "嵐なので、おじいさんは家にいます",
                    "พายุแรง คุณตาหลบอยู่ในบ้าน",
                    "Se resguarda de la tormenta",
                    "Ele está se abrigando da tempestade",
                    "Er sucht Schutz vor dem Sturm",
                    "Он пережидает грозу дома",
                    "Il s'abrite de l'orage",
                ])
            } else {
                self.say([
                    "Tối rồi, ông nghỉ tay",
                    "It is late, he is done for today",
                    "天黑了，老爷爷休息了",
                    "날이 저물어 할아버지가 쉬고 계세요",
                    "もう遅いので、おじいさんはお休みです",
                    "ค่ำแล้ว คุณตาพักแล้ว",
                    "Es tarde, ya terminó por hoy",
                    "Está tarde, ele já parou por hoje",
                    "Es ist spät, er hat Feierabend",
                    "Поздно, на сегодня он закончил",
                    "Il est tard, il a fini pour aujourd'hui",
                ])
            };
            return self.tag(land::house_top(0., 0., HOUSE.wall + 128.), text);
        }
        match hit {
            Hit::Man if self.line.on => {
                if self.line.phase == Phase::Wait {
                    let text = self.say([
                        "Suỵt, cá đang tới…",
                        "Shh, a fish is coming…",
                        "嘘，鱼要来了…",
                        "쉿, 물고기가 오고 있어요…",
                        "しーっ、魚が来ています…",
                        "ชู่ว์ ปลากำลังมา…",
                        "Chist, se acerca un pez…",
                        "Shh, um peixe está vindo…",
                        "Pst, ein Fisch kommt…",
                        "Тсс, рыба подплывает…",
                        "Chut, un poisson approche…",
                    ]);
                    self.tag(land::lift(self.man.at, 104.), text);
                }
            }
            Hit::Man => {
                if self.man.path.is_empty() && self.man.act.is_none() {
                    self.begin(Act::Wave);
                }
            }
            Hit::Sea | Hit::Pier => self.throw(hit, p),
            Hit::Job(job) => self.send(job),
            Hit::OpenBoard | Hit::Board(_) | Hit::Calm => {}
        }
    }
    /// The line goes out to where the sea was clicked, or to the usual place.
    fn throw(&mut self, hit: Hit, p: Point) {
        let float = if hit == Hit::Sea {
            Self::reach(p)
        } else {
            USUAL_CAST
        };
        self.ring(p, 0.7);
        if self.line.on {
            if self.line.phase == Phase::Wait {
                self.cast(float);
            }
        } else if self.hands_on() {
            self.line.on = true;
            self.cast(float);
        } else {
            self.line.float = float;
            self.send(Job::Fish);
        }
    }
    /// Sends him off because of a click, and marks where he will stand.
    fn send(&mut self, job: Job) {
        self.order(job);
        let at = self.walk.nearest(job.spot(), self.man.at);
        self.goal = Some(Goal {
            at,
            age: 0.,
            glow: 1.,
        });
    }
    pub fn close_board(&mut self) {
        self.board = None;
    }

    // ---------- Time ----------

    pub fn update(&mut self, dt: f32, now: Now) {
        self.time += dt;
        if self.time >= TIME_LOOP {
            self.time -= TIME_LOOP;
            self.weather.rewind(TIME_LOOP);
        }
        self.weather.choose(self.sky, self.time);
        let struck = self.weather.struck();
        self.weather.update(self.time, self.reduced_motion);
        if self.weather.struck() != struck {
            self.cues.push(Cue::Thunder);
        }
        self.idle += dt;
        self.hour = now.hour;
        self.grow(now);
        self.walk_on(dt);
        self.work(dt);
        self.pass_door(dt);
        if self.line.on {
            self.fish(dt);
        }
        self.click.1 += dt;
        if let Some(goal) = &mut self.goal {
            goal.age += dt;
            if self.man.task.is_none() {
                goal.glow -= dt * 2.5;
            }
        }
        self.goal.take_if(|goal| goal.glow <= 0.);
        self.strike_piles(dt);
        for hop in &mut self.hop {
            *hop = (*hop - dt * 2.).max(0.);
        }
        for shake in self.tree_shake.iter_mut().chain(&mut self.palm_shake) {
            *shake = (*shake - dt * 0.8).max(0.);
        }
        self.swim_pond(dt);
        self.swim_sea(dt);
        let man = (!self.man.inside).then_some(self.man.at);
        let resting = self.stays_home();
        let hiding = self.is_home_time() || self.is_wet();
        self.crabs.update(dt, resting, man);
        self.yard.update(dt, resting, hiding, man, &mut self.walk);
        for (at, strength) in std::mem::take(&mut self.yard.splashes) {
            self.ring(land::pool(at), strength);
        }
        self.fly(dt);
        if self.board.is_some() && self.idle > BOARD_TIME {
            self.close_board();
        }
        self.keep_day();
        self.face_work();
    }
    /// Waves break on the front posts of the pier and throw up spray; the deck hides the others.
    fn strike_piles(&mut self, dt: f32) {
        if self.reduced_motion {
            return;
        }
        let [wind, _, storm, _] = self.air();
        for (i, [x, y]) in land::piles().into_iter().enumerate().skip(1).step_by(2) {
            let wave = |time| land::swell(time, [x, y]).floor();
            let force =
                land::PILE_DEPTHS[i] * self.between(0.7, 1.1) * (1. + wind * 0.3 + storm * 0.4);
            if wave(self.time) == wave(self.time - dt) || force < 0.3 {
                continue;
            }
            for _ in 0..(force * 11.) as usize {
                let bit = Bit {
                    kind: BitKind::Drop,
                    at: [x - self.between(2., 11.), y + self.between(-3., 5.)],
                    speed: [
                        self.between(-46., 22.) * force,
                        self.between(-128., -50.) * force,
                    ],
                    pull: 420.,
                    life: self.between(0.3, 0.55) * force.max(1.),
                    turn: self.between(0.45, 1.05),
                    floor: None,
                };
                self.bits.push(bit);
            }
        }
    }
    /// Everything grows by the user's clock, also while the wallpaper was hidden or puwdesk closed.
    fn grow(&mut self, now: Now) {
        let since = now.unix - self.grown_at.unwrap_or(now.unix);
        if self.grown_at.is_some() && (0. ..1.).contains(&since) {
            return;
        }
        self.grown_at = Some(now.unix);
        // A clock set back must not undo anything.
        let seconds = since.clamp(0., 30. * 86400.) as f32;
        for (bed, hop) in self.progress.beds.iter_mut().zip(&mut self.hop) {
            if bed.ripen(seconds, BED_STAGE) {
                *hop = 1.;
            }
        }
        for tree in &mut self.progress.trees {
            tree.plot.ripen(seconds, TREE_STAGE);
            if tree.plot.stage == RIPE {
                tree.fruit = (tree.fruit + seconds * FULL_TREE / FRUIT_BACK).min(FULL_TREE);
            }
        }
        self.progress.pond.ripen(seconds, BED_STAGE);
        self.progress.saved_at = Some(now.unix.max(0.) as u64);
    }
    fn walk_on(&mut self, dt: f32) {
        let Some(&next) = self.man.path.first() else {
            return;
        };
        let (dx, dy) = (next[0] - self.man.at[0], next[1] - self.man.at[1]);
        let distance = dx.hypot(dy / KZ);
        let pace = 112. * dt;
        if distance > 1. {
            self.man.turn(dx.atan2(dy / KZ), dt * 9.);
        }
        self.stride(pace / 82.);
        if distance > pace {
            self.man.at[0] += dx / distance * pace;
            self.man.at[1] += dy / distance * pace;
            return;
        }
        self.man.at = next;
        self.man.path.remove(0);
        if self.man.path.is_empty() {
            self.arrive();
        }
    }
    fn work(&mut self, dt: f32) {
        let Some(act) = self.man.act else { return };
        self.man.since += dt;
        match act {
            Act::Water(_) | Act::WaterTree(_) if self.chance(dt * 40.) => {
                let [x, y] = land::lift(self.man.at, 0.);
                let bit = Bit {
                    kind: BitKind::Drop,
                    at: [
                        x + 49. + self.between(-4., 4.),
                        y - 36. + self.between(-3., 3.),
                    ],
                    speed: [self.between(6., 26.), self.between(-24., 6.)],
                    pull: 300.,
                    life: 0.42,
                    turn: 1.,
                    floor: None,
                };
                self.bits.push(bit);
            }
            Act::ShakeTree(i) => self.tree_shake[i] = 0.6,
            Act::ShakePalm(i) => self.palm_shake[i] = 0.6,
            Act::Serve(flock) if self.man.since > 0.3 && self.chance(dt * 26.) => {
                let ([x, y], to) = (land::lift(self.man.at, 0.), self.dish(flock));
                self.toss([x - 17., y - 34.], to);
            }
            Act::Stock | Act::Feed if self.man.since > 0.3 => {
                if self.progress.pond.stage > 0 {
                    self.food = 4.;
                }
                if self.chance(dt * 26.) {
                    let [x, y] = land::lift(self.man.at, 0.);
                    let bit = Bit {
                        kind: BitKind::Pellet,
                        at: [x - 17., y - 34.],
                        speed: [self.between(-44., 34.), self.between(-70., -20.)],
                        pull: 300.,
                        life: self.between(0.5, 0.64),
                        turn: 0.,
                        floor: None,
                    };
                    self.bits.push(bit);
                }
            }
            _ => {}
        }
        if (self.man.since >= act.length() || (act == Act::Pause && self.has_chore()))
            && !(act == Act::Rest && (self.stays_home() || !self.auto_work || self.line.on))
        {
            self.man.act = None;
            self.finish(act);
        }
    }
    /// In and out of the house: the door opens, he steps through, the door closes.
    fn pass_door(&mut self, dt: f32) {
        self.man.door = 0.;
        if !self.man.in_doorway() {
            return;
        }
        let entering = self.man.act == Some(Act::Enter);
        let since = self.man.since;
        let through = ((since - 0.5) / 0.95).clamp(0., 1.);
        let into = if entering { through } else { 1. - through };
        self.man.door = smooth(0., 0.5, since) * (1. - smooth(1.5, 1.96, since));
        self.man.at = land::house_at(-10., lerp(HOUSE.d / 2. + 16., HOUSE.d / 2. - 28., into));
        self.man.face = if entering { PI } else { 0. } - HOUSE.yaw;
        if (0.001..0.999).contains(&through) {
            self.stride(dt * 0.62);
        }
        if (since - dt..since).contains(&DOOR_SHUTS) {
            self.cues.push(Cue::DoorCloses);
        }
    }
    /// Moves his feet on by a part of a double step.
    fn stride(&mut self, by: f32) {
        let feet = |step: f32| (step * 2.).floor();
        let before = feet(self.man.step);
        self.man.step += by;
        if feet(self.man.step) != before {
            let [x, y] = self.man.at;
            let wood = land::on_pier(x, y, 0.) || land::on_deck(x, y, 0.);
            self.cues.push(Cue::Step { wood });
        }
    }
    /// How large the pond fish have grown.
    pub fn pond_size(&self) -> f32 {
        [0., 0.24, 0.37, 0.5][self.progress.pond.stage as usize]
    }
    fn swim_pond(&mut self, dt: f32) {
        self.food = (self.food - dt).max(0.);
        let mouth = 27. * self.pond_size();
        if self.food > 0. && self.chance(dt * 9.) {
            // One of those at the food snaps at it.
            let i = (self.unit() * self.school.len() as f32) as usize % self.school.len();
            let fish = self.school[i];
            let at = [
                fish.at[0] + fish.heading.cos() * mouth,
                fish.at[1] + fish.heading.sin() * mouth * KZ,
            ];
            if land::is_near(at, MEAL, 30., 22.) {
                self.ring(land::pool(at), 0.32);
            }
        }
        for i in 0..self.school.len() {
            let mut fish = self.school[i];
            fish.next -= dt;
            if fish.next < 0. {
                fish.next = self.between(1.2, 4.);
                fish.want = fish.heading + self.between(-1.5, 1.5);
            }
            let [x, y] = fish.at;
            if self.food > 0. {
                // Each comes from its own side, stops with its mouth at the food and snaps at it,
                // backing off a little in between.
                let (dx, dy) = (MEAL[0] - x, (MEAL[1] - y) / KZ);
                let far = dx.hypot(dy);
                if far > 8. {
                    fish.want = dy.atan2(dx);
                }
                let snap = (self.time * 5.5 + i as f32 * 1.7).sin() * 5.;
                let speed = ((far - mouth - 6. - snap) * 3.).clamp(-22., 80.);
                fish.swim(dt, 5., speed, KZ);
            } else {
                if land::pond_distance(x, y / KZ) < 27. {
                    fish.want = ((POND.at[1] + 8. - y) / KZ).atan2(POND.at[0] - x);
                }
                fish.swim(dt, 2., fish.speed, KZ);
            }
            self.school[i] = fish;
        }
        if self.food > 0. {
            self.make_room(dt, 17. * self.pond_size());
        }
    }
    /// Pond fish that crowd the food slide apart until they lie side by side.
    fn make_room(&mut self, dt: f32, room: f32) {
        for i in 1..self.school.len() {
            for k in 0..i {
                let ([ax, ay], [bx, by]) = (self.school[k].at, self.school[i].at);
                let (dx, dy) = (bx - ax, (by - ay) / KZ);
                let far = dx.hypot(dy);
                if far >= room {
                    continue;
                }
                let push = (room - far) * (dt * 4.).min(0.5);
                let [ux, uy] = if far > 0.5 {
                    [dx / far, dy / far]
                } else {
                    [1., 0.]
                };
                for (fish, side) in [(k, -1.), (i, 1.)] {
                    let [x, y] = self.school[fish].at;
                    let to = [x + ux * push * side, y + uy * push * side * KZ];
                    if land::pond_distance(to[0], to[1] / KZ) > 20. {
                        self.school[fish].at = to;
                    }
                }
            }
        }
    }
    fn swim_sea(&mut self, dt: f32) {
        let float = self.line.float;
        let tempted = self.line.on
            && match self.line.phase {
                Phase::Wait => self.line.bite - self.line.since < 2.4,
                _ => false,
            };
        let caught = self.line.on
            && (self.line.phase == Phase::Bite
                || self.line.phase == Phase::Reel && self.line.since < FIGHT);
        for i in 0..self.shoal.len() {
            let mut fish = self.shoal[i];
            fish.next -= dt;
            if fish.next < 0. {
                fish.next = self.between(1.5, 5.);
                fish.want = fish.heading + self.between(-1.3, 1.3);
            }
            let [x, y] = fish.at;
            if i == 0 && caught {
                // It heads where it runs, its mouth at the hook and its tail beating.
                let ([hx, hy], [rx, ry]) = (self.hook_at(), self.line.run);
                let [px, py] = self.line.pull;
                if (rx - px).hypot(ry - py) > 4. {
                    fish.want = ((ry - py) / KZ).atan2(rx - px);
                }
                fish.heading += angle(fish.want - fish.heading) * (dt * 9.).min(1.);
                let (sin, cos) = (fish.heading + (self.time * 17.).sin() * 0.22).sin_cos();
                let mouth = 27. * fish.size;
                let to = [hx - cos * mouth, hy - sin * mouth * KZ];
                fish.at = [0, 1].map(|k| lerp(fish.at[k], to[k], (dt * 14.).min(1.)));
            } else if i == 0 && tempted {
                // It comes up to the bait and stops in front of it.
                let (dx, dy) = (float[0] - x, float[1] - y);
                fish.want = (dy / 0.7).atan2(dx);
                let speed = ((dx.hypot(dy) - 30. * fish.size) * 1.6).clamp(0., 110.);
                fish.swim(dt, 5., speed, 0.7);
            } else {
                if !(360. ..).contains(&x)
                    || !(120. ..=1000.).contains(&y)
                    || land::shore_distance(x, y / KZ) > -170.
                {
                    fish.want = (620. - y).atan2(600. - x);
                }
                fish.swim(dt, 1.4, fish.speed, 0.7);
            }
            self.shoal[i] = fish;
        }
    }
    fn fly(&mut self, dt: f32) {
        for bit in &mut self.bits {
            bit.life -= dt;
            if bit.kind == BitKind::Leaf {
                bit.speed[0] += (self.time * 3. + bit.turn).sin() * 40. * dt;
                bit.turn += dt * 2.;
            }
            bit.speed[1] += bit.pull * dt;
            bit.at[0] += bit.speed[0] * dt;
            bit.at[1] += bit.speed[1] * dt;
            if let Some(floor) = bit.floor
                && bit.at[1] > floor
            {
                bit.at[1] = floor;
                bit.speed[1] *= -0.32;
                bit.speed[0] *= 0.5;
            }
        }
        self.rings.iter_mut().for_each(|r| r.age += dt);
        self.tags.iter_mut().for_each(|t| t.age += dt);
        self.smoke.iter_mut().for_each(|p| p.age += dt);
        self.bits.retain(|b| b.life > 0.);
        self.rings.retain(|r| r.age <= 1.5);
        self.tags.retain(|t| t.age <= TAG_LIFE);
        self.smoke.retain(|p| p.age <= PUFF_LIFE);
        let extra = self.rings.len().saturating_sub(RINGS);
        self.rings.drain(..extra);
        let supper = self.hour >= 17.;
        if self.man.inside && !self.is_asleep() && self.chance(dt * if supper { 9. } else { 3. }) {
            let puff = Puff {
                age: 0.,
                size: self.between(0.8, 1.3),
                sway: self.between(-6., 6.),
                supper,
            };
            self.smoke.push(puff);
        }
    }
    /// After dark, in a storm or when he is not to work on his own he finishes what he is doing and
    /// goes home; otherwise idle hands find work, fish for a spell or stroll.
    fn keep_day(&mut self) {
        let landing =
            self.line.on && matches!(self.line.phase, Phase::Bite | Phase::Reel | Phase::Show);
        if self.man.act.is_some() || landing {
            return;
        }
        let busy = !self.man.path.is_empty() || self.line.on;
        let called = self.ordered && (busy || self.idle <= 12.);
        if self.hands_on() {
            if !self.man.inside && self.man.task != Some(Job::House) {
                self.order(Job::House);
                self.ordered = false;
            }
        } else if self.auto_work && !busy && !called && self.idle > 0.6 {
            let next = self.pick_chore().unwrap_or_else(|| self.next_leisure());
            self.order(next);
            self.ordered = false;
        }
    }
    /// Turns him to what he is doing.
    fn face_work(&mut self) {
        if !self.man.path.is_empty() {
            return;
        }
        if self.line.on {
            self.man.face = if self.line.phase == Phase::Show {
                -0.62
            } else {
                -PI / 2.
            };
            return;
        }
        self.man.face = match self.man.act {
            Some(Act::Stock | Act::Feed | Act::Serve(_)) => 0.2,
            Some(Act::Net) => 0.42,
            Some(Act::Gather(i)) => [2.2, -2.4][i],
            Some(Act::Sow(_) | Act::Pick(_) | Act::PlantTree(_)) => 2.5,
            Some(Act::Water(_) | Act::WaterTree(_)) => 2.35,
            Some(Act::ShakeTree(_)) => 1.9,
            Some(Act::ShakePalm(_)) => -1.9,
            Some(Act::Wave) => 0.,
            _ => return,
        };
    }
    /// Kinds of sea fish met so far, and how many there are to meet.
    pub fn met(&self) -> (usize, usize) {
        let kinds = |met: fn(&Catch) -> bool| {
            FISH.iter()
                .zip(&self.progress.caught)
                .filter(|(fish, caught)| fish.rarity != Rarity::Drift && met(caught))
                .count()
        };
        (kinds(|c| c.count > 0), kinds(|_| true))
    }
}

fn raise([x, y]: Point, by: f32) -> Point {
    [x, y - by]
}

const _: () = assert!(CROPS + TREE_GOODS.len() + 1 + EGGS.len() == GOODS.len());
const _: () = assert!(TREES.len() == TREE_GOODS.len());
const _: () = assert!(POND_FISH + POND_KINDS == FISH.len());

#[cfg(test)]
mod tests {
    use super::*;
    use crate::themes::weather::Kind;
    const DAY: f32 = 10.;
    fn game(hour: f32) -> Game {
        let mut game = Game::new(Progress::default(), Now { unix: 0., hour }, 7);
        game.weather = Weather::starting(7, Kind::Clear);
        game.sky = Sky::Clear;
        game
    }
    /// Plays `seconds` at 30 frames per second, at a fixed hour.
    fn play(game: &mut Game, seconds: f32, hour: f32) {
        for _ in 0..(seconds * 30.) as usize {
            let unix = game.grown_at.unwrap_or(0.);
            game.update(1. / 30., Now { unix, hour });
        }
    }
    #[test]
    fn he_walks_to_the_pier_and_catches_fish_by_day() {
        let mut game = game(DAY);
        game.set_auto_work(true);
        game.order(Job::Fish);
        play(&mut game, 20., DAY);
        assert!(game.line.on, "{:?} {:?}", game.man.at, game.man.act);
        play(&mut game, 220., DAY);
        assert!(game.progress.caught.iter().any(|c| c.count > 0));
        let pond = &game.progress.caught[POND_FISH..];
        assert!(pond.iter().all(|c| c.count == 0));
    }
    #[test]
    fn he_goes_home_in_the_evening_and_the_user_does_his_work() {
        let mut game = game(DAY);
        game.set_auto_work(true);
        game.order(Job::Fish);
        play(&mut game, 20., DAY);
        assert!(!game.man.inside);
        play(&mut game, 90., 20.);
        assert!(game.man.inside && !game.is_asleep());
        assert!(!game.smoke.is_empty());
        game.press(land::foot(BEDS[0]));
        play(&mut game, 5., 23.);
        assert!(game.is_asleep() && game.man.task.is_none() && game.goal.is_none());
        assert_eq!(game.progress.beds[0].stage, 0);
        assert_eq!(game.progress.goods[0], PLANT_SPOTS.len() as u32);
        // Sown and watered by two more clicks, one after the other.
        game.press(land::foot(BEDS[0]));
        game.press(land::foot(BEDS[0]));
        let bed = game.progress.beds[0];
        assert!(bed.stage == 1 && bed.care == 1.);
        for job in [Job::Tree(0), Job::Palm(0), Job::Pond]
            .into_iter()
            .chain(Flock::ALL.map(Job::Animals))
        {
            assert!(game.by_hand(job), "{job:?}");
        }
        assert!(game.yard.grain == 1. && game.yard.food == [1.; 2]);
        play(&mut game, 5., 23.);
        assert!(game.is_asleep());
        // The house itself holds no work, so it only says that he sleeps.
        assert!(!game.by_hand(Job::House));
    }
    #[test]
    fn at_night_the_user_fishes_alone_and_must_pull_in_time() {
        let mut game = game(23.);
        assert!(game.man.inside);
        for pull in [true, false] {
            game.press([560., 640.]);
            assert!(game.is_alone() && game.line.phase == Phase::Cast);
            while game.line.phase != Phase::Bite {
                play(&mut game, 0.1, 23.);
            }
            if pull {
                game.press([560., 640.]);
                assert_eq!(game.line.phase, Phase::Reel);
            }
            play(&mut game, 12., 23.);
            assert!(!game.line.on && game.man.inside);
            let caught: u32 = game.progress.caught.iter().map(|c| c.count).sum();
            assert_eq!(caught, 1);
        }
        // In the morning he waits until the line is in before he comes out.
        game.auto_work = true;
        game.press([560., 640.]);
        while game.line.on {
            assert!(game.man.inside);
            play(&mut game, 0.1, 8.);
        }
        play(&mut game, 15., 8.);
        assert!(!game.man.inside);
    }
    #[test]
    fn a_click_marks_where_he_will_stand_until_he_is_there() {
        let mut game = game(DAY);
        game.set_auto_work(true);
        for p in [land::foot(BEDS[4]), [560., 640.], land::foot([1330., 700.])] {
            game.press(p);
            let goal = game.goal.as_ref().expect("no mark").at;
            assert!(land::is_free(goal[0], goal[1]));
            while game.man.task.is_some() {
                assert!(game.goal.as_ref().is_some_and(|g| g.glow == 1.));
                play(&mut game, 0.1, DAY);
            }
            assert_eq!(game.man.at, goal);
            play(&mut game, 1., DAY);
            assert!(game.goal.is_none());
        }
    }
    #[test]
    fn a_click_on_an_animal_sends_him_with_food() {
        let mut game = game(DAY);
        game.set_auto_work(true);
        for (i, flock) in [(1, Flock::Hens), (4, Flock::Pets)] {
            let [x, y] = land::lift(game.yard.herd[i].body.at, 0.);
            assert_eq!(game.hit([x, y - 6.]), Hit::Job(Job::Animals(flock)));
            game.press([x, y - 6.]);
            play(&mut game, 14., DAY);
            assert!(game.is_full(flock), "{flock:?}");
        }
    }
    #[test]
    fn a_click_on_a_ripe_bed_brings_the_harvest_in() {
        let mut game = game(DAY);
        game.set_auto_work(true);
        play(&mut game, 5., DAY);
        assert_eq!(game.hit(land::foot(BEDS[0])), Hit::Job(Job::Bed(0)));
        game.press(land::foot(BEDS[0]));
        play(&mut game, 20., DAY);
        assert_eq!(game.progress.goods[0], PLANT_SPOTS.len() as u32);
        assert!(game.progress.beds[0].stage < RIPE);
        assert!(game.unsaved);
    }
    #[test]
    fn a_hooked_fish_pulls_the_line_about_and_never_circles_the_float() {
        let mut game = game(DAY);
        game.line.on = true;
        game.cast([560., 640.]);
        let (mut sides, mut drops, mut leaps) = ([0f32; 2], 0, 0);
        let mut phases = Vec::new();
        for _ in 0..30 * 40 {
            let (heading, leap) = (game.shoal[0].heading, game.line.leap);
            game.fish(1. / 30.);
            game.swim_sea(1. / 30.);
            game.fly(1. / 30.);
            game.time += 1. / 30.;
            if phases.last() != Some(&game.line.phase) {
                phases.push(game.line.phase);
            }
            match game.line.phase {
                Phase::Reel if game.line.since < FIGHT => {
                    let pull = game.line.pull;
                    assert!(pull[0].hypot(pull[1]) < 90., "{pull:?}");
                    sides = [sides[0].min(pull[0]), sides[1].max(pull[0])];
                    drops = drops.max(game.bits.len());
                    leaps += usize::from(game.line.leap < leap);
                }
                Phase::Show => break,
                Phase::Wait if game.line.bite - game.line.since < 0.4 => {
                    // In front of the bait it holds still.
                    assert!(angle(game.shoal[0].heading - heading).abs() < 0.2);
                }
                _ => {}
            }
        }
        assert!(phases.ends_with(&[Phase::Bite, Phase::Reel, Phase::Show]));
        assert!(sides[0] < -15. && sides[1] > 15., "{sides:?}");
        assert!(drops > 20 && leaps >= 3, "{drops} drops, {leaps} leaps");
    }
    #[test]
    fn pond_fish_gather_at_the_food_without_circling_it() {
        for stage in 1..=RIPE {
            let mut game = game(DAY);
            game.progress.pond.stage = stage;
            let mut turned = [0f32; 6];
            for frame in 0..30 * 10 {
                game.food = 4.;
                let before = game.school;
                game.swim_pond(1. / 30.);
                game.time += 1. / 30.;
                if frame < 30 * 5 {
                    continue;
                }
                for (i, fish) in game.school.iter().enumerate() {
                    turned[i] += angle(fish.heading - before[i].heading).abs();
                    let (dx, dy) = (fish.at[0] - MEAL[0], (fish.at[1] - MEAL[1]) / KZ);
                    let gap = dx.hypot(dy) - 27. * game.pond_size();
                    assert!((-4. ..18.).contains(&gap), "stage {stage}, fish {i}: {gap}");
                }
            }
            // Less than a quarter turn each in five seconds.
            assert!(turned.iter().all(|t| *t < 1.5), "stage {stage}: {turned:?}");
        }
    }
    #[test]
    fn left_alone_he_tends_the_island_waters_it_and_fishes_in_spells() {
        let mut game = game(DAY);
        game.auto_work = true;
        play(&mut game, 360., DAY);
        assert!(game.progress.goods[..CROPS].iter().any(|n| *n > 0));
        // Every kind but the one that still has to be planted.
        let picked = TREE_GOODS.map(|good| game.progress.goods[good] > 0);
        assert_eq!(picked, [true, true, false, true, true]);
        assert!(
            game.progress
                .beds
                .iter()
                .all(|b| (1..RIPE).contains(&b.stage) && b.care > 0.)
        );
        assert!(
            game.progress
                .trees
                .iter()
                .all(|t| t.plot.stage > 0 && (t.plot.stage >= RIPE || t.plot.care > 0.))
        );
        assert!(game.progress.pond.care > 0.);
        assert!(Flock::ALL.iter().all(|flock| game.is_full(*flock)));
        assert_eq!(EGGS.map(|good| game.progress.goods[good]), LAYERS);
        // A bed that ripens meanwhile brings him back to tend it.
        game.progress.beds[4].stage = RIPE;
        play(&mut game, 240., DAY);
        assert!(game.progress.beds[4].stage < RIPE);
    }
    #[test]
    fn he_waters_growing_beds_and_trees_unless_it_rains() {
        let mut game = game(DAY);
        game.set_auto_work(true);
        for bed in &mut game.progress.beds {
            *bed = Plot::new(bed.kind, 1);
        }
        for tree in &mut game.progress.trees {
            tree.plot = Plot::new(tree.plot.kind, 1);
        }
        game.progress.pond.care = 1.;
        game.progress.fed = [Some(0); 2];
        // In the rain he skips watering.
        game.sky = Sky::Rain;
        game.weather = Weather::starting(7, Kind::Rain);
        play(&mut game, 20., DAY);
        assert!(game.progress.beds.iter().all(|b| b.care == 0.));
        assert!(game.progress.trees.iter().all(|t| t.plot.care == 0.));
        // Once it clears, he waters the growing beds and trees himself.
        game.sky = Sky::Clear;
        game.weather = Weather::starting(7, Kind::Clear);
        play(&mut game, 200., DAY);
        assert!(game.progress.beds.iter().all(|b| b.care > 0.));
        assert!(game.progress.trees.iter().all(|t| t.plot.care > 0.));
    }
    #[test]
    fn he_stops_fishing_after_a_spell_instead_of_sitting_forever() {
        let mut game = game(DAY);
        game.set_auto_work(true);
        // Clear chores so he focuses on fishing first.
        for bed in &mut game.progress.beds {
            *bed = Plot::new(bed.kind, 1);
            bed.care = 1.;
        }
        for tree in &mut game.progress.trees {
            tree.plot = Plot::new(tree.plot.kind, 1);
            tree.plot.care = 1.;
        }
        game.progress.pond.care = 1.;
        game.progress.fed = [Some(0); 2];
        game.order(Job::Fish);
        let mut fished = false;
        let mut stopped = false;
        for _ in 0..30 * 180 {
            play(&mut game, 1. / 30., DAY);
            if game.line.on {
                fished = true;
            } else if fished {
                stopped = true;
                break;
            }
        }
        assert!(fished && stopped, "fished={fished}, stopped={stopped}");
    }
    #[test]
    fn a_click_comes_before_the_work_he_finds_himself() {
        let mut game = game(DAY);
        game.auto_work = true;
        play(&mut game, 5., DAY);
        assert_ne!(game.man.task, Some(Job::Pond));
        game.order(Job::Pond);
        play(&mut game, 3., DAY);
        assert_eq!(game.man.task, Some(Job::Pond));
    }
    #[test]
    fn rain_does_not_stop_him_but_a_storm_sends_him_home() {
        let mut game = game(DAY);
        game.auto_work = true;
        game.sky = Sky::Rain;
        play(&mut game, 60., DAY);
        assert!(!game.man.inside);
        game.sky = Sky::Storm;
        play(&mut game, 60., DAY);
        assert!(game.man.inside && !game.is_asleep());
        game.press(land::foot(BEDS[0]));
        play(&mut game, 20., DAY);
        assert!(game.man.inside && !game.smoke.is_empty());
        game.sky = Sky::Clear;
        play(&mut game, 60., DAY);
        assert!(!game.man.inside);
    }
    #[test]
    fn told_not_to_work_he_goes_home_and_the_user_acts_directly() {
        // Whatever he is at: on his way, at work, or fishing, by himself or because of a click.
        for (seconds, fishing) in [(1., false), (12., false), (20., true)] {
            let mut game = game(DAY);
            game.set_auto_work(true);
            if fishing {
                game.order(Job::Fish);
            }
            play(&mut game, seconds, DAY);
            assert!(!game.man.inside && game.line.on == fishing);
            game.set_auto_work(false);
            play(&mut game, 60., DAY);
            assert!(game.man.inside, "after {seconds} s: {:?}", game.man.task);

            // Clicking a bed, animals and the sea acts immediately while he stays indoors.
            game.progress.beds[5].stage = RIPE;
            game.press(land::foot(BEDS[5]));
            assert_eq!(game.progress.beds[5].stage, 0);
            assert!(game.man.inside && game.goal.is_none());

            let [x, y] = land::lift(game.yard.herd[1].body.at, 0.);
            game.press([x, y - 6.]);
            assert!(game.is_full(Flock::Hens));
            assert!(game.man.inside);

            game.press([560., 640.]);
            assert!(game.is_alone() && game.man.inside);
            play(&mut game, 60., DAY);
            assert!(game.man.inside);

            game.set_auto_work(true);
            play(&mut game, 20., DAY);
            assert!(!game.man.inside);
        }
    }
    #[test]
    fn the_weather_goes_on_when_the_clock_starts_over() {
        let mut game = game(DAY);
        game.sky = Sky::Storm;
        play(&mut game, 10., DAY);
        game.weather.rewind(game.time - TIME_LOOP + 1.);
        game.time = TIME_LOOP - 1.;
        play(&mut game, 60., DAY);
        assert!(game.time < 60. && game.air()[2] == 1.);
        assert!(
            game.weather.struck() > 0.,
            "no lightning after the clock started over"
        );
    }
    #[test]
    fn what_he_does_is_heard_once_and_in_order() {
        let mut game = game(DAY);
        let heard = |game: &mut Game, seconds| {
            game.cues.clear();
            play(game, seconds, DAY);
            std::mem::take(&mut game.cues)
        };
        let count = |cues: &[Cue], cue| cues.iter().filter(|c| **c == cue).count();
        // Out of the door, over the grass, along the pier, and the first cast.
        game.set_auto_work(true);
        game.rest();
        game.order(Job::Fish);
        let mut cues = Vec::new();
        while !(game.line.on && game.line.phase == Phase::Wait) {
            cues.extend(heard(&mut game, 0.1));
        }
        let at = |cue| cues.iter().position(|c| *c == cue).expect("not heard");
        let (grass, planks) = (Cue::Step { wood: false }, Cue::Step { wood: true });
        assert!(at(Cue::DoorCloses) < at(planks) && at(grass) < at(planks));
        assert!(at(planks) < at(Cue::Cast));
        assert_eq!(count(&cues, Cue::DoorCloses), 1);
        assert_eq!(count(&cues, Cue::Cast), 1);

        game.hook(true);
        assert_eq!(std::mem::take(&mut game.cues), [Cue::Splash]);
        game.order(Job::Bed(0));
        game.cues.clear();
        let mut cues = Vec::new();
        while game.progress.beds[0].stage == RIPE {
            cues.extend(heard(&mut game, 0.1));
        }
        assert_eq!(count(&cues, Cue::Harvest), 1);
        assert_eq!(count(&cues, Cue::Thunder), 0);
        game.sky = Sky::Storm;
        assert!(count(&heard(&mut game, 60.), Cue::Thunder) > 0);
    }
    #[test]
    fn work_the_user_finishes_for_him_is_done_only_once() {
        // Told to stop, or the evening comes, while he is in the middle of picking.
        for (auto_work, hour) in [(false, DAY), (true, 23.)] {
            let mut game = game(DAY);
            game.set_auto_work(true);
            game.press(land::foot(BEDS[0]));
            while game.man.act != Some(Act::Pick(0)) {
                play(&mut game, 0.1, DAY);
            }
            game.set_auto_work(auto_work);
            play(&mut game, 0.1, hour);
            game.press(land::foot(BEDS[0]));
            play(&mut game, 60., hour);
            assert_eq!(game.progress.goods[0], PLANT_SPOTS.len() as u32);
            assert_eq!(game.progress.beds[0].stage, 0);
            assert!(game.man.inside);
        }
    }
    #[test]
    fn animals_are_fed_at_their_mealtimes_and_refuse_food_when_full() {
        let mut game = game(DAY);
        let at = |game: &mut Game, hours: f32| {
            game.clock = hours % 24.;
            game.grown_at = Some(f64::from(hours) * 3600.);
        };
        // Looked at every half hour of two days.
        let mut meals = [Vec::new(), Vec::new()];
        for half in 12..96 {
            let hours = half as f32 / 2.;
            at(&mut game, hours);
            for flock in Flock::ALL {
                if !game.is_full(flock) {
                    game.finish(Act::Serve(flock));
                    meals[flock as usize].push(hours);
                }
            }
        }
        assert_eq!(meals, [[6., 15., 30., 39.]; 2]);
        // The afternoon's meal lasts until the next morning.
        at(&mut game, 53.9);
        assert!(game.is_full(Flock::Pets));
        at(&mut game, 54.5);
        game.finish(Act::Serve(Flock::Pets));
        // A click on them then brings no food, not even after a restart.
        let mut game = Game::new(
            game.progress.clone(),
            Now {
                unix: 62.5 * 3600.,
                hour: 14.5,
            },
            7,
        );
        for auto_work in [true, false] {
            game.set_auto_work(auto_work);
            let task = game.man.task;
            let [x, y] = land::lift(game.yard.herd[4].body.at, 0.);
            game.press([x, y - 6.]);
            assert!(game.yard.food == [0.; 2] && game.man.task == task && game.goal.is_none());
        }
        at(&mut game, 63.1);
        assert!(!game.is_full(Flock::Pets));
    }
    #[test]
    fn eggs_are_laid_every_morning_and_gathered_once() {
        let mut game = game(DAY);
        let at = |game: &mut Game, hours: f32| {
            game.clock = hours % 24.;
            game.grown_at = Some(f64::from(hours) * 3600.);
        };
        let mut gathered = [Vec::new(), Vec::new()];
        for half in 12..96 {
            let hours = half as f32 / 2.;
            at(&mut game, hours);
            for (i, found) in gathered.iter_mut().enumerate() {
                if game.has_eggs(i) {
                    assert!(game.by_hand(Job::Eggs(i)));
                    found.push(hours);
                }
                assert!(!game.has_eggs(i) && !game.by_hand(Job::Eggs(i)));
            }
        }
        assert_eq!(gathered, [[6., 30.]; 2]);
        assert_eq!(
            EGGS.map(|good| game.progress.goods[good]),
            LAYERS.map(|n| n * 2)
        );
        // A click on the house of the birds gathers them; a second one only says that it is empty.
        at(&mut game, 55.);
        for auto_work in [false, true] {
            game.set_auto_work(auto_work);
            for (i, shed) in SHEDS.iter().enumerate() {
                let [x, y] = land::foot(shed.at);
                assert_eq!(game.hit([x, y - 50.]), Hit::Job(Job::Eggs(i)));
                game.press([x, y - 50.]);
                assert!(!game.has_eggs(i) && game.man.task != Some(Job::Eggs(i)));
            }
            assert_eq!(game.progress.goods[EGGS[1]], LAYERS[1] * 3);
        }
    }
    #[test]
    fn boards_open_immediately_without_calling_the_old_man() {
        let mut game = game(DAY);
        game.set_auto_work(true);
        game.order(Job::Fish);
        play(&mut game, 5., DAY);
        for (board, at) in [
            (Board::Fish, raise(land::foot(FISH_BOARD), 40.)),
            (Board::Goods, raise(land::foot(CROP_BOARD), 40.)),
        ] {
            assert_eq!(game.hit(at), Hit::Board(board));
            game.press(at);
            assert_eq!(game.board, Some(board));
            assert!(game.goal.is_none());
            assert_eq!(game.man.task, Some(Job::Fish));
            game.close_board();
            assert!(game.board.is_none());
        }
    }
    #[test]
    fn every_job_can_be_reached_from_the_door() {
        let mut jobs = vec![Job::Fish, Job::Pond];
        jobs.extend(Flock::ALL.map(Job::Animals));
        jobs.extend((0..SHEDS.len()).map(Job::Eggs));
        jobs.extend((0..BEDS.len()).map(Job::Bed));
        jobs.extend((0..TREES.len()).map(Job::Tree));
        jobs.extend((0..PALMS.len()).map(Job::Palm));
        let mut walk = Walk::default();
        for job in jobs {
            let spot = job.spot();
            let to = walk.nearest(spot, [0.; 2]);
            assert!((to[0] - spot[0]).hypot(to[1] - spot[1]) < 30., "{job:?}");
            assert!(!walk.route(land::door(), to).is_empty(), "{job:?}");
        }
    }
    #[test]
    fn plants_keep_growing_while_puwdesk_is_closed() {
        let mut dry = Plot::new(0, 1);
        assert!(!dry.ripen(BED_STAGE * 0.9, BED_STAGE));
        assert!(dry.ripen(BED_STAGE * 0.2, BED_STAGE) && dry.stage == 2);
        assert!(dry.ripen(1e6, BED_STAGE) && dry.stage == RIPE);
        let mut wet = Plot::new(0, 1);
        wet.care = 1.;
        wet.ripen(BED_STAGE * 0.9, BED_STAGE);
        assert_eq!(wet.stage, RIPE);
        let progress = Progress {
            saved_at: Some(0),
            ..Progress::default()
        };
        let later = Now {
            unix: 86400.,
            hour: DAY,
        };
        assert_eq!(Game::new(progress, later, 7).progress.beds[1].stage, RIPE);
    }
}
