//! The sixteen. Each is a piece of junk that used to call out to somebody, one idea you can say
//! in five words, and a black cut-out nothing else in the crowd shares.
//!
//! Model space: feet at y = -0.6, facing -Z, +X its right hand (left limbs at -X). Joints are
//! where the GPU swings a part about (`meshkit::LimbTag`); eyes, dials and lamps are discs the
//! shader draws on (`Part`), and their vertex colour is what is left of them far away.

use super::{Hop, Manner, Part};
use crate::content::enemies::EnemyKind;
use crate::meshkit::{at, tone, LimbTag, MeshData};
use bevy::prelude::*;
use std::cell::Cell;
use std::f32::consts::{PI, TAU};
use LimbTag::{ArmL, ArmR, Drill, Gape, Jaw, LegL, LegR, Lid, Odd, Peek, Rattle, Roll, Sheet, Slide, Spin, Sway, Swell, Thump, Unfold, WingL, WingR};

pub(super) const BONE: Color = Color::srgb(0.97, 0.94, 0.84);
pub(super) const BRASS: Color = Color::srgb(0.80, 0.56, 0.24);
pub(super) const STEEL: Color = Color::srgb(0.66, 0.70, 0.80);
pub(super) const RUBBER: Color = Color::srgb(0.16, 0.15, 0.21);
/// The inside of a mouth.
pub(super) const MAW: Color = Color::srgb(0.13, 0.05, 0.12);

/// Left and right: the side it is on, its leg, its arm.
pub(super) const SIDES: [(f32, LimbTag, LimbTag); 2] = [(-1.0, LegL, ArmL), (1.0, LegR, ArmR)];

pub(super) fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

pub(super) const fn rgb(r: f32, g: f32, b: f32) -> Color {
    Color::srgb(r, g, b)
}

/// A colour as `paint_since` sees it.
pub(super) fn linear(c: Color) -> Vec3 {
    let l = c.to_linear();
    v(l.red, l.green, l.blue)
}

// ─── the few shapes everything is made of ───────────────────────────────────

thread_local! {
    /// Is a far-off copy being built? The models are plain functions, called once each at load;
    /// the copy is the same function with every shape below cut half as fine (`coarsely`).
    static COARSE: Cell<bool> = const { Cell::new(false) };
}

/// Whatever `f` builds, for a body a few dozen pixels tall.
pub(super) fn coarsely<T>(f: impl FnOnce() -> T) -> T {
    COARSE.set(true);
    let out = f();
    COARSE.set(false);
    out
}

/// `n` pieces, or half as many (never fewer than `least`) in a coarse copy.
pub(super) fn cut(n: usize, least: usize) -> usize {
    if COARSE.get() { n.div_ceil(2).max(least.min(n)) } else { n }
}

/// A profile without the points a coarse copy would not show: whatever lies within 3 cm of the
/// line between its neighbours.
fn plain(profile: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let n = profile.len();
    if !COARSE.get() || n < 3 {
        return profile.to_vec();
    }
    let v2 = |p: (f32, f32)| Vec2::new(p.0, p.1);
    let (a, b) = (v2(profile[0]), v2(profile[n - 1]));
    let off = |p: (f32, f32)| {
        let t = ((v2(p) - a).dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
        v2(p).distance(a.lerp(b, t))
    };
    let (i, far) = (1..n - 1).map(|i| (i, off(profile[i]))).max_by(|x, y| x.1.total_cmp(&y.1)).unwrap_or((1, 0.0));
    if far < 0.03 {
        return vec![profile[0], profile[n - 1]];
    }
    let mut out = plain(&profile[..=i]);
    out.pop();
    out.extend(plain(&profile[i..]));
    out
}

pub(super) fn ball(m: &mut MeshData, c: Vec3, r: Vec3, seg: usize, rings: usize, color: Color) {
    m.add_ball(r, cut(seg, 4), cut(rings, 2), at(c), color);
}

/// Through `path`, `radii` thick at each point of it.
pub(super) fn tube(m: &mut MeshData, path: &[Vec3], radii: &[f32], seg: usize, color: Color) {
    m.add_tube(path, radii, cut(seg, 3), Transform::IDENTITY, color);
}

/// A sheet over (0..1, 0..1), seen from the side d/du x d/dv points to.
pub(super) fn sheet(m: &mut MeshData, nu: usize, nv: usize, f: impl Fn(f32, f32) -> Vec3, color: Color) {
    m.add_patch(cut(nu, 2), cut(nv, 1), f, Transform::IDENTITY, color);
}

/// A pillow: a soft-cornered box, the harder the squarer.
pub(super) fn pillow(m: &mut MeshData, c: Vec3, half: Vec3, hard: f32, color: Color) {
    m.add_squircle(half, hard, cut(1, 0) as u32, at(c), color);
}

/// Stands +Y along `dir`.
pub(super) fn along(p: Vec3, dir: Vec3) -> Transform {
    Transform::from_translation(p).with_rotation(Quat::from_rotation_arc(Vec3::Y, dir.normalize()))
}

/// A profile (radius, how far along `dir`) turned about the line from `p` along `dir`.
pub(super) fn turned(m: &mut MeshData, p: Vec3, dir: Vec3, profile: &[(f32, f32)], seg: usize, color: Color) {
    m.add_lathe(&plain(profile), cut(seg, 3), along(p, dir), color);
}

/// A straight rod, open at both ends (they are always inside something).
pub(super) fn rod(m: &mut MeshData, a: Vec3, b: Vec3, ra: f32, rb: f32, seg: usize, color: Color) {
    let l = (b - a).length();
    turned(m, a, b - a, &[(ra, 0.0), (rb, l)], seg, color);
}

/// Rods end to end, tapering, and mitred where they meet: butted together they gape on the
/// outside of the bend, and you look straight into an elbow.
pub(super) fn wire(m: &mut MeshData, path: &[Vec3], ra: f32, rb: f32, seg: usize, color: Color) {
    let (last, seg) = (path.len() - 1, cut(seg, 3));
    let dir = |i: usize| (path[i + 1] - path[i]).normalize();
    let mut side = dir(0).any_orthonormal_vector();
    let (mut verts, mut norms, mut tris) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..last {
        let d = dir(i);
        if i > 0 {
            // (carried round the bend, so that both rods cut the joint at the same points)
            side = Quat::from_rotation_arc(dir(i - 1), d) * side;
        }
        let up = side.cross(d);
        let base = verts.len() as u32;
        for k in [i, i + 1] {
            let end = k == 0 || k == last;
            let square = if end { d } else { (dir(k - 1) + dir(k)).normalize_or(d) };
            // a gentle bend is one bent rod to the light, a sharp one is a joint
            let soft = !end && dir(k - 1).dot(dir(k)) > 0.77;
            let r = ra + (rb - ra) * k as f32 / last as f32;
            for j in 0..seg {
                let (s, c) = (j as f32 / seg as f32 * TAU).sin_cos();
                let out = side * c + up * s;
                let cut = out - d * (out.dot(square) / d.dot(square).max(0.2));
                verts.push(path[k] + cut.clamp_length_max(1.6) * r);
                norms.push(if soft { (out - square * out.dot(square)).normalize() } else { out });
            }
        }
        for j in 0..seg as u32 {
            let (a, b) = (base + j, base + (j + 1) % seg as u32);
            tris.extend([a, a + seg as u32, b, b, a + seg as u32, b + seg as u32]);
        }
    }
    m.push(&verts, &norms, &tris, Transform::IDENTITY, color);
}

/// A point: a tooth, a claw, a spine.
pub(super) fn spike(m: &mut MeshData, p: Vec3, dir: Vec3, r: f32, h: f32, seg: usize, color: Color) {
    turned(m, p, dir, &[(r, 0.0), (r * 0.62, h * 0.55), (0.0, h)], seg, color);
}

/// A low dome (or a flat disc) the shader draws on, facing `out`.
#[allow(clippy::too_many_arguments)]
pub(super) fn disc(m: &mut MeshData, p: Vec3, out: Vec3, r: f32, bulge: f32, seg: usize, part: Part, param: usize, color: Color) {
    let out = out.normalize();
    let right = out.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
    let up = right.cross(out);
    let mark = m.mark();
    // (cut fine even in a coarse copy: it is a face)
    let dome: &[(f32, f32)] = if bulge > 0.0 && !COARSE.get() { &[(r, 0.0), (0.70 * r, 0.52 * bulge), (0.0, bulge)] } else { &[(r, 0.0), (0.0, bulge)] };
    m.add_lathe(dome, cut(seg, 8), along(p, out), color);
    m.uv_since(mark, |_, q| part.uv(param, Vec2::new((q - p).dot(right), (q - p).dot(up)) / r));
}

/// An eye. Which side of the nose it is on comes from which side of the face it is on.
pub(super) fn eye(m: &mut MeshData, p: Vec3, out: Vec3, r: f32, color: Color) {
    let side = if p.x > 0.02 {
        0
    } else if p.x < -0.02 {
        2
    } else {
        1
    };
    disc(m, p, out, r, r * 0.42, 10, Part::Eye, side, color);
}

/// Shade painted on: light falls from above, and what faces the ground is cooler and darker.
pub(super) fn shade(m: &mut MeshData, mark: usize) {
    m.paint_since(mark, |_, n, c| {
        let k = 0.5 - 0.5 * n.y;
        c * Vec3::new(1.06, 1.05, 1.02).lerp(Vec3::new(0.60, 0.62, 0.78), k * k)
    });
}

/// Thin things: seen from the side they are all edge, and an elite's light would drown them.
fn flat(m: &mut MeshData, mark: usize) {
    m.uv_since(mark, |_, _| Part::Paint.uv(1, Vec2::ZERO));
}

/// A round body on the lathe that other parts can be set into.
pub(super) struct Pot<'a> {
    pub at: Vec3,
    pub wide: f32,
    pub deep: f32,
    pub profile: &'a [(f32, f32)],
}

impl Pot<'_> {
    pub fn add(&self, m: &mut MeshData, seg: usize, color: Color) {
        let (mark, seg) = (m.mark(), cut(seg, 6));
        // a flat side to the front, or the middle of the face would be an edge
        let q = Quat::from_rotation_y(PI / seg as f32 + PI * 0.5);
        m.add_lathe(&plain(self.profile), seg, Transform::from_rotation(q), color);
        let (c, w, d) = (self.at, self.wide, self.deep);
        m.deform_since(mark, |p| c + p * Vec3::new(w, 1.0, d));
    }

    /// The point `side` radians round from the front (toward its right hand) at height `y`, and
    /// which way is out there.
    pub fn on(&self, side: f32, y: f32) -> (Vec3, Vec3) {
        let w = self.profile.windows(2).find(|w| y >= w[0].1 && y <= w[1].1).unwrap_or(&self.profile[..2]);
        let (a, b) = (w[0], w[1]);
        let dy = (b.1 - a.1).max(1e-4);
        let r = a.0 + (b.0 - a.0) * ((y - a.1) / dy).clamp(0.0, 1.0);
        let p = self.at + v(side.sin() * r * self.wide, y, -side.cos() * r * self.deep);
        let n = v(side.sin() / self.wide, -(b.0 - a.0) / dy, -side.cos() / self.deep);
        (p, n.normalize())
    }

    /// Where a line from its middle comes out, and which way is out there.
    pub fn toward(&self, dir: Vec3) -> (Vec3, Vec3) {
        let ring = |y: f32| {
            let w = self.profile.windows(2).find(|w| y >= w[0].1 && y <= w[1].1)?;
            Some(w[0].0 + (w[1].0 - w[0].0) * ((y - w[0].1) / (w[1].1 - w[0].1).max(1e-4)))
        };
        let within = |t: f32| ring(dir.y * t).is_some_and(|r| Vec2::new(dir.x / self.wide, dir.z / self.deep).length() * t < r);
        let (mut a, mut b) = (0.0, 2.0);
        for _ in 0..18 {
            let t = (a + b) * 0.5;
            if within(t) { a = t } else { b = t }
        }
        (self.at + dir * a, dir.normalize())
    }

    /// Paint a patch on it: an oval `half` (radians, height) round `centre`.
    pub fn patch(&self, m: &mut MeshData, centre: (f32, f32), half: (f32, f32), seg: usize, color: Color) {
        self.patch_as(m, centre, half, seg, 0.014, color);
    }

    pub fn patch_as(&self, m: &mut MeshData, centre: (f32, f32), half: (f32, f32), seg: usize, lift: f32, color: Color) {
        let f = |u: f32, w: f32| {
            let (a, k) = (-u * TAU, 1.0 - w);
            let (p, n) = self.on(centre.0 + half.0 * k * a.cos(), centre.1 + half.1 * k * a.sin());
            p + n * lift
        };
        m.add_patch(cut(seg, 6), cut(2, 1), f, Transform::IDENTITY, color);
    }
}

/// A rounded rectangle, counter-clockwise, `n` steps to a corner.
pub(super) fn round_rect(w: f32, h: f32, r: f32, n: usize) -> Vec<Vec2> {
    let mut out = Vec::new();
    for (k, (sx, sy)) in [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)].into_iter().enumerate() {
        let c = Vec2::new(sx * (w * 0.5 - r), sy * (h * 0.5 - r));
        for i in 0..=n {
            let a = (k as f32 - 1.0 + i as f32 / n as f32) * PI * 0.5;
            out.push(c + Vec2::new(a.cos(), a.sin()) * r);
        }
    }
    out
}

/// A flat plate facing the front (-Z).
pub(super) fn plate(m: &mut MeshData, c: Vec3, w: f32, h: f32, color: Color) {
    let (x, y) = (w * 0.5, h * 0.5);
    m.add_quad([c + v(x, -y, 0.0), c + v(-x, -y, 0.0), c + v(-x, y, 0.0), c + v(x, y, 0.0)], color);
}

/// A leg of the crowd: a stub from the hip to the ankle and a foot flat on the ground.
#[allow(clippy::too_many_arguments)]
fn stub(m: &mut MeshData, tag: LimbTag, hip: Vec3, foot: Vec3, r: f32, sole: Vec3, leg: Color, shoe: Color) {
    m.set_limb(tag, hip);
    rod(m, hip, foot + v(0.0, sole.y * 0.4, 0.0), r, r * 0.85, 6, leg);
    ball(m, foot + v(0.0, 0.0, -sole.z * 0.28), sole, 6, 3, shoe);
}

// ─── how they carry themselves ──────────────────────────────────────────────

pub(super) fn manner(kind: EnemyKind) -> Manner {
    use EnemyKind::*;
    let m = Manner::default();
    match kind {
        // half asleep, and pleased to have found somebody
        Shambler => Manner { steps: 5.0, lift: 0.13, bounce: 0.025, lean: 0.14, waddle: 0.20, arms: 0.14, jaw: -0.62, lid: 0.30, temper: -0.22, pupil: 0.40, eye: rgb(1.0, 0.97, 0.78), skin: rgb(0.24, 0.60, 0.42), ..m },
        Sprinter => Manner { steps: 2.0, duty: 0.36, lift: 0.24, bounce: 0.07, lean: 0.40, waddle: 0.05, squash: 0.16, hop: Hop::Bound, arms: 1.05, eye: rgb(0.80, 1.0, 0.66), ..m },
        Bruiser => Manner { steps: 3.4, duty: 0.70, lift: 0.13, bounce: 0.05, lean: 0.12, waddle: 0.15, squash: 0.13, hop: Hop::Stomp, arms: 0.30, jaw: -0.75, lid: 0.20, temper: 0.42, pupil: 0.30, eye: rgb(1.0, 0.92, 0.74), skin: rgb(0.20, 0.17, 0.24), loose: 0.8, ..m },
        Spitter => Manner { steps: 4.4, duty: 0.66, lift: 0.09, bounce: 0.05, lean: 0.10, waddle: 0.12, ripple: 1.4, spin: 3.4, lid: 0.22, temper: 0.10, pupil: 0.44, eye: rgb(1.0, 0.94, 0.62), skin: rgb(0.40, 0.25, 0.66), ..m },
        Ufo => Manner { hop: Hop::Air, lean: 0.20, waddle: 0.0, squash: 0.0, bounce: 0.0, eye: rgb(1.0, 0.95, 0.70), skin: rgb(0.62, 0.86, 0.50), ..m },
        Burrower => Manner { steps: 4.0, lift: 0.08, bounce: 0.03, lean: 0.20, waddle: 0.17, arms: 0.55, lid: 0.12, temper: 0.30, pupil: 0.30, eye: rgb(1.0, 0.84, 0.36), skin: rgb(0.20, 0.17, 0.16), ..m },
        Beamer => Manner { steps: 2.4, duty: 0.70, lift: 0.22, bounce: 0.03, lean: 0.06, waddle: 0.06, squash: 0.04, ripple: 0.8, pupil: 0.22, eye: rgb(1.0, 0.72, 0.90), glow: 1.0, ..m },
        Lobber => Manner { steps: 6.0, duty: 0.64, lift: 0.10, bounce: 0.02, lean: 0.06, waddle: 0.07, squash: 0.06, ripple: 1.3, arms: 0.16, lid: 0.10, temper: 0.16, pupil: 0.42, eye: rgb(1.0, 0.95, 0.76), skin: rgb(0.80, 0.60, 0.42), loose: 0.7, ..m },
        Ghost => Manner { hop: Hop::Air, lean: 0.16, waddle: 0.0, squash: 0.0, bounce: 0.0, arms: 0.2, eye: rgb(0.80, 0.90, 1.0), ..m },
        Rollo => Manner { steps: 1.0, hop: Hop::Still, lean: 0.0, waddle: 0.0, squash: 0.0, bounce: 0.0, lid: 0.24, temper: 0.35, pupil: 0.40, eye: rgb(1.0, 0.95, 0.72), skin: rgb(0.26, 0.36, 0.48), ..m },
        Trencher => Manner { steps: 5.0, duty: 0.62, lift: 0.10, bounce: 0.02, lean: 0.04, waddle: 0.08, squash: 0.05, ripple: 1.1, arms: 0.35, jaw: -0.5, lid: 0.18, temper: 0.42, pupil: 0.34, eye: rgb(1.0, 0.90, 0.56), skin: rgb(0.34, 0.22, 0.16), ..m },
        AegisDrone => Manner { hop: Hop::Air, lean: 0.10, waddle: 0.0, squash: 0.0, bounce: 0.0, spin: 23.0, lid: 0.0, temper: -0.35, pupil: 0.26, eye: rgb(1.0, 0.98, 0.90), skin: rgb(0.44, 0.48, 0.58), ..m },
        Sunskimmer => Manner { hop: Hop::Air, lean: 0.0, waddle: 0.0, squash: 0.0, bounce: 0.0, lid: 0.06, temper: 0.0, pupil: 0.58, eye: rgb(1.0, 0.96, 0.80), skin: rgb(0.72, 0.42, 0.18), ..m },
        BeaconTick => Manner { steps: 7.0, duty: 0.56, lift: 0.12, bounce: 0.03, lean: 0.06, waddle: 0.10, squash: 0.08, ripple: 1.2, lid: 0.0, pupil: 0.36, eye: rgb(0.96, 0.98, 1.0), skin: rgb(0.24, 0.22, 0.32), loose: 1.6, ..m },
        Mimic => Manner { steps: 1.0, duty: 0.40, lift: 0.18, bounce: 0.0, hop: Hop::Still, lean: 0.0, waddle: 0.10, squash: 0.14, jaw: 1.20, lid: 0.0, temper: 0.55, pupil: 0.30, glow: 1.6, eye: rgb(1.0, 0.92, 0.45), skin: rgb(0.10, 0.05, 0.08), ripple: 0.9, ..m },
        BeamerPrime => Manner { steps: 6.0, duty: 0.66, lift: 0.14, bounce: 0.02, lean: 0.04, waddle: 0.05, squash: 0.03, ripple: 1.15, pupil: 0.20, eye: rgb(1.0, 0.66, 0.94), glow: 1.0, ..m },
        Splitshroom | ChorusNode | OrbiterWisp | Graviton | Tidewalker | StaticHerald | GlowsporeHorror => super::neighbours::manner(kind),
        WindUp => super::toys::manner(kind),
    }
}

// ─── who they are ───────────────────────────────────────────────────────────

pub(super) fn model(kind: EnemyKind) -> MeshData {
    use EnemyKind::*;
    let own = kind.def().color;
    match kind {
        Shambler => shambler(own),
        Sprinter => sprinter(own),
        Bruiser => bruiser(own),
        Spitter => spitter(own),
        Ufo => ufo(own),
        Burrower => burrower(own),
        Beamer => beamer(own),
        Lobber => lobber(own),
        Ghost => ghost(own),
        Rollo => rollo(own),
        Trencher => trencher(own),
        AegisDrone => aegis_drone(own),
        Sunskimmer => sunskimmer(own),
        BeaconTick => beacon_tick(own),
        Mimic => mimic(),
        BeamerPrime => beamer_prime(own),
        Splitshroom | ChorusNode | OrbiterWisp | Graviton | Tidewalker | StaticHerald | GlowsporeHorror => super::neighbours::model(kind),
        WindUp => super::toys::model(kind),
    }
}

/// A gumdrop that sleepwalks.
fn shambler(mint: Color) -> MeshData {
    let (pale, deep) = (rgb(0.84, 0.97, 0.76), rgb(0.18, 0.54, 0.40));
    let mut m = MeshData::new();
    let body = Pot {
        at: Vec3::ZERO,
        wide: 1.0,
        deep: 0.94,
        profile: &[(0.0, -0.33), (0.34, -0.32), (0.440, -0.24), (0.455, -0.11), (0.415, 0.09), (0.335, 0.34), (0.195, 0.54), (0.0, 0.62)],
    };
    body.add(&mut m, 12, mint);
    body.patch(&mut m, (0.0, -0.155), (0.72, 0.155), 11, pale);
    body.patch(&mut m, (0.0, 0.065), (0.46, 0.085), 8, MAW);
    shade(&mut m, 0);
    // two eyes that came off different things: which side the big one is on is up to the individual
    // (it sticks out past the side of its head, so they both have a back to them)
    for (side, y, r) in [(-0.44, 0.285, 0.185), (0.46, 0.295, 0.128)] {
        let (p, n) = body.on(side, y);
        let (p, out) = (p + n * 0.012, (n + v(0.0, 0.05, -1.1)).normalize());
        m.set_limb(Odd, p);
        eye(&mut m, p, out, r, BONE);
        turned(&mut m, p, -out, &[(r, 0.0), (0.0, r * 0.54)], 10, tone(BONE, 0.72));
    }
    // an underbite, one tooth to its name (the joint's x is how far across that may turn out to be)
    let mark = m.mark();
    m.set_limb(Jaw, v(0.0, 0.03, -0.24));
    ball(&mut m, v(0.0, -0.015, -0.375), v(0.245, 0.080, 0.135), 8, 3, mint);
    shade(&mut m, mark);
    m.set_limb(Jaw, v(0.16, 0.03, -0.24));
    spike(&mut m, v(-0.08, 0.03, -0.46), v(-0.05, 1.0, -0.12), 0.055, 0.155, 5, BONE);
    // arms held out in front, hands asleep on the ends of them
    for (s, leg, arm) in SIDES {
        let mark = m.mark();
        m.set_limb(arm, v(0.38 * s, -0.04, -0.10));
        // (thin out of the shoulder and thick at the mitten)
        let path = [v(0.33 * s, -0.05, 0.06), v(0.41 * s, 0.00, -0.38), v(0.37 * s, -0.09, -0.62)];
        tube(&mut m, &path, &[0.0, 0.074, 0.100], 6, mint);
        m.paint_since(mark, |p, _, c| if p.z < -0.53 { c.lerp(linear(deep), 0.8) } else { c });
        stub(&mut m, leg, v(0.18 * s, -0.27, 0.0), v(0.20 * s, -0.525, 0.0), 0.100, v(0.145, 0.078, 0.205), deep, pale);
        shade(&mut m, mark);
    }
    // the bent aerial it was calling with
    m.set_limb(Sway, v(0.02, 0.58, 0.0));
    wire(&mut m, &[v(0.02, 0.58, 0.0), v(0.03, 0.80, 0.02), v(0.15, 0.93, 0.03), v(0.27, 0.86, 0.03)], 0.026, 0.018, 4, deep);
    let mark = m.mark();
    ball(&mut m, v(0.30, 0.835, 0.03), Vec3::splat(0.072), 6, 3, rgb(0.86, 1.0, 0.52));
    m.uv_since(mark, |_, _| Part::Bulb.uv(0, Vec2::ZERO));
    m
}

/// An alarm clock nobody turned off.
fn sprinter(tin: Color) -> MeshData {
    let (deep, dark) = (rgb(0.86, 0.58, 0.10), rgb(0.27, 0.19, 0.16));
    let mut m = MeshData::new();
    let y = 0.10;
    turned(&mut m, v(0.0, y, 0.16), Vec3::NEG_Z, &[(0.0, 0.0), (0.27, 0.005), (0.375, 0.08), (0.385, 0.24)], 14, deep);
    turned(&mut m, v(0.0, y, -0.08), Vec3::NEG_Z, &[(0.385, 0.0), (0.432, 0.02), (0.432, 0.080), (0.36, 0.100)], 14, tin);
    shade(&mut m, 0);
    disc(&mut m, v(0.0, y, -0.168), Vec3::NEG_Z, 0.368, 0.03, 14, Part::Clock, 0, rgb(0.93, 0.88, 0.72));
    // two bells like ears, and what rattles between them
    for (s, leg, arm) in SIDES {
        m.set_limb(LimbTag::Body, Vec3::ZERO);
        let mark = m.mark();
        let d = v(0.50 * s, 1.0, 0.0).normalize();
        let b = v(0.21 * s, y + 0.34, 0.03);
        rod(&mut m, b - d * 0.02, b + d * 0.12, 0.026, 0.026, 4, dark);
        turned(&mut m, b + d * 0.075, d, &[(0.0, 0.02), (0.178, 0.0), (0.170, 0.080), (0.112, 0.155), (0.0, 0.184)], 9, tin);
        m.set_limb(leg, v(0.14 * s, -0.22, 0.02));
        rod(&mut m, v(0.14 * s, -0.20, 0.02), v(0.15 * s, -0.53, 0.02), 0.040, 0.036, 5, dark);
        ball(&mut m, v(0.15 * s, -0.53, -0.05), v(0.095, 0.07, 0.165), 6, 3, dark);
        // little fists, pumping
        m.set_limb(arm, v(0.40 * s, 0.08, 0.02));
        wire(&mut m, &[v(0.39 * s, 0.09, 0.02), v(0.55 * s, -0.05, 0.06), v(0.52 * s, -0.02, -0.17)], 0.028, 0.028, 4, dark);
        ball(&mut m, v(0.52 * s, -0.015, -0.20), Vec3::splat(0.090), 6, 3, BONE);
        shade(&mut m, mark);
    }
    m.set_limb(Rattle, v(0.0, y + 0.36, 0.03));
    rod(&mut m, v(0.0, y + 0.36, 0.03), v(0.0, y + 0.60, 0.03), 0.018, 0.018, 4, dark);
    ball(&mut m, v(0.0, y + 0.61, 0.03), v(0.080, 0.055, 0.055), 6, 3, STEEL);
    // the key in its back is still turning
    m.set_limb(Drill, v(0.0, y, 0.2));
    rod(&mut m, v(0.0, y, 0.14), v(0.0, y, 0.27), 0.024, 0.024, 4, dark);
    for s in [-1.0, 1.0] {
        ball(&mut m, v(0.090 * s, y, 0.29), v(0.095, 0.068, 0.022), 6, 2, BONE);
    }
    m
}

/// A boombox with fists.
fn bruiser(brick: Color) -> MeshData {
    let (dark, chrome) = (rgb(0.33, 0.10, 0.13), rgb(0.78, 0.78, 0.84));
    let mut m = MeshData::new();
    let y = 0.12;
    let shell = round_rect(1.26, 0.84, 0.15, 2);
    m.add_extrude(&shell, 0.44, 0.045, at(v(0.0, y, 0.0)), brick);
    // a silver front
    m.add_extrude(&round_rect(1.13, 0.71, 0.10, 2), 0.03, 0.01, at(v(0.0, y, -0.224)), chrome);
    shade(&mut m, 0);
    let front = -0.243;
    // the level meter is a pair of brows' worth of temper
    let mark = m.mark();
    plate(&mut m, v(0.0, y + 0.295, front), 0.62, 0.075, rgb(0.55, 0.95, 0.62));
    m.uv_since(mark, |i, _| Part::Lamps.uv(1, [Vec2::new(1.0, -1.0), Vec2::new(-1.0, -1.0), Vec2::new(-1.0, 1.0), Vec2::new(1.0, 1.0)][i % 4]));
    for s in [-1.0, 1.0] {
        let c = v(0.325 * s, y + 0.075, front);
        // (the surround pumps with the cone and reaches back inside: a cone that jumped out on
        // its own would hang in the air beside the box)
        m.set_limb(Thump, c + v(0.0, 0.0, 0.5));
        turned(&mut m, c + v(0.0, 0.0, 0.11), Vec3::NEG_Z, &[(0.235, 0.0), (0.235, 0.145), (0.195, 0.155)], 12, RUBBER);
        disc(&mut m, c + v(0.0, 0.0, -0.030), Vec3::NEG_Z, 0.205, 0.05, 12, Part::Speaker, if s > 0.0 { 0 } else { 2 }, BONE);
    }
    // the cassette door: hinged at the chin, and it has been chewing tape
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    let lip = y - 0.165;
    plate(&mut m, v(0.0, lip - 0.09, front - 0.002), 0.60, 0.20, MAW);
    for i in 0..5 {
        spike(&mut m, v((i as f32 - 2.0) * 0.115, lip + 0.012, front - 0.02), Vec3::NEG_Y, 0.044, 0.085, 4, BONE);
    }
    let hinge = v(0.0, y - 0.355, front);
    m.set_limb(Jaw, hinge);
    m.add_box(v(0.60, 0.13, 0.05), at(hinge + v(0.0, 0.055, -0.03)), dark);
    plate(&mut m, hinge + v(0.0, 0.055, -0.057), 0.30, 0.07, rgb(0.85, 0.78, 0.60));
    for s in [-1.0, 1.0] {
        disc(&mut m, hinge + v(0.075 * s, 0.055, -0.058), Vec3::NEG_Z, 0.027, 0.004, 6, Part::Paint, 0, RUBBER);
    }
    for i in 0..4 {
        spike(&mut m, hinge + v((i as f32 - 1.5) * 0.115, 0.115, -0.028), Vec3::Y, 0.044, 0.085, 4, BONE);
    }
    // the handle it was carried by, and an aerial nobody folded away
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    let top = y + 0.41;
    wire(&mut m, &[v(-0.45, top - 0.02, 0.0), v(-0.42, top + 0.17, 0.0), v(0.42, top + 0.17, 0.0), v(0.45, top - 0.02, 0.0)], 0.045, 0.045, 6, chrome);
    m.set_limb(Sway, v(0.53, top, 0.12));
    wire(&mut m, &[v(0.53, top - 0.02, 0.12), v(0.72, top + 0.42, 0.14)], 0.020, 0.012, 4, chrome);
    ball(&mut m, v(0.725, top + 0.44, 0.14), Vec3::splat(0.036), 5, 3, chrome);
    for (s, leg, arm) in SIDES {
        let mark = m.mark();
        let shoulder = v(0.60 * s, y + 0.16, 0.0);
        m.set_limb(arm, shoulder);
        ball(&mut m, shoulder + v(0.05 * s, 0.0, 0.0), v(0.15, 0.17, 0.17), 7, 4, dark);
        let fist = v(0.88 * s, -0.33, -0.10);
        wire(&mut m, &[shoulder + v(0.06 * s, -0.04, 0.0), v(0.93 * s, -0.02, 0.05), fist], 0.085, 0.14, 7, brick);
        pillow(&mut m, fist + v(0.0, -0.05, 0.0), v(0.19, 0.18, 0.21), 3.2, chrome);
        ball(&mut m, fist + v(-0.15 * s, -0.03, -0.12), v(0.075, 0.07, 0.11), 5, 3, chrome);
        // and very small shoes
        stub(&mut m, leg, v(0.27 * s, -0.26, 0.0), v(0.28 * s, -0.53, 0.0), 0.10, v(0.15, 0.07, 0.20), dark, RUBBER);
        shade(&mut m, mark);
    }
    m
}

/// A toad that swallowed a gramophone.
fn spitter(hide: Color) -> MeshData {
    let (pale, deep) = (rgb(0.88, 0.80, 1.0), rgb(0.35, 0.21, 0.62));
    let mut m = MeshData::new();
    let body = Pot {
        at: v(0.0, -0.18, 0.06),
        wide: 1.12,
        deep: 1.0,
        profile: &[(0.0, -0.33), (0.26, -0.31), (0.40, -0.20), (0.45, -0.04), (0.40, 0.13), (0.26, 0.26), (0.0, 0.32)],
    };
    body.add(&mut m, 12, hide);
    body.patch(&mut m, (0.0, -0.19), (0.85, 0.115), 12, pale);
    shade(&mut m, 0);
    for (s, leg, _) in SIDES {
        let mark = m.mark();
        // eyes on top, the way a toad wears them
        let e = v(0.235 * s, 0.20, -0.10);
        ball(&mut m, e, v(0.180, 0.185, 0.175), 9, 5, hide);
        // haunches, and big flat feet
        m.set_limb(leg, v(0.42 * s, -0.28, 0.24));
        ball(&mut m, v(0.45 * s, -0.33, 0.24), v(0.15, 0.20, 0.23), 7, 4, deep);
        ball(&mut m, v(0.52 * s, -0.555, 0.10), v(0.15, 0.045, 0.21), 6, 3, deep);
        m.set_limb(leg, v(0.32 * s, -0.34, -0.18));
        rod(&mut m, v(0.32 * s, -0.32, -0.16), v(0.40 * s, -0.55, -0.24), 0.065, 0.05, 5, deep);
        ball(&mut m, v(0.40 * s, -0.56, -0.29), v(0.10, 0.04, 0.13), 6, 3, deep);
        // cheeks
        m.set_limb(Swell, v(0.30 * s, -0.13, -0.24));
        ball(&mut m, v(0.33 * s, -0.10, -0.24), v(0.150, 0.140, 0.150), 8, 5, pale);
        shade(&mut m, mark);
        m.set_limb(LimbTag::Body, Vec3::ZERO);
        eye(&mut m, e + v(0.025 * s, 0.035, -0.110), v(0.28 * s, 0.24, -1.0), 0.150, BONE);
    }
    // the horn it sings through: eight petals of brass
    let mark = m.mark();
    let (root, dir) = (v(0.0, -0.18, -0.30), v(0.0, 0.10, -1.0).normalize());
    turned(&mut m, root, dir, &[(0.095, 0.0), (0.100, 0.14), (0.135, 0.255), (0.195, 0.335), (0.275, 0.375)], 16, BRASS);
    let inner = m.mark();
    turned(&mut m, root, dir, &[(0.275, 0.375), (0.185, 0.325), (0.110, 0.22), (0.0, 0.12)], 16, rgb(1.0, 0.82, 0.42));
    m.uv_since(inner, |_, _| Part::Hot.uv(0, Vec2::ZERO));
    m.paint_since(inner, |p, _, c| c.lerp(linear(MAW), (1.0 - ((p - root).dot(dir) - 0.14) / 0.20).clamp(0.0, 1.0)));
    m.deform_since(mark, |p| {
        let d = p - root;
        let h = d.dot(dir);
        let side = d - dir * h;
        let a = side.dot(Vec3::X).atan2(side.dot(Vec3::X.cross(dir)));
        let k = ((h - 0.22) / 0.155).clamp(0.0, 1.0);
        p + side * 0.13 * k * (a * 8.0).cos()
    });
    // the record is still going round
    let hub = v(0.0, 0.135, 0.22);
    m.set_limb(Spin, hub);
    let mark = m.mark();
    turned(&mut m, hub, Vec3::Y, &[(0.31, -0.012), (0.31, 0.014), (0.115, 0.018)], 14, rgb(0.10, 0.09, 0.14));
    // a shine that turns with it, or nobody would see it turn
    m.paint_since(mark, |p, _, c| {
        let a = (p.x - hub.x).atan2(p.z - hub.z);
        if (a * 2.0).cos() > 0.72 { c * 4.5 } else { c }
    });
    turned(&mut m, hub, Vec3::Y, &[(0.115, 0.018), (0.10, 0.026), (0.0, 0.026)], 10, rgb(0.98, 0.85, 0.40));
    m
}

/// One bored pilot, one saucer.
fn ufo(hull: Color) -> MeshData {
    let (under, trim) = (rgb(0.20, 0.46, 0.62), rgb(0.94, 0.97, 0.98));
    let mut m = MeshData::new();
    turned(&mut m, Vec3::ZERO, Vec3::Y, &[(0.0, -0.25), (0.17, -0.25), (0.26, -0.19), (0.46, -0.13), (0.655, -0.045)], 18, under);
    turned(&mut m, Vec3::ZERO, Vec3::Y, &[(0.655, 0.050), (0.56, 0.090), (0.44, 0.115)], 18, hull);
    turned(&mut m, Vec3::ZERO, Vec3::Y, &[(0.44, 0.095), (0.44, 0.145), (0.385, 0.150)], 18, trim);
    shade(&mut m, 0);
    // running lights: eighteen panes, one lamp each, so none is cut by a seam
    let mark = m.mark();
    let band = |u: f32, h: f32| {
        let a = -u * TAU;
        v(a.cos() * 0.655, -0.045 + 0.095 * h, a.sin() * 0.655)
    };
    sheet(&mut m, 18, 1, band, under);
    m.uv_since(mark, |i, _| Part::Lamps.uv(0, Vec2::new((i % 19) as f32 / 8.0 - 1.125, (i / 19) as f32 * 2.0 - 1.0)));
    // the glass, and whoever is behind it (the shader draws him)
    let mark = m.mark();
    turned(&mut m, Vec3::ZERO, Vec3::Y, &[(0.385, 0.10), (0.390, 0.22), (0.335, 0.37), (0.205, 0.48), (0.0, 0.525)], 14, rgb(0.42, 0.66, 0.70));
    m.uv_since(mark, |_, _| Part::Glass.uv(0, Vec2::ZERO));
    // what it shoots with, and three feet it has never once used
    disc(&mut m, v(0.0, -0.235, 0.0), Vec3::NEG_Y, 0.155, 0.075, 10, Part::Hot, 0, rgb(0.70, 0.95, 0.98));
    for i in 0..3 {
        let a = i as f32 / 3.0 * TAU + PI * 0.5;
        ball(&mut m, v(a.cos() * 0.40, -0.19, a.sin() * 0.40), v(0.075, 0.075, 0.075), 6, 4, trim);
    }
    m
}

/// A mole in welding goggles.
fn burrower(fur: Color) -> MeshData {
    let (pale, pink) = (rgb(0.96, 0.84, 0.62), rgb(0.90, 0.62, 0.66));
    let mut m = MeshData::new();
    let body = Pot {
        at: v(0.0, -0.06, 0.05),
        wide: 1.04,
        deep: 1.0,
        profile: &[(0.0, -0.43), (0.27, -0.40), (0.415, -0.27), (0.45, -0.08), (0.41, 0.12), (0.33, 0.29), (0.19, 0.41), (0.0, 0.45)],
    };
    body.add(&mut m, 12, fur);
    body.patch(&mut m, (0.0, -0.22), (0.70, 0.17), 12, pale);
    // a snout for the drill to sit in
    turned(&mut m, v(0.0, 0.00, -0.26), Vec3::NEG_Z, &[(0.27, 0.0), (0.22, 0.13), (0.150, 0.20)], 9, fur);
    shade(&mut m, 0);
    // steel, and always turning
    let root = v(0.0, 0.0, -0.46);
    m.set_limb(Drill, root);
    turned(&mut m, root + v(0.0, 0.0, 0.03), Vec3::NEG_Z, &[(0.17, 0.0), (0.195, 0.03), (0.195, 0.07), (0.150, 0.085)], 10, RUBBER);
    let bit = |u: f32, h: f32| {
        let a = -u * TAU;
        let r = 0.165 * (1.0 - h).powf(0.82);
        root + v(a.cos() * r, a.sin() * r, -0.05 - 0.56 * h)
    };
    let mark = m.mark();
    sheet(&mut m, 12, 5, bit, STEEL);
    m.uv_since(mark, |i, _| Part::Shine.uv(1, Vec2::new((i % 13) as f32 / 6.0 - 1.0, (i / 13) as f32 * 0.4 - 1.0)));
    // goggles, pushed as close together as they go
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    let strap = |u: f32, h: f32| {
        let a = -u * TAU;
        let r = 0.420 - 0.055 * h;
        v(a.cos() * r * 1.03, 0.145 + 0.10 * h, 0.05 + a.sin() * r)
    };
    sheet(&mut m, 12, 1, strap, rgb(0.30, 0.20, 0.15));
    for s in [-1.0, 1.0] {
        let (p, out) = (v(0.170 * s, 0.215, -0.265), v(0.20 * s, 0.20, -1.0));
        turned(&mut m, p, out, &[(0.0, 0.0), (0.160, 0.0), (0.176, 0.05), (0.172, 0.105), (0.142, 0.115)], 10, RUBBER);
        eye(&mut m, p + out.normalize() * 0.090, out, 0.148, rgb(1.0, 0.86, 0.42));
    }
    for (s, leg, arm) in SIDES {
        let mark = m.mark();
        // garden spades for hands
        m.set_limb(arm, v(0.40 * s, 0.0, -0.06));
        let wrist = v(0.58 * s, -0.08, -0.26);
        rod(&mut m, v(0.38 * s, -0.01, -0.03), wrist, 0.09, 0.075, 6, fur);
        let blade: Vec<Vec2> = [(0.0, 0.42), (-0.11, 0.32), (-0.155, 0.15), (-0.145, 0.0), (0.145, 0.0), (0.155, 0.15), (0.11, 0.32)].map(|(x, y)| Vec2::new(x, y)).to_vec();
        let mut tf = along(wrist + v(0.0, 0.03, 0.02), v(0.10 * s, -0.50, -1.0));
        tf.rotation *= Quat::from_rotation_y(0.35 * s);
        m.add_extrude(&blade, 0.045, 0.016, tf, STEEL);
        stub(&mut m, leg, v(0.19 * s, -0.36, 0.0), v(0.20 * s, -0.54, 0.0), 0.10, v(0.125, 0.06, 0.19), fur, pink);
        shade(&mut m, mark);
    }
    m.set_limb(Sway, v(0.0, -0.32, 0.42));
    spike(&mut m, v(0.0, -0.32, 0.40), v(0.0, 0.35, 1.0), 0.05, 0.24, 5, pink);
    m
}

/// A satellite dish on stilts.
fn beamer(rose: Color) -> MeshData {
    let (blush, deep) = (rgb(1.0, 0.80, 0.90), rgb(0.55, 0.16, 0.40));
    let mut m = MeshData::new();
    let c = v(0.0, 0.62, -0.04);
    let out = v(0.0, 0.06, -1.0).normalize();
    turned(&mut m, c, out, &[(0.0, -0.22), (0.20, -0.19), (0.38, -0.085), (0.50, 0.06)], 16, rose);
    turned(&mut m, c, out, &[(0.475, 0.07), (0.34, -0.03), (0.18, -0.09), (0.10, -0.10)], 16, blush);
    shade(&mut m, 0);
    // the rim is where it burns first
    let mark = m.mark();
    turned(&mut m, c, out, &[(0.50, 0.06), (0.530, 0.070), (0.525, 0.105), (0.475, 0.07)], 16, rose);
    m.uv_since(mark, |_, _| Part::Hot.uv(0, Vec2::ZERO));
    // one eye where the signal should be
    turned(&mut m, c, out, &[(0.13, -0.12), (0.225, -0.02), (0.235, 0.05), (0.205, 0.075)], 12, deep);
    disc(&mut m, c + out * 0.055, out, 0.210, 0.075, 12, Part::Lens, 0, rgb(1.0, 0.72, 0.90));
    // what it stands on
    let hub = v(0.0, 0.04, 0.12);
    let mark = m.mark();
    rod(&mut m, hub, c + v(0.0, -0.08, 0.17), 0.07, 0.10, 7, deep);
    ball(&mut m, hub, v(0.18, 0.13, 0.18), 9, 5, rose);
    pillow(&mut m, c + v(0.0, 0.0, 0.24), v(0.13, 0.11, 0.09), 5.0, deep);
    for (tag, x, z) in [(LegL, -0.50, -0.30), (LegR, 0.50, -0.30), (LegL, 0.0, 0.66)] {
        let hip = hub + v(x * 0.25, 0.0, (z - hub.z) * 0.25);
        m.set_limb(tag, hip);
        let knee = v(x * 0.88, 0.22, hub.z + (z - hub.z) * 0.88);
        wire(&mut m, &[hip, knee, v(x, -0.55, z)], 0.045, 0.028, 5, rose);
        ball(&mut m, knee, Vec3::splat(0.065), 6, 4, deep);
        ball(&mut m, v(x, -0.565, z), v(0.09, 0.035, 0.09), 6, 3, deep);
    }
    shade(&mut m, mark);
    m
}

/// A hermit crab living in a mortar.
fn lobber(olive: Color) -> MeshData {
    let (dark, shell) = (rgb(0.27, 0.31, 0.14), rgb(0.96, 0.76, 0.56));
    let mut m = MeshData::new();
    // the barrel, sitting on the crab like a house
    let axis = v(0.0, 1.0, -0.22).normalize();
    let base = v(0.0, -0.20, 0.20);
    m.set_limb(Slide, axis * -0.09);
    turned(&mut m, base, axis, &[(0.0, -0.20), (0.22, -0.17), (0.34, -0.04), (0.355, 0.10), (0.30, 0.24)], 14, olive);
    turned(&mut m, base, axis, &[(0.30, 0.24), (0.335, 0.26), (0.335, 0.33), (0.285, 0.35)], 14, dark);
    turned(&mut m, base, axis, &[(0.285, 0.35), (0.265, 0.66)], 14, olive);
    turned(&mut m, base, axis, &[(0.265, 0.66), (0.325, 0.675), (0.335, 0.78), (0.285, 0.80), (0.235, 0.795)], 14, dark);
    shade(&mut m, 0);
    let mark = m.mark();
    turned(&mut m, base, axis, &[(0.235, 0.795), (0.20, 0.62), (0.0, 0.55)], 14, rgb(0.10, 0.10, 0.07));
    m.uv_since(mark, |_, _| Part::Hot.uv(0, Vec2::ZERO));
    // the crab
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    let mark = m.mark();
    ball(&mut m, v(0.0, -0.32, -0.20), v(0.30, 0.17, 0.28), 10, 5, shell);
    for (s, leg, arm) in SIDES {
        // three legs a side, walking on their points
        for (i, z) in [-0.10, 0.14, 0.36].into_iter().enumerate() {
            let hip = v(0.24 * s, -0.34, z);
            m.set_limb(leg, hip);
            let out = 0.60 - 0.05 * i as f32;
            wire(&mut m, &[hip, v((out - 0.06) * s, -0.20, z * 1.25), v(out * s, -0.60, z * 1.5)], 0.055, 0.012, 4, shell);
        }
        // one claw for show, one for work
        let k = if s > 0.0 { 1.25 } else { 0.92 };
        let elbow = v(0.42 * s, -0.24, -0.30);
        m.set_limb(arm, v(0.26 * s, -0.30, -0.26));
        let palm = v(0.40 * s, -0.20, -0.46);
        wire(&mut m, &[v(0.22 * s, -0.31, -0.24), elbow, palm], 0.06, 0.065, 5, shell);
        ball(&mut m, palm, v(0.105, 0.125, 0.15) * k, 7, 4, shell);
        spike(&mut m, palm + v(0.0, 0.06 * k, -0.08 * k), v(-0.15 * s, 0.35, -1.0), 0.066 * k, 0.24 * k, 5, shell);
        spike(&mut m, palm + v(0.0, -0.045 * k, -0.09 * k), v(-0.15 * s, -0.12, -1.0), 0.05 * k, 0.19 * k, 5, shell);
    }
    shade(&mut m, mark);
    // eyes on stalks, for looking over the edge of the world
    for s in [-1.0, 1.0] {
        let foot = v(0.10 * s, -0.22, -0.34);
        let tip = v(0.185 * s, 0.20, -0.44);
        m.set_limb(Sway, foot);
        rod(&mut m, foot, tip, 0.036, 0.030, 5, shell);
        ball(&mut m, tip, v(0.105, 0.105, 0.09), 8, 4, shell);
        eye(&mut m, tip + v(0.0, 0.0, -0.055), v(0.10 * s, 0.05, -1.0), 0.108, BONE);
    }
    m
}

/// Nobody, in a spacesuit made of static.
fn ghost(snow: Color) -> MeshData {
    let dim = rgb(0.42, 0.54, 0.90);
    let mut m = MeshData::new();
    // band by band, each its own scan line (the joint's x), so a bad signal can pull it apart
    let head = v(0.0, 0.47, -0.04);
    let dome = [(0.0, 0.37), (0.20, 0.31), (0.31, 0.16), (0.335, -0.02), (0.29, -0.20), (0.20, -0.29)];
    for (i, w) in dome.windows(2).enumerate() {
        m.set_limb(Sheet, v(i as f32, 0.12, 0.0));
        turned(&mut m, head, Vec3::Y, &[w[1], w[0]], 12, snow);
    }
    // the window it looked out of, brighter than the rest of it, and what it listened with
    m.set_limb(Sheet, v(2.0, 0.12, 0.0));
    let out = v(0.0, 0.06, -1.0).normalize();
    let pane = head + v(0.0, -0.01, -0.17);
    turned(&mut m, pane, out, &[(0.285, 0.0), (0.290, 0.105), (0.235, 0.135)], 11, dim);
    for s in [-1.0, 1.0] {
        turned(&mut m, head + v(0.29 * s, 0.0, 0.03), Vec3::X * s, &[(0.12, 0.02), (0.0, 0.10)], 7, dim);
    }
    m.set_limb(Sheet, v(6.0, 0.12, 0.0));
    turned(&mut m, v(0.0, 0.03, -0.02), Vec3::Y, &[(0.22, 0.095), (0.29, 0.13), (0.20, 0.17)], 9, dim);
    // look up into it, and there is nobody in there
    disc(&mut m, v(0.0, 0.10, 0.0), Vec3::NEG_Y, 0.235, 0.0, 9, Part::Paint, 0, Color::BLACK);
    let nobody = m.mark();
    // what is left of the suit: a sheet that hangs in rags in front and streams away behind
    let rag = |u: f32, t: f32| {
        let a = -u * TAU; // from its right side round the back
        let (x, z) = (a.cos(), a.sin());
        let back = 0.5 + 0.5 * z;
        let rip = 0.5 - 0.5 * (a * 6.0).cos();
        let r = 0.235 + 0.16 * t;
        let fall = t * (0.56 + 0.36 * rip * t * t + 0.10 * (a * 2.0 + 0.6).sin() * t);
        v(x * r * 1.16, 0.15 - fall * (1.0 - 0.45 * back * t), z * r + (0.06 + 0.98 * back) * t * t * (1.0 - 0.25 * rip))
    };
    let cuts = [0.0, 0.22, 0.46, 0.72, 1.0];
    for (i, c) in cuts.windows(2).enumerate() {
        m.set_limb(Sheet, v(7.0 + i as f32, 0.12, 0.0));
        let strip = |u: f32, w: f32| rag(1.0 - u, c[0] + (c[1] - c[0]) * w);
        // (only the hem shows its lining)
        if i > 2 {
            m.add_sheet((12, 1), Transform::IDENTITY, snow, dim, strip);
        } else {
            m.add_patch(12, 1, strip, Transform::IDENTITY, snow);
        }
    }
    // sleeves with nobody in them, and the fingers of nobody
    for (s, _, arm) in SIDES {
        m.set_limb(arm, v(0.28 * s, 0.02, 0.0));
        let (p, d) = (v(0.26 * s, 0.02, 0.02), v(0.14 * s, 0.06, -1.0).normalize());
        turned(&mut m, p, d, &[(0.095, 0.0), (0.075, 0.24), (0.125, 0.48)], 6, snow);
        turned(&mut m, p, d, &[(0.125, 0.48), (0.04, 0.30)], 6, dim);
        for (i, k) in [0.8, 1.0, 0.85].into_iter().enumerate() {
            let x = (i as f32 - 1.0) * 0.055;
            let knuckle = p + d * 0.42 + v(x, 0.02, 0.0);
            wire(&mut m, &[knuckle, knuckle + d * 0.20 * k + v(x * 0.5, 0.03, 0.0), knuckle + d * 0.34 * k + v(x * 0.6, -0.10, 0.0)], 0.030, 0.006, 3, snow);
        }
    }
    m.uv_since(0, |i, _| if (nobody - 18..nobody).contains(&i) { Part::Hole.uv(0, Vec2::ZERO) } else { Part::Snow.uv(0, Vec2::ZERO) });
    // (where eyes would be is the shader's: two holes in this, cut out of the snow itself)
    m.set_limb(Sheet, v(2.0, 0.12, 0.0));
    disc(&mut m, pane + out * 0.115, out, 0.245, 0.10, 11, Part::Snow, 1, snow);
    // and a mouth that is only a slot, until you are near
    m.set_limb(Gape, v(0.0, -0.43, 0.03));
    let mark = m.mark();
    let p = v(0.0, 0.340, -0.412);
    disc(&mut m, p, v(0.0, -0.10, -1.0), 0.082, 0.0, 12, Part::Hole, 2, Color::BLACK);
    m.deform_since(mark, |q| v(q.x, p.y + (q.y - p.y) * 0.17, q.z + 0.9 * q.x * q.x));
    m
}

/// A pill-bug in armour, rolling; and it peeks.
fn rollo(slate: Color) -> MeshData {
    let (steel, dark, inside) = (rgb(0.70, 0.79, 0.88), rgb(0.12, 0.15, 0.24), rgb(0.045, 0.05, 0.09));
    let mut m = MeshData::new();
    // (`bestiary_pose` puts the middle of the ball at the origin)
    let at = |lat: f32, a: f32, r: f32| v(lat.sin() * (r - 0.03), lat.cos() * a.sin() * r, -lat.cos() * a.cos() * r);
    // Seven plates shingled about the axle, each with a worn lip standing off the next and a dark
    // step under it, so you see it turn. One of them came off something else: without an odd one
    // out, a ball going flat out over a slow machine's frames looks like it rolls backwards.
    m.set_limb(Roll, Vec3::ZERO);
    const PLATES: usize = 7;
    for i in 0..PLATES {
        let a0 = i as f32 / PLATES as f32 * TAU;
        // tight over the shoulder, then flaring out into the lip
        let f = move |u: f32, w: f32| {
            let lat = (0.5 - u) * 2.56;
            at(lat, a0 + (w * 1.20 - 0.10) * TAU / PLATES as f32, 0.425 + 0.05 * w + 0.055 * w * w * w)
        };
        let (paint, lip) = if i == 0 { (steel, slate) } else { (slate, steel) };
        sheet(&mut m, 6, 2, |u, w| f(u, w * 0.88), paint);
        sheet(&mut m, 6, 1, |u, w| f(u, 0.88 + 0.12 * w), lip);
        sheet(&mut m, 6, 1, |u, w| f(u, 1.0) * (1.0 - 0.15 * w), dark);
    }
    // where the ends of the plates close on each other
    for (s, _, _) in SIDES {
        turned(&mut m, v(0.425 * s, 0.0, 0.0), Vec3::X * s, &[(0.165, -0.05), (0.125, 0.030), (0.0, 0.045)], 8, dark);
    }
    // What does not go round is the way in: the slit where it did not quite close, a brow over it
    // and a chin under it, and somebody looking out.
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    let (tilt, long) = (0.16, 0.98);
    let gap = |u: f32| 0.36 * (1.0 - (2.0 * u - 1.0).powi(2) * 0.72);
    let across = |u: f32| (0.5 - u) * 2.0 * long;
    sheet(&mut m, 8, 1, |u, w| at(across(u), tilt + gap(u) * (2.0 * w - 1.0) * 1.05, 0.545), inside);
    for (end, reach, out) in [(1.0, 0.40, 0.655), (-1.0, 0.26, 0.605)] {
        // from the edge over the dark, up and back into the shell
        let rim = |u: f32, w: f32| {
            let e = (2.0 * u - 1.0).powi(2);
            let a = tilt + end * (gap(u) + reach * (1.0 - 0.5 * e) * w);
            at(across(u) * (1.0 + 0.06 * w), a, out + (0.545 - out) * w * w - 0.035 * e)
        };
        let mark = m.mark();
        let turn = |u: f32| if end > 0.0 { u } else { 1.0 - u };
        sheet(&mut m, 8, 1, |u, w| rim(turn(u), w * 0.24), steel);
        sheet(&mut m, 8, 1, |u, w| rim(turn(u), 0.24 + 0.76 * w), slate);
        shade(&mut m, mark);
        // its underside, going in
        sheet(&mut m, 8, 1, |u, w| {
            let p = rim(turn(u), 0.0);
            let back = at(across(turn(u)), tilt + end * gap(turn(u)) * 1.04, 0.54);
            back.lerp(p, w)
        }, dark);
    }
    for s in [-1.0, 1.0] {
        let p = at(0.30 * s, tilt + 0.02, 0.548);
        eye(&mut m, p, v(0.22 * s, 0.22, -1.0), 0.135, BONE);
        // the feet it has tucked in there with it, holding the door
        for x in [0.42, 0.60] {
            let foot = at(x * s, tilt - gap(0.5 - x * s / (2.0 * long)) - 0.02, 0.600);
            ball(&mut m, foot, v(0.040, 0.066, 0.052), 5, 3, dark);
        }
        // feelers
        let root = at(0.36 * s, tilt + 0.40, 0.60);
        m.set_limb(Sway, root);
        wire(&mut m, &[root, root + v(0.10 * s, 0.20, -0.08), root + v(0.22 * s, 0.27, -0.26)], 0.024, 0.014, 4, dark);
        m.set_limb(LimbTag::Body, Vec3::ZERO);
    }
    // and what falls out when it is stopped
    for (s, _, _) in SIDES {
        for z in [-0.20, 0.0, 0.20] {
            let hip = v(0.30 * s, -0.22, z);
            m.set_limb(Unfold, hip);
            wire(&mut m, &[hip, hip + v(0.24 * s, 0.05, z * 0.3), hip + v(0.33 * s, -0.20, z * 0.6)], 0.036, 0.014, 4, dark);
        }
    }
    m
}

/// A mole-cricket with a shark's back.
fn trencher(hide: Color) -> MeshData {
    let (dark, bone) = (rgb(0.29, 0.18, 0.14), rgb(0.93, 0.80, 0.58));
    let mut m = MeshData::new();
    // tail first: rings of abdomen, then a big saddle of a thorax, then the head
    let spine = |z: f32| -0.12 + 0.05 * (z * 2.2).cos() - 0.10 * (z - 0.3).max(0.0);
    for (i, (z, r, l)) in [(0.70, 0.13, 0.15), (0.52, 0.19, 0.17), (0.32, 0.235, 0.18), (0.12, 0.265, 0.19)].into_iter().enumerate() {
        let mark = m.mark();
        ball(&mut m, v(0.0, spine(z), z), v(r * 1.12, r, l), 8, 4, if i % 2 == 0 { dark } else { hide });
        shade(&mut m, mark);
    }
    let mark = m.mark();
    ball(&mut m, v(0.0, -0.03, -0.17), v(0.345, 0.30, 0.29), 11, 6, hide);
    ball(&mut m, v(0.0, -0.13, -0.47), v(0.235, 0.20, 0.20), 9, 5, dark);
    shade(&mut m, mark);
    for s in [-1.0, 1.0] {
        eye(&mut m, v(0.125 * s, -0.045, -0.615), v(0.42 * s, 0.30, -1.0), 0.105, BONE);
        // mandibles
        m.set_limb(LimbTag::Body, Vec3::ZERO);
        spike(&mut m, v(0.10 * s, -0.24, -0.60), v(-0.35 * s, -0.10, -1.0), 0.045, 0.17, 5, bone);
        // feelers, laid back along it
        m.set_limb(Sway, v(0.07 * s, 0.03, -0.55));
        wire(&mut m, &[v(0.07 * s, 0.02, -0.55), v(0.19 * s, 0.24, -0.62), v(0.37 * s, 0.36, -0.46)], 0.018, 0.008, 4, dark);
    }
    // the fins: all of it you see when it is under you
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    for (z, h, l) in [(-0.20, 0.66, 0.36), (0.12, 0.60, 0.32), (0.40, 0.48, 0.27), (0.63, 0.34, 0.20)] {
        let foot = spine(z) + 0.12;
        let fin: Vec<Vec2> = [(-0.5, 0.0), (0.5, 0.0), (0.62, 0.55), (0.86, 1.0), (0.36, 0.86), (-0.12, 0.52)].map(|(x, y)| Vec2::new(x * l, y * h)).to_vec();
        // drawn in XY, stood along Z with its rake toward the tail
        let tf = Transform::from_translation(v(0.0, foot, z)).with_rotation(Quat::from_rotation_y(-PI * 0.5));
        let mark = m.mark();
        m.add_extrude(&fin, 0.055, 0.02, tf, bone);
        m.paint_since(mark, |p, _, c| c.lerp(Vec3::new(0.09, 0.03, 0.02), (1.0 - (p.y - foot) / h).clamp(0.0, 1.0).powi(2)));
    }
    for (s, leg, arm) in SIDES {
        let mark = m.mark();
        // the shovels
        let shoulder = v(0.27 * s, -0.12, -0.30);
        m.set_limb(arm, shoulder);
        let wrist = v(0.50 * s, -0.22, -0.50);
        let l = (wrist - shoulder).length();
        turned(&mut m, shoulder, wrist - shoulder, &[(0.095, 0.0), (0.12, l), (0.0, l + 0.05)], 6, dark);
        let palm = v(0.53 * s, -0.27, -0.60);
        ball(&mut m, palm, v(0.165, 0.080, 0.165), 8, 4, hide);
        for (i, x) in [-0.115, -0.038, 0.038, 0.115].into_iter().enumerate() {
            let k = 1.0 - 0.12 * (i as f32 - 1.5).abs();
            spike(&mut m, palm + v(x, 0.0, -0.11), v(x * 1.6, -0.25, -1.0), 0.042, 0.23 * k, 4, bone);
        }
        for (z, out) in [(0.02, 0.55), (0.30, 0.53)] {
            let hip = v(0.22 * s, -0.20, z);
            m.set_limb(leg, hip);
            wire(&mut m, &[hip, v((out - 0.07) * s, -0.10, z + 0.06), v(out * s, -0.60, z + 0.13)], 0.055, 0.014, 4, dark);
        }
        shade(&mut m, mark);
    }
    m
}

/// One nervous eye behind a shield.
fn aegis_drone(steel: Color) -> MeshData {
    let (pale, dark) = (rgb(0.82, 0.86, 0.94), rgb(0.20, 0.23, 0.32));
    let ice = rgb(0.50, 0.90, 1.0);
    let mut m = MeshData::new();
    // a riot shield, bent round, as wide as the thing that is hiding is not
    let bend = |x: f32, y: f32, lift: f32| {
        let a = x / 0.80;
        let r = 0.80 + lift;
        v(a.sin() * r, y - 0.10, 0.40 - a.cos() * r)
    };
    let face = |half: Vec2, round: f32, c: Vec2, lift: f32, front: bool| {
        // strips from side to side, their ends following the round of the corners
        move |u: f32, w: f32| {
            let x = if front { 1.0 - 2.0 * u } else { 2.0 * u - 1.0 } * half.x;
            let edge = (x.abs() - (half.x - round)).max(0.0);
            let h = half.y - (round - (round * round - edge * edge).max(0.0).sqrt());
            bend(c.x + x, c.y + (2.0 * w - 1.0) * h, lift)
        }
    };
    let half = Vec2::new(0.62, 0.52);
    let mark = m.mark();
    m.add_patch(10, 2, face(half - Vec2::splat(0.055), 0.17, Vec2::ZERO, 0.034, true), Transform::IDENTITY, steel);
    // two tones, split where the light would fall off it
    m.paint_since(mark, |p, _, c| c * (1.0 + 0.45 * (p.y + 0.10)));
    m.add_patch(10, 2, face(half, 0.22, Vec2::ZERO, -0.022, false), Transform::IDENTITY, dark);
    // a slot to look through that is too high for him, and what this side says to you
    m.add_patch(6, 1, face(Vec2::new(0.36, 0.055), 0.05, Vec2::new(0.0, 0.29), 0.042, true), Transform::IDENTITY, dark);
    let hand = Vec2::new(0.0, -0.13);
    m.add_patch(3, 1, face(Vec2::new(0.115, 0.105), 0.05, hand, 0.042, true), Transform::IDENTITY, pale);
    for (i, h) in [0.125, 0.150, 0.145, 0.115].into_iter().enumerate() {
        let x = (i as f32 - 1.5) * 0.060;
        m.add_patch(2, 1, face(Vec2::new(0.023, h * 0.5), 0.022, hand + Vec2::new(x, 0.105 + h * 0.5), 0.042, true), Transform::IDENTITY, pale);
    }
    m.add_patch(2, 1, face(Vec2::new(0.052, 0.026), 0.024, hand + Vec2::new(0.155, 0.01), 0.042, true), Transform::IDENTITY, pale);
    // the lit edge: this side does not hurt
    let rim = round_rect(half.x * 2.0 - 0.01, half.y * 2.0 - 0.01, 0.22, 3);
    let n = rim.len();
    let mark = m.mark();
    m.add_patch(10, 2, face(half, 0.22, Vec2::ZERO, 0.022, true), Transform::IDENTITY, ice);
    // (in short pieces along the top and the bottom, or it cuts straight across the curve)
    let mut ring: Vec<Vec2> = Vec::new();
    for i in 0..n {
        let (a, b) = (rim[i], rim[(i + 1) % n]);
        let steps = if (b.x - a.x).abs() > 0.3 { 4 } else { 1 };
        ring.extend((0..steps).map(|k| a.lerp(b, k as f32 / steps as f32)));
    }
    // it closes in the middle of the bottom, where both ends run the same way
    let low = (0..ring.len()).filter(|i| ring[*i].y < 0.0).min_by(|a, b| ring[*a].x.abs().total_cmp(&ring[*b].x.abs())).unwrap_or(0);
    ring.rotate_left(low);
    ring.push(ring[0]);
    let ring: Vec<Vec3> = ring.iter().map(|p| bend(p.x, p.y, 0.0)).collect();
    wire(&mut m, &ring, 0.034, 0.034, 4, ice);
    m.uv_since(mark, |_, _| Part::Edge.uv(0, Vec2::ZERO));
    // and here he is
    let head = v(0.0, 0.47, 0.0);
    m.set_limb(Peek, head);
    let mark = m.mark();
    ball(&mut m, head, v(0.275, 0.26, 0.26), 11, 6, pale);
    turned(&mut m, head + v(0.0, 0.0, -0.14), Vec3::NEG_Z, &[(0.235, 0.0), (0.235, 0.09), (0.200, 0.11)], 12, dark);
    // the ears of a frightened thing
    for s in [-1.0, 1.0] {
        rod(&mut m, head + v(0.20 * s, 0.12, 0.05), head + v(0.36 * s, 0.22, 0.12), 0.055, 0.02, 5, dark);
    }
    shade(&mut m, mark);
    eye(&mut m, head + v(0.0, 0.012, -0.235), Vec3::NEG_Z, 0.212, BONE);
    // a target painted on its back, by somebody with a sense of humour
    for (r, c) in [(0.18, BONE), (0.120, rgb(0.30, 0.52, 0.86)), (0.060, BONE)] {
        disc(&mut m, head + v(0.0, -0.02, 0.225 + 0.03 * (0.18 - r) / 0.18), Vec3::Z, r, 0.02, 8, Part::Paint, 0, c);
    }
    // what keeps it up, on a pole long enough to slide down when it ducks
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    let mast = head + v(0.0, 0.36, 0.02);
    rod(&mut m, mast - Vec3::Y * 0.50, mast, 0.026, 0.026, 5, dark);
    m.set_limb(Spin, mast);
    for q in [0.0, PI * 0.5] {
        m.add_ball(v(0.36, 0.012, 0.05), 6, 2, at(mast).with_rotation(Quat::from_rotation_y(q)), pale);
    }
    // two little hands holding on to it, whatever the rest of him does
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    for s in [-1.0, 1.0] {
        rod(&mut m, v(0.17 * s, 0.30, -0.02), v(0.34 * s, 0.05, -0.24), 0.035, 0.03, 5, dark);
        ball(&mut m, v(0.34 * s, 0.05, -0.26), v(0.075, 0.065, 0.065), 6, 4, pale);
    }
    m
}

/// A moth that caught a light bulb.
fn sunskimmer(amber: Color) -> MeshData {
    let (cream, umber, down) = (rgb(1.0, 0.91, 0.68), rgb(0.40, 0.22, 0.15), rgb(0.40, 0.29, 0.22));
    let mut m = MeshData::new();
    // It hangs in the air the way they do at a window, belly to you: a ruff of fur, a head that is
    // mostly eyes, the lamp under it, the wings spread behind (so there is no side it is thin from).
    ball(&mut m, v(0.0, 0.00, -0.06), v(0.215, 0.215, 0.20), 9, 5, cream);
    ball(&mut m, v(0.0, 0.12, -0.25), v(0.170, 0.155, 0.15), 8, 5, amber);
    shade(&mut m, 0);
    for s in [-1.0, 1.0] {
        m.set_limb(LimbTag::Body, Vec3::ZERO);
        eye(&mut m, v(0.110 * s, 0.125, -0.325), v(0.50 * s, 0.10, -1.0), 0.132, BONE);
        // feathers for feelers, as big as its head
        let root = v(0.055 * s, 0.245, -0.26);
        m.set_limb(Sway, root);
        let feather = |u: f32, w: f32| {
            let (x, y) = (0.10 * u + 0.30 * u * u, 0.52 * u - 0.12 * u * u);
            // combed: every other barb is a short one
            let barb = if (u * 8.0).round() as i32 % 2 == 0 { 0.55 } else { 1.0 };
            let half = 0.105 * (u * PI).sin().max(0.0).powf(0.7) * barb + 0.012;
            root + v((x + (w - 0.5) * 2.0 * half * 0.92) * s, y - (w - 0.5) * 2.0 * half * 0.40, -0.12 * u - 0.05 * u * u)
        };
        let g = |u: f32, w: f32| feather(u, if s > 0.0 { 1.0 - w } else { w });
        let mark = m.mark();
        m.add_sheet((8, 1), Transform::IDENTITY, down, down, g);
        flat(&mut m, mark);
    }
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    // the bulb: a brass thread, then the glass
    let tail = v(0.0, -0.80, 0.52);
    turned(&mut m, v(0.0, -0.09, 0.01), tail, &[(0.14, 0.0), (0.150, 0.045), (0.125, 0.06), (0.150, 0.10), (0.125, 0.115)], 9, BRASS);
    let mark = m.mark();
    let neck = v(0.0, -0.18, 0.06);
    turned(&mut m, neck, tail, &[(0.120, 0.0), (0.180, 0.08), (0.235, 0.19), (0.225, 0.32), (0.135, 0.43), (0.0, 0.47)], 11, rgb(1.0, 0.86, 0.46));
    // (across it, and down it from the thread: the shader draws the wire inside)
    m.uv_since(mark, |_, p| Part::Bulb.uv(2, Vec2::new(p.x / 0.24, (p - neck).dot(tail.normalize()) / 0.235 - 1.0)));
    // big soft wings, fanned out from the shoulder, with an eye painted on each to frighten birds
    // there have never been any of
    for (s, tag) in [(-1.0, WingL), (1.0, WingR)] {
        m.set_limb(tag, v(0.08 * s, 0.04, 0.02));
        // `u` sweeps from the leading edge round, `w` runs out from the root
        let fan = move |root: Vec3, pitch: f32, from: f32, to: f32, reach: f32, tip: f32, lobes: f32, lift: f32| {
            move |u: f32, w: f32| {
                let a = from + (to - from) * u;
                let r = reach * (0.66 + 0.34 * ((a - tip) * 1.9).cos().max(0.0)) * (1.0 - 0.09 * (u * lobes * PI).sin().abs().powi(2) * w);
                let (x, z, y) = (a.cos() * r * w, a.sin() * r * w, lift * w + 0.05 * (u * PI).sin() * w * (1.0 - w));
                let (sin, cos) = pitch.sin_cos();
                root + v(x * s, y * cos - z * sin, y * sin + z * cos)
            }
        };
        // (the hind pair is set flatter than the fore: four wings in one plane are a line from
        // every side that plane is seen from)
        let (steep, flatter) = (WING_PITCH + 0.12, WING_PITCH - 0.38);
        let fore = fan(v(0.06 * s, 0.09, 0.03), steep, -0.98, 0.30, 1.10, -0.46, 4.0, 0.10);
        let hind = fan(v(0.07 * s, -0.02, 0.06), flatter, 0.02, 1.12, 0.84, 0.62, 3.0, 0.04);
        let mut wing = |f: &dyn Fn(f32, f32) -> Vec3, pitch: f32, n: usize, color: Color, spot: (f32, f32), size: f32| {
            // which way is out on its back
            let up = v(0.0, pitch.cos(), pitch.sin());
            let mark = m.mark();
            for top in [true, false] {
                // the patch faces d/du x d/dw: up on one side is down on the other
                let flip = (s < 0.0) == top;
                let side = if top { up } else { -up };
                let g = |u: f32, w: f32| f(if flip { 1.0 - u } else { u }, w) + side * 0.008;
                let k = if top { 0.90 } else { 1.0 };
                sheet(&mut m, n, 2, |u, w| g(u, w * 0.84), tone(color, k));
                sheet(&mut m, n, 1, |u, w| g(u, 0.84 + 0.16 * w), tone(cream, k));
                let p = f(spot.0, spot.1) + side * 0.024;
                for (i, (r, c)) in [(size, umber), (size * 0.62, rgb(0.42, 0.72, 0.90)), (size * 0.30, BONE)].into_iter().enumerate() {
                    disc(&mut m, p + side * 0.006 * i as f32, side, r, 0.0, 8, Part::Paint, 0, c);
                }
            }
            flat(&mut m, mark);
        };
        wing(&fore, steep, 9, amber, (0.42, 0.62), 0.140);
        wing(&hind, flatter, 6, tone(amber, 0.84), (0.50, 0.60), 0.105);
    }
    m
}

/// How far the moth's wings stand up from flat (radians). `horde.wgsl` beats them about the line
/// they grow from, so it knows this one too.
const WING_PITCH: f32 = 0.95;

/// A fat tick with a tracker.
fn beacon_tick(plum: Color) -> MeshData {
    let (pale, dark) = (rgb(0.52, 0.48, 0.66), rgb(0.15, 0.13, 0.21));
    let mut m = MeshData::new();
    let body = Pot {
        at: v(0.0, -0.10, 0.10),
        wide: 1.0,
        deep: 1.08,
        profile: &[(0.0, -0.36), (0.24, -0.33), (0.41, -0.18), (0.46, 0.0), (0.40, 0.19), (0.24, 0.32), (0.0, 0.37)],
    };
    body.add(&mut m, 12, plum);
    // a shield on its back like the real ones, and three spots
    body.patch(&mut m, (PI, 0.10), (0.85, 0.17), 10, pale);
    shade(&mut m, 0);
    // the silliest eyes in the horde
    for (s, y, r) in [(-1.0, 0.04, 0.19), (1.0, 0.07, 0.165)] {
        let p = v(0.18 * s, y, -0.38);
        ball(&mut m, p + v(0.0, 0.0, 0.035), Vec3::splat(r * 0.96), 9, 5, BONE);
        eye(&mut m, p + v(0.0, 0.0, -r * 0.42), v(0.16 * s, 0.06, -1.0), r * 0.92, BONE);
    }
    spike(&mut m, v(0.0, -0.20, -0.40), v(0.0, -0.25, -1.0), 0.055, 0.20, 5, dark);
    for (s, leg, _) in SIDES {
        for (z, out) in [(-0.22, 0.58), (0.10, 0.66), (0.42, 0.58)] {
            let hip = v(0.32 * s, -0.24, z * 0.75);
            m.set_limb(leg, hip);
            wire(&mut m, &[hip, v((out - 0.10) * s, -0.08, z), v(out * s, -0.60, z * 1.25)], 0.05, 0.014, 4, dark);
        }
    }
    // the bulb on its spring
    let root = v(0.0, 0.24, 0.10);
    m.set_limb(Sway, root);
    let coil: Vec<Vec3> = (0..=9).map(|i| { let a = i as f32 * TAU / 3.0; root + v(a.cos() * 0.055, i as f32 * 0.052, a.sin() * 0.055) }).collect();
    wire(&mut m, &coil, 0.018, 0.018, 3, pale);
    let top = root + v(0.0, 0.50, 0.0);
    turned(&mut m, top, Vec3::Y, &[(0.065, 0.0), (0.075, 0.05)], 7, dark);
    let mark = m.mark();
    ball(&mut m, top + v(0.0, 0.14, 0.0), v(0.115, 0.125, 0.115), 8, 5, rgb(0.72, 1.0, 0.25));
    m.uv_since(mark, |_, _| Part::Bulb.uv(1, Vec2::ZERO));
    m
}

/// The world's own chest (`scenery::things`), shut: the box, the lid, and where the lid is
/// hinged; as big, once `EnemyDef::scale` has had its way, as the one that was standing there.
fn chest() -> (MeshData, MeshData, Vec3) {
    use crate::scenery::{paints, things};
    let build = || things::chest(&paints(crate::content::planets::PlanetKind::Moon), false);
    // (the world cuts its own things half as fine in its own way)
    let c = if COARSE.get() { crate::meshkit::coarsely(build) } else { build() };
    // (that one has its feet at 0 and faces the other way)
    let here = at(v(0.0, -0.36, 0.0)).with_rotation(Quat::from_rotation_y(PI)).with_scale(Vec3::splat(1.0 / EnemyKind::Mimic.def().scale));
    let moved = |m: &MeshData| {
        let mut out = MeshData::new();
        out.append(m, here);
        out
    };
    (moved(&c.hull), moved(&c.lid), here.transform_point(things::HINGE))
}

/// The chest that was waiting for you.
fn mimic() -> MeshData {
    let (base, lid, hinge) = chest();
    let mut m = MeshData::new();
    // it stands on what the chest stood on nothing for: lift it onto its legs (and
    // `bestiary_pose` holds it 0.5 over the ground, not 0.6)
    let up = v(0.0, 0.20, 0.0);
    let j = hinge + up;
    m.append(&base, at(up));
    m.set_limb(Jaw, j);
    m.append(&lid, at(up));
    // the rest of it is made for a chest a metre wide with its seam here, and brought to size
    let (seam, front) = (0.26, -0.33);
    let to_size = at(v(0.0, j.y - seam * 1.3, 0.0)).with_scale(Vec3::splat(1.3));
    let own = {
        let mut m = MeshData::new();
        // the dark, the tongue, and a jaw full of teeth
        m.add_box(v(0.90, 0.01, 0.62), at(v(0.0, seam + 0.004, 0.0)), MAW);
        for (i, x) in [-0.38, -0.19, 0.0, 0.19, 0.38].into_iter().enumerate() {
            spike(&mut m, v(x, seam - 0.01, front + 0.045), v(0.0, 1.0, -0.12), 0.066, if i % 2 == 0 { 0.17 } else { 0.13 }, 4, BONE);
        }
        m.set_limb(Sway, v(0.05, seam + 0.02, front + 0.10));
        let tongue = |u: f32, w: f32| {
            let x = (0.5 - u) * 0.27 * (1.0 - 0.45 * w * w);
            v(0.06 + x, seam + 0.075 + 0.03 * (u * PI).sin() - 0.36 * (w - 0.45).max(0.0).powi(2) * 2.4, front + 0.16 - 0.62 * w)
        };
        m.add_patch(4, 5, |u, w| tongue(1.0 - u, w), Transform::IDENTITY, rgb(0.93, 0.42, 0.62));
        // (the two sides meet all round: seen on edge, a gap between them draws a line of its own)
        let thick = |u: f32, w: f32| v(0.0, 0.055 * (u * PI).sin() * (1.0 - w * w), 0.0);
        m.add_patch(4, 5, |u, w| tongue(u, w) - thick(u, w), Transform::IDENTITY, rgb(0.70, 0.26, 0.46));
        // what hangs from the lid, and the two of them in the shadow under it
        m.set_limb(Jaw, v(0.0, seam, j.z / 1.3));
        m.add_box(v(0.90, 0.01, 0.62), at(v(0.0, seam + 0.012, 0.0)), MAW);
        for (i, x) in [-0.285, -0.095, 0.095, 0.285].into_iter().enumerate() {
            spike(&mut m, v(x, seam + 0.02, front + 0.045), v(0.0, -1.0, -0.12), 0.062, if i % 2 == 0 { 0.13 } else { 0.16 }, 4, BONE);
        }
        m.set_limb(LimbTag::Body, Vec3::ZERO);
        // (one either side of the lock, which makes a nose)
        for s in [-1.0, 1.0] {
            eye(&mut m, v(0.265 * s, seam + 0.135, -0.155), v(0.0, 0.30, -1.0), 0.115, rgb(1.0, 0.92, 0.45));
            let mark = m.mark();
            ball(&mut m, v(0.265 * s, seam + 0.120, -0.115), v(0.118, 0.118, 0.07), 7, 4, rgb(0.22, 0.09, 0.16));
            shade(&mut m, mark);
        }
        for (s, leg, _) in SIDES {
            for (z, k) in [(-0.22, 0.0), (0.22, 1.0)] {
                let mark = m.mark();
                stub(&mut m, leg, v(0.33 * s, -0.14, z), v(0.35 * s, -0.435, z + 0.03 * k), 0.06, v(0.10, 0.065, 0.15), rgb(0.70, 0.26, 0.46), rgb(0.52, 0.16, 0.36));
                shade(&mut m, mark);
            }
        }
        m
    };
    m.append(&own, to_size);
    m
}

/// An old brass telescope on spider legs.
fn beamer_prime(magenta: Color) -> MeshData {
    let (brass, dark) = (rgb(0.88, 0.64, 0.30), rgb(0.26, 0.08, 0.24));
    let mut m = MeshData::new();
    let y = 0.34;
    let f = Vec3::NEG_Z;
    // three draws of tube, each slid out of the one before
    turned(&mut m, v(0.0, y, 0.62), f, &[(0.0, 0.0), (0.085, 0.0), (0.105, 0.03), (0.105, 0.08), (0.075, 0.10), (0.075, 0.26)], 10, brass);
    turned(&mut m, v(0.0, y, 0.36), f, &[(0.075, 0.0), (0.135, 0.01), (0.140, 0.05), (0.125, 0.07), (0.125, 0.50)], 12, magenta);
    turned(&mut m, v(0.0, y, -0.14), f, &[(0.125, 0.0), (0.185, 0.015), (0.190, 0.06), (0.172, 0.08), (0.185, 0.42)], 12, magenta);
    turned(&mut m, v(0.0, y, -0.56), f, &[(0.185, 0.0), (0.238, 0.02), (0.243, 0.10), (0.205, 0.12)], 12, brass);
    shade(&mut m, 0);
    disc(&mut m, v(0.0, y, -0.655), f, 0.213, 0.075, 12, Part::Lens, 0, rgb(1.0, 0.66, 0.94));
    // the lens cap, hinged at the brow
    m.set_limb(Lid, v(0.0, y + 0.225, -0.665));
    let mark = m.mark();
    turned(&mut m, v(0.0, y, -0.672), f, &[(0.245, -0.045), (0.245, 0.035), (0.20, 0.06), (0.0, 0.066)], 12, brass);
    // cut away the lower half: it is an eyelid until it matters
    m.deform_since(mark, |p| v(p.x, (p.y - y).max(0.02 + 0.02 * (p.z + 0.672).abs()) + y, p.z));
    m.set_limb(LimbTag::Body, Vec3::ZERO);
    // a finder scope riding on top, because one eye is never enough
    turned(&mut m, v(0.07, y + 0.235, 0.10), f, &[(0.0, 0.0), (0.040, 0.0), (0.040, 0.24), (0.060, 0.30), (0.052, 0.31)], 8, brass);
    disc(&mut m, v(0.07, y + 0.235, -0.205), f, 0.052, 0.02, 8, Part::Lens, 0, rgb(1.0, 0.66, 0.94));
    // the body it hangs under, and eight long legs
    let hub = v(0.0, 0.06, 0.12);
    let mark = m.mark();
    ball(&mut m, hub, v(0.17, 0.15, 0.21), 9, 5, magenta);
    rod(&mut m, hub + v(0.0, 0.08, 0.0), v(0.0, y - 0.09, 0.10), 0.07, 0.055, 7, brass);
    for (s, leg, _) in SIDES {
        for (a, reach) in [(-0.85f32, 0.78), (-0.25, 0.86), (0.35, 0.84), (0.95, 0.76)] {
            let dir = v(a.cos() * s, 0.0, a.sin());
            let hip = hub + dir * 0.12;
            m.set_limb(leg, hip);
            let foot = hub + dir * reach;
            wire(&mut m, &[hip, hub + dir * (reach * 0.62) + v(0.0, 0.34, 0.0), v(foot.x, -0.60, foot.z)], 0.038, 0.010, 4, dark);
        }
    }
    shade(&mut m, mark);
    m
}
