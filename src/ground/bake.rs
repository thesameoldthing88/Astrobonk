//! Turning a world's `Relief` into something to draw: its skin, cut fine only where the ground
//! bends, and the paint map the ground shader reads (what is a bowl's floor, where its lip is,
//! where the bright dust was thrown). Pure sums over directions, on every core, once per world
//! per session.

use super::Lamp;
use crate::content::planets::PlanetKind;
use crate::relief::{Mark, Relief, Shape, Terrain};
use crate::sphere::{hash_dir, hills_n, tangent_frame};
use crate::worlds::{brrrr9, pebble};
use bevy::prelude::*;
use std::collections::HashMap;

/// Everything about one world's ground that takes work to make.
pub struct Land {
    pub skin: Vec<Patch>,
    /// Six cube faces of RGBA8, each with its whole mip chain.
    pub paint: Vec<u8>,
    /// Six more, `CRUST_SIZE` to a side: the four plates of the crust nearest each spot (nothing,
    /// where the crust is whole).
    pub crust: Vec<u8>,
}

/// One region of the skin.
pub struct Patch {
    pub mid: Vec3,
    /// How far (radians) it reaches from `mid`.
    pub reach: f32,
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub idx: Vec<u32>,
}

/// Texels along a side of a paint-map face (0.2 to 0.4 m each on the Moon; the shader only ever
/// reads contours out of it, and a contour stays sharp however far it is magnified).
pub const PAINT_SIZE: usize = 256;
/// The skin starts from an icosphere cut this many times and is cut up to `EXTRA` times more
/// wherever a straight edge would miss the real ground by `MISS` metres.
const CUTS: u32 = 5;
const EXTRA: u32 = 3;
const MISS: f32 = 0.026;

pub fn bake(kind: PlanetKind, terrain: &Terrain) -> Land {
    Land { skin: skin(terrain.relief), paint: paint(kind, terrain.relief), crust: crust(terrain.relief) }
}

/// Run `f` over 0..n on every core, in order.
fn spread<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let hands = std::thread::available_parallelism().map(|p| p.get()).unwrap_or(2).clamp(1, 8);
    let share = n.div_ceil(hands);
    let f = &f;
    std::thread::scope(|s| {
        let jobs: Vec<_> = (0..hands).map(|h| s.spawn(move || (h * share..((h + 1) * share).min(n)).map(f).collect::<Vec<T>>())).collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect()
    })
}

// ---------------------------------------------------------------- the skin

fn skin(land: &Relief) -> Vec<Patch> {
    // twenty faces, cut in four, are the eighty patches; every later cut stays inside one
    let (mut dirs, idx) = crate::meshkit::icosphere(1);
    for d in &mut dirs {
        *d = d.normalize();
    }
    let mut tris: Vec<([u32; 3], u16)> = idx.chunks(3).enumerate().map(|(i, t)| ([t[0], t[1], t[2]], i as u16)).collect();
    let patches = tris.len();
    for _ in 1..CUTS {
        tris = cut(&mut dirs, &tris, |_, _, _| true);
    }
    let mut high: Vec<f32> = spread(dirs.len(), |i| land.elevation(dirs[i]));
    for _ in 0..EXTRA {
        // ask every edge once, all at the same time: would a straight line miss the ground?
        let mut edges: Vec<(u32, u32)> = tris.iter().flat_map(|(t, _)| [key(t[0], t[1]), key(t[1], t[2]), key(t[2], t[0])]).collect();
        edges.sort_unstable();
        edges.dedup();
        let miss = spread(edges.len(), |i| {
            let (a, b) = (edges[i].0 as usize, edges[i].1 as usize);
            let line = (dirs[a] * (land.radius + high[a]) + dirs[b] * (land.radius + high[b])) * 0.5;
            let at = |t: f32| land.elevation(dirs[a].lerp(dirs[b], t).normalize());
            let near = (line.length() - land.radius - at(0.5)).abs();
            // a dimple can hide between two level corners: look a quarter of the way too
            let sag = |t: f32| (at(t) - high[a] - (high[b] - high[a]) * t).abs() * 0.8;
            near.max(sag(0.25)).max(sag(0.75)) > MISS
        });
        let split: HashMap<(u32, u32), bool> = edges.into_iter().zip(miss).collect();
        let was = dirs.len();
        tris = cut(&mut dirs, &tris, |a, b, _| split[&key(a, b)]);
        high.extend(spread(dirs.len() - was, |i| land.elevation(dirs[was + i])));
    }
    let nrm: Vec<Vec3> = spread(dirs.len(), |i| {
        let d = dirs[i];
        let (t, b) = tangent_frame(d);
        // tight, so a lip stays a lip
        let e = 0.16 / land.radius;
        let h = |v: Vec3| land.elevation(v.normalize());
        let (x, y) = (h(d + t * e) - h(d - t * e), h(d + b * e) - h(d - b * e));
        (d - (t * x + b * y) / 0.32).normalize()
    });
    let mut by_patch: Vec<Vec<[u32; 3]>> = vec![Vec::new(); patches];
    for (t, p) in &tris {
        by_patch[*p as usize].push(*t);
    }
    by_patch
        .iter()
        .map(|tris| {
            let mut own: HashMap<u32, u32> = HashMap::new();
            let mut p = Patch { mid: Vec3::ZERO, reach: 0.0, pos: Vec::new(), nrm: Vec::new(), idx: Vec::with_capacity(tris.len() * 3) };
            for v in tris.iter().flatten() {
                let i = *own.entry(*v).or_insert_with(|| {
                    let k = *v as usize;
                    p.pos.push((dirs[k] * (land.radius + high[k])).to_array());
                    p.nrm.push(nrm[k].to_array());
                    p.pos.len() as u32 - 1
                });
                p.idx.push(i);
            }
            p.mid = p.pos.iter().fold(Vec3::ZERO, |s, v| s + Vec3::from_array(*v)).normalize();
            p.reach = p.pos.iter().map(|v| p.mid.angle_between(Vec3::from_array(*v))).fold(0.0, f32::max);
            p
        })
        .collect()
}

fn key(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

/// Split every edge `want` asks for at its middle, and each triangle to match. Two triangles
/// always agree about the edge they share, so the skin never tears.
fn cut(dirs: &mut Vec<Vec3>, tris: &[([u32; 3], u16)], want: impl Fn(u32, u32, u16) -> bool) -> Vec<([u32; 3], u16)> {
    let mut mids: HashMap<(u32, u32), u32> = HashMap::new();
    let mut out = Vec::with_capacity(tris.len() * 2);
    for &([a, b, c], p) in tris {
        let mut mid = |a: u32, b: u32| {
            want(a, b, p).then(|| {
                *mids.entry(key(a, b)).or_insert_with(|| {
                    dirs.push((dirs[a as usize] + dirs[b as usize]).normalize());
                    dirs.len() as u32 - 1
                })
            })
        };
        let (ab, bc, ca) = (mid(a, b), mid(b, c), mid(c, a));
        let mut one = |t: [u32; 3]| out.push((t, p));
        match (ab, bc, ca) {
            (None, None, None) => one([a, b, c]),
            (Some(m), None, None) => {
                one([a, m, c]);
                one([m, b, c]);
            }
            (None, Some(m), None) => {
                one([b, m, a]);
                one([m, c, a]);
            }
            (None, None, Some(m)) => {
                one([c, m, b]);
                one([m, a, b]);
            }
            (Some(m), Some(n), None) => {
                one([m, b, n]);
                one([a, m, n]);
                one([a, n, c]);
            }
            (None, Some(m), Some(n)) => {
                one([m, c, n]);
                one([b, m, n]);
                one([b, n, a]);
            }
            (Some(n), None, Some(m)) => {
                one([m, a, n]);
                one([c, m, n]);
                one([c, n, b]);
            }
            (Some(x), Some(y), Some(z)) => {
                one([a, x, z]);
                one([x, b, y]);
                one([z, y, c]);
                one([x, y, z]);
            }
        }
    }
    out
}

// ---------------------------------------------------------------- the paint map

/// The way out of the cube through texel (u, v) of `face`, both -1..1 (the order and handedness
/// every graphics API agrees on).
fn through(face: usize, u: f32, v: f32) -> Vec3 {
    match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    }
    .normalize()
}

/// Texels along a side of a face of the plate map (`ground.wgsl` knows it too): 0.7 m each, which
/// is a twentieth of a plate.
pub const CRUST_SIZE: usize = 128;

/// Which plates are the nearest four, everywhere. The seams could be painted into the map like
/// everything else, but a vein is as wide as one of its texels: magnified under his feet it was a
/// smear, and it came and went with the grid like the teeth of a zip. Told only WHICH plates meet
/// here, the shader works the seam out to the millimetre (`Relief::seam_scale`).
fn crust(land: &Relief) -> Vec<u8> {
    let plates: Vec<Vec3> = land.plates().collect();
    if plates.is_empty() {
        return Vec::new();
    }
    let n = CRUST_SIZE;
    let t = |i: usize| (i as f32 + 0.5) / n as f32 * 2.0 - 1.0;
    spread(6 * n, |row| {
        (0..n)
            .flat_map(|x| {
                let d = through(row / n, t(x), t(row % n));
                let mut near = [(-2.0f32, 0u8); 4];
                for (i, p) in plates.iter().enumerate() {
                    let c = d.dot(*p);
                    if let Some(k) = near.iter().position(|q| c > q.0) {
                        near[k..].rotate_right(1);
                        near[k] = (c, i as u8);
                    }
                }
                near.map(|q| q.1)
            })
            .collect::<Vec<u8>>()
    })
    .concat()
}

/// Texels along a side of a face of the lamplight map. What is in it is cones, which no texel is
/// too big for.
pub const LAMP_SIZE: usize = 128;

/// How far inside the light of the nearest lamp each spot on the world is: 1 under it, 0 where its
/// light ends. Two channels, one for each sort of lamp.
pub fn lamplight(lamps: &[Lamp], radius: f32) -> Vec<u8> {
    let n = LAMP_SIZE;
    let t = |i: usize| (i as f32 + 0.5) / n as f32 * 2.0 - 1.0;
    spread(6 * n, |row| {
        let (face, y) = (row / n, row % n);
        (0..n)
            .flat_map(|x| {
                let d = through(face, t(x), t(y));
                let mut into = [0.0f32; 2];
                for l in lamps {
                    let far = (d - l.dir).length() * radius;
                    let slot = &mut into[l.whose as usize];
                    *slot = slot.max(1.0 - far / l.reach);
                }
                into.map(|k| (k * 255.0 + 0.5) as u8)
            })
            .collect::<Vec<u8>>()
    })
    .concat()
}

fn paint(kind: PlanetKind, land: &Relief) -> Vec<u8> {
    let burst = Burst::all(kind, land);
    let n = PAINT_SIZE;
    let rows: Vec<Vec<[u8; 4]>> = spread(6 * n, |row| {
        let (face, y) = (row / n, row % n);
        let t = |i: usize| (i as f32 + 0.5) / n as f32 * 2.0 - 1.0;
        (0..n).map(|x| texel(kind, land, &burst, through(face, t(x), t(y))).map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)).collect()
    });
    let mut out = Vec::with_capacity(n * n * 4 * 8);
    for face in 0..6 {
        let mut level: Vec<[u8; 4]> = rows[face * n..(face + 1) * n].concat();
        let mut size = n;
        loop {
            out.extend(level.iter().flatten());
            if size == 1 {
                break;
            }
            let half = size / 2;
            level = (0..half * half)
                .map(|i| {
                    let (x, y) = (i % half * 2, i / half * 2);
                    std::array::from_fn(|c| ([(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(a, b)| level[(y + b) * size + x + a][c] as u32).sum::<u32>() / 4) as u8)
                })
                .collect();
            size = half;
        }
    }
    out
}

/// Metres either side of an edge the G channel can tell apart.
const EDGE_SPAN: f32 = 8.0;

/// What `ground.wgsl` is told about one spot:
///   R  the broad tone, dark to light
///   G  metres to the nearest edge (a rim, a canyon's lip, an eyelid): 0.5 on it, less inside
///   B  thrown dust (Moon), the ice cap (Mars), an iris (the Dark Moon), what is frozen in
///      (BRRRR-9): 0.5 on its outline
///   A  how hollow the ground is
fn texel(kind: PlanetKind, land: &Relief, burst: &[Burst], d: Vec3) -> [f32; 4] {
    let (mut edge, mut iris) = (EDGE_SPAN, 0.0f32);
    for m in &land.marks {
        let (e, i) = edge_of(m, land, d);
        if e < edge {
            edge = e;
        }
        iris = iris.max(i);
    }
    let broad = 0.5 + hills_n(d, 911, 10) * 0.9;
    let hollow = || {
        let (t, b) = tangent_frame(d);
        let e = 1.7 / land.radius;
        let round = [t, -t, b, -b].iter().map(|v| land.elevation((d + *v * e).normalize())).sum::<f32>() / 4.0;
        0.5 + (round - land.elevation(d)) * 0.9
    };
    let g = 0.5 + edge / EDGE_SPAN * 0.5;
    match kind {
        PlanetKind::Moon | PlanetKind::Camp => {
            let thrown = burst.iter().map(|b| b.at(d, land.radius)).fold(0.0, f32::max);
            [broad + (land.elevation(d) * 0.05).clamp(-0.12, 0.12), g, thrown, hollow()]
        }
        PlanetKind::Mars => {
            // a frosted pole, well away from where anybody lands
            let cap = (d.dot(Vec3::new(0.42, -0.80, 0.42).normalize()) - 0.84) * 3.2 + 0.5 + hills_n(d, 77, 13) * 0.35;
            [broad + (land.elevation(d) * 0.04).clamp(-0.1, 0.15), g, cap, hollow()]
        }
        PlanetKind::DarkMoon => [broad, g, iris, hollow()],
        PlanetKind::Pebble => [pebble::band(d), g, 0.0, hollow()],
        PlanetKind::Brrrr9 => [brrrr9::lay::tone(d), g, brrrr9::lay::deep(d), hollow()],
        PlanetKind::Home => [broad + (land.elevation(d) * 0.08).clamp(-0.12, 0.12), g, 0.0, hollow()],
    }
}

/// Metres to `m`'s edge (negative inside) for the shapes that are holes, and how far into its
/// iris an eye's spot is (0.5 on the iris's outline, 1 at the pupil's heart).
fn edge_of(m: &Mark, land: &Relief, d: Vec3) -> (f32, f32) {
    let to = d - m.at;
    let far = to.length() * land.radius;
    if far > 34.0 {
        return (EDGE_SPAN, 0.0);
    }
    match m.shape {
        // (a basin with no rim is only levelled ground)
        Shape::Bowl { radius, .. } => (far - radius, 0.0),
        // ...and one with a rim is calm, not deep: it gets its line and no darkness
        Shape::Basin { radius, lip, .. } if lip > 0.0 => ((far - radius).max(-0.6), 0.0),
        Shape::Leg { path, from, run } => {
            let p = &land.paths[path as usize];
            let t = (to.dot(run) / run.length_squared() + 0.5).clamp(0.0, 1.0);
            let along = from + t * run.length() * land.radius;
            // it closes to a point at both ends, where the trench has run out
            let half = p.half * (along.min(p.length - along) / 7.0).clamp(0.0, 1.0).sqrt();
            ((to - run * (t - 0.5)).length() * land.radius - half, 0.0)
        }
        Shape::Eye { half, tall, .. } => {
            let (x, y) = (d.dot(m.x) * land.radius, d.dot(m.y) * land.radius);
            let k = (half * half - tall * tall) / (2.0 * tall);
            let into = tall + k - Vec2::new(x, y.abs() + k).length();
            (-into, (1.0 - 0.5 * far / (tall * 0.80)).max(0.0))
        }
        _ => (EDGE_SPAN, 0.0),
    }
}

/// The dust a big impact threw out: long tapering strokes, and a ragged skirt.
struct Burst {
    at: Vec3,
    x: Vec3,
    y: Vec3,
    rim: f32,
    /// Bearing, half-width at the rim (m), length past the rim (m).
    strokes: Vec<(Vec2, f32, f32)>,
}

impl Burst {
    fn all(kind: PlanetKind, land: &Relief) -> Vec<Burst> {
        if !matches!(kind, PlanetKind::Moon | PlanetKind::Camp) {
            return Vec::new();
        }
        let craters = land.marks.iter().filter_map(|m| match m.shape {
            Shape::Bowl { radius, .. } => Some((*m, radius)),
            _ => None,
        });
        craters
            .enumerate()
            .filter(|(i, (_, r))| *r > 8.0 || i % 3 == 0)
            .map(|(i, (m, rim))| {
                let n = if rim > 8.0 { 13 } else { 8 };
                let strokes = (0..n)
                    .map(|k| {
                        let h = hash_dir(500 + i as u32, k) * 0.5 + 0.5;
                        let a = (k as f32 + 0.75 * h.x) / n as f32 * std::f32::consts::TAU;
                        (Vec2::from_angle(a), rim * (0.07 + 0.09 * h.y), rim * (0.9 + 2.6 * h.z * h.z) + 2.0)
                    })
                    .collect();
                Burst { at: m.at, x: m.x, y: m.y, rim, strokes }
            })
            .collect()
    }

    /// 0.5 on a stroke's outline, more inside it.
    fn at(&self, d: Vec3, radius: f32) -> f32 {
        let far = (d - self.at).length() * radius;
        if far > self.rim * 5.0 + 4.0 || d.dot(self.at) < 0.0 {
            return 0.0;
        }
        let p = Vec2::new(d.dot(self.x), d.dot(self.y)) * radius;
        // (a contour: 0.5 on the edge and half a unit a metre, whatever the size of the thing)
        let mut best = (0.5 + (self.rim * 0.16 - (far - self.rim * 1.14).abs()) * 0.55).min(1.0);
        for (way, wide, long) in &self.strokes {
            let along = p.dot(*way);
            if along < self.rim * 0.9 {
                continue;
            }
            let off = (p - *way * along).length();
            let w = wide * (1.0 - (along - self.rim) / long).max(0.0).sqrt();
            if w > 0.0 {
                best = best.max((0.5 + (w - off) * 0.55).min(1.0));
            }
        }
        best
    }
}
