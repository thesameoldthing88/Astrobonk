//! THE VISIT (`--dev --visit title,tank,wardrobe:buzz,where,tomes,quests,settings,join,lost,won
//! [--photo-out PREFIX]`): the tour's other half. Walks round the front of house, one screen
//! after another, photographs each and quits. `name/3` stays three seconds, `name:arg` says
//! which (`dark/3`: the curtain shut, for as long). To add a stop, add a line to [`pose`].
//! With `--reel` every stop is filmed instead (`reel.rs`).
//!
//! Dev-only, presentation only: not registered in `headless.rs`.

use super::menus::{About, CoopNote, JoinAddr, JoinOpen, MenuTab};
use crate::AppState;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};

pub struct VisitPlugin;

impl Plugin for VisitPlugin {
    fn build(&self, app: &mut App) {
        if crate::dev_flag("--visit") {
            app.insert_resource(Visit::from_args()).add_systems(PreUpdate, walk);
            super::reel::load(app);
        }
    }
}

#[derive(Resource)]
struct Visit {
    stops: Vec<String>,
    out: String,
    at: usize,
    here: f32,
    frames: u32,
    posed: bool,
    shot: bool,
}

/// Long enough for everything to have arrived.
const STAY: f32 = 1.4;

/// What a stop has put up for itself.
#[derive(Component)]
struct Prop;

impl Visit {
    fn from_args() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let arg = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
        Self {
            stops: arg("--visit").unwrap_or_default().split(',').map(String::from).collect(),
            out: arg("--photo-out").unwrap_or_else(|| format!("{}/visit", std::env::var("APPDATA").unwrap_or_else(|_| ".".into()))),
            at: 0,
            here: 0.0,
            frames: 0,
            posed: false,
            shot: false,
        }
    }
}

fn walk(world: &mut World) {
    let v = world.resource::<Visit>();
    let dark = v.posed && v.stops.get(v.at).is_some_and(|s| s.starts_with("dark") || s.starts_with("shot"));
    let filming = world.contains_resource::<super::reel::Reel>();
    let curtain = world.resource::<crate::curtain::Curtain>();
    if dark {
        // (it would open at once: there is nothing left to wait for)
        world.resource_mut::<crate::curtain::Curtain>().slam();
    } else if if filming { curtain.is_dark() } else { !curtain.is_gone() } {
        return;
    }
    if !filming {
        // (software rendering makes a frame of half a second: let things settle in a few)
        world.resource_mut::<super::kit::Feel>().step = 0.2;
    }
    let dt = world.resource::<Time<Real>>().delta_secs().min(0.25);
    let (stop, posed) = {
        let mut v = world.resource_mut::<Visit>();
        v.here += dt;
        v.frames += 1;
        let Some(stop) = v.stops.get(v.at).cloned() else {
            if v.here > 0.5 {
                world.write_message(AppExit::Success);
            }
            return;
        };
        (stop, std::mem::replace(&mut v.posed, true))
    };
    let (stop, stay) = match stop.split_once('/') {
        Some((n, s)) => (n.to_string(), s.parse().unwrap_or(STAY)),
        None => (stop, STAY),
    };
    let (name, arg) = match stop.split_once(':') {
        Some((n, a)) => (n.to_string(), a.to_string()),
        None => (stop, String::new()),
    };
    if !posed {
        for e in world.query_filtered::<Entity, With<Prop>>().iter(world).collect::<Vec<_>>() {
            world.despawn(e);
        }
        info!("VISIT {name} {arg}");
        pose(world, &name, &arg);
    }
    super::reel::roll(world);
    let mut v = world.resource_mut::<Visit>();
    if filming {
        if v.here >= stay {
            v.at += 1;
            (v.here, v.frames, v.posed) = (0.0, 0, false);
        }
    } else if v.here >= stay && v.frames >= 5 && !v.shot {
        v.shot = true;
        let file = format!("{}-{:02}-{}{}.png", v.out, v.at + 1, name, if arg.is_empty() { arg } else { format!("-{arg}") });
        (v.here, v.frames) = (stay, 0);
        world.commands().spawn(Screenshot::primary_window()).observe(save_to_disk(file));
    } else if v.shot && v.frames >= 2 {
        v.at += 1;
        (v.here, v.frames, v.posed, v.shot) = (0.0, 0, false, false);
    }
}

fn go(world: &mut World, state: AppState) {
    if *world.resource::<State<AppState>>().get() != state {
        world.resource_mut::<NextState<AppState>>().set(state);
    }
}

/// For a page that is laid out once, when he comes in: out again first, if he is standing in it.
fn anew(world: &mut World, state: AppState) {
    if *world.resource::<State<AppState>>().get() == state {
        go(world, if state == AppState::Tomes { AppState::PlanetSelect } else { AppState::Tomes });
        let _ = world.try_run_schedule(StateTransition);
    }
    go(world, state);
}

pub fn pose(world: &mut World, name: &str, arg: &str) {
    world.resource_mut::<super::peel::Peel>().hold(None);
    // `title:guest`, `wardrobe:guest`, `results:guest`: as a friend sees them who has joined
    *world.resource_mut::<crate::net::NetRole>() = if arg == "guest" { crate::net::NetRole::Client } else { crate::net::NetRole::Solo };
    if name != "title" {
        world.resource_mut::<JoinOpen>().0 = false;
        world.resource_mut::<super::settings::SettingsOpen>().0 = false;
    }
    match name {
        // (`title:away`: as somebody sees it who has been to the end of the road)
        "title" => {
            if arg == "away" {
                let c = &mut world.resource_mut::<crate::save::MetaSave>().counters;
                c.runs_started = c.runs_started.max(12);
                for (w, _) in crate::content::journey::fights() {
                    c.beaten.insert(w, 1);
                }
                anew(world, AppState::MainMenu);
            }
            go(world, AppState::MainMenu);
            *world.resource_mut::<MenuTab>() = if arg == "quests" { MenuTab::Quests } else { MenuTab::None };
            world.resource_mut::<JoinOpen>().0 = arg.starts_with("join");
            // `title:slip` is what a host reads out who has a VPN and not the usual port, and
            // `title:joinport` his friend, typing
            let far = "192.168.100.123:50112";
            let words = match arg {
                "slip" => format!("{far}  or  10.8.0.2:50112  or  172.17.0.1:50112\n{}", crate::net::hosting_note(50112).lines().skip(1).collect::<Vec<_>>().join("\n")),
                _ => String::new(),
            };
            world.resource_mut::<CoopNote>().say(About::Session, words);
            if arg == "joinport" {
                world.resource_mut::<JoinAddr>().0 = far.into();
            }
            world.resource_mut::<super::settings::SettingsOpen>().0 = arg == "settings";
            crate::title::ask(world, arg);
        }
        // `wardrobe:buzz`, `wardrobe:locked`, `wardrobe:all` with everything found, and
        // `wardrobe:daily` on the way to today's rock
        "wardrobe" => {
            use crate::content::characters::SuitKind;
            world.resource_mut::<super::menus::Selected>().daily = arg == "daily";
            if arg == "all" {
                world.resource_mut::<crate::save::MetaSave>().unlocked_suits = SuitKind::ALL.into_iter().collect();
            }
            anew(world, AppState::CharSelect);
            let _ = world.try_run_schedule(StateTransition);
            let save = world.resource::<crate::save::MetaSave>();
            let locked = SuitKind::ALL.into_iter().find(|k| arg == "locked" && !save.unlocked_suits.contains(k));
            let suit = SuitKind::from_name(arg).or(locked).unwrap_or(SuitKind::Buzz);
            let unlocked = save.unlocked_suits.contains(&suit);
            world.insert_resource(crate::suits::WardrobeFocus { suit, unlocked });
        }
        // `where`, `where:mars` with everything before that behind him, `where:all`
        "where" => {
            use crate::content::{journey, planets::PlanetKind};
            let to = PlanetKind::called(arg);
            let done = journey::fights().map(|(w, _)| w).take_while(|w| arg == "all" || to.is_some_and(|t| t != *w));
            for w in done {
                world.resource_mut::<crate::save::MetaSave>().counters.beaten.insert(w, 1);
            }
            anew(world, AppState::PlanetSelect);
        }
        // `settings:vision`: open at that page
        "settings" => {
            use super::settings::{SettingsOpen, SettingsRoot, SettingsTab};
            go(world, AppState::MainMenu);
            for e in world.query_filtered::<Entity, With<SettingsRoot>>().iter(world).collect::<Vec<_>>() {
                world.despawn(e);
            }
            *world.resource_mut::<SettingsTab>() = SettingsTab::ALL.into_iter().find(|t| t.label().eq_ignore_ascii_case(arg)).unwrap_or_default();
            world.resource_mut::<SettingsOpen>().0 = true;
        }
        // `tomes:some`: well read
        "tomes" => {
            if arg == "some" {
                use crate::content::tomes::TomeKind;
                let mut save = world.resource_mut::<crate::save::MetaSave>();
                save.silver = 1_000_000;
                for (i, t) in TomeKind::ALL.into_iter().enumerate() {
                    for _ in 0..[4, 1, 0, 10, 2, 0, 7, 0, 1, 3][i % 10] {
                        save.buy_tome(t);
                    }
                }
                for t in [0, 3, 6] {
                    save.toggle_tome(TomeKind::ALL[t]);
                }
                save.silver = 742;
            }
            go(world, AppState::Tomes);
        }
        // `results:won`, `results:lost`, `results:early`, with no world behind them and so no
        // picture; `results:gone` as a joiner sees it whose host has left, `results:suits` with
        // two of them and more quests than there is room for
        "results" => {
            use crate::run::{FinalSheet, RunResult, RunState};
            // (out of the last ones first: whoever leaves them closes the book on that run)
            if *world.resource::<State<AppState>>().get() == AppState::Results {
                go(world, AppState::Tomes);
                let _ = world.try_run_schedule(StateTransition);
            }
            let mut run = world.resource_mut::<RunState>();
            (run.kills, run.total_elapsed, run.boss_kills, run.silver_run, run.gold_collected) = (1204, 581.0, 1, 31, 2310);
            run.final_sheet = FinalSheet { level: 17, gold: 386, ..default() };
            run.result = Some(match arg {
                "won" | "suits" => RunResult::Victory,
                "early" | "gone" => RunResult::Abandoned,
                _ => RunResult::Death,
            });
            if arg == "gone" {
                world.resource_mut::<CoopNote>().say(About::Parted, "Lost connection to the host.");
            }
            if arg == "suits" {
                let c = &mut world.resource_mut::<crate::save::MetaSave>().counters;
                (c.kills, c.pots, c.chests, c.gold) = (9_000, 50, 10, 5_000);
                (c.chimp_freed, c.static_secs_best) = (true, 130.0);
            }
            go(world, AppState::Results);
        }
        // `camp`, and what is laid over it: `camp:wardrobe`, `camp:tomes`, `camp:where` (with
        // `camp:where:all` everything behind him); and what he does there: `camp:chair`,
        // `camp:picture:2`, `camp:dummy`, `camp:door`
        "camp" => {
            use crate::camp::page::Over;
            use crate::content::{journey, planets::PlanetKind};
            let (page, more) = arg.split_once(':').unwrap_or((arg, ""));
            if more == "all" {
                for (w, _) in journey::fights() {
                    world.resource_mut::<crate::save::MetaSave>().counters.beaten.insert(w, 1);
                }
            }
            if *world.resource::<State<AppState>>().get() != AppState::InRun {
                let suit = world.resource::<super::menus::Selected>().character;
                let run = crate::run::RunState::new(suit, PlanetKind::Camp, world.resource::<crate::save::MetaSave>());
                world.insert_resource(run);
                go(world, AppState::InRun);
            }
            world.resource_mut::<NextState<Over>>().set(match page {
                "wardrobe" => Over::Wardrobe,
                "tomes" => Over::Shelf,
                "where" => Over::Chart,
                _ => Over::Nothing,
            });
            world.insert_resource(crate::camp::Asked { of: page.into(), nth: more.parse().unwrap_or(0) });
        }
        // `down:2.3`: on the way from the stars to behind his back, so many seconds, and no further
        "down" => {
            go(world, AppState::MainMenu);
            let _ = world.try_run_schedule(StateTransition);
            let suit = world.resource::<super::menus::Selected>().character;
            let run = crate::run::RunState::new(suit, crate::content::planets::PlanetKind::Camp, world.resource::<crate::save::MetaSave>());
            world.insert_resource(run);
            world.resource_mut::<crate::title::Flight>().hold(arg.parse().unwrap_or(0.0));
        }
        // the curtain shut, and who walks about in front of it (`dark.rs`)
        "dark" => {}
        // what is on the television between two worlds (`turtle::shots`): `shot:moon` after the
        // Moon's door, `shot:moon:3` the third time he goes through it, `shot:moon:3@2.5` as it is
        // after so many seconds, and no further
        "shot" => {
            use crate::content::journey;
            use crate::content::planets::PlanetKind;
            // (nobody sees the moon behind this, and it takes its time to draw)
            go(world, AppState::Tomes);
            let (arg, held) = arg.split_once('@').map_or((arg, None), |(a, s)| (a, s.parse::<f32>().ok()));
            let (world_of, times) = arg.split_once(':').unwrap_or((arg, "1"));
            let door = PlanetKind::ALL.into_iter().find(|k| k.flag().starts_with(world_of)).map_or(0, journey::place).min(4);
            {
                let c = &mut world.resource_mut::<crate::save::MetaSave>().counters;
                for w in journey::STOPS[..=door].iter().map(|s| s.world) {
                    c.beaten.insert(w, 1);
                    c.doors.insert(w, 1);
                }
                c.doors.insert(journey::stop(door).world, times.parse().unwrap_or(1));
            }
            world.resource_mut::<crate::run::RunState>().between = Some(crate::passage::Between { door: door as u8, to: door as u8 + 1, t: 0.0, shot: crate::passage::shot_secs(door) });
            crate::turtle::air::hold(world, held);
        }
        // `peel:0.5`: half way to the wardrobe
        "peel" => world.resource_mut::<super::peel::Peel>().hold(Some((arg.parse().unwrap_or(1.0), AppState::CharSelect))),
        // his own picture as large as it goes, and the set it is shown on at two sizes.
        // `tank:12` is twelve seconds later than the last
        "tank" => {
            if world.query::<&crate::turtle::tube::Tube>().iter(world).next().is_none() {
                let _ = world.run_system_cached(tank_sheet);
                world.flush();
                let _ = world.run_schedule(Update);
            }
            crate::turtle::skip(world, arg.parse().unwrap_or(0.0));
            let _ = world.run_system_cached(tank_sheet);
        }
        "turtle" => {
            for mut v in world.query_filtered::<&mut Visibility, With<super::menus::MenuRoot>>().iter_mut(world) {
                *v = Visibility::Hidden;
            }
            let _ = world.run_system_cached(model_sheet);
        }
        other => warn!("--visit: no stop called '{other}'"),
    }
}

fn tank_sheet(mut commands: Commands, kit: Res<super::kit::Kit>, cabinet: Res<crate::turtle::tube::Cabinet>, tank: Res<crate::turtle::TankCam>) {
    commands
        .spawn((Prop, Node { width: Val::Percent(100.0), height: Val::Percent(100.0), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceEvenly, ..default() }, BackgroundColor(super::kit::hex(0x2A2A55)), GlobalZIndex(800)))
        .with_children(|p| {
            p.spawn((Node { width: Val::Px(620.0), height: Val::Px(465.0), ..default() }, ImageNode::new(tank.picture.clone())));
            p.spawn(super::kit::column(10.0)).with_children(|p| {
                crate::turtle::tube::television(p, &kit, &cabinet, 330.0, 0.55);
                p.spawn(super::kit::row(14.0)).with_children(|p| {
                    crate::turtle::tube::television(p, &kit, &cabinet, 170.0, 0.15);
                    crate::turtle::tube::television(p, &kit, &cabinet, 170.0, 1.0);
                });
            });
        });
}

/// Him from six sides, in a plain light.
fn model_sheet(mut commands: Commands, art: Res<crate::turtle::Art>) {
    use crate::sets::{lumens, OnSet, OwnLook};
    use bevy::camera::visibility::RenderLayers;
    const LAYER: usize = 30;
    let here = Vec3::new(400.0, -2000.0, 0.0);
    let on = RenderLayers::layer(LAYER);
    let root = commands.spawn((Prop, OnSet(LAYER), Transform::from_translation(here), Visibility::default())).id();
    for (i, yaw) in [0.0f32, 40.0, 90.0, 180.0, -65.0, 15.0].into_iter().enumerate() {
        let at = Vec3::new((i % 3) as f32 * 2.3 - 2.3, 0.0, (i / 3) as f32 * 2.6 - 1.3);
        let him = art.turtle(&mut commands, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw.to_radians())), i as u32 + 1);
        commands.entity(root).add_child(him);
        commands.entity(him).entry::<crate::turtle::Turtle>().and_modify(move |mut t| match i {
            4 => (t.look, t.reach) = (Vec2::new(0.7, 0.3), 0.8),
            5 => (t.look, t.reach, t.lids) = (Vec2::new(-0.1, -0.3), -0.6, [0.1, 0.5]),
            _ => {}
        });
    }
    let look = OwnLook { saturation: 1.1, exposure: 0.0, ink: Color::srgb(0.045, 0.05, 0.14), px: 1.6, fade: (90.0, 120.0), rim: None };
    let (eye, aim) = (Vec3::new(0.0, 3.4, 8.2), Vec3::new(0.0, 0.42, 0.1));
    commands.entity(root).with_children(|p| {
        p.spawn((
            Camera3d::default(),
            Camera { order: 90, clear_color: ClearColorConfig::Custom(Color::srgb(0.42, 0.55, 0.62)), ..default() },
            bevy::render::view::Hdr,
            bevy::core_pipeline::tonemapping::Tonemapping::AcesFitted,
            Projection::from(PerspectiveProjection { fov: 30f32.to_radians(), ..default() }),
            crate::toon::camera_bundle(),
            on.clone(),
            AmbientLight { color: Color::srgb(0.75, 0.82, 1.0), brightness: 1500.0, ..default() },
            look,
            Transform::from_translation(eye).looking_at(aim, Vec3::Y),
        ));
        let bulb = Vec3::new(-5.0, 9.0, 7.0);
        p.spawn((
            SpotLight { color: Color::srgb(1.0, 0.95, 0.86), intensity: lumens(7000.0, bulb.length()), range: 60.0, radius: 0.0, inner_angle: 0.5, outer_angle: 0.6, shadows_enabled: true, ..default() },
            on.clone(),
            Transform::from_translation(bulb).looking_at(Vec3::ZERO, Vec3::Y),
        ));
    });
}
