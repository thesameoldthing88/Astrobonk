//! Mars's furniture: a desert that used to have an opinion of itself. Banded rock the wind has
//! been at, the last of something very large, and a god with sand in his ears.

use super::kit::*;
use crate::meshkit::{at, MeshData};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const RUST: u32 = 0xB9683F;
const RUST_DEEP: u32 = 0x86432F;
const RUST_MID: u32 = 0xCB8552;
const CREAM: u32 = 0xE9C898;
const PALE: u32 = 0xF1DBB2;
const BONE: u32 = 0xEFE0C2;
const BONE_DEEP: u32 = 0xC0A588;
const BASALT: u32 = 0x4A4358;
const BASALT_DEEP: u32 = 0x322C40;
const GOLD: u32 = 0xE6B23C;
const LAPIS: u32 = 0x3E62BE;
const THORN: u32 = 0x2FB9AC;
const THORN_DEEP: u32 = 0x1E7F86;
const THORN_TIP: u32 = 0xC6F2DC;

pub fn arch(p: &Paints, span: f32, rise: f32, thick: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    archway(&mut m, span, rise, thick, seed, p.banded(1.0));
    rubble(&mut m, span, seed, p.rock(RUST_DEEP));
    ground_shade(&mut m, 0, 1.6, 0.42);
    m
}

/// A hoodoo: a stack of stone cheeses the wind has eaten at different rates, and the hard one
/// on top that is why it is still standing. `h` metres to the cap.
pub fn hoodoo(p: &Paints, h: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let girth = 0.42 + h * 0.085;
    let tones = [RUST, CREAM, RUST_MID, RUST_DEEP, RUST_MID, PALE, RUST];
    let (mut y, mut i) = (-0.5f32, seed as usize % 7);
    let (mut x, mut z) = (0.0, 0.0);
    while y < h {
        let hard = matches!(tones[i % 7], CREAM | PALE);
        let t = if hard { d.range(0.22, 0.38) } else { d.range(0.55, 1.0) };
        let up = (y / h).clamp(0.0, 1.0);
        // stout foot, thin waist, shoulders
        let r = girth * (1.55 - 1.15 * up + 0.42 * up * up) * if hard { 1.16 } else { d.range(0.88, 1.02) };
        let b = t * 0.32;
        let k = m.mark();
        m.add_lathe(&[(0.0, 0.0), (r * 0.80, 0.0), (r, b), (r, t - b), (r * 0.80, t), (0.0, t)], if h > 6.0 { 12 } else { 10 }, put(x, y, z, turn_y(d.range(0.0, 360.0))), p.rock(tones[i % 7]));
        let s = seed as f32 + i as f32;
        m.deform_since(k, |q| {
            let c = Vec3::new(x, q.y, z);
            let a = (q.z - z).atan2(q.x - x);
            c + (q - c) * (1.0 + 0.10 * (a * 2.0 + s).sin() + 0.06 * (a * 5.0 + s * 1.7).sin()) + Vec3::Y * 0.04 * (a + s).sin()
        });
        y += t * 0.94;
        x += d.range(-0.07, 0.07) * girth * 1.6;
        z += d.range(-0.07, 0.07) * girth * 1.6;
        i += 1;
    }
    let r = girth * d.range(1.25, 1.75);
    stone(&mut m, Vec3::new(r * 1.15, r * 0.46, r), 13, 0.74, seed + 5, put(x + 0.1, y + r * 0.34, z, turn_y(d.range(0.0, 360.0)) * turn_z(d.range(-9.0, 9.0))), p.rock(BASALT));
    for i in 0..3 {
        let a = d.range(0.0, TAU);
        let r = d.range(0.2, 0.42);
        stone(&mut m, Vec3::new(r, r * 0.7, r), 9, 0.7, seed * 9 + i, put(a.cos() * girth * 2.0, r * 0.3, a.sin() * girth * 2.0, turn_y(a * 50.0)), p.rock(RUST));
    }
    ground_shade(&mut m, 0, 1.3, 0.4);
    m
}

/// Flat stones, stacked by a flood that is not coming back. `big` metres across.
pub fn slabs(p: &Paints, big: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let tones = [RUST, RUST_MID, RUST_DEEP, CREAM, RUST];
    let r = big * 0.5;
    let mut y = 0.0;
    for i in 0..2 + (d.unit() * 2.0) as usize {
        let s = r * (1.0 - 0.17 * i as f32) * d.range(0.85, 1.1);
        let t = s * d.range(0.30, 0.44);
        stone(&mut m, Vec3::new(s * 1.1, t, s * 0.92), 14, 0.72, seed * 3 + i as u32, put(d.range(-0.2, 0.2) * r, y + t * 0.5, d.range(-0.2, 0.2) * r, turn_y(d.range(0.0, 360.0)) * turn_z(d.range(-7.0, 7.0))), p.rock(tones[(seed as usize + i) % 5]));
        y += t * 1.45;
    }
    for i in 0..2 {
        let a = d.range(0.0, TAU);
        let s = r * d.range(0.2, 0.36);
        stone(&mut m, Vec3::new(s, s * 0.7, s), 9, 0.68, seed * 7 + i, put(a.cos() * r * 1.2, s * 0.3, a.sin() * r * 1.2, turn_y(a * 40.0)), p.rock(RUST_DEEP));
    }
    ground_shade(&mut m, 0, r * 0.9, 0.42);
    m
}

/// A fin: a wave of banded rock the wind has been sharpening since before there was anybody to cut,
/// with an eye worn through it. A sail from one side and a blade from the other, so it is never
/// the same shape twice as you run round it. `h` metres to its tip; it leans toward +X.
pub fn fin(p: &Paints, h: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    // round its edge, foot to tip to foot, in heights
    let (broad, bow, tip) = (d.range(0.90, 1.12), d.range(0.7, 1.3), d.range(-0.05, 0.05));
    let edge = [
        (0.40, -0.12), (0.41, 0.04), (0.31, 0.24), (0.23, 0.48), (0.24, 0.74), (0.35 + tip, 0.95), (0.33 + tip, 1.0), (0.17, 0.93),
        (-0.03, 0.78), (-0.17, 0.58), (-0.26, 0.38), (-0.36, 0.17), (-0.50, 0.03), (-0.52, -0.12), (-0.05, -0.14),
    ];
    let n = edge.len();
    let at_edge = |u: f32| {
        // (a smooth closed line through them)
        let k = u.rem_euclid(1.0) * n as f32;
        let (i, t) = (k as usize % n, k.fract());
        let q = |j: usize| Vec2::from(edge[(i + j + n - 1) % n]);
        let (a, b, c, e) = (q(0), q(1), q(2), q(3));
        let v = 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - e) * t * t + (3.0 * b - a - 3.0 * c + e) * t * t * t);
        // hard beds stand out of the soft ones all the way round it
        let ledge = 0.016 * (v.y * h * 2.9 + seed as f32).sin().signum() * (v.y * 9.0).clamp(0.0, 1.0);
        Vec2::new(v.x * broad + ledge * v.x.signum(), v.y) * h
    };
    let (eye, wide) = (Vec2::new(0.015 * broad, d.range(0.36, 0.44)) * h, h * d.range(0.075, 0.125));
    let round = |v: f32| {
        // the section through it: nearly a slab, with its edges gone
        let a = v * TAU;
        (a.cos().signum() * a.cos().abs().powf(0.62), a.sin().signum() * a.sin().abs().powf(0.62))
    };
    let k = m.mark();
    m.add_patch(
        44,
        14,
        |u, v| {
            let out = at_edge(u);
            let way = (out - eye).normalize_or(Vec2::X);
            let inner = eye + way * wide * Vec2::new(0.92, 1.18);
            let (r, z) = round(v);
            let q = (inner + out) * 0.5 + (out - inner) * 0.5 * r;
            let thick = h * (0.088 - 0.056 * (q.y / h).clamp(0.0, 1.0));
            // it has been leaning into the same wind all along its length
            Vec3::new(q.x, q.y, z * thick + bow * h * 0.10 * (q.x / (h * 0.5)).powi(2) - 0.06 * bow * q.y * (q.y / h))
        },
        Transform::IDENTITY,
        p.banded(1.0),
    );
    let s = seed as f32;
    m.deform_since(k, |q| q + Vec3::new(wobble(q * 0.8 + Vec3::splat(s)), 0.6 * wobble(q.zxy() * 1.2), wobble(q.yzx() * 0.9 + Vec3::splat(2.0))) * 0.012 * h);
    for i in 0..4 {
        let r = h * d.range(0.028, 0.062);
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        stone(&mut m, Vec3::new(r * 1.2, r * 0.7, r), 9, 0.68, seed * 7 + i, put(h * d.range(-0.42, 0.36), r * 0.3, side * h * d.range(0.13, 0.20), turn_y(d.range(0.0, 360.0))), p.rock(RUST_DEEP));
    }
    ground_shade(&mut m, 0, 1.5, 0.42);
    m
}

/// A table nobody has cleared: the wind took everything but the leg, and then went for the leg.
/// `h` metres to the top; there is room to run under it.
pub fn table(p: &Paints, h: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let r = h * d.range(0.15, 0.18);
    let k = m.mark();
    m.add_lathe(&[(0.0, -0.8), (r * 1.7, -0.8), (r * 1.45, 0.05), (r * 0.95, h * 0.20), (r * 0.70, h * 0.44), (r * 0.82, h * 0.60), (r * 1.5, h * 0.74), (0.0, h * 0.76)], 14, Transform::IDENTITY, p.banded(0.94));
    let s = seed as f32;
    let (lean, turn) = (d.range(-0.08, 0.08), d.range(0.0, 360.0));
    m.deform_since(k, |q| {
        let a = q.z.atan2(q.x);
        let swell = 1.0 + 0.10 * (a * 3.0 + s).sin() + 0.07 * (q.y * 3.1 + s).sin();
        Vec3::new(q.x * swell + lean * q.y, q.y, q.z * swell)
    });
    // the top: one wide flat stone, a thinner pale one under its edge, and what is left on it
    let big = h * d.range(0.60, 0.72);
    let tilt = turn_y(turn) * turn_z(d.range(3.0, 7.0));
    let x = lean * h * 0.8;
    stone(&mut m, Vec3::new(big * 0.80, h * 0.075, big * 0.66), 16, 0.80, seed * 3 + 1, put(x, h * 0.755, 0.0, tilt), p.rock(CREAM));
    stone(&mut m, Vec3::new(big, h * 0.15, big * 0.84), 18, 0.80, seed * 3 + 2, put(x, h * 0.87, 0.0, tilt), p.rock(RUST_DEEP));
    for i in 0..2 {
        let (a, q) = (d.range(0.0, TAU), h * d.range(0.045, 0.10));
        let on = tilt * Vec3::new(a.cos() * big * 0.42, h * 0.13 + q * 0.6, a.sin() * big * 0.36);
        stone(&mut m, Vec3::new(q * 1.2, q, q), 10, 0.72, seed * 5 + i, put(x + on.x, h * 0.87 + on.y, on.z, turn_y(a * 50.0)), p.rock(if i == 0 { BASALT } else { RUST_MID }));
    }
    for i in 0..3 {
        let (a, q) = (d.range(0.0, TAU), h * d.range(0.05, 0.09));
        stone(&mut m, Vec3::new(q * 1.2, q * 0.7, q), 9, 0.70, seed * 9 + i, put(a.cos() * r * 2.6, q * 0.3, a.sin() * r * 2.6, turn_y(a * 40.0)), p.rock(RUST));
    }
    ground_shade(&mut m, 0, 1.3, 0.42);
    m
}

/// The colossal Anubot, up to its chin in the desert. One ear has come off. One eye has not.
/// Faces +Z; about 9 m to the tip of the good ear.
pub fn idol(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (stone_c, dark, gold, lapis) = (p.lit(BASALT), p.lit(BASALT_DEEP), p.lit(GOLD), p.lit(LAPIS));
    let id = Transform::IDENTITY;
    // the skull, and a long polite nose
    m.add_pillow(Vec3::new(1.85, 1.75, 1.95), 3.0, 12, at(Vec3::new(0.0, 2.9, 0.0)), stone_c);
    let k = m.mark();
    m.add_pillow(Vec3::new(1.05, 0.88, 2.35), 3.0, 12, at(Vec3::new(0.0, 2.25, 2.6)), stone_c);
    m.deform_since(k, |q| {
        let t = ((q.z - 1.2) / 3.8).clamp(0.0, 1.0);
        Vec3::new(q.x * (1.0 - 0.42 * t), 2.25 + (q.y - 2.25) * (1.0 - 0.34 * t) - 0.42 * t * t, q.z)
    });
    // the jaw hangs a little open on its bolt, with metal in it
    let k = m.mark();
    m.add_pillow(Vec3::new(0.78, 0.34, 1.95), 3.4, 6, at(Vec3::new(0.0, 0.0, 1.7)), dark);
    m.deform_since(k, |q| turn_x(13.0) * Vec3::new(q.x * (1.0 - 0.10 * q.z.max(0.0)), q.y, q.z) + Vec3::new(0.0, 1.36, 0.6));
    for s in [-1.0, 1.0] {
        for i in 0..4 {
            m.add_lathe(&[(0.0, 0.0), (0.10, 0.02), (0.07, 0.2), (0.0, 0.34)], 7, put(0.50 * s - 0.05 * s * i as f32, 1.22 - 0.11 * i as f32, 2.3 + i as f32 * 0.42, turn_x(8.0)), p.lit(PALE));
        }
        m.add_lathe(&[(0.0, 0.0), (0.42, 0.0), (0.42, 0.14), (0.30, 0.22), (0.0, 0.22)], 14, put(1.02 * s, 1.75, 0.9, turn_z(-90.0 * s)), gold);
        m.add_extrude(&[Vec2::new(-0.24, -0.06), Vec2::new(0.24, -0.06), Vec2::new(0.24, 0.06), Vec2::new(-0.24, 0.06)], 0.06, 0.01, put(1.26 * s, 1.75, 0.9, turn_y(90.0 * s) * turn_z(30.0)), dark);
    }
    m.add_ball(Vec3::new(0.52, 0.36, 0.36), 20, 10, at(Vec3::new(0.0, 2.22, 4.86)), p.lit(BASALT_DEEP));
    // eyes: gold rims drawn long, one dark, one still deciding
    for s in [-1.0f32, 1.0] {
        let tf = put(1.12 * s, 3.05, 1.74, turn_y(33.0 * s) * turn_x(-9.0) * turn_z(-13.0 * s));
        let almond = |k: f32| -> Vec<Vec2> {
            (0..12)
                .map(|i| {
                    let a = i as f32 / 12.0 * TAU;
                    Vec2::new(a.cos() * 0.62, a.sin() * (0.27 + 0.05 * (a.cos()).abs())) * k + Vec2::new(a.cos().powi(5) * 0.18 * k, 0.0)
                })
                .collect()
        };
        m.add_extrude(&almond(1.0), 0.20, 0.05, tf, gold);
        m.add_extrude(&almond(0.74), 0.24, 0.02, tf, dark);
        let lit = s > 0.0;
        m.add_extrude(&circle(12, 0.15, 0.19), 0.28, 0.02, tf, if lit { p.glow(0xFFD36B, Glow::Breathe) } else { p.lit(0x5D5468) });
        // the line of paint that runs back from it
        m.add_extrude(&mirrored(&[Vec2::new(0.60, -0.16), Vec2::new(1.30, -0.44), Vec2::new(1.35, -0.34), Vec2::new(0.70, -0.05)], s), 0.16, 0.02, tf, gold);
    }
    // the headcloth, in stripes, down both sides into the sand
    let k = m.mark();
    m.add_sheet((44, 14), id, lapis, dark, |u, v| {
        let a = (u - 0.5) * 2.0 * 2.30 + PI;
        let r = 1.98 + 0.75 * v * v;
        Vec3::new(-a.sin() * -r * (1.0 + 0.16 * v), 4.55 - 4.9 * v + 0.05 * (a * 9.0).cos(), a.cos() * r * 0.98 - 0.1)
    });
    let (g, l) = (v3(gold), v3(lapis));
    m.paint_faces_since(k, |c, _, col| if col.x + col.y + col.z < 0.09 { col } else if ((4.55 - c.y) / 0.70).fract() < 0.5 { l } else { g });
    m.add_lathe(&[(1.30, 4.36), (1.96, 4.30), (2.10, 4.36), (2.12, 4.62), (1.98, 4.70), (1.2, 4.98), (0.0, 5.10)], 26, id, gold);
    // ears
    let ear = |m: &mut MeshData, keep: f32| {
        let path: Vec<Vec3> = (0..=8).map(|i| i as f32 / 8.0 * keep).map(|t| Vec3::new(0.10 * (t * 2.4).sin(), t * 4.2, -0.35 * t * t)).collect();
        let radii: Vec<f32> = (0..=8).map(|i| i as f32 / 8.0 * keep).map(|t| 0.72 * (1.0 - t).powf(0.72) * (0.78 + 0.5 * (t * 3.0).min(1.0) * (1.0 - 0.35 * t)) + 0.03).collect();
        let k = m.mark();
        m.add_tube(&path, &radii, 12, id, stone_c);
        m.deform_since(k, |q| Vec3::new(q.x, q.y, q.z * 0.52));
        let k = m.mark();
        m.add_tube(&path.iter().map(|q| *q * Vec3::new(1.0, 0.94, 1.0) + Vec3::new(0.0, 0.16, 0.24)).collect::<Vec<_>>(), &radii.iter().map(|r| r * 0.62).collect::<Vec<_>>(), 10, id, gold);
        m.deform_since(k, |q| Vec3::new(q.x, q.y, q.z * 0.52));
    };
    let k = m.mark();
    ear(&mut m, 1.0);
    m.deform_since(k, |q| turn_z(-9.0) * turn_x(-6.0) * q + Vec3::new(0.98, 4.5, -0.45));
    let k = m.mark();
    ear(&mut m, 0.34);
    m.deform_since(k, |q| turn_z(9.0) * turn_x(-6.0) * q + Vec3::new(-0.98, 4.5, -0.45));
    // the disc between them, cracked
    m.add_lathe(&[(0.0, -0.10), (0.62, -0.10), (0.70, 0.0), (0.62, 0.10), (0.0, 0.10)], 20, put(0.0, 5.55, -0.35, turn_x(90.0)), gold);
    // bolts: it was built, not carved
    for (x, y, z) in [(0.72, 3.98, 1.62), (-0.72, 3.98, 1.62), (0.0, 4.10, 1.80), (0.55, 2.86, 2.9), (-0.55, 2.86, 2.9), (0.42, 2.70, 3.9), (-0.42, 2.70, 3.9)] {
        m.add_ellipsoid(Vec3::new(0.11, 0.07, 0.11), 1, at(Vec3::new(x, y, z)), gold);
    }
    // it has been leaning into the wind for a while
    m.deform_since(0, |q| turn_z(7.0) * turn_x(-9.0) * q + Vec3::new(0.0, -0.35, -0.6));
    // the ear that fell
    let k = m.mark();
    ear(&mut m, 1.0);
    m.deform_since(k, |q| turn_y(38.0) * turn_z(97.0) * turn_y(35.0) * (q - Vec3::Y * 1.3) + Vec3::new(-4.4, 0.32, 1.5));
    ground_shade(&mut m, 0, 1.8, 0.40);
    m
}

/// One rib of the worm, standing out of the sand and curling in over the way through. It leans
/// toward -X; `h` metres to the top of the curl.
pub fn rib(p: &Paints, h: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let snapped = d.unit() < 0.22;
    let n = 12;
    let end = if snapped { d.range(0.45, 0.62) } else { 1.0 };
    // out a little, up, and then right over
    let path: Vec<Vec3> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32 * end;
            let a = t * 2.35 - 0.28;
            Vec3::new(h * (0.62 * a.cos() - 0.60), -0.4 + h * 0.98 * (a.sin() + 0.276).max(-0.1) / 1.276, 0.05 * h * (t * 3.0).sin())
        })
        .collect();
    let radii: Vec<f32> = (0..=n).map(|i| i as f32 / n as f32 * end).map(|t| h * 0.060 * (1.0 - t).powf(0.55) * (1.0 + 0.5 * (-(t * 9.0)).exp()) + 0.02).collect();
    let k = m.mark();
    m.add_tube(&path, &radii, 9, Transform::IDENTITY, p.lit(BONE));
    m.deform_since(k, |q| q + Vec3::new(0.0, 0.0, 0.05 * wobble(q * 2.0)));
    let deep = v3(p.lit(BONE_DEEP));
    m.paint_since(k, |q, _, c| c.lerp(deep, (1.0 - q.y / (h * 0.8)).clamp(0.0, 1.0).powi(2) * 0.9));
    ground_shade(&mut m, 0, 0.8, 0.35);
    m
}

/// What is left of the front of it: a ring of teeth taller than you, and too many eyes.
/// Faces +Z.
pub fn worm_skull(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (bone, deep, dark) = (p.lit(BONE), p.lit(BONE_DEEP), p.lit(0x54303A));
    let k = m.mark();
    // a barrel of a head, open at the front
    m.add_lathe(&[(0.0, -2.6), (1.35, -2.4), (2.15, -1.5), (2.42, -0.4), (2.35, 0.6), (2.55, 1.0), (2.45, 1.45), (2.05, 1.55), (1.75, 1.2), (1.6, 0.2), (1.2, -0.9), (0.0, -1.4)], 26, Transform::from_rotation(turn_x(90.0)), bone);
    let throat = v3(dark);
    m.paint_faces_since(k, |c, _, col| if (c.x * c.x + c.y * c.y).sqrt() < 1.78 && c.z > -1.6 && c.z < 1.25 { throat } else { col });
    // plates over the crown
    for (z, s) in [(0.55, 1.0), (-0.45, 1.05), (-1.40, 0.86)] {
        m.add_pillow(Vec3::new(0.95 * s, 0.26, 0.42), 3.2, 6, put(0.0, 2.35 * s - 0.04, z, turn_x(if z > 0.0 { 4.0 } else { -14.0 })), deep);
    }
    for i in 0..13 {
        let a = i as f32 / 13.0 * TAU + 0.12;
        let l = 0.95 + 0.35 * (i as f32 * 2.3).sin();
        let root = Vec3::new(a.cos() * 2.12, a.sin() * 2.12, 1.38);
        let tip = Vec3::new(a.cos() * 1.0, a.sin() * 1.0, 1.75 + 0.2 * l);
        m.add_tube(&[root, root.lerp(tip, 0.5) + Vec3::Z * 0.22, tip], &[0.27, 0.19 * l, 0.02], 8, Transform::IDENTITY, p.lit(0xFFF8E6));
    }
    for s in [-1.0f32, 1.0] {
        for (deg, z, r) in [(42.0f32, 0.35, 0.40), (24.0, -0.55, 0.31), (58.0, -0.75, 0.24)] {
            let a = deg.to_radians();
            let n = Vec3::new(a.cos() * s, a.sin(), 0.0);
            let tf = Transform::from_translation(n * 2.30 + Vec3::Z * z).with_rotation(Quat::from_rotation_arc(Vec3::Y, n));
            m.add_lathe(&[(r * 0.86, -0.06), (r * 1.25, 0.0), (r * 1.18, 0.14), (r * 0.90, 0.16), (r * 0.78, 0.02)], 14, tf, bone);
            m.add_lathe(&[(r * 0.9, 0.02), (0.0, 0.05)], 14, tf, dark);
        }
        m.add_tube(&[Vec3::new(1.9 * s, -0.7, 1.2), Vec3::new(2.7 * s, -0.5, 2.2), Vec3::new(2.3 * s, -0.4, 3.4), Vec3::new(1.2 * s, -0.35, 3.9)], &[0.42, 0.36, 0.24, 0.03], 10, Transform::IDENTITY, bone);
    }
    m.deform_since(0, |q| turn_x(9.0) * turn_z(-8.0) * q + Vec3::Y * 1.15);
    ground_shade(&mut m, 0, 1.3, 0.38);
    m
}

/// The thorn bush, the one thing on Mars that is this colour: a knot of hoops with hooks on,
/// that fills the metre round its root. Going through it is a bad idea, and looks like one; at
/// night too, so the hooks have a light of their own.
pub fn thorns(p: &Paints, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let (body, deep, tip) = (p.lit(THORN), v3(p.lit(THORN_DEEP)), p.glow(THORN_TIP, Glow::Steady));
    let hooks = |m: &mut MeshData, path: &[Vec3], r: f32, every: usize| {
        for i in (1..path.len() - 1).step_by(every) {
            let along = (path[i + 1] - path[i - 1]).normalize();
            let out = (Quat::from_axis_angle(along, i as f32 * 2.2) * along.any_orthonormal_vector() + Vec3::Y * 0.4).normalize();
            let hook = out * r * 4.6 + along * r * 1.8;
            m.add_lathe(&[(r, 0.0), (0.0, hook.length())], 4, Transform::from_translation(path[i]).with_rotation(Quat::from_rotation_arc(Vec3::Y, hook.normalize())), tip);
        }
    };
    for i in 0..9 {
        // hoops, each springing from near the root and diving back in a stride away
        let a = i as f32 * 2.399 + d.range(-0.25, 0.25);
        let (h, l) = (d.range(0.40, 0.88), d.range(0.55, 0.92));
        let turn = d.range(0.9, 2.1) * if i % 3 == 0 { -1.0 } else { 1.0 };
        let (o, w) = (Vec3::new(a.cos(), 0.0, a.sin()), Vec3::new((a + turn).cos(), 0.0, (a + turn).sin()));
        let via = [o * 0.30 * l - Vec3::Y * 0.1, o * 0.52 * l + Vec3::Y * h * 0.72, (o + w).normalize_or(o) * 0.44 * l + Vec3::Y * h, w * l * 0.95 + Vec3::Y * h * 0.45, w * l * 0.90 - Vec3::Y * 0.1];
        let path = through(&via, 2);
        let n = path.len() as f32;
        let radii: Vec<f32> = (0..path.len()).map(|k| 0.060 - 0.022 * k as f32 / n).collect();
        let k = m.mark();
        m.add_tube(&path, &radii, 5, Transform::IDENTITY, body);
        m.paint_since(k, |q, _, c| deep.lerp(c, (q.y / 0.45).clamp(0.0, 1.0)));
        hooks(&mut m, &path, 0.040, 1);
    }
    for i in 0..3 {
        // and the shoots that have not found anyone yet
        let a = i as f32 * 2.1 + d.range(0.0, 1.0);
        let o = Vec3::new(a.cos(), 0.0, a.sin());
        let path = through(&[Vec3::ZERO, o * 0.12 + Vec3::Y * 0.50, o * 0.34 + Vec3::Y * 0.92, o * 0.20 + Vec3::Y * 1.14, o * 0.06 + Vec3::Y * 1.0], 2);
        let n = path.len() as f32;
        let radii: Vec<f32> = (0..path.len()).map(|k| 0.055 * (1.0 - k as f32 / n) + 0.006).collect();
        m.add_tube(&path, &radii, 5, Transform::IDENTITY, body);
        hooks(&mut m, &path[..path.len() - 2], 0.034, 2);
    }
    m
}

/// A rover that ran for ninety days and then for fifteen years, and sang to itself once a
/// year. Somebody has been back with a cake.
pub fn birthday_rover(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (white, steel, dark, gold) = (p.lit(0xEDE3D6), p.lit(0xA49CA6), p.lit(0x4B4150), p.lit(GOLD));
    let k = m.mark();
    m.add_pillow(Vec3::new(0.85, 0.36, 1.15), 6.0, 6, at(Vec3::new(0.0, 1.12, 0.0)), white);
    // dusty wings
    for (x, z, w, l, yaw) in [(0.0, -0.1, 1.25, 1.30, 0.0f32), (1.35, -0.3, 0.75, 0.95, 8.0), (-1.35, -0.3, 0.75, 0.95, -8.0)] {
        let k = m.mark();
        m.add_pillow(Vec3::new(w * 0.62, 0.045, l * 0.75), 8.0, 6, put(x, 1.53 - x.abs() * 0.05, z, turn_y(yaw) * turn_z(-x * 4.0)), p.lit(0x51619E));
        let dust = v3(p.lit(0xD79A6A));
        m.paint_faces_since(k, |c, n, col| if n.y > 0.4 && wobble(c * 2.6) > -0.05 { dust } else { col });
    }
    // the neck, and a head that has nodded off
    strut(&mut m, Vec3::new(0.0, 1.4, 0.75), Vec3::new(0.0, 2.45, 0.92), 0.075, steel);
    let head = put(0.0, 2.62, 1.0, turn_x(24.0) * turn_z(-7.0));
    let h = m.mark();
    m.add_pillow(Vec3::new(0.46, 0.22, 0.24), 4.5, 6, Transform::IDENTITY, white);
    for s in [-1.0, 1.0] {
        m.add_lathe(&[(0.0, 0.0), (0.15, 0.0), (0.16, 0.10), (0.12, 0.12), (0.0, 0.10)], 14, put(0.22 * s, 0.0, 0.22, turn_x(90.0)), dark);
        // eyelids, nearly down
        let l = m.mark();
        m.add_sphere(0.155, 2, at(Vec3::new(0.22 * s, 0.0, 0.27)), p.lit(0xCFC3B8));
        m.deform_since(l, |q| Vec3::new(q.x, q.y.max(-0.035 + 0.02 * s), q.z));
    }
    // the hat
    let c = m.mark();
    m.add_lathe(&[(0.0, 0.0), (0.20, 0.0), (0.0, 0.52)], 16, put(0.06, 0.20, 0.0, turn_z(-8.0)), p.lit(0x5E7FE0));
    let stripe = v3(p.lit(0xFFF3D8));
    m.paint_faces_since(c, |q, _, col| if ((q.y * 6.5 + (q.z.atan2(q.x)) * 0.32).rem_euclid(1.0)) < 0.42 { stripe } else { col });
    m.add_sphere(0.075, 2, at(Vec3::new(0.14, 0.73, 0.0)), p.lit(0xFFE27A));
    m.deform_since(h, |q| head.transform_point(q));
    // an arm folded in its lap
    cable(&mut m, &[Vec3::new(0.45, 1.05, 1.1), Vec3::new(0.62, 1.25, 1.55), Vec3::new(0.25, 0.80, 1.72), Vec3::new(-0.15, 0.72, 1.45)], 0.06, steel);
    m.add_pillow(Vec3::new(0.15, 0.12, 0.17), 4.0, 4, at(Vec3::new(-0.2, 0.70, 1.42)), dark);
    m.deform_since(k, |q| turn_z(5.0) * q);
    for s in [-1.0, 1.0] {
        for z in [-0.95, 0.05, 1.0] {
            let sunk = if s > 0.0 && z > 0.5 { -0.26 } else { 0.0 };
            let w = Vec3::new(1.12 * s, 0.40 + sunk - 0.05 * s, z);
            strut(&mut m, Vec3::new(0.72 * s, 0.98, z * 0.7), w, 0.055, steel);
            m.add_lathe(&[(0.0, -0.17), (0.34, -0.17), (0.40, -0.10), (0.41, 0.0), (0.40, 0.10), (0.34, 0.17), (0.0, 0.17)], 15, Transform::from_translation(w).with_rotation(turn_z(90.0)), dark);
            m.add_lathe(&[(0.0, 0.18), (0.16, 0.19), (0.0, 0.24)], 9, Transform::from_translation(w).with_rotation(turn_z(-90.0 * s)), gold);
        }
    }
    // the cake
    let cake = Vec3::new(-0.35, 0.0, 2.55);
    m.add_lathe(&[(0.0, 0.0), (0.46, 0.0), (0.50, 0.05), (0.0, 0.06)], 18, at(cake), p.lit(0xF3EEE4));
    m.add_lathe(&[(0.0, 0.05), (0.34, 0.05), (0.36, 0.30), (0.0, 0.32)], 18, at(cake), p.lit(0x9A5B45));
    let k = m.mark();
    m.add_lathe(&[(0.36, 0.22), (0.39, 0.30), (0.36, 0.38), (0.0, 0.40)], 24, at(cake), p.lit(0xF7DCE6));
    m.deform_since(k, |q| Vec3::new(q.x, q.y - 0.05 * ((q.z - cake.z).atan2(q.x - cake.x) * 7.0).sin().max(0.0) * if q.y < 0.33 { 1.0 } else { 0.0 }, q.z));
    m.add_tube(&[cake + Vec3::Y * 0.38, cake + Vec3::Y * 0.72], &[0.045, 0.045], 8, Transform::IDENTITY, p.lit(0x8FD8E8));
    m.add_lathe(&[(0.0, 0.0), (0.055, 0.05), (0.06, 0.10), (0.03, 0.19), (0.0, 0.27)], 9, at(cake + Vec3::Y * 0.74), p.glow(0xFFE39A, Glow::Flicker));
    // a present it cannot open, and a balloon that has given up
    let g = put(0.95, 0.27, 2.35, turn_y(-24.0));
    m.add_pillow(Vec3::splat(0.29), 8.0, 4, g, p.lit(0x7D5BC8));
    m.add_squircle(Vec3::new(0.30, 0.302, 0.06), 8.0, 1, g, gold);
    m.add_squircle(Vec3::new(0.06, 0.302, 0.30), 8.0, 1, g, gold);
    for s in [-1.0, 1.0] {
        m.add_ball(Vec3::new(0.13, 0.08, 0.06), 12, 7, g * put(0.10 * s, 0.35, 0.0, turn_z(24.0 * s)), gold);
    }
    m.add_ball(Vec3::new(0.30, 0.22, 0.27), 20, 10, at(Vec3::new(-1.45, 0.24, 2.0)), p.lit(0x6FA8E8));
    cable(&mut m, &[Vec3::new(-1.2, 0.14, 2.1), Vec3::new(-0.95, 0.05, 2.5), Vec3::new(-1.25, 0.04, 2.8), Vec3::new(-1.0, 0.03, 3.1)], 0.012, p.lit(0xF3EEE4));
    ground_shade(&mut m, 0, 0.5, 0.32);
    m
}

/// An obelisk, gold-capped, its spells still running at a whisper. `whole` = it kept its top.
pub fn obelisk(p: &Paints, h: f32, whole: bool, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let c = p.lit(BASALT);
    let r = h * 0.115;
    let sq = |r: f32| card(r * 2.0, r * 2.0, r * 0.16);
    let top = if whole { 1.0 } else { d.range(0.5, 0.68) };
    m.add_extrude(&sq(r * 1.55), 0.5, 0.08, put(0.0, 0.12, 0.0, turn_x(-90.0)), p.lit(BASALT_DEEP));
    let k = m.mark();
    for i in 0..4 {
        // four courses, so the edge has something to be chipped at
        let (a, b) = (i as f32 / 4.0 * top, (i + 1) as f32 / 4.0 * top);
        m.add_extrude(&sq(r), h * (b - a), 0.05, put(0.0, h * (a + b) * 0.5 + 0.3, 0.0, turn_x(-90.0)), c);
    }
    m.deform_since(k, |q| {
        let t = (q.y - 0.3) / h;
        let s = 1.0 - 0.36 * t;
        let snap = if whole { 0.0 } else { smooth(top - 0.12, top, t) * (0.16 * h * ((q.x * 1.3 + q.z) / r).sin() * 0.5 + 0.02 * h) };
        Vec3::new(q.x * s, q.y - snap.max(0.0), q.z * s)
    });
    if whole {
        let w = r * 0.70;
        let k = m.mark();
        m.add_extrude(&sq(w), h * 0.13, 0.0, put(0.0, h * 1.065 + 0.3, 0.0, turn_x(-90.0)), p.lit(GOLD));
        m.deform_since(k, |q| {
            let t = ((q.y - h - 0.3) / (h * 0.13)).clamp(0.0, 1.0);
            Vec3::new(q.x * (1.04 - t), q.y, q.z * (1.04 - t))
        });
    }
    // the spells: an eye, a wave, an ankh, a turtle nobody noticed them add
    let light = p.glow(0xE9B85A, Glow::Breathe);
    for (row, y) in [0.24f32, 0.40, 0.56].into_iter().enumerate() {
        if y > top - 0.1 {
            continue;
        }
        for side in 0..4 {
            let s = 1.0 - 0.36 * y;
            let face = Transform::from_rotation(turn_y(90.0 * side as f32)) * put(0.0, h * y + 0.3, r * s + 0.012, turn_x(-2.4));
            let g = r * 0.42;
            match (row + side + seed as usize) % 4 {
                0 => {
                    m.add_extrude(&circle(10, g, g * 0.5), 0.03, 0.0, face, light);
                    m.add_extrude(&circle(8, g * 0.3, g * 0.3), 0.05, 0.0, face, c);
                }
                1 => {
                    for k in 0..3 {
                        m.add_squircle(Vec3::new(g * 0.9, g * 0.10, 0.02), 4.0, 1, face * put(0.0, (k as f32 - 1.0) * g * 0.45, 0.0, turn_z(if k % 2 == 0 { 9.0 } else { -9.0 })), light);
                    }
                }
                2 => {
                    m.add_torus(g * 0.36, g * 0.10, 12, 5, face * put(0.0, g * 0.46, 0.0, turn_x(90.0)), light);
                    m.add_squircle(Vec3::new(g * 0.10, g * 0.55, 0.02), 5.0, 1, face * at(Vec3::new(0.0, -g * 0.42, 0.0)), light);
                    m.add_squircle(Vec3::new(g * 0.48, g * 0.10, 0.02), 5.0, 1, face * at(Vec3::new(0.0, -g * 0.10, 0.0)), light);
                }
                _ => turtle_badge(&mut m, g * 1.05, face, light, light, c),
            }
        }
    }
    let q = turn_z(d.range(-7.0, 7.0)) * turn_x(d.range(-7.0, 7.0));
    m.deform_since(0, |v| q * v - Vec3::Y * 0.3);
    if !whole {
        stone(&mut m, Vec3::new(r * 1.5, r * 0.8, r * 0.85), 11, 0.72, seed + 3, put(r * 3.2, r * 0.45, r * 1.2, turn_y(31.0) * turn_z(8.0)), c);
    }
    ground_shade(&mut m, 0, 1.2, 0.4);
    m
}

/// Two columns and what they held up. The gate to something that is all gate now.
/// Its posts stand at x = +-`half`.
pub fn gate(p: &Paints, half: f32, h: f32) -> MeshData {
    let mut m = MeshData::new();
    let (c, gold, lapis) = (p.lit(0xD9AE78), p.lit(GOLD), p.lit(LAPIS));
    for s in [-1.0, 1.0] {
        let x = half * s;
        m.add_lathe(&[(0.0, -0.4), (0.95, -0.4), (0.95, 0.22), (0.80, 0.34), (0.66, 0.40)], 16, at(Vec3::new(x, 0.0, 0.0)), p.rock(RUST_MID));
        for i in 0..4 {
            let y = 0.36 + i as f32 * (h - 1.3) / 4.0;
            let t = (h - 1.3) / 4.0;
            m.add_lathe(&[(0.0, 0.0), (0.58, 0.0), (0.64, 0.05), (0.63, t - 0.05), (0.57, t), (0.0, t)], 14, put(x + 0.04 * (i as f32 * 2.2 + s).sin(), y, 0.04 * (i as f32 * 1.7).cos(), turn_y(i as f32 * 40.0)), if i == 3 { lapis } else { c });
        }
        // a lotus on top
        let k = m.mark();
        m.add_lathe(&[(0.58, 0.0), (0.66, 0.12), (0.92, 0.55), (1.02, 0.78), (0.86, 0.90), (0.0, 0.90)], 20, at(Vec3::new(x, h - 0.95, 0.0)), gold);
        let l = v3(lapis);
        m.paint_faces_since(k, |q, _, col| if ((q.z.atan2(q.x - x) / TAU * 10.0).rem_euclid(1.0)) < 0.42 && q.y < h - 0.12 { l } else { col });
    }
    // the lintel, cracked through and thinking about it
    for (x0, x1, dy, a) in [(-half - 1.25, -0.15, 0.0, 1.5f32), (0.05, half + 1.1, -0.05, -2.5)] {
        let w = x1 - x0;
        m.add_pillow(Vec3::new(w * 0.5, 0.48, 0.82), 8.0, 6, put((x0 + x1) * 0.5, h + 0.42 + dy, 0.0, turn_z(a)), c);
        m.add_pillow(Vec3::new(w * 0.5 + 0.10, 0.13, 0.95), 8.0, 4, put((x0 + x1) * 0.5, h + 0.94 + dy, 0.0, turn_z(a)), p.rock(RUST_MID));
    }
    // the winged disc, with a beak where the sun should be
    m.add_lathe(&[(0.0, -0.08), (0.42, -0.08), (0.50, 0.0), (0.42, 0.08), (0.0, 0.08)], 16, put(-0.05, h + 0.48, 0.90, turn_x(90.0)), gold);
    for s in [-1.0f32, 1.0] {
        for i in 0..3 {
            let l = 1.35 - i as f32 * 0.28;
            m.add_squircle(Vec3::new(l * 0.5, 0.09, 0.05), 5.0, 1, put(-0.05 + s * (0.46 + l * 0.5), h + 0.60 - i as f32 * 0.19, 0.86, turn_z(s * (7.0 - i as f32 * 5.0))), if i == 1 { gold } else { lapis });
        }
    }
    ground_shade(&mut m, 0, 1.0, 0.42);
    m
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A small skull with the wrong number of eyes, and the rest of its owner.
pub fn small_bones(p: &Paints, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let (bone, dark) = (p.lit(BONE), p.lit(0x54303A));
    let q = turn_y(d.range(0.0, 360.0)) * turn_z(d.range(-14.0, 14.0));
    let k = m.mark();
    m.add_pillow(Vec3::new(0.42, 0.36, 0.44), 2.6, 5, at(Vec3::Y * 0.30), bone);
    m.add_pillow(Vec3::new(0.27, 0.18, 0.28), 3.0, 4, at(Vec3::new(0.0, 0.10, 0.36)), bone);
    for (x, y, r) in [(-0.19, 0.36, 0.11), (0.19, 0.36, 0.11), (0.0, 0.55, 0.085)] {
        m.add_ball(Vec3::new(r, r * 1.15, 0.07), 12, 7, put(x, y, 0.385 - (y - 0.36) * 0.55, turn_x(-24.0 * (y - 0.3) * 4.0)), dark);
    }
    for s in [-1.0, 1.0] {
        m.add_tube(&[Vec3::new(0.30 * s, 0.50, 0.0), Vec3::new(0.62 * s, 0.72, 0.02), Vec3::new(0.70 * s, 1.05, 0.16)], &[0.10, 0.075, 0.01], 8, Transform::IDENTITY, p.lit(BONE_DEEP));
    }
    m.deform_since(k, |v| q * v);
    for i in 0..4 {
        let z = -0.85 - i as f32 * 0.38;
        let r = 0.42 - 0.05 * i as f32;
        let path: Vec<Vec3> = (0..=6).map(|k| k as f32 / 6.0 * PI).map(|a| Vec3::new(a.cos() * r, a.sin() * r * 1.05 - 0.04, z + 0.05 * (a * 2.0).sin())).collect();
        m.add_tube(&path, &[0.02, 0.048, 0.055, 0.06, 0.055, 0.048, 0.02], 5, Transform::from_rotation(turn_y(d.range(-8.0, 8.0))), bone);
    }
    ground_shade(&mut m, 0, 0.3, 0.3);
    m
}

/// Underfoot: what the wind has been able to carry this far.
pub fn litter(p: &Paints, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let tones = [RUST_DEEP, RUST, CREAM, RUST_MID];
    for i in 0..3 + (d.unit() * 4.0) as u32 {
        let (a, r, s) = (d.range(0.0, TAU), d.range(0.05, 0.9), d.range(0.08, 0.30));
        stone(&mut m, Vec3::new(s * 1.2, s * 0.5, s), 7, 0.70, seed + i, put(a.cos() * r, s * 0.25, a.sin() * r, turn_y(a * 90.0) * turn_z(d.range(-10.0, 10.0))), p.rock(tones[(seed + i) as usize % 4]));
    }
    m
}

#[allow(dead_code)]
pub fn sheet(p: &Paints) -> Vec<(&'static str, MeshData)> {
    vec![
        ("idol", idol(p)),
        ("birthday", birthday_rover(p)),
        ("skull", worm_skull(p)),
        ("rib", rib(p, 5.5, 4)),
        ("rib2", rib(p, 4.5, 3)),
        ("arch", arch(p, 9.0, 5.4, 1.5, 4)),
        ("hoodoo", hoodoo(p, 6.5, 2)),
        ("hoodoo2", hoodoo(p, 4.2, 5)),
        ("hoodoo3", hoodoo(p, 8.0, 9)),
        ("fin", fin(p, 8.0, 1)),
        ("fin2", fin(p, 5.0, 4)),
        ("table", table(p, 4.4, 1)),
        ("table2", table(p, 2.6, 6)),
        ("slabs", slabs(p, 3.4, 2)),
        ("slabs2", slabs(p, 2.2, 6)),
        ("thorns", thorns(p, 1)),
        ("thorns2", thorns(p, 2)),
        ("obelisk", obelisk(p, 6.4, true, 1)),
        ("obelisk2", obelisk(p, 6.0, false, 2)),
        ("gate", gate(p, 2.7, 4.8)),
        ("bones", small_bones(p, 1)),
    ]
}
