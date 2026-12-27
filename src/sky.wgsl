// ASTROBONK's painted sky — see src/sky.rs.
//
// One fullscreen triangle behind everything (depth 0, so only pixels no geometry covered are
// ever shaded), coloured from the ray through the pixel. Everything here is drawn the way a
// background painter would: flat shapes in a few steps with a soft brushed edge, never a
// photograph. It is painted in SCREEN colours, which is the space paint mixes nicely in, and
// the world's grade and tone curve are run backwards once at the very end (`ungrade`).

#import bevy_pbr::mesh_view_bindings::{view, globals}
#import astrobonk::heavens::{Heaven, ungrade, noise_in, ease, glint, face_of, star_layer, deep_sky, northern_lights}

struct Sky {
    // toward the sun; w = how much of its disc is left (1 whole .. 0 gone out)
    sun: vec4<f32>,
    // disc colour; w = angular radius
    sun_disc: vec4<f32>,
    // ring colour; w = 1 for a sun in eclipse
    sun_ring: vec4<f32>,
    // x = planet radius, y = scale height of the air (m), z = how thick, w = the sun's eaten rim
    air: vec4<f32>,
    // rgb; w = how far daylight veils the stars
    air_day: vec4<f32>,
    // the bright band hugging the horizon; w = drifting dust streaks
    air_low: vec4<f32>,
    air_dusk: vec4<f32>,
    // rgb; w = how thick the high thin haze is that carries the horizon's colour up the sky
    air_night: vec4<f32>,
    // all that is behind the air (heavens.wgsl, which the ice of BRRRR-9 asks as well)
    deep: Heaven,
    // toward the Earth; w = angular radius (0 = this sky has none)
    earth: vec4<f32>,
    // the Earth's own axes in the world's (y = its north); x.w = cloud drift, y.w = home's pulse
    earth_x: vec4<f32>,
    earth_y: vec4<f32>,
    earth_z: vec4<f32>,
    // sea deep, sea, shallows, forest, grass, sand, ice, cloud, night, rim
    earth_paint: array<vec4<f32>, 10>,
    // two small moons: toward, angular radius
    moons: array<vec4<f32>, 2>,
    moon_paint: vec4<f32>,
    // things that look back: toward, how far open; then pupil offset, size, tilt
    eyes: array<vec4<f32>, 4>,
    gaze: array<vec4<f32>, 4>,
    eye_paint: vec4<f32>,
    // a falling star: head (w = brightness), tail
    streak: array<vec4<f32>, 2>,
    // the Earth before the sun: x = there is one, y = the ring of fire, z = the bead at its rim,
    // w = how dark it is
    eclipse: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> sky: Sky;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var noise_tex: texture_3d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var noise_smp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var earth_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var earth_smp: sampler;

struct Ray {
    @builtin(position) clip: vec4<f32>,
    @location(0) ray: vec3<f32>,
}

@vertex
fn vertex(@location(0) position: vec3<f32>) -> Ray {
    var out: Ray;
    out.clip = vec4<f32>(position.xy, 0.0, 1.0);
    // through this corner of the near plane (reverse-Z: depth 1)
    let near = view.world_from_clip * vec4<f32>(position.xy, 1.0, 1.0);
    out.ray = near.xyz / near.w - view.world_position;
    return out;
}

// The noise block, on the sky's own bindings.
fn noise(p: vec3<f32>) -> vec4<f32> {
    return noise_in(noise_tex, noise_smp, p);
}

fn draw_earth(d: vec3<f32>, under: vec3<f32>, px: f32) -> vec3<f32> {
    let er = sky.earth.w;
    let q = (d - sky.earth.xyz) / er;
    let q2 = dot(q, q);
    let t = sqrt(q2);
    let sun = sky.sun.xyz;
    let edge = px / er;
    let alive = smoothstep(0.0, 0.15, sky.sun.w);
    // how much sun the limb here catches
    let limb = q / max(t, 1e-4);
    let limb_lit = smoothstep(-0.35, 0.55, dot(limb, sun) + 0.25 * dot(-sky.earth.xyz, sun)) * alive;

    // the glow outside it, in three painted steps
    let fall = exp(-max(t - 1.0, 0.0) * 7.0);
    let glow = 0.30 * ease(0.80, 0.04, fall) + 0.17 * ease(0.56, 0.05, fall) + 0.10 * ease(0.30, 0.06, fall);
    var col = mix(under, sky.earth_paint[9].rgb, glow * (0.16 + 0.84 * limb_lit));
    if t > 1.0 + edge {
        return col;
    }

    let n = q - sky.earth.xyz * sqrt(max(1.0 - q2, 0.0));
    let o = vec3<f32>(dot(n, sky.earth_x.xyz), dot(n, sky.earth_y.xyz), dot(n, sky.earth_z.xyz));
    let uv = vec2<f32>(atan2(-o.z, o.x) * 0.159155 + 0.5, 0.5 - asin(clamp(o.y, -1.0, 1.0)) * 0.318310);
    // the map was painted at about this size: its own softness is one texel
    let map = textureSampleLevel(earth_tex, earth_smp, uv, 0.0);
    let soft = clamp(edge * 1.6, 0.02, 0.2);

    // sea in three blues, the shallows hugging every coast
    var ground = mix(sky.earth_paint[0].rgb, sky.earth_paint[1].rgb, ease(0.10, soft, map.r + 0.10 * (map.a - 0.5)));
    ground = mix(ground, sky.earth_paint[2].rgb, ease(0.30, soft, map.r));
    // land: forest, grass, sand, ice
    var land = mix(sky.earth_paint[3].rgb, sky.earth_paint[4].rgb, ease(0.30, soft, map.g));
    land = mix(land, sky.earth_paint[5].rgb, ease(0.56, soft, map.g));
    land = mix(land, sky.earth_paint[6].rgb, ease(0.82, soft, map.g));
    let shore = ease(0.5, soft, map.r);
    ground = mix(ground, land, shore);

    // clouds ride a little over it all, and drop a shadow away from the sun
    let slide = vec2<f32>(sky.earth_x.w, 0.0);
    let s2 = vec2<f32>(dot(sun, sky.earth_z.xyz), -dot(sun, sky.earth_y.xyz)) * 0.008;
    let shade = ease(0.60, soft, textureSampleLevel(earth_tex, earth_smp, uv + slide + s2, 0.0).b);
    let cloud = textureSampleLevel(earth_tex, earth_smp, uv + slide, 0.0).b;
    ground *= 1.0 - 0.38 * shade;
    let white = ease(0.60, soft, cloud);
    ground = mix(ground, sky.earth_paint[7].rgb * mix(0.80, 1.0, ease(0.74, soft, cloud)), white * 0.96);

    // the sun on the sea
    let h = normalize(sun - sky.earth.xyz);
    ground = mix(ground, sky.earth_paint[7].rgb, 0.85 * ease(0.9984, 0.0006, dot(n, h)) * (1.0 - shore) * (1.0 - white));

    // day, dusk, night: three flat steps, the middle one leaning violet
    let ndl = dot(n, sun);
    let day = ease(0.02, 0.035, ndl) * alive;
    let full = ease(0.27, 0.035, ndl) * alive;
    let night = sky.earth_paint[8].rgb * (0.80 + 0.55 * white + 0.32 * shore);
    var lit = mix(ground * vec3<f32>(0.52, 0.50, 0.72), ground, full);
    lit = mix(night, lit, day);

    // the rim of air: a line drawn round the lit side, and a breath of it round the dark one
    let rim = smoothstep(0.84, 1.0, t);
    lit = mix(lit, sky.earth_paint[9].rgb, rim * (0.12 + 0.38 * limb_lit) + 0.62 * ease(0.968, 0.012, t) * limb_lit);

    // Somebody left a light on.
    let home = normalize(vec3<f32>(0.6957, 0.6157, 0.3699));
    let hv = o - home;
    let hp = vec2<f32>(dot(hv, normalize(vec3<f32>(home.z, 0.0, -home.x))), hv.y);
    let pulse = sky.earth_y.w;
    let warm = vec3<f32>(1.0, 0.86, 0.52);
    let star = smoothstep(0.0, 0.4, glint(hp / (0.20 + 0.09 * pulse))) + 1.0 - smoothstep(0.022, 0.05, length(hv));
    lit = mix(lit, warm, clamp(star, 0.0, 1.0) * (0.55 + 0.45 * pulse));

    return mix(lit, col, smoothstep(1.0 - edge, 1.0 + edge, t));
}

// The Earth, in front of the sun and of everything else up there. The fire round it is what the sun
// lights of its air from behind: every sunset on it at once. Painted like the rest, in flat steps
// with a brushed edge, thin, and brightest where the sun is nearest.
fn draw_eclipse(d: vec3<f32>, under: vec3<f32>, haze: vec3<f32>, air: f32, px: f32) -> vec3<f32> {
    let er = sky.earth.w;
    let v = d - sky.earth.xyz;
    let t = length(v) / er;
    if t > 7.0 {
        return under;
    }
    let right = view.world_from_view[0].xyz;
    let high = view.world_from_view[1].xyz;
    let p = vec2<f32>(dot(v, right), dot(v, high)) / er;
    // which way from its middle the sun is, and how near its edge
    let behind = sky.sun.xyz - sky.earth.xyz;
    let s = vec2<f32>(dot(behind, right), dot(behind, high)) / er;
    let off = length(s);
    let way = s / max(off, 1e-4);
    let edge = px / er;
    var col = under;

    let ring = sky.eclipse.y;
    if ring > 0.0 && t > 0.9 {
        let round = p / max(t, 1e-4);
        let side = 0.5 + 0.5 * dot(round, way) * min(off * 1.9, 1.0);
        // long soft petals, each its own length, that take a minute to change their minds
        let slow = globals.time * 0.006;
        let a = noise(vec3<f32>(round * 0.21, slow) + 0.31);
        let b = noise(vec3<f32>(round * 0.62, 0.5 - slow) + 0.77);
        let reach = 0.20 + 0.95 * smoothstep(0.40, 0.78, a.r) * (0.55 + 0.45 * side) + 0.34 * smoothstep(0.42, 0.7, b.g);
        let out = max(t - 1.0, 0.0);
        let h = exp(-out / (reach * mix(0.45, 0.8, side))) * ring;
        let rose = vec3<f32>(0.62, 0.20, 0.34);
        let ember = vec3<f32>(0.97, 0.38, 0.17);
        let gold = vec3<f32>(1.0, 0.74, 0.34);
        col = mix(col, rose, 0.26 * ease(0.10, 0.045, h));
        col = mix(col, rose, 0.34 * ease(0.26, 0.05, h));
        col = mix(col, ember, 0.50 * ease(0.46, 0.05, h));
        // the fire itself: a line, no wider than a finger, and white where the sun is
        let w = mix(0.030, 0.062, side * side) * ring;
        col = mix(col, ember, 0.95 * (1.0 - smoothstep(w * 1.9 - edge, w * 1.9 + edge, out)));
        col = mix(col, gold, 1.0 - smoothstep(w * 1.15 - edge, w * 1.15 + edge, out));
        col = mix(col, vec3<f32>(1.0, 0.96, 0.84), (1.0 - smoothstep(w * 0.62 - edge, w * 0.62 + edge, out)) * smoothstep(0.30, 0.62, side));
    }

    if t < 1.0 + edge * 2.0 {
        // its night side, and one light on in it
        var ball = draw_earth(d, col, px);
        let dusk = 0.42 * sky.eclipse.w;
        ball = mix(ball, ball * vec3<f32>(0.42, 0.36, 0.52), dusk * (1.0 - smoothstep(0.35, 0.6, dot(ball, vec3<f32>(0.33)))));
        // (what hangs so low is behind some of our own air)
        ball = mix(ball, haze, air * 0.45);
        col = mix(ball, col, smoothstep(1.0 - edge, 1.0 + edge, t));
    }

    // ...and where the sun breaks out: a bead, a star, and a breath of light round it
    let bead = sky.eclipse.z;
    if bead > 0.0 {
        let q = p - way;
        let l = length(q);
        let turn = mat2x2<f32>(0.955, 0.296, -0.296, 0.955);
        let big = glint(turn * q / (3.4 * bead + 0.02));
        let small = glint(mat2x2<f32>(0.707, 0.707, -0.707, 0.707) * turn * q / (1.5 * bead + 0.02));
        let fall = exp(-l / (0.75 * bead + 0.05)) * bead;
        col = mix(col, vec3<f32>(1.0, 0.80, 0.48), 0.30 * ease(0.16, 0.05, fall) + 0.30 * ease(0.40, 0.06, fall));
        let star = max(smoothstep(0.0, 0.10, big), smoothstep(0.0, 0.16, small));
        col = mix(col, vec3<f32>(1.0, 0.97, 0.88), max(star, 1.0 - smoothstep(0.17 * bead, 0.17 * bead + 0.04, l)));
    }
    return col;
}

fn draw_moon(d: vec3<f32>, m: vec4<f32>, under: vec3<f32>, px: f32) -> vec3<f32> {
    let q = (d - m.xyz) / m.w;
    let q2 = dot(q, q);
    if q2 > 2.0 {
        return under;
    }
    // a potato, not a ball: the noise pushes its edge in and out
    let lump = noise(m.xyz * 3.0 + q * 0.055);
    let t = sqrt(q2) * (1.0 + 0.55 * (lump.r - 0.5));
    let n = normalize(q - m.xyz * sqrt(max(1.0 - q2, 0.02)));
    let edge = px / m.w;
    let ndl = dot(n, sky.sun.xyz);
    let pit = noise(m.xyz * 7.0 + q * 0.11).b;
    var c = sky.moon_paint.rgb * mix(0.72, 1.0, ease(0.33, 0.05, pit));
    c *= mix(0.22, 1.0, ease(0.02, 0.05, ndl)) * mix(0.72, 1.0, ease(0.4, 0.05, ndl));
    return mix(c, under, smoothstep(1.0 - edge, 1.0 + edge, t));
}

// Two almonds in the dark. `e.w` is how far open they are; the pupils go where `g.xy` says.
fn draw_eyes(d: vec3<f32>, e: vec4<f32>, g: vec4<f32>, up: vec3<f32>, under: vec3<f32>, px: f32) -> vec3<f32> {
    let v = (d - e.xyz) / g.z;
    if e.w <= 0.0 || dot(v, v) > 16.0 {
        return under;
    }
    let right = normalize(cross(e.xyz, up));
    let over = cross(right, e.xyz);
    let p = vec2<f32>(dot(v, right), dot(v, over));
    let c = cos(g.w);
    let s = sin(g.w);
    let r = vec2<f32>(p.x * c - p.y * s, p.x * s + p.y * c);
    let side = sign(r.x);
    let a = vec2<f32>(abs(r.x) - 1.55, r.y);
    let soft = px / g.z + 0.05;
    // lids: a taller upper one, both closing to a line, pinched toward the nose
    let span = max(1.0 - a.x * a.x, 0.0);
    let top = e.w * (0.95 + 0.25 * a.x) * span;
    let bottom = -e.w * 0.55 * span;
    let open = ease(0.0, soft, top - a.y) * ease(0.0, soft, a.y - bottom) * step(abs(a.x), 1.0);
    let look = vec2<f32>(a.x - side * g.x, a.y - g.y - 0.12 * e.w);
    let slit = length(look * vec2<f32>(2.6, 1.0));
    let pupil = ease(0.52, soft, slit);
    let glow = exp(-dot(p, p) * 0.22) * 0.10 * e.w;
    return mix(under + sky.eye_paint.rgb * glow, sky.eye_paint.rgb, open * pupil);
}

// The depth of an exponential atmosphere along a ray, in closed form (the scaled erfc bound), so
// one formula draws both the glow on the horizon and the halo the planet wears from space.
// `fall` = how many metres thin it by e; `climb` = the ray's rise against the local up.
fn air_depth(r: f32, climb: f32, radius: f32, fall: f32) -> f32 {
    let z = abs(climb) * sqrt(r / (2.0 * fall));
    let here = exp(-max(r - radius, -fall) / fall) * sqrt(r / radius) * 1.1284 / (z + sqrt(z * z + 1.2732));
    if climb >= 0.0 {
        return here;
    }
    let b = r * sqrt(max(1.0 - climb * climb, 1e-5));
    return 2.0 * exp(-max(b - radius, -fall) / fall) * sqrt(b / radius) - here;
}

@fragment
fn fragment(in: Ray) -> @location(0) vec4<f32> {
    let d = normalize(in.ray);
    let cam = view.world_position;
    let r = max(length(cam), 1.0);
    let up = cam / r;
    let sun = sky.sun.xyz;
    // one pixel, in radians
    let px = 2.0 / (view.clip_from_view[1][1] * view.viewport.w);
    let toward_sun = dot(d, sun);

    // ---- the air: a bright skin on the ground, and a high thin haze over it
    let radius = sky.air.x;
    let climb = dot(up, d);
    let skin = air_depth(r, climb, radius, sky.air.y);
    let high = air_depth(r, climb, radius, max(13.0, sky.air.y * 2.0));
    // where the ray skims lowest: that is the air it is looking at
    let at = select(up, normalize(cam - d * (r * climb)), climb < 0.0);
    let mu = dot(at, sun) - sky.air.w;
    let sun_up = smoothstep(-0.20, 0.28, mu) * smoothstep(0.0, 0.1, sky.sun.w) * (1.0 - sky.eclipse.w);
    var thick = 1.0 - exp(-max(sky.air.z * skin + sky.air_night.w * high, 0.0));

    // ---- the deep sky, and what hangs in it
    let drift = sky.deep.ink.w;
    let paint = deep_sky(noise_tex, noise_smp, sky.deep, d);
    let band = paint.w;
    var col = paint.rgb;

    // ---- stars, thicker along the band, washed out by a bright sky
    let veil = (1.0 - clamp(thick * 1.25, 0.0, 1.0) * mix(0.55, sky.air_day.w, sun_up)) * (1.0 - smoothstep(0.42, 0.75, thick));
    if veil * sky.deep.stars.y > 0.01 {
        let face = face_of(d);
        let many = sky.deep.stars.x * (0.45 + 1.35 * band);
        let s = max(px, 0.0011);
        var light = star_layer(d, face, 46.0, 0.42 * many, s * 0.85, false) * 0.55;
        light += star_layer(d, face, 21.0, 0.34 * many, s * 1.35, false);
        light += star_layer(d, face, 8.0, 0.30 * many, s * 2.1, true) * 1.35;
        col = mix(col, vec3<f32>(1.0), clamp(light * veil * sky.deep.stars.y, vec3<f32>(0.0), vec3<f32>(1.0)));
    }

    if sky.deep.aurora.x > 0.0 {
        col = northern_lights(noise_tex, noise_smp, sky.deep, d, 3, col);
    }

    // ---- a falling star
    if sky.streak[0].w > 0.0 {
        let head = sky.streak[0].xyz;
        let along = head - sky.streak[1].xyz;
        let len = max(length(along), 1e-4);
        let v = d - sky.streak[1].xyz;
        let x = clamp(dot(v, along) / (len * len), 0.0, 1.0);
        let off = length(v - along * x);
        let w = px * mix(0.4, 2.2, x * x);
        col = mix(col, vec3<f32>(0.92, 0.98, 1.0), sky.streak[0].w * x * (1.0 - smoothstep(w * 0.5, w * 1.6, off)));
    }

    // ---- company
    if sky.earth.w > 0.0 && sky.eclipse.x <= 0.0 && dot(d, sky.earth.xyz) > cos(sky.earth.w * 1.75) {
        col = draw_earth(d, col, px);
    }
    if sky.moons[0].w > 0.0 {
        col = draw_moon(d, sky.moons[0], col, px);
        col = draw_moon(d, sky.moons[1], col, px);
    }

    // ---- and the air over all of it, in four painted steps
    if sky.air_low.w > 0.0 {
        // dust drawn out along the horizon
        let long = noise(d * 0.42 + up * climb * 3.4 + vec3<f32>(drift * 2.0, 0.0, 0.0));
        thick = clamp(thick + sky.air_low.w * (long.r * 0.6 + long.g * 0.4 - 0.5) * smoothstep(0.02, 0.35, thick), 0.0, 1.0);
    }
    let steps = thick * 6.0;
    let flat_ = (floor(steps) + smoothstep(0.30, 0.70, fract(steps))) / 6.0;
    let air = mix(thick, flat_, 0.75);
    let near = ease(0.72, 0.16, air);
    let glare = pow(clamp(toward_sun * 0.5 + 0.5, 0.0, 1.0), 5.0);
    let dusk = exp(-mu * mu * 22.0) * (0.30 + 0.70 * glare) * smoothstep(0.0, 0.1, sky.sun.w);
    var haze = mix(sky.air_night.rgb, mix(sky.air_day.rgb, sky.air_low.rgb, near), sun_up);
    haze = mix(haze, sky.air_dusk.rgb, clamp(dusk * sky.air_dusk.w, 0.0, 1.0) * (1.0 - sky.eclipse.w));
    // (in the shadow of the Earth it is evening whichever way he looks)
    haze = mix(haze, mix(sky.air_dusk.rgb * vec3<f32>(0.62, 0.42, 0.56), sky.air_dusk.rgb, near), 0.86 * sky.eclipse.w * ease(0.34, 0.16, air));
    col = mix(col, haze, air);

    // ---- the sun, over the haze: it is the light the haze is made of
    let reach = sky.sun_disc.w * mix(0.12, 1.0, sky.sun.w);
    if toward_sun > 0.0 && sky.sun.w > 0.0 {
        let v = d - sun;
        let t = length(v) / reach;
        if t < 9.0 {
            let right = view.world_from_view[0].xyz;
            let high = view.world_from_view[1].xyz;
            let spin = atan2(dot(v, high), dot(v, right));
            let e = px / reach;
            if sky.sun_ring.w < 0.5 {
                // rings like wet paint: each softer, wider and slower to turn than the last,
                // cooling from the sun's own gold into the colour of the air
                let r1 = 1.36 + 0.05 * cos(spin * 12.0 + globals.time * 0.22);
                let r2 = 2.10 + 0.06 * cos(spin * 7.0 - globals.time * 0.13);
                let r3 = 3.30 + 0.09 * cos(spin * 5.0 + globals.time * 0.07);
                let out = 1.0 - sky.eclipse.w;
                col = mix(col, mix(sky.sun_ring.rgb, sky.air_low.rgb, 0.7), out * 0.13 * (1.0 - ease(r3, 0.22, t)));
                col = mix(col, mix(sky.sun_ring.rgb, sky.air_low.rgb, 0.3), out * 0.26 * (1.0 - ease(r2, 0.10, t)));
                col = mix(col, sky.sun_ring.rgb, out * 0.80 * (1.0 - ease(r1, 0.05, t)));
                col = mix(col, sky.sun_disc.rgb, 1.0 - smoothstep(1.0 - e, 1.0 + e, t));
            } else {
                // eclipsed: a hole with a burning edge
                let wisp = noise(vec3<f32>(cos(spin), sin(spin), globals.time * 0.012) * 0.21 + t * 0.02);
                let hair = exp(-(t - 1.0) * (1.6 - 1.1 * wisp.r)) * step(1.0, t);
                col = mix(col, sky.sun_ring.rgb, 0.50 * ease(0.62, 0.05, hair) + 0.26 * ease(0.36, 0.05, hair) + 0.12 * ease(0.16, 0.05, hair));
                col = mix(col, sky.deep.ink.rgb * 0.3, 1.0 - smoothstep(1.0 - e, 1.0 + e, t));
                col = mix(col, sky.sun_disc.rgb, 1.0 - smoothstep(0.03, 0.075, abs(t - 1.03)));
            }
        }
    }

    if sky.eclipse.x > 0.0 {
        col = draw_eclipse(d, col, haze, air, px);
    }

    if sky.eye_paint.w > 0.0 {
        for (var i = 0; i < 4; i++) {
            col = draw_eyes(d, sky.eyes[i], sky.gaze[i], up, col, px);
        }
    }

    return vec4<f32>(ungrade(col, sky.deep.grade.xy), 1.0);
}
