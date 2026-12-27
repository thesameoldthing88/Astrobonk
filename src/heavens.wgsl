// What is up there, whoever asks: the sky itself (sky.wgsl), and the ice of BRRRR-9, which has it
// under his boots (ground.wgsl). One hand paints both, or the stars in the ice would be other stars.
//
// Everything is painted in SCREEN colours and turned into light once, at the end (`ungrade`).
#define_import_path astrobonk::heavens

#import bevy_pbr::mesh_view_bindings::{view, globals}

// The deep sky of a world, as sky.rs has it (`Heaven`).
struct Heaven {
    // the deep sky; w = nebula drift
    ink: vec4<f32>,
    // three tones of nebula, dark to light; w = where each begins
    paint: array<vec4<f32>, 3>,
    // the galactic pole; w = half-width of the band
    band: vec4<f32>,
    // x = how many stars, y = how bright
    stars: vec4<f32>,
    // northern lights: x = how much of them (nought: there are none here), y = the hour, z = how far
    // they have come down, w = how much they lean to the warm end
    aurora: vec4<f32>,
    // the camera's grade: x = post saturation, y = exposure multiplier
    grade: vec4<f32>,
}

// `toon::scene_color`: the scene colour the grade and the ACES curve will turn into `c`.
fn ungrade(c: vec3<f32>, grade: vec2<f32>) -> vec3<f32> {
    let luma = vec3<f32>(0.2126, 0.7152, 0.0722);
    let s = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    let w = select(pow((s + 0.055) / 1.055, vec3<f32>(2.4)), s / 12.92, s <= vec3<f32>(0.04045));
    let l = dot(w, luma);
    let odt = mat3x3<f32>(0.643038, 0.059269, 0.005962, 0.311187, 0.931436, 0.063929, 0.045775, 0.009295, 0.930118);
    let rrt = mat3x3<f32>(1.764741, -0.147028, -0.036337, -0.675778, 1.160252, -0.162436, -0.088963, -0.013224, 1.198773);
    let f = clamp(odt * (l + (w - l) / grade.x), vec3<f32>(0.0), vec3<f32>(0.992));
    let q = 0.0245786 - 0.4329510 * f;
    let k = 1.0 - 0.983729 * f;
    let r = (sqrt(q * q + 4.0 * k * (0.000090537 + 0.238081 * f)) - q) / (2.0 * k);
    let v = max(rrt * r, vec3<f32>(0.0)) / grade.y;
    let lv = dot(v, luma);
    var x = v;
    for (var i = 0; i < 4; i++) {
        let level = (x.r + x.g + x.b) / 3.0;
        let mid = clamp((level - 0.2) * 5.0 + 0.5, 0.0, 1.0);
        let high = clamp((level - 0.7) * 5.0 + 0.5, 0.0, 1.0);
        let sat = 0.85 * (1.0 - mid) + 1.05 * max(mid - high, 0.0) + high;
        x = max(lv + (v - lv) / sat, vec3<f32>(0.0));
    }
    return x;
}

// The noise block, magnified without its lattice showing: the fetch point is eased toward the
// texel centres, which takes the kinks out of any contour drawn through it.
fn noise_in(tex: texture_3d<f32>, smp: sampler, p: vec3<f32>) -> vec4<f32> {
    let q = p * 64.0 + 0.5;
    let i = floor(q);
    let f = q - i;
    let s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return textureSampleLevel(tex, smp, (i + s - 0.5) / 64.0, 0.0);
}

fn hash3(v: vec3<f32>) -> vec3<f32> {
    var p = fract(v * vec3<f32>(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yxz + 33.33);
    return fract((p.xxy + p.yxx) * p.zyx);
}

fn ease(at: f32, soft: f32, x: f32) -> f32 {
    return smoothstep(at - soft, at + soft, x);
}

// The four-pointed glint of a cartoon star: 1 at the heart, 0 along an astroid of reach 1.
fn glint(p: vec2<f32>) -> f32 {
    let a = sqrt(abs(p));
    return max(0.0, 1.0 - a.x - a.y);
}

// Where a ray leaves a cube, so the heavens can be cut into cells. xy = the face's own
// coordinates, evened out to -1..1; z = which face.
fn face_of(d: vec3<f32>) -> vec3<f32> {
    let a = abs(d);
    var uv: vec2<f32>;
    var face: f32;
    if a.x >= a.y && a.x >= a.z {
        uv = d.yz / a.x;
        face = select(0.0, 1.0, d.x > 0.0);
    } else if a.y >= a.z {
        uv = d.zx / a.y;
        face = select(2.0, 3.0, d.y > 0.0);
    } else {
        uv = d.xy / a.z;
        face = select(4.0, 5.0, d.z > 0.0);
    }
    return vec3<f32>(atan(uv) * 1.27324, face);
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

// One size of star: at most one per cell, kept off the cell's edges so none is ever cut.
// Returns the colour to add. `r` = radius (rad), `big` = give them the four-pointed glint.
fn star_layer(d: vec3<f32>, face: vec3<f32>, cells: f32, keep: f32, r: f32, big: bool) -> vec3<f32> {
    let g = (face.xy * 0.5 + 0.5) * cells;
    let cell = floor(g);
    let id = vec3<f32>(cell, face.z * 31.0 + cells);
    let h = hash3(id + 1.7);
    if h.z > keep {
        return vec3<f32>(0.0);
    }
    // the sky is mostly not a star: is there one of any size this close? (No stretch of a face is
    // drawn smaller than six tenths of what its middle is, and a glint is nine dots long.)
    let at = 0.22 + 0.56 * h.xy;
    if length(g - cell - at) * 0.94 / cells > r * select(1.6, 9.1, big) {
        return vec3<f32>(0.0);
    }
    let uv = (cell + at) / cells * 2.0 - 1.0;
    let off = d - off_face(uv, face.z);
    let k = hash3(id.zxy + 9.1);
    let beat = 0.5 + 0.5 * sin(globals.time * (0.5 + 1.3 * k.x) + k.y * 6.2831);
    let size = r * (0.75 + 0.5 * k.z);
    let dist = length(off);
    var light = 1.0 - smoothstep(size * 0.55, size * 1.25, dist);
    light *= 0.55 + 0.45 * beat;
    if big {
        let right = view.world_from_view[0].xyz;
        let up = view.world_from_view[1].xyz;
        let arm = size * (4.2 + 3.0 * beat);
        light += 1.6 * smoothstep(0.0, 0.45, glint(vec2<f32>(dot(off, right), dot(off, up)) / arm));
    }
    // most are white; some lean mint, some gold, some blue
    let tint = mix(vec3<f32>(1.0, 0.86, 0.62), vec3<f32>(0.62, 0.86, 1.0), smoothstep(0.15, 0.85, k.y));
    let col = mix(vec3<f32>(1.0, 0.97, 0.92), tint, 0.65 * step(0.45, k.z));
    return col * light;
}

// ---- the deep sky: two octaves of brushed cloud, warped by each other. rgb = the paint, w = how
// near the middle of the band, where the stars are thicker.
fn deep_sky(tex: texture_3d<f32>, smp: sampler, h: Heaven, d: vec3<f32>) -> vec4<f32> {
    let drift = h.ink.w;
    let broad = noise_in(tex, smp, d * 0.31 + vec3<f32>(0.13, 0.71 + drift, 0.37));
    let brush = noise_in(tex, smp, d * 0.93 + (broad.xyz - 0.5) * 0.42 + vec3<f32>(0.0, -drift, 0.55));
    let lane = dot(d, h.band.xyz) / h.band.w;
    let band = exp(-lane * lane);
    let f = broad.r * 0.46 + brush.r * 0.27 + brush.g * 0.12 + band * 0.30;
    var col = h.ink.rgb;
    col = mix(col, h.paint[0].rgb, ease(h.paint[0].w, 0.022, f));
    col = mix(col, h.paint[1].rgb, ease(h.paint[1].w, 0.018, f));
    col = mix(col, h.paint[2].rgb, ease(h.paint[2].w, 0.014, f));
    return vec4<f32>(col, band);
}

// ---- northern lights: curtains hung round the two ends of the world, so that wherever he stands at
// least one of them goes over him. Each is a line that wanders, bright along its hem, with rays of
// every length standing on it that thin out upwards from mint through teal to a blush.
const HEM: vec3<f32> = vec3<f32>(0.86, 1.0, 0.90);
const MINT: vec3<f32> = vec3<f32>(0.27, 0.96, 0.66);
const TEAL: vec3<f32> = vec3<f32>(0.12, 0.62, 0.74);
const BLUSH: vec3<f32> = vec3<f32>(0.98, 0.44, 0.56);

// where they hang: the end of the world, and how far from its middle (radians)
const CURTAINS: array<vec4<f32>, 3> = array<vec4<f32>, 3>(
    vec4<f32>(0.2873, 0.7662, -0.5747, 0.36),
    vec4<f32>(-0.3511, -0.8778, 0.3260, 0.30),
    vec4<f32>(0.8729, 0.1746, 0.4557, 0.06),
);

fn northern_lights(tex: texture_3d<f32>, smp: sampler, h: Heaven, d: vec3<f32>, many: i32, under: vec3<f32>) -> vec3<f32> {
    var col = under;
    let hour = h.aurora.y;
    var hung = CURTAINS;
    for (var i = 0; i < many; i++) {
        let pole = hung[i];
        let x = dot(d, pole.xyz);
        let lat = asin(clamp(x, -1.0, 1.0)) - pole.w;
        // (nowhere near it, however it folds; and round the pole itself there is no way round)
        if lat < -0.46 || lat > 1.0 || x > 0.985 {
            continue;
        }
        let round = normalize(d - pole.xyz * x);
        let slow = vec3<f32>(0.17 * f32(i), hour, 0.31 * f32(i));
        let fold = noise_in(tex, smp, round * 0.29 + slow);
        let up = lat - (fold.r - 0.5) * 1.05 - (fold.g - 0.5) * 0.30;
        if up < -0.03 || up > 0.72 {
            continue;
        }
        // (the rays belong to the line they stand on: the same all the way up, but for a slant)
        let rays = noise_in(tex, smp, round * 1.55 + vec3<f32>(up * 0.10, hour * 1.7, fold.b * 0.35));
        let ray = smoothstep(0.30, 0.72, rays.r);
        let tall = 0.10 + 0.46 * ray * (0.5 + fold.b);
        let v = up / tall;
        if v > 1.0 {
            continue;
        }
        // brushed on in steps, like all the rest up here
        let hem = smoothstep(-0.008, 0.012, up);
        let thin = 1.0 - smoothstep(0.0, 1.0, v);
        let fine = 0.72 + 0.28 * smoothstep(0.35, 0.62, rays.g);
        let steps = 0.34 * ease(0.16, 0.12, thin) + 0.30 * ease(0.48, 0.10, thin) + 0.28 * ease(0.80, 0.07, thin);
        let much = hem * steps * fine * (0.42 + 0.58 * ray) * (0.45 + 0.55 * smoothstep(0.34, 0.56, fold.a));
        var light = mix(MINT, TEAL, smoothstep(0.18, 0.60, v));
        light = mix(light, BLUSH, clamp(smoothstep(0.50, 0.95, v) + h.aurora.w * 0.6, 0.0, 1.0));
        light = mix(light, HEM, (1.0 - smoothstep(0.010, 0.045, up)) * 0.75);
        // (it is light, and lies over what is behind it)
        col = mix(col, max(col, light), clamp(much * h.aurora.x, 0.0, 0.96));
    }
    return col;
}
