//! THE TABLE: what the pause menu is. Everything he is carrying, laid out square on a mat the
//! way people photograph their kit; how he is doing, on paper beside it; which button is which;
//! and the way out, which asks first. Point at anything on the mat to read about it ([`Tip`]).
//!
//! Only the laying out is here. The keys and clicks are `panels::pause_panel`.

use super::caps::Does;
use super::facts;
use super::kit::{column, commas, row, Kit, Motion, Nest, Sticker, Tape, Tip, CREAM, FADED, GOLD, INK, LEAF, SHEET_PAD};
use super::panels::{AbandonBtn, AskBtn, LeaveSessionBtn, PauseSettingsBtn, ResumeBtn, Sure};
use super::patches::{Patch, Sign};
use super::tray;
use super::visor::Visor;
use crate::config::{ELITE_PITY_SECS, ELITE_ROLL_SECS, MAX_WEAPON_LEVEL, WEAPON_SLOTS};
use crate::content::items::ItemKind;
use crate::content::palettes::Palette;
use crate::content::Rarity;
use crate::input::Act;
use crate::net::NetRole;
use crate::run::{scaling, ItemStack, PlayerState, RefreshPrice, RunState, WeaponInstance};
use crate::save::MetaSave;
use bevy::prelude::*;

const WEAPON: f32 = 86.0;
const TOME: f32 = 52.0;
const ITEM: f32 = 50.0;
/// The mat's inside width; the sheet beside it is `SHEET`.
const MAT: f32 = 700.0;
const SHEET: f32 = 412.0;

/// What an evolution is, wherever they are counted.
pub fn evolutions() -> Tip {
    Tip { head: "Evolutions".into(), body: format!("A weapon at level {MAX_WEAPON_LEVEL} with the right thing in the bag becomes something else. This many times a run."), aside: "it's still the same wrench inside.".into() }
}

/// Lay it all out. `standing` is how many of the squad are on their feet: the horde is as big as
/// that. `gone`: he has not asked for this, the pad he was playing with has gone.
#[allow(clippy::too_many_arguments)]
pub fn spread(p: &mut Nest, kit: &Kit, ps: &PlayerState, run: &RunState, save: &MetaSave, role: NetRole, standing: usize, gone: bool) {
    let palette = save.accessibility.palette;
    p.spawn(Node { align_items: AlignItems::Stretch, flex_shrink: 0.0, ..row(12.0) }).with_children(|p| {
        p.spawn((kit.slate(Node { width: Val::Px(MAT + 44.0), padding: UiRect { left: Val::Px(22.0), right: Val::Px(22.0), top: Val::Px(14.0), bottom: Val::Px(20.0) }, ..column(10.0) }), Motion::from(Vec2::new(0.0, 60.0), 0.0))).with_children(|p| {
            header(p, kit, ps, run, role, gone);
            p.spawn(Node { align_items: AlignItems::FlexStart, justify_content: JustifyContent::SpaceBetween, ..row(10.0) }).with_children(|p| {
                p.spawn(Node { align_items: AlignItems::FlexStart, ..row(8.0) }).with_children(|p| {
                    for i in 0..WEAPON_SLOTS.max(ps.weapons.len()) {
                        weapon(p, kit, ps, ps.weapons.get(i), 0.06 + 0.03 * i as f32);
                    }
                });
                let tomes = ps.tomes(save);
                if !tomes.is_empty() {
                    p.spawn(Node { flex_wrap: FlexWrap::Wrap, justify_content: JustifyContent::FlexEnd, row_gap: Val::Px(8.0), max_width: Val::Px(TOME * 4.0 + 30.0), ..row(8.0) }).with_children(|p| {
                        for (i, (t, rank)) in tomes.into_iter().enumerate() {
                            let d = t.def();
                            let body: Vec<String> = d.effects.iter().filter(|e| e.at(rank) != 0.0).map(|e| e.stat.label(e.at(rank))).collect();
                            thing(p, kit, Patch::Tome(t), TOME, None, Some((rank.to_string(), GOLD)), 0.16 + 0.025 * i as f32, Tip { head: format!("{}, rank {rank}", d.name), body: body.join("\n"), aside: d.desc.into() });
                        }
                    });
                }
            });
            // a seam between what he uses and what he picked up
            p.spawn((Node { height: Val::Px(2.0), width: Val::Percent(100.0), flex_shrink: 0.0, ..default() }, BackgroundColor(CREAM.with_alpha(0.14))));
            p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(9.0), min_height: Val::Px(ITEM + 6.0), ..row(8.0) }).with_children(|p| {
                if ps.items.is_empty() {
                    p.spawn((Text::new("pockets: empty. there are chests. somebody has to open them."), kit.font(&kit.hand, 20.0), TextColor(CREAM.with_alpha(0.75))));
                }
                for (i, stack) in ps.items.iter().enumerate() {
                    item(p, kit, ps, stack, palette, 0.12 + 0.012 * i as f32);
                }
            });
        });
        p.spawn((kit.paper(Node { width: Val::Px(SHEET), padding: SHEET_PAD, ..column(6.0) }), Motion::from(Vec2::new(60.0, 0.0), 0.05))).with_children(|p| sheet(p, kit, ps, run, palette, standing));
    });
    controls(p, kit);
    ways_out(p, kit, role, palette, ps.dead, run.stage == crate::content::journey::CAMP);
}

/// Who, how far along, and what is left in his pocket for a bad hand.
fn header(p: &mut Nest, kit: &Kit, ps: &PlayerState, run: &RunState, role: NetRole, gone: bool) {
    p.spawn(Node { width: Val::Percent(100.0), ..row(12.0) }).with_children(|p| {
        p.spawn(Node { margin: UiRect::axes(Val::Px(-10.0), Val::Px(-14.0)), ..default() }).with_children(|p| {
            p.spawn(Visor::new(ps.character, 104.0));
        });
        p.spawn(Node { align_items: AlignItems::FlexStart, ..column(2.0) }).with_children(|p| {
            // a squad's world never waits on one player's menu (D6)
            p.spawn(Node { align_items: AlignItems::Center, ..row(10.0) }).with_children(|p| {
                kit.tape(p, Tape::Gold, if role.is_networked() { "MENU" } else { "PAUSED" }, 26.0, 0.0).insert(Motion::slap(-0.02, 0.04));
                if gone {
                    kit.tape(p, Tape::Pink, "THE PAD IS GONE", 17.0, 0.0).insert(Motion::slap(0.025, 0.22));
                }
            });
            if gone {
                // (in two lines: what is left in his pocket stands on the other side)
                let words = if role.is_networked() { "plug it in, or take the keys.\nI walk for you till then." } else { "plug it in, or take the keys.\nnobody moves till then." };
                p.spawn((Text::new(words), kit.font(&kit.hand, 18.0), TextColor(CREAM.with_alpha(0.9)), TextLayout::new_with_no_wrap()));
            } else {
                p.spawn(kit.print(format!("{}, level {}", ps.character.def().name, ps.level), 14.0, CREAM.with_alpha(0.85)));
            }
        });
        p.spawn(Node { flex_grow: 1.0, ..default() });
        let refresh = match ps.refresh_price() {
            RefreshPrice::Free if ps.level_reroll => "free".into(),
            RefreshPrice::Free => format!("{} free", ps.refreshes),
            RefreshPrice::Gold(c) => format!("{} gold", commas(c as i64)),
        };
        let tip = |head: &str, body: &str, aside: &str| Tip { head: head.into(), body: body.into(), aside: aside.into() };
        let tally = [
            (Sign::Evolution, format!("{} of {}", ps.evolutions_used(), ps.evo_cap()), evolutions()),
            (Sign::Refresh, refresh, tip("Refresh", "Deal a level-up again. The first ones are free, after that each one costs more gold.", "sometimes the second lot is worse. I don't make the rules.")),
            (Sign::Banish, ps.banishes.to_string(), tip("Banish", "Throw a card out of the run for good.", "they know.")),
        ];
        for (sign, words, tip) in tally {
            p.spawn((Node { align_items: AlignItems::Center, ..row(4.0) }, tip)).with_children(|p| {
                p.spawn(kit.patch(Patch::Sign(sign), 34.0));
                p.spawn(Sticker::new(words, 18.0, CREAM));
            });
        }
        if run.assisted {
            // §13 assists sit on top of the numbers beside this; say which are in force
            let now = run.assist.summary();
            let body = if now.is_empty() { "earlier in this run".to_string() } else { now };
            p.spawn(Tip { head: "Assisted".into(), body, aside: "help is help.".into() }).with_children(|p| {
                kit.tape(p, Tape::Violet, "ASSISTED", 13.0, 0.03);
            });
        }
    });
}

/// Anything small on the mat: a patch, a ring of its grade, a number, and something to read.
#[allow(clippy::too_many_arguments)]
fn thing(p: &mut Nest, kit: &Kit, patch: Patch, size: f32, ring: Option<Color>, number: Option<(String, Color)>, delay: f32, tip: Tip) {
    p.spawn((super::kit::Tactile, Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, ..default() }, tip)).with_children(|p| {
        p.spawn((Node { width: Val::Px(size), height: Val::Px(size), ..default() }, Motion::pop(delay).rising(4.0))).with_children(|p| {
            if let Some(c) = ring {
                p.spawn((
                    Node { position_type: PositionType::Absolute, left: Val::Px(-3.0), top: Val::Px(-3.0), width: Val::Px(size + 6.0), height: Val::Px(size + 6.0), border: UiRect::all(Val::Px(4.0)), border_radius: BorderRadius::MAX, ..default() },
                    BorderColor::all(c),
                ));
            }
            p.spawn(kit.patch(patch, size));
            if let Some((n, c)) = number {
                p.spawn(Node { position_type: PositionType::Absolute, right: Val::Px(-2.0), bottom: Val::Px(-4.0), ..default() }).with_children(|p| {
                    p.spawn(Sticker::new(n, 18.0, c));
                });
            }
        });
    });
}

fn weapon(p: &mut Nest, kit: &Kit, ps: &PlayerState, w: Option<&WeaponInstance>, delay: f32) {
    let cell = Node { width: Val::Px(WEAPON + 8.0), align_items: AlignItems::Center, flex_shrink: 0.0, ..column(3.0) };
    let Some(w) = w else {
        p.spawn(cell).with_children(|p| {
            let (n, mut img) = kit.patch(Patch::Sign(Sign::Hoop), WEAPON);
            img.color = Color::WHITE.with_alpha(0.22);
            p.spawn((n, img));
            p.spawn((Text::new("spare hook"), kit.font(&kit.hand, 16.0), TextColor(CREAM.with_alpha(0.5))));
        });
        return;
    };
    let d = w.kind.def();
    let numbers: Vec<String> = facts::weapon_facts(ps, w.kind, w.level).iter().map(|c| format!("{} {}", c.what, c.to)).collect();
    let next = match (d.evolves_to, d.evo_item) {
        (Some(evo), Some(item)) if ps.evolutions_used() < ps.evo_cap() => {
            let have = if ps.has_item(item) { "in the bag" } else { "not found yet" };
            format!("\nAt level {MAX_WEAPON_LEVEL}, with {} ({have}): {}", item.def().name, evo.def().name)
        }
        _ => String::new(),
    };
    p.spawn(cell).with_children(|p| {
        thing(p, kit, Patch::Weapon(w.kind), WEAPON, None, None, delay, Tip { head: d.name.into(), body: format!("{}{next}", numbers.join("   ")), aside: d.desc.into() });
        tray::pips(p, w.level, w.kind, 8.0);
        p.spawn((kit.print(d.name, 13.0, CREAM), TextLayout::new_with_justify(Justify::Center)));
    });
}

fn item(p: &mut Nest, kit: &Kit, ps: &PlayerState, s: &ItemStack, palette: Palette, delay: f32) {
    let (d, best, n) = (s.kind.def(), s.best(), s.count());
    // (one tome makes a visor better: `PlayerState::recompute_stats`)
    let read = if s.kind == ItemKind::VampireVisor { 1.0 + ps.stats.visor_boost } else { 1.0 };
    let mut body: Vec<String> = d.boosts.iter().map(|(k, v)| k.label(v * s.power() * read)).collect();
    body.extend(s.kind.effect(s.power()));
    if s.kind == ItemKind::DeadMansTether && ps.tether_used {
        body.push("Used up. It is a rope now.".into());
    }
    let ring = (best != Rarity::Common).then(|| best.color(palette));
    let number = (n > 1).then(|| (n.to_string(), CREAM));
    thing(p, kit, Patch::Item(s.kind), ITEM, ring, number, delay, Tip { head: d.name.into(), body: body.join("\n"), aside: d.desc.into() });
}

/// How long it is from one elite to the next, on the average: there is a throw every so often, and
/// one for certain when it has been too long.
fn between_elites(chance: f32) -> f32 {
    let throws = ELITE_PITY_SECS / ELITE_ROLL_SECS;
    if chance > 0.0 { ELITE_ROLL_SECS * (1.0 - (1.0 - chance).powf(throws)) / chance } else { ELITE_PITY_SECS }
}

/// How he is doing, and how the other side is.
fn sheet(p: &mut Nest, kit: &Kit, ps: &PlayerState, run: &RunState, palette: Palette, standing: usize) {
    p.spawn(Node { margin: UiRect { top: Val::Px(-26.0), left: Val::Px(-6.0), ..default() }, ..default() }).with_children(|p| {
        kit.tape(p, Tape::Mint, "HOW I AM", 18.0, -0.03);
    });
    let danger = palette.danger().mix(&INK, 0.28);
    let lines = facts::readout(&ps.stats);
    // one column to read, two when there is a lot of him; spread over however much paper there is
    let two = lines.len() > 9;
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, flex_grow: 1.0, align_content: AlignContent::SpaceEvenly, column_gap: Val::Px(14.0), row_gap: Val::Px(2.0), ..row(0.0) }).with_children(|p| {
        for (patch, what, value, moved) in lines {
            p.spawn(Node { width: if two { Val::Px((SHEET - 43.0 - 14.0) * 0.5) } else { Val::Percent(100.0) }, ..row(5.0) }).with_children(|p| {
                p.spawn(kit.patch(patch, 24.0));
                p.spawn((kit.print(what, 14.0, INK), TextLayout::new_with_no_wrap()));
                p.spawn(Node { flex_grow: 1.0, ..default() });
                p.spawn((Text::new(value), kit.font(&kit.display, 16.0), TextColor(moved.map_or(FADED, |good| if good { LEAF } else { danger })), TextLayout::new_with_no_wrap()));
            });
        }
    });
    // The §3 model made visible: what the horde is scaled to right now.
    let sc = scaling::Scaling::for_run(run, standing);
    p.spawn(Node { margin: UiRect::left(Val::Px(-6.0)), ..default() }).with_children(|p| {
        kit.tape(p, Tape::Ink, "HOW THEY ARE", 14.0, 0.02);
    });
    p.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::SpaceBetween, ..row(4.0) }).with_children(|p| {
        for (what, value) in [("threat", format!("{:.1}", scaling::difficulty_points(run))), ("health", format!("{:.2}x", sc.hp)), ("damage", format!("{:.2}x", sc.dmg)), ("between elites", format!("{:.0} s", between_elites(sc.elite_chance)))] {
            p.spawn(Node { align_items: AlignItems::Center, ..column(0.0) }).with_children(|p| {
                p.spawn((Text::new(value), kit.font(&kit.display, 18.0), TextColor(danger), TextLayout::new_with_no_wrap()));
                p.spawn(kit.print(what, 13.0, FADED));
            });
        }
    });
    let note = if ps.hp < ps.stats.max_hp * 0.35 {
        "currently: ow."
    } else if ps.evolutions_used() > 0 {
        "it grew. I'm so proud."
    } else {
        ["still here.", "getting the hang of falling.", "he'll be wanting his dinner.", "one small bonk at a time.", "suit smells fine. suit smells MOSTLY fine."][ps.level as usize % 5]
    };
    p.spawn((kit.scrawl(note, 18.0), Motion::tilted(-0.02), Node { margin: UiRect::left(Val::Px(4.0)), ..default() }));
}

/// The §13 control map, §4 techs included: the pause menu is where a player looks for "how do
/// I..." mid-run.
fn controls(p: &mut Nest, kit: &Kit) {
    p.spawn((
        kit.paper(Node { flex_shrink: 0.0, padding: UiRect { left: Val::Px(18.0), right: Val::Px(22.0), top: Val::Px(9.0), bottom: Val::Px(13.0) }, ..row(8.0) }),
        Motion::from(Vec2::new(0.0, 90.0), 0.08),
    ))
    .with_children(|p| {
        for (does, what) in [(Does::Walk, "move"), (Act::Jump.into(), "jump"), (Act::Slide.into(), "slide (held in the air: SLAM)"), (Act::Use.into(), "use"), (Act::Blink.into(), "blink"), (Act::Light.into(), "light")] {
            kit.keys(p, does, 14.0);
            p.spawn((kit.print(what, 14.0, INK), Node { margin: UiRect::right(Val::Px(8.0)), ..default() }, TextLayout::new_with_no_wrap()));
        }
        p.spawn((kit.scrawl("slide onto a rail: it carries you", 16.0), Motion::tilted(-0.012), TextLayout::new_with_no_wrap()));
    });
}

/// A strip that ends something, and the one over it that means it (`panels::ask`).
#[allow(clippy::too_many_arguments)]
fn last(p: &mut Nest, kit: &Kit, tape: Tape, words: &str, sure: &str, yes: &str, danger: Color, means_it: impl Bundle) {
    p.spawn(Node::default()).with_children(|p| {
        kit.button(p, tape, None, words, 20.0).insert(AskBtn);
        p.spawn((
            Sure(0.0),
            Node { display: Display::None, position_type: PositionType::Absolute, left: Val::Percent(50.0), width: Val::Px(0.0), bottom: Val::Percent(100.0), margin: UiRect::bottom(Val::Px(8.0)), align_items: AlignItems::Center, ..column(3.0) },
            Motion::pop(0.0),
        ))
        .with_children(|p| {
            p.spawn((kit.paper(Node { flex_shrink: 0.0, padding: UiRect { left: Val::Px(14.0), right: Val::Px(17.0), top: Val::Px(5.0), bottom: Val::Px(9.0) }, ..default() }), Motion::tilted(-0.012))).with_children(|p| {
                p.spawn((kit.scrawl(sure, 20.0), TextLayout::new_with_no_wrap()));
            });
            kit.button(p, Tape::Of(danger), None, yes, 22.0).insert(means_it);
        });
    });
}

/// What goes on out there while he is in here, where there is a squad: nothing waits for him. He can
/// have been lying down when he opened this, and be hauled up while he reads it.
#[derive(Component)]
pub struct Meanwhile;

fn goes_on(down: bool, camp: bool) -> &'static str {
    if camp {
        "the others are still out there. nobody goes through the door without you"
    } else if down { "the squad plays on without you, for now" } else { "the squad plays on: your astronaut fights on autopilot while this menu is open" }
}

pub fn meanwhile(run: Res<RunState>, me: Query<&PlayerState, With<crate::player::LocalPlayer>>, mut note: Query<&mut Sticker, With<Meanwhile>>) {
    let (Ok(me), Ok(mut note)) = (me.single(), note.single_mut()) else { return };
    let now = goes_on(me.dead, run.stage == crate::content::journey::CAMP);
    if note.text != now {
        note.text = now.into();
    }
}

fn ways_out(p: &mut Nest, kit: &Kit, role: NetRole, palette: Palette, down: bool, camp: bool) {
    let danger = palette.danger();
    p.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::Center, flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(8.0), ..row(14.0) }).with_children(|p| {
        kit.button(p, Tape::Mint, Some(Act::Back), "BACK TO IT", 24.0).insert((ResumeBtn, super::finger::First::default()));
        kit.button(p, Tape::Sky, None, "SETTINGS", 20.0).insert(PauseSettingsBtn);
        // A joiner's run is the HOST'S run: it cannot abandon it (nothing on a client ends a
        // run), only leave it, and the host plays on.
        if camp {
            // (nothing has begun that could be ended: there is only the way back up)
            if role == NetRole::Solo {
                kit.button(p, Tape::Ink, None, "TITLE", 20.0).insert(crate::camp::page::UpBtn);
            }
        } else if role != NetRole::Client {
            // It ends the run for everyone; the session itself stays open, and the squad
            // follows us into the next.
            let (words, sure) = if role.is_networked() { ("ABANDON RUN (WHOLE SQUAD)", "sure? it ends for every one of us.") } else { ("ABANDON RUN", "sure? it ends here. what I found, I keep.") };
            last(p, kit, Tape::Cream, words, sure, "YES, END IT", danger, AbandonBtn);
        }
        if role.is_networked() {
            let ends = if camp { "END SESSION" } else { "END SESSION (PLAY ON SOLO)" };
            let (words, sure, yes) = if role == NetRole::Host { (ends, "sure? the others are sent home.", "YES, ON MY OWN") } else { ("LEAVE SESSION", "sure? they go on without me.", "YES, LEAVE") };
            last(p, kit, Tape::Ink, words, sure, yes, danger, LeaveSessionBtn);
        }
    });
    if role.is_networked() {
        p.spawn((Meanwhile, Sticker::small(goes_on(down, camp), 14.0, CREAM).wrapped(Justify::Center)));
        if role == NetRole::Host {
            // (large: it is going to be read out across a room)
            p.spawn(row(9.0)).with_children(|p| {
                p.spawn(Sticker::small("teammates join at", 14.0, CREAM));
                p.spawn(Sticker::new(crate::net::local_ip(), 20.0, GOLD));
            });
        }
    }
}
