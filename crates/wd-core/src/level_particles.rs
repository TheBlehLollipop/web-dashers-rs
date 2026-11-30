//! Port of `level-particles.js`: custom particle emitters (object 2065).
//!
//! Phaser's particle manager is replaced with a small explicit simulation that produces one draw
//! record per live particle in `Fx::particle_draws`; the host draws those records with the same atlas
//! frame as the original (`particle_NN_001.png`).
use crate::game::Game;
use crate::jsmath as m;
use crate::level::LevelObject;
use crate::trigger_raw::{flag, rv};
use std::collections::BTreeMap;

const DEG: f64 = std::f64::consts::PI / 180.0;

pub const FIELDS: [&str; 72] = [
    "maxParticles", "duration", "life", "lifeVar", "emission", "angle", "angleVar", "speed", "speedVar", "posVarX", "posVarY",
    "gravityX", "gravityY", "accelRad", "accelRadVar", "accelTan", "accelTanVar", "startSize", "startSizeVar", "startSpin", "startSpinVar",
    "startR", "startRVar", "startG", "startGVar", "startB", "startBVar", "startA", "startAVar", "endSize", "endSizeVar", "endSpin", "endSpinVar",
    "endR", "endRVar", "endG", "endGVar", "endB", "endBVar", "endA", "endAVar", "fadeIn", "fadeInVar", "fadeOut", "fadeOutVar",
    "startRad", "startRadVar", "endRad", "endRadVar", "rotPerSec", "rotPerSecVar", "emitterMode", "positionType", "additive", "spinEqual",
    "rotIsDir", "dynRot", "texture", "uniformColor", "frictionP", "frictionPVar", "respawn", "respawnVar", "orderSensitive", "sizeEqual",
    "radEqual", "startRGBSync", "endRGBSync", "frictionS", "frictionSVar", "frictionR", "frictionRVar",
];

#[derive(Clone, Debug)]
pub struct ParticleCfg { pub v: BTreeMap<&'static str, f64> }

impl ParticleCfg {
    pub fn parse(o: &LevelObject) -> Option<ParticleCfg> {
        let s = rv(o, 145)?;
        let tokens: Vec<&str> = s.split('a').collect();
        if tokens.len() < 50 { return None; }
        let mut v = BTreeMap::new();
        for (i, name) in FIELDS.iter().enumerate() {
            let x = tokens.get(i).and_then(|t| crate::js::parse_float(t)).filter(|f| f.is_finite()).unwrap_or(0.0);
            v.insert(*name, x);
        }
        Some(ParticleCfg { v })
    }
    fn g(&self, k: &str) -> f64 { *self.v.get(k).unwrap_or(&0.0) }
}

#[derive(Clone, Debug)]
pub struct Particle {
    x: f64, y: f64, ox: f64, oy: f64, vx: f64, vy: f64,
    dir_x: f64, dir_y: f64, dir_rotation: f64,
    radius0: f64, radius1: f64, rad_angle: f64, rad_speed: f64,
    accel_rad: f64, accel_tan: f64, size0: f64, size1: f64,
    spin0: f64, spin1: f64, color0: [f64; 4], color1: [f64; 4],
    fade_in: f64, fade_out: f64,
    life_ms: f64, elapsed_ms: f64,
    scale: f64, rotation: f64, tint: i64, alpha: f64,
    frame_width: f64,
}

impl Particle {
    fn life_t(&self) -> f64 { if self.life_ms <= 0.0 { 1.0 } else { (self.elapsed_ms / self.life_ms).max(0.0).min(1.0) } }
}

#[derive(Clone, Debug)]
pub struct ParticleSystem {
    pub sprite: usize, pub cfg: ParticleCfg, pub frame: String,
    pub flip_x: bool, pub flip_y: bool, pub use_obj_color: bool, pub uniform_obj_color: bool,
    pub quick_start: bool, pub animate_on_trigger: bool, pub triggered: bool, pub grouped: bool,
    pub emitter_on: bool, pub started: bool, pub restart_pending: bool,
    pub particles: Vec<Particle>, pub spawn_acc: f64, pub frame_width: f64,
    pub gravity_x: f64, pub gravity_y: f64, pub opacity: f64, pub sprite_tint: i64,
}

static PSEED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0x9e3779b97f4a7c15);
fn prand() -> f64 {
    use std::sync::atomic::Ordering::Relaxed;
    let mut x = PSEED.load(Relaxed);
    x ^= x << 13; x ^= x >> 7; x ^= x << 17;
    PSEED.store(x, Relaxed);
    (x >> 11) as f64 / (1u64 << 53) as f64
}
fn rand(base: f64, var: f64) -> f64 { base + var * (prand() * 2.0 - 1.0) }
fn clamp01(v: f64) -> f64 { v.max(0.0).min(1.0) }

impl ParticleSystem {
    pub fn new(sprite: usize, o: &LevelObject, cfg: ParticleCfg) -> ParticleSystem {
        let tex = cfg.g("texture") as i64;
        let frame = format!("particle_{:02}_001.png", tex.max(0));
        let grouped = cfg.g("positionType") == 2.0;
        ParticleSystem {
            sprite, cfg, frame,
            flip_x: flag(o, 4), flip_y: flag(o, 5), use_obj_color: flag(o, 146),
            uniform_obj_color: flag(o, 147), quick_start: flag(o, 211), animate_on_trigger: flag(o, 123),
            triggered: false, grouped, emitter_on: false, started: false, restart_pending: false,
            particles: Vec::new(), spawn_acc: 0.0, frame_width: 32.0,
            gravity_x: 0.0, gravity_y: 0.0, opacity: 1.0, sprite_tint: 0xffffff,
        }
    }

    pub fn activate(&mut self) { self.triggered = true; self.restart_pending = true; }
    pub fn reset(&mut self) { self.triggered = false; self.restart_pending = false; self.emitter_on = false; self.particles.clear(); self.started = false; }

    /// `toWorld`: flip, scale, the *clockwise* rotation Phaser's node transform uses, and the base-Y flip.
    fn to_world(&self, x: f64, y: f64, rot: f64, sx: f64, sy: f64, use_scale: bool) -> (f64, f64) {
        let lx = (if self.flip_x { -x } else { x }) * if use_scale { sx } else { 1.0 };
        let ly = (if self.flip_y { -y } else { y }) * if use_scale { sy } else { 1.0 };
        let (c, s) = (m::cos(rot), m::sin(rot));
        ((lx * c + ly * s) * 2.0, (-lx * s + ly * c) * -2.0)
    }

    fn init_particle(&self, p: &mut Particle, spawn_x: f64, spawn_y: f64, node_rot: f64, node_sx: f64, node_sy: f64) {
        let cfg = &self.cfg;
        let avg = (node_sx + node_sy) / 2.0;
        let (ox, oy) = self.to_world(rand(0.0, cfg.g("posVarX")), rand(0.0, cfg.g("posVarY")), node_rot, node_sx, node_sy, true);
        p.ox = spawn_x; p.oy = spawn_y;
        p.x = spawn_x + ox; p.y = spawn_y + oy;
        let ang = rand(cfg.g("angle"), cfg.g("angleVar")) * DEG;
        let (dx, dy) = self.to_world(m::cos(ang), m::sin(ang), node_rot, node_sx, node_sy, false);
        let len = { let l = m::hypot2(dx, dy); if l == 0.0 { 1.0 } else { l } };
        p.dir_x = dx / len; p.dir_y = dy / len;
        let mirrored = self.flip_x != self.flip_y;
        if cfg.g("emitterMode") == 1.0 {
            let scale = 2.0 * avg;
            p.radius0 = rand(cfg.g("startRad"), cfg.g("startRadVar")).max(0.0) * scale;
            p.radius1 = if cfg.g("radEqual") != 0.0 || cfg.g("endRad") == -1.0 { p.radius0 } else { rand(cfg.g("endRad"), cfg.g("endRadVar")).max(0.0) * scale };
            p.rad_angle = m::atan2(-p.dir_y, p.dir_x);
            p.rad_speed = rand(cfg.g("rotPerSec"), cfg.g("rotPerSecVar")) * DEG * if mirrored { -1.0 } else { 1.0 };
            p.vx = 0.0; p.vy = 0.0;
        } else {
            let speed = rand(cfg.g("speed"), cfg.g("speedVar")) * 2.0 * avg;
            p.vx = p.dir_x * speed; p.vy = p.dir_y * speed;
            p.accel_rad = rand(cfg.g("accelRad"), cfg.g("accelRadVar")) * 2.0 * avg;
            p.accel_tan = rand(cfg.g("accelTan"), cfg.g("accelTanVar")) * 2.0 * avg * if mirrored { -1.0 } else { 1.0 };
        }
        p.size0 = rand(cfg.g("startSize"), cfg.g("startSizeVar")).max(0.0);
        p.size1 = if cfg.g("sizeEqual") != 0.0 || cfg.g("endSize") == -1.0 { p.size0 } else { rand(cfg.g("endSize"), cfg.g("endSizeVar")).max(0.0) };
        p.spin0 = rand(cfg.g("startSpin"), cfg.g("startSpinVar"));
        p.spin1 = if cfg.g("spinEqual") != 0.0 { p.spin0 } else { rand(cfg.g("endSpin"), cfg.g("endSpinVar")) };
        p.dir_rotation = m::atan2(p.dir_y, p.dir_x);
        let obj_tint = if self.sprite_tint > 0 { self.sprite_tint } else { 0xffffff };
        let obj_col = [
            (((obj_tint >> 16) & 255) as f64) / 255.0,
            (((obj_tint >> 8) & 255) as f64) / 255.0,
            ((obj_tint & 255) as f64) / 255.0,
        ];
        let mut c0 = [cfg.g("startR"), cfg.g("startG"), cfg.g("startB"), cfg.g("startA")];
        let mut c1 = [cfg.g("endR"), cfg.g("endG"), cfg.g("endB"), cfg.g("endA")];
        let shared0 = prand() * 2.0 - 1.0;
        let shared1 = prand() * 2.0 - 1.0;
        let vars0 = [cfg.g("startRVar"), cfg.g("startGVar"), cfg.g("startBVar")];
        let vars1 = [cfg.g("endRVar"), cfg.g("endGVar"), cfg.g("endBVar")];
        for i in 0..3 {
            let sy0 = if cfg.g("startRGBSync") != 0.0 { shared0 } else { prand() * 2.0 - 1.0 };
            let sy1 = if cfg.g("endRGBSync") != 0.0 { shared1 } else { prand() * 2.0 - 1.0 };
            c0[i] = clamp01(c0[i] + vars0[i] * sy0);
            c1[i] = clamp01(c1[i] + vars1[i] * sy1);
        }
        c0[3] = clamp01(rand(cfg.g("startA"), cfg.g("startAVar")));
        c1[3] = clamp01(rand(cfg.g("endA"), cfg.g("endAVar")));
        if self.use_obj_color || self.uniform_obj_color {
            c0[0] = obj_col[0]; c0[1] = obj_col[1]; c0[2] = obj_col[2];
            c1[0] = obj_col[0]; c1[1] = obj_col[1]; c1[2] = obj_col[2];
        }
        p.color0 = c0; p.color1 = c1;
        p.fade_in = rand(cfg.g("fadeIn"), cfg.g("fadeInVar")).max(0.0);
        p.fade_out = rand(cfg.g("fadeOut"), cfg.g("fadeOutVar")).max(0.0);
        p.frame_width = self.frame_width;
        p.life_ms = (cfg.g("life").max(0.01) * 1000.0).max(10.0);
        p.elapsed_ms = 0.0;
        Particle::step(p, self, 0.0, (self.gravity_x, self.gravity_y, self.frame_width, self.opacity));
    }

}

impl Particle {
    fn step(p: &mut Particle, sys: &ParticleSystem, dt: f64, gravity: (f64, f64, f64, f64)) {
        let cfg = &sys.cfg;
        let t = p.life_t();
        if cfg.g("emitterMode") == 1.0 {
            p.rad_angle += p.rad_speed * dt;
            let r = p.radius0 + (p.radius1 - p.radius0) * t;
            p.x = p.ox - m::cos(p.rad_angle) * r;
            p.y = p.oy + m::sin(p.rad_angle) * r;
        } else if dt > 0.0 {
            let (mut rx, mut ry) = (p.x - p.ox, p.y - p.oy);
            let len = m::hypot2(rx, ry);
            if len > 0.0 { rx /= len; ry /= len; }
            p.vx += (rx * p.accel_rad + ry * p.accel_tan + gravity.0) * dt;
            p.vy += (ry * p.accel_rad - rx * p.accel_tan + gravity.1) * dt;
        }
        let size = p.size0 + (p.size1 - p.size0) * t;
        p.scale = size * 2.0 / gravity.2.max(1.0);
        let mut rot_deg = p.spin0 + (p.spin1 - p.spin0) * t;
        if cfg.g("rotIsDir") != 0.0 {
            let dir = if cfg.g("dynRot") != 0.0 && cfg.g("emitterMode") != 1.0 && (p.vx != 0.0 || p.vy != 0.0) {
                m::atan2(p.vy, p.vx)
            } else { p.dir_rotation };
            rot_deg = dir / DEG + if cfg.g("dynRot") != 0.0 { 0.0 } else { rot_deg - p.spin0 };
        }
        p.rotation = rot_deg * DEG;
        let mix = |a: f64, b: f64| crate::physics::js_round(255.0 * (a + (b - a) * t)).max(0.0).min(255.0) as i64;
        p.tint = (mix(p.color0[0], p.color1[0]) << 16) | (mix(p.color0[1], p.color1[1]) << 8) | mix(p.color0[2], p.color1[2]);
        let life_s = p.life_ms / 1000.0;
        let age = t * life_s;
        let mut alpha = p.color0[3] + (p.color1[3] - p.color0[3]) * t;
        if p.fade_in > 0.0 { alpha *= clamp01(age / p.fade_in); }
        if p.fade_out > 0.0 { alpha *= clamp01((life_s - age) / p.fade_out); }
        p.alpha = clamp01(alpha * gravity.3);
    }

}

#[derive(Clone, Debug, Default)]
pub struct ParticleState { pub systems: Vec<ParticleSystem>, pub pads: Vec<PadEmitter>, pub pads_built: bool }

#[derive(Clone, Debug, Default)]
pub struct PadPart { x: f64, y: f64, vx: f64, vy: f64, age: f64, life: f64 }

#[derive(Clone, Debug, Default)]
pub struct PadEmitter { pub sprite: usize, acc: f64, parts: Vec<PadPart> }

#[derive(Clone, Copy, Debug, Default)]
pub struct ParticleDraw {
    pub frame: i64, pub x: f64, pub y: f64, pub rot: f64, pub sx: f64, pub sy: f64,
    pub alpha: f64, pub tint: i64, pub additive: bool,
}

impl Game {
    pub fn reset_particles(&mut self) {
        for s in &mut self.trig.gen.particles.systems { s.reset(); }
        for p in &mut self.trig.gen.particles.pads { p.parts.clear(); p.acc = 0.0; }
        self.fx.particle_draws.clear();
    }

    pub fn register_particle_object(&mut self, si: usize, o: &LevelObject) {
        if self.fx.editor_mode { return; }
        let Some(cfg) = ParticleCfg::parse(o) else { return; };
        let s = ParticleSystem::new(si, o, cfg);
        self.trig.gen.particles.systems.push(s);
        self.fx.sprites[si].set_flag("_isEmitter", true);
    }

    pub fn activate_particles(&mut self, group: i64) {
        for s in &mut self.trig.gen.particles.systems {
            if self.fx.ids[s.sprite].contains(&group) { s.activate(); }
        }
    }

    pub fn update_particles(&mut self, dt_ms: f64, _delta_frames: f64) {
        self.fx.particle_draws.clear();
        let sys = self.trig.gen.particles.systems.clone();
        for mut s in sys {
            let sprite = &self.fx.sprites[s.sprite];
            let sx = sprite.num("_eeWorldX").unwrap_or(sprite.x);
            let sy = sprite.num("_eeBaseY").unwrap_or(sprite.y);
            let node_rot = sprite.rotation;
            let node_sx = sprite.scale_x.abs();
            let node_sy = sprite.scale_y.abs();
            let screen_x = sx + self.camera_x;
            let on = screen_x > -200.0 && screen_x < self.screen_width + 200.0;
            let active = on && (!s.animate_on_trigger || s.triggered) && sprite.visible && sprite.active;
            if s.restart_pending { s.particles.clear(); s.started = false; s.restart_pending = false; }
            let rate = if s.cfg.g("emission") > 0.0 { s.cfg.g("emission") } else { (s.cfg.g("maxParticles").max(1.0)) / s.cfg.g("life").max(0.01) };
            let freq = 1000.0 / rate.max(0.001);
            if active && !s.emitter_on && !(s.started && s.cfg.g("duration") > 0.0) {
                s.emitter_on = true; s.started = true;
                if s.quick_start {
                    let ff = (s.cfg.g("life") + s.cfg.g("lifeVar")).max(0.01) * 1000.0;
                    let mut left = ff;
                    while left > 0.0 {
                        let step = freq.min(left);
                        s.advance(step, (node_rot, node_sx, node_sy));
                        left -= step;
                    }
                }
            } else if !active && s.emitter_on { s.emitter_on = false; }
            s.advance(dt_ms, (node_rot, node_sx, node_sy));
            let (gx, gy) = if s.grouped { s.to_world(s.cfg.g("gravityX"), s.cfg.g("gravityY"), node_rot, node_sx, node_sy, true) }
                else { (s.cfg.g("gravityX") * 2.0, -s.cfg.g("gravityY") * 2.0) };
            s.gravity_x = gx; s.gravity_y = gy;
            s.opacity = clamp01(sprite.alpha);
            s.sprite_tint = sprite.tint.unwrap_or(16777215.0) as i64;
            let (spawn_x, spawn_y) = if s.grouped { (sx, sy) } else { (sprite.x, sprite.y) };
            let pmax = s.cfg.g("maxParticles") as i64;
            let mut pmax = pmax.max(1);
            if pmax > 4000 { pmax = 4000; }
            let additive = s.cfg.g("additive") != 0.0;
            let frame_i = s.cfg.g("texture") as i64;
            let gravity = (s.gravity_x, s.gravity_y, s.frame_width, s.opacity);
            let n = s.particles.len().min(pmax as usize);
            for pi in 0..n {
                let mut p = s.particles[pi].clone();
                Particle::step(&mut p, &s, dt_ms / 1000.0, gravity);
                let (px, py) = (spawn_x + p.x, spawn_y + p.y);
                self.fx.particle_draws.push(ParticleDraw {
                    frame: frame_i, x: px, y: py, rot: p.rotation,
                    sx: p.scale, sy: p.scale, alpha: p.alpha, tint: p.tint, additive,
                });
                s.particles[pi] = p;
            }
            if let Some(slot) = self.trig.gen.particles.systems.iter_mut().find(|x| x.sprite == s.sprite) { *slot = s; }
        }
        self.update_pad_emitters(dt_ms);
    }

    fn build_pads(&mut self) {
        if !self.trig.gen.particles.pads_built {
            self.trig.gen.particles.pads_built = true;
            self.trig.gen.particles.pads = self.fx.emitters.iter().copied().filter(|&si| self.fx.sprites[si].flag("_padEmitter")).map(|si| PadEmitter { sprite: si, ..Default::default() }).collect();
        }
    }

    pub fn pad_burst(&mut self, col_x: f64, col_y: f64, hx: f64, hy: f64) {
        if self.ldm { return; }
        self.build_pads();
        let mut best: Option<(usize, f64)> = None;
        for (k, pe) in self.trig.gen.particles.pads.iter().enumerate() {
            let s = &self.fx.sprites[pe.sprite];
            let (ex, ey) = (s.x - s.num("_padOx").unwrap_or(0.0), 460.0 - (s.y - s.num("_padOy").unwrap_or(0.0)));
            let d = (ex - col_x).abs() + (ey - col_y).abs();
            if d < 2.0 && best.map_or(true, |b| d < b.1) { best = Some((k, d)); }
        }
        let Some((k, _)) = best else { return; };
        let si = self.trig.gen.particles.pads[k].sprite;
        let s = &self.fx.sprites[si];
        let g = |k: &str| s.num(k).unwrap_or(0.0);
        let (lo, hi, w, vert) = (g("_padMinA"), g("_padMaxA"), g("_padW"), s.flag("_padVert"));
        let mut parts = Vec::with_capacity(24);
        for _ in 0..24 { parts.push(Self::pad_part(hx, hy, lo, hi, w, vert)); }
        self.trig.gen.particles.pads[k].parts.extend(parts);
    }

    fn pad_part(x: f64, y: f64, lo: f64, hi: f64, w: f64, vert: bool) -> PadPart {
        let off = -w / 2.0 + prand() * w;
        let (ox, oy) = if vert { (0.0, off) } else { (off, 0.0) };
        let life = 250.0 + prand() * 200.0;
        let a = (lo + prand() * (hi - lo)).to_radians();
        let sp = 180.0 + prand() * 40.0;
        PadPart { x: x + ox, y: y + oy, vx: a.cos() * sp, vy: a.sin() * sp, age: 0.0, life }
    }

    fn update_pad_emitters(&mut self, dt_ms: f64) {
        self.build_pads();
        if self.ldm { return; }
        const FREQ: f64 = 24.0;
        let dt = dt_ms / 1000.0;
        let mut pads = std::mem::take(&mut self.trig.gen.particles.pads);
        for pe in pads.iter_mut() {
            let s = &self.fx.sprites[pe.sprite];
            let g = |k: &str| s.num(k).unwrap_or(0.0);
            let (gx, gy) = (g("_padGx"), g("_padGy"));
            for p in pe.parts.iter_mut() {
                p.age += dt_ms;
                p.vx += gx * dt; p.vy += gy * dt;
                p.x += p.vx * dt; p.y += p.vy * dt;
            }
            pe.parts.retain(|p| p.age < p.life);
            if s.active {
                pe.acc += dt_ms;
                let (lo, hi, w, vert) = (g("_padMinA"), g("_padMaxA"), g("_padW"), s.flag("_padVert"));
                while pe.acc >= FREQ {
                    pe.acc -= FREQ;
                    pe.parts.push(Self::pad_part(s.x, s.y, lo, hi, w, vert));
                }
            } else { pe.acc = 0.0; }
            let col1 = g("_padCol1");
            let tint = if col1 > 0.0 { self.cm.get_hex(col1 as i64) as i64 } else { g("_padTint") as i64 };
            let alpha = s.alpha;
            for p in &pe.parts {
                let t = (p.age / p.life).min(1.0);
                let sc = 0.5 * (1.0 - t);
                self.fx.particle_draws.push(ParticleDraw { frame: -1, x: p.x, y: p.y, rot: 0.0, sx: sc, sy: sc, alpha: 0.85 * (1.0 - t) * alpha, tint, additive: true });
            }
        }
        self.trig.gen.particles.pads = pads;
    }
}

impl ParticleSystem {
    fn advance(&mut self, ms: f64, node: (f64, f64, f64)) {
        if !self.emitter_on || ms <= 0.0 { return; }
        let freq = 1000.0 / if self.cfg.g("emission") > 0.0 { self.cfg.g("emission") } else { self.cfg.g("maxParticles").max(1.0) / self.cfg.g("life").max(0.01) }.max(0.001);
        self.spawn_acc += ms;
        let (node_rot, node_sx, node_sy) = node;
        while self.spawn_acc >= freq {
            self.spawn_acc -= freq;
            let life = (self.cfg.g("life") + self.cfg.g("lifeVar") * (prand() * 2.0 - 1.0)).max(0.01) * 1000.0;
            let mut p = Particle {
                x: 0.0, y: 0.0, ox: 0.0, oy: 0.0, vx: 0.0, vy: 0.0, dir_x: 0.0, dir_y: 0.0, dir_rotation: 0.0,
                radius0: 0.0, radius1: 0.0, rad_angle: 0.0, rad_speed: 0.0, accel_rad: 0.0, accel_tan: 0.0,
                size0: 0.0, size1: 0.0, spin0: 0.0, spin1: 0.0, color0: [0.0; 4], color1: [0.0; 4],
                fade_in: 0.0, fade_out: 0.0, life_ms: life, elapsed_ms: 0.0,
                scale: 1.0, rotation: 0.0, tint: 0xffffff, alpha: 1.0, frame_width: self.frame_width,
            };
            self.init_particle(&mut p, 0.0, 0.0, node_rot, node_sx, node_sy);
            self.particles.push(p);
        }
        for p in self.particles.iter_mut() { p.elapsed_ms += ms; }
        self.particles.retain(|p| p.elapsed_ms < p.life_ms);
            }
}
