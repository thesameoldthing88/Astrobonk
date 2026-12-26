//! THE DOOR. Somebody's front door, standing in the open on the far side of every world from the
//! first second, with nothing round it that a door would be the door of. It is the way out, and it
//! has a bell (`docs/ACT_THREE.md` §1).
//!
//! What it knows is five sentences long. It is shut until whoever waits on this world is down.
//! Leave it alone and he comes by himself, near the end of the clock (`director::run_clock`). Ring,
//! and he comes now: hold E at it ([`HOLD`]), the two notes go once round the planet, everybody on
//! it stands still and turns his head ([`Rung`]), and there he is. What is left on the clock when he
//! falls is paid for, in gold and in what is in his chest ([`Hoard`]). And when he is down the lamp
//! turns warm, the door stands open a hand's breadth, and somebody can go through it.
//!
//! The door is a `FrontDoor`, there from the first second on every machine, because the layout puts
//! it down like everything else one walks up to ([`raise`]); the bell is what one can do to it. That
//! it is OPEN is what this code has always called the teleporter (`RunState::teleporter_open`,
//! `interact::sync_teleporter`, `Thing::WAY_OUT`): the same place, a different thing to do there.
//! What has happened to it is the run's, told to every machine with the rest of it
//! (`net::RunSnapMsg`). What it is made of is in `model`, what one sees of it in `look`, and the bell
//! itself in `bell`.

pub mod bell;
pub mod film;
pub mod look;
pub mod model;
mod says;

use crate::config::*;
use crate::content::journey::{self, nobody_fights, somebody_fights};
use crate::content::planets::PlanetKind;
use crate::enemies::{Boss, Enemy, Stunned};
use crate::interact::{InteractKind, Interactable, Thing};
use crate::messages::*;
use crate::pickups::{self, PickupAssets, PickupKind};
use crate::planet::{CurrentPlanet, StageScoped};
use crate::run::RunState;
use crate::{net, sphere, AppState};
use bevy::prelude::*;

/// How high the door is, frame and all, and how wide a post it is to walk into.
pub const HIGH: f32 = 2.9;
pub const SOLID: f32 = 0.7;
/// The lamp over it, on its long neck: it comes over the horizon before the door does.
pub const LAMP: f32 = 7.4;

/// Seconds he has to keep his finger on it. (Nobody rings this by brushing past.)
pub const HOLD: f32 = 1.2;
/// Seconds from the first note to the second, till both have been once round the world, till
/// everybody has stopped looking, and till he is there.
pub const DONG: f32 = 0.62;
pub const ROUND: f32 = 1.5;
pub const HUSH: f32 = 2.5;
pub const ANSWERED: f32 = 2.7;
/// Home, where nobody comes: seconds till somebody opens.
const OPENS: f32 = 3.4;

/// Somebody has rung: who, and how long ago. The host says so, and every machine counts on from
/// there by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rung {
    pub by: u8,
    pub ago: f32,
}

impl Rung {
    /// Nobody on the planet moves, nobody shoots, and nobody plays: they are listening.
    pub fn hush(&self) -> bool {
        self.ago < HUSH
    }

    /// Here he comes.
    pub fn answered(&self) -> bool {
        self.ago >= ANSWERED
    }

    /// CLIENT: what the host says about it. Four times a second is no way to count, so his own
    /// clock stands unless it is wrong.
    pub fn told(mine: Option<Self>, by: u8, ago: f32) -> Self {
        mine.filter(|r| r.by == by && (r.ago - ago).abs() < 0.4).unwrap_or(Self { by, ago })
    }
}

/// The chest of whoever waited here, where he fell, and how many cards are in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hoard {
    pub at: Vec3,
    pub cards: u8,
}

/// The door itself, on every machine from the first second.
#[derive(Component)]
pub struct FrontDoor;

/// The chest itself, and on which world.
#[derive(Component)]
pub struct HoardChest(usize);

/// LOCAL: how long he has had his finger on the bell (s). It is the hand's (`interact`), and the
/// prompt shows it (`ui::hud`).
#[derive(Resource, Default)]
pub struct Thumb(pub f32);

/// Where it stands: as far from where he lands as anything can be. Every machine knows that
/// without being told. Where nobody fights he has come for it, so there it is a few steps away.
pub fn stands(kind: PlanetKind) -> Vec3 {
    match kind {
        PlanetKind::Camp | PlanetKind::Home => sphere::offset_dir(Vec3::Y, Vec3::NEG_Z, 7.0, kind.def().radius),
        _ => Vec3::NEG_Y,
    }
}

/// Which way it looks from there. (Where he has come for it: at him.)
pub fn front(kind: PlanetKind) -> Vec3 {
    let at = stands(kind);
    (Vec3::Y - at * at.y).normalize_or(sphere::tangent_frame(at).0)
}

/// The level ground in front of it (m).
pub fn step(radius: f32) -> f32 {
    (radius * 0.17).clamp(4.0, 8.0)
}

/// Nothing else that one walks up to stands as near to it as this (m).
pub const YARD: f32 = 7.0;

/// What is behind the door of the world they are on: the next one. The last door but one leads
/// Home for somebody who has put the mast together (`save::Counters::way_is_open`); for everybody
/// else, and at Home itself, whoever goes in has won this run. The camp's leads to where the road
/// begins.
pub fn leads_to(stage: usize, way_is_open: bool) -> usize {
    match journey::next(stage) {
        Some(journey::HOME) if !way_is_open => journey::DONE,
        Some(next) => next,
        None if stage == journey::CAMP => 0,
        None => journey::DONE,
    }
}

/// Is there anybody to ring for? Not when he is out here already, and not at an open door.
pub fn can_ring(run: &RunState) -> bool {
    run.rung.is_none() && !run.boss_spawned && !run.teleporter_open
}

/// Run condition, on every machine: no bell is ringing. While one does he does not shoot either: two
/// notes, and not a sound besides.
pub fn no_bell_rings(run: Res<RunState>) -> bool {
    !run.rung.is_some_and(|r| r.hush())
}

/// How much a flashlight has to spare for it, for whoever holds one at it from close by: enough to light
/// it, and no more. (A beam that is made for the next hill turns a door two metres off into a sun.)
pub fn spares(kind: PlanetKind, radius: f32, who: &Transform) -> f32 {
    let to = stands(kind) * (radius + 1.2) - who.translation;
    let near = (to.length() / 9.0).min(1.0).powi(2).max(0.03);
    // (and whoever is in it lights nothing behind it: there is no house, but one need not see that)
    let faces = ((to.normalize_or_zero().dot(who.rotation * Vec3::NEG_Z) - 0.35) / 0.4).clamp(0.0, 1.0).max(1.0 - (to.length() - 1.6).clamp(0.0, 1.0));
    1.0 + (near - 1.0) * faces
}

/// Put it down. (Part of the layout: `interact::spawn_interactables`.)
pub fn raise(commands: &mut Commands, planet: &CurrentPlanet) {
    let dir = stands(planet.kind);
    commands.spawn((
        FrontDoor,
        Thing::BELL,
        Interactable { kind: InteractKind::Bell, used: false, chest_item: None, stock: Vec::new() },
        Transform::from_translation(planet.surface_point(dir)).with_rotation(sphere::frame_quat(dir, front(planet.kind))),
        Visibility::default(),
        StageScoped,
    ));
}

/// What the door does, for both games (the windowed one and the headless one).
pub fn rules(app: &mut App) {
    let live = || in_state(AppState::InRun).and(crate::world_live).and(resource_exists::<CurrentPlanet>);
    app.init_resource::<Thumb>()
        .add_systems(Update, listen.before(crate::director::run_clock).run_if(live()))
        .add_systems(Update, (hold_still.after(listen), nobody_comes.run_if(nobody_fights), pay_out.run_if(somebody_fights)).run_if(live()).run_if(net::is_simulating))
        // (it may have been rung, or answered, or opened, a moment ago on somebody else's machine)
        .add_systems(Update, (mind_the_bell, sync_hoard).run_if(in_state(AppState::InRun)).run_if(resource_exists::<CurrentPlanet>));
}

/// Every machine: it is that much longer ago.
fn listen(time: Res<Time>, mut run: ResMut<RunState>) {
    let dt = time.delta_secs();
    if let Some(r) = run.rung.as_mut().filter(|_| dt > 0.0) {
        r.ago += dt;
    }
}

/// Every machine: whether there is any use in ringing.
fn mind_the_bell(run: Res<RunState>, mut q: Query<&mut Interactable, With<FrontDoor>>) {
    let used = !can_ring(&run);
    for mut it in &mut q {
        if it.used != used {
            it.used = used;
        }
    }
}

/// HOST: as long as the two notes are on their way nobody of the horde moves, bites, shoots or
/// slams. They are held the way a Whoopee holds them, which every one of them knows how to be. (A
/// pot has nothing to listen with; and whoever is under the ground already, where nothing reaches him,
/// is not asked at all: `trencher_update` waits.)
#[allow(clippy::type_complexity)]
fn hold_still(mut commands: Commands, run: Res<RunState>, mut q: Query<(Entity, Option<&mut Stunned>), (With<Enemy>, Without<crate::interact::Pot>)>) {
    if !run.rung.is_some_and(|r| r.hush()) {
        return;
    }
    // (longer than the longest step the world ever takes, a quarter of a second on a machine that cannot
    // keep up, or they would walk in every other one of those. It wears off by itself)
    const FOR: f32 = 0.3;
    for (e, stunned) in &mut q {
        match stunned {
            Some(mut s) => s.secs = s.secs.max(FOR),
            None => {
                commands.entity(e).try_insert(Stunned { secs: FOR });
            }
        }
    }
}

/// HOST, where nobody fights: the camp's door stands open, for he has only to go. At Home it is
/// shut, as a door is, and nobody comes when he rings. Somebody opens all the same.
fn nobody_comes(mut run: ResMut<RunState>) {
    let open = run.teleporter_open || run.stage == journey::CAMP || run.rung.is_some_and(|r| r.ago > OPENS);
    if open != run.teleporter_open {
        run.teleporter_open = open;
    }
    // (and he can ring again as often as he likes, once it is quiet)
    if run.rung.is_some_and(|r| r.ago > OPENS) {
        run.rung = None;
    }
}

/// HOST: he is down, whoever waited here. His chest stands where he fell, and what is left of the
/// clock is paid for there and then.
#[allow(clippy::too_many_arguments)]
fn pay_out(
    mut commands: Commands,
    mut run: ResMut<RunState>,
    planet: Res<CurrentPlanet>,
    assets: Option<Res<PickupAssets>>,
    mut kills: MessageReader<KillMsg>,
    left: Query<(&Boss, &Transform)>,
    squad: Query<&crate::player::Player>,
    mut everybody: MessageWriter<Everybody>,
    // (which world was paid for last)
    mut paid: Local<Option<(u64, usize)>>,
    mut fell: Local<Option<Vec3>>,
) {
    if let Some(k) = kills.read().filter(|k| k.is_boss).last() {
        *fell = Some(k.dir);
    }
    let here = (run.run_seed, run.stage);
    if !run.boss_dead {
        // (the same seed again is another run)
        *paid = paid.filter(|p| *p != here);
        return;
    }
    if *paid == Some(here) {
        *fell = None;
        return;
    }
    *paid = Some(here);
    // (one of them does not fall. He goes, and leaves it where he stood)
    let stood = || left.iter().find(|(b, _)| b.kind.def().is_stage_boss).map(|(_, tf)| tf.translation.normalize_or(Vec3::Y));
    let near = || squad.iter().next().map(|p| sphere::offset_dir(p.dir, p.facing, 6.0, planet.radius));
    let Some(at) = fell.take().or_else(stood).or_else(near) else { return };
    let early = minutes_left(&run);
    let cards = 1 + early / 2;
    run.hoard = Some(Hoard { at, cards });
    info!("DOOR {:?} is down {early} full minutes early: {} gold, {cards} cards in his chest", planet.kind, early as u64 * GOLD_A_MINUTE);
    if early == 0 {
        return;
    }
    if let Some(assets) = assets {
        // a fountain of it, and not a sack: ten coins for a minute
        for i in 0..early as u32 * 10 {
            let far = 1.4 + (i as f32 * 0.618).fract() * (2.5 + early as f32 * 0.35);
            pickups::toss_pickup(&mut commands, &assets, &planet, at, PickupKind::Gold(GOLD_A_MINUTE / 10), far);
        }
    }
    everybody.write(Everybody::hears(paid_line(early)));
}

/// Full minutes still on the clock.
fn minutes_left(run: &RunState) -> u8 {
    if run.static_active { 0 } else { (run.timer.max(0.0) / 60.0) as u8 }
}

/// What it says across the glass when somebody has been quick.
fn paid_line(early: u8) -> String {
    let (gold, more) = (early as u64 * GOLD_A_MINUTE, early / 2);
    let s = |n: u8| if n == 1 { "" } else { "S" };
    let chest = if more > 0 { format!(", AND {more} MORE CARD{} IN HIS CHEST", s(more)) } else { String::new() };
    format!("{early} MINUTE{} EARLY: {gold} GOLD{chest}", s(early))
}

/// Every machine: his chest is there as long as `RunState::hoard` says so, like the cache of the
/// first of the big ones (`interact::sync_reward_cache`).
#[allow(clippy::too_many_arguments)]
fn sync_hoard(
    mut commands: Commands,
    run: Res<RunState>,
    planet: Res<CurrentPlanet>,
    props: Option<Res<crate::planet::PropColliders>>,
    q: Query<(Entity, &Transform, &HoardChest)>,
    particles: Option<Res<crate::fx::ParticleAssets>>,
) {
    match (run.hoard, q.iter().next()) {
        (Some(h), None) => {
            let dir = props.map_or(h.at, |p| crate::interact::out_of_the_rocks(&planet, &p, h.at, INTERACT_PROP_CLEARANCE));
            commands.spawn((
                HoardChest(run.stage),
                Thing::HOARD,
                Interactable { kind: InteractKind::Hoard, used: false, chest_item: None, stock: Vec::new() },
                Transform::from_translation(planet.surface_point(dir) + dir * 0.25).with_rotation(sphere::frame_quat(dir, sphere::tangent_frame(dir).0)),
                Visibility::default(),
                StageScoped,
            ));
        }
        (None, Some((e, tf, chest))) => {
            // (opened, and not swept away with the world it stood on)
            if let (true, Some(pa)) = (chest.0 == run.stage, &particles) {
                crate::fx::burst(&mut commands, pa, tf.translation, tf.translation.normalize_or_zero(), crate::fx::Pcolor::Gold, 40, 11.0);
            }
            commands.entity(e).try_despawn();
        }
        _ => {}
    }
}

/// Is it all as it was promised? The way from every world, where the door is, and the sums.
pub fn self_check() -> Result<(), String> {
    use journey::{CAMP, DONE, HOME};
    let way: Vec<usize> = (0..=CAMP).map(|s| leads_to(s, true)).collect();
    if way != [1, 2, 3, 4, HOME, DONE, 0] || leads_to(HOME - 1, false) != DONE || (0..HOME - 1).any(|s| leads_to(s, false) != s + 1) {
        return Err(format!("the doors lead to {way:?}"));
    }
    for (kind, _) in journey::fights() {
        let (r, at) = (kind.def().radius, stands(kind));
        let far = sphere::arc_dist(Vec3::Y, at, r);
        if far < r * 3.0 {
            return Err(format!("the door on {kind:?} is only {far:.0} m from where he lands"));
        }
        // how far off its light is seen over the horizon, and how far off the door
        let from = |high: f32| r * (r / (r + high)).acos();
        if from(LAMP) - from(HIGH) < 4.0 {
            return Err(format!("on {kind:?} the lamp comes over the horizon only {:.1} m before the door", from(LAMP) - from(HIGH)));
        }
    }
    if !(DONG < ROUND && ROUND < HUSH && HUSH < ANSWERED && ANSWERED < 4.0) {
        return Err("the bell, the hush and whoever answers come in the wrong order".into());
    }
    let words: Vec<String> = [1, 2, 3, 8].map(paid_line).into();
    look::self_check()?;
    if words != ["1 MINUTE EARLY: 60 GOLD", "2 MINUTES EARLY: 120 GOLD, AND 1 MORE CARD IN HIS CHEST", "3 MINUTES EARLY: 180 GOLD, AND 1 MORE CARD IN HIS CHEST", "8 MINUTES EARLY: 480 GOLD, AND 4 MORE CARDS IN HIS CHEST"] {
        return Err(format!("whoever is quick reads {words:?}"));
    }
    Ok(())
}
