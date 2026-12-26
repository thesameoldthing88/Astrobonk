//! HOW MANY PICTURES A SECOND. As many as the screen shows, unless he says otherwise: 30 for a
//! laptop on a train, 40 for a handheld (its screen is told the same and shows each of them for the
//! same time; so does one that shows 120), 60, or whatever comes, torn or not.
//!
//! Bevy waits by the window's own clock (`WinitSettings`): the next frame begins one beat after the
//! last one began, not one beat after it was done, so what a frame costs does not add up. What
//! happens in between is kept and is there when it begins. `picture.rs` has to know: a frame that
//! was told to wait is not a machine that cannot keep up. And a window that is not in front (he is
//! somebody's host, and reads his mail) never draws more than he asked for either.
//!
//! `--dev --paced 4`: four a second, and every now and then what came of it. (On a machine that
//! draws ten there is no other way to see whether thirty would be thirty.)

use crate::save::MetaSave;
use bevy::prelude::*;
use bevy::window::{PresentMode, PrimaryWindow};
use bevy::winit::{UpdateMode, WinitSettings};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Pace {
    /// Each picture as the screen comes round to it.
    #[default]
    Screen,
    Thirty,
    Forty,
    Sixty,
    /// All there are, and some of them torn.
    Free,
}

impl Pace {
    pub const ALL: [Pace; 5] = [Pace::Screen, Pace::Thirty, Pace::Forty, Pace::Sixty, Pace::Free];

    pub fn name(self) -> &'static str {
        match self {
            Pace::Screen => "AS THE SCREEN",
            Pace::Thirty => "30",
            Pace::Forty => "40",
            Pace::Sixty => "60",
            Pace::Free => "NO LIMIT",
        }
    }

    /// How long a frame has to take.
    pub fn beat(self) -> Option<f32> {
        match self {
            Pace::Screen | Pace::Free => None,
            Pace::Thirty => Some(1.0 / 30.0),
            Pace::Forty => Some(1.0 / 40.0),
            Pace::Sixty => Some(1.0 / 60.0),
        }
    }
}

pub struct PacePlugin;

impl Plugin for PacePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, keep.run_if(resource_exists::<WinitSettings>));
        if crate::dev_flag("--paced") {
            app.add_systems(Last, count);
        }
    }
}

/// `--paced`, and how many a second that is, if it says so.
fn asked() -> Option<Option<f32>> {
    let args: Vec<String> = std::env::args().collect();
    let at = args.iter().position(|a| a == "--paced").filter(|_| crate::dev_mode())?;
    Some(args.get(at + 1).and_then(|n| n.parse::<f32>().ok()).filter(|n| *n > 0.0).map(|n| 1.0 / n))
}

fn keep(save: Res<MetaSave>, mut winit: ResMut<WinitSettings>, mut windows: Query<&mut Window, With<PrimaryWindow>>, mut told: Local<Option<(bool, Option<f32>)>>) {
    let wait = |beat: f32| UpdateMode::Reactive { wait: Duration::from_secs_f32(beat), react_to_device_events: false, react_to_user_events: false, react_to_window_events: false };
    // (whoever takes pictures of the game wants every one there is, unless it is this he looks at)
    let (posed, asked) = *told.get_or_insert_with(|| (crate::screen::posed() && asked().is_none(), asked().flatten()));
    let pace = if posed { Pace::Screen } else { save.pace };
    let beat = asked.or(pace.beat());
    let mode = beat.map_or(UpdateMode::Continuous, wait);
    // (without a limit: what Bevy does with a window that is not in front)
    let behind = beat.map_or(UpdateMode::reactive_low_power(Duration::from_secs_f32(1.0 / 60.0)), wait);
    if winit.focused_mode != mode || winit.unfocused_mode != behind {
        info!("PACE {}", asked.map_or(pace.name().to_string(), |b| format!("{:.1}", 1.0 / b)));
        (winit.focused_mode, winit.unfocused_mode) = (mode, behind);
    }
    let present = if pace == Pace::Free { PresentMode::AutoNoVsync } else { PresentMode::Fifo };
    for mut w in &mut windows {
        if w.present_mode != present {
            w.present_mode = present;
        }
    }
}

/// How long the last forty of them took.
fn count(mut last: Local<Option<std::time::Instant>>, mut took: Local<Vec<f32>>) {
    let now = std::time::Instant::now();
    if let Some(was) = last.replace(now) {
        took.push((now - was).as_secs_f32() * 1000.0);
    }
    if took.len() >= 40 {
        took.sort_by(f32::total_cmp);
        let of = |share: f32| took[((took.len() - 1) as f32 * share) as usize];
        info!("PACED {:.1} ms a picture on average; {:.1} at the least, {:.1} in the middle, {:.1} at the most", took.iter().sum::<f32>() / took.len() as f32, of(0.0), of(0.5), of(1.0));
        took.clear();
    }
}
