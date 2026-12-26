//! The four that are the size of houses, and the beads one of them is strung from.
//!
//! A boss is read from twenty metres away and from right underneath, so each has one big shape,
//! one face, and a few things that are late: aerials, cables, a pair of scales. The hit sizes
//! are the simulation's (`scale * 0.55`), and the bodies are built to them.

use super::cast::*;
use super::{Hop, Manner, Part};
use crate::content::enemies::BossKind;
use crate::meshkit::{at, tone, LimbTag, MeshData};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use LimbTag::{ArmR, Hang, Jaw, Roll, Slide, Spin, Strike, Sway};

const GOLD: Color = Color::srgb(0.93, 0.70, 0.26);
const PINK: Color = Color::srgb(1.0, 0.56, 0.74);
const TEAL: Color = Color::srgb(0.24, 0.70, 0.72);

/// Judge Anubot's searchlight as he is modelled: where it is hung, and which way it looks.
const LAMP: (Vec3, Vec3) = (Vec3::new(-0.115, 1.012, -0.215), Vec3::new(-0.099, -0.060, -0.993));

/// How far he goes down to look at you (`horde.wgsl` has the same): over his bench, how much of
/// that the head takes back, his hands, and his hips. The camera looks down on Milo, so a colossus
/// who stands up straight has no face at all: it is above the picture, or behind the clock
/// (`horde::act` says when he does what).
pub(super) const BOW: [f32; 4] = [1.15, 0.95, 0.60, 0.17];
/// How far of that he is down while his light is lit.
pub(super) const LAMP_BOW: f32 = 0.85;
/// How far up his spine the stiff parts of him hang: `anubot` gives it to them as a joint. (Out to
/// the side: an arm.)
const SHOULDERS: Vec3 = Vec3::new(-1.0, 0.33, 0.0);
const SKULL: Vec3 = Vec3::new(0.0, 0.70, 0.0);

/// `horde.wgsl`'s bow, for something that is part of the head.
fn leant(p: Vec3, bow: f32) -> Vec3 {
    let (belt, nape) = (v(0.0, -0.06, 0.02), v(0.0, 0.40, 0.02));
    let p = Quat::from_rotation_x(bow * BOW[1]) * (p - nape) + nape;
    Quat::from_rotation_x(-bow * BOW[0]) * (p - belt) + belt - Vec3::Y * bow * BOW[3]
}

/// The same once he is bent behind it, in his size, from the ground under him: the Verdict Beam
/// starts there.
fn lamp() -> Vec3 {
    let p = leant(head_down(LAMP.0 + LAMP.1 * 0.17), LAMP_BOW) + Vec3::Y * 0.6;
    // (`pose` in horde.wgsl at full heat: an eighth shorter, and leaning back)
    let (tall, lean) = (0.88f32, 0.20);
    Quat::from_rotation_x(lean) * v(p.x / tall.sqrt(), p.y * tall, p.z / tall.sqrt())
}

/// He is drawn like the statue in the temple and then pressed together like the toy of it: a
/// broad chest on short legs, and a great head down between the shoulders. Milo's camera looks
/// down on Milo, and what is much over five metres up is off the top of the screen: that may
/// not be a judge's face.
fn stout(p: Vec3) -> Vec3 {
    let y = if p.y < -0.45 {
        p.y
    } else if p.y < 0.0 {
        -0.45 + (p.y + 0.45) * 0.70
    } else {
        -0.135 + p.y * 0.86
    };
    let broad = ((p.y - 0.10) / 0.40).clamp(0.0, 1.0);
    v(p.x * (1.0 + 0.16 * broad), y, p.z)
}

fn head_down(p: Vec3) -> Vec3 {
    let t = ((p.y - 0.66) / 0.24).clamp(0.0, 1.0);
    let k = 1.0 + 0.34 * t * t * (3.0 - 2.0 * t);
    v(p.x * k, 0.30 + (p.y - 0.70) * if p.y > 0.70 { 1.30 } else { 0.86 }, p.z * k - 0.06)
}

pub(super) fn manner(kind: BossKind) -> Manner {
    // (every boss walks as a Bruiser in the simulation, so they all share its hop)
    let m = Manner { hop: Hop::Stomp, vary: 0.0, ..default() };
    match kind {
        // a toddler: all of it wobbles
        BossKind::CraterpillarJr => Manner { steps: 7.8, duty: 0.6, lift: 0.12, bounce: 0.05, lean: 0.10, waddle: 0.16, squash: 0.12, ripple: 1.0, spin: 9.0, lid: 0.02, temper: 0.12, pupil: 0.52, eye: rgb(1.0, 0.95, 0.66), glow: 1.0, loose: 0.8, ..m },
        BossKind::RoverGoneWrong => Manner { steps: 2.2, lift: 0.0, bounce: 0.012, lean: 0.05, waddle: 0.035, squash: 0.03, arms: 0.16, jaw: -0.55, pupil: 0.22, eye: rgb(0.62, 0.95, 1.0), glow: 1.1, loose: 0.62, ..m },
        BossKind::Craterpillar => Manner { steps: 9.2, duty: 0.66, lift: 0.10, bounce: 0.02, lean: 0.04, waddle: 0.05, squash: 0.04, ripple: 1.0, arms: 0.10, lid: 0.10, temper: 0.55, pupil: 0.34, eye: rgb(1.0, 0.86, 0.42), glow: 1.15, loose: 0.7, ..m },
        // (they are put where they go: `bosses::rig`)
        BossKind::HollowCosmonaut | BossKind::WelcomeCommittee | BossKind::Prospector9 | BossKind::PartyLine | BossKind::Ballerina => super::figures::manner(kind, Manner { hop: Hop::Still, ..m }),
        BossKind::Anubot => Manner { steps: 4.2, duty: 0.72, lift: 0.10, bounce: 0.02, lean: 0.05, waddle: 0.05, squash: 0.02, arms: 0.22, jaw: -0.42, lid: 0.24, temper: 0.62, pupil: 0.30, eye: rgb(0.66, 0.96, 1.0), skin: rgb(0.16, 0.17, 0.30), glow: 1.2, loose: 0.30, ..m },
    }
}

pub(super) fn bead_manner() -> Manner {
    Manner { hop: Hop::Still, steps: 2.2, duty: 0.5, lift: 0.14, bounce: 0.0, lean: 0.0, waddle: 0.0, squash: 0.0, lid: 0.05, eye: rgb(1.0, 0.86, 0.42), glow: 1.1, loose: 0.8, ..default() }
}

pub(super) fn model(kind: BossKind) -> MeshData {
    let own = kind.def().color;
    match kind {
        BossKind::CraterpillarJr => craterpillar_jr(own),
        BossKind::RoverGoneWrong => rover(own),
        BossKind::Craterpillar => craterpillar(own),
        BossKind::Anubot => anubot(own),
        BossKind::HollowCosmonaut | BossKind::WelcomeCommittee | BossKind::Prospector9 | BossKind::PartyLine | BossKind::Ballerina => super::figures::whole(kind),
    }
}

/// A boot, dangling: a leg from the hip and a foot under it.
fn boot(m: &mut MeshData, tag: LimbTag, hip: Vec3, foot: Vec3, k: f32, color: Color, sole: Color) {
    let mark = m.mark();
    m.set_limb(tag, hip);
    rod(m, hip, foot + Vec3::Y * 0.04 * k, 0.10 * k, 0.085 * k, 7, color);
    turned(m, foot + Vec3::Y * 0.02 * k, Vec3::Y, &[(0.115 * k, 0.0), (0.12 * k, 0.05 * k), (0.078 * k, 0.09 * k)], 8, sole);
    ball(m, foot + v(0.0, -0.01 * k, -0.07 * k), v(0.135, 0.075, 0.20) * k, 8, 4, sole);
    shade(m, mark);
}

/// A window into somebody's helmet: the collar it is screwed on by, its bolts, and the glass.
#[allow(clippy::too_many_arguments)]
fn porthole(m: &mut MeshData, p: Vec3, out: Vec3, r: f32, seg: usize, bolts: usize, inside: usize, trim: Color) {
    let out = out.normalize();
    turned(m, p, out, &[(r * 1.05, -0.30 * r), (r * 1.08, 0.16 * r), (r * 1.24, 0.20 * r), (r * 1.24, 0.42 * r), (r * 0.98, 0.50 * r)], seg, trim);
    let right = out.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = right.cross(out);
    for i in 0..bolts {
        let a = (i as f32 + 0.5) / bolts as f32 * TAU;
        ball(m, p + out * 0.44 * r + (right * a.cos() + up * a.sin()) * r * 1.13, Vec3::splat(0.085 * r), 4, 2, tone(trim, 0.55));
    }
    disc(m, p + out * 0.40 * r, out, r, 0.30 * r, seg, Part::Visor, inside, rgb(0.10, 0.12, 0.20));
}

/// A crater: a pale lip and a dark floor, painted on `pot`.
fn dent(m: &mut MeshData, pot: &Pot, centre: (f32, f32), r: f32, lip: Color, floor: Color) {
    pot.patch_as(m, centre, (r * 2.0, r), 9, 0.012, lip);
    pot.patch_as(m, (centre.0, centre.1 - r * 0.10), (r * 1.5, r * 0.72), 9, 0.022, floor);
}

/// The oldest helmet of them all, at the head of the rest.
fn craterpillar(shell: Color) -> MeshData {
    let (worn, trim) = (rgb(0.70, 0.66, 0.60), rgb(0.86, 0.62, 0.24));
    let (iron, dark) = (rgb(0.36, 0.38, 0.48), rgb(0.20, 0.20, 0.28));
    let mut m = MeshData::new();
    let helmet = Pot {
        at: v(0.0, 0.06, 0.02),
        wide: 1.04,
        deep: 1.0,
        profile: &[(0.0, -0.56), (0.28, -0.53), (0.47, -0.40), (0.585, -0.19), (0.61, 0.03), (0.57, 0.23), (0.45, 0.42), (0.26, 0.55), (0.0, 0.60)],
    };
    helmet.add(&mut m, 20, shell);
    for (c, r) in [((1.75, 0.18), 0.12), ((-1.95, 0.02), 0.14), ((2.6, 0.30), 0.10), ((-2.55, 0.33), 0.085), ((1.60, -0.16), 0.07), ((-1.45, 0.30), 0.06), ((0.55, 0.47), 0.055)] {
        dent(&mut m, &helmet, c, r, tone(shell, 1.08), worn);
    }
    // (cut off flat where the neck ring goes on, or the back of it bulges out through that)
    let neck = |p: Vec3| p.with_z(p.z.min(0.36));
    m.deform_since(0, neck);
    shade(&mut m, 0);
    // a stripe over the top, from when somebody was proud of it
    let mark = m.mark();
    for s in [-1.0f32, 1.0] {
        let f = |u: f32, w: f32| {
            let a = 0.55 + (PI - 0.75) * w; // from the brow over the crown to the nape
            let (p, n) = helmet.toward(v(0.15 * s + (0.5 - u) * 0.15, a.sin(), -a.cos()));
            neck(p + n * 0.012)
        };
        m.add_patch(1, 12, f, Transform::IDENTITY, rgb(0.20, 0.36, 0.62));
    }
    shade(&mut m, mark);
    // the window it looks out of
    let (c, out) = (v(0.0, 0.10, -0.40), v(0.0, 0.03, -1.0));
    let mark = m.mark();
    turned(&mut m, c, out, &[(0.50, -0.04), (0.515, 0.10), (0.565, 0.13), (0.565, 0.21), (0.47, 0.245)], 20, trim);
    for i in 0..10 {
        let a = (i as f32 + 0.5) / 10.0 * TAU;
        ball(&mut m, c + v(a.cos() * 0.525, a.sin() * 0.525, -0.215), Vec3::splat(0.034), 5, 2, tone(trim, 0.5));
    }
    shade(&mut m, mark);
    disc(&mut m, c + v(0.0, 0.006, -0.20), out, 0.475, 0.13, 20, Part::Visor, 0, rgb(0.10, 0.12, 0.20));
    // a sunshade pulled down into a scowl: out over the ring first, and down once it is past it
    let brow = |k: f32| {
        move |u: f32, w: f32| {
            let a = PI * (0.06 + 0.88 * u);
            let (over, past) = ((w * 3.0).min(1.0), (w * 1.5 - 0.5).max(0.0));
            let scowl = 1.0 - (2.0 * u - 1.0).abs();
            let r = 0.592 + 0.03 * k;
            v(a.cos() * r, 0.10 + a.sin() * r - 0.23 * scowl * past, -0.45 - 0.195 * over - 0.24 * past * (0.35 + 0.65 * a.sin()) - 0.012 * k)
        }
    };
    let mark = m.mark();
    m.add_patch(14, 3, brow(1.0), Transform::IDENTITY, iron);
    m.add_patch(14, 3, |u, w| brow(0.0)(1.0 - u, w), Transform::IDENTITY, dark);
    shade(&mut m, mark);
    // a plaster over the crack
    for q in [0.7, -0.75] {
        m.add_extrude(&round_rect(0.23, 0.074, 0.034, 1), 0.030, 0.008, at(v(0.36, 0.43, -0.28)).with_rotation(Quat::from_euler(EulerRot::YXZ, -0.75, 0.62, q)), rgb(1.0, 0.80, 0.70));
    }
    // the ring it locked onto a suit by, and the headphones
    let mark = m.mark();
    turned(&mut m, v(0.0, 0.02, 0.34), Vec3::Z, &[(0.50, 0.0), (0.575, 0.02), (0.575, 0.12), (0.47, 0.15)], 20, trim);
    turned(&mut m, v(0.0, 0.02, 0.34), Vec3::Z, &[(0.47, 0.15), (0.0, 0.06)], 20, MAW);
    for s in [-1.0, 1.0] {
        let p = v(0.57 * s, 0.06, 0.02);
        turned(&mut m, p, Vec3::X * s, &[(0.235, 0.0), (0.235, 0.09), (0.19, 0.12), (0.0, 0.13)], 14, iron);
        turned(&mut m, p + Vec3::X * s * 0.125, Vec3::X * s, &[(0.12, 0.0), (0.10, 0.03), (0.0, 0.035)], 10, trim);
    }
    shade(&mut m, mark);
    for (s, leg, arm) in SIDES {
        // aerials
        let root = v(0.24 * s, 0.585, -0.10);
        m.set_limb(Sway, root);
        turned(&mut m, root - Vec3::Y * 0.02, Vec3::Y, &[(0.075, 0.0), (0.05, 0.07)], 8, iron);
        m.add_tube(&[root, v(0.34 * s, 0.90, -0.10), v(0.50 * s, 1.10, -0.20), v(0.66 * s, 1.14, -0.36)], &[0.034, 0.028, 0.024, 0.02], 6, Transform::IDENTITY, dark);
        let mark = m.mark();
        ball(&mut m, v(0.68 * s, 1.14, -0.39), Vec3::splat(0.085), 9, 5, rgb(1.0, 0.90, 0.50));
        m.uv_since(mark, |_, _| Part::Bulb.uv(0, Vec2::ZERO));
        // the clamps of its neck ring: it bites with them
        let mark = m.mark();
        let hinge = v(0.44 * s, -0.24, -0.28);
        m.set_limb(arm, hinge);
        ball(&mut m, hinge, Vec3::splat(0.125), 8, 5, trim);
        m.add_tube(&[hinge, v(0.60 * s, -0.34, -0.56), v(0.50 * s, -0.40, -0.86), v(0.20 * s, -0.40, -1.04)], &[0.105, 0.125, 0.095, 0.012], 8, Transform::IDENTITY, iron);
        m.paint_since(mark, |p, _, c| if p.z < -0.84 { linear(BONE) } else { c });
        for (z, x) in [(-0.62, 0.50), (-0.80, 0.42)] {
            spike(&mut m, v(x * s, -0.38, z), v(-1.0 * s, 0.0, -0.45), 0.045, 0.13, 5, BONE);
        }
        shade(&mut m, mark);
        for z in [-0.18, 0.10, 0.38] {
            boot(&mut m, leg, v(0.28 * s, -0.24, z * 0.9), v(0.40 * s, -0.53, z), 1.05, iron, rgb(0.86, 0.84, 0.78));
        }
    }
    m
}

/// One old helmet threaded on the string by its neck, its window looking out to one side.
pub(super) fn bead(i: usize) -> MeshData {
    let s = if i % 2 == 0 { 1.0 } else { -1.0 };
    // whose it was: shell, trim, stripe
    let (shell, trim, stripe) = [
        (rgb(0.93, 0.92, 0.88), GOLD, rgb(0.24, 0.40, 0.68)),
        (rgb(0.95, 0.76, 0.28), rgb(0.30, 0.28, 0.32), rgb(0.24, 0.22, 0.26)),
        (rgb(0.78, 0.50, 0.26), rgb(0.42, 0.66, 0.58), rgb(0.62, 0.36, 0.18)),
        (rgb(0.45, 0.72, 0.92), rgb(0.95, 0.95, 0.97), rgb(0.98, 0.98, 1.0)),
        (rgb(0.60, 0.84, 0.66), rgb(0.86, 0.80, 0.62), rgb(0.95, 0.96, 0.90)),
        (rgb(0.40, 0.42, 0.52), rgb(0.72, 0.76, 0.84), rgb(0.62, 0.54, 0.86)),
    ][i % 6];
    let mut m = MeshData::new();
    let (nape, f) = (v(0.0, 0.0, 0.32), Vec3::NEG_Z);
    // (what is behind the last of them looks into its neck)
    turned(&mut m, nape, f, &[(0.0, 0.16), (0.30, 0.0)], 18, MAW);
    turned(&mut m, nape, f, &[(0.30, 0.0), (0.475, 0.0), (0.505, 0.03), (0.505, 0.115), (0.445, 0.13)], 18, trim);
    turned(&mut m, nape, f, &[(0.445, 0.13), (0.475, 0.22)], 18, shell);
    turned(&mut m, nape, f, &[(0.475, 0.22), (0.480, 0.33)], 18, stripe);
    turned(&mut m, nape, f, &[(0.480, 0.33), (0.44, 0.48), (0.31, 0.63), (0.0, 0.72)], 18, shell);
    shade(&mut m, 0);
    let mark = m.mark();
    let out = v(0.80 * s, 0.60, 0.0);
    porthole(&mut m, out * 0.40, out, 0.235, 16, 6, 1 + i % 7, trim);
    // what is left of its headphones, on the other cheek
    turned(&mut m, v(-0.43 * s, 0.10, 0.02), v(-1.0 * s, 0.15, 0.0), &[(0.17, 0.0), (0.165, 0.09), (0.10, 0.12), (0.0, 0.12)], 11, trim);
    shade(&mut m, mark);
    // every one of them was listening
    let root = v(-0.10 * s, 0.45, 0.02);
    m.set_limb(Sway, root);
    wire(&mut m, &[root, v(-0.13 * s, 0.70, 0.05), v(-0.21 * s, 0.86, 0.12)], 0.024, 0.014, 5, tone(trim, 0.7));
    ball(&mut m, v(-0.215 * s, 0.875, 0.125), Vec3::splat(0.045), 6, 4, shell);
    for (k, leg, _) in SIDES {
        boot(&mut m, leg, v(0.24 * k, -0.26, 0.03), v(0.35 * k, -0.53, 0.03), 0.92, tone(trim, 0.8), RUBBER);
    }
    m
}

/// The same thing, at an age when everything still fits in its mouth.
fn craterpillar_jr(sky: Color) -> MeshData {
    let (cream, sun) = (rgb(0.98, 0.95, 0.86), rgb(1.0, 0.84, 0.36));
    let mut m = MeshData::new();
    // a helmet several sizes too big
    let helmet = Pot {
        at: v(0.0, 0.10, -0.12),
        wide: 1.05,
        deep: 1.0,
        profile: &[(0.0, -0.50), (0.26, -0.47), (0.43, -0.34), (0.52, -0.14), (0.53, 0.04), (0.48, 0.24), (0.35, 0.40), (0.18, 0.49), (0.0, 0.52)],
    };
    helmet.add(&mut m, 18, cream);
    shade(&mut m, 0);
    let (c, out) = (v(0.0, 0.12, -0.46), v(0.0, 0.06, -1.0));
    let mark = m.mark();
    turned(&mut m, c, out, &[(0.44, -0.10), (0.45, 0.08), (0.495, 0.10), (0.495, 0.165), (0.41, 0.195)], 20, sky);
    turned(&mut m, v(0.0, 0.08, 0.24), Vec3::Z, &[(0.38, 0.0), (0.44, 0.02), (0.44, 0.10), (0.34, 0.12)], 16, sky);
    turned(&mut m, v(0.0, 0.08, 0.24), Vec3::Z, &[(0.34, 0.12), (0.0, 0.05)], 16, MAW);
    shade(&mut m, mark);
    disc(&mut m, c + v(0.0, 0.006, -0.155), out, 0.415, 0.12, 20, Part::Visor, 0, rgb(0.10, 0.12, 0.20));
    // its dummy, stuck to the outside of the glass
    let p = c + v(0.0, -0.205, -0.245);
    let o = v(0.0, -0.14, -1.0);
    turned(&mut m, p, o, &[(0.0, -0.02), (0.125, -0.02), (0.135, 0.012), (0.125, 0.04), (0.0, 0.045)], 14, PINK);
    ball(&mut m, p + v(0.0, -0.005, -0.06), Vec3::splat(0.05), 7, 4, sun);
    m.set_limb(Sway, p);
    m.add_torus(0.068, 0.017, 11, 4, at(p + v(0.0, -0.075, -0.085)).with_rotation(Quat::from_rotation_x(PI * 0.5 - 0.15)), sun);
    // a cap with a propeller, for going home by
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    let crown = v(0.0, 0.50, -0.12);
    let mark = m.mark();
    let tilt = Quat::from_rotation_arc(Vec3::Y, v(0.0, 1.0, 0.12).normalize());
    for i in 0..8 {
        // gore by gore, so the colours meet at a seam
        let gore = |u: f32, w: f32| {
            let a = -(i as f32 + u) * TAU / 8.0;
            let b = w * PI * 0.5;
            crown + tilt * v(a.cos() * b.cos() * 0.385, 0.18 * b.sin(), a.sin() * b.cos() * 0.385)
        };
        m.add_patch(2, 3, gore, Transform::IDENTITY, if i % 2 == 0 { PINK } else { sun });
    }
    shade(&mut m, mark);
    let mast = crown + v(0.0, 0.16, 0.02);
    rod(&mut m, mast, mast + Vec3::Y * 0.12, 0.022, 0.018, 5, RUBBER);
    let hub = mast + Vec3::Y * 0.12;
    m.set_limb(Spin, hub);
    for q in [0.0, PI] {
        let r = Quat::from_rotation_y(q);
        m.add_ball(v(0.17, 0.016, 0.062), 8, 3, at(hub + r * v(0.17, 0.0, 0.0)).with_rotation(r * Quat::from_rotation_x(0.45)), TEAL);
    }
    ball(&mut m, hub, Vec3::splat(0.040), 6, 3, sun);
    // and the rest of it, hurrying after: two more helmets and a rattle
    for (z, r, shell, trim, inside) in [(0.46, 0.33, sun, sky, 1), (0.80, 0.255, rgb(0.66, 0.88, 0.66), PINK, 2)] {
        m.set_limb(LimbTag::Body, Vec3::ZERO);
        let mark = m.mark();
        let c = v(0.0, -0.32 + r, z);
        ball(&mut m, c, v(r * 1.04, r, r), 12, 7, shell);
        turned(&mut m, c + v(0.0, 0.0, r * 0.62), Vec3::Z, &[(r * 0.72, 0.0), (r * 0.82, 0.02), (r * 0.82, 0.075), (r * 0.60, 0.09)], 13, trim);
        for s in [-1.0, 1.0] {
            porthole(&mut m, c + v(0.70 * s, 0.46, 0.0) * r * 0.90, v(0.80 * s, 0.52, 0.0), r * 0.46, 12, 0, inside + if s > 0.0 { 2 } else { 0 }, trim);
        }
        shade(&mut m, mark);
    }
    let root = v(0.0, -0.10, 1.02);
    m.set_limb(Sway, root);
    rod(&mut m, root, root + v(0.0, 0.16, 0.20), 0.032, 0.028, 6, cream);
    let mark = m.mark();
    let r = root + v(0.0, 0.25, 0.31);
    turned(&mut m, r - v(0.0, 0.62, 0.78) * 0.13, v(0.0, 0.62, 0.78), &[(0.0, 0.0), (0.11, 0.03), (0.145, 0.105)], 12, PINK);
    turned(&mut m, r - v(0.0, 0.62, 0.78) * 0.13, v(0.0, 0.62, 0.78), &[(0.145, 0.105), (0.145, 0.165)], 12, cream);
    turned(&mut m, r - v(0.0, 0.62, 0.78) * 0.13, v(0.0, 0.62, 0.78), &[(0.145, 0.165), (0.11, 0.24), (0.0, 0.27)], 12, PINK);
    shade(&mut m, mark);
    for (s, leg, _) in SIDES {
        // two short feelers with bobbles on
        let root = v(0.27 * s, 0.53, -0.26);
        m.set_limb(Sway, root);
        wire(&mut m, &[root - Vec3::Y * 0.05, v(0.40 * s, 0.72, -0.32), v(0.50 * s, 0.78, -0.44)], 0.024, 0.018, 5, RUBBER);
        let mark = m.mark();
        ball(&mut m, v(0.52 * s, 0.79, -0.47), Vec3::splat(0.07), 8, 5, rgb(1.0, 0.92, 0.55));
        m.uv_since(mark, |_, _| Part::Bulb.uv(0, Vec2::ZERO));
        for (z, x, k, hip) in [(-0.26, 0.24, 0.95, -0.22), (0.06, 0.26, 0.95, -0.20), (0.46, 0.19, 0.80, -0.16), (0.80, 0.15, 0.70, -0.14)] {
            boot(&mut m, leg, v(x * s, hip, z), v((x + 0.06) * s, -0.545, z), k, sky, rgb(0.95, 0.96, 1.0));
        }
    }
    m
}

/// It sang itself happy birthday, once. Nobody sang back.
fn rover(foil: Color) -> MeshData {
    let (white, deck, dark) = (rgb(0.93, 0.92, 0.88), rgb(0.14, 0.22, 0.46), rgb(0.19, 0.18, 0.25));
    let steel = STEEL;
    let mut m = MeshData::new();
    // the box it lives in: white over gold foil, and the deck that used to be clean
    m.add_extrude(&round_rect(0.82, 1.06, 0.09, 2), 0.13, 0.03, at(v(0.0, 0.05, 0.04)).with_rotation(Quat::from_rotation_x(-PI * 0.5)), white);
    m.add_extrude(&round_rect(0.74, 0.96, 0.08, 2), 0.17, 0.03, at(v(0.0, -0.085, 0.04)).with_rotation(Quat::from_rotation_x(-PI * 0.5)), foil);
    shade(&mut m, 0);
    let cells = |m: &mut MeshData, f: &dyn Fn(f32, f32) -> Vec3, nx: usize, ny: usize| {
        for i in 0..nx {
            for j in 0..ny {
                let g = 0.055;
                let (u0, w0) = (i as f32 / nx as f32, j as f32 / ny as f32);
                let (du, dw) = (1.0 / nx as f32, 1.0 / ny as f32);
                let c = if (i + j) % 2 == 0 { deck } else { tone(deck, 1.35) };
                m.add_patch(1, 1, |u, w| f(u0 + du * (g + (1.0 - 2.0 * g) * u), w0 + dw * (g + (1.0 - 2.0 * g) * w)), Transform::IDENTITY, c);
            }
        }
    };
    cells(&mut m, &|u, w| v(0.36 - 0.72 * u, 0.122, 0.06 + 0.44 * w), 3, 2);
    // wings: one still catches the light, the other has given up
    for (s, droop) in [(-1.0f32, 0.42f32), (1.0, -0.34)] {
        let root = v(0.40 * s, 0.09, 0.10);
        let side = v(droop.cos() * s, droop.sin(), 0.0);
        let up = v(-droop.sin() * s, droop.cos(), 0.0);
        let f = |u: f32, w: f32| root + side * (0.05 + 0.50 * u) + Vec3::Z * (0.30 - 0.60 * w);
        let mark = m.mark();
        // (a slab, not a sheet: a sheet seen on edge is a row of dots)
        let slab = at(root + side * 0.30).with_rotation(Quat::from_rotation_z(droop * s));
        m.add_box(v(0.50, 0.044, 0.60), slab, white);
        m.paint_since(mark, |_, n, c| if n.dot(up) < -0.5 { linear(dark) } else { c });
        shade(&mut m, mark);
        cells(&mut m, &|u, w| f(if s > 0.0 { 0.06 + 0.88 * u } else { 0.94 - 0.88 * u }, 0.05 + 0.90 * w) + up * 0.028, 2, 3);
        rod(&mut m, root - side * 0.05, root + side * 0.10, 0.035, 0.03, 6, steel);
    }
    // six wheels that never stop: the struts, then the wheels
    for s in [-1.0f32, 1.0] {
        let mark = m.mark();
        m.set_limb(LimbTag::Body, Vec3::ZERO);
        wire(&mut m, &[v(0.52 * s, -0.36, -0.52), v(0.48 * s, -0.10, -0.20), v(0.48 * s, -0.14, 0.24), v(0.52 * s, -0.36, 0.10)], 0.036, 0.031, 4, steel);
        wire(&mut m, &[v(0.48 * s, -0.14, 0.24), v(0.52 * s, -0.36, 0.62)], 0.036, 0.031, 4, steel);
        ball(&mut m, v(0.44 * s, -0.09, -0.02), v(0.07, 0.07, 0.07), 7, 4, dark);
        for z in [-0.52, 0.05, 0.62] {
            let c = v(0.58 * s, -0.39, z);
            m.set_limb(Roll, c);
            let w0 = m.mark();
            turned(&mut m, c - Vec3::X * 0.11, Vec3::X, &[(0.0, 0.06), (0.155, 0.01), (0.212, 0.03), (0.212, 0.19), (0.155, 0.21), (0.0, 0.16)], 14, rgb(0.44, 0.45, 0.54));
            // treads, and slots in the hub, or nobody would see them turn
            m.paint_faces_since(w0, |p, _, k| {
                let r = (p.y - c.y).hypot(p.z - c.z);
                let step = ((p.y - c.y).atan2(p.z - c.z) / TAU * 14.0).rem_euclid(14.0) as i32;
                if r > 0.16 { if step % 2 == 0 { k * 0.35 } else { k * 1.25 } } else if matches!(step, 0 | 5 | 9) { linear(dark) } else { linear(foil) }
            });
        }
        shade(&mut m, mark);
    }
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    // what keeps it warm: a finned lump on its behind
    let mark = m.mark();
    let hot = v(0.0, 0.06, 0.60);
    let back = v(0.0, 0.55, 1.0).normalize();
    turned(&mut m, hot, back, &[(0.10, -0.04), (0.10, 0.28), (0.0, 0.30)], 9, dark);
    for i in 0..4 {
        turned(&mut m, hot + back * (0.02 + 0.068 * i as f32), back, &[(0.10, 0.0), (0.170, 0.016), (0.10, 0.032)], 9, steel);
    }
    shade(&mut m, mark);
    // the mast, and the head on it
    let mark = m.mark();
    let head = v(0.0, 0.80, -0.36);
    rod(&mut m, v(0.0, 0.08, -0.30), v(0.0, 0.70, -0.34), 0.062, 0.05, 8, white);
    turned(&mut m, v(0.0, 0.08, -0.30), Vec3::Y, &[(0.13, 0.0), (0.12, 0.05), (0.07, 0.08)], 10, dark);
    turned(&mut m, v(0.0, 0.60, -0.335), Vec3::Y, &[(0.075, 0.0), (0.09, 0.03), (0.06, 0.07)], 9, foil);
    m.add_extrude(&round_rect(0.66, 0.30, 0.10, 2), 0.26, 0.03, at(head), white);
    shade(&mut m, mark);
    let face = head.z - 0.135;
    // two cameras that were never the same size
    for (x, y, r) in [(-0.155f32, 0.015, 0.150), (0.185, 0.030, 0.100)] {
        let p = v(x, head.y + y, face);
        let mark = m.mark();
        turned(&mut m, p, Vec3::NEG_Z, &[(r * 1.18, 0.0), (r * 1.22, 0.11), (r * 1.00, 0.125)], 14, dark);
        // shutters for brows
        let tilt = if x < 0.0 { -0.36 } else { 0.50 };
        m.add_squircle(v(r * 1.35, 0.026, 0.075), 6.0, 1, at(p + v(0.0, r * 1.08, -0.085)).with_rotation(Quat::from_rotation_z(tilt)), foil);
        shade(&mut m, mark);
        disc(&mut m, p + v(0.0, 0.0, -0.105), Vec3::NEG_Z, r * 1.02, r * 0.36, 14, Part::Lens, 0, rgb(0.62, 0.95, 1.0));
    }
    // a sample drawer for a mouth, and the blower it has been saving
    let hinge = v(0.03, head.y - 0.150, face + 0.02);
    plate(&mut m, hinge + v(0.0, 0.0, -0.034), 0.30, 0.075, MAW);
    m.set_limb(Jaw, hinge + v(0.0, -0.03, 0.03));
    let mark = m.mark();
    m.add_box(v(0.32, 0.045, 0.13), at(hinge + v(0.0, -0.045, -0.03)), foil);
    for i in 0..5 {
        spike(&mut m, hinge + v((i as f32 - 2.0) * 0.062, -0.025, -0.085), Vec3::Y, 0.026, 0.055, 4, BONE);
    }
    shade(&mut m, mark);
    m.set_limb(Slide, v(0.0, -0.02, -0.46));
    let lips = hinge + v(0.04, 0.005, -0.03);
    rod(&mut m, lips, lips + v(0.02, -0.02, -0.16), 0.022, 0.034, 6, rgb(1.0, 0.92, 0.55));
    let curl = lips + v(0.02, -0.02, -0.16);
    for (k, col) in [(0.0, PINK), (0.5, TEAL)] {
        let roll = |u: f32, w: f32| {
            let (a, r) = (-(u * 0.5 + k) * TAU * 1.55, 0.128 - 0.082 * (u * 0.5 + k));
            curl + v((w - 0.5) * 0.125, 0.128 - a.cos() * r, a.sin() * r - 0.03)
        };
        m.add_patch(8, 1, roll, Transform::IDENTITY, col);
        m.add_patch(8, 1, |u, w| roll(u, 1.0 - w), Transform::IDENTITY, col);
    }
    // the hat
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    let brim = head + v(0.10, 0.145, 0.0);
    let tip = v(0.30, 1.0, 0.06).normalize();
    let mark = m.mark();
    let hat = [(0.185f32, 0.0f32), (0.139, 0.12), (0.093, 0.24), (0.046, 0.36), (0.0, 0.48)];
    for (i, w) in hat.windows(2).enumerate() {
        turned(&mut m, brim, tip, w, 12, if i % 2 == 0 { PINK } else { rgb(1.0, 0.88, 0.40) });
    }
    turned(&mut m, brim, tip, &[(0.185, 0.0), (0.205, 0.012), (0.185, 0.03)], 12, TEAL);
    shade(&mut m, mark);
    for i in 0..7 {
        let a = i as f32 * 2.4;
        spike(&mut m, brim + tip * 0.46, v(a.cos(), 0.9 - 0.25 * i as f32, a.sin()), 0.035, 0.13, 4, TEAL);
    }
    // a cake, for one
    let mark = m.mark();
    let cake = v(0.0, 0.12, 0.28);
    turned(&mut m, cake, Vec3::Y, &[(0.095, 0.0), (0.135, 0.11)], 11, TEAL);
    turned(&mut m, cake, Vec3::Y, &[(0.135, 0.11), (0.165, 0.13), (0.150, 0.185), (0.09, 0.225), (0.0, 0.24)], 11, rgb(1.0, 0.86, 0.90));
    rod(&mut m, cake + Vec3::Y * 0.22, cake + Vec3::Y * 0.36, 0.018, 0.018, 5, BONE);
    shade(&mut m, mark);
    let mark = m.mark();
    turned(&mut m, cake + Vec3::Y * 0.365, Vec3::Y, &[(0.0, 0.0), (0.032, 0.03), (0.024, 0.07), (0.0, 0.12)], 7, rgb(1.0, 0.88, 0.45));
    m.uv_since(mark, |_, _| Part::Bulb.uv(0, Vec2::ZERO));
    // cables, feeling about for something to be plugged into
    for (i, (s, z, reach, high)) in [(-1.0f32, 0.36f32, 0.95f32, 0.82f32), (1.0, 0.40, 1.02, 0.70), (-1.0, -0.12, 0.88, 0.46), (1.0, -0.06, 0.80, 0.54)].into_iter().enumerate() {
        let root = v(0.34 * s, 0.02, z);
        m.set_limb(Sway, root);
        let end = v((0.34 + reach * 0.62) * s, high * 0.42, z - reach * 0.78);
        let path = [root, v((0.34 + reach * 0.30) * s, high * 0.62, z + 0.10), v((0.34 + reach * 0.62) * s, high, z - reach * 0.18), v((0.34 + reach * 0.72) * s, high * 0.80, z - reach * 0.55), end];
        let c = [RUBBER, rgb(0.24, 0.42, 0.66), rgb(0.86, 0.80, 0.70), RUBBER][i];
        m.add_tube(&path, &[0.052, 0.046, 0.042, 0.040, 0.046], 6, Transform::IDENTITY, c);
        let d = (end - path[3]).normalize();
        let mark = m.mark();
        turned(&mut m, end - d * 0.02, d, &[(0.046, 0.0), (0.082, 0.03), (0.082, 0.13), (0.0, 0.135)], 8, white);
        let across = d.cross(Vec3::Y).normalize_or(Vec3::X) * 0.036;
        for k in [-1.0, 1.0] {
            rod(&mut m, end + d * 0.10 + across * k, end + d * 0.21 + across * k, 0.016, 0.014, 4, foil);
        }
        shade(&mut m, mark);
    }
    // the arm it waved with
    let mark = m.mark();
    let shoulder = v(0.30, 0.02, -0.50);
    m.set_limb(ArmR, shoulder);
    wire(&mut m, &[shoulder, v(0.46, -0.06, -0.80), v(0.34, -0.26, -0.98)], 0.050, 0.040, 6, white);
    ball(&mut m, v(0.46, -0.06, -0.80), Vec3::splat(0.066), 7, 4, foil);
    turned(&mut m, v(0.34, -0.24, -0.96), v(-0.2, -0.55, -0.6), &[(0.06, 0.0), (0.078, 0.045), (0.0, 0.10)], 8, dark);
    for a in 0..3 {
        let q = a as f32 / 3.0 * TAU;
        spike(&mut m, v(0.32 + q.cos() * 0.045, -0.31, -1.02 + q.sin() * 0.045), v(-0.2 + q.cos() * 0.5, -0.75, -0.5 + q.sin() * 0.5), 0.026, 0.15, 4, steel);
    }
    shade(&mut m, mark);
    m
}

/// He weighs what you were against a feather.
fn anubot(gold: Color) -> MeshData {
    let (night, lapis, turquoise) = (rgb(0.20, 0.21, 0.36), rgb(0.16, 0.30, 0.66), rgb(0.26, 0.74, 0.72));
    let (dim, black) = (rgb(0.70, 0.48, 0.18), rgb(0.12, 0.11, 0.18));
    let mut m = MeshData::new();
    // ---- the statue
    for (s, leg, _) in SIDES {
        let mark = m.mark();
        let hip = v(0.17 * s, 0.0, 0.02);
        m.set_limb(leg, hip);
        let (knee, ankle) = (v(0.19 * s, -0.27, -0.02), v(0.205 * s, -0.53, 0.02));
        rod(&mut m, hip, knee, 0.135, 0.105, 9, night);
        ball(&mut m, knee, v(0.115, 0.095, 0.115), 8, 4, gold);
        turned(&mut m, ankle, Vec3::Y, &[(0.115, 0.0), (0.105, 0.05)], 9, gold);
        turned(&mut m, ankle, Vec3::Y, &[(0.080, 0.05), (0.105, 0.17), (0.085, 0.26)], 9, night);
        ball(&mut m, v(0.21 * s, -0.55, -0.07), v(0.130, 0.070, 0.205), 8, 4, night);
        for i in 0..3 {
            spike(&mut m, v((0.21 + (i as f32 - 1.0) * 0.07) * s, -0.565, -0.235), v(0.0, -0.10, -1.0), 0.040, 0.10, 3, gold);
        }
        shade(&mut m, mark);
    }
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    let mark = m.mark();
    let deep = |m: &mut MeshData, mark: usize, k: f32| m.deform_since(mark, |p| v(p.x, p.y, p.z * k));
    // pleats
    turned(&mut m, Vec3::ZERO, Vec3::Y, &[(0.395, -0.27), (0.345, -0.10), (0.285, 0.06)], 20, gold);
    m.paint_since(mark, |p, _, c| if (p.x.atan2(p.z) * 10.0).cos() > 0.0 { c } else { linear(dim) });
    turned(&mut m, Vec3::ZERO, Vec3::Y, &[(0.36, -0.285), (0.405, -0.285), (0.402, -0.235)], 20, lapis);
    turned(&mut m, Vec3::ZERO, Vec3::Y, &[(0.285, 0.055), (0.308, 0.075), (0.27, 0.12)], 16, lapis);
    // the body, wide at the shoulder
    turned(&mut m, Vec3::ZERO, Vec3::Y, &[(0.255, 0.10), (0.275, 0.20), (0.36, 0.36), (0.425, 0.50), (0.38, 0.61)], 16, night);
    deep(&mut m, mark, 0.74);
    shade(&mut m, mark);
    // the apron, and the buckle that holds it up
    let mark = m.mark();
    let apron = |u: f32, w: f32| v((u - 0.5) * (0.17 + 0.10 * w), 0.06 - 0.40 * w, -0.232 - 0.085 * w - 0.02 * (u * PI).sin());
    m.add_patch(4, 1, |u, w| apron(u, w * 0.86), Transform::IDENTITY, lapis);
    m.add_patch(4, 1, |u, w| apron(u, 0.86 + 0.14 * w), Transform::IDENTITY, gold);
    turned(&mut m, v(0.0, 0.085, -0.215), Vec3::NEG_Z, &[(0.085, 0.0), (0.085, 0.03), (0.055, 0.045)], 9, gold);
    turned(&mut m, v(0.0, 0.085, -0.250), Vec3::NEG_Z, &[(0.056, 0.0), (0.0, 0.030)], 9, turquoise);
    // the broad collar
    for (a, b, c) in [((0.515, 0.475), (0.478, 0.545), gold), ((0.478, 0.545), (0.40, 0.615), lapis), ((0.40, 0.615), (0.31, 0.665), turquoise), ((0.31, 0.665), (0.18, 0.705), gold)] {
        let mark = m.mark();
        turned(&mut m, Vec3::ZERO, Vec3::Y, &[a, b], 14, c);
        m.deform_since(mark, |p| {
            let front = (-p.z).max(0.0) / 0.5;
            v(p.x, p.y - 0.10 * front * front * (0.72 - p.y) / 0.25, p.z * 0.80 - 0.02 * front)
        });
    }
    shade(&mut m, mark);
    m.carry_since(0, stout);
    let beside = |s: f32| move |p: Vec3| p + v(0.10 * s, -0.206, 0.0);
    // ---- the hand that holds the gavel
    let arm = m.mark();
    let mark = m.mark();
    let shoulder = v(0.50, 0.53, 0.0);
    m.set_limb(Strike, shoulder);
    ball(&mut m, shoulder, v(0.155, 0.145, 0.155), 8, 4, night);
    turned(&mut m, shoulder + v(0.01, 0.02, 0.0), v(0.35, 1.0, 0.0), &[(0.175, -0.02), (0.165, 0.07), (0.10, 0.145), (0.0, 0.165)], 10, gold);
    let (elbow, fist) = (v(0.63, 0.24, 0.04), v(0.63, 0.12, -0.28));
    rod(&mut m, shoulder, elbow, 0.10, 0.085, 7, night);
    ball(&mut m, elbow, Vec3::splat(0.098), 7, 3, gold);
    rod(&mut m, elbow, fist, 0.080, 0.085, 7, night);
    let wrist = (fist - elbow).normalize();
    turned(&mut m, fist - wrist * 0.15, wrist, &[(0.095, 0.0), (0.112, 0.05), (0.095, 0.10)], 8, gold);
    ball(&mut m, fist, v(0.100, 0.105, 0.095), 7, 4, night);
    // a mallet as long as he is wide
    let shaft = v(0.06, 1.0, -0.20).normalize();
    let block = fist + shaft * 0.66;
    rod(&mut m, fist - shaft * 0.24, block, 0.034, 0.040, 6, rgb(0.58, 0.36, 0.20));
    ball(&mut m, fist - shaft * 0.25, Vec3::splat(0.058), 6, 3, gold);
    let wood = rgb(0.66, 0.38, 0.20);
    let f = Vec3::NEG_Z;
    turned(&mut m, block - f * 0.24, f, &[(0.0, 0.0), (0.152, 0.004), (0.157, 0.08), (0.124, 0.085)], 10, gold);
    turned(&mut m, block - f * 0.24, f, &[(0.124, 0.08), (0.124, 0.40)], 10, wood);
    turned(&mut m, block - f * 0.24, f, &[(0.124, 0.395), (0.157, 0.40), (0.152, 0.476), (0.0, 0.48)], 10, gold);
    shade(&mut m, mark);
    m.carry_since(arm, beside(1.0));
    // ---- the hand that holds the scales, out where everyone can see
    m.set_limb(LimbTag::Body, SHOULDERS);
    let arm = m.mark();
    let mark = m.mark();
    let shoulder = v(-0.50, 0.53, 0.0);
    ball(&mut m, shoulder, v(0.155, 0.145, 0.155), 8, 4, night);
    turned(&mut m, shoulder + v(-0.01, 0.02, 0.0), v(-0.35, 1.0, 0.0), &[(0.175, -0.02), (0.165, 0.07), (0.10, 0.145), (0.0, 0.165)], 10, gold);
    let (elbow, fist) = (v(-0.70, 0.30, -0.02), v(-0.78, 0.50, -0.30));
    rod(&mut m, shoulder, elbow, 0.10, 0.085, 7, night);
    ball(&mut m, elbow, Vec3::splat(0.098), 7, 3, gold);
    rod(&mut m, elbow, fist, 0.080, 0.080, 7, night);
    let wrist = (fist - elbow).normalize();
    turned(&mut m, fist - wrist * 0.15, wrist, &[(0.092, 0.0), (0.110, 0.05), (0.092, 0.10)], 8, gold);
    ball(&mut m, fist, v(0.095, 0.100, 0.095), 7, 4, night);
    let yoke = fist + v(-0.02, 0.30, -0.02);
    rod(&mut m, fist - v(0.0, 0.12, 0.0), yoke, 0.026, 0.024, 5, gold);
    ball(&mut m, yoke, Vec3::splat(0.052), 6, 3, turquoise);
    // the beam is never level
    let (light, heavy) = (yoke + v(-0.33, 0.065, 0.0), yoke + v(0.33, -0.065, 0.0));
    wire(&mut m, &[light, yoke + v(0.0, 0.02, 0.0), heavy], 0.024, 0.024, 5, gold);
    shade(&mut m, mark);
    for (hook, what) in [(light, 0), (heavy, 1)] {
        m.set_limb(Hang, hook);
        let mark = m.mark();
        ball(&mut m, hook, Vec3::splat(0.038), 5, 2, gold);
        let pan = hook - Vec3::Y * 0.36;
        for i in 0..3 {
            let a = i as f32 / 3.0 * TAU + 0.5;
            rod(&mut m, hook, pan + v(a.cos() * 0.15, 0.01, a.sin() * 0.15), 0.008, 0.008, 3, dim);
        }
        turned(&mut m, pan, Vec3::Y, &[(0.0, -0.055), (0.110, -0.040), (0.172, 0.02)], 12, gold);
        turned(&mut m, pan, Vec3::Y, &[(0.172, 0.02), (0.0, -0.036)], 12, dim);
        if what == 0 {
            // a feather
            let quill = |u: f32, w: f32| pan + v((u - 0.5) * 0.17 * (w * PI).sin().max(0.0).powf(0.6) + 0.06 * w * w, 0.0 + 0.30 * w, (u - 0.5) * 0.04);
            m.add_patch(2, 5, quill, Transform::IDENTITY, BONE);
            m.add_patch(2, 5, |u, w| quill(1.0 - u, w), Transform::IDENTITY, BONE);
        } else {
            // and one of us
            ball(&mut m, pan + v(0.0, 0.075, 0.0), Vec3::splat(0.098), 9, 5, rgb(0.96, 0.95, 0.92));
            turned(&mut m, pan, Vec3::Y, &[(0.100, -0.02), (0.100, 0.028)], 9, rgb(0.92, 0.50, 0.30));
            ball(&mut m, pan + v(0.0, 0.082, -0.030), v(0.072, 0.062, 0.078), 7, 3, rgb(0.16, 0.20, 0.36));
        }
        shade(&mut m, mark);
    }
    m.carry_since(arm, beside(-1.0));
    // ---- the head
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    let head = m.mark();
    let mark = m.mark();
    rod(&mut m, v(0.0, 0.58, 0.02), v(0.0, 0.88, -0.05), 0.15, 0.12, 9, night);
    m.set_limb(LimbTag::Body, SKULL);
    ball(&mut m, v(0.0, 0.985, -0.06), v(0.205, 0.185, 0.235), 11, 6, night);
    let (muzzle, along_it) = (v(0.0, 0.955, -0.20), v(0.0, -0.13, -1.0).normalize());
    let m0 = m.mark();
    turned(&mut m, muzzle, along_it, &[(0.165, -0.04), (0.128, 0.12), (0.090, 0.28), (0.082, 0.40), (0.0, 0.445)], 11, night);
    m.deform_since(m0, |p| v(p.x, p.y.max(muzzle.y - 0.055 - 0.13 * (muzzle.z - p.z)), p.z));
    ball(&mut m, muzzle + along_it * 0.425 + v(0.0, 0.028, 0.0), v(0.052, 0.042, 0.040), 7, 3, black);
    shade(&mut m, mark);
    let lip = |t: f32| muzzle + along_it * t + v(0.0, -0.045, 0.0);
    for s in [-1.0, 1.0] {
        for (t, x) in [(0.36, 0.052), (0.27, 0.066), (0.18, 0.082)] {
            spike(&mut m, lip(t) + v(x * s, 0.0, 0.0), v(0.0, -1.0, 0.05), 0.022, if t > 0.3 { 0.095 } else { 0.055 }, 3, BONE);
        }
    }
    m.set_limb(Jaw, v(0.0, 0.885, -0.17));
    let mark = m.mark();
    let j0 = m.mark();
    turned(&mut m, v(0.0, 0.862, -0.16), v(0.0, -0.17, -1.0), &[(0.10, -0.02), (0.088, 0.12), (0.062, 0.28), (0.050, 0.37), (0.0, 0.405)], 10, night);
    m.deform_since(j0, |p| v(p.x, p.y.min(0.885 + 0.17 * (p.z + 0.16)), p.z));
    for s in [-1.0, 1.0] {
        for (t, x) in [(0.34, 0.036), (0.24, 0.052)] {
            spike(&mut m, v(x * s, 0.878 - 0.17 * t, -0.16 - t), v(0.0, 1.0, 0.0), 0.018, 0.06, 3, BONE);
        }
    }
    shade(&mut m, mark);
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    // the striped cloth: round the back of the head and out over the shoulders
    let cloth = |u: f32, w: f32| {
        let a = -0.30 + (PI + 0.60) * u; // from past its left ear round the back to past the right
        let r = 0.225 + 0.02 * (w * PI).sin() + 0.17 * w.powi(2);
        v(-a.cos() * r * 1.10, 1.135 - 0.455 * w, a.sin() * r * (0.95 + 0.15 * w) - 0.02)
    };
    let mark = m.mark();
    const ROWS: usize = 9;
    for i in 0..ROWS {
        let c = if i % 2 == 0 { gold } else { lapis };
        m.add_patch(10, 1, |u, w| cloth(1.0 - u, (i as f32 + w) / ROWS as f32), Transform::IDENTITY, c);
    }
    m.add_patch(8, 2, |u, w| cloth(u, w) * v(0.975, 1.0, 0.975), Transform::IDENTITY, dim);
    // drawn tight over the crown, a band across the brow that holds all of it, and its two tails
    // on the chest
    let knot = v(0.0, 1.0, 0.13);
    m.set_limb(LimbTag::Body, SKULL);
    let bound = m.mark();
    turned(&mut m, v(0.0, 1.095, -0.035), knot, &[(0.236, 0.0), (0.226, 0.055), (0.14, 0.108), (0.0, 0.123)], 12, lapis);
    turned(&mut m, v(0.0, 1.072, -0.035), knot, &[(0.258, 0.0), (0.272, 0.034), (0.232, 0.066)], 12, gold);
    m.deform_since(bound, |p| v(p.x * 1.07, p.y, p.z));
    ball(&mut m, v(0.0, 1.135, -0.303), v(0.045, 0.055, 0.035), 7, 3, turquoise);
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    for s in [-1.0f32, 1.0] {
        let tail = |u: f32, t: f32| v((0.215 + 0.045 * t + (u - 0.5) * 0.135 * s) * s, 0.90 - 0.50 * t, -0.165 - 0.19 * (t * 2.2).min(1.0) - 0.02 * (u * PI).sin());
        for i in 0..6 {
            m.add_patch(2, 1, |u, w| tail(u, (i as f32 + w) / 6.0), Transform::IDENTITY, if i % 2 == 0 { lapis } else { gold });
        }
        // (and the wrong side of the cloth, for whoever walks round him)
        for (a, b) in [(0.0, 0.4545), (0.4545, 1.0)] {
            m.add_patch(1, 1, |u, w| tail(1.0 - u, a + (b - a) * w) + Vec3::Z * 0.012, Transform::IDENTITY, dim);
        }
    }
    shade(&mut m, mark);
    // ears that hear everything
    for s in [-1.0f32, 1.0] {
        let root = v(0.125 * s, 1.13, 0.0);
        m.set_limb(Sway, root);
        let up = v(0.17 * s, 1.0, 0.06).normalize();
        let mark = m.mark();
        turned(&mut m, root - up * 0.03, up, &[(0.085, 0.0), (0.105, 0.14), (0.075, 0.36), (0.0, 0.58)], 8, night);
        m.deform_since(mark, |p| {
            let d = p - root;
            root + v(d.x, d.y, d.z * 0.52)
        });
        shade(&mut m, mark);
        let inner = |u: f32, w: f32| {
            let r = 0.066 * (1.0 - w) * (1.0 + 1.2 * w);
            root + up * (0.03 + 0.42 * w) + v((0.5 - u) * 2.0 * r, 0.0, -0.053 + 0.028 * w)
        };
        m.add_patch(2, 4, inner, Transform::IDENTITY, gold);
    }
    m.set_limb(LimbTag::Body, SKULL);
    // one eye of his own
    let p = v(0.118, 1.015, -0.232);
    let out = v(0.52, 0.12, -1.0);
    disc(&mut m, p + out.normalize() * 0.004, out, 0.098, 0.0, 10, Part::Paint, 0, gold);
    eye(&mut m, p, out, 0.082, BONE);
    spike(&mut m, v(0.185, 1.005, -0.185), v(0.62, -0.10, 0.75), 0.026, 0.17, 4, gold);
    // and one for the court: a searchlight, on a chain like a monocle
    let (p, out) = LAMP;
    let mark = m.mark();
    turned(&mut m, p, out, &[(0.085, -0.02), (0.138, 0.08), (0.154, 0.17), (0.128, 0.195)], 13, gold);
    shade(&mut m, mark);
    disc(&mut m, p + out * 0.170, out, 0.130, 0.035, 13, Part::Lens, 0, rgb(0.66, 0.96, 1.0));
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    wire(&mut m, &[v(-0.26, 0.99, -0.31), v(-0.33, 0.86, -0.30), v(-0.30, 0.72, -0.29), v(-0.18, 0.64, -0.30)], 0.011, 0.011, 4, dim);
    m.carry_since(head, head_down);
    m
}

/// The Verdict Beam, on a world of this radius: out of his lens, down, and along the ground —
/// which falls away under anything straight on a world this small, and it is on the ground that
/// it hits (`bosses::anubot_beam_system`: `length` along his heading, `half` to either side).
/// Local -Z is the heading, the origin is under his feet. `fat` swells it into its own outline.
pub(crate) fn verdict_beam(world: f32, length: f32, half: f32, fat: f32) -> Mesh {
    let lens = lamp() * BossKind::Anubot.def().scale;
    let from = -lens.z;
    let tube = |u: f32, w: f32| {
        let s = from + (length - from) * w;
        // it pours: steep out of the lens, and flat from eleven metres on
        let t = ((s - from) / 11.0).min(1.0);
        let over = 0.45 + (lens.y - 0.45) * (1.0 - t).powf(1.6);
        let up = v(0.0, (s / world).cos(), -(s / world).sin());
        let middle = up * (world + over) - Vec3::Y * world + Vec3::X * lens.x * (1.0 - t).powi(2);
        let open = 1.0 - (1.0 - ((s - from) / 7.0).min(1.0)).powi(2);
        let end = ((length - s) / 1.4).clamp(0.0, 1.0).sqrt();
        let (wide, thick) = ((0.45 + (half - 0.45) * open) * end + fat, (0.45 - 0.27 * open) * end + fat);
        let a = -u * TAU;
        middle + Vec3::X * a.cos() * wide + up * a.sin() * thick
    };
    let mut m = MeshData::new();
    m.add_patch(12, 34, tube, Transform::IDENTITY, Color::WHITE);
    // hotter down the middle
    m.paint_since(0, |p, _, c| c * (1.0 + 1.7 * (1.0 - (p.x / half).abs()).clamp(0.0, 1.0).powi(2)));
    m.build()
}
