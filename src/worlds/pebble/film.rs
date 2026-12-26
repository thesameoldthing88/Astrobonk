//! Films of what only happens here (`--dev --autodrop --film catch|skittles|roof`, `film.rs`): what he
//! throws goes over the horizon in front of him and comes back over the one behind him; the train goes
//! through a dozen of them; and he goes round on the roof of it. `--film play --leaps`: whatever else is
//! going on, every few seconds he jumps as high as he can and looks down at it. (That is the picture.)

use super::train::{beside_it, on_track, way_at, Timetable, LONG, SPEED};
use crate::config::*;
use crate::content::enemies::EnemyKind;
use crate::content::weapons::WeaponKind;
use crate::enemies;
use crate::film::{cue, Reel, FPS};
use crate::planet::CurrentPlanet;
use crate::player::{CamRig, InputIntent, LocalPlayer, Player};
use crate::run::scaling::Scaling;
use crate::run::{PlayerState, RunPhase, RunState, WeaponInstance};
use crate::sphere;
use bevy::prelude::*;

/// The scene, from which second on, and for how long.
const SCENES: [(&str, f32, f32); 3] = [("catch", 0.2, 8.0), ("skittles", 0.2, 6.0), ("roof", 0.2, 9.0)];

pub fn length(scene: &str) -> Option<(f32, f32)> {
    SCENES.iter().find(|s| s.0 == scene).map(|s| (s.1, s.2))
}

/// When the train is where the scene wants it (s).
const COMES: f32 = 3.2;

#[allow(clippy::too_many_arguments)]
fn stage(
    mut commands: Commands,
    mut reel: ResMut<Reel>,
    (planet, assets, timetable): (Res<CurrentPlanet>, Res<enemies::EnemyAssets>, Res<Timetable>),
    run: Res<RunState>,
    phase: Res<RunPhase>,
    mut rig: ResMut<CamRig>,
    mut director: ResMut<enemies::Director>,
    mut me: Query<(&mut Player, &mut PlayerState), With<LocalPlayer>>,
) {
    let Ok((mut p, mut ps)) = me.single_mut() else { return };
    let Some(train) = timetable.train(&planet).filter(|_| *phase == RunPhase::Playing) else { return };
    (ps.xp, ps.hp) = (-1.0e5, ps.stats.max_hp);
    director.spawn_bank = -50.0;
    let name = reel.scene().to_owned();
    let r = planet.radius;
    let mut stands = |p: &mut Player, dir: Vec3, ahead: Vec3| {
        (p.dir, p.height, p.vel_t, p.vel_r, p.grounded) = (dir, 0.0, Vec3::ZERO, 0.0, true);
        let ahead = (ahead - dir * ahead.dot(dir)).normalize_or(sphere::tangent_frame(dir).0);
        (p.facing, p.look) = (ahead, ahead);
        (rig.forward, rig.last_body, rig.unshaken) = (ahead, None, None);
    };
    let sc = Scaling::for_run(&run, 1);
    let rng = &mut rand::thread_rng();
    match name.as_str() {
        "catch" if cue(&reel, 0.0) => {
            // (down the lane that has the most of nothing in it, and somebody at this end of it)
            stands(&mut p, sphere::offset_dir(Vec3::Y, Vec3::X, 6.0, r), Vec3::NEG_Z);
            ps.weapons = vec![WeaponInstance { kind: WeaponKind::Wrench, level: 3, cd: 1.0 }];
            for (deg, far) in [(-9.0f32, 6.0), (7.0, 7.2), (1.0, 9.0)] {
                let dir = sphere::offset_dir(p.dir, Quat::from_axis_angle(p.dir, deg.to_radians()) * p.facing, far, r);
                reel.cast().push(enemies::spawn_enemy_at(&mut commands, &assets, &planet, EnemyKind::Shambler, dir, false, &sc, rng));
            }
        }
        "skittles" if cue(&reel, 0.0) => {
            ps.weapons.clear();
            // he stands beside the track, and it comes from the left
            let s = train.nose + SPEED * COMES;
            stands(&mut p, (on_track(s) + beside_it() * 0.36).normalize(), -beside_it());
            for i in 0..14 {
                let at = s + (i as f32 * 0.38).fract() * 9.0 - 3.0;
                let d = (on_track(at) + beside_it() * ((i as f32 * 0.618).fract() - 0.5) * 0.10).normalize();
                reel.cast().push(enemies::spawn_enemy_at(&mut commands, &assets, &planet, [EnemyKind::Shambler, EnemyKind::Bruiser, EnemyKind::Shambler][i % 3], d, false, &sc, rng));
            }
        }
        "roof" => {
            if cue(&reel, 0.0) {
                ps.weapons.clear();
                stands(&mut p, on_track(train.nose - LONG - 7.0), way_at(train.nose - LONG - 7.0));
                p.vel_t = p.facing * PLAYER_RUN_SPEED * SLIDE_BOOST;
                p.slide_timer = SLIDE_TIME;
            }
            // (and the lens keeps behind it)
            let up = p.dir;
            let ahead = Quat::from_axis_angle(up, 0.42) * way_at(super::train::from_track(up).0);
            let now = (rig.forward - up * rig.forward.dot(up)).normalize_or(ahead);
            rig.forward = crate::bosses::turned(now, ahead, up, 1.2 / FPS);
        }
        _ => {}
    }
    // whoever is there to be knocked over stands there until he is
    for e in reel.cast().iter().filter(|_| name == "skittles") {
        commands.entity(*e).try_insert(enemies::Stunned { secs: 0.2 });
    }
}

fn stunt(reel: Res<Reel>, mut q: Query<(&Player, &mut InputIntent), With<LocalPlayer>>) {
    let Ok((p, mut i)) = q.single_mut() else { return };
    // (on the roof he strolls to the front, because he can)
    i.wish = match reel.scene() {
        "roof" if (3.0..4.2).contains(&reel.t()) && p.height > 1.0 => p.facing * 0.5,
        _ => Vec3::ZERO,
    };
}

/// Up, up again if he can, and a look down.
fn leaps(reel: Res<Reel>, mut rig: ResMut<CamRig>, mut q: Query<(&Player, &mut InputIntent), With<LocalPlayer>>) {
    let Ok((p, mut i)) = q.single_mut() else { return };
    let t = reel.t() % 4.4;
    let at = |s: f32| t >= s && t - 1.0 / FPS < s;
    i.jump |= at(0.4) || at(1.15) || at(1.9);
    i.jump_held |= (0.4..2.6).contains(&t);
    let want = if p.height > 1.5 { 1.12 } else { CAM_PITCH };
    rig.pitch += (want - rig.pitch) * (1.0 - (-3.4 / FPS).exp());
}

/// For `film::FilmPlugin`.
pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            (
                stage.before(crate::director::run_clock),
                stunt.after(crate::player::gather_local_input).before(crate::player::player_input),
            )
                .run_if(|reel: Res<Reel>| length(reel.scene()).is_some() && reel.rolling()),
            leaps.after(crate::player::gather_local_input).before(crate::player::player_input).run_if(|| crate::dev_flag("--leaps")),
        )
            .before(crate::film::shoot)
            .run_if(in_state(crate::AppState::InRun))
            .run_if(resource_exists::<CurrentPlanet>),
    );
}
