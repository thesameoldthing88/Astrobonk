//! THE PAGE HANDS of the control panel (`console.rs`): everything a hand can do in this game, and
//! what does it, on the keys and on a pad. A line is picked, and then whatever is pressed next is
//! what does that: a key or a button of the mouse goes under KEYS, a button of a pad under PAD.
//! Whoever had it gets the old one (`input::Habits::give`), so nobody is ever left without.
//!
//! ESC leaves it as it was, and so does waiting: a man who has picked a line with a pad and has no
//! key in mind must not be stuck there. The button under the first list puts back what it was on the
//! first day; pressed again, it brings his own back.
//!
//! And the two sticks on the page FEEL ([`sticks`]): what a dead zone is cannot be said, only shown.

use super::caps;
use super::console;
use super::finger::First;
use super::kit::{column, hex, row, Kit, Motion, Nest, Tape, ButtonWords, CREAM, GOLD, INK, MINT, PINK};
use super::patches::Patch;
use super::settings::{SettingsOpen, SettingsTab};
use crate::audio::Desk;
use crate::input::{Act, Acts, Face, Stroke, TABLE};
use crate::messages::Sfx;
use crate::mixer::{Cmd, Cue};
use crate::save::MetaSave;
use bevy::prelude::*;
use std::collections::BTreeMap;

/// How long it waits for an answer.
const WAITS: f32 = 6.0;

/// How high a line is, and how wide what is on it.
const PITCH: f32 = 30.5;
const NAME: f32 = 106.0;
const KEYS: f32 = 134.0;
const PAD: f32 = 58.0;
const CAP: f32 = 13.0;

/// One line of the table, and whether it is one of the lighter ones.
#[derive(Component)]
pub struct Line(Act, bool);

/// What does it, on the keys or on a pad.
#[derive(Component)]
pub struct Slot {
    act: Act,
    pad: bool,
    /// The number of the caps it was filled for ([`Acts::version`]), and what was in it then.
    drawn: u32,
    says: Vec<Face>,
}

/// It lies over both of them while the line waits for a key; and the time that is left.
#[derive(Component)]
pub struct Asks(Act);
#[derive(Component)]
pub struct Fuse(Act);

#[derive(Component)]
pub struct PutBack;

type List = BTreeMap<String, Vec<String>>;

/// The line that is waiting for a key, and what has come of the last one.
#[derive(Resource, Default, PartialEq)]
pub struct Asking {
    line: Option<(Act, f32)>,
    pub said: String,
    /// What he had made of it, before he put it all back.
    mine: Option<(List, List)>,
}

impl Asking {
    pub fn is_waiting(&self) -> bool {
        self.line.is_some()
    }
}

/// The two lists: what he does on a planet, and what he does on a page.
pub fn page(p: &mut Nest, kit: &Kit) {
    p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::FlexStart, margin: UiRect::left(Val::Px(2.0)), ..row(12.0) }).with_children(|p| {
        for (i, (title, ground)) in [("ON THE GROUND", true), ("ON A PAGE", false)].into_iter().enumerate() {
            p.spawn(column(0.0)).with_children(|p| {
                p.spawn(Node { height: Val::Px(30.0), margin: UiRect::bottom(Val::Px(3.0)), padding: UiRect::horizontal(Val::Px(5.0)), ..row(6.0) }).with_children(|p| {
                    p.spawn(Node { width: Val::Px(NAME), flex_shrink: 0.0, overflow: Overflow::visible(), ..default() }).with_children(|p| {
                        kit.tape(p, if ground { Tape::Gold } else { Tape::Violet }, title, 14.5, 0.02 - 0.035 * i as f32);
                    });
                    for (wide, words) in [(KEYS, "keys"), (PAD, "pad")] {
                        p.spawn((Node { width: Val::Px(wide), justify_content: JustifyContent::Center, flex_shrink: 0.0, ..default() },)).with_children(|p| {
                            p.spawn((Text::new(words), kit.font(&kit.hand, 18.0), TextColor(CREAM.with_alpha(0.85))));
                        });
                    }
                });
                for (n, r) in TABLE.iter().filter(|r| !r.label.is_empty() && r.is_on_the_ground() == ground).enumerate() {
                    line(p, kit, r.act, n % 2 == 0, i == 0 && n == 0);
                }
                if ground {
                    p.spawn(Node { height: Val::Px(PITCH + 6.0), align_items: AlignItems::FlexEnd, padding: UiRect::left(Val::Px(3.0)), ..default() }).with_children(|p| {
                        kit.button(p, Tape::Cream, None, "PUT IT ALL BACK", 13.5).insert(PutBack);
                    });
                }
            });
        }
    });
}

fn line(p: &mut Nest, kit: &Kit, act: Act, even: bool, first: bool) {
    let mut e = p.spawn((
        Line(act, even),
        Button,
        Node { height: Val::Px(PITCH), padding: UiRect::horizontal(Val::Px(5.0)), border_radius: BorderRadius::all(Val::Px(8.0)), ..row(6.0) },
        BackgroundColor(rest(even)),
    ));
    if first {
        e.insert(First::default());
    }
    e.with_children(|p| {
        p.spawn(Node { width: Val::Px(NAME), flex_shrink: 0.0, ..default() }).with_children(|p| {
            p.spawn((Text::new(act.label()), kit.font(&kit.label, kit.fitting(super::kit::Script::Label, act.label(), 15.0, NAME)), TextColor(CREAM), TextLayout::new_with_no_wrap()));
        });
        for (pad, wide) in [(false, KEYS), (true, PAD)] {
            p.spawn((
                Slot { act, pad, drawn: 0, says: Vec::new() },
                Node { width: Val::Px(wide), height: Val::Px(PITCH - 4.0), justify_content: JustifyContent::Center, flex_shrink: 0.0, border_radius: BorderRadius::all(Val::Px(7.0)), ..row(3.0) },
                BackgroundColor(hex(0x11112A)),
            ));
        }
        p.spawn((
            Asks(act),
            Node { display: Display::None, position_type: PositionType::Absolute, left: Val::Px(NAME + 11.0), top: Val::Px(1.0), width: Val::Px(KEYS + PAD + 6.0), height: Val::Px(PITCH - 2.0), justify_content: JustifyContent::Center, border_radius: BorderRadius::all(Val::Px(8.0)), overflow: Overflow::clip(), ..row(0.0) },
            BackgroundColor(GOLD),
            Motion::default(),
        ))
        .with_children(|p| {
            p.spawn((
                Fuse(act),
                UiTransform::default(),
                Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
                BackgroundColor(Color::WHITE.with_alpha(0.42)),
            ));
            p.spawn((Text::new("PRESS SOMETHING"), kit.font(&kit.label, 15.0), TextColor(INK), TextLayout::new_with_no_wrap()));
        });
    });
}

/// Every other line is a shade darker, or an eye that goes across lands on the wrong one.
fn rest(even: bool) -> Color {
    if even { CREAM.with_alpha(0.045) } else { Color::NONE }
}

/// A line is picked; and then the next thing pressed is what does it.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn ask(
    time: Res<Time<Real>>,
    (open, tab): (Res<SettingsOpen>, Res<SettingsTab>),
    mut acts: ResMut<Acts>,
    mut asking: ResMut<Asking>,
    mut save: ResMut<MetaSave>,
    desk: Res<Desk>,
    lines: Query<(Ref<Interaction>, &Line)>,
    back: Query<&Interaction, (Changed<Interaction>, With<PutBack>)>,
    mut over: Query<(&Asks, &mut Node, &mut Motion)>,
    mut fuses: Query<(&Fuse, &mut UiTransform)>,
) {
    if !open.0 || *tab != SettingsTab::Hands {
        if asking.is_waiting() {
            acts.stop_listening();
        }
        asking.set_if_neq(Asking::default());
        return;
    }
    let say = |s: Sfx| desk.say(Cmd::Play(Cue::new(s)));
    let mut picked = lines.iter().find(|(i, _)| i.is_changed() && **i == Interaction::Pressed).map(|(_, l)| l.0);
    let mut hop = None;

    if let Some((act, since)) = asking.line {
        // (a frame that hangs is not him thinking about it)
        let since = since + time.delta_secs().min(0.1);
        asking.line = (since < WAITS).then_some((act, since));
        if let Some(s) = acts.hear() {
            let over_it = lines.iter().any(|(i, l)| l.0 == act && *i != Interaction::None);
            if s == Stroke::LEFT_CLICK && !(over_it && act.row().is_on_the_ground()) {
                // (somewhere else: he has changed his mind; and on a page a click stays a click)
                asking.line = None;
                picked = picked.filter(|p| *p != act);
            } else if s.is_the_way_out(act) {
                asking.line = None;
            } else {
                picked = None;
                match save.hands.give(act, s) {
                    Ok(who) => {
                        asking.said = who.map_or(String::new(), |w| format!("{} and {} have changed places.", act.label(), w.label()));
                        (asking.line, asking.mine) = (None, None);
                        save.save();
                        say(Sfx::Stamp);
                    }
                    Err(why) => {
                        asking.said = why.because(s).into();
                        asking.line = Some((act, 0.0));
                        hop = Some(act);
                        say(Sfx::Deny);
                    }
                }
            }
        }
        if asking.line.is_none() {
            acts.stop_listening();
        }
    }
    if let Some(act) = picked {
        acts.listen();
        asking.line = Some((act, 0.0));
        asking.said = "ESC leaves it as it is, and so does waiting.".into();
        say(Sfx::Click);
    } else if asking.line.is_none() && asking.said.starts_with("ESC") {
        asking.said.clear();
    }

    if back.iter().any(|i| *i == Interaction::Pressed) {
        say(Sfx::Click);
        if let Some((keys, pad)) = asking.mine.take() {
            (save.hands.keys, save.hands.pad) = (keys, pad);
            asking.said = "Yours again.".into();
        } else if save.hands.is_as_bought() {
            asking.said = "Nothing has been changed yet.".into();
        } else {
            asking.mine = Some((std::mem::take(&mut save.hands.keys), std::mem::take(&mut save.hands.pad)));
            asking.said = "As it was on the first day. Yours is still here, if you want it back.".into();
        }
        save.save();
    }

    let waiting = asking.line;
    for (a, mut node, mut m) in &mut over {
        let on = waiting.is_some_and(|(act, _)| act == a.0);
        let want = if on { Display::Flex } else { Display::None };
        if node.display != want {
            node.display = want;
            if on {
                m.punch(0.5);
            }
        } else if hop == Some(a.0) {
            m.punch(1.0);
        }
    }
    if let Some((act, since)) = waiting {
        for (_, mut tf) in fuses.iter_mut().filter(|(f, _)| f.0 == act) {
            let left = 1.0 - since / WAITS;
            tf.scale = Vec2::new(left, 1.0);
            tf.translation = Val2::percent(-50.0 * (1.0 - left), 0.0);
        }
    }
}

/// What does what, as it is now; and which line is meant. (Before the page is laid out.)
#[allow(clippy::type_complexity)]
pub fn fill(
    mut commands: Commands,
    kit: Res<Kit>,
    acts: Res<Acts>,
    asking: Res<Asking>,
    mut slots: Query<(Entity, &mut Slot)>,
    mut lines: Query<(Ref<Interaction>, &Line, &mut BackgroundColor)>,
    mut words: Query<(&mut Text, &ChildOf), With<ButtonWords>>,
    (strips, back): (Query<&ChildOf>, Query<(), With<PutBack>>),
) {
    for (e, mut s) in &mut slots {
        if s.drawn == acts.version() {
            continue;
        }
        let first = s.drawn == 0;
        s.drawn = acts.version();
        let list = if s.pad { acts.map().buttons(s.act) } else { acts.map().keys(s.act) };
        let mut faces: Vec<Face> = list.iter().map(|s| acts.face_of(*s)).collect();
        if let (true, Act::Walk(_)) = (s.pad, s.act) {
            faces.insert(0, acts.stick_that_walks());
        }
        if !first && faces == s.says {
            continue;
        }
        let act = s.act;
        commands.entity(e).despawn_related::<Children>().with_children(|p| {
            for f in &faces {
                let mut m = Motion::default();
                if !first {
                    m.punch(1.0);
                }
                caps::cap(p, &kit, f, CAP, m);
            }
            if faces.is_empty() && matches!(act, Act::Card(_)) {
                // (the hand lies on it, and YES takes it)
                p.spawn(kit.patch(Patch::Glove { back: false }, 23.0));
            }
        });
        s.says = faces;
    }
    for (i, l, mut c) in &mut lines {
        c.set_if_neq(BackgroundColor(if *i == Interaction::None { rest(l.1) } else { CREAM.with_alpha(0.16) }));
    }
    for (mut t, strip) in &mut words {
        if strips.get(strip.parent()).is_ok_and(|b| back.contains(b.parent())) {
            super::kit::say(&mut t, if asking.mine.is_some() { "NO, MINE AGAIN" } else { "PUT IT ALL BACK" });
        }
    }
}

// ------------------------------------------------------------------ the sticks, on the page FEEL

/// How far a thumb goes in its ring, and how big the dot is that shows it: half of each.
const REACH: f32 = 25.0;
const DOT: f32 = 6.0;

#[derive(Component)]
pub struct Thumb(usize);
/// What a stick may do without anybody minding.
#[derive(Component)]
pub struct Dead;

/// Both sticks as they really are, and how much of that is nothing.
pub fn gate(p: &mut Nest, kit: &Kit, there: bool, southpaw: bool, light: Color) {
    if !there {
        p.spawn((kit.print("Plug a pad in, and its sticks are here.", 14.0, CREAM.with_alpha(0.75)),));
        return;
    }
    const R: f32 = REACH + 7.0;
    for i in 0..2 {
        p.spawn(row(10.0)).with_children(|p| {
            let ring = |p: &mut Nest| {
                p.spawn((
                    Node { width: Val::Px(R * 2.0), height: Val::Px(R * 2.0), border: UiRect::all(Val::Px(2.5)), border_radius: BorderRadius::MAX, justify_content: JustifyContent::Center, align_items: AlignItems::Center, flex_shrink: 0.0, ..default() },
                    BackgroundColor(hex(0x2B2B57)),
                    BorderColor::all(CREAM.with_alpha(0.55)),
                ))
                .with_children(|p| {
                    p.spawn((Dead, UiTransform::default(), Node { position_type: PositionType::Absolute, width: Val::Px(REACH * 2.0), height: Val::Px(REACH * 2.0), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(PINK.with_alpha(0.85))));
                    p.spawn((Thumb(i), UiTransform::default(), Node { position_type: PositionType::Absolute, width: Val::Px(DOT * 2.0), height: Val::Px(DOT * 2.0), border: UiRect::all(Val::Px(2.0)), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(CREAM), BorderColor::all(INK)));
                });
            };
            let what = if (i == 0) != southpaw { "walks" } else { "looks" };
            let words = |p: &mut Nest| {
                p.spawn((Text::new(what), kit.font(&kit.hand, 20.0), TextColor(light)));
            };
            if i == 0 {
                words(p);
                ring(p);
            } else {
                ring(p);
                words(p);
            }
        });
        if i == 0 {
            p.spawn((kit.print("Let go of both. The dots should\nlie still inside the pink.", 13.5, CREAM.with_alpha(0.85)), TextLayout::new_with_justify(Justify::Center)));
        }
    }
}

pub fn sticks(acts: Res<Acts>, save: Res<MetaSave>, mut thumbs: Query<(&Thumb, &mut UiTransform, &mut BackgroundColor), Without<Dead>>, mut dead: Query<&mut UiTransform, With<Dead>>) {
    let zone = save.hands.dead_zone;
    for (t, mut tf, mut c) in &mut thumbs {
        let at = acts.sticks[t.0].clamp_length_max(1.0);
        let to = Val2::px(at.x * REACH, -at.y * REACH);
        if tf.translation != to {
            tf.translation = to;
        }
        c.set_if_neq(BackgroundColor(if at.length() > zone { MINT } else { CREAM }));
    }
    // (as far as the edge of a dot that is still in it: that is what can be seen)
    let pink = Vec2::splat((zone * REACH + DOT) / REACH);
    for mut tf in &mut dead {
        if tf.scale != pink {
            tf.scale = pink;
        }
    }
}

/// Is there anything to press for everything, and is it written in letters there are?
pub fn self_check() -> Result<(), String> {
    for r in TABLE.iter().filter(|r| !r.label.is_empty()) {
        if !super::typeface::missing(r.label).is_empty() {
            return Err(format!("'{}' cannot be written", r.label));
        }
    }
    let (ground, page) = TABLE.iter().filter(|r| !r.label.is_empty()).partition::<Vec<_>, _>(|r| r.is_on_the_ground());
    let high = 33.0 + PITCH * page.len().max(ground.len() + 1) as f32;
    if high > console::ROOM {
        return Err(format!("the page HANDS is {high} high, and there is room for {}", console::ROOM));
    }
    Ok(())
}
