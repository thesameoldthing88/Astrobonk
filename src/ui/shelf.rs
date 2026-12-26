//! THE TOMES, on a shelf: two planks, a strap across each because nothing in here stays where
//! it is put, twenty-three spines and somebody to hold the end up.
//!
//! Click a book to take it down: the sheet beside the shelf says what it does now, what the
//! next rank adds and what that costs. What is coming along on the next run is pulled out of
//! the row with a ribbon in it, and hangs under the sheet as patches; click one there to leave
//! it at home. Under every spine is what its next rank costs, the way a shop does it. A button that
//! cannot do what it says is grey, and says why when it is pressed: there is always somebody for
//! whom this is the first shelf he has ever seen.
//!
//! Without a mouse (`finger.rs`) whatever he points at is down already, so that he can read along
//! the shelf, and ENTER takes him to the till with it.
//!
//! Everything on the page that depends on the save is redrawn when the save says so, and only
//! what changed ([`refresh_tome_library`]).

use super::finger::{Finger, LedFrom, SETTLE};
use super::front::{chalk, heading, page};
use super::kit::{column, commas, hex, row, Kit, Motion, Nest, Script, Sticker, Tactile, Tape, Tip, CREAM, FADED, GOLD, INK, LEAF, PINK, SHEET_PAD};
use super::menus::MenuRoot;
use super::patches::{Patch, Sign};
use super::peel::Peel;
use super::scraps::Scraps;
use super::FitToScreen;
use crate::config::TOME_MAX_RANK;
use crate::content::tomes::TomeKind;
use crate::input::{Act, Acts};
use crate::messages::{Sfx, SfxMsg};
use crate::save::MetaSave;
use crate::AppState;
use bevy::prelude::*;
use bevy::text::LineHeight;
use std::f32::consts::FRAC_PI_2;

/// The one he has taken down, and what the page had to say to what he pressed last.
#[derive(Resource)]
pub struct InHand(TomeKind, Option<String>);

impl Default for InHand {
    fn default() -> Self {
        Self(TomeKind::Damage, None)
    }
}

#[derive(Component, Clone, Copy, PartialEq)]
pub enum TomeBtn {
    /// Off the shelf, to read about it.
    Take(TomeKind),
    Buy(TomeKind),
    Equip(TomeKind),
    /// A loadout slot: clicking a filled one empties it.
    Slot(usize),
    Back,
}

/// How a book stands on the shelf.
#[derive(Clone, Copy, PartialEq)]
struct Look {
    rank: u32,
    along: bool,
    held: bool,
    /// There is the silver for its next rank.
    within: bool,
}

#[derive(Component)]
pub struct Spine {
    tome: TomeKind,
    look: Option<Look>,
}
/// What goes on the sheet.
#[derive(Component)]
pub struct Sheet;
/// What goes along.
#[derive(Component)]
pub struct Satchel;
#[derive(Component)]
pub struct Purse;

/// Books to a plank; how high one is, more or less; and the front of a plank.
const ROW: usize = 12;
const TALL: f32 = 206.0;
const PLANK: f32 = 27.0;
/// Across the backs of one plank's worth of books. They were not bought as a set.
const WIDE: [f32; ROW] = [63.0, 67.0, 60.0, 68.0, 64.0, 61.0, 67.0, 62.0, 69.0, 60.0, 65.0, 62.0];
const SHELF: f32 = 768.0;
const SHEET: f32 = 404.0;

/// Cloth: cover, and what the lettering on it is.
const CLOTH: [(u32, u32); 7] = [
    (0x2F9E87, 0xFFF4DC),
    (0x3E86D6, 0xFFF4DC),
    (0xE3A32A, 0x1B1B3A),
    (0x7A5BE0, 0xFFF4DC),
    (0xD46A97, 0xFFF4DC),
    (0x46467F, 0xFFC83D),
    (0xEBDCB6, 0x1B1B3A),
];

fn cloth(i: usize) -> (Color, Color) {
    // (coprime steps, and one more every plank, so that no two alike stand together)
    let (cover, words) = CLOTH[(i * 3 + i / ROW * 2) % CLOTH.len()];
    (hex(cover), hex(words))
}

/// What it is called on the back of the book.
fn back(t: TomeKind) -> String {
    let n = t.def().name;
    n.trim_start_matches("Tome of ").trim_start_matches("the ").trim_end_matches(" Tome").to_uppercase()
}

fn nth(i: usize) -> f32 {
    ((i as f32 * 2.399).sin() * 0.5 + 0.5).fract()
}

pub fn spawn_tome_library(mut commands: Commands, save: Res<MetaSave>, kit: Res<Kit>, scraps: Res<Scraps>, mut hand: ResMut<InHand>) {
    // the first thing on the sheet: what he takes along, or what he could take next
    let first = save.tome_loadout.first().copied();
    *hand = InHand(first.or_else(|| TomeKind::ALL.into_iter().find(|t| save.silver >= t.cost(save.tome_level(*t)))).unwrap_or(TomeKind::Damage), None);
    commands.spawn((MenuRoot, Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, padding: UiRect::all(Val::Px(8.0)), ..page() })).with_children(|p| {
        p.spawn((FitToScreen::Menu, super::Taken, Visibility::Hidden, Node { flex_shrink: 0.0, ..column(12.0) })).with_children(|p| {
            p.spawn(Node { width: Val::Percent(100.0), align_items: AlignItems::Center, ..row(18.0) }).with_children(|p| {
                heading(p, &kit, Tape::Violet, "TOMES");
                p.spawn((chalk(&kit, "light reading. strapped down, because of the everything.", 20.0), Motion::from(Vec2::new(-40.0, 0.0), 0.06)));
                p.spawn(Node { flex_grow: 1.0, ..default() });
                p.spawn(Node { align_items: AlignItems::Center, ..row(8.0) }).with_children(|p| {
                    p.spawn(kit.patch(Patch::Sign(Sign::Silver), 42.0));
                    p.spawn((Purse, Sticker::new(commas(save.silver as i64), 30.0, CREAM), super::kit::Rolling::new(save.silver as f64, commas), Motion::default()));
                });
            });
            p.spawn(Node { align_items: AlignItems::Stretch, ..row(16.0) }).with_children(|p| {
                p.spawn((kit.slate(Node { padding: UiRect { left: Val::Px(20.0), right: Val::Px(22.0), top: Val::Px(20.0), bottom: Val::Px(24.0) }, ..column(20.0) }), Motion::from(Vec2::new(0.0, 60.0), 0.0))).with_children(|p| {
                    for n in 0..2 {
                        plank(p, &kit, &scraps, n);
                    }
                });
                p.spawn(Node { width: Val::Px(SHEET), justify_content: JustifyContent::SpaceBetween, ..column(12.0) }).with_children(|p| {
                    p.spawn((Sheet, kit.paper(Node { flex_grow: 1.0, padding: UiRect { top: Val::Px(32.0), ..SHEET_PAD }, align_items: AlignItems::Stretch, margin: UiRect::top(Val::Px(14.0)), ..column(8.0) }), Motion::from(Vec2::new(60.0, 0.0), 0.05).leaning(0.008)));
                    p.spawn((Satchel, kit.slate(Node { padding: UiRect { left: Val::Px(18.0), right: Val::Px(20.0), top: Val::Px(26.0), bottom: Val::Px(18.0) }, margin: UiRect::top(Val::Px(10.0)), ..column(4.0) }), Motion::from(Vec2::new(60.0, 0.0), 0.10)));
                });
            });
            p.spawn(Node { width: Val::Percent(100.0), ..row(0.0) }).with_children(|p| {
                kit.button(p, Tape::Ink, Some(Act::Back), "BACK", 19.0).insert(TomeBtn::Back);
            });
        });
    });
}

fn plank(p: &mut Nest, kit: &Kit, scraps: &Scraps, n: usize) {
    p.spawn(Node { width: Val::Px(SHELF), height: Val::Px(TALL + 26.0 + PLANK), align_items: AlignItems::FlexEnd, ..row(0.0) }).with_children(|p| {
        // the plank, with its own lip to stick prices on
        p.spawn((
            Node { position_type: PositionType::Absolute, left: Val::Px(-12.0), right: Val::Px(-12.0), bottom: Val::Px(0.0), height: Val::Px(PLANK), border: UiRect::all(Val::Px(3.0)), border_radius: BorderRadius::all(Val::Px(5.0)), ..default() },
            BackgroundColor(hex(0x565693)),
            BorderColor::all(INK),
        ))
        .with_children(|p| {
            p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(2.0), right: Val::Px(2.0), top: Val::Px(1.0), height: Val::Px(3.0), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(hex(0x8484C4))));
        });
        for (i, wide) in WIDE.iter().enumerate() {
            let k = n * ROW + i;
            let slot = Node { width: Val::Px(*wide), height: Val::Percent(100.0), flex_shrink: 0.0, ..default() };
            match TomeKind::ALL.get(k) {
                Some(t) => {
                    p.spawn((Spine { tome: *t, look: None }, TomeBtn::Take(*t), Button, Tactile, slot, Tip::default()));
                }
                // somebody has to hold the end up (and he does not need strapping down)
                None => {
                    p.spawn((slot, ZIndex(4))).with_children(|p| {
                        p.spawn((
                            Node { position_type: PositionType::Absolute, left: Val::Px(-12.0), bottom: Val::Px(PLANK - 9.0), width: Val::Px(88.0), height: Val::Px(88.0), ..default() },
                            kit.patch_image(Patch::Sign(Sign::Turtle)),
                            Motion::pop(0.5).leaning(-0.09),
                        ));
                    });
                }
            }
        }
        // the strap goes over everybody, and is screwed to the wall at both ends
        p.spawn((
            Node { position_type: PositionType::Absolute, left: Val::Px(-14.0), right: Val::Px(-14.0), bottom: Val::Px(PLANK + 17.0), height: Val::Px(13.0), border: UiRect::vertical(Val::Px(2.6)), ..default() },
            BackgroundColor(PINK),
            BorderColor::all(INK),
            ZIndex(3),
        ))
        .with_children(|p| {
            p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), bottom: Val::Px(0.0), height: Val::Px(2.4), ..default() }, BackgroundColor(hex(0xC95E8B))));
            for (l, r) in [(Val::Px(-5.0), Val::Auto), (Val::Auto, Val::Px(-5.0))] {
                p.spawn((Node { position_type: PositionType::Absolute, left: l, right: r, top: Val::Px(-15.0), width: Val::Px(34.0), height: Val::Px(34.0), ..default() }, kit.picture(&scraps.screw, Color::WHITE)));
            }
        });
    });
}

fn look(t: TomeKind, save: &MetaSave, hand: &InHand) -> Look {
    let rank = save.tome_level(t);
    Look { rank, along: save.tome_loadout.contains(&t), held: hand.0 == t, within: rank < TOME_MAX_RANK && save.silver >= t.cost(rank) }
}

/// One book, as it stands.
fn spine(p: &mut Nest, kit: &Kit, scraps: &Scraps, t: TomeKind, l: Look, wide: f32) {
    let i = TomeKind::ALL.iter().position(|k| *k == t).unwrap_or(0);
    let (cover, words) = cloth(i);
    // what he has not bought is there, in the dark
    let dusk = |c: Color| if l.rank == 0 { c.mix(&hex(0x2C2C58), 0.36) } else { c };
    let tall = TALL - 16.0 * nth(i);
    let up = if l.held { 20.0 } else if l.along { 11.0 } else { 0.0 };
    if l.held {
        p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(-26.0), right: Val::Px(-26.0), bottom: Val::Px(PLANK - 14.0), height: Val::Px(tall + 74.0), ..default() }, kit.picture(&kit.glow, GOLD.with_alpha(0.5))));
    }
    p.spawn((
        Node { position_type: PositionType::Absolute, left: Val::Px(-1.0), bottom: Val::Px(PLANK - 4.0 + up), width: Val::Px(wide + 2.0), height: Val::Px(tall), align_items: AlignItems::Center, padding: UiRect::top(Val::Px(12.0)), ..column(0.0) },
        kit.picture(&scraps.spine, dusk(cover)),
        Motion::default().rising(6.0),
    ))
    .with_children(|p| {
        let mut patch = kit.patch_image(Patch::Tome(t));
        patch.color = if l.rank == 0 { Color::srgb(0.82, 0.82, 0.93) } else { Color::WHITE };
        let size = wide - 14.0;
        p.spawn((Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, ..default() }, patch)).with_children(|p| {
            if l.rank > 0 {
                p.spawn(Node { position_type: PositionType::Absolute, right: Val::Px(-5.0), bottom: Val::Px(-6.0), ..default() }).with_children(|p| {
                    p.spawn(Sticker::new(l.rank.to_string(), 19.0, GOLD));
                });
            }
        });
        // its name, down the back of it
        let name = back(t);
        let room = tall - size - 12.0 - 44.0;
        let long = kit.measure(Script::Label, &name, 17.0);
        let size = (17.0 * (room / long)).min(17.0);
        p.spawn(Node { width: Val::Percent(100.0), height: Val::Px(room), margin: UiRect::top(Val::Px(4.0)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }).with_children(|p| {
            p.spawn((
                Text::new(name),
                kit.font(&kit.label, size),
                // (the lettering is not in the dark: it is how he finds the one he is saving up for)
                TextColor(words),
                TextLayout::new_with_no_wrap(),
                UiTransform::from_rotation(Rot2::radians(FRAC_PI_2)),
            ));
        });
        if l.along {
            p.spawn((
                Node { position_type: PositionType::Absolute, right: Val::Px(9.0), top: Val::Px(-7.0), width: Val::Px(13.0), height: Val::Px(30.0), border: UiRect::all(Val::Px(2.4)), border_radius: BorderRadius::bottom(Val::Px(5.0)), ..default() },
                BackgroundColor(GOLD),
                BorderColor::all(INK),
            ));
        }
    });
    // what the next rank costs, on the lip of the shelf
    p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(-8.0), right: Val::Px(-8.0), bottom: Val::Px(4.0), justify_content: JustifyContent::Center, ..default() }).with_children(|p| {
        let done = l.rank >= TOME_MAX_RANK;
        let (paper, words) = if done { (GOLD, INK) } else if l.within { (CREAM, INK) } else { (hex(0x8D8DB6), hex(0x2B2B57)) };
        p.spawn((
            Node { height: Val::Px(20.0), padding: UiRect { left: Val::Px(3.0), right: Val::Px(6.0), ..default() }, border: UiRect::all(Val::Px(1.6)), border_radius: BorderRadius::all(Val::Px(3.0)), align_items: AlignItems::Center, ..row(2.0) },
            BackgroundColor(paper),
            BorderColor::all(INK),
            Motion::tilted((nth(i + 7) - 0.5) * 0.07),
        ))
        .with_children(|p| {
            if !done {
                p.spawn(kit.patch(Patch::Sign(Sign::Silver), 16.0));
            }
            p.spawn((kit.print(if done { "  MAX".into() } else { commas(t.cost(l.rank) as i64) }, 13.0, words), TextLayout::new_with_no_wrap()));
        });
    });
}

/// The one in his hand, in full; and where on the shelf that came from.
fn sheet(p: &mut Nest, kit: &Kit, hand: &InHand, save: &MetaSave, gap: Entity) {
    let t = hand.0;
    let (d, rank) = (t.def(), save.tome_level(t));
    p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(-8.0), top: Val::Px(-19.0), ..default() }).with_children(|p| {
        kit.tape(p, Tape::Violet, d.name.to_uppercase(), 22.0, -0.025);
    });
    p.spawn(Node { align_items: AlignItems::Center, ..row(16.0) }).with_children(|p| {
        p.spawn((kit.patch_image(Patch::Tome(t)), Node { width: Val::Px(134.0), height: Val::Px(134.0), flex_shrink: 0.0, ..default() }, Motion::pop(0.0)));
        p.spawn(Node { flex_shrink: 1.0, align_items: AlignItems::FlexStart, ..column(9.0) }).with_children(|p| {
            let wide = kit.snug(Script::Hand, d.desc, 24.0, 202.0);
            p.spawn((kit.scrawl(d.desc, 24.0), LineHeight::RelativeToFont(0.98), Node { max_width: Val::Px(wide), ..default() }));
            p.spawn(kit.print(if rank == 0 { "not yours yet".to_string() } else { format!("rank {rank} of {TOME_MAX_RANK}") }, 15.0, INK));
            p.spawn(row(4.0)).with_children(|p| {
                for i in 0..TOME_MAX_RANK {
                    p.spawn((
                        Node { width: Val::Px(15.0), height: Val::Px(15.0), border: UiRect::all(Val::Px(2.4)), border_radius: BorderRadius::MAX, ..default() },
                        BackgroundColor(if i < rank { GOLD } else { hex(0xE9DCBC) }),
                        BorderColor::all(INK),
                    ));
                }
            });
        });
    });
    // what it does now, and what one more would make of that
    let (now, more) = ((rank > 0).then(|| t.lines(rank)), (rank < TOME_MAX_RANK).then(|| t.lines(rank + 1)));
    p.spawn(Node { align_items: AlignItems::FlexStart, margin: UiRect::top(Val::Px(8.0)), ..row(12.0) }).with_children(|p| {
        let both = now.is_some() && more.is_some();
        for (what, lines, color) in [("on the next run", now, INK), (if rank == 0 { "the first rank" } else { "one rank more" }, more, LEAF)] {
            let Some(lines) = lines else { continue };
            // (figures are for the big face, sentences are not)
            let wide = if both { 170.0 } else { 340.0 };
            let size = lines.iter().map(|l| 25.0 * wide / kit.measure(Script::Display, l, 25.0)).fold(25.0, f32::min);
            p.spawn(Node { flex_grow: 1.0, flex_basis: Val::Px(0.0), align_items: AlignItems::FlexStart, ..column(1.0) }).with_children(|p| {
                p.spawn(kit.print(what, 14.0, FADED));
                for l in lines {
                    if size >= 16.0 {
                        p.spawn((Text::new(l), kit.font(&kit.display, size), TextColor(color), TextLayout::new_with_no_wrap()));
                    } else {
                        p.spawn((kit.print(l, 16.0, color), LineHeight::RelativeToFont(1.1)));
                    }
                }
            });
        }
    });
    p.spawn(Node { flex_grow: 1.0, ..default() });
    let words = match rank {
        0 => "not read this one. good cover, though.".to_string(),
        r if r >= TOME_MAX_RANK => "I know it by heart. he pretends he does.".to_string(),
        r => format!("page {}. I read it to him, he does the voices.", r * 31),
    };
    let node = Node { margin: UiRect { left: Val::Px(6.0), bottom: Val::Px(8.0), ..default() }, ..default() };
    if let Some(said) = &hand.1 {
        // (louder than the rest of the margin: it is an answer)
        p.spawn((kit.scrawl(said.clone(), 23.0), Motion::pop(0.0).leaning(-0.02), node));
    } else {
        p.spawn((kit.scrawl(words, 19.0), Motion::tilted(-0.02), node));
    }
    p.spawn(Node { align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, ..row(10.0) }).with_children(|p| {
        if rank >= TOME_MAX_RANK {
            kit.tape(p, Tape::Gold, "MAXED", 21.0, -0.02);
        } else {
            let cost = t.cost(rank);
            let tape = if save.silver >= cost { Tape::Gold } else { Tape::Dull };
            kit.button_with(p, tape, None, "BUY", 22.0, |p| {
                p.spawn((kit.patch_image(Patch::Sign(Sign::Silver)), Node { width: Val::Px(28.0), height: Val::Px(28.0), margin: UiRect::vertical(Val::Px(-5.0)), ..default() }));
                p.spawn(kit.punched(tape, commas(cost as i64), 22.0));
            })
            .insert((TomeBtn::Buy(t), LedFrom(gap)));
        }
        let along = save.tome_loadout.contains(&t);
        let (tape, words) = if along {
            (Tape::Cream, "LEAVE IT")
        } else if rank == 0 {
            (Tape::Dull, "BUY FIRST")
        } else if save.tome_loadout.len() as u32 >= save.tome_slots {
            (Tape::Dull, "HANDS FULL")
        } else {
            (Tape::Mint, "TAKE IT")
        };
        let mut b = kit.button(p, tape, None, words, 20.0);
        b.insert(TomeBtn::Equip(t));
        if rank >= TOME_MAX_RANK {
            b.insert(LedFrom(gap));
        }
    });
}

/// What comes with him.
fn satchel(p: &mut Nest, kit: &Kit, save: &MetaSave) {
    p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(12.0), top: Val::Px(-14.0), ..default() }).with_children(|p| {
        kit.tape(p, Tape::Mint, format!("COMING ALONG  {}/{}", save.tome_loadout.len(), save.tome_slots), 16.0, 0.015);
    });
    let n = save.tome_slots as usize;
    // (they never run out of the bag, however many pockets it has grown)
    let size = ((SHEET - 38.0) / n.max(1) as f32 - 8.0).min(70.0);
    p.spawn(Node { justify_content: JustifyContent::Center, ..row(8.0) }).with_children(|p| {
        for i in 0..n {
            let cell = Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, ..default() };
            let Some(t) = save.tome_loadout.get(i) else {
                let tip = Tip { head: "Room for a tome".into(), body: "Whatever is in here comes along on every run, and works from the first minute.".into(), aside: "it says here I should read more.".into() };
                p.spawn((TomeBtn::Slot(i), Button, cell.clone(), tip)).with_children(|p| {
                    let mut hoop = kit.patch_image(Patch::Sign(Sign::Hoop));
                    hoop.color = Color::WHITE.with_alpha(0.28);
                    p.spawn((cell, hoop));
                });
                continue;
            };
            let (d, rank) = (t.def(), save.tome_level(*t));
            p.spawn((TomeBtn::Slot(i), Button, Tactile, cell.clone(), Tip { head: format!("{}, rank {rank}", d.name), body: t.lines(rank).join("\n"), aside: "take it out, and it stays at home.".into() })).with_children(|p| {
                p.spawn((cell, Motion::pop(0.0).rising(4.0))).with_children(|p| {
                    p.spawn(kit.patch(Patch::Tome(*t), size));
                    p.spawn(Node { position_type: PositionType::Absolute, right: Val::Px(-2.0), bottom: Val::Px(-4.0), ..default() }).with_children(|p| {
                        p.spawn(Sticker::new(rank.to_string(), 19.0, GOLD));
                    });
                });
            });
        }
    });
}

#[allow(clippy::too_many_arguments)]
pub fn tome_library_input(
    time: Res<Time<Real>>,
    acts: Res<Acts>,
    btns: Query<(Entity, &Interaction, &TomeBtn), Changed<Interaction>>,
    (books, tills): (Query<&TomeBtn>, Query<(Entity, &LedFrom)>),
    settings_open: Res<crate::ui::settings::SettingsOpen>,
    mut save: ResMut<MetaSave>,
    mut hand: ResMut<InHand>,
    mut finger: ResMut<Finger>,
    // the book he pressed last, and when
    mut wanted: Local<Option<(Entity, f32)>>,
    mut next: ResMut<Peel>,
    mut sfx: MessageWriter<SfxMsg>,
) {
    if acts.just(Act::Back) && !settings_open.0 {
        next.set(AppState::MainMenu);
        sfx.write(SfxMsg(Sfx::Click));
        return;
    }
    if let Some(TomeBtn::Take(t)) = finger.on().and_then(|e| books.get(e).ok()) {
        if hand.0 != *t {
            *hand = InHand(*t, None);
            sfx.write(SfxMsg(Sfx::Deal));
        }
    }
    let now = time.elapsed_secs();
    if let Some((book, _)) = wanted.take_if(|w| now - w.1 > SETTLE) {
        if let Some((till, _)) = tills.iter().find(|(_, from)| from.0 == book) {
            finger.lead(book, till);
        }
    }
    for (e, i, btn) in &btns {
        if *i != Interaction::Pressed {
            continue;
        }
        let changed = match *btn {
            TomeBtn::Back => {
                next.set(AppState::MainMenu);
                sfx.write(SfxMsg(Sfx::Click));
                return;
            }
            TomeBtn::Take(t) => {
                *wanted = Some((e, now));
                if hand.0 != t {
                    *hand = InHand(t, None);
                    sfx.write(SfxMsg(Sfx::Deal));
                }
                false
            }
            TomeBtn::Buy(t) => {
                let short = t.cost(save.tome_level(t)).saturating_sub(save.silver);
                let bought = save.buy_tome(t);
                sfx.write(SfxMsg(if bought { Sfx::Coin } else { Sfx::Deny }));
                hand.1 = (short > 0).then(|| format!("{} more. bonks pay.", commas(short as i64)));
                bought
            }
            // an unowned tome would sit in a slot doing nothing
            TomeBtn::Equip(t) => {
                let mine = save.tome_level(t) > 0 || save.tome_loadout.contains(&t);
                let done = mine && save.toggle_tome(t);
                hand.1 = (!done).then(|| if mine { "both hands full. one has to stay at home.".into() } else { "it has to be mine first.".to_string() });
                if !done {
                    sfx.write(SfxMsg(Sfx::Deny));
                }
                done
            }
            TomeBtn::Slot(i) => match save.tome_loadout.get(i).copied() {
                Some(t) => save.toggle_tome(t),
                None => false,
            },
        };
        if changed {
            save.save();
            if !matches!(btn, TomeBtn::Buy(_)) {
                sfx.write(SfxMsg(Sfx::Click));
            }
        }
    }
}

/// Keep the page in step with the save, and with what he has in his hand.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn refresh_tome_library(
    mut commands: Commands,
    save: Res<MetaSave>,
    hand: Res<InHand>,
    kit: Res<Kit>,
    scraps: Res<Scraps>,
    mut spines: Query<(Entity, &mut Spine, &mut Tip, &Node)>,
    sheets: Query<(Entity, Has<Children>), With<Sheet>>,
    satchels: Query<(Entity, Has<Children>), With<Satchel>>,
    mut purse: Query<&mut super::kit::Rolling, With<Purse>>,
) {
    let fresh = sheets.iter().any(|(_, full)| !full);
    if !fresh && !save.is_changed() && !hand.is_changed() {
        return;
    }
    for (e, mut s, mut tip, node) in &mut spines {
        let (t, now) = (s.tome, look(s.tome, &save, &hand));
        if s.look == Some(now) {
            continue;
        }
        s.look = Some(now);
        let d = t.def();
        // (the one in his hand is on the sheet already, and a note under it hid its neighbours' prices)
        *tip = match now {
            Look { held: true, .. } => Tip::default(),
            Look { rank: 0, .. } => Tip { head: d.name.into(), body: t.lines(1).join("\n"), aside: d.desc.into() },
            Look { rank, .. } => Tip { head: format!("{}, rank {rank}", d.name), body: t.lines(rank).join("\n"), aside: d.desc.into() },
        };
        let wide = if let Val::Px(w) = node.width { w } else { 64.0 };
        // (one that is pulled out stands in front of its neighbours)
        commands.entity(e).despawn_related::<Children>().insert(ZIndex(if now.held { 2 } else { now.along as i32 })).with_children(|p| spine(p, &kit, &scraps, t, now, wide));
    }
    let gap = spines.iter().find(|(_, s, ..)| s.tome == hand.0).map_or(Entity::PLACEHOLDER, |s| s.0);
    for (e, _) in &sheets {
        commands.entity(e).despawn_related::<Children>().with_children(|p| sheet(p, &kit, &hand, &save, gap));
    }
    if fresh || save.is_changed() {
        for (e, _) in &satchels {
            commands.entity(e).despawn_related::<Children>().with_children(|p| satchel(p, &kit, &save));
        }
    }
    for mut r in &mut purse {
        if r.to != save.silver as f64 {
            r.to = save.silver as f64;
        }
    }
}
