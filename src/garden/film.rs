//! Films of it (`--dev --autodrop --planet home --film home`): a whole visit from the first step to the
//! way up, at full length, with somebody at the keys who has never been here. `homewindow`, `homecomes`,
//! `homegrass` and `homedark` begin a little before that beat, `homeagain` is somebody who has been.
//! `--netlog` it, and two windows can do it together: `--with-friend` lies down second.

use super::evening::{self as ev, Act, Evening};
use super::{spot, AT_THE_WINDOW};
use crate::film::Reel;
use crate::input::{Act as Hand, Acts};
use crate::planet::CurrentPlanet;
use crate::player::{CamRig, InputIntent, LocalPlayer, Player};
use crate::run::RunState;
use crate::save::MetaSave;
use crate::sphere;
use bevy::prelude::*;

/// The scene, from which second on, and for how long.
const SCENES: [(&str, f32, f32); 7] = [
    ("home", 0.0, 176.0),
    ("homewindow", 0.0, 34.0),
    ("homecomes", 0.0, 30.0),
    ("homegrass", 0.0, ev::BONK + 4.0),
    ("homedark", 0.0, 12.0 + ev::OVER),
    ("homecredits", 0.0, 6.0 + super::credits::ALL),
    ("homeagain", 0.0, 60.0),
];

pub fn length(scene: &str) -> Option<(f32, f32)> {
    SCENES.iter().find(|s| s.0 == scene).map(|s| (s.1, s.2))
}

/// Where he lies in the scenes that begin there (`spot`).
const BED: Vec2 = Vec2::new(2.1, 4.3);

/// Somebody who has been about for a while: this is what he has knocked into the rings.
pub fn rings(save: &mut MetaSave) {
    use crate::content::enemies::{BossKind, EnemyKind};
    use crate::content::planets::PlanetKind;
    use crate::met::Who;
    for (n, (world, boss)) in [(PlanetKind::Moon, BossKind::Craterpillar), (PlanetKind::Mars, BossKind::Anubot), (PlanetKind::Pebble, BossKind::Ballerina), (PlanetKind::Brrrr9, BossKind::Prospector9), (PlanetKind::DarkMoon, BossKind::HollowCosmonaut)].into_iter().enumerate() {
        let ring = save.home.rings.entry(world).or_default();
        for (i, k) in EnemyKind::ALL.into_iter().filter(|k| k.def().scale < 2.0).enumerate() {
            if (i + n) % 3 != 0 {
                ring.insert(Who::Enemy(k), 40 + (i as u32 * 97 + n as u32 * 61) % 340);
            }
        }
        ring.insert(Who::Boss(boss), 2 + n as u32 % 3);
    }
}

/// What his feet do, by himself: (from second, to where in the door's frame).
fn walks(e: &Evening, scene: &str) -> Option<(Vec2, f32)> {
    let at = |x: f32, z: f32| Some((Vec2::new(x, z), 0.35));
    match e.act {
        Act::Walk if scene == "homeagain" => if e.t > 3.0 { at(0.5, 4.2) } else { None },
        // he looks at it all for a while; goes up the path; looks at the tree; and then the door
        Act::Walk => match e.t {
            t if t < 3.2 => None,
            t if t < 10.0 => at(-1.3, 4.6),
            _ if scene == "homewindow" => at(AT_THE_WINDOW.x, AT_THE_WINDOW.z + 0.5),
            t if e.rang < 2 && t < 60.0 => at(0.0, 0.95),
            _ => at(AT_THE_WINDOW.x, AT_THE_WINDOW.z + 0.5),
        },
        // away from the window and down the garden
        // (round the fence, and not through it)
        Act::Comes => at(2.4 + 0.1 * e.t.min(8.0), 5.0 + (e.t * 0.7).min(4.0)),
        _ => None,
    }
}

/// Somebody at the keys.
#[allow(clippy::too_many_arguments)]
fn plays(
    reel: Res<Reel>,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    mut run: ResMut<RunState>,
    mut save: ResMut<MetaSave>,
    mut acts: ResMut<Acts>,
    mut rig: ResMut<CamRig>,
    mut q: Query<(&mut Player, &mut InputIntent), With<LocalPlayer>>,
    (mut begun, mut wait): (Local<bool>, Local<f32>),
) {
    let Ok((mut p, mut i)) = q.single_mut() else { return };
    let (scene, r) = (reel.scene().to_owned(), planet.radius);
    if !std::mem::replace(&mut *begun, true) {
        let (x, z, act, t) = match scene.as_str() {
            "homewindow" => (AT_THE_WINDOW.x - 0.1, AT_THE_WINDOW.z + 0.8, Act::Walk, 30.0),
            "homecomes" => (1.8, 2.4, Act::Comes, 0.0),
            "homegrass" => (BED.x, BED.y, Act::Lies, 0.0),
            "homedark" => (BED.x, BED.y, Act::Lies, ev::BONK - 12.0),
            "homecredits" => (BED.x, BED.y, Act::Dark, ev::OVER - 6.0),
            _ => (0.0, 0.0, Act::Walk, 0.0),
        };
        if scene == "homeagain" {
            save.home.times = 1;
        }
        if t > 0.0 || act != Act::Walk {
            p.dir = spot(x, z);
            p.facing = sphere::tangent_frame(p.dir).0;
            run.evening = Evening { act, t, ..default() };
        }
        if act >= Act::Lies {
            // he lies there, and somebody was four metres off when he lay down
            let (at, looks) = (spot(BED.x, BED.y), spot(BED.x + 1.0, BED.y + 5.0));
            let looks = (looks - at * looks.dot(at)).normalize_or(p.facing);
            let dir = sphere::offset_dir(at, looks, ev::WAITS, r);
            let from = ev::Him { dir, way: (at - dir * at.dot(dir)).normalize_or(-looks), steps: 40.0 };
            p.facing = looks;
            let him = ev::walk(from, (at, looks), if act == Act::Lies { t } else { ev::BONK });
            run.evening = Evening { act, t, there: 1, bed: Some((at, looks)), from: Some(from), him: Some(him), ..default() };
        }
        if save.home.rings.is_empty() {
            rings(&mut save);
        }
    }
    *wait -= time.delta_secs();
    let e = run.evening;
    let mut to = walks(&e, &scene);
    let him = e.him.map(|h| (h.dir, sphere::arc_dist(h.dir, p.dir, r)));
    if let (Act::Comes, Some((_, far))) = (e.act, him) {
        // it comes over the hill, and he stands and looks at it
        to = to.filter(|_| far > 14.5);
        if far < if scene == "homecomes" { 0.0 } else { 5.2 } && *wait <= 0.0 {
            acts.poke(Hand::Use);
            *wait = 1.0;
        }
    }
    i.wish = Vec3::ZERO;
    if let Some((to, near)) = to {
        let goal = spot(to.x, to.y);
        let far = sphere::arc_dist(p.dir, goal, r);
        if far > near {
            i.wish = (goal - p.dir * goal.dot(p.dir)).normalize_or_zero();
        } else if e.act == Act::Walk && e.t > 6.0 && *wait <= 0.0 && run.rung.is_none() && scene != "homeagain" {
            if e.rang < 2 && (to - Vec2::new(0.0, 0.95)).length() < 0.1 {
                i.interact = true;
            } else if e.rang >= 2 || e.t > 60.0 || scene == "homewindow" {
                acts.poke(Hand::Use);
                *wait = 1.0;
            }
        }
    }
    if scene == "homeagain" && *wait <= 0.0 && matches!(e.act, Act::Lies) && e.t > 4.0 {
        acts.poke(Hand::Use);
        *wait = 1.0;
    }
    // his eyes: on the house, and then on whoever is coming
    let up = p.dir;
    let eyes = match (e.act, him) {
        (Act::Comes, Some((d, _))) => d,
        (Act::Comes, None) => spot(0.6, 9.0),
        (Act::Walk, _) if e.t < 3.0 => spot(1.0, -1.0),
        (Act::Walk, _) if (6.0..9.5).contains(&e.t) => spot(super::OAK.0, super::OAK.1),
        _ => spot(1.2, -2.0),
    };
    let ahead = (eyes - up * eyes.dot(up)).normalize_or(rig.forward);
    let now = (rig.forward - up * rig.forward.dot(up)).normalize_or(ahead);
    rig.forward = crate::bosses::turned(now, ahead, up, 0.75 / crate::film::FPS);
}

/// For `film::FilmPlugin`.
pub fn plugin(app: &mut App) {
    let mine = |reel: Res<Reel>| length(reel.scene()).is_some() && reel.rolling();
    app.add_systems(
        Update,
        plays
            .after(crate::player::gather_local_input)
            .before(super::manners)
            .before(crate::interact::interact_system)
            .before(crate::film::shoot)
            .run_if(in_state(crate::AppState::InRun))
            .run_if(resource_exists::<CurrentPlanet>)
            .run_if(mine),
    );
}
