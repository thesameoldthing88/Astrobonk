//! GRAVITON: everybody told you that space was a vacuum. It drives up, fills its lungs, and breathes
//! in for three seconds, in a cone you can see: gems, coins, small enemies and you. What fits goes
//! into the bag, which swells (`EnemyVis::alt`); a man does not fit, and is bitten and coughed up.
//! Break it, and everything it ever swallowed comes out at once, and a little more.
//!
//! The draught itself (`draught`) runs on every machine, off the same `EnemyVis`: on a joiner's it
//! drags his own body and the gems he sees; what is swallowed, and who is hurt, is the host's.

use super::*;
use crate::pickups::{self, Pickup, PickupAssets, PickupKind};

/// `EnemyVis::state`; `heading` is where its nose points, and `alt` how full it is, in `FULL` metres.
pub const ROLLS: u8 = 0;
pub const WINDS_UP: u8 = 1;
pub const BREATHES: u8 = 2;
pub const RESTS: u8 = 3;
/// `EnemyVis::alt` of a full bag (what that lane can carry comfortably).
pub const FULL: f32 = 12.0;

/// Somebody it swallowed whole.
#[derive(Clone, Copy, Debug)]
pub struct Eaten {
    pub kind: EnemyKind,
    pub hp: f32,
    pub max_hp: f32,
    pub speed: f32,
    pub damage: f32,
    pub xp: f32,
}

#[derive(Component, Clone, Debug, Default)]
pub struct Vacuum {
    pub phase: u8,
    pub timer: f32,
    pub aim: Vec3,
    pub bag: Vec<PickupKind>,
    pub eaten: Vec<Eaten>,
}

impl Vacuum {
    /// How full, 0..1: the first dozen show the most.
    pub fn full(&self) -> f32 {
        1.0 - (-((self.bag.len() + 2 * self.eaten.len()) as f32) / 16.0).exp()
    }
}

/// How hard a breath out of `mouth`, along `nose`, pulls at something that stands at `at`: 0..1.
pub fn suction(mouth: Vec3, nose: Vec3, at: Vec3, radius: f32) -> f32 {
    let arc = sphere::arc_dist(mouth, at, radius);
    if arc > VAC_REACH {
        return 0.0;
    }
    let to = flat(at - mouth, mouth);
    if to == Vec3::ZERO {
        return 1.0;
    }
    let off = to.angle_between(flat(nose, mouth));
    // (right in front of it there is no "beside" any more)
    let half = VAC_HALF + 0.9 * (1.0 - arc / 3.0).max(0.0);
    let edge = ((half - off) / (half * 0.25)).clamp(0.0, 1.0);
    edge * (1.0 - 0.45 * arc / VAC_REACH)
}

/// EVERY machine: whoever and whatever stands in the cone is on his way (the bodies this machine
/// moves, and the things that lie about on it).
pub fn draught(
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    vacuums: Query<(&Enemy, &EnemyVis)>,
    mut astro: Astronauts,
    mut things: Query<&mut Pickup>,
    mut told: ResMut<NeighbourTelemetry>,
    mut log: Local<Vec<(u8, f32, f32)>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let marks = astro.marks();
    let mut blown = [0.0f32; crate::net::MAX_PLAYERS];
    for (e, vis) in &vacuums {
        if e.kind != EnemyKind::Graviton || vis.state != BREATHES {
            continue;
        }
        for m in &marks {
            let v = VAC_PULL * suction(e.dir, vis.heading, m.dir, planet.radius);
            if v > 0.0 {
                astro.drag(m.entity, e.dir, v * dt, &planet);
                if let Some(b) = blown.get_mut(m.pid as usize) {
                    *b += v * dt;
                }
                told.dragged += v * dt;
                told.drag_max = told.drag_max.max(v);
            }
        }
        for mut p in &mut things {
            // (what somebody's magnet has already caught is his)
            if p.flying || p.popping() {
                continue;
            }
            let v = VAC_GEM_PULL * suction(e.dir, vis.heading, p.dir, planet.radius);
            if v > 0.0 {
                p.dir = sphere::step_toward(p.dir, e.dir, v * dt / planet.radius);
            }
        }
    }
    if !crate::dev_flag("--netlog") {
        return;
    }
    // what each machine did to whom, a line a breath: the host's figure for a joiner and the joiner's
    // own have to agree
    for (who, metres) in blown.into_iter().enumerate() {
        let who = who as u8;
        let at = log.iter().position(|(w, ..)| *w == who);
        match at {
            Some(i) if metres > 0.0 => (log[i].1, log[i].2) = (log[i].1 + metres, log[i].2 + dt),
            None if metres > 0.0 => log.push((who, metres, dt)),
            Some(i) => {
                let (_, metres, secs) = log.swap_remove(i);
                info!("NEIGHBOUR draught: astronaut {who} pulled {metres:.1} m in {secs:.1} s");
            }
            None => {}
        }
    }
}

/// HOST: drives up, breathes in, swallows, sits.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn clean(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    props: Res<PropColliders>,
    mut astro: Astronauts,
    mut q: Query<(Entity, &mut Enemy, &mut Vacuum, &mut EnemyVis, &Transform, Has<Stunned>), Without<Buried>>,
    things: Query<(Entity, &Pickup)>,
    mut crowd: Query<
        (Entity, &mut Enemy),
        (Without<Vacuum>, Without<enemies::Boss>, Without<crate::interact::Pot>, Without<Buried>, Without<SelfSteered>),
    >,
    mut hits: MessageWriter<PlayerHitMsg>,
    mut fx: MessageWriter<NeighbourFxMsg>,
    mut told: ResMut<NeighbourTelemetry>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 || q.is_empty() {
        return;
    }
    let marks = astro.marks();
    let mut gone: Vec<Entity> = Vec::new();
    for (id, mut e, mut v, mut vis, tf, stunned) in &mut q {
        enemies::tick_enemy(&mut e, dt);
        let up = e.dir;
        v.aim = flat(v.aim, up);
        v.timer -= dt;
        if stunned && (v.phase == WINDS_UP || v.phase == BREATHES) {
            // the wind knocked out of it
            (v.phase, v.timer) = (RESTS, VAC_REST * 0.6);
        }
        let mark = nearest(up, &marks);
        let (arc, to) = mark.map_or((f32::MAX, v.aim), |m| (sphere::arc_dist(up, m.dir, planet.radius), flat(m.dir - up, up)));
        let mut speed = 0.0;
        match v.phase {
            ROLLS => {
                v.aim = turn_toward(v.aim, to, up, 1.8 * dt);
                if arc > VAC_STANDS {
                    speed = e.speed * (1.0 - e.slow);
                } else if v.timer <= 0.0 && v.aim.dot(to) > 0.92 && !stunned && !mark.is_some_and(|m| m.hidden) {
                    (v.phase, v.timer) = (WINDS_UP, VAC_WINDUP);
                }
            }
            WINDS_UP => {
                v.aim = turn_toward(v.aim, to, up, VAC_TURN * dt);
                if v.timer <= 0.0 {
                    (v.phase, v.timer) = (BREATHES, VAC_BREATH);
                    told.breaths += 1;
                }
            }
            BREATHES => {
                v.aim = turn_toward(v.aim, to, up, VAC_TURN * dt);
                if v.timer <= 0.0 {
                    (v.phase, v.timer) = (RESTS, VAC_REST);
                }
            }
            _ if v.timer <= 0.0 => (v.phase, v.timer) = (ROLLS, 0.6),
            _ => {}
        }
        if stunned {
            speed = 0.0;
        }
        let aim = v.aim;
        stroll(&mut e, aim, speed, &props, &planet, dt);
        if v.phase == BREATHES {
            // down it goes, whatever got as far as its mouth
            for (p, thing) in &things {
                let there = !thing.flying && !thing.popping() && sphere::arc_dist(thing.dir, e.dir, planet.radius) < VAC_MOUTH;
                if there && v.bag.len() < VAC_BAG && !gone.contains(&p) {
                    gone.push(p);
                    v.bag.push(thing.kind);
                    told.gems_in += 1;
                }
            }
            for (o, mut other) in &mut crowd {
                if other.elite || other.scale > VAC_EATS_SCALE || is_one(other.kind) || gone.contains(&o) {
                    continue;
                }
                let pull = VAC_SMALL_PULL * suction(e.dir, v.aim, other.dir, planet.radius);
                if pull <= 0.0 {
                    continue;
                }
                let from = other.dir;
                other.dir = sphere::step_toward(from, e.dir, pull * dt / planet.radius);
                if v.eaten.len() < VAC_EATS && sphere::arc_dist(other.dir, e.dir, planet.radius) < VAC_MOUTH {
                    gone.push(o);
                    let Enemy { kind, hp, max_hp, speed, damage, xp, .. } = *other;
                    v.eaten.push(Eaten { kind, hp, max_hp, speed, damage, xp });
                    told.bodies_in += 1;
                }
            }
            // ...but a man is too big for it
            if let Some(m) = marks.iter().find(|m| sphere::arc_dist(m.dir, e.dir, planet.radius) < VAC_MOUTH && m.height < 2.5) {
                let away = flat(m.dir - e.dir, e.dir);
                let away = if away == Vec3::ZERO { v.aim } else { away };
                hits.write(PlayerHitMsg { victim: m.entity, amount: e.damage, from: tf.translation, attacker: Some(id), who: Some(crate::met::Who::Enemy(e.kind)) });
                astro.throw(m.entity, away * VAC_COUGH.0, VAC_COUGH.1);
                fx.write(say(NeighbourFx::Thrown { who: m.pid, vel: away * VAC_COUGH.0, pop: VAC_COUGH.1 }));
                fx.write(say(NeighbourFx::Coughed { dir: e.dir }));
                (v.phase, v.timer) = (RESTS, VAC_REST);
                told.coughs += 1;
            }
        }
        // its own bite is that one: you can stand beside it, if you must
        e.contact_cd = e.contact_cd.max(0.3);
        *vis = EnemyVis { state: v.phase, alt: v.full() * FULL, heading: v.aim };
    }
    for id in gone {
        commands.entity(id).try_despawn();
    }
}

/// Everything it swallowed, at once, and a little more.
pub fn bursts(
    broken: On<Remove, Vacuum>,
    q: Query<(&Enemy, &Vacuum)>,
    mut commands: Commands,
    (assets, things): (Option<Res<EnemyAssets>>, Option<Res<PickupAssets>>),
    planet: Option<Res<CurrentPlanet>>,
    mut fx: MessageWriter<NeighbourFxMsg>,
    mut told: ResMut<NeighbourTelemetry>,
) {
    let (Some(assets), Some(things), Some(planet), Ok((e, v))) = (assets, things, planet, q.get(broken.entity)) else { return };
    if e.hp > 0.0 {
        return;
    }
    let rng = &mut rand::thread_rng();
    let more = (3 + v.bag.len() / 4).min(12);
    let extra = (0..more).map(|i| if i % 3 == 2 { PickupKind::Xp(3.0) } else { PickupKind::Gold(2) });
    for kind in v.bag.iter().copied().chain(extra) {
        pickups::toss_pickup(&mut commands, &things, &planet, e.dir, kind, rng.gen_range(1.4..5.0));
        told.gems_out += 1;
    }
    for (i, o) in v.eaten.iter().enumerate() {
        let way = Quat::from_axis_angle(e.dir, i as f32 * TAU / v.eaten.len() as f32) * v.aim;
        let dir = sphere::offset_dir(e.dir, way, 1.6, planet.radius);
        let id = enemies::spawn_enemy(&mut commands, &assets, &planet, o.kind, dir, false, 1.0, 1.0, rng);
        let o = *o;
        commands.entity(id).insert(Stunned { secs: 2.4 }).entry::<Enemy>().and_modify(move |mut b| {
            (b.hp, b.max_hp, b.speed, b.damage, b.xp) = (o.hp, o.max_hp, o.speed, o.damage, o.xp);
            b.knock = way * 11.0;
        });
        told.bodies_out += 1;
    }
    fx.write(say(NeighbourFx::Burst { dir: e.dir, full: v.full() }));
}

pub fn self_check() -> Result<(), String> {
    let r = 64.0;
    let (mouth, nose) = (Vec3::Y, Vec3::X);
    let at = |way: Vec3, arc: f32| sphere::offset_dir(mouth, way, arc, r);
    if suction(mouth, nose, at(Vec3::X, 8.0), r) < 0.6 {
        return Err("a Graviton does not pull at what stands right in front of it".into());
    }
    if suction(mouth, nose, at(Vec3::NEG_X, 8.0), r) > 0.0 || suction(mouth, nose, at(Vec3::Z, 8.0), r) > 0.0 {
        return Err("a Graviton pulls at what stands behind or beside it".into());
    }
    if suction(mouth, nose, at(Vec3::X, VAC_REACH + 0.5), r) > 0.0 {
        return Err("a Graviton reaches further than its cone shows".into());
    }
    // he can walk out of it: at a run he makes more than three metres a second on it
    if PLAYER_RUN_SPEED - VAC_PULL < 3.0 {
        return Err("nobody gets away from a Graviton".into());
    }
    Ok(())
}
