use std::time::Duration;

pub const FIREFLY_COUNT: u32 = 12;

#[derive(Clone, Copy)]
pub struct PointerInput {
    pub position: [f32; 2],
    pub velocity: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SceneUniform {
    pub canvas: [f32; 4],
    pub pointer: [f32; 4],
    pub particles: [[f32; 4]; 96],
    pub sprites: [super::habitat::SpriteUniform; super::habitat::SPRITE_COUNT],
    pub lighting: [f32; 4],
    pub effects: [f32; 4],
}

impl SceneUniform {
    pub fn particle_instances(&self) -> u32 {
        if self.lighting[2] > 0.001
            && self.canvas[3] < 0.5
            && self.effects[1..].iter().any(|v| *v > 0.001)
        {
            self.particles.len() as u32 + FIREFLY_COUNT
        } else if self.particles.iter().any(|particle| particle[2] > 0.) {
            self.particles.len() as u32
        } else {
            0
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Particle {
    position: [f32; 2],
    velocity: [f32; 2],
    life: f32,
    duration: f32,
}

#[derive(Clone)]
pub struct Scene {
    pub reduced_motion: bool,
    time: f32,
    last_input: f32,
    pointer: [f32; 2],
    wind: [f32; 2],
    particles: [Particle; 96],
    seed: u32,
    wildlife: super::habitat::Wildlife,
    clock: super::daylight::LightingClock,
    firefly_visibility: [f32; 3],
    game: super::game::Game,
}
impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}
impl Scene {
    pub fn new() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos() as u32)
            .unwrap_or(0x5729ab41)
            ^ std::process::id();
        Self {
            reduced_motion: false,
            time: 0.,
            last_input: -2.,
            pointer: [0.5, 0.5],
            wind: [0., 0.],
            particles: [Particle::default(); 96],
            seed: seed.max(1),
            wildlife: super::habitat::Wildlife::new(seed.rotate_left(13)),
            clock: super::daylight::LightingClock::default(),
            firefly_visibility: [1.; 3],
            game: super::game::Game::default(),
        }
    }
    pub fn update(&mut self, dt: Duration, pointer: Option<PointerInput>) {
        let dt = dt.as_secs_f32().min(0.1);
        self.time += dt;
        self.clock.refresh();
        self.wildlife.update(self.time);
        self.game
            .update(dt, pointer.map(|p| p.position), self.reduced_motion);
        super::daylight::fade_firefly_groups(
            &mut self.firefly_visibility,
            dt,
            pointer.map(|p| p.position),
        );
        let mut target = [0., 0.];
        if let Some(p) = pointer.filter(|p| {
            p.position
                .iter()
                .chain(p.velocity.iter())
                .all(|x| x.is_finite())
        }) {
            self.pointer = p.position.map(|x| x.clamp(-4., 4.));
            if p.velocity[0].abs() + p.velocity[1].abs() > 0.006 {
                self.last_input = self.time;
            }
            if !self.reduced_motion {
                target = p.velocity.map(|x| (x * 0.014).clamp(-0.025, 0.025));
            }
        }
        let blend = 1. - (-dt * 5.).exp();
        for (wind, target) in self.wind.iter_mut().zip(target) {
            *wind += (target - *wind) * blend;
        }
        for p in &mut self.particles {
            if p.life <= 0. {
                continue;
            }
            p.life = (p.life - dt).max(0.);
            if !self.reduced_motion {
                p.position[0] += (p.velocity[0] + self.wind[0] * 0.7) * dt;
                p.position[1] += p.velocity[1] * dt;
                p.velocity[0] *= (-dt * 0.8).exp();
                p.velocity[1] -= dt * 0.008;
            }
        }
    }
    pub fn click(&mut self, position: [f32; 2]) -> bool {
        if !position.iter().all(|x| x.is_finite() && x.abs() <= 4.) {
            return false;
        }
        self.last_input = self.time;
        let sprites = self.uniform(1, 1).sprites;
        let action = self.game.press(position, &sprites, &mut self.seed);
        match action {
            super::game::Action::Bird => self.wildlife.postpone(0, self.time),
            super::game::Action::Swarm => self.wildlife.postpone(2, self.time),
            _ => {}
        }
        if action != super::game::Action::None {
            return self.game.dragging();
        }
        let mut remaining = if self.reduced_motion { 6 } else { 14 };
        for p in &mut self.particles {
            if remaining == 0 {
                break;
            }
            if p.life > 0. {
                continue;
            }
            let random = super::habitat::random_unit(&mut self.seed);
            let angle = random * std::f32::consts::TAU;
            let duration = 0.8 + random * 1.4;
            *p = Particle {
                position,
                velocity: [angle.cos() * 0.04, angle.sin() * 0.03 - 0.02],
                life: duration,
                duration,
            };
            remaining -= 1;
        }
        false
    }
    pub fn release(&mut self, position: Option<[f32; 2]>) {
        self.game.release(position);
    }
    pub fn dragging(&self) -> bool {
        self.game.dragging()
    }
    pub fn cancel_drag(&mut self) {
        self.game.cancel_drag();
    }
    pub fn interactive(&self) -> bool {
        self.time - self.last_input < 1. || self.game.interactive()
    }
    pub fn uniform(&self, width: u32, height: u32) -> SceneUniform {
        let mut sprites = super::habitat::sprites(
            self.time,
            self.wind[0],
            self.reduced_motion,
            self.wildlife.phases(self.time),
        );
        self.game
            .apply(&mut sprites, self.time, self.reduced_motion);
        let animal_light = if self.reduced_motion {
            0.
        } else {
            self.clock.light[0]
        };
        for animal in &mut sprites[super::habitat::FLORA_COUNT..super::habitat::FLORA_COUNT + 3] {
            animal.atlas[2] *= animal_light;
        }
        for bee in &mut sprites[17..] {
            bee.atlas[2] *= animal_light;
        }
        let mut particles = [[0.; 4]; 96];
        for (out, p) in particles.iter_mut().zip(&self.particles) {
            *out = [
                p.position[0],
                p.position[1],
                if p.life > 0. { p.life / p.duration } else { 0. },
                3.0,
            ];
        }
        SceneUniform {
            canvas: [
                width.max(1) as f32,
                height.max(1) as f32,
                self.time,
                if self.reduced_motion { 1. } else { 0. },
            ],
            pointer: [self.pointer[0], self.pointer[1], self.wind[0], self.wind[1]],
            particles,
            sprites,
            lighting: self.clock.light,
            effects: [
                self.game.shake() * if self.reduced_motion { 0.2 } else { 1. },
                self.firefly_visibility[0],
                self.firefly_visibility[1],
                self.firefly_visibility[2],
            ],
        }
    }
}
pub fn scene_uv(width: u32, height: u32, point: [f32; 2]) -> Option<[f32; 2]> {
    if width == 0
        || height == 0
        || !point.iter().all(|x| x.is_finite())
        || point[0] < 0.
        || point[1] < 0.
        || point[0] >= width as f32
        || point[1] >= height as f32
    {
        return None;
    }
    let size = [
        (height as f32 * 16. / 9.).min(width as f32),
        (width as f32 * 9. / 16.).min(height as f32),
    ];
    Some([
        (point[0] - width as f32 * 0.5) / size[0] + 0.5,
        (point[1] - height as f32 * 0.5) / size[1] + 0.5,
    ])
}
