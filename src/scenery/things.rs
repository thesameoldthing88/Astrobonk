//! Everything you walk up to. Each is told apart by its outline first, then by the one colour
//! nothing else on the ground wears; none of them wears the red-orange of danger.
//!
//! Parts that move or go out are models of their own, hung on the still part by
//! `scenery/dress.rs`: a chest's lid, the Greed Cat's paw, whatever is lit inside a thing for as
//! long as it still has something for you.

use super::kit::*;
use crate::meshkit::{at, MeshData};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const GOLD: u32 = 0xF4BE3C;
const GOLD_DEEP: u32 = 0xC68A24;
const GOLD_PALE: u32 = 0xDCC488;
const CREAM: u32 = 0xF7ECD2;
const BLUE: u32 = 0x3D5CC8;
const BLUE_DEEP: u32 = 0x2C4299;
const VELVET: u32 = 0x5A2A66;
const DARK: u32 = 0x2A2440;
const STEEL: u32 = 0xA9AEC6;
const STEEL_DEEP: u32 = 0x6C7092;
const MINT: u32 = 0x9CF5DA;
const PINK: u32 = 0xE89AB0;

const HERE: Transform = Transform::IDENTITY;

/// A slab lying flat, its middle at `y`: `outline` is seen from above, right and back.
fn slab(m: &mut MeshData, outline: &[Vec2], h: f32, bevel: f32, y: f32, c: Color) {
    m.add_extrude(outline, h, bevel, put(0.0, y, 0.0, turn_x(-90.0)), c);
}
/// A side view, `outline` in (forward, up), `w` across, its middle at `x`.
fn across(m: &mut MeshData, outline: &[Vec2], w: f32, bevel: f32, x: f32, c: Color) {
    m.add_extrude(outline, w, bevel, put(x, 0.0, 0.0, turn_y(-90.0)), c);
}
/// A round thing facing +Z at `c`: `profile` is (radius, how far it stands out).
fn boss(m: &mut MeshData, c: Vec3, profile: &[(f32, f32)], seg: usize, col: Color) {
    m.add_lathe(profile, seg, Transform::from_translation(c).with_rotation(turn_x(90.0)), col);
}
/// A star of `n` points, one straight up.
fn star(n: usize, r: f32, waist: f32) -> Vec<Vec2> {
    (0..n * 2)
        .map(|i| {
            let a = PI * 0.5 + i as f32 / (n * 2) as f32 * TAU;
            Vec2::from_angle(a) * if i % 2 == 0 { r } else { r * waist }
        })
        .collect()
}
/// A coin with a rim, its face along `tf`'s +Y.
fn coin(m: &mut MeshData, p: &Paints, r: f32, tf: Transform) {
    // (no underside: they all lie on something)
    m.add_lathe(&[(r, 0.0), (r, r * 0.26), (r * 0.76, r * 0.24), (0.0, r * 0.18)], 11, tf, p.lit(GOLD));
}
/// Painted on, not stuck on: a flat shape facing `tf`'s +Z, with no edge for the ink to find.
fn print(m: &mut MeshData, outline: &[Vec2], tf: Transform, c: Color) {
    let v: Vec<Vec3> = outline.iter().map(|q| q.extend(0.0)).collect();
    m.push(&v, &vec![Vec3::Z; v.len()], &crate::meshkit::triangulate(outline), tf, c);
}
/// Move everything since `k` into place.
fn set(m: &mut MeshData, k: usize, tf: Transform) {
    m.deform_since(k, |q| tf.transform_point(q));
}

// ------------------------------------------------------------------------------ the chest

/// The lid turns about the X axis through here (negative opens it).
pub const HINGE: Vec3 = Vec3::new(0.0, 0.80, -0.50);

/// A chest in its parts, shut, each in its place; `seam` is the light that gets out all round
/// the lid. Public because something that only looks like a chest is made of the same parts.
pub struct Chest {
    pub hull: MeshData,
    pub lid: MeshData,
    pub seam: MeshData,
}

/// The chest. It takes coins: the lock is a slot with two rivets over it, which is very nearly
/// a face, and on some of them it is one. `royal` is the miniboss's: gold all through, and
/// wearing a crown about it.
pub fn chest(p: &Paints, royal: bool) -> Chest {
    let (body, dark, trim, trim_deep) = if royal { (GOLD, GOLD_DEEP, CREAM, 0xD9C49A) } else { (BLUE, BLUE_DEEP, GOLD, GOLD_DEEP) };
    let (body, dark, trim, deep) = (p.lit(body), v3(p.lit(dark)), p.lit(trim), p.lit(trim_deep));
    let (w, d) = (1.44, 0.92);
    let seam = 0.775;

    let mut hull = MeshData::new();
    // three fat planks, each a little wider than the one under it
    for (i, y) in [0.21, 0.41, 0.60].into_iter().enumerate() {
        let k = hull.mark();
        let s = 0.90 + 0.045 * i as f32;
        slab(&mut hull, &card(w * s, d * s, 0.12), 0.20, 0.035, y, body);
        if i == 1 {
            hull.paint_since(k, |_, _, c| c.lerp(dark, 0.45));
        }
    }
    slab(&mut hull, &card(w + 0.12, d + 0.12, 0.15), 0.12, 0.035, 0.70, trim);
    for x in [-1.0f32, 1.0] {
        for z in [-1.0f32, 1.0] {
            hull.add_lathe(&[(0.0, -0.02), (0.11, 0.0), (0.15, 0.07), (0.11, 0.16), (0.0, 0.17)], 12, at(Vec3::new(x * 0.56, 0.0, z * 0.33)), deep);
            // a brace up each corner, and one up the front and the back under each strap
            hull.add_tube(&[Vec3::new(x * 0.585, 0.12, z * 0.345), Vec3::new(x * 0.655, 0.68, z * 0.40)], &[0.085, 0.095], 8, HERE, trim);
            hull.add_pillow(Vec3::new(0.085, 0.29, 0.05), 6.0, 3, put(x * 0.36, 0.40, z * 0.435, turn_x(z * 5.0)), trim);
        }
        boss(&mut hull, Vec3::new(x * 0.36, 0.55, 0.49), &[(0.045, -0.01), (0.04, 0.015), (0.0, 0.03)], 8, deep);
        // a ring to carry it by
        hull.add_torus(0.13, 0.032, 14, 6, put(x * 0.735, 0.42, 0.0, turn_z(90.0)), deep);
        hull.add_pillow(Vec3::new(0.05, 0.06, 0.09), 4.0, 3, at(Vec3::new(x * 0.69, 0.56, 0.0)), trim);
    }
    // what is under the lid: a lining, and the hollow in it
    slab(&mut hull, &card(1.34, 0.82, 0.10), 0.02, 0.0, seam - 0.020, p.lit(VELVET));
    slab(&mut hull, &card(1.16, 0.64, 0.10), 0.02, 0.0, seam - 0.012, p.lit(DARK));
    ground_shade(&mut hull, 0, 0.45, 0.35);

    let mut lid = MeshData::new();
    slab(&mut lid, &card(w + 0.12, d + 0.12, 0.15), 0.12, 0.035, 0.855, trim);
    let arch = |r: f32, h: f32| -> Vec<Vec2> { (0..=10).map(|i| i as f32 / 10.0 * PI).map(|a| Vec2::new(a.cos() * r, 0.88 + a.sin() * h)).collect() };
    print(&mut lid, &card(1.34, 0.82, 0.10), put(0.0, 0.794, 0.0, turn_x(90.0)), p.lit(VELVET));
    let k = lid.mark();
    across(&mut lid, &arch(0.46, 0.36), w - 0.02, 0.05, 0.0, body);
    // planks again, by which way the curve faces
    lid.paint_faces_since(k, |_, n, c| if n.x.abs() < 0.5 && ((n.y.atan2(n.z) / PI * 5.0).floor() as i32).rem_euclid(2) == 1 { c.lerp(dark, 0.45) } else { c });
    for x in [-1.0f32, 1.0] {
        across(&mut lid, &arch(0.505, 0.405), 0.17, 0.03, x * 0.36, trim);
        across(&mut lid, &arch(0.50, 0.40), 0.10, 0.03, x * 0.70, trim);
        for (y, z) in [(1.16, 0.31), (1.29, 0.0)] {
            let out = Vec3::new(0.0, y - 0.88, z).normalize();
            lid.add_lathe(&[(0.045, -0.02), (0.04, 0.012), (0.0, 0.028)], 8, Transform::from_xyz(x * 0.36, y, z).with_rotation(Quat::from_rotation_arc(Vec3::Y, out)), deep);
        }
    }
    // the lock: a plate, a slot that a coin goes in, two rivets
    let c = Vec3::new(0.0, 0.80, d * 0.5 + 0.05);
    boss(&mut lid, c, &[(0.0, -0.08), (0.24, -0.08), (0.25, 0.03), (0.21, 0.065), (0.175, 0.065), (0.165, 0.045), (0.0, 0.045)], 22, trim);
    boss(&mut lid, c, &[(0.17, 0.040), (0.0, 0.052)], 20, deep);
    lid.add_extrude(&card(0.055, 0.15, 0.026), 0.02, 0.0, at(c + Vec3::new(0.0, -0.035, 0.05)), p.lit(DARK));
    for x in [-1.0, 1.0] {
        boss(&mut lid, c + Vec3::new(x * 0.078, 0.075, 0.045), &[(0.030, 0.0), (0.026, 0.02), (0.0, 0.03)], 8, p.lit(DARK));
    }
    if royal {
        // a crown, pushed back a little
        let k = lid.mark();
        let ring = |a: f32, y: f32, r: f32| Vec3::new(a.cos() * r, y, a.sin() * r);
        lid.add_lathe(&[(0.20, 0.0), (0.235, 0.0), (0.235, 0.07), (0.20, 0.07), (0.20, 0.0)], 20, HERE, p.lit(GOLD));
        for i in 0..5 {
            let (a, half) = (i as f32 / 5.0 * TAU + 0.3, PI / 5.0);
            let tip = ring(a, 0.26, 0.27);
            lid.add_facet([ring(a + half, 0.05, 0.225), ring(a - half, 0.05, 0.225), tip], p.lit(GOLD));
            lid.add_facet([ring(a - half, 0.05, 0.225), ring(a + half, 0.05, 0.225), tip], p.lit(GOLD_DEEP));
            lid.add_sphere(0.036, 1, at(tip), p.lit(CREAM));
        }
        set(&mut lid, k, put(0.05, 1.27, -0.02, turn_x(-12.0) * turn_z(9.0)));
    }

    let mut light = MeshData::new();
    slab(&mut light, &card(w + 0.03, d + 0.03, 0.12), 0.07, 0.0, seam, p.glow(if royal { 0xFFF6CF } else { 0xFFE28A }, Glow::Breathe));
    Chest { hull, lid, seam: light }
}

/// What is in it, for as long as the lid is up and nobody has taken it.
pub fn treasure(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (hot, warm, rim) = (p.glow(0xFFFBE2, Glow::Steady), p.glow(0xFFE28A, Glow::Steady), p.glow(0xE3A93A, Glow::Steady));
    let heap = Vec3::new(0.60, 0.17, 0.34);
    m.add_ball(heap, 20, 10, at(Vec3::Y * 0.76), rim);
    let mut d = Dice::new(3);
    for i in 0..46 {
        // lying on the heap, each its own way
        let (a, r) = (i as f32 * 2.399, (i as f32 / 46.0).sqrt() * 0.94);
        let u = Vec3::new(a.cos() * r, (1.0 - r * r).sqrt(), a.sin() * r);
        let up = ((u / heap).normalize() + d.dir() * 0.45).normalize();
        let tf = Transform::from_translation(u * heap + Vec3::Y * 0.765).with_rotation(Quat::from_rotation_arc(Vec3::Y, up));
        let s = d.range(0.080, 0.110);
        m.add_lathe(&[(s, -0.012), (s, 0.012)], 12, tf, rim);
        m.add_lathe(&[(s, 0.012), (s * 0.72, 0.012)], 12, tf, hot);
        m.add_lathe(&[(s * 0.72, 0.010), (0.0, 0.010)], 12, tf, warm);
    }
    m
}

// ------------------------------------------------------------------------------ the Shady Guy

const TRENCH: u32 = 0xC2A36B;
const TRENCH_DEEP: u32 = 0x8C6E45;

/// Where his head (`shady_head`) goes on.
pub const SHADY_NECK: Vec3 = Vec3::new(0.0, 1.50, -0.44);

/// He has been standing there for some time. A coat with the collar up, one hand on the goods
/// and one held out for the money.
pub fn shady(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (coat, deep, dark) = (p.lit(TRENCH), p.lit(TRENCH_DEEP), p.lit(DARK));
    // shoes, very shiny
    for x in [-1.0f32, 1.0] {
        m.add_pillow(Vec3::new(0.13, 0.09, 0.22), 3.0, 4, put(x * 0.19, 0.09, 0.30, turn_y(x * 14.0)), dark);
        m.add_ellipsoid(Vec3::new(0.04, 0.012, 0.05), 1, put(x * 0.215, 0.165, 0.41, turn_x(14.0)), p.lit(0xF2F0FF));
    }
    // the coat: narrow at the shoulder, wide at the hem, nobody in the middle of it
    let k = m.mark();
    m.add_lathe(&[(0.0, 0.10), (0.50, 0.10), (0.56, 0.16), (0.47, 0.52), (0.37, 0.88), (0.40, 1.16), (0.42, 1.32), (0.30, 1.48), (0.16, 1.54), (0.0, 1.54)], 28, HERE, coat);
    let low = |y: f32| (1.0 - y / 0.9).clamp(0.0, 1.0);
    m.deform_since(k, |q| {
        // folds, deepest at the hem; flattened front to back
        let f = 1.0 + low(q.y) * 0.075 * (q.z.atan2(q.x) * 7.0 + 0.6).sin();
        Vec3::new(q.x * f, q.y, q.z * f * 0.80)
    });
    let shade = v3(deep);
    m.paint_since(k, |q, _, c| c.lerp(shade, low(q.y) * 0.8 * (0.5 - 0.5 * (q.z.atan2(q.x) * 7.0 + 0.6).sin()).powi(3)));
    // where it closes, the buttons, the belt
    let front = |x: f32, y: f32| {
        let r = if y < 0.88 { 0.56 - (y - 0.16) * 0.264 } else { 0.37 + (y - 0.88) * 0.11 };
        Vec3::new(x, y, (r * r - x * x).max(0.0).sqrt() * 0.80 + 0.012)
    };
    let edge: Vec<Vec3> = (0..=8).map(|i| 0.16 + i as f32 / 8.0 * 1.22).map(|y| front(0.09 - 0.06 * y, y)).collect();
    m.add_tube(&edge, &[0.016; 9], 5, HERE, deep);
    for (x, y) in [(-0.10, 1.10), (-0.10, 0.62), (0.18, 1.10), (0.18, 0.62)] {
        m.add_sphere(0.034, 1, at(front(x, y)), deep);
    }
    m.add_lathe(&[(0.375, 0.84), (0.405, 0.86), (0.405, 0.95), (0.375, 0.97)], 24, Transform::from_scale(Vec3::new(1.0, 1.0, 0.82)), deep);
    m.add_extrude(&card(0.15, 0.13, 0.03), 0.05, 0.012, at(Vec3::new(0.03, 0.905, 0.335)), p.lit(GOLD));
    m.add_extrude(&card(0.08, 0.06, 0.015), 0.06, 0.0, at(Vec3::new(0.03, 0.905, 0.337)), deep);
    cable(&mut m, &[Vec3::new(-0.05, 0.90, 0.34), Vec3::new(-0.16, 0.78, 0.40), Vec3::new(-0.13, 0.62, 0.45)], 0.03, deep);
    // lapels, and a collar he has turned up against being seen
    for x in [-1.0f32, 1.0] {
        let o = [Vec2::new(0.0, 0.0), Vec2::new(0.16, 0.06), Vec2::new(0.21, 0.17), Vec2::new(0.27, 0.21), Vec2::new(0.20, 0.30)];
        m.add_extrude(&mirrored(&o, x), 0.035, 0.010, put(0.02 * x, 1.06, 0.325, turn_x(-4.0) * turn_y(x * 18.0)), coat);
        m.add_sheet((8, 3), HERE, if x > 0.0 { coat } else { deep }, if x > 0.0 { deep } else { coat }, |u, v| {
            let a = PI * 0.5 + (0.16 + 0.84 * u) * PI * 0.94 * x;
            let r = 0.21 + 0.10 * v;
            Vec3::new(-a.cos() * r * 1.12, 1.44 + v * (0.30 - 0.10 * u), a.sin() * r)
        });
    }
    // the arm on the goods
    let sleeve = |m: &mut MeshData, via: &[Vec3]| {
        let path = through(via, 4);
        let n = path.len();
        let radii: Vec<f32> = (0..n).map(|i| 0.135 + 0.02 * (i as f32 / (n - 1) as f32)).collect();
        m.add_tube(&path, &radii, 10, HERE, coat);
        let way = (path[n - 1] - path[n - 2]).normalize();
        m.add_lathe(&[(0.14, -0.10), (0.175, -0.08), (0.175, 0.03), (0.13, 0.05)], 12, Transform::from_translation(path[n - 1]).with_rotation(Quat::from_rotation_arc(Vec3::Y, way)), deep);
        path[n - 1] + way * 0.10
    };
    let glove = p.lit(CREAM);
    let hand = sleeve(&mut m, &[Vec3::new(0.34, 1.30, 0.0), Vec3::new(0.62, 1.06, 0.14), Vec3::new(0.62, 0.92, 0.50)]);
    m.add_pillow(Vec3::new(0.10, 0.07, 0.12), 2.6, 4, at(hand), glove);
    for i in 0..3 {
        let q = hand + Vec3::X * (i as f32 * 0.06 - 0.06);
        m.add_tube(&[q + Vec3::new(0.0, 0.02, 0.06), q + Vec3::new(0.0, 0.01, 0.15), q + Vec3::new(0.0, -0.05, 0.18)], &[0.034, 0.034, 0.030], 6, HERE, glove);
    }
    // and the other, held up: come here
    let hand = sleeve(&mut m, &[Vec3::new(-0.34, 1.30, 0.0), Vec3::new(-0.70, 1.10, 0.10), Vec3::new(-0.72, 1.40, 0.30)]);
    m.add_pillow(Vec3::new(0.095, 0.11, 0.07), 2.6, 4, at(hand + Vec3::Y * 0.02), glove);
    m.add_tube(&[hand + Vec3::new(0.06, 0.10, 0.0), hand + Vec3::new(0.065, 0.24, 0.0), hand + Vec3::new(0.06, 0.30, 0.07), hand + Vec3::new(0.05, 0.27, 0.13)], &[0.036, 0.034, 0.032, 0.030], 7, HERE, glove);
    for i in 0..3 {
        let q = hand + Vec3::X * (i as f32 * 0.045 - 0.055);
        m.add_tube(&[q + Vec3::new(0.0, 0.09, 0.02), q + Vec3::new(0.0, 0.12, 0.08), q + Vec3::new(0.0, 0.04, 0.10)], &[0.036, 0.036, 0.032], 6, HERE, glove);
    }
    // he leans in, from behind the goods
    m.deform_since(0, |q| Vec3::new(q.x, q.y, q.z + 0.10 * (q.y / 1.5).powi(2) - 0.55));

    suitcase(&mut m, p);
    ground_shade(&mut m, 0, 0.5, 0.35);
    m
}

/// His stock: an open case on a folding stand.
fn suitcase(m: &mut MeshData, p: &Paints) {
    let (leather, dark, brass, lining, legs) = (p.lit(0x8A3F63), p.lit(0x5E2A4C), p.lit(GOLD), p.lit(0x3B2C74), p.lit(STEEL_DEEP));
    let k = m.mark();
    for x in [-1.0f32, 1.0] {
        for z in [-1.0f32, 1.0] {
            strut(m, Vec3::new(x * 0.44, 0.0, z * 0.26), Vec3::new(x * 0.44, 0.60, z * -0.24), 0.026, legs);
        }
    }
    strut(m, Vec3::new(-0.44, 0.30, 0.0), Vec3::new(0.44, 0.30, 0.0), 0.022, legs);
    // the bottom half, tipped to show you
    let kb = m.mark();
    slab(m, &card(1.12, 0.68, 0.09), 0.17, 0.03, 0.0, leather);
    slab(m, &card(1.00, 0.56, 0.06), 0.02, 0.0, 0.088, lining);
    for x in [-1.0f32, 1.0] {
        for z in [-1.0f32, 1.0] {
            m.add_pillow(Vec3::new(0.08, 0.09, 0.08), 4.0, 4, at(Vec3::new(x * 0.505, 0.0, z * 0.285)), brass);
        }
        m.add_squircle(Vec3::new(0.05, 0.045, 0.025), 4.0, 1, at(Vec3::new(x * 0.27, 0.02, 0.35)), brass);
    }
    cable(m, &[Vec3::new(-0.13, 0.0, 0.34), Vec3::new(-0.10, -0.02, 0.43), Vec3::new(0.10, -0.02, 0.43), Vec3::new(0.13, 0.0, 0.34)], 0.028, dark);
    // a very small turtle, with a key in it; not for sale
    let t = Vec3::new(0.35, 0.10, 0.05);
    let (shell, skin) = (p.lit(0x59B257), p.lit(0xA9D574));
    m.add_ball(Vec3::new(0.115, 0.085, 0.13), 12, 7, at(t + Vec3::Y * 0.05), shell);
    m.add_ellipsoid(Vec3::new(0.05, 0.05, 0.055), 1, at(t + Vec3::new(0.0, 0.06, 0.155)), skin);
    for (x, z) in [(-0.09, 0.08), (0.09, 0.08), (-0.09, -0.08), (0.09, -0.08)] {
        m.add_ellipsoid(Vec3::new(0.035, 0.03, 0.04), 1, at(t + Vec3::new(x, 0.015, z)), skin);
    }
    strut(m, t + Vec3::new(0.0, 0.12, -0.03), t + Vec3::new(0.0, 0.18, -0.05), 0.010, brass);
    m.add_torus(0.032, 0.011, 8, 5, put(t.x, t.y + 0.205, t.z - 0.055, turn_x(80.0)), brass);
    set(m, kb, tray());
    // the lid, stood open behind it, straps in it for three watches
    let kl = m.mark();
    m.add_extrude(&card(1.12, 0.62, 0.09), 0.10, 0.03, at(Vec3::new(0.0, 0.31, -0.03)), leather);
    m.add_extrude(&card(1.00, 0.50, 0.06), 0.02, 0.0, at(Vec3::new(0.0, 0.31, 0.022)), lining);
    for q in WATCHES {
        m.add_extrude(&card(0.055, 0.40, 0.02), 0.012, 0.0, at(q - Vec3::Z * 0.005), dark);
    }
    set(m, kl, lid());
    set(m, k, CASE);
}

/// Where the case stands, and in it the tray and the inside of the lid.
const CASE: Transform = Transform::from_xyz(0.0, 0.0, 0.42);
const WATCHES: [Vec3; 3] = [Vec3::new(-0.32, 0.31, 0.045), Vec3::new(0.0, 0.31, 0.045), Vec3::new(0.32, 0.31, 0.045)];
fn tray() -> Transform {
    put(0.0, 0.66, 0.0, turn_x(13.0))
}
fn lid() -> Transform {
    put(0.0, 0.79, -0.33, turn_x(-16.0))
}

/// The goods. Nobody asks where they are from. One lot for each of his offers, and it goes when
/// the offer does, until there is only the turtle.
pub fn shady_goods(p: &Paints, lot: usize) -> MeshData {
    let mut m = MeshData::new();
    let y = 0.10;
    match lot {
        0 => {
            let potion = at(Vec3::new(-0.36, y, -0.06));
            m.add_lathe(&[(0.0, 0.0), (0.07, 0.0), (0.10, 0.05), (0.10, 0.12), (0.05, 0.17), (0.05, 0.21), (0.0, 0.21)], 12, potion, p.glow(0x7FE3FF, Glow::Breathe));
            m.add_lathe(&[(0.055, 0.20), (0.055, 0.25), (0.0, 0.26)], 10, potion, p.lit(0xA87A4E));
        }
        1 => {
            coin(&mut m, p, 0.10, put(-0.13, y + 0.01, 0.14, turn_x(12.0)));
            coin(&mut m, p, 0.10, put(-0.05, y + 0.035, 0.08, turn_x(20.0) * turn_z(16.0)));
        }
        _ => {
            crystal(&mut m, 0.055, 0.24, put(0.09, y, -0.10, turn_z(-10.0)), p.lit(0x9B62E0), p.lit(0xE9CFFF));
            crystal(&mut m, 0.045, 0.17, put(0.16, y, -0.04, turn_z(-34.0)), p.lit(0x9B62E0), p.lit(0xE9CFFF));
        }
    }
    set(&mut m, 0, tray());
    let (k, q) = (m.mark(), WATCHES[lot % 3]);
    boss(&mut m, q, &[(0.085, 0.0), (0.085, 0.03), (0.066, 0.03), (0.062, 0.022), (0.0, 0.022)], 14, p.lit(if lot == 1 { 0xDCE4F4 } else { GOLD }));
    boss(&mut m, q, &[(0.062, 0.024), (0.0, 0.026)], 14, p.lit(0xFFF9E8));
    for hand in [Vec3::new(0.028, 0.025, 0.029), Vec3::new(-0.01, 0.045, 0.029)] {
        strut(&mut m, q + Vec3::Z * 0.029, q + hand, 0.008, p.lit(DARK));
    }
    set(&mut m, k, lid());
    set(&mut m, 0, CASE);
    m
}

/// His head: a hat, and under it the dark with two eyes and a smile in it. The hat is the
/// colour of the best thing in the case (the bible: "never miss a gold hat"). Origin at the neck.
pub fn shady_head(p: &Paints, hat: Color) -> MeshData {
    let mut m = MeshData::new();
    let night = p.lit(0x1B1430);
    m.add_ball(Vec3::new(0.235, 0.26, 0.225), 20, 10, at(Vec3::new(0.0, 0.20, 0.03)), night);
    // eyes narrowed at you; the smile does not blink when they do
    for x in [-1.0f32, 1.0] {
        let o = [Vec2::new(-0.066, -0.005), Vec2::new(-0.03, -0.036), Vec2::new(0.03, -0.034), Vec2::new(0.070, 0.022), Vec2::new(0.0, 0.026)];
        m.add_extrude(&mirrored(&o, x), 0.03, 0.0, put(x * 0.092, 0.265, 0.238, turn_y(x * 20.0) * turn_x(-6.0)), p.glow(0xFFE96B, Glow::Eye));
        m.add_ellipsoid(Vec3::new(0.013, 0.026, 0.01), 1, at(Vec3::new(x * 0.084, 0.262, 0.262)), night);
    }
    let grin = |t: f32| Vec3::new((t - 0.5) * 0.29, 0.118 + 0.085 * (2.0 * t - 1.0).powi(2), 0.262 - 0.075 * (2.0 * t - 1.0).powi(2));
    let gape = |t: f32| 0.037 * (1.0 - (2.0 * t - 1.0).powi(4)) + 0.002;
    m.add_sheet((9, 1), HERE, p.glow(0xFFF6DC, Glow::Steady), night, |u, v| grin(u) + Vec3::Y * (v * 2.0 - 1.0) * gape(u));
    for i in 1..9 {
        let t = i as f32 / 9.0;
        let c = grin(t) + Vec3::Z * 0.004;
        strut(&mut m, c - Vec3::Y * gape(t), c + Vec3::Y * gape(t), 0.0035, night);
    }
    // the hat
    let l = v3(hat) * 0.45;
    let k = m.mark();
    m.add_lathe(&[(0.0, 0.34), (0.30, 0.335), (0.50, 0.36), (0.53, 0.375), (0.50, 0.395), (0.29, 0.385), (0.275, 0.40), (0.265, 0.62), (0.22, 0.68), (0.10, 0.655), (0.0, 0.64)], 26, HERE, hat);
    m.add_lathe(&[(0.27, 0.385), (0.288, 0.395), (0.284, 0.475), (0.268, 0.485)], 26, HERE, Color::linear_rgb(l.x, l.y, l.z));
    m.deform_since(k, |q| {
        // the brim cocked up at one side and short in front, or nobody taller than him would ever
        // see his eyes; the crown pinched
        let brim = (((q.x * q.x + q.z * q.z).sqrt() - 0.28) / 0.25).clamp(0.0, 1.0);
        let a = q.z.atan2(q.x);
        let y = q.y + brim * (0.05 * (2.0 * a).cos() + 0.03 * a.cos() + 0.085 * a.sin().max(0.0));
        let short = 1.0 - 0.24 * brim * a.sin().max(0.0);
        let pinch = ((q.y - 0.48) / 0.2).clamp(0.0, 1.0) * (q.z / 0.27).clamp(0.0, 1.0);
        turn_z(-5.0) * turn_x(-7.0) * Vec3::new(q.x * (1.0 - 0.42 * pinch) * short, y - 0.03 * pinch, q.z * short)
    });
    m
}

// ------------------------------------------------------------------------------ the Greed Cat

/// Where the arm that waves (`greed_paw`) is joined on.
pub const PAW: Vec3 = Vec3::new(-0.50, 1.38, 0.06);
const CAT_HEAD: Vec3 = Vec3::new(0.0, 1.78, 0.04);

/// A lucky cat, solid gold, in a suit's neck ring for a collar, sitting on what it has made so
/// far. Its eyes and teeth (`greed_live`) go out once it has been fed, and the paw stops.
pub fn greed(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (gold, deep, pale) = (p.lit(GOLD), p.lit(GOLD_DEEP), p.lit(GOLD_PALE));
    // a low drum of a plinth, and money
    m.add_lathe(&[(0.0, -0.4), (0.98, -0.4), (0.98, 0.10), (0.92, 0.18), (0.86, 0.18), (0.82, 0.24), (0.0, 0.24)], 24, HERE, p.lit(0x6A4B9C));
    m.add_lathe(&[(0.985, 0.0), (1.02, 0.02), (1.02, 0.08), (0.985, 0.10)], 24, HERE, gold);
    let mut d = Dice::new(41);
    for i in 0..26 {
        let (a, r) = (i as f32 * 2.399, 0.62 + 0.21 * d.unit());
        let y = 0.24 + 0.17 * (1.0 - (r - 0.62) / 0.42) * d.unit();
        coin(&mut m, p, d.range(0.095, 0.13), put(a.cos() * r, y, a.sin() * r, turn_y(d.range(0.0, 360.0)) * turn_x(d.range(-26.0, 26.0))));
    }
    for (x, z, n) in [(0.72f32, 0.38f32, 5), (-0.70, 0.46, 3), (0.46, 0.68, 2)] {
        for i in 0..n {
            let i = i as f32;
            coin(&mut m, p, 0.12, at(Vec3::new(x + 0.014 * (i * 2.1).sin(), 0.24 + i * 0.034, z + 0.014 * (i * 1.3).cos())));
        }
    }
    // the body, a pear, and a bib on it
    let k = m.mark();
    m.add_lathe(&[(0.0, 0.24), (0.46, 0.24), (0.60, 0.40), (0.62, 0.66), (0.52, 1.0), (0.38, 1.26), (0.0, 1.32)], 30, HERE, gold);
    let belly = v3(pale);
    m.paint_since(k, |q, _, c| if Vec2::new(q.x / 0.36, (q.y - 0.66) / 0.42).length() < 1.0 && q.z > 0.0 { belly } else { c });
    for x in [-1.0f32, 1.0] {
        m.add_pillow(Vec3::new(0.20, 0.13, 0.24), 2.6, 6, put(x * 0.36, 0.33, 0.50, turn_y(x * 16.0)), gold);
        for i in 0..3 {
            let s = x * 0.40 + (i as f32 - 1.0) * 0.075;
            strut(&mut m, Vec3::new(s, 0.33, 0.725), Vec3::new(s, 0.40, 0.70), 0.012, deep);
        }
    }
    // the tail comes round the side
    let tail = through(&[Vec3::new(0.30, 0.36, -0.50), Vec3::new(0.78, 0.36, -0.26), Vec3::new(0.86, 0.52, 0.10), Vec3::new(0.80, 0.74, 0.20)], 4);
    let thick: Vec<f32> = (0..tail.len()).map(|i| 0.12 - 0.03 * (i as f32 / 12.0).powi(4)).collect();
    m.add_tube(&tail, &thick, 9, HERE, gold);
    // the arm that holds the big coin
    m.add_tube(&through(&[Vec3::new(0.40, 1.12, 0.08), Vec3::new(0.58, 0.90, 0.30), Vec3::new(0.34, 0.80, 0.56)], 4), &[0.15; 9], 10, HERE, gold);
    let k = m.mark();
    m.add_lathe(&[(0.0, -0.04), (0.30, -0.04), (0.33, -0.01), (0.33, 0.035), (0.27, 0.05), (0.25, 0.035), (0.0, 0.035)], 24, put(0.0, 0.0, 0.0, turn_x(90.0)), pale);
    m.deform_since(k, |q| Vec3::new(q.x, q.y * 1.18, q.z));
    m.add_extrude(&star(5, 0.17, 0.46), 0.03, 0.008, at(Vec3::Z * 0.045), deep);
    set(&mut m, k, put(0.13, 0.80, 0.68, turn_z(-10.0) * turn_x(-10.0)));
    // the collar, with a bell on it
    m.add_torus(0.42, 0.085, 28, 9, at(Vec3::new(0.0, 1.28, 0.02)), p.lit(0x4663CF));
    m.add_torus(0.42, 0.035, 28, 6, at(Vec3::new(0.0, 1.355, 0.02)), p.lit(CREAM));
    m.add_sphere(0.095, 2, at(Vec3::new(0.0, 1.20, 0.50)), pale);
    strut(&mut m, Vec3::new(-0.05, 1.17, 0.585), Vec3::new(0.05, 1.17, 0.585), 0.014, deep);
    // the head: wide, pleased
    m.add_pillow(Vec3::new(0.62, 0.47, 0.49), 2.7, 12, at(CAT_HEAD), gold);
    for x in [-1.0f32, 1.0] {
        let k = m.mark();
        m.add_lathe(&[(0.0, -0.10), (0.21, -0.08), (0.17, 0.10), (0.06, 0.30), (0.0, 0.33)], 12, HERE, gold);
        m.deform_since(k, |q| Vec3::new(q.x, q.y, q.z * 0.55));
        m.add_extrude(&[Vec2::new(-0.11, 0.0), Vec2::new(0.11, 0.0), Vec2::new(0.0, 0.20)], 0.02, 0.006, put(0.0, 0.01, 0.092, turn_x(-14.0)), p.lit(PINK));
        set(&mut m, k, put(x * 0.38, 2.12, 0.02, turn_z(-x * 20.0)));
        for (y, dy) in [(-0.04, 0.05), (-0.15, -0.02)] {
            strut(&mut m, CAT_HEAD + Vec3::new(x * 0.40, y, 0.38), CAT_HEAD + Vec3::new(x * 0.74, y + dy, 0.30), 0.012, deep);
        }
        boss(&mut m, CAT_HEAD + Vec3::new(x * 0.40, -0.13, 0.385), &[(0.075, 0.0), (0.0, 0.012)], 12, p.lit(0xF09A8E));
    }
    m.add_extrude(&[Vec2::new(-0.045, 0.02), Vec2::new(0.0, -0.035), Vec2::new(0.045, 0.02)], 0.04, 0.01, at(CAT_HEAD + Vec3::new(0.0, 0.015, 0.49)), p.lit(0xE07A8E));
    // the mouth, shut for the moment on a row of coins
    let o: Vec<Vec2> = (0..=12).map(|i| i as f32 / 12.0 * PI).map(|a| Vec2::new(-a.cos() * 0.30, -a.sin() * 0.235)).collect();
    let k = m.mark();
    m.add_extrude(&o, 0.03, 0.0, HERE, p.lit(0x3A1838));
    m.deform_since(k, |q| cat_face(q.x, q.y - 0.055, q.z));
    // and the lids, whether there is a light behind them or not
    for x in [-1.0f32, 1.0] {
        m.add_tube(&cat_eye(x, -0.030), &[0.030, 0.044, 0.050, 0.052, 0.052, 0.052, 0.050, 0.044, 0.030], 6, HERE, p.lit(0x3A1838));
    }
    m
}

/// On the front of its head, `out` from the fur.
fn cat_face(x: f32, y: f32, out: f32) -> Vec3 {
    let k = 1.0 - (x.abs() / 0.62).powf(2.7) - (y.abs() / 0.47).powf(2.7);
    CAT_HEAD + Vec3::new(x, y, 0.49 * k.max(0.0).powf(1.0 / 2.7) + out)
}

/// The curve of an eye that is shut because it is pleased, standing `out` from the face.
fn cat_eye(x: f32, out: f32) -> Vec<Vec3> {
    (0..=8).map(|i| i as f32 / 8.0 * PI).map(|a| cat_face(x * 0.245 - a.cos() * 0.115, 0.045 + a.sin() * 0.10, out)).collect()
}

/// The arm that waves, hanging from the shoulder at `PAW`: up, and bent over at the wrist.
pub fn greed_paw(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let gold = p.lit(GOLD);
    m.add_tube(&through(&[Vec3::new(0.14, -0.20, -0.02), Vec3::new(-0.06, 0.06, 0.02), Vec3::new(-0.10, 0.50, 0.06), Vec3::new(-0.08, 0.84, 0.10)], 4), &[0.17; 13], 11, HERE, gold);
    m.add_pillow(Vec3::new(0.205, 0.17, 0.21), 2.5, 6, at(Vec3::new(-0.08, 0.98, 0.16)), gold);
    for i in 0..3 {
        let x = -0.08 + (i as f32 - 1.0) * 0.08;
        strut(&mut m, Vec3::new(x, 1.03, 0.36), Vec3::new(x, 0.94, 0.365), 0.012, p.lit(GOLD_DEEP));
    }
    m.add_ball(Vec3::new(0.09, 0.075, 0.03), 12, 7, put(-0.08, 0.86, 0.335, turn_x(28.0)), p.lit(PINK));
    m
}

/// Its eyes, shut with pleasure, and every tooth in its head.
pub fn greed_live(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    for x in [-1.0f32, 1.0] {
        m.add_tube(&cat_eye(x, 0.0), &[0.010, 0.022, 0.028, 0.030, 0.030, 0.030, 0.028, 0.022, 0.010], 6, HERE, p.glow(0xFFF7C2, Glow::Breathe));
    }
    for i in 0..5 {
        let x = (i as f32 - 2.0) * 0.098;
        let c = cat_face(x, -0.118 - 0.010 * (4.0 - (i as f32 - 2.0).powi(2)), 0.014);
        boss(&mut m, c, &[(0.046, 0.0), (0.046, 0.016), (0.034, 0.016)], 12, p.glow(0xE3A93A, Glow::Steady));
        boss(&mut m, c, &[(0.034, 0.014), (0.0, 0.014)], 12, p.glow(0xFFEFA8, Glow::Steady));
    }
    m
}

// ------------------------------------------------------------------------------ the magnet

/// A horseshoe magnet the size of a wardrobe, and everything that ever flew past it.
pub fn magnet(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (blue, tip, steel, dark) = (p.lit(0x2F78E8), p.lit(0xF4F1EA), p.lit(STEEL), p.lit(STEEL_DEEP));
    // bolted to a drum
    m.add_lathe(&[(0.0, -0.4), (0.92, -0.4), (0.92, 0.12), (0.84, 0.22), (0.0, 0.22)], 8, Transform::from_rotation(turn_y(22.5)), p.lit(0x55608E));
    m.add_lathe(&[(0.0, 0.2), (0.62, 0.2), (0.56, 0.34), (0.0, 0.34)], 24, HERE, steel);
    for i in 0..8 {
        let a = (i as f32 + 0.5) / 8.0 * TAU;
        m.add_lathe(&[(0.0, 0.0), (0.07, 0.0), (0.055, 0.06), (0.0, 0.07)], 8, at(Vec3::new(a.cos() * 0.74, 0.22, a.sin() * 0.74)), dark);
    }
    // the shoe: a flat-sided bar, bent
    let (r, foot, top) = (0.66f32, 1.02f32, 2.20f32);
    let (ro, ri) = (r + 0.23, r - 0.23);
    let bend = |r: f32, back: bool| (0..=16).map(move |i| if back { 16 - i } else { i }).map(move |i| PI + i as f32 / 16.0 * PI).map(move |a| Vec2::new(a.cos() * r, foot + a.sin() * r * 0.92));
    let mut o: Vec<Vec2> = bend(ro, false).collect();
    o.extend([Vec2::new(ro, top), Vec2::new(ri, top)]);
    o.extend(bend(ri, true));
    o.extend([Vec2::new(-ri, top), Vec2::new(-ro, top)]);
    m.add_extrude(&o, 0.46, 0.07, HERE, blue);
    // a stroke of light down one edge, where a cartoon would put it
    m.add_tube(&[Vec3::new(-0.78, 1.72, 0.225), Vec3::new(-0.78, 1.18, 0.225)], &[0.032; 2], 6, HERE, p.lit(0xA9CBFA));
    m.add_sphere(0.034, 1, at(Vec3::new(-0.765, 1.05, 0.222)), p.lit(0xA9CBFA));
    for x in [-1.0f32, 1.0] {
        m.add_extrude(&card(0.50, 0.46, 0.05), 0.50, 0.07, at(Vec3::new(x * r, top - 0.10, 0.0)), tip);
    }
    // what it has caught. A fork:
    let k = m.mark();
    strut(&mut m, Vec3::ZERO, Vec3::Y * 0.52, 0.028, steel);
    m.add_extrude(&card(0.17, 0.10, 0.04), 0.035, 0.01, at(Vec3::Y * 0.56), steel);
    for x in [-0.065, 0.0, 0.065] {
        strut(&mut m, Vec3::new(x, 0.58, 0.0), Vec3::new(x, 0.76, 0.0), 0.017, steel);
    }
    set(&mut m, k, put(-0.74, 2.23, 0.06, turn_z(17.0)));
    // three nuts and a spanner,
    for (x, y, z, s, a) in [(-0.95, 2.02, 0.10, 0.10, 90.0), (-0.44, 2.28, 0.12, 0.085, 20.0), (0.94, 1.88, -0.05, 0.11, 90.0)] {
        let k = m.mark();
        m.add_extrude(&circle(6, s, s), s * 0.7, 0.012, HERE, dark);
        m.add_extrude(&circle(10, s * 0.5, s * 0.5), s * 0.72, 0.0, HERE, p.lit(DARK));
        set(&mut m, k, put(x, y, z, turn_z(a) * turn_x(90.0)));
    }
    let k = m.mark();
    m.add_extrude(&card(0.12, 0.66, 0.05), 0.06, 0.015, at(Vec3::Y * 0.33), steel);
    let jaw = [(-0.15, 0.62), (0.15, 0.62), (0.18, 0.80), (0.08, 0.92), (0.07, 0.78), (-0.07, 0.78), (-0.08, 0.92), (-0.18, 0.80)].map(|(x, y)| Vec2::new(x, y));
    m.add_extrude(&jaw, 0.08, 0.02, HERE, steel);
    set(&mut m, k, put(0.72, 2.20, 0.10, turn_z(-24.0) * turn_y(20.0)));
    // a can, and somebody's dish
    let k = m.mark();
    m.add_lathe(&[(0.0, 0.0), (0.10, 0.0), (0.12, 0.02), (0.12, 0.28), (0.10, 0.30), (0.0, 0.29)], 14, HERE, p.lit(0xE8E3F5));
    m.add_lathe(&[(0.122, 0.07), (0.126, 0.08), (0.126, 0.22), (0.122, 0.23)], 14, HERE, p.lit(0xF2C94C));
    set(&mut m, k, put(0.90, 2.04, 0.18, turn_z(-78.0) * turn_y(30.0)));
    let k = m.mark();
    m.add_lathe(&[(0.0, 0.0), (0.18, 0.05), (0.30, 0.16), (0.27, 0.165), (0.16, 0.08), (0.0, 0.03)], 18, HERE, tip);
    strut(&mut m, Vec3::ZERO, Vec3::Y * 0.22, 0.014, dark);
    m.add_sphere(0.035, 1, at(Vec3::Y * 0.23), p.lit(GOLD));
    set(&mut m, k, put(-0.98, 1.62, 0.02, turn_z(74.0)));
    ground_shade(&mut m, 0, 0.35, 0.3);
    m
}

/// The pull itself, jumping between the poles.
pub fn magnet_live(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(9);
    for k in 0..3 {
        let (y, lift) = (2.30 + k as f32 * 0.20, 0.16 + 0.16 * k as f32);
        let n = 9;
        let end = |i: usize| i == 0 || i == n;
        let path: Vec<Vec3> = (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                let j = if end(i) { 0.0 } else { d.range(-0.075, 0.075) };
                Vec3::new((t - 0.5) * 1.24, y - 0.10 + (t * PI).sin() * lift + j, 0.10 * (k as f32 - 1.0) + j * 0.5)
            })
            .collect();
        let radii: Vec<f32> = (0..=n).map(|i| if end(i) { 0.008 } else { 0.030 - 0.005 * k as f32 }).collect();
        m.add_tube(&path, &radii, 5, HERE, p.glow(if k == 0 { 0xE6FBFF } else { 0x7FD4FF }, Glow::Flicker));
    }
    m
}

/// Bits that are still going round it.
pub fn magnet_swarm(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(5);
    for i in 0..9 {
        let a = i as f32 / 9.0 * TAU + d.range(-0.2, 0.2);
        let r = d.range(1.15, 1.45);
        let q = Vec3::new(a.cos() * r, d.range(1.5, 2.7), a.sin() * r);
        let tf = Transform::from_translation(q).with_rotation(Quat::from_rotation_arc(Vec3::Y, d.dir()));
        match i % 3 {
            0 => m.add_lathe(&[(0.0, -0.09), (0.028, -0.09), (0.028, 0.05), (0.06, 0.05), (0.06, 0.09), (0.0, 0.09)], 7, tf, p.lit(STEEL)),
            1 => m.add_torus(0.055, 0.022, 9, 5, tf, p.lit(GOLD)),
            _ => m.add_lathe(&[(0.0, 0.0), (0.07, 0.0), (0.07, 0.02), (0.0, 0.02)], 10, tf, p.lit(0xE8E3F5)),
        }
    }
    m
}

// ------------------------------------------------------------------------------ the Moai

/// It knows. It has a headset on because it is mission control now.
pub fn moai(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (rock, deep, hollow) = (p.lit(0xA79E97), p.lit(0x6F6671), p.lit(0x3E3550));
    // the block of the head: a wedge, brow over jaw
    m.add_pillow(Vec3::new(0.60, 1.42, 0.50), 5.0, 12, at(Vec3::Y * 1.38), rock);
    m.deform_since(0, |q| {
        let t = (q.y / 2.8).clamp(0.0, 1.0);
        // narrow at the crown and at the neck, widest at the jaw; the face leans out over you
        let hump = |mid: f32, wide: f32| (-((t - mid) / wide).powi(2)).exp();
        let w = 0.86 + 0.20 * hump(0.34, 0.22) - 0.10 * ((t - 0.8) / 0.2).max(0.0);
        let lean = 0.12 * t + if q.z > 0.0 { 0.10 * hump(0.22, 0.12) } else { -0.10 * t };
        Vec3::new(q.x * w, q.y, q.z * (0.92 + 0.10 * t) + lean)
    });
    // a heavy brow, one side of it raised, and the hollows under it
    for (x, y, tilt) in [(-0.29, 2.10, 4.0), (0.29, 2.19, 11.0)] {
        m.add_pillow(Vec3::new(0.32, 0.105, 0.17), 3.4, 6, put(x, y, 0.55, turn_z(tilt)), rock);
        m.add_pillow(Vec3::new(0.215, 0.135, 0.06), 3.0, 4, put(x, y - 0.20, 0.555, turn_x(-4.0)), hollow);
    }
    // a nose you could land on
    let nose = [(0.44, 1.30), (0.86, 1.27), (0.95, 1.36), (0.93, 1.46), (0.68, 2.02), (0.44, 2.10)].map(|(z, y)| Vec2::new(z, y));
    let k = m.mark();
    across(&mut m, &nose, 0.30, 0.055, 0.0, rock);
    m.deform_since(k, |q| Vec3::new(q.x * (0.72 + 0.62 * ((2.05 - q.y) / 0.8).clamp(0.0, 1.0)), q.y, q.z));
    for x in [-1.0f32, 1.0] {
        m.add_pillow(Vec3::new(0.095, 0.085, 0.13), 2.4, 4, at(Vec3::new(x * 0.19, 1.37, 0.72)), rock);
        m.add_ellipsoid(Vec3::new(0.045, 0.02, 0.055), 1, at(Vec3::new(x * 0.12, 1.268, 0.78)), hollow);
        // ears to the shoulder
        m.add_pillow(Vec3::new(0.085, 0.50, 0.17), 3.2, 6, put(x * 0.60, 1.62, 0.02, turn_z(-x * 3.0)), rock);
    }
    // lips, shut on it, and up at one corner
    let smirk = |x: f32| 0.16 * (x / 0.335 + 0.05).max(0.0).powi(2);
    for (y, h, z) in [(1.055, 0.062, 0.655), (0.935, 0.070, 0.64)] {
        let k = m.mark();
        m.add_pillow(Vec3::new(0.335, h, 0.13), 3.2, 6, HERE, rock);
        m.deform_since(k, |q| Vec3::new(q.x, q.y + y + smirk(q.x), z + q.z - 0.10 * (q.x / 0.335).powi(2)));
    }
    // a chin
    m.add_pillow(Vec3::new(0.40, 0.20, 0.15), 3.0, 6, at(Vec3::new(0.0, 0.62, 0.55)), rock);
    // weather, painted on
    let (lo, hi, grey) = (v3(deep), v3(p.lit(0xC4BBAE)), v3(rock));
    m.paint_since(0, |q, n, c| {
        if c != grey {
            return c;
        }
        let patch = wobble(q * 2.6);
        let c = if n.y > 0.72 { c.lerp(hi, 0.8) } else { c };
        let c = if patch > 0.52 { c.lerp(lo, 0.30) } else if patch < -0.62 { c.lerp(hi, 0.45) } else { c };
        c * (0.80 + 0.20 * (q.y / 1.2).clamp(0.0, 1.0))
    });
    let line: Vec<Vec3> = (0..=8).map(|i| i as f32 / 8.0 * 2.0 - 1.0).map(|x| Vec3::new(x * 0.36, 0.998 + smirk(x * 0.335), 0.755 - 0.105 * x * x)).collect();
    m.add_tube(&line, &[0.012, 0.022, 0.024, 0.024, 0.024, 0.024, 0.026, 0.028, 0.014], 6, HERE, hollow);

    // the headset: a band, two cups, a boom
    let (black, pad) = (p.lit(0x39364E), p.lit(0x5B64B8));
    let band: Vec<Vec3> = (0..=14).map(|i| i as f32 / 14.0 * PI).map(|a| Vec3::new(a.cos() * 0.71, 1.98 + a.sin() * 0.93, 0.03)).collect();
    m.add_tube(&band, &[0.055; 15], 8, HERE, black);
    for x in [-1.0f32, 1.0] {
        let cup = put(x * 0.69, 1.90, 0.05, turn_z(-x * 90.0));
        m.add_lathe(&[(0.0, -0.06), (0.22, -0.06), (0.25, 0.0), (0.24, 0.07), (0.0, 0.07)], 18, cup, pad);
        m.add_lathe(&[(0.0, 0.06), (0.17, 0.06), (0.15, 0.13), (0.0, 0.14)], 16, cup, black);
    }
    cable(&mut m, &[Vec3::new(-0.78, 1.80, 0.12), Vec3::new(-0.80, 1.35, 0.46), Vec3::new(-0.52, 1.02, 0.86)], 0.024, black);
    m.add_pillow(Vec3::new(0.085, 0.075, 0.075), 2.4, 4, at(Vec3::new(-0.47, 0.99, 0.89)), black);

    // the ground it has been standing in since before there was one
    let mut d = Dice::new(12);
    for i in 0..7 {
        let a = i as f32 / 7.0 * TAU + 0.3;
        let r = d.range(0.16, 0.34);
        stone(&mut m, Vec3::new(r, r * 0.62, r * 0.9), 9, 0.7, 90 + i, put(a.cos() * 0.78, 0.04, a.sin() * 0.68 + 0.08, turn_y(d.range(0.0, 360.0))), deep);
    }
    ground_shade(&mut m, 0, 0.7, 0.35);
    m
}

/// Its eyes, half shut, and the light on the headset. Out when it has said what it had to say.
pub fn moai_live(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let o: Vec<Vec2> = (0..=8).map(|i| PI + i as f32 / 8.0 * PI).map(|a| Vec2::new(a.cos() * 0.105, a.sin() * 0.085)).collect();
    for (x, y) in [(-0.285f32, 1.92f32), (0.285, 1.96)] {
        m.add_extrude(&o, 0.03, 0.0, put(x, y, 0.612, turn_x(-4.0)), p.glow(0xF3F6D8, Glow::Eye));
    }
    m.add_sphere(0.04, 1, at(Vec3::new(-0.835, 1.98, 0.08)), p.glow(MINT, Glow::Blink));
    m
}

// ------------------------------------------------------------------------------ the microwave

/// How it lies: one corner in the ground.
fn microwave_lie() -> Transform {
    put(0.0, 0.10, 0.0, turn_z(-9.0) * turn_x(-7.0))
}

/// It came down in one piece, and the ground was live. `microwave_live` is what is on inside.
pub fn microwave(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (cream, trim, dark) = (p.lit(0xF3E7C8), p.lit(0x3AA39A), p.lit(DARK));
    let (w, h, z) = (1.44f32, 0.86f32, 0.43f32);
    m.add_extrude(&card(w, h, 0.12), 0.76, 0.05, at(Vec3::new(0.0, h * 0.5, -0.05)), cream);
    // front: a frame round the window, and the panel
    let bar = |m: &mut MeshData, (x0, x1): (f32, f32), (y0, y1): (f32, f32), z0: f32, t: f32, c: Color| {
        m.add_extrude(&card(x1 - x0, y1 - y0, 0.04f32.min((x1 - x0).min(y1 - y0) * 0.4)), t, 0.4 * t.min(0.04), at(Vec3::new((x0 + x1) * 0.5, (y0 + y1) * 0.5, z0 + t * 0.5)), c);
    };
    for (x, y) in [((-0.69, -0.60), (0.05, 0.81)), ((0.24, 0.33), (0.05, 0.81)), ((-0.62, 0.26), (0.74, 0.81)), ((-0.62, 0.26), (0.05, 0.12))] {
        bar(&mut m, x, y, z - 0.12, 0.17, trim);
    }
    bar(&mut m, (0.35, 0.69), (0.05, 0.81), z - 0.10, 0.12, p.lit(0xE4D3AC));
    // the back of the box, seen through it: the dark, when it is off
    m.add_extrude(&card(0.86, 0.64, 0.02), 0.01, 0.0, at(Vec3::new(-0.18, 0.43, z - 0.085)), dark);
    // a handle, the clock's glass, a dial, a grid of buttons
    let hx = 0.285;
    m.add_tube(&[Vec3::new(hx, 0.20, z + 0.04), Vec3::new(hx, 0.22, z + 0.13), Vec3::new(hx, 0.64, z + 0.13), Vec3::new(hx, 0.66, z + 0.04)], &[0.028; 4], 8, HERE, p.lit(STEEL));
    bar(&mut m, (0.385, 0.655), (0.60, 0.75), z + 0.01, 0.03, dark);
    boss(&mut m, Vec3::new(0.52, 0.19, z + 0.01), &[(0.085, 0.0), (0.08, 0.05), (0.0, 0.06)], 14, trim);
    strut(&mut m, Vec3::new(0.52, 0.19, z + 0.075), Vec3::new(0.555, 0.25, z + 0.07), 0.010, cream);
    for j in 0..3 {
        for i in 0..3 {
            let (x, y) = (0.40 + i as f32 * 0.087, 0.335 + j as f32 * 0.082);
            bar(&mut m, (x, x + 0.065), (y, y + 0.055), z + 0.005, 0.03, p.lit(if (i, j) == (2, 0) { 0x8BD66A } else { 0xFFF8E6 }));
        }
    }
    for x in [-0.5, 0.5] {
        m.add_lathe(&[(0.0, -0.10), (0.07, -0.10), (0.09, 0.02), (0.0, 0.02)], 10, at(Vec3::new(x, 0.0, 0.22)), dark);
    }
    for i in 0..5 {
        m.add_extrude(&card(0.035, 0.30, 0.015), 0.012, 0.0, put(0.22 + i as f32 * 0.085, h + 0.001, -0.10, turn_x(-90.0)), dark);
    }
    // a dent from the landing, and how it lies
    m.deform_since(0, |q| q - Vec3::new(0.7, 0.6, 0.0) * (0.17 * (1.0 - q.distance(Vec3::new(-0.74, 0.90, 0.10)) / 0.36).max(0.0)) * Vec3::new(-1.0, 1.0, 1.0));
    set(&mut m, 0, microwave_lie());

    // the crater it made for itself, and the socket in the rock
    let soil = p.lit(0x8E8BB0);
    let mut d = Dice::new(23);
    for i in 0..9 {
        let a = i as f32 / 9.0 * TAU + 0.2;
        let r = d.range(0.15, 0.34);
        stone(&mut m, Vec3::new(r, r * 0.62, r), 9, 0.7, 60 + i, put(a.cos() * 1.02, 0.02, a.sin() * 0.80, turn_y(d.range(0.0, 360.0))), soil);
    }
    stone(&mut m, Vec3::new(0.40, 0.46, 0.34), 11, 0.72, 77, put(1.52, 0.26, 0.20, turn_y(12.0)), soil);
    let sock = Vec3::new(1.50, 0.44, 0.52);
    m.add_extrude(&card(0.24, 0.20, 0.04), 0.05, 0.014, put(sock.x, sock.y, sock.z, turn_x(-10.0)), p.lit(0xFFF8E6));
    m.add_pillow(Vec3::new(0.065, 0.065, 0.06), 3.0, 4, at(sock + Vec3::Z * 0.07), dark);
    cable(&mut m, &[sock + Vec3::Z * 0.12, sock + Vec3::new(0.02, -0.30, 0.34), Vec3::new(1.12, 0.05, 0.86), Vec3::new(0.86, 0.06, 0.40), Vec3::new(0.62, 0.20, -0.30)], 0.030, dark);
    m
}

/// The lamp inside, supper going nowhere, and the time, which nobody has ever set.
pub fn microwave_live(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let z = 0.43;
    // the lit wall behind the window, brightest in the middle
    let mid = Vec3::new(-0.18, 0.43, z - 0.072);
    m.add_sheet((8, 6), HERE, p.glow(0xFFE7A0, Glow::Steady), p.lit(DARK), |u, v| mid + Vec3::new((u - 0.5) * 0.86, (v - 0.5) * 0.64, 0.0));
    let edge = v3(p.glow(0xF7B95E, Glow::Steady));
    m.paint_since(0, |q, _, c| if c.x < 0.05 { c } else { c.lerp(edge, (q.distance(mid) / 0.42).clamp(0.0, 1.0)) });
    let c = Vec3::new(-0.18, 0.21, z - 0.045);
    for (y, r, h, col) in [(0.00, 0.30, 0.018, 0xFFF6DE), (0.045, 0.185, 0.045, 0xC9853A), (0.095, 0.20, 0.022, 0x5FA84A), (0.125, 0.185, 0.030, 0x7A4326), (0.150, 0.195, 0.014, 0xF7CF4E), (0.205, 0.19, 0.075, 0xDE9E4A)] {
        m.add_ball(Vec3::new(r, h, 0.045), 12, 7, at(c + Vec3::Y * y), p.glow(col, Glow::Steady));
    }
    for (x, y) in [(-0.08, 0.255), (0.02, 0.268), (0.09, 0.245)] {
        m.add_ellipsoid(Vec3::new(0.018, 0.009, 0.01), 0, at(c + Vec3::new(x, y, 0.035)), p.glow(0xFFF3CF, Glow::Steady));
    }
    // 12:00. 12:00. 12:00.
    let lit = p.glow(0x9BFFC9, Glow::Blink);
    let mut seg = |x: f32, y: f32, wide: bool| {
        let (a, b) = if wide { (0.034, 0.013) } else { (0.013, 0.036) };
        m.add_extrude(&card(a, b, 0.004), 0.006, 0.0, at(Vec3::new(x, y, z + 0.046)), lit);
    };
    let y = 0.675;
    for (x, on) in [(0.412f32, "bc"), (0.470, "abged"), (0.558, "abcdef"), (0.616, "abcdef")] {
        for g in on.chars() {
            match g {
                'a' => seg(x, y + 0.043, true),
                'g' => seg(x, y, true),
                'd' => seg(x, y - 0.043, true),
                'b' => seg(x + 0.018, y + 0.0215, false),
                'c' => seg(x + 0.018, y - 0.0215, false),
                'e' => seg(x - 0.018, y - 0.0215, false),
                _ => seg(x - 0.018, y + 0.0215, false),
            }
        }
    }
    for dy in [-0.018, 0.018] {
        m.add_extrude(&card(0.014, 0.014, 0.004), 0.006, 0.0, at(Vec3::new(0.514, y + dy, z + 0.046)), lit);
    }
    set(&mut m, 0, microwave_lie());
    m
}

// ------------------------------------------------------------------------------ the cage

const CAGE_R: f32 = 0.92;
/// Half the width of its doorway (radians round the cage).
const DOORWAY: f32 = 0.42;

/// A birdcage for something that was not a bird.
pub fn cage(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (iron, gold, wood) = (p.lit(0x595676), p.lit(GOLD), p.lit(0x8D6A8E));
    m.add_lathe(&[(0.0, -0.3), (1.04, -0.3), (1.08, 0.04), (1.02, 0.16), (0.0, 0.16)], 26, HERE, iron);
    m.add_lathe(&[(0.0, 0.15), (0.90, 0.15), (0.90, 0.19), (0.0, 0.19)], 24, HERE, wood);
    m.add_torus(1.05, 0.045, 28, 6, at(Vec3::Y * 0.10), gold);
    let round = |a: f32, y: f32, r: f32| Vec3::new(a.sin() * r, y, a.cos() * r);
    // the bars run up and over to the crown; over the door they start at its lintel
    let bar = |m: &mut MeshData, a: f32, whole: bool| {
        let mut via: Vec<Vec3> = [(CAGE_R, 1.55), (CAGE_R * 0.93, 1.84), (CAGE_R * 0.68, 2.10), (CAGE_R * 0.32, 2.25), (0.08, 2.30)].map(|(r, y)| round(a, y, r)).to_vec();
        if whole {
            via.insert(0, round(a, 0.14, CAGE_R));
        }
        cable_of(m, &via, 0.034, iron);
    };
    let n = 14;
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU;
        bar(&mut m, a, a.min(TAU - a) > DOORWAY - 0.02);
    }
    for (y, t, gap, c) in [(1.55, 0.05, 0.0, gold), (0.85, 0.034, DOORWAY, iron)] {
        let path: Vec<Vec3> = (0..=30).map(|i| gap + i as f32 / 30.0 * (TAU - 2.0 * gap)).map(|a| round(a, y, CAGE_R)).collect();
        m.add_tube(&path, &[t; 31], 6, HERE, c);
    }
    for s in [-1.0, 1.0] {
        strut(&mut m, round(s * DOORWAY, 0.14, CAGE_R), round(s * DOORWAY, 1.55, CAGE_R), 0.045, iron);
    }
    m.add_lathe(&[(0.0, 2.22), (0.17, 2.24), (0.19, 2.32), (0.08, 2.40), (0.0, 2.42)], 14, HERE, gold);
    m.add_torus(0.14, 0.035, 16, 6, put(0.0, 2.55, 0.0, turn_x(90.0)), gold);
    // a swing, and what is left of lunch
    for s in [-1.0f32, 1.0] {
        strut(&mut m, Vec3::new(s * 0.26, 1.34, -0.30), Vec3::new(s * 0.10, 2.22, -0.05), 0.012, p.lit(0xC9B27C));
    }
    strut(&mut m, Vec3::new(-0.32, 1.34, -0.30), Vec3::new(0.32, 1.34, -0.30), 0.035, wood);
    let q = Vec3::new(0.52, 0.20, 0.42);
    for a in [0.3f32, 2.2, 4.1, 5.4] {
        let o = Vec3::new(a.cos(), 0.0, a.sin());
        m.add_tube(&[q + Vec3::Y * 0.10, q + o * 0.10 + Vec3::Y * 0.09, q + o * 0.20 + Vec3::Y * 0.01], &[0.025, 0.036, 0.008], 6, HERE, p.lit(0xF7D64A));
    }
    ground_shade(&mut m, 0, 0.3, 0.3);
    m
}

/// `cable`, two steps to a span: for a part there are many of.
fn cable_of(m: &mut MeshData, via: &[Vec3], r: f32, c: Color) {
    let path = through(via, 2);
    m.add_tube(&path, &vec![r; path.len()], 6, HERE, c);
}

/// Its door, hung by `cage_hang`, and the padlock, which was never shut.
pub fn cage_door(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (iron, gold) = (p.lit(0x595676), p.lit(GOLD));
    let w = 2.0 * DOORWAY.sin() * CAGE_R;
    // it bows out as the cage does
    let on = |t: f32, y: f32| Vec3::new(t * w, y, 0.08 * (t * PI).sin());
    for y in [0.24, 0.85, 1.46] {
        m.add_tube(&(0..=6).map(|i| on(i as f32 / 6.0, y)).collect::<Vec<_>>(), &[0.036; 7], 6, HERE, iron);
    }
    for t in [0.03, 0.35, 0.65, 0.97] {
        strut(&mut m, on(t, 0.22), on(t, 1.48), 0.034, iron);
    }
    let k = m.mark();
    m.add_pillow(Vec3::new(0.15, 0.13, 0.065), 4.0, 4, HERE, gold);
    boss(&mut m, Vec3::new(0.0, 0.02, 0.06), &[(0.034, 0.0), (0.0, 0.012)], 9, p.lit(DARK));
    m.add_extrude(&[Vec2::new(-0.022, -0.075), Vec2::new(0.022, -0.075), Vec2::new(0.014, 0.0), Vec2::new(-0.014, 0.0)], 0.012, 0.0, at(Vec3::new(0.0, 0.01, 0.068)), p.lit(DARK));
    let shackle: Vec<Vec3> = (0..=8).map(|i| i as f32 / 8.0 * PI).map(|a| Vec3::new(-a.cos() * 0.085, 0.16 + a.sin() * 0.10 + if a > 2.0 { 0.03 } else { -0.05 }, 0.0)).collect();
    m.add_tube(&shackle, &[0.022; 9], 6, HERE, p.lit(STEEL));
    let c = on(1.0, 0.83) + Vec3::Z * 0.10;
    set(&mut m, k, put(c.x, c.y, c.z, turn_z(-13.0)));
    m
}

/// The cage's door on its hinge, `deg` open.
pub fn cage_hang(deg: f32) -> Transform {
    Transform::from_xyz(-DOORWAY.sin() * CAGE_R, 0.0, DOORWAY.cos() * CAGE_R).with_rotation(turn_y(-deg))
}

/// The suit inside, sitting against the back bars the way it was left. Still warm. Its helmet
/// goes on at `cage_helmet`.
pub fn cage_suit(p: &Paints, suit: Color, trim: Color) -> MeshData {
    let mut m = MeshData::new();
    m.add_pillow(Vec3::new(0.27, 0.32, 0.20), 2.8, 6, put(0.0, 0.50, -0.42, turn_x(-14.0) * turn_z(5.0)), suit);
    m.add_torus(0.19, 0.045, 16, 6, put(0.02, 0.80, -0.47, turn_x(-14.0)), trim);
    for s in [-1.0f32, 1.0] {
        // arms, dropped; legs, out in front, toes up
        m.add_tube(&through(&[Vec3::new(s * 0.24, 0.68, -0.44), Vec3::new(s * 0.42, 0.44, -0.30), Vec3::new(s * 0.44, 0.26, 0.02)], 3), &[0.095; 7], 9, HERE, suit);
        m.add_pillow(Vec3::new(0.085, 0.07, 0.11), 2.6, 4, at(Vec3::new(s * 0.45, 0.25, 0.10)), trim);
        m.add_tube(&through(&[Vec3::new(s * 0.14, 0.31, -0.32), Vec3::new(s * 0.21, 0.36, 0.06), Vec3::new(s * 0.27, 0.29, 0.38)], 3), &[0.12; 7], 9, HERE, suit);
        m.add_pillow(Vec3::new(0.115, 0.17, 0.10), 2.8, 4, put(s * 0.29, 0.36, 0.52, turn_x(-14.0) * turn_y(s * 16.0)), trim);
    }
    // the warmth
    m.add_ball(Vec3::new(0.10, 0.09, 0.012), 12, 7, put(0.005, 0.56, -0.215, turn_x(-14.0)), p.glow(0xFFD9A0, Glow::Breathe));
    ground_shade(&mut m, 0, 0.5, 0.25);
    m
}
pub fn cage_helmet() -> Transform {
    put(0.07, 1.08, -0.42, turn_z(-17.0) * turn_x(16.0) * turn_y(180.0))
}

// ------------------------------------------------------------------------------ the way out

/// Half across the landing pad.
pub const PAD_R: f32 = 2.7;

/// A landing pad: twelve sides, lamps pointing at the middle of it, three arms that hold the
/// ring (`pad_ring`) up by not touching it.
pub fn pad(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (hull, dim, dark, gold) = (p.lit(0xEFEDE6), p.lit(0xBFC2D8), p.lit(0x3A3F66), p.lit(GOLD));
    let sides = |r: f32| -> Vec<Vec2> { circle(12, r, r) };
    slab(&mut m, &sides(PAD_R), 1.0, 0.0, -0.42, dim);
    slab(&mut m, &sides(PAD_R), 0.10, 0.045, 0.10, hull);
    slab(&mut m, &sides(PAD_R - 0.32), 0.04, 0.0, 0.142, dark);
    slab(&mut m, &sides(1.24), 0.05, 0.02, 0.150, hull);
    slab(&mut m, &sides(1.08), 0.05, 0.0, 0.158, dark);
    // ticks round the rim, in blue: nothing here will hurt you
    for i in 0..24 {
        let a = (i as f32 + 0.5) / 24.0 * TAU;
        let tf = Transform::from_rotation(Quat::from_rotation_y(a)) * put(0.0, 0.153, PAD_R - 0.20, turn_x(-90.0));
        print(&mut m, &[Vec2::new(-0.17, -0.09), Vec2::new(0.03, -0.09), Vec2::new(0.17, 0.09), Vec2::new(-0.03, 0.09)], tf, p.lit(BLUE));
    }
    for i in 0..3 {
        let k = m.mark();
        m.add_pillow(Vec3::new(0.34, 0.26, 0.40), 4.5, 6, at(Vec3::new(0.0, 0.14, PAD_R - 0.12)), hull);
        let path = through(&[Vec3::new(0.0, 0.2, PAD_R - 0.05), Vec3::new(0.0, 1.05, PAD_R + 0.14), Vec3::new(0.0, 1.95, PAD_R - 0.16), Vec3::new(0.0, 2.42, PAD_R - 0.62)], 4);
        let radii: Vec<f32> = (0..path.len()).map(|i| 0.21 - 0.13 * i as f32 / (path.len() - 1) as f32).collect();
        m.add_tube(&path, &radii, 10, HERE, hull);
        m.add_lathe(&[(0.20, 0.0), (0.245, 0.02), (0.245, 0.12), (0.20, 0.14)], 14, put(0.0, 0.62, PAD_R + 0.055, turn_x(9.0)), gold);
        m.add_sphere(0.115, 2, at(Vec3::new(0.0, 2.44, PAD_R - 0.66)), p.glow(MINT, Glow::Breathe));
        set(&mut m, k, Transform::from_rotation(turn_y(i as f32 * 120.0 + 30.0)));
    }
    // two chevrons a side, all saying: here
    for i in 0..6 {
        for (j, r) in [2.18f32, 1.76].into_iter().enumerate() {
            let w = 0.46 - 0.10 * j as f32;
            let o = [Vec2::new(0.0, 0.0), Vec2::new(w, 0.24), Vec2::new(w, 0.42), Vec2::new(0.0, 0.18), Vec2::new(-w, 0.42), Vec2::new(-w, 0.24)];
            let tf = Transform::from_rotation(turn_y(i as f32 * 60.0)) * put(0.0, 0.168, r - 0.14, turn_x(-90.0) * turn_z(180.0));
            print(&mut m, &o, tf, p.glow(if j == 1 { 0xE4FFF6 } else { MINT }, Glow::Breathe));
        }
    }
    turtle_badge(&mut m, 0.86, put(0.0, 0.20, 0.0, turn_x(-90.0)), p.lit(0x62B95C), p.lit(0xA9D574), p.lit(0x2C5A3A));
    m
}

/// The ring, lying level at its own origin. It turns.
pub fn pad_ring(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (hull, dark) = (p.lit(0xF4F1EA), p.lit(0x3A3F66));
    let r = 1.62;
    // six segments of casing over a hoop of light
    m.add_torus(r, 0.12, 48, 8, HERE, p.glow(0xB9FFEA, Glow::Steady));
    for i in 0..6 {
        let mid = i as f32 / 6.0 * TAU;
        let path: Vec<Vec3> = (0..=5).map(|k| mid - 0.29 + k as f32 * 0.116).map(|a| Vec3::new(a.cos() * r, 0.0, a.sin() * r)).collect();
        let k = m.mark();
        m.add_tube(&path, &[0.19, 0.215, 0.22, 0.22, 0.215, 0.19], 10, HERE, hull);
        m.deform_since(k, |q| Vec3::new(q.x, q.y * 0.72, q.z));
        // a window in the top of each
        let c = Vec3::new(mid.cos() * r, 0.145, mid.sin() * r);
        m.add_pillow(Vec3::new(0.09, 0.03, 0.20), 4.0, 4, Transform::from_translation(c).with_rotation(Quat::from_rotation_y(-mid)), if i % 2 == 0 { p.glow(MINT, Glow::Blink) } else { dark });
    }
    m
}

// ------------------------------------------------------------------------------ the charge ring

/// One of the posts round a charge ring. Lit, it has had its share.
pub fn post(p: &Paints, lit: bool) -> MeshData {
    let mut m = MeshData::new();
    m.add_lathe(&[(0.0, -0.4), (0.27, -0.4), (0.25, 0.10), (0.17, 0.30), (0.20, 0.36), (0.20, 0.42), (0.0, 0.42)], 8, HERE, p.lit(0x8E88B4));
    m.add_lathe(&[(0.19, 0.36), (0.225, 0.37), (0.225, 0.41), (0.19, 0.42)], 8, HERE, p.lit(0x55507C));
    let glass = if lit { p.glow(0xC8FFF2, Glow::Steady) } else { p.lit(0x2F5F74) };
    m.add_lathe(&[(0.0, 0.40), (0.13, 0.42), (0.155, 0.52), (0.10, 0.64), (0.0, 0.68)], 10, HERE, glass);
    if !lit {
        m.add_ellipsoid(Vec3::new(0.03, 0.045, 0.02), 1, at(Vec3::new(-0.05, 0.56, 0.115)), p.lit(0xA9DBF0));
    }
    ground_shade(&mut m, 0, 0.3, 0.35);
    m
}

/// What hangs over the middle of the ring: a spark waiting for company.
pub fn spark(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (a, b) = (p.glow(0xEFFFFB, Glow::Steady), p.glow(0x6FE3CC, Glow::Steady));
    // a long four-sided cut stone
    let (top, low) = (Vec3::Y * 0.46, Vec3::NEG_Y * 0.40);
    for i in 0..4 {
        let side = |k: usize| Vec3::new((k as f32 / 4.0 * TAU).cos(), 0.0, (k as f32 / 4.0 * TAU).sin()) * 0.21;
        let (l, r) = (side(i), side(i + 1));
        m.add_facet([l, top, r], if i % 2 == 0 { a } else { b });
        m.add_facet([r, low, l], if i % 2 == 0 { b } else { a });
    }
    m
}

// ------------------------------------------------------------------------------ things to break

/// A supply canister, dropped from a height, in one of three liveries.
pub fn canister(p: &Paints, livery: usize) -> MeshData {
    let mut m = MeshData::new();
    let (body, band, lean) = [(0xF3EAD6, 0x3B6FD4, 18.0), (0x5BC0AE, 0xF7ECD2, -34.0), (0xF2C75A, 0x5A4A9C, 52.0)][livery % 3];
    let (body, band, steel) = (p.lit(body), p.lit(band), p.lit(STEEL));
    m.add_lathe(&[(0.0, 0.0), (0.27, 0.0), (0.32, 0.03), (0.325, 0.09), (0.30, 0.12), (0.335, 0.18), (0.345, 0.32), (0.335, 0.46), (0.30, 0.52), (0.32, 0.55), (0.315, 0.60), (0.24, 0.65), (0.0, 0.66)], 18, HERE, body);
    m.add_lathe(&[(0.336, 0.24), (0.352, 0.25), (0.355, 0.32), (0.352, 0.39), (0.336, 0.40)], 18, HERE, band);
    // the cap, and a handle that has been knocked over
    m.add_lathe(&[(0.0, 0.64), (0.15, 0.64), (0.15, 0.71), (0.12, 0.73), (0.0, 0.73)], 12, HERE, steel);
    let bail: Vec<Vec3> = (0..=8).map(|i| i as f32 / 8.0 * PI).map(|a| Vec3::new(a.cos() * 0.20, a.sin() * 0.19, 0.0)).collect();
    m.add_tube(&bail, &[0.026; 9], 6, put(0.0, 0.62, 0.0, turn_x(lean)), steel);
    // a label: somebody's turtle, or a star
    let face = Transform::from_xyz(0.0, 0.32, 0.345);
    match livery % 3 {
        0 => turtle_badge(&mut m, 0.105, face, p.lit(0x62B95C), p.lit(0xA9D574), p.lit(0x2C5A3A)),
        1 => m.add_extrude(&star(5, 0.085, 0.45), 0.03, 0.006, face, p.lit(GOLD)),
        _ => m.add_extrude(&star(4, 0.09, 0.36), 0.03, 0.006, face, p.lit(CREAM)),
    }
    ground_shade(&mut m, 0, 0.3, 0.35);
    m
}

/// A moon jar with a cloth tied over it.
pub fn jar(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    m.add_lathe(&[(0.0, 0.0), (0.16, 0.0), (0.19, 0.03), (0.30, 0.16), (0.345, 0.32), (0.31, 0.46), (0.21, 0.56), (0.0, 0.58)], 20, HERE, p.lit(0xF1EEF7));
    let lo = v3(p.lit(0xB9B3D6));
    m.paint_since(0, |q, _, c| c.lerp(lo, (1.0 - q.y / 0.22).clamp(0.0, 1.0) * 0.8));
    // a new moon brushed on the front
    let arc = |from: f32, to: f32, n: usize| (0..=n).map(move |i| (from + (to - from) * i as f32 / n as f32) * PI);
    let mut o: Vec<Vec2> = arc(-0.62, 0.62, 10).map(|a| Vec2::new(a.cos(), a.sin()) * 0.115).collect();
    o.extend(arc(0.5, -0.5, 8).map(|a| Vec2::new(-0.042 + a.cos() * 0.088, a.sin() * 0.096)));
    m.add_extrude(&o, 0.02, 0.0, at(Vec3::new(0.0, 0.33, 0.342)), p.lit(0x6F7BC8));
    let k = m.mark();
    m.add_lathe(&[(0.23, 0.54), (0.31, 0.50), (0.24, 0.575), (0.205, 0.59), (0.23, 0.63), (0.20, 0.685), (0.0, 0.70)], 24, HERE, p.lit(0x7E8FE0));
    m.deform_since(k, |q| {
        // the skirt of the cloth, in frills
        let a = q.z.atan2(q.x) * 6.0;
        let skirt = ((0.58 - q.y) / 0.08).clamp(0.0, 1.0);
        let f = 1.0 + 0.13 * skirt * a.sin();
        Vec3::new(q.x * f, q.y + 0.035 * skirt * a.cos(), q.z * f)
    });
    m.add_torus(0.212, 0.026, 18, 5, at(Vec3::Y * 0.592), p.lit(GOLD));
    m
}

/// The silver one. You will know it when you see it.
pub fn silver(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    // chrome, the way a sign painter does it: ground, a hard horizon, a glare, sky
    let (sky, line, low, hot) = (0xB4C6EA, 0x3F4C7C, 0x8C9FCE, 0xFFFFFF);
    let bands: [(&[(f32, f32)], u32); 6] = [
        (&[(0.0, 0.0), (0.18, 0.0), (0.21, 0.03), (0.30, 0.12)], low),
        (&[(0.30, 0.12), (0.34, 0.17), (0.365, 0.23)], line),
        (&[(0.365, 0.23), (0.39, 0.33), (0.385, 0.41)], hot),
        (&[(0.385, 0.41), (0.35, 0.51), (0.30, 0.565)], sky),
        (&[(0.30, 0.565), (0.24, 0.62), (0.20, 0.66)], hot),
        (&[(0.20, 0.66), (0.24, 0.72), (0.25, 0.76), (0.0, 0.77)], sky),
    ];
    for (profile, c) in bands {
        m.add_lathe(profile, 26, HERE, p.lit(c));
    }
    m.add_torus(0.215, 0.034, 20, 6, at(Vec3::Y * 0.665), p.lit(GOLD));
    m.add_extrude(&star(5, 0.15, 0.46), 0.05, 0.014, at(Vec3::new(0.0, 0.35, 0.385)), p.lit(GOLD));
    m.add_sphere(0.075, 2, at(Vec3::Y * 0.80), p.lit(GOLD));
    m
}

/// The glints that go round it.
pub fn glints(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    for (i, (a, y, r, s)) in [(0.2f32, 0.86f32, 0.36f32, 0.13f32), (2.1, 0.55, 0.52, 0.10), (3.9, 0.98, 0.30, 0.085), (5.2, 0.26, 0.54, 0.09)].into_iter().enumerate() {
        // crossed, so there is a star to see from any side
        for t in [0.0, 90.0] {
            let tf = put(a.cos() * r, y, a.sin() * r, turn_y(t + a.to_degrees()));
            m.add_extrude(&star(4, s, 0.20), 0.010, 0.0, tf, p.glow(if i % 2 == 0 { 0xFFFFFF } else { 0xD5E6FF }, Glow::Breathe));
        }
    }
    m
}

// ------------------------------------------------------------------------------ light

/// A shaft of light standing on the ground, open at both ends: `c` is its colour, and it thins
/// out to nothing at the top.
pub fn shaft(c: Color, r: f32, h: f32) -> MeshData {
    let mut m = MeshData::new();
    const ROUND: usize = 14;
    let rings = [0.0f32, 0.06, 0.2, 0.38, 0.6, 0.8, 1.0];
    let out = |i: usize| Vec3::new((i as f32 / ROUND as f32 * TAU).cos(), 0.0, (i as f32 / ROUND as f32 * TAU).sin());
    let on = |t: f32, i: usize| out(i) * r * (1.0 + 0.35 * t) + Vec3::Y * h * t;
    // up quickly, and most of it gone by half way: a tall one is seen over the horizon by its foot,
    // and its head is only in the way of the sky
    let bright = |t: f32| (t / 0.06).min(1.0) * (1.0 - t).powf(3.2);
    for w in rings.windows(2) {
        for i in 0..ROUND {
            let k = m.mark();
            m.push(&[on(w[0], i), on(w[1], i), on(w[1], i + 1), on(w[0], i + 1)], &[out(i), out(i), out(i + 1), out(i + 1)], &[0, 1, 2, 0, 2, 3], HERE, c);
            m.fade_since(k, |n| bright(w[usize::from(n == 1 || n == 2)]));
        }
    }
    m
}

/// Every model, put together as it stands, for the contact sheet.
#[allow(dead_code)]
pub fn sheet(p: &Paints) -> Vec<(&'static str, MeshData)> {
    let whole = |parts: Vec<(MeshData, Transform)>| {
        let mut m = MeshData::new();
        for (q, tf) in parts {
            m.append(&q, tf);
        }
        m
    };
    let (a, b, c) = (chest(p, false), chest(p, false), chest(p, true));
    let ajar = at(HINGE) * Transform::from_rotation(turn_x(-104.0)) * at(-HINGE);
    vec![
        ("chest", whole(vec![(a.hull, HERE), (a.lid, HERE), (a.seam, HERE)])),
        ("opened", whole(vec![(b.hull, HERE), (b.lid, ajar), (treasure(p), HERE)])),
        ("cache", whole(vec![(c.hull, HERE), (c.lid, HERE), (c.seam, HERE)])),
        ("shady", whole(vec![(shady(p), HERE), (shady_head(p, p.lit(GOLD)), at(SHADY_NECK)), (shady_goods(p, 0), HERE), (shady_goods(p, 1), HERE), (shady_goods(p, 2), HERE)])),
        ("greed", whole(vec![(greed(p), HERE), (greed_paw(p), at(PAW)), (greed_live(p), HERE)])),
        ("magnet", whole(vec![(magnet(p), HERE), (magnet_live(p), HERE), (magnet_swarm(p), HERE)])),
        ("moai", whole(vec![(moai(p), HERE), (moai_live(p), HERE)])),
        ("microwave", whole(vec![(microwave(p), HERE), (microwave_live(p), HERE)])),
        ("cage", whole(vec![(cage(p), HERE), (cage_door(p), cage_hang(0.0)), (cage_suit(p, p.lit(0xF08A3C), p.lit(CREAM)), HERE)])),
        ("teleporter", whole(vec![(pad(p), HERE), (pad_ring(p), at(Vec3::Y * 2.45))])),
        ("post", whole(vec![(post(p, false), at(Vec3::X * -0.5)), (post(p, true), at(Vec3::X * 0.5)), (spark(p), at(Vec3::Y * 1.2))])),
        ("can", whole(vec![(canister(p, 0), at(Vec3::X * -0.9)), (canister(p, 1), HERE), (canister(p, 2), at(Vec3::X * 0.9))])),
        ("jar", whole(vec![(jar(p), at(Vec3::X * -0.5)), (silver(p), at(Vec3::X * 0.5)), (glints(p), at(Vec3::X * 0.5))])),
    ]
}
