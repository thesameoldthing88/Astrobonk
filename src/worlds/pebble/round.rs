//! EVERYTHING COMES ROUND.
//!
//! All the way round this world it is a hundred and twenty-six metres, and nothing that is thrown
//! here is gone. It flies on, low over the glass, until it meets somebody or has been once round:
//! it hits what is behind you. And if it finds whoever threw it, he catches it, and has it in his
//! hand again at once. So an empty lane round the planet is worth looking for.
//!
//! What that means is decided weapon by weapon in [`comes`], and the compiler insists on an answer
//! for the next one somebody invents. Everything else of a weapon is as it is anywhere: these
//! systems stand before and after `combat::projectile_move`, which flies the thing, and only tell it
//! how long, and which way home is. They run on every machine, for whoever's shots that machine
//! flies: the host for everybody (his catch is the one that counts), a joiner for himself and for
//! his friends' echoes, so that he catches his own wrench on his own screen.
//!
//! It costs no more than a volley anywhere: nobody has more than [`MOST`] going round, and what he
//! fires beyond that lives as long as it does on the Moon.

use crate::armory::WeaponFired;
use crate::arsenal::{Disc, Meatball};
use crate::bits::{Bit, Bits, Shape, GOLD, WHITE_HOT};
use crate::combat::{Projectile, ProjKind};
use crate::content::planets::PlanetKind;
use crate::content::weapons::{Behavior, WeaponKind};
use crate::echo::{Echo, Sheets};
use crate::fx;
use crate::messages::{Sfx, SfxAt};
use crate::planet::{CurrentPlanet, StageScoped};
use crate::player::Player;
use crate::run::PlayerState;
use crate::sphere;
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::TAU;

/// Whether what is thrown comes round on this world.
pub fn on(kind: PlanetKind) -> bool {
    kind == PlanetKind::Pebble
}

/// What becomes of a weapon where everything comes round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comes {
    /// Right round, through everybody, and home: it finds him wherever he has run to.
    Home,
    /// Right round, until it meets somebody. Whoever threw it catches it if he is in its way.
    Round,
    /// Light goes round too: out of the barrel, and into his own back.
    Ring,
    /// It bursts where it lands, as it does anywhere, and what is left of it rolls on.
    Rolls,
    /// Nothing of its own: it is round him already, or it never leaves his side.
    Stays,
}

pub fn comes(kind: WeaponKind) -> Comes {
    use WeaponKind::*;
    match kind {
        // it swings as it does anywhere, and slips out of the glove
        Wrench | MegaWrench => Comes::Home,
        // it need not turn back to come back
        Boomerang | SatelliteArray => Comes::Home,
        // these fly their lap on every world; only here is there somebody at the end of it
        RicochetDisc | Omnidisc => Comes::Home,
        LaserPistol | GatlingLaser | RivetGun | Riveter9000 => Comes::Round,
        // (they still have an eye for whoever is near their way)
        Kunai | BladeStorm => Comes::Round,
        // (a rocket that has been round and met nobody can be caught, too, by whoever dares)
        RocketPod | MirvPod => Comes::Round,
        MiningLaser | DeathRay => Comes::Ring,
        MeatballComet | RaguRain => Comes::Rolls,
        // fields, noises, and whatever is tied to him
        Drones | DroneSwarm | Tesla | StormCore | CryoVent | AbsoluteZero | StaticCling | FullDischarge => Comes::Stays,
        SonicWhoopee | BrownNote | CosmonautsBell | Angelus | YoYo | SwordYo => Comes::Stays,
    }
}

/// The most anybody has going round at once.
pub const MOST: usize = 40;
/// How high over the ground a shot flies (`combat::projectile_move`).
const LOW: f32 = 0.9;
/// Past this part of its way round it looks out for him.
const LOOKS: f32 = 0.5;
/// Once round is once round; but whoever is just running ahead of it is run after, up to here.
const FURTHEST: f32 = 1.4;
/// It is in his hand when it is this near (m), and he no higher over it than that.
const REACH: f32 = 1.8;
const REACH_UP: f32 = 6.5;
/// How hard it turns toward him (rad/s): what was thrown, and what only passes. The second sees him
/// only in front of it, and no further than this (m). (It finds a man who stands still every time,
/// and one who runs, whichever way, in one case of two: `self_check`.)
const FAITHFUL: f32 = 2.4;
const PASSING: f32 = 2.0;
const SEES: f32 = 34.0;
/// What a wrench does to those it flies through, of what it does to those it is swung at.
const THROWN: f32 = 0.5;
/// How fast it goes round (m/s).
const WRENCH_SPEED: f32 = 24.0;
/// What a beam does past the end it has on other worlds.
const RING_WORTH: f32 = 0.34;
/// What rolls on of a meatball: how fast, how big, how hard it hits, how many it takes with it.
const ROLL_SPEED: f32 = 11.0;
const ROLL_SIZE: f32 = 0.8;
const ROLL_WORTH: f32 = 0.5;
const ROLL_PIERCE: i32 = 3;

/// On its way round.
#[derive(Component, Clone, Copy, Debug)]
pub struct Lap {
    /// Metres since it left his hand, and how many it is all the way round.
    pub flown: f32,
    pub once: f32,
    faithful: bool,
}

impl Lap {
    fn new(radius: f32, faithful: bool) -> Self {
        Self { flown: 0.0, once: TAU * (radius + LOW), faithful }
    }
    /// How far round it has come (1 = once).
    pub fn round(&self) -> f32 {
        self.flown / self.once
    }
}

/// Somebody has caught what he threw.
#[derive(Message, Clone, Copy, Debug)]
pub struct Caught {
    pub who: Entity,
    pub weapon: WeaponKind,
}

pub fn rules(app: &mut App) {
    use crate::{combat, AppState};
    app.add_message::<Caught>().add_systems(
        Update,
        (
            (let_go, send_round).chain().after(combat::weapon_fire).before(combat::projectile_move),
            come_home.after(combat::projectile_move).after(crate::arsenal::disc_update),
        )
            .run_if(crate::bosses::loud)
            .run_if(in_state(AppState::InRun).and(crate::world_live))
            .run_if(|p: Option<Res<CurrentPlanet>>| p.is_some_and(|p| on(p.kind))),
    );
    app.add_systems(Update, tally.after(come_home).run_if(on_message::<Caught>));
}

/// Who has caught what, for the log of either machine: the first time, and then every tenth.
fn tally(mut caught: MessageReader<Caught>, men: Query<&crate::player::PlayerId>, me: Query<Entity, With<crate::player::LocalPlayer>>, mut n: Local<HashMap<(u8, WeaponKind), u32>>) {
    for c in caught.read() {
        let Ok(pid) = men.get(c.who) else { continue };
        let n = n.entry((pid.0, c.weapon)).or_default();
        *n += 1;
        if *n == 1 || *n % 10 == 0 {
            let whose = if me.contains(c.who) { ", at this machine," } else { "" };
            let line = format!("ROUND: p{}{whose} has caught his {:?} ({n})", pid.0, c.weapon);
            info!("{line}");
            crate::playlog::line(line);
        }
    }
}

/// He swings, and it slips out of his glove. One at a time, and one more for every extra shot.
fn let_go(
    mut commands: Commands,
    planet: Res<CurrentPlanet>,
    mut fired: MessageReader<WeaponFired>,
    sheets: Sheets,
    bodies: Query<&Transform, Or<(With<Player>, With<Echo>)>>,
    out: Query<&Projectile, With<Lap>>,
) {
    for shot in fired.read() {
        let Behavior::MeleeArc { .. } = shot.kind.def().behavior else { continue };
        let (Some((up, ps)), Ok(tf)) = (sheets.get(shot.owner), bodies.get(shot.owner)) else { continue };
        let Some(wi) = ps.weapons.iter().find(|w| w.kind == shot.kind) else { continue };
        let stats = ps.live_stats();
        let (damage, count, size) = crate::combat::weapon_numbers(ps, &stats, wi);
        let gone = out.iter().filter(|p| p.owner == shot.owner && p.weapon == shot.kind).count() as u32;
        for i in gone..count.min(6) {
            // (the first where he swung it; the others fan out from there, one to each side)
            let fan = ((i + 1) / 2) as f32 * if i % 2 == 0 { -0.45 } else { 0.45 };
            let lap = Lap::new(planet.radius, true);
            commands.spawn((
                Projectile {
                    owner: shot.owner,
                    weapon: shot.kind,
                    dir: up,
                    heading: Quat::from_axis_angle(up, fan) * shot.aim,
                    speed: WRENCH_SPEED * stats.proj_speed,
                    damage: damage * THROWN,
                    pierce: 999,
                    life: lap.once * FURTHEST / (WRENCH_SPEED * stats.proj_speed),
                    size,
                    kind: ProjKind::Straight,
                    hit_cd: HashMap::new(),
                    bounces: 0,
                    hop: 0.0,
                },
                lap,
                Transform::from_translation(tf.translation + up * 0.4).with_scale(Vec3::splat(size)),
                Visibility::default(),
                StageScoped,
            ));
        }
    }
}

/// Whatever has just been fired goes right round.
fn send_round(
    mut commands: Commands,
    planet: Res<CurrentPlanet>,
    mut fresh: Query<(Entity, &mut Projectile), (Added<Projectile>, Without<Lap>)>,
    out: Query<&Projectile, With<Lap>>,
) {
    if fresh.is_empty() {
        return;
    }
    let mut flying: HashMap<Entity, usize> = HashMap::new();
    for p in &out {
        *flying.entry(p.owner).or_default() += 1;
    }
    for (e, mut p) in &mut fresh {
        let faithful = match comes(p.weapon) {
            Comes::Home => true,
            Comes::Round => false,
            _ => continue,
        };
        let n = flying.entry(p.owner).or_default();
        if *n >= MOST {
            continue;
        }
        *n += 1;
        if let ProjKind::Boomerang { .. } = p.kind {
            p.kind = ProjKind::Straight;
        }
        let lap = Lap::new(planet.radius, faithful);
        p.life = lap.once * FURTHEST / p.speed.max(1.0);
        commands.entity(e).insert(lap);
    }
}

/// Where something at `d` going `heading` is off to after `dt` seconds of looking for `him`.
fn homeward(d: Vec3, heading: Vec3, him: Vec3, faithful: bool, radius: f32, dt: f32) -> Vec3 {
    let to = him - d * him.dot(d);
    let Some(to) = to.try_normalize() else { return heading };
    let ahead = heading.dot(to);
    if !faithful && (ahead < 0.0 || sphere::arc_dist(d, him, radius) > SEES) {
        return heading;
    }
    let turn = ahead.clamp(-1.0, 1.0).acos().min(if faithful { FAITHFUL } else { PASSING } * dt);
    // (dead astern there is no nearer side: it takes the left)
    let axis = heading.cross(to).try_normalize().unwrap_or(d);
    let h = Quat::from_axis_angle(axis, turn) * heading;
    (h - d * h.dot(d)).normalize_or(heading)
}

/// How far on it is, whether it sees him, and whether he has it.
#[allow(clippy::type_complexity)]
pub(super) fn come_home(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    mut out: Query<(Entity, &mut Lap, &mut Projectile, &Transform)>,
    discs: Query<(Entity, &Disc, &Transform)>,
    mut men: Query<(&Transform, &mut PlayerState), (With<Player>, Without<Echo>)>,
    mut echoes: Query<(&Transform, &mut Echo), Without<Player>>,
    mut caught: MessageWriter<Caught>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    // where whoever threw it is, unless he is in no state to catch anything
    let him = |who: Entity| -> Option<Vec3> {
        let up = men.get(who).ok().filter(|(_, ps)| !ps.dead).map(|(tf, _)| tf.translation);
        up.or_else(|| echoes.get(who).ok().filter(|(_, e)| !e.sheet.dead).map(|(tf, _)| tf.translation))
    };
    let within = |shot: Vec3, him: Vec3| {
        let (d, h) = (shot.normalize_or(Vec3::Y), him.normalize_or(Vec3::Y));
        sphere::arc_dist(d, h, planet.radius) < REACH && (him.length() - shot.length()).abs() < REACH_UP
    };
    let mut got: Vec<(Entity, WeaponKind, Vec3)> = Vec::new();
    for (e, mut lap, mut p, tf) in &mut out {
        lap.flown += p.speed * dt;
        if lap.round() < LOOKS {
            continue;
        }
        let home = him(p.owner);
        if let Some(h) = home {
            if within(tf.translation, h) {
                got.push((p.owner, p.weapon, h));
                commands.entity(e).despawn();
                continue;
            }
            p.heading = homeward(p.dir, p.heading, h.normalize_or(Vec3::Y), lap.faithful, planet.radius, dt);
        }
        // once round, and he is nowhere near: it comes down, as it would anywhere (and may skip)
        let after_him = home.is_some_and(|h| {
            let h = h.normalize_or(Vec3::Y);
            lap.faithful || (sphere::arc_dist(p.dir, h, planet.radius) < SEES && p.heading.dot(h) > 0.0)
        });
        if lap.round() > if after_him { FURTHEST } else { 1.0 } {
            p.life = 0.0;
            commands.entity(e).remove::<Lap>();
        }
    }
    for (e, d, tf) in &discs {
        if d.travelled > d.lap * LOOKS {
            if let Some(h) = him(d.owner).filter(|h| within(tf.translation, *h)) {
                got.push((d.owner, d.weapon, h));
                commands.entity(e).despawn();
            }
        }
    }
    for (who, weapon, at) in got {
        // ready at once: on the host for whoever it is, on a joiner's machine for his own guess at it
        let ready = |ps: &mut PlayerState| {
            if let Some(w) = ps.weapons.iter_mut().find(|w| w.kind == weapon) {
                w.cd = 0.0;
            }
        };
        if let Ok((_, mut ps)) = men.get_mut(who) {
            ready(&mut *ps);
        } else if let Ok((_, mut e)) = echoes.get_mut(who) {
            ready(&mut e.sheet);
        }
        caught.write(Caught { who, weapon });
        commands.write_message(SfxAt::of(who, Sfx::Caught, at));
        let up = at.normalize_or(Vec3::Y);
        fx::draw(&mut commands, move |b| b.of(who, |b| smack(b, at + up * 0.35, up)));
    }
}

/// Leather on steel. (Gold and cream: it is his.)
fn smack(b: &mut Bits, at: Vec3, up: Vec3) {
    b.glint(at, 0.85, 0.16, GOLD * 2.6);
    let (t, s) = sphere::tangent_frame(up);
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU + 0.3;
        let v = (t * a.cos() + s * a.sin() + up * 0.8) * 5.5;
        b.add(Bit::new(Shape::Spark, at, up, 0.11, 0.24, WHITE_HOT).to(GOLD).vel(v).drag(4.0).falls(6.0).filler());
    }
}

/// A beam's lane goes right round. How far along it from `up` toward `heading` somebody at `d` is,
/// and how far beside it (m).
pub fn along(up: Vec3, heading: Vec3, d: Vec3, radius: f32) -> (f32, f32) {
    let heading = (heading - up * heading.dot(up)).normalize_or(Vec3::X);
    let beside = d.dot(up.cross(heading)).clamp(-1.0, 1.0).asin().abs() * radius;
    (d.dot(heading).atan2(d.dot(up)).rem_euclid(TAU) * radius, beside)
}

/// How long a beam of `range` metres is here, and what it is worth `along` it.
pub fn ring(kind: PlanetKind, weapon: WeaponKind, radius: f32) -> Option<f32> {
    (on(kind) && comes(weapon) == Comes::Ring).then_some(TAU * radius)
}

pub fn worth(along: f32, range: f32) -> f32 {
    if along <= range { 1.0 } else { RING_WORTH }
}

/// A meatball has landed on a marble. (On top of spaghetti, all covered with cheese...)
pub fn roll_on(commands: &mut Commands, planet: &CurrentPlanet, m: &Meatball, out: usize) {
    if !on(planet.kind) || out >= MOST {
        return;
    }
    // (on, the way it came: away from where it was thrown)
    let back = m.from - m.to * m.from.dot(m.to);
    let heading = (-back).normalize_or(sphere::tangent_frame(m.to).0);
    let lap = Lap::new(planet.radius, false);
    let size = m.size * ROLL_SIZE;
    commands.spawn((
        Projectile {
            owner: m.owner,
            weapon: m.weapon,
            dir: m.to,
            heading,
            speed: ROLL_SPEED,
            damage: m.damage * ROLL_WORTH,
            pierce: ROLL_PIERCE,
            life: lap.once * FURTHEST / ROLL_SPEED,
            size,
            kind: ProjKind::Straight,
            hit_cd: HashMap::new(),
            bounces: 0,
            hop: 0.0,
        },
        lap,
        Transform::from_translation(planet.surface_point(m.to) + m.to * LOW).with_scale(Vec3::splat(size)),
        Visibility::default(),
        StageScoped,
    ));
}

pub fn self_check() -> Result<(), String> {
    let radius = super::RADIUS;
    // How often does it find him? He stands, or runs on for as long as it is under way, in any direction.
    let fly = |speed: f32, pace: f32, way: f32, faithful: bool| -> Option<f32> {
        let dt = 1.0 / 60.0;
        let r = radius + LOW;
        let (mut d, mut h) = (Vec3::Y, Vec3::NEG_Z);
        let (mut man, mut goes) = (Vec3::Y, Vec3::new(way.sin(), 0.0, -way.cos()));
        let mut lap = Lap::new(radius, faithful);
        while lap.round() < FURTHEST {
            let (nd, nh) = sphere::advance(d, h * speed, r, dt);
            (d, h) = (nd, nh.normalize_or_zero());
            if pace > 0.0 {
                let (nd, nh) = sphere::advance(man, goes * pace, radius, dt);
                (man, goes) = (nd, nh.normalize_or_zero());
            }
            lap.flown += speed * dt;
            if lap.round() < LOOKS {
                continue;
            }
            if sphere::arc_dist(d, man, radius) < REACH {
                return Some(lap.round());
            }
            h = homeward(d, h, man, faithful, radius, dt);
            let sees = faithful || (sphere::arc_dist(d, man, radius) < SEES && h.dot(man) > 0.0);
            if lap.round() > 1.0 && !sees {
                return None;
            }
        }
        None
    };
    for kind in WeaponKind::all() {
        let speed = match kind.def().behavior {
            Behavior::MeleeArc { .. } => WRENCH_SPEED,
            Behavior::Shot { speed, .. } | Behavior::Seek { speed, .. } | Behavior::Boomerang { speed, .. } | Behavior::Rocket { speed, .. } => speed,
            _ => continue,
        };
        let faithful = match comes(kind) {
            Comes::Home => true,
            Comes::Round => false,
            c => return Err(format!("{kind:?} flies, and on Pebble it {c:?}")),
        };
        if fly(speed, 0.0, 0.0, faithful).is_none() {
            return Err(format!("{kind:?} does not come back to somebody who stood still for it"));
        }
        let run = crate::config::PLAYER_RUN_SPEED;
        let n = (0..24).filter(|i| fly(speed, run, *i as f32 / 24.0 * TAU, faithful).is_some()).count();
        if n < if faithful { 23 } else { 9 } || (!faithful && n > 24) {
            return Err(format!("{kind:?} comes back to {n} of 24 who ran on"));
        }
    }
    // somebody behind him on a beam's lane is nearly all the way along it
    let (a, b) = along(Vec3::Y, Vec3::X, sphere::offset_dir(Vec3::Y, Vec3::NEG_X, 5.0, radius), radius);
    if (a - (TAU * radius - 5.0)).abs() > 0.01 || b > 0.01 {
        return Err(format!("five metres behind him is {a:.2} m along his beam and {b:.2} beside it"));
    }
    // ...and nobody anywhere else is asked to come round
    if PlanetKind::ALL.iter().filter(|k| on(**k)).count() != 1 {
        return Err("things come round on more worlds than one".into());
    }
    Ok(())
}
