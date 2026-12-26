//! Player weapons: firing, projectiles, beams, orbitals, chains, auras —
//! plus damage resolution for both sides.

use crate::config::*;
use crate::content::weapons::{Behavior, WeaponKind};
use crate::armory::{Arced, WeaponFired};
use crate::arsenal;
use crate::echo::{Due, Echo, Sheets, GHOST, NOVA};
use crate::enemies::{Boss, Buried, Enemy, SpatialHash};
use crate::fx::{self, Hitstop, Pcolor, ParticleAssets, Shake};
use crate::netenemy::{NetBoss, NetEnemy, FORESEEN_SECS};
use crate::interact::Pot;
use crate::messages::*;
use crate::met::Who;
use crate::planet::{CurrentPlanet, StageScoped};
use crate::player::Player;
use crate::run::{PlayerState, RunState};
use crate::sphere;
use crate::worlds::pebble::round;
use bevy::prelude::*;
use rand::Rng;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq)]
pub enum ProjKind {
    Straight,
    Seek,
    Boomerang { age: f32, out_time: f32 },
    Rocket { aoe: f32 },
}

#[derive(Component)]
pub struct Projectile {
    /// The astronaut that created this. Without it, two players with the same orbital
    /// weapon annihilate each other's drones in the reconciler, and a peer's beam emits
    /// from the host's shoulder.
    pub owner: Entity,
    /// The weapon that fired it — hit attribution (`HitBy`, the §11 duo combos).
    pub weapon: WeaponKind,
    pub dir: Vec3,     // unit direction from core
    pub heading: Vec3, // tangent unit
    pub speed: f32,
    pub damage: f32,
    pub pierce: i32,
    pub life: f32,
    pub size: f32,
    pub kind: ProjKind,
    pub hit_cd: HashMap<Entity, f32>,
    /// Skips off the ground left (Tome of Ricochet): when the shot comes down it takes one
    /// more leg instead of fizzling. Rolled when fired.
    pub bounces: u8,
    /// Seconds left of the skip's hop (0 = flying level).
    pub hop: f32,
}

impl Projectile {
    /// Does this shot skip? One roll per shot, at the owner's Ricochet chance.
    fn roll_bounce(stats: &crate::stats::Stats, rng: &mut impl Rng) -> u8 {
        u8::from(stats.ricochet > 0.0 && rng.gen_bool(stats.ricochet.clamp(0.0, 1.0) as f64))
    }
}

#[derive(Component)]
pub struct Drone {
    /// The astronaut that created this. Without it, two players with the same orbital
    /// weapon annihilate each other's drones in the reconciler, and a peer's beam emits
    /// from the host's shoulder.
    pub owner: Entity,
    pub weapon: WeaponKind,
    pub idx: usize,
    pub count: usize,
    pub damage: f32,
    pub radius: f32,
    pub deg_per_sec: f32,
    pub tick: f32,
    /// Body size (Tome of Orbit swells the drones along with their ring).
    pub scale: f32,
}

#[derive(Component)]
pub struct Beam {
    /// The astronaut that created this. Without it, two players with the same orbital
    /// weapon annihilate each other's drones in the reconciler, and a peer's beam emits
    /// from the host's shoulder.
    pub owner: Entity,
    /// The weapon that fired it — hit attribution (`HitBy`, the §11 duo combos).
    pub weapon: WeaponKind,
    pub heading: Vec3,
    pub range: f32,
    pub width: f32,
    pub damage: f32,
    pub ticks_left: u32,
    pub tick_cd: f32,
    /// Fired by Second Astronaut's ghost: it streams from where the ghost floats.
    pub ghost: bool,
    /// Seconds it has been burning.
    pub age: f32,
}

/// The foes a weapon can see: every enemy-side body above ground (pots included — they
/// piggyback on `Enemy`; the targeting skips them), but for those who watch television.
pub type Foes<'w, 's> = Query<'w, 's, (Entity, &'static Transform, &'static Enemy), (Without<Buried>, Without<crate::bosses::Watches>, Without<Player>)>;

/// What a man swings, and the cold that comes off him, reach from the middle of him to the middle of
/// somebody else. A boss's middle is two metres up and two behind his skin: whoever had only a wrench
/// would have had to stand inside him. So much nearer he is (nobody in the crowd is wide enough for it
/// to count).
fn girth(en: &Enemy) -> f32 {
    0.8 * (en.scale - 1.7).max(0.0)
}

/// Nearest live enemy to `pos` within `max_d` meters — pottery is scenery, not a target.
fn nearest_enemy(
    pos: Vec3,
    max_d: f32,
    enemies: &Foes,
    pots: &Query<(), With<Pot>>,
) -> Option<(Entity, Vec3)> {
    let mut best: Option<(Entity, Vec3, f32)> = None;
    for (e, tf, body) in enemies.iter() {
        if pots.get(e).is_ok() {
            continue;
        }
        // (to the skin of it, as every blow is measured: a boss's middle is three metres up, and
        // somebody who stood at his feet had everybody else for a nearer target)
        let d = (tf.translation.distance(pos) - body.scale * 0.5).max(0.0);
        if d < max_d && best.map(|(_, _, bd)| d < bd).unwrap_or(true) {
            best = Some((e, tf.translation, d));
        }
    }
    best.map(|(e, p, _)| (e, p))
}

pub fn roll_crit(crit_chance: f32, crit_damage: f32, rng: &mut impl Rng) -> (f32, bool) {
    let mut chance = crit_chance;
    let mut mult = 1.0;
    let mut crit = false;
    while chance > 0.0 {
        if rng.gen_bool((chance.min(1.0)) as f64) {
            mult *= crit_damage;
            crit = true;
        }
        chance -= 1.0;
    }
    (mult, crit)
}

/// One volley of one weapon: who fires it, from where, at what, and how hard.
pub struct Volley {
    pub owner: Entity,
    /// The owner's PlayerId (what a wire event names it by).
    pub pid: u8,
    pub kind: WeaponKind,
    pub dmg: f32,
    pub count: u32,
    pub size: f32,
    /// Where the shooter stands (melee reach and chain hops measure from here) and where
    /// its shots leave from (a little above that).
    pub center: Vec3,
    pub origin: Vec3,
    pub up: Vec3,
    pub aim: Vec3,
    /// Anti-Grav Boots, airborne: every directional weapon fires a full 360° ring.
    pub ring: bool,
    /// Second Astronaut's ghost fired this (its beams track the ghost, not the owner).
    pub ghost: bool,
    pub crit_ch: f32,
}

/// What one of `ps`'s weapons fires right now: damage per hit, bodies/projectiles, size.
/// The one formula `weapon_fire` and the always-on weapons (`arsenal::tether_update`) share.
pub fn weapon_numbers(ps: &PlayerState, stats: &crate::stats::Stats, wi: &crate::run::WeaponInstance) -> (f32, u32, f32) {
    let def = wi.kind.def();
    let (lvl_dmg, lvl_extra, lvl_size) = wi.kind.level_scaling(wi.level);
    // Tome of Ascension's later ranks: evolved weapons hit harder
    let evo = if wi.kind.is_evolution() { stats.evo_damage } else { 1.0 };
    let dmg = def.damage * lvl_dmg * ps.damage_mult() * evo;
    let count = (def.projectiles + lvl_extra + stats.projectiles.max(0) as u32).max(1);
    (dmg, count, lvl_size * stats.size)
}

/// Evenly spaced headings all the way round `up`, starting at `aim` (a 360° ring).
pub fn ring_headings(up: Vec3, aim: Vec3, n: u32) -> impl Iterator<Item = Vec3> {
    (0..n).map(move |i| Quat::from_axis_angle(up, i as f32 / n as f32 * std::f32::consts::TAU) * aim)
}

/// Fire one volley (every behavior except the always-on Orbit, Aura, Hug and Tether).
#[allow(clippy::too_many_arguments)]
fn fire_volley(
    v: &Volley,
    stats: &crate::stats::Stats,
    enemies: &Foes,
    pots: &Query<(), With<Pot>>,
    commands: &mut Commands,
    hits: &mut MessageWriter<HitMsg>,
    arced: &mut MessageWriter<Arced>,
    forces: &mut MessageWriter<crate::coop::FriendlyForce>,
    ax: &mut arsenal::ArsenalCx,
    rng: &mut impl Rng,
) {
    let def = v.kind.def();
    let (up, aim, origin, size, count, dmg) = (v.up, v.aim, v.origin, v.size, v.count, v.dmg);
    let start_dir = v.center.normalize_or_zero();
    match def.behavior {
        Behavior::MeleeArc { arc_deg, range } => {
            let arc_deg = if v.ring { 360.0 } else { arc_deg };
            let r = range * size;
            let cos_half = (arc_deg.to_radians() / 2.0).cos();
            for (e, tf, en) in enemies.iter() {
                let d = tf.translation - v.center;
                if d.length_squared() > (r + girth(en)).powi(2) {
                    continue;
                }
                let vt = (d - up * d.dot(up)).normalize_or_zero();
                if arc_deg >= 360.0 || vt.dot(aim) > cos_half {
                    let (cm, crit) = roll_crit(v.crit_ch, stats.crit_damage, rng);
                    let elite = if en.elite { stats.elite_damage } else { 1.0 };
                    hits.write(HitMsg {
                        source: Some(v.owner),
                        target: e,
                        amount: dmg * cm * elite,
                        crit,
                        knock: vt * 9.0 * stats.knockback,
                        by: HitBy::Weapon(v.kind),
                    });
                }
            }
            // §11 friendly physics: the swing boops a teammate caught in its arc (no damage)
            forces.write(crate::coop::FriendlyForce {
                from: v.owner,
                at: v.center,
                radius: r,
                cone: (arc_deg < 360.0).then_some((aim, cos_half)),
                kind: crate::coop::ForceKind::Shove(FRIENDLY_SWING_SHOVE * stats.knockback.clamp(0.5, 2.0), 0.0),
            });
            // (the swoosh over exactly the arc and reach that just hit is drawn by the arm that
            // swings it: `milo::animate`, off `WeaponFired`, and so is what it sounds like: `foley`.
            // What it hits is heard when it is hit, `audio::hear_the_blows`)
        }
        Behavior::Shot { speed, pierce, spread_deg } => {
            let headings: Vec<Vec3> = if v.ring {
                ring_headings(up, aim, count.max(ANTIGRAV_RING_SHOTS)).collect()
            } else {
                (0..count)
                    .map(|i| {
                        let ang = if count > 1 {
                            (i as f32 / (count - 1) as f32 - 0.5) * spread_deg.to_radians()
                        } else {
                            rng.gen_range(-0.04..0.04)
                        };
                        Quat::from_axis_angle(up, ang) * aim
                    })
                    .collect()
            };
            for h in headings {
                commands.spawn((
                    Projectile {
                        owner: v.owner,
                        weapon: v.kind,
                        dir: start_dir,
                        heading: h,
                        speed: speed * stats.proj_speed,
                        damage: dmg,
                        pierce: pierce as i32,
                        life: 2.2 * stats.duration,
                        size,
                        kind: ProjKind::Straight,
                        hit_cd: HashMap::new(),
                        bounces: Projectile::roll_bounce(stats, rng),
                        hop: 0.0,
                    },
                    Transform::from_translation(origin).with_scale(Vec3::splat(size)),
                    Visibility::default(),
                    StageScoped,
                ));
            }
        }
        Behavior::Seek { speed, pierce } => {
            let headings: Vec<Vec3> = if v.ring {
                ring_headings(up, aim, count.max(ANTIGRAV_RING_SHOTS)).collect()
            } else {
                (0..count)
                    .map(|i| Quat::from_axis_angle(up, i as f32 * 0.35 - (count as f32 - 1.0) * 0.175) * aim)
                    .collect()
            };
            for h in headings {
                commands.spawn((
                    Projectile {
                        owner: v.owner,
                        weapon: v.kind,
                        dir: start_dir,
                        heading: h,
                        speed: speed * stats.proj_speed,
                        damage: dmg,
                        pierce: pierce as i32,
                        life: 2.6 * stats.duration,
                        size,
                        kind: ProjKind::Seek,
                        hit_cd: HashMap::new(),
                        bounces: Projectile::roll_bounce(stats, rng),
                        hop: 0.0,
                    },
                    Transform::from_translation(origin).with_scale(Vec3::splat(size)),
                    Visibility::default(),
                    StageScoped,
                ));
            }
        }
        Behavior::Boomerang { speed, range } => {
            let headings: Vec<Vec3> = if v.ring {
                ring_headings(up, aim, count.max(ANTIGRAV_RING_SHOTS)).collect()
            } else {
                (0..count)
                    .map(|i| Quat::from_axis_angle(up, i as f32 * 0.5 - (count as f32 - 1.0) * 0.25) * aim)
                    .collect()
            };
            // Tome of Orbit: a return weapon flies bigger and faster; with the same out-time
            // that also carries it further before it turns for home.
            let size = size * stats.orbit;
            for h in headings {
                let out_time = range / speed;
                commands.spawn((
                    Projectile {
                        owner: v.owner,
                        weapon: v.kind,
                        dir: start_dir,
                        heading: h,
                        speed: speed * stats.proj_speed * stats.orbit,
                        damage: dmg,
                        pierce: 999,
                        life: out_time * 2.4 * stats.duration,
                        size,
                        kind: ProjKind::Boomerang { age: 0.0, out_time },
                        hit_cd: HashMap::new(),
                        bounces: 0, // it comes back; it never comes down
                        hop: 0.0,
                    },
                    Transform::from_translation(origin).with_scale(Vec3::splat(size)),
                    Visibility::default(),
                    StageScoped,
                ));
            }
        }
        Behavior::Beam { range, width } => {
            let headings: Vec<Vec3> =
                if v.ring { ring_headings(up, aim, count.max(ANTIGRAV_RING_BEAMS)).collect() } else { vec![aim] };
            for h in headings {
                commands.spawn((
                    Beam {
                        owner: v.owner,
                        weapon: v.kind,
                        heading: h,
                        range: range * size,
                        width: width * size,
                        damage: dmg,
                        ticks_left: (5.0 * stats.duration) as u32 + 1,
                        tick_cd: 0.0,
                        ghost: v.ghost,
                        age: 0.0,
                    },
                    StageScoped,
                ));
            }
        }
        Behavior::Chain { jumps, range, link_range } => {
            let mut chain: Vec<(Entity, Vec3)> = Vec::new();
            // (what you see of it goes from head to head)
            let mut path = vec![origin];
            let mut from = v.center;
            let mut max_d = range;
            for _ in 0..=(jumps + count - 1) {
                let mut best: Option<(Entity, Vec3, f32, f32)> = None;
                for (e, tf, _) in enemies.iter() {
                    if chain.iter().any(|(ce, _)| *ce == e) || pots.get(e).is_ok() {
                        continue;
                    }
                    let d = tf.translation.distance_squared(from);
                    if d < max_d * max_d && best.is_none_or(|b| d < b.2) {
                        best = Some((e, tf.translation, d, tf.scale.y));
                    }
                }
                let Some((e, pos, _, tall)) = best else { break };
                chain.push((e, pos));
                path.push(pos + pos.normalize_or(up) * tall * 0.45);
                from = pos;
                max_d = link_range;
            }
            for (e, pos) in &chain {
                let (cm, crit) = roll_crit(v.crit_ch, stats.crit_damage, rng);
                let elite = enemies.get(*e).map(|(_, _, en)| if en.elite { stats.elite_damage } else { 1.0 }).unwrap_or(1.0);
                hits.write(HitMsg { source: Some(v.owner), target: *e, amount: dmg * cm * elite, crit, knock: Vec3::ZERO, by: HitBy::Weapon(v.kind) });
                // §11: the arc jolts a teammate standing next to the foe it jumps to
                forces.write(crate::coop::FriendlyForce {
                    from: v.owner,
                    at: *pos,
                    radius: FRIENDLY_JOLT_RADIUS,
                    cone: None,
                    kind: crate::coop::ForceKind::Jolt,
                });
            }
            if !chain.is_empty() {
                arced.write(Arced { owner: v.owner, kind: v.kind, path, held: !v.ghost });
            }
        }
        Behavior::Rocket { speed, aoe } => {
            let headings: Vec<Vec3> = if v.ring {
                ring_headings(up, aim, count.max(ANTIGRAV_RING_SHOTS)).collect()
            } else {
                (0..count).map(|_| Quat::from_axis_angle(up, rng.gen_range(-0.6..0.6)) * aim).collect()
            };
            for h in headings {
                commands.spawn((
                    Projectile {
                        owner: v.owner,
                        weapon: v.kind,
                        dir: start_dir,
                        heading: h,
                        speed: speed * stats.proj_speed,
                        damage: dmg,
                        pierce: 0,
                        life: 4.0 * stats.duration,
                        size,
                        kind: ProjKind::Rocket { aoe: aoe * size },
                        hit_cd: HashMap::new(),
                        bounces: 0, // a rocket that comes down goes off
                        hop: 0.0,
                    },
                    Transform::from_translation(origin).with_scale(Vec3::splat(size)),
                    Visibility::default(),
                    StageScoped,
                ));
            }
        }
        // ---- the Tier-1 weapons' own behaviours (arsenal.rs) ----
        Behavior::Lob { range, flight, aoe, split } => {
            arsenal::fire_lob(v, range, flight, aoe, split, enemies, pots, commands, ax, rng);
        }
        Behavior::Disc { speed, bounces, link } => {
            arsenal::fire_disc(v, speed, bounces, link, stats, commands, ax);
        }
        Behavior::Cone { arc_deg, range } => {
            arsenal::fire_cone(v, arc_deg, range, stats, enemies, pots, commands, hits, ax, rng);
        }
        Behavior::Repulsor { radius } => {
            arsenal::fire_repulsor(v, radius, commands, ax);
        }
        Behavior::Toll { radius, wisps } => {
            arsenal::fire_toll(v, v.pid, radius, wisps, stats, enemies, pots, commands, hits, ax, rng);
        }
        Behavior::Orbit { .. } | Behavior::Aura { .. } | Behavior::Hug { .. } | Behavior::Tether { .. } => {}
    }
}

/// Where a volley from `center` aims: the nearest enemy in range, flattened onto the local
/// horizontal, else straight ahead.
fn aim_from(
    center: Vec3,
    up: Vec3,
    facing: Vec3,
    enemies: &Foes,
    pots: &Query<(), With<Pot>>,
) -> Vec3 {
    let aim = match nearest_enemy(center, 40.0, enemies, pots) {
        Some((_, tpos)) => {
            let v = tpos - center;
            (v - up * v.dot(up)).normalize_or_zero()
        }
        None => facing,
    };
    if aim == Vec3::ZERO { facing } else { aim }
}

/// Somebody whose weapons go off on this machine: an astronaut whose sheet it has, or a
/// teammate's echo.
struct Shooter<'a> {
    who: Entity,
    pid: u8,
    dir: Vec3,
    facing: Vec3,
    sheet: &'a mut PlayerState,
    procs: &'a mut crate::items::ItemProcs,
    wprocs: &'a mut arsenal::WeaponProcs,
    tf: &'a Transform,
    /// An echo's: it goes off when the host says he did.
    due: Option<&'a mut Due>,
}

/// Tick weapon cooldowns and fire.
///
/// Runs on every machine for every astronaut it has a sheet for — authoritative on the
/// host, the owner's cosmetic prediction on a client — so the §7 firing rules live here
/// too: The Overheat's jam, Anti-Grav Boots' airborne 360° ring, and Second Astronaut's
/// ghost volley. On a client it also fires for the echoes of his teammates (`echo.rs`).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn weapon_fire(
    mut commands: Commands,
    time: Res<Time>,
    particles: Option<Res<ParticleAssets>>,
    (mut telemetry, mut arsenal_tm): (ResMut<crate::items::ItemTelemetry>, ResMut<arsenal::ArsenalTelemetry>),
    mut recent_kills: ResMut<arsenal::RecentKills>,
    (mut q_player, mut q_echo): (
        Query<(
            Entity,
            &Player,
            &crate::player::PlayerId,
            &mut PlayerState,
            &mut crate::items::ItemProcs,
            &mut arsenal::WeaponProcs,
            &Transform,
        )>,
        Query<(Entity, &crate::player::PlayerId, &mut Echo, &Transform)>,
    ),
    enemies: Foes,
    q_pots: Query<(), With<Pot>>,
    (q_drones, q_discs): (Query<(Entity, &Drone)>, Query<&arsenal::Disc>),
    (mut hits, mut weapon_fx, mut forces, mut fired, mut arced): (
        MessageWriter<HitMsg>,
        MessageWriter<arsenal::WeaponFxMsg>,
        MessageWriter<crate::coop::FriendlyForce>,
        MessageWriter<WeaponFired>,
        MessageWriter<Arced>,
    ),
    role: Res<crate::net::NetRole>,
    // (a boss there is always somebody nearer than)
    (hash, planet, limelight): (Res<SpatialHash>, Res<CurrentPlanet>, Res<crate::bosses::Limelight>),
) {
    use crate::content::items::ItemKind;
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let mut rng = rand::thread_rng();
    let t_now = time.elapsed_secs();
    let simulating = role.simulates();
    let mut live_discs: HashMap<Entity, usize> = HashMap::new();
    for d in &q_discs {
        *live_discs.entry(d.owner).or_insert(0) += 1;
    }
    let mut ax = arsenal::ArsenalCx {
        hash: &hash,
        planet: &planet,
        kills: &mut recent_kills,
        fx: &mut weapon_fx,
        tm: &mut arsenal_tm,
        simulating,
        now: t_now,
        live_discs: &live_discs,
    };

    // Reconcile the drones with owned weapons — keyed by (owner, weapon).
    let mut want_drones: HashMap<(Entity, WeaponKind), (usize, f32, f32, f32, f32)> = HashMap::new();
    let mut player_pos: Vec<(Entity, Vec3)> = Vec::new();

    let men = q_player.iter_mut().map(|(who, p, pid, sheet, procs, wprocs, tf)| Shooter {
        who,
        pid: pid.0,
        dir: p.dir,
        facing: p.facing,
        sheet: sheet.into_inner(),
        procs: procs.into_inner(),
        wprocs: wprocs.into_inner(),
        tf,
        due: None,
    });
    let echoes = q_echo.iter_mut().map(|(who, pid, echo, tf)| {
        let Echo { dir, facing, sheet, procs, wprocs, due, .. } = echo.into_inner();
        Shooter { who, pid: pid.0, dir: *dir, facing: *facing, sheet, procs, wprocs, tf, due: Some(due) }
    });
    for Shooter { who: pe, pid, dir: up, facing, sheet: run, procs, wprocs, tf: ptf, mut due } in men.chain(echoes) {
    if run.dead {
        continue; // a downed astronaut stops firing
    }
    player_pos.push((pe, ptf.translation));
    let atk_speed = run.attack_speed();
    let stats = run.live_stats();
    let crit_ch = run.crit_chance(); // captured before the &mut weapons loop (Reticle pulse)
    let aura_sc = run.aura_scale(); // Aurora's fields swell at speed
    let overheat = run.has_item(ItemKind::TheOverheat);
    let ring = run.airborne && run.has_item(ItemKind::AntiGravBoots);
    procs.jam = (procs.jam - dt).max(0.0);
    let jammed = procs.jam > 0.0;
    let origin = ptf.translation + up * 0.4;
    let numbers: Vec<(f32, u32, f32)> = run.weapons.iter().map(|wi| weapon_numbers(run, &stats, wi)).collect();

    for (slot, (wi, &(dmg, count, size))) in run.weapons.iter_mut().zip(&numbers).enumerate() {
        let def = wi.kind.def();

        match def.behavior {
            Behavior::Orbit { radius, deg_per_sec } => {
                // Tome of Orbit: a wider ring of bigger bodies, swung faster
                let orbit = stats.orbit;
                want_drones.insert((pe, wi.kind), (count as usize, dmg, radius * size * orbit, deg_per_sec * orbit, orbit));
                continue;
            }
            // the yo-yos are always out (`arsenal::tether_update` swings them)
            Behavior::Tether { .. } => continue,
            Behavior::Aura { radius, slow } => {
                // (the slow on foes rides on the hit: `apply_hits` reads it off `HitMsg::weapon`)
                let radius = radius * aura_sc;
                if jammed {
                    continue; // The Overheat: a jammed suit's fields stop pulsing too
                }
                wi.cd -= dt * atk_speed;
                if wi.cd <= 0.0 {
                    wi.cd = def.cooldown;
                    let r = radius * size;
                    // §11: a cryo field chills a teammate standing in it too
                    if slow > 0.0 {
                        forces.write(crate::coop::FriendlyForce {
                            from: pe,
                            at: ptf.translation,
                            radius: r,
                            cone: None,
                            kind: crate::coop::ForceKind::Chill(def.cooldown / atk_speed.max(0.1) + FRIENDLY_CHILL_SECS),
                        });
                    }
                    for (e, tf, en) in enemies.iter() {
                        if tf.translation.distance_squared(ptf.translation) < (r + girth(en)).powi(2) {
                            let (cm, crit) = roll_crit(crit_ch, stats.crit_damage, &mut rng);
                            let elite = if en.elite { stats.elite_damage } else { 1.0 };
                            hits.write(HitMsg {
                                source: Some(pe),
                                target: e,
                                amount: dmg * cm * elite,
                                crit,
                                knock: Vec3::ZERO,
                                by: HitBy::Weapon(wi.kind),
                            });
                        }
                    }
                }
                continue;
            }
            Behavior::Hug { radius, nova } => {
                if jammed {
                    continue;
                }
                wi.cd -= dt * atk_speed;
                if wi.cd <= 0.0 {
                    wi.cd = def.cooldown;
                    let r = radius * aura_sc * size;
                    arsenal::hug_pulse(
                        pe, wi.kind, ptf.translation, r, dmg, crit_ch, &stats, &enemies, &q_pots, &hash,
                        &mut hits, &mut arced, ax.tm, &mut rng,
                    );
                }
                // FULL DISCHARGE: the field stores charge and lets it all go at once
                if nova > 0.0 {
                    wprocs.discharge += dt * atk_speed;
                    if due.as_mut().map_or(wprocs.discharge >= FULL_DISCHARGE_SECS, |d| d.take(NOVA)) {
                        wprocs.discharge = 0.0;
                        wprocs.went_off(NOVA);
                        arsenal::discharge_nova(
                            pe, wi.kind, ptf.translation, nova * size, dmg, crit_ch, &stats, &enemies, &q_pots, &planet,
                            &mut commands, &mut hits, ax.tm, &mut rng,
                        );
                    }
                }
                continue;
            }
            _ => {}
        }

        if jammed {
            continue;
        }
        if let Some(due) = &mut due {
            // (his arm winds up for it by the clock: `milo::animate`)
            wi.cd = (wi.cd - dt * atk_speed).max(0.0);
            if !due.take(slot) {
                continue;
            }
        } else {
            // Sonic Whoopee is the panic button: mobbed, it recharges several times faster
            let panic = matches!(def.behavior, Behavior::Cone { .. } | Behavior::Repulsor { .. })
                && hash
                    .near(ptf.translation, WHOOPEE_PANIC_RADIUS)
                    .filter(|(e, p)| {
                        p.distance_squared(ptf.translation) < WHOOPEE_PANIC_RADIUS * WHOOPEE_PANIC_RADIUS
                            && enemies.get(*e).is_ok_and(|(_, _, en)| en.speed > 0.0)
                    })
                    .count()
                    >= WHOOPEE_PANIC_CROWD;
            if panic {
                ax.tm.panic_secs += dt;
            }
            wi.cd -= dt * atk_speed * if panic { WHOOPEE_PANIC_RATE } else { 1.0 };
            if wi.cd > 0.0 {
                continue;
            }
            // A swing waits for somebody to hit. On a beat of its own the blow came up to a second
            // after the contact it was for: whoever ran past was bitten and did not get to answer.
            if let Behavior::MeleeArc { range, .. } = def.behavior {
                let r = range * size;
                if !enemies.iter().any(|(_, tf, en)| tf.translation.distance_squared(ptf.translation) < (r + girth(en)).powi(2)) {
                    wi.cd = 0.0;
                    continue;
                }
            }
        }
        wi.cd = def.cooldown;
        wprocs.went_off(slot);

        let aim = limelight.aim(ptf.translation).unwrap_or_else(|| aim_from(ptf.translation, up, facing, &enemies, &q_pots));
        let v = Volley {
            owner: pe,
            pid,
            kind: wi.kind,
            dmg,
            count,
            size,
            center: ptf.translation,
            origin,
            up,
            aim,
            ring,
            ghost: false,
            crit_ch,
        };
        fire_volley(&v, &stats, &enemies, &q_pots, &mut commands, &mut hits, &mut arced, &mut forces, &mut ax, &mut rng);
        let reach = if let Behavior::MeleeArc { range, .. } = def.behavior { range * size } else { 0.0 };
        fired.write(WeaponFired { owner: pe, kind: wi.kind, aim, reach, ring });
        if ring {
            telemetry.ring_volleys += 1;
        }
        // The Overheat: every Nth volley jams every gun for a beat. The HOST counts; a
        // client's cosmetic copy takes the jam from the host (`net::adopt_my_item_vis`),
        // or its own count would jam its guns at moments the real ones keep firing.
        procs.volleys += 1;
        if overheat && simulating && procs.volleys % OVERHEAT_JAM_EVERY == 0 {
            procs.jam = OVERHEAT_JAM_SECS;
            telemetry.jams += 1;
            if let Some(pa) = &particles {
                fx::burst(&mut commands, pa, origin, up, Pcolor::White, 10, 3.5);
            }
            break;
        }
    }

    // Second Astronaut: the ghost co-pilot fires its mirrored weapon on its own cadence,
    // from where it floats, at a share of the weapon's damage. It mirrors one of OUR guns
    // (and fires at our Overheat-boosted speed), so an Overheat jam — including one this
    // very frame — silences it too.
    let ghost_power = run.item_power(ItemKind::SecondAstronaut);
    let mirrored = run.ghost_weapon.and_then(|g| run.weapons.iter().find(|w| w.kind == g).cloned());
    if let (true, Some(wi), false) = (ghost_power > 0.0, mirrored, procs.jam > 0.0) {
        procs.ghost_cd -= dt * atk_speed;
        if due.as_mut().map_or(procs.ghost_cd <= 0.0, |d| d.take(GHOST)) {
            procs.ghost_cd = wi.kind.def().cooldown;
            wprocs.went_off(GHOST);
            let (dmg, count, size) = weapon_numbers(run, &stats, &wi);
            let gpos = crate::items::ghost_anchor(ptf, t_now);
            let gup = gpos.normalize_or_zero();
            let v = Volley {
                owner: pe,
                pid,
                kind: wi.kind,
                dmg: dmg * GHOST_MIRROR * ghost_power,
                count,
                size,
                center: gpos,
                origin: gpos,
                up: gup,
                aim: limelight.aim(gpos).unwrap_or_else(|| aim_from(gpos, gup, facing, &enemies, &q_pots)),
                ring: false,
                ghost: true,
                crit_ch,
            };
            fire_volley(&v, &stats, &enemies, &q_pots, &mut commands, &mut hits, &mut arced, &mut forces, &mut ax, &mut rng);
            telemetry.ghost_volleys += 1;
        }
    }
    }

    // ------ drone reconciliation
    let mut have: HashMap<(Entity, WeaponKind), usize> = HashMap::new();
    for (e, d) in q_drones.iter() {
        let alive = want_drones.get(&(d.owner, d.weapon));
        match alive {
            Some((want_count, dmg, radius, dps, scale)) => {
                have.entry((d.owner, d.weapon)).and_modify(|c| *c += 1).or_insert(1);
                if d.idx >= *want_count {
                    commands.entity(e).despawn();
                } else {
                    // keep tuning current
                    commands.entity(e).insert(Drone {
                        owner: d.owner,
                        weapon: d.weapon,
                        idx: d.idx,
                        count: *want_count,
                        damage: *dmg,
                        radius: *radius,
                        deg_per_sec: *dps,
                        tick: d.tick,
                        scale: *scale,
                    });
                }
            }
            None => {
                commands.entity(e).despawn();
            }
        }
    }
    for ((owner, kind), (count, dmg, radius, dps, scale)) in &want_drones {
        let existing = have.get(&(*owner, *kind)).copied().unwrap_or(0);
        let home = player_pos.iter().find(|(e, _)| e == owner).map(|(_, p)| *p).unwrap_or(Vec3::ZERO);
        for idx in existing..*count {
            commands.spawn((
                Drone {
                    owner: *owner,
                    weapon: *kind,
                    idx,
                    count: *count,
                    damage: *dmg,
                    radius: *radius,
                    deg_per_sec: *dps,
                    tick: 0.0,
                    scale: *scale,
                },
                Transform::from_translation(home),
                Visibility::default(),
                StageScoped,
            ));
        }
    }
}

/// Move player projectiles, collide with the swarm via the spatial hash.
pub fn projectile_move(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    hash: Res<SpatialHash>,
    (sheets, bodies): (Sheets, Query<&Transform, (Or<(With<Player>, With<Echo>)>, Without<Projectile>)>),
    enemies: Query<&Enemy>,
    q_pots: Query<(), With<Pot>>,
    mut q: Query<(Entity, &mut Projectile, &mut Transform), Without<Player>>,
    mut hits: MessageWriter<HitMsg>,
    mut forces: MessageWriter<crate::coop::FriendlyForce>,
    // §9 Magnetar elites (P10): a client's proxies carry their affixes too, so its own
    // shots bend exactly as the host's copy of them does
    (q_magnetars, mut affix_tm): (Query<(&Transform, &crate::affixes::Affixes), (With<Enemy>, Without<Projectile>)>, ResMut<crate::affixes::AffixTelemetry>),
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let mut rng = rand::thread_rng();
    let magnetars: Vec<Vec3> = q_magnetars
        .iter()
        .filter(|(_, a)| a.0.has(crate::content::enemies::Affix::Magnetar))
        .map(|(t, _)| t.translation)
        .collect();

    for (pe, mut p, mut tf) in &mut q {
        let (Some((_, run)), Ok(ptf)) = (sheets.get(p.owner), bodies.get(p.owner)) else {
            commands.entity(pe).despawn();
            continue;
        };
        p.life -= dt;

        // steering per kind
        match p.kind {
            ProjKind::Seek | ProjKind::Rocket { .. } => {
                // home to nearest via hash (radius 14); pottery is not a target
                let mut best: Option<(Vec3, f32)> = None;
                for (he, pos) in hash.near(tf.translation, 14.0) {
                    if q_pots.get(he).is_ok() {
                        continue;
                    }
                    let d = pos.distance_squared(tf.translation);
                    if best.map(|(_, bd)| d < bd).unwrap_or(true) {
                        best = Some((pos, d));
                    }
                }
                if let Some((tpos, _)) = best {
                    let v = tpos - tf.translation;
                    let vt = (v - p.dir * v.dot(p.dir)).normalize_or_zero();
                    if vt != Vec3::ZERO {
                        let turn = if matches!(p.kind, ProjKind::Rocket { .. }) { 6.0 } else { 10.0 };
                        p.heading = (p.heading + vt * turn * dt).normalize();
                    }
                }
            }
            ProjKind::Boomerang { ref mut age, out_time } => {
                *age += dt;
                if *age > out_time {
                    let v = ptf.translation - tf.translation;
                    let vt = (v - p.dir * v.dot(p.dir)).normalize_or_zero();
                    if vt != Vec3::ZERO {
                        p.heading = (p.heading + vt * 8.0 * dt).normalize();
                    }
                    if v.length() < 1.2 {
                        commands.entity(pe).despawn();
                        continue;
                    }
                }
            }
            ProjKind::Straight => {}
        }
        // Magnetar: shots passing near one curve into it (seekers home through)
        if !magnetars.is_empty() {
            let seeker = matches!(p.kind, ProjKind::Seek | ProjKind::Rocket { .. });
            let up = p.dir;
            if crate::affixes::magnetar_bend(&mut p.heading, tf.translation, up, &magnetars, seeker, dt) {
                affix_tm.bends += 1;
            }
        }

        if p.life <= 0.0 && p.bounces > 0 {
            // Tome of Ricochet: the shot comes down and skips off the ground once — a fresh
            // leg, turned toward the nearest foe it can find (pottery is not a target).
            p.bounces -= 1;
            p.life = RICOCHET_LIFE * run.stats.duration;
            p.hop = RICOCHET_HOP_SECS;
            p.hit_cd.clear();
            p.pierce = p.pierce.max(0);
            let here = tf.translation;
            let target = hash
                .near(here, RICOCHET_SEEK)
                .filter(|(he, _)| q_pots.get(*he).is_err() && enemies.get(*he).is_ok_and(|en| en.speed > 0.0))
                .min_by(|a, b| a.1.distance_squared(here).total_cmp(&b.1.distance_squared(here)));
            if let Some((_, tpos)) = target {
                let v = tpos - here;
                let vt = (v - p.dir * v.dot(p.dir)).normalize_or_zero();
                if vt != Vec3::ZERO {
                    p.heading = vt;
                }
            }
            let (at, up, along) = (planet.surface_point(p.dir), p.dir, p.heading * 3.0);
            fx::draw(&mut commands, move |b| b.dust(at, up, along, 4, 2.4, 0.2));
        }
        if p.life <= 0.0 {
            if let ProjKind::Rocket { aoe } = p.kind {
                explode(&mut commands, &hash, &enemies, run, (p.owner, p.weapon), tf.translation, aoe, p.damage, &mut hits, &mut forces, p.dir, &mut rng);
            }
            commands.entity(pe).despawn();
            continue;
        }

        // advance along sphere
        let r = planet.surface(p.dir) + 0.9;
        let vel = p.heading * p.speed;
        let (nd, nv) = sphere::advance(p.dir, vel, r, dt);
        p.dir = nd;
        p.heading = nv.normalize_or_zero();
        // a skip arcs up off the ground and back down onto its new line
        p.hop = (p.hop - dt).max(0.0);
        let hop = if p.hop > 0.0 {
            RICOCHET_HOP * (std::f32::consts::PI * (1.0 - p.hop / RICOCHET_HOP_SECS)).sin()
        } else {
            0.0
        };
        tf.translation = planet.surface_point(p.dir) + p.dir * (0.9 + hop);
        tf.rotation = sphere::frame_quat(p.dir, p.heading);

        // decay per-target re-hit cooldowns
        p.hit_cd.retain(|_, t| {
            *t -= dt;
            *t > 0.0
        });

        // collisions
        let hit_r = 0.45 * p.size + 0.55;
        let mut exploded = false;
        let candidates: Vec<(Entity, Vec3)> = hash.near(tf.translation, hit_r + 1.2).collect();
        for (te, tpos) in candidates {
            if p.hit_cd.contains_key(&te) {
                continue;
            }
            let Ok(en) = enemies.get(te) else { continue };
            let reach = hit_r + en.scale * 0.5;
            if tpos.distance_squared(tf.translation) < reach * reach {
                if let ProjKind::Rocket { aoe } = p.kind {
                    explode(&mut commands, &hash, &enemies, run, (p.owner, p.weapon), tf.translation, aoe, p.damage, &mut hits, &mut forces, p.dir, &mut rng);
                    exploded = true;
                    break;
                }
                let (cm, crit) = roll_crit(run.crit_chance(), run.crit_damage(), &mut rng);
                let elite = if en.elite { run.stats.elite_damage } else { 1.0 };
                hits.write(HitMsg {
                    source: Some(p.owner),
                    target: te,
                    amount: p.damage * cm * elite,
                    crit,
                    knock: p.heading * 4.0 * run.stats.knockback,
                    by: HitBy::Weapon(p.weapon),
                });
                p.hit_cd.insert(te, 0.5);
                p.pierce -= 1;
                if p.pierce < 0 {
                    commands.entity(pe).despawn();
                    break;
                }
            }
        }
        if exploded {
            commands.entity(pe).despawn();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn explode(
    commands: &mut Commands,
    hash: &SpatialHash,
    enemies: &Query<&Enemy>,
    run: &PlayerState,
    // the astronaut whose rocket this was, and the weapon — so AoE damage credits the
    // right player and family
    (owner, weapon): (Entity, WeaponKind),
    pos: Vec3,
    aoe: f32,
    damage: f32,
    hits: &mut MessageWriter<HitMsg>,
    forces: &mut MessageWriter<crate::coop::FriendlyForce>,
    up: Vec3,
    rng: &mut impl Rng,
) {
    for (te, tpos) in hash.near(pos, aoe + 1.0) {
        let Ok(en) = enemies.get(te) else { continue };
        if tpos.distance_squared(pos) < (aoe + en.scale * 0.5) * (aoe + en.scale * 0.5) {
            let (cm, crit) = roll_crit(run.crit_chance(), run.crit_damage(), rng);
            let elite = if en.elite { run.stats.elite_damage } else { 1.0 };
            let kdir = (tpos - pos).normalize_or_zero();
            hits.write(HitMsg { source: Some(owner), target: te, amount: damage * cm * elite, crit, knock: kdir * 7.0, by: HitBy::Weapon(weapon) });
        }
    }
    // §11 friendly physics: the blast throws a teammate too — never hurts them
    forces.write(crate::coop::FriendlyForce {
        from: owner,
        at: pos,
        radius: aoe,
        cone: None,
        kind: crate::coop::ForceKind::Shove(FRIENDLY_BLAST_SHOVE, FRIENDLY_POP),
    });
    // (a shot flies 0.9 m up; the blast it makes is on the ground, over the ground it hurts)
    let (ground, heat) = (pos - up * 0.8, crate::bits::lin(weapon.def().color));
    fx::draw(commands, move |b| b.boom(ground, up, aoe, heat));
    commands.write_message(SfxAt::of(owner, Sfx::Boom, ground));
}

/// Drones orbit and bonk what they touch.
pub fn drone_update(
    time: Res<Time>,
    hash: Res<SpatialHash>,
    (sheets, bodies): (Sheets, Query<&Transform, (Or<(With<Player>, With<Echo>)>, Without<Drone>)>),
    enemies: Query<&Enemy>,
    mut q: Query<(&mut Drone, &mut Transform), Without<Player>>,
    mut hits: MessageWriter<HitMsg>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let mut rng = rand::thread_rng();
    let t = time.elapsed_secs();

    for (mut d, mut tf) in &mut q {
        let (Some((up, run)), Ok(ptf)) = (sheets.get(d.owner), bodies.get(d.owner)) else { continue };
        d.tick = (d.tick - dt).max(0.0);
        let base = t * d.deg_per_sec.to_radians() + d.idx as f32 / d.count.max(1) as f32 * std::f32::consts::TAU;
        let (tan, bit) = sphere::tangent_frame(up);
        let offset = (tan * base.cos() + bit * base.sin()) * d.radius;
        tf.translation = ptf.translation + offset + up * 0.6;
        // it looks where it is going
        tf.rotation = sphere::frame_quat(up, bit * base.cos() - tan * base.sin());
        tf.scale = Vec3::splat(d.scale);

        if d.tick <= 0.0 {
            let mut hit_any = false;
            for (te, tpos) in hash.near(tf.translation, 0.8 * d.scale + 0.8) {
                let Ok(en) = enemies.get(te) else { continue };
                let reach = 0.8 * d.scale + en.scale * 0.5;
                if tpos.distance_squared(tf.translation) < reach * reach {
                    let (cm, crit) = roll_crit(run.crit_chance(), run.crit_damage(), &mut rng);
                    let elite = if en.elite { run.stats.elite_damage } else { 1.0 };
                    hits.write(HitMsg {
                        source: Some(d.owner),
                        target: te,
                        amount: d.damage * cm * elite,
                        crit,
                        knock: offset.normalize_or_zero() * 5.0,
                        by: HitBy::Weapon(d.weapon),
                    });
                    hit_any = true;
                }
            }
            if hit_any {
                d.tick = 0.3;
            }
        }
    }
}

/// Beams tick damage along a corridor (`shots::beams` draws them).
pub fn beam_update(
    mut commands: Commands,
    time: Res<Time>,
    (sheets, bodies): (Sheets, Query<&Transform, Or<(With<Player>, With<Echo>)>>),
    enemies: Query<(Entity, &Transform, &Enemy), (Without<Buried>, Without<crate::bosses::Watches>, Without<Beam>, Without<Player>)>,
    planet: Res<CurrentPlanet>,
    mut q: Query<(Entity, &mut Beam)>,
    mut hits: MessageWriter<HitMsg>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let mut rng = rand::thread_rng();

    for (e, mut beam) in &mut q {
        let (Some((up, run)), Ok(ptf)) = (sheets.get(beam.owner), bodies.get(beam.owner)) else {
            commands.entity(e).despawn();
            continue;
        };
        beam.tick_cd -= dt;
        beam.age += dt;
        let origin = if beam.ghost {
            crate::items::ghost_anchor(ptf, time.elapsed_secs())
        } else {
            ptf.translation + up * 0.6
        };

        if beam.tick_cd <= 0.0 {
            beam.tick_cd = 0.12;
            if beam.ticks_left == 0 {
                commands.entity(e).despawn();
                continue;
            }
            beam.ticks_left -= 1;
            // (on a marble light goes right round: `pebble::round`)
            let ring = round::ring(planet.kind, beam.weapon, planet.radius);
            for (te, ttf, en) in enemies.iter() {
                let v = ttf.translation - origin;
                let (along, perp) = if ring.is_some() {
                    round::along(up, beam.heading, ttf.translation.normalize_or(up), planet.radius)
                } else {
                    let along = v.dot(beam.heading);
                    (along, (v - beam.heading * along - up * v.dot(up)).length())
                };
                if along < 0.0 || along > ring.unwrap_or(beam.range) {
                    continue;
                }
                if perp < beam.width + en.scale * 0.5 {
                    let (cm, crit) = roll_crit(run.crit_chance(), run.crit_damage(), &mut rng);
                    let elite = if en.elite { run.stats.elite_damage } else { 1.0 };
                    hits.write(HitMsg { source: Some(beam.owner), target: te, amount: beam.damage * cm * elite * round::worth(along, beam.range), crit, knock: Vec3::ZERO, by: HitBy::Weapon(beam.weapon) });
                }
            }
        }
    }
}

/// Resolve HitMsg against enemies / bosses / pots: damage, flash, knockback,
/// lifesteal, slows, deaths — and what a hit's weapon does beyond damage: a bell mark's
/// extra crit (anyone's hit), a Whoopee's stun, a cryo vent's own slow. A killing blow by
/// THIS machine's astronaut asks for the §13 hitstop (sparse; solo only — `fx::Hitstop`).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn apply_hits(
    mut commands: Commands,
    mut reader: MessageReader<HitMsg>,
    mut run: ResMut<RunState>,
    mut q_ps: Query<(&mut PlayerState, &crate::player::PlayerId)>,
    q_local: Query<(), With<crate::player::LocalPlayer>>,
    (mut everybody, mut hitstop, time, role): (MessageWriter<Everybody>, ResMut<Hitstop>, Res<Time>, Res<crate::net::NetRole>),
    (mut ledger, mut duos): (ResMut<crate::duos::DuoLedger>, MessageWriter<crate::duos::DuoMsg>),
    mut enemies: Query<
        (
            &mut Enemy,
            &Transform,
            // (what gets through to one of the big ones, and what is strung on it: `bosses`)
            (Option<&Boss>, Option<&mut crate::bosses::Guard>, Option<&crate::bosses::Part>),
            Option<&crate::enemies::MinibossSlot>,
            // (a drone's, and the tin and the key of one of Pebble's mice)
            (Option<&mut crate::bestiary::AegisShield>, Option<(&mut crate::worlds::pebble::windup::Key, &crate::bestiary::EnemyVis)>),
            Option<&crate::bestiary::Mimic>,
            Has<arsenal::BellMark>,
            // §9 Glitched affixes (P10): Nightborne, the Warden's shield, Contagious buds
            (Option<&crate::affixes::Affixes>, Option<&mut crate::affixes::AffixCore>, Option<&mut crate::affixes::WardenShield>),
            // what leaves the planet when it dies (`orbit`): its body, and its name on the wire
            (Option<&Mesh3d>, Option<&MeshMaterial3d<crate::horde::HordeMat>>, Option<&bevy::mesh::MeshTag>, Option<&crate::netenemy::NetId>),
        ),
        Without<Pot>,
    >,
    mut pots: Query<(&mut Pot, &Transform)>,
    mut kills: MessageWriter<KillMsg>,
    mut numbers: MessageWriter<NumberMsg>,
    // (§9) where a hit's shooter stands — the Aegis Drone's shield reads the line of it —
    // and a dead Mimic's swallowed gold, back to whoever paid it; (§6) the arsenal's tallies
    (shooters, mut refunds, mut telemetry, mut tm): (
        Query<&Player>,
        MessageWriter<crate::bestiary::RefundMsg>,
        ResMut<crate::bestiary::BestiaryTelemetry>,
        ResMut<arsenal::ArsenalTelemetry>,
    ),
    (mut splits, mut affix_fx, mut affix_tm): (
        MessageWriter<crate::affixes::AffixSplitMsg>,
        MessageWriter<crate::affixes::AffixFxMsg>,
        ResMut<crate::affixes::AffixTelemetry>,
    ),
    (mut gone, mut bits, planet): (MessageWriter<crate::orbit::Gone>, Option<ResMut<crate::bits::Bits>>, Option<Res<CurrentPlanet>>),
) {
    let mut rng = rand::thread_rng();
    let now = time.elapsed_secs();
    let sun = crate::daynight::Sun::of(&run);
    let mut stars = 0;
    let mut strung = crate::bosses::Strung::default();
    // the §11 duo combos need a teammate: solo keeps no marks
    let squad = q_ps.iter().count() > 1;
    ledger.prune(now);

    for msg in reader.read() {
        let shooter = msg.source.and_then(|s| q_ps.get(s).ok()).map(|(_, pid)| pid.0);
        // what it sounds like, from where it landed (and a friend's is a friend's). What comes to
        // nothing is heard off the word that hangs there: `foley::hear_the_misses`
        let heard = |sfx: Sfx, at: Vec3| SfxAt { by: msg.source, ..SfxAt::new(sfx, at) };
        // Pots first: they piggyback on the enemy hash but die as pots.
        if let Ok((mut pot, tf)) = pots.get_mut(msg.target) {
            if pot.broken {
                continue;
            }
            pot.broken = true;
            kills.write(KillMsg {
                pos: tf.translation,
                dir: tf.translation.normalize_or_zero(),
                kind: None,
                boss: None,
                elite: false,
                xp: 0.0,
                is_boss: false,
                is_miniboss: false,
                is_pot: true,
                affixes: Default::default(),
                by: msg.source,
            });
            commands.write_message(heard(Sfx::Pot, tf.translation));
            commands.entity(msg.target).despawn();
            continue;
        }
        // a blow at a bead is a blow at whoever it is strung on
        let mut on_the_string = None;
        if let Ok((mut e, tf, (_, _, Some(part)), ..)) = enemies.get_mut(msg.target) {
            if let Some(boss) = part.answers_for() {
                e.flash = 1.0;
                on_the_string = Some((boss, tf.translation, e.scale));
            }
        }
        let (bead, hit) = (msg.target, HitMsg { target: on_the_string.map_or(msg.target, |(boss, ..)| boss), ..*msg });
        let msg = &hit;
        if let Ok((mut e, tf, (boss, guard, _), slot, (shield, key), mimic, marked, (affixes, mut core, mut warden), (mesh, mat, tag, net))) = enemies.get_mut(msg.target) {
            if e.hp <= 0.0 {
                continue;
            }
            let (at, wide) = on_the_string.map_or((tf.translation, e.scale), |(_, at, wide)| (at, wide));
            let set = affixes.map(|a| a.0).unwrap_or_default();
            // Cosmonaut's Bell: a tolled foe takes crits more easily — from anyone's hit
            let (mut amount, mut crit) = (msg.amount, msg.crit);
            if marked && !crit && rng.gen_bool(BELL_MARK_CRIT as f64) {
                let crit_dmg = msg.source.and_then(|s| q_ps.get(s).ok()).map(|(ps, _)| ps.crit_damage()).unwrap_or(2.0);
                amount *= crit_dmg;
                crit = true;
                tm.mark_crits += 1;
            }
            // §11 duo combos (crowd and elites; a boss holds its own ground): a teammate's
            // setup mark on this foe, finished by this hit's family, pays off
            let combo = match (squad, shooter, boss) {
                (true, Some(pid), None) => ledger.hit(msg.target, pid, msg.by, now),
                _ => None,
            };
            amount *= combo.map_or(1.0, |(feat, _)| feat.finisher_mult());
            // The Aegis Drone's shield: a hit along its facing cone lands a sliver and does
            // not stagger it (§9 — flank it). A shape-coded BLOCK read-out, throttled per drone.
            let mut blocked = false;
            if let Some(mut sh) = shield {
                let shooter_dir = msg.source.and_then(|s| shooters.get(s).ok()).map(|p| p.dir);
                if crate::bestiary::shield_blocks(e.dir, sh.facing, msg.knock, shooter_dir) {
                    blocked = true;
                    amount *= AEGIS_BLOCK_FRACTION;
                    telemetry.aegis_blocks += 1;
                    if sh.block_fx <= 0.0 {
                        sh.block_fx = AEGIS_BLOCK_FX_SECS;
                        numbers.write(NumberMsg { pos: tf.translation, amount: 0.0, kind: NumKind::Block });
                    }
                } else {
                    telemetry.aegis_open_hits += 1;
                }
            }
            if let Some((mut key, vis)) = key {
                let from = msg.source.and_then(|s| shooters.get(s).ok()).map(|p| p.dir);
                (amount, blocked) = crate::worlds::pebble::windup::struck(&mut key, e.dir, vis, msg, from, amount);
                if blocked && vis.state == crate::worlds::pebble::windup::RUNS && key.speaks(now) {
                    numbers.write(NumberMsg { pos: tf.translation, amount: 0.0, kind: NumKind::Block });
                }
            }
            // §9 Glitched affixes (P10): a Nightborne elite in the day takes nothing at all
            // (no stagger, no stun, no lifesteal off it); a Warden's shield soaks what comes
            // at its face until it breaks — flank the curve.
            if !set.is_empty() {
                let shooter_dir = msg.source.and_then(|s| shooters.get(s).ok()).map(|p| p.dir);
                match crate::affixes::guard_hit(set, e.dir, sun.is_night(e.dir), warden.as_deref_mut(), msg.knock, shooter_dir, &mut amount) {
                    crate::affixes::Guard::Immune => {
                        affix_tm.immune += 1;
                        if core.as_deref_mut().is_some_and(|c| c.readout_ready()) {
                            numbers.write(NumberMsg { pos: tf.translation, amount: 0.0, kind: NumKind::Immune });
                        }
                        continue;
                    }
                    crate::affixes::Guard::Shield { broke, .. } => {
                        affix_tm.warden_blocks += 1;
                        if broke {
                            affix_tm.warden_breaks += 1;
                            affix_fx.write(crate::affixes::AffixFxMsg { fx: crate::affixes::AffixFx::ShieldBreak { dir: e.dir }, from_wire: false });
                        }
                        if amount <= 0.0 {
                            blocked = true;
                            if core.as_deref_mut().is_some_and(|c| c.readout_ready()) {
                                numbers.write(NumberMsg { pos: tf.translation, amount: 0.0, kind: NumKind::Block });
                            }
                        }
                    }
                    crate::affixes::Guard::Open => {}
                }
            }
            if let (Some(mut guard), Some(planet)) = (guard, planet.as_deref()) {
                let from = msg.source.and_then(|s| shooters.get(s).ok()).map(|p| p.dir);
                amount = guard.through(strung.once(msg, bead, amount), from, e.hp, planet);
                if amount <= 0.0 {
                    if msg.source.is_some_and(|s| q_local.contains(s)) && guard.speaks(now) {
                        numbers.write(NumberMsg { pos: at, amount: 0.0, kind: NumKind::Immune });
                    }
                    continue;
                }
            }
            e.hp -= amount;
            let lands = lands(msg);
            if !blocked {
                e.flash = e.flash.max(if lands || crit { 1.0 } else { crate::enemies::BLINK });
            }
            // Contagious buds at each HP threshold a hit it survives crosses (burst, don't chip)
            if set.has(crate::content::enemies::Affix::Contagious) && e.hp > 0.0 {
                if let Some(c) = core.as_deref_mut() {
                    for _ in 0..c.splits(e.hp / e.max_hp.max(1e-3)) {
                        splits.write(crate::affixes::AffixSplitMsg { kind: e.kind, dir: e.dir });
                    }
                }
            }
            let knock_scale = if boss.is_some() {
                0.05
            } else if blocked {
                0.2
            } else if set.has(crate::content::enemies::Affix::Leaden) {
                LEADEN_KNOCK
            } else {
                1.0
            };
            e.knock += msg.knock * knock_scale;
            if let Some(w) = msg.weapon() {
                // a cold field slows by ITS OWN amount, and only its own hits do (L14)
                if let Behavior::Aura { slow, .. } = w.def().behavior {
                    if slow > 0.0 {
                        e.slow = e.slow.max(slow);
                    }
                }
                // a Whoopee shove leaves the crowd reeling; bosses shrug it off
                if let (Some(secs), None) = (arsenal::stun_secs(w), boss) {
                    commands.entity(msg.target).try_insert(crate::enemies::Stunned { secs });
                    tm.stuns += 1;
                }
            }
            // (what a friend's cost it is between the two of them, on the host's screen as on anybody's)
            if !blocked && msg.source.is_none_or(|s| q_local.contains(s)) {
                numbers.write(NumberMsg {
                    pos: at,
                    amount,
                    kind: if crit { NumKind::Crit } else { NumKind::Hit },
                });
            }
            if crit && !blocked {
                commands.write_message(heard(Sfx::Crit, tf.translation));
            }
            if let Some(bits) = bits.as_deref_mut() {
                if e.hp > 0.0 && !blocked && (lands || crit) && stars < STARS {
                    stars += 1;
                    bits.of(msg.source, |b| star(b, &e, (at, wide), msg, amount, crit, boss.is_some()));
                }
            }
            // lifesteal: chance to heal 1 — heals the SHOOTER, not an arbitrary player
            if let Some((mut ps, _)) = msg.source.and_then(|s| q_ps.get_mut(s).ok()) {
                // (a shot still in flight when its shooter went down heals no Beacon)
                if !ps.dead && ps.stats.lifesteal > 0.0 && rng.gen_bool((ps.stats.lifesteal.min(1.0)) as f64) {
                    ps.hp = (ps.hp + 1.0).min(ps.stats.max_hp);
                }
            }
            if e.hp <= 0.0 {
                if let (Some((feat, setup)), Some(finisher)) = (combo, shooter) {
                    duos.write(crate::duos::DuoMsg { feat, setup, finisher, dir: e.dir, max_hp: e.max_hp });
                }
                let is_boss = boss.map(|b| b.kind.def().is_stage_boss).unwrap_or(false);
                let is_mini = boss.is_some() && !is_boss;
                if let Some(m) = mimic {
                    if let (Some(payer), true) = (m.payer, m.paid > 0) {
                        refunds.write(crate::bestiary::RefundMsg { payer, gold: m.paid, pos: tf.translation });
                    }
                }
                kills.write(KillMsg {
                    pos: tf.translation,
                    dir: e.dir,
                    kind: Some(e.kind),
                    boss: boss.map(|b| b.kind),
                    elite: e.elite || is_mini || e.kind.elite_loot(),
                    xp: e.xp,
                    is_boss,
                    is_miniboss: is_mini,
                    is_pot: false,
                    affixes: set,
                    by: msg.source,
                });
                // §3: the 7:00 spike pays out a guaranteed chest where the miniboss fell.
                if slot.map(|s| s.0) == Some(0) {
                    run.reward_chest = Some(e.dir);
                }
                if is_boss {
                    run.boss_dead = true;
                    run.boss_kills += 1;
                    everybody.write(Everybody::feels(0.8));
                }
                // §13 hitstop: only on YOUR killing blow (never a teammate's, never chip)
                if fx::freezes(&role) && msg.source.is_some_and(|s| q_local.contains(s)) {
                    let weight = if is_boss {
                        fx::KillWeight::Boss
                    } else if e.elite || is_mini {
                        fx::KillWeight::Elite
                    } else {
                        fx::KillWeight::Crowd
                    };
                    hitstop.kill(weight, msg.weapon().is_some_and(|w| w.is_evolution()), now);
                }
                // ...and off it goes (`orbit`)
                if let (Some(mesh), Some(mat)) = (mesh, mat) {
                    gone.write(crate::orbit::Gone {
                        mesh: mesh.0.clone(),
                        mat: mat.0.clone(),
                        tag: tag.cloned().unwrap_or_default(),
                        pos: tf.translation,
                        scale: e.scale,
                        way: msg.knock,
                        heft: if is_boss {
                            crate::orbit::Heft::Boss
                        } else if e.elite || is_mini {
                            crate::orbit::Heft::Elite
                        } else {
                            crate::orbit::Heft::Crowd
                        },
                        crit,
                        tint: tint(msg),
                        body: crate::bits::lin(boss.map_or_else(|| e.kind.def().color, |b| b.kind.def().color)),
                        wait: 0.0,
                        net: net.map(|n| n.0),
                    });
                }
                commands.entity(msg.target).despawn();
            }
        }
    }
}

/// Blows drawn in one frame, at most.
const STARS: u32 = 12;

/// Does it land like a blow, and turn its foe white? The tick of a field or a beam only makes one
/// blink: three or four of those a second would have the whole crowd white half the time.
fn lands(hit: &HitMsg) -> bool {
    !hit.weapon().is_some_and(|w| matches!(w.def().behavior, Behavior::Aura { .. } | Behavior::Hug { .. } | Behavior::Beam { .. }))
}

fn tint(hit: &HitMsg) -> Vec3 {
    hit.weapon().map_or(crate::bits::CREAM, |w| crate::bits::lin(w.def().color))
}

/// What a blow looks like: a star where it landed, on the side it came from. On the skin: it used
/// to be half a body further in, where nobody has ever seen one.
/// (Of the Craterpillar that is the bead it landed on: where that is, and how wide.)
fn star(bits: &mut crate::bits::Bits, e: &Enemy, (at, wide): (Vec3, f32), hit: &HitMsg, amount: f32, crit: bool, boss: bool) {
    let from = hit.knock.normalize_or_zero();
    // (what a joiner sees of the crowd is not told how much it had: 1)
    let had = if e.max_hp > 1.0 { e.max_hp } else { e.kind.def().hp.max(1.0) };
    bits.hit(&crate::bits::Blow {
        pos: at + e.dir * 0.20 - from * (0.62 * wide + 0.08),
        up: e.dir,
        way: hit.knock,
        tint: tint(hit),
        body: tint(hit),
        weight: if boss { 2.4 } else if e.elite { 1.5 } else { 1.0 },
        force: (amount / had).clamp(0.0, 1.0).sqrt(),
        crit,
    });
}

/// CLIENT: what a joiner's own blows look like, the moment they land on HIS screen. What they do
/// is the host's to settle (`apply_hits`) and comes back over the wire; a number that waited for
/// that would hang where the foe stood a tenth of a second ago. So it is worked out here, off the
/// same sheet, and whatever a shield or broad daylight stops there is stopped here. (Of a
/// teammate's, off his echo, only the star: the foe turns white when the host says so, and what
/// it cost is between the two of them.)
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn foresee_hits(
    mut hits: MessageReader<HitMsg>,
    time: Res<Time>,
    run: Res<RunState>,
    shooters: Sheets,
    mut foes: Query<
        (
            &mut Enemy,
            &Transform,
            (Has<Boss>, Option<&mut crate::bosses::Guard>, Option<&crate::bosses::Part>),
            Has<arsenal::BellMark>,
            Option<&crate::bestiary::EnemyVis>,
            (Option<&crate::affixes::Affixes>, Option<&crate::affixes::AffixVis>),
            (Option<&mut NetEnemy>, Option<&mut NetBoss>),
        ),
        Without<Pot>,
    >,
    mut bits: Option<ResMut<crate::bits::Bits>>,
    mut numbers: MessageWriter<NumberMsg>,
    mut sfx: MessageWriter<SfxAt>,
    planet: Option<Res<CurrentPlanet>>,
) {
    use crate::content::enemies::{Affix, EnemyKind};
    let mut rng = rand::thread_rng();
    let sun = crate::daynight::Sun::of(&run);
    let mut stars = 0;
    let mut strung = crate::bosses::Strung::default();
    for hit in hits.read() {
        // (a bead is whoever it is strung on, as the host has it)
        let mut on_the_string = None;
        if let Ok((mut e, tf, (_, _, Some(part)), ..)) = foes.get_mut(hit.target) {
            if let Some(boss) = part.answers_for() {
                e.flash = 1.0;
                on_the_string = Some((boss, tf.translation, e.scale));
            }
        }
        let (bead, hit) = (hit.target, &HitMsg { target: on_the_string.map_or(hit.target, |(boss, ..)| boss), ..*hit });
        let Ok((mut e, tf, (boss, guard, _), marked, vis, (affixes, dress), (one, big))) = foes.get_mut(hit.target) else { continue };
        let (at, wide) = on_the_string.map_or((tf.translation, e.scale), |(_, at, wide)| (at, wide));
        let shooter = hit.source.and_then(|s| shooters.get(s));
        let from = shooter.map(|(dir, _)| dir);
        let his = !hit.source.is_some_and(|s| shooters.echo(s));
        let (mut amount, mut crit) = (hit.amount, hit.crit);
        if marked && !crit && rng.gen_bool(BELL_MARK_CRIT as f64) {
            amount *= shooter.map_or(2.0, |(_, ps)| ps.crit_damage());
            crit = true;
        }
        let set = affixes.map(|a| a.0).unwrap_or_default();
        let drone = e.kind == EnemyKind::AegisDrone && vis.is_some_and(|v| crate::bestiary::shield_blocks(e.dir, v.heading, hit.knock, from));
        let warden = dress.is_some_and(|d| d.shield > 0.0 && crate::bestiary::cone_blocks(e.dir, d.heading, hit.knock, from, WARDEN_SHIELD_HALF));
        let mouse = vis.filter(|_| e.kind == EnemyKind::WindUp).map(|v| (v.state, crate::worlds::pebble::windup::finds(e.dir, v, hit.knock, from)));
        if mouse.is_some_and(|(s, f)| f == crate::worlds::pebble::windup::Finds::Back || (f == crate::worlds::pebble::windup::Finds::Tin && s != crate::worlds::pebble::windup::RUNS)) {
            continue; // (that only turns the key)
        }
        let tin = mouse.is_some_and(|(_, f)| f == crate::worlds::pebble::windup::Finds::Tin);
        let stopped = if set.has(Affix::Nightborne) && !sun.is_night(e.dir) {
            Some(NumKind::Immune)
        } else if drone || warden || tin {
            Some(NumKind::Block)
        } else {
            None
        };
        if let Some(kind) = stopped {
            if his {
                numbers.write(NumberMsg { pos: tf.translation, amount: 0.0, kind });
            }
            continue;
        }
        if let (Some(mut guard), Some(planet)) = (guard, planet.as_deref()) {
            amount = guard.through(strung.once(hit, bead, amount), from, f32::MAX, planet);
            if amount <= 0.0 {
                if his && guard.speaks(time.elapsed_secs()) {
                    numbers.write(NumberMsg { pos: at, amount: 0.0, kind: NumKind::Immune });
                }
                continue;
            }
        }
        if his {
            numbers.write(NumberMsg { pos: at, amount, kind: if crit { NumKind::Crit } else { NumKind::Hit } });
        }
        if crit {
            sfx.write(SfxAt { by: hit.source, ..SfxAt::new(Sfx::Crit, at) });
        }
        let lands = lands(hit) || crit;
        if his {
            e.flash = e.flash.max(if lands { 1.0 } else { crate::enemies::BLINK });
        }
        // the wire will say so again in a moment, and by then it is not news
        if lands && his {
            let told = time.elapsed_secs() + FORESEEN_SECS;
            if let Some(mut n) = one {
                n.told = told;
            }
            if let Some(mut n) = big {
                n.told = told;
            }
        }
        if let Some(bits) = bits.as_deref_mut().filter(|_| lands && stars < STARS) {
            stars += 1;
            bits.of(hit.source, |b| star(b, &e, (at, wide), hit, amount, crit, boss));
        }
    }
}

/// Resolve hits on the player: evasion -> shield -> armor -> hp, thorns reflect — and, when
/// a hit would kill, the death-save chain: first the ONE item resolver
/// (`items::resolve_death_save`, §7 stacking rule), then, only if no item caught it, the
/// §13 "one more chance" token (an accessibility option never eats a save the build paid
/// for). The §13 enemy-damage assist scales every hit here, where it lands, so shots and
/// telegraphs already in flight when the slider moved honour it too. HOST-only: a peer's
/// saves resolve here too and reach its screen as an item event / its streamed vitals.
#[allow(clippy::too_many_arguments)]
pub fn apply_player_hits(
    mut reader: MessageReader<PlayerHitMsg>,
    run: Res<RunState>,
    planet: Res<CurrentPlanet>,
    hash: Res<SpatialHash>,
    mut q_ps: Query<(
        &mut PlayerState,
        &mut Player,
        &mut crate::items::ItemProcs,
        &mut crate::techs::MoveTech,
        &crate::player::InputIntent,
        &crate::player::PlayerId,
        &Transform,
        Has<crate::player::LocalPlayer>,
        &mut arsenal::WeaponProcs,
    )>,
    mut q_crowd: Query<(&mut Enemy, Option<&Boss>), Without<Pot>>,
    mut shake: ResMut<Shake>,
    mut hits: MessageWriter<HitMsg>,
    mut numbers: MessageWriter<NumberMsg>,
    (mut sfx, mut placed): (MessageWriter<SfxMsg>, MessageWriter<SfxAt>),
    (mut item_fx, mut tech_fx): (MessageWriter<crate::items::ItemFxMsg>, MessageWriter<crate::techs::TechFxMsg>),
    (mut telemetry, mut tech_telemetry, mut arsenal_tm): (
        ResMut<crate::items::ItemTelemetry>,
        ResMut<crate::techs::TechTelemetry>,
        ResMut<arsenal::ArsenalTelemetry>,
    ),
    mut banners: MessageWriter<BannerMsg>,
) {
    let mut rng = rand::thread_rng();
    for msg in reader.read() {
        // Address the hit to its actual victim. `continue`, never unwrap: messages are
        // double-buffered, so a victim CAN be despawned between the write and this read
        // (stage change, disconnect).
        let Ok((mut run_ps, mut body, mut procs, mut tech, intent, pid, ptf, is_local, mut wprocs)) = q_ps.get_mut(msg.victim) else { continue };
        // Boomerang Insurance's escape is an Antipode Blink (§15: one mechanic), turned
        // the way this astronaut is looking, like a keyed one.
        let mut insured_blink = |body: &mut Player,
                                 ps: &mut PlayerState,
                                 procs: &mut crate::items::ItemProcs,
                                 tech: &mut crate::techs::MoveTech| {
            let jump = crate::techs::blink_body(body, ps, tech, procs, intent.forward);
            tech_telemetry.insured_blinks += 1;
            tech_fx.write(crate::techs::TechFxMsg {
                fx: crate::techs::TechFx::Blink { owner: pid.0, from: jump.from, to: jump.to, axis: jump.axis, insured: true },
                from_wire: false,
            });
        };
        // a Beacon takes no hits (it is not "killed again", which would reset its meters)
        if run_ps.iframes > 0.0 || run_ps.hp <= 0.0 || run_ps.dead {
            continue;
        }
        // evasion
        if rng.gen_bool(run_ps.effective_evasion_fraction() as f64) {
            run_ps.dodges = run_ps.dodges.wrapping_add(1);
            numbers.write(NumberMsg { pos: ptf.translation, amount: 0.0, kind: NumKind::Dodge });
            continue;
        }
        // Cracked Helmet's price is paid before mitigation, like any other damage taken, and
        // so are the tomes' (Elite, Static) against the kind of foe that swung; the §13
        // enemy-damage assist eases the hit itself. A boss or miniboss head carries the elite
        // flag for its loot, but it is not the "elite" Tome of the Elite hunts.
        let (by_elite, by_static, who) = msg
            .attacker
            .and_then(|a| q_crowd.get(a).ok())
            .map(|(en, boss)| {
                let who = boss.map_or(Who::Enemy(en.kind), |b| Who::Boss(b.kind));
                (en.elite && boss.is_none(), en.kind == crate::content::enemies::EnemyKind::Ghost, Some(who))
            })
            .unwrap_or((false, false, msg.who));
        let mut amount = msg.amount
            * run.assist.enemy_damage
            * run_ps.stats.damage_taken.max(0.0)
            * crate::tomes::incoming_mult(&run_ps.stats, by_elite, by_static)
            * (1.0 - run_ps.effective_armor_fraction());
        // shield first
        if run_ps.shield > 0.0 {
            let absorbed = run_ps.shield.min(amount);
            run_ps.shield -= absorbed;
            amount -= absorbed;
        }
        run_ps.shield_cd = 5.0;
        run_ps.hp -= amount;
        run_ps.iframes = HIT_IFRAMES;
        run_ps.blows = run_ps.blows.wrapping_add(1);
        run_ps.got_by = who;
        // a hit that lands (shield or not — a dodge is not a hit) breaks the Yo-Yo combo
        if wprocs.combo >= 1.0 {
            arsenal_tm.combo_breaks += 1;
        }
        wprocs.combo = 0.0;
        wprocs.combo_m = 0.0;
        if is_local {
            shake.add(SHAKE_PLAYER_HIT);
            sfx.write(SfxMsg(Sfx::Hurt));
        }

        // thorns
        if run_ps.stats.thorns > 0.0 {
            if let Some(att) = msg.attacker {
                hits.write(HitMsg { source: Some(msg.victim), target: att, amount: run_ps.stats.thorns, crit: false, knock: Vec3::ZERO, by: HitBy::Thorns });
            }
        }

        let here = body.dir;
        if run_ps.hp <= 0.0 {
            match crate::items::resolve_death_save(&mut run_ps, &mut procs, here) {
                Some((crate::items::DeathSave::AntipodeEscape, _)) => {
                    telemetry.saves[crate::items::DeathSave::AntipodeEscape.code() as usize] += 1;
                    // its event (TechFx::Blink, insured) carries the banner and the snap
                    insured_blink(&mut body, &mut run_ps, &mut procs, &mut tech);
                }
                Some((save, landing)) => {
                    telemetry.saves[save.code() as usize] += 1;
                    if landing != here {
                        telemetry.rewinds.push(crate::sphere::arc_dist(here, landing, planet.radius));
                        move_astronaut(&mut body, &mut procs, &mut tech, landing);
                    }
                    item_fx.write(crate::items::ItemFxMsg {
                        fx: crate::items::ItemFx::DeathSave { owner: pid.0, save, dir: landing },
                        from_wire: false,
                    });
                }
                None => {
                    run_ps.hp = 0.0;
                    if run_ps.try_revive_token(&run.assist) {
                        revive_nova(&hash, &mut q_crowd, ptf.translation, here, planet.radius);
                        if is_local {
                            banners.write(BannerMsg("ONE MORE CHANCE!".into()));
                        }
                        placed.write(SfxAt::of(msg.victim, Sfx::Shrine, ptf.translation));
                        info!("revive token spent (hp -> {:.0})", run_ps.hp);
                    } else {
                        // down: a Tumbling Beacon (§11; solo, the end of the run)
                        run_ps.go_down();
                    }
                }
            }
        } else if crate::items::boomerang_insurance(&run_ps, &mut procs, here).is_some() {
            insured_blink(&mut body, &mut run_ps, &mut procs, &mut tech);
        }
    }
}

/// "One more chance" clears a breathing ring so the second chance does not open inside the
/// same crowd that closed the first. Crowd only — bosses and pots hold their ground.
fn revive_nova(
    hash: &SpatialHash,
    q_crowd: &mut Query<(&mut Enemy, Option<&Boss>), Without<Pot>>,
    at: Vec3,
    dir: Vec3,
    planet_radius: f32,
) {
    for (e, _) in hash.near(at, REVIVE_NOVA_RADIUS) {
        let Ok((mut en, None)) = q_crowd.get_mut(e) else { continue };
        let arc = sphere::arc_dist(en.dir, dir, planet_radius);
        if arc >= REVIVE_NOVA_RADIUS {
            continue;
        }
        let away = en.dir - dir * en.dir.dot(dir);
        let away = away.try_normalize().unwrap_or_else(|| sphere::tangent_frame(dir).0);
        en.knock += away * REVIVE_NOVA_KNOCK * (1.0 - arc / REVIVE_NOVA_RADIUS).max(0.3);
    }
}

/// Put an astronaut somewhere else on the planet (a tether rewind, a blink): standing,
/// still, and without the move reading as a fall to Downhill Momentum.
fn move_astronaut(body: &mut Player, procs: &mut crate::items::ItemProcs, tech: &mut crate::techs::MoveTech, to: Vec3) {
    tech.cancel_moves();
    body.dir = to;
    body.vel_t = Vec3::ZERO;
    body.vel_r = 0.0;
    body.height = 0.0;
    procs.forget_altitude();
}

/// Headless self-check: what the cards say a weapon does with its numbers (`Behavior::many`,
/// `Behavior::bigger`) is what it does with them. Every volley is fired three times, each in a
/// world of its own full of foes: as it is, with two more in it, and half as big again.
pub fn volley_self_check() -> Result<(), String> {
    use bevy::ecs::{message::Messages, system::SystemState};
    use crate::content::enemies::EnemyKind;
    use rand::SeedableRng;
    let planet = CurrentPlanet::from_kind(crate::content::planets::PlanetKind::Moon);
    // what comes of one: how many of what `many` counts, how far or how big it all is, and
    // everything there is of it, down to the last blow
    let fire = |kind: WeaponKind, count: u32, size: f32| -> (u32, f32, usize) {
        let mut world = World::new();
        world.init_resource::<Messages<HitMsg>>();
        world.init_resource::<Messages<Arced>>();
        world.init_resource::<Messages<crate::coop::FriendlyForce>>();
        world.init_resource::<Messages<arsenal::WeaponFxMsg>>();
        world.init_resource::<Messages<SfxAt>>();
        let owner = world.spawn_empty().id();
        let (up, aim) = (Vec3::Y, Vec3::X);
        let mut members = Vec::new();
        for i in 1..400 {
            let (way, far) = (Quat::from_axis_angle(up, i as f32 * 2.4) * aim, i as f32 * 0.16);
            let dir = sphere::offset_dir(up, way, far, planet.radius);
            let at = planet.surface_point(dir);
            let foe = Enemy {
                kind: EnemyKind::Shambler,
                dir,
                hover: 0.0,
                speed: 1.0,
                damage: 1.0,
                xp: 1.0,
                hp: 1.0,
                max_hp: 1.0,
                elite: false,
                contact_cd: 0.0,
                slow: 1.0,
                knock: Vec3::ZERO,
                flash: 0.0,
                scale: 1.0,
                wobble: 0.0,
                stride: 0.0,
            };
            members.push((world.spawn((foe, Transform::from_translation(at))).id(), at));
        }
        let mut hash = SpatialHash::default();
        hash.fill(members.into_iter());
        let mut kills = arsenal::RecentKills::default();
        kills.list.extend((0..40).map(|_| (0.0, up)));
        let center = planet.surface_point(up);
        let v = Volley { owner, pid: 0, kind, dmg: 1.0, count, size, center, origin: center + up, up, aim, ring: false, ghost: false, crit_ch: 0.0 };
        let (mut tm, live_discs) = (arsenal::ArsenalTelemetry::default(), HashMap::new());
        #[allow(clippy::type_complexity)]
        let mut state: SystemState<(Foes, Query<(), With<Pot>>, Commands, MessageWriter<HitMsg>, MessageWriter<Arced>, MessageWriter<crate::coop::FriendlyForce>, MessageWriter<arsenal::WeaponFxMsg>)> = SystemState::new(&mut world);
        {
            let (foes, pots, mut commands, mut hits, mut arced, mut forces, mut fx) = state.get_mut(&mut world);
            let mut ax = arsenal::ArsenalCx { hash: &hash, planet: &planet, kills: &mut kills, fx: &mut fx, tm: &mut tm, simulating: true, now: 0.0, live_discs: &live_discs };
            let mut rng = rand::rngs::StdRng::seed_from_u64(7);
            fire_volley(&v, &crate::stats::Stats::default(), &foes, &pots, &mut commands, &mut hits, &mut arced, &mut forces, &mut ax, &mut rng);
        }
        state.apply(&mut world);
        let hits = world.resource::<Messages<HitMsg>>().len();
        let arcs: usize = world.resource::<Messages<Arced>>().iter_current_update_messages().map(|a| a.path.len() - 1).sum();
        let wisps = world.resource::<Messages<arsenal::WeaponFxMsg>>().len();
        // a swing, a cone or a bell is as big as the crowd it reaches; the rest say so themselves
        let (mut n, mut big) = (arcs + wisps, if arcs == 0 { hits as f32 } else { 0.0 });
        for p in world.query::<&Projectile>().iter(&world) {
            n += 1;
            big = big.max(if let ProjKind::Rocket { aoe } = p.kind { aoe } else { p.size });
        }
        for m in world.query::<&arsenal::Meatball>().iter(&world) {
            n += 1;
            big = big.max(m.aoe);
        }
        for d in world.query::<&arsenal::Disc>().iter(&world) {
            n += 1;
            big = big.max(d.size);
        }
        let mut fields = 0;
        for b in world.query::<&Beam>().iter(&world) {
            fields += 1;
            big = big.max(b.range);
        }
        for r in world.query::<&arsenal::Repulsor>().iter(&world) {
            fields += 1;
            big = big.max(r.max);
        }
        (n as u32, big, n + hits + fields)
    };
    for kind in WeaponKind::BASE.into_iter().flat_map(|w| [Some(w), w.def().evolves_to]).flatten() {
        let b = kind.def().behavior;
        if matches!(b, Behavior::Orbit { .. } | Behavior::Aura { .. } | Behavior::Hug { .. } | Behavior::Tether { .. }) {
            continue; // (always on: these are not fired)
        }
        let name = kind.def().name;
        let (one, three) = (fire(kind, 1, 1.0), fire(kind, 3, 1.0));
        for (count, n) in [(1, one.0), (3, three.0)] {
            let said = b.many(count).map_or(0, |m| m.1);
            if n != said {
                return Err(format!("{name}: a card would say {said} with {count} on the sheet, and it is {n}"));
            }
        }
        if b.many(1).is_none() && one.2 != three.2 {
            return Err(format!("{name}: two more shots come to something ({} -> {}), and no card says what", one.2, three.2));
        }
        let (small, large) = (fire(kind, 1, 1.0).1, fire(kind, 1, 1.5).1);
        if (large > small) != b.bigger().is_some() {
            return Err(format!("{name}: {small} -> {large} when it is bigger, and a card would say {:?}", b.bigger()));
        }
    }
    Ok(())
}
