//! A crowd on demand (`--dev --crowd N`), to look at and to time:
//!
//! | flag | what it does |
//! |---|---|
//! | `--crowd N` | on a fixed world (`--crowd-seed S`, default 7), walk N of the horde in on the astronaut from ahead: unkillable, and their bites cost nothing |
//! | `--crowd-kinds a,b` | which kinds (`all`, or names as the game prints them); default a mid-run mix |
//! | `--crowd-caps` | no more of any kind than may be about at once in a run (a Shambler takes the place of the rest) |
//! | `--crowd-elites K` | the first K of them are elites, going round every affix (`--crowd-affix A`: all of them that one, `plain` for none) |
//! | `--crowd-boss B` | a boss walks in with them (`rover`, `craterpillar`, `anubot`, `craterpillarjr`), and the camera keeps looking at it |
//! | `--crowd-behind` | they come from under the lens instead, between it and him: who hides him, and does the porthole open? |
//! | `--crowd-watch` | the camera keeps looking where they came from (it is left alone otherwise, so that two timings are of the same view) |
//! | `--crowd-pitch RAD` | how steeply the camera looks down (0.12 to 1.25, as the mouse allows; a run starts at 0.55): a boss is looked in the face from about 0.2 |
//! | `--crowd-static` | The Static has risen already (its ghosts fade after dark) |
//! | `--bench FRAMES` | step the game exactly 1/60 s a frame, let the crowd stand until its pipelines are built, then time FRAMES frames, log them with the draw counts, take a picture (`--photo-out PREFIX`) and quit |
//! | `--bench-step MS` `--bench-every N` | another step, and a picture of every Nth frame (`PREFIX-0001.png`): to watch, not to time |
//!
//! The step is fixed, so two builds of the game time the same bodies in the same places. The
//! CPU time is the honest number on a busy machine (a software renderer's fragments are CPU).
//!
//! Dev-only and host/solo-only; not in headless.

use crate::content::enemies::{Affix, AffixSet, BossKind, EnemyKind};
use crate::enemies::{self, EnemyAssets};
use crate::planet::CurrentPlanet;
use crate::player::{CamRig, LocalPlayer, Player};
use crate::sphere;
use bevy::core_pipeline::core_3d::{Opaque3d, Transparent3d};
use bevy::core_pipeline::prepass::Opaque3dPrepass;
use bevy::pbr::Shadow;
use bevy::prelude::*;
use bevy::render::render_phase::{BinnedPhaseItem, ViewBinnedRenderPhases, ViewSortedRenderPhases};
use bevy::render::render_resource::PipelineCache;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::time::TimeUpdateStrategy;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// Game seconds before the crowd walks in: `--warp` moves the astronaut a second in.
const WARP_SECS: f32 = 1.4;
/// Frames in a row with no pipeline left to compile before the clock starts.
const SETTLED: u32 = 8;

/// Frames since the render world last had a pipeline to build.
static QUIET: AtomicU32 = AtomicU32::new(0);

/// How much game time a frame is.
fn step() -> Duration {
    Duration::from_micros(arg("--bench-step").and_then(|s| s.parse::<f32>().ok()).map_or(16_667, |ms| (ms * 1000.0) as u64))
}

fn arg(flag: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned()
}

pub struct CrowdPlugin;

impl Plugin for CrowdPlugin {
    fn build(&self, app: &mut App) {
        if !crate::dev_flag("--crowd") {
            return;
        }
        app.init_resource::<Bench>()
            .add_systems(OnExit(crate::AppState::Boot), fix_the_world)
            .add_systems(
                Update,
                (walk_in, watch_them).chain().run_if(crate::net::is_simulating).run_if(in_state(crate::AppState::InRun).and(crate::world_live)),
            );
        if !crate::dev_flag("--bench") {
            return;
        }
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(83)))
            .add_systems(Last, time_frames.run_if(in_state(crate::AppState::InRun)));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, count_draws.in_set(RenderSystems::PrepareBindGroups));
        }
    }
}

/// The same planet every time: a run's seed is otherwise the clock.
fn fix_the_world(mut run: ResMut<crate::run::RunState>) {
    run.run_seed = arg("--crowd-seed").and_then(|s| s.parse().ok()).unwrap_or(7);
}

#[derive(Resource, Default)]
struct Bench {
    waited: f32,
    staged: bool,
    frames: Vec<f32>,
    last: Option<Instant>,
    held: u32,
    cpu0: f64,
    done: u32,
    boss: Option<Entity>,
    /// Where on the planet the camera is to look, when nobody in particular is the subject.
    stage: Option<Vec3>,
    pitch: Option<f32>,
}

/// What a crowd is made of six minutes in, give or take: mostly shamblers.
const MIX: [(EnemyKind, u32); 9] = [
    (EnemyKind::Shambler, 44),
    (EnemyKind::Sprinter, 22),
    (EnemyKind::Bruiser, 7),
    (EnemyKind::Spitter, 8),
    (EnemyKind::Ufo, 5),
    (EnemyKind::Burrower, 4),
    (EnemyKind::Beamer, 4),
    (EnemyKind::Lobber, 3),
    (EnemyKind::Rollo, 3),
];

fn kinds() -> Vec<EnemyKind> {
    let Some(list) = arg("--crowd-kinds") else {
        return MIX.iter().flat_map(|(k, n)| std::iter::repeat_n(*k, *n as usize)).collect();
    };
    let key = |s: &str| s.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>();
    let named: Vec<EnemyKind> = EnemyKind::ALL
        .into_iter()
        .filter(|k| list == "all" || list.split(',').any(|w| !w.is_empty() && (key(k.def().name).contains(&key(w)) || key(&format!("{k:?}")) == key(w))))
        .collect();
    if named.is_empty() { EnemyKind::ALL.to_vec() } else { named }
}

fn boss() -> Option<BossKind> {
    let name = arg("--crowd-boss")?.to_lowercase();
    super::Body::BOSSES.into_iter().rev().find(|b| format!("{b:?}").to_lowercase().starts_with(&name))
}

fn walk_in(
    mut commands: Commands,
    mut run: ResMut<crate::run::RunState>,
    party: Query<&crate::run::PlayerState, With<Player>>,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    time: Res<Time>,
    mut bench: ResMut<Bench>,
    me: Query<&Player, With<LocalPlayer>>,
    rig: Res<CamRig>,
) {
    bench.waited += time.delta_secs();
    if bench.staged || bench.waited < WARP_SECS {
        return;
    }
    let Ok(p) = me.single() else { return };
    bench.staged = true;
    let n: usize = arg("--crowd").and_then(|s| s.parse().ok()).unwrap_or(300);
    let elites: usize = arg("--crowd-elites").and_then(|s| s.parse().ok()).unwrap_or(0);
    let one: Option<AffixSet> = arg("--crowd-affix").map(|w| {
        let named = Affix::ALL.into_iter().find(|a| format!("{a:?}").to_lowercase().starts_with(&w.to_lowercase()));
        named.map_or(AffixSet::EMPTY, |a| AffixSet::EMPTY.with(a))
    });
    let kinds = kinds();
    let mixed = arg("--crowd-kinds").is_none();
    let capped = std::env::args().any(|a| a == "--crowd-caps");
    let mut left: Vec<u32> = kinds.iter().map(|k| crate::neighbours::at_most(*k).filter(|_| capped).unwrap_or(u32::MAX)).collect();
    let mut rng = StdRng::seed_from_u64(99);
    // (what the lens looks at: he himself looks at us when a run begins)
    let ahead = (rig.forward - p.dir * rig.forward.dot(p.dir)).try_normalize().unwrap_or(p.facing);
    let side = ahead.cross(p.dir).normalize_or_zero();
    // (or all of them at his back, which is where the lens is)
    let behind = std::env::args().any(|a| a == "--crowd-behind");
    let (way, near, far, wide) = if behind { (-ahead, 1.0f32, 6.0f32, 0.22) } else { (ahead, 6.0, 30.0, 1.05) };
    for i in 0..n {
        // even over the ground ahead, from arm's reach to past the horizon
        let u: f32 = rng.gen_range(0.0..1.0);
        let arc = (near.powi(2) + u * (far.powi(2) - near.powi(2))).sqrt();
        let a: f32 = rng.gen_range(-wide..wide);
        let dir = sphere::offset_dir(p.dir, way * a.cos() + side * a.sin(), arc, planet.radius);
        let one_of = if mixed { rng.gen_range(0..kinds.len()) } else { i % kinds.len() };
        let kind = if left[one_of] == 0 { EnemyKind::Shambler } else { kinds[one_of] };
        left[one_of] = left[one_of].saturating_sub(1);
        let elite = i < elites;
        let affixes = match (one, i % (Affix::ALL.len() + 1)) {
            _ if !elite => AffixSet::EMPTY,
            (Some(set), _) => set,
            (None, 0) => AffixSet::EMPTY,
            (None, k) => AffixSet::EMPTY.with(Affix::ALL[k - 1]),
        };
        enemies::spawn_enemy_affixed(&mut commands, &assets, &planet, kind, dir, elite, 1.0e6, 0.0, affixes, &mut rng);
    }
    if std::env::args().any(|a| a == "--crowd-static") {
        run.static_active = true;
    }
    if std::env::args().any(|a| a == "--crowd-watch") {
        bench.stage = Some(sphere::offset_dir(p.dir, ahead, 15.0, planet.radius));
    }
    bench.pitch = arg("--crowd-pitch").and_then(|s| s.parse::<f32>().ok()).map(|r| r.clamp(0.12, 1.25));
    if let Some(kind) = boss() {
        let sc = crate::run::scaling::Scaling::for_run(&run, crate::run::scaling::living_party(party.iter()));
        let e = crate::bosses::spawn_boss(&mut commands, &assets, &planet, None, p.dir, None, kind, &sc);
        // (a boss lands a long walk away)
        let dir = sphere::offset_dir(p.dir, ahead, 15.0, planet.radius);
        commands.entity(e).entry::<enemies::Enemy>().and_modify(move |mut e| (e.dir, e.hp, e.max_hp) = (dir, 1.0e7, 1.0e7));
        bench.boss = Some(e);
    }
    info!("DEV --crowd: {n} walked in");
}

/// There is only one thing to look at when a boss is on the screen.
fn watch_them(bench: Res<Bench>, bosses: Query<&enemies::Enemy>, me: Query<&Player, With<LocalPlayer>>, mut rig: ResMut<CamRig>) {
    let boss = bench.boss.and_then(|b| bosses.get(b).ok()).map(|e| e.dir);
    if let Some(pitch) = bench.pitch {
        rig.pitch = pitch;
    }
    let (Some(to), Ok(p)) = (boss.or(bench.stage), me.single()) else { return };
    rig.forward = (to - p.dir * to.dot(p.dir)).try_normalize().unwrap_or(rig.forward);
}

/// This process's CPU seconds so far, all threads (Linux; 0 elsewhere).
fn cpu_secs() -> f64 {
    let Ok(s) = std::fs::read_to_string("/proc/self/stat") else { return 0.0 };
    let Some((_, rest)) = s.rsplit_once(')') else { return 0.0 };
    let f: Vec<&str> = rest.split_whitespace().collect();
    let t = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    (t(11) + t(12)) / 100.0
}

fn time_frames(
    mut commands: Commands,
    mut bench: ResMut<Bench>,
    mut step: ResMut<TimeUpdateStrategy>,
    crowd: Query<(&enemies::Enemy, &Mesh3d), Without<crate::interact::Pot>>,
    seen: Query<&ViewVisibility, With<enemies::Enemy>>,
    assets: Res<EnemyAssets>,
    mut exit: MessageWriter<AppExit>,
) {
    if !bench.staged {
        return;
    }
    let now = Instant::now();
    let want: usize = arg("--bench").and_then(|s| s.parse().ok()).unwrap_or(120);
    // the staged crowd stands still until every pipeline it needs is built
    bench.held += 1;
    if bench.frames.is_empty() && bench.last.is_none() && (bench.held < SETTLED || QUIET.load(Ordering::Relaxed) < SETTLED) {
        *step = TimeUpdateStrategy::ManualDuration(Duration::ZERO);
        return;
    }
    *step = TimeUpdateStrategy::ManualDuration(self::step());
    let Some(last) = bench.last.replace(now) else {
        bench.cpu0 = cpu_secs();
        return;
    };
    if bench.frames.len() < want {
        bench.frames.push(now.duration_since(last).as_secs_f32() * 1000.0);
        if let (Some(out), Some(n)) = (arg("--photo-out"), arg("--bench-every").and_then(|s| s.parse::<usize>().ok())) {
            if bench.frames.len() % n.max(1) == 0 {
                let file = format!("{out}-{:04}.png", bench.frames.len() / n.max(1));
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(file));
            }
        }
        return;
    }
    bench.done += 1;
    if bench.done == 1 {
        let cpu = (cpu_secs() - bench.cpu0) * 1000.0 / want as f64;
        let mut f = bench.frames.clone();
        f.sort_by(f32::total_cmp);
        let mean = f.iter().sum::<f32>() / f.len() as f32;
        info!(
            "BENCH {want} frames: wall mean {mean:.1} ms, median {:.1}, best tenth {:.1}; cpu {cpu:.1} ms a frame; {} enemies ({} in their far mesh), {} on screen",
            f[f.len() / 2],
            f[f.len() / 10],
            crowd.iter().count(),
            crowd.iter().filter(|(e, m)| assets.coarse_meshes.get(&e.kind) == Some(&m.0)).count(),
            seen.iter().filter(|v| v.get()).count(),
        );
        if let Some(out) = arg("--photo-out") {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{out}.png")));
        }
    }
    if bench.done > 12 {
        exit.write(AppExit::Success);
    }
}

/// (sets, bins, entities, one-by-one) over a phase's views: a *set* is one multi-draw, a *bin*
/// one mesh with one material, and whatever could not batch is drawn one by one.
fn tally<P: BinnedPhaseItem>(phases: &ViewBinnedRenderPhases<P>) -> [usize; 4] {
    let mut t = [0; 4];
    for phase in phases.values() {
        t[0] += phase.multidrawable_meshes.len() + phase.batchable_meshes.len();
        for bins in phase.multidrawable_meshes.values() {
            t[1] += bins.len();
            t[2] += bins.values().map(|b| b.entities().len()).sum::<usize>();
        }
        t[1] += phase.batchable_meshes.len();
        t[2] += phase.batchable_meshes.values().map(|b| b.entities().len()).sum::<usize>();
        t[3] += phase.unbatchable_meshes.values().map(|b| b.entities.len()).sum::<usize>();
    }
    t
}

/// How many draws the frame really is, read off the render world's own phases.
fn count_draws(
    opaque: Res<ViewBinnedRenderPhases<Opaque3d>>,
    prepass: Option<Res<ViewBinnedRenderPhases<Opaque3dPrepass>>>,
    shadow: Res<ViewBinnedRenderPhases<Shadow>>,
    clear: Res<ViewSortedRenderPhases<Transparent3d>>,
    cache: Res<PipelineCache>,
    mut frame: Local<u32>,
) {
    if cache.waiting_pipelines().next().is_some() {
        QUIET.store(0, Ordering::Relaxed);
    } else {
        QUIET.fetch_add(1, Ordering::Relaxed);
    }
    *frame += 1;
    if *frame % 50 != 0 {
        return;
    }
    let say = |t: [usize; 4]| format!("{} sets / {} bins / {} meshes / {} alone", t[0], t[1], t[2], t[3]);
    info!(
        "DRAWS opaque {}; prepass {}; shadows ({} views) {}; transparent {}",
        say(tally(&opaque)),
        prepass.map(|p| say(tally(&p))).unwrap_or_default(),
        shadow.len(),
        say(tally(&shadow)),
        clear.values().map(|p| p.items.len()).sum::<usize>(),
    );
}
