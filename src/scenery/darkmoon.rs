//! The Dark Moon's furniture. Things grow here, and lean, and wait. The joke is still in it,
//! but it is being told by somebody else.

use super::kit::*;
use crate::meshkit::{at, MeshData};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const BASALT: u32 = 0x4B3F69;
const BASALT_DEEP: u32 = 0x2F2647;
const BASALT_PALE: u32 = 0x7F70A8;
const GRAVE: u32 = 0x9088B4;
const GRAVE_DEEP: u32 = 0x5E5684;
const STEM: u32 = 0xA994CC;
const STEM_DEEP: u32 = 0x5B4A80;
const CAP: u32 = 0xC22A8E;
const CAP_DEEP: u32 = 0x7A1C68;
const SPOT: u32 = 0xEBB4E0;
const ROOT: u32 = 0x5D4A72;
const ROOT_DEEP: u32 = 0x332747;
const NAIL: u32 = 0xB9A9D0;
const WOOD: u32 = 0x6A5468;
const IRON: u32 = 0x453C5C;
/// Lamplight: the one kind thing out here.
const LAMP: u32 = 0xFFD98C;

/// Standing at `foot`, its top a metre up gone `way`.
fn at_leaning(foot: Vec3, way: Vec3) -> Transform {
    Transform::from_translation(foot).with_rotation(Quat::from_rotation_arc(Vec3::Y, (Vec3::Y + way).normalize()))
}

/// What a fungus of this height is like: how far it bows and which way round, how wide its skirt
/// is (in girths), and its hat.
fn habit(h: f32, seed: u32, d: &mut Dice) -> [f32; 4] {
    [d.range(0.06, 0.16) * h, d.range(0.0, TAU), d.range(1.5, 1.9), h * [0.36, 0.30, 0.42][seed as usize % 3] * d.range(0.88, 1.12)]
}

/// Where its hat is over the ground (from its foot, in its own frame), and how wide: the light
/// from under it falls there.
pub fn fungus_hat(h: f32, seed: u32) -> (Vec3, f32) {
    let [bow, turn, _, r] = habit(h, seed, &mut Dice::new(seed));
    (Vec3::new(turn.cos(), 0.0, turn.sin()) * bow * ((PI * 0.8).sin() + 0.5), r)
}

/// A fungus the size of a house: `h` to the top of the cap. One leg to walk round, a roof to
/// run under, and light in its gills.
pub fn fungus(p: &Paints, h: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let kind = seed % 3;
    let [bow, turn, skirt, r] = habit(h, seed, &mut d);
    let lean = Vec3::new(turn.cos(), 0.0, turn.sin());
    let girth = 0.24 + h * 0.052;
    // a big one's hat is ten metres across, and everybody stands under it; a small one's, nobody
    let fine = |n: usize| if h > 5.0 { n * 4 / 3 } else { n * 2 / 3 };
    // the stem: swollen at the root, waisted, bent under its own hat
    let n = 9;
    let spine = |t: f32| lean * (bow * (t * PI * 0.8).sin() + bow * 0.5 * t * t) + Vec3::Y * (h * 0.80 * t - 0.4 * (1.0 - t));
    let path: Vec<Vec3> = (0..=n).map(|i| spine(i as f32 / n as f32)).collect();
    let radii: Vec<f32> = (0..=n).map(|i| i as f32 / n as f32).map(|t| girth * (0.62 + 1.15 * (1.0 - t).powi(4) + 0.18 * t * t)).collect();
    let k = m.mark();
    m.add_tube(&path, &radii, fine(12), Transform::IDENTITY, p.lit(STEM));
    let (stem, deep) = (v3(p.lit(STEM)), v3(p.lit(STEM_DEEP)));
    m.paint_since(k, |q, _, _| deep.lerp(stem, (q.y / (h * 0.45)).clamp(0.0, 1.0)));
    let top = spine(1.0);
    let tilt = Quat::from_rotation_arc(Vec3::Y, (spine(1.0) - spine(0.93)).normalize().lerp(Vec3::Y, 0.35).normalize());
    // a torn skirt round its neck
    let s = spine(0.80);
    let sk = girth * skirt;
    m.add_sheet((fine(24), 2), Transform::from_translation(s).with_rotation(tilt), p.lit(0xC9B7E2), p.lit(STEM_DEEP), |u, v| {
        let a = -u * TAU;
        let r = girth * 0.62 + (sk - girth * 0.62) * v * (1.0 + 0.10 * (a * 5.0).sin());
        Vec3::new(a.cos() * r, 0.10 * h * 0.12 - v * v * (0.26 + 0.12 * (a * 7.0 + 1.0).sin()) * girth * 1.7, a.sin() * r)
    });
    // the cap
    let (hi, lip) = match kind {
        0 => (r * 0.72, r * 0.10), // a dome
        1 => (r * 1.05, r * 0.26), // a bell
        _ => (r * 0.34, -r * 0.10), // a plate, turned up at the rim
    };
    let cap = Transform::from_translation(top).with_rotation(tilt);
    let roof = |q: f32| hi * (1.0 - q.powf(if kind == 1 { 1.7 } else { 2.5 })).max(0.0) - lip * q.powi(3);
    let waver = |a: f32| 1.0 + 0.045 * (a * 3.0 + seed as f32).sin() + 0.03 * (a * 7.0 + 1.0).sin();
    let k = m.mark();
    let mut prof: Vec<(f32, f32)> = [1.0, 0.92, 0.80, 0.64, 0.44, 0.22, 0.0].map(|q: f32| (r * q, roof(q))).to_vec();
    // rolled under at the rim, or its edge is a knife
    prof.insert(0, (r * 0.93, roof(1.0) - r * 0.085));
    prof.insert(1, (r * 1.0, roof(1.0) - r * 0.050));
    m.add_lathe(&prof, fine(28), Transform::IDENTITY, p.lit(CAP));
    let (c0, c1) = (v3(p.lit(CAP)), v3(p.lit(CAP_DEEP)));
    m.paint_since(k, |q, _, _| {
        let t = ((q.x * q.x + q.z * q.z).sqrt() / r).clamp(0.0, 1.0);
        c0.lerp(c1, t.powi(3) * 0.85)
    });
    // spots, thickest near the crown
    for i in 0..9 {
        let a = i as f32 * 2.4 + d.range(-0.4, 0.4);
        let q = (0.22 + 0.72 * (i as f32 / 9.0)).sqrt() * d.range(0.88, 1.0);
        let e = 0.02;
        let n = Vec2::new((roof(q - e) - roof(q + e)) / (2.0 * e * r), 1.0).normalize();
        let out = Vec3::new(a.cos() * n.x, n.y, a.sin() * n.x);
        let s = r * d.range(0.07, 0.17) * (1.15 - 0.5 * q);
        m.add_lathe(&[(s, -0.12 * s), (s * 0.80, 0.18 * s), (0.0, 0.34 * s)], fine(11), Transform::from_xyz(a.cos() * r * q, roof(q), a.sin() * r * q).with_rotation(Quat::from_rotation_arc(Vec3::Y, out)), p.lit(SPOT));
    }
    // the gills underneath, every other one alight: the lamps of this place, for those below
    let g = m.mark();
    // (they run down on to the stem, and out to where the rim is rolled under)
    let hollow = |q: f32| roof(1.0) - r * 0.085 + r * 0.30 * (1.0 - (q / 0.935).powi(2));
    let drop = (hollow(0.14) + r * 0.06).max(0.0);
    let under = |q: f32| hollow(q) - drop * ((0.42 - q) / 0.28).clamp(0.0, 1.0).powi(2);
    let gills = fine(42);
    let gill = |u: f32, v: f32| {
        let a = -u * TAU;
        let q = 0.14 + 0.805 * v;
        Vec3::new(a.cos() * r * q, under(q), a.sin() * r * q)
    };
    m.add_patch(gills, if h > 5.0 { 4 } else { 2 }, gill, Transform::IDENTITY, p.glow(0xFF7CCB, Glow::Breathe));
    let dim = v3(p.glow(0x8E1C74, Glow::Breathe));
    m.paint_faces_since(g, |c, _, col| {
        let a = c.z.atan2(c.x) / TAU * gills as f32 * 0.5;
        if (a.rem_euclid(1.0)) < 0.5 { col } else { dim }
    });
    m.deform_since(k, |q| {
        let w = waver(q.z.atan2(q.x));
        cap.transform_point(Vec3::new(q.x * w, q.y, q.z * w))
    });
    // young ones at its foot
    for i in 0..2 + seed % 2 {
        let a = turn + 1.5 + i as f32 * 1.9 + d.range(-0.4, 0.4);
        let s = d.range(0.45, 0.95);
        let at = Vec3::new(a.cos(), 0.0, a.sin()) * (girth * 1.7 + s * 0.35);
        m.add_lathe(&[(s * 0.17, -0.1), (s * 0.10, s * 0.5), (s * 0.11, s * 0.95)], 7, at_leaning(at, lean * 0.06), p.lit(STEM));
        m.add_lathe(&[(0.0, 0.0), (s * 0.42, 0.0), (s * 0.43, s * 0.08), (s * 0.30, s * 0.27), (0.0, s * 0.36)], 12, Transform::from_translation(at + Vec3::Y * s * 0.92 + lean * 0.06), p.lit(CAP));
    }
    ground_shade(&mut m, 0, 1.0, 0.5);
    m
}

/// The cap that goes off. Squat, bloated, the colour of something you should not touch, with
/// the danger showing through the skin: no other fungus here is round, pale or orange.
pub fn spore_cap(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let id = Transform::IDENTITY;
    m.add_lathe(&[(0.0, -0.1), (0.40, -0.1), (0.36, 0.08), (0.24, 0.24), (0.27, 0.42), (0.0, 0.5)], 14, id, p.lit(0x8C84A6));
    let k = m.mark();
    m.add_pillow(Vec3::new(0.62, 0.50, 0.62), 2.3, 7, at(Vec3::Y * 0.84), p.lit(0xDDD6C4));
    let lumpy = |q: Vec3| {
        let a = q.z.atan2(q.x);
        let y = q.y - 0.84;
        Vec3::new(q.x * (1.0 + 0.05 * (a * 5.0).sin()), q.y - 0.10 * (1.0 - (q.x * q.x + q.z * q.z) / 0.05).max(0.0) * if y > 0.0 { 1.0 } else { 0.0 }, q.z * (1.0 + 0.05 * (a * 5.0).sin()))
    };
    m.deform_since(k, lumpy);
    let shade = v3(p.lit(0x9A86A8));
    m.paint_since(k, |q, _, c| shade.lerp(c, ((q.y - 0.45) / 0.45).clamp(0.0, 1.0)));
    // blisters, lit from inside
    for i in 0..11 {
        let y = 0.94 - 1.45 * (i as f32 + 0.5) / 11.0;
        let a = i as f32 * 2.399;
        let r = (1.0 - y * y).max(0.0).sqrt();
        let (c, n) = on_squircle(Vec3::new(0.62, 0.50, 0.62), 2.3, Vec3::new(r * a.cos(), y, r * a.sin()));
        let s = 0.13 + 0.045 * (i as f32 * 1.9).sin();
        let tf = Transform::from_translation(lumpy(c + Vec3::Y * 0.84)).with_rotation(Quat::from_rotation_arc(Vec3::Y, n));
        m.add_lathe(&[(s * 1.02, 0.0), (s * 0.78, s * 0.42), (0.0, s * 0.62)], 11, tf, p.glow(0xFF7A2E, Glow::Breathe));
        m.add_lathe(&[(s * 1.42, -s * 0.55), (s * 1.24, s * 0.20), (s * 0.92, s * 0.20)], 11, tf, p.lit(0xB9A08E));
    }
    // the puckered mouth it will do it through
    m.add_torus(0.15, 0.065, 11, 5, at(Vec3::Y * 1.27), p.lit(0xB9A08E));
    m.add_lathe(&[(0.14, 0.0), (0.0, 0.02)], 10, at(Vec3::Y * 1.29), p.glow(0xFFB45A, Glow::Breathe));
    ground_shade(&mut m, 0, 0.3, 0.4);
    m
}

/// What the cap leaves hanging, one unit across from its middle: a low wall of puffs you can
/// see over and into, because somebody may be standing in it. All of it in `danger`, whatever
/// colour that is to whoever is looking.
pub fn spore_cloud(p: &Paints, danger: Color) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(41);
    // three sizes heaped up the way a comic draws smoke: each heap one flat colour, warmer and
    // smaller the higher it goes, with only a crescent of the next colour down for a belly
    let (night, fire) = (Color::srgb_u8(26, 16, 36), Color::srgb_u8(255, 226, 160));
    let tones = [(night, 0.62), (night, 0.32), (fire, 0.16), (fire, 0.50)].map(|(to, by)| v3(danger.mix(&to, by)));
    for (n, out, low, high, small, big, tone) in [(18, 0.80, 0.02, 0.07, 0.15f32, 0.21f32, 1), (16, 0.77, 0.12, 0.20, 0.09, 0.15, 2), (10, 0.76, 0.23, 0.29, 0.05, 0.085, 3), (5, 0.36, 0.0, 0.03, 0.06, 0.11, 2)] {
        for i in 0..n {
            let a = (i as f32 + d.range(-0.25, 0.25)) / n as f32 * TAU + tone as f32;
            let (r, s) = (out + d.range(-0.07, 0.07), d.range(small, big));
            let up = Quat::from_rotation_arc(Vec3::Y, Vec3::new(d.range(-0.2, 0.6), 0.9, d.range(-0.2, 0.6)).normalize());
            let tf = put(a.cos() * r, d.range(low, high), a.sin() * r, up);
            for (c, bands) in [(tones[tone - 1], [160.0f32, 140.0, 118.0]), (tones[tone], [118.0, 88.0, 58.0]), (tones[tone], [58.0, 28.0, 0.0])] {
                m.add_lathe(&bands.map(|b| (b.to_radians().sin() * s, b.to_radians().cos() * s)), 12, tf, p.glow_of(c, Glow::Steady));
            }
        }
    }
    // and the spores themselves, going up
    for i in 0..18 {
        let (a, r) = (i as f32 * 2.399, 0.85 * ((i as f32 + 0.5) / 18.0).sqrt());
        m.add_sphere(d.range(0.009, 0.017), 1, at(Vec3::new(a.cos() * r, d.range(0.26, 0.52), a.sin() * r)), p.glow(0xFFD79A, Glow::Flicker));
    }
    m
}

/// Which way is up to the face of `crawl`, which lies back in the ground looking at you.
pub const CRAWL_UP: Vec3 = Vec3::new(0.0, 0.66, 0.7512);

/// The Static, where it is massing under the crust: a face, in what lines of a picture still get
/// through, about a metre either way and looking along +Z. It is drawn through the ground, in
/// light alone, so what is not there is the only dark it has: the eyes are where lines are missing.
pub fn crawl() -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(7);
    let half = [0.52f32, 0.80, 0.95, 1.0, 1.0, 0.96, 0.84, 0.70, 0.62, 0.44];
    let holes: [&[(f32, f32)]; 10] = [
        &[],
        &[(-0.62, -0.30)],
        &[(-0.78, -0.16), (0.30, 0.66)],
        &[(-0.84, -0.12), (0.18, 0.78)],
        &[(-0.80, -0.14), (0.16, 0.78)],
        &[(-0.64, -0.26), (0.24, 0.68)],
        &[(-0.07, 0.06)],
        &[(-0.60, -0.38), (0.40, 0.62)],
        &[(-0.54, -0.20), (-0.10, 0.14), (0.24, 0.54)],
        &[(-0.26, 0.20)],
    ];
    for (row, (h, gone)) in half.iter().zip(holes).enumerate() {
        let y = 1.08 - 0.24 * row as f32;
        // no two lines quite line up, and one has slipped altogether
        let slip = if row == 6 { 0.24 } else { d.range(-0.05, 0.05) };
        let mut from = -h;
        for (a, b) in gone.iter().copied().chain([(*h, *h)]) {
            if a - from > 0.03 {
                m.add_box(Vec3::new(a - from, 0.15, 0.05), at(Vec3::new((a + from) * 0.5 + slip, y, 0.0)), Color::WHITE);
            }
            from = b;
        }
    }
    // something in each eye, and that comes through loud and clear
    for (x, y, s) in [(-0.46, 0.26, 0.22), (0.47, 0.20, 0.15)] {
        m.add_box(Vec3::new(s, s, 0.05), at(Vec3::new(x, y, 0.06)), Color::linear_rgb(4.0, 7.0, 4.0));
    }
    // the bits that have come away
    for _ in 0..11 {
        let a = d.range(0.0, TAU);
        let r = d.range(1.12, 1.6);
        m.add_box(Vec3::new(d.range(0.07, 0.26), 0.07, 0.04), at(Vec3::new(a.cos() * r, a.sin() * r * 1.1, d.range(-0.1, 0.3))), Color::WHITE);
    }
    // and the thread it is coming up on, tall enough to be seen from the far side
    m.add_cylinder(0.05, 6.0, 6, Transform::from_translation(CRAWL_UP * 3.6).with_rotation(Quat::from_rotation_arc(Vec3::Y, CRAWL_UP)), Color::WHITE);
    m
}

/// One grave: a stone that has settled badly over a heap. `style` picks the stone. The helmet
/// goes on it afterwards, at `helmet_rest`.
pub fn grave(p: &Paints, style: u32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let (c, deep) = (p.lit(GRAVE), p.lit(GRAVE_DEEP));
    let lean = turn_z(d.range(-13.0, 13.0)) * turn_x(d.range(-12.0, 5.0));
    let k = m.mark();
    let (w, h) = (1.05, 1.55);
    match style % 4 {
        0 => {
            // round-shouldered
            let mut o = vec![Vec2::new(-w * 0.5, 0.0), Vec2::new(w * 0.5, 0.0)];
            o.extend((0..=8).map(|i| i as f32 / 8.0 * PI).map(|a| Vec2::new(a.cos() * w * 0.5, h - w * 0.5 + a.sin() * w * 0.5)));
            m.add_extrude(&o, 0.30, 0.06, Transform::IDENTITY, c);
        }
        1 => {
            // a rocket, for somebody who loved the job
            let o = [(-0.62, 0.0), (0.62, 0.0), (0.42, 0.42), (0.36, 0.60), (0.36, 1.10), (0.24, 1.52), (0.0, 1.85), (-0.24, 1.52), (-0.36, 1.10), (-0.36, 0.60), (-0.42, 0.42)].map(|(x, y)| Vec2::new(x, y));
            m.add_extrude(&o, 0.32, 0.06, Transform::IDENTITY, c);
            m.add_torus(0.15, 0.04, 14, 5, put(0.0, 1.12, 0.17, turn_x(90.0)), deep);
        }
        2 => {
            // a slab with its corner gone
            let o = [(-0.55, 0.0), (0.55, 0.0), (0.55, 0.95), (0.36, 1.10), (0.20, 1.45), (-0.55, 1.50)].map(|(x, y)| Vec2::new(x, y));
            m.add_extrude(&o, 0.30, 0.06, Transform::IDENTITY, c);
        }
        _ => {
            // a post with a round top, like something out of a chess set
            m.add_lathe(&[(0.0, 0.0), (0.40, 0.0), (0.42, 0.14), (0.26, 0.24), (0.22, 0.95), (0.30, 1.05), (0.24, 1.14), (0.0, 1.16)], 14, Transform::IDENTITY, c);
        }
    }
    // days, scratched off in fives, and one more
    if style % 4 != 3 {
        for i in 0..4 {
            m.add_squircle(Vec3::new(0.018, 0.10, 0.012), 4.0, 1, put(-0.20 + i as f32 * 0.085, 0.72, 0.155, turn_z(4.0 * i as f32 - 6.0)), deep);
        }
        m.add_squircle(Vec3::new(0.018, 0.19, 0.012), 4.0, 1, put(-0.07, 0.72, 0.160, turn_z(62.0)), deep);
        m.add_squircle(Vec3::new(0.018, 0.10, 0.012), 4.0, 1, put(0.19, 0.72, 0.155, turn_z(-5.0)), deep);
    }
    m.deform_since(k, |q| lean * q - Vec3::Y * 0.12);
    // the heap in front of it, not quite long enough
    let k = m.mark();
    m.add_pillow(Vec3::new(0.62, 0.30, 0.98), 2.4, 6, at(Vec3::new(0.0, 0.0, 1.15)), p.rock(BASALT));
    m.deform_since(k, |q| q + Vec3::Y * 0.06 * wobble(q * 3.0));
    for i in 0..3 {
        let r = d.range(0.09, 0.17);
        stone(&mut m, Vec3::new(r, r * 0.8, r), 8, 0.7, seed * 5 + i, at(Vec3::new(d.range(-0.7, 0.7), r * 0.4, d.range(0.4, 2.2))), p.rock(BASALT_PALE));
    }
    ground_shade(&mut m, 0, 0.6, 0.5);
    m
}

/// Where a grave of this style keeps its helmet: on the stone's shoulder, or lying on the heap.
pub fn helmet_rest(style: u32, seed: u32) -> Transform {
    let mut d = Dice::new(seed);
    let lean = turn_z(d.range(-13.0, 13.0)) * turn_x(d.range(-12.0, 5.0));
    match style % 4 {
        3 => Transform::from_translation(lean * Vec3::new(0.0, 1.42, 0.0)).with_rotation(lean * turn_y(180.0 + d.range(-20.0, 20.0))),
        0 => Transform::from_translation(lean * Vec3::new(0.30, 1.52, 0.0)).with_rotation(lean * turn_y(170.0) * turn_z(24.0)),
        _ => put(d.range(-0.12, 0.12), 0.56, 1.05, turn_y(180.0 + d.range(-30.0, 30.0)) * turn_x(d.range(-6.0, 16.0))),
    }
}

/// A root that has come up to feel about: `h` high, bent like a finger, with a nail.
pub fn finger(m: &mut MeshData, p: &Paints, foot: Vec3, h: f32, curl: Vec3, thick: f32, seed: u32) {
    let mut d = Dice::new(seed);
    let k1 = foot + Vec3::Y * h * 0.40 - curl * h * 0.16;
    let k2 = foot + Vec3::Y * h * 0.80 - curl * h * 0.05;
    let end = foot + Vec3::Y * h * 0.98 + curl * h * 0.34;
    let path = through(&[foot - Vec3::Y * 0.6, foot + Vec3::Y * h * 0.12, k1, k2, end], 3);
    let n = path.len() - 1;
    let radii: Vec<f32> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let knuckle = |at: f32| (-(t - at) * (t - at) * 190.0).exp();
            thick * (1.25 - 0.72 * t) * (1.0 + 0.34 * knuckle(0.50) + 0.30 * knuckle(0.75)) * if i == n { 0.75 } else { 1.0 }
        })
        .collect();
    let k = m.mark();
    m.add_tube(&path, &radii, 9, Transform::IDENTITY, p.lit(ROOT));
    // bark, in long twisted strips
    m.deform_since(k, |q| q + Vec3::new((q.y * 5.0 + q.z * 9.0).sin(), 0.0, (q.y * 4.0 + q.x * 9.0).cos()) * thick * 0.07);
    let deep = v3(p.lit(ROOT_DEEP));
    let s = d.range(0.0, 6.0);
    m.paint_faces_since(k, |c, _, col| if ((c.x - foot.x).atan2(c.z - foot.z) * 2.0 + c.y * 1.6 + s).sin() > 0.35 { deep } else { col });
    let dir = (path[n] - path[n - 1]).normalize();
    m.add_tube(&[path[n - 1] + dir * thick * 0.15, end + dir * thick * 0.9, end + dir * thick * 2.1 + Vec3::Y * -0.2 * thick], &[thick * 0.44, thick * 0.34, 0.01], 7, Transform::IDENTITY, p.lit(NAIL));
}

/// A hand's worth of them, reaching up out of a crack. `h` = the longest finger.
pub fn hand(p: &Paints, h: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    // four in a row and a thumb round the side; the palm is still down there
    for i in 0..4 {
        let t = i as f32 - 1.5;
        let foot = Vec3::new(t * h * 0.20, 0.0, -0.10 * h * (1.0 - (t / 1.5).powi(2)));
        let l = h * [0.80, 1.0, 0.94, 0.70][i] * d.range(0.94, 1.04);
        finger(&mut m, p, foot, l, Vec3::new(-t * 0.10, 0.0, 1.0).normalize(), h * 0.066, seed * 5 + i as u32);
    }
    finger(&mut m, p, Vec3::new(-h * 0.47, 0.0, h * 0.24), h * 0.60, Vec3::new(1.0, 0.0, 0.25).normalize(), h * 0.076, seed * 5 + 9);
    ground_shade(&mut m, 0, 1.0, 0.5);
    m
}

/// A root that comes out, thinks better of it and goes back in: an arch to run under.
pub fn root_arch(p: &Paints, span: f32, rise: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    for i in 0..3 {
        let o = d.range(-0.45, 0.45);
        let s = span * d.range(0.92, 1.04);
        let r = rise * d.range(0.94, 1.12);
        let n = 16;
        let path: Vec<Vec3> = (0..=n)
            .map(|k| {
                let t = k as f32 / n as f32;
                let a = PI * t;
                let tw = t * 7.0 + i as f32 * TAU / 3.0;
                Vec3::new(-a.cos() * s * 0.5, a.sin() * r - 0.6 * (1.0 - a.sin()).powi(2), o * a.sin()) + Vec3::new(0.0, tw.sin(), tw.cos()) * 0.26
            })
            .collect();
        let radii: Vec<f32> = (0..=n).map(|k| k as f32 / n as f32).map(|t| [0.42, 0.33, 0.25][i] * (0.72 + 0.6 * (2.0 * t - 1.0).powi(2))).collect();
        let k = m.mark();
        m.add_tube(&path, &radii, 9, Transform::IDENTITY, p.lit(ROOT));
        let deep = v3(p.lit(ROOT_DEEP));
        m.paint_faces_since(k, |c, _, col| if (c.x * 2.4 + c.y * 3.0 + (c.z * 6.0).sin()).sin() > 0.3 { deep } else { col });
    }
    for i in 0..5 {
        // threads hanging off it, with a bead of light on the end of each
        let t = 0.24 + 0.13 * i as f32;
        let a = PI * t;
        let top = Vec3::new(-a.cos() * span * 0.5, a.sin() * rise + 0.1, d.range(-0.25, 0.25));
        let l = d.range(0.5, 1.4);
        strut(&mut m, top, top - Vec3::Y * l, 0.022, p.lit(NAIL));
        m.add_sphere(0.14, 1, at(top - Vec3::Y * (l + 0.05)), p.glow(0xFF9AD8, Glow::Breathe));
    }
    ground_shade(&mut m, 0, 1.2, 0.5);
    m
}

/// A lantern on a crook. Whoever lights them has not been seen.
pub fn lantern(p: &Paints, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let (wood, iron) = (p.lit(WOOD), p.lit(IRON));
    let l = d.range(-0.18, 0.18);
    let via = [Vec3::new(0.0, -0.3, 0.0), Vec3::new(l, 1.3, 0.05), Vec3::new(l * 0.5, 2.6, 0.0), Vec3::new(0.18, 3.25, 0.0), Vec3::new(0.62, 3.42, 0.0), Vec3::new(0.95, 3.15, 0.0), Vec3::new(0.84, 2.95, 0.0)];
    let path = through(&via, 4);
    let n = path.len() - 1;
    let radii: Vec<f32> = (0..=n).map(|i| 0.095 - 0.055 * i as f32 / n as f32).collect();
    m.add_tube(&path, &radii, 8, Transform::IDENTITY, wood);
    let hang = Vec3::new(0.86, 2.92, 0.0);
    m.add_torus(0.09, 0.018, 10, 5, put(hang.x, hang.y - 0.02, hang.z, turn_x(90.0)), iron);
    let k = m.mark();
    m.add_lathe(&[(0.0, -0.26), (0.30, -0.26), (0.30, -0.20), (0.05, -0.02), (0.0, 0.0)], 6, Transform::IDENTITY, iron);
    m.add_lathe(&[(0.0, -0.72), (0.26, -0.72), (0.28, -0.66), (0.0, -0.66)], 6, Transform::IDENTITY, iron);
    m.add_lathe(&[(0.0, -0.66), (0.20, -0.66), (0.23, -0.46), (0.20, -0.26), (0.0, -0.26)], 10, Transform::IDENTITY, p.glow(LAMP, Glow::Flicker));
    for i in 0..6 {
        let a = i as f32 * TAU / 6.0;
        strut(&mut m, Vec3::new(a.cos() * 0.26, -0.68, a.sin() * 0.26), Vec3::new(a.cos() * 0.28, -0.24, a.sin() * 0.28), 0.018, iron);
    }
    let sway = turn_z(d.range(-7.0, 7.0));
    m.deform_since(k, |q| hang - Vec3::Y * 0.10 + sway * q);
    for i in 0..2 {
        let r = d.range(0.16, 0.26);
        stone(&mut m, Vec3::new(r, r * 0.8, r), 9, 0.7, seed * 3 + i, at(Vec3::new(0.2 - 0.4 * i as f32, r * 0.4, 0.1)), p.rock(BASALT));
    }
    ground_shade(&mut m, 0, 0.6, 0.45);
    m
}

/// A horn of black glass, `h` high, one of a set that are not teeth.
pub fn spire(p: &Paints, h: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let tones = [BASALT, BASALT_DEEP, 0x5F5188];
    let turn = d.range(0.0, TAU);
    for i in 0..3 {
        let (l, r, o) = [(1.0, 0.135, 0.0), (0.56, 0.10, 0.20), (0.34, 0.085, 0.30)][i];
        let l = h * l * d.range(0.9, 1.05);
        let a = turn + i as f32 * 2.3;
        let k = m.mark();
        stone(&mut m, Vec3::new(h * r, l * 0.62, h * r * 0.86), 12, 0.76, seed * 3 + i as u32, at(Vec3::Y * l * 0.38), p.rock(tones[i]));
        let bend = Vec3::new(turn.cos(), 0.0, turn.sin()) * h * 0.12;
        let foot = Vec3::new(a.cos(), 0.0, a.sin()) * h * o;
        m.deform_since(k, |q| {
            // drawn out to a point and hooked over
            let t = (q.y / l).clamp(-0.3, 1.0);
            let s = (1.0 - 0.90 * t.max(0.0).powf(0.85)).max(0.05);
            Vec3::new(q.x * s, q.y, q.z * s) + bend * t.max(0.0) * t.max(0.0) + foot
        });
    }
    ground_shade(&mut m, 0, h * 0.25, 0.5);
    m
}

/// The gate of the little graveyard: two posts, a bow of iron, and the sign has fallen off one
/// of its chains. Posts at x = +-1.9.
pub fn graveyard_gate(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (c, iron) = (p.lit(GRAVE_DEEP), p.lit(IRON));
    for s in [-1.0, 1.0] {
        let k = m.mark();
        m.add_extrude(&card(0.68, 0.68, 0.07), 2.7, 0.0, put(0.0, 1.2, 0.0, turn_x(-90.0)), c);
        m.add_extrude(&card(0.92, 0.92, 0.10), 0.24, 0.05, put(0.0, 2.58, 0.0, turn_x(-90.0)), p.lit(GRAVE));
        // a helmet knob on each: a visor each way
        m.add_pillow(Vec3::splat(0.32), 2.3, 4, at(Vec3::Y * 2.96), p.lit(GRAVE));
        for z in [-1.0, 1.0] {
            m.add_ellipsoid(Vec3::new(0.24, 0.17, 0.08), 1, at(Vec3::new(0.0, 2.97, 0.27 * z)), p.lit(BASALT_DEEP));
        }
        m.deform_since(k, |q| turn_z(4.0 * s + 2.0) * q + Vec3::X * 1.9 * s);
    }
    for dy in [0.0, 0.42] {
        let path: Vec<Vec3> = (0..=14).map(|i| i as f32 / 14.0).map(|t| Vec3::new(-1.85 + 3.7 * t, 2.55 + dy + (1.15 + dy * 0.2) * (PI * t).sin(), 0.0)).collect();
        m.add_tube(&path, &[0.045; 15], 6, Transform::IDENTITY, iron);
    }
    for i in 1..8 {
        let t = i as f32 / 8.0;
        let y = 2.55 + 1.15 * (PI * t).sin();
        strut(&mut m, Vec3::new(-1.85 + 3.7 * t, y, 0.0), Vec3::new(-1.85 + 3.7 * t, y + 0.5, 0.0), 0.03, iron);
        m.add_lathe(&[(0.0, 0.0), (0.07, 0.05), (0.0, 0.24)], 6, at(Vec3::new(-1.85 + 3.7 * t, y + 0.5, 0.0)), iron);
    }
    // the sign: a turtle, for luck. It has not helped.
    let k = m.mark();
    m.add_extrude(&card(1.15, 0.62, 0.08), 0.09, 0.02, at(Vec3::Y * -0.55), p.lit(WOOD));
    turtle_badge(&mut m, 0.23, at(Vec3::new(0.0, -0.57, 0.06)), p.lit(0x6E9A6A), p.lit(0x9FC08A), p.lit(BASALT_DEEP));
    m.deform_since(k, |q| turn_z(-27.0) * q + Vec3::new(-0.45, 3.55, 0.02));
    strut(&mut m, Vec3::new(-0.45, 3.62, 0.02), Vec3::new(-0.62, 3.18, 0.02), 0.02, iron);
    ground_shade(&mut m, 0, 0.8, 0.45);
    m
}

/// A length of iron railing, `n` bars, drunk.
pub fn railing(p: &Paints, n: usize, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let iron = p.lit(IRON);
    let w = n as f32 * 0.42;
    let y = |x: f32| 0.08 * (x * 1.7 + seed as f32).sin();
    for i in 0..=n {
        if d.unit() < 0.13 {
            continue;
        }
        let x = -w * 0.5 + i as f32 * 0.42;
        let (a, b) = (d.range(-0.10, 0.10), d.range(-0.08, 0.08));
        strut(&mut m, Vec3::new(x, -0.25, 0.0), Vec3::new(x + a, 1.15 + y(x), b), 0.032, iron);
        m.add_lathe(&[(0.0, 0.0), (0.075, 0.05), (0.0, 0.24)], 6, at(Vec3::new(x + a, 1.13 + y(x), b)), iron);
    }
    for h in [0.32, 0.92] {
        cable(&mut m, &(0..=4).map(|i| -w * 0.5 + w * i as f32 / 4.0).map(|x| Vec3::new(x, h + y(x), 0.0)).collect::<Vec<_>>(), 0.035, iron);
    }
    m
}

/// A helmet somebody has carved a grin in, with a candle where the head went.
pub fn grin_helmet(p: &Paints, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let shell = [0xE7E1EE, 0xE3B94E, 0x7FB9C9][seed as usize % 3];
    m.add_pillow(Vec3::new(0.52, 0.49, 0.50), 2.5, 6, at(Vec3::Y * 0.44), p.lit(shell));
    m.add_torus(0.36, 0.065, 18, 6, at(Vec3::Y * 0.05), p.lit(IRON));
    let k = m.mark();
    let fire = p.glow(0xFFC24D, Glow::Flicker);
    for s in [-1.0f32, 1.0] {
        m.add_extrude(&mirrored(&[Vec2::new(-0.12, -0.07), Vec2::new(0.10, -0.02), Vec2::new(-0.02, 0.13)], -s), 0.06, 0.0, at(Vec3::new(0.18 * s, 0.13, 0.0)), fire);
    }
    let mouth: Vec<Vec2> = [(-0.30, -0.02), (-0.20, -0.15), (-0.13, -0.11), (-0.06, -0.20), (0.05, -0.20), (0.11, -0.13), (0.19, -0.17), (0.30, -0.02), (0.17, -0.08), (0.10, -0.03), (0.02, -0.10), (-0.07, -0.04), (-0.15, -0.09)].map(|(x, y)| Vec2::new(x, y)).to_vec();
    m.add_extrude(&mouth, 0.06, 0.0, at(Vec3::new(0.0, -0.02, 0.0)), fire);
    // wrapped on to the front of the shell
    m.deform_since(k, |q| {
        let (a, b) = (q.x * 2.2, q.y * 2.0);
        let (c, n) = on_squircle(Vec3::new(0.52, 0.49, 0.50), 2.5, Vec3::new(a.sin() * b.cos(), b.sin(), a.cos() * b.cos()));
        c + Vec3::Y * 0.44 + n * (0.012 + q.z * 0.3)
    });
    m.deform_since(0, |q| turn_z(if seed % 2 == 0 { -7.0 } else { 8.0 }) * q);
    ground_shade(&mut m, 0, 0.3, 0.4);
    m
}

/// The body of a rock that is watching. Its eyes are put in by whoever can move them, at
/// `watcher_eyes`; `r` metres across the shoulders.
pub fn watcher(p: &Paints, r: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let tone = p.rock([0x564A74, 0x4A3F66][seed as usize % 2]);
    stone(&mut m, Vec3::new(r, r * 1.02, r * 0.86), 15, 0.76, seed, put(0.0, r * 0.62, 0.0, turn_z(d.range(-6.0, 6.0))), tone);
    // the brow that makes it a face
    m.add_pillow(Vec3::new(r * 0.66, r * 0.15, r * 0.22), 3.0, 6, put(0.0, r * 1.22, r * 0.56, turn_x(18.0) * turn_z(d.range(-5.0, 5.0))), tone);
    for s in [-1.0, 1.0] {
        let e = watcher_eye(r, s);
        m.add_lathe(&[(r * 0.17, -0.02), (r * 0.27, 0.0), (r * 0.26, r * 0.07), (r * 0.19, r * 0.09)], 14, Transform::from_translation(e - Vec3::Z * r * 0.03).with_rotation(turn_x(90.0)), p.lit(BASALT_DEEP));
        let k = r * d.range(0.25, 0.42);
        stone(&mut m, Vec3::new(k, k * 0.8, k), 9, 0.7, seed * 3 + if s > 0.0 { 1 } else { 0 }, put(s * r * 1.05, k * 0.3, d.range(-0.3, 0.5) * r, turn_y(d.range(0.0, 360.0))), p.rock(BASALT));
    }
    ground_shade(&mut m, 0, r * 0.8, 0.5);
    m
}

/// The middle of a watcher's eye (`side` -1 or 1), in its body's frame.
pub fn watcher_eye(r: f32, side: f32) -> Vec3 {
    Vec3::new(side * r * 0.31, r * 0.94, r * 0.70)
}

/// An eyeball of radius 1 looking along +Z.
pub fn eyeball(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    // ring by ring, so that each colour ends where the next begins; the back of it is never seen
    for (from, to, n, c) in [(-0.35f32, 0.70f32, 5, 0xE9F2B6), (0.70, 0.90, 2, 0xD23C9C), (0.90, 1.0, 2, 0x14081E)] {
        let ring: Vec<(f32, f32)> = (0..=n).map(|i| from.asin() + (to.asin() - from.asin()) * i as f32 / n as f32).map(|a| (a.cos().max(0.0), a.sin())).collect();
        m.add_lathe(&ring, 22, Transform::from_rotation(turn_x(90.0)), p.glow(c, Glow::Steady));
    }
    m
}

/// One eyelid of radius 1: half a shell of the rock's own stone, shut across the front when
/// two of them meet. The upper one; the lower is the same thing turned over.
pub fn eyelid(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let c = p.lit(0x5F5380);
    m.add_sheet((12, 4), Transform::IDENTITY, c, c, |u, v| {
        let (a, b) = ((u - 0.5) * PI, v * PI * 0.5);
        Vec3::new(a.sin() * b.cos(), b.sin(), a.cos() * b.cos()) * 1.09
    });
    m
}

/// Underfoot: a clutch of small caps, or a few chips of basalt.
pub fn litter(p: &Paints, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let caps = seed % 3 != 0;
    for i in 0..3 + (d.unit() * 3.0) as u32 {
        let (a, r) = (d.range(0.0, TAU), d.range(0.05, 0.75));
        let at = Vec3::new(a.cos() * r, 0.0, a.sin() * r);
        if caps {
            let s = d.range(0.16, 0.42);
            m.add_lathe(&[(s * 0.17, -0.05), (s * 0.11, s)], 5, Transform::from_translation(at), p.lit(STEM));
            m.add_lathe(&[(0.0, 0.0), (s * 0.42, 0.0), (s * 0.34, s * 0.22), (0.0, s * 0.36)], 9, Transform::from_translation(at + Vec3::Y * s * 0.9), p.lit(CAP));
        } else {
            let s = d.range(0.09, 0.26);
            stone(&mut m, Vec3::new(s, s * 0.7, s), 7, 0.68, seed + i, Transform::from_translation(at + Vec3::Y * s * 0.3).with_rotation(turn_y(a * 90.0)), p.rock([BASALT, BASALT_PALE][i as usize % 2]));
        }
    }
    m
}

#[allow(dead_code)]
pub fn sheet(p: &Paints) -> Vec<(&'static str, MeshData)> {
    let watch = |r: f32, seed: u32, open: f32| {
        let mut m = watcher(p, r, seed);
        for s in [-1.0, 1.0] {
            let tf = Transform::from_translation(watcher_eye(r, s)).with_scale(Vec3::splat(r * 0.19));
            m.append(&eyeball(p), tf.with_rotation(turn_y(20.0) * turn_x(12.0)));
            m.append(&eyelid(p), tf.with_rotation(turn_x(-62.0 * open)));
            m.append(&eyelid(p), tf.with_rotation(turn_x(40.0 * open) * turn_z(180.0)));
        }
        m
    };
    vec![
        ("fungus", fungus(p, 8.0, 3)),
        ("fungus1", fungus(p, 6.0, 4)),
        ("fungus2", fungus(p, 9.0, 5)),
        ("spore", spore_cap(p)),
        ("cloud", spore_cloud(p, Color::srgb(1.0, 0.25, 0.10))),
        ("grave0", grave(p, 0, 1)),
        ("grave1", grave(p, 1, 2)),
        ("grave2", grave(p, 2, 3)),
        ("grave3", grave(p, 3, 4)),
        ("hand", hand(p, 5.0, 1)),
        ("rootarch", root_arch(p, 7.0, 4.2, 2)),
        ("lantern", lantern(p, 1)),
        ("spire", spire(p, 7.0, 1)),
        ("yardgate", graveyard_gate(p)),
        ("railing", railing(p, 8, 3)),
        ("grin", grin_helmet(p, 0)),
        ("watcher", watch(1.4, 1, 1.0)),
        ("watcher2", watch(1.1, 2, 0.35)),
    ]
}
