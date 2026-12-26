//! THE ROAD HOME, as a table (`docs/ACT_THREE.md` §1): one row per world, in the order he comes
//! through them. Whoever wants to know where a run is, how long a world lasts, who turns up on
//! it, what they leave behind and what is behind the door asks here, and keeps no list of his own.
//!
//! `RunState::stage` is a row of this table and `RunState::from` the row the run began on. There
//! are no tiers and no chains: the way from any row is the rest of the table.
//!
//! The camp is a row too, after the end of the road, because a place he can stand on has to be a
//! row; but no door leads there ([`next`]). He wakes up in it.

use super::enemies::BossKind;
use super::planets::PlanetKind;
use crate::config::{BOSS_SHARE, MINIBOSS_SHARES};
use crate::run::RunState;

/// One world on the way.
pub struct Stop {
    pub world: PlanetKind,
    /// What goes on there. None: nobody fights here ([`nobody_fights`]).
    pub fight: Option<Fight>,
}

pub struct Fight {
    /// Seconds until The Static has the place.
    pub clock: f32,
    /// The two who come first, and the big one, who comes when somebody rings (or by himself).
    pub minis: [BossKind; 2],
    pub boss: BossKind,
    /// What the big one leaves behind, the first time and for good.
    pub mast: Mast,
    pub part: Part,
    /// How far along the road this is, as the enemies feel it: `d` of the §3 formulas, and as many
    /// points of difficulty on top (`run::scaling`). Not the number of the row: the long middle of
    /// the road is made hard by the minutes already.
    pub deep: f32,
}

/// The five pieces of the mast, bottom to top. (What they look like is the camp's business.)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mast {
    Pole,
    Dish,
    Coil,
    Horn,
    Lamp,
}

/// The five things he wears from then on, whatever suit he is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Feeler,
    Epaulettes,
    OtherGlove,
    Blades,
    Lamp,
}

/// Every row there is. The first six are the road.
pub static STOPS: [Stop; 7] = [
    Stop {
        world: PlanetKind::Moon,
        fight: Some(Fight {
            clock: 600.0,
            minis: [BossKind::CraterpillarJr, BossKind::RoverGoneWrong],
            boss: BossKind::Craterpillar,
            mast: Mast::Pole,
            part: Part::Feeler,
            deep: 0.0,
        }),
    },
    Stop {
        world: PlanetKind::Mars,
        fight: Some(Fight {
            clock: 540.0,
            minis: [BossKind::WelcomeCommittee, BossKind::Prospector9],
            boss: BossKind::Anubot,
            mast: Mast::Dish,
            part: Part::Epaulettes,
            deep: 1.0,
        }),
    },
    Stop {
        world: PlanetKind::Pebble,
        // (until it has its own: THE JACK, THE BALLOON DOG and THE HAND)
        fight: Some(Fight {
            clock: 360.0,
            minis: [BossKind::Ballerina, BossKind::WelcomeCommittee],
            boss: BossKind::Craterpillar,
            mast: Mast::Coil,
            part: Part::OtherGlove,
            deep: 1.5,
        }),
    },
    Stop {
        world: PlanetKind::Brrrr9,
        // (until it has its own: THE GOALIE, THE SNOWMAN and THE RESURFACER)
        fight: Some(Fight {
            clock: 480.0,
            minis: [BossKind::RoverGoneWrong, BossKind::Prospector9],
            boss: BossKind::Anubot,
            mast: Mast::Horn,
            part: Part::Blades,
            deep: 2.0,
        }),
    },
    Stop {
        world: PlanetKind::DarkMoon,
        fight: Some(Fight {
            clock: 540.0,
            minis: [BossKind::PartyLine, BossKind::Ballerina],
            boss: BossKind::HollowCosmonaut,
            mast: Mast::Lamp,
            part: Part::Lamp,
            deep: 2.5,
        }),
    },
    Stop { world: PlanetKind::Home, fight: None },
    Stop { world: PlanetKind::Camp, fight: None },
];

/// Where the road ends, and where he wakes up.
pub const HOME: usize = 5;
pub const CAMP: usize = 6;
/// What a door has behind it that leads nowhere any more: the run is over, and he has won it.
/// (`director::PendingStage` takes it like any other row.)
pub const DONE: usize = usize::MAX;

/// The row a run is on.
pub fn stop(stage: usize) -> &'static Stop {
    &STOPS[stage.min(STOPS.len() - 1)]
}

/// The row a world has.
pub fn place(world: PlanetKind) -> usize {
    STOPS.iter().position(|s| s.world == world).unwrap_or(0)
}

/// What goes on in a world, if anything does.
pub fn fight(world: PlanetKind) -> Option<&'static Fight> {
    STOPS[place(world)].fight.as_ref()
}

/// The worlds with somebody in the way, in the order of the road.
pub fn fights() -> impl Iterator<Item = (PlanetKind, &'static Fight)> {
    STOPS.iter().filter_map(|s| Some((s.world, s.fight.as_ref()?)))
}

/// Behind which row's door a row is. Home has the last door there is, and the camp is not on the
/// road at all.
pub fn next(stage: usize) -> Option<usize> {
    (stage < HOME).then_some(stage + 1)
}

/// How long a world lasts. Where nobody is counting the clock stands still, and this is what it
/// stands at.
pub fn clock(stage: usize) -> f32 {
    stop(stage).fight.as_ref().map_or(600.0, |f| f.clock)
}

/// The seconds on the clock at which the two mini-bosses come, and the big one if nobody has rung.
pub fn marks(stage: usize) -> ([f32; 2], f32) {
    let clock = clock(stage);
    (MINIBOSS_SHARES.map(|s| s * clock), BOSS_SHARE * clock)
}

/// How long somebody has been at it who comes to this world the ordinary way: the clocks of all
/// the worlds before it.
pub fn before(stage: usize) -> f32 {
    STOPS[..stage.min(HOME)].iter().filter_map(|s| s.fight.as_ref()).map(|f| f.clock).sum()
}

/// THE ONE RUN CONDITION for the places where nobody fights, the camp and Home: nothing is sent
/// against him there, no clock runs, nothing is counted or paid, there is no HUD and no Static.
/// Whatever only makes sense in a fight says `.run_if(somebody_fights)`, or asks
/// [`RunState::nobody_fights`].
pub fn nobody_fights(run: Option<bevy::prelude::Res<RunState>>) -> bool {
    run.is_some_and(|r| r.nobody_fights())
}

/// ...and the other way round.
pub fn somebody_fights(run: Option<bevy::prelude::Res<RunState>>) -> bool {
    !nobody_fights(run)
}

/// The table hangs together, and the Moon is what it always was.
pub fn self_check() -> Result<(), String> {
    for w in PlanetKind::ALL {
        if STOPS.iter().filter(|s| s.world == w).count() != 1 {
            return Err(format!("{w:?} has to have one row on the road, and only one"));
        }
    }
    let road: Vec<PlanetKind> = std::iter::successors(Some(0), |s| next(*s)).map(|s| stop(s).world).collect();
    use PlanetKind::*;
    if road != [Moon, Mars, Pebble, Brrrr9, DarkMoon, Home] {
        return Err(format!("the road goes {road:?}"));
    }
    if place(Home) != HOME || place(Camp) != CAMP || next(CAMP).is_some() {
        return Err("Home is the end of the road, and the camp is not on it".into());
    }
    // the first world plays as it did before there was a road
    if (clock(0), marks(0), before(0)) != (600.0, ([420.0, 120.0], 90.0), 0.0) || stop(0).fight.as_ref().is_none_or(|f| f.deep != 0.0) {
        return Err(format!("the Moon is not the Moon any more: {} s, marks {:?}", clock(0), marks(0)));
    }
    let (mut worse, mut clock) = (-1.0, 0.0);
    for (w, f) in fights() {
        let (minis, boss) = marks(place(w));
        if !(f.clock > minis[0] && minis[0] > minis[1] && minis[1] > boss && boss > 45.0) {
            return Err(format!("{w:?}: the marks come in the wrong order: {minis:?}, {boss}"));
        }
        if f.deep <= worse {
            return Err(format!("{w:?} is no harder than the world before it"));
        }
        worse = f.deep;
        clock += f.clock;
        if f.minis[0] == f.minis[1] || f.minis.contains(&f.boss) {
            return Err(format!("{w:?} sends the same one twice"));
        }
    }
    if fights().count() != 5 || !(2100.0..=2700.0).contains(&clock) {
        return Err(format!("the whole road is about forty minutes, not {:.0}", clock / 60.0));
    }
    let (mast, part): (std::collections::HashSet<_>, std::collections::HashSet<_>) = (fights().map(|f| f.1.mast).collect(), fights().map(|f| f.1.part).collect());
    if mast.len() != 5 || part.len() != 5 {
        return Err("every world leaves its own piece and its own part".into());
    }
    let suits = super::characters::SuitKind::ALL.into_iter().map(|k| k.def().unlock_desc);
    let quests = super::quests::QuestKind::ALL.into_iter().flat_map(|q| [q.def().name, q.def().desc]);
    if let Some(words) = suits.chain(quests).find(|w| w.to_lowercase().contains("tier")) {
        return Err(format!("there are no tiers any more, and somebody still reads \"{words}\""));
    }
    Ok(())
}
