//! CARDS: the most looked-at thing in the game.
//!
//! A card is a sheet of cream paper with a window for a patch, sewn round the edge in its
//! grade's colour: a plain running stitch for a common one, satin and gold stars for a
//! legendary, and something done in a hurry for the cursed. [`CardSpec`] says what is on it,
//! [`deal`] puts a hand of them on screen, and they turn themselves over. The chest and the
//! shop use the same card, so a thing looks the same wherever you meet it.
//!
//! What is on one, top to bottom: the patch, large; the grade, on tape; the name; how far along
//! it is; what it does in plain words; the numbers that move, before and after (`facts.rs`);
//! what it could become; and what Milo thinks of it.
//!
//! Picking one is a stamp: [`stamp`] leaves a copy of the card on screen for a third of a
//! second, slaps TURTLE APPROVED on it and flies it to where it now lives. It is only a
//! picture. The choice itself took effect the frame it was made.

use super::clicks::Rustle;
use super::facts::{self, Change};
use super::kit::{column, ease_out, hex, row, Feel, Kit, Motion, Nest, Script, Tape, CREAM, FADED, GOLD, INK, LEAF, MINT};
use super::patches::{Patch, Sign};
use super::stock::{CARD, WINDOW};
use crate::config::MAX_WEAPON_LEVEL;
use crate::content::items::ItemKind;
use crate::content::palettes::Palette;
use crate::content::weapons::WeaponKind;
use crate::content::Rarity;
use crate::messages::Sfx;
use crate::run::{PlayerState, UpgradeOption};
use crate::save::MetaSave;
use crate::stats::StatKind;
use bevy::prelude::*;

/// Everything written on a card.
#[derive(Component, Clone, PartialEq, Debug)]
pub struct CardSpec {
    pub patch: Patch,
    /// What it was, if it is an evolution.
    pub was: Option<Patch>,
    pub name: String,
    pub grade: Rarity,
    /// How much stronger than usual this one is.
    pub power: f32,
    pub tag: Tag,
    /// What it does, in plain words.
    pub words: String,
    pub changes: Vec<Change>,
    /// What it could become: the other half's patch, and a line about it. `true` if he has
    /// that half already. (Nothing at all once he has evolved as many as a run allows, or he
    /// would level a weapon to the top for something the cap refuses. Why it is gone is said once,
    /// beside the buttons, and not four times over on a hand of four.)
    pub hint: Option<(Patch, String, bool)>,
    /// Milo, in the margin.
    pub aside: String,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tag {
    None,
    New,
    /// From this level to the next.
    Level(u32),
    /// He has this many already.
    More(u32),
    /// It comes at this level, or rank.
    At(&'static str, u32),
    Evolves,
}

impl CardSpec {
    /// The card for one of the choices in a hand.
    pub fn of(opt: &UpgradeOption, ps: &PlayerState, save: &MetaSave, greed: u32) -> Self {
        let changes = facts::changes(ps, opt, save, greed);
        let full = ps.evolutions_used() >= ps.evo_cap();
        // what a weapon turns into, and whether what it needs is already in the bag
        let becomes = |w: WeaponKind| {
            let d = w.def();
            let (evo, item) = (d.evolves_to?, d.evo_item?);
            if full {
                return None;
            }
            let has = ps.has_item(item);
            let line = if has { format!("{} at\u{a0}level\u{a0}{MAX_WEAPON_LEVEL}", evo.def().name) } else { format!("{} \u{2192} {}", item.def().name, unbroken(evo.def().name)) };
            Some((Patch::Item(item), line, has))
        };
        match opt {
            UpgradeOption::NewWeapon(w) => Self {
                patch: Patch::Weapon(*w),
                was: None,
                name: w.def().name.into(),
                grade: opt.rarity(),
                power: 1.0,
                tag: Tag::New,
                words: w.def().desc.into(),
                changes,
                hint: becomes(*w),
                aside: String::new(),
            },
            UpgradeOption::WeaponUp(w) => {
                let level = ps.weapons.iter().find(|x| x.kind == *w).map_or(1, |x| x.level);
                Self {
                    patch: Patch::Weapon(*w),
                    was: None,
                    name: w.def().name.into(),
                    grade: opt.rarity(),
                    power: 1.0,
                    tag: Tag::Level(level),
                    words: String::new(),
                    changes,
                    hint: becomes(*w),
                    aside: w.def().desc.into(),
                }
            }
            UpgradeOption::Evolve(w) => {
                let to = w.def().evolves_to.unwrap_or(*w);
                Self {
                    patch: Patch::Weapon(to),
                    was: Some(Patch::Weapon(*w)),
                    name: to.def().name.into(),
                    grade: Rarity::Legendary,
                    power: 1.0,
                    tag: Tag::Evolves,
                    words: to.def().desc.into(),
                    changes,
                    hint: None,
                    aside: format!("goodbye, {}. you were a good {}.", w.def().name.to_lowercase(), if w.def().name.contains(' ') { "one" } else { "tool" }),
                }
            }
            UpgradeOption::NewItem(i, g) | UpgradeOption::ItemUp(i, g) => Self::loot(*i, *g, ps, changes),
            UpgradeOption::GoldPile(n) => Self {
                patch: Patch::Sign(Sign::Gold),
                was: None,
                name: format!("{n} gold"),
                grade: Rarity::Common,
                power: 1.0,
                tag: Tag::None,
                words: "In the pocket, now. For chests, shops and refreshes.".into(),
                changes,
                hint: None,
                aside: "for the parking".into(),
            },
            UpgradeOption::Used(w, n) => Self {
                patch: Patch::Weapon(*w),
                was: None,
                name: w.def().name.into(),
                grade: opt.rarity(),
                power: 1.0,
                tag: Tag::At("LEVEL", *n),
                words: w.def().desc.into(),
                changes,
                hint: becomes(*w),
                aside: String::new(),
            },
            UpgradeOption::Lent(t, n) => Self {
                patch: Patch::Tome(*t),
                was: None,
                name: t.def().name.into(),
                grade: opt.rarity(),
                power: 1.0,
                tag: Tag::At("RANK", *n),
                words: t.lines(*n).join("\n"),
                changes,
                hint: None,
                aside: "on loan. back on the shelf when it's over.".into(),
            },
        }
    }

    /// The card for an item out of a chest or a coat.
    pub fn loot(item: ItemKind, grade: Rarity, ps: &PlayerState, mut changes: Vec<Change>) -> Self {
        let m = item.grade_mult(grade);
        let have = ps.item_count(item);
        // what it does once he has it: together with the ones that are in the bag already
        let now = ps.item_power(item);
        let effect = item.effect(now + m).unwrap_or_default();
        // (more shots are nothing to a wrench)
        let effect = if effect.is_empty() && changes.iter().any(|c| c.patch == Patch::Stat(StatKind::Projectiles)) { facts::shots_for(ps).unwrap_or_default() } else { effect };
        if have > 0 && changes.is_empty() && !effect.is_empty() {
            // it does the same thing, harder: say by how much
            changes.push(Change { patch: Patch::Item(item), what: "Strength", from: format!("{now:.1}x"), to: format!("{:.1}x", now + m), good: true });
        }
        let full = ps.evolutions_used() >= ps.evo_cap();
        let pairs = WeaponKind::catalyst_for(item);
        let mine = pairs.iter().find(|w| ps.weapons.iter().any(|x| x.kind == **w));
        let hint = match (mine, pairs.first()) {
            _ if full => None,
            (None, None) => None,
            (Some(w), _) => Some((Patch::Weapon(*w), format!("evolves your {}", w.def().name), true)),
            (None, Some(w)) => w.def().evolves_to.map(|evo| (Patch::Weapon(*w), format!("{} \u{2192} {}", w.def().name, unbroken(evo.def().name)), false)),
        };
        Self {
            patch: Patch::Item(item),
            was: None,
            name: item.def().name.into(),
            grade,
            power: m,
            tag: if have == 0 { Tag::New } else { Tag::More(have) },
            words: effect,
            changes,
            hint,
            aside: item.def().desc.into(),
        }
    }

    /// Worth stopping for.
    fn grand(&self) -> bool {
        self.grade == Rarity::Legendary
    }
}

// ------------------------------------------------------------------ the paper

/// Which way up it is. The front is kept at no width until it has turned.
#[derive(Component)]
pub struct Flip {
    wait: f32,
    age: f32,
    front: Entity,
    back: Entity,
}

/// How long a card is on its way before it starts to turn, and how long the turn takes.
const FALL: f32 = 0.15;
const TURN: f32 = 0.24;
/// ...and when it is heard to arrive.
const SNAP: f32 = 0.06;

/// Turns for ever (rays behind a good one), radians a second.
#[derive(Component)]
pub struct Spin(pub f32);

/// The light that runs across a legendary.
#[derive(Component)]
pub struct Gleam {
    pub every: f32,
}

/// How a card is laid down.
#[derive(Clone, Copy, Default)]
pub struct Laid {
    /// How long until it comes in face down and turns over, or `None` if it was there already
    /// (a panel laid out again).
    pub at: Option<f32>,
    /// The key that picks it.
    pub key: Option<crate::input::Act>,
    /// What it costs, and whether he has that much.
    pub price: Option<(u64, bool)>,
    /// Struck across it, if it is not to be had.
    pub gone: Option<&'static str>,
    /// Up for banishing, and it knows.
    pub doomed: bool,
}

/// Put a hand of cards on screen, side by side. `mark` is given each one: the part that is
/// clicked, which holds still. It carries `Button`; that is where a marker goes.
pub fn deal(p: &mut Nest, kit: &Kit, palette: Palette, gap: f32, hand: &[(CardSpec, Laid)], mut mark: impl FnMut(usize, &mut EntityCommands)) {
    p.spawn(Node { flex_shrink: 0.0, ..row(gap) }).with_children(|p| {
        // light first, so that nobody's falls on somebody else's card
        for (i, (spec, laid)) in hand.iter().enumerate().filter(|(_, (s, l))| s.grand() && l.gone.is_none()) {
            let mid = Vec2::new(i as f32 * (CARD.x + gap) + CARD.x * 0.5, CARD.y * 0.5 - 20.0);
            halo(p, kit, spec.grade.color(palette), mid, laid.at.map(|d| d + FALL + TURN * 0.5));
            if let Some(d) = laid.at {
                // ...and what comes out from behind it is not only light
                p.spawn((Node { display: Display::None, ..default() }, Rustle::after(Sfx::Twinkle, d + FALL + TURN * 0.5).pitched(-3.0 + 2.0 * i as f32).louder(6.0)));
            }
        }
        for (i, (spec, laid)) in hand.iter().enumerate() {
            let mut e = p.spawn((Button, super::kit::Tactile, spec.clone(), Node { width: Val::Px(CARD.x), height: Val::Px(CARD.y), flex_shrink: 0.0, ..default() }));
            if let Some(d) = laid.at {
                // the better the card, the higher it is snapped down
                e.insert(Rustle::after(Sfx::Deal, d + SNAP).pitched(i as f32 * 0.7 + if spec.grand() { 3.0 } else { 0.0 }));
            }
            lay(&mut e, kit, spec, palette, *laid);
            mark(i, &mut e);
        }
    });
}

fn lay(e: &mut EntityCommands, kit: &Kit, spec: &CardSpec, palette: Palette, laid: Laid) {
    let seen = laid.at.map(|d| d + FALL + TURN);
    e.with_children(|p| {
        let mut m = laid.at.map(|d| Motion::from(Vec2::new(0.0, 460.0), d)).unwrap_or_default().rising(9.0);
        m.shiver = if laid.doomed { 1.6 } else { 0.0 };
        p.spawn((whole(), m)).with_children(|p| {
            let back = laid.at.map(|_| p.spawn((whole(), kit.picture(&kit.back, Color::WHITE), UiTransform::default())).id());
            let front = p
                .spawn((whole(), UiTransform::from_scale(Vec2::new(if back.is_some() { 0.0 } else { 1.0 }, 1.0))))
                .with_children(|p| {
                    face(p, kit, spec, palette, seen);
                    if let Some(word) = laid.gone {
                        // put away under smoked glass, and labelled
                        p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(4.0), top: Val::Px(4.0), width: Val::Px(CARD.x - 13.0), height: Val::Px(CARD.y - 16.0), border_radius: BorderRadius::all(Val::Px(18.0)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, BackgroundColor(INK.with_alpha(0.62)))).with_children(|p| {
                            kit.tape(p, Tape::Cream, word, 30.0, 0.0).insert(Motion::slap(-0.2, 0.0));
                        });
                    }
                })
                .id();
            if let (Some(back), Some(d)) = (back, laid.at) {
                p.commands().entity(front).insert(Flip { wait: d + FALL, age: 0.0, front, back });
            }
            if laid.doomed {
                p.spawn((about(Vec2::new(CARD.x - 30.0, 26.0), 62.0), kit.patch_image(Patch::Sign(Sign::Banish)), Motion::pop(0.0).leaning(0.14)));
            }
            if laid.gone.is_none() && (laid.key.is_some() || laid.price.is_some()) {
                foot(p, kit, laid, seen);
            }
        });
    });
}

/// What hangs off the bottom of a card: the key that takes it, and what it costs.
fn foot(p: &mut Nest, kit: &Kit, laid: Laid, seen: Option<f32>) {
    p.spawn((
        Node { position_type: PositionType::Absolute, left: Val::Px(0.0), width: Val::Px(CARD.x - 5.0), bottom: Val::Px(-11.0), justify_content: JustifyContent::Center, ..row(0.0) },
        seen.map(|d| Motion::pop(d - 0.06)).unwrap_or_default(),
    ))
    .with_children(|p| {
        let Some((price, enough)) = laid.price else {
            if let Some(k) = laid.key {
                kit.key(p, k, 20.0);
            }
            return;
        };
        let tape = if enough { Tape::Gold } else { Tape::Dull };
        p.spawn((Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)), ..row(6.0) }, kit.strip(tape), UiTransform::from_rotation(Rot2::radians(-0.025)))).with_children(|p| {
            if let Some(k) = laid.key {
                kit.key(p, k, 16.0);
            }
            p.spawn(kit.punched(tape, super::kit::commas(price as i64), 22.0));
            p.spawn(kit.patch(Patch::Sign(Sign::Gold), 26.0));
        });
    });
}

/// A patch of the card's own size and place.
fn whole() -> Node {
    Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Px(CARD.x), height: Val::Px(CARD.y), ..default() }
}

/// Centred on a point of the card, `size` across.
fn about(at: Vec2, size: f32) -> Node {
    Node { position_type: PositionType::Absolute, left: Val::Px(at.x - size * 0.5), top: Val::Px(at.y - size * 0.5), width: Val::Px(size), height: Val::Px(size), ..default() }
}

/// The light behind something wonderful.
pub fn halo(p: &mut Nest, kit: &Kit, color: Color, mid: Vec2, at: Option<f32>) {
    p.spawn((about(mid, 660.0), at.map(Motion::pop).unwrap_or_default())).with_children(|p| {
        p.spawn((about(Vec2::splat(330.0), 620.0), kit.picture(&kit.glow, color.with_alpha(0.62))));
        p.spawn((about(Vec2::splat(330.0), 660.0), kit.picture(&kit.rays, color.mix(&Color::WHITE, 0.25).with_alpha(0.55)), UiTransform::default(), Spin(0.22)));
    });
}

/// Everything on the front. `at` is when it is first seen, for the things that arrive after
/// it: the stamp of a NEW, the pip that fills.
pub fn face(p: &mut Nest, kit: &Kit, spec: &CardSpec, palette: Palette, at: Option<f32>) {
    let colour = spec.grade.on_paper(palette);
    let danger = palette.danger();
    let mid = CARD * 0.5 + WINDOW.0 + Vec2::new(-1.0, -1.0);
    let later = |d: f32| at.map(|a| a + d);
    p.spawn((whole(), kit.picture(&kit.card, Color::WHITE)));
    p.spawn((whole(), kit.picture(kit.trim(spec.grade), colour)));

    // the patch, or what was and what will be
    if let Some(was) = spec.was {
        p.spawn((about(mid + Vec2::new(-58.0, 12.0), 58.0), kit.patch_image(was), UiTransform::from_rotation(Rot2::radians(-0.14))));
        let mut arrow = kit.patch_image(Patch::Sign(Sign::Pointer));
        arrow.color = CREAM;
        p.spawn((about(mid + Vec2::new(-22.0, 16.0), 26.0), arrow, UiTransform::from_rotation(Rot2::FRAC_PI_2)));
        p.spawn((about(mid + Vec2::new(30.0, -2.0), 116.0), kit.patch_image(spec.patch), later(0.02).map(|d| Motion::slap(0.05, d)).unwrap_or(Motion::tilted(0.05))));
    } else {
        p.spawn((about(mid, 114.0), kit.patch_image(spec.patch), later(0.0).map(|d| Motion::slap(-0.03, d)).unwrap_or(Motion::tilted(-0.03))));
    }

    // its grade, taped across the bottom of the window
    let bottom = CARD.y * 0.5 + WINDOW.0.y + WINDOW.1.y;
    p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(0.0), width: Val::Px(CARD.x - 4.0), top: Val::Px(bottom - 11.0), justify_content: JustifyContent::Center, ..default() }).with_children(|p| {
        // (a find above its own grade is that much stronger: say so beside the grade)
        let words = if spec.power > 1.001 { format!("{} \u{d7}{:.1}", spec.grade.name().to_uppercase(), spec.power) } else { spec.grade.name().to_uppercase() };
        kit.tape(p, Tape::Of(colour), words, 14.0, 0.012);
    });

    // and the tag on the corner
    let corner = |p: &mut Nest, tape: Tape, words: String| {
        p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(-9.0), top: Val::Px(6.0), ..default() }).with_children(|p| {
            let mut m = later(0.06).map(|d| Motion::slap(-0.16, d)).unwrap_or(Motion::tilted(-0.16));
            if tape == Tape::Gold {
                m.throb = (0.05, 0.9);
            }
            kit.tape(p, tape, words, 16.0, 0.0).insert(m);
        });
    };
    match spec.tag {
        Tag::New => corner(p, Tape::Mint, "NEW".into()),
        Tag::Evolves => corner(p, Tape::Gold, "EVOLVES".into()),
        Tag::More(n) => corner(p, Tape::Cream, format!("HAVE {n}")),
        Tag::At(what, n) => corner(p, Tape::Mint, format!("{what} {n}")),
        Tag::Level(_) | Tag::None => {}
    }

    if spec.grand() {
        // a light runs over the stitching and the patch, and under the words
        p.spawn((
            Node { position_type: PositionType::Absolute, left: Val::Px(5.0), top: Val::Px(5.0), width: Val::Px(CARD.x - 14.0), height: Val::Px(CARD.y - 17.0), border_radius: BorderRadius::all(Val::Px(17.0)), ..default() },
            BackgroundGradient::default(),
            Gleam { every: 2.6 },
        ));
    }

    // How to lay out what is left depends on how much there is to say: work out what the words
    // need, and give the numbers the rest of it.
    const WIDE: f32 = CARD.x - 45.0;
    let title = if kit.measure(Script::Display, &spec.name, 22.0) <= WIDE - 9.0 { 22.0 } else { 18.0 };
    let deep = kit.lines(Script::Display, &spec.name, title, WIDE) as f32 * title * 1.2;
    let does = super::kit::whole(&super::caps::at_length(&spec.words));
    let say = |size: f32| kit.lines(Script::Text, &does, size, WORDS) as f32 * size * 1.2;
    let words = if does.is_empty() { 0.0 } else { say(14.0) + GAP };
    let hint = spec.hint.as_ref().map_or(0.0, |h| (kit.lines(Script::Text, &h.1, 13.0, WIDE - 56.0) as f32 * 15.6).max(24.0) + GAP);
    let level = if matches!(spec.tag, Tag::Level(_)) { 21.0 + GAP } else { 0.0 };
    let room = CARD.y - bottom - 14.0 - FOOT - deep - GAP - words - hint - level;
    let n = spec.changes.len().min(3) as f32;
    // what he thinks of it is worth a smaller number, if that is what it takes
    let thinks = if spec.aside.is_empty() { f32::MAX } else { kit.lines(Script::Hand, &spec.aside, 16.0, 184.0) as f32 * 19.0 + GAP };
    let (size, each) = match n as u32 {
        0 => (Shape::Row, 0.0),
        1 if room > 82.0 && (room - 64.0 >= thinks || room - 40.0 < thinks) => (Shape::Grand, 64.0),
        _ if n * 40.0 <= room => (Shape::Tall, 40.0),
        _ => (Shape::Row, 22.0),
    };
    let aside = room - n * each >= thinks;

    p.spawn((
        Body(spec.name.clone()),
        Node { position_type: PositionType::Absolute, left: Val::Px(21.0), width: Val::Px(CARD.x - 45.0), top: Val::Px(bottom + 14.0), height: Val::Px(CARD.y - bottom - 14.0 - FOOT), align_items: AlignItems::Center, ..column(GAP) },
    ))
    .with_children(|p| {
        p.spawn((Text::new(&spec.name), kit.font(&kit.display, title), TextColor(INK), TextLayout::new_with_justify(Justify::Center), Node { margin: UiRect::vertical(Val::Px(-1.0)), flex_shrink: 0.0, ..default() }));
        // the middle: what it does, sitting in the middle of the room there is
        p.spawn(Node { flex_grow: 1.0, width: Val::Percent(100.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..column(GAP) }).with_children(|p| {
            if let Tag::Level(from) = spec.tag {
                pips(p, from, later(0.16));
            }
            if !does.is_empty() {
                let size = if spec.changes.is_empty() && say(16.0) < room + words { 16.0 } else { 14.0 };
                let wide = kit.snug(Script::Text, &does, size, WORDS);
                let mut says = p.spawn((kit.print(&does, size, INK), TextLayout::new_with_justify(Justify::Center), Node { max_width: Val::Px(wide), ..default() }));
                if spec.words.contains('[') {
                    says.insert(super::caps::Named(spec.words.clone()));
                }
            }
            if !spec.changes.is_empty() {
                let gap = if size == Shape::Tall { 3.0 } else { 1.0 };
                // (a table of figures keeps clear of the stitching at both ends)
                let clear = UiRect::horizontal(Val::Px(if size == Shape::Row { 7.0 } else { 0.0 }));
                p.spawn(Node { width: Val::Percent(100.0), padding: clear, align_items: if size == Shape::Grand || n == 1.0 { AlignItems::Center } else { AlignItems::Stretch }, ..column(gap) }).with_children(|p| {
                    for c in spec.changes.iter().take(3) {
                        // (one by itself is no table: it goes in the middle)
                        if n == 1.0 && size == Shape::Tall {
                            p.spawn(Node::default()).with_children(|p| change(p, kit, c, danger, size));
                        } else {
                            change(p, kit, c, danger, size);
                        }
                    }
                });
            }
        });
        // and at the bottom what he thinks, and what it could be
        if aside {
            let (words, wide) = kit.typeset(Script::Hand, &spec.aside, 16.0, 184.0);
            p.spawn((kit.scrawl(words, 16.0), TextLayout::new_with_justify(Justify::Center), Node { max_width: wide, ..default() }, Motion::tilted(-0.02)));
        }
        if let Some((patch, line, has)) = &spec.hint {
            p.spawn(Node { flex_shrink: 0.0, width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..row(5.0) }).with_children(|p| {
                let mut m = Motion::default();
                if *has {
                    m.throb = (0.12, 0.8);
                }
                p.spawn((kit.patch(Patch::Sign(Sign::Evolution), 22.0), m));
                p.spawn((kit.print(line, 13.0, if *has { hex(0x8A5A00) } else { FADED }), Node { flex_shrink: 1.0, ..default() }));
                p.spawn(kit.patch(*patch, 24.0));
            });
        }
    });
}

/// A name that is not to be broken over two lines, if one line can hold it.
fn unbroken(name: &str) -> String {
    if name.chars().count() <= 15 { name.replace(' ', "\u{a0}") } else { name.into() }
}

/// Between one thing on a card and the next, and what is kept clear at the bottom of it.
const GAP: f32 = 4.0;
const FOOT: f32 = 28.0;
/// How wide a sentence on a card is set: clear of the stitching on both sides.
const WORDS: f32 = 176.0;

/// The written part of a card, and whose it is: the sheet (`sheet.rs`) checks that nothing in
/// it is taller than it is.
#[derive(Component)]
pub struct Body(pub String);

/// How big a number gets to be.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape {
    /// One line.
    Row,
    /// The name over the numbers, beside a bigger patch.
    Tall,
    /// The only thing on the card.
    Grand,
}

/// Seven steps, the next one filling in as you look.
fn pips(p: &mut Nest, from: u32, at: Option<f32>) {
    p.spawn((Node { padding: UiRect::axes(Val::Px(7.0), Val::Px(4.0)), border_radius: BorderRadius::MAX, flex_shrink: 0.0, ..row(4.0) }, BackgroundColor(INK))).with_children(|p| {
        for i in 0..MAX_WEAPON_LEVEL {
            let dot = |c: Color| (Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Px(13.0), height: Val::Px(13.0), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(c));
            p.spawn(Node { width: Val::Px(13.0), height: Val::Px(13.0), ..default() }).with_children(|p| {
                p.spawn(dot(if i < from { GOLD } else { hex(0x4A4A78) }));
                if i == from {
                    let mut m = at.map(|d| Motion::slap(0.0, d)).unwrap_or_default();
                    m.throb = (0.18, 1.1);
                    p.spawn((dot(MINT), m));
                }
            });
        }
    });
}

/// One number that moves: what it is, what it was, what it will be.
pub fn change(p: &mut Nest, kit: &Kit, c: &Change, danger: Color, shape: Shape) {
    let new = if c.good { LEAF } else { danger.mix(&INK, 0.25) };
    let numbers = |p: &mut Nest, small: f32, big: f32| {
        if !c.from.is_empty() {
            p.spawn((kit.print(&c.from, small, FADED), TextLayout::new_with_no_wrap()));
            p.spawn((kit.print("\u{2192}", small, FADED), TextLayout::new_with_no_wrap()));
        }
        p.spawn((Text::new(&c.to), kit.font(&kit.display, big), TextColor(new), TextLayout::new_with_no_wrap()));
    };
    match shape {
        Shape::Row => {
            p.spawn(Node { width: Val::Percent(100.0), height: Val::Px(21.0), flex_shrink: 0.0, ..row(4.0) }).with_children(|p| {
                p.spawn(kit.patch(c.patch, 20.0));
                p.spawn((kit.print(c.what, 13.0, INK), TextLayout::new_with_no_wrap()));
                p.spawn(Node { flex_grow: 1.0, ..default() });
                numbers(p, 13.0, 14.0);
            });
        }
        Shape::Tall => {
            p.spawn(Node { width: Val::Percent(100.0), height: Val::Px(37.0), flex_shrink: 0.0, padding: UiRect::left(Val::Px(8.0)), ..row(8.0) }).with_children(|p| {
                p.spawn(kit.patch(c.patch, 34.0));
                p.spawn(Node { align_items: AlignItems::FlexStart, ..column(-3.0) }).with_children(|p| {
                    p.spawn((kit.print(c.what, 13.0, INK), TextLayout::new_with_no_wrap()));
                    p.spawn(row(5.0)).with_children(|p| numbers(p, 14.0, 18.0));
                });
            });
        }
        Shape::Grand => {
            p.spawn(row(6.0)).with_children(|p| {
                p.spawn(kit.patch(c.patch, 26.0));
                p.spawn((kit.print(c.what, 16.0, INK), TextLayout::new_with_no_wrap()));
            });
            p.spawn(Node { height: Val::Px(36.0), ..row(8.0) }).with_children(|p| numbers(p, 18.0, 30.0));
        }
    }
}

// ------------------------------------------------------------------ what it does by itself

/// Turn cards over, turn the rays, run the light.
#[allow(clippy::type_complexity)]
pub fn animate_cards(
    mut commands: Commands,
    time: Res<Time<Real>>,
    feel: Res<Feel>,
    mut flips: Query<(Entity, &mut Flip)>,
    mut spins: Query<(&Spin, &mut UiTransform), Without<Flip>>,
    mut sides: Query<&mut UiTransform, Without<Spin>>,
    mut gleams: Query<(&Gleam, &mut BackgroundGradient)>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs().min(feel.step));
    for (e, mut f) in &mut flips {
        f.age += dt;
        let u = ((f.age - f.wait) / TURN).clamp(0.0, 1.0);
        // edge on at the half: the back narrows to nothing, then the front opens
        let (back, front) = if u < 0.5 { (1.0 - u * 2.0, 0.0) } else { (0.0, ease_out(u * 2.0 - 1.0)) };
        for (side, w) in [(f.back, back), (f.front, front)] {
            if let Ok(mut tf) = sides.get_mut(side) {
                // it swings, it does not just get thin
                let tall = 1.0 + 0.06 * (1.0 - w) * if u > 0.0 && u < 1.0 { 1.0 } else { 0.0 };
                tf.set_if_neq(UiTransform::from_scale(Vec2::new(w, tall)));
            }
        }
        if u >= 1.0 {
            let back = f.back;
            commands.entity(back).despawn();
            commands.entity(e).remove::<Flip>();
        }
    }
    if feel.shake > 0.0 {
        for (s, mut tf) in &mut spins {
            tf.rotation = Rot2::radians(t * s.0);
        }
    }
    if feel.flash {
        for (g, mut paint) in &mut gleams {
            let u = (t / g.every).fract() * 2.4 - 0.4;
            let at = |x: f32, a: f32| ColorStop::new(Color::WHITE.with_alpha(a), Val::Percent((x * 100.0).clamp(-40.0, 140.0)));
            let new = if u > 1.2 { BackgroundGradient::default() } else { BackgroundGradient::from(LinearGradient::new(1.95, vec![at(u - 0.16, 0.0), at(u - 0.03, 0.55), at(u + 0.03, 0.55), at(u + 0.12, 0.0)])) };
            paint.set_if_neq(new);
        }
    }
}

// ------------------------------------------------------------------ the stamp

/// What becomes of a card that has been dealt with.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fate {
    /// Stamped, and off to where it lives.
    Kept(Home),
    /// Struck out and thrown away.
    Banished,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Home {
    /// His tray, bottom right.
    Tray,
    /// His pocket, top right.
    Pocket,
}

/// The copy of a card that is left behind for a moment.
#[derive(Component)]
pub struct Ghost {
    /// Below zero, it is only being held up to be read.
    age: f32,
    fate: Fate,
    at: Vec2,
    size: f32,
    seal: Entity,
}

/// When the stamp lands, when the card leaves, and when it is gone.
const LAND: f32 = 0.09;
const LEAVE: f32 = 0.34;
const GONE: f32 = 0.62;
/// A card nobody has seen yet is held up this long first.
const SHOWN: f32 = 1.1;

/// Leave a copy of the card at `at` (its middle, UI units), `size` times its own size, to be
/// stamped and put away.
pub fn stamp(commands: &mut Commands, kit: &Kit, spec: &CardSpec, palette: Palette, at: Vec2, size: f32, fate: Fate) {
    ghost(commands, kit, spec, palette, at, size, fate, 0.0);
}

/// A card he did not pick: it is held up at `at`, and goes to his tray.
pub fn gift(commands: &mut Commands, kit: &Kit, spec: &CardSpec, palette: Palette, at: Vec2, size: f32) {
    ghost(commands, kit, spec, palette, at, size, Fate::Kept(Home::Tray), SHOWN);
}

#[allow(clippy::too_many_arguments)]
fn ghost(commands: &mut Commands, kit: &Kit, spec: &CardSpec, palette: Palette, at: Vec2, size: f32, fate: Fate, shown: f32) {
    let mut seal = Entity::PLACEHOLDER;
    let mut e = commands.spawn((
        Node { position_type: PositionType::Absolute, left: Val::Px(at.x - CARD.x * 0.5), top: Val::Px(at.y - CARD.y * 0.5), width: Val::Px(CARD.x), height: Val::Px(CARD.y), ..default() },
        UiTransform::from_scale(Vec2::splat(if shown > 0.0 { 0.0 } else { size })),
        GlobalZIndex(40),
        Pickable::IGNORE,
    ));
    e.with_children(|p| {
        face(p, kit, spec, palette, None);
        let mid = CARD * 0.5 + Vec2::new(14.0, 26.0);
        let hidden = UiTransform::from_scale(Vec2::ZERO);
        seal = match fate {
            Fate::Kept(_) => p.spawn((about(mid, 178.0), kit.picture(&kit.stamp, hex(0x1F8E74)), hidden)).id(),
            Fate::Banished => p.spawn((about(mid, 150.0), kit.patch_image(Patch::Sign(Sign::Banish)), hidden)).id(),
        };
    });
    let thud = Rustle::after(Sfx::Stamp, shown + LAND);
    e.insert((Ghost { age: -shown, fate, at, size, seal }, if matches!(fate, Fate::Banished) { thud.pitched(-4.0) } else { thud }));
}

pub fn animate_ghosts(mut commands: Commands, time: Res<Time<Real>>, feel: Res<Feel>, windows: Query<&Window, With<bevy::window::PrimaryWindow>>, ui: Res<UiScale>, mut q: Query<(Entity, &mut Ghost, &mut UiTransform)>, mut seals: Query<&mut UiTransform, Without<Ghost>>) {
    let dt = time.delta_secs().min(feel.step);
    let room = windows.iter().next().map_or(Vec2::new(1280.0, 720.0), |w| Vec2::new(w.width(), w.height())) / ui.0.max(0.01);
    for (e, mut g, mut tf) in &mut q {
        g.age += dt;
        if g.age >= GONE {
            commands.entity(e).despawn();
            continue;
        }
        if g.age < 0.0 {
            let up = g.age + SHOWN;
            let pop = 1.0 - (-up * 15.0).exp() * if feel.shake > 0.0 { (up * 24.0).cos() } else { 1.0 };
            *tf = UiTransform { scale: Vec2::splat(g.size * pop), rotation: Rot2::radians(0.05 * feel.shake * (up * 3.0).sin()), ..default() };
            continue;
        }
        let down = (g.age / LAND).clamp(0.0, 1.0);
        if let Ok(mut s) = seals.get_mut(g.seal) {
            // it comes down on the paper from above, and is let go of slightly crooked
            let k = 1.0 + 1.3 * (1.0 - down * down);
            *s = UiTransform { scale: Vec2::splat(k), rotation: Rot2::radians(-0.24 - 0.2 * (1.0 - down)), ..default() };
        }
        // the paper gives under it
        let since = g.age - LAND;
        let give = if since > 0.0 && feel.shake > 0.0 { 0.075 * (-since * 16.0).exp() * (since * 46.0).cos() } else { 0.0 };
        let mut new = UiTransform { scale: Vec2::splat(g.size * (1.0 - give)), rotation: Rot2::radians(give * 0.5), ..default() };
        let u = ((g.age - LEAVE) / (GONE - LEAVE)).clamp(0.0, 1.0);
        if u > 0.0 {
            match g.fate {
                Fate::Kept(home) => {
                    let to = match home {
                        Home::Tray => room - Vec2::new(150.0, 60.0),
                        Home::Pocket => Vec2::new(room.x - 60.0, 70.0),
                    };
                    let k = u * u * (3.0 - 2.0 * u);
                    let hop = Vec2::new(0.0, -70.0 * (u * std::f32::consts::PI).sin());
                    let go = (to - g.at) * (u * u) + hop * (1.0 - u);
                    new.translation = Val2::px(go.x, go.y);
                    new.scale = Vec2::splat(g.size * (1.0 - 0.9 * k));
                    new.rotation = Rot2::radians(0.5 * u);
                }
                Fate::Banished => {
                    new.translation = Val2::px(-60.0 * u, -40.0 * u + 760.0 * u * u);
                    new.rotation = Rot2::radians(-0.9 * u);
                }
            }
        }
        *tf = new;
    }
}
