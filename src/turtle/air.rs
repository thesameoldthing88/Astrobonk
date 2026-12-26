//! ON AIR: what is on between two worlds (`passage::Part::Shot`), and the set it is on, alone in the
//! dark. The tube comes up as a line, and he is there; the set comes slowly nearer, the way one does
//! oneself; and when it is over somebody switches it off.
//!
//! [`Air`] has the seconds, which are the host's ([`passage::Between`]): everybody in the squad sees the
//! same picture, and each of them whatever *he* has not seen yet ([`shots::take`] goes by his own save).
//! When somebody has seen enough and goes on, the light goes out of it at once, and with it everything
//! it was making a noise with.

use super::tube::{self, Cabinet, SCREEN, SET};
use super::{shots, signal, Reel, TankCam};
use crate::audio::Desk;
use crate::messages::Sfx;
use crate::mixer::{Cmd, Cue};
use crate::passage;
use crate::run::RunState;
use crate::save::MetaSave;
use crate::sfx::Hold;
use crate::ui::kit::Kit;
use crate::AppState;
use bevy::prelude::*;

/// How wide the set is when it is as near as it gets, and how much of that it is to begin with.
const WIDE: f32 = 1060.0;
const AWAY: f32 = 0.56;
/// The middle of its picture is this far above the middle of the glass: there are words under it.
const UP: f32 = 34.0;
/// Seconds before the end that somebody switches it off, and how quickly it is gone when somebody has
/// had enough of it.
const OFF: f32 = 0.46;
const GONE: f32 = 0.14;

/// What the clock on the wall says.
#[derive(Resource, Default)]
pub struct Air {
    /// Seconds on air, and how long this picture is.
    pub at: f32,
    pub dt: f32,
    /// How loud the snow is, as it was said last.
    snow: (f32, f32),
    /// `--visit`: stop there.
    held: Option<f32>,
}

/// `--visit`: this far into it, and no further. (All of it is played, only not drawn.)
pub fn hold(world: &mut World, at: Option<f32>) {
    world.resource_mut::<Air>().held = at;
    let Some(at) = at else { return };
    world.resource_mut::<TankCam>().pace = Some(1.0 / 30.0);
    for _ in 0..(at * 30.0) as u32 + 3 {
        let _ = world.run_system_cached(watch);
        let _ = world.run_system_cached(super::keep_house);
        let _ = world.run_system_cached(super::perform);
        let _ = world.run_system_cached(super::animate);
    }
    world.resource_mut::<TankCam>().pace = None;
}

/// The page.
#[derive(Component)]
pub(super) struct Show {
    door: usize,
    take: u8,
    secs: f32,
    /// Seconds since it was over.
    gone: f32,
}
/// What comes nearer.
#[derive(Component)]
pub(super) struct Nearer;
/// The dark over it, and its light on the dark.
#[derive(Component)]
pub(super) struct Dark;
#[derive(Component)]
pub(super) struct Shine(f32);

/// Light on nothing in particular, this much of it in the middle.
fn falls_off(bright: f32) -> BackgroundGradient {
    let stops = (0..=10).map(|i| i as f32 / 10.0).map(|r| ColorStop::new(Color::srgba(0.34, 0.52, 0.96, bright * (1.0 - r * r).powi(2)), Val::Percent(r * 100.0))).collect();
    BackgroundGradient::from(RadialGradient::new(UiPosition::CENTER, RadialGradientShape::ClosestSide, stops))
}

fn ease(t: f32, a: f32, b: f32) -> f32 {
    let q = ((t - a) / (b - a)).clamp(0.0, 1.0);
    q * q * (3.0 - 2.0 * q)
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn watch(
    mut commands: Commands,
    time: Res<Time<Real>>,
    (state, run, save): (Res<State<AppState>>, Option<ResMut<RunState>>, Res<MetaSave>),
    (kit, cabinet, desk): (Res<Kit>, Res<Cabinet>, Option<Res<Desk>>),
    mut air: ResMut<Air>,
    mut cam: ResMut<TankCam>,
    mut show: Query<(Entity, &mut Show)>,
    mut near: Query<&mut UiTransform, With<Nearer>>,
    mut dark: Query<&mut BackgroundColor, With<Dark>>,
    mut shine: Query<(&mut Shine, &mut BackgroundGradient)>,
) {
    let dt = cam.dt(&time);
    // (`--visit`: nobody is on his way anywhere, so nobody counts the seconds)
    let mut run = run;
    if let Some(run) = run.as_mut().filter(|r| *state.get() != AppState::InRun && r.between.is_some()) {
        if let Some(b) = run.between.as_mut() {
            b.t = (b.t + dt).min(air.held.unwrap_or(b.t + dt));
        }
        if run.between.is_some_and(|b| b.t > b.shot) {
            run.between = None;
        }
    }
    let on = run.as_ref().filter(|r| passage::on_air(r)).and_then(|r| r.between);
    let which = |b: &passage::Between| {
        let times = save.counters.doors.get(&crate::content::journey::stop(b.door as usize).world).copied().unwrap_or(1);
        (b.door as usize, shots::take(times))
    };
    let mut up = show.single_mut().ok();
    // (another one before this one was out of the way: `--visit` is quicker than any chart)
    if let (Some((page, s)), Some(b)) = (&up, &on) {
        if (s.door, s.take) != which(b) {
            commands.entity(*page).despawn();
            up = None;
        }
    }
    let Some((page, mut s)) = up else {
        if let Some(b) = on {
            let (door, take) = which(&b);
            cam.on = Reel::Shot { door, take };
            (cam.power, cam.lost, cam.jolt) = (0.0, 1.0, 0.0);
            (air.at, air.dt) = (b.secs(), 0.0);
            put_up(&mut commands, &kit, &cabinet, Show { door, take, secs: b.shot, gone: 0.0 }, signal(&save));
        }
        return;
    };
    let was = air.at;
    match on {
        Some(b) => (air.at, air.dt) = (b.secs(), (b.secs() - was).max(0.0)),
        None => s.gone += dt,
    }
    let (t, left) = (air.at, s.secs - air.at);
    // ---- the tube
    cam.power = ease(t, 0.16, 0.52) * (1.0 - ease(-left, -OFF, -OFF + 0.20));
    let past = |at: f32| was < at && t >= at;
    if let Some(desk) = &desk {
        if s.gone == 0.0 && past(0.12) {
            desk.say(Cmd::Play(Cue::new(Sfx::SetOn)));
        }
        // (from the next room, the last time: one hears that she has gone away from it)
        if s.gone == 0.0 && past(s.secs - OFF) || s.gone > 0.0 && s.gone <= dt && left > OFF {
            desk.say(Cmd::Play(Cue { db: if s.door == 4 { -5.0 } else { 0.0 }, ..Cue::new(Sfx::SetOff) }));
        }
        let snow = if s.gone > 0.0 || cam.power < 0.5 { 0.0 } else { (0.95 * cam.lost).max(0.16) };
        crate::foley::say_held(desk, Hold::Snow, (snow, 1.0), &mut air.snow);
    }
    // ---- nearer, a little quicker while there is nothing to see yet
    for mut tf in &mut near {
        let k = AWAY + (1.0 - AWAY) * (1.0 - (-0.85 * (t - 0.2).max(0.0)).exp()) + 0.004 * t;
        tf.scale = Vec2::splat(k);
    }
    // ---- and the dark
    let shut = (1.0 - ease(t, 0.0, 0.40)).max(ease(-left, -0.16, -0.02)).max((s.gone / GONE).min(1.0));
    for mut c in &mut dark {
        c.0.set_alpha(shut);
    }
    for (mut was, mut light) in &mut shine {
        let on = cam.power * (1.0 - 0.25 * cam.lost);
        if (was.0 - on).abs() > 0.004 {
            was.0 = on;
            *light = falls_off(0.34 * on);
        }
    }
    if s.gone >= GONE {
        commands.entity(page).despawn();
        (cam.on, cam.power, cam.lost) = (Reel::Night, 1.0, 1.0);
        air.at = 0.0;
    }
}

/// The set in the dark. It is built as large as it will get, and stands further off to begin with.
fn put_up(commands: &mut Commands, kit: &Kit, cabinet: &Cabinet, show: Show, clear: f32) {
    let k = WIDE / SET.x;
    let (mid, half) = (SCREEN.0 * k, SCREEN.1 * k);
    let whole = || Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() };
    let black = crate::curtain::INK;
    commands
        .spawn((
            show,
            crate::film::InThePicture,
            Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, overflow: Overflow::clip(), ..crate::ui::front::page() },
            GlobalZIndex(9040),
            Pickable::IGNORE,
            BackgroundColor(black),
        ))
        .with_children(|p| {
            // (the node that grows is as big as the picture, and the picture is in the middle of it)
            p.spawn((Nearer, UiTransform::from_scale(Vec2::splat(AWAY)), Node { width: Val::Px(half.x * 2.0), height: Val::Px(half.y * 2.0), margin: UiRect::bottom(Val::Px(UP * 2.0)), flex_shrink: 0.0, ..default() }, Pickable::IGNORE)).with_children(|p| {
                let (w, h) = (half.x * 6.0, half.y * 6.0);
                p.spawn((Shine(0.0), Node { position_type: PositionType::Absolute, width: Val::Px(w), height: Val::Px(h), left: Val::Px(half.x - w * 0.5), top: Val::Px(half.y - h * 0.5), ..default() }, falls_off(0.0), Pickable::IGNORE));
                let corner = half - mid - Vec2::new(WIDE, SET.y * k) * 0.5;
                p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(corner.x), top: Val::Px(corner.y), ..default() }, Pickable::IGNORE)).with_children(|p| {
                    tube::television(p, kit, cabinet, WIDE, clear);
                });
            });
            p.spawn((Dark, whole(), BackgroundColor(black), Pickable::IGNORE));
        });
}
