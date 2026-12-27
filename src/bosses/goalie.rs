//! THE GOALIE, Brrrr-9: a drinks machine that was wheeled out to the rink one night because somebody
//! was missing, and nobody has ever wheeled it back. Pads, mask, a glove over the coin slot. Whatever
//! is shot at it, it catches, politely, and gives back, chilled. What it has never learnt is what to
//! do about somebody who is not shooting: skate into it, or knock one of its own its way, and it goes
//! down like a cupboard, and there it lies, OUT OF ORDER.

use super::arena::{Arena, Me};
use super::*;
use crate::content::enemies::BossKind::TheGoalie;

const OUT: u8 = 4;

pub const PHASES: [Phase; 2] = [
    Phase {
        name: "",
        until: 0.5,
        enter: 1.6,
        moves: &[
            m(Does::Keeps, 0.0, 2.8, 0.0),
            m(Does::Serves, 1.05, 0.35, 1.0),
            m(Does::Keeps, 0.0, 2.4, 0.0),
            m(Does::Drops, 0.95, 1.5, 0.7),
            m(Does::OutOfOrder, 0.0, 3.2, 0.7),
        ],
        round: 4,
    },
    Phase {
        name: "NO REFUNDS",
        until: 0.0,
        enter: 1.7,
        moves: &[
            m(Does::Serves, 0.90, 0.30, 0.25),
            m(Does::Serves, 0.75, 0.30, 0.8),
            m(Does::Keeps, 0.0, 1.8, 0.0),
            m(Does::Drops, 0.80, 1.5, 0.6),
            m(Does::OutOfOrder, 0.0, 2.8, 0.7),
            m(Does::Keeps, 0.0, 1.6, 0.0),
        ],
        round: 4,
    },
];

/// How much of what is shot at it gets past it, when it is on its feet, and when it is not.
const LETS_IN: f32 = 0.22;
const DOWN: f32 = 1.7;
/// How far it keeps from whoever it plays against, and how fast it shuffles.
const OFF: f32 = 8.5;
const SHUFFLES: f32 = 6.0;
/// What it throws back: at least so many cans, and one more for so many it has caught.
const CANS: (usize, usize) = (3, 7);
const CAN_SPEED: f32 = 14.0;
const LANE: (f32, f32) = (22.0, 0.45);
const FAN: f32 = 0.20;
/// A body check: this near, at least this fast (m/s), for this much of all it has.
pub const CHECK: (f32, f32, f32) = (2.5, 8.5, 0.07);
/// One of its own, sent its way at least this fast.
const SENT: f32 = 4.0;
/// Down on its knees with both pads flat: what it sends over the ice.
const WASH: (f32, f32, f32) = (10.5, 1.0, 0.8);

/// How many come back.
pub fn cans(f: &Fight) -> usize {
    (CANS.0 + f.extra as usize).min(CANS.1)
}

/// Which way each of them goes.
fn ways(f: &Fight, up: Vec3) -> impl Iterator<Item = Vec3> + '_ {
    let n = cans(f);
    (0..n).map(move |i| flat(Quat::from_axis_angle(up, (i as f32 - (n - 1) as f32 * 0.5) * FAN) * f.way, up))
}

pub(super) fn begin(me: &mut Me, w: &mut Arena) {
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Enter, _) if me.f.phase > 0 => w.reinforce(me.e.dir, 6),
        (Step::Strike, Does::Serves) => {
            let to: Vec<Vec3> = ways(me.f, me.e.dir).collect();
            w.toss(me, &to, CAN_SPEED, 0.7);
        }
        (Step::Rest, Does::Serves) => me.f.extra = 0.0,
        (Step::Strike, Does::OutOfOrder) => me.f.extra = 0.0,
        _ => {}
    }
}

pub(super) fn tick(me: &mut Me, w: &mut Arena) {
    let does = me.f.does(me.kind);
    if me.f.step != Step::Enter && does != Does::OutOfOrder && knocked(me, w) {
        me.f.call(OUT);
        return;
    }
    let Some(s) = w.nearest(me.e.dir) else { return };
    let to = me.toward(s.dir);
    let far = w.arc(me.e.dir, s.dir);
    // what it is shot with it keeps, for now
    if does == Does::Keeps && me.e.flash > 0.4 {
        me.f.extra = (me.f.extra + 1.6 * me.dt).min((CANS.1 - CANS.0) as f32);
    }
    match (me.f.step, does) {
        (Step::Strike, Does::Keeps) => {
            me.turn(to, 4.0);
            // across the mouth of a goal that is not there, and never nearer than it has to be
            let side = me.e.dir.cross(to);
            let sway = (me.f.clock * 1.5).sin();
            let along = ((far - OFF) * 0.9).clamp(-1.0, 1.4);
            let go = to * along + side * sway;
            me.e.dir = sphere::advance(me.e.dir, go * SHUFFLES, w.planet.radius, me.dt).0;
            me.f.way = flat(me.f.way, me.e.dir);
        }
        (Step::Warn, Does::Serves) if me.through() < 0.55 => {
            let ahead = me.toward(w.ahead(&s, 0.35));
            me.turn(ahead, 5.0);
        }
        (Step::Warn | Step::Rest, _) => me.turn(to, 1.4),
        _ => {}
    }
}

/// Somebody has skated into it, or one of its own has been sent its way, or the ice has gone.
fn knocked(me: &mut Me, w: &mut Arena) -> bool {
    let here = me.e.dir;
    if w.under_water(here) {
        w.hits.write(HitMsg { source: None, target: me.id, amount: me.e.max_hp * CHECK.2, crit: false, knock: Vec3::ZERO, by: HitBy::Other });
        return true;
    }
    for s in w.souls.clone() {
        let into = s.vel.dot(toward(s.dir, here).unwrap_or(Vec3::ZERO));
        if s.high < 3.0 && w.arc(here, s.dir) < CHECK.0 && into > CHECK.1 {
            // (it was going to say something about that)
            w.hits.write(HitMsg { source: Some(s.id), target: me.id, amount: me.e.max_hp * CHECK.2, crit: true, knock: Vec3::ZERO, by: HitBy::Other });
            let away = -toward(s.dir, here).unwrap_or(me.f.way);
            w.throw(&s, 5.0, away * (into + 5.0));
            me.f.way = flat(away, here);
            w.ledger.checked += 1;
            return true;
        }
    }
    let sent = w.crowd.iter().find(|e| {
        e.hp > 0.0 && e.knock.length() > SENT && w.arc(here, e.dir) < 2.3 && e.knock.dot(toward(e.dir, here).unwrap_or(Vec3::ZERO)) > 0.0
    });
    if sent.is_some() {
        w.hits.write(HitMsg { source: None, target: me.id, amount: me.e.max_hp * CHECK.2 * 0.7, crit: false, knock: Vec3::ZERO, by: HitBy::Other });
        w.ledger.sent += 1;
        return true;
    }
    false
}

/// Flat on its back it rocks a little; on its knees it is lower than it was.
pub(super) fn guard(f: &Fight, g: &mut Guard) {
    g.take = match (f.step, f.does(TheGoalie)) {
        (_, Does::OutOfOrder) => DOWN,
        // (its hatch is open, and both its hands are)
        (Step::Strike | Step::Rest, Does::Serves) | (Step::Rest, Does::Drops) => 1.0,
        _ => LETS_IN,
    };
}

pub(super) fn threats(f: &Fight, dir: Vec3, out: &mut Vec<Threat>) {
    let (left, whole) = (f.left(TheGoalie), f.whole(TheGoalie));
    match (f.step, f.does(TheGoalie)) {
        (Step::Warn, Does::Serves) => {
            out.extend(ways(f, dir).map(|way| Threat::coming(Shape::Stripe { from: dir, way, start: 1.6, long: LANE.0, half: LANE.1 }, left, whole)));
        }
        (Step::Warn, Does::Drops) => out.push(Threat::coming(Shape::Wave { at: dir, r: 1.4, deep: WASH.1, pace: WASH.0 }, left, whole).high(WASH.2)),
        (Step::Strike, Does::Drops) => {
            out.push(Threat::during(Shape::Wave { at: dir, r: 1.4 + WASH.0 * f.t, deep: WASH.1, pace: WASH.0 }).high(WASH.2).worth(0.8).throws(6.0, 6.0));
        }
        _ => {}
    }
}
