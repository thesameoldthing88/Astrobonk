//! The lay of the land: what each world's ground does under your boots.
//!
//! `Terrain::surface` is the render mesh AND the collision, and it is asked for every enemy
//! every frame, so it is a pure function of the direction, built from a handful of sines plus
//! whichever `Mark`s stand near: a bucket grid over the sphere means a point only ever looks at
//! the two or three shapes that can reach it.
//!
//! The marks are LAID OUT, not scattered. A planet this small is a place, and it is made to be
//! moved over: a parabola you can surf ends in a crest that throws you, a mesa has one long side
//! you can run up and an edge to leave it by, a canyon is wide enough to be chased down. Nothing
//! people run on is steeper than about 50 degrees.
//!
//! From space each world is a face, because a thing with a face is a thing you want to pick up.
//! The Moon looks up at the Earth with a capsule in its eye (a nod to 1902); Mars is scowling;
//! the Dark Moon is all eyes. On the ground nobody will notice: an eye is a bowl, a brow is a
//! canyon, the smile is a half-pipe.

use crate::content::planets::PlanetKind;
use crate::sphere::{arc_dist, fib_sphere, hash_dir, offset_dir, tangent_frame};
use crate::worlds::{brrrr9, camp, home, pebble};
use bevy::prelude::*;
use std::sync::OnceLock;

/// One thing the ground does. All lengths in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// A crater you can ride: a parabola from `depth` under the plain up to a crest `lip` over
    /// it, `radius` out.
    Bowl { radius: f32, depth: f32, lip: f32 },
    /// A calm one: flat floor out to `floor`, a gentle rise to a low rim.
    Basin { radius: f32, floor: f32, depth: f32, lip: f32 },
    /// A dent the boots notice and nothing else does.
    Dimple { radius: f32, depth: f32 },
    /// A soft round hill.
    Mound { radius: f32, height: f32 },
    /// A flat-topped rock standing in `steps` strata, with a long ramp up the side its `x` axis
    /// points to. The top tips up toward the far edge, so running the ramp ends in a jump.
    Mesa { radius: f32, height: f32, steps: u8 },
    /// An almond crater, `half` long each way along its `x` axis, with a mound for a pupil.
    Eye { half: f32, tall: f32, depth: f32 },
    /// One stretch of trench `path`, starting `from` metres along it.
    Leg { path: u8, from: f32, run: Vec3 },
    /// A sloping brick, `long` along its `x` axis and `wide` across: up it one runs, and off the end of
    /// it one flies (Pebble; the brick itself stands over it, `worlds::pebble::toys::wedge`).
    Wedge { long: f32, wide: f32, high: f32 },
}

/// A shape standing somewhere.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub shape: Shape,
    pub at: Vec3,
    /// Tangent axes: which way the shape points, and square to it.
    pub x: Vec3,
    pub y: Vec3,
    /// How far out it still touches the ground.
    reach: f32,
    /// The plain it stands on: the rolling ground's own height at its centre.
    ground: f32,
    /// (chord / R)² beyond which it does nothing.
    far2: f32,
}

/// A trench: a chain of `Shape::Leg`s sharing one cross-section, fading out at both ends.
#[derive(Clone, Copy, Debug, Default)]
pub struct Path {
    pub length: f32,
    /// Half-width of the flat floor (0 = a half-pipe).
    pub floor: f32,
    /// Half-width to the lip.
    pub half: f32,
    pub depth: f32,
    pub lip: f32,
}

/// One slab of the Dark Moon's crust.
#[derive(Clone, Copy, Debug)]
struct Plate {
    at: Vec3,
    /// Its tilt, as (rise per radian along) a tangent vector.
    tilt: Vec3,
    lift: f32,
}

/// Cells along each side of a cube face, for the bucket grid.
const GRID: usize = 12;
/// How far apart the Dark Moon's plates stand (m), and how wide the seam between two is.
const PLATE_SPACING: f32 = 15.0;
const PLATE_SEAM: f32 = 2.3;
/// How far out from a wedge's top its shoulders reach the ground (m). (Any steeper, and what is
/// painted on the ground beside it as a warning goes through it: `peril::self_check`.)
pub const WEDGE_SIDE: f32 = 1.4;
/// Rise per metre of a mesa's strata, and of the side you can run up.
const MESA_WALL: f32 = 0.98;
const MESA_RAMP: f32 = 0.30;

/// Lists of small numbers, one per cell of a cube laid round the planet.
#[derive(Default)]
struct Buckets {
    from: Vec<u32>,
    items: Vec<u16>,
}

impl Buckets {
    fn cell(d: Vec3) -> usize {
        let a = d.abs();
        let (face, u, v, m) = if a.x >= a.y && a.x >= a.z {
            (usize::from(d.x > 0.0), d.y, d.z, a.x)
        } else if a.y >= a.z {
            (2 + usize::from(d.y > 0.0), d.z, d.x, a.y)
        } else {
            (4 + usize::from(d.z > 0.0), d.x, d.y, a.z)
        };
        let g = |t: f32| (((t / m) * 0.5 + 0.5) * GRID as f32) as usize;
        (face * GRID + g(v).min(GRID - 1)) * GRID + g(u).min(GRID - 1)
    }

    /// Every item whose cap (centre, angular radius) can touch each cell.
    fn build(caps: &[(Vec3, f32)]) -> Self {
        let mut out = Buckets::default();
        for cell in 0..6 * GRID * GRID {
            let (face, v, u) = (cell / (GRID * GRID), cell / GRID % GRID, cell % GRID);
            let corner = |du: f32, dv: f32| {
                let t = |i: usize, d: f32| (i as f32 + d) / GRID as f32 * 2.0 - 1.0;
                let (a, b, s) = (t(u, du), t(v, dv), if face % 2 == 1 { 1.0 } else { -1.0 });
                match face / 2 {
                    0 => Vec3::new(s, a, b),
                    1 => Vec3::new(b, s, a),
                    _ => Vec3::new(a, b, s),
                }
                .normalize()
            };
            let mid = corner(0.5, 0.5);
            let wide = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].iter().map(|c| mid.angle_between(corner(c.0, c.1))).fold(0.0, f32::max);
            out.from.push(out.items.len() as u32);
            out.items.extend(caps.iter().enumerate().filter(|(_, c)| mid.angle_between(c.0) <= c.1 + wide + 1e-3).map(|(i, _)| i as u16));
        }
        out.from.push(out.items.len() as u32);
        out
    }

    fn near(&self, d: Vec3) -> &[u16] {
        if self.from.is_empty() {
            return &[];
        }
        let c = Self::cell(d);
        &self.items[self.from[c] as usize..self.from[c + 1] as usize]
    }
}

/// Everything one world's ground is made of. Built once and kept for the life of the process.
pub struct Relief {
    pub radius: f32,
    seed: u32,
    /// The long swell: (direction, waves per radian, phase, metres).
    swell: Vec<(Vec3, f32, f32, f32)>,
    /// Height of the ridged mountains the Grind-Lines run along (m).
    ridges: f32,
    /// Where the world's face is (its middle, and which way its forehead lies), for whoever
    /// wants to look it in the eye.
    pub face: (Vec3, Vec3),
    pub marks: Vec<Mark>,
    pub paths: Vec<Path>,
    plates: Vec<Plate>,
    mark_grid: Buckets,
    plate_grid: Buckets,
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What a trench does to the ground `d` metres off its middle line.
fn trench(p: &Path, d: f32) -> f32 {
    if d >= p.half {
        return p.lip * (-(d - p.half) / 1.4).exp();
    }
    if p.floor <= 0.0 {
        let t = d / p.half;
        return -p.depth + (p.depth + p.lip) * t * t;
    }
    // floor, wall, ledge, wall: the cut shows its strata
    let wall = (p.half - p.floor - 0.9) * 0.5;
    let up = |from: f32| ((d - from) / wall).clamp(0.0, 1.0);
    -p.depth + (p.depth + p.lip) * 0.5 * (up(p.floor) + up(p.floor + wall + 0.9))
}

impl Mark {
    fn new(shape: Shape, at: Vec3, x: Vec3, reach: f32, radius: f32) -> Self {
        let x = (x - at * x.dot(at)).normalize_or(tangent_frame(at).0);
        let chord = 2.0 * (reach / radius * 0.5).sin();
        Self { shape, at, x, y: at.cross(x), reach, ground: 0.0, far2: chord * chord }
    }

    /// The ground at chord² `q` from the centre, given what was there before.
    fn lay(&self, d: Vec3, q: f32, was: f32, radius: f32) -> f32 {
        // arc from chord: good to a millimetre at these sizes, and no acos
        let a = radius * q.sqrt() * (1.0 + q / 24.0);
        let level = |w: f32| was + (self.ground - was) * w;
        match self.shape {
            Shape::Bowl { radius: r, depth, lip } => {
                if a < r {
                    let t = a / r;
                    self.ground - depth + (depth + lip) * t * t
                } else {
                    let o = a - r;
                    level(1.0 - smooth(o / (self.reach - r))) + lip * (-o / (0.8 + r * 0.14)).exp()
                }
            }
            Shape::Basin { radius: r, floor, depth, lip } => {
                if a < r {
                    self.ground - depth + (depth + lip) * smooth((a - floor) / (r - floor))
                } else {
                    let o = a - r;
                    level(1.0 - smooth(o / (self.reach - r))) + lip * (1.0 - smooth(o / 6.0))
                }
            }
            Shape::Dimple { radius: r, depth } => {
                let t = a / r;
                if t < 1.0 {
                    was - depth * (1.0 - t * t) * (1.0 - t * t) + depth * 0.25 * t * t * t * t
                } else {
                    was + depth * 0.25 * (1.0 - smooth((t - 1.0) / 0.6))
                }
            }
            Shape::Mound { radius: r, height } => {
                let t = (a / r).min(1.0);
                was + height * (1.0 - t * t) * (1.0 - t * t)
            }
            Shape::Mesa { radius: r, height, steps } => {
                let (x, y) = (d.dot(self.x) * radius, d.dot(self.y) * radius);
                let (c, s) = if a > 1e-3 { (x / a, y / a) } else { (1.0, 0.0) };
                // a lumpy outline: three lobes and five smaller ones, told from cos/sin alone
                let c3 = c * (4.0 * c * c - 3.0);
                let s5 = s * (16.0 * s * s * s * s - 20.0 * s * s + 5.0);
                let into = r * (1.0 + 0.07 * c3 * self.at.y.signum() + 0.045 * s5) - a;
                let rise = height / steps as f32;
                let (run, ledge) = (rise / MESA_WALL, 1.0);
                let foot = steps as f32 * (run + ledge) - ledge;
                let mut h = 0.0;
                for k in 0..steps {
                    h += rise * ((into - k as f32 * (run + ledge)) / run).clamp(0.0, 1.0);
                }
                // the long way up: one side of the block slopes off to the plain
                let w = smooth((c - 0.42) / 0.46);
                if w > 0.0 {
                    let back = height * (1.0 - (foot - into) * MESA_RAMP / height).clamp(0.0, 1.0);
                    h += (back - h) * w;
                }
                // tipped up at the far edge, so a run up the back ends in a jump
                h -= 0.05 * x * (h / height).clamp(0.0, 1.0);
                level(1.0 - smooth(-into / (self.reach - r * 1.12).max(1.0))) + h.max(0.0)
            }
            Shape::Wedge { long, wide, high } => {
                let (x, y) = (d.dot(self.x) * radius, d.dot(self.y) * radius);
                let side = |past: f32| (1.0 - past / WEDGE_SIDE).clamp(0.0, 1.0);
                was + high * (x / long + 0.5).clamp(0.0, 1.0) * side(y.abs() - wide * 0.5) * side(x - long * 0.5)
            }
            Shape::Eye { half, tall, depth } => {
                let (x, y) = (d.dot(self.x) * radius, d.dot(self.y) * radius);
                // two arcs meeting at the corners
                let k = (half * half - tall * tall) / (2.0 * tall);
                let into = tall + k - Vec2::new(x, y.abs() + k).length();
                let lip = 0.45;
                if into > 0.0 {
                    let t = 1.0 - into / tall;
                    let pupil = (a / (tall * 0.42)).min(1.0);
                    self.ground - depth + (depth + lip) * t * t + depth * 0.45 * (1.0 - pupil * pupil).powi(2)
                } else {
                    level(1.0 - smooth(-into / (self.reach - half))) + lip * (into / 1.5).exp()
                }
            }
            Shape::Leg { .. } => was,
        }
    }
}

impl Relief {
    /// The world's ground, built the first time anyone asks.
    pub fn of(kind: PlanetKind, radius: f32, seed: u32) -> &'static Relief {
        static WORLDS: [OnceLock<Relief>; PlanetKind::ALL.len()] = [const { OnceLock::new() }; PlanetKind::ALL.len()];
        let slot = PlanetKind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
        WORLDS[slot].get_or_init(|| Relief::lay_out(kind, radius, seed))
    }

    /// Height over the planet's radius along `dir`, metres.
    pub fn elevation(&self, dir: Vec3) -> f32 {
        let mut h = self.swell(dir) + self.crust(dir);
        let mut near: [(f32, f32); 8] = [(f32::MAX, 0.0); 8];
        let mut cut = false;
        for &i in self.mark_grid.near(dir) {
            let m = &self.marks[i as usize];
            let to = dir - m.at;
            let q = to.length_squared();
            if q > m.far2 {
                continue;
            }
            if let Shape::Leg { path, from, run } = m.shape {
                // `at` is the leg's middle: the nearest point of its line
                let len = run.length();
                let t = (to.dot(run) / (len * len) + 0.5).clamp(0.0, 1.0);
                let d = (to - run * (t - 0.5)).length_squared();
                let slot = &mut near[path as usize];
                if d < slot.0 {
                    *slot = (d, from + t * len * self.radius);
                }
                cut = true;
            } else {
                h = m.lay(dir, q, h, self.radius);
            }
        }
        if cut {
            for (p, (d2, along)) in self.paths.iter().zip(near) {
                if d2 < f32::MAX {
                    let ends = smooth(along.min(p.length - along) / 7.0);
                    h += trench(p, d2.sqrt() * self.radius) * ends;
                }
            }
        }
        h
    }

    /// The long rolling ground everything else is laid on.
    fn swell(&self, dir: Vec3) -> f32 {
        let mut h = 0.0;
        for (v, f, p, amp) in &self.swell {
            h += amp * (f * dir.dot(*v) + p).sin();
        }
        if self.ridges > 0.0 {
            h += self.ridges * self.ridge(dir);
        }
        h
    }

    /// The Dark Moon's broken crust: tilted slabs with a seam sunk between them.
    fn crust(&self, dir: Vec3) -> f32 {
        let near = self.plate_grid.near(dir);
        if near.is_empty() {
            return 0.0;
        }
        let (mut a, mut b) = (-1.0f32, -1.0f32);
        for &i in near {
            let c = dir.dot(self.plates[i as usize].at);
            if c > a {
                (a, b) = (c, a);
            } else if c > b {
                b = c;
            }
        }
        // metres to the border with another plate (exact where two stand PLATE_SPACING apart)
        let k = self.radius * self.radius / PLATE_SPACING;
        let (mut sum, mut total) = (0.0, 0.0);
        for &i in near {
            let p = &self.plates[i as usize];
            let e = (a - dir.dot(p.at)) * k;
            if e < PLATE_SEAM {
                let w = (1.0 - e / PLATE_SEAM) * (1.0 - e / PLATE_SEAM);
                sum += w * (p.lift + dir.dot(p.tilt));
                total += w;
            }
        }
        sum / total - 0.42 * (1.0 - (a - b) * k / 0.75).max(0.0)
    }

    /// The middles of the crust's plates (none, where the crust is whole). The seam between two is
    /// where they are equally near, and `seam_scale` times the difference of their cosines is how
    /// far (m) from it a spot is: exact, so whoever draws the seams can draw them as sharp as
    /// anything (`ground.wgsl`).
    pub fn plates(&self) -> impl ExactSizeIterator<Item = Vec3> + '_ {
        self.plates.iter().map(|p| p.at)
    }
    pub fn seam_scale(&self) -> f32 {
        self.radius * self.radius / PLATE_SPACING
    }

    /// The ridged-mountain field: the ridge profile (1 on a crease, falling off either side)
    /// where the alpine mask lets it stand, 0..1.
    pub fn ridge(&self, dir: Vec3) -> f32 {
        if self.ridges <= 0.0 {
            return 0.0;
        }
        let mask = (crate::sphere::hills_n(dir, self.seed.wrapping_add(202), 4) * 1.6 - 0.15).clamp(0.0, 1.0);
        if mask <= 0.0 {
            return 0.0;
        }
        (1.0 - 2.0 * crate::sphere::hills_n(dir, self.seed.wrapping_add(101), 6).abs()).max(0.0) * mask
    }

    /// Is `dir` on something laid out (a crater, a mesa, a canyon), rather than open ground?
    /// Rails and scenery keep off. Dimples do not count.
    pub fn on_mark(&self, dir: Vec3, margin: f32) -> bool {
        self.mark_grid.near(dir).iter().any(|&i| {
            let m = &self.marks[i as usize];
            let to = dir - m.at;
            match m.shape {
                Shape::Dimple { .. } => false,
                Shape::Leg { path, run, .. } => {
                    let t = (to.dot(run) / run.length_squared() + 0.5).clamp(0.0, 1.0);
                    (to - run * (t - 0.5)).length() * self.radius < self.paths[path as usize].half + margin
                }
                Shape::Bowl { radius, .. } | Shape::Basin { radius, .. } | Shape::Mesa { radius, .. } | Shape::Mound { radius, .. } => {
                    to.length() * self.radius < radius + margin
                }
                Shape::Eye { half, .. } => to.length() * self.radius < half + margin,
                Shape::Wedge { long, wide, .. } => to.length() * self.radius < long.max(wide) * 0.5 + WEDGE_SIDE + 0.3 + margin,
            }
        })
    }

    // -------------------------------------------------------------------- the layouts

    fn lay_out(kind: PlanetKind, radius: f32, seed: u32) -> Relief {
        let swell: &[(f32, f32)] = match kind {
            PlanetKind::Moon => &[(5.0, 0.8), (7.0, 0.75), (9.0, 0.62), (11.0, 0.5), (14.0, 0.36), (18.0, 0.24)],
            PlanetKind::Mars => &[(4.0, 1.0), (6.0, 0.8), (9.0, 0.5), (13.0, 0.3), (19.0, 0.18)],
            PlanetKind::DarkMoon => &[(4.0, 0.7), (7.0, 0.45), (11.0, 0.25)],
            PlanetKind::Pebble => pebble::SWELL,
            PlanetKind::Brrrr9 => brrrr9::SWELL,
            PlanetKind::Home => home::SWELL,
            PlanetKind::Camp => camp::SWELL,
        };
        let mut land = Relief {
            radius,
            seed,
            swell: swell
                .iter()
                .enumerate()
                .map(|(i, &(f, amp))| (hash_dir(seed.wrapping_add(7), i as u32), f, i as f32 * 1.7 + seed as f32, amp))
                .collect(),
            ridges: match kind {
                PlanetKind::Moon => 1.4,
                PlanetKind::Mars => 2.6,
                PlanetKind::DarkMoon => 1.9,
                _ => 0.0,
            },
            face: (Vec3::Y, Vec3::NEG_Z),
            marks: Vec::new(),
            paths: Vec::new(),
            plates: Vec::new(),
            mark_grid: Buckets::default(),
            plate_grid: Buckets::default(),
        };
        // a level place for the door, before anything is laid out that would have to keep off it
        let step = crate::door::step(radius);
        land.put(Shape::Basin { radius: step, floor: step - 1.5, depth: 0.0, lip: 0.0 }, crate::door::stands(kind), Vec3::X);
        match kind {
            PlanetKind::Moon => land.the_moon(),
            PlanetKind::Mars => land.mars(),
            PlanetKind::DarkMoon => land.the_dark_moon(),
            PlanetKind::Pebble => pebble::land(&mut land),
            PlanetKind::Brrrr9 => brrrr9::land(&mut land),
            PlanetKind::Home => home::land(&mut land),
            PlanetKind::Camp => camp::land(&mut land),
        }
        // a mark stands on the plain as it is around it, not on whatever bump its middle found
        for i in 0..land.marks.len() {
            let m = land.marks[i];
            let ring = (0..12).map(|k| {
                let a = k as f32 * std::f32::consts::TAU / 12.0;
                land.swell(offset_dir(m.at, m.x * a.cos() + m.y * a.sin(), m.reach * 0.8, radius))
            });
            land.marks[i].ground = ring.sum::<f32>() / 12.0;
        }
        let caps: Vec<(Vec3, f32)> = land.marks.iter().map(|m| (m.at, m.reach / radius)).collect();
        land.mark_grid = Buckets::build(&caps);
        let caps: Vec<(Vec3, f32)> = land.plates.iter().map(|p| (p.at, PLATE_SPACING * 1.9 / radius)).collect();
        if !caps.is_empty() {
            land.plate_grid = Buckets::build(&caps);
        }
        land
    }

    pub fn put(&mut self, shape: Shape, at: Vec3, x: Vec3) {
        let reach = match shape {
            Shape::Bowl { radius, .. } => radius + (radius * 0.7).min(7.0),
            Shape::Basin { radius, .. } => radius + 8.0,
            Shape::Dimple { radius, .. } => radius * 1.6,
            Shape::Mound { radius, .. } => radius,
            Shape::Mesa { radius, height, .. } => radius * 1.12 + height / MESA_RAMP + 2.0,
            Shape::Eye { half, .. } => half + 6.0,
            Shape::Leg { .. } => 0.0,
            Shape::Wedge { long, wide, .. } => Vec2::new(long * 0.5 + WEDGE_SIDE, wide * 0.5 + WEDGE_SIDE).length() + 0.3,
        };
        self.marks.push(Mark::new(shape, at, x, reach, self.radius));
    }

    /// Dig a trench along `line`, rounding its corners.
    pub fn dig(&mut self, line: &[Vec3], floor: f32, half: f32, depth: f32, lip: f32) {
        // twice round with Chaikin's knife: corners you can run
        let mut pts = line.to_vec();
        for _ in 0..2 {
            let mut next = vec![pts[0]];
            for w in pts.windows(2) {
                next.push(w[0].lerp(w[1], 0.25).normalize());
                next.push(w[0].lerp(w[1], 0.75).normalize());
            }
            next.push(pts[pts.len() - 1]);
            pts = next;
        }
        let path = self.paths.len() as u8;
        let mut from = 0.0;
        for w in pts.windows(2) {
            let run = w[1] - w[0];
            let len = run.length() * self.radius;
            if len < 1e-3 {
                continue;
            }
            // the chord sags under the sphere: lift its middle back onto it
            let mid = ((w[0] + w[1]) * 0.5).normalize();
            let reach = len * 0.5 + half + 5.0;
            self.marks.push(Mark::new(Shape::Leg { path, from, run }, mid, run, reach, self.radius));
            from += len;
        }
        self.paths.push(Path { length: from, floor, half, depth, lip });
    }

    /// A stable scatter of `n` spots that keep `gap` metres from every mark there is (each
    /// other included) and out of the drop zone.
    pub fn scatter(&mut self, n: usize, salt: u32, gap: f32, mut make: impl FnMut(f32) -> Shape) {
        let mut placed = 0;
        for i in 0..6000u32 {
            if placed == n {
                break;
            }
            let d = hash_dir(self.seed.wrapping_mul(31).wrapping_add(salt), i);
            let shape = make((i.wrapping_mul(2654435769) >> 8) as f32 / (u32::MAX >> 8) as f32);
            let own = match shape {
                Shape::Bowl { radius, .. } | Shape::Dimple { radius, .. } | Shape::Mesa { radius, .. } | Shape::Mound { radius, .. } => radius,
                Shape::Eye { half, .. } => half,
                _ => 0.0,
            };
            let clear = arc_dist(d, Vec3::Y, self.radius) > crate::reach::share(21.0, self.radius) + own
                && self.marks.iter().all(|m| {
                    let theirs = match m.shape {
                        Shape::Leg { path, run, .. } => self.paths[path as usize].half + run.length() * self.radius * 0.5,
                        Shape::Bowl { radius, .. } | Shape::Basin { radius, .. } | Shape::Mesa { radius, .. } | Shape::Dimple { radius, .. } | Shape::Mound { radius, .. } => radius,
                        Shape::Eye { half, .. } => half,
                        Shape::Wedge { long, wide, .. } => long.max(wide) * 0.5 + WEDGE_SIDE + 0.4,
                    };
                    arc_dist(d, m.at, self.radius) > own + theirs + gap
                });
            if clear {
                let turn = i as f32 * 2.4;
                let (t, b) = tangent_frame(d);
                self.put(shape, d, t * turn.cos() + b * turn.sin());
                placed += 1;
            }
        }
    }

    /// The Moon: a face, looking up at the Earth, with a capsule in one eye.
    fn the_moon(&mut self) {
        let r = self.radius;
        // the crash site is the near eye: a calm shallow crater
        self.put(Shape::Basin { radius: 15.0, floor: 9.5, depth: 0.55, lip: 0.85 }, Vec3::Y, Vec3::X);
        let face = Face::at_eye(Vec3::new(0.66, 0.0, -0.75), 17.5, 8.0, r);
        self.face = (face.mid, face.up);
        // the other eye: the first bowl anyone surfs, 35 m off the nose of the capsule
        self.put(Shape::Bowl { radius: 12.0, depth: 4.3, lip: 1.0 }, face.spot(18.0, 8.0), face.right);
        self.put(Shape::Mound { radius: 7.5, height: 2.6 }, face.spot(1.0, -6.0), face.right);
        // the smile: a half-pipe
        let smile: Vec<Vec3> = (0..=8)
            .map(|i| {
                let a = (-58.0 + 14.5 * i as f32).to_radians();
                face.spot(25.0 * a.sin(), -3.0 - 25.0 * a.cos())
            })
            .collect();
        self.dig(&smile, 0.0, 3.5, 1.45, 0.4);
        // two more big ones: one over the pole of the night, one behind its ear
        self.put(Shape::Bowl { radius: 13.0, depth: 5.0, lip: 1.0 }, face.spot(-20.0, 88.0), face.right);
        self.put(Shape::Bowl { radius: 9.5, depth: 3.5, lip: 0.85 }, face.spot(84.0, -30.0), face.right);
        self.scatter(10, 101, 5.5, |u| {
            let radius = 3.4 + 2.8 * u;
            Shape::Bowl { radius, depth: 0.27 * radius, lip: 0.09 * radius }
        });
        self.scatter(76, 707, 1.2, |u| {
            let radius = 0.9 + 1.5 * u * u;
            Shape::Dimple { radius, depth: 0.19 * radius }
        });
    }

    /// Mars: a scowl. Brows and a jagged mouth you can be chased along, and mesas to leave by.
    fn mars(&mut self) {
        let r = self.radius;
        self.put(Shape::Basin { radius: 14.0, floor: 12.5, depth: 0.0, lip: 0.0 }, Vec3::Y, Vec3::X);
        let face = Face::at_eye(Vec3::new(0.8, 0.0, -0.6), 0.0, -14.0, r);
        self.face = (face.mid, face.up);
        for s in [-1.0f32, 1.0] {
            let brow: Vec<Vec3> = [(38.0, 24.0), (29.0, 23.0), (19.0, 16.5), (8.0, 9.0)].iter().map(|p| face.spot(s * p.0, p.1)).collect();
            self.dig(&brow, 2.7, 7.4, 3.5, 0.35);
            self.put(Shape::Bowl { radius: 7.0, depth: 2.4, lip: 0.6 }, face.spot(s * 22.0, 3.0), face.right);
            // ears, or horns, or just something to stand on
            self.put(Shape::Mesa { radius: 12.5, height: 5.6, steps: 3 }, face.spot(s * 41.0, -16.0), face.up - face.right * s * 0.4);
        }
        let mouth: Vec<Vec3> = [(-34.0, -52.0), (-26.0, -43.0), (-19.0, -47.0), (-11.0, -38.0), (-3.0, -44.0), (6.0, -37.5), (14.0, -44.5), (22.0, -39.5), (31.0, -51.0)]
            .iter()
            .map(|p| face.spot(p.0, p.1))
            .collect();
        self.dig(&mouth, 2.7, 7.4, 3.5, 0.35);
        // the far side: more table land, one more long canyon
        let back = Face::at_eye(Vec3::X, 0.0, 0.0, r);
        let gorge: Vec<Vec3> = [(-60.0, 96.0), (-46.0, 104.0), (-30.0, 98.0), (-14.0, 106.0), (4.0, 100.0), (20.0, 108.0)].iter().map(|p| back.spot(p.0, p.1)).collect();
        self.dig(&gorge, 3.0, 7.7, 3.5, 0.35);
        self.scatter(8, 303, 9.0, |u| Shape::Mesa { radius: 9.0 + 5.0 * u, height: 3.2 + 2.8 * u, steps: if u > 0.35 { 3 } else { 2 } });
        self.scatter(4, 505, 5.0, |u| Shape::Bowl { radius: 4.5 + 2.5 * u, depth: 1.5 + 0.7 * u, lip: 0.5 });
        self.scatter(40, 909, 1.5, |u| Shape::Dimple { radius: 1.0 + 1.3 * u, depth: 0.2 + 0.2 * u });
    }

    /// The Dark Moon: broken slabs, and eyes. They are all looking at the crash site.
    fn the_dark_moon(&mut self) {
        let r = self.radius;
        let n = (4.0 * std::f32::consts::PI * r * r / (PLATE_SPACING * PLATE_SPACING * 0.87)) as usize;
        for (i, even) in fib_sphere(n).enumerate() {
            let i = i as u32;
            let at = (even + hash_dir(self.seed.wrapping_add(11), i) * (0.34 * PLATE_SPACING / r)).normalize();
            // the last one is the door's, and its neighbours keep their distance: it stands in the
            // middle of a slab, and the nearest crack is further off than its yard is wide
            let door = crate::door::stands(PlanetKind::DarkMoon);
            let at = match (i as usize + 1 == n, arc_dist(at, door, r) < 2.0 * crate::door::YARD) {
                (true, _) => door,
                (_, true) => offset_dir(door, (at - door * at.dot(door)).normalize_or(Vec3::X), 2.0 * crate::door::YARD, r),
                _ => at,
            };
            let lean = hash_dir(self.seed.wrapping_add(12), i);
            let tilt = (lean - at * lean.dot(at)) * 0.10 * r;
            let lift = hash_dir(self.seed.wrapping_add(13), i).x * 0.34;
            self.plates.push(Plate { at, tilt, lift });
        }
        self.put(Shape::Basin { radius: 14.0, floor: 12.5, depth: 0.0, lip: 0.0 }, Vec3::Y, Vec3::X);
        let face = Face::at_eye(Vec3::new(0.9, 0.0, -0.43), 0.0, 0.0, r);
        self.face = (face.mid, face.up);
        for (x, y, half) in [(20.0, 24.0, 10.5), (-24.0, 21.0, 8.5), (2.0, -33.0, 9.5), (44.0, -12.0, 8.0), (-47.0, -14.0, 9.5), (6.0, 58.0, 11.0), (-30.0, 72.0, 8.5), (52.0, 48.0, 9.0), (10.0, 118.0, 11.5), (-70.0, 40.0, 9.0)] {
            let at = face.spot(x, y);
            // the lids lie square to the line back to the crash site
            let toward = (Vec3::Y - at * at.y).normalize_or(face.up);
            let tilt = 0.35 * (x * 0.7).sin();
            let lid = Quat::from_axis_angle(at, std::f32::consts::FRAC_PI_2 + tilt) * toward;
            self.put(Shape::Eye { half, tall: half * 0.56, depth: 0.23 * half }, at, lid);
        }
        self.scatter(22, 911, 2.0, |u| Shape::Dimple { radius: 1.0 + 1.0 * u, depth: 0.2 + 0.15 * u });
    }
}

/// A flat drawing laid on the ball: `spot(x, y)` is x metres to its right and y up from the
/// middle, measured along the ground.
struct Face {
    mid: Vec3,
    right: Vec3,
    up: Vec3,
    radius: f32,
}

impl Face {
    /// The drawing whose point (-x, y) lands on the crash site, with its right-hand side running
    /// off along `right` there.
    fn at_eye(right: Vec3, x: f32, y: f32, radius: f32) -> Self {
        let right = Vec3::new(right.x, 0.0, right.z).normalize();
        let up = Vec3::Y.cross(right);
        let way = right * x - up * y;
        let arc = way.length();
        if arc < 1e-3 {
            return Face { mid: Vec3::Y, right, up, radius };
        }
        let turn = Quat::from_axis_angle(Vec3::Y.cross(way / arc), arc / radius);
        Face { mid: turn * Vec3::Y, right: turn * right, up: turn * up, radius }
    }

    fn spot(&self, x: f32, y: f32) -> Vec3 {
        let way = self.right * x + self.up * y;
        let arc = way.length();
        if arc < 1e-3 {
            return self.mid;
        }
        offset_dir(self.mid, way / arc, arc, self.radius)
    }
}

/// A world's ground, as everything that touches it asks for it.
#[derive(Clone, Copy)]
pub struct Terrain {
    pub seed: u32,
    pub relief: &'static Relief,
}

impl Terrain {
    pub fn new(kind: PlanetKind, radius: f32, seed: u32) -> Self {
        Self { seed, relief: Relief::of(kind, radius, seed) }
    }

    /// Radial distance from the core to the ground along `dir`.
    pub fn surface(&self, dir: Vec3, radius: f32) -> f32 {
        radius + self.relief.elevation(dir)
    }

    /// How much ridged mountain stands at `dir`, 0..1.
    pub fn ridge(&self, dir: Vec3) -> f32 {
        self.relief.ridge(dir)
    }

    /// On a crater, a mesa or a canyon: not open ground, so no rail runs here.
    pub fn in_crater(&self, dir: Vec3) -> bool {
        self.relief.on_mark(dir, 1.0)
    }

    /// The Grind-Line spines (GDD §4 "ridged-mountain crests expose a thin grindable
    /// spine"): the crest lines of the ridged-mountain field, as polylines of unit
    /// directions GRIND_STEP metres apart, on a planet of `radius`.
    ///
    /// A crest is FOLLOWED, not solved for: the ridge term is a creased profile times a
    /// smooth mask, and where the mask is high the crease itself has usually wandered off
    /// into the foothills — so the crest is the running maximum ACROSS the range: step along
    /// it, then re-centre on the highest point of a short cross-section. A trace stops where
    /// the range fades (below GRIND_CREST_MIN), flattens out across (the maximum sits at the
    /// section's edge: a slope, not a crest), turns harder than a rail can, drops into a
    /// crater bowl, closes its own loop, or meets a crest already traced. A pure function of
    /// the terrain — no RNG — so every machine traces the same rails.
    pub fn ridge_spines(&self, radius: f32) -> Vec<Vec<Vec3>> {
        use crate::config::{GRIND_CREST_MIN, GRIND_MAX_TURN_DEG, GRIND_MIN_LEN, GRIND_SEEDS, GRIND_STEP};
        use std::collections::HashSet;
        let mut out = Vec::new();
        // cells of crest already traced, so each crest is traced once
        let cell = 2.5 / radius;
        let key = |d: Vec3| (d / cell).floor().as_ivec3();
        let mut visited: HashSet<IVec3> = HashSet::new();
        let min_turn = GRIND_MAX_TURN_DEG.to_radians().cos();
        let usable = |d: Vec3, visited: &HashSet<IVec3>| {
            self.ridge(d) >= GRIND_CREST_MIN && !self.in_crater(d) && !visited.contains(&key(d))
        };
        // a crest can't be longer than a lap of the planet
        let max_steps = (std::f32::consts::TAU * radius / GRIND_STEP) as usize;
        for seed in fib_sphere(GRIND_SEEDS) {
            if self.ridge(seed) < GRIND_CREST_MIN || visited.contains(&key(seed)) {
                continue;
            }
            // Climb onto the crest up the slope; the crest then runs square to that climb.
            let Some(across) = self.ridge_gradient(seed).try_normalize() else { continue };
            let Some(start) = self.crest_across(seed, across, radius) else { continue };
            if !usable(start, &visited) {
                continue;
            }
            let run = start.cross(across).normalize();
            let mut line = vec![start];
            for sign in [1.0f32, -1.0] {
                let mut here = start;
                let mut heading = run * sign;
                let mut leg: Vec<Vec3> = Vec::new();
                for _ in 0..max_steps {
                    let ahead = offset_dir(here, heading, GRIND_STEP, radius);
                    let side = ahead.cross(heading).normalize_or_zero();
                    let Some(next) = self.crest_across(ahead, side, radius) else { break };
                    if !usable(next, &visited) {
                        break;
                    }
                    let step = next - here;
                    let Some(dir) = (step - next * step.dot(next)).try_normalize() else { break };
                    if dir.dot(heading) < min_turn {
                        break;
                    }
                    // back where it started: a closed ring, so stop before doubling it
                    if leg.len() > 10 && arc_dist(next, start, radius) < 2.0 {
                        break;
                    }
                    leg.push(next);
                    here = next;
                    heading = dir;
                }
                if sign > 0.0 {
                    line.extend(leg);
                } else {
                    leg.reverse();
                    leg.extend(line);
                    line = leg;
                }
            }
            for d in &line {
                visited.insert(key(*d));
            }
            if (line.len() - 1) as f32 * GRIND_STEP >= GRIND_MIN_LEN {
                out.push(line);
            }
        }
        out
    }

    /// Gradient of the ridge term on the tangent plane at `dir`, per radian.
    fn ridge_gradient(&self, dir: Vec3) -> Vec3 {
        let (t, b) = tangent_frame(dir);
        let e = 1e-3;
        let dt = self.ridge((dir + t * e).normalize()) - self.ridge((dir - t * e).normalize());
        let db = self.ridge((dir + b * e).normalize()) - self.ridge((dir - b * e).normalize());
        (t * dt + b * db) / (2.0 * e)
    }

    /// The highest point of the ridge term on a short cross-section through `dir` along
    /// the unit tangent `side`, or None when the section holds no crest — its maximum sits
    /// at an end, so this is a slope rather than a ridge.
    fn crest_across(&self, dir: Vec3, side: Vec3, radius: f32) -> Option<Vec3> {
        const HALF: f32 = 2.0; // metres either side
        const SAMPLES: usize = 9;
        let at = |x: f32| offset_dir(dir, side, x, radius);
        let xs = |k: usize| (k as f32 / (SAMPLES - 1) as f32 * 2.0 - 1.0) * HALF;
        let (best, _) = (0..SAMPLES)
            .map(|k| (k, self.ridge(at(xs(k)))))
            .fold((0, f32::MIN), |acc, (k, v)| if v > acc.1 { (k, v) } else { acc });
        if best == 0 || best == SAMPLES - 1 {
            return None;
        }
        // refine: step toward whichever neighbour is higher, halving the step each time
        let mut x = xs(best);
        let mut h = HALF / (SAMPLES - 1) as f32;
        for _ in 0..6 {
            let (l, c, r) = (self.ridge(at(x - h)), self.ridge(at(x)), self.ridge(at(x + h)));
            if l > c && l >= r {
                x -= h;
            } else if r > c {
                x += h;
            }
            h *= 0.5;
        }
        Some(at(x))
    }

    /// The terrain's slope at `dir` on a planet of `radius`: the tangent vector pointing
    /// straight UPHILL, with length = rise per metre (0 on flat ground). A sliding
    /// astronaut accelerates down it (§4 slope-boost).
    pub fn slope(&self, dir: Vec3, radius: f32) -> Vec3 {
        let (t, b) = tangent_frame(dir);
        let e = 0.5 / radius; // half a metre either side
        let s = |d: Vec3| self.relief.elevation(d.normalize());
        let dt = s(dir + t * e) - s(dir - t * e);
        let db = s(dir + b * e) - s(dir - b * e);
        (t * dt + b * db) / (2.0 * e * radius)
    }
}
