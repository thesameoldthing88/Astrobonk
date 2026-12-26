//! Mars's MIGRATING DUST STORM: the oldest of the events, and a row of their table like the rest
//! (`events::ROWS`, which says when). A storm-cell wanders the surface; while you're inside it,
//! ranged enemies can't see you (a mobile stealth bubble to ride or flee), and the screen
//! hazes over. Ride it to break Beamer/Lobber lines, or flee it if it drifts onto a pack.
//!
//! It gets up out on the horizon, where everybody can see it, and comes his way: a storm on the
//! far side of the world was nobody's scene.
//!
//! CO-OP: the HOST owns the storm — when it forms, where, which way it drifts — and marks
//! every astronaut standing in it with `InStorm`, which is what the ranged horde checks.
//! A client only DRAWS it: the cell's shape rides `RunSnapMsg`, and `dust_storm_visuals`
//! (the one part both machines run) dead-reckons the drift between snapshots and hazes the
//! screen from the local astronaut's own position.

use crate::content::planets::PlanetKind;
use crate::events::{ramp, Air, Event, EventKind, On};
use crate::planet::{CurrentPlanet, StageScoped};
use crate::player::Player;
use crate::sphere;
use bevy::prelude::*;

#[derive(Resource, Default)]
pub struct DustStorm {
    pub active: bool,
    pub dir: Vec3,        // storm center (unit direction on the sphere)
    pub radius: f32,      // meters
    pub heading: Vec3,    // tangent drift direction
    pub timer: f32,       // HOST: how long it still has
    /// HOST: the event that is on has let it loose.
    pub primed: bool,
    /// The LOCAL astronaut is inside — drives this machine's HUD haze only. Gameplay asks
    /// the per-astronaut `InStorm` marker instead.
    pub player_inside: bool,
    pub spawned_vis: bool,
}

/// HOST: this astronaut is inside the dust storm, so ranged enemies can't see them. A
/// marker per astronaut rather than one flag, so riding the storm hides YOU, not the squad.
#[derive(Component)]
pub struct InStorm;

#[derive(Component)]
pub struct DustStormVis;

const STORM_RADIUS: f32 = 24.0;
const STORM_ACTIVE_SECS: f32 = 26.0;
const STORM_DRIFT: f32 = 3.2; // m/s
/// How far from the squad it gets up, and how far to one side of them it may be heading, radians.
/// (It has drifted over them when a third of it is gone, if they wait for it.)
const STORM_FROM: f32 = 46.0;
const STORM_WIDE: f32 = 0.35;

/// Carry the cell along its great circle, re-projecting the heading to stay tangent.
/// The one drift step both the host's simulation and a client's dead reckoning take.
fn drift(storm: &mut DustStorm, dt: f32, radius: f32) {
    let h = (storm.heading - storm.dir * storm.heading.dot(storm.dir)).normalize_or_zero();
    if h != Vec3::ZERO {
        storm.dir = sphere::offset_dir(storm.dir, h, STORM_DRIFT * dt, radius);
        storm.heading = h;
    }
}

/// HOST: the storm while it is on, and who is standing in it.
pub fn dust_storm_sim(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    event: Res<Event>,
    mut storm: ResMut<DustStorm>,
    q_astronauts: Query<(Entity, &Player, Has<InStorm>)>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }

    // Storms only blow on Mars — elsewhere, make sure it's off and nobody stays hidden. (But a
    // whiteout is as good to hide in: nobody can aim at what he cannot see.)
    if planet.kind != PlanetKind::Mars {
        storm.active = false;
        storm.primed = false;
        let snow = event.on(EventKind::Whiteout).is_some_and(|on| crate::events::whiteout::blind(on.age));
        for (e, _, hidden) in &q_astronauts {
            if snow && !hidden {
                commands.entity(e).try_insert(InStorm);
            } else if hidden && !snow {
                commands.entity(e).try_remove::<InStorm>();
            }
        }
        return;
    }

    match event.on(EventKind::Storm) {
        Some(on) if on.age < on.row().warn => {}
        Some(on) if !storm.primed => {
            let (t, b) = sphere::tangent_frame(on.at);
            let round = on.roll_in(0, 0, 0.0, std::f32::consts::TAU);
            let out = t * round.cos() + b * round.sin();
            storm.dir = sphere::offset_dir(on.at, out, STORM_FROM, planet.radius);
            // back the way it came from, or a little to the side of it
            let back = (on.at - storm.dir * on.at.dot(storm.dir)).normalize_or(t);
            storm.heading = Quat::from_axis_angle(storm.dir, on.roll_in(0, 1, -STORM_WIDE, STORM_WIDE)) * back;
            storm.radius = STORM_RADIUS;
            storm.timer = STORM_ACTIVE_SECS;
            storm.active = true;
            storm.primed = true;
        }
        // (cut short, it lies down with the event)
        Some(on) => storm.timer = storm.timer.min(on.left()),
        None if storm.primed => {
            storm.active = false;
            storm.primed = false;
        }
        None => {}
    }
    if storm.active {
        storm.timer -= dt;
        drift(&mut storm, dt, planet.radius);
        storm.active = storm.timer > 0.0;
    }

    // Every astronaut, not just the local one: a joiner riding the storm must be as
    // invisible to the Beamers as the host would be.
    for (e, p, hidden) in &q_astronauts {
        let inside = storm.active && sphere::arc_dist(p.dir, storm.dir, planet.radius) < storm.radius;
        // `try_`: a stage change queued this same frame may already be sweeping this body.
        if inside && !hidden {
            commands.entity(e).try_insert(InStorm);
        } else if !inside && hidden {
            commands.entity(e).try_remove::<InStorm>();
        }
    }
}

/// Every machine: the day goes brown a while before anything has got up, all over the world.
pub fn air(on: &On) -> Air {
    let k = ramp(0.0, on.row().warn, on.age) * ramp(0.0, on.row().out, on.left());
    Air { sun: 1.0 - 0.40 * k, light: 1.0, tint: Vec3::new(1.0, 0.56, 0.28), share: 0.34 * k, veil: Vec3::new(0.72, 0.40, 0.24).extend(0.62 * k), shut: 0.0 }
}

/// Every machine, as soon as Mars is there: the (hidden) storm, for `scenery::dust` to hang its
/// sheets on. Not only once the world lives, because the curtain has everything on stage drawn once
/// in the dark, and the first storm used to stop the picture while its paint was mixed. Keyed on
/// it actually existing: it is StageScoped, so a flag alone would never rebuild it for a second
/// Mars stage (or a second run).
pub fn raise_the_dome(mut commands: Commands, planet: Res<CurrentPlanet>, mut storm: ResMut<DustStorm>, dome: Query<(), With<DustStormVis>>) {
    if planet.kind != PlanetKind::Mars || !dome.is_empty() {
        return;
    }
    commands.spawn((DustStormVis, Transform::from_scale(Vec3::splat(STORM_RADIUS)), Visibility::Hidden, StageScoped));
    storm.spawned_vis = true;
}

/// Every machine: where the storm stands, and the local haze flag. On a client this is also where
/// the streamed cell drifts between the 4 Hz snapshots, so it glides instead of stepping.
pub fn dust_storm_visuals(
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    role: Res<crate::net::NetRole>,
    mut storm: ResMut<DustStorm>,
    q_local: Query<&Player, With<crate::player::LocalPlayer>>,
    mut q_vis: Query<(&mut Transform, &mut Visibility), With<DustStormVis>>,
    mut up: Local<f32>,
) {
    let dt = time.delta_secs();
    if planet.kind != PlanetKind::Mars {
        storm.player_inside = false;
        for (_, mut vis) in &mut q_vis {
            *vis = Visibility::Hidden;
        }
        return;
    }

    if storm.active && !role.simulates() && dt > 0.0 {
        drift(&mut storm, dt, planet.radius);
    }

    // LOCAL only — this is the HUD haze. Gameplay reads `InStorm` on the host.
    storm.player_inside = storm.active
        && q_local
            .iter()
            .next()
            .map(|p| sphere::arc_dist(p.dir, storm.dir, planet.radius) < storm.radius)
            .unwrap_or(false);

    // it gets up off the ground, and lies down on it again
    for (mut tf, mut vis) in &mut q_vis {
        let want = if storm.active { 1.0 } else { 0.0 };
        *up += (want - *up) * (dt * 1.6).min(1.0);
        if *up < 0.02 {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        vis.set_if_neq(Visibility::Visible);
        if storm.dir != Vec3::ZERO {
            // (from the datum, not from whatever mesa it is passing over)
            tf.translation = storm.dir * planet.radius;
            tf.rotation = sphere::frame_quat(storm.dir, storm.heading);
        }
        let wide = STORM_RADIUS.max(storm.radius) * (0.86 + 0.14 * *up);
        tf.scale = Vec3::new(wide, wide * *up, wide);
    }
}
