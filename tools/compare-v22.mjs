// Differential test of the four 2.2 visual trigger modules:
//   level-gradients.js, level-areas.js, level-advanced.js, level-particles.js
// The original prototype methods run verbatim in a VM (physics-harness loads all four files); the
// same objects are loaded into the wasm crate and `wd_v22_state()` is compared field by field.
// usage: node tools/compare-v22.mjs
import fs from "node:fs";
import vm from "node:vm";
import assert from "node:assert";
import { load, HOST_MATH } from "./physics-harness.mjs";

const root = new URL("..", import.meta.url).pathname;
const H = await load();
const { ctx, w } = H;
const read = (p) => fs.readFileSync(root + "ref/assets/scripts/core/" + p, "utf8");
vm.runInContext("var fs = 1000; var gs = 1001; var screenHeight = 640;", ctx);
vm.runInContext(read("triggers.js") + "\nthis.Easing = Easing; this.ColorManager = ColorManager;", ctx);
const putStr = (s) => { const b = new TextEncoder().encode(s); const p = w.wd_alloc(Math.max(1, b.length)); new Uint8Array(w.memory.buffer, p, b.length).set(b); return [p, b.length]; };
const state = () => { const n = w.wd_v22_state(); return JSON.parse(new TextDecoder().decode(new Uint8Array(w.memory.buffer, w.wd_result_ptr(), n))); };

// Deterministic Math.random on both sides (the original uses it when firing advanced follows).
let rs = 0x12345678;
const rnd = () => ((rs = (rs * 1664525 + 1013904223) >>> 0) / 4294967296);
ctx.__v22rnd = rnd;
vm.runInContext("Math.random = __v22rnd", ctx);
globalThis.__random = rnd;

const LEVEL = [
  "kA4,1", // settings segment (parseLevel splits the first part off)
  // gradient: id 2903, all fields set
  "1,2903,2,100,3,90,209,7,202,8,174,3,203,11,204,12,205,13,206,14,207,1,208,0,508,0,21,1005,22,1006,41,1,43,10a1.5a1a1a0,42,1,44,20a1a1a0a0,6,45,25,2",
  // area move 3006 with all keys, and a tween 3011
  "1,3006,2,200,3,90,51,9,57,9.10,225,42,218,12,219,3,220,4,221,5,222,6,223,1,231,70,232,10,233,1.2,234,0.1,235,0.8,236,0.2,237,7,238,2,239,8,240,3,242,2,243,3,248,1,249,2,252,3,253,4,263,0,264,0,265,0.5,270,15,271,4,275,1,282,0.2,285,1,286,0.3,288,20,262,0,276,1,287,1,241,1,260,1005,65,1,66,0,538,0,71,8",
  "1,3011,2,202,3,90,51,9,355,0,10,2,30,1,85,3,218,20,222,9",
  // area enter 3017 and stop 3023
  "1,3017,2,205,3,90,225,43,344,7,217,1,241,1,260,1005,65,0,66,1,218,5,219,2,220,6,221,3,222,8,223,1,231,90,233,1.5,235,0.7,265,0.4,282,0.1",
  "1,3023,2,210,3,90,344,7",
  // keyframe objects (3032): two frames of anim 3
  "1,3032,2,300,3,90,57,20,373,3,374,0,10,1.5,30,1,85,3,6,45,128,1.2,129,1.3,32,2,71,21,375,0,376,1,378,1,379,2,536,1,537,1,557,0.2",
  "1,3032,2,400,3,90,57,20,373,3,374,1,10,1.2,6,90,128,1,129,1,71,22",
  // keyframe trigger 3033
  "1,3033,2,250,3,90,76,20,51,9,520,1.5,521,2,545,0,522,30,523,0.5,546,0",
  // adv follow 3016
  "1,3016,2,260,3,90,51,9,71,8,367,2,306,0,307,0,292,0.2,293,0.1,298,5,299,1,300,3,301,1,316,2,317,1,318,1,319,0.2,320,3,321,0.4,322,1,323,0.2,324,4,325,1,326,2,327,0.5,328,30,329,5,330,1,331,0.2,332,2,333,0.5,334,4,335,1,340,10,357,3,358,1,359,20,360,2,361,3,362,1,363,4,364,5,558,1,559,0.2,561,1,562,0.2,563,90,564,10,566,1,567,0.2,568,1,569,0.2,560,8,565,8,572,0,305,1,339,1,534,3,535,1",
  // 3660 / 3661 edit + retarget
  "1,3660,2,270,3,90,51,9,534,3,535,1,566,2,567,0.3,568,2,569,0.3,300,4,301,1,563,45,564,5,306,0,307,0",
  "1,3661,2,275,3,90,51,9,57,9,138,1",
  // custom particle object 2065: 72 fields joined by 'a'
  "1,2065,2,500,3,90,57,30," + [145, "50a0.5a2a0.3a10a90a20a5a1a0a0a1a1a0a0a1a1a0a1a1a2a2a0.5a0.5a1a1a0.8a0.2a0.2a0.1a1a0.2a0.3a0.1a0.5a0.2a0.3a0.1a0.2a0.1a0.3a0.1a10a2a9a3a0a1a1a0a1a0a0a0a0a0a0a1a0.2a0a0a0a0a0a0a0a0a0a0a0a0"].join(","),
].join(";") + ";";

let failures = 0;
const check = (label, a, b) => {
  const same = Object.is(a, b) || a === b || (Number.isNaN(a) && Number.isNaN(b));
  if (!same) { console.log(`  DIFF ${label}: js=${a} rust=${b}`); failures++; }
};
const close = (label, a, b, eps = 1e-6) => {
  if (typeof a === "number" && typeof b === "number") {
    if (Math.abs(a - b) > eps * Math.max(1, Math.abs(a), Math.abs(b))) { console.log(`  DIFF ${label}: js=${a} rust=${b}`); failures++; }
  } else check(label, a, b);
};

// ---- JS parse via the real prototype methods ----
const L = Object.create(ctx.LevelObject.prototype);
L._keyframes = [];
const { objects } = ctx.parseLevel(LEVEL);
const trigs = [];
for (const o of objects) {
  const raw = o._raw;
  const id = parseInt(raw[1] ?? "0", 10);
  const trig = { kind: "generic", x: o.x * 2, y: o.y * 2, groups: String(raw[57] ?? "").split(".").map(Number).filter(g => g > 0), targetGroup: parseInt(raw[51] ?? "0", 10) || 0, centerGroup: parseInt(raw[71] ?? "0", 10) || 0 };
  if (id === 2903) L._parseGradientTrigger(trig, raw);
  if ([3006, 3011, 3017, 3023, 3024].includes(id)) L._parseAreaTrigger(trig, raw, id);
  if ([3016, 3660, 3661].includes(id)) L._parseAdvancedTrigger(trig, raw, id);
  if (id === 3033) L._parseAdvancedTrigger(trig, raw, id);
  if (id === 3032) L._parseKeyframeObject(o);
  trig.kind = [3016, 3660, 3661].includes(id) ? "advFollow" : trig.kind;
  trig.id = id;
  trigs.push(trig);
}
const jkf = L._keyframes.map(k => [k.x, k.y, k.groups.join("."), k.anim, k.index, k.refOnly, k.closeLoop, k.curve, k.timeMode, k.duration, k.easing, k.rate, k.target, k.spawnGroup, k.spawnDelay, k.rotation, k.direction, k.revolutions, k.scaleX, k.scaleY]);

// ---- Rust parse (atlases are needed for the particle emitter sprite) ----
for (const f of fs.readdirSync(root + "ref/assets/sheets").filter((n) => n.endsWith(".json") && !/AnimDesc/.test(n))) {
  const [np, nl] = putStr(f.replace(/\.json$/, "").replace(/^PixelSheet_01$/, "PixelSheet_01-hd"));
  const [jp, jl] = putStr(fs.readFileSync(root + "ref/assets/sheets/" + f, "utf8"));
  w.wd_atlas_add(np, nl, jp, jl);
}
const [p, n] = putStr(LEVEL);
w.wd_game_load_level(p, n);
const S = state();
console.log(`v22: rust parsed ${S.generics.length} generics, ${S.keyframes.length} keyframes, ${S.particles.length} particle systems`);

assert.equal(S.keyframes.length, jkf.length, "keyframe count");
for (let i = 0; i < jkf.length; i++) for (let j = 0; j < jkf[i].length; j++) {
  const a = jkf[i][j], b = S.keyframes[i][j];
  close(`keyframe[${i}][${j}]`, typeof a === "number" ? a : Number(a), typeof b === "number" ? b : Number(b));
}

const g = trigs.find(t => t.id === 2903);
const rg = S.generics.find(t => t.id === 2903);
if (g && rg) {
  check("gradient.id", g.gradientId, rg.gradient.id);
  check("gradient.layer", g.gradientLayer, rg.gradient.layer);
  check("gradient.blend", g.gradientBlend, rg.gradient.blend);
  check("gradient.groups", g.gradientGroups.join(","), rg.gradient.groups.join(","));
  check("gradient.vertex", +g.vertexMode, +rg.gradient.vertex);
  check("gradient.color1", g.color1, rg.gradient.color1);
  check("gradient.color2", g.color2, rg.gradient.color2);
  close("gradient.rotation", g.rotation, rg.gradient.rotation);
  check("gradient.z", g.gradientZ, rg.gradient.z);
  check("gradient.hsv1.h", +g.hsv1.h, rg.gradient.hsv1 ? rg.gradient.hsv1[0] : null);
}

const a6 = trigs.find(t => t.id === 3006);
const ra6 = S.generics.find(t => t.id === 3006);
if (a6 && ra6) {
  check("area.id", a6.areaId, ra6.area.id);
  check("area.effectId", a6.areaEffectId, ra6.area.effectId);
  check("area.groups", a6.areaGroups.join(","), ra6.area.groups.join(","));
}
const af = trigs.find(t => t.id === 3016);
const raf = S.generics.find(t => t.id === 3016);
if (af && raf) {
  check("adv.target", af.followTarget, raf.adv.target);
  check("adv.mode", af.mode, raf.adv.mode);
  check("adv.xOnly", +af.xOnly, +raf.adv.xOnly);
  check("adv.yOnly", +af.yOnly, +raf.adv.yOnly);
  check("adv.followId", af.followId, raf.adv.followId);
}
const kf = trigs.find(t => t.id === 3033);
const rkf = S.generics.find(t => t.id === 3033);
if (kf && rkf) {
  check("key.animGroup", kf.animGroup, rkf.key.animGroup);
  close("key.timeMod", kf.timeMod, rkf.key.timeMod);
  close("key.posXMod", kf.posXMod, rkf.key.posXMod);
  close("key.posYMod", kf.posYMod, rkf.key.posYMod);
  close("key.rotMod", kf.rotMod, rkf.key.rotMod);
  close("key.scaleXMod", kf.scaleXMod, rkf.key.scaleXMod);
}

// ---- particle config parse (the 72 positional fields) ----
const po = objects.find(o => parseInt(o._raw[1] ?? "0", 10) === 2065);
if (po) {
  const fakeSprite = { _raw: po._raw, renderWebGL: null, renderCanvas: null };
  L._particleObjects = [];
  L._registerParticleObject(fakeSprite, po);
  assert.equal(L._particleObjects.length, 1, "particle system registered");
  const cfgj = L._particleObjects[0].cfg;
  const rsys = S.particles[0];
  check("particle.frame", L._particleObjects[0].frameName, rsys[1]);
  console.log(`  particle cfg: ${Object.keys(cfgj).length} fields, rust system frame ${rsys[1]}`);
}

// ---- gradient runtime math: the original's two fillTriangle calls vs the Rust quads ----
{
  const gtrig = trigs.find(t => t.id === 2903);
  const rt = rg.id;
  L._scene = { _cameraX: 0, _cameraY: 0 };
  L._gradients = new Map();
  const capture = { calls: [], clear() { this.calls.length = 0; },
    setVisible() {}, setBlendMode() {}, setScrollFactor() { return this; }, setDepth() { return this; },
    fillGradientStyle(tl, tr, bl, br, atl, atr, abl, abr) { this._style = [tl, tr, bl, br, atl, atr, abl, abr]; },
    fillTriangle(...pts) { this.calls.push({ style: this._style, tri: pts }); },
  };
  L._gradients.set(gtrig.gradientId, { gfx: capture, screen: false, trig: gtrig });
  L.cameraZoom = 1;
  L._scene._cameraX = 100; L._scene._cameraY = 20;
  const cm = new ctx.ColorManager();
  const hexRgb = (n) => ({ r: (n >> 16) & 255, g: (n >> 8) & 255, b: n & 255 });
  cm.setInitialColor(1005, hexRgb(327424)); cm.setInitialColor(1006, hexRgb(64511));
  cm.reset();
  L._scene._colorManager = cm;
  L._getGroupOpacityForSprite = () => 1;
  L.updateGradients();
  const jsq = capture.calls.filter(c => c.style && c.tri);
  // the Rust quads are built in update_generic; drive it with a frame where the gradient trigger has fired
  // put the player past the gradient trigger (world x 200) so the x-pass fires it, then step one frame
  const pidx = H.layout.findIndex(x => x.name === "e.player_world_x");
  const st = new Float64Array(w.memory.buffer, H.ptr, H.layout.length);
  st[pidx] = 400;
  w.wd_game_set_state(H.ptr);
  w.wd_v22_fire_all();
  const S2 = state();
  close("gradient quad count", jsq.length / 2, S2.quads.length, 0);
  if (S2.quads.length) {
    const q = S2.quads[0];
    close("gradient first quad tl color", jsq[0].style[0], (q[4] << 16) | (q[5] << 8) | q[6], 0);
  }
}

console.log(failures ? `FAILED: ${failures} differences` : "v22 parse: all compared fields identical");
process.exitCode = failures ? 1 : 0;
