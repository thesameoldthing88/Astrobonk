//! A PAD THAT PLAYS BY ITSELF (`--dev --pad "wait 2; press south; ..."`, or `--pad FILE`). It is not
//! there, but it is plugged in where a real one is (the messages `bevy_gilrs` writes), so whatever it
//! can do a hand on a sofa can do. And it knows nothing a hand does not: it goes by the finger
//! (`ui::finger`), by what is on the glass and by what stands around him. One thing after another, a
//! line or a `;` each, and what is behind a `#` is for us:
//!
//! ```text
//! wait 2                  seconds
//! press south             a button, down and up (`press north+west`: both); hold south for 1.5
//! down south / up south   one half of it
//! stick left 0 1 for 1.5  so far to the right, so far up; without `for` it stays there
//! until cards 30          a page: title join wardrobe chart tomes settings[:tab] results ground
//!                         cards chest shop offer pause down. In so many seconds, or it has failed
//! to QUESTS               the finger, with the cross, to what says so
//! take LAUNCH             the same, and YES
//! go chest                on foot, looking where he goes, and USE: chest shop greed magnet moai
//!                         microwave cage cache door ring. (What costs something he earns first)
//! near chest              the same, and no USE: as far as the words about it on the glass
//! fight 20                run about for so long; what he is asked meanwhile he answers
//! fight to cards 90       the same, until that page is up (and he answers nothing on it)
//! hands 4                 the same, until he has answered so many hands of cards
//! stay pause 1            for so long nothing else may come up; stay feet 0.5: no jump, no slide
//! expect page pause       or it has failed: page; on WORDS (the finger); says WORDS (the glass);
//!                         pad, keys (what the glass thinks he is holding); cap use G; walk 0.5;
//!                         felt 0.1, calm (the most the motors were told in the last second)
//! unplug / plug / pad 2   pulled out, put back in; from now on with the other one
//! drift left 0.2 0.1      what a worn stick says when nobody touches it
//! key KeyW [for 1]        a key of the keyboard (`key AltLeft+Enter`: one after the other, and
//!                         both down);  mouse 40 0: a hand on the mouse
//! clock 0.033             from now on so much goes by with every picture, however long that takes
//!                         to draw: for what is about tenths of a second, on any machine
//! lend 25                 gold, for what is about something else than how one comes by it; and
//! lend level              a level, for a hand of cards that waits behind whatever is up
//! shot NAME               a photograph (--photo-out PREFIX);  film on, film off: with --reel
//! say WORDS               into the log
//! end                     good night
//! ```
//!
//! `PAD OK` when it has done everything, and `PAD FAIL` with the line it could not do. A hand of
//! cards that comes up while it waits for something else it answers, does the line before once more,
//! and says so. Dev-only, and not in `headless.rs`.

use super::*;
use crate::enemies::{Enemy, SpatialHash};
use crate::interact::{Asked, ChargeShrine, ChestPanel, InteractKind, InteractPrompt, Interactable, ShopPanel};
use crate::pickups::Pickup;
use crate::planet::CurrentPlanet;
use crate::player::{CamRig, InputIntent, LocalPlayer, Player};
use crate::run::{PlayerState, RunState};
use crate::ui::finger::{route, Book, Finger, Leaf, Thing, Things};
use bevy::ecs::system::SystemParam;
use bevy::input::gamepad::{GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent, RawGamepadButtonChangedEvent, RawGamepadEvent};
use bevy::input::mouse::MouseMotion;
use bevy::input::ButtonState;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

pub fn plug_in(app: &mut App) {
    if crate::dev_flag("--pad") {
        app.insert_resource(Robot::from_args()).add_systems(PreUpdate, (play, film).chain().before(InputSystems));
        crate::ui::reel::load(app);
    }
}

// ------------------------------------------------------------------ the pad

/// It is plugged in, but there are no motors in it (`rumble`: the driver that has never heard of it
/// would stop the game).
#[derive(Component)]
pub struct NotThere;

/// A pad that nobody is holding.
#[derive(Default, Debug)]
pub struct Ghost {
    pub who: Option<Entity>,
    down: Vec<GamepadButton>,
    /// Where the sticks are pushed to, and what they say when nobody does.
    pub pushed: [Vec2; 2],
    drift: [Vec2; 2],
    said: [Vec2; 2],
}

/// Where a real one is plugged in.
#[derive(SystemParam)]
pub struct Sockets<'w> {
    plugs: MessageWriter<'w, GamepadConnectionEvent>,
    raw: MessageWriter<'w, RawGamepadEvent>,
}

impl Ghost {
    pub fn plug(&mut self, commands: &mut Commands, to: &mut Sockets) {
        let who = *self.who.get_or_insert_with(|| commands.spawn(NotThere).id());
        to.plugs.write(GamepadConnectionEvent::new(who, GamepadConnection::Connected { name: "a pad that is not there".into(), vendor_id: None, product_id: None }));
        self.said = [Vec2::ZERO; 2];
    }

    fn unplug(&mut self, to: &mut Sockets) {
        if let Some(who) = self.who {
            to.plugs.write(GamepadConnectionEvent::new(who, GamepadConnection::Disconnected));
        }
        (self.down, self.pushed) = (Vec::new(), [Vec2::ZERO; 2]);
    }

    pub fn button(&mut self, b: GamepadButton, down: bool, to: &mut Sockets) {
        let Some(who) = self.who.filter(|_| down != self.down.contains(&b)) else { return };
        if down {
            self.down.push(b);
        } else {
            self.down.retain(|o| *o != b);
        }
        to.raw.write(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(who, b, f32::from(u8::from(down)))));
    }

    pub fn let_go(&mut self, to: &mut Sockets) {
        for b in self.down.clone() {
            self.button(b, false, to);
        }
        self.pushed = [Vec2::ZERO; 2];
    }

    /// Say where the sticks are, if that is news.
    pub fn lean(&mut self, to: &mut Sockets) {
        let Some(who) = self.who else { return };
        for (i, axes) in [[GamepadAxis::LeftStickX, GamepadAxis::LeftStickY], [GamepadAxis::RightStickX, GamepadAxis::RightStickY]].into_iter().enumerate() {
            let now = if self.pushed[i] == Vec2::ZERO { self.drift[i] } else { self.pushed[i] };
            if now != self.said[i] {
                self.said[i] = now;
                for (axis, value) in axes.into_iter().zip([now.x, now.y]) {
                    to.raw.write(RawGamepadEvent::Axis(RawGamepadAxisChangedEvent::new(who, axis, value)));
                }
            }
        }
    }
}

/// The button of the cross that points there.
pub fn cross(way: Way) -> GamepadButton {
    match way {
        Way::Up => B::DPadUp,
        Way::Down => B::DPadDown,
        Way::Left => B::DPadLeft,
        Way::Right => B::DPadRight,
    }
}

// ------------------------------------------------------------------ what it is told

#[derive(Clone, PartialEq, Debug)]
enum Deed {
    Wait(f32),
    Press(Vec<GamepadButton>, f32),
    Half(Vec<GamepadButton>, bool),
    Stick { which: usize, to: Vec2, secs: Option<f32> },
    Drift(usize, Vec2),
    Until(String, f32),
    To { words: String, yes: bool },
    Go(InteractKind),
    Near(InteractKind),
    Ring,
    Fight(f32),
    FightTo(String, f32),
    Hands(u32),
    Stay(String, f32),
    Expect(String, String),
    Plug(bool),
    Pad(usize),
    Key(Vec<KeyCode>, f32),
    Mouse(Vec2),
    Clock(f32),
    /// Gold, or (`None`) what he still lacks to his next level.
    Lend(Option<u64>),
    Shot(String),
    Film(bool),
    Say(String),
    End,
}

const PAGES: [&str; 14] = ["title", "join", "wardrobe", "chart", "tomes", "settings", "results", "ground", "cards", "chest", "shop", "offer", "pause", "down"];

/// Every button by the name people have for it, and by the one Bevy has.
fn button_called(name: &str) -> Option<GamepadButton> {
    Some(match name.to_lowercase().as_str() {
        "south" => B::South,
        "east" => B::East,
        "west" => B::West,
        "north" => B::North,
        "lb" => B::LeftTrigger,
        "rb" => B::RightTrigger,
        "lt" => B::LeftTrigger2,
        "rt" => B::RightTrigger2,
        "start" | "menu" => B::Start,
        "view" => B::Select,
        "up" => B::DPadUp,
        "down" => B::DPadDown,
        "left" => B::DPadLeft,
        "right" => B::DPadRight,
        _ => return button_named(name),
    })
}

fn thing_called(name: &str) -> Option<InteractKind> {
    Some(match name {
        "chest" => InteractKind::Chest,
        "shop" => InteractKind::ShadyGuy,
        "greed" => InteractKind::GreedShrine,
        "magnet" => InteractKind::MagnetShrine,
        "moai" => InteractKind::Moai,
        "microwave" => InteractKind::Microwave,
        "cage" => InteractKind::Cage,
        "cache" => InteractKind::RewardChest,
        "door" => InteractKind::Teleporter,
        _ => return None,
    })
}

fn understand(line: &str) -> Option<Deed> {
    let (verb, rest) = line.split_once(' ').map_or((line, ""), |(v, r)| (v, r.trim()));
    // `south for 1.5`
    let (what, secs) = match rest.rsplit_once(" for ") {
        Some((w, s)) if !matches!(verb, "to" | "take" | "expect" | "say") => (w.trim(), Some(s.trim().parse::<f32>().ok()?)),
        _ => (rest, None),
    };
    let words: Vec<&str> = what.split_whitespace().collect();
    let num = |i: usize| words.get(i).and_then(|w| w.parse::<f32>().ok());
    let page = |i: usize| words.get(i).filter(|p| PAGES.contains(&p.split(':').next().unwrap_or(""))).map(|p| p.to_string());
    let buttons = || what.split('+').map(|b| button_called(b.trim())).collect::<Option<Vec<_>>>();
    let stick = || match *words.first()? {
        "left" => Some(0),
        "right" => Some(1),
        _ => None,
    };
    Some(match verb {
        "wait" => Deed::Wait(num(0)?),
        "press" => Deed::Press(buttons()?, 0.1),
        "hold" => Deed::Press(buttons()?, secs?),
        "down" => Deed::Half(buttons()?, true),
        "up" => Deed::Half(buttons()?, false),
        "stick" => Deed::Stick { which: stick()?, to: Vec2::new(num(1)?, num(2)?), secs },
        "drift" => Deed::Drift(stick()?, Vec2::new(num(1)?, num(2)?)),
        "until" => Deed::Until(page(0)?, if words.len() > 1 { num(1)? } else { 40.0 }),
        "stay" if words.first() == Some(&"feet") => Deed::Stay("feet".into(), num(1)?),
        "stay" => Deed::Stay(page(0)?, num(1)?),
        "to" | "take" if !rest.is_empty() => Deed::To { words: rest.into(), yes: verb == "take" },
        "go" if what == "ring" => Deed::Ring,
        "go" => Deed::Go(thing_called(what)?),
        "near" => Deed::Near(thing_called(what)?),
        "fight" if words.first() == Some(&"to") => Deed::FightTo(page(1)?, if words.len() > 2 { num(2)? } else { 90.0 }),
        "fight" => Deed::Fight(num(0)?),
        "hands" => Deed::Hands(num(0)? as u32),
        "expect" => {
            let (what, which) = rest.split_once(' ').unwrap_or((rest, ""));
            if !["page", "on", "says", "pad", "keys", "cap", "walk", "felt", "calm"].contains(&what) {
                return None;
            }
            Deed::Expect(what.into(), which.trim().into())
        }
        "unplug" => Deed::Plug(false),
        "plug" => Deed::Plug(true),
        "pad" => Deed::Pad(match what {
            "1" => 0,
            "2" => 1,
            _ => return None,
        }),
        "key" => Deed::Key(what.split('+').map(|k| key_named(k.trim())).collect::<Option<_>>()?, secs.unwrap_or(0.1)),
        "mouse" => Deed::Mouse(Vec2::new(num(0)?, num(1)?)),
        "clock" => Deed::Clock(num(0).filter(|s| (0.001..=0.25).contains(s))?),
        "lend" if what == "level" => Deed::Lend(None),
        "lend" => Deed::Lend(Some(what.parse().ok()?)),
        "shot" if words.len() == 1 => Deed::Shot(rest.into()),
        "film" => Deed::Film(match what {
            "on" => true,
            "off" => false,
            _ => return None,
        }),
        "say" => Deed::Say(rest.into()),
        "end" => Deed::End,
        _ => return None,
    })
}

/// A script, line by line; or what is wrong with it.
fn learn_by_heart(script: &str) -> Result<Vec<(String, Deed)>, String> {
    let mut all = Vec::new();
    for (i, line) in script.lines().enumerate() {
        for said in line.split('#').next().unwrap_or("").split(';').map(str::trim).filter(|s| !s.is_empty()) {
            let deed = understand(said).ok_or_else(|| format!("line {}: '{said}' means nothing to a pad", i + 1))?;
            all.push((format!("{}: {said}", i + 1), deed));
        }
    }
    Ok(all)
}

#[derive(Resource)]
struct Robot {
    script: Result<Vec<(String, Deed)>, String>,
    out: String,
    at: usize,
    /// Seconds and frames since this line was begun, and seconds since it last did something.
    here: f32,
    frames: u32,
    still: f32,
    /// How far it has got with it.
    stage: u32,
    pads: [Ghost; 2],
    hand: usize,
    /// Hands of cards he has answered, and how long he has been looking at this one; and one came
    /// up while he was waiting for something else.
    hands: u32,
    looked: f32,
    cut: bool,
    /// How long each button is still held that was pressed on the way.
    taps: Vec<(GamepadButton, f32)>,
    walker: Walker,
    filming: bool,
    over: bool,
}

/// What came of one frame of a line.
enum Step {
    On,
    Done,
    /// The line before this one has to be done once more.
    Back,
    Fail(String),
}

impl Robot {
    fn from_args() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let arg = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
        let said = arg("--pad").unwrap_or_default();
        Self {
            script: learn_by_heart(&std::fs::read_to_string(&said).unwrap_or(said)),
            out: arg("--photo-out").unwrap_or_else(|| "pad".into()),
            at: 0,
            here: 0.0,
            frames: 0,
            still: 0.0,
            stage: 0,
            pads: default(),
            hand: 0,
            hands: 0,
            looked: 0.0,
            cut: false,
            taps: Vec::new(),
            walker: default(),
            filming: false,
            over: false,
        }
    }

    fn pad(&mut self) -> &mut Ghost {
        &mut self.pads[self.hand]
    }

    /// A button on the way to something: down now, and up again by itself.
    fn tap(&mut self, b: GamepadButton, to: &mut Sockets) {
        self.pad().button(b, true, to);
        self.taps.push((b, 0.09));
        self.still = 0.0;
    }

    /// Between two presses there is a moment, and a page that does not listen yet is not spoken to.
    fn ready(&self, acts: &Acts) -> bool {
        self.taps.is_empty() && self.still > 0.12 && !acts.deaf()
    }
}

// ------------------------------------------------------------------ what it sees

/// What is on the glass.
#[derive(SystemParam)]
pub struct Glass<'w, 's> {
    pub things: Things<'w, 's>,
    book: Book<'w>,
    pub finger: Res<'w, Finger>,
    curtain: Option<Res<'w, crate::curtain::Curtain>>,
    chest: Res<'w, ChestPanel>,
    shop: Res<'w, ShopPanel>,
    texts: Query<'w, 's, (&'static Text, &'static ComputedNode, &'static InheritedVisibility)>,
    kids: Query<'w, 's, &'static Children>,
    caps: Query<'w, 's, (Entity, &'static crate::ui::caps::Keycap, &'static InheritedVisibility)>,
}

impl Glass<'_, '_> {
    /// Everything written on something. (What is folded away has no size, and is not to be read.)
    pub fn words(&self, e: Entity) -> String {
        let mut all: Vec<&str> = Vec::new();
        for e in std::iter::once(e).chain(self.kids.iter_descendants(e)) {
            // (a sticker says it twice, once in ink)
            if let Some(t) = self.texts.get(e).ok().filter(|(_, n, _)| n.size().x > 0.5).map(|(t, ..)| t.as_str()).filter(|t| !t.is_empty() && all.last() != Some(t)) {
                all.push(t);
            }
        }
        all.join(" ")
    }

    pub fn leaf(&self) -> Leaf {
        self.book.leaf()
    }

    /// Which page is up, if nothing is between him and it.
    pub fn page(&self) -> &'static str {
        if self.curtain.as_ref().is_some_and(|c| !c.is_gone()) {
            return "";
        }
        let l = self.leaf();
        match (l.state, l.phase) {
            _ if l.panel.is_some() => "settings",
            _ if l.card => "join",
            (AppState::MainMenu, _) => "title",
            (AppState::CharSelect, _) => "wardrobe",
            (AppState::PlanetSelect, _) => "chart",
            (AppState::Tomes, _) => "tomes",
            (AppState::Results, _) => "results",
            (AppState::InRun, RunPhase::Playing) => "ground",
            (AppState::InRun, RunPhase::LevelUp) => "cards",
            (AppState::InRun, RunPhase::Modal) if self.chest.open => "chest",
            (AppState::InRun, RunPhase::Modal) if self.shop.open => "shop",
            (AppState::InRun, RunPhase::Modal) => "offer",
            (AppState::InRun, RunPhase::Paused) => "pause",
            (AppState::InRun, RunPhase::Dead) => "down",
            _ => "",
        }
    }

    fn is_page(&self, want: &str) -> bool {
        let (name, tab) = want.split_once(':').unwrap_or((want, ""));
        self.page() == name && (tab.is_empty() || self.leaf().panel.is_some_and(|p| p.label().eq_ignore_ascii_case(tab)))
    }

    /// Whatever the finger can lie on, on the page that is up.
    pub fn all(&self) -> Vec<Thing> {
        self.things.on(self.leaf().layer())
    }

    /// Of all that say this, the one that says least besides.
    fn that_says(&self, all: &[Thing], words: &str) -> Option<usize> {
        let said = |i: usize| self.words(all[i].e).to_lowercase();
        (0..all.len()).filter(|i| said(*i).contains(&words.to_lowercase())).min_by_key(|i| said(*i).len())
    }

    /// It is written somewhere on the glass.
    fn says(&self, words: &str) -> bool {
        self.texts.iter().any(|(t, n, v)| v.get() && n.size().x > 0.5 && t.to_lowercase().contains(&words.to_lowercase()))
    }

    /// `cap use G`, `cap jump Dot(Down)`: whatever has a key for that has this one on it, and at
    /// least one is to be seen.
    fn cap_says(&self, which: &str) -> bool {
        let Some((name, want)) = which.split_once(' ') else { return false };
        let here: Vec<Entity> = self.caps.iter().filter(|(_, c, v)| v.get() && c.is_for(name)).map(|(e, ..)| e).collect();
        !here.is_empty() && here.into_iter().all(|e| self.caps.get(e).is_ok_and(|(_, c, _)| c.says(want)) && (want.contains('(') || self.words(e).split(' ').any(|w| w == want)))
    }
}

/// What there is around him.
#[derive(SystemParam)]
struct Eyes<'w, 's> {
    me: Query<'w, 's, (&'static Player, &'static PlayerState, &'static Transform, &'static InputIntent), With<LocalPlayer>>,
    rig: Res<'w, CamRig>,
    planet: Option<Res<'w, CurrentPlanet>>,
    hash: Option<Res<'w, SpatialHash>>,
    foes: Query<'w, 's, &'static Enemy>,
    loot: Query<'w, 's, &'static Pickup>,
    things: Query<'w, 's, (&'static Interactable, &'static Transform, Has<Asked>)>,
    rings: Query<'w, 's, (&'static ChargeShrine, &'static Transform)>,
    run: Res<'w, RunState>,
    prompt: Res<'w, InteractPrompt>,
}

/// How he gets about.
#[derive(Default)]
struct Walker {
    clock: f32,
    stuck: f32,
    /// He goes round something: for how long, and on which side.
    round: (f32, f32),
}

/// One frame of legs and thumbs.
struct Stride {
    walk: Vec2,
    look: Vec2,
    jump: bool,
    slide: bool,
    there: bool,
}

impl Eyes<'_, '_> {
    /// Towards `to` (and how near will do), if there is something he wants; or else after what is
    /// lying about, and up to whoever is nearest: his wrench is short, so he goes round them at the
    /// length of it, with his eyes on them, and at the very end of it once he is hurt. (He ran from
    /// them, and they are slow, and nobody ever got a level or the price of a chest.)
    fn stride(&self, to: Option<(Vec3, f32)>, w: &mut Walker, dt: f32) -> Option<Stride> {
        let (p, ps, tf, _) = self.me.single().ok()?;
        let radius = self.planet.as_ref()?.radius;
        let (up, pos) = (p.dir, tf.translation);
        let flat = |v: Vec3| v - up * v.dot(up);
        let fwd = flat(self.rig.forward).try_normalize()?;
        let right = fwd.cross(up).normalize_or_zero();
        w.clock += dt;

        let near = self.hash.iter().flat_map(|h| h.near(pos, 9.0));
        let threats: Vec<Vec3> = near.filter(|(e, _)| self.foes.get(*e).is_ok_and(|f| f.speed > 0.0)).map(|(_, at)| at).collect();
        let close = threats.iter().map(|t| t.distance(pos)).fold(f32::MAX, f32::min);
        let away = crate::coop::autopilot_wish(up, pos, &threats, &[], w.clock, radius);

        let there = to.is_some_and(|(at, near)| crate::sphere::arc_dist(up, at.normalize_or(up), radius) < near);
        let arm = if ps.hp > ps.stats.max_hp * 0.4 { 2.6 } else { 3.0 };
        let nearest = |all: &mut dyn Iterator<Item = Vec3>| all.map(|dir| (dir, crate::sphere::arc_dist(up, dir, radius))).min_by(|a, b| a.1.total_cmp(&b.1));
        let loot = nearest(&mut self.loot.iter().map(|l| l.dir)).filter(|l| l.1 < 26.0);
        let foe = nearest(&mut self.foes.iter().filter(|f| f.speed > 0.0).map(|f| f.dir));
        let duel = foe.filter(|f| f.1 < arm + 0.5 && to.is_none()).map(|f| flat(f.0).normalize_or_zero());
        let goal = match to {
            Some((at, _)) => flat(at.normalize_or_zero()).normalize_or_zero(),
            None => duel.map(|d| d.cross(up)).or(loot.or(foe).map(|(dir, _)| flat(dir).normalize_or_zero())).unwrap_or(Vec3::ZERO),
        };
        let fear = match to {
            Some(_) => if close < 3.0 { 0.55 } else { 0.0 },
            None => if close < arm { 1.6 } else { 0.0 },
        };
        let mut wish = if there { Vec3::ZERO } else { flat(goal + away * fear).normalize_or_zero() };

        // round whatever he has run into
        w.stuck = if wish != Vec3::ZERO && p.vel_t.length() < 1.2 { w.stuck + dt } else { 0.0 };
        if w.stuck > 0.5 {
            (w.stuck, w.round) = (0.0, (0.7, if (w.clock * 7.3).sin() > 0.0 { 1.0 } else { -1.0 }));
        }
        if w.round.0 > 0.0 {
            w.round.0 -= dt;
            wish = flat(wish.cross(up) * w.round.1 + wish * 0.2).normalize_or_zero();
        }
        let walk = Vec2::new(wish.dot(right), wish.dot(fwd));
        // (he looks where he is going, but not after every step to the side)
        let eyes = duel.unwrap_or(wish);
        let off = eyes.dot(right).atan2(eyes.dot(fwd));
        let look = if eyes == Vec3::ZERO || off.abs() < 0.30 { 0.0 } else { off.signum() * (0.34 + 0.3 * off.abs()).min(0.86) };
        let beat = |every: f32, long: f32| w.clock % every < long;
        Some(Stride { walk, look: Vec2::new(look, 0.0), jump: !there && (w.round.0 > 0.0 || beat(3.4, 0.16)), slide: to.is_none() && beat(5.1, 0.3), there })
    }

    fn nearest(&self, kind: InteractKind) -> Option<Vec3> {
        let (.., tf, _) = self.me.single().ok()?;
        let some = self.things.iter().filter(|(i, _, asked)| i.kind == kind && !i.used && !asked).map(|(_, t, _)| t.translation);
        some.min_by(|a, b| a.distance(tf.translation).total_cmp(&b.distance(tf.translation)))
    }

    fn ring(&self) -> Option<Vec3> {
        let (.., tf, _) = self.me.single().ok()?;
        let some = self.rings.iter().filter(|(r, _)| !r.done).map(|(_, t)| t.translation);
        some.min_by(|a, b| a.distance(tf.translation).total_cmp(&b.distance(tf.translation)))
    }

    /// There is something in it for him.
    fn can_use(&self, kind: InteractKind) -> bool {
        self.me.single().is_ok_and(|(_, ps, ..)| match kind {
            InteractKind::Chest => ps.gold >= crate::interact::chest_price(self.run.chest_opens, ps.stats.chest_discount),
            InteractKind::Microwave => !ps.items.is_empty(),
            _ => true,
        })
    }

    /// He has not jumped, and he does not slide.
    fn on_his_feet(&self) -> bool {
        self.me.single().is_ok_and(|(p, ..)| !p.rising && p.slide_timer <= 0.0)
    }

    /// How much of a run he wants, this frame.
    fn wish(&self) -> f32 {
        self.me.single().map_or(-1.0, |(.., i)| i.wish.length())
    }
}

// ------------------------------------------------------------------ and off it goes

#[allow(clippy::too_many_arguments)]
fn play(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut robot: ResMut<Robot>,
    (mut sockets, mut keys, mut motion): (Sockets, MessageWriter<KeyboardInput>, MessageWriter<MouseMotion>),
    (glass, eyes, acts, hands): (Glass, Eyes, Res<Acts>, Res<crate::rumble::Hands>),
    (window, mut clock): (Query<Entity, With<PrimaryWindow>>, ResMut<TimeUpdateStrategy>),
    mut exit: MessageWriter<AppExit>,
) {
    let (r, dt) = (&mut *robot, time.delta_secs().min(0.25));
    if r.over {
        return;
    }
    let script = match &r.script {
        Ok(s) => s,
        Err(why) => {
            println!("PAD FAIL: {why}");
            r.over = true;
            exit.write(AppExit::error());
            return;
        }
    };
    if r.pads[0].who.is_none() {
        r.pads[0].plug(&mut commands, &mut sockets);
        return;
    }
    let lines = script.len();
    let Some((line, deed)) = script.get(r.at).cloned() else {
        println!("PAD OK: {lines} lines");
        r.over = true;
        return;
    };
    r.here += dt;
    r.still += dt;
    r.frames += 1;
    // what a thumb has let go of
    let mut taps = std::mem::take(&mut r.taps);
    taps.retain_mut(|(b, left)| {
        *left -= dt;
        if *left <= 0.0 {
            r.pads[r.hand].button(*b, false, &mut sockets);
        }
        *left > 0.0
    });
    r.taps = taps;

    if r.frames == 1 {
        info!("PAD {line}");
    }
    let (page, finger) = (glass.page(), glass.finger.on());
    let on = || finger.map_or(String::new(), |e| glass.words(e));
    let when = |done: bool| if done { Step::Done } else { Step::On };
    // he levels up when he levels up, and be it between a press and what should come of it
    let waits = match &deed {
        Deed::Until(what, _) => what != "cards",
        Deed::Stay(what, _) => what == "ground" || what == "feet",
        // (behind a hand of cards a guest walks by himself: `coop::autopilot_local`)
        Deed::Expect(what, which) => what == "walk" || (what == "cap" && which.starts_with("use ")),
        Deed::Plug(false) => true,
        _ => false,
    };
    // (with what is not there nobody answers anything)
    let waits = waits && r.pads[r.hand].who.is_some();
    let step = match deed {
        _ if waits && page == "cards" => {
            // (a hand he has just answered takes its time to go)
            r.looked += dt;
            if r.looked > 2.5 && r.ready(&acts) {
                info!("PAD {line}: a hand of cards came in between");
                r.tap(B::South, &mut sockets);
                (r.looked, r.here, r.cut) = (0.0, 0.0, true);
            }
            Step::On
        }
        _ if waits && r.cut && page == "ground" => {
            (r.looked, r.here) = (0.0, 0.0);
            r.cut = !r.taps.is_empty();
            if !r.cut && matches!(&deed, Deed::Until(what, _) if what != "ground") { Step::Back } else { Step::On }
        }
        Deed::Wait(secs) => when(r.here >= secs),
        Deed::Press(what, secs) => {
            // (nobody presses for one frame)
            if r.frames == 1 {
                what.iter().for_each(|b| r.pad().button(*b, true, &mut sockets));
            } else if r.stage == 0 && r.frames >= 3 && r.here >= secs {
                what.iter().for_each(|b| r.pad().button(*b, false, &mut sockets));
                (r.stage, r.still) = (1, 0.0);
            }
            when(r.stage == 1 && r.still > 0.0)
        }
        Deed::Half(what, down) => {
            what.iter().for_each(|b| r.pad().button(*b, down, &mut sockets));
            Step::Done
        }
        Deed::Stick { which, to, secs } => {
            let done = secs.is_none_or(|s| r.here >= s);
            r.pad().pushed[which] = if done && secs.is_some() { Vec2::ZERO } else { to };
            when(done)
        }
        Deed::Drift(which, to) => {
            r.pad().drift[which] = to;
            Step::Done
        }
        Deed::Until(want, secs) => {
            if !glass.is_page(&want) && r.here > secs { Step::Fail(format!("{secs} seconds and no {want}")) } else { when(glass.is_page(&want)) }
        }
        Deed::To { words, yes } => {
            let all = glass.all();
            let here = all.iter().position(|t| Some(t.e) == finger);
            let want = glass.that_says(&all, &words);
            if r.stage == 1 {
                // (YES has been pressed, and let go of)
                when(r.ready(&acts) || (r.taps.is_empty() && acts.deaf()))
            } else if r.here > 45.0 {
                Step::Fail(format!("the finger never came to '{words}'"))
            } else if !r.ready(&acts) {
                Step::On
            } else if let (true, Some(here), Some(want)) = (glass.finger.is_out(), here, want) {
                if here == want {
                    if yes {
                        r.tap(B::South, &mut sockets);
                        r.stage = 1;
                    }
                    when(!yes)
                } else if let Some(way) = route(&all, here, want).and_then(|w| w.first().copied()) {
                    r.tap(cross(way), &mut sockets);
                    Step::On
                } else {
                    Step::Fail(format!("there is no way with the finger to '{words}'"))
                }
            } else if r.here > 12.0 {
                Step::Fail(format!("nothing here says '{words}', only {}", all.iter().map(|t| format!("'{}'", glass.words(t.e))).collect::<Vec<_>>().join(", ")))
            } else {
                Step::On
            }
        }
        Deed::FightTo(ref want, _) if glass.is_page(want) => {
            // (his thumbs come off everything, as they would)
            r.pad().pushed = [Vec2::ZERO; 2];
            when(r.taps.is_empty())
        }
        Deed::Go(_) | Deed::Near(_) | Deed::Ring | Deed::Fight(_) | Deed::FightTo(..) | Deed::Hands(_) => {
            let kind = if let Deed::Go(k) | Deed::Near(k) = deed { Some(k) } else { None };
            let only_look = matches!(deed, Deed::Near(_));
            let leads_to = match kind {
                Some(InteractKind::Chest) => "chest",
                Some(InteractKind::ShadyGuy) => "shop",
                Some(InteractKind::Moai | InteractKind::Microwave | InteractKind::RewardChest) => "offer",
                _ => "",
            };
            if r.frames == 1 {
                (r.hands, r.looked) = (0, 0.0);
            }
            let secs = match deed {
                Deed::Fight(_) => f32::MAX,
                Deed::FightTo(_, secs) => secs,
                Deed::Hands(n) => 90.0 * n as f32,
                _ => 240.0,
            };
            let mut done = false;
            match page {
                // he has used it, and here is what comes of it
                p if p == leads_to && r.stage > 0 => done = r.taps.is_empty(),
                "ground" => {
                    r.looked = 0.0;
                    let to = match kind {
                        Some(k) if eyes.can_use(k) => eyes.nearest(k).map(|at| (at, INTERACT_RANGE * 0.8)),
                        _ if deed == Deed::Ring => eyes.ring().map(|at| (at, 1.0)),
                        _ => None,
                    };
                    if let Some(s) = eyes.stride(to, &mut r.walker, dt) {
                        r.pad().pushed = [s.walk, s.look];
                        let free = r.taps.is_empty();
                        if s.there && free && kind.is_some() && eyes.prompt.0.is_some() && r.still > 0.5 {
                            if only_look {
                                r.pad().pushed = [Vec2::ZERO; 2];
                            } else {
                                r.tap(B::West, &mut sockets);
                            }
                            r.stage += 1;
                        } else if s.jump && free {
                            r.tap(B::South, &mut sockets);
                        } else if s.slide && free {
                            r.tap(B::RightTrigger2, &mut sockets);
                        }
                    }
                    done = match deed {
                        Deed::Fight(s) => r.here >= s,
                        Deed::FightTo(..) => false,
                        Deed::Hands(n) => r.hands >= n,
                        Deed::Ring => r.here > 1.0 && eyes.ring().is_none(),
                        Deed::Near(_) => r.stage > 0,
                        // (what leads to no page is done when it has been used)
                        _ => r.stage > 0 && leads_to.is_empty() && r.still > 0.4,
                    };
                }
                "cards" | "offer" | "chest" | "shop" => {
                    r.pad().pushed = [Vec2::ZERO; 2];
                    // (as soon as it listens to him: the glove is there then. One look, and he takes
                    // what it is on; the third time he tries to get out of there)
                    if r.ready(&acts) && glass.finger.is_out() && finger.is_some() {
                        r.looked += dt;
                        if r.looked > 0.35 {
                            let out = page == "shop" || (r.looked > 6.0 && page != "cards");
                            r.tap(if out { B::East } else { B::South }, &mut sockets);
                            r.still = -0.6;
                            r.hands += u32::from(page == "cards");
                        }
                    }
                }
                _ => r.pad().pushed = [Vec2::ZERO; 2],
            }
            if matches!(page, "down" | "results") {
                Step::Fail("he did not live to do it".into())
            } else if !done && r.here > secs {
                Step::Fail(format!("{secs} seconds were not enough"))
            } else {
                when(done)
            }
        }
        Deed::Stay(what, secs) => {
            let still = if what == "feet" { eyes.on_his_feet() } else { glass.is_page(&what) };
            if !still { Step::Fail(format!("after {:.2} s it did not", r.here)) } else { when(r.here >= secs) }
        }
        Deed::Expect(what, which) => {
            // (what is on the glass is a frame or two behind what he did)
            let so = match what.as_str() {
                "page" => glass.is_page(&which),
                "on" => on().to_lowercase().contains(&which.to_lowercase()),
                "says" => glass.says(&which),
                "pad" => acts.on_pad(),
                "keys" => !acts.on_pad(),
                "cap" => glass.cap_says(&which),
                "walk" => which.parse::<f32>().is_ok_and(|w| (eyes.wish() - w).abs() < 0.06),
                "felt" => which.parse::<f32>().is_ok_and(|f| hands.lately() >= f),
                "calm" => hands.lately() < 0.02,
                _ => false,
            };
            let what = if what == "walk" { format!("that is not so: he wants {:.2} of a run", eyes.wish()) } else { "that is not so".into() };
            if !so && r.here > 1.5 && r.frames > 6 { Step::Fail(what) } else { when(so) }
        }
        Deed::Plug(yes) => {
            if yes {
                r.pads[r.hand].plug(&mut commands, &mut sockets);
            } else {
                r.taps.clear();
                r.pad().unplug(&mut sockets);
            }
            Step::Done
        }
        Deed::Pad(n) => {
            r.pad().let_go(&mut sockets);
            r.hand = n;
            if r.pads[n].who.is_none() {
                r.pads[n].plug(&mut commands, &mut sockets);
            }
            Step::Done
        }
        Deed::Key(which, secs) => {
            let mut say = |key_code: KeyCode, state| {
                let letter = KEYS.iter().find(|(c, n)| *c == key_code && n.chars().count() == 1);
                let logical_key = letter.map_or(Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified), |(_, n)| Key::Character(n.to_lowercase().into()));
                if let Ok(window) = window.single() {
                    keys.write(KeyboardInput { key_code, logical_key, state, text: None, repeat: false, window });
                }
            };
            // (one a frame, and up again all at once)
            if let Some(k) = which.get(r.frames as usize - 1) {
                say(*k, ButtonState::Pressed);
            } else if r.stage == 0 && r.frames >= 2 + which.len() as u32 && r.here >= secs {
                which.iter().for_each(|k| say(*k, ButtonState::Released));
                (r.stage, r.still) = (1, 0.0);
            }
            when(r.stage == 1 && r.still > 0.0)
        }
        Deed::Mouse(delta) => {
            motion.write(MouseMotion { delta });
            when(r.frames >= 4)
        }
        Deed::Clock(secs) => {
            *clock = TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(secs));
            Step::Done
        }
        Deed::Lend(what) => {
            commands.queue(move |w: &mut World| {
                let mut me = w.query_filtered::<&mut PlayerState, With<LocalPlayer>>();
                me.iter_mut(w).for_each(|mut ps| match what {
                    Some(gold) => ps.gold += gold,
                    None => {
                        let lacks = (ps.xp_needed - ps.xp) / ps.stats.xp_gain.max(0.01);
                        ps.gain_xp(lacks + 0.01);
                    }
                });
            });
            Step::Done
        }
        Deed::Shot(name) => {
            if r.frames == 1 {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{}-{name}.png", r.out)));
            }
            when(r.frames >= 3)
        }
        Deed::Film(on) => {
            r.filming = on;
            Step::Done
        }
        Deed::Say(_) => Step::Done,
        Deed::End => {
            // (the last photograph has to be on the disk)
            if r.here > 1.0 && r.frames > 6 {
                println!("PAD OK: {lines} lines");
                r.over = true;
                exit.write(AppExit::Success);
            }
            Step::On
        }
    };
    for p in &mut r.pads {
        p.lean(&mut sockets);
    }
    match step {
        Step::On => {}
        Step::Done | Step::Back => {
            r.at = if matches!(step, Step::Back) { r.at.saturating_sub(1) } else { r.at + 1 };
            (r.here, r.frames, r.still, r.stage) = (0.0, 0, 0.0, 0);
            (r.looked, r.cut) = (0.0, false);
        }
        Step::Fail(why) => {
            println!("PAD FAIL at {line}: {why} (page '{page}', finger on '{}')", on());
            r.over = true;
            exit.write(AppExit::error());
        }
    }
}

/// With `--reel`: what it does between `film on` and `film off`, at thirty pictures a second.
fn film(world: &mut World) {
    if world.resource::<Robot>().filming {
        crate::ui::reel::roll(world);
    }
}

/// It understands what it is told, and says so when it does not.
pub fn self_check() -> Result<(), String> {
    let good = "wait 2; press south # and a remark\nstick left 0 1 for 1.5;take START OVER; near moai; go chest;until settings:feel 20\nlend 25; lend level; expect cap use G; end";
    let read = learn_by_heart(good)?;
    let want = [
        Deed::Wait(2.0),
        Deed::Press(vec![B::South], 0.1),
        Deed::Stick { which: 0, to: Vec2::Y, secs: Some(1.5) },
        Deed::To { words: "START OVER".into(), yes: true },
        Deed::Near(InteractKind::Moai),
        Deed::Go(InteractKind::Chest),
        Deed::Until("settings:feel".into(), 20.0),
        Deed::Lend(Some(25)),
        Deed::Lend(None),
        Deed::Expect("cap".into(), "use G".into()),
        Deed::End,
    ];
    if read.iter().map(|r| r.1.clone()).ne(want) {
        return Err(format!("a pad reads its script as {read:?}"));
    }
    for bad in ["pres south", "press sout", "until dinner", "stick 1 1", "go home", "key W", "expect rain", "to", "hold south", "fight to dinner", "stay 1", "clock 7", "lend money"] {
        if learn_by_heart(bad).is_ok() {
            return Err(format!("a pad nods at '{bad}'"));
        }
    }
    Ok(())
}
