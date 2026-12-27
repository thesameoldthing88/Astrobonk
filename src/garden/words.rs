//! BLACK, and two words: over the left one ASTRO, over the right one BONK. They stand where the two of
//! them were a moment ago, in a picture that is not there any more, so whoever looks for his name finds
//! out whose it is.

use super::evening::{self as ev, smooth, Act};
use crate::player::PlayerRig;
use crate::run::RunState;
use crate::ui::kit::{self, Sticker, CREAM};
use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, dark.run_if(in_state(crate::AppState::InRun).and(resource_exists::<RunState>))).add_systems(OnEnter(crate::AppState::Results), lifts).add_systems(OnEnter(crate::AppState::MainMenu), lifts);
}

const SIZE: f32 = 92.0;
/// How far above the middle of each of them (m).
const OVER: [f32; 2] = [0.62, 0.50];

#[derive(Component)]
struct Dark;
#[derive(Component)]
struct Word(usize);

/// Where the two of them are on the glass, in the units a page is laid out in: him, and him.
fn heads(run: &RunState, cam: Option<(&Camera, &GlobalTransform)>, scale: f32, size: Vec2) -> [Vec2; 2] {
    let fallback = [size * Vec2::new(0.29, 0.42), size * Vec2::new(0.71, 0.42)];
    let (Some((cam, at)), Some((bed, looks)), Some(him)) = (cam, run.evening.bed, run.evening.him) else { return fallback };
    let r = crate::worlds::home::RADIUS;
    let head = crate::sphere::offset_dir(bed, looks, 0.45, r);
    let mut out = fallback;
    for (i, dir) in [head, him.dir].into_iter().enumerate() {
        if let Ok(p) = cam.world_to_viewport(at, dir * (r + OVER[i])) {
            out[i] = p / scale;
        }
    }
    // (they do not run into each other, nor off the glass, in whatever window)
    let half = Vec2::new(178.0, 60.0);
    let clamp = |p: Vec2, lo: f32, hi: f32| Vec2::new(p.x.clamp(lo, hi.max(lo)), p.y.clamp(half.y, size.y * 0.72));
    [clamp(out[0], half.x, size.x * 0.5 - half.x), clamp(out[1], size.x * 0.5 + half.x, size.x - half.x)]
}

/// Seconds before the end in which the green dot goes out.
const GOES: f32 = 1.5;

/// How dark it is.
fn over(e: &ev::Evening) -> f32 {
    if e.act == Act::Over {
        return 1.0;
    }
    (1.0 - smooth(ev::RISE.0, ev::RISE.0 + 2.6, e.t)).max(smooth(ev::OVER - GOES, ev::OVER - 0.1, e.t))
}

/// The credits have a darkness of their own.
fn lifts(mut commands: Commands, page: Query<Entity, With<Dark>>) {
    for e in &page {
        commands.entity(e).try_despawn();
    }
}

fn dark(
    mut commands: Commands,
    run: Res<RunState>,
    windows: Query<&Window>,
    scale: Res<UiScale>,
    cam: Query<(&Camera, &GlobalTransform), With<PlayerRig>>,
    page: Query<Entity, With<Dark>>,
    mut back: Query<&mut BackgroundColor, With<Dark>>,
    mut words: Query<(&Word, &mut Sticker, &mut Visibility)>,
) {
    let e = &run.evening;
    let on = run.stage == crate::content::journey::HOME && (e.act == Act::Dark && (e.t < ev::RISE.0 + 3.0 || e.t > ev::OVER - GOES) || e.act == Act::Over);
    let Ok(id) = page.single() else {
        if on {
            let size = windows.iter().next().map_or(Vec2::new(1280.0, 720.0), |w| Vec2::new(w.width(), w.height()) / scale.0);
            let at = heads(&run, cam.iter().next(), scale.0, size);
            commands
                .spawn((Dark, crate::film::InThePicture, Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(Color::BLACK.with_alpha(over(e))), GlobalZIndex(70)))
                .with_children(|p| {
                    for (i, word) in ["ASTRO", "BONK"].into_iter().enumerate() {
                        p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(at[i].x - 300.0), top: Val::Px(at[i].y - SIZE * 0.62), width: Val::Px(600.0), justify_content: JustifyContent::Center, ..default() })
                            .with_children(|p| {
                                p.spawn((Word(i), Sticker::new(word, SIZE, CREAM), Visibility::Hidden));
                            });
                    }
                });
        }
        return;
    };
    if !on {
        commands.entity(id).despawn();
        return;
    }
    for mut b in &mut back {
        kit::set(&mut b, BackgroundColor(Color::BLACK.with_alpha(over(e))));
    }
    for (w, mut s, mut seen) in &mut words {
        let from = [ev::ASTRO, ev::BONK_WORD][w.0];
        // (each is there at once; and both go into the dark they stand in before it lifts)
        let shown = e.act == Act::Dark && e.t >= from && e.t < ev::RISE.0;
        seen.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
        let k = smooth(ev::RISE.0 - 1.1, ev::RISE.0 - 0.1, e.t);
        Sticker::paint(&mut s, CREAM.mix(&Color::BLACK, k));
    }
}
