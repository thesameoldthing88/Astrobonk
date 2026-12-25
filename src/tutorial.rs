//! First-run onboarding. Teaches movement, auto-weapons, the level-up, day/night, and the
//! boss tell through diegetic Mission-Control radio lines triggered by what the player is
//! actually doing — no wall of text, no modal. Only fires on a player's very first run.

use crate::enemies::Enemy;
use crate::run::{PlayerState, RunState};
use bevy::prelude::*;

#[derive(Resource, Default)]
pub struct Tutorial {
    pub active: bool,
    pub step: usize,
    pub timer: f32, // seconds until the next lesson can begin
}

/// Between one lesson and the next, at the least: she has to say it and he has to try it.
const HOLD: f32 = 7.0;

/// How many there are: `first_1` and so on in the script (`assets/sound/script.json`, which has
/// what she says and, under it, what that means in buttons). `ready` below says when each is due.
/// The last is about miniboss #1, whose guaranteed cache (P01) is the chest it promises.
const LESSONS: usize = 6;

pub fn tutorial_system(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut tut: ResMut<Tutorial>,
    run: Res<RunState>,
    q_ps: Query<&PlayerState, With<crate::player::LocalPlayer>>,
    q_enemies: Query<(), (With<Enemy>, Without<crate::interact::Pot>)>,
    // a boss or miniboss on the field — the host's, or a joiner's streamed proxy
    q_boss: Query<(), With<crate::enemies::Boss>>,
    mut control: ResMut<crate::voice::Control>,
) {
    // DEV (`--dev` only): press T to replay the first-run tutorial (veterans have it marked
    // done).
    if crate::dev_mode() && keys.just_pressed(KeyCode::KeyT) {
        *tut = Tutorial { active: true, step: 0, timer: 0.0 };
    }
    if !tut.active {
        return;
    }
    let dt = time.delta_secs();

    // One at a time.
    if tut.timer > 0.0 {
        tut.timer -= dt;
        return;
    }

    if tut.step >= LESSONS {
        tut.active = false;
        return;
    }

    let alive = q_enemies.iter().count();
    let ready = match tut.step {
        0 => run.elapsed > 1.2,
        1 => run.elapsed > 6.0 || alive > 0,
        2 => run.elapsed > 14.0,
        3 => q_ps.single().map(|p| p.level >= 2).unwrap_or(false),
        4 => run.elapsed > 42.0,
        // Keyed on the boss itself, not `minibosses_spawned` (host-only state a joiner
        // never receives, so its tutorial stalled before this line — L28).
        5 => !q_boss.is_empty(),
        _ => false,
    };
    if ready {
        // she says it (`voice.rs`), and the radio strip prints it (`ui/radio.rs`)
        tut.step += 1;
        control.line(&format!("first_{}", tut.step));
        tut.timer = HOLD;
    }
}
