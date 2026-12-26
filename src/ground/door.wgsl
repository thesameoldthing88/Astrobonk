// Somebody's front door, as the ground sees it: the light of its lamp, what falls out of the gap,
// and the bell going round the world. For every ground there is (`ground.wgsl`, and the glass of
// `worlds/pebble/marble.wgsl`); what it is told is `door/look.rs`, `OnTheGround`.
#define_import_path astrobonk::front_door

struct Door {
    // where it stands; w = how bright its lamp is, and below nought there is no door here
    at: vec4<f32>,
    // which way it looks; w = metres of gap that light falls out of
    way: vec4<f32>,
    // x, y = how far round the world its two notes are (radians, below nought: not yet), z = how
    // much there is of them, w = how warm the lamp is
    rung: vec4<f32>,
}

// (a lantern's light: solved for in `ground.wgsl`, where the lamps of the Dark Moon have it too)
const LANTERN: vec3<f32> = vec3<f32>(1.0, 0.70, 0.36);

// 0 below `at`, 1 above, with an edge one pixel soft however far away it is.
fn above(at: f32, x: f32, w: f32) -> f32 {
    return smoothstep(at - w, at + w, x);
}

// The light of the door on the ground, as the paint would have it: `drawn` = how much of a light the
// paint here shows, `sunny` = how much of it the sun leaves over.
const COLD: vec3<f32> = vec3<f32>(0.34, 0.50, 0.92);
const HEARTH: vec3<f32> = vec3<f32>(1.32, 0.90, 0.40);
const NOTE: vec3<f32> = vec3<f32>(1.55, 1.20, 0.66);
fn at_the_door(d: Door, up: vec3<f32>, radius: f32, px: f32, torn: f32, drawn: f32, sunny: f32) -> vec3<f32> {
    if d.at.w < 0.0 {
        return vec3<f32>(0.0);
    }
    var light = vec3<f32>(0.0);
    let c = dot(up, d.at.xyz);
    // metres from its foot, to its right and out in front
    let q = (up - d.at.xyz * c) * radius;
    let w = clamp(px, 0.02, 0.8);
    if c > 0.0 && dot(q, q) < 240.0 {
        let p = vec2<f32>(dot(q, cross(d.at.xyz, d.way.xyz)), dot(q, d.way.xyz));
        // under the lamp: two flat steps, a little longer than they are wide
        let r = length((p - vec2<f32>(0.05, 1.9)) * vec2<f32>(1.0, 0.86)) + torn * 0.55;
        let pool = 0.17 * (1.0 - above(3.9, r, w)) + 0.23 * (1.0 - above(2.2, r, w));
        light += mix(COLD, LANTERN, d.rung.w) * pool * d.at.w;
        // out of the gap: from the edge of the door, straight ahead and a good deal to the left
        let gap = d.way.w;
        if gap > 0.01 && p.y > 0.0 {
            let right = 0.63 + 0.05 * p.y - p.x;
            let left = p.x - (0.63 - gap - (0.16 + 0.5 * gap) * p.y);
            let side = min(right, left) + torn * 0.07 * p.y;
            let far = p.y + torn * 0.8;
            // (it runs out, step by step: a light has no hem)
            let steps = 0.20 * (1.0 - above(13.2, far, w)) + 0.26 * (1.0 - above(10.0, far, w)) + 0.32 * (1.0 - above(7.4, far, w))
                + 0.38 * (1.0 - above(5.0, far, w)) + 0.42 * (1.0 - above(2.5, far, w));
            light += HEARTH * steps * above(0.0, side, w) * clamp(gap * 8.0, 0.0, 1.0);
        }
    }
    // the bell, going round, the way a sound is drawn: a line with a torn edge, two more behind it, each
    // of them thinner and fainter than the last, and no more than a breath of light in between
    let away = acos(clamp(c, -1.0, 1.0)) * radius;
    for (var i = 0; i < 2; i++) {
        let head = d.rung[i];
        if head >= 0.0 {
            let back = head * radius - away + torn * 0.5;
            if back > -1.0 && back < 11.0 {
                let line = (1.0 - above(0.46, back, w)) * above(0.0, back, w)
                    + 0.56 * (1.0 - above(1.94, back, w)) * above(1.60, back, w)
                    + 0.30 * (1.0 - above(3.36, back, w)) * above(3.12, back, w);
                let wash = 0.13 * (1.0 - above(3.4, back, w)) * above(0.0, back, w);
                light += (NOTE * line + LANTERN * wash) * d.rung.z / max(drawn * sunny, 0.2);
            }
        }
    }
    return light * drawn * sunny;
}
