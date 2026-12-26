//! What a joiner is told of them beyond where they are (`bestiary::EnemyVis`): the one-shots, on the
//! reliable hazard lane, all of them in one shape (`net::HazardEvent::Neighbour`).

use super::*;
use crate::net::{HazardEvent, HazardEventMsg, PeerSlots};
use bevy_replicon::prelude::*;
use serde::{Deserialize, Serialize};

/// One of them as it crosses. Codes are explicit and never reordered.
pub fn pack(fx: NeighbourFx) -> HazardEvent {
    let none = [0.0; 3];
    let (code, a, b, n, x) = match fx {
        NeighbourFx::Opened { dir, size } => (0, dir.to_array(), none, size, 0.0),
        NeighbourFx::Coughed { dir } => (1, dir.to_array(), none, 0, 0.0),
        NeighbourFx::Burst { dir, full } => (2, dir.to_array(), none, 0, full),
        NeighbourFx::Points { from, to } => (3, from.to_array(), to.to_array(), 0, 0.0),
        NeighbourFx::Sweet { dir } => (4, dir.to_array(), none, 0, 0.0),
        NeighbourFx::PartyOver { dir, broke } => (5, dir.to_array(), none, broke as u8, 0.0),
        NeighbourFx::Thrown { who, vel, pop } => (6, vel.to_array(), none, who, pop),
        NeighbourFx::Grabbed { who, secs } => (7, none, none, who, secs),
        NeighbourFx::Unplugged { dir, many } => (8, dir.to_array(), none, many, 0.0),
    };
    HazardEvent::Neighbour { code, a, b, n, x }
}

pub fn unpack(event: &HazardEvent) -> Option<NeighbourFx> {
    let HazardEvent::Neighbour { code, a, b, n, x } = *event else { return None };
    let dir = Vec3::from_array(a);
    Some(match code {
        0 => NeighbourFx::Opened { dir, size: n },
        1 => NeighbourFx::Coughed { dir },
        2 => NeighbourFx::Burst { dir, full: x },
        3 => NeighbourFx::Points { from: dir, to: Vec3::from_array(b) },
        4 => NeighbourFx::Sweet { dir },
        5 => NeighbourFx::PartyOver { dir, broke: n == 1 },
        6 => NeighbourFx::Thrown { who: n, vel: dir, pop: x },
        7 => NeighbourFx::Grabbed { who: n, secs: x },
        8 => NeighbourFx::Unplugged { dir, many: n },
        _ => return None,
    })
}

/// HOST: to everybody else.
pub fn tell(mut said: MessageReader<NeighbourFxMsg>, mut out: MessageWriter<ToClients<HazardEventMsg>>) {
    let events: Vec<HazardEvent> = said.read().filter(|m| !m.from_wire).map(|m| pack(m.fx)).collect();
    if !events.is_empty() {
        out.write(ToClients { targets: SendTargets::CLIENTS_ONLY, message: HazardEventMsg { events } });
    }
}

/// JOINER: what he hears of it, said again on his own machine.
pub fn hear(mut msgs: MessageReader<HazardEventMsg>, mut said: MessageWriter<NeighbourFxMsg>) {
    for m in msgs.read() {
        for fx in m.events.iter().filter_map(unpack) {
            said.write(NeighbourFxMsg { fx, from_wire: true });
        }
    }
}

/// JOINER: he was thrown, or somebody has got hold of him. The host has done it to the body it keeps
/// for him, and this is the one he is looking out of (`net::reconcile_own_astronaut` would only drag
/// him after it).
pub fn thrown(mut said: MessageReader<NeighbourFxMsg>, mut commands: Commands, mut me: Query<(Entity, &PlayerId, &mut Player), With<LocalPlayer>>) {
    for m in said.read().filter(|m| m.from_wire) {
        for (e, id, mut p) in &mut me {
            match m.fx {
                NeighbourFx::Thrown { who, vel, pop } if id.0 == who => {
                    commands.entity(e).try_remove::<Held>();
                    kick(&mut p, vel, pop);
                }
                NeighbourFx::Grabbed { who, secs } if id.0 == who => {
                    commands.entity(e).try_insert(Held(secs));
                }
                _ => {}
            }
        }
    }
}

/// CLIENT -> HOST: the lens he looks through (`lens::Lens`), so that nothing that waits for him to look
/// away moves in his picture. Small enough to send all the time, and nobody minds if one gets lost.
#[derive(Message, Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct LensMsg {
    off: [i8; 3],
    rot: [i16; 4],
    half: [u8; 2],
}

/// Metres to a step of `off`, steps of `half` to a one, and how often it goes up (seconds).
const OFF: f32 = 0.12;
const HALF: f32 = 64.0;
const LENS_EVERY: f32 = 0.04;

impl LensMsg {
    pub fn of(l: &Lens) -> Self {
        let turn = l.rot.normalize().to_array();
        Self {
            off: (l.off / OFF).to_array().map(|x| x.round().clamp(-127.0, 127.0) as i8),
            rot: turn.map(|x| (x * 32767.0).round() as i16),
            // (rather a hair too wide than too narrow)
            half: (l.half * HALF).to_array().map(|x| x.ceil().clamp(1.0, 255.0) as u8),
        }
    }

    pub fn lens(&self) -> Lens {
        Lens {
            off: Vec3::from_array(self.off.map(|x| x as f32)) * OFF,
            rot: Quat::from_array(self.rot.map(|x| x as f32 / 32767.0)).normalize(),
            half: Vec2::from_array(self.half.map(|x| x as f32)) / HALF,
        }
    }
}

/// JOINER: what he looks through, whenever it is another way than it was, and now and then anyway.
pub fn tell_lens(time: Res<Time<Real>>, me: Query<&Lens, With<LocalPlayer>>, mut last: Local<(f32, Option<LensMsg>)>, mut out: MessageWriter<LensMsg>) {
    let Ok(lens) = me.single() else { return };
    last.0 += time.delta_secs();
    let now = LensMsg::of(lens);
    if last.0 < LENS_EVERY || (last.1 == Some(now) && last.0 < 0.4) {
        return;
    }
    *last = (0.0, Some(now));
    out.write(now);
}

/// HOST: ...where it is hung on whoever sits in that seat.
pub fn hear_lenses(mut inbox: MessageReader<FromClient<LensMsg>>, slots: Res<PeerSlots>, mut commands: Commands, q: Query<(Entity, &PlayerId), With<Player>>) {
    for FromClient { client_id, message: m } in inbox.read() {
        let Some(by) = client_id.entity().and_then(|c| slots.player_id(c)) else { continue };
        if let Some((e, _)) = q.iter().find(|(_, id)| id.0 == by) {
            commands.entity(e).try_insert(m.lens());
        }
    }
}

/// `--netlog`, EVERY machine: what each of them is up to, once every two seconds of the run's own
/// clock, so that the logs of a squad can be laid side by side.
pub fn roll_call(run: Res<RunState>, q: Query<(&Enemy, &EnemyVis, &crate::netenemy::NetId), Without<Buried>>, mut last: Local<i32>) {
    let now = (run.timer * 0.5).floor() as i32;
    if now == *last || !crate::dev_flag("--netlog") {
        return;
    }
    *last = now;
    let mut all: Vec<_> = q.iter().filter(|(e, ..)| is_one(e.kind)).collect();
    all.sort_by_key(|(.., id)| id.0);
    for (e, vis, id) in all {
        let h = if vis.heading == Vec3::ZERO { Vec3::ZERO } else { flat(vis.heading, e.dir) };
        info!("NEIGHBOUR at {:.0}: {} {} state {} alt {:.1} at {:.2} {:.2} {:.2} facing {:.1} {:.1} {:.1}", run.timer, e.kind.def().name, id.0, vis.state, vis.alt, e.dir.x, e.dir.y, e.dir.z, h.x, h.y, h.z);
    }
}

/// The lane, on the machines of a squad (`main.rs`: there is no wire in a headless game).
pub struct NeighbourWire;

impl Plugin for NeighbourWire {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                tell.run_if(crate::net::is_simulating).run_if(crate::net::is_networked),
                hear.before(thrown).run_if(crate::net::is_client),
                tell_lens.run_if(crate::net::is_client),
                hear_lenses.before(gnome::creep).run_if(crate::net::is_hosting),
                roll_call.run_if(crate::net::is_networked),
            )
                .run_if(in_state(crate::AppState::InRun)),
        );
    }
}

pub fn self_check() -> Result<(), String> {
    let (a, b) = (Vec3::new(0.1, 0.2, 0.3), Vec3::new(-0.5, 0.6, 0.7));
    let all = [
        NeighbourFx::Opened { dir: a, size: 1 },
        NeighbourFx::Coughed { dir: a },
        NeighbourFx::Burst { dir: a, full: 0.4 },
        NeighbourFx::Points { from: a, to: b },
        NeighbourFx::Sweet { dir: b },
        NeighbourFx::PartyOver { dir: a, broke: true },
        NeighbourFx::PartyOver { dir: b, broke: false },
        NeighbourFx::Thrown { who: 3, vel: b, pop: 5.0 },
        NeighbourFx::Grabbed { who: 2, secs: 0.5 },
        NeighbourFx::Unplugged { dir: b, many: 15 },
    ];
    if let Some(fx) = all.iter().find(|fx| unpack(&pack(**fx)) != Some(**fx)) {
        return Err(format!("{fx:?} does not survive the wire"));
    }
    // what a joiner has in his picture, his host reckons to be in it: to half a degree and a hand
    let up = b.normalize();
    let lens = Lens { half: Vec2::new(1.97, 0.554), ..Lens::stand_in(up * 64.0, up, sphere::tangent_frame(up).0) };
    let back = LensMsg::of(&lens).lens();
    if back.off.distance(lens.off) > 0.15 || back.rot.angle_between(lens.rot) > 0.01 || (back.half - lens.half).max_element() > 0.02 || back.half.cmplt(lens.half).any() {
        return Err(format!("a lens came over the wire as another one: {lens:?} -> {back:?}"));
    }
    Ok(())
}
