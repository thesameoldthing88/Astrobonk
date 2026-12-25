//! The big ones: minibosses and stage bosses. Who they are is a table (`content::enemies`:
//! `BossKind`), what they look like is `horde/bosses.rs`; here is what they DO.
//!
//! `worm` the Craterpillar's body · `judge` Judge Anubot's beam.

mod judge;
mod worm;

pub use judge::*;
pub use worm::*;

use crate::config::*;
use crate::content::enemies::{BossKind, EnemyKind};
use crate::enemies::{spawn_enemy_at, telegraph_bundle, Enemy, EnemyAssets, EnemyProjectile, Stunned, Telegraph};
use crate::horde;
use crate::messages::*;
use crate::planet::{CurrentPlanet, StageScoped};
use crate::player::Player;
use crate::run::scaling::{self, Scaling};
use crate::run::RunState;
use crate::sphere;
use bevy::prelude::*;
use rand::Rng;

#[derive(Component)]
pub struct Boss {
    pub kind: BossKind,
    pub attack_timer: f32,
    pub burst_timer: f32,
    pub phase: u8, // 0 = P1 (>66% HP), 1 = P2 (33-66%), 2 = P3 (<33%)
}

/// Which stage mark a miniboss was summoned for (0 = the 7:00 spike, 1 = the 2:00 one).
/// Host-only: it decides the guaranteed chest (§3), which reaches clients via RunSnapMsg.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct MinibossSlot(pub u8);

/// Spawn a boss or miniboss 30 m from `player_dir`; returns the head entity.
pub fn spawn_boss(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    assets: &EnemyAssets,
    planet: &CurrentPlanet,
    player_dir: Vec3,
    kind: BossKind,
    sc: &Scaling,
) -> Entity {
    let def = kind.def();
    let mut rng = rand::thread_rng();
    let heading = {
        let (t, b) = sphere::tangent_frame(player_dir);
        let a = rng.gen_range(0.0..std::f32::consts::TAU);
        t * a.cos() + b * a.sin()
    };
    let dir = sphere::offset_dir(player_dir, heading, 30.0, planet.radius);
    let hp = def.hp * sc.boss_hp;
    let pos = planet.surface_point(dir) + dir * def.scale * 0.8;
    let is_worm = kind == BossKind::Craterpillar;
    let is_anubot = kind == BossKind::Anubot;
    let contact_dmg = def.damage * sc.boss_dmg;
    let head = commands
        .spawn((
            Enemy {
                kind: EnemyKind::Bruiser,
                dir,
                hover: 0.0,
                speed: def.speed,
                damage: contact_dmg,
                xp: 50.0,
                hp,
                max_hp: hp,
                elite: true,
                contact_cd: 0.0,
                slow: 0.0,
                knock: Vec3::ZERO,
                flash: 0.0,
                scale: def.scale,
                wobble: 0.0,
                stride: 0.0,
            },
            Boss { kind, attack_timer: 4.0, burst_timer: 7.0, phase: 0 },
            horde::body(assets.boss_meshes[&kind].clone(), assets.horde_mat.clone()),
            Transform::from_translation(pos).with_scale(Vec3::splat(def.scale)),
            StageScoped,
        ))
        .id();

    if is_worm {
        commands
            .entity(head)
            .insert(CraterpillarHead { trail: std::collections::VecDeque::new() });
        // Body chunks trail behind, tapering toward the tail.
        for i in 0..WORM_SEGMENTS {
            let seg_scale = def.scale * (0.85 - 0.03 * i as f32).max(0.4);
            commands.spawn((
                CraterpillarSegment { head, idx: i, damage: contact_dmg * 0.7, scale: seg_scale },
                horde::body(assets.bead_meshes[i].clone(), assets.horde_mat.clone()),
                Transform::from_translation(pos).with_scale(Vec3::splat(seg_scale)),
                StageScoped,
            ));
        }
    }

    if is_anubot {
        commands.entity(head).insert(AnubotBeam::default());
        spawn_anubot_beam_vis(commands, meshes, assets, planet, head);
    }
    head
}

/// Bosses escalate as their HP drops: at 66% and 33% they ENRAGE (faster, hit harder, their
/// next slam and burst at once) and erupt a ring of adds around the player — the Craterpillar's
/// "burrow bloom" and Anubot's "sandstorm court". Reads as the fight changing shape.
#[allow(clippy::too_many_arguments)]
pub fn boss_phase_system(
    mut commands: Commands,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    run: Res<RunState>,
    q_player: Query<(Entity, &Player, &crate::run::PlayerState)>,
    mut q_boss: Query<(&mut Enemy, &mut Boss)>,
    q_live: Query<(), With<Enemy>>,
    q_horde: Query<&Enemy, (Without<Boss>, Without<crate::interact::Pot>)>,
    mut everybody: MessageWriter<Everybody>,
) {
    let snaps: Vec<crate::player::AstronautSnap> = q_player
        .iter()
        .filter(|(_, _, ps)| !ps.dead)
        .map(|(e, p, _)| crate::player::AstronautSnap { entity: e, dir: p.dir, pos: Vec3::ZERO })
        .collect();
    let mut rng = rand::thread_rng();
    let sc = Scaling::for_run(&run, scaling::living_party(q_player.iter().map(|(_, _, ps)| ps)));
    // the phase rings respect the live cap like every other spawn (L20)
    let mut room = sc.live_cap.saturating_sub(q_live.iter().count());

    for (mut enemy, mut boss) in &mut q_boss {
        if enemy.hp <= 0.0 || enemy.max_hp <= 0.0 {
            continue;
        }
        let frac = enemy.hp / enemy.max_hp;
        let want = if frac < 0.33 { 2 } else if frac < 0.66 { 1 } else { 0 };
        if want <= boss.phase {
            continue;
        }
        boss.phase = want;

        // enrage
        enemy.speed *= 1.28;
        enemy.damage *= 1.22;
        boss.attack_timer = boss.attack_timer.min(1.5);
        boss.burst_timer = boss.burst_timer.min(2.0);

        // announce + juice
        let name = boss.kind.def().name;
        let label = match want {
            1 => match boss.kind {
                BossKind::Craterpillar => "BURROW BLOOM",
                BossKind::Anubot => "SANDSTORM COURT",
                _ => "ENRAGED",
            },
            _ => match boss.kind {
                BossKind::Craterpillar => "HELMET CHOIR",
                BossKind::Anubot => "FINAL JUDGMENT",
                _ => "ENRAGED",
            },
        };
        // (what it says about it is `foley::hear_the_bosses`)
        everybody.write(Everybody::hears(format!("{name} — {label}!")).and_feels(SHAKE_ENEMY_SLAM_MAX));

        // encirclement burst: a ring of adds crests the horizon around the player
        let ring = (8 + want as usize * 3).min(room);
        room -= ring;
        // Encircle whoever this boss is closest to; if nobody is up, skip the ring but
        // keep the enrage above — phases must not depend on finding a player.
        let Some(victim) = crate::player::nearest_astronaut(enemy.dir, &snaps, planet.radius) else {
            continue;
        };
        let (t, b) = sphere::tangent_frame(victim.dir);
        // the ring is drawn from the world's table (its per-kind caps included), at least as
        // late in the stage as a mid-fight mix
        let table = crate::content::enemies::spawn_table(planet.kind);
        let mut by_kind = vec![0u32; EnemyKind::ALL.len()];
        for e in &q_horde {
            by_kind[e.kind.index()] += 1;
        }
        for i in 0..ring {
            let a = i as f32 / ring as f32 * std::f32::consts::TAU + rng.gen_range(-0.2..0.2);
            let heading = t * a.cos() + b * a.sin();
            let arc = rng.gen_range(SPAWN_ARC_MIN..SPAWN_ARC_MAX);
            let dir = sphere::offset_dir(victim.dir, heading, arc, planet.radius);
            let Some(row) = crate::content::enemies::pick_spawn(table, scaling::mix_secs(run.timer, run.stage).max(300.0), &by_kind, sc.party_spawn, &mut rng) else {
                continue;
            };
            by_kind[row.kind.index()] += 1;
            let elite = want == 2 && row.can_elite && rng.gen_bool(0.25);
            spawn_enemy_at(&mut commands, &assets, &planet, row.kind, dir, elite, &sc, &mut rng);
        }
    }
}

/// DEV (`--dev` only): press B during play to summon the current planet's stage boss
/// immediately (so the Craterpillar is testable without surviving 8+ minutes). Host/solo
/// only — a client summoning a boss would spawn one its host never simulates.
pub fn debug_spawn_boss(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut meshes: ResMut<Assets<Mesh>>,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    mut run: ResMut<RunState>,
    q_player: Query<&Player, With<crate::player::LocalPlayer>>,
    q_party: Query<&crate::run::PlayerState, With<Player>>,
    mut banners: MessageWriter<crate::messages::BannerMsg>,
) {
    if !keys.just_pressed(KeyCode::KeyB) {
        return;
    }
    let Ok(p) = q_player.single() else { return };
    let kind = match planet.kind {
        crate::content::planets::PlanetKind::Moon => BossKind::Craterpillar,
        _ => BossKind::Anubot,
    };
    let sc = Scaling::for_run(&run, scaling::living_party(q_party.iter()));
    spawn_boss(&mut commands, &mut meshes, &assets, &planet, p.dir, kind, &sc);
    run.boss_spawned = true;
    banners.write(crate::messages::BannerMsg(format!("[DEV] {} SUMMONED", kind.def().name)));
}

/// Boss specials: expanding slam telegraph + radial projectile bursts.
pub fn boss_attacks(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    // (bosses are immune to stuns; the filter keeps "stunned foes don't attack" universal)
    mut q: Query<(&Enemy, &mut Boss, &Transform), Without<Stunned>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (e, mut boss, tf) in &mut q {
        boss.attack_timer -= dt;
        boss.burst_timer -= dt;
        if boss.attack_timer <= 0.0 {
            boss.attack_timer = 6.5;
            commands.spawn(telegraph_bundle(&planet, Telegraph { timer: 1.4, max: 1.4, radius: 7.0, damage: e.damage * 1.6, dir: e.dir, ring: true }));
        }
        if boss.burst_timer <= 0.0 {
            boss.burst_timer = 9.0;
            let (t, b) = sphere::tangent_frame(e.dir);
            for i in 0..12 {
                let a = i as f32 / 12.0 * std::f32::consts::TAU;
                let h = t * a.cos() + b * a.sin();
                commands.spawn((
                    EnemyProjectile { dir: e.dir, heading: h, speed: 9.0, damage: e.damage * 0.8, life: 5.0, hover: 1.0 },
                    Mesh3d(assets.proj_mesh.clone()),
                    MeshMaterial3d(assets.proj_mat.clone()),
                    Transform::from_translation(tf.translation),
                    StageScoped,
                ));
            }
        }
    }
}
