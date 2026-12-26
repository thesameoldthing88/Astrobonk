//! What was left on PEBBLE and still goes (`worlds::pebble`): made of the same few shapes as the
//! rest of the horde, but these are toys, so they are pressed out of tin and moulded out of one
//! piece, painted in four colours, and have a seam.

pub(crate) mod balloon;
pub(crate) mod hand;
pub(crate) mod jack;

use super::cast::*;
use super::{Hop, Manner, Part};
use crate::content::enemies::EnemyKind;
use crate::meshkit::{at, LimbTag, MeshData};
use bevy::prelude::*;
use std::f32::consts::PI;
use LimbTag::{Body, Own, Roll, Sway};

/// How they carry themselves.
pub(super) fn manner(_: EnemyKind) -> Manner {
    // (it has wheels: it does not bob)
    Manner { hop: Hop::Still, lean: 0.05, waddle: 0.03, squash: 0.0, bounce: 0.0, lid: 0.02, temper: 0.10, pupil: 0.46, glow: 0.95, eye: rgb(1.0, 0.98, 0.92), skin: rgb(0.13, 0.45, 0.70), loose: 1.3, vary: 0.0, ..default() }
}

pub(super) fn model(kind: EnemyKind) -> MeshData {
    wind_up(kind.def().color)
}

/// Which way the key's shaft points out of its back: `horde.wgsl`'s `KEY`.
const SHAFT: Vec3 = Vec3::new(0.0, 0.80, 0.60);

/// A tin mouse with a key in its back.
fn wind_up(tin: Color) -> MeshData {
    let (cream, pink, gold, rubber, red) = (rgb(1.0, 0.94, 0.80), rgb(1.0, 0.56, 0.68), rgb(0.98, 0.74, 0.22), rgb(0.20, 0.17, 0.26), rgb(0.90, 0.22, 0.26));
    let mut m = MeshData::new();
    // a pear of tin on its side, nose first
    let shell: &[(f32, f32)] = &[(0.0, 0.0), (0.225, 0.02), (0.365, 0.13), (0.420, 0.36), (0.395, 0.66), (0.290, 0.96), (0.150, 1.20), (0.0, 1.33)];
    let rump = v(0.0, -0.06, 0.58);
    let wide = |z: f32| {
        // (how wide it is there, for whatever is stuck on it)
        let h = rump.z - z;
        let i = shell.windows(2).position(|w| h <= w[1].1).unwrap_or(shell.len() - 2);
        let (a, b) = (shell[i], shell[i + 1]);
        a.0 + (b.0 - a.0) * ((h - a.1) / (b.1 - a.1).max(1e-4)).clamp(0.0, 1.0)
    };
    let mark = m.mark();
    turned(&mut m, rump, Vec3::NEG_Z, shell, 15, tin);
    shade(&mut m, mark);
    // where the two halves are folded together: a rim of the same tin, all the way round
    let mut path: Vec<Vec3> = Vec::new();
    for i in 0..=9 {
        let k = i as f32 / 9.0;
        let z = rump.z - 0.02 - 1.28 * (0.5 - 0.5 * (k * PI).cos());
        path.push(v(wide(z) + 0.012, rump.y, z));
    }
    let back: Vec<Vec3> = path.iter().rev().map(|p| v(-p.x, p.y, p.z)).collect();
    path.extend(back);
    tube(&mut m, &path, &vec![0.024; path.len()], 3, gold);
    // a saddle somebody printed on it, with a number, because there was a race once
    for s in [-1.0, 1.0] {
        let p = v(s * (wide(0.08) + 0.004), 0.03, 0.08);
        let out = v(s, 0.24, 0.0).normalize();
        disc(&mut m, p + out * 0.004, out, 0.205, 0.035, 10, Part::Paint, 0, cream);
        disc(&mut m, p + out * 0.040, out, 0.110, 0.0, 5, Part::Paint, 0, red);
    }
    // a face: two ears, two eyes, a nose and two teeth
    for s in [-1.0, 1.0] {
        let (p, out) = (v(0.255 * s, 0.375, -0.255), v(0.42 * s, 0.34, -1.0).normalize());
        turned(&mut m, p - out * 0.02, out, &[(0.0, -0.035), (0.250, -0.020), (0.250, 0.030), (0.0, 0.020)], 11, tin);
        disc(&mut m, p + out * 0.016, out, 0.180, 0.0, 9, Part::Paint, 0, pink);
        rod(&mut m, v(0.17 * s, 0.20, -0.22), p - v(0.0, 0.12, 0.0), 0.055, 0.045, 5, tin);
        eye(&mut m, v(0.155 * s, 0.135, -0.445), v(0.34 * s, 0.42, -1.0), 0.112, BONE);
    }
    ball(&mut m, v(0.0, -0.035, -0.770), v(0.082, 0.074, 0.074), 7, 4, red);
    for s in [-1.0, 1.0] {
        m.add_box(v(0.062, 0.120, 0.034), at(v(0.035 * s, -0.215, -0.600)), BONE);
    }
    for s in [-1.0, 1.0] {
        let root = v(0.07 * s, -0.07, -0.68);
        m.set_limb(Sway, root);
        for (y, z) in [(0.09, 0.02), (-0.06, 0.08)] {
            wire(&mut m, &[root, root + v(0.17 * s, y * 0.6, z * 0.5), root + v(0.36 * s, y, z)], 0.011, 0.004, 3, rubber);
        }
    }
    // a tail with a curl in it
    let root = v(0.0, -0.10, 0.56);
    m.set_limb(Sway, root);
    wire(&mut m, &[root, root + v(0.0, 0.02, 0.18), root + v(0.05, 0.12, 0.33), root + v(0.0, 0.28, 0.38), root + v(-0.06, 0.38, 0.29), root + v(-0.02, 0.36, 0.20)], 0.036, 0.016, 4, pink);
    // four wheels it was never going to hide
    for (x, z) in [(0.30, -0.30), (-0.30, -0.30), (0.33, 0.27), (-0.33, 0.27)] {
        let hub = v(x, -0.445, z);
        m.set_limb(Roll, hub);
        let out = Vec3::X * x.signum();
        turned(&mut m, hub, out, &[(0.0, -0.055), (0.155, -0.055), (0.155, 0.050), (0.0, 0.056)], 9, rubber);
        disc(&mut m, hub + out * 0.060, out, 0.100, 0.0, 8, Part::Paint, 0, cream);
        m.add_box(v(0.016, 0.170, 0.040), at(hub + out * 0.064), red);
    }
    m.set_limb(Body, Vec3::ZERO);
    let bush = v(0.0, 0.285, 0.215);
    turned(&mut m, bush, SHAFT, &[(0.115, -0.06), (0.105, 0.045), (0.050, 0.060)], 8, gold);
    // and the key. It is as big as it can be, because it is the point
    m.set_limb(Own, bush);
    rod(&mut m, bush, bush + SHAFT * 0.30, 0.044, 0.044, 5, gold);
    let face = SHAFT.cross(Vec3::X).normalize();
    let bow = bush + SHAFT * 0.43;
    ball(&mut m, bush + SHAFT * 0.30, Vec3::splat(0.085), 6, 3, gold);
    for s in [-1.0, 1.0] {
        let c = bow + Vec3::X * 0.185 * s + SHAFT * 0.02;
        turned(&mut m, c, face, &[(0.085, -0.042), (0.212, -0.042), (0.212, 0.042), (0.085, 0.042), (0.085, -0.042)], 12, gold);
    }
    m
}

/// Something cut out of paper and stuck on: `outline` (the other way round from a clock, seen from
/// where it faces) at `tf`, facing its +Z.
fn decal(m: &mut MeshData, outline: &[Vec2], tf: Transform, color: Color) {
    let points: Vec<Vec3> = outline.iter().map(|p| p.extend(0.0)).collect();
    m.push(&points, &vec![Vec3::Z; points.len()], &crate::meshkit::triangulate(outline), tf, color);
}
