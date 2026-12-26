//! CHORUS NODE: an answering machine, half buried, still plugged into something. As long as there is
//! anybody to hear it, it beeps every four seconds and one more message has arrived, on foot, out of
//! the ground beside it.
//!
//! Whoever answers was already on his way: he is paid out of the director's own bank, and he is
//! whoever the director would have sent, as long as he goes on foot. So a node makes nobody's
//! evening longer. It only changes where the horde comes up: here, instead of over the horizon.

use super::*;
use crate::content::enemies::{pick_spawn, spawn_table, SpawnEntry};
use crate::content::planets::PlanetKind;
use crate::run::scaling::{self, Scaling};

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Node {
    /// New messages (`EnemyVis::state` is this number: the display shows it, and a joiner's machine
    /// beeps when it changes).
    pub count: u8,
    pub cd: f32,
}

/// Who answers: one of those who are on their way all evening and go on foot. (Nobody falls out of the
/// ground with a saucer under him, and of whom there are only a few there are not to be more.)
fn who(planet: PlanetKind, mix: f32, rng: &mut impl Rng) -> EnemyKind {
    let on_foot = |r: &&SpawnEntry| r.cap == u16::MAX && r.kind != EnemyKind::Ufo;
    let table: Vec<SpawnEntry> = spawn_table(planet).iter().filter(on_foot).copied().collect();
    pick_spawn(&table, mix, &[], 1.0, rng).map_or(EnemyKind::Shambler, |r| r.kind)
}

/// HOST: beep.
#[allow(clippy::too_many_arguments)]
pub fn call(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    run: Res<RunState>,
    mut director: ResMut<crate::enemies::Director>,
    astro: Astronauts,
    mut q: Query<(&mut Enemy, &mut Node, &mut EnemyVis, Has<Stunned>)>,
    mut told: ResMut<NeighbourTelemetry>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 || q.is_empty() {
        return;
    }
    let marks = astro.marks();
    let sc = Scaling::for_run(&run, marks.len().max(1));
    let rng = &mut rand::thread_rng();
    for (mut e, mut n, mut vis, stunned) in &mut q {
        enemies::tick_enemy(&mut e, dt);
        // it is up to its cassette in the ground
        e.knock = Vec3::ZERO;
        let Some(m) = nearest(e.dir, &marks) else { continue };
        if n.count == 0 {
            // (until it has said something it may still be lying any way it likes)
            vis.heading = flat(m.dir - e.dir, e.dir);
        }
        if stunned || sphere::arc_dist(m.dir, e.dir, planet.radius) > crate::reach::over(NODE_HEARS, planet.radius) {
            // nobody there: it waits for somebody to pick up
            continue;
        }
        n.cd -= dt;
        if n.cd > 0.0 {
            continue;
        }
        n.cd += NODE_EVERY;
        n.count = (n.count + 1).min(99);
        vis.state = n.count;
        told.beeps += 1;
        // On his side of it, where he can see him come
        let to = flat(m.dir - e.dir, e.dir);
        let way = Quat::from_axis_angle(e.dir, rng.gen_range(-1.3..1.3)) * to;
        let dir = sphere::offset_dir(e.dir, way, rng.gen_range(2.2..3.4), planet.radius);
        let who = who(planet.kind, scaling::mix_secs(run.timer, run.stage), rng);
        let id = enemies::spawn_enemy_at(&mut commands, &assets, &planet, who, dir, false, &sc, rng);
        if who != EnemyKind::Burrower {
            commands.entity(id).insert(Buried { timer: BURROW_SECS });
            enemies::spawn_crack_decal(&mut commands, dir, BURROW_SECS);
        }
        director.spawn_bank -= 1.0;
        told.callers += 1;
    }
}
