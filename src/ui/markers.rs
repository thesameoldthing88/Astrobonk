//! WHAT IS OVER THE HORIZON. The planet is a ball: most of what matters is on the other side
//! of it. Round the rim of the glass, a patch for each thing worth walking to and each thing
//! worth running from, with an arrow on the side it lies and how far it is to walk there.
//!
//! The big ones (a boss, a teammate who is down, the way out, the cache something dropped)
//! always show, with their name. The rest are small, and only the nearest few of a kind: a rim
//! full of chests is not information.
//!
//! A marker stays at the edge. What hangs under the clock pushes one that points straight ahead
//! down a little while it is only the clock or one line, and out to the side when it is more than
//! that: the ground in front of him is the last place for a sign. It glides there and back, and
//! never stops over anything that is written on the glass, nor over another marker or its words:
//! one with a name goes along the rim until there is room (its arrow still says which way), and a
//! small one stays away for as long as there is none ([`self_check`]).
//!
//! First who, then where: while a boss's name is slapped down half as large again, whatever it lies
//! on is not shown, his own marker neither, until it has gone up to where it lives.

use super::hud::RIM;
use super::kit::{legible, Kit, Motion, Nest, Sticker, CREAM, GOLD, MINT, PINK, SKY, VIOLET};
use super::patches::{Patch, Sign};
use crate::config::EDGE_MARKER_OCCLUDER_INSET;
use crate::interact::InteractKind;
use crate::player::{LocalPlayer, Player, PlayerRig};
use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;

const POOL: usize = 12;
/// How many of one kind of small thing: chests come in twos, the rest one at a time.
fn of_a_kind(s: Sign) -> usize {
    if s == Sign::Chest {
        2
    } else {
        1
    }
}
const BIG: f32 = 46.0;
const SMALL: f32 = 32.0;
/// The words under a marker, and the arrow beside it, hang this far off its patch.
const ARM: f32 = 11.0;

/// One marker, its middle at its own translation.
#[derive(Component)]
pub struct Marker(usize);
#[derive(Component)]
pub struct MarkerPatch(usize);
#[derive(Component)]
pub struct MarkerArrow(usize);
#[derive(Component)]
pub struct MarkerWords(usize);

pub fn spawn(root: &mut Nest, kit: &Kit) {
    for i in 0..POOL {
        // no size of its own: everything hangs off the point it marks
        root.spawn((
            Marker(i),
            Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Px(0.0), height: Val::Px(0.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
            UiTransform::default(),
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            let (n, img) = kit.patch(Patch::Sign(Sign::Pointer), 26.0);
            p.spawn((MarkerArrow(i), Node { position_type: PositionType::Absolute, ..n }, img, UiTransform::default()));
            let (n, img) = kit.patch(Patch::Sign(Sign::Chest), BIG);
            p.spawn((MarkerPatch(i), Node { position_type: PositionType::Absolute, ..n }, img, UiTransform::default()));
            p.spawn((MarkerWords(i), Sticker::new("", 14.0, CREAM), Node { position_type: PositionType::Absolute, ..default() }, UiTransform::default()));
        });
    }
}

/// Which thing it is, from one frame to the next: the thing itself, or whose Beacon.
type Key = (Option<Entity>, u8);

/// Something worth pointing at.
struct Target {
    key: Key,
    at: Vec3,
    sign: Sign,
    name: &'static str,
    color: Color,
    big: bool,
    walk: f32,
}

/// What a marker showed last, so nothing is written twice.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Drawn {
    sign: Option<Sign>,
    name: &'static str,
    danger: bool,
    metres: i32,
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_edge_markers(
    (ui_scale, save, kit, phase): (Res<UiScale>, Res<crate::save::MetaSave>, Res<Kit>, Res<crate::run::RunPhase>),
    camera: Query<(&Camera, &GlobalTransform), With<PlayerRig>>,
    me: Query<(&Player, &crate::run::PlayerState), With<LocalPlayer>>,
    q_boss: Query<(Entity, &Transform, &crate::enemies::Boss, Option<&crate::bosses::Fight>)>,
    q_inter: Query<(Entity, &Transform, &crate::interact::Interactable)>,
    q_charge: Query<(Entity, &Transform, &crate::interact::ChargeShrine)>,
    planet: Option<Res<crate::planet::CurrentPlanet>>,
    mut markers: Query<(&Marker, &mut UiTransform, &mut Visibility)>,
    mut patches: Query<(&MarkerPatch, &mut ImageNode, &mut UiTransform), (Without<Marker>, Without<MarkerArrow>)>,
    mut arrows: Query<(&MarkerArrow, &mut ImageNode, &mut UiTransform), Without<Marker>>,
    mut words: Query<(&MarkerWords, &mut Sticker, &mut UiTransform), (Without<Marker>, Without<MarkerPatch>, Without<MarkerArrow>)>,
    (role, mine, squad): (Res<crate::net::NetRole>, Res<crate::net::MyPlayerId>, super::coop_hud::Squad),
    (time, strips): (Res<Time<Real>>, Query<(&super::radio::Strip, &ComputedNode, &UiGlobalTransform)>),
    (tray, purse, dial, eclipse): (Query<&ComputedNode, With<super::tray::Tray>>, Query<&ComputedNode, With<super::hud::Purse>>, Query<&Visibility, (With<super::chips::Dial>, Without<Marker>)>, Query<(&ComputedNode, &UiGlobalTransform), With<crate::events::eclipse::Behold>>),
    (boss_bar, plate, strip, prompt, papers): (
        Query<&Visibility, (With<super::hud::BossBar>, Without<Marker>)>,
        Query<(&ComputedNode, &Motion), With<super::hud::BossPatch>>,
        Query<(&ComputedNode, &UiGlobalTransform), With<super::coop_hud::SquadStrip>>,
        Query<&Children, With<super::hud::PromptBox>>,
        Query<(&ComputedNode, &UiGlobalTransform)>,
    ),
    // what is on each of them, and where each of them was
    mut kept: Local<([Drawn; POOL], Vec<Kept>)>,
) {
    let (drawn, slid) = &mut *kept;
    let (Ok((cam, cam_tf)), Ok((me, ps))) = (camera.single(), me.single()) else { return };
    let Some(size) = cam.logical_viewport_size() else { return };
    let danger = legible(save.accessibility.palette.danger(), 3.0);
    // The planet hides what is over its limb even when it projects inside the viewport (a
    // boss or teleporter 40-200 m ahead does): that is the marker's main job (M22).
    let eye = cam_tf.translation();
    let ui = ui_scale.0.max(0.01);
    let radius = planet.as_ref().map_or(20.0, |p| p.radius);
    let walk = |at: Vec3| crate::sphere::arc_dist(me.dir, at.normalize_or(me.dir), radius);

    let mut targets: Vec<Target> = Vec::new();
    // (nothing to walk to while he is reading)
    let reading = matches!(*phase, crate::run::RunPhase::LevelUp | crate::run::RunPhase::Modal | crate::run::RunPhase::Paused);
    for (e, tf, boss, _) in q_boss.iter().filter(|_| !reading) {
        // (who is under the ground is looked for on top of it: that is where he comes out)
        let up = tf.translation.normalize_or(me.dir);
        let at = up * tf.translation.length().max(planet.as_ref().map_or(0.0, |p| p.surface(up) + 1.0));
        targets.push(Target { key: (Some(e), 0), at, sign: Sign::Boss, name: if boss.kind.def().is_stage_boss { "BOSS" } else { "BIG ONE" }, color: danger, big: true, walk: walk(at) });
    }
    // A teammate's Beacon: the far side of a planet is exactly where a flare can't be seen
    // (§11: "visible from anywhere"), and a marker is how you find it.
    let mates = super::coop_hud::squad_view(&role, &mine, &squad).1;
    for m in mates.iter().filter(|m| m.calling() && !reading) {
        let Some(at) = m.pos else { continue };
        targets.push(Target { key: (None, m.pid), at, sign: Sign::Sos, name: ["P1 DOWN", "P2 DOWN", "P3 DOWN", "P4 DOWN"][m.pid.min(3) as usize], color: GOLD, big: true, walk: walk(at) });
    }
    let mut small: Vec<Target> = Vec::new();
    // (nothing to walk to it with; and while somebody great makes his entrance, nobody points at a chest)
    let bar_is_up = boss_bar.iter().any(|v| *v != Visibility::Hidden);
    let entrance = q_boss.iter().any(|(_, _, b, f)| f.is_some_and(|f| crate::bosses::coming(b.kind, f))) || bar_is_up && plate.iter().any(|(_, m)| m.size > 1.02);
    let idle = reading || ps.dead || entrance;
    for (e, tf, inter) in &q_inter {
        if inter.used || idle {
            continue;
        }
        let (sign, name, color, big) = match inter.kind {
            InteractKind::Teleporter => (Sign::Portal, "THE DOOR", MINT, true),
            InteractKind::RewardChest => (Sign::Cache, "CACHE", GOLD, true),
            InteractKind::Chest => (Sign::Chest, "", GOLD, false),
            InteractKind::ShadyGuy => (Sign::Vendor, "", VIOLET, false),
            InteractKind::Cage => (Sign::Cage, "", PINK, false),
            _ => continue, // the other shrines are found by walking into them
        };
        let at = tf.translation;
        let t = Target { key: (Some(e), 0), at, sign, name, color, big, walk: walk(at) };
        if big { &mut targets } else { &mut small }.push(t);
    }
    small.extend(q_charge.iter().filter(|(.., s)| !s.done && !idle).map(|(e, tf, _)| Target { key: (Some(e), 0), at: tf.translation, sign: Sign::Shrine, name: "", color: SKY, big: false, walk: walk(tf.translation) }));
    small.sort_by(|a, b| a.walk.total_cmp(&b.walk));

    let inv = cam_tf.affine().inverse();
    let room = size / ui;
    let across = |c: Option<&ComputedNode>| c.map_or(Vec2::ZERO, |c| c.size() * c.inverse_scale_factor());
    // the clock, and whatever hangs under it, which comes and goes
    let mid = room.x * 0.5;
    let mut hung = Rect::new(mid - 104.0, 0.0, mid + 104.0, 74.0);
    let boss = plate.iter().next().filter(|_| bar_is_up);
    let plate = |n: &ComputedNode, low: f32, size: f32| Rect::from_center_size(Vec2::new(mid, 92.0 + low), Vec2::new(across(Some(n)).x, 48.0) * size);
    if let Some((n, _)) = boss {
        hung = hung.union(plate(n, 0.0, 1.0));
    }
    let announced = boss.filter(|(_, m)| m.size > 1.01).map(|(n, m)| plate(n, m.nudge.y, m.size));
    for r in strips.iter().filter(|(s, ..)| s.is_open()).filter_map(|(_, n, at)| super::place_of(n, at)) {
        hung = hung.union(r);
    }
    let tray = across(tray.iter().next()).max(Vec2::new(240.0, 86.0));
    let purse = across(purse.iter().next()).max(Vec2::new(120.0, 100.0));
    let taken = [
        // Milo, and the chips over his tube
        Rect::new(0.0, room.y - 132.0, 392.0, room.y),
        // the dial over his head, when he can blink
        Rect::new(0.0, room.y - 268.0, if dial.iter().any(|v| *v != Visibility::Hidden) { 110.0 } else { 0.0 }, room.y),
        // the tray, however much is in it
        Rect::new(room.x - RIM - tray.x, room.y - tray.y - super::tray::LIFT, room.x, room.y),
        // the tally, which is as wide as he is rich
        Rect::new(room.x - RIM - purse.x - 12.0, 0.0, room.x, purse.y + 14.0),
        hung,
        // the level, or what it says there while we are down
        if ps.dead { Rect::new(room.x * 0.5 - 280.0, room.y - 240.0, room.x * 0.5 + 280.0, room.y) } else { Rect::new(room.x * 0.5 - 34.0, room.y - 70.0, room.x * 0.5 + 34.0, room.y) },
        // the squad
        strip.iter().filter_map(|(n, at)| super::place_of(n, at)).fold(Rect::default(), |_, r| Rect::new(0.0, 0.0, r.max.x, r.max.y)),
        // the best thing in the sky, while it is there
        eclipse.iter().filter_map(|(n, at)| super::place_of(n, at)).fold(Rect::default(), |_, r| r),
        // and what there is to do right here
        prompt.iter().flatten().filter_map(|e| papers.get(*e).ok()).filter_map(|(n, at)| super::place_of(n, at)).fold(Rect::default(), |_, r| r),
    ];
    // (more than a line under the clock, and there is no going under it)
    let deep = (hung.max.y > room.y * 0.2).then_some(4);
    let mut out: Vec<Placed> = Vec::new();
    let mut kinds: Vec<Sign> = Vec::new();
    for t in targets.into_iter().chain(small) {
        if out.len() >= POOL {
            break;
        }
        if !t.big && kinds.iter().filter(|k| **k == t.sign).count() >= of_a_kind(t.sign) {
            continue;
        }
        // on screen, in front and not behind the planet? then he can see it himself
        if let Ok(v) = cam.world_to_viewport(cam_tf, t.at) {
            if v.cmpge(Vec2::ZERO).all() && v.cmple(size).all() {
                // The planet as a ball at its mean radius, or lower where the target stands
                // in a crater, so the ground it stands on never hides it.
                let hidden = planet.as_ref().is_some_and(|p| {
                    let r = p.radius.min(p.surface(t.at.normalize_or_zero())) - EDGE_MARKER_OCCLUDER_INSET;
                    segment_hits_sphere(eye, t.at, r)
                });
                if !hidden {
                    // seen, but still one of its kind: the next nearest does not take its place
                    kinds.push(t.sign);
                    continue;
                }
            }
        }
        // which way it lies, across the glass; behind the camera, the way that turns towards it
        let local = inv.transform_point3(t.at);
        let mut way = Vec2::new(local.x, -local.y);
        if local.z > 0.0 {
            way = -way;
        }
        let way = way.try_normalize().unwrap_or(Vec2::Y);
        let half = if t.big { BIG } else { SMALL } * 0.5;
        let was = slid.iter().find(|k| k.key == t.key);
        let Some(spot) = place(way, room, half, t.name, &out, &Pushed { taken: &taken, deep, was: was.map(|w| w.spot.push), side: was.map_or(0.0, |w| w.spot.side) }) else { continue };
        kinds.push(t.sign);
        if announced.is_some_and(|name| meet(name, spot.words) || meet(name, Rect::from_center_half_size(spot.at, Vec2::splat(half + ARM)))) {
            continue;
        }
        // however far it has been pushed off its own place, it does not get there at once
        let by = spot.at - spot.own;
        let k = 1.0 - (-13.0 * time.delta_secs().min(0.1)).exp();
        let by = was.map_or(by, |was| if was.by.distance(by) < 0.5 { by } else { was.by.lerp(by, k) });
        let rim = Vec2::splat(RIM + ARM + half);
        out.push(Placed { shown: (spot.own + by).clamp(rim, room - rim), t, by, way, half, spot });
    }
    *slid = out.iter().map(|o| Kept { key: o.t.key, by: o.by, spot: o.spot }).collect();

    // and draw them, writing only what is different
    let now: [Drawn; POOL] = std::array::from_fn(|i| out.get(i).map(|o| Drawn { sign: Some(o.t.sign), name: o.t.name, danger: o.t.color == danger, metres: paces(o.t.walk) }).unwrap_or_default());
    let was = std::mem::replace(drawn, now);
    let repaint = |i: usize| (was[i].sign, was[i].name, was[i].danger) != (now[i].sign, now[i].name, now[i].danger);
    for (m, mut tf, mut vis) in &mut markers {
        let Some(o) = out.get(m.0) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        // whole units: a picture sliding along the rim by fractions of a pixel shimmers
        tf.set_if_neq(UiTransform::from_translation(Val2::px(o.shown.x.round(), o.shown.y.round())));
        vis.set_if_neq(Visibility::Inherited);
    }
    for (m, mut img, mut tf) in &mut patches {
        let Some(o) = out.get(m.0).filter(|_| repaint(m.0)) else { continue };
        *img = kit.patch_image(Patch::Sign(o.t.sign));
        if now[m.0].danger {
            img.color = danger;
        }
        tf.set_if_neq(UiTransform::from_scale(Vec2::splat(o.half * 2.0 / BIG)));
    }
    for (m, mut img, mut tf) in &mut arrows {
        let Some(o) = out.get(m.0) else { continue };
        if repaint(m.0) {
            img.color = o.t.color.mix(&Color::WHITE, 0.10);
        }
        // the arrow is drawn pointing up; a hundred and twenty-eight ways is as fine as it needs
        let step = std::f32::consts::TAU / 128.0;
        let turn = (o.way.to_angle() / step).round() * step;
        let off = Vec2::from_angle(turn) * (o.half + 8.0);
        let size = if o.t.big { 1.0 } else { 0.72 };
        tf.set_if_neq(UiTransform { translation: Val2::px(off.x, off.y), scale: Vec2::splat(size), rotation: Rot2::radians(turn + std::f32::consts::FRAC_PI_2) });
    }
    for (m, mut s, mut tf) in &mut words {
        let Some(o) = out.get(m.0) else { continue };
        if repaint(m.0) || was[m.0].metres != now[m.0].metres {
            let far = format!("{} m", now[m.0].metres.max(1));
            Sticker::say(&mut s, if o.t.name.is_empty() { far } else { format!("{} {far}", o.t.name) });
            Sticker::paint(&mut s, if now[m.0].danger { legible(danger.mix(&CREAM, 0.35), 5.0) } else { CREAM });
        }
        let off = beside(o.spot.at, o.half, o.t.name, room);
        tf.set_if_neq(UiTransform::from_translation(Val2::px(off.x, off.y)));
    }
}

/// Where the words go: on the side of the patch that is away from the edge of the glass.
fn beside(at: Vec2, half: f32, name: &str, room: Vec2) -> Vec2 {
    let y = if at.y > room.y * 0.5 { -(half + 9.0) } else { half + 9.0 };
    let x = match () {
        _ if name.is_empty() => 0.0,
        _ if at.x < 100.0 => 34.0,
        _ if at.x > room.x - 100.0 => -34.0,
        _ => 0.0,
    };
    Vec2::new(x, y)
}

/// Half as wide as they are: a letter is about nine wide, and no way here takes four figures.
fn girth(name: &str) -> f32 {
    4.6 * (name.len() + if name.is_empty() { 5 } else { 6 }) as f32
}

/// A target, and where on the glass it goes.
struct Placed {
    t: Target,
    spot: Spot,
    /// Where it is on its way there, and how far that is from its own place.
    shown: Vec2,
    by: Vec2,
    way: Vec2,
    half: f32,
}

/// The place found for a marker.
#[derive(Clone, Copy)]
struct Spot {
    /// Its own: where it would be with the glass to itself.
    own: Vec2,
    at: Vec2,
    /// What its words cover there.
    words: Rect,
    /// Which way it was pushed off what is written on the glass, and to which side of its own
    /// place (-1, 0, 1) it went for a neighbour's sake: it does not change its mind on every step.
    push: Vec2,
    side: f32,
}

/// What is remembered of a marker from one frame to the next.
pub struct Kept {
    key: Key,
    by: Vec2,
    spot: Spot,
}

/// What there is to keep off.
struct Pushed<'a> {
    taken: &'a [Rect],
    /// Which of them hangs so far down that a marker goes round it, never under it.
    deep: Option<usize>,
    /// Its `push` and `side` the last time.
    was: Option<Vec2>,
    side: f32,
}

/// How far, as somebody would say it: to the metre when it is close, in fives and tens further
/// off. (Every metre of every marker, written out as he runs, is also a text laid out again on
/// most frames of the run.)
fn paces(walk: f32) -> i32 {
    let step = match walk {
        w if w < 30.0 => 1.0,
        w if w < 100.0 => 5.0,
        _ => 10.0,
    };
    ((walk / step).round() * step) as i32
}

/// Where on the rim: out along `way` as far as it goes, off what is written there, and then along
/// the rim until neither its patch nor its words are on those of a marker that is there already.
/// `None` for a small one with no such place near; one with a name gets the next best.
fn place(way: Vec2, room: Vec2, half: f32, name: &str, placed: &[Placed], pushed: &Pushed) -> Option<Spot> {
    let mid = room * 0.5;
    let on_rim = |a: f32| {
        let d = Vec2::from_angle(a);
        let b = mid - Vec2::splat(RIM + ARM + half);
        mid + d * (b.x / d.x.abs().max(1e-4)).min(b.y / d.y.abs().max(1e-4))
    };
    // (its words are wider than the patch they stand under)
    let girth = girth(name);
    let grown = Vec2::new(girth.max(half + 8.0), half + 8.0);
    let from = way.to_angle();
    let own = on_rim(from);
    // a few degrees at a time, to both sides; the other side only when it is a good deal nearer
    let (lean, lag) = if pushed.side == 0.0 { (1.0, 0) } else { (pushed.side, 2) };
    let last: i32 = if name.is_empty() { 11 } else { 41 };
    let mut tight = None;
    for k in 0..=last + lag {
        for turn in [k, lag - k].into_iter().take(if k > lag { 2 } else { 1 }).filter(|t| t.abs() <= last) {
            let start = on_rim(from + lean * turn as f32 * 0.075);
            let at = clear_of(pushed, grown, start, room);
            if placed.iter().any(|p| p.spot.at.distance(at) <= p.half + half + 14.0) {
                continue;
            }
            let words = Rect::from_center_half_size(at + beside(at, half, name, room), Vec2::new(girth, 9.0));
            let spot = Spot { own, at, words, push: at - start, side: lean * turn.signum() as f32 };
            if !placed.iter().any(|p| spot.on(half, p)) {
                return Some(spot);
            }
            tight = tight.or(Some(spot));
        }
    }
    tight.filter(|_| !name.is_empty())
}

impl Spot {
    /// Would one of `half` a size, here, be printed over that one? Its words, or its patch.
    fn on(&self, half: f32, p: &Placed) -> bool {
        let square = |at: Vec2, half: f32| Rect::from_center_half_size(at, Vec2::splat(half));
        meet(self.words, p.spot.words) || meet(self.words, square(p.spot.at, p.half)) || meet(square(self.at, half), p.spot.words)
    }
}

/// Do they overlap?
fn meet(a: Rect, b: Rect) -> bool {
    a.min.cmplt(b.max).all() && b.min.cmplt(a.max).all()
}

/// The corners and the top and bottom middles belong to the rest of the HUD: a marker that would
/// land on it stops at its edge instead. The way out of one thing may lead into the next (at 150 %
/// nothing fits between a boss's name and the tally), and then it is not the way.
fn clear_of(from: &Pushed, grown: Vec2, start: Vec2, room: Vec2) -> Vec2 {
    let on = |p: Vec2| {
        let there = from.taken.iter().enumerate().filter(|(_, r)| r.width() > 0.0);
        there.map(|(i, r)| (i, Rect::from_corners(r.min - grown, r.max + grown))).find(|(_, r)| p.cmpgt(r.min).all() && p.cmplt(r.max).all())
    };
    // the shortest way; the same as last time, unless another is a good deal shorter
    let cost = |to: Vec2| to.distance(start) - if from.was.is_some_and(|w| w.dot(to - start) > 0.6 * w.length() * to.distance(start)) { 70.0 } else { 0.0 };
    let (mut here, mut best) = (vec![start], None::<Vec2>);
    for _ in 0..4 {
        for p in std::mem::take(&mut here) {
            let Some((i, r)) = on(p) else {
                best = best.filter(|b| cost(*b) <= cost(p)).or(Some(p));
                continue;
            };
            // out by any side that is not the side of the screen
            let ways = [
                (r.min.x > 0.0, Vec2::new(r.min.x, p.y)),
                (r.max.x < room.x, Vec2::new(r.max.x, p.y)),
                (r.min.y > 0.0, Vec2::new(p.x, r.min.y)),
                (r.max.y < room.y && from.deep != Some(i), Vec2::new(p.x, r.max.y)),
            ];
            here.extend(ways.into_iter().filter(|w| w.0).map(|w| w.1));
        }
    }
    best.unwrap_or(start)
}

/// Whichever way a thing lies and however large the writing is: its marker is on the glass, and on
/// nothing else that is there. Nor on another marker, when half a dozen lie the same way; and of
/// those with a name none is left out.
pub fn self_check() -> Result<(), String> {
    let crowd = [(Sign::Boss, "BIG ONE", 0.0), (Sign::Boss, "BIG ONE", 0.05), (Sign::Portal, "THE DOOR", -0.08), (Sign::Chest, "", 0.1), (Sign::Chest, "", -0.1), (Sign::Shrine, "", 0.03)];
    for ui in [0.75, 1.0, 1.25, 1.5] {
        let room = Vec2::new(1280.0, 720.0) / ui;
        let mid = room.x * 0.5;
        let (clock, boss) = (Rect::new(mid - 104.0, 0.0, mid + 104.0, 74.0), Rect::new(mid - 248.0, 0.0, mid + 248.0, 116.0));
        let prompt = Rect::new(mid - 160.0, room.y - 134.0, mid + 160.0, room.y - 88.0);
        for (hung, squad, prompt) in [(clock, Rect::default(), prompt), (boss, Rect::default(), prompt), (clock, Rect::new(0.0, 0.0, 300.0, 175.0), prompt), (boss, Rect::new(0.0, 0.0, 300.0, 175.0), Rect::default())] {
            let taken = [
                Rect::new(0.0, room.y - 132.0, 392.0, room.y),
                Rect::new(room.x - RIM - 240.0, room.y - 86.0 - super::tray::LIFT, room.x, room.y),
                Rect::new(room.x - RIM - 132.0, 0.0, room.x, 114.0),
                hung,
                Rect::new(mid - 34.0, room.y - 70.0, mid + 34.0, room.y),
                squad,
                prompt,
            ];
            let pushed = Pushed { taken: &taken, deep: (hung.max.y > room.y * 0.2).then_some(3), was: None, side: 0.0 };
            // (all of them, and the small ones by themselves)
            for (i, crowd) in (0..128).flat_map(|i| [(i, &crowd[..]), (i, &crowd[3..])]) {
                let mut out: Vec<Placed> = Vec::new();
                for &(sign, name, aside) in crowd {
                    let half = if name.is_empty() { SMALL } else { BIG } * 0.5;
                    let way = Vec2::from_angle(i as f32 / 128.0 * std::f32::consts::TAU + aside);
                    let Some(spot) = place(way, room, half, name, &out, &pushed) else {
                        if name.is_empty() && !out.is_empty() {
                            continue;
                        }
                        return Err(format!("no room for {name:?} at {way} with writing at {ui}"));
                    };
                    let (at, grown) = (spot.at, Vec2::new(girth(name).max(half + 8.0), half + 8.0));
                    let over = taken.iter().any(|r| r.width() > 0.0 && (at - r.center()).abs().cmplt(r.half_size() + grown - 0.5).all());
                    if over || at.cmplt(Vec2::ZERO).any() || at.cmpgt(room).any() {
                        return Err(format!("the marker {name:?} towards {way} lies at {at}, over something, with writing at {ui}"));
                    }
                    if let Some(p) = out.iter().find(|p| spot.on(half, p)) {
                        return Err(format!("{name:?} is printed over {:?} towards {way}, with writing at {ui}", p.t.name));
                    }
                    let t = Target { key: (None, 0), at: Vec3::ZERO, sign, name, color: CREAM, big: !name.is_empty(), walk: 0.0 };
                    out.push(Placed { t, shown: at, by: Vec2::ZERO, way, half, spot });
                }
            }
        }
    }
    Ok(())
}

/// The camera-to-target segment passes through the ball of radius `r` about the planet's
/// centre (the origin).
fn segment_hits_sphere(a: Vec3, b: Vec3, r: f32) -> bool {
    let ab = b - a;
    let t = (-a.dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a + ab * t).length_squared() < r * r
}
