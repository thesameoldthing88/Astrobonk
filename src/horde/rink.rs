//! Who lives on BRRRR-9 (`crate::worlds::brrrr9`), made of the shapes `cast.rs` keeps for everybody.

use super::cast::*;
use super::{Hop, Manner, Part};
use crate::meshkit::{LimbTag, MeshData};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use LimbTag::Body;

/// The ground, in a body's own space.
const FLOOR: f32 = -0.6;
const CORAL: Color = rgb(1.0, 0.42, 0.36);

/// It waddles, when it is up; most of the time it is not (`helper::pose` lays it down).
pub(super) fn manner() -> Manner {
    Manner { steps: 6.0, duty: 0.60, lift: 0.08, bounce: 0.02, lean: 0.0, waddle: 0.10, squash: 0.06, hop: Hop::Still, arms: 0.22, lid: 0.0, temper: -0.30, pupil: 0.50, glow: 0.95, eye: rgb(1.0, 0.99, 0.95), skin: rgb(0.16, 0.26, 0.42), vary: 0.35, ..Manner::default() }
}

/// A plastic penguin with two handles through its head: moulded in two halves, one seam, no
/// feelings. That is what it said on the box.
pub(super) fn helper(navy: Color) -> MeshData {
    let (white, orange, steel) = (rgb(0.97, 0.98, 1.0), rgb(1.0, 0.62, 0.20), rgb(0.78, 0.84, 0.90));
    let mut m = MeshData::new();
    let body = Pot { at: Vec3::ZERO, wide: 1.0, deep: 0.92, profile: &[(0.0, -0.545), (0.30, -0.54), (0.405, -0.42), (0.415, -0.22), (0.350, 0.02), (0.272, 0.16)] };
    body.add(&mut m, 14, navy);
    body.patch(&mut m, (0.0, -0.225), (0.84, 0.285), 12, white);
    shade(&mut m, 0);
    // the seam it was glued along
    for s in [-1.0f32, 1.0] {
        let line: Vec<Vec3> = (0..7).map(|i| { let (p, n) = body.on(PI * 0.5 * s, -0.50 + i as f32 * 0.105); p + n * 0.008 }).collect();
        wire(&mut m, &line, 0.012, 0.012, 4, steel);
    }
    // the scarf somebody put on it at the end of a season, tied at the back
    let wound = |u: f32, w: f32| {
        let a = u * TAU;
        Vec3::new(a.sin(), 0.0, -a.cos()) * (0.300 + 0.045 * (w * PI).sin()) + Vec3::Y * (0.075 + 0.125 * w + 0.016 * (a * 2.0).cos())
    };
    let mark = m.mark();
    sheet(&mut m, 14, 3, wound, CORAL);
    shade(&mut m, mark);
    m.set_limb(LimbTag::Sway, Vec3::new(0.10, 0.13, 0.30));
    wire(&mut m, &[Vec3::new(0.09, 0.13, 0.29), Vec3::new(0.13, 0.02, 0.42), Vec3::new(0.15, -0.14, 0.47)], 0.065, 0.085, 5, CORAL);
    // the head, all one with the rest; a face with two eyes that never meet
    m.set_limb(Body, Vec3::ZERO);
    let mark = m.mark();
    let head = Pot { at: Vec3::new(0.0, 0.0, -0.01), wide: 1.0, deep: 0.98, profile: &[(0.20, 0.17), (0.292, 0.27), (0.300, 0.40), (0.235, 0.53), (0.12, 0.60), (0.0, 0.62)] };
    head.add(&mut m, 14, navy);
    shade(&mut m, mark);
    for s in [-1.0f32, 1.0] {
        head.patch(&mut m, (0.33 * s, 0.375), (0.40, 0.105), 9, white);
    }
    for s in [-1.0f32, 1.0] {
        let (p, n) = head.on(0.42 * s, 0.415);
        eye(&mut m, p + n * 0.016, (n + Vec3::new(0.0, 0.0, -1.2)).normalize(), 0.090, white);
        // two spots of colour, for health
        head.patch(&mut m, (0.86 * s, 0.300), (0.17, 0.036), 6, CORAL);
    }
    spike(&mut m, Vec3::new(0.0, 0.325, -0.27), Vec3::new(0.0, -0.10, -1.0), 0.078, 0.215, 7, orange);
    // the handles: this is what it is for
    let (a, b) = (Vec3::new(-0.52, 0.475, 0.035), Vec3::new(0.52, 0.475, 0.035));
    rod(&mut m, a, b, 0.034, 0.034, 7, steel);
    for (p, s) in [(a, -1.0f32), (b, 1.0)] {
        rod(&mut m, p, p + Vec3::X * 0.20 * -s, 0.056, 0.056, 6, CORAL);
        disc(&mut m, p + Vec3::X * 0.012 * s, Vec3::X * s, 0.062, 0.02, 7, Part::Paint, 0, CORAL);
    }
    // flippers, held out in front of it: come here
    for (s, leg, arm) in SIDES {
        let mark = m.mark();
        m.set_limb(arm, Vec3::new(0.325 * s, 0.06, -0.02));
        let f = |u: f32, w: f32| {
            let a = u * TAU;
            let long = Vec3::new(0.300 * s, 0.07, 0.0).lerp(Vec3::new(0.445 * s, -0.215, -0.330), w);
            let wide = 0.105 * (0.45 + 0.75 * (w * PI * 0.86 + 0.25).sin()) * (1.0 - smooth(0.88, 1.0, w) * 0.75);
            long + Vec3::new(0.035 * a.cos() * s, wide * a.sin(), wide * 0.45 * a.sin())
        };
        sheet(&mut m, 8, 4, f, navy);
        shade(&mut m, mark);
        let mark = m.mark();
        m.set_limb(leg, Vec3::new(0.15 * s, -0.45, 0.0));
        ball(&mut m, Vec3::new(0.155 * s, FLOOR + 0.050, -0.10), Vec3::new(0.125, 0.052, 0.200), 8, 3, orange);
        for t in [-1.0f32, 0.0, 1.0] {
            ball(&mut m, Vec3::new(0.155 * s + 0.070 * t, FLOOR + 0.048, -0.275), Vec3::new(0.042, 0.042, 0.060), 5, 2, orange);
        }
        shade(&mut m, mark);
    }
    m
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
