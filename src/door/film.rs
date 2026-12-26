//! A film of it (`--dev --autodrop --film bell|ajar|through|friend`, `film.rs`): he comes over the
//! horizon and rings, and everybody on the planet turns his head; what falls out on the ground once
//! whoever waited there is down; him going in, with the piece of the road behind it; and somebody else
//! going in while he stands by and looks the other way.

use super::{front, stands, DONG, HOLD};
use crate::config::*;
use crate::content::enemies::EnemyKind;
use crate::enemies;
use crate::film::{cue, Reel, FPS};
use crate::messages::KillMsg;
use crate::planet::CurrentPlanet;
use crate::player::{CamRig, InputIntent, LocalPlayer, Player};
use crate::run::scaling::Scaling;
use crate::run::{PlayerState, RunPhase, RunState};
use crate::sphere;
use bevy::prelude::*;

/// The scene, from which second on, and for how long.
const SCENES: [(&str, f32, f32); 4] = [("bell", 0.2, 10.6), ("ajar", 0.2, 6.0), ("through", 0.2, 9.4), ("friend", 0.2, 4.0)];

pub fn length(scene: &str) -> Option<(f32, f32)> {
    SCENES.iter().find(|s| s.0 == scene).map(|s| (s.1, s.2))
}

/// How far off he starts (m), and when he has his finger on the bell.
const FAR: f32 = 30.0;
const RINGS: f32 = 4.0;

#[allow(clippy::too_many_arguments)]
fn stage(
    mut commands: Commands,
    mut reel: ResMut<Reel>,
    (planet, assets): (Res<CurrentPlanet>, Res<enemies::EnemyAssets>),
    mut run: ResMut<RunState>,
    phase: Res<RunPhase>,
    mut rig: ResMut<CamRig>,
    mut director: ResMut<enemies::Director>,
    look: Res<super::look::Facade>,
    mut me: Query<(&mut Player, &mut PlayerState), With<LocalPlayer>>,
    mut kills: MessageWriter<KillMsg>,
    mut pending: ResMut<crate::director::PendingStage>,
    mut gone: Local<bool>,
) {
    let Ok((mut p, mut ps)) = me.single_mut() else { return };
    // (behind the door he is on his own)
    *gone |= run.between.is_some();
    if *phase != RunPhase::Playing || *gone {
        return;
    }
    (ps.xp, ps.hp) = (-1.0e5, ps.stats.max_hp);
    ps.weapons.clear();
    director.spawn_bank = -50.0;
    let name = reel.scene().to_owned();
    let (door, r, t) = (stands(planet.kind), planet.radius, reel.t());
    let from = front(planet.kind);
    if cue(&reel, 0.0) {
        // he stands where the scene begins, and the camera has always been behind him
        let far = match name.as_str() {
            "bell" => FAR.min(r * 1.2),
            "ajar" => 6.6,
            "friend" => 5.5,
            _ => 9.0,
        };
        let aside = if name == "friend" { 0.9 } else { 0.0 };
        let dir = sphere::offset_dir(door, Quat::from_axis_angle(door, aside) * from, far, r);
        (p.dir, p.height, p.vel_t, p.vel_r, p.grounded) = (dir, 0.0, Vec3::ZERO, 0.0, true);
        let ahead = (door - dir * door.dot(dir)).normalize_or(from);
        // (he is looking at the view)
        let ahead = if name == "friend" { Quat::from_axis_angle(dir, 2.4) * ahead } else { ahead };
        (p.facing, p.look) = (ahead, ahead);
        (rig.forward, rig.last_body, rig.unshaken) = (ahead, None, None);
        rig.pitch = CAM_PITCH - 0.06;
    }
    if name == "bell" && cue(&reel, 1.6) {
        // a few of them, wherever they were going
        let sc = Scaling::for_run(&run, 1);
        let rng = &mut rand::thread_rng();
        use EnemyKind::*;
        for (i, kind) in [Shambler, Shambler, Bruiser, Shambler, Spitter, Shambler, Sprinter, Shambler, Bruiser, Shambler, Shambler, Spitter].into_iter().enumerate() {
            let way = Quat::from_axis_angle(door, (i as f32 * 0.618).fract() * 5.2 - 2.6) * -from;
            let dir = sphere::offset_dir(door, way, 6.0 + (i as f32 * 0.38).fract() * 11.0, r);
            reel.cast().push(enemies::spawn_enemy_at(&mut commands, &assets, &planet, kind, dir, false, &sc, rng));
        }
    }
    if name != "bell" && cue(&reel, if name == "ajar" { 0.9 } else { 0.0 }) {
        // it has been a short evening for whoever waited here
        let at = sphere::offset_dir(door, Quat::from_axis_angle(door, 1.0) * from, 13.0, r);
        (run.boss_spawned, run.boss_dead) = (true, true);
        let affixes = crate::content::enemies::AffixSet::EMPTY;
        kills.write(KillMsg { pos: planet.surface_point(at), dir: at, kind: None, boss: None, elite: false, xp: 0.0, is_boss: true, is_miniboss: false, is_pot: false, affixes, by: None });
    }
    if name == "friend" {
        // somebody else has his hand on the knob
        if cue(&reel, 1.3) {
            pending.0 = Some(super::leads_to(run.stage, true));
        }
        return;
    }
    // he keeps his eyes on it, and a little to one side of it
    let Some((window, _)) = look.window() else { return };
    let up = p.dir;
    let to = window.normalize_or(door);
    let ahead = Quat::from_axis_angle(up, if name == "bell" { 0.10 } else { -0.12 }) * (to - up * to.dot(up)).normalize_or(rig.forward);
    let now = (rig.forward - up * rig.forward.dot(up)).normalize_or(ahead);
    if t < RINGS + HOLD + DONG || name != "bell" {
        rig.forward = crate::bosses::turned(now, ahead, up, 1.6 / FPS);
    }
}

fn stunt(reel: Res<Reel>, (planet, run): (Res<CurrentPlanet>, Res<RunState>), look: Res<super::look::Facade>, mut q: Query<(&Player, &mut InputIntent), With<LocalPlayer>>, mut gone: Local<bool>) {
    let (Ok((p, mut i)), Some((window, _))) = (q.single_mut(), look.window()) else { return };
    *gone |= run.between.is_some();
    if *gone {
        return;
    }
    let (door, t) = (window.normalize_or(Vec3::NEG_Y), reel.t());
    let away = sphere::arc_dist(p.dir, door, planet.radius);
    let to = (door - p.dir * door.dot(p.dir)).normalize_or_zero();
    let goes = match reel.scene() {
        "bell" => away > 2.1,
        "through" => t > 1.0 && away > 2.1,
        _ => false,
    };
    i.wish = if goes { to } else { Vec3::ZERO };
    i.interact = match reel.scene() {
        "bell" => t >= RINGS && t < RINGS + HOLD + 0.2,
        "through" => t > 1.0 && away < 2.4 && (t * FPS) as u32 % 12 == 0,
        _ => false,
    };
}

/// For `film::FilmPlugin`.
pub fn plugin(app: &mut App) {
    let mine = |reel: Res<Reel>| length(reel.scene()).is_some() && reel.rolling();
    app.add_systems(
        Update,
        (
            stage.before(crate::director::run_clock).before(crate::film::shoot),
            // (a press lives for one frame: it has to be there when somebody asks for it)
            stunt.after(crate::player::gather_local_input).before(crate::player::player_input).before(crate::interact::interact_system).before(crate::film::shoot),
        )
            .run_if(in_state(crate::AppState::InRun))
            .run_if(resource_exists::<CurrentPlanet>)
            .run_if(mine),
    );
}
