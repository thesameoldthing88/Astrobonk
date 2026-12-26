//! HOW IT WENT. One half of the screen, and it leaves the other to the last picture of the run
//! (`crate::farewell` says which half): the word for it, a receipt that comes out of the till a
//! line at a time, and somebody on a small television who has been waiting.
//!
//! He is never told that a game is over. When he goes down the tape goes back and nothing has
//! happened yet; when he gets there the signal is clearer than it was. Either way the biggest
//! thing on the page is WAKE UP, and ENTER means it from the first frame. (SPACE too, once nobody
//! can be in the middle of a jump any more: `menus::results_input`, which is what the buttons do.)
//! And R goes again there and then, in the same suit, from the same world.
//!
//! What he has won is over the receipt: a suit has a line to itself and is read across the room,
//! every quest says what it opened, and until he owns a book the receipt says how far off the
//! first one is. Whoever read it as somebody's guest, and that somebody has gone, is told so, and
//! dealt the buttons of a man on his own ([`redeal`]).

use super::front::{chalk, page, prize};
use super::kit::{column, commas, hex, row, Feel, Kit, Motion, Nest, Rolling, Script, Sticker, Tape, CREAM, FADED, GOLD, INK, LEAF, MINT, SKY};
use super::menus::{About, CoopNote, MenuRoot, ResultsBtn};
use super::patches::{Patch, Sign};
use super::scraps::{Scraps, TILL};
use super::title::big_button;
use super::FitToScreen;
use crate::comet::Comet;
use crate::content::journey;
use crate::content::quests::Reward;
use crate::content::tomes::TomeKind;
use crate::director::ResultsData;
use crate::farewell::Farewell;
use crate::input::Act;
use crate::messages::Sfx;
use crate::mixer::{Cmd, Cue};
use crate::net::NetRole;
use crate::run::{RunResult, RunState};
use crate::save::MetaSave;
use crate::turtle::tube::{television, Cabinet};
use bevy::prelude::*;

/// What the game itself does not keep until the page is written: the longest tail he had on him
/// at once. (It remembers the ones that paid.)
#[derive(Resource, Default)]
pub struct Remembered {
    tail: u32,
}

pub(super) fn forget(mut r: ResMut<Remembered>) {
    *r = Remembered::default();
}

pub(super) fn remember(comet: Res<Comet>, mut r: ResMut<Remembered>) {
    if comet.active && comet.count > r.tail {
        r.tail = comet.count;
    }
}

/// Units of paper to a line, and seconds to print one.
const LINE: f32 = 20.0;
const PACE: f32 = 0.062;
/// How much of it is out before the first line is.
const HEAD: f32 = 62.0;

/// Paper on its way out of the till.
#[derive(Component)]
pub struct Paper {
    lines: usize,
    age: f32,
    out: f32,
    said: usize,
}

impl Paper {
    /// All of it, down to what it comes to.
    pub fn is_out(&self) -> bool {
        self.said >= self.lines + 2
    }
}

/// The word for it and the buttons, dealt to a guest or to somebody who can go where he likes.
#[derive(Component)]
pub struct Verdict {
    guest: bool,
}
/// What it all comes to, once it has.
#[derive(Component)]
pub struct Total(u64);
/// Waits for the paper to stop.
#[derive(Component)]
pub struct Afterwards;

/// One line of the left column.
struct Entry {
    what: String,
    worth: String,
    color: Color,
}

fn entry(what: impl Into<String>, worth: impl Into<String>) -> Entry {
    Entry { what: what.into(), worth: worth.into(), color: INK }
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_results(
    mut commands: Commands,
    data: Res<ResultsData>,
    farewell: Res<Farewell>,
    (run, save, own): (Res<RunState>, Res<MetaSave>, Res<Remembered>),
    (kit, scraps, cabinet): (Res<Kit>, Res<Scraps>, Res<Cabinet>),
    (role, note): (Res<NetRole>, Res<CoopNote>),
) {
    let room = farewell.room();
    let at = room.unwrap_or(JustifyContent::Center);
    let mut root = commands.spawn((MenuRoot, Node { flex_direction: FlexDirection::Column, justify_content: at, align_items: AlignItems::Center, ..page() }));
    if room.is_none() {
        // (no picture was taken: only the night, then)
        root.insert(BackgroundColor(hex(0x12122C)));
    }
    root.with_children(|p| {
        // half the glass, and not a unit more. (The three of them fill it from one side to the other, so the
        // air beside them is said here, or the finger's frame round the big button is cut at the edge.)
        let half = if room.is_some() { Val::Percent(50.0) } else { Val::Percent(100.0) };
        p.spawn(Node { width: Val::Percent(100.0), height: half, align_items: AlignItems::Center, justify_content: at, padding: UiRect { left: Val::Px(28.0), right: Val::Px(28.0), top: Val::Px(12.0), ..default() }, ..column(0.0) }).with_children(|p| {
            // (what is fitted is one thing: the three of them side by side)
            p.spawn((FitToScreen::Menu, super::Taken, Visibility::Hidden, Node { flex_shrink: 0.0, ..default() })).with_children(|p| {
                // (AGAIN grows when he is on it, and there is a line round it then)
                p.spawn(Node { align_items: AlignItems::FlexEnd, flex_shrink: 0.0, ..row(22.0) }).with_children(|p| {
                    let guest = *role == NetRole::Client;
                    p.spawn((Verdict { guest }, Node { width: Val::Px(WORD), flex_shrink: 0.0, align_items: AlignItems::FlexStart, padding: UiRect::bottom(Val::Px(16.0)), ..column(6.0) })).with_children(|p| verdict(p, &kit, &scraps, &data, &save, &run, &note, guest));
                    p.spawn(Node { flex_shrink: 0.0, ..column(8.0) }).with_children(|p| {
                        news(p, &kit, &data, &run, &save);
                        paper(p, &kit, &scraps, &data, &run, &save, own.tail);
                    });
                    p.spawn((Node { flex_shrink: 0.0, margin: UiRect::bottom(Val::Px(8.0)), ..default() }, Motion::from(Vec2::new(0.0, 260.0), 0.10))).with_children(|p| {
                        // (somebody won: he can see a good deal better tonight)
                        let clear = crate::turtle::signal(&save) + if data.victory { 0.16 } else { 0.0 };
                        television(p, &kit, &cabinet, 262.0, clear.min(0.96));
                    });
                });
            });
        });
    });
}

/// How wide the word for it is, and the button under it.
const WORD: f32 = 372.0;

/// Whoever was somebody's guest when the page went up, and is not any more, reads the rest of it on
/// his own account.
#[allow(clippy::too_many_arguments)]
pub(super) fn redeal(
    mut commands: Commands,
    (role, note): (Res<NetRole>, Res<CoopNote>),
    (data, run, save): (Option<Res<ResultsData>>, Res<RunState>, Res<MetaSave>),
    (kit, scraps): (Res<Kit>, Res<Scraps>),
    mut page: Query<(Entity, &mut Verdict)>,
) {
    let (guest, Some(data)) = (*role == NetRole::Client, data) else { return };
    for (e, mut v) in &mut page {
        if v.guest != guest {
            v.guest = guest;
            commands.entity(e).despawn_related::<Children>().with_children(|p| verdict(p, &kit, &scraps, &data, &save, &run, &note, guest));
        }
    }
}

/// The word for it, and what to do about it.
#[allow(clippy::too_many_arguments)]
fn verdict(p: &mut Nest, kit: &Kit, scraps: &Scraps, data: &ResultsData, save: &MetaSave, run: &RunState, note: &CoopNote, guest: bool) {
    let nth = save.counters.runs_started as usize;
    // (he was in somebody's run, and is not any more: why is the first thing he wants to know)
    let parted = if guest { "" } else { note.on(About::Parted) };
    if data.victory {
        p.spawn((Node { align_items: AlignItems::FlexStart, ..column(-14.0) }, Motion::slap(-0.03, 0.05))).with_children(|p| {
            p.spawn(Sticker::new("SIGNAL", 64.0, CREAM));
            p.spawn(Sticker::new("CLEARED", 64.0, MINT));
        });
    } else {
        // (the tape goes back: both of them come from the right)
        const SIGN: f32 = 62.0;
        let size = 56.0 * (WORD - SIGN - 16.0) / kit.measure(Script::Display, "REWOUND", 56.0);
        p.spawn(Node { align_items: AlignItems::Center, margin: UiRect::left(Val::Px(4.0)), ..row(8.0) }).with_children(|p| {
            p.spawn((Node { width: Val::Px(SIGN), height: Val::Px(SIGN * 0.65), flex_shrink: 0.0, ..default() }, kit.picture(&scraps.rewind, SKY), Motion::from(Vec2::new(420.0, 0.0), 0.02).throbbing(0.05, 0.9)));
            p.spawn((Node::default(), Motion::from(Vec2::new(300.0, 0.0), 0.05).leaning(-0.02))).with_children(|p| {
                p.spawn(Sticker::new("REWOUND", size, CREAM));
            });
        });
    }
    let line = if data.victory {
        ["you can nearly see his face.", "one world fewer in the way.", "he looked up. I am almost sure he looked up."][nth % 3]
    } else if !parted.is_empty() {
        "whatever I found is still mine. it says so here."
    } else if run.result == Some(RunResult::Abandoned) {
        ["home early. he will not mention it.", "called it a day. it was one.", "changed my mind. that is allowed."][nth % 3]
    } else {
        ["he blinked. that is all he noticed.", "nothing has happened yet. it is this morning again.", "same crater. same morning. better wrench.", "the tape goes back. I don't have to.", "he is on the strawberry. take your time."][nth % 5]
    };
    // (on paper. The picture behind it can be as pale as he is, and chalk was lost on it)
    // (on one line, whatever it is. The layout takes the margin of the paper off twice)
    let size = kit.fitting(Script::Hand, line, 20.0, WORD - 52.0);
    p.spawn((kit.paper(Node { padding: UiRect { left: Val::Px(14.0), right: Val::Px(17.0), top: Val::Px(6.0), bottom: Val::Px(10.0) }, margin: UiRect::left(Val::Px(8.0)), max_width: Val::Px(WORD - 8.0), align_items: AlignItems::FlexStart, ..column(0.0) }), Motion::pop(0.30).leaning(0.012))).with_children(|p| {
        if !parted.is_empty() {
            p.spawn(kit.print(parted, 15.0, INK));
        }
        p.spawn(kit.scrawl(line, size));
    });
    // (somebody who joined goes again when the host does, and is told so)
    big_button(p, kit, "WAKE UP", Patch::Head(data.suit), if guest { 34.0 } else { 42.0 }, Some(Act::Big)).insert((ResultsBtn::Wake, super::finger::First::default(), Motion::from(Vec2::new(-460.0, 0.0), 0.0)));
    p.spawn(Node { margin: UiRect::top(Val::Px(6.0)), align_items: AlignItems::Center, ..row(if guest { 12.0 } else { 6.0 }) }).with_children(|p| {
        // (one more run is one key away, and the biggest of the small ones)
        let small = if guest { 18.0 } else { 14.0 };
        if !guest {
            kit.button(p, Tape::Mint, Some(Act::Again), "AGAIN", 18.0).insert(ResultsBtn::Again);
            kit.button(p, Tape::Sky, None, "WHERE TO", small).insert(ResultsBtn::WhereTo);
            // (the only thing silver is for)
            kit.button(p, Tape::Violet, None, "TOMES", small).insert(ResultsBtn::Tomes);
        }
        kit.button(p, Tape::Ink, Some(Act::Back), "TITLE", small).insert(ResultsBtn::Title);
        if guest {
            p.spawn((kit.paper(Node { padding: UiRect { left: Val::Px(12.0), right: Val::Px(14.0), top: Val::Px(4.0), bottom: Val::Px(8.0) }, ..default() }), Motion::pop(0.45).leaning(-0.010)))
                .with_children(|p| {
                    p.spawn(kit.scrawl("you go when the host goes.", 18.0));
                });
        }
    });
}

/// What there is to come home with besides silver. A suit first: it has a line to itself, and is
/// read from across the room. Then what he took off whoever waited out there, for he will be wearing it
/// when he wakes up; and the quests, each with what it opened.
fn news(p: &mut Nest, kit: &Kit, data: &ResultsData, run: &RunState, save: &MetaSave) {
    if !data.new_suits.is_empty() {
        p.spawn(Node { width: Val::Px(TILL + 24.0), height: Val::Px(74.0), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceEvenly, ..row(10.0) }).with_children(|p| {
            // (one is the rule, and there is room for two)
            let n = data.new_suits.len();
            let (name, head): (f32, f32) = if n == 1 { (34.0, 122.0) } else { (22.0, 84.0) };
            for (i, suit) in data.new_suits.iter().enumerate() {
                let wait = 0.9 + 0.16 * i as f32;
                p.spawn((Node { height: Val::Percent(100.0), align_items: AlignItems::Center, flex_shrink: 0.0, ..row(0.0) }, Motion::from(Vec2::new(0.0, -460.0), wait).leaning(-0.018), super::clicks::Rustle::after(Sfx::Stamp, wait))).with_children(|p| {
                    p.spawn((Node { padding: UiRect { left: Val::Px(head * 0.72), right: Val::Px(20.0), top: Val::Px(6.0), bottom: Val::Px(9.0) }, margin: UiRect::left(Val::Px(head * 0.36)), align_items: AlignItems::Baseline, ..row(12.0) }, kit.strip(Tape::Gold))).with_children(|p| {
                        p.spawn((Text::new("NEW SUIT"), kit.font(&kit.label, (name * 0.5).max(13.0)), TextColor(INK), TextLayout::new_with_no_wrap()));
                        p.spawn((Text::new(suit.def().name), kit.font(&kit.display, name), TextColor(INK), TextLayout::new_with_no_wrap(), TextShadow { offset: Vec2::new(0.0, 2.0), color: Color::srgb(1.0, 0.88, 0.55) }));
                    });
                    // (over the end of the tape, and over its edges: it is what the line is about)
                    p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px((74.0 - head) * 0.5), width: Val::Px(head), height: Val::Px(head), ..default() }, kit.patch_image(Patch::Head(*suit)), Motion::pop(wait + 0.22)));
                });
            }
        });
    }
    let best = data.daily.iter().filter(|d| d.2).map(|_| (Patch::Sign(Sign::Daily), "NEW DAILY BEST".to_string(), Tape::Pink));
    // (whatever is hanging over it already is not said twice)
    let quests = data.quests_completed.iter().map(|q| q.def()).filter(|d| !matches!(d.prize(), Reward::UnlockSuit(_)) || data.new_suits.is_empty());
    let quests = quests.map(|d| (prize(d.prize()), format!("{}: {}", d.name, d.prize().label()).to_uppercase(), Tape::Mint));
    let had = run.final_sheet.suit.map(|_| run.final_sheet.worn.parts);
    let brought = had.map_or_else(Vec::new, |had| crate::parts::brought(had, crate::worn::Parts::earned(&save.counters)));
    let brought = brought.into_iter().map(|(part, s)| (Patch::Part(part, s), crate::parts::news(part, s), Tape::Gold));
    let all: Vec<_> = brought.chain(best).chain(quests).collect();
    if all.is_empty() {
        return;
    }
    /// More than this and the rest are only counted.
    const ROOM: usize = 4;
    let room = if data.new_suits.is_empty() { ROOM } else { ROOM / 2 };
    let shown = if all.len() > room { room - 1 } else { all.len() };
    // stuck along the top of the receipt
    p.spawn(Node { width: Val::Px(TILL + 24.0), padding: UiRect::axes(Val::Px(6.0), Val::Px(0.0)), flex_wrap: FlexWrap::Wrap, align_items: AlignItems::Center, row_gap: Val::Px(2.0), ..row(16.0) }).with_children(|p| {
        for (i, (patch, words, tape)) in all.iter().take(shown).enumerate() {
            let wait = 1.1 + 0.12 * i as f32;
            p.spawn((Node { align_items: AlignItems::Center, flex_shrink: 0.0, ..row(4.0) }, Motion::from(Vec2::new(0.0, -420.0), wait), super::clicks::Rustle::after(Sfx::Stamp, wait))).with_children(|p| {
                p.spawn(kit.patch(*patch, 38.0));
                kit.tape(p, *tape, words.clone(), 14.0, if i % 2 == 0 { -0.012 } else { 0.014 });
            });
        }
        if all.len() > shown {
            p.spawn((chalk(kit, format!("and {} more off the list", all.len() - shown), 18.0), Motion::pop(1.5)));
        }
    });
}

/// How far it is to the first book, while he has none: what all this silver is for.
fn first_book(save: &MetaSave) -> Option<String> {
    let cost = TomeKind::ALL.iter().map(|t| t.cost(0)).min()?;
    let none = TomeKind::ALL.iter().all(|t| save.tome_level(*t) == 0);
    none.then(|| if save.silver < cost { format!("{} of {cost} toward a first book.  M.", save.silver) } else { "enough for a first book. finally.  M.".into() })
}

fn clock(secs: f32) -> String {
    format!("{}:{:02}", (secs / 60.0) as u32, (secs % 60.0) as u32)
}

fn paper(p: &mut Nest, kit: &Kit, scraps: &Scraps, data: &ResultsData, run: &RunState, save: &MetaSave, tail: u32) {
    let mut left = vec![
        entry("TIME", clock(data.time)),
        entry("BONKS", commas(data.kills as i64)),
        entry("BEST COMBO", if tail > 0 { format!("x{tail}") } else { "-".into() }),
        entry("LEVEL", data.level.to_string()),
        entry("GOLD", commas(data.gold as i64)),
    ];
    if let Some((name, best, _)) = &data.daily {
        left.push(entry(format!("DAILY {name}"), format!("{} silver", commas(data.silver_earned as i64))));
        left.push(entry(if data.assisted.is_some() { "ASSISTED BEST TODAY" } else { "BEST TODAY" }, format!("{} silver", commas(*best as i64))));
    }
    // what the squad did to each other and to everybody else (§11)
    left.extend(data.squad.iter().take(5).map(|l| Entry { what: l.clone(), worth: String::new(), color: LEAF }));
    let lines = left.len().max(data.silver_lines.len());
    // `silver_earned` is the run's own, which is also the daily score; what the quests paid is
    // on the receipt too, and a receipt adds up
    let paid = data.silver_earned + data.silver_lines.iter().filter(|(what, _)| what == "Quest rewards").filter_map(|(_, n)| n.trim_start_matches('+').parse::<u64>().ok()).sum::<u64>();
    let (tall, foot) = (HEAD + lines as f32 * LINE, 62.0);
    let (set_out, got_to) = (journey::stop(run.from).world, run.planet());
    p.spawn(Node { width: Val::Px(TILL + 24.0), align_items: AlignItems::Center, flex_shrink: 0.0, ..column(0.0) }).with_children(|p| {
        // the paper, and the window it is seen through: it comes up from behind the till
        p.spawn(Node { width: Val::Px(TILL + 8.0), height: Val::Px(tall + foot), overflow: Overflow::clip(), ..default() }).with_children(|p| {
            p.spawn((
                Paper { lines, age: -0.12, out: 0.0, said: 0 },
                Node { position_type: PositionType::Absolute, left: Val::Px(4.0), top: Val::Px(0.0), width: Val::Px(TILL), height: Val::Px(tall + foot + 20.0), padding: UiRect { left: Val::Px(26.0), right: Val::Px(30.0), top: Val::Px(20.0), ..default() }, ..column(0.0) },
                scraps.receipt(),
                UiTransform::from_translation(Val2::px(0.0, tall + foot)),
            ))
            .with_children(|p| {
                p.spawn(Node { width: Val::Percent(100.0), height: Val::Px(HEAD - 20.0), align_items: AlignItems::FlexStart, ..row(8.0) }).with_children(|p| {
                    p.spawn((kit.patch_image(Patch::Head(data.suit)), Node { width: Val::Px(50.0), height: Val::Px(50.0), margin: UiRect { left: Val::Px(-9.0), right: Val::Px(-5.0), top: Val::Px(-9.0), ..default() }, flex_shrink: 0.0, ..default() }));
                    p.spawn(column(0.0)).with_children(|p| {
                        p.spawn((Text::new("MISSION EXPENSES"), kit.font(&kit.display, 17.0), TextColor(INK)));
                        let way = if got_to == set_out { set_out.def().name.to_string() } else { format!("{} to {}", set_out.def().name, got_to.def().name) };
                        let where_to = format!("{way}, in the {} suit", data.suit.def().name);
                        p.spawn((kit.print(where_to, 13.0, FADED), TextLayout::new_with_no_wrap()));
                    });
                    p.spawn(Node { flex_grow: 1.0, ..default() });
                    if let Some(now) = &data.assisted {
                        // §13: an assisted run still earns its Silver, but says so, and ranks apart
                        p.spawn((Node::default(), super::kit::Tip { head: "Assisted".into(), body: now.clone(), aside: "help is help.".into() })).with_children(|p| {
                            kit.tape(p, Tape::Violet, "ASSISTED", 13.0, 0.03);
                        });
                    }
                    p.spawn((kit.print(format!("No. {:04}", save.counters.runs_started), 14.0, FADED), TextLayout::new_with_no_wrap()));
                });
                p.spawn(Node { width: Val::Percent(100.0), align_items: AlignItems::FlexStart, ..row(22.0) }).with_children(|p| {
                    let wide = (TILL - 56.0 - 22.0) * 0.5;
                    p.spawn(Node { width: Val::Px(wide - 26.0), ..column(0.0) }).with_children(|p| {
                        for (i, e) in left.iter().enumerate() {
                            let longest = i == 0 && save.counters.runs_started > 1 && data.time > 30.0 && data.time + 0.01 >= save.counters.furthest_secs;
                            line(p, kit, &e.what, &e.worth, e.color, longest.then_some("furthest yet!"));
                        }
                    });
                    p.spawn((Node { width: Val::Px(2.0), height: Val::Px(lines as f32 * LINE), ..default() }, BackgroundColor(INK.with_alpha(0.14))));
                    p.spawn(Node { width: Val::Px(wide + 2.0), ..column(0.0) }).with_children(|p| {
                        for (what, worth) in &data.silver_lines {
                            line(p, kit, &thousands(what), &thousands(worth), if worth.starts_with('x') { LEAF } else { INK }, None);
                        }
                    });
                });
                // what it comes to
                p.spawn((Node { width: Val::Percent(100.0), height: Val::Px(foot), align_items: AlignItems::Center, border: UiRect::top(Val::Px(2.0)), ..row(8.0) }, BorderColor::all(INK.with_alpha(0.5)))).with_children(|p| {
                    // (and not the same thing in the margin every time)
                    let aside = ["he will ask what it was spent on.  M.", "one strawberry. the rest is fuel.  M.", "to be filed under: necessary.  M.", "keep this. he likes the paper.  M."];
                    let aside = first_book(save).unwrap_or_else(|| aside[save.counters.runs_started as usize % aside.len()].into());
                    p.spawn((kit.scrawl(aside, 18.0), TextLayout::new_with_no_wrap()));
                    p.spawn(Node { flex_grow: 1.0, ..default() });
                    p.spawn((Text::new("SILVER"), kit.font(&kit.display, 20.0), TextColor(INK)));
                    p.spawn(kit.patch(Patch::Sign(Sign::Silver), 38.0));
                    p.spawn((Total(paid), Sticker::new("+0", 32.0, GOLD), Rolling::new(0.0, |n| format!("+{}", commas(n))), Motion::default()));
                });
                if data.victory {
                    p.spawn((
                        Afterwards,
                        // (between what it was and how much, where there is only paper: five
                        // figures of gold come as far as that)
                        Node { position_type: PositionType::Absolute, left: Val::Px(111.0), top: Val::Px(HEAD + 23.0), width: Val::Px(90.0), height: Val::Px(90.0), ..default() },
                        kit.picture(&kit.stamp, hex(0x1F8E74).with_alpha(0.80)),
                        Visibility::Hidden,
                        Motion::slap(-0.30, 0.0),
                    ));
                }
            });
        });
        // the till: a slot, a lamp that says it is working, and whose it is
        p.spawn(kit.slate(Node { width: Val::Px(TILL + 24.0), height: Val::Px(30.0), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, padding: UiRect { left: Val::Px(16.0), right: Val::Px(20.0), ..default() }, margin: UiRect::top(Val::Px(-6.0)), ..row(10.0) })).with_children(|p| {
            p.spawn((Node { width: Val::Px(9.0), height: Val::Px(9.0), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(MINT), Outline { width: Val::Px(2.0), offset: Val::Px(0.0), color: INK }, Motion::default().throbbing(0.22, 1.6)));
            p.spawn((Node { flex_grow: 1.0, height: Val::Px(6.0), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(hex(0x14142C))));
            p.spawn(kit.print("no refunds", 13.0, CREAM.with_alpha(0.7)));
        });
    });
}

/// "Bonks 1204" the way it is written on the other side of the paper.
fn thousands(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    let mut digits = String::new();
    for c in s.chars().chain(['\0']) {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        match digits.parse::<i64>() {
            Ok(n) if digits.len() > 3 => out += &commas(n),
            _ => out += &digits,
        }
        digits.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

fn line(p: &mut Nest, kit: &Kit, what: &str, worth: &str, color: Color, aside: Option<&str>) {
    p.spawn(Node { width: Val::Percent(100.0), height: Val::Px(LINE), align_items: AlignItems::Center, ..row(6.0) }).with_children(|p| {
        // (some of the reasons are long, and the receipt is as wide as it is)
        let size = if what.chars().count() > 27 { 11.5 } else { 14.0 };
        p.spawn((kit.print(what, size, color.mix(&FADED, 0.35)), TextLayout::new_with_no_wrap()));
        if let Some(a) = aside {
            p.spawn((kit.scrawl(a, 17.0), TextLayout::new_with_no_wrap(), Motion::tilted(-0.05)));
        }
        p.spawn(Node { flex_grow: 1.0, ..default() });
        p.spawn((kit.print(worth, 15.0, color), TextLayout::new_with_no_wrap()));
    });
}

/// Out it comes, a line at a time, with the noise that makes.
pub(super) fn print(
    time: Res<Time<Real>>,
    feel: Res<Feel>,
    desk: Res<crate::audio::Desk>,
    mut papers: Query<(&mut Paper, &Node, &mut UiTransform)>,
    mut totals: Query<(&Total, &mut Rolling)>,
    mut after: Query<(&mut Visibility, &mut Motion), With<Afterwards>>,
) {
    for (mut p, node, mut tf) in &mut papers {
        let Val::Px(tall) = node.height else { continue };
        let all = tall - 20.0;
        if p.out >= all {
            continue;
        }
        p.age += time.delta_secs().min(feel.step * 3.0);
        // the head comes out in one go, then line by line, then the reckoning
        let steps = p.lines + 2;
        let n = if feel.shake < 0.05 { steps } else { ((p.age / PACE).max(0.0) as usize).min(steps) };
        let want = match n {
            0 => 0.0,
            n if n >= steps => all,
            n => HEAD + (n - 1) as f32 * LINE,
        };
        let step = (want - p.out) * (1.0 - (-34.0 * time.delta_secs().min(0.05)).exp()) + 40.0 * time.delta_secs();
        p.out = if feel.shake < 0.05 { all } else { (p.out + step).min(want.max(p.out)) };
        if n > p.said {
            p.said = n;
            desk.say(Cmd::Play(Cue { db: -9.0, pitch: 1.0 + 0.5 * (n % 2) as f32, ..Cue::new(Sfx::Tally) }));
        }
        let y = Val2::px(0.0, all - p.out);
        if tf.translation != y {
            tf.translation = y;
        }
        if n >= steps && p.out >= all - 0.5 {
            p.out = all;
            tf.translation = Val2::px(0.0, 0.0);
            for (t, mut r) in &mut totals {
                r.to = t.0 as f64;
            }
            for (mut v, mut m) in &mut after {
                *v = Visibility::Inherited;
                m.replay();
                desk.say(Cmd::Play(Cue::new(Sfx::Stamp)));
            }
        }
    }
}
