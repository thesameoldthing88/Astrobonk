//! The film's scenes for the six events: the same events the game has, called for on a cue, with a
//! crowd that was already on its way, and somebody who does what a player would.

use super::{cue, Reel};
use crate::content::enemies::EnemyKind;
use crate::content::planets::PlanetKind;
use crate::enemies::EnemyAssets;
use crate::events::{devils, roll, Event, EventKind};
use crate::messages::Everybody;
use crate::planet::CurrentPlanet;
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

pub fn stage(
    mut commands: Commands,
    mut reel: ResMut<Reel>,
    phase: Res<RunPhase>,
    run: Res<RunState>,
    planet: Res<CurrentPlanet>,
    assets: Res<EnemyAssets>,
    rig: Res<CamRig>,
    mut event: ResMut<Event>,
    mut party: Query<(&Player, &mut PlayerState, Has<LocalPlayer>)>,
    mut everybody: MessageWriter<Everybody>,
) {
    let Some((kind, ..)) = scene(&reel.scene) else { return };
    if *phase != RunPhase::Playing {
        return;
    }
    let sc = crate::run::scaling::Scaling::for_run(&run, crate::run::scaling::living_party(party.iter().map(|(_, ps, _)| ps)));
    let Some(up) = party.iter().find(|(.., me)| *me).map(|(p, ..)| p.dir) else { return };
    for (_, mut ps, _) in &mut party {
        // (no page in the middle of the take, and nobody dies of being filmed)
        ps.xp = -1.0e5;
        ps.hp = ps.stats.max_hp;
    }
    let fwd = (rig.forward - up * rig.forward.dot(up)).normalize_or(sphere::tangent_frame(up).0);
    if cue(&reel, 0.1) {
        let mut rng = rand::thread_rng();
        // most of them ahead, where they are seen; the rest all round, as it is in a fight
        let (n, near, far) = match kind {
            EventKind::Whiteout => (54, 7.0, 26.0),
            EventKind::Bloom => (60, 9.0, 34.0),
            _ => (48, 9.0, 28.0),
        };
        for i in 0..n {
            let k = i as f32 / n as f32;
            // (nobody behind the lens in the snow, which stands still: he would be all there is to see)
            let deg = if i % 4 == 3 && kind != EventKind::Whiteout { 360.0 * roll(SEED, i, 1) } else { -48.0 + 96.0 * roll(SEED, i, 2) };
            let dir = sphere::offset_dir(up, Quat::from_axis_angle(up, deg.to_radians()) * fwd, near + (far - near) * k.sqrt(), planet.radius);
            let who = match (planet.kind, i % 9) {
                (_, 0) if kind == EventKind::Whiteout => EnemyKind::Shambler,
                (_, 0 | 4) => EnemyKind::Bruiser,
                (_, 1 | 6) => EnemyKind::Sprinter,
                (PlanetKind::DarkMoon, 2) => EnemyKind::Spitter,
                _ => EnemyKind::Shambler,
            };
            reel.cast.push(crate::enemies::spawn_enemy_at(&mut commands, &assets, &planet, who, dir, false, &sc, &mut rng));
        }
    }
    if cue(&reel, CALLED) {
        event.begin(kind, SEED, up);
        everybody.write(Everybody::hears(kind.row().says));
    }
}

/// What the man in it does.
pub fn stunt(
    reel: Res<Reel>,
    rig: Res<CamRig>,
    planet: Option<Res<CurrentPlanet>>,
    event: Res<Event>,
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
        // he runs out to meet them, and stops when they do
        EventKind::Eclipse => i.wish = if (0.0..2.6).contains(&t) { turn(18.0) * 0.8 } else if (7.0..18.0).contains(&t) { turn(90.0 + 40.0 * (t * 0.7).sin()) } else { Vec3::ZERO },
        EventKind::Stars => i.wish = turn(46.0 * (t * 0.8).sin()),
        EventKind::Storm => i.wish = if t > 0.0 { turn(20.0 * (t * 0.5).sin()) } else { Vec3::ZERO },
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
                    i.slide_held = s > 2.9;
                    i.slide = (2.9..2.9 + 1.0 / super::FPS).contains(&s);
                }
                None => {
                    let next = event.on(EventKind::Devils).filter(|_| t > 3.0).map(|on| devils::nearest(on, planet.radius, p.dir));
                    i.wish = next.map_or(turn(0.0) * if t > 0.0 { 0.6 } else { 0.0 }, |d| (d - p.dir * d.dot(p.dir)).normalize_or_zero());
                }
            }
        }
        EventKind::Bloom => i.wish = if t > 1.0 { turn(150.0) } else { Vec3::ZERO },
        // he stands there
        EventKind::Whiteout => i.wish = Vec3::ZERO,
    }
}
