//! The hall itself: the wizard's movement and spells, enemies, sparks, rune stones, the
//! ward potion, spike pits and the escape through the gate.

use std::collections::HashMap;
use std::time::Duration;

use vnce::game::{
    Aabb, Animation, Animator, Camera, Playback, Scene, SpriteSheet, TileMap, Tileset, Timer,
    Transition, ease, move_and_collide,
};
use vnce::raster::{BlitOptions, Canvas, Rgba};
use vnce::runtime::Context;
use vnce::term::Frame;

use crate::art::{
    TILE, bolt_canvas, draw_background, draw_banners, draw_gate, draw_torch, glow, imp_sheet,
    potion_canvas, slime_sheet, spark_sheet, tile_id, tileset, wizard_sheet,
};
use crate::audio::Sfx;
use crate::level::{self, EnemyKind, Gift};
use crate::visuals::{MAX_TORCHES, TorchLight};
use crate::{Action, GameOver, Pause, Shared, Victory, help_line, present, status_line, view};

const GRAVITY: f32 = 900.0;
const JUMP_SPEED: f32 = 315.0;
const WALK_SPEED: f32 = 100.0;
const SPRINT_SPEED: f32 = 150.0;
const MAX_FALL: f32 = 420.0;
/// Seconds before the tower's alarm bell traps the wizard.
pub const TIME_LIMIT: f32 = 300.0;
const BOLT_SPEED: f32 = 250.0;
/// Collected sparks needed for an extra life.
const SPARKS_PER_LIFE: u32 = 25;

/// The wizard.
struct Wizard {
    body: Aabb,
    previous: (f32, f32),
    velocity: (f32, f32),
    on_ground: bool,
    facing_left: bool,
    /// A ward from a potion takes one hit.
    warded: bool,
    invulnerable: Timer,
    coyote: Timer,
    buffered_jump: Timer,
    /// Shows the casting pose for a moment after a spell.
    casting: Timer,
    animator: Animator,
}

#[derive(Clone, Copy, PartialEq)]
enum EnemyState {
    Walking,
    /// Flattened; disappears when the time runs out.
    Splat(f32),
}

struct Enemy {
    kind: EnemyKind,
    body: Aabb,
    velocity: (f32, f32),
    state: EnemyState,
}

/// A ward potion rising out of its rune stone, then floating in place.
struct Potion {
    body: Aabb,
    rise: f32,
    time: f32,
}

/// A spell bolt.
struct Bolt {
    body: Aabb,
    velocity_x: f32,
    life: f32,
}

struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    color: Rgba,
    size: u32,
    gravity: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Active,
    /// The wizard fell; the time left before the next try.
    Falling(f32),
    /// The gate is opening; the time since it started.
    Escaping(f32),
}

/// The art the hall needs, built once.
struct Art {
    tiles: Tileset,
    wizard: SpriteSheet,
    slime: SpriteSheet,
    imp: SpriteSheet,
    spark: SpriteSheet,
    potion: Canvas,
    bolt: Canvas,
}

/// The playing scene.
pub struct Play {
    map: TileMap,
    art: Art,
    idle: Animation,
    run: Animation,
    jump: Animation,
    hurt: Animation,
    cast: Animation,
    spark_spin: Animator,
    enemy_step: Animator,
    wizard: Wizard,
    sparks: Vec<Aabb>,
    enemies: Vec<Enemy>,
    potions: Vec<Potion>,
    bolts: Vec<Bolt>,
    particles: Vec<Particle>,
    runes: HashMap<(i64, i64), Gift>,
    gate: Aabb,
    gate_pos: (f32, f32),
    torches: Vec<(f32, f32)>,
    camera: Camera,
    /// Tries left.
    pub lives: u8,
    /// Points so far.
    pub score: u32,
    /// Sparks the wizard holds (each spell uses one).
    pub mana: u32,
    collected: u32,
    time_left: f32,
    elapsed: Duration,
    mode: Mode,
}

impl Play {
    /// A fresh try at the hall.
    pub fn new(lives: u8, score: u32, mana: u32) -> Self {
        let level = level::parse();
        let body = Aabb::new(level.start.0, level.start.1, 12.0, 14.0);
        let idle = Animation::still(0);
        let mut camera = Camera::new(320.0, 240.0)
            .with_bounds(level.map.bounds())
            .with_smoothing(0.2)
            .with_dead_zone(28.0, 24.0);
        camera.center_on(body.center().0, body.center().1);

        let enemies = level
            .enemies
            .iter()
            .map(|spawn| Enemy {
                kind: spawn.kind,
                body: Aabb::new(spawn.x, spawn.y, 14.0, 14.0),
                velocity: (
                    match spawn.kind {
                        EnemyKind::Slime => -32.0,
                        EnemyKind::Imp => -46.0,
                    },
                    0.0,
                ),
                state: EnemyState::Walking,
            })
            .collect();

        Self {
            map: level.map,
            art: Art {
                tiles: tileset(),
                wizard: wizard_sheet(),
                slime: slime_sheet(),
                imp: imp_sheet(),
                spark: spark_sheet(),
                potion: potion_canvas(),
                bolt: bolt_canvas(),
            },
            idle: idle.clone(),
            run: Animation::new(1..=3, Duration::from_millis(90), Playback::Loop),
            jump: Animation::still(4),
            hurt: Animation::still(5),
            cast: Animation::still(6),
            spark_spin: Animator::new(Animation::new(
                0..4,
                Duration::from_millis(110),
                Playback::Loop,
            )),
            enemy_step: Animator::new(Animation::new(
                0..2,
                Duration::from_millis(220),
                Playback::Loop,
            )),
            wizard: Wizard {
                body,
                previous: (body.x, body.y),
                velocity: (0.0, 0.0),
                on_ground: false,
                facing_left: false,
                warded: false,
                invulnerable: Timer::once(Duration::ZERO),
                coyote: Timer::once(Duration::ZERO),
                buffered_jump: Timer::once(Duration::ZERO),
                casting: Timer::once(Duration::ZERO),
                animator: Animator::new(idle),
            },
            sparks: level.sparks,
            enemies,
            potions: Vec::new(),
            bolts: Vec::new(),
            particles: Vec::new(),
            runes: level.runes,
            gate: level.gate,
            gate_pos: level.gate_pos,
            torches: level.torches,
            camera,
            lives,
            score,
            mana,
            collected: 0,
            time_left: TIME_LIMIT,
            elapsed: Duration::ZERO,
            mode: Mode::Active,
        }
    }

    fn add_spark(&mut self, shared: &Shared) {
        self.mana += 1;
        self.collected += 1;
        self.score += 50;
        if self.collected.is_multiple_of(SPARKS_PER_LIFE) {
            self.lives = self.lives.saturating_add(1);
            shared.sounds.play(Sfx::Ward);
        } else {
            shared.sounds.play(Sfx::Spark);
        }
    }

    fn burst(&mut self, x: f32, y: f32, color: Rgba, count: usize, speed: f32, gravity: bool) {
        for i in 0..count {
            let angle = i as f32 / count as f32 * std::f32::consts::TAU + 0.4;
            self.particles.push(Particle {
                x,
                y,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed - if gravity { speed } else { 0.0 },
                life: 0.55,
                color,
                size: if gravity { 4 } else { 2 },
                gravity,
            });
        }
    }

    /// The wizard's head struck the tile at `(col, row)`.
    fn strike(&mut self, shared: &Shared, col: i64, row: i64) {
        let tile = TILE as f32;
        let (cx, cy) = (col as f32 * tile + 8.0, row as f32 * tile + 8.0);
        match self.map.get(0, col, row) {
            Some(tile_id::RUNE) => {
                self.map.set(0, col, row, Some(tile_id::SPENT));
                match self.runes.remove(&(col, row)).unwrap_or(Gift::Spark) {
                    Gift::Spark => {
                        self.add_spark(shared);
                        self.burst(cx, cy - 12.0, Rgba::rgb(110, 236, 226), 8, 70.0, false);
                    }
                    Gift::Potion => {
                        shared.sounds.play(Sfx::Potion);
                        self.potions.push(Potion {
                            body: Aabb::new(col as f32 * tile + 2.0, row as f32 * tile, 12.0, 14.0),
                            rise: 16.0,
                            time: 0.0,
                        });
                    }
                }
            }
            Some(tile_id::CRACKED) => {
                self.map.set(0, col, row, None);
                self.score += 20;
                self.burst(cx, cy, Rgba::rgb(116, 110, 146), 6, 80.0, true);
                self.camera.shake(2.0, Duration::from_millis(120));
                shared.sounds.play(Sfx::Crumble);
            }
            _ => shared.sounds.play(Sfx::Bump),
        }
    }

    fn hurt_wizard(&mut self, shared: &Shared) {
        if !self.wizard.invulnerable.is_finished() || self.mode != Mode::Active {
            return;
        }
        if self.wizard.warded {
            self.wizard.warded = false;
            self.wizard.invulnerable = Timer::once(Duration::from_millis(1600));
            let (x, y) = self.wizard.body.center();
            self.burst(x, y, Rgba::rgb(200, 110, 250), 12, 90.0, false);
            self.camera.shake(2.5, Duration::from_millis(180));
            shared.sounds.play(Sfx::Hurt);
        } else {
            self.fall(shared);
        }
    }

    fn fall(&mut self, shared: &Shared) {
        if self.mode != Mode::Active {
            return;
        }
        shared.sounds.music(false);
        shared.sounds.play(Sfx::Fall);
        self.wizard.velocity = (0.0, -260.0);
        self.wizard.animator.play(&self.hurt);
        self.mode = Mode::Falling(1.45);
    }

    /// Whether the wizard touches a spike tile.
    fn on_spikes(&self) -> bool {
        let body = self.wizard.body;
        let tile = TILE as f32;
        let left = (body.x / tile).floor() as i64;
        let right = ((body.x + body.width - 0.5) / tile).floor() as i64;
        // The spikes fill the lower half of their tile.
        let top = ((body.y + body.height * 0.5) / tile).floor() as i64;
        let bottom = ((body.y + body.height - 0.5) / tile).floor() as i64;
        (left..=right)
            .any(|col| (top..=bottom).any(|row| self.map.get(0, col, row) == Some(tile_id::SPIKES)))
    }

    fn update_wizard(&mut self, shared: &Shared, ctx: &Context) {
        let dt = ctx.dt_secs();
        let input = ctx.input();
        let axis = shared.controls.axis(Action::Left, Action::Right, input);
        let sprinting = shared.controls.is_down(Action::Sprint, input);
        let max_speed = if sprinting { SPRINT_SPEED } else { WALK_SPEED };

        let wizard = &mut self.wizard;
        wizard.previous = (wizard.body.x, wizard.body.y);
        wizard.invulnerable.update(ctx.dt());
        wizard.casting.update(ctx.dt());

        let accel = if wizard.on_ground { 700.0 } else { 450.0 };
        let friction = if wizard.on_ground { 700.0 } else { 150.0 };
        if axis != 0.0 {
            wizard.velocity.0 =
                (wizard.velocity.0 + axis * accel * dt).clamp(-max_speed, max_speed);
            wizard.facing_left = axis < 0.0;
        } else if wizard.velocity.0.abs() <= friction * dt {
            wizard.velocity.0 = 0.0;
        } else {
            wizard.velocity.0 -= wizard.velocity.0.signum() * friction * dt;
        }

        if shared.controls.was_pressed(Action::Jump, input) {
            wizard.buffered_jump = Timer::once(Duration::from_millis(120));
        }
        wizard.buffered_jump.update(ctx.dt());
        wizard.coyote.update(ctx.dt());
        let can_jump = wizard.on_ground || !wizard.coyote.is_finished();
        if can_jump && !wizard.buffered_jump.is_finished() {
            wizard.velocity.1 = -JUMP_SPEED;
            shared.sounds.play(Sfx::Jump);
            wizard.on_ground = false;
            wizard.coyote = Timer::once(Duration::ZERO);
            wizard.buffered_jump = Timer::once(Duration::ZERO);
        }
        // Letting go of jump early makes a short hop.
        if !shared.controls.is_down(Action::Jump, input) && wizard.velocity.1 < -JUMP_SPEED * 0.45 {
            wizard.velocity.1 = -JUMP_SPEED * 0.45;
        }
        wizard.velocity.1 = (wizard.velocity.1 + GRAVITY * dt).min(MAX_FALL);

        let map = &self.map;
        let tiles = &self.art.tiles;
        let movement = move_and_collide(
            wizard.body,
            wizard.velocity.0 * dt,
            wizard.velocity.1 * dt,
            TILE as f32,
            |col, row| map.is_solid(tiles, col, row),
        );
        wizard.body = movement.aabb;
        if movement.hit.left || movement.hit.right {
            wizard.velocity.0 = 0.0;
        }
        if movement.hit.bottom || movement.hit.top {
            wizard.velocity.1 = 0.0;
        }
        let was_on_ground = wizard.on_ground;
        wizard.on_ground = movement.hit.bottom;
        if was_on_ground && !wizard.on_ground {
            wizard.coyote = Timer::once(Duration::from_millis(90));
        }

        let animation = if !wizard.casting.is_finished() {
            &self.cast
        } else if !wizard.on_ground {
            &self.jump
        } else if wizard.velocity.0.abs() > 8.0 {
            &self.run
        } else {
            &self.idle
        };
        wizard.animator.play(animation);
        wizard.animator.update(ctx.dt());

        if shared.controls.was_pressed(Action::Cast, input) {
            self.cast_bolt(shared);
        }

        if movement.hit.top {
            // Strike the tile right above the wizard's middle, else the one under an edge.
            let body = self.wizard.body;
            let tile = TILE as f32;
            let head = ((body.y - 1.0) / tile).floor() as i32;
            let middle = (body.center().0 / tile).floor() as i32;
            let left = (body.x / tile).floor() as i32;
            let right = ((body.x + body.width - 0.5) / tile).floor() as i32;
            let solid = |col| self.map.is_solid(&self.art.tiles, col, head);
            let struck = [middle, left, right].into_iter().find(|&col| solid(col));
            if let Some(col) = struck {
                self.strike(shared, i64::from(col), i64::from(head));
            }
        }

        if self.on_spikes() {
            if self.wizard.warded && self.wizard.invulnerable.is_finished() {
                // The ward breaks and throws the wizard out of the pit.
                self.hurt_wizard(shared);
                self.wizard.velocity.1 = -380.0;
            } else if self.wizard.invulnerable.is_finished() {
                self.fall(shared);
            }
        }

        let bottom = self.map.height() as f32 * TILE as f32 + 24.0;
        if self.wizard.body.y > bottom {
            self.fall(shared);
        }
    }

    fn cast_bolt(&mut self, shared: &Shared) {
        if self.mana == 0 {
            shared.sounds.play(Sfx::Bump);
            return;
        }
        self.mana -= 1;
        let body = self.wizard.body;
        let direction = if self.wizard.facing_left { -1.0 } else { 1.0 };
        let x = if self.wizard.facing_left {
            body.x - 6.0
        } else {
            body.x + body.width - 2.0
        };
        self.bolts.push(Bolt {
            body: Aabb::new(x, body.y + 2.0, 8.0, 8.0),
            velocity_x: direction * BOLT_SPEED,
            life: 0.9,
        });
        self.wizard.casting = Timer::once(Duration::from_millis(200));
        shared.sounds.play(Sfx::Cast);
    }

    fn update_bolts(&mut self, shared: &Shared, dt: f32) {
        let mut fizzled = Vec::new();
        let mut zapped = Vec::new();
        for bolt in &mut self.bolts {
            bolt.life -= dt;
            bolt.body.x += bolt.velocity_x * dt;
            let (cx, cy) = bolt.body.center();
            let tile = TILE as f32;
            let in_wall = self.map.is_solid(
                &self.art.tiles,
                (cx / tile).floor() as i32,
                (cy / tile).floor() as i32,
            );
            if in_wall || bolt.life <= 0.0 {
                fizzled.push((cx, cy));
                bolt.life = 0.0;
                continue;
            }
            let target = self.enemies.iter_mut().find(|enemy| {
                enemy.state == EnemyState::Walking && enemy.body.intersects(&bolt.body)
            });
            if let Some(enemy) = target {
                let (ex, ey) = enemy.body.center();
                // An enemy hit by a bolt is gone at once.
                enemy.state = EnemyState::Splat(0.0);
                zapped.push((ex, ey, enemy.kind));
                bolt.life = 0.0;
            }
        }
        self.bolts.retain(|bolt| bolt.life > 0.0);
        for (x, y) in fizzled {
            self.burst(x, y, Rgba::rgb(110, 236, 226), 5, 50.0, false);
        }
        for (x, y, kind) in zapped {
            let (color, points) = match kind {
                EnemyKind::Slime => (Rgba::rgb(120, 210, 90), 100),
                EnemyKind::Imp => (Rgba::rgb(214, 74, 92), 300),
            };
            self.score += points;
            self.burst(x, y, color, 10, 90.0, false);
            shared.sounds.play(Sfx::Zap);
        }
    }

    fn update_potions(&mut self, shared: &Shared, dt: f32) {
        for potion in &mut self.potions {
            potion.time += dt;
            if potion.rise > 0.0 {
                let step = (24.0 * dt).min(potion.rise);
                potion.body.y -= step;
                potion.rise -= step;
            }
        }
        let body = self.wizard.body;
        let before = self.potions.len();
        self.potions.retain(|potion| !potion.body.intersects(&body));
        if self.potions.len() < before {
            self.score += 500;
            self.wizard.warded = true;
            shared.sounds.play(Sfx::Ward);
        }
    }

    fn update_enemies(&mut self, shared: &Shared, dt: f32) {
        let map = &self.map;
        let tiles = &self.art.tiles;
        let bottom = map.height() as f32 * TILE as f32 + 32.0;
        for enemy in &mut self.enemies {
            match enemy.state {
                EnemyState::Splat(left) => enemy.state = EnemyState::Splat(left - dt),
                EnemyState::Walking => {
                    enemy.velocity.1 = (enemy.velocity.1 + GRAVITY * dt).min(MAX_FALL);
                    let movement = move_and_collide(
                        enemy.body,
                        enemy.velocity.0 * dt,
                        enemy.velocity.1 * dt,
                        TILE as f32,
                        |col, row| map.is_solid(tiles, col, row),
                    );
                    enemy.body = movement.aabb;
                    if movement.hit.left || movement.hit.right {
                        enemy.velocity.0 = -enemy.velocity.0;
                    }
                    if movement.hit.bottom || movement.hit.top {
                        enemy.velocity.1 = 0.0;
                    }
                }
            }
        }

        let body = self.wizard.body;
        let falling = self.wizard.velocity.1 > 0.0;
        let mut bounce = false;
        let mut hurt = false;
        let mut stomped = 0;
        for enemy in &mut self.enemies {
            if enemy.state != EnemyState::Walking || !body.intersects(&enemy.body) {
                continue;
            }
            let from_above =
                falling && body.y + body.height - 6.0 <= enemy.body.y + enemy.body.height * 0.6;
            match (enemy.kind, from_above) {
                (EnemyKind::Slime, true) => {
                    enemy.state = EnemyState::Splat(0.45);
                    bounce = true;
                    stomped += 1;
                }
                // The imp's spiked helmet hurts, but still throws the wizard up.
                (EnemyKind::Imp, true) => {
                    bounce = true;
                    hurt = true;
                }
                (_, false) => hurt = true,
            }
        }
        self.score += 100 * stomped;
        if bounce {
            self.wizard.velocity.1 = -235.0;
            self.wizard.on_ground = false;
            shared.sounds.play(Sfx::Stomp);
        }
        if hurt {
            self.hurt_wizard(shared);
        }
        self.enemies.retain(|enemy| {
            enemy.body.y < bottom
                && match enemy.state {
                    EnemyState::Walking => true,
                    EnemyState::Splat(left) => left > 0.0,
                }
        });
    }

    fn update_particles(&mut self, dt: f32) {
        for particle in &mut self.particles {
            particle.life -= dt;
            if particle.gravity {
                particle.vy += GRAVITY * 0.85 * dt;
            }
            particle.x += particle.vx * dt;
            particle.y += particle.vy * dt;
        }
        self.particles.retain(|particle| particle.life > 0.0);
    }

    /// The fall animation; returns the next scene when it is over.
    fn update_falling(&mut self, shared: &mut Shared, left: f32, dt: f32) -> Transition<Shared> {
        let left = left - dt;
        self.mode = Mode::Falling(left);
        self.wizard.previous = (self.wizard.body.x, self.wizard.body.y);
        self.wizard.velocity.1 += GRAVITY * dt;
        self.wizard.body.y += self.wizard.velocity.1 * dt;
        if left > 0.0 {
            return Transition::None;
        }
        let lives = self.lives.saturating_sub(1);
        if lives > 0 {
            return Transition::switch(Play::new(lives, self.score, self.mana));
        }
        shared.record(self.score, None);
        Transition::switch(GameOver { score: self.score })
    }

    /// The gate opens and the wizard walks out; returns the next scene when done.
    fn update_escaping(
        &mut self,
        shared: &mut Shared,
        ctx: &Context,
        time: f32,
    ) -> Transition<Shared> {
        let time = time + ctx.dt_secs();
        self.mode = Mode::Escaping(time);
        self.wizard.previous = (self.wizard.body.x, self.wizard.body.y);
        if time > 0.9 {
            self.wizard.facing_left = false;
            self.wizard.body.x += 48.0 * ctx.dt_secs();
            self.wizard.animator.play(&self.run);
            self.wizard.animator.update(ctx.dt());
        }
        self.camera
            .update(ctx.dt(), Some(self.wizard.body.center()));
        if time < 2.2 {
            return Transition::None;
        }
        let bonus = self.time_left.max(0.0) as u32 * 10;
        let score = self.score + bonus;
        shared.record(score, Some(self.elapsed));
        Transition::switch(Victory {
            score,
            time: self.elapsed,
        })
    }

    /// The torches whose light the GPU paints on the wall: the (up to) three nearest the
    /// middle of the view, with their flames in screen pixels.
    fn torch_lights(&self, offset: (i32, i32), width: u32) -> Vec<TorchLight> {
        let middle = offset.0 as f32 + width as f32 / 2.0;
        let mut lights: Vec<(f32, TorchLight)> = self
            .torches
            .iter()
            .enumerate()
            .map(|(index, &(x, y))| {
                let light = TorchLight {
                    x: x + 4.0 - offset.0 as f32,
                    y: y - 2.0 - offset.1 as f32,
                    seed: index as f32 * 1.7,
                };
                ((x - middle).abs(), light)
            })
            .collect();
        lights.sort_by(|a, b| a.0.total_cmp(&b.0));
        lights
            .into_iter()
            .take(MAX_TORCHES)
            .map(|(_, light)| light)
            .collect()
    }

    /// Draws the hall as seen by the camera, `alpha` of the way to the next update, at
    /// `time` seconds. `wall` is the far wall already painted (by the GPU or the CPU);
    /// without it the CPU draws it here.
    fn draw_world(&self, canvas: &mut Canvas, alpha: f32, time: f32, wall: bool) {
        let offset = self.camera.offset(alpha);
        if wall {
            draw_banners(canvas, offset, time);
        } else {
            draw_background(canvas, offset, time);
        }
        let screen = |x: f32, y: f32| (x.round() as i32 - offset.0, y.round() as i32 - offset.1);

        for (index, &(x, y)) in self.torches.iter().enumerate() {
            let (sx, sy) = screen(x, y);
            draw_torch(canvas, sx, sy, time, index as f32 * 1.7);
        }
        let open = match self.mode {
            Mode::Escaping(time) => (time / 0.9).min(1.0),
            _ => 0.0,
        };
        let (gx, gy) = screen(self.gate_pos.0, self.gate_pos.1);
        draw_gate(canvas, gx, gy, open, time);

        self.map.draw(&self.art.tiles, canvas, offset);

        // Rune stones still holding something glow softly.
        for &(col, row) in self.runes.keys() {
            let (sx, sy) = screen(
                col as f32 * TILE as f32 + 8.0,
                row as f32 * TILE as f32 + 8.0,
            );
            let pulse = 0.12 + 0.06 * (time * 3.0 + col as f32).sin();
            glow(canvas, sx, sy, 14.0, (110, 236, 226), pulse);
        }

        for spark in &self.sparks {
            let (x, y) = screen(spark.x, spark.y);
            glow(canvas, x + 6, y + 5, 9.0, (110, 236, 226), 0.2);
            let frame = self.spark_spin.frame();
            self.art
                .spark
                .draw(canvas, frame, x, y, BlitOptions::default());
        }
        for potion in &self.potions {
            let bob = (potion.time * 3.0).sin() * 1.5;
            let (x, y) = screen(potion.body.x, potion.body.y + bob);
            glow(canvas, x + 6, y + 8, 12.0, (200, 110, 250), 0.25);
            canvas.blit(&self.art.potion, x, y, BlitOptions::default());
        }
        for enemy in &self.enemies {
            let (x, y) = screen(enemy.body.x - 1.0, enemy.body.y - 2.0);
            let options = BlitOptions::default().with_flip_x(enemy.velocity.0 > 0.0);
            match (enemy.kind, enemy.state) {
                (EnemyKind::Slime, EnemyState::Splat(_)) => {
                    self.art.slime.draw(canvas, 2, x, y, options);
                }
                (EnemyKind::Slime, EnemyState::Walking) => {
                    let frame = self.enemy_step.frame();
                    self.art.slime.draw(canvas, frame, x, y, options);
                }
                (EnemyKind::Imp, EnemyState::Walking) => {
                    let frame = self.enemy_step.frame();
                    self.art.imp.draw(canvas, frame, x, y, options);
                }
                (EnemyKind::Imp, EnemyState::Splat(_)) => {}
            }
        }
        for bolt in &self.bolts {
            let (x, y) = screen(bolt.body.x, bolt.body.y);
            glow(canvas, x + 4, y + 4, 10.0, (110, 236, 226), 0.3);
            let options = BlitOptions::default().with_flip_x(bolt.velocity_x < 0.0);
            canvas.blit(&self.art.bolt, x, y, options);
        }
        for particle in &self.particles {
            let (x, y) = screen(particle.x, particle.y);
            canvas.fill_rect(x, y, particle.size, particle.size, particle.color);
        }

        // The wizard blinks while protected after a hit.
        let hidden = !self.wizard.invulnerable.is_finished()
            && ((time * 1000.0) as u32 / 80).is_multiple_of(2);
        if !hidden {
            let x = ease::lerp(self.wizard.previous.0, self.wizard.body.x, alpha);
            let y = ease::lerp(self.wizard.previous.1, self.wizard.body.y, alpha);
            let (sx, sy) = screen(x - 2.0, y - 2.0);
            if self.wizard.warded {
                // The ward: a violet haze and a ring that breathes.
                let pulse = (time * 5.0).sin();
                glow(
                    canvas,
                    sx + 8,
                    sy + 8,
                    16.0,
                    (200, 110, 250),
                    0.45 + 0.1 * pulse,
                );
                let ring = (11.0 + pulse) as u32;
                canvas.circle(sx + 8, sy + 8, ring, Rgba::rgb(220, 160, 255));
            }
            let options = BlitOptions::default().with_flip_x(self.wizard.facing_left);
            let frame = self.wizard.animator.frame();
            self.art.wizard.draw(canvas, frame, sx, sy, options);
        }
    }

    /// For tests: how many rune stones and enemies are left.
    #[cfg(test)]
    pub fn counts(&self) -> (usize, usize) {
        (self.runes.len(), self.enemies.len())
    }
}

impl Scene<Shared> for Play {
    fn start(&mut self, shared: &mut Shared, _ctx: &mut Context) {
        shared.sounds.music(true);
    }

    fn resume(&mut self, shared: &mut Shared, _ctx: &mut Context) {
        shared.sounds.duck(false);
    }

    fn update(&mut self, shared: &mut Shared, ctx: &mut Context) -> Transition<Shared> {
        let dt = ctx.dt_secs();
        shared.display_keys(ctx);
        match self.mode {
            Mode::Falling(left) => return self.update_falling(shared, left, dt),
            Mode::Escaping(time) => return self.update_escaping(shared, ctx, time),
            Mode::Active => {}
        }
        if shared.controls.was_pressed(Action::Pause, ctx.input()) {
            shared.sounds.play(Sfx::Blip);
            shared.sounds.duck(true);
            return Transition::push(Pause);
        }

        self.elapsed += ctx.dt();
        self.time_left = (self.time_left - dt).max(0.0);
        if self.time_left <= 0.0 {
            self.fall(shared);
            return Transition::None;
        }

        self.spark_spin.update(ctx.dt());
        self.enemy_step.update(ctx.dt());
        self.update_wizard(shared, ctx);
        self.update_bolts(shared, dt);
        self.update_potions(shared, dt);
        self.update_enemies(shared, dt);
        self.update_particles(dt);

        let body = self.wizard.body;
        let before = self.sparks.len();
        self.sparks.retain(|spark| !spark.intersects(&body));
        for _ in self.sparks.len()..before {
            self.add_spark(shared);
        }

        if self.mode == Mode::Active && body.intersects(&self.gate) {
            shared.sounds.music(false);
            shared.sounds.play(Sfx::Escape);
            self.mode = Mode::Escaping(0.0);
            self.wizard.velocity = (0.0, 0.0);
        }
        self.camera
            .update(ctx.dt(), Some(self.wizard.body.center()));
        Transition::None
    }

    fn render(&mut self, shared: &Shared, ctx: &Context, frame: &mut Frame<'_>) {
        let (area, width, height) = view(ctx, frame);
        if width > 0 {
            if self.camera.viewport() != (width as f32, height as f32) {
                self.camera.set_viewport(width as f32, height as f32);
            }
            let time = ctx.elapsed().as_secs_f32();
            let offset = self.camera.offset(ctx.alpha());
            let torches = self.torch_lights(offset, width);
            let mut canvas = shared
                .visuals
                .borrow_mut()
                .wall(width, height, offset, time, &torches)
                .clone();
            self.draw_world(&mut canvas, ctx.alpha(), time, true);
            present(frame, area, &canvas);
        }
        let ward = if self.wizard.warded { " · WARD" } else { "" };
        status_line(
            frame,
            &format!(
                " SPIRE · SCORE {:06} · MANA {:02} · LIVES {} · TIME {:03}{ward} · {} · {:.0} fps",
                self.score,
                self.mana,
                self.lives,
                self.time_left.ceil() as u32,
                shared.renderer(),
                ctx.fps()
            ),
        );
        help_line(
            frame,
            " ←→/AD: Move · X: Run · Space/↑/W: Jump · C/K: Spell · P: Pause · G: Mode · V: GPU",
        );
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use vnce::raster::Canvas;

    use super::Play;

    /// Writes pictures of the hall from start to gate to the folder in `SPIRE_SNAPSHOTS`
    /// (skipped without it), with a warded wizard. For looking at the art, not a check.
    #[test]
    fn hall_snapshots() {
        let Ok(folder) = std::env::var("SPIRE_SNAPSHOTS") else {
            return;
        };
        let mut play = Play::new(3, 0, 3);
        play.wizard.warded = true;
        play.camera.set_viewport(400.0, 240.0);
        for (index, x) in [0.0_f32, 450.0, 900.0, 1300.0, 1750.0, 2250.0]
            .into_iter()
            .enumerate()
        {
            play.wizard.body.x = x + 120.0;
            play.camera.center_on(x + 200.0, 120.0);
            play.camera.update(Duration::from_millis(16), None);
            let mut canvas = Canvas::new(400, 240);
            play.draw_world(&mut canvas, 1.0, 0.3, false);
            let png = canvas
                .scaled(1200, 720)
                .to_png()
                .expect("the picture encodes");
            std::fs::write(format!("{folder}/spire-{index}.png"), png).expect("written");
        }
    }
}
