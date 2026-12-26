// PEBBLE's ground: a marble, twenty metres in radius, and he is walking on it.
//
// The ground of the other worlds is `ground.wgsl`; this one is told the same things (the same uniform,
// the same maps: `ground.rs`) and draws them another way, because nothing of it lies on the surface.
// See `glass.wgsl` for what is under it. On it: the window that stays under the sun, the light that
// has come all the way through and gathers on the far side, a few bubbles, and the edge.

#ifdef PREPASS_PIPELINE

#import bevy_pbr::prepass_io::{VertexOutput, FragmentOutput}

// (it is still only the ground: see `ground.wgsl`)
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
#import astrobonk::life::Bloom
#import astrobonk::front_door::{Door, at_the_door}
#import astrobonk::glass::{BENT, Wind, Glass, past, inside, window, edge_light}

// (`ground.wgsl` says what is what: this is the same thing, field for field)
struct Ground {
    tones: array<vec4<f32>, 4>,
    lip: vec4<f32>,
    pit: vec4<f32>,
    glow: vec4<f32>,
    world: vec4<f32>,
    // there is no crust here, so this is where the marble keeps what only a marble has (`glass.rs`):
    // 0..2 the pole of the ribbons and two ways across it (w: how many arms, how much twist),
    // 3 the axis the sun goes round, 4.. the colours of `Glass` in order
    plates: array<vec4<f32>, 192>,
    bloom: Bloom,
    door: Door,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> ground: Ground;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var noise_tex: texture_3d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var noise_smp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var paint_tex: texture_cube<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var paint_smp: sampler;

const LUMA: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722);
// (the two steps of the toon light, and how soft each is: config, TOON_BAND_EDGES, _SOFT)
const BAND: vec2<f32> = vec2<f32>(0.06, 0.38);
const SOFT: f32 = 0.035;

fn noise(p: vec3<f32>, lod: f32) -> vec4<f32> {
    let q = p * 64.0 + 0.5;
    let i = floor(q);
    let f = q - i;
    let s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return textureSampleLevel(noise_tex, noise_smp, (i + s - 0.5) / 64.0, max(lod, 0.0));
}

fn hash3(v: vec3<f32>) -> vec3<f32> {
    var p = fract(v * vec3<f32>(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yxz + 33.33);
    return fract((p.xxy + p.yxx) * p.zyx);
}

// The ground's normal, leant until the step its light is on ends in a line (`ground.wgsl`, `stepped`).
fn stepped(n: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let was = dot(n, sun);
    let w = fwidth(was);
    let off = was - BAND;
    let near = min(abs(off.x), abs(off.y));
    let across = n - sun * was;
    let l = length(across);
    if near > 0.12 || w >= SOFT || l < 0.1 {
        return n;
    }
    var to = was;
    if near < SOFT {
        let k = select(1.0, 0.0, abs(off.x) < abs(off.y));
        to = mix(BAND.x, BAND.y, k) + SOFT * clamp(mix(off.x, off.y, k) / max(w, 1e-5), -1.0, 1.0);
    }
    return sun * to + across / l * sqrt(1.0 - to * to);
}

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

// A bubble that was in it when it set: x = its line, y = the light in it. At most one to a cell, and
// they lie in drifts, for that is how they rose.
fn bubble(q: vec3<f32>, sun: vec3<f32>, cells: f32, size: f32, px: f32) -> vec2<f32> {
    if px > size * 0.5 {
        return vec2<f32>(0.0);
    }
    let f = face_of(q);
    let cell = floor((f.xy * 0.5 + 0.5) * cells);
    let h = hash3(vec3<f32>(cell, f.z * 17.0 + cells) + 3.1);
    let drift = sin(dot(q, vec3<f32>(5.1, 3.7, -4.3)) + 0.7) + sin(dot(q, vec3<f32>(-3.1, 6.1, 2.9)) + 2.0);
    if h.z > 0.16 + 0.24 * max(drift, 0.0) {
        return vec2<f32>(0.0);
    }
    let c = off_face((cell + 0.25 + 0.5 * h.xy) / cells * 2.0 - 1.0, f.z);
    let off = (q - c) * ground.world.x;
    let k = fract(h.x * 9.7 + h.y * 5.3);
    let rho = size * (0.25 + 0.75 * k * k);
    let t = length(off) / rho;
    let w = clamp(px / rho, 0.03, 0.6);
    let fade = 1.0 - smoothstep(0.3, 0.8, px / rho);
    let line = (1.0 - past(1.0, t, w)) * past(0.80 - w, t, w);
    let lean = (sun - c * dot(sun, c)) * 0.45;
    let glint = 1.0 - past(0.26, length(off / rho - lean), w);
    return vec2<f32>(line * 0.75 + (1.0 - past(1.0, t, w)) * 0.12, glint) * fade;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xyz;
    let far = length(p);
    let up = p / far;
    let radius = ground.world.x;
    let eye = normalize(view.world_position.xyz - p);
    let n = normalize(in.world_normal);
    // metres a pixel covers, the long way
    let px = max(length(dpdx(p)), length(dpdy(p)));

    var sun = up;
    var burning = 0.0;
    for (var i = 0u; i < lights.n_directional_lights; i++) {
        if (lights.directional_lights[i].flags & 1u) != 0u {
            sun = lights.directional_lights[i].direction_to_light.xyz;
            burning = clamp(lights.directional_lights[i].color.g / 600.0, 0.0, 1.0);
        }
    }

    // ---- what is in it
    let wind = Wind(ground.plates[0].xyz, ground.plates[1].xyz, ground.plates[2].xyz, ground.plates[0].w, ground.plates[1].w);
    let glass = Glass(ground.plates[4].xyz, ground.plates[5].xyz, ground.plates[6].xyz, ground.plates[7].xyz, ground.plates[8].xyz, ground.plates[9].xyz, ground.plates[10].xyz, ground.plates[11].xyz);
    let into = refract(-eye, n, BENT);
    var col = inside(up * radius, into, radius, sun, wind, glass, px);
    var air = vec3<f32>(0.0);

    // ---- where somebody's thumb was: a print of it, line by line. (Lines that wander and break off:
    // whole rings, one in the other, would be a target.)
    let edge = (textureSample(paint_tex, paint_smp, up).g - 0.5) * 16.0;
    if edge < 0.4 {
        let bend = noise(p / 9.0, log2(px) + 2.0);
        let e = edge + (bend.r - 0.5) * 2.6 + (bend.g - 0.5) * 0.7;
        let ridge = abs(fract(e / 0.46) - 0.5) * 0.46;
        let broken = past(0.42, noise(p.yzx / 3.1 + 0.37, log2(px) + 2.5).b, 0.03);
        let line = (1.0 - past(0.085, ridge, clamp(px, 0.02, 0.3))) * broken * (1.0 - smoothstep(0.10, 0.30, px));
        let within = 1.0 - smoothstep(-0.7, 0.3, edge);
        col = mix(col, col * vec3<f32>(0.90, 0.80, 0.93), within * (0.30 + 0.70 * line));
    }

    // ---- its own shade. Light that has been through coloured glass is never grey: what the sun does
    // not reach goes towards violet and rose, the cream above all.
    let high = dot(up, sun);
    let ws2 = max(fwidth(high), 0.004);
    let shade = (0.55 * (1.0 - past(BAND.y, high, ws2)) + 0.45 * (1.0 - past(BAND.x, high, ws2)));
    let grey = dot(col, LUMA);
    let pale = smoothstep(0.35, 0.75, grey);
    col = mix(col, grey * vec3<f32>(1.17, 0.80, 1.22), shade * (0.22 + 0.42 * pale));

    // ---- bubbles, a hand's breadth down
    let q = normalize(up * radius + into * 0.45);
    let near = bubble(q, sun, 30.0, 0.24, px) + bubble(q.yzx, sun.yzx, 74.0, 0.09, px);
    col = mix(col, ground.lip.rgb, clamp(near.x * 0.55 + near.y, 0.0, 1.0));

    // ---- the window, and the light that has come all the way through: it gathers on the far side as
    // light does at the bottom of a pool, a net of it that is never still, brightest in the middle.
    // (No ring: a ring on the ground says that something lands there.)
    let pane = window(up, sun, ground.plates[3].xyz, radius, 1.75, 2.05, px) * burning;
    col = mix(col, vec3<f32>(1.0), pane * 0.96);
    air += vec3<f32>(0.42, 0.41, 0.36) * pane;
    let through = (1.0 - acos(clamp(-high, -1.0, 1.0)) * radius / 13.0) * burning;
    if through > 0.0 {
        let slow = globals.time * 0.010;
        let bow = noise(p / 23.0 + vec3<f32>(slow, 0.3, -slow), log2(px) + 1.5);
        let net = noise(p.zxy / 14.0 + (bow.xyz - 0.5) * 0.22 - slow, log2(px) + 2.2);
        let wide = 0.010 + 0.040 * through;
        let w = max(0.012, px * 0.05);
        let one = 1.0 - smoothstep(wide, wide + w + 0.012, abs(net.r - 0.5));
        let two = 1.0 - smoothstep(wide, wide + w + 0.012, abs(net.g - 0.5));
        let lace = max(one, two) + 0.8 * one * two;
        // (in flat steps, each torn by the same net)
        let t = through + (bow.g - 0.5) * 0.30;
        let ws = max(fwidth(t), 0.006);
        let pool = 0.10 * past(0.10, t, ws) + 0.13 * past(0.40, t, ws) + 0.20 * past(0.72, t, ws);
        let warm = vec3<f32>(1.0, 0.83, 0.52);
        air += warm * (0.30 + 0.70 * col) * (pool + lace * (0.16 + 0.62 * through) * past(0.06, t, ws));
    }

    // ---- the edge: a marble has light all the way round
    let day = smoothstep(-0.25, 0.10, high) * burning;
    let rim = edge_light(dot(n, eye));
    let ringed = mix(vec3<f32>(0.42, 0.26, 0.80), vec3<f32>(1.05, 0.86, 1.02), day);
    col *= 1.0 - 0.75 * rim;
    air += ringed * rim;

    // ---- a friend's door, wherever it stands
    air += at_the_door(ground.door, up, radius, px, 0.0, 0.40 + 0.60 * dot(col, LUMA), 1.0 - 0.72 * burning * smoothstep(0.0, 0.25, high));

    pbr_input.material.base_color = vec4<f32>(col, 1.0);
    pbr_input.material.perceptual_roughness = 0.95;
    // (w = 0: a glow in screen terms, not one the exposure stops down to nothing)
    pbr_input.material.emissive = vec4<f32>(air, 0.0);
    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);

    pbr_input.N = stepped(pbr_input.N, sun);
    let wh = clamp(fwidth(high), 1e-4, 0.05);
    let lit = burning * (0.5 * past(-0.07, high, wh) + 0.5 * past(-0.21, high, wh));
    pbr_input.diffuse_occlusion *= mix(ground.world.w, 1.0, lit);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}

#endif
