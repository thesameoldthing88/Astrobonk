//! THE WINDOW. The game has the whole screen, as a film does. F11 or Alt+Enter gives the desktop
//! back, and he is asked once: whichever of the two it was is how it opens the next time. And
//! nobody dies because a message popped up: a run whose window is not the one being looked at
//! waits, unless somebody else is in it.
//!
//! None of this applies to a game that was started with arguments. Somebody else is taking the
//! pictures then (a film, a bot, two of them side by side) and gave it a window to stay in.
//! `--fullscreen` says otherwise, and `--window 1920x1080` how large that window is.

use crate::net::NetRole;
use crate::run::RunPhase;
use crate::save::MetaSave;
use crate::AppState;
use bevy::ecs::system::NonSendMarker;
use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};

pub struct ScreenPlugin;

impl Plugin for ScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, hang_the_badge);
        if !posed() {
            app.add_systems(PreUpdate, switch.after(InputSystems)).add_systems(Update, (follow, wait_for_him.run_if(in_state(AppState::InRun))));
        }
    }
}

/// Milo on the window and on the task bar (`ui::badge`). The windows are kept on the main thread,
/// hence the marker, and the first frame may come before there is one.
fn hang_the_badge(_main: NonSendMarker, window: Query<Entity, With<PrimaryWindow>>, mut hung: Local<bool>) {
    let Ok(window) = window.single() else { return };
    if *hung {
        return;
    }
    bevy::winit::WINIT_WINDOWS.with_borrow(|all| {
        let Some(window) = all.get_window(window) else { return };
        *hung = true;
        let badge = |px: u32| winit::window::Icon::from_rgba(crate::ui::badge::draw(px as usize).bytes(crate::ui::patches::hue::INK), px, px).ok();
        window.set_window_icon(badge(32));
        #[cfg(windows)]
        winit::platform::windows::WindowExtWindows::set_taskbar_icon(&***window, badge(64));
    });
}

/// Started with arguments: somebody else is taking the pictures.
pub fn posed() -> bool {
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

/// And how large, where it is a window.
pub fn opening_size() -> bevy::window::WindowResolution {
    let mut args = std::env::args().skip_while(|a| a != "--window").skip(1);
    let asked = args.next().and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))));
    asked.unwrap_or((WINDOW.x as u32, WINDOW.y as u32)).into()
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

/// The window F11 gives back.
const WINDOW: Vec2 = Vec2::new(1280.0, 720.0);
/// Seconds a desktop is given to let go of a window before it is told how big it was.
const LET_GO: f32 = 0.3;

fn follow(time: Res<Time<Real>>, save: Res<MetaSave>, mut window: Query<&mut Window, With<PrimaryWindow>>, mut letting_go: Local<f32>) {
    let Ok(mut window) = window.single_mut() else { return };
    if save.fullscreen == (window.mode == WindowMode::Windowed) {
        window.mode = whole(MonitorSelection::Current, save.fullscreen);
        *letting_go = if save.fullscreen { 0.0 } else { LET_GO };
    } else if *letting_go > 0.0 {
        *letting_go -= time.delta_secs();
        if *letting_go <= 0.0 {
            // born with the whole screen it never had another size, and a desktop gives it a small one
            window.resolution.set(WINDOW.x, WINDOW.y);
            window.position = WindowPosition::Centered(MonitorSelection::Current);
        }
    }
}

fn wait_for_him(window: Query<&Window, With<PrimaryWindow>>, role: Res<NetRole>, mut phase: ResMut<RunPhase>, mut there: Local<bool>) {
    let Ok(window) = window.single() else { return };
    if std::mem::replace(&mut *there, window.focused) && !window.focused && *phase == RunPhase::Playing && !role.is_networked() {
        *phase = RunPhase::Paused;
    }
}
