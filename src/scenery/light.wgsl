// Light you can see through (`LightMaterial` in src/scenery.rs), added to whatever is behind it.
// The vertex colour is the light, its alpha how much of it there is.

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::{globals, view},
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> how: vec4<f32>;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var k = in.color.a;
    let t = globals.time;
    if how.x < 0.5 {
        // a pool: two flat steps with a hand-cut edge that a flame keeps moving
        let p = in.world_position.xyz;
        let edge = 0.035 * (sin(p.x * 2.3 + p.z * 1.1) + sin(p.y * 1.9 - p.z * 2.7) + sin(p.x * 1.3 - p.y * 3.1));
        let a = k + edge * (1.0 - k) + 0.012 * sin(t * 5.3) * sin(t * 3.1);
        k = 0.055 * smoothstep(0.10, 0.12, a) + 0.075 * smoothstep(0.50, 0.52, a);
    } else {
        // a shaft is brightest through its middle: two flat steps, cut soft
        let v = normalize(view.world_position.xyz - in.world_position.xyz);
        let through = abs(dot(normalize(in.world_normal), v));
        k *= 0.45 * smoothstep(0.10, 0.22, through) + 0.55 * smoothstep(0.62, 0.74, through);
    }
    k *= 0.94 + 0.06 * sin(t * 1.3 + in.world_position.x * 0.3);
    return vec4<f32>(in.color.rgb * k, 0.0);
}
