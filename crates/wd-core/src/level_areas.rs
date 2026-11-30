//! Port of `level-areas.js`: continuous area effects (3006-3010, 3011-3015, 3024) and enter
//! effects (3017-3021, 3023). All the per-object randomness is the exact `Math.sin` hash from JS.
use crate::fx::section_index;
use crate::game::Game;
use crate::jsmath as m;
use crate::level::LevelObject;
use crate::trigger_raw::{flag, num};
use crate::triggers::easing;
use std::collections::{BTreeMap, BTreeSet};

const T: f64 = 460.0;
pub const AREA_KEYS: [i64; 32] = [
    218, 219, 220, 221, 222, 223, 231, 232, 233, 234, 235, 236, 237, 238, 239, 240,
    242, 243, 248, 249, 252, 253, 263, 264, 265, 270, 271, 275, 282, 285, 286, 288,
];

#[derive(Clone, Debug)]
pub struct AreaParsed {
    pub id: i64, pub raw: LevelObject, pub groups: Vec<i64>, pub effect_id: i64,
}

impl AreaParsed {
    pub fn parse(o: &LevelObject, id: i64) -> AreaParsed {
        AreaParsed {
            id, raw: o.clone(),
            groups: crate::trigger_raw::groups_of(o),
            effect_id: crate::trigger_raw::int(o, 225, 0),
        }
    }
}

#[derive(Clone, Debug)]
pub struct AreaTween { pub from: f64, pub to: f64, pub elapsed: f64, pub duration: f64, pub easing_type: f64, pub easing_rate: f64 }

#[derive(Clone, Debug)]
pub struct AreaEffect {
    pub ty: i64, pub trig: usize, pub effect_id: i64, pub groups: Vec<i64>,
    pub target: i64, pub center: f64, pub mode: f64, pub inwards: bool, pub relative: bool,
    pub xy_mode: bool, pub channel: f64, pub main_only: bool, pub detail_only: bool,
    pub params: BTreeMap<i64, f64>, pub tweens: BTreeMap<i64, AreaTween>,
}

#[derive(Clone, Debug)]
pub struct EnterEffect {
    pub ty: i64, pub trig: usize, pub effect_id: i64, pub channel: f64, pub side: f64,
    pub xy_mode: bool, pub tint_channel: f64, pub main_only: bool, pub detail_only: bool,
    pub params: BTreeMap<i64, f64>,
}

#[derive(Clone, Copy, Debug, Default)]
struct State { dx: f64, dy: f64, rot: f64, sx: f64, sy: f64, alpha: Option<f64>, tint: Option<(f64, f64)> }

#[derive(Clone, Copy, Debug, Default)]
struct Base { rot: f64, sx: f64, sy: f64, alpha: f64, tint: f64 }

#[derive(Clone, Debug, Default)]
pub struct AreaState {
    pub effects: Vec<AreaEffect>, pub enter: Vec<EnterEffect>,
    pub touched_sprites: BTreeSet<usize>, pub touched_colliders: BTreeSet<usize>,
    pub enter_touched: BTreeSet<usize>,
    stamp: u64,
    sprite_list: Vec<usize>, collider_list: Vec<usize>,
    states: Vec<Option<State>>, stamps: Vec<u64>,
    col_states: Vec<Option<State>>, col_stamps: Vec<u64>,
    seen: Vec<u64>, col_seen: Vec<u64>, seen_stamp: u64,
    in_group: Vec<u64>, unsectioned: BTreeMap<i64, Vec<usize>>,
    bases: Vec<Option<Base>>, applied: Vec<bool>,
    enters: Vec<Option<Base>>, enter_applied: Vec<bool>,
    area_seed_x: Vec<f64>, area_seed_y: Vec<f64>,
    col_seed_x: Vec<f64>, col_seed_y: Vec<f64>,
    col_base_x: Vec<f64>, col_base_y: Vec<f64>, col_base_rot: Vec<f64>, col_applied: Vec<bool>,
}

fn object_random(sx: f64, sy: f64, slot: i64) -> f64 {
    let seed = ((sx * 7.0).round() as i64).wrapping_mul(73856093)
        ^ ((sy * 7.0).round() as i64).wrapping_mul(19349663)
        ^ (slot.wrapping_mul(83492791));
    let x = m::sin(seed as f64) * 43758.5453;
    (x - x.floor()) * 2.0 - 1.0
}

impl Game {
    pub fn reset_area(&mut self) {
        let touched_s = std::mem::take(&mut self.trig.gen.area.touched_sprites);
        for si in touched_s { self.restore_area_sprite(si); }
        let touched_c = std::mem::take(&mut self.trig.gen.area.touched_colliders);
        for ci in touched_c { self.restore_area_collider(ci); }
        let touched_e = std::mem::take(&mut self.trig.gen.area.enter_touched);
        for si in touched_e { self.restore_enter_sprite(si); }
        self.trig.gen.area = AreaState::default();
    }

    pub fn fire_area(&mut self, ti: usize) {
        let t = self.trig.l.generics[ti].clone();
        let a = t.area.clone();
        let raw = &a.raw;
        let id = a.id;
        let gnum = |k: i64| num(raw, k, 0.0);
        if (3006..=3010).contains(&id) {
            let mut params = BTreeMap::new();
            for &k in &AREA_KEYS { params.insert(k, gnum(k)); }
            if params[&263] == 0.0 { params.insert(263, 1.0); }
            if params[&264] == 0.0 { params.insert(264, 1.0); }
            let center = if gnum(538) != 0.0 { gnum(538) }
                else if flag(raw, 138) { -1.0 } else if flag(raw, 200) { -2.0 } else { gnum(71) };
            let effect = AreaEffect {
                ty: id - 3006, trig: ti, effect_id: a.effect_id, groups: a.groups.clone(),
                target: crate::trigger_raw::int(raw, 51, 0), center, mode: gnum(262),
                inwards: flag(raw, 276), relative: flag(raw, 287), xy_mode: flag(raw, 241),
                channel: gnum(260), main_only: flag(raw, 65), detail_only: flag(raw, 66),
                params, tweens: BTreeMap::new(),
            };
            self.trig.gen.area.effects.retain(|e| e.trig != ti && !(a.effect_id > 0 && e.effect_id == a.effect_id));
            self.trig.gen.area.effects.push(effect);
        } else if (3011..=3015).contains(&id) {
            let ty = id - 3011;
            let target = crate::trigger_raw::int(raw, 51, 0);
            let use_id = flag(raw, 355);
            let duration = gnum(10).max(0.0);
            let et = gnum(30);
            let er = if gnum(85) > 0.0 { gnum(85) } else { 2.0 };
            for e in self.trig.gen.area.effects.iter_mut() {
                if e.ty != ty { continue; }
                let matches = if use_id { e.effect_id == target } else { e.groups.contains(&target) };
                if !matches { continue; }
                for &k in &AREA_KEYS {
                    let Some(v) = raw.raw.get(&k.to_string()) else { continue };
                    let val = crate::js::parse_float(v).filter(|x| x.is_finite()).unwrap_or(-99.0);
                    if val == -99.0 { continue; }
                    if duration <= 0.0 {
                        e.params.insert(k, val); e.tweens.remove(&k);
                    } else {
                        let from = *e.params.get(&k).unwrap_or(&0.0);
                        e.tweens.insert(k, AreaTween { from, to: val, elapsed: 0.0, duration, easing_type: et, easing_rate: er });
                    }
                }
            }
        } else if (3017..=3021).contains(&id) {
            let mut params = BTreeMap::new();
            for &k in &AREA_KEYS { params.insert(k, gnum(k)); }
            let effect = EnterEffect {
                ty: id - 3017, trig: ti, effect_id: a.effect_id, channel: gnum(344), side: gnum(217),
                xy_mode: flag(raw, 241), tint_channel: gnum(260), main_only: flag(raw, 65),
                detail_only: flag(raw, 66), params,
            };
            self.trig.gen.area.enter.retain(|e| e.trig != ti && !(a.effect_id > 0 && e.effect_id == a.effect_id));
            self.trig.gen.area.enter.push(effect);
        } else if id == 3023 {
            let channel = gnum(344);
            let eid = a.effect_id;
            self.trig.gen.area.enter.retain(|e| if eid > 0 { e.effect_id != eid } else { e.channel != channel });
        } else if id == 3024 {
            let target = crate::trigger_raw::int(raw, 51, 0);
            let use_id = flag(raw, 355);
            self.trig.gen.area.effects.retain(|e| !(if use_id { e.effect_id == target } else { e.groups.contains(&target) }));
        }
    }

    fn area_center(&mut self, center: f64) -> Option<(f64, f64)> {
        if center == -1.0 || center == -2.0 {
            let y = if center == -2.0 && self.e.is_dual { self.p2.y } else { self.p.y };
            return Some((self.e.player_world_x, y));
        }
        if center > 0.0 {
            if let Some(&(x, y)) = self.trig.gen.camera_guides.get(&(center as i64)) { return Some((x, y)); }
            let (cx, cy) = self.group_center_pub(center as i64);
            if cx == 0.0 && cy == 0.0 { return None; }
            return Some((cx, T - cy));
        }
        None
    }

    fn area_value(&self, sx: f64, sy: f64, p: &BTreeMap<i64, f64>, e: &AreaEffect, center: (f64, f64)) -> f64 {
        let g = |k: i64| *p.get(&k).unwrap_or(&0.0);
        let d = if e.mode == 1.0 || e.mode == 2.0 {
            let along = if e.mode == 1.0 { sx - center.0 } else { sy - center.1 };
            let mut d = along + 2.0 * g(221) * object_random(sx, sy, 1);
            d *= if d >= 0.0 { g(263) } else { g(264) };
            d
        } else {
            let cx = center.0 + 2.0 * g(221) * object_random(sx, sy, 1);
            let cy = center.1 + 2.0 * g(253) * object_random(sx, sy, 2);
            m::hypot2(sx - cx, sy - cy)
        };
        let length = (2.0 * (g(222) + g(223) * object_random(sx, sy, 0))).trunc();
        let mut v = if length != 0.0 { d / length } else { 1.0 };
        let dead = g(282);
        if dead != 0.0 { v = (v - dead) / (1.0 - dead); }
        v = v.max(0.0).min(1.0);
        if e.inwards { 1.0 - v } else { v }
    }

    fn area_ease(p: &BTreeMap<i64, f64>, v: f64) -> f64 {
        let ty = *p.get(&242).unwrap_or(&0.0);
        if ty == 0.0 { return v; }
        let rate = { let r = *p.get(&243).unwrap_or(&0.0); if r > 0.0 { r } else { 2.0 } };
        easing(ty, rate, v)
    }

    fn ensure_area_arrays(&mut self) {
        let n = self.fx.sprites.len();
        let c = self.cols.len();
        let a = &mut self.trig.gen.area;
        a.states.resize_with(n, || None);
        a.stamps.resize(n, 0);
        a.bases.resize_with(n, || None);
        a.applied.resize(n, false);
        a.enters.resize_with(n, || None);
        a.enter_applied.resize(n, false);
        a.area_seed_x.resize(n, 0.0);
        a.area_seed_y.resize(n, 0.0);
        a.col_base_x.resize(c, 0.0);
        a.col_base_y.resize(c, 0.0);
        a.col_base_rot.resize(c, 0.0);
        a.col_applied.resize(c, false);
        a.col_seed_x.resize(c, 0.0);
        a.col_seed_y.resize(c, 0.0);
        a.col_states.resize_with(c, || None);
        a.col_stamps.resize(c, 0);
        a.seen.resize(n, 0);
        a.in_group.resize(n, 0);
        a.col_seen.resize(c, 0);
    }

    fn area_state(&mut self, si: usize, is_col: bool) -> State {
        self.ensure_area_arrays();
        let stamp = self.trig.gen.area.stamp;
        let a = &mut self.trig.gen.area;
        let (stamps, states) = if is_col { (&mut a.col_stamps, &mut a.col_states) } else { (&mut a.stamps, &mut a.states) };
        if stamps[si] != stamp {
            let s = states[si].get_or_insert_with(State::default);
            *s = State::default();
            stamps[si] = stamp;
            if is_col { a.collider_list.push(si); }
            else { a.sprite_list.push(si); }
        }
        let (_, states) = if is_col { (&a.col_stamps, &a.col_states) } else { (&a.stamps, &a.states) };
        states[si].unwrap_or_default()
    }

    fn restore_area_sprite(&mut self, si: usize) {
        self.ensure_area_arrays();
        if !self.trig.gen.area.applied[si] { return; }
        self.trig.gen.area.applied[si] = false;
        if let Some(b) = self.trig.gen.area.bases[si] {
            let s = &mut self.fx.sprites[si];
            s.rotation = b.rot;
            s.scale_x = b.sx; s.scale_y = b.sy;
            s.alpha = b.alpha;
            s.tint = if b.tint >= 0.0 { Some(b.tint) } else { None };
            if !s.flag("_beastManaged") {
                s.x = s.num("_eeWorldX").unwrap_or(s.x);
                s.y = s.num("_eeBaseY").unwrap_or(s.y);
            }
        }
        self.trig.gen.area.bases[si] = None;
        if !self.fx.alpha_pending.contains(&si) { self.fx.alpha_pending.push(si); }
        if !self.fx.color_pending.contains(&si) { self.fx.color_pending.push(si); }
    }

    fn restore_enter_sprite(&mut self, si: usize) {
        self.ensure_area_arrays();
        if !self.trig.gen.area.enter_applied[si] { return; }
        self.trig.gen.area.enter_applied[si] = false;
        if let Some(b) = self.trig.gen.area.enters[si] {
            let op = self.group_opacity_for_sprite(si);
            let s = &mut self.fx.sprites[si];
            if !s.flag("_beastManaged") {
                s.x = s.num("_eeWorldX").unwrap_or(s.x);
                s.y = s.num("_eeBaseY").unwrap_or(s.y);
            }
            s.rotation = b.rot; s.scale_x = b.sx; s.scale_y = b.sy;
            s.tint = if b.tint >= 0.0 { Some(b.tint) } else { None };
            s.set_alpha(op);
        }
        self.trig.gen.area.enters[si] = None;
    }

    fn restore_area_collider(&mut self, ci: usize) {
        self.ensure_area_arrays();
        if !self.trig.gen.area.col_applied[ci] { return; }
        self.trig.gen.area.col_applied[ci] = false;
        self.cols[ci].x = self.trig.gen.area.col_base_x[ci];
        self.cols[ci].y = self.trig.gen.area.col_base_y[ci];
        self.cols[ci].rotation_degrees = self.trig.gen.area.col_base_rot[ci];
        self.refresh_collision_section(ci);
    }

    pub fn apply_custom_enter_effects(&mut self, camera_x: f64) {
        if self.trig.gen.area.enter.is_empty() {
            let touched = std::mem::take(&mut self.trig.gen.area.enter_touched);
            for si in touched { self.restore_enter_sprite(si); }
            return;
        }
        self.ensure_area_arrays();
        let zoom = if self.trig.gen.zoom == 0.0 || self.trig.gen.zoom.is_nan() { 1.0 } else { self.trig.gen.zoom };
        let half = self.screen_width / 2.0 / zoom;
        let cx = camera_x + self.screen_width / 2.0;
        let (left, right) = (cx - half, cx + half);
        let mut max_len = 0.0f64;
        let mut by_ch: BTreeMap<i64, Vec<EnterEffect>> = BTreeMap::new();
        for e in &self.trig.gen.area.enter {
            let k = e.channel as i64;
            by_ch.entry(k).or_default().push(e.clone());
            let p = &e.params;
            let g = |k: i64| *p.get(&k).unwrap_or(&0.0);
            max_len = max_len.max((2.0 * (g(222) + g(223).abs())).abs() + (2.0 * (g(220) + g(221).abs())).abs());
        }
        let pad = self.trig.gen.view_pad;
        let edge_limit = max_len.max(140.0 + pad);
        let min_sec = ((left - pad) / 400.0).floor().max(0.0) as u64;
        let max_sec = ((right + pad) / 400.0).floor().min(self.fx.sections_len.saturating_sub(1) as f64) as u64;
        let mut seen = BTreeSet::new();
        for sec in min_sec..=max_sec {
            let list = self.fx.sections.get(&sec).cloned().unwrap_or_default();
            for si in list {
                if !self.fx.sprites[si].active { continue; }
                let x = self.fx.sprites[si].num("_eeWorldX").unwrap_or(self.fx.sprites[si].x);
                if !(x - left <= edge_limit || right - x <= edge_limit) { continue; }
                let ch = self.fx.sprites[si].num("_eeEnterChannel").unwrap_or(0.0) as i64;
                let Some(sides) = by_ch.get(&ch) else { continue };
                if !x.is_finite() { continue; }
                let right_side = x > cx;
                let side_effects: Vec<&EnterEffect> = sides.iter().filter(|e| if right_side { e.side == 0.0 || e.side == 1.0 } else { e.side == 0.0 || e.side == 2.0 }).collect();
                if side_effects.is_empty() { continue; }
                if self.trig.gen.area.area_seed_x[si] == 0.0 {
                    self.trig.gen.area.area_seed_x[si] = x;
                    self.trig.gen.area.area_seed_y[si] = self.fx.sprites[si].num("_eeBaseY").unwrap_or(self.fx.sprites[si].y);
                }
                let (sx, sy) = (self.trig.gen.area.area_seed_x[si], self.trig.gen.area.area_seed_y[si]);
                let (mut dx, mut dy, mut rot, mut sx_, mut sy_, mut alpha) = (0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
                let mut tint: Option<(f64, f64)> = None;
                let mut any = false;
                for e in side_effects {
                    let p = &e.params;
                    let g = |k: i64| *p.get(&k).unwrap_or(&0.0);
                    let sign = if right_side { -1.0 } else { 1.0 };
                    let edge = if right_side { right } else { left };
                    let length = (2.0 * (g(222) + g(223) * object_random(sx, sy, 0))).trunc();
                    let mut v = if length != 0.0 { sign * ((x - (edge + 2.0 * g(220))) + 2.0 * g(221) * object_random(sx, sy, 1)) / length } else { 1.0 };
                    let dead = g(282);
                    if dead != 0.0 { v = (v - dead) / (1.0 - dead); }
                    if v >= 1.0 { continue; }
                    v = v.max(0.0); any = true;
                    let ee = Self::area_ease(p, v);
                    match e.ty {
                        0 => if e.xy_mode {
                            dx += sign * 2.0 * (g(237) + object_random(sx, sy, 3) * g(238)) * (1.0 - ee);
                            dy += sign * 2.0 * (g(239) + object_random(sx, sy, 4) * g(240)) * (1.0 - ee);
                        } else {
                            let dist = 2.0 * (g(218) + g(219) * object_random(sx, sy, 5)) * (1.0 - ee);
                            let ang = (g(231) + object_random(sx, sy, 6) * g(232) - 90.0) * std::f64::consts::PI / 180.0;
                            dx += m::cos(ang) * dist; dy += m::sin(ang) * dist;
                        },
                        1 => rot += (g(270) + object_random(sx, sy, 7) * g(271)) * (1.0 - ee),
                        2 => {
                            sx_ *= (1.0 - ee) * (g(233) + object_random(sx, sy, 8) * g(234) - 1.0) + 1.0;
                            sy_ *= (1.0 - ee) * (g(235) + object_random(sx, sy, 9) * g(236) - 1.0) + 1.0;
                        },
                        3 => alpha *= ee,
                        4 => {
                            if e.detail_only && !self.fx.sprites[si].flag("_eeIsDetail") { continue; }
                            if e.main_only && self.fx.sprites[si].flag("_eeIsDetail") { continue; }
                            tint = Some((e.tint_channel, (1.0 - g(265)) + g(265) * v));
                        },
                        _ => {}
                    }
                }
                seen.insert(si);
                if !self.trig.gen.area.enter_applied[si] {
                    self.trig.gen.area.enter_applied[si] = true;
                    let s = &self.fx.sprites[si];
                    self.trig.gen.area.enters[si] = Some(Base { rot: s.rotation, sx: s.scale_x, sy: s.scale_y, alpha: s.alpha, tint: s.tint_top_left() });
                    self.trig.gen.area.enter_touched.insert(si);
                }
                let base = self.trig.gen.area.enters[si].unwrap_or_default();
                let go = self.group_opacity_for_sprite(si);
                let s = &mut self.fx.sprites[si];
                if !s.flag("_beastManaged") {
                    s.x = x + dx;
                    s.y = s.num("_eeBaseY").unwrap_or(s.y) - dy;
                }
                s.rotation = base.rot + rot * std::f64::consts::PI / 180.0;
                s.scale_x = base.sx * sx_; s.scale_y = base.sy * sy_;
                s.set_alpha(if any { go * alpha } else { go });
                if let Some((ch, keep)) = tint {
                    let color = self.cm.get_color(ch as i64);
                    let k = keep.max(0.0).min(1.0);
                    let mix = |c: f64, b: f64| crate::physics::js_round(c + (b - c) * k) as i64;
                    s.tint = Some(((mix(color.r, ((base.tint as i64 >> 16) & 255) as f64) << 16) | (mix(color.g, ((base.tint as i64 >> 8) & 255) as f64) << 8) | mix(color.b, (base.tint as i64 & 255) as f64)) as f64);
                } else if base.tint >= 0.0 { s.tint = Some(base.tint); }
            }
        }
        let touched: Vec<usize> = self.trig.gen.area.enter_touched.iter().copied().collect();
        for si in touched { if !seen.contains(&si) { self.restore_enter_sprite(si); self.trig.gen.area.enter_touched.remove(&si); } }
    }

    pub fn update_area(&mut self, dt: f64) {
        if self.trig.gen.area.effects.is_empty() {
            if !self.trig.gen.area.touched_sprites.is_empty() || !self.trig.gen.area.touched_colliders.is_empty() { self.reset_area(); }
            return;
        }
        for e in self.trig.gen.area.effects.iter_mut() {
            let keys: Vec<i64> = e.tweens.keys().copied().collect();
            for k in keys {
                let mut tw = e.tweens.remove(&k).unwrap();
                tw.elapsed += dt;
                let progress = (tw.elapsed / tw.duration).min(1.0);
                e.params.insert(k, tw.from + (tw.to - tw.from) * easing(tw.easing_type, tw.easing_rate, progress));
                if progress < 1.0 { e.tweens.insert(k, tw); }
            }
        }
        self.ensure_area_arrays();
        let stamp = self.trig.gen.area.stamp.wrapping_add(1);
        self.trig.gen.area.stamp = stamp;
        self.trig.gen.area.sprite_list.clear();
        self.trig.gen.area.collider_list.clear();
        let cam_x = self.camera_x;
        let view_w = self.screen_width / self.trig.gen.zoom.max(1.0) + self.trig.gen.view_pad * 2.0;
        let effects = self.trig.gen.area.effects.clone();
        for e in &effects {
            if e.target == 0 { continue; }
            let Some(center) = self.area_center(e.center) else { continue };
            let p = &e.params;
            let g = |k: i64| *p.get(&k).unwrap_or(&0.0);
            let reach = 2.0 * (g(218).abs() + g(219).abs() + g(237).abs() + g(238).abs() + g(239).abs() + g(240).abs()) + 240.0;
            let (min_x, max_x) = (cam_x - reach, cam_x + view_w + reach);
            let sprites = self.fx.group_sprites.remove(&e.target).unwrap_or_default();
            let colliders = self.trig.group_cols.remove(&e.target).unwrap_or_default();
            self.trig.gen.area.seen_stamp += 1;
            let seen_stamp = self.trig.gen.area.seen_stamp;
            let lo_sec = section_index(min_x);
            let hi_sec = section_index(max_x);
            let in_range: usize = self.fx.sections.range(lo_sec..=hi_sec).map(|(_, l)| l.len()).sum();
            let cand: Vec<usize> = if sprites.len() > 64 && in_range < sprites.len() {
                for &si in &sprites { self.trig.gen.area.in_group[si] = seen_stamp; }
                if !self.trig.gen.area.unsectioned.contains_key(&e.target) {
                    let un: Vec<usize> = sprites.iter().copied().filter(|&si| self.fx.sprites[si].num("_eeSectionIndex").is_none()).collect();
                    self.trig.gen.area.unsectioned.insert(e.target, un);
                }
                let mut c = self.trig.gen.area.unsectioned[&e.target].clone();
                for (_, l) in self.fx.sections.range(lo_sec..=hi_sec) { c.extend(l.iter().copied().filter(|&si| self.trig.gen.area.in_group[si] == seen_stamp)); }
                c
            } else { sprites.clone() };
            for &si in &cand {
                if self.trig.gen.area.seen[si] == seen_stamp { continue; }
                self.trig.gen.area.seen[si] = seen_stamp;
                if !self.fx.sprites[si].active { continue; }
                let bx = self.fx.sprites[si].num("_eeWorldX").unwrap_or(self.fx.sprites[si].x);
                if bx < min_x || bx > max_x { continue; }
                let by = self.fx.sprites[si].num("_eeBaseY").unwrap_or(self.fx.sprites[si].y);
                let sx = bx; let sy = T - by;
                if self.trig.gen.area.area_seed_x[si] == 0.0 {
                    self.trig.gen.area.area_seed_x[si] = sx;
                    self.trig.gen.area.area_seed_y[si] = sy;
                }
                let (rsx, rsy) = (self.trig.gen.area.area_seed_x[si], self.trig.gen.area.area_seed_y[si]);
                let v = self.area_value(rsx, rsy, p, e, center);
                if e.ty == 3 {
                    let mut st = self.area_state(si, false);
                    st.alpha = Some(g(286) + v * (g(275) - g(286)));
                    self.trig.gen.area.states[si] = Some(st);
                    continue;
                }
                if v >= 1.0 { continue; }
                if e.ty == 4 {
                    if self.fx.sprites[si].flag("_eeIsDetail") && e.main_only { continue; }
                    if !self.fx.sprites[si].flag("_eeIsDetail") && e.detail_only { continue; }
                    let mut st = self.area_state(si, false);
                    st.tint = Some(((1.0 - v) * { let z = g(265); if z != 0.0 { z } else { 1.0 } }, e.channel));
                    self.trig.gen.area.states[si] = Some(st);
                    continue;
                }
                let ee = Self::area_ease(p, v);
                let mut st = self.area_state(si, false);
                match e.ty {
                    0 => if e.xy_mode {
                        st.dx += 2.0 * (g(237) + object_random(rsx, rsy, 3) * g(238)) * (1.0 - ee);
                        st.dy += 2.0 * (g(239) + object_random(rsx, rsy, 4) * g(240)) * (1.0 - ee);
                    } else {
                        let mut dist = 2.0 * (g(218) + g(219) * object_random(rsx, rsy, 5));
                        if dist == 0.0 { continue; }
                        let (dir_x, dir_y) = if e.relative {
                            let (rx, ry) = (sx - center.0, sy - center.1);
                            let len = m::hypot2(rx, ry);
                            let cap = g(288).max(0.0) * 2.0;
                            if len < cap { dist *= len / cap; }
                            if len <= 0.0 { continue; }
                            (rx / len, ry / len)
                        } else {
                            let ang = (g(231) + object_random(rsx, rsy, 6) * g(232) - 90.0) * std::f64::consts::PI / 180.0;
                            (m::cos(ang), m::sin(ang))
                        };
                        st.dx += dir_x * dist * (1.0 - ee);
                        st.dy += dir_y * dist * (1.0 - ee);
                    },
                    1 => st.rot += (g(270) + object_random(rsx, rsy, 7) * g(271)) * (1.0 - ee),
                    2 => {
                        st.sx += (g(233) + object_random(rsx, rsy, 8) * g(234) - 1.0) * (1.0 - ee);
                        st.sy += (g(235) + object_random(rsx, rsy, 9) * g(236) - 1.0) * (1.0 - ee);
                    },
                    _ => {}
                }
                self.trig.gen.area.states[si] = Some(st);
            }
            for &ci in &colliders {
                if self.trig.gen.area.col_seen[ci] == seen_stamp { continue; }
                self.trig.gen.area.col_seen[ci] = seen_stamp;
                let cbx = if self.trig.gen.area.col_applied[ci] { self.trig.gen.area.col_base_x[ci] } else { self.cols[ci].x };
                if cbx < min_x || cbx > max_x { continue; }
                if !self.trig.gen.area.col_applied[ci] {
                    self.trig.gen.area.col_base_x[ci] = self.cols[ci].x;
                    self.trig.gen.area.col_base_y[ci] = self.cols[ci].y;
                }
                let (sx, sy) = (self.trig.gen.area.col_base_x[ci], self.trig.gen.area.col_base_y[ci]);
                if self.trig.gen.area.col_seed_x[ci] == 0.0 {
                    self.trig.gen.area.col_seed_x[ci] = sx;
                    self.trig.gen.area.col_seed_y[ci] = sy;
                }
                let (rsx, rsy) = (self.trig.gen.area.col_seed_x[ci], self.trig.gen.area.col_seed_y[ci]);
                let v = self.area_value(rsx, rsy, p, e, center);
                if e.ty == 3 {
                    let mut st = self.area_state(ci, true);
                    st.alpha = Some(g(286) + v * (g(275) - g(286)));
                    self.trig.gen.area.col_states[ci] = Some(st);
                    continue;
                }
                if v >= 1.0 { continue; }
                if e.ty == 4 { continue; }
                let ee = Self::area_ease(p, v);
                let mut st = self.area_state(ci, true);
                match e.ty {
                    0 => if e.xy_mode {
                        st.dx += 2.0 * (g(237) + object_random(rsx, rsy, 3) * g(238)) * (1.0 - ee);
                        st.dy += 2.0 * (g(239) + object_random(rsx, rsy, 4) * g(240)) * (1.0 - ee);
                    } else {
                        let mut dist = 2.0 * (g(218) + g(219) * object_random(rsx, rsy, 5));
                        if dist == 0.0 { continue; }
                        let (dir_x, dir_y) = if e.relative {
                            let (rx, ry) = (sx - center.0, sy - center.1);
                            let len = m::hypot2(rx, ry);
                            let cap = g(288).max(0.0) * 2.0;
                            if len < cap { dist *= len / cap; }
                            if len <= 0.0 { continue; }
                            (rx / len, ry / len)
                        } else {
                            let ang = (g(231) + object_random(rsx, rsy, 6) * g(232) - 90.0) * std::f64::consts::PI / 180.0;
                            (m::cos(ang), m::sin(ang))
                        };
                        st.dx += dir_x * dist * (1.0 - ee);
                        st.dy += dir_y * dist * (1.0 - ee);
                    },
                    1 => st.rot += (g(270) + object_random(rsx, rsy, 7) * g(271)) * (1.0 - ee),
                    2 => {
                        st.sx += (g(233) + object_random(rsx, rsy, 8) * g(234) - 1.0) * (1.0 - ee);
                        st.sy += (g(235) + object_random(rsx, rsy, 9) * g(236) - 1.0) * (1.0 - ee);
                    },
                    _ => {}
                }
                self.trig.gen.area.col_states[ci] = Some(st);
            }
            if !sprites.is_empty() { self.fx.group_sprites.insert(e.target, sprites); }
            if !colliders.is_empty() { self.trig.group_cols.insert(e.target, colliders); }
        }
        let touched: Vec<usize> = self.trig.gen.area.touched_sprites.iter().copied().collect();
        for si in touched { if self.trig.gen.area.stamps[si] != stamp { self.restore_area_sprite(si); self.trig.gen.area.touched_sprites.remove(&si); } }
        let list = self.trig.gen.area.sprite_list.clone();
        for si in list {
            let st = self.trig.gen.area.states[si].unwrap_or_default();
            if !self.trig.gen.area.applied[si] {
                self.trig.gen.area.applied[si] = true;
                let s = &self.fx.sprites[si];
                self.trig.gen.area.bases[si] = Some(Base { rot: s.rotation, sx: s.scale_x, sy: s.scale_y, alpha: s.alpha, tint: s.tint_top_left() });
                self.trig.gen.area.touched_sprites.insert(si);
            }
            let base = self.trig.gen.area.bases[si].unwrap_or_default();
            let s = &mut self.fx.sprites[si];
            if !s.flag("_beastManaged") {
                s.x = s.num("_eeWorldX").unwrap_or(s.x) + st.dx;
                s.y = s.num("_eeBaseY").unwrap_or(s.y) - st.dy;
            }
            s.rotation = base.rot + st.rot * std::f64::consts::PI / 180.0;
            if st.sx != 0.0 || st.sy != 0.0 {
                s.scale_x = base.sx + st.sx * (if base.sx != 0.0 { base.sx.signum() } else { 1.0 });
                s.scale_y = base.sy + st.sy * (if base.sy != 0.0 { base.sy.signum() } else { 1.0 });
            }
            if let Some(a) = st.alpha { s.alpha = a.max(0.0).min(1.0); }
            if let Some((ch, amount)) = st.tint {
                let color = self.cm.get_color(ch as i64);
                let t = amount.max(0.0).min(1.0);
                let mix = |c: f64, b: f64| crate::physics::js_round(c + (b - c) * t) as i64;
                s.tint = Some(((mix(((base.tint as i64 >> 16) & 255) as f64, color.r) << 16) | (mix(((base.tint as i64 >> 8) & 255) as f64, color.g) << 8) | mix((base.tint as i64 & 255) as f64, color.b)) as f64);
            }
        }
        let touched: Vec<usize> = self.trig.gen.area.touched_colliders.iter().copied().collect();
        for ci in touched { if self.trig.gen.area.col_stamps[ci] != stamp { self.restore_area_collider(ci); self.trig.gen.area.touched_colliders.remove(&ci); } }
        let list = self.trig.gen.area.collider_list.clone();
        for ci in list {
            let st = self.trig.gen.area.col_states[ci].unwrap_or_default();
            if !self.trig.gen.area.col_applied[ci] {
                self.trig.gen.area.col_applied[ci] = true;
                self.trig.gen.area.col_base_rot[ci] = self.cols[ci].rotation_degrees;
                self.trig.gen.area.touched_colliders.insert(ci);
            }
            self.cols[ci].x = self.trig.gen.area.col_base_x[ci] + st.dx;
            self.cols[ci].y = self.trig.gen.area.col_base_y[ci] + st.dy;
            self.cols[ci].rotation_degrees = self.trig.gen.area.col_base_rot[ci] - st.rot;
            self.refresh_collision_section(ci);
        }
    }

    fn group_cols(&self) -> &BTreeMap<i64, Vec<usize>> { &self.trig.group_cols }
}
