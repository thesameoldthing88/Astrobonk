// A marble, whatever its size: one that hangs in PEBBLE's sky, one that rolled away from the others
// and lies there like a shed, one that the Hand has flicked. The glass is `glass.wgsl`'s, the same as
// the world's own; what is in it is told by `glass.rs`.

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{lights, view},
    mesh_functions::get_world_from_local,
}
#import astrobonk::glass::{BENT, Wind, Glass, past, inside, window, edge_light}

struct Ball {
    // `Glass`, colour by colour; w of the first: how many arms, of the second: how much twist, of the
    // third: 1 if it makes its own light (nothing up there is lit by our sun's lamp)
    glass: array<vec4<f32>, 8>,
    // the axis the sun goes round; w = how much of the picture's light there is (night on a hung one)
    axis: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> ball: Ball;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let m = get_world_from_local(in.instance_index);
    let r = length(m[0].xyz);
    let p = in.world_position.xyz;
    let n = normalize(p - m[3].xyz);
    let eye = normalize(view.world_position.xyz - p);
    let px = max(length(dpdx(p)), length(dpdy(p)));
    var sun = vec3<f32>(0.0, 1.0, 0.0);
    var burning = 0.0;
    for (var i = 0u; i < lights.n_directional_lights; i++) {
        if (lights.directional_lights[i].flags & 1u) != 0u {
            sun = lights.directional_lights[i].direction_to_light.xyz;
            burning = clamp(lights.directional_lights[i].color.g / 600.0, 0.0, 1.0);
        }
    }
    // (out of the world's axes into its own: it may be rolling)
    let own = transpose(mat3x3<f32>(m[0].xyz / r, m[1].xyz / r, m[2].xyz / r));
    let wind = Wind(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), ball.glass[0].w, ball.glass[1].w);
    let glass = Glass(ball.glass[0].xyz, ball.glass[1].xyz, ball.glass[2].xyz, ball.glass[3].xyz, ball.glass[4].xyz, ball.glass[5].xyz, ball.glass[6].xyz, ball.glass[7].xyz);
    let into = refract(-eye, n, BENT);
    var col = inside(own * n * r, own * into, r, own * sun, wind, glass, px);
    let hung = ball.glass[2].w;

    let high = dot(n, sun);
    let pane = window(n, sun, ball.axis.xyz, r, r * 0.115, r * 0.135, px) * burning;
    // the light that went in up there comes out down here, in three flat steps
    let through = 1.0 - acos(clamp(-high, -1.0, 1.0)) / 0.85;
    let ws = clamp(fwidth(through), 0.004, 0.3);
    let pool = (0.12 * past(0.02, through, ws) + 0.20 * past(0.36, through, ws) + 0.34 * past(0.72, through, ws)) * burning;
    let rim = edge_light(dot(n, eye));
    let day = 0.62 * past(0.06, high, 0.02) + 0.38 * past(0.38, high, 0.02);
    let ringed = mix(vec3<f32>(0.46, 0.30, 0.86), vec3<f32>(1.05, 0.90, 1.02), past(-0.12, high, 0.05) * burning);

    var air = vec3<f32>(1.0, 0.86, 0.60) * (0.35 + 0.65 * col) * pool;
    air += ringed * rim * mix(1.0, 0.8, hung);
    air += vec3<f32>(0.42, 0.41, 0.36) * pane;
    col = mix(col, vec3<f32>(1.0), pane * 0.96) * (1.0 - 0.7 * rim);
    if hung > 0.5 {
        // our lamp does not reach that far, and it is in the same sun all the same
        air += col * mix(vec3<f32>(0.34, 0.27, 0.56), vec3<f32>(1.0), day * burning) * ball.axis.w;
        col = vec3<f32>(0.0);
    }

    pbr_input.material.base_color = alpha_discard(pbr_input.material, vec4<f32>(col, 1.0));
    pbr_input.material.perceptual_roughness = 0.95;
    pbr_input.material.reflectance = pbr_input.material.reflectance * (1.0 - hung);
    pbr_input.material.emissive = vec4<f32>(air, 0.0);
    pbr_input.N = n;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
