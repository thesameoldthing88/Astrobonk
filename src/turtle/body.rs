//! HIM. Front toward +Z, standing on y = 0; about a hand long, so a unit is most of his shell.
//!
//! The shell is the one Milo painted on his own pack (`milo::turtle_shell`): one big plate with
//! six round it, a notched rim, the same greens. Milo did his from memory. This is the original.
//!
//! What makes him somebody is in the head: it is too big for him, the lids are never quite up,
//! and the mouth goes down at the corners by less than you could swear to. He is not sad. He is
//! waiting.

use crate::content::characters::{TURTLE_SCUTES, TURTLE_SHELL, TURTLE_SKIN};
use crate::meshkit::{at, mix, on_squircle, tone, MeshData};
use crate::scenery::kit::wobble;
use bevy::prelude::*;
use std::f32::consts::TAU;

const CREAM: Color = Color::srgb(0.96, 0.90, 0.74);
/// The pale stripes of his kind.
const STRIPE: Color = Color::srgb(0.95, 0.90, 0.56);
const NIGHT: Color = Color::srgb(0.055, 0.05, 0.075);

/// The middle of the shell, and how far it reaches.
pub const SHELL: Vec3 = Vec3::new(0.0, 0.37, 0.0);
const SHELL_R: Vec3 = Vec3::new(0.66, 0.53, 0.76);
/// Where the neck comes out, and where the head sits on the end of it, at rest.
pub const COLLAR: Vec3 = Vec3::new(0.0, 0.335, 0.52);
pub const NAPE: Vec3 = Vec3::new(0.0, 0.53, 0.83);
/// Nape to the end of his beak.
pub const BEAK: f32 = 0.55;
/// Hips: front left (+X), front right, hind left, hind right.
pub const HIPS: [Vec3; 4] = [Vec3::new(0.47, 0.37, 0.42), Vec3::new(-0.47, 0.37, 0.42), Vec3::new(0.47, 0.35, -0.46), Vec3::new(-0.47, 0.35, -0.46)];
/// From the nape: the middle of the skull.
const SKULL: Vec3 = Vec3::new(0.0, 0.045, 0.20);
const SKULL_R: Vec3 = Vec3::new(0.315, 0.275, 0.30);
/// An eye from the middle of the skull (his left; the other is its mirror), and its size.
const EYE: Vec3 = Vec3::new(0.178, 0.062, 0.172);
pub const EYE_R: f32 = 0.112;

/// Skin, with the darker flecks everybody his age has.
fn weathered(m: &mut MeshData, mark: usize, how: f32) {
    m.paint_since(mark, |p, n, c| {
        let fleck = wobble(p * 21.0) > 1.0 - how && n.y > -0.2;
        let shade = 0.80 + 0.20 * ((n.y + 0.55) / 0.9).clamp(0.0, 1.0);
        c * shade * if fleck { 0.70 } else { 1.0 }
    });
}

/// Dome, plates, rim, belly and tail.
pub fn shell() -> MeshData {
    let mut m = MeshData::new();
    let (c, r) = (SHELL, SHELL_R);
    let k = m.mark();
    m.add_squircle(Vec3::new(r.x * 0.97, r.y * 0.95, r.z * 0.97), 2.15, 4, at(c), TURTLE_SCUTES);
    // the belly is flat, and nobody ever sees it
    m.deform_since(k, |p| if p.y < c.y - 0.13 { Vec3::new(p.x * 0.94, c.y - 0.13 + (p.y - c.y + 0.13) * 0.12, p.z * 0.94) } else { p });
    m.paint_since(k, |p, _, col| if p.y < c.y - 0.10 { Vec3::new(0.80, 0.68, 0.40) * 0.8 } else { col });

    // a point on the dome over the unit disc (his nose is down the page), and the way out of it
    let dome = |u: f32, v: f32| {
        let w = (1.0 - (u * u + v * v).min(0.94)).sqrt();
        (Vec3::new(u * r.x, w * r.y, -v * r.z), Vec3::new(u / r.x, w / r.y, -v / r.z).normalize())
    };
    let inset = |poly: &[Vec2], d: f32| -> Vec<Vec2> {
        let n = poly.len();
        (0..n)
            .map(|i| {
                let (p, c, q) = (poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]);
                let (d0, d1) = ((c - p).normalize_or_zero(), (q - c).normalize_or_zero());
                let (n0, n1) = (Vec2::new(-d0.y, d0.x), Vec2::new(-d1.y, d1.x));
                let m = (n0 + n1).normalize_or(n0);
                c + m * (d / m.dot(n0).max(0.4))
            })
            .collect()
    };
    let polar = |deg: f32, rad: f32| Vec2::new(deg.to_radians().cos(), deg.to_radians().sin()) * rad;
    // a plate: a wall, a cream edge as wide as a line from a felt pen, then the green, which
    // was laid down a year at a time and shows it
    let mut plate = |poly: Vec<Vec2>, tint: Color| {
        let mid = poly.iter().copied().sum::<Vec2>() / poly.len() as f32;
        let rings: [(f32, f32, Color); 6] = [
            (0.018, -0.03, CREAM),
            (0.022, 0.016, tone(CREAM, 0.62)),
            (0.080, 0.034, CREAM),
            (0.092, 0.040, tone(tint, 0.62)),
            (0.165, 0.052, tone(tint, 0.84)),
            (0.235, 0.057, tint),
        ];
        let lift = |p: Vec2, h: f32| {
            let (q, n) = dome(p.x, p.y);
            c + q + n * h
        };
        let n = poly.len();
        for w in rings.windows(2) {
            let (a, b) = (inset(&poly, w[0].0), inset(&poly, w[1].0));
            for i in 0..n {
                let j = (i + 1) % n;
                m.add_quad([lift(a[i], w[0].1), lift(a[j], w[0].1), lift(b[j], w[1].1), lift(b[i], w[1].1)], w[1].2);
            }
        }
        let top = inset(&poly, rings[5].0);
        let peak = lift(mid, rings[5].1 + 0.012);
        for i in 0..n {
            m.add_facet([lift(top[i], rings[5].1), lift(top[(i + 1) % n], rings[5].1), peak], tone(tint, 1.12));
        }
    };
    let greens = [1.0, 0.86, 1.10, 0.92, 1.06, 0.84];
    // the big one, its edges cut into short lengths so that it follows the dome
    let edge = |a: Vec2, b: Vec2, n: usize| (0..n).map(move |i| a.lerp(b, i as f32 / n as f32));
    plate((0..6).flat_map(|i| edge(polar(60.0 * i as f32 + 30.0, 0.50), polar(60.0 * i as f32 + 90.0, 0.50), 3)).collect(), tone(TURTLE_SHELL, 1.10));
    for (i, green) in greens.into_iter().enumerate() {
        let mid = 60.0 + 60.0 * i as f32;
        let mut poly: Vec<Vec2> = edge(polar(mid - 30.0, 0.50), polar(mid - 30.0, 0.955), 3).collect();
        poly.extend((0..5).map(|j| polar(mid - 30.0 + 12.0 * j as f32, 0.955)));
        poly.extend(edge(polar(mid + 30.0, 0.955), polar(mid + 30.0, 0.50), 3));
        poly.extend(edge(polar(mid + 30.0, 0.50), polar(mid - 30.0, 0.50), 3));
        plate(poly, tone(mix(TURTLE_SHELL, TURTLE_SKIN, 0.10 * (i % 3) as f32), green));
    }
    // the rim, notched like a pie crust, turned up a little where his head comes out
    let k = m.mark();
    m.add_torus(1.0, 0.115, 64, 10, Transform::IDENTITY, CREAM);
    m.deform_since(k, |p| {
        let rad = Vec2::new(p.x, p.z).length().max(1e-3);
        let out = 1.0 + (rad - 1.0) * 1.15;
        let front = (p.z / rad).max(0.0).powi(4);
        c + Vec3::new(p.x / rad * out * r.x, p.y * 0.62 - 0.025 + 0.075 * front, p.z / rad * out * r.z)
    });
    m.paint_since(k, |p, _, col| {
        let a = ((p.z - c.z) / r.z).atan2((p.x - c.x) / r.x) / TAU * 18.0;
        if (a - a.floor() - 0.5).abs() > 0.43 { col * 0.42 } else { col }
    });
    // the skin he pulls it all into
    let k = m.mark();
    m.add_torus(0.185, 0.055, 20, 8, at(COLLAR + Vec3::new(0.0, 0.01, 0.07)).with_rotation(Quat::from_rotation_x(1.15)), tone(TURTLE_SKIN, 0.80));
    m.add_tube(
        &[c + Vec3::new(0.0, -0.10, -r.z * 0.93), c + Vec3::new(0.0, -0.14, -r.z * 1.10), c + Vec3::new(0.03, -0.20, -r.z * 1.25)],
        &[0.075, 0.050, 0.006],
        10,
        Transform::IDENTITY,
        TURTLE_SKIN,
    );
    weathered(&mut m, k, 0.10);
    m
}

/// A neck one unit long toward +Z, creased: stretched each frame from the collar to the nape.
pub fn neck() -> MeshData {
    let mut m = MeshData::new();
    let k = m.mark();
    let n = 16;
    let path: Vec<Vec3> = (0..=n).map(|i| Vec3::Z * (i as f32 / n as f32 * 1.12 - 0.04)).collect();
    let thick: Vec<f32> = (0..=n).map(|i| 0.165 + 0.030 * (i as f32 / n as f32) + 0.009 * (i as f32 * 2.1).sin()).collect();
    m.add_tube(&path, &thick, 18, Transform::IDENTITY, TURTLE_SKIN);
    m.paint_since(k, |p, n, c| {
        let a = n.x.atan2(n.y).abs();
        // two stripes run back from the cheeks, and it is older underneath
        let c = if (a - 1.25).abs() < 0.16 { Vec3::from_slice(&STRIPE.to_linear().to_f32_array()[..3]) } else { c };
        c * (0.74 + 0.26 * ((n.y + 0.5) / 1.0).clamp(0.0, 1.0)) * if (p.z * 7.0).fract() < 0.10 { 0.72 } else { 1.0 }
    });
    m
}

/// Skull, beak, stripes and the frown, from the nape.
pub fn head() -> MeshData {
    let mut m = MeshData::new();
    let k = m.mark();
    m.add_squircle(SKULL_R, 2.2, 4, at(SKULL), TURTLE_SKIN);
    // flat on top like a river stone, and it comes to a short beak
    m.deform_since(k, |p| {
        let q = (p - SKULL) / SKULL_R;
        let ahead = q.z.max(0.0);
        let y = p.y - (q.y - 0.72).max(0.0) * 0.06;
        Vec3::new(p.x * (1.0 - 0.17 * ahead * ahead), y - 0.035 * ahead, p.z + 0.02 * ahead)
    });
    let (muz, mr) = (SKULL + Vec3::new(0.0, -0.082, 0.165), Vec3::new(0.205, 0.140, 0.185));
    m.add_squircle(mr, 2.3, 3, at(muz), tone(TURTLE_SKIN, 1.06));
    weathered(&mut m, k, 0.16);
    m.paint_since(k, |p, _, c| {
        // paler under the jaw
        let t = ((SKULL.y - 0.10 - p.y) / 0.10).clamp(0.0, 1.0);
        c.lerp(Vec3::new(0.80, 0.74, 0.40), t * 0.55)
    });
    // the mouth: the middle of it a shade higher than the ends
    let on_beak = |deg: f32, up: f32| {
        let (a, e) = (deg.to_radians(), up.to_radians());
        let (p, n) = on_squircle(mr, 2.3, Vec3::new(a.sin() * e.cos(), e.sin(), a.cos() * e.cos()));
        muz + p + n * 0.001
    };
    let n = 18;
    let mouth: Vec<Vec3> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32 * 2.0 - 1.0;
            on_beak(60.0 * t, -10.0 - 8.0 * t * t - 4.0 * t.abs().powi(6))
        })
        .collect();
    let line: Vec<f32> = (0..=n).map(|i| 0.0115 * (1.0 - ((i as f32 / n as f32 * 2.0 - 1.0).abs()).powi(8) * 0.6)).collect();
    m.add_tube(&mouth, &line, 6, Transform::IDENTITY, Color::srgb(0.17, 0.24, 0.12));
    for s in [-1.0f32, 1.0] {
        m.add_ball(Vec3::new(0.013, 0.010, 0.010), 8, 6, at(on_beak(15.0 * s, 33.0)), Color::srgb(0.17, 0.24, 0.12));
        // a stripe from the corner of the eye to the back of the head, wider in the middle
        let stripe: Vec<Vec3> = (0..=8)
            .map(|i| {
                let t = i as f32 / 8.0;
                let (a, e) = ((62.0 + 88.0 * t).to_radians(), (6.0f32 - 14.0 * t).to_radians());
                SKULL + Vec3::Y * -0.012 + on_squircle(SKULL_R, 2.2, Vec3::new(a.sin() * e.cos() * s, e.sin(), a.cos() * e.cos())).0 * 0.985
            })
            .collect();
        m.add_tube(&stripe, &[0.006, 0.020, 0.028, 0.031, 0.031, 0.029, 0.026, 0.022, 0.018], 8, Transform::IDENTITY, STRIPE);
        // what the years left under the eyes
        let bag: Vec<Vec3> = (0..=6).map(|i| (-54.0 + 18.0 * i as f32).to_radians()).map(|a| eye(s) + eye_turn(s) * (Vec3::new(a.sin() * 0.88, -0.68 * a.cos(), 0.52) * EYE_R * 1.13)).collect();
        m.add_tube(&bag, &[0.003, 0.010, 0.014, 0.015, 0.014, 0.010, 0.003], 6, Transform::IDENTITY, tone(TURTLE_SKIN, 0.66));
    }
    m
}

/// Where an eye is, from the nape, and which way it looks: out to the side a little, the way
/// eyes do on somebody whose kind was hunted by birds.
pub fn eye(side: f32) -> Vec3 {
    SKULL + EYE * Vec3::new(side, 1.0, 1.0)
}
pub fn eye_turn(side: f32) -> Quat {
    Quat::from_rotation_y(0.44 * side) * Quat::from_rotation_x(-0.03)
}

/// Both eyeballs and the one highlight each: light, not paint, so no lamp adds a second.
/// From the nape. The highlight sits where the lamp is, on the same side of both.
pub fn eyes() -> MeshData {
    let mut m = MeshData::new();
    for s in [-1.0f32, 1.0] {
        m.add_ball(Vec3::splat(EYE_R), 20, 14, at(eye(s)), NIGHT);
        let q = eye_turn(s);
        let spark = (q.inverse() * Vec3::new(0.30, 0.13, 0.95)).normalize();
        m.add_ball(Vec3::splat(EYE_R * 0.24), 10, 8, at(eye(s) + q * spark * EYE_R * 0.93), Color::linear_rgb(1.5, 1.42, 1.25));
        // one for whoever lies beside him, and sees neither
        let out = Vec3::new(0.90 * s, 0.36, 0.42).normalize();
        m.add_ball(Vec3::splat(EYE_R * 0.17), 10, 8, at(eye(s) + q * out * EYE_R * 0.94), Color::linear_rgb(1.3, 1.24, 1.1));
        // and the faintest second one low on the other side, which is what makes it an eye
        // and not a button
        let low = (q.inverse() * Vec3::new(-0.36, -0.42, 0.83)).normalize();
        m.add_ball(Vec3::splat(EYE_R * 0.11), 8, 6, at(eye(s) + q * low * EYE_R * 0.96), Color::linear_rgb(0.30, 0.34, 0.42));
    }
    m
}

/// An upper lid: half a hollow ball about the middle of the eye, its edge level when it is not
/// turned. Turned back about X it is open, forward it is shut.
pub fn lid() -> MeshData {
    let mut m = MeshData::new();
    let r = EYE_R * 1.13;
    let k = m.mark();
    m.add_patch(
        22,
        9,
        |u, v| {
            let (a, e) = (u * TAU, v * std::f32::consts::FRAC_PI_2);
            Vec3::new(a.sin() * e.cos(), e.sin(), a.cos() * e.cos()) * r
        },
        Transform::IDENTITY,
        tone(TURTLE_SKIN, 0.90),
    );
    m.paint_since(k, |p, _, c| if p.y < 0.010 { Vec3::new(0.075, 0.105, 0.035) } else { c * (0.82 + 0.25 * (p.y / r)) });
    m
}

/// A leg like a very small elephant's, hanging from the hip. `side` is which side the toes lean.
pub fn leg(side: f32, hind: bool) -> MeshData {
    let mut m = MeshData::new();
    let h = if hind { HIPS[2].y } else { HIPS[0].y };
    let k = m.mark();
    m.add_lathe(&[(0.0, -h), (0.125, -h), (0.168, -h + 0.028), (0.160, -h + 0.10), (0.136, -h * 0.42), (0.158, -0.04), (0.125, 0.06), (0.0, 0.10)], 20, Transform::IDENTITY, TURTLE_SKIN);
    m.deform_since(k, |p| {
        // it leaves the shell sideways and comes down straight
        let t = ((p.y + h) / h).clamp(0.0, 1.2);
        Vec3::new(p.x + side * 0.055 * (1.0 - t), p.y, p.z + if hind { -0.015 } else { 0.035 } * (1.0 - t))
    });
    weathered(&mut m, k, 0.22);
    for a in [-0.62f32, 0.0, 0.62] {
        let q = Quat::from_rotation_y(a + side * 0.22);
        let toe = Vec3::new(side * 0.055, -h + 0.030, if hind { -0.015 } else { 0.035 }) + q * Vec3::Z * 0.150;
        m.add_ball(Vec3::new(0.040, 0.032, 0.050), 10, 7, at(toe).with_rotation(q), CREAM);
    }
    m
}
