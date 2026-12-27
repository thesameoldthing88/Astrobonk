//! Run-scoped state: the live character sheet, level-up logic, upgrade rolls.
//! Pure data + logic here; the systems that drive a run live in `director.rs`.

use crate::config;
use crate::content::characters::{AstronautKind, Passive};
use crate::content::items::ItemKind;
use crate::content::journey;
use crate::content::planets::PlanetKind;
use crate::content::tomes::TomeKind;
use crate::content::weapons::WeaponKind;
use crate::content::Rarity;
use crate::save::{AssistOptions, MetaSave};
use crate::stats::{StatKind, Stats};
use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use std::collections::HashSet;

pub mod scaling;

/// The run's deterministic random source. Seeded from `RunState::run_seed` at stage entry
/// so the world layout + spawn stream are reproducible — the foundation for the daily
/// seeded planet and, later, co-op determinism. Only the (chained) sim systems draw from
/// it, so draw order is deterministic.
#[derive(Resource)]
pub struct GameRng(pub StdRng);

impl Default for GameRng {
    fn default() -> Self {
        Self(StdRng::seed_from_u64(0))
    }
}

impl GameRng {
    pub fn reseed(&mut self, seed: u64) {
        self.0 = StdRng::seed_from_u64(seed);
    }
}

/// A fresh non-reproducible seed for normal play (daily/testing override this).
pub fn fresh_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e3779b97f4a7c15)
}

/// Days since the Unix epoch (UTC) — the "day number" the daily is keyed on.
pub fn today() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() / 86_400)
        .unwrap_or(0)
}

/// A stable seed for a given day — everyone who plays the daily gets the same world.
pub fn daily_seed(day: u64) -> u64 {
    // splitmix64 avalanche so consecutive days feel unrelated
    let mut z = day.wrapping_add(0x9e3779b97f4a7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

/// A procedural code-name for a daily world, e.g. "GRIEF-7B".
pub fn daily_name(seed: u64) -> String {
    const WORDS: [&str; 8] = ["GRIEF", "HUSH", "EMBER", "VIGIL", "DROSS", "WANE", "SILT", "PALL"];
    format!("{}-{:X}{:X}", WORDS[(seed % 8) as usize], (seed >> 8) % 16, (seed >> 3) % 16)
}

#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RunPhase {
    #[default]
    Playing,
    LevelUp,
    /// A non-levelup choice panel is open (chest reveal, shrine loot, shady guy...).
    Modal,
    Paused,
    Dead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerupKind {
    Damage2x,
    Magnet,
    Speed,
}

#[derive(Clone, Debug)]
pub struct WeaponInstance {
    pub kind: WeaponKind,
    pub level: u32,
    pub cd: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunResult {
    Victory,
    Death,
    /// Quit from the pause menu. Banks like a death; told apart so a co-op host can tell
    /// its squad WHY the run is over (a wipe and "the host left" read very differently).
    Abandoned,
}

/// What banking needs from the local astronaut's sheet, kept on `RunState` so it outlives
/// the astronaut (see `RunState::final_sheet`).
#[derive(Clone, Debug, PartialEq)]
pub struct FinalSheet {
    pub level: u32,
    pub gold: u64,
    pub cursed_rocks: u32,
    pub silver_gain: f32,
    pub static_silver: f32,
    /// Who he was, what he had on, in his hands, and out of the lunch box (`save::Past`).
    pub suit: Option<AstronautKind>,
    pub worn: crate::worn::Worn,
    pub weapons: Vec<(WeaponKind, u32)>,
    pub lent: Vec<(TomeKind, u32)>,
}

impl Default for FinalSheet {
    /// A fresh level-1 sheet: what a run that never spawned an astronaut banks.
    fn default() -> Self {
        Self {
            level: 1,
            gold: 0,
            cursed_rocks: 0,
            silver_gain: 1.0,
            static_silver: 1.0,
            suit: None,
            worn: default(),
            weapons: Vec::new(),
            lent: Vec::new(),
        }
    }
}

impl FinalSheet {
    pub fn of(ps: &PlayerState) -> Self {
        Self {
            level: ps.level,
            gold: ps.gold,
            cursed_rocks: ps.item_count(ItemKind::CursedMoonRock),
            silver_gain: ps.stats.silver_gain,
            static_silver: ps.stats.static_silver,
            suit: Some(ps.character),
            worn: ps.worn,
            weapons: ps.weapons.iter().map(|w| (w.kind, w.level)).collect(),
            lent: ps.lent.clone(),
        }
    }
}

/// What a run has come to, as far as anybody is paid for it (`director::silver_payout`) or gets
/// it counted toward his quests.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub secs: f32,
    pub kills: u64,
    pub bosses: u64,
    pub silver: u64,
    pub static_secs: f32,
    pub static_silver: u64,
    pub gold: u64,
    pub pots: u64,
    pub chests: u64,
    pub shrines: u64,
    /// Put behind them: whoever waited there is beaten.
    pub worlds: u32,
}

/// Run-GLOBAL state: the clock, the place on the road, boss flags, shared counters.
/// Everything here is shared by every player in the run (co-op ready).
#[derive(Resource, Clone, Debug)]
pub struct RunState {
    /// Which world of the road he is on (a row of `content::journey`), and on which this run began.
    pub stage: usize,
    pub from: usize,
    /// ...and on which the man at this machine came in: later, if he dropped in on somebody
    /// ([`Self::set_out`]).
    pub came: usize,
    pub timer: f32,
    pub elapsed: f32,
    pub total_elapsed: f32,
    pub silver_run: u64,
    pub kills: u64,
    pub greed_stacks: u32,
    pub boss_spawned: bool,
    pub boss_dead: bool,
    pub minibosses_spawned: [bool; 2],
    pub static_active: bool,
    pub static_timer: f32,
    /// The door of this world is open (`door`; where it stands every machine knows by itself).
    pub teleporter_open: bool,
    /// Somebody has rung at it.
    pub rung: Option<crate::door::Rung>,
    /// The chest of whoever waited here, as long as it stands unopened.
    pub hoard: Option<crate::door::Hoard>,
    /// They have gone through it, and are not on the next world yet. No world runs meanwhile.
    pub between: Option<crate::passage::Between>,
    pub run_seed: u64,       // deterministic seed for world gen + spawns
    pub is_daily: bool,      // this run is the daily seeded challenge
    pub microwave_used: bool,
    pub chest_opens: u32,
    pub shrines_charged: u64,
    pub pots_broken: u64,
    pub chests_opened: u64,
    pub gold_collected: u64,
    pub evolves: u64,
    /// Stage bosses killed this run — the §10 Silver formula's `boss_kills`.
    pub boss_kills: u64,
    /// Seconds spent in The Static across ALL stages (`static_timer` restarts per stage) —
    /// the §10 formula's `Static_overtime_seconds`.
    pub static_secs_total: f32,
    /// The longest single stretch of The Static survived this run, on ANY stage — what the
    /// SurviveStatic2Min quest banks (`static_timer` restarts per stage, so banking it
    /// alone only ever counted the final stage; L27).
    pub static_secs_peak: f32,
    /// The local astronaut's end-of-run numbers, copied every frame of the run by
    /// `director::snapshot_local_sheet`. Results bank from here: the astronaut is
    /// StageScoped, so by OnEnter(Results) it has already been despawned (H1).
    pub final_sheet: FinalSheet,
    /// Whom the man at this machine has met in it, and who got him. His own, on every machine.
    pub met: crate::met::Met,
    /// Of `silver_run`, the Silver The Static's ghosts dropped (`pickups::StaticSilver`) —
    /// what Tome of Static multiplies at banking. HOST state: only the host banks.
    pub static_silver_found: u64,
    /// Where the guaranteed miniboss-#1 cache stands, while it is unopened. Set by the host
    /// when miniboss #1 dies and cleared when it is opened; streamed in `RunSnapMsg` so a
    /// client draws the same chest (`interact::sync_reward_cache` owns the entity).
    pub reward_chest: Option<Vec3>,
    pub result: Option<RunResult>,
    /// Aggregated difficulty from all players (Cursed items/tomes). World-level in co-op.
    pub difficulty: f32,
    /// Someone in the party carries The Static Radio: The Static comes early and angrier
    /// (§7). Party-wide like `difficulty`, set by the host each frame (`items::run_wide_items`).
    pub static_radio: bool,
    /// Tome of the Elite: how much more loot elite kills drop (the party's best, ≥ 1). HOST
    /// state like `static_radio`, set each frame by `items::item_upkeep`; drops are the
    /// host's, so it never crosses the wire.
    pub elite_loot: f32,
    /// How far the sun has turned this stage (radians; `daynight::Sun` turns it into the
    /// sunward direction). The host advances it, `RunSnapMsg` carries it and a client
    /// dead-reckons between snapshots, so both machines light — and judge night by — one sun.
    pub sun_phase: f32,
    /// §3 diegetic difficulty: how far the day side has shrunk toward night-lock, 0..1 —
    /// eaten by the Devoured Sun Shard and the party's Difficulty (`daynight::advance_sun`).
    /// Kept across stages: the world stays dying. Streamed like `sun_phase`.
    pub sun_shrink: f32,
    /// HOST: seconds since the sun was last eaten.
    pub sun_eat_secs: f32,
    /// How much of the sun the Earth is holding back just now, 0..1. Every machine works it out for
    /// itself from what is on (`events::eclipse::cast_shade`); it never crosses the wire.
    pub shade: f32,
    /// The §13 "difficulty as options" in force right now — the HOST's, kept current from
    /// its settings by `director::sync_assist_options` and streamed to joiners.
    pub assist: AssistOptions,
    /// This run has used an assist at any point (sticky: easing the first stage and
    /// restoring canon for the boss still counts). Shown on results; keeps the daily score
    /// off the unassisted board.
    pub assisted: bool,
    /// Character of the local/primary player — kept so menus and results screens
    /// have something to show without querying the world.
    pub character: AstronautKind,
    /// §11 co-op set-pieces this run — STATIC CASCADE, the named duo combos, the rescues —
    /// per pair: the results screen's squad callout. HOST state (the host counts them),
    /// mirrored to joiners in `RunSnapMsg` so their lobby line can name them too.
    pub feats: Vec<crate::duos::SquadFeat>,
    /// STATIC CASCADE's link charge, 0..1, while two storm-callers stand a hemisphere apart
    /// (HUD). Host-advanced, streamed.
    pub cascade_charge: f32,
    /// What the squad had done already when the man at this machine came in. Zero, except on a
    /// joiner's (`joined`): he is paid for what he was there for (D5).
    pub since: Tally,
}

/// PER-PLAYER state, attached as a component to each astronaut entity. In co-op every
/// player owns their own HP, build, level, and gold (the GDD model); XP is granted to
/// all players when anyone collects a gem.
#[derive(Component, Clone, Debug)]
pub struct PlayerState {
    pub character: AstronautKind,
    pub xp: f32,
    pub level: u32,
    pub xp_needed: f32,
    pub pending_levelups: u32,
    pub gold: u64,
    pub weapons: Vec<WeaponInstance>,
    pub items: Vec<ItemStack>,
    /// Tomes on loan, with their ranks, and how far he is with the box they came in (`lunch`).
    pub lent: Vec<(TomeKind, u32)>,
    pub lunch: crate::lunch::Lunch,
    pub stats: Stats,
    pub hp: f32,
    pub shield: f32,
    pub shield_cd: f32,
    pub iframes: f32,
    /// Blows that landed on him and blows that went past, counted round and round: how a joiner
    /// is told of each (`net::PlayerVitals`), since his own machine never swings at him.
    pub blows: u8,
    pub dodges: u8,
    /// Whose the last of those blows was. While he is down that is who got him (`met`).
    pub got_by: Option<crate::met::Who>,
    /// What he has on besides the suit (`worn`). Of a friend it is what his machine says.
    pub worn: crate::worn::Worn,
    /// Banish charges left this run.
    pub banishes: u32,
    /// FREE refreshes left this run; once spent, refreshes cost Gold (`refresh_price`).
    pub refreshes: u32,
    /// Paid refreshes bought so far — drives the rising Gold price.
    pub paid_refreshes: u32,
    /// Lady Fortuna's passive (GDD §5 "free level-up reroll each level"): the level-up hand
    /// in front of her still has its free reroll. Dealt by `open_level_hand`, spent before
    /// her run's free refreshes (L30: it used to be unlimited, so those never mattered).
    pub level_reroll: bool,
    pub banned_items: HashSet<ItemKind>,
    /// Weapons (and evolutions) banished out of this run's card pool.
    pub banned_weapons: HashSet<WeaponKind>,
    /// Extra evolution slots on top of `config::EVOLUTION_CAP`: Tome of Ascension's, set
    /// when the sheet is made. Read only through `evo_cap()`.
    pub evo_slots_bonus: u32,
    /// Free Microwave uses left this stage (Tome of Duplication); refilled by `enter_stage`.
    pub free_microwave: u32,
    pub frenzy_timer: f32,
    pub fast_move: bool,     // above base run speed (Nova / Aurora passives)
    pub reticle_timer: f32,  // cycles 0..1.5 for Reticle's focus pulse
    pub powerups: Vec<(PowerupKind, f32)>,
    pub dead: bool,
    // ---- live conditions the conditional items read (refreshed every frame, like
    // `fast_move`, by player_physics / items::encirclement_scan) ----
    /// Off the ground — Icarus Boots, Anti-Grav Boots' ring.
    pub airborne: bool,
    /// Metres of altitude lost over the last second — Downhill Momentum.
    pub descent_m: f32,
    /// Bitmask of the compass octants holding an enemy nearby — Encirclement Bonus.
    pub encircle_dirs: u8,
    /// Foes within TOME_CROWD_RADIUS (capped) — Tome of Encirclement.
    pub crowd: u32,
    /// Standing on the night side (`daynight::Sun::is_night`) — Tome of Nightfall.
    pub night: bool,
    /// Seconds left of Mars's thorn-flora slow (`gimmicks::thorn_contact`). Set by
    /// `player_physics` on every body a machine moves, so a joiner predicts its own snag.
    pub thorned: f32,
    /// Seconds left of having been in the water, or in the cold light (BRRRR-9): he shivers, and is
    /// a little slower. Set on every machine for the bodies it moves.
    pub cold: f32,
    /// Seconds left of somebody holding on to him, and by how many (`worlds::brrrr9::helper`).
    pub held: f32,
    pub holders: u8,
    /// What he stands on is new, and nothing holds on it (`worlds::brrrr9::cut::Rink::glassy`).
    pub glassy: bool,
    /// Seconds of unbroken movement, 0..MOMENTUM_RAMP_SECS — Tome of Momentum.
    pub momentum: f32,
    /// Dead Man's Tether already rewound this run (it is once per run, so it rides the
    /// sheet across stages rather than the per-stage `items::ItemProcs`).
    pub tether_used: bool,
    /// The weapon Second Astronaut's ghost is mirroring. Picked by the host, adopted by a
    /// client from the replicated `net::NetItemVis`, so its own cosmetic fire matches.
    pub ghost_weapon: Option<WeaponKind>,
    /// "One more chance" revives spent this run (the token is one per astronaut per run).
    /// A counter rather than a flag so a joiner's HUD, which sees it through
    /// `PlayerVitals`, can tell a revive happened even if it missed the frame it did.
    pub revives: u32,
    // ---- §11 co-op (P18): down & revive, drop-in, friendly physics. `dead` above is the
    // DOWN state — a Tumbling Beacon — and every "out of action" check already reads it.
    // HOST-owned like `hp`; a joiner adopts its own from `net::PlayerVitals`. ----
    /// The Static Meter while down, 0..1: full, The Static claims this astronaut.
    pub static_meter: f32,
    /// A teammate's revive in progress, 0..1 (REVIVE_SECS in the Beacon's ring).
    pub revive: f32,
    /// Claimed by The Static: out (and unseen) until the next teleporter, which brings it
    /// back at REJOIN_HP_FRAC (`rejoin`).
    pub claimed: bool,
    /// Hero's Adrenaline left (s): the rescuer runs ADRENALINE_SPEED faster.
    pub adrenaline: f32,
    /// A teammate's cryo field is chilling us (s left) — friendly fire is on for physics.
    pub chill: f32,
    /// Drop-in grace left (s): while it lasts, an idle player's astronaut fights on autopilot.
    pub grace: f32,
    /// The level this astronaut dropped in at (half the squad's average), 0 if it was there
    /// from the start. Set by the host on the seat; a joiner levels itself up to it.
    pub drop_level: u32,
    /// Teammates this astronaut hauled off their Beacon this run.
    pub rescues: u32,
}

/// Every copy of one item a player holds. Grades are kept per copy because each copy was
/// rolled on its own (§7): the stack's effect is the SUM of its copies' grade multipliers.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemStack {
    pub kind: ItemKind,
    pub grades: Vec<Rarity>,
}

impl ItemStack {
    pub fn count(&self) -> u32 {
        self.grades.len() as u32
    }
    /// Σ grade multipliers — what boosts and proc numbers scale by.
    pub fn power(&self) -> f32 {
        self.grades.iter().map(|g| self.kind.grade_mult(*g)).sum()
    }
    /// The highest grade held (HUD chip colour, Microwave duplication).
    pub fn best(&self) -> Rarity {
        self.grades.iter().copied().max().unwrap_or(self.kind.def().rarity)
    }
}

impl RunState {
    pub fn new(character: AstronautKind, start: PlanetKind, save: &MetaSave) -> Self {
        let from = journey::place(start);
        Self {
            stage: from,
            from,
            came: from,
            timer: journey::clock(from),
            elapsed: 0.0,
            total_elapsed: 0.0,
            silver_run: 0,
            kills: 0,
            greed_stacks: 0,
            boss_spawned: false,
            boss_dead: false,
            minibosses_spawned: [false; 2],
            static_active: false,
            static_timer: 0.0,
            teleporter_open: false,
            rung: None,
            hoard: None,
            between: None,
            run_seed: fresh_seed(),
            is_daily: false,
            microwave_used: false,
            chest_opens: 0,
            shrines_charged: 0,
            pots_broken: 0,
            chests_opened: 0,
            gold_collected: 0,
            evolves: 0,
            boss_kills: 0,
            static_secs_total: 0.0,
            static_secs_peak: 0.0,
            final_sheet: FinalSheet::default(),
            met: default(),
            static_silver_found: 0,
            reward_chest: None,
            result: None,
            difficulty: 0.0,
            static_radio: false,
            elite_loot: 1.0,
            sun_phase: 0.0,
            sun_shrink: 0.0,
            sun_eat_secs: 0.0,
            shade: 0.0,
            assist: save.assist,
            assisted: save.assist.is_assisted(),
            character,
            feats: Vec::new(),
            cascade_charge: 0.0,
            since: Tally::default(),
        }
    }

    /// For the harness. `--from <world>` is the real thing: he sets out from there, with a lunch box
    /// (`lunch`) and the minutes before it behind him. `--planet <world>`, or a world that comes with
    /// some other flag, only puts him down there with nothing, as if the run had begun on the Moon.
    pub fn put_down(mut self, args: &[String]) -> Self {
        if PlanetKind::after(args, "--from").is_none() {
            (self.from, self.came) = (0, 0);
        }
        self
    }

    pub fn planet(&self) -> PlanetKind {
        journey::stop(self.stage).world
    }

    /// He is in a place where nobody fights, the camp or Home: see [`journey::nobody_fights`],
    /// which is the same question as a run condition.
    pub fn nobody_fights(&self) -> bool {
        journey::stop(self.stage).fight.is_none()
    }

    /// Where he set out, as it is told afterwards. (Whoever was there in the camp set out with the rest.)
    pub fn set_out(&self) -> PlanetKind {
        journey::stop(if self.came == journey::CAMP { self.from } else { self.came }).world
    }

    /// What the squad has done so far.
    pub fn tally(&self) -> Tally {
        Tally {
            secs: self.total_elapsed,
            kills: self.kills,
            bosses: self.boss_kills,
            silver: self.silver_run,
            static_secs: self.static_secs_total,
            static_silver: self.static_silver_found,
            gold: self.gold_collected,
            pots: self.pots_broken,
            chests: self.chests_opened,
            shrines: self.shrines_charged,
            worlds: (self.from..self.stage).filter(|s| journey::stop(*s).fight.is_some()).count() as u32 + u32::from(self.boss_dead),
        }
    }

    /// As much of it as the man at this machine was there for.
    pub fn earned(&self) -> Tally {
        let (all, was) = (self.tally(), self.since);
        Tally {
            secs: (all.secs - was.secs).max(0.0),
            kills: all.kills.saturating_sub(was.kills),
            bosses: all.bosses.saturating_sub(was.bosses),
            silver: all.silver.saturating_sub(was.silver),
            static_secs: (all.static_secs - was.static_secs).max(0.0),
            static_silver: all.static_silver.saturating_sub(was.static_silver),
            gold: all.gold.saturating_sub(was.gold),
            pots: all.pots.saturating_sub(was.pots),
            chests: all.chests.saturating_sub(was.chests),
            shrines: all.shrines.saturating_sub(was.shrines),
            worlds: all.worlds.saturating_sub(was.worlds),
        }
    }

    /// CLIENT: the door of somebody else's run. What the host has said about it stays
    /// (`net::apply_run_snapshot` wrote it here), and whatever is left over from the last run on
    /// this machine goes: its Microwave was used, its chests were opened, it was won.
    pub fn joined(&mut self, save: &MetaSave) {
        let mine = Self::new(self.character, self.planet(), save);
        let told = self.clone();
        *self = Self {
            stage: told.stage,
            from: told.from,
            came: told.stage,
            timer: told.timer,
            elapsed: told.elapsed,
            total_elapsed: told.total_elapsed,
            silver_run: told.silver_run,
            kills: told.kills,
            greed_stacks: told.greed_stacks,
            boss_spawned: told.boss_spawned,
            boss_dead: told.boss_dead,
            static_active: told.static_active,
            static_timer: told.static_timer,
            teleporter_open: told.teleporter_open,
            rung: told.rung,
            hoard: told.hoard,
            between: told.between,
            run_seed: told.run_seed,
            is_daily: told.is_daily,
            chest_opens: told.chest_opens,
            pots_broken: told.pots_broken,
            chests_opened: told.chests_opened,
            shrines_charged: told.shrines_charged,
            gold_collected: told.gold_collected,
            boss_kills: told.boss_kills,
            static_secs_total: told.static_secs_total,
            static_secs_peak: told.static_secs_peak,
            static_silver_found: told.static_silver_found,
            reward_chest: told.reward_chest,
            difficulty: told.difficulty,
            static_radio: told.static_radio,
            sun_phase: told.sun_phase,
            sun_shrink: told.sun_shrink,
            assist: told.assist,
            assisted: told.assisted,
            feats: told.feats,
            cascade_charge: told.cascade_charge,
            ..mine
        };
        self.since = self.tally();
    }
}

impl PlayerState {
    pub fn new(character: AstronautKind, save: &MetaSave) -> Self {
        let mut s = Self {
            character,
            xp: 0.0,
            level: 1,
            xp_needed: xp_needed(1),
            pending_levelups: 0,
            gold: 0,
            weapons: vec![WeaponInstance { kind: character.def().weapon, level: 1, cd: 0.0 }],
            items: Vec::new(),
            lent: Vec::new(),
            lunch: default(),
            stats: Stats::default(),
            hp: 0.0,
            shield: 0.0,
            shield_cd: 0.0,
            iframes: 0.0,
            blows: 0,
            dodges: 0,
            got_by: None,
            worn: crate::worn::Worn::of(save, character),
            // + Tome of Banishment's, once the sheet knows its stats (below)
            banishes: config::BANISH_CHARGES,
            refreshes: config::FREE_REFRESHES,
            paid_refreshes: 0,
            level_reroll: false,
            banned_items: HashSet::new(),
            banned_weapons: HashSet::new(),
            evo_slots_bonus: 0,
            free_microwave: 0,
            frenzy_timer: 0.0,
            fast_move: false,
            reticle_timer: 0.0,
            powerups: Vec::new(),
            dead: false,
            airborne: false,
            descent_m: 0.0,
            encircle_dirs: 0,
            crowd: 0,
            night: false,
            thorned: 0.0,
            cold: 0.0,
            held: 0.0,
            holders: 0,
            glassy: false,
            momentum: 0.0,
            tether_used: false,
            ghost_weapon: None,
            revives: 0,
            static_meter: 0.0,
            revive: 0.0,
            claimed: false,
            adrenaline: 0.0,
            chill: 0.0,
            grace: 0.0,
            drop_level: 0,
            rescues: 0,
        };
        s.recompute_stats(save, 0);
        s.hp = s.stats.max_hp;
        s.shield = s.stats.shield;
        // The per-run allowances the tome loadout widens (Banishment, Ascension). Set once:
        // the loadout is fixed for the run, and these are spent, not recomputed.
        s.banishes += s.stats.extra_banishes.max(0) as u32;
        s.refreshes += s.stats.extra_refreshes.max(0) as u32;
        s.evo_slots_bonus = s.stats.evo_slots.max(0) as u32;
        s.enter_stage();
        s
    }

    /// A new stage begins for this sheet (the first one, or through a teleporter): refill
    /// what is granted per stage.
    pub fn enter_stage(&mut self) {
        self.free_microwave = self.stats.free_microwave.max(0) as u32;
    }

    pub fn recompute_stats(&mut self, save: &MetaSave, greed_stacks: u32) {
        let mut st = Stats::default();
        // Tomes: every line of each of them at its rank
        for (t, rank) in self.tomes(save) {
            for e in t.def().effects {
                if rank > 0 {
                    st.apply(e.stat, e.at(rank));
                }
            }
        }
        // Character passive
        match self.character.def().passive {
            Passive::DamageMult(v) => st.apply(StatKind::Damage, v),
            Passive::AttackSpeed(v) => st.apply(StatKind::AttackSpeed, v),
            Passive::CritPerLevel(v) => st.apply(StatKind::CritChance, v * self.level as f32),
            Passive::ExtraJumps(n) => st.apply(StatKind::ExtraJumps, n as f32),
            Passive::GoldGain(v) => st.apply(StatKind::GoldGain, v),
            Passive::SlideFrenzy { .. } => {}
            Passive::CritChance(v) => st.apply(StatKind::CritChance, v),
            Passive::MoveSpeed(v) => st.apply(StatKind::MoveSpeed, v),
            Passive::MaxHp(v) => st.apply(StatKind::MaxHp, v),
            Passive::Luck(v) => st.apply(StatKind::Luck, v),
            Passive::Size(v) => st.apply(StatKind::Size, v),
        }
        // Items: each boost scaled by the stack's summed grade multipliers
        for stack in &self.items {
            // Tome of Vampirism feeds Vampire Visor (the tome lines were applied first)
            let boost = if stack.kind == ItemKind::VampireVisor { 1.0 + st.visor_boost } else { 1.0 };
            let power = stack.power() * boost;
            for (k, v) in stack.kind.def().boosts {
                st.apply(*k, v * power);
            }
        }
        // Greed shrines (run-global, passed in)
        st.apply(StatKind::Difficulty, 0.12 * greed_stacks as f32);
        st.apply(StatKind::Luck, 0.08 * greed_stacks as f32);
        // Level-ups grant +1 max hp each (genre staple)
        st.apply(StatKind::MaxHp, (self.level - 1) as f32);
        // Percentage max HP (Widow's Ring) lands on the finished flat total.
        st.max_hp = (st.max_hp * st.max_hp_mult.max(0.1)).max(1.0);

        let hp_frac = if self.stats.max_hp > 0.0 { self.hp / self.stats.max_hp } else { 1.0 };
        self.stats = st;
        self.hp = (self.stats.max_hp * hp_frac).clamp(0.0, self.stats.max_hp);
    }

    /// The tomes that work for him: what he slotted before he set out, and what is on loan.
    pub fn tomes(&self, save: &MetaSave) -> Vec<(TomeKind, u32)> {
        save.tome_loadout.iter().map(|t| (*t, save.tome_level(*t))).chain(self.lent.iter().copied()).collect()
    }

    /// Effective attack speed including Yuki frenzy, powerups, and hero mechanic-passives.
    pub fn attack_speed(&self) -> f32 {
        let mut a = self.stats.attack_speed;
        if self.frenzy_timer > 0.0 {
            if let Passive::SlideFrenzy { bonus, .. } = self.character.def().passive {
                a += bonus;
            }
        }
        // Slipstream Nova: more than twice the shots, for as long as he is faster than a run.
        if self.character == AstronautKind::Nova && self.fast_move {
            a += 1.3;
        }
        (a * self.widow_mult()).max(0.1)
    }

    pub fn damage_mult(&self) -> f32 {
        let mut d = (self.stats.damage + self.conditional_damage()).max(0.1);
        if self.powerups.iter().any(|(k, _)| *k == PowerupKind::Damage2x) {
            d *= 2.0;
        }
        // Sgt. Gristle: cornered and furious — big damage below half HP.
        if self.character == AstronautKind::Gristle && self.hp < self.stats.max_hp * 0.5 {
            d *= 1.4;
        }
        d * self.widow_mult()
    }

    /// The §7 conditional damage items, additive to the Damage stat like any "+X% dmg".
    /// They read live conditions (`airborne`, `descent_m`, `encircle_dirs`) that each
    /// machine refreshes every frame, so the number is the same on the host that deals the
    /// damage and on the owner's HUD.
    pub fn conditional_damage(&self) -> f32 {
        let mut bonus = 0.0;
        let icarus = self.item_power(ItemKind::IcarusBoots);
        if icarus > 0.0 {
            bonus += if self.airborne {
                config::ICARUS_AIR_BONUS * icarus
            } else {
                -config::ICARUS_GROUND_PENALTY * self.item_count(ItemKind::IcarusBoots) as f32
            };
        }
        bonus += config::DOWNHILL_DMG_PER_M * self.descent_m * self.item_power(ItemKind::DownhillMomentum);
        bonus += config::ENCIRCLE_DMG_PER_DIR
            * self.encircle_dirs.count_ones() as f32
            * self.item_power(ItemKind::EncirclementBonus);
        bonus + self.tome_conditional_damage()
    }

    /// The tomes' conditional damage — Encirclement's crowd, Nightfall's dark side,
    /// Momentum's run-up — read from the same per-frame conditions as the items above.
    pub fn tome_conditional_damage(&self) -> f32 {
        self.crowd_bonus() + self.night_bonus() + self.momentum_bonus()
    }

    pub fn crowd_bonus(&self) -> f32 {
        self.stats.crowd_damage * self.crowd.min(config::TOME_CROWD_CAP) as f32
    }

    pub fn night_bonus(&self) -> f32 {
        if self.night {
            self.stats.night_damage
        } else {
            0.0
        }
    }

    pub fn momentum_bonus(&self) -> f32 {
        self.stats.momentum_damage * (self.momentum / config::MOMENTUM_RAMP_SECS).clamp(0.0, 1.0)
    }

    /// Widow's Ring is live: the ring is worn and the astronaut hangs at 1 HP.
    pub fn widow_active(&self) -> bool {
        self.hp > 0.0 && self.hp < config::WIDOW_HP_BAND && self.has_item(ItemKind::WidowsRing)
    }

    /// Widow's Ring "+30% all stats": one factor every stat accessor applies.
    pub fn widow_mult(&self) -> f32 {
        if self.widow_active() {
            1.0 + config::WIDOW_STAT_BONUS
        } else {
            1.0
        }
    }

    /// Effective crit chance — Dr. Reticle's focus pulse guarantees a crit briefly each cycle.
    pub fn crit_chance(&self) -> f32 {
        let mut c = self.stats.crit_chance * self.widow_mult();
        if self.character == AstronautKind::Reticle && self.reticle_timer < 0.35 {
            c += 1.0;
        }
        c
    }

    pub fn crit_damage(&self) -> f32 {
        self.stats.crit_damage * self.widow_mult()
    }

    /// The sheet as weapons should read it right now: the scalar stats with Widow's Ring's
    /// bonus folded in. Weapons clone the sheet once per volley anyway.
    pub fn live_stats(&self) -> Stats {
        let mut s = self.stats.clone();
        let w = self.widow_mult();
        if w != 1.0 {
            s.crit_damage *= w;
            s.proj_speed *= w;
            s.size *= w;
            s.duration *= w;
            s.knockback *= w;
            s.elite_damage *= w;
        }
        s
    }

    /// Aura-radius multiplier — Aurora Prime's fields swell while he is faster than a run.
    pub fn aura_scale(&self) -> f32 {
        if self.character == AstronautKind::Aurora && self.fast_move {
            1.35
        } else {
            1.0
        }
    }

    /// Armor after hero mechanics — Old Ironclad's plating doubles when badly hurt. Armor
    /// and evasion use diminishing curves and can never reach 100%.
    pub fn effective_armor_fraction(&self) -> f32 {
        let mut armor = self.stats.armor.max(0.0) * self.widow_mult();
        if self.character == AstronautKind::Ironclad && self.hp < self.stats.max_hp * 0.3 {
            armor *= 2.0;
        }
        crate::stats::share(armor)
    }

    pub fn effective_evasion_fraction(&self) -> f32 {
        crate::stats::share(self.stats.evasion * self.widow_mult())
    }

    pub fn move_speed_mult(&self) -> f32 {
        let mut m = self.stats.move_speed * self.widow_mult();
        if self.powerups.iter().any(|(k, _)| *k == PowerupKind::Speed) {
            m *= 1.5;
        }
        // §11: Hero's Adrenaline for a rescuer; a teammate's cryo field slows us too
        if self.adrenaline > 0.0 {
            m *= 1.0 + config::ADRENALINE_SPEED;
        }
        if self.chill > 0.0 {
            m *= 1.0 - config::FRIENDLY_CHILL_SLOW;
        }
        if self.thorned > 0.0 {
            m *= config::THORN_SLOW;
        }
        if self.cold > 0.0 {
            m *= config::COLD_SLOW;
        }
        if self.held > 0.0 {
            m *= (1.0 - config::HUG_SLOW * self.holders as f32).max(config::HUG_LEAST);
        }
        m
    }

    /// 0 HP with no save left: down, a Tumbling Beacon (§11). Solo, that ends the run
    /// (`director::downed_watch`); in co-op a teammate can bring it back up (`coop`).
    pub fn go_down(&mut self) {
        self.dead = true;
        self.hp = 0.0;
        self.static_meter = 0.0;
        self.revive = 0.0;
        self.claimed = false;
        self.grace = 0.0;
        self.chill = 0.0;
        self.frenzy_timer = 0.0;
    }

    /// A teammate stood in the Beacon's ring long enough: back up at REVIVE_HP_FRAC.
    pub fn revive_up(&mut self) {
        self.dead = false;
        self.claimed = false;
        self.static_meter = 0.0;
        self.revive = 0.0;
        self.hp = (self.stats.max_hp * config::REVIVE_HP_FRAC).max(1.0);
        self.iframes = self.iframes.max(config::REVIVE_IFRAMES);
    }

    /// Through a teleporter: a downed or claimed astronaut rejoins the squad on the next
    /// world at REJOIN_HP_FRAC (§11 "claimed until the next teleporter, rejoin at 50%").
    /// Nothing happens to one still standing. True when it brought someone back.
    pub fn rejoin(&mut self) -> bool {
        if !self.dead {
            return false;
        }
        self.dead = false;
        self.claimed = false;
        self.static_meter = 0.0;
        self.revive = 0.0;
        self.hp = (self.stats.max_hp * config::REJOIN_HP_FRAC).max(1.0);
        self.iframes = self.iframes.max(config::REVIVE_IFRAMES);
        true
    }

    pub fn pickup_range(&self) -> f32 {
        let base = config::PICKUP_BASE_RANGE * self.stats.pickup_range;
        if self.powerups.iter().any(|(k, _)| *k == PowerupKind::Magnet) {
            base * 40.0
        } else {
            base
        }
    }

    pub fn gain_xp(&mut self, v: f32) {
        self.xp += v * self.stats.xp_gain;
        while self.xp >= self.xp_needed {
            self.xp -= self.xp_needed;
            self.level += 1;
            self.pending_levelups += 1;
            self.xp_needed = xp_needed(self.level);
        }
    }

    pub fn weapon_mut(&mut self, kind: WeaponKind) -> Option<&mut WeaponInstance> {
        self.weapons.iter_mut().find(|w| w.kind == kind)
    }

    pub fn has_item(&self, kind: ItemKind) -> bool {
        self.items.iter().any(|s| s.kind == kind)
    }

    pub fn item_count(&self, kind: ItemKind) -> u32 {
        self.item_stack(kind).map(|s| s.count()).unwrap_or(0)
    }

    pub fn item_stack(&self, kind: ItemKind) -> Option<&ItemStack> {
        self.items.iter().find(|s| s.kind == kind)
    }

    /// Σ grade multipliers of every copy held; 0 without the item. What proc numbers scale by.
    pub fn item_power(&self, kind: ItemKind) -> f32 {
        self.item_stack(kind).map(|s| s.power()).unwrap_or(0.0)
    }

    /// Take one copy of `kind` at `grade`. Stats are NOT recomputed here — the caller owns
    /// the save/greed context that needs.
    pub fn add_item(&mut self, kind: ItemKind, grade: Rarity) {
        match self.items.iter_mut().find(|s| s.kind == kind) {
            Some(s) => s.grades.push(grade),
            None => self.items.push(ItemStack { kind, grades: vec![grade] }),
        }
    }

    /// Rarity Grades The Static Radio adds to every loot roll this player makes (§7).
    pub fn grade_bonus(&self) -> u32 {
        u32::from(self.has_item(ItemKind::StaticRadio))
    }

    /// Signal Flare: the horde always knows where this astronaut is — no storm or night
    /// hides them, the chase prefers them, and their share of each wave lands closer.
    pub fn revealed(&self) -> bool {
        self.has_item(ItemKind::SignalFlare)
    }

    /// Is the §13 "one more chance" token still in hand? It exists only while the run's
    /// assist options grant it, and each astronaut spends it once.
    pub fn revive_token_ready(&self, assist: &AssistOptions) -> bool {
        assist.revive_token && self.revives == 0
    }

    /// Spend the token on a would-be-lethal hit: back up at REVIVE_TOKEN_HP_FRAC with a few
    /// seconds of invulnerability. Returns false (and changes nothing) without a token.
    ///
    /// The LAST link of the death-save chain: item death-saves (P03's resolver — Dead Man's
    /// Tether, Boomerang Insurance, Widow's Ring) get the hit first, so an accessibility
    /// option never eats a save the build paid for.
    pub fn try_revive_token(&mut self, assist: &AssistOptions) -> bool {
        if !self.revive_token_ready(assist) {
            return false;
        }
        self.revives += 1;
        self.dead = false;
        self.hp = (self.stats.max_hp * config::REVIVE_TOKEN_HP_FRAC).max(1.0);
        self.iframes = self.iframes.max(config::REVIVE_TOKEN_IFRAMES);
        true
    }

    /// Evolved weapons this astronaut already owns.
    pub fn evolutions_used(&self) -> u32 {
        self.weapons.iter().filter(|w| w.kind.is_evolution()).count() as u32
    }

    /// How many evolved weapons this astronaut may own (§15: 1 per run, +1 with Tome of
    /// Ascension). The ONE place the cap is read, so the tome only has to raise the bonus.
    pub fn evo_cap(&self) -> u32 {
        config::EVOLUTION_CAP + self.evo_slots_bonus
    }

    /// Weapons ready to evolve: at max level, paired item owned, evolution not banished,
    /// and an evolution slot still free.
    pub fn evolvable(&self) -> Vec<WeaponKind> {
        if self.evolutions_used() >= self.evo_cap() {
            return Vec::new();
        }
        self.weapons
            .iter()
            .filter(|w| w.level >= config::MAX_WEAPON_LEVEL)
            .filter_map(|w| {
                let def = w.kind.def();
                match (def.evolves_to, def.evo_item) {
                    (Some(evo), Some(item)) if self.has_item(item) && !self.banned_weapons.contains(&evo) => {
                        Some(w.kind)
                    }
                    _ => None,
                }
            })
            .collect()
    }

    // ------------------------------------------------ level-up choice economy (§3)

    /// The level the next hand is for. A big gem can be worth three at once, and then the first
    /// hand is for the first of them.
    pub fn hand_level(&self) -> u32 {
        (self.level + 1).saturating_sub(self.pending_levelups.max(1))
    }

    /// A level-up hand is being dealt: Lady Fortuna gets its free reroll.
    pub fn open_level_hand(&mut self) {
        self.level_reroll = self.character == AstronautKind::Fortuna;
    }

    /// What the next level-up Refresh costs: Lady Fortuna's reroll for this hand first, then
    /// the run's free refreshes, then Gold that rises with each paid use.
    pub fn refresh_price(&self) -> RefreshPrice {
        if self.level_reroll || self.refreshes > 0 {
            RefreshPrice::Free
        } else {
            let cost = config::REFRESH_BASE_COST as f32
                * config::REFRESH_COST_GROWTH.powi(self.paid_refreshes as i32)
                * (1.0 - self.stats.refresh_discount.clamp(0.0, 0.9));
            RefreshPrice::Gold((cost.round() as u64).max(1))
        }
    }

    /// Pay for one Refresh. False (and nothing spent) when it can't be afforded.
    pub fn spend_refresh(&mut self) -> bool {
        match self.refresh_price() {
            RefreshPrice::Free => {
                if self.level_reroll {
                    self.level_reroll = false;
                } else {
                    self.refreshes -= 1;
                }
                true
            }
            RefreshPrice::Gold(cost) if self.gold >= cost => {
                self.gold -= cost;
                self.paid_refreshes += 1;
                true
            }
            RefreshPrice::Gold(_) => false,
        }
    }

    /// What Skip pays right now: (gold tip, xp). The xp is a slice of the current bar, so
    /// the boost stays "small" at every level instead of fading to nothing.
    pub fn skip_reward(&self) -> (u64, f32) {
        let gold = (config::SKIP_GOLD_BASE + config::SKIP_GOLD_PER_LEVEL * self.level as f32)
            * self.stats.gold_gain;
        (gold.round() as u64, self.xp_needed * config::SKIP_XP_FRACTION)
    }

    /// Take the Skip payout. The xp goes through `gain_xp`, so if it tips the bar the
    /// level-up simply queues like any other.
    pub fn take_skip(&mut self) -> (u64, f32) {
        let (gold, xp) = self.skip_reward();
        self.gold += gold;
        self.xp += xp;
        self.gain_xp(0.0);
        (gold, xp)
    }

    /// Banish a card: spend a charge and strike what it offers from this run's pool for
    /// good. False when there's no charge or the card isn't a pool entry (a Gold pile is
    /// filler, not a card anyone can steer away from).
    pub fn banish(&mut self, opt: &UpgradeOption) -> bool {
        if self.banishes == 0 {
            return false;
        }
        match opt {
            // A banish strikes the ITEM, every grade of it.
            UpgradeOption::NewItem(i, _) | UpgradeOption::ItemUp(i, _) => {
                self.banned_items.insert(*i);
            }
            UpgradeOption::NewWeapon(w) | UpgradeOption::WeaponUp(w) => {
                self.banned_weapons.insert(*w);
            }
            UpgradeOption::Evolve(base) => match base.def().evolves_to {
                Some(evo) => {
                    self.banned_weapons.insert(evo);
                }
                None => return false,
            },
            UpgradeOption::GoldPile(_) | UpgradeOption::Used(..) | UpgradeOption::Lent(..) => return false,
        }
        self.banishes -= 1;
        true
    }
}

/// Price of the next Refresh (see `PlayerState::refresh_price`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefreshPrice {
    Free,
    Gold(u64),
}

pub fn xp_needed(level: u32) -> f32 {
    let l = level as f32;
    config::XP_BASE + config::XP_PER_LEVEL * (l - 1.0) + config::XP_QUAD * (l - 1.0) * (l - 1.0)
}

// ---------------------------------------------------------------- upgrades

#[derive(Clone, Debug, PartialEq)]
pub enum UpgradeOption {
    NewWeapon(WeaponKind),
    WeaponUp(WeaponKind),
    Evolve(WeaponKind),
    /// An item and the Rarity Grade this copy was rolled at.
    NewItem(ItemKind, Rarity),
    ItemUp(ItemKind, Rarity),
    GoldPile(u64),
    /// Out of the lunch box (`lunch`): a weapon that has a few levels already, and a tome on loan
    /// at this rank, until the run is over.
    Used(WeaponKind, u32),
    Lent(TomeKind, u32),
}

impl UpgradeOption {
    pub fn rarity(&self) -> Rarity {
        match self {
            UpgradeOption::Evolve(_) => Rarity::Legendary,
            UpgradeOption::NewWeapon(_) => Rarity::Rare,
            UpgradeOption::WeaponUp(w) => {
                if w.is_evolution() {
                    Rarity::Epic
                } else {
                    Rarity::Common
                }
            }
            UpgradeOption::NewItem(_, g) | UpgradeOption::ItemUp(_, g) => *g,
            UpgradeOption::GoldPile(_) => Rarity::Common,
            UpgradeOption::Used(..) => Rarity::Rare,
            UpgradeOption::Lent(..) => Rarity::Epic,
        }
    }

    /// The card for one copy of `item` at `grade`, NEW or a stack-up by what `ps` holds.
    pub fn item(item: ItemKind, grade: Rarity, ps: &PlayerState) -> Self {
        if ps.has_item(item) {
            UpgradeOption::ItemUp(item, grade)
        } else {
            UpgradeOption::NewItem(item, grade)
        }
    }

    /// The item this card deals, if it is an item card.
    pub fn item_kind(&self) -> Option<ItemKind> {
        match self {
            UpgradeOption::NewItem(i, _) | UpgradeOption::ItemUp(i, _) => Some(*i),
            _ => None,
        }
    }
}

/// The grade a dealt copy of `item` comes at (§7 "Luck raises grade rolls everywhere"): a
/// ladder roll at `luck`, never below the item's native grade, then `bonus` rungs up (The
/// Static Radio). Cursed items are always Cursed. Always exactly one draw.
pub fn roll_grade(item: ItemKind, luck: f32, bonus: u32, rng: &mut impl Rng) -> Rarity {
    let native = item.def().rarity;
    let rolled = Rarity::roll(luck, rng);
    if native == Rarity::Cursed {
        return Rarity::Cursed;
    }
    rolled.max(native).step_up(bonus)
}

/// Can `ps` still be dealt `item` (pooled, not banished, below its stack cap)?
pub fn item_available(ps: &PlayerState, item: ItemKind) -> bool {
    let d = item.def();
    d.pooled && !ps.banned_items.contains(&item) && ps.item_count(item) < d.max_stacks
}

/// Roll one loot item and the grade it drops at — chests, the Shady Guy, shrines, the Moai
/// and the miniboss cache all deal through here (§7). First a `CURSED_LOOT_CHANCE` for a
/// cursed item; otherwise a grade from `luck` (+ The Static Radio's rung), then an item that
/// can drop at that grade: one native to it `GRADE_NATIVE_SHARE` of the time, else a
/// lower-grade item rolled up to it.
///
/// A FIXED three draws whatever the sheet: the Shady Guy's stock is rolled from the seeded
/// world stream (CLAUDE.md rule 5), where a draw count that depended on a machine's own save
/// would shift every later draw.
pub fn roll_item(ps: &PlayerState, luck: f32, rng: &mut impl Rng) -> (ItemKind, Rarity) {
    let cursed = rng.gen_bool(config::CURSED_LOOT_CHANCE);
    let grade = Rarity::roll(luck, rng).step_up(ps.grade_bonus());
    let pick: f32 = rng.gen_range(0.0..1.0);

    // Cursed: one of the cursed family, if any is still available. Otherwise an item that
    // can drop at the rolled grade: one NATIVE to it GRADE_NATIVE_SHARE of the time (a
    // Legendary roll is mostly Legendaries), else a lower-grade item rolled up to it (a
    // huge Borgar). A fixed share, not per-item weights, so the pool's grade mix can't
    // drown the rare natives out. The one `pick` draw chooses both bucket and item.
    let cursed_items: Vec<ItemKind> = if cursed {
        ItemKind::pool().filter(|i| i.is_cursed() && item_available(ps, *i)).collect()
    } else {
        Vec::new()
    };
    let (bucket, x) = if !cursed_items.is_empty() {
        (cursed_items, pick)
    } else {
        let (native, lower): (Vec<ItemKind>, Vec<ItemKind>) = ItemKind::pool()
            .filter(|i| !i.is_cursed() && item_available(ps, *i) && i.def().rarity <= grade)
            .partition(|i| i.def().rarity == grade);
        let share = config::GRADE_NATIVE_SHARE;
        if lower.is_empty() || (!native.is_empty() && pick < share) {
            let x = if lower.is_empty() { pick } else { pick / share };
            (native, x)
        } else if native.is_empty() {
            (lower, pick)
        } else {
            (lower, (pick - share) / (1.0 - share))
        }
    };
    let grade_of = |i: ItemKind| if i.is_cursed() { Rarity::Cursed } else { grade };
    match bucket.get(((x * bucket.len() as f32) as usize).min(bucket.len().saturating_sub(1))) {
        Some(item) => (*item, grade_of(*item)),
        // Everything capped or banished: a Borgar — it never caps out.
        None => (ItemKind::SpaceBorgar, grade),
    }
}

/// The Legendary a Cursed-Touched elite pays its killing blow (§9, §11): an item `ps` can
/// still take, dealt at Legendary grade — a native Legendary `GRADE_NATIVE_SHARE` of the
/// time (while one is left), else a lower item rolled up to it. Never a cursed item: the
/// curse was the elite's. `None` when nothing can drop.
pub fn roll_legendary(ps: &PlayerState, rng: &mut impl Rng) -> Option<ItemKind> {
    let pick: f32 = rng.gen_range(0.0..1.0);
    let (native, lower): (Vec<ItemKind>, Vec<ItemKind>) = ItemKind::pool()
        .filter(|i| !i.is_cursed() && item_available(ps, *i))
        .partition(|i| i.def().rarity == Rarity::Legendary);
    let share = config::GRADE_NATIVE_SHARE;
    let (bucket, x) = if lower.is_empty() || (!native.is_empty() && pick < share) {
        let x = if lower.is_empty() { pick } else { pick / share };
        (native, x)
    } else {
        (lower, if native.is_empty() { pick } else { (pick - share) / (1.0 - share) })
    };
    bucket.get(((x * bucket.len() as f32) as usize).min(bucket.len().saturating_sub(1))).copied()
}

/// Roll the level-up options (`config::LEVELUP_CARDS` of them).
pub fn roll_upgrades(run: &PlayerState, save: &MetaSave, rng: &mut impl Rng) -> Vec<UpgradeOption> {
    let mut opts: Vec<UpgradeOption> = Vec::new();

    // Guaranteed evolution card if eligible.
    for base in run.evolvable() {
        opts.push(UpgradeOption::Evolve(base));
        if opts.len() >= 2 {
            break;
        }
    }

    let mut pool: Vec<UpgradeOption> = Vec::new();
    // Weapon level-ups
    for w in &run.weapons {
        if w.level < config::MAX_WEAPON_LEVEL && !run.banned_weapons.contains(&w.kind) {
            pool.push(UpgradeOption::WeaponUp(w.kind));
            pool.push(UpgradeOption::WeaponUp(w.kind)); // weight x2
        }
    }
    // New weapons (unlocked, slot free)
    if run.weapons.len() < config::WEAPON_SLOTS {
        for w in WeaponKind::BASE {
            if save.unlocked_weapons.contains(&w) && run.weapon_slot_free(w) && !run.banned_weapons.contains(&w) {
                pool.push(UpgradeOption::NewWeapon(w));
            }
        }
    }
    // Items, each copy dealt at its own rolled grade
    for i in ItemKind::pool() {
        if !item_available(run, i) {
            continue;
        }
        // rarity gate: rarer items appear less often in the raw pool
        let native = i.def().rarity;
        let copies = match native {
            Rarity::Common => 3,
            Rarity::Rare => 2,
            Rarity::Epic | Rarity::Legendary | Rarity::Cursed => 1,
        };
        for _ in 0..copies {
            if rng.gen_bool(rarity_pass(native, run.stats.luck)) {
                let grade = roll_grade(i, run.stats.luck, run.grade_bonus(), rng);
                pool.push(UpgradeOption::item(i, grade, run));
            }
        }
    }

    pool.shuffle(rng);
    for p in pool {
        if opts.len() >= config::LEVELUP_CARDS {
            break;
        }
        // one card per weapon/item: two grades of the same item is not a choice
        let dup = opts.iter().any(|o| o == &p || (o.item_kind().is_some() && o.item_kind() == p.item_kind()));
        if !dup {
            opts.push(p);
        }
    }
    while opts.len() < config::LEVELUP_CARDS {
        opts.push(UpgradeOption::GoldPile(rng.gen_range(15..45)));
    }
    opts
}

fn rarity_pass(r: Rarity, luck: f32) -> f64 {
    let l = luck.clamp(0.0, 2.0) as f64;
    match r {
        Rarity::Common => 0.9,
        Rarity::Rare => 0.55 + 0.2 * l,
        Rarity::Epic => 0.3 + 0.25 * l,
        Rarity::Legendary => 0.12 + 0.2 * l,
        // Luck-blind on purpose: Cursed is the honeypot you walk into, not a reward tier.
        Rarity::Cursed => config::CURSED_CARD_PASS,
    }
}

impl PlayerState {
    pub fn weapon_slot_free(&self, w: WeaponKind) -> bool {
        !self.weapons.iter().any(|i| {
            i.kind == w || i.kind.def().evolves_to == Some(w) || w.def().evolves_to == Some(i.kind)
        })
    }

    /// Apply a chosen upgrade. Returns true if it was an evolution (for fanfare).
    pub fn apply_upgrade(&mut self, opt: &UpgradeOption, save: &MetaSave, greed_stacks: u32) -> bool {
        let mut evolved = false;
        match opt {
            UpgradeOption::NewWeapon(w) => {
                self.weapons.push(WeaponInstance { kind: *w, level: 1, cd: 0.0 });
            }
            UpgradeOption::WeaponUp(w) => {
                if let Some(inst) = self.weapon_mut(*w) {
                    inst.level = (inst.level + 1).min(config::MAX_WEAPON_LEVEL);
                }
            }
            UpgradeOption::Evolve(base) => {
                // Re-check the cap here, not only when dealing: a card dealt before another
                // evolution landed (queued level-ups) must not slip past it.
                let slot_free = self.evolutions_used() < self.evo_cap();
                if let (Some(evo), true) = (base.def().evolves_to, slot_free) {
                    if let Some(inst) = self.weapon_mut(*base) {
                        inst.kind = evo;
                        inst.level = 1;
                        inst.cd = 0.0;
                        evolved = true;
                    }
                }
            }
            UpgradeOption::NewItem(i, g) | UpgradeOption::ItemUp(i, g) => {
                // Re-checked at pick time too: a queued hand can deal the last copy twice.
                if self.item_count(*i) < i.def().max_stacks {
                    self.add_item(*i, *g);
                }
            }
            UpgradeOption::GoldPile(g) => self.gold += g,
            UpgradeOption::Used(w, level) => {
                if self.weapon_slot_free(*w) {
                    self.weapons.push(WeaponInstance { kind: *w, level: (*level).clamp(1, config::MAX_WEAPON_LEVEL), cd: 0.0 });
                }
            }
            UpgradeOption::Lent(t, rank) => self.lent.push((*t, *rank)),
        }
        self.recompute_stats(save, greed_stacks);
        evolved
    }
}

/// The level-up (or shrine/moai) choice panel contents, read by the UI.
#[derive(Resource, Default)]
pub struct ChoicePanel {
    pub title: String,
    pub options: Vec<UpgradeOption>,
    /// True while the player is picking which option to BANISH.
    pub banishing: bool,
    /// Modal panels (shrine loot) don't consume pending level-ups.
    pub is_levelup: bool,
}

impl ChoicePanel {
    /// A level-up that was dealt and not answered: he went down over it (`interact::let_go`).
    pub fn set_aside(&self) -> bool {
        self.is_levelup && !self.options.is_empty()
    }
}

/// Headless self-check of the §3 choice economy and the §15 evolution cap on synthetic
/// sheets. Returns the first violated rule. Pure data — no world needed.
pub fn rules_self_check(save: &MetaSave) -> Result<(), String> {
    let mut rng = StdRng::seed_from_u64(0xA570);

    // Refresh: FREE_REFRESHES free, then Gold rising per paid use; refused when broke.
    let mut ps = PlayerState::new(AstronautKind::Buzz, save);
    for _ in 0..config::FREE_REFRESHES {
        if ps.refresh_price() != RefreshPrice::Free || !ps.spend_refresh() {
            return Err("free refreshes were not free".into());
        }
    }
    let RefreshPrice::Gold(first) = ps.refresh_price() else {
        return Err("refresh stayed free past the free allowance".into());
    };
    ps.gold = first - 1;
    if ps.spend_refresh() || ps.gold != first - 1 {
        return Err("an unaffordable refresh went through".into());
    }
    ps.gold = 10_000;
    if !ps.spend_refresh() || ps.gold != 10_000 - first {
        return Err("a paid refresh did not charge its price".into());
    }
    match ps.refresh_price() {
        RefreshPrice::Gold(next) if next > first => {}
        other => return Err(format!("refresh price did not rise ({first} -> {other:?})")),
    }
    // Lady Fortuna: one free reroll per level-up hand (GDD §5), on top of — and spent
    // before — the run's free refreshes; then she pays like anyone.
    let mut fortuna = PlayerState::new(AstronautKind::Fortuna, save);
    let run_frees = fortuna.refreshes;
    fortuna.open_level_hand();
    for _ in 0..=run_frees {
        if fortuna.refresh_price() != RefreshPrice::Free || !fortuna.spend_refresh() || fortuna.gold != 0 {
            return Err("Lady Fortuna's level reroll or run refreshes were not free".into());
        }
    }
    if fortuna.refreshes != 0 || fortuna.refresh_price() == RefreshPrice::Free {
        return Err("Lady Fortuna's rerolls are unlimited again".into());
    }
    fortuna.open_level_hand();
    if fortuna.refresh_price() != RefreshPrice::Free || !fortuna.spend_refresh() || fortuna.refresh_price() == RefreshPrice::Free {
        return Err("Lady Fortuna's next level-up did not deal exactly one free reroll".into());
    }
    let mut buzz = PlayerState::new(AstronautKind::Buzz, save);
    buzz.open_level_hand();
    if buzz.level_reroll {
        return Err("only Lady Fortuna rerolls a level for free".into());
    }

    // Banish: BANISH_CHARGES charges, strikes the card from the pool for good.
    let mut ps = PlayerState::new(AstronautKind::Buzz, save);
    if ps.banishes != config::BANISH_CHARGES {
        return Err("wrong starting banish charges".into());
    }
    if ps.banish(&UpgradeOption::GoldPile(20)) {
        return Err("a gold pile was banishable".into());
    }
    let item = ItemKind::ALL[0];
    let own = ps.weapons[0].kind;
    if !ps.banish(&UpgradeOption::NewItem(item, Rarity::Common)) || !ps.banish(&UpgradeOption::WeaponUp(own)) {
        return Err("a banish with charges left was refused".into());
    }
    for _ in 0..300 {
        for o in roll_upgrades(&ps, save, &mut rng) {
            match o {
                UpgradeOption::NewItem(i, _) | UpgradeOption::ItemUp(i, _) if i == item => {
                    return Err("a banished item was dealt again".into());
                }
                UpgradeOption::WeaponUp(w) | UpgradeOption::NewWeapon(w) if w == own => {
                    return Err("a banished weapon was dealt again".into());
                }
                _ => {}
            }
        }
    }
    ps.banishes = 0;
    if ps.banish(&UpgradeOption::NewItem(ItemKind::ALL[1], Rarity::Common)) {
        return Err("banished with no charges".into());
    }

    // Skip: a Gold tip and an XP boost, nothing else.
    let mut ps = PlayerState::new(AstronautKind::Buzz, save);
    let (gold, xp) = ps.skip_reward();
    let before = (ps.gold, ps.xp, ps.level);
    ps.take_skip();
    if gold == 0 || xp <= 0.0 || ps.gold != before.0 + gold || (ps.xp <= before.1 && ps.level == before.2) {
        return Err("skip did not pay its Gold tip and XP boost".into());
    }

    // Evolution cap: two weapons ready, one slot.
    let pairs: Vec<(WeaponKind, ItemKind)> = WeaponKind::BASE
        .iter()
        .filter_map(|w| match (w.def().evolves_to, w.def().evo_item) {
            (Some(_), Some(i)) => Some((*w, i)),
            _ => None,
        })
        .take(2)
        .collect();
    if pairs.len() < 2 {
        return Err("need two evolvable weapons to test the cap".into());
    }
    let mut ps = PlayerState::new(AstronautKind::Buzz, save);
    ps.weapons = pairs
        .iter()
        .map(|(w, _)| WeaponInstance { kind: *w, level: config::MAX_WEAPON_LEVEL, cd: 0.0 })
        .collect();
    for (_, i) in &pairs {
        ps.add_item(*i, i.def().rarity);
    }
    if ps.evolvable().len() != 2 {
        return Err("both ready weapons should be evolvable before the cap bites".into());
    }
    if !ps.apply_upgrade(&UpgradeOption::Evolve(pairs[0].0), save, 0) {
        return Err("the first evolution failed".into());
    }
    if !ps.evolvable().is_empty() || ps.apply_upgrade(&UpgradeOption::Evolve(pairs[1].0), save, 0) {
        return Err("a second evolution got past the cap of 1".into());
    }
    if roll_upgrades(&ps, save, &mut rng).iter().any(|o| matches!(o, UpgradeOption::Evolve(_))) {
        return Err("an evolution card was dealt past the cap".into());
    }
    // (what a card holds out to him: the other half of it and its patch, or nothing at all)
    use crate::ui::{cards::CardSpec, patches::Patch};
    let promise = |ps: &PlayerState| CardSpec::of(&UpgradeOption::ItemUp(pairs[1].1, Rarity::Common), ps, save, 0).hint;
    if promise(&ps).is_some() {
        return Err("an item card still advertised an evolution past the cap".into());
    }
    ps.evo_slots_bonus = 1; // what Tome of Ascension grants
    if ps.evolvable() != vec![pairs[1].0] {
        return Err("an extra evolution slot did not reopen the second evolution".into());
    }
    if !matches!(promise(&ps), Some((Patch::Weapon(w), _, true)) if w == pairs[1].0) {
        return Err("a free evolution slot hid the catalyst hint".into());
    }

    // "One more chance" (§13): one per astronaut per run, only while the option is on.
    let canon = AssistOptions::default();
    let token = AssistOptions { revive_token: true, ..canon };
    let mut ps = PlayerState::new(AstronautKind::Buzz, save);
    ps.hp = 0.0;
    if ps.try_revive_token(&canon) || ps.revives != 0 {
        return Err("a revive token fired with the option off".into());
    }
    if !ps.try_revive_token(&token) || ps.dead || ps.hp <= 0.0 || ps.iframes < config::REVIVE_TOKEN_IFRAMES {
        return Err("the revive token did not bring the astronaut back".into());
    }
    ps.hp = 0.0;
    if ps.try_revive_token(&token) || ps.revives != 1 {
        return Err("the revive token fired twice in one run".into());
    }
    Ok(())
}
