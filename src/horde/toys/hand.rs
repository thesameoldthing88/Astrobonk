//! THE HAND's pieces, in metres about their own joints (`horde::figures` says how that works; where they
//! are is `bosses::hand`, and `bosses::rig::hand` hangs them there). It is his own glove, forty metres of
//! it: a white one, for the right hand, with ribs where it bends and rubber where it feels. Somebody lost
//! it out of a hatch, and there is nobody in it: whoever gets to look up its sleeve sees that, and a label.
//!
//! The palm lies the way a hand lies on a table: fingers to -Z, its back up, the thumb to the left. A length
//! of a finger begins at its joint and goes to -Z, its back up.

use super::super::cast::*;
use super::super::Part;
use crate::meshkit::{at, tone, MeshData};
use crate::ui::{ink, lettering};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

pub const PALM: usize = 0;
pub const CUFF: usize = 1;
/// The first length of the thumb; then come its others, and the other fingers', from the first to the
/// little one.
pub const BONE: usize = 2;
/// What two of those turn on: the thumb's two joints, then the others'. (By themselves, because a finger
/// that holds a world is drawn out, and its joints have to stay round.)
pub const KNUCKLE: usize = BONE + 15;
pub const COUNT: usize = KNUCKLE + 10;

/// A finger: where it begins on the palm, how long its three lengths are, and how thick it is at each of
/// its joints and at the end.
pub struct Finger {
    pub root: Vec3,
    pub long: [f32; 3],
    pub thick: [f32; 4],
}

/// His thumb first.
pub const FINGERS: [Finger; 5] = [
    Finger { root: Vec3::new(-5.1, -0.5, 1.4), long: [5.4, 4.3, 3.8], thick: [2.25, 2.05, 1.92, 1.74] },
    Finger { root: Vec3::new(-4.55, 0.15, -6.0), long: [5.7, 4.0, 3.5], thick: [1.86, 1.76, 1.68, 1.52] },
    Finger { root: Vec3::new(-1.45, 0.35, -6.6), long: [6.3, 4.5, 3.6], thick: [1.92, 1.82, 1.72, 1.56] },
    Finger { root: Vec3::new(1.65, 0.20, -6.2), long: [5.8, 4.1, 3.5], thick: [1.84, 1.74, 1.66, 1.50] },
    Finger { root: Vec3::new(4.55, -0.10, -5.1), long: [4.5, 3.2, 3.1], thick: [1.66, 1.56, 1.50, 1.36] },
];
/// Where the cuff is made fast, and how long it is.
pub const WRIST: Vec3 = Vec3::new(0.1, 0.0, 6.1);
pub const SLEEVE: f32 = 11.4;
/// ...and how wide it is where it ends.
const MOUTH: f32 = 6.6;

const CLOTH: Color = rgb(0.97, 0.96, 0.94);
const SHADE: Color = rgb(0.70, 0.76, 0.90);
const RIB: Color = rgb(0.84, 0.87, 0.95);
const SEAM: Color = rgb(0.58, 0.64, 0.80);
const LEMON: Color = rgb(1.0, 0.82, 0.16);
const RIND: Color = rgb(0.93, 0.62, 0.10);
const LINING: Color = rgb(0.52, 0.56, 0.74);
const PAPER: Color = rgb(1.0, 0.96, 0.86);
const PRINT: Color = rgb(0.62, 0.12, 0.20);

pub fn pieces() -> Vec<MeshData> {
    let mut all: Vec<MeshData> = (0..COUNT).map(|_| MeshData::new()).collect();
    palm(&mut all[PALM]);
    cuff(&mut all[CUFF]);
    for (f, finger) in FINGERS.iter().enumerate() {
        for k in 0..3 {
            length(&mut all[BONE + f * 3 + k], finger, k);
        }
        for k in 1..3 {
            let (m, r) = (&mut all[KNUCKLE + f * 2 + k - 1], finger.thick[k]);
            ball(m, Vec3::ZERO, Vec3::splat(r * 0.995), 20, 9, CLOTH);
            cloth(m, 0, r);
        }
    }
    all
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// White on top, and what the shade makes of it underneath; `low` is how far down that is.
fn cloth(m: &mut MeshData, since: usize, low: f32) {
    let under = linear(SHADE);
    m.paint_since(since, |p, n, c| c.lerp(under * c, (0.55 * (-n.y).max(0.0) + 0.30 * (-p.y / low).clamp(0.0, 1.0)).clamp(0.0, 0.8)));
}

/// One length of a finger, from its joint to the next, or to its end.
fn length(m: &mut MeshData, finger: &Finger, k: usize) {
    let (long, r0, r1) = (finger.long[k], finger.thick[k], finger.thick[k + 1]);
    let last = k == 2;
    // (one stands next to the last of them, and under the others)
    let seg = if last { 24 } else { 20 };
    // (the first of them ends in the palm, and the others on a joint)
    let mut out: Vec<(f32, f32)> = match k {
        0 => (0..=3).map(|i| -PI * 0.5 + i as f32 / 3.0 * PI * 0.42).map(|a| (r0 * a.cos().max(0.0), r0 * a.sin())).collect(),
        _ => vec![(r0 * 0.96, 0.0)],
    };
    // cloth in folds, where it bends
    let folds = if k == 1 { 3 } else { 2 };
    let (fold, lift) = (if last { 0.40 } else { 0.50 }, 0.075 * r0);
    for i in 0..folds {
        let h = 0.02 * r0 + i as f32 * fold;
        for (u, up) in [(0.0, 0.0), (0.25, 0.72), (0.5, 1.0), (0.75, 0.72)] {
            out.push((r0 * 1.0 + lift * up, h + u * fold));
        }
    }
    let from = 0.02 * r0 + folds as f32 * fold;
    out.push((r0 * 0.985, from + 0.06));
    if last {
        // ...and then nothing is left of it but rubber
        let hem = long * 0.36;
        out.push((r1 * 1.02, hem - 0.10));
        turned(m, Vec3::ZERO, Vec3::NEG_Z, &out, seg, CLOTH);
        cloth(m, 0, r0);
        let cap = m.mark();
        let (fat, end) = (r1 * 1.10, long - hem);
        let mut tip = vec![(r1 * 0.94, -0.02), (fat, 0.10), (fat * 1.02, 0.34), (fat * 0.985, 0.52)];
        // (blunt: a finger, and not a crayon)
        tip.extend((0..=7).map(|i| i as f32 / 7.0 * PI * 0.5).map(|a| (fat * a.cos().max(0.0).powf(0.62), 0.52 + (end - 0.52) * a.sin().powf(0.86))));
        turned(m, Vec3::NEG_Z * hem, Vec3::NEG_Z, &tip, seg, LEMON);
        let (dark, under) = (linear(RIND), linear(tone(LEMON, 0.80)));
        m.paint_since(cap, |p, n, c| {
            let round = ((-p.z - hem) / 0.44).clamp(0.0, 1.0);
            let c = c.lerp(under, 0.5 * (-n.y).max(0.0));
            if round < 0.99 { c.lerp(dark, 0.55 * (1.0 - round)) } else { c }
        });
        // what it feels with: little knobs, five in a row and five in the next
        for i in 0..14 {
            let row = i / 5;
            let (a, h) = ((i % 5) as f32 * 0.42 - 0.84 + if row == 1 { 0.21 } else { 0.0 }, hem + 0.95 + row as f32 * 0.58);
            if h > long - 0.55 || row == 1 && i % 5 == 4 {
                continue;
            }
            let u = (h - hem - 0.52) / (end - 0.52);
            let r = fat * (1.0 - u.max(0.0).powf(2.326)).max(0.0).powf(0.31);
            let n = v(a.sin(), -a.cos(), 0.0);
            ball(m, n * r - Vec3::Z * h, v(0.15, 0.15, 0.15), 6, 3, RIND);
        }
    } else {
        // (a finger is thinner between two joints than at them, and a glove with nobody in it more so)
        let end = long + 0.05;
        for i in 1..=4 {
            let u = i as f32 / 4.0;
            let belly = 1.0 - 0.055 * (u * PI).sin();
            out.push(((r0 + (r1 - r0) * u) * belly * 0.985, from + 0.06 + (end - from - 0.06) * u));
        }
        turned(m, Vec3::ZERO, Vec3::NEG_Z, &out, seg, CLOTH);
        cloth(m, 0, r0);
    }
    // the seams, down both sides
    let stop = if last { long * 0.33 } else { long * 0.96 };
    for s in [-1.0f32, 1.0] {
        seam(m, (0..=5).map(|i| {
            let h = from + 0.10 + (stop - from - 0.10).max(0.05) * i as f32 / 5.0;
            let u = (h / long).clamp(0.0, 1.0);
            let r = (r0 + (r1 - r0) * u) * 1.012;
            (v(s * r, -0.10 * r, -h), v(s, 0.0, 0.0))
        }), 0.075, SEAM);
    }
}

/// A line sewn along `path` (where, and which way it faces).
fn seam(m: &mut MeshData, path: impl Iterator<Item = (Vec3, Vec3)>, wide: f32, col: Color) {
    let path: Vec<(Vec3, Vec3)> = path.collect();
    for w in path.windows(2) {
        let ((a, n), (b, q)) = (w[0], w[1]);
        let side = |n: Vec3| (b - a).cross(n).normalize_or(Vec3::X) * wide;
        let (s, t) = (side(n), side(q));
        m.add_quad([a - s, a + s, b + t, b - t], col);
    }
}

/// The hand itself: a cushion, thick where the thumb is, that gets narrow toward the wrist.
fn palm(m: &mut MeshData) {
    let half = v(6.75, 2.55, 7.0);
    // over (or under) it, `a` across and `b` along, both -1 to 1
    let skin = |a: f32, b: f32, up: f32| {
        let long = b * half.z;
        let narrow = 1.0 - 0.20 * smooth(0.0, half.z, long) - 0.05 * smooth(-3.0, -half.z, long);
        let (x, z) = (a * half.x * narrow, long);
        let round = (1.0 - a.abs().powf(3.4)).max(0.0) * (1.0 - b.abs().powf(4.6)).max(0.0);
        let mut y = half.y * round.powf(0.42) * up;
        if up > 0.0 {
            // the back of it is a hill, and the knuckles are four more
            y += 0.45 * (1.0 - a * a) * (1.0 - b * b);
            for f in &FINGERS[1..] {
                y += 0.42 * (-((x - f.root.x) / 1.15).powi(2) - ((z - f.root.z - 0.9) / 1.3).powi(2)).exp();
            }
        } else {
            // the ball of the thumb, the heel of the hand, and the hollow between them
            y -= 1.05 * (-((x + 3.6) / 2.4).powi(2) - ((z - 1.6) / 3.6).powi(2)).exp();
            y -= 0.60 * (-((x - 3.9) / 2.0).powi(2) - ((z - 1.4) / 4.2).powi(2)).exp();
            y -= 0.45 * (-((z + 4.7) / 1.4).powi(2)).exp() * (1.0 - a.powi(4));
            y += 0.55 * (-((x - 0.5) / 2.3).powi(2) - ((z + 0.6) / 3.0).powi(2)).exp();
        }
        v(x, y, z)
    };
    let mark = m.mark();
    m.add_patch(20, 18, |a, b| skin(a * 2.0 - 1.0, 1.0 - b * 2.0, 1.0), Transform::IDENTITY, CLOTH);
    m.add_patch(20, 18, |a, b| skin(1.0 - a * 2.0, 1.0 - b * 2.0, -1.0), Transform::IDENTITY, CLOTH);
    cloth(m, mark, half.y + 1.0);
    // the pad it holds things with: rubber, as his fingertips are, and worn
    let (grey, palm_side) = (rgb(0.72, 0.78, 0.92), |a: f32, b: f32| skin(a, b, -1.0) - Vec3::Y * 0.05);
    let mark = m.mark();
    m.add_patch(12, 10, |a, b| palm_side(0.80 - a * 1.52, 0.52 - b * 1.30), Transform::IDENTITY, grey);
    let deep = linear(tone(grey, 0.72));
    m.paint_since(mark, |_, _, c| c.lerp(deep, 0.35));
    // the lines in it, which is where one would read how long it has been
    for path in [
        [(-0.62, -0.60), (-0.30, -0.30), (-0.20, 0.10), (-0.34, 0.46)],
        [(-0.66, -0.52), (-0.10, -0.34), (0.38, -0.16), (0.74, 0.12)],
        [(-0.34, -0.72), (0.10, -0.58), (0.44, -0.52), (0.78, -0.40)],
    ] {
        let on = |i: usize| {
            let t = i as f32 / 10.0 * 3.0;
            let (k, u) = ((t as usize).min(2), t - (t as usize).min(2) as f32);
            let (a, b) = (Vec2::from(path[k]), Vec2::from(path[k + 1]));
            let q = a.lerp(b, u);
            (skin(q.x, q.y, -1.0) - Vec3::Y * 0.09, Vec3::NEG_Y)
        };
        seam(m, (0..=10).map(on), 0.11, SEAM);
    }
    // a strap over the back of it, with a buckle: somebody put this on him, once, and did it up
    let over = |a: f32, b: f32, lift: f32| skin(a, b, 1.0) + Vec3::Y * lift;
    m.add_patch(18, 2, |a, b| over(a * 1.988 - 0.994, 0.34 - b * 0.22, 0.10), Transform::IDENTITY, LEMON);
    for b in [0.34f32, 0.12] {
        m.add_patch(18, 1, |a, u| over(a * 1.988 - 0.994, b + 0.012 - u * 0.024, 0.13), Transform::IDENTITY, RIND);
    }
    // (it goes round, and in under the rubber)
    for s in [-1.0f32, 1.0] {
        let under = |a: f32, b: f32| skin(s * (0.996 - 0.24 * a), if s > 0.0 { 0.34 - b * 0.22 } else { 0.12 + b * 0.22 }, -1.0) - Vec3::Y * 0.10;
        m.add_patch(4, 2, under, Transform::IDENTITY, LEMON);
    }
    let buckle = over(0.10, 0.23, 0.16);
    for (x, z, w, d) in [(0.0, -0.95, 1.30, 0.17), (0.0, 0.95, 1.30, 0.17), (-1.15, 0.0, 0.17, 1.05), (1.15, 0.0, 0.17, 1.05)] {
        pillow(m, buckle + v(x, 0.10, z), v(w, 0.17, d), 5.0, STEEL);
    }
    rod(m, buckle + v(-0.1, 0.24, -0.85), buckle + v(-0.1, 0.24, 0.85), 0.11, 0.11, 6, tone(STEEL, 0.7));
    // three darts over the back, from the knuckles to the strap
    for (x, z) in [(-3.0f32, 0.0f32), (0.1, 0.0), (3.1, 0.0)] {
        seam(m, (0..=6).map(|i| {
            let b = -0.78 + i as f32 / 6.0 * 0.70 + z;
            (over(x / half.x, b, 0.05), Vec3::Y)
        }), 0.09, SEAM);
    }
}

/// From the wrist to where the arm would be. About the wrist, going to +Z.
fn cuff(m: &mut MeshData) {
    let oval = |m: &mut MeshData, since: usize| m.deform_since(since, |p| v(p.x, p.y * (0.74 + 0.20 * smooth(0.0, SLEEVE, p.z)), p.z));
    let mark = m.mark();
    // a wrist in folds
    let mut out: Vec<(f32, f32)> = vec![(3.2, -2.6), (4.35, -1.7), (4.7, -0.9)];
    for i in 0..3 {
        let h = -0.6 + i as f32 * 0.86;
        out.extend([(4.55, h), (4.92, h + 0.22), (5.02, h + 0.43), (4.92, h + 0.64)]);
    }
    out.push((4.55, 2.0));
    turned(m, Vec3::ZERO, Vec3::Z, &out, 28, RIB);
    cloth(m, mark, 5.0);
    // the ring it was locked on by, with three catches, and one of them is open
    turned(m, Vec3::Z * 1.9, Vec3::Z, &[(4.5, 0.0), (5.45, 0.10), (5.62, 0.35), (5.62, 0.95), (5.45, 1.22), (4.6, 1.32)], 28, STEEL);
    for i in 0..3 {
        let a = 0.9 + i as f32 * TAU / 3.0;
        let n = v(a.cos(), a.sin(), 0.0);
        let q = Quat::from_rotation_z(a - PI * 0.5) * Quat::from_rotation_x(if i == 1 { -0.55 } else { 0.0 });
        let k = m.mark();
        m.add_box(v(1.5, 0.42, 1.05), at(Vec3::ZERO), tone(STEEL, 0.62));
        m.deform_since(k, |p| q * p + n * (5.78 + if i == 1 { 0.25 } else { 0.0 }) + Vec3::Z * 2.55);
    }
    // the sleeve: it gets wider, there is a stripe round it that says whose it was, and it ends in a hem
    let white = m.mark();
    turned(m, Vec3::Z * 3.1, Vec3::Z, &[(4.9, 0.0), (5.25, 0.12), (5.45, 1.4), (5.70, 3.0), (5.95, 4.6), (6.22, 6.4), (6.40, 7.5)], 28, CLOTH);
    cloth(m, white, 6.0);
    turned(m, Vec3::Z * 6.0, Vec3::Z, &[(5.70, -0.02), (5.80, 0.02), (6.02, 1.70), (5.92, 1.74)], 28, LEMON);
    let hem = m.mark();
    let end = SLEEVE;
    turned(m, Vec3::ZERO, Vec3::Z, &[(6.30, end - 0.95), (MOUTH + 0.02, end - 0.86), (MOUTH + 0.12, end - 0.40), (MOUTH, end - 0.06), (MOUTH - 0.28, end), (MOUTH - 0.55, end - 0.10), (MOUTH - 0.62, end - 0.45)], 28, RIB);
    cloth(m, hem, 7.0);
    // and in there is nobody. The lining, which gets dark the further one looks
    let inside = m.mark();
    turned(m, Vec3::ZERO, Vec3::Z, &SLOPE.map(|(r, y)| (r, end - y)), 28, LINING);
    let night = linear(rgb(0.055, 0.045, 0.11));
    m.paint_since(inside, |p, _, c| c.lerp(night, smooth(end - 1.2, end - 7.8, p.z)));
    disc(m, Vec3::Z * (end - 8.9), Vec3::Z, 4.35, 0.0, 18, Part::Hole, 0, rgb(0.05, 0.04, 0.10));
    oval(m, mark);
    label(m, end);
}

/// The lining of the sleeve: how wide it is, how far in from the hem. (What is sewn to it asks here.)
const SLOPE: [(f32, f32); 6] = [(MOUTH - 0.60, 0.40), (MOUTH - 0.75, 1.6), (MOUTH - 0.95, 3.4), (5.3, 5.6), (4.8, 7.6), (4.3, 9.0)];

fn lining(y: f32) -> f32 {
    let i = SLOPE.iter().rposition(|s| s.1 <= y).unwrap_or(0).min(SLOPE.len() - 2);
    let (a, b) = (SLOPE[i], SLOPE[i + 1]);
    a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1)
}

/// Sewn to the inside of the sleeve, where his mother would have looked for it. (On the side its back is
/// on: when it goes, over on its back, that is the floor of the sleeve, and whoever stands behind it and
/// looks up into it reads it.)
fn label(m: &mut MeshData, end: f32) {
    let (half, tall) = (4.9, 5.7);
    // on the curve of the lining, a finger's breadth off it: `x` across, `y` in from the hem
    let on = |x: f32, y: f32, lift: f32| {
        let z = end - 0.95 - y;
        // (it is laid out of flat pieces, and the lining out of others)
        let r = lining(y + 0.95) - 0.12;
        let a = x / r;
        v(-(a.sin() * r), (a.cos() * r) * (0.74 + 0.20 * smooth(0.0, SLEEVE, z)) - lift, z)
    };
    m.add_patch(14, 6, |a, b| on((a * 2.0 - 1.0) * half, b * tall, 0.10), Transform::IDENTITY, PAPER);
    // four stitches, one at each corner, in the wrong colour
    for (x, y) in [(-1.0f32, 0.05f32), (1.0, 0.05), (-1.0, 0.95), (1.0, 0.95)] {
        let c = (x * half * 0.95, y * tall);
        seam(m, [(-0.16, -0.16), (0.16, 0.16)].into_iter().map(|(p, q)| (on(c.0 + p, c.1 + q, 0.15), Vec3::NEG_Y)), 0.045, LEMON);
        seam(m, [(-0.16, 0.16), (0.16, -0.16)].into_iter().map(|(p, q)| (on(c.0 + p, c.1 + q, 0.15), Vec3::NEG_Y)), 0.045, LEMON);
    }
    // (large: it is read once, from sixty metres off, by somebody who is waving)
    const HIGH: f32 = 1.42;
    for (line, words) in ["IF FOUND", "PLEASE", "RETURN"].into_iter().enumerate() {
        let size = HIGH / 700.0;
        let mut pen = 0.0;
        let mut strokes: Vec<Vec<Vec2>> = Vec::new();
        for c in words.chars() {
            let Some(l) = lettering::letter(c, lettering::Hand::Display).filter(|_| c != ' ') else {
                pen += 330.0;
                continue;
            };
            let mut right = 0.0f32;
            for run in ink::pen(l.path, 2.4) {
                right = run.pts.iter().fold(right, |r, p| r.max(p.x));
                strokes.push(run.pts.iter().map(|p| *p + Vec2::X * pen).collect());
            }
            pen += right + 190.0;
        }
        let wide = (pen - 190.0) * size;
        let k = (half * 1.80 / wide).min(1.0);
        let top = 0.32 + line as f32 * 1.80;
        // (whoever looks into it from behind has its right on his right, and further in is up)
        let lay = |p: Vec2| (on((p.x * size - wide * 0.5) * k, tall - top - (1.0 - p.y / 700.0) * HIGH, 0.14), Vec3::NEG_Y);
        for run in &strokes {
            // (a letter is a few straight pieces: nobody will ever stand that near)
            let step = (run.len() / 7).max(1);
            let mut pts: Vec<Vec2> = run.iter().copied().step_by(step).collect();
            if pts.last() != run.last() {
                pts.extend(run.last());
            }
            if pts.len() > 1 {
                seam(m, pts.into_iter().map(lay), 0.150, PRINT);
            }
        }
    }
}
