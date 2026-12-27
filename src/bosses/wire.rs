//! The bosses over the wire. Twenty times a second the host says what every one of them is at: the
//! whole of its `Fight`, where it stands and how much of it is left; and where those parts of it
//! are that stand somewhere of their own (the choir, the shafts). A joiner stands up the same body
//! with the same fight in it. In between `bosses::follow_fights` runs its clock on, and from there
//! everything that is seen, heard and felt of it is worked out by the code the host runs.
//!
//! They have a lane to themselves, and are never culled: the crowd's records know no `BossKind`,
//! and the edge of the screen points at a boss from the far side of the world.

use super::*;
use crate::net::{BossRec, BossSnapMsg, PartRec};
use crate::netenemy::NetId;
use bevy::platform::collections::{HashMap, HashSet};
use bevy_replicon::prelude::*;

/// A streamed BOSS on a client. Kept separate from `NetEnemy` because a boss proxy carries a
/// real `Boss` component, which is what makes `update_boss_bar` and `update_edge_markers`
/// work unchanged on the joiner.
#[derive(Component)]
pub struct NetBoss {
    /// Where the host has it, and what it is meant for there: eased to, not jumped to.
    target: Vec3,
    aim: Vec3,
    way: Vec3,
    /// The host's clock when it said so: whatever was said before that is overtaken.
    heard: f32,
    /// As `NetEnemy::told`.
    pub told: f32,
}

#[derive(Resource, Default)]
pub struct NetBossIndex(HashMap<u16, Entity>);

impl NetBossIndex {
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// Explicit numbers: this is a wire format (`BossKind::ALL` is in their order, `self_check`).
pub fn code(k: BossKind) -> u8 {
    match k {
        BossKind::CraterpillarJr => 0,
        BossKind::RoverGoneWrong => 1,
        BossKind::Craterpillar => 2,
        BossKind::Anubot => 3,
        // ---- appended (P13, P20): never reorder ----
        BossKind::HollowCosmonaut => 4,
        BossKind::WelcomeCommittee => 5,
        BossKind::Prospector9 => 6,
        BossKind::PartyLine => 7,
        BossKind::Ballerina => 8,
        // ---- Brrrr-9 (9, 10 and 11 are Pebble's) ----
        BossKind::TheGoalie => 12,
        BossKind::TheSnowman => 13,
        BossKind::TheResurfacer => 14,
    }
}

fn from_code(c: u8) -> Option<BossKind> {
    BossKind::ALL.into_iter().find(|k| code(*k) == c)
}

/// HOST: say it.
pub fn stream(
    time: Res<Time>,
    mut acc: Local<f32>,
    q: Query<(Entity, &Enemy, &NetId, &Boss, &Fight)>,
    parts: Query<(&Part, Option<&Enemy>)>,
    mut out: MessageWriter<ToClients<BossSnapMsg>>,
) {
    *acc += time.delta_secs();
    if *acc < 1.0 / 20.0 {
        return;
    }
    *acc = 0.0;
    let left = |e: &Enemy| if e.max_hp > 0.0 { (e.hp / e.max_hp).clamp(0.0, 1.0) } else { 0.0 };
    let bosses: Vec<BossRec> = q
        .iter()
        .map(|(_, e, nid, b, f)| BossRec {
            id: nid.0,
            kind: code(b.kind),
            dir: e.dir.to_array(),
            hp_frac: left(e),
            phase: f.phase,
            step: f.step as u8,
            at: f.at,
            n: f.n,
            t: f.t,
            clock: f.clock,
            aim: f.aim.to_array(),
            mark: f.mark.to_array(),
            way: f.way.to_array(),
            extra: f.extra,
        })
        .collect();
    // (a bead on the string is where the head has been: a joiner has a head of his own)
    let parts = parts
        .iter()
        .filter(|(p, _)| p.role != Role::Body)
        .filter_map(|(p, e)| {
            let boss = q.get(p.boss).ok()?.2 .0;
            Some(PartRec { boss, role: p.role as u8, idx: p.idx, from: p.from.to_array(), to: p.to.to_array(), t: p.t, whole: p.whole, hp_frac: e.map_or(1.0, left) })
        })
        .collect();
    // Sent even when empty: an empty list is how a client learns the boss died.
    out.write(ToClients { targets: SendTargets::CLIENTS_ONLY, message: BossSnapMsg { bosses, parts } });
}

/// CLIENT: put right what we have of them. The proxy carries `Enemy` with max_hp = 1.0 and
/// hp = the streamed fraction, which is exactly what the boss bar divides.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn receive(
    mut commands: Commands,
    mut msgs: MessageReader<BossSnapMsg>,
    mut index: ResMut<NetBossIndex>,
    assets: Option<Res<EnemyAssets>>,
    planet: Option<Res<CurrentPlanet>>,
    time: Res<Time>,
    mut q: Query<(&mut Enemy, &Boss, &mut NetBoss, &mut Fight), Without<Part>>,
    mut beads: Query<(Entity, &mut Enemy, &mut Part)>,
    mut shafts: Query<(Entity, &mut Part), Without<Enemy>>,
    looks: Query<(&Transform, &Mesh3d, &MeshMaterial3d<horde::HordeMat>, &bevy::mesh::MeshTag)>,
    mut gone: MessageWriter<crate::orbit::Gone>,
) {
    let (Some(assets), Some(planet)) = (assets, planet) else { return };
    let now = time.elapsed_secs();
    let mut leaves = |id: Entity, scale: f32, heft, kind: BossKind| {
        let Ok((tf, mesh, mat, tag)) = looks.get(id) else { return };
        gone.write(crate::orbit::Gone {
            mesh: mesh.0.clone(),
            mat: mat.0.clone(),
            tag: tag.clone(),
            pos: tf.translation,
            scale,
            way: Vec3::ZERO,
            heft,
            crit: false,
            tint: Vec3::ZERO,
            body: crate::bits::lin(kind.def().color),
            wait: 0.0,
            net: None,
        });
    };
    for m in msgs.read() {
        let mut seen: HashSet<u16> = HashSet::new();
        for r in &m.bosses {
            seen.insert(r.id);
            let Some(kind) = from_code(r.kind) else { continue };
            let dir = Vec3::from(r.dir).normalize_or(Vec3::Y);
            let told = Fight {
                phase: r.phase.min(phases(kind).len() as u8 - 1),
                step: Step::from_code(r.step),
                at: r.at,
                n: r.n,
                t: r.t,
                clock: r.clock,
                aim: Vec3::from(r.aim),
                mark: Vec3::from(r.mark),
                way: Vec3::from(r.way),
                extra: r.extra,
                ..Fight::new(dir, Vec3::from(r.way))
            };
            let Some(ent) = index.0.get(&r.id).copied() else {
                // Mesh comes from BossKind, NOT Enemy.kind: every boss is a Bruiser to the
                // crowd's side of the game (`body_of`).
                let e = Enemy { hp: r.hp_frac, ..body_of(kind, dir) };
                let net = NetBoss { target: dir, aim: told.aim, way: told.way, heard: r.clock, told: 0.0 };
                let ent = commands.spawn((e, net, NetId(r.id))).id();
                raise(&mut commands, &assets, &planet, ent, kind, told, dir);
                index.0.insert(r.id, ent);
                info!("NET boss proxy spawned: {kind:?} (id {})", r.id);
                continue;
            };
            // (its entity may be only queued)
            let Ok((mut e, _, mut nb, mut f)) = q.get_mut(ent) else { continue };
            if r.clock < nb.heard {
                continue;
            }
            // nobody streams a boss's hits: losing health is how a joiner sees one
            if r.hp_frac < e.hp && now > nb.told {
                e.flash = 1.0;
            }
            e.hp = r.hp_frac;
            (nb.target, nb.aim, nb.way, nb.heard) = (dir, told.aim, told.way, r.clock);
            // The clock runs on by itself: what the wire says of it comes in fits and starts, and
            // is only leant toward. A new step is where it is.
            if f.stamp() == told.stamp() && (f.t - told.t).abs() < 0.15 {
                (f.t, f.clock) = (f.t + (told.t - f.t) * 0.25, f.clock + (told.clock - f.clock) * 0.25);
                (f.mark, f.extra) = (told.mark, told.extra);
            } else {
                *f = Fight { way: f.way, ..told };
            }
        }
        for r in &m.parts {
            let Some(boss) = index.0.get(&r.boss).copied() else { continue };
            let (from, to) = (Vec3::from(r.from), Vec3::from(r.to));
            let role = Role::from_code(r.role);
            if role == Role::Shaft {
                match shafts.iter_mut().find(|(_, p)| p.boss == boss && p.idx == r.idx) {
                    Some((_, mut p)) => p.t = r.t,
                    None => {
                        commands.spawn((Part { t: r.t, ..prospector::dug(boss, r.idx, to, r.whole) }, StageScoped));
                    }
                }
            } else if let Some((_, mut e, mut p)) = beads.iter_mut().find(|(.., p)| p.boss == boss && p.idx == r.idx) {
                if p.role == role && r.hp_frac < e.hp && now > e.contact_cd {
                    e.flash = 1.0;
                }
                (e.hp, e.max_hp) = (r.hp_frac.max(1.0e-3), 1.0);
                // (a hop that has begun runs by our own clock)
                let same = p.role == role && p.from == from && p.to == to && p.whole == r.whole;
                (p.role, p.from, p.to, p.whole) = (role, from, to, r.whole);
                p.t = if same && (p.t - r.t).abs() < 0.15 { p.t + (r.t - p.t) * 0.25 } else { r.t };
            }
        }
        // what is not on the list is not there any more
        let on = |boss: Entity, role: Role, idx: u8| m.parts.iter().any(|r| r.role == role as u8 && r.idx == idx && index.0.get(&r.boss) == Some(&boss));
        for (id, p) in &shafts {
            if !on(p.boss, Role::Shaft, p.idx) {
                commands.entity(id).try_despawn();
            }
        }
        for (id, e, p) in &beads {
            if p.role == Role::Choir && !on(p.boss, Role::Choir, p.idx) {
                leaves(id, e.scale, crate::orbit::Heft::Elite, BossKind::Craterpillar);
                commands.entity(id).try_despawn();
            }
        }
        let dead: Vec<u16> = index.0.keys().copied().filter(|k| !seen.contains(k)).collect();
        for id in dead {
            let Some(ent) = index.0.remove(&id) else { continue };
            // a boss is never culled, so one that stopped arriving is one that died; all but the
            // one who went home (`cosmonaut`)
            if let Some((e, b, ..)) = q.get(ent).ok().filter(|(_, b, ..)| b.kind != BossKind::HollowCosmonaut) {
                leaves(ent, e.scale, if b.kind.def().is_stage_boss { crate::orbit::Heft::Boss } else { crate::orbit::Heft::Elite }, b.kind);
            }
            if let Ok(mut ec) = commands.get_entity(ent) {
                ec.despawn();
            }
        }
    }
}

/// CLIENT: ease each of them toward where the host has it. (Where the move itself carries it,
/// `bosses::place` has the last word, and this goes on from there.)
pub fn drive(time: Res<Time>, planet: Option<Res<CurrentPlanet>>, mut q: Query<(&mut Enemy, &NetBoss, &mut Fight)>) {
    let Some(planet) = planet else { return };
    let k = 1.0 - (-NET_ENEMY_SMOOTH_RATE * time.delta_secs()).exp();
    let ease = |from: Vec3, to: Vec3| {
        let off = from.angle_between(to);
        if off * planet.radius > NET_ENEMY_SNAP_ARC { to } else { sphere::step_toward(from, to, off * k) }
    };
    for (mut e, nb, mut f) in &mut q {
        e.dir = ease(e.dir, nb.target);
        f.aim = ease(f.aim, nb.aim);
        let up = e.dir;
        f.way = turned(flat(f.way, up), flat(nb.way, up), up, std::f32::consts::PI * k);
    }
}

/// Rules-check: nobody has another one's number.
pub(super) fn self_check() -> Result<(), String> {
    BossKind::ALL.into_iter().try_for_each(|k| match (code(k) as usize, from_code(code(k))) {
        (_, Some(back)) if back == k => Ok(()),
        (c, back) => Err(format!("{k:?} goes over the wire as {c} and comes out as {back:?}")),
    })
}
