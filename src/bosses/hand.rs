//! THE HAND, Pebble: a white space glove, forty metres long. Somebody lost it out of a hatch, long ago, and
//! it has been looking for the rest of him ever since. It picks up everything it finds, to see.
//!
//! It is bigger than the world it plays with, and every fight with it is another way to be small. What can be
//! hit of it is what it feels with: five yellow fingertips ([`Part`]s of it; it has no body of its own that
//! anything could aim at).
//!
//! 1. *Marbles.* It stands on its fingertips, flicks two or three marbles as big as sheds at him, and each
//!    goes twice round the world down a lane that was painted before it came. In between it walks about, and
//!    drums on whoever stands near.
//! 2. *Between finger and thumb.* They come down on opposite sides of the world, and it holds the world up to
//!    the light and turns it. What turns, as far as he can see, is the sun, the sky and every shadow
//!    (`RunState::spun`). Every four beats it squeezes: a ring from each side, and they meet half way.
//! 3. *The fist.* It closes. Every finger takes its own share, and has had enough when it has had that: then
//!    it flies open, and the light falls in.
//! 4. Nothing is left of the fight, and the world lies on an open palm. It has no eyes, but it is looking.
//!    Then it goes, and comes up over the horizon once more, and waves.
//!
//! Where every piece of it is, is `pose`; the last of it is `farewell`.

pub mod farewell;
pub(super) mod noise;
pub mod pose;
pub mod show;

use super::arena::{Arena, Me, Soul};
use super::*;
use crate::content::enemies::BossKind::TheHand;
pub use pose::{ease, span, Floor, Pose};
use std::f32::consts::{PI, TAU};

// ─── the table ──────────────────────────────────────────────────────────────

/// The blow, after it was announced: five fingertips, all at once.
pub const STROKE: f32 = 2.4;
/// Seconds into the second fight: finger and thumb come down.
pub const PINCHES: f32 = 1.75;
/// ...and into the third: it is dark.
pub const SHUTS: f32 = 1.9;

const DRUM: Move = m(Does::Drum, TAPS, 0.45, 1.55);
const CREEP: Move = m(Does::Creep, 0.0, 2.2, 0.0);
const fn flick(many: usize) -> Move {
    m(Does::Flick, 1.6, rolls(many), 1.8)
}
const fn press() -> Move {
    m(Does::Press, 1.20, 0.30, 2.7)
}

pub const PHASES: [Phase; 4] = [
    Phase { name: "MARBLES", until: 0.66, enter: 4.0, moves: &[CREEP, flick(2), DRUM, CREEP, DRUM, flick(3), DRUM], round: 7 },
    Phase {
        name: "BETWEEN FINGER AND THUMB",
        until: 0.33,
        enter: 2.9,
        moves: &[m(Does::Squeeze, 1.80, CROSSES, 0.9), m(Does::Squeeze, 1.80, CROSSES, 0.9), m(Does::Squeeze, 1.80, CROSSES + AGAIN, 0.9)],
        round: 3,
    },
    // (a finger to a move, his thumb last: `begin` leaves out whoever has had enough)
    Phase { name: "THE FIST", until: 0.004, enter: 2.9, moves: &[press(), press(), press(), press(), press()], round: 5 },
    // (it says nothing)
    Phase { name: "", until: 0.0, enter: 1.6, moves: &[m(Does::Farewell, 0.0, farewell::LASTS - 1.6, 1.0)], round: 1 },
];

// ─── marbles ────────────────────────────────────────────────────────────────

/// As big as a shed, and this fast.
pub const MARBLE: f32 = 2.1;
const PACE: f32 = 24.0;
/// Where one lies to be flicked, metres ahead of the middle of the hand; how many seconds one goes after
/// another; how far round they come; how wide apart their lanes leave (radians), two of them and three.
const LIES: f32 = 14.6;
const AFTER: f32 = 0.24;
const LAPS: f32 = 2.0;
const FANS: [f32; 2] = [0.42, 0.40];
/// The world they were measured on.
const WORLD: f32 = 20.0;

const fn rolls(many: usize) -> f32 {
    LAPS * 2.0 * PI * WORLD / PACE - 0.4 + AFTER * (many as f32 - 1.0)
}

/// Which way they go: how many there are, and which side of the middle the first one is on.
fn lanes(f: &Fight) -> (usize, f32) {
    let many = if f.at == 1 { 2 } else { 3 };
    (many, if f.n & 1 == 0 { 1.0 } else { -1.0 })
}

#[derive(Clone, Copy, Debug)]
pub struct Marble {
    /// Which finger it belongs to (1 to 3), and when that flicks it, from the beginning of the strike.
    pub finger: usize,
    pub goes: f32,
    /// Where it leaves the hand's place, and where it is now: on the ground, and which way.
    pub heading: Vec3,
    pub dir: Vec3,
    pub way: Vec3,
    /// Metres it is over the ground, and has rolled.
    pub high: f32,
    pub rolled: f32,
    /// It is on its way, and whoever is in it feels it.
    pub loose: bool,
}

/// Seconds since the strike of a flick began (before it: less than nothing), if there are marbles about.
fn flicked(f: &Fight) -> Option<f32> {
    if f.phase != 0 || f.step == Step::Enter || f.does(TheHand) != Does::Flick {
        return None;
    }
    let mv = f.doing(TheHand);
    Some(match f.step {
        Step::Warn => f.t - mv.warn,
        Step::Strike => f.t,
        _ => mv.strike + f.t,
    })
}

/// Every marble there is: they drop out of the sky in front of its fingers, go twice round, and at the end
/// of that simply go straight on. The world is round, and they are not.
pub fn marbles(f: &Fight, radius: f32) -> impl Iterator<Item = Marble> {
    let t = flicked(f);
    let (many, side) = lanes(f);
    let (from, warn, strike) = (f.mark, f.doing(TheHand).warn, f.doing(TheHand).strike);
    let straight = toward(from, f.aim).unwrap_or(f.way);
    (0..many).filter_map(move |i| {
        let t = t?;
        // (two of them: one at him, and one to the side)
        let off = if many == 2 { [0.0, FANS[0] * side][i] } else { (i as f32 - 1.0) * FANS[1] };
        let heading = Quat::from_axis_angle(from, -off) * straight;
        let goes = i as f32 * AFTER;
        let rolls = (t - goes).max(0.0);
        let round = rolls.min(strike - goes) * PACE;
        let (dir, way) = walked(from, heading, LIES + round, radius);
        // out of the sky, one after the other, and one bounce
        let fell = t + warn - 0.10 - 0.13 * i as f32;
        let high = match fell {
            a if a < 0.0 => 60.0,
            a if a < 0.40 => 60.0 * (1.0 - (a / 0.40).powi(2)),
            a if a < 0.72 => 1.5 * (1.0 - ((a - 0.56) / 0.16).powi(2)),
            _ => 0.0,
        };
        // off the world: along the tangent it was on
        let gone = (rolls - (strike - goes)).max(0.0) * PACE;
        let (dir, way, high) = if gone > 0.0 {
            let on = dir * radius + way * gone;
            let up = on.normalize();
            (up, flat(way, up), on.length() - radius)
        } else {
            (dir, way, high)
        };
        Some(Marble { finger: 1 + i, goes, heading, dir, way, high, rolled: LIES + round + gone, loose: t > goes && gone <= 0.0 })
    })
}

// ─── drumming ───────────────────────────────────────────────────────────────

/// Its four fingers over him, for so long; then down they come, one after another.
const TAPS: f32 = 1.05;
const RIPPLE: f32 = 0.10;
const TAP_R: f32 = 2.35;
/// ...and there they stay, for that long.
const LEANS: f32 = 1.35;
/// How far to the side of the middle of it each of them comes down, and how far ahead.
const ROW: [(f32, f32); 5] = [(0.0, 0.0), (-4.5, -0.4), (-1.5, 0.5), (1.5, 0.3), (4.4, -0.8)];
/// While its marbles are out, it drums as well: so many seconds after they went.
const MEANWHILE: [f32; 3] = [2.2, 5.0, 7.7];

/// Seconds since it lifted its fingers over `Fight::spot`.
pub fn drums(f: &Fight) -> Option<f32> {
    if f.phase != 0 || f.step == Step::Enter || f.spot == Vec3::ZERO {
        return None;
    }
    let mv = f.doing(TheHand);
    match (mv.does, f.step) {
        (Does::Drum, Step::Warn) => Some(f.t),
        (Does::Drum, Step::Strike) => Some(mv.warn + f.t),
        (Does::Drum, _) => Some(mv.warn + mv.strike + f.t),
        (Does::Flick, Step::Strike) => MEANWHILE.iter().map(|at| f.t - at).find(|t| (0.0..TAPS + LEANS + 0.8).contains(t)),
        _ => None,
    }
}

/// When that finger comes down, and where.
fn taps(i: usize) -> f32 {
    TAPS + (i as f32 - 1.0) * RIPPLE
}

pub fn tapped(f: &Fight, i: usize, radius: f32) -> Vec3 {
    let way = toward(f.spot, f.spot * 2.0 - f.mark).unwrap_or_else(|| flat(f.way, f.spot));
    pose::beside(f.spot, if way.dot(f.way) < 0.0 { -way } else { way }, ROW[i], radius)
}

// ─── between finger and thumb ───────────────────────────────────────────────

/// Every so often it says that it will, and then it does.
pub const BEATS: f32 = 0.60;
/// What runs out from either end: how fast, how much of it there is, how high it is; how long it takes to
/// the other end; and how much later there is a second one.
const RING: (f32, f32, f32) = (16.5, 1.5, 1.15);
const CROSSES: f32 = 3.5;
const AGAIN: f32 = 1.2;
/// Whoever stands at the foot of a fingertip when it does is under it.
const FOOT: f32 = 6.6;
/// How far it turns the world every time (radians).
const TURNS: f32 = 1.25;

/// How far its two fingertips are in, in metres.
fn pressing(f: &Fight) -> f32 {
    if f.phase != 1 {
        return 0.0;
    }
    match f.step {
        // it comes down, and gets hold of it
        Step::Enter => 0.5 * knocks(f.t - PINCHES, 7.0),
        // creak. Creak. Creak.
        Step::Warn => {
            let k = f.t / BEATS;
            0.16 * k.floor() + 0.16 * ease((k.fract() / 0.22).min(1.0)) - 0.10
        }
        Step::Strike => 0.45 + 1.0 * knocks(f.t, 2.4) + if f.whole(TheHand) > CROSSES + 0.1 { 0.8 * knocks(f.t - AGAIN, 2.4) } else { 0.0 },
        Step::Rest => 0.45 * (1.0 - ease(f.t / 0.7)),
    }
}

fn knocks(t: f32, rate: f32) -> f32 {
    if t < 0.0 { 0.0 } else { (-rate * t).exp() }
}

/// How far the world has been turned under the sun by now (radians): `was` when this step began. (He stands
/// still. So it is the sun that goes round, and every shadow with it.)
pub fn spun(f: &Fight, above: f32) -> f32 {
    match (f.phase, f.step) {
        (1, Step::Strike | Step::Rest) => {
            let mv = f.doing(TheHand);
            let t = if f.step == Step::Strike { f.t } else { mv.strike + f.t };
            f.extra + TURNS * ease((t - 0.25) / (mv.strike + mv.rest - 0.35))
        }
        // (it shuts, and what light there is comes from straight above)
        (2, Step::Enter) => f.extra + above * ease(f.t / SHUTS),
        _ => f.extra,
    }
}

// ─── the fist ───────────────────────────────────────────────────────────────

/// What one finger comes down on.
const PRESS_R: f32 = 3.6;
/// How far from the middle of what is left of the sky one of them reaches.
const REACHES: f32 = 15.5;
/// How far north of that he may go, how far south and how far to either side, before all of it comes along;
/// and how fast. (To its fingertips, that is: they do not run away from whoever has got to one.)
const ROOM: (f32, f32, f32) = (17.0, 5.0, 14.0);
const FOLLOWS: f32 = 5.2;
/// Which finger the move is for (his thumb is 0, and last).
pub fn finger(f: &Fight) -> usize {
    [1, 2, 3, 4, 0][(f.at as usize).min(4)]
}

/// Has that finger had enough?
pub fn is_out(f: &Fight, i: usize) -> bool {
    f.out >> i & 1 == 1
}

/// How many have.
pub fn outs(f: &Fight) -> u32 {
    (f.out & 31).count_ones()
}

/// The share of its health at which the next finger has had enough.
fn next_out(f: &Fight) -> f32 {
    let (from, to) = (PHASES[1].until, PHASES[2].until);
    from - (from - to) * (outs(f) + 1) as f32 / 5.0
}

/// How far open that finger is, 0 to 1: the last of them is only just letting go.
fn open(f: &Fight, i: usize) -> f32 {
    match is_out(f, i) {
        true if i == f.who as usize => ease((f.clock - f.when) / 0.45),
        yes => f32::from(yes),
    }
}

/// How far it is to shut: all day long, a little further.
fn closing(f: &Fight) -> f32 {
    if f.phase == 2 { (f.clock - f.began - SHUTS).max(0.0) / 34.0 } else { 0.0 }.min(1.0)
}

/// How much of the sky is gone, 0 to 1.
pub fn dark(f: &Fight) -> f32 {
    let left = |f: &Fight| 1.0 - 0.19 * outs(f) as f32;
    match f.phase {
        // (it comes between him and what light there is)
        0 if f.step == Step::Enter => 0.46 * span(f.t, 0.3, STROKE * 0.62) * (1.0 - span(f.t, STROKE, STROKE + 0.8)),
        1 if f.step == Step::Enter => 0.35 * span(f.t, PINCHES - 0.5, PINCHES) * (1.0 - 0.5 * span(f.t, PINCHES + 0.3, 2.9)),
        1 => 0.17,
        2 if f.step == Step::Enter => 0.17 + 0.83 * span(f.t, 0.5, SHUTS),
        2 => left(f),
        3 => left(f) * (1.0 - ease(farewell::clock(f) / 0.6)).max(0.0),
        _ => 0.0,
    }
}

// ─── where it is ────────────────────────────────────────────────────────────

/// The ends of the world it takes hold of are the ends of the axis its sun goes round.
pub fn axis() -> Vec3 {
    crate::worlds::pebble::glass::sun_axis()
}

/// All of it, now. (`walked` is `Fight::extra` in the first fight.)
pub fn pose(f: &Fight, dir: Vec3, now: f32, radius: f32, floor: Floor) -> Pose {
    match f.phase {
        0 => marble_hand(f, dir, now, radius, floor),
        1 => {
            let hold = pose::grip(axis(), f.mark, pressing(f), radius, now);
            if f.step != Step::Enter {
                return hold;
            }
            // off with it, out of the picture; and there it is again, over everything
            if f.t < 0.95 {
                let k = (f.t / 0.95).powi(2);
                return pose::crawl(dir, flat(f.way, dir), f.extra, 0.0, 1.6 * span(f.t, 0.0, 0.22) * (1.0 - span(f.t, 0.22, 0.4)), now, radius, floor).moved(dir * 90.0 * k);
            }
            let out = 1.0 - ((f.t - 0.95) / (PINCHES - 0.95)).clamp(0.0, 1.0).powi(3);
            let mut p = hold;
            let far = (p.at.normalize_or(Vec3::Y) * 0.9 + f.mark * 0.4) * 60.0 * out;
            p = p.moved(far);
            // (its finger and its thumb are open until they are there)
            for (i, end) in [(1, axis()), (0, -axis())] {
                for j in 1..4 {
                    p.fingers[i][j] += end * 26.0 * out * j as f32 / 3.0;
                }
            }
            p
        }
        2 => {
            let k = closing(f);
            let mut open: [f32; 5] = std::array::from_fn(|i| open(f, i));
            if f.step == Step::Enter {
                // his thumb first, then one finger after another over the top of him
                open = std::array::from_fn(|i| 1.0 - span(f.t, 0.55 + 0.13 * i as f32, 1.35 + 0.13 * i as f32));
                let shut = pose::fist(f.mark, f.aim, 0.0, open, radius, now);
                return pose::grip(axis(), f.spot, 0.0, radius, now).mix(&shut, span(f.t, 0.0, 0.95));
            }
            let mut p = pose::fist(f.mark, f.aim, k, open, radius, now);
            let i = finger(f);
            let mv = f.doing(TheHand);
            if !is_out(f, i) {
                let (high, there) = match f.step {
                    Step::Warn => (8.5 * span(f.t, 0.0, 0.5) + 0.5 * span(f.t, mv.warn - 0.30, mv.warn - 0.05), span(f.t, 0.0, 0.72)),
                    Step::Strike => (9.0 * (1.0 - (f.t / 0.09).min(1.0).powi(2)), 1.0),
                    _ => {
                        let back = span(f.t, mv.rest - 0.95, mv.rest - 0.05);
                        (7.0 * (back * PI).sin(), 1.0 - back)
                    }
                };
                pose::point(&mut p, i, f.spot, high, there, f.mark, floor);
            }
            p
        }
        _ => farewell::pose(f, now, radius),
    }
}

/// The first fight: on its fingertips.
fn marble_hand(f: &Fight, dir: Vec3, now: f32, radius: f32, floor: Floor) -> Pose {
    let way = flat(f.way, dir);
    let mv = f.doing(TheHand);
    if f.step == Step::Enter {
        // all of it at once, and the knuckles go down after the fingertips
        let t = f.t - STROKE;
        let duck = 3.2 * (knocks(t, 5.0) * (1.0 - knocks(t, 26.0)));
        return pose::crawl(dir, way, f.extra, 0.0, duck, now, radius, floor);
    }
    let drum = drums(f);
    let lively = match (mv.does, f.step) {
        _ if drum.is_some() => 0.0,
        (Does::Creep, _) => ease(f.t / 0.4).min(ease(f.left(TheHand) / 0.4)),
        (Does::Flick, Step::Strike) => span(f.t, 0.9, 1.4),
        _ => 0.0,
    };
    let mut p = pose::crawl(dir, way, f.extra, lively, 0.0, now, radius, floor);
    // It cocks a finger behind each of its marbles, and lets go.
    if let Some(t) = flicked(f) {
        let hold = span(t, -mv.warn + 0.5, -mv.warn + 1.0) * (1.0 - span(t, 0.75, 1.3));
        for q in marbles(f, radius).collect::<Vec<_>>() {
            let i = q.finger;
            let lies = walked(f.mark, q.heading, LIES, radius).0;
            let ball = lies * (floor(lies) + MARBLE);
            // from behind it: curled up tight, and then straight out
            let from = p.root(i);
            let back = (from - ball).normalize_or(dir);
            let cocked = ball + (back + dir * 0.25).normalize() * (MARBLE + 2.1);
            let struck = ball + (ball - from).reject_from_normalized(dir).normalize_or(way) * 2.2 + dir * 1.6;
            let out = ((t - q.goes) / 0.07).clamp(0.0, 1.0);
            let shiver = 0.10 * (now * 41.0 + i as f32).sin() * span(t, -0.45, -0.05) * (1.0 - out);
            let tip = cocked.lerp(struck, ease(out)) + dir * shiver;
            let mut there = p;
            there.reach(i, tip, dir * (1.0 - 0.9 * out) + (from - tip).normalize_or(dir) * (0.6 + out), dir + way * 0.2);
            let now = p.fingers[i];
            p.fingers[i] = std::array::from_fn(|j| now[j].lerp(there.fingers[i][j], hold));
        }
        // his thumb holds the first of them back
        let first = p.fingers[1][3];
        let on = hold * (1.0 - span(t, -0.02, 0.05));
        let mut there = p;
        there.reach(0, first - dir * 0.9 - way * 0.6, dir - way.cross(dir) * 0.5, dir - way.cross(dir) * 0.6);
        let now = p.fingers[0];
        p.fingers[0] = std::array::from_fn(|j| now[j].lerp(there.fingers[0][j], on));
    }
    // It lifts four fingers over somebody, and drums.
    if let Some(t) = drum {
        for i in 1..5 {
            let on = tapped(f, i, radius);
            let falls = t - taps(i);
            let (high, there) = if falls < 0.0 {
                (6.4 * span(t, 0.0, 0.45) * (1.0 - ((falls + 0.09) / 0.09).clamp(0.0, 1.0).powi(2)) + 0.5 * span(falls, -0.45, -0.12), span(t, 0.0, 0.50))
            } else {
                let back = span(falls, LEANS - 0.45, LEANS + 0.1);
                (0.9 * knocks(falls, 14.0) * (falls * 30.0).sin().abs() + 2.6 * (back * PI).sin(), 1.0 - back)
            };
            let mut to = p;
            pose::stand(&mut to, i, on, high, dir, way, floor);
            let now = p.fingers[i];
            p.fingers[i] = std::array::from_fn(|j| now[j].lerp(to.fingers[i][j], there));
        }
    }
    p
}

/// Its fingertips are what can be hit of it: which of them are there to be hit.
pub fn bare(f: &Fight, i: usize) -> bool {
    match f.phase {
        0 => !coming(TheHand, f),
        1 => i < 2 && (f.step != Step::Enter || f.t > PINCHES),
        2 => !is_out(f, i) && (i > 0 || f.out & 30 == 30) && (f.step != Step::Enter || f.t > SHUTS),
        _ => false,
    }
}

/// How big one of them is to whoever aims at it.
pub fn thick(f: &Fight) -> f32 {
    [1.7, 4.4, 4.2, 4.2][(f.phase as usize).min(3)]
}

pub fn track(f: &Fight) -> (Option<Vec3>, f32) {
    match f.phase {
        3 => (farewell::stands(f), 0.0),
        _ => (None, 0.0),
    }
}

/// Which of a fight's places and numbers go on all the time with somebody (`Fight::mark`, `Fight::extra`):
/// a joiner's machine has them glide too (`wire::drive`), or a fist would tremble as the snapshots come in.
pub fn glides(kind: BossKind, f: &Fight) -> (bool, bool) {
    (kind == TheHand && f.phase == 2, kind == TheHand && f.phase == 0)
}

/// How much of it stands over the ground there, for whoever has to get it into a picture.
pub fn tall(f: &Fight) -> f32 {
    match f.phase {
        0 => 17.0,
        3 => 34.0,
        _ => 0.0,
    }
}

pub fn threats(f: &Fight, _dir: Vec3, planet: &CurrentPlanet, out: &mut Vec<Threat>) {
    let r = planet.radius;
    let mv = f.doing(TheHand);
    if f.step == Step::Enter {
        return;
    }
    // Every marble has a lane right round the world, and is in it.
    if let Some(t) = flicked(f).filter(|_| f.step != Step::Rest) {
        for q in marbles(f, r) {
            if q.loose {
                let lane = |from: f32, long: f32| Shape::Stripe { from: q.dir, way: q.way, start: from, long, half: MARBLE + 0.15 };
                out.push(Threat::during(Shape::Disc { at: q.dir, r: MARBLE + 0.15, hole: 0.0 }).high(3.4).throws(9.0, 11.0).swift());
                // (what is right in front of it is told, all the way round)
                let left = mv.strike - q.goes - (t - q.goes);
                out.push(Threat::coming(lane(MARBLE, (PACE * 0.62).min(left * PACE).max(0.1)), 0.30, 0.95).high(3.4));
            } else if t > 0.55 - mv.warn {
                let left = q.goes - t;
                out.push(Threat::coming(Shape::Stripe { from: f.mark, way: q.heading, start: LIES - MARBLE, long: LIES - MARBLE + TAU * r, half: MARBLE + 0.15 }, left.max(0.02), mv.warn - 0.55 + q.goes).high(3.4));
            }
        }
    }
    // Four fingers, one after another.
    if let Some(t) = drums(f) {
        for i in 1..5 {
            let left = taps(i) - t;
            if left >= 0.0 {
                out.push(Threat::once(Shape::Disc { at: tapped(f, i, r), r: TAP_R, hole: 0.0 }, left, taps(i)).high(2.0).throws(9.5, 5.0));
            }
        }
    }
    if f.phase == 1 {
        for end in [axis(), -axis()] {
            if f.step == Step::Warn {
                out.push(Threat::once(Shape::Disc { at: end, r: FOOT, hole: 0.0 }, mv.warn - f.t, mv.warn).worth(1.2).throws(11.0, 9.0));
            } else if f.step == Step::Strike {
                let (pace, deep, high) = RING;
                for late in [0.0, AGAIN] {
                    let on = FOOT - 1.4 + pace * (f.t - late);
                    if f.t >= late && (late == 0.0 || mv.strike > CROSSES + 0.1) && on < PI * r - deep {
                        out.push(Threat::during(Shape::Wave { at: end, r: on, deep, pace }).high(high).throws(8.0, 4.0));
                    }
                }
            }
        }
    }
    if f.phase == 2 && f.step == Step::Warn && !is_out(f, finger(f)) {
        out.push(Threat::once(Shape::Disc { at: f.spot, r: PRESS_R, hole: 0.0 }, mv.warn - f.t, mv.warn).worth(1.25).throws(11.0, 9.0));
    }
}

/// So many seconds each of its fights has to show what it is about. (Whatever anybody throws here comes
/// round, and finds every one of its fingers on the way: two men with a good hand of cards would otherwise be
/// through with the second before the world has been turned once.)
const SHOWS: [f32; 3] = [15.0, 19.0, 17.0];
/// How far ahead of that they may be (a share of what this fight has), and what a blow is still worth when they
/// are further than twice that.
const AHEAD: f32 = 0.22;
const HOLDS_ON: f32 = 0.22;

/// `left` is how much of it there is, 1 to 0.
pub fn guard(f: &Fight, left: f32, g: &mut Guard) {
    let i = f.phase as usize;
    let Some(shows) = SHOWS.get(i) else {
        g.take = 0.0;
        return;
    };
    let (from, to) = (if i == 0 { 1.0 } else { PHASES[i - 1].until }, PHASES[i].until);
    let gone = (from - left) / (from - to);
    let ahead = gone - (f.clock - f.began - PHASES[i].enter).max(0.0) / shows;
    g.take = 1.0 - (1.0 - HOLDS_ON) * ((ahead - AHEAD) / AHEAD).clamp(0.0, 1.0);
}

// ─── the host's half ────────────────────────────────────────────────────────

/// How far from whoever it is after it likes to stand, so that he is under its fingertips.
const KEEPS: f32 = 12.2;

/// How high over the ground of a man it is while he is on his feet: nobody is drummed on in the air.
fn within(me: &Me, w: &Arena, s: &Soul) -> bool {
    let to = me.toward(s.dir);
    w.arc(me.e.dir, s.dir) < 18.5 && to.dot(me.f.way) > 0.2
}

/// Where it will drum: on whoever is nearest, where he is going, as far as it reaches.
fn takes_aim(me: &mut Me, w: &Arena) {
    let r = w.planet.radius;
    me.f.spot = w
        .nearest(me.e.dir)
        .filter(|s| within(me, w, s))
        .map_or(Vec3::ZERO, |s| {
            let on = w.ahead(&s, 0.40);
            let far = w.arc(me.e.dir, on).clamp(7.0, 15.0);
            walked(me.e.dir, me.toward(on), far, r).0
        });
}

pub fn begin(me: &mut Me, w: &mut Arena) {
    let near = w.nearest(me.e.dir);
    let r = w.planet.radius;
    match (me.f.phase, me.f.step) {
        (0, Step::Enter) => (me.f.extra, me.f.spot) = (0.0, Vec3::ZERO),
        (0, Step::Warn) => {
            // (whoever it is going to flick them at; whatever was on the ground is off it)
            me.f.spot = Vec3::ZERO;
            me.f.mark = me.e.dir;
            if let Some(s) = near {
                me.f.aim = w.ahead(&s, 0.6);
            }
            if me.f.does(TheHand) == Does::Drum {
                takes_aim(me, w);
            }
        }
        (1, Step::Enter) => {
            me.f.extra = w.run.spun;
            // its palm lies out over the horizon he is looking at, or the one nearest to that
            if let Some(s) = near {
                let look = s.dir + s.looks * 3.7;
                me.f.mark = look.reject_from_normalized(axis()).normalize_or(Vec3::Y);
            }
        }
        (2, Step::Enter) => {
            me.f.extra = w.run.spun;
            // (where its palm was, to begin with)
            me.f.spot = me.f.mark;
            if let Some(s) = near {
                (me.f.mark, me.f.aim) = (s.dir, s.looks);
            }
            me.f.out = 0;
        }
        (3, Step::Enter) => (me.f.extra, me.f.spot) = (w.run.spun, me.f.mark),
        (1, Step::Warn) => me.f.extra = w.run.spun,
        (2, Step::Warn) => {
            me.f.extra = w.run.spun;
            // the next one that has not had enough; his thumb only when it is alone
            let all = me.f.out & 30 == 30;
            for _ in 0..5 {
                let i = finger(me.f);
                if if i == 0 { all } else { !is_out(me.f, i) } {
                    break;
                }
                me.f.at = (me.f.at + 1) % 5;
            }
            if let Some(s) = near {
                let on = w.ahead(&s, 0.45);
                let far = w.arc(me.f.mark, on).min(REACHES);
                me.f.spot = toward(me.f.mark, on).map_or(me.f.mark, |to| walked(me.f.mark, to, far, r).0);
            }
        }
        _ => {}
    }
}

pub fn tick(me: &mut Me, w: &mut Arena) {
    let r = w.planet.radius;
    let near = w.nearest(if me.f.phase == 2 { me.f.mark } else { me.e.dir });
    match me.f.phase {
        0 => {
            // one finger after another (the first of a drum of its own comes down as the machine has it)
            if let Some(t) = drums(me.f) {
                let own = me.f.does(TheHand) == Does::Drum;
                for i in (if own { 2 } else { 1 })..5 {
                    if t >= taps(i) && t - me.dt < taps(i) {
                        let th = Threat::once(Shape::Disc { at: tapped(me.f, i, r), r: TAP_R, hole: 0.0 }, 0.0, 1.0).high(2.0).throws(9.5, 5.0);
                        w.land(me.id, me.e.damage, &th, 0.0, me.dt);
                    }
                }
            }
            if me.f.step == Step::Enter {
                // there, all at once: whoever stood under one of five fingers does not any more
                if just_there(TheHand, me.f, me.dt) {
                    let hand = pose(me.f, me.e.dir, 0.0, r, &|d| w.planet.surface(d));
                    for i in 0..5 {
                        let at = hand.tip(i).normalize_or(me.e.dir);
                        w.land(me.id, 0.0, &Threat::once(Shape::Disc { at, r: LANDS_ON, hole: 0.0 }, 0.0, 1.0).throws(8.0, 7.0), 0.0, me.dt);
                    }
                }
                return;
            }
            let Some(s) = near else { return };
            let busy = drums(me.f).is_some();
            let cocks = me.f.does(TheHand) == Does::Flick && me.f.step == Step::Warn;
            // (it aims, and goes on looking at where it aimed)
            let want = if cocks { me.toward(me.f.aim) } else if busy { me.toward(me.f.spot) } else { me.toward(s.dir) };
            let was = me.f.way;
            me.turn(want, if cocks { 2.6 } else { 1.5 });
            let round = was.angle_between(me.f.way);
            let far = w.arc(me.e.dir, s.dir);
            let goes = !busy && !cocks && me.f.step == Step::Strike && !(me.f.does(TheHand) == Does::Flick && me.f.t < 1.0);
            let pace = if goes { ((far - KEEPS) * 1.1).clamp(-2.6, 5.4) } else { 0.0 };
            if pace != 0.0 {
                let to = me.toward(s.dir) * pace.signum();
                me.e.dir = walked(me.e.dir, to, pace.abs() * me.dt, r).0;
                me.f.way = flat(me.f.way, me.e.dir);
            }
            me.f.extra += pace.abs() * me.dt + round * 7.0;
            // while they roll, it drums: it says where a moment before anybody has to know
            if me.f.is(TheHand, Does::Flick, Step::Strike) && MEANWHILE.iter().any(|at| me.f.t >= at - 0.12 && me.f.t - me.dt < at - 0.12) {
                takes_aim(me, w);
            }
        }
        1 => {
            // (whoever looks for it is shown the nearer of its two fingertips)
            if me.f.step != Step::Enter || me.f.t > 1.0 {
                if let Some(s) = near {
                    me.e.dir = if s.dir.dot(axis()) > 0.0 { axis() } else { -axis() };
                }
            }
        }
        2 => {
            // the sky that is left comes along with whoever is about to get out from under it
            if let Some(s) = near.filter(|_| me.f.step != Step::Enter) {
                let (north, east) = threat::along(me.f.mark, me.f.aim, s.dir, r);
                let out = Vec2::new(east - east.clamp(-ROOM.2, ROOM.2), north - north.clamp(-ROOM.1, ROOM.0));
                if out.length() > 0.05 {
                    let step = out.clamp_length_max(FOLLOWS * me.dt);
                    me.f.mark = pose::beside(me.f.mark, me.f.aim, (step.x, step.y), r);
                }
            }
            me.f.aim = flat(me.f.aim, me.f.mark);
            me.e.dir = me.f.mark;
            // one of them has had enough: the one that was hit last
            if me.f.step != Step::Enter && outs(me.f) < 4 && me.e.hp <= me.e.max_hp * next_out(me.f) {
                let hit = w.parts.iter().filter(|(_, _, p)| p.boss == me.id && bare(me.f, p.idx as usize)).max_by(|a, b| a.1.flash.total_cmp(&b.1.flash)).map(|(_, _, p)| p.idx as usize);
                let i = hit.unwrap_or_else(|| (1..5).find(|i| !is_out(me.f, *i)).unwrap_or(1));
                me.f.out |= 1 << i;
                (me.f.who, me.f.when) = (i as u8, me.f.clock);
                let next = me.f.at;
                me.f.call(next);
                w.everybody.write(Everybody::feels(SHAKE_ENEMY_SLAM_MAX * 0.8));
                info!("THE HAND: finger {i} has had enough, {} of 5", outs(me.f));
            }
        }
        _ => farewell::tick(me, w),
    }
}

// ─── its fingertips ─────────────────────────────────────────────────────────

/// How quiet the band is for it (`bosses::still`): it stops playing when it sees that shadow, and it stops
/// once more when the fist closes.
pub fn still(f: &Fight) -> f32 {
    match (f.phase, f.step) {
        (0, Step::Enter) if f.t < STROKE => (f.t / 0.5).min(1.0),
        (2, Step::Enter) if f.t < SHUTS => 0.8 * (f.t / 0.5).min(1.0),
        _ => 0.0,
    }
}

/// How far round each finger the crowd goes up when it first comes down (m).
const LANDS_ON: f32 = 3.0;

/// Somebody aims at that one.
#[derive(Component)]
pub struct Tip;

/// It has come, on whichever machine this is: five places to hit it.
pub fn feelers(commands: &mut Commands, id: Entity, dir: Vec3) {
    for i in 0..5u8 {
        commands.spawn((
            Enemy { kind: EnemyKind::Bruiser, xp: 3.0, elite: false, hp: 1.0e6, max_hp: 1.0e6, ..body_of(TheHand, dir) },
            Part { boss: id, idx: i, role: Role::Body, from: dir, to: dir, t: 0.0, whole: 1.0, high: 0.0 },
            Tip,
            Buried { timer: f32::INFINITY },
            crate::bestiary::SelfSteered,
            Transform::from_translation(dir * 1000.0),
            StageScoped,
        ));
    }
}

/// Every machine: each is where the finger is that is drawn there.
#[allow(clippy::type_complexity)]
pub fn feel(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    hands: Query<(&Enemy, &Fight), (With<Boss>, Without<Tip>)>,
    mut tips: Query<(Entity, &mut Enemy, &mut Part, &mut Transform, Has<Buried>), With<Tip>>,
) {
    let floor = |d: Vec3| planet.surface(d);
    let now = time.elapsed_secs_wrapped();
    let dt = time.delta_secs();
    let mut posed: Option<(Entity, Pose)> = None;
    for (id, mut e, mut p, mut tf, buried) in &mut tips {
        let Ok((of, f)) = hands.get(p.boss) else {
            commands.entity(id).try_despawn();
            continue;
        };
        let hand = match posed {
            Some((who, hand)) if who == p.boss => hand,
            _ => {
                let hand = pose(f, of.dir, now, planet.radius, &floor);
                posed = Some((p.boss, hand));
                hand
            }
        };
        let i = p.idx as usize;
        let [.., knee, tip] = hand.fingers[i];
        let thick = thick(f);
        // (the middle of the rubber)
        let at = tip + (knee - tip).normalize_or(tip) * thick;
        e.dir = tip.normalize_or(Vec3::Y);
        e.scale = thick * 1.75;
        let up = tip.length() - planet.surface(e.dir);
        p.high = up;
        e.hover = up.max(0.0);
        // (its health is the hand's; what lands here is sent there)
        (e.hp, e.max_hp, e.knock, e.slow) = (1.0e6, 1.0e6, Vec3::ZERO, 0.0);
        e.flash = crate::enemies::fade(e.flash, dt);
        *tf = Transform::from_translation(at).with_rotation(sphere::frame_quat(e.dir, f.way)).with_scale(Vec3::splat(e.scale));
        // (nobody shoots at one that is up in the air, or was never here)
        let away = !bare(f, i) || up > 7.0;
        if away && !buried {
            commands.entity(id).insert(Buried { timer: f32::INFINITY });
        } else if !away && buried {
            commands.entity(id).remove::<Buried>();
        }
    }
}

/// Every machine: how far the world has been turned under its sun. (It stays the way it was put down.)
pub fn turns_the_world(
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    save: Res<crate::save::MetaSave>,
    mut run: ResMut<RunState>,
    mut turned: Option<ResMut<crate::worlds::pebble::glass::Turned>>,
    q: Query<(&Boss, &Fight)>,
    mut above: Local<Option<f32>>,
) {
    if planet.is_changed() {
        (run.spun, *above) = (0.0, None);
    }
    let Some(f) = q.iter().find(|(b, f)| b.kind == TheHand && f.phase > 0).map(|(_, f)| *f) else { return };
    // how much further it would have to go for the sun to stand over him
    if (f.phase, f.step) != (2, Step::Enter) {
        *above = None;
    } else if above.is_none() {
        let mut bare = crate::daynight::Sun::over(&run).toward;
        bare = Quat::from_axis_angle(axis(), f.extra - run.spun) * bare;
        let (a, b) = (bare.reject_from_normalized(axis()), f.mark.reject_from_normalized(axis()));
        *above = Some(if b.length() > 0.12 { a.cross(b).dot(axis()).atan2(a.dot(b)) } else { 0.0 });
    }
    let want = spun(&f, above.unwrap_or(0.0));
    // Whoever has turned the shaking down does not get the sun wheeling over him: it goes as far, evenly,
    // and what else hangs in the sky stays where it is.
    let calm = save.shake_scale < 0.5 || save.accessibility.photosensitive;
    let step = (want - run.spun).clamp(-1.0, 1.0) * if calm { (0.8 * time.delta_secs()).min(1.0) } else { 1.0 };
    if step != 0.0 {
        run.spun += step;
    }
    if let Some(turned) = turned.as_mut().filter(|_| !calm) {
        turned.0 = Quat::from_axis_angle(axis(), run.spun);
    }
}

pub(super) fn self_check() -> Result<(), String> {
    let planet = CurrentPlanet::from_kind(PlanetKind::Pebble);
    let r = planet.radius;
    let floor = |_: Vec3| r;
    if (r - WORLD).abs() > 0.01 {
        return Err(format!("the Hand's marbles were measured on a world of {WORLD} m, and this one has {r}"));
    }
    // a marble goes round as often as it says, and is back where it was flicked
    let mut f = Fight::new(Vec3::Y, Vec3::NEG_Z);
    (f.at, f.step, f.aim) = (1, Step::Strike, Vec3::new(0.0, 0.8, -0.6));
    f.t = f.whole(TheHand) - 0.001;
    for q in marbles(&f, r) {
        let laps = (q.rolled - LIES) / (TAU * r);
        if (laps - LAPS).abs() > 0.12 {
            return Err(format!("a marble of the Hand's goes {laps:.2} times round, and {LAPS} was said"));
        }
    }
    // whoever is no faster than it shows itself hurts it as much as he hurts anybody; whoever is, less
    for (i, shows) in SHOWS.into_iter().enumerate() {
        let from = if i == 0 { 1.0 } else { PHASES[i - 1].until };
        let at = |t: f32, gone: f32| {
            let (mut g, mut f) = (Guard::default(), Fight::new(Vec3::Y, Vec3::NEG_Z));
            (f.phase, f.step, f.began, f.clock) = (i as u8, Step::Warn, 50.0, 50.0 + PHASES[i].enter + t * shows);
            guard(&f, from - (from - PHASES[i].until) * gone, &mut g);
            g.take
        };
        if [(0.0, 0.0), (0.0, AHEAD), (0.5, 0.5 + AHEAD), (1.0, 1.0)].iter().any(|(t, gone)| at(*t, *gone) < 0.999) || at(0.1, 0.9) > HOLDS_ON + 0.001 {
            return Err(format!("the Hand takes {:.2} of a blow when its fight {} goes as it should, and {:.2} when it is nearly over at once", at(0.5, 0.5), i + 1, at(0.1, 0.9)));
        }
    }
    // where its feet are they are, and all of it hangs together, in every moment of every fight
    for f in rig::moments(TheHand) {
        let p = pose(&f, Vec3::Y, 1.0, r, &floor);
        for (i, bones) in p.fingers.iter().enumerate() {
            if bones.iter().any(|q| !q.is_finite()) || p.pieces().iter().any(|t| !t.is_finite()) {
                return Err(format!("finger {i} of the Hand is nowhere in {:?}", f.stamp()));
            }
            if bones[0].distance(p.root(i)) > 0.6 * p.size {
                return Err(format!("finger {i} of the Hand has come off it in {:?}: {:.1} m", f.stamp(), bones[0].distance(p.root(i))));
            }
        }
        for i in (0..5).filter(|i| bare(&f, *i) && f.step == Step::Rest) {
            let up = p.tip(i).length() - r;
            if !(-1.6..9.5).contains(&up) {
                return Err(format!("fingertip {i} of the Hand is {up:.1} m over the ground in {:?}, and there to be hit", f.stamp()));
            }
        }
    }
    // It comes all at once, on its own stroke; and where its first fingers come down is on this side of the
    // horizon, and not on him.
    let him = Vec3::Y;
    let (at, _) = walked(him, Vec3::NEG_Z, crate::reach::over(BOSS_ARRIVES_M, r), r);
    let comes = |t: f32| Fight { t, clock: t, ..Fight::new(at, toward(at, him).unwrap_or(Vec3::Z)) };
    if !coming(TheHand, &comes(STROKE - 0.05)) || coming(TheHand, &comes(STROKE)) || (0..5).any(|i| bare(&comes(STROKE - 0.05), i) || !bare(&comes(STROKE + 0.05), i)) {
        return Err("the Hand can be hit before it is there, or not when it is".into());
    }
    let there = pose(&comes(STROKE + 0.3), at, 0.0, r, &floor);
    let mut far: [f32; 5] = std::array::from_fn(|i| sphere::arc_dist(there.tip(i).normalize(), him, r));
    let high = (0..5).map(|i| there.tip(i).length() - r).fold(0.0, f32::max);
    far.sort_by(f32::total_cmp);
    if high > 0.6 || far[0] < 5.0 || far[1] > 10.6 {
        return Err(format!("the Hand comes down {:.1} m from him, the next finger at {:.1} m, and one of them hangs {high:.1} m up", far[0], far[1]));
    }
    // it walks by putting its fingertips down, and not by sliding them
    let (a, b) = (pose::crawl(Vec3::Y, Vec3::NEG_Z, 0.4, 1.0, 0.0, 0.0, r, &floor), {
        let (dir, way) = walked(Vec3::Y, Vec3::NEG_Z, 0.5, r);
        pose::crawl(dir, way, 0.9, 1.0, 0.0, 0.0, r, &floor)
    });
    let slid = (0..5).filter(|&i| a.tip(i).length() < r + 0.01 && b.tip(i).length() < r + 0.01).map(|i| a.tip(i).distance(b.tip(i))).fold(0.0, f32::max);
    if slid > 0.12 {
        return Err(format!("the Hand slides on its fingertips: {slid:.2} m in half a metre"));
    }
    farewell::self_check()
}
