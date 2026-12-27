//! `--headless 4200 --pebble --planet pebble`, alone or with `--coop2`: what only happens here, done to every
//! astronaut there is, one thing after another, and held to what it promises.
//!
//! * what he throws comes round, and he has it: the wrench every time, and it is ready the moment he has;
//! * the train bowls him over: up, out of its way, a little hurt, once;
//! * it goes through the horde like a ball through skittles;
//! * whoever slides into the back of it is handed up, stands on the roof and goes where it goes; and the
//!   bridge wipes him off it before he has been once round;
//! * its rail has no end: he goes more than once round on it and is never set down.

use super::round::{Caught, Lap, MOST};
use super::train::{on_track, way_at, Timetable, LAP, LONG};
use crate::config::PLAYER_RUN_SPEED;
use crate::content::enemies::EnemyKind;
use crate::content::weapons::WeaponKind;
use crate::enemies::{Enemy, EnemyAssets};
use crate::planet::CurrentPlanet;
use crate::player::{Player, PlayerId};
use crate::run::{PlayerState, WeaponInstance};
use crate::techs::MoveTech;
use bevy::prelude::*;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Scene {
    Lands,
    Catches,
    Bowled,
    Skittles,
    Roof,
    ForEver,
}

/// What is done, and for how many seconds at the most.
const SCENES: [(Scene, f32); 6] = [(Scene::Lands, 1.0), (Scene::Catches, 15.0), (Scene::Bowled, 4.0), (Scene::Skittles, 5.0), (Scene::Roof, 24.0), (Scene::ForEver, 13.0)];
/// What he throws: something he swings, something that comes back anywhere, something that is only passing.
const HANDS: [WeaponKind; 3] = [WeaponKind::Wrench, WeaponKind::Boomerang, WeaponKind::LaserPistol];

/// He stands still on the roof, to within how far the train goes in a tick and a half (m).
const DRIFTS: f32 = 0.48;

#[derive(Default, Clone, Copy)]
struct Man {
    /// As it was when the scene began: bowled over, handed up, wiped off; rails caught, metres on them.
    was: ([u32; 3], u32, f32),
    peak: f32,
    cost: f32,
    /// How far behind the nose he stands on the roof, and how far that has ever wandered.
    stood: Option<f32>,
    drifted: f32,
    /// Seconds on the roof, and in the scene until he had been wiped off it.
    on: f32,
    wiped: Option<f32>,
}

#[derive(Resource, Default)]
pub struct PebbleProbe {
    on: bool,
    /// `bot_drive` keeps its hands off.
    pub holding: bool,
    scene: usize,
    secs: f32,
    men: HashMap<u8, Man>,
    /// How often each has caught what, and how often it was not ready then.
    caught: HashMap<(u8, WeaponKind), (u32, u32)>,
    /// The most that one of them had going round at once.
    most: usize,
    pins: Vec<Entity>,
    /// Whom each has to swing at, and where that one stands, however hard he is hit.
    held: Vec<(Entity, Vec3)>,
    /// How everybody got to where he is in the scene with the roof: said if it goes wrong.
    way: Vec<String>,
    states: HashMap<u8, (bool, bool, bool)>,
    ok: Vec<String>,
    fail: Vec<String>,
}

pub fn register(app: &mut App) {
    let on = std::env::args().any(|a| a == "--pebble");
    app.insert_resource(PebbleProbe { on, holding: on, ..default() }).add_systems(
        Update,
        (act_out.before(crate::player::player_physics).before(crate::combat::apply_player_hits), look_on.after(crate::player::player_physics).after(super::round::come_home))
            .run_if(|p: Res<PebbleProbe>| p.on)
            .run_if(crate::playing),
    );
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn act_out(
    mut commands: Commands,
    time: Res<Time>,
    mut probe: ResMut<PebbleProbe>,
    (planet, timetable, assets): (Res<CurrentPlanet>, Res<Timetable>, Res<EnemyAssets>),
    mut crowd: Query<(Entity, &mut Enemy)>,
    mut men: Query<(&PlayerId, &mut Player, &mut PlayerState, &mut MoveTech)>,
) {
    let p = &mut *probe;
    if p.scene >= SCENES.len() {
        p.holding = false;
        // (he is still wanted at the end, for the last look at everybody's bodies)
        for (.., mut ps, _) in &mut men {
            ps.hp = ps.stats.max_hp;
        }
        return;
    }
    let Some(train) = timetable.train(&planet) else {
        p.fail.push("there is no train on this world".into());
        p.scene = SCENES.len();
        return;
    };
    let (scene, whole) = SCENES[p.scene];
    let begins = p.secs == 0.0;
    p.secs += time.delta_secs();
    let mut rng = rand::thread_rng();
    for (pid, mut m, mut ps, mut tech) in &mut men {
        let who = format!("player {}", pid.0);
        let man = p.men.entry(pid.0).or_default();
        man.cost += ps.stats.max_hp - ps.hp;
        ps.hp = ps.stats.max_hp;
        ps.grace = 0.0;
        if begins {
            *man = Man { was: ([tech.train.bowled, tech.train.lifted, tech.train.wiped], tech.grinds, tech.grind_m), ..default() };
            tech.cancel_moves();
            tech.grind_cd = 0.0;
        }
        // (one behind the other)
        let apart = pid.0 as f32 * 3.0;
        let put = |m: &mut Player, s: f32, fast: f32| {
            (m.dir, m.facing) = (on_track(s), way_at(s));
            (m.height, m.vel_r, m.grounded, m.vel_t) = (0.0, 0.0, true, way_at(s) * fast);
            m.climb = planet.terrain.slope(m.dir, planet.radius).dot(m.vel_t);
        };
        match scene {
            Scene::Lands => m.vel_t = Vec3::ZERO,
            Scene::Catches => {
                if begins {
                    ps.weapons = HANDS.iter().map(|&kind| WeaponInstance { kind, level: 1, cd: 0.0 }).collect();
                    // (and somebody to swing at, who will still be there when it gets back)
                    let there = crate::sphere::offset_dir(m.dir, m.facing, 2.2, planet.radius);
                    p.held.push((crate::enemies::spawn_enemy(&mut commands, &assets, &planet, EnemyKind::Bruiser, there, false, 1.0e5, 0.0, &mut rng), there));
                }
                m.vel_t = Vec3::ZERO;
            }
            Scene::Bowled => {
                if begins {
                    put(&mut *m, train.nose + 9.0 + apart, 0.0);
                } else if tech.train.bowled == man.was.0[0] {
                    m.vel_t = Vec3::ZERO;
                }
            }
            Scene::Skittles => {
                // (out of the way, and nobody helps)
                m.vel_t = Vec3::ZERO;
                if begins {
                    m.dir = on_track(train.nose + LAP * 0.5);
                    m.dir = (m.dir + super::train::beside_it() * 0.35).normalize();
                    ps.weapons.clear();
                }
            }
            Scene::Roof => {
                if begins {
                    put(&mut *m, train.nose - LONG - 6.0 - apart, PLAYER_RUN_SPEED * 1.5);
                    m.slide_timer = crate::config::SLIDE_TIME;
                }
                if tech.train.on {
                    m.vel_t = Vec3::ZERO;
                } else if tech.train.wiped > man.was.0[2] && m.grounded {
                    m.vel_t = Vec3::ZERO;
                }
            }
            Scene::ForEver => {
                if begins {
                    put(&mut *m, train.nose + 16.0 + apart, PLAYER_RUN_SPEED * 1.5);
                    m.slide_timer = crate::config::SLIDE_TIME;
                }
                if tech.grind.is_none() && p.secs > 0.5 {
                    m.vel_t = Vec3::ZERO;
                }
            }
        }
        if p.secs < whole {
            continue;
        }
        // ---- and that was that ----
        let since = |i: usize, now: u32| now - man.was.0[i];
        let mut say = |good: bool, what: String| if good { p.ok.push(what) } else { p.fail.push(what) };
        match scene {
            Scene::Lands | Scene::Skittles => {}
            Scene::Catches => {
                let had = |k: WeaponKind| p.caught.get(&(pid.0, k)).copied().unwrap_or_default();
                let [wrench, boomerang, laser] = HANDS.map(had);
                let late = wrench.1 + boomerang.1 + laser.1;
                say(
                    wrench.0 >= 2 && boomerang.0 >= 1 && late == 0,
                    format!("{who}: caught his wrench {} times, his boomerang {}, a shot of his own {}; not ready then: {late}", wrench.0, boomerang.0, laser.0),
                );
            }
            Scene::Bowled => {
                let n = since(0, tech.train.bowled);
                say(n == 1 && man.peak > 3.5 && man.cost > 1.0 && man.cost < 0.35 * ps.stats.max_hp, format!("{who}: bowled over {n} times, {:.1} m up, and it cost him {:.0}", man.peak, man.cost));
            }
            Scene::Roof => {
                let (up, off) = (since(1, tech.train.lifted), since(2, tech.train.wiped));
                say(
                    up >= 1 && off >= 1 && man.on > 1.0 && man.drifted < DRIFTS && man.wiped.is_some_and(|t| t < 16.0),
                    format!("{who}: handed up {up} times, on the roof {:.1} s (he slid {:.2} m on it standing still), wiped off {off} times, first after {:?} s", man.on, man.drifted, man.wiped),
                );
            }
            Scene::ForEver => {
                let (caught, far) = (tech.grinds - man.was.1, tech.grind_m - man.was.2);
                say(far > LAP * 1.05 && caught == 1, format!("{who}: {far:.0} m on a rail of {LAP:.0}, set down {} times", caught.saturating_sub(1)));
            }
        }
    }
    // (nobody who is there for that gets out of the way; and nobody else has a hand in it)
    for (e, _) in &crowd {
        commands.entity(e).try_insert(crate::enemies::Stunned { secs: 0.2 });
    }
    if matches!(scene, Scene::Catches | Scene::Skittles) {
        for (e, there) in &p.held {
            if let Ok((_, mut b)) = crowd.get_mut(*e) {
                b.dir = *there;
            }
        }
    }
    // ---- twelve of them on its track, two by two ----
    if scene == Scene::Skittles {
        if begins {
            for i in 0..12 {
                let s = train.nose + 14.0 + 1.6 * (i / 2) as f32;
                let d = (on_track(s) + super::train::beside_it() * if i % 2 == 0 { 0.022 } else { -0.022 }).normalize();
                let pin = crate::enemies::spawn_enemy(&mut commands, &assets, &planet, EnemyKind::Bruiser, d, false, 1.0, 0.0, &mut rng);
                // (three hundred others would elbow them off it)
                p.held.push((pin, d));
                p.pins.push(pin);
            }
        }
        if p.secs >= whole {
            let stand = p.pins.iter().filter(|e| crowd.get(**e).is_ok_and(|(_, e)| e.hp >= e.max_hp)).count();
            let said = format!("of twelve on its track {} went over", 12 - stand);
            if stand <= 3 { p.ok.push(said) } else { p.fail.push(said) }
        }
    }
    if p.secs >= whole {
        (p.scene, p.secs) = (p.scene + 1, 0.0);
    }
}

/// And what came of it, in the same tick.
#[allow(clippy::type_complexity)]
fn look_on(
    time: Res<Time>,
    mut probe: ResMut<PebbleProbe>,
    (planet, timetable): (Res<CurrentPlanet>, Res<Timetable>),
    mut caught: MessageReader<Caught>,
    men: Query<(Entity, &PlayerId, &Player, &PlayerState, &MoveTech)>,
    out: Query<&crate::combat::Projectile, With<Lap>>,
) {
    let p = &mut *probe;
    for c in caught.read() {
        let Ok((_, pid, _, ps, _)) = men.get(c.who) else { continue };
        let n = p.caught.entry((pid.0, c.weapon)).or_default();
        n.0 += 1;
        n.1 += u32::from(ps.weapons.iter().any(|w| w.kind == c.weapon && w.cd > 0.0));
    }
    let Some((Some(train), scene)) = SCENES.get(p.scene).map(|s| (timetable.train(&planet), s.0)) else { return };
    let dt = time.delta_secs();
    for (e, pid, m, _, tech) in &men {
        p.most = p.most.max(out.iter().filter(|s| s.owner == e).count());
        let secs = p.secs;
        let man = p.men.entry(pid.0).or_default();
        man.peak = man.peak.max(m.height);
        if scene != Scene::Roof {
            continue;
        }
        if tech.train.wiped > man.was.0[2] {
            man.wiped.get_or_insert(secs);
        }
        let back = (train.nose - super::train::from_track(m.dir).0).rem_euclid(LAP);
        let state = (tech.grind.is_some(), tech.train.on, m.grounded);
        if p.states.insert(pid.0, state) != Some(state) {
            let [bowled, lifted, wiped] = [tech.train.bowled, tech.train.lifted, tech.train.wiped];
            p.way.push(format!("  at {secs:.2} s player {} is {back:.1} m behind its nose, {:.1} m up, {:.1} m/s, on a rail {}, on the roof {}, on his feet {} ({bowled} bowled, {lifted} up, {wiped} wiped)", pid.0, m.height, m.vel_t.length(), state.0, state.1, state.2));
        }
        if tech.train.on && m.grounded {
            man.on += dt;
            let stood = *man.stood.get_or_insert(back);
            man.drifted = man.drifted.max((back - stood).abs());
        } else {
            man.stood = None;
        }
    }
}

/// What came of it all; false if some of it did not.
pub fn report(world: &mut World) -> bool {
    let p = world.resource::<PebbleProbe>();
    if !p.on {
        return true;
    }
    for l in &p.ok {
        println!("PEBBLE OK: {l}");
    }
    let mut fail = p.fail.clone();
    if p.scene < SCENES.len() {
        fail.push(format!("the run ended in the middle of {:?}; it takes {:.0} s", SCENES[p.scene].0, SCENES.iter().map(|s| s.1).sum::<f32>()));
    }
    if p.most > MOST {
        fail.push(format!("somebody had {} things going round at once, and {MOST} is the most there is", p.most));
    }
    println!("PEBBLE: {} things of one man's going round at once, at most", p.most);
    if !fail.is_empty() {
        p.way.iter().for_each(|l| println!("{l}"));
    }
    fail.iter().for_each(|l| println!("PEBBLE FAIL: {l}"));
    fail.is_empty()
}
