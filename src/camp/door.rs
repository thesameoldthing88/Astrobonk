//! THE WAY OUT OF THE CAMP. It is the same door as everywhere, and it has never been shut; but this
//! one leads wherever he has been already, and the chart is pinned on the inside of it.
//!
//! Alone, with only one world to choose from, he just goes. With more of them he reads the chart
//! first (`page::Over::Chart`), and what he picks there is where the door leads.
//!
//! **Together** is a rule: nobody is carried off with one boot in the wardrobe. Everybody who lays
//! his hand on the door is ready ([`Ready`]), the host by saying where to; when they all are, they
//! go. The host's second hand on it goes without waiting. How many are ready is in the run's
//! snapshot, because it is what the paper at the foot of everybody's glass says.

use super::page::Over;
use crate::content::journey;
use crate::content::planets::PlanetKind;
use crate::director::PendingStage;
use crate::messages::Everybody;
use crate::net::NetRole;
use crate::player::{Player, PlayerId};
use crate::run::RunState;
use crate::save::MetaSave;
use crate::ui::peel::Peel;
use bevy::prelude::*;

/// Whoever has the seat of the host.
const HOST: u8 = 0;

/// LOCAL: he stands before the door and has a choice.
#[derive(Message, Clone, Copy, Debug)]
pub struct Asks;

/// LOCAL (alone, or the host): that is where he wants to go.
#[derive(Message, Clone, Copy, Debug)]
pub struct There(pub PlanetKind);

/// Who is ready to go.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Ready {
    /// By `PlayerId`, a bit each.
    pub who: u8,
    /// How many there are.
    pub of: u8,
    /// The row of the road that the host has picked.
    pub to: Option<u8>,
    /// The host does not wait.
    now: bool,
}

impl Ready {
    pub fn is(&self, id: u8) -> bool {
        self.who >> (id & 7) & 1 == 1
    }

    /// HOST: somebody's hand is on the door.
    pub fn hand(&mut self, id: u8) {
        self.now |= id == HOST && self.is(HOST);
        self.who |= 1 << (id & 7);
    }

    pub fn to_wire(self) -> (u8, u8, u8) {
        (self.who, self.of, self.to.map_or(0, |t| t + 1))
    }

    /// CLIENT: what the host says about it.
    pub fn told((who, of, to): (u8, u8, u8)) -> Self {
        Self { who, of, to: to.checked_sub(1), now: false }
    }

    /// What the paper at the foot of his glass says at the door. `choice`: there is more than one
    /// world he could go to.
    pub fn says(&self, me: u8, host: bool, choice: bool) -> String {
        let n = self.who.count_ones();
        match (self.of > 1, self.is(me)) {
            (_, false) if host && choice => "[use] Where to?".into(),
            (false, _) => "[use] Go through the door".into(),
            (true, false) => "[use] I am ready".into(),
            (true, true) if host => format!("[use] Go without waiting ({n} of {} are ready)", self.of),
            (true, true) => format!("The others are not ready yet ({n} of {})", self.of),
        }
    }

    /// His hand on it means the chart, and not that he goes.
    pub fn asks(&self, me: u8, host: bool, choice: bool) -> bool {
        host && choice && !self.is(me)
    }
}

/// There is more than one world he could set out for.
pub fn choice(save: &MetaSave) -> bool {
    journey::fights().filter(|(w, _)| save.is_open(*w)).count() > 1
}

/// Rules, for both games.
pub fn rules(app: &mut App) {
    app.init_resource::<Ready>()
        .add_message::<Asks>()
        .add_message::<There>()
        .add_systems(Update, go.after(crate::interact::resolve_uses).before(crate::director::stage_transition).run_if(super::here).run_if(crate::net::is_simulating).run_if(in_state(crate::AppState::InRun)));
}

/// ...and the chart, where there is a screen.
pub fn unroll(mut asks: MessageReader<Asks>, mut peel: ResMut<Peel>, over: Res<State<Over>>) {
    if asks.read().last().is_some() && *over.get() == Over::Nothing {
        peel.over(Over::Chart);
    }
}

/// HOST: they go when all of them are ready.
fn go(
    run: Res<RunState>,
    squad: Query<&PlayerId, With<Player>>,
    mut there: MessageReader<There>,
    mut ready: ResMut<Ready>,
    mut pending: ResMut<PendingStage>,
    mut word: MessageWriter<Everybody>,
    mut was: Local<(u32, u32)>,
) {
    if run.between.is_some() || pending.0.is_some() {
        there.clear();
        return;
    }
    // (another evening: `RunState::run_seed` is this one's)
    if was.0 != run.run_seed as u32 {
        (*ready, *was) = (Ready::default(), (run.run_seed as u32, 0));
    }
    let all = squad.iter().fold(0u8, |all, id| all | 1 << (id.0 & 7));
    let mut now = *ready;
    (now.who, now.of) = (now.who & all, all.count_ones() as u8);
    for t in there.read() {
        now.to = Some(journey::place(t.0) as u8);
        now.who |= 1 << HOST;
        if now.of > 1 {
            word.write(Everybody::hears(format!("NEXT STOP: {}", t.0.def().name)));
        }
    }
    let n = now.who.count_ones();
    // (one line for each who comes, and none for one who has gone)
    if now.of > 1 && n > was.1 && (now.who & !(1 << HOST)) != 0 && n < now.of as u32 {
        word.write(Everybody::hears(format!("{n} OF {} ARE READY", now.of)));
    }
    was.1 = n;
    if now.is(HOST) && (now.who == all || now.now) {
        pending.0 = Some(now.to.unwrap_or(0) as usize);
        crate::playlog::line(format!("CAMP {n} of {} go through the door to {}", now.of, journey::stop(now.to.unwrap_or(0) as usize).world.def().name));
        now = Ready::default();
    }
    ready.set_if_neq(now);
}

/// Everything a hand at the door needs to know, for the man at this machine.
pub fn at_hand(role: &NetRole, save: &MetaSave) -> (bool, bool) {
    (*role != NetRole::Client, choice(save))
}

/// They wait for one another, and nobody for whoever has left.
pub fn self_check() -> Result<(), String> {
    let mut r = Ready { of: 3, ..default() };
    if !r.asks(0, true, true) || r.asks(1, false, true) || r.asks(0, true, false) {
        return Err("the camp's door shows the chart to the wrong one of them".into());
    }
    r.hand(1);
    r.hand(1);
    if r.now || !r.is(1) || r.is(0) {
        return Err(format!("a guest's second hand on the camp's door does not wait for the others: {r:?}"));
    }
    r.hand(0);
    if r.now || r.asks(0, true, true) {
        return Err("the host's first hand on the camp's door does not wait".into());
    }
    r.hand(0);
    if !r.now {
        return Err("the host's second hand on the camp's door waits".into());
    }
    let sent = Ready { who: 0b101, of: 3, to: Some(4), now: false };
    if Ready::told(sent.to_wire()) != sent || Ready::told(Ready::default().to_wire()) != Ready::default() {
        return Err("who is ready at the camp's door changes on the wire".into());
    }
    Ok(())
}
