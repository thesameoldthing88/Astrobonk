// ASTROBONK's spore bloom, the small ones: see src/events/bloom/sprouts.rs.
//
// Every one of them is baked where it stands, open. What this does is shut them again, let them
// open one after the other, and have the wave go through them: up on tiptoe, inside out, and down.

#import bevy_pbr::mesh_view_bindings::view
#import bevy_pbr::view_transformations::position_world_to_clip
#import bevy_render::globals::Globals
#import astrobonk::life::{Life, gone_by, flash, spent}

#ifdef PREPASS_PIPELINE
#import bevy_pbr::prepass_io::FragmentOutput
@group(0) @binding(1) var<uniform> globals: Globals;
#else
#import bevy_pbr::mesh_view_bindings::globals
#endif

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> bloom: Life;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // its own number, 0..1; its size
    @location(2) own: vec2<f32>,
    // rgb; a = 1 where it is a light, 0 where it is a stem
    @location(5) color: vec4<f32>,
    // the spot it grows from; how high up its neck bends, m
    @location(8) root: vec4<f32>,
}

struct Out {
    @invariant @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec4<f32>,
    // how much light there is in it; how white that is
    @location(2) lit: vec2<f32>,
}

const PI: f32 = 3.14159265;

@vertex
fn vertex(v: Vertex) -> Out {
    let up = normalize(v.root.xyz);
    let own = v.own.x;
    let t = globals.time;
    let opened = smoothstep(own * 0.55, own * 0.55 + 0.45, bloom.from_.w);
    // it comes up out of the ground, a little too far, and then it opens
    var stand = opened * (1.0 + 0.55 * sin(opened * PI));
    var shut = 1.0 - smoothstep(0.35, 1.0, opened);
    var light = bloom.life.x * opened;
    var white = 0.0;

    let gone = gone_by(bloom, up, 0.0);
    if gone.x >= 0.0 {
        let hit = flash(gone);
        // (its light, and its height with it: when the wave has gone home it goes home itself)
        let gave = spent(gone, own);
        stand *= (1.0 - gave * (0.72 + 0.36 * gone.y)) * (1.0 + 0.75 * hit);
        shut = clamp(gave * 1.25, 0.0, 1.0) - 0.45 * hit;
        light = light * (1.0 - gave) + 1.6 * hit * opened;
        white = hit * opened;
    }

    let q = v.position - v.root.xyz;
    var h = dot(q, up);
    var flat = q - up * h;
    // the dish folds up round its neck, like an umbrella the wrong way out
    let neck = v.root.w;
    let r = length(flat) * v.color.a;
    let over = h - neck;
    h = neck + over * (1.0 - 0.6 * clamp(shut, 0.0, 1.0)) + r * 0.94 * shut;
    flat *= 1.0 - 0.80 * clamp(shut, 0.0, 1.0) * v.color.a;
    // stems keep to themselves
    h = select(h, dot(q, up), v.color.a < 0.5);
    // no wind here; they breathe
    let sway = sin(t * 1.3 + own * 40.0) * 0.06 + sin(t * 0.7 + own * 91.0) * 0.05;
    let aside = normalize(cross(up, vec3<f32>(0.31, 0.77, 0.55)));
    let p = v.root.xyz + (flat + up * h) * stand + aside * sway * h * stand - up * 0.05;

    var out: Out;
    out.position = position_world_to_clip(p);
    out.normal = normalize(mix(v.normal, up, 0.35 * v.color.a));
    out.color = v.color;
    out.lit = vec2<f32>(light, white);
    return out;
}

#ifdef PREPASS_PIPELINE

@fragment
fn fragment(in: Out) -> FragmentOutput {
    var out: FragmentOutput;
#ifdef NORMAL_PREPASS
    out.normal = vec4<f32>(normalize(in.normal) * 0.5 + 0.5, 1.0);
#endif
    return out;
}

#else

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // a light is lit from inside; a stem has what falls on it from the lights
    let glow = in.color.rgb * (0.16 + 0.98 * in.lit.x) + vec3<f32>(1.5, 1.25, 1.42) * in.lit.y;
    let dull = in.color.rgb * (0.22 + 0.55 * min(in.lit.x, 1.4));
    return vec4<f32>(select(dull, glow, in.color.a > 0.5), 1.0);
}

#endif
