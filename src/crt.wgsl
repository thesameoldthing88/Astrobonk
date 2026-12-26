// ASTROBONK's television on a page (`crt_core.wgsl` is all of it).

#import bevy_render::globals::Globals
#import bevy_ui::ui_vertex_output::UiVertexOutput

@group(0) @binding(1) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> crt: Crt;
@group(1) @binding(1) var picture: texture_2d<f32>;
@group(1) @binding(2) var picture_smp: sampler;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    return shown(in.uv, in.size);
}

