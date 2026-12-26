//! What the bell says, in letters: DING off one corner of the door and DONG off the other, for as
//! long as the note hangs in the air. It is a cartoon; and for whoever plays without the sound, it is
//! the bell.

use super::look::Facade;
use super::{DONG, HIGH};
use crate::film::InThePicture;
use crate::ground::seen_from;
use crate::planet::CurrentPlanet;
use crate::player::PlayerRig;
use crate::run::RunState;
use crate::ui::kit::{ease_out, overshoot, Feel, Kit, Sticker, CREAM, GOLD, PINK};
use bevy::prelude::*;

/// What it says, how long after the bell, where from the foot of the door (metres to its right and up),
/// how crooked, and how big.
const WORDS: [(&str, f32, Vec2, f32, f32); 2] = [("DING", 0.0, Vec2::new(-2.15, HIGH + 0.05), -9.0, 0.92), ("DONG!", DONG, Vec2::new(2.30, HIGH - 0.40), 7.0, 1.06)];
/// Seconds a word is there, and how big it is on a door that stands ten metres off (UI units).
const LASTS: f32 = 1.15;
const SIZE: f32 = 40.0;
const BURST: f32 = 190.0;

#[derive(Component)]
pub(super) struct Word(usize);

#[derive(Component)]
pub(super) struct Said;

/// Two stickers on the glass, over the place in the world where they belong.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn say(
    mut commands: Commands,
    (kit, feel): (Res<Kit>, Res<Feel>),
    (run, planet): (Res<RunState>, Option<Res<CurrentPlanet>>),
    look: Res<Facade>,
    ui_scale: Res<UiScale>,
    eye: Query<(&Camera, &GlobalTransform), With<PlayerRig>>,
    root: Query<Entity, With<Said>>,
    mut words: Query<(&Word, &mut UiTransform, &mut Visibility)>,
) {
    let ago = run.rung.map(|r| r.ago).filter(|a| (0.0..DONG + LASTS).contains(a));
    let (Some(ago), Some(foot), Some(planet), Ok((cam, eye))) = (ago, look.foot(), planet, eye.single()) else {
        for e in &root {
            commands.entity(e).despawn();
        }
        return;
    };
    if root.is_empty() {
        let point = || Node { position_type: PositionType::Absolute, width: Val::Px(0.0), height: Val::Px(0.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() };
        commands
            .spawn((Said, InThePicture, Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, GlobalZIndex(-1), Pickable::IGNORE))
            .with_children(|c| {
                for (i, w) in WORDS.iter().enumerate() {
                    c.spawn((Word(i), point(), UiTransform::from_scale(Vec2::ZERO), Visibility::Hidden, Pickable::IGNORE)).with_children(|c| {
                        let square = Node { position_type: PositionType::Absolute, width: Val::Px(BURST), height: Val::Px(BURST * 0.8), left: Val::Px(-BURST * 0.5), top: Val::Px(-BURST * 0.4), ..default() };
                        c.spawn((square, kit.picture(&kit.burst, PINK), Pickable::IGNORE));
                        c.spawn((Sticker::new(w.0, SIZE, if i == 0 { CREAM } else { GOLD }), Node { flex_shrink: 0.0, ..default() }, Pickable::IGNORE));
                    });
                }
            });
        return;
    }
    let (at, away) = (eye.translation(), eye.translation().distance(foot.translation));
    let round = at.normalize_or(Vec3::Y).angle_between(foot.translation.normalize_or(Vec3::NEG_Y));
    let seen = round < seen_from(at.length(), planet.radius, HIGH);
    for (w, mut tf, mut vis) in &mut words {
        let (_, after, place, lean, big) = WORDS[w.0];
        let t = ago - after;
        let here = foot.transform_point(place.extend(0.25) + Vec3::Y * 0.30 * ease_out(t / LASTS));
        let here = cam.world_to_viewport(eye, here).ok().filter(|_| seen && (0.0..LASTS).contains(&t));
        let Some(p) = here else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        vis.set_if_neq(Visibility::Inherited);
        // it springs out, shivers as a struck thing does, and is gone as it came
        let out = overshoot(t / 0.20, 2.4) * (1.0 - ((t - LASTS + 0.16) / 0.16).clamp(0.0, 1.0).powi(2));
        let shivers = 5.5 * feel.shake * (-t * 3.6).exp() * (t * 58.0).sin();
        let p = p / ui_scale.0.max(0.01);
        *tf = UiTransform { translation: Val2::px(p.x, p.y), scale: Vec2::splat(out.max(0.0) * big * (10.0 / away.max(1.0)).clamp(0.42, 1.35)), rotation: Rot2::degrees(lean + shivers) };
    }
}
