//! What the scenery is modelled with: paints picked by how they look in the sun, and a few
//! shapes a level above `meshkit` (cut stones, crystals, strata, struts).
//!
//! Every model stands on y = 0, faces +Z and is in metres. A colour is chosen as it should
//! look on this world in full sun; the paint that does it is solved for, so nobody has to
//! guess what a yellow sun and a blue shade will do to it.

use crate::meshkit::{at, MeshData};
pub use crate::meshkit::on_squircle;
use bevy::prelude::*;

/// How a part that makes its own light behaves. It rides in the paint's alpha, so a whole
/// region of the world stays one mesh with one material (`scenery.wgsl` reads it back).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glow {
    Steady = 9,
    /// On for a moment every couple of seconds: somebody left it running.
    Blink = 8,
    /// A flame.
    Flicker = 7,
    /// In and out, like something asleep.
    Breathe = 6,
    /// Two of these in the dark are eyes: they shut now and then.
    Eye = 5,
}

/// The alphas of rock: broken colour, and dust lying on whatever faces up; and rock that is
/// painted in level bands of strata as well, by how high above the datum it stands, so every
/// arch on Mars is cut through the same beds. (Alpha 1 is paint as it came out of the tin.)
const ROCK: f32 = 0.3;
const BANDED: f32 = 0.4;
/// ...and of a mark on the ground, which is as dark as the ground is by night, and which the ink
/// and whatever is painted over it (`bits.wgsl`) take for ground.
pub const MARK: f32 = 0.2;

/// A world's paints.
pub struct Paints {
    /// Light on a white surface facing the sun, and the way back from a picture to the light
    /// that makes it (`toon::scene_color`).
    daylight: Vec3,
    scene: Box<dyn Fn(Vec3) -> Vec3 + Send + Sync>,
    /// What the ground here breaks into (0xRRGGBB).
    rubble: u32,
}

impl Paints {
    pub fn new(daylight: Vec3, rubble: u32, scene: impl Fn(Vec3) -> Vec3 + Send + Sync + 'static) -> Self {
        Self { daylight, scene: Box::new(scene), rubble }
    }
    /// The light a white surface facing the sun sends back.
    pub fn white(&self) -> Vec3 {
        self.daylight
    }
    /// The paint that looks like 0xRRGGBB in full sun (as near as white paint can get).
    pub fn lit(&self, hex: u32) -> Color {
        let v = ((self.scene)(rgb(hex)) / self.daylight).clamp(Vec3::ZERO, Vec3::ONE);
        Color::linear_rgb(v.x, v.y, v.z)
    }
    /// Whatever a thing knocked out of the ground when it landed: this world's own stone, so the
    /// same thing belongs on all of them.
    pub fn rubble(&self) -> Color {
        self.lit(self.rubble)
    }
    /// `lit`, but it has been lying out here for longer than anybody.
    pub fn rock(&self, hex: u32) -> Color {
        self.lit(hex).with_alpha(ROCK)
    }
    /// Banded rock, `shade` times as bright as the beds are.
    pub fn banded(&self, shade: f32) -> Color {
        Color::linear_rgba(shade, shade, shade, BANDED)
    }
    /// A light that looks like 0xRRGGBB, day or night.
    pub fn glow(&self, hex: u32, how: Glow) -> Color {
        self.glow_of(rgb(hex), how)
    }
    /// The same, for a colour that is not up to us (a palette's).
    pub fn glow_of(&self, look: Vec3, how: Glow) -> Color {
        let v = (self.scene)(look);
        Color::linear_rgba(v.x, v.y, v.z, how as i32 as f32 * 0.1)
    }
}

pub fn rgb(hex: u32) -> Vec3 {
    let l = Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8).to_linear();
    Vec3::new(l.red, l.green, l.blue)
}

pub fn v3(c: Color) -> Vec3 {
    let l = c.to_linear();
    Vec3::new(l.red, l.green, l.blue)
}

/// Shape noise that is the same on every run: which way a stone is cut, not where it lies.
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453) | 1)
    }
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
    pub fn dir(&mut self) -> Vec3 {
        let (z, a) = (self.range(-1.0, 1.0), self.range(0.0, std::f32::consts::TAU));
        let r = (1.0 - z * z).max(0.0).sqrt();
        Vec3::new(r * a.cos(), z, r * a.sin())
    }
}

/// A cheap wobble in about -1..1, for crinkles and torn edges.
pub fn wobble(p: Vec3) -> f32 {
    ((p.x * 1.7 + p.y * 0.9 + 1.3).sin() + (p.y * 2.3 - p.z * 1.1 + 4.1).sin() + (p.z * 1.9 + p.x * 1.3 + 2.2).sin()) / 2.4
}

pub fn turn_y(deg: f32) -> Quat {
    Quat::from_rotation_y(deg.to_radians())
}
pub fn turn_x(deg: f32) -> Quat {
    Quat::from_rotation_x(deg.to_radians())
}
pub fn turn_z(deg: f32) -> Quat {
    Quat::from_rotation_z(deg.to_radians())
}
/// Placed at a point and turned.
pub fn put(x: f32, y: f32, z: f32, q: Quat) -> Transform {
    Transform::from_xyz(x, y, z).with_rotation(q)
}

/// A rod between two points.
pub fn strut(m: &mut MeshData, a: Vec3, b: Vec3, r: f32, c: Color) {
    if r < 0.05 {
        // too thin for anybody to see how it ends, and there are hundreds
        m.add_cylinder(r, a.distance(b), 6, Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, (b - a).normalize_or(Vec3::Y))), c);
    } else {
        m.add_tube(&[a, b], &[r, r], 7, Transform::IDENTITY, c);
    }
}

/// A cable or a bent pipe: a smooth curve through `via`.
pub fn cable(m: &mut MeshData, via: &[Vec3], r: f32, c: Color) {
    let path = through(via, 5);
    let radii = vec![r; path.len()];
    m.add_tube(&path, &radii, 6, Transform::IDENTITY, c);
}

/// A smooth curve through points, `n` steps between each pair.
pub fn through(via: &[Vec3], n: usize) -> Vec<Vec3> {
    let p = |i: isize| via[i.clamp(0, via.len() as isize - 1) as usize];
    let mut out = Vec::new();
    for i in 0..via.len() as isize - 1 {
        for k in 0..n {
            let t = k as f32 / n as f32;
            let (a, b, c, d) = (p(i - 1), p(i), p(i + 1), p(i + 2));
            out.push(0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t));
        }
    }
    out.push(p(via.len() as isize - 1));
    out
}

pub fn circle(n: usize, rx: f32, ry: f32) -> Vec<Vec2> {
    (0..n).map(|i| (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| Vec2::new(c * rx, s * ry)).collect()
}

/// An outline for the other side: `side` -1 flips it left to right (and keeps it winding the
/// same way round).
pub fn mirrored(outline: &[Vec2], side: f32) -> Vec<Vec2> {
    let mut v: Vec<Vec2> = outline.iter().map(|q| Vec2::new(q.x * side, q.y)).collect();
    if side < 0.0 {
        v.reverse();
    }
    v
}

/// A rectangle with its corners cut round.
pub fn card(w: f32, h: f32, r: f32) -> Vec<Vec2> {
    let mut out = Vec::new();
    for (k, (sx, sy)) in [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)].into_iter().enumerate() {
        for i in 0..3 {
            let a = (k as f32 - 1.0 + i as f32 / 2.0) * std::f32::consts::FRAC_PI_2;
            out.push(Vec2::new(sx * (w * 0.5 - r) + r * a.cos(), sy * (h * 0.5 - r) + r * a.sin()));
        }
    }
    out
}

/// A stone: `cuts` flat faces struck round a lump, every edge worn off, each face a slightly
/// different shade and the worn edges paler. `radii` are its half extents; `deep` is how far in
/// the nearest faces go (0.8 a pebble, 0.6 a shard). A pebble's edges are left as they fell: a
/// worn one is three times the triangles, for a line nobody will see.
pub fn stone(m: &mut MeshData, radii: Vec3, cuts: usize, deep: f32, seed: u32, tf: Transform, c: Color) {
    let mut d = Dice::new(seed);
    // spread round it, or two cuts fall together and a whole side stays a wall
    let faces: Vec<(Vec3, f32, f32)> = (0..cuts.max(6))
        .map(|i| {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / cuts.max(6) as f32;
            let a = i as f32 * 2.399 + d.range(-0.4, 0.4);
            let r = (1.0 - y * y).sqrt();
            ((Vec3::new(r * a.cos(), y, r * a.sin()) + d.dir() * 0.30).normalize(), d.range(deep, 1.0), d.range(-0.13, 0.13))
        })
        .collect();
    let wear = if radii.max_element() > 0.3 { 0.075 } else { 0.0 };
    struck(m, &faces, wear, |q| tf.transform_point(q * radii), tf.rotation, radii, c);
}

/// The solid inside a set of planes (normal, distance, shade) about the origin, with its edges
/// worn by `wear`, put in place by `place`.
fn struck(m: &mut MeshData, faces: &[(Vec3, f32, f32)], wear: f32, place: impl Fn(Vec3) -> Vec3, turn: Quat, radii: Vec3, c: Color) {
    // each face's outline: a big square on its plane, cut down by all the others
    let mut corners: Vec<Vec3> = Vec::new();
    let mut outlines: Vec<Vec<usize>> = Vec::new();
    for (i, (n, h, _)) in faces.iter().enumerate() {
        let u = n.any_orthonormal_vector();
        let v = n.cross(u);
        let mut poly: Vec<Vec3> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().map(|(a, b)| *n * *h + u * *a * 4.0 + v * *b * 4.0).collect();
        for (j, (nj, hj, _)) in faces.iter().enumerate() {
            if j == i {
                continue;
            }
            let mut cut = Vec::with_capacity(poly.len() + 1);
            for k in 0..poly.len() {
                let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
                let (da, db) = (a.dot(*nj) - hj, b.dot(*nj) - hj);
                if da <= 0.0 {
                    cut.push(a);
                }
                if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
                    cut.push(a + (b - a) * (da / (da - db)));
                }
            }
            poly = cut;
        }
        let mut out: Vec<usize> = Vec::new();
        for q in poly {
            let id = corners.iter().position(|w| w.distance_squared(q) < 1e-5).unwrap_or_else(|| {
                corners.push(q);
                corners.len() - 1
            });
            if out.last() != Some(&id) && out.first() != Some(&id) {
                out.push(id);
            }
        }
        outlines.push(if out.len() >= 3 { out } else { Vec::new() });
    }
    // every corner of every face drawn in from its edges by the wear
    let worn: Vec<Vec<Vec3>> = outlines
        .iter()
        .map(|o| {
            let mid = o.iter().map(|i| corners[*i]).sum::<Vec3>() / o.len().max(1) as f32;
            let near = (0..o.len())
                .map(|k| {
                    let (a, b) = (corners[o[k]], corners[o[(k + 1) % o.len()]]);
                    (mid - a).cross((b - a).normalize_or_zero()).length()
                })
                .fold(f32::INFINITY, f32::min);
            let k = if wear > 0.0 { (wear / near.max(1e-3)).clamp(0.05, 0.5) } else { 0.0 };
            o.iter().map(|i| corners[*i].lerp(mid, k)).collect()
        })
        .collect();
    let normal = |f: usize| (turn * (faces[f].0 / radii)).normalize();
    let base = c.to_linear();
    let shade = |k: f32| Color::linear_rgba(base.red * k, base.green * k, base.blue * k, base.alpha);
    let mut put = |pts: Vec<(Vec3, usize)>, k: f32| {
        if pts.len() < 3 {
            return;
        }
        let v: Vec<Vec3> = pts.iter().map(|(q, _)| place(*q)).collect();
        let n: Vec<Vec3> = pts.iter().map(|(_, f)| normal(*f)).collect();
        // whichever way round faces out
        let out = (v[1] - v[0]).cross(v[2] - v[0]).dot(n.iter().sum::<Vec3>()) > 0.0;
        let tris: Vec<u32> = (1..v.len() as u32 - 1).flat_map(|i| if out { [0, i, i + 1] } else { [0, i + 1, i] }).collect();
        m.push(&v, &n, &tris, Transform::IDENTITY, shade(k));
    };
    for (f, o) in outlines.iter().enumerate() {
        put(worn[f].iter().map(|q| (*q, f)).collect(), 1.0 + faces[f].2 + 0.10 * normal(f).y);
        if wear == 0.0 {
            continue;
        }
        for k in 0..o.len() {
            let (a, b) = (o[k], o[(k + 1) % o.len()]);
            // the worn edge this face shares with the one across it (drawn once, by the lower)
            let across = outlines.iter().enumerate().skip(f + 1).find_map(|(g, o)| (0..o.len()).find(|i| o[*i] == b && o[(*i + 1) % o.len()] == a).map(|i| (g, i)));
            if let Some((g, i)) = across {
                let w = &worn[g];
                put(vec![(worn[f][k], f), (worn[f][(k + 1) % o.len()], f), (w[i], g), (w[(i + 1) % w.len()], g)], 1.17);
            }
        }
    }
    for id in 0..if wear > 0.0 { corners.len() } else { 0 } {
        // and the little face left where three or more of them met
        let mut round: Vec<(Vec3, usize)> = outlines.iter().enumerate().filter_map(|(f, o)| o.iter().position(|i| *i == id).map(|k| (worn[f][k], f))).collect();
        if round.len() < 3 {
            continue;
        }
        let mid = round.iter().map(|(q, _)| *q).sum::<Vec3>() / round.len() as f32;
        let axis = round.iter().map(|(_, f)| faces[*f].0).sum::<Vec3>().normalize_or(Vec3::Y);
        let u = axis.any_orthonormal_vector();
        let v = axis.cross(u);
        round.sort_by(|a, b| {
            let ang = |q: Vec3| (q - mid).dot(v).atan2((q - mid).dot(u));
            ang(a.0).total_cmp(&ang(b.0))
        });
        put(round, 1.17);
    }
}

/// Darken the foot of everything since `mark`, where the ground keeps the light off it.
pub fn ground_shade(m: &mut MeshData, mark: usize, up_to: f32, by: f32) {
    m.paint_since(mark, |p, _, c| c * (1.0 - by * (1.0 - (p.y / up_to).clamp(0.0, 1.0)).powi(2)));
}

/// A six-sided crystal along +Y with a point on it, `r` thick and `h` long, `c` at the root
/// running to `tip`.
pub fn crystal(m: &mut MeshData, r: f32, h: f32, tf: Transform, c: Color, tip: Color) {
    let hex = circle(6, r, r);
    let k = m.mark();
    // two lengths of prism: the shaft, and the point drawn in to almost nothing
    m.add_extrude(&hex, h * 0.72, 0.0, put(0.0, h * 0.36, 0.0, turn_x(-90.0)), c);
    m.deform_since(k, |p| Vec3::new(p.x * (0.72 + 0.28 * p.y / (h * 0.72)), p.y, p.z * (0.72 + 0.28 * p.y / (h * 0.72))));
    let k2 = m.mark();
    m.add_extrude(&hex, h * 0.28, 0.0, put(0.0, h * 0.86, 0.0, turn_x(-90.0)), c);
    m.deform_since(k2, |p| {
        let t = ((p.y - h * 0.72) / (h * 0.28)).clamp(0.0, 1.0);
        Vec3::new(p.x * (1.0 - 0.94 * t) + r * 0.2 * t, p.y, p.z * (1.0 - 0.94 * t))
    });
    let (a, b) = (v3(c), v3(tip));
    m.paint_since(k, |p, n, _| {
        let t = (p.y / h).clamp(0.0, 1.0);
        // every face its own share of the light inside
        a.lerp(b, t * t * t) * (0.80 + 0.20 * (n.x * 2.0 + n.z * 5.0).sin())
    });
    m.deform_since(k, |p| tf.transform_point(p));
}

/// A natural arch: `span` metres between the middles of its feet, which stand at
/// x = +-span/2, `rise` to the underside of its crown, about `thick` through. Returns the mark
/// it starts at, for painting.
pub fn archway(m: &mut MeshData, span: f32, rise: f32, thick: f32, seed: u32, c: Color) -> usize {
    let mut d = Dice::new(seed);
    let lean = d.range(-0.5, 0.5);
    let s = seed as f32;
    let n = 14;
    let path: Vec<Vec3> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let a = std::f32::consts::PI * t;
            let up = a.sin().max(0.0);
            let y = up.powf(0.72) * (rise + thick * 0.5) - 0.7 * (1.0 - up).powi(3);
            Vec3::new(-a.cos() * (span * 0.5) + 0.35 * (t * 9.0 + s).sin() * up, y, lean * up + 0.25 * (t * 7.0 + s * 2.0).sin())
        })
        .collect();
    // thick at the foot, thinnest off to one side of the crown
    let radii: Vec<f32> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            thick * (0.62 + 0.75 * ((t - 0.56) * 2.0).abs().powf(1.7)) * (1.0 + 0.12 * (t * 23.0 + s).sin())
        })
        .collect();
    let k = m.mark();
    m.add_tube(&path, &radii, 12, Transform::IDENTITY, c);
    m.deform_since(k, |q| q + Vec3::new(wobble(q * 0.9 + Vec3::splat(s)), wobble(q.zxy() * 1.1), wobble(q.yzx() * 0.8 + Vec3::splat(3.0))) * thick * 0.22);
    k
}

/// What has come off an arch, round its feet.
pub fn rubble(m: &mut MeshData, span: f32, seed: u32, c: Color) {
    let mut d = Dice::new(seed * 31 + 7);
    for i in 0..4 {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let r = d.range(0.25, 0.6);
        let (x, z) = (side * (span * 0.5 + d.range(-0.9, 1.1)), d.range(-1.5, 1.5));
        stone(m, Vec3::new(r, r * 0.7, r * 0.9), 9, 0.68, seed * 11 + i, put(x, r * 0.3, z, turn_y(d.range(0.0, 360.0))), c);
    }
}

/// The turtle, as everything of Milo's has it stencilled somewhere: a shell, a head, four feet,
/// lying in the XY plane and facing +Z.
pub fn turtle_badge(m: &mut MeshData, r: f32, tf: Transform, shell: Color, skin: Color, line: Color) {
    let k = m.mark();
    m.add_extrude(&circle(8, 0.20 * r, 0.25 * r), 0.05 * r, 0.015 * r, at(Vec3::new(0.0, 0.74 * r, 0.0)), skin);
    for (x, y) in [(0.55, 0.42), (-0.55, 0.42), (0.50, -0.46), (-0.50, -0.46)] {
        m.add_extrude(&circle(7, 0.17 * r, 0.21 * r), 0.05 * r, 0.015 * r, put(x * r, y * r, 0.0, turn_z(-x * 70.0)), skin);
    }
    m.add_extrude(&circle(14, 0.56 * r, 0.62 * r), 0.09 * r, 0.03 * r, Transform::IDENTITY, shell);
    m.add_extrude(&circle(6, 0.24 * r, 0.24 * r), 0.02 * r, 0.0, at(Vec3::new(0.0, 0.0, 0.05 * r)), line);
    m.deform_since(k, |p| tf.transform_point(p));
}
