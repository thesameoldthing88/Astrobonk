//! Procedural mesh compositor. Bakes several primitive shapes (transformed) into a
//! single `Mesh` so a detailed model still renders as ONE instanced draw call — the
//! trick that lets 1,200 enemies each have a real silhouette without 1,200×N entities.
//!
//! Vertex colors are a *multiplier* over the material's base color: pass `Color::WHITE`
//! for a body part (shows the material color fully) and a darker shade for accents
//! (visors, mouths, undersides) so each kind keeps one readable signal color + detail.
//!
//! The modelling vocabulary beyond plain primitives (see `docs/DIRECTORS_CUT.md`, "Shape, then
//! colour, then detail"): `add_lathe` turns a profile (helmets, bells, boots, mushrooms),
//! `add_squircle` is a soft-cornered box (`add_pillow` the same for a third of the triangles),
//! `add_tube` a bent, tapering limb (tentacles, horns, tails), `add_extrude` a bevelled flat
//! shape (letters, scutes, stars). `mark` / `deform_since` / `paint_since` then bend and paint
//! whatever was added since, and `set_limb` tags parts for the GPU to swing. Smooth, rounded
//! forms read as cartoon under the ink; bare cones and boxes read as programmer art. `coarsely`
//! makes the same model out of half as much, and `weld` takes out the seams.
//!
//! Every shape is wound counter-clockwise seen from outside — Bevy's front face — so under
//! default back-face culling the NEAR walls draw, lit by their own normals, and an inverted
//! hull (front faces culled) shows the far ones. `winding_self_check` pins it.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::collections::HashMap;

#[derive(Default)]
pub struct MeshData {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    /// `PAINT_UV` unless `uv_since` said otherwise: only a shader that draws on a part reads it.
    uv: Vec<[f32; 2]>,
    /// Per vertex: the joint it swings about (xyz) and which `LimbTag` it belongs to (w).
    limb: Vec<[f32; 4]>,
    idx: Vec<u32>,
    tag: [f32; 4],
    tagged: bool,
}

/// Which part of a crowd model a vertex belongs to, for GPU animation (`ATTRIBUTE_LIMB`.w).
/// The codes are read by a shader: append, never reorder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimbTag {
    /// Moves with the body, no swing of its own.
    Body = 0,
    LegL = 1,
    LegR = 2,
    ArmL = 3,
    ArmR = 4,
    /// Lower jaw or lid: opens as it closes on you.
    Jaw = 5,
    /// Tails, antennae, tentacles: sway more the further they are from the joint.
    Sway = 6,
    /// Rotors, rings, orbiting bits: turn about the joint's up axis.
    Spin = 7,
    /// Wheels, treads, a curled shell: turn about the joint's sideways axis by the ground
    /// covered.
    Roll = 8,
    /// Drills: turn about the joint's forward axis, always.
    Drill = 9,
    /// Shaken from side to side about the joint: the hammer between two bells.
    Rattle = 10,
    /// Puffs up about the joint as a wind-up builds: cheeks, a glowing belly.
    Swell = 11,
    /// Punched out from the joint on every footfall: speaker cones.
    Thump = 12,
    /// Beat about the joint's forward axis.
    WingL = 13,
    WingR = 14,
    /// Bobs up over whatever it hides behind, and ducks.
    Peek = 15,
    /// A cap or a flap that flips up about the joint as a wind-up builds.
    Lid = 16,
    /// Slides forward as a wind-up builds and kicks back when it lets go (a barrel, a scope).
    Slide = 17,
    /// Hangs from the joint and swings behind the body: pans, lanterns, tassels.
    Hang = 18,
    /// Cloth: ripples more the further it hangs from the joint's height.
    Sheet = 19,
    /// Folded away to nothing about the joint until its owner is stunned or dead: the legs of
    /// a thing that rolls, the stars round a head.
    Unfold = 20,
    /// Stretches down by the joint read as an offset (not a point), as `uv.y` says: a mouth
    /// that opens too far.
    Gape = 21,
    /// Raised high about the joint as a wind-up builds, and brought down when it lets go: a
    /// gavel, an axe.
    Strike = 22,
    /// One of a pair that do not match, about its own middle: which of the two is the big one,
    /// and how big, is the individual's.
    Odd = 23,
    /// Two that mean something else on every kind that wears them, for what only one body in the
    /// world does: the shader asks whose they are (`horde/neighbours.rs`). From the top down, out
    /// of the way of the next that everybody can use.
    Own2 = 30,
    Own = 31,
}

/// Joint (xyz, model space) and `LimbTag` code (w) of a vertex. Only on meshes that tagged a
/// limb, so plain props stay in the standard vertex layout.
pub const ATTRIBUTE_LIMB: bevy::mesh::MeshVertexAttribute =
    bevy::mesh::MeshVertexAttribute::new("Vertex_Limb", 0xB0_4B_11_4B, bevy::mesh::VertexFormat::Float32x4);

/// Plain paint: nothing is drawn on this part but its vertex colours.
const PAINT_UV: [f32; 2] = [0.25, 0.5];

impl MeshData {
    pub fn new() -> Self {
        Self::default()
    }

    /// Parts added from here on swing about `joint` as `tag` (until the next call).
    pub fn set_limb(&mut self, tag: LimbTag, joint: Vec3) {
        self.tag = [joint.x, joint.y, joint.z, tag as i32 as f32];
        self.tagged |= tag != LimbTag::Body;
    }

    /// A bookmark for `deform_since` / `paint_since` / `mirror_x_since`.
    pub fn mark(&self) -> usize {
        self.pos.len()
    }

    pub fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }

    /// Where every vertex is, for measuring a finished model.
    pub fn points(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.pos.iter().map(|p| Vec3::from(*p))
    }

    pub fn tris(&self) -> usize {
        self.idx.len() / 3
    }

    /// Bend, taper or twist everything added since `mark`. Normals follow the deformation
    /// (inverse transpose of its local Jacobian), so soft and hard edges both survive.
    /// `f` must not turn space inside out.
    pub fn deform_since(&mut self, mark: usize, f: impl Fn(Vec3) -> Vec3) {
        const E: f32 = 1e-3;
        for i in mark..self.pos.len() {
            let p = Vec3::from(self.pos[i]);
            let j = Mat3::from_cols(
                (f(p + Vec3::X * E) - f(p - Vec3::X * E)) / (2.0 * E),
                (f(p + Vec3::Y * E) - f(p - Vec3::Y * E)) / (2.0 * E),
                (f(p + Vec3::Z * E) - f(p - Vec3::Z * E)) / (2.0 * E),
            );
            let n = Vec3::from(self.nrm[i]);
            // cofactor matrix x n = det(J) * J^-T x n, without dividing by a small det
            let cof = Mat3::from_cols(j.y_axis.cross(j.z_axis), j.z_axis.cross(j.x_axis), j.x_axis.cross(j.y_axis));
            self.nrm[i] = (cof * n).try_normalize().unwrap_or(n).to_array();
            self.pos[i] = f(p).to_array();
        }
    }

    /// `deform_since`, and the joints of the limbs come along: for moving a finished part of a
    /// body to where it belongs. (Not for the tags that read their joint as an offset.)
    pub fn carry_since(&mut self, mark: usize, f: impl Fn(Vec3) -> Vec3) {
        self.deform_since(mark, &f);
        for l in &mut self.limb[mark..] {
            if l[3] != LimbTag::Body as i32 as f32 {
                let j = f(Vec3::new(l[0], l[1], l[2]));
                (l[0], l[1], l[2]) = (j.x, j.y, j.z);
            }
        }
    }

    /// Repaint everything added since `mark`: `f(position, normal, colour) -> colour`, all in
    /// linear RGB. For gradients, pale bellies, stripes and painted-on shade.
    pub fn paint_since(&mut self, mark: usize, f: impl Fn(Vec3, Vec3, Vec3) -> Vec3) {
        for i in mark..self.pos.len() {
            let c = self.col[i];
            let out = f(Vec3::from(self.pos[i]), Vec3::from(self.nrm[i]), Vec3::new(c[0], c[1], c[2]));
            self.col[i] = [out.x, out.y, out.z, c[3]];
        }
    }

    /// Set the alpha of everything added since `mark`, by its place in the order it was added.
    pub fn fade_since(&mut self, mark: usize, f: impl Fn(usize) -> f32) {
        for (n, c) in self.col[mark..].iter_mut().enumerate() {
            c[3] = f(n);
        }
    }

    /// `paint_since`, but face by face: `f(centre, normal, colour) -> colour` gives each triangle
    /// one flat colour, so the edge of a stripe is cut like paper instead of blended.
    pub fn paint_faces_since(&mut self, mark: usize, f: impl Fn(Vec3, Vec3, Vec3) -> Vec3) {
        let first = self.idx.iter().position(|i| *i as usize >= mark).unwrap_or(self.idx.len());
        let (mut pos, mut nrm, mut col, mut uv, mut limb) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for t in self.idx[first..].chunks_exact(3) {
            let v = [t[0] as usize, t[1] as usize, t[2] as usize];
            let mid = |a: &Vec<[f32; 3]>| v.iter().map(|i| Vec3::from(a[*i])).sum::<Vec3>() / 3.0;
            let c = self.col[v[0]];
            let out = f(mid(&self.pos), mid(&self.nrm).normalize_or_zero(), Vec3::new(c[0], c[1], c[2]));
            for i in v {
                pos.push(self.pos[i]);
                nrm.push(self.nrm[i]);
                col.push([out.x, out.y, out.z, c[3]]);
                uv.push(self.uv[i]);
                limb.push(self.limb[i]);
            }
        }
        self.pos.truncate(mark);
        self.nrm.truncate(mark);
        self.col.truncate(mark);
        self.uv.truncate(mark);
        self.limb.truncate(mark);
        self.idx.truncate(first);
        self.idx.extend(mark as u32..(mark + pos.len()) as u32);
        self.pos.extend(pos);
        self.nrm.extend(nrm);
        self.col.extend(col);
        self.uv.extend(uv);
        self.limb.extend(limb);
    }

    /// Texture coordinates for everything added since `mark`: `f(how many vertices after it,
    /// position) -> uv`. For parts a shader draws on: a face, a dial, a lens (`crate::horde`).
    pub fn uv_since(&mut self, mark: usize, f: impl Fn(usize, Vec3) -> Vec2) {
        for i in mark..self.pos.len() {
            self.uv[i] = f(i - mark, Vec3::from(self.pos[i])).to_array();
        }
    }

    /// `n` points spread evenly over the whole surface, and the radius of what each stands for.
    pub fn dots(&self, n: usize) -> (Vec<Vec3>, f32) {
        let face = |t: &[u32]| [0, 1, 2].map(|k| Vec3::from(self.pos[t[k] as usize]));
        let area = |[a, b, c]: [Vec3; 3]| (b - a).cross(c - a).length() * 0.5;
        let each = self.idx.chunks_exact(3).map(|t| area(face(t))).sum::<f32>() / n as f32;
        let (mut out, mut owed) = (Vec::with_capacity(n + 1), each * 0.5);
        for f in self.idx.chunks_exact(3).map(face) {
            owed += area(f);
            while owed >= each && out.len() <= n {
                // (all over it: one side of a tall stem may be two triangles and half of the dots)
                let i = out.len() as f32;
                let (u, v) = ((i * 0.754_877_7).fract(), (i * 0.569_840_3).fract());
                let (u, v) = if u + v > 1.0 { (1.0 - u, 1.0 - v) } else { (u, v) };
                out.push(f[0] + (f[1] - f[0]) * u + (f[2] - f[0]) * v);
                owed -= each;
            }
        }
        // (a fifth less, or together they are fatter than the thing: a disc at its edge spills over)
        (out, (each / std::f32::consts::PI).sqrt() * 0.8)
    }

    /// Copy everything added since `mark` to the other side (x -> -x), wound the right way out.
    /// Limb joints mirror too, and left limbs become right ones.
    pub fn mirror_x_since(&mut self, mark: usize) {
        let n = self.pos.len();
        let base = n as u32;
        for i in mark..n {
            let (p, q, l) = (self.pos[i], self.nrm[i], self.limb[i]);
            self.pos.push([-p[0], p[1], p[2]]);
            self.nrm.push([-q[0], q[1], q[2]]);
            self.col.push(self.col[i]);
            self.uv.push(self.uv[i]);
            let other = match l[3] as i32 {
                1 => 2.0,
                2 => 1.0,
                3 => 4.0,
                4 => 3.0,
                13 => 14.0,
                14 => 13.0,
                _ => l[3],
            };
            self.limb.push([-l[0], l[1], l[2], other]);
        }
        let m = mark as u32;
        let tris: Vec<u32> = self
            .idx
            .chunks(3)
            .filter(|t| t.iter().all(|i| *i >= m && *i < base))
            .flat_map(|t| [t[0], t[2], t[1]])
            .map(|i| base + (i - m))
            .collect();
        self.idx.extend(tris);
    }

    /// Everything in `other`, placed by `tf` (its limb joints move with it).
    pub fn append(&mut self, other: &MeshData, tf: Transform) {
        let base = self.pos.len() as u32;
        for i in 0..other.pos.len() {
            self.pos.push(tf.transform_point(Vec3::from(other.pos[i])).to_array());
            let n = Vec3::from(other.nrm[i]) / tf.scale;
            self.nrm.push((tf.rotation * n).normalize_or_zero().to_array());
            self.col.push(other.col[i]);
            self.uv.push(other.uv[i]);
            let l = other.limb[i];
            let j = tf.transform_point(Vec3::new(l[0], l[1], l[2]));
            self.limb.push(if other.tagged { [j.x, j.y, j.z, l[3]] } else { self.tag });
        }
        self.idx.extend(other.idx.iter().map(|i| base + i));
        self.tagged |= other.tagged;
    }

    /// Raw triangles, for shapes nothing here makes: counter-clockwise seen from outside.
    pub fn push(&mut self, verts: &[Vec3], normals: &[Vec3], tris: &[u32], tf: Transform, color: Color) {
        let base = self.pos.len() as u32;
        let c = color.to_linear();
        let ca = [c.red, c.green, c.blue, c.alpha];
        for (v, n) in verts.iter().zip(normals.iter()) {
            let p = tf.transform_point(*v);
            let nn = (tf.rotation * *n).normalize_or_zero();
            self.pos.push([p.x, p.y, p.z]);
            self.nrm.push([nn.x, nn.y, nn.z]);
            self.col.push(ca);
            self.uv.push(PAINT_UV);
            self.limb.push(self.tag);
        }
        self.idx.extend(tris.iter().map(|i| base + i));
    }

    /// How much of its outline one would look INTO instead of at, from the worst of thirty-two
    /// places to stand, and which one that is (degrees round, degrees up). A profile turned from
    /// the top down, or an edge nobody closed, draws nothing at all on the one side that is seen,
    /// and only somebody who walks round there will ever know. It stands on the ground at y = 0.
    pub fn looked_into(&self) -> (f32, i32, i32) {
        const N: usize = 72;
        let (lo, hi) = self.pos.iter().map(|p| Vec3::from(*p)).fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(p), h.max(p)));
        let (mid, r) = ((lo + hi) * 0.5, (hi - lo).length() * 0.5 + 1e-3);
        let (k, half) = (N as f32 * 0.5 / r, Vec2::splat(N as f32 * 0.5));
        let mut worst = (0.0, 0, 0);
        for (up, round) in [-22i32, 6, 35, 72].into_iter().flat_map(|u| (0..360).step_by(45).map(move |a| (u, a))) {
            let (a, b) = ((round as f32).to_radians(), (up as f32).to_radians());
            let out = Vec3::new(a.sin() * b.cos(), b.sin(), a.cos() * b.cos());
            let x = Vec3::Y.cross(out).normalize();
            let y = out.cross(x);
            // the ground hides what is under it; from below, only a hole that is overhead counts
            let floor = if up < 0 { 1.8 } else { 0.02 };
            // the nearest face under each dot that is the right way round, and that is not
            let mut near = vec![[f32::MIN; 2]; N * N];
            for t in self.idx.chunks_exact(3) {
                let v = [0, 1, 2].map(|i| Vec3::from(self.pos[t[i] as usize]) - mid);
                let q = v.map(|p| Vec2::new(p.dot(x), p.dot(y)) * k + half);
                let area = (q[1] - q[0]).perp_dot(q[2] - q[0]);
                if area.abs() < 1e-6 {
                    continue;
                }
                let from = q[0].min(q[1]).min(q[2]).floor().max(Vec2::ZERO).as_uvec2();
                let to = q[0].max(q[1]).max(q[2]).ceil().min(Vec2::splat(N as f32)).as_uvec2();
                for (i, j) in (from.y..to.y).flat_map(|j| (from.x..to.x).map(move |i| (i, j))) {
                    let p = Vec2::new(i as f32, j as f32) + 0.5;
                    let w = [(1, 2), (2, 0), (0, 1)].map(|(a, b)| (q[a] - p).perp_dot(q[b] - p) / area);
                    let at = v[0] * w[0] + v[1] * w[1] + v[2] * w[2];
                    let back = area < 0.0;
                    if w.iter().all(|w| *w >= 0.0) && (!back || at.y + mid.y > floor) {
                        let z = &mut near[j as usize * N + i as usize][usize::from(back)];
                        *z = z.max(at.dot(out));
                    }
                }
            }
            let all = near.iter().filter(|z| z[0].max(z[1]) > f32::MIN).count();
            let open = near.iter().filter(|z| z[1] > z[0].max(-1e9) + r * 0.004).count();
            if all > 40 && open as f32 / all as f32 > worst.0 {
                worst = (open as f32 / all as f32, round, up);
            }
        }
        worst
    }

    /// Turn a profile round +Y. `profile` is (radius, height) from the bottom up; a corner
    /// sharper than about 40 degrees stays a hard edge, anything gentler is smooth. Start and
    /// end at radius 0 for a closed shape.
    pub fn add_lathe(&mut self, profile: &[(f32, f32)], seg: usize, tf: Transform, color: Color) {
        let seg = cut(seg, 5).max(3);
        let segs: Vec<(Vec2, Vec2, Vec2)> = profile
            .windows(2)
            .filter_map(|w| {
                let (a, b) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
                let d = (b - a).try_normalize()?;
                Some((a, b, Vec2::new(d.y, -d.x)))
            })
            .collect();
        let crease = 40f32.to_radians().cos();
        let soft = |n: Vec2, other: Option<Vec2>| match other {
            Some(o) if n.dot(o) > crease => (n + o).normalize(),
            _ => n,
        };
        let (mut verts, mut norms, mut tris) = (Vec::new(), Vec::new(), Vec::new());
        for (k, (a, b, n)) in segs.iter().enumerate() {
            let na = soft(*n, k.checked_sub(1).map(|p| segs[p].2));
            let nb = soft(*n, segs.get(k + 1).map(|s| s.2));
            let base = verts.len() as u32;
            for i in 0..seg {
                let t = i as f32 / seg as f32 * std::f32::consts::TAU;
                let (c, s) = (t.cos(), t.sin());
                for (p, m) in [(a, na), (b, nb)] {
                    verts.push(Vec3::new(c * p.x, p.y, s * p.x));
                    norms.push(Vec3::new(c * m.x, m.y, s * m.x));
                }
            }
            for i in 0..seg as u32 {
                let (b0, n0) = (base + i * 2, base + ((i + 1) % seg as u32) * 2);
                // a ring of radius 0 is a point: skip the triangle that collapses into it
                if a.x > 1e-5 {
                    tris.extend([b0, b0 + 1, n0]);
                }
                if b.x > 1e-5 {
                    tris.extend([n0, b0 + 1, n0 + 1]);
                }
            }
        }
        self.push(&verts, &norms, &tris, tf, color);
    }

    /// A soft-cornered box of half-extents `radii`: `round` 2 is an ellipsoid, 4 a pillow,
    /// 8 nearly a box. The workhorse of the toon look: bodies, backpacks, stones, chests.
    pub fn add_squircle(&mut self, radii: Vec3, round: f32, subdiv: u32, tf: Transform, color: Color) {
        let (dirs, tris) = ball(subdiv);
        let (verts, norms): (Vec<Vec3>, Vec<Vec3>) = dirs.iter().map(|d| on_squircle(radii, round, *d)).unzip();
        self.push(&verts, &norms, &tris, tf, color);
    }

    /// `add_squircle`, but laid out on a box, `cuts` to a side: 12 x cuts x cuts triangles, and
    /// most of them where it turns a corner. A ball's are spread evenly, over the flats too, and
    /// come in 320s and 1280s; five cuts look as good.
    pub fn add_pillow(&mut self, radii: Vec3, round: f32, cuts: usize, tf: Transform, color: Color) {
        let n = cut(cuts, 2).max(1);
        let step = |i: usize| {
            let t = i as f32 / n as f32 * 2.0 - 1.0;
            t.signum() * (t.abs() * std::f32::consts::FRAC_PI_4).tan().powf(2.0 / round.max(1.2))
        };
        let (mut verts, mut norms, mut tris) = (Vec::new(), Vec::new(), Vec::new());
        for (out, u) in [(Vec3::X, Vec3::Y), (Vec3::NEG_X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::NEG_Y, Vec3::Z), (Vec3::Z, Vec3::X), (Vec3::NEG_Z, Vec3::X)] {
            let (v, base) = (out.cross(u), verts.len() as u32);
            for (i, j) in (0..=n).flat_map(|i| (0..=n).map(move |j| (i, j))) {
                let (p, q) = on_squircle(radii, round, (out + u * step(i) + v * step(j)).normalize());
                verts.push(p);
                norms.push(q);
                if i < n && j < n {
                    let (a, b) = (base + (i * (n + 1) + j) as u32, base + ((i + 1) * (n + 1) + j) as u32);
                    tris.extend([a, b, b + 1, a, b + 1, a + 1]);
                }
            }
        }
        self.push(&verts, &norms, &tris, tf, color);
    }

    /// A round tube along `path` with a radius at every point, ends rounded off (a radius of 0
    /// makes a point). Tentacles, horns, tails, arms, cables, smiles.
    pub fn add_tube(&mut self, path: &[Vec3], radii: &[f32], seg: usize, tf: Transform, color: Color) {
        if path.len() < 2 || radii.len() != path.len() {
            return;
        }
        let seg = cut(seg, 4).max(3);
        let n = path.len();
        let along = |i: usize| {
            let (a, b) = (path[i.saturating_sub(1)], path[(i + 1).min(n - 1)]);
            (b - a).normalize_or(Vec3::Y)
        };
        // the frame is carried along the path, never rebuilt, so the tube does not twist
        let mut side = along(0).any_orthonormal_vector();
        let mut rings: Vec<(Vec3, f32, Vec3, Vec3)> = Vec::new(); // centre, radius, side, tangent
        for i in 0..n {
            let t = along(i);
            side = (side - t * side.dot(t)).normalize_or(t.any_orthonormal_vector());
            let r = radii[i];
            if i == 0 && r > 1e-4 {
                for q in [0.0f32, 0.55] {
                    rings.push((path[0] - t * r * (1.0 - q * q).sqrt(), r * q, side, t));
                }
            }
            rings.push((path[i], r, side, t));
            if i == n - 1 && r > 1e-4 {
                for q in [0.55f32, 0.0] {
                    rings.push((path[i] + t * r * (1.0 - q * q).sqrt(), r * q, side, t));
                }
            }
        }
        let (mut verts, mut norms, mut tris) = (Vec::new(), Vec::new(), Vec::new());
        let last = rings.len() - 1;
        for (k, (c, r, s, t)) in rings.iter().enumerate() {
            let b = t.cross(*s);
            // how the radius changes along the tube tips the normal forward or back
            let (p, q) = (rings[k.saturating_sub(1)], rings[(k + 1).min(last)]);
            let run = (q.0 - p.0).length().max(1e-4);
            let tilt = (p.1 - q.1) / run;
            for i in 0..seg {
                let a = i as f32 / seg as f32 * std::f32::consts::TAU;
                let out = *s * a.cos() + b * a.sin();
                verts.push(*c + out * *r);
                norms.push(if k == 0 {
                    -*t
                } else if k == last {
                    *t
                } else {
                    (out + *t * tilt).normalize_or(out)
                });
            }
        }
        for k in 0..last as u32 {
            for i in 0..seg as u32 {
                let j = (i + 1) % seg as u32;
                let (a, b) = (k * seg as u32 + i, k * seg as u32 + j);
                let (c, d) = (a + seg as u32, b + seg as u32);
                if rings[k as usize].1 > 1e-4 {
                    tris.extend([a, b, c]);
                }
                if rings[k as usize + 1].1 > 1e-4 {
                    tris.extend([b, d, c]);
                }
            }
        }
        self.push(&verts, &norms, &tris, tf, color);
    }

    /// A flat outline (in XY, counter-clockwise, may be concave, no holes) given `depth` along
    /// Z, front face toward +Z, with its front and back edges bevelled by `bevel`. Letters,
    /// turtle scutes, stars, badges.
    pub fn add_extrude(&mut self, outline: &[Vec2], depth: f32, bevel: f32, tf: Transform, color: Color) {
        let n = outline.len();
        if n < 3 {
            return;
        }
        // the outline pulled in by the bevel, corner by corner (mitre, clamped at sharp points)
        let inner: Vec<Vec2> = (0..n)
            .map(|i| {
                let (p, c, q) = (outline[(i + n - 1) % n], outline[i], outline[(i + 1) % n]);
                let (d0, d1) = ((c - p).normalize_or_zero(), (q - c).normalize_or_zero());
                let (n0, n1) = (Vec2::new(-d0.y, d0.x), Vec2::new(-d1.y, d1.x));
                let m = (n0 + n1).normalize_or(n0);
                c + m * (bevel / m.dot(n0).max(0.35))
            })
            .collect();
        let hz = depth * 0.5;
        let caps = triangulate(&inner);
        for (z, front) in [(hz, true), (-hz, false)] {
            let verts: Vec<Vec3> = inner.iter().map(|p| p.extend(z)).collect();
            let normal = if front { Vec3::Z } else { Vec3::NEG_Z };
            let tris: Vec<u32> = caps.chunks(3).flat_map(|t| if front { [t[0], t[1], t[2]] } else { [t[0], t[2], t[1]] }).collect();
            self.push(&verts, &vec![normal; n], &tris, tf, color);
        }
        // front bevel, side wall, back bevel: each quad flat-shaded, which is what makes a
        // bevel catch the light as its own band
        let bands: [(&[Vec2], f32, &[Vec2], f32); 3] =
            [(&inner, hz, outline, hz - bevel), (outline, hz - bevel, outline, -hz + bevel), (outline, -hz + bevel, &inner, -hz)];
        for (a, za, b, zb) in bands {
            if (za - zb).abs() < 1e-6 {
                continue;
            }
            for i in 0..n {
                let j = (i + 1) % n;
                let v = [a[i].extend(za), b[i].extend(zb), b[j].extend(zb), a[j].extend(za)];
                let normal = (v[1] - v[0]).cross(v[2] - v[0]).normalize_or_zero();
                if normal != Vec3::ZERO {
                    self.push(&v, &[normal; 4], &[0, 1, 2, 0, 2, 3], tf, color);
                }
            }
        }
    }

    /// One flat-shaded triangle, counter-clockwise seen from outside.
    pub fn add_facet(&mut self, v: [Vec3; 3], color: Color) {
        let n = (v[1] - v[0]).cross(v[2] - v[0]).normalize_or_zero();
        self.push(&v, &[n; 3], &[0, 1, 2], Transform::IDENTITY, color);
    }

    /// One flat-shaded quad, counter-clockwise seen from outside.
    pub fn add_quad(&mut self, v: [Vec3; 4], color: Color) {
        let n = (v[2] - v[0]).cross(v[3] - v[1]).normalize_or_zero();
        self.push(&v, &[n; 4], &[0, 1, 2, 0, 2, 3], Transform::IDENTITY, color);
    }

    /// One flat triangle, seen from both sides (blades, sails, flags).
    pub fn add_tri(&mut self, a: Vec3, b: Vec3, c: Vec3, tf: Transform, color: Color) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        self.push(&[a, b, c], &[n; 3], &[0, 1, 2], tf, color);
        self.push(&[a, b, c], &[-n; 3], &[0, 2, 1], tf, color);
    }

    /// A sheet of cloth, foil or hull plate: `f(u, v)` over the unit square in `nu` by `nv`
    /// cells, smooth, seen from both sides (the du x dv side takes the paint `color`, the
    /// other `back`).
    pub fn add_sheet(&mut self, (nu, nv): (usize, usize), tf: Transform, color: Color, back: Color, f: impl Fn(f32, f32) -> Vec3) {
        const E: f32 = 1e-3;
        let (mut verts, mut norms, mut tris) = (Vec::new(), Vec::new(), Vec::new());
        for j in 0..=nv {
            for i in 0..=nu {
                let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
                let du = f((u + E).min(1.0), v) - f((u - E).max(0.0), v);
                let dv = f(u, (v + E).min(1.0)) - f(u, (v - E).max(0.0));
                verts.push(f(u, v));
                norms.push(du.cross(dv).normalize_or(Vec3::Y));
            }
        }
        let w = nu as u32 + 1;
        for j in 0..nv as u32 {
            for i in 0..nu as u32 {
                let a = j * w + i;
                tris.extend([a, a + 1, a + w + 1, a, a + w + 1, a + w]);
            }
        }
        self.push(&verts, &norms, &tris, tf, color);
        let (norms, tris): (Vec<Vec3>, Vec<u32>) = (norms.iter().map(|n| -*n).collect(), tris.chunks(3).flat_map(|t| [t[0], t[2], t[1]]).collect());
        self.push(&verts, &norms, &tris, tf, back);
    }

    /// A curved sheet `f(u, v)` over the unit square, smooth, seen from the side d/du x d/dv
    /// points to. Shell plates, wings, shields, cloth.
    pub fn add_patch(&mut self, nu: usize, nv: usize, f: impl Fn(f32, f32) -> Vec3, tf: Transform, color: Color) {
        const E: f32 = 2e-3;
        let (nu, nv) = (nu.max(1), nv.max(1));
        let (mut verts, mut norms, mut tris) = (Vec::new(), Vec::new(), Vec::new());
        for j in 0..=nv {
            for i in 0..=nu {
                let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
                verts.push(f(u, v));
                // a hair inside the edge, so a sheet gathered to a point still has a slope there
                let (a, b) = (u.clamp(E * 2.0, 1.0 - E * 2.0), v.clamp(E * 2.0, 1.0 - E * 2.0));
                norms.push((f(a + E, b) - f(a - E, b)).cross(f(a, b + E) - f(a, b - E)).normalize_or(Vec3::Y));
            }
        }
        let w = nu as u32 + 1;
        for j in 0..nv as u32 {
            for i in 0..nu as u32 {
                let a = j * w + i;
                for t in [[a, a + 1, a + w], [a + 1, a + w + 1, a + w]] {
                    // where a sheet is gathered to a point, half of them have nothing to cover
                    let [p, q, r] = t.map(|k| verts[k as usize]);
                    if (q - p).cross(r - p).length_squared() > 1e-12 {
                        tris.extend(t);
                    }
                }
            }
        }
        self.push(&verts, &norms, &tris, tf, color);
    }

    /// An ellipsoid by latitude and longitude: `seg` round, `rings` from pole to pole. Cheaper
    /// than an icosphere for the small round things a crowd model has dozens of.
    pub fn add_ball(&mut self, radii: Vec3, seg: usize, rings: usize, tf: Transform, color: Color) {
        let (seg, rings) = (cut(seg, 5).max(3), cut(rings, 3).max(2));
        let dir = |i: usize, j: usize| {
            let (a, b) = (i as f32 / seg as f32 * std::f32::consts::TAU, j as f32 / rings as f32 * std::f32::consts::PI);
            Vec3::new(b.sin() * a.cos(), -b.cos(), b.sin() * a.sin())
        };
        let mut dirs = vec![Vec3::NEG_Y];
        for j in 1..rings {
            dirs.extend((0..seg).map(|i| dir(i, j)));
        }
        dirs.push(Vec3::Y);
        let id = |i: usize, j: usize| (1 + (j - 1) * seg + i % seg) as u32;
        let top = dirs.len() as u32 - 1;
        let mut tris = Vec::new();
        for i in 0..seg {
            tris.extend([0, id(i, 1), id(i + 1, 1)]);
            for j in 1..rings - 1 {
                tris.extend([id(i, j), id(i, j + 1), id(i + 1, j), id(i + 1, j), id(i, j + 1), id(i + 1, j + 1)]);
            }
            tris.extend([id(i, rings - 1), top, id(i + 1, rings - 1)]);
        }
        let verts: Vec<Vec3> = dirs.iter().map(|d| *d * radii).collect();
        let norms: Vec<Vec3> = dirs.iter().map(|d| (*d / radii.max(Vec3::splat(1e-3))).normalize()).collect();
        self.push(&verts, &norms, &tris, tf, color);
    }

    /// Axis-aligned box of full extents `size`, faceted (per-face normals).
    pub fn add_box(&mut self, size: Vec3, tf: Transform, color: Color) {
        let (hx, hy, hz) = (size.x * 0.5, size.y * 0.5, size.z * 0.5);
        // 6 faces × 4 verts, each with its own normal for the chunky look.
        let faces: [(Vec3, [Vec3; 4]); 6] = [
            (Vec3::X, [Vec3::new(hx, -hy, -hz), Vec3::new(hx, -hy, hz), Vec3::new(hx, hy, hz), Vec3::new(hx, hy, -hz)]),
            (Vec3::NEG_X, [Vec3::new(-hx, -hy, hz), Vec3::new(-hx, -hy, -hz), Vec3::new(-hx, hy, -hz), Vec3::new(-hx, hy, hz)]),
            (Vec3::Y, [Vec3::new(-hx, hy, -hz), Vec3::new(hx, hy, -hz), Vec3::new(hx, hy, hz), Vec3::new(-hx, hy, hz)]),
            (Vec3::NEG_Y, [Vec3::new(-hx, -hy, hz), Vec3::new(hx, -hy, hz), Vec3::new(hx, -hy, -hz), Vec3::new(-hx, -hy, -hz)]),
            (Vec3::Z, [Vec3::new(-hx, -hy, hz), Vec3::new(hx, -hy, hz), Vec3::new(hx, hy, hz), Vec3::new(-hx, hy, hz)]),
            (Vec3::NEG_Z, [Vec3::new(hx, -hy, -hz), Vec3::new(-hx, -hy, -hz), Vec3::new(-hx, hy, -hz), Vec3::new(hx, hy, -hz)]),
        ];
        for (n, v) in faces {
            // wind each quad so it faces out along its normal, whichever way the table
            // lists its corners (the ±X/±Y rows run clockwise seen from outside)
            let ccw = (v[1] - v[0]).cross(v[2] - v[0]).dot(n) > 0.0;
            let tris = if ccw { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
            self.push(&v, &[n; 4], &tris, tf, color);
        }
    }

    /// Smooth icosphere of radius `r` (normals = direction from center).
    pub fn add_sphere(&mut self, r: f32, subdiv: u32, tf: Transform, color: Color) {
        let (verts, tris) = ball(subdiv);
        let scaled: Vec<Vec3> = verts.iter().map(|v| *v * r).collect();
        self.push(&scaled, &verts, &tris, tf, color);
    }

    /// A squashed/stretched sphere — good for domes, bellies, saucers.
    pub fn add_ellipsoid(&mut self, radii: Vec3, subdiv: u32, tf: Transform, color: Color) {
        let (verts, tris) = ball(subdiv);
        let scaled: Vec<Vec3> = verts.iter().map(|v| Vec3::new(v.x * radii.x, v.y * radii.y, v.z * radii.z)).collect();
        let normals: Vec<Vec3> = verts
            .iter()
            .map(|v| Vec3::new(v.x / radii.x.max(1e-3), v.y / radii.y.max(1e-3), v.z / radii.z.max(1e-3)).normalize_or_zero())
            .collect();
        self.push(&scaled, &normals, &tris, tf, color);
    }

    /// Cylinder along +Y, centered, radius `r`, height `h`.
    pub fn add_cylinder(&mut self, r: f32, h: f32, seg: usize, tf: Transform, color: Color) {
        let (hy, seg) = (h * 0.5, cut(seg, 5).max(3));
        let mut verts = Vec::new();
        let mut norms = Vec::new();
        let mut tris = Vec::new();
        // side
        for i in 0..seg {
            let a = i as f32 / seg as f32 * std::f32::consts::TAU;
            let (c, s) = (a.cos(), a.sin());
            let n = Vec3::new(c, 0.0, s);
            let b = verts.len() as u32;
            verts.push(Vec3::new(c * r, -hy, s * r));
            verts.push(Vec3::new(c * r, hy, s * r));
            norms.push(n);
            norms.push(n);
            let nb = ((i + 1) % seg) as u32 * 2;
            let b0 = i as u32 * 2;
            tris.extend([b0, b0 + 1, nb, nb, b0 + 1, nb + 1]);
            let _ = b;
        }
        // caps
        // the ring runs counter-clockwise seen from +Y, so the top cap keeps its order and
        // the bottom one (seen from -Y) reverses it
        for (yy, ny, flip) in [(hy, Vec3::Y, false), (-hy, Vec3::NEG_Y, true)] {
            let center = verts.len() as u32;
            verts.push(Vec3::new(0.0, yy, 0.0));
            norms.push(ny);
            let ring = verts.len() as u32;
            for i in 0..seg {
                let a = i as f32 / seg as f32 * std::f32::consts::TAU;
                verts.push(Vec3::new(a.cos() * r, yy, a.sin() * r));
                norms.push(ny);
            }
            for i in 0..seg as u32 {
                let n = (i + 1) % seg as u32;
                if flip {
                    tris.extend([center, ring + i, ring + n]);
                } else {
                    tris.extend([center, ring + n, ring + i]);
                }
            }
        }
        self.push(&verts, &norms, &tris, tf, color);
    }

    /// Cone along +Y: base radius `r` at bottom, apex at top, height `h`.
    pub fn add_cone(&mut self, r: f32, h: f32, seg: usize, tf: Transform, color: Color) {
        let (hy, seg) = (h * 0.5, cut(seg, 5).max(3));
        let mut verts = Vec::new();
        let mut norms = Vec::new();
        let mut tris = Vec::new();
        let apex = Vec3::new(0.0, hy, 0.0);
        let slope = (r / h).atan();
        for i in 0..seg {
            let a0 = i as f32 / seg as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / seg as f32 * std::f32::consts::TAU;
            let p0 = Vec3::new(a0.cos() * r, -hy, a0.sin() * r);
            let p1 = Vec3::new(a1.cos() * r, -hy, a1.sin() * r);
            let am = (a0 + a1) * 0.5;
            let n = Vec3::new(am.cos() * slope.cos(), slope.sin(), am.sin() * slope.cos());
            let b = verts.len() as u32;
            verts.extend([apex, p0, p1]);
            norms.extend([n, n, n]);
            tris.extend([b, b + 2, b + 1]);
        }
        // base cap
        let center = verts.len() as u32;
        verts.push(Vec3::new(0.0, -hy, 0.0));
        norms.push(Vec3::NEG_Y);
        let ring = verts.len() as u32;
        for i in 0..seg {
            let a = i as f32 / seg as f32 * std::f32::consts::TAU;
            verts.push(Vec3::new(a.cos() * r, -hy, a.sin() * r));
            norms.push(Vec3::NEG_Y);
        }
        for i in 0..seg as u32 {
            let n = (i + 1) % seg as u32;
            tris.extend([center, ring + i, ring + n]);
        }
        self.push(&verts, &norms, &tris, tf, color);
    }

    /// Torus lying in the XZ plane round +Y: ring radius `major`, tube radius `minor`.
    pub fn add_torus(&mut self, major: f32, minor: f32, seg: usize, tube_seg: usize, tf: Transform, color: Color) {
        let (seg, tube_seg) = (cut(seg, 8).max(3), cut(tube_seg, 4).max(3));
        let mut verts = Vec::with_capacity(seg * tube_seg);
        let mut norms = Vec::with_capacity(seg * tube_seg);
        for i in 0..seg {
            let u = i as f32 / seg as f32 * std::f32::consts::TAU;
            let (cu, su) = (u.cos(), u.sin());
            for j in 0..tube_seg {
                let v = j as f32 / tube_seg as f32 * std::f32::consts::TAU;
                let n = Vec3::new(v.cos() * cu, v.sin(), v.cos() * su);
                verts.push(Vec3::new(cu * major, 0.0, su * major) + n * minor);
                norms.push(n);
            }
        }
        let mut tris = Vec::with_capacity(seg * tube_seg * 6);
        let id = |i: usize, j: usize| ((i % seg) * tube_seg + (j % tube_seg)) as u32;
        for i in 0..seg {
            for j in 0..tube_seg {
                // round the ring (u) runs toward +Z, round the tube (v) toward +Y: (a, d, b)
                // is counter-clockwise seen from outside
                let (a, b, c, d) = (id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1));
                tris.extend([a, d, b, b, d, c]);
            }
        }
        self.push(&verts, &norms, &tris, tf, color);
    }

    /// Capsule along +Y (cylinder body + two hemispherical-ish caps).
    pub fn add_capsule(&mut self, r: f32, body_h: f32, tf: Transform, color: Color) {
        self.add_cylinder(r, body_h, 10, tf, color);
        let up = tf.rotation * Vec3::Y * (body_h * 0.5);
        self.add_sphere(r, 1, tf.with_translation(tf.translation + up), color);
        self.add_sphere(r, 1, tf.with_translation(tf.translation - up), color);
    }

    /// Make one vertex of the ones that agree in everything. Band meets band and gore meets gore
    /// on corners of their own, which is nothing to a hero and a third of the work for a horde.
    pub fn weld(&mut self) {
        let key = |i: usize| {
            let q = |v: f32, k: f32| (v * k).round() as i32;
            let (p, n, c, u, l) = (self.pos[i], self.nrm[i], self.col[i], self.uv[i], self.limb[i]);
            (
                p.map(|v| q(v, 1.0e4)),
                n.map(|v| q(v, 100.0)),
                [q(c[0], 500.0), q(c[1], 500.0), q(c[2], 500.0), q(c[3], 100.0)],
                u.map(|v| q(v, 1.0e3)),
                l.map(|v| q(v, 1.0e4)),
            )
        };
        let mut seen = HashMap::new();
        let mut keep: Vec<usize> = Vec::new();
        let to: Vec<u32> = (0..self.pos.len())
            .map(|i| {
                *seen.entry(key(i)).or_insert_with(|| {
                    keep.push(i);
                    keep.len() as u32 - 1
                })
            })
            .collect();
        self.pos = keep.iter().map(|&i| self.pos[i]).collect();
        self.nrm = keep.iter().map(|&i| self.nrm[i]).collect();
        self.col = keep.iter().map(|&i| self.col[i]).collect();
        self.uv = keep.iter().map(|&i| self.uv[i]).collect();
        self.limb = keep.iter().map(|&i| self.limb[i]).collect();
        for i in &mut self.idx {
            *i = to[*i as usize];
        }
    }

    pub fn build(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        if self.tagged {
            mesh.insert_attribute(ATTRIBUTE_LIMB, self.limb);
        }
        mesh.insert_indices(Indices::U32(self.idx));
        mesh
    }
}

/// Ear-clip a simple counter-clockwise polygon into triangles (indices into `p`).
pub fn triangulate(p: &[Vec2]) -> Vec<u32> {
    let cross = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
    let mut ring: Vec<usize> = (0..p.len()).collect();
    let mut out = Vec::new();
    while ring.len() > 3 {
        let n = ring.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            if cross(p[a], p[b], p[c]) <= 1e-9 {
                return false; // reflex or flat
            }
            ring.iter().filter(|&&k| k != a && k != b && k != c).all(|&k| {
                let q = p[k];
                cross(p[a], p[b], q) < 0.0 || cross(p[b], p[c], q) < 0.0 || cross(p[c], p[a], q) < 0.0
            })
        });
        // a degenerate outline has no clean ear: drop its flattest corner and carry on
        let i = ear.unwrap_or_else(|| {
            (0..n)
                .min_by(|&x, &y| {
                    let f = |i: usize| cross(p[ring[(i + n - 1) % n]], p[ring[i]], p[ring[(i + 1) % n]]).abs();
                    f(x).total_cmp(&f(y))
                })
                .unwrap_or(0)
        });
        if ear.is_some() {
            out.extend([ring[(i + n - 1) % n] as u32, ring[i] as u32, ring[(i + 1) % n] as u32]);
        }
        ring.remove(i);
    }
    if ring.len() == 3 {
        out.extend(ring.iter().map(|i| *i as u32));
    }
    out
}

thread_local! {
    /// Is everything being cut half as fine (`coarsely`)?
    static COARSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whatever `f` models, out of shapes cut half as fine: something made to be looked at from an
/// arm's length, standing where nobody will.
pub fn coarsely<T>(f: impl FnOnce() -> T) -> T {
    let was = COARSE.replace(true);
    let made = f();
    COARSE.set(was);
    made
}

/// `n` pieces, or half as many in a coarse copy (never fewer than `least`, if there were).
fn cut(n: usize, least: usize) -> usize {
    if COARSE.get() { n.div_ceil(2).max(least.min(n)) } else { n }
}

/// An `icosphere`; in a coarse copy never one of more than 320 triangles.
fn ball(subdiv: u32) -> (Vec<Vec3>, Vec<u32>) {
    icosphere(match (COARSE.get(), subdiv) {
        (true, 2) => 1,
        (true, 3..) => 2,
        _ => subdiv,
    })
}

/// Where a ray from the middle of an `add_squircle` comes out of it, and square to what.
pub fn on_squircle(radii: Vec3, round: f32, way: Vec3) -> (Vec3, Vec3) {
    let (a, e) = (way.abs(), round.max(1.2));
    let u = way * (a.x.powf(e) + a.y.powf(e) + a.z.powf(e)).powf(-1.0 / e);
    let g = |v: f32, r: f32| v.signum() * v.abs().powf(e - 1.0) / r.max(1e-3);
    (u * radii, Vec3::new(g(u.x, radii.x), g(u.y, radii.y), g(u.z, radii.z)).normalize_or(way))
}

/// Convenience: transform helper.
pub fn at(pos: Vec3) -> Transform {
    Transform::from_translation(pos)
}

/// A colour `k` times as bright (in linear light): a part's own shade or highlight.
pub fn tone(c: Color, k: f32) -> Color {
    let l = c.to_linear();
    Color::linear_rgba(l.red * k, l.green * k, l.blue * k, l.alpha)
}

/// `a` painted over with `t` of `b`.
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let (a, b) = (a.to_linear(), b.to_linear());
    let f = |x: f32, y: f32| x + (y - x) * t;
    Color::linear_rgba(f(a.red, b.red), f(a.green, b.green), f(a.blue, b.blue), f(a.alpha, b.alpha))
}

/// Icosphere on the unit sphere: (vertices, triangle indices). Shared by terrain,
/// props, and the compositor.
pub fn icosphere(subdiv: u32) -> (Vec<Vec3>, Vec<u32>) {
    let t = (1.0 + 5.0_f32.sqrt()) / 2.0;
    let mut verts: Vec<Vec3> = [
        (-1.0, t, 0.0), (1.0, t, 0.0), (-1.0, -t, 0.0), (1.0, -t, 0.0),
        (0.0, -1.0, t), (0.0, 1.0, t), (0.0, -1.0, -t), (0.0, 1.0, -t),
        (t, 0.0, -1.0), (t, 0.0, 1.0), (-t, 0.0, -1.0), (-t, 0.0, 1.0),
    ]
    .iter()
    .map(|&(x, y, z)| Vec3::new(x, y, z).normalize())
    .collect();

    let mut faces: Vec<[u32; 3]> = vec![
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
        [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
        [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
        [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
    ];

    for _ in 0..subdiv {
        let mut cache: HashMap<(u32, u32), u32> = HashMap::new();
        let mut midpoint = |a: u32, b: u32, verts: &mut Vec<Vec3>| -> u32 {
            let key = (a.min(b), a.max(b));
            *cache.entry(key).or_insert_with(|| {
                let m = ((verts[a as usize] + verts[b as usize]) / 2.0).normalize();
                verts.push(m);
                (verts.len() - 1) as u32
            })
        };
        let mut next = Vec::with_capacity(faces.len() * 4);
        for [a, b, c] in faces {
            let ab = midpoint(a, b, &mut verts);
            let bc = midpoint(b, c, &mut verts);
            let ca = midpoint(c, a, &mut verts);
            next.push([a, ab, ca]);
            next.push([b, bc, ab]);
            next.push([c, ca, bc]);
            next.push([ab, bc, ca]);
        }
        faces = next;
    }
    (verts, faces.into_iter().flatten().collect())
}

/// Headless self-check (M12): every triangle of every shape faces the way its normals say,
/// under an arbitrary rotation. The ±X/±Y box faces, cylinders and cones used to be wound
/// clockwise, so back-face culling drew their far walls (lit from behind) and an inverted-
/// hull outline built from them culled the wrong side.
pub fn winding_self_check() -> Result<(), String> {
    let tf = Transform::from_translation(Vec3::new(0.3, -1.2, 2.0))
        .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.7, -1.1, 0.4));
    let shapes: [(&str, fn(&mut MeshData, Transform)); 17] = [
        ("box", |m, tf| m.add_box(Vec3::new(0.8, 1.3, 0.5), tf, Color::WHITE)),
        ("cylinder", |m, tf| m.add_cylinder(0.4, 1.1, 9, tf, Color::WHITE)),
        ("cone", |m, tf| m.add_cone(0.5, 0.9, 7, tf, Color::WHITE)),
        ("sphere", |m, tf| m.add_sphere(0.6, 1, tf, Color::WHITE)),
        ("ellipsoid", |m, tf| m.add_ellipsoid(Vec3::new(0.7, 0.3, 0.5), 1, tf, Color::WHITE)),
        ("capsule", |m, tf| m.add_capsule(0.3, 0.8, tf, Color::WHITE)),
        ("torus", |m, tf| m.add_torus(0.5, 0.12, 16, 6, tf, Color::WHITE)),
        ("lathe", |m, tf| {
            m.add_lathe(&[(0.0, -0.5), (0.5, -0.5), (0.6, 0.0), (0.45, 0.4), (0.2, 0.55), (0.0, 0.6)], 12, tf, Color::WHITE)
        }),
        ("squircle", |m, tf| m.add_squircle(Vec3::new(0.7, 0.4, 0.5), 5.0, 2, tf, Color::WHITE)),
        ("tube", |m, tf| {
            let path = [Vec3::ZERO, Vec3::new(0.1, 0.4, 0.0), Vec3::new(0.4, 0.7, 0.1), Vec3::new(0.8, 0.8, 0.3)];
            m.add_tube(&path, &[0.2, 0.17, 0.1, 0.0], 8, tf, Color::WHITE)
        }),
        ("extrude", |m, tf| {
            // concave on purpose: an L
            let l = [(0.0, 0.0), (0.6, 0.0), (0.6, 0.25), (0.25, 0.25), (0.25, 0.9), (0.0, 0.9)].map(|(x, y)| Vec2::new(x, y));
            m.add_extrude(&l, 0.3, 0.04, tf, Color::WHITE)
        }),
        ("mirror", |m, tf| {
            let mark = m.mark();
            m.add_cone(0.4, 0.8, 7, tf, Color::WHITE);
            m.mirror_x_since(mark)
        }),
        ("deform", |m, tf| {
            let mark = m.mark();
            m.add_capsule(0.3, 0.9, tf, Color::WHITE);
            m.deform_since(mark, |p| Quat::from_rotation_z(p.y * 0.4) * (p * Vec3::new(1.0, 1.2, 1.0)))
        }),
        ("ball", |m, tf| m.add_ball(Vec3::new(0.5, 0.3, 0.7), 7, 4, tf, Color::WHITE)),
        ("pillow", |m, tf| m.add_pillow(Vec3::new(0.7, 0.4, 0.5), 5.0, 5, tf, Color::WHITE)),
        ("patch", |m, tf| {
            m.add_patch(5, 4, |u, v| Vec3::new(u - 0.5, 0.3 * (u * 3.0).sin() * v, -v), tf, Color::WHITE)
        }),
        ("append", |m, tf| {
            let mut part = MeshData::new();
            part.add_box(Vec3::splat(0.5), Transform::default(), Color::WHITE);
            m.append(&part, tf.with_scale(Vec3::new(1.4, 0.6, 1.0)))
        }),
    ];
    for (name, add) in shapes {
        let mut m = MeshData::new();
        add(&mut m, tf);
        for tri in m.idx.chunks(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| Vec3::from_array(m.pos[i as usize]));
            let face = (b - a).cross(c - a);
            let normal: Vec3 = [tri[0], tri[1], tri[2]].iter().map(|i| Vec3::from_array(m.nrm[*i as usize])).sum();
            if face.length_squared() > 1e-12 && face.dot(normal) <= 0.0 {
                return Err(format!("meshkit {name}: a triangle is wound clockwise seen from outside"));
            }
        }
    }
    Ok(())
}
