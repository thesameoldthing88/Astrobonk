//! THE RADIO: everything the game has to say in words, as a transcript under the clock.
//!
//! Two channels, each on its own strip so neither talks over the other: whatever is HAPPENING
//! (`messages::BannerMsg`, one line at a time) and whatever is being SAID: Mission Control, who
//! is on the line for most of it, and anybody else with a voice (`voice.rs` decides who speaks
//! and when; this prints it, with the name of whoever it is on a strip of tape). The words
//! arrive the way a teleprinter sends them, with a signal dancing beside them while they do.
//!
//! **Never across the middle of the screen, and never on top of anything** ([`room_for`]). Under
//! the clock while he runs; while he reads a page, wherever that page has left room for a strip,
//! and if it has left none, the strip waits until he looks up. Where there is no run there is no
//! clock and nothing happening, but there may still be a voice in a kitchen: then it is at the
//! foot of the page. Where the glass is crowded (a boss is up, a page is open, the writing is
//! made large) there is one strip at a time: whoever has it finishes, and only a warning does not
//! wait its turn.
//!
//! **The news** ([`BannerQueue`]) says a thing once however often it happens while it is being
//! said, says what is dangerous first, and does not say what has stopped being news.

use super::caps;
use super::hud::{BossBar, BossPatch, RIM, ROOM_FOR_BOTH};
use super::kit::{anew, column, legible, row, Entrance, Kit, Motion, Script, Tape, CREAM, GOLD, MINT, SKY};
use super::patches::{Patch, Sign};
use super::Glass;
use crate::content::items::ItemKind;
use crate::content::tomes::TomeKind;
use crate::content::weapons::WeaponKind;
use crate::events::EventKind;
use crate::input::Acts;
use crate::messages::BannerMsg;
use crate::player::LocalPlayer;
use crate::run::{PlayerState, RunPhase};
use crate::save::MetaSave;
use crate::stats::StatKind;
use crate::voice::{Caption, Control, Who};
use crate::AppState;
use bevy::prelude::*;

/// How long one line of news stays up.
const NEWS_SECS: f32 = 2.6;
/// Letters a second, off the teleprinter.
const TYPE_RATE: f32 = 78.0;
/// How long what somebody said stays up when they have stopped, for whoever reads more slowly
/// than she talks; and how long if it had an instruction in it.
const LINGER: (f32, f32) = (0.9, 2.6);

/// How long a lesson has to have been up before he can have read it. If a page came up over it,
/// it comes back for the rest.
const TO_READ: f32 = 3.4;
/// What has waited this long is not news any more; a warning may wait a little longer.
const STALE: (f32, f32) = (7.0, 11.0);
/// And what is to be done while everybody looks up is worth saying while they do.
const NOW: f32 = 0.7;

/// One line of it.
struct News {
    line: String,
    waited: f32,
    /// How much longer it stays up.
    left: f32,
}

/// News still to be read out. The first is the one that is up.
#[derive(Resource, Default)]
pub struct BannerQueue(Vec<News>);

impl BannerQueue {
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Something has happened. (In capitals, whatever it was called where it came from.)
    fn hear(&mut self, line: &str) {
        let line = line.to_uppercase();
        if self.0.iter().any(|n| n.line == line) {
            return;
        }
        let news = News { waited: 0.0, left: NEWS_SECS, line };
        if !presses(&news.line) {
            self.0.push(news);
            return;
        }
        // a warning goes in front of whatever can wait, and what is up now has been read by the
        // time it has been up this long
        if self.0.first().is_some_and(|n| !grim(&n.line) && n.left < NEWS_SECS - 0.9) {
            self.0.remove(0);
        }
        let up = self.0.first().is_some_and(|n| n.left < NEWS_SECS) as usize;
        let at = self.0.iter().skip(up).position(|n| !presses(&n.line)).map_or(self.0.len(), |i| i + up);
        self.0.insert(at, news);
    }

    /// He went down, or he got up again: what was said of him before that is over.
    fn upend(&mut self, down: bool) {
        let over = if down { "BACK ON YOUR FEET" } else { "THE STATIC HAS YOU" };
        self.0.retain(|n| !n.line.starts_with(over));
    }

    /// Time passes, for the one that is up if it can be seen, and for all who wait.
    fn turn(&mut self, dt: f32, seen: bool) {
        for (i, n) in self.0.iter_mut().enumerate() {
            if i == 0 && seen {
                n.left -= dt;
            } else {
                n.waited += dt;
            }
        }
        self.0.retain(|n| n.left > 0.0 && n.waited < match () {
            _ if grim(&n.line) => STALE.1,
            _ if of_the_sky(&n.line).is_some_and(|(_, now)| now) => NOW,
            _ => STALE.0,
        });
    }
}

#[derive(Component)]
pub struct RadioRoot;

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Channel {
    News,
    Control,
}

impl Channel {
    /// The face and the size its words are set in.
    fn set_in(self) -> (Script, f32) {
        match self {
            Channel::News => (Script::Display, 20.0),
            Channel::Control => (Script::Text, 16.0),
        }
    }
}

/// What it means in buttons is set in the display face, this big.
const HINT: f32 = 16.0;
/// The speaker's tape sticks out over the top of the strip by the one, and the words begin the
/// other further down for it.
const TAPE: (f32, f32) = (9.0, 7.0);

/// A strip and how far through its line the printer is.
#[derive(Component)]
pub struct Strip {
    channel: Channel,
    line: String,
    /// What it means in buttons, if that is under it.
    hint: Option<&'static str>,
    printed: f32,
    shown: usize,
    open: bool,
}

impl Strip {
    pub fn is_open(&self) -> bool {
        self.open
    }
}

/// What the radio has to remember from one frame to the next.
#[derive(Default)]
pub struct Memory {
    /// Whoever spoke last, and how much longer their words stay up now that they have stopped.
    last: Option<Caption>,
    linger: f32,
    /// How often somebody had been cut off, the last time anybody looked.
    cut: u32,
    /// A lesson, and how long he still needs to read it.
    owed: Option<(Caption, f32)>,
    /// Where the strips are.
    room: Option<Room>,
    /// Was he lying down?
    down: bool,
    /// Is there a page to stand aside for?
    page: bool,
}

#[derive(Component)]
pub struct Printed(Channel);
#[derive(Component)]
pub struct ToCome(Channel);
#[derive(Component)]
pub struct StripPatch(Channel);
/// Whose voice it is, on the tape.
#[derive(Component)]
pub struct Speaker;
/// What they mean in buttons: words, and the keys themselves (`caps`).
#[derive(Component)]
pub struct Hint;
/// One bar of the dancing signal.
#[derive(Component)]
pub struct Dance(Channel, f32);

fn spawn(commands: &mut Commands, kit: &Kit) {
    let root = Node { position_type: PositionType::Absolute, width: Val::Px(SPAN), justify_content: JustifyContent::Center, ..default() };
    commands.spawn((RadioRoot, root, GlobalZIndex(60), Pickable::IGNORE)).with_children(|c| {
        c.spawn(Node { align_items: AlignItems::Center, ..column(5.0) }).with_children(|c| {
            for channel in [Channel::News, Channel::Control] {
                let control = channel == Channel::Control;
                c.spawn((
                    Strip { channel, line: String::new(), hint: None, printed: 0.0, shown: 0, open: false },
                    kit.slate(Node {
                        padding: UiRect { left: Val::Px(12.0), right: Val::Px(20.0), top: Val::Px(6.0), bottom: Val::Px(10.0) },
                        max_width: Val::Px(WIDE[0]),
                        display: Display::None,
                        ..row(10.0)
                    }),
                    Motion::from(Vec2::new(0.0, -26.0), 0.0),
                ))
                .with_children(|c| {
                    c.spawn((StripPatch(channel), kit.patch(Patch::Sign(Sign::Radio), 34.0)));
                    c.spawn(Node { height: Val::Px(20.0), align_items: AlignItems::Center, column_gap: Val::Px(3.0), flex_shrink: 0.0, ..default() }).with_children(|c| {
                        for i in 0..4 {
                            c.spawn((
                                Dance(channel, i as f32),
                                Node { width: Val::Px(4.0), height: Val::Px(20.0), border_radius: BorderRadius::MAX, ..default() },
                                BackgroundColor(if control { SKY } else { MINT }),
                                UiTransform::default(),
                            ));
                        }
                    });
                    let (script, size) = channel.set_in();
                    let font = if script == Script::Text { &kit.text } else { &kit.display };
                    // (the tape hangs over the top edge: the words begin below it)
                    let below = UiRect::top(Val::Px(if control { TAPE.1 } else { 0.0 }));
                    c.spawn(Node { flex_shrink: 1.0, padding: below, ..column(2.0) }).with_children(|c| {
                        c.spawn((Printed(channel), Text::default(), kit.font(font, size), TextColor(CREAM), Node { flex_shrink: 1.0, ..default() }))
                            .with_child((ToCome(channel), TextSpan::default(), kit.font(font, size), TextColor(Color::NONE)));
                        if control {
                            c.spawn((Hint, Node { display: Display::None, ..default() }));
                        }
                    });
                    if control {
                        // who is speaking, stuck over the corner
                        c.spawn((
                            Node { position_type: PositionType::Absolute, left: Val::Px(52.0), top: Val::Px(-TAPE.0), padding: UiRect { left: Val::Px(8.0), right: Val::Px(8.0), top: Val::Px(2.4), bottom: Val::Px(3.3) }, ..default() },
                            kit.strip(Tape::Sky),
                            Motion::tilted(-0.02),
                        ))
                        .with_children(|c| {
                            c.spawn((Speaker, kit.punched(Tape::Sky, Who::Dot.label(), 13.0)));
                        });
                    }
                });
            }
        });
    });
}

/// What the sky is doing: whose line it is, and whether it is the one that has to be said at once
/// (`events::Row::then`).
fn of_the_sky(line: &str) -> Option<(EventKind, bool)> {
    crate::events::ROWS.iter().find_map(|r| {
        let now = r.then.is_some_and(|(_, then)| then == line);
        (now || r.says == line).then_some((r.kind, now))
    })
}

/// It goes in front of whatever can wait: what is dangerous, and what the sky does, which changes what he
/// does with his feet.
fn presses(line: &str) -> bool {
    grim(line) || of_the_sky(line).is_some()
}

/// Is this bad news? Those lines, and nothing friendly, are printed in the danger colour.
fn grim(line: &str) -> bool {
    const BAD: [&str; 14] = ["STATIC", "RISES", "APPROACHES", "MIMIC!", "ELITE:", "TAGGED", "IS DOWN", "CLAIMED", "SUMMONED", "SUN ", "FARSIDE", "NIGHTFALL", "HANGING ON", "ENDED"];
    BAD.iter().any(|b| line.contains(b)) && !line.starts_with("STATIC CASCADE")
}

/// The patch beside a line: a picture of what it is about. The first that fits wins, so the
/// particular come before the general (every other line mentions gold somewhere).
fn about(line: &str) -> Patch {
    let of = |w: &str| line.contains(w);
    if let Some((kind, _)) = of_the_sky(line) {
        return Patch::Sign(Sign::Sky(kind));
    }
    // named after a thing he has: the thing itself
    if of("EVOLVED") {
        if let Some(kind) = (0..=u8::MAX).map_while(WeaponKind::from_code).find(|k| line.ends_with(&k.def().name.to_uppercase())) {
            return Patch::Weapon(kind);
        }
    }
    if let Some(kind) = ItemKind::ALL.into_iter().find(|k| line.contains(&k.def().name.to_uppercase())) {
        return Patch::Item(kind);
    }
    match () {
        _ if of("NIGHTFALL") => Patch::Tome(TomeKind::Nightfall),
        _ if of("FARSIDE") => Patch::Tome(TomeKind::Horizon),
        _ if of("SUN ") => Patch::Item(ItemKind::DevouredSunShard),
        _ if of("CHANCE") => Patch::Stat(StatKind::MaxHp),
        _ => Patch::Sign(match () {
            _ if of("STATIC CASCADE") || of("DUO:") || of("EVOLVED") => Sign::Evolution,
            _ if of("STATIC") => Sign::Static,
            _ if of("COMET") => Sign::Comet,
            _ if of("MIMIC") => Sign::Chest,
            _ if of("RISES") || of("APPROACHES") || of("SUMMONED") => Sign::Boss,
            _ if of("ELITE:") || of("TAGGED") => Sign::Elite,
            _ if of("THE DOOR") => Sign::Portal,
            _ if of("CACHE") => Sign::Cache,
            _ if of("LOOT") => Sign::Chest,
            _ if of("SHRINE") => Sign::Shrine,
            _ if of("GREED") => Sign::Greed,
            _ if of("PLANET GIVES") => Sign::Moai,
            _ if of("MICROWAVE") => Sign::Microwave,
            _ if of("CAGE") => Sign::Cage,
            _ if of("STAGE") => Sign::Flag,
            _ if of("REVIVED") || of("DOWN") || of("FEET") => Sign::Sos,
            _ if of("GOLD") => Sign::Gold,
            _ => Sign::Radio,
        }),
    }
}

/// The patch beside what somebody says.
fn face_of(who: Who) -> Patch {
    Patch::Sign(match who {
        Who::Dot | Who::Kitchen => Sign::Radio,
        Who::Static => Sign::Static,
        Who::Judge => Sign::Boss,
        Who::Rover => Sign::Elite,
        Who::Shady => Sign::Vendor,
    })
}

// ------------------------------------------------------------------ where there is room

/// How wide a strip may be cut: as wide as it likes, and narrower where there is less room.
const WIDE: [f32; 4] = [700.0, 540.0, 420.0, 330.0];
/// Between a strip and whatever is next to it, and between two strips.
const GAP: f32 = 5.0;
/// What a strip is besides its words, across and down.
const ROUND: Vec2 = Vec2::new(111.0, 16.0);
/// The node the strips are centred in.
const SPAN: f32 = 800.0;

/// The line across the glass that the strips hang from, or stand on: so far from the edge.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Edge {
    Top(f32),
    Bottom(f32),
}

/// A place for the strips: the middle of it, and how wide they may be.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Room {
    edge: Edge,
    mid: f32,
    wide: f32,
}

/// How big a strip comes out with this on it, if it may be this wide.
fn size_of(kit: &Kit, acts: &Acts, channel: Channel, line: &str, hint: Option<&str>, wide: f32) -> Vec2 {
    let (script, size) = channel.set_in();
    let room = wide - ROUND.x;
    let mut words = Vec2::ZERO;
    if !line.is_empty() {
        let n = kit.lines(script, line, size, room);
        words = Vec2::new(if n > 1 { room } else { kit.measure(script, line, size) }, n as f32 * size * 1.2);
    }
    if let Some(hint) = hint {
        let hint = caps::room(kit, acts, hint, HINT, room);
        words = Vec2::new(words.x.max(hint.x), words.y + 2.0 + hint.y);
    }
    if channel == Channel::Control {
        words.y += TAPE.1;
    }
    Vec2::new(words.x, words.y.max(34.0)) + ROUND
}

/// Whether strips of this size, tape and all, stand on nothing there, nothing on them, and the
/// whole of them on the glass.
fn free(glass: Vec2, taken: &[Rect], edge: Edge, mid: f32, size: Vec2) -> bool {
    let top = match edge {
        Edge::Top(y) => y,
        Edge::Bottom(y) => glass.y - y - size.y,
    };
    let here = Rect::new(mid - 0.5 * size.x, top, mid + 0.5 * size.x, top + size.y);
    let whole = Rect::from_corners(Vec2::ZERO, glass);
    whole.contains(here.min) && whole.contains(here.max) && taken.iter().all(|r| r.intersect(here.inflate(GAP - 1.0)).is_empty())
}

/// The first of these lines with room on it: as near the middle of the glass as the strips will
/// go, and folded over one more line rather than put somewhere else altogether.
fn room_for(glass: Vec2, taken: &[Rect], edges: &[Edge], size: impl Fn(f32) -> Vec2) -> Option<Room> {
    let middle = 0.5 * glass.x;
    edges.iter().find_map(|edge| {
        WIDE.iter().find_map(|wide| {
            let size = size(*wide);
            let half = 0.5 * size.x + GAP;
            // in the middle, or hard up against something, or against the rim
            let mids = taken.iter().flat_map(|r| [r.min.x - half, r.max.x + half]).chain([middle, RIM - GAP + half, glass.x - RIM + GAP - half]);
            let mid = mids.filter(|m| free(glass, taken, *edge, *m, size)).min_by(|a, b| (a - middle).abs().total_cmp(&(b - middle).abs()))?;
            Some(Room { edge: *edge, mid, wide: *wide })
        })
    })
}

// ------------------------------------------------------------------ on the air

/// Read out the news, print what is said, and keep the strips where they are not in anybody's
/// way.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_banners(
    mut commands: Commands,
    time: Res<Time<Real>>,
    (kit, save, control, phase, state, shop, farewell, acts): (Res<Kit>, Res<MetaSave>, Res<Control>, Res<RunPhase>, Res<State<AppState>>, Res<crate::interact::ShopPanel>, Res<crate::farewell::Farewell>, Res<Acts>),
    mut queue: ResMut<BannerQueue>,
    mut reader: MessageReader<BannerMsg>,
    (glass, boss_bar, plate, me): (Glass, Query<&Visibility, With<BossBar>>, Query<&Motion, (With<BossPatch>, Without<Strip>)>, Query<&PlayerState, With<LocalPlayer>>),
    mut root: Query<&mut Node, (With<RadioRoot>, Without<Strip>, Without<Hint>, Without<Printed>)>,
    mut strips: Query<(&mut Strip, &mut Node, &mut Motion), (Without<Hint>, Without<Printed>)>,
    mut texts: Query<(&Printed, &mut Text, &mut TextColor, &mut Node), (Without<Speaker>, Without<Hint>)>,
    (mut speaker, mut hints): (Query<&mut Text, With<Speaker>>, Query<(Entity, &mut Node), With<Hint>>),
    mut spans: Query<(&ToCome, &mut TextSpan)>,
    mut patches: Query<(&StripPatch, &mut ImageNode)>,
    mut bars: Query<(&Dance, &mut UiTransform)>,
    mut memory: Local<Memory>,
) {
    if root.is_empty() {
        spawn(&mut commands, &kit);
        return;
    }
    let memory = &mut *memory;
    // (a hitch must not eat a line before anybody has read it)
    let dt = time.delta_secs().min(0.1);
    let playing = *state.get() == AppState::InRun;
    // (he stands where he is until there is a page to step aside for, or he hops twice; and one
    // that is laid out again, a card sold or banished, is not one that has gone)
    memory.page = playing && matches!(*phase, RunPhase::LevelUp | RunPhase::Modal | RunPhase::Paused) && (memory.page || glass.has_page());
    let page = memory.page;
    let boss = boss_bar.iter().any(|v| *v != Visibility::Hidden);
    let whole = glass.size();

    // ---- what there is to print
    reader.read().for_each(|m| queue.hear(&m.0));
    // yesterday's news, and yesterday's lesson: nobody is left to use either. (In a squad there is
    // somebody left to hear what happens, but whoever is down is told nothing about the keys.)
    let ended = !playing || *phase == RunPhase::Dead;
    let down = ended || me.single().is_ok_and(|ps| ps.dead);
    if ended {
        queue.clear();
    }
    if down != std::mem::replace(&mut memory.down, down) {
        queue.upend(down);
    }
    if down {
        memory.owed = None;
        memory.last = memory.last.filter(|c| c.hint.is_none());
    }
    // (whoever has been cut off has nothing left hanging)
    if std::mem::replace(&mut memory.cut, control.cut) != control.cut {
        memory.last = None;
    }
    // (her watch stands still in a pause, and she with it, in the middle of a word)
    let on_air = control.caption().filter(|c| !(playing && *phase == RunPhase::Paused) && !(down && c.hint.is_some()));
    let owed = memory.owed.filter(|(_, left)| *left > 0.0 && !page).map(|(c, _)| c);
    let mut said = on_air.or(owed);
    if said.is_some() {
        memory.last = said;
        memory.linger = if said.is_some_and(|c| c.hint.is_some()) { LINGER.1 } else { LINGER.0 };
    } else {
        memory.linger -= dt;
        said = memory.last.filter(|_| memory.linger > 0.0 && !page);
    }
    // Whoever is in the shop can read the bubble. And whoever wants no captions still wants to
    // know which button it was.
    let captions = save.accessibility.captions;
    let mut caption = said.filter(|c| !(c.who == Who::Shady && shop.open)).and_then(|c| if captions { Some(c) } else { c.hint.map(|_| Caption { text: "", ..c }) });
    let mut news = queue.0.first().map(|n| n.line.clone());
    let crowded = page || boss || whole.y < ROOM_FOR_BOTH;
    if crowded && news.is_some() && caption.is_some() {
        let has_it = |channel: Channel| strips.iter().any(|(s, ..)| s.channel == channel && s.open);
        let first = news.as_deref().is_some_and(presses) || has_it(Channel::News) || !has_it(Channel::Control);
        if first { caption = None } else { news = None }
    }

    // ---- and where
    // (the speaker's tape is over the edge of the strip, and has to go somewhere too)
    let over = if news.is_none() && caption.is_some() { TAPE.0 } else { 0.0 };
    let size = |wide: f32| {
        let news = news.as_ref().map(|n| size_of(&kit, &acts, Channel::News, n, None, wide));
        let caption = caption.map(|c| size_of(&kit, &acts, Channel::Control, c.text, c.hint, wide));
        match (news, caption) {
            (Some(a), Some(b)) => Vec2::new(a.x.max(b.x), a.y + GAP + b.y),
            (a, b) => a.or(b).unwrap_or_default() + Vec2::new(0.0, over),
        }
    };
    let edges: &[Edge] = match () {
        // (the results have the foot of the page if he has the sky)
        _ if !playing && farewell.room() == Some(JustifyContent::FlexEnd) => &[Edge::Top(34.0), Edge::Bottom(34.0)],
        _ if !playing => &[Edge::Bottom(34.0), Edge::Bottom(14.0), Edge::Top(20.0)],
        // where the level is, if it has stepped aside for the page, or over it; or beside the clock
        _ if page && (*phase == RunPhase::Paused || whole.y < ROOM_FOR_BOTH) => &[Edge::Bottom(14.0), Edge::Top(12.0)],
        _ if page => &[Edge::Bottom(70.0), Edge::Top(12.0)],
        // under the clock, or under the boss under the clock
        _ if boss => &[Edge::Top(126.0)],
        _ => &[Edge::Top(75.0)],
    };
    // (while a boss is being announced, his name is the news: `hud::update_boss_bar`)
    let announced = boss && plate.iter().any(|m| m.size > 1.02);
    let room = if (news.is_none() && caption.is_none()) || announced {
        None
    } else {
        let taken = glass.taken();
        // (what is up stays where it is. The next one starts from the best place there is.)
        let up = strips.iter().any(|(s, ..)| s.open);
        let still = memory.room.filter(|r| up && edges.contains(&r.edge) && free(whole, &taken, r.edge, r.mid, size(r.wide)));
        still.or_else(|| room_for(whole, &taken, edges, size)).or((playing && !page).then_some(Room { edge: edges[0], mid: 0.5 * whole.x, wide: WIDE[0] }))
    };
    if room.is_none() {
        (news, caption) = (None, None);
    }
    queue.turn(dt, news.is_some());
    if let Some(c) = said.filter(|_| caption.is_some()) {
        match &mut memory.owed {
            Some((o, left)) if *o == c => *left -= dt,
            owed => *owed = c.hint.is_some().then_some((c, TO_READ)),
        }
    }
    let moved = room.is_some() && room != memory.room;
    if let (Some(r), Ok(mut n)) = (room, root.single_mut()) {
        let (top, bottom) = match r.edge {
            Edge::Top(y) => (Val::Px(y + over), Val::Auto),
            Edge::Bottom(y) => (Val::Auto, Val::Px(y)),
        };
        let left = Val::Px((r.mid - 0.5 * SPAN).round());
        if (n.top, n.bottom, n.left) != (top, bottom, left) {
            (n.top, n.bottom, n.left) = (top, bottom, left);
        }
    }
    memory.room = room.or(memory.room);

    for (mut strip, mut node, mut motion) in &mut strips {
        let strip = strip.bypass_change_detection();
        let (line, hint) = match strip.channel {
            Channel::News => (news.as_deref(), None),
            Channel::Control => (caption.map(|c| c.text), caption.and_then(|c| c.hint)),
        };
        let (Some(line), Some(room)) = (line, room) else {
            if strip.open {
                strip.open = false;
                strip.line.clear();
                node.display = Display::None;
            }
            continue;
        };
        if node.max_width != Val::Px(room.wide) {
            node.max_width = Val::Px(room.wide);
        }
        let fresh = strip.line != line || strip.hint != hint || !strip.open;
        if !strip.open || moved {
            // in from the edge it belongs to
            motion.entrance = Entrance::From(Vec2::new(0.0, if matches!(room.edge, Edge::Top(_)) { -26.0 } else { 26.0 }));
            motion.replay();
        } else if fresh {
            motion.punch(0.25);
        }
        if fresh {
            (strip.line, strip.hint) = (line.to_string(), hint);
            (strip.printed, strip.shown) = (0.0, usize::MAX);
            if !strip.open {
                strip.open = true;
                node.display = Display::Flex;
            }
            if let Some(c) = caption.filter(|_| strip.channel == Channel::Control) {
                for mut t in &mut speaker {
                    super::kit::say(&mut t, c.who.label());
                }
                for (e, mut n) in &mut hints {
                    n.display = if hint.is_some() { Display::Flex } else { Display::None };
                    anew(&mut commands, e, |p| {
                        caps::spoken(p, hint.unwrap_or(""), HINT, Node::default(), |w| (Text::new(w), kit.font(&kit.display, HINT), TextColor(GOLD)));
                    });
                }
            }
            for (p, mut img) in &mut patches {
                if p.0 == strip.channel {
                    *img = kit.patch_image(match (strip.channel, caption) {
                        (Channel::Control, Some(c)) => face_of(c.who),
                        _ => about(line),
                    });
                    if strip.channel == Channel::News && matches!(about(line), Patch::Sign(Sign::Boss | Sign::Elite)) {
                        img.color = legible(save.accessibility.palette.danger(), 3.0);
                    }
                }
            }
        }
        // three letters at a time: it looks like a printer and costs a third of the layouts
        strip.printed += dt * TYPE_RATE;
        let all = strip.line.chars().count();
        let upto = ((strip.printed / 3.0) as usize * 3).min(all);
        if upto != strip.shown {
            strip.shown = upto;
            let at = strip.line.char_indices().nth(upto).map_or(strip.line.len(), |(i, _)| i);
            let (now, later) = strip.line.split_at(at);
            for (p, mut t, mut c, mut n) in &mut texts {
                if p.0 == strip.channel {
                    super::kit::say(&mut t, now);
                    let there = if strip.line.is_empty() { Display::None } else { Display::Flex };
                    if n.display != there {
                        n.display = there;
                    }
                    let ink = match strip.channel {
                        Channel::Control if caption.is_some_and(|c| c.who == Who::Static) => legible(save.accessibility.palette.danger().mix(&CREAM, 0.38), 5.0),
                        Channel::Control => CREAM,
                        Channel::News if grim(&strip.line) => legible(save.accessibility.palette.danger().mix(&CREAM, 0.38), 5.0),
                        Channel::News => GOLD,
                    };
                    super::kit::set(&mut c, TextColor(ink));
                }
            }
            for (p, mut s) in &mut spans {
                if p.0 == strip.channel && s.0 != later {
                    s.0 = later.to_string();
                }
            }
        }
        // the signal dances while there is something on it
        let talking = upto < all;
        let t = time.elapsed_secs();
        for (d, mut tf) in &mut bars {
            if d.0 == strip.channel {
                let wave = 0.5 + 0.5 * (t * (13.0 + 2.3 * d.1) + d.1 * 1.9).sin();
                let h = if talking { 0.25 + 0.75 * wave } else { 0.22 + 0.10 * wave };
                let h = (h * 20.0).round() / 20.0;
                if tf.scale.y != h {
                    tf.scale = Vec2::new(1.0, h);
                }
            }
        }
    }
}

// ------------------------------------------------------------------ proof

/// The news says a thing once, what is dangerous first, and nothing that is over; and a strip is
/// never put on top of anything, whatever is on the glass and however large it is written.
pub fn self_check() -> Result<(), String> {
    let mut q = BannerQueue::default();
    for line in ["NOT ENOUGH GOLD", "Not enough gold", "DUO: PIGGYBACK", "NOT ENOUGH GOLD", "P2 IS DOWN! STAND IN THEIR RING TO REVIVE"] {
        q.hear(line);
    }
    let order = |q: &BannerQueue| q.0.iter().map(|n| n.line.chars().take(3).collect::<String>()).collect::<Vec<_>>().join(" ");
    if order(&q) != "P2  NOT DUO" {
        return Err(format!("the news comes in the order {:?}", order(&q)));
    }
    // one that is up is read before a warning takes its place, and one warning waits for another
    let mut q = BannerQueue::default();
    q.hear("STAGE 2: MARS");
    q.turn(0.2, true);
    q.hear("THE STATIC IS GATHERING");
    if order(&q) != "STA THE" {
        return Err("a line is torn down before anybody can have read it".into());
    }
    q.turn(1.0, true);
    q.hear("P3 IS DOWN");
    if order(&q) != "THE P3 " {
        return Err(format!("a warning waits behind {:?}", order(&q)));
    }
    q.turn(STALE.1 + 0.1, false);
    if !q.0.is_empty() {
        return Err("news that nobody could be shown is still news".into());
    }
    q.hear("BACK ON YOUR FEET! P2 HAULED YOU UP");
    q.upend(true);
    q.hear("THE STATIC HAS YOU");
    q.upend(false);
    if !q.0.is_empty() {
        return Err(format!("{:?} is said of him when it is over", order(&q)));
    }
    // a page of one hundred and ten things, at every size the writing can be
    let mut seed = 7u32;
    let mut roll = |n: f32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1u32 << 24) as f32 * n
    };
    let (mut found, mut tries) = (0, 0);
    for scale in [0.75, 1.0, 1.25, 1.5] {
        let glass = Vec2::new(1280.0, 720.0) / scale;
        for _ in 0..200 {
            let things = 1 + roll(9.0) as usize;
            let taken: Vec<Rect> = (0..things).map(|_| Rect::from_center_size(Vec2::new(roll(glass.x), roll(glass.y)), Vec2::new(40.0 + roll(360.0), 20.0 + roll(200.0)))).collect();
            let area = 60_000.0 + roll(20_000.0);
            let size = |wide: f32| Vec2::new(wide, area / wide * 0.6);
            tries += 1;
            if let Some(r) = room_for(glass, &taken, &[Edge::Bottom(70.0), Edge::Bottom(14.0), Edge::Top(12.0)], size) {
                found += 1;
                let top = match r.edge {
                    Edge::Top(y) => y,
                    Edge::Bottom(y) => glass.y - y - size(r.wide).y,
                };
                let here = Rect::from_center_size(Vec2::new(r.mid, top + 0.5 * size(r.wide).y), size(r.wide));
                if let Some(on) = taken.iter().find(|t| !t.intersect(here).is_empty()) {
                    return Err(format!("a strip at {here:?} is on top of {on:?}"));
                }
            }
        }
    }
    if found < tries / 4 {
        return Err(format!("room for a strip in {found} of {tries} pages"));
    }
    Ok(())
}
