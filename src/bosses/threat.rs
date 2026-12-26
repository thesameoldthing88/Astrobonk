//! What is about to hurt, where, and how soon. One shape, asked by everybody: `peril::threat`
//! paints it, `Arena::land` hurts whoever is in it, and the feet of the test bot
//! (`probe::feet`) get out of it. So what is painted is what hurts, by construction, and a fight
//! that the bot cannot walk out of is one that nobody can.

use crate::planet::{CurrentPlanet, PropCollider};
use crate::sphere;
use bevy::prelude::*;

/// A place on the ground, in metres along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Round; whoever stands in the hole in the middle of it is safe (0: there is none).
    Disc { at: Vec3, r: f32, hole: f32 },
    /// A strip along the great circle that leaves `from` along `way`.
    Stripe { from: Vec3, way: Vec3, start: f32, long: f32, half: f32 },
    /// A slice of a round one: as far as `long`, `half` radians to either side of `way`.
    Wedge { at: Vec3, way: Vec3, long: f32, half: f32 },
    /// Something low going outward at `pace` metres a second, `r` metres out by now and `deep`
    /// metres through: jump it.
    Wave { at: Vec3, r: f32, deep: f32, pace: f32 },
    /// Everywhere but in here.
    Outside { at: Vec3, r: f32 },
    /// A light turning at `at`, `lamp` metres over the ground there. It goes over the head of
    /// whoever stands at its foot, and it does not go through a hill: `shade` decides.
    Light { at: Vec3, lamp: f32, way: Vec3, start: f32, long: f32, half: f32 },
    /// Light from over the horizon, right across the face of the world, going `way` where `at`
    /// stands: and somebody that big has a shadow, `long` metres of it.
    Flood { at: Vec3, way: Vec3, half: f32, long: f32 },
}

/// When it hurts: the moment the step that announced it is over, or for as long as it is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dose {
    Once,
    While,
}

#[derive(Clone, Copy, Debug)]
pub struct Threat {
    pub shape: Shape,
    /// Seconds until it lands (0: here it is), out of how many it was announced.
    pub left: f32,
    pub whole: f32,
    pub dose: Dose,
    /// How high over the ground it reaches: whoever's boots are above that is not in it.
    pub high: f32,
    /// Its share of what this boss hits for.
    pub worth: f32,
    /// What it does to a body: metres a second up, and away from the middle of it.
    pub throws: Option<(f32, f32)>,
    /// It comes past, and is over a man for a tenth of a second: nobody waits for the next beat of it
    /// (`Arena::land`).
    pub swift: bool,
}

impl Threat {
    pub fn once(shape: Shape, left: f32, whole: f32) -> Self {
        Self { shape, left: left.max(0.0), whole: whole.max(0.01), dose: Dose::Once, high: 3.0, worth: 1.0, throws: None, swift: false }
    }
    pub fn during(shape: Shape) -> Self {
        Self { shape, left: 0.0, whole: 1.0, dose: Dose::While, high: 3.0, worth: 1.0, throws: None, swift: false }
    }
    /// ...and what announces that.
    pub fn coming(shape: Shape, left: f32, whole: f32) -> Self {
        Self { dose: Dose::While, ..Self::once(shape, left.max(1.0e-3), whole) }
    }
    pub fn high(mut self, m: f32) -> Self {
        self.high = m;
        self
    }
    pub fn worth(mut self, k: f32) -> Self {
        self.worth = k;
        self
    }
    pub fn throws(mut self, up: f32, out: f32) -> Self {
        self.throws = Some((up, out));
        self
    }
    pub fn swift(mut self) -> Self {
        self.swift = true;
        self
    }
    /// Seconds until it lands on somebody who stays where he is, `him`, with his boots `high` over the
    /// ground; or not at all (and what has him already is no news to him). `peril` says it to his
    /// eyes, `rumble` to his hands.
    pub fn lands_on(&self, him: Vec3, high: f32, ground: Ground) -> Option<f32> {
        if high >= self.high {
            return None;
        }
        // (that one is under way: as long as its front still has to go)
        if let (Shape::Wave { at, r, deep, pace }, true) = (self.shape, self.left <= 0.0) {
            let left = (sphere::arc_dist(at, him, ground.planet.radius) - r - deep * 0.5) / pace.max(0.1);
            return (left > 0.0).then_some(left);
        }
        (self.left > 0.0 && self.shape.depth(him, ground) > -0.3).then_some(self.left)
    }

    /// How far along its announcement is, 0 to 1.
    pub fn told(&self) -> f32 {
        1.0 - (self.left / self.whole).clamp(0.0, 1.0)
    }
}

/// The tangent at `from` that leads to `to`, unless one is on top of (or right under) the other.
pub fn toward(from: Vec3, to: Vec3) -> Option<Vec3> {
    (to - from * to.dot(from)).try_normalize()
}

/// Metres along the great circle that leaves `from` toward `way`, and metres to the side of it
/// (positive to the right of somebody walking it).
pub fn along(from: Vec3, way: Vec3, dir: Vec3, radius: f32) -> (f32, f32) {
    let side = way.cross(from).normalize_or(Vec3::X);
    let off = dir.dot(side).clamp(-1.0, 1.0).asin() * radius;
    let flat = dir - side * dir.dot(side);
    (flat.dot(way).atan2(flat.dot(from)) * radius, off)
}

/// The ground, and what stands on it that a light does not go through.
#[derive(Clone, Copy)]
pub struct Ground<'a> {
    pub planet: &'a CurrentPlanet,
    pub rocks: &'a [PropCollider],
}

/// Over the ground, whoever is looked for with a light: about where his chest is.
pub(super) const CHEST: f32 = 0.9;
/// A stone lower than this throws no shadow worth hiding in.
pub(super) const COVER: f32 = 1.1;

impl<'a> Ground<'a> {
    /// Only the ground.
    pub fn bare(planet: &'a CurrentPlanet) -> Self {
        Self { planet, rocks: &[] }
    }
}

impl Ground<'_> {
    /// Is it dark there? Is anything in the way of a lamp `lamp` metres over the ground at `at`:
    /// the ground itself, or a rock. (Light goes round this small world with the ground, as
    /// everything here does: only what stands up out of the ground stops it.)
    pub fn shade(&self, at: Vec3, lamp: f32, dir: Vec3) -> bool {
        let p = self.planet;
        let far = sphere::arc_dist(at, dir, p.radius);
        if far < 1.0 {
            return false;
        }
        let (from, to) = (p.surface(at) + lamp, p.surface(dir) + CHEST);
        let ray = |f: f32| from + (to - from) * f;
        let steps = (far / 0.8).ceil().clamp(4.0, 60.0) as usize;
        let hill = (1..steps).any(|i| {
            let f = i as f32 / steps as f32;
            p.surface(at.slerp(dir, f)) > ray(f) + 0.05
        });
        hill || self.behind_a_rock(at, dir, far, ray)
    }

    fn behind_a_rock(&self, at: Vec3, dir: Vec3, far: f32, ray: impl Fn(f32) -> f32) -> bool {
        let way = (dir - at * dir.dot(at)).normalize_or_zero();
        way != Vec3::ZERO
            && self.rocks.iter().any(|c| {
                if c.height < COVER || c.dir.dot(at) < 0.5 {
                    return false;
                }
                let (s, off) = along(at, way, c.dir, self.planet.radius);
                off.abs() < c.radius && s > c.radius && s < far - 0.2 && self.planet.surface(c.dir) + c.height > ray(s / far)
            })
    }
}

impl Shape {
    /// How far inside it `dir` is: metres to the nearest way out of it, or, below nought, to the
    /// nearest way in. (In the light, or in the shade: 1 or -1, for there is no telling how far
    /// it is to the other side of a hill.)
    pub fn depth(&self, dir: Vec3, ground: Ground) -> f32 {
        let radius = ground.planet.radius;
        let out = |at: Vec3| sphere::arc_dist(at, dir, radius);
        match *self {
            Shape::Disc { at, r, hole } => {
                let d = out(at);
                if hole > 0.0 { (r - d).min(d - hole) } else { r - d }
            }
            Shape::Stripe { from, way, start, long, half } => {
                let (s, off) = along(from, way, dir, radius);
                // (a lane may go right round the world: what is behind him is a long way ahead)
                let round = s + std::f32::consts::TAU * radius;
                let s = if s < start && round <= long { round } else { s };
                (half - off.abs()).min(s - start).min(long - s)
            }
            Shape::Wedge { at, way, long, half } => {
                let d = out(at);
                let off = toward(at, dir).map_or(0.0, |to| to.dot(way).clamp(-1.0, 1.0).acos());
                (long - d).min((half - off) * d)
            }
            Shape::Wave { at, r, deep, .. } => deep * 0.5 - (out(at) - r).abs(),
            Shape::Outside { at, r } => out(at) - r,
            Shape::Light { at, lamp, way, start, long, half } => {
                let (s, off) = along(at, way, dir, radius);
                let beam = (half - off.abs()).min(s - start).min(long - s);
                if beam > 0.0 && ground.shade(at, lamp, dir) { -1.0 } else { beam }
            }
            Shape::Flood { at, way, half, long } => {
                let (s, off) = along(at, way, dir, radius);
                -(half - off.abs()).min(s + 0.6).min(long - s)
            }
        }
    }

    /// Which way out of its middle `dir` is thrown.
    pub fn outward(&self, dir: Vec3) -> Vec3 {
        let from = match *self {
            Shape::Disc { at, .. } | Shape::Wedge { at, .. } | Shape::Wave { at, .. } | Shape::Light { at, .. } | Shape::Flood { at, .. } => at,
            Shape::Outside { at, .. } => return (at - dir * at.dot(dir)).normalize_or_zero(),
            // (off the side of it: a slap sends you flying across)
            Shape::Stripe { from, way, .. } => {
                let side = way.cross(from).normalize_or(Vec3::X);
                let side = if dir.dot(side) < 0.0 { -side } else { side };
                return (side + way * 0.35 - dir * (side + way * 0.35).dot(dir)).normalize_or_zero();
            }
        };
        (dir - from * dir.dot(from)).try_normalize().unwrap_or_else(|| sphere::tangent_frame(dir).0)
    }

    /// The middle of it, for whoever wants to know what is near.
    pub fn middle(&self, radius: f32) -> Vec3 {
        match *self {
            Shape::Stripe { from, way, start, long, .. } | Shape::Light { at: from, way, start, long, .. } => {
                sphere::offset_dir(from, way, (start + long) * 0.5, radius)
            }
            Shape::Disc { at, .. } | Shape::Wedge { at, .. } | Shape::Wave { at, .. } | Shape::Outside { at, .. } | Shape::Flood { at, .. } => at,
        }
    }

    /// Nothing further than this from its middle is in it (`Outside` and `Flood` are everywhere).
    pub fn reach(&self) -> f32 {
        match *self {
            Shape::Disc { r, .. } => r,
            Shape::Wedge { long, .. } => long,
            Shape::Stripe { start, long, half, .. } | Shape::Light { start, long, half, .. } => (long - start) * 0.5 + half,
            Shape::Wave { r, deep, .. } => r + deep,
            Shape::Outside { r, .. } => r + 30.0,
            Shape::Flood { .. } => 40.0,
        }
    }
}

/// Rules-check: a shape is what it says it is, all round it, on a world of any size; and a hill
/// is dark on the far side of the lamp, and nowhere else.
pub fn self_check() -> Result<(), String> {
    use crate::content::planets::PlanetKind;
    for kind in PlanetKind::ALL {
        let planet = CurrentPlanet::from_kind(kind);
        let ground = Ground::bare(&planet);
        let r = planet.radius;
        for at in sphere::fib_sphere(24) {
            let (x, z) = sphere::tangent_frame(at);
            let spot = |s: f32, off: f32| {
                let on = sphere::offset_dir(at, x, s, r);
                (on * (off / r).cos() + x.cross(at) * (off / r).sin()).normalize()
            };
            let disc = Shape::Disc { at, r: 5.0, hole: 2.0 };
            for (away, want) in [(1.0, -1.0), (3.0, 1.0), (4.5, 0.5), (6.0, -1.0)] {
                for a in [0.0f32, 1.0, 2.5, 4.0] {
                    let d = disc.depth(sphere::offset_dir(at, x * a.cos() + z * a.sin(), away, r), ground);
                    if (d - want).abs() > 0.03 {
                        return Err(format!("{kind:?}: {away} m out of a ring is {d:.2} m into it, not {want}"));
                    }
                }
            }
            let stripe = Shape::Stripe { from: at, way: x, start: 1.0, long: 9.0, half: 1.5 };
            for (s, off, want) in [(5.0, 0.0, 1.5), (5.0, 1.0, 0.5), (5.0, -2.0, -0.5), (0.5, 0.0, -0.5), (8.5, 0.0, 0.5), (10.0, 0.0, -1.0)] {
                let d = stripe.depth(spot(s, off), ground);
                if (d - want).abs() > 0.05 {
                    return Err(format!("{kind:?}: {s} m along and {off} m beside a stripe is {d:.2} m into it, not {want}"));
                }
            }
            let wedge = Shape::Wedge { at, way: x, long: 10.0, half: 0.5 };
            if wedge.depth(spot(6.0, 0.0), ground) < 2.9 || wedge.depth(spot(-6.0, 0.0), ground) > 0.0 || wedge.depth(spot(6.0, 4.5), ground) > 0.0 {
                return Err(format!("{kind:?}: a wedge is not in front of whoever it belongs to"));
            }
            let flood = Shape::Flood { at, way: x, half: 2.0, long: 12.0 };
            if flood.depth(spot(6.0, 0.5), ground) > 0.0 || flood.depth(spot(-4.0, 0.0), ground) < 0.0 || flood.depth(spot(6.0, 3.0), ground) < 0.0 {
                return Err(format!("{kind:?}: the only shade in the flood is not the one behind him"));
            }
            // what his hands are told: how soon it lands on him, and nothing about what will not
            let (blow, wave) = (Threat::once(disc, 0.3, 1.0), Threat::during(Shape::Wave { at, r: 4.0, deep: 1.0, pace: 10.0 }).high(1.0));
            let told = [blow.lands_on(spot(3.0, 0.0), 0.0, ground), blow.lands_on(spot(1.0, 0.0), 0.0, ground), blow.lands_on(spot(3.0, 0.0), 3.5, ground), Threat::during(disc).lands_on(spot(3.0, 0.0), 0.0, ground)];
            let far = [6.5, 4.0, 2.0].map(|s| wave.lands_on(spot(s, 0.0), 0.0, ground));
            if told != [Some(0.3), None, None, None] || far[1..] != [None, None] || far[0].is_none_or(|t| (t - 0.2).abs() > 0.02) || wave.lands_on(spot(6.5, 0.0), 1.5, ground).is_some() {
                return Err(format!("{kind:?}: his hands are told {told:?} of a blow and {far:?} of what comes along the ground"));
            }
        }
        // a rock three metres high: dark behind it, light in front of it and to the side
        let at = Vec3::Y;
        let (x, _) = sphere::tangent_frame(at);
        let level = |dir: Vec3| planet.surface(dir) - planet.surface(at);
        let Some(way) = (0..64).map(|i| Quat::from_axis_angle(at, i as f32 * 0.1) * x).find(|w| {
            (1..24).all(|s| level(sphere::offset_dir(at, *w, s as f32, r)).abs() < 1.2)
        }) else {
            continue;
        };
        let rock = [PropCollider { dir: sphere::offset_dir(at, way, 10.0, r), radius: 1.5, height: 3.5 }];
        let with = Ground { planet: &planet, rocks: &rock };
        let far = |s: f32| sphere::offset_dir(at, way, s, r);
        if !with.shade(at, 4.5, far(13.0)) || with.shade(at, 4.5, far(7.0)) || ground.shade(at, 4.5, far(7.0)) {
            return Err(format!("{kind:?}: it is not dark behind a rock, or it is dark in front of it"));
        }
    }
    Ok(())
}
