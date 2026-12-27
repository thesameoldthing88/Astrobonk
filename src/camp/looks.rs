//! WHAT STANDS AT THE CAMP: the models. All of it came down with the ship, was found lying about,
//! or was won. Each stands on its own feet with its front to +Z; what hangs between two places is
//! `wires`.

use crate::meshkit::{at, MeshData};
use crate::scenery::kit::*;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const HULL: u32 = 0xF1EEE6;
const STEEL: u32 = 0x9FA3BC;
const STEEL_DARK: u32 = 0x5E6284;
const CHAR: u32 = 0x3B3648;
const GOLD: u32 = 0xEFC04A;
const CREAM: u32 = 0xF7ECD2;
const BUTTER: u32 = 0xF3CC5E;
const CORAL: u32 = 0xF0705C;
const MINT: u32 = 0x5CCBB0;
const MINT_LOW: u32 = 0x3DA18F;
const PINK: u32 = 0xF58FB4;
const BLUE: u32 = 0x3B6FD4;
const WOOD: u32 = 0xC99462;
const WOOD_DARK: u32 = 0x8E5F42;
const STONE: u32 = 0xA9A8C8;
const LEAF: u32 = 0x4FA25C;

/// Two paints in stripes, `n` of them to a unit of `along`.
fn stripes(m: &mut MeshData, since: usize, n: f32, b: Color, along: impl Fn(Vec3) -> f32) {
    let b = v3(b);
    m.paint_faces_since(since, |c, _, col| {
        if ((along(c) * n).floor() as i32).rem_euclid(2) == 0 {
            col
        } else {
            b * if col.x + col.y + col.z < 1.1 { 0.86 } else { 1.0 }
        }
    });
}

/// The stone he sits on: flat on top, [`crate::milo::SEAT`] over the ground, and as wide as a sofa.
/// On the back of it he keeps count: a scratch for every time he has woken up here.
pub fn slab(p: &Paints, times: u32) -> MeshData {
    let mut m = MeshData::new();
    stone(&mut m, Vec3::new(0.80, 0.46, 0.60), 13, 0.5, 23, at(Vec3::Y * 0.12), p.rock(STONE));
    let top = crate::milo::SEAT;
    m.deform_since(0, |q| Vec3::new(q.x, if q.y > top { top + (q.y - top) * 0.06 } else { q.y }, q.z));
    m.paint_since(0, |q, n, c| if n.y > 0.8 && q.y > top - 0.05 { c * 1.10 } else { c });
    // (they lie on top, where he has them behind him, in fives)
    let chalk = p.lit(0xF3F1FF);
    for i in 0..times.min(45) {
        let (five, k) = (i / 5, i % 5);
        let (x, z) = (-0.42 + (five % 3) as f32 * 0.30, -0.10 - (five / 3) as f32 * 0.17);
        let y = top + 0.022;
        let lean = 0.012 * wobble(Vec3::new(i as f32 * 1.7, 0.0, 3.0));
        let (a, b) = if k < 4 {
            let x = x + k as f32 * 0.045;
            (Vec3::new(x + lean, y, z - 0.055), Vec3::new(x - lean, y, z + 0.055))
        } else {
            (Vec3::new(x - 0.035, y, z + 0.04), Vec3::new(x + 0.17, y, z - 0.035))
        };
        strut(&mut m, a, b, 0.0085, chalk);
    }
    m
}

/// One astronaut, one turtle, and some distance between them. He is no great draughtsman.
fn distance(m: &mut MeshData, p: &Paints, tf: Transform) {
    let chalk = p.lit(0xF3F1FF);
    let mut line = |pts: &[(f32, f32)], r: f32| {
        let path: Vec<Vec3> = pts.iter().enumerate().map(|(i, (x, y))| Vec3::new(*x, *y, 0.0) + 0.004 * Vec3::new(wobble(Vec3::new(i as f32 * 2.1, *x * 9.0, 1.0)), wobble(Vec3::new(*y * 9.0, i as f32 * 1.7, 5.0)), 0.0)).collect();
        m.add_tube(&path, &vec![r; path.len()], 5, tf, chalk);
    };
    let round = |mid: (f32, f32), r: (f32, f32), from: f32, to: f32| -> Vec<(f32, f32)> {
        (0..=16).map(|i| (from + (to - from) * i as f32 / 16.0).to_radians()).map(|a| (mid.0 + r.0 * a.cos(), mid.1 + r.1 * a.sin())).collect()
    };
    const R: f32 = 0.0085;
    // him: mostly helmet
    line(&round((-0.54, 0.20), (0.115, 0.11), 100.0, 468.0), R);
    line(&round((-0.525, 0.195), (0.068, 0.055), 20.0, 380.0), R * 0.8);
    line(&[(-0.60, 0.30), (-0.625, 0.40)], R);
    line(&round((-0.627, 0.415), (0.012, 0.012), 0.0, 360.0), R);
    line(&[(-0.58, 0.09), (-0.60, -0.08), (-0.485, -0.085), (-0.495, 0.09)], R);
    line(&[(-0.575, -0.08), (-0.585, -0.19), (-0.555, -0.195)], R);
    line(&[(-0.51, -0.085), (-0.505, -0.19), (-0.47, -0.195)], R);
    // (he waves)
    line(&[(-0.495, 0.05), (-0.41, 0.10), (-0.385, 0.19)], R);
    // the way there, which goes up and down
    for i in 0..11 {
        let x = |k: f32| -0.32 + 0.062 * k;
        let y = |k: f32| 0.02 + 0.085 * (k * 0.72).sin();
        let (a, b) = (i as f32, i as f32 + 0.52);
        line(&[(x(a), y(a)), (x((a + b) * 0.5), y((a + b) * 0.5)), (x(b), y(b))], R * 0.85);
    }
    // and there
    line(&round((0.57, -0.02), (0.145, 0.135), 0.0, 180.0), R);
    line(&[(0.415, -0.02), (0.73, -0.025)], R);
    line(&[(0.51, -0.015), (0.535, 0.055), (0.605, 0.06), (0.635, -0.015)], R * 0.8);
    line(&[(0.535, 0.055), (0.52, 0.10)], R * 0.8);
    line(&[(0.605, 0.06), (0.62, 0.10)], R * 0.8);
    line(&round((0.375, 0.035), (0.05, 0.043), -60.0, 250.0), R);
    line(&[(0.352, 0.045), (0.351, 0.047)], R * 1.2);
    line(&[(0.47, -0.02), (0.465, -0.075), (0.50, -0.075), (0.505, -0.02)], R);
    line(&[(0.63, -0.02), (0.635, -0.075), (0.67, -0.075), (0.665, -0.02)], R);
}

/// A locker out of the ship, strapped down. The books in it are the tomes he owns; where one is
/// missing there is a gap, or something else that wants to stand somewhere.
pub fn shelf(p: &Paints, books: &[u32], of: usize) -> MeshData {
    let mut m = MeshData::new();
    let (hull, dim, steel) = (p.lit(HULL), p.lit(0xC4C5D6), p.lit(STEEL));
    let (w, h, d) = (0.86f32, 1.56f32, 0.24f32);
    let ident = Transform::IDENTITY;
    let k = m.mark();
    for s in [-1.0f32, 1.0] {
        m.add_pillow(Vec3::new(0.045, h * 0.5, d), 9.0, 3, at(Vec3::new(w * s, h * 0.5 + 0.12, 0.0)), hull);
    }
    m.add_pillow(Vec3::new(w, h * 0.5, 0.03), 9.0, 3, at(Vec3::new(0.0, h * 0.5 + 0.12, -d + 0.03)), p.lit(0x4A5490));
    for i in 0..4 {
        let y = 0.14 + i as f32 * h / 3.0;
        m.add_pillow(Vec3::new(w + 0.02, 0.035, d + 0.01), 9.0, 3, at(Vec3::new(0.0, y, 0.0)), if i == 3 { hull } else { dim });
    }
    // it has a stripe, like everything that flew
    m.add_pillow(Vec3::new(w + 0.03, 0.05, d + 0.015), 9.0, 3, at(Vec3::new(0.0, h + 0.05, 0.0)), p.lit(BLUE));
    // a foot, and three books in place of the other
    m.add_pillow(Vec3::new(0.10, 0.07, 0.16), 6.0, 3, at(Vec3::new(-w + 0.12, 0.06, 0.0)), steel);
    for (i, c) in [0x8C5AA8u32, 0x3E7C6A, 0xB9534C].into_iter().enumerate() {
        m.add_pillow(Vec3::new(0.16, 0.022, 0.12), 8.0, 2, put(w - 0.14, 0.02 + i as f32 * 0.045, 0.0, turn_y(i as f32 * 13.0 - 9.0)), p.lit(c));
    }
    // the books: every place is there, whoever stands in it
    let row = of.div_ceil(3).max(1);
    let mut dice = Dice::new(77);
    for i in 0..of {
        let (r, c) = (i / row, i % row);
        let floor = 0.175 + (2 - r) as f32 * h / 3.0;
        let x = -w + 0.13 + (c as f32 + 0.5) * (1.72 - 0.26) / row as f32;
        let (tall, thick, tip) = (dice.range(0.30, 0.40), (0.62 / row as f32).min(0.062), dice.range(-5.0, 5.0));
        let odd = dice.unit();
        if let Some(hex) = books.get(i) {
            let tf = put(x, floor + tall * 0.5, 0.05 + 0.03 * odd, turn_z(tip * 0.5));
            let k = m.mark();
            m.add_pillow(Vec3::new(thick, tall * 0.5, 0.145), 7.0, 3, ident, p.lit(*hex));
            m.add_pillow(Vec3::new(thick * 0.74, tall * 0.47, 0.150), 9.0, 2, at(Vec3::new(0.0, 0.0, -0.012)), p.lit(CREAM));
            m.add_pillow(Vec3::new(thick * 1.03, 0.012, 0.148), 9.0, 2, at(Vec3::new(0.0, tall * 0.28, 0.002)), p.lit(GOLD));
            m.add_pillow(Vec3::new(thick * 1.03, 0.012, 0.148), 9.0, 2, at(Vec3::new(0.0, -tall * 0.30, 0.002)), p.lit(GOLD));
            m.deform_since(k, |q| tf.transform_point(q));
        } else if i == of - 2 {
            // (a jar with a candle in it, until somebody wants the room)
            m.add_lathe(&[(0.0, 0.0), (0.07, 0.0), (0.075, 0.02), (0.075, 0.14), (0.06, 0.165), (0.065, 0.18)], 12, at(Vec3::new(x, floor, 0.06)), p.lit(0xBFE3EC));
            m.add_ball(Vec3::new(0.022, 0.042, 0.022), 6, 5, at(Vec3::new(x, floor + 0.20, 0.06)), p.glow(0xFFC46A, Glow::Flicker));
        }
    }
    // two belts, because everything in here has flown through the cabin once
    for (y, c) in [(0.62, CORAL), (1.16, BUTTER)] {
        let k = m.mark();
        m.add_sheet((14, 1), ident, p.lit(c), p.lit(c), |u, v| {
            let x = (u - 0.5) * 2.0 * (w + 0.05);
            let round = (1.0 - (x / (w + 0.05)).abs().powi(8)).max(0.0);
            Vec3::new(x, y + (v - 0.5) * 0.075 - 0.02 * (u * PI).sin(), (d + 0.04) * round + 0.012 * (u * 19.0).sin())
        });
        let _ = k;
        m.add_pillow(Vec3::new(0.055, 0.055, 0.02), 6.0, 3, at(Vec3::new(0.16, y - 0.02, d + 0.05)), steel);
        m.add_pillow(Vec3::new(0.03, 0.026, 0.024), 6.0, 2, at(Vec3::new(0.16, y - 0.02, d + 0.054)), p.lit(CHAR));
    }
    // and on the back of it, where nobody looks, in chalk, what this is all about
    distance(&mut m, p, at(Vec3::new(0.0, h * 0.5 + 0.14, -d - 0.006)).with_rotation(turn_y(180.0)));
    // it has settled a little
    m.deform_since(k, |q| turn_z(-2.2) * turn_x(-3.0) * q);
    ground_shade(&mut m, 0, 0.4, 0.35);
    m
}

/// A box with the turtle on it, for whatever wants to stand higher.
fn crate_of(m: &mut MeshData, p: &Paints, half: Vec3, tf: Transform) {
    let k = m.mark();
    let (wood, dark) = (p.lit(WOOD), p.lit(WOOD_DARK));
    m.add_pillow(half * 0.95, 9.0, 3, Transform::IDENTITY, dark);
    let n = 4;
    for f in 0..4 {
        let turn = turn_y(f as f32 * 90.0);
        let (wide, deep) = if f % 2 == 0 { (half.x, half.z) } else { (half.z, half.x) };
        for i in 0..n {
            let y = -half.y + (i as f32 + 0.5) * half.y * 2.0 / n as f32;
            let jut = 0.004 * wobble(Vec3::new(f as f32, i as f32, 1.0) * 3.3);
            m.add_pillow(Vec3::new(wide * 0.985, half.y / n as f32 * 0.90, 0.018), 9.0, 2, Transform::from_rotation(turn) * put(0.0, y, deep + jut, turn_z(0.6 * wobble(Vec3::new(i as f32, f as f32, 2.0)))), wood);
        }
        for s in [-1.0f32, 1.0] {
            m.add_pillow(Vec3::new(0.05, half.y * 1.0, 0.022), 9.0, 2, Transform::from_rotation(turn) * at(Vec3::new((wide - 0.045) * s, 0.0, deep + 0.022)), dark);
        }
    }
    m.add_pillow(Vec3::new(half.x, 0.022, half.z), 9.0, 2, at(Vec3::Y * half.y), wood);
    m.deform_since(k, |q| tf.transform_point(q));
}

/// The television's body half extents, where the glass is in the front of it, and how high it stands.
pub const BODY: Vec3 = Vec3::new(0.62, 0.46, 0.36);
pub const GLASS: Vec2 = Vec2::new(0.425, 0.327);
/// The middle of the glass, over the foot of the crate.
pub const PICTURE: Vec3 = Vec3::new(-0.09, 0.60 + 0.055 + 0.46, 0.395);
/// It leans back a little on whatever that is under it.
pub const LEANS: f32 = -5.0;

/// The set, the same one as on the title (`turtle::tube`), on a crate.
pub fn television(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (mint, low, deep, steel) = (p.lit(MINT), p.lit(MINT_LOW), p.lit(0x2C7F78), p.lit(0xD9DEE8));
    crate_of(&mut m, p, Vec3::new(0.56, 0.29, 0.40), put(0.0, 0.30, 0.0, turn_y(-4.0)));
    turtle_badge(&mut m, 0.17, put(-0.02, 0.29, 0.455, turn_y(-4.0)), p.lit(0x3E9A54), p.lit(0x5CB862), p.lit(0x1F5236));
    let set = Transform::from_translation(Vec3::Y * 0.60) * Transform::from_rotation(turn_x(LEANS));
    let k = m.mark();
    let mid = Vec3::Y * (0.055 + BODY.y);
    // feet, body, and the tube's bottom sticking out behind
    for (x, z) in [(-0.40, 0.22), (0.40, 0.22), (-0.36, -0.2), (0.36, -0.2)] {
        m.add_lathe(&[(0.0, 0.0), (0.045, 0.0), (0.06, 0.07), (0.0, 0.08)], 8, at(Vec3::new(x, 0.0, z)), p.lit(CHAR));
    }
    let b = m.mark();
    m.add_pillow(BODY, 6.5, 7, at(mid), mint);
    let (lit, dim) = (v3(mint) * 1.12, v3(low));
    m.paint_since(b, |q, n, c| if n.y > 0.75 { lit } else if q.y < mid.y - BODY.y * 0.62 { dim } else { c });
    m.add_lathe(&[(0.0, 0.0), (0.36, 0.0), (0.30, 0.14), (0.16, 0.24), (0.0, 0.25)], 14, at(mid + Vec3::NEG_Z * (BODY.z - 0.03)).with_rotation(turn_x(-90.0)).with_scale(Vec3::new(1.25, 1.0, 1.0)), low);
    // the mask round the glass
    let g = Vec3::new(PICTURE.x, mid.y, BODY.z);
    // (whoever sits before it has it all round the picture: corners, and not cut-off ones)
    m.add_extrude(&round_card(GLASS * 2.0 + 0.125, 0.115), 0.05, 0.018, at(g + Vec3::Z * 0.002), p.lit(0x3A3A66));
    m.add_extrude(&round_card(GLASS * 2.0 + 0.055, 0.10), 0.02, 0.0, at(g + Vec3::Z * 0.022), p.lit(0x12122C));
    // two knobs, a grille, and a lamp that says it is on
    for (y, turn) in [(0.25f32, -40.0f32), (0.09, 110.0)] {
        let tf = put(0.475, mid.y + y, BODY.z - 0.01, turn_x(90.0));
        m.add_lathe(&[(0.0, 0.0), (0.066, 0.0), (0.058, 0.05), (0.0, 0.056)], 14, tf, p.lit(0xF5E6C4));
        m.add_pillow(Vec3::new(0.010, 0.030, 0.008), 4.0, 2, put(0.475, mid.y + y, BODY.z + 0.048, turn_z(turn)) * at(Vec3::Y * 0.022), p.lit(CHAR));
    }
    for i in 0..5 {
        m.add_pillow(Vec3::new(0.058, 0.0085, 0.012), 4.0, 2, at(Vec3::new(0.475, mid.y - 0.05 - i as f32 * 0.036, BODY.z - 0.004)), deep);
    }
    m.add_ball(Vec3::splat(0.019), 8, 6, at(Vec3::new(0.475, mid.y - 0.275, BODY.z - 0.002)), p.glow(0xFFF0A8, Glow::Steady));
    // the ears, one of them mended with kitchen foil
    let crown = Vec3::new(-0.02, mid.y + BODY.y - 0.01, -0.02);
    m.add_pillow(Vec3::new(0.13, 0.045, 0.09), 5.0, 3, at(crown), low);
    let ears = [crown + Vec3::new(-0.40, 0.52, -0.06), crown + Vec3::new(0.30, 0.50, 0.02)];
    for (s, e) in [-0.05f32, 0.05].into_iter().zip(ears) {
        strut(&mut m, crown + Vec3::X * s, e, 0.010, steel);
        m.add_ball(Vec3::splat(0.022), 7, 5, at(e), p.lit(0xF4F6FA));
    }
    let foil = crown.lerp(ears[0], 0.62);
    let f = m.mark();
    m.add_ball(Vec3::new(0.055, 0.10, 0.055), 9, 6, Transform::from_translation(foil).with_rotation(turn_z(37.0)), p.lit(0xDDE3EE));
    m.deform_since(f, |q| q + 0.014 * Vec3::new(wobble(q * 40.0), wobble(q.zxy() * 37.0), wobble(q.yzx() * 43.0)));
    // it was dropped. It was mended.
    let tape = |m: &mut MeshData, x: f32, y: f32, long: f32, deg: f32, c: u32| {
        let tf = put(x, mid.y + y, BODY.z - 0.005, turn_z(deg));
        m.add_pillow(Vec3::new(long, 0.036, 0.012), 8.0, 2, tf, p.lit(c));
    };
    tape(&mut m, 0.30, 0.392, 0.13, -14.0, 0xE8E4DA);
    tape(&mut m, -0.52, -0.37, 0.11, -44.0, GOLD);
    tape(&mut m, 0.56, 0.36, 0.09, -46.0, PINK);
    m.deform_since(k, |q| set.transform_point(q));
    ground_shade(&mut m, 0, 0.35, 0.35);
    m
}

/// [`card`], with corners that stay round when one's nose is on them.
fn round_card(size: Vec2, r: f32) -> Vec<Vec2> {
    const STEPS: usize = 7;
    let at = size * 0.5 - r;
    [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)]
        .into_iter()
        .enumerate()
        .flat_map(|(k, (sx, sy))| {
            (0..=STEPS).map(move |i| {
                let a = (k as f32 - 1.0 + i as f32 / STEPS as f32) * PI * 0.5;
                Vec2::new(sx * at.x + r * a.cos(), sy * at.y + r * a.sin())
            })
        })
        .collect()
}

/// The glass of it, bent like glass, in the set's own frame, with the picture's corners as `uv`
/// (`set::Glass3d`).
pub fn glass() -> MeshData {
    let mut m = MeshData::new();
    let set = Transform::from_translation(Vec3::Y * 0.60) * Transform::from_rotation(turn_x(LEANS));
    // (all of it before the mask: it cuts its own corners, and rounder than a mesh can, `crt_core.wgsl`)
    let mid = Vec3::new(PICTURE.x, 0.055 + BODY.y, BODY.z + 0.046);
    let bulge = |u: f32, v: f32| {
        let (x, y) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
        set.transform_point(mid + Vec3::new(x * GLASS.x, y * GLASS.y, 0.040 * (1.0 - x * x) * (1.0 - y * y)))
    };
    m.add_patch(12, 10, bulge, Transform::IDENTITY, Color::WHITE);
    let back = Transform::from_matrix(set.to_matrix().inverse());
    m.uv_since(0, |_, q| {
        let l = back.transform_point(q) - mid;
        Vec2::new(l.x / GLASS.x * 0.5 + 0.5, 0.5 - l.y / GLASS.y * 0.5)
    });
    m
}

/// How a camping chair is striped, and how many cushions somebody has put on it.
pub struct Cloth(pub u32, pub u32, pub u32);
/// His.
pub const MINE: Cloth = Cloth(CORAL, CREAM, 0);
/// The other one. Whoever is to sit there does not see over the edge by himself.
pub const YOURS: Cloth = Cloth(MINT, CREAM, 2);

/// Open, the seat of it [`crate::milo::SEAT`] over the ground, facing +Z. Where he sits is over the
/// front half of it.
pub fn chair(p: &Paints, c: &Cloth) -> MeshData {
    let mut m = MeshData::new();
    let steel = p.lit(0xE4E7F0);
    let seat = crate::milo::SEAT - 0.015 - c.2 as f32 * 0.075;
    let (w, front, back) = (0.36f32, 0.30f32, -0.26f32);
    let v = Vec3::new;
    for s in [-1.0f32, 1.0] {
        let x = w * s;
        // two frames crossed, and the rail that is the back
        cable(&mut m, &[v(x, 0.02, front + 0.08), v(x, seat * 0.5, 0.02), v(x, seat + 0.03, back)], 0.017, steel);
        cable(&mut m, &[v(x * 1.04, 0.02, back - 0.10), v(x * 1.04, seat * 0.5, 0.02), v(x * 1.04, seat + 0.03, front)], 0.017, steel);
        cable(&mut m, &[v(x, seat + 0.02, back), v(x, seat + 0.34, back - 0.09), v(x, seat + 0.66, back - 0.17)], 0.017, steel);
        // an arm, with a bit of wood on it
        cable(&mut m, &[v(x * 1.04, seat + 0.03, front), v(x * 1.06, seat + 0.24, front - 0.05)], 0.015, steel);
        m.add_pillow(v(0.036, 0.016, 0.27), 6.0, 3, at(v(x * 1.06, seat + 0.25, 0.03)), p.lit(WOOD));
        for z in [front + 0.08, back - 0.10] {
            m.add_ball(v(0.030, 0.022, 0.030), 7, 5, at(v(x, 0.02, z)), p.lit(CHAR));
        }
    }
    strut(&mut m, v(-w, 0.05, back - 0.09), v(w, 0.05, back - 0.09), 0.013, steel);
    let k = m.mark();
    let (a, b) = (p.lit(c.0), p.lit(c.1));
    m.add_sheet((14, 6), Transform::IDENTITY, a, a, |u, t| {
        let x = (u - 0.5) * 2.0;
        v(x * w, seat + 0.03 - 0.05 * (1.0 - x * x) * (0.4 + 0.6 * (t * PI).sin()), front + (back - front) * t)
    });
    m.add_sheet((14, 6), Transform::IDENTITY, a, a, |u, t| {
        let x = (u - 0.5) * 2.0;
        v(x * w, seat + 0.17 + 0.50 * t, back - 0.045 - 0.13 * t - 0.055 * (1.0 - x * x) * (1.0 - 0.4 * t))
    });
    stripes(&mut m, k, 1.0, b, |q| (q.x / w * 0.5 + 0.5) * 7.0 * 0.999);
    let mut on = seat + 0.02;
    for (i, hex) in [0xF3CC5Eu32, 0xF58FB4].into_iter().enumerate().take(c.2 as usize) {
        let tf = put(0.02 * i as f32, on + 0.045, 0.03 - 0.03 * i as f32, turn_y(9.0 - 17.0 * i as f32));
        m.add_pillow(v(0.27, 0.052, 0.24), 3.2, 5, tf, p.lit(hex));
        m.add_ball(v(0.022, 0.012, 0.022), 6, 4, tf * at(Vec3::Y * 0.052), p.lit(CREAM));
        on += 0.075;
    }
    ground_shade(&mut m, 0, 0.25, 0.25);
    m
}

/// The same chair with nobody to sit on it: folded flat, leaning on the crate.
pub fn chair_folded(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let steel = p.lit(0xE4E7F0);
    let v = Vec3::new;
    for s in [-1.0f32, 1.0] {
        for (z, h) in [(0.0f32, 1.10f32), (0.05, 0.86)] {
            strut(&mut m, v(0.34 * s, 0.02, z), v(0.34 * s, h, z), 0.017, steel);
        }
        m.add_pillow(v(0.034, 0.25, 0.016), 6.0, 3, at(v(0.36 * s, 0.62, 0.075)), p.lit(WOOD));
    }
    strut(&mut m, v(-0.34, 1.08, 0.0), v(0.34, 1.08, 0.0), 0.017, steel);
    let k = m.mark();
    m.add_sheet((14, 5), Transform::IDENTITY, p.lit(CORAL), p.lit(CORAL), |u, t| v((u - 0.5) * 0.68, 0.24 + 0.80 * t, 0.028 + 0.035 * (t * 9.0).sin() * (u * PI).sin()));
    stripes(&mut m, k, 1.0, p.lit(CREAM), |q| (q.x / 0.68 + 0.5) * 7.0 * 0.999);
    m.deform_since(0, |q| turn_x(-17.0) * q);
    ground_shade(&mut m, 0, 0.2, 0.25);
    m
}

/// A stone somebody has rolled up, as high as a chair.
pub fn stool(p: &Paints, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    stone(&mut m, Vec3::new(0.40, 0.42, 0.37), 10, 0.55, seed, at(Vec3::Y * 0.12), p.rock(STONE));
    let top = crate::milo::SEAT;
    m.deform_since(0, |q| Vec3::new(q.x, if q.y > top { top + (q.y - top) * 0.08 } else { q.y }, q.z));
    m
}
/// Or a box.
pub fn box_seat(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    crate_of(&mut m, p, Vec3::new(0.34, crate::milo::SEAT * 0.5 - 0.012, 0.30), at(Vec3::Y * (crate::milo::SEAT * 0.5)));
    ground_shade(&mut m, 0, 0.2, 0.3);
    m
}

/// A burner out of the emergency box, and a kettle that has never been in an emergency.
pub fn kettle(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let v = Vec3::new;
    m.add_lathe(&[(0.0, 0.0), (0.13, 0.0), (0.145, 0.03), (0.145, 0.10), (0.10, 0.145), (0.035, 0.16), (0.03, 0.20), (0.06, 0.225), (0.0, 0.23)], 16, Transform::IDENTITY, p.lit(BLUE));
    m.add_lathe(&[(0.146, 0.045), (0.150, 0.05), (0.150, 0.075), (0.146, 0.08)], 16, Transform::IDENTITY, p.lit(CREAM));
    for i in 0..3 {
        let a = i as f32 / 3.0 * TAU + 0.3;
        let o = v(a.cos(), 0.0, a.sin());
        cable(&mut m, &[v(0.0, 0.21, 0.0), o * 0.14 + Vec3::Y * 0.22, o * 0.16 + Vec3::Y * 0.285], 0.011, p.lit(STEEL_DARK));
        m.add_ball(v(0.030, 0.036, 0.030), 6, 4, at(o * 0.055 + Vec3::Y * 0.25), p.glow(0x6FC6FF, Glow::Breathe));
    }
    let k = m.mark();
    let red = p.lit(CORAL);
    m.add_lathe(&[(0.0, 0.0), (0.15, 0.0), (0.185, 0.035), (0.18, 0.12), (0.13, 0.205), (0.085, 0.225), (0.0, 0.225)], 20, Transform::IDENTITY, red);
    m.add_lathe(&[(0.0, 0.22), (0.082, 0.222), (0.075, 0.245), (0.0, 0.262)], 14, Transform::IDENTITY, p.lit(CREAM));
    m.add_ball(Vec3::splat(0.022), 7, 5, at(Vec3::Y * 0.275), p.lit(CHAR));
    m.add_tube(&[v(0.13, 0.07, 0.0), v(0.22, 0.12, 0.0), v(0.25, 0.20, 0.0), v(0.295, 0.225, 0.0)], &[0.045, 0.034, 0.026, 0.024], 9, Transform::IDENTITY, red);
    m.add_tube(&[v(-0.12, 0.185, 0.0), v(-0.10, 0.34, 0.0), v(0.0, 0.385, 0.0), v(0.10, 0.34, 0.0), v(0.12, 0.185, 0.0)], &[0.011, 0.015, 0.019, 0.015, 0.011], 7, Transform::IDENTITY, p.lit(CHAR));
    // (somebody has painted a flower on it)
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU;
        m.add_ball(v(0.018, 0.018, 0.006), 6, 4, at(v(0.036 * a.cos(), 0.10 + 0.036 * a.sin(), 0.184)), p.lit(CREAM));
    }
    m.add_ball(v(0.016, 0.016, 0.008), 6, 4, at(v(0.0, 0.10, 0.186)), p.lit(BUTTER));
    m.deform_since(k, |q| q + Vec3::Y * 0.285);
    m
}
/// Where the steam comes out, over its foot.
pub const SPOUT: Vec3 = Vec3::new(0.30, 0.53, 0.0);

/// Hot chocolate, on a flat stone, with a marshmallow in it that has a face.
pub fn mugs(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let v = Vec3::new;
    stone(&mut m, v(0.30, 0.17, 0.24), 9, 0.5, 91, at(Vec3::Y * 0.10), p.rock(STONE));
    m.deform_since(0, |q| Vec3::new(q.x, if q.y > 0.22 { 0.22 + (q.y - 0.22) * 0.05 } else { q.y }, q.z));
    for (x, z, turn, hex) in [(-0.11f32, 0.03f32, 200.0f32, 0xF5E6C4u32), (0.12, -0.04, -35.0, MINT)] {
        let tf = put(x, 0.222, z, turn_y(turn));
        let k = m.mark();
        m.add_lathe(&[(0.0, 0.0), (0.060, 0.0), (0.066, 0.015), (0.069, 0.135), (0.061, 0.138), (0.058, 0.115), (0.0, 0.115)], 16, Transform::IDENTITY, p.lit(hex));
        m.add_lathe(&[(0.0, 0.112), (0.058, 0.112), (0.0, 0.118)], 14, Transform::IDENTITY, p.lit(0x6E4232));
        m.add_tube(&[v(0.064, 0.105, 0.0), v(0.112, 0.098, 0.0), v(0.112, 0.045, 0.0), v(0.066, 0.035, 0.0)], &[0.011; 4], 7, Transform::IDENTITY, p.lit(hex));
        m.add_pillow(v(0.021, 0.017, 0.021), 5.0, 3, put(-0.012, 0.126, 0.010, turn_x(12.0) * turn_z(9.0)), p.lit(0xFFF7F2));
        m.add_pillow(v(0.019, 0.015, 0.019), 5.0, 3, put(0.024, 0.121, -0.018, turn_y(40.0)), p.lit(0xFFD9E2));
        m.deform_since(k, |q| tf.transform_point(q));
    }
    m
}

/// The boot that did not come with a second one, and who lives in it.
pub fn boot(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let v = Vec3::new;
    let (white, dim) = (p.lit(HULL), p.lit(0xC4C5D6));
    m.add_pillow(v(0.135, 0.042, 0.23), 5.0, 4, at(v(0.0, 0.042, 0.075)), p.lit(CHAR));
    m.add_pillow(v(0.128, 0.095, 0.215), 3.4, 6, at(v(0.0, 0.135, 0.075)), white);
    m.add_lathe(&[(0.0, 0.08), (0.120, 0.10), (0.122, 0.22), (0.132, 0.36), (0.150, 0.39), (0.152, 0.43), (0.128, 0.435), (0.120, 0.40), (0.0, 0.40)], 16, at(v(0.0, 0.0, -0.035)), white);
    m.add_lathe(&[(0.126, 0.24), (0.134, 0.25), (0.137, 0.285), (0.128, 0.295)], 16, at(v(0.0, 0.0, -0.035)), p.lit(CORAL));
    for i in 0..3 {
        let y = 0.185 + i as f32 * 0.036;
        strut(&mut m, v(-0.055, y, 0.165 - 0.045 * i as f32), v(0.055, y + 0.012, 0.165 - 0.045 * i as f32), 0.008, dim);
    }
    m.add_lathe(&[(0.0, 0.395), (0.124, 0.40), (0.0, 0.425)], 12, at(v(0.0, 0.0, -0.035)), p.lit(0x5B4152));
    // round, pleased with itself, and in flower
    let k = m.mark();
    m.add_ball(v(0.135, 0.165, 0.135), 20, 12, at(v(0.0, 0.55, -0.035)), p.lit(LEAF));
    let (lit, low) = (v3(p.lit(0x74C06A)), v3(p.lit(0x2F7A4C)));
    m.deform_since(k, |q| {
        let a = (q.z + 0.035).atan2(q.x);
        let r = 1.0 + 0.055 * (a * 9.0).cos();
        v(q.x * r, q.y, (q.z + 0.035) * r - 0.035)
    });
    m.paint_since(k, |q, _, c| {
        let a = ((q.z + 0.035).atan2(q.x) * 9.0).cos();
        if a > 0.4 { lit } else if a < -0.5 { low } else { c }
    });
    m.add_ball(v(0.060, 0.075, 0.060), 10, 7, put(0.135, 0.60, -0.02, turn_z(-38.0)), p.lit(LEAF));
    for i in 0..16 {
        let (a, y) = (i as f32 * 2.4, 0.44 + (i as f32 * 0.37).fract() * 0.22);
        let r = 0.137 * (1.0 - ((y - 0.55) / 0.175).powi(2)).max(0.0).sqrt();
        let from = v(a.cos() * r, y, a.sin() * r - 0.035);
        strut(&mut m, from, from + v(a.cos(), 0.25, a.sin()) * 0.028, 0.003, p.lit(CREAM));
    }
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU;
        m.add_ball(v(0.034, 0.012, 0.020), 7, 4, Transform::from_translation(v(a.cos() * 0.032, 0.722, a.sin() * 0.032 - 0.035)).with_rotation(Quat::from_rotation_y(-a) * turn_z(24.0)), p.lit(PINK));
    }
    m.add_ball(v(0.017, 0.012, 0.017), 6, 4, at(v(0.0, 0.732, -0.035)), p.lit(BUTTER));
    m
}

/// A paper windmill's stick; and what turns on it, about +Z.
pub fn windmill_stick(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    strut(&mut m, Vec3::new(0.0, -0.15, 0.0), WINDMILL_HUB - Vec3::Z * 0.05, 0.016, p.lit(WOOD));
    strut(&mut m, WINDMILL_HUB - Vec3::Z * 0.06, WINDMILL_HUB + Vec3::Z * 0.01, 0.010, p.lit(STEEL));
    stone(&mut m, Vec3::new(0.13, 0.10, 0.12), 7, 0.7, 7, at(Vec3::new(0.06, 0.02, 0.05)), p.rock(STONE));
    m
}
pub const WINDMILL_HUB: Vec3 = Vec3::new(0.0, 1.18, 0.06);
pub fn windmill(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    for (i, (a, b)) in [(CORAL, CREAM), (BUTTER, CORAL), (MINT, CREAM), (PINK, BUTTER)].into_iter().enumerate() {
        let k = m.mark();
        let v = Vec3::new;
        // a corner of the square brought over to the pin
        let (o, side, far, tip) = (v(0.0, 0.0, 0.0), v(0.30, 0.0, 0.01), v(0.30, 0.30, 0.0), v(0.05, 0.05, 0.075));
        m.add_tri(o, side, far, Transform::IDENTITY, p.lit(a));
        m.add_sheet((5, 3), Transform::IDENTITY, p.lit(b), p.lit(a), |u, t| {
            let edge = side.lerp(far, t);
            let bend = edge.lerp(tip, u);
            bend + Vec3::Z * (0.09 * (u * PI).sin())
        });
        let q = turn_z(i as f32 * 90.0);
        m.deform_since(k, |c| q * c);
    }
    m.add_ball(Vec3::new(0.026, 0.026, 0.020), 8, 6, at(Vec3::Z * 0.085), p.lit(GOLD));
    m
}

/// The one that has come loose from the ship and works sometimes: `lit` or not.
pub fn lantern(p: &Paints, lit: bool) -> MeshData {
    let mut m = MeshData::new();
    let dark = p.lit(CHAR);
    m.add_tube(&[Vec3::new(-0.05, 0.0, 0.0), Vec3::new(0.0, 0.05, 0.0), Vec3::new(0.05, 0.0, 0.0)], &[0.008; 3], 6, Transform::IDENTITY, dark);
    m.add_lathe(&[(0.0, 0.0), (0.05, -0.01), (0.085, -0.05), (0.078, -0.065), (0.0, -0.065)], 12, Transform::IDENTITY, dark);
    let glass = if lit { p.glow(0xFFE0A0, Glow::Steady) } else { p.lit(0x8B8A9E) };
    m.add_lathe(&[(0.0, -0.21), (0.050, -0.205), (0.070, -0.14), (0.062, -0.065), (0.0, -0.062)], 12, Transform::IDENTITY, glass);
    for i in 0..4 {
        let a = i as f32 * TAU / 4.0 + 0.4;
        let o = Vec3::new(a.cos(), 0.0, a.sin()) * 0.077;
        strut(&mut m, o - Vec3::Y * 0.06, o - Vec3::Y * 0.21, 0.006, dark);
    }
    m.add_lathe(&[(0.0, -0.245), (0.080, -0.24), (0.085, -0.205), (0.0, -0.20)], 12, Transform::IDENTITY, dark);
    m
}

/// What one sees of the light of the lamp on the mast: from where it burns (the origin) along -Z, `far` metres,
/// and `wide` metres round at the end of it. `LightMaterial`: hot at the lamp, and nothing much where it
/// lands, for there it is light on the ground.
pub fn beam(p: &Paints, far: f32, wide: f32) -> MeshData {
    let mut m = MeshData::new();
    let c = p.glow_of(rgb(0xFFD08A) * 0.34, Glow::Steady).with_alpha(1.0);
    let round = 20;
    let rings = [(0.0f32, 1.0f32), (0.08, 0.74), (0.24, 0.46), (0.50, 0.26), (0.78, 0.11), (1.0, 0.0)];
    let out = |i: usize| {
        let a = i as f32 / round as f32 * TAU;
        Vec3::new(a.cos(), a.sin(), 0.0)
    };
    let on = |t: f32, i: usize| out(i) * (0.10 + (wide - 0.10) * t) - Vec3::Z * far * t;
    for w in rings.windows(2) {
        for i in 0..round {
            let k = m.mark();
            m.push(&[on(w[1].0, i), on(w[0].0, i), on(w[0].0, i + 1), on(w[1].0, i + 1)], &[out(i), out(i), out(i + 1), out(i + 1)], &[0, 1, 2, 0, 2, 3], Transform::IDENTITY, c);
            m.fade_since(k, |v| w[usize::from(v == 0 || v == 3)].1);
        }
    }
    m
}

/// Somebody to hit: the flight bag, stuffed, on a stick, and what the Judge's clerk left behind. It
/// turns about its foot when it is hit (`dummy`).
pub fn dummy(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let v = Vec3::new;
    let (bag, bag_low, wood) = (p.lit(0xE58A4E), p.lit(0xB9603A), p.lit(WOOD_DARK));
    strut(&mut m, v(0.0, -0.1, 0.0), v(0.0, 1.62, 0.0), 0.034, wood);
    // arms, and what he has for hands
    let arm = [v(-0.60, 1.16, 0.02), v(0.0, 1.12, 0.0), v(0.60, 1.20, 0.02)];
    cable(&mut m, &arm, 0.026, wood);
    for (s, tilt) in [(-1.0f32, 24.0f32), (1.0, -17.0)] {
        let hand = if s < 0.0 { arm[0] } else { arm[2] };
        m.add_pillow(v(0.085, 0.105, 0.065), 3.0, 5, Transform::from_translation(hand + v(0.02 * s, -0.06, 0.0)).with_rotation(turn_z(tilt)), p.lit(HULL));
        m.add_ball(v(0.028, 0.045, 0.028), 6, 5, Transform::from_translation(hand + v(-0.07 * s, -0.02, 0.03)).with_rotation(turn_z(-60.0 * s)), p.lit(HULL));
    }
    // the bag: a sausage with a belly
    let k = m.mark();
    m.add_lathe(&[(0.0, 0.36), (0.16, 0.38), (0.255, 0.48), (0.285, 0.66), (0.265, 0.90), (0.215, 1.12), (0.12, 1.24), (0.0, 1.26)], 22, Transform::IDENTITY, bag);
    m.deform_since(k, |q| v(q.x * (1.0 + 0.03 * (q.y * 21.0).sin()), q.y, q.z * 0.86 * (1.0 + 0.03 * (q.y * 17.0 + 1.0).sin())));
    let low = v3(bag_low);
    m.paint_since(k, |q, _, c| if q.y < 0.52 { low } else { c });
    for y in [0.56f32, 1.02] {
        m.add_lathe(&[(0.268, y - 0.03), (0.292, y - 0.02), (0.292, y + 0.02), (0.262, y + 0.03)].map(|(r, h)| (if y > 0.9 { r * 0.86 } else { r }, h)), 22, Transform::from_scale(v(1.0, 1.0, 0.90)), p.lit(0x4C5B9E));
    }
    // (a target, by whoever stood it up)
    for (r, c, z) in [(0.150f32, CREAM, 0.0f32), (0.103, CORAL, 0.006), (0.055, CREAM, 0.012), (0.022, CORAL, 0.018)] {
        m.add_extrude(&circle(18, r, r), 0.012, 0.0, put(0.0, 0.80, 0.238 + z, turn_x(-2.0)), p.lit(c));
    }
    // the head is a pillow with an opinion
    let head = v(0.0, 1.45, 0.0);
    m.add_pillow(v(0.205, 0.195, 0.165), 2.9, 7, at(head), p.lit(CREAM));
    let ink = p.lit(CHAR);
    for s in [-1.0f32, 1.0] {
        m.add_ball(v(0.022, 0.030, 0.012), 8, 6, at(head + v(0.075 * s, 0.015, 0.160)), ink);
        strut(&mut m, head + v(0.040 * s, 0.070, 0.158), head + v(0.115 * s, 0.092 - 0.014 * s, 0.146), 0.009, ink);
    }
    strut(&mut m, head + v(-0.055, -0.075, 0.157), head + v(0.060, -0.066, 0.156), 0.009, ink);
    // the wig
    let (wig, shade) = (p.lit(0xFFFCF4), p.lit(0xD9D3E6));
    let curl = |m: &mut MeshData, c: Vec3, r: f32, w: f32, turn: Quat| {
        let k = m.mark();
        m.add_lathe(&[(0.0, -w), (r * 0.8, -w), (r, -w * 0.8), (r, w * 0.8), (r * 0.8, w), (0.0, w)], 12, Transform::from_rotation(turn_z(90.0)), wig);
        for s in [-1.0f32, 1.0] {
            m.add_lathe(&[(r * 0.30, 0.0), (r * 0.62, 0.0), (r * 0.62, 0.006), (r * 0.30, 0.006)], 10, Transform::from_translation(Vec3::X * w * s).with_rotation(turn_z(-90.0 * s)), shade);
        }
        m.deform_since(k, |q| turn * q + c);
    };
    m.add_pillow(v(0.225, 0.13, 0.185), 2.6, 6, at(head + v(0.0, 0.125, -0.030)), wig);
    for (row, (y, z, r)) in [(0.235f32, 0.045f32, 0.052f32), (0.262, -0.040, 0.056), (0.225, -0.125, 0.056)].into_iter().enumerate() {
        for i in -1..=1 {
            curl(&mut m, head + v(i as f32 * 0.118, y - 0.028 * (i as f32).abs(), z), r, 0.055, turn_z(-9.0 * i as f32) * turn_y(row as f32 * 3.0));
        }
    }
    for s in [-1.0f32, 1.0] {
        for i in 0..3 {
            curl(&mut m, head + v((0.225 + 0.012 * i as f32) * s, 0.095 - i as f32 * 0.108, -0.01 + 0.01 * i as f32), 0.050, 0.075, turn_y(90.0));
        }
    }
    m
}

/// The post at the far end of the washing line, with a fork on it.
pub fn post(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let v = Vec3::new;
    let steel = p.lit(0xD6D7E2);
    strut(&mut m, v(0.0, -0.2, 0.0), v(0.0, POST_HIGH, 0.0), 0.035, steel);
    m.add_lathe(&[(0.045, 0.0), (0.055, 0.01), (0.055, 0.10), (0.045, 0.11)], 10, at(Vec3::Y * 1.0), p.lit(CORAL));
    strut(&mut m, v(-0.10, POST_HIGH - 0.02, 0.0), v(0.10, POST_HIGH - 0.02, 0.0), 0.022, steel);
    for i in 0..4 {
        let a = i as f32 * 1.7;
        stone(&mut m, Vec3::splat(0.15 + 0.02 * i as f32), 7, 0.7, 60 + i, at(v(a.cos() * 0.17, 0.05, a.sin() * 0.17)), p.rock(STONE));
    }
    m
}
pub const POST_HIGH: f32 = 2.30;

/// One of his socks. It is dry; it has been dry for a long time.
pub fn sock(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let v = Vec3::new;
    let k = m.mark();
    m.add_tube(&[v(0.0, 0.0, 0.0), v(0.0, -0.16, 0.0), v(0.012, -0.29, 0.0), v(0.075, -0.355, 0.0), v(0.165, -0.375, 0.0)], &[0.052, 0.050, 0.056, 0.052, 0.040], 9, Transform::from_scale(v(1.0, 1.0, 0.55)), p.lit(CREAM));
    let (a, b) = (v3(p.lit(CORAL)), v3(p.lit(0x4C5B9E)));
    m.paint_faces_since(k, |c, _, col| if c.x > 0.10 || (c.x > -0.02 && c.y < -0.30 && c.x < 0.02) { a } else if ((c.y * 17.0).floor() as i32).rem_euclid(3) == 0 { b } else { col });
    for x in [-0.03f32, 0.03] {
        m.add_pillow(v(0.010, 0.036, 0.015), 5.0, 2, at(v(x, 0.02, 0.0)), p.lit(WOOD));
    }
    m
}

/// A peg over the edge of a card, and the card: `wide` by `high`, its picture's place empty.
pub fn card_back(p: &Paints, wide: f32, high: f32) -> MeshData {
    let mut m = MeshData::new();
    let v = Vec3::new;
    let paper = p.lit(0xFFFBF0);
    m.add_sheet((5, 4), Transform::IDENTITY, paper, p.lit(0xE6DCC6), |x, y| v((x - 0.5) * wide, (y - 1.0) * high, curl_of(x, y)));
    for s in [-1.0f32, 1.0] {
        m.add_pillow(v(0.012, 0.042, 0.018), 5.0, 2, at(v(wide * 0.34 * s, 0.012, 0.0)), p.lit(WOOD));
        m.add_pillow(v(0.013, 0.006, 0.019), 5.0, 2, at(v(wide * 0.34 * s, 0.020, 0.0)), p.lit(STEEL));
    }
    m
}
/// Paper that has hung for a while.
pub fn curl_of(x: f32, y: f32) -> f32 {
    0.05 * (1.0 - y).powi(2) + 0.012 * ((x - 0.5) * 5.0).sin() * (1.0 - y)
}
