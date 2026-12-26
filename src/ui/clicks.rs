//! What the inside of the visor sounds like.
//!
//! A card is heard when it lands, not when somebody decided to deal it, so a sound is tied to the
//! thing that makes it: [`Rustle`] goes on a node beside its `Motion`, with the same delay, and
//! whoever builds a screen has scored it. A panel with [`Opens`] on it is heard coming and going,
//! but not being laid out again. And whatever can be pressed ticks under the pointer.
//! (The finger is always on something, and says so itself when it goes: `finger.rs`.)
//!
//! Presentation only: not registered in `headless.rs`.

use super::kit::Feel;
use crate::audio::Desk;
use crate::messages::Sfx;
use crate::mixer::{Cmd, Cue};
use bevy::prelude::*;

pub struct ClicksPlugin;

impl Plugin for ClicksPlugin {
    fn build(&self, app: &mut App) {
        // after everybody has laid out what they were going to lay out
        app.add_systems(PostUpdate, (rustle, under_the_pointer, comings_and_goings));
    }
}

/// A sound waiting for its moment, on the thing that makes it. Heard once.
#[derive(Component, Clone, Copy, Debug)]
pub struct Rustle {
    sfx: Sfx,
    wait: f32,
    db: f32,
    pitch: f32,
}

impl Rustle {
    /// This many seconds from now: the same number its `Motion` was given.
    pub fn after(sfx: Sfx, wait: f32) -> Self {
        Rustle { sfx, wait, db: 0.0, pitch: 0.0 }
    }

    /// Semitones, on top of what `sfx.rs` says.
    pub fn pitched(self, pitch: f32) -> Self {
        Rustle { pitch, ..self }
    }

    /// Decibels, likewise.
    pub fn louder(self, db: f32) -> Self {
        Rustle { db, ..self }
    }
}

fn rustle(mut commands: Commands, time: Res<Time<Real>>, feel: Res<Feel>, desk: Res<Desk>, mut q: Query<(Entity, &mut Rustle)>) {
    // (`kit::animate` counts the same way, or a slow frame would part the sound from the picture)
    let dt = time.delta_secs().min(feel.step);
    for (e, mut r) in &mut q {
        r.wait -= dt;
        if r.wait <= 0.0 {
            desk.say(Cmd::Play(Cue { db: r.db, pitch: r.pitch, ..Cue::new(r.sfx) }));
            commands.entity(e).try_remove::<Rustle>();
        }
    }
}

/// Seconds between two ticks: a pointer dragged across a wardrobe is not a football rattle.
const TICK: f32 = 0.055;

fn under_the_pointer(time: Res<Time<Real>>, desk: Res<Desk>, finger: Res<super::finger::Finger>, q: Query<&Interaction, (Changed<Interaction>, With<Button>)>, mut last: Local<f32>) {
    let now = time.elapsed_secs();
    if !finger.is_out() && now - *last > TICK && q.iter().any(|i| *i == Interaction::Hovered) {
        *last = now;
        desk.say(Cmd::Play(Cue::new(Sfx::Hover)));
    }
}

/// On the root of a panel that says so when it opens and when it closes.
#[derive(Component)]
pub struct Opens;

/// A panel that is laid out again is gone for a frame. Longer than that, and it has been closed.
const GONE_FOR_GOOD: u8 = 3;

fn comings_and_goings(desk: Res<Desk>, q: Query<(), With<Opens>>, mut known: Local<(usize, u8)>) {
    let now = q.iter().count();
    let (before, odd) = *known;
    *known = match now.cmp(&before) {
        std::cmp::Ordering::Equal => (before, 0),
        std::cmp::Ordering::Greater => {
            desk.say(Cmd::Play(Cue::new(Sfx::Open)));
            (now, 0)
        }
        std::cmp::Ordering::Less if odd < GONE_FOR_GOOD => (before, odd + 1),
        std::cmp::Ordering::Less => {
            desk.say(Cmd::Play(Cue::new(Sfx::Close)));
            (now, 0)
        }
    };
}
