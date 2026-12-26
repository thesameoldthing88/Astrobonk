// ASTROBONK's television as a thing one can walk up to (`crt_core.wgsl` is all of it): the glass of the
// set at the camp, a mesh with the picture's corners in its `uv`.

#import bevy_pbr::{forward_io::VertexOutput, mesh_view_bindings::globals}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> crt: Crt;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var picture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var picture_smp: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // (as many pixels as it takes up from here: the lines go when they would only shimmer)
    let tall = 1.0 / max(fwidth(in.uv.y), 1e-4);
    let c = shown(in.uv, vec2<f32>(tall * 1.3, tall));
    // it is light, and the lens takes it for that; what is round about it is not picture
    return vec4<f32>(mix(vec3<f32>(0.006, 0.007, 0.012), c.rgb * crt.tube.y, c.a), 1.0);
}

