//! WHAT IS OVER THE HORIZON. The planet is a ball: most of what matters is on the other side
//! of it. Round the rim of the glass, a patch for each thing worth walking to and each thing
//! worth running from, with an arrow on the side it lies and how far it is to walk there.
//!
//! The big ones (a boss, a teammate who is down, the way out, the cache something dropped)
//! always show, with their name. The rest are small, and only the nearest few of a kind: a rim
//! full of chests is not information.

use super::hud::RIM;
use super::kit::{legible, Kit, Nest, Sticker, CREAM, GOLD, MINT, PINK, SKY, VIOLET};
use super::patches::{Patch, Sign};
use crate::config::EDGE_MARKER_OCCLUDER_INSET;
use crate::interact::InteractKind;
use crate::player::{LocalPlayer, Player, PlayerRig};
use bevy::prelude::*;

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

/// Something worth pointing at.
struct Target {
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
    q_boss: Query<(&Transform, &crate::enemies::Boss)>,
    q_inter: Query<(&Transform, &crate::interact::Interactable)>,
    q_charge: Query<(&Transform, &crate::interact::ChargeShrine)>,
    planet: Option<Res<crate::planet::CurrentPlanet>>,
    mut markers: Query<(&Marker, &mut UiTransform, &mut Visibility)>,
    mut patches: Query<(&MarkerPatch, &mut ImageNode, &mut UiTransform), (Without<Marker>, Without<MarkerArrow>)>,
    mut arrows: Query<(&MarkerArrow, &mut ImageNode, &mut UiTransform), Without<Marker>>,
    mut words: Query<(&MarkerWords, &mut Sticker, &mut UiTransform), (Without<Marker>, Without<MarkerPatch>, Without<MarkerArrow>)>,
    (role, mine, squad): (Res<crate::net::NetRole>, Res<crate::net::MyPlayerId>, super::coop_hud::Squad),
    (time, strips, boss_bar): (Res<Time<Real>>, Query<(&super::radio::Strip, &ComputedNode)>, Query<&Visibility, (With<super::hud::BossBar>, Without<Marker>)>),
    (tray, purse, dial): (Query<&ComputedNode, With<super::tray::Tray>>, Query<&ComputedNode, With<super::hud::Purse>>, Query<&Visibility, (With<super::chips::Dial>, Without<Marker>)>),
    mut drawn: Local<[Drawn; POOL]>,
    mut top: Local<f32>,
) {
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
    for (tf, boss) in q_boss.iter().filter(|_| !reading) {
        let at = tf.translation;
        targets.push(Target { at, sign: Sign::Boss, name: if boss.kind.def().is_stage_boss { "BOSS" } else { "BIG ONE" }, color: danger, big: true, walk: walk(at) });
    }
    // A teammate's Beacon: the far side of a planet is exactly where a flare can't be seen
    // (§11: "visible from anywhere"), and a marker is how you find it.
    let mates = super::coop_hud::squad_view(&role, &mine, &squad).1;
    for m in mates.iter().filter(|m| m.calling() && !reading) {
        let Some(at) = m.pos else { continue };
        targets.push(Target { at, sign: Sign::Sos, name: ["P1 DOWN", "P2 DOWN", "P3 DOWN", "P4 DOWN"][m.pid.min(3) as usize], color: GOLD, big: true, walk: walk(at) });
    }
    let mut small: Vec<Target> = Vec::new();
    // (and nothing to walk to it with)
    let idle = reading || ps.dead;
    for (tf, inter) in &q_inter {
        if inter.used || idle {
            continue;
        }
        let (sign, name, color, big) = match inter.kind {
            InteractKind::Teleporter => (Sign::Portal, "WAY OUT", MINT, true),
            InteractKind::RewardChest => (Sign::Cache, "CACHE", GOLD, true),
            InteractKind::Chest => (Sign::Chest, "", GOLD, false),
            InteractKind::ShadyGuy => (Sign::Vendor, "", VIOLET, false),
            InteractKind::Cage => (Sign::Cage, "", PINK, false),
            _ => continue, // the other shrines are found by walking into them
        };
        let at = tf.translation;
        let t = Target { at, sign, name, color, big, walk: walk(at) };
        if big { &mut targets } else { &mut small }.push(t);
    }
    small.extend(q_charge.iter().filter(|(_, s)| !s.done && !idle).map(|(tf, _)| Target { at: tf.translation, sign: Sign::Shrine, name: "", color: SKY, big: false, walk: walk(tf.translation) }));
    small.sort_by(|a, b| a.walk.total_cmp(&b.walk));

    // What hangs under the clock comes and goes: the markers are pushed down by it, and drift
    // back up, rather than being read through it.
    let hung: f32 = strips.iter().filter(|(s, _)| s.is_open()).map(|(_, n)| n.size.y * n.inverse_scale_factor + 6.0).sum();
    let want = 74.0 + if hung > 0.0 { 12.0 } else { 0.0 } + if boss_bar.iter().any(|v| *v != Visibility::Hidden) { 52.0 } else { 0.0 } + hung;
    let haste = if want > *top { 26.0 } else { 9.0 };
    *top = if *top == 0.0 || (want - *top).abs() < 0.5 { want } else { *top + (want - *top) * (time.delta_secs() * haste).min(1.0) };

    let inv = cam_tf.affine().inverse();
    let room = size / ui;
    let across = |c: Option<&ComputedNode>| c.map_or(Vec2::ZERO, |c| c.size() * c.inverse_scale_factor());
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
        // the clock, and whatever is under it
        Rect::new(room.x * 0.5 - 330.0, 0.0, room.x * 0.5 + 330.0, *top),
        // the level, or what it says there while we are down
        if ps.dead { Rect::new(room.x * 0.5 - 280.0, room.y - 240.0, room.x * 0.5 + 280.0, room.y) } else { Rect::new(room.x * 0.5 - 34.0, room.y - 70.0, room.x * 0.5 + 34.0, room.y) },
        // the squad
        Rect::new(0.0, 0.0, if mates.is_empty() { 0.0 } else { 210.0 }, 14.0 + 56.0 * mates.len() as f32),
    ];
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
        let Some(at) = place(way, room, half, &out, &taken) else { continue };
        kinds.push(t.sign);
        out.push(Placed { t, at, way, half });
    }

    // and draw them, writing only what is different
    let now: [Drawn; POOL] = std::array::from_fn(|i| out.get(i).map(|o| Drawn { sign: Some(o.t.sign), name: o.t.name, danger: o.t.color == danger, metres: paces(o.t.walk) }).unwrap_or_default());
    let was = std::mem::replace(&mut *drawn, now);
    let repaint = |i: usize| (was[i].sign, was[i].name, was[i].danger) != (now[i].sign, now[i].name, now[i].danger);
    for (m, mut tf, mut vis) in &mut markers {
        let Some(o) = out.get(m.0) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        // whole units: a picture sliding along the rim by fractions of a pixel shimmers
        tf.set_if_neq(UiTransform::from_translation(Val2::px(o.at.x.round(), o.at.y.round())));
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
        // the words go on the side of the patch that is away from the edge of the glass
        let y = if o.at.y > room.y * 0.5 { -(o.half + 9.0) } else { o.half + 9.0 };
        let x = match () {
            _ if o.t.name.is_empty() => 0.0,
            _ if o.at.x < 100.0 => 34.0,
            _ if o.at.x > room.x - 100.0 => -34.0,
            _ => 0.0,
        };
        tf.set_if_neq(UiTransform::from_translation(Val2::px(x, y)));
    }
}

/// A target, and where on the glass it goes.
struct Placed {
    t: Target,
    at: Vec2,
    way: Vec2,
    half: f32,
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

/// Where on the rim: out along `way` to an ellipse that keeps clear of what is already in the
/// corners, then slid along it until it is off its neighbours. `None` if there is no room.
fn place(way: Vec2, room: Vec2, half: f32, placed: &[Placed], taken: &[Rect]) -> Option<Vec2> {
    let mid = room * 0.5;
    let rim = RIM + ARM + half;
    let on_rim = |a: f32| {
        let d = Vec2::from_angle(a);
        let b = mid - Vec2::new(rim, rim);
        let k = (b.x / d.x.abs().max(1e-4)).min(b.y / d.y.abs().max(1e-4));
        clear_of(taken, mid + d * k, room, half)
    };
    let from = way.to_angle();
    for step in 0..14 {
        // 0, +1, -1, +2, -2 ... a few degrees at a time
        let side = if step % 2 == 0 { -1.0 } else { 1.0 };
        let at = on_rim(from + side * ((step + 1) / 2) as f32 * 0.075);
        if placed.iter().all(|p| p.at.distance(at) > p.half + half + 14.0) {
            return Some(at);
        }
    }
    None
}

/// The corners and the top and bottom middles belong to the rest of the HUD: a marker that
/// would land on it stops at its edge instead.
fn clear_of(taken: &[Rect], mut p: Vec2, room: Vec2, half: f32) -> Vec2 {
    let grown = half + 8.0;
    for r in taken.iter().filter(|r| r.width() > 0.0) {
        let r = r.inflate(grown);
        if !r.contains(p) {
            continue;
        }
        // out by the nearest side that is not the side of the screen
        let ways = [
            (r.min.x > 0.0, (p.x - r.min.x).abs(), Vec2::new(r.min.x, p.y)),
            (r.max.x < room.x, (r.max.x - p.x).abs(), Vec2::new(r.max.x, p.y)),
            (r.min.y > 0.0, (p.y - r.min.y).abs(), Vec2::new(p.x, r.min.y)),
            (r.max.y < room.y, (r.max.y - p.y).abs(), Vec2::new(p.x, r.max.y)),
        ];
        if let Some((_, _, to)) = ways.into_iter().filter(|w| w.0).min_by(|a, b| a.1.total_cmp(&b.1)) {
            p = to;
        }
    }
    p
}

/// The camera-to-target segment passes through the ball of radius `r` about the planet's
/// centre (the origin).
fn segment_hits_sphere(a: Vec3, b: Vec3, r: f32) -> bool {
    let ab = b - a;
    let t = (-a.dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a + ab * t).length_squared() < r * r
}
