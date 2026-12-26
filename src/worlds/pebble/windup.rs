//! THE WIND-UP: a tin mouse with a key in its back. (`docs/ACT_THREE.md` §5; built like the seven
//! neighbours of Act II, and on their lanes.)
//!
//! It picks a way that goes through him, and then it runs dead straight, rattling, right round the
//! world, until its key has run down. In front it is tin, and nothing gets through; it cannot
//! steer, so one step aside is all it takes. Then it has gone past, and there is the key.
//!
//! A blow to its back costs it nothing: it is wound up again, turns about on the spot and runs the
//! way it was sent, away from whoever hit it, through all its friends. That way round, it is his.
//! After a lap it stands there again, and whoever comes by with a wrench may have another go, until
//! the spring breaks.
//!
//! What a joiner knows of it is its `EnemyVis`: what it is doing, and which way.

use super::RADIUS;
use crate::bestiary::{EnemyVis, PoseMemo, SelfSteered};
use crate::bits::Bits;
use crate::content::enemies::EnemyKind;
use crate::enemies::{self, Boss, Buried, Enemy, Stunned};
use crate::messages::*;
use crate::neighbours::{flat, nearest, Astronauts, NeighbourFx, NeighbourFxMsg};
use crate::planet::{CurrentPlanet, PropColliders};
use crate::run::RunState;
use crate::sphere;
use bevy::ecs::system::EntityCommands;
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// `EnemyVis::state`: for them, for nobody, for him, and being turned about on the spot.
pub const RUNS: u8 = 0;
pub const DOWN: u8 = 1;
pub const HIS: u8 = 2;
pub const TURNS: u8 = 3;

/// How fast it goes, for them and for him (m/s). He makes eight and a half: nobody runs away from it.
pub const SPEED: f32 = 9.6;
const SENT: f32 = 14.0;
/// Over the last of its spring it goes slower and slower (metres), but never slower than this share.
const SLOWS: (f32, f32) = (16.0, 0.10);
/// How long it is being turned about.
pub const TURN: f32 = 0.42;
/// Either side of its nose it is tin, and either side of its key it can be wound (radians).
const TIN: f32 = 1.15;
const KEY: f32 = 1.20;
/// What is left of a blow on the tin.
const THROUGH: f32 = 0.10;
/// What it does to a man it runs into: along its way, and up (m/s).
const BUMP: (f32, f32) = (5.0, 6.5);
/// What it does to its friends: how hard (times what the hour is worth), and which way they go.
const BLOW: f32 = 60.0;
const OVER: (f32, f32) = (17.0, 13.0);
/// After so many times wound, its spring goes.
const WINDS: u8 = 3;

/// The spring in it.
#[derive(Component, Clone, Debug, Default)]
pub struct Windup {
    /// The line it runs along lies square to this.
    axis: Vec3,
    /// Where on that line it is. (A block in its way pushes it aside, and it comes back.)
    on: Vec3,
    /// How far it still gets (m).
    left: f32,
    /// Whose it is, once somebody has wound it.
    pub his: Option<Entity>,
    pub winds: u8,
    /// Seconds of turning about left, and where to.
    turning: f32,
    to: Vec3,
    /// Not the same man twice in a moment.
    again: f32,
    /// Whom it has had on this lap.
    had: Vec<Entity>,
}

/// The key itself, as a blow finds it (`combat::apply_hits`).
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Key {
    /// It was turned since anybody looked, and by whom, and which way the blow went.
    pub turned: Option<(Option<Entity>, Vec3)>,
    /// The spring has gone: whatever comes now goes through.
    pub broke: bool,
    /// When it last said that nothing gets through.
    said: f32,
}

impl Key {
    /// Whether it says so again (`BLOCK`: once in half a second, from in front only).
    pub fn speaks(&mut self, now: f32) -> bool {
        let ok = self.turned.is_none() && now - self.said > 0.5;
        if ok {
            self.said = now;
        }
        ok
    }
}

/// What a blow at it finds.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Finds {
    Tin,
    Back,
    Side,
}

/// Where on it a blow lands that pushes `knock`, or comes from whoever stands at `from`: the same
/// for the host who settles it and for a joiner who foresees it.
pub fn finds(at: Vec3, vis: &EnemyVis, knock: Vec3, from: Option<Vec3>) -> Finds {
    let nose = flat(vis.heading, at);
    let push = flat(knock, at);
    let came = if knock.length_squared() > 1e-6 && push != Vec3::ZERO { -push } else { from.map_or(Vec3::ZERO, |f| flat(f - at, at)) };
    if came == Vec3::ZERO || nose == Vec3::ZERO {
        return Finds::Side;
    }
    let k = came.dot(nose);
    match vis.state {
        // (while it is his, or being turned, nothing he does can hurt it)
        HIS | TURNS => Finds::Tin,
        _ if -k > KEY.cos() => Finds::Back,
        RUNS if k > TIN.cos() => Finds::Tin,
        _ => Finds::Side,
    }
}

/// HOST, from `combat::apply_hits`: what is left of a blow, and whether it says BLOCK.
pub fn struck(key: &mut Key, at: Vec3, vis: &EnemyVis, msg: &HitMsg, from: Option<Vec3>, amount: f32) -> (f32, bool) {
    if key.broke {
        return (amount, false);
    }
    match finds(at, vis, msg.knock, from) {
        Finds::Tin => (amount * THROUGH * (vis.state == RUNS) as u8 as f32, true),
        Finds::Back => {
            let push = flat(msg.knock, at);
            let way = if push != Vec3::ZERO { push } else { from.map_or(vis.heading, |f| flat(at - f, at)) };
            key.turned.get_or_insert((msg.source, way));
            (0.0, true)
        }
        Finds::Side => (amount, false),
    }
}

/// `neighbours::attach`.
pub fn attach(cmd: &mut EntityCommands, dir: Vec3, heading: Vec3) {
    let vis = EnemyVis { heading, ..default() };
    cmd.insert(((vis, PoseMemo::new(dir)), SelfSteered, Windup { on: dir, ..default() }, Key::default()));
}

/// Once round, as the ground goes.
fn lap(planet: &CurrentPlanet) -> f32 {
    TAU * planet.radius
}

/// A line from `at` that goes by `mark`, and has as little as possible standing on it: a few are
/// tried, each a little to one side of him.
fn aim(at: Vec3, mark: Vec3, props: &PropColliders, planet: &CurrentPlanet) -> Vec3 {
    let to = flat(mark - at, at);
    let to = if to == Vec3::ZERO { sphere::tangent_frame(at).0 } else { to };
    let mut best = (f32::MAX, to);
    for i in 0..9 {
        let off = (i as f32 / 2.0).ceil() * if i % 2 == 0 { 0.045 } else { -0.045 };
        let way = Quat::from_axis_angle(at, off) * to;
        let axis = at.cross(way).normalize_or(Vec3::X);
        let mut bad = off.abs() * 4.0;
        for k in 1..60 {
            let d = Quat::from_axis_angle(axis, k as f32 / 60.0 * TAU) * at;
            if let Some(p) = props.resolve(d, 0.0, 0.8, planet.radius) {
                bad += sphere::arc_dist(p, d, planet.radius).min(2.0) * if k < 25 { 2.0 } else { 1.0 };
            }
        }
        if bad < best.0 {
            best = (bad, way);
        }
    }
    best.1
}

/// HOST: off it goes.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn run(
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    props: Res<PropColliders>,
    run: Res<RunState>,
    mut astro: Astronauts,
    mut mice: Query<(Entity, &mut Enemy, &mut Windup, &mut Key, &mut EnemyVis, Has<Stunned>)>,
    crowd: Query<(Entity, &Enemy, &Transform), (Without<Windup>, Without<Buried>, Without<Boss>, Without<crate::interact::Pot>, Without<crate::bosses::Part>)>,
    mut hurt: MessageWriter<PlayerHitMsg>,
    mut hits: MessageWriter<HitMsg>,
    mut fx: MessageWriter<NeighbourFxMsg>,
    mut told: ResMut<crate::neighbours::NeighbourTelemetry>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 || mice.is_empty() {
        return;
    }
    let marks = astro.marks();
    let worth = crate::run::scaling::Scaling::for_run(&run, marks.len().max(1)).hp;
    for (id, mut e, mut w, mut key, mut vis, stunned) in &mut mice {
        enemies::tick_enemy(&mut e, dt);
        // (it has teeth painted on)
        e.contact_cd = e.contact_cd.max(0.5);
        w.again = (w.again - dt).max(0.0);
        if w.axis == Vec3::ZERO {
            // it has seen him, and that is the last it sees
            let mark = nearest(e.dir, &marks).map_or(e.dir, |m| m.dir);
            let way = aim(e.dir, mark, &props, &planet);
            (w.on, w.axis) = (e.dir, e.dir.cross(way).normalize_or(Vec3::X));
            // once round, and as far as he is from here: it runs down where he was
            w.left = lap(&planet) + sphere::arc_dist(e.dir, mark, planet.radius);
        }
        if let Some((by, way)) = key.turned.take() {
            if w.winds < WINDS && matches!(vis.state, RUNS | DOWN) {
                w.winds += 1;
                (w.his, w.turning, w.to) = (by, TURN, flat(way, e.dir));
                w.had.clear();
                vis.state = TURNS;
                told.wound += 1;
            }
        }
        if vis.state == TURNS {
            w.turning -= dt;
            let from = w.axis.cross(e.dir);
            vis.heading = flat(from, e.dir);
            if w.turning <= 0.0 {
                let to = if w.to == Vec3::ZERO { from } else { w.to };
                (w.on, w.axis, w.left) = (e.dir, e.dir.cross(to).normalize_or(Vec3::X), lap(&planet));
                vis.state = HIS;
                vis.heading = flat(to, e.dir);
            }
            continue;
        }
        if vis.state == DOWN || stunned {
            if e.knock.length_squared() > 0.001 {
                let d = sphere::advance(e.dir, e.knock, planet.surface(e.dir), dt).0;
                e.dir = props.resolve(d, 0.0, e.scale * 0.4, planet.radius).unwrap_or(d);
                // (it still looks where it was going)
                (w.on, w.axis) = (e.dir, e.dir.cross(flat(vis.heading, e.dir)).normalize_or(w.axis));
            }
            continue;
        }
        let his = vis.state == HIS;
        let spring = (w.left / SLOWS.0).clamp(SLOWS.1, 1.0).powf(0.7);
        let speed = if his { SENT } else { SPEED * (1.0 - 0.6 * e.slow) } * spring;
        let r = planet.surface(e.dir);
        let was = e.dir;
        w.on = Quat::from_axis_angle(w.axis, speed * dt / r) * w.on;
        w.left -= speed * dt;
        e.dir = props.resolve(w.on, 0.0, e.scale * 0.45, planet.radius).unwrap_or(w.on);
        e.knock = Vec3::ZERO;
        e.stride = (e.stride + sphere::arc_dist(was, e.dir, planet.radius) * crate::horde::STRIDE_RATE) % TAU;
        let way = flat(w.axis.cross(w.on), e.dir);
        vis.heading = way;
        told.scurried += speed * dt;
        if his {
            // through all its friends
            let side = way.cross(e.dir);
            for (other, o, tf) in &crowd {
                let arc = sphere::arc_dist(o.dir, e.dir, planet.radius);
                if arc > 0.55 * (e.scale + o.scale) + 0.25 || o.hp <= 0.0 || w.had.contains(&other) {
                    continue;
                }
                if (tf.translation - planet.surface_point(o.dir)).dot(o.dir) > 2.4 + o.scale {
                    continue; // (over its ears)
                }
                w.had.push(other);
                let left = flat(o.dir - e.dir, e.dir).dot(side).signum();
                hits.write(HitMsg { source: w.his, target: other, amount: BLOW * worth, crit: false, knock: way * OVER.0 + side * left * 4.0 + o.dir * OVER.1, by: HitBy::Other });
                told.mown += 1;
            }
        } else if w.again <= 0.0 {
            for m in &marks {
                if m.height > 1.25 * e.scale || sphere::arc_dist(m.dir, e.dir, planet.radius) > 0.55 * e.scale + crate::config::PLAYER_RADIUS {
                    continue;
                }
                w.again = 0.8;
                hurt.write(PlayerHitMsg { victim: m.entity, amount: e.damage, from: planet.surface_point(e.dir), attacker: Some(id), who: None });
                let vel = way * BUMP.0;
                astro.throw(m.entity, vel, BUMP.1);
                fx.write(NeighbourFxMsg { fx: NeighbourFx::Thrown { who: m.pid, vel, pop: BUMP.1 }, from_wire: false });
                told.touched += 1;
            }
        }
        if w.left <= 0.0 {
            vis.state = DOWN;
            if w.winds >= WINDS {
                // the spring goes, and he has it to his credit
                key.broke = true;
                hits.write(HitMsg { source: w.his, target: id, amount: e.hp, crit: false, knock: e.dir * 14.0, by: HitBy::Other });
            }
            w.his = None;
        }
    }
}

/// How it stands, on every machine (`neighbours::look::pose`): on its wheels, spun about while it
/// is wound, nose down when it has run down.
pub fn stands(ground: Vec3, e: &Enemy, vis: &EnemyVis, memo: &PoseMemo, facing: Vec3) -> (Vec3, Quat) {
    let up = e.dir;
    let foot = up * 0.6 * e.scale;
    let level = sphere::frame_quat(up, facing);
    match vis.state {
        TURNS => {
            // up on its toes, twice about, and down
            let k = (memo.age / TURN).clamp(0.0, 1.0);
            let hop = (k * PI).sin() * 0.45 * e.scale;
            (ground + foot + up * hop, Quat::from_axis_angle(up, 2.0 * TAU * k * k * (3.0 - 2.0 * k)) * level)
        }
        DOWN => {
            let k = (memo.age / 0.5).min(1.0);
            let nod = 0.13 * k + 0.10 * (1.0 - k) * (memo.age * 21.0).sin();
            (ground + foot - up * 0.03 * k * e.scale, level * Quat::from_rotation_x(-nod))
        }
        _ => (ground + foot, level),
    }
}

/// What it is told that its wheels do not say (`neighbours::look::says`): the word is its state, the
/// heat how far it has been wound.
pub fn word(vis: &EnemyVis, age: f32) -> (u32, f32) {
    (vis.state as u32, if vis.state == TURNS { (age / TURN).clamp(0.05, 1.0) } else { 0.0 })
}

// ------------------------------------------------------------------------------- for eyes and ears

#[derive(Default)]
struct Was {
    state: u8,
    at: Vec3,
    /// Metres since it last rattled, and since it last kicked something up.
    rattle: f32,
    dust: f32,
}

/// EVERY machine with a picture: what it kicks up, what it says, and that it is his now.
#[allow(clippy::type_complexity)]
fn show(
    mut commands: Commands,
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    ear: crate::audio::Ear,
    going: crate::foley::Going,
    q: Query<(Entity, &Enemy, &EnemyVis, &Transform), (With<PoseMemo>, Without<Buried>)>,
    mut was: Local<HashMap<Entity, Was>>,
    mut out: MessageWriter<SfxAt>,
) {
    let dt = time.delta_secs();
    let Some(planet) = planet else { return };
    if dt <= 0.0 || !going.on() {
        return;
    }
    was.retain(|e, _| q.contains(*e));
    // (of the rattling ones he hears the two that are nearest)
    let mut near: Vec<(f32, Entity)> = Vec::new();
    for (id, e, vis, tf) in &q {
        if e.kind == EnemyKind::WindUp && matches!(vis.state, RUNS | HIS) {
            near.push((ear.far(tf.translation), id));
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(2);
    for (id, e, vis, tf) in &q {
        if e.kind != EnemyKind::WindUp {
            continue;
        }
        let fresh = !was.contains_key(&id);
        let w = was.entry(id).or_insert(Was { state: vis.state, at: e.dir, ..default() });
        let (before, up, pos, size) = (w.state, e.dir, tf.translation, e.scale);
        let ground = planet.surface_point(up);
        let changed = !fresh && before != vis.state;
        w.state = vis.state;
        let gone = sphere::arc_dist(w.at, up, planet.radius).min(2.0);
        w.at = up;
        let back = -flat(vis.heading, up);
        let key = pos + up * 0.55 * size + back * 0.25 * size;
        if changed {
            match vis.state {
                TURNS => {
                    out.write(SfxAt::new(Sfx::Wound, pos));
                    crate::fx::draw(&mut commands, move |b: &mut Bits| {
                        b.cheer(key, up, 7, 4.2, crate::bits::GOLD);
                        b.dust(ground, up, Vec3::ZERO, 9, 3.4, 0.24);
                    });
                }
                DOWN => {
                    out.write(SfxAt { db: -8.0, pitch: -7.0, ..SfxAt::new(Sfx::Rattle, pos) });
                    crate::fx::draw(&mut commands, move |b: &mut Bits| b.dust(ground, up, back, 4, 1.4, 0.18));
                }
                _ => {}
            }
        }
        if matches!(vis.state, RUNS | HIS) {
            w.rattle += gone;
            w.dust += gone;
            if w.rattle > 2.6 {
                w.rattle = 0.0;
                if near.iter().any(|(far, n)| *n == id && *far < 34.0) {
                    let his = vis.state == HIS;
                    out.write(SfxAt { db: if his { 1.0 } else { 0.0 }, pitch: if his { 3.0 } else { 0.0 }, ..SfxAt::new(Sfx::Rattle, pos) });
                }
            }
            let his = vis.state == HIS;
            if w.dust > if his { 0.55 } else { 1.1 } {
                w.dust = 0.0;
                crate::fx::draw(&mut commands, move |b: &mut Bits| {
                    let foot = ground + back * 0.62 * size + up * 0.10;
                    let col = b.dust;
                    b.add(crate::bits::Bit::new(crate::bits::Shape::Puff, foot, up, 0.20 * size, 0.42, col * 1.2).to(col).vel(back * 1.4 + up * 0.9).drag(2.0).filler());
                    if his {
                        // his: gold behind it, as behind everything that is
                        b.add(crate::bits::Bit::new(crate::bits::Shape::Star, key, up, 0.16 * size, 0.55, crate::bits::GOLD * 1.9).vel(back * 1.8 + up * 1.2).falls(3.0).spin(0.4, 6.0));
                    }
                });
            }
        }
    }
}

pub fn looks(app: &mut App) {
    let live = in_state(crate::AppState::InRun).and(crate::world_live).and(resource_exists::<CurrentPlanet>);
    app.add_systems(Update, show.after(crate::neighbours::look::pose).before(crate::foley::play_placed).run_if(live));
}

/// Headless RULES: from in front it is tin, from behind there is the key, and once it is his nobody
/// can break it for him; and there is a way through what stands about.
pub fn self_check() -> Result<(), String> {
    let up = Vec3::Y;
    let vis = |state| EnemyVis { state, alt: 0.0, heading: Vec3::X };
    // (a shot that flies towards minus x meets the nose of one that runs towards plus x)
    let all = [
        (RUNS, Vec3::NEG_X, Finds::Tin),
        (RUNS, Vec3::X, Finds::Back),
        (RUNS, Vec3::Z, Finds::Side),
        (DOWN, Vec3::NEG_X, Finds::Side),
        (DOWN, Vec3::X, Finds::Back),
        (HIS, Vec3::X, Finds::Tin),
        (TURNS, Vec3::X, Finds::Tin),
    ];
    for (state, knock, want) in all {
        let got = finds(up, &vis(state), knock * 5.0, None);
        if got != want {
            return Err(format!("the wind-up in state {state} meets a blow towards {knock}: {got:?}, not {want:?}"));
        }
        // (and a beam that pushes nobody is known by where it comes from)
        let from = Quat::from_axis_angle(knock.cross(up).normalize(), 0.2) * up;
        let got = finds(up, &vis(state), Vec3::ZERO, Some(from));
        if got != want {
            return Err(format!("the wind-up in state {state} and a beam from {from}: {got:?}, not {want:?}"));
        }
    }
    if EnemyKind::WindUp.def().speed != SPEED {
        return Err("the wind-up's row and its rules do not agree on how fast it is".into());
    }
    // it has to get past him: a lap and the way to him
    let secs = TAU * RADIUS / SPEED;
    if !(8.0..=18.0).contains(&secs) {
        return Err(format!("the wind-up takes {secs:.1} s round the world"));
    }
    Ok(())
}

impl Windup {
    /// For a test that has not got all day.
    pub fn cut_short(&mut self, left: f32) {
        self.left = self.left.min(left);
    }
}
