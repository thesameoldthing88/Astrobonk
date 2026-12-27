// How alive the Dark Moon is just now: what ground.wgsl, scenery.wgsl and bloom.wgsl all go by in a
// spore bloom, so that the veins, the hats and the small ones light up, hold their breath and go out
// together. See src/events/bloom/looks.rs; all nought means that there is none.
#define_import_path astrobonk::life

// What the ground and the furniture are told of a bloom, when it comes on and when somebody strikes
// a cap (looks.rs, `Told`). The rest they work out by the clock: `life_now`.
struct Bloom {
    // when it came on (globals.time); seconds until all is open; seconds of it in all; seconds of
    // them that it takes to shut (nought: there is no bloom)
    span: vec4<f32>,
    // when it was struck; seconds of breath held (nought: nobody has struck); seconds the wave
    // takes, there and back; seconds the last of it takes
    struck: vec4<f32>,
    // where; metres from there to the far side
    from_: vec4<f32>,
}

struct Life {
    // how bright whatever is alive is (1 = wide open); metres the wave has run, there and back in
    // one count (less than nothing: it has not left); how fast it is, m/s; how far it is to the
    // far side, m
    life: vec4<f32>,
    // where it was set off; how far everything has opened, 0..1
    from_: vec4<f32>,
}

// The eight numbers, just now. (looks.rs, `life_of`, says the same, line for line.)
fn life_now(b: Bloom, now: f32) -> Life {
    if b.span.w <= 0.0 {
        return Life(vec4<f32>(0.0), vec4<f32>(0.0));
    }
    let age = now - b.span.x;
    let opened = clamp((age - 0.05) / (b.span.y - 0.1), 0.0, 1.0) * clamp((b.span.z - age) / (b.span.w - 0.3), 0.0, 1.0);
    // it comes on, and then it breathes
    var light = smoothstep(0.2, b.span.y, age) * (1.0 + 0.09 * sin(age * 2.1));
    var ran = -1.0;
    let speed = 2.0 * b.from_.w / b.struck.z;
    let held = b.struck.y;
    if held > 0.0 {
        // ...in, and holds it; and lets it out...
        let since = now - b.struck.x;
        light *= 1.0 - 0.78 * smoothstep(0.0, 0.42, since) + 1.23 * smoothstep(held - 0.25, held, since) - 0.45 * smoothstep(held, held + 1.0, since);
        let home = since - held - b.struck.z;
        if home >= 0.0 {
            // ...and when it has been round, everything lets go of what is left, wherever it stands
            light = 0.10 + 1.30 * smoothstep(0.0, 0.22, home) - 1.40 * smoothstep(0.45, b.struck.w, home);
        } else if since >= held {
            ran = (since - held) * speed;
        }
    }
    return Life(vec4<f32>(light, ran, speed, b.from_.w), vec4<f32>(b.from_.xyz, opened));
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
