//! The film camera (`--dev --autodrop --film SCENE --photo-out PREFIX`): the REAL game, moved on
//! exactly a thirtieth of a second per frame however slowly this machine draws it, with the
//! frames saved. Motion can be judged (and cut into a clip) even on a software renderer that
//! manages five frames a second.
//!
//! | flag | default | what |
//! |---|---|---|
//! | `--from S` `--secs S` | scene's own | which stretch of the scene to keep |
//! | `--every N` | 1 | keep every Nth frame (the ones between happen, and are not drawn) |
//! | `--hud` | off | leave the HUD on |
//! | `--clock` | off | save nothing, and log what a drawn frame costs, second by second |
//! | `--without` | off | an event's scene, and no event: what `--clock` is to be compared with |
//! | `--who N` | each in turn | which of the three he goes after (`devils`: 0 has the hat, 1 the tins, 2 the flower) |
//! | `--late S` | off | that much is left on the clock, the horde and what he carries are what they would be by then (`play`; give the horde a quarter of a minute to get there) |
//! | `--unhurt` | off | he does not go down (`play`) |
//! | `--with A,B` | nobody | these of the later neighbours are about as well (`neighbours::film`): in an eclipse, say |
//! | `--arms A,B` | Wrench | what he is carrying in `arms` (`WeaponKind::named`) |
//!
//! | scene | what happens |
//! |---|---|
//! | `play` | nothing is staged (add `--botinput --autopick`) |
//! | `arms` | a dozen of the horde that will not die, and whatever `--arms` says to hit them with |
//! | `kill` | six of the horde stand round Milo and are hit one after another |
//! | `bang` | a crowd ahead of him is blown up in one go |
//! | `boss` | the stage boss takes its last hit |
//! | `fight` | whoever `--boss NAME --phase N` asks for, and nobody else, at whom he has nothing to throw (`--armed`: he has); it does not get any weaker, until `--change S` seconds are up (add `--botinput` for a pair of good feet, `--crowd` for the horde) |
//! | `danger` | every warning there is, painted on the ground round him |
//! | `elites` | one elite of each kind, standing still to be looked at |
//! | `loot` | everything there is to pick up, thrown down in front of him, and then picked up |
//! | `run` | he runs, jumps twice, lands, goes onto the shell, and comes back past his own tracks |
//! | `ring` | six hundred kills later, he looks up |
//! | `doll` `node` `wisps` `vacuum` `gnome` `librarian` `pinata` | a new neighbour does its thing to him (`neighbours::film`) |
//! | `bell` `ajar` `through` `friend` | he rings; what falls out once the way is open; he goes, or somebody else does (`door::film`) |
//! | `skate` `cut` `hugs` `clean` | on Brrrr-9 (`--planet brrrr9`): half a minute of skating; a ring, down and up again; a row of penguins and a sharp stop; the ice when the machine has gone |
//! | `curtain` | the lights go up on him, and on the next world after that |
//! | `death` | he takes one too many (a ring's worth of kills behind him) |
//! | `won` | the same, but he won |
//! | `eclipse` `stars` `storm` `devils` `bloom` `whiteout` | a planetary event from start to end (`film/sky.rs`) |

use crate::content::enemies::EnemyKind;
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

mod sky;

pub const FPS: f32 = 30.0;
/// Frames drawn before the clapper, once the curtain is up: the drop settles.
const LEADER: u32 = 30;

pub struct FilmPlugin;

impl Plugin for FilmPlugin {
    fn build(&self, app: &mut App) {
        if !crate::dev_flag("--film") {
            return;
        }
        app.add_plugins((crate::neighbours::film::plugin, crate::door::film::plugin, crate::worlds::brrrr9::film::plugin));
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / FPS as f64)))
            .insert_resource(Reel::from_args())
            // (the frame is counted when everybody has seen it: a cue lasts one frame)
            .add_systems(Update, (sky::clock, shoot, blink).chain().after(stage).after(stunt).after(sky::stage).after(sky::stunt))
            .add_systems(Update, sky::stage.run_if(in_state(AppState::InRun)).before(crate::combat::apply_hits))
            .add_systems(Update, sky::stunt.run_if(in_state(AppState::InRun)).after(crate::player::gather_local_input).before(crate::player::player_input))
            .add_systems(Update, clear_the_set.before(crate::enemies::receive))
            .add_systems(Update, (late.run_if(|| number("--late").is_some()), unhurt.run_if(|| crate::dev_flag("--unhurt"))).run_if(in_state(AppState::InRun)).run_if(|r: Res<Reel>| r.scene == "play").before(crate::enemies::director_spawn))
            .add_systems(Update, stage.run_if(in_state(AppState::InRun)).before(crate::combat::apply_hits))
            .add_systems(Update, stunt.run_if(in_state(AppState::InRun)).after(crate::player::gather_local_input).before(crate::player::player_input))
            .add_systems(Update, fight.run_if(in_state(AppState::InRun)).run_if(|r: Res<Reel>| r.scene == "fight").before(crate::enemies::director_spawn));
    }
}

#[derive(Resource)]
pub struct Reel {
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
    /// Nobody will see this frame.
    unseen: bool,
    /// The frames are timed, not kept.
    clock: bool,
    cast: Vec<Entity>,
}

/// What a scene that is kept somewhere else needs of it (`neighbours::film`).
impl Reel {
    pub fn scene(&self) -> &str {
        &self.scene
    }
    pub fn rolling(&self) -> bool {
        self.leader == 0
    }
    /// The second of the scene from which on it is kept.
    pub fn from(&self) -> f32 {
        self.from
    }
    pub fn cast(&mut self) -> &mut Vec<Entity> {
        &mut self.cast
    }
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
            "fight" => (0.0, 14.0),
            "danger" => (0.2, 3.0),
            "elites" => (1.0, 2.0),
            "loot" => (0.2, 4.0),
            "run" => (0.2, 7.0),
            "ring" => (9.0, 3.0),
            who if crate::neighbours::film::length(who).is_some() => crate::neighbours::film::length(who).unwrap_or_default(),
            at_the_door if crate::door::film::length(at_the_door).is_some() => crate::door::film::length(at_the_door).unwrap_or_default(),
            on_the_ice if crate::worlds::brrrr9::film::length(on_the_ice).is_some() => crate::worlds::brrrr9::film::length(on_the_ice).unwrap_or_default(),
            "curtain" => (0.0, 6.0),
            "death" => (4.8, 8.0),
            "won" => (4.8, 5.0),
            other => sky::scene(other).map_or((0.0, 10.0), |(_, from, secs)| (from, secs)),
        };
        let leader = if scene == "curtain" { 1 } else { LEADER };
        Self {
            out: arg("--photo-out").unwrap_or_else(|| "film".into()),
            from: num("--from").unwrap_or(from),
            secs: num("--secs").unwrap_or(secs),
            every: num("--every").map_or(1, |n| n.max(1.0) as u32),
            hud: args.iter().any(|a| a == "--hud"),
            scene,
            leader,
            frame: 0,
            kept: 0,
            after: 0,
            unseen: false,
            clock: args.iter().any(|a| a == "--clock"),
            cast: Vec::new(),
        }
    }
    pub fn t(&self) -> f32 {
        self.frame as f32 / FPS
    }
}

/// The root of something on the glass that belongs to the scene and not to the interface: a film shows it.
#[derive(Component)]
pub struct InThePicture;

pub fn shoot(
    mut commands: Commands,
    mut reel: ResMut<Reel>,
    state: Res<State<AppState>>,
    phase: Option<Res<RunPhase>>,
    curtain: Res<crate::curtain::Curtain>,
    mut roots: Query<&mut Visibility, (With<Node>, Without<ChildOf>, Without<crate::picture::Frame>, Without<InThePicture>)>,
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
        // (nothing is staged behind a curtain or while a panel is open, so nothing is counted
        // either)
        let up = if reel.scene == "curtain" { !curtain.is_dark() } else { curtain.is_gone() };
        if up && phase.is_none_or(|p| *p == RunPhase::Playing) {
            reel.leader -= 1;
        }
        return;
    }
    let t = reel.t();
    reel.unseen = true;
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
        if !reel.clock {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(file));
        }
        reel.kept += 1;
        reel.unseen = false;
    }
    reel.frame += 1;
}

/// A frame that is not kept is not drawn: every lens is shut for it. (Drawing is nearly all of the
/// time that a film takes on a machine without a graphics card.)
fn blink(reel: Res<Reel>, mut cams: Query<(Entity, &mut Camera)>, mut shut: Local<Vec<Entity>>) {
    if reel.unseen {
        for (e, mut cam) in &mut cams {
            if cam.is_active {
                cam.is_active = false;
                shut.push(e);
            }
        }
    } else {
        for e in shut.drain(..) {
            if let Ok((_, mut cam)) = cams.get_mut(e) {
                cam.is_active = true;
            }
        }
    }
}

/// What comes after `--flag`, if it is a number.
fn number(flag: &str) -> Option<f32> {
    std::env::args().skip_while(|a| a != flag).nth(1).and_then(|v| v.parse().ok())
}

/// Straight into the thick of it.
fn late(
    mut run: ResMut<RunState>,
    save: Res<crate::save::MetaSave>,
    mut director: ResMut<crate::enemies::Director>,
    mut men: Query<&mut crate::run::PlayerState>,
    mut done: Local<bool>,
) {
    if *done || men.is_empty() {
        return;
    }
    let Some(left) = number("--late") else { return };
    *done = true;
    let whole = crate::events::stage_length(run.stage);
    run.timer = left.min(whole);
    run.elapsed = whole - run.timer;
    run.total_elapsed = run.total_elapsed.max(run.elapsed);
    // (whoever should have been by has been)
    run.minibosses_spawned = crate::content::journey::marks(run.stage).0.map(|m| run.timer <= m);
    director.received = true;
    let level = crate::bosses::probe::level_by(run.elapsed);
    for mut ps in &mut men {
        crate::bosses::probe::gather(&mut ps, level, &save, run.greed_stacks, &mut rand::thread_rng());
    }
}

/// The show goes on.
fn unhurt(mut men: Query<&mut crate::run::PlayerState>) {
    for mut ps in men.iter_mut().filter(|ps| !ps.dead) {
        ps.hp = ps.hp.max(ps.stats.max_hp * 0.55);
    }
}

/// A scene that brings its own cast wants no reception (`enemies::receive`).
fn clear_the_set(reel: Res<Reel>, mut director: ResMut<crate::enemies::Director>) {
    if !matches!(reel.scene.as_str(), "play" | "curtain" | "death" | "won") {
        director.received = true;
    }
}

/// A fight, to be looked at: the two of them and nobody else, and both of them last.
#[allow(clippy::type_complexity)]
fn fight(
    mut reel: ResMut<Reel>,
    planet: Option<Res<CurrentPlanet>>,
    mut rig: ResMut<CamRig>,
    mut director: ResMut<crate::enemies::Director>,
    mut commands: Commands,
    mut bosses: Query<(&crate::bosses::Boss, &crate::bosses::Fight, &mut Enemy)>,
    crowd: Query<(Entity, &Enemy), (Without<crate::bosses::Boss>, Without<crate::bosses::Part>, Without<crate::interact::Pot>, Without<crate::bosses::Clings>)>,
    mut men: Query<(&Player, &mut crate::run::PlayerState, Has<LocalPlayer>)>,
) {
    let Some(planet) = planet else { return };
    // (the clapper falls when somebody is announced: an entrance is a part of the scene)
    if reel.leader > 0 {
        reel.leader = if bosses.is_empty() { LEADER } else { 0 };
    }
    let args: Vec<String> = std::env::args().collect();
    let flag = |f: &str| args.iter().any(|a| a == f);
    let change = args.iter().position(|a| a == "--change").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<f32>().ok());
    if !flag("--crowd") {
        (director.exhale, director.spawn_bank, director.received) = (5.0, 0.0, true);
        for (id, _) in crowd.iter().filter(|(_, e)| e.kind != EnemyKind::Ghost || !flag("--armed")) {
            commands.entity(id).try_despawn();
        }
    }
    for (p, mut ps, me) in &mut men {
        (ps.hp, ps.xp) = (ps.stats.max_hp, -1.0e5);
        if !flag("--armed") {
            ps.weapons.clear();
        }
        // (the camera is on whoever it is about, as his would be)
        if let Some(to) = bosses.iter().next().filter(|_| me).and_then(|(_, _, e)| crate::bosses::toward(p.dir, e.dir)) {
            let up = p.dir;
            let now = (rig.forward - up * rig.forward.dot(up)).normalize_or(to);
            rig.forward = crate::bosses::turned(now, to, up, 2.6 / FPS);
        }
    }
    let _ = planet;
    for (b, f, mut e) in &mut bosses {
        let table = crate::bosses::phases(b.kind);
        let line = |i: usize| table[i].until * e.max_hp;
        let phase = f.phase as usize;
        if change.is_some_and(|at| cue(&reel, at)) && phase + 1 < table.len() {
            e.hp = line(phase);
        } else if !flag("--armed") && change.is_none_or(|at| reel.t() < at) {
            e.hp = if phase == 0 { e.max_hp } else { line(phase - 1) - 1.0 };
        }
    }
}

/// Did the clock pass `at` this frame?
pub fn cue(reel: &Reel, at: f32) -> bool {
    let t = reel.t();
    reel.leader == 0 && t >= at && t - 1.0 / FPS < at
}

#[allow(clippy::too_many_arguments)]
fn stage(
    mut commands: Commands,
    mut reel: ResMut<Reel>,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    run: Res<RunState>,
    phase: Res<RunPhase>,
    mut rig: ResMut<CamRig>,
    q_player: Query<(Entity, &Player), With<LocalPlayer>>,
    q_enemy: Query<(&Enemy, &Transform)>,
    (mut hits, mut hurts, mut gone): (MessageWriter<HitMsg>, MessageWriter<PlayerHitMsg>, MessageWriter<Gone>),
    mut party: Query<&mut crate::run::PlayerState, With<Player>>,
    loot: Res<crate::pickups::PickupAssets>,
    mut win: ResMut<crate::director::PendingStage>,
    orbit: Res<crate::orbit::Orbit>,
) {
    let Ok((me, p)) = q_player.single() else { return };
    if *phase != RunPhase::Playing {
        return;
    }
    let sc = crate::run::scaling::Scaling::for_run(&run, crate::run::scaling::living_party(party.iter()));
    // a level-up would stop the world in the middle of the take
    if reel.scene != "play" {
        for mut ps in &mut party {
            ps.xp = -1.0e5;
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
                // what reaches gets a crowd to stand in; what flies gets room to be seen flying
                use crate::content::weapons::Behavior::*;
                let near = party.iter().flat_map(|ps| &ps.weapons).any(|w| matches!(w.kind.def().behavior, MeleeArc { .. } | Aura { .. } | Hug { .. } | Tether { .. } | Orbit { .. } | Cone { .. } | Repulsor { .. } | Chain { .. }));
                let ring = [(8.0, 2.6), (-38.0, 2.9), (55.0, 3.1), (-4.0, 6.0), (-20.0, 7.5), (16.0, 8.0), (30.0, 6.6), (-9.0, 11.0), (6.0, 13.0), (120.0, 3.0), (-110.0, 3.2), (150.0, 3.4)];
                let range = [(4.0, 9.0), (-16.0, 10.0), (22.0, 10.5), (-6.0, 12.0), (12.0, 13.0), (-24.0, 13.0), (31.0, 14.0), (0.0, 15.0), (-12.0, 16.0), (18.0, 16.0), (-34.0, 11.5), (40.0, 12.0)];
                for (i, (deg, far)) in if near { ring } else { range }.into_iter().enumerate() {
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
        "curtain" => {
            if cue(&reel, 2.4) {
                win.0 = Some(run.stage + 1);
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
                let kind = crate::content::enemies::stage_boss(planet.kind);
                let e = crate::bosses::spawn_boss(&mut commands, &assets, &planet, None, sphere::offset_dir(up, -fwd, 17.0, planet.radius), None, kind, &sc);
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
        "danger" => {
            let spot = |deg: f32, far: f32| sphere::offset_dir(up, round(deg), far, planet.radius);
            if cue(&reel, 0.1) {
                use crate::enemies::{spawn_crack_decal, telegraph_bundle, Beamer, Telegraph};
                for (deg, far, radius, secs, ring) in [(-33.0, 11.0, 3.2, 2.4, false), (20.0, 14.0, 7.0, 2.6, true), (-62.0, 7.5, 3.0, 1.5, false), (62.0, 7.0, 3.2, 2.0, false)] {
                    commands.spawn(telegraph_bundle(&planet, Telegraph { timer: secs, max: secs, radius, damage: 0.0, dir: spot(deg, far), ring }));
                }
                spawn_crack_decal(&mut commands, spot(-4.0, 6.5), 2.2);
                crate::affixes::spawn_well(&mut commands, spot(-18.0, 26.0), 2.6, 0.0, None);
                for (deg, cd) in [(-14.0, 0.05), (6.0, 0.9)] {
                    let e = crate::enemies::spawn_enemy_at(&mut commands, &assets, &planet, EnemyKind::Beamer, spot(deg, 17.0), false, &sc, &mut rng);
                    commands.entity(e).insert(Beamer { cd, charging: 0.0, aim: Vec3::ZERO, target: None });
                }
            }
        }
        "elites" => {
            if cue(&reel, 0.1) {
                use crate::content::enemies::{Affix, AffixSet};
                use EnemyKind::*;
                for (i, affix) in Affix::ALL.into_iter().enumerate() {
                    let (deg, far) = if i < 4 { (-27.0 + 18.0 * i as f32, 7.0) } else { (-21.0 + 14.0 * (i - 4) as f32, 11.5) };
                    let kind = [Shambler, Bruiser, Shambler, Spitter][i % 4];
                    let set = if i == 5 { AffixSet::EMPTY.with(affix).with(Affix::Warden).with(Affix::Overclocked) } else { AffixSet::EMPTY.with(affix) };
                    let e = crate::enemies::spawn_enemy_affixed(&mut commands, &assets, &planet, kind, sphere::offset_dir(up, round(deg), far, planet.radius), true, 1.0e4, 0.0, set, &mut rng);
                    reel.cast.push(e);
                }
            }
            for e in &reel.cast {
                if let Ok(mut en) = commands.get_entity(*e) {
                    en.entry::<Enemy>().and_modify(|mut en| en.speed = 0.0);
                }
            }
        }
        "loot" => {
            use crate::pickups::{toss_pickup, PickupKind::*};
            use crate::run::PowerupKind::*;
            let all = [Xp(2.0), Gold(5), Powerup(Magnet), Silver(1), Food, Powerup(Damage2x), Xp(30.0), Gold(5), Powerup(Speed), Xp(2.0)];
            // out of reach: he is here to look at them
            for mut ps in &mut party {
                ps.stats.pickup_range = if reel.t() < 3.0 { 0.05 } else { 9.0 };
            }
            for (i, kind) in all.into_iter().enumerate() {
                if cue(&reel, 0.4 + 0.06 * i as f32) {
                    let (deg, far) = (-34.0 + 7.6 * i as f32, 3.5 + 1.9 * (i % 2) as f32);
                    toss_pickup(&mut commands, &loot, &planet, sphere::offset_dir(up, round(deg), far, planet.radius), kind, 0.25);
                }
            }
        }
        "ring" | "death" | "won" => {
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
                        tag: crate::horde::dead_tag(reel.frame * 6 + i as u32),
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
            if cue(&reel, 1.0) && reel.scene == "death" {
                for i in 0..24 {
                    let kind = [EnemyKind::Shambler, EnemyKind::Bruiser, EnemyKind::Shambler, EnemyKind::Spitter][i % 4];
                    let dir = sphere::offset_dir(up, round(i as f32 * 47.0), 9.0 + (i % 7) as f32 * 2.0, planet.radius);
                    crate::enemies::spawn_enemy_at(&mut commands, &assets, &planet, kind, dir, false, &sc, &mut rng);
                }
            }
            if reel.scene == "death" && reel.leader == 0 && reel.t() >= 5.0 {
                for mut ps in &mut party {
                    (ps.hp, ps.iframes, ps.shield) = (1.0, 0.0, 0.0);
                }
                hurts.write(PlayerHitMsg { victim: me, amount: 1.0e6, from: planet.surface_point(sphere::offset_dir(up, fwd, 2.0, planet.radius)), attacker: None, who: None });
            }
            if cue(&reel, 5.0) && reel.scene == "won" {
                win.0 = Some(usize::MAX);
            }
            // he turns to where it stands in the sky, looks up, and along it
            if cue(&reel, 0.0) && reel.scene == "ring" {
                let over = orbit.axis() * -orbit.axis().dot(up).signum();
                rig.forward = (over - up * over.dot(up)).normalize_or(fwd);
            }
            let t = reel.t() - reel.from;
            if t > 0.0 && reel.scene == "ring" {
                rig.pitch = 0.55 - 0.42 * (t / 1.2).clamp(0.0, 1.0);
                rig.forward = Quat::from_axis_angle(up, 0.5 / FPS) * fwd;
            }
        }
        _ => {}
    }
}

/// The `run` scene's stunt double: he presses the keys, the game does the rest.
fn stunt(reel: Res<Reel>, rig: Res<CamRig>, mut q: Query<(&Player, &mut crate::player::InputIntent), With<LocalPlayer>>) {
    if reel.scene != "run" || reel.leader > 0 {
        return;
    }
    let Ok((p, mut i)) = q.single_mut() else { return };
    let t = reel.t();
    let ahead = (rig.forward - p.dir * rig.forward.dot(p.dir)).normalize_or_zero();
    let turn = |deg: f32| Quat::from_axis_angle(p.dir, deg.to_radians()) * ahead;
    // away, a long bend, and back toward the lens
    i.wish = if t < 0.3 { Vec3::ZERO } else if t < 3.6 { turn(-14.0) } else if t < 4.4 { turn(90.0) } else { turn(172.0) };
    i.jump = cue(&reel, 1.5) || cue(&reel, 1.95);
    i.jump_held = (1.5..2.3).contains(&t);
    i.slide = cue(&reel, 3.1) || cue(&reel, 5.4);
    i.slide_held = (3.1..3.7).contains(&t) || (5.4..6.0).contains(&t);
}
