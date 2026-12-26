//! The film's scenes for the six events: the same events the game has, called for on a cue, with a
//! crowd that was already on its way, and somebody who does what a player would.

use super::{cue, Reel};
use crate::config::SPORE_TRIGGER;
use crate::content::enemies::EnemyKind;
use crate::content::planets::PlanetKind;
use crate::enemies::EnemyAssets;
use crate::events::{bloom, devils, level, roll, stars, Event, EventKind};
use crate::gimmicks::WorldFlora;
use crate::messages::Everybody;
use crate::planet::{CurrentPlanet, PropColliders};
use crate::player::{CamRig, InputIntent, LocalPlayer, Player};
use crate::run::{PlayerState, RunPhase, RunState};
use crate::sphere;
use bevy::prelude::*;

/// Seconds into the scene at which it begins.
const CALLED: f32 = 1.0;
/// The seed they are all filmed with, so that a film can be made again.
const SEED: u32 = 0x5EED_0007;

/// The scene is one of the six: which, and what to keep of it.
pub fn scene(name: &str) -> Option<(EventKind, f32, f32)> {
    crate::events::named(name).map(|k| (k, 0.4, k.row().secs + 2.0))
}

/// Where he stands as it begins, and which way the lens looks: by day, with room round him and
/// nothing tall in front; for a bloom, right in front of a cap.
fn mark(kind: EventKind, planet: &CurrentPlanet, flora: &WorldFlora, solids: &PropColliders, sun: Vec3) -> Option<(Vec3, Vec3)> {
    let spots: Vec<Vec3> = match kind {
        // (they have their sun where they want it, wherever he is)
        EventKind::Eclipse | EventKind::Whiteout => return None,
        EventKind::Bloom => flora.plants.iter().map(|p| p.dir).collect(),
        _ => sphere::fib_sphere(300).collect(),
    };
    let r = planet.radius;
    let mut best: Option<(f32, Vec3, Vec3)> = None;
    for c in spots {
        let high = c.dot(sun);
        // (what glows is filmed in the evening)
        if !(if kind == EventKind::Bloom { 0.10..0.42 } else { 0.38..0.85 }).contains(&high) {
            continue;
        }
        let day = level(sun, c);
        for k in 0..16 {
            let ahead = Quat::from_axis_angle(c, k as f32 * std::f32::consts::TAU / 16.0) * day;
            // (most of them run a long way: into the day, not out of it. And for a bloom the light comes
            // from behind the lens, because the best of it runs toward it.)
            let toward = ahead.dot(day);
            let wrong = if kind == EventKind::Bloom { (toward + 0.4).abs() * 4.0 } else { (0.8 - toward).max(0.0) * 60.0 };
            let side = ahead.cross(c);
            let crowded: f32 = solids
                .0
                .iter()
                .filter(|s| s.dir.dot(c) > 0.8 && sphere::arc_dist(s.dir, c, r) > 0.8)
                .map(|s| {
                    let to = level(s.dir, c) * sphere::arc_dist(s.dir, c, r);
                    let (along, across) = (to.dot(ahead), to.dot(side).abs());
                    let near = (along + 17.0).min(32.0 - along).min(7.0 + 0.3 * along.max(0.0) - across + s.radius);
                    if near > 0.0 { s.height.min(12.0) * (0.4 + s.radius) } else { 0.0 }
                })
                .sum();
            let cost = wrong + crowded;
            if best.is_none_or(|(b, ..)| cost < b) {
                best = Some((cost, c, ahead));
            }
        }
    }
    let (_, c, ahead) = best?;
    if kind != EventKind::Bloom {
        return Some((c, ahead));
    }
    let stand = sphere::offset_dir(c, -ahead, SPORE_TRIGGER + 1.2, r);
    Some((stand, level(c, stand)))
}

/// Which of the three devils he is after by then: each of them gets its scene.
fn after(t: f32) -> usize {
    if t < 8.0 {
        1
    } else if t < 16.0 {
        0
    } else {
        2
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn stage(
    mut commands: Commands,
    mut reel: ResMut<Reel>,
    phase: Res<RunPhase>,
    run: Res<RunState>,
    planet: Res<CurrentPlanet>,
    assets: Res<EnemyAssets>,
    mut rig: ResMut<CamRig>,
    mut event: ResMut<Event>,
    (flora, solids): (Res<WorldFlora>, Res<PropColliders>),
    mut party: Query<(&mut Player, &mut PlayerState, Has<LocalPlayer>)>,
    mut everybody: MessageWriter<Everybody>,
    mut placed: Local<Option<Option<Vec3>>>,
) {
    let Some((kind, ..)) = scene(&reel.scene) else { return };
    if *phase != RunPhase::Playing {
        return;
    }
    let Some(ahead) = *placed else {
        let at = mark(kind, &planet, &flora, &solids, crate::daynight::Sun::over(&run).toward);
        for (mut p, _, me) in &mut party {
            if let (true, Some((stand, ahead))) = (me, at) {
                (p.dir, p.facing) = (stand, ahead);
            }
        }
        *placed = Some(at.map(|a| a.1));
        return;
    };
    // (the lens glides over there, and turns with the ground on its way)
    if let (true, Some(ahead)) = (reel.leader > 0, ahead) {
        rig.forward = ahead;
    }
    let sc = crate::run::scaling::Scaling::for_run(&run, crate::run::scaling::living_party(party.iter().map(|(_, ps, _)| ps)));
    let Some(up) = party.iter().find(|(.., me)| *me).map(|(p, ..)| p.dir) else { return };
    for (_, mut ps, _) in &mut party {
        // (no page in the middle of the take, and nobody dies of being filmed)
        ps.xp = -1.0e5;
        ps.hp = ps.stats.max_hp;
        ps.iframes = 2.0;
    }
    let mut fwd = (rig.forward - up * rig.forward.dot(up)).normalize_or(sphere::tangent_frame(up).0);
    // (he looks where he is going, as anybody with a mouse would)
    let t = reel.t() - CALLED;
    if let (Some(on), true) = (event.on(EventKind::Devils), t > 2.5) {
        let to = level(devils::foot(on, after(t), on.age, planet.radius, false), up);
        let off = to.dot(fwd.cross(-up)).atan2(to.dot(fwd));
        fwd = Quat::from_axis_angle(up, off.clamp(-0.045, 0.045)) * fwd;
        rig.forward = fwd;
    }
    let mut rng = rand::thread_rng();
    let mut bring = |reel: &mut Reel, i: u32, deg: f32, far: f32| {
        let dir = sphere::offset_dir(up, Quat::from_axis_angle(up, deg.to_radians()) * fwd, far, planet.radius);
        let who = match (planet.kind, i % 9) {
            (_, 0) if kind == EventKind::Whiteout => EnemyKind::Shambler,
            (_, 0 | 4) => EnemyKind::Bruiser,
            (_, 1 | 6) => EnemyKind::Sprinter,
            (PlanetKind::DarkMoon, 2) => EnemyKind::Spitter,
            (_, 2 | 5) if kind == EventKind::Storm => EnemyKind::Beamer,
            _ => EnemyKind::Shambler,
        };
        reel.cast.push(crate::enemies::spawn_enemy_at(&mut commands, &assets, &planet, who, dir, false, &sc, &mut rng));
    };
    if cue(&reel, 0.1) {
        // most of them ahead, where they are seen; the rest all round, as it is in a fight
        let (n, near, far) = match kind {
            EventKind::Whiteout => (54, 7.0, 26.0),
            EventKind::Bloom => (54, 20.0, 40.0),
            _ => (48, 9.0, 28.0),
        };
        for i in 0..n {
            let k = i as f32 / n as f32;
            // (nobody behind the lens where they stand still: he would be all there is to see)
            let round = i % 4 == 3 && !matches!(kind, EventKind::Whiteout | EventKind::Bloom);
            let deg = if round { 360.0 * roll(SEED, i, 1) } else { -48.0 + 96.0 * roll(SEED, i, 2) };
            bring(&mut reel, i, deg, near + (far - near) * k.sqrt());
        }
    }
    // he gets about in these, and there is somebody wherever he gets to; in the dark, too
    if matches!(kind, EventKind::Stars | EventKind::Devils | EventKind::Storm | EventKind::Eclipse | EventKind::Hiccups) {
        let from = if kind == EventKind::Eclipse { 6.4 } else { 3.0 };
        for k in 0..9u32 {
            if cue(&reel, from + 2.2 * k as f32) {
                for i in 0..13 {
                    bring(&mut reel, 100 + k * 13 + i, -55.0 + 110.0 * roll(SEED, 100 + k * 13 + i, 2), 15.0 + 9.0 * roll(SEED, 100 + k * 13 + i, 3));
                }
            }
        }
    }
    if cue(&reel, CALLED) && !crate::dev_flag("--without") {
        event.begin(kind, SEED, up, fwd);
        everybody.write(Everybody::hears(kind.row().says));
    }
}

/// `--clock`: what a drawn frame costs, second by second: the processor's time in every thread, which
/// is what survives a busy machine (`photo.rs` has it from there, too).
pub fn clock(reel: Res<Reel>, mut was: Local<Option<(u32, u32, f64)>>) {
    if !reel.clock || reel.leader > 0 {
        return;
    }
    let second = reel.t() as u32;
    let (then, kept, cpu) = *was.get_or_insert_with(|| (second, reel.kept, crate::photo::cpu_seconds()));
    if second > then {
        let now = crate::photo::cpu_seconds();
        info!("FILM CLOCK {} second={then} drawn={} cpu_ms={:.0}", reel.scene, reel.kept - kept, (now - cpu) * 1000.0 / (reel.kept - kept).max(1) as f64);
        *was = Some((second, reel.kept, now));
    }
}

/// What the man in it does.
pub fn stunt(
    reel: Res<Reel>,
    rig: Res<CamRig>,
    planet: Option<Res<CurrentPlanet>>,
    event: Res<Event>,
    falling: Query<&stars::FallingStar>,
    lying: Query<&crate::pickups::Pickup>,
    storm: Res<crate::events_world::DustStorm>,
    mut q: Query<(&Player, &mut InputIntent, &crate::techs::MoveTech), With<LocalPlayer>>,
    mut thrown: Local<Option<f32>>,
) {
    let (Some((kind, ..)), Some(planet)) = (scene(&reel.scene), planet) else { return };
    if reel.leader > 0 {
        return;
    }
    let Ok((p, mut i, tech)) = q.single_mut() else { return };
    let t = reel.t() - CALLED;
    let ahead = (rig.forward - p.dir * rig.forward.dot(p.dir)).normalize_or_zero();
    let turn = |deg: f32| Quat::from_axis_angle(p.dir, deg.to_radians()) * ahead;
    match kind {
        // he runs out to meet them, and stops when they do; and then he goes on, with a torch
        EventKind::Eclipse => i.wish = if (0.0..2.6).contains(&t) { turn(18.0) * 0.8 } else if (6.6..18.6).contains(&t) { turn(18.0 + 62.0 * (t * 0.8).sin()) * 0.42 } else { Vec3::ZERO },
        // on and on, from side to side; round the rings, and back for what lies in them
        EventKind::Stars => {
            let arc = |d: Vec3| sphere::arc_dist(d, p.dir, planet.radius);
            let gold = lying
                .iter()
                .filter(|l| matches!(l.kind, crate::pickups::PickupKind::Gold(n) if n >= crate::config::STAR_GOLD.0) && arc(l.dir) < 15.0)
                .min_by(|a, b| arc(a.dir).total_cmp(&arc(b.dir)));
            let mut way = gold.map_or(turn(62.0 * (t * 0.62).sin()), |g| level(g.dir, p.dir));
            for s in falling.iter().filter(|s| s.left < 1.5 && arc(s.dir) < if s.big { 6.5 } else { 5.0 }) {
                way -= level(s.dir, p.dir) * 1.6;
            }
            i.wish = way.normalize_or_zero();
        }
        // he goes in, and stays in, and they look for him
        EventKind::Storm => {
            let far = sphere::arc_dist(storm.dir, p.dir, planet.radius);
            i.wish = match storm.active {
                true if far > 9.0 => level(storm.dir, p.dir) * if far > storm.radius + 4.0 { 0.45 } else { 0.85 },
                true => turn(150.0 * (t * 0.4).sin()) * 0.4,
                false => Vec3::ZERO,
            };
        }
        EventKind::Devils => {
            if tech.lofted && thrown.is_none() {
                *thrown = Some(t);
            }
            let since = thrown.map(|at| t - at);
            if thrown.is_some() && p.grounded && since.is_some_and(|s| s > 0.5) {
                *thrown = None;
            }
            match since {
                // up, a look round, and down on them
                Some(s) => {
                    i.wish = turn(0.0);
                    i.slide_held = s > 2.1;
                    i.slide = (2.1..2.1 + 1.0 / super::FPS).contains(&s);
                }
                None => {
                    let next = event.on(EventKind::Devils).filter(|_| t > 3.0).map(|on| devils::foot(on, after(t), on.age, planet.radius, false));
                    i.wish = next.map_or(turn(0.0) * if t > 0.0 { 0.6 } else { 0.0 }, |d| (d - p.dir * d.dot(p.dir)).normalize_or_zero());
                }
            }
        }
        // he does what he was told not to, and runs; and a while later it is there again
        EventKind::Bloom => {
            let since = event.on(EventKind::Bloom).and_then(|on| bloom::struck(on)).map(|(_, s)| s);
            i.wish = match since {
                None if t > 1.35 => turn(0.0),
                None => Vec3::ZERO,
                Some(s) if s < 3.4 => turn(180.0 - 14.0 * (s * 2.0).sin()),
                Some(s) if s < 11.4 => turn(40.0 * (s * 0.8).sin()) * if s < 4.6 { 0.0 } else { 0.55 },
                Some(_) => Vec3::ZERO,
            };
        }
        // he stands there
        EventKind::Whiteout => i.wish = Vec3::ZERO,
        // ---- PEBBLE (P15) ----
        // he walks among them, very politely; then he runs up to the ball, and then he runs away from it
        EventKind::Recess => {
            let on = event.on(EventKind::Recess);
            let kicked = on.and_then(crate::events::recess::kicked).map(|k| t - k.1);
            i.wish = match (on, kicked) {
                (_, Some(s)) if s < 6.4 => turn(200.0 * (s * 0.55).sin() * 0.3) * 0.8,
                (_, Some(_)) => Vec3::ZERO,
                (Some(on), None) if t > 8.0 => level(on.at, p.dir),
                _ if (1.6..6.2).contains(&t) => turn(26.0 * (t * 1.1).sin()) * 0.32,
                _ => Vec3::ZERO,
            };
        }
        // on and on, and up with the rest of them; at the third he jumps as it goes, for the view
        EventKind::Hiccups => {
            i.wish = turn(46.0 * (t * 0.7).sin()) * 0.85;
            let top = crate::events::hiccups::AT[2] + 0.62;
            i.jump = (top..top + 1.0 / super::FPS).contains(&t);
            i.jump_held = (top..top + 0.5).contains(&t);
        }
    }
}
