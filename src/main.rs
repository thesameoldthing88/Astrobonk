// The player's build is a window and nothing else. Without this, Windows opens a black console
// beside it. (`home::borrow_a_console`, for the flags that are there to be read.)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod affixes;
mod armory;
mod arsenal;
mod audio;
mod band;
mod bank;
mod bestiary;
mod bits;
mod bosses;
mod cabin;
mod camp;
mod combat;
mod comet;
mod config;
mod content;
mod coop;
mod curtain;
mod daynight;
mod deck;
mod director;
mod dump;
mod door;
mod duos;
mod ears;
mod echo;
mod enemies;
mod events;
mod events_world;
mod farewell;
mod film;
mod foley;
mod fx;
mod gait;
mod gallery;
mod ghosts;
mod gimmicks;
mod ground;
mod guests;
mod headless;
mod home;
mod horde;
mod ignition;
mod input;
mod interact;
mod items;
mod lean;
mod lunch;
mod meshkit;
mod messages;
mod met;
mod milo;
mod mixer;
mod music;
mod neighbours;
mod net;
mod peril;
mod photo;
mod pickups;
mod picture;
mod planet;
mod prints;
mod reach;
mod reels;
mod player;
mod netenemy;
mod orbit;
mod pace;
mod parts;
mod passage;
mod playlog;
mod remote;
mod rumble;
mod run;
mod save;
mod scenery;
mod screen;
mod relief;
mod shots;
mod sky;
mod sphere;
mod score;
mod sets;
mod sfx;
mod stats;
mod stings;
mod suits;
mod synth;
mod techs;
mod title;
mod tomes;
mod toon;
mod turtle;
mod tutorial;
mod ui;
mod voice;
mod worlds;
mod worn;

use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::view::Hdr;
use bevy::time::common_conditions::on_timer;
use camp::page::Page;
use content::journey::somebody_fights;
use std::time::Duration;

#[derive(States, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum AppState {
    #[default]
    Boot,
    MainMenu,
    CharSelect,
    PlanetSelect,
    /// The tome library (§7 loadout), reached from the main menu.
    Tomes,
    InRun,
    Results,
}

/// Convenience run-condition: this machine's player is in play — no panel, pause menu or
/// wipe in front of them, nor the dark between two worlds. Gates what the LOCAL player does
/// (keys, the E prompt, the tutorial).
pub fn playing(phase: Res<run::RunPhase>, run: Res<run::RunState>) -> bool {
    *phase == run::RunPhase::Playing && run.between.is_none()
}

/// Run-condition: the world simulates (and is drawn moving) this frame.
///
/// Solo: only while playing — a level-up, a chest or the pause menu stops the game (§13,
/// "level-up pauses"). Networked (KNOWN_ISSUES D6/M4): a panel is ONE player's, so the world
/// the squad shares runs on behind it — §11 rejects any model where "the squad stalls on one
/// player's hitch", and a host's cards used to freeze every teammate (and, past 2 s, blank
/// their horde). The astronaut of a player behind a panel fights on autopilot
/// (`coop::autopilot_local`). Only the wipe/abandon beat (`Dead`) holds everyone.
///
/// And nothing happens to a player on his own who cannot see it yet (`curtain.rs`), nor to
/// anybody between two worlds (`passage`).
pub fn world_live(phase: Res<run::RunPhase>, role: Res<net::NetRole>, curtain: Option<Res<curtain::Curtain>>, run: Res<run::RunState>) -> bool {
    match *phase {
        _ if run.between.is_some() => false,
        run::RunPhase::Playing => role.is_networked() || curtain.is_none_or(|c| !c.holds_the_world()),
        run::RunPhase::Dead => false,
        _ => role.is_networked(),
    }
}

/// A test-harness flag that bends a run (winds the clock, hands out loot) counts only when
/// `--dev` is passed with it, so a shipped binary can't be talked into it (CLAUDE.md rule
/// 10). P28 routes the older harness flags (`--bossnow`, `--stagenow`, …) through here too.
pub fn dev_flag(name: &str) -> bool {
    dev_mode() && std::env::args().any(|a| a == name)
}

/// `--dev` was passed: the dev KEYS (B summons the stage boss, T replays the tutorial) and
/// the `dev_flag` harness flags are live. Read once — it is a run condition, checked every
/// frame.
pub fn dev_mode() -> bool {
    static DEV: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DEV.get_or_init(|| std::env::args().any(|a| a == "--dev"))
}

fn main() {
    home::borrow_a_console();
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--headless") {
        let ticks: u64 = args.get(pos + 1).and_then(|s| s.parse().ok()).unwrap_or(1500);
        let fast_boss = args.iter().any(|a| a == "--fast-boss");
        let hero = content::characters::SuitKind::from_args(&args).unwrap_or(content::characters::SuitKind::Buzz);
        let planet = content::planets::PlanetKind::from_args(&args).or_else(bosses::asked_world).unwrap_or_else(events::home_of_the_forced);
        let seed = args.iter().position(|a| a == "--seed").and_then(|p| args.get(p + 1)).and_then(|s| s.parse().ok());
        headless::run_headless(ticks, fast_boss, hero, planet, seed);
        return;
    }
    if let Some(pos) = args.iter().position(|a| a == "--badge").filter(|_| dev_mode()) {
        let said = ui::badge::write(args.get(pos + 1).map_or("astrobonk.ico", |s| s));
        std::process::exit(said.map_or_else(|e| { eprintln!("{e}"); 1 }, |_| 0));
    }
    if let Some(pos) = args.iter().position(|a| a == "--render-audio") {
        let dir = args.get(pos + 1).cloned().unwrap_or_else(|| "audio".into());
        std::process::exit(if ears::render(&dir, args.get(pos + 2).map(|s| s.as_str())) { 0 } else { 1 });
    }

    // (a graphics card that will not start is the likeliest thing to go wrong on somebody else's
    // machine: the log and the apology are there before it is asked)
    playlog::open();
    ignition::choose();
    App::new()
        .add_plugins(dump::like_theirs(DefaultPlugins.set(ignition::hands()).set(WindowPlugin {
            primary_window: Some(Window {
                title: "ASTROBONK".into(),
                mode: screen::opening_mode(),
                resolution: screen::opening_size(),
                ..default()
            }),
            ..default()
        })))
        // dim enough that the night side is dark and the flashlight earns its keep (each
        // world re-grades it from its `ToonLook`, `toon::apply_world_look`)
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.65, 0.7, 0.9),
            brightness: 80.0,
            ..default()
        })
        // The Crawl's through-the-crust markers (`gimmicks::XRay`)
        .add_plugins(MaterialPlugin::<gimmicks::XRayMaterial>::default())
        // space, not Bevy's default mid-gray, behind the menus too (each world then sets its
        // own sky)
        .insert_resource(ClearColor(content::planets::PlanetKind::Moon.def().sky))
        .add_plugins(toon::ToonPlugin)
        .add_plugins((sky::SkyPlugin, ground::GroundPlugin, scenery::SceneryPlugin, bits::BitsPlugin))
        .add_plugins(gallery::GalleryPlugin)
        .add_plugins(film::FilmPlugin)
        .add_plugins(ghosts::GhostPlugin)
        // the hole in the dark that every change of scene is made behind
        .add_plugins((input::HandsPlugin, screen::ScreenPlugin, curtain::CurtainPlugin, picture::PicturePlugin, pace::PacePlugin, rumble::RumblePlugin, lean::LeanPlugin))
        .add_plugins(horde::HordePlugin)
        // type, icons and materials, before anything is laid out in them
        .add_plugins((ui::kit::KitPlugin, ui::clicks::ClicksPlugin, ui::finger::FingerPlugin, ui::sheet::SheetPlugin, ui::tour::TourPlugin))
        // the front of house
        .add_plugins((sets::SetsPlugin, turtle::TurtlePlugin, title::TitlePlugin, cabin::CabinPlugin, worlds::WorldsPlugin, ui::front::FrontPlugin, ui::visit::VisitPlugin))
        .add_plugins(net::NetPlugin)
        .add_plugins(audio::SoundPlugin)
        .add_plugins(remote::RemoteVisualsPlugin)
        .add_plugins(netenemy::EnemyStreamPlugin)
        .add_plugins((playlog::PlayLogPlugin, ignition::IgnitionPlugin))
        .add_plugins((events::EventsPlugin, events::EventLooksPlugin))
        .add_plugins((camp::CampPlugin, camp::house::LooksPlugin))
        // `--dev --photo LIST`: the game photographs its own worlds and quits
        .add_plugins(photo::PhotoPlugin)
        .add_plugins(dump::DumpPlugin)
        .init_state::<AppState>()
        .init_resource::<run::RunPhase>()
        .init_resource::<run::ChoicePanel>()
        .init_resource::<player::CamRig>()
        .init_resource::<fx::Shake>()
        .init_resource::<fx::Hitstop>()
        .init_resource::<enemies::SpatialHash>()
        .init_resource::<enemies::Director>()
        .init_resource::<director::PendingStage>()
        .init_resource::<director::ResultsData>()
        .init_resource::<interact::InteractPrompt>()
        .init_resource::<interact::ChestPanel>()
        .init_resource::<interact::ShopPanel>()
        .init_resource::<comet::Comet>()
        .init_resource::<run::GameRng>()
        .init_resource::<planet::PropColliders>()
        .init_resource::<tutorial::Tutorial>()
        .init_resource::<events_world::DustStorm>()
        .init_resource::<ui::settings::SettingsOpen>()
        .init_resource::<ui::settings::SettingsTab>()
        .init_resource::<ui::MenuFit>()
        .init_resource::<fx::FlashGate>()
        .init_resource::<fx::ScreenFlash>()
        .init_resource::<ui::menus::Selected>()
        .init_resource::<ui::menus::MenuTab>()
        .init_resource::<ui::hud::BannerQueue>()
        .init_resource::<ui::panels::Hand>()
        .init_resource::<items::ItemTelemetry>()
        .init_resource::<techs::GrindLines>()
        .init_resource::<techs::TechTelemetry>()
        .init_resource::<player::FlashlightSwitch>()
        .init_resource::<coop::CoopTelemetry>()
        .init_resource::<duos::DuoLedger>()
        .init_resource::<duos::CascadeState>()
        .init_resource::<interact::Hands>()
        .init_resource::<interact::Ledger>()
        .add_message::<interact::Use>()
        .add_message::<interact::Deal>()
        .add_message::<interact::Gift>()
        .add_message::<coop::FriendlyForce>()
        .add_message::<coop::CoopFxMsg>()
        .add_message::<duos::DuoMsg>()
        .init_resource::<gimmicks::WorldFlora>()
        .init_resource::<gimmicks::Crawl>()
        .init_resource::<gimmicks::GimmickTelemetry>()
        .init_resource::<arsenal::ArsenalTelemetry>()
        .init_resource::<arsenal::RecentKills>()
        .init_resource::<arsenal::Fanfare>()
        .add_message::<arsenal::WeaponFxMsg>()
        .add_message::<armory::WeaponFired>()
        .add_message::<armory::Arced>()
        .init_resource::<bestiary::BestiaryTelemetry>()
        .add_message::<bestiary::BestiaryFxMsg>()
        .add_message::<bestiary::RefundMsg>()
        .init_resource::<affixes::AffixTelemetry>()
        .add_message::<affixes::AffixFxMsg>()
        .add_message::<affixes::AffixSplitMsg>()
        .add_message::<items::ItemFxMsg>()
        .add_message::<techs::TechFxMsg>()
        .add_message::<messages::HitMsg>()
        .add_message::<messages::PlayerHitMsg>()
        .add_message::<messages::KillMsg>()
        .add_message::<orbit::Gone>()
        .add_message::<messages::NumberMsg>()
        .add_message::<messages::BannerMsg>()
        .add_message::<messages::Everybody>()
        .add_message::<messages::SfxMsg>()
        .add_message::<messages::SfxAt>()
        .add_systems(
            Startup,
            (
                setup_camera,
                fx::setup_particles,
                (bits::setup, orbit::setup, prints::setup),
                enemies::setup_enemy_assets,
                pickups::setup_pickup_assets,
                items::setup_item_assets,
                gimmicks::setup_gimmick_assets,
                bestiary::setup_bestiary_assets,
                ui::numbers::spawn_number_pool,
                fx::spawn_screen_flash,
                boot,
            ),
        )
        // ------------- state flow
        .add_systems(OnEnter(AppState::MainMenu), ui::menus::spawn_main_menu)
        .add_systems(OnExit(AppState::MainMenu), ui::menus::despawn_menu)
        // (these three have two addresses: behind the title's buttons, and over the camp)
        .add_systems(OnEnter(Page::Shelf), ui::menus::spawn_tome_library)
        .add_systems(OnExit(Page::Shelf), ui::menus::despawn_menu)
        .add_systems(OnEnter(Page::Wardrobe), ui::menus::spawn_char_select)
        .add_systems(OnExit(Page::Wardrobe), (ui::menus::despawn_menu, suits::despawn_wardrobe_scene))
        .add_systems(OnEnter(Page::Chart), ui::menus::spawn_planet_select)
        .add_systems(OnExit(Page::Chart), ui::menus::despawn_menu)
        .add_systems(
            OnEnter(AppState::InRun),
            (enter_run, ui::hud::spawn_hud, ui::coop_hud::spawn_coop_hud, duos::reset_squad_state),
        )
        .add_systems(
            OnExit(AppState::InRun),
            (
                (farewell::keep, ApplyDeferred, farewell::statues, ApplyDeferred, planet::despawn_stage).chain(),
                (bits::sweep, prints::sweep).run_if(not(farewell::rolling)).after(farewell::keep),
                ui::hud::despawn_hud,
                ui::coop_hud::despawn_coop_hud,
                ui::panels::despawn_panels,
                clear_panels,
            ),
        )
        .add_systems(
            OnEnter(AppState::Results),
            // (a joiner's too: what the squad did while he was there, off his own sheet, into
            // his own save — `run::RunState::earned`)
            (director::bank_results, ui::menus::spawn_results).chain(),
        )
        .add_systems(OnExit(AppState::Results), (ui::menus::despawn_menu, director::close_the_book, farewell::strike, bits::sweep, prints::sweep))
        .init_resource::<farewell::Farewell>()
        // ------------- menu inputs
        .add_systems(Update, client_follow_host_run)
        .add_systems(Update, dev_fast_boss.run_if(in_state(AppState::InRun)))
        .add_systems(
            Update,
            dev_levelup_now
                .run_if(in_state(AppState::InRun))
                .run_if(|| dev_flag("--levelupnow")),
        )
        .add_systems(
            Update,
            dev_give_weapons
                .run_if(in_state(AppState::InRun))
                .run_if(|| dev_flag("--give")),
        )
        .add_systems(
            Update,
            (dev_errands.run_if(|| dev_flag("--errands")), dev_wayout.run_if(net::is_simulating).run_if(|| dev_flag("--wayout")))
                .run_if(in_state(AppState::InRun)),
        )
        .add_systems(
            Update,
            (
                dev_doom.run_if(in_state(AppState::InRun).and(world_live)).run_if(|| dev_flag("--doom")),
                dev_again.run_if(in_state(AppState::Results)).run_if(|| dev_flag("--again")),
            )
                .run_if(net::is_simulating),
        )
        .add_systems(
            Update,
            dev_evolve_now
                .run_if(in_state(AppState::InRun).and(world_live))
                .run_if(|| dev_flag("--evolvenow")),
        )
        .add_systems(
            Update,
            dev_stage_now
                .run_if(in_state(AppState::InRun))
                .run_if(|| std::env::args().any(|a| a == "--stagenow")),
        )
        .add_systems(
            Update,
            director::dev_miniboss_now
                .run_if(net::is_simulating)
                .run_if(in_state(AppState::InRun).and(world_live))
                .run_if(|| dev_flag("--minibossnow")),
        )
        .add_systems(
            Update,
            dev_autopick
                .run_if(in_state(AppState::InRun))
                .run_if(|| std::env::args().any(|a| a == "--autopick")),
        )
        .init_resource::<ui::menus::JoinAddr>()
        .init_resource::<ui::menus::JoinOpen>()
        .init_resource::<ui::menus::CoopNote>()
        .init_resource::<suits::WardrobeFocus>()
        .add_systems(Update, ui::menus::main_menu_input.run_if(in_state(AppState::MainMenu)).run_if(ui::front::in_sight))
        .add_systems(
            Update,
            (ui::menus::join_panel_sync, ui::menus::join_addr_input.run_if(ui::front::in_sight))
                .run_if(in_state(AppState::MainMenu)),
        )
        .add_systems(
            Update,
            (ui::menus::tome_library_input.run_if(ui::front::in_sight), ui::menus::refresh_tome_library)
                .chain()
                .run_if(in_state(Page::Shelf)),
        )
        .add_systems(
            Update,
            (ui::menus::char_select_input.run_if(ui::front::in_sight), ui::menus::wardrobe_focus, suits::dress_mannequin)
                .chain()
                .run_if(in_state(Page::Wardrobe)),
        )
        .add_systems(Update, ui::menus::planet_select_input.run_if(in_state(Page::Chart)).run_if(ui::front::in_sight))
        .add_systems(Update, ui::menus::results_input.run_if(in_state(AppState::Results)))
        // ------------- live simulation (while the world is live: see `world_live`)
        .add_systems(
            Update,
            (
                enemies::rebuild_hash,
                enemies::director_spawn.run_if(net::is_simulating).run_if(somebody_fights),
                // enemy_move MUST be gated: streamed proxies carry a real Enemy, so on a
                // client this would steer them with local AI and fight drive_proxies for
                // the transform.
                enemies::enemy_move.run_if(net::is_simulating),
                enemies::burrower_emerge.run_if(net::is_simulating),
                enemies::enemy_contact.run_if(net::is_simulating),
                enemies::spitter_attack.run_if(net::is_simulating),
                enemies::beamer_attack.run_if(net::is_simulating),
                // KEPT on clients: aim lines rebuilt from the hazard lane draw here too.
                enemies::aim_line_visuals.after(netenemy::drive_net_aim_lines),
                enemies::lobber_attack.run_if(net::is_simulating),
                // KEPT on clients: these three integrate the hazards the host streamed as
                // spawn events. Gating them would freeze every shot and telegraph mid-air.
                enemies::mortar_shells,
                enemies::crack_decals,
                enemies::enemy_projectiles,
                enemies::telegraphs,
            )
                .chain()
                .run_if(bosses::loud)
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        // the bosses' rules are one list for this game and the headless one (`bosses::rules`), and
        // so are the door's, and what lies behind it
        .add_plugins((bosses::rules, door::rules, passage::rules))
        .add_plugins((bosses::looks, door::look::DoorPlugin))
        // ------------- §9 new enemies (P08, bestiary.rs): the host moves, fires and resolves
        // the new kinds for every astronaut; every machine poses and dresses them from their
        // EnemyVis (a client's comes on the enemy-state lane) and draws their one-shots
        .add_systems(
            Update,
            (
                bestiary::rollo_roll,
                bestiary::trencher_update,
                bestiary::skimmer_update,
                bestiary::aegis_turn,
                bestiary::tick_latch,
                bestiary::tracker_upkeep,
                bestiary::mimic_flee,
                bestiary::prime_attack,
            )
                .after(enemies::enemy_move)
                .before(bestiary::bestiary_pose)
                .run_if(bosses::loud)
                .run_if(net::is_simulating)
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        .add_systems(
            Update,
            bestiary::mimic_spring
                .after(interact::resolve_uses)
                .run_if(net::is_simulating)
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        .add_systems(
            Update,
            bestiary::pay_refunds
                .after(combat::apply_hits)
                .run_if(net::is_simulating)
                .run_if(in_state(AppState::InRun)),
        )
        .add_systems(
            Update,
            (
                bestiary::trencher_ridges.after(bestiary::bestiary_pose),
                bestiary::skimmer_shadows.after(bestiary::bestiary_pose),
                bestiary::skimmer_whine,
                bestiary::mimic_tells,
                bestiary::tracker_beacons,
                bestiary::reap_owned_telegraphs,
            )
                .run_if(bosses::loud)
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        // (in the Cosmonaut's silence too, when no time goes by for them)
        .add_systems(
            Update,
            bestiary::bestiary_pose
                .after(enemies::enemy_move)
                .after(netenemy::drive_proxies)
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        // one-shots are presented behind a card panel too (a joiner's launch must land)
        .add_systems(Update, bestiary::bestiary_fx_presentation.run_if(in_state(AppState::InRun)))
        // ------------- Act II's seven new neighbours (P11, neighbours.rs): their rules are one
        // plugin, the same here and in headless.rs
        .add_plugins((neighbours::NeighbourRules, neighbours::wire::NeighbourWire, neighbours::show::NeighbourShow, neighbours::noise::NeighbourNoise))
        // ------------- §9 Glitched elite affixes (P10, affixes.rs): the host runs what the
        // affixes DO for every astronaut (their hit hooks live in combat::apply_hits and
        // projectile_move); every machine dresses the elites in their auras from `Affixes`
        // (a client's off the spawn descriptor) and `AffixVis` (the enemy-state lane),
        // drags its own astronaut through a Leaden well and draws the one-shots
        .add_systems(
            Update,
            (
                affixes::affix_upkeep.after(bestiary::rollo_roll).after(bestiary::trencher_update),
                affixes::meteor_leaps,
            )
                .after(enemies::enemy_move)
                .before(combat::apply_hits)
                .run_if(bosses::loud)
                .run_if(net::is_simulating)
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        .add_systems(
            Update,
            (affixes::affix_deaths, affixes::contagious_splits)
                .after(combat::apply_hits)
                .run_if(net::is_simulating)
                .run_if(in_state(AppState::InRun)),
        )
        .add_systems(
            Update,
            (
                affixes::gravity_wells.before(player::player_physics).after(affixes::affix_fx_presentation),
                affixes::affix_lift.after(netenemy::drive_proxies).run_if(net::is_client),
                affixes::affix_callouts,
                affixes::affix_census,
            )
                .run_if(bosses::loud)
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        .add_systems(Update, affixes::affix_fx_presentation.run_if(in_state(AppState::InRun)))
        .add_systems(
            Update,
            bestiary::dev_spawn_enemies
                .run_if(net::is_simulating)
                .run_if(in_state(AppState::InRun).and(world_live))
                .run_if(|| dev_flag("--enemies")),
        )
        .add_systems(
            Update,
            (
                // Presentation only, on every machine: white hulls in high-contrast mode, and the
                // viewer's palette / flash settings on the shared hazard materials.
                enemies::outline_hazards,
                enemies::apply_danger_palette,
            )
                .run_if(in_state(AppState::InRun)),
        )
        .add_systems(
            Update,
            (
                player::gather_local_input,
                player::player_input,
                // (in front of somebody who has asked for silence nobody shoots: `bosses::Hush`)
                combat::weapon_fire.run_if(events::weapons_out).run_if(bosses::loud).run_if(door::no_bell_rings).run_if(somebody_fights.or(camp::somebody_spars)),
                combat::projectile_move.run_if(bosses::loud),
                combat::drone_update.run_if(bosses::loud),
                combat::beam_update.run_if(bosses::loud),
            )
                .chain()
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        // ------------- §6 the Tier-1 weapons' own behaviours: they fly, swing and hit on
        // every machine (a joiner's hits are dropped — `apply_hits` is the host's); the host
        // alone counts the Yo-Yo combo, wears stuns off and remembers the dead for THE ANGELUS
        .add_systems(
            Update,
            (
                arsenal::yoyo_combo.run_if(net::is_simulating),
                echo::tell.run_if(net::is_simulating),
                arsenal::adopt_my_weapon_vis.run_if(net::is_client),
                arsenal::tether_update,
                arsenal::lob_update,
                arsenal::disc_update,
                arsenal::repulsor_update,
                arsenal::wisp_update,
                arsenal::bell_marks,
                enemies::tick_stuns.run_if(net::is_simulating),
                arsenal::record_kills.run_if(net::is_simulating),
            )
                .chain()
                .after(combat::beam_update)
                .run_if(bosses::loud)
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        // (a joiner's own blows, as he sees them land; what they do is the host's `apply_hits`)
        .add_systems(
            Update,
            combat::foresee_hits.after(arsenal::bell_marks).run_if(net::is_client).run_if(in_state(AppState::InRun)),
        )
        // what the host has to say to all of them (`messages::Everybody`)
        .add_systems(Update, guests::take_word.run_if(in_state(AppState::InRun)))
        // §12 the evolution fanfare (and THE ANGELUS's wisps): an evolution is picked behind
        // the level-up card, so these run behind panels too — the fanfare's clock is the
        // virtual one, so it plays out as the game resumes.
        .add_systems(
            Update,
            (arsenal::detect_evolutions, arsenal::weapon_fx_presentation, arsenal::animate_fanfare)
                .chain()
                .run_if(in_state(AppState::InRun)),
        )
        .add_systems(
            Update,
            (
                interact::charge_shrines.run_if(net::is_simulating).run_if(bosses::loud),
                // E, on every machine: his own hand on whatever is in reach, never from behind
                // his own panel. What the squad has between them the host settles, just below. (And
                // while somebody waits for an answer there is one thing to lay a hand on.)
                interact::interact_system.run_if(playing).run_if(bosses::loud),
                // Collection and the XP grant are the host's; a client animates its
                // streamed loot with netenemy::animate_net_pickups instead. Left ungated
                // this would collect locally and DOUBLE the XP a joiner receives.
                pickups::pickup_update.run_if(net::is_simulating),
                // The clock, boss marks and teleporter belong to the host — a client
                // adopts them from RunSnapMsg instead of running a second, drifting copy.
                director::run_clock.run_if(net::is_simulating).run_if(bosses::loud).run_if(somebody_fights),
                director::levelup_trigger.run_if(bosses::loud),
                // M14: a dev key, not a shipped one (B is also the level-up Banish key)
                bosses::debug_spawn_boss.run_if(net::is_simulating).run_if(dev_mode).run_if(playing),
            )
                .chain()
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        // ------------- what comes of a hand on a thing (`interact`, `guests`): the host
        // resolves it, the same frame a chest's panel closes over it, and each machine deals
        // with its own man's share
        .add_systems(
            Update,
            (interact::resolve_uses.run_if(net::is_simulating), interact::take_deals, interact::take_shares, interact::too_late)
                .chain()
                .after(interact::interact_system)
                .after(ui::panels::chest_panel)
                .before(director::stage_transition)
                .run_if(in_state(AppState::InRun)),
        )
        .add_systems(
            Update,
            (interact::let_go, lunch::unpack, interact::open_hands)
                .chain()
                .after(interact::take_deals)
                .before(director::levelup_trigger)
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        .add_systems(PostUpdate, interact::take_stock.run_if(net::is_simulating).run_if(in_state(AppState::InRun)))
        .add_systems(
            Update,
            (
                // The host computes every astronaut's combo and owns the storm; what they
                // look like runs everywhere, from the replicated/streamed state.
                comet::comet_system.run_if(net::is_simulating),
                comet::comet_presentation,
                events_world::dust_storm_sim.run_if(net::is_simulating),
                events_world::dust_storm_visuals,
            )
                .chain()
                .run_if(bosses::loud)
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        // (behind the curtain, so that the first storm finds its paint mixed)
        .add_systems(Update, events_world::raise_the_dome.run_if(in_state(AppState::InRun)))
        // ------------- §7 items: the host simulates what they DO for every astronaut; every
        // machine draws them (from NetItemVis and the hazard lane's item events)
        .add_systems(
            Update,
            (
                items::item_upkeep.run_if(net::is_simulating),
                items::encirclement_scan,
                items::orbital_yoyo.run_if(net::is_simulating),
                items::comet_tail.run_if(net::is_simulating),
                items::little_black_hole.run_if(net::is_simulating),
                items::orbit_chunks,
                items::trail_patches,
                items::trail_client_drops.run_if(net::is_client),
                items::singularity_update,
            )
                .chain()
                .run_if(bosses::loud)
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        // (a ghost at his shoulder and the glow round him go where he goes, whatever else on the
        // planet has stopped)
        .add_systems(
            Update,
            (items::push_net_item_vis.run_if(net::is_simulating), items::item_visuals)
                .chain()
                .after(items::singularity_update)
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        // ------------- §4 day/night + §8 world gimmicks: the host turns and eats the sun,
        // places The Crawl and primes/bites with the spore caps; a client turns its copy of
        // the sun and masses its streamed Crawl between snapshots; every machine ages the
        // spore cycles (the host's and the hazard lane's alike).
        .add_systems(
            Update,
            (
                daynight::advance_sun.run_if(net::is_simulating),
                daynight::drift_sun.run_if(net::is_client),
                enemies::receive.run_if(net::is_simulating).run_if(somebody_fights),
                gimmicks::crawl_sim.run_if(net::is_simulating).before(enemies::director_spawn),
                gimmicks::crawl_drift.run_if(net::is_client),
                gimmicks::spore_sim.run_if(net::is_simulating).after(enemies::rebuild_hash),
            )
                .chain()
                .run_if(bosses::loud)
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        // (there is no asking a mushroom for silence: whatever was about to go off goes off)
        .add_systems(
            Update,
            gimmicks::spore_clock
                .after(gimmicks::crawl_drift)
                .before(gimmicks::spore_sim)
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        // ...and what they look like, on every machine, from the run's sun and the streamed
        // state (behind a card panel too: the world is still lit)
        .add_systems(
            Update,
            (
                daynight::apply_sky,
                daynight::sky_notices,
                daynight::farside_gems,
                daynight::night_static,
                (gimmicks::paint_spores, gimmicks::spore_visuals.after(gimmicks::spore_clock)),
                gimmicks::crawl_visuals,
            )
                .run_if(in_state(AppState::InRun)),
        )
        .add_systems(
            Update,
            dev_sky
                .run_if(in_state(AppState::InRun))
                .run_if(net::is_simulating)
                .run_if(|| std::env::args().any(|a| a == "--dev")),
        )
        // Item one-shots are presented even behind a card panel: a joiner picking a level-up
        // is still being hunted on the host, and a death-save that fires meanwhile must not
        // expire unread (messages live two updates) — no banner, and no snap of the
        // predicted body to where the host rewound it.
        .add_systems(
            Update,
            items::item_fx_presentation
                .after(items::item_visuals)
                .run_if(in_state(AppState::InRun)),
        )
        .add_systems(
            Update,
            dev_grant_items
                .run_if(in_state(AppState::InRun))
                .run_if(|| dev_flag("--items")),
        )
        // ------------- §11 co-op rules (P18): the host runs the Beacons, friendly physics,
        // drop-ins and the set-pieces for every astronaut; every machine draws them (vitals,
        // the hazard lane's CoopFx, RunSnapMsg)
        .add_systems(
            Update,
            (
                coop::friendly_physics.run_if(net::is_simulating).before(player::player_physics),
                coop::beacon_rescue.run_if(net::is_simulating).after(player::player_physics),
                coop::orbital_drops.run_if(net::is_simulating).after(player::player_physics),
                coop::autopilot_peers
                    .run_if(net::is_simulating)
                    .after(net::apply_remote_input)
                    .before(player::player_input),
                duos::static_cascade.run_if(net::is_simulating),
                duos::duo_payoffs.run_if(net::is_simulating).after(combat::apply_hits),
                coop::autopilot_local
                    .run_if(net::is_networked)
                    .after(player::gather_local_input)
                    .after(net::bot_input)
                    .before(net::send_local_input)
                    .before(player::player_input),
            )
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        .add_systems(
            Update,
            (
                coop::dev_down_peer.run_if(|| dev_flag("--downpeer")),
                coop::dev_split_squad.run_if(|| dev_flag("--splitsquad")),
            )
                .run_if(net::is_simulating)
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        .add_systems(
            Update,
            (
                coop::adopt_drop_in.run_if(net::is_client),
                coop::tumble_pose.after(player::player_physics).after(remote::drive_remote_transforms),
                coop::hide_claimed,
                coop::beacon_flares.after(bits::step),
                // presented behind a card panel too, like the item/tech one-shots
                coop::coop_fx_presentation,
                duos::animate_cascade_belts,
                ui::coop_hud::update_squad_hud,
                ui::coop_hud::update_down_panel,
                ui::coop_hud::update_rescue_line,
            )
                .run_if(in_state(AppState::InRun)),
        )
        // `--dev --warp noon|dusk|night`: the toon look's windowed checks (P36) — every run
        // lands on the night side, so the lit side needs a walk the bot takes minutes over.
        .add_systems(
            Update,
            dev_warp
                .run_if(net::is_simulating)
                .run_if(in_state(AppState::InRun).and(world_live))
                .run_if(|| dev_flag("--warp")),
        )
        // ------------- §4 movement techs: the moves themselves are player_input/physics on
        // every body a machine moves; what they do to the WORLD (a blink, the Slam's
        // shockwave, the slide's plow, the antipode read) is the host's, for every
        // astronaut; every machine draws them (NetTransform, NetItemVis, the hazard lane).
        .add_systems(
            Update,
            (techs::antipode_blink.run_if(net::is_simulating), techs::blink_denied_feedback)
                .chain()
                .after(player::player_input)
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        // After the last reader of the edge intents: every edge lives one frame. Behind a
        // panel too — a joiner's press that lands while the host's run is held is dropped,
        // as its own client drops presses behind its own panels, not fired late on resume.
        .add_systems(
            Update,
            techs::consume_edge_intents
                .after(player::player_input)
                .after(interact::interact_system)
                .after(techs::antipode_blink)
                .after(techs::blink_denied_feedback)
                .run_if(in_state(AppState::InRun)),
        )
        .add_systems(
            Update,
            (
                techs::antipode_scan.run_if(net::is_simulating),
                techs::slam_shockwave.run_if(net::is_simulating).run_if(bosses::loud).after(player::player_physics),
                (techs::slide_plow, parts::cut).run_if(net::is_simulating).run_if(bosses::loud),
                techs::grind_sparks,
                techs::grind_hint,
                techs::animate_tech_fx,
                milo::sync_flashlights,
            )
                .run_if(in_state(AppState::InRun).and(world_live)),
        )
        // Presented behind a card panel too, like the item one-shots: a joiner's blink the
        // host resolves meanwhile must still turn its predicted body.
        .add_systems(
            Update,
            techs::tech_fx_presentation
                .after(techs::slam_shockwave)
                .after(techs::antipode_blink)
                .run_if(in_state(AppState::InRun)),
        )
        .add_systems(
            Update,
            techs::dev_tech_bot
                .after(player::gather_local_input)
                .after(net::bot_input)
                .before(net::send_local_input)
                .before(player::player_input)
                .run_if(in_state(AppState::InRun).and(playing))
                .run_if(|| dev_flag("--techbot")),
        )
        .add_systems(
            Update,
            pickups::gem_merge.run_if(net::is_simulating).run_if(
                in_state(AppState::InRun)
                    .and(world_live)
                    .and(on_timer(Duration::from_secs(1))),
            ),
        )
        // whom he has bonked, and who got him (`met`; what a joiner has is told by `NetPlugin`)
        .init_resource::<met::Untold>()
        .add_systems(
            Update,
            (
                met::count.after(combat::apply_hits).run_if(net::is_simulating),
                met::goes_down.after(combat::apply_player_hits).after(net::adopt_my_vitals),
            )
                .run_if(in_state(AppState::InRun)),
        )
        // ------------- consumers + always-on-in-run
        .add_systems(
            Update,
            (
                combat::apply_hits.run_if(net::is_simulating),
                combat::apply_player_hits.run_if(net::is_simulating),
                // Loot is rolled by the host (it owns run.kills and the luck roll) and
                // reaches clients as PickupEvent spawns.
                pickups::kill_drops.run_if(net::is_simulating),
                // after this frame's jump/slide presses are applied, never before (L3)
                player::player_physics.after(player::player_input),
                milo::refit,
                // Regen, i-frames, shield recharge and powerup decay are all host-owned
                // per-player state. A client adopts its own hp from the replicated
                // PlayerVitals (net::adopt_my_vitals) instead of regenerating locally.
                player::player_upkeep.run_if(net::is_simulating),
                // ...but every machine runs its sheets' powerup and i-frame clocks (M6)
                player::tick_player_timers,
                director::stage_transition.run_if(passage::dark_enough),
                // Host AND client: spawns/pops the miniboss cache from RunState, which a
                // client adopts from RunSnapMsg.
                interact::sync_reward_cache.before(director::stage_transition),
                // ...and the exit teleporter, from RunState too (M3)
                interact::sync_teleporter.before(director::stage_transition),
                // Run-end is the host's call. On a client `all(dead)` is a one-element
                // check over its own sheet and fires while the host plays on.
                director::downed_watch.run_if(net::is_simulating),
                // (a joiner is told: `net::receive_run_over`)
                director::death_watch,
                // what Results banks, kept on RunState: the astronaut is gone by then (H1)
                director::snapshot_local_sheet,
                // and whose world is behind him, in his own save, the moment it is
                director::put_behind.before(director::stage_transition),
            )
                .run_if(in_state(AppState::InRun)),
        )
        // The horde acting: after whatever moved, hit, stunned or streamed a body this frame, its
        // tag is written once, last (behind a card panel too: they are still standing there).
        .add_systems(
            Update,
            (horde::overhear.run_if(net::is_client), (horde::act, horde::marks))
                .chain()
                .after(combat::apply_hits)
                .after(enemies::telegraphs)
                .after(bestiary::bestiary_pose)
                .after(affixes::meteor_leaps)
                .after(netenemy::drive_net_aim_lines)
                .run_if(in_state(AppState::InRun)),
        )
        // Every Milo on screen, in a run or on a menu's stage: after whatever moved the bodies
        // and said a weapon went off, so a swing and its hit are the same frame.
        .add_systems(
            Update,
            milo::animate
                .after(player::player_physics)
                .after(remote::drive_remote_transforms)
                .after(coop::tumble_pose)
                .after(combat::weapon_fire)
                .after(milo::refit)
                .after(suits::dress_mannequin),
        )
        // ------------- in-run UI
        .add_systems(
            Update,
            (
                (ui::hud::update_clock, ui::hud::update_snow),
                ui::hud::update_tally,
                ui::hud::update_vitals,
                ui::hud::update_boss_bar,
                (ui::hud::update_prompt, ui::hud::fill_prompt).chain(),
                ui::hud::hide_mid_hud_under_panels,
                // (a page laid out again is there from its first frame, and in its place)
                ui::hud::keep_panels_clear_of_hud.after(ui::panels::sync_choice_panel).after(ui::panels::chest_panel).after(ui::panels::shop_panel).after(ui::panels::pause_panel),
                (ui::hud::update_dust_overlay, ui::hud::helmet),
                (ui::tray::update_tray, ui::tray::sweep_tray).chain(),
                (ui::chips::update_chips, ui::chips::update_comet_hud, ui::chips::update_antipode_dial, ui::chips::update_assist_hud),
                ui::markers::update_edge_markers,
                tutorial::tutorial_system.run_if(playing).run_if(somebody_fights),
                // (the face on the pause page is there when the page is)
                ui::visor::animate_visors.after(ui::panels::pause_panel),
                ui::panels::sync_choice_panel,
                ui::panels::choice_input,
                ui::panels::chest_panel,
                ui::panels::shop_panel,
                (ui::panels::ask, ui::panels::pause_panel).chain(),
                (ui::panels::show_gifts, ui::table::meanwhile),
            )
                .run_if(in_state(AppState::InRun)),
        )
        .add_systems(PostUpdate, ui::panels::clear_away.before(ui::kit::LastTouch).run_if(in_state(AppState::InRun)))
        // Tome of Nightfall's beam on every astronaut drawn, dark while its F switch is off
        // (presentation: not in headless). After the switch is read, so a toggle lands the
        // same frame. And the lamp on his antenna, which nobody has to switch.
        .add_systems(
            Update,
            (tomes::apply_flashlights.after(milo::sync_flashlights), milo::light_bobbles).run_if(in_state(AppState::InRun)),
        )
        // what he has brought back, on him: told about him, and moved once he has been posed
        .add_systems(Update, milo::gear::sense.before(milo::animate).run_if(in_state(AppState::InRun)))
        .add_systems(PostUpdate, milo::gear::act.after(title::sit).before(TransformSystems::Propagate))
        .add_systems(
            Update,
            (ui::numbers::claim_numbers, ui::numbers::update_numbers).chain(),
        )
        .add_systems(
            PostUpdate,
            (player::camera_rig.run_if(in_state(AppState::InRun)), farewell::direct.run_if(farewell::rolling))
                .chain()
                .before(TransformSystems::Propagate),
        )
        // the run is lost: Milo's own bonk, and the camera's way out to the last picture
        .add_systems(
            Update,
            farewell::begin.after(director::downed_watch).before(director::death_watch).run_if(in_state(AppState::InRun)),
        )
        // ------------- the kill: what a blow looks like, and where the body goes (`orbit`).
        // Every machine: the host's own dead and a joiner's streamed ones arrive as `Gone`.
        .add_systems(
            Update,
            (orbit::fresh_sky, orbit::launch, orbit::fly, orbit::stain, bits::weather, bits::step)
                .chain()
                .after(combat::apply_hits)
                .after(bosses::craterpillar_update)
                .run_if(in_state(AppState::InRun).or(farewell::rolling)),
        )
        // ...and what a weapon looks like once it has left the hand
        .add_systems(
            Update,
            (shots::dress, shots::lightning, shots::follow, shots::beams, shots::fields, shots::halos, shots::theirs, shots::assembly, pickups::loot_size, pickups::loot_light)
                .chain()
                .after(bits::step)
                .after(combat::beam_update)
                .after(arsenal::bell_marks)
                .after(arsenal::animate_fanfare)
                .after(milo::animate)
                .run_if(in_state(AppState::InRun)),
        )
        // ...and what is painted on the ground: where it is going to hurt, who is an elite, what
        // of his is burning down there (`coop::beacon_flares` paints where to stand)
        .add_systems(
            Update,
            (peril::danger.run_if(bosses::loud), peril::elites, peril::friendly)
                .chain()
                .after(bits::step)
                .after(enemies::telegraphs)
                .after(enemies::aim_line_visuals)
                .after(affixes::affix_lift)
                .after(affixes::meteor_leaps)
                .after(bestiary::bestiary_pose)
                .after(items::trail_patches)
                .after(techs::animate_tech_fx)
                .run_if(in_state(AppState::InRun)),
        )
        .add_systems(
            Update,
            (prints::tread, prints::ink)
                .chain()
                .after(bits::step)
                .after(milo::animate)
                .run_if(in_state(AppState::InRun)),
        )
        // the effects face the camera, so they are drawn once it has settled for the frame
        .add_systems(
            PostUpdate,
            bits::paint.after(farewell::direct).after(player::camera_rig).before(bevy::asset::AssetEventSystems),
        )
        // ------------- global
        .add_systems(
            Update,
            (
                player::cursor_control,
                fx::shake_decay,
                fx::hitstop_system,
                fx::phase_time_control,
                // runs after pause_panel so a single ESC closes settings without also resuming
                ui::settings::settings_panel.after(ui::panels::pause_panel).after(settings_need_a_table),
                settings_need_a_table,
                // (somebody may be talking on the title, and over the results)
                ui::radio::update_banners.after(tutorial::tutorial_system),
                ui::settings::apply_ui_scale,
                fx::apply_fx_settings,
                fx::update_screen_flash,
                // The host's (or solo player's) assist options are the run's; a client
                // adopts the host's from RunSnapMsg instead.
                director::sync_assist_options.run_if(net::is_simulating),
            ),
        )
        // UI layout helpers for every screen (§13 UI scale): shrink-to-fit, wheel-scrolled
        // lists and their "scroll for more" hints.
        .add_systems(
            Update,
            (
                ui::fit_panels,
                ui::fit_menus.before(ui::settings::apply_ui_scale),
                ui::wheel_scroll,
                ui::scroll_hints,
            ),
        )
        .run();
    ignition::goodbye();
}

fn setup_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Hdr,
        Bloom {
            intensity: config::BLOOM_INTENSITY,
            prefilter: bevy::post_process::bloom::BloomPrefilter {
                threshold: config::BLOOM_THRESHOLD,
                threshold_softness: config::BLOOM_THRESHOLD_SOFTNESS,
            },
            ..Bloom::NATURAL
        },
        bevy::core_pipeline::tonemapping::Tonemapping::AcesFitted,
        // the toon look: prepasses for the ink, cel shadows, the per-world grade
        toon::camera_bundle(),
        Transform::from_xyz(0.0, 140.0, 220.0).looking_at(Vec3::ZERO, Vec3::Y),
        player::PlayerRig,
    ));
}

/// SETTINGS lie on the pause table or on the title screen. When a host pulls that away from under
/// a joiner (a run that starts, a world that changes, a run that is over), the sheet goes with it:
/// in play he has no mouse to close it with.
fn settings_need_a_table(state: Res<State<AppState>>, phase: Res<run::RunPhase>, mut open: ResMut<ui::settings::SettingsOpen>) {
    if open.0 && *state.get() == AppState::InRun && *phase != run::RunPhase::Paused {
        open.0 = false;
    }
}

/// CLIENT: don't enter the run until the host's seed has arrived.
///
/// The joiner's own RunState still holds a random local seed, so building the world early
/// would place every rock, pot, chest and shrine somewhere the host never put them — and
/// the streamed horde would walk through scenery that isn't there. Waiting is also what
/// keeps `enter_run` a single code path: by the time it runs, the seed is already correct.
fn client_follow_host_run(
    role: Res<net::NetRole>,
    sync: Res<net::RunSync>,
    mine: Res<net::MyPlayerId>,
    state: Res<State<AppState>>,
    run: Res<run::RunState>,
    mut next: ResMut<NextState<AppState>>,
    mut announced: Local<bool>,
) {
    if !matches!(*role, net::NetRole::Client) {
        *announced = false;
        return;
    }
    // The player id too, not just the seed: our astronaut drops at OUR slot's spot around
    // the landing site — the same spot the host seats our server-side body — so the two
    // start in the same place instead of a few metres apart for the whole run.
    if !sync.seeded || mine.0.is_none() {
        if !*announced {
            *announced = true;
            info!("NET waiting for the host's run seed before building the world");
        }
        return;
    }
    // From wherever he is waiting for it: the menu, the tome library, the wardrobe, the results of
    // the last one. His body already stands on the host's planet. (Only whoever is still reading how
    // it went may read on for as long as the others are at the camp: he says himself when he is up,
    // `ui::menus::results_input`.)
    let reads = *state.get() == AppState::Results && run.stage == content::journey::CAMP;
    if *state.get() != AppState::InRun && !reads {
        next.set(AppState::InRun);
    }
}

/// Load the save; a placeholder RunState keeps Res<RunState> alive in menus.
fn boot(mut commands: Commands, mut next: ResMut<NextState<AppState>>) {
    let mut save = save::MetaSave::load();
    // Harness flags for the windowed/co-op tests, mirroring the headless ones: which hero
    // this instance plays (a joiner's own pick is what the host must seat), and which world
    // an --autodrop run lands on.
    let args: Vec<String> = std::env::args().collect();
    let arg = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let hero = content::characters::SuitKind::from_args(&args).unwrap_or(content::characters::SuitKind::Buzz);
    let planet = content::planets::PlanetKind::from_args(&args).or_else(bosses::asked_world).unwrap_or_else(events::home_of_the_forced);
    dev_settings(&mut save, &args);
    let mut run_state = run::RunState::new(hero, planet, &save).put_down(&args);
    commands.insert_resource(ui::menus::Selected::last(&save));
    commands.insert_resource(ui::menus::JoinAddr::last(&save));
    // `--dev --seed N`: the same layout twice, for before/after pictures (as the headless one)
    if let Some(seed) = arg("--seed").and_then(|s| s.parse().ok()).filter(|_| dev_mode()) {
        run_state.run_seed = seed;
    }
    commands.insert_resource(save);
    commands.insert_resource(run_state);
    // Dev/co-op harness: drop straight into a run so two instances can be tested
    // without a human clicking through menus in each window.
    // A client never self-starts: `client_follow_host_run` enters the run once the host's
    // seed lands, so both machines build the same planet.
    let joining = std::env::args().any(|a| a == "--join");
    if std::env::args().any(|a| a == "--autodrop") && !joining {
        next.set(AppState::InRun);
    } else {
        next.set(AppState::MainMenu);
    }
}

/// Test harness (needs `--dev`, CLAUDE.md rule 10) for the §13 settings, so a windowed or
/// two-instance co-op run can exercise them without clicking through the settings panel in
/// every window:
///   `--dev --assist`       density 50%, damage 50%, one more chance
///   `--dev --a11y LIST`    comma list of deut|prot|trit, outline, flash, photo, ui=PCT,
///                          numbers=full|merged|crits|off, numsize=X
///   `--dev --tomes LIST [--tome-rank N]`  slot these tomes (or `all`) at rank N (default
///                          max), as the headless `--tomes` probe does
/// In memory only; the save on disk changes only if the settings panel saves over it (or,
/// for the dev tomes, a finished run banks its Silver).
fn dev_settings(save: &mut save::MetaSave, args: &[String]) {
    if dev_flag("--assist") {
        save.assist = save::AssistOptions { enemy_density: 0.5, enemy_damage: 0.5, revive_token: true };
    }
    if dev_flag("--tomes") {
        let (tomes, rank) = tomes::tomes_from_args();
        let slotted = tomes::save_with(&tomes, rank);
        save.tome_levels.extend(slotted.tome_levels);
        save.tome_loadout = slotted.tome_loadout;
        save.tome_slots = save.tome_slots.max(slotted.tome_slots);
        info!("DEV tomes: {:?} at rank {rank}", save.tome_loadout);
    }
    if !dev_flag("--a11y") {
        return;
    }
    let list = args.iter().position(|a| a == "--a11y").and_then(|i| args.get(i + 1)).cloned().unwrap_or_default();
    let a = &mut save.accessibility;
    for tok in list.split(',') {
        use content::palettes::Palette;
        match tok.split_once('=') {
            Some(("ui", v)) => a.ui_scale = v.parse::<f32>().map(|p| p / 100.0).unwrap_or(1.0),
            Some(("numsize", v)) => a.number_size = v.parse().unwrap_or(1.0),
            Some(("numbers", v)) => {
                a.numbers = match v {
                    "merged" => save::NumberMode::Merged,
                    "crits" => save::NumberMode::CritsOnly,
                    "off" => save::NumberMode::Off,
                    _ => save::NumberMode::Full,
                }
            }
            _ => match tok {
                "deut" => a.palette = Palette::Deuteranopia,
                "prot" => a.palette = Palette::Protanopia,
                "trit" => a.palette = Palette::Tritanopia,
                "outline" => a.high_contrast = true,
                "flash" => a.flash_reduction = true,
                "photo" => a.photosensitive = true,
                _ => {}
            },
        }
    }
    a.ui_scale = a.ui_scale.clamp(config::UI_SCALE_MIN, config::UI_SCALE_MAX);
    a.number_size = a.number_size.clamp(config::NUMBER_SIZE_MIN, config::NUMBER_SIZE_MAX);
    info!("DEV settings: {:?} {:?}", save.accessibility, save.assist);
}

fn enter_run(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut run_state: ResMut<run::RunState>,
    mut save: ResMut<save::MetaSave>,
    mut director_res: ResMut<enemies::Director>,
    mut phase: ResMut<run::RunPhase>,
    mut comet_res: ResMut<comet::Comet>,
    mut game_rng: ResMut<run::GameRng>,
    mut tut: ResMut<tutorial::Tutorial>,
    (role, mut sync, mine, mut kept): (Res<net::NetRole>, ResMut<net::RunSync>, Res<net::MyPlayerId>, ResMut<net::Kept>),
    mut storm: ResMut<events_world::DustStorm>,
    (mut banners, mut note): (MessageWriter<messages::BannerMsg>, ResMut<ui::menus::CoopNote>),
) {
    // a joiner walks into somebody else's run, with the suit he left it in, if he was in it
    let guest = *role == net::NetRole::Client;
    // (and what he set out in is laid out for him the next time, and where to if he picked that)
    let picked = !guest && !run_state.is_daily && !dev_mode() && run_state.stage != content::journey::CAMP;
    save.remember(run_state.character, picked.then(|| run_state.planet()));
    if !role.is_networked() {
        note.clear();
    }
    if guest {
        run_state.joined(&save);
    }
    let back = if guest { kept.hand_back(&run_state, &sync) } else { None };
    let (carried, spent, owed) = back.map_or((None, None, default()), |b| (Some(b.sheet), b.spent, b.owed));
    // (and whatever he was still to pick from)
    commands.insert_resource::<interact::Hands>(owed);
    // (what the Shady Guys have under their coats is meant for him: his luck, his discount)
    let buyer = carried.clone().unwrap_or_else(|| run::PlayerState::new(run_state.character, &save));
    // M20: the host's address, where it will be read — its own HUD, as the run opens
    // (at the camp it hangs on the glass all the time: `camp::porch`)
    if *role == net::NetRole::Host && run_state.stage != content::journey::CAMP {
        banners.write(messages::BannerMsg(format!("HOSTING: TEAMMATES JOIN AT {}", net::local_ip())));
    }
    *comet_res = comet::Comet::default();
    *storm = events_world::DustStorm::default();
    // whatever of the first run's lessons he has not had
    *tut = tutorial::Tutorial::from(&save, run_state.is_daily);
    sync.world_built = true;
    sync.built_for = Some((run_state.run_seed, run_state.stage));
    // A joiner stands in its OWN slot (client_follow_host_run waits for the id), which is
    // where the host seats its server-side body.
    let my_slot = if guest { mine.0.unwrap_or(0) } else { 0 };
    // seed the run's deterministic RNG streams from the run seed + stage
    let stage_seed = run_state.run_seed.wrapping_add(run_state.stage as u64);
    game_rng.reseed(stage_seed);
    let planet = planet::CurrentPlanet::from_kind(run_state.planet());
    let (props, rails) = planet::spawn_stage(&mut commands, &planet, stage_seed);
    let me = player::spawn_player(&mut commands, &mut meshes, &mut materials, &planet, &run_state, &save, my_slot, run_state.character, true, carried);
    interact::spawn_interactables(&mut commands, &planet, &run_state, &buyer, &save, &rails, &props, Vec3::Y);
    // the same world he walked out of: what he had of it he does not get twice
    if let Some(spent) = spent {
        run_state.microwave_used = spent.microwave;
        commands.queue(move |world: &mut World| spent.put_back(me, world));
    }
    commands.insert_resource(props);
    commands.insert_resource(rails);
    commands.insert_resource(planet);
    *director_res = enemies::Director::default();
    *phase = run::RunPhase::Playing;
}

/// `--autopick`: take option 1 of every card panel automatically. Without this a bot-driven
/// client stalls forever on its first level-up (the panel opens and waits for a keypress
/// that never comes), which also freezes the run — so co-op builds can never diverge and
/// build sync is untestable.
fn dev_autopick(
    mut phase: ResMut<run::RunPhase>,
    mut panel: ResMut<run::ChoicePanel>,
    save: Res<save::MetaSave>,
    global: Res<run::RunState>,
    mut chest: ResMut<interact::ChestPanel>,
    mut shop: ResMut<interact::ShopPanel>,
    mut q: Query<(&player::PlayerId, &mut run::PlayerState), With<player::LocalPlayer>>,
    mut uses: MessageWriter<interact::Use>,
) {
    if !matches!(*phase, run::RunPhase::LevelUp | run::RunPhase::Modal) {
        return;
    }
    if let Ok((id, mut ps)) = q.single_mut() {
        // (on errands he takes what he came for)
        if chest.open && dev_flag("--errands") {
            chest.take(*id, &mut ps, &save, global.greed_stacks, &mut uses);
        }
        if !panel.options.is_empty() {
            let opt = panel.options[0].clone();
            ps.apply_upgrade(&opt, &save, global.greed_stacks);
            if panel.is_levelup {
                ps.pending_levelups = ps.pending_levelups.saturating_sub(1);
            }
            panel.options.clear();
        }
    }
    chest.open = false;
    shop.open = false;
    *phase = run::RunPhase::Playing;
}

/// `--stagenow`: host-side dev trigger that advances a stage ~20s in, so the client's
/// world rebuild can be tested without killing a boss and walking to a teleporter first.
fn dev_stage_now(
    time: Res<Time>,
    role: Res<net::NetRole>,
    run: Res<run::RunState>,
    mut pending: ResMut<director::PendingStage>,
    mut fired: Local<f32>,
) {
    if matches!(*role, net::NetRole::Client) || pending.0.is_some() {
        return;
    }
    *fired += time.delta_secs();
    if *fired > 20.0 && run.stage == run.from {
        *fired = -1.0e9; // once
        pending.0 = content::journey::next(run.stage);
        info!("DEV --stagenow: on to the next world");
    }
}

/// `--bossnow`: wind the clock to just before the boss mark so the boss lane can be tested
/// live without waiting out a full stage. Host/solo only — a client adopts the host's clock.
fn dev_fast_boss(
    mut run: ResMut<run::RunState>,
    role: Res<net::NetRole>,
    mut done: Local<bool>,
) {
    if *done || matches!(*role, net::NetRole::Client) {
        return;
    }
    if std::env::args().any(|a| a == "--bossnow") {
        run.timer = content::journey::marks(run.stage).1 + 4.0;
        // ...and the spawn mix with it: a real boss arrives ~8 minutes in, with Beamers,
        // Burrowers and UFOs in the horde. Without this the boss is fought among a
        // minute-one crowd of shamblers, which tests none of the late-game lanes.
        run.elapsed = content::journey::clock(run.stage) - run.timer;
        // ...and the §3 run-time scaling term (run::scaling reads total_elapsed), exactly
        // as the headless --fast-boss and --minibossnow wind it.
        run.total_elapsed = run.total_elapsed.max(run.elapsed);
        // Winding past their marks would fire BOTH minibosses on the next tick as well,
        // burying a level-1 test player under three bosses at once. Mark them done.
        run.minibosses_spawned = [true; 2];
        info!("DEV --bossnow: clock wound to {:.0}s (minibosses skipped)", run.timer);
    }
    *done = true;
}

/// `--dev` sky controls for windowed tests (host/solo), applied once a few seconds in:
/// `--sun <radians>` turns the sun to that phase (π puts the crash site in deep night),
/// `--sunshrink <0..1>` eats that much of the day side, and `--staticsoon` winds the clock
/// to just before The Crawl starts massing (Dark Moon) ahead of The Static.
fn dev_sky(time: Res<Time>, mut run: ResMut<run::RunState>, mut done: Local<bool>) {
    if *done || time.elapsed_secs() < 3.0 {
        return;
    }
    *done = true;
    let args: Vec<String> = std::env::args().collect();
    let num = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).and_then(|s| s.parse::<f32>().ok());
    if let Some(phase) = num("--sun") {
        run.sun_phase = phase.rem_euclid(std::f32::consts::TAU);
        info!("DEV --sun: phase {:.2}", run.sun_phase);
    }
    if let Some(shrink) = num("--sunshrink") {
        run.sun_shrink = shrink.clamp(0.0, 1.0);
        info!("DEV --sunshrink: {:.2}", run.sun_shrink);
    }
    if args.iter().any(|a| a == "--staticsoon") && !run.static_active {
        run.timer = run.timer.min(config::CRAWL_MASS_SECS + 6.0);
        run.boss_spawned = true;
        run.minibosses_spawned = [true; 2];
        info!("DEV --staticsoon: clock wound to {:.0}s (bosses skipped)", run.timer);
    }
}

/// `--dev --levelupnow`: queue three level-ups and 60 Gold on the local astronaut a few
/// seconds in, so the level-up panel's Refresh (free, then paid) / Banish / Skip row can be
/// driven and screenshot in a windowed test without farming gems first.
fn dev_levelup_now(
    time: Res<Time>,
    mut q: Query<&mut run::PlayerState, With<player::LocalPlayer>>,
    mut waited: Local<f32>,
    mut done: Local<bool>,
) {
    if *done {
        return;
    }
    *waited += time.delta_secs();
    if *waited < 3.0 {
        return;
    }
    let Ok(mut ps) = q.single_mut() else { return };
    let target = ps.level + 3;
    while ps.level < target {
        let need = ps.xp_needed - ps.xp;
        ps.xp += need;
        ps.gain_xp(0.0);
    }
    ps.gold += 60;
    *done = true;
    info!("DEV --levelupnow: {} level-ups queued", ps.pending_levelups);
}

/// `--dev --errands`: the test bots go from one thing they can use to the next
/// (`net::Errands`; with `--autopick` they take what the chests hold). They are given the money
/// for it, and nobody dies on the way.
fn dev_errands(role: Res<net::NetRole>, mut q: Query<(&mut run::PlayerState, Has<player::LocalPlayer>)>, mut paid: Local<bool>) {
    for (mut ps, local) in &mut q {
        if role.simulates() && !ps.dead {
            ps.hp = ps.stats.max_hp;
        }
        if local && !std::mem::replace(&mut *paid, true) {
            ps.gold += 400;
        }
    }
}

/// `--dev --doom SECS`: that long after a landing the whole squad is hit for more than anybody
/// has, until it is over.
fn dev_doom(run: Res<run::RunState>, q: Query<(Entity, &run::PlayerState), With<player::Player>>, mut hits: MessageWriter<messages::PlayerHitMsg>, mut next: Local<f32>) {
    let after = std::env::args().skip_while(|a| a != "--doom").nth(1).and_then(|n| n.parse().ok()).unwrap_or(30.0);
    if run.elapsed < after {
        *next = 0.0;
    } else if run.elapsed >= *next {
        *next = run.elapsed + 1.0;
        for (victim, _) in q.iter().filter(|(_, ps)| !ps.dead) {
            hits.write(messages::PlayerHitMsg { victim, amount: 1.0e6, from: Vec3::ZERO, attacker: None, who: None });
        }
    }
}

/// `--dev --again [SECS]`: nobody reads the results here. Ten seconds, and the same run starts over.
fn dev_again(time: Res<Time<Real>>, mut run: ResMut<run::RunState>, save: Res<save::MetaSave>, mut next: ResMut<NextState<AppState>>, mut waited: Local<f32>) {
    let after = std::env::args().skip_while(|a| a != "--again").nth(1).and_then(|n| n.parse().ok()).unwrap_or(10.0);
    *waited += time.delta_secs().min(0.25);
    if *waited > after {
        *waited = 0.0;
        *run = run::RunState::new(run.character, content::journey::stop(run.from).world, &save);
        next.set(AppState::InRun);
        info!("DEV --again: another run");
    }
}

/// `--dev --wayout SECS`: the way out opens that long after a landing, without a boss.
fn dev_wayout(mut run: ResMut<run::RunState>) {
    let after = std::env::args().skip_while(|a| a != "--wayout").nth(1).and_then(|n| n.parse().ok()).unwrap_or(30.0);
    if run.elapsed > after && !run.boss_dead {
        run.boss_spawned = true;
        run.boss_dead = true;
        info!("DEV --wayout: open");
    }
}

/// `--dev --items a,b,…` (or `new` for the fifteen §7 additions): hand the LOCAL astronaut
/// those items at their native grade once it stands, so a windowed or two-instance test can
/// watch them work without farming cards. On a joiner they reach the host through the
/// normal build sync — the path a picked card takes.
fn dev_grant_items(
    save: Res<save::MetaSave>,
    run: Res<run::RunState>,
    mut q: Query<&mut run::PlayerState, With<player::LocalPlayer>>,
    mut done: Local<bool>,
) {
    if *done {
        return;
    }
    let Ok(mut ps) = q.single_mut() else { return };
    let granted = items::grant_items(&mut ps, &items::items_from_args(), &save, run.greed_stacks);
    info!("DEV --items: granted {granted:?}");
    *done = true;
}

/// `--dev --warp noon|dusk|night`: a second in, set the local astronaut down where the sun
/// stands high, just on the lit side of the terminator, or deep in the night, facing away
/// from the sun (lit faces toward the camera; at dusk, the terminator ahead). Host/solo only
/// — a joiner's body is the host's to move.
fn dev_warp(
    time: Res<Time>,
    run_state: Res<run::RunState>,
    mut q: Query<(&mut player::Player, &mut techs::MoveTech), With<player::LocalPlayer>>,
    mut waited: Local<f32>,
    mut done: Local<bool>,
) {
    if *done {
        return;
    }
    *waited += time.delta_secs();
    if *waited < 1.0 {
        return;
    }
    let Ok((mut p, mut tech)) = q.single_mut() else { return };
    let args: Vec<String> = std::env::args().collect();
    let want = args.iter().position(|a| a == "--warp").and_then(|i| args.get(i + 1)).cloned().unwrap_or_default();
    // how high the sun stands over the spot (sun · up)
    let sun_up = match want.as_str() {
        "noon" => 0.85,
        "dusk" => 0.12,
        _ => -0.8,
    };
    // the run's CURRENT sun (P07 turns it), so the warp lands where the light is now
    let sun = daynight::Sun::of(&run_state).toward;
    let across = sphere::tangent_frame(sun).0;
    let dir = (sun * sun_up + across * (1.0 - sun_up * sun_up).sqrt()).normalize();
    tech.cancel_moves();
    p.dir = dir;
    p.vel_t = Vec3::ZERO;
    p.vel_r = 0.0;
    p.height = 0.0;
    p.facing = (dir * sun.dot(dir) - sun).normalize_or_zero();
    *done = true;
    info!("DEV --warp {want}: sun·up {sun_up:.2}");
}

/// `--dev --give deathray,comettail`: hand the local astronaut these weapons and items (names as
/// the game prints them, lower case, no spaces) a couple of seconds in, so a windowed test can
/// look at a late-game weapon's visuals — e.g. under photosensitivity mode — without
/// playing to its evolution.
fn dev_give_weapons(
    time: Res<Time>,
    save: Res<save::MetaSave>,
    global: Res<run::RunState>,
    mut q: Query<&mut run::PlayerState, With<player::LocalPlayer>>,
    mut waited: Local<f32>,
    mut done: Local<bool>,
) {
    if *done {
        return;
    }
    *waited += time.delta_secs();
    if *waited < 2.0 {
        return;
    }
    let Ok(mut ps) = q.single_mut() else { return };
    let args: Vec<String> = std::env::args().collect();
    let list = args.iter().position(|a| a == "--give").and_then(|i| args.get(i + 1)).cloned().unwrap_or_default();
    for want in list.split(',') {
        if let Some(item) = content::items::ItemKind::ALL.into_iter().find(|k| content::typed(k.def().name) == content::typed(want)) {
            ps.apply_upgrade(&run::UpgradeOption::NewItem(item, item.def().rarity), &save, global.greed_stacks);
            info!("DEV --give: {}", item.def().name);
            continue;
        }
        let Some(kind) = content::weapons::WeaponKind::named(want) else {
            warn!("DEV --give: no weapon or item called {want:?}");
            continue;
        };
        if !ps.weapons.iter().any(|w| w.kind == kind) {
            ps.weapons.push(run::WeaponInstance { kind, level: 1, cd: 0.0 });
            info!("DEV --give: {}", kind.def().name);
        }
    }
    *done = true;
}

/// DEV `--evolvenow`: 6 s into the run, evolve the local astronaut's newest weapon that has
/// an evolution, through the real `apply_upgrade` (a joiner's reaches the host in its build
/// heartbeat) — to watch the §12 fanfare without playing a weapon to level 7.
fn dev_evolve_now(
    time: Res<Time>,
    save: Res<save::MetaSave>,
    global: Res<run::RunState>,
    mut q: Query<&mut run::PlayerState, With<player::LocalPlayer>>,
    mut waited: Local<f32>,
    mut done: Local<bool>,
) {
    if *done {
        return;
    }
    *waited += time.delta_secs();
    if *waited < 6.0 {
        return;
    }
    let Ok(mut ps) = q.single_mut() else { return };
    *done = true;
    // the newest evolvable weapon (a `--give` one before the hero's own)
    let Some(base) = ps.weapons.iter().rev().map(|w| w.kind).find(|w| w.def().evolves_to.is_some()) else { return };
    if ps.apply_upgrade(&run::UpgradeOption::Evolve(base), &save, global.greed_stacks) {
        // (not counted toward the Evolve quest: a dev key must not bank progress)
        info!("DEV --evolvenow: {} evolved", base.def().name);
    }
}

/// Close any leftover modal state when leaving a run.
fn clear_panels(
    mut panel: ResMut<run::ChoicePanel>,
    mut chest: ResMut<interact::ChestPanel>,
    mut shop: ResMut<interact::ShopPanel>,
    mut prompt: ResMut<interact::InteractPrompt>,
    mut banners: ResMut<ui::hud::BannerQueue>,
    (mut hands, mut ledger): (ResMut<interact::Hands>, ResMut<interact::Ledger>),
) {
    *hands = default();
    *ledger = default();
    panel.options.clear();
    chest.open = false;
    shop.open = false;
    prompt.0 = None;
    banners.clear();
}
