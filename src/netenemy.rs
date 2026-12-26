//! Streaming the horde to co-op clients.
//!
//! Astronauts replicate as entities (there are at most four). The crowd cannot: with
//! ENEMY_CAP at 1200 — and up to 3600 at a four-player party — per-entity replication is
//! not affordable. So enemies ride a custom, quantized, interest-managed batch message.
//!
//! THE SPHERE IS THE COMPRESSION. An enemy's position IS a unit direction, so instead of
//! three f32s we send its great-circle offset from the receiving client's own astronaut,
//! expressed in that astronaut's tangent frame, in arc metres. Two 16-bit numbers over a
//! ±128 m range give a 3.9 mm step — far finer than anything visible on a 1 m enemy — and
//! the record lands at 6 bytes instead of ~14.
//!
//! What is deliberately NOT on the wire, because the client can derive it:
//!   * FACING — enemies face the nearest astronaut, and the client already knows every
//!     astronaut (its own predicted one plus the replicated teammates), so it runs the
//!     same `nearest_astronaut` the host does.
//!   * WOBBLE — pure per-enemy jitter, never read by the simulation. Hashed from the id.
//!   * STRIDE — integrated from observed motion, exactly as the host integrates it.
//!   * hp / speed / damage / xp — either never displayed for crowd enemies, or a constant
//!     of the enemy kind.
//!
//! MEASURED, and it shapes the whole design: excluding pots (which piggyback on `Enemy`
//! with speed 0 and are static scenery), essentially the ENTIRE mobile horde sits within
//! 80 m of a player — they spawn at 42–58 m and steer inward. So distance culling saves
//! little for one player. The real wins are (a) each client only needs the horde near
//! ITSELF, which is a near-linear saving as players spread out, (b) pots never crossing
//! the wire at all, and (c) the far tier's round-robin. What bounds the worst case is not the
//! interest radius: newcomers are described `NET_ENEMY_MAX_NEW` at a time, the far tier only
//! fills what room is left (`NET_ENEMY_MAX_RECORDS`), and what is near is always sent.

use crate::config::*;
use crate::content::enemies::EnemyKind;
use crate::enemies::{Enemy, EnemyAssets};
use crate::content::enemies::BossKind;
use crate::enemies::{AnubotBeam, Boss, CraterpillarHead, CraterpillarSegment, WORM_SEGMENTS};
use crate::enemies::{AimLine, Beamer, Buried, CrackDecal, EnemyProjectile, MortarShell, Telegraph, Thud};
use crate::net::{
    BossRec, BossSnapMsg, EnemySnapMsg, HazardEvent, HazardEventMsg, MyPlayerId, NetRole,
    PeerSlots, PickupEvent, PickupEventMsg,
};
use crate::pickups::{Pickup, PickupAssets, PickupKind};
use crate::planet::CurrentPlanet;
use crate::player::{Player, PlayerId};
use crate::sphere;
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use bevy_replicon::prelude::*;
use std::collections::VecDeque;

/// Wire identity for one enemy. 15 bits of id + 1 flag bit, so ids must be recycled.
#[derive(Component, Clone, Copy, Debug)]
pub struct NetId(pub u16);

const ID_MASK: u16 = 0x7FFF;
const FLAG_BIT: u16 = 0x8000;

/// Host-side id allocator. Ids are recycled through a QUARANTINE rather than reused
/// immediately: a client keeps an unseen proxy alive for NET_ENEMY_GRACE seconds, so an id
/// handed straight back out would retarget that surviving proxy onto a different enemy.
#[derive(Resource)]
pub struct NetEnemyIds {
    next: u16,
    free: Vec<u16>,
    quarantine: VecDeque<(f32, u16)>,
}

impl Default for NetEnemyIds {
    fn default() -> Self {
        Self { next: 1, free: Vec::new(), quarantine: VecDeque::new() }
    }
}

impl NetEnemyIds {
    fn claim(&mut self) -> u16 {
        if let Some(id) = self.free.pop() {
            return id;
        }
        let id = self.next;
        self.next = self.next.wrapping_add(1) & ID_MASK;
        if self.next == 0 {
            self.next = 1;
        }
        id
    }
    fn release(&mut self, id: u16, now: f32) {
        self.quarantine.push_back((now + NET_ENEMY_GRACE + 0.5, id));
    }
    fn tick(&mut self, now: f32) {
        while let Some(&(due, id)) = self.quarantine.front() {
            if due > now {
                break;
            }
            self.quarantine.pop_front();
            self.free.push(id);
        }
    }
}

/// Which enemy ids each client currently believes in. The diff against this is what turns
/// into spawn / despawn records.
#[derive(Resource, Default)]
pub struct ClientResidency(HashMap<Entity, HashSet<u16>>);

impl ClientResidency {
    /// A client left: drop what we believed it had.
    pub fn forget(&mut self, client: Entity) {
        self.0.remove(&client);
    }
    /// The session ended.
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// Snapshot cadence + sequence number.
#[derive(Resource, Default)]
pub struct SnapClock {
    acc: f32,
    seq: u16,
}

// ─── client side ────────────────────────────────────────────────────────────

/// For this long after a joiner has seen his own blow land (`combat::foresee_hits`), the wire
/// saying that the same foe was hit is that blow over again.
pub const FORESEEN_SECS: f32 = 0.35;

/// A streamed enemy on a client: drawn, never simulated.
#[derive(Component)]
pub struct NetEnemy {
    /// Last position the host sent, in world direction form.
    pub target: Vec3,
    /// Smoothed position actually drawn.
    pub shown: Vec3,
    pub speed: f32,
    pub last_seen: f32,
    /// Until then a blow from the wire is one he has seen (`FORESEEN_SECS`).
    pub told: f32,
}

#[derive(Resource, Default)]
pub struct NetEnemyIndex(HashMap<u16, Entity>);

/// A streamed BOSS on a client. Kept separate from NetEnemy because a boss proxy carries a
/// real `Boss` component, which is what makes `update_boss_bar` and `update_edge_markers`
/// work unchanged on the joiner.
#[derive(Component)]
pub struct NetBoss {
    pub target: Vec3,
    pub shown: Vec3,
    /// Smoothed surface speed, finite-differenced like a crowd proxy's: it walks, too.
    pub speed: f32,
    pub last_seen: f32,
    /// As `NetEnemy::told`.
    pub told: f32,
}

#[derive(Resource, Default)]
pub struct NetBossIndex(HashMap<u16, Entity>);

/// Rolling receive counters, printed under --netlog.
#[derive(Resource, Default)]
pub struct NetEnemyStats {
    pub records: u32,
    /// Enemy-state lane records received (P08), and its affix-state records (P10).
    pub states: u32,
    pub affix_states: u32,
    pub chunks: u32,
    pub bytes: u32,
    pub seq_gaps: u32,
    last_seq: u16,
    next_print: f32,
}

pub struct EnemyStreamPlugin;

impl Plugin for EnemyStreamPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NetEnemyIds>()
            .init_resource::<ClientResidency>()
            .init_resource::<SnapClock>()
            .init_resource::<NetEnemyIndex>()
            .init_resource::<NetBossIndex>()
            .init_resource::<PickupIds>()
            .init_resource::<NetPickupIndex>()
            .init_resource::<NetEnemyStats>()
            // HOST streams, only while a run is live. Hosting starts from the MAIN MENU
            // (HOST CO-OP, then the hero pick), where there is no CurrentPlanet yet — and a
            // missing Res is a hard error, so ungated this crashed the moment you hosted.
            .add_systems(
                Update,
                (
                    assign_net_ids,
                    stream_pickups,
                    stream_hazards,
                    stream_bosses,
                    stream_enemies.after(assign_net_ids),
                    // after the crowd: it only sends ids that are resident on each client
                    stream_enemy_states.after(stream_enemies),
                )
                    .run_if(in_state(crate::AppState::InRun))
                    .run_if(crate::net::is_simulating)
                    .run_if(is_networked),
            )
            // ONE ordered chain. `client_stage_transition` MUST come first: it swaps
            // CurrentPlanet, and every decode below converts wire offsets to positions using
            // that planet's RADIUS. Decoding a Mars snapshot against Moon's 140 m would put
            // the whole horde at the wrong arc scale — floating or sunk.
            .add_systems(
                Update,
                (
                    client_stage_transition,
                    receive_bosses,
                    receive_pickups,
                    receive_hazards,
                    receive_enemies,
                    receive_enemy_states,
                    drive_boss_proxies,
                    drive_proxies,
                    drive_net_aim_lines,
                    animate_net_pickups,
                )
                    .chain()
                    // (the last picture of a run hangs behind his results: nobody walks into it)
                    .run_if(in_state(crate::AppState::InRun))
                    .run_if(crate::net::is_client),
            )
            // Every proxy carries StageScoped, so `despawn_stage` eats them on OnExit(InRun)
            // — but the id->entity maps survive. Left uncleared, every id stays pointing at a
            // dead entity, `receive_enemies` sees `contains_key` and silently refuses to
            // respawn it, and the joiner lands on an empty planet while the host is buried in
            // a horde. The grace reaper cannot save us: it needs the entity to still exist.
            .add_systems(OnExit(crate::AppState::InRun), clear_stream_indices);
    }
}

/// Drop every id->entity mapping when the stage teardown despawns the proxies themselves.
fn clear_stream_indices(
    mut enemies: ResMut<NetEnemyIndex>,
    mut bosses: ResMut<NetBossIndex>,
    mut pickups: ResMut<NetPickupIndex>,
) {
    enemies.0.clear();
    bosses.0.clear();
    pickups.clear();
}

fn is_networked(role: Res<NetRole>) -> bool {
    role.is_networked()
}

/// Give every simulated enemy a wire id, and recycle the ids of the ones that died.
fn assign_net_ids(
    mut commands: Commands,
    mut ids: ResMut<NetEnemyIds>,
    time: Res<Time>,
    fresh: Query<Entity, (With<Enemy>, Without<NetId>)>,
    mut known: Local<HashMap<Entity, u16>>,
    all: Query<(Entity, &NetId)>,
) {
    let now = time.elapsed_secs();
    ids.tick(now);

    // Track ids from what ACTUALLY HAS a NetId, never from what we just queued.
    // `commands.insert` is deferred, so an entity assigned an id this run is not visible
    // in `all` until the next flush. Recording it at insert time and then reconciling
    // against `all` released the id one run later while the entity was still about to
    // receive it — the id went back on the free list and got handed to a second enemy.
    // Duplicate ids collapse the per-client residency set (it is keyed by id), which
    // presented as "most of the horde silently never streams".
    let live: HashMap<Entity, u16> = all.iter().map(|(e, n)| (e, n.0)).collect();
    for (e, id) in known.iter() {
        if !live.contains_key(e) {
            ids.release(*id, now); // it really died
        }
    }
    *known = live;

    // `try_insert`: an enemy spawned last frame can be swept by a stage change queued this
    // same frame (the teleporter despawns everything StageScoped), and a plain insert on it
    // panics the host the moment the despawn lands first. Its id is simply never recorded;
    // the wrapping counter hands the value out again in time.
    for e in &fresh {
        commands.entity(e).try_insert(NetId(ids.claim()));
    }
}

fn quantize(x: f32) -> u16 {
    (((x + NET_ENEMY_RANGE) / (2.0 * NET_ENEMY_RANGE)) * 65535.0).clamp(0.0, 65535.0) as u16
}
fn dequantize(q: u16) -> f32 {
    (q as f32 / 65535.0) * 2.0 * NET_ENEMY_RANGE - NET_ENEMY_RANGE
}

/// HOST: build and send one snapshot per client, at NET_ENEMY_HZ.
#[allow(clippy::too_many_arguments)]
fn stream_enemies(
    time: Res<Time>,
    mut clock: ResMut<SnapClock>,
    mut residency: ResMut<ClientResidency>,
    planet: Res<CurrentPlanet>,
    slots: Res<PeerSlots>,
    clients: Query<Entity, (With<ConnectedClient>, With<AuthorizedClient>)>,
    astronauts: Query<(&Player, &PlayerId)>,
    enemies: Query<(&Enemy, &NetId, Option<&crate::interact::Pot>, Option<&crate::enemies::Boss>, Option<&crate::affixes::Affixes>, Has<Buried>)>,
    mut out: MessageWriter<ToClients<EnemySnapMsg>>,
    mut slain: Local<HashSet<u16>>,
    mut gone: MessageReader<crate::orbit::Gone>,
) {
    slain.extend(gone.read().filter_map(|g| g.net));
    clock.acc += time.delta_secs();
    let period = 1.0 / NET_ENEMY_HZ;
    if clock.acc < period {
        return;
    }
    clock.acc = 0.0;
    clock.seq = clock.seq.wrapping_add(1);
    let seq = clock.seq;

    let pi = planet_index(&planet);
    let interest_in = NET_ENEMY_INTEREST_IN[pi];
    let interest_out = NET_ENEMY_INTEREST_OUT[pi];

    for client in &clients {
        let Some(pid) = slots.player_id(client) else { continue };
        let Some(anchor) = astronauts
            .iter()
            .find(|(_, id)| id.0 == pid)
            .map(|(p, _)| p.dir)
        else {
            continue;
        };
        let (tan, bit) = sphere::tangent_frame(anchor);
        let resident = residency.0.entry(client).or_default();

        let mut spawns: Vec<u8> = Vec::new();
        // each descriptor's length: 8, or 9 for an elite (its affix byte)
        let mut spawn_lens: Vec<usize> = Vec::new();
        let mut updates: Vec<u8> = Vec::new();
        let mut n_spawn = 0u16;
        let mut n_update = 0u16;
        let mut seen: HashSet<u16> = HashSet::new();
        let mut far: Vec<(u16, f32, f32)> = Vec::new();
        let mut records = 0usize;

        for (e, nid, pot, boss, affixes, buried) in &enemies {
            // Pots are static scenery derived from the stage seed, and bosses ride their
            // own lane (they must never be culled — the HUD edge marker needs them).
            if pot.is_some() || boss.is_some() {
                continue;
            }
            // A Burrower comes into his world when it comes up into ours. (A Trencher's ridge has
            // to be seen; that it is under, `EnemyVis` tells him.)
            if buried && e.kind != EnemyKind::Trencher {
                continue;
            }
            let arc = sphere::arc_dist(e.dir, anchor, planet.radius);
            let was_resident = resident.contains(&nid.0);
            // Hysteresis: enter at IN, leave at OUT, so an enemy pacing the boundary
            // doesn't spawn and despawn every single snapshot.
            let inside = if was_resident { arc <= interest_out } else { arc <= interest_in };
            if !inside {
                continue;
            }
            // (not told of this one yet, so it is still a newcomer the next time)
            if !was_resident && n_spawn as usize >= NET_ENEMY_MAX_NEW {
                continue;
            }
            seen.insert(nid.0);

            let cosang = e.dir.dot(anchor).clamp(-1.0, 1.0);
            let s = cosang.acos() * planet.radius;
            let tangent = (e.dir - anchor * cosang).normalize_or_zero();
            let (u, v) = (s * tangent.dot(tan), s * tangent.dot(bit));
            let (qu, qv) = (quantize(u), quantize(v));

            // Described again every so often, though he should know it by now: the lane loses
            // packets, and a description that never arrived (a lost chunk, a gap in the line, a
            // friend whose planet was not up yet) used to be an enemy he could not see for as
            // long as it lived, and which went on hitting him (H6, M8, M24).
            let again = (nid.0 as usize + seq as usize) % NET_ENEMY_RETELL == 0;
            let blow = e.flash > crate::enemies::BLINK;
            if !was_resident || again {
                // descriptor: carries everything needed to BUILD the proxy, position included
                let idw = nid.0 & ID_MASK | if e.elite { FLAG_BIT } else { 0 };
                spawns.extend_from_slice(&idw.to_le_bytes());
                spawns.push(kind_code(e.kind));
                spawns.push((((e.scale - 0.70) / 2.55).clamp(0.0, 1.0) * 255.0) as u8);
                spawns.extend_from_slice(&qu.to_le_bytes());
                spawns.extend_from_slice(&qv.to_le_bytes());
                // §9 (P10): an elite's descriptor carries its Glitched affix bits, so the
                // proxy is built wearing its aura — one byte, on elites only
                if e.elite {
                    spawns.push(affixes.map_or(0, |a| a.0 .0));
                    spawn_lens.push(SPAWN_RECORD_BYTES + 1);
                } else {
                    spawn_lens.push(SPAWN_RECORD_BYTES);
                }
                n_spawn += 1;
                records += 1;
                // (it has no room for a blow: if this one is taking one, the line below too)
                if !(was_resident && blow && arc <= NET_ENEMY_NEAR_ARC) {
                    continue;
                }
            }

            if arc <= NET_ENEMY_NEAR_ARC {
                // (a blow travels, a blink does not: he would take it for a blow, three a second)
                let idw = nid.0 & ID_MASK | if blow { FLAG_BIT } else { 0 };
                updates.extend_from_slice(&idw.to_le_bytes());
                updates.extend_from_slice(&qu.to_le_bytes());
                updates.extend_from_slice(&qv.to_le_bytes());
                n_update += 1;
                records += 1;
            } else {
                far.push((nid.0, u, v));
            }
        }

        // Far tier: round-robin a deterministic slice each snapshot. Staleness out here is
        // a fraction of a degree of angular error at 50 m+, and it keeps the near band —
        // the whole combat volume — at full rate no matter how big the horde gets.
        if !far.is_empty() {
            let budget = NET_ENEMY_MAX_RECORDS.saturating_sub(records);
            let stride = if budget == 0 { 8 } else { (far.len() / budget.max(1) + 1).clamp(4, 8) };
            for (id, u, v) in far.iter().copied() {
                if (id as usize + seq as usize) % stride != 0 {
                    continue;
                }
                if records >= NET_ENEMY_MAX_RECORDS {
                    break;
                }
                updates.extend_from_slice(&(id & ID_MASK).to_le_bytes());
                updates.extend_from_slice(&quantize(u).to_le_bytes());
                updates.extend_from_slice(&quantize(v).to_le_bytes());
                n_update += 1;
                records += 1;
            }
        }

        // Despawns: anything the client believes in that we no longer sent.
        let mut despawns: Vec<u8> = Vec::new();
        let mut n_despawn = 0u16;
        for id in resident.iter().copied().collect::<Vec<_>>() {
            if !seen.contains(&id) {
                // killed, or only out of sight? A joiner launches the killed (`orbit`).
                despawns.extend_from_slice(&(id & ID_MASK | if slain.contains(&id) { FLAG_BIT } else { 0 }).to_le_bytes());
                n_despawn += 1;
                resident.remove(&id);
            }
        }
        for id in seen {
            resident.insert(id);
        }

        // Chunk so no packet approaches renet's 1200-byte slice limit (a chunk over it
        // gets sliced by renet and becomes all-or-nothing on an unreliable channel).
        //
        // Counts are PER CHUNK and chunks split on RECORD boundaries. Putting the totals
        // only on chunk 0 would make every chunk after the first undecodable — invisible
        // at ~30 enemies (one chunk) and catastrophic at 200+.
        let mut chunks_out: Vec<(u16, u16, u16, Vec<u8>)> = Vec::new();
        let (mut si, mut ui, mut di) = (0usize, 0usize, 0usize);
        let mut s_off = 0usize;
        let (ns_tot, nu_tot, nd_tot) = (n_spawn as usize, n_update as usize, n_despawn as usize);
        while si < ns_tot || ui < nu_tot || di < nd_tot {
            let mut buf: Vec<u8> = Vec::new();
            let (mut cs, mut cu, mut cd) = (0u16, 0u16, 0u16);
            while si < ns_tot && buf.len() + spawn_lens[si] <= NET_ENEMY_CHUNK_BYTES {
                buf.extend_from_slice(&spawns[s_off..s_off + spawn_lens[si]]);
                s_off += spawn_lens[si];
                si += 1;
                cs += 1;
            }
            while ui < nu_tot && buf.len() + 6 <= NET_ENEMY_CHUNK_BYTES {
                buf.extend_from_slice(&updates[ui * 6..ui * 6 + 6]);
                ui += 1;
                cu += 1;
            }
            while di < nd_tot && buf.len() + 2 <= NET_ENEMY_CHUNK_BYTES {
                buf.extend_from_slice(&despawns[di * 2..di * 2 + 2]);
                di += 1;
                cd += 1;
            }
            if buf.is_empty() {
                break; // nothing fits — should be impossible, but never spin
            }
            chunks_out.push((cs, cu, cd, buf));
        }
        if chunks_out.is_empty() {
            continue;
        }
        if seq % 30 == 0 {
            debug!(
                "SNAP seq={seq} spawn={n_spawn} update={n_update} despawn={n_despawn} far={} resident={} chunks={}",
                far.len(),
                resident.len(),
                chunks_out.len()
            );
        }
        let total_chunks = chunks_out.len() as u8;
        for (i, (cs, cu, cd, buf)) in chunks_out.into_iter().enumerate() {
            out.write(ToClients {
                targets: SendTargets::Single(ClientId::Client(client)),
                message: EnemySnapMsg {
                    seq,
                    chunk: i as u8,
                    chunks: total_chunks,
                    anchor: [anchor.x, anchor.y, anchor.z],
                    n_spawn: cs,
                    n_update: cu,
                    n_despawn: cd,
                    data: buf,
                },
            });
        }
    }
    // every joiner has been told
    slain.clear();
}

/// Bytes in one crowd spawn descriptor: id + elite flag (2), kind (1), scale (1), u (2),
/// v (2). An elite's is followed by one more: its Glitched affix bits (P10).
pub const SPAWN_RECORD_BYTES: usize = 8;

/// Bytes in one enemy-state record: id (2), state (1), altitude (1), heading (3 × i8).
pub const STATE_RECORD_BYTES: usize = 7;
/// Bytes in one affix-state record (P10): id (2), Warden shield (1), Meteoric altitude (1),
/// shield facing (3 × i8).
pub const AFFIX_RECORD_BYTES: usize = 7;
/// Altitude range an enemy-state record can carry (a Sunskimmer's cruise, bob included).
const STATE_ALT_MAX: f32 = SKIM_ALTITUDE * 1.25;

/// Pack one new-kind enemy's look (`bestiary::EnemyVis`) onto the enemy-state lane. The
/// heading goes as a WORLD vector (three signed bytes, re-flattened onto the proxy's own
/// tangent plane on arrival) rather than an angle in a tangent frame: the frame at the
/// proxy's drawn spot is not quite the host's, and near its pole it flips.
pub fn encode_state(buf: &mut Vec<u8>, id: u16, vis: &crate::bestiary::EnemyVis) {
    buf.extend_from_slice(&(id & ID_MASK).to_le_bytes());
    buf.push(vis.state);
    buf.push(((vis.alt / STATE_ALT_MAX).clamp(0.0, 1.0) * 255.0).round() as u8);
    for c in vis.heading.to_array() {
        buf.push(((c.clamp(-1.0, 1.0) * 127.0).round() as i8) as u8);
    }
}

/// Unpack one record (`STATE_RECORD_BYTES` long).
pub fn decode_state(rec: &[u8]) -> (u16, crate::bestiary::EnemyVis) {
    let id = u16::from_le_bytes([rec[0], rec[1]]) & ID_MASK;
    let heading = Vec3::new(rec[4] as i8 as f32, rec[5] as i8 as f32, rec[6] as i8 as f32) / 127.0;
    (
        id,
        crate::bestiary::EnemyVis {
            state: rec[2],
            alt: rec[3] as f32 / 255.0 * STATE_ALT_MAX,
            heading: heading.normalize_or_zero(),
        },
    )
}

/// Pack one affixed elite's look (`affixes::AffixVis`) onto the enemy-state lane.
pub fn encode_affix_state(buf: &mut Vec<u8>, id: u16, vis: &crate::affixes::AffixVis) {
    buf.extend_from_slice(&(id & ID_MASK).to_le_bytes());
    buf.push((vis.shield.clamp(0.0, 1.0) * 255.0).round() as u8);
    buf.push(((vis.alt / (METEOR_APEX * 1.1)).clamp(0.0, 1.0) * 255.0).round() as u8);
    for c in vis.heading.to_array() {
        buf.push(((c.clamp(-1.0, 1.0) * 127.0).round() as i8) as u8);
    }
}

/// Unpack one record (`AFFIX_RECORD_BYTES` long).
pub fn decode_affix_state(rec: &[u8]) -> (u16, crate::affixes::AffixVis) {
    let id = u16::from_le_bytes([rec[0], rec[1]]) & ID_MASK;
    let heading = Vec3::new(rec[4] as i8 as f32, rec[5] as i8 as f32, rec[6] as i8 as f32) / 127.0;
    (
        id,
        crate::affixes::AffixVis {
            shield: rec[2] as f32 / 255.0,
            alt: rec[3] as f32 / 255.0 * METEOR_APEX * 1.1,
            heading: heading.normalize_or_zero(),
        },
    )
}

/// Headless RULES: a record survives the wire.
pub fn state_lane_self_check() -> Result<(), String> {
    let av = crate::affixes::AffixVis { shield: 0.4, alt: 6.2, heading: Vec3::new(-0.7, 0.1, 0.7).normalize() };
    let mut buf = Vec::new();
    encode_affix_state(&mut buf, 0x1234, &av);
    let (id, back) = decode_affix_state(&buf);
    if buf.len() != AFFIX_RECORD_BYTES || id != 0x1234 || (back.shield - 0.4).abs() > 0.01 || (back.alt - 6.2).abs() > 0.1 || back.heading.angle_between(av.heading) > 0.02 {
        return Err(format!("the affix-state lane garbled a record: {av:?} came back as {back:?} (id {id:X})"));
    }
    let vis = crate::bestiary::EnemyVis { state: 3, alt: 7.3, heading: Vec3::new(0.3, -0.5, 0.81).normalize() };
    let mut buf = Vec::new();
    encode_state(&mut buf, 0x7ABC, &vis);
    if buf.len() != STATE_RECORD_BYTES {
        return Err(format!("an enemy-state record is {} bytes, not {STATE_RECORD_BYTES}", buf.len()));
    }
    let (id, back) = decode_state(&buf);
    if id != 0x7ABC || back.state != 3 || (back.alt - 7.3).abs() > 0.1 || back.heading.angle_between(vis.heading) > 0.02 {
        return Err(format!("the enemy-state lane garbled a record: {vis:?} came back as {back:?} (id {id:X})"));
    }
    let codes: Vec<u8> = EnemyKind::ALL.iter().map(|k| kind_code(*k)).collect();
    if EnemyKind::ALL.iter().any(|k| kind_from_code(kind_code(*k)) != *k) || codes.iter().enumerate().any(|(i, c)| *c as usize != i) {
        return Err(format!("enemy kind codes do not round-trip in ALL order: {codes:?}"));
    }
    Ok(())
}

/// Is everything that is announced to a joiner also taken back (L34), and does nothing get a
/// number that somebody else still carries (L45)?
pub fn loot_lane_self_check() -> Result<(), String> {
    let mut w = World::new();
    w.init_resource::<PickupIds>();
    w.init_resource::<Messages<crate::net::Arrived>>();
    w.init_resource::<Messages<ToClients<PickupEventMsg>>>();
    let lane = w.register_system(stream_pickups);
    let tell = |w: &mut World| -> Result<Vec<PickupEvent>, String> {
        w.run_system(lane).map_err(|e| e.to_string())?;
        Ok(w.resource_mut::<Messages<ToClients<PickupEventMsg>>>().drain().flat_map(|m| m.message.events).collect())
    };
    let gem = || Pickup::new(PickupKind::Xp(1.0), Vec3::Y, 0.0);
    // it drops, and is gone again before anybody has seen it carry its number
    let e = w.spawn(gem()).id();
    let first = tell(&mut w)?;
    w.despawn(e);
    let then = tell(&mut w)?;
    let (Some(PickupEvent::Spawn { id: came, .. }), Some(PickupEvent::Despawn { id: went })) = (first.first(), then.first()) else {
        return Err(format!("a gem that did not lie there for a frame: {} events, then {}", first.len(), then.len()));
    };
    if came != went || !tell(&mut w)?.is_empty() {
        return Err(format!("gem {came} was announced and {went} taken back"));
    }
    // all the way round, past somebody who has been lying there all evening
    w.insert_resource(PickupIds { next: u16::MAX - 1, round: false });
    w.spawn((gem(), PickupNetId(1)));
    w.spawn_batch([gem(), gem()]);
    let mut given: Vec<u16> = tell(&mut w)?.iter().filter_map(|e| if let PickupEvent::Spawn { id, .. } = e { Some(*id) } else { None }).collect();
    given.sort_unstable();
    if given != [2, u16::MAX] {
        return Err(format!("past the end of the numbers two gems were given {given:?}"));
    }
    Ok(())
}

/// HOST: the enemy-state lane — each client gets the look of the new-kind enemies it has
/// proxies for (its residency set), at NET_ENEMY_STATE_HZ.
fn stream_enemy_states(
    time: Res<Time>,
    mut acc: Local<f32>,
    residency: Res<ClientResidency>,
    clients: Query<Entity, (With<ConnectedClient>, With<AuthorizedClient>)>,
    q: Query<(&NetId, &crate::bestiary::EnemyVis)>,
    q_affix: Query<(&NetId, &crate::affixes::AffixVis)>,
    mut out: MessageWriter<ToClients<crate::net::EnemyStateMsg>>,
) {
    *acc += time.delta_secs();
    if *acc < 1.0 / NET_ENEMY_STATE_HZ {
        return;
    }
    *acc = 0.0;
    let recs: Vec<(u16, &crate::bestiary::EnemyVis)> = q.iter().map(|(n, v)| (n.0, v)).collect();
    // §9 Glitched elites (P10): a Warden's shield and a Meteoric's leap, in their own records
    let affix_recs: Vec<(u16, &crate::affixes::AffixVis)> = q_affix.iter().map(|(n, v)| (n.0, v)).collect();
    if recs.is_empty() && affix_recs.is_empty() {
        return;
    }
    let per_chunk = NET_ENEMY_CHUNK_BYTES / STATE_RECORD_BYTES;
    let per_affix_chunk = NET_ENEMY_CHUNK_BYTES / AFFIX_RECORD_BYTES;
    for client in &clients {
        let Some(resident) = residency.0.get(&client) else { continue };
        let mine: Vec<&(u16, &crate::bestiary::EnemyVis)> = recs.iter().filter(|(id, _)| resident.contains(id)).collect();
        for chunk in mine.chunks(per_chunk) {
            let mut data = Vec::with_capacity(chunk.len() * STATE_RECORD_BYTES);
            for (id, vis) in chunk {
                encode_state(&mut data, *id, vis);
            }
            out.write(ToClients {
                targets: SendTargets::Single(ClientId::Client(client)),
                message: crate::net::EnemyStateMsg { n: chunk.len() as u16, n_affix: 0, data },
            });
        }
        let mine: Vec<&(u16, &crate::affixes::AffixVis)> = affix_recs.iter().filter(|(id, _)| resident.contains(id)).collect();
        for chunk in mine.chunks(per_affix_chunk) {
            let mut data = Vec::with_capacity(chunk.len() * AFFIX_RECORD_BYTES);
            for (id, vis) in chunk {
                encode_affix_state(&mut data, *id, vis);
            }
            out.write(ToClients {
                targets: SendTargets::Single(ClientId::Client(client)),
                message: crate::net::EnemyStateMsg { n: 0, n_affix: chunk.len() as u16, data },
            });
        }
    }
}

/// CLIENT: apply the enemy-state lane to the proxies it names (a record for a proxy not
/// built yet is dropped; the next one, 100 ms on, carries the same state).
fn receive_enemy_states(
    mut commands: Commands,
    mut msgs: MessageReader<crate::net::EnemyStateMsg>,
    index: Res<NetEnemyIndex>,
    mut stats: ResMut<NetEnemyStats>,
    mut q: Query<(&mut crate::bestiary::EnemyVis, &Enemy, Has<Buried>), With<NetEnemy>>,
    mut q_affix: Query<&mut crate::affixes::AffixVis, With<NetEnemy>>,
) {
    for m in msgs.read() {
        let kinds = (m.n as usize * STATE_RECORD_BYTES).min(m.data.len());
        for rec in m.data[..kinds].chunks_exact(STATE_RECORD_BYTES) {
            let (id, vis) = decode_state(rec);
            stats.states += 1;
            let Some(e) = index.0.get(&id).copied() else { continue };
            if let Ok((mut v, enemy, was_under)) = q.get_mut(e) {
                *v = vis;
                // A Trencher is out of reach while it digs, here as on the host: no gun aims at
                // the ridge, and none of his shots stops on it.
                let under = enemy.kind == EnemyKind::Trencher && vis.is_under();
                if under && !was_under {
                    commands.entity(e).try_insert(Buried { timer: f32::INFINITY });
                } else if was_under && !under {
                    commands.entity(e).try_remove::<Buried>();
                }
            }
        }
        for rec in m.data[kinds..].chunks_exact(AFFIX_RECORD_BYTES).take(m.n_affix as usize) {
            let (id, vis) = decode_affix_state(rec);
            stats.affix_states += 1;
            let Some(e) = index.0.get(&id).copied() else { continue };
            if let Ok(mut v) = q_affix.get_mut(e) {
                *v = vis;
            }
        }
    }
}

/// Marks a hazard visual a client built from a streamed event. These carry real
/// `EnemyProjectile` / `Telegraph` / `MortarShell` components so the existing integrators
/// animate them for free — but always with `damage: 0.0`, because the host resolves all
/// damage and a client must never invent a hit on itself.
#[derive(Component)]
pub struct NetHazard;

/// HOST: turn freshly spawned hazards into events.
///
/// Uses `Added<T>` rather than touching all nine spawn sites across enemies.rs — the
/// component values at spawn are exactly the event payload, so the spawn code stays
/// untouched and no future hazard can be added without this seeing it.
#[allow(clippy::too_many_arguments)]
fn stream_hazards(
    added_proj: Query<(&EnemyProjectile, Option<&crate::bestiary::CurveShot>), Added<EnemyProjectile>>,
    added_tel: Query<(&Telegraph, Option<&crate::bestiary::TelegraphOwner>), Added<Telegraph>>,
    nids: Query<&NetId>,
    added_mortar: Query<&MortarShell, Added<MortarShell>>,
    added_lines: Query<(Entity, &AimLine), Added<AimLine>>,
    added_cracks: Query<&CrackDecal, (Added<CrackDecal>, Without<NetHazard>)>,
    added_spores: Query<&crate::gimmicks::SporeBurst, Added<crate::gimmicks::SporeBurst>>,
    beamers: Query<(&NetId, &Beamer)>,
    astronauts: Query<&PlayerId>,
    mut removed_lines: RemovedComponents<AimLine>,
    // line entity -> its beamer's NetId, because by the time a removal is seen the line
    // (and possibly the beamer) is gone and can no longer be asked
    mut live_lines: Local<HashMap<Entity, u16>>,
    // The one-shots other systems already say as local messages ride this lane as-is: §7 items
    // (a yo-yo throw, a singularity, an ignition, a death-save), §4 movement techs (a Slam
    // landing, a blink), §6/§12 weapons (an evolution's fanfare, THE ANGELUS's wisps), §9 new
    // enemies (an uppercut, a tracker, a sprung mimic), §11 co-op (a revive, a shove, STATIC
    // CASCADE, a duo, a drop-in landing)
    (mut item_fx, mut tech_fx, mut weapon_fx, mut bestiary_fx, mut coop_fx, mut affix_fx, mut event_fx): (
        MessageReader<crate::items::ItemFxMsg>,
        MessageReader<crate::techs::TechFxMsg>,
        MessageReader<crate::arsenal::WeaponFxMsg>,
        MessageReader<crate::bestiary::BestiaryFxMsg>,
        MessageReader<crate::coop::CoopFxMsg>,
        MessageReader<crate::affixes::AffixFxMsg>,
        MessageReader<crate::events::EventFxMsg>,
    ),
    mut out: MessageWriter<ToClients<HazardEventMsg>>,
) {
    use crate::items::ItemFx;
    use crate::techs::TechFx;
    let mut events: Vec<HazardEvent> = Vec::new();
    for m in item_fx.read().filter(|m| !m.from_wire) {
        events.push(match m.fx {
            ItemFx::Orbit { owner, chunks, radius, dur } => HazardEvent::ItemOrbit { owner, chunks, radius, dur },
            ItemFx::Singularity { dir, radius, dur } => HazardEvent::Singularity { dir: dir.to_array(), radius, dur },
            ItemFx::Ignite { owner } => HazardEvent::TrailIgnite { owner },
            ItemFx::DeathSave { owner, save, dir } => HazardEvent::DeathSave { owner, kind: save.code(), dir: dir.to_array() },
        });
    }
    for m in tech_fx.read().filter(|m| !m.from_wire) {
        events.push(match m.fx {
            TechFx::Slam { owner, dir, power } => HazardEvent::Slam { owner, dir: dir.to_array(), power },
            TechFx::Blink { owner, from, to, axis, insured } => HazardEvent::Blink {
                owner,
                from: from.to_array(),
                to: to.to_array(),
                axis: axis.to_array(),
                insured,
            },
        });
    }
    for m in weapon_fx.read().filter(|m| !m.from_wire) {
        use crate::arsenal::WeaponFx;
        events.push(match m.fx {
            WeaponFx::Evolve { owner, weapon } => HazardEvent::Evolve { owner, weapon: weapon.code() },
            WeaponFx::Wisp { owner, dir, power } => HazardEvent::Wisp { owner, dir: dir.to_array(), power },
        });
    }
    for m in bestiary_fx.read().filter(|m| !m.from_wire) {
        use crate::bestiary::BestiaryFx;
        events.push(match m.fx {
            BestiaryFx::Uppercut { dir, launched } => HazardEvent::Uppercut { dir: dir.to_array(), launched },
            BestiaryFx::Tracked { owner, secs } => HazardEvent::Tracked { owner, secs },
            BestiaryFx::MimicSprung { dir } => HazardEvent::MimicSprung { dir: dir.to_array() },
        });
    }
    for m in coop_fx.read().filter(|m| !m.from_wire) {
        use crate::coop::CoopFx;
        events.push(match m.fx {
            CoopFx::Revived { rescuer, downed, dir } => HazardEvent::Revived { rescuer, downed, dir: dir.to_array() },
            CoopFx::Shove { target, vel, pop } => HazardEvent::Shove { target, vel: vel.to_array(), pop },
            CoopFx::Cascade { a, b, axis } => HazardEvent::Cascade { a, b, axis: axis.to_array() },
            CoopFx::Duo { feat, a, b, dir, first } => HazardEvent::Duo { feat: feat.code(), a, b, dir: dir.to_array(), first },
            CoopFx::DropIn { owner, level, dir } => HazardEvent::DropIn { owner, level, dir: dir.to_array() },
        });
    }
    for m in affix_fx.read().filter(|m| !m.from_wire) {
        use crate::affixes::AffixFx;
        events.push(match m.fx {
            AffixFx::Well { dir, secs } => HazardEvent::AffixWell { dir: dir.to_array(), secs },
            AffixFx::Split { dir } => HazardEvent::AffixSplit { dir: dir.to_array() },
            AffixFx::ShieldBreak { dir } => HazardEvent::AffixShieldBreak { dir: dir.to_array() },
            AffixFx::Slam { dir } => HazardEvent::AffixSlam { dir: dir.to_array() },
            AffixFx::Cursed { dir, owner } => HazardEvent::AffixCursed { dir: dir.to_array(), owner },
        });
    }
    for m in event_fx.read().filter(|m| !m.from_wire) {
        use crate::events::EventFx;
        events.push(match m.fx {
            EventFx::Star { dir, secs, big } => HazardEvent::Star { dir: dir.to_array(), secs, big },
            EventFx::Tossed { owner, who, dir } => HazardEvent::Tossed { owner, who, dir: dir.to_array() },
        });
    }
    // Beamer aim lines: the start carries WHO it is locked onto, not where — the line
    // tracks that astronaut and every client already knows where they all are.
    for (le, line) in &added_lines {
        let Ok((nid, b)) = beamers.get(line.owner) else { continue };
        let Some(target) = b.target.and_then(|t| astronauts.get(t).ok()) else { continue };
        live_lines.insert(le, nid.0);
        events.push(HazardEvent::AimLine { enemy: nid.0, target: target.0, charge: b.charging });
    }
    for le in removed_lines.read() {
        if let Some(enemy) = live_lines.remove(&le) {
            events.push(HazardEvent::AimLineEnd { enemy });
        }
    }
    for (p, curve) in &added_proj {
        if let Some(c) = curve {
            events.push(HazardEvent::CurveBolt {
                dir: p.dir.to_array(),
                heading: p.heading.to_array(),
                speed: p.speed,
                life: p.life,
                r0: c.r0,
                r1: c.r1,
                span: c.span,
            });
            continue;
        }
        events.push(HazardEvent::Projectile {
            dir: [p.dir.x, p.dir.y, p.dir.z],
            heading: [p.heading.x, p.heading.y, p.heading.z],
            speed: p.speed,
            life: p.life,
            // the railbolt is the fast one, and it wears a different material
            style: p.bolt() as u8,
        });
    }
    for (t, owner) in &added_tel {
        // an owned ring names its owner, so the client's copy dies with the proxy
        if let Some(nid) = owner.and_then(|o| nids.get(o.0).ok()) {
            events.push(HazardEvent::OwnedTelegraph {
                enemy: nid.0,
                dir: t.dir.to_array(),
                radius: t.radius,
                max: t.max,
                ring: t.ring,
                bites: t.damage > 0.0,
            });
            continue;
        }
        events.push(HazardEvent::Telegraph {
            dir: [t.dir.x, t.dir.y, t.dir.z],
            radius: t.radius,
            max: t.max,
            ring: t.ring,
            bites: t.damage > 0.0,
        });
    }
    for m in &added_mortar {
        events.push(HazardEvent::Mortar {
            from: [m.from.x, m.from.y, m.from.z],
            to: [m.to.x, m.to.y, m.to.z],
            dur: m.dur,
        });
    }
    for c in &added_cracks {
        events.push(HazardEvent::Crack { dir: c.dir.to_array(), dur: c.timer });
    }
    // Dark Moon spore caps: the plant's index is enough, both machines lay the same flora
    for b in added_spores.iter().filter(|b| b.live) {
        events.push(HazardEvent::Spore { plant: b.plant });
    }
    if events.is_empty() {
        return;
    }
    out.write(ToClients { targets: SendTargets::CLIENTS_ONLY, message: HazardEventMsg { events } });
}

/// A client's streamed Beamer that is painting an aim line: whose astronaut it tracks.
/// The proxy also wears a real `Beamer`, so the shared `aim_line_visuals` draws the line.
#[derive(Component)]
pub struct NetAimTarget(pub u8);

/// CLIENT: build the visual for each event and let the normal integrators animate it.
fn receive_hazards(
    mut commands: Commands,
    mut msgs: MessageReader<HazardEventMsg>,
    assets: Option<Res<EnemyAssets>>,
    planet: Option<Res<CurrentPlanet>>,
    index: Res<NetEnemyIndex>,
    lines: Query<(Entity, &AimLine)>,
    mut item_fx: MessageWriter<crate::items::ItemFxMsg>,
    mut tech_fx: MessageWriter<crate::techs::TechFxMsg>,
    mut weapon_fx: MessageWriter<crate::arsenal::WeaponFxMsg>,
    flora: Option<Res<crate::gimmicks::WorldFlora>>,
    mut bestiary_fx: MessageWriter<crate::bestiary::BestiaryFxMsg>,
    mut coop_fx: MessageWriter<crate::coop::CoopFxMsg>,
    mut affix_fx: MessageWriter<crate::affixes::AffixFxMsg>,
    mut event_fx: MessageWriter<crate::events::EventFxMsg>,
) {
    use crate::bestiary::{BestiaryFx, BestiaryFxMsg};
    use crate::items::{DeathSave, ItemFx, ItemFxMsg};
    use crate::techs::{TechFx, TechFxMsg};
    let (Some(assets), Some(planet)) = (assets, planet) else { return };
    for m in msgs.read() {
        for ev in &m.events {
            // Item one-shots become the SAME local message the host's item systems write,
            // so `items::item_fx_presentation` draws them identically on both machines.
            let fx = match *ev {
                HazardEvent::ItemOrbit { owner, chunks, radius, dur } => Some(ItemFx::Orbit { owner, chunks, radius, dur }),
                HazardEvent::Singularity { dir, radius, dur } => Some(ItemFx::Singularity { dir: Vec3::from(dir), radius, dur }),
                HazardEvent::TrailIgnite { owner } => Some(ItemFx::Ignite { owner }),
                HazardEvent::DeathSave { owner, kind, dir } => {
                    Some(ItemFx::DeathSave { owner, save: DeathSave::from_code(kind), dir: Vec3::from(dir) })
                }
                _ => None,
            };
            if let Some(fx) = fx {
                item_fx.write(ItemFxMsg { fx, from_wire: true });
                continue;
            }
            // ...and so do the movement techs', for `techs::tech_fx_presentation`
            let fx = match *ev {
                HazardEvent::Slam { owner, dir, power } => Some(TechFx::Slam { owner, dir: Vec3::from(dir), power }),
                HazardEvent::Blink { owner, from, to, axis, insured } => Some(TechFx::Blink {
                    owner,
                    from: Vec3::from(from),
                    to: Vec3::from(to),
                    axis: Vec3::from(axis),
                    insured,
                }),
                _ => None,
            };
            if let Some(fx) = fx {
                tech_fx.write(TechFxMsg { fx, from_wire: true });
                continue;
            }
            // ...and the weapons', for `arsenal::weapon_fx_presentation`
            let fx = match *ev {
                HazardEvent::Evolve { owner, weapon } => crate::content::weapons::WeaponKind::from_code(weapon)
                    .map(|weapon| crate::arsenal::WeaponFx::Evolve { owner, weapon }),
                HazardEvent::Wisp { owner, dir, power } => {
                    Some(crate::arsenal::WeaponFx::Wisp { owner, dir: Vec3::from(dir), power })
                }
                _ => None,
            };
            if let Some(fx) = fx {
                weapon_fx.write(crate::arsenal::WeaponFxMsg { fx, from_wire: true });
                continue;
            }
            // ...and the new enemies', for `bestiary::bestiary_fx_presentation`
            let fx = match *ev {
                HazardEvent::Uppercut { dir, launched } => Some(BestiaryFx::Uppercut { dir: Vec3::from(dir), launched }),
                HazardEvent::Tracked { owner, secs } => Some(BestiaryFx::Tracked { owner, secs }),
                HazardEvent::MimicSprung { dir } => Some(BestiaryFx::MimicSprung { dir: Vec3::from(dir) }),
                _ => None,
            };
            if let Some(fx) = fx {
                bestiary_fx.write(BestiaryFxMsg { fx, from_wire: true });
                continue;
            }
            // ...and the co-op one-shots, for `coop::coop_fx_presentation`
            let fx = match *ev {
                HazardEvent::Revived { rescuer, downed, dir } => Some(crate::coop::CoopFx::Revived { rescuer, downed, dir: Vec3::from(dir) }),
                HazardEvent::Shove { target, vel, pop } => Some(crate::coop::CoopFx::Shove { target, vel: Vec3::from(vel), pop }),
                HazardEvent::Cascade { a, b, axis } => Some(crate::coop::CoopFx::Cascade { a, b, axis: Vec3::from(axis) }),
                HazardEvent::Duo { feat, a, b, dir, first } => crate::content::duos::CoopFeat::from_code(feat)
                    .map(|feat| crate::coop::CoopFx::Duo { feat, a, b, dir: Vec3::from(dir), first }),
                HazardEvent::DropIn { owner, level, dir } => Some(crate::coop::CoopFx::DropIn { owner, level, dir: Vec3::from(dir) }),
                _ => None,
            };
            if let Some(fx) = fx {
                coop_fx.write(crate::coop::CoopFxMsg { fx, from_wire: true });
                continue;
            }
            // ...and the Glitched elites' (P10), for `affixes::affix_fx_presentation`
            let fx = match *ev {
                HazardEvent::AffixWell { dir, secs } => Some(crate::affixes::AffixFx::Well { dir: Vec3::from(dir), secs }),
                HazardEvent::AffixSplit { dir } => Some(crate::affixes::AffixFx::Split { dir: Vec3::from(dir) }),
                HazardEvent::AffixShieldBreak { dir } => Some(crate::affixes::AffixFx::ShieldBreak { dir: Vec3::from(dir) }),
                HazardEvent::AffixSlam { dir } => Some(crate::affixes::AffixFx::Slam { dir: Vec3::from(dir) }),
                HazardEvent::AffixCursed { dir, owner } => Some(crate::affixes::AffixFx::Cursed { dir: Vec3::from(dir), owner }),
                _ => None,
            };
            if let Some(fx) = fx {
                affix_fx.write(crate::affixes::AffixFxMsg { fx, from_wire: true });
                continue;
            }
            // ...and what a planetary event does to one man in particular (P09)
            let fx = match *ev {
                HazardEvent::Star { dir, secs, big } => Some(crate::events::EventFx::Star { dir: Vec3::from(dir), secs, big }),
                HazardEvent::Tossed { owner, who, dir } => Some(crate::events::EventFx::Tossed { owner, who, dir: Vec3::from(dir) }),
                _ => None,
            };
            if let Some(fx) = fx {
                event_fx.write(crate::events::EventFxMsg { fx, from_wire: true });
                continue;
            }
            match *ev {
                HazardEvent::AimLine { enemy, target, charge } => {
                    // A beamer outside our interest set has no proxy — and is then far
                    // outside its own 26 m range of anything we can see anyway.
                    let Some(proxy) = index.0.get(&enemy).copied() else { continue };
                    let Ok(mut ec) = commands.get_entity(proxy) else { continue };
                    ec.insert((
                        // INERT cooldown, as with boss proxies: nothing on a client fires
                        Beamer { cd: f32::INFINITY, charging: charge, aim: Vec3::ZERO, target: None },
                        NetAimTarget(target),
                    ));
                    // (not painted until drive_net_aim_lines has given the proxy its aim)
                    commands.spawn((AimLine { owner: proxy, march: 0.0 }, NetHazard, crate::planet::StageScoped));
                }
                HazardEvent::AimLineEnd { enemy } => {
                    let Some(proxy) = index.0.get(&enemy).copied() else { continue };
                    end_aim_line(&mut commands, proxy, &lines);
                }
                HazardEvent::Projectile { dir, heading, speed, life, style } => {
                    let dir = Vec3::from(dir);
                    let mut shot = commands.spawn((
                        EnemyProjectile {
                            dir,
                            heading: Vec3::from(heading),
                            speed,
                            damage: 0.0, // visual only — the host owns damage
                            life,
                            hover: 1.0,
                        },
                        NetHazard,
                        Transform::from_translation(planet.surface_point(dir) + dir * 1.0),
                        crate::planet::StageScoped,
                    ));
                    // (a Beamer's bolt is all light: `shots::theirs`)
                    if style == 0 {
                        shot.insert((Mesh3d(assets.proj_mesh.clone()), MeshMaterial3d(assets.proj_mat.clone())));
                    }
                }
                HazardEvent::Telegraph { dir, radius, max, ring, bites } => {
                    let dir = Vec3::from(dir);
                    let mut blow = commands.spawn((
                        crate::enemies::telegraph_bundle(&planet, Telegraph { timer: max, max, radius, damage: 0.0, dir, ring }),
                        NetHazard,
                    ));
                    if bites {
                        blow.insert(Thud);
                    }
                }
                HazardEvent::Crack { dir, dur } => {
                    let crack = crate::enemies::spawn_crack_decal(&mut commands, Vec3::from(dir), dur);
                    commands.entity(crack).insert(NetHazard);
                }
                HazardEvent::OwnedTelegraph { enemy, dir, radius, max, ring, bites } => {
                    let mut blow = commands.spawn((
                        crate::enemies::telegraph_bundle(&planet, Telegraph { timer: max, max, radius, damage: 0.0, dir: Vec3::from(dir), ring }),
                        NetHazard,
                    ));
                    if bites {
                        blow.insert(Thud);
                    }
                    // tied to the proxy when we have one: `reap_owned_telegraphs` drops the
                    // ring the moment the host's despawn of its owner lands
                    if let Some(proxy) = index.0.get(&enemy).copied() {
                        blow.insert(crate::bestiary::TelegraphOwner(proxy));
                    }
                }
                HazardEvent::CurveBolt { dir, heading, speed, life, r0, r1, span } => {
                    let dir = Vec3::from(dir);
                    commands.spawn((
                        EnemyProjectile { dir, heading: Vec3::from(heading), speed, damage: 0.0, life, hover: 1.0 },
                        crate::bestiary::CurveShot { r0, r1, span, flown: 0.0 },
                        NetHazard,
                        Transform::from_translation(dir * r0),
                        crate::planet::StageScoped,
                    ));
                }
                HazardEvent::Spore { plant } => {
                    // a cap on a world we are not standing on (a straggler across a stage
                    // change) has no plant to swell
                    let Some(pl) = flora
                        .as_ref()
                        .filter(|f| f.style == Some(crate::content::planets::FloraStyle::GlowShrooms))
                        .and_then(|f| f.plants.get(plant as usize).copied())
                    else {
                        continue;
                    };
                    commands.spawn((
                        crate::gimmicks::spore_bundle(&planet, crate::gimmicks::SporeBurst::new(plant, pl.dir, false)),
                        NetHazard,
                    ));
                }
                // (`neighbours::wire` listens for its own)
                HazardEvent::Neighbour { .. } => {}
                // handled above, as ItemFxMsg / TechFxMsg / BestiaryFxMsg / WeaponFxMsg
                HazardEvent::ItemOrbit { .. }
                | HazardEvent::Singularity { .. }
                | HazardEvent::TrailIgnite { .. }
                | HazardEvent::DeathSave { .. }
                | HazardEvent::Slam { .. }
                | HazardEvent::Blink { .. }
                | HazardEvent::Uppercut { .. }
                | HazardEvent::Tracked { .. }
                | HazardEvent::MimicSprung { .. }
                | HazardEvent::Evolve { .. }
                | HazardEvent::Wisp { .. }
                | HazardEvent::Revived { .. }
                | HazardEvent::Shove { .. }
                | HazardEvent::Cascade { .. }
                | HazardEvent::Duo { .. }
                | HazardEvent::DropIn { .. }
                | HazardEvent::AffixWell { .. }
                | HazardEvent::AffixSplit { .. }
                | HazardEvent::AffixShieldBreak { .. }
                | HazardEvent::AffixSlam { .. }
                | HazardEvent::AffixCursed { .. }
                | HazardEvent::Star { .. }
                | HazardEvent::Tossed { .. } => {}
                HazardEvent::Mortar { from, to, dur } => {
                    let from = Vec3::from(from);
                    commands.spawn((
                        MortarShell { from, to: Vec3::from(to), t: 0.0, dur },
                        NetHazard,
                        Mesh3d(assets.proj_mesh.clone()),
                        MeshMaterial3d(assets.proj_mat.clone()),
                        Transform::from_translation(planet.surface_point(from))
                            .with_scale(Vec3::splat(1.6)),
                        crate::planet::StageScoped,
                    ));
                }
            }
        }
    }
}

/// Retire a client-side aim line: the line entity goes, and the proxy stops being a
/// charging Beamer so it can take the next AimLine cleanly.
fn end_aim_line(commands: &mut Commands, proxy: Entity, lines: &Query<(Entity, &AimLine)>) {
    for (le, line) in lines.iter() {
        if line.owner == proxy {
            commands.entity(le).try_despawn();
        }
    }
    if let Ok(mut ec) = commands.get_entity(proxy) {
        ec.remove::<(Beamer, NetAimTarget)>();
    }
}

/// CLIENT: sweep each streamed aim line exactly as the host's Beamer does — track the
/// locked astronaut until the final BEAMER_LOCK_SECS, then hold — and retire it when the
/// charge runs out (the host fires at that moment; the railbolt arrives on its own event).
pub fn drive_net_aim_lines(
    mut commands: Commands,
    time: Res<Time>,
    mine: Res<MyPlayerId>,
    q_local: Query<&Transform, (With<crate::player::LocalPlayer>, Without<Enemy>)>,
    q_mates: Query<(&PlayerId, &Transform), (With<crate::remote::RemoteAstronaut>, Without<Enemy>)>,
    mut q: Query<(Entity, &Enemy, &mut Beamer, &NetAimTarget, &Transform, Option<&crate::bestiary::EnemyVis>)>,
    lines: Query<(Entity, &AimLine)>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (proxy, e, mut b, target, tf, vis) in &mut q {
        b.charging -= dt;
        if b.charging <= 0.0 {
            end_aim_line(&mut commands, proxy, &lines);
            continue;
        }
        // A Beamer Prime LEADS its mark, which no client can re-derive from where the mark
        // stands: its aim comes over the enemy-state lane, eased between records.
        if let Some(vis) = vis.filter(|_| e.kind == crate::content::enemies::EnemyKind::BeamerPrime) {
            let want = (vis.heading - e.dir * vis.heading.dot(e.dir)).normalize_or_zero();
            if want != Vec3::ZERO {
                b.aim = if b.aim == Vec3::ZERO { want } else { crate::bestiary::turn_toward(b.aim, want, e.dir, 6.0 * dt) };
            }
            continue;
        }
        if b.charging <= BEAMER_LOCK_SECS && b.aim != Vec3::ZERO {
            continue; // locked: the line holds while the shot comes
        }
        // Where the mark is drawn on THIS screen: our own predicted body, or a teammate.
        let pos = if mine.0 == Some(target.0) {
            q_local.single().ok().map(|t| t.translation)
        } else {
            q_mates.iter().find(|(pid, _)| pid.0 == target.0).map(|(_, t)| t.translation)
        };
        let Some(pos) = pos else { continue };
        let v = pos - tf.translation;
        let vt = (v - e.dir * v.dot(e.dir)).normalize_or_zero();
        if vt != Vec3::ZERO {
            b.aim = vt;
        }
    }
}

/// Wire identity for a pickup, mirroring NetId for enemies.
#[derive(Component, Clone, Copy)]
pub struct PickupNetId(pub u16);

#[derive(Resource, Default)]
pub struct PickupIds {
    next: u16,
    /// They have been all the way round once (a long evening): the next one may be taken.
    round: bool,
}

impl PickupIds {
    /// A number nobody carries (L45). 0 is nobody's.
    fn hand_out(&mut self, taken: impl Fn(u16) -> bool) -> u16 {
        loop {
            self.next = self.next.wrapping_add(1);
            if self.next == 0 {
                (self.next, self.round) = (1, true);
            }
            if !self.round || !taken(self.next) {
                return self.next;
            }
        }
    }
}

/// CLIENT: the loot that lies here, by its wire id.
#[derive(Resource, Default)]
pub struct NetPickupIndex {
    here: HashMap<u16, Entity>,
    /// Gone before it came: the lane is reliable but keeps no order, and a newcomer is told of
    /// everything at once while the squad goes on picking it up. Without these a piece whose end
    /// overtook its beginning would lie there for ever. The last few are enough.
    gone: VecDeque<u16>,
}

impl NetPickupIndex {
    fn clear(&mut self) {
        self.here.clear();
        self.gone.clear();
    }
    fn missed(&mut self, id: u16) {
        self.gone.push_back(id);
        if self.gone.len() > 128 {
            self.gone.pop_front();
        }
    }
    /// Its end is known already.
    fn over(&mut self, id: u16) -> bool {
        let at = self.gone.iter().position(|g| *g == id);
        at.is_some_and(|i| self.gone.remove(i).is_some())
    }
}

/// How a piece of loot is told to a joiner.
fn announce(id: u16, p: &Pickup) -> PickupEvent {
    let (kind, value) = match p.kind {
        PickupKind::Xp(v) => (0u8, v.to_bits()),
        PickupKind::Gold(g) => (1, g as u32),
        PickupKind::Silver(v) => (2, v as u32),
        PickupKind::Food => (3, 0),
        PickupKind::Powerup(k) => (
            4,
            match k {
                crate::run::PowerupKind::Damage2x => 1,
                crate::run::PowerupKind::Magnet => 2,
                crate::run::PowerupKind::Speed => 3,
            },
        ),
    };
    PickupEvent::Spawn { id, kind, value, dir: p.dir.to_array(), bob: p.bob }
}

/// HOST: announce every pickup spawn and despawn, and to somebody who has only now set foot
/// here everything that lies about (M25).
///
/// Only the two endpoints cross the wire: an idle pickup's transform is a pure function of
/// (dir, time, bob), and the fly-to-collector phase is derived locally, so a client can draw
/// the entire life of a gem from these two events. `gem_merge` needs no special case — it
/// reads as N despawns plus one spawn, which is exactly what it is.
fn stream_pickups(
    mut commands: Commands,
    mut ids: ResMut<PickupIds>,
    fresh: Query<(Entity, &Pickup), Without<PickupNetId>>,
    mut known: Local<HashMap<Entity, u16>>,
    live: Query<(Entity, &PickupNetId)>,
    mut withdrawn: RemovedComponents<crate::pickups::HorizonBound>,
    settled: Query<(&PickupNetId, &Pickup), Without<crate::pickups::HorizonBound>>,
    called: Query<(&PickupNetId, &crate::pickups::HorizonBound), Changed<crate::pickups::HorizonBound>>,
    lying: Query<(&PickupNetId, &Pickup, Option<&crate::pickups::HorizonBound>)>,
    mut arrived: MessageReader<crate::net::Arrived>,
    mut out: MessageWriter<ToClients<PickupEventMsg>>,
) {
    for crate::net::Arrived(client) in arrived.read() {
        let mut all: Vec<PickupEvent> = Vec::new();
        for (id, p, hb) in &lying {
            all.push(announce(id.0, p));
            all.extend(hb.map(|hb| PickupEvent::Horizon { id: id.0, owner: hb.0 }));
        }
        // (a piece and the call it follows stay together: a few to a packet)
        for some in all.chunks(48) {
            out.write(ToClients { targets: SendTargets::Single(ClientId::Client(*client)), message: PickupEventMsg { events: some.to_vec() } });
        }
    }

    let mut events: Vec<PickupEvent> = Vec::new();
    // Tome of the Horizon: the one flight a client cannot work out for itself. A withdrawn
    // call first (a gem collected or merged is despawned, fails the lookup and goes out as
    // a Despawn below), then new calls — Changed, so a gem re-called by someone else after
    // it settled is announced again.
    for e in withdrawn.read() {
        if let Ok((id, p)) = settled.get(e) {
            events.push(PickupEvent::HorizonSettle { id: id.0, dir: p.dir.to_array() });
        }
    }
    for (id, hb) in &called {
        events.push(PickupEvent::Horizon { id: id.0, owner: hb.0 });
    }

    // Same deferred-command trap as enemy ids: whoever is asked whether he is still there must
    // ACTUALLY carry the component by now, or a despawn is announced for a pickup that is merely
    // waiting for its insert to flush.
    let mut now: HashMap<Entity, u16> = live.iter().map(|(e, n)| (e, n.0)).collect();
    for (e, id) in known.iter() {
        if !now.contains_key(e) {
            events.push(PickupEvent::Despawn { id: *id });
        }
    }
    // What is announced here is asked after from the next frame on (its insert has gone through
    // by then). It used to be known only once it was seen carrying its number, and whatever was
    // gone again before that lay on a joiner's screen until the end of the stage (L34).
    let new: Vec<(Entity, u16)> = fresh
        .iter()
        .map(|(e, p)| {
            let id = ids.hand_out(|id| now.values().any(|n| *n == id));
            // try_insert: the same stage-change race as `assign_net_ids`
            commands.entity(e).try_insert(PickupNetId(id));
            events.push(announce(id, p));
            (e, id)
        })
        .collect();
    now.extend(new);
    *known = now;

    if !events.is_empty() {
        out.write(ToClients { targets: SendTargets::CLIENTS_ONLY, message: PickupEventMsg { events } });
    }
}

/// CLIENT: draw the loot. Visual only — collection and XP are the host's, and arrive as
/// grants, so these carry no gameplay value the client could double-count.
fn receive_pickups(
    mut commands: Commands,
    mut msgs: MessageReader<PickupEventMsg>,
    mut index: ResMut<NetPickupIndex>,
    mut q_pickups: Query<&mut Pickup>,
    assets: Option<Res<PickupAssets>>,
    planet: Option<Res<CurrentPlanet>>,
) {
    let (Some(assets), Some(planet)) = (assets, planet) else { return };
    let mut caught = 0;
    for m in msgs.read() {
        for ev in &m.events {
            match *ev {
                PickupEvent::Spawn { id, kind, value, dir, bob } => {
                    if index.here.contains_key(&id) || index.over(id) {
                        continue;
                    }
                    let dir = Vec3::from(dir);
                    let k = match kind {
                        0 => PickupKind::Xp(f32::from_bits(value)),
                        1 => PickupKind::Gold(value as u64),
                        2 => PickupKind::Silver(value as u64),
                        3 => PickupKind::Food,
                        _ => PickupKind::Powerup(match value {
                            1 => crate::run::PowerupKind::Damage2x,
                            2 => crate::run::PowerupKind::Magnet,
                            _ => crate::run::PowerupKind::Speed,
                        }),
                    };
                    let (mesh, mat, scale) = assets.look(k);
                    let e = commands
                        .spawn((
                            Pickup::new(k, dir, bob),
                            PickupNetId(id),
                            Mesh3d(mesh),
                            MeshMaterial3d(mat),
                            Transform::from_translation(planet.surface_point(dir) + dir * 0.35)
                                .with_scale(Vec3::splat(scale)),
                            crate::planet::StageScoped,
                        ))
                        .id();
                    index.here.insert(id, e);
                }
                PickupEvent::Despawn { id } => {
                    let Some(e) = index.here.remove(&id) else {
                        index.missed(id);
                        continue;
                    };
                    // somebody caught it (or the host merged it into its neighbour)
                    if let Ok(p) = q_pickups.get(e) {
                        if p.flying {
                            caught += 1;
                            crate::pickups::got(&mut commands, p.kind, p.was, p.was.normalize_or(p.dir), caught);
                        }
                    }
                    // tolerate an entity despawn_stage already reaped
                    if let Ok(mut ec) = commands.get_entity(e) {
                        ec.despawn();
                    }
                }
                PickupEvent::Horizon { id, owner } => {
                    // `animate_net_pickups` flies it home to that astronaut from here on. (Queued
                    // behind its spawn: a newcomer hears of both in one packet.)
                    let Some(&e) = index.here.get(&id) else { continue };
                    commands.entity(e).queue_silenced(move |mut e: EntityWorldMut| {
                        if let Some(mut p) = e.get_mut::<Pickup>() {
                            p.call_home();
                        }
                        e.insert(crate::pickups::HorizonBound(owner));
                    });
                }
                PickupEvent::HorizonSettle { id, dir } => {
                    let Some(&e) = index.here.get(&id) else { continue };
                    if let Ok(mut p) = q_pickups.get_mut(e) {
                        p.settle(Vec3::from(dir));
                        commands.entity(e).remove::<crate::pickups::HorizonBound>();
                    }
                }
            }
        }
    }
}

/// CLIENT: bob and spin streamed loot, and fly it toward whoever is close.
///
/// Purely cosmetic — collection and the XP grant belong to the host, and `pickup_update` is
/// gated off here. Without this a joiner's gems would hang motionless in the air and then
/// blink out when the host collected them.
#[allow(clippy::type_complexity)]
fn animate_net_pickups(
    mut commands: Commands,
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    q_players: Query<(&crate::run::PlayerState, &Transform), (With<Player>, Without<Pickup>)>,
    friends: Query<(&crate::echo::Echo, &Transform), Without<Pickup>>,
    bodies: Query<
        (&PlayerId, &Transform, Option<&crate::run::PlayerState>, Option<&crate::net::PlayerVitals>),
        (Or<(With<Player>, With<crate::remote::RemoteAstronaut>)>, Without<Pickup>),
    >,
    mut q: Query<(Entity, &mut Pickup, &mut Transform, Option<&crate::pickups::HorizonBound>), Without<Player>>,
) {
    let Some(planet) = planet else { return };
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let t_now = time.elapsed_secs();
    let men = q_players.iter().map(|(ps, tf)| (ps, tf, ps.pickup_range()));
    let attractors: Vec<(Vec3, f32)> = men
        .chain(friends.iter().map(|(echo, tf)| (&echo.sheet, tf, echo.pull)))
        .filter(|(ps, ..)| !ps.dead)
        .map(|(_, tf, range)| (tf.translation, range))
        .collect();

    for (e, mut p, mut tf, called) in &mut q {
        // Called home over the horizon (the host announced it): the host's own flight
        // (`Pickup::fly_home`, then the magnet) to whichever astronaut called it — ours or a
        // teammate's. The host's despawn ends it, or its HorizonSettle withdraws it.
        let caller = called.and_then(|hb| bodies.iter().find(|(id, ..)| id.0 == hb.0));
        if let Some((_, body, ps, vitals)) = caller {
            if ps.is_some_and(|ps| ps.dead) || vitals.is_some_and(|v| v.down) {
                // The host drops a call whose caller went down; stop here rather than fly
                // to a body the gem will never reach (its HorizonSettle puts it exactly).
                let dir = p.dir;
                p.settle(dir);
                commands.entity(e).remove::<crate::pickups::HorizonBound>();
                continue;
            }
            let body = body.translation;
            tf.translation = if p.arc {
                p.fly_home(body.normalize_or_zero(), dt, &planet)
            } else {
                p.magnet_step(tf.translation, body, dt)
            };
            continue;
        }
        let near = attractors
            .iter()
            .filter(|(pos, range)| !p.popping() && tf.translation.distance(*pos) < *range)
            .min_by(|a, b| {
                tf.translation
                    .distance(a.0)
                    .total_cmp(&tf.translation.distance(b.0))
            })
            .map(|(pos, _)| *pos);
        if let Some(pos) = near {
            p.pull();
            tf.translation = p.magnet_step(tf.translation, pos, dt);
        } else {
            (tf.translation, tf.rotation) = p.rest(&planet, t_now, dt);
        }
    }
}

/// CLIENT: rebuild the world when the host moves to the next planet.
///
/// `director::stage_transition` never runs its course on a client: whoever has his hand on the
/// way out, it is the host who takes the squad through it (`interact::resolve_uses`). So without
/// this the joiner keeps the entire previous planet (terrain, rocks, chests, shrines) while its
/// HUD describes the new one, and every streamed enemy decodes against the wrong planet radius.
/// The same rebuild covers a world built from any seed other than the host's (see
/// `RunSync::built_for`).
///
/// This deliberately mirrors only the TEARDOWN+REBUILD half of stage_transition. A run that is
/// won ends by `RunOverMsg` (`net::receive_run_over`).
#[allow(clippy::too_many_arguments)]
fn client_stage_transition(
    mut commands: Commands,
    mut sync: ResMut<crate::net::RunSync>,
    mut run: ResMut<crate::run::RunState>,
    save: Res<crate::save::MetaSave>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut game_rng: ResMut<crate::run::GameRng>,
    mut table: crate::interact::Table,
    mut indices: (ResMut<NetEnemyIndex>, ResMut<NetBossIndex>, ResMut<NetPickupIndex>),
    scoped: Query<Entity, With<crate::planet::StageScoped>>,
    mine: Query<&crate::run::PlayerState, With<crate::player::LocalPlayer>>,
    my_id: Res<MyPlayerId>,
    mut banners: MessageWriter<crate::messages::BannerMsg>,
    curtain: Option<ResMut<crate::curtain::Curtain>>,
) {
    let Some(stage) = sync.pending_stage.take() else { return };
    // the host is there already: a cut, not a curtain
    if let Some(mut c) = curtain {
        c.slam();
    }

    // Carry our build across, exactly as the host carries every player's — but only into
    // the next stage of the SAME run. A world from another seed means another run, and a
    // sheet from it (levels, gold, items) must not come along.
    let same_run = sync.built_for.map(|(seed, _)| seed) == Some(run.run_seed);
    let mut carried = if same_run { mine.single().ok().cloned() } else { None };
    // the host rejoins everyone left down through the teleporter (§11) — so do we, rather
    // than wear the old Beacon until its vitals catch up
    if let Some(ps) = carried.as_mut() {
        ps.rejoin();
    }
    sync.built_for = Some((run.run_seed, stage));
    // his own business with a world: a new microwave
    run.microwave_used = false;
    // (and with a run: what the squad had done in it before he came is not his)
    if !same_run {
        run.joined(&save);
    }

    // Tear the old stage down. This eats our astronaut and every streamed proxy too —
    // they are all StageScoped — so the id maps must be cleared or `receive_*` would
    // refuse to respawn those ids for the rest of the run.
    for e in &scoped {
        // (one of them may hang on another, and be gone with it)
        commands.entity(e).try_despawn();
    }
    indices.0 .0.clear();
    indices.1 .0.clear();
    indices.2.clear();

    let stage_seed = run.run_seed.wrapping_add(stage as u64);
    game_rng.reseed(stage_seed);
    let planet = CurrentPlanet::from_kind(run.planet());
    let (props, rails) = crate::planet::spawn_stage(&mut commands, &planet, stage_seed);
    // (what the Shady Guys have under their coats is meant for him: his luck, his discount)
    let buyer = carried.clone().unwrap_or_else(|| crate::run::PlayerState::new(run.character, &save));
    crate::player::spawn_player(
        &mut commands,
        &mut meshes,
        &mut materials,
        &planet,
        &run,
        &save,
        // our own slot's drop point — where the host re-seats our server-side body
        my_id.0.unwrap_or(0),
        carried.as_ref().map(|p| p.character).unwrap_or(run.character),
        true,
        carried,
    );
    crate::interact::spawn_interactables(
        &mut commands,
        &planet,
        &run,
        &buyer,
        &save,
        &rails,
        &props,
        Vec3::Y,
    );
    commands.insert_resource(props);
    commands.insert_resource(rails);
    commands.insert_resource(planet);
    table.step_back();
    banners.write(crate::messages::BannerMsg(format!(
        "STAGE {} — {}",
        stage + 1,
        run.planet().def().name
    )));
    info!("NET client rebuilt world for stage {stage}");
    crate::playlog::line(format!("NET client rebuilt world for stage {stage}"));
}

fn boss_code(k: BossKind) -> u8 {
    match k {
        BossKind::CraterpillarJr => 0,
        BossKind::RoverGoneWrong => 1,
        BossKind::Craterpillar => 2,
        BossKind::Anubot => 3,
    }
}
fn boss_from_code(c: u8) -> BossKind {
    match c {
        1 => BossKind::RoverGoneWrong,
        2 => BossKind::Craterpillar,
        3 => BossKind::Anubot,
        _ => BossKind::CraterpillarJr,
    }
}

/// HOST: broadcast every boss to every client, never interest-culled — the HUD edge marker
/// must point at a boss from the far side of the planet. CLIENTS_ONLY so the host does not
/// receive its own snapshot back on top of the authoritative fight.
fn stream_bosses(
    time: Res<Time>,
    mut acc: Local<f32>,
    q: Query<(&Enemy, &NetId, &Boss, Option<&AnubotBeam>)>,
    mut out: MessageWriter<ToClients<BossSnapMsg>>,
) {
    *acc += time.delta_secs();
    if *acc < 1.0 / 20.0 {
        return;
    }
    *acc = 0.0;
    let bosses: Vec<BossRec> = q
        .iter()
        .map(|(e, nid, b, beam)| BossRec {
            id: nid.0,
            kind: boss_code(b.kind),
            dir: [e.dir.x, e.dir.y, e.dir.z],
            hp_frac: if e.max_hp > 0.0 { (e.hp / e.max_hp).clamp(0.0, 1.0) } else { 0.0 },
            phase: b.phase,
            beam_angle: beam.map(|x| x.angle).unwrap_or(0.0),
            beam_state: beam.map(|x| x.state).unwrap_or(0),
        })
        .collect();
    // Sent even when empty: an empty list is how a client learns the boss died.
    out.write(ToClients { targets: SendTargets::CLIENTS_ONLY, message: BossSnapMsg { bosses } });
}

/// CLIENT: reconcile boss proxies. The proxy carries `Enemy` with max_hp = 1.0 and
/// hp = the streamed fraction, which is exactly what the boss bar divides.
fn receive_bosses(
    mut commands: Commands,
    mut msgs: MessageReader<BossSnapMsg>,
    mut index: ResMut<NetBossIndex>,
    mut meshes: ResMut<Assets<Mesh>>,
    assets: Option<Res<EnemyAssets>>,
    planet: Option<Res<CurrentPlanet>>,
    time: Res<Time>,
    mut q: Query<(&mut Enemy, &mut Boss, &mut NetBoss, Option<&mut AnubotBeam>)>,
    looks: Query<(&Transform, &Mesh3d, &MeshMaterial3d<crate::horde::HordeMat>, &bevy::mesh::MeshTag), With<NetBoss>>,
    mut gone_msgs: MessageWriter<crate::orbit::Gone>,
) {
    let (Some(assets), Some(planet)) = (assets, planet) else { return };
    let now = time.elapsed_secs();

    for m in msgs.read() {
        let mut seen: HashSet<u16> = HashSet::new();
        for r in &m.bosses {
            seen.insert(r.id);
            let dir = Vec3::from(r.dir);
            let kind = boss_from_code(r.kind);
            if let Some(ent) = index.0.get(&r.id).copied() {
                if let Ok((mut e, mut b, mut nb, beam)) = q.get_mut(ent) {
                    nb.target = dir;
                    nb.last_seen = now;
                    // nobody streams a boss's hits: losing health is how a joiner sees one
                    if r.hp_frac < e.hp && now > nb.told {
                        e.flash = 1.0;
                    }
                    e.hp = r.hp_frac;
                    b.phase = r.phase;
                    if let Some(mut beam) = beam {
                        // A new state restarts the local timer the charge-up pose reads;
                        // the angle is re-anchored every snapshot and spun in between by
                        // drive_boss_proxies with the host's own sweep speeds.
                        if beam.state != r.beam_state {
                            beam.state = r.beam_state;
                            beam.timer = AnubotBeam::state_secs(r.beam_state, r.phase);
                        }
                        beam.angle = r.beam_angle;
                    }
                }
                continue;
            }
            // Mesh comes from BossKind, NOT Enemy.kind: spawn_boss hardcodes Enemy.kind to
            // Bruiser and selects the real look from BossKind, so trusting the crowd path
            // here would draw THE CRATERPILLAR as a grunt.
            let def = kind.def();
            let pos = planet.surface_point(dir) + dir * def.scale * 0.8;
            let ent = commands
                .spawn((
                    Enemy {
                        kind: crate::content::enemies::EnemyKind::Bruiser,
                        dir,
                        hover: 0.0,
                        speed: def.speed,
                        damage: 0.0,
                        xp: 0.0,
                        hp: r.hp_frac,
                        max_hp: 1.0,
                        elite: true,
                        contact_cd: 0.0,
                        slow: 0.0,
                        knock: Vec3::ZERO,
                        flash: 0.0,
                        scale: def.scale,
                        wobble: 0.0,
                        stride: 0.0,
                    },
                    // INERT timers: 0.0 would make `boss_attacks` fire every frame on the client.
                    // The host owns attack scheduling; the proxy only wears the marker.
                    Boss { kind, attack_timer: f32::INFINITY, burst_timer: f32::INFINITY, phase: r.phase },
                    NetBoss { target: dir, shown: dir, speed: 0.0, last_seen: now, told: 0.0 },
                    NetId(r.id),
                    crate::horde::body(assets.boss_meshes[&kind].clone(), assets.horde_mat.clone()),
                    Transform::from_translation(pos).with_scale(Vec3::splat(def.scale)),
                    crate::planet::StageScoped,
                ))
                .id();
            // THE WORM'S BODY COSTS NOTHING ON THE WIRE. Segments carry no Enemy, no Boss
            // and are not in the spatial hash - they are pure decoration placed from the
            // head's trail. So the client grows its own body: attach a CraterpillarHead to
            // the proxy, spawn the 12 segments, and the existing `craterpillar_update`
            // (which needs only those two components) animates them exactly as on the host.
            if kind == BossKind::Craterpillar {
                commands
                    .entity(ent)
                    .insert(CraterpillarHead { trail: std::collections::VecDeque::new() });
                for i in 0..WORM_SEGMENTS {
                    let seg_scale = def.scale * (0.85 - 0.03 * i as f32).max(0.4);
                    commands.spawn((
                        CraterpillarSegment {
                            head: ent,
                            idx: i,
                            damage: 0.0, // visual only - the host resolves contact damage
                            scale: seg_scale,
                        },
                        crate::horde::body(assets.bead_meshes[i].clone(), assets.horde_mat.clone()),
                        Transform::from_translation(pos).with_scale(Vec3::splat(seg_scale)),
                        crate::planet::StageScoped,
                    ));
                }
            }
            // THE VERDICT BEAM rides the boss record (angle + state), not the hazard lane:
            // it is continuous, and a proxy wearing a real AnubotBeam gets the shared pose
            // (horde::act) and light (anubot_beam_visuals) for free.
            if kind == BossKind::Anubot {
                commands.entity(ent).insert(AnubotBeam {
                    angle: r.beam_angle,
                    state: r.beam_state,
                    timer: AnubotBeam::state_secs(r.beam_state, r.phase),
                });
                crate::enemies::spawn_anubot_beam_vis(&mut commands, &mut meshes, &assets, &planet, ent);
            }
            index.0.insert(r.id, ent);
            info!("NET boss proxy spawned: {:?} (id {})", kind, r.id);
        }
        let gone: Vec<u16> = index.0.keys().copied().filter(|k| !seen.contains(k)).collect();
        for id in gone {
            if let Some(ent) = index.0.remove(&id) {
                // a boss is never culled, so one that stopped arriving is one that died
                if let (Ok((tf, mesh, mat, tag)), Ok((_, b, ..))) = (looks.get(ent), q.get(ent)) {
                    let def = b.kind.def();
                    gone_msgs.write(crate::orbit::Gone {
                        mesh: mesh.0.clone(),
                        mat: mat.0.clone(),
                        tag: tag.clone(),
                        pos: tf.translation,
                        scale: def.scale,
                        way: Vec3::ZERO,
                        heft: if def.is_stage_boss { crate::orbit::Heft::Boss } else { crate::orbit::Heft::Elite },
                        crit: false,
                        tint: Vec3::ZERO,
                        body: crate::bits::lin(def.color),
                        wait: 0.0,
                        net: None,
                    });
                }
                if let Ok(mut ec) = commands.get_entity(ent) {
                    ec.despawn();
                }
            }
        }
    }
}

/// Everyone a joiner's streamed enemies may be after: our own predicted astronaut, and the
/// replicated teammates. (Facing is derived, not sent: an enemy looks at the nearest of them.)
fn quarry<'a>(
    planet: &CurrentPlanet,
    here: impl Iterator<Item = (&'a Player, &'a Transform)>,
    there: impl Iterator<Item = &'a crate::remote::RemoteAstronaut>,
) -> Vec<crate::player::AstronautSnap> {
    let snap = |dir, pos| crate::player::AstronautSnap { entity: Entity::PLACEHOLDER, dir, pos };
    here.map(|(p, tf)| snap(p.dir, tf.translation)).chain(there.map(|r| snap(r.dir, planet.surface_point(r.dir)))).collect()
}

/// CLIENT: ease boss proxies toward their streamed position, walk them there exactly as the
/// host's walk (`enemies::animate_crowd`), and keep Anubot's beam sweeping between snapshots.
pub fn drive_boss_proxies(
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    q_players: Query<(&Player, &Transform), Without<NetBoss>>,
    q_remote: Query<&crate::remote::RemoteAstronaut>,
    mut q: Query<(&mut Enemy, &mut NetBoss, &mut Transform, &Boss, Option<&mut AnubotBeam>)>,
) {
    let Some(planet) = planet else { return };
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let now = time.elapsed_secs();
    let k = 1.0 - (-NET_ENEMY_SMOOTH_RATE * dt).exp();
    let snaps = quarry(&planet, q_players.iter(), q_remote.iter());
    for (mut e, mut nb, mut tf, b, mut beam) in &mut q {
        if let Some(beam) = &mut beam {
            beam.angle = (beam.angle + AnubotBeam::spin(beam.state, b.phase) * dt) % std::f32::consts::TAU;
            beam.timer = (beam.timer - dt).max(0.0);
        }
        let prev = nb.shown;
        let ang = nb.shown.angle_between(nb.target);
        nb.shown = if ang * planet.radius > NET_ENEMY_SNAP_ARC {
            nb.target
        } else {
            sphere::step_toward(nb.shown, nb.target, ang * k)
        };
        e.dir = nb.shown;
        let inst = (nb.shown - prev).length() * planet.surface(nb.shown) / dt;
        nb.speed += (inst - nb.speed) * (1.0 - (-9.0 * dt).exp());
        e.flash = crate::enemies::fade(e.flash, dt);
        let after = crate::player::nearest_astronaut(e.dir, &snaps, planet.radius).map_or(Vec3::ZERO, |s| s.pos);
        let look = beam.map_or(after, |b| b.faces(e.dir, tf.translation, after));
        crate::enemies::animate_crowd(&mut e, &mut tf, &planet, look, nb.speed, dt, now);
    }
}

fn planet_index(planet: &CurrentPlanet) -> usize {
    use crate::content::planets::PlanetKind;
    match planet.kind {
        PlanetKind::Moon => 0,
        PlanetKind::Mars => 1,
        _ => 2,
    }
}

/// Explicit discriminants rather than a derived index: this is a WIRE format, so the
/// mapping must not silently shift if the enum is ever reordered.
pub fn kind_code(k: EnemyKind) -> u8 {
    match k {
        EnemyKind::Shambler => 0,
        EnemyKind::Sprinter => 1,
        EnemyKind::Bruiser => 2,
        EnemyKind::Spitter => 3,
        EnemyKind::Ufo => 4,
        EnemyKind::Burrower => 5,
        EnemyKind::Beamer => 6,
        EnemyKind::Lobber => 7,
        EnemyKind::Ghost => 8,
        // ---- appended (P08): never reorder ----
        EnemyKind::Rollo => 9,
        EnemyKind::Trencher => 10,
        EnemyKind::AegisDrone => 11,
        EnemyKind::Sunskimmer => 12,
        EnemyKind::BeaconTick => 13,
        EnemyKind::Mimic => 14,
        EnemyKind::BeamerPrime => 15,
        // ---- appended (P11): `neighbours.rs` ----
        EnemyKind::Splitshroom => 16,
        EnemyKind::ChorusNode => 17,
        EnemyKind::OrbiterWisp => 18,
        EnemyKind::Graviton => 19,
        EnemyKind::Tidewalker => 20,
        EnemyKind::StaticHerald => 21,
        EnemyKind::GlowsporeHorror => 22,
    }
}
pub fn kind_from_code(c: u8) -> EnemyKind {
    match c {
        1 => EnemyKind::Sprinter,
        2 => EnemyKind::Bruiser,
        3 => EnemyKind::Spitter,
        4 => EnemyKind::Ufo,
        5 => EnemyKind::Burrower,
        6 => EnemyKind::Beamer,
        7 => EnemyKind::Lobber,
        8 => EnemyKind::Ghost,
        9 => EnemyKind::Rollo,
        10 => EnemyKind::Trencher,
        11 => EnemyKind::AegisDrone,
        12 => EnemyKind::Sunskimmer,
        13 => EnemyKind::BeaconTick,
        14 => EnemyKind::Mimic,
        15 => EnemyKind::BeamerPrime,
        16 => EnemyKind::Splitshroom,
        17 => EnemyKind::ChorusNode,
        18 => EnemyKind::OrbiterWisp,
        19 => EnemyKind::Graviton,
        20 => EnemyKind::Tidewalker,
        21 => EnemyKind::StaticHerald,
        22 => EnemyKind::GlowsporeHorror,
        _ => EnemyKind::Shambler,
    }
}

/// CLIENT: apply snapshots — spawn proxies for descriptors, retarget for updates, drop for
/// despawns. Proxies get an `Enemy` component so they can reuse the real animator, but they
/// are never simulated: no system that damages, steers or scores them runs on a client.
#[allow(clippy::too_many_arguments)]
fn receive_enemies(
    mut commands: Commands,
    mut msgs: MessageReader<EnemySnapMsg>,
    mut index: ResMut<NetEnemyIndex>,
    mut stats: ResMut<NetEnemyStats>,
    assets: Option<Res<EnemyAssets>>,
    planet: Option<Res<CurrentPlanet>>,
    time: Res<Time>,
    mut q: Query<(&mut Enemy, &mut NetEnemy, Option<&crate::affixes::Affixes>)>,
    bodies: Query<(&Transform, &Mesh3d, &MeshMaterial3d<crate::horde::HordeMat>, &bevy::mesh::MeshTag), With<NetEnemy>>,
    mut gone: MessageWriter<crate::orbit::Gone>,
) {
    let (Some(assets), Some(planet)) = (assets, planet) else { return };
    let now = time.elapsed_secs();
    // Built in this very run: their entities are only queued, so nothing can be asked of them yet.
    let mut fresh: HashSet<u16> = HashSet::new();

    for m in msgs.read() {
        // Overtaken on the way here (this lane keeps no order): what it says about the living is
        // out of date, and one it describes may already be dead. Only its dead still count. Not
        // more than half a second's worth, so another host's lower numbers cannot look like this.
        let overtaken = (1..=NET_ENEMY_HZ as u16 / 2).contains(&stats.last_seq.wrapping_sub(m.seq));
        stats.chunks += 1;
        stats.bytes += m.data.len() as u32 + 29;
        if m.chunk == 0 && !overtaken {
            let gap = m.seq.wrapping_sub(stats.last_seq);
            if stats.last_seq != 0 && gap > 1 {
                stats.seq_gaps += 1;
            }
            stats.last_seq = m.seq;
        }

        let anchor = Vec3::from(m.anchor);
        let (tan, bit) = sphere::tangent_frame(anchor);
        let decode = |qu: u16, qv: u16| -> Vec3 {
            let (u, v) = (dequantize(qu), dequantize(qv));
            let s = (u * u + v * v).sqrt();
            if s < 1e-4 {
                return anchor;
            }
            let heading = (tan * (u / s) + bit * (v / s)).normalize_or_zero();
            // offset_dir is the exact inverse of the encode, so decoding reuses the same
            // tested great-circle math rather than a second implementation of it.
            sphere::offset_dir(anchor, heading, s, planet.radius)
        };

        let mut off = 0usize;
        let d = &m.data;

        for _ in 0..m.n_spawn {
            if off + SPAWN_RECORD_BYTES > d.len() {
                break;
            }
            let idw = u16::from_le_bytes([d[off], d[off + 1]]);
            let id = idw & ID_MASK;
            let elite = idw & FLAG_BIT != 0;
            if elite && off + SPAWN_RECORD_BYTES + 1 > d.len() {
                break;
            }
            let kind = kind_from_code(d[off + 2]);
            let scale = 0.70 + (d[off + 3] as f32 / 255.0) * 2.55;
            let dir = decode(
                u16::from_le_bytes([d[off + 4], d[off + 5]]),
                u16::from_le_bytes([d[off + 6], d[off + 7]]),
            );
            // an elite's Glitched affixes (P10) trail its descriptor
            let affixes = if elite { crate::content::enemies::AffixSet(d[off + SPAWN_RECORD_BYTES]) } else { Default::default() };
            off += SPAWN_RECORD_BYTES + usize::from(elite);
            stats.records += 1;
            if overtaken || fresh.contains(&id) {
                continue;
            }

            if let Some(&known) = index.0.get(&id) {
                if let Ok((mut en, mut ne, worn)) = q.get_mut(known) {
                    if (en.kind, en.elite, worn.map_or(0, |a| a.0 .0)) == (kind, elite, affixes.0) {
                        // told again, in case the first time was lost: this is where it is now
                        ne.target = dir;
                        ne.last_seen = now;
                        en.scale = scale;
                        continue;
                    }
                }
                // another enemy has its number by now, and nobody told us that the first one went
                if let Ok(mut ec) = commands.get_entity(known) {
                    ec.despawn();
                }
            }
            fresh.insert(id);
            let def = kind.def();
            let e = commands
                .spawn((
                    Enemy {
                        kind,
                        dir,
                        hover: def.hover,
                        speed: def.speed,
                        damage: 0.0, // proxies never damage anyone — the host owns combat
                        xp: 0.0,
                        hp: 1.0,
                        max_hp: 1.0,
                        elite,
                        contact_cd: 0.0,
                        slow: 0.0,
                        knock: Vec3::ZERO,
                        flash: 0.0,
                        scale,
                        // hashed from the id: pure jitter, never worth a wire byte
                        wobble: (id as f32 * 0.618_034 * std::f32::consts::TAU) % std::f32::consts::TAU,
                        stride: 0.0,
                    },
                    NetEnemy { target: dir, shown: dir, speed: 0.0, last_seen: now, told: 0.0 },
                    NetId(id),
                    crate::horde::body(assets.meshes[&kind].clone(), assets.mats[&kind].clone()),
                    Transform::from_translation(planet.surface_point(dir)).with_scale(Vec3::splat(scale)),
                    crate::planet::StageScoped,
                ))
                .id();
            if crate::bestiary::has_vis(kind) {
                // the new kinds' look, filled in by the enemy-state lane
                commands.entity(e).insert(crate::bestiary::vis_bundle(dir));
            }
            // its aura from the first frame; a Warden/Meteoric look follows on the state lane
            crate::affixes::proxy_bundle(&mut commands.entity(e), affixes, dir);
            index.0.insert(id, e);
        }

        for _ in 0..m.n_update {
            if off + 6 > d.len() {
                break;
            }
            let idw = u16::from_le_bytes([d[off], d[off + 1]]);
            let id = idw & ID_MASK;
            let flash = idw & FLAG_BIT != 0;
            let dir = decode(
                u16::from_le_bytes([d[off + 2], d[off + 3]]),
                u16::from_le_bytes([d[off + 4], d[off + 5]]),
            );
            off += 6;
            stats.records += 1;
            if overtaken {
                continue;
            }
            if let Some(ent) = index.0.get(&id).copied() {
                if let Ok((mut en, mut ne, _)) = q.get_mut(ent) {
                    ne.target = dir;
                    ne.last_seen = now;
                    if flash && now > ne.told {
                        en.flash = 1.0;
                    }
                }
            }
        }

        for _ in 0..m.n_despawn {
            if off + 2 > d.len() {
                break;
            }
            let idw = u16::from_le_bytes([d[off], d[off + 1]]);
            let (id, killed) = (idw & ID_MASK, idw & FLAG_BIT != 0);
            off += 2;
            if let Some(ent) = index.0.remove(&id) {
                // killed, not merely out of sight: it leaves the planet here too. Which way and
                // by whose hand the wire does not say; `orbit::launch` asks the nearest astronaut.
                if let (true, Ok((en, ..)), Ok((tf, mesh, mat, tag))) = (killed, q.get(ent), bodies.get(ent)) {
                    gone.write(crate::orbit::Gone {
                        mesh: mesh.0.clone(),
                        mat: mat.0.clone(),
                        tag: tag.clone(),
                        pos: tf.translation,
                        scale: en.scale,
                        way: Vec3::ZERO,
                        heft: if en.elite { crate::orbit::Heft::Elite } else { crate::orbit::Heft::Crowd },
                        crit: false,
                        tint: Vec3::ZERO,
                        body: crate::bits::lin(en.kind.def().color),
                        wait: 0.0,
                        net: None,
                    });
                }
                if let Ok(mut ec) = commands.get_entity(ent) {
                    ec.despawn();
                }
            }
        }
    }
}

/// CLIENT: ease each proxy toward its last streamed position and animate it with the same
/// crowd animator the host uses, so a streamed horde is indistinguishable from a simulated
/// one. Also reaps proxies whose updates stopped arriving.
pub fn drive_proxies(
    mut commands: Commands,
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    mut index: ResMut<NetEnemyIndex>,
    q_players: Query<(&Player, &Transform), Without<NetEnemy>>,
    q_remote: Query<&crate::remote::RemoteAstronaut>,
    mut q: Query<(Entity, &NetId, &mut Enemy, &mut NetEnemy, &mut Transform)>,
) {
    let Some(planet) = planet else { return };
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let now = time.elapsed_secs();
    let k = 1.0 - (-NET_ENEMY_SMOOTH_RATE * dt).exp();

    let snaps = quarry(&planet, q_players.iter(), q_remote.iter());

    for (ent, nid, mut en, mut ne, mut tf) in &mut q {
        if now - ne.last_seen > NET_ENEMY_GRACE {
            index.0.remove(&nid.0);
            commands.entity(ent).despawn();
            continue;
        }

        let prev = ne.shown;
        let ang = ne.shown.angle_between(ne.target);
        ne.shown = if ang * planet.radius > NET_ENEMY_SNAP_ARC {
            ne.target
        } else {
            sphere::step_toward(ne.shown, ne.target, ang * k)
        };
        en.dir = ne.shown;

        // Speed for the gait, finite-differenced from the SMOOTHED position and measured
        // as a CHORD — the per-frame angle is tiny, and acos(dot) there quantizes toward
        // zero at f32 precision and would leave the horde sliding in an idle pose.
        let local_r = planet.surface(ne.shown);
        let inst = (ne.shown - prev).length() * local_r / dt;
        ne.speed += (inst - ne.speed) * (1.0 - (-9.0 * dt).exp());
        en.flash = crate::enemies::fade(en.flash, dt);

        let target_pos = crate::player::nearest_astronaut(en.dir, &snaps, planet.radius)
            .map(|s| s.pos)
            .unwrap_or(Vec3::ZERO);
        crate::enemies::animate_crowd(&mut en, &mut tf, &planet, target_pos, ne.speed, dt, now);
    }
}

/// --netlog: what actually crossed the wire, so the bandwidth budget stops being arithmetic.
pub fn log_stream_stats(
    time: Res<Time>,
    role: Res<NetRole>,
    mut stats: ResMut<NetEnemyStats>,
    residency: Res<ClientResidency>,
    proxies: Query<(), With<NetEnemy>>,
    local_sim: Query<(), (With<Enemy>, Without<NetEnemy>, Without<NetBoss>, Without<crate::interact::Pot>)>,
    enemies: Query<(), With<Enemy>>,
    breakdown: Query<(&Enemy, Option<&crate::interact::Pot>, Option<&crate::enemies::Boss>)>,
    anchors: Query<(&PlayerId, &Player)>,
    with_id: Query<(), (With<Enemy>, With<NetId>)>,
    builds: Query<(&PlayerId, &crate::run::PlayerState)>,
    // Bundled into one param: this diagnostic hit Bevy's 16-system-param cap.
    counts: (
        Query<(), With<crate::enemies::Boss>>,
        Query<(), With<CraterpillarSegment>>,
        Query<&Transform, With<CraterpillarSegment>>,
        Query<(), With<crate::pickups::Pickup>>,
        Query<&crate::run::PlayerState, With<crate::player::LocalPlayer>>,
        Query<(), Or<(With<crate::enemies::EnemyProjectile>, With<crate::enemies::Telegraph>)>>,
    ),
    planet: Option<Res<CurrentPlanet>>,
    mine: Res<MyPlayerId>,
    // What a joiner must SEE of the per-player and event state — the co-op parity lanes.
    parity: (
        Query<&Visibility, With<crate::enemies::AnubotBeamVis>>,
        Query<(), With<AimLine>>,
        Res<crate::events_world::DustStorm>,
        Res<crate::comet::Comet>,
        Query<(&PlayerId, Has<crate::events_world::InStorm>, &crate::net::NetComet, Option<&crate::net::NetHero>)>,
        // prediction error: our body vs the host's copy of it
        Query<&Player, With<crate::player::LocalPlayer>>,
        Query<(&PlayerId, &crate::net::NetTransform), Without<Player>>,
    ),
) {
    let (n_boss, n_segs, seg_pos, n_pick, my_ps, n_hazard) = &counts;
    let Some(planet) = planet else { return };
    let anchors: Vec<(u8, Vec3)> = anchors.iter().map(|(id, p)| (id.0, p.dir)).collect();
    let now = time.elapsed_secs();
    if now < stats.next_print {
        return;
    }
    stats.next_print = now + 1.0;
    let (beam_vis, aim_lines, storm, comet, per_player, local, copies) = &parity;
    let pred_err = local
        .iter()
        .next()
        .zip(mine.0)
        .and_then(|(p, id)| copies.iter().find(|(pid, _)| pid.0 == id).map(|(_, nt)| (p.dir, nt.dir)))
        .map(|(a, b)| sphere::arc_dist(a, b, planet.radius));
    let parity_line = format!(
        "pred_err={} beam_vis={}/{} aim_lines={} storm={}{} comet[me x{} {:.0}% fires={}] players[{}]",
        pred_err.map(|e| format!("{e:.2}m")).unwrap_or_else(|| "-".into()),
        beam_vis.iter().filter(|v| **v != Visibility::Hidden).count(),
        beam_vis.iter().count(),
        aim_lines.iter().count(),
        if storm.active { "on" } else { "off" },
        if storm.player_inside { "(me inside)" } else { "" },
        comet.count,
        comet.progress * 100.0,
        comet.fires,
        per_player
            .iter()
            .map(|(id, hidden, nc, hero)| format!(
                "p{}:{}{} comet{}/f{}",
                id.0,
                hero.map(|h| crate::net::hero_from_code(h.0).def().name).unwrap_or("?"),
                if hidden { " IN-STORM" } else { "" },
                nc.count,
                nc.fires
            ))
            .collect::<Vec<_>>()
            .join(" ")
    );
    match *role {
        NetRole::Host => {
            let resident: usize = residency.0.values().map(|s| s.len()).sum();
            // Break the total down, or "resident=8 of 97" is unreadable: most of that 97
            // is static pots, which never cross the wire at all.
            let mobile = breakdown.iter().filter(|(e, pot, boss)| {
                let _ = e;
                pot.is_none() && boss.is_none()
            }).count();
            let reach: Vec<String> = anchors
                .iter()
                .map(|(pid, dir)| {
                    let n = breakdown
                        .iter()
                        .filter(|(e, pot, boss)| {
                            pot.is_none()
                                && boss.is_none()
                                && sphere::arc_dist(e.dir, *dir, planet.radius) <= NET_ENEMY_INTEREST_IN[planet_index(&planet)]
                        })
                        .count();
                    format!("p{pid}:{n}")
                })
                .collect();
            info!(
                "NETENEMY[Host] total={} mobile={} bosses={} hazards={} pickups={} with_netid={} in_interest[{}] resident_sent={} builds[{}]",
                enemies.iter().count(),
                mobile,
                n_boss.iter().count(),
                n_hazard.iter().count(),
                n_pick.iter().count(),
                with_id.iter().count(),
                reach.join(" "),
                resident,
                builds
                    .iter()
                    .map(|(id, ps)| format!(
                        "p{}:lvl{} dmg{:.2} hp{:.0} weps{} spd{:.2}",
                        id.0,
                        ps.level,
                        ps.stats.damage,
                        ps.stats.max_hp,
                        ps.weapons.len(),
                        ps.stats.attack_speed
                    ))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            info!("NETPARITY[Host] {parity_line}");
        }
        NetRole::Client => {
            info!("NETPARITY[Client] {parity_line}");
            info!(
                "NETENEMY[Client] proxies={} local_sim={} bosses={} worm_segs={} worm_len={:.1}m hazards={} pickups={} lvl={} xp={:.0} hp={:.0} gold={} rx_records={}/s states={}/s affix_states={}/s chunks={}/s bytes={}/s ({:.1} KB/s) seq_gaps={} me={:?}",
                proxies.iter().count(),
                local_sim.iter().count(),
                n_boss.iter().count(),
                n_segs.iter().count(),
                // spread of the body: 12 stacked segments would read ~0
                {
                    let ps: Vec<Vec3> = seg_pos.iter().map(|t| t.translation).collect();
                    let mut d: f32 = 0.0;
                    for a in &ps {
                        for b in &ps {
                            d = d.max(a.distance(*b));
                        }
                    }
                    d
                },
                n_hazard.iter().count(),
                n_pick.iter().count(),
                my_ps.iter().next().map(|p| p.level).unwrap_or(0),
                my_ps.iter().next().map(|p| p.xp).unwrap_or(0.0),
                my_ps.iter().next().map(|p| p.hp).unwrap_or(0.0),
                my_ps.iter().next().map(|p| p.gold).unwrap_or(0),
                stats.records,
                stats.states,
                stats.affix_states,
                stats.chunks,
                stats.bytes,
                stats.bytes as f32 / 1024.0,
                stats.seq_gaps,
                mine.0
            );
            stats.records = 0;
            stats.states = 0;
            stats.affix_states = 0;
            stats.chunks = 0;
            stats.bytes = 0;
        }
        NetRole::Solo => {}
    }
}
