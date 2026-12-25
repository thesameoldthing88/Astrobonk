//! The film camera (`--dev --autodrop --film SCENE --photo-out PREFIX`): the REAL game, moved on
//! exactly a thirtieth of a second per frame however slowly this machine draws it, with the
//! frames saved. Motion can be judged (and cut into a clip) even on a software renderer that
//! manages five frames a second.
//!
//! | flag | default | what |
//! |---|---|---|
//! | `--from S` `--secs S` | scene's own | which stretch of the scene to keep |
//! | `--every N` | 1 | keep every Nth frame |
//! | `--hud` | off | leave the HUD on |
//! | `--arms A,B` | Wrench | what he is carrying in `arms` (`WeaponKind::named`) |
//!
//! | scene | what happens |
//! |---|---|
//! | `play` | nothing is staged (add `--botinput --autopick`) |
//! | `arms` | a dozen of the horde that will not die, and whatever `--arms` says to hit them with |
//! | `kill` | six of the horde stand round Milo and are hit one after another |
//! | `bang` | a crowd ahead of him is blown up in one go |
//! | `boss` | the stage boss takes its last hit |
//! | `ring` | six hundred kills later, he looks up |
//! | `death` | he takes one too many |

use crate::content::enemies::{BossKind, EnemyKind};
use crate::content::weapons::WeaponKind;
use crate::enemies::{Enemy, EnemyAssets};
use crate::messages::{HitBy, HitMsg, PlayerHitMsg};
use crate::orbit::{Gone, Heft};
use crate::planet::CurrentPlanet;
use crate::player::{CamRig, LocalPlayer, Player};
use crate::run::{RunPhase, RunState};
use crate::sphere;
use crate::AppState;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

pub const FPS: f32 = 30.0;
/// Seconds of real frames drawn before the clapper: pipelines compile, the drop settles.
const LEADER: u32 = 40;

pub struct FilmPlugin;

impl Plugin for FilmPlugin {
    fn build(&self, app: &mut App) {
        if !crate::dev_flag("--film") {
            return;
        }
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / FPS as f64)))
            .insert_resource(Reel::from_args())
            .add_systems(Update, shoot)
            .add_systems(Update, stage.run_if(in_state(AppState::InRun)).before(crate::combat::apply_hits));
    }
}

#[derive(Resource)]
struct Reel {
    scene: String,
    out: String,
    from: f32,
    secs: f32,
    every: u32,
    hud: bool,
    /// Frames since the clapper; the leader counts down first.
    leader: u32,
    frame: u32,
    kept: u32,
    after: u32,
    cast: Vec<Entity>,
}

impl Reel {
    fn from_args() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let arg = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
        let num = |f: &str| arg(f).and_then(|v| v.parse::<f32>().ok());
        let scene = arg("--film").unwrap_or_else(|| "play".into());
        let (from, secs) = match scene.as_str() {
            "arms" => (0.9, 2.4),
            "kill" => (0.9, 3.6),
            "bang" => (0.9, 2.6),
            "boss" => (1.2, 4.0),
            "ring" => (9.0, 3.0),
            "death" => (0.8, 6.0),
            _ => (0.0, 10.0),
        };
        Self {
            out: arg("--photo-out").unwrap_or_else(|| "film".into()),
            from: num("--from").unwrap_or(from),
            secs: num("--secs").unwrap_or(secs),
            every: num("--every").map_or(1, |n| n.max(1.0) as u32),
            hud: args.iter().any(|a| a == "--hud"),
            scene,
            leader: LEADER,
            frame: 0,
            kept: 0,
            after: 0,
            cast: Vec::new(),
        }
    }
    fn t(&self) -> f32 {
        self.frame as f32 / FPS
    }
}

fn shoot(
    mut commands: Commands,
    mut reel: ResMut<Reel>,
    state: Res<State<AppState>>,
    mut roots: Query<&mut Visibility, (With<Node>, Without<ChildOf>)>,
    mut exit: MessageWriter<AppExit>,
) {
    if !reel.hud {
        for mut v in &mut roots {
            v.set_if_neq(Visibility::Hidden);
        }
    }
    if !matches!(state.get(), AppState::InRun | AppState::Results) {
        return;
    }
    if reel.leader > 0 {
        reel.leader -= 1;
        return;
    }
    let t = reel.t();
    if t >= reel.from + reel.secs {
        // let the last pictures reach the disk
        reel.after += 1;
        if reel.after > 20 {
            println!("FILM {} frames of '{}' at {}-*.png", reel.kept, reel.scene, reel.out);
            exit.write(AppExit::Success);
        }
        return;
    }
    if t >= reel.from && (reel.frame - (reel.from * FPS) as u32) % reel.every == 0 {
        let file = format!("{}-{:04}.png", reel.out, reel.kept);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(file));
        reel.kept += 1;
    }
    reel.frame += 1;
}

/// Did the clock pass `at` this frame?
fn cue(reel: &Reel, at: f32) -> bool {
    let t = reel.t();
    reel.leader == 0 && t >= at && t - 1.0 / FPS < at
}

#[allow(clippy::too_many_arguments)]
fn stage(
    mut commands: Commands,
    mut reel: ResMut<Reel>,
    assets: Res<EnemyAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    planet: Res<CurrentPlanet>,
    run: Res<RunState>,
    phase: Res<RunPhase>,
    mut rig: ResMut<CamRig>,
    q_player: Query<(Entity, &Player), With<LocalPlayer>>,
    q_enemy: Query<(&Enemy, &Transform)>,
    (mut hits, mut hurts, mut gone): (MessageWriter<HitMsg>, MessageWriter<PlayerHitMsg>, MessageWriter<Gone>),
    mut party: Query<&mut crate::run::PlayerState, With<Player>>,
) {
    let Ok((me, p)) = q_player.single() else { return };
    if *phase != RunPhase::Playing {
        return;
    }
    let sc = crate::run::scaling::Scaling::for_run(&run, crate::run::scaling::living_party(party.iter()));
    // a level-up would stop the world in the middle of the take
    if reel.scene != "play" {
        for mut ps in &mut party {
            ps.xp = 0.0;
        }
    }
    let mut rng = rand::thread_rng();
    let up = p.dir;
    let fwd = (rig.forward - up * rig.forward.dot(up)).normalize_or(sphere::tangent_frame(up).0);
    let round = |deg: f32| Quat::from_axis_angle(up, deg.to_radians()) * fwd;
    let strike = |e: Entity, crit: bool, w: WeaponKind, hits: &mut MessageWriter<HitMsg>| {
        let Ok((en, _)) = q_enemy.get(e) else { return };
        let way = (en.dir - up * en.dir.dot(up)).normalize_or_zero();
        hits.write(HitMsg { source: Some(me), target: e, amount: 1.0e7, crit, knock: way * 9.0, by: HitBy::Weapon(w) });
    };
    match reel.scene.as_str() {
        "arms" => {
            if cue(&reel, 0.1) {
                let args: Vec<String> = std::env::args().collect();
                let list = args.iter().position(|a| a == "--arms").and_then(|i| args.get(i + 1)).cloned().unwrap_or_else(|| "wrench".into());
                for mut ps in &mut party {
                    ps.weapons = list.split(',').filter_map(WeaponKind::named).map(|kind| crate::run::WeaponInstance { kind, level: 5, cd: 0.5 }).collect();
                }
                for (i, (deg, far)) in [(8.0, 2.6), (-38.0, 2.9), (55.0, 3.1), (-4.0, 6.0), (-20.0, 7.5), (16.0, 8.0), (30.0, 6.6), (-9.0, 11.0), (6.0, 13.0), (120.0, 3.0), (-110.0, 3.2), (178.0, 3.4)].into_iter().enumerate() {
                    let dir = sphere::offset_dir(up, round(deg), far, planet.radius);
                    let kind = [EnemyKind::Shambler, EnemyKind::Bruiser, EnemyKind::Shambler, EnemyKind::Spitter][i % 4];
                    reel.cast.push(crate::enemies::spawn_enemy_at(&mut commands, &assets, &planet, kind, dir, false, &sc, &mut rng));
                }
            }
            for e in &reel.cast {
                if let Ok(mut en) = commands.get_entity(*e) {
                    en.entry::<Enemy>().and_modify(|mut en| en.hp = 1.0e7);
                }
            }
        }
        "kill" => {
            if cue(&reel, 0.1) {
                use EnemyKind::*;
                for (kind, deg, far, elite) in [
                    (Shambler, 12.0, 4.6, false),
                    (Sprinter, -28.0, 5.2, false),
                    (Bruiser, 4.0, 6.5, false),
                    (Shambler, -95.0, 3.4, false),
                    (Spitter, 165.0, 3.2, false),
                    (Bruiser, -10.0, 7.0, true),
                ] {
                    let dir = sphere::offset_dir(up, round(deg), far, planet.radius);
                    let e = crate::enemies::spawn_enemy_at(&mut commands, &assets, &planet, kind, dir, elite, &sc, &mut rng);
                    reel.cast.push(e);
                }
            }
            use WeaponKind::*;
            for (i, w) in [Wrench, LaserPistol, Wrench, Tesla, Kunai, Wrench].into_iter().enumerate() {
                if cue(&reel, 1.0 + 0.5 * i as f32) {
                    strike(reel.cast[i], i == 2, w, &mut hits);
                }
            }
        }
        "bang" => {
            if cue(&reel, 0.1) {
                for i in 0..34 {
                    let (a, r) = (i as f32 * 2.4, 0.55 * (i as f32).sqrt());
                    let c = sphere::offset_dir(up, fwd, 7.5, planet.radius);
                    let (t, b) = sphere::tangent_frame(c);
                    let dir = sphere::offset_dir(c, t * a.cos() + b * a.sin(), r + 0.1, planet.radius);
                    let kind = [EnemyKind::Shambler, EnemyKind::Sprinter, EnemyKind::Shambler, EnemyKind::Bruiser][i % 4];
                    let e = crate::enemies::spawn_enemy_at(&mut commands, &assets, &planet, kind, dir, false, &sc, &mut rng);
                    reel.cast.push(e);
                }
            }
            if cue(&reel, 1.0) {
                for e in reel.cast.clone() {
                    strike(e, false, WeaponKind::RocketPod, &mut hits);
                }
                let c = sphere::offset_dir(up, fwd, 6.8, planet.radius);
                let at = planet.surface_point(c);
                crate::fx::draw(&mut commands, move |b| b.boom(at, c, 4.0, crate::bits::lin(WeaponKind::RocketPod.def().color)));
            }
        }
        "boss" => {
            if cue(&reel, 0.1) {
                let kind = match planet.kind {
                    crate::content::planets::PlanetKind::Moon => BossKind::Craterpillar,
                    _ => BossKind::Anubot,
                };
                let e = crate::enemies::spawn_boss(&mut commands, &mut meshes, &assets, &planet, sphere::offset_dir(up, -fwd, 17.0, planet.radius), kind, &sc);
                reel.cast.push(e);
            }
            // (it lands thirty metres off in any direction, so look at it)
            if let Some(Ok((en, _))) = reel.cast.first().map(|e| q_enemy.get(*e)) {
                rig.forward = (en.dir - up * en.dir.dot(up)).normalize_or(fwd);
            }
            if cue(&reel, 1.5) {
                strike(reel.cast[0], true, WeaponKind::Wrench, &mut hits);
            }
        }
        "ring" => {
            // six hundred of them, a hundred frames of launching
            if reel.leader == 0 && reel.frame < 100 {
                let looks: Vec<_> = [EnemyKind::Shambler, EnemyKind::Sprinter, EnemyKind::Bruiser, EnemyKind::Spitter].to_vec();
                for i in 0..6 {
                    let k = looks[(reel.frame as usize + i) % looks.len()];
                    let dir = sphere::fib_sphere(600).nth((reel.frame as usize * 6 + i) * 7 % 600).unwrap_or(Vec3::Y);
                    let w = [WeaponKind::Wrench, WeaponKind::Tesla, WeaponKind::Kunai, WeaponKind::CryoVent, WeaponKind::RocketPod][reel.frame as usize / 20];
                    gone.write(Gone {
                        mesh: assets.meshes[&k].clone(),
                        mat: assets.mats[&k].clone(),
                        pos: planet.surface_point(dir) + dir,
                        scale: k.def().scale,
                        way: Vec3::ZERO,
                        heft: Heft::Crowd,
                        crit: false,
                        tint: crate::bits::lin(w.def().color),
                        body: Vec3::ONE,
                        wait: 0.0,
                        net: None,
                    });
                }
            }
            // he looks up, and turns
            let t = reel.t() - reel.from;
            if t > 0.0 {
                rig.pitch = 0.55 - 0.42 * (t / 1.2).clamp(0.0, 1.0);
                rig.forward = Quat::from_axis_angle(up, 0.5 / FPS) * fwd;
            }
        }
        "death" => {
            if cue(&reel, 1.0) {
                hurts.write(PlayerHitMsg { victim: me, amount: 1.0e6, from: planet.surface_point(sphere::offset_dir(up, fwd, 2.0, planet.radius)), attacker: None });
            }
        }
        _ => {}
    }
}
