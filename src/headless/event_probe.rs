//! `--headless 1200 --event <name>`, alone or with `--coop2`: the event that was asked for, on a real
//! stage with a real horde, with every astronaut put where it happens, and held to what it
//! promises. (When there is to be one, on two hundred seeds, is `events::self_check`'s; so is
//! everything that can be asked of a table.)
//!
//! * all six: it begins once, three seconds after the landing, lasts as long as it says it will and
//!   is gone.
//! * `eclipse`: the horde stands still while it looks up; then it is night wherever one stands, and
//!   when it is over it is not.
//! * `stars`: the squad is never without one for more than two seconds, each of them has its whole
//!   warning, somebody has to get out of the way of some, whoever stays in a ring is hit, and there is
//!   gold in the hole.
//! * `storm`: nobody can aim at whoever stands in it, and at whoever does not anybody can.
//! * `devils`: whoever touches one goes up as high as a house and a half, takes his time coming down
//!   and has not been hurt by it.
//! * `bloom`: every cap on the planet has gone off, though nobody touched one on purpose.
//! * `whiteout`: while they go by nobody is hurt and nobody moves.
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
    /// Stars that were sent to where he was going.
    meant: u32,
    /// A devil: thrown, how high, and seconds until he was down again, or had come down on another of
    /// them, who threw him from there (nobody here gets out of their way, and they come after him).
    thrown: bool,
    down: bool,
    again: bool,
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
) {
    let Some(on) = event.now().copied() else {
        told.clear();
        return;
    };
    let r = planet.radius;
    let sent: Vec<(Vec3, f32)> = told
        .read()
        .filter(|m| !m.from_wire)
        .filter_map(|m| if let EventFx::Star { dir, secs, .. } = m.fx { Some((dir, secs)) } else { None })
        .collect();
    probe.sent.extend(sent.iter().map(|s| (on.age, s.1)));
    // (one that somebody could not have seen in time does nobody any harm, and proves nothing)
    let stars: Vec<(Vec3, f32)> = rings
        .iter()
        .filter(|t| t.damage > 0.0 && t.timer > 0.8 && falling.iter().any(|s| s.dir.dot(t.dir) > 0.999_99))
        .map(|t| (t.dir, t.timer))
        .collect();
    for (pid, mut p, mut ps, mut procs, tech) in &mut q {
        let man = probe.men.entry(pid.0).or_default();
        let nth = pid.0 as usize;
        man.meant += sent.iter().filter(|(dir, secs)| sphere::arc_dist(sphere::advance(p.dir, p.vel_t, r, *secs).0, *dir, r) < 3.0).count() as u32;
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
            // (into the middle of one, each of them once)
            EventKind::AuroraCurtain => ((4.0 + nth as f32)..(4.2 + nth as f32)).contains(&on.age).then(|| events::aurora::in_the_way(&on, r)),
            _ => None,
        };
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
        man.again |= !man.down && man.aloft > 1.0 && tech.toss_cd >= devils::AGAIN;
        man.down |= man.again || man.thrown && p.grounded;
        if tech.lofted && !man.down {
            man.thrown = true;
            man.peak = man.peak.max(p.height);
            man.aloft += dt;
        }
        if on.kind == EventKind::Storm && storm.active {
            let far = sphere::arc_dist(p.dir, storm.dir, r);
            // (at the edge it is anybody's guess for a tick)
            let here = if far < storm.radius - 2.0 { Some(&mut man.inside) } else if far > storm.radius + 2.0 { Some(&mut man.outside) } else { None };
            if let Some(n) = here {
                n.0 += 1;
                n.1 += u32::from(hidden);
            }
        }
        if on.kind == EventKind::AuroraCurtain && ps.cold > 0.0 {
            man.cost = man.cost.max(lost);
            man.got += 1;
        }
        if event.truce() {
            man.truce += lost;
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
    if event.spellbound() && on.age < 15.0 {
        for (e, en, _) in &horde {
            // (whoever has been knocked about has every right to be somewhere else, and stays out of
            // it. `f32::max` forgets about a NAN: this does not)
            let was = probe.stood.entry(e).or_insert((en.dir, 0.0));
            was.1 = if was.1.is_nan() || en.knock.length() > 0.05 { f32::NAN } else { was.1.max(sphere::arc_dist(was.0, en.dir, r)) };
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
    let rink = *world.resource::<crate::worlds::brrrr9::helper::RinkTelemetry>();
    let holes = (world.resource::<crate::worlds::brrrr9::cut::Rink>().rings, world.resource::<crate::worlds::brrrr9::cut::Rink>().sunk);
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
    // (four seconds of walking are a dozen metres. But whoever stands on somebody's toes still makes room
    // for him, and in the thick of a late run that can be half a step)
    const STILL: f32 = 1.0;
    let spell = || {
        let mut far: Vec<f32> = probe.stood.values().map(|s| s.1).filter(|d| d.is_finite()).collect();
        far.sort_by(f32::total_cmp);
        (far.len(), far.get(far.len() * 9 / 10).copied().unwrap_or(0.0))
    };
    match kind {
        EventKind::Eclipse => {
            let (n, far) = spell();
            said.push(format!("{n} of the horde stood and looked up (nine in ten within {far:.2} m), then it was dark in {} of 64 places", 64 - probe.lit));
            if n < 8 || far > STILL {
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
            // (how many it is for each of them hangs on where he looks while he runs: `stars::self_check`
            // is who counts his turns)
            if men.iter().all(|(_, m)| m.meant == 0) {
                bad.push("nobody has had to get out of the way of any".into());
            }
            for (id, m) in &men {
                said.push(format!("P{id} was sent {} where he was going, stood in a ring and lost {:.0}", m.meant, m.cost));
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
                said.push(format!("P{id} thrown {:.1} m up, {:.1} s in the air{}", m.peak, m.aloft, if m.again { ", and up again" } else { "" }));
                // (fifteen, and the ground is not flat; and his legs are his own up there: a jump is four more)
                if !m.thrown || !(12.0..23.0).contains(&m.peak) || m.aloft < 2.4 && !m.again {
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
        EventKind::AuroraCurtain => {
            said.push(format!("{} of them frozen, {} knocked to pieces", rink.frozen, rink.burst));
            if rink.frozen < 5 || rink.burst == 0 {
                bad.push("it freezes nobody, or nobody goes to pieces".into());
            }
            for (id, m) in &men {
                said.push(format!("P{id} went through one, lost {:.1} and was cold for {} ticks", m.cost, m.got));
                if m.got < 60 || m.cost < 3.0 {
                    bad.push(format!("P{id} stood in a fold and hardly noticed"));
                }
            }
        }
        EventKind::BlackIce => {
            said.push(format!("it looked, and the ice went {} times ({} holes); {} went through", rink.cracked, holes.0, holes.1));
            if rink.cracked < 3 || holes.0 < rink.cracked {
                bad.push("it looks, and nothing happens".into());
            }
        }
        EventKind::Whiteout => {
            let (n, far) = spell();
            said.push(format!("{n} of the horde stood and watched (nine in ten within {far:.2} m)"));
            if n < 8 || far > STILL {
                bad.push("the horde does not stand still to watch".into());
            }
            for (id, m) in &men {
                if m.truce > 0.0 {
                    bad.push(format!("P{id} was hurt while they went by ({:.1})", m.truce));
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
