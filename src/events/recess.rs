//! RECESS: a school bell, and the whole horde drops what it was doing and plays. They skip, they chase
//! each other in a ring, they hop squares; for six seconds nobody wants anything from him, and nobody
//! shoots, unless he starts it. Then a ball falls out of the sky, five metres across and lemon yellow.
//! Whatever hits it sends it off, away from whoever did, once round the world, over everybody in its
//! way and over every toy that stands in it; and then it is back, from behind. Second bell: they all
//! stop, and look at him. (docs/ACT_THREE.md §5)
//!
//! Its scenes hang on the age of the event, and two things that somebody decides: where the ball comes
//! down (the host, a moment before it can be seen: `On::at`), and what is done to the peace or to the
//! ball (`On::cue`: before the ball is there it means that he has started it, after that it is the kick,
//! and says which way). Where the ball is, how high it bounces, and whom it bowls over is worked out from
//! that alone, on every machine alike; so a joiner's own body is thrown by the ball he sees.

pub mod play;

use super::{level, ramp, Event, EventKind, On};
use crate::bits::Bits;
use crate::content::planets::PlanetKind;
use crate::enemies::{Boss, Buried, Enemy};
use crate::fx;
use crate::interact::Pot;
use crate::messages::{HitBy, HitMsg};
use crate::planet::{CurrentPlanet, PropColliders};
use crate::player::{InputIntent, Player};
use crate::run::scaling::{living_party, Scaling};
use crate::run::{PlayerState, RunState};
use crate::sphere;
use crate::techs::{slam_reach, MoveTech, TechFx, TechFxMsg};
use bevy::prelude::*;
use std::collections::HashSet;
use std::f32::consts::{PI, TAU};

// ---- the timetable (seconds of the event)

/// They let go of what they were at, each in his own time, and are at play by the second of these.
pub const LETS_GO: (f32, f32) = (0.35, 1.0);
/// They stop, and look up: something is coming down.
const LOOKS_UP: f32 = 6.45;
/// The host says where the ball will be (nobody can see it yet).
const PICKS: f32 = 6.0;
/// The ball: from high up to the ground.
const FALLS: (f32, f32) = (6.5, 7.6);
/// If nobody dares, it goes by itself.
const PATIENCE: f32 = 9.6;
/// Once round the world.
const LAP: f32 = 8.2;
/// It is home; a breath; the second bell; and so long do they look at him.
const BREATH: f32 = 0.30;
const STARE: f32 = 1.25;
/// The last of it: the bell, the look, and the ball goes home as well.
pub const LAST: f32 = BREATH + STARE + 0.30;

// ---- the ball

/// How big it is (its radius, m), and how high it falls from.
pub const BIG: f32 = 2.5;
const HIGH: f32 = 90.0;
/// How it bounces when nobody has touched it: how high, one after the other (m).
const BOUNCES: [f32; 3] = [3.6, 1.1, 0.25];
/// What it does to one of them (times what the hour is worth), and which way they go.
const BLOW: f32 = 90.0;
const OVER: (f32, f32, f32) = (15.0, 5.0, 12.0);
/// And what it does to a man: up, along, aside (m/s). It is only a ball.
const TOSS: (f32, f32, f32) = (11.0, 8.0, 4.5);
const AGAIN: f32 = 1.0;
/// Near enough to have kicked it: his own body, and somebody he was hitting (from its skin, m).
const TOUCHED: f32 = 0.7;
const STRUCK: f32 = 1.4;
/// Whoever bends its way a little for it, so that it does not go straight through a house if there is
/// a way past one: this far to either side (radians).
const BENDS: f32 = 0.42;

pub fn register(app: &mut App) {
    use crate::net::is_simulating;
    app.init_resource::<Lane>().init_resource::<Tally>().init_resource::<Kicker>().add_systems(
        Update,
        (
            (who_starts_it, where_it_comes_down, wait_for_a_kick)
                .chain()
                .run_if(is_simulating)
                .after(super::conduct)
                .before(crate::combat::apply_hits),
            lay.after(super::tick).before(bowl_him).before(bowl_them),
            bowl_him.after(super::tick).before(crate::player::player_physics),
            bowl_them.run_if(is_simulating).after(crate::enemies::enemy_move).before(crate::combat::apply_hits),
        )
            .run_if(in_state(crate::AppState::InRun).and(crate::world_live)),
    );
}

pub fn register_looks(app: &mut App) {
    play::register_looks(app);
}

/// What came of it, for the staged test.
#[derive(Resource, Default, Debug, Clone)]
pub struct Tally {
    pub started: u32,
    pub kicked: u32,
    /// Whether somebody did it, and not the clock.
    pub dared: bool,
    pub bowled: u32,
    pub men: u32,
}

// ─── what the clock says ────────────────────────────────────────────────────

/// He could not leave them alone: when.
fn started(on: &On) -> Option<f32> {
    on.cue.map(|c| c.1).filter(|at| *at < FALLS.1)
}

/// The ball has been kicked: from where, and when.
pub fn kicked(on: &On) -> Option<(Vec3, f32)> {
    on.cue.filter(|c| c.1 >= FALLS.1)
}

/// How long it is, seen from now.
pub fn over(on: &On) -> f32 {
    kicked(on).map_or(f32::MAX, |(_, at)| at + LAP + LAST)
}

/// They play. (`started` ends it.)
pub fn at_play(on: &On) -> bool {
    on.age >= LETS_GO.0 && on.age < LOOKS_UP && started(on).is_none()
}

fn look_up(on: &On) -> bool {
    on.age >= LOOKS_UP && on.age < FALLS.1 && started(on).is_none()
}

/// The second bell has gone.
fn stare(on: &On) -> bool {
    let left = on.left();
    left <= STARE + 0.30 && left > 0.30
}

/// The second bell's second.
pub fn second_bell(on: &On) -> f32 {
    on.secs() - STARE - 0.30
}

pub fn spellbound(on: &On) -> bool {
    at_play(on) || look_up(on) || stare(on)
}

/// Nobody shoots, and nobody is hurt.
pub fn truce(on: &On) -> bool {
    at_play(on) || look_up(on)
}

/// How far the band puts its instruments down: they go on playing while everybody else does, and stop
/// for the look.
pub fn still(on: &On) -> f32 {
    ramp(second_bell(on) - 0.1, second_bell(on) + 0.15, on.age) * (1.0 - ramp(on.secs() - 0.30, on.secs() - 0.05, on.age))
}

/// What everybody looks at: the thing that is coming down, or whoever it is that this screen is for.
pub fn gaze(on: &On, him: Option<Vec3>, r: f32) -> Option<Vec3> {
    if look_up(on) {
        let k = ((on.age - FALLS.0) / (FALLS.1 - FALLS.0)).clamp(0.0, 1.0);
        return Some(on.at * (r + BIG + HIGH * (1.0 - k * k)));
    }
    him.filter(|_| stare(on))
}

// ─── where the ball is ──────────────────────────────────────────────────────

/// The way it rolls: which, and what it has to get over (how far along, how far to either side of that
/// it is in the air for it, and how high).
#[derive(Resource, Default, Debug)]
pub struct Lane {
    key: Option<(u32, f32)>,
    axis: Vec3,
    hops: Vec<(f32, f32, f32)>,
}

impl Lane {
    /// What stands on a line all the way round from `at`, and how bad that is.
    fn look(at: Vec3, axis: Vec3, props: &PropColliders, r: f32) -> Vec<(f32, f32, f32)> {
        let mut hops: Vec<(f32, f32, f32)> = Vec::new();
        for c in &props.0 {
            let side = (c.dir.dot(axis)).clamp(-1.0, 1.0).asin() * r;
            // (what comes up to its knee it rolls over, and what is only a post goes by)
            if side.abs() > c.radius + BIG * 0.72 || c.height < 0.5 {
                continue;
            }
            let flat = (c.dir - axis * c.dir.dot(axis)).normalize_or(at);
            let s = axis.dot(at.cross(flat)).atan2(at.dot(flat)).rem_euclid(TAU) * r;
            // (behind him where it began, it has the whole way round to come to it)
            hops.push((s, c.radius + 4.2, c.height + 0.4));
        }
        hops
    }

    /// Up over what it has to get over, `s` metres along.
    fn up(&self, s: f32, once: f32) -> f32 {
        self.hops
            .iter()
            .map(|(at, half, high)| {
                let d = (s - at + once * 0.5).rem_euclid(once) - once * 0.5;
                let k = (d / half).abs();
                // (it has to be over it for as long as that is wide)
                if k < 1.0 { high * (1.0 - k * k).powf(0.55) } else { 0.0 }
            })
            .fold(0.0, f32::max)
    }
}

/// Every machine: once, when it is kicked.
fn lay(event: Res<Event>, planet: Res<CurrentPlanet>, props: Res<PropColliders>, mut lane: ResMut<Lane>) {
    let Some(on) = event.on(EventKind::Recess) else { return };
    let Some((from, at)) = kicked(on) else { return };
    if lane.key == Some((on.seed, at)) {
        return;
    }
    let way = Some(level(on.at - from, on.at)).filter(|w| *w != Vec3::ZERO).unwrap_or(on.north);
    let axis = on.at.cross(way).normalize_or(Vec3::X);
    *lane = Lane { key: Some((on.seed, at)), axis, hops: Lane::look(on.at, axis, &props, planet.radius) };
}

/// The ball, just now.
#[derive(Clone, Copy, Debug)]
pub struct Ball {
    /// What it is over, and how high over it its underside is.
    pub dir: Vec3,
    pub up: f32,
    /// Which way it goes, and how far it has rolled.
    pub way: Vec3,
    pub ran: f32,
    /// Pressed flat, 0..1, by what it has just come down on.
    pub flat: f32,
    pub rolls: bool,
}

/// How high it is `t` seconds after it first touched the ground, and how far it is pressed into it.
fn bounces(t: f32) -> (f32, f32) {
    let g = PlanetKind::Pebble.def().gait.gravity * 1.5;
    let mut t = t;
    let mut hard = 1.0f32;
    for high in BOUNCES {
        // (it stays down for a moment, as anything does that is full of air)
        const DOWN: f32 = 0.09;
        if t < DOWN {
            return (0.0, hard * (t / DOWN * PI).sin());
        }
        t -= DOWN;
        let air = 2.0 * (2.0 * high / g).sqrt();
        if t < air {
            let k = t / air;
            return (high * 4.0 * k * (1.0 - k), 0.0);
        }
        t -= air;
        hard *= 0.55;
    }
    (0.0, 0.0)
}

pub fn ball(on: &On, lane: &Lane, r: f32) -> Option<Ball> {
    let a = on.age;
    if a < FALLS.0 {
        return None;
    }
    let north = level(on.north, on.at);
    if a < FALLS.1 {
        let k = (a - FALLS.0) / (FALLS.1 - FALLS.0);
        return Some(Ball { dir: on.at, up: HIGH * (1.0 - k * k), way: north, ran: 0.0, flat: 0.0, rolls: false });
    }
    let (up, flat) = bounces(a - FALLS.1);
    let goes = {
        // (and when the bell has gone, it goes too)
        let t = (a - second_bell(on) - 0.45).max(0.0);
        18.0 * t * t + 2.0 * t
    };
    let Some((_, at)) = kicked(on).filter(|k| lane.key == Some((on.seed, k.1)) && a >= k.1) else {
        return Some(Ball { dir: on.at, up: up + goes, way: north, ran: 0.0, flat, rolls: false });
    };
    let t = a - at;
    let once = TAU * r;
    let u = (t / LAP).min(1.0);
    // off it goes, and it has slowed down a little by the time it is home
    let ran = once * (1.22 * u - 0.22 * u * u);
    let turn = Quat::from_axis_angle(lane.axis, ran / r);
    let dir = (turn * on.at).normalize();
    // (kicked in the air, it comes down as it goes)
    let was = bounces(at - FALLS.1).0 * (1.0 - (t / 0.35).min(1.0)).powi(2);
    Some(Ball {
        dir,
        up: was.max(lane.up(ran, once)) + goes,
        way: lane.axis.cross(dir),
        ran,
        flat: 0.55 * (1.0 - t / 0.16).clamp(0.0, 1.0),
        rolls: u < 1.0,
    })
}

// ─── the host's part ────────────────────────────────────────────────────────

/// HOST: a slam, or somebody who comes sliding into them on his shell. (To walk among them is not
/// starting it. That is what it is for.)
#[allow(clippy::type_complexity)]
fn who_starts_it(
    mut event: ResMut<Event>,
    planet: Res<CurrentPlanet>,
    squad: Query<(&Player, &PlayerState)>,
    crowd: Query<&Enemy, (Without<Boss>, Without<Buried>, Without<Pot>)>,
    mut slams: MessageReader<TechFxMsg>,
    mut tally: ResMut<Tally>,
) {
    let ready = event.on(EventKind::Recess).filter(|o| at_play(o) && o.age > LETS_GO.1).is_some();
    if !ready {
        slams.clear();
        return;
    }
    let r = planet.radius;
    let near = |dir: Vec3, reach: f32| crowd.iter().any(|e| sphere::arc_dist(e.dir, dir, r) < reach + 0.5 * e.scale);
    let mut who = None;
    for m in slams.read() {
        if let TechFx::Slam { dir, power, .. } = m.fx {
            let reach = slam_reach(power);
            who = who.or((reach.t > 0.0 && near(dir, reach.radius)).then_some(dir));
        }
    }
    for (p, ps) in &squad {
        let fast = p.slide_timer > 0.0 && p.vel_t.length() > 9.5 && p.height < 1.0;
        who = who.or((!ps.dead && fast && near(p.dir, 0.8)).then_some(p.dir));
    }
    if let Some(dir) = who {
        event.set_off(dir);
        tally.started += 1;
    }
}

/// HOST: in front of somebody, where there is room for it, and not on the rails.
fn where_it_comes_down(mut event: ResMut<Event>, planet: Res<CurrentPlanet>, props: Res<PropColliders>, squad: Query<(&Player, &PlayerState, &InputIntent)>, mut done: Local<Option<u32>>) {
    let Some(on) = event.on(EventKind::Recess).filter(|o| o.age >= PICKS && o.age < FALLS.0 + 0.3 && *done != Some(o.seed)).copied() else { return };
    *done = Some(on.seed);
    let r = planet.radius;
    let standing: Vec<(Vec3, Vec3)> = squad.iter().filter(|(_, ps, _)| !ps.dead).map(|(p, _, i)| (p.dir, super::looks(p, i))).collect();
    let Some((him, ahead)) = standing.first().copied() else { return };
    let mut best = (f32::MAX, on.at);
    for i in 0..48u32 {
        let (turn, far) = ((i % 12) as f32 / 12.0 * TAU, 9.0 + 2.5 * (i / 12) as f32);
        let dir = sphere::offset_dir(him, Quat::from_axis_angle(him, turn) * ahead, far, r);
        let off = turn.min(TAU - turn);
        let mut bad = off * 2.2 + (far - 9.0) * 0.25 + on.roll(i, 31) * 0.5;
        if props.resolve(dir, 0.0, BIG + 0.8, r).is_some() {
            bad += 40.0;
        }
        bad += 6.0 * (BIG + 1.6 - crate::worlds::pebble::train::from_track(dir).1.abs()).max(0.0);
        // (not on a friend's head either)
        bad += standing.iter().map(|(d, _)| 4.0 * (BIG + 3.0 - sphere::arc_dist(*d, dir, r)).max(0.0)).sum::<f32>();
        if bad < best.0 {
            best = (bad, dir);
        }
    }
    event.put(best.1);
}

/// HOST: it lies there, and anything will do.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn wait_for_a_kick(
    mut event: ResMut<Event>,
    planet: Res<CurrentPlanet>,
    props: Res<PropColliders>,
    squad: Query<(Entity, &Player, &PlayerState)>,
    crowd: Query<&Enemy>,
    shots: Query<&crate::combat::Projectile>,
    mut hits: MessageReader<HitMsg>,
    mut slams: MessageReader<TechFxMsg>,
    mut tally: ResMut<Tally>,
    mut kicker: ResMut<Kicker>,
) {
    let ready = event.on(EventKind::Recess).filter(|o| o.age >= FALLS.1 + 0.12 && kicked(o).is_none() && o.left() > o.row().out);
    let Some(on) = ready.copied() else {
        hits.clear();
        slams.clear();
        return;
    };
    let r = planet.radius;
    let far = |dir: Vec3| sphere::arc_dist(dir, on.at, r) - BIG;
    let up = bounces(on.age - FALLS.1).0;
    // whatever flies through it...
    let mut hit: Option<(Option<Entity>, Vec3)> = None;
    if up < 1.5 {
        hit = shots.iter().find(|s| squad.contains(s.owner) && far(s.dir) < s.size * 0.5).map(|s| (Some(s.owner), sphere::offset_dir(on.at, -s.heading, 3.0, r)));
    }
    // ...or lands on it, or beside it...
    for m in slams.read() {
        if let TechFx::Slam { dir, power, .. } = m.fx {
            let reach = slam_reach(power);
            hit = hit.or((reach.t > 0.0 && far(dir) < reach.radius).then_some((None, dir)));
        }
    }
    for m in hits.read().filter(|m| m.by != HitBy::Other) {
        if hit.is_none() {
            let him = m.source.and_then(|s| squad.get(s).ok());
            let meant = crowd.get(m.target).is_ok_and(|e| far(e.dir) < STRUCK);
            hit = him.filter(|_| meant).map(|(e, p, _)| (Some(e), p.dir));
        }
    }
    // ...or his own two feet
    for (e, p, ps) in &squad {
        if hit.is_none() && !ps.dead && far(p.dir) < TOUCHED && p.height < up + 2.0 * BIG {
            hit = Some((Some(e), p.dir));
        }
    }
    let dared = hit.is_some();
    if hit.is_none() && on.age >= PATIENCE {
        let nearest = squad.iter().filter(|(.., ps)| !ps.dead).min_by(|a, b| far(a.1.dir).total_cmp(&far(b.1.dir)));
        hit = nearest.map(|(_, p, _)| (None, p.dir));
    }
    let Some((who, from)) = hit else { return };
    // straight away from there, or a little to one side of that if there is a house in the way
    let way = Some(level(on.at - from, on.at)).filter(|w| *w != Vec3::ZERO).unwrap_or(on.north);
    let mut best = (f32::MAX, way);
    for i in 0..13 {
        let off = (i as f32 / 2.0).ceil() * if i % 2 == 0 { BENDS / 6.0 } else { -BENDS / 6.0 };
        let way = Quat::from_axis_angle(on.at, off) * way;
        let axis = on.at.cross(way).normalize_or(Vec3::X);
        let bad = Lane::look(on.at, axis, &props, r).iter().map(|h| h.2 * if h.0 < 9.0 { 3.0 } else { 1.0 }).sum::<f32>() + off.abs() * 3.0;
        if bad < best.0 {
            best = (bad, way);
        }
    }
    event.cue(sphere::offset_dir(on.at, -best.1, 3.0, r));
    kicker.0 = who;
    tally.kicked += 1;
    tally.dared = dared;
}

/// HOST: who it was, for what it does on its way round is his doing.
#[derive(Resource, Default)]
pub struct Kicker(Option<Entity>);

/// HOST: over it goes. Each of them once.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn bowl_them(
    event: Res<Event>,
    lane: Res<Lane>,
    planet: Res<CurrentPlanet>,
    run: Res<RunState>,
    kicker: Res<Kicker>,
    squad: Query<&PlayerState, With<Player>>,
    crowd: Query<(Entity, &Enemy), (Without<Boss>, Without<Buried>, Without<Pot>, Without<crate::bosses::Part>)>,
    mut had: Local<HashSet<Entity>>,
    mut hits: MessageWriter<HitMsg>,
    mut tally: ResMut<Tally>,
) {
    let rolling = event.on(EventKind::Recess).and_then(|on| ball(on, &lane, planet.radius)).filter(|b| b.rolls && b.up < 1.6);
    let Some(ball) = rolling else {
        if event.on(EventKind::Recess).is_none_or(|on| kicked(on).is_none()) {
            had.clear();
        }
        return;
    };
    let worth = Scaling::for_run(&run, living_party(squad.iter())).hp;
    let side = ball.way.cross(ball.dir);
    for (id, e) in &crowd {
        if e.hp <= 0.0 || sphere::arc_dist(e.dir, ball.dir, planet.radius) > BIG * 0.86 + 0.4 * e.scale || !had.insert(id) {
            continue;
        }
        let left = level(e.dir - ball.dir, ball.dir).dot(side).signum();
        let knock = ball.way * OVER.0 + side * left * OVER.1 + e.dir * OVER.2;
        hits.write(HitMsg { source: kicker.0.filter(|k| squad.contains(*k)), target: id, amount: BLOW * worth, crit: false, knock, by: HitBy::Other });
        tally.bowled += 1;
    }
}

/// Every machine, for the bodies it moves: him too. Nobody is hurt; it is only a ball.
#[allow(clippy::type_complexity)]
fn bowl_him(
    mut commands: Commands,
    event: Res<Event>,
    lane: Res<Lane>,
    planet: Res<CurrentPlanet>,
    mut bodies: Query<(Entity, &mut Player, &mut MoveTech, &PlayerState)>,
    mut tally: ResMut<Tally>,
) {
    let Some(on) = event.on(EventKind::Recess) else { return };
    // (it is not off his foot yet)
    let away = kicked(on).is_some_and(|k| on.age - k.1 > 0.9);
    let Some(ball) = ball(on, &lane, planet.radius).filter(|b| b.rolls && away) else { return };
    let side = ball.way.cross(ball.dir);
    for (who, mut p, mut tech, ps) in &mut bodies {
        if ps.dead || tech.toss_cd > 0.0 || p.height > ball.up + 2.0 * BIG || p.height + 1.2 < ball.up {
            continue;
        }
        if sphere::arc_dist(p.dir, ball.dir, planet.radius) > BIG * 0.80 + crate::config::PLAYER_RADIUS {
            continue;
        }
        let out = if level(p.dir - ball.dir, ball.dir).dot(side) < 0.0 { -1.0 } else { 1.0 };
        tech.cancel_moves();
        tech.toss_cd = AGAIN;
        let vel = ball.way * TOSS.1 + side * out * TOSS.2;
        p.vel_t = vel - p.dir * vel.dot(p.dir);
        p.vel_r = TOSS.0;
        p.height = p.height.max(0.05);
        p.grounded = false;
        p.rising = false;
        p.jumps_used = 0;
        p.air_jumps = p.air_jumps.wrapping_add(1);
        tally.men += 1;
        let (at, up) = (planet.surface_point(p.dir) + p.dir * (0.8 + p.height), p.dir);
        commands.write_message(crate::messages::SfxAt::of(who, crate::messages::Sfx::Whoa, at));
        fx::draw(&mut commands, move |b: &mut Bits| b.of(Some(who), |b| b.cheer(at, up, 8, 5.0, crate::bits::GOLD)));
    }
}

// ─── self-check ─────────────────────────────────────────────────────────────

/// Whoever comes too late for the ball still gets the whole of the lap and of the look before the
/// event is over; the ball goes once round, never jumps, and comes home; and it hurts nobody who is
/// told in the same breath that nobody will hurt him.
pub fn self_check() -> Result<(), String> {
    let row = EventKind::Recess.row();
    if PATIENCE + LAP + LAST > row.secs + 1e-3 || (LAST - row.out).abs() > 1e-3 {
        return Err(format!("recess: it needs {:.1} s, and has {:.1}", PATIENCE + LAP + LAST, row.secs));
    }
    if !(5.0..=6.5).contains(&(LOOKS_UP - LETS_GO.0)) || PICKS + 0.4 > FALLS.0 || FALLS.1 < row.warn {
        return Err("recess: nobody gets his six seconds".into());
    }
    let r = row.world.def().radius;
    let props = PropColliders(vec![crate::planet::PropCollider { dir: sphere::offset_dir(Vec3::Y, Vec3::X, 40.0, r), radius: 2.0, height: 4.0 }]);
    for at in [FALLS.1 + 0.2, PATIENCE] {
        let mut lane = Lane { key: Some((7, at)), axis: Vec3::Y.cross(Vec3::X), hops: Vec::new() };
        lane.hops = Lane::look(Vec3::Y, lane.axis, &props, r);
        if lane.hops.len() != 1 {
            return Err("recess: the ball does not see a house in its way".into());
        }
        let on = |age: f32| On { kind: EventKind::Recess, age, seed: 7, at: Vec3::Y, north: Vec3::X, cue: Some((Vec3::NEG_X, at)) };
        let mut last: Option<Ball> = None;
        let mut over = 0.0f32;
        for i in 0..=((at + LAP) * 100.0) as i32 {
            let on = on(i as f32 * 0.01);
            let b = if on.age < at { ball(&On { cue: None, ..on }, &lane, r) } else { ball(&on, &lane, r) };
            let Some(b) = b else { continue };
            if let Some(l) = last.filter(|_| on.age > FALLS.1 + 0.02) {
                let (step, hop) = (sphere::arc_dist(l.dir, b.dir, r), (b.up - l.up).abs());
                if step > 0.25 || hop > 0.75 {
                    return Err(format!("recess: the ball jumps {step:.2} m on and {hop:.2} m up at {:.2} s", on.age));
                }
            }
            if (b.ran - 40.0).abs() < 1.5 {
                over = over.max(b.up);
            }
            last = Some(b);
        }
        if over < 4.0 {
            return Err(format!("recess: it goes through a house 4 m high ({over:.1} m up)"));
        }
        let home = last.map_or(0.0, |b| sphere::arc_dist(b.dir, Vec3::Y, r));
        if home > 0.6 {
            return Err(format!("recess: the ball does not come home ({home:.1} m off)"));
        }
        let (bell, end) = (on(at + LAP + BREATH + 0.05), on(at + LAP + LAST - 0.1));
        if !spellbound(&bell) || truce(&bell) || spellbound(&end) || on(at + 2.0).at_work() != (on(at + 2.0).left() > row.out) {
            return Err("recess: nobody looks when the bell goes".into());
        }
    }
    let quiet = On { kind: EventKind::Recess, age: 3.0, seed: 7, at: Vec3::Y, north: Vec3::X, cue: None };
    let loud = On { cue: Some((Vec3::Y, 2.0)), ..quiet };
    if !truce(&quiet) || truce(&loud) || spellbound(&loud) {
        return Err("recess: it makes no difference who starts it".into());
    }
    Ok(())
}
