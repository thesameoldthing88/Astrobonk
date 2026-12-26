//! Hats, as a table (`docs/ACT_FOUR.md` §6). They do nothing; that is what a hat is. The Shady Guy
//! sells some of them, some come off the fridge, two come out of a story, and one nobody mentions.
//! Everybody in the squad sees what he has on (`worn::Worn`).

use super::planets::PlanetKind;
use serde::{Deserialize, Serialize};

/// The names are the save's keys, so they stay.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HatKind {
    Bucket,
    TrafficCone,
    PropellerCap,
    Saucepan,
    Lampshade,
    ChefsHat,
    PaperBoat,
    PotPlant,
    SmallerHelmet,
    TeaCosy,
    JudgesWig,
    BirdsNest,
    Snail,
    SmallerMilo,
    Crown,
    Cape,
    Turtle,
}

/// How he comes by one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// It lies on the folding table, for so much silver; some of them only once whoever waits on
    /// that world has been beaten.
    Silver(u64, Option<PlanetKind>),
    /// Behind one of Dot's notes (`quests::Reward::Hat`).
    Fridge,
    /// For a story that was believed, of this size or bigger.
    Story(u32),
    /// (`docs/ACT_FOUR.md` §9)
    Nobody,
}

pub struct HatDef {
    pub kind: HatKind,
    pub name: &'static str,
    pub by: By,
    /// What the Shady Guy says about it. (About one of them he says nothing. He takes off his own.)
    pub says: &'static str,
}

impl HatKind {
    /// In the order in which they lie on the table.
    pub const ALL: [HatKind; 17] = [
        HatKind::Bucket,
        HatKind::TrafficCone,
        HatKind::PropellerCap,
        HatKind::Saucepan,
        HatKind::Lampshade,
        HatKind::ChefsHat,
        HatKind::PaperBoat,
        HatKind::PotPlant,
        HatKind::SmallerHelmet,
        HatKind::TeaCosy,
        HatKind::JudgesWig,
        HatKind::BirdsNest,
        HatKind::Snail,
        HatKind::SmallerMilo,
        HatKind::Crown,
        HatKind::Cape,
        HatKind::Turtle,
    ];

    pub fn def(self) -> HatDef {
        use By::*;
        let (name, by, says) = match self {
            HatKind::Bucket => ("BUCKET", Fridge, "A classic."),
            HatKind::TrafficCone => ("TRAFFIC CONE", Fridge, "Fell off a road."),
            HatKind::PropellerCap => ("PROPELLER CAP", Fridge, "It turns when you run. You don't lift. Don't write to me about it."),
            HatKind::Saucepan => ("SAUCEPAN", Fridge, "Careful, it's hot."),
            HatKind::Lampshade => ("LAMPSHADE", Fridge, "Comes on by itself at night."),
            HatKind::ChefsHat => ("CHEF'S HAT", Fridge, "He does the voice. You can't stop him."),
            HatKind::PaperBoat => ("PAPER BOAT", Story(3), "Not waterproof."),
            HatKind::PotPlant => ("POT PLANT", Silver(600, None), "One more leaf for every world. Don't water it."),
            HatKind::SmallerHelmet => ("A SMALLER HELMET", Silver(900, None), "For on top of the big one. Safety."),
            HatKind::TeaCosy => ("TEA COSY", Silver(1_200, None), "She knitted it. She doesn't know I have it."),
            HatKind::JudgesWig => ("JUDGE'S WIG", Silver(2_000, Some(PlanetKind::Mars)), "Evidence."),
            HatKind::BirdsNest => ("BIRD'S NEST", Silver(3_000, None), "There's an egg in it. I'd leave it."),
            HatKind::Snail => ("SNAIL", Silver(4_500, None), "It walks about up there. When you stand still it overtakes you."),
            HatKind::SmallerMilo => ("A SMALLER MILO", Silver(7_500, None), "He does everything you do. A bit later."),
            HatKind::Crown => ("CROWN", Silver(20_000, None), "It's cardboard. You paid twenty thousand for cardboard."),
            HatKind::Cape => ("THE CAPE", Story(21), "It's the parachute."),
            HatKind::Turtle => ("THE TURTLE", Nobody, ""),
        };
        HatDef { kind: self, name, by, says }
    }

    /// Its number on the wire. 0 is a bare head. Never renumber, only append.
    pub fn code(self) -> u8 {
        match self {
            HatKind::Bucket => 1,
            HatKind::TrafficCone => 2,
            HatKind::PropellerCap => 3,
            HatKind::Saucepan => 4,
            HatKind::Lampshade => 5,
            HatKind::ChefsHat => 6,
            HatKind::PaperBoat => 7,
            HatKind::PotPlant => 8,
            HatKind::SmallerHelmet => 9,
            HatKind::TeaCosy => 10,
            HatKind::JudgesWig => 11,
            HatKind::BirdsNest => 12,
            HatKind::Snail => 13,
            HatKind::SmallerMilo => 14,
            HatKind::Crown => 15,
            HatKind::Cape => 16,
            HatKind::Turtle => 17,
        }
    }

    pub fn from_code(code: u8) -> Option<HatKind> {
        Self::ALL.into_iter().find(|h| h.code() == code)
    }
}

pub fn self_check() -> Result<(), String> {
    let mut codes = std::collections::HashSet::new();
    for (i, h) in HatKind::ALL.into_iter().enumerate() {
        let d = h.def();
        if d.kind != h || h.code() == 0 || !codes.insert(h.code()) || HatKind::from_code(h.code()) != Some(h) {
            return Err(format!("hats: row {i} ({}) is not the hat it says, or its number is somebody else's", d.name));
        }
        if d.name.is_empty() || d.name.chars().any(|c| c.is_ascii_lowercase() || !c.is_ascii()) || !d.says.is_ascii() {
            return Err(format!("hats: {:?} cannot be printed as it is written", d.name));
        }
        // about one of them he has nothing to say, and nothing to ask for it either
        if d.says.is_empty() != (d.by == By::Nobody) || matches!(d.by, By::Silver(0, _) | By::Story(0)) {
            return Err(format!("hats: {} is given away without a word", d.name));
        }
    }
    if HatKind::from_code(0).is_some() {
        return Err("hats: a bare head has a hat on".into());
    }
    Ok(())
}
