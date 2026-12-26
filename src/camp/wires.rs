//! What hangs between two places at the camp: strings of lights, the washing line, the parachute
//! that is an awning now. Modelled where it is, in metres from the middle of the world.

use crate::meshkit::{at, MeshData};
use crate::scenery::kit::*;
use bevy::prelude::*;
use std::f32::consts::PI;

const BULBS: [u32; 5] = [0xFFE6B0, 0xFF9E8A, 0xFFE6B0, 0x9BE8CF, 0xFFD27A];

/// Along a line that hangs through, 0..1.
pub fn hangs(a: Vec3, b: Vec3, sag: f32, t: f32) -> Vec3 {
    let up = ((a + b) * 0.5).normalize_or(Vec3::Y);
    a.lerp(b, t) - up * sag * 4.0 * t * (1.0 - t)
}

/// Party lights. From where to where, and how far they hang through; `first` so that two strings
/// do not begin with the same colour.
pub fn lights(m: &mut MeshData, p: &Paints, a: Vec3, b: Vec3, sag: f32, first: usize) {
    let long = a.distance(b);
    let n = (long / 0.5).ceil() as usize;
    let via: Vec<Vec3> = (0..=n).map(|i| hangs(a, b, sag, i as f32 / n as f32)).collect();
    m.add_tube(&via, &vec![0.011; n + 1], 5, Transform::IDENTITY, p.lit(0x4A4768));
    let bulbs = (long / 0.66).round().max(1.0) as usize;
    for i in 0..bulbs {
        let t = (i as f32 + 0.5) / bulbs as f32;
        let c = hangs(a, b, sag, t);
        let up = c.normalize_or(Vec3::Y);
        let q = Quat::from_rotation_arc(Vec3::Y, up);
        let glow = if (i + first) % 4 == 2 { Glow::Breathe } else { Glow::Steady };
        m.add_lathe(&[(0.0, -0.045), (0.020, -0.042), (0.022, 0.0), (0.0, 0.004)], 7, Transform::from_translation(c).with_rotation(q), p.lit(0x3B3648));
        m.add_ball(Vec3::new(0.040, 0.055, 0.040), 9, 6, Transform::from_translation(c - up * 0.088).with_rotation(q), p.glow(BULBS[(i + first) % BULBS.len()], glow));
    }
}

/// Where the light of such a string falls: a few places along it.
pub fn glow_at(a: Vec3, b: Vec3, sag: f32) -> [Vec3; 1] {
    [hangs(a, b, sag, 0.5)]
}

/// A line for his washing.
pub fn washing_line(m: &mut MeshData, p: &Paints, a: Vec3, b: Vec3, sag: f32) {
    let via: Vec<Vec3> = (0..=14).map(|i| hangs(a, b, sag, i as f32 / 14.0)).collect();
    m.add_tube(&via, &[0.009; 15], 5, Transform::IDENTITY, p.lit(0xF7ECD2));
    // a knot at each end, and what was left over
    for (e, o) in [(a, b), (b, a)] {
        m.add_ball(Vec3::splat(0.026), 7, 5, at(e), p.lit(0xF7ECD2));
        let up = e.normalize_or(Vec3::Y);
        let side = up.cross((o - e).normalize_or(Vec3::X));
        m.add_tube(&[e, e + side * 0.03 - up * 0.10, e + side * 0.02 - up * 0.19], &[0.009, 0.009, 0.006], 5, Transform::IDENTITY, p.lit(0xF7ECD2));
    }
}

/// The parachute as an awning. `high` are the two corners at the ship, `low` the two on the poles
/// (in the same order), `feet` where those stand.
pub fn awning(m: &mut MeshData, p: &Paints, high: [Vec3; 2], low: [Vec3; 2], feet: [Vec3; 2]) {
    let up = (high[0] + low[1]).normalize_or(Vec3::Y);
    let (cream, butter) = (p.lit(0xF7ECD2), v3(p.lit(0xF3CC5E)));
    let k = m.mark();
    let gores = 6.0;
    let front = (low[0] + low[1] - high[0] - high[1]).normalize_or(Vec3::Z);
    let cloth = |u: f32, v: f32| {
        // (the last bit of it hangs down over the front, in scallops)
        let hem = ((v - 0.86) / 0.14).clamp(0.0, 1.0);
        let along = (v / 0.86).min(1.0);
        let edge = high[0].lerp(high[1], u).lerp(low[0].lerp(low[1], u), along);
        let gore = (u * gores * PI).sin().abs();
        let belly = 0.26 * (along * PI).sin() * (0.45 + 0.55 * (u * PI).sin()) + 0.05 * gore * along;
        edge - up * (belly * 0.8 + hem * (0.10 + 0.13 * gore)) + front * hem * 0.02
    };
    m.add_sheet((36, 12), Transform::IDENTITY, cream, p.lit(0xE2D3B4), |u, v| cloth(1.0 - u, v));
    let across = (high[1] - high[0]).normalize_or(Vec3::X);
    let wide = (high[1] - high[0]).length();
    m.paint_faces_since(k, |c, _, col| {
        let u = ((c - high[0]).dot(across) / wide).clamp(0.0, 0.999);
        if (u * gores) as i32 % 2 == 0 { butter * if col.x < 0.62 { 0.86 } else { 1.0 } } else { col }
    });
    for i in 0..2 {
        let top = low[i] + (low[i] - feet[i]).normalize_or(up) * 0.10;
        strut(m, feet[i] - up * 0.15, top, 0.032, p.lit(if i == 0 { 0xE58A4E } else { 0xD6D7E2 }));
        m.add_ball(Vec3::splat(0.044), 8, 6, at(top), p.lit(0x3B3648));
        // the shroud lines that are left hold it down
        let peg = feet[i] + front * 0.62 + across * if i == 0 { -0.34 } else { 0.34 };
        strut(m, top, peg, 0.007, p.lit(0xFFFDF6));
        strut(m, peg - up * 0.06, peg + up * 0.09, 0.015, p.lit(0xF0705C));
    }
}
