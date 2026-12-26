//! THE MAST: what he brought back, one piece on top of the other, each still looking like the world
//! it is from. Whoever wants to know how far he has got looks up. Any of them may be missing (a road
//! can be begun further along, and an old save has gaps in it), and it stands all the same: without
//! the Moon's flagpole they hang on a tent pole.
//!
//! All of them are modelled where they are on it, from the foot of the pole up, the horn's and the
//! dish's front to +Z.

use crate::content::journey::{Mast, Part};
use crate::meshkit::{at, MeshData};
use crate::scenery::kit::*;
use crate::worn::{Parts, Shine};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// From the foot of it to the ball on top.
pub const HIGH: f32 = 4.45;
/// Where the light is, with or without the rest.
pub const LAMP: Vec3 = Vec3::new(0.0, 4.92, 0.0);
/// Where the string of lights is tied on.
pub const HOOK: f32 = 3.98;
/// The mouth of the horn, for whatever comes out of it.
pub const MOUTH: Vec3 = Vec3::new(0.0, 2.36, 0.62);
/// The middle of the pan.
const PAN: Vec3 = Vec3::new(0.0, 4.02, 0.26);

const STONE: u32 = 0xA9A8C8;
const GOLD: u32 = 0xFFC640;
const GOLD_LOW: u32 = 0xC98A24;
const DARK: u32 = 0x3B3648;

/// Which part of the suit came off the same one as this piece of the mast.
pub fn whose(piece: Mast) -> Part {
    crate::content::journey::fights().find(|(_, f)| f.mast == piece).map_or(Part::Feeler, |(_, f)| f.part)
}

/// How a piece looks, if he has it.
pub fn shine(parts: Parts, piece: Mast) -> Option<Shine> {
    parts.shine(whose(piece))
}

/// How many there are.
pub fn count(parts: Parts) -> usize {
    crate::content::journey::fights().filter(|(_, f)| parts.shine(f.part).is_some()).count()
}

/// As it came off its owner it is dull; gold is gold, and the darker of two paints stays what it is.
fn paint(p: &Paints, s: Shine, hex: u32, trim: bool) -> Color {
    match (s, trim) {
        (Shine::Scuffed, _) => {
            let c = v3(p.lit(hex));
            let grey = Vec3::splat(c.dot(Vec3::new(0.3, 0.55, 0.15)));
            let c = c.lerp(grey, 0.34) * 0.80;
            Color::linear_rgb(c.x, c.y, c.z)
        }
        (Shine::Clean, _) => p.lit(hex),
        (Shine::Gold, false) => p.lit(GOLD),
        (Shine::Gold, true) => p.lit(hex),
    }
}

/// Wear and tear on everything since `k`: dents, and the paint gone in patches.
fn knock_about(m: &mut MeshData, k: usize, s: Shine, by: f32) {
    if s != Shine::Scuffed {
        return;
    }
    m.deform_since(k, |q| q + Vec3::new(wobble(q * 5.1), wobble(q.zxy() * 4.7), wobble(q.yzx() * 5.6)) * by);
    m.paint_faces_since(k, |c, _, col| if wobble(c * 9.0 + Vec3::splat(4.0)) > 0.62 { col * 0.66 } else { col });
}

/// What they hang on when there is no flagpole: out of the emergency tent, with three lines to
/// keep it up.
pub fn tent_pole(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let v = Vec3::new;
    for (a, b, r, c) in [(-0.2f32, 1.7f32, 0.040f32, 0xE58A4Eu32), (1.6, 3.1, 0.031, 0xD6D7E2), (3.0, HIGH, 0.023, 0xE58A4E)] {
        strut(&mut m, v(0.0, a, 0.0), v(0.0, b, 0.0), r, p.lit(c));
    }
    m.add_ball(v(0.04, 0.05, 0.04), 8, 6, at(v(0.0, HIGH, 0.0)), p.lit(DARK));
    for i in 0..3 {
        let a = i as f32 / 3.0 * TAU + 0.5;
        let foot = v(a.cos() * 1.05, 0.03, a.sin() * 1.05);
        strut(&mut m, v(0.0, 3.02, 0.0), foot, 0.007, p.lit(0xF7ECD2));
        strut(&mut m, foot - v(a.cos() * 0.03, 0.10, a.sin() * 0.03), foot + v(a.cos() * 0.03, 0.07, a.sin() * 0.03), 0.016, p.lit(0xF3CC5E));
    }
    m
}

/// THE MOON: a flagpole, the flag still on it (that is [`flag`]).
pub fn pole(p: &Paints, s: Shine) -> MeshData {
    let mut m = MeshData::new();
    let v = Vec3::new;
    let k = m.mark();
    m.add_tube(&[v(0.0, -0.3, 0.0), v(0.0, 2.2, 0.0), v(0.0, HIGH, 0.0)], &[0.062, 0.052, 0.044], 12, Transform::IDENTITY, paint(p, s, 0xDADCE8, false));
    knock_about(&mut m, k, s, 0.012);
    m.add_sphere(0.095, 2, at(v(0.0, HIGH + 0.05, 0.0)), paint(p, s, 0xEFC04A, false));
    for y in [0.42f32, 2.72, 3.62] {
        m.add_lathe(&[(0.05, -0.03), (0.072, -0.025), (0.072, 0.025), (0.05, 0.03)], 12, at(v(0.0, y, 0.0)), paint(p, s, 0x7E82A4, true));
    }
    for (i, (x, z, r)) in [(0.24, 0.11, 0.25), (-0.21, 0.18, 0.28), (0.02, -0.26, 0.26), (0.07, 0.32, 0.17), (-0.30, -0.12, 0.17)].into_iter().enumerate() {
        stone(&mut m, Vec3::new(r, r * 0.75, r), 7, 0.7, 40 + i as u32, at(v(x, r * 0.35, z)), p.rock(STONE));
    }
    m
}

/// It hangs from +X and turns about the pole. Nobody's country: a turtle on mint.
pub fn flag(p: &Paints, s: Shine) -> MeshData {
    let mut m = MeshData::new();
    let (w, h, low) = (1.28f32, 0.82f32, 2.74f32);
    let fly = move |x: f32, y: f32| {
        let sag = -0.09 * x * x - 0.10 * ((x - 0.8) / 0.48).clamp(0.0, 1.0).powi(2) * (1.0 - y / h);
        Vec3::new(0.05 + x, low + y + sag, 0.085 * (x * 6.6 + 0.4).sin() * (0.35 + 0.65 * x / w) + 0.03 * (y * 6.0).sin())
    };
    let k = m.mark();
    m.add_sheet((20, 8), Transform::IDENTITY, paint(p, s, 0x8FE0C4, true), paint(p, s, 0x79CBB2, true), |u, t| {
        // (a corner of it has gone, where it was dragged)
        let torn = if s == Shine::Scuffed { 0.22 * ((u - 0.72) / 0.28).max(0.0) * (1.0 - t * 2.4).max(0.0) } else { 0.0 };
        fly((u - torn * 0.6) * w, (t + torn * 0.55) * h)
    });
    let trim = v3(paint(p, s, 0xF4F2E8, false));
    m.paint_faces_since(k, |c, _, col| if c.x < 0.20 || (s != Shine::Scuffed && c.x > w - 0.02) { trim } else { col });
    for side in [1.0, -1.0] {
        let k = m.mark();
        turtle_badge(&mut m, 0.29, Transform::IDENTITY, p.lit(0x3E9A54), p.lit(0x5CB862), p.lit(0x1F5236));
        m.deform_since(k, |c| fly(0.72 + c.x * side, 0.38 + c.y) + Vec3::Z * (0.022 + c.z.max(0.0) * 0.5) * side);
    }
    if s == Shine::Scuffed {
        // mended with what there was
        for (x, y, c) in [(0.34f32, 0.62f32, 0xF0705Cu32), (1.05, 0.55, 0xF7ECD2)] {
            for side in [1.0f32, -1.0] {
                let k = m.mark();
                m.add_extrude(&card(0.17, 0.13, 0.03), 0.008, 0.0, put(0.0, 0.0, 0.0, turn_z(14.0)), p.lit(c));
                m.deform_since(k, |c| fly(x + c.x, y + c.y) + Vec3::Z * (0.018 + c.z * 0.5) * side);
            }
        }
    }
    cable(&mut m, &(0..=5).map(|i| fly(i as f32 / 5.0 * w, h) + Vec3::Y * 0.012).collect::<Vec<_>>(), 0.013, p.lit(0xD6D7E2));
    m
}

/// MARS: one pan of the Judge's scales, on its side, listening. Its three chains still hold it.
pub fn dish(p: &Paints, s: Shine) -> MeshData {
    let mut m = MeshData::new();
    let v = Vec3::new;
    let (brass, low, dark) = (paint(p, s, 0xE0A54B, false), paint(p, s, if s == Shine::Gold { GOLD_LOW } else { 0x9A6630 }, true), paint(p, s, 0x7A4A34, true));
    let q = turn_x(90.0 - 9.0);
    let k = m.mark();
    // (the pan opens along its own +Y)
    m.add_lathe(&[(0.0, 0.0), (0.20, 0.012), (0.42, 0.070), (0.57, 0.165), (0.63, 0.265), (0.655, 0.275)], 30, Transform::IDENTITY, low);
    m.add_lathe(&[(0.655, 0.285), (0.615, 0.280), (0.555, 0.185), (0.41, 0.092), (0.20, 0.035), (0.0, 0.022)], 30, Transform::IDENTITY, brass);
    knock_about(&mut m, k, s, 0.016);
    // rings struck into it, as into anything that is to look like justice
    for r in [0.22f32, 0.40] {
        let y = if r < 0.3 { 0.040 } else { 0.090 };
        m.add_torus(r, 0.010, 30, 5, at(Vec3::Y * y), low);
    }
    m.add_ball(v(0.055, 0.030, 0.055), 10, 6, at(Vec3::Y * 0.030), dark);
    // three chains to a ring in front of it
    let hold = v(0.0, 0.86, 0.0);
    for i in 0..3 {
        let a = i as f32 / 3.0 * TAU + 0.52;
        let rim = v(a.cos() * 0.625, 0.285, a.sin() * 0.625);
        let n = 9;
        let along = (hold - rim).normalize();
        for l in 0..n {
            let c = rim.lerp(hold, (l as f32 + 0.5) / n as f32);
            let turn = Quat::from_rotation_arc(Vec3::X, along) * turn_x(if l % 2 == 0 { 0.0 } else { 90.0 });
            m.add_torus(0.036, 0.0095, 8, 4, Transform::from_translation(c).with_rotation(turn).with_scale(v(1.45, 1.0, 1.0)), brass);
        }
    }
    m.add_torus(0.050, 0.013, 12, 5, Transform::from_translation(hold).with_rotation(turn_x(90.0)), low);
    // (what it hears, it hears with this)
    m.add_lathe(&[(0.0, -0.10), (0.030, -0.095), (0.038, -0.04), (0.016, 0.0), (0.0, 0.0)], 10, at(hold - Vec3::Y * 0.02), p.lit(DARK));
    m.add_ball(Vec3::splat(0.020), 7, 5, at(hold - Vec3::Y * 0.135), p.glow(0xFF8A5A, Glow::Breathe));
    m.deform_since(k, |c| q * c + PAN);
    // a clamp round the pole
    m.add_lathe(&[(0.050, -0.07), (0.080, -0.065), (0.080, 0.065), (0.050, 0.07)], 12, at(v(0.0, PAN.y, 0.0)), dark);
    strut(&mut m, v(0.0, PAN.y, 0.05), PAN - Vec3::Z * 0.01, 0.040, dark);
    m
}

/// PEBBLE: a spring that went down one stair too many. It is on for good.
pub fn coil(p: &Paints, s: Shine) -> MeshData {
    let mut m = MeshData::new();
    let turns = 8.5;
    let n = 150;
    let (y0, y1) = (0.62f32, 1.98f32);
    let bent = if s == Shine::Scuffed { 0.055 } else { 0.018 };
    let path: Vec<Vec3> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let a = t * turns * TAU;
            // it bunches up at the foot, as they do, and one end has had enough
            let y = y0 + (y1 - y0) * (0.30 * t + 0.70 * t.powf(1.5));
            let loose = ((t - 0.955) / 0.045).max(0.0);
            let r = 0.175 + bent * (t * 21.0).sin() + 0.13 * loose;
            Vec3::new(a.cos() * r + bent * (y * 7.0).sin(), y + 0.05 * loose, a.sin() * r)
        })
        .collect();
    let k = m.mark();
    m.add_tube(&path, &vec![0.0235; path.len()], 7, Transform::IDENTITY, paint(p, s, 0xF58FB4, false));
    let tones = [0xF58FB4u32, 0xFFB36B, 0xF6DE6A, 0x8FE0C4, 0x86B8F2].map(|h| v3(paint(p, s, h, false)));
    if s != Shine::Gold {
        m.paint_since(k, |q, _, _| {
            let t = ((q.y - y0) / (y1 - y0)).clamp(0.0, 0.999) * 4.0;
            tones[t as usize].lerp(tones[(t as usize + 1).min(4)], t.fract())
        });
    } else {
        // (gold, and every other time round a stripe of what it was)
        m.paint_since(k, |q, _, c| if ((q.y * 11.0).floor() as i32).rem_euclid(3) == 0 { v3(p.lit(0xFFF1C8)) } else { c });
    }
    m
}

/// BRRRR-9: the rink's loudspeaker. There is still frost on it.
pub fn horn(p: &Paints, s: Shine) -> MeshData {
    let mut m = MeshData::new();
    let v = Vec3::new;
    let (blue, white, dark) = (paint(p, s, 0x7FB4E4, false), paint(p, s, 0xF4F8FF, true), paint(p, s, 0x3A4A78, true));
    let k = m.mark();
    // along +Z, its small end at the pole
    let tf = Transform::from_translation(v(0.0, MOUTH.y, 0.10)).with_rotation(turn_x(90.0 - 7.0));
    m.add_lathe(&[(0.0, -0.10), (0.115, -0.10), (0.125, -0.06), (0.125, 0.06), (0.075, 0.09), (0.080, 0.20), (0.115, 0.30), (0.185, 0.40), (0.300, 0.49), (0.340, 0.52)], 26, tf, blue);
    m.add_lathe(&[(0.340, 0.52), (0.352, 0.535), (0.335, 0.548), (0.290, 0.505), (0.170, 0.415), (0.095, 0.30), (0.0, 0.26)], 26, tf, dark);
    m.add_lathe(&[(0.0, 0.26), (0.055, 0.30), (0.068, 0.40), (0.040, 0.465), (0.0, 0.475)], 16, tf, white);
    knock_about(&mut m, k, s, 0.014);
    m.add_torus(0.345, 0.018, 28, 6, tf * at(Vec3::Y * 0.533), paint(p, s, 0xE8505B, true));
    // the bracket
    m.add_lathe(&[(0.050, -0.06), (0.078, -0.055), (0.078, 0.055), (0.050, 0.06)], 12, at(v(0.0, MOUTH.y - 0.01, 0.0)), dark);
    for x in [-1.0f32, 1.0] {
        cable(&mut m, &[v(0.0, MOUTH.y - 0.20, 0.02), v(0.16 * x, MOUTH.y - 0.17, 0.14), v(0.15 * x, MOUTH.y + 0.02, 0.24)], 0.014, dark);
    }
    // frost where nobody has breathed on it, and three icicles off the lip
    let snow = p.lit(0xF6FBFF);
    let up = tf.rotation * Vec3::Y;
    for (t, r, wide) in [(0.02f32, 0.125f32, 0.085f32), (0.34, 0.15, 0.10), (0.49, 0.30, 0.13)] {
        let c = tf.translation + up * t + v(0.0, 1.0, 0.0) * r * 0.97;
        m.add_ball(v(wide, 0.030, 0.075), 10, 6, Transform::from_translation(c).with_rotation(turn_x(if t > 0.3 { -34.0 } else { 0.0 })), snow);
    }
    for (x, l) in [(-0.13f32, 0.14f32), (0.02, 0.21), (0.15, 0.11)] {
        let y = -(0.345f32.powi(2) - x * x).sqrt();
        let c = tf.translation + up * 0.533 + v(x, y, 0.0);
        m.add_tube(&[c + Vec3::Y * 0.015, c - Vec3::Y * l * 0.5, c - Vec3::Y * l], &[0.021, 0.014, 0.0], 6, Transform::IDENTITY, p.lit(0xC9E9FF));
    }
    m
}

/// THE DARK MOON: the lamp off the Cosmonaut's shoulder, where it can see him coming. Its light is
/// [`light`].
pub fn lamp(p: &Paints, s: Shine) -> MeshData {
    let mut m = MeshData::new();
    let v = Vec3::new;
    let (can, dark) = (paint(p, s, 0xE9E6DA, false), paint(p, s, 0x35405E, true));
    let c = LAMP;
    // a neck that hooks over the ball
    cable(&mut m, &[v(0.0, HIGH - 0.35, -0.05), v(0.0, HIGH, -0.13), v(0.0, c.y - 0.24, -0.05), v(0.0, c.y - 0.17, 0.0)], 0.027, dark);
    m.add_lathe(&[(0.050, -0.04), (0.072, -0.035), (0.072, 0.035), (0.050, 0.04)], 10, at(v(0.0, HIGH - 0.33, 0.0)), dark);
    let k = m.mark();
    m.add_lathe(&[(0.0, -0.185), (0.085, -0.180), (0.165, -0.135), (0.180, -0.095), (0.0, -0.090)], 18, at(c), can);
    m.add_lathe(&[(0.0, 0.110), (0.195, 0.115), (0.175, 0.150), (0.090, 0.215), (0.030, 0.235), (0.0, 0.29)], 18, at(c), can);
    knock_about(&mut m, k, s, 0.008);
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU;
        let o = |r: f32, y: f32| c + v(a.cos() * r, y, a.sin() * r);
        cable(&mut m, &[o(0.165, -0.10), o(0.196, 0.0), o(0.170, 0.12)], 0.009, dark);
    }
    if s == Shine::Scuffed {
        m.add_lathe(&[(0.176, -0.135), (0.186, -0.13), (0.186, -0.10), (0.176, -0.095)], 14, at(c), p.lit(0x9AA0B0));
    }
    m
}
pub fn light(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    m.add_ball(Vec3::new(0.148, 0.112, 0.148), 18, 10, at(LAMP + Vec3::Y * 0.008), p.glow(0xFFE9B4, Glow::Steady));
    m
}

/// A piece of it, by itself: the mesh, and the height it is held at. (What is knocked wobbles about
/// where it is held.)
pub struct Piece {
    pub mesh: MeshData,
    pub held: f32,
    /// Its paint gives light of its own, or takes it.
    pub flag: bool,
}

pub fn pieces(p: &Paints, parts: Parts) -> Vec<Piece> {
    let one = |mesh: MeshData, held: f32| Piece { mesh, held, flag: false };
    let has = |m: Mast| shine(parts, m);
    let mut all = Vec::new();
    match has(Mast::Pole) {
        Some(s) => {
            all.push(one(pole(p, s), 0.0));
            all.push(Piece { flag: true, ..one(flag(p, s), 0.0) });
        }
        // (nothing to hold, no pole)
        None if count(parts) > 0 => all.push(one(tent_pole(p), 0.0)),
        None => {}
    }
    all.extend(has(Mast::Dish).map(|s| one(dish(p, s), PAN.y)));
    all.extend(has(Mast::Coil).map(|s| one(coil(p, s), 0.62)));
    all.extend(has(Mast::Horn).map(|s| one(horn(p, s), MOUTH.y)));
    if let Some(s) = has(Mast::Lamp) {
        all.push(one(lamp(p, s), HIGH));
        all.push(one(light(p), HIGH));
    }
    all
}

/// How far a thing that was hit `since` seconds ago is over, radians.
pub fn rings(since: f32, nth: usize) -> f32 {
    if since > 2.6 {
        return 0.0;
    }
    let own = 13.0 + 3.1 * nth as f32;
    0.075 * (-since * 1.9).exp() * (since * own).sin() * (1.0 - (since / 2.6)) * if nth % 2 == 0 { 1.0 } else { -1.0 } * (PI * 0.5).sin()
}

pub fn self_check() -> Result<(), String> {
    use crate::content::journey::fights;
    // every one of them by itself, all of them, none of them: it stands, and nothing sticks in the ground
    let p = crate::scenery::paints(crate::content::planets::PlanetKind::Camp);
    let mut sets = vec![Parts::default()];
    for (_, f) in fights() {
        for s in [Shine::Scuffed, Shine::Clean, Shine::Gold] {
            sets.push(Parts::default().with(f.part, s));
        }
    }
    sets.push(fights().fold(Parts::default(), |a, (_, f)| a.with(f.part, Shine::Gold)));
    for parts in sets {
        let (n, all) = (count(parts), pieces(&p, parts));
        if (n == 0) != all.is_empty() {
            return Err(format!("the mast: {n} pieces make {} meshes", all.len()));
        }
        for q in all.iter().flat_map(|a| a.mesh.points()) {
            if !q.is_finite() || q.y > 5.6 || q.length() > 7.0 {
                return Err(format!("the mast: something of it is at {q:.2?}"));
            }
        }
    }
    let mut met: Vec<_> = fights().map(|(_, f)| f.mast).collect();
    met.dedup();
    if met.len() != 5 {
        return Err(format!("the mast has {} different pieces, and it wants five", met.len()));
    }
    Ok(())
}
