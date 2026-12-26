//! What somebody left lying about on their marble: blocks, crayons, a top, windmills, and four
//! blocks with a letter on each. Toys have the sizes of toys, and he has the size of a crumb.
//!
//! Every model stands on y = 0, faces +Z and is in metres (`scenery::kit`). What of it moves (the
//! windmills' vanes, the top) is hung beside it (`hang`), because what stands still is baked into the
//! world's few big meshes.

use crate::content::planets::PlanetKind;
use crate::meshkit::{at, MeshData};
use crate::planet::CurrentPlanet;
use crate::scenery::kit::{circle, put, turn_x, turn_y, turn_z, v3, Dice, Paints};
use crate::scenery::plan::{Item, Plan, What};
use crate::scenery::{mesh, Tins};
use crate::sphere;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The paints in this toy box. No red and no orange: those two belong to whatever is about to hurt.
const LEMON: u32 = 0xFFD02E;
const SKY: u32 = 0x55BDF4;
const MINT: u32 = 0x55CFA0;
const VIOLET: u32 = 0x8C6CEB;
const CREAM: u32 = 0xFFF3DC;
const PLUM: u32 = 0x5B2F78;
const BOX: [u32; 4] = [LEMON, SKY, MINT, VIOLET];

/// The four that lie about, in the order they were dropped. (Nobody says a word about it.)
pub const LETTERS: [char; 4] = ['K', 'O', 'N', 'B'];

/// A stroke of a letter, as a slat laid flat on the face of a block: from, to, how wide.
fn slat(m: &mut MeshData, a: Vec2, b: Vec2, wide: f32, deep: f32, tf: Transform, c: Color) {
    let way = (b - a).normalize_or(Vec2::X);
    let side = Vec2::new(-way.y, way.x) * wide * 0.5;
    m.add_extrude(&[a - side, b - side, b + side, a + side], deep, deep * 0.22, tf, c);
}

/// A bent one: part of an ellipse round `mid`, from one angle to another, in one piece: whoever draws
/// round it (the ink) finds no joints in it.
fn bow(m: &mut MeshData, mid: Vec2, (rx, ry): (f32, f32), (from, to): (f32, f32), wide: f32, deep: f32, tf: Transform, c: Color) {
    let n = (((to - from).abs() / TAU) * 30.0).ceil().max(3.0) as usize;
    let (h, d, cut) = (wide * 0.5, deep * 0.5, deep * 0.2);
    // its cut, from the back of the outside round the front to the back of the inside
    let cuts = [(h, -d), (h, d - cut), (h - cut, d), (cut - h, d), (-h, d - cut), (-h, -d)];
    for w in cuts.windows(2) {
        let (p, q) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
        let along = (q - p).normalize_or(Vec2::Y);
        let (mut at, mut looks) = (Vec::new(), Vec::new());
        for i in 0..=n {
            let a = from + (to - from) * i as f32 / n as f32;
            let out = Vec2::new(a.cos() * ry, a.sin() * rx).normalize_or(Vec2::X);
            for e in [p, q] {
                at.push((mid + Vec2::new(a.cos() * (rx + e.x), a.sin() * (ry + e.x))).extend(e.y));
                looks.push((out * along.y).extend(-along.x));
            }
        }
        let tris: Vec<u32> = (0..n as u32).flat_map(|i| [2 * i, 2 * i + 2, 2 * i + 3, 2 * i, 2 * i + 3, 2 * i + 1]).collect();
        m.push(&at, &looks, &tris, tf, c);
    }
}

/// A letter `s` high, its front toward +Z, standing round the middle of the face it is on.
fn letter(m: &mut MeshData, which: char, s: f32, tf: Transform, c: Color) {
    let (h, w) = (s * 0.5, s * 0.36);
    let (thick, deep) = (s * 0.21, s * 0.12);
    let v = |x: f32, y: f32| Vec2::new(x * w, y * h);
    let half = |m: &mut MeshData, mid: Vec2, rx: f32, ry: f32| bow(m, mid, (rx, ry), (-FRAC_PI_2, FRAC_PI_2), thick, deep, tf, c);
    let t = thick * 0.5 / h;
    match which {
        'K' => {
            slat(m, v(-0.82, -1.0), v(-0.82, 1.0), thick, deep, tf, c);
            slat(m, v(-0.50, -0.02), v(0.78, 0.92), thick, deep, tf, c);
            slat(m, v(-0.14, 0.18), v(0.84, -0.92), thick, deep, tf, c);
        }
        'N' => {
            slat(m, v(-0.84, -1.0), v(-0.84, 1.0), thick, deep, tf, c);
            slat(m, v(0.84, -1.0), v(0.84, 1.0), thick, deep, tf, c);
            slat(m, v(-0.80, 0.90), v(0.80, -0.90), thick, deep, tf, c);
        }
        'B' => {
            slat(m, v(-0.72, -1.0), v(-0.72, 1.0), thick, deep, tf, c);
            for (y, r, wide) in [(0.5, 0.5, 0.95), (-0.5, 0.5, 1.16)] {
                half(m, v(-0.02, y), w * wide * 0.72 - thick * 0.5, h * r - thick * 0.5);
                for k in [-1.0, 1.0] {
                    slat(m, v(-0.72, y + k * (r - t)), v(0.0, y + k * (r - t)), thick, deep, tf, c);
                }
            }
        }
        _ => bow(m, Vec2::ZERO, (w - thick * 0.5, h - thick * 0.5), (0.0, TAU), thick, deep, tf, c),
    }
}

/// How a block lies where it was dropped: a little crooked, and never on the letter.
fn lie(r: f32, d: &mut Dice, lean: f32) -> Transform {
    let q = Quat::from_euler(EulerRot::YXZ, d.range(-0.3, 0.3), d.range(-lean, lean), d.range(-lean, lean));
    Transform::from_xyz(0.0, r * 0.95, 0.0).with_rotation(q)
}

/// The five sides one can see: a turn each, front first.
fn sides() -> [Quat; 5] {
    [Quat::IDENTITY, turn_y(90.0), turn_y(180.0), turn_y(270.0), turn_x(-90.0)]
}

/// The body of a block, with its painted frame let into every side one can see.
fn body(m: &mut MeshData, p: &Paints, r: f32, tf: Transform, paint: u32) {
    m.add_pillow(Vec3::splat(r), 11.0, 7, tf, p.lit(paint));
    for q in sides() {
        m.add_pillow(Vec3::new(r * 0.78, r * 0.78, r * 0.05), 11.0, 4, tf * Transform::from_rotation(q) * at(Vec3::Z * r * 0.985), p.lit(CREAM));
    }
}

/// One of the four, `s` metres along an edge.
pub fn letter_block(p: &Paints, s: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed + 11);
    let r = s * 0.5;
    let which = seed as usize % 4;
    let tf = lie(r, &mut d, 0.07);
    body(&mut m, p, r, tf, BOX[(which + 1) % 4]);
    for q in sides() {
        letter(&mut m, LETTERS[which], s * 0.56, tf * Transform::from_rotation(q) * at(Vec3::Z * r * 1.03), p.lit(BOX[(which + 1) % 4]));
    }
    m
}

/// A plain one, with a shape on it: a star, a ball, a slice. `s` metres high. The big ones have a
/// smaller one on top, which nobody has knocked over yet.
pub fn block(p: &Paints, s: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let two = seed % 3 == 0;
    let r = if two { s * 0.31 } else { s * 0.5 };
    let one = |m: &mut MeshData, d: &mut Dice, r: f32, under: Transform, n: u32| {
        let askew = turn_y(d.range(-14.0, 14.0));
        let tf = under * lie(r, d, 0.05) * Transform::from_rotation(askew);
        let paint = BOX[(seed / 3 + n) as usize % 4];
        body(m, p, r, tf, paint);
        let shape: Vec<Vec2> = match (seed / 7 + n) % 3 {
            0 => (0..10).map(|i| Vec2::from_angle(FRAC_PI_2 + i as f32 * PI / 5.0) * r * if i % 2 == 0 { 0.58 } else { 0.27 }).collect(),
            1 => circle(18, r * 0.44, r * 0.44),
            _ => (0..3).map(|i| Vec2::from_angle(FRAC_PI_2 + i as f32 * TAU / 3.0) * r * 0.58 - Vec2::Y * r * 0.08).collect(),
        };
        for q in sides() {
            m.add_extrude(&shape, r * 0.10, r * 0.03, tf * Transform::from_rotation(q) * at(Vec3::Z * r * 1.04), p.lit(paint));
        }
    };
    one(&mut m, &mut d, r, Transform::IDENTITY, 0);
    if two {
        let askew = turn_y(d.range(20.0, 60.0));
        one(&mut m, &mut d, s * 0.19, Transform::from_xyz(0.0, r * 1.94, 0.0).with_rotation(askew), 1);
    }
    m
}

/// How far a crayon leans, and which way, by its number.
fn crayon_lean(seed: u32) -> Quat {
    let mut d = Dice::new(seed + 5);
    let (a, lean) = (d.range(0.0, TAU), d.range(5.0, 14.0));
    Quat::from_axis_angle(Vec3::new(a.cos(), 0.0, a.sin()), lean.to_radians())
}

/// A crayon, stuck in like a tree by somebody who was called to lunch. `s` metres of it are out.
pub fn crayon(p: &Paints, s: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed + 2);
    let r = s * 0.088;
    let hue = [SKY, MINT, VIOLET, LEMON, 0xFF9CCB, 0x3FA7A0][seed as usize % 6];
    let (wax, dark) = (p.lit(hue), p.lit(shade(hue, 0.62)));
    let paper = p.lit(shade(hue, 0.90));
    let tf = Transform::from_xyz(0.0, -0.5, 0.0).with_rotation(crayon_lean(seed));
    let (foot, top) = (0.5, s + 0.5);
    // the paper: a hand's breadth of bare wax under it, and a point that has been used
    let sleeve = foot + s * 0.74;
    m.add_lathe(&[(0.0, 0.0), (r, 0.0), (r, sleeve + s * 0.05), (r * 0.99, sleeve + s * 0.10), (r * 0.52, top - s * 0.02), (r * 0.30, top), (0.0, top + r * 0.05)], 16, tf, wax);
    m.add_lathe(&[(0.0, foot + s * 0.12), (r * 1.09, foot + s * 0.12), (r * 1.09, sleeve), (0.0, sleeve)], 16, tf, paper);
    for y in [foot + s * 0.155, sleeve - s * 0.035] {
        m.add_lathe(&[(0.0, y - s * 0.012), (r * 1.125, y - s * 0.012), (r * 1.125, y + s * 0.012), (0.0, y + s * 0.012)], 16, tf, dark);
    }
    // what it says on it is a line that goes up and down, all the way round
    let mid = foot + s * 0.43;
    let line: Vec<Vec3> = (0..=72)
        .map(|i| {
            let a = i as f32 / 72.0 * TAU;
            // (the paper has sixteen sides, and it lies on every one of them)
            let side = TAU / 16.0;
            let flat = (side * 0.5).cos() / ((a.rem_euclid(side)) - side * 0.5).cos();
            Vec3::new(a.cos() * r * 1.092 * flat, mid + (a * 4.0).sin() * s * 0.042, a.sin() * r * 1.092 * flat)
        })
        .collect();
    m.add_tube(&line, &vec![r * 0.055; line.len()], 4, tf, dark);
    // the glass where it went in
    for k in 0..7 {
        let a = k as f32 / 7.0 * TAU + d.range(-0.25, 0.25);
        let (l, h) = (r * d.range(0.5, 1.0), r * d.range(0.5, 1.1));
        let foot = put(a.cos() * r * 1.05, 0.0, a.sin() * r * 1.05, turn_y(-a.to_degrees() + 90.0) * turn_x(38.0));
        m.add_cone(l * 0.45, h, 4, foot, p.lit(0xFFE3F1));
    }
    m
}

/// `hex`, `k` times as bright.
fn shade(hex: u32, k: f32) -> u32 {
    let c = |s: u32| (((hex >> s & 255) as f32 * k) as u32).min(255) << s;
    c(16) | c(8) | c(0)
}

/// The stick of a windmill, `s` metres of it, with a barber's stripe. The vanes are `vanes`.
pub fn windmill(p: &Paints, s: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let r = 0.020 * s + 0.03;
    m.add_lathe(&[(0.0, -0.5), (r, -0.5), (r, s), (0.0, s)], 10, Transform::IDENTITY, p.lit(CREAM));
    let hue = p.lit(BOX[seed as usize % 4]);
    let turns = 5.0;
    let line: Vec<Vec3> = (0..=60)
        .map(|i| {
            let t = i as f32 / 60.0;
            Vec3::new((t * turns * TAU).cos() * r * 0.86, t * s * 0.97, (t * turns * TAU).sin() * r * 0.86)
        })
        .collect();
    m.add_tube(&line, &vec![r * 0.36; line.len()], 4, Transform::IDENTITY, hue);
    // a plaster foot, or it would not stand on glass
    m.add_lathe(&[(0.0, 0.0), (r * 6.5, 0.0), (r * 5.6, r * 1.3), (r * 2.2, r * 2.4), (0.0, r * 2.5)], 14, Transform::IDENTITY, hue);
    m
}

/// Where its vanes sit, and how far out they reach.
fn hub(s: f32) -> (Vec3, f32) {
    (Vec3::new(0.0, s, 0.13 * s * 0.5 + 0.12), s * 0.36)
}

/// Four vanes round a button, a metre from the middle to a tip, turning about +Z: a square of paper
/// cut from its corners, every other point brought in to the middle.
pub fn vanes(p: &Paints, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let pairs = [(LEMON, CREAM), (SKY, CREAM), (0xFF9CCB, LEMON), (MINT, CREAM)][seed as usize % 4];
    for k in 0..4 {
        let turn = Transform::from_rotation(turn_z(90.0 * k as f32));
        let (a, b) = if k % 2 == 0 { pairs } else { (shade(pairs.0, 0.90), pairs.1) };
        m.add_sheet((7, 7), turn, p.lit(a), p.lit(b), |u, v| {
            // from the flat edge round to the one that is folded over to the button
            let ang = v * 1.42;
            let reach = u * (1.0 - 0.34 * v * v) * (1.0 - 0.55 * (v - 0.72).max(0.0) * 3.0 * (1.0 - u));
            Vec3::new(ang.cos() * reach, ang.sin() * reach, (v * PI * 0.62).sin() * 0.34 * u * (1.35 - u))
        });
    }
    m.add_ball(Vec3::new(0.13, 0.13, 0.10), 12, 8, at(Vec3::Z * 0.16), p.lit(PLUM));
    m.add_cylinder(0.045, 0.5, 8, put(0.0, 0.0, -0.10, turn_x(90.0)), p.lit(PLUM));
    m
}

/// A spinning top, `s` metres to its knob, standing on its point.
pub fn top(p: &Paints, s: f32) -> MeshData {
    let mut m = MeshData::new();
    let k = s / 5.0;
    let v = |r: f32, y: f32| (r * k, y * k);
    m.add_lathe(&[v(0.0, 0.0), v(0.10, 0.05), v(0.34, 0.75), v(1.25, 1.45), v(2.05, 2.02), v(2.26, 2.36), v(2.05, 2.72), v(1.30, 3.02), v(0.42, 3.24), v(0.26, 3.42), v(0.0, 3.42)], 36, Transform::IDENTITY, p.lit(CREAM));
    let (a, b, c) = (v3(p.lit(LEMON)), v3(p.lit(SKY)), v3(p.lit(CREAM)));
    m.paint_faces_since(0, |q, _, _| {
        let (r, y) = (Vec2::new(q.x, q.z).length() / k, q.y / k);
        let turn = q.z.atan2(q.x);
        // petals above, one broad band round the middle, petals below
        if (2.02..2.72).contains(&y) && r > 1.9 { a } else if (turn * 6.0).sin() > 0.0 { b } else { c }
    });
    m.add_lathe(&[v(0.0, 3.30), v(0.20, 3.30), v(0.17, 4.55), v(0.0, 4.55)], 12, Transform::IDENTITY, p.lit(CREAM));
    m.add_ball(Vec3::splat(0.36 * k), 16, 10, at(Vec3::Y * 4.72 * k), p.lit(PLUM));
    m
}

/// The sloping one out of the box of bricks, which is what it always was: a ramp. The ground under it
/// has its shape (`Shape::Wedge`); this is a skin over that. `ground` = how high it is at (x, z).
pub fn wedge(p: &Paints, (long, wide): (f32, f32), ground: impl Fn(f32, f32) -> f32) -> MeshData {
    let mut m = MeshData::new();
    let (hl, hw) = (long * 0.5, wide * 0.5);
    // how far out its shoulders come down, and then a hand's breadth straight into the glass
    let (w, e) = (crate::relief::WEDGE_SIDE, 0.10);
    let xs = [-hw - w - e, -hw - w, -hw - w * 0.5, -hw, -hw * 0.74, 0.0, hw * 0.74, hw, hw + w * 0.5, hw + w, hw + w + e];
    let mut zs: Vec<f32> = (0..=10).map(|i| -hl + long * i as f32 / 10.0).collect();
    zs.extend([hl + w * 0.5, hl + w, hl + w + e]);
    let on = |x: f32, z: f32, up: f32| Vec3::new(x, ground(x, z) + up, z);
    let at = |i: usize, j: usize| on(xs[i], zs[j], if i == 0 || i == xs.len() - 1 || j == zs.len() - 1 { -0.35 } else { 0.05 });
    let (face, line, side) = (p.lit(LEMON), p.lit(CREAM), p.lit(shade(LEMON, 0.86)));
    for i in 0..xs.len() - 1 {
        for j in 0..zs.len() - 1 {
            let mid = (xs[i] + xs[i + 1]).abs() * 0.5;
            let c = if zs[j] >= hl || mid > hw { side } else if mid > hw * 0.74 { line } else { face };
            m.add_quad([at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)], c);
        }
    }
    // three chevrons: this way up
    for k in 0..3 {
        let tip = -hl * 0.42 + long * 0.24 * k as f32;
        for s in [-1.0f32, 1.0] {
            let q = |x: f32, z: f32| on(x * s, z, 0.08);
            let (w, t) = (hw * 0.46, long * 0.07);
            let mut v = [q(0.0, tip), q(0.0, tip + t), q(w, tip + t - w * 0.7), q(w, tip - w * 0.7)];
            if s < 0.0 {
                v.reverse();
            }
            m.add_quad(v, line);
        }
    }
    m
}

/// Hundreds and thousands.
pub fn litter(p: &Paints, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    for i in 0..5 + seed % 4 {
        let (a, r) = (d.range(0.0, TAU), d.range(0.1, 1.1));
        let lie = Transform::from_xyz(a.cos() * r, 0.05, a.sin() * r).with_rotation(turn_y(d.range(0.0, 360.0)) * turn_z(90.0));
        m.add_capsule(0.05, 0.16, lie, p.lit([LEMON, SKY, 0xFFFFFF, VIOLET][(seed + i) as usize % 4]));
    }
    m
}

pub fn sheet(p: &Paints) -> Vec<(&'static str, MeshData)> {
    let mut sheet = super::train::sheet(p);
    sheet.extend([
        ("letter K", letter_block(p, 4.0, 0)),
        ("letter O", letter_block(p, 4.0, 1)),
        ("letter N", letter_block(p, 4.0, 2)),
        ("letter B", letter_block(p, 4.0, 3)),
        ("block", block(p, 2.4, 1)),
        ("two blocks", block(p, 4.0, 6)),
        ("crayon", crayon(p, 7.0, 2)),
        ("windmill", windmill(p, 4.6, 1)),
        ("top", top(p, 5.0)),
        ("sprinkles", litter(p, 3)),
    ]);
    sheet
}

// ------------------------------------------------------------------------------ what of it moves

/// The vanes of a windmill: how fast they go round, radians a second.
#[derive(Component)]
pub struct Vanes {
    spin: f32,
    turned: f32,
    /// Which way they were hung.
    hung: Quat,
}

/// The top. It has been spinning since before he came.
#[derive(Component)]
pub struct Spinner {
    stood: Quat,
    turned: f32,
}

/// Hang up what moves on this world (`scenery::furnish` asks, once its plan is there).
pub fn hang(commands: &mut Commands, root: Entity, planet: &CurrentPlanet, plan: &Plan, tins: &Tins, meshes: &mut Assets<Mesh>) {
    if planet.kind != PlanetKind::Pebble {
        return;
    }
    super::train::stand(commands, root, tins, meshes);
    let p = crate::scenery::paints(planet.kind);
    let stand = |i: &Item| Transform::from_translation(planet.surface_point(i.dir)).with_rotation(sphere::frame_quat(i.dir, -i.facing));
    for i in &plan.items {
        match i.what {
            What::Windmill => {
                let (mid, reach) = hub(i.size);
                let tf = stand(i) * at(mid).with_scale(Vec3::splat(reach));
                commands.spawn((Vanes { spin: 0.0, turned: i.seed as f32, hung: tf.rotation }, Mesh3d(meshes.add(mesh(vanes(&p, i.seed)))), MeshMaterial3d(tins.made.clone()), tf, ChildOf(root)));
            }
            What::Top => {
                let tf = stand(i);
                commands.spawn((Spinner { stood: tf.rotation, turned: 0.0 }, Mesh3d(meshes.add(mesh(top(&p, i.size)))), MeshMaterial3d(tins.made.clone()), tf, ChildOf(root)));
            }
            What::Marble => super::glass::lay(commands, root, planet, i),
            _ => {}
        }
    }
}

/// How near he has to pass for a windmill to notice (m).
const DRAUGHT: f32 = 6.5;

/// Somebody runs past, and they go round. They take their time to stop.
pub fn turn(
    time: Res<Time>,
    bodies: Query<&GlobalTransform, Or<(With<crate::player::Player>, With<crate::remote::RemoteAstronaut>)>>,
    mut was: Local<Vec<Vec3>>,
    mut vanes: Query<(&mut Vanes, &mut Transform), Without<Spinner>>,
    mut tops: Query<(&mut Spinner, &mut Transform), Without<Vanes>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let now: Vec<Vec3> = bodies.iter().map(|b| b.translation()).collect();
    let pace = |i: usize| match was.get(i) {
        Some(w) if was.len() == now.len() => (now[i].distance(*w) / dt).min(30.0),
        _ => 0.0,
    };
    for (mut v, mut tf) in &mut vanes {
        let blown = (0..now.len()).map(|i| pace(i) * (1.0 - now[i].distance(tf.translation) / DRAUGHT).max(0.0)).fold(0.0, f32::max);
        let want = 0.35 + 2.4 * blown;
        // caught at once, let go of slowly
        let rate = if want > v.spin { 7.0 } else { 0.55 };
        v.spin += (want - v.spin) * (rate * dt).min(1.0);
        v.turned = (v.turned + v.spin * dt) % TAU;
        tf.rotation = v.hung * Quat::from_rotation_z(-v.turned);
    }
    let t = time.elapsed_secs();
    for (mut s, mut tf) in &mut tops {
        s.turned = (s.turned + 5.2 * dt) % TAU;
        let lean = Quat::from_axis_angle(Vec3::new((t * 0.83).cos(), 0.0, (t * 0.83).sin()), 0.10 + 0.03 * (t * 0.31).sin());
        tf.rotation = s.stood * lean * Quat::from_rotation_y(s.turned);
    }
    *was = now;
}
