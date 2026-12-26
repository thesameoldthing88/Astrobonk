// Glass with ribbons in it: PEBBLE herself (marble.wgsl), the marbles that hang in her sky, the ones
// that rolled away from the others, and the ones the Hand flicks (ball.wgsl). One glass for all of
// them, so that anybody can see what he is standing on.
//
// It is drawn, not traced. A look goes in, is bent once, and meets a ribbon of cream a little way
// down, or else one of bubblegum further down, or else what is at the bottom: three painted layers,
// each at a depth of its own, and that is all it takes for them to slide over each other as he walks.
#define_import_path astrobonk::glass

// How much a look is bent where it goes in. (A little less than real glass does it: more, and the
// ribbons lie flat under the surface and there is nothing to walk over.)
const BENT: f32 = 0.7246;

// 0 below `at`, 1 above, with an edge one pixel soft however far away it is.
fn past(at: f32, x: f32, w: f32) -> f32 {
    return smoothstep(at - w, at + w, x);
}

// How the ribbons of a marble are wound: from pole to pole, `arms` of each colour, `twist` radians of
// turn on the way per radian of the way.
struct Wind {
    pole: vec3<f32>,
    side: vec3<f32>,
    front: vec3<f32>,
    arms: f32,
    twist: f32,
}

// Above nought there is cream here, below it bubblegum; at one and at minus one we are on the middle
// line of a ribbon.
fn wound(d: vec3<f32>, w: Wind) -> f32 {
    let high = asin(clamp(dot(d, w.pole), -1.0, 1.0));
    let round = atan2(dot(d, w.front), dot(d, w.side));
    return sin(w.arms * round + w.twist * high + 0.35 * sin(3.0 * round - 4.0 * high));
}

// Where a look that is under way at `p` (from the middle of the ball) comes within `r` of its middle.
fn down_to(p: vec3<f32>, into: vec3<f32>, r: f32) -> vec3<f32> {
    let b = dot(p, into);
    let c = dot(p, p) - r * r;
    return p + into * (-b - sqrt(max(b * b - c, 0.0)));
}

// What a marble is made of, colour by colour.
struct Glass {
    // bubblegum: its shaded edge, itself, and the light along its middle
    under: vec3<f32>,
    pink: vec3<f32>,
    pale: vec3<f32>,
    // cream: the same three
    toast: vec3<f32>,
    cream: vec3<f32>,
    milk: vec3<f32>,
    // what is at the bottom where neither of them is
    deep: vec3<f32>,
    // the one thread
    thread: vec3<f32>,
}

// What one sees in there. `p` = where the look goes in (from the middle of the ball, `r` across the
// radius), `into` = which way it goes on, `px` = how much of the ribbons' winding a pixel covers for
// every metre of it.
fn inside(p: vec3<f32>, into: vec3<f32>, r: f32, sun: vec3<f32>, w: Wind, g: Glass, px: f32) -> vec3<f32> {
    let a = normalize(down_to(p, into, r * 0.955));
    let b = normalize(down_to(p, into, r * 0.870));
    let c = normalize(down_to(p, into, r * 0.770));
    let soft = clamp(px * (w.arms + w.twist) * 0.40 / r, 0.004, 0.45);
    // the bottom of it: the next turn of the same two ribbons, too deep to have a colour
    var col = mix(g.deep, g.under, past(0.0, -wound(c, w), soft));
    // bubblegum, and the shade of the cream one on it
    let low = -wound(b, w);
    let up = dot(b, sun);
    let lean = (sun - b * up) / max(up, 0.35) * 0.085;
    var pink = mix(g.under, g.pink, past(0.36, low, soft));
    pink = mix(pink, g.pale, past(0.93, low, soft));
    pink = mix(pink, pink * vec3<f32>(0.70, 0.58, 0.84), past(0.10, wound(normalize(b + lean), w), soft));
    col = mix(col, pink, past(0.02, low, soft));
    // cream, over all of it
    let high = wound(a, w);
    var cream = mix(g.toast, g.cream, past(0.27, high, soft));
    cream = mix(cream, g.milk, past(0.80, high, soft));
    col = mix(col, cream, past(0.12, high, soft));
    // and one thin thread, nearly at the top
    let t = wound(normalize(down_to(p, into, r * 0.983)), w);
    return mix(col, g.thread, 1.0 - past(0.05, abs(t + 0.34), soft));
}

// Every cartoon marble has one: a window with four panes. It stays under the sun, `wide` across and
// `high` up (halves of a pane, in the ball's own metres), and it means that there is a room.
fn window(n: vec3<f32>, sun: vec3<f32>, axis: vec3<f32>, r: f32, wide: f32, high: f32, px: f32) -> f32 {
    let x = normalize(cross(axis, sun));
    let y = cross(sun, x);
    let front = dot(n, sun);
    if front <= 0.0 {
        return 0.0;
    }
    // (along its own lines of longitude, or it would lie on the ball like a label)
    let q = vec2<f32>(atan2(dot(n, x), front), asin(clamp(dot(n, y), -1.0, 1.0))) * r;
    let bar = wide * 0.14;
    let round = wide * 0.27;
    let off = abs(abs(q) - vec2<f32>(wide + bar, high + bar)) - vec2<f32>(wide, high) + round;
    let away = min(max(off.x, off.y), 0.0) + length(max(off, vec2<f32>(0.0))) - round;
    return 1.0 - past(0.0, away, clamp(px * 0.6, 0.004, 0.5));
}

// The light that runs round the edge of glass, in three flat steps and a line.
fn edge_light(facing: f32) -> f32 {
    let f = 1.0 - clamp(facing, 0.0, 1.0);
    let w = clamp(fwidth(f), 0.002, 0.05);
    return 0.17 * past(0.60, f, w) + 0.22 * past(0.76, f, w) + 0.25 * past(0.87, f, w) + 0.34 * past(0.945, f, w);
}
