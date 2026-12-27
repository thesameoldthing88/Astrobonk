//! `--headless 1200 --event <name>`, alone or with `--coop2`: the event that was asked for, on a real
//! stage with a real horde, with every astronaut put where it happens, and held to what it
//! promises. (When there is to be one, on two hundred seeds, is `events::self_check`'s; so is
//! everything that can be asked of a table.)
//!
//! * all of them: it begins once, three seconds after the landing, lasts as long as it says it will and
//!   is gone.
//! * `eclipse`: the horde stands still while it looks up; then it is night wherever one stands, and
//!   when it is over it is not.
//! * `stars`: the squad is never without one for more than two seconds, each of them has its whole
//!   warning, whoever stays in a ring is hit, and there is gold in the hole.
//! * `storm`: nobody can aim at whoever stands in it, and at whoever does not anybody can.
//! * `devils`: whoever touches one goes up as high as a house and a half, takes his time coming down
//!   and has not been hurt by it.
//! * `bloom`: every cap on the planet has gone off, though nobody touched one on purpose.
//! * `whiteout`: while they go by nobody is hurt and nobody moves.
//! * `recess`: for six seconds nobody of the horde goes anywhere of his own accord, or hurts anybody; the
//!   ball that falls then is kicked once, bowls them over on its way round, and throws whoever is in its
//!   way and does not hurt him.
//! * `hiccups`: six times the horde goes up, and whoever is standing with it, four metres and more; whoever
//!   was in the air already stays as high as he was; and what is hit up there takes it twice.
//! * with `--boss NAME` as well (one of that world's small ones): his fight stands while they all look.
//!
//! `--headless 1200 --event <name> --loose` puts nobody anywhere and holds nobody to anything: what it
//! does to a run (`tools/dev/pace.sh`).
//!
//! `--headless 3600 --skies` is a whole stage with nothing asked for ([`Skies`]).

use crate::daynight::Sun;
use crate::enemies::{Boss, Enemy};
use crate::events::{self, devils, eclipse, Event, EventFx, EventFxMsg, EventKind};
use crate::events_world::{DustStorm, InStorm};
use crate::gimmicks::{GimmickTelemetry, WorldFlora};
use crate::messages::PlayerHitMsg;
use crate::pickups::{Pickup, PickupKind};
use crate::planet::CurrentPlanet;
use crate::player::{Player, PlayerId};
use crate::run::{PlayerState, RunState};
use crate::sphere;
use crate::techs::MoveTech;
use bevy::prelude::*;
use std::collections::HashMap;

/// What became of one astronaut.
#[derive(Default, Clone)]
struct Man {
    /// Held here until this second of it.
    pin: Option<(Vec3, f32)>,
    /// How often what he was put in the way of has got him, and what that cost him.
    got: u32,
    cost: f32,
    /// Ticks in which that is still to be seen (a blow may land in one and be felt in the next).
    sore: u32,
    /// A devil: thrown, how high, and seconds until he was down again (of the first time: nobody
    /// here gets out of its way, and it comes after him).
    thrown: bool,
    down: bool,
    peak: f32,
    aloft: f32,
    /// The storm: ticks inside it and outside it, and how many of them said so.
    inside: (u32, u32),
    outside: (u32, u32),
    /// Health lost while everybody had his hands off.
    truce: f32,
}

#[derive(Resource, Default)]
pub struct EventProbe {
    kind: Option<EventKind>,
    /// Seconds since the landing.
    secs: f32,
    /// What has begun, and when.
    began: Vec<(EventKind, f32)>,
    seed: Option<u32>,
    /// How long it was seen, and how long it had said it would be.
    lasted: f32,
    whole: f32,
    men: HashMap<u8, Man>,
    /// Seconds of the event at which a star was sent to somebody, and the warning it came with.
    sent: Vec<(f32, f32)>,
    shards: u32,
    /// Where each of the horde stood as the spell fell on it, and how far it has got since.
    stood: HashMap<Entity, (Vec3, f32)>,
    /// Places where it was day in the middle of an eclipse.
    lit: u32,
    looked: bool,
    /// The most of the horde that was in the air at once.
    flew: usize,
    // ---- PEBBLE (P15) ----
    /// How high each man was, at most, after each of the six hiccups; and how high the ball threw him.
    hops: HashMap<u8, [f32; 6]>,
    tossed: HashMap<u8, f32>,
    /// A boss who was about while they all looked up: what his clock said a tick ago, and how far it
    /// has got since, of the ticks in which it should have stood (they look up more than once).
    fights: HashMap<Entity, (Option<f32>, f32)>,
}

impl EventProbe {
    pub fn forced() -> Self {
        Self { kind: events::forced().filter(|_| !std::env::args().any(|a| a == "--loose")), ..default() }
    }
    pub fn on(p: Res<EventProbe>) -> bool {
        p.kind.is_some()
    }
}

/// Everybody to his place.
#[allow(clippy::type_complexity)]
pub fn event_probe_stage(
    mut probe: ResMut<EventProbe>,
    event: Res<Event>,
    planet: Res<CurrentPlanet>,
    storm: Res<DustStorm>,
    mut told: MessageReader<EventFxMsg>,
    rings: Query<&crate::enemies::Telegraph>,
    falling: Query<&events::stars::FallingStar>,
    mut q: Query<(&PlayerId, &mut Player, &mut PlayerState, &mut crate::items::ItemProcs, &MoveTech)>,
    lane: Res<events::recess::Lane>,
) {
    let Some(on) = event.now().copied() else {
        told.clear();
        return;
    };
    let r = planet.radius;
    let sent = told.read().filter(|m| !m.from_wire);
    probe.sent.extend(sent.filter_map(|m| if let EventFx::Star { secs, .. } = m.fx { Some((on.age, secs)) } else { None }));
    // (one that somebody could not have seen in time does nobody any harm, and proves nothing)
    let stars: Vec<(Vec3, f32)> = rings
        .iter()
        .filter(|t| t.damage > 0.0 && t.timer > 0.8 && falling.iter().any(|s| s.dir.dot(t.dir) > 0.999_99))
        .map(|t| (t.dir, t.timer))
        .collect();
    for (pid, mut p, mut ps, mut procs, tech) in &mut q {
        let man = probe.men.entry(pid.0).or_default();
        let nth = pid.0 as usize;
        // (nobody here dies of anything else, and whatever he loses is lost in this one tick)
        ps.hp = ps.stats.max_hp;
        let out = |from: Vec3, metres: f32| sphere::offset_dir(from, sphere::tangent_frame(from).0, metres, r);
        let place = match on.kind {
            EventKind::Stars => {
                if man.pin.is_none() && on.age > 5.0 && !stars.is_empty() {
                    let (dir, secs) = stars[nth % stars.len()];
                    man.pin = Some((dir, on.age + secs + 0.1));
                }
                man.pin.filter(|(_, until)| on.age < *until).map(|(dir, _)| dir)
            }
            EventKind::Devils => {
                man.thrown |= tech.lofted;
                (!man.thrown && on.age > 5.0 + 2.0 * nth as f32).then(|| devils::foot(&on, nth % devils::DEVILS.len(), on.age, r, false))
            }
            EventKind::Storm if storm.active => match on.age {
                a if (6.0..12.0).contains(&a) => Some(out(storm.dir, 3.0 * nth as f32)),
                a if (14.0..18.0).contains(&a) => Some(out(storm.dir, storm.radius + 25.0 + 5.0 * nth as f32)),
                _ => None,
            },
            // each stands there as it goes, both feet on the glass: except for the fifth of them, when he
            // is in the air already
            EventKind::Hiccups => {
                let i = events::hiccups::AT.iter().position(|at| (at - 0.35..at - 0.01).contains(&on.age));
                if i == Some(4) {
                    (p.height, p.vel_r, p.grounded, p.vel_t) = (2.2, 0.0, false, Vec3::ZERO);
                    None
                } else {
                    i.map(|_| p.dir)
                }
            }
            // the first of them kicks it; and all of them get in its way while it is on its way round
            EventKind::Recess => match events::recess::kicked(&on) {
                None if on.age > 8.1 && nth == 0 => Some(sphere::offset_dir(on.at, on.north, events::recess::BIG + 0.3, r)),
                Some((_, at)) if on.age > at + 2.5 + 1.6 * nth as f32 && tech.toss_cd <= 0.0 && probe.tossed.get(&pid.0).is_none_or(|h| *h < 1.0) => {
                    let soon = events::On { age: on.age + 0.12, ..on };
                    events::recess::ball(&soon, &lane, r).filter(|b| b.rolls && b.up < 0.2).map(|b| b.dir)
                }
                _ => None,
            },
            _ => None,
        };
        // (what throws him is measured, and not what he makes of it)
        if matches!(on.kind, EventKind::Hiccups | EventKind::Recess) && !p.grounded {
            p.jumps_used = 99;
        }
        if let Some(dir) = place {
            p.dir = dir;
            p.vel_t = Vec3::ZERO;
            p.height = 0.0;
            ps.iframes = 0.0;
            procs.forget_altitude();
        }
    }
}

/// And what came of it, at the end of every tick.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn event_probe_watch(
    time: Res<Time>,
    mut probe: ResMut<EventProbe>,
    event: Res<Event>,
    run: Res<RunState>,
    planet: Res<CurrentPlanet>,
    mut blows: MessageReader<PlayerHitMsg>,
    men: Query<(Entity, &PlayerId, &Player, &PlayerState, &MoveTech, Has<InStorm>)>,
    horde: Query<(Entity, &Enemy, Has<devils::Aloft>), (Without<Boss>, Without<crate::interact::Pot>)>,
    loot: Query<&Pickup, Added<Pickup>>,
    storm: Res<DustStorm>,
) {
    let dt = time.delta_secs();
    probe.secs += dt;
    let Some(on) = event.now().copied() else {
        blows.clear();
        return;
    };
    let r = planet.radius;
    if probe.seed != Some(on.seed) {
        let at = probe.secs - on.age;
        probe.seed = Some(on.seed);
        probe.began.push((on.kind, at));
    }
    (probe.lasted, probe.whole) = (probe.lasted.max(on.age), on.secs());
    let blows: Vec<(Entity, Vec3)> = blows.read().filter(|b| b.attacker.is_none() && b.amount > 0.0).map(|b| (b.victim, b.from)).collect();
    for (e, pid, p, ps, tech, hidden) in &men {
        let lost = (ps.stats.max_hp - ps.hp).max(0.0);
        let man = probe.men.entry(pid.0).or_default();
        if let Some((dir, _)) = man.pin.filter(|(dir, _)| blows.iter().any(|(v, from)| *v == e && from.distance(planet.surface_point(*dir)) < 2.0)) {
            debug_assert!(dir.is_normalized());
            man.got += 1;
            man.sore = 2;
        }
        if man.sore > 0 {
            man.sore -= 1;
            man.cost = man.cost.max(lost);
        }
        if tech.lofted && !man.down {
            man.thrown = true;
            man.peak = man.peak.max(p.height);
            man.aloft += dt;
        }
        man.down |= man.thrown && p.grounded;
        if on.kind == EventKind::Storm && storm.active {
            let far = sphere::arc_dist(p.dir, storm.dir, r);
            // (at the edge it is anybody's guess for a tick)
            let here = if far < storm.radius - 2.0 { Some(&mut man.inside) } else if far > storm.radius + 2.0 { Some(&mut man.outside) } else { None };
            if let Some(n) = here {
                n.0 += 1;
                n.1 += u32::from(hidden);
            }
        }
        if event.truce() {
            man.truce += lost;
        }
        if on.kind == EventKind::Hiccups {
            let hops = probe.hops.entry(pid.0).or_default();
            if let Some(i) = events::hiccups::AT.iter().rposition(|at| on.age > at + 0.05 && on.age < at + 1.5) {
                hops[i] = hops[i].max(p.height);
            }
        }
        if on.kind == EventKind::Recess && events::recess::kicked(&on).is_some_and(|k| on.age > k.1 + 2.0) && tech.toss_cd > 0.0 {
            let h = probe.tossed.entry(pid.0).or_default();
            *h = h.max(p.height);
        }
    }
    match on.kind {
        EventKind::Stars => {
            let landed = loot.iter().filter(|c| matches!(c.kind, PickupKind::Gold(n) if n >= crate::config::STAR_GOLD.0)).count();
            probe.shards += landed as u32;
        }
        EventKind::Devils => probe.flew = probe.flew.max(horde.iter().filter(|h| h.2).count()),
        EventKind::Eclipse if on.age > 12.0 && !probe.looked => {
            probe.looked = true;
            let sun = Sun::of(&run);
            probe.lit = (0..64).filter(|i| !sun.is_night(sphere::hash_dir(5, *i))).count() as u32;
        }
        _ => {}
    }
    // (a recess has them stand twice, once at its beginning and once when the bell goes again, and in between they walk)
    if event.spellbound() && on.age < 15.0 && (on.kind != EventKind::Recess || event.truce()) {
        for (e, en, _) in &horde {
            // (whoever has been knocked about has every right to be somewhere else, and stays out of
            // it. `f32::max` forgets about a NAN: this does not)
            let was = probe.stood.entry(e).or_insert((en.dir, 0.0));
            let before = was.1;
            was.1 = if was.1.is_nan() || en.knock.length() > 0.05 { f32::NAN } else { was.1.max(sphere::arc_dist(was.0, en.dir, r)) };
            // (who, and when: the first question of whoever finds this test red)
            if before <= 0.25 && was.1 > 0.25 {
                println!("  EVENT a {:?} has gone {:.2} m at {:.1} s, {:.1} m from the nearest of us", en.kind, was.1, on.age, men.iter().map(|m| sphere::arc_dist(m.2.dir, en.dir, r)).fold(f32::MAX, f32::min));
            }
        }
    }
}

/// Whoever has a fight on when everybody looks up looks up as well.
pub fn event_probe_fights(mut probe: ResMut<EventProbe>, event: Res<Event>, q: Query<(Entity, &crate::bosses::Fight)>) {
    if !event.spellbound() {
        probe.fights.values_mut().for_each(|f| f.0 = None);
        return;
    }
    for (id, f) in &q {
        let was = probe.fights.entry(id).or_default();
        was.1 += was.0.map_or(0.0, |then| f.clock - then);
        was.0 = Some(f.clock);
    }
}

pub fn report(world: &mut World) -> bool {
    let (over, shade) = (world.resource::<Event>().now().is_none(), world.resource::<RunState>().shade);
    let (pops, caps) = (world.resource::<GimmickTelemetry>().spore_pops, world.resource::<WorldFlora>().plants.len() as u32);
    let (hic, ball) = (world.resource::<events::hiccups::Tally>().clone(), world.resource::<events::recess::Tally>().clone());
    let probe = world.resource::<EventProbe>();
    let Some(kind) = probe.kind else { return true };
    let row = kind.row();
    let mut bad: Vec<String> = Vec::new();
    let mut said: Vec<String> = Vec::new();
    match probe.began.as_slice() {
        [(k, at)] if *k == kind && (2.5..5.0).contains(at) => said.push(format!("began {at:.1} s after the landing")),
        other => bad.push(format!("it was to begin once, three seconds after the landing: {other:?}")),
    }
    if probe.lasted < probe.whole - 0.2 || !over {
        bad.push(format!("it was to last {:.1} s and be gone: seen until {:.1} s, {}", probe.whole, probe.lasted, if over { "gone" } else { "still on" }));
    }
    if !probe.fights.is_empty() {
        let on = probe.fights.values().map(|f| f.1).fold(0.0, f32::max);
        said.push(format!("{} of the big ones looked up, their fights went on for {on:.2} s", probe.fights.len()));
        if on > 0.05 {
            bad.push(format!("somebody fights on while everybody looks up: {on:.2} s of it"));
        }
    }
    let mut men: Vec<(&u8, &Man)> = probe.men.iter().collect();
    men.sort_by_key(|(id, _)| **id);
    let spell = || {
        let mut far: Vec<f32> = probe.stood.values().map(|s| s.1).filter(|d| d.is_finite()).collect();
        far.sort_by(f32::total_cmp);
        (far.len(), far.get(far.len() * 9 / 10).copied().unwrap_or(0.0))
    };
    match kind {
        EventKind::Eclipse => {
            let (n, far) = spell();
            said.push(format!("{n} of the horde stood and looked up (nine in ten within {far:.2} m), then it was dark in {} of 64 places", 64 - probe.lit));
            if n < 8 || far > 0.25 {
                bad.push("the horde does not stand still to look".into());
            }
            if !probe.looked || probe.lit > 0 || shade > 0.0 {
                bad.push(format!("the dark: {} places lit in the middle of it, {shade:.2} of it left at the end", probe.lit));
            }
            if eclipse::shade(row.secs) > 0.0 {
                bad.push("the light is not given back".into());
            }
        }
        EventKind::Stars => {
            let gap = probe.sent.windows(2).map(|w| w[1].0 - w[0].0).fold(0.0, f32::max);
            let short = probe.sent.iter().map(|s| s.1).fold(f32::MAX, f32::min);
            said.push(format!("{} sent to the squad, at most {gap:.1} s apart, {short:.2} s of warning at least; {} left gold", probe.sent.len(), probe.shards));
            if probe.sent.len() < 8 || gap > 2.05 || short < 1.6 {
                bad.push("too few of them, too far apart, or without their warning".into());
            }
            if probe.shards < 8 {
                bad.push("there is nothing in the holes".into());
            }
            for (id, m) in &men {
                said.push(format!("P{id} stood in a ring and lost {:.0}", m.cost));
                if m.got == 0 || m.cost < 8.0 {
                    bad.push(format!("P{id} stood in a ring until it landed, and was hit {} times for {:.1}", m.got, m.cost));
                }
            }
        }
        EventKind::Storm => {
            for (id, m) in &men {
                said.push(format!("P{id} hidden {}/{} ticks inside, {}/{} outside", m.inside.1, m.inside.0, m.outside.1, m.outside.0));
                if m.inside.0 < 60 || m.outside.0 < 60 || m.inside.1 + 4 < m.inside.0 || m.outside.1 > 4 {
                    bad.push(format!("P{id} is not hidden by the storm, or by nothing"));
                }
            }
        }
        EventKind::Devils => {
            said.push(format!("{} of the horde in the air at once", probe.flew));
            for (id, m) in &men {
                said.push(format!("P{id} thrown {:.1} m up, {:.1} s in the air", m.peak, m.aloft));
                if !m.thrown || !(12.0..19.0).contains(&m.peak) || m.aloft < 2.4 {
                    bad.push(format!("P{id} was put in the way of one: thrown {}, {:.1} m, {:.1} s", m.thrown, m.peak, m.aloft));
                }
            }
        }
        EventKind::Bloom => {
            said.push(format!("{pops} bursts of {caps} caps"));
            if caps == 0 || pops < caps {
                bad.push("the wave has left some of them standing".into());
            }
        }
        EventKind::Whiteout => {
            let (n, far) = spell();
            said.push(format!("{n} of the horde stood and watched (nine in ten within {far:.2} m)"));
            if n < 8 || far > 0.25 {
                bad.push("the horde does not stand still to watch".into());
            }
            for (id, m) in &men {
                if m.truce > 0.0 {
                    bad.push(format!("P{id} was hurt while they went by ({:.1})", m.truce));
                }
            }
        }
        // ---- PEBBLE (P15) ----
        EventKind::Hiccups => {
            let least = hic.went.iter().copied().min().unwrap_or(0);
            said.push(format!("{:?} of the horde went up, {} blows counted twice", hic.went, hic.twice));
            if least < 6 || hic.twice == 0 {
                bad.push("they do not all go up, or it makes no difference".into());
            }
            for (id, m) in &men {
                let hops = probe.hops.get(id).copied().unwrap_or_default();
                said.push(format!("P{id} went {hops:.1?} m up"));
                let (five, fifth) = (hops.iter().enumerate().filter(|(i, h)| *i != 4 && (3.4..5.4).contains(*h)).count(), hops[4]);
                if five < 5 || !(0.5..2.6).contains(&fifth) {
                    bad.push(format!("P{id} was standing for five of them and in the air for the fifth: {hops:.1?} m"));
                }
                if m.truce > 0.0 {
                    bad.push(format!("P{id} was hurt in a truce nobody has declared"));
                }
            }
        }
        EventKind::Recess => {
            let (n, far) = spell();
            said.push(format!("{n} of the horde played (nine in ten within {far:.2} m), the ball was kicked {} times and bowled over {}", ball.kicked, ball.bowled));
            // (they stand close at play, and go on making room for each other: an elbow, and not a step. Whoever
            // is not held at all walks ten metres in that time)
            if n < 8 || far > 1.0 {
                bad.push("the horde does not stop for it".into());
            }
            if ball.kicked != 1 || !ball.dared || ball.bowled < 4 || ball.started > 0 {
                bad.push(format!("the ball: {ball:?}"));
            }
            for (id, m) in &men {
                let high = probe.tossed.get(id).copied().unwrap_or(0.0);
                said.push(format!("P{id} was in its way, and went {high:.1} m up"));
                if !(3.5..7.5).contains(&high) || m.truce > 0.0 {
                    bad.push(format!("P{id}: {high:.1} m up, {:.1} lost in the truce", m.truce));
                }
            }
        }
    }
    println!("EVENT {}: {}", row.flag, said.join("; "));
    for b in &bad {
        println!("FAIL: {}: {b}", row.flag);
    }
    bad.is_empty()
}

// ─── a whole stage, and nothing asked for ───────────────────────────────────

/// `--skies`: a stage from the landing to the boss, with the programme that its seed has drawn up
/// and the game's own clock. The clock is turned forward wherever there is nothing to see, nobody
/// dies, and what came is held against what was promised.
#[derive(Resource, Default)]
pub struct Skies {
    asked: bool,
    /// Which, and what the clock said as it began and as it was last seen.
    shows: Vec<(EventKind, f32, f32)>,
    seed: Option<u32>,
    /// Seconds beside a living stage boss, and how many of them something else was on as well.
    boss: f32,
    both: f32,
}

impl Skies {
    pub fn asked() -> Self {
        Self { asked: std::env::args().any(|a| a == "--skies"), ..default() }
    }
    pub fn on(s: Res<Skies>) -> bool {
        s.asked
    }
}

pub fn skies_turn(time: Res<Time>, mut skies: ResMut<Skies>, event: Res<Event>, mut run: ResMut<RunState>, mut squad: Query<&mut PlayerState>) {
    /// Seconds a tick. (The programme promises that no frame is long enough to miss one, and means
    /// frames of up to a second.)
    const TURN: f32 = 0.5;
    for mut ps in &mut squad {
        ps.hp = ps.stats.max_hp;
    }
    let boss = run.boss_spawned && !run.boss_dead;
    if boss {
        skies.boss += time.delta_secs();
    }
    let Some(on) = event.now() else {
        if !run.boss_spawned {
            run.timer -= TURN;
        }
        return;
    };
    if skies.seed != Some(on.seed) {
        skies.seed = Some(on.seed);
        skies.shows.push((on.kind, run.timer, run.timer));
    }
    if let Some(s) = skies.shows.last_mut() {
        s.2 = run.timer;
    }
    if boss && on.left() > on.row().out {
        skies.both += time.delta_secs();
    }
}

pub fn skies_report(world: &mut World) -> bool {
    let skies = world.resource::<Skies>();
    if !skies.asked {
        return true;
    }
    let (here, length) = (world.resource::<CurrentPlanet>().kind, events::stage_length(world.resource::<RunState>().stage));
    let mut bad: Vec<String> = Vec::new();
    match skies.shows.as_slice() {
        [a, b] if a.0 != b.0 => {}
        other => bad.push(format!("there were to be two, and not the same one twice: {other:?}")),
    }
    for ((kind, from, to), (opens, shuts)) in skies.shows.iter().zip(events::WINDOWS) {
        if *from > opens * length || *to < shuts * length - 0.1 {
            bad.push(format!("{kind:?} from {from:.0} to {to:.0} is outside its window"));
        }
        // (a bloom is as long as its wave)
        if kind.row().world != here || *kind != EventKind::Bloom && from - to < kind.row().secs - 0.3 {
            bad.push(format!("{kind:?} is not from here, or has been cut short ({:.1} s)", from - to));
        }
    }
    if skies.boss < 5.0 || skies.both > 0.0 {
        bad.push(format!("{:.1} s beside the boss, {:.1} of them with something else on", skies.boss, skies.both));
    }
    let said: Vec<String> = skies.shows.iter().map(|(kind, from, to)| format!("{} from {:.0} to {:.0} on the clock", kind.row().flag, from, to)).collect();
    println!("SKIES {here:?}: {}; then {:.0} s of the boss by himself", said.join(", "), skies.boss);
    for b in &bad {
        println!("FAIL: skies: {b}");
    }
    bad.is_empty()
}
