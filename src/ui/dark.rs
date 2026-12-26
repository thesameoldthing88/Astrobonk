//! Something to look at in the dark. The first time a machine meets this game its graphics card
//! has to be told how to draw everything in it, and that can be seconds of black, with three
//! dots hopping in it (`curtain.rs`). So somebody walks along above the dots, at his own pace,
//! and there is a note underneath.
//!
//! It waits before it comes: most of the time the dark is over before anybody could read it.
//! Presentation only: not registered in `headless.rs`.

use super::ink::Board;
use super::kit::{Kit, CREAM, GOLD};
use super::still;
use crate::curtain::Curtain;
use bevy::prelude::*;
use std::thread::{spawn, JoinHandle};

/// Seconds of dark before anybody turns up, and how long he takes over a step.
const AFTER: f32 = 0.75;
const STEP: f32 = 0.85;

/// It has been so long that he owes you a word, and this is it. (That is true too: what has been
/// mixed once stays mixed until the program is closed.)
const LONGER: f32 = 8.0;
const STILL_AT_IT: &str = "still mixing the paint. it is much quicker after this.";

/// The first is for the first time: it is true.
const NOTES: [&str; 5] = [
    "one moment. the ship is reading the manual.",
    "hold on to something.",
    "nearly there. he is not worried.",
    "mind the gap. it is quite a big one.",
    "I packed a sandwich. it's gone.",
];

/// Photographs of him walking (the graphics card is busy, so they are made without it): two
/// steps, and then the same again.
const FRAMES: usize = 14;
/// Across and down, in interface units, and pixels to one of those; how many units he is to one
/// of his own, and how far down the photograph the ground is.
const FRAME: Vec2 = Vec2::new(200.0, 114.0);
const FINE: f32 = 2.0;
const LIFE: f32 = 66.0;
const GROUND: f32 = 90.0;
/// Which way he is going: to the right, and a little towards us.
const HEADING: f32 = 1.18;
/// From the middle to where he can no longer be seen.
const ROUND: f32 = 860.0;

/// The reel, once it is back from the thread that makes it.
#[derive(Resource)]
pub(super) struct Reel {
    making: Option<JoinHandle<Vec<Board>>>,
    frames: Vec<Handle<Image>>,
}

impl FromWorld for Reel {
    fn from_world(_: &mut World) -> Self {
        Self { making: Some(spawn(|| (0..FRAMES).map(photograph).collect())), frames: Vec::new() }
    }
}

fn photograph(i: usize) -> Board {
    let mut b = Board::new((FRAME.x * FINE) as usize, (FRAME.y * FINE) as usize, FRAME.x);
    // (from the side and a little above, with room in front of his nose)
    let turn = Quat::from_rotation_x(0.16) * Quat::from_rotation_y(HEADING);
    still::figure(&mut b, crate::turtle::stride(2.0 * i as f32 / FRAMES as f32), turn, FRAME.x, still::Placed { scale: LIFE, origin: Vec2::new(-15.0, 36.0) });
    b
}

#[derive(Component)]
pub(super) struct Note;
#[derive(Component)]
pub(super) struct Walker;
#[derive(Component)]
pub(super) struct Words;

#[allow(clippy::too_many_arguments)]
pub(super) fn walk(
    mut commands: Commands,
    time: Res<Time<Real>>,
    (curtain, run): (Res<Curtain>, Res<crate::run::RunState>),
    kit: Res<Kit>,
    mut reel: ResMut<Reel>,
    mut images: ResMut<Assets<Image>>,
    up: Query<Entity, With<Note>>,
    mut him: Query<(&mut UiTransform, &Children), With<Walker>>,
    mut pictures: Query<&mut ImageNode>,
    mut words: Query<&mut Text, With<Words>>,
    // how long it has been dark, and how many times he has had to come
    (mut dark, mut times): (Local<f32>, Local<usize>),
) {
    if reel.making.as_ref().is_some_and(|m| m.is_finished()) {
        let boards = reel.making.take().and_then(|m| m.join().ok()).unwrap_or_default();
        reel.frames = boards.iter().map(|b| images.add(super::logo::picture(b))).collect();
    }
    if !curtain.is_dark() || crate::passage::shows(&run) {
        *dark = 0.0;
        for e in &up {
            commands.entity(e).despawn();
        }
        return;
    }
    // (a frame that took four seconds made a planet: that is not four seconds of waiting)
    *dark += time.delta_secs().min(0.1);
    if *dark < AFTER || reel.frames.is_empty() {
        return;
    }
    if up.is_empty() {
        let note = NOTES[if *times == 0 { 0 } else { 1 + (*times - 1) % (NOTES.len() - 1) }];
        *times += 1;
        commands
            .spawn((Note, Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, GlobalZIndex(9100), Pickable::IGNORE))
            .with_children(|p| {
                // (measured from the middle of the glass, where the dots are hopping)
                p.spawn(Node::default()).with_children(|p| {
                    p.spawn((Walker, Node { position_type: PositionType::Absolute, left: Val::Px(-FRAME.x * 0.5), top: Val::Px(-42.0 - GROUND), width: Val::Px(FRAME.x), height: Val::Px(FRAME.y), ..default() }, UiTransform::default())).with_children(|p| {
                        // (somebody has left a light on for him: a pool of it on the floor,
                        // wherever he has got to)
                        for (wide, deep, a) in [(1.7, 0.62, 0.10), (1.0, 0.32, 0.17)] {
                            let pool = Vec2::new(FRAME.x * wide, FRAME.y * deep);
                            p.spawn((
                                Node { position_type: PositionType::Absolute, left: Val::Px((FRAME.x - pool.x) * 0.5), top: Val::Px(GROUND - pool.y * 0.5), width: Val::Px(pool.x), height: Val::Px(pool.y), ..default() },
                                kit.picture(&kit.glow, GOLD.mix(&CREAM, 0.35).with_alpha(a)),
                            ));
                        }
                        p.spawn((Node { position_type: PositionType::Absolute, width: Val::Px(FRAME.x), height: Val::Px(FRAME.y), ..default() }, kit.picture(&reel.frames[0], Color::WHITE)));
                    });
                    p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(-400.0), top: Val::Px(44.0), width: Val::Px(800.0), justify_content: JustifyContent::Center, ..default() })
                        .with_child((Words, Text::new(note), kit.font(&kit.hand, 24.0), TextColor(CREAM.with_alpha(0.88))));
                });
            });
        return;
    }
    if *dark > LONGER {
        for mut w in &mut words {
            if w.0 != STILL_AT_IT {
                w.0 = STILL_AT_IT.into();
            }
        }
    }
    // where he is goes with which photograph it is, or his feet would slide
    let steps = (*dark - AFTER) / STEP;
    let shot = (steps * 0.5 * FRAMES as f32) as usize;
    let far = crate::turtle::gone(shot as f32 * 2.0 / FRAMES as f32) * LIFE * HEADING.sin();
    for (mut tf, kids) in &mut him {
        // (whoever waits that long sees him come round again)
        let at = Val2::px((far - 140.0 + ROUND).rem_euclid(2.0 * ROUND) - ROUND, 0.0);
        if tf.translation == at {
            continue;
        }
        tf.translation = at;
        if let Some(mut picture) = kids.last().and_then(|e| pictures.get_mut(*e).ok()) {
            picture.image = reel.frames[shot % FRAMES].clone();
        }
    }
}
