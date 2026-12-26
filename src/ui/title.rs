//! THE FRONT PAGE: what is stuck on the glass in front of the diorama (`crate::title`). The name,
//! one big button, everything else on label tape down the side, and in the corner the television
//! with the only channel he gets.
//!
//! What the buttons do is `menus::main_menu_input`; the address is typed in
//! `menus::join_addr_input`.

use super::finger::{Finger, First, LedFrom, Spot};
use super::front::{chalk, figures, page, parts, prize, slip_words, SLIP};
use super::kit::{column, commas, row, say, ButtonWords, Feel, Kit, Motion, Nest, Script, Sticker, Tactile, Tape, TapeStrip, Tip, CREAM, FADED, INK, LEAF, SHEET_PAD, VIOLET};
use super::logo::{logo, Cuttings, SETTLED};
use super::menus::{About, CoopNote, CoopNoteText, JoinAddr, JoinAddrText, JoinOpen, JoinPanel, MenuBtn, MenuRoot, MenuTab, Selected, SidePanel};
use super::patches::{Patch, Sign};
use super::scraps::Scraps;
use super::{menu_column, wheel_scroll_list, FitToScreen, Taken};
use crate::content::characters::PROTAGONIST;
use crate::content::quests::{QuestKind, Reward};
use crate::input::Act;
use crate::net::NetRole;
use crate::save::MetaSave;
use crate::turtle::tube::{television, Cabinet};
use bevy::prelude::*;

/// How wide the television is, and the checklist beside it.
const SET: f32 = 336.0;
const LIST: f32 = 416.0;

#[allow(clippy::too_many_arguments)]
pub fn spawn_main_menu(mut commands: Commands, save: Res<MetaSave>, kit: Res<Kit>, cut: Res<Cuttings>, cabinet: Res<Cabinet>, mut been: Local<bool>) {
    // the first time, the name comes down before anything else is there to look at
    let fresh = !std::mem::replace(&mut *been, true);
    let late = if fresh { SETTLED - 0.45 } else { 0.0 };
    commands.spawn((MenuRoot, Node { align_items: AlignItems::Center, padding: UiRect { left: Val::Px(40.0), right: Val::Px(8.0), top: Val::Px(8.0), bottom: Val::Px(8.0) }, ..page() })).with_children(|p| {
        p.spawn((FitToScreen::Menu, Visibility::Hidden, Aside(Vec2::new(-920.0, 0.0)), Node { align_items: AlignItems::FlexStart, flex_shrink: 0.0, ..column(9.0) })).with_children(|p| {
            logo(p, &kit, &cut, fresh).insert(Taken);
            p.spawn((Taken, Node { margin: UiRect { left: Val::Px(30.0), top: Val::Px(-8.0), bottom: Val::Px(4.0), ..default() }, ..default() })).with_children(|p| {
                p.spawn((chalk(&kit, "one astronaut. one turtle. some distance between them.", 20.0), Motion::from(Vec2::new(-30.0, 0.0), late)));
            });
            labels(p, &kit, &save, late);
        });
        // ---- the corner
        p.spawn((Taken, Aside(Vec2::new(0.0, 440.0)), Node { position_type: PositionType::Absolute, right: Val::Px(16.0), bottom: Val::Px(6.0), ..default() }, Motion::from(Vec2::new(0.0, 440.0), late + 0.12))).with_children(|p| {
            television(p, &kit, &cabinet, SET, crate::turtle::signal(&save));
        });
        // (two units of a blend nobody will find: this page is first drawn behind the curtain, and
        // the first blend a graphics card is asked for takes it a moment, on whatever page it is)
        p.spawn((Node { position_type: PositionType::Absolute, right: Val::Px(120.0), bottom: Val::Px(60.0), width: Val::Px(2.0), height: Val::Px(2.0), ..default() }, super::kit::liquid(INK), ZIndex(-1)));
        // ---- his breath, when he has dropped off
        for i in 0..3 {
            p.spawn((
                Snore(i),
                Sticker::new("z", 21.0 + 7.0 * i as f32, CREAM),
                Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), ..default() },
                UiTransform::default(),
                Visibility::Hidden,
                Pickable::IGNORE,
            ));
        }
    });
}

/// Which way a piece of this page goes when he gets up.
#[derive(Component)]
pub(super) struct Aside(Vec2);

/// He gets up, and what was stuck on the glass comes off it: it leans back first, and then it goes, the
/// labels to the left and the television under the edge. After that there is nothing between him and the
/// stars. (`crate::title::flight`)
pub(super) fn make_way(mut commands: Commands, flight: Res<crate::title::Flight>, page: Query<Entity, With<MenuRoot>>, mut papers: Query<(&Aside, &mut UiTransform, Option<&mut Motion>)>) {
    const GONE: f32 = 0.52;
    let Some(t) = flight.since() else { return };
    if t > GONE {
        for e in &page {
            commands.entity(e).despawn();
        }
        return;
    }
    let u = t / GONE;
    let k = u * u * (2.7 * u - 1.7);
    for (way, mut tf, motion) in &mut papers {
        match motion {
            Some(mut m) => m.nudge = way.0 * k,
            None => tf.translation = Val2::px(way.0.x * k, way.0.y * k),
        }
    }
}

/// The picture on the big button.
#[derive(Component)]
pub(super) struct ButtonPatch(Patch);

/// The one thing on a page that is not like the others: gold, and in the fat face.
pub fn big_button<'a>(p: &'a mut Nest, kit: &Kit, words: &str, patch: Patch, size: f32, key: Option<Act>) -> EntityCommands<'a> {
    let mut e = p.spawn((Button, Tactile, Node { flex_shrink: 0.0, ..default() }));
    e.with_children(|p| {
        p.spawn((
            TapeStrip(Tape::Gold),
            Node { padding: UiRect { left: Val::Px(size * 0.62), right: Val::Px(size * 0.42), top: Val::Px(size * 0.16), bottom: Val::Px(size * 0.26) }, ..row(size * 0.42) },
            kit.strip(Tape::Gold),
            Motion::default(),
        ))
        .with_children(|p| {
            if let Some(k) = key {
                kit.key(p, k, size * 0.40);
            }
            p.spawn((ButtonWords, Text::new(words), kit.font(&kit.display, size), TextColor(INK), TextLayout::new_with_no_wrap(), TextShadow { offset: Vec2::new(0.0, size * 0.045), color: Color::srgb(1.0, 0.88, 0.55) }));
            let wide = Val::Px(size * 1.24);
            p.spawn((ButtonPatch(patch), kit.patch_image(patch), Node { width: wide, height: wide, margin: UiRect::vertical(Val::Px(size * -0.14)), flex_shrink: 0.0, ..default() }));
        });
    });
    e
}

/// The last letter is heavy enough to be felt all over the page.
pub fn jolted(mut thud: MessageReader<super::logo::Thud>, mut strips: Query<&mut Motion, With<TapeStrip>>) {
    if thud.read().any(|t| t.last) {
        for mut m in &mut strips {
            m.punch(0.24);
        }
    }
}

/// What the big button says to somebody who has never been away, and to somebody who has.
const LAUNCH: &str = "LAUNCH";
const GET_UP: &str = "GET UP";

/// A line of the menu.
fn shelf(p: &mut Nest, tilt: f32, delay: f32, f: impl FnOnce(&mut Nest)) {
    p.spawn((Node { flex_shrink: 0.0, ..row(12.0) }, Motion::from(Vec2::new(-420.0, 0.0), delay).leaning(tilt))).with_children(f);
}

fn labels(p: &mut Nest, kit: &Kit, save: &MetaSave, late: f32) {
    // the one you came for; and beside it what he would otherwise walk to
    p.spawn(Node { margin: UiRect::vertical(Val::Px(3.0)), align_items: AlignItems::Center, ..row(20.0) }).with_children(|p| {
        p.spawn((Node::default(), Motion::from(Vec2::new(-460.0, 0.0), late).leaning(-0.030).throbbing(0.012, 0.55))).with_children(|p| {
            big_button(p, kit, if save.has_been_away() { GET_UP } else { LAUNCH }, Patch::Sign(Sign::Rocket), 54.0, None).insert((MenuBtn::Launch, First::default()));
        });
        p.spawn((Node { align_items: AlignItems::FlexStart, ..column(9.0) }, Motion::from(Vec2::new(-640.0, 0.0), late + 0.03).leaning(0.010))).with_children(|p| {
            if crate::camp::door::choice(save) {
                kit.button(p, Tape::Sky, None, "WHERE TO", 18.0).insert(MenuBtn::WhereTo);
            }
            kit.button(p, Tape::Mint, None, "WARDROBE", 18.0).insert(MenuBtn::Wardrobe);
        });
    });

    // the same tiny world for everyone today
    let day = crate::run::today();
    let name = crate::run::daily_name(crate::run::daily_seed(day));
    let (best, assisted) = if save.daily_day == day { (save.daily_best, save.daily_best_assisted) } else { (0, 0) };
    // (what it is, which its name does not say, and once there is one, his best in what it pays)
    let mut score = "same rock for everyone".to_string();
    if best > 0 {
        score += &format!("\nmy best: {} silver", commas(best as i64));
    }
    if assisted > 0 {
        // the assisted board only shows once it has a score: most players never see it
        score += &format!("\nwith help: {} silver", commas(assisted as i64));
    }
    shelf(p, 0.012, late + 0.05, |p| {
        kit.button(p, Tape::Pink, None, format!("DAILY {name}"), 20.0).insert(MenuBtn::Daily);
        p.spawn(chalk(kit, score, 18.0));
    });
    shelf(p, -0.010, late + 0.09, |p| {
        kit.button(p, Tape::Sky, None, "HOST CO-OP", 20.0).insert(MenuBtn::HostCoop);
        kit.button(p, Tape::Sky, None, "JOIN CO-OP", 20.0).insert(MenuBtn::JoinCoop);
        // what came of it. Beside, so that nothing jumps when it turns up; without it a failed
        // host (port already in use) or a bad address is completely silent. (It grows downwards: over
        // it stands what the DAILY is)
        p.spawn((Slip, Taken, kit.paper(Node { position_type: PositionType::Absolute, left: Val::Px(392.0), top: Val::Px(-8.0), width: Val::Px(SLIP), padding: SHEET_PAD, display: Display::None, ..column(2.0) }), Motion::pop(0.0).leaning(0.014))).with_children(|p| slip_words(p, kit, ""));
    });
    let done = QuestKind::ALL.iter().filter(|q| save.quests_done.contains(q)).count();
    shelf(p, 0.008, late + 0.13, |p| {
        kit.button_with(p, Tape::Violet, None, "TOMES", 20.0, |p| {
            p.spawn((kit.patch_image(Patch::Sign(Sign::Silver)), Node { width: Val::Px(26.0), height: Val::Px(26.0), margin: UiRect::vertical(Val::Px(-6.0)), flex_shrink: 0.0, ..default() }));
            p.spawn(kit.punched(Tape::Violet, commas(save.silver as i64), 18.0));
        })
        .insert(MenuBtn::Tomes);
        kit.button_with(p, Tape::Cream, None, "QUESTS", 20.0, |p| {
            p.spawn((Text::new(format!("{done}/{}", QuestKind::ALL.len())), kit.font(&kit.hand, 21.0), TextColor(LEAF)));
        })
        .insert(MenuBtn::Quests);
    });
    shelf(p, -0.012, late + 0.17, |p| {
        kit.button(p, Tape::Ink, None, "SETTINGS", 18.0).insert(MenuBtn::Settings);
        kit.button(p, Tape::Ink, None, "QUIT", 18.0).insert(MenuBtn::Quit);
        // (two players only meet if this is the same on both: it is what they read to each other)
        p.spawn(chalk(kit, format!("version {}", crate::net::version()), 15.0)).entry::<TextColor>().and_modify(|mut c| c.0 = CREAM.with_alpha(0.55));
    });
}

// ------------------------------------------------------------------ what came of it

/// The slip of paper beside the co-op labels.
#[derive(Component)]
pub(super) struct Slip;

#[allow(clippy::type_complexity)]
pub(super) fn slip(kit: Res<Kit>, note: Res<CoopNote>, open: Res<JoinOpen>, mut slips: Query<(&mut Node, &mut Motion), With<Slip>>, mut words: Query<(&CoopNoteText, &mut Text, &mut TextFont, &mut Node), Without<Slip>>) {
    let parts = parts(&note.words);
    let mut news = false;
    for (part, mut t, mut font, mut n) in &mut words {
        let want = &parts[part.0];
        if t.0 != *want {
            news = true;
            t.0 = want.clone();
            if part.0 == 1 {
                font.font_size = figures(&kit, want);
            }
        }
        let d = if want.is_empty() { Display::None } else { Display::Flex };
        if n.display != d {
            n.display = d;
        }
    }
    for (mut n, mut m) in &mut slips {
        if news {
            m.replay();
        }
        // (while an address is being typed it is said there instead)
        let d = if note.words.is_empty() || open.0 { Display::None } else { Display::Flex };
        if n.display != d {
            n.display = d;
        }
    }
}

/// The labels say what they would do now: in a session, the one you pressed ends it, and the other,
/// which could only have said no, is gone until then.
pub(super) fn in_session(
    (role, save): (Res<NetRole>, Res<MetaSave>),
    kit: Res<Kit>,
    selected: Res<Selected>,
    mut buttons: Query<(&MenuBtn, &Children, &mut Node)>,
    kids: Query<&Children>,
    mut words: Query<&mut Text, With<ButtonWords>>,
    mut patches: Query<(&mut ButtonPatch, &mut ImageNode)>,
) {
    let gets_up = *role == NetRole::Host || save.has_been_away();
    for (b, strip, mut node) in &mut buttons {
        let gone = matches!((b, *role), (MenuBtn::HostCoop | MenuBtn::WhereTo | MenuBtn::Wardrobe, NetRole::Client) | (MenuBtn::JoinCoop, NetRole::Host));
        let show = if gone { Display::None } else { Display::Flex };
        if node.display != show {
            node.display = show;
        }
        let want = match b {
            // (the host drives: what is left to him is what he does it in)
            MenuBtn::Launch if *role == NetRole::Client => "WARDROBE",
            MenuBtn::Launch if gets_up => GET_UP,
            MenuBtn::Launch => LAUNCH,
            MenuBtn::HostCoop if *role == NetRole::Host => "STOP HOSTING",
            MenuBtn::HostCoop => "HOST CO-OP",
            MenuBtn::JoinCoop if *role == NetRole::Client => "LEAVE SESSION",
            MenuBtn::JoinCoop => "JOIN CO-OP",
            _ => continue,
        };
        for e in strip.iter().flat_map(|s| kids.get(s).into_iter().flatten()) {
            if let Ok(mut t) = words.get_mut(*e) {
                if t.0 != want {
                    t.0 = want.into();
                }
            }
            if let Ok((mut shown, mut i)) = patches.get_mut(*e) {
                let want = if *role == NetRole::Client || gets_up { Patch::Head(selected.character) } else { Patch::Sign(Sign::Rocket) };
                if shown.0 != want {
                    shown.0 = want;
                    *i = kit.patch_image(want);
                }
            }
        }
    }
}

// ------------------------------------------------------------------ dozing

#[derive(Component)]
pub(super) struct Snore(usize);

pub(super) fn snore(
    time: Res<Time<Real>>,
    ui_scale: Res<UiScale>,
    him: Query<(&crate::title::Sitter, &GlobalTransform)>,
    eye: Query<(&Camera, &GlobalTransform), With<crate::title::MoonEye>>,
    mut zs: Query<(&Snore, &mut UiTransform, &mut Visibility)>,
) {
    let at = him.iter().next().zip(eye.iter().next()).and_then(|((him, tf), (cam, eye))| {
        let deep = ((him.mood.doze - 0.6) / 0.3).clamp(0.0, 1.0);
        (deep > 0.0).then_some(())?;
        let head = tf.transform_point(Vec3::new(-0.10, 0.92, -0.2));
        cam.world_to_viewport(eye, head).ok().map(|p| (p / ui_scale.0.max(0.01), deep))
    });
    for (z, mut tf, mut vis) in &mut zs {
        let Some((at, deep)) = at else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        vis.set_if_neq(Visibility::Inherited);
        // one after another, up and away
        let u = (time.elapsed_secs() * 0.34 + z.0 as f32 / 3.0).fract();
        let p = at + Vec2::new(6.0 + 30.0 * u + 7.0 * (u * 9.0).sin(), -8.0 - 78.0 * u);
        let big = deep * (u * 6.0).min(1.0) * ((1.0 - u) * 5.0).min(1.0) * (0.7 + 0.5 * u);
        *tf = UiTransform { translation: Val2::px(p.x, p.y), scale: Vec2::splat(big), rotation: Rot2::radians(0.16 * (u * 7.0).sin()) };
    }
}

// ------------------------------------------------------------------ the list

/// A sheet out of his flight manual with everything on it he means to get done, pinned up
/// beside the television for as long as the tab is open.
pub(super) fn checklist(
    mut commands: Commands,
    tab: Res<MenuTab>,
    save: Res<MetaSave>,
    kit: Res<Kit>,
    scraps: Res<Scraps>,
    page: Query<Entity, With<MenuRoot>>,
    up: Query<Entity, With<SidePanel>>,
    buttons: Query<(Entity, &MenuBtn)>,
    mut finger: ResMut<Finger>,
) {
    let want = *tab == MenuTab::Quests;
    if want != up.is_empty() {
        return;
    }
    for e in &up {
        commands.entity(e).despawn();
    }
    let Ok(page) = page.single() else { return };
    if !want {
        return;
    }
    let label = buttons.iter().find(|(_, b)| **b == MenuBtn::Quests).map(|(e, _)| e);
    let mut top = None;
    commands.entity(page).with_children(|p| {
        p.spawn((SidePanel, Node { position_type: PositionType::Absolute, right: Val::Px(SET + 24.0), top: Val::Px(26.0), bottom: Val::Px(8.0), align_items: AlignItems::FlexStart, ..row(0.0) })).with_children(|p| {
            p.spawn((FitToScreen::Menu, Node { width: Val::Px(LIST), max_height: Val::Percent(100.0), ..column(0.0) })).with_children(|p| {
                p.spawn((Taken, Aside(Vec2::new(0.0, -760.0)), kit.paper(Node { width: Val::Percent(100.0), min_height: Val::Px(150.0), flex_shrink: 1.0, padding: UiRect { left: Val::Px(20.0), right: Val::Px(22.0), top: Val::Px(24.0), bottom: Val::Px(20.0) }, align_items: AlignItems::Stretch, ..column(2.0) }), Motion::from(Vec2::new(0.0, -760.0), 0.0).leaning(0.008))).with_children(|p| {
                    // pinned, and labelled
                    p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), top: Val::Px(-15.0), justify_content: JustifyContent::Center, ..row(0.0) }).with_children(|p| {
                        kit.tape(p, Tape::Gold, "QUESTS", 21.0, -0.03);
                    });
                    p.spawn(Node { margin: UiRect { left: Val::Px(2.0), top: Val::Px(2.0), bottom: Val::Px(2.0), ..default() }, ..default() }).with_children(|p| {
                        p.spawn(kit.scrawl("things to see to before he asks where I have been", 17.0));
                    });
                    p.spawn((Node { flex_shrink: 1.0, min_height: Val::Px(0.0), overflow: Overflow::scroll_y(), align_items: AlignItems::Stretch, ..column(0.0) }, wheel_scroll_list())).with_children(|p| {
                        for q in QuestKind::ALL {
                            let mut row = quest(p, &kit, &scraps, &save, q);
                            if let Some(label) = label {
                                row.insert(LedFrom(label));
                            }
                            top = top.or(Some(row.id()));
                        }
                    });
                });
            });
        });
    });
    if let Some((label, top)) = label.zip(top) {
        finger.lead(label, top);
    }
}

/// A line of it. (The finger goes down the lines; what a pointer is shown is under the patch.)
fn quest<'a>(p: &'a mut Nest, kit: &Kit, scraps: &Scraps, save: &MetaSave, q: QuestKind) -> EntityCommands<'a> {
    let d = q.def();
    let done = save.quests_done.contains(&q);
    let mut row = p.spawn((Spot::default(), Node { height: Val::Px(33.5), flex_shrink: 0.0, border: UiRect::top(Val::Px(1.0)), ..row(10.0) }, BorderColor::all(INK.with_alpha(0.12))));
    row.with_children(|p| {
        p.spawn((Node { width: Val::Px(18.0), height: Val::Px(18.0), border: UiRect::all(Val::Px(2.0)), border_radius: BorderRadius::all(Val::Px(5.0)), flex_shrink: 0.0, ..default() }, BorderColor::all(INK))).with_children(|p| {
            if done {
                p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(-5.0), top: Val::Px(-13.0), width: Val::Px(31.0), height: Val::Px(31.0), ..default() }, kit.picture(&scraps.tick, LEAF)));
            }
        });
        let ink = if done { FADED } else { INK };
        p.spawn(Node { flex_grow: 1.0, flex_shrink: 1.0, min_width: Val::Px(0.0), align_items: AlignItems::FlexStart, ..column(-2.0) }).with_children(|p| {
            p.spawn((Text::new(d.name), kit.font(&kit.display, 15.0), TextColor(ink), TextLayout::new_with_no_wrap()));
            p.spawn((Text::new(d.desc), kit.font(&kit.text, 13.0), TextColor(FADED), TextLayout::new_with_no_wrap()));
        });
        // what it is worth, and how far along it is
        let r = d.prize();
        p.spawn(Node { flex_shrink: 0.0, align_items: AlignItems::FlexEnd, ..column(-1.0) }).with_children(|p| {
            p.spawn((kit.print(r.label(), 13.0, ink), TextLayout::new_with_no_wrap()));
            if let Some((a, b)) = save.quest_progress(q).filter(|(_, b)| !done && *b > 1) {
                p.spawn((kit.print(format!("{} of {}", commas(a as i64), commas(b as i64)), 13.0, FADED), TextLayout::new_with_no_wrap()));
            }
        });
        let all = d.rewards.iter().map(Reward::label).collect::<Vec<_>>().join(", ");
        let mut e = p.spawn((kit.patch(prize(r), 32.0), Tip { head: d.name.into(), body: all, aside: if done { "had it. spent it.".into() } else { String::new() } }));
        if done {
            e.entry::<ImageNode>().and_modify(|mut i| i.color = Color::srgba(1.0, 1.0, 1.0, 0.45));
        }
    });
    row
}

// ------------------------------------------------------------------ an address

/// What went wrong with the last one, on the card itself.
#[derive(Component)]
pub struct JoinSaid;
#[derive(Component)]
pub(super) struct Caret;

/// How large what is typed comes out: with a port behind it, small enough to stay on the strip.
fn punched(kit: &Kit, addr: &str) -> f32 {
    kit.fitting(Script::Label, addr, 40.0, 480.0)
}

/// Marked, as everywhere, is what goes when something is typed.
fn marked(addr: &JoinAddr) -> BackgroundColor {
    BackgroundColor(if addr.1 { VIOLET.with_alpha(0.55) } else { Color::NONE })
}

/// The card the address is typed on, or punched in with a pad (`dial.rs`). `menus::join_panel_sync`
/// puts it up and takes it down.
pub fn join_card(commands: &mut Commands, kit: &Kit, selected: &Selected, addr: &JoinAddr, on_pad: bool) {
    commands
        .spawn((
            JoinPanel,
            Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..page() },
            BackgroundColor(INK.with_alpha(0.62)),
            GlobalZIndex(30),
            // nothing on the menu underneath may take a click meant for this
            bevy::ui::FocusPolicy::Block,
            super::clicks::Opens,
            // (whatever takes us off the title takes it along: what puts it away only runs there)
            DespawnOnExit(crate::AppState::MainMenu),
        ))
        .with_children(|p| {
            p.spawn(menu_column()).with_children(|p| {
                p.spawn((Taken, kit.paper(Node { width: Val::Px(590.0), padding: UiRect { left: Val::Px(34.0), right: Val::Px(36.0), top: Val::Px(34.0), bottom: Val::Px(30.0) }, ..column(12.0) }), Motion::from(Vec2::new(0.0, 420.0), 0.0).leaning(-0.006))).with_children(|p| {
                    p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(26.0), top: Val::Px(-20.0), ..default() }).with_children(|p| {
                        kit.tape(p, Tape::Sky, "JOIN CO-OP", 26.0, -0.03);
                    });
                    let suit = selected.character.def();
                    p.spawn(Node { width: Val::Percent(100.0), ..row(14.0) }).with_children(|p| {
                        p.spawn(kit.patch(Patch::Head(selected.character), 84.0));
                        p.spawn(Node { align_items: AlignItems::FlexStart, ..column(1.0) }).with_children(|p| {
                            p.spawn((Text::new(format!("{PROTAGONIST}, in the {} suit", suit.name)), kit.font(&kit.display, 22.0), TextColor(INK)));
                            p.spawn(kit.print("Put in the address on the host's screen, or paste it.", 16.0, FADED));
                        });
                    });
                    p.spawn((Node { width: Val::Percent(100.0), height: Val::Px(74.0), justify_content: JustifyContent::Center, ..row(0.0) }, kit.strip(Tape::Ink), UiTransform::from_rotation(Rot2::radians(0.010)))).with_children(|p| {
                        p.spawn((JoinAddrText, kit.punched(Tape::Ink, addr.0.clone(), punched(kit, &addr.0)), marked(addr), Node { padding: UiRect::horizontal(Val::Px(5.0)), border_radius: BorderRadius::all(Val::Px(6.0)), ..default() }));
                        p.spawn((Caret, Node { width: Val::Px(4.0), height: Val::Px(38.0), border_radius: BorderRadius::all(Val::Px(2.0)), ..default() }, BackgroundColor(CREAM)));
                    });
                    p.spawn((JoinSaid, kit.print("", 15.0, INK), TextLayout::new_with_justify(Justify::Center), Node { display: Display::None, ..default() }));
                    super::dial::dial(p, kit, addr.0 != JoinAddr::default().0, on_pad);
                    p.spawn((kit.scrawl("you both have to be on the same Wi-Fi. a cable counts.", 19.0), TextLayout::new_with_no_wrap()));
                    p.spawn(Node { width: Val::Percent(100.0), margin: UiRect::top(Val::Px(4.0)), justify_content: JustifyContent::SpaceBetween, ..row(16.0) }).with_children(|p| {
                        kit.button(p, Tape::Ink, Some(Act::Back), "CANCEL", 18.0).insert(MenuBtn::JoinCancel);
                        kit.button(p, Tape::Mint, Some(Act::Big), "CONNECT", 23.0).insert((MenuBtn::JoinConfirm, First::default()));
                    });
                });
            });
        });
}

pub(super) fn caret(time: Res<Time<Real>>, feel: Res<Feel>, addr: Res<JoinAddr>, mut q: Query<&mut Visibility, With<Caret>>) {
    let on = !addr.1 && (!feel.flash || (time.elapsed_secs() * 1.7).fract() < 0.6);
    for mut v in &mut q {
        v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Keep the card in step with what has been typed and what came of it.
#[allow(clippy::type_complexity)]
pub fn join_said(kit: &Kit, addr: &JoinAddr, note: &CoopNote, addr_text: &mut Query<(&mut Text, &mut TextFont, &mut BackgroundColor), (With<JoinAddrText>, Without<JoinSaid>)>, said: &mut Query<(&mut Text, &mut Node), With<JoinSaid>>) {
    for (mut t, mut font, mut mark) in addr_text.iter_mut() {
        mark.set_if_neq(marked(addr));
        if t.0 != addr.0 {
            say(&mut t, &addr.0);
            font.font_size = punched(kit, &addr.0);
        }
    }
    let words = note.on(About::Joining);
    for (mut t, mut n) in said.iter_mut() {
        if t.0 != words {
            say(&mut t, words);
        }
        let d = if words.is_empty() { Display::None } else { Display::Flex };
        if n.display != d {
            n.display = d;
        }
    }
}
