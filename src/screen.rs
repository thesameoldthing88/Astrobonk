//! THE WINDOW. The game has the whole screen, as a film does. F11 or Alt+Enter gives the desktop
//! back, and he is asked once: whichever of the two it was is how it opens the next time. And
//! nobody dies because a message popped up: a run whose window is not the one being looked at
//! waits, unless somebody else is in it.
//!
//! None of this applies to a game that was started with arguments. Somebody else is taking the
//! pictures then (a film, a bot, two of them side by side) and gave it a window to stay in.
//! `--fullscreen` says otherwise.

use crate::net::NetRole;
use crate::run::RunPhase;
use crate::save::MetaSave;
use crate::AppState;
use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};

pub struct ScreenPlugin;

impl Plugin for ScreenPlugin {
    fn build(&self, app: &mut App) {
        if !posed() {
            app.add_systems(PreUpdate, switch.after(InputSystems)).add_systems(Update, (follow, wait_for_him.run_if(in_state(AppState::InRun))));
        }
    }
}

fn posed() -> bool {
    let mut args = std::env::args().skip(1).peekable();
    args.peek().is_some() && !args.any(|a| a == "--fullscreen")
}

fn whole(monitor: MonitorSelection, yes: bool) -> WindowMode {
    if yes { WindowMode::BorderlessFullscreen(monitor) } else { WindowMode::Windowed }
}

/// What the window is born as, so that nobody sees it grow.
pub fn opening_mode() -> WindowMode {
    whole(MonitorSelection::Primary, !posed() && crate::save::wants_the_screen())
}

fn switch(mut keys: ResMut<ButtonInput<KeyCode>>, mut save: ResMut<MetaSave>) {
    let alt_enter = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]) && keys.just_pressed(KeyCode::Enter);
    if alt_enter {
        // (it is not also an answer to whatever is being asked)
        keys.clear_just_pressed(KeyCode::Enter);
    }
    if alt_enter || keys.just_pressed(KeyCode::F11) {
        save.fullscreen = !save.fullscreen;
        save.save();
    }
}

fn follow(save: Res<MetaSave>, mut window: Query<&mut Window, With<PrimaryWindow>>) {
    let Ok(mut window) = window.single_mut() else { return };
    if save.fullscreen == (window.mode == WindowMode::Windowed) {
        window.mode = whole(MonitorSelection::Current, save.fullscreen);
    }
}

fn wait_for_him(window: Query<&Window, With<PrimaryWindow>>, role: Res<NetRole>, mut phase: ResMut<RunPhase>, mut there: Local<bool>) {
    let Ok(window) = window.single() else { return };
    if std::mem::replace(&mut *there, window.focused) && !window.focused && *phase == RunPhase::Playing && !role.is_networked() {
        *phase = RunPhase::Paused;
    }
}
