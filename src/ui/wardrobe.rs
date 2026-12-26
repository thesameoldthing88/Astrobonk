//! THE WARDROBE's page: the twelve suits on their hooks, over the far wall of his cabin
//! (`crate::cabin`), and a sheet of paper that says what the one you are pointing at does.
//!
//! A suit is its patch. The ones he has not found are a ring of stitching with nobody in it,
//! and what it would take.
//!
//! What a click does is `menus::char_select_input`; who the mannequin is wearing follows
//! [`WardrobeFocus`], which is worked out here.

use super::finger::{Finger, First};
use super::front::{chalk, hosting_slip, page};
use super::kit::{column, row, say, Kit, Motion, Nest, Script, Tape, Tip, CREAM, FADED, INK, LEAF, SHEET_PAD};
use super::menus::{BackBtn, CoopNote, MenuRoot, Selected, SuitCard, WearBtn};
use super::patches::{Patch, Sign};
use super::scraps::Scraps;
use super::FitToScreen;
use crate::cabin::Cabin;
use crate::content::characters::{Passive, SuitKind};
use crate::content::journey::{self, Part};
use crate::input::Act;
use crate::net::NetRole;
use crate::parts;
use crate::run::{daily_name, daily_seed, today};
use crate::save::MetaSave;
use crate::stats::StatKind;
use crate::suits::WardrobeFocus;
use crate::worn::{Shine, Worn};
use bevy::prelude::*;
use bevy::text::LineHeight;

/// The page is this wide: he has the rest.
const WIDE: f32 = 716.0;
/// A hook's share of the board, and the patch on it.
const PEG: Vec2 = Vec2::new(166.0, 124.0);
const PATCH: f32 = 80.0;
/// ...and of what he wears whatever the suit.
const PART: f32 = 54.0;
/// The room for a sentence beside a patch on the sheet.
const HALF: f32 = 226.0;
const DUSK: Color = super::kit::hex(0x0E0E26);

/// What on the sheet is about the suit in focus.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Fact {
    Name,
    Origin,
    Desc,
    Weapon,
    WeaponDesc,
    Passive,
}
/// And which pictures are.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Sample {
    Weapon,
    Passive,
}

/// The light on the hook of whoever he is trying on.
#[derive(Component)]
pub struct Spotlit(SuitKind);

/// The two halves of the sheet: what it does, or what it would take.
#[derive(Component, Clone, Copy, PartialEq)]
pub struct Half {
    known: bool,
}

fn passive_patch(p: Passive) -> Patch {
    Patch::Stat(match p {
        Passive::DamageMult(_) => StatKind::Damage,
        Passive::AttackSpeed(_) | Passive::SlideFrenzy { .. } => StatKind::AttackSpeed,
        Passive::CritPerLevel(_) | Passive::CritChance(_) => StatKind::CritChance,
        Passive::ExtraJumps(_) => StatKind::ExtraJumps,
        Passive::GoldGain(_) => StatKind::GoldGain,
        Passive::MoveSpeed(_) => StatKind::MoveSpeed,
        Passive::MaxHp(_) => StatKind::MaxHp,
        Passive::Luck(_) => StatKind::Luck,
        Passive::Size(_) => StatKind::Size,
    })
}

/// A line of the sheet for whoever is in focus.
fn fact(which: Fact, f: WardrobeFocus) -> String {
    let d = f.suit.def();
    match which {
        Fact::Name if f.unlocked => format!("{} SUIT", d.name),
        Fact::Name => "???".into(),
        Fact::Origin if f.unlocked => d.origin.into(),
        Fact::Origin => "A suit still in the dark".into(),
        Fact::Desc if f.unlocked => d.desc.into(),
        Fact::Desc => format!("To unlock: {}", d.unlock_desc),
        Fact::Weapon => d.weapon.def().name.into(),
        Fact::WeaponDesc => d.weapon.def().desc.into(),
        Fact::Passive => super::kit::whole(d.passive_desc),
    }
}

fn sample(which: Sample, f: WardrobeFocus) -> Patch {
    let d = f.suit.def();
    match which {
        Sample::Weapon => Patch::Weapon(d.weapon),
        Sample::Passive => passive_patch(d.passive),
    }
}

/// The same as it is set: broken into lines, and how wide they are.
fn set(kit: &Kit, which: Fact, f: WardrobeFocus) -> (String, Val) {
    let words = fact(which, f);
    match which {
        Fact::Desc => kit.typeset(Script::Hand, &words, 21.0, 334.0),
        Fact::WeaponDesc => kit.typeset(Script::Text, &words, 13.0, HALF),
        Fact::Passive => kit.typeset(Script::Text, &words, 15.0, HALF),
        _ => (words, Val::Auto),
    }
}

/// How big a name may be to stay on its line.
fn name_size(kit: &Kit, words: &str) -> f32 {
    (29.0f32).min(29.0 * 330.0 / kit.measure(Script::Display, words, 29.0).max(1.0))
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_char_select(
    mut commands: Commands,
    save: Res<MetaSave>,
    selected: Res<Selected>,
    role: Res<NetRole>,
    note: Res<CoopNote>,
    kit: Res<Kit>,
    scraps: Res<Scraps>,
    cabin: Res<Cabin>,
    mut focus: ResMut<WardrobeFocus>,
) {
    *focus = WardrobeFocus { suit: selected.character, unlocked: save.unlocked_suits.contains(&selected.character) };
    crate::cabin::open(&mut commands, &cabin);
    let focus = *focus;
    commands
        .spawn((MenuRoot, Node { justify_content: JustifyContent::FlexEnd, align_items: AlignItems::Center, padding: UiRect { left: Val::Px(8.0), right: Val::Px(22.0), top: Val::Px(8.0), bottom: Val::Px(8.0) }, ..page() }))
        .with_children(|p| {
            // the far end of the cabin is dark, which is as well, with all that to read there
            let dusk = |at: f32, a: f32| ColorStop::new(DUSK.with_alpha(a), Val::Percent(at));
            p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), top: Val::Px(0.0), bottom: Val::Px(0.0), ..default() }, BackgroundGradient::from(LinearGradient::to_right(vec![dusk(36.0, 0.0), dusk(47.0, 0.62), dusk(58.0, 0.90), dusk(100.0, 0.95)]))));
            hosting_slip(p, &kit, &role, &note, UiRect { left: Val::Px(18.0), top: Val::Px(16.0), ..UiRect::AUTO });
            p.spawn((FitToScreen::Menu, super::Taken, Visibility::Hidden, Node { width: Val::Px(WIDE), align_items: AlignItems::Stretch, flex_shrink: 0.0, ..column(9.0) })).with_children(|p| {
                p.spawn(Node { align_items: AlignItems::Center, ..row(16.0) }).with_children(|p| {
                    kit.tape(p, Tape::Mint, "WARDROBE", 28.0, -0.022);
                    // (what he is dressing for, if it is not the usual)
                    let words = if *role == NetRole::Client {
                        "somebody else is driving. dress nicely."
                    } else if selected.daily {
                        kit.tape(p, Tape::Pink, format!("DAILY {}", daily_name(daily_seed(today()))), 18.0, 0.018);
                        "most silver wins. dress for that."
                    } else {
                        "he will not mind which. he only looks at my face."
                    };
                    p.spawn((chalk(&kit, words, 19.0), Motion::from(Vec2::new(40.0, 0.0), 0.06)));
                });
                board(p, &kit, &scraps, &save, &selected);
                sheet(p, &kit, &scraps, focus);
                // (both at this end: the radio has the middle of the foot of the screen)
                p.spawn(Node { justify_content: JustifyContent::FlexEnd, align_items: AlignItems::Center, ..row(18.0) }).with_children(|p| {
                    brought(p, &kit, &save);
                    p.spawn(Node { flex_grow: 1.0, ..default() });
                    kit.button(p, Tape::Ink, Some(Act::Back), "BACK", 19.0).insert(BackBtn);
                    let go = if selected.daily { "WEAR IT, AND GO" } else { "WEAR IT" };
                    kit.button_with(p, Tape::Gold, Some(Act::Big), go, 25.0, |p| {
                        // (over a suit he has not come by yet there is another strip stuck on it)
                        let over = Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, display: if focus.unlocked { Display::None } else { Display::Flex }, ..row(9.0) };
                        p.spawn((Half { known: false }, over, kit.strip(Tape::Ink))).with_children(|p| {
                            p.spawn((kit.patch_image(Patch::Sign(Sign::Lock)), Node { width: Val::Px(26.0), height: Val::Px(26.0), margin: UiRect::vertical(Val::Px(-4.0)), flex_shrink: 0.0, ..default() }));
                            p.spawn(kit.punched(Tape::Ink, "LOCKED", 23.0));
                        });
                    })
                    .insert(WearBtn);
                });
            });
        });
}

fn board(p: &mut Nest, kit: &Kit, scraps: &Scraps, save: &MetaSave, selected: &Selected) {
    p.spawn((kit.slate(Node { padding: UiRect { left: Val::Px(20.0), right: Val::Px(22.0), top: Val::Px(10.0), bottom: Val::Px(12.0) }, flex_wrap: FlexWrap::Wrap, flex_shrink: 0.0, ..default() }), Motion::from(Vec2::new(760.0, 0.0), 0.0))).with_children(|p| {
        for (i, k) in SuitKind::ALL.into_iter().enumerate() {
            peg(p, kit, scraps, k, save.unlocked_suits.contains(&k), selected.character == k, i);
        }
    });
}

/// One suit on its hook. Every one of them can be pointed at (the mannequin tries it on); only
/// an unlocked one can be worn.
fn peg(p: &mut Nest, kit: &Kit, scraps: &Scraps, k: SuitKind, unlocked: bool, worn: bool, i: usize) {
    let d = k.def();
    let late = 0.10 + 0.022 * i as f32;
    // (no two hang the same)
    let tilt = 0.07 * ((i * 7 + 3) as f32).sin();
    p.spawn((SuitCard(k, unlocked), Button, super::kit::Tactile, Node { width: Val::Px(PEG.x), height: Val::Px(PEG.y), justify_content: JustifyContent::FlexEnd, align_items: AlignItems::Center, ..column(0.0) })).with_children(|p| {
        let mid = PEG.x * 0.5;
        const HALO: f32 = 150.0;
        p.spawn((Spotlit(k), Visibility::Hidden, Node { position_type: PositionType::Absolute, left: Val::Px(mid - HALO * 0.5), top: Val::Px(9.0 + (PATCH - HALO) * 0.5), width: Val::Px(HALO), height: Val::Px(HALO), ..default() }, kit.picture(&kit.glow, super::kit::GOLD.with_alpha(0.62)), Motion::default().throbbing(0.05, 0.5)));
        // the hook stays where it is
        p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(mid - 14.0), top: Val::Px(-2.0), width: Val::Px(28.0), height: Val::Px(28.0), ..default() }, kit.picture(&scraps.hook, Color::WHITE), ZIndex(1)));
        p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(mid - PATCH * 0.5), top: Val::Px(9.0), width: Val::Px(PATCH), height: Val::Px(PATCH), ..default() }, Motion::slap(tilt, late).rising(4.0))).with_children(|p| {
            let full = Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() };
            if unlocked {
                // (a helmet has no rope round it, and is no smaller for that)
                p.spawn((Node { left: Val::Percent(-11.0), top: Val::Percent(-7.0), width: Val::Percent(122.0), height: Val::Percent(122.0), ..full }, kit.patch_image(Patch::Head(k))));
            } else {
                // nobody in it yet
                p.spawn((full.clone(), kit.patch_image(Patch::Sign(Sign::Hoop)), BackgroundColor(Color::NONE)));
                let mut ghost = kit.patch_image(Patch::Head(k));
                ghost.color = Color::srgba(0.02, 0.02, 0.09, 0.62);
                p.spawn((Node { position_type: PositionType::Absolute, left: Val::Percent(17.0), top: Val::Percent(17.0), width: Val::Percent(66.0), height: Val::Percent(66.0), ..default() }, ghost));
                p.spawn((Node { position_type: PositionType::Absolute, right: Val::Px(-7.0), top: Val::Px(-1.0), width: Val::Px(30.0), height: Val::Px(30.0), ..default() }, kit.patch_image(Patch::Sign(Sign::Lock))));
            }
        }).insert(ZIndex(0));
        if unlocked {
            let size = (13.5f32).min(13.5 * 130.0 / kit.measure(Script::Label, d.name, 13.5).max(1.0));
            kit.tape(p, if worn { Tape::Gold } else { Tape::Cream }, d.name, size, -tilt * 0.4).insert(Node { padding: UiRect { left: Val::Px(9.0), right: Val::Px(9.0), top: Val::Px(2.0), bottom: Val::Px(4.0) }, margin: UiRect::bottom(Val::Px(4.0)), ..default() });
        } else {
            p.spawn((Node { height: Val::Px(29.0), width: Val::Px(PEG.x - 18.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },)).with_children(|p| {
                let wide = kit.snug(Script::Hand, d.unlock_desc, 15.0, PEG.x - 18.0);
                p.spawn((Text::new(d.unlock_desc), kit.font(&kit.hand, 15.0), TextColor(CREAM.with_alpha(0.86)), TextLayout::new_with_justify(Justify::Center), LineHeight::RelativeToFont(0.95), Node { max_width: Val::Px(wide), ..default() }));
            });
        }
    });
}

/// What is written on the label of something he has brought back.
pub(super) fn label(part: Part, s: Shine) -> Tip {
    Tip { head: parts::name(part).into(), body: parts::does(part, s), aside: parts::aside(s).into() }
}

/// What he wears whatever suit it is: the five things he has brought back, in the order he comes by them,
/// and where the others are to be had. (None of it before there is one.)
fn brought(p: &mut Nest, kit: &Kit, save: &MetaSave) {
    let has = Worn::of(save, SuitKind::Buzz).parts;
    if parts::ALL.into_iter().all(|k| has.shine(k).is_none()) {
        return;
    }
    p.spawn((Node { align_items: AlignItems::Center, ..row(5.0) }, Motion::from(Vec2::new(0.0, 160.0), 0.16))).with_children(|p| {
        for (i, (world, fight)) in journey::fights().enumerate() {
            let part = fight.part;
            let (patch, tip) = match has.shine(part) {
                Some(s) => (Patch::Part(part, s), label(part, s)),
                None => {
                    let body = if save.is_open(world) { format!("Whoever waits on {} is still wearing it.", world.def().name) } else { "Further along.".into() };
                    (Patch::Sign(Sign::Hoop), Tip { head: "???".into(), body, aside: "there is a hook free.  M.".into() })
                }
            };
            p.spawn((kit.patch(patch, PART), tip, Motion::slap(0.05 * ((i * 5 + 2) as f32).sin(), 0.20 + 0.03 * i as f32)));
        }
    });
}

/// What it is, what it brings and what it is good at.
fn sheet(p: &mut Nest, kit: &Kit, scraps: &Scraps, f: WardrobeFocus) {
    p.spawn((kit.paper(Node { height: Val::Px(154.0), padding: SHEET_PAD, align_items: AlignItems::Stretch, flex_shrink: 0.0, ..row(18.0) }), Motion::from(Vec2::new(0.0, 300.0), 0.05).leaning(0.004))).with_children(|p| {
        p.spawn(Node { width: Val::Px(334.0), align_items: AlignItems::FlexStart, justify_content: JustifyContent::Center, flex_shrink: 0.0, ..column(2.0) }).with_children(|p| {
            let name = fact(Fact::Name, f);
            p.spawn((Fact::Name, Text::new(name.clone()), kit.font(&kit.display, name_size(kit, &name)), TextColor(INK), TextLayout::new_with_no_wrap()));
            p.spawn((Fact::Origin, kit.print(fact(Fact::Origin, f), 14.0, FADED)));
            let (desc, wide) = set(kit, Fact::Desc, f);
            p.spawn((Fact::Desc, Node { max_width: wide, ..default() }, kit.scrawl(desc, 21.0), LineHeight::RelativeToFont(1.0)));
        });
        // a fold down the middle of the page
        p.spawn((Node { width: Val::Px(2.0), flex_shrink: 0.0, ..default() }, BackgroundColor(INK.with_alpha(0.10))));
        for known in [true, false] {
            p.spawn((Half { known }, Node { flex_grow: 1.0, flex_basis: Val::Px(0.0), align_items: AlignItems::Stretch, justify_content: JustifyContent::Center, display: if known == f.unlocked { Display::Flex } else { Display::None }, ..column(8.0) })).with_children(|p| {
                if known {
                    line(p, kit, f, Sample::Weapon, Some(Fact::Weapon), Fact::WeaponDesc);
                    line(p, kit, f, Sample::Passive, None, Fact::Passive);
                } else {
                    p.spawn(Node { justify_content: JustifyContent::Center, ..row(12.0) }).with_children(|p| {
                        p.spawn(kit.patch(Patch::Sign(Sign::Lock), 62.0));
                        p.spawn(kit.scrawl("it is out there.\nso am I.", 21.0));
                        p.spawn((Node { width: Val::Px(54.0), height: Val::Px(36.0), ..default() }, kit.picture(&scraps.arrow, super::kit::PEN), UiTransform { scale: Vec2::new(-1.0, 1.0), ..default() }));
                    });
                }
            });
        }
    });
}

fn line(p: &mut Nest, kit: &Kit, f: WardrobeFocus, which: Sample, head: Option<Fact>, body: Fact) {
    p.spawn(Node { align_items: AlignItems::Center, ..row(11.0) }).with_children(|p| {
        p.spawn((which, kit.patch(sample(which, f), 56.0)));
        p.spawn(Node { flex_shrink: 1.0, flex_grow: 1.0, flex_basis: Val::Px(0.0), align_items: AlignItems::FlexStart, ..column(0.0) }).with_children(|p| {
            let (words, wide) = set(kit, body, f);
            let node = Node { max_width: wide, ..default() };
            match head {
                Some(h) => {
                    p.spawn((h, Text::new(fact(h, f)), kit.font(&kit.display, 17.0), TextColor(INK), TextLayout::new_with_no_wrap()));
                    p.spawn((body, node, kit.print(words, 13.0, FADED), LineHeight::RelativeToFont(1.08)));
                }
                // the passive is a sentence already, and it is what he picks a suit for
                None => {
                    p.spawn((body, node, kit.print(words, 15.0, LEAF), LineHeight::RelativeToFont(1.08)));
                }
            }
        });
    });
}

/// Point him, and the sheet, at the last patch the pointer was on, or the finger.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn wardrobe_focus(
    mut commands: Commands,
    finger: Res<Finger>,
    cards: Query<(Entity, &Interaction, &SuitCard)>,
    kit: Res<Kit>,
    mut focus: ResMut<WardrobeFocus>,
    mut facts: Query<(&Fact, &mut Text, &mut TextFont, &mut Node), Without<Half>>,
    mut samples: Query<(&Sample, &mut ImageNode)>,
    mut halves: Query<(&Half, &mut Node), Without<Fact>>,
    mut lights: Query<(&Spotlit, &mut Visibility)>,
    mut pointer: MessageReader<CursorMoved>,
    mut last: Local<Option<SuitKind>>,
) {
    // the patch he has just come to. (Not one that has turned up under a pointer nobody moves,
    // when he came in here by ENTER: he would leave in a suit he never looked at.)
    let moved = pointer.read().count() > 0 || finger.is_out();
    let under = cards.iter().find(|(_, i, _)| **i != Interaction::None);
    let at = under.map(|(.., c)| c.0);
    let pressed = under.is_some_and(|(_, i, _)| *i == Interaction::Pressed);
    if let Some((.., c)) = under.filter(|_| pressed || (moved && at != *last)) {
        focus.set_if_neq(WardrobeFocus { suit: c.0, unlocked: c.1 });
    }
    if moved || at.is_none() {
        *last = at;
    }
    if !focus.is_changed() {
        return;
    }
    let want = *focus;
    // (the light on its hook says so already: the first arrow goes on from there)
    for (e, _, c) in &cards {
        if c.0 == want.suit {
            commands.entity(e).try_insert(First { shown: true });
        } else {
            commands.entity(e).try_remove::<First>();
        }
    }
    for (l, mut v) in &mut lights {
        v.set_if_neq(if l.0 == want.suit { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (which, mut text, mut font, mut node) in &mut facts {
        let (s, wide) = set(&kit, *which, want);
        if *which == Fact::Name {
            let size = name_size(&kit, &s);
            if font.font_size != size {
                font.font_size = size;
            }
        }
        if node.max_width != wide {
            node.max_width = wide;
        }
        say(&mut text, s);
    }
    for (which, mut image) in &mut samples {
        *image = kit.patch_image(sample(*which, want));
    }
    for (half, mut node) in &mut halves {
        let d = if half.known == want.unlocked { Display::Flex } else { Display::None };
        if node.display != d {
            node.display = d;
        }
    }
}
