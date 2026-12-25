// The glow: every spark, streak, ring and warning in the game (`Laid` in src/bits.rs). The vertex
// colour is what it adds, its alpha how much of the picture behind it that covers.
//
// It is drawn over everything, and does its own looking for what stands in front of it, because
// one thing it draws has to know what that is: paint on the ground. That is flat strips from
// corner to corner, and wherever the ground stands up through them there would be a hole.

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings as here,
}

// x = how far the ground may stand up through paint before it is a hill in front of it, m
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> rises: vec4<f32>;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
#ifdef DEPTH_PREPASS
#ifdef NORMAL_PREPASS
    let p = in.world_position.xyz;
    let to_eye = here::view.world_position.xyz - p;
    let slant = cross(dpdx(p), dpdy(p));
    // (nearer is more)
    let seen = textureLoad(here::depth_prepass_texture, vec2<i32>(in.position.xy), 0);
    if seen > in.position.z {
        // something hides it: unless it is paint, and that is the ground (`scenery.wgsl`)
        let what = textureLoad(here::normal_prepass_texture, vec2<i32>(in.position.xy), 0).a;
        if dot(in.world_normal, in.world_normal) > 0.25 || what > 0.16 {
            discard;
        }
        // the ground there, on the same line from the eye, and how much higher it is
        let there = p + to_eye * (1.0 - in.position.z / seen);
        if length(there) - length(p) > rises.x {
            discard;
        }
        // over a crest there is paint on both sides of it, and the far side is seen from below
        if dot(slant, p) * dot(slant, to_eye) < 0.0 {
            discard;
        }
    }
#endif
#endif
    return in.color;
}
