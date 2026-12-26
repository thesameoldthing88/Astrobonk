// The wall of Mars's dust storm: see src/scenery/dust.rs. Three flat tones with torn edges, going
// round. No light falls on it (it has nowhere to land), so it takes its hour from the sun itself.

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::{globals, lights, view},
}

struct Dust {
    // thin to thick; w = how much each one hides
    tones: array<vec4<f32>, 3>,
    // x = how fast it goes round, y = how much of it has blown away, z = which sheet
    how: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> dust: Dust;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var noise_tex: texture_3d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var noise_smp: sampler;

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

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let far = distance(view.world_position.xyz, p);
    let px = max(length(dpdx(p)), length(dpdy(p)));
    // metres, in the storm's own frame
    let at = in.color.xyz * 24.0;
    let up = in.color.w;
    // the top of it trails behind the foot
    let a = globals.time * dust.how.x + at.y * 0.035;
    let q = vec3<f32>(at.x * cos(a) - at.z * sin(a), at.y - globals.time * 0.22, at.x * sin(a) + at.z * cos(a));
    // long strokes, the way the wind draws them; and a torn edge, but only a little torn
    let long = noise(vec3<f32>(q.x, q.y * 3.2, q.z) / 52.0 + dust.how.z * 0.41, log2(px * 64.0 / 16.0));
    let torn = noise(vec3<f32>(q.x, q.y * 2.6, q.z) / 21.0 + long.xyz * 0.10, log2(px * 64.0 / 8.0));
    // where the wall turns away from us there is nothing of it to see the edge of
    let turned = abs(dot(normalize(in.world_normal), normalize(view.world_position.xyz - p)));
    let edge = 1.0 - smoothstep(0.05, 0.62, turned + (torn.r - 0.5) * 0.9 + (long.b - 0.5) * 0.5);
    let thick = long.r + (torn.g - 0.5) * 0.26 - mix(0.34, 0.94, up * sqrt(up)) - dust.how.y - 0.30 * edge;
    let w = clamp(fwidth(thick), 0.002, 0.1);
    let k = vec3<f32>(above(0.0, thick, w), above(0.09, thick, w), above(0.20, thick, w));
    if k.x <= 0.0 {
        discard;
    }
    var col = mix(mix(dust.tones[0].rgb, dust.tones[1].rgb, k.y), dust.tones[2].rgb, k.z);
    let hides = k.x * dust.tones[0].w + k.y * dust.tones[1].w + k.z * dust.tones[2].w;

    // the side the sun is on, and the hour
    for (var i = 0u; i < lights.n_directional_lights; i++) {
        if (lights.directional_lights[i].flags & 1u) != 0u {
            let sun = lights.directional_lights[i].direction_to_light.xyz;
            let burning = step(1.0, lights.directional_lights[i].color.g);
            let day = burning * smoothstep(-0.20, 0.12, dot(normalize(p), sun));
            let lit = dot(normalize(in.world_normal), sun) + (torn.b - 0.5) * 0.5;
            col *= mix(0.74, 1.0, above(0.0, lit, clamp(fwidth(lit), 0.004, 0.1)));
            col *= mix(vec3<f32>(0.10, 0.085, 0.17), vec3<f32>(1.0), day);
        }
    }
    // thin wherever it is near: you can always see your own hands, and what is coming
    return vec4<f32>(col, hides * smoothstep(3.0, 13.0, far));
}
