// ASTROBONK: an evening with a little wind in it. (`garden/breeze.rs`)
//
// Whatever hangs, leans or flutters in the garden gives way to it here, in the vertex stage: the
// same one for the picture, for the ink (which reads the prepass) and for the shadows, so nothing
// comes away from its own line. How far a corner gives is written on it: uv.x in metres, uv.y how
// far behind its neighbours it is.

#import bevy_pbr::{mesh_functions, view_transformations::position_world_to_clip}
#import bevy_render::globals::Globals

#ifdef PREPASS_PIPELINE
#import bevy_pbr::prepass_io::{Vertex, VertexOutput}
@group(0) @binding(1) var<uniform> globals: Globals;
#else
#import bevy_pbr::{mesh_view_bindings::{globals, view}, forward_io::{Vertex, VertexOutput}}
#endif

fn blown(p: vec3<f32>, give: vec2<f32>) -> vec3<f32> {
    let t = globals.time;
    // (it comes over the grass in long, slow breaths)
    let gust = 0.62 + 0.38 * sin(t * 0.43 + p.x * 0.23 - p.z * 0.17);
    let a = t * 1.55 + give.y + p.x * 0.55;
    let b = t * 1.21 + give.y * 1.3 + p.z * 0.55;
    return p + vec3<f32>(sin(a) + 0.35 * sin(a * 2.3), 0.22 * sin(a * 1.4 + b), cos(b) + 0.35 * sin(b * 2.1)) * give.x * gust;
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(v.instance_index);
    var at = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(v.position, 1.0));
#ifdef VERTEX_UVS_A
#ifdef BLADE
    // whoever looks from down here has no blade as broad as a door before his eyes: what stands close
    // to the lens is shorter. (uv.x is 0.16 of how high it is above its foot, `look::grass`)
    let near = 1.0 - smoothstep(0.55, 1.75, distance(at.xyz, view.world_position));
    at = vec4<f32>(at.xyz - normalize(at.xyz) * (v.uv.x / 0.16) * 0.72 * near, at.w);
#endif
    at = vec4<f32>(blown(at.xyz, v.uv), at.w);
    out.uv = v.uv;
#endif
    out.world_position = at;
    out.position = position_world_to_clip(at.xyz);
#ifdef PREPASS_PIPELINE
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
#endif
#ifdef NORMAL_PREPASS_OR_DEFERRED_PREPASS
#ifdef VERTEX_NORMALS
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, v.instance_index);
#endif
#endif
#else
#ifdef VERTEX_NORMALS
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, v.instance_index);
#endif
#endif
#ifdef VERTEX_COLORS
    out.color = v.color;
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = v.instance_index;
#endif
    return out;
}
