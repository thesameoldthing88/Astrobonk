//! DUST DEVILS. Three of them get up over the horizon and come wandering through, each with a
//! walk of its own and with whatever it has picked up so far. They are nobody's friend and nobody's
//! enemy. What they touch goes up: a dozen of the horde at a time, round and round and off the top
//! into space. Touch one yourself and it throws you fifteen metres into the air, unhurt, and you
//! float down so slowly that there is time to look where everybody is standing. A slam out of that
//! counts one and a half times.
//!
//! **Where they are** is a sum of two slow turns round a point ([`foot`]), out of the event's seed,
//! so every machine has them in the same places. The point itself goes after the squad a little
//! faster than a stroll ([`lead_on`]; it rides with the event as `On::cue`), or anybody who runs
//! would never see them again.
//!
//! **Who is thrown.** Every machine throws the bodies it moves ([`sweep_players`]): the host all of
//! them, a joiner his own, as he sees it, and only if it is a clear hit. The host's word comes
//! after (`EventFx::Tossed`), and if he had not noticed, he goes up then.
//!
//! **The crowd** goes in at the skirt and up on a cone that gets narrower. How far from the middle
//! somebody is says how high he is ([`lift`]), so a joiner's machine needs to be told nothing: it
//! hears where they are on the ground anyway, and lifts whoever it finds that close to one.

pub mod looks;

use super::{level, ramp, Air, Event, EventFx, EventFxMsg, EventKind, On};
use crate::config::*;
use crate::enemies::{Boss, Buried, Enemy, SpatialHash, Stunned};
use crate::messages::{HitBy, HitMsg};
use crate::net::NetRole;
use crate::planet::CurrentPlanet;
use crate::player::{LocalPlayer, Player, PlayerId};
use crate::run::scaling::{living_party, Scaling};
use crate::run::{PlayerState, RunState};
use crate::sphere;
use crate::techs::MoveTech;
use bevy::prelude::*;
use std::f32::consts::TAU;

/// One of the three.
pub struct Devil {
    pub name: &'static str,
    /// How high it stands, and how near one has to come to be thrown (metres).
    pub high: f32,
    pub reach: f32,
    /// How long it takes to have somebody up at the top, and how many turns that is.
    pub up: f32,
    pub turns: f32,
    /// The way it walks: metres and radians a second of its long slow turn, and of the small one on
    /// top of it, and how far its foot swings from side to side, how often.
    long: (f32, f32),
    small: (f32, f32),
    swing: (f32, f32),
}

pub const DEVILS: [Devil; 3] = [
    // takes his time, and has a hat
    Devil { name: "the sheriff", high: 10.5, reach: 2.3, up: 1.9, turns: 2.6, long: (16.0, 0.25), small: (2.5, 0.55), swing: (0.35, 0.35) },
    // round, busy, cannot walk past anything, has all the tins
    Devil { name: "the tinker", high: 6.4, reach: 2.7, up: 1.3, turns: 2.2, long: (12.5, -0.30), small: (4.0, 1.05), swing: (0.25, 1.1) },
    // does not want to be here, and is full of cactuses
    Devil { name: "the prickly one", high: 8.2, reach: 2.2, up: 1.5, turns: 2.6, long: (14.5, 0.27), small: (1.5, -0.9), swing: (1.7, 0.72) },
];

/// How near one of the horde has to come to go in, metres from the middle, and where he leaves it.
const SKIRT: f32 = 2.6;
const TOP: f32 = 1.05;
/// How many it can hold.
const FULL: usize = 12;
/// A joiner only believes a throw this much further in, on his own machine.
const SHY: f32 = 0.7;
/// Nobody is thrown again for so long.
pub const AGAIN: f32 = 1.4;

/// The point they go round goes after the squad this fast, once the squad is so far from it, and
/// looks where they are so often.
const DRIFT: f32 = 3.4;
const LEASH: f32 = 9.0;
const LOOKS: f32 = 2.5;

pub fn register(app: &mut App) {
    use crate::net::{is_client, is_simulating};
    app.add_systems(
        Update,
        (
            lead_on.run_if(is_simulating).after(super::conduct).before(sweep_players),
            sweep_players.after(super::conduct).before(crate::player::player_physics),
            // (after everybody who moves the crowd, and before anybody looks at it)
            // (`bestiary_pose` puts a ball and a moth where they go by themselves: here they do not)
            ride.run_if(is_simulating).after(crate::enemies::enemy_move).after(crate::bestiary::skimmer_update).after(crate::bestiary::bestiary_pose).before(crate::horde::act),
            lift_proxies.run_if(is_client).after(crate::netenemy::drive_proxies).after(crate::bestiary::bestiary_pose).before(crate::horde::act),
        )
            .run_if(in_state(crate::AppState::InRun).and(crate::world_live)),
    );
}

pub fn register_looks(app: &mut App) {
    looks::register(app);
}

/// The wind gets up, and there is something in it: the whole sky takes the colour of the ground.
pub fn air(on: &On) -> Air {
    let k = ramp(0.0, on.row().warn, on.age) * ramp(0.0, on.row().out, on.left());
    Air { sun: 1.0 - 0.12 * k, light: 1.0 + 0.10 * k, tint: Vec3::new(1.0, 0.66, 0.36), share: 0.30 * k, veil: Vec3::new(0.86, 0.55, 0.33).extend(0.55 * k), shut: 0.0 }
}

// ─── where they are ─────────────────────────────────────────────────────────

/// The point they go round.
fn middle(on: &On, age: f32, r: f32) -> Vec3 {
    match on.cue {
        Some((to, since)) if age > since => sphere::step_toward(on.at, to, DRIFT * (age - since) / r),
        _ => on.at,
    }
}

/// Where the foot of devil `i` is at `age`, over the ground of a world of radius `r`. `steady`
/// leaves out what only the foot does.
pub fn foot(on: &On, i: usize, age: f32, r: f32, steady: bool) -> Vec3 {
    let d = &DEVILS[i];
    // side by side on the horizon where somebody is looking
    let turn = TAU * 0.25 + on.roll_in(9, 0, -0.3, 0.3) + i as f32 - 1.0;
    let home = Vec2::from_angle(turn) * on.roll_in(i as u32, 1, 15.0, 18.5);
    // far out as it begins, and past the middle one after the other: at twelve seconds or so, at
    // thirteen, at seventeen
    let round = turn - d.long.1 * 2.0 + d.long.1.signum() * [0.75, 0.0, -0.85][i];
    let long = round + d.long.1 * age;
    let mut p = home + Vec2::from_angle(long) * d.long.0 + Vec2::from_angle(on.roll(i as u32, 2) * TAU + d.small.1 * age) * d.small.0;
    if !steady {
        // from one side to the other, with a corner at each end
        let x = (age * d.swing.1 + on.roll(i as u32, 3)).fract();
        let swing = 1.0 - 4.0 * (x - 0.5).abs();
        let aside = Vec2::from_angle(long) * d.long.1.signum();
        p += aside * swing * d.swing.0;
    }
    let mid = middle(on, age, r);
    let north = level(on.north, mid).normalize_or(sphere::tangent_frame(mid).0);
    let east = north.cross(mid);
    let far = p.length();
    if far < 1e-4 {
        return mid;
    }
    sphere::offset_dir(mid, (north * p.y + east * p.x) / far, far, r)
}

/// How far it has come up, 0..1, and how far it has run down again: they spin up out of nothing, and
/// at the end there is no wind left.
pub fn come_and_spent(on: &On, i: usize) -> (f32, f32) {
    let row = on.row();
    let up = ((on.age - 0.25 * i as f32) / (row.warn - 0.6)).clamp(0.0, 1.0);
    let down = (on.left() / (row.out - 0.2)).clamp(0.0, 1.0);
    let ease = |x: f32| x * x * (3.0 - 2.0 * x);
    (ease(up), 1.0 - ease(down))
}

/// How much of it is standing, 0..1.
pub fn standing(on: &On, i: usize) -> f32 {
    let (come, spent) = come_and_spent(on, i);
    come * (1.0 - spent)
}

/// Which way it is going, metres a second.
pub fn going(on: &On, i: usize, r: f32) -> Vec3 {
    let (a, b) = (foot(on, i, on.age, r, true), foot(on, i, on.age + 0.1, r, true));
    level(b - a, a) * sphere::arc_dist(a, b, r) / 0.1
}

/// How high up somebody is who is `off` metres from the middle of devil `i`. (Nobody, out there.)
pub fn lift(i: usize, off: f32) -> f32 {
    if off >= SKIRT {
        return 0.0;
    }
    let k = ((SKIRT - off) / (SKIRT - TOP)).clamp(0.0, 1.0);
    DEVILS[i].high * 0.92 * k.powf(1.25)
}

/// How loud the nearest of them is to somebody at `dir`, 0..1, and how fast it turns: a small fat one
/// whirrs, a tall one groans.
pub fn heard(on: &On, r: f32, dir: Vec3) -> (f32, f32) {
    (0..DEVILS.len())
        .map(|i| {
            let far = sphere::arc_dist(foot(on, i, on.age, r, true), dir, r);
            let near = (1.0 - (far - 3.0) / 42.0).clamp(0.0, 1.0);
            (near * near * standing(on, i), [0.86, 1.18, 1.0][i])
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map_or((0.0, 1.0), |(level, rate)| (if level < 0.02 { 0.0 } else { level }, rate))
}

/// Where the nearest one stands. (The film's stunt double goes and finds it.)
pub fn nearest(on: &On, r: f32, dir: Vec3) -> Vec3 {
    (0..DEVILS.len()).map(|i| foot(on, i, on.age, r, true)).max_by(|a, b| a.dot(dir).total_cmp(&b.dot(dir))).unwrap_or(dir)
}

/// HOST: the point they go round goes after the squad.
fn lead_on(
    mut event: ResMut<Event>,
    planet: Res<CurrentPlanet>,
    squad: Query<(&Player, &PlayerState)>,
    mut looked: Local<f32>,
) {
    let Some(on) = event.on(EventKind::Devils).copied() else {
        *looked = 0.0;
        return;
    };
    if on.age - *looked < LOOKS || on.left() < on.row().out {
        return;
    }
    *looked = on.age;
    let sum: Vec3 = squad.iter().filter(|(_, ps)| !ps.dead).map(|(p, _)| p.dir).sum();
    let mid = middle(&on, on.age, planet.radius);
    let to = sum.normalize_or(mid);
    if sphere::arc_dist(mid, to, planet.radius) > LEASH {
        event.head_for(mid, to);
    }
}

// ─── who goes up ────────────────────────────────────────────────────────────

/// Every machine, for the bodies it moves. Nobody is hurt.
#[allow(clippy::type_complexity)]
pub fn sweep_players(
    mut commands: Commands,
    time: Res<Time>,
    event: Res<Event>,
    planet: Res<CurrentPlanet>,
    role: Res<NetRole>,
    mut bodies: Query<(Entity, &PlayerId, &mut Player, &mut MoveTech, &mut PlayerState, Has<LocalPlayer>)>,
    mut told: MessageReader<EventFxMsg>,
) {
    let r = planet.radius;
    // what the host has seen that this machine has not
    let word: Vec<(u8, u8, Vec3)> = told
        .read()
        .filter(|m| m.from_wire)
        .filter_map(|m| if let EventFx::Tossed { owner, who, dir } = m.fx { Some((owner, who, dir)) } else { None })
        .collect();
    // (a friend, whose body is not ours to move: we only see it)
    for (owner, _, dir) in &word {
        if !bodies.iter().any(|(_, pid, ..)| pid.0 == *owner) {
            looks::thrown(&mut commands, None, false, planet.surface_point(*dir), *dir);
        }
    }
    let on = event.on(EventKind::Devils);
    for (e, pid, mut p, mut tech, mut ps, mine) in &mut bodies {
        tech.toss_cd = (tech.toss_cd - time.delta_secs()).max(0.0);
        if ps.dead || tech.toss_cd > 0.0 {
            continue;
        }
        let by_word = word.iter().find(|w| w.0 == pid.0).map(|w| w.1 as usize % DEVILS.len());
        let shy = if role.simulates() { 0.0 } else { SHY };
        let touched = on.filter(|o| o.at_work() && tech.slam.is_none()).and_then(|o| {
            (0..DEVILS.len()).find(|&i| {
                let d = foot(o, i, o.age, r, false);
                sphere::arc_dist(d, p.dir, r) < DEVILS[i].reach - shy && p.height < DEVILS[i].high * 0.7
            })
        });
        let Some(who) = by_word.or(touched) else { continue };
        let way = on.map_or(Vec3::ZERO, |o| going(o, who, r));
        throw(&mut p, &mut tech, way);
        ps.iframes = ps.iframes.max(DEVIL_IFRAMES);
        looks::thrown(&mut commands, Some(e), mine, planet.surface_point(p.dir), p.dir);
        if role.simulates() {
            commands.write_message(EventFxMsg { fx: EventFx::Tossed { owner: pid.0, who: who as u8, dir: p.dir }, from_wire: false });
        }
    }
}

/// Up he goes, and a little along with it.
pub fn throw(p: &mut Player, tech: &mut MoveTech, way: Vec3) {
    tech.cancel_moves();
    tech.toss_cd = AGAIN;
    tech.float = DEVIL_FLOAT_SECS;
    tech.lofted = true;
    p.vel_t = p.vel_t * 0.55 + level(way, p.dir) * way.length() * 0.6;
    p.vel_r = p.vel_r.max(DEVIL_THROW);
    p.grounded = false;
    p.rising = false;
    p.height = p.height.max(0.05);
    // (his legs are his own again up there, and he goes head over heels on the way)
    p.jumps_used = 0;
    p.air_jumps = p.air_jumps.wrapping_add(1);
}

/// One of the horde on his way round and up; or on his way down again, if that was not enough.
#[derive(Component)]
pub struct Aloft {
    who: u8,
    /// Seconds in, how far out he was picked up, and where he is in his turn.
    t: f32,
    from: f32,
    turn: f32,
    /// Thrown out, still alive: how high he is and how fast he is falling.
    down: Option<(f32, f32)>,
}

/// HOST: the crowd goes in at the skirt, round and round, and off the top.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn ride(
    mut commands: Commands,
    time: Res<Time>,
    event: Res<Event>,
    planet: Res<CurrentPlanet>,
    hash: Res<SpatialHash>,
    run: Res<RunState>,
    squad: Query<&PlayerState>,
    mut riders: Query<(Entity, &mut Enemy, &mut Transform, &mut Aloft)>,
    crowd: Query<&Enemy, (Without<Aloft>, Without<Boss>, Without<crate::bosses::Part>, Without<Buried>, Without<crate::interact::Pot>)>,
    mut hits: MessageWriter<HitMsg>,
) {
    let dt = time.delta_secs();
    let on = event.on(EventKind::Devils);
    if on.is_none() && riders.is_empty() {
        return;
    }
    let r = planet.radius;
    let mut held = [0usize; DEVILS.len()];
    for (e, mut en, mut tf, mut a) in &mut riders {
        let up = en.dir;
        if let Some((h, v)) = &mut a.down {
            *v += PLAYER_GRAVITY * dt;
            *h -= *v * dt;
            if *h <= 0.0 {
                commands.entity(e).try_remove::<Aloft>();
            } else {
                tf.translation += up * *h;
                commands.entity(e).try_insert(Stunned { secs: 0.35 });
            }
            continue;
        }
        let who = a.who as usize;
        let d = &DEVILS[who];
        a.t += dt;
        let k = (a.t / d.up).min(1.0);
        let gone = on.is_none_or(|o| o.left() < o.row().out * 0.6);
        let axis = on.map_or(up, |o| foot(o, who, o.age, r, false));
        a.turn += TAU * d.turns / d.up * (0.7 + 0.6 * k) * dt;
        let (t, b) = sphere::tangent_frame(axis);
        let out = t * a.turn.cos() + b * a.turn.sin();
        let round = b * a.turn.cos() - t * a.turn.sin();
        let off = a.from + (TOP - a.from) * k.powf(0.85);
        if on.is_some() {
            en.dir = sphere::offset_dir(axis, out, off, r);
        }
        let h = lift(who, off);
        tf.translation = planet.surface_point(en.dir) + en.dir * h;
        // on his back, on his front, on his back
        tf.rotation = sphere::frame_quat(en.dir, round) * Quat::from_rotation_x((a.turn * 0.7).sin() * 1.1) * Quat::from_rotation_z((a.turn * 0.45).cos() * 0.8);
        en.knock = Vec3::ZERO;
        if k < 1.0 && !gone {
            held[who] += 1;
            commands.entity(e).try_insert(Stunned { secs: 0.25 });
            continue;
        }
        // off the top, and that is usually that
        let sc = Scaling::for_run(&run, living_party(squad.iter()));
        let way = (round * 0.8 + out * 0.6).normalize_or_zero();
        hits.write(HitMsg { source: None, target: e, amount: DEVIL_BLOW * sc.hp, crit: false, knock: way * 26.0, by: HitBy::Other });
        a.down = Some((h, 0.0));
    }
    let Some(on) = on.filter(|o| o.at_work()) else { return };
    for (i, d) in DEVILS.iter().enumerate() {
        let axis = foot(on, i, on.age, r, false);
        let at = planet.surface_point(axis) + axis * 0.8;
        for (e, pos) in hash.near(at, SKIRT + 0.6) {
            if held[i] >= FULL {
                break;
            }
            let Ok(en) = crowd.get(e) else { continue };
            let off = sphere::arc_dist(en.dir, axis, r);
            if off > SKIRT || (pos - at).dot(axis) > d.high * 0.6 {
                continue;
            }
            let (t, b) = sphere::tangent_frame(axis);
            let v = level(en.dir - axis, axis);
            commands.entity(e).try_insert((
                Aloft { who: i as u8, t: 0.0, from: off.max(TOP + 0.4), turn: v.dot(b).atan2(v.dot(t)), down: None },
                Stunned { secs: 0.25 },
            ));
            held[i] += 1;
        }
    }
}

/// How high this machine has lifted somebody the host only told it the place of.
#[derive(Component)]
pub struct Lifted(f32);

/// CLIENT: whoever is that close to one is in it.
#[allow(clippy::type_complexity)]
fn lift_proxies(
    mut commands: Commands,
    time: Res<Time>,
    event: Res<Event>,
    planet: Res<CurrentPlanet>,
    mut q: Query<(Entity, &Enemy, &mut Transform, Option<&mut Lifted>), (With<crate::netenemy::NetEnemy>, Without<Boss>)>,
) {
    let r = planet.radius;
    let dt = time.delta_secs();
    let on = event.on(EventKind::Devils).filter(|o| o.age >= o.row().warn);
    let feet: Vec<(usize, Vec3)> = on.map_or(Vec::new(), |o| (0..DEVILS.len()).map(|i| (i, foot(o, i, o.age, r, false))).collect());
    let near = (SKIRT / r).cos();
    for (e, en, mut tf, lifted) in &mut q {
        let want = feet.iter().find(|(_, d)| d.dot(en.dir) > near).map(|(i, d)| (lift(*i, sphere::arc_dist(*d, en.dir, r)), *d));
        let had = lifted.as_ref().map_or(0.0, |l| l.0);
        if want.is_none() && had <= 0.0 {
            continue;
        }
        // up at once, down like a stone and not like a light going out
        let h = want.map_or(0.0, |w| w.0).max(had - 17.0 * dt);
        match lifted {
            Some(mut l) if h > 0.0 => l.0 = h,
            Some(_) => {
                commands.entity(e).try_remove::<Lifted>();
            }
            None => {
                commands.entity(e).try_insert(Lifted(h));
            }
        }
        tf.translation += en.dir * h;
        if let Some((_, axis)) = want {
            let out = level(en.dir - axis, en.dir);
            let turn = h * 1.9;
            tf.rotation = sphere::frame_quat(en.dir, en.dir.cross(out)) * Quat::from_rotation_x(turn.sin() * 1.1) * Quat::from_rotation_z((turn * 0.64).cos() * 0.8);
        }
    }
}

// ─── self-check ─────────────────────────────────────────────────────────────

pub fn self_check() -> Result<(), String> {
    let planet = CurrentPlanet::from_kind(EventKind::Devils.row().world);
    let r = planet.radius;
    // fifteen metres, says the page, and time to look round up there
    let mut p = Player::standing(Vec3::Y, Vec3::Z);
    let mut tech = MoveTech::default();
    throw(&mut p, &mut tech, Vec3::ZERO);
    let rise = p.vel_r * p.vel_r / (2.0 * PLAYER_GRAVITY);
    if (rise - 15.0).abs() > 0.8 || !tech.lofted || tech.float < 1.5 {
        return Err(format!("devils: they throw him {rise:.1} m up"));
    }
    if crate::techs::slam_reach(DEVIL_SLAM_POWER).t != DEVIL_SLAM || crate::techs::slam_reach(SLAM_FULL_POWER).t != 1.0 {
        return Err("devils: a slam out of one does not count one and a half times".into());
    }
    // the higher the further in, and nobody goes up who only walks past
    for i in 0..DEVILS.len() {
        let mut last = -1.0;
        for n in 0..=40 {
            let h = lift(i, SKIRT + 0.1 - n as f32 * 0.05);
            if h < last || h > DEVILS[i].high {
                return Err(format!("devils: {} drops them on the way up", DEVILS[i].name));
            }
            last = h;
        }
        if lift(i, SKIRT) > 0.0 || lift(i, TOP) < DEVILS[i].high * 0.8 || DEVILS[i].reach - SHY < 1.0 {
            return Err(format!("devils: {} has no top, or no bottom", DEVILS[i].name));
        }
    }
    for seed in 0..60u32 {
        let at = sphere::hash_dir(5, seed);
        let mut on = On { kind: EventKind::Devils, age: 0.0, seed, at, north: sphere::tangent_frame(at).0, cue: None };
        // (one that waits for them, and one that they go after)
        for chased in [false, true] {
            let to = sphere::offset_dir(at, on.north, 60.0, r);
            on.cue = chased.then_some((to, 6.0));
            let mut nearest = [f32::MAX; 3];
            for (i, near) in nearest.iter_mut().enumerate() {
                let mut was = foot(&on, i, 0.0, r, false);
                for n in 1..=500 {
                    let age = n as f32 * 0.05;
                    let now = foot(&on, i, age, r, false);
                    let v = sphere::arc_dist(was, now, r) / 0.05;
                    if v > 15.0 || !now.is_normalized() {
                        return Err(format!("devils: {} goes {v:.0} m/s at {age:.1} s", DEVILS[i].name));
                    }
                    let far = sphere::arc_dist(now, at, r);
                    if age < on.row().warn + 0.2 && far < 14.0 {
                        return Err(format!("devils: {} gets up {far:.0} m from him", DEVILS[i].name));
                    }
                    *near = near.min(far);
                    was = now;
                }
            }
            if !chased && nearest.iter().filter(|n| **n < 7.0).count() < 2 {
                return Err(format!("devils: they do not come by ({nearest:?}, seed {seed})"));
            }
        }
    }
    Ok(())
}
