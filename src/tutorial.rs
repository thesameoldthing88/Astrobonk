//! First-run onboarding: Mission Control shows him round. Moving, the weapon, the gems, the slide,
//! what the ten minutes are for, the lamp, and the first big one: radio lines given when what
//! they are about is in front of him. No wall of text, no modal.
//!
//! She goes on where she stopped. A lesson counts when he has had the time to take it in, so
//! whoever goes down in the middle of one is told again next time, and whoever goes down after
//! three has four to come (`MetaSave::lessons`). A daily is nobody's first run and teaches nothing.

use crate::enemies::Enemy;
use crate::run::{PlayerState, RunState};
use crate::save::MetaSave;
use bevy::prelude::*;

#[derive(Resource, Default)]
pub struct Tutorial {
    pub active: bool,
    pub step: usize,
    pub timer: f32, // seconds until the next lesson can begin
}

impl Tutorial {
    /// The run that is about to start, for somebody who has got this far.
    pub fn from(save: &MetaSave, daily: bool) -> Self {
        Self { active: !save.tutorial_done && !daily, step: save.lessons.min(LESSONS.len()), timer: 0.0 }
    }

    /// He is still being shown round, and she has no time for anything else. (The last lesson can
    /// be minutes away.)
    pub fn early(&self) -> bool {
        self.active && self.step < EARLY
    }
}

/// Between one lesson and the next, at the least: she has to say it and he has to try it.
const HOLD: f32 = 7.0;

/// What there is to learn, in order: lines of the script (`assets/sound/script.json`, which has
/// what she says and, under it, what that means in buttons). `ready` below says when each is due.
/// The last is about miniboss #1, whose guaranteed cache (P01) is the chest it promises.
const LESSONS: [&str; 7] = ["first_1", "first_2", "first_3", "first_4", "first_door", "first_5", "first_6"];
/// As many of them come one after another as soon as he is down.
const EARLY: usize = 6;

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
    mut save: ResMut<MetaSave>,
) {
    // DEV (`--dev` only): press T to replay the first-run tutorial (veterans have it marked
    // done).
    if crate::dev_mode() && keys.just_pressed(KeyCode::KeyT) {
        *tut = Tutorial { active: true, step: 0, timer: 0.0 };
    }
    if !tut.active {
        return;
    }

    // One at a time, and none to a man who is lying down.
    if tut.timer > 0.0 {
        tut.timer -= time.delta_secs();
        if tut.timer <= 0.0 && save.lessons < tut.step {
            save.lessons = tut.step;
        }
        return;
    }
    if tut.step >= LESSONS.len() {
        tut.active = false;
        save.tutorial_done = true;
        return;
    }
    let Ok(ps) = q_ps.single() else { return };
    if ps.dead {
        return;
    }

    let ready = match tut.step {
        0 => run.elapsed > 1.2,
        1 => run.elapsed > 6.0 || !q_enemies.is_empty(),
        2 => run.elapsed > 14.0,
        3 => ps.level >= 2,
        4 => run.elapsed > 34.0,
        5 => run.elapsed > 46.0,
        // Keyed on the boss itself, not `minibosses_spawned` (host-only state a joiner
        // never receives, so its tutorial stalled before this line — L28).
        _ => !q_boss.is_empty(),
    };
    if ready {
        // she says it (`voice.rs`), and the radio strip prints it (`ui/radio.rs`)
        control.line(LESSONS[tut.step]);
        tut.step += 1;
        tut.timer = HOLD;
    }
}

/// Every lesson is in the script, with what it means in buttons.
pub fn self_check() -> Result<(), String> {
    for id in LESSONS {
        match crate::voice::script().iter().find(|p| p.id == id) {
            Some(p) if p.when == "first" && p.hint.is_some() => {}
            _ => return Err(format!("there is no lesson {id:?} in the script")),
        }
    }
    let mut save = MetaSave::default();
    let first = Tutorial::from(&save, false);
    save.lessons = 4;
    let (next, daily) = (Tutorial::from(&save, false), Tutorial::from(&save, true));
    if !(first.active && first.step == 0 && next.active && next.step == 4 && !daily.active) {
        return Err("the lessons do not go on where they stopped".into());
    }
    Ok(())
}
