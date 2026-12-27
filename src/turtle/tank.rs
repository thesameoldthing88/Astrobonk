//! THE TANK, and the kitchen it stands in: a long way from any moon, about three in the morning.
//!
//! Measured in his own units (`body.rs`). The glass he comes up to is at z = [`GLASS`], and the
//! camera is just the other side of it, propped against something. The gravel is y = 0. It is
//! never seen bigger than a postcard, through snow, so everything here is one shape and one
//! colour, and there is not much of it.

use crate::content::characters::TURTLE_SKIN;
use crate::meshkit::{at, tone, MeshData};
use crate::scenery::kit::{put, turn_x, turn_y, turn_z, wobble, Dice};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

pub const GLASS: f32 = 1.30;
/// Half as wide as it is, how deep, how high.
const HALF: f32 = 2.05;
const BACK: f32 = -2.70;
const HIGH: f32 = 2.55;
/// The counter under it.
const COUNTER: f32 = -0.42;
/// The moon in the window. He knows where it is.
pub const MOON: Vec3 = Vec3::new(-2.42, 2.02, -4.6);
/// The lamp's bulb.
pub const LAMP: Vec3 = Vec3::new(2.62, 2.12, -3.75);

const CREAM: Color = Color::srgb(0.96, 0.90, 0.74);
const INK: Color = Color::srgb(0.13, 0.13, 0.24);

/// What is painted, and what is its own light.
#[derive(Default)]
pub struct Set {
    pub paint: MeshData,
    pub glow: MeshData,
}

pub fn kitchen() -> Set {
    let mut s = Set::default();
    room(&mut s);
    window(&mut s);
    glasswork(&mut s.paint);
    gravel(&mut s.paint);
    s.paint.append(&castle(), put(-1.22, -0.03, -1.55, turn_y(14.0)));
    s.paint.append(&palm(), put(1.36, -0.03, -1.45, turn_y(-20.0)));
    s.paint.append(&strawberry(), put(-1.22, 0.15, 0.42, turn_z(-68.0) * turn_y(20.0)));
    postcard(&mut s, put(0.42, 1.28, BACK + 0.05, turn_z(-4.0)));
    lamp(&mut s);
    radio(&mut s, put(2.30, COUNTER, -3.20, turn_y(-20.0)));
    s
}

/// The same glass box where one can walk up to it, with nobody in it: his rock stands against the
/// wall, and that is how he got out. (`garden::look`. His strawberry he has taken with him.)
pub fn at_home() -> Set {
    let mut s = Set::default();
    glasswork(&mut s.paint);
    gravel(&mut s.paint);
    s.paint.append(&castle(), put(-1.22, -0.03, -1.55, turn_y(14.0)));
    s.paint.append(&palm(), put(1.36, -0.03, -1.45, turn_y(-20.0)));
    // (the side that is nearest to the window, and to the way out)
    let stone = [Color::srgb(0.62, 0.60, 0.72), Color::srgb(0.70, 0.68, 0.80)];
    for (i, (p, r)) in [(Vec3::new(1.48, 0.34, 0.25), Vec3::new(0.62, 0.52, 0.66)), (Vec3::new(1.66, 1.14, 0.10), Vec3::new(0.44, 0.40, 0.48)), (Vec3::new(1.74, 1.78, 0.18), Vec3::new(0.31, 0.27, 0.34))].into_iter().enumerate() {
        let k = s.paint.mark();
        s.paint.add_ellipsoid(r, 3, at(p), stone[i % 2]);
        s.paint.deform_since(k, |q| q + (q - p) * 0.09 * wobble(q * 2.3 + Vec3::splat(i as f32 * 3.0)));
    }
    s.paint.append(&postcard_only(), put(0.42, 1.28, BACK + 0.05, turn_z(-4.0)));
    s
}

fn postcard_only() -> MeshData {
    let mut s = Set::default();
    postcard(&mut s, Transform::IDENTITY);
    s.paint
}

fn room(s: &mut Set) {
    let m = &mut s.paint;
    // the wall, and a skirting of tiles behind the counter
    m.add_box(Vec3::new(16.0, 9.0, 0.1), at(Vec3::new(0.0, 3.0, -4.75)), Color::srgb(0.30, 0.42, 0.55));
    for i in -7i32..=7 {
        for j in 0..2 {
            let c = if (i + j) % 2 == 0 { Color::srgb(0.52, 0.68, 0.70) } else { Color::srgb(0.44, 0.60, 0.66) };
            m.add_pillow(Vec3::new(0.40, 0.40, 0.05), 7.0, 2, at(Vec3::new(i as f32 * 0.84, COUNTER + 0.45 + j as f32 * 0.84, -4.68)), c);
        }
    }
    // the counter: a plank with a round front edge
    m.add_box(Vec3::new(16.0, 0.3, 7.2), at(Vec3::new(0.0, COUNTER - 0.17, -1.4)), Color::srgb(0.70, 0.46, 0.30));
    m.add_tube(&[Vec3::new(-8.0, COUNTER - 0.17, 2.2), Vec3::new(8.0, COUNTER - 0.17, 2.2)], &[0.15, 0.15], 10, Transform::IDENTITY, Color::srgb(0.62, 0.39, 0.25));
    // somebody's mug
    let mug = put(-2.75, COUNTER, -2.9, turn_y(30.0));
    m.add_lathe(&[(0.0, 0.0), (0.27, 0.0), (0.31, 0.05), (0.31, 0.62), (0.27, 0.62), (0.26, 0.50), (0.0, 0.50)], 20, mug, Color::srgb(1.0, 0.56, 0.72));
    m.add_torus(0.17, 0.045, 18, 8, mug * put(-0.34, 0.32, 0.0, turn_x(90.0)), Color::srgb(1.0, 0.56, 0.72));
}

/// Four panes of night with the moon in one of them. The moon has a face, if you have been
/// there; and there is a light on it that was not there last month.
fn window(s: &mut Set) {
    let (mid, half) = (Vec3::new(-1.98, 1.98, -4.62), Vec2::new(1.16, 1.10));
    let m = &mut s.paint;
    for (p, size) in [
        (Vec3::new(0.0, half.y, 0.0), Vec2::new(half.x + 0.12, 0.09)),
        (Vec3::new(0.0, -half.y, 0.06), Vec2::new(half.x + 0.24, 0.11)),
        (Vec3::new(-half.x, 0.0, 0.0), Vec2::new(0.09, half.y)),
        (Vec3::new(half.x, 0.0, 0.0), Vec2::new(0.09, half.y)),
        (Vec3::X * 0.10, Vec2::new(0.045, half.y)),
        (Vec3::Y * -0.42, Vec2::new(half.x, 0.045)),
    ] {
        m.add_pillow(size.extend(0.09), 6.0, 2, at(mid + p), CREAM);
    }
    let g = &mut s.glow;
    let k = g.mark();
    g.add_quad(
        [Vec3::new(-half.x, -half.y, -0.02), Vec3::new(half.x, -half.y, -0.02), Vec3::new(half.x, half.y, -0.02), Vec3::new(-half.x, half.y, -0.02)].map(|p| mid + p),
        Color::WHITE,
    );
    g.paint_since(k, |p, _, _| Vec3::new(0.012, 0.030, 0.105).lerp(Vec3::new(0.030, 0.105, 0.200), ((mid.y + half.y - p.y) / (2.0 * half.y)).clamp(0.0, 1.0)));
    let mut d = Dice::new(11);
    for i in 0..26 {
        let p = mid + Vec3::new(d.range(-0.96, 0.96) * half.x, d.range(-0.94, 0.94) * half.y, 0.0);
        if p.truncate().distance(MOON.truncate()) > 0.52 {
            let r = if i % 6 == 0 { 0.034 } else { d.range(0.012, 0.022) };
            g.add_ball(Vec3::splat(r), 6, 4, at(p), Color::linear_rgb(0.85, 0.95, 1.1));
        }
    }
    g.add_cylinder(0.36, 0.01, 28, at(MOON).with_rotation(turn_x(90.0)), Color::linear_rgb(0.86, 0.86, 1.02));
    let grey = Color::linear_rgb(0.50, 0.50, 0.72);
    for (x, y, r) in [(-0.13, 0.08, 0.072), (0.12, 0.06, 0.066), (0.21, -0.16, 0.030), (-0.24, -0.11, 0.028), (0.02, 0.26, 0.032)] {
        g.add_cylinder(r, 0.02, 14, at(MOON + Vec3::new(x, y, 0.0)).with_rotation(turn_x(90.0)), grey);
    }
    let smile: Vec<Vec3> = (0..=8).map(|i| (-52.0 + 13.0 * i as f32).to_radians()).map(|a| MOON + Vec3::new(a.sin() * 0.19, -0.02 - a.cos() * 0.15, 0.012)).collect();
    g.add_tube(&smile, &[0.010, 0.016, 0.020, 0.021, 0.021, 0.021, 0.020, 0.016, 0.010], 5, Transform::IDENTITY, grey);
}

/// Black plastic top and bottom, a line of silicone up each corner.
fn glasswork(m: &mut MeshData) {
    let (w, d, mid) = (HALF, (GLASS - BACK) * 0.5, (GLASS + BACK) * 0.5);
    for (y, h) in [(-0.33f32, 0.10f32), (HIGH, 0.085)] {
        for z in [GLASS, BACK] {
            m.add_pillow(Vec3::new(w + 0.07, h, 0.07), 8.0, 2, at(Vec3::new(0.0, y, z)), INK);
        }
        for x in [-w, w] {
            m.add_pillow(Vec3::new(0.07, h, d + 0.07), 8.0, 2, at(Vec3::new(x, y, mid)), INK);
        }
    }
    for x in [-w, w] {
        for z in [GLASS, BACK] {
            m.add_tube(&[Vec3::new(x, -0.3, z), Vec3::new(x, HIGH, z)], &[0.022, 0.022], 6, Transform::IDENTITY, Color::srgb(0.66, 0.80, 0.86));
        }
    }
}

fn gravel(m: &mut MeshData) {
    let sand = [Color::srgb(0.93, 0.83, 0.62), Color::srgb(0.86, 0.72, 0.52), Color::srgb(0.98, 0.92, 0.78)];
    let lumps = |x: f32, z: f32| 0.030 * (x * 2.1 + 0.4).sin() * (z * 1.7).cos() + 0.018 * (x * 5.3 + z * 3.1).sin();
    m.add_patch(26, 24, |u, v| {
        let (x, z) = ((u * 2.0 - 1.0) * (HALF - 0.02), GLASS - 0.02 + (BACK - GLASS) * v);
        Vec3::new(x, lumps(x, z) - 0.02, z)
    }, Transform::IDENTITY, sand[0]);
    // the cut edge of it, against the glass
    m.add_box(Vec3::new(HALF * 2.0 - 0.04, 0.34, 0.03), at(Vec3::new(0.0, -0.18, GLASS - 0.03)), tone(sand[1], 0.92));
    let mut d = Dice::new(5);
    for i in 0..230 {
        // most of them where the camera can see them, some in the cut edge
        let edge = i < 70;
        let r = d.range(0.030, 0.062) * if i % 23 == 0 { 1.7 } else { 1.0 };
        let (x, z) = (d.range(-HALF + 0.08, HALF - 0.08), if edge { GLASS - 0.03 } else { GLASS - 0.08 - 3.8 * d.unit().powf(1.6) });
        let y = if edge { d.range(-0.30, -0.02) } else { lumps(x, z) };
        // a bag of aquarium gravel always has some colours in it
        let c = match d.range(0.0, 1.0) {
            u if u < 0.06 => Color::srgb(0.42, 0.86, 0.76),
            u if u < 0.11 => Color::srgb(0.46, 0.76, 0.98),
            u if u < 0.15 => Color::srgb(1.0, 0.62, 0.78),
            u => sand[(u * 97.0) as usize % 3],
        };
        m.add_ball(Vec3::new(r, r * 0.72, r), 8, 5, put(x, y, z, turn_y(d.range(0.0, 360.0))), c);
    }
}

/// The castle every tank has. One of its towers has been leant on.
fn castle() -> MeshData {
    let mut m = MeshData::new();
    let (stone, roof) = (Color::srgb(0.74, 0.62, 0.92), Color::srgb(0.98, 0.60, 0.76));
    let k = m.mark();
    let tower = |m: &mut MeshData, tf: Transform, r: f32, h: f32| {
        m.add_lathe(&[(0.0, 0.0), (r * 1.18, 0.0), (r * 1.12, 0.08), (r, 0.16), (r, h), (r * 1.24, h + 0.07), (r * 1.24, h + 0.17), (r * 0.9, h + 0.17), (r * 0.9, h + 0.10), (0.0, h + 0.10)], 22, tf, stone);
        for i in 0..6 {
            let a = i as f32 / 6.0 * TAU;
            m.add_pillow(Vec3::new(r * 0.26, 0.075, r * 0.15), 6.0, 2, tf * at(Vec3::new(a.sin() * r * 1.08, h + 0.22, a.cos() * r * 1.08)).with_rotation(Quat::from_rotation_y(a)), stone);
        }
    };
    m.add_pillow(Vec3::new(0.52, 0.40, 0.24), 8.0, 4, at(Vec3::new(0.0, 0.36, 0.0)), stone);
    for i in -2..=2 {
        m.add_pillow(Vec3::new(0.072, 0.075, 0.20), 6.0, 2, at(Vec3::new(i as f32 * 0.21, 0.80, 0.02)), stone);
    }
    tower(&mut m, put(-0.50, 0.0, 0.04, Quat::IDENTITY), 0.27, 1.06);
    tower(&mut m, put(0.54, 0.0, 0.02, turn_z(-9.0)), 0.23, 0.78);
    m.paint_since(k, |p, n, c| {
        // courses of stone, and green where the water line used to be
        let course = (p.y * 7.0).fract() < 0.10 && n.y.abs() < 0.5;
        let moss = wobble(p * 9.0) > 0.35 && p.y < 0.42;
        let c = if moss { Vec3::new(0.16, 0.42, 0.20) } else { c };
        if course { c * 0.66 } else { c }
    });
    m.add_cone(0.33, 0.46, 20, at(Vec3::new(-0.50, 1.44, 0.04)), roof);
    // the way in, too small for him
    let door: Vec<Vec2> = [(-0.17, 0.0), (0.17, 0.0), (0.17, 0.26)].into_iter().map(Vec2::from).chain((0..=8).map(|i| i as f32 / 8.0 * PI).map(|a| Vec2::new(a.cos() * 0.17, 0.26 + a.sin() * 0.17))).chain([Vec2::new(-0.17, 0.26)]).collect();
    m.add_extrude(&door, 0.06, 0.01, at(Vec3::new(0.0, 0.02, 0.225)), Color::srgb(0.12, 0.10, 0.24));
    for (x, y) in [(-0.50, 0.72), (-0.50, 1.02)] {
        m.add_pillow(Vec3::new(0.055, 0.085, 0.04), 3.0, 2, at(Vec3::new(x, y, 0.30)), Color::srgb(0.12, 0.10, 0.24));
    }
    m
}

/// Plastic. It has never fooled anybody.
fn palm() -> MeshData {
    let mut m = MeshData::new();
    let trunk = |t: f32| Vec3::new(-0.30 * t * t, 1.62 * t, 0.05 * (t * 3.0).sin());
    let n = 18;
    let path: Vec<Vec3> = (0..=n).map(|i| trunk(i as f32 / n as f32)).collect();
    let fat: Vec<f32> = (0..=n).map(|i| (0.135 - 0.05 * i as f32 / n as f32) * if i % 2 == 0 { 1.0 } else { 0.80 }).collect();
    m.add_tube(&path, &fat, 12, Transform::IDENTITY, Color::srgb(0.80, 0.56, 0.34));
    m.add_lathe(&[(0.0, -0.02), (0.34, -0.02), (0.30, 0.06), (0.16, 0.10), (0.0, 0.10)], 18, Transform::IDENTITY, Color::srgb(0.80, 0.56, 0.34));
    let top = trunk(1.0);
    let greens = [Color::srgb(0.22, 0.78, 0.46), Color::srgb(0.16, 0.66, 0.44), Color::srgb(0.34, 0.86, 0.50)];
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU + 0.3;
        let (long, droop) = (0.86 + 0.10 * ((i * 7) as f32).sin(), 0.62 + 0.12 * ((i * 5) as f32).cos());
        let tf = at(top).with_rotation(Quat::from_rotation_y(a));
        // a leaf: arched, folded along its rib, cut like a comb
        m.add_sheet((14, 4), tf, greens[i % 3], tone(greens[i % 3], 0.70), |u, v| {
            let s = v * 2.0 - 1.0;
            let comb = if (u * 7.0).fract() > 0.5 { 1.0 } else { 0.62 };
            let wide = 0.20 * (u * PI).sin().max(0.0).powf(0.6) * comb + 0.012;
            Vec3::new(s * wide, 0.30 * (u * 2.2).sin() - droop * u * u - s.abs() * wide * 0.55, u * long)
        });
    }
    for a in [0.4f32, 2.4, 4.6] {
        m.add_ball(Vec3::splat(0.095), 12, 8, at(top + Vec3::new(a.sin() * 0.12, -0.09, a.cos() * 0.12)), Color::srgb(0.50, 0.32, 0.22));
    }
    m
}

/// He is saving it.
pub fn strawberry() -> MeshData {
    let mut m = MeshData::new();
    let k = m.mark();
    m.add_lathe(&[(0.0, -0.20), (0.055, -0.185), (0.13, -0.08), (0.165, 0.03), (0.15, 0.10), (0.09, 0.14), (0.0, 0.14)], 18, Transform::IDENTITY, Color::srgb(0.96, 0.24, 0.42));
    m.paint_since(k, |p, _, c| {
        // (seeds would be smaller than the mesh: it is darker to the tip, and that will do)
        c * (0.62 + 0.38 * ((p.y + 0.2) / 0.24).clamp(0.0, 1.0))
    });
    for i in 0..15 {
        let (a, y) = (i as f32 * 2.399, -0.13 + 0.215 * i as f32 / 15.0);
        let r = 0.168 * (1.0 - ((0.035 - y) / 0.245).max(0.0).powi(2) * 0.9).sqrt();
        m.add_ball(Vec3::new(0.012, 0.018, 0.012), 6, 4, at(Vec3::new(a.cos() * r, y, a.sin() * r)), Color::srgb(1.0, 0.90, 0.58));
    }
    for i in 0..6 {
        let q = Quat::from_rotation_y(i as f32 / 6.0 * TAU);
        m.add_ball(Vec3::new(0.034, 0.012, 0.075), 8, 5, at(Vec3::new(0.0, 0.142, 0.0) + q * Vec3::Z * 0.065).with_rotation(q * turn_x(16.0)), Color::srgb(0.30, 0.74, 0.36));
    }
    m
}

/// Taped to the outside of the back glass, picture side in: somebody in a round white helmet.
fn postcard(s: &mut Set, tf: Transform) {
    let m = &mut s.paint;
    m.add_box(Vec3::new(0.86, 1.02, 0.02), tf, CREAM);
    m.add_box(Vec3::new(0.70, 0.70, 0.02), tf * at(Vec3::new(0.0, 0.08, 0.012)), Color::srgb(0.36, 0.80, 1.0));
    let him = tf * at(Vec3::new(0.0, 0.02, 0.03));
    let flat = |m: &mut MeshData, x: f32, y: f32, r: Vec2, z: f32, c: Color| m.add_squircle(r.extend(0.012), 2.4, 2, him * at(Vec3::new(x, y, z)), c);
    flat(m, 0.0, -0.17, Vec2::new(0.17, 0.13), 0.0, Color::srgb(0.98, 0.97, 0.94));
    flat(m, 0.0, 0.10, Vec2::new(0.225, 0.215), 0.012, Color::srgb(0.98, 0.97, 0.94));
    flat(m, 0.0, 0.09, Vec2::new(0.165, 0.125), 0.024, INK);
    for x in [-0.06, 0.06] {
        flat(m, x, 0.095, Vec2::new(0.026, 0.044), 0.036, Color::srgb(0.96, 0.99, 1.0));
    }
    // the turtle at his feet, who has seen this picture before
    flat(m, 0.24, -0.225, Vec2::new(0.085, 0.060), 0.014, Color::srgb(0.24, 0.52, 0.26));
    flat(m, 0.335, -0.215, Vec2::new(0.036, 0.034), 0.018, TURTLE_SKIN);
    for x in [-0.36f32, 0.36] {
        m.add_box(Vec3::new(0.26, 0.10, 0.02), tf * put(x, 0.50, 0.02, turn_z(if x < 0.0 { 40.0 } else { -40.0 })), Color::srgb(0.98, 0.84, 0.42));
    }
}

/// The one light anybody left on, leaning over from behind.
fn lamp(s: &mut Set) {
    let c = Color::srgb(0.98, 0.72, 0.24);
    let tf = at(LAMP).with_rotation(Quat::from_rotation_z(-0.50) * Quat::from_rotation_x(-0.30));
    s.paint.add_lathe(&[(0.52, -0.24), (0.50, -0.17), (0.29, 0.19), (0.16, 0.31), (0.0, 0.34)], 24, tf, c);
    // (seen from below, the inside of the shade is the brightest thing in the kitchen)
    s.glow.add_lathe(&[(0.0, 0.10), (0.26, 0.06), (0.48, -0.20)], 24, tf, Color::linear_rgb(1.9, 1.25, 0.45));
    s.glow.add_ball(Vec3::splat(0.15), 14, 10, tf * at(Vec3::new(0.0, -0.10, 0.0)), Color::linear_rgb(3.2, 2.7, 1.6));
    let arm = [tf.transform_point(Vec3::new(0.0, 0.30, 0.0)), LAMP + Vec3::new(0.95, 0.35, -0.2), Vec3::new(3.1, COUNTER, -3.9)];
    s.paint.add_tube(&arm, &[0.05, 0.05, 0.05], 8, Transform::IDENTITY, INK);
}

/// It is on, very low.
fn radio(s: &mut Set, tf: Transform) {
    let m = &mut s.paint;
    m.add_pillow(Vec3::new(0.70, 0.44, 0.26), 6.0, 4, tf * at(Vec3::Y * 0.45), Color::srgb(0.34, 0.80, 0.70));
    m.add_pillow(Vec3::new(0.30, 0.30, 0.03), 4.0, 3, tf * at(Vec3::new(-0.30, 0.45, 0.25)), INK);
    m.add_tube(&[Vec3::new(0.55, 0.85, -0.1), Vec3::new(0.95, 1.70, -0.1)], &[0.022, 0.014], 6, tf, Color::srgb(0.80, 0.84, 0.90));
    s.glow.add_pillow(Vec3::new(0.24, 0.10, 0.02), 5.0, 2, tf * at(Vec3::new(0.32, 0.58, 0.26)), Color::linear_rgb(1.5, 0.95, 0.32));
}
