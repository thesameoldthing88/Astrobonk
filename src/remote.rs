//! Drawing OTHER players on a co-op client.
//!
//! The host simulates every astronaut and replicates a compact `NetTransform` per player.
//! A client receives those as bare entities — `PlayerId`, `NetTransform`, `PlayerVitals`,
//! `NetHero`, `NetComet` and nothing else — so by default nothing is drawn. This module
//! gives each one the astronaut rig in its own suit and drives it from the
//! replicated pose; `milo::animate` then moves it exactly as it moves the local astronaut, and
//! `echo.rs` fires its weapons.
//!
//! THE CENTRAL RULE: a remote astronaut never gets a `Player` or `PlayerState` component.
//! Two reasons, both load-bearing:
//!   1. `player_physics` iterates every `&mut Player` and overwrites the Transform from
//!      local physics, which would stomp the network-driven pose every frame.
//!   2. Roughly thirty systems locate the player with `.single()` on `Player`/`PlayerState`
//!      (HUD, camera, enemy targeting, pickups, panels). A second match makes those return
//!      `Err(MultipleEntities)` and silently early-return — no panic, no log. Two of them
//!      fail even quieter: the Anubot verdict beam and Craterpillar contact damage just
//!      stop hurting the player while everything else keeps running.
//! So remotes are VISUAL ONLY: a rig, a Transform, and enough finite-differenced motion to
//! animate. That keeps the client's `Player` count at exactly one and needs zero changes to
//! the systems above.

use crate::config::{PLAYER_HEIGHT, REMOTE_SMOOTH_RATE, REMOTE_SNAP_ARC};
use crate::content::characters::AstronautKind;
use crate::planet::CurrentPlanet;
use crate::player::Player;
use crate::sphere;
use crate::worn::{NetWorn, Worn};
use bevy::prelude::*;

/// A replicated astronaut we are DRAWING (never simulating). Holds the smoothed pose plus
/// the motion we derive for the animator.
#[derive(Component)]
pub struct RemoteAstronaut {
    /// Smoothed surface direction — chases the replicated `NetTransform.dir`.
    pub dir: Vec3,
    pub height: f32,
    pub facing: Vec3,
    /// Tangential speed in m/s, finite-differenced from the SMOOTHED dir (see below).
    pub speed: f32,
    pub vel_r: f32,
    pub grounded: bool,
    /// Mid-slide on the host — the rig tucks exactly as the local astronaut's does.
    pub sliding: bool,
    /// Touchdowns seen, and how hard the last one was (m/s): the landing squash.
    pub landings: u32,
    pub impact: f32,
    /// The suit this rig wears, and with what on; rebuilt if the replicated NetHero or NetWorn changes.
    pub hero: AstronautKind,
    pub worn: Worn,
}

pub struct RemoteVisualsPlugin;

impl Plugin for RemoteVisualsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (spawn_remote_rigs, refit_remote_rigs, drive_remote_transforms, crate::echo::keep)
                .chain()
                .before(crate::combat::weapon_fire)
                .run_if(in_state(crate::AppState::InRun))
                .run_if(crate::net::is_client),
        )
        // NOT gated on is_client: a client that drops mid-run still has to clean up.
        .add_systems(OnExit(crate::AppState::InRun), despawn_remote_rigs);
    }
}

/// Give every remote astronaut a rig. This POLLS rather than using `Added<>` or an observer
/// on purpose: the replicated entity, our own `MyPlayerId`, and `CurrentPlanet` can arrive
/// in any order, and a one-shot trigger fired before the other two exist would be lost.
/// Polling self-heals.
fn spawn_remote_rigs(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    planet: Res<CurrentPlanet>,
    mine: Res<crate::net::MyPlayerId>,
    q_new: Query<
        (Entity, &crate::player::PlayerId, &crate::net::NetTransform, Option<&crate::net::NetHero>, Option<&NetWorn>),
        (Without<Player>, Without<RemoteAstronaut>),
    >,
) {
    // Until the host tells us who we are we cannot distinguish teammates from the server's
    // copy of ourselves, so we draw NOBODY rather than risk a ghost twin.
    let Some(my_id) = mine.0 else { return };

    for (e, pid, nt, hero, worn) in &q_new {
        if pid.0 == my_id {
            continue; // the server's copy of us — we already draw our own predicted body
        }
        // The teammate's own suit, from the replicated NetHero (it rides in with the
        // entity, so the fallback only covers a pre-hero host).
        let hero = hero.map(|h| crate::net::hero_from_code(h.0)).unwrap_or(AstronautKind::Buzz);
        let worn = worn.map(|w| Worn::from_wire(w.0)).unwrap_or_default();

        let up = nt.dir;
        let tf = Transform {
            translation: planet.surface_point(up) + up * (nt.height + PLAYER_HEIGHT * 0.5),
            rotation: sphere::frame_quat(up, nt.facing),
            ..default()
        };

        commands.entity(e).insert((
            RemoteAstronaut {
                dir: nt.dir,
                height: nt.height,
                facing: nt.facing,
                speed: 0.0,
                vel_r: 0.0,
                grounded: true,
                sliding: nt.sliding,
                landings: 0,
                impact: 0.0,
                hero,
                worn,
            },
            tf,
            Visibility::default(),
        ));
        // No StageScoped: this entity belongs to the server. Letting despawn_stage reap it
        // would pull a replicated entity out from under replicon.
        // a teammate's flashlight lights the ground but casts no shadow (L9)
        crate::milo::build(&mut commands, e, &mut meshes, &mut materials, hero.look_in(worn), crate::milo::Beam::Plain);
        info!("NET remote visual: built rig for player {}", pid.0);
    }
}

/// Re-suit a teammate whose suit changed. On a fresh join the host seats a peer before
/// its first build heartbeat says which suit it wears, so the NetHero a client first sees can be
/// the host's pick for half a second; this is what makes the suit follow.
fn refit_remote_rigs(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(Entity, &crate::net::NetHero, Option<&NetWorn>, &mut RemoteAstronaut)>,
) {
    for (e, hero, worn, mut r) in &mut q {
        let want = (crate::net::hero_from_code(hero.0), worn.map(|w| Worn::from_wire(w.0)).unwrap_or_default());
        if (r.hero, r.worn) == want {
            continue;
        }
        (r.hero, r.worn) = want;
        commands.entity(e).despawn_related::<Children>();
        // a teammate's flashlight lights the ground but casts no shadow (L9)
        crate::milo::build(&mut commands, e, &mut meshes, &mut materials, r.hero.look_in(r.worn), crate::milo::Beam::Plain);
        info!("NET remote visual: re-suited a teammate in the {} suit", r.hero.def().name);
    }
}

/// Ease the drawn pose toward the last replicated snapshot and reconstruct the Transform
/// with exactly the same formula `player_physics` uses, so a remote stands on the terrain
/// the same way the local astronaut does.
pub(crate) fn drive_remote_transforms(
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    (timetable, link): (Res<crate::worlds::pebble::train::Timetable>, Option<Res<bevy_replicon_renet::RenetClient>>),
    mut q: Query<(&crate::net::NetTransform, &mut RemoteAstronaut, &mut Transform)>,
) {
    // how long ago what is drawn of them was so
    let late = link.map_or(0.0, |l| l.rtt() as f32).min(0.4) + 1.0 / REMOTE_SMOOTH_RATE;
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let k = 1.0 - (-REMOTE_SMOOTH_RATE * dt).exp();
    let ka = 1.0 - (-9.0 * dt).exp();

    for (nt, mut r, mut tf) in &mut q {
        let prev = r.dir;
        let prev_h = r.height;

        // Great-circle chase toward the snapshot, with a hard snap for big jumps. The snap
        // is not optional: sphere::step_toward returns its input unchanged when the angle is
        // near-antipodal, so a teleport or stage change would freeze the rig forever.
        let ang = r.dir.angle_between(nt.dir);
        r.dir = if ang * planet.radius > REMOTE_SNAP_ARC || ang > std::f32::consts::PI - 1e-3 {
            nt.dir
        } else {
            sphere::step_toward(r.dir, nt.dir, ang * k)
        };
        r.height += (nt.height - r.height) * k;
        // Renormalizing is mandatory — translation is derived from this direction, so a
        // shortened vector sinks the rig into the crust.
        r.facing = r.facing.lerp(nt.facing, k).try_normalize().unwrap_or(nt.facing);

        // Derive motion for the animator from the SMOOTHED pose, not the raw snapshots:
        // snapshots only change on frames a packet arrived, so differencing them reads zero
        // on every other frame and the gait strobes between walking and idle.
        //
        // Two subtleties, both of which silently halve the reported speed if got wrong —
        // and speed drives gait amplitude, so wrong speed means skating feet:
        //   * use the LOCAL surface radius, the same one `sphere::advance` integrates with
        //     (planet.surface(dir) + height), not the nominal planet.radius;
        //   * measure the CHORD, not `angle_between`. The per-frame angle is ~1e-3 rad, so
        //     `acos(dot)` is evaluated where dot ≈ 1 - 5e-7; at f32 precision that
        //     quantizes toward 1.0 and biases every sample low. Chord length is stable at
        //     small angles and equals r·θ to within (θ/2)²/6.
        let local_r = planet.surface(r.dir) + r.height;
        r.speed += ((r.dir - prev).length() * local_r / dt - r.speed) * ka;
        r.vel_r += ((r.height - prev_h) / dt - r.vel_r) * ka;
        let grounded = nt.height <= 0.02;
        if grounded && !r.grounded {
            r.landings = r.landings.wrapping_add(1);
            r.impact = (-r.vel_r).max(0.0);
        }
        r.grounded = grounded;
        r.sliding = nt.sliding;

        let up = timetable.along(&planet, r.dir, r.height, late);
        tf.translation = planet.surface_point(up) + up * (r.height + PLAYER_HEIGHT * 0.5);
        tf.rotation = sphere::frame_quat(up, r.facing);
    }
}

/// Strip the rigs when the run ends. Replicated entities carry no `StageScoped`, so neither
/// `despawn_stage` nor the stage-transition sweep touches them and the rigs would otherwise
/// follow us back to the main menu. Remove our components and children only — the root
/// entity is the server's to despawn.
fn despawn_remote_rigs(mut commands: Commands, q: Query<(Entity, &Children), With<RemoteAstronaut>>) {
    for (root, children) in &q {
        for c in children.iter() {
            commands.entity(c).despawn();
        }
        commands
            .entity(root)
            .remove::<(RemoteAstronaut, crate::echo::Echo, crate::milo::Milo)>()
            .remove::<Children>();
    }
}
