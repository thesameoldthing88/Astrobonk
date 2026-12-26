//! CHORUS NODE: an answering machine, half buried, still plugged into something. As long as there is
//! anybody to hear it, it beeps every four seconds and one more message has arrived, on foot, out of
//! the ground beside it.
//!
//! Whoever answers was already on his way: he is paid out of the director's own bank, and he is
//! whoever the director would have sent, as long as he goes on foot. So a node makes nobody's
//! evening longer. It only changes where the horde comes up: here, instead of over the horizon.
//!
//! And what the number on its display is good for: break it, and there is a gem for every message on
//! the tape (`unplugged`). It may be worth your while to let it ring a little, with whoever answers.

use super::*;
use crate::content::enemies::{pick_spawn, spawn_table, SpawnEntry};
use crate::content::planets::PlanetKind;
use crate::pickups::{self, PickupAssets, PickupKind};
use crate::run::scaling::{self, Scaling};

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Node {
    /// New messages (`EnemyVis::state` is this number: the display shows it, and a joiner's machine
    /// beeps when it changes).
    pub count: u8,
    pub cd: f32,
}

/// Those who may: whoever is on his way all evening and goes on foot. (Nobody falls out of the ground
/// with a saucer under him, and of whom there are only a few there are not to be more.)
pub fn answers(kind: EnemyKind) -> bool {
    kind != EnemyKind::Ufo && PlanetKind::ALL.into_iter().any(|p| spawn_table(p).iter().any(|r| r.kind == kind && r.cap == u16::MAX))
}

/// Who answers this time.
fn who(planet: PlanetKind, mix: f32, rng: &mut impl Rng) -> EnemyKind {
    let table: Vec<SpawnEntry> = spawn_table(planet).iter().filter(|r| answers(r.kind)).copied().collect();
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
        if stunned || sphere::arc_dist(m.dir, e.dir, planet.radius) > NODE_HEARS {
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
            climb::bury(&mut commands, &planet, id, dir);
        }
        director.spawn_bank -= 1.0;
        told.callers += 1;
    }
}

/// How many gems there are in one with so many messages on it.
pub fn pays(count: u8) -> u8 {
    count.min(NODE_PAYS)
}

/// HOST: broken, and there goes the tape.
pub fn unplugged(
    broken: On<Remove, Node>,
    q: Query<(&Enemy, &Node)>,
    mut commands: Commands,
    things: Option<Res<PickupAssets>>,
    planet: Option<Res<CurrentPlanet>>,
    mut fx: MessageWriter<NeighbourFxMsg>,
    mut told: ResMut<NeighbourTelemetry>,
) {
    let (Some(things), Some(planet), Ok((e, n))) = (things, planet, q.get(broken.entity)) else { return };
    let many = pays(n.count);
    if e.hp > 0.0 || many == 0 {
        return;
    }
    let rng = &mut rand::thread_rng();
    for _ in 0..many {
        pickups::toss_pickup(&mut commands, &things, &planet, e.dir, PickupKind::Xp(1.0), rng.gen_range(1.2..4.2));
    }
    told.unheard += many as u32;
    fx.write(say(NeighbourFx::Unplugged { dir: e.dir, many }));
}

pub fn self_check() -> Result<(), String> {
    // Letting it ring is a gamble and not a trade: a message is worth what the smallest of those who
    // bring them is worth, and there is an end to it.
    if (0..=99).any(|n| pays(n) > n) || pays(1) != 1 || pays(99) != NODE_PAYS || EnemyKind::Shambler.def().xp < 1.0 {
        return Err("an answering machine pays more than its messages are worth".into());
    }
    Ok(())
}
