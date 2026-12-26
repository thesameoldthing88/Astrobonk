// How alive the Dark Moon is just now: what ground.wgsl, scenery.wgsl and bloom.wgsl all go by in a
// spore bloom, so that the veins, the hats and the small ones light up, hold their breath and go out
// together. See src/events/bloom/looks.rs, which fills it in; all nought means that there is none.
#define_import_path astrobonk::life

struct Life {
    // how bright whatever is alive is (1 = wide open); metres the wave has run, there and back in
    // one count (less than nothing: it has not left); how fast it is, m/s; how far it is to the
    // far side, m
    life: vec4<f32>,
    // where it was set off; how far everything has opened, 0..1
    from_: vec4<f32>,
}

// Seconds since the wave last came by here (less than nothing: it has yet to), and whether that was
// on its way home. `lead`: metres to put it ahead of itself by, for whoever wants its edge torn.
// (events/bloom.rs, `gone_by`, says the same to the rules)
fn gone_by(l: Life, up: vec3<f32>, lead: f32) -> vec2<f32> {
    if l.life.y < 0.0 {
        return vec2<f32>(-9.0, 0.0);
    }
    let ran = l.life.y + lead;
    let d = atan2(length(cross(up, l.from_.xyz)), dot(up, l.from_.xyz)) * 0.31830989 * l.life.w;
    let home = (ran + d - 2.0 * l.life.w) / l.life.z;
    if home >= 0.0 {
        return vec2<f32>(home, 1.0);
    }
    return vec2<f32>((ran - d) / l.life.z, 0.0);
}

// The front itself, as it goes through: 1, and gone in a third of a second.
fn flash(gone: vec2<f32>) -> f32 {
    return select(0.0, exp(-max(gone.x, 0.0) * 7.0), gone.x >= 0.0);
}

// How much of its light it has given up: the wave takes it, and leaves next to nothing. Behind the
// first pass it comes back, each in its own time (`own`, 0..1), so that there is something for the
// wave to take on its way home; after that it is dark.
fn spent(gone: vec2<f32>, own: f32) -> f32 {
    if gone.x < 0.0 {
        return 0.0;
    }
    let again = (1.0 - gone.y) * smoothstep(1.8 + own * 1.2, 3.2 + own * 1.2, gone.x);
    return smoothstep(0.05, 0.42, gone.x) * (0.90 - 0.82 * again);
}
