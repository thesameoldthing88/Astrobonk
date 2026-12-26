//! What the door is made of. Everything stands on y = 0, looks along +Z and is in metres; its
//! hinges are on the left of whoever stands in front of it, and it opens inwards, as a front door
//! does. There is no inwards. Whoever walks round it finds the hall side of it: a chain nobody has
//! put on, the works of the bell, and a hook with somebody's raincoat, a very small one.

use super::{HIGH, LAMP};
use crate::meshkit::{at, MeshData};
use crate::scenery::kit::*;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// The leaf, and the top of the doorstep it stands on.
pub const WIDE: f32 = 1.26;
pub const TALL: f32 = 2.24;
pub const SILL: f32 = 0.17;
const THICK: f32 = 0.085;
pub const HINGE: Vec3 = Vec3::new(-WIDE * 0.5, SILL, 0.0);
/// The round window: from the hinge, and half across.
pub const WINDOW: Vec3 = Vec3::new(WIDE * 0.5, 1.60, 0.0);
pub const PANE: f32 = 0.245;
/// The turtle's own way in, at the bottom of it: where it hangs, from the hinge of the door.
pub const FLAP: Vec3 = Vec3::new(WIDE * 0.5, 0.43, THICK * 0.5 + 0.022);
const FLAP_WIDE: f32 = 0.46;
const FLAP_HIGH: f32 = 0.34;
/// The bell: the button in its brass, and what it rings.
pub const BUTTON: Vec3 = Vec3::new(WIDE * 0.5 + 0.125, 1.32, 0.150);
pub const CHIMES: Vec3 = Vec3::new(0.0, 2.16, -0.235);
/// The mouth of the lamp's shade, and which way it looks: down at the mat.
pub const SHADE: Vec3 = Vec3::new(0.05, LAMP - 0.62, 1.22);

const GREEN: u32 = 0x2C9A5E;
const DEEP: u32 = 0x1C7547;
const CREAM: u32 = 0xF5ECDA;
const BRASS: u32 = 0xF3B93C;
const IRON: u32 = 0x33405E;

/// `add_extrude`, its middle at (x, y, z).
fn plate(m: &mut MeshData, w: f32, h: f32, r: f32, deep: f32, bevel: f32, c: Vec3, col: Color) {
    m.add_extrude(&card(w, h, r), deep, bevel, at(c), col);
}

/// Something round that stands out from the door toward +Z (`s` -1: from the back of it).
fn boss(m: &mut MeshData, c: Vec3, s: f32, profile: &[(f32, f32)], seg: usize, col: Color) {
    m.add_lathe(profile, seg, Transform::from_translation(c).with_rotation(turn_x(90.0 * s)), col);
}

fn arch(w: f32, h: f32, rise: f32) -> Vec<Vec2> {
    let mut o = vec![Vec2::new(-w, 0.0), Vec2::new(w, 0.0)];
    o.extend((0..=8).map(|i| i as f32 / 8.0 * PI).map(|a| Vec2::new(a.cos() * w, h + a.sin().max(0.0).powf(0.8) * rise)));
    o
}

/// Everything that stays where it is: the step, the mat, the frame, and the long neck of the lamp.
pub fn frame(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (cream, shade, brass, iron) = (p.lit(CREAM), p.lit(0xCFC3B4), p.lit(BRASS), p.lit(IRON));

    // a doorstep that has been trodden on for a hundred years, in the middle
    let k = m.mark();
    m.add_pillow(Vec3::new(1.06, 0.24, 0.66), 7.0, 7, at(Vec3::new(0.0, SILL - 0.24, 0.24)), p.lit(0xC2BDD0));
    m.deform_since(k, |q| q - Vec3::Y * if q.y > 0.0 { 0.028 * (1.0 - (q.x / 0.62).powi(2)).max(0.0) * (q.z / 0.5).clamp(0.0, 1.0) } else { 0.0 });

    // the frame, a cap with a bow in it, and the threshold
    for s in [-1.0, 1.0] {
        plate(&mut m, 0.17, SILL + TALL + 0.02, 0.03, 0.25, 0.022, Vec3::new(s * (WIDE * 0.5 + 0.095), (SILL + TALL) * 0.5 + 0.01, 0.0), cream);
        plate(&mut m, 0.23, 0.24, 0.03, 0.31, 0.02, Vec3::new(s * (WIDE * 0.5 + 0.095), SILL + 0.10, 0.0), cream);
    }
    let top = SILL + TALL;
    plate(&mut m, WIDE + 0.38, 0.17, 0.03, 0.25, 0.022, Vec3::new(0.0, top + 0.085, 0.0), cream);
    plate(&mut m, WIDE + 0.56, 0.075, 0.03, 0.40, 0.02, Vec3::new(0.0, top + 0.20, 0.0), cream);
    m.add_extrude(&arch(WIDE * 0.5 + 0.20, 0.03, HIGH - top - 0.29), 0.24, 0.03, at(Vec3::new(0.0, top + 0.23, 0.0)), cream);
    m.add_extrude(&arch(WIDE * 0.5 + 0.02, 0.02, HIGH - top - 0.40), 0.27, 0.012, at(Vec3::new(0.0, top + 0.265, 0.0)), shade);
    plate(&mut m, WIDE, 0.035, 0.01, 0.20, 0.008, Vec3::new(0.0, SILL + 0.012, 0.0), p.lit(0x8C5B3A));

    // the bell: a brass plate one can find in the dark
    boss(&mut m, BUTTON - Vec3::Z * 0.026, 1.0, &[(0.0, -0.01), (0.112, -0.01), (0.112, 0.012), (0.094, 0.030), (0.070, 0.032), (0.064, 0.016), (0.0, 0.016)], 18, brass);

    // the mat, and the place in front of the flap where it is worn down to the string
    let k = m.mark();
    m.add_extrude(&card(0.94, 0.56, 0.05), 0.045, 0.014, put(0.0, SILL + 0.012, 0.50, turn_x(-90.0)), p.lit(0x9A6B3E));
    m.add_extrude(&card(0.80, 0.42, 0.03), 0.047, 0.004, put(0.0, SILL + 0.014, 0.50, turn_x(-90.0)), p.lit(0xC89A5E));
    let (worn, edge) = (v3(p.lit(0xE2C48F)), v3(p.lit(0x9A6B3E)));
    m.add_extrude(&circle(12, 0.17, 0.13), 0.049, 0.0, put(0.0, SILL + 0.0155, 0.40, turn_x(-90.0)), p.lit(0xE2C48F));
    m.paint_since(k, |q, n, c| if n.y > 0.9 && c.distance(worn) > 0.02 && c.distance(edge) > 0.02 && (q.x * 40.0).sin() > 0.0 { c * 0.94 } else { c });

    // behind it: the box of the bell, and what the chain would hang in
    plate(&mut m, 0.46, 0.20, 0.03, 0.12, 0.016, CHIMES + Vec3::new(0.0, 0.10, 0.03), p.lit(0xA97242));
    plate(&mut m, 0.34, 0.09, 0.02, 0.13, 0.008, CHIMES + Vec3::new(0.0, 0.10, 0.027), p.lit(0x7C4F2C));

    // and the lamp. Whoever put it up had a longer pipe than he needed, and used all of it
    let neck: Vec<Vec3> = through(
        &[
            Vec3::new(0.98, -0.30, -0.10),
            Vec3::new(0.97, 1.40, -0.12),
            Vec3::new(1.03, 3.10, -0.17),
            Vec3::new(0.94, 4.90, -0.20),
            Vec3::new(0.82, 6.30, -0.02),
            Vec3::new(0.52, LAMP - 0.12, 0.46),
            Vec3::new(0.16, LAMP - 0.02, 1.02),
            SHADE + Vec3::Y * 0.40,
        ],
        4,
    );
    let radii: Vec<f32> = (0..neck.len()).map(|i| 0.066 - 0.024 * i as f32 / (neck.len() - 1) as f32).collect();
    m.add_tube(&neck, &radii, 9, Transform::IDENTITY, iron);
    for (y, x, z) in [(0.62, 0.975, -0.112), (1.95, 0.99, -0.135)] {
        plate(&mut m, 0.30, 0.085, 0.02, 0.17, 0.016, Vec3::new(x - 0.10, y, z + 0.02), brass);
    }
    m.add_lathe(&[(0.085, 0.0), (0.10, 0.02), (0.10, 0.12), (0.085, 0.14)], 12, at(Vec3::new(1.03, 3.05, -0.17)), brass);
    // its shade: enamel, green outside like the door
    let hang = Transform::from_translation(SHADE).with_rotation(lamp_leans());
    m.add_lathe(&[(0.50, -0.02), (0.53, 0.0), (0.50, 0.035), (0.36, 0.17), (0.17, 0.27), (0.13, 0.36), (0.075, 0.40), (0.0, 0.42)], 22, hang, p.lit(GREEN));
    m.add_lathe(&[(0.535, -0.012), (0.55, 0.004), (0.535, 0.024)], 22, hang, cream);
    ground_shade(&mut m, 0, 0.35, 0.28);
    m
}

/// How the lamp hangs: a little askew, and looking at the mat.
pub fn lamp_leans() -> Quat {
    turn_x(9.0) * turn_z(-4.0)
}

/// The door itself, from its hinge.
pub fn leaf(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (green, deep, brass, cream) = (p.lit(GREEN), p.lit(DEEP), p.lit(BRASS), p.lit(CREAM));
    let mid = WIDE * 0.5;
    plate(&mut m, WIDE - 0.012, TALL - 0.012, 0.02, THICK, 0.010, Vec3::new(mid, TALL * 0.5, 0.0), green);
    for s in [1.0f32, -1.0] {
        let z = s * THICK * 0.5;
        // two tall panels either side of the way in for turtles, let in and with a bead round them
        for x in [-0.385, 0.385] {
            plate(&mut m, 0.27, 0.86, 0.035, 0.022, 0.009, Vec3::new(mid + x, 0.70, z), green);
            plate(&mut m, 0.20, 0.79, 0.025, 0.028, 0.004, Vec3::new(mid + x, 0.70, z), deep);
        }
        plate(&mut m, 0.40, 0.32, 0.03, 0.022, 0.009, Vec3::new(mid, 0.93, z), green);
        plate(&mut m, 0.33, 0.25, 0.022, 0.028, 0.004, Vec3::new(mid, 0.93, z), deep);
        // the ring of the window (its glass is a thing of its own), and a cross in it
        let c = Vec3::new(WINDOW.x, WINDOW.y, z);
        boss(&mut m, c, s, &[(PANE + 0.075, 0.0), (PANE + 0.072, 0.030), (PANE + 0.040, 0.050), (PANE + 0.008, 0.044), (PANE - 0.004, 0.016)], 30, brass);
        for a in 0..8 {
            let a = (a as f32 + 0.5) / 8.0 * TAU;
            boss(&mut m, c + Vec3::new(a.cos(), a.sin(), 0.0) * (PANE + 0.042) + Vec3::Z * s * 0.046, s, &[(0.014, 0.0), (0.010, 0.010), (0.0, 0.012)], 6, p.lit(0xC98A22));
        }
        for turn in [0.0, 90.0] {
            m.add_extrude(&card(PANE * 2.0, 0.030, 0.008), 0.024, 0.006, Transform::from_translation(c + Vec3::Z * s * 0.024).with_rotation(turn_z(turn)), cream);
        }
        // a knob one could turn with a glove on
        let knob = Vec3::new(WIDE - 0.135, 1.04, z);
        plate(&mut m, 0.10, 0.27, 0.045, 0.022, 0.006, knob - Vec3::Y * 0.055 + Vec3::Z * s * 0.008, brass);
        boss(&mut m, knob, s, &[(0.030, 0.0), (0.026, 0.050), (0.052, 0.068), (0.070, 0.098), (0.066, 0.130), (0.042, 0.150), (0.0, 0.156)], 16, brass);
        boss(&mut m, knob - Vec3::Y * 0.125 + Vec3::Z * s * 0.018, s, &[(0.017, 0.0), (0.0, 0.004)], 8, p.lit(0x3A2A20));
        // the frame of the flap, screwed on, a little crooked
        let f = Vec3::new(FLAP.x, FLAP.y - FLAP_HIGH * 0.5 + 0.02, z);
        let k = m.mark();
        let (w, h) = (FLAP_WIDE * 0.5, FLAP_HIGH * 0.5);
        for (x, y, bw, bh) in [(0.0, h + 0.03, FLAP_WIDE + 0.13, 0.055), (0.0, -h - 0.025, FLAP_WIDE + 0.13, 0.050), (-w - 0.035, 0.0, 0.055, FLAP_HIGH + 0.06), (w + 0.035, 0.0, 0.055, FLAP_HIGH + 0.06)] {
            plate(&mut m, bw, bh, 0.012, 0.050, 0.010, Vec3::new(x, y, 0.0), cream);
        }
        m.add_extrude(&card(FLAP_WIDE + 0.03, FLAP_HIGH + 0.02, 0.02), 0.012, 0.0, Transform::IDENTITY, p.lit(0x12233A));
        let sit = Transform::from_translation(f).with_rotation(turn_z(1.6 * s));
        m.deform_since(k, |q| sit.transform_point(q));
    }
    // the hall side of it: a hook, and on the hook a raincoat for somebody who is not very tall
    let z = -THICK * 0.5;
    let hook = Vec3::new(mid - 0.30, 1.34, z);
    plate(&mut m, 0.09, 0.13, 0.03, 0.03, 0.008, hook, brass);
    m.add_tube(&through(&[hook + Vec3::new(0.0, 0.0, -0.01), hook + Vec3::new(0.0, -0.02, -0.075), hook + Vec3::new(0.0, 0.035, -0.095)], 3), &[0.013; 7], 6, Transform::IDENTITY, brass);
    raincoat(&mut m, p, hook + Vec3::new(0.0, -0.005, -0.075));
    // the chain, hanging down, because nobody was expected
    let from = Vec3::new(WIDE - 0.05, 1.42, z - 0.02);
    plate(&mut m, 0.10, 0.06, 0.015, 0.03, 0.006, from, brass);
    for i in 0..7 {
        let q = from + Vec3::new(-0.03 + 0.004 * (i as f32 * 2.1).sin(), -0.045 - i as f32 * 0.033, -0.012);
        m.add_torus(0.017, 0.0055, 9, 5, Transform::from_translation(q).with_rotation(if i % 2 == 0 { turn_x(90.0) } else { turn_z(90.0) }), brass);
    }
    m
}

/// Yellow, with a hood, no bigger than a tea cosy.
fn raincoat(m: &mut MeshData, p: &Paints, hangs: Vec3) {
    let (yellow, fold) = (p.lit(0xFFD23C), v3(p.lit(0xD99A1E)));
    let k = m.mark();
    m.add_lathe(&[(0.128, -0.33), (0.134, -0.325), (0.118, -0.20), (0.078, -0.075), (0.050, -0.045), (0.060, -0.02), (0.052, 0.035), (0.022, 0.066), (0.0, 0.070)], 16, Transform::IDENTITY, yellow);
    for s in [-1.0f32, 1.0] {
        m.add_tube(&[Vec3::new(s * 0.070, -0.095, 0.0), Vec3::new(s * 0.120, -0.150, 0.0), Vec3::new(s * 0.142, -0.205, 0.0)], &[0.030, 0.036, 0.040], 8, Transform::IDENTITY, yellow);
    }
    m.deform_since(k, |q| hangs + Vec3::new(q.x * (1.0 + 0.10 * (q.z * 40.0).sin() * (-q.y * 3.0).clamp(0.0, 1.0)), q.y, q.z * 0.42 - 0.034));
    m.paint_since(k, |q, n, c| c.lerp(fold, (0.55 - n.z.abs() * 0.5 + 0.35 * ((q.x - hangs.x) * 60.0).sin().max(0.0) * ((hangs.y - q.y) * 4.0).clamp(0.0, 1.0)).clamp(0.0, 1.0) * 0.55));
    for y in [-0.12, -0.19, -0.26] {
        m.add_ellipsoid(Vec3::new(0.013, 0.013, 0.008), 1, at(hangs + Vec3::new(0.0, y, -0.034 - 0.42 * (0.086 - y * 0.13))), p.lit(0x3A4A72));
    }
}

/// The glass, from the hinge: a night sky in it, or somebody at home.
pub fn pane(p: &Paints, warm: bool) -> MeshData {
    let mut m = MeshData::new();
    let round = circle(26, PANE + 0.004, PANE + 0.004);
    for s in [1.0f32, -1.0] {
        let tf = Transform::from_translation(WINDOW + Vec3::Z * s * (THICK * 0.5 + 0.012)).with_rotation(turn_y(if s > 0.0 { 0.0 } else { 180.0 }));
        let k = m.mark();
        // (in a fan of rings, so that it can be brighter in the middle)
        let rings = [0.0f32, 0.45, 0.8, 1.0];
        for w in rings.windows(2) {
            for i in 0..round.len() {
                let (a, b) = (round[i], round[(i + 1) % round.len()]);
                let v = [(a * w[0]).extend(0.0), (a * w[1]).extend(0.0), (b * w[1]).extend(0.0), (b * w[0]).extend(0.0)];
                m.push(&v, &[Vec3::Z; 4], &[0, 1, 2, 0, 2, 3], Transform::IDENTITY, if warm { p.glow(0xFFB648, Glow::Steady) } else { p.lit(0x20345C) });
            }
        }
        if warm {
            let (hot, rim) = (v3(p.glow(0xFFF3C8, Glow::Steady)), v3(p.glow(0xFFA338, Glow::Steady)));
            m.paint_since(k, |q, _, _| hot.lerp(rim, (q.length() / PANE).clamp(0.0, 1.0).powi(2)));
        } else {
            // the sky lies on it, in two strokes
            for (x, w) in [(-0.075, 0.052), (0.005, 0.022)] {
                let o = [Vec2::new(x - w, -0.13), Vec2::new(x + w, -0.13), Vec2::new(x + w + 0.12, 0.15), Vec2::new(x - w + 0.12, 0.15)];
                m.push(&o.map(|q| q.extend(0.003)), &[Vec3::Z; 4], &[0, 1, 2, 0, 2, 3], Transform::IDENTITY, p.lit(0x54749E));
            }
        }
        m.deform_since(k, |q| tf.transform_point(q));
    }
    m
}

/// The turtle's way in, from where it hangs. It swings.
pub fn flap(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    plate(&mut m, FLAP_WIDE - 0.015, FLAP_HIGH - 0.015, 0.045, 0.026, 0.008, Vec3::new(0.0, -FLAP_HIGH * 0.5, 0.0), p.lit(0x9A6B45));
    plate(&mut m, FLAP_WIDE - 0.10, FLAP_HIGH - 0.10, 0.035, 0.034, 0.005, Vec3::new(0.0, -FLAP_HIGH * 0.5, 0.0), p.lit(0xC08A58));
    // where a nose has been pushing at it
    m.add_extrude(&circle(10, 0.055, 0.045), 0.037, 0.0, at(Vec3::new(0.0, -FLAP_HIGH * 0.60, 0.0)), p.lit(0xDDB07C));
    for x in [-0.15, 0.15] {
        m.add_cylinder(0.014, 0.08, 7, put(x, 0.0, 0.0, turn_z(90.0)), p.lit(BRASS));
    }
    m
}

/// What one puts a thumb on. It is lit, faintly, as they are.
pub fn button(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    boss(&mut m, Vec3::ZERO, 1.0, &[(0.056, -0.02), (0.056, 0.018), (0.040, 0.032), (0.0, 0.038)], 14, p.glow(0xFFC46A, Glow::Steady));
    m
}

/// The two bars, from the box they hang under.
pub fn chimes(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    for (x, long) in [(-0.105, 0.62), (0.105, 0.78)] {
        strut(&mut m, Vec3::new(x, 0.02, 0.0), Vec3::new(x, -0.07, 0.0), 0.006, p.lit(0x5C4632));
        m.add_lathe(&[(0.0, -long), (0.036, -long), (0.042, 0.02 - long), (0.042, -0.09), (0.036, -0.07), (0.0, -0.07)], 12, at(Vec3::new(x, 0.0, 0.0)), p.lit(BRASS));
        m.add_lathe(&[(0.043, -0.22), (0.045, -0.215), (0.045, -0.17), (0.043, -0.165)], 12, at(Vec3::new(x, 0.0, 0.0)), p.lit(0xFFE9A8));
    }
    m
}

/// The inside of the shade and the bulb in it, from the shade's mouth.
pub fn bulb(p: &Paints, warm: bool) -> MeshData {
    let mut m = MeshData::new();
    let (dish, hot) = if warm { (0xFFC36B, 0xFFF6DA) } else { (0x9DB6E8, 0xEAF3FF) };
    m.add_lathe(&[(0.0, 0.10), (0.20, 0.085), (0.42, 0.030), (0.50, -0.012)], 22, Transform::IDENTITY, p.glow(dish, Glow::Steady));
    m.add_ball(Vec3::new(0.135, 0.165, 0.135), 14, 9, at(Vec3::NEG_Y * 0.03), p.glow(hot, Glow::Steady));
    m
}

/// What is behind it when it is open: from the front a wall of light, and from the back nothing. It is
/// one metre wide and hangs from the post the door shuts against, to the left ([`light_from`]).
pub fn doorway(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let h = TALL;
    m.add_patch(6, 8, |u, v| Vec3::new(u - 1.0, SILL + v * h, 0.0), Transform::IDENTITY, p.glow(0xFFE2A0, Glow::Steady));
    let (hot, low) = (v3(p.glow(0xFFFBEA, Glow::Steady)), v3(p.glow(0xFFB857, Glow::Steady)));
    m.paint_since(0, |q, _, _| {
        let r = Vec2::new((q.x + 0.5) * 2.0, (q.y - SILL - h * 0.52) / (h * 0.62)).length();
        hot.lerp(low, r.clamp(0.0, 1.0).powi(2))
    });
    m
}

/// Where that wall hangs while the leaf stands at an angle (degrees): from the post to the leaf's own
/// edge as long as it is only ajar, so that what one sees is a door and a gap; and nearer and nearer
/// to the hinge as it is thrown open, until there is nothing in the frame but light.
pub fn light_from(angle: f32) -> Transform {
    let a = angle.to_radians();
    let k = ((angle - super::look::AJAR - 5.0) / 40.0).clamp(0.0, 1.0);
    let on = WIDE * 0.97 * (1.0 - k * k * (3.0 - 2.0 * k));
    let post = Vec3::new(WIDE * 0.5 + 0.004, 0.0, -THICK * 0.5 - 0.02);
    let to = Vec3::new(-WIDE * 0.5 + on * a.cos(), 0.0, post.z - on * a.sin()) - post;
    Transform::from_translation(post).with_rotation(Quat::from_rotation_y(to.z.atan2(-to.x))).with_scale(Vec3::new(to.length().max(0.01), 1.0, 1.0))
}

/// Light in the air, as bright as `much` of the colour at its brightest. (Take a full colour and thin
/// it out, and what is left of a pale one on its way back through the film is a violent one.)
fn air(p: &Paints, hex: u32, much: f32) -> Color {
    p.glow_of(rgb(hex) * much, Glow::Steady).with_alpha(1.0)
}

/// The light that comes out of a gap one metre wide, from the right-hand edge of it (x = 0) to the
/// left: thin sheets of it, each reaching a little further over the ground. `LightMaterial`.
pub fn spill(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let c = air(p, 0xFFC97C, 0.42);
    let n = 5;
    for i in 0..n {
        let t = i as f32 / (n - 1) as f32;
        let (top, out) = (TALL * (0.96 - 0.62 * t), 1.4 + 2.9 * t);
        // (from the gap, down to a line on the ground that is a good deal wider)
        let near = |s: f32| Vec3::new(-0.5 + s * 0.5, SILL + top, 0.02);
        let far = |s: f32| Vec3::new(-0.62 + s * (0.5 + 0.42 * out), 0.03, out);
        let k = m.mark();
        let cols = 4;
        for j in 0..cols {
            let (a, b) = (j as f32 / cols as f32 * 2.0 - 1.0, (j + 1) as f32 / cols as f32 * 2.0 - 1.0);
            let mid = |s: f32| near(s).lerp(far(s), 0.45);
            m.push(&[near(a), mid(a), far(a), near(b), mid(b), far(b)], &[Vec3::Z; 6], &[0, 1, 4, 0, 4, 3, 1, 2, 5, 1, 5, 4], Transform::IDENTITY, c);
        }
        m.fade_since(k, |v| {
            let along = [1.0, 0.42, 0.0][v % 3];
            let (j, right) = (v / 6, v % 6 >= 3);
            let s = ((j + right as usize) as f32 / cols as f32 * 2.0 - 1.0).abs();
            along * (1.0 - s * s) * (1.0 - 0.12 * i as f32)
        });
    }
    m
}

/// The light under the lamp, from the shade's mouth to the ground. `LightMaterial`.
pub fn cone(p: &Paints, warm: bool) -> MeshData {
    let mut m = MeshData::new();
    let c = if warm { air(p, 0xFFD08A, 0.30) } else { air(p, 0xC4D6FF, 0.20) };
    let (round, down) = (18, SHADE.y);
    let rings = [(0.0f32, 1.0f32), (0.10, 0.72), (0.28, 0.40), (0.55, 0.17), (0.80, 0.05), (1.0, 0.0)];
    let on = |t: f32, i: usize| {
        let a = i as f32 / round as f32 * TAU;
        Vec3::new(a.cos(), 0.0, a.sin()) * (0.46 + 2.1 * t) - Vec3::Y * down * t
    };
    let out = |i: usize| {
        let a = i as f32 / round as f32 * TAU;
        Vec3::new(a.cos(), 0.0, a.sin())
    };
    for w in rings.windows(2) {
        for i in 0..round {
            let k = m.mark();
            m.push(&[on(w[1].0, i), on(w[0].0, i), on(w[0].0, i + 1), on(w[1].0, i + 1)], &[out(i), out(i), out(i + 1), out(i + 1)], &[0, 1, 2, 0, 2, 3], Transform::IDENTITY, c);
            m.fade_since(k, |v| w[usize::from(v == 0 || v == 3)].1);
        }
    }
    m
}

/// What one sees of the lamp over the horizon: a disc of its light, turned to the eye, one metre
/// across. `LightMaterial`.
pub fn halo(p: &Paints, warm: bool) -> MeshData {
    let mut m = MeshData::new();
    let c = if warm { air(p, 0xFFC064, 0.62) } else { air(p, 0xA9C6FF, 0.62) };
    let rings = [(0.0f32, 1.0f32), (0.10, 0.62), (0.24, 0.27), (0.48, 0.085), (0.75, 0.02), (1.0, 0.0)];
    let n = 20;
    let on = |r: f32, i: usize| {
        let a = i as f32 / n as f32 * TAU;
        Vec3::new(a.cos(), a.sin(), 0.0) * r * 0.5
    };
    for w in rings.windows(2) {
        for i in 0..n {
            let k = m.mark();
            m.push(&[on(w[0].0, i), on(w[1].0, i), on(w[1].0, i + 1), on(w[0].0, i + 1)], &[Vec3::Z; 4], &[0, 1, 2, 0, 2, 3], Transform::IDENTITY, c);
            m.fade_since(k, |v| w[usize::from(v == 1 || v == 2)].1);
        }
    }
    m
}

/// It as it stands, for the contact sheet: shut and cold, and open and warm.
#[allow(dead_code)]
pub fn sheet(p: &Paints) -> Vec<(&'static str, MeshData)> {
    let whole = |open: f32, warm: bool| {
        let mut m = frame(p);
        let hung = Transform::from_translation(HINGE).with_rotation(turn_y(open));
        m.append(&leaf(p), hung);
        m.append(&pane(p, warm), hung);
        m.append(&flap(p), hung * at(FLAP) * Transform::from_rotation(turn_x(if warm { 14.0 } else { 0.0 })));
        m.append(&button(p), at(BUTTON));
        m.append(&chimes(p), at(CHIMES));
        m.append(&bulb(p, warm), Transform::from_translation(SHADE).with_rotation(lamp_leans()));
        // (no light in it: that has one side, and is not a thing)
        m
    };
    vec![("door", whole(0.0, false)), ("ajar", whole(super::look::AJAR, true)), ("door back", {
        let mut m = MeshData::new();
        m.append(&whole(0.0, false), Transform::from_rotation(turn_y(180.0)));
        m
    })]
}
