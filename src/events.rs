//! The sky does something (docs/ACT_TWO.md §1). Twice in every stage the world puts on a scene of
//! its own, fifteen to thirty seconds long, that changes what he does with his feet.
//!
//! **A row in [`ROWS`] is an event**: whose world it belongs to, the line across the helmet, how
//! long before it can hurt, how long it lasts and how long the last of it takes to go. What each
//! of them does is a module of its own (`eclipse`, `stars`, `devils`, `bloom`, `whiteout`); the
//! oldest, Mars's dust storm, lives on in `events_world`, and is a row like the others.
//!
//! **When** is a [`Programme`], drawn up as a stage begins out of the run's seed and nothing else:
//! one event in each of the two windows of the clock, in an order the seed decides, each of them
//! whole inside its window, and never while a stage boss is alive. (If one is called early, what is
//! on takes its bow: [`Event::bow_out`].) A window that has gone by is gone: nothing is made up for.
//!
//! **Who knows what.** What is on is one small record, [`On`]: which, how old, its own seed, where
//! the squad stood when it began, and the blow that set it off, if it needs one. The host decides
//! it, it rides in `net::RunSnapMsg`, and every machine ages it for itself. Whatever can be worked
//! out from it is worked out on every machine alike ([`On::roll`]: which star falls where, where the
//! devils walk, how far the wave has got), so two screens show the same event in the same places
//! without another word on the wire. What depends on where a player has got to since is the
//! host's, and goes as an [`EventFx`].
//!
//! `--event <name>` (with `--dev`, or headless) begins one three seconds after every landing on a
//! world that has it.

pub mod bloom;
pub mod devils;
pub mod ears;
pub mod eclipse;
pub mod gaze;
pub mod stars;
pub mod storm;
pub mod whiteout;
pub mod witness;

use crate::config::STAGE_SECONDS;
use crate::content::planets::PlanetKind;
use crate::enemies::{Enemy, Stunned};
use crate::messages::Everybody;
use crate::planet::CurrentPlanet;
use crate::player::{InputIntent, Player};
use crate::run::{PlayerState, RunState};
use crate::sphere;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

// ─── the table ──────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EventKind {
    Eclipse,
    Stars,
    Storm,
    Devils,
    Bloom,
    Whiteout,
}

pub struct Row {
    pub kind: EventKind,
    pub world: PlanetKind,
    /// `--event <flag>`.
    pub flag: &'static str,
    /// The line across every helmet as it begins.
    pub says: &'static str,
    /// ...and another, at this second of it, if there is something to be done and that is when. It is said
    /// at once or not at all (`ui::radio`).
    pub then: Option<(f32, &'static str)>,
    /// Seconds in which it can be seen coming and hurts nobody.
    pub warn: f32,
    /// From the first sign of it to the last, those included.
    pub secs: f32,
    /// How much of its end is only the leaving.
    pub out: f32,
    /// When Dot has something to say about it (`voice`, whose moment has the flag's name). As it
    /// begins, mostly; what there are no words for is over by then.
    pub dot: f32,
}

/// Each world's, in the order they were written. (The kind's place in here is its wire code:
/// new ones go at the end.)
pub const ROWS: [Row; 6] = [
    Row {
        kind: EventKind::Eclipse,
        world: PlanetKind::Moon,
        flag: "eclipse",
        says: "ECLIPSE",
        // (as they stop, and not while they still bite)
        then: Some((eclipse::LOOK_UP.0 - 0.15, "THEY ALL LOOK UP. HIT THEM NOW.")),
        warn: 2.0,
        secs: 24.0,
        out: eclipse::DAWN,
        dot: 7.4,
    },
    Row {
        kind: EventKind::Stars,
        world: PlanetKind::Moon,
        flag: "stars",
        says: "FALLING STARS: MIND THE RINGS. KEEP WHAT LANDS.",
        then: None,
        warn: 2.0,
        secs: 20.0,
        out: 1.6,
        dot: 0.8,
    },
    Row {
        kind: EventKind::Storm,
        world: PlanetKind::Mars,
        flag: "storm",
        says: "DUST STORM: INSIDE IT NOBODY CAN AIM AT YOU.",
        then: None,
        warn: 2.0,
        secs: 28.0,
        out: 1.5,
        dot: 2.6,
    },
    Row {
        kind: EventKind::Devils,
        world: PlanetKind::Mars,
        flag: "devils",
        says: "DUST DEVILS: RIDE ONE UP. SLAM FROM UP THERE.",
        then: None,
        warn: 2.0,
        secs: 25.0,
        out: 1.8,
        dot: 2.6,
    },
    Row {
        kind: EventKind::Bloom,
        world: PlanetKind::DarkMoon,
        flag: "bloom",
        says: "SPORE BLOOM: HIT ONE CAP AND THEY ALL GO OFF.",
        then: None,
        warn: 2.0,
        secs: 26.0,
        out: 1.6,
        // (she says not to touch one, so she had better say it before he has)
        dot: 0.3,
    },
    Row {
        kind: EventKind::Whiteout,
        world: PlanetKind::DarkMoon,
        flag: "whiteout",
        // (the one that explains nothing)
        says: "WHITEOUT",
        then: None,
        warn: 2.0,
        secs: 16.0,
        out: 2.6,
        dot: 10.6,
    },
];

impl EventKind {
    pub fn row(self) -> &'static Row {
        &ROWS[self as usize]
    }

    /// How much of the stage's clock it takes.
    pub fn on_the_clock(self) -> f32 {
        let secs = self.row().secs;
        if self == EventKind::Whiteout { whiteout::on_the_clock(secs) } else { secs }
    }

    fn from_code(code: u8) -> Option<Self> {
        ROWS.get(code as usize).map(|r| r.kind)
    }
}

/// The two stretches of the clock an event may be on in, as shares of the stage's length still to
/// go: 8:20 to 7:20 and 5:00 to 2:40 of a ten-minute stage.
const WINDOWS: [(f32, f32); 2] = [(500.0 / 600.0, 440.0 / 600.0), (300.0 / 600.0, 160.0 / 600.0)];
/// It is over so long before one of the small bosses comes, seconds.
const CLEAR: f32 = 15.0;

/// The same in seconds, for a stage of this `length`: clear of the landing, of whichever small boss comes
/// next, and of the big one.
///
/// (Those come at 7:00 and at 2:00 however long the stage is, `config::MINIBOSS_MARKS`. In the nine
/// minutes of a second stage one of them would have walked right into the middle of the first event: that
/// window lies earlier than its share, as a whole.)
pub fn windows(length: f32) -> [(f32, f32); 2] {
    WINDOWS.map(|(from, to)| {
        let (from, to) = (from * length, to * length);
        let into = crate::config::MINIBOSS_MARKS.into_iter().find(|mark| to < *mark && *mark < from);
        let earlier = into.map_or(0.0, |mark| mark + CLEAR - to);
        (from + earlier, to + earlier)
    })
}

/// `--event`: seconds from the landing to the one that was asked for (`--at SECS`: later).
fn forced_after() -> f32 {
    static AFTER: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *AFTER.get_or_init(|| {
        let args: Vec<String> = std::env::args().collect();
        args.iter().position(|a| a == "--at").and_then(|i| args.get(i + 1)?.parse().ok()).unwrap_or(3.0)
    })
}

/// How long a stage's clock runs.
pub fn stage_length(stage: usize) -> f32 {
    STAGE_SECONDS[stage.min(STAGE_SECONDS.len() - 1)]
}

// ─── dice ───────────────────────────────────────────────────────────────────

/// A well-stirred number from any number (splitmix64).
fn stir(z: u64) -> u64 {
    let z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Throw number `i` of the dice called `what`, 0..1: the same on every machine, and in any order.
/// (Nothing here draws from `run::GameRng`: that one belongs to the lay of the land.)
pub fn roll(seed: u32, i: u32, what: u32) -> f32 {
    let z = stir(u64::from(seed) << 32 | u64::from(i) << 8 | u64::from(what));
    (z >> 40) as f32 / (1u64 << 24) as f32
}

/// The part of `v` that goes along the ground at `up`, one metre long; or nothing.
pub fn level(v: Vec3, up: Vec3) -> Vec3 {
    (v - up * v.dot(up)).normalize_or_zero()
}

// ─── curves ─────────────────────────────────────────────────────────────────

/// 0 before `from`, 1 after `to`, and no corner anywhere.
pub fn ramp(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A smooth line through `keys` (x, y), flat at both ends.
pub fn along(keys: &[(f32, f32)], x: f32) -> f32 {
    let n = keys.len();
    if x <= keys[0].0 {
        return keys[0].1;
    }
    if x >= keys[n - 1].0 {
        return keys[n - 1].1;
    }
    let i = (1..n).find(|&i| x <= keys[i].0).unwrap_or(n - 1);
    let slope = |i: usize| if i == 0 || i == n - 1 { 0.0 } else { (keys[i + 1].1 - keys[i - 1].1) / (keys[i + 1].0 - keys[i - 1].0) };
    let ((x0, y0), (x1, y1)) = (keys[i - 1], keys[i]);
    let h = x1 - x0;
    let t = (x - x0) / h;
    let (t2, t3) = (t * t, t * t * t);
    y0 * (2.0 * t3 - 3.0 * t2 + 1.0) + slope(i - 1) * h * (t3 - 2.0 * t2 + t) + y1 * (3.0 * t2 - 2.0 * t3) + slope(i) * h * (t3 - t2)
}

// ─── when ───────────────────────────────────────────────────────────────────

/// One of a stage's two.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slot {
    kind: EventKind,
    /// What the clock says when it begins, and the last second at which it can still begin and be
    /// over before its window shuts.
    at: f32,
    last: f32,
    gone: bool,
}

/// What is on tonight, and when.
#[derive(Clone, Debug, Default, PartialEq)]
struct Programme {
    slots: Vec<Slot>,
}

impl Programme {
    fn draw(run_seed: u64, stage: usize, length: f32, world: PlanetKind) -> Self {
        let mut rows: Vec<&Row> = ROWS.iter().filter(|r| r.world == world).collect();
        let mut dice = stir(run_seed ^ stir(0x5E7_0F_E7E75 + stage as u64));
        let mut throw = || {
            dice = stir(dice);
            (dice >> 40) as f32 / (1u64 << 24) as f32
        };
        // (a shuffle: with two of them it is the toss of a coin)
        for i in (1..rows.len()).rev() {
            rows.swap(i, (throw() * (i + 1) as f32) as usize % (i + 1));
        }
        let slots = windows(length)
            .into_iter()
            .zip(rows.iter().cycle())
            .map(|((from, to), row)| {
                // (a second's grace at the end of it, so that no frame can be long enough to miss it)
                let last = to + row.secs;
                Slot { kind: row.kind, at: last + 1.0 + (from - last - 1.0).max(0.0) * throw(), last, gone: false }
            })
            .collect();
        Self { slots }
    }

    /// The clock says `left`: is it time for one?
    fn due(&mut self, left: f32, boss: bool) -> Option<EventKind> {
        for s in self.slots.iter_mut().filter(|s| !s.gone) {
            if left < s.last {
                s.gone = true;
            } else if left <= s.at && !boss {
                s.gone = true;
                return Some(s.kind);
            }
        }
        None
    }
}

// ─── what is on ─────────────────────────────────────────────────────────────

/// What is on: all that a machine has to know to put on the same scene as every other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct On {
    pub kind: EventKind,
    /// Seconds since the first sign of it.
    pub age: f32,
    pub seed: u32,
    /// Where the squad stood when it began.
    pub at: Vec3,
    /// Which way is up on its map, level at `at`: where the first of them was looking, so that what
    /// comes over the horizon comes where somebody sees it. Laid down once: nothing that is worked
    /// out from it jumps when `at` moves.
    pub north: Vec3,
    /// Something that has happened to it since: where, and at what age. The blow that set it off,
    /// for one that waits for a blow (`bloom`); where it is going, for one that goes after them
    /// (`devils`).
    pub cue: Option<(Vec3, f32)>,
}

impl On {
    pub fn row(&self) -> &'static Row {
        self.kind.row()
    }

    /// How long this one is. (As its row says; but a bloom is over when the wave is home, and that
    /// depends on how soon somebody dared.)
    pub fn secs(&self) -> f32 {
        let row = self.row().secs;
        if self.kind == EventKind::Bloom { row.min(bloom::over(self)) } else { row }
    }

    /// Seconds still to go.
    pub fn left(&self) -> f32 {
        self.secs() - self.age
    }

    /// It has begun to hurt, and has not begun to leave.
    pub fn at_work(&self) -> bool {
        self.age >= self.row().warn && self.left() > self.row().out
    }

    /// See [`roll`].
    pub fn roll(&self, i: u32, what: u32) -> f32 {
        roll(self.seed, i, what)
    }

    pub fn roll_in(&self, i: u32, what: u32, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.roll(i, what)
    }
}

/// Which event is on, on this machine; on the host also which are to come.
#[derive(Resource, Default)]
pub struct Event {
    now: Option<On>,
    /// Counted up at everything a joiner should not have to wait a quarter of a second for.
    pub news: u8,
    /// The stage all this is about, and how long he has stood on it.
    stage: Option<(u64, usize)>,
    landed: f32,
    programme: Programme,
    asked: bool,
}

impl Event {
    /// What is on, whatever it is.
    pub fn now(&self) -> Option<&On> {
        self.now.as_ref()
    }

    /// This one, if it is the one that is on.
    pub fn on(&self, kind: EventKind) -> Option<&On> {
        self.now.as_ref().filter(|o| o.kind == kind)
    }

    /// Nobody of the horde moves or bites just now: they have something to look at.
    pub fn spellbound(&self) -> bool {
        self.now.as_ref().is_some_and(|o| match o.kind {
            EventKind::Eclipse => eclipse::spellbound(o.age),
            EventKind::Whiteout => whiteout::spellbound(o.age),
            _ => false,
        })
    }

    /// ...and until the last of them has let go of it: whoever is held for it is anything but dizzy
    /// (`horde::act`), and he is held for a moment longer than it lasts.
    pub fn awed(&self) -> bool {
        self.now.as_ref().is_some_and(|o| match o.kind {
            EventKind::Eclipse => eclipse::spellbound(o.age) || eclipse::spellbound(o.age - 2.0 * HOLD),
            EventKind::Whiteout => whiteout::spellbound(o.age) || whiteout::spellbound(o.age - 2.0 * HOLD),
            _ => false,
        })
    }

    /// Whoever has something to say about anything else keeps it to himself, or says it later (`voice`): so
    /// what there is to say about THIS is said when it should be, and while they walk past in the snow
    /// nothing is said at all. The name of what may be said, and whether nothing else can be so important.
    pub fn listen(&self) -> Option<(&'static str, bool)> {
        let o = self.now.as_ref()?;
        let from = if o.kind == EventKind::Eclipse && o.age > eclipse::DIAMOND { eclipse::DIAMOND } else { 0.0 };
        let until = if from > 0.0 { eclipse::DIAMOND + 2.0 } else { o.row().dot + 0.5 };
        (from..until).contains(&o.age).then(|| (o.row().flag, whiteout::hold_your_tongue(o)))
    }

    /// Nor does anybody shoot at them, nor is anything said, or written across the picture: the silence is
    /// the one the Cosmonaut asks for, and whatever stops for him stops here (`bosses::Hush`).
    pub fn truce(&self) -> bool {
        self.now.as_ref().is_some_and(|o| o.kind == EventKind::Whiteout && whiteout::spellbound(o.age))
    }

    /// How far the band puts its instruments down for it, 0..1 (`music::Scene`): there is nothing as
    /// loud as the moment a sky full of brass stops.
    pub fn still(&self) -> f32 {
        self.now.as_ref().map_or(0.0, |o| match o.kind {
            EventKind::Eclipse => eclipse::still(o.age),
            EventKind::Bloom => bloom::still(o),
            EventKind::Whiteout => whiteout::still(o.age),
            _ => 0.0,
        })
    }

    pub fn begin(&mut self, kind: EventKind, seed: u32, at: Vec3, looks: Vec3) {
        let north = Some(level(looks, at)).filter(|n| *n != Vec3::ZERO).unwrap_or_else(|| sphere::tangent_frame(at).0);
        self.now = Some(On { kind, age: 0.0, seed, at, north, cue: None });
        self.news = self.news.wrapping_add(1);
    }

    /// HOST: `dir` was struck and that sets it off.
    pub fn set_off(&mut self, dir: Vec3) {
        if let Some(o) = self.now.as_mut().filter(|o| o.cue.is_none()) {
            o.cue = Some((dir, o.age));
            self.news = self.news.wrapping_add(1);
        }
    }

    /// HOST: it is at `from` now, and going to `to`.
    pub fn head_for(&mut self, from: Vec3, to: Vec3) {
        if let Some(o) = &mut self.now {
            (o.at, o.cue) = (from, Some((to, o.age)));
            self.news = self.news.wrapping_add(1);
        }
    }

    /// Something bigger is here: whatever is on goes straight to its own ending.
    fn bow_out(&mut self) {
        if let Some(o) = self.now.as_mut().filter(|o| o.left() > o.row().out) {
            o.age = o.secs() - o.row().out;
            self.news = self.news.wrapping_add(1);
        }
    }

    /// Every machine: time goes by.
    fn age(&mut self, dt: f32) {
        self.landed += dt;
        if let Some(o) = &mut self.now {
            o.age += dt;
            if o.left() <= 0.0 {
                self.now = None;
                self.news = self.news.wrapping_add(1);
            }
        }
    }

    /// HOST: what begins now, if anything does. Without a world round it, so that the self-check
    /// can turn two hundred stages' clocks with it.
    fn next(&mut self, left: f32, boss: bool, asked: Option<EventKind>) -> Option<EventKind> {
        if boss {
            self.bow_out();
        }
        if self.now.is_some() {
            return None;
        }
        if let Some(kind) = asked.filter(|_| !self.asked && self.landed >= forced_after() && !boss) {
            self.asked = true;
            return Some(kind);
        }
        self.programme.due(left, boss)
    }

    /// Another world, another programme.
    fn arrive(&mut self, run_seed: u64, stage: usize, world: PlanetKind) {
        *self = Self {
            news: self.news.wrapping_add(1),
            stage: Some((run_seed, stage)),
            programme: Programme::draw(run_seed, stage, stage_length(stage), world),
            ..default()
        };
    }

    // ---- the wire

    pub fn to_wire(&self) -> Option<EventRec> {
        self.now.map(|o| EventRec {
            kind: o.kind as u8,
            age: o.age,
            seed: o.seed,
            at: o.at.to_array(),
            north: o.north.to_array(),
            cue: o.cue.map(|(dir, age)| (dir.to_array(), age)),
        })
    }

    /// CLIENT: the host says what is on. Ours is as old as his but for the way here, so it is
    /// eased to his age and only put there if it is well out.
    pub fn adopt(&mut self, stage: (u64, usize), rec: Option<EventRec>) {
        if self.stage != Some(stage) {
            *self = Self { stage: Some(stage), ..default() };
        }
        let heard = rec.and_then(|r| Some((EventKind::from_code(r.kind)?, r))).filter(|(kind, r)| r.age < kind.row().secs);
        let Some((kind, r)) = heard else {
            self.now = None;
            return;
        };
        let cue = r.cue.map(|(dir, age)| (Vec3::from(dir), age));
        match &mut self.now {
            Some(o) if (o.kind, o.seed) == (kind, r.seed) => {
                let off = r.age - o.age;
                o.age += if off.abs() > 0.3 { off } else { off * 0.2 };
                (o.at, o.cue) = (Vec3::from(r.at), cue);
            }
            now => *now = Some(On { kind, age: r.age, seed: r.seed, at: Vec3::from(r.at), north: Vec3::from(r.north), cue }),
        }
    }
}

/// An [`On`] as `net::RunSnapMsg` carries it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub struct EventRec {
    /// The kind's place in [`ROWS`].
    pub kind: u8,
    pub age: f32,
    pub seed: u32,
    pub at: [f32; 3],
    pub north: [f32; 3],
    pub cue: Option<([f32; 3], f32)>,
}

/// The part of an event that hangs on where somebody has got to since it began: the host
/// decides it, and it goes to every machine on the hazard lane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EventFx {
    /// A star has been sent down on `dir`, to be there in `secs`.
    Star { dir: Vec3, secs: f32, big: bool },
    /// Devil `who` has thrown astronaut `owner` (his `PlayerId`) into the air.
    Tossed { owner: u8, who: u8, dir: Vec3 },
}

#[derive(Message, Clone, Copy, Debug)]
pub struct EventFxMsg {
    pub fx: EventFx,
    /// It came off the wire, and must not go back on.
    pub from_wire: bool,
}

/// How far a scene has gone since somebody last looked, for whatever happens once at a certain
/// second of it. Whoever comes in half way through has missed what is over.
#[derive(Default, Clone, Copy)]
pub struct Beats {
    seed: Option<u32>,
    from: f32,
    to: f32,
}

impl Beats {
    pub fn look(&mut self, on: &On) {
        /// Longer than any frame: the scene has been cut short (`Event::bow_out`), or the host's
        /// word came late. What it has jumped over never happened; what it has landed on does.
        const CUT: f32 = 1.0;
        let fresh = self.seed != Some(on.seed);
        let cut = !fresh && on.age - self.to > CUT;
        self.from = if cut { on.age - 0.1 } else if !fresh { self.to } else if on.age < 1.0 { -1.0 } else { on.age };
        (self.seed, self.to) = (Some(on.seed), on.age.max(self.from));
    }

    /// `at` has gone by since the last look.
    pub fn passed(&self, at: f32) -> bool {
        self.from < at && at <= self.to
    }
}

// ─── the systems ────────────────────────────────────────────────────────────

/// Both apps. (What needs a renderer is in [`EventLooksPlugin`].)
pub struct EventsPlugin;

impl Plugin for EventsPlugin {
    fn build(&self, app: &mut App) {
        use crate::AppState::InRun;
        app.init_resource::<Event>()
            .add_message::<EventFxMsg>()
            .add_systems(OnEnter(InRun), clear)
            .add_systems(OnExit(InRun), clear)
            .add_systems(
                Update,
                (tick, conduct.run_if(crate::net::is_simulating), eclipse::cast_shade)
                    .chain()
                    .before(crate::player::player_physics)
                    .run_if(in_state(InRun).and(crate::world_live)),
            )
            .add_systems(
                Update,
                hold_everyone
                    .after(conduct)
                    .before(crate::enemies::enemy_move)
                    .run_if(crate::net::is_simulating)
                    .run_if(in_state(InRun).and(crate::world_live)),
            );
        ears::register(app);
        stars::register(app);
        devils::register(app);
        bloom::register(app);
        whiteout::register(app);
    }
}

/// The game with a window.
pub struct EventLooksPlugin;

impl Plugin for EventLooksPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Air>().add_systems(Update, breathe.after(tick).before(crate::daynight::apply_sky));
        eclipse::register_looks(app);
        stars::register_looks(app);
        storm::register_looks(app);
        devils::register_looks(app);
        bloom::register_looks(app);
        whiteout::register_looks(app);
        witness::register(app);
        app.add_systems(
            Update,
            ((gaze::they_look_for_him, gaze::everybody_looks).chain().after(crate::horde::act), gaze::he_looks_too.after(crate::milo::animate))
                .run_if(in_state(crate::AppState::InRun).and(resource_exists::<CurrentPlanet>)),
        );
    }
}

/// What an event does to the light and the air of the place. (An eclipse has a stage of its own,
/// [`eclipse::Show`].) Neutral while there is none, and both `daynight` and `sky` draw what they
/// always did.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct Air {
    /// What there is of the sun's own light, 0..1.
    pub sun: f32,
    /// The light that comes from everywhere: so many times as much of it, and what share of it is
    /// in this colour (linear).
    pub light: f32,
    pub tint: Vec3,
    pub share: f32,
    /// The colour of the air over the ground, as the screen should show it, and how much of it.
    pub veil: Vec4,
    /// How far everything that looks down from up there has shut its eyes.
    pub shut: f32,
}

impl Default for Air {
    fn default() -> Self {
        Self { sun: 1.0, light: 1.0, tint: Vec3::ONE, share: 0.0, veil: Vec4::ZERO, shut: 0.0 }
    }
}

/// The last word on the air, once a frame: whoever is on says it.
fn breathe(event: Res<Event>, planet: Option<Res<CurrentPlanet>>, mut air: ResMut<Air>) {
    let want = match (event.now(), planet) {
        (Some(on), Some(planet)) => match on.kind {
            EventKind::Stars => stars::air(on),
            EventKind::Bloom => bloom::looks::air(on, planet.radius),
            EventKind::Whiteout => whiteout::air(on),
            EventKind::Storm => crate::events_world::air(on),
            EventKind::Devils => devils::air(on),
            EventKind::Eclipse => Air::default(),
        },
        _ => Air::default(),
    };
    air.set_if_neq(want);
}

/// Where somebody's lens looks, over the ground. (A bot that has none looks where it goes.)
pub fn looks(p: &Player, i: &InputIntent) -> Vec3 {
    [i.forward, p.facing].into_iter().map(|v| level(v, p.dir)).find(|v| *v != Vec3::ZERO).unwrap_or_else(|| sphere::tangent_frame(p.dir).0)
}

/// Every way out of a run, and into one.
fn clear(mut event: ResMut<Event>) {
    *event = Event { news: event.news.wrapping_add(1), ..default() };
}

/// Every machine: what is on gets older, and does not follow him to another world.
fn tick(time: Res<Time>, run: Res<RunState>, planet: Option<Res<CurrentPlanet>>, mut event: ResMut<Event>) {
    let Some(planet) = planet else { return };
    if event.stage != Some((run.run_seed, run.stage)) {
        event.arrive(run.run_seed, run.stage, planet.kind);
    }
    event.age(time.delta_secs());
}

/// HOST: what begins now, and where the squad is as it does.
#[allow(clippy::too_many_arguments)]
fn conduct(
    time: Res<Time>,
    run: Res<RunState>,
    planet: Res<CurrentPlanet>,
    hush: Res<crate::bosses::Hush>,
    mut event: ResMut<Event>,
    squad: Query<(&Player, &PlayerState, &InputIntent)>,
    mut everybody: MessageWriter<Everybody>,
    (mut quiet, mut beats): (Local<f32>, Local<Beats>),
) {
    if let Some((on, (at, line))) = event.now.as_ref().and_then(|on| Some((on, on.row().then?))) {
        beats.look(on);
        if beats.passed(at) {
            everybody.write(Everybody::hears(line));
        }
    }
    // (what was asked for is put on again for a witness: he may have been late, `witness`)
    *quiet = if event.now.is_some() { 0.0 } else { *quiet + time.delta_secs() };
    if *quiet > 8.0 && crate::dev_flag("--chase") {
        event.asked = false;
    }
    // (and nothing comes down out of the sky while everybody still looks after somebody who has gone up)
    let boss = run.boss_spawned && !run.boss_dead || hush.for_him();
    let left = if run.static_active { 0.0 } else { run.timer };
    let asked = forced().filter(|k| k.row().world == planet.kind);
    if asked.is_none() && rehearsal() {
        return;
    }
    let Some(mut kind) = event.next(left, boss, asked) else { return };
    // No sun, no eclipse: he has had it eaten himself. The stars fall all the same.
    if kind == EventKind::Eclipse && run.sun_shrink >= 1.0 {
        kind = EventKind::Stars;
    }
    let standing: Vec<Vec3> = squad.iter().filter(|(_, ps, _)| !ps.dead).map(|(p, ..)| p.dir).collect();
    // where they are, or one of them if they are all over the world
    let mean = standing.iter().copied().sum::<Vec3>() / standing.len().max(1) as f32;
    let at = if mean.length() > 0.6 { mean.normalize() } else { standing.first().copied().unwrap_or(Vec3::Y) };
    let seed = (stir(run.run_seed ^ (left as u64) << 20 ^ (run.stage as u64) << 50) >> 32) as u32;
    let ahead = squad.iter().find(|(_, ps, _)| !ps.dead).map_or(Vec3::ZERO, |(p, _, i)| looks(p, i));
    event.begin(kind, seed, at, ahead);
    info!("EVENT {:?} at {left:.0} s on the clock, seed {seed:08x}", kind);
    everybody.write(Everybody::hears(kind.row().says));
}

/// They are held for so long at a time: a breath longer than a frame, so that it wears off by itself when the
/// moment is over.
const HOLD: f32 = 0.12;

/// HOST: while there is something to look at, nobody of the horde moves, bites, shoots or slams.
/// They are held the way a Whoopee holds them (`enemies::Stunned`), which every one of them
/// already knows how to be, the bosses too; a pot has nothing to look with.
#[allow(clippy::type_complexity)]
fn hold_everyone(mut commands: Commands, event: Res<Event>, mut q: Query<(Entity, Option<&mut Stunned>), (With<Enemy>, Without<crate::interact::Pot>)>) {
    if !event.spellbound() {
        return;
    }
    for (e, stunned) in &mut q {
        match stunned {
            Some(mut s) => s.secs = s.secs.max(HOLD),
            None => {
                commands.entity(e).try_insert(Stunned { secs: HOLD });
            }
        }
    }
}

// ─── asked for ──────────────────────────────────────────────────────────────

/// Two of the staged tests are still at it when the first window opens, and what they look at is what
/// somebody does when nobody disturbs him: an eclipse holds everybody for two seconds of the six
/// in which three Wisps have to get round him. So those two have the world to themselves.
fn rehearsal() -> bool {
    static YES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *YES.get_or_init(|| {
        let asked = |f: &str| std::env::args().any(|a| a == f);
        asked("--headless") && (asked("--techs") || asked("--bestiary"))
    })
}

/// `--event <name>`, if it was passed and counts here: which one. An unknown name ends the
/// program with the list, before anything is built.
pub fn forced() -> Option<EventKind> {
    static ASKED: std::sync::OnceLock<Option<EventKind>> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| {
        let args: Vec<String> = std::env::args().collect();
        let at = args.iter().position(|a| a == "--event")?;
        if !(crate::dev_mode() || args.iter().any(|a| a == "--headless")) {
            return None;
        }
        let name = args.get(at + 1).map_or("", |s| s);
        let row = ROWS.iter().find(|r| r.flag == name).unwrap_or_else(|| {
            let list: Vec<&str> = ROWS.iter().map(|r| r.flag).collect();
            eprintln!("--event {name}: there is no such event. There are: {}", list.join(", "));
            std::process::exit(2)
        });
        let world = args.iter().position(|a| a == "--planet").and_then(|p| args.get(p + 1));
        let there = [("mars", PlanetKind::Mars), ("darkmoon", PlanetKind::DarkMoon), ("moon", PlanetKind::Moon)];
        if let Some((name, _)) = there.iter().find(|(n, k)| world.is_some_and(|w| w == n) && *k != row.world) {
            eprintln!("--event {}: that never happens on {name}. Leave --planet out.", row.flag);
            std::process::exit(2);
        }
        Some(row.kind)
    })
}

/// The event that is called this on a command line.
pub fn named(flag: &str) -> Option<EventKind> {
    ROWS.iter().find(|r| r.flag == flag).map(|r| r.kind)
}

/// The world to land on when nobody said which: the one that has what was asked for, or that is
/// being filmed.
pub fn home_of_the_forced() -> PlanetKind {
    let args: Vec<String> = std::env::args().collect();
    let scene = args.iter().position(|a| a == "--film").and_then(|at| named(args.get(at + 1)?));
    forced().or(scene).map_or(PlanetKind::Moon, |k| k.row().world)
}

// ─── self-check ─────────────────────────────────────────────────────────────

/// Two hundred seeds, every world, long stages and short ones: two events, each whole inside its
/// window, never two at once, never beside a stage boss; and what is on when one is called early
/// is gone within its own `out`.
pub fn self_check() -> Result<(), String> {
    for (i, r) in ROWS.iter().enumerate() {
        if r.kind as usize != i {
            return Err(format!("events: {} is not where its code says", r.flag));
        }
        if r.warn < 2.0 || r.secs < r.warn + r.out || !(15.0..=30.0).contains(&r.secs) {
            return Err(format!("events: {} is no scene of 15 to 30 seconds with two of warning", r.flag));
        }
        if !(0.0..r.secs - r.out).contains(&r.dot) {
            return Err(format!("events: {} is over before anybody has a word to say about it", r.flag));
        }
        if r.then.is_some_and(|(at, line)| at < r.warn || at > r.secs - r.out || line.len() > 60) || r.says.len() > 60 || !r.says.is_ascii() {
            return Err(format!("events: {} says more than fits across a helmet", r.flag));
        }
    }
    // (a boss of any size has his entrance to himself, as long as the stages are)
    for (length, w) in crate::config::STAGE_SECONDS.into_iter().flat_map(|l| windows(l).map(|w| (l, w))) {
        let into = crate::config::MINIBOSS_MARKS.into_iter().chain([crate::config::BOSS_MARK]).any(|m| w.1 - 5.0 < m && m < w.0);
        if into || length - w.0 < 45.0 {
            return Err(format!("events: from {:.0} to {:.0} of {length:.0} s somebody is landing, or arriving", w.0, w.1));
        }
    }
    const DT: f32 = 0.1;
    for world in PlanetKind::ALL {
        let mut first: Vec<EventKind> = Vec::new();
        let mut starts: Vec<f32> = Vec::new();
        for seed in 0..200u64 {
            for length in [600.0f32, 540.0, 480.0, 360.0] {
                // (a stage of any length; and a boss who comes when he should, or is called: at a
                // moment of its own for every seed, and beaten forty seconds later)
                for called in [None, Some(length * (0.95 - 0.8 * roll(seed as u32, 7, 7)))] {
                    let rises = called.unwrap_or(crate::config::BOSS_MARK);
                    let mut e = Event { programme: Programme::draw(seed, 0, length, world), ..default() };
                    if e.programme != Programme::draw(seed, 0, length, world) {
                        return Err("events: one seed, two programmes".into());
                    }
                    let mut shows: Vec<(EventKind, f32, f32)> = Vec::new();
                    let mut with_him = 0.0f32;
                    let mut left = length;
                    while left > 0.0 {
                        let boss = left <= rises && left > rises - 40.0;
                        let was = e.now.is_some();
                        e.age(DT);
                        if let Some(kind) = e.next(left, boss, None) {
                            if was && e.now.is_some() || boss {
                                return Err(format!("events: {kind:?} begins on top of something (seed {seed}, {length} s)"));
                            }
                            e.begin(kind, seed as u32, Vec3::Y, Vec3::X);
                            shows.push((kind, left, left));
                        }
                        if e.now.is_some() {
                            if let Some(s) = shows.last_mut() {
                                s.2 = left;
                            }
                            with_him = if boss { with_him + DT } else { 0.0 };
                            if boss && with_him > ROWS.iter().map(|r| r.out).fold(0.0, f32::max) + 2.0 * DT {
                                return Err(format!("events: still on beside the boss (seed {seed}, {length} s)"));
                            }
                        }
                        left -= DT;
                    }
                    if called.is_none() {
                        if shows.len() != 2 {
                            return Err(format!("events: {} of them on seed {seed}, {world:?}, {length} s", shows.len()));
                        }
                        for (s, w) in shows.iter().zip(windows(length)) {
                            if s.1 > w.0 + DT || s.2 < w.1 - 2.0 * DT {
                                return Err(format!("events: {:?} from {:.0} to {:.0} is outside its window (seed {seed}, {length} s)", s.0, s.1, s.2));
                            }
                        }
                        if shows[0].0 == shows[1].0 {
                            return Err(format!("events: {:?} twice (seed {seed})", shows[0].0));
                        }
                        if length == 600.0 {
                            first.push(shows[0].0);
                            starts.push(shows[1].1);
                        }
                    } else if shows.len() > 2 {
                        return Err(format!("events: {} of them with an early boss (seed {seed})", shows.len()));
                    }
                }
            }
        }
        // the order is the seed's, and so is the minute
        let of_one = first.iter().filter(|k| **k == first[0]).count();
        let (lo, hi) = starts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), s| (lo.min(*s), hi.max(*s)));
        if !(60..=140).contains(&of_one) || hi - lo < 80.0 {
            return Err(format!("events: {world:?} always does the same ({of_one} of 200 alike, {:.0} s apart)", hi - lo));
        }
    }
    gaze::self_check()?;
    eclipse::self_check()?;
    stars::self_check()?;
    storm::self_check()?;
    devils::self_check()?;
    bloom::self_check()?;
    whiteout::self_check()
}
