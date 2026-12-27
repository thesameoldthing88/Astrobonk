//! THE TOUR (`--autodrop --dev --tour full,low,static,cards,pause [--photo-out PREFIX]`): puts a
//! live run into one state after another, photographs each and quits, so that every screen can
//! be looked at in one short run instead of being waited for. Nothing here fakes a screen: it
//! sets the same resources play sets (an open chest is `ChestPanel::open`), and the real systems
//! do the rest. To add a stop, add a line to [`pose`]. `lost`, `won` and `abandoned` end the run
//! and photograph the results: one of them, and last. With `--reel` every stop is filmed instead
//! (`reel.rs`).
//!
//! `--dev --uistats` counts instead: how many texts and nodes were written since the last frame,
//! averaged and logged every five seconds, with the worst offender by name. A screen where
//! nothing is happening should say nought. It also names any words that have lost their page.
//!
//! Dev-only, presentation only: not registered in `headless.rs`.

use crate::content::characters::AstronautKind;
use crate::content::items::ItemKind;
use crate::content::weapons::WeaponKind;
use crate::content::Rarity;
use crate::interact::{ChestPanel, InteractKind, Interactable, ShopPanel};
use crate::messages::{BannerMsg, NumKind, NumberMsg, PlayerHitMsg};
use crate::net::{hero_code, NetHero, PlayerVitals, VITALS_CLAIMED};
use crate::player::{LocalPlayer, Player, PlayerId};
use crate::run::{ChoicePanel, PlayerState, PowerupKind, RunPhase, RunState, UpgradeOption, WeaponInstance};
use crate::save::MetaSave;
use crate::AppState;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};

pub struct TourPlugin;

impl Plugin for TourPlugin {
    fn build(&self, app: &mut App) {
        if crate::dev_flag("--tour") {
            // (the last stop may be the end of the run)
            app.insert_resource(Tour::from_args()).add_systems(PreUpdate, walk.run_if(in_state(AppState::InRun).or(in_state(AppState::Results)))).add_systems(
                Update,
                tail.after(crate::comet::comet_presentation).before(super::chips::update_comet_hud).run_if(in_state(AppState::InRun)),
            );
            super::reel::load(app);
        }
        if crate::dev_flag("--uistats") {
            app.add_systems(PostUpdate, count_writes.after(bevy::ui::UiSystems::Layout));
        }
    }
}

#[derive(Resource)]
struct Tour {
    stops: Vec<String>,
    out: String,
    at: usize,
    /// Seconds at this stop; negative before the first, while the run settles.
    here: f32,
    frames: u32,
    posed: bool,
    shot: bool,
    /// How long this frame was.
    dt: f32,
}

/// Long enough for everything to have arrived.
const STAY: f32 = 1.2;

impl Tour {
    fn from_args() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let arg = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
        Self {
            stops: arg("--tour").unwrap_or_default().split(',').map(String::from).collect(),
            out: arg("--photo-out").unwrap_or_else(|| format!("{}/tour", std::env::var("APPDATA").unwrap_or_else(|_| ".".into()))),
            at: 0,
            here: -1.2,
            frames: 0,
            posed: false,
            shot: false,
            dt: 0.0,
        }
    }
}

fn walk(world: &mut World) {
    if !world.resource::<crate::curtain::Curtain>().is_gone() {
        return;
    }
    let filming = world.contains_resource::<super::reel::Reel>();
    if !filming {
        // (software rendering makes a frame of a fifth of a second: let things settle in a few)
        world.resource_mut::<super::kit::Feel>().step = 0.2;
    }
    let dt = world.resource::<Time<Real>>().delta_secs().min(0.2);
    let (name, posed) = {
        let mut t = world.resource_mut::<Tour>();
        t.here += dt;
        t.dt = dt;
        t.frames += 1;
        if t.here < 0.0 {
            return;
        }
        let Some(name) = t.stops.get(t.at).cloned() else {
            if t.here > 0.5 {
                world.write_message(AppExit::Success);
            }
            return;
        };
        // (whatever was up at the last stop comes down first: two chests in a row were one chest)
        if !t.posed && t.at > 0 && t.frames < 3 {
            t.here = 0.0;
            clear(world);
            return;
        }
        (name, std::mem::replace(&mut t.posed, true))
    };
    // `name:2.5` stays longer
    let (name, stay) = match name.split_once(':') {
        Some((n, s)) => (n.to_string(), s.parse().unwrap_or(STAY)),
        None => (name, STAY),
    };
    if !posed {
        clear(world);
        info!("TOUR at {name}");
    }
    if matches!(name.as_str(), "lost" | "won" | "abandoned") && *world.resource::<State<AppState>>().get() == AppState::InRun {
        // (its page comes when the farewell has been said)
        let mut t = world.resource_mut::<Tour>();
        (t.here, t.frames) = (0.0, 0);
    }
    pose(world, &name, !posed);
    super::reel::roll(world);
    let mut t = world.resource_mut::<Tour>();
    if filming {
        if t.here >= stay {
            t.at += 1;
            (t.here, t.frames, t.posed) = (0.0, 0, false);
        }
    } else if t.here >= stay && t.frames >= 6 && !t.shot {
        t.shot = true;
        let file = format!("{}-{:02}-{}.png", t.out, t.at + 1, name);
        info!("TOUR {name} -> {file}");
        world.commands().spawn(Screenshot::primary_window()).observe(save_to_disk(file));
        let mut t = world.resource_mut::<Tour>();
        (t.here, t.frames) = (stay, 0);
    } else if t.shot && t.frames >= 2 {
        t.at += 1;
        (t.here, t.frames, t.posed, t.shot) = (0.0, 0, false, false);
    }
}

/// A comet takes a crowd and some running to earn. The meter reads one resource, which is
/// filled from the wire every frame, so it is filled again behind that.
fn tail(tour: Res<Tour>, mut comet: ResMut<crate::comet::Comet>) {
    let stop = tour.stops.get(tour.at).map(|s| s.split(':').next().unwrap_or(""));
    match stop {
        Some("comet") => (comet.active, comet.count, comet.progress, comet.flash) = (true, 34, 0.72, 0.0),
        Some("payout") => (comet.active, comet.flash) = (false, 1.0),
        _ => {}
    }
}

/// What has been written since the last frame: the layouts a second of play costs. And whether any
/// words have lost their page: they would lie in the top left corner until somebody quits.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn count_writes(
    time: Res<Time<Real>>,
    texts: Query<&Text, Changed<Text>>,
    spans: Query<(), Changed<TextSpan>>,
    fonts: Query<(), Changed<TextFont>>,
    nodes: Query<(Entity, Option<&Children>), Changed<Node>>,
    names: Query<&Text>,
    astray: Query<&Text, Without<ChildOf>>,
    mut seen: Local<(f32, [u32; 5], std::collections::HashMap<String, u32>)>,
) {
    let (clock, sums, who) = &mut *seen;
    *clock += time.delta_secs();
    let busy = !texts.is_empty() || !nodes.is_empty() || !spans.is_empty();
    for (sum, n) in sums.iter_mut().zip([1, texts.iter().count() as u32, spans.iter().count() as u32, fonts.iter().count() as u32, nodes.iter().count() as u32]) {
        *sum += n;
    }
    if busy {
        for t in &texts {
            *who.entry(format!("text {:?}", t.0.chars().filter(|c| !c.is_ascii_digit()).take(24).collect::<String>())).or_default() += 1;
        }
        for (e, kids) in &nodes {
            let label = names.get(e).ok().or_else(|| kids.iter().flat_map(|k| k.iter()).find_map(|k| names.get(k).ok())).map(|t| t.0.chars().filter(|c| !c.is_ascii_digit()).take(24).collect::<String>()).unwrap_or_default();
            *who.entry(format!("node {label:?}")).or_default() += 1;
        }
    }
    if *clock > 5.0 {
        let f = sums[0].max(1) as f32;
        let mut top: Vec<_> = who.drain().collect();
        top.sort_by(|a, b| b.1.cmp(&a.1));
        let top: Vec<String> = top.iter().take(5).map(|(w, n)| format!("{w} x{n}")).collect();
        info!("UISTATS {} frames, a frame: texts {:.2} spans {:.2} fonts {:.2} nodes {:.2} | {}", sums[0], sums[1] as f32 / f, sums[2] as f32 / f, sums[3] as f32 / f, sums[4] as f32 / f, top.join(", "));
        (*clock, *sums) = (0.0, [0; 5]);
        if !astray.is_empty() {
            warn!("UISTATS words without a page: {:?}", astray.iter().map(|t| &t.0).collect::<Vec<_>>());
        }
    }
}

fn with_me(world: &mut World, f: impl FnOnce(&mut PlayerState)) {
    let mut q = world.query_filtered::<&mut PlayerState, With<LocalPlayer>>();
    if let Ok(mut ps) = q.single_mut(world) {
        f(&mut ps);
    }
}

/// Back to plain running about.
pub fn clear(world: &mut World) {
    world.resource_mut::<ChoicePanel>().options.clear();
    world.resource_mut::<ChestPanel>().open = false;
    world.resource_mut::<ShopPanel>().open = false;
    *world.resource_mut::<RunPhase>() = RunPhase::Playing;
    world.resource_mut::<RunState>().result = None;
    with_me(world, |ps| (ps.dead, ps.claimed, ps.static_meter, ps.revive) = (false, false, 0.0, 0.0));
    let mates: Vec<Entity> = world.query_filtered::<Entity, With<Cardboard>>().iter(world).collect();
    for e in mates {
        world.despawn(e);
    }
}

/// He gets no further and no worse while somebody looks at his glass: a hand of cards over it would be
/// another picture.
pub fn hold(world: &mut World) {
    if *world.resource::<RunPhase>() != RunPhase::Playing {
        clear(world);
    }
    with_me(world, |ps| (ps.xp, ps.hp, ps.dead) = (0.0, ps.stats.max_hp, false));
}

/// A teammate who is only there to be drawn.
#[derive(Component)]
struct Cardboard;

/// A long, lucky run's worth of stuff.
fn kit_out(world: &mut World) {
    let save = world.resource::<MetaSave>().clone();
    {
        let mut run = world.resource_mut::<RunState>();
        (run.kills, run.silver_run) = (2318, 214);
    }
    with_me(world, |ps| {
        ps.weapons = [(WeaponKind::Wrench, 7), (WeaponKind::DeathRay, 1), (WeaponKind::Kunai, 4), (WeaponKind::Tesla, 2)].map(|(kind, level)| WeaponInstance { kind, level, cd: 0.4 }).to_vec();
        ps.items.clear();
        for (k, n, g) in [
            (ItemKind::SpaceBorgar, 3, Rarity::Common),
            (ItemKind::MoonCheese, 2, Rarity::Rare),
            (ItemKind::DuctTape, 1, Rarity::Common),
            (ItemKind::OverclockedCpu, 4, Rarity::Epic),
            (ItemKind::RocketBoots, 1, Rarity::Rare),
            (ItemKind::LuckyMeteorite, 2, Rarity::Epic),
            (ItemKind::LittleBlackHole, 1, Rarity::Legendary),
            (ItemKind::CursedMoonRock, 1, Rarity::Cursed),
            (ItemKind::AntipodeBlink, 1, Rarity::Legendary),
            (ItemKind::EncirclementBonus, 1, Rarity::Rare),
            (ItemKind::IcarusBoots, 1, Rarity::Epic),
            (ItemKind::DeadMansTether, 1, Rarity::Legendary),
            (ItemKind::VampireVisor, 1, Rarity::Epic),
        ] {
            for _ in 0..n {
                ps.add_item(k, g);
            }
        }
        ps.level = 23;
        ps.recompute_stats(&save, 0);
        ps.gold = 12_431;
        ps.xp = crate::run::xp_needed(23) * 0.62;
        ps.powerups = vec![(PowerupKind::Damage2x, 9.0), (PowerupKind::Speed, 13.0)];
    });
}

fn hand(world: &mut World, title: &str, levelup: bool, options: Vec<UpgradeOption>) {
    *world.resource_mut::<ChoicePanel>() = ChoicePanel { title: title.into(), options, banishing: false, is_levelup: levelup };
    *world.resource_mut::<RunPhase>() = if levelup { RunPhase::LevelUp } else { RunPhase::Modal };
}

/// Put the run in the state `name`. Called every frame of the stop; `first` on the first.
pub fn pose(world: &mut World, name: &str, first: bool) {
    use UpgradeOption::*;
    match name {
        "full" if first => kit_out(world),
        "hoard" if first => {
            // one of everything, which no run has ever had: whatever holds this holds any build
            kit_out(world);
            let save = world.resource::<MetaSave>().clone();
            with_me(world, |ps| {
                for (i, k) in ItemKind::ALL.iter().enumerate() {
                    ps.add_item(*k, [Rarity::Common, Rarity::Rare, Rarity::Epic, Rarity::Legendary, Rarity::Cursed][i % 5]);
                }
                ps.recompute_stats(&save, 0);
                ps.gold = 9_876_543;
            });
            world.resource_mut::<RunState>().kills = 123_456;
        }
        "low" => with_me(world, |ps| ps.hp = ps.stats.max_hp * 0.17),
        "half" => with_me(world, |ps| ps.hp = ps.stats.max_hp * 0.55),
        "hurt" => {
            // struck a moment before the shutter, not when the pose is struck
            let here = world.resource::<Tour>().here;
            with_me(world, |ps| ps.hp = ps.stats.max_hp * if here > STAY - 0.15 { 0.6 } else { 0.9 });
        }
        "numbers" => {
            // thrown so that the shutter catches them in the air
            let (here, dt) = (world.resource::<Tour>().here, world.resource::<Tour>().dt);
            let mut me = world.query_filtered::<&Transform, (With<Player>, With<LocalPlayer>)>();
            let Ok(at) = me.single(world).map(|t| t.translation) else { return };
            let (side, ahead) = crate::sphere::tangent_frame(at.normalize_or(Vec3::Y));
            let all = [(7.0, NumKind::Hit), (48.0, NumKind::Hit), (1312.0, NumKind::Hit), (96.0, NumKind::Crit), (2480.0, NumKind::Crit), (5.0, NumKind::Heal), (0.0, NumKind::Dodge), (0.0, NumKind::Block), (0.0, NumKind::Immune), (23.0, NumKind::Crit)];
            for (i, (amount, kind)) in all.into_iter().enumerate() {
                let when = STAY - 0.42 + 0.02 * i as f32;
                if here >= when && here - dt < when {
                    let a = i as f32 * 2.4;
                    let pos = at + side * a.cos() * (2.0 + i as f32 * 0.35) + ahead * a.sin() * (2.0 + i as f32 * 0.35);
                    world.write_message(NumberMsg { pos, amount, kind });
                }
            }
        }
        "shield" => with_me(world, |ps| (ps.stats.shield, ps.shield) = (80.0, 52.0)),
        "late" if first => world.resource_mut::<RunState>().timer = 42.0,
        "last" if first => world.resource_mut::<RunState>().timer = 7.6,
        "static" => {
            let mut run = world.resource_mut::<RunState>();
            run.static_active = true;
            run.static_timer = run.static_timer.max(75.0);
        }
        "news" if first => {
            for s in ["P2 IS DOWN! STAND IN THEIR RING TO REVIVE", crate::director::TELEPORTER_BANNER] {
                world.write_message(BannerMsg(s.into()));
            }
        }
        "control" if first => *world.resource_mut::<crate::tutorial::Tutorial>() = crate::tutorial::Tutorial { active: true, step: 3, timer: 0.0 },
        "chestside" | "vendorside" | "shrineside" if first => {
            let want = match name {
                "chestside" => InteractKind::Chest,
                "vendorside" => InteractKind::ShadyGuy,
                _ => InteractKind::GreedShrine,
            };
            let mut q = world.query::<(&Transform, &Interactable)>();
            let at = q.iter(world).find(|(_, i)| i.kind == want && !i.used).map(|(t, _)| t.translation.normalize_or(Vec3::Y));
            let mut me = world.query_filtered::<&mut Player, With<LocalPlayer>>();
            if let (Some(at), Ok(mut p)) = (at, me.single_mut(world)) {
                let (side, _) = crate::sphere::tangent_frame(at);
                p.dir = (at + side * 0.045).normalize();
            }
        }
        "cards" if first => hand(world, "LEVEL 23", true, vec![NewWeapon(WeaponKind::Boomerang), ItemUp(ItemKind::SpaceBorgar, Rarity::Common), NewItem(ItemKind::TheOverheat, Rarity::Legendary)]),
        "cards2" if first => hand(world, "LEVEL 24", true, vec![WeaponUp(WeaponKind::Kunai), NewItem(ItemKind::SecondAstronaut, Rarity::Epic), NewItem(ItemKind::CrackedHelmet, Rarity::Cursed), GoldPile(45)]),
        "cards3" if first => hand(world, "LEVEL 25", true, vec![Evolve(WeaponKind::Wrench), NewItem(ItemKind::ProteinPaste, Rarity::Rare), ItemUp(ItemKind::VampireVisor, Rarity::Epic)]),
        "deal" if first => hand(world, "LEVEL 26", true, vec![NewWeapon(WeaponKind::RivetGun), WeaponUp(WeaponKind::Tesla), NewItem(ItemKind::CometTail, Rarity::Epic)]),
        // (with `--from <world>`: he sets out from there once more, so that one sees all of the way down)
        "lunch" if first => {
            let (save, kind) = (world.resource::<MetaSave>().clone(), world.resource::<RunState>().planet());
            with_me(world, |ps| *ps = PlayerState::new(ps.character, &save));
            let mut me = world.query_filtered::<&mut Player, With<LocalPlayer>>();
            if let Ok(mut p) = me.single_mut(world) {
                (p.height, p.vel_r, p.grounded) = (crate::lunch::high(kind), 0.0, false);
            }
        }
        "banish" if first => {
            hand(world, "LEVEL 23", true, vec![NewWeapon(WeaponKind::Boomerang), ItemUp(ItemKind::SpaceBorgar, Rarity::Common), NewItem(ItemKind::TheOverheat, Rarity::Legendary)]);
            world.resource_mut::<ChoicePanel>().banishing = true;
        }
        n if first && n.starts_with("hand=") => {
            // `hand=sonicwhoopee+megawrench+ducttape`: any three things, by name
            let key = |n: &str| n.to_lowercase().replace([' ', '-', '\'', '.'], "").replace('ù', "u");
            let all: Vec<WeaponKind> = (0..=u8::MAX).map_while(WeaponKind::from_code).collect();
            let deal = n[5..].split('+').filter_map(|w| {
                if let Some(k) = all.iter().find(|k| key(k.def().name) == w) {
                    return Some(if k.is_evolution() { Evolve(*all.iter().find(|b| b.def().evolves_to == Some(*k))?) } else { NewWeapon(*k) });
                }
                ItemKind::ALL.into_iter().find(|k| key(k.def().name) == w).map(|k| NewItem(k, Rarity::Rare))
            });
            hand(world, "LEVEL 23", true, deal.collect());
        }
        "moai" if first => hand(world, "THE MOAI SPEAKS", false, vec![NewItem(ItemKind::GoldenAntenna, Rarity::Rare), NewItem(ItemKind::StarChart, Rarity::Common), NewItem(ItemKind::OrbitalYoYo, Rarity::Epic)]),
        "microwave" if first => hand(world, "MICROWAVE: DUPLICATE", false, vec![ItemUp(ItemKind::SpaceBorgar, Rarity::Common), ItemUp(ItemKind::MoonCheese, Rarity::Common), ItemUp(ItemKind::OverclockedCpu, Rarity::Rare)]),
        "chest" | "cursedchest" if first => {
            let item = if name == "chest" { (ItemKind::LittleBlackHole, Rarity::Legendary) } else { (ItemKind::CursedMoonRock, Rarity::Cursed) };
            *world.resource_mut::<ChestPanel>() = ChestPanel { open: true, item: Some(item), cost: 36, ..default() };
            *world.resource_mut::<RunPhase>() = RunPhase::Modal;
        }
        "shop" | "shopsold" if first => {
            let offers = vec![(ItemKind::HeavyPayload, Rarity::Rare, 48, name == "shopsold"), (ItemKind::GoldenAntenna, Rarity::Common, 30, false), (ItemKind::WidowsRing, Rarity::Cursed, 99_000, false)];
            *world.resource_mut::<ShopPanel>() = ShopPanel { open: true, vendor: None, offers };
            *world.resource_mut::<RunPhase>() = RunPhase::Modal;
        }
        "postcard" if first => crate::garden::postcards::show(world, 4),
        "pause" if first => *world.resource_mut::<RunPhase>() = RunPhase::Paused,
        "fallen" | "claimed" => {
            if first {
                let mut me = world.query_filtered::<&Transform, (With<Player>, With<LocalPlayer>)>();
                let Ok(at) = me.single(world).map(|t| t.translation) else { return };
                world.spawn((Cardboard, PlayerId(1), PlayerVitals { hp: 61.0, max_hp: 100.0, level: 12, ..default() }, NetHero(hero_code(AstronautKind::Yuki)), Transform::from_translation(-at)));
                // (already over, as far as the director knows: it does not end it again)
                world.resource_mut::<RunState>().result = Some(crate::run::RunResult::Death);
            }
            with_me(world, |ps| {
                (ps.hp, ps.dead, ps.claimed) = (0.0, true, name == "claimed");
                (ps.static_meter, ps.revive) = if ps.claimed { (1.0, 0.0) } else { (0.46, 0.62) };
            });
        }
        "lost" | "won" | "abandoned" if first => {
            // the end of a long one, by whichever door
            kit_out(world);
            let won = name == "won";
            let mut run = world.resource_mut::<RunState>();
            (run.total_elapsed, run.boss_kills, run.static_secs_total) = if won { (1391.0, 2, 95.0) } else { (734.0, 1, 0.0) };
            run.result = Some(match name {
                "won" => crate::run::RunResult::Victory,
                "lost" => crate::run::RunResult::Death,
                _ => crate::run::RunResult::Abandoned,
            });
            // (the sheet is copied once a frame, and there may not be another)
            let _ = world.run_system_cached(crate::director::snapshot_local_sheet);
            if won {
                world.resource_mut::<NextState<AppState>>().set(AppState::Results);
            } else {
                *world.resource_mut::<RunPhase>() = RunPhase::Dead;
            }
        }
        "matedown" => {
            // co-op, on the host: puts the first joiner down through the real hit path, over the
            // wire and back, and waits here until there is a joiner to do it to
            let mut mates = world.query_filtered::<(Entity, &PlayerState), (With<Player>, Without<LocalPlayer>)>();
            let mate = mates.iter(world).next().map(|(e, ps)| (e, ps.dead));
            let mut t = world.resource_mut::<Tour>();
            match mate {
                None => (t.here, t.frames) = (0.0, 0),
                Some((victim, false)) if t.here < 1.0 => {
                    world.write_message(PlayerHitMsg { victim, amount: 1.0e6, from: Vec3::ZERO, attacker: None, who: None });
                }
                _ => {}
            }
        }
        "squad" | "rescue" if first => {
            // three cardboard teammates: one fighting, one down (beside us, for "rescue"), one gone
            let mut me = world.query_filtered::<&Transform, (With<Player>, With<LocalPlayer>)>();
            let Ok(at) = me.single(world).map(|t| t.translation) else { return };
            let well = PlayerVitals { hp: 61.0, max_hp: 100.0, level: 12, ..default() };
            let down = PlayerVitals { hp: 0.0, max_hp: 100.0, level: 14, down: true, static_meter: 120, revive: 88, ..default() };
            let gone = PlayerVitals { status: VITALS_CLAIMED, static_meter: 255, revive: 0, ..down };
            for (i, (hero, v, pos)) in [(AstronautKind::Yuki, well, -at), (AstronautKind::Ironclad, down, if name == "squad" { -at } else { at }), (AstronautKind::Fortuna, gone, -at)].into_iter().enumerate() {
                world.spawn((Cardboard, PlayerId(i as u8 + 1), v, NetHero(hero_code(hero)), Transform::from_translation(pos)));
            }
        }
        _ => {}
    }
}
