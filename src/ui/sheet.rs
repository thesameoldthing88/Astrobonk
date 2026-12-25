//! SAMPLE SHEETS (`--dev --sheet type,patches,small,parts [--photo-out PREFIX]`): the kit
//! laid out on a table and photographed, so letters, icons and materials can be judged by eye
//! at the sizes they are used at. The gallery (`gallery.rs`) does the same for models.
//!
//! Dev-only, presentation only: not registered in `headless.rs`.

use super::kit::*;
use super::patches::{Patch, Sign};
use crate::content::items::ItemKind;
use crate::content::weapons::WeaponKind;
use crate::content::Rarity;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};

pub struct SheetPlugin;

impl Plugin for SheetPlugin {
    fn build(&self, app: &mut App) {
        if crate::dev_flag("--sheet") {
            app.insert_resource(Roll::from_args()).add_systems(PreUpdate, lay_out);
        }
    }
}

#[derive(Resource)]
struct Roll {
    sheets: Vec<String>,
    out: String,
    at: usize,
    frame: u32,
}

impl Roll {
    fn from_args() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let arg = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
        Self {
            sheets: arg("--sheet").unwrap_or_else(|| "type".into()).split(',').map(String::from).collect(),
            out: arg("--photo-out").unwrap_or_else(|| format!("{}/sheet", std::env::var("APPDATA").unwrap_or_else(|_| ".".into()))),
            at: 0,
            frame: 0,
        }
    }
}

#[derive(Component)]
struct OnSheet;

#[allow(clippy::type_complexity)]
fn lay_out(mut commands: Commands, kit: Res<Kit>, mut roll: ResMut<Roll>, old: Query<Entity, With<OnSheet>>, mut roots: Query<&mut Visibility, (With<Node>, Without<ChildOf>, Without<OnSheet>)>, mut exit: MessageWriter<AppExit>) {
    for mut v in &mut roots {
        v.set_if_neq(Visibility::Hidden);
    }
    roll.frame += 1;
    let Some(name) = roll.sheets.get(roll.at).cloned() else {
        if roll.frame > 15 {
            exit.write(AppExit::Success);
        }
        return;
    };
    let warm = if roll.at == 0 { 90 } else { 45 };
    if roll.frame == 2 {
        for e in &old {
            commands.entity(e).despawn();
        }
        // grounds as unlike as the worlds: a bright grey moon, Mars, and the black between
        let ground = |c: u32| BackgroundColor(hex(c));
        commands
            .spawn((OnSheet, Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..row(0.0) }, GlobalZIndex(1000)))
            .with_children(|p| {
                let pane = |w: f32| Node { width: Val::Percent(w), height: Val::Percent(100.0), padding: UiRect::all(Val::Px(14.0)), overflow: Overflow::clip(), ..column(6.0) };
                match name.as_str() {
                    "patches" | "small" => {
                        let size = if name == "small" { 40.0 } else { 74.0 };
                        p.spawn((pane(100.0), ground(0x9A9CAE))).with_children(|p| {
                            p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(4.0), ..row(4.0) }).with_children(|p| {
                                for q in Patch::all() {
                                    p.spawn(kit.patch(q, size));
                                }
                            });
                        });
                    }
                    "weapons" => {
                        p.spawn((pane(100.0), ground(0x9A9CAE))).with_children(|p| {
                            p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(4.0), ..row(6.0) }).with_children(|p| {
                                for q in Patch::all().into_iter().filter(|q| matches!(q, Patch::Weapon(_) | Patch::Head(_))) {
                                    p.spawn(kit.patch(q, 148.0));
                                }
                            });
                        });
                    }
                    "parts" => {
                        p.spawn((pane(100.0), ground(0xC1683C))).with_children(|p| parts(p, &kit));
                    }
                    _ => {
                        for (c, w) in [(0xB9BBC8, 34.0), (0xC1683C, 33.0), (0x0C0C18, 33.0)] {
                            p.spawn((pane(w), ground(c))).with_children(|p| specimen(p, &kit));
                        }
                    }
                }
            });
    }
    if roll.frame == warm {
        let file = format!("{}-{:02}-{}.png", roll.out, roll.at + 1, name);
        info!("SHEET {name} -> {file}");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(file));
        roll.at += 1;
        roll.frame = 0;
    }
}

fn specimen(p: &mut Nest, kit: &Kit) {
    for (s, size, c) in [("9:41", 48.0, CREAM), ("STATIC CASCADE", 30.0, GOLD), ("BONK! x128", 36.0, PINK), ("Bubblegum Sky 1234567890", 22.0, SKY), ("Mission Control \u{2014} do you read?", 18.0, CREAM)] {
        p.spawn(Sticker::new(s, size, c));
    }
    for size in [18.0, 16.0, 14.0, 13.0] {
        p.spawn(Sticker::small("Every 12 s pulls enemies within 14 m \u{2014} 1.20\u{d7} \u{2192} 1.34\u{d7}", size, CREAM));
    }
    p.spawn(kit.paper(Node { padding: SHEET_PAD, ..column(3.0) })).with_children(|p| {
        p.spawn(kit.print("Little Black Hole", 22.0, INK));
        for size in [18.0, 16.0, 14.0, 13.0] {
            p.spawn(kit.print("The horde surrounds you. Good. Sphinx of black quartz, judge my vow. 0123456789 (45%)", size, INK));
        }
        p.spawn(kit.scrawl("do NOT lick this one again. - Milo \u{1f422}", 20.0));
        p.spawn(kit.scrawl("rock was fine about it", 16.0));
        p.spawn((Text::new("DISPLAY on paper: 100% 45/60"), kit.font(&kit.display, 20.0), TextColor(INK)));
    });
}

fn parts(p: &mut Nest, kit: &Kit) {
    p.spawn(row(14.0)).with_children(|p| {
        for (t, s) in [(Tape::Mint, "RESUME"), (Tape::Sky, "REFRESH 2"), (Tape::Gold, "SKIP +12"), (Tape::Pink, "BANISH 3"), (Tape::Violet, "TOMES"), (Tape::Cream, "QUESTS"), (Tape::Ink, "THE MOON")] {
            kit.tape(p, t, s, 20.0, 0.0);
        }
    });
    p.spawn(row(14.0)).with_children(|p| {
        for (t, k, s) in [(Tape::Mint, Some("R"), "REFRESH"), (Tape::Pink, Some("B"), "BANISH"), (Tape::Gold, Some("ESC"), "RESUME"), (Tape::Sky, None, "SETTINGS")] {
            kit.button(p, t, k, s, 24.0);
        }
    });
    p.spawn(row(14.0)).with_children(|p| {
        for (h, c, v) in [(26.0, MINT, 0.7), (18.0, PINK, 0.4), (12.0, SKY, 0.9), (8.0, GOLD, 0.55)] {
            kit.meter(p, Node { width: Val::Px(220.0), ..default() }, h, c, v);
        }
    });
    p.spawn(row(16.0)).with_children(|p| {
        for (r, w) in [(Rarity::Common, "a"), (Rarity::Rare, "b"), (Rarity::Epic, "c"), (Rarity::Legendary, "d"), (Rarity::Cursed, "e")] {
            let _ = w;
            p.spawn((Node { width: Val::Px(super::stock::CARD.x), height: Val::Px(super::stock::CARD.y), ..default() }, kit.picture(&kit.card, Color::WHITE))).with_children(|p| {
                p.spawn((Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, kit.picture(kit.trim(r), r.color(crate::content::palettes::Palette::Standard))));
                let mut n = kit.patch(Patch::Item(ItemKind::LittleBlackHole), 104.0);
                n.0.position_type = PositionType::Absolute;
                n.0.left = Val::Px(super::stock::CARD.x * 0.5 - 54.0);
                n.0.top = Val::Px(28.0);
                p.spawn(n);
            });
        }
    });
    p.spawn(row(16.0)).with_children(|p| {
        p.spawn((Node { width: Val::Px(120.0), height: Val::Px(120.0), ..default() }, kit.picture(&kit.stamp, hex(0x2B9E84))));
        p.spawn((Node { width: Val::Px(96.0), height: Val::Px(96.0), ..default() }, kit.picture(&kit.burst, GOLD)));
        p.spawn(kit.patch(Patch::Weapon(WeaponKind::Wrench), 96.0));
        p.spawn(kit.patch(Patch::Sign(Sign::Turtle), 96.0));
        p.spawn(kit.slate(Node { padding: SHEET_PAD, ..column(4.0) })).with_children(|p| {
            p.spawn(kit.print("a readout that must not glare", 14.0, CREAM));
        });
    });
}
