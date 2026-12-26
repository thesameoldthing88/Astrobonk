//! THE JACK's pieces, in metres about their own joints, facing -Z (`horde::figures` says how that works;
//! where they are is `bosses::rig::jack`). A box somebody painted stars on, two shoes that are too big,
//! a crank on its right hand side, eight lengths of the same spring, and a head that has been in there
//! since before you were born.

use super::super::cast::*;
use super::super::Part;
use super::decal;
use crate::meshkit::{at, LimbTag, MeshData};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

pub const BOX: usize = 0;
pub const LID: usize = 1;
pub const CRANK: usize = 2;
pub const SHOE: [usize; 2] = [3, 4];
/// The first length of the spring.
pub const COIL: usize = 5;
pub const COILS: usize = 8;
pub const HEAD: usize = COIL + COILS;
pub const COUNT: usize = HEAD + 1;

/// How high the box stands on its legs, how tall it is, how wide.
pub const LEGS: f32 = 0.72;
pub const TALL: f32 = 2.30;
pub const WIDE: f32 = 2.6;
/// Where the lid hangs, and the crank, on the box; and how far apart its feet are.
pub const HINGE: Vec3 = Vec3::new(0.0, TALL + 0.02, WIDE * 0.5 - 0.06);
pub const AXLE: Vec3 = Vec3::new(WIDE * 0.5 + 0.02, TALL * 0.50, 0.0);
pub const HIP_X: f32 = 0.64;
/// How long one length of the spring is as it was made.
pub const LENGTH: f32 = 1.5;

const BLUE: Color = rgb(0.17, 0.32, 0.86);
const DEEP: Color = rgb(0.10, 0.20, 0.62);
const RED: Color = rgb(0.93, 0.20, 0.24);
const LEMON: Color = rgb(1.0, 0.84, 0.18);
const CREAM: Color = rgb(1.0, 0.95, 0.82);
const FACE: Color = rgb(1.0, 0.88, 0.76);
const PINK: Color = rgb(1.0, 0.50, 0.58);
const DARK: Color = rgb(0.075, 0.035, 0.10);

pub fn pieces() -> Vec<MeshData> {
    let mut all: Vec<MeshData> = (0..COUNT).map(|_| MeshData::new()).collect();
    case(&mut all[BOX]);
    lid(&mut all[LID]);
    crank(&mut all[CRANK]);
    for (i, side) in [(0, -1.0), (1, 1.0)] {
        shoe(&mut all[SHOE[i]], side);
    }
    for i in 0..COILS {
        coil(&mut all[COIL + i]);
    }
    head(&mut all[HEAD]);
    all
}

/// Five points, one of them up.
fn star(r: f32) -> Vec<Vec2> {
    (0..10).map(|i| Vec2::from_angle(PI * 0.5 + i as f32 * TAU / 10.0) * if i % 2 == 0 { r } else { r * 0.44 }).collect()
}

fn case(m: &mut MeshData) {
    let mark = m.mark();
    let up = Transform::from_xyz(0.0, TALL * 0.5, 0.0).with_rotation(Quat::from_rotation_x(-PI * 0.5));
    m.add_extrude(&round_rect(WIDE, WIDE, 0.16, 2), TALL, 0.07, up, BLUE);
    shade(m, mark);
    // a frame, a panel and a star on every side of it
    for i in 0..4 {
        let q = Quat::from_rotation_y(i as f32 * PI * 0.5);
        let on = |lift: f32| Transform::from_translation(q * v(0.0, TALL * 0.5, WIDE * 0.5 + lift)).with_rotation(q);
        decal(m, &round_rect(WIDE - 0.22, TALL - 0.20, 0.16, 2), on(0.012), LEMON);
        decal(m, &round_rect(WIDE - 0.54, TALL - 0.52, 0.14, 2), on(0.022), if i % 2 == 0 { CREAM } else { DEEP });
        // (the crank goes through the one on its right)
        if i != 1 {
            decal(m, &star(0.74), on(0.034), if i % 2 == 0 { RED } else { LEMON });
        }
    }
    // what is in it, with the lid up: nothing you can see the bottom of
    let mark = m.mark();
    let top = Transform::from_xyz(0.0, TALL + 0.012, 0.0).with_rotation(Quat::from_rotation_x(-PI * 0.5));
    decal(m, &round_rect(WIDE - 0.40, WIDE - 0.40, 0.12, 2), top, DARK);
    m.uv_since(mark, |_, _| Part::Paint.uv(1, Vec2::ZERO));
    // the bush of its crank
    turned(m, v(WIDE * 0.5 - 0.02, AXLE.y, 0.0), Vec3::X, &[(0.52, 0.0), (0.52, 0.05), (0.40, 0.10), (0.20, 0.12), (0.0, 0.12)], 14, LEMON);
}

/// About its hinge: it lies along -Z.
fn lid(m: &mut MeshData) {
    let mark = m.mark();
    let (w, thick) = (WIDE + 0.10, 0.26);
    let lies = Transform::from_xyz(0.0, thick * 0.5, -(WIDE * 0.5 - 0.06)).with_rotation(Quat::from_rotation_x(-PI * 0.5));
    m.add_extrude(&round_rect(w, w, 0.18, 2), thick, 0.07, lies, RED);
    shade(m, mark);
    decal(m, &star(0.86), Transform::from_xyz(0.0, thick + 0.012, -(WIDE * 0.5 - 0.06)).with_rotation(Quat::from_rotation_x(-PI * 0.5)), CREAM);
    // (and what is under it is in the dark as well)
    let mark = m.mark();
    decal(m, &round_rect(w - 0.36, w - 0.36, 0.12, 2), Transform::from_xyz(0.0, -0.010, -(WIDE * 0.5 - 0.06)).with_rotation(Quat::from_rotation_x(PI * 0.5)), rgb(0.34, 0.05, 0.10));
    m.uv_since(mark, |_, _| Part::Paint.uv(1, Vec2::ZERO));
    // two hinges and a catch
    for s in [-0.75, 0.75] {
        m.add_box(v(0.34, 0.16, 0.16), at(v(s, 0.02, 0.05)), LEMON);
    }
    m.add_box(v(0.30, 0.34, 0.10), at(v(0.0, 0.02, -WIDE - 0.02)), LEMON);
}

/// About its axle, which points out along +X.
fn crank(m: &mut MeshData) {
    turned(m, Vec3::ZERO, Vec3::X, &[(0.17, 0.0), (0.17, 0.34), (0.0, 0.36)], 10, LEMON);
    let arm = v(0.26, 0.86, 0.0);
    wire(m, &[v(0.26, 0.0, 0.0), arm], 0.105, 0.090, 7, LEMON);
    ball(m, arm, Vec3::splat(0.13), 8, 4, LEMON);
    turned(m, arm, Vec3::X, &[(0.075, 0.0), (0.075, 0.14), (0.20, 0.17), (0.235, 0.34), (0.20, 0.56), (0.0, 0.62)], 11, RED);
}

/// Its sole on the ground, and a sock that goes up into the box.
fn shoe(m: &mut MeshData, side: f32) {
    let mark = m.mark();
    pillow(m, v(0.05 * side, 0.09, -0.34), v(0.44, 0.10, 0.86), 5.0, CREAM);
    ball(m, v(0.06 * side, 0.30, -0.72), v(0.42, 0.33, 0.48), 12, 6, RED);
    ball(m, v(0.0, 0.30, 0.02), v(0.34, 0.30, 0.46), 10, 5, RED);
    shade(m, mark);
    // striped, of course
    for i in 0..5 {
        let (a, b) = (0.44 + 0.17 * i as f32, 0.44 + 0.17 * (i + 1) as f32);
        turned(m, Vec3::ZERO, Vec3::Y, &[(0.205, a), (0.205, b)], 9, if i % 2 == 0 { CREAM } else { BLUE });
    }
    // a bow
    for s in [-1.0, 1.0] {
        ball(m, v(0.05 * side + 0.15 * s, 0.60, -0.46), v(0.15, 0.09, 0.09), 7, 3, LEMON);
    }
}

/// Two turns of it, along +Y.
fn coil(m: &mut MeshData) {
    const TURNS: f32 = 2.0;
    const N: usize = 26;
    let path: Vec<Vec3> = (0..=N)
        .map(|i| {
            let k = i as f32 / N as f32;
            let a = k * TURNS * TAU;
            v(0.56 * a.cos(), k * LENGTH, 0.56 * a.sin())
        })
        .collect();
    tube(m, &path, &[0.082; N + 1], 5, rgb(0.82, 0.86, 0.97));
}

/// About its neck. What is left of a jester when he has been folded up for a hundred years: the grin.
fn head(m: &mut MeshData) {
    // a ruff, in two colours
    for (r, h, col) in [(1.18, -0.02, CREAM), (0.92, 0.12, RED)] {
        let f = |u: f32, w: f32| {
            let (a, k) = (-u * TAU, 0.18 + 0.82 * w);
            v(a.cos() * r * k, h + (a * 9.0).sin() * 0.13 * w, a.sin() * r * k)
        };
        m.add_sheet((54, 2), Transform::IDENTITY, col, col, f);
    }
    let c = v(0.0, 1.06, 0.0);
    let r = v(0.92, 0.98, 0.90);
    let mark = m.mark();
    ball(m, c, r, 20, 12, FACE);
    shade(m, mark);
    // where a way out of the middle of his head comes through his skin, and how it looks there
    let skin = |x: f32, y: f32, lift: f32| {
        let d = v(x, y, -(1.0 - (x * x + y * y).min(0.98)).sqrt());
        (c + d * (r + Vec3::splat(lift)), (d / r).normalize())
    };
    // The grin. It goes from ear to ear and has all its teeth
    let mouth = |u: f32, w: f32, grow: f32| {
        let x = (2.0 * u - 1.0) * (0.74 + grow);
        let up = 0.40 * (x / 0.74).powi(2);
        let open = (0.34 + grow) * (1.0 - (x / (0.76 + grow)).powi(2)).max(0.0).sqrt();
        (x, -0.58 + up * 0.72 + (w - 0.5) * open + 0.02)
    };
    m.add_patch(16, 3, |u, w| { let (x, y) = mouth(1.0 - u, w, 0.035); skin(x, y, 0.012).0 }, Transform::IDENTITY, RED);
    m.add_patch(16, 3, |u, w| { let (x, y) = mouth(1.0 - u, w, 0.0); skin(x, y, 0.024).0 }, Transform::IDENTITY, DARK);
    for row in [0.0f32, 1.0] {
        for i in 0..7 {
            let (a, b) = (0.13 + 0.107 * i as f32, 0.13 + 0.107 * i as f32 + 0.094);
            let tooth = |u: f32, w: f32| {
                let (x, y) = mouth(1.0 - (a + (b - a) * u), if row > 0.5 { 0.60 + 0.40 * w } else { 0.40 * w }, 0.0);
                skin(x, y, 0.036).0
            };
            m.add_patch(1, 1, tooth, Transform::IDENTITY, CREAM);
        }
    }
    for s in [-1.0, 1.0] {
        let (p, out) = skin(0.36 * s, 0.22, -0.02);
        eye(m, p, out, 0.27, BONE);
        // a wedge over the one and under the other, like on a playing card
        let (p, out) = skin(0.36 * s, 0.60, 0.012);
        disc(m, p, out, 0.13, 0.0, 6, Part::Paint, 0, BLUE);
        let (p, out) = skin(0.72 * s, -0.14, 0.012);
        disc(m, p, out, 0.19, 0.0, 12, Part::Paint, 0, PINK);
    }
    let (p, _) = skin(0.0, 0.0, 0.10);
    ball(m, p, Vec3::splat(0.20), 11, 6, RED);
    // his cap: a band, and three horns with a bell on each
    let mark = m.mark();
    let brim = c + v(0.0, 0.44, 0.0);
    turned(m, brim, Vec3::Y, &[(0.92, -0.10), (0.97, 0.0), (0.92, 0.12), (0.70, 0.40), (0.30, 0.62), (0.0, 0.66)], 18, BLUE);
    shade(m, mark);
    for i in 0..18 {
        // (a zigzag where it is sewn on)
        let a = i as f32 / 18.0 * TAU;
        let q = Quat::from_rotation_y(a);
        m.add_facet([brim + q * v(-0.16, -0.05, 0.975), brim + q * v(0.0, -0.24, 0.945), brim + q * v(0.16, -0.05, 0.975)], LEMON);
    }
    for (a, long, col) in [(0.0f32, 1.0f32, LEMON), (TAU / 3.0, 1.06, RED), (-TAU / 3.0, 1.06, BLUE)] {
        // (one forward over his brow would hide him: they go back, and to both sides)
        let out = Quat::from_rotation_y(a) * Vec3::Z;
        let root = brim + v(0.0, 0.34, 0.0) + out * 0.30;
        m.set_limb(LimbTag::Sway, root);
        let path = [root, root + out * 0.42 * long + Vec3::Y * 0.52, root + out * 0.98 * long + Vec3::Y * 0.62, root + out * 1.40 * long + Vec3::Y * 0.26, root + out * 1.52 * long - Vec3::Y * 0.22];
        let mark = m.mark();
        tube(m, &path, &[0.46, 0.38, 0.27, 0.17, 0.09], 9, col);
        shade(m, mark);
        let bell = root + out * 1.53 * long - Vec3::Y * 0.36;
        ball(m, bell, Vec3::splat(0.17), 9, 5, rgb(1.0, 0.78, 0.22));
    }
    m.set_limb(LimbTag::Body, Vec3::ZERO);
}
