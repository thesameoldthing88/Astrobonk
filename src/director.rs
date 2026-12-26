//! The run director: stage timer, miniboss/boss marks, THE STATIC, level-up
//! modal flow, stage transitions, and results banking.

use crate::config::*;
use crate::content::enemies::{minibosses, stage_boss};
use crate::content::journey;
use crate::content::tomes::TomeKind;
use crate::bosses::{self, MinibossSlot};
use crate::enemies::{Director, EnemyAssets};
use crate::input::{Act, Acts};
use crate::interact;
use crate::messages::*;
use crate::planet::{self, CurrentPlanet, StageScoped};
use crate::player::{self, Player};
use crate::run::scaling::Scaling;
use crate::run::{self, ChoicePanel, PlayerState, RunPhase, RunResult, RunState};
use crate::save::{MetaSave, Past};
use crate::AppState;
use bevy::prelude::*;

/// Set to ask for another world: a row of the road, or [`journey::DONE`] when there is none after
/// this one and the run is won.
#[derive(Resource, Default)]
pub struct PendingStage(pub Option<usize>);

/// Results screen contents, built when the run ends.
#[derive(Resource, Default)]
pub struct ResultsData {
    pub victory: bool,
    pub kills: u64,
    pub level: u32,
    pub gold: u64,
    pub silver_earned: u64,
    /// The §10 formula term by term, (label, amount) — the results screen shows the math
    /// so "the next unlock always feels close" is something the player can read.
    pub silver_lines: Vec<(String, String)>,
    pub time: f32,
    /// The suit the local astronaut wore this run.
    pub suit: crate::content::characters::SuitKind,
    pub quests_completed: Vec<crate::content::quests::QuestKind>,
    /// Suits this run's quests put in the wardrobe.
    pub new_suits: Vec<crate::content::characters::SuitKind>,
    pub daily: Option<(String, u64, bool)>, // (world name, best score, is-new-best)
    /// The run used §13 assists: what was on when it ended. Shown on results, and the daily
    /// score went to the separate assisted board.
    pub assisted: Option<String>,
    /// §11 co-op callouts: STATIC CASCADE, the named duo combos and the rescues, one line
    /// per pair (`duos::SquadFeat::line`).
    pub squad: Vec<String>,
}

/// HOST/SOLO: keep the run's assist options current with this machine's settings, so a
/// slider moved in the pause menu applies mid-run (§13: every setting is reachable mid-run).
/// Any assist, even for a moment, flags the run. A client never runs this — its run is the
/// host's, adopted from `RunSnapMsg`.
pub fn sync_assist_options(save: Res<MetaSave>, mut run: ResMut<RunState>) {
    if run.assist != save.assist {
        run.assist = save.assist;
    }
    if run.assist.is_assisted() && !run.assisted {
        run.assisted = true;
        info!("run flagged ASSISTED ({})", run.assist.summary());
    }
}

/// The run clock's announcements, one text per beat. (The clock is the host's, and says them to
/// everybody; the way out is announced on each machine by what raises it there,
/// `interact::sync_teleporter`, so whoever drops in late hears of it too. A boss needs no line:
/// his name comes down under the clock, `ui::hud::update_boss_bar`.) Mission Control calls the
/// way out a door, because that is what it is.
pub const TELEPORTER_BANNER: &str = "THE DOOR IS OPEN. GO NOW, OR STAY FOR MORE.";

/// The clock ran out (or, with The Static Radio in the party, was called in early).
pub fn static_banner(radio: bool) -> &'static str {
    if radio {
        "THE RADIO CALLED IT IN. THE STATIC RISES EARLY."
    } else {
        "THE STATIC RISES. RUN, OR STAY FOR THE SILVER."
    }
}

/// Countdown, boss marks, The Static.
#[allow(clippy::too_many_arguments)]
pub fn run_clock(
    mut commands: Commands,
    time: Res<Time>,
    mut run: ResMut<RunState>,
    enemy_assets: Res<EnemyAssets>,
    (planet, props): (Res<CurrentPlanet>, Option<Res<crate::planet::PropColliders>>),
    q_player: Query<(&Player, &PlayerState)>,
    mut telemetry: ResMut<crate::items::ItemTelemetry>,
    mut everybody: MessageWriter<Everybody>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    run.elapsed += dt;
    run.total_elapsed += dt;

    if run.static_active {
        run.static_timer += dt;
        // every overtime second is paid at banking (§10 Static_overtime_seconds)
        run.static_secs_total += dt;
        run.static_secs_peak = run.static_secs_peak.max(run.static_timer);
    } else {
        run.timer -= dt;
    }

    // Spawn anchor: the party CENTROID, so a boss doesn't erupt in one player's lap and
    // half a planet away from the other. Only the spawn calls below need it, so the clock
    // above keeps running even with nobody alive. The squad STANDING: a Beacon or a body
    // The Static claimed doesn't pull a boss (or the teleporter) toward it (L17).
    let dirs: Vec<Vec3> = q_player.iter().filter(|(_, ps)| !ps.dead).map(|(p, _)| p.dir).collect();
    let anchor = dirs
        .iter()
        .copied()
        .sum::<Vec3>()
        .try_normalize()
        .or_else(|| dirs.first().copied());

    let scaling = Scaling::for_run(&run, dirs.len().max(1));
    // ...and it comes from where the squad is looking: seen before it is dangerous
    let looking = anchor.map(|a| bosses::flat(q_player.iter().filter(|(_, ps)| !ps.dead).map(|(p, _)| p.facing).sum(), a));

    // The Static comes STATIC_RADIO_LEAD_SECS early if someone carries The Static Radio (§7)
    let lead = if run.static_radio { STATIC_RADIO_LEAD_SECS } else { 0.0 };
    let (minis, last) = journey::marks(run.stage);
    // The marks belong to the clock, and the clock stops when The Static rises.
    if !run.static_active {
        // miniboss marks
        for (i, mark) in minis.iter().enumerate() {
            let Some(anchor) = anchor else { break };
            if run.timer <= *mark && !run.minibosses_spawned[i] {
                run.minibosses_spawned[i] = true;
                let kind = minibosses(planet.kind)[i];
                let e = bosses::spawn_boss(&mut commands, &enemy_assets, &planet, props.as_deref(), anchor, looking, kind, &scaling);
                // Tag WHICH mark this is: the §3 guaranteed chest follows miniboss #1, whichever
                // of a world's pair (`content::enemies::minibosses`) that is.
                commands.entity(e).insert(MinibossSlot(i as u8));
            }
        }
    }

    // stage boss: when somebody has rung for him (`door`), or else by himself; and never after The
    // Static, however early that is, or there would be no way out of this world any more
    let rung = run.rung.is_some_and(|r| r.answered());
    if (run.timer <= last.max(lead) || rung) && !run.boss_spawned && anchor.is_some() {
        run.boss_spawned = true;
        let kind = stage_boss(planet.kind);
        bosses::spawn_boss(&mut commands, &enemy_assets, &planet, props.as_deref(), anchor.unwrap_or(Vec3::Y), looking, kind, &scaling);
        // (`music::conduct` hears it arrive, on every machine)
    }

    // he is down -> the door opens (`door`, and `interact::sync_teleporter` on every machine).
    // Checked in The Static too: a boss the squad finally drops in overtime still opens the way
    // out — and with The Static Radio (§7) the boss and The Static arrive together, so otherwise
    // the stage could never be left.
    if run.boss_dead && !run.teleporter_open {
        run.teleporter_open = true;
    }

    // the clock ran out, or somebody carries the Radio
    if !run.static_active && run.timer <= lead {
        run.timer = run.timer.max(0.0);
        run.static_active = true;
        if lead > 0.0 {
            telemetry.radio_static_at.get_or_insert(run.timer);
        }
        // (and The Static too)
        everybody.write(Everybody::hears(static_banner(run.static_radio)));
        // the boss (if alive) stays; if it was never beaten the teleporter never opens
    }
}

/// Open the level-up panel when XP crossed a threshold.
pub fn levelup_trigger(
    run: Res<RunState>,
    mut q_ps: Query<&mut PlayerState, With<crate::player::LocalPlayer>>,
    save: Res<MetaSave>,
    mut phase: ResMut<RunPhase>,
    mut panel: ResMut<ChoicePanel>,
    mut sfx: MessageWriter<SfxMsg>,
) {
    let Ok(mut ps) = q_ps.single_mut() else { return };
    // (somebody who is down has other things on his mind: it waits until he is up)
    if *phase != RunPhase::Playing || ps.pending_levelups == 0 || ps.dead {
        return;
    }
    if panel.set_aside() {
        *phase = RunPhase::LevelUp;
        return;
    }
    let mut rng = rand::thread_rng();
    ps.open_level_hand();
    let opts = run::roll_upgrades(&ps, &save, &mut rng);
    *panel = ChoicePanel {
        title: format!("LEVEL {}", ps.hand_level()),
        options: opts,
        banishing: false,
        is_levelup: true,
    };
    // stat recompute so CritPerLevel-style passives track level
    let save_clone = save.clone();
    ps.recompute_stats(&save_clone, run.greed_stacks);
    *phase = RunPhase::LevelUp;
    sfx.write(SfxMsg(Sfx::LevelUp));
}

/// Teleporter fired: advance stage or bank a victory.
#[allow(clippy::too_many_arguments)]
pub fn stage_transition(
    mut commands: Commands,
    mut pending: ResMut<PendingStage>,
    mut run: ResMut<RunState>,
    save: Res<MetaSave>,
    mut table: interact::Table,
    mut director: ResMut<Director>,
    mut game_rng: ResMut<crate::run::GameRng>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut next: ResMut<NextState<AppState>>,
    q_ps: Query<(&PlayerState, &crate::player::PlayerId, Has<crate::player::LocalPlayer>)>,
    scoped: Query<Entity, With<StageScoped>>,
    mut banners: MessageWriter<BannerMsg>,
    mut telemetry: ResMut<crate::coop::CoopTelemetry>,
) {
    let Some(target) = pending.0 else { return };
    pending.0 = None;

    if target == journey::DONE {
        // VICTORY
        run.result = Some(RunResult::Victory);
        table.clear();
        next.set(AppState::Results);
        return;
    }

    // Snapshot every astronaut's sheet BEFORE the sweep: astronauts are StageScoped, so
    // this despawns them all. Previously only player 0 was respawned (peers vanished for
    // good) and its sheet was read back AFTER the wipe, i.e. a blank level-1 sheet — which
    // is why the shop rolled at zero luck and results always printed level 1.
    let mut carried: Vec<(u8, PlayerState, bool)> = q_ps
        .iter()
        .map(|(ps, id, local)| (id.0, ps.clone(), local))
        .collect();
    carried.sort_by_key(|(id, _, _)| *id);
    // §11: whoever the squad left on a Beacon — or The Static claimed — comes through the
    // teleporter with it and rejoins at REJOIN_HP_FRAC (M15: they used to stay dead for the
    // rest of the run).
    for (id, ps, _) in carried.iter_mut() {
        if ps.rejoin() {
            telemetry.rejoins += 1;
            info!("COOP player {id} rejoins on the next world");
        }
    }

    // tear down the old stage
    for e in &scoped {
        commands.entity(e).try_despawn();
    }

    // set up the new one (and whoever walks out of the camp begins there, wherever that is)
    if run.stage == journey::CAMP {
        run.from = target;
    }
    run.stage = target;
    run.timer = journey::clock(target);
    run.elapsed = 0.0;
    run.boss_spawned = false;
    run.boss_dead = false;
    run.minibosses_spawned = [false; 2];
    run.static_active = false;
    run.static_timer = 0.0;
    run.teleporter_open = false;
    (run.rung, run.hoard) = (None, None);
    run.microwave_used = false;
    run.reward_chest = None;
    // a new world, a new morning (the eaten sun stays eaten: the world keeps dying)
    run.sun_phase = 0.0;
    *director = Director::default();
    let stage_seed = run.run_seed.wrapping_add(run.stage as u64);
    game_rng.reseed(stage_seed);

    let planet = CurrentPlanet::from_kind(run.planet());
    let (props, rails) = planet::spawn_stage(&mut commands, &planet, stage_seed);
    let ps_snapshot = carried
        .iter()
        .find(|(_, _, local)| *local)
        .map(|(_, ps, _)| ps.clone())
        .unwrap_or_else(|| PlayerState::new(run.character, &save));
    if carried.is_empty() {
        player::spawn_player(&mut commands, &mut meshes, &mut materials, &planet, &run, &save, 0, run.character, true, None);
    } else {
        for (id, ps, is_local) in carried {
            player::spawn_player(
                &mut commands, &mut meshes, &mut materials, &planet, &run, &save,
                id, ps.character, is_local, Some(ps),
            );
        }
    }
    interact::spawn_interactables(&mut commands, &planet, &run, &ps_snapshot, &save, &rails, &props, Vec3::Y);
    commands.insert_resource(props);
    commands.insert_resource(rails);
    commands.insert_resource(planet);

    banners.write(BannerMsg(run.planet().def().name.into()));
    // Somebody else may have had his hand on the way out while the man at this machine was bent
    // over a chest. His cards he may finish reading here.
    table.step_back();
}

/// Death -> Results after a short beat.
/// The run ends only when EVERY astronaut is down — one player's mistake must not kick the
/// whole lobby to the results screen. With a single player this is bit-identical to the old
/// behaviour (the one player being down IS all of them being down).
///
/// This is also the exact hook a revive plugs into: reviving is just clearing `dead`.
pub fn downed_watch(
    mut run: ResMut<RunState>,
    mut table: interact::Table,
    q: Query<&crate::run::PlayerState, With<crate::player::Player>>,
) {
    if *table.phase == RunPhase::Dead || run.result.is_some() {
        return;
    }
    if !q.is_empty() && q.iter().all(|ps| ps.dead) {
        run.result = Some(crate::run::RunResult::Death);
        // whatever he was bent over, there is nobody left to put it on. (A chest that stayed open
        // here was closed by his next key, which set the world going again: no end ever came.)
        table.clear();
        *table.phase = RunPhase::Dead;
    }
}

pub fn death_watch(
    phase: Res<RunPhase>,
    mut timer: Local<f32>,
    time: Res<Time<Real>>,
    acts: Res<Acts>,
    mut next: ResMut<NextState<AppState>>,
) {
    if *phase == RunPhase::Dead {
        *timer += time.delta_secs();
        // (the picture goes on behind the results, so nobody has to wait for it twice)
        let hurry = *timer > FAREWELL_SKIP_AFTER && [Act::Big, Act::Jump, Act::Back].into_iter().any(|a| acts.just(a));
        if hurry || *timer > FAREWELL_SECS {
            *timer = 0.0;
            next.set(AppState::Results);
        }
    } else {
        *timer = 0.0;
    }
}

/// Keep `RunState::final_sheet` current with the local astronaut, every frame of the run
/// on every exit path (victory, wipe, ABANDON), so Results can bank it after the stage —
/// astronaut included — is gone (H1: Results showed LEVEL 1 / GOLD 0 and `best_level`
/// never rose, because `bank_results` looked for an astronaut `despawn_stage` had removed).
pub fn snapshot_local_sheet(mut run: ResMut<RunState>, q_ps: Query<&PlayerState, With<crate::player::LocalPlayer>>) {
    let Ok(ps) = q_ps.single() else { return };
    let now = crate::run::FinalSheet::of(ps);
    if run.final_sheet != now {
        run.final_sheet = now;
    }
}

/// EVERY MACHINE: whoever waits on this world is down, and so it is behind everybody who was there
/// for it, for good. Written down there and then: a run that ends with the power going out has
/// still got him that far.
pub fn put_behind(run: Res<RunState>, mut save: ResMut<MetaSave>, mut was: Local<Option<(u64, usize, bool)>>) {
    let now = (run.run_seed, run.stage, run.boss_dead);
    let before = was.replace(now);
    // (somebody who drops in when it is over has only heard of it)
    if !run.boss_dead || before != Some((run.run_seed, run.stage, false)) || run.nobody_fights() {
        return;
    }
    let did = run.earned().worlds;
    let whole = run.from == 0 && did == run.tally().worlds;
    let world = run.planet();
    let c = &mut save.counters;
    let times = c.beaten.entry(world).or_default();
    *times = times.saturating_add(1);
    c.best_road = c.best_road.max(did);
    if whole {
        c.golden.insert(world);
    }
    save.save();
}

/// Bank the run into the save when Results opens. On every machine: a joiner is paid like the
/// host, out of what the squad did while he was there, off his own sheet and into his own save
/// (D5; the host's level, gold and tomes never come near it).
pub fn bank_results(
    mut commands: Commands,
    run: Res<RunState>,
    mut save: ResMut<MetaSave>,
    mut phase: ResMut<RunPhase>,
    kept: Option<Res<crate::net::Kept>>,
) {
    let victory = run.result == Some(RunResult::Victory);
    let sheet = &run.final_sheet;
    let (p_level, p_gold) = (sheet.level, sheet.gold);
    let did = run.earned();

    // meta counters
    let c = &mut save.counters;
    c.kills = c.kills.saturating_add(did.kills);
    c.pots = c.pots.saturating_add(did.pots);
    c.chests = c.chests.saturating_add(did.chests);
    c.shrines = c.shrines.saturating_add(did.shrines);
    c.gold = c.gold.saturating_add(did.gold);
    c.evolves = c.evolves.saturating_add(run.evolves);
    c.best_level = c.best_level.max(p_level);
    save.counters.static_secs_best = save.counters.static_secs_best.max(run.static_secs_peak.max(run.static_timer).min(did.static_secs));
    save.counters.runs_started = save.counters.runs_started.saturating_add(1);
    // whom he has met tonight, and how it went; what the suit has to show for it; and whoever he
    // was is somebody he has been from now on
    for (who, score) in &run.met.scores {
        *save.met.entry(*who).or_default() += *score;
    }
    if let Some(suit) = sheet.suit {
        let bonks = run.met.bonks();
        let hook = save.wardrobe.entry(suit).or_default();
        hook.bonks = hook.bonks.saturating_add(bonks);
        let own: Vec<_> = save.tome_loadout.iter().map(|t| (*t, save.tome_rank_equipped(*t))).collect();
        let past = Past {
            suit,
            worn: sheet.worn,
            level: p_level,
            weapons: sheet.weapons.clone(),
            tomes: own.into_iter().chain(sheet.lent.iter().copied()).filter(|t| t.1 > 0).collect(),
            from: Some(run.set_out()),
            to: Some(run.planet()),
            worlds: did.worlds,
            secs: did.secs,
            bonks,
            home: victory,
            got_by: run.met.got_by.filter(|_| run.result == Some(RunResult::Death)),
            seed: run.run_seed,
        };
        // (whoever thinks better of it at the first rock has nothing to tell)
        if past.worlds > 0 || past.bonks > 0 || run.result != Some(RunResult::Abandoned) {
            save.write_down(past, kept.is_some_and(|k| k.back));
        }
    }
    save.counters.furthest_secs = save.counters.furthest_secs.max(did.secs);
    if victory {
        save.counters.runs_won = save.counters.runs_won.saturating_add(1);
    }
    // (what he has beaten was written down as it fell: `put_behind`)

    // silver payout: the §10 formula plus the Silver physically picked up this run
    let golden_tome = save.tome_rank_equipped(TomeKind::Golden);
    let silver = silver_payout(&run, golden_tome, sheet.cursed_rocks, sheet.silver_gain, sheet.static_silver);
    let payout = silver.total;
    save.silver += payout;

    // daily challenge: track today's best score. An assisted run keeps its own board (§13:
    // assists never touch the ranking, and still earn Silver).
    let daily = if run.is_daily {
        let day = crate::run::today();
        if save.daily_day != day {
            save.daily_day = day;
            save.daily_best = 0;
            save.daily_best_assisted = 0;
        }
        let best = if run.assisted { &mut save.daily_best_assisted } else { &mut save.daily_best };
        let new_best = payout > *best;
        if new_best {
            *best = payout;
        }
        Some((crate::run::daily_name(run.run_seed), *best, new_best))
    } else {
        None
    };

    let newly = save.check_quests();
    // Quest Silver is paid into the save by check_quests; list it under the formula so the
    // screen accounts for every Silver the run moved (kept out of `payout`, which is also
    // the daily score and must not reward first-time quest clears).
    let quest_silver: u64 = newly
        .iter()
        .flat_map(|q| q.def().rewards.iter())
        .map(|r| match r {
            crate::content::quests::Reward::Silver(s) => *s,
            _ => 0,
        })
        .sum();
    let mut silver_lines = silver.lines;
    if quest_silver > 0 {
        silver_lines.push(("Quest rewards".into(), format!("+{quest_silver}")));
    }
    let new_suits = newly
        .iter()
        .flat_map(|q| q.def().rewards.iter())
        .filter_map(|r| match r {
            crate::content::quests::Reward::UnlockSuit(k) => Some(*k),
            _ => None,
        })
        .collect();

    save.save();

    commands.insert_resource(ResultsData {
        victory,
        kills: did.kills,
        level: p_level,
        gold: p_gold,
        silver_earned: payout,
        silver_lines,
        time: did.secs,
        suit: run.character,
        quests_completed: newly,
        new_suits,
        daily,
        assisted: run.assisted.then(|| {
            let now = run.assist.summary();
            if now.is_empty() { "assists used earlier in the run".to_string() } else { now }
        }),
        squad: squad_lines(&run.feats),
    });

    *phase = RunPhase::Playing; // reset for next run
}

/// Headless self-check: what is written down of a run when it is over is what it was, and is his.
pub fn bank_self_check() -> Result<(), String> {
    use crate::content::characters::SuitKind;
    use crate::content::enemies::{BossKind, EnemyKind};
    use crate::content::hats::HatKind;
    use crate::content::planets::PlanetKind;
    use crate::content::weapons::WeaponKind;
    use crate::met::{Score, Who};
    use bevy::ecs::system::RunSystemOnce;
    let (rollo, judge) = (Who::Enemy(EnemyKind::Rollo), Who::Boss(BossKind::Anubot));
    let mut save = MetaSave::default();
    save.give_hat(HatKind::Bucket);
    save.wear(Some(HatKind::Bucket));
    save.met.insert(rollo, Score { bonked: 40, got_him: 1, ..default() });
    let mut ps = PlayerState::new(SuitKind::Doug, &save);
    ps.level = 21;
    ps.lent = vec![(TomeKind::Damage, 2)];
    let hers = Past {
        suit: SuitKind::Doug,
        worn: crate::worn::Worn { hat: Some(HatKind::Bucket), ..default() },
        level: 21,
        weapons: vec![(SuitKind::Doug.def().weapon, 1)],
        tomes: vec![(TomeKind::Damage, 2)],
        from: Some(PlanetKind::Mars),
        to: Some(PlanetKind::Mars),
        bonks: 520,
        got_by: Some(judge),
        ..default()
    };
    // he goes down on Mars; once more, and this time he gives up; and once he thinks better of it at
    // the first rock, which is nothing to write down
    for (result, got_by, more) in [(RunResult::Death, Some(judge), 520), (RunResult::Abandoned, None, 3), (RunResult::Abandoned, None, 0)] {
        let mut run = RunState::new(SuitKind::Doug, PlanetKind::Mars, &save);
        run.run_seed = 77 + more;
        run.final_sheet = crate::run::FinalSheet::of(&ps);
        run.met.got_by = Some(judge);
        run.result = Some(result);
        if more > 0 {
            run.met.scores.insert(rollo, Score { bonked: more, ..default() });
        }
        if got_by.is_some() {
            run.met.scores.insert(judge, Score { got_him: 1, ..default() });
        }
        let mut w = World::new();
        w.insert_resource(run);
        w.insert_resource(save);
        w.insert_resource(RunPhase::Dead);
        w.run_system_once(bank_results).map_err(|e| format!("a run is not banked: {e}"))?;
        save = w.remove_resource::<MetaSave>().unwrap_or_default();
        let told = Past { bonks: more, got_by, seed: 77 + more, ..hers.clone() };
        if save.runs.last().is_some_and(|r| *r == told) != (more > 0) {
            return Err(format!("a run of {more} bonks ({result:?}) is written down as {:?}", save.runs.last()));
        }
    }
    let (hook, buzz) = (save.hook(SuitKind::Doug), save.hook(SuitKind::Buzz));
    if save.met.get(&rollo) != Some(&Score { bonked: 563, got_him: 1, ..default() }) || save.met.get(&judge) != Some(&Score { got_him: 1, ..default() }) {
        return Err(format!("whom he has met is written down as {:?}", save.met));
    }
    if (hook.bonks, hook.stars(), buzz.bonks) != (523, 1, 0) || save.runs.len() != 2 || save.best.len() != 2 || save.best[0].bonks != 520 {
        return Err(format!("the suit has {hook:?} to show for it, and the best of him is {:?}", save.best));
    }
    // a friend who drops in on Mars has not come from the Moon; whoever was there in the camp has
    let mut run = RunState::new(SuitKind::Doug, PlanetKind::Moon, &save);
    run.stage = journey::place(PlanetKind::Mars);
    run.joined(&save);
    let dropped_in = run.set_out();
    run.stage = journey::CAMP;
    run.joined(&save);
    if (dropped_in, run.set_out()) != (PlanetKind::Mars, PlanetKind::Moon) {
        return Err(format!("whoever drops in on Mars set out from {dropped_in:?}, and from the camp they set out from {:?}", run.set_out()));
    }
    // (a weapon is remembered with its level)
    ps.weapons.push(crate::run::WeaponInstance { kind: WeaponKind::Tesla, level: 5, cd: 0.0 });
    if crate::run::FinalSheet::of(&ps).weapons.last() != Some(&(WeaponKind::Tesla, 5)) {
        return Err("what he had in his hands is not remembered".into());
    }
    Ok(())
}

/// He has read it. (Until then the run remembers how it ended: the band plays by that, and Mission
/// Control talks about it. Wiped as soon as it was banked, a won run ended with neither.)
pub fn close_the_book(mut run: ResMut<RunState>) {
    run.result = None;
}

/// The results screen's squad callout (§11: "named duo combos surfaced on the results
/// screen"): the set-pieces first — STATIC CASCADE, then the duos — then the rescues, each
/// ordered by how often the pair landed it.
pub fn squad_lines(feats: &[crate::duos::SquadFeat]) -> Vec<String> {
    let mut v: Vec<&crate::duos::SquadFeat> = feats.iter().collect();
    v.sort_by_key(|f| (f.feat.code(), std::cmp::Reverse(f.count)));
    v.into_iter().map(|f| f.line()).collect()
}

/// The §10 Silver payout, itemised.
pub struct SilverPayout {
    /// (label, amount) rows for the results screen, in formula order.
    pub lines: Vec<(String, String)>,
    pub total: u64,
}

/// ```text
/// Silver = (survival_seconds / 6) + (kills / 4) + (boss_kills × 150)
///        + (worlds_put_behind_him × 50) + Static_overtime_seconds
///        × (1 + GoldenTome×0.05) × (1 + CursedMoonRock×0.15)
/// ```
/// The two multipliers scale the WHOLE sum: read literally they would bind to the Static
/// term alone, which would make a Golden Tome worthless to anyone who takes the teleporter.
/// Added on top: the Silver picked up in the run (pots, The Static's ghosts), already
/// multiplied by Silver gain when it was collected. (A death banks all of it: §3, death is never
/// a zero.)
/// `static_silver` is Tome of Static ("The Static pays double Silver"): it multiplies both
/// things The Static pays — the overtime term and the ghosts' Silver — the latter as one
/// total here, since a 1-Silver coin cannot carry a x1.1.
pub fn silver_payout(
    run: &RunState,
    golden_tome: u32,
    cursed_rocks: u32,
    silver_gain: f32,
    static_silver: f32,
) -> SilverPayout {
    let clock = |secs: f32| format!("{}:{:02}", (secs / 60.0) as u32, (secs % 60.0) as u32);
    let did = run.earned();
    let survival = (did.secs / SILVER_SURVIVAL_SECS_PER) as u64;
    let kills = (did.kills as f32 / SILVER_KILLS_PER) as u64;
    let bosses = did.bosses * SILVER_PER_BOSS;
    let worlds = did.worlds as u64 * SILVER_PER_WORLD;
    let static_tome = static_silver.max(0.0);
    let overtime = (did.static_secs * SILVER_PER_STATIC_SEC * static_tome) as u64;
    let base = survival + kills + bosses + worlds + overtime;

    let mut lines = vec![
        (format!("Survived {}", clock(did.secs)), format!("+{survival}")),
        (format!("Bonks {}", did.kills), format!("+{kills}")),
    ];
    if did.bosses > 0 {
        lines.push((format!("Bosses {} x {SILVER_PER_BOSS}", did.bosses), format!("+{bosses}")));
    }
    if worlds > 0 {
        lines.push((format!("Worlds behind you {} x {SILVER_PER_WORLD}", did.worlds), format!("+{worlds}")));
    }
    if overtime > 0 {
        let tome = if (static_tome - 1.0).abs() > 1e-3 { format!(" (Tome of Static x{static_tome:.1})") } else { String::new() };
        lines.push((format!("Static overtime {}{tome}", clock(did.static_secs)), format!("+{overtime}")));
    }
    let golden = 1.0 + SILVER_GOLDEN_TOME_PER_LEVEL * golden_tome as f32;
    let cursed = 1.0 + SILVER_CURSED_ROCK_EACH * cursed_rocks as f32;
    if golden_tome > 0 {
        lines.push((format!("Golden Tome Lv{golden_tome}"), format!("x{golden:.2}")));
    }
    if cursed_rocks > 0 {
        lines.push((format!("Cursed Moon Rock x{cursed_rocks}"), format!("x{cursed:.2}")));
    }
    if (silver_gain - 1.0).abs() > 1e-3 {
        lines.push(("Silver gain".into(), format!("x{silver_gain:.2}")));
    }
    let performance = (base as f32 * golden * cursed * silver_gain.max(0.0)).round() as u64;
    if did.silver > 0 {
        lines.push(("Silver found".into(), format!("+{}", did.silver)));
    }
    let ghost_bonus = (did.static_silver as f32 * (static_tome - 1.0).max(0.0)).round() as u64;
    if ghost_bonus > 0 {
        lines.push((format!("Static ghost Silver (Tome of Static x{static_tome:.1})"), format!("+{ghost_bonus}")));
    }
    SilverPayout { lines, total: performance + did.silver + ghost_bonus }
}

/// `--minibossnow` (test harness; the windowed game also needs `--dev`): wind the clock to
/// just before the first mark, then — once miniboss #1 has stood a few seconds — finish it
/// through the REAL HitMsg → apply_hits path, one of its fights after the other, so the
/// guaranteed-cache pipeline (kill → RunState → sync_reward_cache → RunSnapMsg) runs end to
/// end without a 3-minute fight. Host/solo only.
pub fn dev_miniboss_now(
    time: Res<Time>,
    mut run: ResMut<RunState>,
    mut wound: Local<bool>,
    mut alive_for: Local<f32>,
    q: Query<(Entity, &crate::enemies::Enemy, &MinibossSlot)>,
    mut hits: MessageWriter<HitMsg>,
) {
    if !*wound {
        *wound = true;
        run.timer = journey::marks(run.stage).0[0] + 3.0;
        // keep the spawn mix and the §3 run-time term consistent with the wound clock
        run.elapsed = journey::clock(run.stage) - run.timer;
        run.total_elapsed = run.total_elapsed.max(run.elapsed);
        info!("DEV --minibossnow: clock wound to {:.0}s", run.timer);
        return;
    }
    for (e, enemy, slot) in &q {
        if slot.0 != 0 || enemy.hp <= 0.0 {
            continue;
        }
        *alive_for += time.delta_secs();
        // (a blow takes it down to the line of its fight and no further, and none while it
        // changes: `bosses::Guard`)
        if *alive_for > 6.0 {
            hits.write(HitMsg { source: None, target: e, amount: enemy.max_hp * 0.2, crit: false, knock: Vec3::ZERO, by: HitBy::Other });
        }
    }
}
