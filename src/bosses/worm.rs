//! The Craterpillar's body: a string of helmets that goes where the head has been.

use crate::config::*;
use crate::content::enemies::BossKind;
use crate::horde::HordeMat;
use crate::messages::*;
use crate::planet::CurrentPlanet;
use crate::player::Player;
use crate::run::RunState;
use crate::sphere;
use bevy::prelude::*;

/// The Craterpillar's head records the ground it has crossed so its body can
/// follow — a worm that literally laps the tiny planet.
#[derive(Component)]
pub struct CraterpillarHead {
    pub trail: std::collections::VecDeque<Vec3>, // recent head directions, front = newest
}

/// One body chunk following the head's trail at a fixed stride behind it.
#[derive(Component)]
pub struct CraterpillarSegment {
    pub head: Entity,
    pub idx: usize,
    pub damage: f32,
    pub scale: f32,
}

pub const WORM_SEGMENTS: usize = 12;
const WORM_STRIDE: usize = 2; // trail points between segments
const WORM_TRAIL_STEP: f32 = 0.55; // meters between recorded trail points

/// Records the Craterpillar head's path and threads its body segments along it;
/// segments deal contact damage and vanish when the head dies.
#[allow(clippy::type_complexity)]
pub fn craterpillar_update(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    run: Res<RunState>,
    q_player: Query<(Entity, &Transform), (With<Player>, Without<CraterpillarSegment>, Without<CraterpillarHead>)>,
    mut set: ParamSet<(
        Query<(Entity, &Transform, &mut CraterpillarHead)>,
        Query<(Entity, &CraterpillarSegment, &mut Transform, &Mesh3d, &MeshMaterial3d<HordeMat>, &bevy::mesh::MeshTag)>,
    )>,
    mut writer: MessageWriter<PlayerHitMsg>,
    mut gone: MessageWriter<crate::orbit::Gone>,
) {
    use std::collections::HashMap;
    let t_now = time.elapsed_secs();
    // 1) extend each head's trail (distance-based so it's framerate-independent)
    let mut snapshots: HashMap<Entity, Vec<Vec3>> = HashMap::new();
    for (e, tf, mut head) in &mut set.p0() {
        let d = tf.translation.normalize_or_zero();
        let need = head.trail.front().map(|f| f.distance(d) * planet.radius > WORM_TRAIL_STEP).unwrap_or(true);
        if need && d != Vec3::ZERO {
            head.trail.push_front(d);
        }
        let cap = WORM_SEGMENTS * WORM_STRIDE + 4;
        while head.trail.len() > cap {
            head.trail.pop_back();
        }
        snapshots.insert(e, head.trail.iter().copied().collect());
    }

    // 2) place segments along their head's trail + contact damage
    let ptf: Vec<(Entity, Vec3)> = q_player.iter().map(|(e, t)| (e, t.translation)).collect();
    for (se, seg, mut stf, mesh, mat, tag) in &mut set.p1() {
        let Some(trail) = snapshots.get(&seg.head) else {
            // The head is gone, so the worm goes: pulled up after it bead by bead.
            gone.write(crate::orbit::Gone {
                mesh: mesh.0.clone(),
                mat: mat.0.clone(),
                tag: tag.clone(),
                pos: stf.translation,
                scale: seg.scale,
                way: Vec3::ZERO,
                heft: crate::orbit::Heft::Elite,
                crit: false,
                tint: crate::bits::GOLD,
                body: crate::bits::lin(BossKind::Craterpillar.def().color),
                wait: ORBIT_HOLD[2] + 0.075 * (seg.idx + 1) as f32,
                net: None,
            });
            commands.entity(se).despawn();
            continue;
        };
        if trail.is_empty() {
            continue;
        }
        let i = (seg.idx * WORM_STRIDE).min(trail.len() - 1);
        let dir = trail[i];
        // ---- undulation: a wave travelling down the body (skill recipe R6).
        // Each segment lags the one ahead by a fixed phase, so the worm ripples
        // instead of sliding along the trail like a flat train.
        let phase = t_now * 3.9 - seg.idx as f32 * 0.8;
        let ripple = phase.sin();
        // Nearly uniform amplitude: a big whip growth down the body reads as FLOPPY
        // (tail flailing loose). A muscular worm holds its shape — barely any growth.
        let whip = 1.0 + seg.idx as f32 * 0.015;
        let lift = ripple * 0.40 * seg.scale * whip;
        let pos = planet.surface_point(dir) + dir * (seg.scale * 0.6 + lift);
        stf.translation = pos;
        // orient along the trail toward the next-newer point
        let ahead = trail[i.saturating_sub(1)];
        let fwd = (planet.surface_point(ahead) - pos).normalize_or_zero();
        let fwd = if fwd == Vec3::ZERO { sphere::tangent_frame(dir).0 } else { fwd };
        let base = sphere::frame_quat(dir, fwd);
        // serpentine: roll into the wave AND yaw side-to-side a quarter-phase later,
        // so the body snakes rather than just bobbing.
        stf.rotation = base
            * Quat::from_rotation_z(ripple * 0.26 * whip)
            * Quat::from_rotation_y((phase - 1.57).sin() * 0.13);
        // squash on the down-beat, stretch on the crest (volume preserved)
        let sy = 1.0 + ripple * 0.12;
        stf.scale = Vec3::new(seg.scale / sy.sqrt(), seg.scale * sy, seg.scale / sy.sqrt());

        {
            for (pe, pp) in ptf.iter().copied() {
                let reach = seg.scale * 0.6 + PLAYER_RADIUS + 0.25;
                if pos.distance_squared(pp) < reach * reach {
                    writer.write(PlayerHitMsg { victim: pe, amount: seg.damage, from: pos, attacker: None });
                }
            }
        }
    }
}
