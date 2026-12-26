//! Whom he has met. How many of each he has bonked and how often it was the other way round is
//! written on the back of a luggage label (`docs/ACT_FOUR.md` §5), who got him is the end of the
//! story (§2, §3), and a suit gets its stars for the bonks done in it (§6).
//!
//! Everybody's count is his own. The host sees every blow that lands, so he counts for each
//! astronaut, and four times a second he tells the joiners about theirs ([`MetMsg`]). Who brought
//! him down every machine reads off its own man's sheet (`PlayerState::got_by`), which a joiner
//! has from the host with his vitals. It all collects in `RunState::met`, which begins anew with
//! every run, and `director::bank_results` adds it to the save.
//!
//! Whoever strikes says who he is (`PlayerHitMsg::who`), for he may be gone before the blow is
//! settled. A shot in the air or a circle on the ground outlives whoever made it, so it wears a
//! [`Whose`]; and so does every bead of the Craterpillar, which is one of the horde to everybody
//! else. What came down by somebody's doing and not by a blow of his is his bonk too
//! (`HitMsg::credit`).

use crate::content::enemies::{BossKind, EnemyKind};
use crate::messages::KillMsg;
use crate::player::{LocalPlayer, PlayerId};
use crate::run::{PlayerState, RunState};
use bevy::prelude::*;
use bevy_replicon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Somebody there is a label for. In the save he goes by the name of his kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Who {
    Enemy(EnemyKind),
    Boss(BossKind),
}

impl From<Who> for String {
    fn from(who: Who) -> String {
        match who {
            Who::Enemy(k) => format!("{k:?}"),
            Who::Boss(k) => format!("{k:?}"),
        }
    }
}

impl TryFrom<String> for Who {
    type Error = String;
    fn try_from(name: String) -> Result<Self, String> {
        Self::all().find(|w| String::from(*w) == name).ok_or_else(|| format!("nobody here is called {name:?}"))
    }
}

/// Bosses have the upper half of the numbers.
const BOSSES: u8 = 128;

impl Who {
    pub fn all() -> impl Iterator<Item = Who> {
        EnemyKind::ALL.into_iter().map(Who::Enemy).chain(BossKind::ALL.into_iter().map(Who::Boss))
    }

    /// His name as it is printed.
    pub fn name(self) -> &'static str {
        match self {
            Who::Enemy(k) => k.def().name,
            Who::Boss(k) => k.def().name,
        }
    }

    /// His number on the wire; 0 is nobody. It stands on `netenemy`'s and the bosses' own.
    pub fn code(self) -> u8 {
        match self {
            Who::Enemy(k) => 1 + crate::netenemy::kind_code(k),
            Who::Boss(k) => BOSSES + crate::bosses::code(k),
        }
    }

    pub fn from_code(code: u8) -> Option<Who> {
        Self::all().find(|w| w.code() == code)
    }
}

/// On a shot, a painted circle or a piece of somebody: whose it is (`PlayerHitMsg::who`).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Whose(pub Who);

/// How it stands between the two of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Score {
    pub bonked: u64,
    /// The other way round: how often this was who he went down to.
    pub got_him: u64,
    /// How often it was neither, and he was let go home (`KillMsg::in_peace`).
    pub in_peace: u64,
}

impl std::ops::AddAssign for Score {
    fn add_assign(&mut self, more: Score) {
        self.bonked = self.bonked.saturating_add(more.bonked);
        self.got_him = self.got_him.saturating_add(more.got_him);
        self.in_peace = self.in_peace.saturating_add(more.in_peace);
    }
}

/// What this run has come to between the man at this machine and everybody else (`RunState::met`).
#[derive(Clone, Debug, Default)]
pub struct Met {
    pub scores: HashMap<Who, Score>,
    /// Who brought him down the last time he went down. None: he has not, or nobody saw.
    pub got_by: Option<Who>,
}

impl Met {
    fn went_down(&mut self, to: Option<Who>) {
        self.got_by = to;
        if let Some(who) = to {
            self.scores.entry(who).or_default().got_him += 1;
        }
    }

    /// His own bonks this run, everybody together. (`RunState::kills` is the squad's.)
    pub fn bonks(&self) -> u64 {
        self.scores.values().map(|s| s.bonked).sum()
    }
}

/// HOST -> CLIENT: whom the one it is for has bonked since the last time, and how many.
#[derive(Message, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct MetMsg(pub Vec<(u8, Score)>);

/// HOST: what each of the others has done and has not been told yet, by his seat.
#[derive(Resource, Default)]
pub struct Untold(pub HashMap<u8, HashMap<Who, Score>>);

/// HOST: whoever landed the last blow has bonked him. A boss is everybody's who is there.
pub fn count(mut kills: MessageReader<KillMsg>, squad: Query<(Entity, &PlayerId, Has<LocalPlayer>), With<PlayerState>>, mut run: ResMut<RunState>, mut untold: ResMut<Untold>) {
    for m in kills.read() {
        let Some(who) = m.who() else { continue };
        let one = if m.in_peace() { Score { in_peace: 1, ..default() } } else { Score { bonked: 1, ..default() } };
        for (e, seat, local) in &squad {
            if !matches!(who, Who::Boss(_)) && m.by != Some(e) {
                continue;
            }
            let scores = if local { &mut run.met.scores } else { untold.0.entry(seat.0).or_default() };
            *scores.entry(who).or_default() += one;
        }
    }
}

/// Every machine: he has gone down, and that was whose blow it was.
pub fn goes_down(me: Query<&PlayerState, With<LocalPlayer>>, mut run: ResMut<RunState>, mut was: Local<bool>) {
    let Ok(ps) = me.single() else { return };
    if ps.dead && !*was {
        run.met.went_down(ps.got_by);
    }
    *was = ps.dead;
}

/// Seconds between two words about it.
const TELLS: f32 = 0.25;

/// HOST: tell them. (A word that comes late is still about him, so it does not say which run.)
pub fn tell(time: Res<Time<Real>>, slots: Res<crate::net::PeerSlots>, mut untold: ResMut<Untold>, mut out: MessageWriter<ToClients<MetMsg>>, mut wait: Local<f32>) {
    *wait -= time.delta_secs();
    if *wait > 0.0 || untold.0.is_empty() {
        return;
    }
    *wait = TELLS;
    for (seat, scores) in untold.0.drain() {
        // (he has hung up: it is nobody's business any more)
        let Some(client) = slots.client_for(seat) else { continue };
        let message = MetMsg(scores.into_iter().map(|(who, score)| (who.code(), score)).collect());
        out.write(ToClients { targets: SendTargets::Single(ClientId::Client(client)), message });
    }
}

/// CLIENT: ...and that was him.
pub fn hear(mut inbox: MessageReader<MetMsg>, mut run: ResMut<RunState>) {
    for m in inbox.read() {
        for (who, score) in m.0.iter().filter_map(|(code, score)| Some((Who::from_code(*code)?, *score))) {
            *run.met.scores.entry(who).or_default() += score;
        }
    }
}

pub fn self_check() -> Result<(), String> {
    use crate::messages::{HitBy, HitMsg};
    // everybody has a number and a name of his own, on the wire and in the save
    let (mut codes, mut names) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    for w in Who::all() {
        let name = String::from(w);
        if w.code() == 0 || !codes.insert(w.code()) || Who::from_code(w.code()) != Some(w) {
            return Err(format!("met: {name} has somebody else's number ({})", w.code()));
        }
        if !names.insert(name.clone()) || Who::try_from(name.clone()) != Ok(w) {
            return Err(format!("met: two of them are called {name}"));
        }
    }
    if Who::from_code(0).is_some() || Who::try_from("Nobody".to_string()).is_ok() {
        return Err("met: nobody is somebody".into());
    }

    // three of them on a world: one at this machine, one who sits somewhere else, and nobody else's
    // business. Bonks go to whoever landed them, a boss to everybody, and a pot is not somebody.
    let mut w = World::new();
    w.init_resource::<Messages<KillMsg>>();
    w.init_resource::<Untold>();
    let save = crate::save::MetaSave::default();
    let sheet = PlayerState::new(crate::content::characters::SuitKind::Buzz, &save);
    w.insert_resource(RunState::new(sheet.character, crate::content::planets::PlanetKind::Moon, &save));
    let me = w.spawn((sheet.clone(), PlayerId(0), LocalPlayer)).id();
    let friend = w.spawn((sheet, PlayerId(2))).id();
    let kill = |kind: Option<EnemyKind>, boss: Option<BossKind>, by: Option<Entity>| KillMsg {
        pos: Vec3::Y,
        dir: Vec3::Y,
        kind,
        boss,
        elite: false,
        xp: 0.0,
        is_boss: false,
        is_miniboss: boss.is_some(),
        is_pot: kind.is_none() && boss.is_none(),
        affixes: default(),
        by,
    };
    let (rollo, jr, walker) = (Who::Enemy(EnemyKind::Rollo), Who::Boss(BossKind::CraterpillarJr), Who::Boss(BossKind::HollowCosmonaut));
    for m in [
        kill(Some(EnemyKind::Rollo), None, Some(me)),
        kill(Some(EnemyKind::Rollo), None, Some(me)),
        kill(Some(EnemyKind::Rollo), None, Some(friend)),
        kill(Some(EnemyKind::Rollo), None, None),
        kill(None, None, Some(me)),
        kill(Some(EnemyKind::Bruiser), Some(BossKind::CraterpillarJr), Some(friend)),
        kill(None, Some(BossKind::HollowCosmonaut), None),
    ] {
        w.write_message(m);
    }
    let mut both = Schedule::default();
    both.add_systems((count, goes_down).chain());
    both.run(&mut w);
    let mine = w.resource::<RunState>().met.clone();
    let his = w.resource::<Untold>().0.get(&2).cloned().unwrap_or_default();
    let (bonked, let_go) = (|n| Some(Score { bonked: n, ..default() }), Some(Score { in_peace: 1, ..default() }));
    let said = |all: &HashMap<Who, Score>| [rollo, jr, walker].map(|w| all.get(&w).copied());
    if said(&mine.scores) != [bonked(2), bonked(1), let_go] || mine.scores.len() != 3 || mine.bonks() != 3 {
        return Err(format!("met: two, a boss, and one who went home were counted as {:?}", mine.scores));
    }
    if said(&his) != [bonked(1), bonked(1), let_go] || his.len() != 3 {
        return Err(format!("met: a friend's one, a boss, and one who went home were counted as {his:?}"));
    }
    // a blow is whoever's struck it, and what comes of something he did is his as well
    let bonk = |source, by| HitMsg { source, target: me, amount: 1.0, crit: false, knock: Vec3::ZERO, by }.credit();
    if (bonk(Some(me), HitBy::Thorns), bonk(None, HitBy::Deed(friend)), bonk(None, HitBy::Other)) != (Some(me), Some(friend), None) {
        return Err("met: a blow, a deed and the weather are not whose they are".into());
    }
    // he goes down once, however long he lies there, and to whoever it was
    let mut fall = |w: &mut World, dead: bool, by: Option<Who>| {
        if let Some(mut ps) = w.get_mut::<PlayerState>(me) {
            (ps.dead, ps.got_by) = (dead, by);
        }
        both.run(w);
    };
    for (dead, by) in [(true, Some(rollo)), (true, Some(jr)), (false, Some(jr)), (true, None), (false, None), (true, Some(rollo))] {
        fall(&mut w, dead, by);
    }
    let mine = &w.resource::<RunState>().met;
    if mine.scores.get(&rollo).map(|s| s.got_him) != Some(2) || mine.scores.get(&jr).map(|s| s.got_him) != Some(0) || mine.got_by != Some(rollo) {
        return Err(format!("met: he went down to {:?}, and it says {mine:?}", rollo));
    }
    Ok(())
}
