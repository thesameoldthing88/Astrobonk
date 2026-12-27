//! The five who are put together out of pieces: the Hollow Cosmonaut, and the four minibosses of
//! Mars and the Dark Moon. Each piece is stiff, modelled in METRES about its own joint and facing
//! -Z; where they all are, this frame, is worked out from the fight in `bosses::rig`. The mesh that
//! goes with a body's name (`Body::mesh`) is the same pieces standing still: it is what flies off
//! into the ring when it is over, and what the gallery shows.
//!
//! | who | its pieces |
//! |---|---|
//! | the Hollow Cosmonaut | [`hollow`]: hips, chest, head, arms, a glove (there was a pair), legs, a lamp |
//! | the Welcome Committee | [`nylon`]: a fan, and two tubes that are bent every frame |
//! | Prospector-9 | [`digger`]: a barrel, a drill, a hat, two arms |
//! | the Party Line | [`kiosk`]: the box, its sign, the receiver on its cord |
//! | the three of Brrrr-9 | [`icemen`]: a drinks machine in pads, a snowman, the Resurfacer |
//! | the Ballerina | [`china`]: a plinth and a leg, the other leg, body, head, arm, skirt, key |

pub(crate) mod icemen;

use super::cast::*;
use super::{Body, Manner, Part, PROPS, RIGS};
use crate::content::enemies::BossKind;
use crate::meshkit::{at, tone, LimbTag, MeshData};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// A piece, ready for the shader. (`own` in its tag says what it has to say for itself: how bright
/// a lamp is, how far open an eye.)
pub(crate) fn pieces(kind: BossKind) -> Vec<Mesh> {
    let small = 1.0 / kind.def().scale;
    clay(kind)
        .into_iter()
        .map(|mut m| {
            if m.is_empty() {
                m.add_box(Vec3::splat(0.001), Transform::IDENTITY, Color::BLACK);
            }
            shrink(&mut m, small);
            super::coded(m, Body::Boss(kind).row())
        })
        .collect()
}

/// All of them where they are when nothing is going on, in the size of the rest of the horde.
pub(super) fn whole(kind: BossKind) -> MeshData {
    let mut m = MeshData::new();
    let figure = crate::bosses::rig::whole(kind);
    for (i, (piece, x)) in clay(kind).iter().zip(&figure.pieces).enumerate() {
        let mark = m.mark();
        m.append(piece, x.at);
        if let Some(cloth) = figure.cloth.as_ref().filter(|_| i != nylon::FAN) {
            m.carry_since(mark, |p| cloth.bend(i == nylon::ARMS, p).0);
        }
    }
    shrink(&mut m, 1.0 / kind.def().scale);
    m.carry_since(0, |p| p - Vec3::Y * 0.6);
    m
}

fn shrink(m: &mut MeshData, k: f32) {
    m.carry_since(0, |p| p * k);
}

fn clay(kind: BossKind) -> Vec<MeshData> {
    debug_assert!(Body::Boss(kind).row() >= RIGS);
    match kind {
        BossKind::HollowCosmonaut => hollow::pieces(),
        BossKind::WelcomeCommittee => nylon::pieces(),
        BossKind::Prospector9 => digger::pieces(),
        BossKind::PartyLine => kiosk::pieces(),
        BossKind::Ballerina => china::pieces(),
        BossKind::TheGoalie => icemen::keeper::pieces(),
        BossKind::TheSnowman => icemen::snowman::pieces(),
        BossKind::TheResurfacer => icemen::machine::pieces(),
        _ => Vec::new(),
    }
}

pub(super) fn manner(kind: BossKind, m: Manner) -> Manner {
    match kind {
        BossKind::WelcomeCommittee => Manner { eye: rgb(1.0, 0.97, 0.90), ..m },
        BossKind::Prospector9 => Manner { lid: 0.16, temper: 0.34, pupil: 0.36, eye: rgb(1.0, 0.95, 0.76), skin: rgb(0.72, 0.46, 0.12), loose: 0.5, ..m },
        BossKind::PartyLine => Manner { eye: rgb(0.86, 0.94, 1.0), loose: 0.10, ..m },
        // ---- Brrrr-9: very polite; past caring; and it is nothing to do with anger
        BossKind::TheGoalie => Manner { lid: 0.10, temper: -0.10, pupil: 0.44, eye: rgb(0.96, 0.99, 1.0), loose: 0.3, ..m },
        BossKind::TheSnowman => Manner { eye: rgb(0.45, 0.92, 1.0), loose: 0.5, ..m },
        BossKind::TheResurfacer => Manner { lid: 0.30, temper: -0.46, pupil: 0.40, eye: rgb(1.0, 0.96, 0.82), glow: 1.15, loose: 0.4, ..m },
        BossKind::Ballerina => Manner { skin: rgb(0.97, 0.90, 0.86), loose: 0.9, ..m },
        _ => Manner { loose: 0.16, ..m },
    }
}

// ─── what they share ────────────────────────────────────────────────────────

/// A sleeve, or a leg, of something that is blown up: `n` puffs along `dir`.
#[allow(clippy::too_many_arguments)]
fn sleeve(m: &mut MeshData, from: Vec3, dir: Vec3, long: f32, (r0, r1): (f32, f32), n: usize, seg: usize, color: Color) {
    let mut profile = Vec::new();
    for i in 0..n {
        let (a, b) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
        let r = |u: f32| r0 + (r1 - r0) * u;
        for (u, k) in [(0.0, 0.86), (0.28, 1.0), (0.72, 1.0)] {
            let u = a + (b - a) * u;
            profile.push((r(u) * k, u * long));
        }
        if i + 1 == n {
            profile.push((r(b) * 0.86, long));
        }
    }
    turned(m, from, dir, &profile, seg, color);
}

/// What is behind something that is open: the inside of a cuff, the inside of a hat.
fn hollow_end(m: &mut MeshData, p: Vec3, out: Vec3, r: f32, deep: f32, seg: usize) {
    let mark = m.mark();
    turned(m, p, out, &[(r, 0.0), (r * 0.92, -deep), (0.0, -deep * 1.05)], seg, rgb(0.035, 0.030, 0.050));
    m.uv_since(mark, |_, _| Part::Paint.uv(1, Vec2::ZERO));
}

/// A patch the shader draws on, over `f` of (-1..1, -1..1); +x is ITS right hand.
fn drawn(m: &mut MeshData, (nu, nv): (usize, usize), part: Part, param: usize, color: Color, f: impl Fn(Vec2) -> Vec3) {
    let mark = m.mark();
    let q = |u: f32, w: f32| Vec2::new(1.0 - 2.0 * u, 2.0 * w - 1.0);
    m.add_patch(nu, nv, |u, w| f(q(u, w)), Transform::IDENTITY, color);
    // (what is printed is for whoever stands in front of it: his right is its left)
    let to_read = if part == Part::Print { -1.0 } else { 1.0 };
    let row = nu + 1;
    m.uv_since(mark, |i, _| part.uv(param, q((i % row) as f32 / nu as f32, (i / row) as f32 / nv as f32) * Vec2::new(to_read, 1.0)));
}

fn as_part(m: &mut MeshData, mark: usize, part: Part, param: usize) {
    m.uv_since(mark, |_, _| part.uv(param, Vec2::ZERO));
}

/// A strip lying on something: along `path`, as wide as it says, looking the way `out` does there.
fn strip(m: &mut MeshData, path: &[(Vec3, Vec3)], wide: f32, color: Color) {
    let n = path.len() - 1;
    m.add_patch(
        1,
        n,
        |u, w| {
            let x = w * n as f32;
            let i = (x as usize).min(n - 1);
            let ((a, na), (b, nb)) = (path[i], path[i + 1]);
            let (p, out) = (a.lerp(b, x - i as f32), na.lerp(nb, x - i as f32).normalize());
            let side = (b - a).cross(out).normalize_or(Vec3::X);
            p + side * (u - 0.5) * wide
        },
        Transform::IDENTITY,
        color,
    );
}

// ─── the Hollow Cosmonaut ───────────────────────────────────────────────────

/// Eight metres of a suit with nobody in it. It was orange. What there is of him to be sorry for:
/// one glove is gone and you can see in; somebody has sewn up his front, badly; and there is a
/// television in his helmet, hung there on four wires, about where a face would be.
pub(crate) mod hollow {
    use super::*;

    pub const HIPS: usize = 0;
    pub const CHEST: usize = 1;
    pub const HEAD: usize = 2;
    /// (his left first, everywhere)
    pub const UPPER: [usize; 2] = [3, 4];
    pub const FORE: [usize; 2] = [5, 6];
    pub const PALM: usize = 7;
    pub const FINGERS: usize = 8;
    pub const THIGH: [usize; 2] = [9, 10];
    pub const SHIN: [usize; 2] = [11, 12];
    pub const BOOT: [usize; 2] = [13, 14];
    /// The lamp on his shoulder. It is what he leaves behind (`docs/ACT_THREE.md`).
    pub const LAMP: usize = 15;
    pub const COUNT: usize = 16;

    /// Metres from joint to joint: hip, knee, ankle, sole; shoulder, elbow, wrist, knuckles.
    pub const LEG: (f32, f32, f32) = (1.75, 1.60, 0.44);
    pub const ARM: (f32, f32) = (1.42, 1.34);
    pub const KNUCKLES: f32 = 0.56;
    /// Where on the hips his legs hang and his chest stands; where on his chest his arms hang, his
    /// head stands, his lamp is.
    pub const HIP_X: f32 = 0.66;
    pub const WAIST: f32 = 0.46;
    pub const SHOULDER: Vec3 = Vec3::new(1.26, 1.56, 0.0);
    pub const NECK: Vec3 = Vec3::new(0.0, 1.98, -0.10);
    pub const LAMP_AT: Vec3 = Vec3::new(-0.98, 2.10, -0.10);

    const SUIT: Color = rgb(0.90, 0.47, 0.20);
    const WORN: Color = rgb(0.80, 0.50, 0.30);
    const RUBBER_: Color = rgb(0.30, 0.17, 0.14);
    const HELMET: Color = rgb(0.90, 0.89, 0.84);
    const METAL: Color = rgb(0.60, 0.64, 0.74);
    const LEAD: Color = rgb(0.24, 0.24, 0.32);
    const MOON: Color = rgb(0.50, 0.52, 0.58);

    /// He has been walking for sixty years, and it has come up his legs. `lift`: how high the
    /// joint of this piece is off the ground.
    fn dusty(m: &mut MeshData, mark: usize, lift: f32) {
        let dust = linear(MOON);
        m.paint_since(mark, |p, n, c| {
            let high = p.y + lift;
            let k = (1.0 - (high / 1.5).clamp(0.0, 1.0)) * (0.50 + 0.25 * n.y.max(0.0)) + 0.10 * n.y.max(0.0);
            c.lerp(dust * (0.75 + 0.35 * (n.y * 0.5 + 0.5)), k.clamp(0.0, 0.72))
        });
    }

    pub fn pieces() -> Vec<MeshData> {
        let mut all: Vec<MeshData> = (0..COUNT).map(|_| MeshData::new()).collect();
        hips(&mut all[HIPS]);
        chest(&mut all[CHEST]);
        head(&mut all[HEAD]);
        for s in 0..2 {
            upper(&mut all[UPPER[s]]);
            fore(&mut all[FORE[s]], s == 1);
            thigh(&mut all[THIGH[s]]);
            shin(&mut all[SHIN[s]]);
            boot(&mut all[BOOT[s]]);
        }
        let (palm, fingers) = all.split_at_mut(FINGERS);
        glove(&mut palm[PALM], &mut fingers[0]);
        lamp(&mut all[LAMP]);
        all
    }

    fn hips(m: &mut MeshData) {
        let pot = Pot { at: Vec3::ZERO, wide: 1.14, deep: 0.94, profile: &[(0.0, -0.66), (0.46, -0.62), (0.80, -0.36), (0.92, 0.0), (0.88, 0.30), (0.78, 0.46)] };
        pot.add(m, 16, SUIT);
        // the belt, and what is left on it
        turned(m, Vec3::Y * 0.36, Vec3::Y, &[(0.90, 0.0), (0.94, 0.03), (0.94, 0.17), (0.86, 0.20)], 16, LEAD);
        m.deform_since(0, |p| if p.y > 0.35 { v(p.x * 1.06, p.y, p.z * 0.94) } else { p });
        for (x, w) in [(-0.62, 0.20), (0.70, 0.24)] {
            let a: f32 = x;
            let p = v(a.sin() * 1.02, 0.12, -a.cos() * 0.92);
            pillow(m, p, v(w, 0.24, 0.14), 6.0, tone(SUIT, 0.66));
        }
        pillow(m, v(0.0, 0.46, -0.90), v(0.18, 0.13, 0.06), 7.0, METAL);
        // his line. It was made fast to something once, and it has been cut
        let line = [v(0.52, 0.30, 0.86), v(0.80, -0.10, 1.12), v(0.86, -0.90, 1.20), v(0.74, -1.62, 1.12), v(0.90, -1.98, 1.02)];
        turned(m, line[0], v(0.4, 0.0, 1.0), &[(0.13, -0.05), (0.13, 0.08), (0.06, 0.10)], 8, METAL);
        m.set_limb(LimbTag::Sway, line[0]);
        m.add_tube(&line, &[0.05, 0.05, 0.05, 0.05, 0.02], 5, Transform::IDENTITY, rgb(0.86, 0.80, 0.62));
        for k in 0..3 {
            let a = k as f32 * 2.1;
            spike(m, line[4], v(a.cos() * 0.6, -0.8, a.sin() * 0.6), 0.03, 0.20, 3, rgb(0.90, 0.86, 0.72));
        }
        m.set_limb(LimbTag::Body, Vec3::ZERO);
        shade(m, 0);
        dusty(m, 0, 3.3);
    }

    fn chest(m: &mut MeshData) {
        let pot = Pot { at: Vec3::ZERO, wide: 1.20, deep: 0.92, profile: &[(0.74, -0.14), (0.84, 0.02), (0.90, 0.30), (1.01, 0.72), (1.06, 1.14), (0.98, 1.54), (0.74, 1.86), (0.52, 1.98)] };
        pot.add(m, 18, SUIT);
        // the gathers at his waist
        turned(m, Vec3::Y * -0.16, Vec3::Y, &[(0.78, 0.0), (0.88, 0.06), (0.80, 0.12), (0.90, 0.18), (0.84, 0.24)], 16, RUBBER_);
        for s in [-1.0f32, 1.0] {
            // yokes the arms hang from
            ball(m, v(1.02 * s, 1.56, 0.0), v(0.50, 0.46, 0.52), 10, 6, SUIT);
            // straps
            let path: Vec<(Vec3, Vec3)> = [(0.40, 0.55), (0.42, 1.10), (0.42, 1.52), (0.46, 1.80)].iter().map(|(a, y)| { let (p, n) = pot.on(a * s, *y); (p + n * 0.03, n) }).collect();
            strip(m, &path, 0.20, LEAD);
        }
        // the ring his helmet locks into
        turned(m, NECK - v(0.0, 0.10, 0.0), v(0.0, 1.0, -0.10), &[(0.60, -0.02), (0.72, 0.02), (0.74, 0.14), (0.66, 0.20), (0.56, 0.16)], 18, METAL);
        hollow_end(m, NECK + v(0.0, 0.05, 0.0), v(0.0, 1.0, -0.10), 0.57, 0.30, 14);
        // the box he calls with: a dial, a row of switches, the button; and what goes on in his chest
        let c = v(0.10, 0.92, -1.02);
        pillow(m, c, v(0.46, 0.33, 0.17), 7.0, rgb(0.74, 0.74, 0.70));
        plate(m, c + v(0.0, 0.0, -0.176), 0.78, 0.52, LEAD);
        turned(m, c + v(0.20, 0.06, -0.17), Vec3::NEG_Z, &[(0.15, 0.0), (0.15, 0.04), (0.12, 0.05), (0.0, 0.05)], 12, BONE);
        rod(m, c + v(0.20, 0.06, -0.225), c + v(0.13, 0.15, -0.225), 0.016, 0.010, 4, rgb(0.72, 0.14, 0.10));
        for i in 0..3 {
            rod(m, c + v(-0.30 + 0.13 * i as f32, -0.12, -0.15), c + v(-0.30 + 0.13 * i as f32, -0.08 - 0.06 * (i % 2) as f32, -0.27), 0.024, 0.030, 5, METAL);
        }
        // (the one that is worn: he has pressed it more than the others)
        turned(m, c + v(-0.20, 0.10, -0.16), Vec3::NEG_Z, &[(0.105, 0.0), (0.105, 0.06), (0.08, 0.09), (0.0, 0.10)], 10, rgb(0.72, 0.16, 0.12));
        // hoses from it, round his ribs, to his back
        for s in [-1.0f32, 1.0] {
            let path = [v(0.10 + 0.40 * s, 0.78, -1.04), v(0.86 * s, 0.52, -1.00), v(1.26 * s, 0.62, -0.44), v(1.24 * s, 0.86, 0.32), v(0.84 * s, 0.90, 0.92)];
            m.add_tube(&path, &[0.085; 5], 7, Transform::IDENTITY, RUBBER_);
        }
        // sewn up, by somebody who could not see what he was doing
        let seam: Vec<(Vec3, Vec3)> = [(-0.82, 0.62), (-0.66, 0.48), (-0.44, 0.44), (-0.22, 0.32), (0.02, 0.30), (0.30, 0.18), (0.52, 0.20)].iter().map(|(a, y)| { let (p, n) = pot.on(*a, *y); (p + n * 0.016, n) }).collect();
        strip(m, &seam, 0.055, rgb(0.10, 0.05, 0.06));
        for i in 0..11 {
            let x = (i as f32 + 0.5) / 11.0 * 6.0;
            let k = x as usize;
            let (p, n) = (seam[k].0.lerp(seam[k + 1].0, x.fract()), seam[k].1);
            let up = Quat::from_axis_angle(n, 0.35 * if i % 2 == 0 { 1.0 } else { -0.7 }) * Vec3::Y;
            strip(m, &[(p + n * 0.016 - up * 0.13, n), (p + n * 0.016 + up * 0.13, n)], 0.036, BONE);
        }
        // where a flag was
        let (p, n) = pot.on(-0.52, 1.36);
        let (r, u) = (Vec3::Y.cross(n).normalize(), n.cross(Vec3::Y.cross(n)).normalize());
        let badge = |x: f32, y: f32, l: f32| p + n * l + r * x + u * y;
        m.add_quad([badge(-0.24, -0.15, 0.02), badge(0.24, -0.15, 0.02), badge(0.24, 0.15, 0.02), badge(-0.24, 0.15, 0.02)], WORN);
        // his heart, such as it is: a light behind a round of glass
        let (p, n) = pot.on(-0.50, 0.98);
        turned(m, p, n, &[(0.19, -0.05), (0.21, 0.05), (0.16, 0.07)], 12, METAL);
        disc(m, p + n * 0.045, n, 0.165, 0.05, 12, Part::Own, 1, rgb(1.0, 0.45, 0.30));
        // what he has on his back
        let b = v(0.0, 1.02, 1.18);
        pillow(m, b, v(0.90, 0.92, 0.42), 6.0, HELMET);
        pillow(m, b + v(0.0, 0.98, 0.0), v(0.62, 0.16, 0.30), 5.0, METAL);
        for s in [-1.0f32, 1.0] {
            turned(m, v(0.72 * s, 0.14, 1.44), Vec3::Y, &[(0.0, -0.42), (0.20, -0.34), (0.24, -0.20), (0.24, 0.86), (0.14, 1.02), (0.0, 1.04)], 10, METAL);
            turned(m, v(0.72 * s, 0.52, 1.44), Vec3::Y, &[(0.255, 0.0), (0.255, 0.12)], 10, LEAD);
        }
        turned(m, b + v(0.0, 0.10, 0.40), Vec3::Z, &[(0.36, 0.0), (0.36, 0.05), (0.28, 0.07), (0.0, 0.07)], 12, METAL);
        shade(m, 0);
        dusty(m, 0, 3.9);
        // and the aerial: it is over the horizon long before he is
        let root = v(0.52, 2.10, 1.18);
        turned(m, root - Vec3::Y * 0.06, Vec3::Y, &[(0.13, 0.0), (0.10, 0.18), (0.05, 0.22)], 8, LEAD);
        m.set_limb(LimbTag::Sway, root);
        let tip = root + v(0.50, 4.10, 0.55);
        let path: Vec<Vec3> = (0..=5).map(|i| { let u = i as f32 / 5.0; root + v(0.50 * u * u, 4.10 * u, 0.55 * u * u) }).collect();
        m.add_tube(&path, &[0.055, 0.046, 0.038, 0.032, 0.026, 0.020], 5, Transform::IDENTITY, LEAD);
        for y in [1.6f32, 2.5, 3.3] {
            let u = y / 4.10;
            let p = root + v(0.50 * u * u, y, 0.55 * u * u);
            rod(m, p - Vec3::X * (0.46 - 0.08 * y), p + Vec3::X * (0.46 - 0.08 * y), 0.020, 0.020, 4, LEAD);
        }
        let mark = m.mark();
        ball(m, tip, Vec3::splat(0.12), 8, 5, rgb(1.0, 0.20, 0.14));
        as_part(m, mark, Part::Bulb, 1);
        m.set_limb(LimbTag::Body, Vec3::ZERO);
    }

    /// The television hangs in it with a hand's breadth of nothing all round.
    fn head(m: &mut MeshData) {
        let c = v(0.0, 0.92, 0.0);
        let r = 1.02;
        // the shell, open in front: outside, and the dark inside
        let mouth = 0.80f32;
        let shell = |r: f32, flip: bool| {
            move |u: f32, w: f32| {
                let (a, b) = (if flip { 1.0 - u } else { u } * TAU, mouth + (PI - mouth) * w);
                c + v(b.sin() * a.cos() * 0.98, b.sin() * a.sin(), -b.cos()) * r
            }
        };
        let mark = m.mark();
        m.add_patch(20, 7, shell(r, false), Transform::IDENTITY, HELMET);
        // a stripe, from when somebody was proud of it
        m.paint_faces_since(mark, |p, _, col| if (p.x - 0.42).abs() < 0.16 && p.y > c.y { linear(rgb(0.74, 0.18, 0.14)) } else { col });
        let mark2 = m.mark();
        m.add_patch(16, 5, shell(r * 0.95, true), Transform::IDENTITY, rgb(0.030, 0.026, 0.050));
        as_part(m, mark2, Part::Paint, 1);
        let out = Vec3::NEG_Z;
        let (rim, at_) = (mouth.sin() * r, c + out * mouth.cos() * r);
        turned(m, at_, out, &[(rim * 0.93, -0.07), (rim * 1.05, -0.05), (rim * 1.08, 0.06), (rim * 0.94, 0.09), (rim * 0.92, -0.02)], 20, METAL);
        for i in 0..8 {
            let a = (i as f32 + 0.5) / 8.0 * TAU;
            ball(m, at_ + v(a.cos(), a.sin(), 0.0) * rim * 1.0 + out * 0.08, Vec3::splat(0.040), 5, 2, LEAD);
        }
        // his visor, pushed up out of the way
        let mark3 = m.mark();
        for (r, flip, col) in [(1.115, true, rgb(0.92, 0.56, 0.12)), (1.085, false, rgb(0.42, 0.28, 0.12))] {
            m.add_patch(
                12,
                4,
                move |u, w| {
                    let u = if flip { 1.0 - u } else { u };
                    let (a, b) = ((u - 0.5) * 2.3, 0.62 + 0.86 * w);
                    // (from the brow over the crown)
                    let d = v(a.sin() * b.cos().max(0.25), b.sin(), -b.cos() * a.cos());
                    c + d.normalize() * r
                },
                Transform::IDENTITY,
                col,
            );
        }
        as_part(m, mark3, Part::Shine, 0);
        for s in [-1.0f32, 1.0] {
            turned(m, c + v(0.98 * s, 0.06, -0.10), Vec3::X * s, &[(0.24, -0.06), (0.24, 0.10), (0.17, 0.14), (0.0, 0.15)], 12, LEAD);
        }
        // it locks on here
        turned(m, Vec3::Y * -0.06, Vec3::Y, &[(0.60, 0.0), (0.68, 0.02), (0.68, 0.14), (0.58, 0.20)], 18, METAL);
        // the set
        let t = c + v(0.0, -0.02, -0.42);
        let case = rgb(0.30, 0.56, 0.56);
        pillow(m, t + v(0.0, 0.0, 0.10), v(0.565, 0.47, 0.32), 6.0, case);
        pillow(m, t + v(0.0, 0.0, 0.42), v(0.34, 0.30, 0.20), 5.0, tone(case, 0.6));
        pillow(m, t + v(0.0, 0.0, -0.215), v(0.50, 0.415, 0.035), 8.0, rgb(0.09, 0.09, 0.13));
        // (its two ears never did anything)
        for s in [-1.0f32, 1.0] {
            rod(m, t + v(0.05 * s, 0.44, 0.10), t + v(0.40 * s, 0.86, 0.16), 0.022, 0.014, 4, METAL);
        }
        for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let (a, b) = (t + v(0.50 * x, 0.40 * y, -0.10), at_ + v(0.62 * x, 0.58 * y, 0.02));
            rod(m, a, b, 0.018, 0.018, 4, rgb(0.80, 0.74, 0.54));
        }
        shade(m, mark);
        drawn(m, (8, 6), Part::Tele, 0, INK_, |q| t + v(0.455 * q.x, 0.375 * q.y, -0.262 - 0.055 * (1.0 - 0.5 * q.length_squared())));
    }
    const INK_: Color = rgb(0.03, 0.03, 0.05);

    fn upper(m: &mut MeshData) {
        ball(m, Vec3::ZERO, v(0.50, 0.50, 0.50), 10, 6, SUIT);
        sleeve(m, v(0.0, -0.18, 0.0), Vec3::NEG_Y, ARM.0 - 0.34, (0.50, 0.42), 3, 10, SUIT);
        turned(m, v(0.0, -ARM.0 + 0.24, 0.0), Vec3::NEG_Y, &[(0.36, 0.0), (0.42, 0.07), (0.35, 0.14), (0.41, 0.21), (0.34, 0.28)], 10, RUBBER_);
        shade(m, 0);
        dusty(m, 0, 5.4);
    }

    fn fore(m: &mut MeshData, right: bool) {
        ball(m, Vec3::ZERO, Vec3::splat(0.36), 8, 5, RUBBER_);
        sleeve(m, v(0.0, -0.14, 0.0), Vec3::NEG_Y, ARM.1 - 0.30, (0.42, 0.35), 3, 10, SUIT);
        let wrist = v(0.0, -ARM.1 + 0.10, 0.0);
        turned(m, wrist, Vec3::NEG_Y, &[(0.32, -0.06), (0.40, -0.03), (0.41, 0.09), (0.34, 0.13)], 14, METAL);
        if right {
            turned(m, wrist + Vec3::Y * 0.16, Vec3::NEG_Y, &[(0.385, 0.0), (0.385, 0.07)], 12, rgb(0.72, 0.18, 0.14));
        } else {
            // there was a pair
            hollow_end(m, wrist - Vec3::Y * 0.12, Vec3::NEG_Y, 0.34, 0.60, 14);
            for i in 0..5 {
                let a = i as f32 * 1.4 + 0.3;
                spike(m, wrist + v(a.cos() * 0.33, -0.10, a.sin() * 0.33), v(a.cos() * 0.25, -1.0, a.sin() * 0.25), 0.05, 0.16 + 0.10 * (i % 2) as f32, 3, tone(HELMET, 0.7));
            }
        }
        shade(m, 0);
        dusty(m, 0, 4.0);
    }

    /// A palm with a thumb on it, and three fingers as thick as fence posts that open and shut.
    fn glove(palm: &mut MeshData, fingers: &mut MeshData) {
        let skin = tone(HELMET, 0.94);
        let m = palm;
        turned(m, Vec3::ZERO, Vec3::NEG_Y, &[(0.28, -0.10), (0.36, 0.0), (0.33, 0.12)], 10, LEAD);
        pillow(m, v(0.0, -0.34, 0.0), v(0.36, 0.28, 0.20), 4.0, skin);
        // (his thumb is on the side of him: this is a right hand, its palm to his leg)
        m.add_tube(&[v(-0.16, -0.24, -0.16), v(-0.24, -0.40, -0.38), v(-0.20, -0.60, -0.46)], &[0.15, 0.14, 0.11], 7, Transform::IDENTITY, skin);
        shade(m, 0);
        let m = fingers;
        for i in 0..3 {
            let z = (i as f32 - 1.0) * 0.24;
            m.add_tube(&[v(0.02, 0.10, z), v(0.0, -0.16, z), v(-0.08, -0.42, z * 1.05), v(-0.24, -0.62, z * 1.05)], &[0.135, 0.135, 0.125, 0.10], 7, Transform::IDENTITY, skin);
        }
        shade(m, 0);
    }

    fn thigh(m: &mut MeshData) {
        ball(m, v(0.0, 0.02, 0.0), v(0.56, 0.46, 0.60), 10, 6, SUIT);
        sleeve(m, v(0.0, -0.14, 0.0), Vec3::NEG_Y, LEG.0 - 0.36, (0.60, 0.51), 3, 11, SUIT);
        turned(m, v(0.0, -LEG.0 + 0.32, 0.0), Vec3::NEG_Y, &[(0.45, 0.0), (0.52, 0.08), (0.44, 0.16), (0.50, 0.24), (0.42, 0.32)], 11, RUBBER_);
        shade(m, 0);
        dusty(m, 0, 3.2);
    }

    fn shin(m: &mut MeshData) {
        ball(m, Vec3::ZERO, Vec3::splat(0.46), 9, 5, RUBBER_);
        sleeve(m, v(0.0, -0.12, 0.0), Vec3::NEG_Y, LEG.1 - 0.22, (0.52, 0.47), 3, 11, SUIT);
        // a patch on his knee
        pillow(m, v(0.0, 0.0, -0.40), v(0.30, 0.32, 0.12), 5.0, tone(HELMET, 0.8));
        shade(m, 0);
        dusty(m, 0, 1.9);
    }

    /// What you will know him by, if you are looking at the ground.
    fn boot(m: &mut MeshData) {
        let sole = -LEG.2;
        turned(m, Vec3::Y * 0.14, Vec3::NEG_Y, &[(0.48, -0.08), (0.56, -0.02), (0.56, 0.12), (0.46, 0.16)], 12, METAL);
        let mark = m.mark();
        ball(m, v(0.0, -0.10, -0.04), v(0.54, 0.40, 0.60), 10, 5, tone(HELMET, 0.86));
        pillow(m, v(0.0, -0.16, -0.62), v(0.56, 0.24, 0.62), 3.4, tone(HELMET, 0.86));
        pillow(m, v(0.0, -0.17, -1.02), v(0.575, 0.21, 0.30), 4.0, METAL);
        pillow(m, v(0.0, sole + 0.11, -0.38), v(0.62, 0.11, 1.02), 5.0, LEAD);
        for i in 0..5 {
            m.add_box(v(1.20, 0.05, 0.16), at(v(0.0, sole + 0.02, 0.44 - 0.41 * i as f32)), tone(LEAD, 0.6));
        }
        m.carry_since(mark, |p| p.with_y(p.y.max(sole)));
        for i in 0..2 {
            turned(m, v(0.0, -0.02 - 0.10 * i as f32, -0.40 - 0.30 * i as f32), v(0.0, 0.45, -1.0), &[(0.52, 0.0), (0.54, 0.05), (0.50, 0.10)], 10, LEAD);
        }
        shade(m, 0);
        dusty(m, 0, LEG.2);
    }

    /// It has not been on since he stopped having anybody to show the way.
    fn lamp(m: &mut MeshData) {
        turned(m, v(0.0, -0.20, 0.0), Vec3::Y, &[(0.13, 0.0), (0.09, 0.10), (0.09, 0.22)], 8, LEAD);
        let out = v(0.0, -0.10, -1.0).normalize();
        let c = v(0.0, 0.16, 0.0);
        turned(m, c, out, &[(0.0, -0.24), (0.15, -0.20), (0.22, -0.06), (0.25, 0.14), (0.29, 0.20), (0.24, 0.21)], 12, METAL);
        // its two little doors
        for s in [-1.0f32, 1.0] {
            m.add_sheet((1, 1), Transform::IDENTITY, LEAD, LEAD, |u, w| c + out * 0.20 + v(0.27 * s, 0.0, 0.0) + v(0.16 * s * w, (u - 0.5) * 0.42, -0.10 * w));
        }
        shade(m, 0);
        disc(m, c + out * 0.18, out, 0.24, 0.08, 14, Part::Own, 0, rgb(1.0, 0.74, 0.34));
    }
}

// ─── the Welcome Committee ──────────────────────────────────────────────────

/// Nine metres of red nylon on a fan, and what somebody had printed on it. The two tubes are
/// modelled straight up, one metre of the picture to a metre of cloth, and bent every frame.
pub(crate) mod nylon {
    use super::*;

    pub const FAN: usize = 0;
    pub const BODY: usize = 1;
    pub const ARMS: usize = 2;

    /// How tall he is out of his fan, how far up his arms come out, and how long those are.
    pub const TALL: f32 = 8.1;
    pub const SHOULDERS: f32 = 5.35;
    pub const REACH: f32 = 3.9;
    /// How high his feet, which he has not got, are over the ground.
    pub const FAN_HIGH: f32 = 1.0;

    const RED: Color = rgb(0.92, 0.15, 0.13);
    const DEEP: Color = rgb(0.70, 0.07, 0.10);
    const YELLOW: Color = rgb(1.0, 0.80, 0.20);

    /// How wide he is `y` metres up him.
    pub fn girth(y: f32) -> f32 {
        let k = (y / TALL).clamp(0.0, 1.0);
        let waist = 0.60 + 0.14 * (k * PI).sin();
        // (a dome of a head)
        let top = ((TALL - y) / 0.55).clamp(0.0, 1.0);
        waist * (1.0 - (1.0 - top).powi(2)).max(0.0).sqrt()
    }

    pub fn pieces() -> Vec<MeshData> {
        let mut all: Vec<MeshData> = (0..3).map(|_| MeshData::new()).collect();
        fan(&mut all[FAN]);
        body(&mut all[BODY]);
        arms(&mut all[ARMS]);
        all
    }

    fn fan(m: &mut MeshData) {
        let grey = rgb(0.30, 0.33, 0.42);
        pillow(m, v(0.0, 0.50, 0.0), v(0.88, 0.42, 0.88), 8.0, rgb(0.86, 0.62, 0.18));
        turned(m, Vec3::Y * 0.86, Vec3::Y, &[(0.80, -0.02), (0.74, 0.10), (0.62, 0.17), (0.56, 0.16)], 16, grey);
        // hazard tape, because it is that sort of day
        for i in 0..6 {
            let x = -0.70 + 0.28 * i as f32;
            for z in [-0.885f32, 0.885] {
                let s = z.signum();
                let p = |a: f32, b: f32| v(x + a, 0.26 + b, z);
                let q = [p(0.0, 0.0), p(0.12, 0.0), p(0.24, 0.16), p(0.12, 0.16)];
                m.add_quad(if s > 0.0 { q } else { [q[1], q[0], q[3], q[2]] }, RUBBER);
            }
        }
        // the grille it breathes in by, and the blades behind
        for s in [-1.0f32, 1.0] {
            let p = v(0.88 * s, 0.52, 0.0);
            turned(m, p, Vec3::X * s, &[(0.34, -0.04), (0.34, 0.03), (0.29, 0.05)], 14, grey);
            hollow_end(m, p + Vec3::X * s * 0.02, Vec3::X * s, 0.30, 0.06, 12);
            for k in 0..3 {
                rod(m, p + v(0.04 * s, -0.28 + 0.28 * k as f32, -0.26), p + v(0.04 * s, -0.28 + 0.28 * k as f32, 0.26), 0.018, 0.018, 4, STEEL);
            }
        }
        for (x, z) in [(-0.7, -0.7), (0.7, -0.7), (-0.7, 0.7), (0.7, 0.7)] {
            ball(m, v(x, 0.10, z), v(0.15, 0.10, 0.15), 7, 4, RUBBER);
        }
        // a lead, with nothing at the end of it but a plug
        m.add_tube(&[v(0.5, 0.20, 0.86), v(0.7, 0.05, 1.3), v(0.3, 0.05, 1.8), v(0.6, 0.05, 2.3)], &[0.045; 4], 5, Transform::IDENTITY, RUBBER);
        pillow(m, v(0.66, 0.09, 2.42), v(0.10, 0.08, 0.14), 6.0, RUBBER);
        for x in [0.61, 0.71] {
            rod(m, v(x, 0.09, 2.54), v(x, 0.09, 2.70), 0.016, 0.016, 4, BRASS);
        }
        shade(m, 0);
    }

    /// Heights to put rings of points at: evenly, and on both sides of every seam.
    fn rings(tall: f32, step: f32, seam: f32) -> Vec<f32> {
        let mut at: Vec<f32> = (0..=(tall / step).round() as usize).map(|i| i as f32 * tall / (tall / step).round()).collect();
        let sewn: Vec<f32> = (1..).map(|i| i as f32 * seam).take_while(|y| *y < tall - 0.3).collect();
        at.retain(|y| sewn.iter().all(|s| (y - s).abs() > 0.09 || *y <= 0.0));
        at.extend(sewn.iter().flat_map(|s| [s - 0.035, s + 0.035]));
        at.sort_by(f32::total_cmp);
        at
    }

    fn sewn(m: &mut MeshData, mark: usize, seam: f32) {
        m.paint_faces_since(mark, |p, _, c| {
            let k = (p.y / seam).round();
            if k > 0.0 && (p.y - k * seam).abs() < 0.03 { linear(DEEP) } else { c }
        });
    }

    fn body(m: &mut MeshData) {
        let at = rings(TALL, 0.25, 1.16);
        let tube = |u: f32, w: f32| {
            let (a, y) = (-u * TAU, at[(w * (at.len() - 1) as f32).round() as usize]);
            let r = girth(y);
            v(a.sin() * r, y, -a.cos() * r)
        };
        m.add_patch(16, at.len() - 1, tube, Transform::IDENTITY, RED);
        sewn(m, 0, 1.16);
        // (a darker back)
        m.paint_since(0, |_, n, c| c * (0.80 + 0.24 * (-n.z * 0.5 + 0.5)));
        // the face, right round the front of his head
        let front = |half: f32, mid: f32, tall: f32, lift: f32| {
            move |q: Vec2| {
                let y = mid + q.y * tall;
                let r = girth(y) + lift;
                let a = q.x * half;
                v(a.sin() * r, y, -a.cos() * r)
            }
        };
        drawn(m, (10, 8), Part::Print, 0, RED, front(1.30, 6.62, 0.92, 0.012));
        // and the word, from his chin to his fan
        for (i, letter) in [1usize, 2, 3, 4, 5, 6, 2].into_iter().enumerate() {
            let y = 5.05 - 0.66 * i as f32;
            drawn(m, (5, 3), Part::Print, letter, RED, front(0.55, y, 0.31, 0.014));
        }
        // hair (`bosses::rig` lets it fly)
        for i in 0..11 {
            let a = i as f32 / 11.0 * TAU + 0.2;
            let long = 1.15 + 0.32 * ((i * 5) % 4) as f32;
            streamer(m, i, long, 0.17, |side, y, w| {
                let r = 0.16 + 0.30 * w * w;
                v(a.sin() * r + a.cos() * side, TALL - 0.10 + y, -a.cos() * r + a.sin() * side)
            });
        }
    }

    /// A ribbon of crepe, cut to a point.
    fn streamer(m: &mut MeshData, i: usize, long: f32, wide: f32, at: impl Fn(f32, f32, f32) -> Vec3) {
        let col = [YELLOW, rgb(1.0, 0.96, 0.88), rgb(1.0, 0.52, 0.16)][i % 3];
        m.add_sheet((1, 6), Transform::IDENTITY, col, tone(col, 0.8), |u, w| at((u - 0.5) * wide * (1.0 - 0.85 * ((w - 0.7) / 0.3).max(0.0)), long * w, w));
    }

    /// His two arms, one after the other (the right one first), each straight up from nothing.
    fn arms(m: &mut MeshData) {
        for s in [1.0f32, -1.0] {
            // (they are told apart by which side of the middle they stand on)
            let x0 = s * 10.0;
            let at = rings(REACH, 0.26, 0.82);
            let tube = |u: f32, w: f32| {
                let (a, y) = (-u * TAU, at[(w * (at.len() - 1) as f32).round() as usize]);
                let w = y / REACH;
                let r = (0.36 - 0.07 * w) * (1.0 - ((w - 0.93) / 0.07).max(0.0).powi(2)).max(0.0).sqrt();
                v(x0 + a.sin() * r, y, -a.cos() * r)
            };
            let mark = m.mark();
            m.add_patch(10, at.len() - 1, tube, Transform::IDENTITY, RED);
            sewn(m, mark, 0.82);
            for i in 0..7 {
                let a = i as f32 / 7.0 * TAU;
                streamer(m, i, 0.95 + 0.22 * ((i * 3) % 4) as f32, 0.14, |side, y, w| {
                    let r = 0.13 + 0.22 * w * w;
                    v(x0 + a.sin() * r + a.cos() * side, REACH - 0.10 + y, -a.cos() * r + a.sin() * side)
                });
            }
        }
    }
}

// ─── Prospector-9 ───────────────────────────────────────────────────────────

/// A barrel on two tracks with a drill for a nose, a hat, a moustache, and in a jar on his back the
/// thing he once found.
pub(crate) mod digger {
    use super::*;

    pub const HULL: usize = 0;
    pub const DRILL: usize = 1;
    pub const HAT: usize = 2;
    pub const PICK: [usize; 2] = [3, 4];
    pub const TRACKS: usize = 5;

    /// Where his nose goes on, his hat, and his arms.
    pub const NOSE: Vec3 = Vec3::new(0.0, 1.62, -1.34);
    pub const CROWN: Vec3 = Vec3::new(0.0, 2.90, -0.30);
    pub const SHOULDER: Vec3 = Vec3::new(1.10, 1.86, -0.42);

    const YELLOW: Color = rgb(0.96, 0.68, 0.16);
    const IRON: Color = rgb(0.34, 0.33, 0.40);
    const HIDE: Color = rgb(0.46, 0.28, 0.16);

    pub fn pieces() -> Vec<MeshData> {
        let mut all: Vec<MeshData> = (0..6).map(|_| MeshData::new()).collect();
        hull(&mut all[HULL]);
        drill(&mut all[DRILL]);
        hat(&mut all[HAT]);
        for (i, s) in [(0, -1.0), (1, 1.0)] {
            pick(&mut all[PICK[i]], s);
        }
        tracks(&mut all[TRACKS]);
        all
    }

    fn hull(m: &mut MeshData) {
        let c = v(0.0, 1.62, 0.0);
        // the barrel, lying down
        turned(m, c + Vec3::Z * 1.30, Vec3::NEG_Z, &[(0.0, -0.10), (0.70, -0.06), (0.98, 0.10), (1.08, 0.50), (1.10, 1.20), (1.08, 1.90), (0.98, 2.40), (0.78, 2.58), (0.62, 2.60)], 18, YELLOW);
        for z in [0.95f32, 0.12, -0.66] {
            let r = if z > 0.5 { 1.075 } else { 1.10 };
            turned(m, c + Vec3::Z * z, Vec3::NEG_Z, &[(r, -0.02), (r + 0.05, 0.0), (r + 0.05, 0.14), (r, 0.16)], 18, IRON);
        }
        // rust, where the rock has been at him
        m.paint_since(0, |p, n, col| {
            let k = ((-p.z - 0.7) / 0.7).clamp(0.0, 1.0) * 0.35 + (-n.y).max(0.0) * 0.35;
            col.lerp(linear(rgb(0.52, 0.26, 0.12)), k)
        });
        // what the drill turns in
        turned(m, c + Vec3::Z * -1.22, Vec3::NEG_Z, &[(0.78, -0.05), (0.74, 0.12), (0.58, 0.20), (0.50, 0.16)], 16, IRON);
        // goggles, one of them pushed a bit higher than the other
        for (s, up, r) in [(-1.0f32, 0.0f32, 0.36f32), (1.0, 0.05, 0.40)] {
            let (p, out) = (v(0.46 * s, 2.36 + up, -1.02), v(0.22 * s, 0.10, -1.0).normalize());
            turned(m, p - out * 0.18, out, &[(r * 0.94, 0.0), (r * 1.12, 0.10), (r * 1.16, 0.24), (r * 0.98, 0.28)], 14, BRASS);
            eye(m, p + out * 0.08, out, r, BONE);
        }
        // (and what holds them on: to the first of his hoops)
        for s in [-1.0f32, 1.0] {
            let path: Vec<(Vec3, Vec3)> = [(0.72f32, -1.02f32), (0.98, -0.86), (1.20, -0.62)].iter().map(|(a, z)| { let n = v(s * a.sin(), a.cos(), 0.0); (c + n * 1.13 + Vec3::Z * *z, n) }).collect();
            strip(m, &path, 0.17, HIDE);
        }
        // a moustache like a yard broom, blown to both sides by the drill
        for s in [-1.0f32, 1.0] {
            m.add_tube(&[v(0.04 * s, 1.02, -1.62), v(0.42 * s, 1.02, -1.66), v(0.84 * s, 0.86, -1.46), v(1.16 * s, 1.10, -1.14)], &[0.24, 0.27, 0.20, 0.03], 8, Transform::IDENTITY, HIDE);
        }
        // his number: he was the ninth
        for s in [-1.0f32, 1.0] {
            let on = |x: f32, y: f32| {
                let a = y / 1.12;
                (v(s * a.cos() * 1.165, 1.62 + a.sin() * 1.165, 0.52 - x * s), v(s * a.cos(), a.sin(), 0.0))
            };
            let round: Vec<(Vec3, Vec3)> = (0..=12).map(|i| { let a = i as f32 / 12.0 * TAU; on(0.24 * a.cos(), 0.22 + 0.24 * a.sin()) }).collect();
            strip(m, &round, 0.13, BONE);
            let tail: Vec<(Vec3, Vec3)> = [(0.24, 0.24), (0.24, -0.06), (0.16, -0.34), (-0.12, -0.44)].iter().map(|(x, y)| on(*x, *y)).collect();
            strip(m, &tail, 0.13, BONE);
        }
        // a stove pipe
        turned(m, v(-0.42, 2.56, 0.72), v(-0.10, 1.0, 0.20), &[(0.17, 0.0), (0.17, 0.62), (0.24, 0.66), (0.24, 0.86), (0.17, 0.88)], 9, IRON);
        hollow_end(m, v(-0.42, 2.56, 0.72) + v(-0.10, 1.0, 0.20).normalize() * 0.87, v(-0.10, 1.0, 0.20), 0.165, 0.30, 8);
        shade(m, 0);
        // the jar. He will not say what it is
        let j = v(0.34, 2.78, 0.62);
        let mark = m.mark();
        turned(m, j - Vec3::Y * 0.16, Vec3::Y, &[(0.0, 0.0), (0.29, 0.02), (0.30, 0.44), (0.20, 0.54), (0.20, 0.60)], 12, rgb(0.62, 0.84, 0.86));
        as_part(m, mark, Part::Shine, 0);
        turned(m, j + Vec3::Y * 0.42, Vec3::Y, &[(0.23, 0.0), (0.23, 0.10), (0.0, 0.12)], 12, HIDE);
        let mark = m.mark();
        turned(m, j + v(0.0, 0.0, 0.0), Vec3::Y, &[(0.305, 0.0), (0.315, 0.10), (0.305, 0.20)], 12, rgb(0.72, 1.0, 0.42));
        as_part(m, mark, Part::Own, 0);
        strip(m, &[(j + v(-0.31, 0.32, 0.0), Vec3::NEG_X), (j + v(-0.31, -0.14, 0.0), Vec3::NEG_X)], 0.05, HIDE);
    }

    fn drill(m: &mut MeshData) {
        let mark = m.mark();
        turned(m, Vec3::ZERO, Vec3::NEG_Z, &[(0.52, -0.08), (0.56, 0.10), (0.44, 0.62), (0.26, 1.14), (0.0, 1.62)], 14, STEEL);
        // the thread of it, for the shader; and three blades standing out, for the outline
        m.uv_since(mark, |_, p| Part::Shine.uv(1, Vec2::new(p.x.atan2(p.y) / PI, 0.8 + p.z * 1.10)));
        for k in 0..3 {
            let a0 = k as f32 / 3.0 * TAU;
            let r = |w: f32| 0.55 * (1.0 - w).powf(0.85);
            m.add_sheet((1, 9), Transform::IDENTITY, rgb(0.86, 0.88, 0.94), rgb(0.44, 0.46, 0.56), move |u, w| {
                let w = 0.05 + 0.88 * w;
                let a = a0 + w * 4.4;
                let r = r(w) * 0.98 + 0.13 * u * (1.0 - w * 0.7);
                v(a.sin() * r, a.cos() * r, -1.62 * w - 0.03 * u)
            });
        }
    }

    fn hat(m: &mut MeshData) {
        // about the brim's middle, tipped back off his goggles
        let brim = |u: f32, w: f32| {
            let a = -u * TAU;
            let r = 0.56 + 0.62 * w;
            v(a.sin() * r * 1.10, 0.10 * (a.sin().powi(2)) * w * 2.6 - 0.06 * w, -a.cos() * r)
        };
        m.add_patch(18, 2, brim, Transform::IDENTITY, HIDE);
        m.add_patch(18, 2, |u, w| brim(1.0 - u, w) - Vec3::Y * 0.05, Transform::IDENTITY, tone(HIDE, 0.6));
        m.add_patch(18, 1, |u, w| brim(u, 1.0) - Vec3::Y * 0.05 * w, Transform::IDENTITY, HIDE);
        let mark = m.mark();
        turned(m, Vec3::Y * -0.04, Vec3::Y, &[(0.60, 0.0), (0.57, 0.20), (0.52, 0.46), (0.36, 0.56), (0.0, 0.46)], 16, HIDE);
        m.deform_since(mark, |p| v(p.x * 1.06, p.y - 0.12 * (1.0 - (p.x / 0.25).powi(2)).max(0.0) * (p.y / 0.5).clamp(0.0, 1.0), p.z));
        turned(m, Vec3::Y * 0.02, Vec3::Y, &[(0.625, 0.0), (0.61, 0.14)], 16, rgb(0.72, 0.16, 0.12));
        // the lamp on it
        let (p, out) = (v(0.0, 0.26, -0.52), v(0.0, 0.10, -1.0).normalize());
        turned(m, p, out, &[(0.20, -0.06), (0.22, 0.16), (0.25, 0.20), (0.19, 0.22)], 12, BRASS);
        shade(m, 0);
        disc(m, p + out * 0.16, out, 0.20, 0.06, 12, Part::Own, 0, rgb(1.0, 0.86, 0.50));
    }

    /// An arm with a pick for a hand, hanging from its shoulder.
    fn pick(m: &mut MeshData, s: f32) {
        ball(m, Vec3::ZERO, Vec3::splat(0.26), 8, 5, IRON);
        rod(m, Vec3::ZERO, v(0.30 * s, -0.66, -0.20), 0.13, 0.11, 7, YELLOW);
        ball(m, v(0.30 * s, -0.66, -0.20), Vec3::splat(0.17), 7, 4, IRON);
        // the haft goes on from his elbow, forward
        let (a, b) = (v(0.30 * s, -0.66, -0.10), v(0.26 * s, -0.36, -1.36));
        rod(m, a, b, 0.085, 0.075, 6, HIDE);
        let along_ = (b - a).normalize();
        let up = v(0.0, 1.0, 0.24).normalize();
        turned(m, b - along_ * 0.02, up, &[(0.10, -0.14), (0.13, -0.10), (0.13, 0.10), (0.10, 0.14)], 7, IRON);
        for e in [-1.0f32, 1.0] {
            m.add_tube(&[b + up * 0.08 * e, b + up * 0.42 * e - along_ * 0.05, b + up * 0.74 * e - along_ * 0.24], &[0.105, 0.075, 0.012], 5, Transform::IDENTITY, STEEL);
        }
        shade(m, 0);
    }

    fn tracks(m: &mut MeshData) {
        for s in [-1.0f32, 1.0] {
            let x = 0.98 * s;
            // the belt: round two wheels, one behind the other
            let (long, r, half) = (0.88f32, 0.44f32, 0.27f32);
            let turn = 2.0 * (2.0 * long + PI * r);
            let round = |d: f32| {
                let d = d * turn;
                let (l2, arc) = (2.0 * long, PI * r);
                let d = d.rem_euclid(2.0 * (l2 + arc));
                if d < l2 {
                    v(0.0, 2.0 * r, long - d)
                } else if d < l2 + arc {
                    let a = (d - l2) / r;
                    v(0.0, r + a.cos() * r, -long - a.sin() * r)
                } else if d < 2.0 * l2 + arc {
                    v(0.0, 0.0, -long + (d - l2 - arc))
                } else {
                    let a = (d - 2.0 * l2 - arc) / r;
                    v(0.0, r - a.cos() * r, long + a.sin() * r)
                }
            };
            let mark = m.mark();
            let n = 26;
            m.add_patch(1, n, |u, w| round(w) + v(x + (u - 0.5) * 2.0 * half, 0.02, 0.0), Transform::IDENTITY, IRON);
            m.uv_since(mark, |i, _| Part::Tread.uv(6, Vec2::new((i / 2) as f32 / n as f32 * 2.0 - 1.0, 0.0)));
            // its two sides
            for side in [-1.0f32, 1.0] {
                let rim: Vec<Vec3> = (0..n).map(|i| round(i as f32 / n as f32) + v(x + side * half, 0.02, 0.0)).collect();
                let c = v(x + side * half, r + 0.02, 0.0);
                for i in 0..n {
                    let (a, b) = (rim[i], rim[(i + 1) % n]);
                    m.add_facet(if side > 0.0 { [c, b, a] } else { [c, a, b] }, tone(IRON, 0.62));
                }
                for z in [-long, 0.0, long] {
                    turned(m, v(x + side * (half - 0.02), r + 0.02, z), Vec3::X * side, &[(0.30, 0.0), (0.30, 0.06), (0.10, 0.09), (0.0, 0.09)], 10, YELLOW);
                }
            }
        }
        shade(m, 0);
    }
}

// ─── the Party Line ─────────────────────────────────────────────────────────

/// A red telephone box. The panes are drawn by the shader, with everything that is behind them.
pub(crate) mod kiosk {
    use super::*;

    pub const BOX: usize = 0;
    pub const SIGN: usize = 1;
    pub const RECEIVER: usize = 2;

    /// Where the cord comes out of it.
    pub const HOOK: Vec3 = Vec3::new(0.98, 1.72, 0.10);

    const RED: Color = rgb(0.86, 0.11, 0.12);
    const DARK: Color = rgb(0.52, 0.05, 0.09);

    pub fn pieces() -> Vec<MeshData> {
        let mut all: Vec<MeshData> = (0..3).map(|_| MeshData::new()).collect();
        stall(&mut all[BOX]);
        sign(&mut all[SIGN]);
        receiver(&mut all[RECEIVER]);
        all
    }

    fn stall(m: &mut MeshData) {
        // feet: it does not walk, but it has them
        for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let out = v(x, 0.0, z * 1.0).normalize();
            let hip = v(0.70 * x, 0.42, 0.70 * z);
            m.add_tube(&[hip, hip + out * 0.22 - Vec3::Y * 0.10, hip + out * 0.16 - Vec3::Y * 0.30], &[0.17, 0.15, 0.10], 7, Transform::IDENTITY, DARK);
            for k in -1..=1 {
                let toe = Quat::from_rotation_y(k as f32 * 0.6) * out;
                ball(m, v(hip.x, 0.08, hip.z) + out * 0.16 + toe * 0.15, v(0.10, 0.08, 0.10), 6, 3, DARK);
            }
        }
        m.add_box(v(2.12, 0.34, 2.12), at(v(0.0, 0.53, 0.0)), DARK);
        m.add_box(v(1.98, 0.30, 1.98), at(v(0.0, 0.80, 0.0)), RED);
        // four posts, and the head of it
        for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            m.add_box(v(0.22, 2.80, 0.22), at(v(0.87 * x, 2.30, 0.87 * z)), RED);
        }
        m.add_box(v(1.98, 0.14, 1.98), at(v(0.0, 3.58, 0.0)), RED);
        m.add_box(v(2.14, 0.10, 2.14), at(v(0.0, 4.06, 0.0)), RED);
        // a roof like a tea cosy: four sides swelling up to the middle
        m.add_squircle(v(1.0, 0.46, 1.0), 3.6, 2, at(v(0.0, 4.10, 0.0)), RED);
        // (where a crown would be: a small gold star)
        for s in [-1.0f32, 1.0] {
            let star: Vec<Vec2> = (0..10).map(|i| Vec2::from_angle(i as f32 / 10.0 * TAU + PI * 0.5) * if i % 2 == 0 { 0.15 } else { 0.065 }).collect();
            m.add_extrude(&star, 0.05, 0.015, at(v(0.0, 4.32, 0.93 * s)), rgb(0.95, 0.74, 0.28));
        }
        for side in 0..4 {
            let q = Quat::from_rotation_y(side as f32 * PI * 0.5);
            let mark = m.mark();
            // glazing bars: narrow, wide, narrow, and eight high
            for x in [-0.44f32, 0.44] {
                m.add_box(v(0.055, 2.56, 0.06), at(v(x, 2.24, -0.93)), RED);
            }
            for i in 0..7 {
                m.add_box(v(1.54, if i == 0 { 0.13 } else { 0.055 }, 0.06), at(v(0.0, 0.99 + 0.36 * i as f32, -0.93)), RED);
            }
            m.deform_since(mark, |p| q * p);
        }
        // a handle on the door
        rod(m, v(0.60, 2.02, -1.02), v(0.60, 2.40, -1.02), 0.035, 0.035, 6, BRASS);
        // where the cord comes out: it never did fit in there
        turned(m, HOOK - Vec3::X * 0.12, Vec3::X, &[(0.17, 0.0), (0.17, 0.10), (0.10, 0.14)], 10, RUBBER);
        shade(m, 0);
        for side in 0..4 {
            let q = Quat::from_rotation_y(side as f32 * PI * 0.5);
            // (what is behind them is worked out about the middle of the box)
            drawn(m, (1, 1), Part::Booth, 0, rgb(0.05, 0.06, 0.09), |k| q * v(0.77 * k.x, 2.26 + 1.28 * k.y, -0.90));
        }
        // the shader's room is about the piece's own middle: that is the middle of the box
        m.carry_since(0, |p| p - Vec3::Y * MIDDLE);
    }
    /// How high over the ground the middle of the box is (its joint), and its sign.
    pub const MIDDLE: f32 = 2.26;
    pub const SIGN_AT: f32 = 3.83;

    /// It lights up when it is for you.
    fn sign(m: &mut MeshData) {
        for side in 0..4 {
            let q = Quat::from_rotation_y(side as f32 * PI * 0.5);
            let mark = m.mark();
            m.add_quad([v(0.84, -0.14, -1.0), v(-0.84, -0.14, -1.0), v(-0.84, 0.14, -1.0), v(0.84, 0.14, -1.0)], rgb(1.0, 0.95, 0.80));
            as_part(m, mark, Part::Own, 1);
            for (i, letter) in "TELEPHONE".chars().enumerate() {
                let x = 0.68 - 0.17 * i as f32;
                let strokes: &[[f32; 4]] = match letter {
                    'T' => &[[-1.0, 1.0, 1.0, 1.0], [0.0, 1.0, 0.0, -1.0]],
                    'E' => &[[-0.8, 1.0, -0.8, -1.0], [-0.8, 1.0, 0.9, 1.0], [-0.8, 0.0, 0.6, 0.0], [-0.8, -1.0, 0.9, -1.0]],
                    'L' => &[[-0.8, 1.0, -0.8, -1.0], [-0.8, -1.0, 0.9, -1.0]],
                    'P' => &[[-0.8, 1.0, -0.8, -1.0], [-0.8, 1.0, 0.8, 1.0], [0.8, 1.0, 0.8, 0.0], [0.8, 0.0, -0.8, 0.0]],
                    'H' => &[[-0.8, 1.0, -0.8, -1.0], [0.8, 1.0, 0.8, -1.0], [-0.8, 0.0, 0.8, 0.0]],
                    'O' => &[[-0.8, 1.0, -0.8, -1.0], [0.8, 1.0, 0.8, -1.0], [-0.8, 1.0, 0.8, 1.0], [-0.8, -1.0, 0.8, -1.0]],
                    _ => &[[-0.8, 1.0, -0.8, -1.0], [0.8, 1.0, 0.8, -1.0], [-0.8, 1.0, 0.8, -1.0]],
                };
                // (you read it from in front of it: what is left for you is its right)
                let on = |a: f32, b: f32| v(x - a * 0.052, b * 0.082, -1.014);
                for [a, b, c, d] in strokes {
                    strip(m, &[(on(*a, *b), Vec3::NEG_Z), (on(*c, *d), Vec3::NEG_Z)], 0.030, rgb(0.10, 0.06, 0.08));
                }
            }
            for (x, y, w, h) in [(0.0f32, 0.17f32, 1.84f32, 0.06f32), (0.0, -0.17, 1.84, 0.06), (0.89, 0.0, 0.10, 0.36), (-0.89, 0.0, 0.10, 0.36)] {
                m.add_box(v(w, h, 0.12), at(v(x, y, -0.96)), RED);
            }
            m.deform_since(mark, |p| q * p);
        }
    }

    /// The receiver on its cord, rearing up like a cobra that has seen you: from where the cord
    /// comes out, which is its joint.
    fn receiver(m: &mut MeshData) {
        let cord = |u: f32| {
            let mid = v(0.10 + 0.95 * u - 0.30 * u * u, -0.55 * (u * PI).sin() * (1.0 - u) + 2.05 * u * u, -0.75 * u * u);
            mid
        };
        const N: usize = 74;
        let coil: Vec<Vec3> = (0..=N)
            .map(|i| {
                let u = i as f32 / N as f32;
                let d = (cord((u + 0.01).min(1.0)) - cord((u - 0.01).max(0.0))).normalize();
                let side = d.cross(Vec3::Z).normalize_or(Vec3::X);
                let up = side.cross(d);
                let a = u * TAU * 12.0;
                let r = 0.155 * (u * 8.0).min(1.0) * ((1.0 - u) * 12.0).min(1.0);
                cord(u) + (side * a.cos() + up * a.sin()) * r
            })
            .collect();
        m.set_limb(LimbTag::Sway, Vec3::ZERO);
        m.add_tube(&coil, &vec![0.052; N + 1], 4, Transform::IDENTITY, RUBBER);
        // and what is on the end of it, both cups to you
        let c = cord(1.0) + v(0.0, 0.26, -0.10);
        let black = rgb(0.10, 0.09, 0.13);
        let mark = m.mark();
        m.add_tube(&[c + v(0.0, -0.62, 0.02), c + v(0.0, -0.30, 0.20), c + v(0.0, 0.30, 0.20), c + v(0.0, 0.62, 0.02)], &[0.15, 0.17, 0.17, 0.15], 9, Transform::IDENTITY, black);
        for s in [-1.0f32, 1.0] {
            let out = v(0.0, 0.10 * s, -1.0).normalize();
            let p = c + v(0.0, 0.66 * s, -0.02);
            turned(m, p, out, &[(0.0, -0.20), (0.22, -0.16), (0.27, 0.0), (0.36, 0.16), (0.36, 0.26), (0.28, 0.27)], 14, black);
            turned(m, p + out * 0.25, out, &[(0.29, 0.0), (0.0, -0.03)], 12, rgb(0.24, 0.22, 0.30));
            for i in 0..6 {
                let a = i as f32 / 6.0 * TAU;
                let q = Quat::from_rotation_arc(Vec3::NEG_Z, out);
                ball(m, p + out * 0.245 + q * v(a.cos() * 0.15, a.sin() * 0.15, 0.0), Vec3::splat(0.035), 5, 2, rgb(0.03, 0.03, 0.05));
            }
        }
        m.paint_since(mark, |p, n, col| col + Vec3::new(0.20, 0.22, 0.30) * (n.y.max(0.0).powi(3) * 0.35) + p * 0.0);
        shade(m, 0);
    }
}

// ─── the Ballerina ──────────────────────────────────────────────────────────

/// China, on the point of one shoe, on the bit of brass she was broken off with.
pub(crate) mod china {
    use super::*;

    pub const LEG: usize = 0;
    pub const RAISED: usize = 1;
    pub const BODICE: usize = 2;
    pub const HEAD: usize = 3;
    pub const UPPER: usize = 4;
    pub const FORE: usize = 5;
    pub const SKIRT: usize = 6;
    pub const KEY: usize = 7;
    pub const COUNT: usize = 8;

    /// Metres from the ground to where her legs meet her skirt; from there to her shoulder, her
    /// neck and the key in her back; and how long her one arm is.
    pub const HIP: f32 = 3.05;
    pub const SHOULDER: Vec3 = Vec3::new(0.40, 1.32, 0.0);
    pub const NECK: Vec3 = Vec3::new(0.0, 1.50, 0.0);
    pub const BACK: Vec3 = Vec3::new(0.0, 0.86, 0.26);
    pub const ARM: (f32, f32) = (0.92, 0.86);

    const SKIN: Color = rgb(0.98, 0.92, 0.88);
    const SATIN: Color = rgb(0.98, 0.60, 0.72);
    const TULLE: Color = rgb(1.0, 0.84, 0.88);
    const CRACK: Color = rgb(0.22, 0.14, 0.20);
    const GOLD: Color = rgb(0.95, 0.74, 0.30);
    const HAIR: Color = rgb(0.20, 0.13, 0.17);

    pub fn pieces() -> Vec<MeshData> {
        let mut all: Vec<MeshData> = (0..COUNT).map(|_| MeshData::new()).collect();
        leg(&mut all[LEG]);
        raised(&mut all[RAISED]);
        bodice(&mut all[BODICE]);
        head(&mut all[HEAD]);
        let (upper, fore) = all.split_at_mut(FORE);
        arm(&mut upper[UPPER], &mut fore[0]);
        skirt(&mut all[SKIRT]);
        key(&mut all[KEY]);
        all
    }

    /// `leg`: which way it goes on, up from the ankle.
    fn shoe(m: &mut MeshData, toe: Vec3, ankle: Vec3, leg: Vec3) {
        let (d, leg) = ((toe - ankle).normalize(), leg.normalize());
        turned(m, ankle, d, &[(0.150, -0.06), (0.175, 0.10), (0.165, 0.34), (0.105, (toe - ankle).length() - 0.02), (0.0, (toe - ankle).length())], 9, SATIN);
        for k in [0.14f32, 0.32] {
            turned(m, ankle + leg * k, leg, &[(0.155, -0.03), (0.172, 0.0), (0.160, 0.03)], 8, SATIN);
        }
    }

    fn leg(m: &mut MeshData) {
        // the brass, and what is left of the spring under it
        turned(m, Vec3::ZERO, Vec3::Y, &[(0.0, 0.0), (0.62, 0.0), (0.66, 0.05), (0.64, 0.14), (0.40, 0.20), (0.0, 0.22)], 18, GOLD);
        turned(m, Vec3::Y * 0.10, Vec3::Y, &[(0.665, 0.0), (0.665, 0.04)], 18, tone(GOLD, 0.6));
        let (toe, ankle, knee) = (v(0.0, 0.20, 0.0), v(0.0, 0.86, 0.02), v(0.0, 1.86, -0.05));
        shoe(m, toe, ankle, v(0.0, 0.44, 0.03));
        m.add_tube(&[ankle, v(0.0, 1.30, 0.05), knee, v(0.0, 2.45, 0.0), v(0.0, HIP, 0.0)], &[0.135, 0.205, 0.180, 0.235, 0.30], 10, Transform::IDENTITY, SKIN);
        // it has been mended there
        let ring: Vec<(Vec3, Vec3)> = (0..=8).map(|i| { let a = i as f32 * 0.30 - 1.2; let n = v(a.sin(), 0.0, -a.cos()); (v(0.0, 2.22 + 0.07 * if i % 2 == 0 { 1.0 } else { -1.0 }, -0.02) + n * 0.232, n) }).collect();
        strip(m, &ring, 0.026, CRACK);
        shade(m, 0);
    }

    /// The other one: out to the side, and its toe back at her knee.
    fn raised(m: &mut MeshData) {
        let (knee, ankle) = (v(1.02, -0.86, -0.52), v(0.30, -1.10, -0.14));
        m.add_tube(&[v(0.16, 0.0, 0.0), v(0.60, -0.46, -0.28), knee, v(0.68, -1.02, -0.34), ankle], &[0.28, 0.235, 0.185, 0.175, 0.125], 9, Transform::IDENTITY, SKIN);
        shoe(m, v(0.02, -1.62, -0.10), ankle, v(0.38, 0.08, -0.20));
        shade(m, 0);
    }

    fn bodice(m: &mut MeshData) {
        let pot = Pot { at: Vec3::ZERO, wide: 1.0, deep: 0.78, profile: &[(0.42, -0.12), (0.36, 0.16), (0.30, 0.42), (0.36, 0.78), (0.42, 1.02), (0.40, 1.22), (0.24, 1.40), (0.13, 1.50), (0.12, 1.66)] };
        pot.add(m, 14, SATIN);
        m.paint_faces_since(0, |p, _, c| if p.y > 1.02 + 0.10 * (p.x.abs() * 2.6).min(1.0) { linear(SKIN) } else { c });
        let edge: Vec<(Vec3, Vec3)> = (0..=16).map(|i| { let a = i as f32 / 16.0 * TAU; let (p, n) = pot.on(a, 1.04 + 0.05 * (a * 2.0).cos()); (p + n * 0.02, n) }).collect();
        strip(m, &edge, 0.07, GOLD);
        // lacing
        for i in 0..4 {
            for s in [-1.0f32, 1.0] {
                let (a, na) = pot.on(0.22 * s, 0.24 + 0.18 * i as f32);
                let (b, nb) = pot.on(-0.22 * s, 0.40 + 0.18 * i as f32);
                strip(m, &[(a + na * 0.03, na), (b + nb * 0.03, nb)], 0.035, GOLD);
            }
        }
        ball(m, SHOULDER, Vec3::splat(0.165), 8, 5, SKIN);
        // on her left there is only where it was: a hole, its broken edge, and the wire she was
        // strung on
        let p = v(-SHOULDER.x, SHOULDER.y, 0.0);
        turned(m, p + Vec3::X * 0.04, Vec3::NEG_X, &[(0.17, -0.04), (0.185, 0.05), (0.13, 0.06)], 9, SKIN);
        hollow_end(m, p - Vec3::X * 0.015, Vec3::NEG_X, 0.135, 0.12, 9);
        for i in 0..6 {
            let a = i as f32 / 6.0 * TAU;
            spike(m, p + v(-0.01, a.sin() * 0.155, a.cos() * 0.155), v(-1.0, a.sin() * 0.3, a.cos() * 0.3), 0.045, 0.06 + 0.07 * (i % 2) as f32, 3, SKIN);
        }
        // cracks run in from it
        for (a, y, ea, ey) in [(-1.25f32, 1.12f32, -0.62f32, 0.86f32), (-1.0, 1.24, -0.40, 1.22)] {
            let line: Vec<(Vec3, Vec3)> = (0..=5).map(|i| { let u = i as f32 / 5.0; let (p, n) = pot.on(a + (ea - a) * u, y + (ey - y) * u + 0.05 * if i % 2 == 0 { 1.0 } else { -1.0 }); (p + n * 0.012, n) }).collect();
            strip(m, &line, 0.024, CRACK);
        }
        m.set_limb(LimbTag::Sway, p);
        let coil: Vec<Vec3> = (0..=30).map(|i| { let u = i as f32 / 30.0; let a = u * TAU * 5.0; p + v(-0.62 * u, -0.34 * u * u + a.sin() * 0.075, a.cos() * 0.075) }).collect();
        m.add_tube(&coil, &[0.022; 31], 4, Transform::IDENTITY, STEEL);
        m.set_limb(LimbTag::Body, Vec3::ZERO);
        shade(m, 0);
    }

    fn head(m: &mut MeshData) {
        let c = v(0.0, 0.46, -0.02);
        let skull = Pot { at: c, wide: 1.0, deep: 0.98, profile: &[(0.0, -0.50), (0.17, -0.46), (0.33, -0.28), (0.44, -0.02), (0.45, 0.18), (0.36, 0.38), (0.20, 0.48), (0.0, 0.51)] };
        skull.add(m, 18, SKIN);
        // hair, parted in the middle and scraped back into a bun, and what she wears on it
        let mark = m.mark();
        let hairline = |a: f32| {
            let a = a.abs();
            let to = |x: f32, a0: f32, a1: f32| ((x - a0) / (a1 - a0)).clamp(0.0, 1.0);
            0.40 - 0.20 * to(a, 0.0, 0.85) - 0.34 * to(a, 0.85, 1.9) - 0.12 * to(a, 1.9, PI)
        };
        let cap = |u: f32, w: f32| {
            let a = PI - u * TAU;
            let low = hairline(a);
            let (p, n) = skull.on(a, low + (0.505 - low) * w);
            p + n * (0.012 + 0.035 * (w * 6.0).min(1.0))
        };
        m.add_patch(24, 6, cap, Transform::IDENTITY, HAIR);
        // (combed: it shines in stripes)
        m.paint_faces_since(mark, |p, _, col| if ((p.x * 24.0).sin() * 0.5 + 0.5) > 0.74 { col * 1.7 } else { col });
        ball(m, c + v(0.0, 0.56, 0.16), v(0.24, 0.21, 0.24), 10, 6, HAIR);
        turned(m, c + v(0.0, 0.43, 0.12), v(0.0, 1.0, 0.25), &[(0.22, 0.0), (0.26, 0.03), (0.22, 0.07)], 12, SATIN);
        let band: Vec<(Vec3, Vec3)> = (0..=8).map(|i| { let a = (i as f32 - 4.0) * 0.21; let (p, n) = skull.on(a, 0.405 - 0.05 * (a / 0.84).powi(2)); (p + n * 0.055, n) }).collect();
        strip(m, &band, 0.045, GOLD);
        for i in 0..5 {
            let a = (i as f32 - 2.0) * 0.34;
            let (p, n) = skull.on(a, 0.40);
            spike(m, p + n * 0.05, v(a.sin() * 0.35, 1.0, -0.30), 0.050, 0.13 + 0.055 * (2.0 - (i as f32 - 2.0).abs()), 4, GOLD);
        }
        // cheeks, a mouth no bigger than it has to be, and where she was dropped
        for s in [-1.0f32, 1.0] {
            skull.patch_as(m, (0.70 * s, -0.225), (0.19, 0.065), 9, 0.010, rgb(1.0, 0.66, 0.66));
        }
        skull.patch_as(m, (-0.07, -0.285), (0.10, 0.035), 7, 0.012, rgb(0.82, 0.10, 0.18));
        skull.patch_as(m, (0.07, -0.285), (0.10, 0.035), 7, 0.012, rgb(0.82, 0.10, 0.18));
        let line: Vec<(Vec3, Vec3)> = [(-0.95f32, 0.26f32), (-0.80, 0.13), (-0.86, 0.02), (-0.66, -0.08), (-0.72, -0.24), (-0.50, -0.36)].iter().map(|(a, y)| { let (p, n) = skull.on(*a, *y); (p + n * 0.016, n) }).collect();
        strip(m, &line, 0.026, CRACK);
        for (a, y, b, z) in [(-0.86f32, 0.02f32, -1.10f32, -0.06f32), (-0.66, -0.08, -0.44, -0.10)] {
            let ((p, n), (q, k)) = (skull.on(a, y), skull.on(b, z));
            strip(m, &[(p + n * 0.016, n), (q + k * 0.016, k)], 0.018, CRACK);
        }
        shade(m, 0);
        for (s, param) in [(1.0f32, 0usize), (-1.0, 2)] {
            drawn(m, (4, 4), Part::Doll, param, SKIN, |q| {
                let (p, n) = skull.on(0.44 * s + 0.36 * q.x, -0.01 + 0.185 * q.y);
                p + n * 0.014
            });
        }
    }

    /// Her one arm, in two pieces: it hangs along -Y, the palm in.
    fn arm(upper: &mut MeshData, fore: &mut MeshData) {
        upper.add_tube(&[Vec3::ZERO, v(0.02, -0.45, 0.0), v(0.0, -ARM.0, 0.0)], &[0.150, 0.125, 0.100], 8, Transform::IDENTITY, SKIN);
        shade(upper, 0);
        let m = fore;
        m.add_tube(&[Vec3::ZERO, v(0.0, -0.40, 0.0), v(0.0, -ARM.1 + 0.16, 0.0)], &[0.105, 0.095, 0.065], 8, Transform::IDENTITY, SKIN);
        turned(m, v(0.0, -ARM.1 + 0.20, 0.0), Vec3::NEG_Y, &[(0.080, 0.0), (0.095, 0.02), (0.080, 0.05)], 9, GOLD);
        pillow(m, v(0.0, -ARM.1 + 0.02, 0.0), v(0.055, 0.12, 0.085), 3.0, SKIN);
        for i in 0..4 {
            let z = (i as f32 - 1.5) * 0.042;
            let long = if i == 0 { 0.34 } else { 0.20 };
            m.add_tube(&[v(0.0, -ARM.1 - 0.06, z), v(-0.012, -ARM.1 - 0.06 - long * 0.6, z * 1.1), v(-0.05 * (i > 0) as i32 as f32, -ARM.1 - 0.06 - long, z * 1.1)], &[0.026, 0.024, 0.012], 5, Transform::IDENTITY, SKIN);
        }
        m.add_tube(&[v(0.0, -ARM.1 + 0.04, -0.07), v(-0.03, -ARM.1 - 0.05, -0.15), v(-0.05, -ARM.1 - 0.14, -0.15)], &[0.030, 0.026, 0.014], 5, Transform::IDENTITY, SKIN);
        shade(m, 0);
    }

    /// As wide as one metre: `bosses::rig` opens it. Three layers of tulle, and a saw for a hem.
    fn skirt(m: &mut MeshData) {
        const FOLDS: usize = 20;
        for (k, (r, y, col)) in [(0.80f32, 0.10f32, TULLE), (0.90, 0.02, SATIN), (0.97, -0.07, TULLE)].into_iter().enumerate() {
            let pleat = |u: f32, w: f32| {
                let a = -u * TAU;
                let i = (u * FOLDS as f32 * 2.0).round() as usize % 2;
                let ruffle = (if i == 0 { 1.0 } else { -1.0 }) * 0.030 * w;
                let rr = 0.12 + (r - 0.12) * w;
                v(a.sin() * rr, y + 0.10 * (1.0 - w) + ruffle, -a.cos() * rr)
            };
            m.add_sheet((FOLDS * 2, if k == 1 { 2 } else { 1 }), Transform::IDENTITY, col, tone(col, 0.72), pleat);
        }
        shade(m, 0);
        // the saw
        let steel = rgb(0.80, 0.84, 0.92);
        const TEETH: usize = 22;
        let on = |a: f32, r: f32, y: f32| v(a.sin() * r, y, -a.cos() * r);
        let mark = m.mark();
        for i in 0..TEETH {
            let (a, b) = (i as f32 / TEETH as f32 * TAU, (i + 1) as f32 / TEETH as f32 * TAU);
            // (raked: it cuts the way she turns)
            let tip = on(b + 0.05, 1.03, -0.012);
            for (y, up) in [(0.012f32, true), (-0.036, false)] {
                let (p, q, r, s) = (on(a, 0.84, y), on(b, 0.84, y), on(b, 0.90, y), on(a, 0.90, y));
                if up {
                    m.add_quad([p, q, r, s], steel);
                    m.add_facet([s, r, tip], steel);
                } else {
                    m.add_quad([p, s, r, q], tone(steel, 0.6));
                    m.add_facet([s, tip, r], tone(steel, 0.6));
                }
            }
        }
        as_part(m, mark, Part::Hot, 0);
    }

    /// Somebody has to wind her up. Nobody does.
    fn key(m: &mut MeshData) {
        rod(m, v(0.0, 0.0, -0.10), v(0.0, 0.0, 0.46), 0.060, 0.060, 7, GOLD);
        turned(m, v(0.0, 0.0, 0.0), Vec3::Z, &[(0.13, 0.0), (0.13, 0.05), (0.06, 0.07)], 10, GOLD);
        for s in [-1.0f32, 1.0] {
            // two round ears with a hole in each
            let c = v(0.29 * s, 0.0, 0.56);
            for i in 0..12 {
                let (a, b) = (i as f32 / 12.0 * TAU, (i + 1) as f32 / 12.0 * TAU);
                let p = |a: f32, r: f32, z: f32| c + v(a.cos() * r, a.sin() * r * 0.86, z);
                for (z, front) in [(0.045f32, true), (-0.045, false)] {
                    let q = [p(a, 0.12, z), p(a, 0.28, z), p(b, 0.28, z), p(b, 0.12, z)];
                    m.add_quad(if front { q } else { [q[3], q[2], q[1], q[0]] }, GOLD);
                }
                m.add_quad([p(a, 0.28, 0.045), p(a, 0.28, -0.045), p(b, 0.28, -0.045), p(b, 0.28, 0.045)], GOLD);
                m.add_quad([p(b, 0.12, 0.045), p(b, 0.12, -0.045), p(a, 0.12, -0.045), p(a, 0.12, 0.045)], tone(GOLD, 0.7));
            }
        }
        shade(m, 0);
    }
}

// ─── what a fight brings with it ────────────────────────────────────────────

/// Things that are nobody: metres, standing on the ground, their fronts to -Z (`bosses::furniture`
/// puts them where they go).
pub(crate) fn props() -> Vec<Mesh> {
    [bench(), juror(), gavel(), obelisk(), rim(EARTH), hump(EARTH), rim(REGOLITH), hump(REGOLITH)].into_iter().map(|m| super::coded(m, PROPS)).collect()
}
pub(crate) const BENCH: usize = 0;
pub(crate) const JUROR: usize = 1;
pub(crate) const GAVEL: usize = 2;
pub(crate) const OBELISK: usize = 3;
pub(crate) const RIM: usize = 4;
pub(crate) const HUMP: usize = 5;
/// The same two in the Moon's own dust.
pub(crate) const MOON_RIM: usize = 6;
pub(crate) const MOON_HUMP: usize = 7;

pub(super) fn prop_manner() -> Manner {
    Manner { pupil: 0.34, eye: rgb(0.66, 0.96, 1.0), glow: 1.2, loose: 0.30, ..default() }
}

/// The court's own colours: his.
const LACQUER: Color = rgb(0.13, 0.16, 0.36);
const GILT: Color = rgb(0.95, 0.70, 0.24);
/// How high a jury's box is; and how high in it the eyes of whoever sits there come.
const BOX_HIGH: f32 = 2.15;
/// The handle of the gavel: how far it is from the middle of its head to the end of it.
pub(crate) const HANDLE: f32 = 8.4;
/// How far over its middle the gavel's face is.
pub(crate) const FACE: f32 = 1.75;
/// The earth of the world he digs in.
const EARTH: Color = rgb(0.62, 0.33, 0.20);
/// ...and of the one where a worm lives.
const REGOLITH: Color = rgb(0.70, 0.68, 0.88);
/// How high the mound is that runs.
pub(crate) const HUMP_HIGH: f32 = 0.78;
/// How high up an obelisk its eye is.
pub(crate) const EYE_HIGH: f32 = 49.5;

/// Four walls leaning in, from a square to a square, and a lid.
fn stack(m: &mut MeshData, levels: &[(f32, f32)], color: Color) {
    let corner = |(r, y): (f32, f32), i: usize| v([-r, r, r, -r][i % 4], y, [-r, -r, r, r][i % 4]);
    for w in levels.windows(2) {
        for i in 0..4 {
            m.add_quad([corner(w[0], i), corner(w[1], i), corner(w[1], i + 1), corner(w[0], i + 1)], color);
        }
    }
    let top = levels[levels.len() - 1];
    m.add_quad([corner(top, 0), corner(top, 3), corner(top, 2), corner(top, 1)], color);
}

/// Half a pulpit and half a jack-in-the-box.
fn bench() -> MeshData {
    let mut m = MeshData::new();
    stack(&mut m, &[(0.98, -1.2), (0.98, 0.26), (0.84, 0.36)], GILT);
    stack(&mut m, &[(0.80, 0.30), (0.70, BOX_HIGH - 0.32)], LACQUER);
    stack(&mut m, &[(0.74, BOX_HIGH - 0.34), (0.94, BOX_HIGH - 0.16), (0.94, BOX_HIGH)], GILT);
    // a pair of scales on the front of it
    let on = |x: f32, y: f32| v(x, y, -0.80 + 0.10 * (y - 0.30) / (BOX_HIGH - 0.62) - 0.03);
    let mark = m.mark();
    wire(&mut m, &[on(0.0, 0.56), on(0.0, 1.46)], 0.045, 0.045, 5, GILT);
    wire(&mut m, &[on(-0.42, 1.30), on(0.0, 1.42), on(0.42, 1.30)], 0.04, 0.04, 5, GILT);
    for s in [-0.42f32, 0.42] {
        wire(&mut m, &[on(s, 1.30), on(s - 0.13, 0.98)], 0.018, 0.018, 4, GILT);
        wire(&mut m, &[on(s, 1.30), on(s + 0.13, 0.98)], 0.018, 0.018, 4, GILT);
        turned(&mut m, on(s, 0.98), Vec3::NEG_Y, &[(0.19, 0.0), (0.15, 0.08), (0.0, 0.12)], 9, GILT);
    }
    shade(&mut m, mark);
    m
}

/// A camera on a spring, in a wig. (Its joint is the bottom of the box: it comes up out of it.)
fn juror() -> MeshData {
    let (wool, fold) = (rgb(0.97, 0.94, 0.86), rgb(0.80, 0.76, 0.70));
    let mut m = MeshData::new();
    let c = v(0.0, 3.36, 0.0);
    // the spring
    let coil: Vec<Vec3> = (0..=44).map(|i| i as f32 / 44.0).map(|u| v((u * TAU * 4.5).cos() * 0.26, BOX_HIGH - 0.30 + u * 0.98, (u * TAU * 4.5).sin() * 0.26)).collect();
    tube(&mut m, &coil, &vec![0.045; coil.len()], 5, GILT);
    ball(&mut m, c, v(0.70, 0.66, 0.66), 16, 10, LACQUER);
    // the eye: most of it
    turned(&mut m, c + v(0.0, 0.0, -0.40), Vec3::NEG_Z, &[(0.56, 0.0), (0.60, 0.10), (0.60, 0.24), (0.50, 0.32)], 18, GILT);
    disc(&mut m, c + v(0.0, 0.0, -0.66), Vec3::NEG_Z, 0.51, 0.16, 18, Part::Lens, 0, rgb(0.66, 0.96, 1.0));
    shade(&mut m, 0);
    // The wig: rolls over the crown from ear to ear, and three more down either side.
    let mark = m.mark();
    for i in 0..5 {
        let lean = 0.62 - 0.44 * i as f32;
        let up = v(0.0, lean.cos(), -lean.sin());
        let path: Vec<Vec3> = (0..=16).map(|k| -1.42 + 2.84 * k as f32 / 16.0).map(|a| c + v(a.sin() * 0.74, 0.0, 0.0) + up * a.cos() * 0.70).collect();
        let radii: Vec<f32> = (0..=16).map(|k| if k % 2 == 0 { 0.115 } else { 0.158 }).collect();
        tube(&mut m, &path, &radii, 7, if i % 2 == 0 { wool } else { tone(wool, 0.94) });
    }
    for s in [-1.0f32, 1.0] {
        for k in 0..3 {
            let at = c + v(s * (0.80 + 0.03 * k as f32), -0.12 - 0.29 * k as f32, 0.02 + 0.03 * k as f32);
            turned(&mut m, at - Vec3::Z * 0.36, Vec3::Z, &[(0.0, 0.0), (0.11, 0.0), (0.17, 0.05), (0.18, 0.30), (0.17, 0.66), (0.0, 0.72)], 10, wool);
            // (which way a curl goes round)
            turned(&mut m, at - Vec3::Z * 0.355, Vec3::NEG_Z, &[(0.085, 0.0), (0.0, 0.015)], 8, fold);
        }
    }
    // a tail behind, with a bow on it
    ball(&mut m, c + v(0.0, -0.18, 0.70), v(0.16, 0.20, 0.14), 8, 5, wool);
    ball(&mut m, c + v(0.0, -0.52, 0.76), v(0.12, 0.24, 0.10), 8, 5, wool);
    for s in [-1.0f32, 1.0] {
        ball(&mut m, c + v(s * 0.17, -0.34, 0.76), v(0.15, 0.09, 0.06), 7, 4, LACQUER);
    }
    shade(&mut m, mark);
    m
}

/// The gavel as it lies when it has fallen: its head stands on the ground with the middle of it at
/// nought, and its handle goes back along +Z.
fn gavel() -> MeshData {
    let (wood, dark) = (rgb(0.56, 0.27, 0.12), rgb(0.36, 0.16, 0.09));
    let mut m = MeshData::new();
    let f = FACE;
    turned(&mut m, v(0.0, -f, 0.0), Vec3::Y, &[(0.0, 0.0), (1.30, 0.02), (1.42, 0.12), (1.42, 0.42), (1.30, 0.50), (1.02, 0.86), (0.98, f), (1.02, 2.0 * f - 0.86), (1.30, 2.0 * f - 0.50), (1.42, 2.0 * f - 0.42), (1.42, 2.0 * f - 0.12), (1.30, 2.0 * f - 0.02), (0.0, 2.0 * f)], 20, wood);
    for y in [0.42, 0.86, 2.0 * f - 0.86, 2.0 * f - 0.42] {
        let r = if (y - f).abs() > f - 0.6 { 1.44 } else { 1.06 };
        turned(&mut m, v(0.0, y - f - 0.07, 0.0), Vec3::Y, &[(r - 0.04, 0.0), (r + 0.04, 0.02), (r + 0.04, 0.12), (r - 0.04, 0.14)], 20, GILT);
    }
    turned(&mut m, v(0.0, 0.0, 0.8), Vec3::Z, &[(0.30, 0.0), (0.24, 1.2), (0.21, 3.4), (0.27, 5.6), (0.36, 6.4), (0.34, 7.0), (0.20, 7.3), (0.40, 7.5), (0.40, 7.62), (0.0, 7.7)], 10, dark);
    turned(&mut m, v(0.0, 0.0, 0.95), Vec3::Z, &[(0.30, 0.0), (0.36, 0.05), (0.36, 0.22), (0.28, 0.28)], 10, GILT);
    shade(&mut m, 0);
    m
}

/// Fifty-eight metres of him, on the other side of the world.
fn obelisk() -> MeshData {
    let mut m = MeshData::new();
    let (foot, neck) = (3.9f32, 2.75f32);
    stack(&mut m, &[(5.4, -2.0), (5.4, 1.6), (4.7, 2.2)], GILT);
    stack(&mut m, &[(foot, 2.0), (neck, 52.0)], LACQUER);
    stack(&mut m, &[(neck + 0.10, 51.6), (neck + 0.32, 52.2), (neck + 0.32, 52.9), (neck, 53.3), (0.02, 58.0)], GILT);
    let side = |y: f32| foot + (neck - foot) * (y - 2.0) / 50.0;
    // bands of it, and what is written between them (it says the same thing all the way down)
    for i in 0..9 {
        let y = 6.0 + 4.6 * i as f32;
        stack(&mut m, &[(side(y) + 0.02, y - 0.24), (side(y) + 0.13, y - 0.18), (side(y) + 0.13, y + 0.18), (side(y) + 0.02, y + 0.24)], GILT);
        let glyph = i % 3;
        for turn in 0..4 {
            let q = Quat::from_rotation_y(turn as f32 * PI * 0.5);
            let on = |x: f32, up: f32| q * v(x, y + 1.0 + up, -side(y + 1.0 + up) - 0.06);
            let bar = |m: &mut MeshData, a: (f32, f32), b: (f32, f32)| wire(m, &[on(a.0, a.1), on(b.0, b.1)], 0.13, 0.13, 4, GILT);
            match glyph {
                0 => {
                    // a pair of scales
                    bar(&mut m, (0.0, 0.0), (0.0, 2.5));
                    bar(&mut m, (-1.2, 1.9), (0.0, 2.4));
                    bar(&mut m, (0.0, 2.4), (1.2, 1.9));
                    bar(&mut m, (-1.7, 1.0), (-0.7, 1.0));
                    bar(&mut m, (0.7, 1.0), (1.7, 1.0));
                }
                1 => {
                    // an eye
                    bar(&mut m, (-1.6, 1.2), (0.0, 2.2));
                    bar(&mut m, (0.0, 2.2), (1.6, 1.2));
                    bar(&mut m, (1.6, 1.2), (0.0, 0.3));
                    bar(&mut m, (0.0, 0.3), (-1.6, 1.2));
                    bar(&mut m, (-0.25, 1.2), (0.25, 1.2));
                }
                _ => {
                    // somebody small, his hands up
                    bar(&mut m, (0.0, 0.9), (0.0, 1.8));
                    bar(&mut m, (-0.6, 0.0), (0.0, 0.9));
                    bar(&mut m, (0.0, 0.9), (0.6, 0.0));
                    bar(&mut m, (-0.9, 2.4), (0.0, 1.6));
                    bar(&mut m, (0.0, 1.6), (0.9, 2.4));
                    bar(&mut m, (-0.12, 2.35), (0.12, 2.35));
                }
            }
        }
    }
    shade(&mut m, 0);
    // the eye
    let at = v(0.0, EYE_HIGH, -side(EYE_HIGH) - 0.05);
    turned(&mut m, at, Vec3::NEG_Z, &[(2.55, 0.0), (2.70, 0.2), (2.55, 0.7), (2.15, 0.8)], 22, GILT);
    disc(&mut m, at + v(0.0, 0.0, -0.55), Vec3::NEG_Z, 2.2, 0.55, 22, Part::Lens, 0, rgb(0.66, 0.96, 1.0));
    m
}

/// What a drill throws up round the hole it leaves, a metre and two thirds across the middle.
fn rim(earth: Color) -> MeshData {
    let mut m = MeshData::new();
    const N: usize = 13;
    for i in 0..N {
        let a = (i as f32 + 0.3 * (i as f32 * 2.4).sin()) / N as f32 * TAU;
        let out = v(a.cos(), 0.0, a.sin());
        let k = 0.75 + 0.5 * ((i * 7 % 5) as f32 / 4.0);
        // slabs that stand up and lean away from it
        let half = v(0.42 * k, 0.40 * k, 0.17);
        let mut slab = MeshData::new();
        slab.add_box(half * 2.0, Transform::IDENTITY, tone(earth, 0.82 + 0.10 * (i % 4) as f32));
        let q = Quat::from_rotation_arc(Vec3::Z, out) * Quat::from_rotation_x(0.75) * Quat::from_rotation_z(0.35 * (i as f32 * 3.1).sin());
        m.append(&slab, Transform::from_translation(out * 1.78 + Vec3::Y * 0.16 * k).with_rotation(q));
    }
    shade(&mut m, 0);
    m
}

/// What somebody pushes up over him who is in a hurry under the ground: a loaf of it, steep in front
/// and running out behind, broken open along its back. (It goes to -Z.)
fn hump(earth: Color) -> MeshData {
    let mut m = MeshData::new();
    let lump = |a: f32, r: f32| 0.10 * r * ((a * 3.0).sin() + (a * 5.0 + 1.3).cos());
    let loaf = |u: f32, w: f32| {
        let a = -u * TAU;
        let r = w * (1.0 + lump(a, w));
        let long = if a.cos() > 0.0 { 1.12 } else { 2.05 };
        v(a.sin() * r * 1.12, HUMP_HIGH * (1.0 - w * w).max(0.0).powf(0.62) - 0.10 * w, -a.cos() * r * long)
    };
    m.add_patch(15, 4, loaf, Transform::IDENTITY, tone(earth, 0.86));
    for i in 0..11 {
        // slabs on both sides of the crack, lifted by what goes by under them
        let (side, k) = (if i % 2 == 0 { -1.0f32 } else { 1.0 }, i as f32 / 10.0);
        let size = 0.75 + 0.5 * ((i * 7 % 5) as f32 / 4.0);
        let z = -0.72 + 2.2 * k;
        let x = side * (0.40 + 0.20 * (i as f32 * 2.3).sin().abs()) * (1.0 - 0.35 * k);
        let y = HUMP_HIGH * (1.0 - (x / 1.12).powi(2) - (z / if z < 0.0 { 1.12 } else { 2.05 }).powi(2)).max(0.0).powf(0.62);
        let mut slab = MeshData::new();
        slab.add_box(v(0.62, 0.15, 0.50) * size, Transform::IDENTITY, tone(earth, 0.84 + 0.09 * (i % 4) as f32));
        let q = Quat::from_rotation_y(0.5 * (i as f32 * 1.9).sin()) * Quat::from_rotation_z(side * (0.55 - 0.25 * k)) * Quat::from_rotation_x(0.22 * (i as f32 * 3.7).sin());
        m.append(&slab, Transform::from_xyz(x, y + 0.05, z).with_rotation(q));
    }
    shade(&mut m, 0);
    m
}
