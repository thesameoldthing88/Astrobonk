//! Something to look at in the dark. The first time a machine meets this game its graphics card
//! has to be told how to draw everything in it, and that can be seconds of black, with three
//! dots hopping in it (`curtain.rs`). So somebody walks along above the dots, at his own pace,
//! and there is a note underneath.
//!
//! It waits before it comes: most of the time the dark is over before anybody could read it.
//! Presentation only: not registered in `headless.rs`.

use super::kit::{column, hex, Kit, Sticker, CREAM};
use crate::curtain::Curtain;
use bevy::prelude::*;

/// Seconds of dark before anybody turns up, and how long he takes over a step.
const AFTER: f32 = 0.75;
const STEP: f32 = 0.85;
/// How far a step is, UI units.
const STRIDE: f32 = 13.0;

/// The first is for the first time: it is true.
const NOTES: [&str; 5] = [
    "one moment. the ship is reading the manual.",
    "hold on to something.",
    "nearly there. he is not worried.",
    "mind the gap. it is quite a big one.",
    "I packed a sandwich. it's gone.",
];

#[derive(Component)]
pub(super) struct Note;
#[derive(Component)]
pub(super) struct Walker;

pub(super) fn walk(
    mut commands: Commands,
    time: Res<Time<Real>>,
    curtain: Res<Curtain>,
    kit: Res<Kit>,
    up: Query<Entity, With<Note>>,
    mut him: Query<&mut UiTransform, With<Walker>>,
    // how long it has been dark, and how many times he has had to come
    (mut dark, mut times): (Local<f32>, Local<usize>),
) {
    if !curtain.is_dark() {
        *dark = 0.0;
        for e in &up {
            commands.entity(e).despawn();
        }
        return;
    }
    // (a frame that took four seconds made a planet: that is not four seconds of waiting)
    *dark += time.delta_secs().min(0.1);
    if *dark < AFTER {
        return;
    }
    if up.is_empty() {
        let note = NOTES[if *times == 0 { 0 } else { 1 + (*times - 1) % (NOTES.len() - 1) }];
        *times += 1;
        commands
            .spawn((Note, Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..column(64.0) }, GlobalZIndex(9100), Pickable::IGNORE))
            .with_children(|p| {
                p.spawn((Walker, Sticker::new("🐢", 58.0, hex(0x9CCB4E))));
                p.spawn((Text::new(note), kit.font(&kit.hand, 24.0), TextColor(CREAM.with_alpha(0.88))));
            });
        return;
    }
    // a step, and he thinks about the next
    let t = (*dark - AFTER) / STEP;
    let along = (t.fract() * 1.6).min(1.0);
    let along = t.floor() + along * along * (3.0 - 2.0 * along);
    for mut tf in &mut him {
        *tf = UiTransform { translation: Val2::px(-STRIDE * 5.0 + STRIDE * along, 0.0), rotation: Rot2::radians(0.055 * (along * std::f32::consts::PI).sin()), ..default() };
    }
}
