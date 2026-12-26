// ASTROBONK's television: see src/turtle/tube.rs.
//
// A picture that has come a very long way. The tube is bent glass with a hundred fat lines on
// it; how much of what is on them is picture and how much is weather is one number.
//
// (Two files stand in front of this one, and each says where it gets `globals`, `crt` and `picture`:
// `crt.wgsl` for a set on a page, `crt_glass.wgsl` for the one that stands at the camp.)

struct Crt {
    // x = how clear the picture is (0 weather, 1 a window), y = a jolt just now (somebody bumped
    // the glass), z = the signal is gone (0..1), w = 1 where nothing may flicker
    signal: vec4<f32>,
    // x = switched on (1), off (0), and between them the picture on its way: a point, a line, a picture
    tube: vec4<f32>,
}

const LINES: f32 = 104.0;

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q.x + q.y * 57.31;
    let s = fract(vec3<f32>(r, r * 1.371, r * 0.731) * vec3<f32>(443.897, 441.423, 437.195));
    let d = dot(s, s.yzx + 19.19);
    return fract((s.x + d) * (s.y + d) + s.z);
}

// Slow noise along one line, 0..1.
fn drift(x: f32) -> f32 {
    let i = floor(x);
    let f = fract(x);
    return mix(hash(vec2<f32>(i, 7.0)), hash(vec2<f32>(i + 1.0, 7.0)), f * f * (3.0 - 2.0 * f));
}

// What is on the glass at `uv` of a set that is `size` pixels large, and how much of a glass is there.
fn shown(uv: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let aspect = size.x / max(size.y, 1.0);
    let calm = crt.signal.w;
    // (a day of seconds loses its fractions)
    let t = globals.time % 977.0;
    let bad = 1.0 - clamp(crt.signal.x, 0.0, 1.0);
    let jolt = crt.signal.y;
    let gone = crt.signal.z;

    // the glass bulges, and its corners are round
    let q = uv * 2.0 - 1.0;
    let b = q * (1.0 + vec2<f32>(0.036, 0.050) * (q.yx * q.yx));
    let half = vec2<f32>(aspect, 1.0);
    let c = abs(b) * half - (half - 0.24);
    let out = length(max(c, vec2<f32>(0.0))) + min(max(c.x, c.y), 0.0) - 0.24;
    let px = 2.0 / size.y;
    let glass = 1.0 - smoothstep(-px, px * 0.5, out);
    if glass <= 0.0 {
        return vec4<f32>(0.0);
    }

    // what the room puts on the glass whether there is a picture behind it or not
    let corner = (1.0 - b.x * b.x * 0.55) * (1.0 - b.y * b.y * 0.55);
    let g = b * half;
    let shine = smoothstep(0.045, 0.0, abs(length((g - vec2<f32>(-0.25, 0.65)) * vec2<f32>(0.80, 1.0)) - 1.36)) * smoothstep(0.15, -0.55, b.x + b.y * 0.2) * step(b.y, 0.0);

    // coming on it is a point, then a line, then a picture; going off, the other way round
    let power = clamp(crt.tube.x, 0.0, 1.0);
    let open = vec2<f32>(max(smoothstep(0.0, 0.42, power), 0.004), max(smoothstep(0.38, 1.0, power), 0.007));
    let there = b / open;
    let inside = step(max(abs(there.x), abs(there.y)), 1.0);
    // (what is left of the light is all in one place, and glows a little past its edge)
    let squeezed = 1.0 - smoothstep(0.38, 1.0, power);
    let off = max(abs(b) - open, vec2<f32>(0.0));
    let halo = exp(-dot(off * vec2<f32>(5.0, 13.0), off * vec2<f32>(5.0, 13.0)) * 2.0) * squeezed * smoothstep(0.0, 0.05, power);
    let dead = vec3<f32>(0.012, 0.015, 0.026) * (0.4 + 0.6 * max(corner, 0.0)) + vec3<f32>(0.75, 0.90, 1.0) * (shine * 0.20 + halo * 0.10);
    if inside < 0.5 {
        return vec4<f32>(dead, glass);
    }

    var p = there * 0.5 + 0.5;
    // the hold is worn: now and then the whole picture slips a frame, and the jolt starts it
    let slot = floor(t / 6.5);
    let slip = clamp((fract(t / 6.5) - 0.18) * 6.5 / 0.55, 0.0, 1.0);
    let slips = f32(hash(vec2<f32>(slot, 3.0)) < bad * 0.75) * (1.0 - calm);
    let roll = slips * slip * slip * (3.0 - 2.0 * slip) + jolt * 0.045 * sin(t * 47.0) * (1.0 - calm) + 0.0025 * bad * sin(t * 9.0);
    let y = p.y + roll;
    p.y = fract(y);

    let line = floor(p.y * LINES);
    let beat = floor(t * mix(24.0, 5.0, calm));
    // each line starts when it likes; a bar of trouble wanders up through them
    let bar = fract(p.y + t * 0.085 + drift(t * 0.23) * 0.5);
    let trouble = smoothstep(0.86, 0.93, bar) * (1.0 - smoothstep(0.95, 1.0, bar)) * bad;
    let shake = (hash(vec2<f32>(line, beat)) - 0.5) * (0.0035 + 0.016 * bad * bad + 0.10 * trouble + 0.05 * jolt + 0.25 * gone);
    p.x += shake + trouble * 0.035 * sin(p.y * 40.0 + t * 5.0);

    // colour that does not quite line up
    let split = vec2<f32>(0.0022 + 0.0050 * bad + 0.012 * jolt, 0.0);
    // (half a line of blur: a tube cannot do better)
    let soft = vec2<f32>(0.0, 0.0035);
    var col = vec3<f32>(
        textureSampleLevel(picture, picture_smp, p - split, 0.0).r,
        textureSampleLevel(picture, picture_smp, p, 0.0).g,
        textureSampleLevel(picture, picture_smp, p + split, 0.0).b,
    ) * 0.6;
    col += textureSampleLevel(picture, picture_smp, p + soft, 0.0).rgb * 0.2;
    col += textureSampleLevel(picture, picture_smp, p - soft, 0.0).rgb * 0.2;
    // a ghost of it a little to the right, off somebody else's roof
    col = mix(col, textureSampleLevel(picture, picture_smp, p - vec2<f32>(0.035, 0.0), 0.0).rgb, 0.16 * bad);
    let grey = dot(col, vec3<f32>(0.30, 0.55, 0.15));
    col = mix(col, vec3<f32>(0.92, 1.0, 0.96) * grey, 0.04 + 0.30 * bad);
    // weak signals come up out of the black
    col = col * (1.34 - 0.22 * bad) + vec3<f32>(0.010, 0.016, 0.022) * (0.5 + 2.0 * bad);

    // snow: long flecks, one line high
    let fleck = vec2<f32>(floor(p.x * 92.0 + hash(vec2<f32>(line, beat + 9.0)) * 3.0), line);
    let n = hash(fleck + vec2<f32>(beat * 17.0, beat * 5.0));
    let weather = clamp(0.03 + 0.30 * bad * bad + 0.55 * trouble + 0.35 * jolt, 0.0, 0.9);
    let snow = pow(n, 2.2);
    col = mix(col, vec3<f32>(snow * 0.72), max(weather * step(1.0 - weather * 0.9 - 0.05, hash(fleck.yx + beat * 3.0)) , gone * 0.92));

    // the black between two frames, when one is going by
    let gap = min(p.y, 1.0 - p.y);
    col *= mix(1.0, smoothstep(0.0, 0.03, gap), clamp(slips * step(0.001, slip) * step(slip, 0.999), 0.0, 1.0));

    // the lines themselves, unless they are finer than the screen they are on
    let fine = clamp(size.y / LINES * 0.5, 0.0, 1.0);
    let row = 0.5 - 0.5 * cos(b.y * 0.5 * LINES * 6.2831853);
    col *= 1.0 - 0.30 * row * fine;
    // it breathes with the mains, darkens to the corners, and catches the light once
    col *= 1.0 + 0.035 * sin(t * 7.3) * bad * (1.0 - calm);
    col *= 0.30 + 0.86 * pow(max(corner, 0.0), 0.55);
    // (all of it in one line is a bright line, for whoever has nothing against that)
    col = mix(col, vec3<f32>(0.80, 0.93, 1.0) * mix(0.95, 0.45, calm), squeezed * 0.85);
    col += vec3<f32>(0.75, 0.90, 1.0) * shine * 0.20;
    return vec4<f32>(col, glass);
}
