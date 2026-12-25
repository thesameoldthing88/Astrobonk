//! Every puff, spark, star, chip, swoosh and lightning bolt in the game.
//!
//! One list of tiny records (`Bits`), stepped on the CPU and rebuilt every frame into three
//! meshes, so nine hundred of them cost three draw calls and no entity churn:
//!
//! * **solid**: lit, opaque, inked. Smoke and flying chips. Toon smoke is little balls with an
//!   outline, not a fog texture: it reads at any distance and never blurs the horde behind it.
//! * **sticker**: unlit, opaque, inked. Impact stars, the things drawn ON the picture.
//! * **glow**: unlit, blended, no ink. Sparks, streaks, rings on the ground, lightning.
//!
//! Nothing here fades by alpha if it can shrink instead: hard-edged shapes that swell and
//! vanish are what cartoon effects are made of. The rule of the look (`docs/DIRECTORS_CUT.md`)
//! holds here most of all: what YOU do is cream, gold and the weapon's own colour; the warm
//! red-orange belongs to danger, and nothing friendly wears it.
//!
//! Presentation only. `fx::burst` (forty-odd old call sites) lands here through a recipe per
//! colour; new code should ask for what it means (`Bits::star`, `Bits::dust`, `Bits::boom`).

use crate::planet::CurrentPlanet;
use crate::player::PlayerRig;
use crate::sphere;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use rand::Rng;

/// The most bits alive at once. Past three quarters of it, filler (dust, chips) is turned away
/// so that the hits that matter still show.
pub const MAX_BITS: usize = 900;

/// Colours, linear and allowed over one: what is brighter than white blooms.
pub const CREAM: Vec3 = Vec3::new(1.0, 0.90, 0.72);
pub const WHITE_HOT: Vec3 = Vec3::new(3.2, 3.0, 2.6);
pub const GOLD: Vec3 = Vec3::new(1.0, 0.56, 0.06);

/// sRGB to the linear triple the bits are painted in.
pub fn lin(c: Color) -> Vec3 {
    let l = c.to_linear();
    Vec3::new(l.red, l.green, l.blue)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// A ball of toon smoke: swells fast, then shrinks to nothing as it slows.
    Puff,
    /// A tumbling fragment. Falls, and bounces once off the ground.
    Chip,
    /// A hot streak, stretched along the way it flies.
    Spark,
    /// A five-pointed star, spinning, facing you.
    Star,
    /// The impact: a jagged star that is solid for an instant, then opens from the middle.
    Burst { points: u8 },
    /// A four-pointed twinkle that blooms and is gone.
    Glint,
    /// A ring lying on the world, growing, following the curve of the planet.
    Ring { width: f32 },
    /// A jagged bolt to a point (relative to `pos`), redrawn as it lives.
    Zap { to: Vec3 },
    /// The path of a swing round `up`: from `from` through `sweep` radians, `inner`..1 of
    /// `size` wide, the head racing ahead and the tail catching up.
    Swoosh { from: Vec3, sweep: f32, inner: f32 },
}

#[derive(Clone, Copy, Debug)]
pub struct Bit {
    pub shape: Shape,
    pub pos: Vec3,
    pub vel: Vec3,
    /// Local up: what gravity pulls against and what rings and swooshes lie around.
    pub up: Vec3,
    /// Pull toward the ground, m/s². Smoke rises, so it may be negative.
    pub gravity: f32,
    /// How fast it loses its speed, per second.
    pub drag: f32,
    /// Seconds still to wait before it exists at all.
    pub wait: f32,
    pub age: f32,
    pub life: f32,
    pub size: f32,
    pub spin: f32,
    pub turn: f32,
    pub seed: u32,
    /// Its colour at birth and at the end.
    pub from: Vec3,
    pub to: Vec3,
    /// May be turned away when the sky is already full.
    pub filler: bool,
}

impl Bit {
    pub fn new(shape: Shape, pos: Vec3, up: Vec3, size: f32, life: f32, col: Vec3) -> Self {
        Self {
            shape,
            pos,
            vel: Vec3::ZERO,
            up,
            gravity: 0.0,
            drag: 0.0,
            wait: 0.0,
            age: 0.0,
            life,
            size,
            spin: 0.0,
            turn: 0.0,
            seed: rand::random(),
            from: col,
            to: col,
            filler: false,
        }
    }
    pub fn vel(mut self, v: Vec3) -> Self {
        self.vel = v;
        self
    }
    pub fn falls(mut self, g: f32) -> Self {
        self.gravity = g;
        self
    }
    pub fn drag(mut self, d: f32) -> Self {
        self.drag = d;
        self
    }
    pub fn to(mut self, c: Vec3) -> Self {
        self.to = c;
        self
    }
    pub fn spin(mut self, turn: f32, spin: f32) -> Self {
        self.turn = turn;
        self.spin = spin;
        self
    }
    pub fn after(mut self, secs: f32) -> Self {
        self.wait = secs;
        self
    }
    pub fn filler(mut self) -> Self {
        self.filler = true;
        self
    }
}

/// How hard something was hit, for the size of the picture drawn over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub pos: Vec3,
    pub up: Vec3,
    /// Which way it was knocked (any length; zero = straight up).
    pub way: Vec3,
    /// The colour of whatever hit it, and of what was hit.
    pub tint: Vec3,
    pub body: Vec3,
    /// 1 = one of the crowd, 2 = an elite, 4 = a boss.
    pub weight: f32,
    pub crit: bool,
}

#[derive(Resource, Default)]
pub struct Bits {
    list: Vec<Bit>,
    /// Drawn once and forgotten (`streak`).
    streaks: Vec<(Vec3, Vec3, f32, Vec3, f32)>,
    /// Flash reduction dims everything that glows.
    pub dim: f32,
    /// The palette's danger colour (`apply_fx_settings` keeps it).
    pub danger: Vec3,
    /// The world's dust.
    pub dust: Vec3,
    /// Asked for and turned away because the sky was full.
    pub refused: u32,
}

/// A random tangent-plane direction round `up`.
fn round(up: Vec3, rng: &mut impl Rng) -> Vec3 {
    let (t, b) = sphere::tangent_frame(up);
    let a = rng.gen_range(0.0..std::f32::consts::TAU);
    t * a.cos() + b * a.sin()
}

/// A random direction within `spread` (0 = dead on, 1 = anywhere) of `way`.
fn near(way: Vec3, spread: f32, rng: &mut impl Rng) -> Vec3 {
    let j = Vec3::new(rng.gen_range(-1.0..1.0), rng.gen_range(-1.0..1.0), rng.gen_range(-1.0..1.0));
    (way.normalize_or_zero() + j * spread).normalize_or(way)
}

impl Bits {
    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn clear(&mut self) {
        self.list.clear();
        self.streaks.clear();
    }

    pub fn add(&mut self, b: Bit) {
        let full = self.list.len() >= if b.filler { MAX_BITS * 3 / 4 } else { MAX_BITS };
        if full || !b.pos.is_finite() || !b.vel.is_finite() {
            self.refused += 1;
            return;
        }
        self.list.push(b);
    }

    /// A blow that landed and did not kill: a small flash and a few sparks the way it went.
    pub fn hit(&mut self, b: &Blow) {
        let mut rng = rand::thread_rng();
        let k = if b.crit { 1.0 } else { 0.55 } * b.weight.sqrt();
        let way = if b.way.length_squared() > 1e-4 { b.way.normalize() } else { b.up };
        self.add(
            Bit::new(Shape::Burst { points: if b.crit { 9 } else { 6 } }, b.pos, b.up, 0.62 * k, if b.crit { 0.14 } else { 0.09 }, WHITE_HOT)
                .to(b.tint * 1.6)
                .spin(rng.gen_range(0.0..6.3), 0.0)
                .filler(),
        );
        for _ in 0..if b.crit { 7 } else { 2 } {
            let v = near(way + b.up * 0.35, 0.5, &mut rng) * rng.gen_range(8.0..15.0) * k.max(0.7);
            self.add(Bit::new(Shape::Spark, b.pos, b.up, 0.10 * k.max(0.7), rng.gen_range(0.14..0.26), WHITE_HOT).to(b.tint).vel(v).drag(5.0).falls(9.0).filler());
        }
        if b.crit {
            let a = rng.gen_range(0.0..6.3);
            self.add(Bit::new(Shape::Star, b.pos, b.up, 0.30, 0.42, GOLD * 1.6).to(CREAM).vel(near(way + b.up, 0.5, &mut rng) * 6.5).drag(3.0).falls(12.0).spin(a, 9.0));
        }
    }

    /// The killing blow, the instant it lands: a white star over the body.
    pub fn star(&mut self, b: &Blow) {
        let mut rng = rand::thread_rng();
        let k = b.weight.sqrt();
        self.add(
            Bit::new(Shape::Burst { points: if b.weight > 1.5 || b.crit { 11 } else { 8 } }, b.pos, b.up, (if b.crit { 1.5 } else { 1.15 }) * k, 0.15 + 0.03 * k, WHITE_HOT)
                .to(b.tint * 1.8)
                .spin(rng.gen_range(0.0..6.3), 0.0),
        );
    }

    /// ...and the moment it goes (`orbit`): the ground kicked out from under it, a few pieces of
    /// it, sparks the way it went.
    pub fn leave(&mut self, b: &Blow, foot: Vec3) {
        let mut rng = rand::thread_rng();
        let k = b.weight.sqrt();
        let way = if b.way.length_squared() > 1e-4 { b.way.normalize() } else { b.up };
        for _ in 0..(4.0 * k) as usize {
            let v = near(way + b.up * 0.25, 0.55, &mut rng) * rng.gen_range(11.0..20.0);
            self.add(Bit::new(Shape::Spark, b.pos, b.up, 0.13, rng.gen_range(0.18..0.34), WHITE_HOT).to(b.tint).vel(v).drag(4.0).falls(10.0).filler());
        }
        let n = (5.0 * k) as usize;
        for i in 0..n {
            let out = Quat::from_axis_angle(b.up, i as f32 / n as f32 * std::f32::consts::TAU + rng.gen_range(-0.3..0.3)) * sphere::tangent_frame(b.up).0;
            self.puff(foot + out * 0.25, b.up, out * rng.gen_range(2.2..4.2) * k + way * 1.6, rng.gen_range(0.20..0.36) * k, rng.gen_range(0.34..0.6));
        }
        for _ in 0..(3.0 * k) as usize {
            let v = near(b.up * 1.4 + way, 0.7, &mut rng) * rng.gen_range(5.0..9.5);
            self.chip(b.pos, b.up, v, rng.gen_range(0.07..0.14) * k, b.body);
        }
        if b.weight > 1.5 {
            self.ring(foot, b.up, 3.4 * k, 0.34, 0.16, b.tint * 1.4);
            for _ in 0..(4.0 * k) as usize {
                let v = near(b.up * 1.6 + way * 0.4, 0.7, &mut rng) * rng.gen_range(6.0..11.0);
                let a = rng.gen_range(0.0..6.3);
                self.add(Bit::new(Shape::Star, b.pos, b.up, rng.gen_range(0.20..0.36), rng.gen_range(0.5..0.9), GOLD * 1.8).to(CREAM).vel(v).drag(1.4).falls(14.0).spin(a, rng.gen_range(-9.0..9.0)));
            }
        }
    }

    /// For this frame only: a tapering line of light from `head` back to `tail`.
    pub fn streak(&mut self, head: Vec3, tail: Vec3, width: f32, col: Vec3, alpha: f32) {
        if self.streaks.len() < 400 && head.is_finite() && tail.is_finite() {
            self.streaks.push((head, tail, width, col, alpha));
        }
    }

    /// One ball of the world's dust.
    pub fn puff(&mut self, pos: Vec3, up: Vec3, vel: Vec3, size: f32, life: f32) {
        let c = self.dust;
        self.add(Bit::new(Shape::Puff, pos, up, size, life, c * 1.12).to(c * 0.86).vel(vel).drag(4.6).falls(-1.2).filler());
    }

    /// Smoke of any colour.
    pub fn smoke(&mut self, pos: Vec3, up: Vec3, vel: Vec3, size: f32, life: f32, from: Vec3, to: Vec3) {
        self.add(Bit::new(Shape::Puff, pos, up, size, life, from).to(to).vel(vel).drag(3.8).falls(-1.6).filler());
    }

    pub fn chip(&mut self, pos: Vec3, up: Vec3, vel: Vec3, size: f32, col: Vec3) {
        let mut rng = rand::thread_rng();
        self.add(
            Bit::new(Shape::Chip, pos, up, size, rng.gen_range(0.6..1.1), col)
                .to(col * 0.8)
                .vel(vel)
                .drag(0.4)
                .falls(20.0)
                .spin(rng.gen_range(0.0..6.3), rng.gen_range(-14.0..14.0))
                .filler(),
        );
    }

    /// Something brittle broke: `n` pieces of it, and the dust it stood in.
    pub fn shatter(&mut self, pos: Vec3, up: Vec3, col: Vec3, n: usize) {
        let mut rng = rand::thread_rng();
        for _ in 0..n {
            let v = near(up * 1.1, 0.95, &mut rng) * rng.gen_range(3.5..8.0);
            self.chip(pos + v * 0.03, up, v, rng.gen_range(0.10..0.22), col * rng.gen_range(0.8..1.15));
        }
        self.dust(pos - up * 0.3, up, Vec3::ZERO, n / 2, 2.6, 0.24);
    }

    /// A ring running out over the ground to `radius`.
    pub fn ring(&mut self, pos: Vec3, up: Vec3, radius: f32, life: f32, width: f32, col: Vec3) {
        self.add(Bit::new(Shape::Ring { width }, pos, up, radius, life, col * 1.5).to(col));
    }

    pub fn glint(&mut self, pos: Vec3, size: f32, life: f32, col: Vec3) {
        let up = pos.normalize_or(Vec3::Y);
        self.add(Bit::new(Shape::Glint, pos, up, size, life, col).spin(rand::random::<f32>() * 0.8 - 0.4, 0.6));
    }

    pub fn zap(&mut self, a: Vec3, b: Vec3, width: f32, life: f32, col: Vec3) {
        self.add(Bit::new(Shape::Zap { to: b - a }, a, a.normalize_or(Vec3::Y), width, life, col * 2.2).to(col));
    }

    /// Feet, wheels and landings: `n` balls of dust thrown out round `pos`, `push` m/s.
    pub fn dust(&mut self, pos: Vec3, up: Vec3, along: Vec3, n: usize, push: f32, size: f32) {
        let mut rng = rand::thread_rng();
        for _ in 0..n {
            let out = round(up, &mut rng);
            let v = out * push * rng.gen_range(0.5..1.1) + along + up * push * rng.gen_range(0.05..0.3);
            self.puff(pos + out * 0.15, up, v, size * rng.gen_range(0.7..1.25), rng.gen_range(0.32..0.62));
        }
    }

    /// Something blew up over `radius` metres of ground. `heat` is the colour of the fire:
    /// the weapon's own for yours, the palette's danger for theirs.
    pub fn boom(&mut self, pos: Vec3, up: Vec3, radius: f32, heat: Vec3) {
        let mut rng = rand::thread_rng();
        self.add(Bit::new(Shape::Burst { points: 13 }, pos + up * 0.3, up, radius * 0.95, 0.17, WHITE_HOT * 1.2).to(heat * 2.0).spin(rng.gen_range(0.0..6.3), 0.0));
        self.ring(pos, up, radius * 1.15, 0.30, 0.13, heat);
        let n = (6.0 + radius * 2.2).min(18.0) as usize;
        for i in 0..n {
            let out = Quat::from_axis_angle(up, i as f32 / n as f32 * std::f32::consts::TAU + rng.gen_range(-0.4..0.4)) * sphere::tangent_frame(up).0;
            let lift = rng.gen_range(0.1..1.0);
            let v = (out * (1.0 - lift * 0.55) + up * lift) * radius * rng.gen_range(2.4..4.6);
            let s = radius * rng.gen_range(0.16..0.30);
            // bright fire first, then the smoke it turns into
            self.add(Bit::new(Shape::Puff, pos + out * radius * 0.12, up, s, rng.gen_range(0.42..0.8), heat * 1.7 + Vec3::splat(0.55)).to(self.dust * 0.55).vel(v).drag(5.2).falls(-2.4));
        }
        for _ in 0..(4.0 + radius * 2.0).min(14.0) as usize {
            let v = near(up, 1.0, &mut rng) * rng.gen_range(9.0..18.0);
            self.add(Bit::new(Shape::Spark, pos, up, 0.15, rng.gen_range(0.25..0.5), WHITE_HOT).to(heat).vel(v).drag(2.6).falls(14.0).filler());
        }
    }

    /// Coins, prizes and good news: stars that pop up and rain down.
    pub fn cheer(&mut self, pos: Vec3, up: Vec3, n: usize, speed: f32, col: Vec3) {
        let mut rng = rand::thread_rng();
        for i in 0..n {
            let v = near(up * 1.3, 0.8, &mut rng) * speed * rng.gen_range(0.55..1.15);
            let (a, w) = (rng.gen_range(0.0..6.3), rng.gen_range(-10.0..10.0));
            if i % 3 == 0 {
                self.add(Bit::new(Shape::Glint, pos + v * 0.06, up, rng.gen_range(0.22..0.42), rng.gen_range(0.25..0.5), WHITE_HOT).to(col).vel(v * 0.6).drag(3.0));
            } else {
                self.add(Bit::new(Shape::Star, pos, up, rng.gen_range(0.13..0.26), rng.gen_range(0.45..0.95), col * 1.6).to(CREAM).vel(v).drag(1.6).falls(15.0).spin(a, w));
            }
        }
    }
}

/// `fx::burst`'s old colours, as what they always meant.
pub fn recipe(bits: &mut Bits, pos: Vec3, up: Vec3, color: crate::fx::Pcolor, count: usize, speed: f32) {
    use crate::fx::Pcolor::*;
    let mut rng = rand::thread_rng();
    let sparks = |bits: &mut Bits, n: usize, col: Vec3, rng: &mut rand::rngs::ThreadRng| {
        for _ in 0..n {
            let v = near(up * 0.8, 1.0, rng) * speed * rng.gen_range(0.9..1.9);
            bits.add(Bit::new(Shape::Spark, pos, up, 0.10, rng.gen_range(0.18..0.42), WHITE_HOT).to(col).vel(v).drag(3.4).falls(12.0).filler());
        }
    };
    match color {
        White => bits.dust(pos, up, Vec3::ZERO, count.min(16).max(3), speed * 0.75, 0.16 + 0.012 * speed),
        Gold => bits.cheer(pos, up, count.min(26), speed * 1.15, GOLD),
        Danger | Red => {
            let c = if color == Danger { bits.danger } else { GOLD };
            // the bigger the old burst, the bigger the bang it stood for
            bits.boom(pos, up, (count as f32 / 9.0).clamp(0.8, 2.4), c);
        }
        Green | Blue | Purple | Cyan => {
            let c = lin(color.color());
            sparks(bits, count / 2 + 1, c, &mut rng);
            for _ in 0..(count / 3).max(1) {
                let at = pos + near(up, 1.0, &mut rng) * 0.35;
                bits.glint(at, rng.gen_range(0.2..0.4), rng.gen_range(0.2..0.45), c * 1.8);
            }
            if count >= 12 {
                bits.ring(pos, up, speed * 0.32, 0.32, 0.14, c);
            }
        }
    }
}

// ------------------------------------------------------------------ drawing

#[derive(Default)]
struct Sheet {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Sheet {
    fn vert(&mut self, p: Vec3, n: Vec3, c: Vec3, a: f32) -> u32 {
        self.pos.push(p.to_array());
        self.nrm.push(n.to_array());
        self.col.push([c.x, c.y, c.z, a]);
        self.pos.len() as u32 - 1
    }
    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend([a, b, c]);
    }
    fn write(self, mesh: &mut Mesh) {
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col);
        mesh.insert_indices(Indices::U32(self.idx));
    }
}

/// Cheap repeatable randomness for a bit's own shape: 0..1 from its seed and an index.
fn hash(seed: u32, i: u32) -> f32 {
    let mut x = seed ^ i.wrapping_mul(0x9E37_79B9);
    x = (x ^ (x >> 15)).wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35);
    ((x ^ (x >> 16)) & 0xFFFF) as f32 / 65535.0
}

/// The ball a puff is made of: directions and triangles of a twice-split octahedron.
fn ball() -> &'static (Vec<Vec3>, Vec<[u32; 3]>) {
    static BALL: std::sync::OnceLock<(Vec<Vec3>, Vec<[u32; 3]>)> = std::sync::OnceLock::new();
    BALL.get_or_init(|| {
        let mut v = vec![Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z];
        let mut t: Vec<[u32; 3]> = vec![[0, 2, 4], [2, 1, 4], [1, 3, 4], [3, 0, 4], [2, 0, 5], [1, 2, 5], [3, 1, 5], [0, 3, 5]];
        for _ in 0..2 {
            let mut mid: std::collections::HashMap<(u32, u32), u32> = Default::default();
            let mut next = Vec::with_capacity(t.len() * 4);
            for [a, b, c] in t {
                let mut m = |x: u32, y: u32, v: &mut Vec<Vec3>| {
                    *mid.entry((x.min(y), x.max(y))).or_insert_with(|| {
                        v.push((v[x as usize] + v[y as usize]).normalize());
                        v.len() as u32 - 1
                    })
                };
                let (ab, bc, ca) = (m(a, b, &mut v), m(b, c, &mut v), m(c, a, &mut v));
                next.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
            }
            t = next;
        }
        (v, t)
    })
}

struct Eye {
    pos: Vec3,
    right: Vec3,
    up: Vec3,
    back: Vec3,
}

fn draw(b: &Bit, eye: &Eye, dim: f32, solid: &mut Sheet, sticker: &mut Sheet, glow: &mut Sheet) {
    let t = (b.age / b.life).clamp(0.0, 1.0);
    let col = b.from.lerp(b.to, t);
    let face = |a: f32, r: f32| (eye.right * a.cos() + eye.up * a.sin()) * r;
    match b.shape {
        Shape::Puff => {
            // swells in the first fifth, then slowly goes: the size does the fading
            let k = (t * 5.0).min(1.0);
            let s = b.size * (0.45 + 0.55 * k * (2.0 - k)) * (1.0 - ((t - 0.35) / 0.65).max(0.0).powf(1.7));
            if s < 0.012 {
                return;
            }
            let (dirs, tris) = ball();
            let base = solid.pos.len() as u32;
            let squash = 1.0 - 0.18 * (1.0 - t);
            for (i, d) in dirs.iter().enumerate() {
                let lump = 0.90 + 0.18 * hash(b.seed, (i as u32) & 7);
                let along = d.dot(b.up);
                let p = *d + b.up * along * (squash - 1.0);
                // painted-on shade: paler where the light gathers, a cool foot
                solid.vert(b.pos + p * s * lump, *d, col * (0.90 + 0.16 * along), 1.0);
            }
            for [x, y, z] in tris {
                solid.tri(base + x, base + y, base + z);
            }
        }
        Shape::Chip => {
            let s = b.size * (1.0 - (t * t * t));
            let axis = Vec3::new(hash(b.seed, 1) - 0.5, hash(b.seed, 2) - 0.5, hash(b.seed, 3) - 0.5).normalize_or(Vec3::X);
            let q = Quat::from_axis_angle(axis, b.turn);
            let half = Vec3::new(0.6 + hash(b.seed, 4), 0.35 + 0.5 * hash(b.seed, 5), 0.6 + 0.8 * hash(b.seed, 6)) * s;
            // a wedge, not a box: one edge pinched
            let pinch = 0.25 + 0.5 * hash(b.seed, 7);
            let corner = |x: f32, y: f32, z: f32| {
                let k = if x > 0.0 { pinch } else { 1.0 };
                b.pos + q * Vec3::new(x * half.x, y * half.y * k, z * half.z * k)
            };
            for (n, c) in [
                (Vec3::X, [(1., -1., 1.), (1., -1., -1.), (1., 1., -1.), (1., 1., 1.)]),
                (Vec3::NEG_X, [(-1., -1., -1.), (-1., -1., 1.), (-1., 1., 1.), (-1., 1., -1.)]),
                (Vec3::Y, [(-1., 1., 1.), (1., 1., 1.), (1., 1., -1.), (-1., 1., -1.)]),
                (Vec3::NEG_Y, [(-1., -1., -1.), (1., -1., -1.), (1., -1., 1.), (-1., -1., 1.)]),
                (Vec3::Z, [(-1., -1., 1.), (1., -1., 1.), (1., 1., 1.), (-1., 1., 1.)]),
                (Vec3::NEG_Z, [(1., -1., -1.), (-1., -1., -1.), (-1., 1., -1.), (1., 1., -1.)]),
            ] {
                let v = c.map(|(x, y, z)| solid.vert(corner(x, y, z), q * n, col, 1.0));
                solid.tri(v[0], v[1], v[2]);
                solid.tri(v[0], v[2], v[3]);
            }
        }
        Shape::Spark => {
            let speed = b.vel.length();
            if speed < 0.05 {
                return;
            }
            let way = b.vel / speed;
            let len = (speed * 0.055).clamp(b.size * 1.5, 1.6) * (1.0 - t * 0.6);
            let side = way.cross(b.pos - eye.pos).normalize_or(eye.right) * b.size * (1.0 - t);
            let hot = col * dim;
            let tail = glow.vert(b.pos - way * len, eye.back, hot, 0.0);
            let l = glow.vert(b.pos - way * len * 0.22 + side, eye.back, hot, 1.0);
            let r = glow.vert(b.pos - way * len * 0.22 - side, eye.back, hot, 1.0);
            let head = glow.vert(b.pos + way * b.size, eye.back, hot * 1.4, 1.0);
            glow.tri(tail, r, l);
            glow.tri(l, r, head);
        }
        Shape::Star => {
            let grow = (t * 7.0).min(1.0);
            let s = b.size * grow * (2.0 - grow) * (1.0 - ((t - 0.6) / 0.4).max(0.0));
            if s < 0.01 {
                return;
            }
            // tips over as it spins, like a coin
            let lean = 0.35 + 0.65 * (b.turn * 0.5).cos().abs();
            let c = sticker.vert(b.pos, eye.back, col * dim, 1.0);
            let first = c + 1;
            for i in 0..10 {
                let a = b.turn + i as f32 / 10.0 * std::f32::consts::TAU;
                let r = if i % 2 == 0 { s } else { s * 0.46 };
                let p = face(a, r);
                let p = p - eye.right * p.dot(eye.right) * (1.0 - lean);
                sticker.vert(b.pos + p, eye.back, col * dim, 1.0);
            }
            for i in 0..10 {
                sticker.tri(c, first + i, first + (i + 1) % 10);
            }
        }
        Shape::Burst { points } => {
            // two drawings: a solid white star, then the same star hollowing out as it goes
            let n = points.max(4) as u32 * 2;
            let snap = (t / 0.3).min(1.0);
            let s = b.size * (0.72 + 0.28 * snap * (2.0 - snap)) * (1.0 + 0.12 * t);
            let hole = ((t - 0.30) / 0.70).clamp(0.0, 1.0).powf(0.7);
            let toward = b.pos + eye.back * 0.35 * b.size.min(1.2);
            let tone = |inner: bool| if inner { b.from } else { b.from.lerp(b.to, (t * 2.2).min(1.0)) } * dim;
            let rim: Vec<Vec3> = (0..n)
                .map(|i| {
                    let a = b.turn + (i as f32 + 0.5 * (hash(b.seed, i) - 0.5)) / n as f32 * std::f32::consts::TAU;
                    let long = 0.78 + 0.44 * hash(b.seed, i + 40);
                    face(a, s * if i % 2 == 0 { long } else { 0.44 + 0.08 * hash(b.seed, i + 80) })
                })
                .collect();
            let first = sticker.pos.len() as u32;
            for p in &rim {
                sticker.vert(toward + *p, eye.back, tone(false), 1.0);
                sticker.vert(toward + *p * hole, eye.back, tone(hole < 0.05), 1.0);
            }
            for i in 0..n {
                let (a, bb) = (first + i * 2, first + ((i + 1) % n) * 2);
                sticker.tri(a + 1, a, bb);
                sticker.tri(a + 1, bb, bb + 1);
            }
        }
        Shape::Glint => {
            let k = (std::f32::consts::PI * t).sin();
            let s = b.size * k;
            if s < 0.01 {
                return;
            }
            let c = glow.vert(b.pos, eye.back, col * dim * 1.6, 1.0);
            let first = c + 1;
            for i in 0..8 {
                let a = b.turn + i as f32 / 8.0 * std::f32::consts::TAU;
                let r = if i % 4 == 0 { s } else if i % 2 == 0 { s * 0.62 } else { s * 0.13 };
                glow.vert(b.pos + face(a, r), eye.back, col * dim, if i % 2 == 0 { 0.6 } else { 1.0 });
            }
            for i in 0..8 {
                glow.tri(c, first + i, first + (i + 1) % 8);
            }
        }
        Shape::Ring { width } => {
            let k = 1.0 - (1.0 - t).powi(3);
            let r = b.size * k;
            let w = b.size * width * (1.0 - t);
            let (tx, bx) = sphere::tangent_frame(b.up);
            let core = b.pos.length();
            let n = 40;
            let first = glow.pos.len() as u32;
            for i in 0..n {
                let a = i as f32 / n as f32 * std::f32::consts::TAU;
                let out = tx * a.cos() + bx * a.sin();
                for (rr, alpha) in [(r + w * 0.5, 1.0), (r - w * 0.5, 0.9), (r - w * 2.4, 0.0)] {
                    // on the curve of the world, not on a flat plate stuck through it
                    let p = (b.pos + out * rr.max(0.0)).normalize_or(b.up) * (core + 0.10);
                    glow.vert(p, b.up, col * dim, alpha * (1.0 - t * t));
                }
            }
            for i in 0..n {
                let (a, c) = (first + i * 3, first + ((i + 1) % n) * 3);
                for j in 0..2 {
                    glow.tri(a + j, c + j, a + j + 1);
                    glow.tri(a + j + 1, c + j, c + j + 1);
                }
            }
        }
        Shape::Zap { to } => {
            let len = to.length();
            if len < 0.05 {
                return;
            }
            let way = to / len;
            let n = ((len / 0.55) as u32).clamp(3, 16);
            // a new bolt every twentieth of a second
            let flick = b.seed.wrapping_add((b.age * 22.0) as u32 * 7919);
            let u = way.cross(eye.back).normalize_or(eye.up);
            let w = b.size * (1.0 - t).max(0.15);
            let first = glow.pos.len() as u32;
            for i in 0..=n {
                let f = i as f32 / n as f32;
                let slack = (std::f32::consts::PI * f).sin();
                let kick = (hash(flick, i) - 0.5) * 2.0 * slack * (0.16 * len).min(0.55);
                let lift = (hash(flick, i + 64) - 0.5) * slack * (0.12 * len).min(0.4);
                let p = b.pos + to * f + u * kick + b.up * lift;
                let half = u * w * if i == 0 || i == n { 0.25 } else { 0.6 + 0.8 * hash(flick, i + 128) };
                glow.vert(p + half, eye.back, col * dim, 1.0);
                glow.vert(p - half, eye.back, col * dim, 1.0);
            }
            for i in 0..n {
                let a = first + i * 2;
                glow.tri(a, a + 1, a + 2);
                glow.tri(a + 2, a + 1, a + 3);
            }
        }
        Shape::Swoosh { from, sweep, inner } => {
            // the head outruns the tail: a comma of light the length of the swing
            let head = 1.0 - (1.0 - (t * 1.55).min(1.0)).powi(3);
            let tail = ((t - 0.22) / 0.78).clamp(0.0, 1.0).powf(1.25);
            if head - tail < 0.01 {
                return;
            }
            let n = ((sweep.abs() / 0.16) as u32).clamp(8, 40);
            let core = b.pos.length();
            let first = glow.pos.len() as u32;
            for i in 0..=n {
                let f = i as f32 / n as f32; // 0 at the tail, 1 at the head
                let a = sweep * (tail + (head - tail) * f);
                let out = Quat::from_axis_angle(b.up, a) * from;
                // fat behind the head, sharp at both ends
                let fat = f.powf(0.8) * (1.0 - ((f - 0.9) / 0.1).max(0.0).powi(2) * 0.75);
                let mid = 0.5 + inner * 0.5;
                let half = (1.0 - inner) * 0.5 * fat;
                let edge = |r: f32| {
                    let p = b.pos + out * b.size * r;
                    p.normalize_or(b.up) * (core + (p.length() - core) * 0.0)
                };
                let hot = b.from.lerp(b.to, (1.0 - f) * 0.9 + t * 0.4) * dim;
                glow.vert(edge(mid + half), b.up, hot * 1.15, 0.25 + 0.75 * f);
                glow.vert(edge(mid + half * 0.55), b.up, hot, (0.10 + 0.62 * f) * (1.0 - t * 0.5));
                glow.vert(edge(mid - half), b.up, hot * 0.9, 0.0);
            }
            for i in 0..n {
                let (a, c) = (first + i * 3, first + (i + 1) * 3);
                for j in 0..2 {
                    glow.tri(a + j, c + j, a + j + 1);
                    glow.tri(a + j + 1, c + j, c + j + 1);
                }
            }
        }
    }
}

#[derive(Component, Clone, Copy, PartialEq)]
pub enum BitSheet {
    Solid,
    Sticker,
    Glow,
}

pub fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(Bits { dim: 1.0, danger: lin(crate::content::palettes::Palette::Standard.danger()), dust: CREAM * 0.7, ..default() });
    let blank = || {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        // (one speck at the centre of the world: an empty vertex buffer is not a legal mesh)
        let mut s = Sheet::default();
        let v = s.vert(Vec3::ZERO, Vec3::Y, Vec3::ZERO, 0.0);
        s.tri(v, v, v);
        s.write(&mut m);
        m
    };
    let flat = |alpha_mode| StandardMaterial { base_color: Color::WHITE, unlit: true, alpha_mode, double_sided: true, cull_mode: None, ..default() };
    for (sheet, mat) in [
        (BitSheet::Solid, StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 1.0, reflectance: 0.0, ..default() }),
        (BitSheet::Sticker, flat(AlphaMode::Opaque)),
        (BitSheet::Glow, StandardMaterial { depth_bias: 30.0, ..flat(AlphaMode::Blend) }),
    ] {
        commands.spawn((
            sheet,
            Mesh3d(meshes.add(blank())),
            MeshMaterial3d(materials.add(mat)),
            Transform::default(),
            Visibility::Hidden,
            // its box is the whole sky; its shadow would be a flicker nobody asked for
            NoFrustumCulling,
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}

/// Everything flies on, on the game's own clock: a hitstop holds the sparks in the air too.
pub fn step(time: Res<Time>, planet: Option<Res<CurrentPlanet>>, mut bits: ResMut<Bits>) {
    let dt = time.delta_secs();
    if dt <= 0.0 || bits.list.is_empty() {
        return;
    }
    bits.list.retain_mut(|b| {
        if b.wait > 0.0 {
            b.wait -= dt;
            return true;
        }
        b.age += dt;
        if b.age >= b.life {
            return false;
        }
        b.vel -= b.up * b.gravity * dt;
        b.vel *= (-b.drag * dt).exp();
        b.pos += b.vel * dt;
        b.turn += b.spin * dt;
        if b.shape == Shape::Chip && b.gravity > 0.0 && b.vel.dot(b.up) < 0.0 {
            if let Some(planet) = &planet {
                let d = b.pos.normalize_or(b.up);
                let floor = planet.surface(d) + b.size * 0.4;
                if b.pos.length() < floor {
                    b.pos = d * floor;
                    let down = b.vel.dot(d);
                    b.vel = (b.vel - d * down) * 0.55 - d * down * 0.38;
                    b.spin *= 0.5;
                }
            }
        }
        true
    });
}

pub fn paint(
    mut bits: ResMut<Bits>,
    cam: Query<&Transform, (With<Camera3d>, With<PlayerRig>)>,
    mut sheets: Query<(&BitSheet, &Mesh3d, &mut Visibility)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Ok(cam) = cam.single() else { return };
    let eye = Eye { pos: cam.translation, right: cam.right().into(), up: cam.up().into(), back: cam.back().into() };
    let (mut solid, mut sticker, mut glow) = (Sheet::default(), Sheet::default(), Sheet::default());
    for b in bits.list.iter().filter(|b| b.wait <= 0.0) {
        draw(b, &eye, bits.dim, &mut solid, &mut sticker, &mut glow);
    }
    let dim = bits.dim;
    for (head, tail, width, col, alpha) in bits.streaks.drain(..) {
        let way = head - tail;
        let side = way.cross(head - eye.pos).normalize_or(eye.right) * width * 0.5;
        let (hot, a) = (col * dim, alpha);
        let end = glow.vert(tail, eye.back, hot * 0.6, 0.0);
        let mid = head - way * 0.30;
        let (l, r) = (glow.vert(mid + side * 0.72, eye.back, hot, a * 0.55), glow.vert(mid - side * 0.72, eye.back, hot, a * 0.55));
        let (hl, hr) = (glow.vert(head + side, eye.back, hot * 1.3, a), glow.vert(head - side, eye.back, hot * 1.3, a));
        glow.idx.extend([end, r, l, l, r, hr, l, hr, hl]);
    }
    for (kind, mesh, mut vis) in &mut sheets {
        let s = match kind {
            BitSheet::Solid => std::mem::take(&mut solid),
            BitSheet::Sticker => std::mem::take(&mut sticker),
            BitSheet::Glow => std::mem::take(&mut glow),
        };
        let want = if s.idx.is_empty() { Visibility::Hidden } else { Visibility::Visible };
        vis.set_if_neq(want);
        if !s.idx.is_empty() {
            if let Some(m) = meshes.get_mut(&mesh.0) {
                s.write(m);
            }
        }
    }
}

/// Nothing hangs in the air when the world under it is gone.
pub fn sweep(mut bits: ResMut<Bits>) {
    bits.clear();
}

/// Rules-check: every shape draws whole triangles with finite corners at every age, bits die on
/// time, and a full sky turns filler away before it turns a kill away.
pub fn self_check() -> Result<(), String> {
    let up = Vec3::Y;
    let eye = Eye { pos: Vec3::new(0.0, 70.0, 9.0), right: Vec3::X, up: Vec3::Y, back: Vec3::Z };
    for shape in [
        Shape::Puff,
        Shape::Chip,
        Shape::Spark,
        Shape::Star,
        Shape::Burst { points: 8 },
        Shape::Glint,
        Shape::Ring { width: 0.15 },
        Shape::Zap { to: Vec3::new(4.0, 0.5, 1.0) },
        Shape::Swoosh { from: Vec3::X, sweep: 2.4, inner: 0.5 },
    ] {
        let mut drawn = 0;
        for i in 0..=20 {
            let mut b = Bit::new(shape, Vec3::Y * 65.0, up, 0.8, 1.0, CREAM).vel(Vec3::new(3.0, 5.0, 1.0));
            b.age = i as f32 / 20.0;
            let (mut a, mut c, mut g) = (Sheet::default(), Sheet::default(), Sheet::default());
            draw(&b, &eye, 1.0, &mut a, &mut c, &mut g);
            for s in [&a, &c, &g] {
                drawn += s.idx.len();
                if s.idx.len() % 3 != 0 || s.idx.iter().any(|i| *i as usize >= s.pos.len()) {
                    return Err(format!("{shape:?} at age {:.2} draws a broken triangle", b.age));
                }
                if s.pos.iter().flatten().chain(s.nrm.iter().flatten()).chain(s.col.iter().flatten()).any(|x| !x.is_finite()) {
                    return Err(format!("{shape:?} at age {:.2} has a corner at infinity", b.age));
                }
            }
        }
        if drawn == 0 {
            return Err(format!("{shape:?} never draws anything"));
        }
    }
    let mut bits = Bits { dim: 1.0, dust: CREAM, ..default() };
    let blow = Blow { pos: Vec3::Y * 65.0, up, way: Vec3::X, tint: GOLD, body: CREAM, weight: 1.0, crit: false };
    for _ in 0..400 {
        bits.star(&blow);
        bits.leave(&blow, Vec3::Y * 64.0);
    }
    if bits.len() > MAX_BITS {
        return Err(format!("{} bits in a sky that holds {MAX_BITS}", bits.len()));
    }
    let bursts = bits.list.iter().filter(|b| matches!(b.shape, Shape::Burst { .. })).count();
    if bursts < 150 {
        return Err(format!("only {bursts} of 400 kills showed their impact: filler crowds them out"));
    }
    Ok(())
}
