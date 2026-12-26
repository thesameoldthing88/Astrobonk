//! WITHOUT A MOUSE. An arrow key lays a finger on one of the buttons that are up, the next one
//! moves it to the nearest in that direction, and ENTER presses what it is on. A hand on the mouse
//! takes it away again.
//!
//! There is nothing to do for a new page: whatever the kit made to be pressed can be reached, on
//! the page that is on top. As long as no arrow has been touched, ENTER is what the page says it
//! is; pages with their own idea of what the arrows do keep it ([`spoken_for`]). Where a press leads
//! to the next one, the finger is taken there ([`Finger::lead`]): from a question to its answer, from
//! a book on the shelf to the till, and from there an arrow finds the way back ([`LedFrom`]). The
//! settings have keys of their own: the finger is put by while they are up, and is back on the
//! same strip when they are away.
//!
//! Presentation only: `headless.rs` has its self-check and none of its systems.

use super::kit::{Kit, Motion, Tactile, CREAM, INK};
use super::settings::SettingsOpen;
use crate::audio::Desk;
use crate::messages::Sfx;
use crate::mixer::{Cmd, Cue};
use crate::AppState;
use bevy::camera::visibility::VisibilitySystems;
use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::ui::{FocusPolicy, UiGlobalTransform, UiSystems};

pub struct FingerPlugin;

impl Plugin for FingerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Finger>()
            // (after the pointer has had its say, and before anybody asks which key it was)
            .add_systems(PreUpdate, point.after(InputSystems).after(UiSystems::Focus))
            // (and gone with the page it was on)
            .add_systems(PostUpdate, show.after(super::panels::clear_away).before(UiSystems::Prepare).before(VisibilitySystems::VisibilityPropagate));
    }
}

#[derive(Resource, Default)]
pub struct Finger {
    on: Option<Entity>,
    /// Where that was: a page that is laid out again has the same button in the same place.
    at: Vec2,
    pressed: Option<Entity>,
    /// It was out when the settings went up: it is back on that strip when they are put away.
    aside: bool,
    /// Where the pointer lies. A knock on the desk is no hand on the mouse, and neither is a window
    /// that comes back to the front and says where the pointer is.
    lies: Option<Vec2>,
}

impl Finger {
    pub fn on(&self) -> Option<Entity> {
        self.on
    }

    /// Somebody has the mouse in his hand.
    fn mouse(&mut self, at: Vec2) -> bool {
        let moved = at.distance(*self.lies.get_or_insert(at)) > 6.0;
        if moved {
            self.lies = Some(at);
        }
        moved
    }

    /// From this button to that one, if it is on this one.
    pub fn lead(&mut self, from: Entity, to: Entity) {
        if self.on == Some(from) {
            self.on = Some(to);
        }
    }
}

/// For so long after a press it is not led on: ENTER struck twice is struck twice at the same
/// button, and does not do what the next one would.
pub const SETTLE: f32 = 0.35;

/// On what a finger is led to from one of many. The arrow that points back goes to that one, and
/// not to whichever of them is nearest; and a finger that is not out yet starts there.
#[derive(Component)]
pub struct LedFrom(pub Entity);

const ARROWS: [(KeyCode, Vec2); 4] = [(KeyCode::ArrowLeft, Vec2::NEG_X), (KeyCode::ArrowRight, Vec2::X), (KeyCode::ArrowUp, Vec2::NEG_Y), (KeyCode::ArrowDown, Vec2::Y)];

/// The arrows are for something else here: the suits on their pegs, the gold button on the chart,
/// the switches of the control panel.
fn spoken_for(state: &AppState, settings: &SettingsOpen) -> bool {
    settings.0 || matches!(state, AppState::CharSelect | AppState::PlanetSelect)
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn point(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut pointer: MessageReader<CursorMoved>,
    mut finger: ResMut<Finger>,
    mut buttons: Query<(Entity, &ComputedNode, &UiGlobalTransform, &InheritedVisibility, &mut Interaction), (With<Button>, With<Tactile>)>,
    (parents, layers, led): (Query<&ChildOf>, Query<&GlobalZIndex>, Query<&LedFrom>),
    (state, settings): (Res<State<AppState>>, Res<SettingsOpen>),
    curtain: Option<Res<crate::curtain::Curtain>>,
    desk: Res<Desk>,
) {
    // (it lets go again)
    if let Some((.., mut i)) = finger.pressed.and_then(|e| buttons.get_mut(e).ok()) {
        i.set_if_neq(Interaction::None);
    }
    if finger.pressed.is_some() {
        finger.pressed = None;
    }
    let hand = pointer.read().fold(false, |moved, m| finger.mouse(m.position) | moved) || mouse.get_just_pressed().len() > 0;
    let aside = !hand && (finger.aside || (settings.0 && finger.on.is_some()));
    if finger.aside != aside {
        finger.aside = aside;
    }
    let gone = hand || spoken_for(state.get(), &settings) || !super::front::in_sight(curtain);
    if gone {
        if finger.on.is_some() {
            finger.on = None;
        }
        return;
    }
    let way = ARROWS.into_iter().find(|(k, _)| keys.just_pressed(*k)).map(|(_, way)| way);
    if way.is_none() && finger.on.is_none() && !aside {
        return;
    }
    // what can be pressed, on whichever page lies on top
    let mut all: Vec<(i32, Entity, Vec2, Vec2)> = Vec::new();
    for (e, node, at, seen, _) in &buttons {
        if seen.get() && node.size().min_element() > 1.0 {
            let root = parents.iter_ancestors(e).last().unwrap_or(e);
            all.push((layers.get(root).map_or(0, |z| z.0), e, at.translation, node.size() * 0.5));
        }
    }
    let top = all.iter().map(|b| b.0).max();
    all.retain(|b| Some(b.0) == top);
    let here = finger.on.and_then(|on| all.iter().find(|b| b.1 == on)).or_else(|| {
        let near = |b: &&(i32, Entity, Vec2, Vec2)| (b.2 - finger.at).abs().cmple(b.3 + 12.0).all();
        all.iter().find(near).filter(|_| finger.on.is_some() || aside)
    });
    let there = match (way, here) {
        (Some(way), Some(&(_, on, from, half))) => {
            let others: Vec<_> = all.iter().filter(|b| b.1 != on).collect();
            let places: Vec<(Vec2, Vec2)> = others.iter().map(|b| (b.2, b.3)).collect();
            let home = led.get(on).ok().and_then(|l| others.iter().position(|b| b.1 == l.0)).filter(|i| points_at(from, places[*i].0, way));
            home.or_else(|| next((from, half), &places, way)).map(|i| (others[i].1, others[i].2)).or(Some((on, from)))
        }
        // the first of them: what the page is about already, or the biggest there is, and of
        // several the one on the left
        (Some(_), None) => {
            let big = all.iter().map(|b| b.3.x * b.3.y).fold(0.0, f32::max);
            let open = led.iter().find_map(|l| all.iter().find(|b| b.1 == l.0));
            open.or_else(|| all.iter().filter(|b| b.3.x * b.3.y > 0.9 * big).min_by(|a, b| (a.2.x + a.2.y * 3.0).total_cmp(&(b.2.x + b.2.y * 3.0)))).map(|b| (b.1, b.2))
        }
        (None, here) => here.map(|b| (b.1, b.2)),
    };
    let on = there.map(|t| t.0);
    if way.is_some() && on.is_some() && on != finger.on {
        desk.say(Cmd::Play(Cue::new(Sfx::Hover)));
    }
    finger.on = on;
    finger.at = there.map_or(finger.at, |t| t.1);
    finger.aside = false;
    let Some(on) = on else { return };
    // (used up: the same ENTER was LAUNCH, or CONNECT)
    if keys.clear_just_pressed(KeyCode::Enter) | keys.clear_just_pressed(KeyCode::NumpadEnter) {
        if let Ok((.., mut i)) = buttons.get_mut(on) {
            *i = Interaction::Pressed;
            finger.pressed = Some(on);
        }
    }
}

/// Which of these (their middles, and half their sizes) is the next one that way: the nearest
/// that is straight on, and only if there is none of those, the nearest round the corner.
fn next((from, half): (Vec2, Vec2), all: &[(Vec2, Vec2)], way: Vec2) -> Option<usize> {
    let across = way.perp().abs();
    let cost = |(to, size): &(Vec2, Vec2)| {
        let d = *to - from;
        let (along, off) = (d.dot(way), d.dot(across).abs());
        // (they stand side by side: not only by the corner of a crooked strip)
        let (a, b) = (half.dot(across), size.dot(across));
        let beside = a + b - off > 0.4 * a.min(b);
        (along > 4.0).then(|| if beside { along + 0.02 * off } else { 1.0e5 + along + 2.5 * off })
    };
    all.iter().enumerate().filter_map(|(i, b)| Some((cost(b)?, i))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, i)| i)
}

/// More or less.
fn points_at(from: Vec2, to: Vec2, way: Vec2) -> bool {
    (to - from).normalize_or_zero().dot(way) > 0.5
}

/// On the title: the arrow that points from QUESTS at TOMES once went to QUIT, which is nearer and
/// one row down, and ENTER did the rest. From the till an arrow to the left finds every book. And
/// what a hand on the mouse is, and what is not.
pub fn self_check() -> Result<(), String> {
    let place = |x: f32, y: f32, w: f32, h: f32| (Vec2::new(x, y), Vec2::new(w, h) * 0.5);
    let title = [("LAUNCH", place(236.0, 421.0, 374.0, 84.0)), ("DAILY", place(130.0, 494.0, 164.0, 32.0)), ("HOST", place(122.0, 544.0, 148.0, 32.0)), ("JOIN", place(284.0, 543.0, 142.0, 32.0)), ("TOMES", place(122.0, 592.0, 148.0, 34.0)), ("QUESTS", place(288.0, 592.0, 148.0, 34.0)), ("SETTINGS", place(98.0, 640.0, 104.0, 30.0)), ("QUIT", place(201.0, 639.0, 66.0, 30.0))];
    for (from, way, want) in [("QUESTS", Vec2::NEG_X, "TOMES"), ("TOMES", Vec2::X, "QUESTS"), ("QUESTS", Vec2::NEG_Y, "JOIN"), ("LAUNCH", Vec2::Y, "DAILY"), ("DAILY", Vec2::Y, "HOST"), ("QUESTS", Vec2::Y, "QUIT"), ("QUIT", Vec2::NEG_X, "SETTINGS"), ("JOIN", Vec2::NEG_Y, "LAUNCH"), ("SETTINGS", Vec2::X, "QUIT"), ("LAUNCH", Vec2::NEG_Y, "")] {
        let here = title.iter().find(|b| b.0 == from).map(|b| b.1).unwrap_or_default();
        let others: Vec<_> = title.iter().filter(|b| b.0 != from).collect();
        let places: Vec<_> = others.iter().map(|b| b.1).collect();
        let got = next(here, &places, way).map_or("", |i| others[i].0);
        if got != want {
            return Err(format!("the arrow {way} from {from} goes to '{got}', not '{want}'"));
        }
    }
    let till = Vec2::new(960.0, 483.0);
    for book in [Vec2::new(82.0, 230.0), Vec2::new(787.0, 230.0), Vec2::new(82.0, 512.0), Vec2::new(723.0, 512.0)] {
        if !points_at(till, book, Vec2::NEG_X) || points_at(till, book, Vec2::X) || points_at(till, book, Vec2::Y) {
            return Err(format!("the way back from the till to the book at {book} is not to the left"));
        }
    }
    let mut finger = Finger::default();
    for (i, (x, hand)) in [(640.0, false), (640.0, false), (643.0, false), (639.0, false), (644.0, false), (650.0, true), (651.0, false), (640.0, true)].into_iter().enumerate() {
        if finger.mouse(Vec2::new(x, 360.0)) != hand {
            return Err(format!("the pointer at {x}, step {i}: that is {}somebody's hand", if hand { "" } else { "not " }));
        }
    }
    Ok(())
}

#[derive(Component)]
struct Ring;

/// Drawn round what it is on, with the key that presses it.
#[allow(clippy::type_complexity)]
fn show(
    mut commands: Commands,
    kit: Option<Res<Kit>>,
    finger: Res<Finger>,
    places: Query<(&ComputedNode, &UiGlobalTransform)>,
    buttons: Query<(), (With<Button>, With<Tactile>)>,
    mut ring: Query<(&mut Node, &mut Visibility, &mut Motion), With<Ring>>,
) {
    let at = finger.on.and_then(|e| places.get(e).ok());
    let Ok((mut n, mut v, mut m)) = ring.single_mut() else {
        if let (Some(kit), true) = (kit, at.is_some() && ring.is_empty()) {
            commands
                .spawn((
                    Ring,
                    Node { position_type: PositionType::Absolute, border: UiRect::all(Val::Px(4.0)), border_radius: BorderRadius::all(Val::Px(13.0)), justify_content: JustifyContent::FlexEnd, align_items: AlignItems::FlexEnd, ..default() },
                    BorderColor::all(CREAM),
                    Outline { width: Val::Px(3.0), offset: Val::Px(0.0), color: INK },
                    GlobalZIndex(850),
                    Visibility::Hidden,
                    Motion::default().throbbing(0.010, 1.1),
                    Pickable::IGNORE,
                    FocusPolicy::Pass,
                ))
                .with_children(|p| {
                    p.spawn((Node { margin: UiRect { right: Val::Px(-12.0), bottom: Val::Px(-14.0), ..default() }, ..default() }, Pickable::IGNORE)).with_children(|p| {
                        kit.key(p, "ENTER", 12.0);
                    });
                });
        }
        return;
    };
    // (on a page that is laid out again it waits where it is for the frame until `point` has found
    // the same button there)
    let waits = finger.on.is_some() && !buttons.is_empty();
    v.set_if_neq(if at.is_some() || waits { Visibility::Inherited } else { Visibility::Hidden });
    let Some((node, tf)) = at else { return };
    let k = node.inverse_scale_factor();
    let (scale, angle, mid) = tf.to_scale_angle_translation();
    let size = (node.size() * scale * k + 14.0).round();
    let from = (mid * k - size * 0.5).round();
    let want = (Val::Px(from.x), Val::Px(from.y), Val::Px(size.x), Val::Px(size.y));
    if (n.left, n.top, n.width, n.height) != want {
        (n.left, n.top, n.width, n.height) = want;
    }
    if (m.tilt - angle).abs() > 1e-3 {
        m.tilt = angle;
    }
}
