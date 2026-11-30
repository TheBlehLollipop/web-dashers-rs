//! Port of `level-advanced.js`: advanced follow (3016/3660/3661) and keyframe animation (3032/3033).
//!
//! The JS version patches `LevelObject.prototype`; here the parsing produces plain records stored on
//! `Gen` and the per-frame work is driven from `Game::update_generic`. All group writes land in the
//! same `Triggers::{offsets, rotations, rotations, gen.group_scales, gen.has_group_scales}` maps the
//! other trigger modules use, so `_applyGroupTransforms` sees them the same way.
use crate::game::Game;
use crate::jsmath as m;
use crate::level::LevelObject;
use crate::trigger_raw::{flag, groups_of, int, num};
use crate::triggers::{easing, or0};
use std::collections::{BTreeMap, BTreeSet};

const TICK: f64 = 1.0 / 240.0;
const T: f64 = 460.0;

pub const ADV_FOLLOW_KEYS: [i64; 47] = [
    292, 293, 298, 299, 300, 301, 308, 309, 316, 317, 318, 319, 320, 321, 322, 323, 324, 325, 326, 327, 328, 329, 330, 331,
    332, 333, 334, 335, 340, 357, 358, 359, 360, 361, 362, 363, 364, 558, 559, 561, 562, 563, 564, 566, 567, 568, 569,
];

#[derive(Clone, Debug)]
pub struct Keyframe {
    pub x: f64, pub y: f64, pub groups: Vec<i64>, pub anim: i64, pub index: i64,
    pub ref_only: bool, pub close_loop: bool, pub curve: bool, pub time_mode: i64,
    pub duration: f64, pub easing: i64, pub rate: f64, pub target: i64, pub spawn_group: i64,
    pub spawn_delay: f64, pub rotation: f64, pub direction: i64, pub revolutions: f64,
    pub scale_x: f64, pub scale_y: f64,
}

impl Keyframe {
    pub fn parse(o: &LevelObject) -> Keyframe {
        let scale = { let v = num(o, 32, 1.0); if v != 0.0 { v } else { 1.0 } };
        let mut spawn_delay = num(o, 557, 0.0);
        let legacy = num(o, 63, 0.0);
        if legacy != 0.0 { spawn_delay = legacy; }
        let rate = num(o, 85, 0.0);
        Keyframe {
            x: o.x * 2.0, y: o.y * 2.0, groups: groups_of(o), anim: int(o, 373, 0),
            index: int(o, 374, 0), ref_only: flag(o, 375), close_loop: flag(o, 376),
            curve: flag(o, 378), time_mode: int(o, 379, 0), duration: num(o, 10, 0.0),
            easing: int(o, 30, 0), rate: if rate > 0.0 { rate } else { 2.0 },
            target: int(o, 51, 0), spawn_group: int(o, 71, 0), spawn_delay,
            rotation: num(o, 6, 0.0), direction: int(o, 536, 0), revolutions: num(o, 537, 0.0),
            scale_x: num(o, 128, 1.0) * scale, scale_y: num(o, 129, 1.0) * scale,
        }
    }
}

#[derive(Clone, Debug)]
pub struct AdvFollowParsed {
    pub follow_target: i64,
    pub p: BTreeMap<i64, f64>,
    pub x_only: bool, pub y_only: bool, pub steer_low_on: bool, pub steer_high_on: bool,
    pub target_dir: bool, pub rotate_dir: bool, pub start_speed_ref: i64, pub start_dir_ref: i64,
    pub start_mode: i64, pub control_id: i64, pub use_control_id: bool, pub follow_id: i64, pub mode: i64,
}

impl AdvFollowParsed {
    pub fn parse(o: &LevelObject, id: i64) -> AdvFollowParsed {
        let follow_target = if flag(o, 138) { -1 } else if flag(o, 200) { -2 } else if flag(o, 201) { -3 } else { int(o, 71, 0) };
        AdvFollowParsed {
            follow_target, p: ADV_FOLLOW_KEYS.iter().map(|&k| (k, num(o, k, 0.0))).collect(),
            x_only: flag(o, 306), y_only: flag(o, 307), steer_low_on: flag(o, 337),
            steer_high_on: flag(o, 338), target_dir: flag(o, 305), rotate_dir: flag(o, 339),
            start_speed_ref: int(o, 560, 0), start_dir_ref: int(o, 565, 0), start_mode: int(o, 572, 0),
            control_id: int(o, 534, 0), use_control_id: flag(o, 535), follow_id: id, mode: int(o, 367, 0),
        }
    }
    fn p(&self, k: i64) -> f64 { *self.p.get(&k).unwrap_or(&0.0) }
}

#[derive(Clone, Debug)]
pub struct KeyTriggerParsed {
    pub anim_group: i64, pub time_mod: f64, pub pos_x_mod: f64, pub pos_y_mod: f64,
    pub rot_mod: f64, pub scale_x_mod: f64, pub scale_y_mod: f64,
}

impl KeyTriggerParsed {
    pub fn parse(o: &LevelObject) -> KeyTriggerParsed {
        let px = num(o, 521, 0.0);
        let sx = num(o, 523, 0.0);
        KeyTriggerParsed {
            anim_group: int(o, 76, 0), time_mod: num(o, 520, 0.0), pos_x_mod: px,
            pos_y_mod: { let v = num(o, 545, 0.0); if v != 0.0 { v } else { px } },
            rot_mod: num(o, 522, 0.0), scale_x_mod: sx,
            scale_y_mod: { let v = num(o, 546, 0.0); if v != 0.0 { v } else { sx } },
        }
    }
}

#[derive(Clone, Debug)]
pub struct Follow {
    pub trig: usize, pub follow_target: i64, pub vx: f64, pub vy: f64, pub dir_x: f64, pub dir_y: f64,
    pub angle: f64, pub steer_smooth: f64, pub rot: f64, pub started: bool,
    pub start_speed: f64, pub start_dir: f64, pub steer: f64, pub steer_low: f64, pub steer_high: f64,
    pub speed_low: f64, pub speed_high: f64, pub break_force: f64, pub break_angle: f64,
    pub break_steer: f64, pub break_limit: f64, pub delay: f64, pub max_speed: f64, pub max_range: f64,
    pub accel: f64, pub friction: f64, pub near_accel: f64, pub near_dist: f64, pub near_friction: f64, pub easing: f64,
}

#[derive(Clone, Debug)]
struct Entry { k: usize, x: f64, y: f64, dur: f64, is_ref: bool, rot: f64, sx: f64, sy: f64 }

#[derive(Clone, Debug)]
struct Spline { xs: Vec<f64>, h: Vec<f64>, ys: Vec<f64>, m: Vec<f64> }

impl Spline {
    fn new(xs: Vec<f64>, ys: Vec<f64>) -> Spline {
        let n = xs.len();
        let mut h = Vec::with_capacity(n.saturating_sub(1));
        for i in 0..n.saturating_sub(1) { h.push(xs[i + 1] - xs[i]); }
        let mut mm = vec![0.0; n];
        if n > 2 {
            let (mut a, mut b, mut c, mut r) = (vec![0.0; n], vec![1.0; n], vec![0.0; n], vec![0.0; n]);
            for i in 1..n - 1 {
                a[i] = h[i - 1] / 6.0;
                b[i] = (h[i - 1] + h[i]) / 3.0;
                c[i] = h[i] / 6.0;
                r[i] = (ys[i + 1] - ys[i]) / h[i] - (ys[i] - ys[i - 1]) / h[i - 1];
            }
            for i in 1..n {
                let w = a[i] / b[i - 1];
                b[i] -= w * c[i - 1];
                r[i] -= w * r[i - 1];
            }
            mm[n - 1] = r[n - 1] / b[n - 1];
            for i in (0..n - 1).rev() { mm[i] = (r[i] - c[i] * mm[i + 1]) / b[i]; }
        }
        Spline { xs, h, ys, m: mm }
    }
    fn at(&self, x: f64) -> f64 {
        let n = self.xs.len();
        let mut i = 0;
        while i < n - 2 && x > self.xs[i + 1] { i += 1; }
        let hi = self.h[i];
        let t1 = self.xs[i + 1] - x;
        let t0 = x - self.xs[i];
        (self.m[i] * t1 * t1 * t1 + self.m[i + 1] * t0 * t0 * t0) / (6.0 * hi)
            + (self.ys[i] / hi - self.m[i] * hi / 6.0) * t1
            + (self.ys[i + 1] / hi - self.m[i + 1] * hi / 6.0) * t0
    }
}

#[derive(Clone, Debug)]
pub struct Run {
    pts: Vec<Entry>, times: Vec<f64>, total: f64, main_anim: usize,
    spline_x: Option<Spline>, spline_y: Option<Spline>,
}

#[derive(Clone, Debug)]
pub struct KeyAnim {
    pub uid: u64, pub trig: usize, pub anim_id: i64, pub target: i64,
    pub runs: Vec<Run>, pub run: usize, pub elapsed: f64,
    pub last_x: f64, pub last_y: f64, pub last_rot: f64, pub last_sx: f64, pub last_sy: f64,
}

#[derive(Clone, Debug, Default)]
pub struct AdvState {
    pub follows: Vec<Follow>,
    pub acc: f64,
    pub history: Vec<(f64, f64, f64)>,
    pub anims: Vec<KeyAnim>,
    pub spawns: Vec<(i64, f64)>,
    pub next_uid: u64,
}

fn wrap_pi(mut a: f64) -> f64 {
    while a > std::f64::consts::PI { a -= std::f64::consts::PI * 2.0; }
    while a < -std::f64::consts::PI { a += std::f64::consts::PI * 2.0; }
    a
}
fn clamp01(v: f64) -> f64 { v.max(0.0).min(1.0) }

impl Game {
    pub fn reset_advanced(&mut self) { self.trig.gen.adv = AdvState::default(); }

    /// `_advGroupRef` (strict=false): a unique-position parent sprite's live position, else the group centre.
    pub fn adv_group_ref(&mut self, group: i64, strict: bool) -> Option<(f64, f64)> {
        if !(group > 0) { return None; }
        let list = self.fx.group_sprites.get(&group).cloned().unwrap_or_default();
        let mut seen = BTreeSet::new();
        let sprites: Vec<usize> = list.into_iter().filter(|&si| {
            self.fx.sprites[si].active && seen.insert(si)
        }).collect();
        if sprites.is_empty() { return None; }
        for &si in &sprites {
            let parent = self.fx.sprites[si].flag("_eeParentGroupMember");
            if parent && self.fx.ids[si].contains(&group) { return Some(self.adv_sprite_pos(si)); }
        }
        if strict {
            let first = sprites[0];
            let (ix, iy) = {
                let s = &self.fx.sprites[first];
                (s.num("_eeInitialWorldX").unwrap_or(0.0), s.num("_eeInitialBaseY").unwrap_or(0.0))
            };
            let same = sprites.iter().all(|&si| {
                let s = &self.fx.sprites[si];
                s.num("_eeInitialWorldX").unwrap_or(0.0) == ix && s.num("_eeInitialBaseY").unwrap_or(0.0) == iy
            });
            return if same { Some(self.adv_sprite_pos(first)) } else { None };
        }
        let (cx, cy) = self.group_center_pub(group);
        Some((cx, T - cy))
    }

    fn adv_sprite_pos(&self, si: usize) -> (f64, f64) {
        let s = &self.fx.sprites[si];
        let off = self.group_offset_sum_pub(&self.fx.ids[si]);
        let ix = s.num("_eeInitialWorldX").or_else(|| s.num("_eeWorldX")).unwrap_or(s.x);
        let iy = s.num("_eeInitialBaseY").or_else(|| s.num("_eeBaseY")).unwrap_or(s.y);
        (ix + off.0, T - (iy + off.1))
    }

    fn adv_target_pos(&mut self, follow: &Follow) -> Option<(f64, f64)> {
        match follow.follow_target {
            -1 | -2 => {
                let ticks = (follow.delay / TICK).round() as i64;
                if ticks > 0 && !self.trig.gen.adv.history.is_empty() {
                    let h = self.trig.gen.adv.history[self.trig.gen.adv.history.len().saturating_sub(1 + ticks as usize).max(0)];
                    return if follow.follow_target == -1 { Some((h.0, h.1)) } else { Some((h.0, h.2)) };
                }
                let y = if follow.follow_target == -1 { self.p.y } else { self.p2.y };
                Some((self.e.player_world_x, y))
            }
            -3 => Some((self.camera_x + self.screen_width / 2.0 / self.trig.gen.zoom.max(1.0), self.camera_y + 320.0 - 180.0)),
            g if g > 0 => self.adv_group_ref(g, true),
            _ => None,
        }
    }

    fn follow_speed_val(&mut self, dir_deg: f64, speed: f64, ref1: i64, ref2: i64, obj: Option<(f64, f64)>) -> (f64, f64) {
        let mut ang = (90.0 - dir_deg) * std::f64::consts::PI / 180.0;
        let rp = if ref1 > 0 { self.adv_group_ref(ref1, true) } else { None }
            .or_else(|| if ref2 > 0 { self.adv_group_ref(ref2, true) } else { None });
        if let (Some(r), Some(o)) = (rp, obj) {
            let (vx, vy) = (o.0 - r.0, o.1 - r.1);
            if vx != 0.0 || vy != 0.0 { ang += m::atan2(vy, vx) + std::f64::consts::PI / 2.0; }
        }
        (speed * m::cos(ang), speed * m::sin(ang))
    }

    pub fn fire_advanced(&mut self, ti: usize) {
        let k = self.trig.l.generics[ti].kind;
        if k != crate::generic::K::AdvFollow { self.start_keyframe_anim(ti); return; }
        let id = self.trig.l.generics[ti].object_id;
        if id == 3660 { self.edit_advanced_follow(ti); return; }
        if id == 3661 { self.retarget_advanced_follow(ti); return; }
        let target = self.trig.l.generics[ti].target;
        if !(target > 0) { return; }
        let a = &self.trig.l.generics[ti].adv;
        let rand = || m::random() * 2.0 - 1.0;
        let r = |key: i64| a.p(key);
        let f = Follow {
            trig: ti, follow_target: a.follow_target, vx: 0.0, vy: 0.0, dir_x: 0.0, dir_y: 0.0,
            angle: 0.0, steer_smooth: 0.0, rot: 0.0, started: false,
            start_speed: r(300) + r(301) * rand(), start_dir: r(563) + r(564) * rand(),
            steer: r(316) + r(317) * rand(), steer_low: r(318) + r(319) * rand(), steer_high: r(320) + r(321) * rand(),
            speed_low: r(322) + r(323) * rand(), speed_high: r(324) + r(325) * rand(),
            break_force: r(326) + r(327) * rand(), break_angle: r(328) + r(329) * rand(),
            break_steer: r(330) + r(331) * rand(), break_limit: r(332) + r(333) * rand(),
            delay: (r(292) + r(293) * rand()).max(0.0), max_speed: r(298) + r(299) * rand(),
            max_range: r(308) + r(309) * rand(), accel: r(334) + r(335) * rand(),
            friction: r(558) + r(559) * rand(), near_accel: r(357) + r(358) * rand(),
            near_dist: r(359) + r(360) * rand(), near_friction: r(561) + r(562) * rand(),
            easing: r(361) + r(362) * rand(),
        };
        self.trig.gen.adv.follows.retain(|x| x.trig != ti);
        self.trig.gen.adv.follows.push(f);
    }

    fn match_follows(trig: &crate::generic::Gen, adv: &AdvFollowParsed, target: i64) -> bool {
        if adv.use_control_id { adv.control_id == target }
        else if adv.follow_id == 3661 { trig.b.groups.contains(&target) }
        else { trig.target == target }
    }

    fn edit_advanced_follow(&mut self, ti: usize) {
        let t = self.trig.l.generics[ti].clone();
        let adv = t.adv.clone();
        let target = t.target;
        let rand = || m::random() * 2.0 - 1.0;
        let matched: Vec<usize> = (0..self.trig.gen.adv.follows.len()).filter(|&i| {
            let f = &self.trig.gen.adv.follows[i];
            let ft = &self.trig.l.generics[f.trig];
            Self::match_follows(ft, &ft.adv, target)
        }).collect();
        for i in matched {
            let (ftrig, mut f) = (self.trig.gen.adv.follows[i].trig, self.trig.gen.adv.follows[i].clone());
            f.vx *= adv.p(566) + adv.p(567) * rand();
            f.vy *= adv.p(568) + adv.p(569) * rand();
            let speed = adv.p(300) + adv.p(301) * rand();
            if speed != 0.0 {
                let ft = self.trig.l.generics[ftrig].clone();
                let obj = self.adv_group_ref(ft.target, false);
                let (ax, ay) = self.follow_speed_val(adv.p(563) + adv.p(564) * rand(), speed, adv.start_speed_ref, adv.start_dir_ref, obj);
                if !adv.x_only { f.vy += ay; }
                if !adv.y_only { f.vx += ax; }
            }
            self.trig.gen.adv.follows[i] = f;
        }
    }

    fn retarget_advanced_follow(&mut self, ti: usize) {
        let t = self.trig.l.generics[ti].clone();
        if t.adv.follow_target == 0 { return; }
        let target = t.target;
        let ftarget = t.adv.follow_target;
        for f in self.trig.gen.adv.follows.iter_mut() {
            let ft = &self.trig.l.generics[f.trig];
            if Self::match_follows(ft, &ft.adv, target) { f.follow_target = ftarget; }
        }
    }

    fn step_advanced_follow(&mut self, fi: usize, dirty: &mut BTreeSet<i64>) {
        let f = self.trig.gen.adv.follows[fi].clone();
        let trig = self.trig.l.generics[f.trig].clone();
        let adv = trig.adv.clone();
        let target = match self.adv_target_pos(&f) { Some(v) => v, None => return };
        let rf = match self.adv_group_ref(trig.target, false) { Some(v) => v, None => return };
        let (mut dx, mut dy) = ((target.0 - rf.0) / 2.0, (target.1 - rf.1) / 2.0);
        if dx == 0.0 && dy == 0.0 { return; }
        let dist = m::hypot2(dx, dy);
        if adv.x_only { dy = 0.0; } else if adv.y_only { dx = 0.0; }
        if f.max_range != 0.0 && dist > f.max_range { return; }
        let mut f = f;
        if !f.started {
            f.started = true;
            if f.start_speed != 0.0 {
                let sv = self.follow_speed_val(f.start_dir, f.start_speed, adv.start_speed_ref, adv.start_dir_ref, Some(rf));
                if adv.start_mode == 2 { f.vx += sv.0; f.vy += sv.1; } else { f.vx = sv.0; f.vy = sv.1; }
            }
        }
        let len = m::hypot2(dx, dy);
        let len = if len == 0.0 { 1.0 } else { len };
        let (ux, uy) = (dx / len, dy / len);
        let accel_base = f.accel * 0.01;
        if adv.mode == 2 {
            if f.dir_x == 0.0 && f.dir_y == 0.0 { f.dir_x = ux; f.dir_y = uy; }
            let speed = m::hypot2(f.vx, f.vy);
            let mut steer = f.steer;
            if adv.steer_low_on && speed <= f.speed_low { steer = f.steer_low; }
            else if adv.steer_high_on && speed >= f.speed_high { steer = f.steer_high; }
            let mut diff = m::atan2(uy, ux) - m::atan2(f.dir_y, f.dir_x);
            diff = wrap_pi(diff);
            let brake = f.break_force * 0.01;
            let brake_angle = f.break_angle * std::f64::consts::PI / 180.0;
            if brake > 0.0 && speed > f.break_limit && diff.abs() > brake_angle { steer = f.break_steer; }
            f.steer_smooth += (steer * 0.01 - f.steer_smooth) / 10.0;
            let s = f.steer_smooth;
            let turn = if diff >= 0.0 { diff.min(s) } else { diff.max(-s) };
            if turn != 0.0 {
                let (c, sn) = (m::cos(turn), m::sin(turn));
                let (vx, vy) = (f.vx, f.vy);
                if !adv.y_only { f.vx = vx * c - vy * sn; }
                if !adv.x_only { f.vy = vx * sn + vy * c; }
                let da = m::atan2(f.dir_y, f.dir_x) + turn;
                f.dir_x = m::cos(da); f.dir_y = m::sin(da);
            }
            if brake > 0.0 && brake_angle < (diff - turn).abs() {
                let (bx, by) = ((brake * f.dir_x).abs(), (brake * f.dir_y).abs());
                if !adv.x_only { f.vy -= or0(f.vy).max(-by).min(by); }
                if !adv.y_only { f.vx -= or0(f.vx).max(-bx).min(bx); }
            }
            let ax = if adv.target_dir { ux } else { f.dir_x };
            let ay = if adv.target_dir { uy } else { f.dir_y };
            if !adv.x_only { f.vy += accel_base * ay; }
            if !adv.y_only { f.vx += accel_base * ax; }
        } else {
            if adv.mode == 1 {
                let mut accel = accel_base;
                let mut friction = f.friction * 0.01;
                if f.near_dist > 0.0 && dist < f.near_dist {
                    let q = 1.0 - dist / f.near_dist;
                    accel += (f.near_accel * 0.01 - accel) * q;
                    friction += (f.near_friction * 0.01 - friction) * q;
                }
                if friction != 0.0 {
                    if !adv.x_only { f.vy -= f.vy * friction; }
                    if !adv.y_only { f.vx -= f.vx * friction; }
                }
                if !adv.y_only { f.vx += ux * accel; }
                if !adv.x_only { f.vy += uy * accel; }
            } else {
                let div = f.easing.max(1.0);
                if !adv.y_only { f.vx = dx / div; }
                if !adv.x_only { f.vy = dy / div; }
            }
            if dist >= adv.p(364) { f.angle = m::atan2(f.vy, f.vx); }
            let cur = m::atan2(f.dir_y, f.dir_x);
            let d = wrap_pi(f.angle - cur);
            let na = cur + d / adv.p(363).max(1.0);
            f.dir_x = m::cos(na); f.dir_y = m::sin(na);
        }
        if f.max_speed > 0.0 {
            if adv.x_only {
                if f.vx.abs() > f.max_speed { f.vx = f.vx.signum() * f.max_speed; }
            } else if adv.y_only {
                if f.vy.abs() > f.max_speed { f.vy = f.vy.signum() * f.max_speed; }
            } else {
                let sp = m::hypot2(f.vx, f.vy);
                if sp > f.max_speed { f.vx *= f.max_speed / sp; f.vy *= f.max_speed / sp; }
            }
        }
        if adv.rotate_dir {
            let mut delta = (m::atan2(f.dir_y, f.dir_x) * -57.29578 + 90.0 + adv.p(340)) - f.rot;
            while delta > 180.0 { delta -= 360.0; }
            while delta < -180.0 { delta += 360.0; }
            let step = delta * 0.25;
            if step != 0.0 {
                f.rot += step;
                let rd = self.trig.rotations.entry(trig.target).or_insert_with(|| crate::triggers::RotData {
                    total_rad: 0.0, center: trig.target, lock_rotation: false,
                });
                rd.total_rad += step * std::f64::consts::PI / 180.0;
                if rd.center == 0 { rd.center = trig.target; }
                dirty.insert(trig.target);
            }
        }
        let (mx, my) = (if adv.y_only { 0.0 } else { f.vx }, if adv.x_only { 0.0 } else { f.vy });
        if mx == 0.0 && my == 0.0 { return; }
        let off = self.trig.offsets.entry(trig.target).or_insert((0.0, 0.0));
        off.0 += mx * 2.0; off.1 -= my * 2.0;
        dirty.insert(trig.target);
        self.trig.gen.adv.follows[fi] = f;
    }

    fn start_keyframe_anim(&mut self, ti: usize) {
        let t = self.trig.l.generics[ti].clone();
        let kt = t.key.clone();
        let frames = self.trig.gen.keyframes.clone();
        if frames.is_empty() || !(kt.anim_group > 0) { return; }
        let mut anim_ids = BTreeSet::new();
        for k in &frames { if k.groups.contains(&kt.anim_group) { anim_ids.insert(k.anim); } }
        for anim_id in anim_ids {
            let mut list: Vec<usize> = frames.iter().enumerate().filter(|(_, k)| k.anim == anim_id).map(|(i, _)| i).collect();
            list.sort_by_key(|&i| frames[i].index as i64);
            if list.is_empty() { continue; }
            let target = if t.target > 0 { t.target } else { frames[list[0]].target };
            if !(target > 0) { continue; }
            let n = list.len();
            let base = list[0];
            let time_mod = kt.time_mod.max(0.0001);
            let mut entries: Vec<Entry> = list.iter().enumerate().map(|(i, &k)| {
                let f = &frames[k];
                Entry {
                    k, x: frames[base].x + kt.pos_x_mod * (f.x - frames[base].x),
                    y: frames[base].y + kt.pos_y_mod * (f.y - frames[base].y),
                    dur: time_mod * f.duration,
                    is_ref: f.ref_only && i > 0 && (f.close_loop || i < n - 1),
                    rot: 0.0, sx: 1.0, sy: 1.0,
                }
            }).collect();
            if frames[list[n - 1]].close_loop {
                entries.push(Entry { k: base, x: frames[base].x, y: frames[base].y, dur: time_mod * frames[base].duration, is_ref: false, rot: 0.0, sx: 1.0, sy: 1.0 });
            }
            let mut abs_rot = frames[base].rotation;
            for e in 0..entries.len() {
                let k = &frames[entries[e].k];
                if e > 0 {
                    let mut d = k.rotation - frames[entries[e - 1].k].rotation;
                    if d > 180.0 || (d > 0.0 && k.direction == 2) { d -= 360.0; }
                    else if d < -180.0 || (d < 0.0 && k.direction == 1) { d += 360.0; }
                    abs_rot += d + k.revolutions * 360.0;
                }
                entries[e].rot = kt.rot_mod * (abs_rot - frames[base].rotation);
                let bsc = frames[base].scale_x;
                entries[e].sx = 1.0 + kt.scale_x_mod * ((if bsc != 0.0 { k.scale_x / bsc } else { 1.0 }) - 1.0);
                let bsy = frames[base].scale_y;
                entries[e].sy = 1.0 + kt.scale_y_mod * ((if bsy != 0.0 { k.scale_y / bsy } else { 1.0 }) - 1.0);
            }
            let mut runs = Vec::new();
            let mut i = 0;
            while i + 1 < entries.len() {
                let mut j = i + 1;
                while j < entries.len() - 1 && entries[j].is_ref { j += 1; }
                let pts: Vec<Entry> = entries[i..=j].to_vec();
                let segs = pts.len() - 1;
                let durs: Vec<f64> = if frames[pts[0].k].time_mode == 1 {
                    vec![pts[0].dur / segs as f64; segs]
                } else if frames[pts[0].k].time_mode == 2 {
                    let lens: Vec<f64> = (0..segs).map(|s| m::hypot2(pts[s + 1].x - pts[s].x, pts[s + 1].y - pts[s].y)).collect();
                    let total: f64 = lens.iter().sum();
                    if total > 0.0 { lens.iter().map(|l| pts[0].dur * l / total).collect() } else { vec![pts[0].dur / segs as f64; segs] }
                } else { pts.iter().take(segs).map(|p| p.dur).collect() };
                let mut times = vec![0.0];
                for d in durs { let last = *times.last().unwrap(); times.push(last + d.max(0.00001)); }
                let total = *times.last().unwrap();
                let (sx, sy) = if frames[pts[0].k].curve && pts.len() > 2 {
                    (Some(Spline::new(times.clone(), pts.iter().map(|p| p.x).collect())),
                     Some(Spline::new(times.clone(), pts.iter().map(|p| p.y).collect())))
                } else { (None, None) };
                runs.push(Run { pts, times, total, main_anim: 0, spline_x: sx, spline_y: sy });
                i = j;
            }
            if runs.is_empty() { continue; }
            self.trig.gen.adv.anims.retain(|a| !(a.anim_id == anim_id && a.target == target));
            self.trig.gen.adv.next_uid += 1;
            let uid = self.trig.gen.adv.next_uid;
            self.trig.gen.adv.anims.push(KeyAnim {
                uid, trig: ti, anim_id, target, runs, run: 0, elapsed: 0.0,
                last_x: frames[base].x, last_y: frames[base].y, last_rot: 0.0, last_sx: 1.0, last_sy: 1.0,
            });
        }
    }

    fn run_pos(run: &Run, t: f64) -> (f64, f64) {
        if let (Some(sx), Some(sy)) = (&run.spline_x, &run.spline_y) { return (sx.at(t), sy.at(t)); }
        let mut s = 0usize;
        while s + 2 < run.times.len() && t > run.times[s + 1] { s += 1; }
        let span = run.times[s + 1] - run.times[s];
        let f = if span > 0.0 { clamp01((t - run.times[s]) / span) } else { 1.0 };
        (run.pts[s].x + (run.pts[s + 1].x - run.pts[s].x) * f,
         run.pts[s].y + (run.pts[s + 1].y - run.pts[s].y) * f)
    }

    fn run_transform(run: &Run, t: f64) -> (f64, f64, f64) {
        let mut s = 0usize;
        while s + 2 < run.times.len() && t > run.times[s + 1] { s += 1; }
        let span = run.times[s + 1] - run.times[s];
        let f = if span > 0.0 { clamp01((t - run.times[s]) / span) } else { 1.0 };
        let a = &run.pts[s]; let b = &run.pts[s + 1];
        (a.rot + (b.rot - a.rot) * f, a.sx + (b.sx - a.sx) * f, a.sy + (b.sy - a.sy) * f)
    }

    fn spawn_keyframe(&mut self, ki: usize) {
        let k = self.trig.gen.keyframes[ki].clone();
        if !(k.spawn_group > 0) { return; }
        if k.spawn_delay > 0.0 { self.trig.gen.adv.spawns.push((k.spawn_group, k.spawn_delay)); }
        else { self.spawn_group_now(k.spawn_group); }
    }

    fn step_keyframe_anims(&mut self, dt: f64, dirty: &mut BTreeSet<i64>) {
        let snapshot = self.trig.gen.adv.anims.clone();
        for a in (0..snapshot.len()).rev() {
            let mut anim = snapshot[a].clone();
            anim.elapsed += dt;
            let mut run_i = anim.run;
            let pos; let tf;
            loop {
                let run = &anim.runs[run_i];
                if anim.elapsed < run.total {
                    let k = &self.trig.gen.keyframes[run.pts[run.main_anim].k];
                    let lin = if run.total > 0.0 { anim.elapsed / run.total } else { 1.0 };
                    let eased = if k.easing != 0 { easing(k.easing as f64, k.rate, lin) } else { lin };
                    pos = Self::run_pos(run, eased * run.total);
                    tf = Self::run_transform(run, eased * run.total);
                    break;
                }
                anim.elapsed -= run.total;
                for p in run.pts.iter().skip(1) { self.spawn_keyframe(p.k); }
                run_i += 1;
                if run_i >= anim.runs.len() {
                    let end = run.pts.last().unwrap();
                    pos = (end.x, end.y); tf = (end.rot, end.sx, end.sy);
                    let uid = anim.uid;
                    self.trig.gen.adv.anims.retain(|x| x.uid != uid);
                    break;
                }
            }
            anim.run = run_i;
            let (ddx, ddy) = (pos.0 - anim.last_x, pos.1 - anim.last_y);
            anim.last_x = pos.0; anim.last_y = pos.1;
            let trig = self.trig.l.generics[anim.trig].clone();
            let pivot = if trig.center > 0 { trig.center } else { anim.target };
            if tf.0 != anim.last_rot {
                let rd = self.trig.rotations.entry(anim.target).or_insert_with(|| crate::triggers::RotData {
                    total_rad: 0.0, center: pivot, lock_rotation: false,
                });
                rd.total_rad += (tf.0 - anim.last_rot) * std::f64::consts::PI / 180.0;
                rd.center = pivot;
                anim.last_rot = tf.0;
                dirty.insert(anim.target);
            }
            if (tf.1 != anim.last_sx || tf.2 != anim.last_sy) && anim.last_sx != 0.0 && anim.last_sy != 0.0 {
                self.trig.gen.has_group_scales = true;
                let sc = self.trig.gen.group_scales.entry(anim.target).or_insert_with(|| crate::generic::GroupScale { sx: 1.0, sy: 1.0, center: pivot, only_move: false });
                sc.sx *= tf.1 / anim.last_sx;
                sc.sy *= tf.2 / anim.last_sy;
                sc.center = pivot;
                anim.last_sx = tf.1; anim.last_sy = tf.2;
                dirty.insert(anim.target);
            }
            if ddx != 0.0 || ddy != 0.0 {
                let off = self.trig.offsets.entry(anim.target).or_insert((0.0, 0.0));
                off.0 += ddx; off.1 -= ddy;
                dirty.insert(anim.target);
            }
            if let Some(slot) = self.trig.gen.adv.anims.iter_mut().find(|x| x.uid == anim.uid) { *slot = anim; }
        }
    }

    pub fn update_advanced(&mut self, dt: f64) {
        let mut dirty = BTreeSet::new();
        if !self.trig.gen.adv.spawns.is_empty() {
            let mut due = Vec::new();
            self.trig.gen.adv.spawns.retain_mut(|(g, t)| { *t -= dt; if *t <= 0.0 { due.push(*g); false } else { true } });
            for g in due { self.spawn_group_now(g); }
        }
        if !self.trig.gen.adv.anims.is_empty() { self.step_keyframe_anims(dt, &mut dirty); }
        if !self.trig.gen.adv.follows.is_empty() {
            self.trig.gen.adv.acc += dt;
            let mut ticks = (self.trig.gen.adv.acc / TICK + 1e-6).floor() as i64;
            self.trig.gen.adv.acc -= ticks as f64 * TICK;
            if ticks > 60 { ticks = 60; }
            for _ in 0..ticks {
                self.trig.gen.adv.history.push((self.e.player_world_x, self.p.y, self.p2.y));
                if self.trig.gen.adv.history.len() > 2400 { let n = self.trig.gen.adv.history.len() - 2400; self.trig.gen.adv.history.drain(..n); }
                for fi in 0..self.trig.gen.adv.follows.len() { if fi < self.trig.gen.adv.follows.len() { self.step_advanced_follow(fi, &mut dirty); } }
            }
        }
        if !dirty.is_empty() { let d: Vec<i64> = dirty.into_iter().collect(); self.apply_group_transforms_pub(&d); }
    }

    pub fn stop_advanced(&mut self, group: i64) {
        self.trig.gen.adv.follows.retain(|f| {
            let t = &self.trig.l.generics[f.trig];
            t.target != group && !t.b.groups.contains(&group)
        });
        self.trig.gen.adv.anims.retain(|a| {
            let t = &self.trig.l.generics[a.trig];
            a.target != group && t.target != group && !t.b.groups.contains(&group)
        });
    }
}
