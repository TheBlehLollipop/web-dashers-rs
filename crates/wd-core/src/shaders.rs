//! Port of `level-shaders.js`: shader triggers (2904, 2905, 2907, 2909-2917, 2919-2924), their tweens and the
//! per-frame uniform set handed to the GD fragment shader in `web/glr.js`.
use crate::game::Game;
use crate::json::num as jn;
use crate::level::LevelObject;
use crate::trigger_raw::{flag, int, num};

const T: f64 = 460.0;
const SCREEN_H: f64 = 640.0;

#[derive(Clone, Debug, Default)]
pub struct ShaderParsed {
    pub shader_id: i64, pub duration: f64, pub easing_type: f64, pub easing_rate: f64, pub value: f64,
    pub v175: f64, pub v176: f64, pub v191: f64, pub v179: f64, pub v180: f64, pub v189: f64,
    pub r175: f64, pub r176: f64, pub r191: f64, pub r179: f64, pub r181: f64, pub r290: f64, pub r291: f64,
    pub b515: bool, pub b184: bool, pub b185: bool, pub b186: bool, pub b187: bool, pub b513: bool,
    pub r177: f64, pub r180: f64, pub r182: f64, pub r183: f64, pub r512: f64, pub r189: f64,
    pub p1: bool, pub p2: bool, pub center_group: i64,
    pub b188: bool, pub b190: bool, pub b192: bool, pub b194: bool, pub b514: bool,
    pub channel: i64, pub layer_min: i64, pub layer_max: i64,
}

impl ShaderParsed {
    pub fn parse(o: &LevelObject, id: i64) -> ShaderParsed {
        let rate = num(o, 85, 0.0);
        ShaderParsed {
            shader_id: id, duration: num(o, 10, 0.0).max(0.0), easing_type: int(o, 30, 0) as f64,
            easing_rate: if rate > 0.0 { rate } else { 2.0 }, value: num(o, 176, 0.0),
            v175: num(o, 175, 1.0), v176: num(o, 176, 1.0), v191: num(o, 191, 1.0),
            v179: num(o, 179, 0.0), v180: num(o, 180, 0.0), v189: num(o, 189, 0.0),
            r175: num(o, 175, 0.0), r176: num(o, 176, 0.0), r191: num(o, 191, 0.0), r179: num(o, 179, 0.0),
            r181: num(o, 181, 0.0), r290: num(o, 290, 0.0), r291: num(o, 291, 0.0),
            b515: flag(o, 515), b184: flag(o, 184), b185: flag(o, 185), b186: flag(o, 186), b187: flag(o, 187), b513: flag(o, 513),
            r177: num(o, 177, 0.0), r180: num(o, 180, 0.0), r182: num(o, 182, 0.0), r183: num(o, 183, 0.0),
            r512: num(o, 512, 0.0), r189: num(o, 189, 0.0),
            p1: flag(o, 138), p2: flag(o, 200), center_group: int(o, 71, 0),
            b188: flag(o, 188), b190: flag(o, 190), b192: flag(o, 192), b194: flag(o, 194), b514: flag(o, 514),
            channel: int(o, 51, 0), layer_min: int(o, 196, 0), layer_max: int(o, 197, 0),
        }
    }
    fn target(&self) -> i64 { if self.p1 { -1 } else if self.p2 { -2 } else { self.channel } }
}

macro_rules! shader_values {
    ($($n:ident = $d:expr),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        #[allow(non_camel_case_types)]
        pub enum V { $($n),* }
        #[derive(Clone, Debug)]
        pub struct Values { $(pub $n: f64),* }
        impl Default for Values { fn default() -> Self { Values { $($n: $d),* } } }
        impl Values {
            fn get(&self, v: V) -> f64 { match v { $(V::$n => self.$n),* } }
            fn set(&mut self, v: V, x: f64) { match v { $(V::$n => self.$n = x),* } }
        }
    };
}

shader_values! {
    grayscale = 0.0, sepia = 0.0, invert = 0.0, invertR = 1.0, invertG = 1.0, invertB = 1.0, hue = 0.0,
    colorR = 1.0, colorG = 1.0, colorB = 1.0, colorAddR = 0.0, colorAddG = 0.0, colorAddB = 0.0,
    chromaticX = 0.0, chromaticY = 0.0, cgSpeed = 0.0, cgHeight = 0.0, cgStrength = 0.0, cgLineFade = 0.0, cgLineThick = 0.0, cgRGB = 0.0,
    lensSize = 0.0, lensFade = 0.0, lensStrength = 0.0, lensOffX = 0.0, lensOffY = 0.0,
    bulge = 0.0, bulgeRadius = 0.0, bulgeOffX = 0.0, bulgeOffY = 0.0,
    radial = 0.0, radialIntensity = 0.0, radialFade = 0.0, radialOffX = 0.0, radialOffY = 0.0,
    swSpeed = 0.0, swThick = 0.0, swStrength = 0.0, swWidth = 0.0, swFadeIn = 0.0, swFadeOut = 0.0, swMin = 0.0, swOffX = 0.0, swOffY = 0.0, swMax = 0.0, swMaxDist = 0.0, swTimeOff = 0.0,
    slSpeed = 0.0, slThick = 0.0, slStrength = 0.0, slWidth = 0.0, slFadeIn = 0.0, slFadeOut = 0.0, slOff = 0.0, slMaxDist = 0.0, slTimeOff = 0.0,
    pinchX = 0.0, pinchY = 0.0, pinchOffX = 0.0, pinchOffY = 0.0, pinchRadius = 0.0, pinchModX = 0.0, pinchModY = 0.0,
    glitch = 0.0, motionX = 0.0, motionY = 0.0, motionIntensity = 0.0, motionFade = 0.0,
    splitRows = 0.0, splitCols = 0.0, pixelX = 1.0, pixelY = 1.0,
}

#[derive(Clone, Debug)]
struct Tween { name: V, from: f64, to: f64, elapsed: f64, duration: f64, easing_type: f64, easing_rate: f64 }

#[derive(Clone, Debug, Default)]
struct Motion { target_x: i64, target_y: i64, ease_x: f64, ease_y: f64, dual: bool, relative: bool, only_empty: bool, speed_x: f64, speed_y: f64, last_x: Option<f64>, last_y: Option<f64> }

#[derive(Clone, Debug, Default)]
struct Glitch { speed: f64, height: f64, slice_x: f64, col_x: f64, col_y: f64, relative: bool }

#[derive(Clone, Debug, Default)]
struct SlFlags { axis: bool, direction: bool, dual: bool, flip: bool }

#[derive(Clone, Debug)]
pub struct ShaderState {
    pub v: Values,
    tweens: Vec<Tween>,
    grayscale_channel: i64, grayscale_use_lum: bool, invert_clamp: bool, chromatic_relative: bool,
    cg_enabled: bool, cg_relative: bool, cg_follow_camera: bool, cg_time: f64, clock: f64,
    lens_target: i64, lens_channel: i64, lens_relative: bool,
    bulge_target: i64, bulge_relative: bool, radial_target: i64, radial_only_empty: bool,
    sw_active: bool, sw_time: f64, sw_invert: bool, sw_target: i64, sw_relative: bool,
    sl_active: bool, sl_time: f64, sl_flags: SlFlags, sl_target: i64, sl_relative: bool,
    pinch_target: i64, pinch_relative: bool, motion: Motion, pixel_relative: bool, glitch: Glitch,
    pub layer_min: i64, pub layer_max: i64,
}

impl Default for ShaderState {
    fn default() -> Self {
        ShaderState {
            v: Values::default(), tweens: Vec::new(), grayscale_channel: 0, grayscale_use_lum: false, invert_clamp: false, chromatic_relative: false,
            cg_enabled: false, cg_relative: false, cg_follow_camera: false, cg_time: 0.0, clock: 0.0,
            lens_target: 0, lens_channel: 0, lens_relative: false, bulge_target: 0, bulge_relative: false, radial_target: 0, radial_only_empty: false,
            sw_active: false, sw_time: 0.0, sw_invert: false, sw_target: 0, sw_relative: false,
            sl_active: false, sl_time: 0.0, sl_flags: SlFlags::default(), sl_target: 0, sl_relative: false,
            pinch_target: 0, pinch_relative: false, motion: Motion::default(), pixel_relative: false, glitch: Glitch::default(),
            layer_min: 1, layer_max: 15,
        }
    }
}

impl ShaderState {
    fn tween(&mut self, name: V, target: f64, t: &ShaderParsed, duration: f64, easing_type: f64) {
        if duration <= 0.0 {
            self.tweens.retain(|w| w.name != name);
            self.v.set(name, target);
            return;
        }
        let tw = Tween { name, from: self.v.get(name), to: target, elapsed: 0.0, duration, easing_type, easing_rate: t.easing_rate };
        if let Some(slot) = self.tweens.iter_mut().find(|w| w.name == name) { *slot = tw; } else { self.tweens.push(tw); }
    }
    fn tw(&mut self, name: V, target: f64, t: &ShaderParsed) { self.tween(name, target, t, t.duration, t.easing_type); }
}

impl Game {
    pub fn reset_shaders(&mut self) { self.trig.gen.shader = ShaderState::default(); }

    pub fn fire_shader(&mut self, ti: usize) {
        let t = self.trig.l.generics[ti].shader.clone();
        let s = &mut self.trig.gen.shader;
        match t.shader_id {
            2904 => {
                if t.b192 { *s = ShaderState::default(); return; }
                s.layer_min = if t.layer_min < 2 { 1 } else { t.layer_min };
                s.layer_max = if t.layer_max > 0 { t.layer_max } else { 15 };
            }
            2910 => {
                if t.b188 { s.tw(V::chromaticX, t.v180, &t); }
                if t.b190 { s.tw(V::chromaticY, t.v189, &t); }
                s.chromatic_relative = t.b514;
            }
            2911 => {
                if !s.cg_enabled { s.cg_time = s.clock; }
                s.cg_enabled = !t.b192;
                s.tw(V::cgSpeed, t.r175, &t);
                s.tw(V::cgHeight, 1.0 / t.v189.max(0.1), &t);
                s.tw(V::cgStrength, t.r176, &t);
                s.tw(V::cgLineFade, t.v179, &t);
                s.tw(V::cgLineThick, t.r191, &t);
                s.tw(V::cgRGB, t.v180, &t);
                s.cg_relative = t.b514;
                s.cg_follow_camera = t.b194;
            }
            2913 => {
                s.lens_target = t.target();
                s.lens_channel = t.center_group;
                s.lens_relative = t.b514;
                s.tw(V::lensStrength, t.r176.max(0.0).min(1.0), &t);
                s.tw(V::lensSize, t.r179, &t);
                s.tw(V::lensFade, t.r181, &t);
                s.tw(V::lensOffX, t.r290, &t);
                s.tw(V::lensOffY, t.r291, &t);
            }
            2905 => {
                let d = if t.b513 { t.duration } else { 0.0 };
                if !t.b513 {
                    s.sw_time = 0.0;
                    s.sw_invert = t.b184;
                    s.sw_target = if t.b188 { t.target() } else { 0 };
                    s.sw_relative = t.b514;
                }
                s.sw_active = true;
                for (n, v) in [(V::swSpeed, t.r175), (V::swThick, t.r180), (V::swStrength, t.r176), (V::swWidth, t.r179), (V::swFadeIn, t.r181), (V::swFadeOut, t.r182),
                    (V::swMin, t.r183), (V::swOffX, t.r290), (V::swOffY, t.r291), (V::swMax, t.r191), (V::swMaxDist, t.r512), (V::swTimeOff, t.r177)] {
                    s.tween(n, v, &t, d, t.easing_type);
                }
            }
            2907 => {
                let d = if t.b513 { t.duration } else { 0.0 };
                if !t.b513 {
                    s.sl_time = 0.0;
                    s.sl_flags = SlFlags { axis: t.b186, direction: t.b185, dual: t.b187, flip: t.b184 };
                    s.sl_target = if t.b188 { t.target() } else { 0 };
                    s.sl_relative = t.b514;
                }
                s.sl_active = true;
                for (n, v) in [(V::slSpeed, t.r175), (V::slThick, t.r180), (V::slStrength, t.r176), (V::slWidth, t.r179), (V::slFadeIn, t.r181), (V::slFadeOut, t.r182),
                    (V::slOff, t.r290), (V::slMaxDist, t.r512), (V::slTimeOff, t.r177)] {
                    s.tween(n, v, &t, d, t.easing_type);
                }
            }
            2917 => {
                let target = if t.b188 { t.target() } else { 0 };
                s.pinch_relative = t.b514;
                if t.b190 {
                    s.pinch_target = target;
                    s.tw(V::pinchX, t.r180, &t); s.tw(V::pinchOffX, t.r290, &t); s.tw(V::pinchRadius, t.r512, &t); s.tw(V::pinchModX, t.r179, &t);
                }
                if t.b194 {
                    s.pinch_target = target;
                    s.tw(V::pinchY, t.r189, &t); s.tw(V::pinchOffY, t.r291, &t); s.tw(V::pinchRadius, t.r512, &t); s.tw(V::pinchModY, t.r179, &t);
                }
            }
            2909 => {
                s.tween(V::glitch, t.r176, &t, t.duration, 0.0);
                s.motion = Motion::default();
                s.glitch = Glitch { speed: t.r175, height: t.r179, slice_x: t.r191, col_x: t.r181, col_y: t.r182, relative: t.b514 };
            }
            2915 => {
                let target = t.target();
                s.motion.dual = t.b194;
                s.motion.relative = t.b514;
                s.motion.only_empty = t.b515;
                if t.b188 { s.motion.target_x = target; s.motion.ease_x = t.r191; s.tw(V::motionX, t.r180, &t); }
                if t.b190 { s.motion.target_y = target; s.motion.ease_y = t.r191; s.tw(V::motionY, t.r189, &t); }
                if t.b188 || t.b190 {
                    s.tween(V::motionIntensity, t.r176, &t, t.duration, 0.0);
                    s.tween(V::motionFade, t.r181, &t, t.duration, 0.0);
                }
            }
            2912 => {
                s.pixel_relative = t.b514;
                if t.b188 { if s.v.pixelX < 1.0 { s.v.pixelX = 1.0; } s.tw(V::pixelX, t.r180, &t); }
                if t.b190 { if s.v.pixelY < 1.0 { s.v.pixelY = 1.0; } s.tw(V::pixelY, t.r189, &t); }
            }
            2924 => {
                if t.b188 { s.tw(V::splitCols, t.r180, &t); }
                if t.b190 { s.tw(V::splitRows, t.r189, &t); }
            }
            2914 => {
                s.radial_target = if t.b188 { t.target() } else { 0 };
                s.radial_only_empty = t.b515;
                s.tw(V::radial, t.r179, &t); s.tw(V::radialIntensity, t.r176, &t); s.tw(V::radialFade, t.r181, &t);
                s.tw(V::radialOffX, t.r290, &t); s.tw(V::radialOffY, t.r291, &t);
            }
            2916 => {
                s.bulge_target = if t.b188 { t.target() } else { 0 };
                s.bulge_relative = t.b514;
                s.tw(V::bulge, t.r176, &t); s.tw(V::bulgeOffX, t.r290, &t); s.tw(V::bulgeOffY, t.r291, &t); s.tw(V::bulgeRadius, t.v180, &t);
            }
            2919 => {
                if t.b190 { s.grayscale_channel = t.channel; }
                s.grayscale_use_lum = t.b188;
                s.tw(V::grayscale, t.value, &t);
            }
            2920 => s.tw(V::sepia, t.value, &t),
            2921 => {
                if t.b188 {
                    s.invert_clamp = t.b194;
                    if t.b190 { s.tw(V::invertR, t.v179, &t); s.tw(V::invertG, t.v180, &t); s.tw(V::invertB, t.v189, &t); }
                    else { s.v.invertR = t.v179; s.v.invertG = t.v180; s.v.invertB = t.v189; }
                }
                s.tw(V::invert, t.value, &t);
            }
            2922 => s.tw(V::hue, t.value, &t),
            2923 => {
                s.tw(V::colorR, t.v175, &t); s.tw(V::colorG, t.v176, &t); s.tw(V::colorB, t.v191, &t);
                s.tw(V::colorAddR, t.v179, &t); s.tw(V::colorAddG, t.v180, &t); s.tw(V::colorAddB, t.v189, &t);
            }
            _ => {}
        }
    }

    pub fn step_shaders(&mut self, dt: f64) {
        {
            let s = &mut self.trig.gen.shader;
            s.clock += dt;
            if s.sw_active { s.sw_time += s.v.swSpeed * dt; }
            if s.sl_active { s.sl_time += s.v.slSpeed * dt; }
        }
        self.step_motion_blur_speed(dt);
        let s = &mut self.trig.gen.shader;
        if s.cg_enabled {
            let t = s.cg_time + s.v.cgSpeed * dt;
            s.cg_time = t.trunc() % 1000.0 + (t - t.trunc());
        }
        let mut i = 0;
        while i < s.tweens.len() {
            let tw = &mut s.tweens[i];
            tw.elapsed += dt;
            let progress = (tw.elapsed / tw.duration).min(1.0);
            let sample = crate::triggers::easing(tw.easing_type, tw.easing_rate, progress);
            let (name, val) = (tw.name, tw.from + (tw.to - tw.from) * sample);
            s.v.set(name, val);
            if progress >= 1.0 { s.tweens.remove(i); } else { i += 1; }
        }
    }

    fn zoom(&self) -> f64 { let z = self.trig.gen.zoom; if z == 0.0 || z.is_nan() { 1.0 } else { z } }

    fn shader_world_pos(&self, target: i64) -> Option<(f64, f64)> {
        if target == -1 || target == -2 {
            let y = if target == -2 && self.e.is_dual { self.p2.y } else { self.p.y };
            return Some((self.trig.pos.player_x / 2.0, y / 2.0));
        }
        if target > 0 {
            if let Some(&(x, y)) = self.trig.gen.camera_guides.get(&target) { return Some((x / 2.0, y / 2.0)); }
            let (cx, cy) = self.group_center_pub(target);
            return Some((cx / 2.0, (T - cy) / 2.0));
        }
        Some((self.camera_x / 2.0, self.camera_y / 2.0))
    }

    fn step_motion_blur_speed(&mut self, dt: f64) {
        let (mx, my) = (self.trig.gen.shader.v.motionX, self.trig.gen.shader.v.motionY);
        if (mx == 0.0 && my == 0.0) || dt <= 0.0 {
            let m = &mut self.trig.gen.shader.motion;
            m.last_x = None; m.last_y = None;
            return;
        }
        let ticks = dt * 240.0;
        let frames = dt * 60.0;
        for axis in 0..2 {
            let m = &self.trig.gen.shader.motion;
            let (target, ease) = if axis == 0 { (m.target_x, m.ease_x) } else { (m.target_y, m.ease_y) };
            if target == 0 { continue; }
            let Some(pos) = self.shader_world_pos(target) else { continue };
            let value = if axis == 0 { pos.0 } else { pos.1 };
            let m = &mut self.trig.gen.shader.motion;
            let last = if axis == 0 { m.last_x } else { m.last_y };
            let raw = match last { None => 0.0, Some(l) => (value - l) / ticks };
            let speed = if axis == 0 { &mut m.speed_x } else { &mut m.speed_y };
            *speed = if ease > 1.0 { *speed + (raw - *speed) / (ease / frames) } else { raw };
            if axis == 0 { m.last_x = Some(value); } else { m.last_y = Some(value); }
        }
    }

    fn shader_screen_pos(&self, target: i64) -> Option<(f64, f64)> {
        let (sw, sh) = (self.screen_width, SCREEN_H);
        let (mut x, mut y);
        if target == -1 || target == -2 {
            let py = if target == -2 && self.e.is_dual { self.p2.y } else { self.p.y };
            x = self.trig.pos.player_x - self.camera_x;
            y = (T - py) + self.camera_y;
        } else if target > 0 {
            if let Some(&(gx, gy)) = self.trig.gen.camera_guides.get(&target) {
                x = gx - self.camera_x;
                y = (T - gy) + self.camera_y;
            } else {
                let (cx, cy) = self.group_center_pub(target);
                if cx == 0.0 && cy == 0.0 { return None; }
                x = cx - self.camera_x;
                y = cy + self.camera_y;
            }
        } else {
            return None;
        }
        let zoom = self.zoom();
        x = (x - sw / 2.0) * zoom + sw / 2.0;
        y = (y - sh / 2.0) * zoom + sh / 2.0;
        Some((x / sw, 1.0 - y / sh))
    }

    /// `getShaderUniforms()` as JSON (`null` when no effect is active)
    pub fn shader_uniforms_json(&self) -> String {
        let s = &self.trig.gen.shader;
        let v = &s.v;
        let sw = self.screen_width;
        let zoom = self.zoom();
        let azoom = zoom.abs();
        let glitch_on = s.cg_enabled && (v.cgRGB != 0.0 || v.cgStrength != 0.0 || v.cgLineThick != 0.0);
        let active = glitch_on || v.grayscale > 0.0 || v.sepia > 0.0 || v.invert > 0.0 || v.hue != 0.0 || v.chromaticX != 0.0 || v.chromaticY != 0.0
            || v.colorR != 1.0 || v.colorG != 1.0 || v.colorB != 1.0 || v.colorAddR != 0.0 || v.colorAddG != 0.0 || v.colorAddB != 0.0
            || v.lensStrength > 0.0 || v.bulge > 0.0 || v.radial != 0.0 || (s.sw_active && v.swStrength > 0.0) || (s.sl_active && v.slStrength > 0.0)
            || v.pinchX != 0.0 || v.pinchY != 0.0 || v.glitch > 0.0 || v.motionX != 0.0 || v.motionY != 0.0 || v.splitRows != 0.0 || v.splitCols != 0.0
            || v.pixelX > 1.0 || v.pixelY > 1.0;
        if !active { return "null".to_string(); }
        let color = |ch: i64| { let c = self.cm.get_color(ch); [c.r / 255.0, c.g / 255.0, c.b / 255.0] };
        let tint = if s.grayscale_channel > 0 { color(s.grayscale_channel) } else { [1.0, 1.0, 1.0] };
        let mut invert = [v.invert * v.invertR, v.invert * v.invertG, v.invert * v.invertB];
        if s.invert_clamp { for c in invert.iter_mut() { *c = c.min(1.0); } }
        let radians = v.hue * 0.017453292;
        let color_identity = v.colorR == 1.0 && v.colorG == 1.0 && v.colorB == 1.0 && v.colorAddR == 0.0 && v.colorAddG == 0.0 && v.colorAddB == 0.0;
        let chromatic_scale = if s.chromatic_relative { zoom } else { 1.0 };
        let cg_scale = if s.cg_relative { azoom } else { 1.0 };
        let cg_line = (1.0 - 0.2 * cg_scale * v.cgLineFade).max(0.001);
        let aspect = SCREEN_H / sw;
        let pos_or = |target: i64, ox: f64, oy: f64| -> (f64, f64) {
            let p = if target != 0 { self.shader_screen_pos(target) } else { None };
            p.unwrap_or((0.5 + ox * 0.5, 0.5 + oy * 0.5))
        };
        let (mut lens_origin, mut lens_start, mut lens_end, mut lens_tint, mut lens_add) = ((0.5, 0.5), 0.0, 0.0, [0.0; 3], false);
        if v.lensStrength > 0.0 {
            let o = pos_or(s.lens_target, v.lensOffX, v.lensOffY);
            lens_origin = (o.0, o.1 * aspect);
            let size = (if s.lens_relative { azoom } else { 1.0 }) * v.lensSize;
            lens_end = size.max(0.0);
            lens_start = (size - v.lensFade.max(0.0)).max(0.0);
            if s.lens_channel > 0 {
                lens_tint = color(s.lens_channel);
                lens_add = self.channel_blending.get(&s.lens_channel).copied().unwrap_or(false);
            }
        }
        let (mut bulge_origin, mut bv, mut bv2, mut br) = ((0.5, 0.5), 0.0, 0.0, 0.0);
        if v.bulge > 0.0 {
            bulge_origin = pos_or(s.bulge_target, v.bulgeOffX, v.bulgeOffY);
            let scale = if s.bulge_relative { azoom } else { 1.0 };
            let half = 0.5 * scale * std::f64::consts::SQRT_2;
            bv = (std::f64::consts::PI / half * 0.45 * v.bulge).max(0.001);
            bv2 = half / (half * bv).tan();
            br = scale * v.bulgeRadius;
        }
        let radial_center = if v.radial != 0.0 { pos_or(s.radial_target, v.radialOffX, v.radialOffY) } else { (0.5, 0.5) };
        let shock_wave = if s.sw_active && v.swStrength > 0.0 {
            let scale = if s.sw_relative { azoom } else { 1.0 };
            let w = if v.swThick <= 0.001 { 0.0002 } else { v.swThick * 0.2 };
            let fade_in = v.swFadeIn * w;
            let t = s.sw_time + v.swTimeOff * 0.1;
            let outer = t * (if s.sw_invert { 1.0 } else { t }) - fade_in;
            let inner = outer.min(outer - w);
            let end = inner.min(inner - v.swFadeOut * w);
            let waves = 22.0 / v.swWidth.max(0.001);
            let c = pos_or(s.sw_target, v.swOffX, v.swOffY);
            format!("{{\"time\":{},\"time1\":{},\"time2\":{},\"time3\":{},\"time4\":{},\"strength\":{},\"waves\":{},\"center\":[{},{}],\"invert\":{},\"minSize\":{},\"maxSize\":{},\"maxDist\":{}}}",
                jn(t * waves), jn((fade_in + outer + 0.001) * scale), jn(outer * scale), jn((inner + 0.001) * scale), jn(end * scale),
                jn(scale * v.swStrength * 0.1), jn(waves / scale), jn(c.0), jn(c.1), s.sw_invert, jn(scale * v.swMin * 0.5), jn(scale * v.swMax),
                jn(if v.swMaxDist != 0.0 { 1.0 / (v.swMaxDist * 0.5 * scale) } else { 0.0 }))
        } else { "null".to_string() };
        let shock_line = if s.sl_active && v.slStrength > 0.0 {
            let f = &s.sl_flags;
            let scale = if s.sl_relative { azoom } else { 1.0 };
            let w = if v.slThick <= 0.001 { 0.0002 } else { v.slThick * 0.2 };
            let fade_in = v.slFadeIn * w;
            let fade_out = v.slFadeOut * w;
            let mut t = s.sl_time + v.slTimeOff * 0.1;
            if f.flip { t = (if f.dual { 0.5 } else { 1.0 }) * (fade_out + w + fade_in) - t; }
            let outer = t - fade_in;
            let inner = outer.min(outer - w);
            let end = inner.min(inner - fade_out);
            let waves = 22.0 / v.slWidth.max(0.001);
            let p = if s.sl_target != 0 { self.shader_screen_pos(s.sl_target) } else { None };
            let center = match p { Some(p) => if f.axis { p.1 } else { p.0 }, None => 0.5 + v.slOff * 0.5 };
            format!("{{\"time\":{},\"time1\":{},\"time2\":{},\"time3\":{},\"time4\":{},\"axis\":{},\"direction\":{},\"dual\":{},\"waves\":{},\"strength\":{},\"center\":{},\"maxDist\":{}}}",
                jn(t * waves), jn((fade_in + outer + 0.001) * scale), jn(outer * scale), jn((inner + 0.001) * scale), jn(end * scale),
                f.axis, f.direction, f.dual, jn(waves / scale), jn(v.slStrength * 0.01 * scale), jn(center),
                jn(if v.slMaxDist != 0.0 { 1.0 / (v.slMaxDist * 0.5 * scale) } else { 0.0 }))
        } else { "null".to_string() };
        let (mut pinch_value, mut pinch_center, mut pinch_calc, mut pinch_radius) = ((0.0, 0.0), (0.5, 0.5), (1.0, 1.0), 0.0);
        if v.pinchX != 0.0 || v.pinchY != 0.0 {
            let px = if v.pinchX == 0.0 && v.pinchY != 0.0 { 0.001 } else { v.pinchX };
            let y_only = v.pinchY == 0.0 && px != 0.0;
            pinch_value = (px * -0.1, if y_only { -0.0001 } else { v.pinchY * -0.1 });
            pinch_center = pos_or(s.pinch_target, v.pinchOffX, v.pinchOffY);
            let scale = if s.pinch_relative { azoom } else { 1.0 };
            pinch_radius = scale * v.pinchRadius;
            let (mx, my) = (v.pinchModX.max(0.001), v.pinchModY.max(0.001));
            pinch_calc = (mx / (pinch_value.0 * -20.0 * mx).atan(), my / (pinch_value.1 * -20.0 * my).atan());
        }
        let glitch_fx = if v.glitch > 0.0 {
            let g = &s.glitch;
            let scale = if g.relative { azoom } else { 1.0 };
            let seed = (s.clock * g.speed * 20.0).floor();
            let rnd = |c: f64| { let x = ((seed * 12.9898 + c * 4.1414).sin() * 43758.547) as f32 as f64; x - x.floor() };
            let bot = scale * rnd(2345.0);
            let mut top = bot + scale * v.glitch * g.height * rnd(9035.0);
            top += top.floor();
            let max_x = scale * v.glitch * g.slice_x * 0.02;
            let col_x = scale * g.col_x * v.glitch * 0.02;
            let col_y = scale * v.glitch * g.col_y * 0.02;
            format!("{{\"bot\":{},\"top\":{},\"xOffset\":{},\"colX\":{},\"colY\":{},\"rnd\":{}}}",
                jn(bot / aspect), jn(top / aspect), jn(rnd(9625.0) * max_x * 2.0 - max_x), jn(rnd(9545.0) * col_x * 2.0 - col_x),
                jn((rnd(7205.0) * col_y * 2.0 - col_y) / aspect), jn(rnd(9545.0)))
        } else { "null".to_string() };
        let m = &s.motion;
        let (mut motion_value, mut motion_dual) = ((0.0, 0.0), false);
        if v.radial == 0.0 && (v.motionX != 0.0 || v.motionY != 0.0) {
            let scale = if m.relative { azoom } else { 1.0 };
            let fx = if m.target_x != 0 { if m.speed_x != 0.0 { m.speed_x } else { 0.001 } } else { 1.0 };
            let fy = if m.target_y != 0 { if m.speed_y != 0.0 { m.speed_y } else { 0.001 } } else { 1.0 };
            motion_value = (scale * fx * v.motionX * 0.1, (1.0 / aspect) * scale * fy * v.motionY * 0.1);
            motion_dual = m.dual;
        }
        let motion_k = if m.dual { 0.2 } else { 0.1 };
        let motion_fade = (v.motionFade * motion_k).min(motion_k).max(-motion_k);
        let motion_mult = 1.0 / (9.0 + (if m.dual { -20.0 } else { -36.0 }) * motion_fade);
        let pr = if s.pixel_relative { azoom } else { 1.0 };
        let pixel = (
            if v.pixelX > 1.0 { v.pixelX.max(1.0) * 2.0 * pr / sw } else { 0.0 },
            if v.pixelY > 1.0 { v.pixelY.max(1.0) * 2.0 * pr / SCREEN_H } else { 0.0 },
        );
        let (color_c, color_b) = if color_identity { ([0.0; 3], [0.0; 3]) } else { ([v.colorR.max(0.001), v.colorG, v.colorB], [v.colorAddR, v.colorAddG, v.colorAddB]) };
        let a3 = |a: [f64; 3]| format!("[{},{},{}]", jn(a[0]), jn(a[1]), jn(a[2]));
        let a2 = |a: (f64, f64)| format!("[{},{}]", jn(a.0), jn(a.1));
        let radial = v.radial != 0.0;
        format!(concat!("{{\"aspect\":{},\"pixelSize\":{},\"rowmod\":{},\"colmod\":{},\"motionValue\":{},\"motionMult\":{},\"motionDual\":{},\"glitch\":{},",
            "\"pinchValue\":{},\"pinchCenter\":{},\"pinchCalc\":{},\"pinchRadius\":{},\"shockLine\":{},\"shockWave\":{},\"radialCenter\":{},\"radialValue\":{},",
            "\"blurFade\":{},\"blurOnlyEmpty\":{},\"blurIntensity\":{},\"bulgeOrigin\":{},\"bulgeValue\":{},\"bulgeValue2\":{},\"bulgeRadius\":{},",
            "\"lensOrigin\":{},\"lensStart\":{},\"lensEnd\":{},\"lensStrength\":{},\"lensTint\":{},\"lensAdditive\":{},\"cgRGB\":{},\"cgTime\":{},\"cgYOffset\":{},",
            "\"cgStrength\":{},\"cgHeight\":{},\"cgLineStrength\":{},\"cgLineThick\":{},\"chromaticX\":{},\"chromaticY\":{},\"grayscale\":{},\"grayscaleTint\":{},",
            "\"grayscaleUseLum\":{},\"sepia\":{},\"invert\":[{},{},{},{}],\"hueCos\":{},\"hueSin\":{},\"colorC\":{},\"colorB\":{},\"layerMin\":{},\"layerMax\":{}}}"),
            jn(aspect), a2(pixel), jn(v.splitRows + 1.0), jn(v.splitCols + 1.0), a2(motion_value), jn(motion_mult), motion_dual, glitch_fx,
            a2(pinch_value), a2(pinch_center), a2(pinch_calc), jn(pinch_radius), shock_line, shock_wave, a2(radial_center), jn(v.radial / 9.0 * 0.2),
            jn(if radial { (v.radialFade * 0.2).max(0.0).min(0.2) } else { motion_fade }), if radial { s.radial_only_empty } else { m.only_empty },
            jn((if radial { v.radialIntensity } else { v.motionIntensity }) + 1.0), a2(bulge_origin), jn(bv), jn(bv2), jn(br),
            a2(lens_origin), jn(lens_start), jn(lens_end), jn(v.lensStrength), a3(lens_tint), lens_add,
            jn(if glitch_on { cg_scale * (if v.cgRGB * 0.1 != 0.0 { v.cgRGB * 0.01 } else { 0.0001 }) } else { 0.0 }), jn(s.cg_time),
            jn(if s.cg_follow_camera { -self.camera_y / SCREEN_H } else { 0.0 }),
            jn(cg_scale * v.cgStrength * 0.02), jn(v.cgHeight / (cg_scale * sw / SCREEN_H)), jn(v.cgLineThick * 0.05), jn(if v.cgLineThick != 0.0 { cg_line } else { 0.0 }),
            jn(v.chromaticX * 2.0 / sw * chromatic_scale), jn(v.chromaticY * 2.0 / SCREEN_H * chromatic_scale), jn(v.grayscale), a3(tint),
            s.grayscale_use_lum, jn(v.sepia), jn(invert[0]), jn(invert[1]), jn(invert[2]), jn(v.invert),
            jn(if v.hue != 0.0 { radians.cos() } else { 0.0 }), jn(if v.hue != 0.0 { radians.sin() } else { 0.0 }), a3(color_c), a3(color_b),
            s.layer_min, s.layer_max)
    }
}
