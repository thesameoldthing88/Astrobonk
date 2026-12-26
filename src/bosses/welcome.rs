//! THE WELCOME COMMITTEE, Mars: the tube man somebody put up for the first landing, WELCOME down
//! his front, and he has been waving ever since. He is so glad you came. He slaps with one arm,
//! then with the other, then with both all the way round. At half health the fan coughs: he falls
//! flat, slides after you like a snake, and stands up under you. If you were still there, you are
//! the first guest ever to be thrown out.
//!
//! Everything he hits flies.

use super::arena::{Arena, Me};
use super::*;
use crate::content::enemies::BossKind::WelcomeCommittee;

const SLAPS: [Move; 6] = [
    m(Does::Follow, 0.0, 1.5, 0.0),
    m(Does::Slap, 0.95, 0.22, 0.30),
    m(Does::Slap, 0.80, 0.22, 0.45),
    m(Does::Follow, 0.0, 0.9, 0.0),
    m(Does::Slap, 0.80, 0.22, 0.30),
    m(Does::Whirl, 1.05, 1.15, 1.1),
];

pub const PHASES: [Phase; 2] = [
    Phase { name: "", until: 0.5, enter: 1.9, moves: &SLAPS, round: 6 },
    Phase {
        name: "OUT OF BREATH",
        until: 0.0,
        enter: 1.9,
        moves: &[
            m(Does::Snake, 0.55, 2.6, 0.0),
            m(Does::StandUp, 1.15, 0.35, 0.5),
            m(Does::Slap, 0.80, 0.22, 0.25),
            m(Does::Slap, 0.70, 0.22, 0.25),
            m(Does::Whirl, 0.95, 1.15, 0.9),
        ],
        round: 5,
    },
];

/// The stripe an arm comes down on: from here to there, and half as wide.
pub const SLAP: (f32, f32, f32) = (1.0, 10.5, 1.35);
/// The ring he makes with both: how fast, how thick, how high.
const WHIRL: (f32, f32, f32) = (11.0, 1.2, 0.75);
/// How fast he goes as a snake, and how fast he drags his fan along otherwise.
const SNAKE: f32 = 7.6;
const DRAG: f32 = 2.6;
/// Where he stands up.
pub const UP_R: f32 = 3.2;
/// He has made up his mind by this much of a warning.
const LOCKS: f32 = 0.6;

/// Which arm it is this time: he takes turns.
pub fn arm(f: &Fight) -> f32 {
    if f.n % 2 == 0 { 1.0 } else { -1.0 }
}

pub(super) fn begin(me: &mut Me, w: &mut Arena) {
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Enter, _) if me.f.phase == 1 => {
            me.f.mark = me.e.dir;
            w.reinforce(me.e.dir, 6);
        }
        // the other end of him is where he slid from
        (Step::Warn, Does::StandUp) => {
            me.f.mark = me.e.dir;
            me.f.aim = w.nearest(me.e.dir).map_or(me.e.dir, |s| s.dir);
        }
        _ => {}
    }
}

pub(super) fn tick(me: &mut Me, w: &mut Arena) {
    let Some(s) = w.nearest(me.e.dir) else { return };
    let to = me.toward(s.dir);
    let far = w.arc(me.e.dir, s.dir);
    let radius = w.planet.radius;
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Enter, _) => me.turn(to, 1.5),
        (Step::Strike, Does::Follow) => {
            me.turn(to, 3.0);
            if far > 5.0 {
                me.go(&w.planet, DRAG);
            }
        }
        (Step::Warn, Does::Slap) if me.through() < LOCKS => me.turn(me.toward(w.ahead(&s, 0.2)), 5.0),
        (Step::Warn, Does::Snake) => me.turn(to, 5.0),
        (Step::Strike, Does::Snake) => {
            // (he wriggles: it is not a straight line, and it is not as fast as it looks)
            let weave = Quat::from_axis_angle(me.e.dir, (me.f.t * 5.0).sin() * 0.5) * to;
            me.turn(weave, 4.0);
            if far > 1.0 {
                me.go(&w.planet, SNAKE);
            }
        }
        (Step::Warn, Does::StandUp) => {
            if me.through() < 0.42 {
                let left = w.arc(me.f.aim, s.dir);
                me.f.aim = sphere::step_toward(me.f.aim, s.dir, left.min(9.5 * me.dt) / radius);
            }
        }
        _ => {}
    }
}

/// He pours himself along the ground to where he is going to stand up.
pub(super) fn track(f: &Fight) -> (Option<Vec3>, f32) {
    match (f.step, f.does(WelcomeCommittee)) {
        (Step::Warn, Does::StandUp) => {
            let k = (f.through(WelcomeCommittee) / 0.75).min(1.0);
            (Some(f.mark.slerp(f.aim, k * k * (3.0 - 2.0 * k)).normalize()), 0.0)
        }
        _ => (None, 0.0),
    }
}

pub(super) fn threats(f: &Fight, dir: Vec3, _: &CurrentPlanet, out: &mut Vec<Threat>) {
    let (left, whole) = (f.left(WelcomeCommittee), f.whole(WelcomeCommittee));
    match (f.step, f.does(WelcomeCommittee)) {
        (Step::Warn, Does::Slap) => {
            out.push(Threat::once(Shape::Stripe { from: dir, way: f.way, start: SLAP.0, long: SLAP.1, half: SLAP.2 }, left, whole).throws(8.5, 9.0));
        }
        (Step::Warn, Does::Whirl) => out.push(Threat::coming(Shape::Wave { at: dir, r: 1.6, deep: WHIRL.1, pace: WHIRL.0 }, left, whole).high(WHIRL.2)),
        (Step::Strike, Does::Whirl) => {
            out.push(Threat::during(Shape::Wave { at: dir, r: 1.6 + WHIRL.0 * f.t, deep: WHIRL.1, pace: WHIRL.0 }).high(WHIRL.2).worth(0.8).throws(7.0, 6.0));
        }
        (Step::Strike, Does::Snake) => out.push(Threat::during(Shape::Disc { at: dir, r: 1.5, hole: 0.0 }).high(1.4).worth(0.6).throws(6.0, 6.0)),
        (Step::Warn, Does::StandUp) => {
            out.push(Threat::once(Shape::Disc { at: f.aim, r: UP_R, hole: 0.0 }, left, whole).worth(1.25).throws(17.0, 3.0));
        }
        _ => {}
    }
}

/// Without his breath there is not much to him.
pub(super) fn guard(f: &Fight, g: &mut Guard) {
    if f.does(WelcomeCommittee) == Does::Snake {
        g.take = 1.3;
    }
}
