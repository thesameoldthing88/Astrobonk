//! Every puff, spark, star, chip, swoosh and lightning bolt in the game.
//!
//! One list of tiny records (`Bits`), stepped on the CPU and rebuilt every frame into three
//! meshes, so nine hundred of them cost three draw calls and no entity churn:
//!
//! * **solid**: lit, opaque, inked. Flying chips.
//! * **sticker**: unlit, opaque, inked, flat to the camera: impact stars, and smoke. A puff is a
//!   cartoon cloud (scallops, a lit shape on a shaded one), not a ball: balls of smoke under a
//!   toon light read as boulders, and a fog texture blurs the horde behind it.
//! * **glow**: light, added over the picture, no ink. Sparks, streaks, rings, lightning.
//!
//! Next to the list there are strokes, drawn for one frame by whoever owns them and forgotten:
//! the ribbon behind a thrown knife (`ribbon`), a laser (`beam`), a yo-yo's string (`cord`), the
//! edge of a cold field (`band`), the light standing over a prize (`shaft`).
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
use bevy::asset::{uuid_handle, RenderAssetUsages};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline, MeshPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, CompareFunction, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::{Shader, ShaderRef};
use rand::Rng;
use std::f32::consts::{PI, TAU};

/// The most bits alive at once. Past three quarters of it, filler (dust, chips) is turned away
/// so that the hits that matter still show.
pub const MAX_BITS: usize = 900;
/// Corners of paint on the ground, all told.
const MAX_FLOOR: u32 = 60_000;
/// How far the ground may stand up through paint that lies on it before it is a hill in front of
/// it, metres (`peril::self_check` holds every world to it).
pub const PAINT_RISES: f32 = 0.7;
/// The normal of paint that lies on the ground: none. (Nothing else in the glow has one that
/// matters, so it is as good a flag as any.)
const FLAT: Vec3 = Vec3::ZERO;
/// ...and the most strokes in one frame.
const MAX_STROKES: usize = 420;
/// How much quieter a friend's light is than your own.
const FRIEND: f32 = 0.5;
/// The most of the picture a laser may take to either side of its wire, however near the lens it
/// passes (metres of glow to a metre of distance).
const LASER_SHARE: f32 = 0.11;
const MIGHTY: f32 = 1.5;
/// How fast its coil turns, if it has one, in radians a metre.
const COIL: f32 = 0.85;
/// ...and a cloud, and the star of a blow, by the same measure. What goes off beside you may not
/// hide what comes for you.
const CLOUD_SHARE: f32 = 0.085;
const STAR_SHARE: f32 = 0.28;
/// ...and a tongue of flame, from foot to tip.
const LICK_SHARE: f32 = 0.13;
/// Half of a lightning bolt, likewise.
const BOLT_SHARE: f32 = 0.0105;

/// Colours, linear and allowed over one: what is brighter than white blooms.
pub const CREAM: Vec3 = Vec3::new(1.0, 0.90, 0.72);
pub const WHITE_HOT: Vec3 = Vec3::new(3.2, 3.0, 2.6);
pub const GOLD: Vec3 = Vec3::new(1.0, 0.56, 0.06);
const FIRE: Vec3 = Vec3::new(1.0, 0.70, 0.12);
/// Tomato. With pasta in it (`Bits::ragu`): in the dark, on a battlefield, sauce by itself is not
/// sauce.
pub const TOMATO: Vec3 = Vec3::new(1.30, 0.15, 0.145);
const PASTA: Vec3 = Vec3::new(1.55, 1.06, 0.42);
const BASIL: Vec3 = Vec3::new(0.10, 0.55, 0.07);
/// Clean smoke, off something that burns well: a rocket's, a launched body's. (Cream itself comes
/// out of the grade as mud.)
pub const SMOKE: Vec3 = Vec3::new(1.65, 1.50, 1.24);

/// sRGB to the linear triple the bits are painted in.
pub fn lin(c: Color) -> Vec3 {
    let l = c.to_linear();
    Vec3::new(l.red, l.green, l.blue)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// A cartoon cloud: swells fast, then shrinks to nothing as it slows.
    Puff,
    /// A tongue of flame on whatever burns, `size` tall: up in a snap, swaying, and then its foot
    /// lets go and the rest is off over the top. It is light itself, and as bright at night.
    Lick,
    /// A tumbling fragment. Falls, and bounces once off the ground.
    Chip,
    /// A hot streak, stretched along the way it flies.
    Spark,
    /// A five-pointed star, spinning, facing you.
    Star,
    /// The impact: a jagged star, whole for an instant, whose points then fly off on their own.
    Burst { points: u8 },
    /// A four-pointed twinkle that blooms and is gone.
    Glint,
    /// A ring lying on the world, growing, following the curve of the planet.
    Ring { width: f32 },
    /// Part of one: `sweep` radians of it starting at `from`, for a noise that goes one way.
    Arc { from: Vec3, sweep: f32, width: f32 },
    /// Something spilt: an uneven patch on the ground, wet edge and lit middle.
    Blot,
    /// Burnt ground: a ragged stain with the ground still in it. It fades where everything else
    /// here shrinks: a burn that closes up looks like a hole that does.
    Scorch,
    /// Ice: a crystal up out of the ground in a snap, leaning `lean` off the vertical.
    Spike { lean: Vec3 },
    /// A jagged bolt to a point (relative to `pos`), redrawn as it lives.
    Zap { to: Vec3 },
    /// A cartoon's lightning to a point (relative to `pos`): all elbows, up over whatever stands
    /// between, in flat paint with a line round it, and in front of the crowd it jumps through.
    Bolt { to: Vec3 },
    /// A strand of spaghetti, lying in loops.
    Noodle,
    /// A leaf of basil, lying on top.
    Leaf,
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
    /// How much less there is of it than of your own (`Bits::of`).
    thin: f32,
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
            thin: 0.0,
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
    /// For this frame only, at its fullest: for things redrawn every frame by whoever owns them.
    pub fn held(mut self) -> Self {
        self.life = 1e-3;
        self.age = 0.4e-3;
        self
    }
}

/// What a stroke is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stuff {
    /// Light in flat paint: bright at its first point, coming to a point at its last.
    Ribbon,
    /// A bolt in flat paint, the same all the way along: hard bands inside a line of its own ink.
    Beam,
    /// Light: a white-hot wire in a sheath of its colour, and a glow that is gone at the edge.
    Laser,
    /// What winds round a laser that is too much for one wire: drawn over it, on the same line.
    Coil,
    /// What light leaves on the ground it passes over.
    Wash,
    /// A thing: opaque, inked, even.
    Cord,
}

#[derive(Clone, Copy, Debug)]
struct Stroke {
    stuff: Stuff,
    first: usize,
    n: usize,
    width: f32,
    col: Vec3,
    alpha: f32,
}

/// The edge of a field on the ground.
#[derive(Clone, Copy, Debug)]
pub struct Band {
    /// Its middle (a direction) and its radius over the ground, metres.
    pub dir: Vec3,
    pub radius: f32,
    /// The bright line's width, and how far in its light reaches.
    pub line: f32,
    pub inner: f32,
    pub col: Vec3,
    pub alpha: f32,
    /// How much of it is washed over everything inside (0..1 of `alpha`).
    pub wash: f32,
    /// Teeth of frost reaching inward (0 = a clean edge), and how far round they are turned.
    pub teeth: u32,
    pub turn: f32,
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
    /// How much of it that cost (0..1; everything it had = 1).
    pub force: f32,
    pub crit: bool,
}

#[derive(Resource, Default)]
pub struct Bits {
    list: Vec<Bit>,
    /// Drawn once and forgotten.
    streaks: Vec<(Vec3, Vec3, f32, Vec3, f32)>,
    strokes: Vec<Stroke>,
    pts: Vec<Vec3>,
    bands: Vec<Band>,
    shafts: Vec<(Vec3, f32, f32, Vec3, f32)>,
    /// Paint on the ground, laid down in the order it was asked for, under everything that flies.
    floor: Sheet,
    /// ...and the coat under that one (`under`).
    bed: Sheet,
    /// Flash reduction dims everything that glows.
    pub dim: f32,
    /// The palette's colours for danger and for what the horde shoots (`apply_fx_settings`
    /// keeps them).
    pub danger: Vec3,
    pub foe: Vec3,
    /// The world's dust, and its sun (smoke is flat, so it has to be told where the light is).
    pub dust: Vec3,
    /// ...and what is left of the ground after an explosion.
    pub soot: Vec3,
    pub sun: Option<crate::daynight::Sun>,
    /// Photosensitivity mode: nothing in here may flicker.
    pub calm: bool,
    /// The astronaut this screen belongs to (`step` keeps it), and how much quieter than his
    /// whatever is being drawn just now is.
    me: Option<Entity>,
    aside: f32,
    /// The game's own clock, for whatever moves along a stroke.
    clock: f32,
    /// Above which spot the lens is, how far round the world from there (radians) anything on the
    /// ground can be seen, and how big the world is (`step` keeps it; nothing: nobody has said).
    lens: Option<(Vec3, f32, f32)>,
    /// Killing blows and bodies leaving so far this frame.
    fresh: (u32, u32),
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
        self.wipe();
    }

    /// Forget what was drawn for one frame.
    fn wipe(&mut self) {
        self.streaks.clear();
        self.strokes.clear();
        self.pts.clear();
        self.bands.clear();
        self.shafts.clear();
        self.floor = Sheet::default();
        self.bed = Sheet::default();
    }

    /// What `f` draws is `who`'s doing. If that is a friend it is all there, and quieter: four
    /// people's fireworks in one place, and you can still tell which of them are yours.
    pub fn of(&mut self, who: impl Into<Option<Entity>>, f: impl FnOnce(&mut Bits)) {
        let was = self.aside;
        self.aside = if self.me.zip(who.into()).is_some_and(|(me, who)| me != who) { FRIEND } else { 0.0 };
        f(self);
        self.aside = was;
    }

    pub fn add(&mut self, mut b: Bit) {
        if self.aside > 0.0 {
            b.thin = self.aside;
            if matches!(b.shape, Shape::Burst { .. } | Shape::Star) {
                // (paint has no thin coat: it is a smaller star)
                b.size *= 1.0 - 0.5 * self.aside;
            }
        }
        let full = self.list.len() >= if b.filler { MAX_BITS * 3 / 4 } else { MAX_BITS };
        if full || !b.pos.is_finite() || !b.vel.is_finite() {
            self.refused += 1;
            return;
        }
        self.list.push(b);
    }

    /// A blow that landed and did not kill: a small flash and a few sparks the way it went, as big
    /// as the hole it made.
    pub fn hit(&mut self, b: &Blow) {
        let mut rng = rand::thread_rng();
        let k = if b.crit { 1.0 } else { 0.50 + 0.42 * b.force } * b.weight.sqrt();
        let way = if b.way.length_squared() > 1e-4 { b.way.normalize() } else { b.up };
        self.add(
            Bit::new(Shape::Burst { points: if b.crit { 9 } else { 6 } }, b.pos, b.up, 0.62 * k, if b.crit { 0.17 } else { 0.13 }, WHITE_HOT)
                .to(b.tint * 1.6)
                .spin(rng.gen_range(0.0..6.3), 0.0)
                .filler(),
        );
        for _ in 0..if b.crit { 7 } else { 2 + (2.0 * b.force) as usize } {
            let v = near(way + b.up * 0.35, 0.5, &mut rng) * rng.gen_range(8.0..15.0) * k.max(0.7);
            self.add(Bit::new(Shape::Spark, b.pos, b.up, 0.10 * k.max(0.7), rng.gen_range(0.14..0.26), WHITE_HOT).to(b.tint).vel(v).drag(5.0).falls(9.0).filler());
        }
        if b.crit {
            let a = rng.gen_range(0.0..6.3);
            self.add(Bit::new(Shape::Star, b.pos, b.up, 0.30, 0.42, GOLD * 1.6).to(CREAM).vel(near(way + b.up, 0.5, &mut rng) * 6.5).drag(3.0).falls(12.0).spin(a, 9.0));
        }
    }

    /// The killing blow, the instant it lands: a white star over the body. A whole crowd going at
    /// once is one picture, not forty: after the first few in a frame the stars are small, and
    /// then there are none.
    pub fn star(&mut self, b: &Blow) {
        self.fresh.0 += 1;
        let shy = match self.fresh.0 {
            0..=5 => 1.0,
            6..=16 => 0.55,
            _ if b.weight > 1.5 => 1.0,
            _ => return,
        };
        let mut rng = rand::thread_rng();
        let k = b.weight.sqrt() * shy;
        self.add(
            Bit::new(Shape::Burst { points: if b.weight > 1.5 || b.crit { 11 } else { 8 } }, b.pos, b.up, (if b.crit { 1.45 } else { 1.1 }) * k, 0.20 + 0.04 * k, WHITE_HOT)
                .to(b.tint * 1.5)
                .spin(rng.gen_range(0.0..6.3), 0.0),
        );
    }

    /// ...and the moment it goes (`orbit`): the ground kicked out from under it, a few pieces of
    /// it, sparks the way it went.
    pub fn leave(&mut self, b: &Blow, foot: Vec3) {
        self.fresh.1 += 1;
        let crowd = b.weight < 1.5 && self.fresh.1 > 8;
        let mut rng = rand::thread_rng();
        let k = b.weight.sqrt();
        let way = if b.way.length_squared() > 1e-4 { b.way.normalize() } else { b.up };
        for _ in 0..if crowd { 1 } else { (4.0 * k) as usize } {
            let v = near(way + b.up * 0.25, 0.55, &mut rng) * rng.gen_range(11.0..20.0);
            self.add(Bit::new(Shape::Spark, b.pos, b.up, 0.13, rng.gen_range(0.18..0.34), WHITE_HOT).to(b.tint).vel(v).drag(4.0).falls(10.0).filler());
        }
        // the kick: one fat cloud where it stood and two more dragged after it
        for i in 0..if crowd { 1 } else { 3 } {
            let f = i as f32;
            let side = round(b.up, &mut rng) * 0.22 * k;
            self.puff(foot + way * (0.25 + 0.75 * f) * k + side, b.up, way * (2.0 + 5.0 * f) + side * 5.0, (0.52 - 0.13 * f) * k * rng.gen_range(0.85..1.15), rng.gen_range(0.34..0.5) + 0.05 * f);
        }
        for _ in 0..if crowd { 1 } else { (3.0 * k) as usize } {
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

    fn stroke(&mut self, stuff: Stuff, pts: impl IntoIterator<Item = Vec3>, width: f32, col: Vec3, alpha: f32) {
        let first = self.pts.len();
        if self.strokes.len() >= MAX_STROKES {
            return;
        }
        self.pts.extend(pts);
        let n = self.pts.len() - first;
        if n < 2 || self.pts[first..].iter().any(|p| !p.is_finite()) {
            self.pts.truncate(first);
            return;
        }
        self.strokes.push(Stroke { stuff, first, n, width, col, alpha: alpha * (1.0 - self.aside) });
    }

    /// For this frame only: light trailing along `pts`, the newest first.
    pub fn ribbon(&mut self, pts: impl IntoIterator<Item = Vec3>, width: f32, col: Vec3, alpha: f32) {
        self.stroke(Stuff::Ribbon, pts, width, col, alpha);
    }

    /// For this frame only: a laser along `pts`.
    pub fn beam(&mut self, pts: impl IntoIterator<Item = Vec3>, width: f32, col: Vec3, alpha: f32) {
        self.stroke(Stuff::Beam, pts, width, col, alpha);
    }

    /// For this frame only: a laser along `pts`, `width` metres across to where its glow ends.
    /// However close to the lens it passes, it never takes more than its share of the picture.
    pub fn laser(&mut self, pts: impl IntoIterator<Item = Vec3>, width: f32, col: Vec3, alpha: f32) {
        self.stroke(Stuff::Laser, pts, width, col, alpha);
    }

    /// For this frame only: two strands turning round a laser of the same width along `pts`.
    pub fn coil(&mut self, pts: impl IntoIterator<Item = Vec3>, width: f32, col: Vec3, alpha: f32) {
        self.stroke(Stuff::Coil, pts, width, col, alpha);
    }

    /// For this frame only: light lying on the ground along `pts`.
    pub fn wash(&mut self, pts: impl IntoIterator<Item = Vec3>, width: f32, col: Vec3, alpha: f32) {
        self.stroke(Stuff::Wash, pts, width, col, alpha);
    }

    /// For this frame only: a cord along `pts`.
    pub fn cord(&mut self, pts: impl IntoIterator<Item = Vec3>, width: f32, col: Vec3) {
        self.stroke(Stuff::Cord, pts, width, col, 1.0);
    }

    /// For this frame only: the edge of a field on the ground.
    pub fn band(&mut self, mut b: Band) {
        b.alpha *= 1.0 - self.aside;
        if self.bands.len() < 48 && b.dir.is_finite() && b.radius > 0.02 {
            self.bands.push(b);
        }
    }

    /// For this frame only: a strip of paint, in rows of two corners (where, what colour, how
    /// solid). Whoever lays it keeps it on the ground (`peril`). Flash reduction leaves it alone:
    /// it is how you know what is about to hurt.
    pub fn floor(&mut self, rows: impl IntoIterator<Item = [(Vec3, Vec3, f32); 2]>) {
        self.strip(rows, FLAT);
    }

    /// Which spot of the world the lens is over.
    pub fn over(&self) -> Option<Vec3> {
        self.lens.map(|l| l.0)
    }

    /// What `f` paints on the ground is his, or a friend's: what somebody left behind him, dropped
    /// or set off. It lies under every warning, whoever paints first: nothing that anybody fires
    /// may hide what is coming for him. (The fields of `band` do the same by themselves.)
    pub fn under(&mut self, f: impl FnOnce(&mut Bits)) {
        std::mem::swap(&mut self.floor, &mut self.bed);
        f(self);
        std::mem::swap(&mut self.floor, &mut self.bed);
    }

    /// Is everything on the ground within `wide` metres of `dir` behind the world? Then whoever paints
    /// there can save himself the soundings. (Most of a planet this small always is: when every cap
    /// on it goes off, there are four rings behind the horizon for one that anybody sees.)
    pub fn behind_the_world(&self, dir: Vec3, wide: f32) -> bool {
        self.lens.is_some_and(|(over, far, r)| over.angle_between(dir) > far + wide / r)
    }

    /// The same, but standing up: a pane of glass, which the ground can hide.
    pub fn pane(&mut self, rows: impl IntoIterator<Item = [(Vec3, Vec3, f32); 2]>) {
        self.strip(rows, Vec3::Y);
    }

    fn strip(&mut self, rows: impl IntoIterator<Item = [(Vec3, Vec3, f32); 2]>, way: Vec3) {
        let first = self.floor.pos.len() as u32;
        if first > MAX_FLOOR {
            self.refused += 1;
            return;
        }
        let mut n = 0;
        for row in rows {
            for (p, c, a) in row {
                self.floor.solid(p, way, c, a);
            }
            n += 1;
        }
        self.floor.strip(first, 2, n.max(1) - 1);
    }

    /// Every corner of the paint on the ground so far this frame (`peril::self_check`).
    pub fn painted(&self) -> impl Iterator<Item = (Vec3, Vec3, f32)> + '_ {
        self.floor.pos.iter().zip(&self.floor.col).map(|(p, c)| (Vec3::from(*p), Vec3::new(c[0], c[1], c[2]), c[3]))
    }

    /// ...and every triangle of it.
    pub fn painted_faces(&self) -> impl Iterator<Item = [Vec3; 3]> + '_ {
        self.floor.idx.chunks_exact(3).map(|t| [0, 1, 2].map(|k| Vec3::from(self.floor.pos[t[k] as usize])))
    }

    /// For this frame only: a shaft of light standing on `foot`. On a world this small it
    /// sticks up over the horizon, which is how you find a thing behind it.
    pub fn shaft(&mut self, foot: Vec3, height: f32, width: f32, col: Vec3, alpha: f32) {
        if self.shafts.len() < 64 && foot.is_finite() {
            self.shafts.push((foot, height, width, col, alpha));
        }
    }

    /// One cloud of the world's dust.
    pub fn puff(&mut self, pos: Vec3, up: Vec3, vel: Vec3, size: f32, life: f32) {
        let c = self.dust;
        let turn = rand::random::<f32>() * TAU;
        self.add(Bit::new(Shape::Puff, pos, up, size, life, c * 1.06).to(c * 0.92).vel(vel).drag(4.6).falls(-1.2).spin(turn, 0.0).filler());
    }

    /// The same, thrown out of a blast that has only just begun.
    fn puff_out(&mut self, pos: Vec3, up: Vec3, vel: Vec3, size: f32, life: f32, after: f32) {
        let c = self.dust;
        let turn = rand::random::<f32>() * TAU;
        self.add(Bit::new(Shape::Puff, pos, up, size, life, c * 1.15).to(c * 0.92).vel(vel).drag(5.4).falls(-1.0).spin(turn, 0.0).after(after));
    }

    /// Burnt ground, `radius` metres of it.
    pub fn scorch(&mut self, pos: Vec3, up: Vec3, radius: f32, life: f32) {
        self.add(Bit::new(Shape::Scorch, pos, up, radius, life, self.soot).filler());
    }

    /// Smoke of any colour.
    pub fn smoke(&mut self, pos: Vec3, up: Vec3, vel: Vec3, size: f32, life: f32, from: Vec3, to: Vec3) {
        let turn = rand::random::<f32>() * TAU;
        self.add(Bit::new(Shape::Puff, pos, up, size, life, from).to(to).vel(vel).drag(3.8).falls(-1.6).spin(turn, 0.0).filler());
    }

    /// A tongue of flame, `size` tall: `heart` is the inside of it, `skin` the outside.
    pub fn lick(&mut self, pos: Vec3, up: Vec3, size: f32, life: f32, heart: Vec3, skin: Vec3) {
        let lean = rand::random::<f32>() * 0.5 - 0.25;
        self.add(Bit::new(Shape::Lick, pos, up, size, life, heart).to(skin).spin(lean, 0.0).filler());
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

    /// Something wet landed: a patch of it on the ground, and what flew off.
    pub fn splat(&mut self, pos: Vec3, up: Vec3, radius: f32, life: f32, col: Vec3) {
        let mut rng = rand::thread_rng();
        self.add(Bit::new(Shape::Blot, pos, up, radius, life, col));
        for _ in 0..(3.0 + radius * 2.0).min(10.0) as usize {
            let out = round(up, &mut rng);
            let far = radius * rng.gen_range(0.95..1.35);
            self.add(Bit::new(Shape::Blot, pos + out * far, up, radius * rng.gen_range(0.07..0.16), life * rng.gen_range(0.5..0.9), col).after(0.03).filler());
            let v = (out * rng.gen_range(0.6..1.2) + up * rng.gen_range(0.5..1.2)) * radius * 2.6;
            self.chip(pos + up * 0.2, up, v, rng.gen_range(0.07..0.15), col);
        }
    }

    /// Dinner, landed: sauce, spaghetti in it, and basil on it.
    pub fn ragu(&mut self, pos: Vec3, up: Vec3, radius: f32, life: f32) {
        self.splat(pos, up, radius, life, TOMATO);
        let mut rng = rand::thread_rng();
        for i in 0..(2.0 + radius).min(6.0) as usize {
            let at = pos + round(up, &mut rng) * radius * rng.gen_range(0.05..0.50);
            let strand = Bit::new(Shape::Noodle, at, up, radius * rng.gen_range(0.26..0.40), life * rng.gen_range(0.80..0.96), PASTA);
            self.add(strand.spin(rng.gen_range(0.0..TAU), 0.0).after(0.03 + 0.02 * i as f32));
        }
        for _ in 0..2 {
            let at = pos + round(up, &mut rng) * radius * rng.gen_range(0.15..0.60);
            self.add(Bit::new(Shape::Leaf, at, up, radius * rng.gen_range(0.10..0.15), life * 0.9, BASIL).spin(rng.gen_range(0.0..TAU), 0.0).after(0.08));
        }
        for _ in 0..4 {
            let v = near(up * 1.2, 0.8, &mut rng) * radius * rng.gen_range(1.2..2.6);
            self.chip(pos + up * 0.3, up, v, rng.gen_range(0.07..0.12), PASTA);
        }
    }

    /// Feet, wheels and landings: `n` clouds of dust thrown out round `pos`, `push` m/s.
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
        let at = pos + up * (0.35 * radius.min(2.5));
        self.add(Bit::new(Shape::Burst { points: 13 }, at, up, radius * 0.92, 0.24, WHITE_HOT * 1.2).to(heat * 1.7).spin(rng.gen_range(0.0..6.3), 0.0));
        self.ring(pos, up, radius * 1.15, 0.30, 0.13, heat);
        let spoke = |i: usize, n: usize, rng: &mut rand::rngs::ThreadRng| {
            Quat::from_axis_angle(up, i as f32 / n as f32 * TAU + rng.gen_range(-0.4..0.4)) * sphere::tangent_frame(up).0
        };
        // the fire: fat, bright, gone. Yellow, and then the weapon's own colour (theirs is danger)
        for i in 0..7 {
            let out = spoke(i, 7, &mut rng);
            let v = (out + up * rng.gen_range(0.1..0.9)) * radius * rng.gen_range(1.4..2.8);
            let turn = rng.gen_range(0.0..TAU);
            self.add(
                Bit::new(Shape::Puff, at + out * radius * 0.16, up, radius * rng.gen_range(0.24..0.36), rng.gen_range(0.20..0.34), FIRE * 1.9)
                    .to(embers(heat, 1.7) * 1.15)
                    .vel(v)
                    .drag(5.6)
                    .spin(turn, 0.0),
            );
        }
        // ...and what it throws up: dust, low and outward, in a ring with its middle open. Smoke
        // over a crowd is a crowd you cannot see, and it is on its way to you.
        let n = (6.0 + radius).min(11.0) as usize;
        for i in 0..n {
            let out = spoke(i, n, &mut rng);
            let v = (out + up * rng.gen_range(0.0..0.20)) * radius * rng.gen_range(3.6..5.4);
            self.puff_out(pos + out * radius * 0.45, up, v, radius * rng.gen_range(0.09..0.16), rng.gen_range(0.32..0.55), rng.gen_range(0.05..0.11));
        }
        // (and one that goes straight up, for whoever stands on the far side of it)
        for h in [0.9, 1.7] {
            self.puff_out(at, up, up * radius * h * 2.6, radius * (0.21 - 0.05 * h), 0.5, 0.10);
        }
        self.add(Bit::new(Shape::Scorch, pos, up, radius * 0.62, rng.gen_range(3.5..5.5), self.soot).filler());
        for _ in 0..(3.0 + radius * 1.5).min(12.0) as usize {
            let v = near(up, 1.0, &mut rng) * rng.gen_range(9.0..18.0);
            self.add(Bit::new(Shape::Spark, pos, up, 0.15, rng.gen_range(0.25..0.5), WHITE_HOT).to(heat).vel(v).drag(2.6).falls(14.0).filler());
        }
        for _ in 0..(2.0 + radius).min(7.0) as usize {
            let v = near(up * 1.2, 0.9, &mut rng) * rng.gen_range(6.0..12.0);
            self.chip(pos, up, v, rng.gen_range(0.08..0.18), self.dust * 0.8);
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
        Green | Purple | Cyan => {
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

/// How much light covers what is behind it: 0 only adds (and vanishes over a pale plain), 1 is
/// paint.
const COVER: f32 = 0.55;

#[derive(Default)]
struct Sheet {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
    /// Drawn premultiplied, `COVER` of the way from light to paint.
    light: bool,
    /// How much thinner than asked for everything goes on (`Bit::thin`).
    thin: f32,
}

impl Sheet {
    /// One speck at the centre of the world: an empty vertex buffer is not a legal mesh. A sheet
    /// with nothing on it is drawn all the same, from the first frame of the title on: its
    /// shaders are made then, and not while the first spark of the game is a hole in the picture.
    fn speck() -> Self {
        let mut s = Self::default();
        let v = s.vert(Vec3::ZERO, Vec3::Y, Vec3::ZERO, 0.0);
        s.tri(v, v, v);
        s
    }
    fn of_light() -> Self {
        Self { light: true, ..default() }
    }
    fn vert(&mut self, p: Vec3, n: Vec3, c: Vec3, a: f32) -> u32 {
        self.pos.push(p.to_array());
        self.nrm.push(n.to_array());
        let a = if self.light { a * (1.0 - self.thin) } else { a };
        self.col.push(if self.light { [c.x * a, c.y * a, c.z * a, a * COVER] } else { [c.x, c.y, c.z, a] });
        self.pos.len() as u32 - 1
    }
    /// Nothing but light: it adds to what is there and hides none of it.
    fn shine(&mut self, p: Vec3, n: Vec3, c: Vec3, a: f32) -> u32 {
        self.pos.push(p.to_array());
        self.nrm.push(n.to_array());
        self.col.push([c.x * a, c.y * a, c.z * a, 0.0]);
        self.pos.len() as u32 - 1
    }
    /// Light laid on like paint: at full strength nothing shows through it.
    fn solid(&mut self, p: Vec3, n: Vec3, c: Vec3, a: f32) -> u32 {
        let a = a * (1.0 - self.thin);
        self.pos.push(p.to_array());
        self.nrm.push(n.to_array());
        self.col.push([c.x * a, c.y * a, c.z * a, a]);
        self.pos.len() as u32 - 1
    }
    /// Lay all of `s` over what is here.
    fn over(&mut self, s: Sheet) {
        let first = self.pos.len() as u32;
        self.pos.extend(s.pos);
        self.nrm.extend(s.nrm);
        self.col.extend(s.col);
        self.idx.extend(s.idx.into_iter().map(|i| i + first));
    }
    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend([a, b, c]);
    }
    /// Join rows of `w` vertices, `n` steps long, starting at `first`.
    fn strip(&mut self, first: u32, w: u32, n: u32) {
        for i in 0..n {
            for j in 0..w - 1 {
                let a = first + i * w + j;
                self.idx.extend([a, a + w, a + 1, a + 1, a + w, a + w + 1]);
            }
        }
    }
    fn write(self, mesh: &mut Mesh) {
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col);
        mesh.insert_indices(Indices::U32(self.idx));
    }
}

/// Cheap repeatable randomness for a bit's own shape: 0..1 from its seed and an index.
pub(crate) fn hash(seed: u32, i: u32) -> f32 {
    let mut x = seed ^ i.wrapping_mul(0x9E37_79B9);
    x = (x ^ (x >> 15)).wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35);
    ((x ^ (x >> 16)) & 0xFFFF) as f32 / 65535.0
}

struct Eye {
    pos: Vec3,
    right: Vec3,
    up: Vec3,
    back: Vec3,
    /// Where on the picture the sunlight comes from.
    lamp: Vec2,
    sun: Option<crate::daynight::Sun>,
    calm: bool,
}

impl Eye {
    fn of(cam: &Transform, sun: Option<crate::daynight::Sun>, calm: bool) -> Self {
        let (right, up) = (Vec3::from(cam.right()), Vec3::from(cam.up()));
        let lamp = sun.map_or(Vec2::ZERO, |s| Vec2::new(s.toward.dot(right), s.toward.dot(up)));
        Self { pos: cam.translation, right, up, back: cam.back().into(), lamp: (lamp + Vec2::new(-0.25, 0.35)).normalize_or(Vec2::Y), sun, calm }
    }
    /// How bright a flat cloud is over the ground at `up`.
    fn day(&self, up: Vec3) -> f32 {
        const NIGHT: f32 = 0.40;
        self.sun.map_or(1.0, |s| NIGHT + (1.0 - NIGHT) * s.daylight(up))
    }
}

/// A cartoon cloud, flat to the camera: the outline of a heap of balls, a lit shape laid over a
/// shaded one. Its normals are zero, which tells the ink pass to draw round it softly, in a
/// darker shade of its own colour (`toon_outline.wgsl`).
fn cloud(sheet: &mut Sheet, eye: &Eye, at: Vec3, s: f32, seed: u32, turn: f32, col: Vec3) {
    const N: usize = 26;
    let lumps = 5 + (seed % 2) as usize;
    // each ball: which way, how far out, how big. The ones underneath are smaller: it sits
    let ball = |i: usize| {
        let a = turn + (i as f32 + 0.55 * hash(seed, i as u32)) / lumps as f32 * TAU;
        let under = (-a.sin()).max(0.0);
        (a, 0.50 + 0.12 * hash(seed, i as u32 + 9), (0.36 + 0.17 * hash(seed, i as u32 + 20)) * (1.0 - 0.30 * under))
    };
    let mut balls = [(0.0, 0.0, 0.0); 6];
    for (i, b) in balls.iter_mut().enumerate().take(lumps) {
        *b = ball(i);
    }
    let mut edge = [Vec2::ZERO; N];
    for (i, e) in edge.iter_mut().enumerate() {
        let a = i as f32 / N as f32 * TAU;
        let mut r = 0.60f32;
        for (at, far, big) in &balls[..lumps] {
            let (sin, cos) = (a - at).sin_cos();
            let under = big * big - far * far * sin * sin;
            if under > 0.0 && cos > 0.0 {
                r = r.max(far * cos + under.sqrt());
            }
        }
        let (y, x) = a.sin_cos();
        *e = Vec2::new(x * r * 1.06, if y < 0.0 { y * r * 0.86 } else { y * r });
    }
    let lift = eye.lamp * 0.15;
    for (k, shift, tone, near) in [(1.0, Vec2::ZERO, col * Vec3::new(0.62, 0.64, 0.76), 0.0), (0.78, lift, col, 0.05)] {
        let mid = at + (eye.right * shift.x + eye.up * shift.y + eye.back * near) * s;
        let c = sheet.vert(mid, Vec3::ZERO, tone, 1.0);
        for e in &edge {
            sheet.vert(mid + (eye.right * e.x + eye.up * e.y) * k * s, Vec3::ZERO, tone, 1.0);
        }
        for i in 0..N as u32 {
            sheet.tri(c, c + 1 + i, c + 1 + (i + 1) % N as u32);
        }
    }
}

/// The lie of the land under `b`, from five soundings (a few dozen of these may be down at once):
/// where the ground is `x` and `y` of its size from the middle of it.
fn lie(b: &Bit, planet: Option<&CurrentPlanet>) -> impl Fn(f32, f32) -> Vec3 {
    let (up, core, size) = (b.pos.normalize_or(b.up), b.pos.length(), b.size);
    let (tx, bx) = sphere::tangent_frame(up);
    let high = |o: Vec3| lay(planet, (up * core + o * size).normalize_or(up), core).length();
    let (mid, e, w, n, f) = (high(Vec3::ZERO), high(tx), high(-tx), high(bx), high(-bx));
    move |x: f32, y: f32| {
        let (gx, gy) = (if x > 0.0 { e } else { w } - mid, if y > 0.0 { n } else { f } - mid);
        let on = (up * core + (tx * x + bx * y) * size).normalize_or(up);
        on * (mid + gx * x.abs() + gy * y.abs())
    }
}

/// The height to lay something on the ground at `d`: on the hills where there is a world, else on
/// the sphere through `core`.
fn lay(planet: Option<&CurrentPlanet>, d: Vec3, core: f32) -> Vec3 {
    d * planet.map_or(core, |p| p.surface(d))
}

/// A growing ring, or `sweep` radians of one, in two flat coats: a hard line, and the torn edge
/// of the paint it drags after it. It ends by getting thin, not by getting faint.
#[allow(clippy::too_many_arguments)]
fn hoop(b: &Bit, t: f32, width: f32, from: Vec3, sweep: f32, planet: Option<&CurrentPlanet>, col: Vec3, glow: &mut Sheet) {
    let whole = sweep.abs() >= TAU - 1e-3;
    let r = b.size * (1.0 - (1.0 - t).powi(3));
    let w = b.size * width * (1.0 - t).powf(0.8);
    let core = b.pos.length();
    let n = ((12.0 + b.size * 6.0).min(56.0) * sweep.abs() / TAU).max(8.0) as u32;
    let rows: Vec<[Vec3; 3]> = (0..=n)
        .map(|i| {
            let f = i as f32 / n as f32;
            let out = Quat::from_axis_angle(b.up, sweep * f) * from;
            // on the hills, not on a flat plate stuck through them
            let on = lay(planet, (b.pos + out * r.max(0.0)).normalize_or(b.up), core).length() + 0.10;
            // part of a ring comes to a point at both ends
            let fat = w * if whole { 1.0 } else { (PI * f).sin().max(0.0).sqrt() };
            let torn = 1.2 + 1.7 * hash(b.seed, i % n);
            [r + 0.5 * fat, r - 0.5 * fat, r - torn * fat].map(|far| (b.pos + out * far.max(0.0)).normalize_or(b.up) * on)
        })
        .collect();
    let whole_coat = 1.0 - ((t - 0.75) / 0.25).max(0.0).powi(2);
    for (outer, inner, alpha) in [(1, 2, 0.34), (0, 1, 0.96)] {
        let first = glow.pos.len() as u32;
        for row in &rows {
            glow.vert(row[outer], FLAT, col, alpha * whole_coat);
            glow.vert(row[inner], FLAT, col, alpha * whole_coat);
        }
        glow.strip(first, 2, n);
    }
}

fn draw(b: &Bit, eye: &Eye, dim: f32, planet: Option<&CurrentPlanet>, solid: &mut Sheet, sticker: &mut Sheet, glow: &mut Sheet) {
    let t = (b.age / b.life).clamp(0.0, 1.0);
    let col = b.from.lerp(b.to, t);
    let face = |a: f32, r: f32| (eye.right * a.cos() + eye.up * a.sin()) * r;
    match b.shape {
        Shape::Puff => {
            // swells in the first fifth, then slowly goes: the size does the fading
            let k = (t * 5.0).min(1.0);
            let s = b.size.min(b.pos.distance(eye.pos) * CLOUD_SHARE) * (0.55 + 0.45 * k * (2.0 - k)) * (1.0 - ((t - 0.38) / 0.62).max(0.0).powf(1.6));
            if s > 0.015 {
                // (it sits on what it was kicked up from, not halfway into it)
                cloud(sticker, eye, b.pos + b.up * s * 0.45, s, b.seed, b.turn, col * eye.day(b.up));
            }
        }
        Shape::Lick => {
            let up = (t * 4.5).min(1.0);
            let s = b.size.min(b.pos.distance(eye.pos) * LICK_SHARE) * up * (2.0 - up);
            let burnt = ((t - 0.5) / 0.5).max(0.0).powi(2);
            if s * (1.0 - burnt) < 0.02 {
                return;
            }
            const N: u32 = 8;
            // (it stands on the ground, and leans back a little so as to be seen from above)
            let tall = (b.up + eye.up * 0.5).normalize_or(b.up);
            let side = tall.cross(eye.pos - b.pos).normalize_or(eye.right);
            for (high, wide, tone, near) in [(1.0, 0.27, b.to, 0.0), (0.60, 0.15, b.from, 0.04)] {
                let first = sticker.pos.len() as u32;
                for i in 0..=N {
                    let f = i as f32 / N as f32;
                    let h = (burnt + (1.0 - burnt) * f) * high;
                    let sway = ((b.age * 14.0 + hash(b.seed, 3) * TAU - h * 2.8).sin() * 0.15 + b.turn * h) * h;
                    // a belly low down, and a long point
                    let w = wide * (1.0 - burnt) * (PI * f.powf(0.55)).sin().max(0.0).powf(1.0 + 0.7 * f);
                    let at = b.pos + tall * (h - 0.06) * s + eye.back * near;
                    for w in [w, -w] {
                        sticker.vert(at + side * (sway + w) * s, Vec3::ZERO, tone, 1.0);
                    }
                }
                sticker.strip(first, 2, N);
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
            let n = points.max(4) as u32;
            let b = &Bit { size: b.size.min(b.pos.distance(eye.pos) * STAR_SHARE), ..*b };
            let toward = b.pos + eye.back * 0.35 * b.size.min(1.2);
            let long = |i: u32| 0.78 + 0.44 * hash(b.seed, i + 40);
            let angle = |i: f32| b.turn + i / n as f32 * TAU;
            const WHOLE: f32 = 0.42;
            if t < WHOLE {
                // whole: white for its first instant, then a white star on one of the blow's colour
                let snap = (t / WHOLE * 2.2).min(1.0);
                let s = b.size * (0.70 + 0.30 * snap * (2.0 - snap));
                let back = if t < 0.10 { b.from } else { b.to };
                for (k, c, lift) in [(1.0, back, 0.0), (0.62, b.from, 0.03)] {
                    let mid = toward + eye.back * lift;
                    let c0 = sticker.vert(mid, eye.back, c * dim, 1.0);
                    for i in 0..n {
                        let wob = 0.35 * (hash(b.seed, i) - 0.5);
                        sticker.vert(mid + face(angle(i as f32 + wob), s * k * long(i)), eye.back, c * dim, 1.0);
                        sticker.vert(mid + face(angle(i as f32 + 0.5), s * k * (0.44 + 0.08 * hash(b.seed, i + 80))), eye.back, c * dim, 1.0);
                    }
                    for i in 0..n * 2 {
                        sticker.tri(c0, c0 + 1 + i, c0 + 1 + (i + 1) % (n * 2));
                    }
                }
            } else {
                // then its points let go and fly out, each a dash getting thinner
                let q = (t - WHOLE) / (1.0 - WHOLE);
                let slim = (1.0 - q) * (1.0 - q);
                for i in 0..n {
                    let a = angle(i as f32 + 0.35 * (hash(b.seed, i) - 0.5));
                    let (r0, r1) = (b.size * (0.50 + 0.62 * q), b.size * long(i) * (1.02 + 0.34 * q));
                    let w = b.size * 0.15 * slim;
                    if r1 - r0 < 0.02 || w < 0.008 {
                        continue;
                    }
                    let (out, side) = (face(a, 1.0), face(a + PI * 0.5, 1.0));
                    let mid = r0 + (r1 - r0) * 0.34;
                    let v = [out * r0, out * mid + side * w, out * r1, out * mid - side * w].map(|p| sticker.vert(toward + p, eye.back, col * dim, 1.0));
                    sticker.tri(v[0], v[1], v[2]);
                    sticker.tri(v[0], v[2], v[3]);
                }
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
            let (tx, _) = sphere::tangent_frame(b.up);
            hoop(b, t, width, tx, TAU, planet, col * dim, glow);
        }
        Shape::Arc { from, sweep, width } => hoop(b, t, width, from, sweep, planet, col * dim, glow),
        Shape::Scorch => {
            let a = (t * 16.0).min(1.0) * (1.0 - ((t - 0.4) / 0.6).max(0.0)).powi(2);
            let land = lie(b, planet);
            const TONGUES: u32 = 26;
            // long tongues and short ones, the way a blast licks the ground
            for (k, coat) in [(1.0, 0.16), (0.60, 0.22)] {
                let c = glow.solid(land(0.0, 0.0), FLAT, b.from, a * coat);
                for i in 0..TONGUES {
                    let (y, x) = (b.turn + (i as f32 + 0.6 * hash(b.seed, i + 30)) / TONGUES as f32 * TAU).sin_cos();
                    let r = k * if i % 2 == 0 { 0.80 + 0.36 * hash(b.seed, i) } else { 0.62 + 0.14 * hash(b.seed, i) };
                    glow.solid(land(x * r, y * r), FLAT, b.from, a * coat);
                }
                for i in 0..TONGUES {
                    glow.tri(c, c + 1 + i, c + 1 + (i + 1) % TONGUES);
                }
            }
        }
        Shape::Blot => {
            // it lands, spreads, and soaks away
            let s = b.size * (1.0 - (1.0 - (t * 9.0).min(1.0)).powi(3)) * (1.0 - ((t - 0.55) / 0.45).max(0.0).powi(2));
            if s < 0.03 {
                return;
            }
            let up = b.pos.normalize_or(b.up);
            let land = lie(b, planet);
            let day = eye.day(b.up);
            const FINGERS: f32 = 7.0;
            // (a drop is round, and needs few corners to be)
            let edge = (12.0 + b.size * 18.0).min(70.0) as u32;
            let long = ((b.size - 0.5) / 1.2).clamp(0.0, 1.0);
            for (k, tone, lift, off) in [(1.0, col * 0.55, 0.05, 0.0), (0.84, col, 0.08, 0.05), (0.26, col.lerp(CREAM, 0.35) * 1.2, 0.10, 0.34)] {
                let q = s / b.size;
                let at = |a: f32, r: f32| {
                    let (y, x) = a.sin_cos();
                    let o = Vec2::new(-0.7, 0.7) * off * q;
                    land(x * r * k * q + o.x, y * r * k * q + o.y) + up * lift
                };
                let c = sticker.vert(at(0.0, 0.0), up, tone * day, 1.0);
                for i in 0..edge {
                    let a = i as f32 / edge as f32 * TAU;
                    // (wet: it runs out in round fingers, some longer than others, and has no corners)
                    let way = i as f32 / edge as f32 * FINGERS;
                    let finger = long * (way.fract() * PI).sin().powf(1.3) * (0.08 + 0.26 * hash(b.seed, way as u32 + 5));
                    let lobe = 0.76 + 0.09 * (a * 2.0 + hash(b.seed, 1) * TAU).sin() + 0.07 * (a * 3.0 + hash(b.seed, 2) * TAU).sin() + finger;
                    sticker.vert(at(a, lobe), up, tone * day, 1.0);
                }
                for i in 0..edge {
                    sticker.tri(c, c + 1 + i, c + 1 + (i + 1) % edge);
                }
            }
        }
        Shape::Spike { lean } => {
            let k = (t * 9.0).min(1.0);
            let s = b.size * k * (1.0 + 0.45 * (PI * k).sin()) * (1.0 - ((t - 0.72) / 0.28).max(0.0).powi(2));
            if s < 0.02 {
                return;
            }
            let axis = (b.up + lean).normalize_or(b.up);
            let u = axis.any_orthonormal_vector();
            let v = axis.cross(u);
            let (foot, tip) = (b.pos - axis * s * 0.12, b.pos + axis * s);
            let on = |i: u32, h: f32, r: f32| {
                let (sin, cos) = (b.turn + (i % 5) as f32 / 5.0 * TAU).sin_cos();
                foot.lerp(tip, h) + (u * cos + v * sin) * s * r * (0.8 + 0.4 * hash(b.seed, i % 5))
            };
            let (deep, pale) = (col, col.lerp(Vec3::ONE, 0.65));
            for i in 0..5 {
                let (a0, a1, b0, b1) = (on(i, 0.0, 0.15), on(i + 1, 0.0, 0.15), on(i, 0.58, 0.21), on(i + 1, 0.58, 0.21));
                for (p, c) in [([a0, a1, b1], [deep, deep, deep]), ([a0, b1, b0], [deep, deep, deep]), ([b0, b1, tip], [pale, pale, pale])] {
                    let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(axis);
                    let q = [0, 1, 2].map(|j: usize| solid.vert(p[j], n, c[j], 1.0));
                    solid.tri(q[0], q[1], q[2]);
                }
            }
        }
        Shape::Zap { to } => {
            let len = to.length();
            if len < 0.05 {
                return;
            }
            let way = to / len;
            let n = ((len / 0.50) as u32).clamp(3, 16);
            // a new bolt every twentieth of a second
            // (photosensitivity: one bolt, that swells and goes)
            let flick = if eye.calm { b.seed } else { b.seed.wrapping_add((b.age * 22.0) as u32 * 7919) };
            let u = way.cross(eye.back).normalize_or(eye.up);
            let w = b.size * if eye.calm { 0.7 * (PI * t).sin() } else { (1.0 - t).max(0.15) };
            let kink = |i: u32| {
                let f = i as f32 / n as f32;
                let slack = (PI * f).sin();
                let kick = (hash(flick, i) - 0.5) * 2.0 * slack * (0.16 * len).min(0.55);
                let lift = (hash(flick, i + 64) - 0.5) * slack * (0.12 * len).min(0.4);
                b.pos + to * f + u * kick + b.up * lift
            };
            // a sheath of its colour, a white-hot wire inside it, and a side branch that goes nowhere
            for (k, c, a) in [(2.6, b.to, 0.55), (0.8, b.from, 1.0)] {
                let first = glow.pos.len() as u32;
                for i in 0..=n {
                    let half = u * w * k * if i == 0 || i == n { 0.25 } else { 0.6 + 0.8 * hash(flick, i + 128) };
                    let p = kink(i);
                    glow.vert(p + half, eye.back, c * dim, a);
                    glow.vert(p - half, eye.back, c * dim, a);
                }
                glow.strip(first, 2, n);
            }
            let i = 1 + flick % (n - 1).max(1);
            let (root, off) = (kink(i), (u * (hash(flick, 200) - 0.5) + b.up * (0.3 + 0.4 * hash(flick, 201)) + way * 0.4) * (0.30 * len).min(1.1));
            let bend = root + off * 0.5 + way * 0.12 * (hash(flick, 202) - 0.5);
            let first = glow.pos.len() as u32;
            for (p, k) in [(root, 1.0), (bend, 0.6), (root + off, 0.0)] {
                glow.vert(p + u * w * k, eye.back, b.from * dim, 0.8);
                glow.vert(p - u * w * k, eye.back, b.from * dim, 0.8);
            }
            glow.strip(first, 2, 2);
        }
        Shape::Bolt { to } => {
            let len = to.length();
            if len < 0.05 {
                return;
            }
            // (nearer the lens than the bodies it joins, and on the same spot of the picture: it
            // goes from the middle of one to the middle of the next, and would be inside them)
            let near = |p: Vec3| p + (eye.pos - p).normalize_or(eye.back) * (0.14 * p.distance(eye.pos)).min(1.6);
            // another one every fifteenth of a second (photosensitivity: one, that swells and goes)
            let flick = if eye.calm { b.seed } else { b.seed.wrapping_add((b.age * 15.0) as u32 * 7919) };
            let w = b.size * if eye.calm { 0.7 * (PI * t).sin() } else { (1.0 + 0.5 * (1.0 - t * 6.0).max(0.0)) * (1.0 - ((t - 0.5) / 0.5).max(0.0).powi(2)) };
            if w < 0.004 {
                return;
            }
            let n = ((len / 0.80).round() as u32).clamp(3, 9);
            let (way, mid) = (to / len, b.pos + to * 0.5);
            let u = way.cross(mid - eye.pos).normalize_or(eye.right);
            let side = |i: u32| if (i + flick) % 2 == 0 { 1.0 } else { -1.0 };
            let elbow = |i: u32| {
                let f = i as f32 / n as f32;
                let bent = if i == 0 || i == n { 0.0 } else { 1.0 };
                let along = f + bent * (hash(flick, i + 40) - 0.5) * 0.55 / n as f32;
                let kick = bent * side(i) * (0.55 + 0.75 * hash(flick, i)) * (0.12 * len).clamp(0.14, 0.42);
                near(b.pos + to * along + b.up * (PI * f).sin() * (0.15 * len).min(0.8) + u * kick)
            };
            let main: Vec<Vec3> = (0..=n).map(elbow).collect();
            // a side branch that goes nowhere
            let fork = 1 + flick % (n - 1).max(1);
            let root = main[fork as usize];
            let off = (u * side(fork) + way * 0.7 + b.up * 0.3) * (0.20 * len).min(0.9);
            let branch = [root, root + off * 0.55 - way * 0.10, root + off];
            // from the back: light on the air, a line of ink, its colour, and the wire
            // (and a pale weapon's lightning is still blue: what is left of its colour, and more of it)
            let grey = b.to.element_sum() / 3.0;
            let vivid = (Vec3::splat(grey) + (b.to - grey) * 2.6).max(Vec3::splat(0.02)) * 1.25;
            let (ink, wire) = (vivid * 0.05 + Vec3::new(0.004, 0.006, 0.05), WHITE_HOT * 1.3);
            for (coat, (fat, more, c)) in [(6.0, 0.0, vivid), (1.60, 0.022, ink), (1.36, 0.0, vivid), (0.60, 0.0, wire)].into_iter().enumerate() {
                for (line, k) in [(&branch[..], 0.62), (&main[..], 1.0)] {
                    // (on a short hop there is no room for one)
                    if k < 1.0 && (coat == 0 || len < 2.4) {
                        continue;
                    }
                    let last = line.len() - 1;
                    let first = glow.pos.len() as u32;
                    for (i, p) in line.iter().enumerate() {
                        let edge = |a: Vec3, b: Vec3| (b - a).cross(*p - eye.pos).normalize_or(u);
                        let before = if i == 0 { edge(*p, line[1]) } else { edge(line[i - 1], *p) };
                        let after = if i == last { before } else { edge(*p, line[i + 1]) };
                        // (sharp elbows: the two edges meet where they would meet)
                        let out = (before + after).normalize_or(before);
                        let corner = 1.0 / out.dot(before).max(0.55);
                        let f = i as f32 / last as f32;
                        let taper = if i == last { 0.0 } else { (1.0 - 0.45 * f) * if i == 0 { 0.6 } else { 1.0 } };
                        // (close to the lens it keeps to its share of the picture)
                        let w = w.min(p.distance(eye.pos) * BOLT_SHARE);
                        let half = out * corner * (w * k * fat * taper + if i == last { more * 0.4 } else { more });
                        if coat == 0 {
                            glow.shine(*p + half, eye.back, Vec3::ZERO, 0.0);
                            glow.shine(*p, eye.back, c * dim, 0.24);
                            glow.shine(*p - half, eye.back, Vec3::ZERO, 0.0);
                        } else {
                            glow.solid(*p + half, eye.back, c * dim, 1.0);
                            glow.solid(*p - half, eye.back, c * dim, 1.0);
                        }
                    }
                    glow.strip(first, if coat == 0 { 3 } else { 2 }, last as u32);
                }
            }
        }
        Shape::Noodle => {
            let s = (t * 8.0).min(1.0) * (1.0 - ((t - 0.62) / 0.38).max(0.0).powi(2));
            if s < 0.05 {
                return;
            }
            const N: u32 = 28;
            let up = b.pos.normalize_or(b.up);
            let land = lie(b, planet);
            let day = eye.day(b.up);
            let (loops, wave) = (1.0 + 0.9 * hash(b.seed, 1), 1.0 + (3.0 * hash(b.seed, 2)).floor());
            let (sy, sx) = b.turn.sin_cos();
            let at = |f: f32| {
                let (y, x) = (b.turn + f * loops * TAU).sin_cos();
                let r = 0.46 + 0.24 * (f * wave * TAU + hash(b.seed, 3) * TAU).sin();
                (Vec2::new(x, y) * r + Vec2::new(sx, sy) * (f - 0.5) * 0.9) * s
            };
            for (half, tone, lift) in [(0.125, col * Vec3::new(0.42, 0.26, 0.16), 0.115), (0.078, col, 0.13)] {
                let first = sticker.pos.len() as u32;
                for i in 0..=N {
                    let f = i as f32 / N as f32;
                    let p = at(f);
                    let along = (at((f + 0.01).min(1.0)) - at((f - 0.01).max(0.0))).normalize_or(Vec2::X);
                    let fat = along.perp() * half / b.size.max(0.2) * s * (PI * f).sin().max(0.0).powf(0.25);
                    for e in [p + fat, p - fat] {
                        sticker.vert(land(e.x, e.y) + up * lift, up, tone * day, 1.0);
                    }
                }
                sticker.strip(first, 2, N);
            }
        }
        Shape::Leaf => {
            let s = (t * 10.0).min(1.0) * (1.0 - ((t - 0.7) / 0.3).max(0.0).powi(2));
            if s < 0.05 {
                return;
            }
            const N: u32 = 7;
            let up = b.pos.normalize_or(b.up);
            let land = lie(b, planet);
            let day = eye.day(b.up);
            let (sin, cos) = b.turn.sin_cos();
            // an almond, its edge, and the vein down the middle of it
            for (long, wide, tone, lift) in [(1.0, 0.56, col * 0.45, 0.14), (0.84, 0.42, col, 0.155), (0.70, 0.05, col.lerp(CREAM, 0.45), 0.17)] {
                let first = sticker.pos.len() as u32;
                for i in 0..=N {
                    let f = i as f32 / N as f32;
                    let (x, y) = ((f * 2.0 - 1.0) * long * s, (PI * f).sin().max(0.0).powf(0.8) * wide * s);
                    for y in [y, -y] {
                        sticker.vert(land(x * cos - y * sin, x * sin + y * cos) + up * lift, up, tone * day, 1.0);
                    }
                }
                sticker.strip(first, 2, N);
            }
        }
        Shape::Swoosh { from, sweep, inner } => {
            // the head outruns the tail: a comma of light the length of the swing
            let head = 1.0 - (1.0 - (t * 1.7).min(1.0)).powi(3);
            let tail = ((t - 0.20) / 0.80).clamp(0.0, 1.0).powf(1.25);
            if head - tail < 0.01 {
                return;
            }
            let n = ((sweep.abs() / 0.12) as u32).clamp(8, 54);
            let core = b.pos.length();
            let at = |f: f32, r: f32| {
                let out = Quat::from_axis_angle(b.up, sweep * (tail + (head - tail) * f)) * from;
                (b.pos + out * b.size * r).normalize_or(b.up) * core
            };
            // cel-painted, in three flat bands: a white edge, the weapon's colour, and its ghost.
            // Each is a comma by itself, sharp at both ends.
            let fat = |f: f32| f.powf(0.75) * (1.0 - ((f - 0.90) / 0.10).max(0.0).powi(2));
            let wide = 1.0 - inner;
            let gone = 1.0 - ((t - 0.55) / 0.45).max(0.0).powi(2);
            for (out, r#in, from_f, tone, alpha) in [
                (0.0, 0.20 * (1.0 - 0.6 * t), 0.12, b.from, 1.0),
                (0.0, 0.62, 0.0, b.to, 0.86),
                (0.62, 1.0, 0.25, b.to, 0.34),
            ]
            .into_iter()
            .rev()
            {
                let first = glow.pos.len() as u32;
                for i in 0..=n {
                    let g = i as f32 / n as f32;
                    let f = from_f + (1.0 - from_f) * g;
                    let w = wide * fat(f) * if from_f > 0.0 { (g * 3.0).min(1.0) } else { 1.0 };
                    let a = alpha * gone * (f * 2.6).min(1.0);
                    glow.solid(at(f, 1.0 - w * out), b.up, tone * dim, a);
                    glow.solid(at(f, 1.0 - w * r#in), b.up, tone * dim, a);
                }
                glow.strip(first, 2, n);
            }
            // two hairlines inside it: the speed
            for (r, from_f, to_f) in [(inner + wide * 0.30, 0.10, 0.86), (inner + wide * 0.08, 0.34, 0.97)] {
                let first = glow.pos.len() as u32;
                let m = n / 2;
                for i in 0..=m {
                    let g = i as f32 / m as f32;
                    let f = from_f + (to_f - from_f) * g;
                    let w = 0.012 * (PI * g).sin();
                    for s in [1.0, -1.0] {
                        glow.solid(at(f, r + w * s), b.up, b.from * dim, 0.9 * gone);
                    }
                }
                glow.strip(first, 2, m);
            }
        }
    }
}

fn draw_stroke(k: &Stroke, pts: &[Vec3], eye: &Eye, dim: f32, wave: Option<f32>, sticker: &mut Sheet, glow: &mut Sheet) {
    let n = pts.len();
    let side = |i: usize| {
        let along = pts[(i + 1).min(n - 1)] - pts[i.saturating_sub(1)];
        along.cross(pts[i] - eye.pos).normalize_or(eye.right) * k.width * 0.5
    };
    // near the lens a laser keeps to its share of the picture, and a mighty one to a bigger one
    let most = LASER_SHARE * (k.width * 0.5).sqrt().clamp(1.0, MIGHTY);
    let share = |i: usize| {
        let s = side(i);
        s * (pts[i].distance(eye.pos) * most / s.length().max(1e-5)).min(1.0)
    };
    match k.stuff {
        Stuff::Ribbon => {
            // it ends because it comes to a point, not because it fades: paint does not fade
            let first = glow.pos.len() as u32;
            for (i, p) in pts.iter().enumerate() {
                let f = i as f32 / (n - 1) as f32;
                let s = side(i) * (1.0 - f).powf(0.8);
                let (edge, heart) = (k.col * dim, k.col.lerp(WHITE_HOT, 0.55) * dim);
                let core = 0.46 * (1.0 - f * 1.6).max(0.0);
                for (x, c) in [(1.0, edge), (core, edge), (core, heart), (-core, heart), (-core, edge), (-1.0, edge)] {
                    glow.vert(*p + s * x, eye.back, c, k.alpha * (1.0 - 0.5 * f * f));
                }
            }
            glow.strip(first, 6, n as u32 - 1);
        }
        Stuff::Beam => {
            // three flat bands with hard edges inside a line of its own ink, and a round end; from
            // the wire outward it cools the way embers do (a yellow that is only made darker is mud)
            let (ink, sheath, hot) = (embers(k.col, 4.0) * 0.32, embers(k.col, 1.9) * 1.25, k.col.lerp(WHITE_HOT, 0.40));
            let half = [(1.0, ink), (0.87, ink), (0.87, sheath), (0.62, sheath), (0.62, hot), (0.40, hot), (0.40, WHITE_HOT)];
            let first = glow.pos.len() as u32;
            let row = |p: Vec3, s: Vec3, glow: &mut Sheet| {
                for (x, c) in half.iter().copied().chain(half.iter().rev().map(|(x, c)| (-x, *c))) {
                    glow.solid(p + s * x, eye.back, c * dim, k.alpha);
                }
            };
            let mut gone = 0.0;
            for (i, p) in pts.iter().enumerate() {
                gone += if i > 0 { p.distance(pts[i - 1]) } else { 0.0 };
                // power goes down it in lumps
                row(*p, side(i) * wave.map_or(1.0, |t| 1.0 + 0.11 * (gone * 2.6 - t * 46.0).sin()), glow);
            }
            let (end, s) = (pts[n - 1], side(n - 1));
            let on = (end - pts[n - 2]).normalize_or_zero() * s.length();
            for j in 1..=5 {
                let (sin, cos) = (j as f32 / 5.0 * std::f32::consts::FRAC_PI_2).sin_cos();
                row(end + on * sin, s * cos, glow);
            }
            glow.strip(first, 14, n as u32 + 4);
        }
        Stuff::Laser => {
            // from outside in: a glow, the only soft thing in it, then its colour cooled the way
            // embers cool, then its colour, then the wire. Each with where it ends.
            let (ember, sheath, hot) = (embers(k.col, 1.5) * 0.62, embers(k.col, 1.9) * 1.25, embers(k.col, 0.85) * 2.1);
            const COATS: [f32; 4] = [1.0, 0.46, 0.33, 0.14];
            let half = [(COATS[0], Vec3::ZERO, true), (COATS[1], ember, true), (COATS[1], sheath, false), (COATS[2], sheath, false), (COATS[2], hot, false), (COATS[3], hot, false), (COATS[3], WHITE_HOT, false)];
            let first = glow.pos.len() as u32;
            // (`on` is how far past `p` the round end of the whole of it has got here)
            let row = |p: Vec3, s: Vec3, on: Vec3, glow: &mut Sheet| {
                for (x, c, soft) in half.iter().copied().chain(half.iter().rev().map(|(x, c, soft)| (-x, *c, *soft))) {
                    let at = p + s * x + on * x.abs();
                    if soft {
                        glow.shine(at, eye.back, c * dim, k.alpha);
                    } else {
                        glow.solid(at, eye.back, c * dim, k.alpha);
                    }
                }
            };
            let mut gone = 0.0;
            // power goes down it in lumps
            let wide = |i: usize, gone: f32| share(i) * wave.map_or(0.92, |t| 0.92 + 0.08 * (gone * 2.1 - t * 46.0).sin());
            const ROUND: u32 = 7;
            let cap = |i: usize, out: Vec3, s: Vec3, j: u32, glow: &mut Sheet| {
                let (sin, cos) = (j as f32 / ROUND as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
                row(pts[i], s * cos, out.normalize_or_zero() * s.length() * sin, glow);
            };
            let s = wide(0, 0.0);
            for j in (1..=ROUND).rev() {
                cap(0, pts[0] - pts[1], s, j, glow);
            }
            for (i, p) in pts.iter().enumerate() {
                gone += if i > 0 { p.distance(pts[i - 1]) } else { 0.0 };
                row(*p, wide(i, gone), Vec3::ZERO, glow);
            }
            let s = wide(n - 1, gone);
            for j in 1..=ROUND {
                cap(n - 1, pts[n - 1] - pts[n - 2], s, j, glow);
            }
            glow.strip(first, 14, n as u32 + 2 * ROUND - 1);
        }
        Stuff::Coil => {
            // only the half of a turn that is on your side of it: the other is behind the light
            let (col, turn) = (embers(k.col, 2.6) * 1.2 * dim, wave.unwrap_or(0.0) * 19.0);
            for strand in [0.0, PI] {
                let first = glow.pos.len() as u32;
                let mut gone = 0.0;
                for (i, p) in pts.iter().enumerate() {
                    gone += if i > 0 { p.distance(pts[i - 1]) } else { 0.0 };
                    let (s, f) = (share(i), i as f32 / (n - 1) as f32);
                    let (sin, cos) = (gone * COIL + strand - turn).sin_cos();
                    let along = (pts[(i + 1).min(n - 1)] - pts[i.saturating_sub(1)]).normalize_or(eye.up);
                    // a stroke of the brush: thin where it comes round, fat in the middle
                    let out = (along - s * 0.52 * COIL * sin).cross(eye.back).normalize_or(along) * s.length() * 0.15 * sin.max(0.0);
                    let a = k.alpha * (f * 9.0).min(1.0) * ((1.0 - f) * 9.0).min(1.0) * if sin > 0.0 { 1.0 } else { 0.0 };
                    glow.solid(*p + s * 0.52 * cos + out, eye.back, col, a);
                    glow.solid(*p + s * 0.52 * cos - out, eye.back, col, a);
                }
                glow.strip(first, 2, n as u32 - 1);
            }
        }
        Stuff::Wash => {
            let first = glow.pos.len() as u32;
            for (i, p) in pts.iter().enumerate() {
                let up = p.normalize_or(Vec3::Y);
                let along = pts[(i + 1).min(n - 1)] - pts[i.saturating_sub(1)];
                let s = along.cross(up).normalize_or(eye.right) * k.width * 0.5;
                // (it comes up at one end and goes at the other)
                let f = i as f32 / (n - 1) as f32;
                let a = k.alpha * (f * 5.0).min(1.0) * ((1.0 - f) * 5.0).min(1.0);
                for (x, a) in [(1.0, 0.0), (0.45, a * 0.6), (0.0, a), (-0.45, a * 0.6), (-1.0, 0.0)] {
                    glow.shine(*p + s * x, FLAT, k.col * dim, a);
                }
            }
            glow.strip(first, 5, n as u32 - 1);
        }
        Stuff::Cord => {
            let first = sticker.pos.len() as u32;
            for (i, p) in pts.iter().enumerate() {
                let s = side(i);
                sticker.vert(*p + s, eye.back, k.col, 1.0);
                sticker.vert(*p - s, eye.back, k.col, 1.0);
            }
            sticker.strip(first, 2, n as u32 - 1);
        }
    }
}

/// The same light, `cooler` times over: its strongest colour stays as strong and the others fall
/// away, so yellow goes by orange to red, and a pale blue to a deep one.
fn embers(col: Vec3, cooler: f32) -> Vec3 {
    let top = col.max_element().max(1e-4);
    (col / top).max(Vec3::ZERO).powf(cooler) * top
}

fn draw_band(b: &Band, planet: &CurrentPlanet, dim: f32, glow: &mut Sheet) {
    let up = b.dir.normalize_or(Vec3::Y);
    let (tx, bx) = sphere::tangent_frame(up);
    let n = if b.teeth > 0 { b.teeth * 2 } else { (16.0 + b.radius * 6.0).min(72.0) as u32 };
    let first = glow.pos.len() as u32;
    let r = b.radius;
    // the line, the paint just inside it (with a ragged edge if it is frost), and a wash over the rest
    let (line, paint, wash) = (b.alpha, b.alpha * 0.40, b.alpha * b.wash);
    let bright = b.col.lerp(WHITE_HOT, 0.35) * dim;
    let mid = up * (planet.surface(up) + 0.09);
    for i in 0..=n {
        let a = b.turn + i as f32 / n as f32 * TAU;
        let out = tx * a.cos() + bx * a.sin();
        let on = |rr: f32| {
            let d = sphere::offset_dir(up, out, rr.max(0.0), planet.radius);
            d * (planet.surface(d) + 0.09)
        };
        // no two teeth as long
        let reach = if b.teeth > 0 { b.inner * if i % 2 == 0 { 0.25 } else { 0.55 + 0.75 * hash(977, i % n) } } else { b.inner };
        let (rim, edge) = (on(r), on(r - reach));
        let thick = (on(r + b.line * 0.5) - rim, on(r - b.line * 0.5) - rim);
        for (p, c, alpha) in [(rim + thick.0, bright, line), (rim + thick.1, bright, line), (rim + thick.1, b.col * dim, paint), (edge, b.col * dim, paint), (edge, b.col * dim, wash), (edge.lerp(mid, 0.5) + up * 0.03, b.col * dim, wash), (mid, b.col * dim, wash)] {
            glow.vert(p, FLAT, c, alpha);
        }
    }
    glow.strip(first, 7, n);
}

fn draw_shaft(&(foot, height, width, col, alpha): &(Vec3, f32, f32, Vec3, f32), eye: &Eye, dim: f32, glow: &mut Sheet) {
    let up = foot.normalize_or(Vec3::Y);
    let side = up.cross(foot - eye.pos).normalize_or(eye.right) * width * 0.5;
    let first = glow.pos.len() as u32;
    for (f, a) in [(0.0, 1.0), (0.35, 0.62), (1.0, 0.0)] {
        let p = foot + up * height * f;
        for (x, k) in [(1.0, 0.0), (0.42, 0.55), (0.12, 1.0), (-0.12, 1.0), (-0.42, 0.55), (-1.0, 0.0)] {
            glow.vert(p + side * x, eye.back, col * dim, a * k * alpha);
        }
    }
    glow.strip(first, 6, 2);
}

const LAID_SHADER: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0009");

/// The shader that lays the glow over the picture, for `main.rs`.
pub struct BitsPlugin;

impl Plugin for BitsPlugin {
    fn build(&self, app: &mut App) {
        crate::toon::our_shader(app, &LAID_SHADER, "bits.wgsl", include_str!("bits.wgsl"));
        app.add_plugins(MaterialPlugin::<GlowMaterial>::default());
    }
}

/// Paint on the ground is flat strips from corner to corner, and a world's crust is not flat: a
/// ridge comes up through them, and a hole in a warning reads as a safe place to stand. More
/// corners would cost every machine a sounding each, every frame. So the strips do not have to
/// be right to a hand's breadth: whatever covers them is asked what it is, and if it is only the
/// ground, and hardly higher than they are, the paint is ON it (`bits.wgsl`).
#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Laid {
    /// x = `PAINT_RISES`.
    #[uniform(100)]
    pub rises: Vec4,
}

pub type GlowMaterial = ExtendedMaterial<StandardMaterial, Laid>;

impl MaterialExtension for Laid {
    fn fragment_shader() -> ShaderRef {
        LAID_SHADER.into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // (a camera that has not drawn who stands where first has nobody to ask)
        if key.mesh_key.contains(MeshPipelineKey::DEPTH_PREPASS | MeshPipelineKey::NORMAL_PREPASS) {
            if let Some(depth) = descriptor.depth_stencil.as_mut() {
                depth.depth_compare = CompareFunction::Always;
            }
        }
        Ok(())
    }
}

#[derive(Component, Clone, Copy, PartialEq)]
pub enum BitSheet {
    Solid,
    Sticker,
    Glow,
}

pub fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut glows: ResMut<Assets<GlowMaterial>>) {
    commands.insert_resource(Bits { dim: 1.0, danger: lin(crate::content::palettes::Palette::Standard.danger()), foe: lin(crate::content::palettes::Palette::Standard.danger_shot()), dust: CREAM * 0.7, ..default() });
    let blank = || {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        Sheet::speck().write(&mut m);
        m
    };
    let flat = |alpha_mode| StandardMaterial { base_color: Color::WHITE, unlit: true, alpha_mode, double_sided: true, cull_mode: None, ..default() };
    let mut hang = |sheet: BitSheet| {
        commands
            .spawn((
                sheet,
                Mesh3d(meshes.add(blank())),
                Transform::default(),
                Visibility::Visible,
                // its box is the whole sky; its shadow would be a flicker nobody asked for
                NoFrustumCulling,
                NotShadowCaster,
                NotShadowReceiver,
            ))
            .id()
    };
    let sheets = [BitSheet::Solid, BitSheet::Sticker, BitSheet::Glow].map(&mut hang);
    commands.entity(sheets[0]).insert(MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 1.0, reflectance: 0.0, ..default() })));
    commands.entity(sheets[1]).insert(MeshMaterial3d(materials.add(flat(AlphaMode::Opaque))));
    commands.entity(sheets[2]).insert(MeshMaterial3d(glows.add(GlowMaterial {
        base: StandardMaterial { depth_bias: 30.0, ..flat(AlphaMode::Premultiplied) },
        extension: Laid { rises: Vec4::new(PAINT_RISES, 0.0, 0.0, 0.0) },
    })));
}

/// The colour of this world's dust and where its light comes from.
pub fn weather(planet: Option<Res<CurrentPlanet>>, run: Option<Res<crate::run::RunState>>, mut bits: ResMut<Bits>) {
    bits.sun = run.map(|r| crate::daynight::Sun::of(&r));
    let Some(planet) = planet else { return };
    if planet.is_changed() {
        // far paler than the plain it comes off: it is the dust that has the sun in it
        let d = planet.kind.def();
        let plain = lin(d.ground).lerp(lin(d.ground_high), 0.5);
        bits.dust = plain.lerp(CREAM, 0.58) * 1.8;
        bits.soot = plain * 0.06;
    }
}

/// `Bits::lens` for somebody who looks from `eye`. (The ground is taken to stand as high as
/// `ground::over_the_horizon` takes it.)
fn lens(eye: Vec3, radius: f32) -> (Vec3, f32, f32) {
    (eye.normalize_or(Vec3::Y), crate::ground::seen_from(eye.length(), radius, 6.0), radius)
}

/// Everything flies on, on the game's own clock: a hitstop holds the sparks in the air too.
/// Whoever draws for one frame (`ribbon` and the rest) must do it after this.
pub fn step(
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    me: Query<Entity, With<crate::player::LocalPlayer>>,
    cam: Query<&Transform, With<PlayerRig>>,
    mut bits: ResMut<Bits>,
) {
    bits.fresh = (0, 0);
    bits.me = me.iter().next();
    bits.lens = cam.iter().next().zip(planet.as_ref()).map(|(c, p)| lens(c.translation, p.radius));
    let dt = time.delta_secs();
    bits.clock = time.elapsed_secs_wrapped();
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
    planet: Option<Res<CurrentPlanet>>,
    cam: Query<&Transform, (With<Camera3d>, With<PlayerRig>)>,
    sheets: Query<(&BitSheet, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: Local<[bool; 3]>,
) {
    let Ok(cam) = cam.single() else {
        bits.wipe();
        return;
    };
    let eye = Eye::of(cam, bits.sun, bits.calm);
    let planet = planet.as_deref();
    let (mut solid, mut sticker) = (Sheet::default(), Sheet::default());
    let dim = bits.dim;
    // it is all laid down from the ground up: burns, what lies there, then shafts, then what flies
    let mut glow = Sheet::of_light();
    for b in bits.list.iter().filter(|b| b.wait <= 0.0 && b.shape == Shape::Scorch) {
        glow.thin = b.thin;
        draw(b, &eye, dim, planet, &mut solid, &mut sticker, &mut glow);
    }
    glow.thin = 0.0;
    coats(&mut bits, planet, dim, &mut glow);
    for s in &bits.shafts {
        draw_shaft(s, &eye, dim, &mut glow);
    }
    for b in bits.list.iter().filter(|b| b.wait <= 0.0 && b.shape != Shape::Scorch) {
        glow.thin = b.thin;
        draw(b, &eye, dim, planet, &mut solid, &mut sticker, &mut glow);
    }
    glow.thin = 0.0;
    let wave = (!bits.calm).then_some(bits.clock);
    for k in &bits.strokes {
        draw_stroke(k, &bits.pts[k.first..k.first + k.n], &eye, dim, wave, &mut sticker, &mut glow);
    }
    for &(head, tail, width, col, alpha) in &bits.streaks {
        let way = head - tail;
        let side = way.cross(head - eye.pos).normalize_or(eye.right) * width * 0.5;
        let hot = col * dim;
        // (what goes past the lens is a breath of light, and not a plank across the picture)
        let near = |p: Vec3| {
            let k = ((p.distance(eye.pos) - 2.0) / 9.0).clamp(0.0, 1.0);
            alpha * k * k * (3.0 - 2.0 * k)
        };
        let mid = head - way * 0.30;
        let neck = head - way.clamp_length_max(width * 0.7) * 0.8;
        let end = glow.vert(tail, eye.back, hot * 0.8, near(tail) * 0.30);
        let (l, r) = (glow.vert(mid + side * 0.72, eye.back, hot, near(mid) * 0.75), glow.vert(mid - side * 0.72, eye.back, hot, near(mid) * 0.75));
        let (hl, hr) = (glow.vert(neck + side, eye.back, hot * 1.3, near(neck)), glow.vert(neck - side, eye.back, hot * 1.3, near(neck)));
        let tip = glow.vert(head, eye.back, hot * 1.3, near(head));
        glow.idx.extend([end, r, l, l, r, hr, l, hr, hl, hl, hr, tip]);
    }
    bits.wipe();
    for (kind, mesh) in &sheets {
        let mut s = match kind {
            BitSheet::Solid => std::mem::take(&mut solid),
            BitSheet::Sticker => std::mem::take(&mut sticker),
            BitSheet::Glow => std::mem::take(&mut glow),
        };
        let was = std::mem::replace(&mut drawn[*kind as usize], !s.idx.is_empty());
        if s.idx.is_empty() {
            if !was {
                continue; // blank already
            }
            s = Sheet::speck();
        }
        if let Some(m) = meshes.get_mut(&mesh.0) {
            s.write(m);
        }
    }
}

/// What lies on the ground, the lowest coat first: what is his, the fields of his weapons, and over
/// both of them the warnings. (The fields used to come last, and a red circle round somebody who
/// was cold enough had gone pale pink.)
fn coats(bits: &mut Bits, planet: Option<&CurrentPlanet>, dim: f32, glow: &mut Sheet) {
    glow.over(std::mem::take(&mut bits.bed));
    if let Some(planet) = planet {
        for b in &bits.bands {
            draw_band(b, planet, dim, glow);
        }
    }
    glow.over(std::mem::take(&mut bits.floor));
}

/// Nothing hangs in the air when the world under it is gone.
pub fn sweep(mut bits: ResMut<Bits>) {
    bits.clear();
}

/// (the points of a star fly off on their own once it has burst)
fn t_whole(shape: Shape, t: f32) -> bool {
    !matches!(shape, Shape::Burst { .. }) || t < 0.42
}

/// Rules-check: every shape draws whole triangles with finite corners at every age, bits die on
/// time, and a full sky turns filler away before it turns a kill away.
pub fn self_check() -> Result<(), String> {
    let up = Vec3::Y;
    let eye = Eye::of(&Transform::from_xyz(0.0, 70.0, 9.0), None, false);
    let whole = |s: &Sheet, what: &str| {
        if s.idx.len() % 3 != 0 || s.idx.iter().any(|i| *i as usize >= s.pos.len()) {
            return Err(format!("{what} draws a broken triangle"));
        }
        if s.pos.iter().flatten().chain(s.nrm.iter().flatten()).chain(s.col.iter().flatten()).any(|x| !x.is_finite()) {
            return Err(format!("{what} has a corner at infinity"));
        }
        Ok(s.idx.len())
    };
    for shape in [
        Shape::Puff,
        Shape::Lick,
        Shape::Chip,
        Shape::Spark,
        Shape::Star,
        Shape::Burst { points: 8 },
        Shape::Glint,
        Shape::Ring { width: 0.15 },
        Shape::Arc { from: Vec3::X, sweep: 1.4, width: 0.12 },
        Shape::Blot,
        Shape::Scorch,
        Shape::Spike { lean: Vec3::X * 0.3 },
        Shape::Zap { to: Vec3::new(4.0, 0.5, 1.0) },
        Shape::Bolt { to: Vec3::new(4.0, 0.5, 1.0) },
        Shape::Bolt { to: Vec3::Y * 0.2 },
        Shape::Noodle,
        Shape::Leaf,
        Shape::Swoosh { from: Vec3::X, sweep: 2.4, inner: 0.5 },
    ] {
        let mut drawn = 0;
        for i in 0..=20 {
            let mut b = Bit::new(shape, Vec3::Y * 65.0, up, 0.8, 1.0, CREAM).vel(Vec3::new(3.0, 5.0, 1.0));
            b.age = i as f32 / 20.0;
            let (mut a, mut c, mut g) = (Sheet::default(), Sheet::default(), Sheet::of_light());
            draw(&b, &eye, 1.0, None, &mut a, &mut c, &mut g);
            for s in [&a, &c, &g] {
                drawn += whole(s, &format!("{shape:?} at age {:.2}", b.age))?;
            }
        }
        if drawn == 0 {
            return Err(format!("{shape:?} never draws anything"));
        }
    }
    let mut bits = Bits { dim: 1.0, dust: CREAM, ..default() };
    // the strokes: straight, bent, and folded back on themselves
    let bent = (0..9).map(|i| Vec3::new((i as f32 * 0.9).sin(), 65.0, i as f32 * 0.5));
    bits.ribbon(bent.clone(), 0.4, GOLD, 1.0);
    bits.beam(bent.clone(), 0.9, GOLD, 1.0);
    bits.cord([Vec3::Y * 65.0, Vec3::new(1.0, 66.0, 0.0), Vec3::Y * 65.0], 0.05, CREAM);
    bits.laser(bent.clone(), 1.8, GOLD, 1.0);
    bits.coil(bent.clone(), 1.8, GOLD, 1.0);
    bits.wash(bent.clone(), 2.6, GOLD, 0.4);
    bits.ribbon([Vec3::Y * 65.0], 0.4, GOLD, 1.0);
    bits.ribbon([Vec3::NAN, Vec3::Y], 0.4, GOLD, 1.0);
    if bits.strokes.len() != 6 {
        return Err(format!("{} strokes kept of 6 good ones and 2 bad", bits.strokes.len()));
    }
    let (mut c, mut g) = (Sheet::default(), Sheet::of_light());
    for k in &bits.strokes {
        draw_stroke(k, &bits.pts[k.first..k.first + k.n], &eye, 1.0, Some(0.3), &mut c, &mut g);
    }
    let moon = CurrentPlanet::from_kind(crate::content::planets::PlanetKind::Moon);
    for teeth in [0, 26] {
        draw_band(&Band { dir: up, radius: 4.0, line: 0.15, inner: 1.0, col: CREAM, alpha: 1.0, wash: 0.2, teeth, turn: 0.3 }, &moon, 1.0, &mut g);
    }
    draw_shaft(&(Vec3::Y * 64.0, 9.0, 0.6, GOLD, 0.5), &eye, 1.0, &mut g);
    if whole(&c, "a cord")? == 0 || whole(&g, "the light")? == 0 {
        return Err("the strokes drew nothing".into());
    }
    bits.wipe();
    // a laser that goes by a hand's breadth from the lens is a line there too, not a wall
    let by = [-3.0, -1.0, 0.0, 1.0, 3.0].map(|x| eye.pos - eye.back * 0.6 + eye.right * x);
    bits.laser(by, 4.4, GOLD, 1.0);
    let mut g = Sheet::of_light();
    draw_stroke(&bits.strokes[0], &bits.pts, &eye, 1.0, None, &mut c, &mut g);
    let wide = g.pos[14 * 9..14 * 10].iter().map(|p| (Vec3::from(*p) - by[2]).length() / by[2].distance(eye.pos)).fold(0.0, f32::max);
    if !(wide > 0.05 && wide <= LASER_SHARE * MIGHTY * 1.01) {
        return Err(format!("a laser passing the lens takes {wide:.2} of a metre per metre of distance"));
    }
    bits.wipe();
    // ...and so is a blast: whatever of it stands up keeps to its share, at any age
    for (shape, most) in [(Shape::Puff, CLOUD_SHARE * 1.75), (Shape::Burst { points: 13 }, STAR_SHARE * 1.45)] {
        for i in 0..20 {
            let at = eye.pos - eye.back * 3.0;
            let mut b = Bit::new(shape, at, up, 6.0, 1.0, GOLD);
            b.age = i as f32 / 20.0;
            let (mut a, mut c, mut g) = (Sheet::default(), Sheet::default(), Sheet::of_light());
            draw(&b, &eye, 1.0, None, &mut a, &mut c, &mut g);
            let off = |p: &[f32; 3]| {
                let d = Vec3::from(*p) - eye.pos;
                d.reject_from(eye.back).length() / d.dot(-eye.back).max(0.1)
            };
            let wide = c.pos.iter().map(off).fold(0.0, f32::max);
            if t_whole(shape, b.age) && wide > most {
                return Err(format!("{shape:?} three metres from the lens takes {wide:.2} of a metre per metre of distance at {:.2}", b.age));
            }
        }
    }
    // yours is as bright as it was asked to be, a friend's is not, and whose turn it is does not stick
    let (me, friend) = (Entity::from_raw_u32(7), Entity::from_raw_u32(8));
    bits.me = me;
    let glint = |b: &mut Bits| b.add(Bit::new(Shape::Glint, Vec3::Y * 65.0, up, 1.0, 1.0, GOLD));
    bits.clear();
    bits.of(me, glint);
    bits.of(friend, glint);
    bits.of(None, glint);
    glint(&mut bits);
    let thin: Vec<f32> = bits.list.iter().map(|b| b.thin).collect();
    if thin != [0.0, FRIEND, 0.0, 0.0] {
        return Err(format!("yours, a friend's, nobody's and nobody's again came out {thin:?} thinner"));
    }
    bits.clear();
    // whatever he fires lies under what is coming for him, whoever paints first
    let patch = |b: &mut Bits, col: Vec3| b.floor([0.0, 1.0].map(|z| [(Vec3::new(-1.0, 64.2, z), col, 1.0), (Vec3::new(1.0, 64.2, z), col, 1.0)]));
    patch(&mut bits, Vec3::X);
    bits.band(Band { dir: up, radius: 5.0, line: 0.1, inner: 1.0, col: Vec3::Z, alpha: 1.0, wash: 0.3, teeth: 0, turn: 0.0 });
    bits.under(|b| patch(b, Vec3::Y));
    let mut down = Sheet::of_light();
    coats(&mut bits, Some(&CurrentPlanet::from_kind(crate::content::planets::PlanetKind::Moon)), 1.0, &mut down);
    let coat = |i: usize| Vec3::from_slice(&down.col[down.idx[i] as usize][..3]);
    if down.idx.len() < 100 || coat(0) != Vec3::Y || coat(down.idx.len() - 1) != Vec3::X {
        return Err("what he fires does not lie under the warnings".into());
    }
    bits.clear();
    // paint that nobody can see is not laid; paint that anybody can, from the ground or from a dust
    // devil's hat, is
    for kind in [crate::content::planets::PlanetKind::Moon, crate::content::planets::PlanetKind::Mars, crate::content::planets::PlanetKind::DarkMoon] {
        let world = CurrentPlanet::from_kind(kind);
        for (over, high) in [(Vec3::Y, 4.0), (Vec3::new(0.6, -0.5, 0.62).normalize(), 6.5), (Vec3::X, 24.0)] {
            let eye = over * (world.surface(over) + high);
            bits.lens = Some(lens(eye, world.radius));
            let (mut spared, n) = (0, 500);
            for d in sphere::fib_sphere(n).filter(|d| bits.behind_the_world(*d, 0.0)) {
                spared += 1;
                let spot = d * (world.surface(d) + 0.1);
                let seen = (1..24).map(|i| eye.lerp(spot, i as f32 / 24.0)).all(|p| p.length() > world.surface(p.normalize()));
                if seen {
                    return Err(format!("{kind:?}: a warning {:.0} m off can be seen from {high} m up and is not painted", sphere::arc_dist(over, d, world.radius)));
                }
            }
            if spared * 2 < n {
                return Err(format!("{kind:?}: from {high} m up only {spared} of {n} places are behind the world"));
            }
        }
    }
    bits.lens = None;
    let blow = Blow { pos: Vec3::Y * 65.0, up, way: Vec3::X, tint: GOLD, body: CREAM, weight: 1.0, force: 1.0, crit: false };
    for _ in 0..400 {
        bits.fresh = (0, 0);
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
