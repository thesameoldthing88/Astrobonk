//! From one page of the front of house to the next: strips of tape are slapped across the glass,
//! the page is changed behind them, and they are pulled off again. A third of a second, and the
//! new page can be used from the moment it is there.
//!
//! The menus say where they are going with [`Peel::set`], the same word `NextState` uses. A page
//! that is laid over the camp is asked for with [`Peel::over`], and whoever is on a page and has
//! enough of it says [`Peel::back`]: to the title or to the camp, wherever he came from.
//! Anything into or out of a run belongs to `curtain.rs` and goes straight through.
//!
//! Presentation only: not registered in `headless.rs`.

use super::kit::{ease_out, Feel, Kit, Tape, INK};
use crate::camp::page::{Front, Over};
use crate::AppState;
use bevy::prelude::*;

/// Seconds to put it on, and to pull it off. With the frame it takes to change the page behind
/// it that is a third of a second, which is all that anybody gets to stand in the way.
const ON: f32 = 0.11;
const OFF: f32 = 0.17;
/// How crooked it goes on.
const TILT: f32 = -0.13;
const STRIPS: usize = 5;

/// Where it goes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Goal {
    State(AppState),
    Over(Over),
}

/// What is being done with the tape.
#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum Way {
    #[default]
    Idle,
    /// On, for so long now, to change to this.
    On(f32, Goal),
    Off(f32),
}

#[derive(Resource, Default)]
pub struct Peel {
    way: Way,
    held: bool,
}

impl Peel {
    /// Go there. Whoever asked first is served.
    pub fn set(&mut self, to: AppState) {
        self.go(Goal::State(to));
    }

    /// Lay that over the camp, or take away what is.
    pub fn over(&mut self, to: Over) {
        self.go(Goal::Over(to));
    }

    /// Where he came from.
    pub fn back(&mut self, front: &Front) {
        self.go(if front.at_the_camp() { Goal::Over(Over::Nothing) } else { Goal::State(AppState::MainMenu) });
    }

    fn go(&mut self, to: Goal) {
        if !matches!(self.way, Way::On(..)) {
            self.way = Way::On(0.0, to);
        }
    }

    /// `--visit`: put on this far (0 to 1) and left there, or let go of.
    pub fn hold(&mut self, at: Option<(f32, AppState)>) {
        (self.way, self.held) = at.map_or((Way::Idle, false), |(at, to)| (Way::On(at.clamp(0.01, 1.0) * ON, Goal::State(to)), true));
    }
}

/// What is on the glass, and which page it says.
#[derive(Component)]
pub(super) struct Strips(Goal);
#[derive(Component)]
pub(super) struct Lane(usize);
/// All there is for whoever turned the movement down.
#[derive(Component)]
pub(super) struct Dusk;

/// What the place is called, and the tape it is on.
fn sign(to: Goal) -> (&'static str, Tape) {
    match to {
        Goal::State(AppState::CharSelect) | Goal::Over(Over::Wardrobe) => ("WARDROBE", Tape::Mint),
        Goal::State(AppState::PlanetSelect) | Goal::Over(Over::Chart) => ("WHERE TO", Tape::Sky),
        Goal::State(AppState::Tomes) | Goal::Over(Over::Shelf) => ("TOMES", Tape::Violet),
        Goal::Over(Over::Nothing) => ("AND OUT AGAIN", Tape::Gold),
        Goal::State(_) => ("ASTROBONK", Tape::Gold),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn peel(
    mut commands: Commands,
    time: Res<Time<Real>>,
    feel: Res<Feel>,
    kit: Res<Kit>,
    ui_scale: Res<UiScale>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut peel: ResMut<Peel>,
    (mut next, mut over): (ResMut<NextState<AppState>>, ResMut<NextState<Over>>),
    up: Query<(Entity, &Strips)>,
    mut lanes: Query<(&Lane, &mut UiTransform)>,
    mut dusk: Query<&mut BackgroundColor, With<Dusk>>,
) {
    let dt = if peel.held { 0.0 } else { time.delta_secs().min(feel.step) };
    let still = feel.shake <= 0.01;
    let size = windows.iter().next().map_or(Vec2::new(1280.0, 720.0), |w| w.size()) / ui_scale.0.max(0.01);
    let long = size.x + size.y * 0.3 + 120.0;
    let (at, going) = match peel.way {
        Way::Idle => {
            for (e, _) in &up {
                commands.entity(e).despawn();
            }
            return;
        }
        // (the curtain does those)
        Way::On(_, Goal::State(to @ (AppState::InRun | AppState::Results))) => {
            peel.way = Way::Idle;
            next.set(to);
            return;
        }
        Way::On(t, to) => {
            if !up.iter().any(|(_, s)| s.0 == to) {
                // (whoever is quicker than the last of the old tape gets new tape: it says where
                // he is going, not where he has been)
                for (e, _) in &up {
                    commands.entity(e).despawn();
                }
                put_up(&mut commands, &kit, to, size, long, still);
                peel.way = Way::On(t.max(0.001), to);
                return;
            }
            let t = t + dt;
            peel.way = Way::On(t, to);
            if t >= ON + 0.015 {
                match to {
                    Goal::State(to) => next.set(to),
                    Goal::Over(to) => over.set(to),
                }
                peel.way = Way::Off(0.0);
            }
            (t, false)
        }
        Way::Off(t) => {
            // (the first frame of a new page is a slow one, and not to be counted)
            let t = if t == 0.0 { 0.0001 } else { t + dt };
            peel.way = if t > OFF + 0.04 { Way::Idle } else { Way::Off(t) };
            (t, true)
        }
    };
    for (lane, mut tf) in &mut lanes {
        let late = 0.012 * ((lane.0 * 3) % STRIPS) as f32;
        let side = if lane.0 % 2 == 0 { -1.0 } else { 1.0 };
        let x = if going {
            let u = ((at - late) / OFF).clamp(0.0, 1.0);
            -side * long * u * u
        } else {
            side * long * (1.0 - ease_out((at / (ON - late)).clamp(0.0, 1.0)))
        };
        let along = Rot2::radians(TILT) * Vec2::new(x, 0.0);
        tf.translation = Val2::px(along.x, along.y);
    }
    for mut c in &mut dusk {
        c.0 = INK.with_alpha(if going { 1.0 - at / OFF } else { at / ON }.clamp(0.0, 1.0));
    }
}

fn put_up(commands: &mut Commands, kit: &Kit, to: Goal, size: Vec2, long: f32, still: bool) {
    let mut root = commands.spawn((
        Strips(to),
        Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), overflow: Overflow::clip(), ..default() },
        GlobalZIndex(8000),
        Pickable::IGNORE,
    ));
    if still {
        root.insert((Dusk, BackgroundColor(INK.with_alpha(0.0))));
        return;
    }
    /// How much of a strip is under the next one, or off the glass: its edge is not a ruler's.
    const LAP: f32 = 30.0;
    // (as long as the screen is wide, and enough of them to cover it lying crooked)
    let step = (size.y * TILT.cos() + size.x * TILT.sin().abs() + LAP) / STRIPS as f32;
    let tall = step + LAP;
    let (words, tape) = sign(to);
    root.with_children(|p| {
        for i in 0..STRIPS {
            let middle = i == STRIPS / 2;
            let off = (i as f32 - (STRIPS - 1) as f32 * 0.5) * step;
            let c = size * 0.5 + Rot2::radians(TILT) * Vec2::new(0.0, off);
            let tape = if middle { tape } else { Tape::Ink };
            p.spawn((
                Lane(i),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(c.x - long * 0.5),
                    top: Val::Px(c.y - tall * 0.5),
                    width: Val::Px(long),
                    height: Val::Px(tall),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                kit.strip(tape),
                UiTransform { translation: Val2::px(long * 4.0, 0.0), rotation: Rot2::radians(TILT), ..default() },
                ZIndex(i32::from(middle)),
            ))
            .with_children(|p| {
                if middle {
                    p.spawn(kit.punched(tape, words, step * 0.52));
                }
            });
        }
    });
}
