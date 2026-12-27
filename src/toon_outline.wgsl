// ASTROBONK toon ink (locked direction #7) — see src/toon.rs.
//
// One fullscreen pass after tonemapping: ink where the depth prepass jumps (silhouettes) and
// where the normal prepass turns (creases), a lit rim just inside every silhouette that faces
// the sun, and by night a cold one along the top of whatever stands on the ground. Screen-space,
// so its cost is the same for one enemy or twelve hundred, and every mesh any system spawns gets
// it with no per-material work. (A rim in the lighting shader would light every grazing stretch
// of ground too — here it only finds real edges.)

#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput

struct ToonInk {
    // rgb = ink color, a = silhouette opacity
    color: vec4<f32>,
    // x = depth edge threshold, y = normal edge threshold, z = line width (px), w = camera near
    params: vec4<f32>,
    // x/y = fade start/end distance (m), z = crease opacity, w = how far round the edges of things
    // a sun behind them reaches (an eclipse; 0 = not at all)
    fade: vec4<f32>,
    // xyz = world direction toward the sun, w = rim strength (0 = no sun)
    rim: vec4<f32>,
    // rgb = the sun's color
    rim_color: vec4<f32>,
    // rgb = the light along an edge by night, w = how much of a night it is
    night: vec4<f32>,
    // xyz = up, where he stands
    up: vec4<f32>,
    // television snow, instead of whatever is further off than that: x = how much of the sky is
    // (0 = there is none), y/z = the metres at which it begins and at which there is nothing else,
    // w = which picture of it this is, a whole number
    snow: vec4<f32>,
    // x = how well what is bigger than the world comes through it, y = 1 where nothing may flicker,
    // z = how far down the picture the horizon is in the middle of it, w = and how much further at
    // its sides (times the square of the way there)
    signal: vec4<f32>,
}

@group(0) @binding(0) var screen_texture: texture_2d<f32>;
@group(0) @binding(1) var screen_sampler: sampler;
@group(0) @binding(2) var depth_texture: texture_depth_2d;
@group(0) @binding(3) var normal_texture: texture_2d<f32>;
@group(0) @binding(4) var<uniform> ink: ToonInk;

fn clamp_px(p: vec2<i32>, dims: vec2<i32>) -> vec2<i32> {
    return clamp(p, vec2<i32>(0), dims - vec2<i32>(1));
}

fn depth_at(p: vec2<i32>, dims: vec2<i32>) -> f32 {
    return textureLoad(depth_texture, clamp_px(p, dims), 0);
}

fn normal_at(p: vec2<i32>, dims: vec2<i32>) -> vec3<f32> {
    return textureLoad(normal_texture, clamp_px(p, dims), 0).xyz * 2.0 - vec3<f32>(1.0);
}

// Smoke and dust are drawn without a normal (`bits::cloud`): soft things, that take no crease,
// give none to what they are in front of, and are outlined in a deeper shade of themselves.
fn soft(n: vec3<f32>) -> bool {
    return dot(n, n) < 0.25;
}

// How far the surface turns between here and the neighbour at `p`.
fn turned(nc: vec3<f32>, p: vec2<i32>, dims: vec2<i32>) -> f32 {
    let n = normal_at(p, dims);
    return select(1.0 - dot(nc, n), 0.0, soft(n));
}

// The picture with its lines.
fn inked(color: vec4<f32>, p: vec2<i32>, dims: vec2<i32>) -> vec4<f32> {
    // Reverse-Z: 0 is infinitely far. The sky never gets ink; a silhouette's line lies on the
    // near object's side of the edge, so it hugs the shape instead of haloing it.
    let dc = depth_at(p, dims);
    if dc <= 0.0 {
        return color;
    }
    // Infinite reverse-Z perspective: view distance = near / depth.
    let dist = ink.params.w / dc;
    let fade = 1.0 - smoothstep(ink.fade.x, ink.fade.y, dist);
    if fade <= 0.0 {
        return color;
    }

    let w = max(1, i32(round(ink.params.z * f32(dims.y) / 720.0)));
    let l = depth_at(p - vec2<i32>(w, 0), dims);
    let r = depth_at(p + vec2<i32>(w, 0), dims);
    let u = depth_at(p - vec2<i32>(0, w), dims);
    let d = depth_at(p + vec2<i32>(0, w), dims);

    // Silhouette: the second difference of reverse-Z depth is ~0 on any plane however
    // steeply it is seen (depth is linear in screen space there), so grazing ground never
    // inks; it goes strongly negative on the near side of a depth jump or a convex ridge.
    let lap = max(-(l + r - 2.0 * dc), -(u + d - 2.0 * dc)) / dc;
    let t = ink.params.x;
    let silhouette = smoothstep(t, t * 2.0, lap) * ink.color.a;

    // Crease: normals turning between this pixel and a neighbour. Both sides of the turn
    // ink, so a crease (and the foot of a body standing on the ground, where the depth
    // barely jumps) reads as a line as bold as a silhouette's.
    let here = textureLoad(normal_texture, p, 0);
    let nc = here.xyz * 2.0 - vec3<f32>(1.0);
    // a neighbour that is sky (depth 0) has no normal to compare — the silhouette covers it
    if soft(nc) {
        return vec4<f32>(mix(color.rgb, color.rgb * vec3<f32>(0.50, 0.50, 0.66), silhouette * fade), color.a);
    }
    var turn = 0.0;
    if l > 0.0 { turn = max(turn, turned(nc, p - vec2<i32>(w, 0), dims)); }
    if r > 0.0 { turn = max(turn, turned(nc, p + vec2<i32>(w, 0), dims)); }
    if u > 0.0 { turn = max(turn, turned(nc, p - vec2<i32>(0, w), dims)); }
    if d > 0.0 { turn = max(turn, turned(nc, p + vec2<i32>(0, w), dims)); }
    let n = ink.params.y;
    let crease = smoothstep(n, n + 0.2, turn) * ink.fade.z;

    // Rim: within a few line widths of a silhouette (a much farther pixel nearby), on
    // surfaces turned toward the sun. The night side's normals face away — no rim there.
    var rim = 0.0;
    var cold = 0.0;
    // (what the normal carries beside itself: 1, or 0 for the ground and a third for rock)
    let night = ink.night.w * here.w;
    let toward = dot(nc, ink.rim.xyz);
    // (round what stands there, that is; round the ground there is only more ground)
    let round = here.w * smoothstep(0.1 - ink.fade.w, 0.35 - ink.fade.w, toward);
    let sunward = max(smoothstep(0.1, 0.35, toward), round) * ink.rim.w;
    if sunward > 0.0 || night > 0.0 {
        var jump = 0.0;
        for (var k = 2; k <= 3; k++) {
            let o = w * k;
            jump = max(jump, dc - depth_at(p - vec2<i32>(o, 0), dims));
            jump = max(jump, dc - depth_at(p + vec2<i32>(o, 0), dims));
            jump = max(jump, dc - depth_at(p - vec2<i32>(0, o), dims));
            jump = max(jump, dc - depth_at(p + vec2<i32>(0, o), dims));
        }
        let edge = smoothstep(0.08, 0.16, jump / dc);
        rim = edge * sunward * fade;
        // By night the light there is comes off the sky, so it lies along the tops of things:
        // the only thing that tells a dark enemy from dark ground. Never on the ground itself,
        // or every rise in it would shout as loud as what is coming over it.
        if night > 0.0 {
            cold = edge * smoothstep(-0.30, 0.35, dot(nc, ink.up.xyz)) * here.w * fade * (1.0 - 0.6 * smoothstep(20.0, 65.0, dist));
        }
    }
    let lit = color.rgb * (1.0 + rim) + ink.rim_color.rgb * (rim * 0.25) + ink.night.rgb * cold;

    let a = max(silhouette, crease) * fade;
    return vec4<f32>(mix(lit, ink.color.rgb, a), color.a);
}

// ------------------------------------------------------------------ the picture goes (whiteout.rs)

// How many lines a set has, and how many of them long a fleck of snow is.
const LINES: f32 = 252.0;
const FLECK: f32 = 3.0;
// From so far off it is not of this world, metres.
const BEYOND: f32 = 90.0;
// An empty channel (linear): along the horizon, where the light is that it gives off, and overhead.
const SNOW_LOW: vec3<f32> = vec3<f32>(0.66, 0.66, 0.77);
const SNOW_HIGH: vec3<f32> = vec3<f32>(0.185, 0.175, 0.285);

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q.x + q.y * 57.31;
    let s = fract(vec3<f32>(r, r * 1.371, r * 0.731) * vec3<f32>(443.897, 441.423, 437.195));
    let d = dot(s, s.yzx + 19.19);
    return fract((s.x + d) * (s.y + d) + s.z);
}

// Is there something bigger than the world at `uv`?
fn beyond(uv: vec2<f32>, dims: vec2<i32>) -> f32 {
    let d = depth_at(vec2<i32>(uv * vec2<f32>(dims)), dims);
    return select(0.0, 1.0, d > 0.0 && ink.params.w / max(d, 1e-9) > BEYOND);
}

fn weather(clean: vec4<f32>, uv: vec2<f32>, p: vec2<i32>, dims: vec2<i32>) -> vec4<f32> {
    let dc = depth_at(p, dims);
    let dist = select(1.0e6, ink.params.w / max(dc, 1e-9), dc > 0.0);
    if dist < ink.snow.y {
        return clean;
    }
    let beat = ink.snow.w;
    let calm = ink.signal.y;
    let aspect = f32(dims.x) / f32(dims.y);
    // long flecks, one line high, and no line begins where the last one did
    let line = floor(uv.y * LINES);
    let along = uv.x * LINES * aspect / FLECK + hash(vec2<f32>(line, beat)) * 13.0;
    let cell = vec2<f32>(floor(along), line);
    let n = hash(cell + beat * vec2<f32>(17.0, 5.0));
    let m = hash(cell.yx + beat * vec2<f32>(3.0, 11.0) + 0.5);

    // how much of what is there is lost: nothing up to where it begins, all of it from where it is
    // thick; and the sky as much as it says
    let far = dist > BEYOND;
    let lost = select(smoothstep(ink.snow.y, ink.snow.z, dist), ink.snow.x, far);
    if m >= lost {
        return clean;
    }

    // ---- light: it stands along the horizon like a wall of it, and is nearly dark overhead. The
    // ground goes into it without an edge: there is nothing out there to be the edge of
    let x = uv.x - 0.5;
    let rise = ink.signal.z + ink.signal.w * x * x - uv.y;
    let light = mix(SNOW_LOW, SNOW_HIGH, smoothstep(0.0, 0.58, rise)) * mix(0.62, 1.0, smoothstep(ink.snow.z, ink.snow.z * 3.5, dist));

    // ---- the snow itself, and a bar of trouble that wanders up through it
    let bar = fract(uv.y + beat * 0.0045);
    let trouble = smoothstep(0.80, 0.90, bar) * (1.0 - smoothstep(0.93, 1.0, bar)) * (1.0 - calm);
    let fleck = mix(0.56 + 0.72 * pow(n, 1.5) - 0.20 * step(0.90, m / max(lost, 0.01)), 0.80, 0.62 * calm);
    var snow = light * (fleck + 0.35 * trouble);

    // ---- and whoever comes through it, a line at a time and not quite where he ought to be: a
    // shape before he is a man, and in it up to his knees
    if ink.signal.x > 0.0 && far {
        let slip = (hash(vec2<f32>(line, beat + 9.0)) - 0.5) * (0.0022 + 0.026 * trouble) * (1.0 - calm);
        let at = uv + vec2<f32>(slip, 0.0);
        let clear = smoothstep(-0.01, 0.135, rise);
        if beyond(at, dims) > 0.0 {
            let w = vec2<f32>(1.0 / aspect, 1.0) * 2.4 / 720.0;
            let inside = min(min(beyond(at - vec2<f32>(w.x, 0.0), dims), beyond(at + vec2<f32>(w.x, 0.0), dims)), beyond(at - vec2<f32>(0.0, w.y), dims));
            let c = textureSampleLevel(screen_texture, screen_sampler, at, 0.0).rgb;
            let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
            var him = mix(vec3<f32>(lum), c, 0.74) * vec3<f32>(0.33, 0.33, 0.41);
            him = mix(ink.color.rgb, him, 0.12 + 0.88 * inside);
            // (all but his eyes, and they are the one warm thing out there)
            him = mix(him, vec3<f32>(1.0, 0.93, 0.74), smoothstep(0.45, 0.62, lum) * smoothstep(0.10, 0.20, c.r - c.b));
            // the further off, the paler
            let air = 1.0 - (1.0 - 0.46 * smoothstep(170.0, 235.0, dist)) * clear;
            him = mix(him, light * 0.86, 0.07 + 0.93 * air);
            // and one fleck in eleven is still only snow
            let through = ink.signal.x * (1.0 - step(0.91 - 0.35 * trouble - 0.5 * air, hash(cell.yx * 1.31 + beat * 7.0)));
            snow = mix(snow, him, through);
        } else {
            // (and a ghost of him, off somebody else's roof)
            snow *= 1.0 - 0.16 * ink.signal.x * clear * beyond(at - vec2<f32>(0.019, 0.0), dims);
        }
    }
    return vec4<f32>(snow * (1.0 - 0.07 * f32(i32(line) & 1)), clean.a);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(screen_texture, screen_sampler, in.uv);
    let dims = vec2<i32>(textureDimensions(depth_texture));
    let p = vec2<i32>(in.position.xy);
    let out = inked(color, p, dims);
    if ink.snow.x <= 0.0 {
        return out;
    }
    return weather(out, in.uv, p, dims);
}
