//! SAMPLE SHEETS (`--dev --sheet type,patches,small,parts,cards,deck [--photo-out PREFIX]`): the kit
//! laid out on a table and photographed, so letters, icons and materials can be judged by eye
//! at the sizes they are used at. The gallery (`gallery.rs`) does the same for models.
//!
//! Dev-only, presentation only: not registered in `headless.rs`.

use super::cards::{self, CardSpec, Laid};
use super::kit::*;
use super::patches::{Patch, Sign};
use crate::content::items::ItemKind;
use crate::content::palettes::Palette;
use crate::content::weapons::WeaponKind;
use crate::content::Rarity;
use crate::input::Act;
use crate::run::{PlayerState, UpgradeOption, WeaponInstance};
use crate::save::MetaSave;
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
fn lay_out(
    mut commands: Commands,
    kit: Res<Kit>,
    mut roll: ResMut<Roll>,
    old: Query<Entity, With<OnSheet>>,
    mut roots: Query<&mut Visibility, (With<Node>, Without<ChildOf>, Without<OnSheet>)>,
    mut exit: MessageWriter<AppExit>,
    written: Query<(&cards::Body, &ComputedNode, &Children)>,
    sizes: Query<&ComputedNode>,
) {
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
                                for q in Patch::all().into_iter().filter(|q| matches!(q, Patch::Weapon(_) | Patch::Head(_) | Patch::Part(..))) {
                                    p.spawn(kit.patch(q, 148.0));
                                }
                            });
                        });
                    }
                    "cards" => {
                        p.spawn((Node { padding: UiRect::all(Val::Px(10.0)), ..pane(100.0) }, ground(0x2A2C44))).with_children(|p| {
                            deck(p, &kit, &best_hand(), 5);
                        });
                    }
                    // every card there is, small: looked at for anything that does not fit
                    "deck" | "deck2" => {
                        let all = whole_deck();
                        let half = all.len().div_ceil(2);
                        let part = if name == "deck" { &all[..half] } else { &all[half..] };
                        p.spawn((Node { padding: UiRect::all(Val::Px(4.0)), ..pane(100.0) }, ground(0x2A2C44))).with_children(|p| deck(p, &kit, part, 11));
                    }
                    // what is in his hand, as large as it is drawn and as small as it is read
                    "marks" => {
                        for (c, w) in [(0xB9BBC8, 50.0), (0x0C0C18, 50.0)] {
                            p.spawn((pane(w), ground(c))).with_children(|p| {
                                for size in [84.0, 38.0, 26.0, 21.0, 16.0] {
                                    p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(5.0), ..row(5.0) }).with_children(|p| {
                                        for m in crate::input::Mark::ALL {
                                            p.spawn(kit.patch(Patch::Pad(m), size));
                                        }
                                    });
                                }
                                p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(5.0), ..row(5.0) }).with_children(|p| {
                                    for (w, size) in [("E", 26.0), ("SHIFT", 26.0), ("E", 19.0), ("SPACE", 19.0), ("E", 13.0), ("WASD", 13.0), ("PG DN", 13.0)] {
                                        super::caps::cap(p, &kit, &crate::input::Face::Word(w.into()), size, Motion::default());
                                    }
                                });
                            });
                        }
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
        // nothing on a card may be cut off, or run over what is under it
        for (body, node, kids) in &written {
            let need: f32 = kids.iter().filter_map(|k| sizes.get(k).ok()).map(|k| k.content_size.y.max(k.size.y)).sum::<f32>() + (kids.len() as f32 - 1.0) * 4.0 / node.inverse_scale_factor.max(1e-3);
            let wide = kids.iter().filter_map(|k| sizes.get(k).ok()).map(|k| k.content_size.x.max(k.size.x)).fold(0.0, f32::max);
            let unit = 1.0 / node.inverse_scale_factor.max(1e-3);
            if need > node.size.y + 3.0 * unit || wide > node.size.x + unit {
                warn!("CARD {:?} does not fit: needs {:.0}x{:.0}, has {:.0}x{:.0}", body.0, wide, need, node.size.x, node.size.y);
            }
        }
        let file = format!("{}-{:02}-{}.png", roll.out, roll.at + 1, name);
        info!("SHEET {name} -> {file}");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(file));
        roll.at += 1;
        roll.frame = 0;
    }
}

/// A well-travelled astronaut, so that the cards have something to change.
fn somebody() -> (PlayerState, MetaSave) {
    let save = MetaSave::default();
    let mut ps = PlayerState::new(crate::content::characters::SuitKind::Buzz, &save);
    ps.weapons = [(WeaponKind::Wrench, 4), (WeaponKind::Kunai, 6)].map(|(kind, level)| WeaponInstance { kind, level, cd: 0.0 }).to_vec();
    for (k, g) in [(ItemKind::ProteinPaste, Rarity::Rare), (ItemKind::SpaceBorgar, Rarity::Common), (ItemKind::HeavyPayload, Rarity::Epic)] {
        ps.add_item(k, g);
    }
    ps.recompute_stats(&save, 0);
    (ps, save)
}

fn specs(hand: &[UpgradeOption]) -> Vec<CardSpec> {
    let (ps, save) = somebody();
    hand.iter().map(|o| CardSpec::of(o, &ps, &save, 0)).collect()
}

fn best_hand() -> Vec<CardSpec> {
    use UpgradeOption::*;
    specs(&[
        NewWeapon(WeaponKind::Boomerang),
        WeaponUp(WeaponKind::Kunai),
        ItemUp(ItemKind::ProteinPaste, Rarity::Legendary),
        NewItem(ItemKind::SecondAstronaut, Rarity::Epic),
        Evolve(WeaponKind::Wrench),
        NewItem(ItemKind::CrackedHelmet, Rarity::Cursed),
        NewItem(ItemKind::MoonCheese, Rarity::Common),
        NewItem(ItemKind::LittleBlackHole, Rarity::Legendary),
        GoldPile(45),
        NewItem(ItemKind::StaticRadio, Rarity::Cursed),
    ])
}

fn whole_deck() -> Vec<CardSpec> {
    let mut all: Vec<UpgradeOption> = WeaponKind::BASE.into_iter().map(UpgradeOption::NewWeapon).collect();
    all.extend(WeaponKind::BASE.into_iter().map(UpgradeOption::Evolve));
    all.extend(ItemKind::ALL.into_iter().map(|i| UpgradeOption::NewItem(i, if i.is_cursed() { Rarity::Cursed } else { Rarity::Legendary })));
    specs(&all)
}

fn deck(p: &mut Nest, kit: &Kit, specs: &[CardSpec], across: usize) {
    let k = ((1280.0 - 20.0) / (across as f32 * (super::stock::CARD.x + 8.0))).min(1.0);
    for hand in specs.chunks(across) {
        // (a transform does not shrink the room a node takes: give it its own)
        p.spawn(Node { height: Val::Px((super::stock::CARD.y + 8.0) * k), flex_shrink: 0.0, ..default() }).with_children(|p| {
            p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(-(1.0 - k) * 0.5 * hand.len() as f32 * (super::stock::CARD.x + 8.0) + 4.0), top: Val::Px(-(1.0 - k) * 0.5 * super::stock::CARD.y), ..default() }, UiTransform::from_scale(Vec2::splat(k)))).with_children(|p| {
                let laid: Vec<(CardSpec, Laid)> = hand.iter().map(|s| (s.clone(), Laid::default())).collect();
                cards::deal(p, kit, Palette::Standard, 8.0, &laid, |_, _| {});
            });
        });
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
        for (t, k, s) in [(Tape::Mint, Some(Act::Again), "REFRESH"), (Tape::Pink, Some(Act::Ban), "BANISH"), (Tape::Gold, Some(Act::Back), "RESUME"), (Tape::Sky, None, "SETTINGS")] {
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
