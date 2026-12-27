//! THE PLACE: what stands in the garden, as models. One small white house round a green front door,
//! a tree with a swing, washing on a line, bees, and a piece of fence where there is nothing to
//! fence off. Everything is in metres, stands on y = 0 and looks along +Z. (Where it all stands is
//! `worlds::home`; who lives in it is `dot`.)
//!
//! Nothing here is red. There is one red thing in this world and it is on its way.

use crate::meshkit::{at, mix, tone, MeshData};
use crate::scenery::kit::*;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

// ---- the house, in the frame of its own front door: x to the right of whoever stands before it

pub const LEFT: f32 = -1.70;
pub const RIGHT: f32 = 4.10;
/// The front of the front wall, and of the back wall.
pub const FRONT: f32 = -0.10;
pub const BACK: f32 = -4.30;
pub const EAVES: f32 = 2.92;
pub const RIDGE: f32 = 4.75;
const THICK: f32 = 0.16;
/// The kitchen window: its middle, and half of it.
pub const WINDOW: Vec3 = Vec3::new(2.48, 1.40, FRONT);
pub const HALF: Vec2 = Vec2::new(0.74, 0.52);
/// The floor inside.
pub const FLOOR: f32 = 0.17;
/// How high the ceiling of the kitchen is, and from where to where it goes across.
const ROOM: (f32, f32, f32, f32) = (0.86, RIGHT - THICK, -3.55, 2.62);
/// The bulb of the kitchen lamp.
pub const LAMP: Vec3 = Vec3::new(1.52, 1.72, -2.55);
/// Where the glass box stands, and how big one of his own units is in it (`turtle::body`).
pub const TANK: Vec3 = Vec3::new(3.28, 1.02, -1.62);
pub const TANK_SIZE: f32 = 0.25;

const WHITE: u32 = 0xFFF8EA;
const CREAM: u32 = 0xF5ECDA;
const SLATE: u32 = 0x6F83AE;
const BRASS: u32 = 0xF3B93C;
const IRON: u32 = 0x33405E;
const WOOD: u32 = 0xA97242;

fn plate(m: &mut MeshData, w: f32, h: f32, r: f32, deep: f32, bevel: f32, tf: Transform, c: Color) {
    m.add_extrude(&card(w, h, r), deep, bevel, tf, c);
}

/// Weatherboard from (x0, y0) to (x1, y1) on a wall that looks along +Z at z = 0.
fn boards(m: &mut MeshData, p: &Paints, (x0, y0): (f32, f32), (x1, y1): (f32, f32), wall: Transform) {
    const HIGH: f32 = 0.235;
    let white = p.lit(WHITE);
    if x1 - x0 < 0.02 {
        return;
    }
    // (they run through behind every window: a row is a row, all round the house)
    for row in (y0 / HIGH).floor() as i32..(y1 / HIGH).ceil() as i32 {
        let (a, b) = ((row as f32 * HIGH).max(y0), ((row + 1) as f32 * HIGH).min(y1));
        if b - a < 0.012 {
            continue;
        }
        let w = x1 - x0;
        let k = m.mark();
        m.add_box(Vec3::new(w, b - a, THICK), at(Vec3::new((x0 + x1) * 0.5, (a + b) * 0.5, -THICK * 0.5)), tone(white, 1.0 - 0.018 * (row as f32 * 2.7).sin()));
        // each hangs over the one below it
        m.deform_since(k, |q| if q.z > -0.01 { q + Vec3::Z * 0.030 * (1.0 - ((q.y - row as f32 * HIGH) / HIGH).clamp(0.0, 1.0)) } else { q });
        m.deform_since(k, |q| wall.transform_point(q));
    }
}

/// The house without what is in it.
pub fn cottage(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (cream, slate, iron) = (p.lit(CREAM), p.lit(SLATE), p.lit(IRON));
    let (w, h) = (WINDOW, HALF);
    let front = at(Vec3::Z * FRONT);

    // what it stands on. The world is round, so it goes down a good way
    for (x, z, long, deep) in [((LEFT + RIGHT) * 0.5, (FRONT + BACK) * 0.5, RIGHT - LEFT + 0.10, FRONT - BACK + 0.10)] {
        m.add_box(Vec3::new(long, 1.10, deep), at(Vec3::new(x, FLOOR - 0.55, z)), p.lit(0xB9B2C4));
    }
    // the front, round the window (behind the door there is a wall: nobody has to know)
    boards(&mut m, p, (LEFT, FLOOR), (w.x - h.x, EAVES), front);
    boards(&mut m, p, (w.x + h.x, FLOOR), (RIGHT, EAVES), front);
    boards(&mut m, p, (w.x - h.x, FLOOR), (w.x + h.x, w.y - h.y), front);
    boards(&mut m, p, (w.x - h.x, w.y + h.y), (w.x + h.x, EAVES), front);
    let back = Transform::from_xyz(LEFT + RIGHT, 0.0, BACK).with_rotation(turn_y(180.0));
    boards(&mut m, p, (LEFT, FLOOR), (RIGHT, EAVES), back);
    // the two ends, up into the gable
    let deep = FRONT - BACK;
    for (x, turn) in [(LEFT, -90.0), (RIGHT, 90.0)] {
        let wall = Transform::from_xyz(x, 0.0, (FRONT + BACK) * 0.5).with_rotation(turn_y(turn));
        boards(&mut m, p, (-deep * 0.5, FLOOR), (deep * 0.5, EAVES), wall);
        let k = m.mark();
        boards(&mut m, p, (-deep * 0.5, EAVES), (deep * 0.5, RIDGE - 0.12), Transform::IDENTITY);
        m.deform_since(k, |q| {
            let up = ((q.y - EAVES) / (RIDGE - 0.10 - EAVES)).clamp(0.0, 1.0);
            wall.transform_point(Vec3::new(q.x * (1.0 - up), q.y, q.z))
        });
        // the corners
        for z in [-1.0f32, 1.0] {
            plate(&mut m, 0.15, EAVES - FLOOR, 0.02, 0.10, 0.012, wall * at(Vec3::new(z * (deep * 0.5 - 0.05), (EAVES + FLOOR) * 0.5, 0.02)), cream);
        }
    }
    for x in [LEFT + 0.07, RIGHT - 0.07] {
        for (z, s) in [(FRONT + 0.02, 0.0), (BACK - 0.02, 180.0)] {
            plate(&mut m, 0.15, EAVES - FLOOR, 0.02, 0.10, 0.012, put(x, (EAVES + FLOOR) * 0.5, z, turn_y(s)), cream);
        }
    }

    // the window: a frame, a sill deep enough for elbows
    for (x, y, bw, bh) in [(0.0, h.y + 0.055, h.x * 2.0 + 0.30, 0.13), (-h.x - 0.06, 0.0, 0.12, h.y * 2.0), (h.x + 0.06, 0.0, 0.12, h.y * 2.0)] {
        plate(&mut m, bw, bh, 0.015, 0.20, 0.014, at(w + Vec3::new(x, y, 0.0)), cream);
    }
    plate(&mut m, h.x * 2.0 + 0.36, 0.085, 0.02, 0.36, 0.018, at(w + Vec3::new(0.0, -h.y - 0.035, 0.06)), cream);

    // slates, in rows, not one of them quite level
    let half = (FRONT - BACK) * 0.5;
    let mid = (FRONT + BACK) * 0.5;
    let rise = RIDGE - EAVES;
    let slope = (rise / half).atan();
    let long = half.hypot(rise) + 0.42;
    let mut d = Dice::new(9);
    for s in [1.0f32, -1.0] {
        let down = Quat::from_rotation_y(if s > 0.0 { 0.0 } else { PI }) * Quat::from_rotation_x(slope - PI * 0.5);
        let rows = 9;
        for r in 0..rows {
            // from the ridge down
            let y = long * (r as f32 + 0.5) / rows as f32;
            let on = Vec3::new(0.0, RIDGE + 0.05, mid) + Vec3::new(0.0, -slope.sin() * y, slope.cos() * y * s) + Vec3::new(0.0, slope.cos(), slope.sin() * s) * 0.02;
            let n = 13;
            let wide = (RIGHT - LEFT + 0.56) / n as f32;
            for i in 0..n {
                let x = LEFT - 0.28 + wide * (i as f32 + 0.5) + if r % 2 == 0 { 0.0 } else { wide * 0.24 };
                let c = tone(slate, d.range(0.90, 1.10));
                let tf = Transform::from_translation(on + Vec3::X * (x.clamp(LEFT - 0.28 + wide * 0.5, RIGHT + 0.28 - wide * 0.5) + 0.0) + Vec3::Y * d.range(-0.006, 0.010))
                    .with_rotation(down * turn_x(-3.6) * turn_z(d.range(-1.6, 1.6)));
                m.add_extrude(&card(wide * 0.985, long / rows as f32 * 1.22, 0.05), 0.045, 0.010, tf, c);
            }
        }
        // the board under their edge
        let foot = Vec3::new((LEFT + RIGHT) * 0.5, RIDGE - slope.sin() * long - 0.03, mid + s * slope.cos() * (long - 0.10));
        plate(&mut m, RIGHT - LEFT + 0.50, 0.16, 0.02, 0.05, 0.012, at(foot), cream);
        // and under that, the dark
        let (a, b) = (Vec3::new(0.0, RIDGE - 0.03, mid), foot + Vec3::Y * 0.05);
        let v = [Vec3::new(LEFT - 0.24, a.y, a.z), Vec3::new(LEFT - 0.24, b.y, b.z), Vec3::new(RIGHT + 0.24, b.y, b.z), Vec3::new(RIGHT + 0.24, a.y, a.z)];
        let v = if s > 0.0 { [v[3], v[2], v[1], v[0]] } else { v };
        m.add_quad(v, tone(cream, 0.72));
    }
    m.add_tube(&[Vec3::new(LEFT - 0.30, RIDGE + 0.07, mid), Vec3::new(RIGHT + 0.30, RIDGE + 0.07, mid)], &[0.085, 0.085], 8, Transform::IDENTITY, tone(slate, 0.82));

    // a chimney somebody built on a Sunday
    let pot = Vec3::new(3.15, RIDGE + 0.20, mid - 0.35);
    for (y, a, b) in [(-0.65f32, 0.62f32, 0.62f32), (-0.05, 0.60, 0.60), (0.33, 0.74, 0.74)] {
        let h = if y > 0.2 { 0.14 } else { 0.64 };
        m.add_pillow(Vec3::new(a * 0.5, h * 0.5, b * 0.5), 9.0, 3, at(pot + Vec3::Y * y), if y > 0.2 { p.lit(0xCDBfA6) } else { p.lit(0xD9BE92) });
    }
    m.add_lathe(&[(0.13, 0.0), (0.15, 0.03), (0.12, 0.28), (0.15, 0.33), (0.11, 0.33), (0.09, 0.02)], 12, at(pot + Vec3::Y * 0.38), p.lit(0xE0A060));

    // the dish. It was a wok; the pole was a broom; what sits in the middle of it is a tea strainer
    let foot = Vec3::new(0.62, RIDGE - 0.10, mid + 0.35);
    strut(&mut m, foot, foot + Vec3::new(0.05, 1.18, 0.05), 0.032, p.lit(WOOD));
    for (a, b) in [(Vec3::new(-0.42, -0.36, 0.20), 0.78f32), (Vec3::new(0.46, -0.36, 0.20), 0.70)] {
        strut(&mut m, foot + a, foot + Vec3::new(0.04, b, 0.04), 0.012, iron);
    }
    let dish = Transform::from_translation(foot + Vec3::new(0.06, 1.24, 0.10)).with_rotation(turn_y(-16.0) * turn_x(52.0));
    let bowl: Vec<(f32, f32)> = (0..=9).map(|i| i as f32 / 9.0).map(|t| (0.62 * t, 0.24 * t * t)).collect();
    let mut round: Vec<(f32, f32)> = bowl.iter().map(|(r, y)| (*r, y - 0.030)).collect();
    round.push((0.655, 0.235));
    round.extend(bowl.iter().rev());
    let k = m.mark();
    m.add_lathe(&round, 26, dish, p.lit(0x49547A));
    // (forty years of frying have polished the inside)
    m.paint_since(k, |q, n, c| if n.dot(dish.rotation * Vec3::Y) > 0.55 { c.lerp(v3(p.lit(0xAEB9DC)), 0.75 - 0.4 * wobble(q * 9.0).abs()) } else { c });
    m.add_tube(&[dish.transform_point(Vec3::new(0.60, 0.22, 0.0)), dish.transform_point(Vec3::new(0.98, 0.33, 0.0)), dish.transform_point(Vec3::new(1.20, 0.35, 0.0))], &[0.030, 0.036, 0.042], 8, Transform::IDENTITY, p.lit(WOOD));
    strut(&mut m, dish.transform_point(Vec3::Y * 0.01), dish.transform_point(Vec3::Y * 0.50), 0.014, p.lit(BRASS));
    m.add_ball(Vec3::new(0.085, 0.060, 0.085), 12, 8, dish * at(Vec3::Y * 0.52), p.lit(BRASS));
    m.add_torus(0.088, 0.012, 14, 6, dish * at(Vec3::Y * 0.50), p.lit(0xE9EDF8));
    // the wire goes down the roof and in at the kitchen, held by two clothes pegs
    cable(&mut m, &[dish.transform_point(Vec3::Y * -0.03), foot + Vec3::new(0.25, 0.30, 0.5), Vec3::new(1.25, EAVES + 0.42, FRONT - 0.15), Vec3::new(1.42, EAVES - 0.05, FRONT + 0.40), Vec3::new(1.52, EAVES - 0.40, FRONT + 0.05), Vec3::new(1.60, w.y + 0.42, FRONT + 0.06)], 0.013, iron);

    // four boots by the door, for somebody with four feet, in the order in which he takes them off
    for (i, (x, z, turn)) in [(-1.34, 0.42, 14.0), (-1.20, 0.44, -6.0), (-1.33, 0.22, 4.0), (-1.17, 0.20, 24.0)].into_iter().enumerate() {
        let tf = put(x, -0.01, z, turn_y(turn)) * if i == 3 { put(0.0, 0.045, 0.0, turn_z(88.0)) } else { Transform::IDENTITY };
        let c = p.lit(0xFFD23C);
        m.add_lathe(&[(0.0, 0.0), (0.042, 0.0), (0.045, 0.02), (0.040, 0.10), (0.047, 0.13), (0.047, 0.145), (0.036, 0.145), (0.034, 0.05), (0.0, 0.05)], 12, tf, c);
        m.add_ball(Vec3::new(0.038, 0.030, 0.052), 10, 6, tf * at(Vec3::new(0.0, 0.028, 0.038)), c);
    }
    // a pot on the other side of the step, with something in it that is doing its best
    m.add_lathe(&[(0.0, 0.0), (0.13, 0.0), (0.17, 0.22), (0.19, 0.22), (0.19, 0.28), (0.15, 0.28), (0.14, 0.22), (0.0, 0.22)], 16, at(Vec3::new(1.36, -0.03, 0.34)), p.lit(0xD98E52));
    ground_shade(&mut m, 0, 0.30, 0.16);
    m
}

/// What one sees of the kitchen from the garden: three walls, a floor, a dresser and a table with a
/// mission control on it. (Seen from the inside, so nobody asks it whether it is shut.)
pub fn kitchen(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (x0, x1, z1, top) = ROOM;
    let z0 = FRONT - THICK;
    let (paper, stripe) = (p.lit(0xF2C877), v3(p.lit(0xE9B35E)));
    // the walls look in
    let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    let k = m.mark();
    let n = 14;
    for i in 0..n {
        let (a, b) = (x0 + (x1 - x0) * i as f32 / n as f32, x0 + (x1 - x0) * (i + 1) as f32 / n as f32);
        m.add_quad([v(a, FLOOR, z1), v(b, FLOOR, z1), v(b, top, z1), v(a, top, z1)], paper);
    }
    m.paint_faces_since(k, |q, _, c| if (q.x * 5.4).sin() > 0.1 { stripe } else { c });
    m.add_quad([v(x0, FLOOR, z0), v(x0, FLOOR, z1), v(x0, top, z1), v(x0, top, z0)], p.lit(0xE4AE62));
    m.add_quad([v(x1, FLOOR, z1), v(x1, FLOOR, z0), v(x1, top, z0), v(x1, top, z1)], p.lit(0xE4AE62));
    m.add_quad([v(x0, top, z1), v(x1, top, z1), v(x1, top, z0), v(x0, top, z0)], p.lit(0xF6E2B8));
    // the inside of the front wall, as far as one sees of it round the frame
    let (cream, wood, dark, brass) = (p.lit(CREAM), p.lit(WOOD), p.lit(0x7C4F2C), p.lit(BRASS));
    for i in 0..8 {
        for j in 0..8 {
            let s = Vec2::new((x1 - x0) / 8.0, (z0 - z1) / 8.0);
            let (a, b) = (x0 + s.x * i as f32, z0 - s.y * j as f32);
            m.add_quad([v(a, FLOOR, b), v(a + s.x, FLOOR, b), v(a + s.x, FLOOR, b - s.y), v(a, FLOOR, b - s.y)], if (i + j) % 2 == 0 { p.lit(0xF3E7CE) } else { p.lit(0x6FAF9A) });
        }
    }
    // along the back: cupboards, and a shelf of jars with labels nobody can read from here
    for i in 0..3 {
        let x = x0 + 0.55 + i as f32 * 1.0;
        plate(&mut m, 0.96, 0.80, 0.02, 0.50, 0.015, at(v(x, FLOOR + 0.42, z1 + 0.27)), p.lit(0x59A892));
        plate(&mut m, 0.78, 0.60, 0.02, 0.52, 0.008, at(v(x, FLOOR + 0.42, z1 + 0.275)), p.lit(0x6DBBA4));
        m.add_ball(Vec3::splat(0.028), 8, 6, at(v(x + 0.28, FLOOR + 0.52, z1 + 0.56)), brass);
    }
    plate(&mut m, 3.06, 0.07, 0.02, 0.58, 0.015, at(v((x0 + x1) * 0.5, FLOOR + 0.87, z1 + 0.29)), wood);
    plate(&mut m, 2.0, 0.05, 0.01, 0.24, 0.01, at(v(x0 + 1.9, 1.94, z1 + 0.13)), wood);
    for (i, (c, r, h)) in [(0xF7D9A0, 0.085, 0.20), (0x8FC7E8, 0.075, 0.26), (0xF0EDE2, 0.095, 0.17), (0xB6DB8A, 0.07, 0.22), (0xF0B7CF, 0.085, 0.19), (0xF7D9A0, 0.07, 0.25)].into_iter().enumerate() {
        let tf = at(v(x0 + 1.05 + i as f32 * 0.30, 1.965, z1 + 0.13));
        m.add_lathe(&[(0.0, 0.0), (r, 0.0), (r, h * 0.8), (r * 0.8, h * 0.88), (r * 0.86, h), (0.0, h)], 12, tf, p.lit(c));
        plate(&mut m, r * 1.2, h * 0.36, 0.01, 0.01, 0.0, tf * at(Vec3::new(0.0, h * 0.42, r)), cream);
    }
    // a map on the wall: five pins and a piece of string
    let map = v(x0 + 1.32, 1.46, z1 + 0.02);
    plate(&mut m, 1.02, 0.66, 0.01, 0.02, 0.0, Transform::from_translation(map).with_rotation(turn_z(-1.6)), p.lit(0x2E4A7C));
    let pins = [(-0.40, -0.18), (-0.20, 0.12), (0.02, -0.08), (0.20, 0.16), (0.40, 0.02)];
    for (i, (x, y)) in pins.into_iter().enumerate() {
        let c = [0xBFC3E4, 0xF0A05A, 0x9A86D8, 0xF4CADC, 0xE4F7FF][i];
        m.add_cylinder(0.050, 0.014, 14, Transform::from_translation(map + v(x, y, 0.016)).with_rotation(turn_x(90.0)), p.lit(c));
        if i > 0 {
            let (a, b) = (pins[i - 1], (x, y));
            strut(&mut m, map + v(a.0, a.1, 0.03), map + v(b.0, b.1, 0.03), 0.005, p.lit(0xFFE9A8));
        }
    }
    // the calendar. One day has a ring round it
    let cal = v(x1 - 0.62, 1.52, z1 + 0.02);
    plate(&mut m, 0.46, 0.56, 0.01, 0.02, 0.0, at(cal), p.lit(0xFFFDF4));
    plate(&mut m, 0.46, 0.15, 0.01, 0.024, 0.0, at(cal + Vec3::Y * 0.21), p.lit(0x59A892));
    for i in 0..5 {
        for j in 0..3 {
            plate(&mut m, 0.040, 0.034, 0.006, 0.026, 0.0, at(cal + v(-0.16 + i as f32 * 0.08, 0.07 - j as f32 * 0.09, 0.0)), p.lit(0xC9C2B4));
        }
    }
    m.add_torus(0.045, 0.008, 16, 5, Transform::from_translation(cal + v(-0.08, -0.02, 0.018)).with_rotation(turn_x(90.0)), p.lit(0x3569C8));

    // her table: a door that was left over, on two trestles, and on it a mission control
    let desk = v(2.30, FLOOR + 0.70, -2.42);
    plate(&mut m, 1.86, 0.72, 0.03, 0.055, 0.012, Transform::from_translation(desk).with_rotation(turn_x(-90.0)), wood);
    for x in [-0.78f32, 0.78] {
        for z in [-0.24f32, 0.24] {
            strut(&mut m, desk + v(x, -0.02, z * 0.5), desk + v(x * 1.02, -0.70, z), 0.026, dark);
        }
    }
    // a wireless out of three others; a biscuit tin with two dials; a toaster with an antenna
    m.add_pillow(Vec3::new(0.36, 0.22, 0.13), 6.0, 5, at(desk + v(0.02, 0.25, -0.18)), p.lit(0x57CCB2));
    m.add_pillow(Vec3::new(0.15, 0.15, 0.02), 4.0, 3, at(desk + v(-0.14, 0.25, -0.05)), p.lit(0x2B3350));
    for i in 0..5 {
        plate(&mut m, 0.25, 0.010, 0.0, 0.012, 0.0, at(desk + v(-0.14, 0.17 + i as f32 * 0.04, -0.028)), p.lit(0x8E97B8));
    }
    for (x, y) in [(0.16, 0.18), (0.27, 0.18)] {
        m.add_cylinder(0.034, 0.03, 12, Transform::from_translation(desk + v(x, y, -0.045)).with_rotation(turn_x(90.0)), brass);
    }
    m.add_pillow(Vec3::new(0.19, 0.13, 0.13), 7.0, 4, at(desk + v(0.62, 0.16, -0.17)), p.lit(0xC9D2E6));
    for (x, s) in [(0.55, 1.0), (0.69, -1.0)] {
        strut(&mut m, desk + v(x, 0.28, -0.17), desk + v(x + 0.05 * s, 0.62, -0.17), 0.008, p.lit(0xE9EDF8));
        m.add_ball(Vec3::splat(0.02), 8, 6, at(desk + v(x + 0.05 * s, 0.63, -0.17)), brass);
    }
    m.add_lathe(&[(0.0, 0.0), (0.16, 0.0), (0.16, 0.17), (0.17, 0.17), (0.17, 0.22), (0.0, 0.23)], 18, at(desk + v(-0.62, 0.03, -0.18)), p.lit(0x8C6BC8));
    for s in [-1.0f32, 1.0] {
        m.add_cylinder(0.040, 0.02, 12, Transform::from_translation(desk + v(-0.62 + s * 0.055, 0.12, -0.02)).with_rotation(turn_x(90.0)), cream);
    }
    // a heap of forms, stapled; and tea
    for i in 0..6 {
        plate(&mut m, 0.24, 0.32, 0.005, 0.016, 0.0, put(desk.x - 0.42, desk.y + 0.045 + i as f32 * 0.017, desk.z + 0.14, turn_y(i as f32 * 7.0 - 16.0) * turn_x(-90.0)), tone(p.lit(0xFFFDF4), 0.96 + 0.02 * (i % 3) as f32));
    }
    m.add_lathe(&[(0.0, 0.0), (0.048, 0.0), (0.056, 0.02), (0.056, 0.11), (0.049, 0.11), (0.047, 0.09), (0.0, 0.09)], 14, at(desk + v(0.62, 0.03, 0.16)), p.lit(0xF68FB6));
    m.add_torus(0.030, 0.009, 14, 6, put(desk.x + 0.68, desk.y + 0.085, desk.z + 0.16, turn_x(90.0)), p.lit(0xF68FB6));
    // the microphone, on a stand that was a ladle
    cable(&mut m, &[desk + v(0.13, 0.03, 0.02), desk + v(0.13, 0.16, 0.03), desk + v(0.09, 0.27, 0.10)], 0.012, p.lit(0xC9D2E6));
    m.add_lathe(&[(0.050, 0.0), (0.09, 0.0), (0.09, 0.02), (0.0, 0.035)], 14, at(desk + v(0.13, 0.03, 0.02)), dark);
    m.add_capsule(0.038, 0.04, Transform::from_translation(desk + v(0.08, 0.30, 0.13)).with_rotation(turn_x(58.0)), p.lit(0x2B3350));

    // the arm of the lamp comes from the shelf
    m.add_tube(&through(&[v(LAMP.x - 0.42, 1.94, z1 + 0.10), v(LAMP.x - 0.36, 2.22, z1 + 0.35), v(LAMP.x - 0.08, 2.16, LAMP.z - 0.14), LAMP + Vec3::Y * 0.16], 5), &[0.018; 16], 7, Transform::IDENTITY, p.lit(IRON));
    let shade = Transform::from_translation(LAMP).with_rotation(turn_z(12.0));
    m.add_lathe(&[(0.21, -0.10), (0.205, -0.07), (0.12, 0.07), (0.06, 0.13), (0.0, 0.14)], 20, shade, p.lit(0xF6B73C));

    // what his box stands on: a chest of drawers, where one sees it from the garden
    let on = v(TANK.x, (FLOOR + TANK.y) * 0.5 - 0.05, TANK.z);
    m.add_pillow(Vec3::new(0.56, (TANK.y - FLOOR) * 0.5 - 0.06, 0.44), 9.0, 3, at(on), p.lit(0x9C6A3C));
    for (y, k) in [(0.18f32, 1.0f32), (-0.16, 1.0)] {
        plate(&mut m, 0.72, 0.26, 0.02, 0.05, 0.010, Transform::from_translation(on + v(-0.56, y, 0.0)).with_rotation(turn_y(-90.0)), p.lit(0xB98350));
        m.add_ball(Vec3::splat(0.026 * k), 8, 6, at(on + v(-0.60, y, 0.0)), brass);
    }
    // the photograph next to it, framed: the shiny thing he likes. It is a certificate
    plate(&mut m, 0.30, 0.24, 0.01, 0.03, 0.008, Transform::from_translation(v(x1 - 0.03, 1.86, TANK.z)).with_rotation(turn_y(-90.0)), brass);
    plate(&mut m, 0.23, 0.17, 0.005, 0.034, 0.0, Transform::from_translation(v(x1 - 0.03, 1.86, TANK.z)).with_rotation(turn_y(-90.0)), p.lit(0xFFFDF4));
    m
}

/// The lights of it: the bulb, the inside of its shade, two valves in the wireless.
pub fn kitchen_lights(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let shade = Transform::from_translation(LAMP).with_rotation(turn_z(12.0));
    m.add_lathe(&[(0.0, 0.05), (0.11, 0.03), (0.195, -0.09)], 20, shade, p.glow(0xFFC766, Glow::Steady));
    m.add_ball(Vec3::new(0.058, 0.070, 0.058), 12, 8, shade * at(Vec3::Y * -0.045), p.glow(0xFFF6DA, Glow::Steady));
    let desk = Vec3::new(2.30, FLOOR + 0.70, -2.42);
    plate(&mut m, 0.16, 0.055, 0.01, 0.012, 0.0, at(desk + Vec3::new(0.215, 0.32, -0.045)), p.glow(0xFFC45A, Glow::Breathe));
    m.add_ball(Vec3::splat(0.016), 8, 6, at(desk + Vec3::new(0.62, 0.19, -0.03)), p.glow(0x9CF0B0, Glow::Steady));
    m
}

/// One half of the window: a pane with its bars, its middle at the origin. (Glass is a line of light
/// on nothing: `streak`.)
pub fn sash(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (w, h) = (HALF.x * 2.0 + 0.02, HALF.y + 0.03);
    let c = p.lit(0xFFFDF4);
    for (x, y, bw, bh) in [(0.0, h * 0.5 - 0.025, w, 0.05), (0.0, -h * 0.5 + 0.025, w, 0.05), (-w * 0.5 + 0.025, 0.0, 0.05, h - 0.08), (w * 0.5 - 0.025, 0.0, 0.05, h - 0.08), (0.0, 0.0, 0.030, h - 0.08)] {
        plate(&mut m, bw, bh, 0.008, 0.045, 0.008, at(Vec3::new(x, y, 0.0)), c);
    }
    m
}

/// The evening, lying on a pane in two strokes. `LightMaterial`.
pub fn streak(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let h = HALF.y * 0.5 - 0.03;
    for (x, w) in [(-0.42f32, 0.075f32), (-0.22, 0.03), (0.34, 0.055)] {
        let o = [Vec3::new(x - w, -h, 0.0), Vec3::new(x + w, -h, 0.0), Vec3::new(x + w + 0.20, h, 0.0), Vec3::new(x - w + 0.20, h, 0.0)];
        m.push(&o, &[Vec3::Z; 4], &[0, 1, 2, 0, 2, 3], Transform::IDENTITY, p.glow(0xFFE9C4, Glow::Steady).with_alpha(0.16));
    }
    m
}

// ---- round about

/// Which way each big limb of the tree goes, from its fork, and how big the cloud of leaves on it is.
const CROWN: [(Vec3, f32); 9] = [
    (Vec3::new(0.0, 5.25, 0.0), 1.55),
    (Vec3::new(1.55, 4.55, 0.35), 1.30),
    (Vec3::new(-1.45, 4.70, 0.25), 1.35),
    (Vec3::new(0.30, 4.45, -1.45), 1.30),
    (Vec3::new(-0.35, 4.35, 1.40), 1.20),
    (Vec3::new(2.35, 3.95, -0.45), 0.95),
    (Vec3::new(-2.30, 4.05, -0.55), 0.95),
    (Vec3::new(0.85, 5.95, -0.55), 1.05),
    (Vec3::new(-0.75, 6.05, 0.35), 0.95),
];
/// The bough the swing hangs from: where, and how high.
pub const BOUGH: Vec3 = Vec3::new(1.62, 3.10, 0.62);

/// The wood of it. (The leaves are the wind's: [`leaves`].)
pub fn oak(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (bark, light) = (p.lit(0x8A6242), v3(p.lit(0xB28A60)));
    let k = m.mark();
    let trunk = through(&[Vec3::new(0.05, -0.5, 0.0), Vec3::new(0.0, 0.5, 0.0), Vec3::new(-0.10, 1.6, 0.05), Vec3::new(0.02, 2.7, 0.0), Vec3::new(0.05, 4.2, 0.0)], 5);
    let r: Vec<f32> = (0..trunk.len()).map(|i| i as f32 / (trunk.len() - 1) as f32).map(|t| 0.46 - 0.30 * t + 0.42 * (1.0 - t * 5.0).max(0.0).powi(2)).collect();
    m.add_tube(&trunk, &r, 14, Transform::IDENTITY, bark);
    for i in 0..5 {
        let a = i as f32 * 1.27 + 0.4;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        m.add_tube(&[Vec3::Y * 0.34 + out * 0.22, out * 0.62 + Vec3::Y * 0.05, out * 1.02 - Vec3::Y * 0.22], &[0.20, 0.14, 0.05], 8, Transform::IDENTITY, bark);
    }
    for (c, r) in CROWN.iter().skip(1).take(6) {
        let from = Vec3::new(0.0, 2.35 + r * 0.2, 0.0);
        m.add_tube(&through(&[from, from.lerp(*c, 0.55) - Vec3::Y * 0.12, *c - Vec3::Y * 0.2], 4), &[0.17, 0.155, 0.14, 0.13, 0.115, 0.10, 0.09, 0.08, 0.07], 8, Transform::IDENTITY, bark);
    }
    m.add_tube(&through(&[Vec3::new(0.0, 2.45, 0.0), Vec3::new(0.75, 2.95, 0.28), BOUGH + Vec3::Y * 0.02, Vec3::new(2.35, 3.35, 0.9)], 4), &[0.19, 0.18, 0.165, 0.15, 0.14, 0.13, 0.12, 0.11, 0.10, 0.09, 0.08, 0.07, 0.05], 9, Transform::IDENTITY, bark);
    m.paint_since(k, |q, n, c| if (q.y * 3.1 + 5.0 * q.x.atan2(q.z)).sin() * (q.y * 1.3).cos() > 0.72 { c * 0.80 } else { c.lerp(light, n.y.max(0.0) * 0.5) });
    // a heart in the bark, with nothing in it: whoever cut it had not made up his mind about the letters
    let heart: Vec<Vec3> = (0..=20).map(|i| i as f32 / 20.0 * TAU).map(|a| Vec3::new(0.16 * a.sin().powi(3), 0.010 * (13.0 * a.cos() - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos()), 0.0)).collect();
    m.add_tube(&heart, &vec![0.013; heart.len()], 5, put(-0.08, 1.42, 0.40, turn_x(-2.0)), p.lit(0xE8CFA0));
    ground_shade(&mut m, 0, 0.5, 0.25);
    m
}

/// Leaves by the cloud: three tones, light on top, a few that hang out of it.
pub fn leaves(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(31);
    let (deep, mid, high) = (v3(p.lit(0x3E8A48)), v3(p.lit(0x64B050)), v3(p.lit(0xA8D964)));
    for (i, (c, r)) in CROWN.iter().enumerate() {
        let k = m.mark();
        m.add_ellipsoid(Vec3::new(*r, r * 0.80, *r), 4, at(*c), Color::WHITE);
        m.deform_since(k, |q| {
            let v = q - *c;
            *c + v * (1.0 + 0.10 * wobble(q * 3.4 + Vec3::splat(i as f32)) + 0.05 * wobble(q * 8.0))
        });
        m.paint_faces_since(k, |q, n, _| {
            let t = n.y * 0.62 + (q.y - 4.8) * 0.16 + 0.30 * wobble(q * 4.6);
            if t > 0.42 { high } else if t > -0.12 { mid } else { deep }
        });
        for _ in 0..16 {
            let v = d.dir();
            let at0 = *c + v * Vec3::new(*r, r * 0.8, *r) * 1.02;
            let s = d.range(0.10, 0.19);
            let q = Quat::from_rotation_arc(Vec3::Z, (v + Vec3::Y * 0.3).normalize()) * turn_z(d.range(0.0, 360.0));
            let c = Color::linear_rgb(mid.x, mid.y, mid.z);
            m.add_ball(Vec3::new(s * 0.55, s, s * 0.14), 6, 4, Transform::from_translation(at0).with_rotation(q), tone(c, d.range(0.85, 1.3)));
        }
    }
    m
}

/// How much a leaf gives (`breeze::mesh`): the further out the more.
pub fn leaf_gives(q: Vec3) -> Vec2 {
    let out = (q - Vec3::Y * 3.6).length();
    Vec2::new(0.016 * (out - 0.8).clamp(0.0, 3.0), q.x * 0.9 + q.y * 0.6)
}

/// The swing, from the bough down. Somebody very small has been helped into it: there is a cushion,
/// and a bar across the front.
pub fn swing(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let long = BOUGH.y - 0.62;
    for x in [-0.30f32, 0.30] {
        strut(&mut m, Vec3::new(x, 0.02, 0.0), Vec3::new(x, -long, 0.0), 0.017, p.lit(0xE8D5A8));
        m.add_torus(0.13, 0.022, 12, 6, put(x, 0.0, 0.0, turn_z(90.0)), p.lit(0xE8D5A8));
        m.add_ball(Vec3::splat(0.036), 8, 6, at(Vec3::new(x, -long - 0.05, 0.0)), p.lit(0xE8D5A8));
    }
    plate(&mut m, 0.78, 0.26, 0.03, 0.05, 0.012, put(0.0, -long, 0.0, turn_x(-90.0)), p.lit(0xD9A566));
    m.add_pillow(Vec3::new(0.22, 0.045, 0.11), 3.0, 4, at(Vec3::new(0.0, -long + 0.06, 0.0)), p.lit(0x8FC7E8));
    strut(&mut m, Vec3::new(-0.30, -long + 0.24, 0.10), Vec3::new(0.30, -long + 0.24, 0.10), 0.014, p.lit(WOOD));
    for x in [-0.30f32, 0.30] {
        strut(&mut m, Vec3::new(x, -long + 0.24, 0.0), Vec3::new(x, -long + 0.24, 0.10), 0.012, p.lit(WOOD));
    }
    m
}

/// How far the two posts of the line stand either side of the middle, and how high the line is.
pub const LINE: (f32, f32) = (2.75, 1.98);

/// Two posts and what is between them that the wind does not move.
pub fn posts(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let wood = p.lit(0xC49A68);
    for s in [-1.0f32, 1.0] {
        let (x, y) = (s * LINE.0, LINE.1);
        m.add_tube(&[Vec3::new(x + s * 0.06, -0.5, 0.0), Vec3::new(x, y + 0.14, 0.0)], &[0.065, 0.052], 9, Transform::IDENTITY, wood);
        m.add_tube(&[Vec3::new(x, y + 0.03, -0.34), Vec3::new(x, y + 0.03, 0.34)], &[0.036, 0.036], 8, Transform::IDENTITY, wood);
        strut(&mut m, Vec3::new(x + s * 0.02, y, 0.0), Vec3::new(x + s * 0.95, -0.35, 0.0), 0.010, p.lit(0xE8D5A8));
    }
    // the basket under it, with more to come
    let b = at(Vec3::new(1.95, -0.05, 0.62));
    m.add_lathe(&[(0.0, 0.0), (0.24, 0.0), (0.33, 0.26), (0.36, 0.26), (0.36, 0.31), (0.30, 0.31), (0.24, 0.10), (0.0, 0.10)], 18, b, p.lit(0xD9A95C));
    m.add_ellipsoid(Vec3::new(0.25, 0.14, 0.22), 2, b * at(Vec3::Y * 0.26), p.lit(0xFFF8EA));
    m.add_ellipsoid(Vec3::new(0.13, 0.10, 0.14), 2, b * at(Vec3::new(0.12, 0.34, 0.03)), p.lit(0x8FC7E8));
    ground_shade(&mut m, 0, 0.3, 0.2);
    m
}

/// What hangs on it, from left to right: a sheet with stars, two very large socks, a jersey with a
/// hole for a shell in the back and four sleeves, and a tea towel. `y` is how far below the line.
pub fn washing(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let sag = |x: f32| LINE.1 - 0.16 * (1.0 - (x / LINE.0).powi(2));
    let line: Vec<Vec3> = (0..=22).map(|i| (i as f32 / 11.0 - 1.0) * LINE.0).map(|x| Vec3::new(x, sag(x), 0.0)).collect();
    m.add_tube(&line, &vec![0.010; line.len()], 5, Transform::IDENTITY, p.lit(0xF7EFD8));
    let peg = |m: &mut MeshData, x: f32| m.add_box(Vec3::new(0.035, 0.11, 0.045), at(Vec3::new(x, sag(x) - 0.012, 0.0)), p.lit(0xE0A85A));
    // the sheet
    let blue = p.lit(0x8DB4EE);
    let (x0, wide, long) = (-2.42f32, 1.62f32, 1.28f32);
    let fold = |x: f32, v: f32| 0.055 * (x * 9.0 + 0.6).sin() * (0.35 + 0.65 * v) + 0.03 * (x * 17.0).sin() * v;
    m.add_sheet((22, 12), Transform::IDENTITY, blue, blue, |u, v| {
        let x = x0 + wide * u;
        Vec3::new(x, sag(x) - long * (1.0 - v) - 0.01, fold(x, 1.0 - v))
    });
    let star = |r: f32| -> Vec<Vec2> { (0..10).map(|i| (i as f32 / 10.0 * TAU, if i % 2 == 0 { r } else { r * 0.46 })).map(|(a, r)| Vec2::new(-a.sin(), a.cos()) * r).collect() };
    for (i, (u, v)) in [(0.16, 0.24), (0.44, 0.50), (0.76, 0.22), (0.26, 0.76), (0.66, 0.80), (0.90, 0.56)].into_iter().enumerate() {
        let x = x0 + wide * u;
        for s in [1.0f32, -1.0] {
            // (sewn on: it lies the way the cloth does there)
            let lean = -((fold(x + 0.04, v) - fold(x - 0.04, v)) / 0.08).atan().to_degrees();
            let tf = put(x, sag(x) - long * v, fold(x, v) + s * 0.016, turn_y(lean + if s > 0.0 { 0.0 } else { 180.0 }) * turn_z(i as f32 * 21.0));
            m.add_extrude(&star(0.085), 0.010, 0.0, tf, p.lit(0xFFF6D2));
        }
    }
    for x in [x0 + 0.05, x0 + wide * 0.5, x0 + wide - 0.05] {
        peg(&mut m, x);
    }
    // socks. He takes a large size
    for (i, x) in [-0.44f32, -0.02].into_iter().enumerate() {
        let y = sag(x);
        let c = if i == 0 { p.lit(0xF6B73C) } else { p.lit(0x7CC8A4) };
        let path = through(&[Vec3::new(x, y - 0.01, 0.0), Vec3::new(x + 0.01, y - 0.26, 0.01), Vec3::new(x + 0.03, y - 0.42, 0.02), Vec3::new(x + 0.18, y - 0.50, 0.03), Vec3::new(x + 0.27, y - 0.49, 0.03)], 3);
        let k = m.mark();
        m.add_tube(&path, &(0..path.len()).map(|j| 0.078 + 0.012 * (j as f32 * 0.7).sin()).collect::<Vec<_>>(), 10, Transform::IDENTITY, c);
        m.paint_since(k, |q, _, c| if ((y - q.y) * 24.0).sin() > 0.35 && y - q.y < 0.40 { v3(p.lit(0xFFF8EA)) } else { c });
        peg(&mut m, x);
    }
    // the jersey: somebody knitted it for somebody with four arms and a shell
    let x = 0.86;
    let y = sag(x);
    let knit = p.lit(0x6BBE7C);
    let k = m.mark();
    m.add_pillow(Vec3::new(0.27, 0.21, 0.045), 3.4, 6, at(Vec3::new(x, y - 0.24, 0.0)), knit);
    for (sx, sy) in [(-1.0f32, 0.09f32), (1.0, 0.09), (-1.0, -0.13), (1.0, -0.13)] {
        m.add_tube(&[Vec3::new(x + sx * 0.20, y - 0.24 + sy, 0.0), Vec3::new(x + sx * 0.36, y - 0.33 + sy, 0.01), Vec3::new(x + sx * 0.40, y - 0.42 + sy, 0.01)], &[0.055, 0.052, 0.056], 8, Transform::IDENTITY, knit);
    }
    m.paint_since(k, |q, _, c| if ((q.y - y) * 40.0).sin() > 0.55 { v3(p.lit(0xF5ECDA)) } else { c });
    for s in [-0.16, 0.16] {
        peg(&mut m, x + s);
    }
    // and a tea towel with a rocket on it
    let (x1, w1) = (1.58f32, 0.62f32);
    let towel = p.lit(0xFFF8EA);
    m.add_sheet((10, 8), Transform::IDENTITY, towel, towel, |u, v| {
        let x = x1 + w1 * u;
        Vec3::new(x, sag(x) - 0.72 * (1.0 - v) - 0.01, 0.026 * (x * 8.0).sin() * (1.0 - v))
    });
    for s in [1.0f32, -1.0] {
        let tf = put(x1 + 0.31, sag(x1 + 0.3) - 0.40, 0.045 * s, turn_y(if s > 0.0 { 0.0 } else { 180.0 }) * turn_z(14.0));
        m.add_extrude(&[Vec2::new(-0.055, -0.14), Vec2::new(0.055, -0.14), Vec2::new(0.065, 0.02), Vec2::new(0.0, 0.18), Vec2::new(-0.065, 0.02)], 0.008, 0.0, tf, p.lit(0x3F9FD8));
        m.add_extrude(&circle(12, 0.028, 0.028), 0.012, 0.0, tf * at(Vec3::Y * 0.02), p.lit(0xFFD257));
    }
    for x in [x1 + 0.04, x1 + w1 - 0.04] {
        peg(&mut m, x);
    }
    m
}

/// The lower something hangs the more it gives.
pub fn washing_gives(q: Vec3) -> Vec2 {
    let down = (LINE.1 - 0.16 - q.y).max(0.0);
    Vec2::new(0.010 + 0.085 * down.min(1.4), q.x * 1.1)
}

/// Five pickets, a gate, five pickets. The gate has a latch.
pub fn fence(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let white = p.lit(WHITE);
    let mut d = Dice::new(17);
    let picket = |h: f32| vec![Vec2::new(-0.055, 0.0), Vec2::new(0.055, 0.0), Vec2::new(0.055, h - 0.07), Vec2::new(0.0, h), Vec2::new(-0.055, h - 0.07)];
    for s in [-1.0f32, 1.0] {
        for i in 0..6 {
            let x = s * (0.72 + i as f32 * 0.215);
            m.add_extrude(&picket(0.86 + d.range(-0.025, 0.025) + 0.24), 0.035, 0.010, put(x, -0.24 - 0.012 * (i * i) as f32 * 0.3, 0.0, turn_z(d.range(-2.4, 2.4))), white);
        }
        for y in [0.24, 0.58] {
            m.add_box(Vec3::new(1.24, 0.075, 0.03), put(s * 1.24, y - 0.02, -0.035, turn_z(-s * 0.9)), tone(white, 0.94));
        }
        m.add_box(Vec3::new(0.10, 1.32, 0.10), at(Vec3::new(s * 0.60, 0.34, -0.01)), white);
        m.add_ball(Vec3::splat(0.075), 12, 8, at(Vec3::new(s * 0.60, 1.05, -0.01)), white);
    }
    ground_shade(&mut m, 0, 0.3, 0.2);
    m
}

/// The gate, from its hinges.
pub fn gate(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let white = p.lit(WHITE);
    for i in 0..5 {
        let x = 0.13 + i as f32 * 0.205;
        let h = 0.78 + 0.05 * ((i as f32 - 2.0).abs() - 1.0);
        m.add_extrude(&[Vec2::new(-0.055, 0.0), Vec2::new(0.055, 0.0), Vec2::new(0.055, h - 0.07), Vec2::new(0.0, h), Vec2::new(-0.055, h - 0.07)], 0.035, 0.010, at(Vec3::new(x, 0.06, 0.0)), white);
    }
    for y in [0.22, 0.60] {
        m.add_box(Vec3::new(1.02, 0.07, 0.03), at(Vec3::new(0.54, y, -0.035)), tone(white, 0.94));
    }
    let mut z = MeshData::new();
    z.add_box(Vec3::new(1.02, 0.06, 0.025), Transform::IDENTITY, tone(white, 0.94));
    m.append(&z, put(0.54, 0.41, -0.035, turn_z(21.0)));
    m.add_box(Vec3::new(0.13, 0.035, 0.04), at(Vec3::new(1.03, 0.52, 0.03)), p.lit(BRASS));
    m
}

/// Where they live: a straw hive on a stool, with a doorstep.
pub fn hive(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    for (x, z) in [(-0.24, -0.20), (0.24, -0.20), (-0.24, 0.20), (0.24, 0.20)] {
        strut(&mut m, Vec3::new(x * 1.2, -0.25, z * 1.2), Vec3::new(x, 0.48, z), 0.030, p.lit(WOOD));
    }
    plate(&mut m, 0.86, 0.78, 0.05, 0.05, 0.012, put(0.0, 0.50, 0.03, turn_x(-90.0)), p.lit(0xC49A68));
    let straw = p.lit(0xEFC25E);
    for i in 0..8 {
        let t = i as f32 / 8.0;
        let r = 0.33 * (1.0 - t.powf(2.4)).max(0.05).sqrt();
        m.add_torus(r, 0.052, 22, 8, at(Vec3::new(0.0, 0.57 + i as f32 * 0.075, 0.0)), if i % 2 == 0 { straw } else { tone(straw, 0.90) });
    }
    m.add_lathe(&[(0.0, 0.0), (0.31, 0.0), (0.30, 0.30), (0.20, 0.52), (0.07, 0.62), (0.0, 0.64)], 18, at(Vec3::Y * 0.54), tone(straw, 0.84));
    m.add_extrude(&circle(14, 0.075, 0.062), 0.03, 0.0, at(Vec3::new(0.0, 0.62, 0.375)), p.lit(0x3A2A20));
    m.add_ball(Vec3::splat(0.05), 10, 7, at(Vec3::Y * 1.21), straw);
    ground_shade(&mut m, 0, 0.3, 0.2);
    m
}

/// A bee, a good deal larger than one.
pub fn bee(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let k = m.mark();
    m.add_ball(Vec3::new(0.042, 0.040, 0.060), 12, 9, Transform::IDENTITY, p.lit(0xFFC93C));
    m.paint_since(k, |q, _, c| if q.z > 0.036 || (q.z * 105.0).sin() < -0.25 { v3(p.lit(0x3A2E33)) } else { c });
    for s in [-1.0f32, 1.0] {
        m.add_ball(Vec3::new(0.050, 0.006, 0.026), 8, 5, put(s * 0.050, 0.045, -0.005, turn_z(s * 24.0) * turn_y(s * -18.0)), p.lit(0xF4FBFF));
        m.add_ball(Vec3::splat(0.011), 6, 4, at(Vec3::new(s * 0.020, 0.014, 0.053)), p.lit(0xFFFFFF));
    }
    m
}

/// A bed with six strawberry plants in it, a sign with a drawing on it, and on one of them a stalk
/// where a strawberry was.
pub fn bed(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let soil = p.lit(0x7A5638);
    m.add_pillow(Vec3::new(1.10, 0.13, 0.58), 5.0, 6, at(Vec3::Y * 0.0), soil);
    let mut d = Dice::new(5);
    for i in 0..6 {
        let c = Vec3::new(-0.74 + (i % 3) as f32 * 0.74, 0.12, if i < 3 { -0.25 } else { 0.25 });
        for j in 0..7 {
            let a = j as f32 * 0.9 + i as f32;
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let q = Quat::from_rotation_y(-a) * turn_z(26.0);
            m.add_ball(Vec3::new(0.105, 0.012, 0.070), 8, 5, Transform::from_translation(c + out * 0.13 + Vec3::Y * d.range(0.06, 0.12)).with_rotation(q), if j % 2 == 0 { p.lit(0x4E9A50) } else { p.lit(0x6DB65A) });
        }
        // in flower still, all but one
        if i != 4 {
            for j in 0..2 {
                let a = j as f32 * 2.6 + i as f32 * 1.4;
                let q = c + Vec3::new(a.cos() * 0.12, 0.20, a.sin() * 0.12);
                m.add_ball(Vec3::new(0.034, 0.012, 0.034), 8, 5, at(q), p.lit(0xFFFFFF));
                m.add_ball(Vec3::splat(0.013), 6, 4, at(q + Vec3::Y * 0.010), p.lit(0xFFD257));
            }
        } else {
            cable(&mut m, &[c + Vec3::Y * 0.05, c + Vec3::new(0.05, 0.24, 0.04), c + Vec3::new(0.14, 0.22, 0.08)], 0.008, p.lit(0x6DB65A));
        }
    }
    strut(&mut m, Vec3::new(1.02, -0.1, 0.30), Vec3::new(1.02, 0.46, 0.30), 0.018, p.lit(WOOD));
    plate(&mut m, 0.30, 0.22, 0.02, 0.025, 0.006, put(1.02, 0.50, 0.32, turn_z(-5.0)), p.lit(0xF5ECDA));
    m.add_extrude(&[Vec2::new(0.0, -0.075), Vec2::new(0.055, 0.0), Vec2::new(0.045, 0.045), Vec2::new(-0.045, 0.045), Vec2::new(-0.055, 0.0)], 0.030, 0.0, put(1.02, 0.49, 0.325, turn_z(-5.0)), p.lit(0xF0A8C4));
    // a very small watering can
    let can = put(-1.42, 0.0, 0.35, turn_y(30.0));
    m.add_lathe(&[(0.0, 0.0), (0.10, 0.0), (0.10, 0.17), (0.085, 0.18), (0.0, 0.17)], 14, can, p.lit(0x7FB6D8));
    m.add_tube(&[can.transform_point(Vec3::new(0.08, 0.05, 0.0)), can.transform_point(Vec3::new(0.25, 0.20, 0.0))], &[0.022, 0.014], 7, Transform::IDENTITY, p.lit(0x7FB6D8));
    m.add_torus(0.075, 0.010, 14, 6, can * put(-0.08, 0.13, 0.0, turn_x(90.0)), p.lit(0x7FB6D8));
    ground_shade(&mut m, 0, 0.12, 0.12);
    m
}

/// A stone to tread on.
pub fn flagstone(p: &Paints, size: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    stone(&mut m, Vec3::new(0.40 * size, 0.09, 0.32 * size), 9, 0.35, seed, at(Vec3::Y * -0.045), p.rock(0xC2BDD0));
    m
}

// ---- the grass

/// One tuft: `n` blades leaning out of one place. The tips are lighter than the feet.
pub fn tuft(m: &mut MeshData, p: &[Vec3; 3], tf: Transform, n: usize, high: f32, d: &mut Dice) {
    for i in 0..n {
        let a = (i as f32 + d.unit()) / n as f32 * TAU;
        let (h, lean, w) = (high * d.range(0.65, 1.15), d.range(0.10, 0.42), high * 0.055 + 0.006);
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        let from = out * d.range(0.0, 0.10);
        let (mid, tip) = (from + out * lean * h * 0.35 + Vec3::Y * h * 0.55, from + out * lean * h + Vec3::Y * h);
        let c = p[1].lerp(p[2], d.unit() * 0.6);
        let v = [from - side * w - Vec3::Y * 0.03, from + side * w - Vec3::Y * 0.03, mid + side * w * 0.75, mid - side * w * 0.75, tip];
        let up = (out * 0.35 + Vec3::Y).normalize();
        let k = m.mark();
        let tris = [0u32, 1, 2, 0, 2, 3, 3, 2, 4];
        m.push(&v, &[up; 5], &tris, tf, Color::linear_rgb(c.x, c.y, c.z));
        let foot = p[0];
        // (from the foot up)
        let base = tf.translation;
        let along = tf.rotation * Vec3::Y;
        m.paint_since(k, |q, _, c| foot.lerp(c, ((q - base).dot(along) / h).clamp(0.0, 1.0) * 0.8 + 0.2));
    }
}

/// The three greens a blade goes through.
pub fn greens(p: &Paints) -> [Vec3; 3] {
    [v3(p.lit(0x6E9E3E)), v3(p.lit(0xA3C14C)), v3(p.lit(0xEBE389))]
}

/// Everything that can be walked round, for whoever checks that nobody can look into it.
pub fn sheet(p: &Paints) -> Vec<(&'static str, MeshData)> {
    vec![
        ("house", cottage(p)),
        ("oak", oak(p)),
        ("leaves", leaves(p)),
        ("swing", swing(p)),
        ("posts of the line", posts(p)),
        ("washing", washing(p)),
        ("fence", fence(p)),
        ("gate", gate(p)),
        ("hive", hive(p)),
        ("strawberry bed", bed(p)),
        ("bee", bee(p)),
    ]
}

/// A cloud: a heap of soft balls with a flat bottom, lit from below and behind as clouds are at this
/// hour. `long` metres from end to end.
pub fn cloud(p: &Paints, long: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed * 7 + 3);
    let n = 7 + (seed % 3) as usize;
    for i in 0..n {
        let x = (i as f32 + 0.5) / n as f32 * 2.0 - 1.0;
        let r = long * (0.10 + 0.13 * (1.0 - x * x)) * d.range(0.80, 1.25);
        let c = Vec3::new(x * long * 0.5, r * 0.45, d.range(-0.10, 0.10) * long);
        m.add_ellipsoid(Vec3::new(r * 1.15, r * 0.92, r), 3, at(c), Color::WHITE);
        if i % 2 == 0 {
            m.add_ellipsoid(Vec3::splat(r * 0.62), 3, at(c + Vec3::new(d.range(-0.6, 0.6) * r, r * 0.78, d.range(-0.4, 0.4) * r)), Color::WHITE);
        }
    }
    m.deform_since(0, |q| if q.y < 0.0 { Vec3::new(q.x, q.y * 0.12, q.z) } else { q });
    let (top, low) = (v3(p.lit(0xFFF9F0)), v3(p.lit(0xF7C9A4)));
    m.paint_since(0, |q, n, _| low.lerp(top, (0.55 + 0.45 * n.y + q.y / (long * 0.5)).clamp(0.0, 1.0)));
    m
}

/// A small far world, painted: what it is known by, and nothing else. Its radius is 1.
pub fn far_world(p: &Paints, i: usize) -> MeshData {
    let mut m = MeshData::new();
    let (a, b, c) = [(0xC9CBE6, 0x9A9CC6, 0xEDEEFF), (0xE79A5C, 0xB8633E, 0xF7C894), (0x8A76C8, 0x54468E, 0xC0A8F0), (0xF7CFE0, 0xE59CC0, 0xFFF0F6), (0xD6F1FF, 0x9FD2F2, 0xFFFFFF)][i % 5];
    m.add_sphere(1.0, 4, Transform::IDENTITY, p.lit(a));
    let (b, c) = (v3(p.lit(b)), v3(p.lit(c)));
    let at0 = Vec3::splat(i as f32 * 3.7);
    m.paint_faces_since(0, |q, _, col| {
        let w = wobble(q * 3.1 + at0) + 0.4 * wobble(q * 7.0 - at0);
        if w > 0.52 { b } else if w < -0.62 { c } else { col }
    });
    if i == 0 {
        // (somebody's ship is still up there)
        m.add_cone(0.07, 0.16, 8, Transform::from_translation(Vec3::new(0.35, 0.9, 0.25).normalize() * 1.05).with_rotation(turn_z(-28.0)), p.lit(0xF6B73C));
    }
    let _ = mix;
    m
}

/// The ring he gave it: `n` bodies and their dust, round a world of radius 1.
pub fn far_ring(p: &Paints, i: usize, n: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(i as u32 * 13 + 5);
    let tints = [0xFFD257, 0x7FE0C8, 0xF59AC6, 0x9CC4FF, 0xC8F08A];
    // ever so thin, and thicker the more there are
    let much = (n as f32 / 600.0).clamp(0.25, 1.0);
    for k in 0..(40.0 + 90.0 * much) as u32 {
        let (a, r) = (d.range(0.0, TAU), 1.45 + 0.55 * d.unit().sqrt() * (0.4 + 0.6 * much));
        let s = d.range(0.018, 0.045);
        let c = p.lit(tints[(k as usize * 7 + i) % 5]);
        m.add_ball(Vec3::new(s * 1.4, s, s * 1.4), 6, 4, at(Vec3::new(a.cos() * r, d.range(-0.02, 0.02), a.sin() * r)), c);
    }
    m
}
