//! What is remembered of a run when it is over: who he was, what he had on and in his hands, how far
//! he got, and who got him. The last twelve and the best five. The last twelve walk past in a
//! whiteout (`events::whiteout`), and hang on the washing line at the camp; whoever he tells about,
//! when he says "and it was me", is one of all these (`docs/ACT_FOUR.md` §2).

use super::*;
use crate::met::Who;
use crate::worn::Worn;
use bevy_replicon::postcard;

/// How many ended runs are remembered, and how many of the best.
pub const LAST: usize = 12;
pub const BEST: usize = 5;

/// One run that has ended. A field a later build cannot read is left out of it; a run in a suit it
/// has never heard of goes altogether.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Past {
    pub suit: SuitKind,
    pub worn: Worn,
    pub level: u32,
    /// With their levels, in the order in which he found them.
    #[serde(deserialize_with = "lenient::vec")]
    pub weapons: Vec<(WeaponKind, u32)>,
    /// The tomes he had with him, with their ranks.
    #[serde(deserialize_with = "lenient::vec")]
    pub tomes: Vec<(TomeKind, u32)>,
    /// Where he set out, where it ended, and how many worlds he put behind him on the way.
    #[serde(deserialize_with = "lenient::or_default")]
    pub from: Option<PlanetKind>,
    #[serde(deserialize_with = "lenient::or_default")]
    pub to: Option<PlanetKind>,
    pub worlds: u32,
    pub secs: f32,
    /// His own, not the squad's.
    pub bonks: u64,
    /// He got home, or as far as there was a road.
    pub home: bool,
    /// Who got him, if somebody did and it is known who.
    #[serde(deserialize_with = "lenient::or_default")]
    pub got_by: Option<Who>,
    /// Which run it was (`RunState::run_seed`): somebody who loses the line and comes back is still
    /// in it. (All of a day's tries at the challenge have the same.)
    pub seed: u64,
}

impl Past {
    /// More is known of it than which suit he had on: he can be seen doing it again. (Of the runs
    /// before this was written down there is only the suit.)
    pub fn whole(&self) -> bool {
        !self.weapons.is_empty()
    }

    /// The better the run, the bigger this is. How far he walked counts for more than where it
    /// ended: whoever drops in on the last door gets home as well, and has not put a world behind him.
    fn good(&self) -> (u32, bool, u32, u64) {
        (self.worlds, self.home, self.level, self.bonks)
    }

    /// The rest of a run he had lost the line to: where he set out and what he had done till then
    /// are in the first half, and what became of him in this one.
    fn after(mut self, first: Past) -> Self {
        self.from = first.from;
        self.worlds = self.worlds.saturating_add(first.worlds);
        self.secs += first.secs;
        self.bonks = self.bonks.saturating_add(first.bonks);
        self
    }
}

impl MetaSave {
    /// A run has ended, and this is what there is to say about it. `back` is somebody who had walked
    /// out of it, or lost the line, and got his suit back at the door (`net::Kept`): what is written
    /// down of his first half is made whole.
    pub fn write_down(&mut self, mut run: Past, back: bool) {
        if back {
            let same = |r: &Past| (r.seed, r.suit) == (run.seed, run.suit);
            if let Some(i) = self.runs.iter().rposition(same) {
                let first = self.runs.remove(i);
                self.best.retain(|b| *b != first);
                run = run.after(first);
            }
        }
        if run.whole() {
            // (of two that are as good the newer one is told first)
            let at = self.best.iter().position(|b| run.good() >= b.good()).unwrap_or(self.best.len());
            self.best.insert(at, run.clone());
            self.best.truncate(BEST);
        }
        self.runs.push(run);
        let old = self.runs.len().saturating_sub(LAST);
        self.runs.drain(..old);
    }

    /// Everybody he has ever been, as far as anybody here remembers, the last of them first: his suit
    /// and what he had on.
    pub fn been(&self) -> impl Iterator<Item = (SuitKind, Worn)> + '_ {
        self.runs.iter().rev().map(|r| (r.suit, r.worn))
    }

    /// Until there was more to say about a run, the suit was all that was kept of it.
    pub(super) fn migrate_past(&mut self) {
        let suits = std::mem::take(&mut self.legacy_last_suits);
        if self.runs.is_empty() {
            self.runs = suits.into_iter().map(|suit| Past { suit, ..Default::default() }).collect();
        }
        let old = self.runs.len().saturating_sub(LAST);
        self.runs.drain(..old);
        self.best.retain(Past::whole);
        self.best.truncate(BEST);
    }
}

pub(super) fn self_check() -> Result<(), String> {
    let mut s = MetaSave::default();
    let run = |level: u32, worlds: u32, home: bool| Past { level, worlds, home, weapons: vec![(WeaponKind::Wrench, 3)], ..Default::default() };
    for i in 0..30 {
        // (no. 2 got home from the last world but one)
        s.write_down(run(i % 7, i % 4, i == 2 || i == 3), false);
    }
    let levels: Vec<u32> = s.runs.iter().map(|r| r.level).collect();
    if levels != (18..30).map(|i| i % 7).collect::<Vec<u32>>() {
        return Err(format!("the last twelve runs are not the last twelve: {levels:?}"));
    }
    let best: Vec<(u32, bool, u32)> = s.best.iter().map(|r| (r.worlds, r.home, r.level)).collect();
    if best != [(3, true, 3), (3, false, 6), (3, false, 5), (3, false, 4), (3, false, 2)] {
        return Err(format!("the best five runs are not the best five: {best:?}"));
    }
    // a run nobody knows anything about is in the parade, and is not told as one of the best
    s.write_down(Past { suit: SuitKind::Yuki, level: 99, worlds: 9, home: true, ..Default::default() }, false);
    if s.best[0].level == 99 || s.been().next().map(|b| b.0) != Some(SuitKind::Yuki) || s.been().count() != LAST {
        return Err("a run nobody knows anything about is one of the best, or is forgotten".into());
    }
    // it comes back out of the file as it went in; what a later build has renamed goes, and with a
    // suit nobody knows the whole run
    let mut told = Past {
        suit: SuitKind::Nova,
        worn: Worn { hat: Some(HatKind::Bucket), ..Default::default() },
        tomes: vec![(TomeKind::Damage, 4)],
        from: Some(PlanetKind::Moon),
        to: Some(PlanetKind::Brrrr9),
        secs: 1234.5,
        bonks: 4210,
        got_by: Some(Who::Boss(crate::content::enemies::BossKind::RoverGoneWrong)),
        ..run(31, 3, false)
    };
    s.runs = vec![told.clone()];
    let text = serde_json::to_string(&s).map_err(|e| e.to_string())?;
    let back: MetaSave = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if back.runs != s.runs || back.best != s.best {
        return Err(format!("a run does not come back as it was written down: {:?}", back.runs));
    }
    let renamed = text.replace("RoverGoneWrong", "RoverGoneRight").replace("\"Bucket\"", "\"Pail\"").replace("\"Brrrr9\"", "\"Brrrr10\"");
    let back: MetaSave = serde_json::from_str(&renamed).map_err(|e| format!("a run with somebody new in it does not open: {e}"))?;
    (told.got_by, told.worn.hat, told.to) = (None, None, None);
    if back.runs != [told] {
        return Err(format!("a run with somebody new in it comes back as {:?}", back.runs));
    }
    let back: MetaSave = serde_json::from_str(&text.replace("\"Nova\"", "\"SomeRetiredHero\"")).map_err(|e| format!("a run in a suit nobody knows does not open: {e}"))?;
    if !back.runs.is_empty() || back.best.len() != s.best.len() {
        return Err("a run in a suit nobody knows is somebody else's".into());
    }
    // from one machine to another it goes as it is
    let mut parcel = [0u8; 512];
    let sent = postcard::to_slice(&s.runs[0], &mut parcel).map_err(|e| format!("a run cannot be sent: {e}"))?;
    let back: Past = postcard::from_bytes(sent).map_err(|e| format!("a run that was sent does not arrive: {e}"))?;
    if back != s.runs[0] {
        return Err(format!("a run arrives as {back:?}"));
    }
    // he loses the line on Mars, does somebody else's daily, and comes back: that is one run. (Another
    // try at the same challenge in the same suit is another.)
    let mut s = MetaSave::default();
    let half = |seed, from, to, worlds, bonks, level| Past { seed, from: Some(from), to: Some(to), bonks, secs: 60.0, ..run(level, worlds, false) };
    let (moon, mars, dark) = (PlanetKind::Moon, PlanetKind::Mars, PlanetKind::DarkMoon);
    s.write_down(half(7, moon, mars, 1, 300, 12), false);
    s.write_down(half(8, moon, moon, 0, 40, 3), false);
    let end = Past { got_by: Some(Who::Boss(crate::content::enemies::BossKind::Anubot)), ..half(7, mars, dark, 2, 500, 25) };
    s.write_down(end.clone(), true);
    let whole = Past { from: Some(moon), worlds: 3, bonks: 800, secs: 120.0, ..end };
    if s.runs != [half(8, moon, moon, 0, 40, 3), whole.clone()] || s.best != [whole, half(8, moon, moon, 0, 40, 3)] {
        return Err(format!("somebody who lost the line in the middle of a run has done {:?}, and his best are {:?}", s.runs, s.best));
    }
    s.write_down(half(8, moon, moon, 0, 40, 3), false);
    if s.runs.len() != 3 {
        return Err("two tries at one day's challenge are one".into());
    }
    Ok(())
}
