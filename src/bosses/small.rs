//! The Moon's two: Craterpillar Jr., who wants his mother, and the Rover Gone Wrong, who has lost
//! the satellite that told him where to go and has not stopped going. They are the first big things
//! anybody meets, so between them they teach the four words of the language: a ring with a hole in
//! it, a lane, a dozen shots at once, and a line on a health bar.

use super::arena::{Arena, Me};
use super::*;

pub const JR: [Phase; 2] = [
    Phase {
        name: "",
        until: 0.5,
        enter: 1.6,
        moves: &[m(Does::Follow, 0.0, 2.2, 0.0), m(Does::Stomp, 1.4, 0.25, 0.9), m(Does::Follow, 0.0, 2.6, 0.0), m(Does::Spray, 0.8, 0.2, 0.9)],
        round: 4,
    },
    Phase {
        name: "HE WANTS HIS MOTHER",
        until: 0.0,
        enter: 1.6,
        moves: &[
            m(Does::Follow, 0.0, 1.0, 0.0),
            m(Does::Stomp, 1.2, 0.2, 0.0),
            m(Does::Stomp, 1.0, 0.2, 0.0),
            m(Does::Stomp, 0.9, 0.2, 1.3),
            m(Does::Follow, 0.0, 1.8, 0.0),
            m(Does::Spray, 0.7, 0.2, 1.0),
        ],
        round: 6,
    },
];

pub const ROVER: [Phase; 2] = [
    Phase {
        name: "",
        until: 0.5,
        enter: 1.6,
        moves: &[m(Does::Follow, 0.0, 1.6, 0.0), m(Does::Rush, 0.95, 0.85, 1.1), m(Does::Follow, 0.0, 1.8, 0.0), m(Does::Stomp, 1.3, 0.25, 0.8), m(Does::Spray, 0.8, 0.2, 0.9)],
        round: 5,
    },
    Phase {
        name: "RECALCULATING",
        until: 0.0,
        enter: 1.7,
        moves: &[
            m(Does::Rush, 0.80, 0.75, 0.15),
            m(Does::Rush, 0.70, 0.75, 0.15),
            m(Does::Rush, 0.65, 0.75, 1.1),
            m(Does::Stomp, 1.1, 0.2, 0.5),
            m(Does::Follow, 0.0, 1.4, 0.0),
            m(Does::Spray, 0.7, 0.2, 0.8),
        ],
        round: 6,
    },
];

/// The ring he brings down round himself (the middle of it is safe), and how high he goes for it.
pub const STOMP_R: f32 = 7.0;
const LEAPS: f32 = 1.5;
/// How fast the Rover goes for you, and how wide it is.
const RUSH: (f32, f32) = (18.0, 1.7);

pub(super) fn begin(me: &mut Me, w: &mut Arena) {
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Enter, _) if me.f.phase > 0 => w.reinforce(me.e.dir, 7),
        (Step::Strike, Does::Spray) => w.spray(me, 12, 9.0, 0.8),
        _ => {}
    }
}

pub(super) fn tick(me: &mut Me, w: &mut Arena) {
    let Some(s) = w.nearest(me.e.dir) else { return };
    let to = me.toward(s.dir);
    let speed = me.kind.def().speed;
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Enter, _) => me.turn(to, 3.0),
        (Step::Strike, Does::Follow) | (Step::Rest, _) => {
            me.turn(to, 2.2);
            if w.arc(me.e.dir, s.dir) > 2.0 {
                me.go(&w.planet, if me.f.step == Step::Rest { speed * 0.6 } else { speed });
            }
        }
        (Step::Warn, Does::Rush) => {
            if me.through() < 0.62 {
                let ahead = me.toward(w.ahead(&s, 0.3));
                me.turn(ahead, 5.0);
            }
        }
        (Step::Strike, Does::Rush) => me.go(&w.planet, RUSH.0),
        (Step::Warn, _) => me.turn(to, 1.6),
        _ => {}
    }
}

/// He goes up while the ring fills, and comes down with it.
pub(super) fn track(kind: BossKind, f: &Fight) -> (Option<Vec3>, f32) {
    if !f.is(kind, Does::Stomp, Step::Warn) {
        return (None, 0.0);
    }
    let u = ((f.whole(kind) - f.left(kind) - (f.whole(kind) - 0.55)) / 0.55).clamp(0.0, 1.0);
    (None, 4.0 * LEAPS * u * (1.0 - u))
}

pub(super) fn threats(kind: BossKind, f: &Fight, dir: Vec3, out: &mut Vec<Threat>) {
    let (left, whole) = (f.left(kind), f.whole(kind));
    match (f.step, f.does(kind)) {
        (Step::Warn, Does::Stomp) => out.push(Threat::once(Shape::Disc { at: dir, r: STOMP_R, hole: STOMP_R * SLAM_SAFE_FRACTION }, left, whole).worth(1.6)),
        (Step::Warn, Does::Rush) => {
            let long = RUSH.0 * phases(kind)[f.phase as usize].moves[f.at as usize].strike;
            out.push(Threat::coming(Shape::Stripe { from: dir, way: f.way, start: 1.2, long: long + 1.5, half: RUSH.1 }, left, whole));
        }
        (Step::Strike, Does::Rush) => out.push(Threat::during(Shape::Disc { at: dir, r: RUSH.1, hole: 0.0 }).worth(1.2).throws(6.0, 5.0)),
        _ => {}
    }
}
