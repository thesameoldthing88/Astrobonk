//! STATIC HERALD: the librarian. She does not run and she does not raise her voice, and where she is
//! nobody else does either: within eighteen metres of her every sound but your own breath and heart
//! is behind a wall (`noise::Nerves`, on every machine, by how near its own man is; the band's
//! conductor hands it to the desk, `mixer::Mood::library`).
//!
//! What she can do is point. She lifts one finger at somebody, and he comes for you: get her first.

use super::*;
use crate::run::scaling::{self, Scaling};

/// `EnemyVis::state`; `heading` is where she looks, or points.
pub const GLIDES: u8 = 0;
pub const POINTS: u8 = 1;

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Herald {
    pub cd: f32,
    /// Her arm is up: for how long yet, and who it is about (nobody: whoever is under that spot).
    pub finger: Option<(f32, Option<Entity>, Vec3)>,
    pub face: Vec3,
}

/// She has pointed at this one, and he does as he is told.
#[derive(Component, Clone, Copy, Debug)]
pub struct Fetched {
    pub secs: f32,
    /// How fast he walks when nobody has pointed at him.
    pub was: f32,
}

/// HOST: sssh.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn point(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    props: Res<PropColliders>,
    run: Res<RunState>,
    astro: Astronauts,
    mut q: Query<(&mut Enemy, &mut Herald, &mut EnemyVis, Has<Stunned>)>,
    mut crowd: Query<
        (Entity, &mut Enemy),
        (Without<Herald>, Without<Fetched>, Without<enemies::Boss>, Without<crate::interact::Pot>, Without<Buried>, Without<SelfSteered>, Without<Stunned>),
    >,
    mut fx: MessageWriter<NeighbourFxMsg>,
    mut told: ResMut<NeighbourTelemetry>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 || q.is_empty() {
        return;
    }
    let marks = astro.marks();
    let rng = &mut rand::thread_rng();
    for (mut e, mut h, mut vis, stunned) in &mut q {
        enemies::tick_enemy(&mut e, dt);
        let up = e.dir;
        let Some(m) = nearest(up, &marks) else { continue };
        let arc = sphere::arc_dist(up, m.dir, planet.radius);
        let to = flat(m.dir - up, up);
        if stunned {
            h.finger = None;
            h.cd = h.cd.max(1.0);
        }
        if let Some((left, who, spot)) = h.finger {
            // she follows him with it
            let at = who.and_then(|w| crowd.get(w).ok()).map_or(spot, |(_, o)| o.dir);
            let want = flat(at - up, up);
            h.face = if want == Vec3::ZERO { h.face } else { turn_toward(h.face, want, up, 9.0 * dt) };
            h.finger = Some((left - dt, who, at));
            if left <= dt {
                h.finger = None;
                h.cd = HERALD_EVERY;
                match who.and_then(|w| crowd.get_mut(w).ok()) {
                    Some((w, mut o)) => {
                        let was = o.speed;
                        o.speed = (was * HERALD_FETCH.0).min(HERALD_FETCH.1).max(was);
                        commands.entity(w).try_insert(Fetched { secs: HERALD_FETCH.2, was });
                        told.fetched += 1;
                        told.fetched_fastest = told.fetched_fastest.max(o.speed);
                    }
                    None if who.is_none() => {
                        // there was nobody. There is now
                        let sc = Scaling::for_run(&run, marks.len().max(1));
                        let kind = if scaling::mix_secs(run.timer, run.stage) > 300.0 { EnemyKind::Bruiser } else { EnemyKind::Shambler };
                        let id = enemies::spawn_enemy_at(&mut commands, &assets, &planet, kind, at, false, &sc, rng);
                        commands.entity(id).insert(Buried { timer: BURROW_SECS });
                        enemies::spawn_crack_decal(&mut commands, at, BURROW_SECS);
                        told.risen += 1;
                    }
                    // (he was dealt with while she was at it)
                    None => {}
                }
            }
            *vis = EnemyVis { state: POINTS, alt: 0.0, heading: h.face };
            continue;
        }
        h.face = turn_toward(if h.face == Vec3::ZERO { to } else { h.face }, to, up, 2.0 * dt);
        h.cd -= dt;
        if h.cd <= 0.0 && arc < HERALD_REACH && !stunned && !m.hidden {
            // whoever will make the most of it, and is not on top of him already
            let best = crowd
                .iter()
                .filter(|(_, o)| {
                    let near = sphere::arc_dist(up, o.dir, planet.radius);
                    let left = sphere::arc_dist(m.dir, o.dir, planet.radius);
                    near < HERALD_REACH && near > 2.5 && left > 7.0 && o.speed > 0.0
                })
                .max_by(|a, b| a.1.hp.total_cmp(&b.1.hp))
                .map(|(w, o)| (w, o.dir));
            let beside = flat(Quat::from_axis_angle(m.dir, rng.gen_range(-0.9..0.9)) * flat(up - m.dir, m.dir), m.dir);
            let (who, at) = best.map_or((None, sphere::offset_dir(m.dir, beside, 9.0, planet.radius)), |(w, d)| (Some(w), d));
            h.finger = Some((HERALD_POINTS, who, at));
            told.pointed += 1;
            fx.write(say(NeighbourFx::Points { from: up, to: at }));
        }
        let speed = if arc > HERALD_STANDS && !stunned { e.speed * (1.0 - e.slow) } else { 0.0 };
        stroll(&mut e, to, speed, &props, &planet, dt);
        *vis = EnemyVis { state: GLIDES, alt: 0.0, heading: h.face };
    }
}

/// HOST: he has run his errand.
pub fn hurry(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Enemy, &mut Fetched)>) {
    let dt = time.delta_secs();
    for (id, mut e, mut f) in &mut q {
        f.secs -= dt;
        if f.secs <= 0.0 {
            e.speed = f.was;
            commands.entity(id).remove::<Fetched>();
        }
    }
}
