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
        // (or neither: a light that only burns)
        let burns = select(select(slow, fast, how.x > 2.5), 1.0, how.x > 3.5);
        return vec4<f32>(in.color.rgb * k * burns * (1.0 - how.z), 0.0);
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
        // eyes that are used to the dark need less of it
        for (var i = 0u; i < lights.n_directional_lights; i++) {
            if (lights.directional_lights[i].flags & 1u) != 0u {
                let burning = step(1.0, lights.directional_lights[i].color.g);
                k *= mix(0.55, 1.0, burning * smoothstep(-0.20, 0.10, dot(in.world_position.xyz / up, lights.directional_lights[i].direction_to_light.xyz)));
            }
        }
    }
    k *= (0.94 + 0.06 * sin(t * 1.3 + in.world_position.x * 0.3)) * (1.0 - how.z);
    return vec4<f32>(in.color.rgb * k, 0.0);
}
