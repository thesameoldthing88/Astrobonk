//! WHAT IS KEPT of all this, in his save and nobody else's: how often he has been Home, what he has
//! been told already, which postcards he has found, and whom he has put into the ring of which world.

use crate::content::journey;
use crate::content::planets::PlanetKind;
use crate::met::Who;
use crate::run::RunState;
use crate::save::MetaSave;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Memory {
    /// How often he has got as far as the last note.
    pub times: u32,
    /// The lines he has heard that are not said twice before everything has been said once: the
    /// names they have in the script.
    pub told: HashSet<String>,
    /// Which of the nine postcards he has found: a bit each.
    pub cards: u16,
    /// He has died, and has not woken up yet.
    pub asleep: bool,
    /// How often he has woken up at the wreck, and who got him the last few times, the last one last.
    pub woke: u32,
    #[serde(deserialize_with = "crate::save::lenient::vec")]
    pub by: Vec<Who>,
    /// Whom he has knocked into the ring of each world, and how many of them, on all his runs.
    #[serde(deserialize_with = "crate::save::lenient::map")]
    pub rings: HashMap<PlanetKind, HashMap<Who, u32>>,
}

impl Memory {
    /// Everybody he has put up there, together.
    pub fn ring(&self, world: PlanetKind) -> u32 {
        self.rings.get(&world).map_or(0, |r| r.values().sum())
    }

    /// Out of these lines one he has not been told; when he has been told them all, they are all new.
    pub fn next<'a>(&mut self, of: &[&'a str], dice: f32) -> Option<&'a str> {
        let fresh = |told: &HashSet<String>| of.iter().copied().filter(|l| !told.contains(*l)).collect::<Vec<_>>();
        let mut left = fresh(&self.told);
        if left.is_empty() {
            of.iter().for_each(|l| {
                self.told.remove(*l);
            });
            left = fresh(&self.told);
        }
        let one = left.get(((dice * left.len() as f32) as usize).min(left.len().saturating_sub(1))).copied()?;
        self.told.insert(one.to_string());
        Some(one)
    }
}

/// What of `RunState::met` has been written down already, and for which world of which run.
#[derive(Default)]
pub struct Counted {
    at: Option<(u64, usize)>,
    /// (a joiner hears about the last of them a little after they have left)
    had: HashMap<Who, u64>,
}

/// Every machine: whoever he bonks goes into the ring of the world he does it on.
pub fn remembers(run: Res<RunState>, mut save: ResMut<MetaSave>, mut c: Local<Counted>) {
    let at = (run.run_seed, run.stage);
    if c.at.is_none_or(|a| a.0 != at.0) {
        c.had = HashMap::new();
    }
    c.at = Some(at);
    let world = journey::stop(run.stage).world;
    let more: Vec<(Who, u32)> = run.met.scores.iter().map(|(w, s)| (*w, s.bonked.saturating_sub(c.had.get(w).copied().unwrap_or(0)) as u32)).filter(|(_, n)| *n > 0).collect();
    if more.is_empty() {
        return;
    }
    // (it goes to the disk with the rest, when the run is banked or he goes through a door)
    let ring = save.bypass_change_detection().home.rings.entry(world).or_default();
    for (who, n) in more {
        *ring.entry(who).or_default() += n;
        *c.had.entry(who).or_default() += n as u64;
    }
}

pub fn self_check() -> Result<(), String> {
    let mut m = Memory::default();
    let of = ["a", "b", "c"];
    for round in 0..3 {
        let mut said: Vec<&str> = (0..3).filter_map(|i| m.next(&of, (i as f32 * 0.37 + round as f32 * 0.21).fract())).collect();
        said.sort();
        if said != of {
            return Err(format!("Home: something is said twice before everything is said once: {said:?}"));
        }
    }
    m.cards = 0b1_0000_0001;
    m.rings.entry(PlanetKind::Mars).or_default().insert(Who::Boss(crate::content::enemies::BossKind::Anubot), 2);
    m.by.push(Who::Enemy(crate::content::enemies::EnemyKind::Rollo));
    let back = serde_json::to_string(&m).ok().and_then(|s| serde_json::from_str::<Memory>(&s).ok());
    if back.as_ref() != Some(&m) || m.ring(PlanetKind::Mars) != 2 {
        return Err("Home: what he remembers does not come back out of the file".into());
    }
    Ok(())
}
