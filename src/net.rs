//! Co-op networking layer (host-authoritative).
//!
//! Design (per the GDD): one machine is the HOST and owns the simulation — the swarm,
//! the clock, bosses, loot. Clients send only *input intent* and locally predict their
//! own astronaut; everything else is replicated down. Auto-attacks mean there's no
//! "did my shot hit?" latency pain — the host decides and it looks the same to everyone.
//!
//! What replicates (deliberately small — with ~1200 enemies, bandwidth is the budget):
//!   * `PlayerId`        — who an astronaut belongs to
//!   * `NetTransform`    — position/facing/slide of each astronaut
//!   * `PlayerVitals`    — hp / max_hp / level, for teammate HUD + the down-state
//!   * `NetHero`         — which hero it is, so every machine draws the right suit
//!   * `NetWorn`         — what he has on besides: parts, a hat, a dye (`worn`)
//!   * `NetComet`        — its Comet Combo, for its owner's HUD and everyone's tail sparks
//!   * `NetItemVis`      — what its items look like (ghost co-pilot, burning trail, hover,
//!                         Widow halo) and the host-owned item state its owner's HUD shows
//! A player's *build* (weapons, items, cards) is picked locally — each player picks their
//! own upgrades — and synced UP to the host (`PlayerBuildMsg`), which simulates it; only its
//! visible effects come back down. What he lays his hands on goes up too (`guests`): the chests,
//! the shrines and the way out are the squad's, and the host's to give.
//!
//! Enemies are not replicated one by one: the crowd, the bosses, their blows and the loot are
//! streamed (`netenemy`). How it all came to be, and how to try each part: `NETCODE NOTES` at the
//! bottom.

use crate::guests::{self, DealMsg, UseMsg};
use crate::interact;
use crate::player::{InputIntent, LocalPlayer, PlayerId};
use crate::ui::menus::About;
use crate::worn::{NetWorn, Worn};
use std::collections::HashMap;
use bevy::prelude::*;
use bevy_replicon::prelude::*;
use bevy_replicon::shared::backend::connected_client::NetworkId;
use bevy_replicon_renet::{
    netcode::{
        ClientAuthentication, ConnectToken, NetcodeClientTransport, NetcodeServerTransport, ServerAuthentication,
        ServerConfig, NETCODE_KEY_BYTES, NETCODE_USER_DATA_BYTES,
    },
    renet::ConnectionConfig,
    RenetChannelsExt, RenetClient, RenetServer, RepliconRenetPlugins,
};
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use bevy::time::common_conditions::on_timer;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

/// Two builds meet only if they are the same code: this is a hash of the source (`build.rs`), so
/// nobody has to remember to change it with the wire, or with anything else that both machines work
/// out for themselves (the planet under them above all). Any other build is refused, by a handshake
/// that never completes (with the wrong id the packets do not even decrypt), so
/// `watch_client_connection` is what turns the resulting timeout into a readable "different
/// version?" line.
pub const PROTOCOL_ID: u64 = hex(env!("ASTROBONK_CODE"));

/// The beginning of it: what two players compare when they cannot find each other.
pub fn version() -> &'static str {
    &env!("ASTROBONK_CODE")[..6]
}

const fn hex(s: &str) -> u64 {
    let (s, mut n, mut i) = (s.as_bytes(), 0u64, 0);
    while i < s.len() {
        let d = if s[i] <= b'9' { s[i] - b'0' } else { s[i] - b'a' + 10 };
        (n, i) = (n << 4 | d as u64, i + 1);
    }
    n
}

pub const DEFAULT_PORT: u16 = 5011;
pub const MAX_PLAYERS: usize = 4;

/// How this instance is participating. Solo is the default and behaves exactly like
/// the single-player game (no sockets opened).
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum NetRole {
    #[default]
    Solo,
    Host,
    Client,
}

impl NetRole {
    pub fn is_networked(&self) -> bool {
        !matches!(self, NetRole::Solo)
    }
    /// The host simulates; solo also "simulates" (it's its own host).
    pub fn simulates(&self) -> bool {
        !matches!(self, NetRole::Client)
    }
}

/// Replicated astronaut pose. We send a compact surface-direction + facing rather than a
/// full Transform: on a sphere the position IS a unit direction plus a height, so this is
/// both smaller and reconstructable exactly.
#[derive(Component, Serialize, Deserialize, Clone, Copy, Debug)]
pub struct NetTransform {
    pub dir: Vec3,
    pub height: f32,
    pub facing: Vec3,
    /// Mid-slide. Rides the pose rather than being derived on the client: a slide is a
    /// speed burst the finite-differenced speed can't tell apart from a bhop, and the rig
    /// has to TUCK for the whole slide, not just while it happens to be fast. Also set
    /// through a Slam's dive and a grind, which wear the same tuck.
    pub sliding: bool,
    /// Riding a Grind-Line: every machine throws rail sparks under it.
    pub grinding: bool,
    /// The weapon-mounted flashlight is on (F, §13) — teammates see each other's beams.
    pub light: bool,
    /// Sat down on something (`camp`).
    pub sat: bool,
}

/// Which hero an astronaut is, as an explicit wire code (`hero_code`). Replicated so every
/// machine draws a teammate in THEIR suit — without it a client could only guess a palette
/// by slot. Written only when it changes, so it costs nothing after the join.
#[derive(Component, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetHero(pub u8);

/// An astronaut's Comet Combo as the HUD needs it. The HOST computes every astronaut's
/// combo (it owns the horde the tail is counted from) and mirrors it here; each machine's
/// HUD — the host's included — reads only this, so there is one presentation path.
///
/// `fires` is a lifetime counter rather than a "just cashed out" flag: replication sends
/// the LATEST value, so a one-frame flag can be skipped entirely, while a counter that went
/// up is noticed no matter how many updates were lost. `peak` is that cash-out's tail.
#[derive(Component, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NetComet {
    pub active: bool,
    pub count: u16,
    /// Charge progress quantized to 0..=255 — the HUD bar has 12 cells, and a coarse value
    /// only changes (and so only replicates) a few times a second.
    pub progress: u8,
    pub fires: u16,
    pub peak: u16,
}

/// What an astronaut's items look like, for every machine that draws it. HOST-written
/// (`items::push_net_item_vis`), only on change. Persistent looks ride here; one-shots (a
/// yo-yo throw, a singularity, a death-save) ride the hazard event lane instead.
#[derive(Component, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NetItemVis {
    /// Second Astronaut's mirrored weapon as `WeaponKind::code() + 1`; 0 = no ghost.
    pub ghost: u8,
    /// ITEMVIS_* bits.
    pub flags: u8,
    /// Widow's Ring's death-save recharge, whole seconds left (0 = ready) — the host ticks
    /// it, and a joiner's HUD shows it.
    pub widow_cd: u8,
    /// Flashlight strength (Tome of Nightfall) as `lamp_code`, so every machine lights each
    /// astronaut's beam as its owner does. 0 = never written (drawn at the base 1.0).
    pub lamp: u8,
    /// Antipode Blink's recharge, whole seconds left (0 = charged) — host-ticked, for the
    /// owner's HUD dial.
    pub blink_cd: u8,
    /// Enemies at this astronaut's antipode (capped at 255), the §4 HUD tell. Only counted
    /// for a blink carrier: the far side is a crowd the joiner's stream never covers.
    pub antipode: u8,
}

/// Flashlight multiplier on the wire: tenths, so the tome's +10% per rank is exact.
pub fn lamp_code(flashlight: f32) -> u8 {
    (flashlight * 10.0).round().clamp(1.0, 255.0) as u8
}

pub fn lamp_from_code(c: u8) -> f32 {
    if c == 0 {
        1.0
    } else {
        c as f32 / 10.0
    }
}

/// Laying a Comet Tail right now (carrying it and moving).
pub const ITEMVIS_TRAIL: u8 = 1;
/// Held up by Anti-Grav Boots.
pub const ITEMVIS_HOVER: u8 = 2;
/// Widow's Ring is live (at 1 HP): every machine draws its halo over that astronaut.
pub const ITEMVIS_WIDOW: u8 = 4;
/// Dead Man's Tether already spent this run — a client's own HUD reads it from here, since
/// the rewind happened on the host.
pub const ITEMVIS_TETHER_SPENT: u8 = 8;
/// Guns jammed by The Overheat. The host counts the volleys; a joiner's cosmetic fire
/// stops on this, so its screen jams when the real guns do.
pub const ITEMVIS_JAMMED: u8 = 16;
/// The Static is among the crowd at the antipode — the blink would land in it.
pub const ITEMVIS_ANTIPODE_STATIC: u8 = 32;
/// A boss stands at the antipode.
pub const ITEMVIS_ANTIPODE_BOSS: u8 = 64;
/// Boomerang Insurance is armed (it pays once per dip below its line).
pub const ITEMVIS_INSURED: u8 = 128;

/// Replicated teammate vitals — what another player's HUD marker needs to show.
#[derive(Component, Serialize, Deserialize, Clone, Copy, Debug, Default)]
pub struct PlayerVitals {
    pub hp: f32,
    pub max_hp: f32,
    pub level: u32,
    /// Down: a Tumbling Beacon (§11) — or claimed by The Static (`VITALS_CLAIMED`).
    pub down: bool,
    /// "One more chance" revives spent (§13). A counter, so a joiner's HUD sees the token
    /// go and announces the revive even if a replication update in between was dropped.
    pub revives: u8,
    // ---- appended (P18): the §11 co-op rules ----
    /// The Static Meter while down, 0..=255 of full.
    pub static_meter: u8,
    /// A teammate's revive in progress, 0..=255 of done.
    pub revive: u8,
    /// VITALS_* bits.
    pub status: u8,
    /// Drop-in grace left, whole seconds (the autopilot's clock; the HUD shows it).
    pub grace: u8,
    /// The level the host seated this astronaut at as a drop-in (0 = there from the start).
    /// The joiner levels its own sheet up to it (`coop::adopt_drop_in`).
    pub drop_level: u8,
    /// The glass over his oxygen: what is left of it is the host's to say, like his health.
    pub shield: f32,
    /// `PlayerState::blows` and `dodges`: a joiner feels, hears and reads each one as it is counted.
    pub blows: u8,
    pub dodges: u8,
    /// Whose the last of those blows was (`met::Who::code`; 0 = nobody's).
    pub got_by: u8,
}

impl PlayerVitals {
    /// What everybody is told of a sheet. The very first copy of a body too (`player::spawn_player`):
    /// one that began blank was a blow, a dodge and an empty shield to the man it belongs to, on
    /// every new planet.
    pub fn of(ps: &crate::run::PlayerState) -> Self {
        Self {
            hp: ps.hp,
            max_hp: ps.stats.max_hp,
            level: ps.level,
            down: ps.dead,
            revives: ps.revives.min(u8::MAX as u32) as u8,
            static_meter: meter_code(ps.static_meter),
            revive: meter_code(ps.revive),
            status: (if ps.claimed { VITALS_CLAIMED } else { 0 })
                | (if ps.adrenaline > 0.0 { VITALS_ADRENALINE } else { 0 })
                | (if ps.chill > 0.0 { VITALS_CHILLED } else { 0 })
                | crate::parts::status(ps),
            grace: ps.grace.ceil().clamp(0.0, 255.0) as u8,
            drop_level: ps.drop_level.min(u8::MAX as u32) as u8,
            shield: ps.shield,
            blows: ps.blows,
            dodges: ps.dodges,
            got_by: ps.got_by.map_or(0, crate::met::Who::code),
        }
    }
}

/// Claimed by The Static: out, and unseen, until the next teleporter.
pub const VITALS_CLAIMED: u8 = 1;
/// His epaulettes have overruled a blow and are getting their breath back (`parts`).
pub const VITALS_OVERRULED: u8 = 8;
/// The lamp on his shoulder has been on, this run (`parts`).
pub const VITALS_LAMP_OUT: u8 = 16;
/// Hero's Adrenaline is running (the joiner's own prediction runs faster with it).
pub const VITALS_ADRENALINE: u8 = 2;
/// A teammate's cryo field is chilling this astronaut (slower, predicted too).
pub const VITALS_CHILLED: u8 = 4;

/// Quantize a 0..1 meter for the wire.
fn meter_code(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Host -> client: "you are player N". The client cannot infer this: replicon 0.40 exposes
/// no local-client-id API, and PlayerId alone can't identify "me" — the client's own
/// predicted astronaut and the HOST's astronaut are both PlayerId(0). Without this the
/// client can't tell which replicated astronaut is the server's copy of itself, and would
/// draw a ghost twin of itself standing wherever the host thinks it is.
///
/// Sent on an ORDERED channel (a dropped identity packet would strand the client
/// permanently) and re-sent on a timer, because a non-independent server message aimed at
/// a not-yet-`AuthorizedClient` is dropped with only an error log.
#[derive(Message, Serialize, Deserialize, Clone, Copy, Debug)]
pub struct AssignPlayerId(pub u8);

/// The authoritative run: seed, world chain, clock and shared counters.
///
/// Without this a joiner generates its world from its OWN `fresh_seed()`, so every rock,
/// pot, chest, shop and shrine lands somewhere different — and the streamed horde walks
/// through scenery that isn't there. The seed is what makes both machines build the same
/// planet; everything else here keeps the joiner's HUD from lying.
///
/// ~70 bytes at 4 Hz is 0.3 KB/s — noise next to the crowd stream.
#[derive(Message, Serialize, Deserialize, Clone, Debug)]
pub struct RunSnapMsg {
    /// Which of the host's runs this is (`SessionState::run_gen`). A session outlives its
    /// runs, so a snapshot of the run that just ENDED can still be in flight (this lane is
    /// unordered) when the joiner is already back in the lobby. The generation is how it
    /// tells that straggler from the next run; the seed cannot, two daily runs share one.
    pub run_gen: u32,
    /// Counted up with each one sent. They can overtake each other on the way, and an old one
    /// would shut the way out again for a moment, and have it announced twice (L35).
    pub seq: u32,
    pub run_seed: u64,
    /// The place on the road (a row of `content::journey`, so nobody has to be told which world
    /// that is), and where on it the run began.
    pub stage: u8,
    pub from: u8,
    pub timer: f32,
    pub elapsed: f32,
    pub total_elapsed: f32,
    pub difficulty: f32,
    pub kills: u64,
    pub gold_collected: u64,
    pub silver_run: u64,
    pub static_active: bool,
    pub static_timer: f32,
    pub boss_spawned: bool,
    pub boss_dead: bool,
    pub teleporter_open: bool,
    /// The guaranteed miniboss-#1 cache (§3): where it stands while unopened. A client
    /// spawns/pops its copy from this alone (`interact::sync_reward_cache`).
    pub reward_chest: Option<[f32; 3]>,
    /// Mars's MIGRATING DUST STORM. The host rolls where it forms and when; a client
    /// dead-reckons the drift between snapshots from the heading, so 4 Hz is plenty for a
    /// cell that moves 3 m/s. Without it a joiner neither sees the storm nor gets the haze
    /// that tells them the ranged horde has lost them.
    pub storm_active: bool,
    pub storm_dir: [f32; 3],
    pub storm_heading: [f32; 3],
    pub storm_radius: f32,
    /// §3 diegetic difficulty: how much of the sun is eaten — both machines light the same sky.
    pub sun_shrink: f32,
    /// §4 day/night: how far the sun has turned this stage. A client dead-reckons it between
    /// snapshots (`daynight::drift_sun`), so both machines light — and judge night by — one sun.
    pub sun_phase: f32,
    /// The Dark Moon's CRAWL: where The Static is massing / erupting, as direction + mass
    /// (`gimmicks::Crawl::to_wire`; a handful of sites at most). A client masses them on
    /// between snapshots and draws them through the ground.
    pub crawl: Vec<[f32; 4]>,
    /// The Static Radio is in the party (The Static comes early; the pause screen's threat
    /// line and anything else a joiner derives from `Scaling` must know).
    pub static_radio: bool,
    /// §13 "difficulty as options": the HOST's assists govern the whole squad's run, and a
    /// joiner's HUD shows the ASSISTED tag and its "one more chance" token from these.
    pub assist: crate::save::AssistOptions,
    pub assisted: bool,
    // ---- appended (P18) ----
    /// STATIC CASCADE's link charge, 0..1 (every HUD shows it while two storm-callers link).
    pub cascade_charge: f32,
    /// The squad's §11 feats so far (`RunState::feats`): a joiner's lobby line names them
    /// when the run ends. A handful of records at most.
    pub feats: Vec<FeatRec>,
    // ---- appended (P31) ----
    /// Greed Shrines taken this run (L23): each one raises EVERY sheet's luck and difficulty,
    /// so a joiner folds them into its own stats (and so into the build it sends up).
    pub greed_stacks: u32,
    // ---- appended (P14) ----
    /// What is left of this world (`interact::Ledger`). None while the host's own count is still
    /// of the last one.
    pub left: Option<crate::interact::Left>,
    /// The next chest's price hangs on it.
    pub chest_opens: u32,
    pub score: ScoreRec,
    // ---- appended (P11) ----
    /// The gnomes the sun has found (`neighbours::gnome::Stones`): they are in everybody's way.
    pub stones: Vec<[f32; 4]>,
    // ---- appended (P09) ----
    /// What the sky is doing (`events::On`): the rest every machine works out for itself.
    pub event: Option<crate::events::EventRec>,
    // ---- appended (P33) ----
    /// Somebody has rung at the door (`door::Rung`): who, and how long ago.
    pub rung: Option<(u8, f32)>,
    /// The chest of whoever waited here (`door::Hoard`): where, and how many cards are in it.
    pub hoard: Option<([f32; 3], u8)>,
    /// They are between two worlds (`passage::Between`).
    pub between: Option<(u8, u8, f32, f32)>,
    // ---- appended (P34) ----
    /// Who is ready to go at the camp's door (`camp::door::Ready`).
    pub ready: (u8, u8, u8),
}

/// The rest of what a run pays on (`run::Tally`, `director::silver_payout`): a joiner is paid on
/// his own machine, out of the squad's work and off his own sheet (D5).
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub struct ScoreRec {
    pub daily: bool,
    pub boss_kills: u64,
    pub static_secs: f32,
    pub static_peak: f32,
    pub static_silver: u64,
    pub pots: u64,
    pub chests: u64,
    pub shrines: u64,
}

/// One `duos::SquadFeat` on the wire: explicit codes (`CoopFeat::code`, `hero_code`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub struct FeatRec {
    pub feat: u8,
    pub a: u8,
    pub a_hero: u8,
    pub b: u8,
    pub b_hero: u8,
    pub count: u16,
}

/// HOST -> CLIENT: the session is over. Sent just before the host drops the connection, so
/// a joiner lands back on the menu with a reason instead of a timeout. Only the host ending
/// co-op sends it; a finished RUN does not end the session (see `RunOverMsg`).
#[derive(Message, Serialize, Deserialize, Clone, Copy, Debug)]
pub struct SessionEndMsg {
    /// SESSION_END_* code. Explicit numbers: this is a wire format.
    pub reason: u8,
}

pub const SESSION_END_BY_HOST: u8 = 0;

/// HOST -> CLIENT: the run is over, the session is not. Every joiner gets the end of it on his
/// own machine — the last picture, the results, his pay (M26, D5) — and follows the host into its
/// next run from there, still connected: a squad plays run after run without hosting and joining
/// again each time.
#[derive(Message, Serialize, Deserialize, Clone, Copy, Debug)]
pub struct RunOverMsg {
    /// The run that ended; its late snapshots are ignored from now on.
    pub run_gen: u32,
    /// RUN_OVER_* code. Explicit numbers: this is a wire format.
    pub reason: u8,
}

pub const RUN_OVER_VICTORY: u8 = 0;
pub const RUN_OVER_WIPED: u8 = 1;
pub const RUN_OVER_ABANDONED: u8 = 2;

/// LOCAL (never networked): the pause menu's LEAVE / END SESSION button. A client leaves
/// (the host plays on); a host ends the session for everyone and keeps its run solo.
#[derive(Message, Clone, Copy, Debug)]
pub struct LeaveSession;

/// Client-side: has the authoritative run arrived yet? A joiner must NOT build its world
/// until it has the host's seed, or it builds the wrong one and has to tear it down.
#[derive(Resource, Default)]
pub struct RunSync {
    pub seeded: bool,
    /// A world is standing (set by `enter_run`, cleared when the run is left). Only then
    /// can a snapshot ask for a rebuild — before it, `enter_run` builds the right one.
    pub world_built: bool,
    /// The (run seed, stage) the standing world was generated from. Compared with every
    /// snapshot rather than trusting the stage number alone: a world built from any other
    /// seed (the host's next run, which also starts on stage 0) has every rock, pot and
    /// shrine somewhere the host never put them.
    pub built_for: Option<(u64, usize)>,
    /// Set when the host's snapshot describes a world we are not standing on. A client
    /// cannot reach `stage_transition` on its own — that runs off the teleporter
    /// interaction, which is host-only — so this is the only signal it gets.
    pub pending_stage: Option<usize>,
    /// The oldest run generation still accepted (see `RunSnapMsg::run_gen`). Raised past a
    /// run when it ends, and to each run adopted, so a straggler can never pull us back.
    pub min_gen: u32,
    /// The newest of its snapshots so far (`RunSnapMsg::seq`).
    pub heard: u32,
    /// The world whose ledger has been settled once (`guests::settle_up`): what goes from it now,
    /// goes before his eyes.
    pub settled: Option<(u64, usize)>,
}

impl RunSync {
    /// Which of the host's worlds stands here: (run generation, stage). By generation and not
    /// by seed, for two daily runs share one.
    pub fn world(&self) -> Option<(u32, u8)> {
        let (_, stage) = self.built_for.filter(|_| self.world_built && self.pending_stage.is_none())?;
        Some((self.min_gen, stage as u8))
    }
}

/// CLIENT: the suit a joiner had on when the session ended under him, with everything in it. If
/// he is back before that run is over, and in the same suit, it is handed to him at the door
/// (`enter_run`) instead of a stranger's at half the squad's level (M27).
#[derive(Resource, Default)]
pub struct Kept {
    his: Option<KeptSheet>,
    /// He is in a run now that he had walked out of.
    pub back: bool,
}

struct KeptSheet {
    seed: u64,
    run_gen: u32,
    /// How far the run was. A host who starts the program again counts his runs from one again,
    /// and today's challenge has the same seed all day.
    at: f32,
    sheet: crate::run::PlayerState,
    /// What he had used up of the world he left, and which that was.
    spent: (usize, interact::Spent),
    /// What he was still to pick from.
    owed: interact::Hands,
}

/// What a joiner finds at the door: his own things, if this is the run he left.
pub struct HandedBack {
    pub sheet: crate::run::PlayerState,
    /// What he had used up, if it is the same world still.
    pub spent: Option<interact::Spent>,
    pub owed: interact::Hands,
}

impl KeptSheet {
    fn of(ps: &crate::run::PlayerState, run: &crate::run::RunState, sync: &RunSync, spent: interact::Spent, owed: interact::Hands) -> Self {
        Self { seed: run.run_seed, run_gen: sync.min_gen, at: run.total_elapsed, sheet: ps.clone(), spent: (run.stage, spent), owed }
    }
}

impl Kept {
    pub fn hand_back(&mut self, run: &crate::run::RunState, sync: &RunSync) -> Option<HandedBack> {
        let his = self.his.take_if(|k| (k.seed, k.run_gen, k.sheet.character) == (run.run_seed, sync.min_gen, run.character) && run.total_elapsed + 5.0 >= k.at);
        self.back = his.is_some();
        let KeptSheet { mut sheet, spent: (stage, spent), owed, .. } = his?;
        // he may have been down when the line went dead; the host puts him back on his feet
        sheet.rejoin();
        Some(HandedBack { sheet, spent: (stage == run.stage).then_some(spent), owed })
    }
}

/// Headless self-check: a joiner who drops out finds his suit as he left it, and what he had used
/// up of that world used up; on the next one it is all new, and in another run nothing is his.
pub fn kept_self_check() -> Result<(), String> {
    use crate::content::{characters::SuitKind, items::ItemKind, planets::PlanetKind, Rarity};
    use crate::interact::{Hands, InteractKind, Interactable, Spent, Thing};
    let save = crate::save::MetaSave::default();
    let suit = SuitKind::Buzz;
    let mut run = crate::run::RunState::new(suit, PlanetKind::Moon, &save);
    let sync = RunSync { min_gen: 3, ..default() };
    let coat = |sold| vec![(ItemKind::SpaceBorgar, Rarity::Common, 30, sold)];
    let stall = |kind, used, stock| Interactable { kind, used, chest_item: None, stock };
    let world = |used, sold| {
        let mut w = World::new();
        w.spawn((Thing(7), stall(InteractKind::ShadyGuy, false, coat(sold))));
        w.spawn((Thing(8), stall(InteractKind::Moai, used, Vec::new())));
        w.spawn((Thing(9), stall(InteractKind::Chest, used, Vec::new())));
        w
    };

    let mut ps = crate::run::PlayerState::new(suit, &save);
    (ps.level, ps.tether_used, ps.free_microwave) = (9, true, 0);
    (run.stage, run.total_elapsed, run.microwave_used) = (1, 700.0, true);
    let mut left = world(true, true);
    let mut q = left.query::<(&Thing, &Interactable)>();
    // (he is looking at three cards out of a cache when the line goes dead)
    let cards = vec![crate::run::UpgradeOption::item(ItemKind::SpaceBorgar, Rarity::Rare, &ps); 3];
    let mut table = crate::run::ChoicePanel { title: "MINIBOSS CACHE".into(), options: cards.clone(), ..default() };
    let owed = Hands::default().gather(&mut table);
    table = crate::run::ChoicePanel { options: cards, is_levelup: true, ..default() };
    if !Hands::default().gather(&mut table).is_empty() {
        return Err("a level-up was kept twice".into());
    }
    let mut kept = Kept { his: Some(KeptSheet::of(&ps, &run, &sync, Spent::of(&run, &ps, q.iter(&left)), owed)), back: false };

    // another of the host's runs, and nothing of it is his
    if kept.hand_back(&run, &RunSync { min_gen: 4, ..default() }).is_some() || kept.back {
        return Err("a joiner was given his suit back in a run he never was in".into());
    }
    let Some(HandedBack { sheet, spent: Some(spent), owed }) = kept.hand_back(&run, &sync) else {
        return Err("a joiner who came back to the same world did not get his own things".into());
    };
    if owed.is_empty() {
        return Err("the cards a joiner was looking at when the line went dead are gone".into());
    }
    if (sheet.level, sheet.tether_used, kept.back, spent.microwave) != (9, true, true, true) {
        return Err(format!("he came back at level {} (tether spent: {}, microwave spent: {})", sheet.level, sheet.tether_used, spent.microwave));
    }
    let mut again = world(false, false);
    // (every new body has its free microwave refilled)
    let me = again.spawn(crate::run::PlayerState { free_microwave: 1, ..sheet }).id();
    spent.put_back(me, &mut again);
    let mut q = again.query::<(&Thing, &Interactable)>();
    let stand: Vec<(u8, bool, bool)> = q.iter(&again).map(|(t, it)| (t.0, it.used, it.stock.iter().any(|s| s.3))).collect();
    // (the chest is the squad's: that one the ledger answers for)
    if stand != [(7, false, true), (8, true, false), (9, false, false)] || again.get::<crate::run::PlayerState>(me).is_none_or(|p| p.free_microwave != 0) {
        return Err(format!("what a joiner had used up came back as {stand:?}"));
    }
    // the squad has moved on meanwhile: his suit, and a world that is new to him
    let mut kept = Kept { his: Some(KeptSheet::of(&ps, &run, &sync, Spent::default(), Hands::default())), back: false };
    run.stage = 2;
    if !kept.hand_back(&run, &sync).is_some_and(|b| b.spent.is_none()) {
        return Err("a joiner found the last world's empty shelves on the next".into());
    }
    Ok(())
}

/// One boss on the wire. Bosses get their OWN lane rather than riding the crowd stream for
/// two reasons: every boss is a Bruiser to the crowd's side of the game and picks its mesh from
/// `BossKind` instead, so a crowd record would draw THE CRATERPILLAR as a Bruiser; and the
/// HUD edge marker has to point at a boss from the far side of the planet, so bosses must
/// never be interest-culled.
///
/// There are at most three at once, so this lane uses exact f32 positions and plain
/// postcard encoding — quantizing would save bytes nobody is short of.
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub struct BossRec {
    pub id: u16,
    pub kind: u8,
    pub dir: [f32; 3],
    /// Fraction of max HP. The client's proxy carries max_hp = 1.0, so the boss bar
    /// (which reads Enemy.hp / Enemy.max_hp) is correct without sending absolute numbers.
    pub hp_frac: f32,
    /// What it is at: the whole of its `bosses::Fight`, which a joiner runs on by himself
    /// between two of these. Everything that is drawn, heard and felt of it follows from it.
    pub phase: u8,
    pub step: u8,
    pub at: u8,
    pub n: u8,
    pub t: f32,
    pub clock: f32,
    pub aim: [f32; 3],
    pub mark: [f32; 3],
    pub way: [f32; 3],
    pub extra: f32,
}

/// Something of a boss that stands somewhere of its own (`bosses::Part`): a helmet of the choir,
/// a shaft.
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub struct PartRec {
    pub boss: u16,
    pub role: u8,
    pub idx: u8,
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub t: f32,
    pub whole: f32,
    pub hp_frac: f32,
}

#[derive(Message, Serialize, Deserialize, Clone, Debug)]
pub struct BossSnapMsg {
    pub bosses: Vec<BossRec>,
    pub parts: Vec<PartRec>,
}

/// CLIENT -> HOST: "this is my build".
///
/// The one piece of client->host traffic besides input, and it is unavoidable: the host
/// spawns a peer with a FRESH LEVEL-1 SHEET (`carried: None`), card picks happen on the
/// client, and combat damage rolls use `rand::thread_rng()` throughout combat.rs — so there
/// is no lockstep or derived-hit scheme that would let the host recompute the peer's numbers
/// itself. The host must be told them.
///
/// Sends the DERIVED Stats for everything an item does through `recompute_stats` — immune
/// to the two machines disagreeing about how a boost is applied — AND the item list itself,
/// because the §7 items that DO things (a yo-yo, a trail, a death-save) are simulated by the
/// host for every astronaut, and it has to know who carries what.
///
/// ~130 B twice a second (`send_player_build`), changed or not, so whatever goes missing heals
/// by itself instead of leaving the peer weak for good.
#[derive(Message, Serialize, Deserialize, Clone, Debug)]
pub struct PlayerBuildMsg {
    /// NOT cosmetic: the character gates hero branches the host evaluates every frame
    /// (Nova's sprint attack-speed bonus, etc.). The connect token already seated the peer
    /// as this hero; the heartbeat keeps it so, and would correct the sheet, the host-side
    /// rig (`milo::refit`) and, through NetHero, every client's view of it.
    pub character: crate::content::characters::AstronautKind,
    /// `worn::Worn::to_wire`: off HIS save, which the host has never seen.
    pub worn: [u8; 4],
    pub level: u32,
    pub stats: crate::stats::Stats,
    /// (weapon, level) pairs. Cooldowns are deliberately NOT sent — they are host-side
    /// firing cadence, and overwriting them every heartbeat would stutter the peer's guns.
    pub weapons: Vec<(crate::content::weapons::WeaponKind, u32)>,
    /// Every copy held, as (`ItemKind::code`, `Rarity::code`) — explicit wire codes.
    pub items: Vec<(u8, u8)>,
    // ---- appended (P14) ----
    /// The world that stands on the sender's machine: (run generation, stage), `None` while
    /// one is being built or there is none. How the host learns that a newcomer, or a joiner
    /// on the next planet, can be told what lies about there (`Arrived`).
    pub world: Option<(u32, u8)>,
    /// What there is once a run, and he has had it: Dead Man's Tether, and how often "one more
    /// chance". The host spends them; but the body it makes for one who left and came back is new.
    pub tether_used: bool,
    pub revives: u8,
    /// (and so is the lamp on his shoulder: `parts::lamp`)
    pub lamp_used: bool,
}

/// LOCAL (HOST): the world we are in now stands on this client's machine too. Whatever was
/// said about it before that fell on the floor over there, and `netenemy` says it again: the
/// loot that lies about (M25), and the horde.
#[derive(Message, Clone, Copy, Debug)]
pub struct Arrived(pub Entity);

/// LOCAL (never networked): the simulation says "someone earned this". A relay turns it
/// into the right wire message. Keeps pickups.rs free of any notion of clients or channels.
#[derive(Message, Clone, Copy, Debug)]
pub enum GrantOut {
    /// shared pool — every machine applies it
    Xp(f32),
    /// collector-only — addressed to whichever machine drives that PlayerId
    Loot(u8, crate::pickups::PickupKind),
}

/// Loot on the wire. Like hazards this is an EVENT lane, not a state lane: an idle
/// pickup's transform is a pure function of (dir, time, bob), and the fly-to-player phase
/// is derived locally, so a spawn and a despawn are all a client needs to draw the whole
/// life of a gem. Reliable (Unordered): a lost despawn leaves a ghost gem forever.
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub enum PickupEvent {
    Spawn { id: u16, kind: u8, value: u32, dir: [f32; 3], bob: f32 },
    Despawn { id: u16 },
    // appended (P05): never reorder
    /// Tome of the Horizon called this gem home to player `owner` from over the horizon —
    /// the one fly-home a client cannot derive (it is decided by the owner's tome and the
    /// gem's age on the host), so it is announced; the flight itself is drawn locally.
    Horizon { id: u16, owner: u8 },
    /// …and the host withdrew that call (its caller went down or left before the gem
    /// arrived): it lies at `dir`, anybody's again.
    HorizonSettle { id: u16, dir: [f32; 3] },
}

#[derive(Message, Serialize, Deserialize, Clone, Debug)]
pub struct PickupEventMsg {
    pub events: Vec<PickupEvent>,
}

/// XP is a SHARED pool (the project's own rule, GDD: shared pool, individual level curve),
/// so a grant goes to every client. Each machine applies it to its OWN PlayerState, which
/// is what keeps level-ups local: a player still picks their own cards on their own screen.
#[derive(Message, Serialize, Deserialize, Clone, Copy, Debug)]
pub struct XpGrantMsg(pub f32);

/// Gold, food and powerups belong to whoever picked them up, so this one is addressed.
#[derive(Message, Serialize, Deserialize, Clone, Copy, Debug)]
pub struct LootGrantMsg {
    pub gold: u64,
    pub heal: f32,
    /// 0 = none, 1 = Damage2x, 2 = Magnet, 3 = Speed
    pub powerup: u8,
}

/// Transient attack visuals: shots, telegraph rings, mortar arcs.
///
/// An EVENT lane, not a state lane. Every one of these is fully determined by its spawn
/// conditions plus time, and a client already has the identical `CurrentPlanet` (same seed
/// via RunSnapMsg) and the same `sphere::advance` math — so one event lets it integrate the
/// whole flight locally instead of streaming positions every frame. A boss slam ring costs
/// one packet rather than 1.4 seconds of updates.
///
/// Reliable (Unordered) on purpose: a telegraph is the tell for an attack that kills you,
/// so it must never be the packet that gets dropped.
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub enum HazardEvent {
    Projectile {
        dir: [f32; 3],
        heading: [f32; 3],
        speed: f32,
        life: f32,
        /// 0 = spitter/UFO needle, 1 = beamer railbolt (different material and scale)
        style: u8,
    },
    Telegraph {
        dir: [f32; 3],
        radius: f32,
        max: f32,
        ring: bool,
        /// Somebody gets hurt where it comes down: a joiner feels that through his boots.
        bites: bool,
    },
    Mortar {
        from: [f32; 3],
        to: [f32; 3],
        dur: f32,
    },
    // ---- appended: variant order is the wire code, never reorder ----
    /// A Beamer started painting its aim line. The line TRACKS its target until the last
    /// quarter second, so rather than streaming the line every frame we send who it is
    /// locked on: the client knows where every astronaut is and derives the same sweep.
    AimLine {
        /// the beamer's crowd-stream NetId
        enemy: u16,
        /// the PlayerId it latched onto
        target: u8,
        /// charge left, seconds
        charge: f32,
    },
    /// The host's aim line is gone: it fired, the beamer lost its target in the dust storm,
    /// or the beamer died. A client also retires a line itself when the charge runs out, so
    /// an End that arrives late (this lane is unordered) never leaves one hanging.
    AimLineEnd { enemy: u16 },
    // ---- appended (P03): item one-shots, see `items::ItemFx` ----
    /// An Orbital Yo-Yo throw around astronaut `owner` (PlayerId).
    ItemOrbit { owner: u8, chunks: u8, radius: f32, dur: f32 },
    /// A Little Black Hole opened.
    Singularity { dir: [f32; 3], radius: f32, dur: f32 },
    /// `owner`'s Comet Tail ignited.
    TrailIgnite { owner: u8 },
    /// `owner` survived a lethal hit (`items::DeathSave::code`) and now stands at `dir`.
    DeathSave { owner: u8, kind: u8, dir: [f32; 3] },
    // ---- appended (P04) ----
    /// A Burrower went under: its crack decal spreads over `dir` for `dur` seconds, then it
    /// erupts (the eruption's own pop arrives as a Telegraph). §13's cracking-decal tell.
    Crack { dir: [f32; 3], dur: f32 },
    // ---- appended (P06): movement techs, see `techs::TechFx` ----
    /// `owner` landed a Slam at `dir`; `power` is the banked speed in the slammer's own run
    /// speeds (`techs::slam_power`; the ring's size and the burst follow from it on every
    /// machine, `techs::slam_reach`).
    Slam { owner: u8, dir: [f32; 3], power: f32 },
    /// `owner` blinked from `from` to its antipode `to`, turned about `axis` (the joiner
    /// turns its own predicted momentum the same way). `insured`: Boomerang Insurance paid.
    Blink { owner: u8, from: [f32; 3], to: [f32; 3], axis: [f32; 3], insured: bool },
    // ---- appended (P07): world gimmicks, see `gimmicks` ----
    /// A Dark Moon spore cap was primed: plant `plant` of the stage's `WorldFlora` (seeded,
    /// so indexed alike on every machine) runs its fuse → burst → cloud → regrowth. The fuse's
    /// danger disc arrives as its own Telegraph.
    Spore { plant: u16 },
    // ---- appended (P12): weapon one-shots, see `arsenal::WeaponFx` ----
    /// `owner` evolved a weapon into `weapon` (`WeaponKind::code`): every machine plays the
    /// §12 fanfare on them.
    Evolve { owner: u8, weapon: u8 },
    /// THE ANGELUS raised a friendly wisp for `owner` at `dir` (`power`: its hit, host-only).
    Wisp { owner: u8, dir: [f32; 3], power: f32 },
    // ---- appended (P08): the §9 new enemies, see `bestiary` ----
    /// A telegraph that belongs to one crowd enemy (`enemy`, its NetId): a Trencher's
    /// uppercut spot, a Sunskimmer's landing. The client ties its copy to that proxy, so it
    /// vanishes the moment the enemy dies rather than promising a hit that never comes.
    OwnedTelegraph { enemy: u16, dir: [f32; 3], radius: f32, max: f32, ring: bool, bites: bool },
    /// A Longshot Beamer Prime's railbolt: a shot along a line of fire over the curve
    /// (`bestiary::CurveShot`) — its radius eases from `r0` to `r1` over `span` metres.
    CurveBolt { dir: [f32; 3], heading: [f32; 3], speed: f32, life: f32, r0: f32, r1: f32, span: f32 },
    /// A Trencher erupted at `dir`; bit `i` of `launched` = PlayerId `i` was thrown up (that
    /// joiner's own predicted body goes up with its host copy).
    Uppercut { dir: [f32; 3], launched: u8 },
    /// A Beacon Tick tagged astronaut `owner` for `secs`: the beacon over them.
    Tracked { owner: u8, secs: f32 },
    /// The disguised chest at `dir` was a Mimic: the joiner drops its copy of the chest (the
    /// monster itself streams as a crowd enemy).
    MimicSprung { dir: [f32; 3] },
    // ---- appended (P18): co-op one-shots, see `coop::CoopFx` ----
    /// `rescuer` hauled `downed` off its Tumbling Beacon at `dir`.
    Revived { rescuer: u8, downed: u8, dir: [f32; 3] },
    /// Friendly physics moved astronaut `target` by `vel` (m/s along the ground) and `pop`
    /// (m/s up) — the joiner it names applies it to its own predicted body.
    Shove { target: u8, vel: [f32; 3], pop: f32 },
    /// STATIC CASCADE between `a` and `b`, round the great circle about `axis`.
    Cascade { a: u8, b: u8, axis: [f32; 3] },
    /// A named duo (`CoopFeat::code`) landed at `dir`; `first` for its pair this run.
    Duo { feat: u8, a: u8, b: u8, dir: [f32; 3], first: bool },
    /// Drop-in `owner` landed from orbit at `dir`, at `level`.
    DropIn { owner: u8, level: u8, dir: [f32; 3] },
    // ---- appended (P10): Glitched elite one-shots, see `affixes::AffixFx` ----
    /// A Leaden elite fell at `dir`: the client opens its copy of the gravity well (it drags
    /// the joiner's own predicted body; the host's copy crushes).
    AffixWell { dir: [f32; 3], secs: f32 },
    /// A Contagious elite budded at `dir` (the bud itself streams as a crowd enemy).
    AffixSplit { dir: [f32; 3] },
    /// A Warden's shield broke at `dir`.
    AffixShieldBreak { dir: [f32; 3] },
    /// A Meteoric elite landed at `dir` (its ring streamed as an OwnedTelegraph).
    AffixSlam { dir: [f32; 3] },
    /// A Cursed-Touched elite died at `dir`; astronaut `owner` rolls its Legendary on its
    /// own machine (the mini-Static streams as crowd enemies).
    AffixCursed { dir: [f32; 3], owner: u8 },
    // ---- appended (P11): the seven new neighbours, see `neighbours::wire` ----
    /// One of `neighbours::NeighbourFx`, by its code.
    Neighbour { code: u8, a: [f32; 3], b: [f32; 3], n: u8, x: f32 },
    // ---- appended (P09): the part of an event that hangs on where somebody is, `events::EventFx` ----
    /// A star has been sent down on `dir`, to be there in `secs` (its ring is a Telegraph).
    Star { dir: [f32; 3], secs: f32, big: bool },
    /// Dust devil `who` threw astronaut `owner` into the air at `dir`: the joiner it names throws
    /// his own predicted body, if he has not already.
    Tossed { owner: u8, who: u8, dir: [f32; 3] },
}

#[derive(Message, Serialize, Deserialize, Clone, Debug)]
pub struct HazardEventMsg {
    pub events: Vec<HazardEvent>,
}

/// One chunk of a crowd snapshot. The records are HAND-PACKED into `data` rather than
/// serialized as a Vec of structs: postcard would varint-encode every field, making record
/// size data-dependent, and we need it exact to keep each chunk under renet's 1200-byte
/// slice limit (a fragmented chunk becomes all-or-nothing on an unreliable channel).
///
/// Layout of `data`: n_spawn descriptors (8 bytes; 9 for an elite, whose last byte is its
/// Glitched affix bits — P10), then n_update × 6-byte updates, then n_despawn × 2-byte
/// despawns.
#[derive(Message, Serialize, Deserialize, Clone, Debug)]
pub struct EnemySnapMsg {
    pub seq: u16,
    pub chunk: u8,
    pub chunks: u8,
    /// The EXACT anchor the host quantized against — the receiving client's own astronaut
    /// direction. Sent rather than assumed: the client's predicted position differs
    /// slightly, and decoding against a different frame would skew the whole horde.
    pub anchor: [f32; 3],
    pub n_spawn: u16,
    pub n_update: u16,
    pub n_despawn: u16,
    pub data: Vec<u8>,
}

/// One chunk of the ENEMY-STATE lane (P08): what a client cannot derive from a crowd
/// enemy's position — a Trencher under the crust, a Sunskimmer's dive height, an Aegis
/// Drone's shield facing, a Beamer Prime's leading aim. Sent at NET_ENEMY_STATE_HZ for the
/// new-kind enemies each client has resident (their proxies exist), unreliable: every
/// record is the whole state, so a lost one is simply superseded.
///
/// Layout of `data`: `n` records of STATE_RECORD_BYTES, then `n_affix` records of
/// AFFIX_RECORD_BYTES (P10: a Glitched elite's Warden shield and Meteoric altitude), both
/// hand-packed like `EnemySnapMsg` (see `netenemy::encode_state` / `encode_affix_state`).
#[derive(Message, Serialize, Deserialize, Clone, Debug)]
pub struct EnemyStateMsg {
    pub n: u16,
    pub n_affix: u16,
    pub data: Vec<u8>,
}

/// Client-side: which PlayerId the host says we are. `None` until the handshake lands.
#[derive(Resource, Default, Debug)]
pub struct MyPlayerId(pub Option<u8>);

/// Session lifecycle — the bits that outlive a single frame while a session winds down.
#[derive(Resource, Default)]
pub struct SessionState {
    /// HOST: the session is winding down — SessionEndMsg went out, the transport goes next.
    pub closing: Option<SessionClose>,
    /// CLIENT: why the session ended, when someone told us (the host's SessionEndMsg,
    /// replicon's ProtocolMismatch, or our own LEAVE). Shown on the menu once we are out.
    pub end_note: Option<String>,
    /// HOST: counts the runs this machine has entered; stamped on every RunSnapMsg and on
    /// the RunOverMsg that closes one, so joiners can tell this run from the last.
    pub run_gen: u32,
    /// HOST: the last of them the squad has been told is over.
    closed: u32,
    /// CLIENT: how long the host has said nothing while we listened (`hushed`).
    pub silence: f32,
}

impl SessionState {
    /// HOST: this run is over. Said once, by whoever knows it first.
    fn close_run(&mut self, reason: u8, out: &mut MessageWriter<ToClients<RunOverMsg>>) {
        if self.closed == self.run_gen {
            return;
        }
        self.closed = self.run_gen;
        out.write(ToClients { targets: SendTargets::CLIENTS_ONLY, message: RunOverMsg { run_gen: self.run_gen, reason } });
        info!("NET run {} over (reason {reason}); the session stays open", self.run_gen);
        crate::playlog::line(format!("NET run {} over (reason {reason}); the session stays open", self.run_gen));
    }
}

/// HOST: how long until the transport is torn down. The delay is the point: disconnect
/// packets are sent instantly and would overtake the reliable goodbye, leaving joiners with
/// "the host ended the session" instead of why. Frames as well as seconds, because one slow
/// frame (a software-rendered menu rebuild, say) can itself be longer than the whole delay.
#[derive(Clone, Copy, Debug)]
pub struct SessionClose {
    pub secs: f32,
    pub frames: u8,
}

impl SessionClose {
    fn start() -> Self {
        Self { secs: crate::config::NET_SESSION_CLOSE_SECS, frames: 3 }
    }
}

/// CLIENT: the address we dialled, so a failed join can say WHERE it failed.
#[derive(Resource, Clone, Copy)]
pub struct JoinTarget(pub SocketAddr);

/// HOST: the port we listen on, so the lobby line between runs can repeat where to join.
#[derive(Resource, Clone, Copy)]
pub struct HostPort(pub u16);

/// Client -> host input intent. The host is authoritative: it applies these to the
/// matching astronaut and simulates the result.
#[derive(Message, Serialize, Deserialize, Clone, Copy, Debug)]
pub struct PlayerInputMsg {
    /// Desired move direction in world space (tangent to the sphere), as long as he pushes the
    /// stick: 1 is a run (`player::InputIntent`).
    pub wish: Vec3,
    /// Camera forward, so the host can resolve aim/facing the same way the client sees it.
    pub forward: Vec3,
    /// The edge presses (jump, slide, blink), as running counts — see `EdgePresses` for why not
    /// one-packet bools. (E is not one of them: what it is pressed on is another matter, and has
    /// a message of its own, `guests::UseMsg`.)
    pub presses: EdgePresses,
    /// Jump is HELD (not just pressed) — Anti-Grav Boots hover while it is.
    pub jump_held: bool,
    /// Slide is HELD — the Slam commits on a hold in the air.
    pub slide_held: bool,
    /// The flashlight is on (a state, re-sent every packet, so a dropped one can't strand it).
    pub light: bool,
    /// Which seat at the camp he has taken (`InputIntent::seat`), a state as well.
    pub seat: u8,
}

/// A joiner's edge presses as wrapping per-edge counts, bumped once per press and re-sent in
/// EVERY input packet. The channel is unreliable: as one-packet bools, a single dropped
/// packet lost the press outright — a jump, the Slam-arming slide (the client then dove
/// alone while the host's copy flew on), a 14 s Antipode Blink. A count survives any loss
/// short of every packet until the next press, and the host fires an edge when the count
/// moves FORWARD (a late, reordered packet carries an older count and fires nothing).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EdgePresses {
    pub jump: u8,
    pub slide: u8,
    pub blink: u8,
}

impl EdgePresses {
    /// CLIENT: count this frame's presses.
    fn count(&mut self, i: &InputIntent) {
        for (n, pressed) in [(&mut self.jump, i.jump), (&mut self.slide, i.slide), (&mut self.blink, i.blink)] {
            if pressed {
                *n = n.wrapping_add(1);
            }
        }
    }

    /// HOST: which edges `now` pressed since `seen` (jump, slide, blink), moving `seen` up to
    /// it. A count up to half the ring ahead is new; one behind is stale.
    fn take_new(seen: &mut Self, now: Self) -> [bool; 3] {
        let mut fresh = [false; 3];
        for (k, (was, is)) in [(&mut seen.jump, now.jump), (&mut seen.slide, now.slide), (&mut seen.blink, now.blink)].into_iter().enumerate() {
            if (1..128).contains(&is.wrapping_sub(*was)) {
                *was = is;
                fresh[k] = true;
            }
        }
        fresh
    }
}

/// Headless self-check of the edge-press wire rules: a press whose packet is lost still
/// fires on the next packet that arrives, a late reordered packet fires nothing, the count
/// wraps, and a packet that repeats the last count (every frame between presses) is silent.
pub fn edge_presses_self_check() -> Result<(), String> {
    let press = |blink: bool, jump: bool| InputIntent { blink, jump, ..Default::default() };
    let mut client = EdgePresses::default();
    let mut host = client;
    // frame 1: blink pressed — its packet is lost; frame 2: nothing pressed, delivered
    client.count(&press(true, false));
    let lost = client;
    client.count(&press(false, false));
    if EdgePresses::take_new(&mut host, client) != [false, false, true] {
        return Err("a blink whose packet was lost never fired".into());
    }
    if EdgePresses::take_new(&mut host, client) != [false; 3] {
        return Err("a repeated count fired a second blink".into());
    }
    // a jump, then the lost packet from before it arrives late
    client.count(&press(false, true));
    if EdgePresses::take_new(&mut host, client) != [true, false, false] || EdgePresses::take_new(&mut host, lost) != [false; 3] {
        return Err("a jump did not fire, or a late old packet fired again".into());
    }
    // the count wraps past 255
    for _ in 0..300 {
        client.count(&press(false, true));
        if EdgePresses::take_new(&mut host, client) != [true, false, false] {
            return Err(format!("the jump count stopped firing at {}", client.jump));
        }
    }
    Ok(())
}

/// Host-side: which `PlayerId` we handed to each connected client entity.
/// Slots are reused when someone leaves, so a 4-player lobby never runs out of ids.
#[derive(Resource, Default)]
pub struct PeerSlots {
    map: HashMap<Entity, u8>,
    /// The hero each seated peer plays: named in its connect token (`join_user_data`), kept
    /// current by its PlayerBuildMsg. Kept per SLOT so an astronaut re-embodied after a
    /// stage change, or in the squad's next run, comes back as the same hero.
    heroes: HashMap<u8, crate::content::characters::AstronautKind>,
    /// ...and what he has on, which comes the same two ways.
    worn: HashMap<u8, Worn>,
    /// The world last known to stand on each peer's machine (`PlayerBuildMsg::world`).
    worlds: HashMap<u8, (u32, u8)>,
}

impl PeerSlots {
    /// Lowest free id in 1..MAX_PLAYERS (0 is always the host's own astronaut).
    fn claim(&mut self, client: Entity) -> Option<u8> {
        let taken: Vec<u8> = self.map.values().copied().collect();
        let id = (1..MAX_PLAYERS as u8).find(|i| !taken.contains(i))?;
        self.map.insert(client, id);
        Some(id)
    }
    fn release(&mut self, client: Entity) -> Option<u8> {
        let id = self.map.remove(&client)?;
        self.heroes.remove(&id);
        self.worn.remove(&id);
        self.worlds.remove(&id);
        Some(id)
    }
    /// The hero to embody this slot as. The fallback (the host's own pick) only covers a
    /// token that named no hero; the peer's first build heartbeat would then re-suit it
    /// through `milo::refit`.
    fn hero_for(&self, id: u8, fallback: crate::content::characters::AstronautKind) -> crate::content::characters::AstronautKind {
        self.heroes.get(&id).copied().unwrap_or(fallback)
    }
    /// The sheet to embody this slot with. Nothing of the host's gets into it: not the tomes on his
    /// shelf, and not the hat on his head.
    fn sheet_for(&self, id: u8, fallback: crate::content::characters::AstronautKind, save: &crate::save::MetaSave) -> crate::run::PlayerState {
        let worn = self.worn.get(&id).copied().unwrap_or_default();
        crate::run::PlayerState { worn, ..crate::run::PlayerState::new(self.hero_for(id, fallback), save) }
    }
    /// Reverse lookup: which connected client owns this PlayerId. Needed to address
    /// collector-only loot at the right machine.
    pub fn client_for(&self, id: u8) -> Option<Entity> {
        self.map.iter().find(|(_, v)| **v == id).map(|(k, _)| *k)
    }
    pub fn player_id(&self, client: Entity) -> Option<u8> {
        self.map.get(&client).copied()
    }
}

/// Dev harness. `--botinput` makes this instance walk without a human at the keyboard,
/// so two launched instances can prove input routing end-to-end. `--netlog` prints each
/// astronaut's surface position once a second on the host.
#[derive(Resource, Default)]
pub struct NetDebug {
    pub bot: bool,
    pub log: bool,
}

pub struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NetRole>()
            .add_plugins((RepliconPlugins, RepliconRenetPlugins))
            // what crosses the wire
            .replicate::<PlayerId>()
            .replicate::<NetTransform>()
            .replicate::<PlayerVitals>()
            .replicate::<NetHero>()
            .replicate::<NetWorn>()
            .replicate::<NetComet>()
            .replicate::<NetItemVis>()
            .replicate::<crate::echo::NetWeaponVis>()
            .replicate::<crate::echo::NetVolleys>()
            // client -> host intent
            .add_client_message::<PlayerInputMsg>(Channel::Unreliable)
            .add_client_message::<PlayerBuildMsg>(Channel::Ordered)
            .add_client_message::<UseMsg>(Channel::Ordered)
            .add_systems(Update, send_player_build.run_if(is_client))
            .add_message::<Arrived>()
            .add_systems(Update, apply_player_build.run_if(is_hosting))
            .add_systems(Update, (adopt_my_vitals, adopt_my_item_vis).run_if(is_client))
            .add_systems(
                Update,
                reconcile_own_astronaut
                    .before(crate::player::player_physics)
                    .run_if(in_state(crate::AppState::InRun))
                    .run_if(is_client),
            )
            .add_server_message::<AssignPlayerId>(Channel::Ordered)
            // Independent: it can be the last thing a joiner hears, possibly before it was
            // ever authorized (a version-mismatched or mid-handshake client).
            .add_server_message::<SessionEndMsg>(Channel::Ordered)
            .make_message_independent::<SessionEndMsg>()
            // Independent like the snapshots it retires: it must not wait on a ServerTick.
            .add_server_message::<RunOverMsg>(Channel::Ordered)
            .make_message_independent::<RunOverMsg>()
            // (`tell` whoever plays: what somebody was owed who has hung up is not for the next one)
            .add_server_message::<crate::met::MetMsg>(Channel::Ordered)
            .make_message_independent::<crate::met::MetMsg>()
            .add_systems(Update, (crate::met::tell, crate::met::hear.run_if(is_client)))
            .add_server_message::<DealMsg>(Channel::Ordered)
            .make_message_independent::<DealMsg>()
            .add_server_message::<guests::WordMsg>(Channel::Ordered)
            .make_message_independent::<guests::WordMsg>()
            // a guest's hands: up to the host and back down, and the world they are laid on
            .add_systems(
                Update,
                (
                    guests::send_uses.after(interact::interact_system).after(crate::ui::panels::chest_panel).run_if(is_client),
                    guests::settle_up.run_if(is_client),
                    guests::hear_uses.before(interact::resolve_uses).run_if(is_hosting),
                    guests::send_deals.after(interact::resolve_uses).after(interact::charge_shrines).run_if(is_hosting),
                    guests::send_word.after(crate::combat::apply_hits).run_if(is_hosting),
                )
                    .run_if(in_state(crate::AppState::InRun)),
            )
            .add_systems(PreUpdate, (guests::hear_deals, guests::hear_word).after(ClientSystems::Receive).run_if(is_client))
            // Registration order is renet's priority order: from here down it is told all over
            // again soon enough, and the crowd comes last, for it is what should starve first
            // when the line is tight.
            .add_server_message::<RunSnapMsg>(Channel::Unordered)
            .make_message_independent::<RunSnapMsg>()
            .init_resource::<RunSync>()
            .add_message::<GrantOut>()
            .add_systems(Update, relay_grants.run_if(is_hosting))
            .add_systems(
                PreUpdate,
                (apply_xp_grant, apply_loot_grant)
                    .after(ClientSystems::Receive)
                    .run_if(is_client),
            )
            .add_server_message::<PickupEventMsg>(Channel::Unordered)
            .make_message_independent::<PickupEventMsg>()
            .add_server_message::<XpGrantMsg>(Channel::Unordered)
            .make_message_independent::<XpGrantMsg>()
            .add_server_message::<LootGrantMsg>(Channel::Unordered)
            .make_message_independent::<LootGrantMsg>()
            .add_server_message::<HazardEventMsg>(Channel::Unordered)
            .make_message_independent::<HazardEventMsg>()
            .add_server_message::<BossSnapMsg>(Channel::Unreliable)
            .make_message_independent::<BossSnapMsg>()
            .add_server_message::<EnemySnapMsg>(Channel::Unreliable)
            // Without this the stream is gated on ServerTick and silently dropped for any
            // client that isn't AuthorizedClient yet.
            .make_message_independent::<EnemySnapMsg>()
            // the new kinds' look (P08) — after the crowd itself in priority
            .add_server_message::<EnemyStateMsg>(Channel::Unreliable)
            .make_message_independent::<EnemyStateMsg>()
            .init_resource::<MyPlayerId>()
            // (what he has on goes along, so his save has to be open)
            .add_systems(Startup, apply_cli_net.after(crate::boot))
            .init_resource::<PeerSlots>()
            .add_systems(
                Update,
                push_run_snapshot
                    // Only a LIVE run is authoritative. A host still picking its hero sends
                    // the boot placeholder's seed, which a waiting joiner would adopt and
                    // build a world from — then never rebuild, because the real run starts
                    // on the same stage number.
                    .run_if(in_state(crate::AppState::InRun))
                    .run_if(is_hosting),
            )
            .add_systems(
                Update,
                announce_the_end
                    .after(crate::director::downed_watch)
                    .run_if(in_state(crate::AppState::InRun))
                    .run_if(is_hosting),
            )
            .add_systems(
                PreUpdate,
                (receive_run_over, apply_run_snapshot)
                    .chain()
                    .after(ClientSystems::Receive)
                    .run_if(is_client),
            )
            .add_systems(OnEnter(crate::AppState::InRun), count_run.run_if(is_hosting))
            .add_systems(OnExit(crate::AppState::InRun), forget_built_world)
            .add_systems(
                Update,
                announce_player_ids
                    .run_if(is_hosting)
                    .run_if(on_timer(Duration::from_millis(500))),
            )
            .add_systems(
                PreUpdate,
                receive_player_id
                    .after(ClientSystems::Receive)
                    .run_if(is_client),
            )
            .add_systems(Update, report_connection)
            // CLIENT: our keyboard intent goes up the wire every frame.
            .init_resource::<NetDebug>()
            .add_systems(
                Update,
                bot_input
                    .after(crate::player::gather_local_input)
                    .before(crate::player::player_input)
                    .run_if(|d: Res<NetDebug>| d.bot),
            )
            .add_systems(Update, log_astronauts.run_if(|d: Res<NetDebug>| d.log))
            .add_systems(
                Update,
                crate::items::log_item_fx
                    .run_if(in_state(crate::AppState::InRun))
                    .run_if(|d: Res<NetDebug>| d.log),
            )
            .add_systems(
                Update,
                crate::tomes::log_tomes
                    .run_if(in_state(crate::AppState::InRun))
                    .run_if(|d: Res<NetDebug>| d.log),
            )
            .add_systems(
                Update,
                crate::techs::log_tech_fx
                    .run_if(in_state(crate::AppState::InRun))
                    .run_if(|d: Res<NetDebug>| d.log),
            )
            .add_systems(
                Update,
                (crate::arsenal::log_weapon_fx, crate::daynight::log_sky)
                    .run_if(in_state(crate::AppState::InRun))
                    .run_if(|d: Res<NetDebug>| d.log),
            )
            .add_systems(
                Update,
                crate::netenemy::log_stream_stats.run_if(|d: Res<NetDebug>| d.log),
            )
            .add_systems(
                Update,
                (crate::coop::log_coop, crate::affixes::log_affixes)
                    .run_if(in_state(crate::AppState::InRun))
                    .run_if(|d: Res<NetDebug>| d.log),
            )
            .add_systems(
                Update,
                send_local_input
                    // Must be the LAST touch of InputIntent before movement — anything
                    // that writes intent after this point would move us locally but
                    // never reach the host, which desyncs silently.
                    .after(crate::player::gather_local_input)
                    .after(bot_input)
                    .before(crate::player::player_input)
                    .run_if(is_client),
            )
            // HOST: seat/unseat joining players, then apply their intent to their astronaut.
            // Ordered before movement so intent lands the same frame it arrives.
            .add_systems(
                Update,
                (
                    // Seating needs a planet to stand on; unseating must still run from the
                    // results screen so a slot frees up however the peer left.
                    seat_joining_players.run_if(in_state(crate::AppState::InRun)),
                    unseat_leaving_players,
                    apply_remote_input,
                )
                    .chain()
                    .before(crate::player::player_input)
                    .run_if(is_hosting),
            )
            .add_systems(
                Update,
                (push_net_transform, push_player_vitals, push_net_hero).run_if(is_simulating),
            )
            // ---- session lifecycle: leaving, the host ending it, the host vanishing ----
            .init_resource::<SessionState>()
            .init_resource::<Kept>()
            .add_message::<LeaveSession>()
            .add_observer(on_protocol_mismatch)
            .add_systems(
                PreUpdate,
                receive_session_end.after(ClientSystems::Receive).run_if(is_client),
            )
            // Once the frame is over. A joiner's machine that found itself alone halfway through one
            // simulated the rest of it, on the host's streamed horde: whatever his guns touched
            // in that frame was dead, the boss too, and he was paid for it.
            .add_systems(
                Last,
                (
                    handle_leave_session,
                    finish_session_close.run_if(is_hosting),
                    watch_client_connection.run_if(is_client),
                    // Runs on the frame the role flips back to Solo, from any path.
                    reset_after_session.run_if(
                        resource_changed::<NetRole>.and(|r: Res<NetRole>| *r == NetRole::Solo),
                    ),
                )
                    .chain(),
            )
            .add_systems(
                OnEnter(crate::AppState::Results),
                // (first of all: the squad waits for it, and what follows writes a save)
                announce_run_over
                    .before(crate::director::bank_results)
                    .run_if(is_hosting),
            );
    }
}

pub fn is_simulating(role: Res<NetRole>) -> bool {
    role.simulates()
}
/// Host or client: a squad shares this world (`crate::world_live`).
pub fn is_networked(role: Res<NetRole>) -> bool {
    role.is_networked()
}
pub fn is_client(role: Res<NetRole>) -> bool {
    matches!(*role, NetRole::Client)
}
fn is_hosting(role: Res<NetRole>) -> bool {
    matches!(*role, NetRole::Host)
}

/// HOST. Keep telling each authorized client which player it is. Deliberately repeated
/// rather than sent once on connect: replicon buffers server messages until the client is
/// authorized and only flushes on a ServerTick change, so a one-shot send from the seating
/// code can vanish on the first frames without any visible error.
///
/// `SendTargets::Single`, never `All` — `All` also writes the message into the HOST's own
/// message queue (for listen-server support), which would make the host think it had been
/// assigned a client's id.
fn announce_player_ids(
    slots: Res<PeerSlots>,
    clients: Query<Entity, (With<ConnectedClient>, With<AuthorizedClient>)>,
    mut out: MessageWriter<ToClients<AssignPlayerId>>,
) {
    for client in &clients {
        if let Some(id) = slots.player_id(client) {
            out.write(ToClients {
                targets: SendTargets::Single(ClientId::Client(client)),
                message: AssignPlayerId(id),
            });
        }
    }
}

/// Real seconds between two snapshots. But a thing used up is news, and so is whatever moves a
/// price: that goes almost at once.
const TELL_EVERY: f32 = 0.25;
const TELL_SOON: f32 = 0.05;

/// HOST -> clients: the authoritative run. `CLIENTS_ONLY`, never `All` — `All` also writes
/// the message into the host's own queue for listen-server support, and the host would
/// then apply its own snapshot back over its authoritative RunState.
fn push_run_snapshot(
    run: Res<crate::run::RunState>,
    (storm, stones): (Res<crate::events_world::DustStorm>, Res<crate::neighbours::gnome::Stones>),
    crawl: Res<crate::gimmicks::Crawl>,
    session: Res<SessionState>,
    (time, ledger, event, ready): (Res<Time<Real>>, Res<interact::Ledger>, Res<crate::events::Event>, Res<crate::camp::door::Ready>),
    mut out: MessageWriter<ToClients<RunSnapMsg>>,
    mut said: Local<(f32, (u32, u32, u32, u128, u8), u32)>,
) {
    // It is over, and everybody has been told. Whoever comes in now waits for the next one.
    if run.result.is_some() {
        return;
    }
    let left = (ledger.of == Some((run.run_seed, run.stage))).then_some(ledger.left);
    // (what is said at the door is news too)
    let door = [run.teleporter_open, run.rung.is_some(), run.hoard.is_some(), run.between.is_some(), run.between.is_some_and(|b| b.t < b.shot)];
    let door = door.iter().fold(0, |all, one| all << 1 | u32::from(*one));
    let news = (run.chest_opens | door << 24, run.greed_stacks, ledger.left.fresh, ledger.left.pots, event.news);
    let now = time.elapsed_secs();
    if now - said.0 < if said.1 == news { TELL_EVERY } else { TELL_SOON } {
        return;
    }
    *said = (now, news, said.2.wrapping_add(1));
    out.write(ToClients {
        targets: SendTargets::CLIENTS_ONLY,
        message: RunSnapMsg {
            run_gen: session.run_gen,
            seq: said.2,
            run_seed: run.run_seed,
            stage: run.stage as u8,
            from: run.from as u8,
            timer: run.timer,
            elapsed: run.elapsed,
            total_elapsed: run.total_elapsed,
            difficulty: run.difficulty,
            kills: run.kills,
            gold_collected: run.gold_collected,
            silver_run: run.silver_run,
            static_active: run.static_active,
            static_timer: run.static_timer,
            boss_spawned: run.boss_spawned,
            boss_dead: run.boss_dead,
            teleporter_open: run.teleporter_open,
            reward_chest: run.reward_chest.map(|d| d.to_array()),
            storm_active: storm.active,
            storm_dir: storm.dir.to_array(),
            storm_heading: storm.heading.to_array(),
            storm_radius: storm.radius,
            sun_shrink: run.sun_shrink,
            sun_phase: run.sun_phase,
            crawl: crawl.to_wire(),
            static_radio: run.static_radio,
            assist: run.assist,
            assisted: run.assisted,
            cascade_charge: run.cascade_charge,
            feats: run
                .feats
                .iter()
                .map(|f| FeatRec {
                    feat: f.feat.code(),
                    a: f.a.0,
                    a_hero: hero_code(f.a.1),
                    b: f.b.0,
                    b_hero: hero_code(f.b.1),
                    count: f.count.min(u16::MAX as u32) as u16,
                })
                .collect(),
            greed_stacks: run.greed_stacks,
            left,
            stones: stones.to_wire(),
            chest_opens: run.chest_opens,
            score: ScoreRec {
                daily: run.is_daily,
                boss_kills: run.boss_kills,
                static_secs: run.static_secs_total,
                static_peak: run.static_secs_peak,
                static_silver: run.static_silver_found,
                pots: run.pots_broken,
                chests: run.chests_opened,
                shrines: run.shrines_charged,
            },
            event: event.to_wire(),
            rung: run.rung.map(|r| (r.by, r.ago)),
            hoard: run.hoard.map(|h| (h.at.to_array(), h.cards)),
            between: run.between.map(|b| b.to_wire()),
            ready: ready.to_wire(),
        },
    });
}

/// CLIENT: adopt the host's run wholesale. These fields are the host's to own — the client
/// never simulates them, it only displays them.
fn apply_run_snapshot(
    mut msgs: MessageReader<RunSnapMsg>,
    mut run: ResMut<crate::run::RunState>,
    mut sync: ResMut<RunSync>,
    (mut storm, mut stones): (ResMut<crate::events_world::DustStorm>, ResMut<crate::neighbours::gnome::Stones>),
    mut crawl: ResMut<crate::gimmicks::Crawl>,
    (mut ledger, mut event, mut ready): (ResMut<interact::Ledger>, ResMut<crate::events::Event>, ResMut<crate::camp::door::Ready>),
    save: Res<crate::save::MetaSave>,
    state: Res<State<crate::AppState>>,
    mut me: Query<(Entity, &mut crate::run::PlayerState), With<LocalPlayer>>,
    // (our astronaut, the Greed stacks its stats were last derived with)
    mut greed_applied: Local<Option<(Entity, u32)>>,
) {
    for m in msgs.read() {
        // A straggler from a run that has already ended (or been superseded), or one that a
        // newer one has overtaken.
        if m.run_gen < sync.min_gen || m.seq <= sync.heard {
            continue;
        }
        // He is still looking at the end of the last one, and has not been paid for it. (They
        // say it all again in a quarter of a second.)
        if run.result.is_some() && *state.get() == crate::AppState::InRun {
            continue;
        }
        (sync.min_gen, sync.heard) = (m.run_gen, m.seq);
        let first = !sync.seeded;
        run.run_seed = m.run_seed;
        // The edge that triggers the client's rebuild: the host is on a world other than
        // the one standing here — its next stage, or a different run altogether. Only once
        // a world stands; before that `enter_run` builds the right one from these fields.
        let host_world = (m.run_seed, m.stage as usize);
        if sync.world_built && sync.built_for != Some(host_world) {
            sync.pending_stage = Some(m.stage as usize);
        }
        (run.stage, run.from) = (m.stage as usize, m.from as usize);
        run.timer = m.timer;
        run.elapsed = m.elapsed;
        run.total_elapsed = m.total_elapsed;
        run.difficulty = m.difficulty;
        run.kills = m.kills;
        run.gold_collected = m.gold_collected;
        run.silver_run = m.silver_run;
        run.static_active = m.static_active;
        run.static_timer = m.static_timer;
        run.boss_spawned = m.boss_spawned;
        run.boss_dead = m.boss_dead;
        run.teleporter_open = m.teleporter_open;
        run.reward_chest = m.reward_chest.map(Vec3::from_array);
        // The storm's shape only; the host alone decides when one forms or blows out, and
        // `dust_storm_visuals` dead-reckons the drift between these snapshots.
        storm.active = m.storm_active;
        storm.dir = Vec3::from(m.storm_dir);
        storm.heading = Vec3::from(m.storm_heading);
        storm.radius = m.storm_radius;
        event.adopt(host_world, m.event);
        ready.set_if_neq(crate::camp::door::Ready::told(m.ready));
        run.sun_shrink = m.sun_shrink;
        run.sun_phase = m.sun_phase;
        crawl.adopt(&m.crawl);
        run.static_radio = m.static_radio;
        run.assist = m.assist;
        run.assisted = m.assisted;
        run.cascade_charge = m.cascade_charge;
        run.feats = m
            .feats
            .iter()
            .filter_map(|f| {
                Some(crate::duos::SquadFeat {
                    feat: crate::content::duos::CoopFeat::from_code(f.feat)?,
                    a: (f.a, hero_from_code(f.a_hero)),
                    b: (f.b, hero_from_code(f.b_hero)),
                    count: f.count as u32,
                })
            })
            .collect();
        run.greed_stacks = m.greed_stacks;
        *ledger = m.left.map_or_else(default, |left| interact::Ledger { of: Some(host_world), left });
        run.chest_opens = m.chest_opens;
        run.is_daily = m.score.daily;
        run.boss_kills = m.score.boss_kills;
        run.static_secs_total = m.score.static_secs;
        run.static_secs_peak = m.score.static_peak;
        run.static_silver_found = m.score.static_silver;
        run.pots_broken = m.score.pots;
        run.chests_opened = m.score.chests;
        run.shrines_charged = m.score.shrines;
        stones.adopt(&m.stones, host_world);
        run.rung = m.rung.map(|(by, ago)| crate::door::Rung::told(run.rung, by, ago));
        run.hoard = m.hoard.map(|(at, cards)| crate::door::Hoard { at: Vec3::from_array(at), cards });
        run.between = m.between.map(|b| crate::passage::Between::told(run.between, b));
        sync.seeded = true;
        if first {
            info!("NET adopted host run: seed={} stage={}", m.run_seed, m.stage);
        }
    }
    // The squad's Greed Shrines (L23) raise every sheet's luck and difficulty: fold them into
    // ours whenever they change — or we are a fresh astronaut, whose sheet was derived without
    // them — so our stats match the host's picture and our next build heartbeat carries them.
    if let Ok((e, mut ps)) = me.single_mut() {
        if *greed_applied != Some((e, run.greed_stacks)) {
            ps.recompute_stats(&save, run.greed_stacks);
            *greed_applied = Some((e, run.greed_stacks));
        }
    }
}

/// Explicit hero wire codes (NetHero): this is a wire format, so it must not shift if the enum is
/// ever reordered. Never renumber, only append.
pub fn hero_code(k: crate::content::characters::AstronautKind) -> u8 {
    use crate::content::characters::AstronautKind::*;
    match k {
        Buzz => 0,
        Valentina => 1,
        B0nk => 2,
        Yuki => 3,
        ChimpO => 4,
        Doug => 5,
        Reticle => 6,
        Nova => 7,
        Ironclad => 8,
        Fortuna => 9,
        Aurora => 10,
        Gristle => 11,
    }
}
pub fn hero_from_code(c: u8) -> crate::content::characters::AstronautKind {
    use crate::content::characters::AstronautKind::*;
    match c {
        1 => Valentina,
        2 => B0nk,
        3 => Yuki,
        4 => ChimpO,
        5 => Doug,
        6 => Reticle,
        7 => Nova,
        8 => Ironclad,
        9 => Fortuna,
        10 => Aurora,
        11 => Gristle,
        _ => Buzz,
    }
}

/// Marks a connect token's user data as carrying a hero. A zeroed block (a token that says
/// nothing) must not read as hero code 0, Buzz.
const JOIN_DATA_HERO_TAG: u8 = b'H';

/// CLIENT: the netcode connect token's user data — which hero we are joining as, and what he has on.
///
/// The host seats a joiner with a body the moment it connects (its PlayerId, the crowd
/// stream's interest centre and its drop slot all hang off that body), and the token is
/// the only thing it holds about the joiner at that moment: client messages flow only
/// after the handshake. Riding the token is what lets the host seat a peer as THEIR hero
/// from the first frame, instead of as the host's hero until a build heartbeat corrects it.
fn join_user_data(hero: crate::content::characters::AstronautKind, worn: Worn) -> [u8; NETCODE_USER_DATA_BYTES] {
    let mut data = [0u8; NETCODE_USER_DATA_BYTES];
    data[0] = JOIN_DATA_HERO_TAG;
    data[1] = hero_code(hero);
    data[2..6].copy_from_slice(&worn.to_wire());
    data
}

/// HOST: the hero a connect token names, if it names one, and what he has on.
fn hero_from_user_data(data: &[u8; NETCODE_USER_DATA_BYTES]) -> Option<(crate::content::characters::AstronautKind, Worn)> {
    let [tag, hero, a, b, c, d, ..] = *data;
    (tag == JOIN_DATA_HERO_TAG).then(|| (hero_from_code(hero), Worn::from_wire([a, b, c, d])))
}

/// CLIENT: take our OWN hp from the host.
///
/// Once a client stops simulating, its local PlayerState.hp is frozen — nothing damages or
/// heals it locally — so the HUD would cheerfully report full health while the host had us
/// nearly dead. The host already replicates PlayerVitals for every astronaut; this reads the
/// one carrying OUR PlayerId (the server's copy of us, which remote.rs deliberately skips
/// when drawing teammates) and mirrors it into the local sheet the HUD reads.
pub fn adopt_my_vitals(
    mine: Res<MyPlayerId>,
    vitals: Query<(&crate::player::PlayerId, &PlayerVitals), Without<crate::player::Player>>,
    mut q: Query<(&mut crate::run::PlayerState, &Transform), With<crate::player::LocalPlayer>>,
    mut banners: MessageWriter<crate::messages::BannerMsg>,
    mut sfx: MessageWriter<crate::messages::SfxMsg>,
    mut numbers: MessageWriter<crate::messages::NumberMsg>,
    mut shake: ResMut<crate::fx::Shake>,
    mut met: Local<bool>,
) {
    // (what was counted before he had a body here is not news)
    let known = std::mem::take(&mut *met);
    let Some(my_id) = mine.0 else { return };
    let Ok((mut ps, at)) = q.single_mut() else { return };
    for (pid, v) in &vitals {
        if pid.0 == my_id {
            *met = true;
            ps.hp = v.hp;
            ps.shield = v.shield;
            ps.dead = v.down;
            if known && ps.blows != v.blows {
                shake.add(crate::config::SHAKE_PLAYER_HIT);
                sfx.write(crate::messages::SfxMsg(crate::messages::Sfx::Hurt));
            }
            if known && ps.dodges != v.dodges {
                numbers.write(crate::messages::NumberMsg { pos: at.translation, amount: 0.0, kind: crate::messages::NumKind::Dodge });
            }
            (ps.blows, ps.dodges, ps.got_by) = (v.blows, v.dodges, crate::met::Who::from_code(v.got_by));
            // §11: the Beacon's meters, and the timers our own prediction runs with
            ps.claimed = v.status & VITALS_CLAIMED != 0;
            ps.static_meter = v.static_meter as f32 / 255.0;
            ps.revive = v.revive as f32 / 255.0;
            ps.adrenaline = if v.status & VITALS_ADRENALINE != 0 { crate::config::ADRENALINE_SECS } else { 0.0 };
            ps.chill = if v.status & VITALS_CHILLED != 0 { crate::config::FRIENDLY_CHILL_SECS } else { 0.0 };
            ps.grace = v.grace as f32;
            crate::parts::adopt(&mut ps, v.status);
            // The host spent our "one more chance": say so here, where the player is.
            if v.revives as u32 > ps.revives {
                banners.write(crate::messages::BannerMsg("ONE MORE CHANCE!".into()));
                sfx.write(crate::messages::SfxMsg(crate::messages::Sfx::Shrine));
                info!("NET the host spent our one-more-chance (hp {:.0})", v.hp);
            }
            ps.revives = ps.revives.max(v.revives as u32);
            break;
        }
    }
}

/// CLIENT: take our own item looks and host-owned item state from the server's copy of us.
///
/// The host decides the ghost co-pilot's weapon and spends Dead Man's Tether; our local
/// sheet never simulates either. Mirroring them here keeps our cosmetic ghost volley on the
/// host's weapon, our HUD's tether line honest, and our own body's `NetItemVis` — which the
/// shared item visuals read for every drawn body — the host's.
fn adopt_my_item_vis(
    mine: Res<MyPlayerId>,
    server: Query<(&PlayerId, &NetItemVis), Without<crate::player::Player>>,
    mut q: Query<
        (&mut crate::run::PlayerState, &mut NetItemVis, &mut crate::items::ItemProcs),
        (With<LocalPlayer>, With<crate::player::Player>),
    >,
) {
    let Some(my_id) = mine.0 else { return };
    let Ok((mut ps, mut vis, mut procs)) = q.single_mut() else { return };
    let Some((_, host)) = server.iter().find(|(pid, _)| pid.0 == my_id) else { return };
    if *vis != *host {
        *vis = *host;
    }
    let ghost = host.ghost.checked_sub(1).and_then(crate::content::weapons::WeaponKind::from_code);
    if ps.ghost_weapon != ghost {
        ps.ghost_weapon = ghost;
    }
    // (once a run: what is spent stays spent, whatever the host's first word about him says)
    if host.flags & ITEMVIS_TETHER_SPENT != 0 && !ps.tether_used {
        ps.tether_used = true;
    }
    // Held just above zero while the host says jammed (weapon_fire ticks it down every
    // frame), and cleared the moment it stops saying so.
    if host.flags & ITEMVIS_JAMMED != 0 {
        procs.jam = procs.jam.max(0.2);
    } else {
        procs.jam = 0.0;
    }
    procs.widow_cd = host.widow_cd as f32;
}

/// CLIENT: pull our predicted astronaut toward the host's authoritative copy of it.
///
/// We move ourselves locally for crisp controls (GDD §11), but the HOST decides where we
/// really are — the horde chases that copy, the comet tail is counted around it, the dust
/// storm hides it. Unreconciled, the two drifted 3–10 m apart within a minute: every host
/// hitstop or open panel freezes our server-side body while we keep running here.
///
/// The copy always TRAILS us by speed × latency, so it is compared against the path we ran
/// over the last NET_RECONCILE_WINDOW_SECS, not our current spot: a copy sitting on that
/// path is just late, and is left alone. Only the offset from the nearest point of the
/// path is corrected — carried over to where we are now and closed exponentially — so a
/// real divergence eases home without dragging a joiner backwards through its own lag.
#[allow(clippy::too_many_arguments)]
fn reconcile_own_astronaut(
    time: Res<Time>,
    mine: Res<MyPlayerId>,
    planet: Option<Res<crate::planet::CurrentPlanet>>,
    server_copy: Query<(&PlayerId, &NetTransform), Without<crate::player::Player>>,
    mut q: Query<(&mut crate::player::Player, &mut crate::techs::MoveTech), With<LocalPlayer>>,
    mut path: Local<std::collections::VecDeque<(f32, Vec3)>>,
    // where the host's copy of us stood when it last moved, and when that was
    mut last_copy: Local<Option<(Vec3, f32)>>,
) {
    use crate::config::{
        NET_RECONCILE_DEADZONE, NET_RECONCILE_RATE, NET_RECONCILE_WINDOW_SECS, PLAYER_RUN_SPEED, REMOTE_SNAP_ARC,
        SPEED_HARD_CAP,
    };
    let dt = time.delta_secs();
    let (Some(my_id), Some(planet)) = (mine.0, planet) else { return };
    let Ok((mut p, mut tech)) = q.single_mut() else { return };
    if dt <= 0.0 {
        return;
    }
    let now = time.elapsed_secs();
    path.push_back((now, p.dir));
    while path.front().is_some_and(|(t, _)| now - *t > NET_RECONCILE_WINDOW_SECS) {
        path.pop_front();
    }
    let Some((_, host)) = server_copy.iter().find(|(pid, _)| pid.0 == my_id) else { return };
    // The host TELEPORTED its copy of us (an Antipode Blink, Boomerang Insurance, a Tether
    // rewind): nothing walks that far between two looks. Easing would drag us across the
    // planet — and a blink lands on the exact antipode, where there is no one great circle
    // to ease along. Snap, as teammates' rigs do past REMOTE_SNAP_ARC; the camera glides.
    // (The event that says why — `techs::TechFx::Blink`, the tether's death-save — follows
    // on the hazard lane and turns our momentum with us.)
    // A stalled link can deliver a long walk as one update, so the bar is the snap arc
    // PLUS the farthest a doubled-speed build could have run since the copy last moved.
    let jumped = match *last_copy {
        Some((d, _)) if d == host.dir => false,
        Some((d, t)) => {
            let reach = REMOTE_SNAP_ARC + PLAYER_RUN_SPEED * SPEED_HARD_CAP * 2.0 * (now - t);
            crate::sphere::arc_dist(d, host.dir, planet.radius) > reach
        }
        None => false,
    };
    if last_copy.is_none_or(|(d, _)| d != host.dir) {
        *last_copy = Some((host.dir, now));
    }
    if jumped {
        p.dir = host.dir;
        // off any rail our prediction rode, or the next ride_rail pulls us back onto it
        tech.cancel_moves();
        path.clear();
        return;
    }
    let Some(nearest) = path
        .iter()
        .map(|(_, d)| *d)
        .max_by(|a, b| a.dot(host.dir).total_cmp(&b.dot(host.dir)))
    else {
        return;
    };
    let err = crate::sphere::arc_dist(nearest, host.dir, planet.radius);
    if err <= NET_RECONCILE_DEADZONE {
        return;
    }
    // The offset from our path to the copy, re-applied where we stand now.
    let target = (Quat::from_rotation_arc(nearest, host.dir) * p.dir).normalize();
    let share = (err - NET_RECONCILE_DEADZONE) / err * (1.0 - (-NET_RECONCILE_RATE * dt).exp());
    p.dir = crate::sphere::step_toward(p.dir, target, p.dir.angle_between(target) * share);
}

/// CLIENT: push our build up, twice a second. Rate-limited rather than on-change because the
/// sheet is small and a heartbeat is what makes a dropped update self-heal; but the moment a
/// world stands here is news, and goes at once.
fn send_player_build(
    time: Res<Time<Real>>,
    sync: Res<RunSync>,
    q: Query<&crate::run::PlayerState, With<crate::player::LocalPlayer>>,
    mut out: MessageWriter<PlayerBuildMsg>,
    mut wait: Local<f32>,
    mut told: Local<Option<(u32, u8)>>,
) {
    *wait -= time.delta_secs();
    let Ok(ps) = q.single() else { return };
    let world = sync.world();
    if *wait > 0.0 && *told == world {
        return;
    }
    (*wait, *told) = (0.5, world);
    out.write(PlayerBuildMsg {
        world,
        tether_used: ps.tether_used,
        revives: ps.revives.min(u8::MAX as u32) as u8,
        lamp_used: ps.lamp_used,
        character: ps.character,
        worn: ps.worn.to_wire(),
        level: ps.level,
        stats: ps.stats.clone(),
        weapons: ps.weapons.iter().map(|w| (w.kind, w.level)).collect(),
        items: ps
            .items
            .iter()
            .flat_map(|s| s.grades.iter().map(move |g| (s.kind.code(), g.code())))
            .collect(),
    });
}

/// HOST: adopt a peer's build onto our authoritative copy.
///
/// Applies ONLY build fields. Never hp, shield, iframes, powerups or `dead`: those are
/// host-authoritative live state, and a 2 Hz full-sheet overwrite would undo damage the host
/// had just applied — the player would appear to heal every time a heartbeat landed.
fn apply_player_build(
    mut msgs: MessageReader<FromClient<PlayerBuildMsg>>,
    mut slots: ResMut<PeerSlots>,
    mut q: Query<(&crate::player::PlayerId, &mut crate::run::PlayerState)>,
    (session, run): (Res<SessionState>, Res<crate::run::RunState>),
    mut residency: ResMut<crate::netenemy::ClientResidency>,
    mut arrived: MessageWriter<Arrived>,
) {
    for FromClient { client_id, message } in msgs.read() {
        let Some(client) = client_id.entity() else { continue };
        let Some(pid) = slots.player_id(client) else { continue };
        // He has just set foot in the world we are in. Until now he had nowhere to put what he
        // was told about it.
        let here = (session.run_gen, run.stage as u8);
        if message.world == Some(here) && slots.worlds.insert(pid, here) != Some(here) {
            residency.forget(client);
            arrived.write(Arrived(client));
            info!("NET player {pid} stands on stage {}", run.stage);
        }
        // Remember the hero per slot: a stage change re-embodies peers, and they must come
        // back as themselves. The astronaut's rig follows `ps.character` via
        // `milo::refit`, and every client follows via the replicated NetHero.
        if slots.heroes.insert(pid, message.character).is_some_and(|had| had != message.character) {
            crate::playlog::line(format!("NET player {pid} comes in another suit: {}", message.character.def().name));
        }
        let worn = Worn::from_wire(message.worn);
        slots.worn.insert(pid, worn);
        for (id, mut ps) in &mut q {
            if id.0 != pid {
                continue;
            }
            (ps.character, ps.worn) = (message.character, worn);
            ps.level = message.level;
            // (of this run: a last word about the one before it is not to stick)
            if message.world.is_some_and(|(run_gen, _)| run_gen == session.run_gen) {
                ps.tether_used |= message.tether_used;
                ps.revives = ps.revives.max(message.revives as u32);
                ps.lamp_used |= message.lamp_used;
            }
            // A grown max_hp must ADD to current hp, not silently look like damage: the
            // client's own recompute_stats preserves hp as a FRACTION of max_hp, so a plain
            // assignment here would make a peer appear to have taken a hit every time they
            // picked a health upgrade. Host hp is authoritative, so carry the delta.
            let d = message.stats.max_hp - ps.stats.max_hp;
            ps.stats = message.stats.clone();
            if d > 0.0 {
                ps.hp += d;
            }
            ps.hp = ps.hp.min(ps.stats.max_hp);
            // The one per-run allowance a peer's tomes set that the host's copy reads back
            // (Tome of Ascension, through `evo_cap`), so both copies agree on it.
            ps.evo_slots_bonus = message.stats.evo_slots.max(0) as u32;
            // Items too: the host simulates what they DO (procs, death-saves) for this peer.
            // Their STAT effect is already in `stats`, and recompute_stats stays CLIENT-ONLY
            // for a peer sheet (it would fold in the HOST's meta tomes and save, producing
            // numbers the peer never had).
            ps.items.clear();
            for (code, grade) in &message.items {
                if let Some(kind) = crate::content::items::ItemKind::from_code(*code) {
                    ps.add_item(kind, crate::content::Rarity::from_code(*grade));
                }
            }
            // Keep each weapon's existing cooldown so the heartbeat does not reset firing
            // cadence; only levels and membership come from the client.
            let mut next: Vec<crate::run::WeaponInstance> = Vec::new();
            for (kind, level) in &message.weapons {
                let cd = ps.weapons.iter().find(|w| w.kind == *kind).map(|w| w.cd).unwrap_or(0.0);
                next.push(crate::run::WeaponInstance { kind: *kind, level: *level, cd });
            }
            ps.weapons = next;
        }
    }
}

/// HOST: turn simulation grants into addressed wire messages.
fn relay_grants(
    mut inbox: MessageReader<GrantOut>,
    slots: Res<PeerSlots>,
    mut xp: MessageWriter<ToClients<XpGrantMsg>>,
    mut loot: MessageWriter<ToClients<LootGrantMsg>>,
) {
    use crate::pickups::PickupKind;
    use crate::run::PowerupKind;
    for g in inbox.read() {
        match *g {
            GrantOut::Xp(v) => {
                xp.write(ToClients { targets: SendTargets::CLIENTS_ONLY, message: XpGrantMsg(v) });
            }
            GrantOut::Loot(pid, kind) => {
                let Some(client) = slots.client_for(pid) else { continue };
                let msg = match kind {
                    PickupKind::Gold(g) => LootGrantMsg { gold: g, heal: 0.0, powerup: 0 },
                    PickupKind::Food => LootGrantMsg { gold: 0, heal: -1.0, powerup: 0 },
                    PickupKind::Powerup(k) => LootGrantMsg {
                        gold: 0,
                        heal: 0.0,
                        powerup: match k {
                            PowerupKind::Damage2x => 1,
                            PowerupKind::Magnet => 2,
                            PowerupKind::Speed => 3,
                        },
                    },
                    // Silver is banked run-globally and rides RunSnapMsg; XP has its own lane.
                    _ => continue,
                };
                loot.write(ToClients { targets: SendTargets::Single(ClientId::Client(client)), message: msg });
            }
        }
    }
}

/// CLIENT: shared XP lands on OUR PlayerState, so our own level-up panel fires locally.
fn apply_xp_grant(
    mut msgs: MessageReader<XpGrantMsg>,
    mut q: Query<&mut crate::run::PlayerState, With<crate::player::LocalPlayer>>,
) {
    let Ok(mut ps) = q.single_mut() else { return };
    for m in msgs.read() {
        if !ps.dead {
            ps.gain_xp(m.0);
        }
    }
}

/// CLIENT: our own loot.
fn apply_loot_grant(
    mut msgs: MessageReader<LootGrantMsg>,
    mut q: Query<(&mut crate::run::PlayerState, &Transform), With<crate::player::LocalPlayer>>,
    mut numbers: MessageWriter<crate::messages::NumberMsg>,
) {
    use crate::run::PowerupKind;
    let Ok((mut ps, at)) = q.single_mut() else { return };
    for m in msgs.read() {
        ps.gold += m.gold;
        if m.heal < 0.0 {
            let heal = ps.stats.max_hp * 0.2;
            ps.hp = (ps.hp + heal).min(ps.stats.max_hp);
            numbers.write(crate::messages::NumberMsg { pos: at.translation, amount: heal, kind: crate::messages::NumKind::Heal });
        }
        let k = match m.powerup {
            1 => Some((PowerupKind::Damage2x, 20.0)),
            2 => Some((PowerupKind::Magnet, 12.0)),
            3 => Some((PowerupKind::Speed, 15.0)),
            _ => None,
        };
        if let Some((pk, secs)) = k {
            ps.powerups.retain(|(x, _)| *x != pk);
            ps.powerups.push((pk, secs));
        }
    }
}

/// CLIENT. Latch our identity. Logged only on change, since the host repeats the message.
fn receive_player_id(mut msgs: MessageReader<AssignPlayerId>, mut mine: ResMut<MyPlayerId>) {
    for m in msgs.read() {
        if mine.0 != Some(m.0) {
            info!("NET assigned PlayerId {}", m.0);
            crate::playlog::line(format!("NET assigned PlayerId {}", m.0));
            mine.0 = Some(m.0);
        }
    }
}

/// CLIENT -> HOST. We send intent every frame rather than on-change: it's a handful of
/// bytes on an unreliable channel, and a dropped "I'm still holding W" packet would
/// otherwise read as a stutter-stop on the host.
#[allow(clippy::too_many_arguments)]
pub(crate) fn send_local_input(
    q: Query<&InputIntent, With<LocalPlayer>>,
    phase: Res<crate::run::RunPhase>,
    mut out: MessageWriter<PlayerInputMsg>,
    time: Res<Time>,
    dbg: Res<NetDebug>,
    mut next: Local<f32>,
    mut sent: Local<u32>,
    mut presses: Local<EdgePresses>,
) {
    let Ok(intent) = q.single() else { return };
    // Behind a panel `gather_local_input` writes a neutral intent (never the stale one — a
    // joiner holding W when its level-up opened used to sprint on for the whole pick) and
    // `coop::autopilot_local` steers it: that wish is what the host's copy of us should run.
    // No press is counted behind a panel; the gather never writes one there. Only the wipe
    // beat, when every world holds, sends a still body.
    if *phase == crate::run::RunPhase::Dead {
        out.write(PlayerInputMsg {
            wish: Vec3::ZERO,
            forward: intent.forward,
            presses: *presses,
            jump_held: false,
            slide_held: false,
            light: intent.light,
            seat: intent.seat,
        });
        return;
    }
    presses.count(intent);
    *sent += 1;
    if dbg.log && time.elapsed_secs() >= *next {
        *next = time.elapsed_secs() + 1.0;
        info!("NET tx: {} input msgs, wish=({:.2},{:.2},{:.2})", *sent, intent.wish.x, intent.wish.y, intent.wish.z);
        *sent = 0;
    }
    out.write(PlayerInputMsg {
        wish: intent.wish,
        forward: intent.forward,
        presses: *presses,
        jump_held: intent.jump_held,
        slide_held: intent.slide_held,
        light: intent.light,
        seat: intent.seat,
    });
}

/// `--dev --errands`: what the test bot sees of the things on its planet.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Errands<'w, 's> {
    role: Res<'w, NetRole>,
    run: Res<'w, crate::run::RunState>,
    things: Query<'w, 's, (&'static Transform, &'static interact::Interactable, Has<interact::Asked>)>,
    rings: Query<'w, 's, (&'static Transform, &'static interact::ChargeShrine)>,
}

impl Errands<'_, '_> {
    /// Where to next, and is E what it takes there (or only standing still)? To the nearest thing
    /// of any use to him. The way out is a joiner's to take: the host's own bot never does, so
    /// whoever sees the squad leave has seen a guest take it.
    fn next(&self, from: Vec3, ps: &crate::run::PlayerState) -> Option<(Vec3, bool)> {
        use interact::InteractKind as K;
        let price = interact::chest_price(self.run.chest_opens, ps.stats.chest_discount);
        let out = self.things.iter().find(|(_, i, _)| i.kind == K::Teleporter && !i.used && *self.role == NetRole::Client);
        if let Some((tf, ..)) = out {
            return Some((tf.translation, true));
        }
        let things = self.things.iter().filter(|(_, i, asked)| {
            !i.used
                && !asked
                && match i.kind {
                    K::Chest => ps.gold >= price,
                    K::GreedShrine | K::MagnetShrine | K::Moai | K::RewardChest | K::Hoard => true,
                    K::ShadyGuy | K::Microwave | K::Cage | K::Teleporter | K::Bell | K::Camp(_) => false,
                }
        });
        let rings = self.rings.iter().filter(|(_, r)| !r.done);
        things
            .map(|(tf, ..)| (tf.translation, true))
            .chain(rings.map(|(tf, _)| (tf.translation, false)))
            .min_by(|a, b| a.0.distance_squared(from).total_cmp(&b.0.distance_squared(from)))
    }
}

/// Dev harness: override the local intent with a slow circle-strafe. Runs after the
/// keyboard gather, so it stands in for a human holding W and easing the stick over. It
/// answers a teammate's Beacon (§11) the way a player would — walks to it and stands in its
/// ring — so a two-instance run exercises a real revive over the wire; and with `--dev
/// --errands` it goes from one thing it can use to the next (`Errands`).
#[allow(clippy::type_complexity)]
pub(crate) fn bot_input(
    time: Res<Time>,
    errands: Errands,
    mut q: Query<(&crate::player::Player, &mut InputIntent, &Transform, &crate::run::PlayerState), With<LocalPlayer>>,
    squad: Query<
        (&Transform, Option<&crate::run::PlayerState>, Option<&PlayerVitals>),
        (Or<(With<crate::player::Player>, With<crate::remote::RemoteAstronaut>)>, Without<LocalPlayer>),
    >,
) {
    let Ok((p, mut intent, tf, ps)) = q.single_mut() else { return };
    let (t, b) = crate::sphere::tangent_frame(p.dir);
    intent.forward = t;
    let beacon = squad
        .iter()
        .filter(|(_, sps, v)| match (sps, v) {
            (Some(s), _) => s.dead && !s.claimed,
            (None, Some(v)) => v.down && v.status & VITALS_CLAIMED == 0,
            _ => false,
        })
        .map(|(btf, ..)| btf.translation)
        .min_by(|a, b| a.distance_squared(tf.translation).total_cmp(&b.distance_squared(tf.translation)));
    if let (Some(bpos), false) = (beacon, ps.dead) {
        let v = bpos - tf.translation;
        let flat = v - p.dir * v.dot(p.dir);
        intent.wish = if flat.length() > 1.2 { flat.normalize_or_zero() } else { Vec3::ZERO };
        return;
    }
    if crate::dev_flag("--errands") {
        if let Some((there, press)) = errands.next(tf.translation, ps) {
            let v = there - tf.translation;
            let flat = v - p.dir * v.dot(p.dir);
            intent.wish = if flat.length() > 1.2 { flat.normalize_or_zero() } else { Vec3::ZERO };
            intent.interact |= press && v.length() < crate::config::INTERACT_RANGE;
            return;
        }
    }
    let a = time.elapsed_secs() * 0.35;
    intent.wish = (t * a.cos() + b * a.sin()).normalize_or_zero();
}

/// Dev harness: once a second, print where every astronaut actually is. This is how we
/// check a remote player is being MOVED by their input, not merely connected.
fn log_astronauts(
    time: Res<Time>,
    role: Res<NetRole>,
    mut next: Local<f32>,
    q: Query<(&PlayerId, &crate::player::Player, Option<&LocalPlayer>)>,
    // Entities that arrived over the wire: they carry PlayerId and NetTransform, and never a
    // `Player`; what is drawn of them is the rig `remote.rs` gives them.
    replicated: Query<&NetTransform, Without<crate::player::Player>>,
    rigs: Query<(&PlayerId, &crate::remote::RemoteAstronaut)>,
    n_players: Query<(), With<crate::player::Player>>,
    n_states: Query<(), With<crate::run::PlayerState>>,
    props: Option<Res<crate::planet::PropColliders>>,
    run: Res<crate::run::RunState>,
    q_inter: Query<(&Transform, Option<&crate::interact::Interactable>), Or<(With<crate::interact::Interactable>, With<crate::interact::ChargeShrine>)>>,
    (stock, sheets): (interact::Stock, Query<(&PlayerId, &crate::run::PlayerState)>),
) {
    let now = time.elapsed_secs();
    if now < *next {
        return;
    }
    *next = now + 1.0;
    // World-layout checksum. This is the ONLY thing that proves both machines generated
    // the same planet from the same seed — a mismatch means the joiner is walking a
    // different world, which otherwise only shows up much later as streamed enemies
    // clipping through rocks that aren't there.
    let (layout, n_props): (i64, usize) = props
        .as_ref()
        .map(|p| {
            (
                p.0.iter()
                    .map(|c| (c.dir.x as f64 * 1e6) as i64 + (c.dir.z as f64 * 1e6) as i64)
                    .sum(),
                p.0.len(),
            )
        })
        .unwrap_or((0, 0));
    // Interactables are drawn from the same seeded stream as the props, but from a
    // DIFFERENT code path, so they can desync independently (the cage's conditional draw did
    // exactly that). Checksumming them separately is what makes "we are standing in the same
    // ring" checkable instead of assumed.
    // The Cage is a per-machine unlock (only a save that never freed Chimp-O has one), so
    // it is left out: every other interactable, the teleporter included (M3), must match.
    let shared: Vec<&Transform> = q_inter
        .iter()
        .filter(|(_, i)| !i.is_some_and(|i| i.kind == crate::interact::InteractKind::Cage))
        .map(|(t, _)| t)
        .collect();
    let inter_sum: i64 = shared
        .iter()
        .map(|t| (t.translation.x as f64 * 1e3) as i64 + (t.translation.z as f64 * 1e3) as i64)
        .sum();
    info!(
        "NET[{:?}] seed={} stage={} props={} layout_sum={} inter={} inter_sum={} timer={:.1} kills={}",
        *role,
        run.run_seed,
        run.stage,
        n_props,
        layout,
        shared.len(),
        inter_sum,
        run.timer,
        run.kills
    );
    // ...and what is left of it: the same on both, a snapshot apart
    let left = stock.count();
    info!(
        "LEFT[{:?}] stage={} timer={:.1} fresh={:08x} pots={:x} rings={:?} opened={} greed={} sheets={:?}",
        *role,
        run.stage,
        run.timer,
        left.fresh,
        left.pots,
        left.rings,
        run.chest_opens,
        run.greed_stacks,
        sheets.iter().map(|(id, ps)| (id.0, ps.level, ps.gold, ps.items.iter().map(|i| i.count()).sum::<u32>())).collect::<Vec<_>>()
    );

    // Player/PlayerState counts are the load-bearing invariant: ~30 systems find the player
    // with .single(), so on a CLIENT these must stay at exactly 1 no matter how many
    // teammates are drawn. If either climbs above 1 on a client, remote visuals have leaked
    // a simulation component and the HUD/camera/enemy-targeting have gone silently dead.
    info!(
        "NET[{:?}] replicated={} local_players={} player_states={}",
        *role,
        replicated.iter().count(),
        n_players.iter().count(),
        n_states.iter().count()
    );
    for (pid, r) in &rigs {
        info!(
            "NET[{:?}] remote rig player {} drawn at ({:.3},{:.3},{:.3}) speed={:.2}",
            *role, pid.0, r.dir.x, r.dir.y, r.dir.z, r.speed
        );
    }
    for (pid, p, local) in &q {
        let tag = if local.is_some() { "local" } else { "remote" };
        info!(
            "NET[{:?}] player {} ({tag}) dir=({:.3},{:.3},{:.3}) speed={:.2}",
            *role, pid.0, p.dir.x, p.dir.y, p.dir.z, p.vel_t.length()
        );
    }
}

/// HOST. Give each newly-connected client a PlayerId and an astronaut on the surface.
#[allow(clippy::too_many_arguments)]
fn seat_joining_players(
    mut commands: Commands,
    mut slots: ResMut<PeerSlots>,
    // NOT `Added<ConnectedClient>`: a client can connect while the host is still in the
    // menu, and a one-shot Added event would be consumed and never retried. Reconciling
    // against the live set instead means they get seated whenever the run actually starts.
    joined: Query<(Entity, Option<&NetworkId>), With<ConnectedClient>>,
    // Each joiner's connect token, which names the hero it picked (`join_user_data`).
    transport: Option<Res<NetcodeServerTransport>>,
    planet: Option<Res<crate::planet::CurrentPlanet>>,
    run: Option<Res<crate::run::RunState>>,
    save: Option<Res<crate::save::MetaSave>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    existing: Query<(&PlayerId, &crate::run::PlayerState)>,
    mut banners: MessageWriter<crate::messages::BannerMsg>,
) {
    let mut respawn: Vec<(u8, Entity)> = Vec::new();
    let (Some(planet), Some(run), Some(save)) = (planet, run, save) else {
        return; // not in a run yet — they'll be seated when the drop happens
    };
    // Which player ids currently have a body on the surface. Checked every frame rather
    // than trusting the slot table: astronauts are StageScoped, so with a planet they go, and
    // whoever is not stood up again with the next one would be gone for good, his rig on every
    // other screen with him, which looks exactly like a netcode fault.
    let alive: Vec<u8> = existing.iter().map(|(pid, _)| pid.0).collect();
    // §11 drop-in: a peer seated after the squad has started lands at half its average level
    let squad_levels: Vec<u32> = existing.iter().map(|(_, ps)| ps.level).collect();
    // A peer's sheet is THEIR build: the host must not fold its own meta tomes into it,
    // even for the moment before their first PlayerBuildMsg lands (with a maxed Tome of
    // Health the placeholder would stand 120 HP taller than the peer really is).
    // A closure, not a value: this runs every frame and almost every frame seats nobody.
    let peer_save = || crate::save::MetaSave { tome_loadout: Vec::new(), ..(*save).clone() };

    for (client, network_id) in &joined {
        if let Some(id) = slots.player_id(client) {
            if alive.contains(&id) {
                continue; // seated and embodied
            }
            respawn.push((id, client));
            continue;
        }
        let Some(id) = slots.claim(client) else {
            warn!("lobby full — refusing extra client {client}");
            continue;
        };
        // Seated as the hero its connect token names, so no machine ever draws (and the
        // host never simulates) this peer as anyone else.
        let token_hero = network_id
            .zip(transport.as_deref())
            .and_then(|(nid, t)| t.user_data(nid.get()))
            .and_then(|data| hero_from_user_data(&data));
        if let Some((hero, worn)) = token_hero {
            slots.heroes.insert(id, hero);
            slots.worn.insert(id, worn);
        }
        let mut sheet = slots.sheet_for(id, run.character, &peer_save());
        let hero = sheet.character;
        let drop_in = crate::coop::drop_in_level(&run, &squad_levels);
        if let Some(level) = drop_in {
            crate::coop::drop_in_sheet(&mut sheet, level, &peer_save());
        }
        let body = crate::player::spawn_player(
            &mut commands,
            &mut meshes,
            &mut materials,
            &planet,
            &run,
            &peer_save(),
            id,
            hero,
            false, // remote: no LocalPlayer marker, no camera, driven by their input
            Some(sheet),
        );
        if drop_in.is_some() {
            commands.entity(body).insert(crate::coop::OrbitalDrop::default());
        }
        let how = drop_in.map(|l| format!(", dropping in at level {l}")).unwrap_or_default();
        info!("NET seated client {client} as player {id} ({}){how}", hero.def().name);
        crate::playlog::line(format!("NET seated client {client} as player {id} ({}){how}", hero.def().name));
        banners.write(crate::messages::BannerMsg(format!("PLAYER {} JOINED", id + 1)));
    }

    // Re-embody peers whose astronaut was reaped: by a stage change, or by the end of the
    // last run (the session outlives it, and the squad drops into the next one together).
    for (id, client) in respawn {
        let sheet = slots.sheet_for(id, run.character, &peer_save());
        let hero = sheet.character;
        crate::player::spawn_player(
            &mut commands,
            &mut meshes,
            &mut materials,
            &planet,
            &run,
            &peer_save(),
            id,
            hero,
            false,
            Some(sheet),
        );
        info!("NET re-seated client {client} as player {id} ({}) in the new world", hero.def().name);
    }
}

/// HOST. Someone dropped: free their slot and remove their astronaut. The run itself
/// carries on — one player leaving must never end it for the rest.
fn unseat_leaving_players(
    mut commands: Commands,
    mut slots: ResMut<PeerSlots>,
    mut residency: ResMut<crate::netenemy::ClientResidency>,
    connected: Query<Entity, With<ConnectedClient>>,
    astronauts: Query<(Entity, &PlayerId), With<crate::player::Player>>,
    mut banners: MessageWriter<crate::messages::BannerMsg>,
) {
    let live: Vec<Entity> = connected.iter().collect();
    let gone: Vec<Entity> = slots
        .map
        .keys()
        .copied()
        .filter(|c| !live.contains(c))
        .collect();
    for client in gone {
        // Their crowd residency too: a later joiner can be handed the same client entity
        // index, and would otherwise inherit a set of "already sent" enemies it never got.
        residency.forget(client);
        let Some(id) = slots.release(client) else { continue };
        for (e, pid) in &astronauts {
            if pid.0 == id {
                commands.entity(e).despawn();
            }
        }
        info!("NET client {client} left — freed player {id}");
        crate::playlog::line(format!("NET client {client} left — freed player {id}"));
        banners.write(crate::messages::BannerMsg(format!("PLAYER {} LEFT", id + 1)));
    }
}

/// HOST. Route each client's intent onto the astronaut it owns. This is the whole point
/// of `InputIntent`: from here down, a remote player is indistinguishable from the local
/// one, so movement/physics/combat need no networking awareness at all.
pub(crate) fn apply_remote_input(
    slots: Res<PeerSlots>,
    mut incoming: MessageReader<FromClient<PlayerInputMsg>>,
    mut astronauts: Query<(&PlayerId, &mut InputIntent), Without<LocalPlayer>>,
    time: Res<Time>,
    dbg: Res<NetDebug>,
    mut next: Local<f32>,
    mut got: Local<u32>,
    mut seen: Local<HashMap<Entity, EdgePresses>>,
) {
    // per CONNECTION, so a new joiner in a freed slot starts from its own counts
    seen.retain(|client, _| slots.player_id(*client).is_some());
    if dbg.log && time.elapsed_secs() >= *next {
        *next = time.elapsed_secs() + 1.0;
        info!("NET rx: {} input msgs this second, wishes {:.2?}", *got, astronauts.iter().map(|(id, i)| (id.0, i.wish.length())).collect::<Vec<_>>());
        *got = 0;
    }
    for FromClient { client_id, message } in incoming.read() {
        *got += 1;
        let Some(client) = client_id.entity() else {
            warn!("NET rx: message from ClientId::Server (listen-server loopback?)");
            continue;
        };
        let Some(id) = slots.player_id(client) else {
            warn!("NET rx: no slot for client {client}");
            continue;
        };
        // the connection's first packet sets the baseline: presses start counting from it
        let last = seen.entry(client).or_insert(message.presses);
        let [jump, slide, blink] = EdgePresses::take_new(last, message.presses);
        for (pid, mut intent) in &mut astronauts {
            if pid.0 == id {
                intent.wish = message.wish;
                intent.forward = message.forward;
                // Edge-triggered actions are OR-ed in rather than assigned: several input
                // packets can arrive in one host frame, and a jump in any of them counts
                // (`techs::consume_edge_intents` spends them after the frame acts).
                intent.jump |= jump;
                intent.slide |= slide;
                intent.blink |= blink;
                // HELD states, not edges: the latest packet is the truth
                intent.jump_held = message.jump_held;
                intent.slide_held = message.slide_held;
                intent.light = message.light;
                intent.seat = message.seat;
            }
        }
    }
}

/// Log real connection state transitions so "it connected" is verifiable, not assumed.
fn report_connection(
    role: Res<NetRole>,
    client_state: Option<Res<State<ClientState>>>,
    server_state: Option<Res<State<ServerState>>>,
    clients: Query<(), With<ConnectedClient>>,
    mut last_client: Local<Option<ClientState>>,
    mut last_peers: Local<usize>,
) {
    if let Some(cs) = client_state {
        let now = *cs.get();
        if last_client.map(|p| p != now).unwrap_or(true) {
            info!("NET client state -> {now:?}");
            crate::playlog::line(format!("NET client state -> {now:?}"));
            *last_client = Some(now);
        }
    }
    if role.simulates() {
        let peers = clients.iter().count();
        if peers != *last_peers {
            let running = server_state.map(|s| *s.get() == ServerState::Running).unwrap_or(false);
            info!("NET peers connected: {peers} (server running: {running})");
            crate::playlog::line(format!("NET peers connected: {peers}"));
            *last_peers = peers;
        }
    }
}

/// This machine's addresses, as far as a friend on the same network can use one, likeliest first.
/// Connecting a datagram socket sends NOTHING, it makes the OS say which address of ours it would
/// come from. Asked about a place far away it names the way out, and with a VPN up that is the
/// VPN's; asked about every network a home or an office may have, it names the others as well.
fn my_addresses() -> Vec<Ipv4Addr> {
    let from = |to: [u8; 4]| {
        let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        sock.connect((Ipv4Addr::from(to), 80)).ok()?;
        match sock.local_addr().ok()?.ip() {
            IpAddr::V4(ip) => Some(ip),
            IpAddr::V6(_) => None,
        }
    };
    let places = std::iter::once([8, 8, 8, 8])
        .chain((0..=255).map(|n| [192, 168, n, 1]))
        .chain((0..=255).map(|n| [10, 0, n, 1]))
        .chain((1..=255).map(|n| [10, n, 0, 1]))
        .chain((16..32).map(|n| [172, n, 0, 1]));
    likeliest(places.filter_map(from))
}

/// Each once, a home's network before an office's, and those before what a machine keeps for the
/// machines inside it.
fn likeliest(found: impl Iterator<Item = Ipv4Addr>) -> Vec<Ipv4Addr> {
    let mut all: Vec<Ipv4Addr> = Vec::new();
    for ip in found {
        if !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified() && !all.contains(&ip) {
            all.push(ip);
        }
    }
    all.sort_by_key(|ip| match ip.octets() {
        [192, 168, ..] => 0,
        [10, ..] => 1,
        [172, 16..=31, ..] => 2,
        _ => 3,
    });
    all
}

/// The port a session here is open on.
static OPEN_ON: AtomicU16 = AtomicU16::new(DEFAULT_PORT);

/// "Tell your friend to type": every address that may be the one, with the port behind it if that
/// is not the usual one. Asking is nearly eight hundred sockets, which some machines take a tenth
/// of a second over. So it is done once when he begins to host, and then again now and then on a
/// thread of its own, in case he has changed networks: the world does not wait for his pause menu.
pub fn local_ip() -> String {
    static KNOWN: Mutex<(Option<Instant>, Vec<Ipv4Addr>)> = Mutex::new((None, Vec::new()));
    let known = || KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let asked = known().0;
    if asked.is_none_or(|when| when.elapsed() > Duration::from_secs(10)) {
        known().0 = Some(Instant::now());
        let ask = move || {
            let found = my_addresses();
            known().1 = found;
        };
        if asked.is_none() {
            ask();
        } else {
            std::thread::spawn(ask);
        }
    }
    let found = known().1.clone();
    read_out(&found, OPEN_ON.load(Ordering::Relaxed))
}

fn read_out(found: &[Ipv4Addr], port: u16) -> String {
    let one = |ip: &Ipv4Addr| if port == DEFAULT_PORT { ip.to_string() } else { format!("{ip}:{port}") };
    if found.is_empty() {
        return one(&Ipv4Addr::LOCALHOST);
    }
    found.iter().take(3).map(one).collect::<Vec<_>>().join("  or  ")
}

/// ...and what he makes of it: "192.168.1.23", or "192.168.1.23:5012".
pub fn parse_address(typed: &str) -> Option<(IpAddr, u16)> {
    let typed = typed.trim();
    typed.parse::<SocketAddr>().map(|a| (a.ip(), a.port())).ok().or_else(|| Some((typed.parse().ok()?, DEFAULT_PORT)))
}

/// Headless self-check: what is read out can be typed, and a VPN does not hide the way in.
pub fn addresses_self_check() -> Result<(), String> {
    let ip = Ipv4Addr::from;
    // (the way out first: here a VPN's)
    let found = [[10, 8, 0, 2], [127, 0, 0, 1], [172, 17, 0, 1], [192, 168, 1, 23], [169, 254, 3, 9], [10, 8, 0, 2], [81, 2, 69, 160]];
    let said = likeliest(found.into_iter().map(ip));
    if said != [[192, 168, 1, 23], [10, 8, 0, 2], [172, 17, 0, 1], [81, 2, 69, 160]].map(ip) {
        return Err(format!("a host's addresses came out as {said:?}"));
    }
    if read_out(&said, DEFAULT_PORT) != "192.168.1.23  or  10.8.0.2  or  172.17.0.1" {
        return Err(format!("...and read '{}'", read_out(&said, DEFAULT_PORT)));
    }
    for port in [DEFAULT_PORT, 5012] {
        let typed = read_out(&said[..1], port);
        if parse_address(&typed) != Some((IpAddr::V4(said[0]), port)) {
            return Err(format!("'{typed}' does not lead back to the host"));
        }
    }
    if parse_address("192.168.1").is_some() {
        return Err("half an address was good enough".into());
    }
    Ok(())
}

/// Headless self-check: a joiner is seated as who he says he is, in what he has on, from his first
/// frame on; and nothing of the host's gets onto him.
pub fn handshake_self_check() -> Result<(), String> {
    use crate::content::hats::HatKind;
    let blank = [0u8; NETCODE_USER_DATA_BYTES];
    if hero_from_user_data(&blank).is_some() {
        return Err("a token that names nobody seats somebody".into());
    }
    let mut mine = crate::save::MetaSave::default();
    mine.give_hat(HatKind::Snail);
    mine.wear(Some(HatKind::Snail));
    mine.counters.beaten.insert(crate::content::planets::PlanetKind::Moon, 3);
    for (id, hero) in crate::content::characters::AstronautKind::ALL.into_iter().enumerate() {
        let his = if id % 2 == 0 { Worn::of(&mine, hero) } else { Worn { hat: Some(HatKind::TeaCosy), ..Default::default() } };
        let Some((seated, worn)) = hero_from_user_data(&join_user_data(hero, his)) else {
            return Err(format!("a token does not say that he is {hero:?}"));
        };
        let mut slots = PeerSlots::default();
        let empty = slots.sheet_for(1, hero, &mine);
        (_, _) = (slots.heroes.insert(1, seated), slots.worn.insert(1, worn));
        let sheet = slots.sheet_for(1, crate::content::characters::AstronautKind::Buzz, &mine);
        if (sheet.character, sheet.worn) != (hero, his) || empty.worn != Worn::default() {
            return Err(format!("he joins as {hero:?} in {his:?} and is seated as {:?} in {:?} (without a word: {:?})", sheet.character, sheet.worn, empty.worn));
        }
    }
    Ok(())
}

/// The menu's "you are hosting" line: the address a machine on the SAME NETWORK must type.
/// Without it the other player has to go find ipconfig. (On a line of its own: the menus print
/// such a line large, it is going to be read out to somebody.)
pub fn hosting_note(port: u16) -> String {
    format!("{}\nHOSTING at this address (port {port}): the other player types it under JOIN CO-OP. STOP HOSTING on the title screen ends it.", local_ip())
}

/// Start hosting on `port`. The host keeps simulating locally — it's a listen server,
/// so the hosting player plays too (no dedicated box needed).
pub fn start_host(commands: &mut Commands, channels: &RepliconChannels, port: u16) -> Result<(), String> {
    let server = RenetServer::new(ConnectionConfig {
        server_channels_config: channels.server_configs(),
        client_channels_config: channels.client_configs(),
        ..Default::default()
    });
    let current_time = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|e| e.to_string())?;
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)).map_err(|e| {
        format!("couldn't open port {port} (already hosting, or the port is taken): {e}")
    })?;
    let transport = NetcodeServerTransport::new(
        ServerConfig {
            current_time,
            max_clients: MAX_PLAYERS - 1,
            protocol_id: PROTOCOL_ID,
            authentication: ServerAuthentication::Unsecure,
            public_addresses: Default::default(),
        },
        socket,
    )
    .map_err(|e| e.to_string())?;

    commands.insert_resource(server);
    commands.insert_resource(transport);
    commands.insert_resource(HostPort(port));
    commands.insert_resource(NetRole::Host);
    OPEN_ON.store(port, Ordering::Relaxed);
    // the address too: it is what the other player types, and what a log reader needs
    let ip = local_ip();
    info!("hosting on {ip} port {port}, version {}", version());
    crate::playlog::line(format!("NET hosting on {ip} port {port}"));
    Ok(())
}

/// Join a host at `addr:port`, as `hero` in what he has on — the connect token tells the host who to
/// seat.
pub fn start_join(
    commands: &mut Commands,
    channels: &RepliconChannels,
    addr: IpAddr,
    port: u16,
    hero: crate::content::characters::AstronautKind,
    worn: Worn,
) -> Result<(), String> {
    let client = RenetClient::new(ConnectionConfig {
        server_channels_config: channels.server_configs(),
        client_channels_config: channels.client_configs(),
        ..Default::default()
    });
    let current_time = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|e| e.to_string())?;
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(|e| e.to_string())?;
    // (what `ClientAuthentication::Unsecure` would write, but for the timeout, which goes to the host
    // in here as well: the host is `Unsecure`, and its key is all noughts)
    let connect_token = ConnectToken::generate(
        current_time,
        PROTOCOL_ID,
        300,
        current_time.as_millis() as u64,
        crate::config::NET_TIMEOUT_SECS,
        vec![SocketAddr::new(addr, port)],
        Some(&join_user_data(hero, worn)),
        &[0; NETCODE_KEY_BYTES],
    )
    .map_err(|e| e.to_string())?;
    let transport = NetcodeClientTransport::new(current_time, ClientAuthentication::Secure { connect_token }, socket).map_err(|e| e.to_string())?;

    commands.insert_resource(client);
    commands.insert_resource(transport);
    commands.insert_resource(JoinTarget(SocketAddr::new(addr, port)));
    commands.insert_resource(NetRole::Client);
    info!("joining {addr}:{port} as {}", hero.def().name);
    crate::playlog::line(format!("NET joining {addr}:{port} as {}", hero.def().name));
    Ok(())
}

/// Tear the connection down and go back to solo. Drops the transports (freeing the port
/// for the next HOST CO-OP); `reset_after_session` then clears everything the session left
/// behind, whichever path got us here. Send any goodbye packets BEFORE calling this.
pub fn disconnect(commands: &mut Commands) {
    commands.remove_resource::<RenetServer>();
    commands.remove_resource::<NetcodeServerTransport>();
    commands.remove_resource::<RenetClient>();
    commands.remove_resource::<NetcodeClientTransport>();
    commands.remove_resource::<JoinTarget>();
    commands.remove_resource::<HostPort>();
    commands.insert_resource(NetRole::Solo);
}

/// Convenience for the CLI/test path: `--host` or `--join <ip>` at startup.
pub fn apply_cli_net(mut commands: Commands, channels: Res<RepliconChannels>, save: Res<crate::save::MetaSave>) {
    let args: Vec<String> = std::env::args().collect();
    commands.insert_resource(NetDebug {
        bot: args.iter().any(|a| a == "--botinput"),
        log: args.iter().any(|a| a == "--netlog"),
    });
    if args.iter().any(|a| a == "--host") {
        let port = args
            .iter()
            .position(|a| a == "--port")
            .and_then(|i| args.get(i + 1))
            .and_then(|s| s.parse().ok())
            .unwrap_or(DEFAULT_PORT);
        if let Err(e) = start_host(&mut commands, &channels, port) {
            error!("host failed: {e}");
        }
    } else if let Some(i) = args.iter().position(|a| a == "--join") {
        let said = args.get(i + 1).filter(|s| !s.starts_with("--"));
        let (ip, port) = said.and_then(|s| parse_address(s)).unwrap_or_else(|| {
            if let Some(s) = said {
                error!("--join {s}: that is no address, trying this very machine");
            }
            (IpAddr::V4(Ipv4Addr::LOCALHOST), DEFAULT_PORT)
        });
        let port = args
            .iter()
            .position(|a| a == "--port")
            .and_then(|i| args.get(i + 1))
            .and_then(|s| s.parse().ok())
            .unwrap_or(port);
        // The same `--suit` that `boot` builds this instance's RunState from.
        let hero = crate::content::characters::SuitKind::from_args(&args).unwrap_or(crate::content::characters::SuitKind::Buzz);
        if let Err(e) = start_join(&mut commands, &channels, ip, port, hero, Worn::of(&save, hero)) {
            error!("join failed: {e}");
        }
    }
}

/// Host: mirror the authoritative sim state onto the replicated components.
/// (Solo runs this too and it's a couple of writes — harmless, and it means the host
/// path is always exercised, so co-op can't silently rot.)
fn push_net_transform(
    mut q: Query<(&crate::player::Player, &crate::techs::MoveTech, &InputIntent, &mut NetTransform)>,
) {
    for (p, tech, intent, mut nt) in &mut q {
        nt.dir = p.dir;
        nt.height = p.height;
        nt.facing = p.facing;
        nt.sliding = p.slide_timer > 0.0 || tech.slam.is_some();
        nt.grinding = tech.grind.is_some();
        nt.light = intent.light;
        nt.sat = p.sat;
    }
}

/// Host: keep each astronaut's replicated hero, and what he has on, in step with its sheet.
/// Compared before writing, because replicon sends a component whenever it is touched and these
/// only change once, when a peer's first build heartbeat lands.
pub fn push_net_hero(mut q: Query<(&crate::run::PlayerState, &mut NetHero, &mut NetWorn)>) {
    for (ps, mut hero, mut worn) in &mut q {
        hero.set_if_neq(NetHero(hero_code(ps.character)));
        worn.set_if_neq(ps.worn.into());
    }
}

fn push_player_vitals(mut q: Query<(&crate::run::PlayerState, &mut PlayerVitals)>) {
    for (ps, mut v) in &mut q {
        *v = PlayerVitals::of(ps);
    }
}

// ─── session lifecycle ────────────────────────────────────────────────────────
//
// A co-op session outlives its runs: the squad is the session, a run is one trip out. When it
// ends, every joiner sees it end as the host does — the farewell, the results, his own pay — and
// is STILL CONNECTED: from the results, or the menu, he follows the host into its next run
// exactly as he followed it into the first.
//
// What keeps a joiner out of a stale world between runs is `RunSync`, not the connection:
//   * a run's end resets it (`receive_run_over`), so the joiner waits for a new seed;
//   * every snapshot carries its run generation, so a straggler from the ended run (the
//     snapshot lane is unordered) is dropped instead of adopted;
//   * `built_for` compares the world actually standing with the one the host describes, so
//     any mismatch at all (next stage, next run) rebuilds instead of silently diverging.
//
// Every way OUT of a session funnels into two places: `watch_client_connection` (a client
// going back to the menu, with a readable reason) and `reset_after_session` (whatever the
// session left behind).

/// HOST: a run starts. Numbered so joiners can tell it from the last one.
fn count_run(mut session: ResMut<SessionState>) {
    session.run_gen += 1;
}

/// Every machine: the world is gone once the run is left, so nothing may ask to rebuild
/// it — a rebuild request in the menu would raise a planet under the menu.
fn forget_built_world(mut sync: ResMut<RunSync>) {
    sync.world_built = false;
    sync.built_for = None;
    sync.pending_stage = None;
    sync.settled = None;
}

/// HOST: the whole squad is down, or we have had enough. Said at once and not when the results
/// open, so that everybody's last picture begins together.
fn announce_the_end(run: Res<crate::run::RunState>, phase: Res<crate::run::RunPhase>, mut session: ResMut<SessionState>, mut out: MessageWriter<ToClients<RunOverMsg>>) {
    if *phase == crate::run::RunPhase::Dead {
        session.close_run(over_because(&run), &mut out);
    }
}

fn over_because(run: &crate::run::RunState) -> u8 {
    match run.result {
        Some(crate::run::RunResult::Victory) => RUN_OVER_VICTORY,
        Some(crate::run::RunResult::Abandoned) => RUN_OVER_ABANDONED,
        _ => RUN_OVER_WIPED,
    }
}

/// HOST: we go on to the results, and so does everybody else (who has not heard yet that the run
/// is over: it was won), still connected, until we pick the next one.
fn announce_run_over(
    run: Res<crate::run::RunState>,
    mut session: ResMut<SessionState>,
    port: Option<Res<HostPort>>,
    mut residency: ResMut<crate::netenemy::ClientResidency>,
    mut out: MessageWriter<ToClients<RunOverMsg>>,
    mut note: ResMut<crate::ui::menus::CoopNote>,
    squad: Query<(), With<ConnectedClient>>,
) {
    session.close_run(over_because(&run), &mut out);
    // Every joiner drops its streamed horde with its world; the next run's crowd stream
    // starts from nothing instead of diffing against enemies that no longer exist.
    residency.clear();
    // Seen on our main menu once the results are dismissed. (Whoever has been waiting for somebody
    // all evening is not told that they are waiting for him.)
    let at = hosting_note(port.map(|p| p.0).unwrap_or(DEFAULT_PORT));
    note.say(About::Session, if squad.is_empty() { at } else { format!("YOUR SQUAD IS WAITING: WAKE UP takes everyone back to the camp.\n{at}") });
}

/// CLIENT: the squad's run is over, and it ends here as it does on the host's machine: with the
/// last picture (`farewell`, and then `director::death_watch`), or if it was won straight on the
/// results, where he is paid (`director::bank_results`). After that he waits for the next one,
/// which `client_follow_host_run` enters like the first, from a fresh snapshot.
pub fn receive_run_over(
    mut run: ResMut<crate::run::RunState>,
    mut msgs: MessageReader<RunOverMsg>,
    mut sync: ResMut<RunSync>,
    mut note: ResMut<crate::ui::menus::CoopNote>,
    mut table: interact::Table,
    state: Res<State<crate::AppState>>,
    mut next: ResMut<NextState<crate::AppState>>,
) {
    use crate::run::{RunPhase, RunResult};
    let Some(m) = msgs.read().last().copied() else { return };
    if m.run_gen < sync.min_gen {
        return; // we are already in a newer run
    }
    let why = match m.reason {
        RUN_OVER_VICTORY => "SIGNAL CLEARED!",
        RUN_OVER_ABANDONED => "REWOUND: the host called it a day.",
        _ => "REWOUND, the whole squad.",
    };
    // §11: the squad's callouts, as the host's results screen names them
    let squad: String = crate::director::squad_lines(&run.feats).iter().take(4).map(|l| format!("\n{l}")).collect();
    note.say(About::Session, format!("{why}{squad}\nWaiting for the host's next run... or LEAVE SESSION."));
    // Forget the run outright: nothing of it may seed the next world.
    *sync = RunSync { min_gen: m.run_gen + 1, ..default() };
    if *state.get() == crate::AppState::InRun {
        // whatever he was choosing, there is nobody left to put it on
        table.clear();
        let (result, phase) = match m.reason {
            RUN_OVER_VICTORY => (RunResult::Victory, RunPhase::Playing),
            RUN_OVER_ABANDONED => (RunResult::Abandoned, RunPhase::Dead),
            _ => (RunResult::Death, RunPhase::Dead),
        };
        run.result = Some(result);
        *table.phase = phase;
        if result == RunResult::Victory {
            next.set(crate::AppState::Results);
        }
    }
    info!("NET host's run {} is over; waiting for the next", m.run_gen);
    crate::playlog::line(format!("NET host's run {} is over; waiting for the next", m.run_gen));
}

/// The pause menu's LEAVE / END SESSION.
///   * CLIENT: say goodbye (netcode's disconnect packet goes out instantly) and let
///     `watch_client_connection` take us to the menu. The host plays on without us.
///   * HOST: end it for everyone, and keep playing this run solo — ABANDON RUN is the button
///     for "I want out of the run as well".
fn handle_leave_session(
    mut msgs: MessageReader<LeaveSession>,
    role: Res<NetRole>,
    mut session: ResMut<SessionState>,
    client: Option<ResMut<NetcodeClientTransport>>,
    mut out: MessageWriter<ToClients<SessionEndMsg>>,
    mut phase: ResMut<crate::run::RunPhase>,
    mut banners: MessageWriter<crate::messages::BannerMsg>,
    state: Res<State<crate::AppState>>,
    mine: Res<MyPlayerId>,
) {
    if msgs.read().count() == 0 {
        return;
    }
    match *role {
        NetRole::Client => {
            // From the menu this is JOIN CO-OP pressed again: while still waiting to get in
            // (nobody seated us yet), or in the lobby between two of the host's runs.
            let seated = *state.get() == crate::AppState::InRun || mine.0.is_some();
            session.end_note =
                Some(if seated { "You left the session." } else { "Join canceled." }.into());
            if let Some(mut transport) = client {
                transport.disconnect();
            }
        }
        NetRole::Host => {
            if session.closing.is_some() {
                return;
            }
            out.write(ToClients {
                targets: SendTargets::CLIENTS_ONLY,
                message: SessionEndMsg { reason: SESSION_END_BY_HOST },
            });
            session.closing = Some(SessionClose::start());
            // Close the pause menu: the host's run carries on, now solo.
            *phase = crate::run::RunPhase::Playing;
            banners.write(crate::messages::BannerMsg("SESSION ENDED: PLAYING ON SOLO".into()));
            info!("NET host ended the session");
            crate::playlog::line("NET host ended the session".to_string());
        }
        NetRole::Solo => {}
    }
}

/// HOST: once the goodbye has had time to flush, drop every client and the socket.
/// Real time, not virtual: END SESSION is pressed from the pause menu, where virtual time
/// is stopped, and a countdown on it would never finish.
fn finish_session_close(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut session: ResMut<SessionState>,
    server: Option<ResMut<RenetServer>>,
    transport: Option<ResMut<NetcodeServerTransport>>,
    mut note: ResMut<crate::ui::menus::CoopNote>,
    state: Res<State<crate::AppState>>,
) {
    let Some(left) = session.closing.as_mut() else { return };
    left.secs -= time.delta_secs();
    left.frames = left.frames.saturating_sub(1);
    if left.secs > 0.0 || left.frames > 0 {
        return;
    }
    session.closing = None;
    // Explicit disconnect packets: without them every joiner sits out netcode's timeout.
    if let (Some(mut server), Some(mut transport)) = (server, transport) {
        transport.disconnect_all(&mut server);
    }
    disconnect(&mut commands);
    // The address is no longer worth reading out. (In the middle of a run he has been told
    // already, and by the time he is back on the title it is old news.)
    let done = if *state.get() == crate::AppState::InRun { "" } else { "Not hosting any more. Nobody can join." };
    note.say(About::Session, done);
    info!("NET session closed");
}

/// CLIENT: the host told us the session is over. Leave straight away — our goodbye is
/// instant — rather than wait for the host's own teardown half a second later.
fn receive_session_end(
    mut msgs: MessageReader<SessionEndMsg>,
    mut session: ResMut<SessionState>,
    transport: Option<ResMut<NetcodeClientTransport>>,
) {
    // SESSION_END_BY_HOST is the only reason code today: a finished run no longer ends the
    // session (that is RunOverMsg), only the host closing co-op does.
    if msgs.read().count() == 0 {
        return;
    }
    session.end_note = Some("The host ended the session.".into());
    if let Some(mut transport) = transport {
        transport.disconnect();
    }
}

/// CLIENT: replicon's own handshake found the host registers a different protocol (same
/// PROTOCOL_ID, different build). The host disconnects us right after; this is the reason.
fn on_protocol_mismatch(_: On<ProtocolMismatch>, mut session: ResMut<SessionState>) {
    session.end_note =
        Some("The host runs a different ASTROBONK build. Both players need the same version.".into());
}

/// How long the host has been silent after one more frame of ours. netcode stamps a packet
/// with the clock of BEFORE the frame that reads it, so what was heard in this frame is exactly
/// as old as the frame is long, and a joiner whose machine hung for seconds used to blame the
/// host for them.
fn hushed(so_far: f32, since_last: Duration, frame: Duration) -> f32 {
    if since_last <= frame {
        0.0
    } else {
        so_far + frame.as_secs_f32().min(crate::config::NET_HOST_SILENCE_FRAME)
    }
}

/// Our own long frame is not the host's silence, his silence is, and a word ends it.
pub fn silence_self_check() -> Result<(), String> {
    let ms = Duration::from_millis;
    // (the frame we hung for eight seconds in, with his packets waiting at the end of it)
    let hung = hushed(0.0, ms(8000), ms(8000));
    // (the same, and nothing waiting: he may have hung with us)
    let both = hushed(0.3, ms(8300), ms(8000));
    let mut gone = 0.0;
    for frame in 1..=60 * 11 {
        gone = hushed(gone, ms(16) * (frame + 1), ms(16));
    }
    let back = hushed(gone, ms(16), ms(16));
    if hung != 0.0 || both > 1.0 || gone < crate::config::NET_HOST_SILENCE_SECS || back != 0.0 {
        return Err(format!("the host's silence was counted as {hung}, {both}, {gone} and {back} s"));
    }
    Ok(())
}

/// CLIENT: notice the connection is gone — however it went — and go back to the menu
/// with a line that says why. This is also where a failed JOIN reports: a wrong address
/// and a version mismatch look identical on the wire (the handshake never answers), so
/// the line names both.
#[allow(clippy::too_many_arguments)]
fn watch_client_connection(
    mut commands: Commands,
    client: Option<Res<RenetClient>>,
    transport: Option<ResMut<NetcodeClientTransport>>,
    target: Option<Res<JoinTarget>>,
    mut session: ResMut<SessionState>,
    mut note: ResMut<crate::ui::menus::CoopNote>,
    state: Res<State<crate::AppState>>,
    mut next: ResMut<NextState<crate::AppState>>,
    mut phase: ResMut<crate::run::RunPhase>,
    (mut run, sync, mut kept): (ResMut<crate::run::RunState>, Res<RunSync>, ResMut<Kept>),
    me: Query<&crate::run::PlayerState, With<LocalPlayer>>,
    things: Query<(&interact::Thing, &interact::Interactable)>,
    (mut hands, mut table): (ResMut<interact::Hands>, ResMut<crate::run::ChoicePanel>),
    time: Res<Time<Real>>,
) {
    use bevy_replicon_renet::netcode::NetcodeDisconnectReason as Why;
    let (Some(client), Some(mut transport)) = (client, transport) else { return };
    let addr = target.map(|t| t.0.to_string()).unwrap_or_else(|| "the host".into());
    let nobody = format!(
        "No answer from {addr}.\nNobody is hosting there, or the host runs a different \
         ASTROBONK version (this one is {}).",
        version()
    );
    // A host that crashed or lost its network sends nothing at all, not even keep-alives; and where
    // nobody hosts, nobody answers.
    session.silence = hushed(session.silence, transport.time_since_last_received_packet(), time.delta());
    let (patience, gone) = if client.is_connected() {
        (crate::config::NET_HOST_SILENCE_SECS, "Lost connection to the host.")
    } else {
        (crate::config::NET_ANSWER_SECS, nobody.as_str())
    };
    if !client.is_disconnected() && session.silence > patience {
        session.end_note.get_or_insert_with(|| gone.into());
        transport.disconnect();
    }
    let why = transport.disconnect_reason();
    if why.is_none() && !client.is_disconnected() {
        return;
    }
    let text = session.end_note.take().unwrap_or_else(|| match why {
        Some(Why::ConnectionRequestTimedOut | Why::ConnectionResponseTimedOut | Why::ConnectTokenExpired) => nobody,
        Some(Why::ConnectionDenied) => format!("{addr} refused the join: the lobby is full ({MAX_PLAYERS} players)."),
        Some(Why::DisconnectedByServer) => "The host ended the session.".into(),
        Some(Why::ConnectionTimedOut) => "Lost connection to the host.".into(),
        _ => "Disconnected from the host.".into(),
    });
    info!("NET session over: {text}");
    crate::playlog::line(format!("NET session over: {text}"));
    // (somebody who never got in is told so where he typed the address; somebody who was in, on
    // the page that says how it went)
    let idle = *state.get() == crate::AppState::InRun && run.stage == crate::content::journey::CAMP && run.result.is_none();
    let was_in = !idle && matches!(state.get(), crate::AppState::InRun | crate::AppState::Results);
    note.say(if was_in { About::Parted } else { About::Joining }, text);
    disconnect(&mut commands);
    // A panel or the pause menu may be up; nothing after it must inherit a stopped clock.
    *phase = crate::run::RunPhase::Playing;
    match state.get() {
        // (at the camp nothing has happened yet that he could be paid for)
        crate::AppState::InRun if idle => next.set(crate::AppState::MainMenu),
        // Whoever walks out of a run, or has it end under him, is paid for as much of it as he
        // was there for (D5)...
        crate::AppState::InRun => {
            if run.result.is_none() {
                run.result = Some(crate::run::RunResult::Abandoned);
                // ...and finds what he had on where he left it, if he comes back. (What he has
                // been paid for is behind him then: `RunState::joined`.)
                let owed = hands.gather(&mut table);
                kept.his = me.single().ok().map(|ps| KeptSheet::of(ps, &run, &sync, interact::Spent::of(&run, ps, things.iter()), owed));
            }
            next.set(crate::AppState::Results);
        }
        // (he will find out why when he has read them; and if he was about to go in, there is
        // nothing to go into)
        crate::AppState::MainMenu | crate::AppState::Results => next.reset(),
        _ => next.set(crate::AppState::MainMenu),
    }
}

/// Whatever path ended the session (leave, host closed, host vanished, run over), this
/// runs on the frame the role flips back to Solo and clears what it left behind — so the
/// next HOST CO-OP or JOIN starts clean instead of inheriting a stale seed or slot table.
#[allow(clippy::too_many_arguments)]
fn reset_after_session(
    mut commands: Commands,
    mut mine: ResMut<MyPlayerId>,
    mut sync: ResMut<RunSync>,
    mut slots: ResMut<PeerSlots>,
    mut residency: ResMut<crate::netenemy::ClientResidency>,
    mut session: ResMut<SessionState>,
    // CLIENT: teammates' replicated entities. replicon only forgets its entity map on
    // disconnect; it never despawns, so without this a rejoin draws the old squad as ghosts.
    remote: Query<Entity, With<Remote>>,
    // HOST playing on solo: the peers' astronauts would otherwise stand there, still firing.
    peers: Query<Entity, (With<crate::player::Player>, Without<LocalPlayer>)>,
) {
    mine.0 = None;
    *sync = RunSync::default();
    *slots = PeerSlots::default();
    residency.clear();
    session.closing = None;
    session.silence = 0.0;
    for e in remote.iter().chain(peers.iter()) {
        commands.entity(e).try_despawn();
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// NETCODE NOTES — how each part came to be, what it cost to find out, and how to try it
//
// 1. TRANSPORT WIRING — DONE. Verified handshake over UDP with two live instances.
//
// 2. INPUT ROUTING — DONE. Verified: a bot-driven client walks a circle and the HOST's
//    astronaut for that player traces the same path, while the host's own astronaut sits
//    still. Repro:
//        astrobonk.exe --host --autodrop --netlog
//        astrobonk.exe --join 127.0.0.1 --autodrop --botinput --netlog
//    The shape that made this simple is `InputIntent`: hardware input and network input
//    both write the same component, so movement/physics/combat contain zero net code.
//    ORDERING TRAP (cost a debug cycle): the send system must run AFTER everything that
//    writes intent. It was ordered after the keyboard gather but not after the bot
//    harness, so it shipped an empty wish while the client moved locally — a silent
//    desync that looked exactly like a dropped-packet problem. Anything that writes
//    intent must be `.before(send_local_input)`.
//
// 2b. REMOTE PLAYER VISUALS — DONE (see remote.rs). A client draws each teammate with the
//    real astronaut rig, eased toward the replicated pose and animated by the same
//    `milo::animate` the local player uses. Verified: client draws exactly ONE rig (the
//    host's, not its own server-side copy), and its derived speed matches the host's
//    authoritative |vel_t| within 0.5% — which matters because gait amplitude is
//    speed/PLAYER_RUN_SPEED, so a wrong speed means skating feet.
//    Two derivation traps, both silent under-estimates, both cost a measurement cycle:
//      * integrate with the LOCAL surface radius (planet.surface(dir) + height), the same
//        one sphere::advance uses — not the nominal planet.radius;
//      * measure the CHORD, not angle_between: the per-frame angle is ~1e-3 rad, so
//        acos(dot) lands where dot ~ 1 - 5e-7 and f32 quantizes it toward 1.0.
//    Identity comes from an AssignPlayerId server message — replicon 0.40 exposes no
//    local-client-id API, and PlayerId alone can't answer "which one is me?" because the
//    client's predicted body and the HOST's body are both PlayerId(0).
//
// 2c. HOST-SIDE MULTI-PLAYER QUERIES — DONE (Stage 3). Was the biggest hole; see the
//    commit for the full list. Repro any regression with `--headless --coop2`.
//    HISTORICAL NOTE, kept because it explains the shape of the fix:
//    MEASURED, not theoretical: with one client joined the host reports
//    `local_players=2 player_states=2`. About thirty systems find the player with
//    `.single()`, so on a 2-player host they all return Err(MultipleEntities) and silently
//    early-return: HUD, weapon fire, pickups, interaction, level-up panels, enemy
//    targeting. Two fail even quieter — the Anubot verdict beam and Craterpillar contact
//    damage just stop dealing damage. The client is unaffected (it keeps exactly one
//    Player by design), so co-op currently LOOKS right on the joiner and is broken on the
//    host. Fix: `With<LocalPlayer>` for camera/HUD/panels, iterate for per-player sim, and
//    nearest-of-many for enemy targeting. Note apply_player_hits needs a message-shape
//    change, not a query change — PlayerHitMsg carries no victim entity. (Done: it does
//    now.)
//
// 2d. Teammates wear their own hero (NetHero, re-suited live) and tuck on slides
//    (NetTransform.sliding) — DONE. The host seats a joiner as its hero from the first
//    frame: the hero rides the netcode connect token's user data (`join_user_data`), the
//    only thing the host holds before any client message can arrive.
//    Still open: cache the rig's meshes/materials and drop
//    shadow-casting on remote flashlights (each rig allocates 8 meshes, 5 materials and a
//    shadow-casting spotlight).
//
// 2e. CLIENT PARITY — DONE: every astronaut's Comet Combo (NetComet), Mars's dust storm
//    (RunSnapMsg + per-astronaut InStorm on the host) and Beamer aim lines (hazard lane,
//    locked-target form). Session lifecycle: see "session lifecycle" above.
//    Pattern for the next one: a host-only SIM system plus an ungated VISUALS system both
//    machines run on the replicated/streamed state (aim_line_visuals, dust_storm_visuals,
//    comet_presentation). Repro:
//        headless: --coop2 --comet-peer | --coop2 --peer-hero valentina |
//                  --fast-boss --coop2 --planet mars --storm-peer
//        windowed: host  --host --autodrop --botinput --autopick --netlog --planet mars --bossnow
//                  client --join 127.0.0.1 --autodrop --botinput --autopick --netlog --hero valentina
//    and compare the two sides' NETPARITY lines.
//    §13 (P04): the host's assists ride RunSnapMsg (joiner HUD tag + token), a revive
//    rides PlayerVitals.revives, and Burrower crack decals ride the hazard lane
//    (HazardEvent::Crack). Accessibility settings are per-machine presentation and never
//    cross the wire. Repro: coop.sh with `--dev --assist` on both instances.
//    Client prediction now reconciles softly against the host's copy of us
//    (`reconcile_own_astronaut`); a proper rewind-and-replay of unacknowledged inputs is
//    still open, and is only worth it once latency beyond a LAN matters.
//
// 2f. ITEMS (P03) — the host simulates what every astronaut's §7 items DO; a joiner's
//    items reach it in PlayerBuildMsg (explicit item/grade codes). What a client must see
//    comes back on existing lanes: persistent looks on the replicated NetItemVis (ghost
//    co-pilot + its weapon, a burning trail being laid, a hover, Widow's halo, tether
//    spent, an Overheat jam, Widow's recharge), one-shots (yo-yo throw, singularity,
//    ignition, death-save) as hazard-lane events that a client turns back into the same
//    local `items::ItemFxMsg` the host's systems write — presented even behind a card
//    panel. A client snaps its own predicted body on a Tether rewind (the camera glides).
//    (A teammate's ghost co-pilot and Anti-Grav ring volleys: 2n.) Repro / evidence:
//        headless: --items new [--coop2] | --deathsave [--coop2]
//        windowed: coop.sh … --dev --items orbitalyoyo,comettail,secondastronaut,littleblackhole
//                  and compare the two sides' ITEMFX lines (a joiner's `wire=` counts events).
//
// 2g. TOMES (P05) — no tome-specific wire for the simulation: each machine folds its OWN
//    save's tomes into its own sheet, and a joiner's derived `Stats` (every tome line is a
//    stat) reach the host in PlayerBuildMsg, so the host simulates a peer's orbit, crowd,
//    night, fall, procs, skips, momentum, lifesteal, elite/Static hits and horizon calls
//    from the peer's own numbers. The host seats a peer on a TOME-FREE placeholder sheet
//    until that first build lands. What a client must see: Tome of the Horizon's call rides
//    the pickup lane (PickupEvent::Horizon, and HorizonSettle when the host withdraws it;
//    the flight itself is drawn locally by the host's own `Pickup::fly_home`), Nightfall's
//    beam rides NetItemVis.lamp. Repro: headless --tomes all [--coop2]; windowed coop.sh …
//    --dev --tomes all and compare the two sides' TOMES[...] lines (a joiner's host copy
//    shows the joiner's lines; `flights_seen` counts horizon calls that arrived).
// 2h. MOVEMENT TECHS (P06, see techs.rs) — a joiner PREDICTS its own slides, slope-boost,
//    Slam dives and Grind-Line rides from its own input (the rails are traced from the
//    terrain, so both machines hold the same `GrindLines`), and the host runs the same
//    physics on its copy from the same PlayerInputMsg (slide_held and the light ride it
//    now). What the techs DO to the world is the host's: the Slam's shockwave, the plow,
//    every blink (keyed or Boomerang Insurance), the antipode read. A blink moves the host's
//    copy of a joiner across the planet: `reconcile_own_astronaut` snaps instead of easing
//    when the copy jumps further than anyone can run, and the TechFx::Blink event (hazard
//    lane) turns the joiner's momentum the way the host turned it; the camera glides over
//    the top (`player::glide_axis`). Teammates see grinds/tucks/flashlights on NetTransform,
//    blink charge and antipode read on NetItemVis, Slam rings and blink columns as events.
//    Also fixed here: a joiner's edge intents were OR-ed in and never cleared, so one jump
//    press bounced its host-side body forever (`techs::consume_edge_intents`). And the edges
//    themselves ride PlayerInputMsg as wrapping press COUNTS re-sent in every packet
//    (`EdgePresses`), not one-packet bools: on the unreliable channel one lost packet lost
//    the press — a blink, or the air slide that arms a Slam, which the client then dove
//    alone while its host copy flew on. The host fires an edge when a count moves forward.
//    Repro: headless `--techs [--coop2] [--planet …]`; windowed
//        coop.sh 80 /tmp/x --dev --techbot --items antipodeblink,boomeranginsurance
//    and compare both sides' TECHFX lines (a joiner's `wire=` counts events from the host).
// 2i. DAY/NIGHT + WORLD GIMMICKS (P07, see daynight.rs / gimmicks.rs) — one sun: the host
//    turns it (`RunState::sun_phase`) and eats it (`sun_shrink`, Sun Shard + Cursed Δ); both
//    ride RunSnapMsg and a client dead-reckons the phase (`daynight::drift_sun`), so every
//    machine lights from, and judges night by, the same `daynight::Sun`. Night's effects on
//    the horde (speed, closer spawns) and on loot (+25% Gold) are host simulation; the
//    joiner's own Nightfall reading comes from its predicted body against the same sun.
//    Mars's thorns snag in `player_physics` from the seeded flora both machines lay, so a
//    joiner predicts its own snag. Dark Moon spore caps are host-primed; the cycle rides the
//    hazard lane (HazardEvent::Spore, the plant's index) and its fuse disc streams as a
//    Telegraph like any other; the damage is the host's. The Crawl's sites ride RunSnapMsg
//    (`crawl`), massed on locally between snapshots, and draw through the ground on both.
//    The Moon's Earthside/Farside is geometry both machines know (the Earth is fixed).
//    Repro: headless `--daynight [--coop2] [--planet …]`, `--hazards --planet mars|darkmoon
//    [--coop2]`; windowed coop.sh … --planet darkmoon --dev --staticnow and compare the
//    two sides' SKY / GIMMICK lines.
// 2j. NEW ENEMIES (P08, see bestiary.rs) — the seven §9 batch-1 kinds are ordinary crowd
//    records (kind codes 9-15). What a client cannot derive from position rides a new
//    ENEMY-STATE lane (EnemyStateMsg, 7-byte records at NET_ENEMY_STATE_HZ, only for ids
//    already resident on that client): a Trencher's cycle (so the proxy sinks under the
//    crust and throws its own ridge mounds), a Sunskimmer's altitude and dive, an Aegis
//    Drone's shield facing (it turns slower than the proxy's chase would say), a Beamer
//    Prime's leading aim. The one-shots ride the hazard lane: OwnedTelegraph (a ring that
//    dies with its proxy), CurveBolt (the Prime's railbolt), Uppercut (a joiner in the
//    launch mask throws its own predicted body up), Tracked (the beacon over a tagged
//    astronaut) and MimicSprung (the joiner drops its copy of the disguised chest — which
//    chests are Mimics is rolled with the layout, so both machines already agree).
//    Everything that hurts, and the Mimic's refund to the purse that paid, is the host's.
//    Repro: headless `--bestiary [--coop2] [--planet mars]`; windowed coop.sh … --dev
//    --enemies all and compare the joiner's `states=` count on its NETENEMY line.
// 2k. CO-OP RULES (P18, see coop.rs / duos.rs) — the §11 Tumbling Beacon, drop-in, friendly
//    physics and the co-op set-pieces are simulated by the host for every astronaut. What a
//    joiner must see: PlayerVitals carries down / claimed / Static Meter / revive progress /
//    Hero's Adrenaline / friendly chill / drop-in grace and level (its own are adopted into its
//    sheet, so its prediction rolls a Beacon, runs with the adrenaline and slows in a chill
//    like the host's copy); RunSnapMsg carries STATIC CASCADE's charge and the squad tally;
//    the hazard lane carries the one-shots (HazardEvent::Revived / Shove / Cascade / Duo /
//    DropIn -> coop::CoopFxMsg, one presentation path). A Shove names its target, and that
//    joiner applies the same impulse to its predicted body. A drop-in is decided on the seat
//    (`coop::drop_in_level`), rides the peer's first vitals, and the joiner levels its own
//    sheet up to it (its cards, its screen); while its player is idle the joiner's machine
//    steers it (`coop::autopilot_local`) and, behind a panel, the host does
//    (`coop::autopilot_peers`). Repro:
//        headless: --revive --coop2 | --cascade --coop2 | --duos --coop2 | --dropin | --coop4
//        windowed: HOST_ARGS="--dev --downpeer" coop.sh 100 /tmp/x            (revive over the wire)
//                  CLIENTS=3 coop.sh 90 /tmp/x                                  (a squad of four)
//                  JOIN_DELAY=40 CLIENT_BOT=0 coop.sh 100 /tmp/x                (drop-in + autopilot)
//                  HOST_ARGS="--splitsquad" coop.sh 80 /tmp/x --dev --give stormcore (STATIC CASCADE)
//    and compare both sides' COOP lines (a joiner's `fx_seen` counts the one-shots it got).
//
// 2l. GUESTS (P14, see interact.rs / guests.rs) — a joiner can use everything. The layout is
//    seeded, so both machines number the same things the same way (`interact::Thing`), and what
//    a thing does to HIM (the Shady Guy, the Moai, the microwave, the cage) needs no wire at all.
//    What the squad has between them goes up as a `UseMsg` naming the thing and the world it
//    stands in; the host resolves it exactly like its own player's (`interact::resolve_uses`:
//    the first hand counts) and answers each of the squad with a `DealMsg` (a pick of three, a
//    card out of somebody's chest, the news of somebody's greed), out of which each machine
//    makes its own man's cards, from his own sheet. He pays out of his own purse when he takes,
//    not when he is heard. What is used up rides RunSnapMsg (`interact::Left`: a bit per thing,
//    a bit per pot, a byte per ring; sent within 50 ms of a change), so a lost or late word, or
//    a joiner at minute eight, ends up in the same world: `guests::settle_up` only ever takes
//    away. A run also ENDS on every machine (`receive_run_over`): the farewell, the results, and
//    his pay out of the squad's tally (`ScoreRec`) since he came (`RunState::since`).
//    Repro: headless `--guests [--coop2]`; windowed
//        HOST_ARGS="--dev --wayout 60" coop.sh 100 /tmp/x --dev --errands --levelupnow
//    and compare the two sides' USE / SHARE lines and their `inter` checksums.
//
// 2m. WHAT A JOINER FEELS (P14) — his own blows are foreseen on his machine, off his own sheet,
//    the moment they land on HIS screen (`combat::foresee_hits`: the numbers, the crit, the
//    star, the white; what the host's Aegis, Warden or broad daylight stops is stopped here
//    too), and the host's word of the same blow a moment later is not shown twice
//    (`NetEnemy::told`). What lands on HIM is counted (`PlayerVitals::blows`, `dodges`), so none
//    is missed between two packets. A blow on the ground shakes his ground as well
//    (`HazardEvent::Telegraph::bites` -> `enemies::Thud`). Whatever happens to the world, and
//    not to one man, is said to `messages::Everybody` and to nobody else.
//
// 2n. A TEAMMATE'S WEAPONS (see echo.rs) — no shot is streamed. A joiner is told what each
//    teammate carries (`NetWeaponVis`: weapons, levels, and what his sheet makes of them) and
//    how often each of it has gone off (`NetVolleys`, a wrapping count per slot, one for FULL
//    DISCHARGE's nova and one for the ghost), and out of that his machine keeps an `Echo` on
//    every teammate's body: a stand-in sheet that the ordinary firing code fires, whenever the
//    count goes up. So everything that comes of a weapon (projectiles, beams, drones, yo-yos,
//    discs, swings, the sounds) is drawn by the code that draws it for its owner, and a new
//    weapon needs nothing here. The host decides what is hit, as ever: an echo's hit is a star.
//    Whoever looks up the owner of a shot asks `echo::Sheets`, never `Player` alone.
//    Repro: windowed
//        HOST_ARGS="--dev --give rocketpod,cosmonautsbell,ricochetdisc" coop.sh 90 /tmp/x
//    and compare the two sides' VOLLEYS lines: p0's counts go up together.
//
// 2o. BOSSES (see bosses.rs, bosses/wire.rs) — twenty times a second, the whole of what every one
//    of them is at (`BossRec` is a `Fight` and a place: which fight, which step of which move,
//    how far into it, whom it is meant for), and the parts of it that stand somewhere of their
//    own (`PartRec`: the choir, the shafts). In between a joiner runs its clock on, and all that
//    is painted, posed, heard and felt of a boss is worked out from there by the code the host
//    runs. Bosses are never culled. What takes hold of a body does it on the host to all of them
//    and on a joiner's machine to his own, from the same fight: the ground letting go
//    (`cosmonaut::fall`), the way through the planet (`prospector::ride`). A blow that throws is
//    a `CoopFx::Shove`, like any other. A hand on the telephone, or on the Cosmonaut's, is a
//    `UseMsg` (things 32 and 33: `party_line::PHONE`, `cosmonaut::ANSWER`), and what comes of
//    it is a step of the fight, which everybody is sent anyway.
//    Repro: `--boss NAME [--phase N]` with `--dev`, both sides `--netlog`: BOSS LOG lines.
//
// 3. ENEMY STREAMING — DONE (see netenemy.rs): compact quantized records with interest
//    management, the near band at full rate, the far one in turns. An enemy's description is
//    told again every twenty snapshots (`NET_ENEMY_RETELL`), so a lost one heals.
//
// 4. CO-OP RULES: shared XP grant on gem pickup, per-player gold, and (P18, 2k) revives
//    (the Tumbling Beacon), enemy scaling by player count, drop-in, friendly physics.
//
// STILL OPEN: rewind-and-replay of unacknowledged input, once there is more than a LAN between
//    two players (2e).
// ─────────────────────────────────────────────────────────────────────────────
