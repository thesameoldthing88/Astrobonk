// ASTROBONK's ground — see src/ground.rs.
//
// Sixty per cent of every frame, painted the way a cel background is: a few flat tones with
// crisp torn edges, and small drawn things on top of them. It only decides the paint (and what
// glows); the light on it is the same toon light as on everything else.
//
// Shapes come from three places: the paint map (`ground/bake.rs`), which knows where the rims,
// rays, eyes and seams are; the shared 64-cube of noise, which tears their edges; and a grid of
// cells round the planet for the little things. Everything is laid out in metres on the ball, so
// nothing tiles, and everything smaller than a pixel fades out before it can shimmer.

#ifdef PREPASS_PIPELINE

#import bevy_pbr::prepass_io::{VertexOutput, FragmentOutput}

// Like anything else's, but for the last number, which tells the ink that this is only the ground
// (`toon_outline.wgsl`).
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    var out: FragmentOutput;
#ifdef NORMAL_PREPASS
    out.normal = vec4<f32>(normalize(in.world_normal) * 0.5 + 0.5, 0.0);
#endif
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.frag_depth = in.unclipped_depth;
#endif
    return out;
}

#else

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{globals, lights, view},
}
#import astrobonk::life::{Bloom, life_now, gone_by, flash, spent}
#import astrobonk::heavens::{Heaven, ungrade, star_layer, deep_sky, northern_lights}

struct Ground {
    // dark to light; w = the tone it starts at
    tones: array<vec4<f32>, 4>,
    // the line drawn along a lip
    lip: vec4<f32>,
    // the shaded side of small things
    pit: vec4<f32>,
    // what glows; w = how strongly
    glow: vec4<f32>,
    // x = planet radius, y = which world, z = how much light its water throws back,
    // w = how much of the night's fill it keeps
    world: vec4<f32>,
    // xyz = the middle of a plate of the crust, w = metres from a seam per unit that two plates'
    // cosines differ by (Relief::seam_scale)
    plates: array<vec4<f32>, 192>,
    // the spore bloom that is on (life.wgsl); nought if there is none
    bloom: Bloom,
    door: Door,
    ice: Ice,
}

// The ice of BRRRR-9 (src/worlds/brrrr9/looks.rs, `OnTheIce`). Colours are the screen's, as the sky's
// are: what lies on the ice is painted by the sky's own hand.
struct Ice {
    heaven: Heaven,
    // the bright band on the horizon, by day; w = how good a mirror: 1 the whole sky, a half only its
    // broad strokes (for a machine that is short of breath), nought none
    low: vec4<f32>,
    // the air over it by day; w = how much of the floodlights is on
    high: vec4<f32>,
    // the air by night; w = how perfect the ice is (1: nobody has ever set a foot on it)
    night: vec4<f32>,
    // the middles of the two rinks, and the long way of each; the first's w: how black the ice has gone
    mids: array<vec4<f32>, 2>,
    ways: array<vec4<f32>, 2>,
    // what is looking up: under which spot it is; w = how far its lids are open
    eye: vec4<f32>,
    // at what; w = how long it is (m)
    gaze: vec4<f32>,
}

// Somebody's front door (src/door/look.rs, `OnTheGround`).
struct Door {
    // where it stands; w = how bright its lamp is, and below nought there is no door here
    at: vec4<f32>,
    // which way it looks; w = metres of gap that light falls out of
    way: vec4<f32>,
    // x, y = how far round the world its two notes are (radians, below nought: not yet), z = how
    // much there is of them, w = how warm the lamp is
    rung: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> ground: Ground;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var noise_tex: texture_3d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var noise_smp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var paint_tex: texture_cube<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var paint_smp: sampler;
// how far inside a lamp's light: 1 under it, 0 where it ends (r = lanterns, g = big mushrooms)
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var lamp_tex: texture_cube<f32>;
// the four plates of the crust nearest each spot (`bake::crust`)
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var crust_tex: texture_cube<f32>;

const MOON: f32 = 0.0;
const MARS: f32 = 1.0;
const DARK: f32 = 2.0;
const BRRRR: f32 = 4.0;

// Solved for, not picked: on violet ground a flame's own colour turns into that of a warning, and
// a lantern is the one light here that is not one.
const LANTERN: vec3<f32> = vec3<f32>(1.0, 0.70, 0.36);
const FUNGUS: vec3<f32> = vec3<f32>(0.46, 0.13, 0.42);
// what a bloom's wave is drawn in, and what it leaves on the ground behind it
const FRONT: vec3<f32> = vec3<f32>(1.35, 1.02, 1.22);
const WAKE: vec3<f32> = vec3<f32>(0.98, 0.22, 0.66);

// The noise block at `p` tiles, no finer than the pixel (`lod`), with its lattice eased away.
fn noise(p: vec3<f32>, lod: f32) -> vec4<f32> {
    let q = p * 64.0 + 0.5;
    let i = floor(q);
    let f = q - i;
    let s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return textureSampleLevel(noise_tex, noise_smp, (i + s - 0.5) / 64.0, max(lod, 0.0));
}

// The line along which a noise crosses its middle: a thread that wanders about and never breaks,
// `wide` metres to either side where the noise climbs `steep` a metre, thinner where it is steeper and
// fatter where it lies flat. (Too thin for the picture, it goes pale instead of to crumbs.)
fn thread(n: f32, steep: f32, px: f32, wide: f32) -> f32 {
    let off = abs(n - 0.5) / steep;
    let w = max(wide, px * 0.6);
    return (1.0 - smoothstep(w - px * 0.5, w + px * 0.7, off)) * wide / w;
}

const LUMA: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722);

fn hash3(v: vec3<f32>) -> vec3<f32> {
    var p = fract(v * vec3<f32>(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yxz + 33.33);
    return fract((p.xxy + p.yxx) * p.zyx);
}

// 0 below `at`, 1 above, with an edge one pixel soft however far away it is.
fn above(at: f32, x: f32, w: f32) -> f32 {
    return smoothstep(at - w, at + w, x);
}

// The two steps of the toon light, and how soft each is (config: TOON_BAND_EDGES, _SOFT).
const BAND: vec2<f32> = vec2<f32>(0.06, 0.38);
const SOFT: f32 = 0.035;

// The ground's normal, leant toward the sun or away from it until the step its light is on ends
// in a line. On a world this small a step that is soft over two degrees is an airbrushed stripe
// four metres wide, across a picture that has not another soft edge in it.
fn stepped(n: vec3<f32>, sun: vec3<f32>, torn: f32) -> vec3<f32> {
    let was = dot(n, sun);
    let x = was + torn;
    let w = fwidth(x);
    let off = x - BAND;
    let near = min(abs(off.x), abs(off.y));
    let across = n - sun * was;
    let l = length(across);
    // (nowhere near a step the light does not care which way the ground leans)
    if near > 0.12 || w >= SOFT || l < 0.1 {
        return n;
    }
    var to = x;
    if near < SOFT {
        let k = select(1.0, 0.0, abs(off.x) < abs(off.y));
        to = mix(BAND.x, BAND.y, k) + SOFT * clamp(mix(off.x, off.y, k) / max(w, 1e-5), -1.0, 1.0);
    }
    return sun * to + across / l * sqrt(1.0 - to * to);
}

// The cube the little things are laid out on (as in sky.wgsl).
fn face_of(d: vec3<f32>) -> vec3<f32> {
    let a = abs(d);
    if a.x >= a.y && a.x >= a.z {
        return vec3<f32>(atan(d.yz / a.x) * 1.27324, select(0.0, 1.0, d.x > 0.0));
    } else if a.y >= a.z {
        return vec3<f32>(atan(d.zx / a.y) * 1.27324, select(2.0, 3.0, d.y > 0.0));
    }
    return vec3<f32>(atan(d.xy / a.z) * 1.27324, select(4.0, 5.0, d.z > 0.0));
}

fn off_face(uv: vec2<f32>, face: f32) -> vec3<f32> {
    let t = tan(uv * 0.785398);
    let f = i32(face);
    let s = select(-1.0, 1.0, (f & 1) == 1);
    if f < 2 {
        return normalize(vec3<f32>(s, t.x, t.y));
    } else if f < 4 {
        return normalize(vec3<f32>(t.y, s, t.x));
    }
    return normalize(vec3<f32>(t.x, t.y, s));
}

// How hard this stretch of the world was hit, 0 to 1: most of it hardly, some of it over and
// over. Slow, and smooth, so a field of craters has an edge you can run out of.
fn hit(c: vec3<f32>) -> f32 {
    let s = sin(dot(c, vec3<f32>(6.1, 3.3, -4.9)) + 1.7) + sin(dot(c, vec3<f32>(-3.7, 7.3, 2.9)) + 0.4) + sin(dot(c, vec3<f32>(2.1, -5.3, 6.9)) + 4.0);
    return smoothstep(-0.7, 1.5, s);
}

// A craterlet, drawn: x = the shaded crescent under the sunward rim, y = the lit one across
// from it, z = the floor, w = the pale lip outside, which only a fresh one has. At most one to a
// cell, never cut by its edge. `few` and `most` = how many cells have one, where the ground was
// spared and where it was not.
fn pock(up: vec3<f32>, sun: vec3<f32>, cells: f32, few: f32, most: f32, size: f32, px: f32, wobble: f32) -> vec4<f32> {
    // (too far off for the biggest of them)
    if px > size * 0.6 {
        return vec4<f32>(0.0);
    }
    let f = face_of(up);
    let cell = floor((f.xy * 0.5 + 0.5) * cells);
    let h = hash3(vec3<f32>(cell, f.z * 17.0 + cells) + 3.1);
    if h.z > most {
        return vec4<f32>(0.0);
    }
    let c = off_face((cell + 0.32 + 0.36 * h.xy) / cells * 2.0 - 1.0, f.z);
    // (nor could the widest there is reach here: most of any cell is plain ground)
    let off = (up - c) * ground.world.x;
    if dot(off, off) > 3.24 * size * size {
        return vec4<f32>(0.0);
    }
    let keep = mix(few, most, hit(c));
    if h.z > keep {
        return vec4<f32>(0.0);
    }
    // small ones are the most of them
    let big = h.z / keep;
    let rho = size * (0.36 + 0.64 * big * big);
    let q = off / rho;
    let t = length(q) * (1.0 + wobble);
    let fade = 1.0 - smoothstep(0.22, 0.6, px / rho);
    if t > 1.5 || fade <= 0.0 {
        return vec4<f32>(0.0);
    }
    let w = clamp(px / rho, 0.02, 0.5);
    // how far the light leans across it (a little even at noon, half the crater near dusk)
    let across = sun - up * dot(sun, up);
    let lean = across * max(0.40, 0.17 / max(length(across), 0.02));
    // how long ago: one in four is new, and the oldest are nearly rubbed out
    let age = fract(h.x * 7.31 + h.y * 3.17 + 0.11);
    let worn = 1.0 - 0.62 * smoothstep(0.35, 1.0, age);
    let inside = 1.0 - above(1.0, t, w);
    let shade = inside * above(0.96, length(q + lean) * (1.0 + wobble), w) * worn;
    let lit = inside * above(0.97, length(q - lean) * (1.0 + wobble), w) * worn;
    // the lip is one stroke of a dry brush, and from further off than that it is not worth drawing
    let side = dot(q, lean) / max(t, 0.01);
    let fresh = step(age, 0.27) * (1.0 - smoothstep(0.05, 0.16, px / rho));
    let lip = (1.0 - inside) * (1.0 - above(1.0 + 0.46 * max(side, 0.0), t, w)) * step(0.05, side) * fresh;
    return vec4<f32>(shade, lit, inside * worn, lip) * fade;
}

// Standing water: how far inside its bank we are, m (below zero: dry land). Everything else on
// the ground has a torn edge; water lies smooth, in a few lobes, longer than it is wide. At most
// one to a cell, and only as big as the dry ground round its middle has room for: a pool cut off
// by a seam or a rim looks like cut paper.
fn pool(up: vec3<f32>, cells: f32, keep: f32, size: f32, px: f32) -> f32 {
    let f = face_of(up);
    let cell = floor((f.xy * 0.5 + 0.5) * cells);
    let h = hash3(vec3<f32>(cell, f.z * 17.0 + cells) + 7.7);
    if h.z > keep {
        return -1.0;
    }
    let c = off_face((cell + 0.42 + 0.16 * h.xy) / cells * 2.0 - 1.0, f.z);
    let q = (up - c) * ground.world.x;
    let reach = 1.75 * (size + px);
    if dot(q, q) > reach * reach {
        return -1.0;
    }
    let there = textureSampleLevel(paint_tex, paint_smp, c, 0.0);
    // (and nobody puts a front door in a puddle)
    let doorstep = length(c - ground.door.at.xyz) * ground.world.x - 5.0;
    let room = min(min(min(abs(seam_at(c).x), 3.0) - 0.8, (there.g - 0.5) * 16.0 - 1.0), doorstep) / 1.72;
    let rho = min(size * (0.5 + 0.5 * h.z / keep), room);
    if rho < 0.5 {
        return -1.0;
    }
    let t = normalize(cross(c, hash3(h.zxy * 91.0) - 0.5));
    let v = vec2<f32>(dot(q, t) * 0.74, dot(q, cross(c, t)) * 1.22);
    let turn = atan2(v.y, v.x);
    let lobes = 1.0 + 0.17 * sin(turn * 3.0 + h.x * 6.2832) + 0.10 * sin(turn * 5.0 + h.y * 6.2832);
    return rho - length(v) / lobes;
}

// What stars there are where the water looks: a few round ones, each going at its own pace.
fn mirrored(d: vec3<f32>) -> f32 {
    let f = face_of(d);
    let g = (f.xy * 0.5 + 0.5) * 24.0;
    let h = hash3(vec3<f32>(floor(g), f.z * 11.0) + 5.3);
    let size = 0.05 + 0.07 * h.z * h.z;
    let off = length(fract(g) - 0.25 - 0.5 * h.xy);
    return step(fract(h.z * 7.7), 0.55) * (1.0 - smoothstep(size * 0.5, size, off)) * (0.65 + 0.35 * sin(globals.time * (0.8 + 1.7 * h.x) + h.y * 6.2832));
}

// The direction through the middle of `d`'s texel, on a cube of `n` to a side: what to ask for,
// where a mixture of two texels means nothing.
fn middle(d: vec3<f32>, n: f32) -> vec3<f32> {
    let a = abs(d);
    let m = max(a.x, max(a.y, a.z));
    let q = d / m;
    return select((floor((q * 0.5 + 0.5) * n) + 0.5) / n * 2.0 - 1.0, sign(q), a >= vec3<f32>(m));
}

// The nearest seam in the crust: x = metres to it, one way less than nothing and the other way
// more; y = how much further off the third plate is, m (nothing, where three seams meet).
fn seam_at(up: vec3<f32>) -> vec2<f32> {
    let who = textureSampleLevel(crust_tex, paint_smp, middle(up, 128.0), 0.0) * 255.0 + 0.5;
    var a = vec2<f32>(-2.0, 0.0);
    var b = a;
    var third = -2.0;
    for (var i = 0; i < 4; i++) {
        let id = floor(who[i]);
        let c = dot(up, ground.plates[i32(id)].xyz);
        if c > a.x {
            third = b.x;
            b = a;
            a = vec2<f32>(c, id);
        } else if c > b.x {
            third = b.x;
            b = vec2<f32>(c, id);
        } else {
            third = max(third, c);
        }
    }
    return vec2<f32>((a.x - b.x) * select(-1.0, 1.0, a.y < b.y), b.x - third) * ground.plates[0].w;
}

// The light of the door on the ground, as the paint would have it: `drawn` = how much of a light the
// paint here shows, `sunny` = how much of it the sun leaves over.
const COLD: vec3<f32> = vec3<f32>(0.34, 0.50, 0.92);
const HEARTH: vec3<f32> = vec3<f32>(1.32, 0.90, 0.40);
const NOTE: vec3<f32> = vec3<f32>(1.55, 1.20, 0.66);
fn at_the_door(up: vec3<f32>, px: f32, torn: f32, drawn: f32, sunny: f32) -> vec3<f32> {
    let d = ground.door;
    if d.at.w < 0.0 {
        return vec3<f32>(0.0);
    }
    var light = vec3<f32>(0.0);
    let c = dot(up, d.at.xyz);
    // metres from its foot, to its right and out in front
    let q = (up - d.at.xyz * c) * ground.world.x;
    let w = clamp(px, 0.02, 0.8);
    if c > 0.0 && dot(q, q) < 240.0 {
        let p = vec2<f32>(dot(q, cross(d.at.xyz, d.way.xyz)), dot(q, d.way.xyz));
        // under the lamp: two flat steps, a little longer than they are wide
        let r = length((p - vec2<f32>(0.05, 1.9)) * vec2<f32>(1.0, 0.86)) + torn * 0.55;
        let pool = 0.17 * (1.0 - above(3.9, r, w)) + 0.23 * (1.0 - above(2.2, r, w));
        light += mix(COLD, LANTERN, d.rung.w) * pool * d.at.w;
        // out of the gap: from the edge of the door, straight ahead and a good deal to the left
        let gap = d.way.w;
        if gap > 0.01 && p.y > 0.0 {
            let right = 0.63 + 0.05 * p.y - p.x;
            let left = p.x - (0.63 - gap - (0.16 + 0.5 * gap) * p.y);
            let side = min(right, left) + torn * 0.07 * p.y;
            let far = p.y + torn * 0.8;
            // (it runs out, step by step: a light has no hem)
            let steps = 0.20 * (1.0 - above(13.2, far, w)) + 0.26 * (1.0 - above(10.0, far, w)) + 0.32 * (1.0 - above(7.4, far, w))
                + 0.38 * (1.0 - above(5.0, far, w)) + 0.42 * (1.0 - above(2.5, far, w));
            light += HEARTH * steps * above(0.0, side, w) * clamp(gap * 8.0, 0.0, 1.0);
        }
    }
    // the bell, going round, the way a sound is drawn: a line with a torn edge, two more behind it, each
    // of them thinner and fainter than the last, and no more than a breath of light in between
    let away = acos(clamp(c, -1.0, 1.0)) * ground.world.x;
    for (var i = 0; i < 2; i++) {
        let head = d.rung[i];
        if head >= 0.0 {
            let back = head * ground.world.x - away + torn * 0.5;
            if back > -1.0 && back < 11.0 {
                let line = (1.0 - above(0.46, back, w)) * above(0.0, back, w)
                    + 0.56 * (1.0 - above(1.94, back, w)) * above(1.60, back, w)
                    + 0.30 * (1.0 - above(3.36, back, w)) * above(3.12, back, w);
                let wash = 0.13 * (1.0 - above(3.4, back, w)) * above(0.0, back, w);
                light += (NOTE * line + LANTERN * wash) * d.rung.z / max(drawn * sunny, 0.2);
            }
        }
    }
    return light * drawn * sunny;
}

struct Laid {
    // the paint the light falls on, and what comes up out of the ice whether it does or not
    col: vec3<f32>,
    air: vec3<f32>,
}

// One of the lines of a rink, metres off its middle and to its ends; sharp however near.
fn ruled(off: f32, wide: f32, px: f32) -> f32 {
    let w = max(wide, px * 0.5);
    return (1.0 - smoothstep(w - px * 0.5, w + px * 0.5, abs(off))) * wide / w;
}

// BRRRR-9's ice: the sky lies on it, the way it lies on a lake nobody has breathed on. It is asked for
// where a ray would go that this bit of ice throws back, and it is the same sky (heavens.wgsl). Look
// straight down and one sees into it instead: cracks, and things further down that went through before
// anybody looked after this ice.
fn on_the_ice(p: vec3<f32>, up: vec3<f32>, n: vec3<f32>, sun: vec3<f32>, burning: f32, own: vec3<f32>, broad: vec4<f32>, brush: vec4<f32>, grain: vec4<f32>, px: f32) -> Laid {
    let ice = ground.ice;
    // (what drifts and what waves goes by the clock here: the sky is told every frame, this is not)
    var heaven = ice.heaven;
    heaven.ink.w = globals.time * heaven.stars.z;
    heaven.aurora.y = globals.time * heaven.stars.w;
    let good = ice.low.w;
    let perfect = ice.night.w;
    let black = ice.mids[0].w;
    let to = view.world_position.xyz - p;
    let away = length(to);
    let eye = to / away;
    // a lake is as flat as the world is round; what little it is not makes the picture on it swim, and
    // where many have skated it is dull
    let rough = (brush.rgb - 0.5) * mix(0.040, 0.008, max(perfect, black)) + (grain.rgb - 0.5) * 0.010 * (1.0 - perfect);
    let flat_ = normalize(mix(up, n, 0.62) + rough);
    let down = max(dot(eye, flat_), 0.02);
    var back = reflect(-eye, flat_);
    // (what it throws back goes up, or the ground would lie in the ice)
    let climb = max(dot(back, up), 0.015);
    back = normalize(back + up * (climb - dot(back, up)));

    // ---- the sky in it
    let high = dot(up, sun);
    let day = burning * smoothstep(-0.20, 0.30, high);
    var paint = vec4<f32>(heaven.ink.rgb, 0.3);
    if good > 0.75 {
        paint = deep_sky(noise_tex, noise_smp, heaven, back);
    } else {
        // (its broad strokes, out of the brush that is wet anyway)
        paint = vec4<f32>(mix(paint.rgb, heaven.paint[1].rgb, smoothstep(0.45, 0.60, broad.b) * 0.8), 0.3);
    }
    var sky = paint.rgb;
    let haze = 1.0 - exp(-0.075 / (climb + 0.02));
    let clear = (1.0 - 0.55 * day) * (1.0 - smoothstep(0.35, 0.75, haze));
    if clear > 0.02 {
        let face = face_of(back);
        // (a star in the ice is a little bigger than the one it is of: it lies nearer, and is smeared)
        let s = clamp(px / max(away, 1.0) * 1.5, 0.0016, 0.006);
        let many = heaven.stars.x * (0.45 + 1.35 * paint.w);
        var light = star_layer(back, face, 21.0, 0.36 * many, s * 1.1, false);
        light += star_layer(back, face, 8.0, 0.17 * many, s * 1.45, true) * 1.3;
        sky = mix(sky, vec3<f32>(1.0), clamp(light * clear * (1.35 + 0.3 * black), vec3<f32>(0.0), vec3<f32>(1.0)));
    }
    if heaven.aurora.x > 0.0 {
        sky = northern_lights(noise_tex, noise_smp, heaven, back, select(1, 3, good > 0.75), sky);
    }
    let air_ = mix(ice.night.rgb, mix(ice.high.rgb, ice.low.rgb, smoothstep(0.30, 0.85, haze)), day);
    sky = mix(sky, air_, clamp(haze * (1.0 - 0.7 * black), 0.0, 1.0));
    // the sun lies on it as a road
    let glare = dot(back, sun);
    let ws = max(fwidth(glare), 0.0006);
    let road = above(0.9978, glare, ws) * 0.30 + above(0.9993, glare, ws) * 0.70;
    sky = mix(sky, vec3<f32>(1.0, 0.99, 0.95), road * burning * smoothstep(-0.05, 0.05, high));

    // ---- and what is in the ice: the ray goes on, bent, and comes out somewhere else further down
    let in_ = refract(-eye, flat_, 0.76);
    let drop = max(-dot(in_, up), 0.45);
    let there = normalize(p + in_ * (5.5 / drop));
    let shape = (textureSampleLevel(paint_tex, paint_smp, there, 0.0).b - 0.5) * 6.0;
    let seen = smoothstep(0.10, 0.50, down) * (1.0 - black * 0.4);
    let wd = max(px * 1.4, 0.10);
    let inside = above(0.0, shape, wd) * seen;
    // it is deep in there, and it is not dark all the way down
    var body = mix(own * 0.30, own * 0.46, smoothstep(0.40, 0.66, broad.g + (brush.r - 0.5) * 0.10));
    body = mix(body, own * vec3<f32>(0.10, 0.17, 0.24), inside);
    body = mix(body, own * 1.05, above(0.0, 0.16 - abs(shape + 0.02), wd) * seen * 0.55);

    // how much of either: one looks into it at one's feet and along it at the horizon
    let shut = pow(1.0 - down, 3.0);
    let k = clamp(mix(0.66, 0.97, shut) + 0.10 * black, 0.0, 1.0) * (1.0 - 0.55 * inside);

    var col = body * (1.0 - k * mix(0.80, 0.52, day));
    var white = 0.0;
    // white cracks that go down like a pane of glass, and a second lot under them
    let fine = 1.0 - smoothstep(0.05, 0.22, px);
    if fine > 0.0 && black < 0.98 {
        let crack = thread(brush.b, 0.115, px, 0.030) * above(0.50, broad.a, 0.05) * smoothstep(0.35, 0.6, grain.g + 0.25);
        let below = thread(brush.g + (dot(eye, vec3<f32>(0.3, 0.5, -0.4)) - 0.2) * 0.012, 0.115, px, 0.060) * above(0.52, broad.r, 0.05);
        white = max(crack * 0.75, below * 0.26) * fine * (1.0 - black);
        // strings of bubbles that never got out
        let g = p * 1.9;
        let cell = floor(g);
        let h = hash3(cell + 0.5);
        let bub = length(fract(g) - 0.25 - 0.5 * h);
        white = max(white, (1.0 - above(0.05 + 0.07 * h.x, bub, max(px * 1.9, 0.02))) * step(h.z, 0.20) * above(0.52, broad.b, 0.03) * 0.55 * fine * (1.0 - black));
    }

    // ---- somebody marked it out, once
    var line = vec4<f32>(0.0);
    for (var i = 0; i < 2; i++) {
        let mid = ice.mids[i].xyz;
        let c = dot(up, mid);
        if c > 0.88 {
            let q = vec2<f32>(dot(up, ice.ways[i].xyz), dot(up, cross(mid, ice.ways[i].xyz))) * ground.world.x / c;
            let v = abs(q) - vec2<f32>(12.0, 2.0);
            let off = length(max(v, vec2<f32>(0.0))) + min(max(v.x, v.y), 0.0) - 9.0;
            if off < 0.0 {
                let worn = 0.62 + 0.38 * above(0.42, grain.b * 0.6 + brush.b * 0.4, 0.04);
                let red = max(ruled(q.x, 0.15, px), ruled(abs(q.x) - 16.5, 0.05, px) * step(abs(q.y), 9.5));
                let blue = ruled(abs(q.x) - 6.4, 0.15, px);
                // the goalkeeper's own patch, and four dots to begin at
                let crease = length(vec2<f32>(abs(q.x) - 16.5, q.y * 0.62));
                let patch_ = (1.0 - above(1.9, crease, max(px, 0.02))) * step(abs(q.x), 16.5);
                let dot_ = 1.0 - above(0.32, length(abs(q) - vec2<f32>(9.6, 5.2)), max(px, 0.02));
                line = vec4<f32>(vec3<f32>(0.95, 0.42, 0.38) * max(red, dot_) + vec3<f32>(0.30, 0.62, 0.92) * max(blue, patch_ * 0.75), max(max(red, blue), max(patch_ * 0.55, dot_)));
                line *= worn * (1.0 - 0.8 * black);
            }
        }
    }

    // ---- and once it opened its eye
    if ice.eye.w > 0.0 {
        let deep = normalize(p + in_ * (13.0 / drop));
        let mid = ice.eye.xyz;
        let q3 = (deep - mid * dot(deep, mid)) * ground.world.x;
        if dot(deep, mid) > 0.7 {
            let long = ice.gaze.w;
            let look = ice.gaze.xyz - mid * dot(ice.gaze.xyz, mid);
            // its corners lie across the way it was first looked at from: always the same two
            let ax = normalize(cross(mid, vec3<f32>(0.31, 0.22, 0.92)));
            let ay = cross(mid, ax);
            let q = vec2<f32>(dot(q3, ax), dot(q3, ay)) / long + (brush.rg - 0.5) * 0.02;
            let lids = 0.52 * (1.0 - 3.2 * q.x * q.x);
            let soft = max(px / long * 1.5, 0.012);
            let open = above(0.0, lids * ice.eye.w - abs(q.y), soft) * step(abs(q.x), 0.56);
            let turned = vec2<f32>(dot(look, ax), dot(look, ay));
            let aim = turned / max(length(turned), 0.001) * min(length(turned) * 0.55, 0.17) * vec2<f32>(1.0, 0.75);
            let o = q - aim;
            let r = length(o);
            let rays = noise(vec3<f32>(o / max(r, 0.01) * 0.30, r * 0.16) + 0.4, 0.0);
            var c = mix(vec3<f32>(0.10, 0.30, 0.30), vec3<f32>(0.62, 0.92, 0.70), above(0.47 + 0.6 * (r - 0.10), rays.r, 0.07));
            c = mix(c, vec3<f32>(0.05, 0.16, 0.19), above(0.205, r, soft));
            c = mix(vec3<f32>(0.93, 0.99, 0.74), c, above(0.115, r + (rays.g - 0.5) * 0.05, soft * 2.0));
            // (nothing is as black as what it sees with; it is a slot, like a goat's)
            c = mix(vec3<f32>(0.004, 0.012, 0.016), c, above(1.0, length(o / vec2<f32>(0.125, 0.044)), soft * 9.0));
            let ball = mix(vec3<f32>(0.25, 0.45, 0.44), vec3<f32>(0.10, 0.22, 0.25), smoothstep(0.2, 0.5, abs(q.x)));
            c = mix(c, ball, above(0.235, r, soft));
            c = mix(c, vec3<f32>(0.03, 0.10, 0.12), above(-0.055, abs(q.y) - lids * ice.eye.w, soft * 2.0));
            // a light that is not a lamp's, all round it
            let glow = exp(-dot(q, q) * 5.0) * ice.eye.w;
            sky = mix(sky, vec3<f32>(0.10, 0.42, 0.38), glow * 0.38);
            sky = mix(sky, c, open * 0.93);
            col = mix(col, vec3<f32>(0.0), open);
        }
    }

    var out: Laid;
    let light = ungrade(sky, ice.heaven.grade.xy) * k;
    let over = clamp(white + line.a, 0.0, 1.0);
    col = mix(col, line.rgb / max(line.a, 0.001) * 0.9, line.a * 0.85);
    col = mix(col, vec3<f32>(0.88, 0.96, 1.0), white);
    out.col = col;
    out.air = light * (1.0 - over * 0.72);
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xyz;
    let far = length(p);
    let up = p / far;
    let radius = ground.world.x;
    let alt = far - radius;
    let kind = ground.world.y;
    // metres a pixel covers, the long way
    let px = max(length(dpdx(p)), length(dpdy(p)));

    // the sun is whichever light throws shadows
    var sun = up;
    var burning = 0.0;
    for (var i = 0u; i < lights.n_directional_lights; i++) {
        if (lights.directional_lights[i].flags & 1u) != 0u {
            sun = lights.directional_lights[i].direction_to_light.xyz;
            // (one or nothing; and in an eclipse, for half a second, on its way from one to the other)
            burning = clamp(lights.directional_lights[i].color.g / 600.0, 0.0, 1.0);
        }
    }

    let paint = textureSample(paint_tex, paint_smp, up);
    // (64 texels to a block 34, 9.7 and 3.1 m across)
    let lod = log2(px) + vec3<f32>(0.9125, 2.7220, 4.3677);
    let broad = noise(p / 34.0 + 0.37, lod.x);
    let brush = noise(p.yzx / 9.7 + broad.xyz * 0.10, lod.y);
    let grain = noise(p.zxy / 3.1, lod.z);
    // every contour below is torn by the same two brushes
    let tear = (broad.g - 0.5) * 0.9 + (brush.r - 0.5) * 0.7 + (grain.r - 0.5) * 0.16;

    // ---- the flat tones (torn, but for the worlds whose paint says exactly where each one ends)
    let hold = select(1.0, 0.22, kind > DARK);
    let f = paint.r + ((broad.r - 0.5) * 0.42 + (brush.g - 0.5) * 0.16) * hold;
    let wf = clamp(fwidth(f) * 0.8, 0.002, 0.2);
    var col = ground.tones[0].rgb;
    col = mix(col, ground.tones[1].rgb, above(ground.tones[1].w, f, wf));
    col = mix(col, ground.tones[2].rgb, above(ground.tones[2].w, f, wf));
    col = mix(col, ground.tones[3].rgb, above(ground.tones[3].w, f, wf));
    var glow = 0.0;
    var air = vec3<f32>(0.0);
    // how far everything that lives here has opened, and how bright it is, times what it always is
    let bloom = life_now(ground.bloom, globals.time);
    let open = bloom.from_.w;
    var live = 1.0;
    if open > 0.0 {
        live = mix(1.0, 2.1 * bloom.life.x * (1.0 - spent(gone_by(bloom, up, 0.0), broad.g)), open);
    }

    // ---- holes: darker by steps the further in, and a drawn line where the ground lets go
    let edge = (paint.g - 0.5) * 16.0;
    let we = clamp(px, 0.03, 1.5);
    let deep = edge + tear * 0.9;
    if edge < 7.5 {
        col = mix(col, ground.tones[1].rgb, 1.0 - above(-0.9, deep, we));
        col = mix(col, ground.tones[0].rgb, 1.0 - above(-3.4, deep, we));
        let line = 1.0 - above(0.20 + 0.10 * (brush.g - 0.5), abs(edge + 0.05), we);
        col = mix(col, ground.lip.rgb, line * 0.9 * (1.0 - smoothstep(0.5, 1.6, px)));
    }

    if kind == MOON {
        // dust thrown out of the big ones: broken strokes you can see from space
        let ray = paint.b + tear * 0.34 - 0.05;
        let wr = clamp(fwidth(ray) * 0.8, 0.01, 0.3);
        col = mix(col, ground.tones[3].rgb, above(0.5, ray, wr) * step(-0.6, edge) * 0.80);
        col = mix(col, ground.lip.rgb, above(0.86, ray, wr) * step(0.1, edge) * 0.45);
    } else if kind == MARS {
        // strata, wherever the ground stands up enough to show them
        let steep = 1.0 - dot(normalize(in.world_normal), up);
        let lay = alt * 1.75 + (broad.r - 0.5) * 2.2 + (brush.r - 0.5) * 0.5;
        let which = hash3(vec3<f32>(floor(lay), 7.0, 3.0));
        var band = mix(ground.tones[1].rgb, ground.tones[0].rgb, step(0.42, which.x));
        band = mix(band, ground.tones[3].rgb, step(0.70, which.x));
        let seam = min(fract(lay), 1.0 - fract(lay));
        band = mix(ground.pit.rgb, band, above(0.05, seam, clamp(fwidth(lay) * 0.8, 0.004, 0.5)));
        let bare = steep + tear * 0.012 + (grain.g - 0.5) * 0.010;
        col = mix(col, band, above(0.055, bare, clamp(fwidth(bare) * 0.8, 0.0006, 0.02)) * (1.0 - smoothstep(0.25, 0.8, px)));
        // the wind has combed the flats
        let comb = dot(p, vec3<f32>(0.62, 0.35, -0.70)) * 1.15 + broad.r * 5.0 + brush.r * 1.3;
        let rows = abs(fract(comb) - 0.5) * 2.0;
        let open = broad.b + (brush.g - 0.5) * 0.3;
        let where_ = above(0.60, open, clamp(fwidth(open), 0.004, 0.05)) * (1.0 - above(0.03, steep, 0.01));
        col = mix(col, ground.tones[1].rgb, above(0.72, rows, clamp(px * 2.4, 0.03, 0.6)) * where_ * (1.0 - smoothstep(0.12, 0.34, px)) * 0.8);
        // the frosted pole, and the blue shadow of its edge
        let cap = paint.b + tear * 0.13;
        let wc = clamp(fwidth(cap) * 0.8, 0.004, 0.2);
        col = mix(col, vec3<f32>(0.42, 0.50, 0.66), above(0.465, cap, wc));
        col = mix(col, vec3<f32>(0.90, 0.93, 0.95), above(0.50, cap, wc));
    } else if kind == DARK {
        // eyes: a pale white, a ringed iris with its rays, and nothing in the middle
        let iris = paint.b + (brush.r - 0.5) * 0.02;
        let wi = clamp(fwidth(iris) * 0.8, 0.004, 0.1);
        if edge < 0.5 {
            let lid = 1.0 - above(-0.35, edge, we);
            var eye = mix(ground.tones[2].rgb, ground.tones[3].rgb, above(0.30, iris + tear * 0.05, wi));
            let ring = above(0.50, iris, wi);
            let fan = above(0.52, brush.b * 0.5 + grain.r * 0.5, 0.05);
            eye = mix(eye, mix(ground.glow.rgb * 0.35, ground.glow.rgb * 0.62, fan), ring);
            eye = mix(eye, ground.pit.rgb * 0.5, ring * (1.0 - above(0.545, iris, wi)));
            eye = mix(eye, ground.pit.rgb * 0.35, above(0.76, iris, wi));
            col = mix(col, eye, lid);
            glow += 0.30 * lid * ring * above(0.545, iris, wi) * (1.0 - above(0.76, iris, wi)) * (0.55 + 0.45 * fan);
        }
        // the crust's seams: burnt black either side, and something alive down the middle. A vein
        // wanders a little off its seam (but not where three of them have to meet), swells and
        // thins, and stops in a point; beads of it run along the inside
        let seam = seam_at(up);
        let ws = clamp(px, 0.008, 1.0);
        let dry = step(0.2, edge);
        let off = abs(seam.x + ((brush.r - 0.5) * 0.62 + (grain.r - 0.5) * 0.12) * min(seam.y, 1.0));
        col = mix(col, ground.pit.rgb, (1.0 - above(0.62 + tear * 0.24, abs(seam.x), ws)) * step(0.0, edge));
        let beat = sin(globals.time * 0.8 + broad.r * 14.0);
        // (and he comes down on whole crust)
        let home = select(smoothstep(4.5, 7.0, length(p.xz)), 1.0, p.y < 0.0);
        let wide = (0.055 + 0.15 * broad.g) * smoothstep(0.37, 0.52, broad.r) * (1.0 + 0.13 * beat) * home;
        let there = clamp(wide / ws * 1.5, 0.0, 1.0) * dry;
        let vein = (1.0 - above(wide, off, ws)) * there;
        let run = fract(broad.r * 7.0 + broad.b * 6.0 + brush.g * 0.8 - globals.time * 0.11);
        let bead = above(0.52, run, clamp(fwidth(run), 0.004, 0.3)) * (1.0 - above(0.97, run, 0.01));
        let core = (1.0 - above(wide * mix(0.26, 0.56, bead), off, ws)) * there;
        glow += (vein * 0.50 + core * 0.62) * live;
        if open > 0.0 {
            // a bloom: roots as fine as hair come creeping out of the veins over the crust, and glow.
            // (The middle of a plate stays as it is: that is what one has to read warnings on)...
            let far = abs(seam.x) / (0.2 + open * (1.3 + 3.6 * broad.b));
            let creep = (1.0 - smoothstep(0.15, 1.0, far)) * dry;
            let root = thread(brush.b, 0.22, px, 0.055) * (1.0 - smoothstep(0.10, 0.34, px));
            let hair = thread(grain.g, 0.70, px, 0.018) * (1.0 - smoothstep(0.03, 0.09, px));
            glow += (root * (0.14 + 0.24 * creep) + hair * 0.11) * live * creep;
            // ...until the wave has been: a white line with a torn edge, and flat bands of its light
            // that run after it
            let back = gone_by(bloom, up, tear * 1.3).x * bloom.life.z;
            if back > -1.0 && back < 14.0 {
                let wb = clamp(px, 0.03, 1.2);
                let wash = 0.30 * (1.0 - above(2.1, back, wb)) + 0.20 * (1.0 - above(5.6, back, wb)) + 0.12 * (1.0 - above(12.0, back, wb));
                let drawn = 0.45 + 0.55 * dot(col, LUMA) / dot(ground.tones[2].rgb, LUMA);
                air += (FRONT * (1.0 - above(0.42, back, wb)) + WAKE * wash * drawn) * above(0.0, back, wb) * open;
            }
        }
        // Standing water, or something like it. The engine's own shine smears a grey over it and
        // burns out against a low sun, so it is drawn like all the rest, in flat steps. What it
        // shows is the air, which is as bright in the shade as out of it: so that is a glow, and
        // goes down with the sun. (Never darker than dry ground, or it is a hole to fall into.)
        // The sun itself lies on it only where the sun gets to.
        let deep = pool(up, 11.0, 0.55, 1.3, px);
        let water = smoothstep(-0.6, 0.6, deep / max(px, 0.004)) * ground.world.z;
        let eye = normalize(view.world_position.xyz - p);
        let ripple = (brush.g - 0.5) * 0.10 + (grain.r - 0.5) * 0.05;
        let low = 1.0 - dot(eye, up) + ripple;
        let sunny = dot(normalize(eye + sun), up) + ripple * 0.4;
        let wl = max(fwidth(low), 0.002);
        let wsun = max(fwidth(sunny), 0.002);
        let fall = vec2<f32>(dpdx(deep), dpdy(deep));
        // (nearly all of the ground is dry)
        if water > 0.0 {
            let flash = above(0.955, sunny, wsun);
            // the far bank catches the light, with one stroke of it lying on the water; the near
            // one stands in its own shadow; and a bank that runs straight away from us has neither
            let fine = 1.0 - smoothstep(0.03, 0.09, px);
            let facing = fall.y / max(length(fall), 1e-5);
            let line = (1.0 - above(0.08, deep, max(px, 0.015))) * fine;
            let lit_bank = line * smoothstep(0.15, 0.55, facing);
            let dark_bank = line * smoothstep(0.15, 0.55, -facing);
            let gleam = (1.0 - above(0.035, abs(deep - 0.28), max(px, 0.01))) * above(0.44, brush.r, 0.02) * smoothstep(0.35, 0.60, facing) * fine;
            var bed = mix(ground.pit.rgb * 0.7, ground.tones[3].rgb, flash);
            bed = mix(bed, ground.lip.rgb, max(above(0.986, sunny, wsun), lit_bank));
            bed = mix(bed, ground.pit.rgb * 0.5, dark_bank);
            col = mix(col, bed, water);
            let day = burning * smoothstep(-0.25, 0.35, dot(sun, up));
            air = ground.lip.rgb * vec3<f32>(0.36, 0.085, 0.42) * mix(0.62, 1.0, above(0.66, low, wl));
            air = mix(air, ground.lip.rgb * vec3<f32>(0.55, 0.42, 0.62), gleam) * mix(0.40, 1.0, day);
            // (and by night the stars are in it)
            air += ground.lip.rgb * mirrored(reflect(-eye, normalize(up + (brush.rgb - 0.5) * 0.02))) * (1.0 - smoothstep(0.0, 0.25, day));
            air *= water * (1.0 - flash) * (1.0 - lit_bank) * (1.0 - dark_bank);
        }
    }

    // ---- the ice. (All of that was only how deep it is; nothing below is for it.)
    var icy = 0.0;
    if kind == BRRRR && ground.ice.low.w > 0.0 {
        let deep = f - 0.5;
        icy = 1.0 - above(0.0, deep, wf);
        if icy > 0.0 {
            let laid = on_the_ice(p, up, normalize(in.world_normal), sun, burning, mix(ground.tones[1].rgb, col, 0.30), broad, brush, grain, px);
            // (snow has an edge with a shadow under it)
            let brink = 1.0 - smoothstep(0.0, 0.018, -deep);
            col = mix(col, laid.col * (1.0 - 0.45 * brink), icy);
            air = laid.air * icy * (1.0 - 0.5 * brink);
        }
        // blown into waves, each with its blue side away from the light
        let comb = dot(p, vec3<f32>(0.52, -0.31, 0.79)) * 0.9 + broad.r * 4.0 + brush.r * 1.6;
        let rows = abs(fract(comb) - 0.5) * 2.0;
        let shade = above(0.66, rows, clamp(fwidth(comb) * 1.6, 0.03, 0.6)) * above(0.50, broad.b, 0.03) * (1.0 - smoothstep(0.15, 0.5, px));
        col = mix(col, ground.tones[2].rgb, (shade * 0.55 + (1.0 - smoothstep(0.0, 0.05, deep)) * 0.35) * (1.0 - icy));
        // floodlight: four lamps make a cold pool with a hand-cut edge
        let lamp = textureSampleLevel(lamp_tex, paint_smp, up, 0.0).r;
        if lamp > 0.0 {
            let a = lamp + (brush.b - 0.5) * 0.13 * (1.0 - lamp);
            let w = max(px * 0.12, 0.004);
            let much = 0.10 * smoothstep(0.10 - w, 0.10 + w, a) + 0.13 * smoothstep(0.42 - w, 0.42 + w, a) + 0.12 * smoothstep(0.72 - w, 0.72 + w, a);
            let sunny = 1.0 - 0.85 * burning * smoothstep(0.0, 0.25, dot(up, sun));
            air += vec3<f32>(0.72, 0.95, 1.0) * much * ground.ice.high.w * sunny * mix(1.0, 0.30, icy);
        }
    }

    // ---- small things: craterlets in three sizes, grit, and a few cracks
    let turn = mat3x3<f32>(0.36, 0.48, -0.8, -0.8, 0.6, 0.0, 0.48, 0.64, 0.6);
    let quiet = select(1.0, 0.0, kind > MARS);
    if kind <= MARS {
        let wob = (grain.g - 0.5) * 0.16;
        var small = pock(turn * up, turn * sun, 9.0, 0.10, 0.34, 2.5, px, (brush.g - 0.5) * 0.22 + wob * 0.4) * step(2.8, edge);
        small = max(small, pock(up, sun, 19.0, 0.05, 0.82, 1.15, px, wob) * step(1.0, edge));
        small = max(small, pock(turn * turn * up, turn * turn * sun, 47.0, 0.04, 0.74, 0.46, px, wob));
        col = mix(col, col * 0.90, small.z);
        col = mix(col, ground.pit.rgb, small.x * 0.85);
        col = mix(col, ground.tones[3].rgb, small.y * 0.80);
        col = mix(col, ground.lip.rgb, small.w * 0.85);
    }
    let near = (1.0 - smoothstep(0.03, 0.10, px)) * (1.0 - icy);
    if near > 0.0 {
        // grit gathers in drifts
        let grit = (1.0 - above(0.10 + 0.08 * brush.g, grain.b, 0.03)) * step(0.45, broad.b);
        col = mix(col, ground.pit.rgb, grit * 0.55 * near);
        let crack = (1.0 - above(0.035, brush.a, clamp(px * 0.6, 0.01, 0.1))) * above(0.62, broad.a + (brush.b - 0.5) * 0.2, 0.03);
        col = mix(col, ground.pit.rgb, crack * 0.8 * near * quiet);
    }
    // the dust lies deeper in the hollows, and is worn off the crests
    let hollow = paint.a - 0.5 + (brush.r - 0.5) * 0.05 + (grain.r - 0.5) * 0.045;
    let wd = clamp(fwidth(hollow) * 0.8, 0.0015, 0.05);
    if kind <= MARS {
        col = mix(col, col * vec3<f32>(0.80, 0.80, 0.88), above(0.13, hollow, wd));
        col = mix(col, mix(col, ground.lip.rgb, 0.55), above(0.13, -hollow, wd));
    } else {
        // (the raised edge of a plate catches what light there is)
        col = mix(col, mix(col, ground.tones[3].rgb, 0.7), above(0.11, -hollow, wd) * step(0.0, edge) * (1.0 - icy));
    }

    // ---- lamplight. What a lamp shows is the ground, so it is the paint that gets brighter: two
    // flat steps, with a hand-cut edge that a flame keeps moving. In full sun it is next to nothing
    if kind == DARK {
        let lamp = textureSampleLevel(lamp_tex, paint_smp, up, 0.0).rg;
        if max(lamp.r, lamp.g) > 0.0 {
            let a = lamp + (brush.b - 0.5) * 0.17 * (1.0 - lamp) + 0.012 * sin(globals.time * 5.3) * sin(globals.time * 3.1);
            let w = vec2<f32>(max(px * 0.2, 0.004));
            let k = 0.22 * smoothstep(0.11 - w, 0.11 + w, a) + 0.26 * smoothstep(0.51 - w, 0.51 + w, a);
            let drawn = 0.40 + 0.60 * dot(col, LUMA) / dot(ground.tones[2].rgb, LUMA);
            air += (LANTERN * k.r + FUNGUS * k.g * live) * drawn * (1.0 - 0.8 * burning * smoothstep(0.0, 0.25, dot(up, sun)));
        }
    }

    air += at_the_door(up, px, tear, 0.40 + 0.60 * dot(col, LUMA) / dot(ground.tones[2].rgb, LUMA), 1.0 - 0.72 * burning * smoothstep(0.0, 0.25, dot(up, sun)));

    pbr_input.material.base_color = vec4<f32>(col, 1.0);
    pbr_input.material.perceptual_roughness = 0.95;
    // (w = 0: a glow in screen terms, not one the exposure stops down to nothing)
    pbr_input.material.emissive = vec4<f32>(ground.glow.rgb * ground.glow.w * glow + air, 0.0);
    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);

    // ---- where the light stops: as crisp and as torn as everything else that is painted here;
    // and some way behind the last of the sun, in two steps more, the night comes in
    let torn = (brush.b - 0.5) * 0.055 + (grain.r - 0.5) * 0.030;
    pbr_input.N = stepped(pbr_input.N, sun, torn);
    let high = dot(up, sun) + torn * 1.5;
    let wh = clamp(fwidth(high), 1e-4, 0.05);
    let day = burning * (0.5 * above(-0.07, high, wh) + 0.5 * above(-0.21, high, wh));
    pbr_input.diffuse_occlusion *= mix(ground.world.w, 1.0, day);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}

#endif
