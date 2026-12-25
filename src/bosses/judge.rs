//! Judge Anubot's beam: the light, the body that turns to look down it, and whom it burns.

use crate::enemies::{Enemy, EnemyAssets, Stunned};
use crate::horde;
use crate::messages::*;
use crate::planet::{CurrentPlanet, StageScoped};
use crate::player::Player;
use crate::sphere;
use bevy::prelude::*;
use std::collections::HashMap;

use super::Boss;

/// Judge Anubot's signature: a rotating "Verdict Beam" lighthouse sweep.
#[derive(Component)]
pub struct AnubotBeam {
    pub angle: f32,   // current sweep angle around the boss's up-axis
    pub state: u8,    // 0 idle, 1 charging (telegraph), 2 firing
    pub timer: f32,   // time left in the current state
}

impl Default for AnubotBeam {
    fn default() -> Self {
        Self { angle: 0.0, state: 0, timer: 2.5 }
    }
}

impl AnubotBeam {
    /// Sweep speed in rad/s: slow while charging (the telegraph), fast while firing, and
    /// faster each phase. Shared with the co-op client, which spins its copy of the beam
    /// between boss snapshots with exactly these numbers.
    pub fn spin(state: u8, phase: u8) -> f32 {
        let ph = phase as f32;
        match state {
            1 => 0.5,
            2 => 1.15 * (1.0 + 0.3 * ph),
            _ => 0.25,
        }
    }
    /// How long a state lasts once entered. The client restarts its local timer from this
    /// when a snapshot reports a new state, which is all the charge-up pose needs.
    pub fn state_secs(state: u8, phase: u8) -> f32 {
        let ph = phase as f32;
        match state {
            1 => 1.3 - 0.3 * ph,          // shorter telegraph as he enrages
            2 => 3.0 + 0.6 * ph,          // longer sweep
            _ => (2.6 - 0.7 * ph).max(0.8), // shorter rest
        }
    }
    /// World-space heading of the beam for a boss standing at `up`.
    pub fn heading(&self, up: Vec3) -> Vec3 {
        let base = sphere::tangent_frame(up).0;
        (Quat::from_axis_angle(up, self.angle) * base).normalize_or_zero()
    }
    /// What the body behind it turns to, standing at `from`: whoever it is after, or down its
    /// own light while that is lit (the light comes out of its eye).
    pub fn faces(&self, up: Vec3, from: Vec3, quarry: Vec3) -> Vec3 {
        if self.state == 0 { quarry } else { from + self.heading(up) * BEAM_LENGTH }
    }
}

#[derive(Component)]
pub struct AnubotBeamVis {
    pub boss: Entity,
    /// Its outline, for high contrast (bent to the world like the light itself).
    pub hull: Handle<Mesh>,
}

const BEAM_LENGTH: f32 = 34.0;
const BEAM_WIDTH: f32 = 2.4;

/// Judge Anubot's Verdict Beam — a lighthouse railbeam that telegraphs, then sweeps the
/// surface. Idle → charge (dim, slow rotate) → fire (bright, faster, damaging) → idle.
/// HOST-only: this advances the beam and deals the damage. What it looks like is
/// `anubot_beam_visuals`, which a co-op client runs on its streamed copy of the boss.
pub fn anubot_beam_system(
    time: Res<Time>,
    q_player: Query<(Entity, &Transform), (With<Player>, Without<AnubotBeam>)>,
    mut q_boss: Query<(Entity, &Transform, &Enemy, &Boss, &mut AnubotBeam), Without<Stunned>>,
    mut writer: MessageWriter<PlayerHitMsg>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    // Every astronaut in the corridor is hit — a sweeping beam is AoE, not single-target.
    let ppos: Vec<(Entity, Vec3)> = q_player.iter().map(|(e, t)| (e, t.translation)).collect();
    for (e, tf, enemy, boss, mut beam) in &mut q_boss {
        beam.timer -= dt;
        beam.angle = (beam.angle + AnubotBeam::spin(beam.state, boss.phase) * dt) % std::f32::consts::TAU;
        if beam.timer <= 0.0 {
            beam.state = match beam.state {
                0 => 1,
                1 => 2,
                _ => 0,
            };
            beam.timer = AnubotBeam::state_secs(beam.state, boss.phase);
        }
        // damage while firing
        if beam.state != 2 {
            continue;
        }
        let up = tf.translation.normalize_or_zero();
        let heading = beam.heading(up);
        for (pe, pp) in ppos.iter().copied() {
            let v = pp - tf.translation;
            let along = v.dot(heading);
            let perp = (v - heading * along - up * v.dot(up)).length();
            if along > 0.0 && along < BEAM_LENGTH && perp < BEAM_WIDTH {
                writer.write(PlayerHitMsg {
                    victim: pe,
                    amount: enemy.damage * 1.2,
                    from: tf.translation,
                    attacker: Some(e),
                });
            }
        }
    }
}

/// The Verdict Beam as everyone SEES it: the light, and the body that turns to look down it
/// (how he rears up behind it is his tag's: `horde::act`). Runs on host and client alike — on a
/// client the boss is a streamed proxy whose `AnubotBeam` is kept in step from BossRec — so a
/// joiner gets the same dodge tell the host does. Must run after whatever placed the boss this
/// frame (enemy_move on the host, drive_boss_proxies on a client).
#[allow(clippy::type_complexity)]
pub fn anubot_beam_visuals(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    mut q_boss: Query<(Entity, &Enemy, &mut Transform, &Boss, &AnubotBeam)>,
    mut q_vis: Query<
        (Entity, &AnubotBeamVis, &mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>),
        Without<AnubotBeam>,
    >,
) {
    let mut lit: HashMap<Entity, (Vec3, Vec3, u8, f32)> = HashMap::new();
    for (e, enemy, mut tf, boss, beam) in &mut q_boss {
        let up = enemy.dir;
        let heading = beam.heading(up);
        if beam.state > 0 {
            // he comes round to it while it gathers, and may not lag behind it once it burns
            let weight = if beam.state == 2 { 0.6 } else { 2.4 };
            tf.rotation = horde::come_round(tf.rotation, up, heading, weight, time.delta_secs());
        }
        let since = AnubotBeam::state_secs(beam.state, boss.phase) - beam.timer;
        lit.insert(e, (up, heading, beam.state, since));
    }

    // place / colour / show the light
    for (ve, vis, mut tf, mut visibility, mut mat) in &mut q_vis {
        let Some((up, heading, state, since)) = lit.get(&vis.boss).copied() else {
            // Its boss is gone (dead, or a client's proxy reaped): the light goes with it.
            commands.entity(ve).try_despawn();
            continue;
        };
        if state == 0 {
            *visibility = Visibility::Hidden;
            continue;
        }
        *visibility = Visibility::Visible;
        // a third as wide while it only warns; it bursts open as it fires
        let wide = if state == 2 { 0.3 + 0.7 * (since / 0.12).clamp(0.0, 1.0) } else { 0.3 };
        tf.translation = planet.surface_point(up);
        tf.rotation = sphere::frame_quat(up, heading);
        tf.scale = Vec3::new(wide, 1.0, 1.0);
        let want = if state == 2 { &assets.beam_fire_mat } else { &assets.beam_charge_mat };
        if mat.0 != *want {
            mat.0 = want.clone();
        }
    }
}

/// Spawn the (hidden) light that `anubot_beam_visuals` drives for `boss`. Shared by the host's
/// `spawn_boss` and the client's boss proxy, so both build the identical visual.
pub fn spawn_anubot_beam_vis(commands: &mut Commands, meshes: &mut Assets<Mesh>, assets: &EnemyAssets, planet: &CurrentPlanet, boss: Entity) {
    // (he leans metres out of the box his mesh was measured in, and there is one of him)
    commands.entity(boss).insert(bevy::camera::visibility::NoFrustumCulling);
    let mut light = |fat| meshes.add(horde::bosses::verdict_beam(planet.radius, BEAM_LENGTH, BEAM_WIDTH, fat));
    commands.spawn((
        AnubotBeamVis { boss, hull: light(0.14) },
        Mesh3d(light(0.0)),
        MeshMaterial3d(assets.beam_charge_mat.clone()),
        Transform::default(),
        Visibility::Hidden,
        StageScoped,
    ));
}
