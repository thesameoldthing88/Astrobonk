//! THE RESURFACER, Brrrr-9: the loneliest machine there is. It has kept this ice for forty years,
//! nobody has come, and it has never been smoother. Then somebody comes, and SCRATCHES it.
//!
//! * **The shift.** It drives its lanes. Behind it the ice is new: no grip at all, and every line
//!   anybody has drawn is gone. It goes out of its way for a mark: so it can be steered, by drawing.
//!   A ring cut in front of it, and its front axle goes in: four seconds, with its bonnet open.
//! * **The buzzer.** The floodlights go out, all but its own two. The board counts down from twenty,
//!   and it looks for you by headlamp. At nought the horn goes and so does it, twice as fast, and it
//!   cannot turn.
//! * **Overtime.** It tips its tank: a wall of snow, right round the world, with one ramp in it. Now
//!   it is empty, and light, and slides as badly as anybody. Whatever hits it, moves it. Bonk it into
//!   the goal, three times.
//!
//! It never wanted anything but nice ice; and afterwards that is what there is.

use super::arena::{Arena, Me};
use super::*;
use crate::content::enemies::BossKind::TheResurfacer;
use crate::worlds::brrrr9::cut::Rink;
use crate::worlds::brrrr9::lay;

/// The lamps have gone out one after the other; and when they come on again it is there.
pub const STROKE: f32 = 1.5;
const AXLE: u8 = 2;

pub const PHASES: [Phase; 3] = [
    Phase {
        name: "",
        until: 0.66,
        enter: 3.4,
        moves: &[m(Does::Shift, 0.0, 6.5, 0.0), m(Does::Surge, 1.15, 1.25, 1.4), m(Does::Axle, 0.0, 4.0, 0.6)],
        round: 2,
    },
    Phase {
        name: "THE BUZZER",
        until: 0.33,
        enter: 2.6,
        moves: &[m(Does::Hunts, 0.0, BUZZER, 0.0), m(Does::Rockets, 1.25, 2.9, 3.0), m(Does::Axle, 0.0, 4.0, 0.6)],
        round: 2,
    },
    Phase {
        name: "OVERTIME",
        until: 0.0,
        enter: 2.4,
        moves: &[
            m(Does::ToCentre, 0.0, 6.0, 0.0),
            m(Does::Tips, 1.5, 6.5, 0.0),
            m(Does::Adrift, 0.0, 13.0, 0.0),
            m(Does::Scored, 0.0, 2.8, 0.0),
            m(Does::Clean, 0.0, 5.2, 0.0),
        ],
        round: 3,
    },
];

/// What the board counts down from.
pub const BUZZER: f32 = 20.0;
/// On its shift, when it has seen a mark, by headlamp, at a run, and after the horn (m/s).
const SHIFT: f32 = 6.6;
const TO_A_MARK: f32 = 9.2;
const BY_LAMP: f32 = 9.0;
const SURGES: f32 = 17.0;
const ROCKET: f32 = 23.0;
/// How far ahead of its middle its front axle is, and its wide side.
const FRONT: f32 = 2.6;
pub const HALF: f32 = 2.0;
/// It sees a mark from so far off.
const SEES: f32 = 34.0;
/// Its headlamps: how far, and how wide.
pub const BEAM: (f32, f32) = (27.0, 0.42);
/// The wall: how fast, how deep, and higher than anybody jumps by himself; the ramp in it, half as
/// wide as this, and what it does.
pub const WALL: (f32, f32, f32) = (13.0, 1.5, 2.6);
pub const RAMP: (f32, f32) = (4.6, 12.0);
/// Empty: how fast it slides at most, and how soon it stops.
const LIGHT: f32 = 19.0;
const RUBS: f32 = 1.3;
/// What a goal costs it.
const GOAL: f32 = 0.11;
/// The width of its blade: what is as smooth behind it as nothing else is.
pub const BLADE: f32 = 2.5;

pub fn nose(dir: Vec3, way: Vec3, radius: f32) -> Vec3 {
    sphere::offset_dir(dir, way, FRONT, radius)
}

/// How much of the floodlights is on, as far as it is concerned.
pub fn lamps(f: &Fight) -> f32 {
    let t = f.t;
    match (f.phase, f.step) {
        // (one mast after another)
        (0, Step::Enter) if t < STROKE => 1.0 - ((t / (STROKE * 0.8) * 4.0).ceil() * 0.25).min(1.0),
        (1, Step::Enter) => 1.0 - ((t / 1.6 * 4.0).floor() * 0.25).min(1.0),
        (1, _) => 0.0,
        (2, Step::Enter) => (t / 1.2).min(1.0),
        _ => 1.0,
    }
}

/// What the board says while it is about.
pub fn board(f: &Fight) -> Option<String> {
    match (f.step, f.does(TheResurfacer)) {
        (Step::Strike, Does::Hunts) => Some(format!("{}", f.left(TheResurfacer).ceil().max(0.0) as u32)),
        (_, Does::Rockets) => Some("0".into()),
        (Step::Strike, Does::Scored) => Some("GOAL".into()),
        (Step::Strike, Does::Clean) => Some("GG".into()),
        _ if f.phase == 2 => Some(format!("{}", f.extra as u32)),
        _ => None,
    }
}

/// How fast its engine goes round.
pub fn revs(f: &Fight) -> f32 {
    let u = f.through(TheResurfacer);
    match (f.step, f.does(TheResurfacer)) {
        (Step::Warn, Does::Surge | Does::Rockets) => 1.0 + 0.6 * u,
        (Step::Strike, Does::Surge | Does::Rockets) => 1.55,
        (Step::Strike, Does::Axle) => 1.35 + 0.15 * (f.t * 6.0).sin(),
        (Step::Strike, Does::Hunts) => 1.08,
        (_, Does::Adrift) => 0.82,
        (_, Does::Clean) => 1.0 - 0.45 * u,
        _ => 1.0,
    }
}

pub(super) fn begin(me: &mut Me, w: &mut Arena) {
    let here = me.e.dir;
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Enter, _) if me.f.phase == 1 => w.reinforce(here, 8),
        (Step::Enter, _) if me.f.phase == 2 => me.f.extra = 0.0,
        (Step::Strike, Does::ToCentre) => me.f.aim = centre(here),
        // the ramp is where it was looking: at whoever is nearest
        (Step::Warn, Does::Tips) => me.f.mark = here,
        (Step::Strike, Does::Tips) => (me.f.mark, me.f.aim) = (here, me.f.way),
        (Step::Strike, Does::Adrift | Does::Clean) => me.f.mark = Vec3::ZERO,
        _ => {}
    }
}

/// The face-off spot of the nearer rink.
fn centre(d: Vec3) -> Vec3 {
    let [a, b] = lay::rinks();
    if a.mid.dot(d) >= b.mid.dot(d) { a.mid } else { b.mid }
}

pub(super) fn tick(me: &mut Me, w: &mut Arena) {
    let radius = w.planet.radius;
    let does = me.f.does(me.kind);
    let nearest = w.nearest(me.e.dir);
    if me.f.phase < 2 && matches!(does, Does::Shift | Does::Surge | Does::Hunts | Does::Rockets) && me.f.step != Step::Enter && w.under_water(nose(me.e.dir, me.f.way, radius)) {
        w.hits.write(HitMsg { source: None, target: me.id, amount: me.e.max_hp * 0.04, crit: false, knock: Vec3::ZERO, by: HitBy::Other });
        w.ledger.axles += 1;
        me.f.call(AXLE);
        return;
    }
    match (me.f.step, does) {
        (Step::Strike, Does::Shift) => {
            // whatever is freshest and near enough: that has to go. Otherwise, up and down
            let mark = w.rink.as_ref().and_then(|r| dirt(r, me.e.dir, me.f.way, radius));
            if let Some(at) = mark {
                let to = me.toward(at);
                me.turn(to, 1.9);
                me.go(&w.planet, TO_A_MARK);
                w.ledger.steered += me.dt;
            } else {
                if let Some(s) = nearest {
                    // (its lanes happen to come nearer)
                    let to = me.toward(s.dir);
                    me.turn(to, 0.45);
                }
                me.go(&w.planet, SHIFT);
            }
        }
        (Step::Warn, Does::Surge) => {
            if let Some(s) = nearest.filter(|_| me.through() < 0.6) {
                let ahead = me.toward(w.ahead(&s, 0.4));
                me.turn(ahead, 3.2);
            }
            me.go(&w.planet, 2.0);
        }
        (Step::Strike, Does::Surge) => me.go(&w.planet, SURGES),
        (Step::Strike, Does::Hunts) => {
            let Some(s) = nearest else { return };
            let far = w.arc(me.e.dir, s.dir);
            let to = me.toward(s.dir);
            let seen = far < BEAM.0 && to.dot(me.f.way) > BEAM.1.cos();
            me.f.extra = f32::from(seen);
            if seen {
                me.turn(to, 1.7);
                me.go(&w.planet, BY_LAMP);
            } else {
                // left, right: and it does come nearer, all the while
                let sweeps = flat(Quat::from_axis_angle(me.e.dir, 0.95 * (me.f.clock * 1.1).sin()) * to, me.e.dir);
                me.turn(sweeps, 1.3);
                me.go(&w.planet, SHIFT * 0.85);
            }
        }
        (Step::Warn, Does::Rockets) if me.through() < 0.55 => {
            if let Some(s) = nearest {
                let ahead = me.toward(w.ahead(&s, 0.45));
                me.turn(ahead, 4.0);
            }
        }
        (Step::Strike, Does::Rockets) => {
            // (it does come to an end)
            let k = 1.0 - ((me.through() - 0.75) / 0.25).max(0.0) * 0.8;
            me.go(&w.planet, ROCKET * k);
        }
        (Step::Strike, Does::ToCentre) => {
            let far = w.arc(me.e.dir, me.f.aim);
            if far < 1.2 {
                me.f.t = me.f.whole(me.kind);
                return;
            }
            let to = me.toward(me.f.aim);
            me.turn(to, 3.5);
            let pace = (far / me.f.left(me.kind).max(0.4)).max(9.0);
            me.e.dir = sphere::step_toward(me.e.dir, me.f.aim, (pace * me.dt).min(far) / radius);
            me.f.way = flat(me.f.way, me.e.dir);
        }
        (Step::Warn, Does::Tips) => {
            if let Some(s) = nearest.filter(|_| me.through() < 0.5) {
                let to = me.toward(s.dir);
                me.turn(to, 2.5);
            }
            me.f.aim = me.f.way;
        }
        (Step::Strike, Does::Tips) => ramp(me, w),
        (Step::Strike, Does::Adrift) => adrift(me, w),
        (Step::Strike, Does::Scored) => {
            // back out of there. Nobody saw that
            if me.f.t > 1.2 {
                let to = centre(me.e.dir);
                let far = w.arc(me.e.dir, to);
                me.e.dir = sphere::step_toward(me.e.dir, to, (9.0 * me.dt).min(far) / radius);
                me.f.way = flat(me.f.way, me.e.dir);
                if me.f.left(me.kind) < 0.05 {
                    me.f.call(1);
                }
            }
        }
        (Step::Strike, Does::Clean) => {
            // one more lap, a small one. It is what it does
            let mid = centre(me.e.dir);
            let out = toward(mid, me.e.dir).unwrap_or(me.f.way);
            let round = flat(me.e.dir.cross(-out), me.e.dir);
            me.turn(round, 2.5);
            me.go(&w.planet, 5.5 * (1.0 - me.through()));
            if me.f.left(me.kind) < 0.1 {
                w.hits.write(HitMsg { source: None, target: me.id, amount: me.e.max_hp * 4.0, crit: false, knock: Vec3::ZERO, by: w.last_hand(me) });
                me.f.t = me.f.whole(me.kind) - 0.09;
            }
        }
        _ => {}
    }
}

/// Where there is something on its ice: the freshest of what is near, and what is in front of it
/// before what is behind.
fn dirt(rink: &Rink, here: Vec3, way: Vec3, radius: f32) -> Option<Vec3> {
    let mut best: Option<(f32, Vec3)> = None;
    for p in rink.tracks.values().flat_map(|t| t.pts.iter()) {
        let far = sphere::arc_dist(here, p.at, radius);
        if !(1.6..SEES).contains(&far) {
            continue;
        }
        let ahead = toward(here, p.at).map_or(0.0, |to| to.dot(way));
        let cost = far * (1.7 - ahead) - 0.6 * (12.0 - (rink.now - p.when));
        if best.is_none_or(|(c, _)| cost < c) {
            best = Some((cost, p.at));
        }
    }
    best.map(|(_, at)| at)
}

/// Is he in front of the one place where one gets over the wall?
pub fn on_the_ramp(f: &Fight, him: Vec3, radius: f32) -> bool {
    let (s, off) = threat::along(f.mark, flat(f.aim, f.mark), him, radius);
    s > 0.0 && off.abs() < RAMP.0 * 0.5
}

/// How far out the wall is.
pub fn wall(f: &Fight) -> Option<f32> {
    f.is(TheResurfacer, Does::Tips, Step::Strike).then(|| 2.5 + WALL.0 * f.t)
}

fn ramp(me: &mut Me, w: &mut Arena) {
    let (Some(r), radius) = (wall(me.f), w.planet.radius) else { return };
    for s in w.souls.clone() {
        let ahead = w.arc(me.f.mark, s.dir) - r;
        if s.grounded && (-0.4..2.6).contains(&ahead) && on_the_ramp(me.f, s.dir, radius) {
            let on = flat(s.vel, s.dir) * 2.0;
            w.throw(&s, RAMP.1, on);
            w.ledger.ramps += 1;
        }
    }
}

/// Whatever hits it, moves it. `mark` is how fast it goes, and where to.
fn adrift(me: &mut Me, w: &mut Arena) {
    let radius = w.planet.radius;
    let here = me.e.dir;
    let mut vel = me.f.mark - here * me.f.mark.dot(here);
    let holds = holds(me);
    let (goal, out_of) = lay::goals().into_iter().max_by(|a, b| a.0.dot(here).total_cmp(&b.0.dot(here))).unwrap();
    let home = toward(here, goal).unwrap_or(-out_of);
    // what it was shot with goes into it as a push: away from whoever it was, and somehow always a
    // little toward the goal
    let lost = holds - me.e.hp;
    if lost > 0.0 {
        let away = w.nearest(here).and_then(|s| toward(s.dir, here)).unwrap_or(home);
        let push = (lost / me.e.max_hp * 60.0).min(7.0);
        vel += (away * 0.55 + home * 0.75).normalize_or(home) * push;
        me.e.hp = holds;
    }
    // ...and a body in it, all of what he was doing
    for s in w.souls.clone() {
        let into = s.vel.dot(toward(s.dir, here).unwrap_or(Vec3::ZERO));
        if s.high < 3.0 && w.arc(here, s.dir) < 3.1 && into > 5.0 && vel.dot(s.vel.normalize_or_zero()) < into {
            vel += s.vel * 1.15;
            let back = -toward(s.dir, here).unwrap_or(me.f.way);
            w.throw(&s, 4.5, back * (into + 3.0));
            w.ledger.checked += 1;
        }
    }
    let speed = vel.length();
    // the mouth of it is a little kinder than it looks
    let far = w.arc(here, goal);
    if speed > 2.0 && far < 15.0 && vel.dot(home) > 0.45 * speed {
        vel = vel.lerp(home * speed, 1.0 - (-2.6 * me.dt).exp());
    }
    vel = vel.normalize_or_zero() * (speed.min(LIGHT) - RUBS * me.dt).max(0.0);
    let (dir, on) = sphere::advance(here, vel, radius, me.dt);
    me.e.dir = dir;
    me.f.mark = on;
    // it goes round and round as it goes
    let spins = (0.35 * vel.length()).min(3.4);
    me.f.way = flat(Quat::from_axis_angle(dir, spins * me.dt) * me.f.way, dir);
    if w.arc(dir, goal) < 2.3 && speed > 1.0 {
        me.f.extra += 1.0;
        me.e.hp = holds - GOAL * me.e.max_hp;
        me.f.aim = goal;
        w.ledger.goals += 1;
        me.f.call(if me.f.extra >= 3.0 { 4 } else { 3 });
        w.everybody.write(Everybody::feels(SHAKE_ENEMY_SLAM_MAX));
    }
}

/// How much of it there is until the next goal.
fn holds(me: &Me) -> f32 {
    me.e.max_hp * (0.33 - GOAL * me.f.extra).max(0.012)
}

pub(super) fn guard(f: &Fight, e: &Enemy, g: &mut Guard) {
    g.take = match (f.step, f.does(TheResurfacer)) {
        // its bonnet is open
        (_, Does::Axle) => 2.4,
        // it has run hot
        (Step::Rest, Does::Rockets | Does::Surge) => 1.6,
        (_, Does::Adrift) => 1.0,
        (_, Does::Clean) => if f.left(TheResurfacer) < 0.12 { 1.0 } else { 0.0 },
        (_, Does::ToCentre | Does::Tips | Does::Scored) => 0.0,
        _ => 0.55,
    };
    // (nothing but the third goal beats it)
    if f.phase == 2 && f.does(TheResurfacer) != Does::Clean {
        g.floor = e.max_hp * 0.005;
    }
}

pub(super) fn track(f: &Fight) -> (Option<Vec3>, f32) {
    // (before the lamps come on again it is nowhere)
    if f.phase == 0 && f.step == Step::Enter && f.t < STROKE { (None, -9.0) } else { (None, 0.0) }
}

pub(super) fn threats(f: &Fight, dir: Vec3, radius: f32, out: &mut Vec<Threat>) {
    let (left, whole) = (f.left(TheResurfacer), f.whole(TheResurfacer));
    let body = |worth: f32| Threat::during(Shape::Disc { at: sphere::offset_dir(dir, f.way, 0.9, radius), r: HALF + 0.35, hole: 0.0 }).high(2.6).worth(worth).throws(7.0, 9.0);
    match (f.step, f.does(TheResurfacer)) {
        (Step::Strike, Does::Shift | Does::Hunts) => out.push(body(0.8)),
        (Step::Strike, Does::ToCentre) => out.push(body(0.6)),
        (Step::Warn, does @ (Does::Surge | Does::Rockets)) => {
            let pace = if does == Does::Surge { SURGES } else { ROCKET * 0.9 };
            let long = pace * phases(TheResurfacer)[f.phase as usize].moves[f.at as usize].strike;
            out.push(Threat::coming(Shape::Stripe { from: dir, way: f.way, start: 2.6, long: long + 3.0, half: HALF + 0.2 }, left, whole));
        }
        (Step::Strike, Does::Surge | Does::Rockets) => out.push(body(1.3)),
        (Step::Warn, Does::Tips) => out.push(Threat::coming(Shape::Wave { at: dir, r: 2.5, deep: WALL.1, pace: WALL.0 }, left, whole).high(WALL.2)),
        (Step::Strike, Does::Tips) => {
            if let Some(r) = wall(f).filter(|r| *r < radius * 2.7) {
                out.push(Threat::during(Shape::Wave { at: f.mark, r, deep: WALL.1, pace: WALL.0 }).high(WALL.2).worth(0.9).throws(6.0, 10.0));
            }
        }
        _ => {}
    }
}

// ─── on every machine ───────────────────────────────────────────────────────

/// What it leaves behind it, and what is left when it has gone. Every machine works that out for
/// itself, from where the machine stands there: a line is gone where the blade has been, and the ice
/// is new.
pub fn polishes(planet: Option<Res<CurrentPlanet>>, rink: Option<ResMut<Rink>>, q: Query<(&Enemy, &Boss, &Fight)>, mut was: Local<bool>) {
    let (Some(planet), Some(mut rink)) = (planet, rink) else { return };
    let mut leaving = false;
    for (e, _, f) in q.iter().filter(|(_, b, _)| b.kind == TheResurfacer) {
        leaving = f.does(TheResurfacer) == Does::Clean;
        let drives = matches!(f.does(TheResurfacer), Does::Shift | Does::Surge | Does::Hunts | Does::Rockets | Does::ToCentre | Does::Clean) && f.step != Step::Enter;
        if drives {
            let behind = sphere::offset_dir(e.dir, -f.way, 1.6, planet.radius);
            rink.polish(behind, BLADE);
        }
        if leaving {
            // (the whole of it, from the middle outward)
            rink.smooth(e.dir, 200.0 * f.through(TheResurfacer));
        }
    }
    // and there it is: perfect
    if *was && q.iter().all(|(_, b, _)| b.kind != TheResurfacer) {
        rink.clean();
    }
    *was = leaving;
}
