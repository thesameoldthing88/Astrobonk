//! HANDS. Everything a hand can do in this game ([`Act`]), what does it ([`TABLE`], and whatever
//! he has made of it), and the one place that looks at a device ([`read`]). A key is never read
//! anywhere else: whoever wants to know asks [`Acts`] whether he JUMPS, not whether SPACE is down.
//! (Typing a friend's address is typing, and the `--dev` keys are nobody's business.)
//!
//! Once a frame, before anybody asks, the devices are looked at and four things are settled:
//!
//! * **What was done.** `just`, `held`, `let_go`; a `walk` with a length, a `look` in radians, and
//!   a `way` for the finger on a page (`ui::finger`), which goes on by itself while it is held.
//! * **What was not.** A press is one answer. Whoever acts on it uses it up ([`Acts::take`],
//!   [`Acts::spend_all`]), and it is nothing to anybody until the key has been let go of: the E
//!   that closes a shop does not open it again, and the one that skips a card does not jump. And a
//!   thumb that is hammering JUMP when a hand of cards comes down has not chosen one ([`Acts::deaf`]).
//! * **Which device he has in his hand**: the one he touched last. A stick that leans by itself
//!   and a mouse on a desk that shakes are not touches. The words on the glass go by it
//!   ([`Acts::face`], [`Acts::version`], `ui::caps`).
//! * **Whether it is still there.** A pad pulled out in the middle of a fight stops the game.
//!
//! The bots do not come through here: they write `player::InputIntent`, as they always did, and
//! what they answer on a page they [`Acts::poke`].

use crate::config::*;
use crate::run::RunPhase;
use crate::save::MetaSave;
use crate::ui::settings::SettingsOpen;
use crate::AppState;
use bevy::input::gamepad::{ButtonSettings, GamepadSettings};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod check;
mod reach;
pub mod robot;
pub use check::self_check;

/// `read`, for whoever has to come after it in `PreUpdate`.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Listening;

pub struct HandsPlugin;

impl Plugin for HandsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Acts>()
            .init_resource::<PadGone>()
            .add_systems(PreUpdate, (light_triggers, read).chain().in_set(Listening).after(InputSystems).before(bevy::ui::UiSystems::Focus))
            .add_systems(Update, unplugged.run_if(in_state(AppState::InRun)));
        robot::plug_in(app);
        reach::plug_in(app);
    }
}

// ------------------------------------------------------------------ what there is to do

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Way {
    Up,
    Down,
    Left,
    Right,
}

impl Way {
    pub const ALL: [Way; 4] = [Way::Up, Way::Down, Way::Left, Way::Right];

    /// On a page, where down is more.
    pub fn on_page(self) -> Vec2 {
        let v = self.on_stick();
        Vec2::new(v.x, -v.y)
    }
    /// On a stick, where up is.
    pub fn on_stick(self) -> Vec2 {
        match self {
            Way::Up => Vec2::Y,
            Way::Down => Vec2::NEG_Y,
            Way::Left => Vec2::NEG_X,
            Way::Right => Vec2::X,
        }
    }
}

/// Everything a hand can do.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Act {
    Walk(Way),
    Jump,
    Slide,
    Use,
    Blink,
    Light,
    Pause,
    /// On a page: what the finger is on.
    Yes,
    Back,
    /// One of the four places a card is dealt to.
    Card(u8),
    /// A new hand of cards, one of them never again, none of them.
    Again,
    Ban,
    Skip,
    TabLeft,
    TabRight,
    /// The one big button a page has, wherever the finger is.
    Big,
    Point(Way),
    /// The whole screen, or a window.
    Screen,
}

/// A key, a mouse button or a button of a pad.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Stroke {
    Key(KeyCode),
    Mouse(MouseButton),
    Pad(GamepadButton),
}

impl Stroke {
    pub const LEFT_CLICK: Stroke = Stroke::Mouse(MouseButton::Left);

    pub fn is_pad(self) -> bool {
        matches!(self, Stroke::Pad(_))
    }
    /// For somebody who is asked for a key and has changed his mind: ESC, unless it is one of the
    /// two that ESC does.
    pub fn is_the_way_out(self, of: Act) -> bool {
        self == k(K::Escape) && !of.row().fixed.contains(&self)
    }
}

/// Where a verb is listened to. One key can be two things only where nobody is ever asked about
/// both at once.
const GROUND: u8 = 1;
/// A hand of cards.
const HAND: u8 = 2;
/// The chest, the Shady Guy, the microwave.
const COUNTER: u8 = 4;
/// Everything with pages to turn.
const BOOK: u8 = 8;
const PAGE: u8 = HAND | COUNTER | BOOK;

pub struct Row {
    pub act: Act,
    /// What the save calls it, and the lines with a key in them. (Never change one.)
    pub name: &'static str,
    /// What the page HANDS calls it; nothing: it is not on it.
    pub label: &'static str,
    at: u8,
    keys: &'static [Stroke],
    pad: &'static [GamepadButton],
    /// What always does it as well, whatever he has changed.
    fixed: &'static [Stroke],
}

const fn k(code: KeyCode) -> Stroke {
    Stroke::Key(code)
}

const fn row(act: Act, name: &'static str, label: &'static str, at: u8, keys: &'static [Stroke], pad: &'static [GamepadButton], fixed: &'static [Stroke]) -> Row {
    Row { act, name, label, at, keys, pad, fixed }
}

use GamepadButton as B;
use KeyCode as K;

/// WHAT DOES WHAT, until somebody changes it. A row's first key is the one that is shown.
///
/// The pad, and why. The thumb that looks round is wanted on its stick, always, so the two verbs a
/// run is made of are under the first fingers as well, where they cost no thumb: the left trigger
/// jumps, the right one slides (and, held in the air, slams). On the four buttons they lie under the
/// thumb's own way: down is up into the air, and right, next to it, is the slide, so that a thumb
/// rolls from one to the other. What is pressed once a minute has what is left: USE on the left, the
/// lamp on top, BLINK on the right bumper. The left bumper does nothing at all in a fight, and that
/// is why it is the one that SKIPS a hand of cards. The D-pad walks, for a hand that does not like
/// sticks.
pub const TABLE: [Row; 27] = [
    row(Act::Walk(Way::Up), "forward", "FORWARD", GROUND, &[k(K::KeyW)], &[B::DPadUp], &[]),
    row(Act::Walk(Way::Down), "backward", "BACKWARD", GROUND, &[k(K::KeyS)], &[B::DPadDown], &[]),
    row(Act::Walk(Way::Left), "left", "LEFT", GROUND, &[k(K::KeyA)], &[B::DPadLeft], &[]),
    row(Act::Walk(Way::Right), "right", "RIGHT", GROUND, &[k(K::KeyD)], &[B::DPadRight], &[]),
    row(Act::Jump, "jump", "JUMP", GROUND, &[k(K::Space)], &[B::South, B::LeftTrigger2], &[]),
    row(Act::Slide, "slide", "SLIDE, SLAM", GROUND, &[k(K::ShiftLeft), k(K::ControlLeft), k(K::KeyC)], &[B::East, B::RightTrigger2], &[]),
    row(Act::Use, "use", "USE", GROUND | COUNTER, &[k(K::KeyE)], &[B::West], &[]),
    row(Act::Blink, "blink", "BLINK", GROUND, &[k(K::KeyQ)], &[B::RightTrigger], &[]),
    row(Act::Light, "light", "LIGHT", GROUND, &[k(K::KeyF)], &[B::North], &[]),
    row(Act::Pause, "pause", "PAUSE", GROUND, &[k(K::Escape)], &[B::Start], &[k(K::Escape)]),
    row(Act::Yes, "yes", "YES", PAGE, &[k(K::Enter)], &[B::South], &[k(K::Enter)]),
    row(Act::Back, "back", "BACK", PAGE, &[k(K::Escape)], &[B::East], &[k(K::Escape)]),
    row(Act::Card(0), "card1", "CARD 1", HAND | COUNTER, &[k(K::Digit1)], &[], &[]),
    row(Act::Card(1), "card2", "CARD 2", HAND | COUNTER, &[k(K::Digit2)], &[], &[]),
    row(Act::Card(2), "card3", "CARD 3", HAND | COUNTER, &[k(K::Digit3)], &[], &[]),
    row(Act::Card(3), "card4", "CARD 4", HAND | COUNTER, &[k(K::Digit4)], &[], &[]),
    row(Act::Again, "again", "REFRESH", HAND, &[k(K::KeyR)], &[B::West], &[]),
    row(Act::Ban, "ban", "BANISH", HAND, &[k(K::KeyB)], &[B::North], &[]),
    row(Act::Skip, "skip", "SKIP", HAND, &[k(K::KeyX)], &[B::LeftTrigger], &[]),
    row(Act::TabLeft, "tab_left", "PAGE BEFORE", BOOK, &[k(K::PageUp)], &[B::LeftTrigger], &[]),
    row(Act::TabRight, "tab_right", "NEXT PAGE", BOOK, &[k(K::Tab), k(K::PageDown)], &[B::RightTrigger], &[]),
    // (what YES is does it too, and whatever pauses on a pad: `Acts::strokes`)
    row(Act::Big, "big", "", 0, &[], &[], &[k(K::Space), k(K::Enter)]),
    row(Act::Point(Way::Up), "up", "", 0, &[], &[], &[k(K::ArrowUp), Stroke::Pad(B::DPadUp)]),
    row(Act::Point(Way::Down), "down", "", 0, &[], &[], &[k(K::ArrowDown), Stroke::Pad(B::DPadDown)]),
    row(Act::Point(Way::Left), "aside", "", 0, &[], &[], &[k(K::ArrowLeft), Stroke::Pad(B::DPadLeft)]),
    row(Act::Point(Way::Right), "across", "", 0, &[], &[], &[k(K::ArrowRight), Stroke::Pad(B::DPadRight)]),
    row(Act::Screen, "screen", "", 0, &[], &[], &[k(K::F11)]),
];

const ACTS: usize = TABLE.len();

impl Row {
    /// Something he does on a planet; the others are for pages.
    pub fn is_on_the_ground(&self) -> bool {
        self.at & GROUND != 0
    }
}

impl Act {
    pub const fn index(self) -> usize {
        match self {
            Act::Walk(w) => w as usize,
            Act::Jump => 4,
            Act::Slide => 5,
            Act::Use => 6,
            Act::Blink => 7,
            Act::Light => 8,
            Act::Pause => 9,
            Act::Yes => 10,
            Act::Back => 11,
            Act::Card(i) => 12 + if i < 3 { i as usize } else { 3 },
            Act::Again => 16,
            Act::Ban => 17,
            Act::Skip => 18,
            Act::TabLeft => 19,
            Act::TabRight => 20,
            Act::Big => 21,
            Act::Point(w) => 22 + w as usize,
            Act::Screen => 26,
        }
    }
    pub fn row(self) -> &'static Row {
        &TABLE[self.index()]
    }
    pub fn label(self) -> &'static str {
        self.row().label
    }
    /// On a pad the stick does it, or the finger: it can do without a button of its own.
    pub fn needs_no_button(self) -> bool {
        matches!(self, Act::Walk(_) | Act::Card(_))
    }
    /// He could be doing it without looking, at the very moment a page comes up.
    fn is_a_reflex(self) -> bool {
        matches!(self, Act::Jump | Act::Slide | Act::Blink)
    }
}

// ------------------------------------------------------------------ what keys are called

/// Every key that can be given something to do, and what it says on the cap. (The save calls it
/// what Bevy calls it.) Where there are two of a key, either is the one.
const KEYS: [(KeyCode, &str); 100] = [
    (K::KeyA, "A"), (K::KeyB, "B"), (K::KeyC, "C"), (K::KeyD, "D"), (K::KeyE, "E"), (K::KeyF, "F"), (K::KeyG, "G"),
    (K::KeyH, "H"), (K::KeyI, "I"), (K::KeyJ, "J"), (K::KeyK, "K"), (K::KeyL, "L"), (K::KeyM, "M"), (K::KeyN, "N"),
    (K::KeyO, "O"), (K::KeyP, "P"), (K::KeyQ, "Q"), (K::KeyR, "R"), (K::KeyS, "S"), (K::KeyT, "T"), (K::KeyU, "U"),
    (K::KeyV, "V"), (K::KeyW, "W"), (K::KeyX, "X"), (K::KeyY, "Y"), (K::KeyZ, "Z"),
    (K::Digit1, "1"), (K::Digit2, "2"), (K::Digit3, "3"), (K::Digit4, "4"), (K::Digit5, "5"),
    (K::Digit6, "6"), (K::Digit7, "7"), (K::Digit8, "8"), (K::Digit9, "9"), (K::Digit0, "0"),
    (K::Space, "SPACE"), (K::Enter, "ENTER"), (K::Tab, "TAB"), (K::Backspace, "BKSP"), (K::Escape, "ESC"),
    (K::ShiftLeft, "SHIFT"), (K::ControlLeft, "CTRL"), (K::AltLeft, "ALT"), (K::CapsLock, "CAPS"),
    (K::ArrowUp, "↑"), (K::ArrowDown, "↓"), (K::ArrowLeft, "←"), (K::ArrowRight, "→"),
    (K::Insert, "INS"), (K::Delete, "DEL"), (K::Home, "HOME"), (K::End, "END"), (K::PageUp, "PG UP"), (K::PageDown, "PG DN"),
    (K::Minus, "-"), (K::Equal, "="), (K::BracketLeft, "["), (K::BracketRight, "]"), (K::Backslash, "\\"),
    (K::Semicolon, ";"), (K::Quote, "'"), (K::Backquote, "`"), (K::Comma, ","), (K::Period, "."), (K::Slash, "/"), (K::IntlBackslash, "<"),
    (K::Numpad0, "NUM 0"), (K::Numpad1, "NUM 1"), (K::Numpad2, "NUM 2"), (K::Numpad3, "NUM 3"), (K::Numpad4, "NUM 4"),
    (K::Numpad5, "NUM 5"), (K::Numpad6, "NUM 6"), (K::Numpad7, "NUM 7"), (K::Numpad8, "NUM 8"), (K::Numpad9, "NUM 9"),
    (K::NumpadAdd, "NUM +"), (K::NumpadSubtract, "NUM -"), (K::NumpadMultiply, "NUM *"), (K::NumpadDivide, "NUM /"), (K::NumpadDecimal, "NUM ."),
    (K::F1, "F1"), (K::F2, "F2"), (K::F3, "F3"), (K::F4, "F4"), (K::F5, "F5"), (K::F6, "F6"), (K::F7, "F7"), (K::F8, "F8"),
    (K::F9, "F9"), (K::F10, "F10"), (K::F12, "F12"), (K::F13, "F13"), (K::F14, "F14"), (K::F15, "F15"),
    (K::Pause, "BREAK"), (K::ScrollLock, "SCROLL"), (K::NumLock, "NUM"), (K::ContextMenu, "MENU"),
];

const BUTTONS: [B; 17] = [
    B::South, B::East, B::West, B::North, B::LeftTrigger, B::RightTrigger, B::LeftTrigger2, B::RightTrigger2, B::Start, B::Select,
    B::LeftThumb, B::RightThumb, B::DPadUp, B::DPadDown, B::DPadLeft, B::DPadRight, B::Mode,
];

const CLICKS: [(MouseButton, &str); 5] = [
    (MouseButton::Left, "MouseLeft"),
    (MouseButton::Right, "MouseRight"),
    (MouseButton::Middle, "MouseMiddle"),
    (MouseButton::Back, "MouseBack"),
    (MouseButton::Forward, "MouseForward"),
];

/// Where there are two of a key, which of them stands for both.
fn plain(code: KeyCode) -> KeyCode {
    match code {
        K::ShiftRight => K::ShiftLeft,
        K::ControlRight => K::ControlLeft,
        K::AltRight => K::AltLeft,
        K::NumpadEnter => K::Enter,
        _ => code,
    }
}

/// What is on it. (F11 is not one of those to choose from: it is always the whole screen.)
fn written_on(code: KeyCode) -> &'static str {
    KEYS.iter().find(|(c, _)| *c == code).map_or(if code == K::F11 { "F11" } else { "?" }, |(_, n)| n)
}

/// The key a name stands for ("KeyW", "ArrowUp"): in a save, and in a `--pad` script.
pub fn key_named(name: &str) -> Option<KeyCode> {
    KEYS.iter().map(|(code, _)| *code).chain([K::F11, K::ShiftRight, K::ControlRight, K::AltRight, K::NumpadEnter]).find(|code| format!("{code:?}") == name)
}

pub fn button_named(name: &str) -> Option<GamepadButton> {
    BUTTONS.into_iter().find(|b| format!("{b:?}") == name)
}

impl Stroke {
    /// What the save calls it.
    fn name(self) -> String {
        match self {
            Stroke::Key(code) => format!("{code:?}"),
            Stroke::Pad(b) => format!("{b:?}"),
            Stroke::Mouse(m) => CLICKS.iter().find(|(c, _)| *c == m).map_or(String::new(), |(_, n)| n.to_string()),
        }
    }
    fn named(name: &str) -> Option<Stroke> {
        let click = CLICKS.iter().find(|(_, n)| *n == name).map(|(c, _)| Stroke::Mouse(*c));
        click.or_else(|| key_named(name).map(|code| Stroke::Key(plain(code)))).or_else(|| button_named(name).map(Stroke::Pad))
    }
}

/// Something drawn on a cap, where a word would not do (`ui::patches`). A button of a pad is told
/// by WHERE it is, which is right on every pad there is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Mark {
    /// The four on the right.
    Dot(Way),
    Bumper(Way),
    Trigger(Way),
    Stick(Way),
    /// Pushed in, like a button.
    Press(Way),
    Cross(Way),
    Menu,
    View,
    Mode,
    /// The whole mouse, and one of its buttons.
    Mouse,
    ClickLeft,
    ClickRight,
    ClickMiddle,
    ClickBack,
    ClickForward,
}

impl Mark {
    pub const ALL: [Mark; 25] = [
        Mark::Dot(Way::Down), Mark::Dot(Way::Right), Mark::Dot(Way::Left), Mark::Dot(Way::Up),
        Mark::Bumper(Way::Left), Mark::Bumper(Way::Right), Mark::Trigger(Way::Left), Mark::Trigger(Way::Right),
        Mark::Stick(Way::Left), Mark::Stick(Way::Right), Mark::Press(Way::Left), Mark::Press(Way::Right),
        Mark::Cross(Way::Up), Mark::Cross(Way::Down), Mark::Cross(Way::Left), Mark::Cross(Way::Right),
        Mark::Menu, Mark::View, Mark::Mode,
        Mark::Mouse, Mark::ClickLeft, Mark::ClickRight, Mark::ClickMiddle, Mark::ClickBack, Mark::ClickForward,
    ];

    fn of(stroke: Stroke) -> Option<Mark> {
        Some(match stroke {
            Stroke::Key(_) => return None,
            Stroke::Mouse(MouseButton::Left) => Mark::ClickLeft,
            Stroke::Mouse(MouseButton::Right) => Mark::ClickRight,
            Stroke::Mouse(MouseButton::Middle) => Mark::ClickMiddle,
            Stroke::Mouse(MouseButton::Back) => Mark::ClickBack,
            Stroke::Mouse(MouseButton::Forward) => Mark::ClickForward,
            Stroke::Mouse(_) => Mark::Mouse,
            Stroke::Pad(b) => match b {
                B::South => Mark::Dot(Way::Down),
                B::East => Mark::Dot(Way::Right),
                B::West => Mark::Dot(Way::Left),
                B::North => Mark::Dot(Way::Up),
                B::LeftTrigger => Mark::Bumper(Way::Left),
                B::RightTrigger => Mark::Bumper(Way::Right),
                B::LeftTrigger2 => Mark::Trigger(Way::Left),
                B::RightTrigger2 => Mark::Trigger(Way::Right),
                B::LeftThumb => Mark::Press(Way::Left),
                B::RightThumb => Mark::Press(Way::Right),
                B::DPadUp => Mark::Cross(Way::Up),
                B::DPadDown => Mark::Cross(Way::Down),
                B::DPadLeft => Mark::Cross(Way::Left),
                B::DPadRight => Mark::Cross(Way::Right),
                B::Start => Mark::Menu,
                B::Select => Mark::View,
                _ => Mark::Mode,
            },
        })
    }
}

/// What a cap has on it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Face {
    Word(String),
    Mark(Mark),
}

// ------------------------------------------------------------------ what he has made of it

/// His hands, as the save keeps them (`MetaSave::hands`). Of the table only what he has changed,
/// by name: a build that calls a key something else loses that one key and nothing around it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Habits {
    pub keys: BTreeMap<String, Vec<String>>,
    pub pad: BTreeMap<String, Vec<String>>,
    /// What his keyboard has printed on a key, where that is not what ours has: learned from him
    /// ([`Acts::learn`]).
    pub letters: BTreeMap<String, String>,
    pub stick_speed: f32,
    pub mouse_flip: bool,
    pub stick_flip: bool,
    /// The right stick walks and the left one looks.
    pub southpaw: bool,
    pub dead_zone: f32,
    /// Pressed once and it stays down.
    pub jump_once: bool,
    pub slide_once: bool,
    /// Until he has said: as much as [`RUMBLE`], and nothing at all if he has no use for the
    /// screen shaking either.
    pub rumble: Option<f32>,
    /// How much help a stick gets with looking round (`lean`).
    pub lean: f32,
}

impl Default for Habits {
    fn default() -> Self {
        Self {
            keys: BTreeMap::new(),
            pad: BTreeMap::new(),
            letters: BTreeMap::new(),
            stick_speed: 1.0,
            mouse_flip: false,
            stick_flip: false,
            southpaw: false,
            dead_zone: STICK_DEAD,
            jump_once: false,
            slide_once: false,
            rumble: None,
            lean: LEAN,
        }
    }
}

impl Habits {
    pub fn rumble(&self, shake: f32) -> f32 {
        self.rumble.unwrap_or(if shake > 0.0 { RUMBLE } else { 0.0 })
    }

    /// Whatever a file can say, made into something a hand can live with.
    pub fn mend(&mut self) {
        let fit = |v: &mut f32, lo: f32, hi: f32, or: f32| *v = if v.is_finite() { v.clamp(lo, hi) } else { or };
        fit(&mut self.stick_speed, STICK_SPEED_MIN, STICK_SPEED_MAX, 1.0);
        fit(&mut self.dead_zone, STICK_DEAD_MIN, STICK_DEAD_MAX, STICK_DEAD);
        fit(&mut self.lean, 0.0, 1.0, LEAN);
        if let Some(r) = &mut self.rumble {
            fit(r, 0.0, 1.0, RUMBLE);
        }
        self.keep(&Map::of(self));
    }

    /// Everything as it was when he bought it: which key does what, and nothing else.
    pub fn put_back(&mut self) {
        self.keys.clear();
        self.pad.clear();
    }

    pub fn is_as_bought(&self) -> bool {
        self.keys.is_empty() && self.pad.is_empty()
    }

    /// Give `act` this key, and only this one. Whoever is left without a key gets the one `act`
    /// had: they change places. Says who that was, or that it cannot be.
    pub fn give(&mut self, act: Act, stroke: Stroke) -> Result<Option<Act>, Refused> {
        let mut map = Map::of(self);
        let who = map.give(act, stroke)?;
        self.keep(&map);
        Ok(who)
    }

    fn keep(&mut self, map: &Map) {
        let differs = |own: &Vec<Stroke>, row: &[Stroke]| own.as_slice() != row;
        self.put_back();
        for r in &TABLE {
            let (keys, pad) = &map.0[r.act.index()];
            if differs(keys, r.keys) {
                self.keys.insert(r.name.into(), keys.iter().map(|s| s.name()).collect());
            }
            if differs(pad, &r.pad.iter().map(|b| Stroke::Pad(*b)).collect::<Vec<_>>()) {
                self.pad.insert(r.name.into(), pad.iter().map(|s| s.name()).collect());
            }
        }
    }
}

/// Why a key cannot have that.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refused {
    /// ESC pauses, ENTER is yes, the arrows point: he could lock himself out.
    Taken,
    /// This verb is not one for a pad, or for a mouse.
    NotHere,
}

impl Refused {
    /// In words, to the man who pressed it.
    pub fn because(self, s: Stroke) -> &'static str {
        match (self, s) {
            (_, Stroke::Mouse(_)) => "On a page a click is a click. Try a key.",
            (Refused::NotHere, _) => "On a pad the hand takes the card it lies on. Try a key.",
            (_, Stroke::Pad(_)) => "The cross moves the hand on every page. Try another.",
            (_, Stroke::Key(K::Enter)) => "ENTER says yes on every page. Try another.",
            (_, Stroke::Key(K::ArrowUp | K::ArrowDown | K::ArrowLeft | K::ArrowRight)) => "The arrows move the hand on every page. Try another.",
            (_, Stroke::Key(K::F11)) => "F11 is always the whole screen. Try another.",
            _ => "That one is spoken for. Try another.",
        }
    }
}

/// Who does what, right now: for every act its keys (and mouse buttons), and its buttons.
#[derive(Clone, PartialEq, Debug)]
pub struct Map([(Vec<Stroke>, Vec<Stroke>); ACTS]);

impl Default for Map {
    fn default() -> Self {
        Map::of(&Habits::default())
    }
}

impl Map {
    pub fn of(hands: &Habits) -> Map {
        let read = |from: &BTreeMap<String, Vec<String>>, name: &str, pad: bool| -> Option<Vec<Stroke>> {
            from.get(name).map(|l| l.iter().filter_map(|n| Stroke::named(n)).filter(|s| s.is_pad() == pad).collect())
        };
        let mut map = Map(std::array::from_fn(|i| {
            let r = &TABLE[i];
            let keys = read(&hands.keys, r.name, false).unwrap_or_else(|| r.keys.to_vec());
            let pad = read(&hands.pad, r.name, true).unwrap_or_else(|| r.pad.iter().map(|b| Stroke::Pad(*b)).collect());
            (keys, pad)
        }));
        // (a file somebody has been at, or one of another build)
        for i in 0..ACTS {
            for pad in [false, true] {
                let mine: Vec<Stroke> = map.list(i, pad).clone();
                let good: Vec<Stroke> = mine.iter().copied().filter(|s| map.allowed(&TABLE[i], *s) && !(0..i).any(|j| TABLE[j].at & TABLE[i].at != 0 && map.list(j, pad).contains(s))).collect();
                *map.list_mut(i, pad) = good;
            }
        }
        map.fill(&[]);
        map
    }

    fn list(&self, i: usize, pad: bool) -> &Vec<Stroke> {
        if pad { &self.0[i].1 } else { &self.0[i].0 }
    }
    fn list_mut(&mut self, i: usize, pad: bool) -> &mut Vec<Stroke> {
        if pad { &mut self.0[i].1 } else { &mut self.0[i].0 }
    }

    /// May this row have that key at all?
    fn allowed(&self, r: &Row, s: Stroke) -> bool {
        let known = match s {
            Stroke::Key(c) => KEYS.iter().any(|(o, _)| *o == c),
            // (a click on a page is a click)
            Stroke::Mouse(m) => r.at & GROUND != 0 && CLICKS.iter().any(|(o, _)| *o == m),
            Stroke::Pad(b) => !matches!(r.act, Act::Card(_)) && BUTTONS.contains(&b),
        };
        known
            && (s != k(K::Escape) || r.fixed.contains(&s))
            && !TABLE.iter().any(|o| {
                // (the arrows walk, if he likes, and so does the cross: nobody points on the ground)
                let there = if matches!(o.act, Act::Point(_)) { PAGE } else { o.at };
                o.act != r.act && o.fixed.contains(&s) && there & r.at & PAGE != 0
            })
    }

    fn free(&self, i: usize, s: Stroke) -> bool {
        self.allowed(&TABLE[i], s) && !(0..ACTS).any(|j| j != i && TABLE[j].at & TABLE[i].at != 0 && self.list(j, s.is_pad()).contains(&s))
    }

    fn give(&mut self, act: Act, s: Stroke) -> Result<Option<Act>, Refused> {
        let (i, pad) = (act.index(), s.is_pad());
        if (pad && matches!(act, Act::Card(_))) || (matches!(s, Stroke::Mouse(_)) && act.row().at & GROUND == 0) {
            return Err(Refused::NotHere);
        }
        if !self.allowed(act.row(), s) {
            return Err(Refused::Taken);
        }
        let had = std::mem::replace(self.list_mut(i, pad), vec![s]);
        let mut who = None;
        for j in (0..ACTS).filter(|j| *j != i && TABLE[*j].at & TABLE[i].at != 0) {
            let list = self.list_mut(j, pad);
            if list.contains(&s) {
                list.retain(|o| *o != s);
                who = who.or(Some(TABLE[j].act));
            }
        }
        self.fill(&had);
        Ok(who.filter(|w| *w != act))
    }

    /// Nobody goes without: whoever has nothing left gets what there is `over`, or his own key
    /// back, or the first one nobody has.
    fn fill(&mut self, over: &[Stroke]) {
        for i in 0..ACTS {
            let r = &TABLE[i];
            for pad in [false, true] {
                if r.at == 0 || !self.list(i, pad).is_empty() || (pad && r.act.needs_no_button()) {
                    continue;
                }
                let fits = |m: &Map, l: &[Stroke]| l.iter().copied().filter(|s| s.is_pad() == pad && m.free(i, *s)).collect::<Vec<_>>();
                let mut got = fits(self, over);
                if got.is_empty() {
                    got = if pad { fits(self, &r.pad.iter().map(|b| Stroke::Pad(*b)).collect::<Vec<_>>()) } else { fits(self, r.keys) };
                }
                if got.is_empty() {
                    let any: Vec<Stroke> = if pad { BUTTONS.iter().map(|b| Stroke::Pad(*b)).collect() } else { KEYS.iter().map(|(c, _)| k(*c)).collect() };
                    got = fits(self, &any).into_iter().take(1).collect();
                }
                *self.list_mut(i, pad) = got;
            }
        }
    }

    /// What does it: his own first.
    fn strokes(&self, act: Act, pad: bool) -> impl Iterator<Item = Stroke> + '_ {
        // (the big button of a page is whatever says yes, and whatever pauses on a pad)
        let also = match (act, pad) {
            (Act::Big, false) => self.list(Act::Yes.index(), false).as_slice(),
            (Act::Big, true) => self.list(Act::Pause.index(), true).as_slice(),
            _ => &[],
        };
        let own = self.list(act.index(), pad).as_slice();
        let fixed = act.row().fixed.iter().filter(move |s| s.is_pad() == pad && !own.contains(s) && !also.contains(s));
        own.iter().chain(also).chain(fixed).copied()
    }

    /// For the page HANDS.
    pub fn keys(&self, act: Act) -> &[Stroke] {
        self.list(act.index(), false)
    }
    pub fn buttons(&self, act: Act) -> &[Stroke] {
        self.list(act.index(), true)
    }
}

// ------------------------------------------------------------------ what was done

/// What there is in front of him.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Page {
    pub state: AppState,
    pub phase: RunPhase,
    pub settings: bool,
}

impl Page {
    pub fn is_ground(&self) -> bool {
        self.state == AppState::InRun && self.phase == RunPhase::Playing && !self.settings
    }
    /// How long a page that nobody asked for does not listen to a hand that is still running and
    /// jumping (see [`Acts::deaf`]).
    fn uninvited(&self) -> Option<f32> {
        match (self.state, self.phase) {
            _ if self.settings => None,
            (AppState::InRun, RunPhase::LevelUp | RunPhase::Modal) => Some(REFLEX_SECS),
            (AppState::Results, _) => Some(REFLEX_RESULTS_SECS),
            _ => None,
        }
    }
}

/// One pad, this frame. Sticks as they come, up is up.
#[derive(Clone, Default, Debug)]
pub struct PadTouch {
    pub who: Option<Entity>,
    pub down: Vec<GamepadButton>,
    pub just: Vec<GamepadButton>,
    pub left: Vec2,
    pub right: Vec2,
}

/// What the devices say this frame, before anybody has made sense of it.
#[derive(Clone, Default, Debug)]
pub struct Touch {
    pub down: Vec<Stroke>,
    pub just: Vec<Stroke>,
    /// How far the mouse went, in counts.
    pub mouse: Vec2,
    pub pads: Vec<PadTouch>,
    pub page: Page,
}

/// How a pad lies about, so that a stick that leans is told from a thumb.
#[derive(Clone, Copy, Debug)]
struct Lying {
    who: Entity,
    /// Where each stick is when nobody touches it.
    left: Vec2,
    right: Vec2,
    /// Somebody has a thumb on it: its sticks count.
    awake: bool,
}

/// How far along a held way is.
#[derive(Clone, Copy, Debug)]
struct Pointing {
    way: Way,
    again_in: f32,
}

#[derive(Resource, Debug)]
pub struct Acts {
    map: Map,
    hands: Habits,
    mouse_speed: f32,
    just: Vec<Stroke>,
    held: Vec<Stroke>,
    gone: Vec<Stroke>,
    /// Used up, until they are let go of.
    spent: Vec<Stroke>,
    /// Down since before this page came up: they do not point on it.
    stale: Vec<Stroke>,
    /// How long ago each was last pressed.
    pressed: Vec<(Stroke, f32)>,
    /// The first thing pressed this frame, whatever it was: for the page that is asking
    /// ([`Self::listen`]).
    fresh: Option<Stroke>,
    /// Somebody is asking for a key: nothing means anything but that.
    hush: bool,
    /// Somebody is typing: on a page only the keys nobody can change mean anything.
    pub typing: bool,
    poked: u32,
    walk: Vec2,
    /// Radians this frame: to the right, and down.
    pub look: Vec2,
    /// What of that came off a stick, at rest or not.
    looking: bool,
    /// The stick that looks, on a page: how far it is pushed down, -1 to 1.
    pub scroll: f32,
    way: Option<Way>,
    pointing: Option<Pointing>,
    /// Where the walking stick was held when the page came up. It points at nothing until it has
    /// been let go of, or turned.
    lying: Option<Vec2>,
    /// How far the turn at the rim has wound itself up, 0 to 1.
    edge: f32,
    page: Page,
    page_age: f32,
    /// The pad last touched, and whether it is what he has in his hand.
    pad: Option<Entity>,
    on_pad: bool,
    pads: Vec<Lying>,
    /// What the sticks say that somebody has a thumb on.
    thumbs: [Vec2; 2],
    /// How long since a key was touched, and since a pad was.
    quiet: [f32; 2],
    /// How far the mouse has gone lately, while the pad is what he has in his hand.
    nudge: f32,
    /// Another number, another set of caps.
    version: u32,
    /// The pad he was holding went this frame. (One that goes flat on the title is not missed in the
    /// run he starts with his keys.)
    pulled: bool,
    latch: [Latch; 2],
    stirred: bool,
    /// He has taken the mouse up this frame, or clicked with it.
    moused: bool,
    dt: f32,
    /// What the sticks of the pad last touched really say, for the page that shows them.
    pub sticks: [Vec2; 2],
}

impl Default for Acts {
    fn default() -> Self {
        Self {
            map: Map::default(),
            hands: Habits::default(),
            mouse_speed: 1.0,
            just: Vec::new(),
            held: Vec::new(),
            gone: Vec::new(),
            spent: Vec::new(),
            stale: Vec::new(),
            pressed: Vec::new(),
            fresh: None,
            hush: false,
            typing: false,
            poked: 0,
            walk: Vec2::ZERO,
            look: Vec2::ZERO,
            looking: false,
            scroll: 0.0,
            way: None,
            pointing: None,
            lying: None,
            edge: 0.0,
            page: Page::default(),
            page_age: 0.0,
            pad: None,
            on_pad: false,
            pads: Vec::new(),
            thumbs: [Vec2::ZERO; 2],
            quiet: [1e3, 1e3],
            nudge: 0.0,
            version: 1,
            pulled: false,
            latch: [Latch::default(); 2],
            stirred: false,
            moused: false,
            dt: 0.0,
            sticks: [Vec2::ZERO; 2],
        }
    }
}

impl Acts {
    // ---- asking

    /// It was done this frame.
    pub fn just(&self, act: Act) -> bool {
        self.poked & (1 << act.index()) != 0 || (!self.hush && self.live(act).any(|s| self.just.contains(&s) && !self.spent.contains(&s)))
    }
    pub fn held(&self, act: Act) -> bool {
        !self.hush && self.live(act).any(|s| self.held.contains(&s) && !self.spent.contains(&s))
    }
    pub fn let_go(&self, act: Act) -> bool {
        !self.hush && self.live(act).any(|s| self.gone.contains(&s)) && !self.held(act)
    }
    /// The button that pauses, on a page: whatever its big button says.
    pub fn start(&self) -> bool {
        !self.hush && self.map.strokes(Act::Pause, true).any(|s| self.just.contains(&s) && !self.spent.contains(&s))
    }
    /// Anything at all was pressed this frame, whatever it does elsewhere. (He has seen this film.)
    pub fn anything(&self) -> bool {
        !self.hush && (self.poked != 0 || !self.just.is_empty())
    }
    /// It was done this frame, and that is that: the press is used up.
    pub fn take(&mut self, act: Act) -> bool {
        let yes = self.just(act);
        if yes {
            self.spend(act);
        }
        yes
    }
    pub fn spend(&mut self, act: Act) {
        self.poked &= !(1 << act.index());
        let mine: Vec<Stroke> = self.live(act).filter(|s| self.just.contains(s) || self.held.contains(s)).collect();
        self.spent.extend(mine);
    }
    /// Everything pressed this frame has been answered: what closed a page says nothing on the
    /// next one. (Walking goes on: nobody shuts a chest with his feet.)
    pub fn spend_all(&mut self) {
        self.poked = 0;
        let feet = |s: Stroke| Way::ALL.into_iter().any(|w| self.map.strokes(Act::Walk(w), s.is_pad()).any(|o| o == s));
        let spend: Vec<Stroke> = self.just.iter().copied().filter(|s| !feet(*s)).collect();
        self.spent.extend(spend);
    }

    /// Which way he walks and how fast: to the right and ahead, at most 1 long.
    pub fn walk(&self) -> Vec2 {
        if self.hush { Vec2::ZERO } else { self.walk }
    }
    /// The stick that looks round is being used.
    pub fn is_looking(&self) -> bool {
        self.looking
    }
    /// Which way the finger goes this frame. A way that is held goes on by itself.
    pub fn way(&self) -> Option<Way> {
        self.way.filter(|_| !self.hush)
    }
    /// The way is this page's own affair, and nobody else's this frame.
    pub fn take_way(&mut self) -> Option<Way> {
        let w = self.way();
        self.way = None;
        w
    }

    /// What did it is something he also jumps or slides with.
    pub fn by_reflex(&self, act: Act) -> bool {
        self.live(act).any(|s| self.just.contains(&s) && self.is_reflex(s))
    }
    /// A page that came up by itself does not listen to a reflex yet: the thumb that was jumping
    /// has to have seen it.
    pub fn deaf(&self) -> bool {
        self.page.uninvited().is_some_and(|secs| self.page_age < secs)
    }

    /// He has a pad in his hand.
    pub fn on_pad(&self) -> bool {
        self.on_pad
    }
    /// That pad.
    pub fn pad(&self) -> Option<Entity> {
        self.pad.filter(|_| self.on_pad)
    }
    /// Somebody is there: something was touched this frame.
    pub fn stirred(&self) -> bool {
        self.stirred
    }
    /// He has put the pad down for the mouse, or clicked with it: whoever points without one stops.
    pub fn mouse_came(&self) -> bool {
        self.moused
    }
    pub fn map(&self) -> &Map {
        &self.map
    }

    // ---- answering for somebody

    /// The bots' hand, and `--dev`'s.
    pub fn poke(&mut self, act: Act) {
        self.poked |= 1 << act.index();
    }
    /// Nothing was pressed after all (headless has nobody else to say so once a frame).
    pub fn clear(&mut self) {
        self.poked = 0;
    }

    /// Somebody is asking which key it shall be: from now on nothing means anything, until
    /// [`Self::hear`] has had an answer.
    pub fn listen(&mut self) {
        self.hush = true;
        self.fresh = None;
        self.spent.extend(self.held.iter().copied());
    }
    pub fn hear(&mut self) -> Option<Stroke> {
        let s = self.fresh.take()?;
        self.spent.push(s);
        Some(s)
    }
    pub fn stop_listening(&mut self) {
        self.hush = false;
    }

    // ---- what it is called

    /// A new one whenever a cap on the glass has to be drawn again.
    pub fn version(&self) -> u32 {
        self.version
    }
    /// What to print on the cap of something that does this. On a pad there may be nothing: the
    /// finger does it.
    pub fn face(&self, act: Act) -> Option<Face> {
        self.map.strokes(act, self.on_pad).next().map(|s| self.face_of(s))
    }
    /// All of them, for a page with room.
    pub fn faces(&self, act: Act) -> Vec<Face> {
        self.map.strokes(act, self.on_pad).map(|s| self.face_of(s)).collect()
    }
    pub fn face_of(&self, s: Stroke) -> Face {
        match s {
            Stroke::Key(code) => {
                let own = self.hands.letters.get(&format!("{code:?}")).cloned();
                Face::Word(own.unwrap_or_else(|| written_on(code).to_string()))
            }
            _ => Face::Mark(Mark::of(s).unwrap_or(Mark::Mode)),
        }
    }
    pub fn stick_that_walks(&self) -> Face {
        Face::Mark(Mark::Stick(if self.hands.southpaw { Way::Right } else { Way::Left }))
    }
    /// What he walks with: four keys, or a stick.
    pub fn walking(&self) -> Vec<Face> {
        if self.on_pad {
            return vec![self.stick_that_walks()];
        }
        // (in the order they lie under the fingers: W A S D)
        let four: Vec<Face> = [Way::Up, Way::Left, Way::Down, Way::Right].into_iter().filter_map(|w| self.face(Act::Walk(w))).collect();
        let word: Option<String> = four.iter().map(|f| if let Face::Word(w) = f { Some(w.as_str()).filter(|w| w.chars().count() == 1) } else { None }).collect();
        word.map_or(four, |w| vec![Face::Word(w)])
    }
    /// And what he looks round with.
    pub fn looking_with(&self) -> Face {
        Face::Mark(if self.on_pad { Mark::Stick(if self.hands.southpaw { Way::Left } else { Way::Right }) } else { Mark::Mouse })
    }

    // ---- keys that stay down

    /// Jump, and whether it is held; for somebody whose hands get tired it holds itself until he
    /// is down again.
    pub fn jump(&mut self, on_foot: bool) -> (bool, bool) {
        let (just, held) = (self.just(Act::Jump), self.held(Act::Jump));
        let (once, dt) = (self.hands.jump_once, self.dt);
        self.latch[0].feel(once, just, held, on_foot, dt, false)
    }
    /// The same for the slide: pressed once it goes on until it is spent, or he jumps, or he
    /// presses again. In the air one press is a slam.
    pub fn slide(&mut self, on_foot: bool, sliding: bool) -> (bool, bool) {
        let (just, held) = (self.just(Act::Slide), self.held(Act::Slide));
        let (once, dt, over) = (self.hands.slide_once, self.dt, (on_foot && !sliding) || self.just(Act::Jump));
        self.latch[1].feel(once, just, held, over, dt, true)
    }

    // ---- making sense of it

    fn live(&self, act: Act) -> impl Iterator<Item = Stroke> + '_ {
        let typing = self.typing && act.row().at & GROUND == 0;
        let fixed = act.row().fixed;
        self.map.strokes(act, false).filter(move |s| !typing || (fixed.contains(s) && *s != k(K::Space))).chain(self.map.strokes(act, true))
    }

    fn is_reflex(&self, s: Stroke) -> bool {
        TABLE.iter().any(|r| r.act.is_a_reflex() && self.map.strokes(r.act, s.is_pad()).any(|o| o == s))
    }

    /// One frame of the devices.
    pub fn take_in(&mut self, t: &Touch, hands: &Habits, mouse_speed: f32, dt: f32) {
        self.dt = dt;
        self.poked = 0;
        self.mouse_speed = mouse_speed;
        if self.hands != *hands {
            self.map = Map::of(hands);
            self.hands = hands.clone();
            self.version += 1;
        }
        if self.page != t.page {
            // whatever is down now was meant for the page before
            self.stale = self.held.clone();
            self.lying = Some(self.thumbs[self.hands.southpaw as usize]);
            self.pointing = None;
            self.page = t.page.clone();
            self.page_age = 0.0;
        } else {
            self.page_age += dt;
        }
        self.whose(t, dt);

        // ---- every pad there is, on top of the keys. (Whatever the glass says: a thumb on a
        // stick and a finger on a trackpad that calls itself a mouse are one man on a sofa.)
        let mut down: Vec<Stroke> = t.down.clone();
        let mut just: Vec<Stroke> = t.just.clone();
        let add = |to: &mut Vec<Stroke>, from: &[GamepadButton]| {
            for s in from.iter().map(|b| Stroke::Pad(*b)) {
                if !to.contains(&s) {
                    to.push(s);
                }
            }
        };
        self.thumbs = [Vec2::ZERO; 2];
        for p in &t.pads {
            add(&mut down, &p.down);
            add(&mut just, &p.just);
            if self.pads.iter().any(|l| Some(l.who) == p.who && l.awake) {
                for (thumb, now) in self.thumbs.iter_mut().zip([p.left, p.right]) {
                    if now.length() > thumb.length() {
                        *thumb = now;
                    }
                }
            }
        }
        self.sticks = t.pads.iter().find(|p| p.who == self.pad).or(t.pads.first()).map_or([Vec2::ZERO; 2], |p| [p.left, p.right]);
        self.fresh = just.first().copied();
        if !self.page.is_ground() {
            // (on a page a click is a click, and the page takes it from there)
            down.retain(|s| !matches!(s, Stroke::Mouse(_)));
            just.retain(|s| !matches!(s, Stroke::Mouse(_)));
        }
        self.gone = self.held.iter().copied().filter(|s| !down.contains(s)).collect();
        self.spent.retain(|s| down.contains(s));
        self.stale.retain(|s| down.contains(s));
        for (_, ago) in &mut self.pressed {
            *ago += dt;
        }
        for s in &just {
            let last = self.pressed.iter().position(|(o, _)| o == s);
            let rested = last.map_or(f32::MAX, |i| self.pressed.swap_remove(i).1);
            self.pressed.push((*s, 0.0));
            if self.page.uninvited().is_some() && self.is_reflex(*s) && (self.deaf() || rested < REST_SECS) {
                self.spent.push(*s);
            }
        }
        (self.just, self.held) = (just, down);

        // ---- feet
        let [left, right] = self.thumbs;
        let (walk, look) = if self.hands.southpaw { (right, left) } else { (left, right) };
        let mut keys = Vec2::ZERO;
        for w in Way::ALL {
            if self.held(Act::Walk(w)) {
                keys += w.on_stick();
            }
        }
        self.walk = if keys != Vec2::ZERO { keys.normalize() } else { pushed(walk, self.hands.dead_zone) };

        // ---- eyes
        let push = pushed(look, self.hands.dead_zone);
        self.looking = push != Vec2::ZERO;
        let ground = self.page.is_ground();
        self.look = Vec2::ZERO;
        if ground {
            let m = t.mouse * CAM_SENS * self.mouse_speed;
            self.look += Vec2::new(m.x, if self.hands.mouse_flip { -m.y } else { m.y });
        }
        let rate = turn(push, &mut self.edge, dt) * self.hands.stick_speed;
        if ground {
            self.look += Vec2::new(rate.x, if self.hands.stick_flip { rate.y } else { -rate.y }) * dt;
        }
        self.scroll = if ground { 0.0 } else { -push.y };

        // ---- and the finger
        self.point(if ground { Vec2::ZERO } else { walk }, dt);

        // ALT and ENTER are the screen's (and not also an answer to whatever is being asked), and
        // SHIFT and TAB go the other way, as they do everywhere
        for (with, key, act) in [(K::AltLeft, K::Enter, Act::Screen), (K::ShiftLeft, K::Tab, Act::TabLeft)] {
            if self.held.contains(&k(with)) && self.just.contains(&k(key)) {
                self.spent.push(k(key));
                self.poke(act);
            }
        }
    }

    /// Whose turn it is: the one he touched last. A button and a key are touches at once. A stick
    /// is one when it is pushed away from where it lies, which is not the middle on an old pad;
    /// and it learns where that is, quickly while nobody pushes it and very slowly while somebody
    /// does. The mouse waits until the pad has been let alone.
    fn whose(&mut self, t: &Touch, dt: f32) {
        let was = self.on_pad;
        self.quiet[0] += dt;
        self.quiet[1] += dt;
        self.nudge = (self.nudge + t.mouse.length() - NUDGE_FORGOTTEN * dt).max(0.0);

        let gone: Vec<Lying> = self.pads.iter().copied().filter(|l| !t.pads.iter().any(|p| p.who == Some(l.who))).collect();
        self.pads.retain(|l| t.pads.iter().any(|p| p.who == Some(l.who)));
        self.pulled = false;
        if let Some(l) = gone.iter().find(|l| Some(l.who) == self.pad) {
            self.pulled = self.on_pad || l.awake;
            (self.pad, self.on_pad) = (None, false);
        }

        let keys = !t.just.is_empty();
        let (mut pressed, mut leaned) = (None, None);
        for p in &t.pads {
            let Some(who) = p.who else { continue };
            let i = self.pads.iter().position(|l| l.who == who).unwrap_or_else(|| {
                // (plugged in with a thumb on it, it does not lie there)
                let lies = |v: Vec2| if v.length() < STICK_LIES { v } else { Vec2::ZERO };
                self.pads.push(Lying { who, left: lies(p.left), right: lies(p.right), awake: false });
                self.pads.len() - 1
            });
            let mine = self.on_pad && self.pad == Some(who);
            let l = &mut self.pads[i];
            let mut off: f32 = 0.0;
            for (now, lay) in [(p.left, &mut l.left), (p.right, &mut l.right)] {
                // (a stick that comes back to the middle has been let go of, not taken)
                let far = if now.length() > STICK_TOUCH { now.distance(*lay) } else { 0.0 };
                let secs = if far > STICK_TOUCH { STICK_WEAR_SECS } else { STICK_REST_SECS };
                *lay += (now - *lay) * (1.0 - (-dt / secs).exp());
                off = off.max(far);
            }
            if off > STICK_TOUCH {
                leaned = leaned.or(Some(who));
            }
            if !p.just.is_empty() {
                pressed = Some(who);
            }
            l.awake = mine || !p.just.is_empty() || off > if l.awake { STICK_TOUCH * 0.5 } else { STICK_TOUCH };
        }
        if pressed.is_some() || leaned.is_some() {
            self.quiet[1] = 0.0;
        }

        let mouse = self.nudge > NUDGE && self.quiet[1] > GRIP_SECS;
        self.stirred = keys || t.mouse != Vec2::ZERO || !t.down.is_empty() || self.quiet[1] == 0.0 || t.pads.iter().any(|p| !p.down.is_empty());
        self.moused = t.just.iter().any(|s| matches!(s, Stroke::Mouse(_))) || (mouse && self.on_pad);
        if keys {
            self.quiet[0] = 0.0;
        }
        // (a stick held while he presses a key: the words wait until the key has been let alone)
        if let Some(who) = pressed.or(leaned.filter(|_| !keys && self.quiet[0] > GRIP_SECS)) {
            (self.pad, self.on_pad, self.nudge) = (Some(who), true, 0.0);
        } else if keys || mouse {
            self.on_pad = false;
        }
        if was != self.on_pad {
            self.version += 1;
        }
    }

    /// Which way the finger goes. A press goes one; a way that is held goes on after a while.
    fn point(&mut self, stick: Vec2, dt: f32) {
        self.way = None;
        // the stick he was running with when the page came up is not pointing at anything
        if let Some(lie) = self.lying {
            if stick.length() < POINT_LET_GO || (lie.length() > 0.01 && stick.angle_to(lie).abs() > POINT_TURNED) || lie.length() < POINT_LET_GO {
                self.lying = None;
            }
        }
        let tapped = Way::ALL.into_iter().find(|w| self.just(Act::Point(*w)));
        let on = self.pointing.map(|p| p.way);
        let held = |w: Way| self.live(Act::Point(w)).any(|s| self.held.contains(&s) && !self.stale.contains(&s) && !self.spent.contains(&s));
        let pushed = Way::ALL.into_iter().filter(|_| self.lying.is_none()).max_by(|a, b| stick.dot(a.on_stick()).total_cmp(&stick.dot(b.on_stick())));
        let leaning = match on {
            // (it lets go later than it takes hold, and rolls over to the next way in one move)
            Some(w) if self.lying.is_none() && stick.dot(w.on_stick()) > POINT_LET_GO => Some(w),
            _ => pushed.filter(|w| stick.dot(w.on_stick()) > POINT_TAKES),
        };
        let now = tapped.or_else(|| on.filter(|w| held(*w))).or(leaning);
        match (self.pointing.as_mut(), now) {
            (Some(p), Some(w)) if p.way == w && tapped.is_none() => {
                // (no frame counts for more than this, or on a machine that draws four a second a
                // short press is a long one)
                p.again_in -= dt.min(1.0 / 15.0);
                if p.again_in <= 0.0 {
                    p.again_in = POINT_EVERY;
                    self.way = Some(w);
                }
            }
            (_, Some(w)) => {
                self.pointing = Some(Pointing { way: w, again_in: POINT_AFTER });
                self.way = Some(w);
            }
            (_, None) => self.pointing = None,
        }
    }

    /// A key says something else on his keyboard than on ours: the cap says what he sees. Answers
    /// whether that is news. (With SHIFT a letter is the same letter; whatever else there is on a
    /// key is something else, and he slides with SHIFT.)
    fn learn(&mut self, code: KeyCode, said: &Key, shift: bool, letters: &mut BTreeMap<String, String>) -> bool {
        let Key::Character(c) = said else { return false };
        if shift && !c.chars().all(char::is_alphabetic) {
            return false;
        }
        // (the figures stay what they are: with a French keyboard they come with SHIFT)
        let Some((_, ours)) = KEYS.iter().find(|(o, n)| *o == code && n.chars().count() == 1 && !n.starts_with(|c: char| c.is_ascii_digit())) else { return false };
        let said = c.to_uppercase();
        let name = format!("{code:?}");
        let known = letters.get(&name).map_or(*ours, |s| s.as_str());
        if known == said || said.chars().count() != 1 || said.trim().is_empty() || !crate::ui::typeface::missing(&said).is_empty() {
            return false;
        }
        if said == *ours {
            letters.remove(&name);
        } else {
            letters.insert(name, said);
        }
        true
    }
}

/// A key that has to be held, or one that is pressed once and stays down.
#[derive(Clone, Copy, Default, Debug)]
struct Latch(Option<f32>);

impl Latch {
    /// What comes of it: was it pressed, is it held. `over`: what it was for is done. `again` ends
    /// it, where a second press means STOP and not ONCE MORE.
    fn feel(&mut self, once: bool, just: bool, held: bool, over: bool, dt: f32, again: bool) -> (bool, bool) {
        if !once {
            self.0 = None;
            return (just, held);
        }
        if just && again && self.0.is_some() {
            self.0 = None;
            return (false, false);
        }
        if just {
            self.0 = Some(0.0);
        } else if let Some(age) = &mut self.0 {
            *age += dt;
            // (it takes a moment to leave the ground, or to be sliding)
            if over && *age > ONCE_SECS {
                self.0 = None;
            }
        }
        (just, self.0.is_some())
    }
}

/// A stick, without what a worn one says when nobody touches it, and with all of its way left: 0
/// at the edge of the dead zone, 1 a little before the rim (an old one never gets there).
pub fn pushed(raw: Vec2, dead: f32) -> Vec2 {
    let len = raw.length();
    if len <= dead {
        return Vec2::ZERO;
    }
    raw / len * ((len - dead) / (STICK_RIM - dead)).clamp(0.0, 1.0)
}

/// How fast a pushed stick turns the view, radians a second (right, and up). Slowly near the
/// middle, where he is aiming; and at the rim it winds itself up, or a man could die behind
/// himself while he turns round.
fn turn(push: Vec2, edge: &mut f32, dt: f32) -> Vec2 {
    // (a thumb that pushes sideways also pushes a little up, and does not mean it)
    let off_axis = |a: f32, b: f32| {
        let lost = LOOK_CROSS * b.abs();
        a.signum() * ((a.abs() - lost) / (1.0 - lost)).max(0.0)
    };
    let push = Vec2::new(off_axis(push.x, push.y), off_axis(push.y, push.x));
    let len = push.length().min(1.0);
    let rim = push.x.abs() > LOOK_RIM;
    *edge = if rim { (*edge + dt / LOOK_WIND_SECS).min(1.0) } else { (*edge - dt / LOOK_UNWIND_SECS).max(0.0) };
    if len <= 0.0 {
        return Vec2::ZERO;
    }
    let base = push / len * len.powf(LOOK_CURVE);
    Vec2::new(base.x * LOOK_TURN + push.x.signum() * if rim { LOOK_EDGE * *edge } else { 0.0 }, base.y * LOOK_TILT)
}

// ------------------------------------------------------------------ the devices

/// The two long triggers are buttons to us, and a finger that has to go three quarters of the way
/// has jumped too late.
fn light_triggers(mut pads: Query<&mut GamepadSettings, Added<GamepadSettings>>) {
    for mut s in &mut pads {
        for b in [B::LeftTrigger2, B::RightTrigger2] {
            if let Ok(light) = ButtonSettings::new(TRIGGER_DOWN, TRIGGER_UP) {
                s.button_settings.insert(b, light);
            }
        }
    }
}

/// Look at every device there is, once.
#[allow(clippy::too_many_arguments)]
pub fn read(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    clicks: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut typed: MessageReader<KeyboardInput>,
    pads: Query<(Entity, &Gamepad)>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut save: ResMut<MetaSave>,
    page: (Res<State<AppState>>, Res<RunPhase>, Res<SettingsOpen>),
    mut acts: ResMut<Acts>,
) {
    let strokes = |keys: &mut dyn Iterator<Item = &KeyCode>, clicks: &mut dyn Iterator<Item = &MouseButton>| -> Vec<Stroke> {
        let mut all: Vec<Stroke> = Vec::new();
        for s in keys.map(|c| Stroke::Key(plain(*c))).chain(clicks.map(|m| Stroke::Mouse(*m))) {
            if !all.contains(&s) {
                all.push(s);
            }
        }
        all
    };
    // (a pad speaks to every program there is: only the one he is looking at listens)
    let looking = crate::screen::posed() || window.single().is_ok_and(|w| w.focused);
    let touch = Touch {
        down: strokes(&mut keys.get_pressed(), &mut clicks.get_pressed()),
        just: strokes(&mut keys.get_just_pressed(), &mut clicks.get_just_pressed()),
        mouse: motion.delta,
        pads: pads
            .iter()
            .map(|(who, g)| {
                if !looking {
                    return PadTouch { who: Some(who), ..default() };
                }
                PadTouch { who: Some(who), down: g.get_pressed().copied().collect(), just: g.get_just_pressed().copied().collect(), left: g.left_stick(), right: g.right_stick() }
            })
            .collect(),
        page: Page { state: *page.0.get(), phase: *page.1, settings: page.2 .0 },
    };
    acts.take_in(&touch, &save.hands, save.sensitivity, time.delta_secs());

    let chord = keys.any_pressed([K::ControlLeft, K::ControlRight, K::AltLeft, K::AltRight, K::SuperLeft, K::SuperRight]);
    let shift = keys.any_pressed([K::ShiftLeft, K::ShiftRight]);
    for key in typed.read().filter(|key| key.state.is_pressed() && !chord) {
        let mut letters = save.hands.letters.clone();
        if acts.learn(key.key_code, &key.logical_key, shift, &mut letters) {
            save.hands.letters = letters;
        }
    }
}

/// The pad he was playing with is gone (a flat battery, a cat): nothing goes on without him. In a
/// squad the world does, and the autopilot walks for him behind the page (`coop::autopilot_local`).
fn unplugged(acts: Res<Acts>, mut phase: ResMut<RunPhase>, mut gone: ResMut<PadGone>) {
    if acts.pulled && *phase == RunPhase::Playing {
        *phase = RunPhase::Paused;
        gone.0 = true;
    } else if gone.0 && *phase != RunPhase::Paused {
        gone.0 = false;
    }
}

/// Why the game is standing still: the page of the pause says so (`ui::table`).
#[derive(Resource, Default)]
pub struct PadGone(pub bool);
