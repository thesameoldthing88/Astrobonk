//! What he has on besides the suit: the parts he brought back from whoever waited on each world
//! (`docs/ACT_THREE.md` §4), a hat and a dye (`docs/ACT_FOUR.md` §6). His friends see it on him, so
//! it goes wherever the suit goes: on his sheet (`PlayerState::worn`), up to the host in a joiner's
//! handshake and heartbeat, down to everybody next to `NetHero` ([`NetWorn`]), into the record of
//! the run (`save::Past`), and into the look every rig of him is built from (`SuitKind::look_in`).
//!
//! **Whoever gives him something new to wear adds it here, and it is there on every machine.** What
//! it looks like is for `milo` and `suits`, whose meshes are kept by what they are made of
//! (`milo::look_key`: what changes a mesh has to be in its key). What it does is for whoever has
//! the rule, off the sheet and not off the save: a joiner's save is on his own machine.

use crate::content::characters::SuitKind;
use crate::content::dyes::DyeKind;
use crate::content::hats::HatKind;
use crate::content::journey::{self, Part};
use crate::content::planets::PlanetKind;
use crate::player::LocalPlayer;
use crate::run::PlayerState;
use crate::save::{Counters, MetaSave};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// How a part looks, and how well it does what it does: as it came off its owner; after he has been
/// beaten [`CLEAN`] times; and from a run that began on the Moon and got through his world.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Shine {
    Scuffed = 1,
    Clean = 2,
    Gold = 3,
}

pub const CLEAN: u32 = 3;

/// The five parts, two bits each, and one for the green hill with a door in it. The bits are the
/// save's and the wire's: they stay where they are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Parts(u16);

const HOME: u16 = 1 << 10;
const ALL: u16 = (HOME << 1) - 1;

fn bits(part: Part) -> u32 {
    match part {
        Part::Feeler => 0,
        Part::Epaulettes => 2,
        Part::OtherGlove => 4,
        Part::Blades => 6,
        Part::Lamp => 8,
    }
}

impl Parts {
    /// What somebody has earned who has done all this.
    pub fn earned(c: &Counters) -> Self {
        let mut all = Self::default();
        for (world, fight) in journey::fights() {
            let times = c.beaten.get(&world).copied().unwrap_or(0);
            if times > 0 {
                let shine = if c.golden.contains(&world) { Shine::Gold } else if times >= CLEAN { Shine::Clean } else { Shine::Scuffed };
                all = all.with(fight.part, shine);
            }
        }
        if c.doors.contains_key(&PlanetKind::Home) {
            all.0 |= HOME;
        }
        all
    }

    pub fn with(self, part: Part, shine: Shine) -> Self {
        Self(self.0 & !(3 << bits(part)) | (shine as u16) << bits(part))
    }

    /// How he wears this one, if he has it.
    pub fn shine(self, part: Part) -> Option<Shine> {
        match self.0 >> bits(part) & 3 {
            1 => Some(Shine::Scuffed),
            2 => Some(Shine::Clean),
            3 => Some(Shine::Gold),
            _ => None,
        }
    }

    /// Whether this world is painted on the shell on his back: it is behind him.
    pub fn plate(self, world: PlanetKind) -> bool {
        match journey::fight(world) {
            Some(fight) => self.shine(fight.part).is_some(),
            None => world == PlanetKind::Home && self.0 & HOME != 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Worn {
    pub parts: Parts,
    #[serde(deserialize_with = "crate::save::lenient::or_default")]
    pub hat: Option<HatKind>,
    #[serde(deserialize_with = "crate::save::lenient::or_default")]
    pub dye: Option<DyeKind>,
}

impl Worn {
    /// Whoever this save belongs to, in this suit.
    pub fn of(save: &MetaSave, suit: SuitKind) -> Self {
        Self { parts: Parts::earned(&save.counters), hat: save.hat.filter(|h| save.hats.contains(h)), dye: save.hook(suit).dye() }
    }

    pub fn to_wire(self) -> [u8; 4] {
        let [lo, hi] = self.parts.0.to_le_bytes();
        [lo, hi, self.hat.map_or(0, HatKind::code), self.dye.map_or(0, DyeKind::code)]
    }

    /// Whatever somebody sends, it is something he can wear.
    pub fn from_wire([lo, hi, hat, dye]: [u8; 4]) -> Self {
        Self { parts: Parts(u16::from_le_bytes([lo, hi]) & ALL), hat: HatKind::from_code(hat), dye: DyeKind::from_code(dye) }
    }
}

/// What he earns on the road, buys at the table or takes off the hook he has on from that moment,
/// and everybody sees it. (A sheet that goes on through a door, or comes back with him after he lost
/// the line, was dressed when the run began.)
pub fn keep_up(save: Res<MetaSave>, mut me: Query<&mut PlayerState, With<LocalPlayer>>) {
    let Ok(mut ps) = me.single_mut() else { return };
    let now = Worn::of(&save, ps.character);
    if ps.worn != now {
        ps.worn = now;
    }
}

/// [`Worn`] on the wire, on every astronaut next to his `NetHero`.
#[derive(Component, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NetWorn(pub [u8; 4]);

impl From<Worn> for NetWorn {
    fn from(worn: Worn) -> Self {
        Self(worn.to_wire())
    }
}

pub fn self_check() -> Result<(), String> {
    let mut c = Counters::default();
    if Parts::earned(&c) != Parts::default() || PlanetKind::ALL.into_iter().any(|w| Parts::earned(&c).plate(w)) {
        return Err("worn: somebody who has beaten nobody wears something of theirs".into());
    }
    // once, three times, and all the way from the Moon: every part by itself, and nobody else's
    for (world, fight) in journey::fights() {
        for (times, golden, want) in [(1, false, Shine::Scuffed), (CLEAN, false, Shine::Clean), (1, true, Shine::Gold), (9, true, Shine::Gold)] {
            let mut one = Counters::default();
            one.beaten.insert(world, times);
            if golden {
                one.golden.insert(world);
            }
            let parts = Parts::earned(&one);
            let others = journey::fights().filter(|(w, _)| *w != world).any(|(w, f)| parts.shine(f.part).is_some() || parts.plate(w));
            if parts.shine(fight.part) != Some(want) || !parts.plate(world) || others || parts.plate(PlanetKind::Home) {
                return Err(format!("worn: {times} times on {world:?} is {:?}, not {want:?} ({parts:?})", parts.shine(fight.part)));
            }
        }
        c.beaten.insert(world, 1);
    }
    c.doors.insert(PlanetKind::Home, 1);
    let all = Parts::earned(&c);
    if !all.plate(PlanetKind::Home) || all.plate(PlanetKind::Camp) || journey::fights().any(|(w, _)| !all.plate(w)) {
        return Err(format!("worn: he has been everywhere, and his shell says {all:?}"));
    }
    // there and back over the wire, whoever is on the other end
    for hat in HatKind::ALL.into_iter().map(Some).chain([None]) {
        for dye in DyeKind::ALL.into_iter().map(Some).chain([None]) {
            let worn = Worn { parts: all, hat, dye };
            if Worn::from_wire(worn.to_wire()) != worn {
                return Err(format!("worn: {worn:?} comes out of the wire as {:?}", Worn::from_wire(worn.to_wire())));
            }
        }
    }
    if Worn::from_wire([0; 4]) != Worn::default() || Worn::from_wire([255; 4]).to_wire() != [255, 7, 0, 0] {
        return Err(format!("worn: noise dresses him in {:?}", Worn::from_wire([255; 4])));
    }
    // what is not his he does not wear: a hat he never got, a dye he has not bonked enough for
    let mut save = MetaSave::default();
    save.hat = Some(HatKind::Crown);
    save.dye(SuitKind::Yuki, Some(DyeKind::Golden));
    if Worn::of(&save, SuitKind::Yuki) != Worn::default() {
        return Err(format!("worn: he helps himself to {:?}", Worn::of(&save, SuitKind::Yuki)));
    }
    save.give_hat(HatKind::Crown);
    save.wardrobe.entry(SuitKind::Yuki).or_default().bonks = 40_000;
    save.dye(SuitKind::Yuki, Some(DyeKind::Golden));
    let (yuki, buzz) = (Worn::of(&save, SuitKind::Yuki), Worn::of(&save, SuitKind::Buzz));
    if (yuki.hat, yuki.dye, buzz.hat, buzz.dye) != (Some(HatKind::Crown), Some(DyeKind::Golden), Some(HatKind::Crown), None) {
        return Err(format!("worn: a hat is for every suit and a dye for one: {yuki:?}, {buzz:?}"));
    }
    // he set out in nothing much. What he brings back from the first world he has on when he walks
    // through the door, and nobody else has it on; and what he takes off is off
    let mut w = World::new();
    let bare = PlayerState::new(SuitKind::Yuki, &MetaSave::default());
    let (me, friend) = (w.spawn((bare.clone(), LocalPlayer)).id(), w.spawn(bare).id());
    save.counters.beaten.insert(PlanetKind::Mars, 1);
    let mut kept_up = Schedule::default();
    kept_up.add_systems(keep_up);
    for hat in [Some(HatKind::Crown), None] {
        save.hat = hat;
        w.insert_resource(save.clone());
        kept_up.run(&mut w);
        let on = |who: Entity| w.get::<PlayerState>(who).map(|ps| ps.worn).unwrap_or_default();
        if on(me) != Worn::of(&save, SuitKind::Yuki) || on(me).hat != hat || !on(me).parts.plate(PlanetKind::Mars) || on(friend) != Worn::default() {
            return Err(format!("worn: he has earned {:?}, and has on {:?} (and his friend {:?})", Worn::of(&save, SuitKind::Yuki), on(me), on(friend)));
        }
    }
    Ok(())
}
