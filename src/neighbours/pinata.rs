//! GLOWSPORE HORROR: the piñata from a birthday nobody came to. It has been waiting for somebody to
//! hit it for so long that it has changed its mind. It stands and rocks until you come near, and
//! then it runs: straight away from you, through the horde, laughing. Every blow knocks a sweet out
//! of it. After twelve seconds it is over the horizon and the party is over.

use super::*;
use crate::pickups::{self, PickupAssets, PickupKind};

/// `EnemyVis::state`.
pub const ROCKS: u8 = 0;
pub const RUNS: u8 = 1;

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Pinata {
    /// How long it still runs; `None`: it has not seen you yet.
    pub left: Option<f32>,
    /// Its health when last looked at: what is gone since then was a blow.
    pub hp: f32,
    pub cd: f32,
    pub sweets: u8,
    pub heading: Vec3,
}

/// What falls out of it.
fn sweet(rng: &mut impl Rng) -> PickupKind {
    match rng.gen_range(0..100) {
        0..=3 => PickupKind::Food,
        4..=27 => PickupKind::Gold(2),
        _ => PickupKind::Xp(2.0),
    }
}

/// HOST: catch.
#[allow(clippy::too_many_arguments)]
pub fn run(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    props: Res<PropColliders>,
    things: Option<Res<PickupAssets>>,
    astro: Astronauts,
    mut q: Query<(Entity, &mut Enemy, &mut Pinata, &mut EnemyVis, Has<Stunned>)>,
    mut fx: MessageWriter<NeighbourFxMsg>,
    mut told: ResMut<NeighbourTelemetry>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 || q.is_empty() {
        return;
    }
    let marks = astro.marks();
    let now = time.elapsed_secs();
    let rng = &mut rand::thread_rng();
    for (id, mut e, mut p, mut vis, stunned) in &mut q {
        enemies::tick_enemy(&mut e, dt);
        let up = e.dir;
        p.cd -= dt;
        let was = if p.hp <= 0.0 { e.max_hp } else { p.hp };
        let struck = e.hp < was - 0.01;
        p.hp = e.hp;
        if struck && p.cd <= 0.0 && p.sweets < PINATA_SWEETS {
            if let Some(things) = &things {
                p.cd = PINATA_EVERY;
                p.sweets += 1;
                told.sweets += 1;
                pickups::toss_pickup(&mut commands, things, &planet, up, sweet(rng), rng.gen_range(0.8..2.4));
                fx.write(say(NeighbourFx::Sweet { dir: up }));
            }
        }
        let mark = nearest(up, &marks);
        let arc = mark.map_or(f32::MAX, |m| sphere::arc_dist(up, m.dir, planet.radius));
        if p.heading == Vec3::ZERO {
            p.heading = vis.heading;
        }
        if p.left.is_none() {
            if arc < PINATA_SEES || struck {
                p.left = Some(PINATA_SECS);
                told.parties += 1;
            }
            let look = mark.map_or(p.heading, |m| flat(m.dir - up, up));
            p.heading = turn_toward(p.heading, look, up, 2.5 * dt);
            *vis = EnemyVis { state: ROCKS, alt: 0.0, heading: p.heading };
            continue;
        }
        // (as long as somebody holds it, or the sky does, it is not running)
        let left = p.left.unwrap_or(0.0) - if stunned { 0.0 } else { dt };
        p.left = Some(left);
        if left <= 0.0 {
            told.escapes += 1;
            fx.write(say(NeighbourFx::PartyOver { dir: up, broke: false }));
            commands.entity(id).despawn();
            continue;
        }
        // away from him, but not in a straight line to be shot down along
        let away = mark.map_or(p.heading, |m| flat(up - m.dir, up));
        let away = if away == Vec3::ZERO { p.heading } else { away };
        let want = Quat::from_axis_angle(up, (now * 1.9 + e.wobble).sin() * 0.6) * away;
        p.heading = turn_toward(p.heading, want, up, 6.0 * dt);
        // it lets you come close: that is what makes it a chase
        let lead = ((14.0 - arc) / 10.0).clamp(0.0, 1.0);
        let speed = if stunned { 0.0 } else { e.speed * (1.0 - e.slow) * (0.78 + 0.22 * lead) };
        let heading = p.heading;
        p.heading = stroll(&mut e, heading, speed, &props, &planet, dt);
        if p.heading == Vec3::ZERO {
            p.heading = heading;
        }
        *vis = EnemyVis { state: RUNS, alt: 0.0, heading: p.heading };
    }
}

/// All of it at once: what everybody else came to a birthday for.
pub fn breaks(
    broken: On<Remove, Pinata>,
    q: Query<&Enemy, With<Pinata>>,
    mut commands: Commands,
    things: Option<Res<PickupAssets>>,
    planet: Option<Res<CurrentPlanet>>,
    mut fx: MessageWriter<NeighbourFxMsg>,
    mut told: ResMut<NeighbourTelemetry>,
) {
    let (Some(things), Some(planet), Ok(e)) = (things, planet, q.get(broken.entity)) else { return };
    if e.hp > 0.0 {
        return;
    }
    let rng = &mut rand::thread_rng();
    for i in 0..PINATA_BURST {
        let kind = if i == 0 { PickupKind::Food } else { sweet(rng) };
        pickups::toss_pickup(&mut commands, &things, &planet, e.dir, kind, rng.gen_range(1.0..4.5));
        told.sweets += 1;
    }
    fx.write(say(NeighbourFx::PartyOver { dir: e.dir, broke: true }));
}
