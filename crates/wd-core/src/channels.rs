//! Trigger channels (`level-channels.js`): once a level uses them, the x-ordered triggers run from per-channel lists.

use std::collections::BTreeMap;
use crate::game::Game;
use crate::generic::K;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ex { Color, Enter, Move, Spawn, Alpha, Rotate, Stop, FollowY, Follow, Toggle, Anim, Shake, Vis, OnDeath, Touch, Pickup, Count, Instant, Collision, Pulse, Generic }

#[derive(Clone, Debug)]
pub struct ChEntry { pub ex: Ex, pub i: usize, pub x: f64, pub y: f64 }

#[derive(Clone, Debug, Default)]
pub struct Channels {
    pub lists: Option<BTreeMap<i64, Vec<ChEntry>>>,
    pub active: i64,
    pub idx: BTreeMap<i64, usize>,
    pub reversed: BTreeMap<i64, bool>,
}

impl Channels {
    pub fn reset(&mut self) { self.active = 0; self.idx.clear(); self.reversed.clear(); }
}

fn sort_key(dir: Option<i64>, x: f64, y: f64) -> f64 {
    match dir {
        Some(1) => (y / 2.0).trunc(),
        Some(3) => -(x / 2.0).trunc(),
        Some(2) => -(y / 2.0).trunc(),
        _ => (x / 2.0).trunc(),
    }
}

impl Game {
    /// `_setupTriggerChannels`
    pub fn setup_trigger_channels(&mut self) {
        self.trig.chans = Channels::default();
        let l = &mut self.trig.l;
        let mut rotates: Vec<usize> = (0..l.generics.len()).filter(|&i| l.generics[i].kind == K::RotateGameplay && l.generics[i].change_channel).collect();
        macro_rules! any_ch { ($($f:ident),*) => { false $(|| l.$f.iter().any(|t| t.b.channel != 0))* }; }
        let used = !rotates.is_empty() || any_ch!(colors, enter_effects, moves, spawns, alphas, rotates, stops, follow_ys, follows, toggles, animations, shakes, player_vis, on_deaths, touches, pickups, counts, instant_counts, collisions, pulses, generics);
        if !used { return; }
        for g in l.generics.iter_mut() {
            if g.kind == K::RotateGameplay && !g.real_touch && !g.b.spawn_triggered { g.touch = false; }
        }
        rotates.sort_by(|&a, &b| l.generics[a].x.partial_cmp(&l.generics[b].x).unwrap_or(std::cmp::Ordering::Equal));
        let mut dirs: BTreeMap<i64, i64> = BTreeMap::new();
        for &r in &rotates { dirs.entry(l.generics[r].target_channel).or_insert(l.generics[r].rg_move); }
        let mut lists: BTreeMap<i64, Vec<(ChEntry, i64, i64)>> = BTreeMap::new();
        macro_rules! take {
            ($f:ident, $ex:expr, |$t:ident| $touch:expr, |$u:ident| $y:expr) => {
                for (i, $t) in l.$f.iter_mut().enumerate() {
                    if $t.b.spawn_triggered || $touch { continue; }
                    $t.b.ch = true;
                    let $u = &*$t;
                    lists.entry($t.b.channel).or_default().push((ChEntry { ex: $ex, i, x: $t.x, y: $y }, $t.b.ord, $t.b.uid));
                }
            };
        }
        take!(colors, Ex::Color, |t| t.touch, |u| u.y);
        take!(enter_effects, Ex::Enter, |t| false, |u| { let _ = u; 0.0 });
        take!(moves, Ex::Move, |t| t.touch, |u| u.y);
        take!(spawns, Ex::Spawn, |t| t.touch, |u| u.y);
        take!(alphas, Ex::Alpha, |t| t.touch, |u| u.y);
        take!(rotates, Ex::Rotate, |t| false, |u| { let _ = u; 0.0 });
        take!(stops, Ex::Stop, |t| t.touch, |u| u.y);
        take!(follow_ys, Ex::FollowY, |t| t.touch, |u| u.y);
        take!(follows, Ex::Follow, |t| t.touch, |u| u.y);
        take!(toggles, Ex::Toggle, |t| t.touch, |u| u.y);
        take!(animations, Ex::Anim, |t| t.touch, |u| u.y);
        take!(shakes, Ex::Shake, |t| t.touch, |u| u.y);
        take!(player_vis, Ex::Vis, |t| t.touch, |u| u.y);
        take!(on_deaths, Ex::OnDeath, |t| t.touch, |u| u.y);
        take!(touches, Ex::Touch, |t| t.touch, |u| u.y);
        take!(pickups, Ex::Pickup, |t| t.touch, |u| u.y);
        take!(counts, Ex::Count, |t| t.touch, |u| u.y);
        take!(instant_counts, Ex::Instant, |t| t.touch, |u| u.y);
        take!(collisions, Ex::Collision, |t| t.touch, |u| u.y);
        take!(pulses, Ex::Pulse, |t| false, |u| { let _ = u; 0.0 });
        take!(generics, Ex::Generic, |t| t.touch || t.passive, |u| u.y);
        let mut out = BTreeMap::new();
        for (ch, mut v) in lists {
            let d = dirs.get(&ch).copied();
            v.sort_by(|a, b| {
                let ka = (a.1 as f64, sort_key(d, a.0.x, a.0.y), a.2 as f64);
                let kb = (b.1 as f64, sort_key(d, b.0.x, b.0.y), b.2 as f64);
                ka.partial_cmp(&kb).unwrap_or(std::cmp::Ordering::Equal)
            });
            out.insert(ch, v.into_iter().map(|e| e.0).collect::<Vec<_>>());
        }
        let gens = &self.trig.l.generics;
        self.trig.gen.order.retain(|&i| !gens[i].b.ch);
        self.trig.gen.sorted = false;
        self.trig.chans.lists = Some(out);
    }

    /// `setActiveTriggerChannel`
    pub fn set_active_trigger_channel(&mut self, ch: i64, reversed: bool) {
        if self.trig.chans.lists.is_none() { return; }
        self.trig.chans.active = ch;
        self.trig.chans.reversed.insert(ch, reversed);
    }

    fn base_dead(&self, e: &ChEntry) -> bool {
        let l = &self.trig.l;
        let b = match e.ex {
            Ex::Color => &l.colors[e.i].b, Ex::Enter => &l.enter_effects[e.i].b, Ex::Move => &l.moves[e.i].b, Ex::Spawn => &l.spawns[e.i].b,
            Ex::Alpha => &l.alphas[e.i].b, Ex::Rotate => &l.rotates[e.i].b, Ex::Stop => &l.stops[e.i].b, Ex::FollowY => &l.follow_ys[e.i].b,
            Ex::Follow => &l.follows[e.i].b, Ex::Toggle => &l.toggles[e.i].b, Ex::Anim => &l.animations[e.i].b, Ex::Shake => &l.shakes[e.i].b,
            Ex::Vis => &l.player_vis[e.i].b, Ex::OnDeath => &l.on_deaths[e.i].b, Ex::Touch => &l.touches[e.i].b, Ex::Pickup => &l.pickups[e.i].b,
            Ex::Count => &l.counts[e.i].b, Ex::Instant => &l.instant_counts[e.i].b, Ex::Collision => &l.collisions[e.i].b, Ex::Pulse => &l.pulses[e.i].b,
            Ex::Generic => &l.generics[e.i].b,
        };
        self.trig.dead(b)
    }

    /// `_fireChannelEntry`
    fn fire_channel_entry(&mut self, e: &ChEntry) {
        if self.base_dead(e) { return; }
        let i = e.i;
        match e.ex {
            Ex::Color => self.apply_color_trigger(i, false),
            Ex::Enter => { let v = self.trig.l.enter_effects[i].effect; self.trig.active_enter = v; self.trig.active_exit = v; }
            Ex::Vis => self.trig.player_hidden = self.trig.l.player_vis[i].hide,
            Ex::Pulse => self.start_pulse(i, None),
            Ex::Generic => { let ef = self.eff(i, None); self.fire_generic(i, ef); }
            Ex::Move => self.start_move(i, None),
            Ex::Spawn => self.queue_spawn(i),
            Ex::Alpha => self.start_alpha(i, None),
            Ex::Rotate => self.start_rotate(i, None),
            Ex::Stop => self.execute_stop(i, None),
            Ex::FollowY => self.start_follow_y(i, None),
            Ex::Follow => self.start_follow(i, None),
            Ex::Toggle => self.execute_toggle(i, None),
            Ex::Anim => self.execute_animation(i, None),
            Ex::Shake => self.execute_shake(i),
            Ex::OnDeath => self.arm_on_death(i, None),
            Ex::Touch => self.arm_touch(i, None),
            Ex::Pickup => self.execute_pickup(i),
            Ex::Count => self.arm_count(i, None),
            Ex::Instant => self.execute_instant_count(i, None),
            Ex::Collision => self.arm_collision(i, None),
        }
    }

    /// `stepTriggerChannels`
    pub fn step_trigger_channels(&mut self) {
        if self.trig.chans.lists.is_none() || self.e.in_sideways_step { return; }
        let (px, py) = (crate::triggers::or0(self.trig.pos.player_x), crate::triggers::or0(self.trig.pos.player_y));
        let sideways = self.trig.gen.gameplay_sideways;
        loop {
            let ch = self.trig.chans.active;
            let idx = self.trig.chans.idx.get(&ch).copied().unwrap_or(0);
            let entry = match self.trig.chans.lists.as_ref().and_then(|m| m.get(&ch)).and_then(|v| v.get(idx)) { Some(e) => e.clone(), None => return };
            let reversed = self.trig.chans.reversed.get(&ch).copied().unwrap_or(false);
            let pos = if sideways { py } else { px };
            let t = if sideways { entry.y } else { entry.x };
            if if reversed { t < pos } else { pos < t } { return; }
            self.trig.chans.idx.insert(ch, idx + 1);
            self.fire_channel_entry(&entry);
        }
    }

    /// `fastForwardTriggerChannels`
    pub fn fast_forward_trigger_channels(&mut self, target_x: f64) {
        let entries = match self.trig.chans.lists.as_ref().and_then(|m| m.get(&0)) { Some(v) => v.clone(), None => return };
        let mut idx = self.trig.chans.idx.get(&0).copied().unwrap_or(0);
        while idx < entries.len() && entries[idx].x <= target_x {
            let e = &entries[idx];
            idx += 1;
            if self.base_dead(e) { continue; }
            match e.ex {
                Ex::Color => {
                    let t = self.trig.l.colors[e.i].clone();
                    self.cm.trigger_color(t.index, t.color, 0.0, t.copy, t.opacity);
                    self.set_channel_blending(t.index, t.blending.unwrap_or(false));
                }
                Ex::Toggle | Ex::Anim | Ex::Pickup | Ex::Count | Ex::Collision | Ex::Instant | Ex::OnDeath | Ex::Touch => self.fire_channel_entry(e),
                _ => {}
            }
        }
        self.trig.chans.idx.insert(0, idx);
    }
}
