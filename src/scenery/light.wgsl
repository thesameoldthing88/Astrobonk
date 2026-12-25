// Light you can see through (`LightMaterial` in src/scenery.rs), added to whatever is behind it.
// The vertex colour is the light, its alpha how much of it there is. No ink: it reads the prepass,
// and these are not in it.

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::{globals, lights, view},
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> how: vec4<f32>;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var k = in.color.a;
    let t = globals.time;
    if how.x > 1.5 {
        // a spark: as bright as it was drawn, jumping about; or a twinkle, slow
        let w = in.world_position.xyz;
        let fast = 0.72 + 0.28 * sign(sin(t * 23.0 + w.y * 5.0) * sin(t * 17.0 + w.x * 7.0));
        let slow = 0.55 + 0.45 * sin(t * 2.6 + floor(w.y * 3.0) * 2.1);
        return vec4<f32>(in.color.rgb * k * select(slow, fast, how.x > 2.5), 0.0);
    } else if how.x < 0.5 {
        // a pool: two flat steps with a hand-cut edge that a flame keeps moving
        let p = in.world_position.xyz;
        let edge = 0.035 * (sin(p.x * 2.3 + p.z * 1.1) + sin(p.y * 1.9 - p.z * 2.7) + sin(p.x * 1.3 - p.y * 3.1));
        let a = k + edge * (1.0 - k) + 0.012 * sin(t * 5.3) * sin(t * 3.1);
        k = 0.22 * smoothstep(0.10, 0.12, a) + 0.26 * smoothstep(0.50, 0.52, a);
        // and a lamp in full sun lights next to nothing
        var day = 0.0;
        for (var i = 0u; i < lights.n_directional_lights; i++) {
            let l = lights.directional_lights[i].color.rgb * max(dot(normalize(p), lights.directional_lights[i].direction_to_light), 0.0);
            day += dot(l, vec3<f32>(0.21, 0.72, 0.07)) * view.exposure;
        }
        k *= mix(1.0, 0.2, smoothstep(0.6, 3.0, day));
    } else {
        // a shaft is brightest through its middle: two flat steps with a brush's edge, and the
        // dust in it drifting up
        let v = normalize(view.world_position.xyz - in.world_position.xyz);
        let up = length(in.world_position.xyz);
        let drift = 0.05 * sin(up * 1.7 - t * 0.6) + 0.035 * sin(up * 3.9 - t * 1.1 + in.world_position.x);
        let through = abs(dot(normalize(in.world_normal), v)) + drift;
        k *= 0.45 * smoothstep(0.06, 0.26, through) + 0.55 * smoothstep(0.56, 0.76, through);
        // a signpost, not a screen: gone by the time you are standing in front of the thing
        k *= mix(1.0, smoothstep(9.0, 24.0, distance(view.world_position.xyz, in.world_position.xyz)), how.y);
    }
    k *= 0.94 + 0.06 * sin(t * 1.3 + in.world_position.x * 0.3);
    return vec4<f32>(in.color.rgb * k, 0.0);
}
