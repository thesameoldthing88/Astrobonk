//! FALLING STARS. They come up over the horizon ahead of him, one after the other out of the same
//! quarter of the sky, and every one of them has its ring on the ground before it is in the
//! picture. Whoever stands in the ring when it comes down is hurt, whoever of the horde does is
//! gone, and in the middle of the burn lies a star, made of gold. So the danger is where the money
//! is, and it is his own fault every time.
//!
//! **Where.** Thirty of them fall all over the world, at places every machine works out from the
//! event's seed ([`far`]). The others are meant for somebody: the host drops one near every
//! astronaut every second or two ([`send_down`]). Every other one of those is in his way: it lands
//! where he will be if he runs on as he does, so that he has to do something about it, and does it
//! in front of him. The rest fall where the horde stands thickest. Never two rings on top of each
//! other; and they all go over the wire (`EventFx::Star`). One of them, once, is big, takes longer,
//! and has something better in it.
//!
//! **Fair.** The ring is a `Telegraph` like any other, so it fills, bites and streams as they all
//! do. It is out for at least [`WARNS`] seconds, and it is in his picture when it is painted
//! ([`in_his_picture`]). Whoever has not had it in his picture for as long as it takes to step out of it
//! ([`SEEN`]) is not hurt by it, and that is asked of every one of them for himself ([`Watched`]): red is
//! red for everybody who has looked. And whoever is hemmed in gets his beside him, on top of whoever is
//! hemming him in: it is the way out, not the end.
//!
//! **What they pay.** The danger is where the money is, so it is those that were sent after somebody
//! that have a star in the hole; whoever fetches every one of his has a chest and a half ([`worth`]). The
//! thirty threaten nobody, and there is a coin or two in theirs.

use super::{level, looks, ramp, Air, Beats, Event, EventFx, EventFxMsg, EventKind, On};
use crate::bits::{Bit, Bits, Shape, CREAM, GOLD, WHITE_HOT};
use crate::config::*;
use crate::enemies::{SpatialHash, Telegraph};
use crate::messages::{HitBy, HitMsg, Sfx, SfxAt};
use crate::peril::Paper;
use crate::pickups::{toss_pickup, Pickup, PickupAssets, PickupKind};
use crate::planet::{CurrentPlanet, PropColliders, StageScoped};
use crate::player::{InputIntent, LocalPlayer, Player, PlayerRig};
use crate::run::scaling::{living_party, Scaling};
use crate::run::{PlayerState, PowerupKind, RunState};
use crate::sphere;
use bevy::prelude::*;
use bevy::platform::collections::HashMap;
use std::f32::consts::TAU;

/// The first of them lands so many seconds in, and the last.
const FALL: (f32, f32) = (3.7, 18.2);
/// How many over the whole world.
const FAR: u32 = 30;
/// Seconds of ring before one lands: the first, the last, the big one.
const WARNS: (f32, f32, f32) = (2.0, 1.65, 2.6);
/// Seconds between two for the same astronaut, as it begins and as it ends (less than two, whatever
/// happens: that is a promise).
const EVERY: (f32, f32) = (1.75, 1.05);
/// Metres of ring; of the big one.
const RING: (f32, f32) = (3.0, 4.4);
/// The big one comes to the first who is due after this.
const BIG_AT: f32 = 8.5;

/// How long before it lands one comes over the horizon, how far off that is, and how high up it is
/// then (metres).
const FLIES: f32 = 1.35;
const FROM: f32 = 62.0;
const HIGH: f32 = 12.0;

/// One on its way down, on this machine.
#[derive(Component)]
pub struct FallingStar {
    pub dir: Vec3,
    pub left: f32,
    pub big: bool,
    /// It was sent after somebody, and is worth fetching. (The host's to know: what falls out of it is his.)
    sent: bool,
    /// Which way it comes from, over the ground: settled as it comes into the picture.
    way: Option<Vec3>,
}

/// Seconds he must have had its ring in his picture before one can hurt him: to see it, and to walk out of it.
pub const SEEN: f32 = 0.9;

/// HOST: who has seen this ring, for how long; and who was standing in it with no way out as it was painted.
#[derive(Component, Default)]
pub struct Watched {
    seen: HashMap<Entity, f32>,
    stuck: Vec<Entity>,
}

impl Watched {
    pub fn spares(&self, who: Entity) -> bool {
        self.stuck.contains(&who) || self.seen.get(&who).is_none_or(|s| *s < SEEN)
    }
}

/// What is left of it: a hole in the shape of a star, and hot.
///
/// (It was a round burn with a glowing rim at first. A ring on the ground is where something is about
/// to land, and this is where something has.)
#[derive(Component)]
pub struct Crater {
    pub dir: Vec3,
    pub age: f32,
    /// Where it lies: its middle, and half way out and all the way to every place on its edge. (It goes
    /// nowhere, so the ground is asked only once.)
    mid: Vec3,
    lay: Vec<[Vec3; 2]>,
}

/// Seconds until it is ground again, and how much of its ring the hole takes up.
const COOLS: f32 = 5.0;
const HOLE: f32 = 0.70;

pub fn register(app: &mut App) {
    use crate::net::is_simulating;
    app.add_systems(
        Update,
        (far, send_down.run_if(is_simulating), catch, keep_watch.run_if(is_simulating).before(crate::enemies::telegraphs), come_down)
            .chain()
            .after(super::conduct)
            .after(crate::enemies::rebuild_hash)
            .before(crate::combat::apply_hits)
            .run_if(in_state(crate::AppState::InRun).and(crate::world_live)),
    );
}

pub fn register_looks(app: &mut App) {
    app.add_systems(
        Update,
        (draw_the_shower, draw_stars, draw_craters, shards_shine)
            .chain()
            .after(come_down)
            .after(crate::bits::step)
            .before(crate::bits::paint)
            .run_if(in_state(crate::AppState::InRun).and(resource_exists::<CurrentPlanet>)),
    );
}

/// The sky gets out of their way: all of it goes a deeper blue, so that each of them is the
/// brightest thing in it.
pub fn air(on: &On) -> Air {
    let k = ramp(0.0, on.row().warn, on.age) * ramp(0.0, on.row().out, on.left());
    Air { sun: 1.0 - 0.30 * k, light: 1.0 - 0.10 * k, tint: Vec3::new(0.55, 0.66, 1.0), share: 0.22 * k, veil: Vec3::new(0.09, 0.12, 0.35).extend(0.60 * k), shut: 0.0 }
}

// ─── where, and when ────────────────────────────────────────────────────────

/// The `i`th of those that fall on nobody in particular: when it lands, and where.
fn one_of_the_thirty(on: &On, i: u32) -> (f32, Vec3) {
    let at = FALL.0 + (i as f32 + on.roll(i, 0)) / FAR as f32 * (FALL.1 - FALL.0);
    let (y, round) = (on.roll_in(i, 1, -1.0, 1.0), on.roll_in(i, 2, 0.0, TAU));
    let r = (1.0 - y * y).sqrt();
    (at, Vec3::new(r * round.cos(), y, r * round.sin()).normalize())
}

/// Seconds of ring for one that lands at `at`.
fn warning(at: f32) -> f32 {
    WARNS.0 + (WARNS.1 - WARNS.0) * ((at - FALL.0) / (FALL.1 - FALL.0)).clamp(0.0, 1.0)
}

fn ring(big: bool) -> f32 {
    if big { RING.1 } else { RING.0 }
}

/// Every machine: those that everybody can work out.
fn far(event: Res<Event>, mut beats: Local<Beats>, mut out: MessageWriter<EventFxMsg>) {
    let Some(on) = event.on(EventKind::Stars) else { return };
    beats.look(on);
    if on.left() < on.row().out {
        return;
    }
    for i in 0..FAR {
        let (at, dir) = one_of_the_thirty(on, i);
        if beats.passed(at - warning(at)) {
            // (from the wire, as far as the wire is concerned: it has nothing to tell anybody)
            out.write(EventFxMsg { fx: EventFx::Star { dir, secs: (at - on.age).max(0.1), big: false }, from_wire: true });
        }
    }
}

/// Eight ways out of where he stands, and whether nearly all of them are shut.
fn hemmed_in(dir: Vec3, planet: &CurrentPlanet, hash: &SpatialHash, props: Option<&PropColliders>) -> bool {
    let (t, b) = sphere::tangent_frame(dir);
    let shut = (0..8)
        .filter(|k| {
            let a = *k as f32 / 8.0 * TAU;
            let out = t * a.cos() + b * a.sin();
            [1.8f32, 3.6].iter().any(|far| {
                let d = sphere::offset_dir(dir, out, *far, planet.radius);
                let spot = planet.surface_point(d) + d * 0.6;
                let solid = props.is_some_and(|p| p.0.iter().any(|c| sphere::arc_dist(c.dir, d, planet.radius) < c.radius + 0.5));
                solid || hash.near(spot, 1.2).filter(|(_, p)| p.distance(spot) < 1.2).count() >= 2
            })
        })
        .count();
    shut >= 6
}

/// Whether a ring there is in the picture of somebody who looks along `fwd`: his lens stands so far
/// behind him, sees so far to either side, and not the ground at its own feet.
pub fn in_his_picture(him: Vec3, fwd: Vec3, d: Vec3, r: f32) -> bool {
    let to = level(d, him) * sphere::arc_dist(him, d, r);
    let (ahead, aside) = (to.dot(fwd), to.dot(fwd.cross(him)).abs());
    (-1.5..28.0).contains(&ahead) && aside < (ahead + 6.0) * 0.8
}

/// What has been sent so far: in all, and to each of them (when he is due the next, and how many he
/// has had).
#[derive(Default)]
struct Sent {
    seed: Option<u32>,
    turns: HashMap<Entity, (f32, u32)>,
    n: u32,
    big: bool,
}

impl Sent {
    /// Is it his turn, for one that takes so long? And is it meant for him, or for the crowd in front
    /// of him: every other one HE gets is, and not every other one of the squad's. (With two of them that
    /// was always the first, and never his friend.) `spared`: he has just been given a friend's.
    fn turn(&mut self, who: Entity, age: f32, secs: f32, spared: impl FnOnce() -> bool) -> Option<bool> {
        let (next, had) = self.turns.entry(who).or_insert((FALL.0 - WARNS.0, 0));
        if age < *next || age + secs > FALL.1 {
            return None;
        }
        *next = age + EVERY.0 + (EVERY.1 - EVERY.0) * ((age - FALL.0) / (FALL.1 - FALL.0)).clamp(0.0, 1.0);
        if spared() {
            return None;
        }
        *had += 1;
        Some(*had % 2 == 1)
    }
}

/// HOST: one for everybody who is still standing, every second or two.
#[allow(clippy::too_many_arguments)]
fn send_down(
    event: Res<Event>,
    planet: Res<CurrentPlanet>,
    hash: Res<SpatialHash>,
    props: Option<Res<PropColliders>>,
    squad: Query<(Entity, &Player, &PlayerState, &InputIntent)>,
    falling: Query<&FallingStar>,
    mut sent: Local<Sent>,
    mut out: MessageWriter<EventFxMsg>,
) {
    let Some(on) = event.on(EventKind::Stars) else { return };
    if sent.seed != Some(on.seed) {
        *sent = Sent { seed: Some(on.seed), ..default() };
    }
    let props = props.as_deref();
    let arc = |a: Vec3, b: Vec3| sphere::arc_dist(a, b, planet.radius);
    let mut now: Vec<Vec3> = Vec::new();
    let standing = || squad.iter().filter(|q| !q.2.dead);
    // (the big one has silver in it, and there is only one: it comes down in front of whoever the seed says)
    let whose = on.seed as usize % standing().count().max(1);
    for (nth, (who, p, _, intent)) in standing().enumerate() {
        let big = !sent.big && nth == whose && on.age > BIG_AT;
        let secs = if big { WARNS.2 } else { warning(on.age) };
        // (a friend's counts for him too, if it comes down where he stands)
        let Some(aimed) = sent.turn(who, on.age, secs, || now.iter().any(|d| arc(*d, p.dir) < 8.0)) else { continue };
        let fwd = looks(p, intent);
        let seen = |d: Vec3| in_his_picture(p.dir, fwd, d, planet.radius);
        // where he will be when it lands, if he does nothing about it
        let there = sphere::advance(p.dir, p.vel_t.clamp_length_max(PLAYER_RUN_SPEED * 1.3), planet.radius, secs * 0.92).0;
        let half = std::f32::consts::PI;
        let (from, wide, near, over) = if hemmed_in(p.dir, &planet, &hash, props) {
            (p.dir, half, ring(big) + 1.5, 1.6)
        } else if big {
            (p.dir, 0.5, 9.0, 5.0)
        } else if aimed && seen(there) {
            (there, half, 0.0, 2.2)
        } else {
            (p.dir, 1.7, 4.0, 9.0)
        };
        let mut best: Option<(f32, Vec3)> = None;
        for c in 0..16u32 {
            let die = |k: u32| on.roll(1000 + sent.n * 16 + c, k);
            let way = Quat::from_axis_angle(from, (die(0) * 2.0 - 1.0) * wide) * level(fwd, from);
            let d = sphere::offset_dir(from, way, near + over * die(1), planet.radius);
            let spot = planet.surface_point(d) + d * 0.6;
            // it would rather have company
            let crowd = hash.near(spot, ring(big)).filter(|(_, q)| q.distance(spot) < ring(big)).count().min(7) as f32;
            let on_another = falling.iter().map(|f| f.dir).chain(now.iter().copied()).any(|o| arc(o, d) < RING.0 * 1.55);
            let on_a_rock = props.is_some_and(|p| p.0.iter().any(|c| arc(c.dir, d) < c.radius + 0.4));
            let score = crowd + 2.0 * die(2) - if on_another { 9.0 } else { 0.0 } - if on_a_rock { 5.0 } else { 0.0 } - if seen(d) { 0.0 } else { 20.0 };
            if best.is_none_or(|(b, _)| score > b) {
                best = Some((score, d));
            }
        }
        sent.n += 1;
        sent.big |= big;
        if let Some((_, dir)) = best {
            now.push(dir);
            out.write(EventFxMsg { fx: EventFx::Star { dir, secs, big }, from_wire: false });
        }
    }
}

/// Every machine: one has been sent. The host paints the ring (which goes to the others by itself).
#[allow(clippy::too_many_arguments)]
fn catch(
    mut commands: Commands,
    mut sent: MessageReader<EventFxMsg>,
    role: Res<crate::net::NetRole>,
    planet: Res<CurrentPlanet>,
    hash: Res<SpatialHash>,
    props: Option<Res<PropColliders>>,
    run: Res<RunState>,
    squad: Query<(Entity, &Player, &PlayerState)>,
) {
    for m in sent.read() {
        let EventFx::Star { dir, secs, big } = m.fx else { continue };
        commands.spawn((FallingStar { dir, left: secs, big, sent: !m.from_wire, way: None }, StageScoped));
        if !role.simulates() {
            continue;
        }
        let sc = Scaling::for_run(&run, living_party(squad.iter().map(|(.., ps)| ps)));
        // (one of the thirty may happen to come down on somebody who cannot get away: it will look as if he
        // had been lucky)
        let stuck = squad
            .iter()
            .filter(|(_, p, ps)| !ps.dead && sphere::arc_dist(p.dir, dir, planet.radius) < ring(big) + 0.8 && hemmed_in(p.dir, &planet, &hash, props.as_deref()))
            .map(|(e, ..)| e)
            .collect();
        let damage = STAR_DAMAGE * sc.dmg * if big { 1.5 } else { 1.0 };
        let ring = Telegraph { timer: secs, max: secs, radius: ring(big), damage, dir, ring: false };
        commands.spawn((crate::enemies::telegraph_bundle(&planet, ring), Watched { stuck, ..default() }));
    }
}

/// HOST: who has it in his picture?
fn keep_watch(time: Res<Time>, planet: Res<CurrentPlanet>, squad: Query<(Entity, &Player, &InputIntent)>, mut rings: Query<(&Telegraph, &mut Watched)>) {
    for (ring, mut w) in &mut rings {
        for (e, p, i) in &squad {
            if in_his_picture(p.dir, looks(p, i), ring.dir, planet.radius) {
                *w.seen.entry(e).or_default() += time.delta_secs();
            }
        }
    }
}

/// What one is worth: a seventh of what the next chest costs, so that it is worth it early and late. Ten or
/// eleven of them are sent after a man, and the big one counts twice.
pub fn worth(chests: u32) -> u64 {
    ((crate::interact::chest_price(chests, 0.0) as f32 * STAR_CHEST_SHARE).round() as u64).clamp(STAR_GOLD.0, STAR_GOLD.1)
}

/// Every machine: they come down, and where they do the ground opens. What that does to anybody is
/// the host's (what it does to HIM is the ring's: `enemies::telegraphs`).
#[allow(clippy::too_many_arguments)]
fn come_down(
    mut commands: Commands,
    time: Res<Time>,
    role: Res<crate::net::NetRole>,
    planet: Res<CurrentPlanet>,
    hash: Res<SpatialHash>,
    run: Res<RunState>,
    loot: Option<Res<PickupAssets>>,
    squad: Query<&PlayerState>,
    mut q: Query<(Entity, &mut FallingStar)>,
    mut hits: MessageWriter<HitMsg>,
    mut sfx: MessageWriter<SfxAt>,
) {
    let dt = time.delta_secs();
    for (e, mut s) in &mut q {
        let was = s.left;
        s.left -= dt;
        let at = planet.surface_point(s.dir);
        let (pitch, db): (f32, f32) = if s.big { (-5.0, 3.0) } else { (0.0, 0.0) };
        // (it is over when the ground is there, and lower is longer)
        let whistle = 1.05 * (-pitch / 12.0).exp2();
        if was > whistle && s.left <= whistle {
            sfx.write(SfxAt { pitch, db, ..SfxAt::new(Sfx::Starfall, at) });
        }
        if s.left > 0.0 {
            continue;
        }
        commands.entity(e).try_despawn();
        let (up, big, r) = (s.dir, s.big, ring(s.big));
        let (pitch, db) = if big { (-4.0, 4.0) } else { (0.0, 0.0) };
        sfx.write(SfxAt { pitch, db, ..SfxAt::new(Sfx::Starhit, at) });
        let on = Paper::at(&planet, up);
        let lay = outline(at.x + at.z).map(|p| [0.5, 1.0].map(|s| on.spot(p.to_angle(), p.length() * s * r * HOLE))).collect();
        commands.spawn((Crater { dir: up, age: 0.0, mid: on.spot(0.0, 0.0), lay }, StageScoped));
        crate::fx::draw(&mut commands, move |b| {
            b.boom(at + up * 0.1, up, r * 0.92, GOLD);
            b.cheer(at + up * 0.3, up, if big { 16 } else { 8 }, 8.0, GOLD);
            b.ring(at + up * 0.15, up, r * 2.1, 0.45, 0.16, CREAM);
            b.scorch(at, up, r * 0.80, 13.0);
        });
        if !role.simulates() {
            continue;
        }
        let sc = Scaling::for_run(&run, living_party(squad.iter()));
        for (target, pos) in hash.near(at + up * 0.6, r + 1.0) {
            let off = pos - at;
            if off.length() > r + 0.9 {
                continue;
            }
            let out = (off - up * off.dot(up)).normalize_or(sphere::tangent_frame(up).0);
            let amount = STAR_BLOW * sc.hp * if big { 2.5 } else { 1.0 };
            hits.write(HitMsg { source: None, target, amount, crit: big, knock: out * 24.0, by: HitBy::Other });
        }
        if let Some(loot) = &loot {
            let gold = if s.sent { PickupKind::Star(worth(run.chest_opens) * if big { 2 } else { 1 }) } else { PickupKind::Gold(STAR_FAR_GOLD) };
            toss_pickup(&mut commands, loot, &planet, up, gold, 0.2);
            if big {
                toss_pickup(&mut commands, loot, &planet, up, PickupKind::Silver(STAR_SILVER), 1.3);
                toss_pickup(&mut commands, loot, &planet, up, PickupKind::Powerup(PowerupKind::Damage2x), 1.3);
            }
        }
    }
}

// ─── what you see ───────────────────────────────────────────────────────────

/// `s` metres short of where it lands, how high it is: it comes over the horizon nearly level and
/// falls out of the sky at the end.
fn height(s: f32) -> f32 {
    HIGH * (1.0 - (-s / 13.0).exp())
}

/// Where it is with `left` seconds to go, coming from `way`.
fn place(planet: &CurrentPlanet, dir: Vec3, way: Vec3, left: f32) -> Vec3 {
    let s = FROM * (left / FLIES).max(0.0);
    let d = sphere::offset_dir(dir, way, s, planet.radius);
    // (over the datum on the way, and down to where the ground really is)
    let here = planet.surface(dir);
    d * (here + (planet.radius - here) * (s / 20.0).min(1.0) + 0.35 + height(s))
}

/// The quarter of the sky they all come from on this screen: where he looked when it began, and it
/// goes along with him (as the eclipse does), so that he can learn it.
#[derive(Default)]
struct Quarter {
    seed: Option<u32>,
    az: Vec3,
    up: Vec3,
}

/// The sky they come out of. Long before the first ring it is full of streaks, all of them going
/// away from one point on the horizon, as they do; and there are some to the end.
#[allow(clippy::too_many_arguments)]
fn draw_the_shower(
    time: Res<Time>,
    event: Res<Event>,
    planet: Res<CurrentPlanet>,
    cam: Query<&Transform, With<PlayerRig>>,
    me: Query<&Player, With<LocalPlayer>>,
    mut quarter: Local<Quarter>,
    mut live: Local<Vec<(f32, u32)>>,
    mut next: Local<f32>,
    mut bits: ResMut<Bits>,
) {
    let (Ok(cam), Some(me)) = (cam.single(), me.iter().next()) else { return };
    let Some(on) = event.on(EventKind::Stars) else {
        live.clear();
        return;
    };
    let up = me.dir;
    if quarter.seed != Some(on.seed) {
        *quarter = Quarter::of(on, cam, up);
        *next = 0.0;
        live.clear();
    }
    quarter.follow(up);
    if on.age >= *next && on.left() > 0.6 {
        // thickest while nothing has landed yet
        *next = on.age + if on.age < 3.2 { 0.055 } else { 0.21 };
        live.push((0.0, (on.age * 200.0) as u32));
    }
    let (az, right) = (quarter.az, quarter.az.cross(up).normalize_or_zero());
    // (on a world as small as this the horizon is a long way below the level of the lens, and so is
    // all of the sky that is in the picture)
    let edge = -(planet.radius / cam.translation.length().max(planet.radius)).acos();
    live.retain_mut(|(age, id)| {
        *age += time.delta_secs();
        let die = |k: u32| on.roll(5000 + *id, k);
        // (one in six is one of those that make you say something out loud)
        let grand = die(6) < 0.17;
        let k = *age / (0.45 + 0.35 * die(0)) / if grand { 1.9 } else { 1.0 };
        if k >= 1.0 {
            return false;
        }
        // up and out from the point where they come from
        let round = -0.12 + die(1) * (std::f32::consts::PI + 0.24);
        let out = Vec2::new(round.cos(), round.sin());
        let (from, long) = if grand { (0.02 + 0.10 * die(2), 0.62) } else { (0.04 + 0.34 * die(2) * out.x.abs().max(0.3), 0.22 + 0.26 * die(3)) };
        let at = |k: f32| {
            let r = from + long * k;
            let (s, e) = (out.x * r * 1.5, edge - 0.01 + out.y * r);
            cam.translation + ((az * s.cos() + right * s.sin()) * e.cos() + up * e.sin()) * 260.0
        };
        // grows, runs, and is caught up by its own tail
        let (head, tail) = (at((k * 1.25).min(1.0)), at((k * 1.25 - 0.42).max(0.0)));
        let size = die(4);
        let col = if die(5) < 0.7 { CREAM * 1.6 } else { Vec3::new(0.55, 1.35, 1.15) };
        let going = 1.0 - (k - 0.8).max(0.0) * 5.0;
        if grand {
            let pts: Vec<Vec3> = (0..=10).map(|i| at((k * 1.25 - 0.045 * i as f32).clamp(0.0, 1.0))).collect();
            bits.ribbon(pts.iter().copied(), 8.0 * going, GOLD * 1.25, 0.6);
            bits.ribbon(pts.iter().take(8).copied(), 3.8 * going, WHITE_HOT, 0.95);
            bits.add(Bit::new(Shape::Star, pts[0], up, 6.5 * going, 1.0, GOLD * 1.9).spin(*age * 7.0, 0.0).held());
            bits.add(Bit::new(Shape::Star, pts[0], up, 3.6 * going, 1.0, WHITE_HOT).spin(*age * 7.0, 0.0).held());
            return true;
        }
        bits.streak(head, tail, 1.1 + 2.6 * size * size, col, (0.5 + 0.5 * size) * going);
        if size > 0.62 {
            bits.add(Bit::new(Shape::Glint, head, up, 9.0 * size * going, 1.0, col * 1.2).held());
        }
        true
    });
}

impl Quarter {
    fn of(on: &On, cam: &Transform, up: Vec3) -> Self {
        let turned = Quat::from_axis_angle(up, on.roll_in(0, 9, -0.35, 0.35)) * level(cam.forward().as_vec3(), up);
        Self { seed: Some(on.seed), az: turned, up }
    }

    fn follow(&mut self, up: Vec3) {
        let az = level(self.az, up);
        if az != Vec3::ZERO {
            (self.az, self.up) = (az, up);
        }
    }

    /// The same way from another place on the world.
    fn at(&self, dir: Vec3) -> Vec3 {
        let a = level(Quat::from_rotation_arc(self.up.normalize_or(Vec3::Y), dir) * self.az, dir);
        if a == Vec3::ZERO { sphere::tangent_frame(dir).0 } else { a }
    }
}

/// A star that somebody has cut out and thrown at the world: five points, and a tail of light.
#[allow(clippy::too_many_arguments)]
fn draw_stars(
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    event: Res<Event>,
    me: Query<&Player, With<LocalPlayer>>,
    cam: Query<&Transform, With<PlayerRig>>,
    mut quarter: Local<Quarter>,
    mut q: Query<&mut FallingStar>,
    mut bits: ResMut<Bits>,
) {
    let up = me.iter().next().map_or(quarter.up, |p| p.dir);
    if let (Some(on), Ok(cam)) = (event.on(EventKind::Stars), cam.single()) {
        if quarter.seed != Some(on.seed) {
            *quarter = Quarter::of(on, cam, up);
        }
    }
    quarter.follow(up);
    let now = time.elapsed_secs();
    let sheds = (now * 40.0) as u32 != ((now - time.delta_secs()) * 40.0) as u32;
    for mut s in &mut q {
        if s.left > FLIES || s.left <= 0.0 {
            continue;
        }
        let (dir, left) = (s.dir, s.left);
        let way = *s.way.get_or_insert_with(|| quarter.at(dir));
        let size: f32 = if s.big { 2.0 } else { 1.0 };
        // the tail: where it has been for the last quarter of a second
        let long = (0.26 * size).min(FLIES - left);
        let pts: Vec<Vec3> = (0..=12).map(|i| place(&planet, dir, way, left + long * i as f32 / 12.0)).collect();
        let head = pts[0];
        if long > 0.02 {
            bits.ribbon(pts.iter().copied(), 1.05 * size, GOLD * 1.25, 0.55);
            bits.ribbon(pts.iter().take(9).copied(), 0.52 * size, WHITE_HOT, 0.95);
        }
        let turn = now * 9.0 + dir.x * 40.0;
        bits.add(Bit::new(Shape::Star, head, dir, 0.62 * size, 1.0, GOLD * 1.9).spin(turn, 0.0).held());
        bits.add(Bit::new(Shape::Star, head, dir, 0.36 * size, 1.0, WHITE_HOT).spin(turn, 0.0).held());
        if sheds {
            let v = (head - pts[12]).normalize_or(-way) * 9.0 + sphere::hash_dir(7, (now * 1000.0) as u32) * 3.0;
            bits.add(Bit::new(Shape::Spark, head, dir, 0.16 * size, 0.45, WHITE_HOT).to(GOLD).vel(v).drag(2.0).falls(9.0).filler());
        }
    }
}

/// The edge of the hole, from the middle, the longest of its points about 1: five of them, none quite as
/// long as the next, and places along every side, so that it lies on the ground. It ends where it
/// began.
fn outline(turn: f32) -> impl Iterator<Item = Vec2> {
    const SIDE: usize = 3;
    let tip = move |i: usize| {
        let i = i % 10;
        let out = if i % 2 == 0 { 0.92 + 0.08 * (turn * 3.7 + i as f32 * 2.1).sin() } else { 0.47 };
        Vec2::from_angle(turn + i as f32 / 10.0 * TAU) * out
    };
    (0..=10 * SIDE).map(move |j| tip(j / SIDE).lerp(tip(j / SIDE + 1), (j % SIDE) as f32 / SIDE as f32))
}

/// The hole cools, from the edge inward: white hot, gold, ember, black. Then it is ground again.
fn draw_craters(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Crater)>, mut bits: ResMut<Bits>) {
    let (black, ember, gold) = (bits.soot * 0.55, Vec3::new(1.30, 0.34, 0.05), GOLD * 1.6);
    let glow = |h: f32| {
        if h > 0.7 {
            gold.lerp(WHITE_HOT, (h - 0.7) / 0.3)
        } else if h > 0.3 {
            ember.lerp(gold, (h - 0.3) / 0.4)
        } else {
            black.lerp(ember, h.max(0.0) / 0.3)
        }
    };
    for (e, mut c) in &mut q {
        c.age += time.delta_secs();
        if c.age >= COOLS {
            commands.entity(e).try_despawn();
            continue;
        }
        if bits.behind_the_world(c.dir, RING.1) {
            continue;
        }
        let (c, there) = (&*c, ((COOLS - c.age) / 1.8).min(1.0));
        // (nobody is meant to look into it who does not like looking into things)
        let hottest = if bits.calm { 0.6 } else { 1.0 };
        let at = |row: &[Vec3; 2], s: f32| if s < 0.5 { c.mid.lerp(row[0], s * 2.0) } else { row[0].lerp(row[1], s * 2.0 - 1.0) };
        let mut star = |wide: f32, col: Vec3, alpha: f32| {
            for (from, to) in [(0.0, wide.min(0.5)), (0.5, wide)] {
                if to > from {
                    bits.floor(c.lay.iter().map(|row| [(at(row, from), col, alpha), (at(row, to), col, alpha)]));
                }
            }
        };
        star(1.0, black, 0.80 * there);
        for (wide, lasts) in [(0.80, 1.7), (0.50, 2.7)] {
            let h = 1.0 - c.age / lasts;
            if h > 0.0 {
                star(wide, glow(h * hottest), (h * 5.0).min(1.0) * 0.95);
            }
        }
        // the lip of it glows longest, and goes out here and there
        let old = c.age / 3.8;
        if old < 1.0 {
            bits.floor(c.lay.iter().enumerate().map(|(i, row)| {
                let lasts = 0.62 + 0.38 * (i as f32 * 2.4 + c.mid.x).sin();
                let alpha = ((lasts - old) * 6.0 + 1.0).clamp(0.0, 1.0) * (1.0 - old).sqrt();
                let col = glow((0.85 - old) * hottest);
                [(at(row, 1.0 - 0.07 * (1.0 - old)), col, alpha), (at(row, 1.03), col, alpha)]
            }));
        }
    }
}

/// A star on the ground says so, over the heads of whoever is in between.
fn shards_shine(time: Res<Time>, q: Query<(&Pickup, &Transform)>, mut bits: ResMut<Bits>) {
    let now = time.elapsed_secs();
    for (p, tf) in &q {
        if !matches!(p.kind, PickupKind::Star(_)) || p.flying {
            continue;
        }
        bits.shaft(tf.translation - p.dir * 0.3, 3.4, 0.26, GOLD * 1.1, 0.30);
        let beat = (now * 0.9 + p.bob).fract() / 0.16;
        if beat < 1.0 {
            let size = 0.75 * (beat * std::f32::consts::PI).sin();
            bits.add(Bit::new(Shape::Glint, tf.translation + p.dir * 0.22, p.dir, size, 1.0, WHITE_HOT).held());
        }
    }
}

/// The star that lies in the hole: five fat points, gold, a side of each in the light and a side
/// that is not.
pub fn shard_mesh() -> Mesh {
    let mut m = crate::meshkit::MeshData::new();
    let (light, deep) = (Color::srgb(1.0, 0.90, 0.42), Color::srgb(1.0, 0.62, 0.10));
    let rim = |i: usize| Vec2::from_angle(TAU * (0.25 + i as f32 / 10.0)).extend(0.0) * if i % 2 == 0 { 0.36 } else { 0.165 };
    for side in [1.0f32, -1.0] {
        let top = Vec3::new(0.0, 0.0, 0.115 * side);
        for i in 0..10 {
            let (a, b) = if side > 0.0 { (rim(i), rim(i + 1)) } else { (rim(i + 1), rim(i)) };
            m.add_tri(top, a, b, Transform::IDENTITY, if i % 2 == 0 { light } else { deep });
        }
    }
    m.build()
}

// ─── self-check ─────────────────────────────────────────────────────────────

pub fn self_check() -> Result<(), String> {
    let row = EventKind::Stars.row();
    if FALL.0 - WARNS.0 < 1.0 || WARNS.0.min(WARNS.1).min(WARNS.2) < 1.6 || EVERY.0.max(EVERY.1) >= 2.0 {
        return Err("stars: no fair warning, or not one every two seconds".into());
    }
    if FALL.1 > row.secs - row.out {
        return Err("stars: they are still landing while it is leaving".into());
    }
    // he has time to walk out of the middle of the biggest ring there is, and to spare
    let slowest = PLAYER_RUN_SPEED * 0.55;
    if (RING.1 + 0.6) / slowest > WARNS.2 - 0.4 || (RING.0 + 0.6) / slowest > WARNS.1 - 0.4 {
        return Err("stars: somebody slow cannot get out of a ring".into());
    }
    for seed in 0..40u32 {
        let on = On { kind: EventKind::Stars, age: 0.0, seed, at: Vec3::Y, north: Vec3::X, cue: None };
        let (mut last, mut north) = (0.0f32, 0);
        for i in 0..FAR {
            let (at, dir) = one_of_the_thirty(&on, i);
            if at < last || !(FALL.0..=FALL.1).contains(&at) || !dir.is_normalized() || at - warning(at) < 1.0 {
                return Err(format!("stars: number {i} of seed {seed} lands at {at:.1} s"));
            }
            last = at;
            north += (dir.y > 0.0) as i32;
        }
        if !(4..=26).contains(&north) {
            return Err(format!("stars: {north} of {FAR} on one half of the world (seed {seed})"));
        }
    }
    for kind in crate::content::planets::PlanetKind::ALL {
        let planet = CurrentPlanet::from_kind(kind);
        for i in 0..40u32 {
            let dir = sphere::hash_dir(3, i);
            if place(&planet, dir, sphere::tangent_frame(dir).0, 0.0).distance(planet.surface_point(dir)) > 0.5 {
                return Err("stars: one does not land where its ring is".into());
            }
        }
    }
    // each of two has his own, and half of those are meant for him
    let mut world = World::new();
    let two = [world.spawn_empty().id(), world.spawn_empty().id()];
    let (mut sent, mut got) = (Sent::default(), [(0u32, 0u32); 2]);
    for tick in 0..(row.secs * 60.0) as u32 {
        let age = tick as f32 / 60.0;
        for (who, (all, his)) in two.into_iter().zip(&mut got) {
            if let Some(meant) = sent.turn(who, age, warning(age), || false) {
                *all += 1;
                *his += u32::from(meant);
            }
        }
    }
    if got.iter().any(|(all, his)| *all < 9 || his.abs_diff(all - his) > 1) {
        return Err(format!("stars: of two, one gets {} and {} are meant for him, the other {} and {}", got[0].0, got[0].1, got[1].0, got[1].1));
    }
    // the hole is shut all the way round, has five points, and is no bigger than its ring was
    for turn in [0.0f32, 1.3, -47.0] {
        let edge: Vec<Vec2> = outline(turn).collect();
        let far = |i: usize| edge[i % (edge.len() - 1)].length();
        let points = (1..edge.len()).filter(|&i| far(i) > far(i - 1) && far(i) > far(i + 1)).count();
        if edge[0].distance(edge[edge.len() - 1]) > 1e-4 || points != 5 || edge.iter().any(|p| p.length() * HOLE > 0.9) {
            return Err(format!("stars: what one leaves is no star ({points} points)"));
        }
    }
    // whoever fetches every one of his has a chest, and never two, however many he has opened
    for chests in 0..12 {
        let (all, price) = ((got[0].0 as u64 + 1) * worth(chests), crate::interact::chest_price(chests, 0.0));
        if all > 2 * price || all < price && worth(chests) < STAR_GOLD.1 {
            return Err(format!("stars: a shower is worth {all} where a chest costs {price}"));
        }
    }
    if u64::from(FAR) * STAR_FAR_GOLD > 4 * crate::interact::chest_price(0, 0.0) || STAR_FAR_GOLD >= worth(0) {
        return Err("stars: those that threaten nobody pay as well as those that do".into());
    }
    // and a ring hurts whoever has had the time to look at it, whatever his friend was looking at
    let mut w = Watched::default();
    w.seen.insert(two[0], SEEN + 0.1);
    w.seen.insert(two[1], SEEN - 0.1);
    if w.spares(two[0]) || !w.spares(two[1]) || SEEN + 0.4 > WARNS.1 {
        return Err("stars: somebody pays for where his friend looks".into());
    }
    Ok(())
}
