//! `--headless 3600 --bestiary`: every one of them does what it is for to a bot that stands still
//! for it, one scene after the other, through the same systems as in the game. (The older seven
//! have had their turn by then: `headless::bestiary_probe`.) With `--coop2` there is a second man,
//! so what is done to "whoever is nearest" is done to a man who is not at this machine, too.

use super::*;
use crate::daynight::Sun;
use crate::enemies::{EnemyProjectile, Telegraph};
use crate::messages::HitBy;
use crate::pickups::{self, Pickup, PickupAssets, PickupKind};
use crate::run::scaling::Scaling;
use crate::run::WeaponInstance;
use bevy::ecs::message::{MessageCursor, Messages};

/// How long each scene is, in ticks of 33 ms, in the order they are played.
const SCENES: [(EnemyKind, u64); 7] = [
    (EnemyKind::Splitshroom, 130),
    (EnemyKind::ChorusNode, 170),
    (EnemyKind::OrbiterWisp, 510),
    (EnemyKind::Graviton, 190),
    (EnemyKind::Tidewalker, 440),
    (EnemyKind::StaticHerald, 260),
    (EnemyKind::GlowsporeHorror, LAST_ONE + 28),
];
/// When the second piñata turns up, after the first has got away.
const LAST_ONE: u64 = 442;

#[derive(Resource, Default)]
pub struct NeighbourProbe {
    pub on: bool,
    /// The bot's hands are off (`headless::bot_drive`).
    pub holding: bool,
    kinds: Vec<EnemyKind>,
    /// Ticks to wait for the older seven.
    wait: u64,
    ticks: u64,
    done: bool,
    pin: Option<Vec3>,
    gaze: Vec3,
    /// Where the second man is, if the scene minds.
    other: Option<Vec3>,
    other_gaze: Vec3,
    hp: Option<f32>,
    stash: Vec<(Entity, Vec<WeaponInstance>)>,
    /// How far they pick things up, while they are not to.
    reach: Vec<(Entity, f32)>,
    cast: Vec<Entity>,
    /// What had been counted before this scene.
    before: NeighbourTelemetry,
    was: (Vec3, f32, usize),
    marks: [u64; 3],
    heard: MessageCursor<NeighbourFxMsg>,
    thrown: Vec<u8>,
    moved: Vec<(Entity, Vec3, f32)>,
    ok: Vec<String>,
    fail: Vec<String>,
}

impl NeighbourProbe {
    pub fn from_args() -> Self {
        let kinds = crate::bestiary::kinds_from_args("--bestiary");
        let mine: Vec<EnemyKind> = kinds.iter().copied().filter(|k| is_one(*k)).collect();
        let on = std::env::args().any(|a| a == "--bestiary") && !mine.is_empty();
        Self { on, wait: if mine.len() < kinds.len() { 1130 } else { 30 }, kinds: mine, ..default() }
    }

    fn check(&mut self, good: bool, ok: String, fail: String) {
        if good { self.ok.push(ok) } else { self.fail.push(fail) }
    }

    /// (all is well, what to print)
    pub fn verdict(&self, told: &NeighbourTelemetry) -> bool {
        println!("NEIGHBOURS telemetry {told:?}");
        for l in &self.ok {
            println!("  NEIGHBOURS {l}");
        }
        for l in &self.fail {
            println!("FAIL: neighbours: {l}");
        }
        if !self.done {
            println!("FAIL: neighbours: the run ended before their scenes did");
        } else if self.fail.is_empty() {
            println!("NEIGHBOURS OK ({} kinds: {})", self.kinds.len(), self.kinds.iter().map(|k| k.def().name).collect::<Vec<_>>().join(", "));
        }
        self.done && self.fail.is_empty()
    }
}

fn with_things<R>(world: &mut World, f: impl FnOnce(&mut Commands, &EnemyAssets, &PickupAssets, &CurrentPlanet) -> R) -> R {
    let out = world.resource_scope(|world, assets: Mut<EnemyAssets>| {
        world.resource_scope(|world, things: Mut<PickupAssets>| {
            world.resource_scope(|world, planet: Mut<CurrentPlanet>| f(&mut world.commands(), &assets, &things, &planet))
        })
    });
    world.flush();
    out
}

fn stage(world: &mut World, kind: EnemyKind, dir: Vec3) -> Entity {
    let sc = Scaling::for_run(world.resource::<RunState>(), 1);
    with_things(world, |c, assets, _, planet| enemies::spawn_enemy_at(c, assets, planet, kind, dir, false, &sc, &mut rand::thread_rng()))
}

fn blow(world: &mut World, who: Entity, amount: f32, knock: Vec3) {
    if world.get::<Enemy>(who).is_some() {
        world.resource_mut::<Messages<HitMsg>>().write(HitMsg { source: None, target: who, amount, crit: false, knock, by: HitBy::Other });
    }
}

fn hp(world: &World, who: Entity) -> f32 {
    world.get::<Enemy>(who).map_or(0.0, |e| e.hp)
}

fn at(world: &World, who: Entity) -> Vec3 {
    world.get::<Enemy>(who).map_or(Vec3::Y, |e| e.dir)
}

fn dolls(world: &mut World, size: u8) -> Vec<(Entity, f32, bool)> {
    let mut q = world.query::<(Entity, &Enemy, &shroom::Shroom)>();
    q.iter(world).filter(|(_, _, s)| s.size == size).map(|(id, e, s)| (id, e.speed, s.hop.is_some())).collect()
}

fn gems(world: &mut World) -> usize {
    world.query::<&Pickup>().iter(world).filter(|p| matches!(p.kind, PickupKind::Xp(_))).count()
}

/// EXCLUSIVE, before anybody moves: what the men do, and what is looked at.
pub fn probe(world: &mut World) {
    let mut p = std::mem::take(&mut *world.resource_mut::<NeighbourProbe>());
    act_out(world, &mut p);
    *world.resource_mut::<NeighbourProbe>() = p;
}

fn act_out(world: &mut World, p: &mut NeighbourProbe) {
    p.ticks += 1;
    if p.done || p.ticks < p.wait {
        return;
    }
    let r = world.resource::<CurrentPlanet>().radius;
    let mut men: Vec<(Entity, u8, bool, Vec3)> =
        world.query::<(Entity, &PlayerId, &Player, Has<LocalPlayer>)>().iter(world).map(|(e, id, pl, me)| (e, id.0, me, pl.dir)).collect();
    men.sort_by_key(|m| !m.2);
    let Some(&(me, _, true, me_dir)) = men.first() else { return };
    let friend = men.get(1).copied();
    if p.ticks == p.wait {
        p.holding = true;
        p.gaze = sphere::tangent_frame(me_dir).0;
    }
    world.resource_mut::<enemies::Director>().spawn_bank = 0.0;
    // Nor does the sky put anything on before they are through: the clock waits for the last of them
    // at the last quiet second. (Whoever looks at an eclipse is not running away.)
    let mut run = world.resource_mut::<RunState>();
    run.timer = run.timer.max(crate::events::WINDOWS[0].0 * crate::events::stage_length(run.stage) + 1.0);
    // (the gems of one scene must not pay for a wrench in the next)
    for (e, ..) in &men {
        let Some(mut ps) = world.get_mut::<PlayerState>(*e) else { continue };
        ps.xp = ps.xp.min(0.5);
        let his = std::mem::take(&mut ps.weapons);
        match p.stash.iter_mut().find(|s| s.0 == *e) {
            Some(s) => s.1.extend(his),
            None => p.stash.push((*e, his)),
        }
    }
    // whose turn is it?
    let mut t = p.ticks - p.wait;
    let mut now = None;
    for (kind, secs) in SCENES.iter().filter(|(k, _)| p.kinds.contains(k)) {
        if t < *secs {
            now = Some((*kind, t));
            break;
        }
        t -= secs;
    }
    let Some((kind, t)) = now else {
        for (e, weapons) in std::mem::take(&mut p.stash) {
            if let Some(mut ps) = world.get_mut::<PlayerState>(e) {
                ps.weapons = weapons;
            }
        }
        strike(world, p);
        (p.holding, p.done) = (false, true);
        return;
    };
    if t == 0 {
        strike(world, p);
        // nobody is about but who is in the scene, and nobody comes: a hundred Shamblers have opinions.
        // (nobody stays, either: whoever had answered the node caught up with him two scenes later, and
        // finished him just before the gnome could leave him some)
        let crowd: Vec<Entity> = world.query_filtered::<Entity, (With<Enemy>, Without<crate::interact::Pot>)>().iter(world).collect();
        for e in crowd {
            world.despawn(e);
        }
        let ground = p.pin.unwrap_or(me_dir);
        p.before = std::mem::take(&mut *world.resource_mut::<NeighbourTelemetry>());
        // (the run's own count goes on)
        *world.resource_mut::<NeighbourTelemetry>() = NeighbourTelemetry { after_dark: p.before.after_dark, ..default() };
        (p.pin, p.other, p.hp, p.marks) = (Some(ground), None, None, [0; 3]);
        // (what is staged in front of him should have nothing but him in its way)
        p.gaze = open_ground(world, ground, (0, 20)).0;
        p.thrown.clear();
        p.moved.clear();
    }
    for m in p.heard.read(world.resource::<Messages<NeighbourFxMsg>>()) {
        if let NeighbourFx::Thrown { who, .. } = m.fx {
            p.thrown.push(who);
        }
    }
    let told = |world: &World| world.resource::<NeighbourTelemetry>().opened;
    let pin = p.pin.unwrap_or(me_dir);
    match kind {
        EnemyKind::Splitshroom => {
            let open = |world: &mut World, size: u8| {
                let all = dolls(world, size);
                for (id, ..) in &all {
                    let much = hp(world, *id) * 3.0 + 1.0;
                    blow(world, *id, much, Vec3::ZERO);
                }
                all
            };
            match t {
                0 => {
                    p.was.2 = gems(world);
                    // (out of reach of him, thorns and all, until it has been counted)
                    let d = sphere::offset_dir(pin, p.gaze, 12.0, r);
                    let id = stage(world, kind, d);
                    p.cast.push(id);
                }
                3 => {
                    let all = open(world, 0);
                    p.was.1 = all.first().map_or(0.0, |d| d.1);
                }
                10 => {
                    let two = dolls(world, 1);
                    let air = two.iter().filter(|d| d.2).count();
                    p.check(two.len() == 2 && air == 2, "Splitshroom: opened, and two hopped out of it".into(), format!("Splitshroom: opened, and {} are out ({air} in the air), want 2", two.len()));
                    let (slow, quick) = (p.was.1, two.iter().map(|d| d.1).fold(f32::MAX, f32::min));
                    p.check(quick > slow, format!("Splitshroom: the two are quicker ({quick:.1} over {slow:.1} m/s)"), format!("Splitshroom: the two go {quick:.1} m/s, the whole one {slow:.1}"));
                }
                32 => {
                    let two = open(world, 1);
                    p.check(two.iter().all(|d| !d.2), "Splitshroom: they came down on their feet".into(), "Splitshroom: they are still in the air after a second".into());
                }
                40 => {
                    let four = dolls(world, 2);
                    p.check(four.len() == 4, format!("Splitshroom: and four out of those, at {:.1} m/s", four.iter().map(|d| d.1).fold(0.0, f32::max)), format!("Splitshroom: {} small ones, want 4", four.len()));
                }
                52 => _ = open(world, 2),
                65 => {
                    let left: usize = (0..3).map(|i| dolls(world, i).len()).sum();
                    let (opened, dropped) = (told(world), gems(world) as i64 - p.was.2 as i64);
                    p.check(opened == [1, 2, 4] && left == 0, "Splitshroom: nothing in the last ones".into(), format!("Splitshroom: opened {opened:?}, {left} left over"));
                    p.check(dropped <= 4 && dropped > 0, format!("Splitshroom: the whole thing paid {dropped} gems, all of them from the small ones"), format!("Splitshroom: {dropped} gems for a whole one, want 4 at most"));
                }
                _ => {}
            }
        }
        EnemyKind::ChorusNode => {
            if t == 0 {
                let d = sphere::offset_dir(pin, p.gaze, 9.0, r);
                let id = stage(world, kind, d);
                if let Some(mut n) = world.get_mut::<node::Node>(id) {
                    n.cd = 0.3;
                }
                (p.was.0, p.cast) = (d, vec![id]);
                return hold(world, p, &men);
            }
            let Some(&id) = p.cast.first() else { return hold(world, p, &men) };
            // (what was in the last picture: whoever is still on his way up is not to have been in it already)
            let planet = *world.resource::<CurrentPlanet>();
            let early = |(e, b, tf): &(&Enemy, &Buried, &Transform)| b.timer > BURROW_SECS * 0.92 && tf.translation.length() > planet.surface(e.dir) - 1.0;
            p.marks[0] += world.query::<(&Enemy, &Buried, &Transform)>().iter(world).filter(early).count() as u64;
            if t == 14 {
                blow(world, id, 5.0, p.gaze * 30.0);
            }
            if t == 20 {
                let d = p.was.0;
                let near = world.query::<(&Enemy, &Buried)>().iter(world).filter(|(e, _)| sphere::arc_dist(e.dir, d, r) < 4.0).count();
                p.check(near >= 1, "Chorus Node: it beeped, and somebody is on his way up beside it".into(), "Chorus Node: it beeped and nobody came".into());
            }
            if t == 150 {
                let (told, n) = (world.resource::<NeighbourTelemetry>(), world.get::<node::Node>(id).map_or(0, |n| n.count));
                let (beeps, callers) = (told.beeps, told.callers);
                p.check(n == 2 && beeps >= 2 && callers == beeps, format!("Chorus Node: {n} new messages after {:.0} s, as many callers", 150.0 * 0.033), format!("Chorus Node: it shows {n} after two times four seconds ({beeps} beeps, {callers} callers)"));
                let went = sphere::arc_dist(at(world, id), p.was.0, r);
                p.check(went < 0.05, "Chorus Node: a blow does not move it".into(), format!("Chorus Node: it is half buried, and went {went:.2} m"));
                let early = p.marks[0];
                p.check(early == 0, "Chorus Node: and nobody stands there before he has climbed out".into(), format!("Chorus Node: somebody stood there before he had climbed out, in {early} pictures"));
                p.was.2 = gems(world);
                let much = hp(world, id) * 3.0 + 1.0;
                blow(world, id, much, Vec3::ZERO);
            }
            if t == 156 {
                let (paid, out) = (world.resource::<NeighbourTelemetry>().unheard, gems(world) as i64 - p.was.2 as i64);
                p.check(paid == 2 && out > 0, format!("Chorus Node: broken, there was a gem for each of its {paid} messages"), format!("Chorus Node: broken, it paid {paid} gems for 2 messages ({out} more lie about)"));
            }
        }
        EnemyKind::OrbiterWisp => {
            if t == 0 {
                // (a rock on the ring has a scene of its own, further down)
                let clear = open_ring(world, pin);
                (p.pin, p.gaze) = (Some(clear), open_ground(world, clear, (0, 20)).0);
            }
            let pin = p.pin.unwrap_or(pin);
            // (what they circle is whoever is nearest)
            p.other = Some(-pin);
            if t == 0 {
                for i in 0..3 {
                    let way = Quat::from_axis_angle(pin, i as f32 * 0.7) * p.gaze;
                    let id = stage(world, kind, sphere::offset_dir(pin, way, ORBITER_RING, r));
                    if let Some(mut o) = world.get_mut::<wisp::Orbiter>(id) {
                        // (theirs is a throw of the dice, and one lap is all they get here)
                        o.cd = wisp::LAP * (0.15 + 0.2 * i as f32);
                    }
                    p.cast.push(id);
                }
            }
            if t == 210 {
                let ring: Vec<Vec3> = p.cast.iter().map(|id| at(world, *id)).collect();
                let arcs: Vec<f32> = ring.iter().map(|d| sphere::arc_dist(*d, pin, r)).collect();
                let gap = (0..3).map(|i| flat(ring[i] - pin, pin).angle_between(flat(ring[(i + 1) % 3] - pin, pin)).to_degrees()).fold(180.0, f32::min);
                // (whoever is going round the back of a rock just now is further out, by as much as that is wide)
                let stones = &world.resource::<PropColliders>().0;
                let behind = |d: Vec3| stones.iter().filter(|c| sphere::arc_dist(d, c.dir, r) < c.radius + 1.6).map(|c| c.radius * 2.0).fold(0.0, f32::max);
                let there = ring.iter().zip(&arcs).all(|(d, a)| (ORBITER_RING - 1.6..ORBITER_RING + 2.6 + behind(*d)).contains(a));
                p.check(there, format!("Orbiter Wisp: three of them at {arcs:.1?} m"), format!("Orbiter Wisp: three of them at {arcs:.1?} m, want {ORBITER_RING}"));
                p.check(gap > 90.0, format!("Orbiter Wisp: and that is a cage (the narrowest gap {gap:.0} degrees)"), format!("Orbiter Wisp: they bunch up, {gap:.0} degrees apart"));
                let (laps, shots) = (world.resource::<NeighbourTelemetry>().laps, world.resource::<NeighbourTelemetry>().shots);
                p.check((1.5..3.5).contains(&laps) && shots == 3, format!("Orbiter Wisp: {laps:.1} laps between them, and one shot each"), format!("Orbiter Wisp: {shots} shots in {laps:.1} laps, want one each"));
                // one of them now, with a rock behind it, and he runs at it
                for id in std::mem::take(&mut p.cast).into_iter().skip(1) {
                    world.despawn(id);
                }
                let rocks = &world.resource::<PropColliders>().0;
                let rock = rocks.iter().filter(|c| c.radius > 0.9 && c.height > 1.0).min_by(|a, b| b.dir.dot(pin).total_cmp(&a.dir.dot(pin))).map(|c| (c.dir, c.radius));
                let Some((rock, big)) = rock else {
                    p.fail.push("Orbiter Wisp: no rock on this world to back it into".into());
                    return hold(world, p, &men);
                };
                let way = sphere::tangent_frame(rock).0;
                let d = sphere::offset_dir(rock, way, big + 4.0, r);
                let id = stage(world, kind, d);
                p.cast.push(id);
                p.pin = Some(sphere::offset_dir(rock, way, big + 4.0 + 5.0, r));
                p.was.1 = 0.0;
            } else if t == 330 {
                // the biggest rock there is, right on its ring: it has to find its way round that
                let rocks = &world.resource::<PropColliders>().0;
                let Some((rock, big)) = rocks.iter().filter(|c| c.radius < 5.0 && c.height > 1.0).max_by(|a, b| a.radius.total_cmp(&b.radius)).map(|c| (c.dir, c.radius)) else {
                    return hold(world, p, &men);
                };
                let here = sphere::offset_dir(rock, open_ground(world, rock, (0, ORBITER_RING as i32)).0, ORBITER_RING, r);
                if let Some(old) = p.cast.pop() {
                    world.despawn(old);
                }
                let way = flat(rock - here, here);
                let id = stage(world, kind, sphere::offset_dir(here, Quat::from_axis_angle(here, -1.2) * way, ORBITER_RING, r));
                p.cast.push(id);
                p.pin = Some(here);
                p.was = (rock, big, 0);
                world.resource_mut::<NeighbourTelemetry>().laps = 0.0;
            } else if t > 330 {
                if t == 505 {
                    let (laps, hops) = (world.resource::<NeighbourTelemetry>().laps, world.resource::<NeighbourTelemetry>().hops);
                    p.check(laps > 0.25, format!("Orbiter Wisp: past a rock of {:.1} m on its ring ({laps:.2} laps in 6 s, over the top {hops} times)", p.was.1), format!("Orbiter Wisp: stands at a rock of {:.1} m on its ring ({laps:.2} laps in 6 s, over the top {hops} times)", p.was.1));
                }
            } else if t > 212 {
                let d = p.cast.last().map_or(pin, |id| at(world, *id));
                let bumped = world.resource::<NeighbourTelemetry>().bumps > 0;
                if !bumped {
                    // he keeps running straight at it, and the rock is behind it
                    p.pin = Some(sphere::step_toward(pin, d, PLAYER_RUN_SPEED * 0.033 / r));
                    p.was.1 = (t - 212) as f32 * 0.033;
                }
                if t == 325 {
                    let far = sphere::arc_dist(pin, d, r);
                    p.check(bumped && p.was.1 < 2.0, format!("Orbiter Wisp: backed into a rock it sees stars, after {:.1} s of running", p.was.1), format!("Orbiter Wisp: chased at a rock for {:.1} s (bumped: {bumped}, {far:.1} m off)", p.was.1));
                }
            }
        }
        EnemyKind::Graviton => {
            if t == 0 {
                let d = sphere::offset_dir(pin, p.gaze, 9.0, r);
                let id = stage(world, kind, d);
                if let Some(mut v) = world.get_mut::<vacuum::Vacuum>(id) {
                    (v.timer, v.aim) = (0.2, flat(pin - d, d));
                }
                p.cast.push(id);
                let to = flat(pin - d, d);
                for i in 0..6 {
                    let way = Quat::from_axis_angle(d, (i as f32 - 2.5) * 0.09) * to;
                    let g = sphere::offset_dir(d, way, 4.0 + i as f32 * 0.5, r);
                    with_things(world, |c, _, things, planet| pickups::toss_pickup(c, things, planet, g, PickupKind::Xp(1.0), 0.1));
                }
                for i in 0..3 {
                    let way = Quat::from_axis_angle(d, (i as f32 - 1.0) * 0.16) * to;
                    let o = stage(world, EnemyKind::Shambler, sphere::offset_dir(d, way, 4.0, r));
                    // (half asleep: wide awake they are with him before it has drawn breath, and
                    // then it is anybody's race who is at its mouth first)
                    if let Some(mut e) = world.get_mut::<Enemy>(o) {
                        e.speed = 0.3;
                    }
                    p.cast.push(o);
                }
                p.other = Some(sphere::offset_dir(pin, p.gaze.cross(pin), 1.4, r));
            }
            // (nobody picks up what is meant for its bag. It was a race: he walked in there and had all six
            // gems in his pocket before it had drawn breath)
            for (e, ..) in &men {
                if let Some(mut ps) = world.get_mut::<PlayerState>(*e) {
                    if !p.reach.iter().any(|x| x.0 == *e) {
                        p.reach.push((*e, ps.stats.pickup_range));
                    }
                    ps.stats.pickup_range = 0.0;
                }
            }
            let mouth = p.cast.first().map_or(pin, |id| at(world, *id));
            if t == 5 {
                // and now nobody holds him
                p.moved = men.iter().map(|m| (m.0, m.3, sphere::arc_dist(m.3, mouth, r))).collect();
                p.pin = None;
            }
            if t > 5 {
                p.other = None;
                for m in p.moved.iter_mut() {
                    if let Some(pl) = world.get::<Player>(m.0) {
                        m.2 = m.2.min(sphere::arc_dist(pl.dir, mouth, r));
                    }
                }
            }
            if t == 150 {
                let told = world.resource::<NeighbourTelemetry>();
                let (breaths, bits, bodies, coughs, pull) = (told.breaths, told.gems_in, told.bodies_in, told.coughs, told.drag_max);
                p.check(breaths >= 1 && pull > 2.5 && pull <= VAC_PULL, format!("Graviton: it breathed in, and pulled at {pull:.1} m/s"), format!("Graviton: {breaths} breaths, pulled at {pull:.1} m/s (want up to {VAC_PULL})"));
                let near: Vec<f32> = p.moved.iter().map(|m| m.2).collect();
                p.check(near.iter().all(|a| *a < 6.0), format!("Graviton: whoever stood still got as near as {near:.1?} m"), format!("Graviton: whoever stood still got only as near as {near:.1?} m"));
                p.check(coughs >= 1 && !p.thrown.is_empty(), format!("Graviton: a man does not fit, and was coughed up (thrown: {:?})", p.thrown), format!("Graviton: nobody was coughed up ({coughs}, thrown {:?})", p.thrown));
                p.check(bits >= 5 && bodies >= 1, format!("Graviton: in its bag {bits} gems and {bodies} Shamblers"), format!("Graviton: only {bits} gems and {bodies} Shamblers in its bag"));
                if let Some(&id) = p.cast.first() {
                    let much = hp(world, id) * 3.0 + 1.0;
                    blow(world, id, much, Vec3::ZERO);
                }
            }
            if t == 156 {
                let told = world.resource::<NeighbourTelemetry>();
                let (gi, go, bi, bo) = (told.gems_in, told.gems_out, told.bodies_in, told.bodies_out);
                p.check(go > gi && bo == bi, format!("Graviton: broken, {gi} gems in and {go} out, {bo} of {bi} Shamblers back"), format!("Graviton: broken, {gi} gems in and {go} out, {bo} of {bi} Shamblers back"));
            }
        }
        EnemyKind::Tidewalker => gnome_scene(world, p, me, friend.map(|f| f.0), t, r),
        EnemyKind::StaticHerald => {
            p.other = Some(-pin);
            if t == 0 {
                let id = stage(world, kind, sphere::offset_dir(pin, p.gaze, 14.0, r));
                if let Some(mut h) = world.get_mut::<herald::Herald>(id) {
                    h.cd = 0.3;
                }
                let side = p.gaze.cross(pin);
                let o = stage(world, EnemyKind::Bruiser, sphere::offset_dir(pin, (p.gaze + side * 0.5).normalize(), 20.0, r));
                if let Some(mut e) = world.get_mut::<Enemy>(o) {
                    (e.hp, e.max_hp) = (1.0e5, 1.0e5);
                    p.was.1 = e.speed;
                }
                p.cast.extend([id, o]);
            }
            let (Some(&id), Some(&o)) = (p.cast.first(), p.cast.get(1)) else { return hold(world, p, &men) };
            if t == 64 {
                let (now, was) = (world.get::<Enemy>(o).map_or(0.0, |e| e.speed), p.was.1);
                p.check((now / was - HERALD_FETCH.0).abs() < 0.05, format!("Static Herald: she pointed at a Bruiser, and he came ({was:.1} -> {now:.1} m/s)"), format!("Static Herald: she pointed, and the Bruiser went {was:.1} -> {now:.1} m/s"));
                // out of her sight with him, and with everybody else
                let far: Vec<Entity> = world.query_filtered::<(Entity, &Enemy), Without<crate::interact::Pot>>().iter(world).filter(|(e, x)| *e != id && *e != o && x.dir.dot(pin) > 0.2).map(|(e, _)| e).collect();
                for e in far {
                    world.despawn(e);
                }
                if let Some(mut e) = world.get_mut::<Enemy>(o) {
                    e.dir = -pin;
                }
                if let Some(mut h) = world.get_mut::<herald::Herald>(id) {
                    (h.cd, h.finger) = (0.0, None);
                }
            }
            if t == 120 {
                let n = world.resource::<NeighbourTelemetry>().risen;
                p.check(n >= 1, "Static Herald: with nobody there to point at, somebody got up out of the ground".into(), "Static Herald: she pointed at the ground and nobody got up".into());
            }
            if t == 250 {
                let (now, was) = (world.get::<Enemy>(o).map_or(0.0, |e| e.speed), p.was.1);
                p.check((now - was).abs() < 0.05, "Static Herald: and he took his time again after that".into(), format!("Static Herald: the Bruiser still goes {now:.1} m/s, his own pace is {was:.1}"));
            }
        }
        _ => {
            p.other = Some(-pin);
            if t == 0 || t == LAST_ONE {
                let id = stage(world, kind, sphere::offset_dir(pin, p.gaze, 12.0, r));
                if let Some(mut e) = world.get_mut::<Enemy>(id) {
                    (e.hp, e.max_hp) = (1.0e5, 1.0e5);
                }
                p.cast.push(id);
            }
            let id = p.cast.last().copied().unwrap_or(me);
            if t > 5 && t < 385 && t % 6 == 0 {
                blow(world, id, 20.0, Vec3::ZERO);
            }
            if t == 300 {
                let (sweets, far) = (world.resource::<NeighbourTelemetry>().sweets, sphere::arc_dist(at(world, id), pin, r));
                p.check(far > 30.0, format!("Glowspore Horror: after ten seconds it is {far:.0} m off"), format!("Glowspore Horror: it runs, and is only {far:.0} m off after ten seconds"));
                p.check(sweets > 8 && sweets <= PINATA_SWEETS as u32, format!("Glowspore Horror: {sweets} sweets out of it, blow by blow"), format!("Glowspore Horror: {sweets} sweets, want some for every blow and {PINATA_SWEETS} at most"));
            }
            // (twelve seconds after it saw him, and then in one leap; it is watched all the way)
            if (300..LAST_ONE - 4).contains(&t) {
                let up = at(world, id);
                if let Some(tf) = world.get::<Transform>(id) {
                    let high = tf.translation.length() - world.resource::<CurrentPlanet>().surface(up);
                    p.was.1 = if t == 300 { 0.0 } else { p.was.1.max(high) };
                }
                if world.get::<Enemy>(id).is_some() {
                    p.marks[1] = (sphere::arc_dist(up, pin, r) * 10.0) as u64;
                    p.gaze = flat(up - pin, pin);
                }
            }
            if t == LAST_ONE - 4 {
                let told = world.resource::<NeighbourTelemetry>();
                let (off, seen, sweets) = (told.escapes == 1 && world.get::<Enemy>(id).is_none(), told.seen_off, told.sweets);
                let (high, far) = (p.was.1, p.marks[1] as f32 / 10.0);
                p.check(
                    off && seen == 0 && high > 0.7 * PINATA_LEAP.1,
                    format!("Glowspore Horror: and then it got away, in one leap ({high:.1} m high), and nobody has seen it stop being there ({far:.0} m off)"),
                    format!("Glowspore Horror: twelve seconds later: gone {off}, in somebody's picture {seen}, leapt {high:.1} m high, last seen {far:.0} m off"),
                );
                p.was.2 = sweets as usize;
            }
            if t == LAST_ONE + 6 {
                let much = hp(world, id) * 3.0;
                blow(world, id, much, Vec3::ZERO);
            }
            if t == LAST_ONE + 14 {
                let all = world.resource::<NeighbourTelemetry>().sweets - p.was.2 as u32;
                p.check(all >= PINATA_BURST as u32, format!("Glowspore Horror: caught, it broke, and there were {all} more"), format!("Glowspore Horror: it broke, and there were {all} sweets in it, want {PINATA_BURST}"));
            }
        }
    }
    hold(world, p, &men);
}

/// The way from here that has the least standing in it, and how much room there is on it at its
/// narrowest (metres, 3 at the most): whoever is to come from there should be held up by nothing but
/// the rules. `back`: and so far the other way, which is where his lens hangs when he turns to look.
fn open_ground(world: &World, from: Vec3, (back, far): (i32, i32)) -> (Vec3, f32) {
    let planet = world.resource::<CurrentPlanet>();
    let props = &world.resource::<PropColliders>().0;
    let ground = |d: Vec3| planet.surface(d);
    let room = |way: Vec3| {
        let line: Vec<Vec3> = (-back..=far).filter(|m| *m != 0).map(|m| sphere::offset_dir(from, way, m as f32, planet.radius)).collect();
        let gap = props.iter().flat_map(|c| line.iter().map(move |d| sphere::arc_dist(*d, c.dir, planet.radius) - c.radius)).fold(3.0, f32::min);
        let eye = planet.surface_point(from) + from * 3.0;
        gap - line.iter().filter(|d| hidden(eye, planet.surface_point(**d) + **d * 3.0, &ground)).count() as f32
    };
    let north = sphere::tangent_frame(from).0;
    let ways = (0..24).map(|i| Quat::from_axis_angle(from, i as f32 * TAU / 24.0) * north);
    ways.map(|w| (w, room(w))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((north, 0.0))
}

/// Somewhere near `from` with nothing standing on the ring round it: three of them have nobody but each
/// other to think of there. (One that has to go round a rock is caught up with by the next.)
fn open_ring(world: &World, from: Vec3) -> Vec3 {
    let r = world.resource::<CurrentPlanet>().radius;
    let props = &world.resource::<PropColliders>().0;
    let side = sphere::tangent_frame(from).0;
    let room = |d: Vec3| props.iter().map(|c| (sphere::arc_dist(d, c.dir, r) - ORBITER_RING).abs() - c.radius).fold(3.0, f32::min);
    let spots = (0..60).map(|i| sphere::offset_dir(from, Quat::from_axis_angle(from, i as f32 * 2.4) * side, i as f32, r));
    spots.map(|d| (d, room(d))).fold((from, f32::MIN), |best, s| if s.1 > best.1 { s } else { best }).0
}

/// It moves only while nobody looks.
fn gnome_scene(world: &mut World, p: &mut NeighbourProbe, me: Entity, friend: Option<Entity>, t: u64, r: f32) {
    let kind = EnemyKind::Tidewalker;
    let pin = p.pin.unwrap_or(Vec3::Y);
    if t == 0 {
        // where the night is deepest, or not far from there, and nothing stands behind him
        let sun = Sun::of(world.resource::<RunState>());
        let side = sphere::tangent_frame(sun.toward).0;
        let spots = (0..13).map(|i| match i {
            0 => -sun.toward,
            i => sphere::offset_dir(-sun.toward, Quat::from_axis_angle(sun.toward, i as f32 * TAU / 6.0) * side, if i > 6 { 0.5 } else { 0.25 }, 1.0),
        });
        let (dark, (back, _)) = spots.map(|d| (d, open_ground(world, d, (9, 23)))).max_by(|a, b| a.1 .1.total_cmp(&b.1 .1)).unwrap_or((-sun.toward, (side, 0.0)));
        p.pin = Some(dark);
        p.gaze = -back;
        p.other = Some(-dark);
        return;
    }
    if t == 4 {
        // (once he stands there: his lamp is a moment longer where he was, and what it falls on, it holds)
        let id = stage(world, kind, sphere::offset_dir(pin, -p.gaze, 22.0, r));
        p.cast.push(id);
        return;
    }
    p.other = Some(-pin);
    let Some(&id) = p.cast.first() else { return };
    let far = sphere::arc_dist(at(world, id), pin, r);
    let it = world.get::<gnome::Gnome>(id).copied().unwrap_or_default();
    let hand = it.touch.is_some();
    let rings = |world: &mut World| world.query::<(&Telegraph, &TelegraphOwner)>().iter(world).filter(|(_, o)| o.0 == id).count();
    let creep = |world: &World| world.resource::<NeighbourTelemetry>().crept;
    // the other one stands nine metres to one side of it and has it in his picture
    let looked_at = |world: &World, p: &mut NeighbourProbe| {
        let d = at(world, id);
        let there = sphere::offset_dir(d, p.gaze.cross(d).normalize(), 9.0, r);
        (p.other, p.other_gaze) = (Some(there), flat(d - there, there));
    };
    let forget = |world: &mut World| {
        if let Some(mut g) = world.get_mut::<gnome::Gnome>(id) {
            (g.dazzled, g.near, g.touch) = (0.0, 0.0, None);
        }
        world.resource_mut::<night::NightShift>().hold();
    };
    match t {
        // his friend has met it by the time that he has. (Twenty-two metres behind him; it stands
        // there as long as that one looks)
        5..=44 if friend.is_some() => looked_at(world, p),
        45 if friend.is_some() => {
            p.check(it.met[1] > 0.7 && it.met[0] == 0.0, "Tidewalker: his friend has met it, and he has not".into(), format!("Tidewalker: met for so long, each of the two: {:?}", it.met));
        }
        // (and then he has gone, and a frame or two later so has his lamp)
        48 if friend.is_some() => forget(world),
        // behind his back, and he has never seen it
        90 => {
            p.check(
                far < 17.5 && far > GNOME_SHY - 1.0 && world.get::<Ornament>(id).is_some(),
                format!("Tidewalker: behind his back it came to {far:.1} m, and waits to be seen"),
                format!("Tidewalker: unseen behind his back it is at {far:.1} m, want {GNOME_SHY} (and an ornament to every weapon: {})", world.get::<Ornament>(id).is_some()),
            );
            p.gaze = -p.gaze;
            p.was.1 = creep(world);
        }
        // he has been looking at it for a second
        125 => {
            let went = creep(world) - p.was.1;
            p.check(went < 0.15 && it.met[0] > 0.7, "Tidewalker: he looks at it, and it has not moved".into(), format!("Tidewalker: he looks at it and it goes {went:.2} m (met: {:?})", it.met));
            p.gaze = -p.gaze;
            p.was.1 = creep(world);
        }
        // ...and away: it still has the lamp in its eyes
        165 => {
            let went = creep(world) - p.was.1;
            p.check(went < 0.15, "Tidewalker: his lamp holds it a while after he has turned away".into(), format!("Tidewalker: dazzled, it goes {went:.2} m"));
            if friend.is_some() {
                looked_at(world, p);
            }
            if let Some(mut g) = world.get_mut::<gnome::Gnome>(id) {
                g.dazzled = 0.0;
            }
            p.was.1 = creep(world);
        }
        166..=199 if friend.is_some() => looked_at(world, p),
        200 => {
            if friend.is_some() {
                let went = creep(world) - p.was.1;
                p.check(went < 0.25, "Tidewalker: his friend looks at it, and it stands still for him too".into(), format!("Tidewalker: his friend looks at it and it goes {went:.2} m"));
            }
        }
        // (his friend has gone, and so has his lamp: where he stands is a frame behind)
        201 | 202 => {}
        203 => {
            forget(world);
            // (it would get there; this is only sooner)
            if let Some(mut e) = world.get_mut::<Enemy>(id) {
                e.dir = sphere::offset_dir(pin, -p.gaze, 10.0, r);
            }
        }
        201..=370 => {
            // 0: it reaches out, and he turns round. 1: it reaches out again, and he does not
            if p.marks[0] == 0 && hand {
                let n = rings(world);
                let behind = CAM_DISTANCE * CAM_PITCH.cos() + GNOME_LENS;
                p.check(n == 1 && far > behind - 0.2 && far <= behind + 1.1, format!("Tidewalker: it stands {far:.1} m behind him, just behind his camera, and the ground says so"), format!("Tidewalker: a hand out at {far:.1} m, {n} warnings"));
                p.marks[0] = t;
            }
            if p.marks[0] > 0 && t == p.marks[0] + 12 {
                p.gaze = -p.gaze;
            }
            if p.marks[0] > 0 && t == p.marks[0] + 24 {
                let n = rings(world);
                let (back, touched) = (world.resource::<NeighbourTelemetry>().withdrawn, world.resource::<NeighbourTelemetry>().touched);
                p.check(!hand && n == 0 && back == 1 && touched == 0, "Tidewalker: he turned round in time, and it was only a gnome".into(), format!("Tidewalker: he turned round: hand out {hand}, {n} warnings, {back} withdrawn, {touched} touched"));
                p.gaze = -p.gaze;
                forget(world);
                // (and a second one, nearer than the first, for him to look at in the meantime)
                let other = stage(world, kind, sphere::offset_dir(pin, p.gaze, 8.0, r));
                p.cast.push(other);
            }
            if p.marks[0] > 0 && p.marks[1] == 0 && t > p.marks[0] + 26 && hand {
                // he has next to nothing left, and does not turn round
                p.marks[1] = t;
            }
            if p.marks[1] > 0 && t <= p.marks[1] + 60 {
                // It leaves him some of that. (A fungus would not, and he may well land in one: as soon as
                // one knows how much it was, he has all of it back.)
                let hp = world.get::<PlayerState>(me).map_or(0.0, |s| s.hp);
                if world.resource::<NeighbourTelemetry>().touched == 0 {
                    (p.hp, p.was.1) = (Some(5.0), 0.0);
                } else if p.was.1 == 0.0 && hp < 5.0 {
                    (p.hp, p.was.1) = (None, hp);
                }
            }
            let there = p.marks[1] + (GNOME_WINDUP / 0.033) as u64;
            if p.marks[1] > 0 && t == there + 6 {
                // it has him, it looks at whoever looks at him, and nothing has happened yet
                let held = world.get::<Held>(me).is_some();
                let touched = world.resource::<NeighbourTelemetry>().touched;
                let v = Lens::stand_in(pin * (r + 1.0), pin, p.gaze).view(pin * (r + 1.0));
                let faces = it.face.dot(flat(v.eye - at(world, id) * r, at(world, id)));
                p.check(
                    it.pose == gnome::FOUND_YOU && far < 3.5 && held && touched == 0 && faces > 0.95,
                    format!("Tidewalker: and there it is, {far:.1} m from him, and it does not look at him"),
                    format!("Tidewalker: {far:.1} m from him in pose {}, held: {held}, touched: {touched}, turned to the lens: {faces:.2}", it.pose),
                );
            }
            if p.marks[1] > 0 && t == there + (GNOME_HOLDS / 0.033) as u64 + 8 {
                let hp = p.was.1;
                let touched = world.resource::<NeighbourTelemetry>().touched;
                let high = world.get::<Player>(me).map_or(0.0, |q| q.height);
                p.check(touched >= 1 && !p.thrown.is_empty(), format!("Tidewalker: a moment later he was thrown ({high:.1} m up)"), format!("Tidewalker: he stood still for it and nothing happened ({touched} touched, thrown {:?})", p.thrown));
                let target = world.get::<Ornament>(id).is_none();
                p.check(target, "Tidewalker: and no weapon takes it for an ornament any more".into(), "Tidewalker: it has had him, and his weapons still take it for an ornament".into());
                p.check((0.9..5.0).contains(&hp), format!("Tidewalker: it left him {hp:.0}"), format!("Tidewalker: it took his last ({hp:.1})"));
                p.hp = None;
            }
        }
        371 => {
            let g = world.get::<gnome::Gnome>(id).copied();
            p.check(p.marks[1] > 0, "Tidewalker: twice, and the one he was looking at kept nobody waiting".into(), format!("Tidewalker: it never got as far as a second touch ({:?}, {far:.1} m off: {g:?})", p.marks));
            let went = world.resource::<NeighbourTelemetry>().caught_moving;
            p.check(went < 0.05, "Tidewalker: and nobody ever saw it move".into(), format!("Tidewalker: somebody saw it go {went:.2} m"));
            // good morning
            p.hp = None;
            let sun = Sun::of(world.resource::<RunState>());
            p.was.0 = sun.toward;
            p.was.2 = world.resource::<PropColliders>().0.len();
            if let Some(mut e) = world.get_mut::<Enemy>(id) {
                e.dir = sun.toward;
            }
        }
        430 => {
            let stones = world.resource::<gnome::Stones>().list.len();
            let (up, props) = (world.query::<&gnome::StoneGnome>().iter(world).count(), world.resource::<PropColliders>().0.len());
            let gone = world.get::<Enemy>(id).is_none();
            p.check(
                stones >= 1 && up == stones && props > p.was.2 && gone,
                "Tidewalker: the sun found it, and it is a stone in everybody's way".into(),
                format!("Tidewalker: the sun found it: {stones} stones, {up} stand there, {} things in the way (were {}), itself gone: {gone}", props, p.was.2),
            );
            // something to stand behind
            if let Some(s) = world.resource::<gnome::Stones>().list.last().copied() {
                let from = sphere::offset_dir(s.dir, s.face, 3.0, r);
                let shot = EnemyProjectile { dir: from, heading: flat(s.dir - from, from), speed: 13.0, damage: 1.0, life: 3.0, hover: 1.0 };
                let up = world.resource::<CurrentPlanet>().surface_point(from) + from;
                let shot = world.spawn((shot, Transform::from_translation(up), StageScoped)).id();
                p.cast.push(shot);
            }
        }
        438 => {
            let shot = p.cast.last().copied().filter(|e| *e != id);
            p.check(shot.is_some_and(|s| world.get::<EnemyProjectile>(s).is_none()), "Tidewalker: and a shot stops at it".into(), "Tidewalker: a shot goes through a stone gnome".into());
        }
        _ => {}
    }
}

/// Everybody where the scene wants him, whole, and with nothing in his hands.
fn hold(world: &mut World, p: &NeighbourProbe, men: &[(Entity, u8, bool, Vec3)]) {
    for (i, (e, ..)) in men.iter().enumerate() {
        if let Some(mut ps) = world.get_mut::<PlayerState>(*e) {
            match p.hp {
                Some(hp) if i == 0 && hp > 0.0 => (ps.hp, ps.dead) = (hp, false),
                Some(_) if i == 0 => {}
                _ => (ps.hp, ps.dead) = (ps.stats.max_hp, false),
            }
        }
        let (pin, gaze) = if i == 0 { (p.pin, p.gaze) } else { (p.other.or(p.pin.map(|d| sphere::offset_dir(d, p.gaze.cross(d).normalize_or_zero(), 1.3, 60.0))), if p.other_gaze == Vec3::ZERO { p.gaze } else { p.other_gaze }) };
        let Some(mut pl) = world.get_mut::<Player>(*e) else { continue };
        if let Some(d) = pin {
            pl.dir = d;
        }
        // (thrown, he may fly: it is what is looked at)
        if pl.grounded {
            pl.vel_t = Vec3::ZERO;
        }
        let up = pl.dir;
        let gaze = flat(gaze, up);
        (pl.look, pl.facing) = (gaze, gaze);
        if let Some(mut i) = world.get_mut::<InputIntent>(*e) {
            (i.forward, i.light) = (gaze, true);
        }
    }
}

/// Whoever was in the last scene goes home.
fn strike(world: &mut World, p: &mut NeighbourProbe) {
    p.other_gaze = Vec3::ZERO;
    for (e, far) in std::mem::take(&mut p.reach) {
        if let Some(mut ps) = world.get_mut::<PlayerState>(e) {
            ps.stats.pickup_range = far;
        }
    }
    for e in std::mem::take(&mut p.cast) {
        // (`try_despawn` leaves alone what is already gone)
        world.commands().entity(e).try_despawn();
    }
    world.flush();
}

/// `--balance`: what the gnomes have been up to so far, whenever a minute of it is over.
fn tally(run: Res<RunState>, told: Res<NeighbourTelemetry>, mut last: Local<u32>) {
    let now = (run.total_elapsed / 60.0) as u32;
    if now == *last {
        return;
    }
    *last = now;
    let t = &*told;
    println!(
        "  BALANCE night at {now} min: {:.0} s in the dark, gnomes {} (again {}) met {} hands {} withdrawn {} dodged {} touched {} photos {} stones {} broken {} crept {:.0} in the picture {:.2}; librarians {} pinatas {} (ran {}, got away {}); nodes: callers {} gems {}",
        t.dark, t.after_dark[0], t.again, t.met, t.reached, t.withdrawn, t.dodged, t.touched, t.photos, t.stones, t.broken, t.crept, t.caught_moving, t.after_dark[1], t.after_dark[2], t.parties, t.escapes, t.callers, t.unheard
    );
}

/// For `headless.rs`.
pub struct NeighbourProbePlugin;

impl Plugin for NeighbourProbePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(NeighbourProbe::from_args()).add_systems(
            Update,
            probe
                .before(crate::interact::interact_system)
                .before(crate::combat::apply_hits)
                .before(crate::combat::apply_player_hits)
                .before(crate::player::player_physics)
                .run_if(|p: Res<NeighbourProbe>| p.on)
                .run_if(crate::playing),
        );
        if std::env::args().any(|a| a == "--balance") {
            app.add_systems(Update, tally.run_if(crate::playing));
        }
    }
}
