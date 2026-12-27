//! What stands on BRRRR-9: all a village would put round its ice, and nobody there to use it.
//! White and cyan, and one hot coral that means somebody cared.

use super::lay;
use crate::meshkit::{at, MeshData};
use crate::scenery::kit::*;
use crate::scenery::plan::{Layout, Post};
use bevy::prelude::*;
use std::f32::consts::TAU;

pub const SNOW: u32 = 0xF6FBFF;
const BLUE_SNOW: u32 = 0xD3ECF8;
const CYAN: u32 = 0x6FDDEE;
const DEEP: u32 = 0x1F5876;
const NAVY: u32 = 0x23395A;
pub const CORAL: u32 = 0xFF6F61;
const STEEL: u32 = 0xB9C8D6;
const WOOD: u32 = 0xA0714F;
const DARK_WOOD: u32 = 0x6E4A3A;
const LAMP: u32 = 0xE8FBFF;
const WINDOW: u32 = 0xFFC46B;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    /// A floodlight on a mast: four lamps, and one of them is out.
    Mast,
    Goal,
    /// A string of little flags between two poles.
    Pennants,
    /// Somebody sits in there. (Nobody sits in there. The stove is on.)
    Hut,
    /// HOME 0, and what the visitors have.
    Board,
    /// Plastic penguins to hold on to, for whoever cannot skate yet: a row of them, for hire.
    Rack,
    /// Coral cones somebody practised between.
    Cone,
    /// What a plough leaves.
    Heap,
    /// For whoever is waiting to come on.
    Bench,
}

/// Half as far apart as the two poles of a string of flags stand.
const FLAGS_HALF: f32 = 3.4;
/// The board's face: its middle over the ground, half its size.
pub const FACE: (f32, Vec2) = (6.3, Vec2::new(4.2, 1.9));

impl Thing {
    pub fn posts(self, s: f32) -> Vec<Post> {
        match self {
            Thing::Mast => vec![(0.0, 0.0, 0.5, 9.0)],
            // (its mouth is open: whoever slides in goes in)
            Thing::Goal => vec![(-lay::GOAL_HALF - 0.1, 0.0, 0.28, 2.2), (lay::GOAL_HALF + 0.1, 0.0, 0.28, 2.2), (0.0, -2.7, 0.7, 1.6)],
            Thing::Pennants => vec![(-FLAGS_HALF, 0.0, 0.25, 3.6), (FLAGS_HALF, 0.0, 0.25, 3.6)],
            Thing::Hut => vec![(0.0, 0.0, 1.9, 3.2)],
            Thing::Board => vec![(-3.0, 0.0, 0.45, 8.0), (3.0, 0.0, 0.45, 8.0)],
            Thing::Rack => vec![(-0.9, 0.0, 0.6, 1.4), (0.9, 0.0, 0.6, 1.4)],
            Thing::Bench => vec![(-0.8, 0.0, 0.5, 1.0), (0.8, 0.0, 0.5, 1.0)],
            Thing::Heap => vec![(0.0, 0.0, 0.6 * s, 0.55 * s)],
            Thing::Cone => vec![],
        }
    }

    pub fn tall(self, s: f32) -> f32 {
        match self {
            Thing::Mast => 9.6,
            Thing::Goal => 2.4,
            Thing::Pennants => 3.9,
            Thing::Hut => 4.3,
            Thing::Board => 8.6,
            Thing::Rack => 1.7,
            Thing::Cone => 0.8,
            Thing::Bench => 1.2,
            Thing::Heap => 0.6 * s,
        }
    }
}

/// Seen from in front, z toward whoever looks.
pub fn model(p: &Paints, what: Thing, s: f32, seed: u32) -> MeshData {
    match what {
        Thing::Mast => mast(p, seed),
        Thing::Goal => goal(p),
        Thing::Pennants => pennants(p, seed),
        Thing::Hut => hut(p),
        Thing::Board => board(p),
        Thing::Rack => rack(p),
        Thing::Cone => cone(p),
        Thing::Bench => bench(p),
        Thing::Heap => heap(p, s, seed),
    }
}

fn mast(p: &Paints, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let (steel, dark) = (p.lit(STEEL), p.lit(NAVY));
    m.add_lathe(&[(0.0, 0.0), (0.42, 0.0), (0.40, 0.22), (0.20, 0.34), (0.0, 0.34)], 10, Transform::IDENTITY, p.lit(CORAL));
    m.add_tube(&[Vec3::Y * 0.3, Vec3::Y * 4.4, Vec3::Y * 8.6], &[0.15, 0.12, 0.09], 8, Transform::IDENTITY, steel);
    // rungs, for whoever changes the bulbs (nobody has)
    for i in 0..9 {
        strut(&mut m, Vec3::new(-0.24, 1.0 + i as f32 * 0.75, 0.0), Vec3::new(0.24, 1.0 + i as f32 * 0.75, 0.0), 0.022, dark);
    }
    let tilt = put(0.0, 8.7, 0.10, turn_x(24.0));
    m.add_extrude(&card(2.5, 1.36, 0.16), 0.16, 0.04, tilt, dark);
    for (i, (x, y)) in [(-0.58, 0.31), (0.58, 0.31), (-0.58, -0.31), (0.58, -0.31)].into_iter().enumerate() {
        let on = |z: f32| tilt * put(x, y, z, turn_x(90.0));
        m.add_lathe(&[(0.0, 0.0), (0.30, 0.0), (0.40, 0.22), (0.34, 0.24), (0.0, 0.13)], 14, on(0.08), steel);
        let lamp = if i as u32 == seed % 4 { p.lit(0x5C7488) } else { p.glow(LAMP, Glow::Steady) };
        m.add_lathe(&[(0.0, 0.14), (0.31, 0.14), (0.26, 0.24), (0.0, 0.29)], 12, on(0.08), lamp);
    }
    // it has snowed on it
    m.add_pillow(Vec3::new(1.18, 0.10, 0.16), 0.7, 3, put(0.0, 9.36, 0.16, turn_x(24.0)), p.lit(SNOW));
    drift(&mut m, p, 0.95, seed);
    ground_shade(&mut m, 0, 0.5, 0.35);
    m
}

/// Snow blown up round the foot of something.
fn drift(m: &mut MeshData, p: &Paints, r: f32, seed: u32) {
    let mut d = Dice::new(seed + 77);
    for i in 0..3 {
        let (a, k) = (i as f32 * 2.2 + d.unit(), d.range(0.55, 0.8));
        m.add_ellipsoid(Vec3::new(r * k, r * 0.26 * k, r * k * 0.85), 2, put(a.cos() * r * 0.42, 0.0, a.sin() * r * 0.42, turn_y(d.range(0.0, 90.0))), p.lit([SNOW, BLUE_SNOW][i % 2]));
    }
}

fn goal(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (red, net) = (p.lit(CORAL), p.lit(SNOW));
    let (w, h, deep) = (lay::GOAL_HALF, 2.05, 1.9);
    // the frame, one bent tube
    let frame = [Vec3::new(-w, -0.1, 0.0), Vec3::new(-w, h - 0.35, 0.0), Vec3::new(-w + 0.30, h, 0.0), Vec3::new(w - 0.30, h, 0.0), Vec3::new(w, h - 0.35, 0.0), Vec3::new(w, -0.1, 0.0)];
    cable(&mut m, &frame, 0.10, red);
    let floor = [Vec3::new(-w, 0.05, 0.0), Vec3::new(-w * 0.86, 0.05, -deep * 0.72), Vec3::new(-w * 0.45, 0.05, -deep), Vec3::new(w * 0.45, 0.05, -deep), Vec3::new(w * 0.86, 0.05, -deep * 0.72), Vec3::new(w, 0.05, 0.0)];
    cable(&mut m, &floor, 0.07, red);
    // the net: cords down from the bar and cords across, sagging, and torn where something once
    // went straight through
    let hang = |u: f32, v: f32| {
        let x = (u * 2.0 - 1.0) * w * (1.0 - 0.10 * v);
        let round = (1.0 - (u * 2.0 - 1.0).abs().powi(4)).max(0.0);
        Vec3::new(x, h * (1.0 - v) * (1.0 - 0.04 * (v * 9.0).sin()) + 0.03, -deep * (0.16 + 0.84 * v.powf(0.7)) * round.powf(0.35))
    };
    let torn = |u: f32, v: f32| (Vec2::new((u - 0.66) * 2.3, v - 0.42)).length() < 0.16;
    let mut cord = |pts: Vec<(f32, f32)>| {
        for w in pts.windows(2) {
            if !torn(w[0].0, w[0].1) && !torn(w[1].0, w[1].1) {
                strut(&mut m, hang(w[0].0, w[0].1), hang(w[1].0, w[1].1), 0.020, net);
            }
        }
    };
    for i in 0..=14 {
        cord((0..=6).map(|k| (i as f32 / 14.0, k as f32 / 6.0)).collect());
    }
    for k in 1..6 {
        cord((0..=14).map(|i| (i as f32 / 14.0, k as f32 / 6.0)).collect());
    }
    // a red lamp on top, for when somebody scores
    m.add_lathe(&[(0.0, 0.0), (0.16, 0.0), (0.16, 0.08), (0.0, 0.08)], 10, at(Vec3::new(0.0, h + 0.08, 0.0)), p.lit(NAVY));
    m.add_lathe(&[(0.0, 0.08), (0.13, 0.08), (0.12, 0.24), (0.0, 0.32)], 10, at(Vec3::new(0.0, h + 0.08, 0.0)), p.glow(0xFFB0A2, Glow::Breathe));
    m.add_pillow(Vec3::new(0.62, 0.07, 0.13), 0.7, 3, at(Vec3::new(-1.1, h + 0.11, 0.0)), net);
    m
}

fn pennants(p: &Paints, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let steel = p.lit(STEEL);
    for s in [-1.0f32, 1.0] {
        let foot = Vec3::new(s * FLAGS_HALF, -0.3, 0.0);
        let top = Vec3::new(s * (FLAGS_HALF + 0.12), 3.5, 0.0);
        m.add_tube(&[foot, top], &[0.07, 0.05], 7, Transform::IDENTITY, steel);
        m.add_sphere(0.11, 2, at(top + Vec3::Y * 0.06), p.lit(CORAL));
    }
    let on = |t: f32| Vec3::new((t * 2.0 - 1.0) * (FLAGS_HALF + 0.12), 3.46 - 1.05 * (1.0 - (t * 2.0 - 1.0).powi(2)), 0.0);
    cable(&mut m, &(0..=8).map(|i| on(i as f32 / 8.0)).collect::<Vec<_>>(), 0.018, p.lit(NAVY));
    let tones = [CORAL, SNOW, CYAN, SNOW];
    for i in 0..13 {
        // (one has gone)
        if i == 4 + seed % 6 {
            continue;
        }
        let t = (i as f32 + 0.7) / 13.4;
        let (a, b) = (on(t - 0.026), on(t + 0.026));
        let drop = (a + b) * 0.5 + Vec3::new(d.range(-0.05, 0.05), -0.52, d.range(-0.22, 0.28));
        m.add_tri(a, drop, b, Transform::IDENTITY, p.lit(tones[i as usize % 4]));
    }
    m
}

fn hut(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (wall, dark, white) = (p.lit(WOOD), p.lit(DARK_WOOD), p.lit(SNOW));
    // boards, no two of a length, on two runners: it was towed here
    for (i, x) in (0..9).map(|i| (i, -1.32 + i as f32 * 0.33)) {
        let h = 2.05 + 0.06 * ((i * 7) % 5) as f32;
        for z in [-1.12f32, 1.12] {
            if z > 0.0 && (3..6).contains(&i) {
                continue;
            }
            m.add_box(Vec3::new(0.31, h, 0.09), at(Vec3::new(x, 0.32 + h * 0.5, z)), if i % 3 == 1 { dark } else { wall });
        }
    }
    for i in 0..7 {
        let z = -0.99 + i as f32 * 0.33;
        for x in [-1.44f32, 1.44] {
            m.add_box(Vec3::new(0.09, 2.1, 0.31), at(Vec3::new(x, 1.37, z)), if i % 3 == 0 { dark } else { wall });
        }
    }
    // the door, a window in it, and a light on behind that
    m.add_box(Vec3::new(0.94, 1.86, 0.10), at(Vec3::new(0.0, 1.25, 1.12)), p.lit(CORAL));
    m.add_extrude(&circle(14, 0.25, 0.25), 0.05, 0.0, at(Vec3::new(0.0, 1.72, 1.19)), p.glow(WINDOW, Glow::Flicker));
    m.add_torus(0.26, 0.045, 16, 6, put(0.0, 1.72, 1.20, turn_x(90.0)), white);
    m.add_sphere(0.055, 1, at(Vec3::new(0.34, 1.16, 1.21)), p.lit(STEEL));
    for x in [-1.05f32, 1.05] {
        m.add_tube(&[Vec3::new(x, 0.34, 1.75), Vec3::new(x, 0.12, 1.45), Vec3::new(x, 0.10, -1.45)], &[0.07, 0.09, 0.09], 6, Transform::IDENTITY, dark);
    }
    // a roof under half a metre of snow
    for s in [-1.0f32, 1.0] {
        m.add_box(Vec3::new(1.92, 0.12, 2.84), put(s * 0.80, 2.86, 0.0, turn_z(-s * 33.0)), dark);
        m.add_pillow(Vec3::new(0.99, 0.20, 1.46), 0.75, 4, put(s * 0.79, 3.06, 0.0, turn_z(-s * 33.0)), white);
    }
    m.add_pillow(Vec3::new(0.42, 0.17, 1.44), 0.8, 4, at(Vec3::new(0.0, 3.50, 0.0)), white);
    // the gables
    for z in [-1.10f32, 1.10] {
        m.add_extrude(&[Vec2::new(-1.38, 0.0), Vec2::new(1.38, 0.0), Vec2::new(0.0, 0.92)], 0.08, 0.0, at(Vec3::new(0.0, 2.34, z)), wall);
    }
    // the stove's pipe (the smoke is `looks::smoke`'s)
    m.add_tube(&[Vec3::new(0.72, 2.7, -0.5), Vec3::new(0.72, 3.86, -0.5)], &[0.13, 0.13], 9, Transform::IDENTITY, p.lit(0x55606E));
    m.add_lathe(&[(0.0, 0.0), (0.26, 0.0), (0.0, 0.20)], 9, at(Vec3::new(0.72, 3.94, -0.5)), p.lit(0x55606E));
    // outside: a hole, a stool, a rod somebody left in it, and what he has caught: a boot
    m.add_lathe(&[(0.0, 0.0), (0.50, 0.0), (0.44, 0.10), (0.30, 0.05), (0.0, 0.03)], 16, at(Vec3::new(2.35, 0.0, 1.5)), p.lit(BLUE_SNOW));
    m.add_lathe(&[(0.0, 0.0), (0.29, 0.0), (0.0, 0.012)], 14, at(Vec3::new(2.35, 0.055, 1.5)), p.lit(0x123A55));
    m.add_lathe(&[(0.0, 0.40), (0.24, 0.40), (0.24, 0.48), (0.0, 0.48)], 10, at(Vec3::new(3.05, 0.0, 1.15)), p.lit(CORAL));
    for a in [0.3f32, 2.4, 4.5] {
        strut(&mut m, Vec3::new(3.05 + 0.16 * a.cos(), 0.42, 1.15 + 0.16 * a.sin()), Vec3::new(3.05 + 0.24 * a.cos(), 0.0, 1.15 + 0.24 * a.sin()), 0.026, dark);
    }
    cable(&mut m, &[Vec3::new(3.0, 0.10, 1.35), Vec3::new(2.75, 0.80, 1.42), Vec3::new(2.42, 1.12, 1.49)], 0.020, dark);
    strut(&mut m, Vec3::new(2.42, 1.12, 1.49), Vec3::new(2.35, 0.06, 1.5), 0.006, white);
    drift(&mut m, p, 1.2, 4);
    ground_shade(&mut m, 0, 0.6, 0.35);
    m
}

/// The letters and figures of a board of bulbs, five by seven.
fn bulbs(c: char) -> [u8; 7] {
    match c {
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 6, 8, 16, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 30, 1, 1, 17, 14],
        '6' => [6, 8, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 2, 12],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'G' => [14, 17, 16, 23, 17, 17, 14],
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        ':' => [0, 4, 0, 0, 0, 4, 0],
        '-' => [0, 0, 0, 14, 0, 0, 0],
        _ => [0; 7],
    }
}

/// `text` in bulbs `cell` apart, its middle at `mid` on the board's face.
pub fn say(m: &mut MeshData, text: &str, mid: Vec2, cell: f32, z: f32, c: Color) {
    let n = text.chars().count() as f32;
    let wide = (n * 6.0 - 1.0) * cell;
    for (i, ch) in text.chars().enumerate() {
        for (row, bits) in bulbs(ch).into_iter().enumerate() {
            for col in 0..5 {
                if bits >> (4 - col) & 1 == 1 {
                    let x = mid.x - wide * 0.5 + (i as f32 * 6.0 + col as f32 + 0.5) * cell;
                    let y = mid.y + (3.0 - row as f32) * cell;
                    m.add_box(Vec3::new(cell * 0.80, cell * 0.80, 0.05), at(Vec3::new(x, y, z)), c);
                }
            }
        }
    }
}

fn board(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (steel, navy, white) = (p.lit(STEEL), p.lit(NAVY), p.lit(SNOW));
    let (mid, half) = FACE;
    for s in [-1.0f32, 1.0] {
        m.add_tube(&[Vec3::new(3.0 * s, -0.5, -0.1), Vec3::new(3.0 * s, mid + half.y + 0.2, -0.1)], &[0.17, 0.14], 8, Transform::IDENTITY, steel);
        strut(&mut m, Vec3::new(3.0 * s, 0.6, -0.1), Vec3::new(1.4 * s, mid - half.y, -0.1), 0.07, steel);
    }
    m.add_extrude(&card(half.x * 2.0 + 0.5, half.y * 2.0 + 0.5, 0.35), 0.42, 0.08, at(Vec3::new(0.0, mid, -0.10)), p.lit(CORAL));
    m.add_extrude(&card(half.x * 2.0, half.y * 2.0, 0.22), 0.10, 0.02, at(Vec3::new(0.0, mid, 0.12)), p.lit(0x10202F));
    m.add_box(Vec3::new(0.05, half.y * 1.8, 0.04), at(Vec3::new(-0.35, mid, 0.18)), navy);
    say(&mut m, "HOME", Vec2::new(-2.25, mid + 1.25), 0.115, 0.19, p.glow(0xBFF3FF, Glow::Steady));
    say(&mut m, "VISITORS", Vec2::new(1.95, mid + 1.25), 0.080, 0.19, p.glow(0xFFC9BE, Glow::Steady));
    // home has never scored
    say(&mut m, "0", Vec2::new(-2.25, mid - 0.45), 0.30, 0.19, p.glow(0xBFF3FF, Glow::Steady));
    m.add_pillow(Vec3::new(half.x + 0.2, 0.20, 0.32), 0.75, 5, at(Vec3::new(0.0, mid + half.y + 0.36, -0.08)), white);
    // icicles
    let mut d = Dice::new(9);
    for i in 0..17 {
        let x = -half.x + 0.2 + i as f32 * (half.x * 2.0 - 0.4) / 16.0;
        let l = d.range(0.18, 0.62);
        m.add_cone(0.055, l, 5, put(x, mid - half.y - 0.26, 0.02, turn_x(180.0)), p.lit(0xC9F2FF));
    }
    m
}

/// A plastic penguin, as tall as a child, with a handle through its head. (The ones that hang on to
/// him are the horde's: `horde::cast`. These have not noticed him yet.)
pub fn penguin(p: &Paints, m: &mut MeshData, tf: Transform, scarf: u32) {
    let k = m.mark();
    m.add_lathe(&[(0.0, 0.0), (0.30, 0.02), (0.38, 0.30), (0.33, 0.66), (0.25, 0.86), (0.27, 1.02), (0.22, 1.20), (0.0, 1.30)], 14, Transform::IDENTITY, p.lit(NAVY));
    m.add_ellipsoid(Vec3::new(0.27, 0.36, 0.20), 2, at(Vec3::new(0.0, 0.44, 0.20)), p.lit(SNOW));
    m.add_ellipsoid(Vec3::new(0.19, 0.13, 0.10), 2, at(Vec3::new(0.0, 1.02, 0.18)), p.lit(SNOW));
    m.add_cone(0.075, 0.20, 8, put(0.0, 0.98, 0.26, turn_x(90.0)), p.lit(0xFFA63D));
    for s in [-1.0f32, 1.0] {
        m.add_sphere(0.040, 1, at(Vec3::new(0.085 * s, 1.07, 0.262)), p.lit(0x16202E));
        m.add_ellipsoid(Vec3::new(0.15, 0.045, 0.21), 1, at(Vec3::new(0.15 * s, 0.03, 0.15)), p.lit(0xFFA63D));
        m.add_ellipsoid(Vec3::new(0.06, 0.25, 0.13), 1, put(0.37 * s, 0.56, 0.0, turn_z(14.0 * s)), p.lit(NAVY));
        // the handles
        strut(m, Vec3::new(0.18 * s, 1.12, -0.02), Vec3::new(0.46 * s, 1.20, 0.0), 0.034, p.lit(CORAL));
    }
    m.add_torus(0.27, 0.055, 14, 6, at(Vec3::new(0.0, 0.88, 0.0)), p.lit(scarf));
    let to = tf;
    m.deform_since(k, |q| to * q);
}

fn rack(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    for (i, (x, turn)) in [(-1.35f32, 4.0), (-0.47, -7.0), (0.42, 2.0), (1.32, 38.0)].into_iter().enumerate() {
        penguin(p, &mut m, put(x, 0.0, 0.0, turn_y(turn)), [CORAL, CYAN, CORAL, CYAN][i]);
    }
    // the sign over them: one flake, one coin
    for s in [-1.0f32, 1.0] {
        strut(&mut m, Vec3::new(1.9 * s, -0.2, -0.45), Vec3::new(1.9 * s, 2.3, -0.45), 0.06, p.lit(DARK_WOOD));
    }
    m.add_extrude(&card(4.1, 0.62, 0.10), 0.10, 0.02, at(Vec3::new(0.0, 2.15, -0.45)), p.lit(DEEP));
    for a in 0..3 {
        m.add_box(Vec3::new(0.055, 0.42, 0.04), put(-1.45, 2.15, -0.38, turn_z(a as f32 * 60.0)), p.lit(SNOW));
    }
    for (i, x) in [-0.75f32, -0.25, 0.25, 0.75].into_iter().enumerate() {
        m.add_ellipsoid(Vec3::new(0.13, 0.17, 0.03), 1, put(x, 2.13, -0.39, turn_z(i as f32 * 5.0 - 8.0)), p.lit(SNOW));
    }
    m.add_lathe(&[(0.0, 0.0), (0.19, 0.0), (0.19, 0.04), (0.0, 0.05)], 14, put(1.45, 2.15, -0.40, turn_x(90.0)), p.lit(0xF2B93B));
    m.add_pillow(Vec3::new(2.05, 0.10, 0.12), 0.7, 3, at(Vec3::new(0.0, 2.52, -0.45)), p.lit(SNOW));
    m
}

fn cone(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    m.add_box(Vec3::new(0.52, 0.06, 0.52), at(Vec3::Y * 0.03), p.lit(CORAL));
    m.add_lathe(&[(0.0, 0.05), (0.20, 0.05), (0.145, 0.28), (0.0, 0.28)], 12, Transform::IDENTITY, p.lit(CORAL));
    m.add_lathe(&[(0.0, 0.28), (0.145, 0.28), (0.105, 0.46), (0.0, 0.46)], 12, Transform::IDENTITY, p.lit(SNOW));
    m.add_lathe(&[(0.0, 0.46), (0.105, 0.46), (0.045, 0.70), (0.0, 0.72)], 12, Transform::IDENTITY, p.lit(CORAL));
    m
}

fn bench(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let wood = p.lit(WOOD);
    for z in [-0.15f32, 0.15] {
        m.add_box(Vec3::new(2.6, 0.08, 0.26), at(Vec3::new(0.0, 0.52, z)), wood);
    }
    m.add_box(Vec3::new(2.6, 0.30, 0.07), put(0.0, 0.92, -0.32, turn_x(-10.0)), p.lit(CORAL));
    for x in [-1.05f32, 1.05] {
        m.add_box(Vec3::new(0.10, 1.0, 0.10), at(Vec3::new(x, 0.45, -0.30)), p.lit(NAVY));
        m.add_box(Vec3::new(0.10, 0.5, 0.10), at(Vec3::new(x, 0.24, 0.20)), p.lit(NAVY));
    }
    // two pairs of skates, one of them a child's; and a flask that is still warm
    for (x, s) in [(-0.72f32, 1.0f32), (-0.48, 1.0), (0.10, 0.66), (0.26, 0.66)] {
        let at_ = put(x, 0.56, 0.05, turn_y(12.0)).with_scale(Vec3::splat(s));
        let k = m.mark();
        m.add_box(Vec3::new(0.13, 0.30, 0.15), at(Vec3::new(0.0, 0.25, -0.05)), p.lit(SNOW));
        m.add_ellipsoid(Vec3::new(0.075, 0.075, 0.17), 1, at(Vec3::new(0.0, 0.14, 0.05)), p.lit(SNOW));
        m.add_box(Vec3::new(0.02, 0.05, 0.36), at(Vec3::new(0.0, 0.025, 0.03)), p.lit(STEEL));
        m.deform_since(k, |q| at_ * q);
    }
    m.add_lathe(&[(0.0, 0.0), (0.10, 0.0), (0.10, 0.30), (0.05, 0.36), (0.07, 0.38), (0.07, 0.46), (0.0, 0.46)], 10, at(Vec3::new(0.95, 0.56, 0.0)), p.lit(CYAN));
    drift(&mut m, p, 0.9, 12);
    m
}

fn heap(p: &Paints, s: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    m.add_ellipsoid(Vec3::new(0.62, 0.42, 0.58) * s, 3, at(Vec3::Y * 0.05 * s), p.lit(SNOW));
    for i in 0..4 {
        let (a, r) = (i as f32 * 1.6 + d.unit(), d.range(0.24, 0.40) * s);
        m.add_ellipsoid(Vec3::new(r, r * 0.72, r * 0.9), 2, put(a.cos() * 0.45 * s, r * 0.18, a.sin() * 0.45 * s, turn_y(d.range(0.0, 90.0))), p.lit([BLUE_SNOW, SNOW][i % 2]));
    }
    for i in 0..3 {
        let (a, r) = (d.range(0.0, TAU), d.range(0.10, 0.18) * s);
        stone(&mut m, Vec3::splat(r), 6, 0.6, seed + i, put(a.cos() * 0.72 * s, r * 0.5, a.sin() * 0.72 * s, turn_y(a * 50.0)), p.lit(0xBFE9F7));
    }
    m
}

/// Where all of it goes.
pub fn stands(l: &mut Layout) {
    use crate::scenery::plan::{sort, What};
    let it = What::Brrrr;
    for (i, r) in lay::rinks().iter().enumerate() {
        let toward = |d: Vec3, to: Vec3| (to - d * to.dot(d)).normalize();
        for (at, out_of) in lay::goals().into_iter().skip(i * 2).take(2) {
            l.put(it(Thing::Goal), at, out_of, 1.0, i as u32);
        }
        for (k, (x, y)) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].into_iter().enumerate() {
            let d = r.spot(Vec2::new(x * (lay::HALF.x - 1.0), y * (lay::HALF.y + 2.6)));
            l.put(it(Thing::Mast), d, toward(d, r.mid), 1.0, (i * 4 + k) as u32);
        }
        // where he sees it as he gets up
        let face = r.spot(Vec2::new(0.0, lay::HALF.y + 4.6));
        l.put(it(Thing::Board), face, toward(face, r.mid), 1.0, i as u32);
        l.name(["scoreboard", "the other scoreboard"][i], face, 8.0);
        for x in [-11.0f32, 11.0] {
            let d = r.spot(Vec2::new(x, lay::HALF.y + 3.4));
            l.put(it(Thing::Pennants), d, toward(d, r.mid), 1.0, (x + 30.0) as u32 + i as u32);
        }
        let d = r.spot(Vec2::new(14.0, -lay::HALF.y - 2.6));
        l.put(it(Thing::Bench), d, toward(d, r.mid), 1.0, 1);
    }
    let hut = l.set(it(Thing::Hut), (-12.5, 9.0), 28.0, 1.0, 1);
    l.name("hut", hut, 4.2);
    let hire = l.set(it(Thing::Rack), (10.5, 9.5), -24.0, 1.0, 1);
    l.name("penguins", hire, 2.6);
    for i in 0..6 {
        l.set(it(Thing::Cone), (20.0 + (i % 2) as f32 * 2.6, -6.0 - 4.2 * i as f32), 0.0, 1.0, i);
    }
    let shards = l.set(What::Crystals, (-24.0, -9.0), 0.0, 5.0, 4);
    l.name("ice", shards, 5.0);
    l.strew(9, &[sort(it(Thing::Hut), 1.0, 1.0, 0.5), sort(it(Thing::Pennants), 1.0, 1.0, 1.6), sort(it(Thing::Mast), 1.0, 1.0, 1.4)], 0, |i| i.what.tall(i.size) > 3.4);
    l.strew(18, &[sort(What::Crystals, 4.0, 7.0, 2.0), sort(it(Thing::Heap), 3.0, 4.6, 2.0)], 1, |i| i.what.tall(i.size) > 2.4);
    l.strew(20, &[sort(it(Thing::Heap), 1.5, 2.6, 3.0), sort(What::Crystals, 1.8, 3.0, 1.6)], 1, |i| i.what.tall(i.size) > 0.8);
    l.litter(140);
}

/// What the plough left.
pub fn litter(p: &Paints, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    for i in 0..2 + seed % 3 {
        let (a, r, s) = (d.range(0.0, TAU), d.range(0.05, 0.8), d.range(0.10, 0.26));
        stone(&mut m, Vec3::new(s, s * 0.7, s * 0.9), 6, 0.6, seed + i, put(a.cos() * r, s * 0.3, a.sin() * r, turn_y(a * 90.0)), p.lit([0xFFFFFF, 0xDDF2FA][(seed + i) as usize % 2]));
    }
    m
}

/// A length of the kerb under the bar he slides along (`scenery::rails`): x across, z along.
pub fn kerb(p: &Paints, n: usize) -> MeshData {
    let mut m = MeshData::new();
    m.add_box(Vec3::new(0.30, 0.34, 1.56), at(Vec3::Y * -0.03), p.lit(SNOW));
    m.add_box(Vec3::new(0.34, 0.09, 1.56), at(Vec3::Y * -0.02), p.lit(if n % 4 < 2 { CORAL } else { CYAN }));
    m
}

pub fn sheet(p: &Paints) -> Vec<(&'static str, MeshData)> {
    let all = [
        ("mast", Thing::Mast),
        ("goal", Thing::Goal),
        ("pennants", Thing::Pennants),
        ("hut", Thing::Hut),
        ("board", Thing::Board),
        ("penguins for hire", Thing::Rack),
        ("cone", Thing::Cone),
        ("bench", Thing::Bench),
        ("heap", Thing::Heap),
    ];
    let mut out: Vec<_> = all.into_iter().map(|(name, t)| (name, model(p, t, 2.0, 3))).collect();
    out.push(("lumps", litter(p, 4)));
    out.push(("kerb", kerb(p, 1)));
    out
}
