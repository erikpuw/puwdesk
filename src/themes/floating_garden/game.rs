use super::{
    habitat::{self, SpriteUniform},
    loot,
};

const ITEM_SIZE: [f32; 2] = [0.045, 0.080];
const IDLE_SECONDS: f32 = 30.;
/// Seconds a startled bird takes to leave the sky.
const BIRD_FLEES: f32 = 4.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Tree,
    TreeLocked,
    Grab,
    Bird,
    Bee,
    Swarm,
}

#[derive(Clone, Copy)]
pub struct Item {
    pub kind: usize,
    pub position: [f32; 2],
    pub idle: f32,
    velocity: [f32; 2],
    angle: f32,
    spin: f32,
    held: bool,
    offset: [f32; 2],
}

#[derive(Clone, Copy)]
struct Escape {
    from: [f32; 2],
    age: f32,
}

#[derive(Clone)]
pub struct Game {
    item: Option<Item>,
    shake: f32,
    shake_velocity: f32,
    cooldown: f32,
    bird: Option<Escape>,
    bee: Option<Escape>,
    bee_heat: f32,
    swarm: f32,
    swarm_from: [f32; 2],
    /// Speed of the hardest landing nobody has asked about yet.
    landed: f32,
    pointer: [f32; 2],
    island: [f32; 2],
}

impl Default for Game {
    fn default() -> Self {
        Self {
            item: None,
            shake: 0.,
            shake_velocity: 0.,
            cooldown: 0.,
            bird: None,
            bee: None,
            bee_heat: 0.,
            swarm: 0.,
            swarm_from: [0.; 2],
            landed: 0.,
            pointer: [0.5, 0.5],
            island: [0., 0.],
        }
    }
}

fn hit_animal(sprite: &SpriteUniform, point: [f32; 2], tolerance: f32) -> bool {
    sprite.atlas[2] > 0.01
        && (point[0] - sprite.bounds[0]).abs() < sprite.bounds[2] * 0.45 + tolerance
        && (point[1] - (sprite.bounds[1] - sprite.bounds[3] * 0.2)).abs()
            < sprite.bounds[3] * 0.45 + tolerance
}

fn surface(x: f32, island: [f32; 2]) -> Option<f32> {
    let x = x - island[0];
    let edge = [
        [0.32, 0.63],
        [0.45, 0.59],
        [0.56, 0.55],
        [0.65, 0.57],
        [0.75, 0.64],
        [0.845, 0.68],
    ];
    edge.windows(2)
        .find(|p| x >= p[0][0] && x <= p[1][0])
        .map(|p| p[0][1] + (p[1][1] - p[0][1]) * (x - p[0][0]) / (p[1][0] - p[0][0]) + island[1])
}

impl Game {
    pub fn item(&self) -> Option<&Item> {
        self.item.as_ref()
    }
    pub fn dragging(&self) -> bool {
        self.item.is_some_and(|item| item.held)
    }
    pub fn shake(&self) -> f32 {
        self.shake
    }
    pub fn swarming(&self) -> bool {
        self.swarm > 0.
    }
    /// How hard something hit the ground since the last call, from 0 to 1.
    pub fn take_landing(&mut self) -> Option<f32> {
        let speed = std::mem::take(&mut self.landed);
        // Something lying still is pressed down a little on every step.
        (speed > 0.06).then(|| (speed / 0.7).min(1.))
    }
    /// The floating island's current drift, so the ground and the tree follow it.
    pub fn set_island(&mut self, offset: [f32; 2]) {
        self.island = offset;
    }

    pub fn press(
        &mut self,
        point: [f32; 2],
        sprites: &[SpriteUniform; habitat::SPRITE_COUNT],
        seed: &mut u32,
    ) -> Action {
        if !point.iter().all(|p| p.is_finite()) {
            return Action::None;
        }
        if let Some(item) = &mut self.item {
            let delta = [
                (point[0] - item.position[0]) * 16. / 9.,
                point[1] - item.position[1],
            ];
            let (sin, cos) = item.angle.sin_cos();
            let local = [
                (delta[0] * cos + delta[1] * sin) * 9. / 16. / ITEM_SIZE[0] + 0.5,
                (-delta[0] * sin + delta[1] * cos) / ITEM_SIZE[1] + 0.5,
            ];
            if loot::hit(item.kind, local) {
                item.held = true;
                item.idle = 0.;
                item.offset = [item.position[0] - point[0], item.position[1] - point[1]];
                return Action::Grab;
            }
        }
        if hit_animal(&sprites[12], point, 0.005) {
            self.bird = Some(Escape {
                from: [sprites[12].bounds[0], sprites[12].bounds[1]],
                age: 0.,
            });
            return Action::Bird;
        }
        if hit_animal(&sprites[14], point, 0.012) {
            self.bee_heat += 1.;
            self.bee = Some(Escape {
                from: [sprites[14].bounds[0], sprites[14].bounds[1]],
                age: 0.,
            });
            if self.bee_heat >= 3.5 {
                self.bee_heat = 0.;
                self.swarm = 8.;
                self.swarm_from = [sprites[14].bounds[0], sprites[14].bounds[1]];
                return Action::Swarm;
            }
            return Action::Bee;
        }
        if !loot::tree_hit([point[0] - self.island[0], point[1] - self.island[1]]) {
            return Action::None;
        }
        if self.item.is_some() {
            return Action::TreeLocked;
        }
        if self.cooldown > 0. {
            return Action::TreeLocked;
        }
        self.cooldown = 0.35;
        self.shake_velocity =
            (self.shake_velocity + 0.40 + habitat::random_unit(seed) * 0.04).min(0.7);
        if habitat::random_unit(seed) < 0.22 {
            let kind = (habitat::random_unit(seed) * loot::NAMES.len() as f32) as usize;
            self.item = Some(Item {
                kind: kind.min(loot::NAMES.len() - 1),
                position: [0.53 + habitat::random_unit(seed) * 0.16, 0.28],
                velocity: [(habitat::random_unit(seed) - 0.5) * 0.08, 0.01],
                angle: 0.,
                spin: (habitat::random_unit(seed) - 0.5) * 3.,
                held: false,
                offset: [0.; 2],
                idle: 0.,
            });
        }
        Action::Tree
    }

    pub fn release(&mut self, point: Option<[f32; 2]>) {
        if let Some(item) = &mut self.item
            && item.held
        {
            if let Some(point) = point.filter(|p| p.iter().all(|v| v.is_finite())) {
                item.position = [point[0] + item.offset[0], point[1] + item.offset[1]];
            }
            item.held = false;
            item.idle = 0.;
            if item.velocity[0].abs() + item.velocity[1].abs() < 0.03 {
                item.velocity[1] = -0.16;
            }
            item.spin = item.velocity[0] * 5.;
        }
    }

    pub fn cancel_drag(&mut self) {
        if let Some(item) = &mut self.item
            && item.held
        {
            item.held = false;
            item.velocity = [0.; 2];
            item.idle = 0.;
        }
    }

    pub fn update(&mut self, dt: f32, point: Option<[f32; 2]>, reduced: bool) {
        if reduced && let Some(item) = &mut self.item {
            item.angle = 0.;
            item.spin = 0.;
        }
        if !dt.is_finite() || dt <= 0. {
            return;
        }
        let dt = dt.min(0.4);
        let point = point.filter(|p| p.iter().all(|v| v.is_finite()));
        if let Some(point) = point {
            self.pointer = point.map(|p| p.clamp(0.02, 0.98));
        }
        self.cooldown = (self.cooldown - dt).max(0.);
        self.bee_heat = (self.bee_heat - dt * 0.12).max(0.);
        self.swarm = (self.swarm - dt).max(0.);
        for (escape, duration) in [(&mut self.bird, BIRD_FLEES), (&mut self.bee, 0.8)] {
            if let Some(state) = escape {
                state.age += dt;
                if state.age >= duration {
                    *escape = None;
                }
            }
        }
        let steps = (dt / 0.016).ceil() as usize;
        let step = dt / steps as f32;
        for _ in 0..steps {
            self.shake_velocity += (-self.shake * 70. - self.shake_velocity * 7.) * step;
            self.shake += self.shake_velocity * step;
            if let Some(item) = &mut self.item
                && !item.held
            {
                let previous_foot = item.position[1] + ITEM_SIZE[1] * 0.44;
                item.velocity[1] += 0.65 * step;
                item.position[0] += item.velocity[0] * step;
                item.position[1] += item.velocity[1] * step;
                item.angle += item.spin * step;
                if let Some(ground) = surface(item.position[0], self.island)
                    && item.position[1] + ITEM_SIZE[1] * 0.44 >= ground
                    && previous_foot <= ground + 0.02
                    && item.velocity[1] >= 0.
                {
                    item.position[1] = ground - ITEM_SIZE[1] * 0.44;
                    self.landed = self.landed.max(item.velocity[1]);
                    item.velocity[1] *= if reduced { 0. } else { -0.25 };
                    item.velocity[0] *= 0.65;
                    item.spin *= 0.3;
                    item.angle *= 0.7;
                    if item.velocity[1].abs() < 0.03 {
                        item.velocity[1] = 0.;
                        item.angle = 0.;
                    }
                }
            }
        }
        if let Some(item) = &mut self.item {
            if item.held {
                item.idle = 0.;
                item.angle = 0.;
                if let Some(point) = point {
                    let target = [point[0] + item.offset[0], point[1] + item.offset[1]];
                    for (axis, target) in target.into_iter().enumerate() {
                        item.velocity[axis] = (item.velocity[axis] * 0.4
                            + (target - item.position[axis]) / dt * 0.6)
                            .clamp(-2.5, 2.5);
                        item.position[axis] = target;
                    }
                }
            } else {
                item.idle += dt;
            }
            if item.idle >= IDLE_SECONDS
                || item.position[0] < -0.12
                || item.position[0] > 1.12
                || item.position[1] < -0.15
                || item.position[1] > 1.15
            {
                self.item = None;
            }
        }
    }

    pub fn apply(
        &self,
        sprites: &mut [SpriteUniform; habitat::SPRITE_COUNT],
        time: f32,
        reduced: bool,
        span: [f32; 2],
    ) {
        if let Some(item) = self.item {
            sprites[16] = SpriteUniform {
                bounds: [
                    item.position[0],
                    item.position[1],
                    ITEM_SIZE[0],
                    ITEM_SIZE[1],
                ],
                atlas: [
                    100. + item.kind as f32,
                    1.,
                    ((IDLE_SECONDS - item.idle) / 2.).clamp(0., 1.),
                    0.,
                ],
                pivot: [0.5, 0.5, if reduced { 0. } else { item.angle }, 0.],
            };
        }
        if let Some(escape) = self.bird {
            let progress = (escape.age / BIRD_FLEES).clamp(0., 1.);
            let destination = if escape.from[0] >= 0.5 {
                span[1] + 0.12
            } else {
                span[0] - 0.12
            };
            let bird = &mut sprites[12];
            *bird = SpriteUniform {
                bounds: [0., 0., 0.065, 0.116],
                atlas: [0., 1., 1., 0.],
                pivot: [0.5, 0.73, 0., 0.],
            };
            bird.bounds[0] = escape.from[0] + (destination - escape.from[0]) * progress;
            bird.bounds[1] = escape.from[1] - progress * 0.3;
            habitat::flap(bird, [8, 9], time * 9.);
            bird.atlas[1] = if destination > escape.from[0] {
                1.
            } else {
                -1.
            };
            bird.atlas[2] = ((BIRD_FLEES - escape.age) / 0.4).clamp(0., 1.);
        }
        if let Some(escape) = self.bee {
            let dodge = (escape.age / 0.8 * std::f32::consts::PI).sin();
            sprites[14].bounds[0] = escape.from[0] + dodge * 0.025;
            sprites[14].bounds[1] = escape.from[1] - dodge * 0.025;
        }
        if self.swarm > 0. {
            let arrival = ((8. - self.swarm) / 0.8).clamp(0., 1.);
            for index in 0..8 {
                let phase = time * 2.5 + index as f32 * 2.39996;
                let target = [
                    self.pointer[0] + phase.cos() * (0.025 + index as f32 * 0.002),
                    self.pointer[1] + phase.sin() * 0.045,
                ];
                let mut bee = sprites[14];
                bee.pivot = [0.5, 0.73, 0., 0.];
                bee.bounds = [
                    self.swarm_from[0] + (target[0] - self.swarm_from[0]) * arrival,
                    self.swarm_from[1] + (target[1] - self.swarm_from[1]) * arrival,
                    0.023,
                    0.041,
                ];
                bee.atlas = [
                    0.,
                    if phase.sin() > 0. { -1. } else { 1. },
                    (self.swarm / 0.8).min(1.),
                    0.,
                ];
                habitat::flap(&mut bee, [11, 14], time * 12. + index as f32);
                sprites[17 + index] = bee;
            }
        }
    }
}
