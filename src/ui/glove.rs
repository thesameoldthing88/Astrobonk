//! WHAT THE FINGER LOOKS LIKE (`finger.rs`): his own glove, in the colour of the suit he is
//! wearing, pointing at what it is on; and the line of a marker drawn round that, crossed where it
//! closes. On his wrist is the button that presses, or the two that turn a fader, and nothing where
//! there is only something to read.
//!
//! A hand has a weight. It goes from tape to tape on a spring, leans the way it goes and comes to
//! rest a little too far, and the line comes after it; it knocks when it presses, pulls at a page
//! that goes no further, and when nobody moves it for a while it taps, so that one finds it on a
//! page full of paper. Whoever has turned the shaking off gets a hand that simply goes there.
//!
//! None of it takes part in anything: it is laid over the page, moved by transforms alone, and what
//! is under it does not know.

use super::caps::{Does, Keycap};
use super::finger::{is_a_line, Finger, Spot};
use super::ink::*;
use super::kit::{row, Feel, Kit, Motion};
use super::patches::hue::{CREAM, INK};
use super::patches::Patch;
use crate::input::{Act, Acts};
use crate::suits::WardrobeFocus;
use crate::ui::menus::Selected;
use crate::AppState;
use bevy::camera::visibility::VisibilitySystems;
use bevy::prelude::*;
use bevy::ui::{UiGlobalTransform, UiSystems};
use bevy::window::PrimaryWindow;

/// How big it is, UI units; where its fingertip is and where its wrist, from its middle; and how it
/// lies, pointing up and to the left.
const SIZE: f32 = 68.0;
const TIP: Vec2 = Vec2::new(-8.4, -41.0);
const WRIST: Vec2 = Vec2::new(2.3, 47.0);
const SLANT: f32 = 0.70;
/// How big the key on his wrist is written.
const CAP: f32 = 14.0;
/// Between what it is on and the line round it (one line of a list has the next one right under
/// it); and from the line to the edge of its picture.
const GAP: f32 = 5.0;
const TIGHT: f32 = -1.5;
const EDGE: f32 = 6.0;
/// Seconds between two taps.
const TAPS: f32 = 2.1;

// ------------------------------------------------------------------ the drawing

/// His glove, pointing up, a hundred units high. In two layers: what it is cut out of, a sticker
/// with a cream edge, so that it can be seen on paper and on the night; and the rubber, in greys,
/// for the suit to give it a colour.
pub fn draw(b: &mut Board, back: bool) {
    // (with room round it for the edge it is cut out with)
    let small = |b: &mut Board, f: &dyn Fn(&mut Board)| b.at(Vec2::ZERO, Vec2::splat(0.93), 0.0, f);
    let v = Vec2::new;
    let finger = fatten(&[v(-9.0, -34.5), v(-8.0, 8.0)], 9.6);
    let palm = slab(v(3.5, 15.0), v(23.0, 16.5), 14.0);
    let knuckles = [fatten(&[v(8.6, -2.0), v(9.0, 9.0)], 8.6), fatten(&[v(20.4, 3.4), v(20.6, 12.0)], 8.0)];
    let thumb = fatten(&[v(-9.0, 21.0), v(-25.0, 4.0)], 7.8);
    let cuff = slab(v(2.5, 36.5), v(20.5, 8.0), 6.5);
    let shape = |b: &mut Board| {
        for part in [&finger, &palm, &knuckles[0], &knuckles[1], &thumb, &cuff] {
            b.fill(part, INK);
        }
    };
    if back {
        b.inked(3.4, CREAM, |b| b.inked(3.6, INK, |b| small(b, &shape)));
        return;
    }
    const LIT: Rgb = 0xFFFFFF;
    const LOW: Rgb = 0xB4B4C6;
    const LINE: Rgb = 0x3A3A55;
    small(b, &|b: &mut Board| {
    b.solid_by(&thumb, LIT, LOW, v(-3.0, -3.5));
    b.solid_by(&palm, LIT, LOW, v(-3.5, -5.0));
    b.solid_by(&finger, LIT, LOW, v(-3.5, -2.0));
    // (the two fingers he is not pointing with are bent, and one sees the backs of them)
    for k in &knuckles {
        b.solid_by(k, LIT, LOW, v(-2.6, -3.6));
    }
    b.draw("M0 -1 C0.6 5 0.8 9 0.2 14", 2.6, LINE);
    b.draw("M13.4 4 C14 8 14 12 13.2 16", 2.6, LINE);
    b.draw("M-11 13 C-8.5 15.5 -7.4 19 -8 23", 2.6, LINE);
    b.fill(&cuff, LINE);
    b.solid_by(&slab(v(2.5, 36.5), v(20.5, 5.8), 5.0), 0xA6A6B8, 0x7A7A90, v(-2.0, -4.0));
    // the shine along the finger
    b.draw("M-13.4 -34 C-14 -28 -13.8 -22 -13.4 -17", 3.4, 0xFFFFFF);
    });
}

// ------------------------------------------------------------------ the hand

#[derive(Component)]
pub(super) struct Overlay;
#[derive(Component)]
pub(super) struct Loop;
#[derive(Component)]
pub(super) struct Palm;
#[derive(Component)]
pub(super) struct Rubber;
#[derive(Component)]
pub(super) struct Wrist;
/// What is on it while it is on something that can be pressed, and while it is on what can only be
/// turned.
#[derive(Component, Clone, Copy, PartialEq)]
pub(super) enum Worn {
    Yes,
    Aside,
}

/// A value on a spring.
#[derive(Clone, Copy, Default)]
struct Sprung {
    at: Vec2,
    speed: Vec2,
}

impl Sprung {
    fn go(&mut self, to: Vec2, hz: f32, damped: f32, dt: f32) {
        let w = hz * std::f32::consts::TAU;
        let n = (dt / 0.004).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as u32 {
            self.speed += ((to - self.at) * w * w - self.speed * 2.0 * damped * w) * h;
            self.at += self.speed * h;
        }
    }
    fn put(&mut self, at: Vec2) {
        *self = Self { at, speed: Vec2::ZERO };
    }
}

/// Where the hand comes from: under it on the right, or from the other side, or from above, or
/// (at something as tall as a card) from a little further up. At one line of many it lies flat, at
/// the end of that line, the way a hand is printed in a margin. It takes the one where it lies on
/// the least writing: the line under a tape is mostly about that tape, and the price beside a card
/// is a price.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Side {
    left: bool,
    above: bool,
    inside: bool,
    flat: bool,
}

/// How it lies at the end of a line, from pointing up.
const LEVEL: f32 = 1.38;
/// How much of it there is along the way from its fingertip (0) to its wrist (1): how far along, and
/// how far to every side.
const BULK: [(f32, f32); 4] = [(0.10, 9.0), (0.42, 17.0), (0.70, 20.0), (1.0, 17.0)];

impl Side {
    /// Its turn, from pointing up.
    fn turn(self) -> f32 {
        let t = if self.flat { LEVEL } else if self.above { std::f32::consts::PI - SLANT } else { SLANT };
        if self.left { t } else { -t }
    }
    /// It is the other hand. (At the end of a line his thumb is on top.)
    fn mirrored(self) -> bool {
        self.left != self.flat
    }
    /// Towards its wrist.
    fn back(self) -> Vec2 {
        Vec2::from_angle(self.turn()).rotate(Vec2::Y)
    }
    /// How much of what is written it would lie on, square units.
    fn over(self, half: Vec2, mid: Vec2, turn: f32, written: &[Rect]) -> f32 {
        let (tip, back) = (self.tip(half, mid, turn), self.back() * (WRIST - TIP).length() * SIZE / 100.0);
        BULK.iter()
            .map(|(along, r)| {
                let here = Rect::from_center_half_size(tip + back * *along, Vec2::splat(*r));
                written.iter().map(|w| w.intersect(here)).filter(|r| !r.is_empty()).map(|r| r.width() * r.height()).sum::<f32>()
            })
            .sum()
    }
    /// The best of them for what lies there; `was` is where it came from last, so that it does not
    /// change hands all the way down a list for nothing.
    fn of(half: Vec2, mid: Vec2, turn: f32, room: Vec2, written: &[Rect], was: Option<Side>) -> Self {
        let fits = |s: &Side| {
            let far = s.tip(half, mid, turn) + s.back() * SIZE * 0.86;
            // (and what is on his wrist: a word, or a button)
            far.x > 26.0 && far.y > 14.0 && far.x < room.x - 26.0 && far.y < room.y - 14.0
        };
        let mut all = Vec::with_capacity(8);
        if is_a_line(half) {
            all.extend([true, false].map(|left| Side { left, flat: true, ..default() }));
        }
        for (left, above) in [(false, false), (true, false), (false, true), (true, true)] {
            all.push(Side { left, above, ..default() });
            if half.y > 70.0 {
                all.push(Side { left, above, inside: true, ..default() });
            }
        }
        all.into_iter()
            .enumerate()
            .filter(|(_, s)| fits(s))
            .map(|(i, s)| (s.over(half, mid, turn, written) + 14.0 * i as f32 - if was == Some(s) { 70.0 } else { 0.0 }, s))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or_else(Self::default, |(_, s)| s)
    }
    /// The corner it points at, a little inside; or the end of the line.
    fn tip(self, half: Vec2, mid: Vec2, turn: f32) -> Vec2 {
        if self.flat {
            return mid + Vec2::from_angle(turn).rotate(Vec2::new(if self.left { 3.0 - half.x } else { half.x - 3.0 }, 1.0));
        }
        // (at the end of a line stands what the line says)
        let inset = if is_a_line(half) { Vec2::new(4.0, 1.0) } else { Vec2::new((half.x * 0.24).min(15.0), (half.y * 0.32).min(16.0) + if self.inside { 24.0 } else { 0.0 }) };
        let corner = (half - inset) * Vec2::new(if self.left { -1.0 } else { 1.0 }, if self.above { -1.0 } else { 1.0 });
        mid + Vec2::from_angle(turn).rotate(corner)
    }
}

#[derive(Default)]
pub(super) struct Pose {
    on: Option<Entity>,
    side: Side,
    tip: Sprung,
    mid: Sprung,
    half: Sprung,
    /// How the line lies, and how big the hand is (1 at rest).
    turn: Sprung,
    size: Sprung,
    idle: f32,
    worn: Option<Color>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn show(
    mut commands: Commands,
    (time, feel, kit, finger, acts): (Res<Time<Real>>, Res<Feel>, Option<Res<Kit>>, Res<Finger>, Res<Acts>),
    (front, focus, selected): (crate::camp::page::Front, Res<WardrobeFocus>, Res<Selected>),
    windows: Query<&Window, With<PrimaryWindow>>,
    ui_scale: Res<UiScale>,
    (places, spots): (Query<(&ComputedNode, &UiGlobalTransform)>, Query<&Spot>),
    written: Query<(Entity, &ComputedNode, &UiGlobalTransform, &InheritedVisibility), Or<(With<Text>, With<Keycap>)>>,
    (kids, parents): (Query<&Children>, Query<&ChildOf>),
    (moving, buttons): (Query<(), With<Motion>>, Query<(), With<Button>>),
    mut overlay: Query<(Entity, &mut Visibility), With<Overlay>>,
    mut parts: ParamSet<(
        Query<(&mut Node, &mut UiTransform), With<Loop>>,
        Query<&mut UiTransform, With<Palm>>,
        Query<(&mut UiTransform, &ComputedNode), With<Wrist>>,
        Query<(&Worn, &mut Node)>,
    )>,
    mut layers: Query<(&mut ImageNode, Has<Rubber>), Or<(With<Rubber>, With<Sticker>)>>,
    mut pose: Local<Pose>,
) {
    let Ok((own, mut vis)) = overlay.single_mut() else {
        if let (Some(kit), true) = (kit, overlay.is_empty()) {
            spawn(&mut commands, &kit);
        }
        return;
    };
    // (it is there when the page listens, and not before)
    let there = finger.on().filter(|_| finger.is_out() && !acts.deaf());
    let on = there.and_then(|e| Some((e, places.get(e).ok()?)));
    // (on a page that is laid out again it waits where it is, for the frame until `point` has found the
    // same button there)
    if on.is_none() && there.is_some() && !buttons.is_empty() {
        return;
    }
    vis.set_if_neq(if on.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    let Some((e, whole)) = on else {
        pose.on = None;
        return;
    };
    let pose = &mut *pose;
    let dt = time.delta_secs().min(feel.step);
    let calm = feel.shake <= 0.0;

    // what lies there is what is drawn: the strip that comes up to meet it, and not the button
    // under that, which holds still
    let k = whole.0.inverse_scale_factor();
    // (as big as that, more or less: the light behind a helmet is bigger, and is not the helmet)
    let is_it = |n: &ComputedNode| n.size().cmplt(whole.0.size() * 1.06).all() && n.size().element_product() > 0.6 * whole.0.size().element_product();
    let face = kids.get(e).ok().and_then(|c| c.iter().filter(|c| moving.contains(*c)).filter_map(|c| places.get(c).ok()).find(|(n, _)| is_it(n)));
    let (node, at) = face.unwrap_or(whole);
    let (scale, turn, mid) = at.to_scale_angle_translation();
    let (mid, flat) = (mid * k, node.size() * k * 0.5);
    let half = flat * scale.abs();
    let room = windows.single().map_or(Vec2::new(1280.0, 720.0), |w| Vec2::new(w.width(), w.height()) / ui_scale.0.max(0.01));

    let was = pose.on.replace(e);
    if was != Some(e) {
        // (what is written on a sheet that lies under this one nobody reads now)
        let sheet = parents.iter_ancestors(e).last().and_then(|root| places.get(root).ok()).map_or(0, |(n, _)| n.stack_index);
        let words: Vec<Rect> = written
            .iter()
            // (what is on his own wrist goes with him)
            .filter(|(e, n, _, v)| v.get() && n.stack_index >= sheet && n.size().min_element() > 1.0 && !parents.iter_ancestors(*e).any(|a| a == own))
            .map(|(_, n, at, _)| {
                let (scale, turn, mid) = at.to_scale_angle_translation();
                let (r, half) = (Mat2::from_angle(turn), n.size() * scale.abs() * k * 0.5);
                Rect::from_center_half_size(mid * k, r.x_axis.abs() * half.x + r.y_axis.abs() * half.y)
            })
            .collect();
        pose.side = Side::of(half, mid, turn, room, &words, was.map(|_| pose.side));
        pose.idle = 0.0;
        if was.is_none() {
            // it turns up from where his arm is
            let tip = pose.side.tip(half, mid, turn);
            pose.tip.put(tip + pose.side.back() * if calm { 0.0 } else { 70.0 });
            pose.mid.put(mid);
            pose.half.put(half * if calm { 1.0 } else { 1.22 });
            pose.turn.put(Vec2::X * turn);
            pose.size.put(Vec2::splat(if calm { 1.0 } else { 1.4 }));
        }
    }
    let back = pose.side.back();
    if finger.struck {
        pose.tip.speed -= back * if calm { 0.0 } else { 420.0 };
        pose.size.speed -= Vec2::splat(if calm { 0.0 } else { 7.0 });
        pose.half.speed -= Vec2::splat(if calm { 0.0 } else { 150.0 });
        pose.idle = 0.0;
    }
    if let Some(way) = finger.stopped {
        pose.tip.speed += way * 460.0;
        pose.mid.speed += way * 190.0;
        pose.idle = 0.0;
    }

    let damped = if calm { 1.0 } else { 0.60 };
    let tip = pose.side.tip(half, mid, turn);
    pose.tip.go(tip, 5.4, damped, dt);
    pose.mid.go(mid, 5.0, damped + 0.08, dt);
    pose.half.go(half, 5.0, damped + 0.05, dt);
    pose.turn.go(Vec2::X * turn, 5.0, 0.9, dt);
    pose.size.go(Vec2::ONE, 4.6, damped, dt);
    pose.idle += dt;
    // two taps, and it lies still again
    let beat = (pose.idle % TAPS) / 0.17;
    let tap = if calm || pose.idle < TAPS || beat > 2.0 { 0.0 } else { (beat.fract() * std::f32::consts::PI).sin() * 5.0 };

    let gap = if is_a_line(flat) { TIGHT } else { GAP };
    if let Ok((mut n, mut tf)) = parts.p0().single_mut() {
        let size = ((flat + gap + EDGE) * 2.0).round();
        let want = (Val::Px(size.x), Val::Px(size.y));
        if (n.width, n.height) != want {
            (n.width, n.height) = want;
        }
        // (a line drawn on a page breathes less than what it is drawn round: from edge to edge, not
        // in proportion)
        let now = (pose.half.at.max(Vec2::splat(4.0)) + gap + EDGE) * 2.0;
        let new = UiTransform { translation: px(pose.mid.at - size * 0.5), scale: now / size, rotation: Rot2::radians(pose.turn.at.x) };
        tf.set_if_neq(new);
    }

    let lean = if calm { 0.0 } else { (pose.tip.speed.x * 0.00055).clamp(-0.30, 0.30) };
    let turned = pose.side.turn() + lean;
    let grown = pose.size.at.x.clamp(0.6, 1.6);
    let mirror = Vec2::new(if pose.side.mirrored() { -1.0 } else { 1.0 }, 1.0);
    let from_tip = |p: Vec2| Vec2::from_angle(turned).rotate((p - TIP) * mirror) * SIZE / 100.0 * grown;
    let tip = pose.tip.at + back * tap;
    if let Ok(mut tf) = parts.p1().single_mut() {
        tf.set_if_neq(UiTransform { translation: px(tip + from_tip(Vec2::ZERO) - SIZE * 0.5), scale: Vec2::splat(grown), rotation: Rot2::radians(turned) });
    }
    if let Ok((mut tf, node)) = parts.p2().single_mut() {
        let size = node.size() * node.inverse_scale_factor();
        tf.set_if_neq(UiTransform { translation: px(tip + from_tip(WRIST) - size * 0.5), ..default() });
    }
    let worn = match spots.get(e) {
        Ok(s) if s.pressed => Some(Worn::Yes),
        Ok(s) => s.sideways.then_some(Worn::Aside),
        Err(_) => Some(Worn::Yes),
    };
    for (w, mut n) in &mut parts.p3() {
        let there = if worn == Some(*w) { Display::Flex } else { Display::None };
        if n.display != there {
            n.display = there;
        }
    }

    // (in the wardrobe it is the glove of the suit he is looking at)
    let suit = if front.state() == AppState::CharSelect { focus.suit } else { selected.character };
    let worn = suit.def().trim;
    let new = pose.worn != Some(worn);
    pose.worn = Some(worn);
    for (mut img, rubber) in &mut layers {
        if img.flip_x != pose.side.mirrored() {
            img.flip_x = pose.side.mirrored();
        }
        if rubber && new {
            img.color = worn;
        }
    }
}

fn px(v: Vec2) -> Val2 {
    Val2::px(v.x, v.y)
}

#[derive(Component)]
pub(super) struct Sticker;

fn spawn(commands: &mut Commands, kit: &Kit) {
    let over = || Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), ..default() };
    let whole = || Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..over() };
    commands.spawn((Overlay, whole(), GlobalZIndex(850), Visibility::Hidden, Pickable::IGNORE)).with_children(|p| {
        p.spawn((Loop, over(), kit.lasso(), UiTransform::default(), Pickable::IGNORE));
        p.spawn((Palm, Node { width: Val::Px(SIZE), height: Val::Px(SIZE), ..over() }, UiTransform::default(), Pickable::IGNORE)).with_children(|p| {
            p.spawn((Sticker, whole(), kit.patch_image(Patch::Glove { back: true }), Pickable::IGNORE));
            p.spawn((Rubber, whole(), kit.patch_image(Patch::Glove { back: false }), Pickable::IGNORE));
        });
        p.spawn((Wrist, over(), UiTransform::default(), Pickable::IGNORE)).with_children(|p| {
            for (worn, does) in [(Worn::Yes, Does::Act(Act::Yes)), (Worn::Aside, Does::Aside)] {
                p.spawn((worn, Node { display: Display::None, ..default() })).with_children(|p| {
                    p.spawn((Keycap::new(does, CAP, false), Node { flex_shrink: 0.0, ..row(2.0) }));
                });
            }
        });
    });
}

pub(super) fn plug_in(app: &mut App) {
    // (and gone with the page it was on)
    app.add_systems(PostUpdate, show.after(super::panels::clear_away).before(UiSystems::Prepare).before(VisibilitySystems::VisibilityPropagate));
}

/// It does not lie on what is written beside the thing it is at.
pub(super) fn check() -> Result<(), String> {
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_center_size(Vec2::new(x, y), Vec2::new(w, h));
    let room = Vec2::new(1280.0, 800.0);
    for (what, thing, written, want) in [
        ("a tape with nothing under it", at(200.0, 300.0, 160.0, 40.0), vec![], Side::default()),
        ("the first tier on the chart, and the line about it", at(141.0, 562.0, 142.0, 37.0), vec![at(245.0, 601.0, 176.0, 20.0)], Side { left: true, ..default() }),
        ("a card, and what SKIP pays", at(639.0, 360.0, 254.0, 390.0), vec![at(776.0, 598.0, 28.0, 18.0), at(636.0, 519.0, 112.0, 18.0)], Side { inside: true, ..default() }),
        ("a tape in the corner of the glass", at(1230.0, 780.0, 90.0, 30.0), vec![], Side { left: true, above: true, ..default() }),
        ("the first book on the shelf, and what it costs", at(76.0, 246.0, 72.0, 208.0), vec![at(76.0, 390.0, 50.0, 16.0), at(142.0, 390.0, 50.0, 16.0), at(76.0, 196.0, 14.0, 70.0), at(142.0, 200.0, 14.0, 60.0)], Side { inside: true, ..default() }),
        ("a line with its name on the left", at(745.0, 202.0, 654.0, 44.0), vec![at(485.0, 202.0, 110.0, 16.0), at(478.0, 240.0, 96.0, 16.0)], Side { left: true, flat: true, ..default() }),
        ("a line with another one on the left of it", at(923.0, 254.0, 318.0, 30.0), vec![at(800.0, 254.0, 40.0, 14.0), at(697.0, 254.0, 60.0, 24.0)], Side { flat: true, ..default() }),
    ] {
        let got = Side::of(thing.half_size(), thing.center(), 0.0, room, &written, None);
        if got != want {
            return Err(format!("the hand at {what} comes from {got:?}, not {want:?}"));
        }
    }
    Ok(())
}
