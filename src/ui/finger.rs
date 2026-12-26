//! WITHOUT A MOUSE. One finger for every page there is. The arrows move it, and the cross and the
//! stick of a pad; it goes to the nearest thing that way, and YES presses what it is on. On a pad it
//! is out from the start, on the one thing most people want ([`First`]); on the keys the first arrow
//! brings it out. A hand on the mouse takes it away.
//!
//! There is nothing to do for a new page: whatever can be pressed or pointed at (a button, a
//! [`Tip`]) can be reached, on the page that is on top. What more there is to say about a thing, it
//! says itself:
//!
//! - [`First`]: here it starts. Without one it is the biggest thing on the page.
//! - [`Spot`]: something to lie on that is no button. What is inside it is not looked at. If it is
//!   `sideways`, left and right turn it, and the page reads them (`acts.way()`).
//! - [`LedFrom`], and [`Finger::lead`]: where a press leads to the next one, the finger is taken
//!   there, from a question to its answer, from a book on the shelf to the till; and from there the
//!   arrow that points back goes back.
//!
//! What it is on is `Hovered`, exactly as if a pointer were there, so the tape lights up, the suit
//! turns round and the tip is shown ([`Finger::pointer`] is where). It remembers its place on a page
//! he comes back to ([`Leaf`]), goes down a list that is longer than the page, and cannot get lost
//! under an overlay: every page says how high it lies ([`Leaf::layer`]) and only what lies there
//! counts.
//!
//! What it looks like is `glove.rs`. Presentation only: `headless.rs` has the self-check and none of
//! the systems.

use super::kit::Tip;
use super::menus::JoinOpen;
use super::settings::{SettingsOpen, SettingsTab};
use super::WheelScroll;
use crate::audio::Desk;
use crate::config::SCROLL_SPEED;
use crate::input::{Act, Acts, Listening, Way};
use crate::messages::Sfx;
use crate::mixer::{Cmd, Cue};
use crate::run::RunPhase;
use crate::AppState;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::{UiGlobalTransform, UiSystems};
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

pub struct FingerPlugin;

impl Plugin for FingerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Finger>()
            // (the pointer has its say in between, about nothing, as long as the finger is out; and
            // all of it before anybody asks which key it was)
            .add_systems(PreUpdate, (lay_the_mouse_down.before(UiSystems::Focus), point.after(Listening).after(UiSystems::Focus)))
            .add_systems(PostUpdate, (along_the_list, no_pointer).before(UiSystems::Prepare));
        super::glove::plug_in(app);
    }
}

// ------------------------------------------------------------------ what a thing says of itself

/// The finger can lie on this though it is no button: to read about it, or to turn it.
#[derive(Component, Clone, Copy, Default, Debug)]
#[require(Interaction)]
pub struct Spot {
    /// Left and right are this row's own business.
    pub sideways: bool,
    /// And so is YES. (His wrist shows the keys that do something here, and no others.)
    pub pressed: bool,
}

/// Where the finger starts: the one thing most people want from this page.
#[derive(Component, Clone, Copy, Default, PartialEq, Debug)]
pub struct First {
    /// And everybody can see already that it is the one (the light on a hook, the gold button on
    /// the chart), so the first arrow goes on from it.
    pub shown: bool,
}

/// On what a finger is led to from one of many. The arrow that points back goes to that one, and
/// not to whichever of them is nearest; and a finger that is not out yet starts there.
#[derive(Component)]
pub struct LedFrom(pub Entity);

// ------------------------------------------------------------------ which page it is

/// A page, as far as somebody who comes back to it is concerned.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Leaf {
    pub state: AppState,
    pub phase: RunPhase,
    /// The control panel lies over it, and this is up on it.
    pub panel: Option<SettingsTab>,
    /// So does the card an address is typed on.
    pub card: bool,
}

impl Leaf {
    /// There is no page: he is standing on a planet, or lying on one.
    pub fn is_ground(&self) -> bool {
        self.state == AppState::Boot || (self.state == AppState::InRun && self.panel.is_none() && matches!(self.phase, RunPhase::Playing | RunPhase::Dead))
    }

    /// How high it lies (the `GlobalZIndex` of its root). For a frame or two there are two pages:
    /// the one that is coming has not been laid out, or the one that is going has not gone.
    pub fn layer(&self) -> i32 {
        match (self.panel, self.card, self.state, self.phase) {
            (Some(_), ..) => 50,
            (_, true, ..) => 30,
            (.., AppState::InRun, RunPhase::Paused) => 20,
            (.., AppState::InRun, _) => 10,
            _ => 0,
        }
    }

    /// Whether he finds his finger where he left it. A hand of cards is a new question every time.
    fn keeps(&self) -> bool {
        self.panel.is_some() || matches!((self.state, self.phase), (AppState::MainMenu | AppState::Tomes, _) | (AppState::InRun, RunPhase::Paused))
    }
}

/// What there is to know about that.
#[derive(SystemParam)]
pub struct Book<'w> {
    state: Res<'w, State<AppState>>,
    phase: Res<'w, RunPhase>,
    settings: Res<'w, SettingsOpen>,
    tab: Res<'w, SettingsTab>,
    join: Res<'w, JoinOpen>,
}

impl Book<'_> {
    pub fn leaf(&self) -> Leaf {
        let state = *self.state.get();
        // (the phase of a run that is over means nothing on the title)
        let phase = if state == AppState::InRun { *self.phase } else { RunPhase::Playing };
        Leaf { state, phase, panel: self.settings.0.then_some(*self.tab), card: self.join.0 && state == AppState::MainMenu }
    }
}

// ------------------------------------------------------------------ what there is to lie on

/// One thing the finger can lie on, in the pixels of the window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Thing {
    pub e: Entity,
    pub mid: Vec2,
    pub half: Vec2,
    pub sideways: bool,
    /// The list it is in, if that can be moved, and whether it is in view.
    pub list: Option<Entity>,
    pub seen: bool,
    pub first: Option<First>,
    pub from: Option<Entity>,
}

type Lying = (Entity, &'static ComputedNode, &'static UiGlobalTransform, &'static InheritedVisibility, Option<&'static Spot>, Option<&'static First>, Option<&'static LedFrom>, Option<&'static Tip>, Has<Button>);

#[derive(SystemParam)]
pub struct Things<'w, 's> {
    all: Query<'w, 's, Lying, Or<(With<Button>, With<Spot>, With<Tip>)>>,
    parents: Query<'w, 's, &'static ChildOf>,
    layers: Query<'w, 's, &'static GlobalZIndex>,
    lists: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform), With<WheelScroll>>,
}

impl Things<'_, '_> {
    /// Everything on the pages that lie this high.
    pub fn on(&self, layer: i32) -> Vec<Thing> {
        let is_one = |e: Entity| self.all.get(e).is_ok_and(|(.., spot, _, _, tip, button)| button || spot.is_some() || tip.is_some_and(|t| !t.head.is_empty()));
        let mut all = Vec::new();
        for (e, node, at, vis, spot, first, from, ..) in &self.all {
            if !vis.get() || node.size().min_element() <= 1.0 || !is_one(e) {
                continue;
            }
            let (mut root, mut list, mut inside) = (e, None, false);
            for a in self.parents.iter_ancestors(e) {
                root = a;
                inside |= is_one(a);
                if list.is_none() && self.lists.contains(a) {
                    list = Some(a);
                }
            }
            if inside || self.layers.get(root).map_or(0, |z| z.0) != layer {
                continue;
            }
            let (scale, _, mid) = at.to_scale_angle_translation();
            let seen = list.and_then(|l| self.lists.get(l).ok()).is_none_or(|(n, at)| (mid.y - at.translation.y).abs() < n.size().y * 0.5);
            all.push(Thing { e, mid, half: node.size() * scale.abs() * 0.5, sideways: spot.is_some_and(|s| s.sideways), list, seen, first: first.copied(), from: from.map(|f| f.0) });
        }
        // (they come in the order they were made in, more or less: down and to the right is the one
        // that means something)
        all.sort_by(|a, b| a.mid.y.total_cmp(&b.mid.y).then(a.mid.x.total_cmp(&b.mid.x)));
        all
    }
}

/// From this one, that way: where the arrow goes. `None`: there is nothing there, or the thing he is
/// on wants it for itself.
pub fn step(all: &[Thing], from: usize, way: Vec2) -> Option<usize> {
    let here = all[from];
    if here.sideways && way.y == 0.0 {
        return None;
    }
    let among = |ok: &dyn Fn(&Thing) -> bool| {
        let some: Vec<usize> = (0..all.len()).filter(|i| *i != from && ok(&all[*i])).collect();
        let places: Vec<(Vec2, Vec2)> = some.iter().map(|i| (all[*i].mid, all[*i].half)).collect();
        next((here.mid, here.half), &places, way).map(|i| some[i])
    };
    // a list goes on within itself first, in view or not
    if let Some(i) = here.list.filter(|_| way.y != 0.0).and_then(|l| among(&|t| t.list == Some(l))) {
        return Some(i);
    }
    // from what he was led to, back to what he came from
    if let Some(i) = here.from.and_then(|e| all.iter().position(|t| t.e == e)).filter(|i| points_at(here.mid, all[*i].mid, way)) {
        return Some(i);
    }
    among(&|t| t.seen && (way.y == 0.0 || t.list.is_none() || t.list != here.list))
}

/// Which arrows go from this one to that one, the shortest way.
pub fn route(all: &[Thing], from: usize, to: usize) -> Option<Vec<Way>> {
    let mut came: Vec<Option<(usize, Way)>> = vec![None; all.len()];
    let mut next = std::collections::VecDeque::from([from]);
    while let Some(here) = next.pop_front().filter(|h| *h != to) {
        for way in Way::ALL {
            if let Some(there) = step(all, here, way.on_page()).filter(|t| *t != from && came[*t].is_none()) {
                came[there] = Some((here, way));
                next.push_back(there);
            }
        }
    }
    let mut ways = Vec::new();
    let mut at = to;
    while at != from {
        let (before, way) = came[at]?;
        ways.insert(0, way);
        at = before;
    }
    Some(ways)
}

/// Where the finger comes out, on a page he has not been to.
pub fn start(all: &[Thing]) -> Option<usize> {
    let here = |f: &dyn Fn(&Thing) -> bool| all.iter().position(|t| t.seen && f(t));
    let big = all.iter().map(|t| t.half.x * t.half.y).fold(0.0, f32::max);
    let open = all.iter().filter_map(|t| t.from).find_map(|e| here(&|t| t.e == e));
    here(&|t| t.first.is_some()).or(open).or_else(|| {
        // the biggest, and of several the one on the left
        let big: Vec<usize> = (0..all.len()).filter(|i| all[*i].seen && all[*i].half.x * all[*i].half.y > 0.9 * big).collect();
        big.into_iter().min_by(|a, b| (all[*a].mid.x + all[*a].mid.y * 3.0).total_cmp(&(all[*b].mid.x + all[*b].mid.y * 3.0)))
    })
}

/// Which of these (their middles, and half their sizes) is the next one that way: the nearest that
/// is straight on, and only if there is none of those, the nearest round the corner. (It has to be
/// that way at all: under the last of the quests on the title there is no button.)
fn next((from, half): (Vec2, Vec2), all: &[(Vec2, Vec2)], way: Vec2) -> Option<usize> {
    let across = way.perp().abs();
    let cost = |(to, size): &(Vec2, Vec2)| {
        let d = *to - from;
        let (along, off) = (d.dot(way), d.dot(across).abs());
        // (they stand side by side: not only by the corner of a crooked strip)
        let (a, b) = (half.dot(across), size.dot(across));
        let beside = a + b - off > 0.4 * a.min(b);
        // (what is round the corner lies that way with all of itself: a fader right across the page
        // is above the button under it, and not to its left)
        let clear = along > 0.8 * (half + size).dot(way.abs());
        (along > 4.0 && (beside || (clear && off < 2.4 * along + 60.0))).then(|| if beside { along + 0.02 * off } else { 1.0e5 + along + 2.5 * off })
    };
    all.iter().enumerate().filter_map(|(i, b)| Some((cost(b)?, i))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, i)| i)
}

/// One of many under each other, with no room in between.
pub fn is_a_line(half: Vec2) -> bool {
    half.x > 6.5 * half.y
}

/// More or less.
fn points_at(from: Vec2, to: Vec2, way: Vec2) -> bool {
    (to - from).normalize_or_zero().dot(way) > 0.5
}

/// Which of them is in this place, give or take: a page that is laid out again has the same button
/// in the same place.
fn in_place(all: &[Thing], at: Vec2) -> Option<usize> {
    nearest(all, at).filter(|i| (all[*i].mid - at).abs().cmple(all[*i].half + 12.0).all())
}

fn nearest(all: &[Thing], at: Vec2) -> Option<usize> {
    (0..all.len()).filter(|i| all[*i].seen).min_by(|a, b| all[*a].mid.distance(at).total_cmp(&all[*b].mid.distance(at)))
}

// ------------------------------------------------------------------ the finger

#[derive(Resource, Default)]
pub struct Finger {
    /// Somebody is pointing without a mouse.
    out: bool,
    on: Option<Entity>,
    /// Where that is, in pixels.
    at: Vec2,
    /// The page it is on; and it has not been out on this one yet.
    leaf: Option<Leaf>,
    fresh: bool,
    /// Where it was on the pages he may come back to, in shares of the window.
    left: Vec<(Leaf, Vec2)>,
    /// What it was led here from, and where it is being led to: that may not be laid out yet.
    home: Option<Entity>,
    led: Option<(Entity, Entity)>,
    pressed: Option<Entity>,
    /// It has just pressed something, or been told to go where there is nothing: for `glove.rs`.
    pub struck: bool,
    pub stopped: Option<Vec2>,
    /// Where the pointer lies. A knock on the desk is no hand on the mouse, and neither is a window
    /// that comes back to the front and says where the pointer is.
    lies: Option<Vec2>,
    /// Where it was when it was put away.
    put_away: Option<Vec2>,
}

impl Finger {
    pub fn on(&self) -> Option<Entity> {
        self.on
    }

    /// He points with this, and not with the mouse.
    pub fn is_out(&self) -> bool {
        self.out && self.leaf.is_some()
    }

    /// Where he is pointing, with whatever he does it, in the window's own units.
    pub fn pointer(&self, w: &Window) -> Option<Vec2> {
        if self.is_out() { self.on.map(|_| self.at / w.scale_factor().max(0.1)) } else { w.cursor_position() }
    }

    /// Somebody has the mouse in his hand.
    fn mouse(&mut self, at: Vec2) -> bool {
        let moved = at.distance(*self.lies.get_or_insert(at)) > 6.0;
        if moved {
            self.lies = Some(at);
        }
        moved
    }

    /// From this button to that one, if it is on this one; as soon as that one is there.
    pub fn lead(&mut self, from: Entity, to: Entity) {
        if self.on == Some(from) {
            self.led = Some((from, to));
        }
    }

    /// He writes with the keys now, and does not point: ENTER is the page's big button again.
    pub fn put_down(&mut self) {
        self.out = false;
    }

    /// He is being asked something else: it starts again where the page says.
    pub fn start_over(&mut self) {
        (self.on, self.home, self.led, self.fresh, self.at) = (None, None, None, true, FAR);
    }

    fn recall(&self, leaf: Leaf) -> Option<Vec2> {
        self.left.iter().find(|(l, _)| *l == leaf).map(|l| l.1)
    }

    fn remember(&mut self, leaf: Leaf, at: Vec2) {
        self.left.retain(|(l, _)| *l != leaf);
        self.left.push((leaf, at));
    }
}

/// No place on any page.
const FAR: Vec2 = Vec2::splat(-1.0e4);

/// For so long after a press it is not led on: ENTER struck twice is struck twice at the same
/// button, and does not do what the next one would.
pub const SETTLE: f32 = 0.35;

/// As long as the finger is out the pointer is nowhere: or the button it happens to lie on would be
/// lit as well.
fn lay_the_mouse_down(mut finger: ResMut<Finger>, mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    let Ok(mut w) = windows.single_mut() else { return };
    if finger.is_out() {
        if let Some(at) = w.cursor_position() {
            finger.put_away = Some(at);
            w.set_cursor_position(None);
        }
    } else if finger.put_away.is_some() {
        if let Some(at) = finger.put_away.take().filter(|_| finger.leaf.is_some() && w.cursor_position().is_none()) {
            w.set_cursor_position(Some(at));
        }
    }
}

fn no_pointer(finger: Res<Finger>, mut cursors: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    let Ok(mut c) = cursors.single_mut() else { return };
    let want = c.grab_mode == CursorGrabMode::None && !finger.is_out();
    if c.visible != want {
        c.visible = want;
    }
}

#[allow(clippy::too_many_arguments)]
fn point(
    mut acts: ResMut<Acts>,
    mut pointer: MessageReader<CursorMoved>,
    mut finger: ResMut<Finger>,
    (things, book): (Things, Book),
    mut touches: Query<&mut Interaction>,
    windows: Query<&Window, With<PrimaryWindow>>,
    curtain: Option<Res<crate::curtain::Curtain>>,
    desk: Res<Desk>,
) {
    let finger = &mut *finger;
    (finger.struck, finger.stopped) = (false, None);
    // (it lets go again)
    if let Some(mut i) = finger.pressed.take().and_then(|e| touches.get_mut(e).ok()) {
        i.set_if_neq(Interaction::None);
    }
    let moved = pointer.read().fold(false, |moved, m| finger.mouse(m.position) | moved);
    let leaf = book.leaf();
    if leaf.is_ground() {
        // (he looks round with the mouse: on the next page the first arrow brings it out again)
        finger.out &= acts.on_pad();
        (finger.on, finger.leaf) = (None, None);
        finger.left.clear();
        return;
    }
    let was = finger.out;
    if acts.on_pad() {
        finger.out = true;
    } else if moved || acts.mouse_came() {
        finger.out = false;
    } else if acts.way().is_some() {
        finger.out = true;
    }
    if finger.leaf != Some(leaf) {
        let window = windows.single().map_or(Vec2::ONE, |w| w.physical_size().as_vec2().max(Vec2::ONE));
        if let Some(old) = finger.leaf.filter(|old| old.keeps() && finger.on.is_some()) {
            finger.remember(old, finger.at / window);
        }
        (finger.on, finger.home, finger.led, finger.fresh) = (None, None, None, true);
        finger.leaf = Some(leaf);
        finger.at = finger.recall(leaf).map_or(FAR, |at| at * window);
    }
    if !finger.out || !super::front::in_sight(curtain) {
        finger.on = None;
        finger.fresh |= !finger.out;
        return;
    }

    let all = things.on(leaf.layer());
    if let Some((from, to)) = finger.led {
        if finger.on != Some(from) || !touches.contains(to) {
            finger.led = None;
        } else if all.iter().any(|t| t.e == to) {
            (finger.on, finger.home, finger.led) = (Some(to), Some(from), None);
        }
    }
    let is = |e: Option<Entity>| e.and_then(|e| all.iter().position(|t| t.e == e));
    let shown = || all.iter().position(|t| t.first.is_some_and(|f| f.shown));
    let lit = |i: usize| touches.get(all[i].e).is_ok_and(|t| *t != Interaction::None);
    // where it was; or, if that has gone, whatever stands there now, or what it was led here from
    let (kept, fresh, pad) = (is(finger.on), finger.fresh, acts.on_pad());
    let here = kept.or_else(|| {
        if fresh {
            // (what the pointer was on, when he let go of that to take the arrows. The mouse of
            // somebody with a pad lies where it was forgotten)
            let pointed = (0..all.len()).find(|i| !was && !pad && lit(*i));
            pointed.or_else(shown).or_else(|| in_place(&all, finger.at)).or_else(|| start(&all))
        } else {
            shown().or_else(|| in_place(&all, finger.at)).or_else(|| is(finger.home)).or_else(|| nearest(&all, finger.at))
        }
    });
    let Some(mut here) = here else {
        finger.on = None;
        return;
    };
    // the first arrow says where it is, unless one can see that already
    let plain = kept.is_some() || !fresh || lit(here) || all[here].first.is_some_and(|f| f.shown);
    finger.fresh = false;
    if let Some(way) = acts.way().map(|w| w.on_page()).filter(|w| !(all[here].sideways && w.y == 0.0)) {
        acts.take_way();
        match step(&all, here, way).filter(|_| plain) {
            Some(to) => {
                here = to;
                if all[to].from != finger.home {
                    finger.home = None;
                }
                desk.say(Cmd::Play(Cue::new(Sfx::Hover)));
            }
            None => finger.stopped = plain.then_some(way),
        }
    }
    let on = all[here];
    (finger.on, finger.at) = (Some(on.e), on.mid);

    // (used up: the same ENTER was LAUNCH, or CONNECT. And the press that picks the pad up off the
    // sofa only shows him where he is)
    let yes = acts.take(Act::Yes) && (was || !acts.on_pad());
    if let Ok(mut i) = touches.get_mut(on.e) {
        *i = if yes { Interaction::Pressed } else { Interaction::Hovered };
        if yes {
            finger.pressed = Some(on.e);
            finger.struck = true;
        }
    }
}

/// A list that is longer than the page goes along with the finger; and the stick that looks round
/// turns it by itself, and leaves the finger on something that can be seen.
fn along_the_list(
    time: Res<Time<Real>>,
    acts: Res<Acts>,
    book: Book,
    things: Things,
    mut finger: ResMut<Finger>,
    mut lists: Query<(Entity, &mut ScrollPosition, &ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<WheelScroll>>,
) {
    if !finger.is_out() || lists.is_empty() {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    let all = things.on(book.leaf().layer());
    let on = finger.on.and_then(|e| all.iter().find(|t| t.e == e)).copied();
    // the list he is in, or else the only one there is
    let which = on.and_then(|t| t.list).or_else(|| all.iter().find_map(|t| t.list));
    let Some((list, mut pos, node, at, _)) = which.and_then(|l| lists.get_mut(l).ok()).filter(|l| l.4.get()) else { return };
    let k = node.inverse_scale_factor;
    let most = ((node.content_size.y - node.size.y) * k).max(0.0);
    let turned = acts.scroll;
    let mut to = pos.y;
    if turned != 0.0 {
        to += turned * turned.abs() * SCROLL_SPEED * dt;
    } else if let Some(t) = on.filter(|t| t.list == Some(list)) {
        // so far, and a row more, to see that it goes on
        let (low, high) = (at.translation.y - node.size.y * 0.5, at.translation.y + node.size.y * 0.5);
        let room = t.half.y * 3.0;
        let off = (t.mid.y + room - high).max(0.0) - (low - (t.mid.y - room)).max(0.0);
        to += off * k * (1.0 - (-16.0 * dt).exp());
    }
    let to = to.clamp(0.0, most);
    if (pos.y - to).abs() > 0.05 {
        pos.y = to;
    }
    if turned != 0.0 {
        if let Some(t) = on.filter(|t| t.list == Some(list) && !t.seen) {
            let seen: Vec<Thing> = all.iter().filter(|o| o.list == Some(list) && o.seen).copied().collect();
            if let Some(i) = nearest(&seen, t.mid) {
                (finger.on, finger.at) = (Some(seen[i].e), seen[i].mid);
            }
        }
    }
}

/// On the title: the arrow that points from QUESTS at TOMES once went to QUIT, which is nearer and
/// one row down, and ENTER did the rest. From the till an arrow to the left finds every book. And
/// what a hand on the mouse is, and what is not.
pub fn self_check() -> Result<(), String> {
    super::glove::check()?;
    let place = |x: f32, y: f32, w: f32, h: f32| (Vec2::new(x, y), Vec2::new(w, h) * 0.5);
    let title = [("LAUNCH", place(236.0, 421.0, 374.0, 84.0)), ("DAILY", place(130.0, 494.0, 164.0, 32.0)), ("HOST", place(122.0, 544.0, 148.0, 32.0)), ("JOIN", place(284.0, 543.0, 142.0, 32.0)), ("TOMES", place(122.0, 592.0, 148.0, 34.0)), ("QUESTS", place(288.0, 592.0, 148.0, 34.0)), ("SETTINGS", place(98.0, 640.0, 104.0, 30.0)), ("QUIT", place(201.0, 639.0, 66.0, 30.0))];
    let mut world = World::new();
    let mut thing = |(mid, half): (Vec2, Vec2)| Thing { e: world.spawn_empty().id(), mid, half, sideways: false, list: None, seen: true, first: None, from: None };
    let mut all: Vec<Thing> = title.iter().map(|t| thing(t.1)).collect();
    for (from, way, want) in [("QUESTS", Vec2::NEG_X, "TOMES"), ("TOMES", Vec2::X, "QUESTS"), ("QUESTS", Vec2::NEG_Y, "JOIN"), ("LAUNCH", Vec2::Y, "DAILY"), ("DAILY", Vec2::Y, "HOST"), ("QUESTS", Vec2::Y, "QUIT"), ("QUIT", Vec2::NEG_X, "SETTINGS"), ("JOIN", Vec2::NEG_Y, "LAUNCH"), ("SETTINGS", Vec2::X, "QUIT"), ("LAUNCH", Vec2::NEG_Y, "")] {
        let here = title.iter().position(|b| b.0 == from).unwrap_or(0);
        let got = step(&all, here, way).map_or("", |i| title[i].0);
        if got != want {
            return Err(format!("the arrow {way} from {from} goes to '{got}', not '{want}'"));
        }
    }
    // the biggest is where it starts, unless something says it is
    if start(&all) != Some(0) {
        return Err("the finger does not come out on LAUNCH".into());
    }
    all[4].first = Some(First::default());
    if start(&all) != Some(4) {
        return Err("the finger does not start on what says FIRST".into());
    }
    let till = Vec2::new(960.0, 483.0);
    for book in [Vec2::new(82.0, 230.0), Vec2::new(787.0, 230.0), Vec2::new(82.0, 512.0), Vec2::new(723.0, 512.0)] {
        if !points_at(till, book, Vec2::NEG_X) || points_at(till, book, Vec2::X) || points_at(till, book, Vec2::Y) {
            return Err(format!("the way back from the till to the book at {book} is not to the left"));
        }
    }
    // a list of ten rows of which four are in view, a button under it that is nearer than the fifth,
    // and one beside it
    let list = thing(place(0.0, 0.0, 1.0, 1.0)).e;
    let mut page: Vec<Thing> = (0..10).map(|i| thing(place(700.0, 100.0 + 34.0 * i as f32, 400.0, 34.0))).collect();
    for (i, t) in page.iter_mut().enumerate() {
        (t.list, t.seen) = (Some(list), i < 4);
    }
    page.push(thing(place(700.0, 228.0, 120.0, 30.0)));
    page.push(thing(place(200.0, 150.0, 120.0, 30.0)));
    for (from, way, want, why) in [
        (3, Vec2::Y, Some(4), "down the list, past the edge of the page"),
        (9, Vec2::Y, None, "off the end of the list, with nothing under it that far down"),
        (0, Vec2::NEG_Y, None, "up from the first row"),
        (10, Vec2::NEG_Y, Some(3), "back up into it, to a row that can be seen"),
        (2, Vec2::NEG_X, Some(11), "out of it to the side"),
        (11, Vec2::X, Some(1), "and in again"),
    ] {
        let got = step(&page, from, way);
        if got != want {
            return Err(format!("a list: {why} is {got:?}, not {want:?}"));
        }
    }
    // the control panel: tabs on the left, faders across the page that keep LEFT and RIGHT for
    // themselves, and one button at the foot of it. Who has no bumper to turn a page with gets to the
    // tabs from there
    let mut panel: Vec<Thing> = (0..6).map(|i| thing(place(222.0, 235.0 + 48.0 * i as f32, 92.0, 32.0))).collect();
    panel.extend((0..6).map(|i| Thing { sideways: true, ..thing(place(745.0, 227.0 + 53.0 * i as f32, 654.0, 44.0)) }));
    panel.push(thing(place(1026.0, 632.0, 152.0, 38.0)));
    for (from, way, want) in [(12, Vec2::NEG_X, Some(5)), (11, Vec2::Y, Some(12)), (12, Vec2::NEG_Y, Some(11)), (5, Vec2::X, Some(11)), (0, Vec2::X, Some(6)), (6, Vec2::NEG_X, None)] {
        let got = step(&panel, from, way);
        if got != want {
            return Err(format!("the control panel: {way} from {from} is {got:?}, not {want:?}"));
        }
    }
    // and the quests, which lie up and to the right of the button they came out from under
    let quests = title.iter().position(|b| b.0 == "QUESTS").unwrap_or(0);
    let mut both = all.clone();
    for i in 0..16 {
        both.push(Thing { list: Some(list), from: Some(all[quests].e), ..thing(place(712.0, 95.0 + 33.5 * i as f32, 380.0, 33.5)) });
    }
    for (from, way, want) in [(8, Vec2::Y, Some(9)), (23, Vec2::Y, None), (8, Vec2::NEG_X, Some(quests)), (20, Vec2::NEG_X, Some(quests)), (8, Vec2::NEG_Y, None)] {
        let got = step(&both, from, way);
        if got != want {
            return Err(format!("the quests: {way} from line {} is {got:?}, not {want:?}", from - 7));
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
