//! A guest's hands. What `interact` cannot settle on the machine it happens on crosses the wire
//! here: a joiner's `Use` goes up to the host, the host's `Deal`s come down to whoever they are
//! for, and the world a joiner stands in is made true of the `Ledger`, which rides in the run's
//! snapshot (`net::RunSnapMsg`). And his ears: what the host has to say to everybody
//! (`messages::Everybody`) reaches him here too. Nothing is decided here.

use crate::bestiary::MimicDisguise;
use crate::interact::{listed, ChargeShrine, Deal, InteractKind, Interactable, Ledger, Owed, Pot, Thing, Use};
use crate::fx::Shake;
use crate::messages::{BannerMsg, Everybody, Sfx, SfxAt};
use crate::net::{MyPlayerId, PeerSlots, RunSync, SessionState};
use crate::run::RunState;
use bevy::prelude::*;
use bevy_replicon::prelude::*;
use serde::{Deserialize, Serialize};

/// CLIENT -> HOST: he has put his hand on something the squad has between them (`interact::Use`).
#[derive(Message, Serialize, Deserialize, Clone, Copy, Debug)]
pub struct UseMsg {
    /// The world he stands in: (run generation, stage). A hand on the last one's way out is not
    /// to be taken for a hand on this one's.
    pub world: (u32, u8),
    pub thing: Thing,
    pub paid: u64,
}

/// HOST -> CLIENT: a `interact::Deal`, to the one it is for.
#[derive(Message, Serialize, Deserialize, Clone, Copy, Debug)]
pub struct DealMsg {
    pub run_gen: u32,
    pub what: Owed,
    pub from: u8,
}

/// CLIENT: whatever he lays a hand on goes to the host. The chest he has taken from is empty as
/// far as he can see, so its lid stays up while the word is on its way.
pub fn send_uses(mut uses: MessageReader<Use>, sync: Res<RunSync>, mut out: MessageWriter<UseMsg>, mut chests: Query<(&Thing, &mut Interactable), Without<MimicDisguise>>) {
    for u in uses.read() {
        let Some(world) = sync.world() else { continue };
        out.write(UseMsg { world, thing: u.thing, paid: u.paid });
        if let Some((_, mut it)) = chests.iter_mut().find(|(t, it)| **t == u.thing && it.kind == InteractKind::Chest) {
            it.used = true;
        }
    }
}

/// HOST: ...where it is the hand of whoever sits in that seat.
pub fn hear_uses(mut inbox: MessageReader<FromClient<UseMsg>>, slots: Res<PeerSlots>, session: Res<SessionState>, run: Res<RunState>, mut uses: MessageWriter<Use>) {
    let here = (session.run_gen, run.stage as u8);
    for FromClient { client_id, message: m } in inbox.read() {
        let Some(by) = client_id.entity().and_then(|c| slots.player_id(c)) else { continue };
        if m.world == here {
            uses.write(Use { by, thing: m.thing, paid: m.paid });
        } else {
            info!("NET player {by} used {:?} of a world that is gone", m.thing);
        }
    }
}

/// HOST: what comes of it, to each of the squad who sits somewhere else.
pub fn send_deals(mut deals: MessageReader<Deal>, slots: Res<PeerSlots>, session: Res<SessionState>, mut out: MessageWriter<ToClients<DealMsg>>) {
    for d in deals.read() {
        let Some(client) = slots.client_for(d.to) else { continue };
        out.write(ToClients {
            targets: SendTargets::Single(ClientId::Client(client)),
            message: DealMsg { run_gen: session.run_gen, what: d.what, from: d.from },
        });
    }
}

/// CLIENT: ...where it is dealt with like anything the host deals to its own player.
pub fn hear_deals(mut inbox: MessageReader<DealMsg>, sync: Res<RunSync>, mine: Res<MyPlayerId>, mut deals: MessageWriter<Deal>) {
    for m in inbox.read() {
        let Some(to) = mine.0.filter(|_| m.run_gen == sync.min_gen) else { continue };
        deals.write(Deal { to, what: m.what, from: m.from });
    }
}

/// HOST -> CLIENT: a `messages::Everybody`, to all of them.
#[derive(Message, Serialize, Deserialize, Clone, Debug)]
pub struct WordMsg {
    pub run_gen: u32,
    pub line: Option<String>,
    pub jolt: f32,
}

/// HOST: the word goes round.
pub fn send_word(mut word: MessageReader<Everybody>, session: Res<SessionState>, mut out: MessageWriter<ToClients<WordMsg>>) {
    for w in word.read() {
        out.write(ToClients {
            targets: SendTargets::CLIENTS_ONLY,
            message: WordMsg { run_gen: session.run_gen, line: w.line.clone(), jolt: w.jolt },
        });
    }
}

/// CLIENT: ...and gets here, if it is about the run he is in.
pub fn hear_word(mut inbox: MessageReader<WordMsg>, sync: Res<RunSync>, mut word: MessageWriter<Everybody>) {
    for m in inbox.read().filter(|m| m.run_gen == sync.min_gen) {
        // (more than fits across a helmet is not from this game)
        let line = m.line.as_ref().map(|l| l.chars().take(120).collect());
        word.write(Everybody { line, jolt: m.jolt });
    }
}

/// Every machine: he reads it, and feels it in his boots.
pub fn take_word(mut word: MessageReader<Everybody>, mut banners: MessageWriter<BannerMsg>, mut shake: ResMut<Shake>) {
    for w in word.read() {
        if let Some(line) = &w.line {
            banners.write(BannerMsg(line.clone()));
        }
        shake.add(w.jolt.clamp(0.0, 1.0));
    }
}

/// CLIENT: the world he stands in is made true of the ledger. It only ever loses by it: what he
/// has seen used up stays used up, whatever a late snapshot says.
pub fn settle_up(
    mut commands: Commands,
    time: Res<Time>,
    (ledger, mut sync): (Res<Ledger>, ResMut<RunSync>),
    mut things: Query<(Entity, &Thing, &mut Interactable, Has<MimicDisguise>)>,
    mut rings: Query<&mut ChargeShrine>,
    mut pots: Query<(Entity, &mut Pot, &Transform)>,
    mut sfx: MessageWriter<SfxAt>,
) {
    if ledger.of.is_none() || ledger.of != sync.built_for || sync.pending_stage.is_some() {
        return;
    }
    // what was broken before he came (or came back) makes no noise now
    let news = sync.settled == ledger.of;
    if !news {
        sync.settled = ledger.of;
    }
    let left = &ledger.left;

    for (e, thing, mut it, mimic) in &mut things {
        if it.used || !listed(*thing, it.kind) || left.fresh & (1 << thing.0) != 0 {
            continue;
        }
        it.used = true;
        // that one has got up and run off
        if mimic {
            commands.entity(e).try_despawn();
        }
    }
    // four times a second is a stutter; the ring fills
    let ease = if news { 1.0 - (-10.0 * time.delta_secs()).exp() } else { 1.0 };
    for mut ring in &mut rings {
        let Some(told) = left.rings.get(ring.nth as usize).copied().filter(|_| !ring.done) else { continue };
        let to = f32::from(told.min(254)) / 254.0;
        if told == 255 {
            (ring.done, ring.progress) = (true, 1.0);
        } else if (ring.progress - to).abs() > 1e-3 {
            ring.progress += (to - ring.progress) * ease;
        }
    }
    for (e, mut pot, at) in &mut pots {
        if pot.broken || left.pots & (1 << pot.nth) != 0 {
            continue;
        }
        pot.broken = true;
        commands.entity(e).try_despawn();
        if news {
            crate::pickups::smash(&mut commands, at.translation);
            sfx.write(SfxAt::new(Sfx::Pot, at.translation));
        }
    }
}

/// Rules-check: whatever a ledger says is gone is gone from a joiner's world, what it does not
/// speak of is left alone, and an older one gives nothing back.
pub fn self_check() -> Result<(), String> {
    use bevy::ecs::system::RunSystemOnce;
    let mut world = World::new();
    world.init_resource::<Time>();
    world.init_resource::<Messages<SfxAt>>();
    world.insert_resource(RunSync { built_for: Some((7, 1)), ..default() });
    let thing = |kind| Interactable { kind, used: false, chest_item: None, stock: Vec::new() };
    let at = Transform::from_xyz(0.0, 64.0, 0.0);
    let chest = world.spawn((Thing(0), thing(InteractKind::Chest), at)).id();
    let kept = world.spawn((Thing(1), thing(InteractKind::Chest), at)).id();
    let mimic = world.spawn((Thing(2), thing(InteractKind::Chest), MimicDisguise { tell: 3.0, breath: 0.0 }, at)).id();
    let magnet = world.spawn((Thing(11), thing(InteractKind::MagnetShrine), at)).id();
    let cage = world.spawn((Thing(15), thing(InteractKind::Cage), at)).id();
    let pots: Vec<Entity> = (0..3).map(|nth| world.spawn((Pot { broken: false, silver: false, nth }, at)).id()).collect();
    let rings: Vec<Entity> = (0..3).map(|nth| world.spawn((ChargeShrine { progress: 0.0, done: false, nth }, at)).id()).collect();
    let used = |w: &World, e: Entity| w.get::<Interactable>(e).is_some_and(|i| i.used);
    let tell = |w: &mut World, of: (u64, usize), fresh: u32, pots: u128, rings: [u8; crate::interact::RINGS]| {
        w.insert_resource(Ledger { of: Some(of), left: crate::interact::Left { fresh, pots, rings } });
        w.run_system_once(settle_up).map_err(|e| format!("settle_up: {e}"))?;
        w.flush();
        Ok::<(), String>(())
    };

    tell(&mut world, (7, 0), 0, 0, [255; 5])?;
    if used(&world, chest) || world.get::<Pot>(pots[0]).is_none() {
        return Err("a ledger of another world was settled in this one".into());
    }
    tell(&mut world, (7, 1), 1 << 1, 1 << 1, [255, 127, 0, 0, 0])?;
    if !used(&world, chest) || used(&world, kept) || !used(&world, magnet) || used(&world, cage) || world.get_entity(mimic).is_ok() {
        return Err("the things in a joiner's world are not as the ledger has them".into());
    }
    if [0, 1, 2].map(|k| world.get::<Pot>(pots[k]).is_some()) != [false, true, false] {
        return Err("the pots in a joiner's world are not as the ledger has them".into());
    }
    let ring = |w: &World, k: usize| w.get::<ChargeShrine>(rings[k]).map(|r| (r.done, r.progress));
    if ring(&world, 0) != Some((true, 1.0)) || ring(&world, 1).is_none_or(|(done, p)| done || (p - 0.5).abs() > 0.01) || ring(&world, 2) != Some((false, 0.0)) {
        return Err(format!("the rings in a joiner's world stand at {:?}", [0, 1, 2].map(|k| ring(&world, k))));
    }
    tell(&mut world, (7, 1), !0, !0, [0; 5])?;
    if !used(&world, chest) || !used(&world, magnet) || ring(&world, 0).is_none_or(|r| !r.0) {
        return Err("an older ledger gave a joiner back what was gone".into());
    }
    Ok(())
}
