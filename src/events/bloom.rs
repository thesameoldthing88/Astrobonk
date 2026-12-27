//! SPORE BLOOM, on the Dark Moon. Every fungus there is opens and lights up, and waits.
//!
//! Touch one, slam beside one, or hit somebody who is standing at one, and it sets off its
//! neighbours, and they theirs. The whole world holds its breath for as long as a cap's fuse is
//! long ([`BREATH`]); then a wave runs out from there, goes all the way round, meets itself on the
//! far side and comes home. If nobody dares, one of them goes by itself.
//!
//! **The wave hurts nobody**: it lifts whoever it goes under, him included, by as much as a small
//! joke. What hurts is what it sets off, and that is the stage's own caps (`gimmicks`), out and back
//! again, each with its ring on the ground for the whole of its fuse before the wave gets there. The
//! horde has no idea what those rings are.
//!
//! Where the wave is follows from where and when it was set off (`On::cue`) and nothing else, so
//! every machine knows it. The caps go through the host and the hazard lane, like any other cap.

pub mod looks;
pub mod sprouts;

use super::{Beats, Event, EventKind, On};
use crate::config::*;
use crate::enemies::{Boss, Enemy};
use crate::gimmicks::{prime_spore, WorldFlora};
use crate::interact::Pot;
use crate::messages::{HitBy, HitMsg};
use crate::planet::CurrentPlanet;
use crate::player::Player;
use crate::run::scaling::{living_party, Scaling};
use crate::run::{PlayerState, RunState};
use crate::sphere;
use crate::techs::{slam_reach, MoveTech, TechFx, TechFxMsg};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Seconds from the blow to the first of them going off.
pub const BREATH: f32 = SPORE_FUSE;
/// Seconds the wave takes, there and back, whatever the size of the world.
pub const LAP: f32 = 12.1;
/// Nobody has struck one by then: one goes by itself, not so near to anybody (metres). That is eight seconds
/// to read what it says, find a cap and lead a crowd to it. (It was four and a half, and the event
/// answered its own question, nine times out of eleven.)
const PATIENCE: f32 = 10.4;
const POLITE: f32 = 9.0;
/// How near the middle of a cap a blow has to land, or a body has to come (metres, for a cap of
/// size 1).
const STRUCK: f32 = 1.35;
const TOUCHED: f32 = 1.05;
/// It is home: everything alive lets go of what light it has left, all over the world at once, and
/// shuts. Seconds that takes, and then the bloom is over, however long it might have gone on waiting
/// for somebody to dare.
const LAST: f32 = 2.0;
/// A cap goes off again when the wave comes home, unless that would be on top of the first time.
const TWICE: f32 = SPORE_FUSE + 1.1;
/// The one that started it, for the horde: whoever led them there has earned it.
const HEART: f32 = 8.0;

/// What the wave does to whoever it goes under: so high, for so long (metres, seconds)...
const HOP: (f32, f32) = (1.25, 0.46);
/// ...and to him, metres a second.
const HOP_HIM: f32 = 5.2;

pub fn register(app: &mut App) {
    use crate::net::is_simulating;
    app.add_systems(
        Update,
        (
            // (together: the cap that was struck is the first that the wave goes through)
            (wait_for_a_blow, run_through)
                .chain()
                .run_if(is_simulating)
                .after(super::conduct)
                .before(crate::gimmicks::spore_sim)
                .before(crate::combat::apply_hits),
            lift_him.after(super::tick).before(crate::player::player_physics),
            // (after everybody who moves the crowd, and before anybody looks at it)
            lift_them
                .after(crate::enemies::enemy_move)
                .after(crate::bestiary::skimmer_update)
                .after(crate::netenemy::drive_proxies)
                .before(crate::horde::act),
        )
            .run_if(in_state(crate::AppState::InRun).and(crate::world_live)),
    );
}

pub fn register_looks(app: &mut App) {
    looks::register(app);
}

// ─── the wave ───────────────────────────────────────────────────────────────

/// Where it was set off, and how many seconds ago.
pub fn struck(on: &On) -> Option<(Vec3, f32)> {
    on.cue.map(|(dir, at)| (dir, on.age - at))
}

/// The second of it at which the wave is home.
pub fn home(on: &On) -> Option<f32> {
    on.cue.map(|(_, at)| at + BREATH + LAP)
}

/// The second of it at which that is that.
pub fn over(on: &On) -> f32 {
    home(on).map_or(f32::MAX, |h| h + LAST)
}

/// Metres a second.
fn speed(r: f32) -> f32 {
    TAU * r / LAP
}

/// Seconds after the blow at which it goes through whatever is `far` metres off: on its way out,
/// and on its way home.
fn passes(far: f32, r: f32) -> (f32, f32) {
    let run = far / speed(r);
    (BREATH + run, BREATH + LAP - run)
}

/// How far from where it began its front is, `since` seconds after the blow, and whether it is on
/// its way home. Nothing before it leaves, and nothing once it is back.
pub fn front(since: f32, r: f32) -> Option<(f32, bool)> {
    let ran = (since - BREATH) * speed(r);
    let half = PI * r;
    match ran {
        x if x < 0.0 || x > 2.0 * half => None,
        x if x <= half => Some((x, false)),
        x => Some((2.0 * half - x, true)),
    }
}

/// Seconds since it last went through `dir`.
pub fn gone_by(on: &On, dir: Vec3, r: f32) -> Option<f32> {
    let (from, since) = struck(on)?;
    let (out, home) = passes(sphere::arc_dist(from, dir, r), r);
    [since - home, since - out].into_iter().find(|s| *s >= 0.0)
}

/// How hard a cap that the wave has set off hits the horde, how far, and how far it sends them
/// (`gimmicks::spore_sim`). The first of them is worth leading somebody to.
pub fn burst(on: &On, dir: Vec3) -> (f32, f32, f32) {
    let first = on.cue.is_some_and(|(d, _)| d.dot(dir) > 0.999_99);
    (BLOOM_BLOW, if first { HEART } else { SPORE_RADIUS }, BLOOM_KNOCK)
}

/// How much of the band has stopped (`Event::still`): a little while they open, and altogether for
/// the breath.
pub fn still(on: &On) -> f32 {
    let open = super::along(&[(0.0, 0.0), (0.5, 0.40), (2.6, 0.40), (4.4, 0.0)], on.age);
    let breath = struck(on).map_or(0.0, |(_, s)| super::along(&[(0.0, 0.0), (0.12, 1.0), (BREATH - 0.05, 1.0), (BREATH + 0.5, 0.0)], s));
    open.max(breath)
}

// ─── the rules ──────────────────────────────────────────────────────────────

/// HOST: somebody does what he was told not to.
fn wait_for_a_blow(
    mut event: ResMut<Event>,
    planet: Res<CurrentPlanet>,
    flora: Res<WorldFlora>,
    squad: Query<(Entity, &Player, &PlayerState)>,
    crowd: Query<&Enemy>,
    mut hits: MessageReader<HitMsg>,
    mut slams: MessageReader<TechFxMsg>,
) {
    let ready = event.on(EventKind::Bloom).filter(|o| o.cue.is_none() && o.at_work()).map(|o| o.age);
    let Some(age) = ready else {
        hits.clear();
        slams.clear();
        return;
    };
    let r = planet.radius;
    let at = |dir: Vec3, reach: f32| {
        let near = |pl: &&crate::gimmicks::Plant| sphere::arc_dist(pl.dir, dir, r) < reach + 0.6 * (pl.scale - 1.0);
        flora.plants.iter().find(near).map(|pl| pl.dir)
    };
    let standing = || squad.iter().filter(|(.., ps)| !ps.dead);
    // his own body...
    let mut hit = standing().filter(|(_, p, _)| p.height < 1.6).find_map(|(_, p, _)| at(p.dir, TOUCHED));
    // ...a slam...
    for m in slams.read() {
        if let TechFx::Slam { dir, power, .. } = m.fx {
            let reach = slam_reach(power);
            hit = hit.or_else(|| (reach.t > 0.0).then(|| at(dir, reach.radius)).flatten());
        }
    }
    // ...or a blow meant for somebody who was standing at it
    for m in hits.read().filter(|m| m.by != HitBy::Other && m.source.is_some_and(|s| squad.contains(s))) {
        if hit.is_none() {
            hit = crowd.get(m.target).ok().and_then(|en| at(en.dir, STRUCK));
        }
    }
    if hit.is_none() && age >= PATIENCE {
        let room = |dir: Vec3| standing().map(|(_, p, _)| sphere::arc_dist(p.dir, dir, r)).fold(f32::MAX, f32::min);
        let polite = flora.plants.iter().map(|pl| (pl.dir, room(pl.dir))).filter(|(_, d)| *d > POLITE);
        hit = polite.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(dir, _)| dir);
    }
    if let Some(dir) = hit {
        event.set_off(dir);
    }
}

/// HOST: every cap lights its fuse as long before the wave gets to it as a fuse is long.
fn run_through(
    mut commands: Commands,
    event: Res<Event>,
    planet: Res<CurrentPlanet>,
    flora: Res<WorldFlora>,
    run: Res<RunState>,
    squad: Query<&PlayerState, With<Player>>,
    mut beats: Local<Beats>,
) {
    let Some(on) = event.on(EventKind::Bloom) else { return };
    beats.look(on);
    let Some((from, at)) = on.cue.filter(|_| on.at_work()) else { return };
    let sc = Scaling::for_run(&run, living_party(squad.iter()));
    for (i, pl) in flora.plants.iter().enumerate() {
        let (out, home) = passes(sphere::arc_dist(from, pl.dir, planet.radius), planet.radius);
        if beats.passed(at + out - SPORE_FUSE) || (home - out > TWICE && beats.passed(at + home - SPORE_FUSE)) {
            prime_spore(&mut commands, &planet, &sc, i as u16, pl.dir);
        }
    }
}

/// Every machine, for the bodies it moves: the wave goes by under him. (Not if he is on a rail or on
/// his shell: that would be taking something away.)
fn lift_him(time: Res<Time>, event: Res<Event>, planet: Res<CurrentPlanet>, mut q: Query<(&mut Player, &MoveTech)>) {
    let Some(on) = event.on(EventKind::Bloom).filter(|o| o.cue.is_some()) else { return };
    let dt = time.delta_secs();
    for (mut p, tech) in &mut q {
        if p.grounded && tech.grind.is_none() && p.slide_timer <= 0.0 && gone_by(on, p.dir, planet.radius).is_some_and(|s| s < dt) {
            p.vel_r = p.vel_r.max(HOP_HIM);
            p.grounded = false;
        }
    }
}

/// Every machine: and under each of them. It is only their picture that hops.
#[allow(clippy::type_complexity)]
fn lift_them(event: Res<Event>, planet: Res<CurrentPlanet>, mut q: Query<(&Enemy, &mut Transform), (Without<Boss>, Without<crate::bosses::Part>, Without<crate::bosses::Clings>, Without<Pot>)>) {
    let Some(on) = event.on(EventKind::Bloom).filter(|o| o.cue.is_some()) else { return };
    for (en, mut tf) in &mut q {
        if let Some(k) = gone_by(on, en.dir, planet.radius).map(|s| s / HOP.1).filter(|k| *k < 1.0) {
            tf.translation += en.dir * HOP.0 * 4.0 * k * (1.0 - k);
        }
    }
}

// ─── self-check ─────────────────────────────────────────────────────────────

/// There and back is over before the bloom is, even if nobody touches one; every cap has the whole
/// of its fuse before the wave gets to it; and no cap goes off on top of itself.
pub fn self_check() -> Result<(), String> {
    let row = EventKind::Bloom.row();
    let r = row.world.def().radius;
    if PATIENCE < row.warn + 8.0 || PATIENCE + BREATH + LAP + LAST > row.secs + 1e-3 || LAST < row.out {
        return Err("bloom: the wave is not home before it is over".into());
    }
    let mut last = -1.0f32;
    for i in 0..=400 {
        let since = i as f32 * 0.04;
        let Some((far, home)) = front(since, r) else { continue };
        let gone = if home { 2.0 * PI * r - far } else { far };
        if gone < last || gone > last + 0.04 * speed(r) + 0.01 && last >= 0.0 {
            return Err(format!("bloom: the wave jumps at {since} s"));
        }
        last = gone;
        let (a, b) = passes(far, r);
        if (if home { b } else { a } - since).abs() > 1e-3 {
            return Err(format!("bloom: the wave is at {far:.1} m at {since:.2} s, and says it comes by at {a:.2} and {b:.2}"));
        }
    }
    if last < 1.98 * PI * r {
        return Err("bloom: the wave never comes home".into());
    }
    let (out, home) = passes(0.0, r);
    if out != BREATH || home != BREATH + LAP {
        return Err("bloom: it does not end where it began".into());
    }
    Ok(())
}
