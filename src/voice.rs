//! Mission Control. One woman on the night shift, one radio, and beside the radio a tank with a
//! small turtle in it, who is the reason for all of this. Her name is Dot. She is not much use,
//! and she would not hear of leaving.
//!
//! The words are in `assets/sound/script.json` and the voices in the bank; this is the director
//! who decides who speaks and when, and mostly he decides that nobody should. Something happens
//! in the game (`cue_the_actors`), and that may be worth a line; the line waits until the air is
//! free, or is forgotten if the moment has passed (`Control`). One person at a time, nobody is
//! interrupted by somebody less important, nothing is said twice before everything has been said
//! once, and small talk is rationed: a voice in your ear is a friend for exactly as long as it
//! knows when to stop.
//!
//! Every line is also printed (`Control::caption`), and without the recordings it still is: a
//! bare checkout has a silent Mission Control, but it has one.

use crate::audio::{Desk, Ear};
use crate::bosses::{Began, Does, Step};
use crate::content::enemies::BossKind;
use crate::content::planets::PlanetKind;
use crate::content::weapons::WeaponKind;
use crate::coop::{CoopFx, CoopFxMsg};
use crate::director::ResultsData;
use crate::enemies::{Boss, Enemy};
use crate::foley::Mic;
use crate::interact::{ChestPanel, Pot, ShopPanel};
use crate::messages::{Sfx, SfxMsg};
use crate::mixer::{Cmd, Cue, Line};
use crate::orbit::{Gone, Heft, Orbit};
use crate::player::{LocalPlayer, Player};
use crate::reels::{reels, ReelId};
use crate::run::{PlayerState, RunPhase, RunResult, RunState};
use crate::save::MetaSave;
use crate::turtle::Knock;
use crate::AppState;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use std::collections::HashMap;
use std::sync::OnceLock;

// ---------------------------------------------------------------------------------------------
// The script
// ---------------------------------------------------------------------------------------------

/// Who can be heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Dot,
    /// The Static, which has her voice and nothing else of hers.
    Static,
    /// Dot again, when she does not know that the line is open.
    Kitchen,
    Judge,
    Rover,
    Shady,
    /// Dot, through a wall and a window; and Dot, in person (`garden::says`).
    House,
    Here,
}

impl Who {
    fn of(name: &str) -> Option<Who> {
        Some(match name {
            "dot" => Who::Dot,
            "static" => Who::Static,
            "kitchen" => Who::Kitchen,
            "judge" => Who::Judge,
            "rover" => Who::Rover,
            "shady" => Who::Shady,
            "house" => Who::House,
            "here" => Who::Here,
            _ => return None,
        })
    }

    /// The label on the strip their words are printed on.
    pub fn label(self) -> &'static str {
        match self {
            Who::Dot => "MISSION CONTROL",
            Who::Static => "MISSION CONTROL?",
            Who::Kitchen => "MISSION CONTROL, LINE OPEN",
            Who::Judge => "JUDGE ANUBOT",
            Who::Rover => "ROVER",
            Who::Shady => "SHADY GUY",
            Who::House => "FROM THE HOUSE",
            Who::Here => "MISSION CONTROL, IN PERSON",
        }
    }

    /// Over the radio, with a finger on the button. (The kitchen has no finger on it. That is
    /// the whole point of the kitchen.)
    fn radio(self) -> bool {
        matches!(self, Who::Dot | Who::Static)
    }

    fn db(self) -> f32 {
        match self {
            Who::Dot => 0.0,
            Who::Static => -1.0,
            Who::Kitchen => -8.0,
            Who::Judge => 3.0,
            Who::Rover => 1.0,
            Who::Shady => 0.0,
            Who::House => -4.0,
            Who::Here => 0.0,
        }
    }
}

/// One line of the script.
pub struct Part {
    pub id: String,
    pub who: Who,
    /// The kind of moment it is for: a row of `RULES`.
    pub when: String,
    pub text: String,
    /// What it means in buttons, for the lessons.
    pub hint: Option<String>,
    /// Written, and waiting for the next recording session. Till then it is printed, and all
    /// there is to hear is somebody pressing the button.
    later: bool,
    reel: Option<ReelId>,
    secs: f32,
}

/// The script, and which recording is which line.
pub fn script() -> &'static [Part] {
    static SCRIPT: OnceLock<Vec<Part>> = OnceLock::new();
    SCRIPT.get_or_init(|| {
        let raw: serde_json::Value = serde_json::from_str(include_str!("../assets/sound/script.json")).unwrap_or_default();
        let part = |id: &str, who: Who, when: &str, text: &str, hint: Option<&str>, reel: Option<ReelId>| {
            // (nobody recorded it: as long as it takes to read)
            let secs = reel.map_or(0.9 + 0.058 * text.len() as f32, |r| reels().label(r).secs);
            Part { id: id.into(), who, when: when.into(), text: text.into(), hint: hint.map(Into::into), later: false, reel, secs }
        };
        let mut all: Vec<Part> = raw
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|l| {
                let s = |k: &str| l.get(k).and_then(|v| v.as_str());
                let id = s("id")?;
                let later = l.get("later").and_then(|v| v.as_bool()).unwrap_or(false);
                Some(Part { later, ..part(id, Who::of(s("who")?)?, s("when")?, s("text")?, s("hint"), reels().find(&format!("v_{}", s("as").unwrap_or(id)), 0)) })
            })
            .collect();
        // she hums while she waits. It is his song.
        for (name, who, when) in [("hum", Who::Dot, "humming"), ("hum_kitchen", Who::Kitchen, "kitchen_hum")] {
            for (i, reel) in reels().all(name).into_iter().enumerate() {
                all.push(part(&format!("{name}_{i}"), who, when, "(humming)", None, Some(reel)));
            }
        }
        all
    })
}

// ---------------------------------------------------------------------------------------------
// The director
// ---------------------------------------------------------------------------------------------

/// How a kind of moment is treated.
#[derive(Clone, Copy, Debug)]
struct Rule {
    when: &'static str,
    /// Who gives way: two ranks up may interrupt, and from `NEWS` up it need not wait its turn.
    rank: u8,
    /// How often it is worth a word at all.
    odds: f32,
    /// Seconds before the same kind of moment may be remarked on again.
    rest: f32,
    /// Seconds between the thing and the remark, and then how long the remark stays fresh.
    late: f32,
    fresh: f32,
}

const NEWS: u8 = 5;
const SMALL_TALK: u8 = 3;

const fn on(when: &'static str, rank: u8, odds: f32, rest: f32, late: f32, fresh: f32) -> Rule {
    Rule { when, rank, odds, rest, late, fresh }
}

#[rustfmt::skip]
const RULES: &[Rule] = &[
    //  when               rank odds  rest    late  fresh
    // ---- the end of something ----
    on("death",            9,   1.0,  0.0,    1.7,  1.2),
    on("judge_wins",       9,   1.0,  0.0,    1.0,  0.8),
    on("won",              8,   1.0,  0.0,    3.4,  8.0),
    on("results_best",     6,   1.0,  0.0,    2.6,  9.0),
    on("results_short",    6,   0.8,  0.0,    2.6,  9.0),
    on("results_long",     6,   1.0,  0.0,    2.6,  9.0),
    // ---- the beginning of something ----
    on("first",            6,   1.0,  0.0,    0.0,  9.0),
    on("start_moon",       5,   1.0,  0.0,    3.0,  7.0),
    on("start_mars",       5,   1.0,  0.0,    3.0,  7.0),
    on("start_dark",       5,   1.0,  0.0,    3.0,  7.0),
    on("start_pebble",     5,   1.0,  0.0,    3.0,  7.0),
    on("start_brrrr",      5,   1.0,  0.0,    3.0,  7.0),
    // (what she says to somebody who has never been there: once, and it does not wait)
    on("land_pebble",      6,   1.0,  0.0,    2.4,  9.0),
    on("land_brrrr",       6,   1.0,  0.0,    2.4,  9.0),
    on("lunch",            6,   1.0,  0.0,    1.2,  9.0),
    // (he wakes up at the wreck: `garden::remarks` has the line, once each time)
    on("wake",             6,   1.0,  0.0,    2.2,  9.0),
    on("rewind",           5,   1.0,  0.0,    2.2,  6.0),
    // ---- The Static ----
    on("static",           8,   1.0,  30.0,   2.8,  6.0),
    on("static_voice",     4,   1.0,  11.0,   0.0,  5.0),
    on("static_over",      7,   1.0,  0.0,    2.4,  8.0),
    // ---- the big ones ----
    on("boss_worm",        6,   1.0,  20.0,   4.0,  5.0),
    on("judge_arrive",     7,   1.0,  20.0,   3.2,  1.5),
    on("boss_judge",       6,   1.0,  20.0,   6.0,  7.0),
    on("judge_attack",     3,   0.55, 8.5,    0.15, 0.5),
    on("judge_half",       7,   1.0,  20.0,   0.3,  1.5),
    on("judge_down_voice", 7,   1.0,  20.0,   0.9,  1.0),
    on("judge_down",       6,   1.0,  20.0,   5.4,  6.0),
    // (what she calls the Cosmonaut. The first thing she says to him has been written for a very
    // long time, and nobody talks over it)
    on("hollow",           6,   1.0,  20.0,   4.2,  6.0),
    on("hollow_front",     5,   1.0,  1200.0, 0.0,  6.0),
    on("hollow_nobody",    6,   1.0,  20.0,   0.6,  4.0),
    on("hollow_fall",      6,   1.0,  20.0,   0.8,  4.0),
    on("hollow_wait",      6,   1.0,  50.0,   0.0,  6.0),
    on("hollow_answer",    9,   1.0,  0.0,    0.7,  6.0),
    on("hollow_cards",     9,   1.0,  0.0,    0.7,  6.0),
    on("hollow_gone",      8,   1.0,  20.0,   3.0,  9.0),
    on("boss_down",        6,   1.0,  20.0,   3.8,  6.0),
    on("door",             5,   0.8,  20.0,   10.0, 9.0),
    // (he has been at the bell. The second note has to be over: nobody talks into a doorbell)
    on("rang",             7,   1.0,  1200.0, 3.6,  3.0),
    on("rang_early",       7,   1.0,  1200.0, 3.6,  3.0),
    on("mini",             5,   0.9,  30.0,   0.9,  3.0),
    on("rover_arrive",     6,   1.0,  20.0,   1.1,  2.0),
    on("rover",            5,   1.0,  1200.0, 4.6,  6.0),
    on("rover_attack",     3,   0.5,  11.0,   0.1,  0.6),
    on("rover_down",       6,   1.0,  20.0,   0.6,  1.0),
    on("tube",             5,   1.0,  1200.0, 1.4,  4.0),
    on("drill",            5,   1.0,  1200.0, 1.2,  4.0),
    on("drill_through",    5,   1.0,  1200.0, 1.6,  5.0),
    on("phone",            5,   1.0,  1200.0, 1.6,  5.0),
    on("phone_up",         5,   1.0,  1200.0, 1.3,  3.0),
    on("doll",             5,   1.0,  1200.0, 1.6,  5.0),
    // ---- him ----
    on("low",              6,   1.0,  60.0,   0.4,  1.5),
    on("clock",            5,   1.0,  60.0,   0.0,  8.0),
    on("fly",              2,   0.4,  240.0,  0.0,  0.6),
    on("idle",             2,   1.0,  210.0,  0.0,  3.0),
    on("coop_join",        5,   1.0,  60.0,   2.6,  8.0),
    on("coop_down",        6,   1.0,  40.0,   0.9,  3.0),
    on("coop_up",          6,   1.0,  40.0,   0.7,  3.0),
    // ---- who has moved in (`neighbours::noise::remarks`): each of them is worth one word ----
    on("gnome",            5,   1.0,  420.0,  0.4,  6.0),
    on("node",             4,   1.0,  1200.0, 0.8,  6.0),
    on("vacuum",           4,   1.0,  1200.0, 0.6,  5.0),
    on("library",          4,   1.0,  1200.0, 1.2,  6.0),
    on("pinata",           4,   1.0,  1200.0, 0.7,  5.0),
    on("nest",             4,   1.0,  1200.0, 0.9,  5.0),
    // ---- things she cannot leave alone ----
    on("orbit",            4,   1.0,  360.0,  1.2,  4.0),
    on("ring",             4,   1.0,  60.0,   0.4,  9.0),
    on("evolve",           4,   0.9,  50.0,   1.6,  6.0),
    on("comet",            3,   0.8,  460.0,  1.4,  4.0),
    on("chest",            2,   0.35, 200.0,  0.8,  3.0),
    on("night",            4,   0.8,  240.0,  1.0,  6.0),
    on("mimic",            5,   1.0,  200.0,  1.1,  3.0),
    on("cage",             5,   1.0,  0.0,    1.2,  8.0),
    on("whoopee",          4,   1.0,  1200.0, 2.6,  8.0),
    on("meatball",         4,   1.0,  1200.0, 2.6,  8.0),
    on("shop",             3,   0.4,  120.0,  2.2,  5.0),
    // ---- the sky, when it does something (`events::ROWS`, which says when) ----
    on("eclipse",          5,   1.0,  300.0,  0.0,  4.0),
    on("stars",            5,   1.0,  300.0,  0.0,  2.5),
    on("storm",            5,   1.0,  300.0,  0.0,  5.0),
    on("devils",           5,   1.0,  300.0,  0.0,  5.0),
    on("bloom",            5,   1.0,  300.0,  0.0,  3.0),
    on("whiteout",         5,   1.0,  300.0,  0.0,  2.0),
    // ---- and what she is really calling about ----
    on("turtle",           2,   1.0,  150.0,  0.0,  6.0),
    on("humming",          2,   1.0,  600.0,  0.0,  4.0),
    on("hum",              7,   1.0,  0.0,    0.6,  4.0),
    // ---- a man with a coat ----
    on("shady_hello",      7,   1.0,  2.0,    0.25, 1.0),
    on("shady_buy",        7,   0.6,  1.5,    0.15, 1.0),
    on("shady_broke",      7,   1.0,  6.0,    0.10, 0.8),
    on("shady_bye",        6,   0.35, 2.0,    0.15, 1.0),
    // ---- Home, where everything has its second (`garden::says`) ----
    on("home",             9,   1.0,  0.0,    0.0,  1.5),
    // ---- the title: a kitchen, late, the radio left on ----
    on("boot",             5,   1.0,  0.0,    2.2,  20.0),
    on("day",              5,   1.0,  0.0,    2.2,  20.0),
    on("by_hand",          4,   1.0,  0.0,    2.5,  30.0),
    on("title",            2,   1.0,  30.0,   0.9,  10.0),
    on("kitchen_hum",      2,   1.0,  90.0,   0.9,  10.0),
];

/// Seconds out of the last minute that the radio may have been talking before something this
/// important has to go unsaid.
fn room(rank: u8) -> f32 {
    match rank {
        0..=SMALL_TALK => 7.0,
        4 => 11.0,
        NEWS => 18.0,
        _ => f32::MAX,
    }
}

/// What is said about a boss who is on his way, or who is standing there. Nobody says it of one
/// who has already left.
const ARRIVALS: [&str; 10] = [
    "boss_worm", "judge_arrive", "boss_judge", "judge_attack", "judge_half", "hollow", "hollow_front", "hollow_nobody", "hollow_fall", "hollow_wait",
];

/// What she says when somebody has picked up. (Whoever has brought all of his postcards home is
/// going to need another one: it is this line and nothing else.)
const ANSWER: &str = "hollow_answer";
const CARDS: &str = "hollow_cards";

/// How long it takes to say a line, if anybody has written it (s).
pub fn how_long(id: &str) -> Option<f32> {
    script().iter().find(|p| p.id == id).map(|p| p.secs)
}

/// Each time she has already remarked on something in this run, she is this much less likely to
/// do it again. (Only Dot. The Judge, the Rover, the man with the coat and The Static are part
/// of what is happening; she is somebody watching it.)
const TIRED: f32 = 0.5;

fn rule(when: &str) -> Option<&'static Rule> {
    RULES.iter().find(|r| r.when == when)
}

/// A pack of cards: everything once, in any order, and then shuffled, but never the same one
/// twice running. A card is only out of the pack when it has been heard: most things that
/// somebody wanted to say are never said.
#[derive(Default)]
struct Bag {
    left: Vec<usize>,
    last: Option<usize>,
}

impl Bag {
    fn look(&mut self, of: &[usize]) -> Option<usize> {
        if self.left.is_empty() {
            self.left = of.to_vec();
        }
        let fresh: Vec<usize> = self.left.iter().copied().filter(|p| Some(*p) != self.last || self.left.len() == 1).collect();
        fresh.get((rand::random::<f32>() * fresh.len() as f32) as usize).copied()
    }

    fn heard(&mut self, part: usize) {
        self.left.retain(|p| *p != part);
        self.last = Some(part);
    }
}

/// Something somebody would like to say.
#[derive(Clone, Copy)]
struct Wish {
    part: usize,
    rank: u8,
    at: f32,
    until: f32,
    pan: f32,
    db: f32,
}

/// Something being said.
#[derive(Clone, Copy)]
struct Said {
    part: usize,
    rank: u8,
    to: f32,
}

/// What a caption needs to know.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Caption {
    pub who: Who,
    pub text: &'static str,
    pub hint: Option<&'static str>,
}

/// Whether he has a page in front of him, and whether the world waits while he reads it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Reading {
    #[default]
    Nothing,
    /// The world has stopped for it.
    AtLeisure,
    /// In company it does not.
    InAHurry,
}

/// Who is on the air, who is waiting, and what has been said already.
#[derive(Resource)]
pub struct Control {
    /// His watch. It stands still while the game does.
    now: f32,
    reading: Reading,
    wishes: Vec<Wish>,
    said: Option<Said>,
    /// When somebody last stopped talking, and when small talk is next in order.
    hush: f32,
    chat: f32,
    /// Seconds of the last minute, more or less, in which there was a voice in his ear.
    air: f32,
    bags: HashMap<&'static str, Bag>,
    rested: HashMap<&'static str, f32>,
    /// How often each kind of moment has been remarked on in this run.
    told: HashMap<&'static str, i32>,
    /// The last thing each of them said.
    last: HashMap<&'static str, usize>,
    /// Lines said, for the log and the smoke; and how often somebody was cut off in one, for the
    /// strip it is printed on.
    pub count: u32,
    pub cut: u32,
}

impl Default for Control {
    fn default() -> Self {
        Control { now: 100.0, reading: Reading::Nothing, wishes: Vec::new(), said: None, hush: 0.0, chat: 0.0, air: 0.0, bags: HashMap::new(), rested: HashMap::new(), told: HashMap::new(), last: HashMap::new(), count: 0, cut: 0 }
    }
}

impl Control {
    /// Something happened that somebody might remark on.
    pub fn moment(&mut self, when: &str) {
        self.moment_from(when, 0.0, 0.0);
    }

    /// The same, from somebody who is standing over there.
    fn moment_from(&mut self, when: &str, pan: f32, db: f32) {
        let Some(rule) = rule(when) else { return };
        if self.rested.get(rule.when).is_some_and(|t| *t > self.now) || self.wishes.iter().any(|w| script()[w.part].when == when) {
            return;
        }
        let of: Vec<usize> = script().iter().enumerate().filter(|(_, p)| p.when == when).map(|(i, _)| i).collect();
        let Some(first) = of.first() else { return };
        let told = self.told.get(rule.when).copied().unwrap_or(0);
        let worn = if script()[*first].who == Who::Dot && rule.rank < 7 { TIRED.powi(told) } else { 1.0 };
        if rand::random::<f32>() >= rule.odds * worn {
            // not this time, and not in a moment either
            self.rested.insert(rule.when, self.now + 0.4 * rule.rest);
            return;
        }
        let Some(part) = self.bags.entry(rule.when).or_default().look(&of) else { return };
        self.wish(part, rule, pan, db);
    }

    /// One line in particular.
    pub fn line(&mut self, id: &str) {
        self.line_from(id, 0.0, 0.0);
    }

    /// The same, from somebody who is over there.
    pub fn line_from(&mut self, id: &str, pan: f32, db: f32) {
        let Some(part) = script().iter().position(|p| p.id == id) else { return };
        if let Some(rule) = rule(&script()[part].when) {
            self.wish(part, rule, pan, db);
        }
    }

    fn wish(&mut self, part: usize, rule: &Rule, pan: f32, db: f32) {
        let at = self.now + rule.late;
        self.wishes.push(Wish { part, rank: rule.rank, at, until: at + rule.fresh, pan, db });
    }

    /// Another scene: nobody finishes what they wanted to say. Says whether somebody has to be
    /// stopped in the middle of a word.
    pub fn forget(&mut self) -> bool {
        self.wishes.clear();
        self.stop()
    }

    /// Not another word of what is being said. (What is still to be said is.)
    fn stop(&mut self) -> bool {
        let cut = self.said.take().is_some();
        if cut {
            (self.cut, self.hush) = (self.cut + 1, self.now);
        }
        cut
    }

    /// Things have moved on: of what is still waiting to be said, only this much matters.
    fn keep(&mut self, matters: impl Fn(&str, u8) -> bool) {
        self.wishes.retain(|w| matters(&script()[w.part].when, w.rank));
    }

    /// Another day: everything is worth a word again.
    fn afresh(&mut self) {
        self.told.clear();
    }

    /// Whether anybody is talking, or is about to.
    pub fn busy(&self) -> bool {
        self.said.is_some()
    }

    pub fn caption(&self) -> Option<Caption> {
        let p = &script()[self.said?.part];
        Some(Caption { who: p.who, text: &p.text, hint: p.hint.as_deref() })
    }

    /// What is in somebody's mouth: what he is saying, or is about to, or last said.
    pub fn words_of(&self, who: Who) -> Option<&'static str> {
        let his = |p: &usize| script()[*p].who == who;
        let now = self.said.map(|s| s.part).filter(his);
        let soon = self.wishes.iter().map(|w| w.part).find(his);
        now.or(soon).or(self.last.get(who.label()).copied()).map(|p| script()[p].text.as_str())
    }

    /// Time passes; perhaps somebody speaks.
    pub fn tick(&mut self, dt: f32) -> Option<Cmd> {
        self.now += dt;
        let now = self.now;
        if self.said.is_some_and(|s| now >= s.to) {
            let part = self.said.take().map(|s| &script()[s.part]);
            self.hush = now;
            if part.is_some_and(|p| p.when == "humming") {
                // somebody clears their throat
                self.line("hum_sorry");
            }
        }
        let on_air = self.said.is_some_and(|s| script()[s.part].who.radio());
        self.air = (self.air + if on_air { dt } else { 0.0 }) * (-dt / 60.0).exp();
        // While he reads she does not start on him, unless it cannot wait. If the world has
        // stopped as well, nothing she had to say has gone stale when he looks up; and a lesson
        // keeps in any case.
        let reading = self.reading;
        let can_wait = |w: &Wish| reading != Reading::Nothing && script()[w.part].who == Who::Dot && w.rank < 8;
        for w in self.wishes.iter_mut().filter(|w| can_wait(w)) {
            if reading == Reading::AtLeisure || script()[w.part].hint.is_some() {
                (w.at, w.until) = (w.at + dt, w.until + dt);
            }
        }
        self.wishes.retain(|w| w.until > now);
        let quiet = now - self.hush;
        let may = |w: &Wish| {
            if can_wait(w) {
                return false;
            }
            let radio = script()[w.part].who.radio();
            // the more has been said, the better a reason it takes to say more
            if radio && self.air > room(w.rank) {
                return false;
            }
            match self.said {
                Some(s) => w.rank >= s.rank + 2,
                None if w.rank >= NEWS => quiet > 0.25,
                None => quiet > 1.4 && (w.rank > SMALL_TALK || !radio || self.chat <= now),
            }
        };
        let (i, w) = self
            .wishes
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, w)| w.at <= now && may(w))
            .max_by(|(_, a), (_, b)| a.rank.cmp(&b.rank).then(b.at.total_cmp(&a.at)))?;
        self.wishes.remove(i);
        let p = &script()[w.part];
        // (the finger on the button takes a moment, at both ends)
        let button = if p.who.radio() { 0.30 } else { 0.05 };
        self.said = Some(Said { part: w.part, rank: w.rank, to: now + p.secs + button });
        self.count += 1;
        self.last.insert(p.who.label(), w.part);
        if let Some(rule) = rule(&p.when) {
            self.rested.insert(rule.when, now + rule.rest);
            self.bags.entry(rule.when).or_default().heard(w.part);
            *self.told.entry(rule.when).or_default() += 1;
        }
        if p.who == Who::Dot {
            self.chat = now + p.secs + 36.0 + 30.0 * rand::random::<f32>();
        }
        crate::playlog::line(format!("VOICE {}: {}", p.id, p.text));
        let Some(reel) = p.reel else {
            return p.who.radio().then(|| Cmd::Play(Cue::new(Sfx::RadioOn)));
        };
        Some(Cmd::Say(Line { reel, db: p.who.db() + w.db, pan: w.pan, late: 0.0, radio: p.who.radio() }))
    }
}

// ---------------------------------------------------------------------------------------------
// The calls
// ---------------------------------------------------------------------------------------------

/// Everything that anybody might have something to say about.
#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub struct Stage<'w, 's> {
    state: Option<Res<'w, State<AppState>>>,
    phase: Res<'w, RunPhase>,
    run: Option<Res<'w, RunState>>,
    ended: Option<Res<'w, ResultsData>>,
    ring: Option<Res<'w, Orbit>>,
    shop: Res<'w, ShopPanel>,
    chest: Res<'w, ChestPanel>,
    comet: Option<Res<'w, crate::comet::Comet>>,
    lesson: Option<Res<'w, crate::tutorial::Tutorial>>,
    event: Option<Res<'w, crate::events::Event>>,
    me: Query<'w, 's, (&'static Player, &'static PlayerState), With<LocalPlayer>>,
    everyone: Query<'w, 's, &'static PlayerState>,
    bosses: Query<'w, 's, (Entity, &'static Boss, &'static Transform, &'static crate::bosses::Fight)>,
    hush: Option<Res<'w, crate::bosses::Hush>>,
    crowd: Query<'w, 's, &'static Enemy, (Without<Boss>, Without<Pot>)>,
    ear: Ear<'w, 's>,
}

/// How things stood a frame ago.
#[derive(Default)]
pub struct Seen {
    /// Which run and which world of it.
    at: Option<(u64, usize)>,
    /// How the last one ended, if one has.
    died: bool,
    dead: bool,
    rang: bool,
    boss: bool,
    felled: bool,
    haunted: bool,
    night: bool,
    clock: bool,
    results: bool,
    booted: bool,
    /// Whether anybody has said anything to the turtle yet.
    answered: bool,
    /// Seconds: in the air, standing still, with nobody near, until the next whisper, until
    /// somebody in the kitchen would say something again.
    aloft: f32,
    still: f32,
    lull: f32,
    whisper: f32,
    kitchen: f32,
    /// ...and until somebody next counts the crowd.
    census: f32,
    near: usize,
    rings: u32,
    combos: u32,
    evolved: usize,
    owns: [bool; 2],
    shopping: Option<usize>,
    chest: bool,
    caged: bool,
    /// The last thing the sky did that has been remarked on (its seed).
    sky: Option<u32>,
    /// Astronauts there are, and how many of them are down.
    crew: (usize, usize),
    bosses: HashMap<Entity, (BossKind, u8, Vec3)>,
}

/// Seconds into a world within which nobody in his right mind rings.
const SO_SOON: f32 = 75.0;
/// Bodies in the ring at which it is worth mentioning.
const RINGS: [u32; 2] = [90, 320];

/// Watch the game, and tell the director what just happened. Then let him work.
pub fn cue_the_actors(
    desk: Res<Desk>,
    time: Res<Time<Real>>,
    stage: Stage,
    mut save: ResMut<MetaSave>,
    mut control: ResMut<Control>,
    mut mic: ResMut<Mic>,
    (mut gone, mut sounds, mut coop, mut knocks, mut began): (MessageReader<Gone>, MessageReader<SfxMsg>, MessageReader<CoopFxMsg>, MessageReader<Knock>, MessageReader<Began>),
    client: Res<crate::net::NetRole>,
    card: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    mut was: Local<Seen>,
) {
    let was = &mut *was;
    let paused = *stage.phase == RunPhase::Paused;
    let dt = if paused { 0.0 } else { time.delta_secs().min(0.1) };
    let state = stage.state.as_ref().map_or(AppState::InRun, |s| *s.get());
    control.reading = match *stage.phase {
        RunPhase::LevelUp | RunPhase::Modal if state == AppState::InRun => if client.is_networked() { Reading::InAHurry } else { Reading::AtLeisure },
        _ => Reading::Nothing,
    };
    // (nobody has been standing about for as long as he has been reading)
    let field = if control.reading == Reading::AtLeisure { 0.0 } else { dt };
    let heard: Vec<Sfx> = sounds.read().map(|s| s.0).collect();
    let launched: Vec<Heft> = gone.read().filter(|g| g.wait <= 0.0).map(|g| g.heft).collect();
    let mates: Vec<CoopFx> = coop.read().map(|m| m.fx).collect();
    let begun: Vec<Began> = began.read().copied().collect();
    let bumped = knocks.read().last().is_some_and(|k| !k.again);

    match state {
        AppState::InRun => {
            if let (Some(run), Ok((p, ps))) = (&stage.run, stage.me.single()) {
                if ps.dead {
                    // (how to go on is for somebody who is going on: it is told him next time)
                    control.keep(|when, _| when != "first");
                }
                in_the_field(&stage, run, p, ps, was, &mut control, &mut save, *client, field, (&heard, &launched, &mates, &begun), &desk);
            }
            was.results = false;
        }
        AppState::Results => {
            if !std::mem::replace(&mut was.results, true) {
                if leaves_the_field(stage.run.as_ref().and_then(|r| r.result), &mut control) {
                    desk.say(Cmd::Quiet);
                }
                if let (Some(run), Some(end)) = (&stage.run, &stage.ended) {
                    if run.stage == crate::content::journey::HOME && run.result == Some(RunResult::Victory) {
                        // (she has said what there was to say)
                        control.forget();
                    } else {
                        the_results(run.result, end.time, &save, stage.ring.as_deref(), &mut control);
                    }
                    was.died = run.result == Some(RunResult::Death);
                }
                was.at = None;
            }
        }
        _ => {
            if was.at.take().is_some() || std::mem::take(&mut was.results) {
                // back to the menu: whoever was in the middle of something stops
                if control.forget() {
                    desk.say(Cmd::Quiet);
                }
                was.kitchen = 14.0;
            }
            let hello = !was.booted;
            the_kitchen(was, &mut control, &save, bumped, dt);
            if hello && crate::ignition::by_hand(card.as_deref()) {
                control.moment("by_hand");
            }
        }
    }

    if let Some(cmd) = control.tick(dt) {
        desk.say(cmd);
    }
    if mic.busy != control.busy() {
        mic.busy = control.busy();
    }
}

/// The title screen is a kitchen at three in the morning, with a radio in it that somebody
/// forgot to switch off. He bumps the glass (`turtle`, where it is heard as it is seen), and
/// sometimes whoever is up with him has something to say to that.
fn the_kitchen(was: &mut Seen, control: &mut Control, save: &MetaSave, bumped: bool, dt: f32) {
    if !std::mem::replace(&mut was.booted, true) {
        // (it is morning there, once he has been home)
        control.moment(if save.home.times > 0 { "day" } else { "boot" });
        was.kitchen = 5.0;
    }
    was.kitchen -= dt;
    // (and nobody is in the kitchen any more: the two of them are on the hill)
    if !bumped || was.kitchen > 0.0 || control.busy() || save.home.times > 0 {
        return;
    }
    was.kitchen = 30.0 + 22.0 * rand::random::<f32>();
    if !std::mem::replace(&mut was.answered, true) {
        // the first time he is always answered, and whoever has never been out there yet hears
        // from it who is waiting for whom
        if save.counters.runs_started == 0 {
            control.line("kitchen_1");
        } else {
            control.moment("title");
        }
        return;
    }
    match rand::random::<f32>() {
        d if d < 0.55 => control.moment("title"),
        d if d < 0.80 => control.moment("kitchen_hum"),
        // and sometimes he gets no answer
        _ => {}
    }
}

/// He has left the field, whatever there was to say about it. (Except goodbye.) Says whether somebody
/// has to be stopped in the middle of a word: a joiner who walks out, or loses his host, is on this
/// page at once, and had her explaining his weapon to him over the receipt.
fn leaves_the_field(ending: Option<RunResult>, control: &mut Control) -> bool {
    if matches!(ending, Some(RunResult::Abandoned) | None) {
        return control.forget(); // (he has hung up on her)
    }
    control.keep(|_, rank| rank >= 9);
    let lesson = control.caption().is_some_and(|c| c.hint.is_some());
    lesson && control.stop()
}

/// What she makes of it: how it ended, and how long he was there for it (a joiner's own share of
/// the clock, which is what his record is kept of).
fn the_results(ending: Option<RunResult>, secs: f32, save: &MetaSave, ring: Option<&Orbit>, control: &mut Control) {
    let best = secs + 0.5 >= save.counters.furthest_secs && save.counters.runs_started > 1;
    let ring = ring.map_or(0, |r| r.count);
    control.moment(match ending {
        Some(RunResult::Victory) => "won",
        // (he hung up on her)
        Some(RunResult::Abandoned) | None => return,
        _ if best => "results_best",
        _ if secs < 100.0 => "results_short",
        _ if ring >= RINGS[0] || secs > 420.0 => "results_long",
        _ => return,
    });
}

#[allow(clippy::too_many_arguments)]
fn in_the_field(
    stage: &Stage,
    run: &RunState,
    p: &Player,
    ps: &PlayerState,
    was: &mut Seen,
    control: &mut Control,
    save: &mut ResMut<MetaSave>,
    role: crate::net::NetRole,
    dt: f32,
    (heard, launched, mates, begun): (&[Sfx], &[Heft], &[CoopFx], &[Began]),
    desk: &Desk,
) {
    let world = run.planet();
    let boss = crate::content::enemies::stage_boss(world);
    let lesson = stage.lesson.as_ref().is_some_and(|t| t.early());
    let crew = (stage.everyone.iter().count(), stage.everyone.iter().filter(|p| p.dead).count());

    // ---- a new world, or the same one again
    let at = (run.run_seed, run.stage);
    if was.at != Some(at) {
        let onward = was.at.is_some_and(|(seed, _)| seed == run.run_seed);
        let (fled, died, booted) = (onward && was.haunted, was.died, was.booted);
        if !onward {
            control.afresh();
        }
        if control.forget() {
            desk.say(Cmd::Quiet);
        }
        *was = Seen { at: Some(at), booted, crew, whisper: 9.0, evolved: evolved(ps), owns: owns(ps), caged: save.counters.chimp_freed, ..Seen::default() };
        was.combos = stage.comet.as_ref().map_or(0, |c| c.fires);
        was.rings = stage.ring.as_ref().map_or(0, |r| r.count);
        // whether he has never been here: nobody has come through the door before this one, or he has
        // now, for the first time
        let new_to_him = run.stage > 0 && !save.counters.behind(world) && save.counters.doors.get(&crate::content::journey::stop(run.stage - 1).world).is_none_or(|n| *n < 2);
        if lesson {
            // (she has a lesson to give)
        } else if crate::lunch::packed(run) && ps.lunch != crate::lunch::Lunch::Eaten && run.total_elapsed < crate::config::DROPIN_MIN_ELAPSED {
            control.moment("lunch");
        } else if fled {
            control.moment("static_over");
        } else if !onward && crew.0 > 1 && rand::random::<f32>() < 0.5 {
            control.moment("coop_join");
        } else if !onward && save.home.asleep {
            // he wakes up, and she has something to say to that, once
            let by = save.runs.last().and_then(|r| r.got_by);
            control.line(crate::garden::remarks::wakes(&mut save.home, by, rand::random()));
        } else if !onward && died && rand::random::<f32>() < 0.4 {
            control.moment("rewind");
        } else {
            control.moment(match world {
                PlanetKind::Moon => "start_moon",
                PlanetKind::Mars => "start_mars",
                PlanetKind::DarkMoon => "start_dark",
                PlanetKind::Pebble if new_to_him => "land_pebble",
                PlanetKind::Brrrr9 if new_to_him => "land_brrrr",
                PlanetKind::Pebble => "start_pebble",
                PlanetKind::Brrrr9 => "start_brrrr",
                // (what is said at Home and in the camp is not said by a rule about landings)
                PlanetKind::Home | PlanetKind::Camp => return,
            });
        }
        return;
    }

    // ---- at Home, and in the camp, nobody has anything to say about a horde, a clock or a chest
    if run.nobody_fights() {
        return;
    }

    // ---- his last word
    let dead = *stage.phase == RunPhase::Dead;
    if dead && !std::mem::replace(&mut was.dead, true) {
        if control.forget() {
            desk.say(Cmd::Quiet);
        }
        if run.result == Some(RunResult::Death) {
            let gloats = stage.bosses.iter().any(|b| b.1.kind == BossKind::Anubot);
            control.moment(if gloats && rand::random::<f32>() < 0.6 { "judge_wins" } else { "death" });
        }
    }
    if dead {
        return;
    }

    // ---- somebody is at the door
    if run.rung.is_some() && !std::mem::replace(&mut was.rang, true) && !run.nobody_fights() {
        control.moment(if run.elapsed < SO_SOON { "rang_early" } else { "rang" });
    }

    // ---- the big ones
    if run.boss_spawned && !std::mem::replace(&mut was.boss, true) {
        match boss {
            BossKind::Anubot => {
                control.moment("judge_arrive");
                control.moment("boss_judge");
            }
            BossKind::HollowCosmonaut => control.moment("hollow"),
            _ => control.moment("boss_worm"),
        }
    }
    if run.boss_dead && !std::mem::replace(&mut was.felled, true) {
        control.keep(|when, _| !ARRIVALS.contains(&when));
        match boss {
            BossKind::Anubot => {
                control.moment("judge_down_voice");
                control.moment("judge_down");
                control.moment("door");
            }
            // (nobody makes a remark about a door)
            BossKind::HollowCosmonaut => control.moment("hollow_gone"),
            _ => {
                control.moment("boss_down");
                control.moment("door");
            }
        }
    }
    let there = |pos: Vec3| {
        let (pan, db) = stage.ear.place(pos);
        (0.6 * pan, 0.35 * db)
    };
    for (e, boss, tf, fight) in &stage.bosses {
        let before = was.bosses.insert(e, (boss.kind, boss.phase, tf.translation));
        let (pan, db) = there(tf.translation);
        match (boss.kind, before) {
            (BossKind::RoverGoneWrong, None) => {
                control.moment_from("rover_arrive", pan, db);
                control.moment("rover");
            }
            // (the first of them is a lesson)
            (BossKind::CraterpillarJr, None) if !stage.lesson.as_ref().is_some_and(|t| t.active) => control.moment("mini"),
            (BossKind::WelcomeCommittee, None) => control.moment("tube"),
            (BossKind::Prospector9, None) => control.moment("drill"),
            (BossKind::PartyLine, None) => control.moment("phone"),
            (BossKind::Ballerina, None) => control.moment("doll"),
            // he has been sitting there for a while now
            (BossKind::HollowCosmonaut, _) if fight.is(boss.kind, Does::Wait, Step::Strike) && fight.t > 14.0 => control.moment("hollow_wait"),
            (BossKind::Anubot, Some((_, phase, _))) if phase == 0 && boss.phase > 0 => control.moment_from("judge_half", pan, db),
            _ => {}
        }
    }
    was.bosses.retain(|e, (kind, _, pos)| {
        let here = stage.bosses.contains(*e);
        if !here && *kind == BossKind::RoverGoneWrong {
            let (pan, db) = there(*pos);
            control.moment_from("rover_down", pan, db);
        }
        here
    });
    for b in begun {
        let (pan, db) = there(b.dir * 60.0);
        match (b.kind, b.fight.step, b.fight.does(b.kind)) {
            (BossKind::Anubot, Step::Warn, Does::Gavel | Does::Verdict | Does::Objection) => control.moment_from("judge_attack", pan, db),
            (BossKind::RoverGoneWrong, Step::Warn, Does::Stomp | Does::Rush) => control.moment_from("rover_attack", pan, db),
            (BossKind::Prospector9, Step::Strike, Does::Through) => control.moment("drill_through"),
            (BossKind::PartyLine, Step::Strike, Does::Surprised) => control.moment("phone_up"),
            // (whoever has not found out by the second time he stops)
            (BossKind::HollowCosmonaut, Step::Warn, Does::Walk) if b.fight.phase == 0 && b.fight.n >= 9 => control.moment("hollow_front"),
            (BossKind::HollowCosmonaut, Step::Enter, _) if b.fight.phase == 1 => control.moment("hollow_nobody"),
            (BossKind::HollowCosmonaut, Step::Enter, _) if b.fight.phase == 2 => control.moment("hollow_fall"),
            (BossKind::HollowCosmonaut, Step::Strike, Does::Leave) => control.line(if save.home.cards == crate::garden::postcards::ALL { CARDS } else { ANSWER }),
            _ => {}
        }
    }
    // Everything on the planet has stopped, and so does everybody who had something to say about it
    if stage.hush.as_ref().is_some_and(|h| h.0) {
        control.keep(|when, _| when.starts_with("hollow_"));
        return;
    }

    // ---- The Static, which would like a word with him
    if run.static_active {
        if !std::mem::replace(&mut was.haunted, true) {
            control.moment("static");
            was.whisper = 9.5;
        }
        was.whisper -= dt;
        if was.whisper <= 0.0 {
            was.whisper = 13.0 + 10.0 * rand::random::<f32>();
            control.moment("static_voice");
        }
    } else if run.timer < 46.0 && run.elapsed > 30.0 && !std::mem::replace(&mut was.clock, true) {
        control.moment("clock");
    }

    // ---- him
    if ps.hp < 0.25 * ps.stats.max_hp && !ps.dead && ps.hp > 0.0 {
        control.moment("low");
    }
    was.aloft = if p.grounded { 0.0 } else { was.aloft + dt };
    if was.aloft > 2.4 {
        control.moment("fly");
    }
    was.census -= dt;
    if was.census <= 0.0 {
        was.census = 0.5;
        was.near = stage.crowd.iter().filter(|e| e.dir.dot(p.dir) > 0.94).count();
    }
    was.lull = if was.near <= 3 { was.lull + dt } else { 0.0 };
    was.still = if p.vel_t.length() < 0.4 && was.near == 0 { was.still + dt } else { 0.0 };
    if was.still > 11.0 {
        control.moment("idle");
    }
    // (the night that belongs to the place: not the one that is over in half a minute)
    let night = crate::daynight::Sun::over(run).is_night(p.dir);
    if night && !was.night && run.elapsed > 20.0 {
        control.moment("night");
    }
    was.night |= night;

    // ---- the sky does something
    if let Some(on) = stage.event.as_ref().and_then(|e| e.now()) {
        if on.age >= on.row().dot && was.sky != Some(on.seed) {
            was.sky = Some(on.seed);
            // (whoever joins in the middle of it has missed what there was to say)
            if on.age < on.row().dot + 1.5 {
                control.moment(on.row().flag);
            }
        }
    }

    // ---- company
    if crew.0 > 1 && crew.1 > was.crew.1 && crew.1 < crew.0 {
        control.moment("coop_down");
    }
    was.crew = crew;
    for m in mates {
        match m {
            CoopFx::Revived { .. } => control.moment("coop_up"),
            CoopFx::DropIn { .. } => control.moment("coop_join"),
            _ => {}
        }
    }

    // ---- things she cannot leave alone
    if launched.iter().any(|h| *h != Heft::Crowd) {
        control.moment("orbit");
    }
    let rings = stage.ring.as_ref().map_or(0, |r| r.count);
    if RINGS.iter().any(|n| was.rings < *n && rings >= *n) {
        control.moment("ring");
    }
    was.rings = rings;
    let combos = stage.comet.as_ref().map_or(0, |c| c.fires);
    if combos > was.combos {
        control.moment("comet");
    }
    was.combos = combos;
    let evo = evolved(ps);
    if evo > was.evolved {
        control.moment("evolve");
    }
    was.evolved = evo;
    let owns = owns(ps);
    for (i, when) in ["whoopee", "meatball"].into_iter().enumerate() {
        if owns[i] && !was.owns[i] {
            control.moment(when);
        }
    }
    was.owns = owns;
    if heard.contains(&Sfx::Chomp) {
        control.moment("mimic");
    }
    if was.chest && !stage.chest.open {
        control.moment("chest");
    }
    was.chest = stage.chest.open;
    if save.counters.chimp_freed && !was.caged {
        control.moment("cage");
    }
    was.caged = save.counters.chimp_freed;

    // ---- a man with a coat
    let sold = stage.shop.open.then(|| stage.shop.offers.iter().filter(|o| o.3).count());
    match (was.shopping, sold) {
        (None, Some(_)) => {
            // (he can hear how much somebody jingles)
            let broke = stage.shop.offers.iter().filter(|o| !o.3).all(|o| o.2 > ps.gold);
            control.moment_from(if broke { "shady_broke" } else { "shady_hello" }, -0.25, 0.0);
        }
        (Some(a), Some(b)) if b > a => control.moment_from("shady_buy", -0.25, 0.0),
        (Some(_), Some(_)) if heard.contains(&Sfx::Deny) => control.moment_from("shady_broke", -0.25, 0.0),
        (Some(_), None) => {
            control.moment_from("shady_bye", -0.25, -2.0);
            control.moment("shop");
        }
        _ => {}
    }
    was.shopping = sold;

    // ---- and what she is really calling about: when nobody is trying to kill him, or when it
    // has been so long that it cannot wait
    let rested = |c: &Control, when: &str| c.rested.get(when).is_none_or(|t| *t <= c.now);
    let calm = was.lull > 3.0 || (run.elapsed > 200.0 && was.near < 14 && rested(control, "turtle"));
    if calm && run.elapsed > 62.0 && !lesson && !run.static_active && stage.bosses.is_empty() && control.chat <= control.now && control.wishes.is_empty() && !control.busy() && rested(control, "turtle") {
        if rand::random::<f32>() < 0.12 && rested(control, "humming") {
            control.moment("humming");
            control.rested.insert("turtle", control.now + 40.0);
        } else {
            // these are in order: it is one long letter
            let n = save.counters.turtle_reports;
            control.line(&format!("turtle_{:02}", n % 10 + 1));
            control.rested.insert("turtle", control.now + 80.0);
            if role != crate::net::NetRole::Client {
                save.counters.turtle_reports = n + 1;
            }
        }
    }
}

fn evolved(ps: &PlayerState) -> usize {
    ps.weapons.iter().filter(|w| w.kind.is_evolution()).count()
}

fn owns(ps: &PlayerState) -> [bool; 2] {
    let has = |k: WeaponKind| ps.weapons.iter().any(|w| w.kind == k);
    [has(WeaponKind::SonicWhoopee), has(WeaponKind::MeatballComet)]
}

// ---------------------------------------------------------------------------------------------
// Proof
// ---------------------------------------------------------------------------------------------

/// Ten minutes as they usually go. Returns how many lines there were and how much of the time
/// somebody was talking.
fn an_ordinary_run() -> (usize, f32) {
    let (mut c, mut lines, mut talk) = (Control::default(), 0, 0.0f32);
    // first at, and every so often until
    #[rustfmt::skip]
    let day: &[(&str, f32, f32, f32)] = &[
        ("start_moon", 0.0, 1e9, 1.0), ("orbit", 40.0, 22.0, 470.0), ("comet", 30.0, 25.0, 600.0), ("chest", 35.0, 48.0, 480.0),
        ("fly", 20.0, 17.0, 600.0), ("low", 95.0, 70.0, 600.0), ("ring", 130.0, 260.0, 600.0), ("night", 150.0, 240.0, 600.0),
        ("mini", 180.0, 180.0, 400.0), ("evolve", 290.0, 130.0, 600.0), ("shady_hello", 210.0, 200.0, 480.0), ("shady_buy", 214.0, 200.0, 480.0),
        ("shady_buy", 218.0, 200.0, 480.0), ("shady_bye", 222.0, 200.0, 480.0), ("shop", 222.0, 200.0, 480.0), ("mimic", 330.0, 1e9, 600.0),
        ("cage", 260.0, 1e9, 600.0), ("turtle", 64.0, 4.0, 470.0), ("boss_worm", 480.0, 1e9, 600.0), ("boss_down", 562.0, 1e9, 600.0), ("door", 562.0, 1e9, 600.0),
        ("eclipse", 128.0, 1e9, 600.0), ("stars", 372.0, 1e9, 600.0),
    ];
    const STEP: f32 = 0.05;
    for tick in 0..(600.0 / STEP) as usize {
        let t = tick as f32 * STEP;
        for (when, from, every, to) in day {
            if t >= *from && t < *to && (t - from) % every < STEP {
                c.moment(when);
            }
        }
        let before = c.count;
        c.tick(STEP);
        lines += (c.count - before) as usize;
        talk += if c.busy() { STEP } else { 0.0 };
    }
    (lines, talk / 600.0)
}

/// Every line belongs to a rule and every rule has a line; if there are voices at all then
/// everybody has theirs; in an hour of everything happening at once nobody talks over anybody
/// they should not, and nobody repeats themselves; and most of an ordinary run is quiet.
pub fn self_check() -> Result<(), String> {
    let all = script();
    if all.len() < 100 {
        return Err(format!("the script has {} lines", all.len()));
    }
    for p in all {
        if rule(&p.when).is_none() {
            return Err(format!("nobody knows when to say {:?}", p.id));
        }
        if !reels().all("v_boot_1").is_empty() && p.reel.is_none() != p.later {
            return Err(if p.later { format!("{:?} has been recorded, and is still marked for later", p.id) } else { format!("nobody has recorded {:?}", p.id) });
        }
        // (the typeface has no curly quotes, dashes or ellipses to speak of)
        if !p.text.is_ascii() || p.hint.as_ref().is_some_and(|h| !h.is_ascii()) {
            return Err(format!("{:?} cannot be printed: {}", p.id, p.text));
        }
    }
    // (two of us have the same idea for a name, and then one of them says the other's line)
    let twice = |names: &[&str]| names.iter().enumerate().find(|(i, n)| names[..*i].contains(*n)).map(|(_, n)| n.to_string());
    let (ids, moments): (Vec<&str>, Vec<&str>) = (all.iter().map(|p| p.id.as_str()).collect(), RULES.iter().map(|r| r.when).collect());
    if let Some(name) = twice(&ids).or_else(|| twice(&moments)) {
        return Err(format!("two lines, or two rules, are called {name:?}"));
    }
    for r in RULES {
        let optional = matches!(r.when, "humming" | "kitchen_hum");
        if !optional && !all.iter().any(|p| p.when == r.when) {
            return Err(format!("there is a rule for {:?} and nothing to say", r.when));
        }
    }
    if let Some(id) = ["hum_sorry", "kitchen_1", ANSWER, CARDS].iter().find(|id| !all.iter().any(|p| p.id == **id)) {
        return Err(format!("somebody asks for {id:?}, and there is no such line"));
    }
    // the title, the first time the game is ever opened: she picks up, he bumps the glass, and he
    // is told who is coming
    let (mut c, mut was, mut told) = (Control::default(), Seen::default(), Vec::new());
    for tick in 0..20 * 12 {
        the_kitchen(&mut was, &mut c, &MetaSave::default(), tick == 20 * 7, 0.05);
        c.tick(0.05);
        let id = c.said.map(|s| all[s.part].id.as_str());
        if id.is_some() && id != told.last().copied() {
            told.extend(id);
        }
    }
    if told != ["boot_1", "kitchen_1"] {
        return Err(format!("the title opens with {told:?}"));
    }
    // a boss who fell before anybody had got round to announcing him
    let mut c = Control::default();
    ARRIVALS.iter().chain(&["boss_down"]).filter_map(|w| rule(w)).for_each(|r| {
        let part = all.iter().position(|p| p.when == r.when);
        c.wish(part.unwrap_or(0), r, 0.0, 0.0);
    });
    let wished = c.wishes.len();
    c.keep(|when, _| !ARRIVALS.contains(&when));
    if wished != ARRIVALS.len() + 1 || c.wishes.len() != 1 {
        return Err(format!("{} of {wished} things are left to say about a boss who is gone", c.wishes.len()));
    }
    // he leaves: a lesson is over in the middle of a word, however it ended; anything else only if
    // he has hung up on her
    for (id, ending, stops) in [("first_2", RunResult::Victory, true), ("first_2", RunResult::Abandoned, true), ("down_1", RunResult::Victory, false), ("down_1", RunResult::Abandoned, true)] {
        let mut c = Control::default();
        c.line(id);
        for _ in 0..200 {
            if !c.busy() {
                c.tick(0.05);
            }
        }
        let on = c.busy();
        if !on || leaves_the_field(Some(ending), &mut c) != stops || c.busy() == stops {
            return Err(format!("{id:?} on the air ({on}), and the run is over, {ending:?}: it is {}", if c.busy() { "still on" } else { "off" }));
        }
    }
    // ...and what is said over his body is said, whatever it was she was explaining when he fell
    let mut c = Control::default();
    c.line("first_2");
    (0..80).for_each(|_| _ = c.tick(0.05));
    let lesson = c.busy();
    c.line("judge_wins");
    let cut = leaves_the_field(Some(RunResult::Death), &mut c);
    (0..40).for_each(|_| _ = c.tick(0.05));
    if !lesson || !cut || c.said.is_none_or(|s| script()[s.part].id != "judge_wins") {
        return Err(format!("he falls during a lesson ({lesson}, cut {cut}), and over his body is said {:?}", c.said.map(|s| &script()[s.part].id)));
    }
    // he is reading: she does not start on him, and when he looks up it is still worth saying
    let mut c = Control { reading: Reading::AtLeisure, ..Control::default() };
    c.line("first_2");
    (0..600).for_each(|_| _ = c.tick(0.05));
    let waited = !c.busy();
    c.reading = Reading::Nothing;
    (0..20).for_each(|_| _ = c.tick(0.05));
    if !waited || !c.busy() {
        return Err(format!("a lesson during a hand of cards: {}", if waited { "never given" } else { "given at once" }));
    }
    let mut c = Control::default();
    let (mut said, mut before): (Vec<(usize, f32)>, Option<Said>) = (Vec::new(), None);
    for tick in 0..60 * 60 * 20 {
        // everything there is, one thing after another, two a second; a new run every ten minutes
        if tick % (20 * 600) == 0 {
            c.afresh();
        }
        if tick % 10 == 0 {
            c.moment(RULES[(tick / 10) % RULES.len()].when);
        }
        c.tick(0.05);
        if let Some(s) = c.said.filter(|s| before.is_none_or(|b| b.part != s.part || b.to != s.to)) {
            if let Some(b) = before.filter(|b| b.to > c.now + 0.05) {
                if s.rank < b.rank + 2 {
                    return Err(format!("{:?} talks over {:?}", all[s.part].id, all[b.part].id));
                }
            }
            said.push((s.part, c.now));
        }
        before = c.said;
    }
    for r in RULES {
        let of: Vec<usize> = said.iter().map(|s| s.0).filter(|p| all[*p].when == r.when).collect();
        let kinds = all.iter().filter(|p| p.when == r.when).count();
        if kinds > 1 && of.windows(2).any(|w| w[0] == w[1]) {
            return Err(format!("{:?} is said twice running", r.when));
        }
    }
    if said.len() < 200 {
        return Err(format!("only {} lines in an hour of chaos", said.len()));
    }
    let (lines, talk) = an_ordinary_run();
    println!("  voices: {lines} lines in ten ordinary minutes, somebody talking {:.0}% of the time", talk * 100.0);
    if !(8..=42).contains(&lines) || !(0.04..0.26).contains(&talk) {
        return Err(format!("{lines} lines in ten ordinary minutes, talking {:.0}% of the time", talk * 100.0));
    }
    Ok(())
}
