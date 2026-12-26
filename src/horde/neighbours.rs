//! The seven who moved in later (`crate::neighbours` is what they do), made of the same few shapes
//! as the sixteen in `cast.rs` and to the same rule: a thing somebody made, one joke, and a black
//! cut-out nobody else in the crowd has.
//!
//! Two limbs a kind are its own (`LimbTag::Own`, `Own2`): a nesting doll opens at the middle, a
//! hose swallows, a gnome holds a pose. `horde.wgsl` asks whose they are.

use super::cast::*;
use super::{Hop, Manner, Part};
use crate::content::enemies::EnemyKind;
use crate::meshkit::{at, tone, LimbTag, MeshData};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use LimbTag::{Body, LegL, LegR, Own, Own2, Roll, Sheet, Sway};

/// How they carry themselves.
pub(super) fn manner(kind: EnemyKind) -> Manner {
    use EnemyKind::*;
    let m = Manner::default();
    let still = Manner { hop: Hop::Still, lean: 0.0, waddle: 0.0, squash: 0.0, bounce: 0.0, ..m };
    match kind {
        // two hops to a stride, and over from one side to the other like anything with a round foot
        Splitshroom => Manner { steps: 2.4, bounce: 0.26, lean: 0.06, waddle: 0.24, squash: 0.17, lid: 0.0, pupil: 0.46, glow: 0.85, eye: rgb(1.0, 0.93, 0.80), skin: rgb(0.80, 0.17, 0.34), vary: 0.7, ..m },
        ChorusNode => Manner { eye: rgb(0.62, 1.0, 0.66), glow: 1.0, ..still },
        OrbiterWisp => Manner { hop: Hop::Air, lean: 0.0, waddle: 0.0, squash: 0.0, bounce: 0.0, lid: 0.16, temper: -0.42, pupil: 0.40, glow: 0.95, eye: rgb(0.78, 1.0, 0.88), skin: rgb(0.50, 0.55, 0.62), loose: 0.45, vary: 0.5, ..m },
        Graviton => Manner { lid: 0.34, temper: -0.10, pupil: 0.40, eye: rgb(1.0, 0.95, 0.74), skin: rgb(0.16, 0.42, 0.44), loose: 0.55, ..still },
        Tidewalker => Manner { glow: 0.9, eye: rgb(0.98, 0.97, 0.92), ..still },
        StaticHerald => Manner { glow: 1.0, eye: rgb(0.86, 0.92, 1.0), ..still },
        GlowsporeHorror => Manner { steps: 2.0, duty: 0.44, lift: 0.16, bounce: 0.16, lean: 0.10, waddle: 0.06, squash: 0.12, ripple: 0.62, lid: 0.0, pupil: 0.52, glow: 0.9, eye: rgb(1.0, 0.99, 0.95), skin: rgb(0.95, 0.42, 0.62), loose: 1.5, vary: 0.3, ..still },
        _ => m,
    }
}

pub(super) fn model(kind: EnemyKind) -> MeshData {
    use EnemyKind::*;
    let own = kind.def().color;
    match kind {
        Splitshroom => splitshroom(own),
        ChorusNode => chorus_node(own),
        OrbiterWisp => orbiter_wisp(own),
        Graviton => graviton(own),
        Tidewalker => tidewalker(own),
        StaticHerald => static_herald(own),
        GlowsporeHorror => glowspore_horror(own),
        _ => MeshData::new(),
    }
}

/// The ground, in a body's own space.
const FLOOR: f32 = -0.6;

/// A flat panel facing `out`, `half` (across, up) in size, that the shader draws on: its face is
/// -1..1 across and as much of that up and down as it is high for its width.
#[allow(clippy::too_many_arguments)]
fn panel(m: &mut MeshData, c: Vec3, out: Vec3, half: Vec2, part: Part, param: usize, color: Color) {
    let out = out.normalize();
    let right = out.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
    let up = right.cross(out);
    let p = |x: f32, y: f32| c + right * (x * half.x) + up * (y * half.y);
    let mark = m.mark();
    m.add_quad([p(1.0, -1.0), p(-1.0, -1.0), p(-1.0, 1.0), p(1.0, 1.0)], color);
    m.uv_since(mark, |_, q| part.uv(param, Vec2::new((q - c).dot(right), (q - c).dot(up)) / half.x));
}

/// Every vertex since `mark` is a place on one of the shader's patches.
fn all_of(m: &mut MeshData, mark: usize, part: Part, param: usize) {
    m.uv_since(mark, |_, _| part.uv(param, Vec2::ZERO));
}

// ─── a nesting doll ─────────────────────────────────────────────────────────

/// Where a nesting doll comes apart.
const SEAM: f32 = -0.13;

/// A nesting doll in a space suit. There is a smaller one inside.
fn splitshroom(cap: Color) -> MeshData {
    let (suit, lacquer, gold, cream) = (rgb(0.93, 0.92, 0.94), rgb(0.10, 0.40, 0.50), rgb(0.94, 0.70, 0.24), rgb(1.0, 0.95, 0.82));
    let mut m = MeshData::new();
    // the half that stays: lacquer, with a row of flowers painted round it by somebody patient
    let low = Pot { at: Vec3::ZERO, wide: 1.0, deep: 1.0, profile: &[(0.0, -0.60), (0.31, -0.60), (0.410, -0.51), (0.452, -0.36), (0.432, SEAM)] };
    low.add(&mut m, 14, lacquer);
    shade(&mut m, 0);
    let mark = m.mark();
    let band = |u: f32, w: f32| {
        let (p, n) = low.on(-u * TAU, -0.475 + 0.235 * w);
        p + n * 0.012
    };
    sheet(&mut m, 14, 1, band, lacquer);
    let row = (m.mark() - mark) / 2;
    m.uv_since(mark, |i, _| Part::Nest.uv(1, Vec2::new((i % row) as f32 / (row - 1) as f32 * 2.0 - 1.0, (i / row) as f32 * 2.0 - 1.0)));
    // what is in there: the dark, the next one's cap, and the next one
    turned(&mut m, Vec3::ZERO, Vec3::Y, &[(0.432, SEAM), (0.0, SEAM - 0.04)], 12, MAW);
    let mark = m.mark();
    ball(&mut m, v(0.0, SEAM - 0.06, 0.05), v(0.335, 0.20, 0.32), 9, 3, cap);
    shade(&mut m, mark);
    for s in [-1.0, 1.0] {
        eye(&mut m, v(0.125 * s, SEAM + 0.045, -0.275), v(0.15 * s, 0.35, -1.0), 0.078, BONE);
    }
    // the half that opens
    m.set_limb(Own, v(0.0, SEAM, 0.41));
    let mark = m.mark();
    let up = Pot {
        at: Vec3::ZERO,
        wide: 1.0,
        deep: 1.0,
        profile: &[(0.432, SEAM), (0.385, 0.03), (0.300, 0.105), (0.295, 0.155), (0.335, 0.28), (0.27, 0.50)],
    };
    up.add(&mut m, 14, suit);
    turned(&mut m, Vec3::ZERO, Vec3::Y, &[(0.0, SEAM + 0.03), (0.432, SEAM + 0.004)], 12, MAW);
    // the air it brought, on its back, and on its front two buttons for that
    ball(&mut m, v(0.0, 0.00, 0.40), v(0.21, 0.17, 0.14), 7, 4, lacquer);
    shade(&mut m, mark);
    up.patch(&mut m, (0.0, -0.035), (0.30, 0.052), 8, lacquer);
    for (side, c) in [(-0.13, gold), (0.13, cap)] {
        let (p, n) = up.on(side, -0.035);
        disc(&mut m, p + n * 0.016, n, 0.036, 0.016, 6, Part::Paint, 0, c);
    }
    // brass where it closes, and brass round the window
    turned(&mut m, Vec3::ZERO, Vec3::Y, &[(0.430, SEAM - 0.004), (0.474, SEAM + 0.010), (0.468, SEAM + 0.048), (0.418, SEAM + 0.058)], 14, gold);
    let (win, out) = (v(0.0, 0.285, -0.275), v(0.0, 0.24, -1.0).normalize());
    turned(&mut m, win, out, &[(0.272, -0.10), (0.300, 0.040), (0.292, 0.062), (0.246, 0.070)], 14, gold);
    disc(&mut m, win + out * 0.058, out, 0.254, 0.035, 14, Part::Nest, 0, rgb(1.0, 0.87, 0.76));
    // and the cap: pushed to the back of its head, or nobody would ever see it smile
    let mut top = MeshData::new();
    turned(&mut top, Vec3::ZERO, Vec3::Y, &[(0.27, 0.045), (0.615, 0.0)], 15, cream);
    top.paint_since(0, |p, _, c| if (p.z.atan2(p.x) * 8.0).cos() > 0.0 { c * 0.55 } else { c * 0.85 });
    let mark = top.mark();
    let dome = Pot { at: Vec3::ZERO, wide: 1.0, deep: 1.0, profile: &[(0.615, 0.0), (0.655, 0.045), (0.625, 0.15), (0.50, 0.29), (0.28, 0.385), (0.0, 0.42)] };
    dome.add(&mut top, 15, cap);
    shade(&mut top, mark);
    for (side, y, a, h) in [(0.42, 0.195, 0.24, 0.085), (-0.62, 0.150, 0.18, 0.066), (1.62, 0.170, 0.23, 0.080), (-1.80, 0.205, 0.25, 0.085), (2.85, 0.150, 0.20, 0.070), (-0.12, 0.335, 0.42, 0.045)] {
        dome.patch(&mut top, (side, y), (a, h), 7, cream);
    }
    m.append(&top, along(v(0.0, 0.390, 0.070), v(0.0, 1.0, 0.46)));
    m
}

// ─── an answering machine ───────────────────────────────────────────────────

/// An answering machine that went on answering. It came down nose first.
fn chorus_node(putty: Color) -> MeshData {
    let (dark, brown, key) = (rgb(0.21, 0.18, 0.22), rgb(0.36, 0.22, 0.20), rgb(0.97, 0.94, 0.86));
    let mut up = MeshData::new();
    // upright it is a wedge with its slope toward you: drawn from the side, given its width
    let side = [(-0.46, 0.0), (0.44, 0.0), (0.44, 0.48), (0.12, 0.54), (-0.46, 0.13)].map(|(x, y)| Vec2::new(x, y));
    let across = Transform::from_rotation(Quat::from_rotation_y(-PI * 0.5));
    up.add_extrude(&side, 1.08, 0.035, across, putty);
    shade(&mut up, 0);
    // the slope: across to its right hand, up along it, out from it
    let (foot, brow) = (v(0.0, 0.13, -0.46), v(0.0, 0.54, 0.12));
    let rise = (brow - foot).normalize();
    let out = rise.cross(Vec3::X);
    let on = |x: f32, y: f32, h: f32| (foot + brow) * 0.5 + Vec3::X * x + rise * y + out * h;
    // the window in the front of it, and the tape behind that
    let lay = |x: f32, y: f32, h: f32| Transform::from_translation(on(x, y, h)).with_rotation(Quat::from_mat3(&Mat3::from_cols(-Vec3::X, rise, out)));
    up.add_extrude(&round_rect(0.86, 0.32, 0.06, 1), 0.04, 0.012, lay(0.0, 0.160, 0.012), dark);
    panel(&mut up, on(0.0, 0.160, 0.036), out, Vec2::new(0.385, 0.134), Part::Machine, 0, rgb(0.24, 0.22, 0.30));
    // how many there are, and a row of keys nobody ever pressed
    up.add_extrude(&round_rect(0.38, 0.17, 0.03, 1), 0.03, 0.01, lay(0.14, -0.105, 0.008), dark);
    panel(&mut up, on(0.14, -0.105, 0.026), out, Vec2::new(0.165, 0.066), Part::Machine, 1, rgb(0.10, 0.26, 0.12));
    for i in 0..3 {
        up.add_box(v(0.10, 0.12, 0.05), lay(-0.16 - 0.125 * i as f32, -0.105, 0.012), if i == 0 { brown } else { key });
    }
    // the one light, up on top where it can be seen from the other side of a ditch
    turned(&mut up, v(0.0, 0.535, 0.20), Vec3::Y, &[(0.125, 0.0), (0.115, 0.045), (0.085, 0.050)], 9, dark);
    let mark = up.mark();
    ball(&mut up, v(0.0, 0.580, 0.20), v(0.092, 0.105, 0.092), 8, 4, rgb(1.0, 0.24, 0.16));
    all_of(&mut up, mark, Part::Machine, 2);
    // the cradle, and the receiver that will not lie still in it
    for s in [-1.0, 1.0] {
        up.add_box(v(0.12, 0.10, 0.18), at(v(0.30 * s, 0.545, 0.27)), tone(putty, 0.8));
    }
    let mark = up.mark();
    up.set_limb(Own, v(0.0, 0.60, 0.27));
    for s in [-1.0, 1.0] {
        turned(&mut up, v(0.47 * s, 0.76, 0.27), v(0.10 * s, -1.0, -0.10), &[(0.0, -0.045), (0.10, -0.035), (0.135, 0.035), (0.150, 0.11), (0.125, 0.135), (0.0, 0.120)], 10, brown);
    }
    tube(&mut up, &[v(-0.47, 0.78, 0.27), v(-0.25, 0.865, 0.27), v(0.25, 0.865, 0.27), v(0.47, 0.78, 0.27)], &[0.072, 0.082, 0.082, 0.072], 6, brown);
    shade(&mut up, mark);
    // the cord goes down into the ground, and nobody has ever seen the other end
    up.set_limb(Body, Vec3::ZERO);
    let (a, b) = (v(-0.56, 0.68, 0.32), v(-0.80, -0.16, 0.30));
    let turns = cut(26, 8);
    let coil: Vec<Vec3> = (0..=turns)
        .map(|i| {
            let t = i as f32 / turns as f32;
            let r = 0.050 * (t * PI).sin().max(0.0).sqrt();
            let turn = i as f32 * TAU / 3.0;
            a.lerp(b, t) + v(turn.cos() * r - 0.10 * (t * PI).sin(), 0.0, turn.sin() * r)
        })
        .collect();
    wire(&mut up, &coil, 0.017, 0.017, 3, brown);

    let mut m = MeshData::new();
    let lie = Quat::from_rotation_z(0.15) * Quat::from_rotation_x(-0.23);
    m.append(&up, Transform::from_translation(v(0.0, FLOOR - 0.045, 0.02)).with_rotation(lie));
    // what it threw up when it hit: a lip of dust round the lower end, and three stones
    m.set_limb(Body, Vec3::ZERO);
    let (dust, pale) = (rgb(0.40, 0.38, 0.49), rgb(0.60, 0.58, 0.68));
    let mark = m.mark();
    turned(&mut m, v(0.0, FLOOR, 0.0), Vec3::Y, &[(1.02, -0.05), (0.86, 0.045), (0.70, 0.105), (0.56, 0.09), (0.40, -0.02)], 13, dust);
    m.deform_since(mark, |p| {
        let a = p.z.atan2(p.x);
        let lump = 1.0 + 0.10 * (a * 3.0 + 0.6).sin() + 0.06 * (a * 5.0 + 2.0).sin();
        // (higher in front, where it went in)
        let heap = 1.0 + 0.40 * (-a.sin()).max(0.0);
        v(p.x * lump, FLOOR + (p.y - FLOOR) * heap, p.z * lump * 0.92)
    });
    m.paint_since(mark, |_, n, c| c * (0.55 + 0.55 * n.y.max(0.0)));
    for (x, z, r) in [(0.80, -0.44, 0.13), (-0.74, -0.52, 0.09), (0.30, -0.90, 0.10)] {
        let mark = m.mark();
        ball(&mut m, v(x, FLOOR + r * 0.45, z), v(r * 1.25, r * 0.85, r), 5, 3, pale);
        shade(&mut m, mark);
    }
    m
}

// ─── a satellite ────────────────────────────────────────────────────────────

/// A little round satellite with whiskers. It is shy, and it is armed.
fn orbiter_wisp(shell: Color) -> MeshData {
    let (dark, brass) = (rgb(0.24, 0.26, 0.33), rgb(0.90, 0.70, 0.34));
    let mut m = MeshData::new();
    let f = Vec3::NEG_Z;
    // two halves of a ball, and the flange they were bolted together at
    turned(&mut m, Vec3::ZERO, f, &[(0.0, -0.375), (0.17, -0.335), (0.295, -0.235), (0.365, -0.09), (0.370, -0.02)], 14, tone(shell, 0.80));
    turned(&mut m, Vec3::ZERO, f, &[(0.370, -0.035), (0.445, -0.030), (0.445, 0.030), (0.360, 0.036)], 14, brass);
    turned(&mut m, Vec3::ZERO, f, &[(0.366, 0.02), (0.345, 0.13), (0.285, 0.235), (0.245, 0.275)], 14, shell);
    turned(&mut m, Vec3::ZERO, f, &[(0.245, 0.265), (0.262, 0.300), (0.262, 0.335), (0.215, 0.345)], 14, dark);
    all_of(&mut m, 0, Part::Shine, 0);
    shade(&mut m, 0);
    disc(&mut m, v(0.0, 0.0, -0.305), f, 0.222, 0.085, 12, Part::Eye, 1, BONE);
    // what it means by keeping its distance
    let muzzle = v(0.0, -0.27, -0.24);
    rod(&mut m, muzzle + v(0.0, 0.04, 0.12), muzzle + f * 0.24, 0.050, 0.050, 7, dark);
    let mark = m.mark();
    turned(&mut m, muzzle + f * 0.24, f, &[(0.050, 0.0), (0.078, 0.02), (0.078, 0.07), (0.0, 0.055)], 7, brass);
    all_of(&mut m, mark, Part::Hot, 0);
    // four whiskers, swept back; they turn round and point at you when it has made up its mind
    for (i, a) in [0.62f32, PI - 0.62, PI + 0.50, TAU - 0.50].into_iter().enumerate() {
        let side = v(a.cos(), a.sin(), 0.0);
        let root = side * 0.215 + v(0.0, 0.0, 0.27);
        m.set_limb(Own, root);
        turned(&mut m, root - (side * 0.6 + Vec3::Z).normalize() * 0.03, side * 0.6 + Vec3::Z, &[(0.052, 0.0), (0.045, 0.07), (0.0, 0.08)], 5, dark);
        let long = if i < 2 { 1.0 } else { 0.86 };
        let tip = root + (side * 0.80 + v(0.0, 0.0, 0.98)) * long;
        wire(&mut m, &[root, root + (side * 0.33 + v(0.0, 0.0, 0.52)) * long, tip], 0.031, 0.012, 4, shell);
        let mark = m.mark();
        ball(&mut m, tip, Vec3::splat(0.050), 5, 3, rgb(0.66, 1.0, 0.82));
        all_of(&mut m, mark, Part::Bulb, 1);
    }
    m
}

// ─── a vacuum cleaner ───────────────────────────────────────────────────────

/// Everybody told you space was a vacuum.
fn graviton(enamel: Color) -> MeshData {
    let (chrome, dark, cloth, seam) = (rgb(0.86, 0.88, 0.92), rgb(0.17, 0.17, 0.22), rgb(0.96, 0.88, 0.70), rgb(0.86, 0.42, 0.40));
    let mut m = MeshData::new();
    let f = Vec3::NEG_Z;
    // the tank: a torpedo in kitchen enamel
    let rear = v(0.0, -0.17, 0.56);
    turned(&mut m, rear, f, &[(0.0, 0.0), (0.19, 0.015), (0.290, 0.10), (0.310, 0.22), (0.310, 0.58), (0.250, 0.79), (0.105, 0.905)], 13, enamel);
    turned(&mut m, rear, f, &[(0.311, 0.60), (0.330, 0.62), (0.318, 0.675), (0.298, 0.68)], 13, chrome);
    shade(&mut m, 0);
    for s in [-1.0, 1.0] {
        // speed lines, on a thing that goes at a walk
        m.add_box(v(0.022, 0.035, 0.40), at(v(0.306 * s, -0.10, 0.21)), chrome);
        // the big wheels, and what it steers with
        let hub = v(0.33 * s, -0.375, 0.32);
        m.set_limb(Roll, hub);
        let mark = m.mark();
        turned(&mut m, hub - Vec3::X * 0.055 * s, Vec3::X * s, &[(0.0, 0.0), (0.200, 0.0), (0.225, 0.055), (0.185, 0.11), (0.110, 0.105)], 10, dark);
        turned(&mut m, hub - Vec3::X * 0.055 * s, Vec3::X * s, &[(0.110, 0.105), (0.070, 0.138), (0.0, 0.140)], 6, chrome);
        // (a spoke's worth of light on it, or nobody sees it turn)
        m.paint_since(mark, |p, _, c| if ((p.y - hub.y).atan2(p.z - hub.z) * 2.0).cos() > 0.6 { c * 2.6 } else { c });
        m.set_limb(Body, Vec3::ZERO);
    }
    ball(&mut m, v(0.0, -0.515, -0.20), v(0.085, 0.085, 0.085), 6, 3, dark);
    // the bag, tied on behind: ticking, with a seam to every width of it. What is in it is yours
    let neck = v(0.0, 0.08, 0.37);
    m.set_limb(Own2, neck);
    let mark = m.mark();
    let bag = Pot { at: neck, wide: 1.0, deep: 1.0, profile: &[(0.075, -0.04), (0.095, 0.05), (0.235, 0.14), (0.300, 0.28), (0.270, 0.44), (0.140, 0.56), (0.050, 0.60), (0.075, 0.665)] };
    bag.add(&mut m, 14, cloth);
    // (every other width of it out of somebody's deck chair)
    m.paint_faces_since(mark, |p, _, c| if ((p.x - neck.x).atan2(p.z - neck.z) / TAU * 7.0).rem_euclid(1.0) < 0.5 { c } else { linear(seam) });
    shade(&mut m, mark);
    turned(&mut m, neck, Vec3::Y, &[(0.080, 0.005), (0.122, 0.035), (0.090, 0.070)], 9, chrome);
    turned(&mut m, neck, Vec3::Y, &[(0.045, 0.575), (0.078, 0.600), (0.045, 0.625)], 7, seam);
    // the hose, which is its neck (the joint is where that starts: the shader bends whatever is
    // above it by how far up it is, and from 0.86 on, `HOSE` in `horde.wgsl`, it is all head)
    m.set_limb(Own, v(0.0, -0.14, -0.33));
    let path = [v(0.0, -0.14, -0.33), v(0.0, -0.10, -0.56), v(0.0, 0.16, -0.74), v(0.0, 0.47, -0.62), v(0.0, 0.72, -0.44), v(0.0, 0.92, -0.48), v(0.0, 0.97, -0.66)];
    let along_it = |t: f32| {
        // (a curve through all of them)
        let x = t.clamp(0.0, 1.0) * (path.len() - 1) as f32;
        let i = (x as usize).min(path.len() - 2);
        let at = |k: isize| path[(i as isize + k).clamp(0, path.len() as isize - 1) as usize];
        let (a, b, c, d, f) = (at(-1), at(0), at(1), at(2), x - i as f32);
        0.5 * (b * 2.0 + (c - a) * f + (a * 2.0 - b * 5.0 + c * 4.0 - d) * f * f + (b * 3.0 - a - c * 3.0 + d) * f * f * f)
    };
    let rings = cut(15, 7);
    let mark = m.mark();
    let (ribs, thick): (Vec<Vec3>, Vec<f32>) = (0..rings).map(|i| (along_it(i as f32 / (rings - 1) as f32), if i % 2 == 0 { 0.108 } else { 0.074 })).unzip();
    tube(&mut m, &ribs, &thick, 6, dark);
    m.paint_since(mark, |p, _, c| {
        // light on the ribs, and none in the folds
        let near = (0..rings).min_by(|a, b| ribs[*a].distance(p).total_cmp(&ribs[*b].distance(p))).unwrap_or(0);
        if near % 2 == 0 { c * 4.0 } else { c * 0.6 }
    });
    // the head: a floor nozzle, held up like a cobra's
    let neck = path[path.len() - 1] + v(0.0, 0.0, 0.03);
    let mouth = |u: f32, w: f32, fat: f32| {
        let a = -u * TAU;
        let e = w * w * (3.0 - 2.0 * w);
        let (hx, hy) = (0.105 + 0.385 * e, 0.105 + 0.060 * e);
        // from a pipe to a letter box
        let k = 2.0 + 3.5 * e;
        let (c, s) = (a.cos(), a.sin());
        let r = (c.abs().powf(k) + s.abs().powf(k)).powf(-1.0 / k) * fat;
        neck + v(c * r * hx, s * r * hy - 0.075 * e, -0.44 * w)
    };
    let mark = m.mark();
    sheet(&mut m, 16, 3, |u, w| mouth(u, w, 1.0), enamel);
    shade(&mut m, mark);
    let mark = m.mark();
    sheet(&mut m, 16, 1, |u, w| mouth(u, 1.0, 1.0 + 0.10 * (w * PI).sin()) + v(0.0, 0.0, -0.055 * w), chrome);
    all_of(&mut m, mark, Part::Hot, 0);
    // how far down it goes
    let deep = |u: f32, w: f32| mouth(1.0 - u, 1.0, 1.0 - w) + v(0.0, 0.0, -0.045 + 0.20 * w);
    let mark = m.mark();
    sheet(&mut m, 16, 1, deep, MAW);
    let middle = neck + v(0.0, -0.075, 0.0);
    m.uv_since(mark, |_, p| Part::Maw.uv(0, Vec2::new((p.x - middle.x) / 0.49, (p.y - middle.y) / 0.49)));
    // bristles
    for i in 0..5 {
        let x = (i as f32 - 2.0) * 0.168;
        spike(&mut m, middle + v(x, 0.135, -0.455), v(0.0, -1.0, -0.18), 0.062, 0.135, 4, BONE);
    }
    for i in 0..4 {
        let x = (i as f32 - 1.5) * 0.168;
        spike(&mut m, middle + v(x, -0.140, -0.455), v(0.0, 1.0, -0.18), 0.054, 0.100, 4, BONE);
    }
    for s in [-1.0, 1.0] {
        let e = middle + v(0.185 * s, 0.215, -0.20);
        let mark = m.mark();
        ball(&mut m, e, v(0.140, 0.140, 0.130), 8, 4, enamel);
        shade(&mut m, mark);
        eye(&mut m, e + v(0.015 * s, 0.02, -0.075), v(0.14 * s, 0.16, -1.0), 0.122, BONE);
    }
    // a flex, and the plug it was never without
    let tail = v(0.0, -0.20, 0.55);
    m.set_limb(Sway, tail);
    let flex = [tail, v(0.02, -0.33, 0.70), v(-0.05, -0.47, 0.84), v(-0.09, -0.52, 0.98), v(-0.06, -0.48, 1.11), v(-0.02, -0.40, 1.20)];
    wire(&mut m, &flex, 0.027, 0.022, 4, dark);
    let (end, way) = (flex[5], v(0.16, 0.42, 1.0).normalize());
    turned(&mut m, end, way, &[(0.030, -0.02), (0.080, 0.04), (0.085, 0.12), (0.0, 0.135)], 6, chrome);
    for s in [-1.0, 1.0] {
        let p = end + v(0.040 * s, 0.0, 0.0) + way * 0.11;
        rod(&mut m, p, p + way * 0.12, 0.016, 0.012, 3, BRASS);
    }
    m
}

// ─── a garden gnome ─────────────────────────────────────────────────────────

/// A garden gnome. It is four metres tall and it was not there before.
fn tidewalker(coat: Color) -> MeshData {
    let (hat, skin, beard, boot, gold, clay) =
        (rgb(0.68, 0.13, 0.17), rgb(0.96, 0.72, 0.58), rgb(0.95, 0.94, 0.90), rgb(0.26, 0.17, 0.13), rgb(0.88, 0.66, 0.26), rgb(0.74, 0.44, 0.32));
    let mut m = MeshData::new();
    for s in [-1.0, 1.0] {
        ball(&mut m, v(0.185 * s, FLOOR + 0.085, -0.13), v(0.165, 0.105, 0.29), 8, 3, boot);
    }
    let body = Pot {
        at: v(0.0, 0.0, 0.02),
        wide: 1.0,
        deep: 0.92,
        profile: &[(0.0, -0.54), (0.36, -0.53), (0.475, -0.44), (0.490, -0.26), (0.440, -0.04), (0.330, 0.18), (0.18, 0.30)],
    };
    body.add(&mut m, 14, coat);
    // the glaze is off here and there, and what is under it is flowerpot
    body.patch(&mut m, (1.75, -0.40), (0.10, 0.040), 5, clay);
    body.patch(&mut m, (1.86, -0.36), (0.07, 0.030), 4, clay);
    // a belt with the buckle everybody's grandmother's had
    let girdle = |u: f32, w: f32| {
        let (p, n) = body.on(-u * TAU, -0.30 + 0.085 * w);
        p + n * 0.020
    };
    sheet(&mut m, 14, 1, girdle, rgb(0.14, 0.11, 0.12));
    shade(&mut m, 0);
    let (p, n) = body.on(0.0, -0.257);
    m.add_extrude(&round_rect(0.20, 0.155, 0.03, 1), 0.04, 0.012, Transform::from_translation(p + n * 0.03).with_rotation(Quat::from_rotation_y(PI)), gold);
    // two arms, folded on his belly until you look away (the joint is the shoulder)
    for s in [-1.0, 1.0] {
        let shoulder = v(0.335 * s, 0.100, 0.0);
        m.set_limb(Own, shoulder);
        let mark = m.mark();
        let (elbow, wrist) = (v(0.585 * s, -0.165, -0.12), v(0.215 * s, -0.200, -0.490));
        ball(&mut m, shoulder, v(0.125, 0.125, 0.125), 7, 4, coat);
        wire(&mut m, &[shoulder, elbow, wrist], 0.122, 0.104, 7, coat);
        turned(&mut m, wrist, wrist - elbow, &[(0.110, -0.035), (0.130, 0.0), (0.110, 0.045)], 8, beard);
        // hands like two buns, one on top of the other (on wrists: the one who waves shows his)
        let hand = v(0.080 * s, -0.200 + 0.030 * s, -0.545 - 0.02 * s);
        wire(&mut m, &[wrist, hand], 0.092, 0.080, 6, skin);
        ball(&mut m, hand, v(0.135, 0.088, 0.085), 7, 4, skin);
        ball(&mut m, v(0.130 * s, -0.105 + 0.030 * s, -0.545), v(0.040, 0.062, 0.042), 5, 3, skin);
        shade(&mut m, mark);
    }
    // the head
    m.set_limb(Own2, v(0.0, 0.30, 0.02));
    let mark = m.mark();
    let face = v(0.0, 0.470, -0.045);
    ball(&mut m, face, v(0.315, 0.275, 0.290), 11, 6, skin);
    // hair at the back, for it is mostly the back of him that you are not looking at
    turned(&mut m, v(0.0, 0.27, 0.03), Vec3::Y, &[(0.0, 0.0), (0.260, 0.03), (0.330, 0.14), (0.320, 0.32)], 12, beard);
    // the beard: a bib of plaster, combed, from ear to ear and under what he has there
    let locks = |u: f32, w: f32| {
        let a = (u - 0.5) * PI * 1.06;
        let wide = 0.365 * (1.0 - w * w * w).max(0.0).powf(0.8) + 0.010;
        let comb = 1.0 + 0.060 * (u * PI * 9.0).cos() * (w * 2.0).min(1.0);
        let top = 0.490 - 0.235 * a.cos().max(0.0).powf(1.3);
        v(a.sin() * wide * comb, top + (-0.170 - top) * w, -0.055 - a.cos() * (0.300 + 0.135 * (w * PI).sin() + 0.10 * w) * comb)
    };
    let first = m.mark();
    sheet(&mut m, 14, 5, locks, beard);
    m.paint_since(first, |p, _, c| c * (0.88 + 0.12 * (p.x * 42.0).cos()));
    // a moustache you could hang a coat on, and a nose
    for s in [-1.0, 1.0] {
        wire(&mut m, &[face + v(0.030 * s, -0.070, -0.335), face + v(0.150 * s, -0.095, -0.325), face + v(0.265 * s, -0.045, -0.250), face + v(0.335 * s, 0.035, -0.190)], 0.056, 0.012, 5, beard);
    }
    ball(&mut m, face + v(0.0, -0.020, -0.330), v(0.092, 0.080, 0.085), 7, 5, rgb(0.93, 0.50, 0.46));
    shade(&mut m, mark);
    for s in [-1.0, 1.0] {
        disc(&mut m, face + v(0.128 * s, 0.062, -0.262), v(0.36 * s, 0.10, -1.0), 0.088, 0.022, 10, Part::Gnome, if s > 0.0 { 0 } else { 2 }, BONE);
        // apples for cheeks
        disc(&mut m, face + v(0.215 * s, -0.045, -0.222), v(0.80 * s, 0.0, -1.0), 0.056, 0.0, 7, Part::Paint, 0, rgb(0.94, 0.50, 0.46));
    }
    // he has always been smiling
    disc(&mut m, face + v(0.0, -0.150, -0.318), v(0.0, -0.06, -1.0), 0.178, 0.018, 12, Part::Gnome, 1, skin);
    // the hat, which is most of him: what you see first is this, over the edge of the world
    let mark = m.mark();
    let brim = v(0.0, 0.635, 0.03);
    turned(&mut m, brim, Vec3::Y, &[(0.24, -0.02), (0.365, -0.045), (0.385, 0.015), (0.325, 0.10), (0.265, 0.28), (0.190, 0.55), (0.095, 0.87), (0.0, 1.10)], 13, hat);
    // (somebody dropped him once)
    let (a, h) = (1.25f32, 0.150);
    disc(&mut m, brim + v(a.sin() * 0.316, h, -a.cos() * 0.316), v(a.sin(), 0.30, -a.cos()), 0.050, 0.0, 5, Part::Paint, 0, clay);
    m.deform_since(mark, |p| {
        let h = ((p.y - brim.y) / 1.10).max(0.0);
        p + v(0.13 * h * h * h, 0.0, 0.22 * h * h + 0.05 * h)
    });
    shade(&mut m, mark);
    m
}

// ─── a librarian ────────────────────────────────────────────────────────────

/// The librarian. Sssh.
fn static_herald(baize: Color) -> MeshData {
    let (cream, skin, hair, rim) = (rgb(0.95, 0.92, 0.84), rgb(0.88, 0.87, 0.90), rgb(0.36, 0.35, 0.44), rgb(0.15, 0.13, 0.18));
    let mut m = MeshData::new();
    // a skirt to the ground with no feet under it, coming away at the hem into nothing on the air
    let pleat = |p: Vec3| {
        let a = p.z.atan2(p.x);
        let k = ((0.18 - p.y) / 0.78).clamp(0.0, 1.0);
        v(p.x * (1.0 + 0.10 * k * (a * 7.0).cos()), p.y, p.z * (1.0 + 0.10 * k * (a * 7.0).cos()))
    };
    turned(&mut m, Vec3::ZERO, Vec3::Y, &[(0.325, -0.42), (0.285, -0.22), (0.225, 0.02), (0.170, 0.20), (0.150, 0.31)], 14, baize);
    m.deform_since(0, pleat);
    shade(&mut m, 0);
    let mark = m.mark();
    for (i, (lo, hi)) in [((0.405, -0.60), (0.375, -0.53)), ((0.375, -0.53), (0.350, -0.47)), ((0.350, -0.47), (0.325, -0.42))].into_iter().enumerate() {
        m.set_limb(Sheet, v(i as f32, -0.46, 0.0));
        turned(&mut m, Vec3::ZERO, Vec3::Y, &[lo, hi], 14, rgb(0.62, 0.74, 0.96));
    }
    m.deform_since(mark, pleat);
    all_of(&mut m, mark, Part::Snow, 0);
    m.set_limb(Body, Vec3::ZERO);
    turned(&mut m, Vec3::ZERO, Vec3::Y, &[(0.0, -0.44), (0.33, -0.43)], 9, MAW);
    // buttoned up
    let mark = m.mark();
    let chest = Pot { at: Vec3::ZERO, wide: 1.0, deep: 0.74, profile: &[(0.150, 0.30), (0.185, 0.42), (0.225, 0.56), (0.215, 0.65), (0.130, 0.725), (0.070, 0.75)] };
    chest.add(&mut m, 12, baize);
    shade(&mut m, mark);
    turned(&mut m, Vec3::ZERO, Vec3::Y, &[(0.150, 0.275), (0.172, 0.285), (0.172, 0.325), (0.155, 0.335)], 12, cream);
    turned(&mut m, Vec3::ZERO, Vec3::Y, &[(0.095, 0.705), (0.110, 0.735), (0.082, 0.815), (0.070, 0.82)], 9, cream);
    let (p, n) = chest.on(0.0, 0.665);
    disc(&mut m, p + n * 0.01 + v(0.0, 0.045, 0.0), v(0.0, 0.25, -1.0), 0.036, 0.022, 7, Part::Shine, 0, rgb(0.94, 0.74, 0.32));
    rod(&mut m, v(0.0, 0.72, 0.0), v(0.0, 0.94, -0.015), 0.055, 0.050, 7, skin);
    // the arm that points (the joint is the shoulder): until then it hangs, and it is too long
    let shoulder = v(-0.215, 0.610, 0.0);
    m.set_limb(Own, shoulder);
    let mark = m.mark();
    ball(&mut m, shoulder, v(0.082, 0.085, 0.080), 7, 4, baize);
    let (elbow, wrist) = (v(-0.285, 0.270, 0.035), v(-0.290, -0.035, -0.010));
    wire(&mut m, &[shoulder, elbow, wrist], 0.070, 0.058, 7, baize);
    turned(&mut m, wrist, wrist - elbow, &[(0.052, -0.03), (0.072, 0.0), (0.066, 0.04), (0.0, 0.03)], 7, cream);
    ball(&mut m, wrist + v(0.0, -0.080, -0.004), v(0.056, 0.066, 0.048), 7, 4, skin);
    // (the finger is as long as the rest of her hand and the wrist)
    let hand = wrist + v(0.010, -0.125, -0.010);
    wire(&mut m, &[hand, hand + v(0.004, -0.110, 0.0), hand + v(0.0, -0.250, -0.014)], 0.027, 0.015, 5, skin);
    shade(&mut m, mark);
    // the head, and the finger on its lips goes with it
    m.set_limb(Own2, v(0.0, 0.86, 0.0));
    let mark = m.mark();
    let head = v(0.0, 1.075, -0.015);
    ball(&mut m, head, v(0.148, 0.195, 0.165), 10, 6, skin);
    // hair drawn back so tight that it hears
    ball(&mut m, head + v(0.0, 0.045, 0.046), v(0.166, 0.182, 0.156), 10, 6, hair);
    ball(&mut m, head + v(0.0, 0.250, 0.085), v(0.122, 0.106, 0.120), 8, 4, hair);
    spike(&mut m, head + v(0.0, 0.010, -0.160), v(0.0, -0.55, -1.0), 0.026, 0.062, 4, skin);
    let bent = v(0.430, 0.465, -0.165);
    wire(&mut m, &[v(0.205, 0.615, 0.0), bent, v(0.105, 0.735, -0.240)], 0.072, 0.055, 7, baize);
    ball(&mut m, v(0.205, 0.615, 0.0), v(0.082, 0.085, 0.080), 7, 4, baize);
    turned(&mut m, v(0.118, 0.723, -0.238), v(-0.325, 0.270, -0.075), &[(0.054, -0.02), (0.074, 0.01), (0.064, 0.05), (0.0, 0.045)], 7, cream);
    ball(&mut m, v(0.052, 0.780, -0.245), v(0.058, 0.052, 0.046), 6, 4, skin);
    // (long enough for two)
    wire(&mut m, &[v(0.022, 0.795, -0.240), v(0.004, 0.885, -0.222), v(0.0, 1.022, -0.206)], 0.026, 0.018, 5, skin);
    shade(&mut m, mark);
    // a pencil through the bun
    let (tip, end) = (head + v(-0.235, 0.330, 0.050), head + v(0.225, 0.165, 0.100));
    rod(&mut m, tip, end, 0.017, 0.017, 5, rgb(0.98, 0.78, 0.22));
    spike(&mut m, tip, tip - end, 0.017, 0.055, 5, BONE);
    ball(&mut m, end, Vec3::splat(0.022), 5, 3, rgb(0.94, 0.52, 0.58));
    // spectacles, winged. There is nothing on this channel either
    for s in [-1.0, 1.0] {
        let p = head + v(0.078 * s, 0.035, -0.152);
        let out = v(0.24 * s, 0.04, -1.0);
        disc(&mut m, p, out, 0.082, 0.020, 11, Part::Specs, if s > 0.0 { 0 } else { 2 }, rgb(0.74, 0.86, 1.0));
        spike(&mut m, p + v(0.052 * s, 0.040, 0.0), v(1.0 * s, 0.62, 0.15), 0.030, 0.088, 4, rim);
        rod(&mut m, p + v(0.070 * s, 0.0, 0.02), head + v(0.165 * s, 0.020, 0.04), 0.010, 0.010, 3, rim);
    }
    rod(&mut m, head + v(-0.030, 0.040, -0.176), head + v(0.030, 0.040, -0.176), 0.010, 0.010, 4, rim);
    disc(&mut m, head + v(0.0, -0.092, -0.142), v(0.0, -0.12, -1.0), 0.062, 0.006, 8, Part::Specs, 1, skin);
    m
}

// ─── a piñata ───────────────────────────────────────────────────────────────

/// Rows of fringe in the whole of `PAPER_HIGH` metres either side of `PAPER_MID`, the same all over
/// it, so that a leg's go on where the belly's stop.
const PAPER: (f32, f32) = (0.30, 0.95);

/// One side of a cardboard box with fringe glued to it: from `a` (its lower left as you look at it)
/// across to `b`, and up to `c`.
fn papered(m: &mut MeshData, a: Vec3, b: Vec3, c: Vec3, color: Color) {
    let mark = m.mark();
    m.add_quad([a, b, b + (c - a), c], color);
    let (x, w) = ((b - a).normalize(), (b - a).length());
    m.uv_since(mark, |_, p| Part::Fringe.uv(0, Vec2::new(((p - a).dot(x) - w * 0.5) / PAPER.1, (p.y - PAPER.0) / PAPER.1)));
}

/// A cardboard box, `half` its size, fringed on the four sides that hang, plain on top.
fn paper_box(m: &mut MeshData, half: Vec3, tf: Transform, color: Color, top: Color) {
    let p = |x: f32, y: f32, z: f32| tf.transform_point(v(x * half.x, y * half.y, z * half.z));
    // front, back, left, right
    papered(m, p(1.0, -1.0, -1.0), p(-1.0, -1.0, -1.0), p(1.0, 1.0, -1.0), color);
    papered(m, p(-1.0, -1.0, 1.0), p(1.0, -1.0, 1.0), p(-1.0, 1.0, 1.0), color);
    papered(m, p(-1.0, -1.0, -1.0), p(-1.0, -1.0, 1.0), p(-1.0, 1.0, -1.0), color);
    papered(m, p(1.0, -1.0, 1.0), p(1.0, -1.0, -1.0), p(1.0, 1.0, 1.0), color);
    m.add_quad([p(1.0, 1.0, -1.0), p(-1.0, 1.0, -1.0), p(-1.0, 1.0, 1.0), p(1.0, 1.0, 1.0)], top);
    m.add_quad([p(1.0, -1.0, 1.0), p(-1.0, -1.0, 1.0), p(-1.0, -1.0, -1.0), p(1.0, -1.0, -1.0)], tone(color, 0.5));
}

/// A piñata from a birthday nobody came to.
fn glowspore_horror(rose: Color) -> MeshData {
    let (lemon, mint, sky, card) = (rgb(1.0, 0.86, 0.36), rgb(0.46, 0.96, 0.72), rgb(0.44, 0.76, 1.0), rgb(0.72, 0.54, 0.38));
    let mut m = MeshData::new();
    let paper = |m: &mut MeshData, half: Vec3, tf: Transform, top: Color| paper_box(m, half, tf, rose, top);
    paper(&mut m, v(0.265, 0.235, 0.43), at(v(0.0, 0.02, 0.10)), lemon);
    // paper that does not quite reach round: a ragged skirt under the belly
    let hem = |u: f32, w: f32| {
        let t = u * 4.0;
        let (x, z) = match t as i32 {
            0 => (0.285, 0.55 - 0.90 * t),
            1 => (0.285 - 0.57 * (t - 1.0), -0.35),
            2 => (-0.285, -0.35 + 0.90 * (t - 2.0)),
            _ => (-0.285 + 0.57 * (t - 3.0).min(1.0), 0.55),
        };
        let rag = if (u * 32.0).round() as i32 % 2 == 0 { 1.0 } else { 0.35 };
        v(x * (1.0 + 0.10 * w), -0.17 - 0.13 * w * rag, z + 0.03 * w * z.signum())
    };
    let mark = m.mark();
    m.add_sheet((cut(32, 8), 1), Transform::IDENTITY, sky, tone(sky, 0.6), |u, w| hem(1.0 - u, w));
    all_of(&mut m, mark, Part::Edge, 0);
    // somebody got as far as one good swing
    let (p, out) = (v(0.268, 0.00, 0.20), Vec3::X);
    let burst: Vec<Vec2> = (0..12).map(|i| Vec2::from_angle(i as f32 / 12.0 * TAU) * if i % 2 == 0 { 0.150 } else { 0.085 }).collect();
    m.add_extrude(&burst, 0.016, 0.004, Transform::from_translation(p).with_rotation(Quat::from_rotation_y(PI * 0.5)), MAW);
    for (y, z, r, c) in [(0.02, 0.03, 0.050, lemon), (-0.045, -0.035, 0.044, mint), (0.045, -0.055, 0.040, rgb(1.0, 0.98, 0.94))] {
        let mark = m.mark();
        ball(&mut m, p + out * 0.012 + v(0.0, y, z), Vec3::splat(r), 6, 4, c);
        all_of(&mut m, mark, Part::Edge, 0);
    }
    // four legs of the same cardboard
    for (s, leg) in [(-1.0, LegL), (1.0, LegR)] {
        for z in [-0.22, 0.42] {
            let hip = v(0.165 * s, -0.16, z);
            m.set_limb(leg, hip);
            paper(&mut m, v(0.090, 0.205, 0.100), at(v(0.165 * s, -0.375, z)), mint);
            m.add_box(v(0.195, 0.035, 0.215), at(v(0.165 * s, FLOOR + 0.017, z)), card);
        }
    }
    // the neck and the head
    m.set_limb(Body, Vec3::ZERO);
    paper(&mut m, v(0.150, 0.270, 0.150), at(v(0.0, 0.40, -0.35)).with_rotation(Quat::from_rotation_x(-0.36)), mint);
    let nod = at(v(0.0, 0.700, -0.585)).with_rotation(Quat::from_rotation_x(-0.26));
    paper(&mut m, v(0.172, 0.165, 0.265), nod, sky);
    let on = |x: f32, y: f32, z: f32| nod.transform_point(v(x, y, z));
    let front = nod.rotation * Vec3::NEG_Z;
    // a muzzle, two nostrils and a smile somebody drew on with a felt pen
    m.add_box(v(0.300, 0.235, 0.06), Transform::from_translation(on(0.0, -0.030, -0.285)).with_rotation(nod.rotation), rgb(1.0, 0.95, 0.86));
    panel(&mut m, on(0.0, -0.030, -0.3165), front, Vec2::new(0.145, 0.112), Part::Fringe, 1, rgb(1.0, 0.95, 0.86));
    // googly eyes: nobody could find two the same size
    for (s, y, r) in [(-1.0, 0.055, 0.122), (1.0, 0.075, 0.098)] {
        let p = on(0.178 * s, y, -0.075);
        disc(&mut m, p, v(1.0 * s, 0.10, -0.62), r, 0.050, 10, Part::Eye, if s > 0.0 { 0 } else { 2 }, BONE);
    }
    for s in [-1.0, 1.0] {
        let root = on(0.105 * s, 0.150, 0.130);
        m.set_limb(Sway, root);
        let ear = |u: f32, w: f32| root + v((u - 0.5) * 0.150 * (1.0 - 0.75 * w * w) + 0.075 * s * w, 0.400 * w, 0.055 * w * w - 0.02);
        let mark = m.mark();
        m.add_sheet((cut(2, 1), cut(3, 1)), Transform::IDENTITY, lemon, rose, |u, w| ear(1.0 - u, w));
        all_of(&mut m, mark, Part::Edge, 0);
    }
    // the one guest: a paper hat
    m.set_limb(Body, Vec3::ZERO);
    let (seat, up) = (on(0.0, 0.158, -0.060), (nod.rotation * v(0.10, 1.0, -0.12)).normalize());
    let mark = m.mark();
    turned(&mut m, seat, up, &[(0.118, 0.0), (0.0, 0.330)], 9, rgb(0.98, 0.97, 1.0));
    m.paint_since(mark, |p, _, c| if ((p - seat).dot(up) * 19.0 + (p.x - seat.x) * 9.0).sin() > 0.0 { c } else { linear(rose) });
    ball(&mut m, seat + up * 0.335, Vec3::splat(0.045), 6, 4, lemon);
    // the rope it hung from, bitten through
    let hook = v(0.0, 0.245, 0.13);
    m.set_limb(Sway, hook);
    let rope = [hook, hook + v(0.02, 0.24, 0.03), hook + v(-0.03, 0.44, 0.10), hook + v(0.05, 0.62, 0.15)];
    wire(&mut m, &rope, 0.026, 0.024, 5, card);
    for (x, z) in [(-0.07, 0.0), (0.06, -0.05), (0.03, 0.08)] {
        wire(&mut m, &[rope[3], rope[3] + v(x, 0.09, z)], 0.013, 0.005, 3, card);
    }
    // a tail of party streamers, and a rosette for coming last
    let rump = v(0.0, 0.11, 0.535);
    m.set_limb(Sway, rump);
    for (i, c) in [rose, lemon, mint, sky].into_iter().enumerate() {
        let a = (i as f32 - 1.5) * 0.36;
        let strip = |u: f32, w: f32| rump + v(a.sin() * 0.44 * w + (u - 0.5) * 0.060, 0.14 * (w * PI).sin() - 0.30 * w * w, 0.42 * w * a.cos());
        let mark = m.mark();
        m.add_sheet((1, cut(4, 2)), Transform::IDENTITY, c, c, strip);
        all_of(&mut m, mark, Part::Edge, 0);
    }
    m
}
