//! Where everything on BRRRR-9 is: the two rinks, the lips somebody's plough left, the snow. Pure
//! functions of a direction, the same on every machine and for whoever asks: the ground under his
//! boots, the paint on it, whoever stands furniture up, and the machine that looks after it all.

use super::RADIUS;
use crate::sphere::{arc_dist, fib_sphere, hills_n, offset_dir, tangent_frame};
use bevy::prelude::*;
use std::sync::OnceLock;

/// Half a rink, along and across, and how round its corners are (m).
pub const HALF: Vec2 = Vec2::new(21.0, 11.0);
const CORNER: f32 = 9.0;
/// The kerb round it, that he can slide along, stands this far outside the ice.
pub const KERB: f32 = 0.45;
/// How far a goal's mouth is from the middle, and half as wide as it is.
pub const GOAL_AT: f32 = 16.5;
pub const GOAL_HALF: f32 = 2.7;
/// Snow round the spot where he comes down, and round the door: somewhere to stand up on (m).
pub const TRODDEN: f32 = 7.0;
/// Snow thrown up against the outside of the kerb, from here to there (m from the ice).
const BANK: (f32, f32) = (0.9, 3.6);
/// A lip: how wide, how high.
pub const LIP: (f32, f32) = (4.4, 1.9);

/// A sheet somebody marked out: its middle, the long way, and square to that (to the left of it).
#[derive(Clone, Copy, Debug)]
pub struct Rink {
    pub mid: Vec3,
    pub along: Vec3,
    pub across: Vec3,
}

impl Rink {
    fn new(mid: Vec3, along: Vec3) -> Self {
        let along = (along - mid * along.dot(mid)).normalize();
        Self { mid, along, across: mid.cross(along) }
    }

    /// Metres along and across from its middle.
    pub fn at(&self, d: Vec3) -> Option<Vec2> {
        let up = d.dot(self.mid);
        (up > 0.5).then(|| Vec2::new(d.dot(self.along), d.dot(self.across)) * RADIUS / up)
    }

    pub fn spot(&self, q: Vec2) -> Vec3 {
        (self.mid + (self.along * q.x + self.across * q.y) / RADIUS).normalize()
    }

    /// Metres outside its edge (inside: less than nothing).
    pub fn off(&self, d: Vec3) -> f32 {
        let Some(q) = self.at(d) else { return 99.0 };
        let v = q.abs() - (HALF - CORNER);
        v.max(Vec2::ZERO).length() + v.x.max(v.y).min(0.0) - CORNER
    }
}

/// The one he comes down beside, and the one on the far side.
pub fn rinks() -> &'static [Rink; 2] {
    static R: OnceLock<[Rink; 2]> = OnceLock::new();
    R.get_or_init(|| {
        let front = Rink::new(offset_dir(Vec3::Y, Vec3::NEG_Z, 29.0, RADIUS), Vec3::X);
        let way = Vec3::new(-0.74, 0.0, 0.67).normalize();
        let far = offset_dir(Vec3::Y, way, 122.0, RADIUS);
        [front, Rink::new(far, Vec3::new(0.3, 0.7, 0.6))]
    })
}

/// Every goal there is: where the middle of its mouth is, and the way out of it.
pub fn goals() -> [(Vec3, Vec3); 4] {
    let mut out = [(Vec3::Y, Vec3::X); 4];
    for (i, r) in rinks().iter().enumerate() {
        for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
            let at = r.spot(Vec2::new(GOAL_AT * s, 0.0));
            let out_of = -r.along * s;
            out[i * 2 + k] = (at, (out_of - at * out_of.dot(at)).normalize());
        }
    }
    out
}

/// Metres outside the nearest rink.
pub fn off_the_rinks(d: Vec3) -> f32 {
    rinks().iter().map(|r| r.off(d)).fold(99.0, f32::min)
}

/// Whether this bit of the edge of the first rink is where he walks in: no bank, no kerb.
fn gate(d: Vec3) -> bool {
    let r = &rinks()[0];
    r.at(d).is_some_and(|q| q.x.abs() < 8.0 && (q.y + HALF.y).abs() < 7.0)
}

/// The kerbs, as lines to slide along: once round each, from one side of the gate to the other.
pub fn kerbs(step: f32) -> Vec<Vec<Vec3>> {
    let mut out = Vec::new();
    for r in rinks() {
        // walk round the outline of it
        let (c, flat) = (CORNER + KERB, HALF - CORNER);
        let quarter = c * std::f32::consts::FRAC_PI_2;
        let sides = [2.0 * flat.x, quarter, 2.0 * flat.y, quarter, 2.0 * flat.x, quarter, 2.0 * flat.y, quarter];
        let total: f32 = sides.iter().sum();
        let n = (total / step).floor() as usize;
        let point = |mut s: f32| -> Vec2 {
            // (from the middle of the side he comes in by)
            s = (s + flat.x).rem_euclid(total);
            for (i, len) in sides.iter().enumerate() {
                if s <= *len {
                    let turn = (i / 2) as f32 * std::f32::consts::FRAC_PI_2;
                    let (sin, cos) = turn.sin_cos();
                    // the side `i / 2` runs from its corner round to the next
                    let half = if i / 2 % 2 == 0 { flat } else { Vec2::new(flat.y, flat.x) };
                    let q = if i % 2 == 0 {
                        Vec2::new(half.x - s, half.y + c)
                    } else {
                        let a = s / c;
                        Vec2::new(-half.x - c * a.sin(), half.y + c * a.cos())
                    };
                    return -Vec2::new(q.x * cos - q.y * sin, q.x * sin + q.y * cos);
                }
                s -= len;
            }
            Vec2::ZERO
        };
        let mut line = Vec::new();
        for i in 0..=n {
            let d = r.spot(point(i as f32 * total / n as f32));
            if gate(d) {
                if line.len() > 2 {
                    out.push(std::mem::take(&mut line));
                }
                line.clear();
            } else {
                line.push(d);
            }
        }
        if line.len() > 2 {
            out.push(line);
        }
    }
    out
}

/// The lips: where, and the way he comes up them.
pub fn lips() -> &'static [(Vec3, Vec3)] {
    static L: OnceLock<Vec<(Vec3, Vec3)>> = OnceLock::new();
    L.get_or_init(|| {
        let mut out: Vec<(Vec3, Vec3)> = Vec::new();
        for (i, d) in fib_sphere(71).enumerate() {
            let clear = arc_dist(d, Vec3::Y, RADIUS) > 17.0
                && arc_dist(d, Vec3::NEG_Y, RADIUS) > 20.0
                && off_the_rinks(d) > LIP.0 + 8.0
                && out.iter().all(|(o, _)| arc_dist(*o, d, RADIUS) > 30.0);
            if clear && out.len() < 9 {
                let (t, b) = tangent_frame(d);
                let a = i as f32 * 2.4;
                out.push((d, t * a.cos() + b * a.sin()));
            }
        }
        out
    })
}

/// How far up a lip a spot is, from its edge inwards (m; less than nothing: not on one).
fn on_a_lip(d: Vec3) -> f32 {
    let run = LIP.0 + LIP.1 / 0.30;
    lips()
        .iter()
        .map(|(at, up)| {
            let q = (d - *at) * RADIUS;
            // the block, and the long way up to it
            let (x, y) = (-q.dot(*up), q.dot(at.cross(*up)));
            let long = if x > 0.0 { run } else { LIP.0 };
            LIP.0 * 1.05 * (1.0 - Vec2::new(x / long * 1.05, y / LIP.0).length())
        })
        .fold(-9.0, f32::max)
}

/// How deep in the snow a spot is: over nought, he walks. (In something like metres near the
/// edge, so that whoever draws it can draw the edge sharp.)
pub fn snow(d: Vec3) -> f32 {
    let drifts = (hills_n(d, 4242, 9) * 0.72 + hills_n(d, 4243, 19) * 0.28) * 9.0 - 1.35;
    let home = TRODDEN - (1.0 - d.y.abs()).max(0.0).sqrt() * std::f32::consts::SQRT_2 * RADIUS;
    let off = off_the_rinks(d);
    // (the way in is swept: it is ice from his boots to the first line)
    let bank = if gate(d) { -9.0 } else { ((BANK.1 - BANK.0) * 0.5 - (off - (BANK.0 + BANK.1) * 0.5).abs()) * 1.2 };
    drifts.min(-1.0 - on_a_lip(d)).min(off - 2.0).max(bank).max(home)
}

/// The paint's tone there (`ground/bake.rs`): snow from a half up, and the ice in its own three;
/// what the wind has polished up into a lip is the palest of them.
pub fn tone(d: Vec3) -> f32 {
    let deep = snow(d);
    if deep > 0.0 {
        return 0.5 + (deep * 0.25).min(0.4);
    }
    let lip = on_a_lip(d);
    if lip > 0.0 { 0.40 + (lip * 0.02).min(0.06) } else { 0.5 - (-deep * 0.12).min(0.42) }
}

// ---- what is frozen in, further down

/// Things that went through before anybody looked after this ice: what, where, how long (m).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deep {
    Fish,
    Whale,
    Hand,
    Rocket,
    Skater,
}

/// How many metres either side of an outline the paint can tell apart.
pub const DEEP_SPAN: f32 = 3.0;

fn frozen() -> &'static [(Deep, Vec3, Vec3, f32)] {
    static F: OnceLock<Vec<(Deep, Vec3, Vec3, f32)>> = OnceLock::new();
    F.get_or_init(|| {
        let [front, far] = rinks();
        // the first one he sees is under the rink he comes down beside, and it is longer than it
        let mut out = vec![
            (Deep::Whale, front.spot(Vec2::new(1.5, 1.0)), front.along, 30.0),
            (Deep::Hand, far.spot(Vec2::new(-4.0, 0.0)), far.along, 17.0),
        ];
        let sorts = [(Deep::Fish, 9.0), (Deep::Rocket, 19.0), (Deep::Skater, 11.0), (Deep::Fish, 14.0), (Deep::Whale, 24.0), (Deep::Hand, 13.0)];
        for (i, d) in fib_sphere(53).enumerate() {
            let (what, long) = sorts[(out.len() + 4) % sorts.len()];
            if arc_dist(d, Vec3::Y, RADIUS) > 16.0 && snow(d) < -1.0 && out.iter().all(|o| arc_dist(o.1, d, RADIUS) > (o.3 + long) * 0.5 + 6.0) {
                let (t, b) = tangent_frame(d);
                let a = i as f32 * 1.7;
                out.push((what, d, t * a.cos() + b * a.sin(), long));
            }
        }
        out
    })
}

/// Metres outside an ellipse, near enough.
fn oval(p: Vec2, mid: Vec2, half: Vec2) -> f32 {
    let q = (p - mid) / half;
    let l = q.length();
    (l - 1.0) * half.min_element() * (0.5 + 0.5 * (half.max_element() / half.min_element()).min(2.0)).recip().max(0.6)
}

/// Metres outside a stroke from `a` to `b`, so thick at one end and so thick at the other.
fn stroke(p: Vec2, a: Vec2, b: Vec2, ra: f32, rb: f32) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
    (p - a - ab * t).length() - (ra + (rb - ra) * t)
}

/// An outline, one long, seen from above: x along, y across.
fn outline(what: Deep, p: Vec2) -> f32 {
    let v = Vec2::new;
    match what {
        Deep::Fish => {
            let body = oval(p, v(0.08, 0.0), v(0.36, 0.13));
            let tail = stroke(p, v(-0.27, 0.0), v(-0.46, 0.13), 0.02, 0.045).min(stroke(p, v(-0.27, 0.0), v(-0.46, -0.13), 0.02, 0.045));
            let fin = stroke(p, v(0.08, 0.10), v(-0.06, 0.21), 0.05, 0.015).min(stroke(p, v(0.05, -0.10), v(-0.04, -0.17), 0.04, 0.012));
            // (a hole where its eye was)
            body.min(tail).min(fin).max(0.028 - (p - v(0.32, 0.03)).length())
        }
        Deep::Whale => {
            let body = stroke(p, v(0.26, 0.0), v(-0.30, 0.0), 0.150, 0.025).min(oval(p, v(0.30, 0.0), v(0.20, 0.135)));
            let fluke = stroke(p, v(-0.32, 0.0), v(-0.47, 0.17), 0.028, 0.018).min(stroke(p, v(-0.32, 0.0), v(-0.47, -0.17), 0.028, 0.018));
            let arms = stroke(p, v(0.16, 0.11), v(0.0, 0.29), 0.042, 0.016).min(stroke(p, v(0.16, -0.11), v(0.0, -0.29), 0.042, 0.016));
            body.min(fluke).min(arms)
        }
        // five fingers, and nobody on the end of them
        Deep::Hand => {
            let palm = oval(p, v(-0.10, 0.0), v(0.20, 0.17));
            let mut all = palm.min(stroke(p, v(-0.20, 0.0), v(-0.48, 0.02), 0.10, 0.085));
            for (y, to, len) in [(-0.13, -0.20, 0.30), (-0.05, -0.07, 0.39), (0.04, 0.05, 0.40), (0.12, 0.17, 0.33)] {
                all = all.min(stroke(p, v(0.02, y), v(len + 0.06, to), 0.040, 0.028));
            }
            all.min(stroke(p, v(-0.12, 0.13), v(0.10, 0.33), 0.05, 0.034))
        }
        Deep::Rocket => {
            let body = stroke(p, v(0.30, 0.0), v(-0.32, 0.0), 0.055, 0.078);
            let nose = stroke(p, v(0.30, 0.0), v(0.48, 0.0), 0.055, 0.004);
            let fins = stroke(p, v(-0.18, 0.06), v(-0.42, 0.20), 0.05, 0.02).min(stroke(p, v(-0.18, -0.06), v(-0.42, -0.20), 0.05, 0.02));
            body.min(nose).min(fins).max(0.030 - (p - v(0.14, 0.0)).length()).max(0.030 - (p - v(-0.02, 0.0)).length())
        }
        // somebody who was good at this
        Deep::Skater => {
            let head = (p - v(0.38, 0.04)).length() - 0.065;
            let body = stroke(p, v(0.27, 0.02), v(0.02, 0.0), 0.075, 0.060);
            let legs = stroke(p, v(0.0, 0.02), v(-0.42, 0.08), 0.045, 0.030).min(stroke(p, v(0.0, -0.02), v(-0.12, -0.30), 0.045, 0.028)).min(stroke(p, v(-0.12, -0.30), v(-0.33, -0.36), 0.030, 0.026));
            let arms = stroke(p, v(0.24, 0.05), v(0.20, 0.36), 0.034, 0.022).min(stroke(p, v(0.24, -0.02), v(0.30, -0.34), 0.034, 0.022));
            head.min(body).min(legs).min(arms)
        }
    }
}

/// What the paint has for whatever is frozen in under a spot: a half on its outline, more inside.
pub fn deep(d: Vec3) -> f32 {
    let off = frozen()
        .iter()
        .filter(|(_, at, ..)| at.dot(d) > 0.9)
        .map(|(what, at, way, long)| {
            let q = (d - *at * d.dot(*at)) * RADIUS;
            outline(*what, Vec2::new(q.dot(*way), q.dot(at.cross(*way))) / *long) * *long
        })
        .fold(DEEP_SPAN, f32::min);
    0.5 - off / DEEP_SPAN * 0.5
}

pub fn self_check() -> Result<(), String> {
    for (i, r) in rinks().iter().enumerate() {
        for (what, at, clear) in [("where he lands", Vec3::Y, TRODDEN), ("the door", crate::door::stands(crate::content::planets::PlanetKind::Brrrr9), crate::door::step(RADIUS))] {
            if r.off(at) < clear {
                return Err(format!("rink {i} is {:.1} m from {what}", r.off(at)));
            }
        }
        if snow(r.mid) > 0.0 || snow(r.spot(Vec2::new(GOAL_AT, 0.0))) > 0.0 {
            return Err(format!("there is snow on rink {i}"));
        }
        let q = Vec2::new(7.0, -4.0);
        if r.at(r.spot(q)).is_none_or(|p| (p - q).length() > 0.01) {
            return Err("a rink does not know where it is".into());
        }
    }
    let kerbs = kerbs(1.5);
    for k in &kerbs {
        if k.windows(2).any(|w| !(0.9..2.2).contains(&arc_dist(w[0], w[1], RADIUS))) || k.iter().any(|d| (off_the_rinks(*d) - KERB).abs() > 0.3) {
            return Err("a kerb does not go round its rink".into());
        }
    }
    if kerbs.iter().map(Vec::len).max() < Some(30) || lips().len() < 7 || frozen().len() < 9 {
        return Err(format!("{} kerbs, {} lips and {} things in the ice", kerbs.len(), lips().len(), frozen().len()));
    }
    // more of it is ice than snow, and there is always some of both near by
    let n = 4000;
    let white = fib_sphere(n).filter(|d| snow(*d) > 0.0).count() as f32 / n as f32;
    if !(0.15..0.40).contains(&white) {
        return Err(format!("{:.0}% of BRRRR-9 is under snow", white * 100.0));
    }
    Ok(())
}
