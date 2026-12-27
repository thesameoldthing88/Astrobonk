// The world, painted small and hung large (`picture.rs`). Catmull-Rom instead of the sampler's
// own straight line, because every shape in it ends in an ink line and a line is what bilinear
// makes soup of; and never brighter or darker than the four pixels it lies between, so that no
// line grows a halo.

#import bevy_ui::ui_vertex_output::UiVertexOutput

@group(1) @binding(0) var small: texture_2d<f32>;
@group(1) @binding(1) var smooth_sampler: sampler;

fn look(at: vec2<f32>, dims: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(small, smooth_sampler, at / dims, 0.0).rgb;
}

fn pixel(p: vec2<i32>, last: vec2<i32>) -> vec3<f32> {
    return textureLoad(small, clamp(p, vec2<i32>(0), last), 0).rgb;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let dims = vec2<f32>(textureDimensions(small));
    let at = in.uv * dims;
    // the middle of the pixel up and to the left, and how far past it we are
    let c = floor(at - 0.5) + 0.5;
    let f = at - c;

    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    // the two in the middle in one look, between them: five looks instead of sixteen
    let w = w1 + w2;
    let mid = c + w2 / w;
    let near = c - 1.0;
    let far = c + 2.0;

    var sum = look(mid, dims) * (w.x * w.y);
    sum += look(vec2<f32>(mid.x, near.y), dims) * (w.x * w0.y);
    sum += look(vec2<f32>(mid.x, far.y), dims) * (w.x * w3.y);
    sum += look(vec2<f32>(near.x, mid.y), dims) * (w0.x * w.y);
    sum += look(vec2<f32>(far.x, mid.y), dims) * (w3.x * w.y);
    sum /= w.x * w.y + w.x * (w0.y + w3.y) + w.y * (w0.x + w3.x);

    let p = vec2<i32>(c);
    let last = vec2<i32>(dims) - vec2<i32>(1);
    let a = pixel(p, last);
    let b = pixel(p + vec2<i32>(1, 0), last);
    let d = pixel(p + vec2<i32>(0, 1), last);
    let e = pixel(p + vec2<i32>(1, 1), last);
    return vec4<f32>(clamp(sum, min(min(a, b), min(d, e)), max(max(a, b), max(d, e))), 1.0);
}
