//! The Moon's furniture. Lonely, and funny until the sun goes down: everything here belonged
//! to somebody who meant to come back for it.

use super::kit::*;
use crate::meshkit::{at, MeshData};
use bevy::prelude::*;
use std::f32::consts::TAU;

const HULL: u32 = 0xF1EEE6;
const HULL_DIM: u32 = 0xC4C5D6;
const GOLD: u32 = 0xEFC04A;
const GOLD_DEEP: u32 = 0xB9862C;
const CHAR: u32 = 0x3B3648;
const STEEL: u32 = 0x9FA3BC;
const SEAM: u32 = 0x6E7090;
const CREAM: u32 = 0xF7ECD2;
const BUTTER: u32 = 0xF3CC5E;
const GLASS: u32 = 0x24325E;
const SHINE: u32 = 0xA9DBF0;
const BLUE: u32 = 0x3B6FD4;
const STONE: u32 = 0xA9A8C8;
const STONE_PALE: u32 = 0xC9C8DE;
const STONE_DEEP: u32 = 0x77769E;

/// The capsule's outline: radius at a height on its own axis.
fn hull_r(y: f32) -> f32 {
    2.02 - (y - 0.5) * 0.60
}

/// Where a part of it is, now that it has come down on its shoulder.
fn on_its_shoulder(q: Vec3) -> Vec3 {
    turn_z(-21.0) * turn_x(-9.0) * q + Vec3::new(0.35, 0.36, 0.0)
}
/// A place on the hull, so many degrees round it from its front and so high up it, for whoever ties
/// something to it (`camp`).
pub fn on_the_hull(deg: f32, y: f32) -> Vec3 {
    let a = deg.to_radians();
    on_its_shoulder(Vec3::new(a.sin() * hull_r(y), y, a.cos() * hull_r(y)))
}

/// Milo's capsule as it came down: nose askew, one side torn open with the cabin light still
/// on, gold foil round the skirt, and one lamp on a bent mast that has never stopped asking.
/// `old` is one that came down long ago: no light in it, and the dust has moved in.
pub fn capsule(p: &Paints, old: bool) -> MeshData {
    let mut m = MeshData::new();
    let (hull, dim, seam) = if old { (p.lit(0xB7B5C6), p.lit(0x8D8BA6), p.lit(0x5C5B7C)) } else { (p.lit(HULL), p.lit(HULL_DIM), p.lit(SEAM)) };
    let gold = if old { (p.lit(0xA98F5E), p.lit(0x7D6A52)) } else { (p.lit(GOLD), p.lit(GOLD_DEEP)) };
    let steel = p.lit(STEEL);
    let ident = Transform::IDENTITY;
    let k_all = m.mark();

    // the heat shield, scorched
    let k = m.mark();
    m.add_lathe(&[(0.0, -0.46), (0.9, -0.42), (1.65, -0.22), (2.08, 0.04), (2.12, 0.18), (2.0, 0.28), (0.0, 0.28)], 28, ident, p.lit(CHAR));
    let ash = v3(p.lit(0x5F5668));
    m.paint_faces_since(k, |c, _, col| if wobble(c * 3.1) > 0.35 { ash } else { col });
    // foil round the skirt, crushed
    let k = m.mark();
    m.add_lathe(&[(1.96, 0.24), (2.13, 0.32), (2.14, 0.46), (2.10, 0.58), (1.96, 0.66), (1.72, 0.68)], 34, ident, gold.0);
    m.deform_since(k, |p| {
        let a = p.z.atan2(p.x);
        let c = 1.0 + 0.018 * (a * 17.0).sin() + 0.014 * (a * 29.0 + p.y * 9.0).sin();
        Vec3::new(p.x * c, p.y, p.z * c)
    });
    let deep = v3(gold.1);
    m.paint_faces_since(k, |c, _, col| if (c.z.atan2(c.x) * 17.0 + c.y * 14.0).sin() > 0.45 { deep } else { col });

    // the cabin, seen through the tear: a lit wall, a seat, a panel of little lamps
    let gap = (62f32.to_radians(), 0.62f32); // where round the hull it tore, and half as wide
    let inside = |a: f32, y: f32, r: f32| Vec3::new(a.sin() * r, y, a.cos() * r);
    m.add_lathe(&[(0.0, 0.62), (1.70, 0.62), (0.78, 2.30), (0.0, 2.30)], 24, ident, p.lit(0x2B2540));
    if !old {
        // (a warm wall behind the tear, brightest in the middle of it)
        let (hot, warm) = (v3(p.glow(0xFFE2A0, Glow::Steady)), v3(p.glow(0xE09A4A, Glow::Steady)));
        let mid = inside(gap.0, 1.3, 1.35);
        let k = m.mark();
        m.add_sheet((8, 5), ident, p.glow(0xFFD890, Glow::Steady), p.lit(CHAR), |u, v| inside(gap.0 - gap.1 + u * gap.1 * 2.0, 0.66 + v * 1.45, (1.75 - v * 0.80) * 1.0));
        m.paint_since(k, |p, _, c| if c.x < 0.05 { c } else { hot.lerp(warm, (p.distance(mid) / 0.9).clamp(0.0, 1.0)) });
    }
    let seat = inside(gap.0, 0.98, 1.52);
    m.add_pillow(Vec3::new(0.30, 0.50, 0.12), 4.0, 4, Transform::from_translation(seat).with_rotation(Quat::from_rotation_y(gap.0) * turn_x(-14.0)), p.lit(0x4C5B9E));
    m.add_pillow(Vec3::new(0.19, 0.15, 0.13), 3.0, 4, Transform::from_translation(seat + Vec3::Y * 0.55).with_rotation(Quat::from_rotation_y(gap.0)), p.lit(0x4C5B9E));

    // the hull: one skin with a ragged mouth in it
    let torn = |v: f32| 0.13 * (v * 21.0).sin() + 0.10 * (v * 37.0 + 1.0).sin() - 0.55 * (2.0 * v - 0.9).powi(2);
    let (y0, y1) = (0.60, 2.42);
    let edge = |v: f32, side: f32| gap.0 + side * (gap.1 + torn(v + side * 0.13)).max(0.05);
    let skin = |u: f32, v: f32| {
        let y = y0 + (y1 - y0) * v;
        let (a, b) = (edge(v, 1.0), edge(v, -1.0) + TAU);
        inside(a + (b - a) * u, y, hull_r(y))
    };
    m.add_sheet((36, 12), ident, dim, hull, |u, v| skin(u, v));
    for side in [0.0, 1.0] {
        let path: Vec<Vec3> = (0..=16).map(|i| skin(side, i as f32 / 16.0) * Vec3::new(1.01, 1.0, 1.01)).collect();
        m.add_tube(&path, &[0.045; 17], 5, ident, if old { dim } else { p.lit(0xFFFDF6) });
    }
    // shards peeled back from the mouth
    for (v, side, len) in [(0.30, 1.0, 0.62), (0.62, 1.0, 0.5), (0.45, -1.0, 0.66), (0.78, -1.0, 0.42)] {
        let y = y0 + (y1 - y0) * v;
        let a = edge(v, side);
        let out = Vec3::new(a.sin(), 0.25, a.cos());
        let along = Vec3::new(a.cos(), 0.0, -a.sin()) * -side;
        m.add_sheet((3, 1), ident, dim, hull, |s, t| {
            let root = inside(a, y + (t - 0.5) * 0.42 * (1.0 - s), hull_r(y) + 0.01);
            root + (along * (s * 0.55) + out * (s * s * 0.95)) * len
        });
    }
    // plating: ribs, a band of blue, a ring at the waist
    let ring = |m: &mut MeshData, y: f32, t: f32, c: Color| {
        let path: Vec<Vec3> = (0..=40).map(|i| edge_free(i as f32 / 40.0, gap.0 + gap.1 + 0.10, gap.0 - gap.1 - 0.10 + TAU)).map(|a| inside(a, y, hull_r(y) + 0.01)).collect();
        m.add_tube(&path, &[t; 41], 5, ident, c);
    };
    ring(&mut m, 1.02, 0.028, seam);
    ring(&mut m, 1.86, 0.028, seam);
    ring(&mut m, 2.12, 0.075, if old { p.lit(0x6C7698) } else { p.lit(BLUE) });
    for i in 0..9 {
        let a = gap.0 + gap.1 + 0.34 + i as f32 * 0.56;
        if a < gap.0 - gap.1 + TAU - 0.2 {
            strut(&mut m, inside(a, 1.03, hull_r(1.03) + 0.008), inside(a, 1.85, hull_r(1.85) + 0.008), 0.024, seam);
        }
    }

    // on the hull's face: a pose at an angle round it and a height up it, leaning with the wall
    let on = |deg: f32, y: f32, lift: f32| {
        let a = deg.to_radians();
        Transform::from_translation(inside(a, y, hull_r(y) + lift)).with_rotation(Quat::from_rotation_y(a) * turn_x(-31.0))
    };
    // two portholes, and the turtle between them
    for deg in [-62.0, 8.0] {
        let tf = on(deg, 1.44, 0.02);
        let k = m.mark();
        m.add_lathe(&[(0.24, 0.0), (0.36, 0.02), (0.37, 0.08), (0.30, 0.10), (0.25, 0.05)], 18, Transform::from_rotation(turn_x(90.0)), gold.0);
        m.add_lathe(&[(0.27, 0.0), (0.27, 0.05), (0.0, 0.07)], 16, Transform::from_rotation(turn_x(90.0)), p.lit(GLASS));
        if !old {
            m.add_extrude(&[Vec2::new(-0.15, 0.02), Vec2::new(-0.09, -0.02), Vec2::new(0.06, 0.16), Vec2::new(0.0, 0.20)], 0.01, 0.0, at(Vec3::new(0.0, 0.0, 0.075)), p.lit(SHINE));
        } else {
            // something has been at the glass
            for a in [0.3f32, 1.6, 2.7, 4.2, 5.3] {
                strut(&mut m, Vec3::new(0.02, 0.03, 0.075), Vec3::new(a.cos() * 0.24, a.sin() * 0.24, 0.06), 0.008, p.lit(0xD8E6F2));
            }
        }
        m.deform_since(k, |q| tf.transform_point(q));
    }
    turtle_badge(&mut m, 0.42, on(-27.0, 1.43, 0.03), p.lit(0x62B95C), p.lit(0xA9D574), p.lit(0x2C5A3A));
    for deg in [-100.0, 150.0] {
        // a thruster block and its two little bells
        let tf = on(deg, 1.98, 0.06);
        let k = m.mark();
        m.add_pillow(Vec3::new(0.18, 0.15, 0.12), 5.0, 4, ident, steel);
        for s in [-1.0, 1.0] {
            m.add_lathe(&[(0.05, 0.0), (0.06, 0.05), (0.12, 0.17), (0.09, 0.17), (0.0, 0.08)], 10, put(0.16 * s, 0.0, 0.04, turn_z(-90.0 * s)), p.lit(CHAR));
        }
        m.deform_since(k, |q| tf.transform_point(q));
    }

    // the nose: a collar, a hatch wheel, the empty parachute bag hanging out
    m.add_lathe(&[(0.0, 2.36), (0.86, 2.38), (0.98, 2.44), (0.96, 2.66), (0.80, 2.72), (0.66, 2.70), (0.62, 2.84), (0.0, 2.90)], 22, ident, if old { dim } else { p.lit(HULL_DIM) });
    m.add_torus(0.36, 0.045, 16, 6, at(Vec3::new(0.0, 2.93, 0.0)), steel);
    strut(&mut m, Vec3::new(-0.34, 2.93, 0.0), Vec3::new(0.34, 2.93, 0.0), 0.035, steel);
    // the mast, bent, and its lamp
    let mast = [Vec3::new(-0.62, 2.62, -0.2), Vec3::new(-0.78, 3.35, -0.26), Vec3::new(-0.60, 3.72, -0.20), Vec3::new(-0.92, 4.45, -0.32)];
    cable(&mut m, &mast, 0.035, steel);
    m.add_lathe(&[(0.0, -0.1), (0.10, -0.08), (0.12, 0.0), (0.05, 0.03), (0.0, 0.03)], 10, at(mast[3]), p.lit(CHAR));
    m.add_sphere(0.13, 2, at(mast[3] + Vec3::Y * 0.10), if old { p.lit(0x6E6A7C) } else { p.glow(0xFFF1B8, Glow::Blink) });

    if old {
        // dust has settled on whatever faces up
        let dust = v3(p.lit(0x9D9CBE));
        m.paint_since(k_all, |q, n, c| c.lerp(dust, smooth(0.25, 0.75, n.y + 0.25 * wobble(q * 2.0))));
    }
    m.deform_since(k_all, on_its_shoulder);
    ground_shade(&mut m, k_all, 0.9, 0.42);
    m
}

fn edge_free(t: f32, a: f32, b: f32) -> f32 {
    a + (b - a) * t
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What came off it: the hatch, two boxes, and the seat cushion he sat on for three days.
pub fn debris(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let steel = p.lit(STEEL);
    // the hatch, face up, its window looking at the sky
    let tf = put(-1.1, 0.16, 0.3, turn_y(24.0) * turn_x(-82.0));
    let k = m.mark();
    m.add_extrude(&card(1.15, 1.35, 0.34), 0.14, 0.04, Transform::IDENTITY, p.lit(HULL));
    m.add_lathe(&[(0.18, 0.0), (0.29, 0.02), (0.29, 0.07), (0.20, 0.07), (0.19, 0.0)], 14, put(0.0, 0.22, 0.07, turn_x(90.0)), p.lit(GOLD));
    m.add_extrude(&circle(12, 0.2, 0.2), 0.02, 0.0, at(Vec3::new(0.0, 0.22, 0.08)), p.lit(GLASS));
    strut(&mut m, Vec3::new(-0.3, -0.38, 0.14), Vec3::new(0.3, -0.38, 0.14), 0.04, steel);
    m.deform_since(k, |q| tf.transform_point(q));
    // boxes
    for (x, z, s, yaw, c) in [(0.45, -0.35, 0.36, 18.0, 0x4E7FD8), (0.95, 0.42, 0.27, -34.0, 0xE9E4D6)] {
        let tf = put(x, s * 0.86, z, turn_y(yaw) * turn_z(if s < 0.3 { 14.0 } else { 0.0 }));
        let k = m.mark();
        m.add_pillow(Vec3::new(s * 1.25, s, s), 7.0, 4, Transform::IDENTITY, p.lit(c));
        for x in [-0.55, 0.55] {
            m.add_pillow(Vec3::new(0.05, s * 1.04, s * 1.04), 8.0, 4, at(Vec3::new(x * s, 0.0, 0.0)), steel);
        }
        m.add_squircle(Vec3::new(0.09, 0.06, 0.03), 5.0, 1, at(Vec3::new(0.0, s * 0.35, s)), p.lit(GOLD));
        m.deform_since(k, |q| tf.transform_point(q));
    }
    ground_shade(&mut m, 0, 0.35, 0.35);
    m
}

/// The parachute, spread where it dropped, one corner still caught over `over` (a shape's height
/// at a spot, in this model's own frame).
pub fn parachute(p: &Paints, r: f32, over: impl Fn(f32, f32) -> f32) -> MeshData {
    let mut m = MeshData::new();
    let gores = 12.0;
    let (cream, butter) = (p.lit(CREAM), v3(p.lit(BUTTER)));
    let k = m.mark();
    let cloth = |u: f32, v: f32| {
        let a = -u * TAU;
        let v = 0.05 + 0.95 * v;
        let scallop = 1.0 - 0.10 * (1.0 - (a * gores * 0.5).sin().abs()) * v * v;
        let rr = r * v * scallop * (1.0 + 0.16 * (a * 2.0 + 0.6).sin() + 0.09 * (a * 3.0 + 2.0).sin());
        let (x, z) = (a.cos() * rr, a.sin() * rr);
        // folds run out from the crown; a breath of air is still under the middle of it
        let fold = (a * gores * 0.5).cos().abs();
        let slack = 0.10 + 0.34 * (1.0 - v).powf(0.7) + (0.10 + 0.20 * v) * fold * (0.55 + 0.45 * (a * 2.0 + 1.0).sin()).max(0.0);
        let lump = 0.20 * (wobble(Vec3::new(x, 0.0, z) * 1.6) + 0.3).max(0.0);
        let y = (slack + lump) * (1.0 - v.powi(8) * 0.8);
        let on = over(x, z);
        Vec3::new(x, if on > 0.0 { y.max(on + 0.10 + 0.25 * y) } else { y.max(0.05) }, z)
    };
    m.add_sheet((60, 12), Transform::IDENTITY, cream, p.lit(0xD8CDB6), cloth);
    // (every fifth of a gore is a seam's width: the sheet has five cells to a gore)
    m.paint_faces_since(k, |c, _, col| {
        let a = (-c.z.atan2(c.x)).rem_euclid(TAU) / TAU * gores;
        let r = (c.x * c.x + c.z * c.z).sqrt();
        if r < 0.32 { butter } else if (a as i32) % 2 == 0 { butter * if col.x < 0.6 { 0.8 } else { 1.0 } } else { col }
    });
    m
}

/// The lander that worked. It has a face, because everything does if you are alone with it.
pub fn lander(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (gold, deep) = (p.lit(GOLD), v3(p.lit(GOLD_DEEP)));
    let (steel, hull, dark) = (p.lit(STEEL), p.lit(0xDDDDE6), p.lit(0x474360));
    let oct = |r: f32| -> Vec<Vec2> { circle(8, r, r).into_iter().map(|v| Vec2::from_angle(22.5f32.to_radians()).rotate(v)).collect() };
    // the descent stage: a foil-wrapped box with a black belly
    let k = m.mark();
    m.add_extrude(&oct(1.55), 1.05, 0.14, put(0.0, 1.95, 0.0, turn_x(-90.0)), gold);
    m.deform_since(k, |q| q * (1.0 + 0.022 * wobble(q * 6.0)));
    m.paint_faces_since(k, |c, n, col| if wobble(c * 4.3 + n * 5.0) > 0.30 { deep } else { col });
    m.add_extrude(&oct(1.35), 0.16, 0.05, put(0.0, 1.38, 0.0, turn_x(-90.0)), dark);
    m.add_lathe(&[(0.0, 1.2), (0.24, 1.2), (0.55, 0.66), (0.62, 0.66), (0.34, 1.10), (0.28, 1.32)], 16, Transform::IDENTITY, dark);
    // four thin legs, a shade too long, knees out
    for i in 0..4 {
        let q = Quat::from_rotation_y(i as f32 * TAU / 4.0 + TAU / 8.0);
        let v = |x: f32, y: f32, z: f32| q * Vec3::new(x, y, z);
        let foot = v(0.0, 0.10, 2.75);
        strut(&mut m, v(0.0, 2.25, 1.45), foot + Vec3::Y * 0.1, 0.085, gold);
        strut(&mut m, v(0.0, 2.25, 1.45), v(0.0, 1.35, 2.02), 0.13, hull);
        for s in [-1.0, 1.0] {
            strut(&mut m, v(0.62 * s, 1.45, 1.32), v(0.0, 0.92, 2.32), 0.055, steel);
        }
        m.add_lathe(&[(0.0, 0.0), (0.40, 0.0), (0.46, 0.07), (0.30, 0.13), (0.09, 0.24), (0.0, 0.24)], 14, at(foot * Vec3::new(1.0, 0.0, 1.0) + Vec3::Y * 0.02), gold);
    }
    // a ladder down the front one, one rung short
    let q = Quat::from_rotation_y(TAU / 8.0);
    for s in [-0.17, 0.17] {
        strut(&mut m, q * Vec3::new(s, 2.30, 1.62), q * Vec3::new(s, 0.72, 2.56), 0.03, hull);
    }
    for i in [0, 1, 2, 4] {
        let t = i as f32 / 5.0 + 0.06;
        let (y, z) = (2.30 - 1.58 * t, 1.62 + 0.94 * t);
        strut(&mut m, q * Vec3::new(-0.17, y, z), q * Vec3::new(0.17, y, z), 0.028, hull);
    }
    // the ascent stage: a big lopsided head
    let k = m.mark();
    m.add_pillow(Vec3::new(1.12, 0.86, 0.95), 3.6, 6, at(Vec3::new(0.0, 3.35, 0.0)), hull);
    m.deform_since(k, |q| Vec3::new(q.x * (1.0 + 0.10 * (3.35 - q.y)), q.y, q.z));
    m.add_ball(Vec3::new(0.44, 0.54, 0.62), 20, 10, at(Vec3::new(1.12, 3.05, -0.05)), gold);
    m.add_ball(Vec3::new(0.36, 0.46, 0.52), 20, 10, at(Vec3::new(-1.10, 3.12, -0.05)), p.lit(0xC9C9D8));
    // two windows cut like worried eyes, and the hatch it is saying "oh" with
    for s in [-1.0f32, 1.0] {
        let eye = mirrored(&[Vec2::new(-0.27, -0.20), Vec2::new(0.24, -0.16), Vec2::new(0.20, 0.26)], s);
        let tf = put(-0.43 * s, 3.62, 0.86, turn_y(-16.0 * s) * turn_x(-10.0));
        m.add_extrude(&eye.iter().map(|v| *v * 1.28 + Vec2::new(-0.012 * s, -0.015)).collect::<Vec<_>>(), 0.10, 0.02, tf, dark);
        m.add_extrude(&eye, 0.13, 0.01, tf, p.lit(GLASS));
        m.add_extrude(&circle(8, 0.045, 0.06), 0.15, 0.0, tf * at(Vec3::new(0.10, 0.06, 0.0)), p.lit(SHINE));
    }
    m.add_extrude(&card(0.56, 0.56, 0.14), 0.12, 0.03, put(0.0, 2.92, 0.93, turn_x(6.0)), p.lit(0xB4B6CB));
    m.add_extrude(&card(0.40, 0.40, 0.10), 0.10, 0.02, put(0.0, 2.92, 0.98, turn_x(6.0)), dark);
    // ears: a dish listening, a rod that isn't
    strut(&mut m, Vec3::new(0.62, 4.05, -0.2), Vec3::new(1.05, 4.75, -0.25), 0.045, steel);
    let k = m.mark();
    m.add_lathe(&[(0.0, 0.0), (0.22, 0.03), (0.46, 0.15), (0.60, 0.33), (0.55, 0.33), (0.40, 0.17), (0.0, 0.06)], 18, Transform::IDENTITY, hull);
    strut(&mut m, Vec3::Y * 0.05, Vec3::Y * 0.36, 0.02, steel);
    m.add_sphere(0.05, 1, at(Vec3::Y * 0.38), gold);
    m.deform_since(k, |v| Quat::from_rotation_arc(Vec3::Y, Vec3::new(0.35, 0.55, 0.75).normalize()) * v + Vec3::new(1.05, 4.78, -0.25));
    cable(&mut m, &[Vec3::new(-0.55, 4.05, 0.0), Vec3::new(-0.62, 4.6, 0.0), Vec3::new(-0.90, 5.05, 0.05)], 0.028, steel);
    m.add_sphere(0.07, 1, at(Vec3::new(-0.90, 5.08, 0.05)), p.lit(BUTTER));
    // thruster quads at the cheeks
    for (x, z) in [(1.18, 0.62), (-1.18, 0.62)] {
        m.add_squircle(Vec3::new(0.10, 0.10, 0.10), 5.0, 1, at(Vec3::new(x, 3.72, z)), dark);
        for d in [Vec3::Y, -Vec3::Y, Vec3::Z] {
            m.add_lathe(&[(0.03, 0.08), (0.09, 0.22), (0.06, 0.22), (0.0, 0.12)], 8, at(Vec3::new(x, 3.72, z)).with_rotation(Quat::from_rotation_arc(Vec3::Y, d)), dark);
        }
    }
    ground_shade(&mut m, 0, 0.5, 0.3);
    m
}

/// The flag of nobody's country: a turtle on mint. The wire that held it out has had enough.
pub fn flag(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let steel = p.lit(0xD6D7E2);
    let q = turn_z(9.0) * turn_x(4.0);
    let v = |x: f32, y: f32, z: f32| q * Vec3::new(x, y, z);
    m.add_tube(&[v(0.0, -0.4, 0.0), v(0.0, 4.4, 0.0)], &[0.055, 0.045], 8, Transform::IDENTITY, steel);
    m.add_sphere(0.11, 2, at(v(0.0, 4.45, 0.0)), p.lit(GOLD));
    let (w, h) = (2.15, 1.32);
    let fly = move |x: f32, y: f32| {
        // stiff along the top wire, then it sags and ripples
        let sag = -0.10 * x * x - 0.16 * smooth(1.5, 2.15, x) * (1.0 - y / h);
        Vec3::new(0.05 + x, 3.02 + y + sag, 0.13 * (x * 4.6 + 0.4).sin() * (0.35 + 0.65 * x / w) + 0.05 * (y * 5.0).sin())
    };
    let k = m.mark();
    m.add_sheet((20, 8), Transform::from_rotation(q), p.lit(0x8FE0C4), p.lit(0x79CBB2), |u, t| fly(u * w, t * h));
    let trim = v3(p.lit(0xF4F2E8));
    let qi = q.inverse();
    m.paint_faces_since(k, |c, _, col| {
        let x = (qi * c).x;
        if x < 0.24 || x > w - 0.06 { trim } else { col }
    });
    cable(&mut m, &(0..=5).map(|i| q * (fly(i as f32 / 5.0 * w, h) + Vec3::Y * 0.02)).collect::<Vec<_>>(), 0.022, steel);
    for side in [1.0, -1.0] {
        let k = m.mark();
        turtle_badge(&mut m, 0.46, Transform::IDENTITY, p.lit(0x3E9A54), p.lit(0x5CB862), p.lit(0x1F5236));
        m.deform_since(k, |c| {
            let at = fly(1.16 + c.x * side, 0.60 + c.y);
            q * (at + Vec3::Z * (0.03 + c.z.max(0.0) * 0.5) * side)
        });
    }
    // a heap of stones, because the ground would not take the pole
    for (i, (x, z, r)) in [(0.22, 0.10, 0.24), (-0.20, 0.16, 0.27), (0.02, -0.24, 0.25), (0.05, 0.30, 0.17)].into_iter().enumerate() {
        stone(&mut m, Vec3::new(r, r * 0.75, r), 7, 0.7, 40 + i as u32, at(Vec3::new(x, r * 0.45, z)), p.rock(STONE));
    }
    m
}

/// The rover, up on stones with a wheel off, still paying for its parking.
pub fn rover(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (frame, steel, gold, dark, rubber) = (p.lit(0xE7E4DA), p.lit(STEEL), p.lit(GOLD), p.lit(0x474360), p.lit(0x545068));
    let wheel = |m: &mut MeshData, tf: Transform| {
        let k = m.mark();
        m.add_lathe(&[(0.40, -0.09), (0.40, -0.15), (0.50, -0.13), (0.53, 0.0), (0.50, 0.13), (0.40, 0.15), (0.40, 0.09)], 20, Transform::from_rotation(turn_z(90.0)), rubber);
        let pale = v3(p.lit(0x8E8AA6));
        // chevron treads
        m.paint_faces_since(k, |c, _, col| if ((c.z.atan2(c.y) * 10.0 / TAU * 2.0 + c.x.abs() * 3.0).rem_euclid(2.0)) < 0.8 { pale } else { col });
        m.add_lathe(&[(0.0, -0.20), (0.09, -0.20), (0.10, -0.13), (0.41, -0.10)], 14, Transform::from_rotation(turn_z(90.0)), gold);
        m.add_lathe(&[(0.41, 0.10), (0.10, 0.13), (0.09, 0.20), (0.0, 0.20)], 14, Transform::from_rotation(turn_z(90.0)), gold);
        m.deform_since(k, |q| tf.transform_point(q));
    };
    // the body sits down on the corner that has no wheel
    let lean = Transform::from_translation(Vec3::new(0.0, 0.78, 0.0)).with_rotation(turn_z(-6.5) * turn_x(5.0));
    let k = m.mark();
    m.add_pillow(Vec3::new(0.78, 0.10, 1.55), 7.0, 6, Transform::IDENTITY, frame);
    m.add_pillow(Vec3::new(0.62, 0.17, 0.40), 5.0, 4, at(Vec3::new(0.0, 0.22, 1.12)), p.lit(0xC9CAD8));
    // two seats, one belt done up
    for s in [-1.0, 1.0] {
        let c = p.lit(0x5B7BD0);
        m.add_pillow(Vec3::new(0.27, 0.07, 0.29), 4.5, 4, put(0.36 * s, 0.32, -0.08, turn_x(-6.0)), c);
        m.add_pillow(Vec3::new(0.27, 0.36, 0.065), 4.5, 4, put(0.36 * s, 0.64, -0.40, turn_x(-14.0)), c);
        for y in [0.50, 0.70] {
            m.add_squircle(Vec3::new(0.28, 0.02, 0.07), 6.0, 1, put(0.36 * s, y, -0.35 - (y - 0.5) * 0.26, turn_x(-14.0)), p.lit(0x3C56A4));
        }
    }
    // the stick, and a face made of a camera
    strut(&mut m, Vec3::new(0.0, 0.10, 0.35), Vec3::new(0.0, 0.62, 0.30), 0.035, steel);
    m.add_sphere(0.075, 1, at(Vec3::new(0.0, 0.66, 0.30)), dark);
    strut(&mut m, Vec3::new(-0.45, 0.3, 1.25), Vec3::new(-0.45, 0.98, 1.30), 0.04, steel);
    m.add_pillow(Vec3::new(0.21, 0.16, 0.25), 5.0, 4, put(-0.45, 1.12, 1.30, turn_y(-14.0) * turn_x(12.0)), frame);
    m.add_lathe(&[(0.0, 0.0), (0.12, 0.0), (0.13, 0.12), (0.09, 0.14), (0.0, 0.11)], 12, put(-0.51, 1.08, 1.53, turn_y(-14.0) * turn_x(102.0)), dark);
    m.add_sphere(0.045, 1, at(Vec3::new(-0.56, 1.13, 1.67)), p.lit(SHINE));
    // the umbrella dish, inside out
    strut(&mut m, Vec3::new(0.52, 0.3, 1.2), Vec3::new(0.62, 1.55, 1.15), 0.03, steel);
    let k2 = m.mark();
    let (cream, pink) = (p.lit(0xF3E7C6), v3(p.lit(BUTTER)));
    m.add_sheet((24, 3), Transform::IDENTITY, cream, cream, |u, t| {
        let a = -u * TAU;
        let r = 0.05 + 0.66 * t;
        Vec3::new(a.cos() * r, 0.30 * t * t + 0.05 * t * (a * 4.0).cos().abs(), a.sin() * r)
    });
    m.paint_faces_since(k2, |c, _, col| if ((c.z.atan2(c.x) / TAU * 8.0).rem_euclid(2.0)) < 1.0 { pink } else { col });
    m.deform_since(k2, |q| turn_z(-24.0) * turn_x(20.0) * q + Vec3::new(0.62, 1.55, 1.15));
    // fenders, a tool rack, a bag of rocks labelled "rocks"
    for (x, z) in [(-1.0, 1.1), (1.0, 1.1), (-1.0, -1.1), (1.0, -1.1)] {
        m.add_sheet((6, 1), Transform::IDENTITY, p.lit(0xE4A93C), p.lit(0xC08A2C), |u, t| {
            let a = 0.5 + u * 2.1;
            Vec3::new(x + (t - 0.5) * 0.40 * -1.0, -0.12 + a.sin() * 0.62, z + a.cos() * 0.62)
        });
    }
    m.add_pillow(Vec3::new(0.60, 0.26, 0.24), 4.0, 4, at(Vec3::new(0.0, 0.32, -1.18)), p.lit(0xD8CBAE));
    for (x, l) in [(-0.34, 0.85), (-0.10, 0.62), (0.22, 0.74)] {
        strut(&mut m, Vec3::new(x, 0.35, -1.25), Vec3::new(x * 1.3, 0.35 + l, -1.38), 0.028, steel);
        m.add_squircle(Vec3::new(0.10, 0.06, 0.03), 4.0, 1, at(Vec3::new(x * 1.3, 0.38 + l, -1.38)), dark);
    }
    m.deform_since(k, |q| lean.transform_point(q));
    for (x, z) in [(-1.0, 1.1), (-1.0, -1.1), (1.0, 1.1)] {
        wheel(&mut m, at(lean.transform_point(Vec3::new(x, -0.12, z)) * Vec3::new(1.0, 0.0, 1.0) + Vec3::Y * 0.52));
        strut(&mut m, lean.transform_point(Vec3::new(x * 0.6, 0.0, z)), Vec3::new(x, 0.52, z), 0.05, steel);
    }
    // the fourth wheel, where it rolled to, and what is standing in for it
    wheel(&mut m, put(1.95, 0.18, -1.7, turn_y(30.0) * turn_z(84.0)));
    for (i, (y, r)) in [(0.16, 0.30), (0.42, 0.24), (0.61, 0.17)].into_iter().enumerate() {
        stone(&mut m, Vec3::new(r * 1.2, r * 0.62, r), 8, 0.7, 90 + i as u32, put(0.85, y, -1.1, turn_y(i as f32 * 50.0)), p.rock(STONE));
    }
    // a parking meter. It has expired.
    let mx = -1.95;
    strut(&mut m, Vec3::new(mx, -0.2, 0.5), Vec3::new(mx + 0.05, 1.25, 0.5), 0.05, steel);
    m.add_lathe(&[(0.0, 0.0), (0.17, 0.02), (0.20, 0.12), (0.20, 0.34), (0.15, 0.48), (0.0, 0.54)], 16, at(Vec3::new(mx + 0.05, 1.2, 0.5)), p.lit(0x6F7FC0));
    m.add_extrude(&circle(12, 0.12, 0.12), 0.03, 0.0, at(Vec3::new(mx + 0.05, 1.46, 0.70)), p.lit(0xF4F2E8));
    m.add_extrude(&[Vec2::new(-0.012, 0.0), Vec2::new(0.012, 0.0), Vec2::new(-0.05, 0.10)], 0.04, 0.0, at(Vec3::new(mx + 0.05, 1.43, 0.705)), dark);
    m.add_extrude(&card(0.24, 0.32, 0.02), 0.01, 0.0, put(0.36, 1.17, 0.12, turn_x(-80.0) * turn_z(12.0)), p.lit(0xFFF6D0));
    ground_shade(&mut m, 0, 0.45, 0.3);
    m
}

/// Stones somebody with a great deal of time has stood on one another.
pub fn balanced(p: &Paints, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let tones = [p.rock(STONE), p.rock(STONE_PALE), p.rock(STONE_DEEP), p.rock(0x9897BC)];
    let n = 3 + (d.unit() * 2.9) as usize;
    let mut y = -0.25;
    let mut off = Vec2::ZERO;
    for i in 0..n {
        // big, small, absurdly big, pebble
        let r = match i {
            0 => d.range(1.1, 1.5),
            1 => d.range(0.55, 0.75),
            2 => d.range(1.0, 1.45),
            _ => d.range(0.36, 0.62) * if i == 4 { 0.6 } else { 1.0 },
        };
        let h = r * d.range(0.55, 0.78);
        let tf = put(off.x, y + h * 0.90, off.y, turn_y(d.range(0.0, 360.0)) * turn_z(d.range(-9.0, 9.0)));
        stone(&mut m, Vec3::new(r * 1.2, h * 1.12, r * 1.08), 16, 0.74, seed * 7 + i as u32, tf, tones[(i + seed as usize) % 4]);
        y += h * 1.72;
        off += Vec2::new(d.range(-0.24, 0.24), d.range(-0.24, 0.24)) * r;
    }
    ground_shade(&mut m, 0, 0.9, 0.45);
    m
}

/// An arch to run under (`kit::archway`), pale on top and blue underneath.
pub fn arch(p: &Paints, span: f32, rise: f32, thick: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let (mid, hi, lo) = (p.rock(STONE), v3(p.rock(STONE_PALE)), v3(p.rock(STONE_DEEP)));
    let k = archway(&mut m, span, rise, thick, seed, mid);
    m.paint_faces_since(k, |c, n, col| {
        let g = wobble(c * 1.3) * 0.35;
        if n.y + g > 0.45 { hi } else if n.y + g < -0.35 { lo } else { col }
    });
    rubble(&mut m, span, seed, mid);
    ground_shade(&mut m, 0, 1.4, 0.45);
    m
}

/// A boulder and the smaller ones that keep it company. `big` metres across the big one.
pub fn boulders(p: &Paints, big: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let tones = [p.rock(STONE), p.rock(0x9695BB), p.rock(STONE_DEEP)];
    let r = big * 0.5;
    let h = r * d.range(0.72, 1.15);
    stone(&mut m, Vec3::new(r * 1.15, h * 1.15, r * d.range(0.9, 1.15)), 17, 0.62, seed, put(0.0, h * 0.42, 0.0, turn_y(d.range(0.0, 360.0)) * turn_z(d.range(-14.0, 14.0))), tones[seed as usize % 3]);
    for i in 0..2 + (d.unit() * 2.0) as u32 {
        let a = d.range(0.0, TAU);
        let s = r * d.range(0.26, 0.5);
        let at = r * d.range(0.95, 1.25);
        stone(&mut m, Vec3::new(s, s * 0.75, s * 0.9), 8, 0.66, seed * 5 + i, put(a.cos() * at, s * 0.45, a.sin() * at, turn_y(d.range(0.0, 360.0)) * turn_z(12.0)), tones[(seed + i + 1) as usize % 3]);
    }
    ground_shade(&mut m, 0, h * 0.8, 0.45);
    m
}

/// Mint crystals, lit from the root, leaning away from one another. `h` = the tallest.
pub fn crystals(p: &Paints, h: f32, n: usize, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let (root, tip) = (p.glow(0x2AA892, Glow::Steady), p.glow(0xBDF3E2, Glow::Steady));
    for i in 0..n {
        let first = i == 0;
        let a = i as f32 * 2.4 + d.range(-0.3, 0.3);
        let k = if first { 1.0 } else { d.range(0.34, 0.74) };
        let lean = if first { d.range(4.0, 10.0) } else { d.range(18.0, 40.0) };
        let out = if first { 0.0 } else { h * d.range(0.08, 0.17) };
        let q = Quat::from_rotation_y(a) * turn_z(-lean);
        crystal(&mut m, h * 0.115 * (0.75 + 0.45 * k), h * k, put(a.cos() * out, -0.12 * h, -a.sin() * out, q), root, tip);
    }
    for i in 0..3 {
        let a = d.range(0.0, TAU);
        let r = h * d.range(0.07, 0.13);
        stone(&mut m, Vec3::new(r, r * 0.7, r), 7, 0.68, seed + 50 + i, put(a.cos() * h * 0.28, r * 0.35, a.sin() * h * 0.28, turn_y(a * 57.0)), p.rock(STONE_DEEP));
    }
    m
}

/// Hole one: a bag nobody came back for, a club, and a ball that stopped a hand short.
pub fn golf_tee(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let steel = p.lit(0xD6D7E2);
    // a square of lawn, brought all this way
    m.add_pillow(Vec3::new(0.95, 0.06, 0.75), 7.0, 6, put(0.0, 0.03, 0.0, turn_y(12.0)), p.lit(0x6FB45E));
    strut(&mut m, Vec3::new(0.35, 0.05, 0.1), Vec3::new(0.35, 0.18, 0.1), 0.03, p.lit(0xF4F2E8));
    // the bag leans on its own stand
    let q = put(-1.35, 0.0, -0.25, turn_z(13.0) * turn_y(20.0));
    let k = m.mark();
    m.add_lathe(&[(0.0, 0.0), (0.26, 0.0), (0.28, 0.08), (0.26, 0.5), (0.29, 1.0), (0.27, 1.12), (0.22, 1.12), (0.0, 0.95)], 16, Transform::IDENTITY, p.lit(0x3F62C0));
    m.add_torus(0.285, 0.035, 18, 6, at(Vec3::Y * 0.98), p.lit(CREAM));
    m.add_torus(0.27, 0.035, 18, 6, at(Vec3::Y * 0.32), p.lit(CREAM));
    m.add_pillow(Vec3::new(0.16, 0.22, 0.08), 4.0, 4, at(Vec3::new(0.0, 0.62, 0.27)), p.lit(0x5F82D8));
    for (i, (x, z, h)) in [(-0.10, 0.04, 1.62), (0.08, 0.08, 1.50), (0.02, -0.10, 1.72)].into_iter().enumerate() {
        strut(&mut m, Vec3::new(x, 0.9, z), Vec3::new(x * 1.7, h, z * 1.7), 0.02, steel);
        m.add_pillow(Vec3::new(0.14, 0.05, 0.06), 3.0, 4, put(x * 1.7 + 0.07, h, z * 1.7, turn_y(i as f32 * 70.0)), if i == 1 { p.lit(0x8F6B4A) } else { steel });
    }
    m.deform_since(k, |v| q.transform_point(v));
    // one club left standing in the dust, mid-thought
    strut(&mut m, Vec3::new(0.95, 0.0, 0.35), Vec3::new(1.20, 1.15, 0.45), 0.024, steel);
    m.add_tube(&[Vec3::new(1.17, 1.02, 0.44), Vec3::new(1.23, 1.30, 0.465)], &[0.035, 0.04], 7, Transform::IDENTITY, p.lit(0x474360));
    m.add_pillow(Vec3::new(0.17, 0.07, 0.07), 3.0, 4, put(0.84, 0.06, 0.32, turn_y(15.0)), steel);
    ground_shade(&mut m, 0, 0.3, 0.3);
    m
}

/// The other end of the hole: the pin, the cup, and the ball that did not go in.
pub fn golf_pin(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let q = turn_z(-7.0);
    strut(&mut m, q * Vec3::new(0.0, -0.3, 0.0), q * Vec3::new(0.0, 3.5, 0.0), 0.04, p.lit(0xF4F2E8));
    for i in 0..5 {
        let y = 0.35 + i as f32 * 0.66;
        strut(&mut m, q * Vec3::new(0.0, y, 0.0), q * Vec3::new(0.0, y + 0.33, 0.0), 0.046, p.lit(BLUE));
    }
    let c = p.lit(BUTTER);
    m.add_sheet((8, 4), Transform::from_rotation(q), c, c, |u, v| Vec3::new(0.04 + u * 1.25, 3.42 - 0.40 + (v - 0.5) * 0.80 * (1.0 - u) - u * u * 0.18, 0.12 * (u * 5.0).sin()));
    m.add_lathe(&[(0.44, -0.02), (0.42, 0.02), (0.38, 0.05), (0.30, 0.0)], 18, Transform::IDENTITY, p.rock(STONE_PALE));
    m.add_lathe(&[(0.31, 0.03), (0.0, 0.031)], 18, Transform::IDENTITY, p.lit(0x2A2848));
    m.add_sphere(0.17, 3, at(Vec3::new(0.70, 0.16, 0.22)), p.lit(0xFFFFFF));
    m
}

/// A deck chair, a parasol and a drink, facing the Earth.
pub fn deck_chair(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (pole, wood) = (p.lit(0xD9DAE4), p.lit(0xC9A06A));
    // the parasol
    let top = Vec3::new(-1.05, 3.05, -0.35);
    m.add_tube(&[Vec3::new(-0.80, -0.3, -0.35), top], &[0.05, 0.04], 8, Transform::IDENTITY, pole);
    let k = m.mark();
    let (cream, mint) = (p.lit(CREAM), v3(p.lit(0x6FC9B4)));
    let hat = Transform::from_translation(top).with_rotation(turn_z(11.0));
    m.add_sheet((32, 5), Transform::IDENTITY, cream, p.lit(0xDCCFB4), |u, v| {
        let a = -u * TAU;
        let r = 0.03 + 1.62 * v;
        let rib = (a * 4.0).cos().abs();
        Vec3::new(a.cos() * r * (0.95 + 0.05 * rib), 0.10 - 0.62 * v * v - 0.06 * v * (1.0 - rib), a.sin() * r * (0.95 + 0.05 * rib))
    });
    m.paint_faces_since(k, |c, _, col| if ((c.z.atan2(c.x) / TAU * 8.0 + 0.5).rem_euclid(2.0)) < 1.0 { mint * if col.y < 0.5 { 0.72 } else { 1.0 } } else { col });
    m.add_sphere(0.07, 1, at(Vec3::Y * 0.14), p.lit(GOLD));
    m.deform_since(k, |q| hat.transform_point(q));
    // the chair: two crossed frames and a stripe of canvas
    for s in [-0.42, 0.42] {
        strut(&mut m, Vec3::new(s, 0.0, -0.72), Vec3::new(s, 0.62, 0.62), 0.035, wood);
        strut(&mut m, Vec3::new(s, 0.0, 0.42), Vec3::new(s, 1.32, -0.82), 0.035, wood);
    }
    for (y, z) in [(0.62, 0.62), (1.32, -0.82), (0.02, 0.42), (0.02, -0.72)] {
        strut(&mut m, Vec3::new(-0.42, y, z), Vec3::new(0.42, y, z), 0.035, wood);
    }
    let k = m.mark();
    m.add_sheet((10, 8), Transform::IDENTITY, p.lit(0xF6EEDA), p.lit(0xDDD2BA), |u, v| {
        let (y, z) = (0.62 + 0.70 * v, 0.62 - 1.44 * v);
        let sag = (v * std::f32::consts::PI).sin();
        Vec3::new(-0.38 + 0.76 * u, y - 0.50 * sag * (1.0 - 0.45 * v), z - 0.05 * sag)
    });
    let blue = v3(p.lit(0x4E86DC));
    m.paint_faces_since(k, |c, _, col| if (((c.x + 0.38) / 0.76 * 5.0) as i32) % 2 == 0 { blue } else { col });
    // a box for a table, a cup with a straw in it, and whatever was on the radio
    m.add_pillow(Vec3::new(0.32, 0.27, 0.28), 7.0, 4, put(0.98, 0.25, -0.10, turn_y(14.0)), p.lit(0xB98A58));
    m.add_lathe(&[(0.0, 0.52), (0.09, 0.52), (0.12, 0.76), (0.10, 0.76), (0.0, 0.70)], 12, at(Vec3::new(0.86, 0.0, 0.0)), p.lit(0xF4F2E8));
    strut(&mut m, Vec3::new(0.86, 0.60, 0.0), Vec3::new(0.95, 1.0, 0.04), 0.018, p.lit(0x4E86DC));
    m.add_pillow(Vec3::new(0.17, 0.11, 0.07), 5.0, 4, put(1.10, 0.63, -0.18, turn_y(14.0)), p.lit(0x62B0A4));
    strut(&mut m, Vec3::new(1.22, 0.72, -0.2), Vec3::new(1.42, 1.12, -0.25), 0.012, pole);
    ground_shade(&mut m, 0, 0.4, 0.3);
    m
}

/// A signpost. Each board points somewhere real (`bearings`, radians round from +Z); the last
/// is Home.
pub fn signpost(p: &Paints, bearings: &[f32]) -> MeshData {
    let mut m = MeshData::new();
    let post = p.lit(0xB98A58);
    m.add_tube(&[Vec3::new(0.0, -0.3, 0.0), Vec3::new(0.05, 1.8, 0.03), Vec3::new(-0.02, 3.3, 0.0)], &[0.10, 0.085, 0.07], 8, Transform::IDENTITY, post);
    let colors = [0xE6C98E, 0xD9B276, 0xE9D6A8, 0x9BE3CB];
    for (i, b) in bearings.iter().enumerate() {
        let home = i + 1 == bearings.len();
        let y = 1.45 + i as f32 * 0.50;
        let (w, h) = if home { (1.55, 0.46) } else { (1.25 - 0.08 * i as f32, 0.36) };
        let board = [Vec2::new(-0.22, -h * 0.5), Vec2::new(w * 0.78, -h * 0.5), Vec2::new(w, 0.0), Vec2::new(w * 0.78, h * 0.5), Vec2::new(-0.22, h * 0.5), Vec2::new(-0.14, 0.0)];
        // the board's own +X is where it points: +Z turned by the bearing
        let q = Quat::from_rotation_y(*b - std::f32::consts::FRAC_PI_2) * turn_z(if i % 2 == 0 { 3.5 } else { -5.0 });
        let tf = Transform::from_translation(Vec3::new(0.0, y, 0.0) + q * Vec3::Z * 0.10).with_rotation(q);
        m.add_extrude(&board, 0.07, 0.015, tf, p.lit(colors[if home { 3 } else { i % 3 }]));
        for side in [1.0, -1.0] {
            let face = tf * put(0.0, 0.0, 0.045 * side, if side > 0.0 { Quat::IDENTITY } else { turn_y(180.0) });
            if home {
                turtle_badge(&mut m, 0.17, face * at(Vec3::new(0.62 * side, 0.0, 0.0)), p.lit(0x3E9A54), p.lit(0x5CB862), p.lit(0x1F5236));
            }
            // a scrawl that reads as writing from as far as anyone reads it
            for (k, l) in [(0, 0.20), (1, 0.12), (2, 0.16)] {
                let x = if home { 1.0 } else { 0.18 } + k as f32 * 0.25 * if home { 0.5 } else { 1.0 };
                m.add_squircle(Vec3::new(l * 0.5, 0.028, 0.006), 4.0, 1, face * at(Vec3::new(x * side, 0.03 * (k as f32 - 1.0), 0.0)), p.lit(0x5A4630));
            }
        }
    }
    m.add_sphere(0.10, 1, at(Vec3::new(-0.02, 3.34, 0.0)), post);
    ground_shade(&mut m, 0, 0.5, 0.35);
    m
}

/// A satellite that came down flat-footed: a box, one wing in the air, one in the ground.
pub fn satellite(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (gold, steel) = (p.lit(GOLD), p.lit(STEEL));
    let q = put(0.0, 0.75, 0.0, turn_z(27.0) * turn_x(-12.0));
    let k = m.mark();
    m.add_pillow(Vec3::new(0.72, 0.62, 0.62), 7.0, 6, Transform::IDENTITY, gold);
    let deep = v3(p.lit(GOLD_DEEP));
    m.paint_faces_since(k, |c, n, col| if wobble(c * 5.0 + n * 4.0) > 0.32 { deep } else { col });
    // (the wings are turned flat to the sun, or they would be two lines from most sides)
    let wing = |x: f32, y: f32, z: f32| turn_x(52.0) * Vec3::new(x, y, z);
    for (s, len) in [(1.0f32, 3.4f32), (-1.0, 1.5)] {
        strut(&mut m, Vec3::new(0.6 * s, 0.0, 0.0), Vec3::new(1.05 * s, 0.05, 0.0), 0.05, steel);
        let bend = if s > 0.0 { 0.05 } else { 0.35 };
        let k = m.mark();
        m.add_sheet(((len / 0.42) as usize, 4), Transform::IDENTITY, p.lit(0x3E5FC4), p.lit(0xB9BCD0), |u, v| {
            let x = (1.05 + u * len) * s;
            wing(x, 0.05 + bend * u * u * len * 0.4, (0.5 - v) * 1.10 * s)
        });
        let line = v3(p.lit(0x7FA6EC));
        m.paint_faces_since(k, |c, _, col| {
            let cell = ((c.x.abs() - 1.05) / 0.42) as i32 + ((turn_x(-52.0) * c).z / 0.275 + 8.0) as i32;
            if cell % 2 == 0 && col.z > col.x * 1.6 { line } else { col }
        });
        let rim: Vec<Vec3> = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0)]
            .iter()
            .map(|(u, v): &(f32, f32)| wing((1.05 + u * len) * s, 0.05 + bend * u * u * len * 0.4, (0.5 - v) * 1.10 * s))
            .collect();
        for w in rim.windows(2) {
            strut(&mut m, w[0], w[1], 0.035, steel);
        }
    }
    // a dish still pointing at whoever used to answer
    m.add_lathe(&[(0.0, 0.0), (0.35, 0.05), (0.62, 0.24), (0.57, 0.25), (0.0, 0.09)], 18, put(0.0, 0.66, 0.0, turn_x(24.0)), p.lit(HULL));
    strut(&mut m, Vec3::new(0.0, 0.70, 0.02), Vec3::new(0.0, 1.16, 0.22), 0.022, steel);
    m.deform_since(k, |v| q.transform_point(v));
    ground_shade(&mut m, 0, 0.6, 0.4);
    m
}

/// Somebody's helmet, on its side in the dust. There is a light on inside. `shell` puts the
/// helmet itself in (the game uses the suit's own; the origin is its middle, visor toward -Z).
pub fn lost_helmet(p: &Paints, shell: impl Fn(&mut MeshData, Transform)) -> MeshData {
    let mut m = MeshData::new();
    let tf = put(0.0, 0.52, 0.0, turn_y(180.0) * turn_z(24.0) * turn_x(-16.0)).with_scale(Vec3::splat(1.35));
    shell(&mut m, tf);
    let eye = p.glow(0x9CF3E0, Glow::Eye);
    for s in [-1.0, 1.0] {
        m.add_ball(Vec3::new(0.045, 0.07, 0.02), 12, 7, tf * at(Vec3::new(0.13 * s, 0.02, -0.425)), eye);
    }
    for (i, (x, z, r)) in [(0.62, 0.2, 0.16), (-0.55, -0.25, 0.2), (0.2, -0.62, 0.13)].into_iter().enumerate() {
        stone(&mut m, Vec3::new(r, r * 0.7, r), 7, 0.7, 300 + i as u32, at(Vec3::new(x, r * 0.4, z)), p.rock(STONE_DEEP));
    }
    ground_shade(&mut m, 0, 0.3, 0.35);
    m
}

/// Underfoot: a few stones, or a sprout of mint nobody planted.
pub fn litter(p: &Paints, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let tones = [STONE, STONE_PALE, STONE_DEEP];
    for i in 0..2 + (d.unit() * 4.0) as u32 {
        let (a, r, s) = (d.range(0.0, TAU), d.range(0.05, 0.9), d.range(0.08, 0.28));
        stone(&mut m, Vec3::new(s, s * 0.72, s * 0.9), 7, 0.70, seed + i, put(a.cos() * r, s * 0.3, a.sin() * r, turn_y(a * 90.0)), p.rock(tones[(seed + i) as usize % 3]));
    }
    if seed % 4 == 0 {
        for i in 0..3 {
            let a = i as f32 * 2.2 + seed as f32;
            let h = d.range(0.22, 0.5);
            crystal(&mut m, h * 0.17, h, put(a.cos() * 0.12, -0.04, a.sin() * 0.12, Quat::from_rotation_y(a) * turn_z(-d.range(6.0, 32.0))), p.glow(0x2AA892, Glow::Steady), p.glow(0xBDF3E2, Glow::Steady));
        }
    }
    m
}

#[allow(dead_code)]
pub fn sheet(p: &Paints) -> Vec<(&'static str, MeshData)> {
    let fake = |p: &Paints, m: &mut MeshData, tf: Transform| {
        m.add_pillow(Vec3::splat(0.41), 2.3, 6, tf, p.lit(0xF4F2EC));
        m.add_ball(Vec3::new(0.33, 0.26, 0.10), 20, 10, tf * at(Vec3::new(0.0, 0.0, -0.33)), p.lit(0x1B2244));
    };
    vec![
        ("capsule", capsule(p, false)),
        ("capsule-old", capsule(p, true)),
        ("debris", debris(p)),
        ("parachute", parachute(p, 3.3, |_, _| 0.0)),
        ("lander", lander(p)),
        ("flag", flag(p)),
        ("rover", rover(p)),
        ("satellite", satellite(p)),
        ("arch", arch(p, 8.0, 4.6, 1.3, 3)),
        ("arch2", arch(p, 7.0, 4.0, 1.1, 8)),
        ("balanced", balanced(p, 3)),
        ("balanced2", balanced(p, 5)),
        ("boulders", boulders(p, 3.4, 2)),
        ("boulders2", boulders(p, 2.0, 5)),
        ("crystals", crystals(p, 2.6, 7, 1)),
        ("crystals2", crystals(p, 1.2, 5, 2)),
        ("tee", golf_tee(p)),
        ("pin", golf_pin(p)),
        ("deck", deck_chair(p)),
        ("sign", signpost(p, &[0.6, 2.4, -1.9, 1.2])),
        ("helmet", lost_helmet(p, |m, tf| fake(p, m, tf))),
    ]
}
