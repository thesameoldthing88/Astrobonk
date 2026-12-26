//! WHAT MOVES in the kitchen, and what one sees of the rest of the house: his rock, the lid of the tank, a
//! leaf of salad, a hand in a cardigan; and down the hall, a long way off, a front door.
//!
//! In his units, like the tank. Round the tank a unit is about a hand; the hall is as big as halls are
//! next to that, and it is a picture of a hall: nothing in it is lit by anything, it is painted as it looks
//! at night with the lamp on outside.

use super::tank::{COUNTER, WALL};
use crate::door::model as front;
use crate::meshkit::{at, tone, MeshData};
use crate::scenery::kit::{card, circle, put, strut, turn_x, turn_y, turn_z, v3, wobble, Dice, Paints};
use bevy::prelude::*;
use std::f32::consts::PI;

// ------------------------------------------------------------------ his rock

/// How high the flat top of it is, and how far it reaches to either side of its middle.
pub const ROCK_TOP: f32 = 0.90;
pub const ROCK_HALF: f32 = 0.64;

/// Stood on y = 0. Low on the side he leans against (-X), high on the other, and flat where somebody
/// might want to stand on it. It has a white stripe, so that one knows it again.
pub fn rock() -> MeshData {
    let mut m = MeshData::new();
    let slate = Color::srgb(0.47, 0.45, 0.60);
    let k = m.mark();
    m.add_squircle(Vec3::new(ROCK_HALF, 0.56, 0.58), 2.7, 4, at(Vec3::Y * 0.38), slate);
    m.deform_since(k, |p| {
        let u = ((p.x / ROCK_HALF + 0.95) / 1.05).clamp(0.0, 1.0);
        let up = 0.55 + 0.45 * u * u * (3.0 - 2.0 * u);
        let y = p.y * up;
        // (worn flat: he has sat here for years)
        let y = if y > ROCK_TOP - 0.06 { ROCK_TOP - 0.06 + (y - ROCK_TOP + 0.06) * 0.55 } else { y };
        let cut = 0.030 * wobble(p * 5.2) + 0.016 * wobble(p * 11.0 + 3.0);
        Vec3::new(p.x * (1.0 + cut), y + cut * 0.5, p.z * (1.0 + cut))
    });
    let (pale, dark, moss) = (v3(Color::srgb(0.95, 0.91, 0.86)), v3(tone(slate, 0.60)), v3(Color::srgb(0.30, 0.52, 0.34)));
    m.paint_since(k, |p, n, c| {
        // the stripe goes all the way round, on the slant
        let s = p.x * 0.80 + p.y * 0.55 - 0.40 + 0.030 * wobble(p * 4.0);
        let c = if s.abs() < 0.062 { pale } else { c * (0.74 + 0.36 * n.y.clamp(-0.4, 1.0)) };
        let c = if wobble(p * 7.0 + 1.0) > 0.52 && p.y < 0.34 && s.abs() > 0.10 { moss } else { c };
        c.lerp(dark, (1.0 - p.y / 0.16).clamp(0.0, 1.0) * 0.8)
    });
    m
}

/// What it leaves behind it in the gravel: one unit long toward +X, to be drawn out as far as it has
/// come.
pub fn furrow() -> MeshData {
    let mut m = MeshData::new();
    let (deep, bank) = (Color::srgb(0.60, 0.47, 0.33), Color::srgb(0.90, 0.78, 0.58));
    m.add_patch(16, 6, |u, v| Vec3::new(u, 0.016 + 0.012 * (u * 40.0 + v * 9.0).sin().abs(), 0.44 - 0.88 * v), Transform::IDENTITY, deep);
    m.paint_since(0, |p, _, c| c * (1.0 + 0.25 * (p.z / 0.44).powi(2) + 0.10 * (p.x * 70.0).sin()));
    for s in [-1.0f32, 1.0] {
        let line: Vec<Vec3> = (0..=14).map(|i| i as f32 / 14.0).map(|t| Vec3::new(t, 0.010, s * (0.47 + 0.02 * (t * 23.0).sin()))).collect();
        let fat: Vec<f32> = (0..=14).map(|i| 0.050 + 0.014 * (i as f32 * 1.9).sin()).collect();
        m.add_tube(&line, &fat, 8, Transform::IDENTITY, bank);
    }
    m
}

// ------------------------------------------------------------------ the lid, and lunch

/// Half as wide and half as deep as it is.
pub const LID: Vec2 = Vec2::new(2.17, 2.12);

/// The lid of the tank, from the middle of its underside. Pink plastic, with slots to breathe through.
pub fn lid() -> MeshData {
    let mut m = MeshData::new();
    let pink = Color::srgb(1.0, 0.52, 0.72);
    m.add_pillow(Vec3::new(LID.x, 0.10, LID.y), 9.0, 3, at(Vec3::Y * 0.10), pink);
    m.add_pillow(Vec3::new(LID.x - 0.34, 0.08, LID.y - 0.34), 8.0, 3, at(Vec3::Y * 0.22), tone(pink, 1.12));
    for i in -3..=3 {
        for s in [-1.0, 1.0] {
            for y in [-0.004, 0.302] {
                m.add_pillow(Vec3::new(0.095, 0.012, 0.56), 4.0, 2, at(Vec3::new(i as f32 * 0.47, y, s * 0.78)), Color::srgb(0.32, 0.12, 0.26));
            }
        }
    }
    let arc: Vec<Vec3> = (0..=8).map(|i| i as f32 / 8.0 * PI).map(|a| Vec3::new(a.cos() * 0.42, 0.28 + a.sin() * 0.24, 0.0)).collect();
    m.add_tube(&arc, &[0.055; 9], 8, Transform::IDENTITY, tone(pink, 0.84));
    m
}

/// Salad: from where his beak holds it, forward and down.
pub fn salad() -> MeshData {
    let mut m = MeshData::new();
    let (green, rib) = (Color::srgb(0.50, 0.84, 0.30), Color::srgb(0.88, 0.95, 0.68));
    let leaf = |u: f32, s: f32| {
        let wide = 0.025 + 0.20 * (u * 2.6).sin().max(0.0).powf(0.7);
        let frill = 0.040 * s.abs().powi(3) * (u * 26.0).sin();
        Vec3::new(s * wide, -0.34 * u * u - 0.05 * u + frill - 0.07 * s * s * u, 0.33 * (u * 1.35).sin())
    };
    m.add_sheet((18, 8), Transform::IDENTITY, green, tone(green, 0.72), |u, v| leaf(u, v * 2.0 - 1.0));
    m.paint_since(0, |p, _, c| if p.x.abs() < 0.016 { v3(rib) } else { c * (0.86 + 0.5 * p.x.abs() / 0.2) });
    m
}

// ------------------------------------------------------------------ the hand

/// The end of the finger is the origin and the glass is just beyond it (-Z); the arm goes away to the
/// right. Her other hand is holding a cup of tea.
pub fn hand() -> MeshData {
    let mut m = MeshData::new();
    let (skin, wool, cuff) = (Color::srgb(0.80, 0.58, 0.44), Color::srgb(0.93, 0.66, 0.20), Color::srgb(0.80, 0.53, 0.14));
    let v = Vec3::new;
    let k = m.mark();
    // the finger that does the knocking
    m.add_tube(&crate::scenery::kit::through(&[v(0.0, 0.0, -0.045), v(0.10, 0.040, 0.0), v(0.26, 0.070, 0.030), v(0.47, 0.030, 0.035)], 4), &[0.036, 0.044, 0.049, 0.052, 0.053, 0.053, 0.056, 0.057, 0.055, 0.056, 0.060, 0.064, 0.068], 12, Transform::IDENTITY, skin);
    // the back of the hand
    m.add_squircle(v(0.27, 0.205, 0.105), 2.3, 4, at(v(0.68, -0.105, 0.015)).with_rotation(turn_z(-6.0)), skin);
    // three that are folded away, and the thumb along the top
    for (x, y, r) in [(0.45, -0.085, 0.064), (0.475, -0.185, 0.060), (0.52, -0.270, 0.052)] {
        m.add_tube(&crate::scenery::kit::through(&[v(x + 0.05, y, 0.035), v(x - 0.10, y - 0.006, 0.045), v(x - 0.155, y - 0.012, -0.045), v(x - 0.03, y - 0.015, -0.110)], 3), &[r * 1.06, r * 1.04, r, r, r * 0.97, r * 0.95, r * 0.94, r * 0.90, r * 0.84, r * 0.76], 12, Transform::IDENTITY, skin);
    }
    m.add_tube(&crate::scenery::kit::through(&[v(0.74, 0.045, -0.010), v(0.55, 0.115, 0.010), v(0.40, 0.125, 0.0), v(0.31, 0.098, -0.020)], 3), &[0.090, 0.080, 0.070, 0.066, 0.062, 0.060, 0.058, 0.054, 0.048, 0.036], 12, Transform::IDENTITY, skin);
    m.add_tube(&[v(0.88, -0.125, 0.0), v(1.16, -0.160, 0.0)], &[0.135, 0.125], 14, Transform::IDENTITY, skin);
    m.paint_since(k, |p, n, c| {
        // knuckles, and what the years left on the back of it
        let fold = [(0.26, 0.07), (0.44, 0.03)].iter().any(|(x, y)| Vec2::new(p.x - x, (p.y - y) * 0.45).length() < 0.022) && n.z > 0.2;
        let spot = wobble(p * 23.0) > 0.88 && p.x > 0.5 && n.z > 0.2;
        c * (0.82 + 0.18 * n.y.clamp(-0.3, 1.0)) * if fold { 0.74 } else if spot { 0.80 } else { 1.0 }
    });
    // a nail, and a plaster: he is a turtle, not a saint
    m.add_pillow(v(0.030, 0.026, 0.008), 3.0, 2, put(0.038, 0.022, 0.026, turn_z(18.0) * turn_y(14.0)), Color::srgb(0.98, 0.84, 0.78));
    m.add_tube(&[v(0.165, 0.052, 0.016), v(0.235, 0.066, 0.027)], &[0.062, 0.062], 14, Transform::IDENTITY, Color::srgb(0.98, 0.93, 0.84));
    // the cuff, turned back once, and the sleeve, which somebody knitted
    let k = m.mark();
    m.add_tube(&[v(1.06, -0.148, 0.0), v(1.09, -0.152, 0.0), v(1.27, -0.176, 0.0), v(1.30, -0.180, 0.0)], &[0.158, 0.186, 0.192, 0.166], 28, Transform::IDENTITY, cuff);
    m.paint_since(k, |p, _, c| if ((p.z.atan2(p.y + 0.16)) * 9.0).sin() > 0.35 { c * 0.72 } else { c });
    let k = m.mark();
    m.add_tube(&crate::scenery::kit::through(&[v(1.24, -0.172, 0.0), v(1.42, -0.21, 0.02), v(1.85, -0.34, 0.08), v(2.9, -0.80, 0.30)], 4), &[0.170, 0.205, 0.235, 0.255, 0.265, 0.272, 0.285, 0.300, 0.318, 0.335, 0.350, 0.362, 0.372], 28, Transform::IDENTITY, wool);
    m.paint_since(k, |p, n, c| {
        let a = p.z.atan2(p.y + 0.16 + (p.x - 1.24) * 0.38);
        // stocking stitch: a ladder of little Vs
        let v = ((p.x * 34.0 + (a * 7.0).sin().abs() * 1.6).sin() * 0.5 + 0.5) * 0.16;
        c * (0.86 + v) * (0.88 + 0.12 * n.y)
    });
    // one wooden button, sewn on with somebody else's thread
    let b = at(v(1.18, -0.075, 0.172)).with_rotation(turn_x(-24.0));
    m.add_extrude(&circle(16, 0.050, 0.050), 0.030, 0.010, b, Color::srgb(0.55, 0.34, 0.20));
    for x in [-0.015, 0.015] {
        m.add_ball(Vec3::new(0.007, 0.007, 0.004), 6, 4, b * at(v(x, 0.0, 0.017)), Color::srgb(0.24, 0.80, 0.72));
    }
    m
}

/// He has very clean feet, now. Pairs of them, from the wall of the tank to the end of the counter
/// (`from` to `to`, on it).
pub fn prints(from: Vec3, to: Vec3) -> MeshData {
    let mut m = MeshData::new();
    let way = (to - from).normalize_or(Vec3::X);
    let side = Vec3::Y.cross(way);
    let n = (from.distance(to) / 0.21) as usize;
    let mut d = Dice::new(29);
    for i in 0..=n {
        let s = if i % 2 == 0 { 1.0 } else { -1.0 };
        let p = from + way * (i as f32 * 0.21) + side * (s * 0.42 + d.range(-0.02, 0.02)) + Vec3::Y * 0.006;
        let dry = 1.0 - 0.45 * i as f32 / n as f32;
        // (wet wood is only darker, and catches the lamp along one edge)
        m.add_extrude(&circle(14, 0.115 * dry, 0.135 * dry), 0.012, 0.0, at(p).with_rotation(turn_x(-90.0)), Color::srgb(0.30, 0.18, 0.13));
        m.add_extrude(&circle(10, 0.055 * dry, 0.030 * dry), 0.015, 0.0, at(p + Vec3::new(-0.02, 0.0, -0.05)).with_rotation(turn_x(-90.0)), Color::srgb(0.80, 0.70, 0.62));
        for t in [-0.6f32, 0.0, 0.6] {
            let toe = p + (way * t.cos() + side * t.sin()) * 0.155 * dry;
            m.add_extrude(&circle(8, 0.034 * dry, 0.034 * dry), 0.012, 0.0, at(toe).with_rotation(turn_x(-90.0)), Color::srgb(0.30, 0.18, 0.13));
        }
    }
    m
}

// ------------------------------------------------------------------ the hall

/// Where the camera stands that sees all of it: the first of the five, and the last.
pub const WIDE_EYE: Vec3 = Vec3::new(-0.60, 1.45, 4.90);
/// The doorway in the kitchen's wall, from the left edge of it to the right.
pub const DOORWAY: (f32, f32) = (3.95, 6.25);
/// The kitchen's floor. (Nobody has seen it.)
const FLOOR: f32 = COUNTER - 4.5;
/// The front door is this far off, and a metre is so many units there.
const FAR: f32 = 58.0;
const METRE: f32 = 5.0;

/// The way down the hall: from under the camera's feet, through the middle of the doorway.
fn hall_way() -> Transform {
    let mid = Vec3::new((DOORWAY.0 + DOORWAY.1) * 0.5, 0.0, WALL);
    let to = (mid - WIDE_EYE).with_y(0.0).normalize();
    Transform::from_translation(WIDE_EYE.with_y(FLOOR)).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Z, to))
}

/// The front door as one sees it from in here, its foot in the middle.
fn hung() -> Transform {
    hall_way() * at(Vec3::new(0.0, -front::SILL * METRE, -FAR)).with_rotation(turn_y(180.0)).with_scale(Vec3::splat(METRE))
}

/// Where the flap hangs in it.
pub fn flap_hangs() -> Transform {
    hung() * at(front::HINGE) * at(Vec3::new(front::FLAP.x, front::FLAP.y, -front::FLAP.z))
}

fn paints() -> Paints {
    Paints::new(Vec3::ONE, 0x808080, |v| v)
}

/// What there is of light in here, on a thing painted `c`.
fn by_night(c: Vec3) -> Vec3 {
    c * Vec3::new(0.115, 0.135, 0.215)
}

/// The hall, and the door at the end of it: green, a round window, a small raincoat on a hook. There is a
/// lamp on out there.
pub fn hall() -> MeshData {
    let mut m = MeshData::new();
    let p = paints();
    let way = hall_way();
    let half = 4.75;
    // boards, and lying along them, all the way to us, what the window lets in
    let k = m.mark();
    let boards = 11;
    for b in 0..boards {
        let (x0, x1) = ((b as f32 / boards as f32 * 2.0 - 1.0) * half, ((b + 1) as f32 / boards as f32 * 2.0 - 1.0) * half);
        let tint = 0.78 + 0.22 * ((b * 7 % 5) as f32 / 4.0);
        let k = m.mark();
        m.add_patch(3, 26, |u, v| Vec3::new(x0 + (x1 - x0) * (0.03 + 0.94 * u), 0.0, -(9.0 + (FAR - 9.0) * v * v)), Transform::IDENTITY, tone(Color::srgb(0.70, 0.44, 0.28), tint));
        m.paint_since(k, |_, _, c| by_night(c) * 1.15);
    }
    let warm = Vec3::new(1.55, 0.86, 0.30);
    m.paint_since(k, |q, _, c| {
        let far = -q.z / FAR;
        // (a window lies in a polished floor as deep under it as it is high above it)
        let on = (-((far - 0.46) / 0.26).powi(2)).exp() + 0.55 * (-((far - 0.97) / 0.10).powi(2)).exp();
        c + warm * 0.30 * on * (-(q.x / (0.70 + 0.9 * far)).powi(2)).exp()
    });
    // walls, a skirting, the end of it
    let wall = Vec3::new(0.40, 0.52, 0.60);
    for s in [-1.0f32, 1.0] {
        let k = m.mark();
        let side = |u: f32, v: f32| Vec3::new(s * half, v * 13.0, -(9.0 + (FAR - 9.0) * u));
        m.add_patch(12, 4, |u, v| if s < 0.0 { side(1.0 - u, v) } else { side(u, v) }, Transform::IDENTITY, Color::WHITE);
        m.paint_since(k, |q, _, _| by_night(wall) * (0.55 + 0.75 * (-q.z / FAR).powi(3)));
        strut(&mut m, Vec3::new(s * (half - 0.1), 0.35, -9.0), Vec3::new(s * (half - 0.1), 0.35, -FAR), 0.32, Color::linear_rgb(0.030, 0.034, 0.052));
    }
    m.add_box(Vec3::new(half * 2.0, 15.0, 0.2), at(Vec3::new(0.0, 7.5, -FAR - 0.6)), {
        let w = by_night(wall) * 1.10;
        Color::linear_rgb(w.x, w.y, w.z)
    });
    // its frame, seen from this side
    let cream = by_night(v3(p.lit(0xF5ECDA)));
    let cream = Color::linear_rgb(cream.x, cream.y, cream.z);
    let (w, h) = (front::WIDE * METRE, front::TALL * METRE);
    for s in [-1.0, 1.0] {
        m.add_box(Vec3::new(0.85, h + 0.5, 0.5), at(Vec3::new(s * (w * 0.5 + 0.42), h * 0.5 + 0.2, -FAR - 0.1)), cream);
    }
    m.add_box(Vec3::new(w + 2.4, 0.95, 0.6), at(Vec3::new(0.0, h + 0.45, -FAR - 0.1)), cream);
    // a mat on this side as well, and somebody's boots, and somebody's umbrella
    let k = m.mark();
    m.add_extrude(&card(4.4, 2.6, 0.3), 0.10, 0.02, put(0.0, 0.05, -FAR + 2.2, turn_x(-90.0)), Color::linear_rgb(0.050, 0.040, 0.042));
    for x in [-3.7, -3.0] {
        m.add_tube(&[Vec3::new(x, 0.0, -FAR + 1.0), Vec3::new(x, 1.5, -FAR + 1.0)], &[0.30, 0.34], 12, Transform::IDENTITY, Color::linear_rgb(0.018, 0.050, 0.066));
        m.add_ball(Vec3::new(0.30, 0.26, 0.58), 10, 6, at(Vec3::new(x, 0.24, -FAR + 1.35)), Color::linear_rgb(0.018, 0.050, 0.066));
    }
    m.add_tube(&[Vec3::new(3.9, 0.0, -FAR + 0.9), Vec3::new(4.2, 3.6, -FAR + 0.3)], &[0.05, 0.22], 8, Transform::IDENTITY, Color::linear_rgb(0.075, 0.030, 0.070));
    m.paint_since(k, |q, _, c| c * (0.8 + 0.4 * (q.y / 1.5).clamp(0.0, 1.0)));
    // (everything so far is said in the hall's own way of going)
    let hall = m;
    let mut m = MeshData::new();
    m.append(&hall, way);

    // and the door
    let hinge = hung() * at(front::HINGE);
    let mut leaf = front::leaf(&p);
    let ring = front::WINDOW;
    leaf.paint_since(0, |q, n, c| {
        // the window lights its own brass, and as much of the door as is near it
        let off = Vec2::new(q.x - ring.x, q.y - ring.y).length();
        let lit = (1.0 - (off - front::PANE) / 0.34).clamp(0.0, 1.0).powi(2);
        // (and a raincoat is that colour so that one finds it in the dark)
        let coat = Vec2::new(q.x - 0.33, q.y - 1.18).length() < 0.24 && q.z < -0.05 && c.x > c.z * 2.0;
        by_night(c) * (0.72 + 0.28 * n.y) * if coat { 3.4 } else { 1.0 } + c * warm * lit * 0.26
    });
    m.append(&leaf, hinge);
    let mut pane = front::pane(&p, true);
    pane.paint_since(0, |_, _, c| c * 1.25);
    m.append(&pane, hinge);
    // what comes in round the flap, for it does not shut as tight as it did
    let gap = |m: &mut MeshData, wide: f32, high: f32, c: Color| {
        let mid = Vec3::new(front::FLAP.x, front::FLAP.y - 0.15, -front::FLAP.z + 0.010);
        let q = [(-0.5, -0.5), (-0.5, 0.5), (0.5, 0.5), (0.5, -0.5)].map(|(x, y)| hinge.transform_point(mid + Vec3::new(x * wide, y * high, 0.0)));
        m.add_quad(q, c);
    };
    gap(&mut m, 0.475, 0.345, Color::linear_rgb(1.35, 0.78, 0.28));
    m
}

/// The light it lets in when it swings: on the floor before the door, one unit long.
pub fn spill() -> MeshData {
    let mut m = MeshData::new();
    let half = 1.15;
    m.add_patch(4, 5, |u, v| Vec3::new((u * 2.0 - 1.0) * half * (1.0 + 0.45 * v), 0.0, v), Transform::IDENTITY, Color::linear_rgb(0.95, 0.52, 0.18));
    m.paint_since(0, |p, _, c| c * (1.0 - 0.72 * p.z));
    m
}
/// ...and where that begins, and which way it goes.
pub fn spill_lies() -> Transform {
    hall_way() * at(Vec3::new(0.0, 0.03, -FAR + 0.3))
}

/// Somebody going past out there: a hat and two shoulders, one across, before the round window.
pub fn passer() -> MeshData {
    let mut m = MeshData::new();
    let dark = Color::linear_rgb(0.10, 0.045, 0.030);
    m.add_extrude(&circle(18, 0.5, 0.5), 0.0004, 0.0, Transform::IDENTITY, dark);
    m
}
/// ...`along` the window, -1 to 1. There is less of him at either side.
pub fn passer_is(along: f32) -> Transform {
    let (x, r) = (along.clamp(-0.98, 0.98), front::PANE);
    let half = (1.0 - x * x).sqrt();
    let wide = (r * 0.95).min(r * (1.0 - x.abs()) * 1.9);
    hung() * at(front::HINGE) * at(front::WINDOW + Vec3::new(x * r, 0.0, -0.0585)) * at(Vec3::new(-x.signum() * wide * 0.12, -r * 0.16 * half, 0.0)).with_scale(Vec3::new(wide, r * 1.62 * half, 1.0))
}

/// The flap by itself, from where it hangs.
pub fn flap() -> MeshData {
    let mut m = front::flap(&paints());
    m.paint_since(0, |_, _, c| by_night(c) * 1.3);
    m
}

/// The frame round the way out of the kitchen.
pub fn doorframe(m: &mut MeshData) {
    let c = Color::srgb(0.90, 0.85, 0.72);
    for (x, s) in [(DOORWAY.0, -1.0), (DOORWAY.1, 1.0)] {
        m.add_pillow(Vec3::new(0.17, 6.2, 0.13), 8.0, 2, at(Vec3::new(x + s * 0.13, 1.0, WALL + 0.06)), c);
        m.add_box(Vec3::new(0.10, 12.4, 0.5), at(Vec3::new(x - s * 0.05, 1.0, WALL - 0.20)), tone(c, 0.72));
    }
}
