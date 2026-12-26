//! What a joiner is told of them beyond where they are (`bestiary::EnemyVis`): the one-shots, on the
//! reliable hazard lane, all of them in one shape (`net::HazardEvent::Neighbour`).

use super::*;
use crate::net::{HazardEvent, HazardEventMsg};
use bevy_replicon::prelude::*;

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

/// JOINER: he was thrown. The host has thrown the body it keeps for him, and this is the one he is
/// looking out of (`net::reconcile_own_astronaut` would only drag him after it).
pub fn thrown(mut said: MessageReader<NeighbourFxMsg>, mut me: Query<(&PlayerId, &mut Player), With<LocalPlayer>>) {
    for m in said.read().filter(|m| m.from_wire) {
        let NeighbourFx::Thrown { who, vel, pop } = m.fx else { continue };
        for (id, mut p) in &mut me {
            if id.0 == who {
                kick(&mut p, vel, pop);
            }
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
    ];
    match all.iter().find(|fx| unpack(&pack(**fx)) != Some(**fx)) {
        Some(fx) => Err(format!("{fx:?} does not survive the wire")),
        None => Ok(()),
    }
}
