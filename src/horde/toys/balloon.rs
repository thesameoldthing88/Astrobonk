//! THE BALLOON DOG's pieces, in metres about their own joints, facing -Z (where they are is
//! `bosses::rig::balloon`). Eight balloons with a twist between each two of them, a tail with a knot in
//! it that is all that holds the air in, and what is left when it does not.

use super::super::cast::*;
use super::super::Part;
use super::decal;
use crate::meshkit::{at, LimbTag, MeshData};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

pub const HEAD: usize = 0;
/// (its left first, everywhere)
pub const EAR: [usize; 2] = [1, 2];
pub const BODY: usize = 3;
/// Its left and right in front, its left and right behind.
pub const LEG: [usize; 4] = [4, 5, 6, 7];
pub const TAIL: usize = 8;
pub const RAG: usize = 9;
pub const COUNT: usize = 10;

/// In which order they go. (The head and the body are what is left, and then the knot.)
pub const GOES: [usize; 6] = [EAR[1], LEG[2], EAR[0], LEG[1], LEG[3], LEG[0]];

/// How long a leg is, how far from its middle the body ends, and how thick it is.
pub const LEG_LONG: f32 = 1.42;
pub const HALF: f32 = 1.42;
pub const THICK: f32 = 0.78;

const SKIN: Color = rgb(0.13, 0.66, 0.98);
const DEEP: Color = rgb(0.06, 0.40, 0.80);
const LIGHT: Color = rgb(0.62, 0.93, 1.0);

pub fn pieces() -> Vec<MeshData> {
    let mut all: Vec<MeshData> = (0..COUNT).map(|_| MeshData::new()).collect();
    head(&mut all[HEAD]);
    for i in 0..2 {
        blown(&mut all[EAR[i]], Vec3::ZERO, v(0.0, 1.35, 0.0), 0.40, 13, (0.30, 0.16));
    }
    blown(&mut all[BODY], v(0.0, 0.0, HALF), v(0.0, 0.0, -HALF), THICK, 18, (0.86, 0.16));
    for l in LEG {
        blown(&mut all[l], Vec3::ZERO, v(0.0, -LEG_LONG, 0.0), 0.50, 14, (0.40, 0.16));
    }
    tail(&mut all[TAIL]);
    rag(&mut all[RAG]);
    all
}

/// One balloon from here to there, so thick, with a twist at either end; and on it the light of the room
/// there must be somewhere (`worlds::pebble::glass`): a window with four panes, so big, and so far from the
/// middle toward `b` (a share of the whole; it is never put behind an eye).
fn blown(m: &mut MeshData, a: Vec3, b: Vec3, r: f32, seg: usize, (pane, lies): (f32, f32)) {
    let (d, long) = ((b - a).normalize(), (b - a).length());
    let mark = m.mark();
    // (blunt at the ends, as they are, and a little fuller where nobody is holding it)
    let profile: Vec<(f32, f32)> = (0..=12)
        .map(|i| {
            let k = i as f32 / 12.0;
            let y = 0.5 - 0.5 * (k * PI).cos();
            let round = (1.0 - (2.0 * y - 1.0).abs().powf(3.4)).max(0.0).powf(0.52);
            (r * (0.10 + 0.90 * round), long * y)
        })
        .collect();
    turned(m, a, d, &profile, seg, SKIN);
    shade(m, mark);
    for (p, out) in [(a, -d), (b, d)] {
        ball(m, p, Vec3::splat(r * 0.26), 8, 4, DEEP);
        turned(m, p, out, &[(r * 0.12, 0.0), (r * 0.24, r * 0.16)], 8, DEEP);
    }
    // the window, up and to its left, bent with it
    let mid = (a + b) * 0.5;
    let up = (v(-0.62, 0.70, -0.36) - d * v(-0.62, 0.70, -0.36).dot(d)).normalize();
    let side = up.cross(d).normalize();
    let half = pane * 0.44;
    for (i, j) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let on = |x: f32, y: f32| {
            let a = x / r;
            mid + d * (y + lies * long) + (up * a.cos() + side * a.sin()) * (r + 0.018)
        };
        let (gap, long_) = (half * 0.10, half * 0.78);
        let at = |u: f32, w: f32| on(i * (gap + u * half * 0.62), j * (gap + w * long_));
        // (a patch is seen from the side its two ways point to, and two of these four are laid the other way)
        let back = i * j > 0.0;
        m.add_patch(2, 1, |u, w| if back { at(1.0 - u, w) } else { at(u, w) }, Transform::IDENTITY, rgb(1.0, 1.0, 1.0));
    }
}

/// About where it is twisted on to the body: up a short neck, and a snout that goes forward.
fn head(m: &mut MeshData) {
    blown(m, v(0.0, 0.70, 0.62), v(0.0, 0.92, -1.36), 0.62, 17, (0.46, -0.20));
    turned(m, Vec3::ZERO, v(0.0, 0.75, 0.42), &[(0.16, 0.0), (0.34, 0.14), (0.36, 0.52), (0.18, 0.72)], 12, SKIN);
    // the end of the rubber, which is its nose
    ball(m, v(0.0, 0.94, -1.46), v(0.20, 0.17, 0.15), 10, 5, rgb(0.16, 0.10, 0.24));
    for s in [-1.0, 1.0] {
        eye(m, v(0.30 * s, 1.36, -0.60), v(0.42 * s, 0.50, -1.0), 0.23, BONE);
    }
    // somebody has drawn a mouth on it with a felt pen
    let line = |t: f32| {
        let a = (t - 0.5) * 2.0;
        v(0.40 * a, 0.66 + 0.20 * a * a, -1.12 + 0.34 * a * a)
    };
    tube(m, &(0..=10).map(|i| line(i as f32 / 10.0)).collect::<Vec<_>>(), &[0.030; 11], 4, rgb(0.16, 0.10, 0.24));
}

/// About where it comes out of the body, along +Z and up. The knot is on the very end.
fn tail(m: &mut MeshData) {
    m.set_limb(LimbTag::Sway, Vec3::ZERO);
    let path = [Vec3::ZERO, v(0.0, 0.34, 0.26), v(0.0, 0.86, 0.38), v(0.0, 1.32, 0.30)];
    let mark = m.mark();
    tube(m, &path, &[0.12, 0.17, 0.16, 0.06], 9, SKIN);
    shade(m, mark);
    let end = path[3];
    ball(m, end, v(0.12, 0.10, 0.12), 8, 4, DEEP);
    turned(m, end, v(0.0, 1.0, -0.25), &[(0.06, 0.04), (0.10, 0.16), (0.20, 0.30), (0.17, 0.31)], 9, LIGHT);
    m.set_limb(LimbTag::Body, Vec3::ZERO);
}

/// What there is of it without the air: flat on the ground, about its middle, and it still looks up.
fn rag(m: &mut MeshData) {
    let outline: Vec<Vec2> = [
        (-0.16, 1.62), (-0.44, 1.22), (-0.30, 0.86), (-0.96, 0.92), (-1.18, 0.62), (-0.52, 0.46), (-0.46, -0.30), (-1.02, -0.46),
        (-1.16, -0.80), (-0.40, -0.72), (-0.30, -1.04), (-0.62, -1.62), (-0.48, -1.92), (-0.14, -1.36), (0.0, -1.18), (0.26, -1.34),
        (0.70, -1.80), (0.86, -1.58), (0.42, -1.02), (0.40, -0.70), (1.10, -0.70), (1.06, -0.36), (0.50, -0.26), (0.54, 0.44),
        (1.22, 0.70), (0.96, 1.00), (0.34, 0.86), (0.40, 1.20), (0.10, 1.66),
    ]
    .into_iter()
    .map(|(x, y): (f32, f32)| Vec2::new(-x, y))
    .rev()
    .collect();
    // (-Z is where its head is: the outline's -Y)
    let lies = Transform::from_xyz(0.0, 0.055, 0.0).with_rotation(Quat::from_rotation_x(-PI * 0.5) * Quat::from_rotation_z(PI));
    let mark = m.mark();
    m.add_extrude(&outline, 0.07, 0.02, lies, SKIN);
    shade(m, mark);
    m.carry_since(mark, |p| p + Vec3::Y * (0.05 + 0.05 * (p.x * 4.0 + p.z * 2.3).sin() * (p.z * 3.1).cos()));
    // creases
    for (a, b) in [((-0.32, -0.62), (0.30, -0.50)), ((-0.36, 0.52), (0.34, 0.62)), ((-0.18, -1.02), (0.22, -0.98))] {
        let q = |p: (f32, f32)| v(p.0, 0.155, p.1);
        wire(m, &[q(a), (q(a) + q(b)) * 0.5 + v(0.0, 0.02, 0.09), q(b)], 0.022, 0.014, 4, DEEP);
    }
    for s in [-1.0, 1.0] {
        disc(m, v(0.16 * s, 0.16, 1.0 * -1.0 - 0.20), Vec3::Y, 0.15, 0.02, 10, Part::Eye, if s > 0.0 { 0 } else { 2 }, BONE);
    }
    let end = v(0.0, 0.12, 1.60);
    turned(m, end, v(0.0, 0.15, 1.0), &[(0.06, 0.0), (0.09, 0.14), (0.18, 0.26), (0.0, 0.27)], 8, LIGHT);
    decal(m, &(0..8).map(|i| Vec2::from_angle(i as f32 / 8.0 * TAU) * 0.14).collect::<Vec<_>>(), at(end + v(0.0, 0.10, 0.0)).with_rotation(Quat::from_rotation_x(-PI * 0.5)), DEEP);
}
