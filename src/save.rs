//! Persistent meta progression: silver, unlocks, tome levels, quest counters.

mod ages;
mod past;

pub use past::{Past, LAST};

use crate::config;
use crate::content::characters::SuitKind;
use crate::content::dyes::{self, DyeKind};
use crate::content::enemies::{BossKind, EnemyKind};
use crate::content::hats::{self, HatKind};
use crate::content::journey;
use crate::content::palettes::Palette;
use crate::content::planets::PlanetKind;
use crate::content::quests::{QuestKind, Reward};
use crate::content::tomes::TomeKind;
use crate::content::weapons::WeaponKind;
use crate::met::{Score, Who};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Lifetime counters the quests read. `#[serde(default)]` like every other save struct: a
/// counter added in a later build must load as 0 from an older save, never fail the file
/// (M13 — that used to start a fresh save over the player's progress).
#[derive(Resource, Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Counters {
    pub kills: u64,
    pub pots: u64,
    pub chests: u64,
    pub shrines: u64,
    pub gold: u64,
    pub evolves: u64,
    pub best_level: u32,
    pub static_secs_best: f32,
    pub runs_started: u64,
    pub runs_won: u64,
    pub chimp_freed: bool,
    /// The longest he has ever lasted, in seconds.
    pub furthest_secs: f32,
    /// How many times Mission Control has told him how the turtle is (`voice`).
    pub turtle_reports: u32,
    /// How often he has beaten whoever waits on each world. Once, and it is behind him for good.
    #[serde(deserialize_with = "lenient::map")]
    pub beaten: HashMap<PlanetKind, u32>,
    /// The worlds he has got through on a run that began on the Moon.
    #[serde(deserialize_with = "lenient::set")]
    pub golden: HashSet<PlanetKind>,
    /// How often he has gone in at each world's door (`passage`).
    #[serde(deserialize_with = "lenient::map")]
    pub doors: HashMap<PlanetKind, u32>,
    /// The most worlds he has put behind him in one run.
    pub best_road: u32,
    /// What there was before there was a road: (world, tier), and from the Moon a tier was a chain
    /// of so many worlds. Read, never written: `migrate` folds it into the four above.
    #[serde(rename = "cleared", deserialize_with = "lenient::set", skip_serializing)]
    pub(crate) legacy_cleared: HashSet<(PlanetKind, u32)>,
}

impl Counters {
    /// He has beaten whoever waits there: the world is behind him.
    pub fn behind(&self, world: PlanetKind) -> bool {
        self.beaten.contains_key(&world)
    }

    /// How many worlds are behind him.
    pub fn worlds_behind(&self) -> usize {
        journey::fights().filter(|(w, _)| self.behind(*w)).count()
    }

    /// All of them are, and so the last door goes home: he has a piece of the mast from each.
    pub fn way_is_open(&self) -> bool {
        journey::fights().all(|(w, _)| self.behind(w))
    }
}

/// Tolerant loading for the save's content-keyed fields (M13). Suits, weapons, planets,
/// tomes, quests and palettes are stored by NAME; one renamed or removed in a later build
/// used to fail the whole parse. Now the entry this build cannot read is dropped on its own
/// and everything around it loads.
pub(crate) mod lenient {
    use serde::de::DeserializeOwned;
    use serde::{Deserialize, Deserializer};
    use serde_json::Value;
    use std::collections::{HashMap, HashSet};
    use std::hash::Hash;

    // (All of this is about a file somebody may have written years ago. What two machines of the
    // same build say to each other is read as it is: there is no `Value` in it.)

    pub fn set<'de, D: Deserializer<'de>, T: DeserializeOwned + Eq + Hash>(d: D) -> Result<HashSet<T>, D::Error> {
        if !d.is_human_readable() {
            return Deserialize::deserialize(d);
        }
        Ok(Vec::<Value>::deserialize(d)?.into_iter().filter_map(|v| T::deserialize(v).ok()).collect())
    }

    pub fn vec<'de, D: Deserializer<'de>, T: DeserializeOwned>(d: D) -> Result<Vec<T>, D::Error> {
        if !d.is_human_readable() {
            return Deserialize::deserialize(d);
        }
        Ok(Vec::<Value>::deserialize(d)?.into_iter().filter_map(|v| T::deserialize(v).ok()).collect())
    }

    /// A JSON object keyed by an enum's name (`serde_json` writes unit variants as strings).
    pub fn map<'de, D: Deserializer<'de>, K: DeserializeOwned + Eq + Hash, V: DeserializeOwned>(
        d: D,
    ) -> Result<HashMap<K, V>, D::Error> {
        if !d.is_human_readable() {
            return Deserialize::deserialize(d);
        }
        Ok(serde_json::Map::<String, Value>::deserialize(d)?
            .into_iter()
            .filter_map(|(k, v)| Some((K::deserialize(Value::String(k)).ok()?, V::deserialize(v).ok()?)))
            .collect())
    }

    /// A world, by itself or the way it was written while it had a tier: `["Moon", 2]`.
    pub fn world<'de, D: Deserializer<'de>>(d: D) -> Result<Option<crate::content::planets::PlanetKind>, D::Error> {
        if !d.is_human_readable() {
            return Deserialize::deserialize(d);
        }
        let v = Value::deserialize(d)?;
        let name = if let Value::Array(pair) = &v { pair.first().cloned().unwrap_or_default() } else { v };
        Ok(Deserialize::deserialize(name).ok())
    }

    /// A single value this build can't read falls back to its default.
    pub fn or_default<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(d: D) -> Result<T, D::Error> {
        if !d.is_human_readable() {
            return T::deserialize(d);
        }
        Ok(T::deserialize(Value::deserialize(d)?).unwrap_or_default())
    }
}

/// How floating damage numbers are drawn (GDD §13 "Toggle: Full / Merged-only /
/// Crits-only / Off"). Heal and DODGE readouts are about the player, not damage dealt, so
/// only Off hides them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NumberMode {
    /// Every hit, coalescing only per the §13 rule (0.3 m / 0.1 s) or when the screen is
    /// crowded.
    #[default]
    Full,
    /// Every nearby hit folds into a running sum — totals, never individual hits.
    Merged,
    CritsOnly,
    Off,
}

impl NumberMode {
    pub const ALL: [NumberMode; 4] = [NumberMode::Full, NumberMode::Merged, NumberMode::CritsOnly, NumberMode::Off];

    pub fn name(&self) -> &'static str {
        match self {
            NumberMode::Full => "FULL",
            NumberMode::Merged => "MERGED ONLY",
            NumberMode::CritsOnly => "CRITS ONLY",
            NumberMode::Off => "OFF",
        }
    }
}

/// Accessibility settings (GDD §13). Presentation only — each machine reads its own, so in
/// co-op every player sees the game their way; none of it touches the simulation.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Accessibility {
    /// Colorblind palette for the colors that carry meaning (danger, rarity).
    #[serde(deserialize_with = "lenient::or_default")]
    pub palette: Palette,
    /// "Danger = white outline": every telegraph, aim line and enemy shot gets a white hull.
    pub high_contrast: bool,
    /// Kills the evolution white-flash, clamps bloom, greys the hit-flash, dims particles and
    /// the hurt tint.
    pub flash_reduction: bool,
    /// Nothing strobes faster than 3/s: hit-flashes, death bursts and telegraph pulses are
    /// rate-limited; STORM CORE / Tesla zaps become dim slow fades and the DEATH RAY a dim
    /// see-through beam, under clamped bloom.
    pub photosensitive: bool,
    /// Bevy `UiScale`, `UI_SCALE_MIN..=UI_SCALE_MAX`.
    pub ui_scale: f32,
    /// Whatever is said aloud is also printed.
    pub captions: bool,
    #[serde(deserialize_with = "lenient::or_default")]
    pub numbers: NumberMode,
    /// Damage-number size multiplier, `NUMBER_SIZE_MIN..=NUMBER_SIZE_MAX`.
    pub number_size: f32,
}

impl Default for Accessibility {
    fn default() -> Self {
        Self {
            palette: Palette::Standard,
            high_contrast: false,
            flash_reduction: false,
            photosensitive: false,
            ui_scale: 1.0,
            captions: true,
            numbers: NumberMode::Full,
            number_size: 1.0,
        }
    }
}

/// "Difficulty as options, not menus" (GDD §13): independent sliders layered on top of the
/// canon Difficulty/Cursed systems. They only ever EASE the run, and a run that used any of
/// them is flagged (`RunState::assisted`) — it still earns Silver, but its daily score is
/// kept apart from the unassisted board. In co-op the HOST's options govern the run.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(default)]
pub struct AssistOptions {
    /// Spawn-rate and live-cap multiplier, `ASSIST_DENSITY_MIN..=1`.
    pub enemy_density: f32,
    /// Multiplier on every hit an astronaut takes, `ASSIST_DAMAGE_MIN..=1`.
    pub enemy_damage: f32,
    /// "One more chance": each astronaut survives one would-be-lethal hit per run.
    pub revive_token: bool,
}

impl Default for AssistOptions {
    fn default() -> Self {
        Self { enemy_density: 1.0, enemy_damage: 1.0, revive_token: false }
    }
}

impl AssistOptions {
    /// Any option away from canon — the test that flags a run.
    pub fn is_assisted(&self) -> bool {
        self.enemy_density < 0.999 || self.enemy_damage < 0.999 || self.revive_token
    }

    /// Into range. The sliders cannot leave it, but a hand-edited save (or a future build's
    /// save opened by this one) can.
    pub fn clamped(self) -> Self {
        let fix = |v: f32, min: f32| if v.is_finite() { v.clamp(min, 1.0) } else { 1.0 };
        Self {
            enemy_density: fix(self.enemy_density, config::ASSIST_DENSITY_MIN),
            enemy_damage: fix(self.enemy_damage, config::ASSIST_DAMAGE_MIN),
            revive_token: self.revive_token,
        }
    }

    /// One line for the results screen and the HUD tag, e.g. "density 50% · damage 70%".
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.enemy_density < 0.999 {
            parts.push(format!("enemy density {:.0}%", self.enemy_density * 100.0));
        }
        if self.enemy_damage < 0.999 {
            parts.push(format!("enemy damage {:.0}%", self.enemy_damage * 100.0));
        }
        if self.revive_token {
            parts.push("one more chance".to_string());
        }
        parts.join(" / ")
    }
}

/// Save-format generation `migrate()` brings every save up to. 1: tomes went from 20 levels
/// to 10 ranks (P05). Bump when a stored value's MEANING changes; a new field alone needs no
/// bump (`#[serde(default)]` covers it).
/// 2 (P32): the hero roster became the Suit Wardrobe, `unlocked_chars` -> `unlocked_suits`.
/// 3: the first run's lessons are counted one by one; before, any run at all was all of them.
/// 4: the road: the worlds behind him, where there were tiers cleared.
pub const SAVE_VERSION: u32 = 4;

#[derive(Resource, Serialize, Deserialize, Clone, Debug)]
#[serde(default)] // missing fields (e.g. from older saves) fall back to Default — never wipe progress
pub struct MetaSave {
    /// See `SAVE_VERSION`. Field-level default (0) rather than the struct's: a save written
    /// before the field existed is the OLDEST format, not the current one.
    #[serde(default)]
    pub version: u32,
    pub silver: u64,
    /// Rank per tome, 0..=TOME_MAX_RANK.
    #[serde(deserialize_with = "lenient::map")]
    pub tome_levels: HashMap<TomeKind, u32>,
    #[serde(deserialize_with = "lenient::vec")]
    pub tome_loadout: Vec<TomeKind>,
    /// Loadout slots: TOME_BASE_SLOTS plus quest rewards (P21 adds more of those).
    pub tome_slots: u32,
    /// The suits in the wardrobe.
    #[serde(deserialize_with = "lenient::set")]
    pub unlocked_suits: HashSet<SuitKind>,
    /// What saves before P32 called `unlocked_suits` (the twelve were heroes then). Read,
    /// never written: `migrate` folds it into the wardrobe.
    #[serde(rename = "unlocked_chars", deserialize_with = "lenient::set", skip_serializing)]
    pub(crate) legacy_unlocked_chars: HashSet<SuitKind>,
    #[serde(deserialize_with = "lenient::set")]
    pub unlocked_weapons: HashSet<WeaponKind>,
    #[serde(deserialize_with = "lenient::set")]
    pub unlocked_planets: HashSet<PlanetKind>,
    #[serde(deserialize_with = "lenient::set")]
    pub quests_done: HashSet<QuestKind>,
    pub counters: Counters,
    pub volume: f32,
    // --- settings ---
    pub music_volume: f32,
    pub sfx_volume: f32,
    /// Everybody who talks.
    pub voice_volume: f32,
    pub sensitivity: f32, // camera-sensitivity multiplier
    /// Which key does what, and how his sticks are (`input.rs`): only what he has changed.
    #[serde(deserialize_with = "lenient::or_default")]
    pub hands: crate::input::Habits,
    pub shake_scale: f32, // screenshake slider, 0..=1 (§13 "0–100%")
    pub fullscreen: bool, // the whole screen, or a window (`screen.rs`)
    /// How many pixels the world is painted with, as a share of the screen's side: 0 leaves it to
    /// the clock (`picture.rs`), which keeps where it ended up next to it.
    pub picture: f32,
    pub picture_auto: f32,
    /// How many of them a second (`pace.rs`).
    #[serde(deserialize_with = "lenient::or_default")]
    pub pace: crate::pace::Pace,
    pub accessibility: Accessibility,
    pub assist: AssistOptions,
    // --- daily seeded planet ---
    pub daily_day: u64,   // day-number of the last daily played
    pub daily_best: u64,  // best score on that day
    /// Best ASSISTED score on that day — kept apart so assists never touch the real board.
    pub daily_best_assisted: u64,
    /// The first run's lessons: how many he has had, and whether that was all of them
    /// (`tutorial.rs`).
    pub lessons: usize,
    pub tutorial_done: bool,
    /// What he wore and where he went the last time, and whom he tried to join: what is laid out
    /// for him when he opens the game again ([`Self::remember`]).
    #[serde(deserialize_with = "lenient::or_default")]
    pub last_suit: Option<SuitKind>,
    #[serde(deserialize_with = "lenient::world")]
    pub last_trip: Option<PlanetKind>,
    #[serde(deserialize_with = "lenient::or_default")]
    pub last_address: String,
    /// The last runs that ended, the oldest first, and the best there ever were, the best first
    /// ([`Self::write_down`]).
    #[serde(deserialize_with = "lenient::vec")]
    pub runs: Vec<Past>,
    #[serde(deserialize_with = "lenient::vec")]
    pub best: Vec<Past>,
    /// The suits of the last runs, which was all that was kept of them once. Read, never written:
    /// `migrate_past` makes runs of them.
    #[serde(rename = "last_suits", deserialize_with = "lenient::vec", skip_serializing)]
    pub(crate) legacy_last_suits: Vec<SuitKind>,
    /// Whom he has met, and how it went (`met`).
    #[serde(deserialize_with = "lenient::map")]
    pub met: HashMap<Who, Score>,
    /// What each suit has to show for itself ([`Hook`]).
    #[serde(deserialize_with = "lenient::map")]
    pub wardrobe: HashMap<SuitKind, Hook>,
    /// The hats that are his, and the one he has on, on every suit.
    #[serde(deserialize_with = "lenient::set")]
    pub hats: HashSet<HatKind>,
    #[serde(deserialize_with = "lenient::or_default")]
    pub hat: Option<HatKind>,
    /// What is kept of Home (`garden::memory`).
    #[serde(deserialize_with = "lenient::or_default")]
    pub home: crate::garden::memory::Memory,
}

/// What hangs on a suit's hook in the wardrobe.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Hook {
    /// The bonks done in it: its stars (`dyes::stars`).
    pub bonks: u64,
    /// The biggest story that was believed of him in it (`docs/ACT_FOUR.md` §1).
    pub story: u32,
    /// The dye it is in. Ask [`Self::dye`].
    #[serde(deserialize_with = "lenient::or_default")]
    pub dyed: Option<DyeKind>,
}

impl Hook {
    pub fn stars(self) -> usize {
        dyes::stars(self.bonks)
    }

    /// The dye it is in, if it has the star for it.
    pub fn dye(self) -> Option<DyeKind> {
        self.dyed.filter(|d| d.star() <= self.stars())
    }
}

impl Default for MetaSave {
    fn default() -> Self {
        let unlocked_suits: HashSet<SuitKind> = SuitKind::ALL.into_iter().filter(|k| k.starts_unlocked()).collect();
        let mut unlocked_weapons = HashSet::new();
        // Signature weapons of the starting roster + a couple of drops.
        for w in [
            WeaponKind::Wrench,
            WeaponKind::LaserPistol,
            WeaponKind::RivetGun,
            WeaponKind::Kunai,
            WeaponKind::Boomerang,
            WeaponKind::MiningLaser,
            // Batch-1 weapons available in the level-up pool from the start.
            WeaponKind::MeatballComet,
            WeaponKind::StaticCling,
            WeaponKind::RicochetDisc,
            WeaponKind::SonicWhoopee,
            WeaponKind::CosmonautsBell,
            WeaponKind::YoYo,
        ] {
            unlocked_weapons.insert(w);
        }
        // (what else is in here was given away once: Mars used to be open from the start, and then
        // it was a quest's prize. Now the road opens them, one after the other: `is_open`)
        let unlocked_planets = HashSet::from([PlanetKind::Moon]);
        Self {
            version: SAVE_VERSION,
            silver: 0,
            tome_levels: HashMap::new(),
            // empty: a new player owns no tome, and the first rank of one slots it
            // (`buy_tome`) — never three unowned rank-0 tomes squatting in the slots
            tome_loadout: Vec::new(),
            tome_slots: config::TOME_BASE_SLOTS,
            unlocked_suits,
            legacy_unlocked_chars: HashSet::new(),
            unlocked_weapons,
            unlocked_planets,
            quests_done: HashSet::new(),
            counters: Counters::default(),
            volume: 0.7,
            music_volume: 1.0,
            sfx_volume: 1.0,
            voice_volume: 1.0,
            sensitivity: 1.0,
            hands: crate::input::Habits::default(),
            shake_scale: 1.0,
            fullscreen: true,
            picture: crate::picture::AUTO,
            picture_auto: 1.0,
            pace: crate::pace::Pace::default(),
            accessibility: Accessibility::default(),
            assist: AssistOptions::default(),
            daily_day: 0,
            daily_best: 0,
            daily_best_assisted: 0,
            lessons: 0,
            tutorial_done: false,
            last_suit: None,
            last_trip: None,
            last_address: String::new(),
            runs: Vec::new(),
            best: Vec::new(),
            legacy_last_suits: Vec::new(),
            met: HashMap::new(),
            wardrobe: HashMap::new(),
            hats: HashSet::new(),
            hat: None,
            home: Default::default(),
        }
    }
}

/// What he has to wear, and what he has on (`worn::Worn::of`). None of it writes the save.
impl MetaSave {
    pub fn hook(&self, suit: SuitKind) -> Hook {
        self.wardrobe.get(&suit).copied().unwrap_or_default()
    }

    /// A hat is his from now on. False if it was already.
    pub fn give_hat(&mut self, hat: HatKind) -> bool {
        self.hats.insert(hat)
    }

    /// What this one costs him at the folding table: nothing to be had for silver, or not yet, or
    /// his already, is None.
    pub fn hat_price(&self, hat: HatKind) -> Option<u64> {
        match hat.def().by {
            hats::By::Silver(price, after) if !self.hats.contains(&hat) && after.is_none_or(|w| self.counters.behind(w)) => Some(price),
            _ => None,
        }
    }

    pub fn buy_hat(&mut self, hat: HatKind) -> bool {
        let Some(price) = self.hat_price(hat).filter(|p| *p <= self.silver) else { return false };
        self.silver -= price;
        self.give_hat(hat)
    }

    /// He puts it on, or takes off what he has on. False if it is not his.
    pub fn wear(&mut self, hat: Option<HatKind>) -> bool {
        let his = hat.is_none_or(|h| self.hats.contains(&h));
        if his {
            self.hat = hat;
        }
        his
    }

    /// This suit in that dye, or as it was made. False if it has not got the star for it.
    pub fn dye(&mut self, suit: SuitKind, dye: Option<DyeKind>) -> bool {
        let earned = dye.is_none_or(|d| d.star() <= self.hook(suit).stars());
        if earned && self.hook(suit).dyed != dye {
            self.wardrobe.entry(suit).or_default().dyed = dye;
        }
        earned
    }
}

fn save_path() -> PathBuf {
    crate::home::folder().join(config::SAVE_FILE)
}

/// `save.json` with something behind it.
fn beside(path: &Path, what: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(what);
    name.into()
}

/// Out of the way with a save nobody could read, to `save.json.bak-<unix secs>`: the next second that is
/// free, so that nothing is ever put on top of what was set aside before.
fn set_aside(path: &Path) -> std::io::Result<PathBuf> {
    let mut secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    while beside(path, &format!(".bak-{secs}")).exists() {
        secs += 1;
    }
    let there = beside(path, &format!(".bak-{secs}"));
    std::fs::rename(path, &there).map(|_| there)
}

/// This evening is played by a bot (`headless`), and nothing of it belongs in anybody's save.
static NOBODYS: AtomicBool = AtomicBool::new(false);

pub fn write_nothing_down() {
    NOBODYS.store(true, Ordering::Relaxed);
}

/// The save could be neither read nor moved when the game started (another program had it open,
/// say). Nothing is written in its place until it has been moved after all.
static IN_THE_WAY: AtomicBool = AtomicBool::new(false);

/// `MetaSave::fullscreen`, for whoever has to know it before there is anything to load a save
/// into. Only looks: a save that cannot be read is `load_from`'s business.
pub fn wants_the_screen() -> bool {
    let text = std::fs::read_to_string(save_path()).unwrap_or_default();
    let save: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    save.get("fullscreen").and_then(|v| v.as_bool()).unwrap_or(true)
}

impl MetaSave {
    pub fn load() -> Self {
        let (save, stuck) = Self::load_from(&save_path());
        IN_THE_WAY.store(stuck, Ordering::Relaxed);
        save
    }

    /// Load (and migrate) the save at `path`, and whether something is there that must not be
    /// written over. Only a file that is not there means a new player. One that nobody can read
    /// is set aside, never overwritten, and he goes on from `save.json.last`: the copy that is
    /// made each time a save has been read, so what is missing is the session after it (M13).
    pub(crate) fn load_from(path: &Path) -> (Self, bool) {
        let read = |p: &Path| -> Result<Option<Self>, String> {
            use std::io::ErrorKind::{InvalidData, NotFound};
            let mut tries = 0;
            loop {
                match std::fs::read_to_string(p) {
                    Ok(text) => return serde_json::from_str(&text).map(Some).map_err(|e| e.to_string()),
                    Err(e) if e.kind() == NotFound => return Ok(None),
                    // (a virus scanner has a look at it, or a backup: they are done in a moment)
                    Err(e) if e.kind() != InvalidData && tries < 5 => std::thread::sleep(std::time::Duration::from_millis(40)),
                    Err(e) => return Err(e.to_string()),
                }
                tries += 1;
            }
        };
        let last = beside(path, ".last");
        let (found, stuck) = match read(path) {
            Ok(Some(save)) => {
                let _ = std::fs::copy(path, &last);
                (Some(save), false)
            }
            Ok(None) => (None, false),
            Err(why) => {
                let aside = set_aside(path);
                let before = read(&last).ok().flatten();
                if aside.is_ok() && before.is_some() {
                    // (it is there for the next start as well, whether anything is saved tonight or not)
                    let _ = std::fs::copy(&last, path);
                }
                let said = format!(
                    "SAVE could not be read ({why}); {}; {}",
                    aside.as_ref().map_or_else(|e| format!("and not be set aside ({e})"), |p| format!("kept as {}", p.display())),
                    if before.is_some() { "going on from the copy of last time" } else { "starting fresh" },
                );
                warn!("{said}");
                crate::playlog::line(said);
                (before, aside.is_err())
            }
        };
        let mut s = found.unwrap_or_default();
        s.migrate();
        (s, stuck)
    }

    /// Fold in content that ships unlocked-by-default so existing saves gain
    /// newly added starter suits/weapons without wiping progress.
    pub(crate) fn migrate(&mut self) {
        let fresh = Self::default();
        self.migrate_suits(&fresh);
        self.migrate_hats();
        for w in &fresh.unlocked_weapons {
            self.unlocked_weapons.insert(*w);
        }
        for p in &fresh.unlocked_planets {
            self.unlocked_planets.insert(*p);
        }
        // (one run used to be all the lessons there were)
        if self.version < 3 && self.counters.runs_started > 0 {
            self.tutorial_done = true;
        }
        // The shake slider was 0–150% before §13 pinned it to 0–100% (100% is the canon
        // budget that keeps the camera inside its 1.8° clamp).
        self.shake_scale = if self.shake_scale.is_finite() { self.shake_scale.clamp(0.0, 1.0) } else { 1.0 };
        if !(0.25..=1.0).contains(&self.picture) {
            self.picture = crate::picture::AUTO;
        }
        if !(0.25..=1.0).contains(&self.picture_auto) {
            self.picture_auto = 1.0;
        }
        let a = &mut self.accessibility;
        a.ui_scale = if a.ui_scale.is_finite() { a.ui_scale.clamp(config::UI_SCALE_MIN, config::UI_SCALE_MAX) } else { 1.0 };
        a.number_size = if a.number_size.is_finite() {
            a.number_size.clamp(config::NUMBER_SIZE_MIN, config::NUMBER_SIZE_MAX)
        } else {
            1.0
        };
        self.assist = self.assist.clamped();
        self.hands.mend();
        self.migrate_road();
        self.migrate_past();
        self.migrate_tomes();
        self.version = SAVE_VERSION;
    }

    /// The wardrobe keeps every suit this profile ever had: the pre-P32 hero unlocks, the
    /// starters, and every suit a completed quest grants (re-derived, like tome slots, so
    /// a suit can never be lost to a save written between a quest and its unlock).
    fn migrate_suits(&mut self, fresh: &Self) {
        let legacy = std::mem::take(&mut self.legacy_unlocked_chars);
        self.unlocked_suits.extend(legacy);
        self.unlocked_suits.extend(fresh.unlocked_suits.iter().copied());
        let earned: Vec<SuitKind> = self
            .quests_done
            .iter()
            .flat_map(|q| q.def().rewards.iter())
            .filter_map(|r| match r {
                Reward::UnlockSuit(k) => Some(*k),
                _ => None,
            })
            .collect();
        self.unlocked_suits.extend(earned);
    }

    /// ...and so does the hat rack: a quest that was done before there was a hat in it owes him one.
    fn migrate_hats(&mut self) {
        let earned = self.quests_done.iter().flat_map(|q| q.def().rewards.iter());
        self.hats.extend(earned.filter_map(|r| match r {
            Reward::Hat(h) => Some(*h),
            _ => None,
        }));
    }

    /// Whatever he had cleared is behind him. From the Moon a tier was a chain of worlds (tier 2 the
    /// Moon and Mars, tier 3 the Dark Moon as well), from anywhere else it was that one world. How
    /// often he had beaten each of them nobody ever wrote down: once is what is certain.
    fn migrate_road(&mut self) {
        const CHAIN: [PlanetKind; 3] = [PlanetKind::Moon, PlanetKind::Mars, PlanetKind::DarkMoon];
        let c = &mut self.counters;
        let mut cleared = std::mem::take(&mut c.legacy_cleared);
        // (and what a quest was paid for he did, whatever else has become of the file)
        let paid = [
            (QuestKind::ClearMoonT1, (PlanetKind::Moon, 1)),
            (QuestKind::ClearMoonT2, (PlanetKind::Moon, 2)),
            (QuestKind::ClearMoonT3, (PlanetKind::Moon, 3)),
            (QuestKind::ClearMarsT1, (PlanetKind::Mars, 1)),
        ];
        if self.version < 4 {
            cleared.extend(paid.iter().filter(|(q, _)| self.quests_done.contains(q)).map(|(_, c)| *c));
        }
        for (world, tier) in cleared {
            let n = (tier as usize).clamp(1, CHAIN.len());
            let whole = if world == PlanetKind::Moon { &CHAIN[..n] } else { &[world][..] };
            for w in whole {
                c.beaten.entry(*w).or_insert(1);
                if world == PlanetKind::Moon {
                    c.golden.insert(*w);
                }
            }
            c.best_road = c.best_road.max(whole.len() as u32);
        }
        c.beaten.retain(|w, n| *n > 0 && journey::fight(*w).is_some());
    }

    /// Tomes: 20 levels became 10 ranks worth two levels each (P05), so an old level L is
    /// rank ⌈L/2⌉ — rounded UP, so no tome ever loses power it was paid for. The loadout
    /// grew from 3 base slots to TOME_BASE_SLOTS; slots are re-derived from the quests that
    /// granted them, keeping any extra an older build handed out.
    fn migrate_tomes(&mut self) {
        if self.version < 1 {
            for rank in self.tome_levels.values_mut() {
                *rank = rank.div_ceil(2);
            }
        }
        for rank in self.tome_levels.values_mut() {
            *rank = (*rank).min(config::TOME_MAX_RANK);
        }
        let earned = self
            .quests_done
            .iter()
            .flat_map(|q| q.def().rewards.iter())
            .filter(|r| matches!(r, Reward::TomeSlot))
            .count() as u32;
        self.tome_slots = self.tome_slots.max(config::TOME_BASE_SLOTS + earned).min(config::TOME_SLOTS_MAX);
        // Old defaults slotted Damage/Health/XP before any was bought, and a hand-edited or
        // corrupt loadout can hold anything: keep only owned tomes, once each, within the
        // slots.
        let ranks = self.tome_levels.clone();
        let mut seen = HashSet::new();
        self.tome_loadout.retain(|t| ranks.get(t).is_some_and(|r| *r > 0) && seen.insert(*t));
        self.tome_loadout.truncate(self.tome_slots as usize);
    }

    pub fn save(&self) {
        if NOBODYS.load(Ordering::Relaxed) {
            return;
        }
        let path = save_path();
        if IN_THE_WAY.load(Ordering::Relaxed) {
            match set_aside(&path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return warn!("not saved: the old save cannot be moved out of the way ({e})"),
                _ => IN_THE_WAY.store(false, Ordering::Relaxed),
            }
        }
        if let Err(e) = self.save_to(&path) {
            warn!("could not write save: {e}");
        }
    }

    /// Write the save atomically: the whole file goes to `save.json.tmp`, then a rename
    /// swaps it in (replacing the old one on every OS we ship). A crash or a full disk mid-
    /// write leaves the previous save intact instead of a truncated one (M13).
    pub(crate) fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| format!("serialize: {e}"))?;
        let tmp = beside(path, ".tmp");
        // (all the way down to the disk before it takes the old one's place: after a power cut the new name is there and the
        // words may not be, and that is where an empty save comes from)
        let put = |text: &str| {
            let mut file = std::fs::File::create(&tmp)?;
            std::io::Write::write_all(&mut file, text.as_bytes())?;
            file.sync_all()
        };
        put(&text).map_err(|e| format!("write {}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("replace {}: {e}", path.display()))
    }

    pub fn tome_level(&self, t: TomeKind) -> u32 {
        *self.tome_levels.get(&t).unwrap_or(&0)
    }

    /// The rank a tome contributes to a run: its rank when slotted, 0 otherwise.
    pub fn tome_rank_equipped(&self, t: TomeKind) -> u32 {
        if self.tome_loadout.contains(&t) {
            self.tome_level(t)
        } else {
            0
        }
    }

    /// Buy the next rank of `t` if it has one and the Silver is there. True if bought. A
    /// first rank goes straight into a free slot: a tome bought and left on the shelf would
    /// read as Silver spent on nothing.
    pub fn buy_tome(&mut self, t: TomeKind) -> bool {
        let rank = self.tome_level(t);
        let cost = t.cost(rank);
        if rank >= config::TOME_MAX_RANK || self.silver < cost {
            return false;
        }
        self.silver -= cost;
        self.tome_levels.insert(t, rank + 1);
        if rank == 0 && !self.tome_loadout.contains(&t) && (self.tome_loadout.len() as u32) < self.tome_slots {
            self.tome_loadout.push(t);
        }
        true
    }

    /// Slot `t` into the loadout, or take it out. False when it would not fit.
    pub fn toggle_tome(&mut self, t: TomeKind) -> bool {
        if let Some(i) = self.tome_loadout.iter().position(|x| *x == t) {
            self.tome_loadout.remove(i);
            true
        } else if (self.tome_loadout.len() as u32) < self.tome_slots {
            self.tome_loadout.push(t);
            true
        } else {
            false
        }
    }

    /// Whether he can set out for this one: any world up to the first he has not beaten; any that
    /// is behind him; and what somebody gave him once, he keeps.
    pub fn is_open(&self, world: PlanetKind) -> bool {
        let before = journey::STOPS.iter().take_while(|s| s.world != world);
        journey::fight(world).is_some()
            && (self.counters.behind(world) || self.unlocked_planets.contains(&world) || before.map(|s| s.world).all(|w| self.counters.behind(w)))
    }

    /// That one, or as near to it as he can get.
    pub fn as_far_as(&self, world: PlanetKind) -> PlanetKind {
        if self.is_open(world) {
            return world;
        }
        let before = journey::STOPS.iter().take_while(|s| s.world != world);
        before.map(|s| s.world).filter(|w| self.is_open(*w)).last().unwrap_or(PlanetKind::Moon)
    }

    /// He sets out in this suit, and for there if it was he who picked it.
    pub fn remember(&mut self, suit: SuitKind, trip: Option<PlanetKind>) {
        let trip = trip.or(self.last_trip);
        if (self.last_suit, self.last_trip) != (Some(suit), trip) {
            (self.last_suit, self.last_trip) = (Some(suit), trip);
            self.save();
        }
    }

    /// Check all quests against counters; apply rewards for newly completed ones.
    /// Returns the newly completed quests (for banners).
    pub fn check_quests(&mut self) -> Vec<QuestKind> {
        let mut newly = Vec::new();
        for q in QuestKind::ALL {
            if self.quests_done.contains(&q) {
                continue;
            }
            if self.quest_met(q) {
                self.quests_done.insert(q);
                for r in q.def().rewards {
                    self.apply_reward(*r);
                }
                newly.push(q);
            }
        }
        newly
    }

    fn quest_met(&self, q: QuestKind) -> bool {
        use QuestKind::*;
        let c = &self.counters;
        match q {
            Kill100 => c.kills >= 100,
            Kill1000 => c.kills >= 1000,
            Kill2500 => c.kills >= 2500,
            Kill10000 => c.kills >= 10000,
            Pots50 => c.pots >= 50,
            Chests10 => c.chests >= 10,
            Shrines5 => c.shrines >= 5,
            Gold5000 => c.gold >= 5000,
            Level20 => c.best_level >= 20,
            EvolveWeapon => c.evolves >= 1,
            FreeChimp => c.chimp_freed,
            SurviveStatic2Min => c.static_secs_best >= 120.0,
            ClearMoonT1 => c.behind(PlanetKind::Moon),
            ClearMoonT2 => c.best_road >= 2,
            ClearMoonT3 => c.best_road >= 3,
            ClearMarsT1 => c.behind(PlanetKind::Mars),
        }
    }

    fn apply_reward(&mut self, r: Reward) {
        match r {
            Reward::Silver(s) => self.silver += s,
            Reward::UnlockSuit(k) => {
                self.unlocked_suits.insert(k);
            }
            Reward::UnlockWeapon(w) => {
                self.unlocked_weapons.insert(w);
            }
            Reward::TomeSlot => self.tome_slots = (self.tome_slots + 1).min(config::TOME_SLOTS_MAX),
            Reward::Hat(h) => {
                self.give_hat(h);
            }
        }
    }

    /// Quest progress line for the UI, e.g. "3,204 / 10,000".
    pub fn quest_progress(&self, q: QuestKind) -> Option<(u64, u64)> {
        use QuestKind::*;
        let c = &self.counters;
        Some(match q {
            Kill100 => (c.kills.min(100), 100),
            Kill1000 => (c.kills.min(1000), 1000),
            Kill2500 => (c.kills.min(2500), 2500),
            Kill10000 => (c.kills.min(10000), 10000),
            Pots50 => (c.pots.min(50), 50),
            Chests10 => (c.chests.min(10), 10),
            Shrines5 => (c.shrines.min(5), 5),
            Gold5000 => (c.gold.min(5000), 5000),
            ClearMoonT2 => (c.best_road.min(2) as u64, 2),
            ClearMoonT3 => (c.best_road.min(3) as u64, 3),
            _ => return None,
        })
    }
}

/// Headless self-check: a save written before the settings existed must load with every
/// new setting at its default (nothing wiped), and the out-of-range values an old build or
/// a hand edit can leave behind must come back in range.
pub fn settings_self_check() -> Result<(), String> {
    let legacy = r#"{"silver": 321, "shake_scale": 1.5, "volume": 0.4}"#;
    let mut s: MetaSave = serde_json::from_str(legacy).map_err(|e| format!("legacy save rejected: {e}"))?;
    s.migrate();
    if s.silver != 321 || (s.volume - 0.4).abs() > 1e-6 {
        return Err("a legacy save lost its progress/settings".into());
    }
    if s.accessibility != Accessibility::default() || s.assist != AssistOptions::default() || s.daily_best_assisted != 0 {
        return Err("new settings did not default on a legacy save".into());
    }
    if s.shake_scale != 1.0 {
        return Err(format!("legacy 150% shake should clamp to 100%, got {}", s.shake_scale));
    }
    let wild = r#"{"accessibility": {"ui_scale": 9.0, "number_size": 0.0, "palette": "Tritanopia"},
                   "assist": {"enemy_density": -3.0, "enemy_damage": 4.0}}"#;
    let mut w: MetaSave = serde_json::from_str(wild).map_err(|e| format!("partial settings rejected: {e}"))?;
    w.migrate();
    let a = &w.accessibility;
    if a.ui_scale != config::UI_SCALE_MAX || a.number_size != config::NUMBER_SIZE_MIN || a.palette != Palette::Tritanopia {
        return Err(format!("accessibility not clamped: {a:?}"));
    }
    if w.assist.enemy_density != config::ASSIST_DENSITY_MIN || w.assist.enemy_damage != 1.0 || w.assist.revive_token {
        return Err(format!("assists not clamped: {:?}", w.assist));
    }
    if !w.assist.is_assisted() || AssistOptions::default().is_assisted() {
        return Err("is_assisted() disagrees with the options".into());
    }
    // and a full round trip keeps every field
    let mut r = MetaSave::default();
    r.accessibility.palette = Palette::Deuteranopia;
    r.accessibility.numbers = NumberMode::CritsOnly;
    r.assist.revive_token = true;
    let back: MetaSave = serde_json::from_str(&serde_json::to_string(&r).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    if back.accessibility != r.accessibility || back.assist != r.assist {
        return Err("settings did not survive a save/load round trip".into());
    }
    Ok(())
}

/// Headless self-check of the save FORMAT (M13): older and newer saves must load without
/// losing progress, and a file that cannot be read must be set aside, never overwritten.
pub fn format_self_check() -> Result<(), String> {
    // A save written before a counter existed (here: every counter but `kills`) keeps what
    // it has; the rest default.
    let old = r#"{"silver": 77, "counters": {"kills": 4321, "cleared": [["Moon", 1]]}}"#;
    let mut s: MetaSave = serde_json::from_str(old).map_err(|e| format!("a save missing counters was rejected: {e}"))?;
    s.migrate();
    if s.silver != 77 || s.counters.kills != 4321 || s.counters.best_level != 0 || !s.counters.behind(PlanetKind::Moon) {
        return Err("a save missing counters lost its progress".into());
    }
    // Content renamed or removed since the save was written: that ENTRY goes, the rest stays.
    let future = r#"{"silver": 5,
        "unlocked_chars": ["Buzz", "SomeRetiredHero"],
        "unlocked_weapons": ["Wrench", "NotAWeapon"],
        "unlocked_planets": ["Moon", "Pluto"],
        "quests_done": ["Kill100", "FinishTheGame"],
        "tome_levels": {"Damage": 3, "Mystery": 9},
        "tome_loadout": ["Damage", "Mystery"],
        "last_suits": ["Buzz", "SomeRetiredHero", "Yuki"],
        "met": {"Shambler": {"bonked": 12, "got_him": 1}, "SomebodyNew": {"bonked": 3}, "Craterpillar": {"bonked": 2, "sang_along": 1}},
        "wardrobe": {"Yuki": {"bonks": 2100, "dyed": "InsideOut"}, "Buzz": {"bonks": 9, "dyed": "Plaid"}, "SomeRetiredHero": {"bonks": 1}},
        "hats": ["Bucket", "Fez"], "hat": "Fez",
        "accessibility": {"palette": "Infrared", "numbers": "Holographic", "ui_scale": 1.25},
        "last_suit": "SomeRetiredHero", "last_trip": ["Pluto", 2], "last_address": 7,
        "counters": {"kills": 9, "cleared": [["Moon", 1], ["Pluto", 1]], "some_future_counter": 3}}"#;
    let f: MetaSave = serde_json::from_str(future).map_err(|e| format!("a save with unknown content was rejected: {e}"))?;
    if f.silver != 5
        || !f.legacy_unlocked_chars.contains(&SuitKind::Buzz)
        || !f.unlocked_weapons.contains(&WeaponKind::Wrench)
        || !f.unlocked_planets.contains(&PlanetKind::Moon)
        || !f.quests_done.contains(&QuestKind::Kill100)
        || f.tome_level(TomeKind::Damage) != 3
        || f.tome_loadout != vec![TomeKind::Damage]
        || f.legacy_last_suits != vec![SuitKind::Buzz, SuitKind::Yuki]
        || f.met != HashMap::from([(Who::Enemy(EnemyKind::Shambler), Score { bonked: 12, got_him: 1, ..default() }), (Who::Boss(BossKind::Craterpillar), Score { bonked: 2, ..default() })])
        || (f.wardrobe.len(), f.hook(SuitKind::Yuki).dye(), f.hook(SuitKind::Buzz).bonks) != (2, Some(DyeKind::InsideOut), 9)
        || (f.hats.len(), f.hat) != (1, None)
        || f.accessibility.palette != Palette::default()
        || f.accessibility.numbers != NumberMode::default()
        || (f.accessibility.ui_scale - 1.25).abs() > 1e-6
        || f.counters.kills != 9
        || f.counters.legacy_cleared.len() != 1
        || (f.last_suit, f.last_trip) != (None, None)
        || !f.last_address.is_empty()
    {
        return Err(format!("unknown entries were not dropped one by one: {f:?}"));
    }

    // Every save there ever was, and what he may set out for; what is remembered of a run; and what
    // he can buy and put on.
    ages::self_check()?;
    past::self_check()?;
    dressing_self_check()?;
    // Before version 3 one run was all the lessons there were; since, they are counted.
    let old = |version: u32| {
        let mut s = MetaSave { version, ..default() };
        (s.counters.runs_started, s.lessons) = (4, 2);
        s.migrate();
        s.tutorial_done
    };
    if (old(2), old(3)) != (true, false) {
        return Err("whoever knows how it goes is told again, or whoever does not is not".into());
    }

    // An unreadable file is renamed aside, and a save round-trips through the atomic write. The
    // second time somebody spoils it, there is a copy of last time to go on from.
    let dir = std::env::temp_dir().join(format!("astrobonk-save-check-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(config::SAVE_FILE);
    let result = (|| {
        std::fs::write(&path, "{ this is not json").map_err(|e| e.to_string())?;
        let (fresh, stuck) = MetaSave::load_from(&path);
        if fresh.silver != 0 || stuck {
            return Err("an unreadable save did not start fresh".to_string());
        }
        let aside = || {
            let there = std::fs::read_dir(&dir).into_iter().flatten().filter_map(|e| e.ok());
            there.filter(|e| e.file_name().to_string_lossy().starts_with("save.json.bak-")).count()
        };
        if aside() != 1 || path.exists() {
            return Err("an unreadable save was not set aside as save.json.bak-<secs>".into());
        }
        let mut good = MetaSave::default();
        good.silver = 1234;
        good.counters.best_level = 25;
        good.save_to(&path)?;
        good.silver = 99;
        good.save_to(&path)?; // replaces an existing file
        let (mut back, _) = MetaSave::load_from(&path);
        if back.silver != 99 || back.counters.best_level != 25 || dir.join("save.json.tmp").exists() {
            return Err("the atomic save did not round-trip (or left its temp file)".into());
        }
        back.silver = 100;
        back.save_to(&path)?;
        // (half a file, in no language at all: a disk that filled up under some other program)
        std::fs::write(&path, [0x7b, 0xff, 0xfe, 0x00]).map_err(|e| e.to_string())?;
        let (again, stuck) = MetaSave::load_from(&path);
        if again.silver != 99 || again.counters.best_level != 25 || stuck {
            return Err(format!("a spoilt save went on from {} silver, not from the copy of last time", again.silver));
        }
        // (and he shut the game again on the title, with nothing written, and starts it tomorrow)
        let (tomorrow, _) = MetaSave::load_from(&path);
        if tomorrow.silver != 99 {
            return Err(format!("a spoilt save was made good for one evening: the next start has {} silver", tomorrow.silver));
        }
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
        // (a folder in its place cannot be opened at all. That goes out of the way too, beside the two that
        // were set aside before it, and what lies there now is the copy of last time)
        std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
        let (held, stuck) = MetaSave::load_from(&path);
        if held.silver != 99 || stuck || !path.is_file() || aside() != 3 {
            let there = if path.is_file() { "a file" } else { "no file" };
            return Err(format!(
                "a save that nobody can open: he goes on with {} silver, stuck {stuck}, {there} in its place, {} set aside",
                held.silver,
                aside()
            ));
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// Headless self-check of the P32 wardrobe migration: a pre-P32 save's hero unlocks come
/// through as suits (nothing lost, nothing locked handed out), quest-granted suits are
/// re-derived, and the file is written back under the new name only.
pub fn suits_self_check() -> Result<(), String> {
    let old = r#"{"version": 1, "silver": 12,
        "unlocked_chars": ["Buzz", "Valentina", "B0nk", "ChimpO", "Reticle"],
        "quests_done": ["Kill2500"]}"#;
    let mut s: MetaSave = serde_json::from_str(old).map_err(|e| format!("a pre-P32 save was rejected: {e}"))?;
    s.migrate();
    let want = [SuitKind::Buzz, SuitKind::Valentina, SuitKind::B0nk, SuitKind::ChimpO, SuitKind::Reticle, SuitKind::Doug];
    if let Some(k) = want.iter().find(|k| !s.unlocked_suits.contains(k)) {
        return Err(format!("a pre-P32 save lost (or never re-derived) the {} suit", k.def().name));
    }
    if s.unlocked_suits.contains(&SuitKind::Yuki) || s.silver != 12 || s.version != SAVE_VERSION {
        return Err(format!("the wardrobe migration unlocked too much or lost progress: {:?}", s.unlocked_suits));
    }
    let text = serde_json::to_string(&s).map_err(|e| e.to_string())?;
    if text.contains("unlocked_chars") || !text.contains("unlocked_suits") {
        return Err("the migrated save still writes the old hero field".into());
    }
    let mut back: MetaSave = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    back.migrate();
    if back.unlocked_suits != s.unlocked_suits {
        return Err("the wardrobe did not survive a save/load round trip".into());
    }
    // a file holding both names (a hand edit, or an older build writing over a newer
    // save) loads as the union
    let both = r#"{"unlocked_suits": ["Yuki"], "unlocked_chars": ["B0nk"]}"#;
    let mut b: MetaSave = serde_json::from_str(both).map_err(|e| format!("a save with both wardrobe fields was rejected: {e}"))?;
    b.migrate();
    if !b.unlocked_suits.contains(&SuitKind::Yuki) || !b.unlocked_suits.contains(&SuitKind::B0nk) {
        return Err("a save with both wardrobe fields lost one of them".into());
    }
    // a fresh profile: the starters, and none of the quest suits
    let fresh = MetaSave::default();
    if SuitKind::ALL.iter().any(|k| fresh.unlocked_suits.contains(k) != k.starts_unlocked()) {
        return Err("a fresh wardrobe disagrees with starts_unlocked".into());
    }
    Ok(())
}

/// Silver, beaten judges and bonks each open what they open, and nothing else does.
fn dressing_self_check() -> Result<(), String> {
    let mut s = MetaSave { silver: 2_600, ..default() };
    let (pot, wig, bucket) = (HatKind::PotPlant, HatKind::JudgesWig, HatKind::Bucket);
    if s.wear(Some(pot)) || s.hat_price(bucket).is_some() || s.buy_hat(bucket) || s.buy_hat(wig) || s.buy_hat(HatKind::Crown) {
        return Err("he has a hat that is not his, is not for sale, or is the Judge's".into());
    }
    if !s.buy_hat(pot) || s.buy_hat(pot) || s.silver != 2_000 || !s.wear(Some(pot)) || s.hat != Some(pot) {
        return Err(format!("a pot plant is not six hundred, once: {} left, {:?} on his head", s.silver, s.hat));
    }
    s.counters.beaten.insert(PlanetKind::Mars, 1);
    if !s.buy_hat(wig) || s.silver != 0 || !s.wear(None) || s.hat.is_some() {
        return Err("the Judge is beaten, and his wig is still not for sale".into());
    }
    let suit = SuitKind::Doug;
    if s.dye(suit, Some(DyeKind::InsideOut)) || !s.dye(suit, None) || !s.wardrobe.is_empty() {
        return Err("a suit nobody has bonked in is dyed".into());
    }
    s.wardrobe.entry(suit).or_default().bonks = dyes::STARS[1];
    if !s.dye(suit, Some(DyeKind::NightShift)) || s.dye(suit, Some(DyeKind::MintCondition)) || s.hook(suit).dye() != Some(DyeKind::NightShift) {
        return Err(format!("a suit with two stars is in {:?}", s.hook(suit)));
    }
    // whoever had done it before there was a hat in it has the hat
    for q in QuestKind::ALL {
        let mut old = MetaSave { quests_done: HashSet::from([q]), ..default() };
        old.migrate();
        if q.def().rewards.iter().any(|r| matches!(r, Reward::Hat(h) if !old.hats.contains(h))) {
            return Err(format!("{q:?} was done long ago, and the hat in it is gone for good"));
        }
    }
    Ok(())
}
