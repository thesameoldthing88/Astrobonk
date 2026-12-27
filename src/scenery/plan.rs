//! Where everything on a world stands. The landmarks are placed by hand, because the relief
//! under them is the same every run and a place is a place; the rest is strewn from the run's
//! seed, so no two landings look alike.
//!
//! This half is part of the rules: `planet::spawn_stage` makes the plan on every machine and in
//! the headless tests, for the solid parts (`PropColliders`). It must come out bit for bit the
//! same everywhere, so it is a pure function of the world and the seed. Drawing it is
//! `scenery.rs`, for whoever has a screen.
//!
//! What the strewing keeps clear, in order: the drop zone, the rails, the play spaces (bowls,
//! canyons, mesas), and a lane of `SCENERY_LANE` metres between any two solid things, so a horde
//! can always be led through.

use crate::content::planets::PlanetKind;
use crate::planet::PropCollider;
use crate::relief::Terrain;
use crate::sphere::{arc_dist, offset_dir, tangent_frame};
use crate::worlds::{brrrr9, camp, home, pebble};
use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::f32::consts::TAU;

/// Every kind of thing there is to put down. What `Item::size` means goes with it: metres
/// high for whatever grows or is stacked, a plain scale for whatever was built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    // the Moon
    Capsule,
    OldCapsule,
    Chute,
    Debris,
    Lander,
    Flag,
    Rover,
    Balanced,
    PaleArch,
    Boulders,
    Crystals,
    GolfTee,
    GolfPin,
    DeckChair,
    Signpost,
    Satellite,
    LostHelmet,
    // Mars
    Idol,
    BirthdayRover,
    WormSkull,
    Rib,
    RedArch,
    Hoodoo,
    Fin,
    Table,
    Slabs,
    Obelisk,
    BrokenObelisk,
    Gate,
    SmallBones,
    // the Dark Moon
    Fungus,
    Grave,
    GraveyardGate,
    Railing,
    Hand,
    RootArch,
    Lantern,
    Spire,
    GrinHelmet,
    Watcher,
    // Pebble (`worlds::pebble`)
    Block,
    Marble,
    // Home (`garden::place`)
    Cottage,
    Flagstone,
    Pickets,
    Oak,
    Washing,
    Hive,
    Bed,
    // anywhere: a few stones, a sprout or two; nothing you could trip on
    Litter,
}

#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub what: What,
    pub dir: Vec3,
    /// The way its front looks, along the ground.
    pub facing: Vec3,
    pub size: f32,
    /// Which cut of it: shape noise, tones, styles.
    pub seed: u32,
}

/// Marks somebody left walking, driving or arriving.
#[derive(Clone, Debug)]
pub struct Trail {
    pub kind: TrailKind,
    pub line: Vec<Vec3>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrailKind {
    Boots,
    Wheels,
    Skid,
}

/// A solid part of a thing, in its own frame: (right of its front, toward its front, radius,
/// height).
type Post = (f32, f32, f32, f32);

#[derive(Default)]
pub struct Plan {
    pub items: Vec<Item>,
    pub solids: Vec<PropCollider>,
    /// (name, direction, metres tall): what is worth walking to.
    pub landmarks: Vec<(&'static str, Vec3, f32)>,
    pub trails: Vec<Trail>,
}

/// Across the feet of an arch, and how thick it is, from its size (= its clearance).
pub fn arch_span(size: f32) -> (f32, f32) {
    (size * 1.72, 0.55 + size * 0.17)
}
/// Half the width between the posts of Mars's gate, at size 1.
pub const GATE_HALF: f32 = 3.7;
pub const GATE_HIGH: f32 = 5.6;

impl What {
    /// What you cannot walk through.
    fn posts(self, s: f32) -> Vec<Post> {
        match self {
            What::Capsule => vec![(0.0, 0.0, 2.25, 4.6)],
            What::OldCapsule => vec![(0.0, 0.0, 2.2, 3.0)],
            What::Lander => vec![(0.0, 0.0, 1.9 * s, 6.0 * s)],
            What::Flag => vec![(0.0, 0.0, 0.35, 5.0)],
            What::Rover => vec![(0.0, 0.0, 1.6, 1.7)],
            What::Balanced => vec![(0.0, 0.0, 0.33 * s, s)],
            What::PaleArch | What::RedArch => {
                let (span, thick) = arch_span(s);
                [-1.0, 1.0].map(|k| (k * span * 0.5, 0.0, thick * 1.12, s + thick)).to_vec()
            }
            What::Boulders => vec![(0.0, 0.0, 0.66 * s, 0.95 * s)],
            What::Crystals => vec![(0.0, 0.0, 0.24 * s, 0.9 * s)],
            What::GolfPin => vec![(0.0, 0.0, 0.25, 3.0)],
            What::DeckChair => vec![(0.0, 0.0, 0.8, 1.0)],
            What::Signpost => vec![(0.0, 0.0, 0.3, 3.4)],
            What::Satellite => vec![(0.0, 0.0, 1.5, 2.2)],
            What::Idol => vec![(0.0, -0.4 * s, 2.5 * s, 9.0 * s), (0.0, 2.6 * s, 1.35 * s, 3.4 * s)],
            What::BirthdayRover => vec![(0.0, 0.0, 1.5, 1.8)],
            What::WormSkull => vec![(0.0, -0.2, 2.7 * s, 4.4 * s)],
            What::Rib => vec![(0.0, 0.0, 0.09 * s, 0.9 * s)],
            What::Hoodoo => vec![(0.0, 0.0, 0.55 + 0.115 * s, s + 1.0)],
            What::Fin => [-0.34, -0.03, 0.26].map(|x| (x * s, 0.0, 0.17 * s, 0.7 * s)).to_vec(),
            What::Table => vec![(0.0, 0.0, 0.22 * s, 0.7 * s)],
            What::Slabs => vec![(0.0, 0.0, 0.50 * s, 0.5 * s)],
            What::Obelisk => vec![(0.0, 0.0, 0.17 * s, s)],
            What::BrokenObelisk => vec![(0.0, 0.0, 0.17 * s, 0.6 * s)],
            What::Gate => [-1.0, 1.0].map(|k| (k * GATE_HALF, 0.0, 0.95, 6.5)).to_vec(),
            What::Fungus => vec![(0.0, 0.0, 0.42 + 0.075 * s, 0.7 * s)],
            What::Grave => vec![(0.0, 0.0, 0.62, 1.5)],
            What::GraveyardGate => [-1.0, 1.0].map(|k| (k * 1.9, 0.0, 0.48, 3.2)).to_vec(),
            What::Railing => [-1.15, 0.0, 1.15].map(|x| (x, 0.0, 0.52, 1.15)).to_vec(),
            What::Hand => vec![(0.0, 0.05 * s, 0.40 * s, 0.8 * s)],
            What::RootArch => {
                let (span, _) = arch_span(s);
                [-1.0, 1.0].map(|k| (k * span * 0.5, 0.0, 0.62, s)).to_vec()
            }
            What::Lantern => vec![(0.0, 0.0, 0.3, 3.0)],
            What::Spire => vec![(0.0, 0.0, 0.2 * s, 0.9 * s)],
            What::Watcher => vec![(0.0, 0.0, 1.02 * s, 1.6 * s)],
            What::Block => vec![(0.0, 0.0, 0.62 * s, s)],
            What::Marble => vec![(0.0, 0.0, 0.46 * s, 0.9 * s)],
            // (its walls, as a row of posts: the front one is a little behind the door's own)
            What::Cottage => [-0.85, 0.0, 0.85, 1.6, 2.4, 3.2].map(|x| (x, -1.0, 0.86, 4.0)).into_iter().chain([-0.6, 1.0, 2.6, 3.2].map(|x| (x, -2.4, 1.05, 4.0))).chain([-0.6, 0.9, 2.2, 3.1].map(|x| (x, -3.4, 0.95, 4.0))).collect(),
            What::Pickets => [-1.0, 1.0].into_iter().flat_map(|k| [0.72, 1.1, 1.5, 1.85].map(|x| (k * x, 0.0, 0.17, 1.0))).collect(),
            What::Oak => vec![(0.0, 0.0, 0.62, 5.0)],
            What::Washing => [-2.75, 2.75, 1.95].into_iter().zip([0.0, 0.0, 0.62]).map(|(x, z)| (x, z, if z > 0.0 { 0.38 } else { 0.13 }, 1.6)).collect(),
            What::Hive => vec![(0.0, 0.0, 0.48, 1.3)],
            What::Bed => [-0.7, 0.0, 0.7].map(|x| (x, 0.0, 0.55, 0.3)).to_vec(),
            What::Chute | What::Debris | What::GolfTee | What::LostHelmet | What::SmallBones | What::GrinHelmet | What::Flagstone | What::Litter => vec![],
        }
    }

    /// Metres it stands over the ground: what sort of a mark it makes on the skyline.
    pub fn tall(self, s: f32) -> f32 {
        match self {
            What::Capsule => 6.0,
            What::OldCapsule => 3.4,
            What::Lander => 6.2 * s,
            What::Flag | What::Signpost => 5.0,
            What::Rover => 3.1,
            What::PaleArch | What::RedArch | What::RootArch => s + arch_span(s).1 * 1.7,
            What::GolfPin | What::Satellite => 3.6,
            What::DeckChair => 2.6,
            What::Idol => 9.4 * s,
            What::BirthdayRover => 3.7,
            What::WormSkull => 5.2 * s,
            What::Obelisk => 1.17 * s,
            What::BrokenObelisk => 0.65 * s,
            What::Gate => GATE_HIGH + 1.2,
            What::GraveyardGate => 4.6,
            What::Lantern => 3.6,
            What::Cottage => 6.0,
            What::Oak => 6.8,
            What::Washing => 2.2,
            What::Pickets | What::Hive => 1.2,
            What::Bed => 0.6,
            What::Flagstone => 0.1,
            What::Slabs => 0.62 * s,
            What::Boulders => 0.95 * s,
            What::Hoodoo => s + 1.2,
            What::Table => 1.12 * s,
            What::Hand => 1.1 * s,
            What::Watcher => 1.7 * s,
            What::Balanced | What::Crystals | What::Fungus | What::Spire | What::Rib | What::Fin | What::Block | What::Marble => s,
            What::Grave | What::Railing => 1.7,
            What::Chute | What::Debris | What::GolfTee | What::LostHelmet | What::SmallBones | What::GrinHelmet | What::Litter => 0.8,
        }
    }
}

/// How big a kind of thing comes, and how often it is the one picked.
pub struct Sort {
    what: What,
    from: f32,
    to: f32,
    share: f32,
}

pub const fn sort(what: What, from: f32, to: f32, share: f32) -> Sort {
    Sort { what, from, to, share }
}

pub struct Layout<'a> {
    radius: f32,
    terrain: &'a Terrain,
    rails: &'a [Vec<Vec3>],
    out: Plan,
    rng: StdRng,
}

/// Everything on `kind`, for a run whose seed is `seed`. `rails` = the terrain's crest lines
/// (`Terrain::ridge_spines`), which nothing may stand on.
pub fn plan(kind: PlanetKind, terrain: &Terrain, radius: f32, rails: &[Vec<Vec3>], seed: u64) -> Plan {
    let mut l = Layout { radius, terrain, rails, out: Plan::default(), rng: StdRng::seed_from_u64(seed ^ 0xA11CE ^ terrain.seed as u64) };
    // the door is there before anything else is, and everything else keeps off its step
    let door = crate::door::stands(kind);
    l.out.solids.push(PropCollider { dir: door, radius: crate::door::SOLID, height: crate::door::HIGH });
    l.name("door", door, crate::door::LAMP);
    match kind {
        PlanetKind::Moon => l.the_moon(),
        PlanetKind::Mars => l.mars(),
        PlanetKind::DarkMoon => l.the_dark_moon(),
        PlanetKind::Pebble => pebble::stands(&mut l),
        PlanetKind::Brrrr9 => brrrr9::stands(&mut l),
        PlanetKind::Home => home::stands(&mut l),
        PlanetKind::Camp => camp::stands(&mut l),
    }
    l.out
}

/// (What stands on a world of its own file is laid out there, with these.)
impl Layout<'_> {
    /// The place `x` metres to the right and `y` ahead of where he lands, as the ground goes.
    pub fn spot(&self, x: f32, y: f32) -> Vec3 {
        let way = Vec3::new(x, 0.0, -y);
        let arc = way.length();
        if arc < 1e-3 { Vec3::Y } else { offset_dir(Vec3::Y, way / arc, arc, self.radius) }
    }

    /// From one place, the way along the ground to another.
    pub fn toward(&self, from: Vec3, to: Vec3) -> Vec3 {
        (to - from * to.dot(from)).normalize_or(tangent_frame(from).0)
    }

    pub fn put(&mut self, what: What, dir: Vec3, facing: Vec3, size: f32, seed: u32) {
        let facing = (facing - dir * facing.dot(dir)).normalize_or(tangent_frame(dir).0);
        let right = dir.cross(facing);
        for (x, z, r, h) in what.posts(size) {
            let way = right * x + facing * z;
            let arc = way.length();
            let at = if arc < 1e-3 { dir } else { offset_dir(dir, way / arc, arc, self.radius) };
            self.out.solids.push(PropCollider { dir: at, radius: r, height: h });
        }
        self.out.items.push(Item { what, dir, facing, size, seed });
    }

    /// `put` at a spot, looking back at the crash site turned by `turn` degrees.
    pub fn set(&mut self, what: What, (x, y): (f32, f32), turn: f32, size: f32, seed: u32) -> Vec3 {
        let dir = self.spot(x, y);
        let facing = Quat::from_axis_angle(dir, turn.to_radians()) * self.toward(dir, Vec3::Y);
        self.put(what, dir, facing, size, seed);
        dir
    }

    pub fn name(&mut self, name: &'static str, dir: Vec3, tall: f32) {
        self.out.landmarks.push((name, dir, tall));
    }

    /// The nearest rail, in metres.
    fn rail(&self, d: Vec3) -> f32 {
        let c = self.rails.iter().flatten().map(|p| p.dot(d)).fold(-1.0f32, f32::max);
        c.min(1.0).acos() * self.radius
    }

    /// May something solid `r` metres across the shoulders stand here, with `lane` metres left
    /// to every other solid thing?
    fn open(&self, d: Vec3, r: f32, lane: f32) -> bool {
        arc_dist(d, Vec3::Y, self.radius) > crate::reach::share(crate::config::START_CLEAR_ARC, self.radius) + r + 2.0
            && self.out.solids.iter().all(|s| {
                let reach = (s.radius + r + lane) / self.radius;
                (d - s.dir).length_squared() > reach * reach
            })
            && !self.terrain.relief.on_mark(d, r + 1.0)
            && self.terrain.slope(d, self.radius).length() < 0.45
            && self.rail(d) > r + 2.2
    }

    fn any_dir(&mut self) -> Vec3 {
        let (y, a) = (self.rng.gen_range(-1.0f32..1.0), self.rng.gen_range(0.0..TAU));
        let r = (1.0 - y * y).sqrt();
        Vec3::new(r * a.cos(), y, r * a.sin()).normalize()
    }

    /// Strew `n` things from `sorts`, each where it is loneliest out of a handful of spots, so
    /// the world fills evenly instead of in clumps. `friends` = how many smaller ones of its own
    /// kind may stand with it. `among` picks which things it wants to be far from.
    pub fn strew(&mut self, n: usize, sorts: &[Sort], friends: usize, among: fn(&Item) -> bool) {
        use crate::config::SCENERY_LANE;
        let total: f32 = sorts.iter().map(|s| s.share).sum();
        for _ in 0..n {
            let mut pick = self.rng.gen_range(0.0..total);
            let which = sorts.iter().position(|s| {
                pick -= s.share;
                pick <= 0.0
            });
            let s = &sorts[which.unwrap_or(0)];
            let size = s.from + (s.to - s.from) * self.rng.gen::<f32>();
            let seed = self.rng.gen_range(1..10_000u32);
            let r = s.what.posts(size).iter().map(|p| Vec2::new(p.0, p.1).length() + p.2).fold(0.4f32, f32::max);
            let mut best: Option<(f32, Vec3)> = None;
            for _ in 0..14 {
                let d = self.any_dir();
                if !self.open(d, r, SCENERY_LANE) {
                    continue;
                }
                let alone = self.out.items.iter().filter(|i| among(i)).map(|i| (i.dir - d).length_squared()).fold(4.0f32, f32::min);
                if best.is_none_or(|b| alone > b.0) {
                    best = Some((alone, d));
                }
            }
            let turn = self.rng.gen_range(0.0..TAU);
            let group = self.rng.gen_range(0..=friends);
            let Some((_, d)) = best else { continue };
            let (t, b) = tangent_frame(d);
            self.put(s.what, d, t * turn.cos() + b * turn.sin(), size, seed);
            for k in 0..group {
                let less = self.rng.gen_range(0.45..0.75) * size;
                let r2 = s.what.posts(less).iter().map(|p| p.2).fold(0.4f32, f32::max);
                let a = turn + (k as f32 + self.rng.gen_range(0.3..0.7)) * TAU / friends as f32;
                let at = offset_dir(d, t * a.cos() + b * a.sin(), r + r2 + SCENERY_LANE + self.rng.gen_range(0.2..1.4), self.radius);
                if less > s.from * 0.4 && self.open(at, r2, SCENERY_LANE) {
                    self.put(s.what, at, self.toward(at, d), less, seed + 1 + k as u32);
                }
            }
        }
    }

    /// Small things nobody trips on, everywhere they do not matter.
    pub fn litter(&mut self, n: usize) {
        for _ in 0..n {
            let d = self.any_dir();
            let (turn, size, seed) = (self.rng.gen_range(0.0..TAU), self.rng.gen_range(0.6..1.3), self.rng.gen_range(0..10_000u32));
            let near = self.out.solids.iter().any(|s| (d - s.dir).length_squared() * self.radius * self.radius < (s.radius + 0.6).powi(2));
            if near || arc_dist(d, Vec3::Y, self.radius) < 6.0 || self.rail(d) < 1.2 || self.terrain.slope(d, self.radius).length() > 0.5 {
                continue;
            }
            let (t, b) = tangent_frame(d);
            self.put(What::Litter, d, t * turn.cos() + b * turn.sin(), size, seed);
        }
    }

    /// Things too small to be solid but worth finding, one at a time and well apart.
    #[allow(dead_code)]
    pub fn hide(&mut self, what: What, n: usize, size: (f32, f32), far_from_start: f32) {
        for _ in 0..n {
            for _ in 0..40 {
                let d = self.any_dir();
                let alone = self.out.items.iter().filter(|i| i.what == what).all(|i| arc_dist(i.dir, d, self.radius) > 24.0);
                if alone && arc_dist(d, Vec3::Y, self.radius) > far_from_start && self.open(d, 0.5, 0.6) {
                    let turn = self.rng.gen_range(0.0..TAU);
                    let (t, b) = tangent_frame(d);
                    let s = size.0 + (size.1 - size.0) * self.rng.gen::<f32>();
                    let seed = self.rng.gen_range(1..10_000u32);
                    self.put(what, d, t * turn.cos() + b * turn.sin(), s, seed);
                    break;
                }
            }
        }
    }

    pub fn trail(&mut self, kind: TrailKind, via: &[(f32, f32)]) {
        let line = via.iter().map(|(x, y)| self.spot(*x, *y)).collect();
        self.out.trails.push(Trail { kind, line });
    }

    // -------------------------------------------------------------------- the worlds

    /// The Moon. He came in from the left, took the top off the crater rim, and slid. Ahead,
    /// under the Earth, is where he has been sitting.
    fn the_moon(&mut self) {
        // the capsule: torn side to the player, and its lamp on the skyline
        let home = self.set(What::Capsule, (-7.9, 6.6), -62.0, 1.0, 1);
        self.name("capsule", home, 6.0);
        self.set(What::Chute, (-14.2, 8.6), 0.0, 1.0, 1);
        self.set(What::Debris, (-10.6, 2.4), 30.0, 1.0, 1);
        self.trail(TrailKind::Skid, &[(-31.0, 15.5), (-24.0, 13.0), (-17.0, 10.2), (-9.5, 7.2)]);
        // his mornings
        let chair = self.spot(4.6, 17.4);
        self.put(What::DeckChair, chair, crate::daynight::earth_dir(), 1.0, 1);
        self.name("chair", chair, 2.4);
        let flag = self.set(What::Flag, (13.2, 17.6), 28.0, 1.0, 1);
        self.name("flag", flag, 5.0);
        // (in the gap between the capsule and the lander, with nothing but sky behind it)
        let sign = self.set(What::Signpost, (-7.0, 13.6), 0.0, 1.0, 1);
        self.name("signpost", sign, 3.6);
        // whoever was here before him, and what they drove
        let lander = self.set(What::Lander, (-7.5, 32.5), -18.0, 1.25, 1);
        self.name("lander", lander, 7.6);
        let rover = self.set(What::Rover, (2.6, 28.5), -118.0, 1.0, 1);
        self.name("rover", rover, 3.0);
        self.trail(TrailKind::Wheels, &[(-6.0, 29.0), (-3.0, 24.5), (1.0, 24.0), (3.4, 26.6)]);
        let sat = self.set(What::Satellite, (-20.5, -4.6), 40.0, 1.0, 1);
        self.name("satellite", sat, 3.0);
        // one hole, par four
        let tee = self.set(What::GolfTee, (10.4, 27.0), 180.0, 1.0, 1);
        self.name("golf", tee, 1.2);
        self.set(What::GolfPin, (36.6, 34.8), 0.0, 1.0, 1);
        // stone
        for (i, (x, y, turn, size)) in [(-30.0, 21.0, 0.0, 6.0), (-19.0, 52.0, 70.0, 5.4), (33.0, -28.0, 40.0, 5.6), (-34.0, -28.0, -50.0, 6.4), (70.0, 12.0, 20.0, 5.8), (4.0, 96.0, 55.0, 6.2), (-60.0, -78.0, 15.0, 6.6), (64.0, -110.0, 80.0, 6.0)].into_iter().enumerate() {
            let at = self.set(What::PaleArch, (x, y), turn, size, i as u32 + 3);
            if i == 0 {
                self.name("arch", at, 8.0);
            }
        }
        for (i, (x, y, size)) in [(-17.6, 22.6, 6.4), (19.6, -14.5, 5.6), (-6.0, 52.0, 7.4), (29.5, 47.5, 6.6)].into_iter().enumerate() {
            let at = self.set(What::Balanced, (x, y), 40.0, size, i as u32 * 3 + 2);
            if i == 0 {
                self.name("balanced", at, size);
            }
        }
        let mint = self.set(What::Crystals, (18.6, 9.4), 0.0, 4.6, 5);
        self.name("crystals", mint, 4.6);
        // and behind him, so there is something to turn round for
        self.set(What::PaleArch, (-11.5, -24.5), 12.0, 5.2, 21);
        self.set(What::Crystals, (12.6, -25.0), 0.0, 5.6, 9);
        // the far side: he has done this before
        for (i, (x, y)) in [(-22.0, -66.0), (58.0, -92.0), (-108.0, 40.0)].into_iter().enumerate() {
            let at = self.set(What::OldCapsule, (x, y), 130.0 * i as f32 - 40.0, 1.0, i as u32 + 1);
            let look = self.toward(at, Vec3::Y);
            let beside = offset_dir(at, look, 4.4, self.radius);
            self.put(What::LostHelmet, beside, Quat::from_axis_angle(beside, 0.6) * look, 1.0, i as u32 + 40);
            if i == 0 {
                self.name("before", at, 3.2);
            }
        }
        // somebody walked out of the light and did not walk back
        self.trail(TrailKind::Boots, &[(-3.0, 3.0), (-1.0, 8.0), (2.0, 13.0), (4.2, 16.2)]);
        self.trail(TrailKind::Boots, &[(3.0, -4.0), (6.0, -12.0), (3.5, -20.0), (7.5, -28.0), (5.0, -36.5)]);
        let gone = self.set(What::LostHelmet, (4.8, -38.2), 150.0, 1.0, 3);
        self.name("helmet", gone, 0.8);
        self.strew(44, &[sort(What::Balanced, 5.0, 8.0, 3.0), sort(What::Crystals, 4.6, 7.6, 2.4), sort(What::Boulders, 3.4, 5.0, 2.6)], 2, |i| i.what.tall(i.size) > 4.4);
        self.strew(52, &[sort(What::Boulders, 1.6, 2.9, 4.0), sort(What::Crystals, 2.0, 3.6, 2.6), sort(What::Balanced, 2.8, 4.0, 1.6)], 1, |i| i.what.tall(i.size) > 1.4);
        self.hide(What::LostHelmet, 6, (1.0, 1.0), 45.0);
        self.litter(230);
    }

    /// Mars. A gate at the mouth of a canyon, and something enormous listening to the ground
    /// behind it.
    fn mars(&mut self) {
        let gate = self.set(What::Gate, (-1.4, 19.0), 2.0, 1.0, 1);
        self.name("gate", gate, 6.8);
        self.set(What::Obelisk, (9.6, 16.2), 12.0, 7.4, 1);
        self.set(What::BrokenObelisk, (-12.6, 16.8), -20.0, 7.0, 2);
        let idol = self.set(What::Idol, (-14.5, 43.5), 14.0, 1.35, 1);
        self.name("idol", idol, 12.6);
        // (far enough round to be whole in the first picture he sees)
        let rover = self.set(What::BirthdayRover, (12.6, 9.0), 20.0, 1.0, 1);
        self.name("birthday", rover, 3.7);
        // the worm: it got this far
        let spine: Vec<(f32, f32)> = vec![(18.5, -2.4), (25.0, -2.2), (31.0, -1.0), (37.0, 0.9), (43.0, 2.4), (49.5, 2.8), (56.0, 1.6), (62.0, -1.6)];
        let pts: Vec<Vec3> = spine.iter().map(|(x, y)| self.spot(*x, *y)).collect();
        let look = self.toward(pts[0], Vec3::Y);
        self.put(What::WormSkull, pts[0], look, 1.0, 1);
        self.name("worm", pts[2], 6.5);
        let mut n = 0;
        for w in pts.windows(2).skip(1) {
            for t in [0.0f32, 0.62] {
                let mid = w[0].lerp(w[1], t).normalize();
                let along = self.toward(mid, w[1]);
                let side = mid.cross(along);
                // tall over the shoulders, short at the tail
                let h = 6.6 * (1.0 - (n as f32 / 12.0 - 0.28).powi(2) * 1.15);
                for s in [-1.0f32, 1.0] {
                    let foot = offset_dir(mid, side * s, 1.6 + h * 0.33, self.radius);
                    // it leans to its own left: turn it to lean in over the way through
                    let lean = self.toward(foot, mid);
                    self.put(What::Rib, foot, foot.cross(lean), h, n * 2 + u32::from(s > 0.0) + 1);
                }
                n += 1;
            }
        }
        // bridges, over canyons wide enough to need one
        for (i, (x, y, turn, size)) in [(4.5, 41.0, -6.0, 10.5), (-38.0, 9.5, 0.0, 10.5), (17.0, -29.0, -78.0, 10.5), (0.0, 104.0, 90.0, 10.8)].into_iter().enumerate() {
            let at = self.set(What::RedArch, (x, y), turn, size, i as u32 + 4);
            if i == 0 {
                self.name("bridge", at, 12.0);
            }
        }
        for (i, (x, y, turn, size)) in [(-26.0, 44.0, 40.0, 6.0), (62.0, 30.0, -20.0, 6.6), (-64.0, -26.0, 60.0, 6.2), (20.0, -96.0, 30.0, 6.8), (-96.0, 74.0, 0.0, 6.4), (110.0, -60.0, 50.0, 6.4)].into_iter().enumerate() {
            self.set(What::RedArch, (x, y), turn, size, i as u32 + 11);
        }
        for (i, (x, y, size)) in [(-21.5, 24.0, 8.2), (12.0, 62.0, 8.0)].into_iter().enumerate() {
            let at = self.set(What::Hoodoo, (x, y), 0.0, size, i as u32 * 5 + 2);
            if i == 0 {
                self.name("hoodoos", at, size + 1.0);
            }
        }
        let fin = self.set(What::Fin, (25.0, 40.0), 24.0, 9.4, 1);
        self.name("fin", fin, 9.4);
        let table = self.set(What::Table, (-18.5, -15.5), 0.0, 4.6, 1);
        self.name("table", table, 5.0);
        for (x, y, turn, whole) in [(92.0, 96.0, 0.0, true), (-40.0, -110.0, 30.0, true), (-130.0, -20.0, 60.0, false)] {
            self.set(if whole { What::Obelisk } else { What::BrokenObelisk }, (x, y), turn, 8.0, 3);
        }
        // six outlines on the skyline, no two alike: columns, sails, tables, stacks, what is left of
        // a town, and what is left of another worm
        let tall = [
            sort(What::Hoodoo, 5.4, 9.6, 2.6),
            sort(What::Fin, 6.4, 10.0, 1.9),
            sort(What::Table, 3.8, 5.0, 1.3),
            sort(What::Slabs, 5.0, 7.0, 1.2),
            sort(What::Obelisk, 5.6, 8.0, 0.7),
            sort(What::Rib, 5.2, 7.6, 0.8),
        ];
        self.strew(42, &tall, 3, |i| i.what.tall(i.size) > 4.4);
        self.strew(46, &[sort(What::Slabs, 2.4, 4.4, 4.0), sort(What::Hoodoo, 2.8, 4.4, 1.1), sort(What::Table, 1.9, 2.8, 0.9)], 1, |i| i.what.tall(i.size) > 1.2);
        self.hide(What::SmallBones, 9, (0.9, 1.4), 18.0);
        self.litter(260);
    }

    /// The Dark Moon. A path of lamps to a small graveyard, with room in it.
    fn the_dark_moon(&mut self) {
        // twelve graves in three crooked rows, gate toward the light
        let gate = self.set(What::GraveyardGate, (-9.6, 13.4), 0.0, 1.0, 1);
        self.name("graves", gate, 4.6);
        let out = self.toward(gate, self.spot(-20.0, 27.0));
        let across = gate.cross(out);
        let mut n = 0;
        for row in 0..3 {
            for k in 0..4 {
                let side = (k as f32 - 1.5) * 4.7 + if row == 1 { 1.3 } else { 0.0 };
                let way = out * (5.4 + row as f32 * 4.9) + across * side;
                let arc = way.length();
                let d = offset_dir(gate, way / arc, arc, self.radius);
                let look = self.toward(d, gate);
                self.put(What::Grave, d, Quat::from_axis_angle(d, 0.22 * (n as f32 * 2.3).sin()) * look, 1.0, n);
                n += 1;
            }
        }
        for (x, z, turn) in [(-4.6, 0.6, 0.12), (4.8, 0.4, -0.10), (-9.8, 3.0, 0.75), (10.0, 3.4, -0.80), (-12.6, 8.6, 1.5), (12.8, 9.4, -1.62)] {
            let way: Vec3 = across * x + out * z;
            let arc = way.length();
            let d = offset_dir(gate, way / arc, arc, self.radius);
            self.put(What::Railing, d, Quat::from_axis_angle(d, turn) * self.toward(d, d + out), 1.0, (x * 7.0) as i32 as u32 % 97 + 1);
        }
        for (x, y, turn) in [(-3.6, 12.6, 60.0), (-14.8, 11.4, 110.0), (3.4, 16.6, -20.0)] {
            self.set(What::Lantern, (x, y), turn, 1.0, (x * 3.0 + 50.0) as u32);
        }
        let pin = self.spot(-3.6, 12.6);
        self.name("lantern", pin, 3.6);
        // things that grew: either their hats are over the camera's head or it looks down on them.
        // (It rides five or six metres up, and is no better than anybody else inside a hat.)
        for (i, (x, y, size)) in [(12.6, 15.4, 11.6), (21.6, 9.0, 10.2), (-19.4, 1.4, 10.8), (24.0, 24.0, 12.4)].into_iter().enumerate() {
            let at = self.set(What::Fungus, (x, y), 0.0, size, i as u32 + 3);
            if i == 0 {
                self.name("fungus", at, size);
            }
        }
        let hand = self.set(What::Hand, (-11.0, -17.0), 0.0, 6.6, 1);
        self.name("hand", hand, 7.4);
        for (i, (x, y, turn, size)) in [(24.0, -6.0, 60.0, 4.6), (-26.0, -14.0, 30.0, 5.0), (30.0, 44.0, 0.0, 5.0), (-10.0, 84.0, 50.0, 5.2), (0.0, -58.0, 20.0, 4.8), (76.0, -30.0, 70.0, 5.2), (-66.0, -60.0, 10.0, 5.0)].into_iter().enumerate() {
            let at = self.set(What::RootArch, (x, y), turn, size, i as u32 + 2);
            if i == 0 {
                self.name("roots", at, 5.6);
            }
        }
        for (x, y, size) in [(9.0, -17.0, 5.0), (-52.0, 26.0, 6.4), (52.0, 34.0, 6.0), (20.0, -84.0, 6.6), (-24.0, -112.0, 6.0)] {
            self.set(What::Hand, (x, y), 35.0, size, (x + 80.0) as u32);
        }
        for (i, (x, y)) in [(4.0, 41.5), (15.0, -14.0), (-24.4, -4.0)].into_iter().enumerate() {
            let at = self.set(What::Watcher, (x, y), 0.0, 1.35, i as u32 + 1);
            if i == 1 {
                self.name("watcher", at, 2.4);
            }
        }
        self.strew(44, &[sort(What::Fungus, 10.0, 13.2, 4.0), sort(What::Spire, 5.0, 9.0, 3.2), sort(What::Hand, 4.4, 6.0, 0.5)], 2, |i| i.what.tall(i.size) > 4.4);
        self.strew(15, &[sort(What::Lantern, 0.95, 1.05, 1.0)], 0, |i| i.what == What::Lantern);
        self.strew(15, &[sort(What::Watcher, 0.9, 1.5, 1.0)], 0, |i| i.what == What::Watcher);
        self.strew(34, &[sort(What::Fungus, 2.6, 4.4, 3.0), sort(What::Spire, 2.4, 4.0, 2.6), sort(What::Grave, 1.0, 1.01, 2.0)], 1, |i| i.what.tall(i.size) > 1.4);
        self.hide(What::GrinHelmet, 8, (0.9, 1.2), 14.0);
        self.litter(220);
    }
}
