//! THE SNOWMAN, Brrrr-9. Somebody built him the first winter, and went home. He throws his head at you.
//! It goes over the horizon, all the way round the world, picks up snow, and comes back to him from
//! behind, a size larger, and he puts it on again: so stand anywhere but on that line, twice. While it
//! is away he feels about for it, and hears nothing coming. After the fourth time he cannot lift it any
//! more. He goes on without.

use super::arena::{Arena, Me};
use super::*;
use crate::content::enemies::BossKind::TheSnowman;

pub const PHASES: [Phase; 2] = [
    Phase {
        name: "",
        until: 0.36,
        enter: 1.6,
        moves: &[m(Does::Hops, 0.0, 2.4, 0.0), m(Does::Throws, 1.15, 8.6, 1.3), m(Does::Hops, 0.0, 1.6, 0.0), m(Does::Flops, 1.0, 0.25, 1.3)],
        round: 4,
    },
    Phase {
        name: "IT WON'T GO ON",
        until: 0.0,
        enter: 1.8,
        moves: &[
            m(Does::Tugs, 0.0, 3.0, 0.0),
            m(Does::Tumbles, 0.90, 0.95, 0.15),
            m(Does::Tumbles, 0.70, 0.95, 0.15),
            m(Does::Tumbles, 0.70, 0.95, 0.9),
        ],
        round: 4,
    },
];

/// After so many times it is too heavy for him.
pub const LIFTS: f32 = 4.0;
/// How far round his head is as he comes, and what each time round the world adds to it (m).
pub const HEAD: (f32, f32) = (0.66, 0.26);
/// Metres of warning it gives on its way back to him.
const BACK: f32 = 34.0;
pub const FLOP_R: f32 = 5.2;
/// Without it he goes for you himself, all three balls of him: how fast, how wide.
const ROLLS: (f32, f32) = (16.0, 1.7);
const SPEED: f32 = 4.2;

/// How large his head is just now (m), however far round it is.
pub fn head(f: &Fight) -> f32 {
    let on = match (f.step, f.does(TheSnowman)) {
        (Step::Strike, Does::Throws) => f.through(TheSnowman),
        _ => 0.0,
    };
    HEAD.0 + HEAD.1 * (f.extra + on).min(LIFTS)
}

/// How far on its way round it is (m along the ground), if it is on its way.
pub fn rolled(f: &Fight, radius: f32) -> Option<f32> {
    let round = std::f32::consts::TAU * radius;
    // (thrown hard, slower over the far side, and it comes home with a run)
    f.is(TheSnowman, Does::Throws, Step::Strike).then(|| {
        let u = f.through(TheSnowman);
        round * (u + 0.035 * (u * std::f32::consts::TAU).sin())
    })
}

/// Where that is, and which way it is going.
pub fn whereabouts(f: &Fight, radius: f32) -> Option<(Vec3, Vec3)> {
    Some(walked(f.mark, flat(f.aim, f.mark), rolled(f, radius)?, radius))
}

/// He has nothing on his shoulders.
pub fn headless(f: &Fight) -> bool {
    f.phase == 1 || f.is(TheSnowman, Does::Throws, Step::Strike)
}

pub(super) fn begin(me: &mut Me, w: &mut Arena) {
    let here = me.e.dir;
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Enter, _) if me.f.phase > 0 => {
            // (it lies where it fell off him: in front of his feet)
            me.f.mark = sphere::offset_dir(here, me.f.way, 2.6, w.planet.radius);
            me.f.extra = me.f.extra.max(2.0);
            w.reinforce(here, 6);
        }
        // the way it goes is a direction, and not a place
        (Step::Strike, Does::Throws) => (me.f.mark, me.f.aim) = (here, me.f.way),
        (Step::Rest, Does::Throws) => {
            me.f.extra = (me.f.extra + 1.0).min(LIFTS);
            if me.f.extra >= LIFTS {
                me.f.enter(1);
            }
        }
        _ => {}
    }
}

pub(super) fn tick(me: &mut Me, w: &mut Arena) {
    let radius = w.planet.radius;
    let does = me.f.does(me.kind);
    if me.f.step != Step::Enter && w.under_water(me.e.dir) && !me.f.is(me.kind, Does::Throws, Step::Strike) {
        // (snow and water have never got on)
        w.hits.write(HitMsg { source: None, target: me.id, amount: me.e.max_hp * 0.25 * me.dt, crit: false, knock: Vec3::ZERO, by: HitBy::Other });
    }
    let Some(s) = w.nearest(me.e.dir) else { return };
    let to = me.toward(s.dir);
    match (me.f.step, does) {
        (Step::Strike, Does::Hops) => {
            me.turn(to, 2.6);
            // (he only gets anywhere while he is off the ground)
            if w.arc(me.e.dir, s.dir) > 5.0 && hop(me.f).1 > 0.0 {
                me.go(&w.planet, SPEED * 1.6);
            }
        }
        (Step::Warn, Does::Throws) if me.through() < 0.60 => {
            let ahead = me.toward(w.ahead(&s, 0.3));
            me.turn(ahead, 4.0);
        }
        (Step::Strike, Does::Throws) => {
            // where was it? He turns, and turns, and holds his arms out
            let a = 0.9 * (me.f.t * 0.8).sin();
            me.turn(flat(Quat::from_axis_angle(me.e.dir, a) * -me.f.aim, me.e.dir), 0.9);
            // what it runs over it takes with it: only its own few metres count
        }
        (Step::Warn, Does::Flops) => me.turn(to, 1.4),
        (Step::Strike, Does::Tugs) => {
            let home = me.f.mark;
            let far = w.arc(me.e.dir, home);
            let way = me.toward(home);
            me.turn(way, 6.0);
            if far > 2.4 {
                me.e.dir = sphere::step_toward(me.e.dir, home, (far - 2.4).min(9.0 * me.dt) / radius);
            }
        }
        (Step::Warn, Does::Tumbles) if me.through() < 0.62 => {
            let ahead = me.toward(w.ahead(&s, 0.3));
            me.turn(ahead, 6.0);
        }
        (Step::Strike, Does::Tumbles) => me.go(&w.planet, ROLLS.0),
        _ => {}
    }
}

/// How far through a hop he is, and how high it has got him.
fn hop(f: &Fight) -> (f32, f32) {
    let u = (f.t / 0.62).fract();
    let k = ((u - 0.34) / 0.66).clamp(0.0, 1.0);
    (u, 4.0 * 0.85 * k * (1.0 - k))
}

/// He hops; and he goes up for a belly flop.
pub(super) fn track(f: &Fight) -> (Option<Vec3>, f32) {
    match (f.step, f.does(TheSnowman)) {
        (Step::Strike, Does::Hops) => (None, hop(f).1),
        (Step::Warn, Does::Flops) => {
            let u = ((f.through(TheSnowman) - 0.45) / 0.55).clamp(0.0, 1.0);
            (None, 4.0 * 2.6 * u * (1.0 - u))
        }
        _ => (None, 0.0),
    }
}

pub(super) fn guard(f: &Fight, g: &mut Guard) {
    // Nobody hits a man he cannot find; but he can be hit.
    g.take = if headless(f) { 1.35 } else { 0.9 };
}

pub(super) fn threats(f: &Fight, dir: Vec3, radius: f32, out: &mut Vec<Threat>) {
    let (left, whole) = (f.left(TheSnowman), f.whole(TheSnowman));
    let wide = head(f) + 0.35;
    match (f.step, f.does(TheSnowman)) {
        (Step::Warn, Does::Throws) => out.push(Threat::coming(Shape::Stripe { from: dir, way: f.way, start: 1.6, long: BACK + 6.0, half: wide }, left, whole).high(2.0)),
        (Step::Strike, Does::Throws) => {
            let Some(s) = rolled(f, radius) else { return };
            let round = std::f32::consts::TAU * radius;
            let way = flat(f.aim, f.mark);
            let speed = round / whole;
            // the piece of it that it has just gone over, as long as nobody has looked
            let tail = (speed * 0.26).min(s);
            let (at, on) = walked(f.mark, way, s - tail, radius);
            out.push(Threat::during(Shape::Stripe { from: at, way: on, start: 0.0, long: tail + wide, half: wide }).high(wide * 1.7).worth(1.3).throws(8.0, 7.0));
            // and here it comes again, from the other side of the world
            let (home, before) = (round - BACK, 1.3 * speed);
            if s > home - before && s < home + BACK * 0.55 {
                let (at, on) = walked(f.mark, way, home, radius);
                out.push(Threat::coming(Shape::Stripe { from: at, way: on, start: 0.0, long: BACK - 1.5, half: wide }, (home + BACK * 0.55 - s) / speed, 1.3 + BACK * 0.55 / speed).high(2.0));
            }
        }
        (Step::Warn, Does::Flops) => out.push(Threat::once(Shape::Disc { at: dir, r: FLOP_R, hole: 0.0 }, left, whole).worth(1.4).throws(8.0, 6.0)),
        (Step::Warn, Does::Tumbles) => {
            let long = ROLLS.0 * phases(TheSnowman)[f.phase as usize].moves[f.at as usize].strike;
            out.push(Threat::coming(Shape::Stripe { from: dir, way: f.way, start: 1.2, long: long + 1.6, half: ROLLS.1 }, left, whole));
        }
        (Step::Strike, Does::Tumbles) => out.push(Threat::during(Shape::Disc { at: dir, r: ROLLS.1, hole: 0.0 }).worth(1.1).throws(6.0, 5.0)),
        _ => {}
    }
}
