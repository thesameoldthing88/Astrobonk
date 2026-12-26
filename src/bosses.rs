//! The big ones: minibosses and stage bosses. Who they are is a table (`content::enemies`:
//! `BossKind`), what they look like is `horde/bosses.rs` and `bosses/rig.rs`; here is what they DO.
//!
//! **One machine for all of them.** A boss is a table of [`Phase`]s, a phase is a list of
//! [`Move`]s, and a move is a warning, a strike and a rest. Which of those is on, for how long, and
//! where it is meant for is its [`Fight`]; and everything that can be seen, heard or felt of a boss
//! follows from that and from where it stands. The host runs it (`arena::run_fights`); a joiner is
//! sent it twenty times a second, runs its clock on in between (`follow_fights`), and draws the
//! same fight with the same code.
//!
//! | piece | where |
//! |---|---|
//! | the shapes that hurt: painted, dealt and dodged from one definition | `threat` |
//! | the host's half: whose turn it is, whom it lands on | `arena` |
//! | the Craterpillar: the chase, the bloom, the choir | `worm` |
//! | Judge Anubot: the verdict, the court, the sentence, and what is shade | `judge` |
//! | the Hollow Cosmonaut: the long walk, nobody there, the fall, the answer | `cosmonaut` |
//! | the two of Mars | `welcome` (the tube man), `prospector` |
//! | the two of the Dark Moon | `party_line` (the telephone), `ballerina` |
//! | the two of Pebble | `jack` (in the box), `balloon` (the dog) |
//! | THE HAND: marbles, the world held up to the light, the fist, the wave | `hand` |
//! | Craterpillar Jr. and the Rover | `small` |
//! | bodies that are put together every frame (the suit, nine metres of nylon) | `rig` |
//! | what is painted, sparks, light | `paint` |
//! | what it sounds like | `noise` |
//! | what of it a joiner is told | `wire` |
//! | the staged tests, and a pair of good feet | `probe` |
//!
//! Rules that hold for every one of them: it is seen before it is dangerous; whatever a step
//! announces comes down as that step ends, on exactly the ground that was painted; its health runs
//! down to a phase's line and no further, so nobody misses a fight; for the second and a half in
//! which it changes nothing can hurt it; and whatever it brings down on Milo it brings down on the
//! horde as well.

mod arena;
mod ballerina;
mod balloon;
mod cosmonaut;
mod furniture;
pub mod hand;
mod jack;
mod judge;
pub mod noise;
mod paint;
mod party_line;
pub mod probe;
mod prospector;
pub mod rig;
mod small;
pub mod threat;
mod welcome;
pub mod wire;
mod worm;

pub use arena::Ledger;
pub use cosmonaut::{beat, loud, Clings, Hush, Limelight, Watches};
pub use judge::*;
pub use threat::{toward, Dose, Ground, Shape, Threat};
pub use wire::code;
pub use worm::*;

use crate::config::*;
use crate::content::enemies::{minibosses, stage_boss, BossKind, EnemyKind};
use crate::content::planets::PlanetKind;
use crate::enemies::{Buried, Enemy, EnemyAssets};
use crate::horde;
use crate::messages::*;
use crate::planet::{CurrentPlanet, StageScoped};
use crate::player::Player;
use crate::run::scaling::{self, Scaling};
use crate::run::{PlayerState, RunState};
use crate::sphere;
use bevy::prelude::*;
use rand::Rng;

/// What half the game knows a boss by.
#[derive(Component)]
pub struct Boss {
    pub kind: BossKind,
    /// Which of its fights this is (`Fight::phase`).
    pub phase: u8,
}

impl Boss {
    /// There is somebody there still, and no fight in him.
    pub fn is_done(&self) -> bool {
        done(self.kind, self.phase)
    }
}

/// Those two have something to say when it is over: in his last phase nobody fights, and every hand on
/// the world is still (`cosmonaut::hush`).
pub fn done(kind: BossKind, phase: u8) -> bool {
    matches!(kind, BossKind::HollowCosmonaut | BossKind::TheHand) && phase == 3
}

/// Which stage mark a miniboss was summoned for (0 = the 7:00 spike, 1 = the 2:00 one).
/// Host-only: it decides the guaranteed chest (§3), which reaches clients via RunSnapMsg.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct MinibossSlot(pub u8);

// ─── the table ──────────────────────────────────────────────────────────────

/// Everything any of them can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Does {
    // Craterpillar Jr. and the Rover
    Follow,
    Stomp,
    Spray,
    Rush,
    // the Craterpillar
    Train,
    Charge,
    Coil,
    Bloom,
    Stuck,
    Choir,
    Alone,
    // Judge Anubot
    Verdict,
    Gavel,
    Jury,
    Objection,
    Sentence,
    // the Hollow Cosmonaut
    Walk,
    Listen,
    Call,
    Nobody,
    Fall,
    Kneel,
    Wait,
    Leave,
    // the Welcome Committee
    Slap,
    Whirl,
    Snake,
    StandUp,
    // Prospector-9
    Dig,
    ComeUp,
    Through,
    // the Party Line
    Ring,
    Lit,
    Hop,
    Surprised,
    // the Ballerina
    Dance,
    Look,
    Leap,
    Lost,
    // the Jack
    Tune,
    Jab,
    // the Balloon Dog
    Bound,
    Tail,
    Pop,
    Loose,
    // the Hand
    Creep,
    Flick,
    Drum,
    Squeeze,
    Press,
    Farewell,
}

/// One thing a boss does, start to finish: it says so, it does it, it gets its breath back.
#[derive(Clone, Copy, Debug)]
pub struct Move {
    pub does: Does,
    pub warn: f32,
    pub strike: f32,
    pub rest: f32,
}

const fn m(does: Does, warn: f32, strike: f32, rest: f32) -> Move {
    Move { does, warn, strike, rest }
}

/// What is this many seconds off as a step ends has landed.
pub(crate) const LANDS: f32 = 0.02;
/// Until something else puts an end to it.
pub const FOREVER: f32 = 1.0e6;

pub struct Phase {
    /// What goes across every helmet as it begins (nothing: it says so itself).
    pub name: &'static str,
    /// The share of its health this phase ends at.
    pub until: f32,
    /// Seconds of the change, in which nothing can hurt it and it does something worth looking at.
    pub enter: f32,
    /// It does the first `round` of these over and over. The rest it only does when something
    /// makes it (`Fight::call`).
    pub moves: &'static [Move],
    pub round: usize,
}

pub fn phases(kind: BossKind) -> &'static [Phase] {
    match kind {
        BossKind::CraterpillarJr => &small::JR,
        BossKind::RoverGoneWrong => &small::ROVER,
        BossKind::Craterpillar => &worm::PHASES,
        BossKind::Anubot => &judge::PHASES,
        BossKind::HollowCosmonaut => &cosmonaut::PHASES,
        BossKind::WelcomeCommittee => &welcome::PHASES,
        BossKind::Prospector9 => &prospector::PHASES,
        BossKind::PartyLine => &party_line::PHASES,
        BossKind::Ballerina => &ballerina::PHASES,
        BossKind::TheJack => &jack::PHASES,
        BossKind::BalloonDog => &balloon::PHASES,
        BossKind::TheHand => &hand::PHASES,
    }
}

/// The lines on its health bar: where one fight ends and the next begins.
pub fn marks(kind: BossKind) -> impl Iterator<Item = f32> {
    phases(kind).iter().map(|p| p.until).filter(|u| *u > 0.02)
}

// ─── the fight ──────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Step {
    /// Changing: nothing hurts it.
    #[default]
    Enter = 0,
    Warn = 1,
    Strike = 2,
    Rest = 3,
}

impl Step {
    pub fn from_code(c: u8) -> Self {
        [Step::Enter, Step::Warn, Step::Strike, Step::Rest][(c & 3) as usize]
    }
}

/// Everything there is to know about a boss besides where it stands and how much of it is left.
/// The whole of it goes over the wire (`net::BossRec`).
#[derive(Component, Clone, Copy, Debug)]
pub struct Fight {
    pub phase: u8,
    pub step: Step,
    /// Which of the phase's moves.
    pub at: u8,
    /// How many moves it has begun, round and round.
    pub n: u8,
    /// Seconds into this step, and since it came.
    pub t: f32,
    pub clock: f32,
    /// Where it is meant for, and where it came from (what they are is the move's to say).
    pub aim: Vec3,
    pub mark: Vec3,
    /// Which way it faces: a tangent where it stands.
    pub way: Vec3,
    /// One more number, for whoever needs one.
    pub extra: f32,
    /// ...and one more place.
    pub spot: Vec3,
    /// What its clock said when this phase began.
    pub began: f32,
    /// Whoever comes apart, or has others to do with, piece by piece: a bit for each of them, which it was
    /// last, and what the clock said then.
    pub out: u8,
    pub who: u8,
    pub when: f32,
    /// The host's own: begin the step it is in.
    fresh: bool,
}

impl Fight {
    pub fn new(dir: Vec3, way: Vec3) -> Self {
        Self {
            phase: 0,
            step: Step::Enter,
            at: 0,
            n: 0,
            t: 0.0,
            clock: 0.0,
            aim: dir,
            mark: dir,
            way,
            extra: 0.0,
            spot: Vec3::ZERO,
            began: 0.0,
            out: 0,
            who: 0,
            when: 0.0,
            fresh: true,
        }
    }

    pub fn doing(&self, kind: BossKind) -> &'static Move {
        let table = phases(kind);
        let ph = &table[(self.phase as usize).min(table.len() - 1)];
        &ph.moves[(self.at as usize).min(ph.moves.len() - 1)]
    }

    pub fn does(&self, kind: BossKind) -> Does {
        self.doing(kind).does
    }

    /// Is it at this step of this move?
    pub fn is(&self, kind: BossKind, does: Does, step: Step) -> bool {
        self.step == step && self.does(kind) == does
    }

    /// How long the step it is in lasts.
    pub fn whole(&self, kind: BossKind) -> f32 {
        let mv = self.doing(kind);
        match self.step {
            Step::Enter => phases(kind)[(self.phase as usize).min(phases(kind).len() - 1)].enter,
            Step::Warn => mv.warn,
            Step::Strike => mv.strike,
            Step::Rest => mv.rest,
        }
    }

    /// How far through that step it is, 0 to 1.
    pub fn through(&self, kind: BossKind) -> f32 {
        (self.t / self.whole(kind).max(0.001)).clamp(0.0, 1.0)
    }

    /// Seconds of it left.
    pub fn left(&self, kind: BossKind) -> f32 {
        (self.whole(kind) - self.t).max(0.0)
    }

    /// Let go of whatever it is at, and do this one of its moves now.
    pub fn call(&mut self, at: u8) {
        (self.at, self.step, self.t, self.fresh) = (at, Step::Warn, 0.0, true);
        self.n = self.n.wrapping_add(1);
    }

    pub fn enter(&mut self, phase: u8) {
        (self.phase, self.step, self.at, self.t, self.fresh) = (phase, Step::Enter, 0, 0.0, true);
        self.began = self.clock;
        self.n = self.n.wrapping_add(1);
    }

    /// The next step after this one.
    fn go_on(&mut self, kind: BossKind) {
        let ph = &phases(kind)[self.phase as usize];
        self.step = match self.step {
            Step::Enter => Step::Warn,
            Step::Warn => Step::Strike,
            Step::Strike => Step::Rest,
            Step::Rest => {
                self.at = if (self.at as usize) + 1 < ph.round { self.at + 1 } else { 0 };
                self.n = self.n.wrapping_add(1);
                Step::Warn
            }
        };
        self.fresh = true;
    }

    /// The same fight so many seconds on, as far as anybody can tell: to the end of this move. (What
    /// comes after that is not painted anywhere yet.)
    pub fn later(&self, kind: BossKind, secs: f32) -> Option<Fight> {
        let mut f = Fight { t: self.t + secs, clock: self.clock + secs, ..*self };
        loop {
            let whole = f.whole(kind);
            if f.t < whole {
                return Some(f);
            }
            f.t -= whole;
            f.step = match f.step {
                Step::Warn => Step::Strike,
                Step::Strike => Step::Rest,
                Step::Enter | Step::Rest => return None,
            };
        }
    }

    /// Which step of which move of which phase, counted: anything else about it only runs on.
    pub fn stamp(&self) -> (u8, u8, u8, u8) {
        (self.phase, self.step as u8, self.at, self.n)
    }
}

/// What a blow at it comes to: worked out from the fight on every machine (`guard`), and read where
/// blows are settled (`combat::apply_hits`, and `foresee_hits` on a joiner's).
#[derive(Component, Clone, Copy, Debug)]
pub struct Guard {
    /// What gets through of it: nothing while it changes, more when it is soft.
    pub take: f32,
    /// Its health does not go below this: a phase is fought to its end.
    pub floor: f32,
    /// Only somebody who stands in this light can hurt it.
    pub light: Option<Shape>,
    /// Whoever hits it in vain is told so, but not with every shot.
    pub said: f32,
}

impl Default for Guard {
    fn default() -> Self {
        Self { take: 1.0, floor: 0.0, light: None, said: 0.0 }
    }
}

impl Guard {
    /// What is left of a blow from somebody who stands at `from`.
    pub fn through(&self, amount: f32, from: Option<Vec3>, hp: f32, planet: &CurrentPlanet) -> f32 {
        let seen = match (self.light, from) {
            (Some(light), Some(from)) => light.depth(from, Ground::bare(planet)) > -0.5,
            _ => true,
        };
        if seen { (amount * self.take).min((hp - self.floor).max(0.0)) } else { 0.0 }
    }

    /// May he be told again that it did nothing?
    pub fn speaks(&mut self, now: f32) -> bool {
        let yes = (now - self.said).abs() > 0.5;
        if yes {
            self.said = now;
        }
        yes
    }
}

/// This frame's blows at what is strung together: something that burns a whole piece of ground (a
/// field, a wave, a laser) finds the Craterpillar in twelve places at once, and is one blow all the
/// same. The place it was hit hardest in counts. (Three rivets in one helmet are three rivets, and
/// whoever is all of one piece takes everything that lands on him.)
#[derive(Default)]
pub struct Strung(std::collections::HashMap<(Entity, Option<Entity>, HitBy), (f32, Vec<(Entity, f32)>)>);

impl Strung {
    /// What is left of this one, that landed on `bead`.
    pub fn once(&mut self, hit: &HitMsg, bead: Entity, amount: f32) -> f32 {
        let (hardest, beads) = self.0.entry((hit.target, hit.source, hit.by)).or_default();
        let there = match beads.iter_mut().find(|(b, _)| *b == bead) {
            Some((_, sum)) => {
                *sum += amount;
                *sum
            }
            None => {
                beads.push((bead, amount));
                amount
            }
        };
        let left = (there - *hardest).max(0.0);
        *hardest = hardest.max(there);
        left
    }
}

/// Something that is part of a boss and stands somewhere of its own.
#[derive(Component, Clone, Copy, Debug)]
pub struct Part {
    pub boss: Entity,
    pub idx: u8,
    pub role: Role,
    /// A hop: from where, to where, how long so far and in all (a shaft only has a `to`).
    pub from: Vec3,
    pub to: Vec3,
    pub t: f32,
    pub whole: f32,
    /// Metres its feet are off the ground.
    pub high: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// A bead on the string: whatever hits it hits the boss.
    Body = 0,
    /// A helmet on its own, with its own health.
    Choir = 1,
    /// A hole the drill left. Not somebody at all.
    Shaft = 2,
}

impl Role {
    pub fn from_code(c: u8) -> Self {
        [Role::Body, Role::Choir, Role::Shaft][(c as usize).min(2)]
    }
}

impl Part {
    /// Whose health a blow at it comes off.
    pub fn answers_for(&self) -> Option<Entity> {
        (self.role == Role::Body).then_some(self.boss)
    }

    /// Where it is about to come down, or is breathing fire.
    pub fn threat(&self) -> Option<Threat> {
        match self.role {
            Role::Body => None,
            Role::Choir => worm::landing(self),
            Role::Shaft => prospector::breath(self),
        }
    }
}

/// A step has begun, on whichever machine this is: what is heard, said and thrown up hangs on it.
#[derive(Message, Clone, Copy, Debug)]
pub struct Began {
    pub id: Entity,
    pub kind: BossKind,
    pub fight: Fight,
    pub dir: Vec3,
}

/// The last step this machine made something of.
#[derive(Component, Default)]
pub struct Told(Option<(u8, u8, u8, u8)>);

// ─── somebody comes ─────────────────────────────────────────────────────────

/// Spawn a boss or miniboss some way off from `player_dir`; returns the entity its health is on.
/// If somebody says which way he is looking, it comes from there: it is seen before it is
/// dangerous.
#[allow(clippy::too_many_arguments)]
pub fn spawn_boss(
    commands: &mut Commands,
    assets: &EnemyAssets,
    planet: &CurrentPlanet,
    rocks: Option<&crate::planet::PropColliders>,
    player_dir: Vec3,
    looking: Option<Vec3>,
    kind: BossKind,
    sc: &Scaling,
) -> Entity {
    let dir = enters_at(planet, rocks, player_dir, looking, kind);
    stand(commands, assets, planet, dir, toward(dir, player_dir).unwrap_or_else(|| sphere::tangent_frame(dir).0), kind, sc)
}

/// Where it comes from. Who breaks through the ground does it near the middle of the picture, on this side of
/// the horizon, and not under a rock, while there is such a place: it is an entrance.
fn enters_at(planet: &CurrentPlanet, rocks: Option<&crate::planet::PropColliders>, from: Vec3, looking: Option<Vec3>, kind: BossKind) -> Vec3 {
    let mut rng = rand::thread_rng();
    let within = if stroke(kind).is_some() { BOSS_ARRIVES_WITHIN * 0.5 } else { BOSS_ARRIVES_WITHIN };
    let ahead = looking.unwrap_or_else(|| Quat::from_axis_angle(from, rng.gen_range(0.0..std::f32::consts::TAU)) * sphere::tangent_frame(from).0);
    let mut spot = || sphere::offset_dir(from, Quat::from_axis_angle(from, rng.gen_range(-within..within)) * ahead, crate::reach::over(arrives_at(kind), planet.radius), planet.radius);
    let clear = |d: &Vec3| rocks.is_none_or(|r| r.0.iter().all(|c| sphere::arc_dist(c.dir, *d, planet.radius) > c.radius + BOSS_WANTS_ROOM));
    (0..24).map(|_| spot()).find(clear).unwrap_or_else(spot)
}

/// How far off it first shows itself: the taller, the further.
fn arrives_at(kind: BossKind) -> f32 {
    match kind {
        BossKind::HollowCosmonaut => BOSS_ARRIVES_M * 1.35,
        // (its middle, that is: its fingertips come down half way between there and him)
        BossKind::TheHand => BOSS_ARRIVES_M,
        _ if stroke(kind).is_some() => BOSS_SURFACES_M,
        _ => BOSS_ARRIVES_M,
    }
}

/// ...exactly there, facing that way, with all the health it has at this point of a run.
#[allow(clippy::too_many_arguments)]
pub fn stand(
    commands: &mut Commands,
    assets: &EnemyAssets,
    planet: &CurrentPlanet,
    dir: Vec3,
    way: Vec3,
    kind: BossKind,
    sc: &Scaling,
) -> Entity {
    let def = kind.def();
    let hp = def.hp * sc.boss_hp;
    let e = Enemy { speed: def.speed, damage: def.damage * sc.boss_dmg, xp: 50.0, hp, max_hp: hp, ..body_of(kind, dir) };
    let id = commands.spawn(e).id();
    raise(commands, assets, planet, id, kind, Fight::new(dir, way), dir);
    id
}

/// The stroke: so many seconds after it was announced, one of those a world belongs to IS THERE, all of
/// it at once. Their fanfares are written round that blow (`hit_at` of `arrive_worm` and `arrive_judge`
/// in the bank), and everything else goes by it: before it there is only what comes before it (ground
/// that swells, a hammer going up), nothing can be shot at, and no name is on the glass. The third has
/// none. Nobody announces him.
pub fn stroke(kind: BossKind) -> Option<f32> {
    match kind {
        BossKind::Craterpillar => Some(worm::STROKE),
        BossKind::Anubot => Some(judge::STROKE),
        BossKind::TheHand => Some(hand::STROKE),
        _ => None,
    }
}

/// Is it still on its way?
pub fn coming(kind: BossKind, f: &Fight) -> bool {
    f.phase == 0 && f.step == Step::Enter && stroke(kind).is_some_and(|s| f.t < s)
}

/// Has it come within these last `dt` seconds?
pub fn just_there(kind: BossKind, f: &Fight, dt: f32) -> bool {
    f.phase == 0 && f.step == Step::Enter && stroke(kind).is_some_and(|s| f.t >= s && f.t - dt < s)
}

/// How far the band puts its instruments down for him, 0..1 (`music::Scene::still`): one of them has a
/// tune of his own that somebody has to be able to count, and one comes out of a silence.
pub fn still(kind: BossKind, f: &Fight) -> f32 {
    match kind {
        BossKind::TheJack => jack::still(f),
        BossKind::TheHand => hand::still(f),
        _ => 0.0,
    }
}

/// The `Enemy` that a boss is to the rest of the game, with nothing in it yet.
pub fn body_of(kind: BossKind, dir: Vec3) -> Enemy {
    Enemy {
        kind: EnemyKind::Bruiser,
        dir,
        hover: 0.0,
        speed: 0.0,
        damage: 0.0,
        xp: 0.0,
        hp: 1.0,
        max_hp: 1.0,
        elite: true,
        contact_cd: 0.0,
        slow: 0.0,
        knock: Vec3::ZERO,
        flash: 0.0,
        scale: kind.def().scale,
        wobble: 0.0,
        stride: 0.0,
    }
}

/// Everything else that is on it, on the host and on a joiner's machine alike.
#[allow(clippy::too_many_arguments)]
pub fn raise(
    commands: &mut Commands,
    assets: &EnemyAssets,
    planet: &CurrentPlanet,
    id: Entity,
    kind: BossKind,
    fight: Fight,
    dir: Vec3,
) {
    let scale = kind.def().scale;
    let pos = planet.surface_point(dir) + dir * scale * 0.6;
    commands.entity(id).insert((
        Boss { kind, phase: fight.phase },
        fight,
        Guard { take: 0.0, ..default() },
        Told::default(),
        // (it goes where its fight takes it, and not where `enemy_move` would)
        crate::bestiary::SelfSteered,
        horde::body(assets.boss_meshes[&kind].clone(), assets.horde_mat.clone()),
        Transform::from_translation(pos).with_rotation(sphere::frame_quat(dir, fight.way)).with_scale(Vec3::splat(scale)),
        // (they rear up, lean and swell out of the box their mesh was measured in)
        bevy::camera::visibility::NoFrustumCulling,
        StageScoped,
    ));
    match kind {
        BossKind::Craterpillar => worm::string(commands, assets, id, dir, pos),
        BossKind::Anubot => {
            commands.entity(id).insert(AnubotBeam::default());
        }
        BossKind::TheHand => hand::feelers(commands, id, dir),
        _ => {}
    }
}

// ─── on every machine ───────────────────────────────────────────────────────

/// What it is about to do to the ground, and is doing: from its fight and where it stands.
pub fn threats(kind: BossKind, f: &Fight, dir: Vec3, planet: &CurrentPlanet, out: &mut Vec<Threat>) {
    match kind {
        BossKind::CraterpillarJr | BossKind::RoverGoneWrong => small::threats(kind, f, dir, out),
        BossKind::Craterpillar => worm::threats(f, dir, out),
        BossKind::Anubot => judge::threats(f, dir, out),
        BossKind::HollowCosmonaut => cosmonaut::threats(f, dir, out),
        BossKind::WelcomeCommittee => welcome::threats(f, dir, planet, out),
        BossKind::Prospector9 => prospector::threats(f, dir, out),
        BossKind::PartyLine => party_line::threats(f, dir, out),
        BossKind::Ballerina => ballerina::threats(f, dir, out),
        BossKind::TheJack => jack::threats(f, dir, out),
        BossKind::BalloonDog => balloon::threats(f, dir, planet, out),
        BossKind::TheHand => hand::threats(f, dir, planet, out),
    }
}

/// Seconds until the next thing of theirs lands on somebody who stays where he is, his boots `high`
/// over the ground, if anything will: what `paint` says to his eyes, for his hands (`rumble`).
pub fn next_on_him(kind: BossKind, f: &Fight, dir: Vec3, him: (Vec3, f32), ground: Ground, all: &mut Vec<Threat>) -> Option<f32> {
    all.clear();
    threats(kind, f, dir, ground.planet, all);
    all.iter().filter_map(|t| t.lands_on(him.0, him.1, ground)).min_by(f32::total_cmp)
}

/// Where the move itself takes it (nowhere: it is walked), and how many metres its feet are off
/// the ground, or under it.
pub fn track(kind: BossKind, f: &Fight, planet: &CurrentPlanet) -> (Option<Vec3>, f32) {
    match kind {
        BossKind::CraterpillarJr | BossKind::RoverGoneWrong => small::track(kind, f),
        BossKind::Craterpillar => worm::track(f, planet),
        BossKind::Anubot => judge::track(f),
        BossKind::Prospector9 => prospector::track(f),
        BossKind::PartyLine => party_line::track(f),
        BossKind::Ballerina => ballerina::track(f),
        BossKind::TheJack => jack::track(f),
        BossKind::BalloonDog => balloon::track(f, planet),
        BossKind::WelcomeCommittee => welcome::track(f),
        BossKind::HollowCosmonaut => cosmonaut::track(f, planet),
        BossKind::TheHand => hand::track(f),
    }
}

/// Its body, from where it stands and what it is at. (What limbs it has is the shader's, or
/// `rig`'s.)
pub fn place(kind: BossKind, e: &mut Enemy, f: &Fight, tf: &mut Transform, planet: &CurrentPlanet, dt: f32) {
    let was = tf.translation;
    let (on, high) = track(kind, f, planet);
    e.dir = on.unwrap_or(e.dir);
    let up = e.dir;
    let gone = was.normalize_or(up).angle_between(up) * planet.radius;
    let speed = (gone / dt.max(1.0e-4)).min(30.0);
    e.stride = (e.stride + gone * horde::STRIDE_RATE) % std::f32::consts::TAU;
    let walks = matches!(kind, BossKind::CraterpillarJr | BossKind::Craterpillar | BossKind::RoverGoneWrong | BossKind::Anubot);
    // walkers rise between footfalls (the shader takes this back out: `horde::Hop::Stomp`)
    let bob = if walks && high.abs() < 0.01 {
        (1.0 - (e.stride + e.wobble).sin().abs()) * 0.12 * e.scale * (speed / 6.0).clamp(0.0, 1.4)
    } else {
        0.0
    };
    tf.translation = planet.surface_point(up) + up * (high + e.scale * 0.6 + bob);
    tf.rotation = match kind {
        BossKind::Craterpillar => worm::facing(f, tf.rotation, up, tf.translation - was, dt),
        BossKind::Ballerina => ballerina::facing(f, up),
        BossKind::PartyLine => party_line::facing(f, up),
        BossKind::Prospector9 => prospector::facing(f, up),
        BossKind::HollowCosmonaut => cosmonaut::facing(f, up),
        BossKind::BalloonDog => balloon::facing(f, up, planet),
        BossKind::WelcomeCommittee | BossKind::TheJack | BossKind::TheHand => sphere::frame_quat(up, f.way),
        _ => horde::come_round(tf.rotation, up, f.way, e.scale * 0.4, dt),
    };
    tf.scale = Vec3::splat(e.scale);
}

/// How tall it is, from the ground under it to the top of its head.
fn tall(kind: BossKind, f: &Fight) -> f32 {
    match kind {
        BossKind::HollowCosmonaut if f.phase == 3 && !matches!(f.does(kind), Does::Leave) => 5.6,
        BossKind::HollowCosmonaut => 8.0,
        BossKind::WelcomeCommittee => 9.4,
        BossKind::Anubot => 8.2,
        BossKind::Craterpillar | BossKind::Ballerina => 6.0,
        BossKind::PartyLine => 4.6,
        BossKind::TheJack => jack::tall(f),
        BossKind::TheHand => hand::tall(f),
        _ => 3.6,
    }
}

/// A chase camera shows the ground: whoever stands three times as high as his knees has no head in
/// it. So with one of these in front of him the lens is tipped back and stands off a little, no
/// more than it takes, and slowly. (And when somebody leaves, it goes up after him.)
pub fn look_up(
    time: Res<Time<Real>>,
    planet: Option<Res<CurrentPlanet>>,
    rig: Option<ResMut<crate::player::CamRig>>,
    q: Query<(&Boss, &Fight, &Enemy)>,
) {
    let (Some(planet), Some(mut rig)) = (planet, rig) else { return };
    let dt = time.delta_secs();
    let up = rig.focus.normalize_or_zero();
    let (mut want, mut quick) = (0.0f32, false);
    if up != Vec3::ZERO {
        let (eye, at) = crate::player::chase_pose(rig.focus, up, rig.forward, crate::config::CAM_DISTANCE * planet.kind.def().view, rig.pitch);
        let steep = |to: Vec3| to.dot(up).atan2((to - up * to.dot(up)).length());
        let top = steep(at - eye) + (crate::config::CAM_FOV_DEG * 0.5).to_radians();
        for (b, f, e) in &q {
            // (who is on his way up is looked for where he is going to be: it is heard before it is seen)
            let rises = f.phase == 0 && f.step == Step::Enter && stroke(b.kind).is_some();
            let high = if rises && b.kind == BossKind::Craterpillar { worm::stands(f) } else { track(b.kind, f, &planet).1 };
            // (what waves over the edge of the world stands on nothing)
            let waves = if b.kind == BossKind::TheHand { hand::farewell::top(f, planet.radius) } else { None };
            let head = waves.unwrap_or(planet.surface_point(e.dir) + e.dir * (high.max(0.0) + tall(b.kind, f)));
            let to = head - eye;
            let ahead = (to - up * to.dot(up)).normalize_or_zero().dot(rig.forward);
            let far = sphere::arc_dist(up, e.dir, planet.radius);
            // (whoever was there when he went looks after him for as long as there is anything to see)
            let gone = b.kind == BossKind::HollowCosmonaut && f.does(b.kind) == Does::Leave && high > 0.5;
            let far = if gone { sphere::arc_dist(up, f.mark, planet.radius) } else { far };
            let near = if waves.is_some() { 1.0 } else { ((34.0 - far) / 10.0).clamp(0.0, 1.0) };
            // (...and there his name comes down over the top of the picture)
            let (most, over) = if gone { (1.30, 0.24) } else if waves.is_some() { (0.40, 0.09) } else if rises { (0.28, 0.19) } else { (0.24, 0.06) };
            quick |= rises;
            want = want.max((steep(to) + over - top).clamp(0.0, most) * near * ((ahead - 0.15) / 0.45).clamp(0.0, 1.0));
        }
    }
    let rate = if want < rig.lift { 1.0 } else if quick { 2.6 } else { 1.6 };
    rig.lift += (want - rig.lift) * (1.0 - (-rate * dt).exp());
}

/// `way` (a tangent at `up`), turned toward `want` by at most `angle`.
pub fn turned(way: Vec3, want: Vec3, up: Vec3, angle: f32) -> Vec3 {
    let off = way.cross(want).dot(up).atan2(way.dot(want));
    let now = Quat::from_axis_angle(up, off.clamp(-angle, angle)) * way;
    (now - up * now.dot(up)).normalize_or(way)
}

/// `metres` along `way` from `dir`: where that is, and which way is straight on from there.
pub fn walked(dir: Vec3, way: Vec3, metres: f32, radius: f32) -> (Vec3, Vec3) {
    let axis = dir.cross(way).normalize_or_zero();
    if axis == Vec3::ZERO {
        return (dir, way);
    }
    let q = Quat::from_axis_angle(axis, metres / radius);
    let now = (q * dir).normalize();
    let way = q * way;
    (now, (way - now * way.dot(now)).normalize_or(way))
}

/// `way`, as a tangent at `dir`.
pub fn flat(way: Vec3, dir: Vec3) -> Vec3 {
    (way - dir * way.dot(dir)).try_normalize().unwrap_or_else(|| sphere::tangent_frame(dir).0)
}

/// A JOINER: the clocks run on between two snapshots, and it stands where they say
/// (`wire::receive` puts them right, `wire::drive` eases the rest).
pub fn follow_fights(
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    (sky, hush): (Res<crate::events::Event>, Res<Hush>),
    mut q: Query<(&mut Enemy, &mut Boss, &mut Fight, &mut Transform)>,
    mut parts: Query<&mut Part>,
) {
    let Some(planet) = planet else { return };
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    if sky.spellbound() {
        // (`arena::run_fights`)
        for (mut e, ..) in &mut q {
            e.flash = crate::enemies::fade(e.flash, dt);
        }
        return;
    }
    for (mut e, mut b, mut f, mut tf) in &mut q {
        f.clock += dt;
        // (never past the end of a step: the next one is the host's to begin. And whoever stands by
        // while somebody else waits does not breathe: `arena::stand_by`)
        if !(hush.0 && f.step == Step::Rest && !b.is_done()) {
            f.t = (f.t + dt).min(f.whole(b.kind));
        }
        f.way = flat(f.way, e.dir);
        b.phase = f.phase;
        e.flash = crate::enemies::fade(e.flash, dt);
        place(b.kind, &mut e, &f, &mut tf, &planet, dt);
    }
    for mut p in &mut parts {
        p.t = if p.role == Role::Shaft { p.t + dt } else { (p.t + dt).min(p.whole) };
    }
}

/// On every machine, after the fight has been run or followed: what gets through to it, whether it
/// can be reached at all, and the word that a step has begun.
#[allow(clippy::type_complexity)]
pub fn tell(
    mut commands: Commands,
    mut q: Query<(Entity, &Enemy, &Boss, &Fight, &mut Guard, &mut Told, Has<Buried>, Option<&mut AnubotBeam>)>,
    planet: Res<CurrentPlanet>,
    mut began: MessageWriter<Began>,
) {
    for (id, e, b, f, mut g, mut told, buried, beam) in &mut q {
        if told.0 != Some(f.stamp()) {
            told.0 = Some(f.stamp());
            began.write(Began { id, kind: b.kind, fight: *f, dir: e.dir });
        }
        *g = guard(b.kind, f, e, g.said);
        let under = out_of_reach(b.kind, f, &planet);
        if under && !buried {
            commands.entity(id).insert(Buried { timer: f32::INFINITY });
        } else if buried && !under {
            commands.entity(id).remove::<Buried>();
        }
        if let Some(mut beam) = beam {
            judge::follow(&mut beam, f, e.dir);
        }
    }
}

/// What a blow at it comes to, at this point of its fight.
pub fn guard(kind: BossKind, f: &Fight, e: &Enemy, said: f32) -> Guard {
    let mut g = Guard { said, floor: phases(kind)[f.phase as usize].until * e.max_hp, ..default() };
    match kind {
        BossKind::Craterpillar => worm::guard(f, e, &mut g),
        BossKind::HollowCosmonaut => cosmonaut::guard(f, e, &mut g),
        BossKind::PartyLine => party_line::guard(f, &mut g),
        BossKind::Ballerina => ballerina::guard(f, &mut g),
        BossKind::TheJack => jack::guard(f, &mut g),
        BossKind::BalloonDog => balloon::guard(f, e, &mut g),
        BossKind::TheHand => hand::guard(f, e.hp / e.max_hp.max(1.0), &mut g),
        BossKind::WelcomeCommittee => welcome::guard(f, &mut g),
        _ => {}
    }
    if f.step == Step::Enter {
        g.take = 0.0;
    }
    g
}

/// Under the ground, or nowhere at all: there is nothing of it to be seen.
pub fn hidden(kind: BossKind, f: &Fight, planet: &CurrentPlanet) -> bool {
    match kind {
        BossKind::PartyLine => party_line::away(f),
        BossKind::Craterpillar | BossKind::Prospector9 => track(kind, f, planet).1 < -1.6,
        _ => false,
    }
}

/// Nothing reaches it, and no weapon goes for it: it is hidden, or not here yet, or there is nobody in it
/// to hit (they have better things to do while there are eight of them on his legs, and later there is a
/// truce), or what can be hit of it are other things that stand somewhere of their own (five fingertips).
pub fn out_of_reach(kind: BossKind, f: &Fight, planet: &CurrentPlanet) -> bool {
    hidden(kind, f, planet) || coming(kind, f) || kind == BossKind::HollowCosmonaut && (f.phase == 1 || f.phase == 3) || kind == BossKind::TheHand
}

/// Does it bite whoever it runs into, just now? (Not while it shows itself; the worm not with its
/// head in the ground, or in tears; and there are some who never would.)
pub fn bites(kind: BossKind, f: &Fight) -> bool {
    f.step != Step::Enter
        && match kind {
            BossKind::HollowCosmonaut | BossKind::PartyLine | BossKind::Ballerina => false,
            // (it is a balloon; and that one walks about on its fingertips, and is careful)
            BossKind::BalloonDog | BossKind::TheHand => false,
            BossKind::Craterpillar => !matches!(f.does(kind), Does::Stuck | Does::Choir | Does::Alone),
            _ => true,
        }
}

/// How far a body is wound up: what `horde::act` puts in its face.
pub fn wound(kind: BossKind, f: &Fight) -> f32 {
    let mv = f.doing(kind);
    let glows = !matches!(mv.does, Does::Walk | Does::Listen | Does::Lit | Does::Nobody | Does::Kneel | Does::Wait | Does::Leave | Does::Look | Does::Follow | Does::Loose)
        // (it has no face to be red in)
        && kind != BossKind::TheHand;
    match f.step {
        // (his hammer goes up while the last of him is still coming out of the sand)
        Step::Enter if kind == BossKind::Anubot && coming(kind, f) => ((f.t - judge::RAISES) / (judge::STROKE - judge::RAISES)).max(0.0),
        Step::Warn if mv.warn > 0.2 && glows => f.through(kind).max(0.03),
        // (what goes on for as long as it lasts: a light, a saw)
        Step::Strike if matches!(mv.does, Does::Verdict | Does::Sentence | Does::Dance) => 1.0,
        _ => 0.0,
    }
}

// ─── registered in both games ───────────────────────────────────────────────

/// Everything of this that is rules: the windowed game and the headless one run the same list, in
/// the same order, from here.
pub fn rules(app: &mut App) {
    use crate::{coop, enemies, interact, net, player};
    let live = || in_state(crate::AppState::InRun).and(crate::world_live);
    app.init_resource::<Ledger>()
        .init_resource::<Hush>()
        .init_resource::<Limelight>()
        .add_message::<Began>()
        .add_systems(
            Update,
            (
                jack::crank.run_if(net::is_simulating),
                arena::run_fights.run_if(net::is_simulating),
                follow_fights.run_if(net::is_client).after(wire::drive),
                (hand::show::omen, hand::feel, hand::turns_the_world).chain(),
                craterpillar_update,
                worm::beads_bite.run_if(net::is_simulating),
                cosmonaut::cling.run_if(net::is_simulating),
                tell,
                cosmonaut::spellbound,
                cosmonaut::make_way.run_if(net::is_simulating),
                cosmonaut::hush,
            )
                .chain()
                .after(enemies::burrower_emerge)
                .before(enemies::enemy_contact)
                .run_if(live())
                .run_if(resource_exists::<CurrentPlanet>),
        )
        .add_systems(
            Update,
            (
                party_line::phones.after(interact::interact_system).before(interact::resolve_uses),
                arena::hands.run_if(net::is_simulating).after(party_line::phones),
                // what takes hold of a body does it on the host to every one of them, and on a
                // joiner's machine to his own
                cosmonaut::fall.before(player::player_physics).before(coop::friendly_physics),
                prospector::ride.before(player::player_physics),
            )
                .run_if(live())
                .run_if(resource_exists::<CurrentPlanet>),
        )
        .add_plugins(probe::plug);
}

/// ...and everything of it that needs somebody to look and to listen: the windowed game's.
pub fn looks(app: &mut App) {
    use crate::{bits, horde, player};
    app.add_systems(Update, (prospector::blink.after(prospector::ride), look_up).chain().before(player::camera_rig).run_if(in_state(crate::AppState::InRun)));
    app.add_systems(
        Update,
        cosmonaut::everybody_looks
            .after(tell)
            .after(crate::netenemy::drive_proxies)
            .after(crate::neighbours::look::pose)
            .before(horde::act)
            .run_if(in_state(crate::AppState::InRun)),
    );
    app.add_systems(Update, cosmonaut::he_looks.after(crate::milo::animate).run_if(in_state(crate::AppState::InRun)));
    app.add_systems(Update, hand::farewell::hands_up.before(crate::milo::animate).run_if(in_state(crate::AppState::InRun)));
    app.add_systems(Update, (hand::show::flies, hand::show::rolls_by, hand::show::passes).after(tell).run_if(in_state(crate::AppState::InRun).and(resource_exists::<CurrentPlanet>)));
    // (it waves in the last picture of the run as well)
    app.add_systems(Update, hand::farewell::waves_on.after(rig::into_the_ring).after(crate::orbit::fly).run_if(any_with_component::<hand::farewell::WavesOn>));
    app.add_systems(Update, noise::listen.after(tell).after(craterpillar_update).before(crate::foley::play_placed).run_if(in_state(crate::AppState::InRun)));
    app.add_systems(Update, furniture::furnish.after(tell).run_if(in_state(crate::AppState::InRun)));
    app.add_systems(
        Update,
        cosmonaut::helmet_off.after(tell).after(crate::ui::hud::helmet).after(crate::ui::hud::hide_mid_hud_under_panels).run_if(in_state(crate::AppState::InRun)),
    );
    app.add_systems(Update, (rig::dress, rig::assemble, rig::his_lamp, rig::into_the_ring).chain().after(horde::act).after(bits::step).after(player::player_physics).run_if(in_state(crate::AppState::InRun)));
    app.add_systems(
        Update,
        (paint::thrown_up, paint::stirred_up, paint::arrives, paint::paint)
            .chain()
            .after(bits::step)
            .after(tell)
            .after(craterpillar_update)
            .after(player::player_physics)
            .run_if(in_state(crate::AppState::InRun)),
    );
}

// ─── the test harness ───────────────────────────────────────────────────────

/// `--boss NAME [--phase N]` (with `--dev`, or headless): that one, in that fight, now.
pub fn asked_for() -> Option<(BossKind, u8)> {
    static ASKED: std::sync::OnceLock<Option<(BossKind, u8)>> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| {
        let args: Vec<String> = std::env::args().collect();
        if !crate::dev_mode() && !args.iter().any(|a| a == "--headless") {
            return None;
        }
        let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
        let kind = after("--boss").and_then(|n| BossKind::called(&n))?;
        // (the first fight is phase 1 to whoever types it)
        let phase = after("--phase").and_then(|n| n.parse::<u8>().ok()).unwrap_or(1).max(1) - 1;
        Some((kind, phase.min(phases(kind).len() as u8 - 1)))
    })
}

/// ...and the world it is at home on, unless `--planet` says another.
pub fn asked_world() -> Option<PlanetKind> {
    let (kind, _) = asked_for()?;
    PlanetKind::ALL.into_iter().find(|&w| stage_boss(w) == kind || minibosses(w).contains(&kind))
}

/// DEV (`--dev` only): press B during play to summon the current planet's stage boss
/// immediately (so the Craterpillar is testable without surviving 8+ minutes). Host/solo
/// only — a client summoning a boss would spawn one its host never simulates.
pub fn debug_spawn_boss(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    mut run: ResMut<RunState>,
    rocks: Option<Res<crate::planet::PropColliders>>,
    q_player: Query<&Player, With<crate::player::LocalPlayer>>,
    q_party: Query<&PlayerState, With<Player>>,
    mut banners: MessageWriter<BannerMsg>,
) {
    if !keys.just_pressed(KeyCode::KeyB) {
        return;
    }
    let Ok(p) = q_player.single() else { return };
    let kind = stage_boss(planet.kind);
    let sc = Scaling::for_run(&run, scaling::living_party(q_party.iter()));
    spawn_boss(&mut commands, &assets, &planet, rocks.as_deref(), p.dir, Some(p.facing), kind, &sc);
    run.boss_spawned = true;
    banners.write(BannerMsg(format!("[DEV] {} SUMMONED", kind.def().name)));
}

/// Nothing of the great ones is to be seen before they come, they are there on the stroke of their own
/// fanfare, and then on the ground, with time left to look at them.
fn arrivals_check() -> Result<(), String> {
    let planet = CurrentPlanet::from_kind(crate::content::planets::PlanetKind::Moon);
    let bank = crate::bank::bank();
    for (of, kind) in [BossKind::Craterpillar, BossKind::Anubot].into_iter().enumerate() {
        let (name, whole) = (kind.def().name, phases(kind)[0].enter);
        let Some(at) = stroke(kind) else { return Err(format!("{name} has no stroke to come on")) };
        let after = |t: f32| Fight { t, clock: t, ..Fight::new(Vec3::Y, Vec3::X) };
        let first = after(0.0);
        if track(kind, &first, &planet).1 + tall(kind, &first) > 0.0 {
            return Err(format!("{name} stands there before it has come"));
        }
        if track(kind, &after(at), &planet).1 + tall(kind, &first) < 2.0 {
            return Err(format!("{name} is still under the ground on its own stroke"));
        }
        let (on, high) = track(kind, &after(whole), &planet);
        if high.abs() > 0.05 || on.is_some_and(|on| sphere::arc_dist(on, Vec3::Y, planet.radius) > 6.0) || whole - at < 0.6 {
            return Err(format!("{name} has not landed when its fight begins"));
        }
        if !coming(kind, &after(at - 0.05)) || coming(kind, &after(at)) || !out_of_reach(kind, &after(at - 0.05), &planet) {
            return Err(format!("{name} can be shot at before it is there"));
        }
        // (the recordings may be another set some day; without them there is nothing to be late for)
        let song = crate::sfx::shelf(crate::messages::Sfx::BossArrive)[of];
        for hit in (0..bank.count(song)).filter_map(|take| bank.label(song, take)?.hit_at) {
            if (hit - at).abs() > 0.12 {
                return Err(format!("{name} is there at {at:.2} s, and its fanfare at {hit:.2}"));
            }
        }
    }
    Ok(())
}

/// Rules-check: every table can be played. Every phase has moves, ends where the next begins, and
/// changes for at least a second and a half; and nothing comes down on anybody that was not on the
/// ground for half a second first.
pub fn self_check() -> Result<(), String> {
    // what finds the worm in twelve places is one blow; a volley is as many as it is
    let mut beads = World::new();
    let [him, a, b, w] = [0; 4].map(|_| beads.spawn_empty().id());
    let blow = |by: HitBy| HitMsg { source: Some(w), target: him, amount: 10.0, crit: false, knock: Vec3::ZERO, by };
    let told = |hits: &[(Entity, HitBy)]| {
        let mut strung = Strung::default();
        hits.iter().map(|(at, by)| strung.once(&blow(*by), *at, 10.0)).sum::<f32>()
    };
    let (rivet, bell) = (HitBy::Weapon(crate::content::weapons::WeaponKind::RivetGun), HitBy::Weapon(crate::content::weapons::WeaponKind::CosmonautsBell));
    for (what, hits, want) in [
        ("a volley at one body", vec![(him, rivet); 3], 30.0),
        ("a toll over two beads", vec![(a, bell), (b, bell)], 10.0),
        ("two rivets in one bead and one in another", vec![(a, rivet), (b, rivet), (a, rivet)], 20.0),
        ("two weapons at once", vec![(a, rivet), (a, bell)], 20.0),
    ] {
        let got = told(&hits);
        if got != want {
            return Err(format!("{what} comes to {got}, and not to {want}"));
        }
    }
    threat::self_check()?;
    wire::self_check()?;
    rig::self_check()?;
    furniture::self_check()?;
    arrivals_check()?;
    cosmonaut::self_check()?;
    jack::self_check()?;
    balloon::self_check()?;
    hand::self_check()?;
    for kind in BossKind::ALL {
        let table = phases(kind);
        let name = kind.def().name;
        let planet = CurrentPlanet::from_kind(kind.home());
        if table.last().is_none_or(|p| p.until != 0.0) {
            return Err(format!("{name} has no last fight"));
        }
        if table.len() < if kind.def().is_stage_boss { 3 } else { 2 } {
            return Err(format!("{name} has only {} fights", table.len()));
        }
        let mut above = 1.0;
        for (i, ph) in table.iter().enumerate() {
            if ph.until >= above {
                return Err(format!("{name}'s fight {} ends before it has begun", i + 1));
            }
            above = ph.until;
            if ph.enter < 1.5 {
                return Err(format!("{name}'s fight {} begins in {:.1} s: nobody sees it change", i + 1, ph.enter));
            }
            if ph.round == 0 || ph.round > ph.moves.len() || ph.moves[..ph.round].iter().map(|m| m.warn + m.strike + m.rest).sum::<f32>() < 1.0 {
                return Err(format!("{name}'s fight {} goes round {} of {} moves in no time", i + 1, ph.round, ph.moves.len()));
            }
            for (at, mv) in ph.moves.iter().enumerate() {
                let mut f = Fight::new(Vec3::Y, Vec3::X);
                (f.phase, f.at) = (i as u8, at as u8);
                // (it has happened: two of his four fights without him)
                if kind == BossKind::HollowCosmonaut && hidden(kind, &f, &planet) {
                    return Err(format!("nobody can see {name} in fight {}", i + 1));
                }
                let mut asked = |step: Step, t: f32| {
                    (f.step, f.t) = (step, t);
                    let mut out = Vec::new();
                    threats(kind, &f, Vec3::Y, &planet, &mut out);
                    out
                };
                // whatever a small one is at when there is a truce, it is on the ground soon after, and
                // the ground is clean. (Two of the big ones never meet)
                for step in [Step::Enter, Step::Warn, Step::Strike, Step::Rest].into_iter().filter(|_| !kind.def().is_stage_boss) {
                    let mut by = Fight { step, t: 0.4 * mv.warn.min(1.0), ..Fight::new(Vec3::Y, Vec3::X) };
                    (by.phase, by.at) = (i as u8, at as u8);
                    let mut e = body_of(kind, Vec3::Y);
                    (0..400).for_each(|_| arena::stand_by(kind, &mut e, &mut by, Some(Vec3::Z), &[], &planet, 0.03));
                    let mut left = Vec::new();
                    threats(kind, &by, Vec3::Y, &planet, &mut left);
                    if by.step != Step::Rest || hidden(kind, &by, &planet) || !left.is_empty() {
                        return Err(format!("{name} is still {:?} ({:?}) in a truce that began in {:?} of {:?}", by.does(kind), by.step, step, mv.does));
                    }
                }
                // what comes down as a step ends was announced for as long as it says
                for (step, secs) in [(Step::Warn, mv.warn), (Step::Strike, mv.strike), (Step::Rest, mv.rest)] {
                    if secs >= FOREVER {
                        continue;
                    }
                    // (or goes on being announced in the next one)
                    if let Some(th) = asked(step, secs).iter().find(|th| th.dose == Dose::Once && th.left > LANDS) {
                        let next = [Step::Warn, Step::Strike, Step::Rest][(step as usize).min(2)];
                        if !asked(next, 0.0).iter().any(|on| on.dose == Dose::Once && (on.left - th.left).abs() < 0.05) {
                            return Err(format!("{name}'s {:?} is announced for {:.2} s more, and then it is not", mv.does, th.left));
                        }
                    }
                    if asked(step, secs).iter().any(|th| th.dose == Dose::Once && th.whole < 0.5) {
                        return Err(format!("{name}'s {:?} comes down on whoever is looking the other way", mv.does));
                    }
                }
                // what burns the moment a strike begins had a warning before it (a wave has
                // nowhere to be yet: it is its own)
                let burns = asked(Step::Strike, 0.0).iter().any(|th| th.dose == Dose::While && th.left <= 0.0 && !matches!(th.shape, Shape::Wave { .. }));
                if burns && mv.warn < 0.5 {
                    return Err(format!("{name}'s {:?} burns {:.2} s after it was announced", mv.does, mv.warn));
                }
            }
        }
    }
    Ok(())
}
