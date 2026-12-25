//! THE TABLE: what the pause menu is. Everything he is carrying, laid out square on a mat the
//! way people photograph their kit; how he is doing, on paper beside it; which button is which;
//! and the way out. Point at anything on the mat to read about it ([`Tip`]).
//!
//! Only the laying out is here. The keys and clicks are `panels::pause_panel`.

use super::facts;
use super::kit::{column, commas, row, Kit, Motion, Nest, Sticker, Tape, Tip, CREAM, FADED, GOLD, INK, LEAF, SHEET_PAD};
use super::panels::{AbandonBtn, LeaveSessionBtn, PauseSettingsBtn, ResumeBtn};
use super::patches::{Patch, Sign};
use super::tray;
use super::visor::Visor;
use crate::config::{MAX_WEAPON_LEVEL, WEAPON_SLOTS};
use crate::content::items::ItemKind;
use crate::content::palettes::Palette;
use crate::content::Rarity;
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

/// Lay it all out.
pub fn spread(p: &mut Nest, kit: &Kit, ps: &PlayerState, run: &RunState, save: &MetaSave, role: NetRole) {
    let palette = save.accessibility.palette;
    p.spawn(Node { align_items: AlignItems::Stretch, flex_shrink: 0.0, ..row(12.0) }).with_children(|p| {
        p.spawn((kit.slate(Node { width: Val::Px(MAT + 44.0), padding: UiRect { left: Val::Px(22.0), right: Val::Px(22.0), top: Val::Px(14.0), bottom: Val::Px(20.0) }, ..column(10.0) }), Motion::from(Vec2::new(0.0, 60.0), 0.0))).with_children(|p| {
            header(p, kit, ps, run, role);
            p.spawn(Node { align_items: AlignItems::FlexStart, justify_content: JustifyContent::SpaceBetween, ..row(10.0) }).with_children(|p| {
                p.spawn(Node { align_items: AlignItems::FlexStart, ..row(8.0) }).with_children(|p| {
                    for i in 0..WEAPON_SLOTS.max(ps.weapons.len()) {
                        weapon(p, kit, ps, ps.weapons.get(i), 0.06 + 0.03 * i as f32);
                    }
                });
                if !save.tome_loadout.is_empty() {
                    p.spawn(Node { flex_wrap: FlexWrap::Wrap, justify_content: JustifyContent::FlexEnd, row_gap: Val::Px(8.0), max_width: Val::Px(TOME * 4.0 + 30.0), ..row(8.0) }).with_children(|p| {
                        for (i, t) in save.tome_loadout.iter().enumerate() {
                            let (d, rank) = (t.def(), save.tome_level(*t));
                            let body: Vec<String> = d.effects.iter().filter(|e| e.at(rank) != 0.0).map(|e| e.stat.label(e.at(rank))).collect();
                            thing(p, kit, Patch::Tome(*t), TOME, None, Some((rank.to_string(), GOLD)), 0.16 + 0.025 * i as f32, Tip { head: format!("{}, rank {rank}", d.name), body: body.join("\n"), aside: d.desc.into() });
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
        p.spawn((kit.paper(Node { width: Val::Px(SHEET), padding: SHEET_PAD, ..column(6.0) }), Motion::from(Vec2::new(60.0, 0.0), 0.05))).with_children(|p| sheet(p, kit, ps, run, palette));
    });
    controls(p, kit);
    ways_out(p, kit, role);
}

/// Who, how far along, and what is left in his pocket for a bad hand.
fn header(p: &mut Nest, kit: &Kit, ps: &PlayerState, run: &RunState, role: NetRole) {
    p.spawn(Node { width: Val::Percent(100.0), ..row(12.0) }).with_children(|p| {
        p.spawn(Node { margin: UiRect::axes(Val::Px(-10.0), Val::Px(-14.0)), ..default() }).with_children(|p| {
            p.spawn(Visor::new(ps.character, 104.0));
        });
        p.spawn(Node { align_items: AlignItems::FlexStart, ..column(2.0) }).with_children(|p| {
            // a squad's world never waits on one player's menu (D6)
            kit.tape(p, Tape::Gold, if role.is_networked() { "MENU" } else { "PAUSED" }, 26.0, 0.0).insert(Motion::slap(-0.02, 0.04));
            p.spawn(kit.print(format!("{}, level {}", ps.character.def().name, ps.level), 14.0, CREAM.with_alpha(0.85)));
        });
        p.spawn(Node { flex_grow: 1.0, ..default() });
        let refresh = match ps.refresh_price() {
            RefreshPrice::Free if ps.level_reroll => "free".into(),
            RefreshPrice::Free => format!("{} free", ps.refreshes),
            RefreshPrice::Gold(c) => format!("{} gold", commas(c as i64)),
        };
        let tally = [
            (Sign::Evolution, format!("{}/{}", ps.evolutions_used(), ps.evo_cap()), "Evolutions", "A weapon at level 7 with the right thing in the bag becomes something else. This many times a run.", "it's still the same wrench inside."),
            (Sign::Refresh, refresh, "Refresh", "Deal a level-up again. The first ones are free, after that each one costs more gold.", "sometimes the second lot is worse. I don't make the rules."),
            (Sign::Banish, ps.banishes.to_string(), "Banish", "Throw a card out of the run for good.", "they know."),
        ];
        for (sign, words, head, body, aside) in tally {
            p.spawn((Node { align_items: AlignItems::Center, ..row(4.0) }, Tip { head: head.into(), body: body.into(), aside: aside.into() })).with_children(|p| {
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
    let mut body: Vec<String> = d.boosts.iter().map(|(k, v)| k.label(v * s.power())).collect();
    body.extend(s.kind.effect(s.power()));
    if s.kind == ItemKind::DeadMansTether && ps.tether_used {
        body.push("Used up. It is a rope now.".into());
    }
    let ring = (best != Rarity::Common).then(|| best.color(palette));
    let number = (n > 1).then(|| (n.to_string(), CREAM));
    thing(p, kit, Patch::Item(s.kind), ITEM, ring, number, delay, Tip { head: d.name.into(), body: body.join("\n"), aside: d.desc.into() });
}

/// How he is doing, and how the other side is.
fn sheet(p: &mut Nest, kit: &Kit, ps: &PlayerState, run: &RunState, palette: Palette) {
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
    let sc = scaling::Scaling::for_run(run, 1);
    p.spawn(Node { margin: UiRect::left(Val::Px(-6.0)), ..default() }).with_children(|p| {
        kit.tape(p, Tape::Ink, "HOW THEY ARE", 14.0, 0.02);
    });
    p.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::SpaceBetween, ..row(4.0) }).with_children(|p| {
        for (what, value) in [("threat", format!("{:.1}", scaling::difficulty_points(run))), ("health", format!("{:.2}x", sc.hp)), ("damage", format!("{:.2}x", sc.dmg)), ("big ones", format!("{:.0}%", sc.elite_chance * 100.0))] {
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
        for (keys, what) in [(&["WASD"][..], "move"), (&["SPACE"], "jump"), (&["SHIFT", "CTRL"], "slide (held in the air: SLAM)"), (&["E"], "use"), (&["Q"], "blink"), (&["F"], "light")] {
            for k in keys {
                kit.key(p, k, 14.0);
            }
            p.spawn((kit.print(what, 14.0, INK), Node { margin: UiRect::right(Val::Px(8.0)), ..default() }, TextLayout::new_with_no_wrap()));
        }
        p.spawn((kit.scrawl("slide onto a glowing ridge: it carries you", 16.0), Motion::tilted(-0.012), TextLayout::new_with_no_wrap()));
    });
}

fn ways_out(p: &mut Nest, kit: &Kit, role: NetRole) {
    p.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::Center, flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(8.0), ..row(14.0) }).with_children(|p| {
        kit.button(p, Tape::Mint, Some("ESC"), "BACK TO IT", 24.0).insert(ResumeBtn);
        kit.button(p, Tape::Sky, None, "SETTINGS", 20.0).insert(PauseSettingsBtn);
        // A joiner's run is the HOST'S run: it cannot abandon it (nothing on a client ends a
        // run), only leave it, and the host plays on.
        if role != NetRole::Client {
            // It ends the run for everyone; the session itself stays open, and the squad
            // follows us into the next.
            kit.button(p, Tape::Cream, None, if role.is_networked() { "ABANDON RUN (WHOLE SQUAD)" } else { "ABANDON RUN" }, 20.0).insert(AbandonBtn);
        }
        if role.is_networked() {
            kit.button(p, Tape::Ink, None, if role == NetRole::Host { "END SESSION (PLAY ON SOLO)" } else { "LEAVE SESSION" }, 20.0).insert(LeaveSessionBtn);
        }
    });
    if role.is_networked() {
        let mut words = "the squad plays on: your astronaut fights on autopilot while this menu is open".to_string();
        if role == NetRole::Host {
            words += &format!("\nteammates join at {}  (port {})", crate::net::local_ip(), crate::net::DEFAULT_PORT);
        }
        p.spawn(Sticker::small(words, 14.0, CREAM).wrapped(Justify::Center));
    }
}
