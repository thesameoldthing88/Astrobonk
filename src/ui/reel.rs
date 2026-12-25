//! THE REEL (`--reel`, with `--visit` or `--tour`): every stop is filmed for as long as it stays
//! (`title/4`, `cards:2.5`) instead of being photographed once, at exactly thirty frames a
//! second however slowly this machine draws them. What `film` is for the world: the only way to
//! see here whether a card LANDS or has merely turned up.
//!
//! `--hands 1.6:Digit2,3:click@230x414,3.5:point@600x300` puts somebody at the keys, that many
//! seconds after the first frame. `--every N` keeps one frame in N. `tools/dev/reel.sh` cuts
//! the frames into a film and a sheet.
//!
//! Dev-only, presentation only: not registered in `headless.rs`.

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::MouseButtonInput;
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::time::TimeUpdateStrategy;
use bevy::window::PrimaryWindow;
use std::time::Duration;

const FPS: f32 = 30.0;

#[derive(Clone, Copy)]
enum Deed {
    Key(KeyCode, ButtonState),
    Point(Vec2),
    Mouse(ButtonState),
}

#[derive(Resource)]
pub struct Reel {
    out: String,
    every: u32,
    frame: u32,
    kept: u32,
    hands: Vec<(u32, Deed)>,
}

/// Load the camera, if that is what was asked for.
pub fn load(app: &mut App) {
    if !crate::dev_flag("--reel") {
        return;
    }
    let args: Vec<String> = std::env::args().collect();
    let arg = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
    let mut hands = Vec::new();
    for (at, what) in arg("--hands").unwrap_or_default().split(',').filter_map(|h| h.split_once(':')) {
        let at = (at.parse::<f32>().unwrap_or(0.0) * FPS).round() as u32;
        let spot = |s: &str| s.split_once('x').and_then(|(x, y)| Some(Vec2::new(x.parse().ok()?, y.parse().ok()?)));
        match what.split_once('@') {
            Some((how, s)) => {
                let Some(s) = spot(s) else { continue };
                hands.push((at, Deed::Point(s)));
                if how == "click" {
                    // (a hand gets there before it presses, and nobody presses for one frame)
                    hands.push((at + 3, Deed::Mouse(ButtonState::Pressed)));
                    hands.push((at + 6, Deed::Mouse(ButtonState::Released)));
                }
            }
            None => match key(what) {
                Some(k) => hands.extend([(at, Deed::Key(k, ButtonState::Pressed)), (at + 3, Deed::Key(k, ButtonState::Released))]),
                None => warn!("--hands: no key called '{what}'"),
            },
        }
    }
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / FPS))).insert_resource(Reel {
        out: arg("--photo-out").unwrap_or_else(|| "reel".into()),
        every: arg("--every").and_then(|n| n.parse().ok()).unwrap_or(1).max(1),
        frame: 0,
        kept: 0,
        hands,
    });
}

fn key(name: &str) -> Option<KeyCode> {
    use KeyCode::*;
    [Digit1, Digit2, Digit3, Digit4, Enter, Escape, Space, Tab, ArrowLeft, ArrowRight, ArrowUp, ArrowDown, KeyR, KeyB, KeyX, KeyE, KeyQ].into_iter().find(|k| format!("{k:?}") == name)
}

/// One frame of it, at the top of the frame it shows.
pub fn roll(world: &mut World) {
    let Some(mut r) = world.remove_resource::<Reel>() else { return };
    let Ok((window, mut w)) = world.query_filtered::<(Entity, &mut Window), With<PrimaryWindow>>().single_mut(world) else { return };
    let now: Vec<Deed> = r.hands.iter().filter(|(at, _)| *at == r.frame).map(|(_, d)| *d).collect();
    for d in &now {
        if let Deed::Point(at) = d {
            w.set_cursor_position(Some(*at));
        }
    }
    for d in now {
        match d {
            Deed::Key(key_code, state) => {
                world.write_message(KeyboardInput { key_code, logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified), state, text: None, repeat: false, window });
            }
            Deed::Mouse(state) => {
                world.write_message(MouseButtonInput { button: MouseButton::Left, state, window });
            }
            Deed::Point(_) => {}
        }
    }
    if r.frame % r.every == 0 {
        r.kept += 1;
        world.commands().spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{}-{:04}.png", r.out, r.kept)));
    }
    r.frame += 1;
    world.insert_resource(r);
}
