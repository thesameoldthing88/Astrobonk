// ASTROBONK's furniture: see src/scenery.rs.
//
// One material for everything that stands on the ground. The paint is the mesh's own vertex
// colour, and its alpha says what sort of surface it is (`scenery/kit.rs` writes it):
//   1.0  made: exactly as it came out of the tin
//   0.4  strata: bands by height above the datum, times the paint's brightness
//   0.3  rock: broken colour, and dust on whatever faces up
//   0.2  a mark on the ground
//   0.9 .. 0.5  a light: steady, blinking, a flame, breathing, a pair of eyes
// A light's colour is what the camera should see, whatever the sun is doing.

#ifdef PREPASS_PIPELINE
#import bevy_pbr::{
    prepass_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
}
#else
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{globals, lights, view},
}
#endif
#import astrobonk::life::{Bloom, life_now, gone_by, flash, spent}

struct Scenery {
    // the beds of the strata, bottom up; w = where in the repeat each starts (metres)
    beds: array<vec4<f32>, 8>,
    // what settles on things; w = how much of it
    dust: vec4<f32>,
    // x = planet radius, y = the strata's repeat (metres), z = how broken the colour is,
    // w = how much of the night's fill rock keeps (as the ground does)
    world: vec4<f32>,
    // where the hero is, and how wide a hole to leave in whatever hides him (0 = none)
    hero: vec4<f32>,
    // what has ducked out of the lens: x = which thing, y = how much of it still stands, m
    ducked: array<vec4<f32>, 4>,
    // the spore bloom that is on (life.wgsl); nought if there is none
    bloom: Bloom,
    // x = nothing stands further from the lens than this, metres (0 = everything does)
    swallowed: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> scenery: Scenery;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var noise_tex: texture_3d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var noise_smp: sampler;

// Is this between the camera and him? A cone from the eye, stopping short of where he stands;
// and nothing at all up against the lens. (scenery.rs, `make_way`)
fn hides_him(p: vec3<f32>) -> bool {
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    // (that is the sun, drawing a shadow map: it has nobody to look for)
    return false;
#else
    // (at Home nothing is cut: there the lens goes round a house, and up to its window)
    if scenery.hero.w < 0.0 {
        return false;
    }
    let v = p - view.world_position.xyz;
    if dot(v, v) < 7.0 {
        return true;
    }
    // (nor may what the snow has swallowed stand in front of those who walk behind it: whiteout.rs)
    if scenery.swallowed.x > 0.0 && dot(v, v) > scenery.swallowed.x * scenery.swallowed.x {
        return true;
    }
    if scenery.hero.w <= 0.0 {
        return false;
    }
    let to = scenery.hero.xyz - view.world_position.xyz;
    let far = length(to);
    let t = dot(v, to) / far;
    return t > 0.0 && t < far - 1.0 && length(v - to * (t / far)) < scenery.hero.w * t;
#endif
}

// Is it part of something that has ducked? `on`: x = which thing, y = how high up it, m.
fn is_down(on: vec2<f32>) -> bool {
#ifndef UNCLIPPED_DEPTH_ORTHO_EMULATION
    // (they fill up from the front, and mostly there are none)
    if scenery.ducked[0].x < 0.0 {
        return false;
    }
    for (var i = 0; i < 4; i++) {
        let d = scenery.ducked[i];
        if abs(d.x - on.x) < 0.5 && on.y > d.y {
            return true;
        }
    }
#endif
    return false;
}

#ifdef PREPASS_PIPELINE

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    if hides_him(in.world_position.xyz) {
        discard;
    }
#ifdef VERTEX_UVS_A
    if is_down(in.uv) {
        discard;
    }
#endif
    var out: FragmentOutput;
#ifdef NORMAL_PREPASS
    // (the last number is what sort of thing it is, for whoever reads this later: 1 made, a third
    // rock, 0 the ground: how much of the night sky's light the ink gives its edges, and whether
    // a warning can be painted on it)
    let sort_ = select(select(1.0, 1.0 / 3.0, in.color.a < 0.45), 0.0, in.color.a < 0.25);
    out.normal = vec4<f32>(normalize(in.world_normal) * 0.5 + 0.5, sort_);
#endif
    // a GPU that cannot leave depth unclamped has the sun's shadow maps ask for it here
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.frag_depth = in.unclipped_depth;
#endif
    return out;
}

#else

// The shared noise block, as ground.wgsl reads it.
fn noise(p: vec3<f32>, lod: f32) -> vec4<f32> {
    let q = p * 64.0 + 0.5;
    let i = floor(q);
    let f = q - i;
    let s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return textureSampleLevel(noise_tex, noise_smp, (i + s - 0.5) / 64.0, max(lod, 0.0));
}

fn above(at: f32, x: f32, w: f32) -> f32 {
    return smoothstep(at - w, at + w, x);
}

// How bright a light of this sort is just now. `where_` keeps two of them out of step.
fn mood(how: f32, where_: f32) -> f32 {
    let t = globals.time;
    if how > 0.85 {
        return 1.0;
    } else if how > 0.75 {
        // half a second in every two and a half, with a soft edge to it
        let c = fract(t / 2.5 + where_ * 0.03);
        return 0.10 + 0.90 * smoothstep(0.0, 0.03, c) * (1.0 - smoothstep(0.17, 0.24, c));
    } else if how > 0.65 {
        let w = sin(t * 7.1 + where_ * 5.0) * sin(t * 4.3 + where_ * 3.0) + 0.5 * sin(t * 11.7 + where_);
        return 0.93 + 0.07 * w;
    } else if how > 0.55 {
        return 0.80 + 0.20 * sin(t * 1.15 + where_ * 0.8);
    }
    // eyes: shut for a moment, now and then
    let c = fract(t / 5.3 + where_ * 0.19);
    return 1.0 - smoothstep(0.0, 0.008, c) * (1.0 - smoothstep(0.022, 0.034, c));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let p = in.world_position.xyz;
    if hides_him(p) {
        discard;
    }
#ifdef VERTEX_UVS_A
    if is_down(in.uv) {
        discard;
    }
#endif
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let paint = in.color;
    var col = paint.rgb;
    var glow = vec3<f32>(0.0);
    if paint.a > 0.95 {
        // as painted
    } else if paint.a > 0.45 {
        let mine = floor(dot(p, vec3<f32>(0.71, 0.43, 0.57)) / 2.5);
        glow = paint.rgb * mood(paint.a, mine);
        // (whatever breathes is alive, and has its part in a bloom)
        if scenery.bloom.span.w > 0.0 && paint.a > 0.55 && paint.a < 0.65 {
            let bloom = life_now(scenery.bloom, globals.time);
            let gone = gone_by(bloom, normalize(p), 0.0);
            let bright = 1.75 * bloom.life.x * (1.0 - spent(gone, fract(mine * 0.37)));
            glow = mix(glow, paint.rgb * bright + vec3<f32>(0.9, 0.7, 0.8) * flash(gone), bloom.from_.w);
        }
        col = vec3<f32>(0.0);
    } else {
        let px = max(length(dpdx(p)), length(dpdy(p)));
        let brush = noise(p / 4.7, log2(px * 64.0 / 4.7));
        let w = clamp(px * 0.5, 0.012, 0.3);
        if paint.a > 0.35 {
            let slow = noise(p / 23.0, log2(px * 64.0 / 23.0)).r - 0.5;
            let h = length(p) - scenery.world.x + slow * 2.2 + (brush.r - 0.5) * 0.34 + 50.0;
            let t = h - floor(h / scenery.world.y) * scenery.world.y;
            var bed = scenery.beds[7].rgb;
            let e = clamp(px, 0.015, 0.4);
            for (var i = 0; i < 8; i++) {
                bed = mix(bed, scenery.beds[i].rgb, above(scenery.beds[i].w, t, e));
            }
            col = bed * paint.r;
        }
        // two flat strokes of a slightly different mix
        col *= 1.0 + scenery.world.z * (above(0.58, brush.g, w) - above(0.60, brush.b, w));
        let up = normalize(p);
        let lies = dot(pbr_input.N, up) + (brush.r - 0.5) * 0.55;
        col = mix(col, scenery.dust.rgb, scenery.dust.w * above(0.90, lies, 0.02 + w));
        // by night a rock is as dark as the ground it stands on, and whoever is behind it is not
        var day = 0.0;
        for (var i = 0u; i < lights.n_directional_lights; i++) {
            if (lights.directional_lights[i].flags & 1u) != 0u {
                day = step(1.0, lights.directional_lights[i].color.g) * smoothstep(-0.27, -0.02, dot(up, lights.directional_lights[i].direction_to_light.xyz));
            }
        }
        pbr_input.diffuse_occlusion *= mix(scenery.world.w, 1.0, day);
    }
    pbr_input.material.base_color = vec4<f32>(col, 1.0);
    // (w = 0: a glow in screen terms, not one the exposure stops down to nothing)
    pbr_input.material.emissive = vec4<f32>(glow, 0.0);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}

#endif
