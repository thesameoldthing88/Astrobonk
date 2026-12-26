//! What is remembered of a run when it is over: who he was, what he had on and in his hands, how far
//! he got, and who got him. The last twelve and the best five. The last twelve walk past in a
//! whiteout (`events::whiteout`), and hang on the washing line at the camp; whoever he tells about,
//! when he says "and it was me", is one of all these (`docs/ACT_FOUR.md` §2).

use super::*;
use crate::met::Who;
use crate::worn::Worn;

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
}

impl Past {
    /// More is known of it than which suit he had on: he can be seen doing it again. (Of the runs
    /// before this was written down there is only the suit.)
    pub fn whole(&self) -> bool {
        !self.weapons.is_empty()
    }

    /// The better the run, the bigger this is.
    fn good(&self) -> (bool, u32, u32, u64) {
        (self.home, self.worlds, self.level, self.bonks)
    }
}

impl MetaSave {
    /// A run has ended, and this is what there is to say about it.
    pub fn write_down(&mut self, run: Past) {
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
        s.write_down(run(i % 7, i % 4, i == 3));
    }
    let levels: Vec<u32> = s.runs.iter().map(|r| r.level).collect();
    if levels != (18..30).map(|i| i % 7).collect::<Vec<u32>>() {
        return Err(format!("the last twelve runs are not the last twelve: {levels:?}"));
    }
    let best: Vec<(bool, u32, u32)> = s.best.iter().map(|r| (r.home, r.worlds, r.level)).collect();
    if best.len() != BEST || best[0] != (true, 3, 3) || best.windows(2).any(|w| w[0] < w[1]) || best[1..] != [(false, 3, 6), (false, 3, 5), (false, 3, 4), (false, 3, 2)][..] {
        return Err(format!("the best five runs are not the best five: {best:?}"));
    }
    // a run nobody knows anything about is in the parade, and is not told as one of the best
    s.write_down(Past { suit: SuitKind::Yuki, level: 99, home: true, ..Default::default() });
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
    Ok(())
}
