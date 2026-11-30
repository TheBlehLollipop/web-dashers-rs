//! Port of `level-gradients.js`: gradient trigger (2903) parsing, fire, and per-frame geometry.
//!
//! Phaser's `Graphics.fillGradientStyle` + `fillTriangle` is projected into a small list of quads
//! in `Fx::gradient_quads` (two triangles, four corner colors/alphas, a blend mode and a depth).
//! `web/main.js` and `web/glr.js` draw those quads.
use crate::game::Game;
use crate::jsmath as m;
use crate::level::LevelObject;
use crate::trigger_raw::{flag, int, num};

const T: f64 = 460.0;
const SQRT2: f64 = std::f64::consts::SQRT_2;
const WORLD_DEPTH: [(i64, f64); 11] = [(0, -13.0), (3, -12.0), (4, -9.0), (5, -6.0), (6, 3.0), (7, 6.0), (8, 7.5), (9, 9.0), (10, 10.5), (11, 12.0), (12, 13.5)];
const SCREEN_DEPTH: [(i64, f64); 5] = [(1, -9.9), (2, -9.8), (13, 19.9), (14, 22.5), (15, 60.0)];

#[derive(Clone, Debug)]
pub struct GradientParsed {
    pub id: i64, pub layer: i64, pub blend: i64, pub groups: [i64; 4],
    pub vertex_mode: bool, pub disable: bool, pub disable_all: bool,
    pub color1: i64, pub color2: i64, pub hsv1: Option<crate::colors::Hsv>, pub hsv2: Option<crate::colors::Hsv>,
    pub rotation: f64, pub z: i64,
}

impl GradientParsed {
    pub fn parse(o: &LevelObject) -> GradientParsed {
        let hsv1 = if flag(o, 41) { crate::colors::parse_channel_hsv(crate::trigger_raw::rv(o, 43)) } else { None };
        let hsv2 = if flag(o, 42) { crate::colors::parse_channel_hsv(crate::trigger_raw::rv(o, 44)) } else { None };
        GradientParsed {
            id: int(o, 209, 0).min(999), layer: int(o, 202, 0), blend: int(o, 174, 0),
            groups: [int(o, 203, 0), int(o, 204, 0), int(o, 205, 0), int(o, 206, 0)],
            vertex_mode: flag(o, 207), disable: flag(o, 208), disable_all: flag(o, 508),
            color1: { let v = int(o, 21, 0); if v != 0 { v } else { 1004 } },
            color2: { let v = int(o, 22, 0); if v != 0 { v } else { 1004 } },
            hsv1, hsv2, rotation: num(o, 6, 0.0), z: int(o, 25, 0).max(-5).min(5),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Gradient {
    pub screen: bool, pub depth: f64, pub blend: i32, pub trig: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Corner { pub r: u8, pub g: u8, pub b: u8, pub a: f64 }

#[derive(Clone, Debug)]
pub struct GradientQuad {
    /// two triangles: [tl, tr, bl], [tr, br, bl] in draw order
    pub tl: Corner, pub tr: Corner, pub bl: Corner, pub br: Corner,
    pub x0: f64, pub y0: f64, pub x1: f64, pub y1: f64, pub x2: f64, pub y2: f64,
    pub x3: f64, pub y3: f64, pub x4: f64, pub y4: f64, pub x5: f64, pub y5: f64,
    pub blend: i32, pub depth: f64, pub screen: bool,
}

fn screen_depth(layer: i64) -> Option<f64> { SCREEN_DEPTH.iter().find(|(k, _)| *k == layer).map(|(_, v)| *v) }
fn world_depth(layer: i64) -> f64 {
    WORLD_DEPTH.iter().find(|(k, _)| *k == layer).map(|(_, v)| *v).unwrap_or(-13.0)
}

impl Game {
    pub fn reset_gradients(&mut self) { self.fx.gradients.clear(); self.fx.gradient_quads.clear(); }

    pub fn fire_gradient(&mut self, ti: usize) {
        let t = self.trig.l.generics[ti].clone();
        let g = t.gradient.clone();
        if g.disable_all { self.fx.gradients.clear(); self.fx.gradient_quads.clear(); return; }
        if g.disable { self.fx.gradients.remove(&g.id); return; }
        let screen = screen_depth(g.layer).is_some();
        if let Some(old) = self.fx.gradients.get(&g.id) { if old.screen != screen { self.fx.gradients.remove(&g.id); } }
        let depth = if screen {
            screen_depth(g.layer).unwrap() + g.z as f64 * 0.01
        } else {
            world_depth(g.layer) - 0.6 + g.z as f64 * 0.3
        };
        let blend = match g.blend {
            1 => 1, // ADD (Phaser.BlendModes.ADD / window.S)
            2 => 2, // MULTIPLY (window.E defaults to normal in the port)
            3 => 4, // DIFFERENCE / inverted blend
            _ => 0,
        };
        self.fx.gradients.insert(g.id, Gradient { screen, depth, blend, trig: ti });
    }

    /// `_gradientPoint`: strict unique-position group reference, as in `level-advanced.js`.
    fn gradient_point(&mut self, group: i64) -> Option<(f64, f64)> {
        if !(group > 0) { return None; }
        self.adv_group_ref(group, true)
    }

    pub fn update_gradients(&mut self) {
        self.fx.gradient_quads.clear();
        if self.fx.gradients.is_empty() { return; }
        let zoom = if self.trig.gen.zoom == 0.0 || self.trig.gen.zoom.is_nan() { 1.0 } else { self.trig.gen.zoom };
        let view_w = self.screen_width / zoom;
        let view_h = 640.0 / zoom;
        let cam_x = self.camera_x;
        let cam_y = self.camera_y;
        let entries: Vec<(i64, Gradient)> = self.fx.gradients.iter().map(|(&k, v)| (k, v.clone())).collect();
        for (_id, g) in entries {
            let Some(trig) = self.trig.l.generics.get(g.trig) else { continue };
            let gt = trig.gradient.clone();
            let groups = crate::trigger_raw::groups_of(&trig.area.raw);
            let opacity_mod = self.group_opacity_for_ids(&groups);
            let c1 = crate::colors::apply_channel_hsv(self.cm.get_color(gt.color1), gt.hsv1);
            let c2 = crate::colors::apply_channel_hsv(self.cm.get_color(gt.color2), gt.hsv2);
            let a1 = opacity_mod * self.cm.get_opacity(gt.color1);
            let a2 = opacity_mod * self.cm.get_opacity(gt.color2);
            let black = |c: crate::colors::Rgb| c.r == 0.0 && c.g == 0.0 && c.b == 0.0;
            if (a1 <= 0.0 && a2 <= 0.0) || (gt.blend == 1 && black(c1) && black(c2)) { continue; }
            let (min_x, max_x, min_y, max_y) = if g.screen {
                (0.0, self.screen_width, 0.0, 640.0)
            } else {
                (cam_x - 40.0, cam_x + view_w + 40.0, -cam_y - 40.0, -cam_y + view_h + 40.0)
            };
            let local = |x: f64, y: f64| if g.screen { (x - cam_x, (T - y) + cam_y) } else { (x, T - y) };
            let pts: Vec<Option<(f64, f64)>> = gt.groups.iter().map(|&gid| self.gradient_point(gid).map(|(x, y)| local(x, y))).collect();
            let (bl, br, tl, tr) = if gt.vertex_mode {
                (pts[0].unwrap_or((min_x, max_y)), pts[1].unwrap_or((max_x, max_y)),
                 pts[2].unwrap_or((min_x, min_y)), pts[3].unwrap_or((max_x, min_y)))
            } else {
                let top = pts[0].map_or(min_y, |p| p.1);
                let bottom = pts[1].map_or(max_y, |p| p.1);
                let left = pts[2].map_or(min_x, |p| p.0);
                let right = pts[3].map_or(max_x, |p| p.0);
                if right <= left || bottom <= top { continue; }
                ((left, bottom), (right, bottom), (left, top), (right, top))
            };
            let a = -gt.rotation * std::f64::consts::PI / 180.0;
            let (mut ux, mut uy) = (m::cos(a), m::sin(a));
            let k = if ux.abs() + uy.abs() != 0.0 { SQRT2 / (ux.abs() + uy.abs()) } else { SQRT2 };
            ux *= k; uy *= k;
            let w = |sx: f64, sy: f64| (SQRT2 + sx * ux + sy * uy) / (2.0 * SQRT2);
            let c1 = c1; let c2 = c2; let a1 = a1; let a2 = a2;
            let mix = |t: f64| Corner {
                r: crate::physics::js_round(c2.r + (c1.r - c2.r) * t).max(0.0).min(255.0) as u8,
                g: crate::physics::js_round(c2.g + (c1.g - c2.g) * t).max(0.0).min(255.0) as u8,
                b: crate::physics::js_round(c2.b + (c1.b - c2.b) * t).max(0.0).min(255.0) as u8,
                a: (a2 + (a1 - a2) * t).max(0.0).min(1.0),
            };
            let cb_l = mix(w(1.0, 1.0));
            let cb_r = mix(w(-1.0, 1.0));
            let ct_l = mix(w(1.0, -1.0));
            let ct_r = mix(w(-1.0, -1.0));
            self.fx.gradient_quads.push(GradientQuad {
                tl: ct_l, tr: ct_r, bl: cb_l, br: cb_r,
                x0: tl.0, y0: tl.1, x1: tr.0, y1: tr.1, x2: bl.0, y2: bl.1,
                x3: tr.0, y3: tr.1, x4: br.0, y4: br.1, x5: bl.0, y5: bl.1,
                blend: g.blend, depth: g.depth, screen: g.screen,
            });
        }
    }

    fn group_opacity_for_ids(&self, groups: &[i64]) -> f64 {
        let mut op = 1.0;
        for g in groups { if let Some(&v) = self.trig.group_opacity.get(g) { if v < op { op = v; } } }
        op
    }
}
