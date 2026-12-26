//! GLOWSPORE HORROR: the piñata from a birthday nobody came to. It has been waiting for somebody to
//! hit it for so long that it has changed its mind. It stands and rocks until you come near, and
//! then it runs: straight away from you, through the horde, laughing. Every blow knocks a sweet out
//! of it. It is a little slower than you are, for ten seconds; then it is not any more, and after
//! twelve it is over the edge of the world in one leap, and the party is over. (It used to be gone
//! where it stood, and whoever had chased it to the end had it burst at arm's length like a soap
//! bubble. Nobody ever sees one stop being there.)

use super::lens::Between;
use super::*;
use crate::pickups::{self, PickupAssets, PickupKind};

/// `EnemyVis::state`: how it stands there, how it runs, how it runs in the end, and off it goes.
pub const ROCKS: u8 = 0;
pub const RUNS: u8 = 1;
pub const BOLTS: u8 = 2;
pub const LEAPS: u8 = 3;

/// If somebody still has it in his picture so long after that, he must have been carried after it
/// (seconds).
const ENOUGH: f32 = 8.0;

/// How high it is in the air, and how far round, so long after it took off.
pub fn leap(age: f32) -> (f32, f32) {
    let x = (age / PINATA_LEAP.0).clamp(0.0, 1.0);
    (4.0 * PINATA_LEAP.1 * x * (1.0 - x), TAU * x * x * (3.0 - 2.0 * x))
}

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Pinata {
    /// How long it still runs, and below nought how long ago it took off; `None`: it has not seen
    /// you yet.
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
    let (marks, views) = (astro.marks(), astro.views());
    let between = Between { planet: &planet, props: &props };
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
        // (as long as somebody holds it, or the sky does, it is not running; in the air nobody does)
        let was = p.left.unwrap_or(0.0);
        let left = was - if stunned && was > 0.0 { 0.0 } else { dt };
        p.left = Some(left);
        if was > 0.0 && left <= 0.0 {
            // and off, laughing
            fx.write(say(NeighbourFx::PartyOver { dir: up, broke: false }));
        }
        let flies = left <= 0.0 && left > -PINATA_LEAP.0;
        if left <= -PINATA_LEAP.0 {
            let middle = planet.surface_point(up) + up * (0.7 * e.scale);
            let seen = views.iter().any(|v| lens::shows(v, middle, 1.3 * e.scale, &between));
            if !seen || left < -PINATA_LEAP.0 - ENOUGH {
                told.escapes += 1;
                told.seen_off += seen as u32;
                commands.entity(id).try_despawn();
                continue;
            }
        }
        // Away from him, but not in a straight line to be shot down along; and in the end, when it is
        // too late for that, straight away.
        let gear = 1.0 - (left / PINATA_BOLTS.0).clamp(0.0, 1.0);
        let away = mark.map_or(p.heading, |m| flat(up - m.dir, up));
        let away = if away == Vec3::ZERO { p.heading } else { away };
        let want = Quat::from_axis_angle(up, (now * 1.9 + e.wobble).sin() * 0.6 * (1.0 - gear)) * away;
        p.heading = turn_toward(p.heading, want, up, if flies { 0.0 } else { 6.0 * dt });
        // it lets you come close: that is what makes it a chase
        let lead = ((14.0 - arc) / 10.0).clamp(0.0, 1.0);
        let jogs = e.speed * (1.0 - e.slow) * (0.78 + 0.22 * lead);
        let speed = match () {
            _ if flies => PINATA_LEAP.2,
            _ if stunned => 0.0,
            _ => jogs + (PINATA_BOLTS.1 * (1.0 - 0.5 * e.slow) - jogs).max(0.0) * gear * gear,
        };
        let (heading, nothing) = (p.heading, PropColliders::default());
        p.heading = stroll(&mut e, heading, speed, if flies { &nothing } else { &props }, &planet, dt);
        if p.heading == Vec3::ZERO {
            p.heading = heading;
        }
        let state = if flies { LEAPS } else if gear > 0.0 { BOLTS } else { RUNS };
        *vis = EnemyVis { state, alt: if flies { leap(-left).0 } else { 0.0 }, heading: p.heading };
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
