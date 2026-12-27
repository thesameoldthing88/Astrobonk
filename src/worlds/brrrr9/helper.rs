//! THE HELPER: a plastic penguin to hold on to, for whoever cannot skate yet. The rink has not been
//! open for a long time, and nobody has held on to one of them since; so now they hold on to you.
//!
//! They come eight behind one another, on their bellies, and they do not bite. Whoever gets to you
//! takes hold of your leg, and the next one of him, until you are pulling a row of them and can
//! hardly move. One sharp stop and off they go, past you and over each other; then they get up, all
//! of them, and look at you.
//!
//! The host says who holds whom ([`EnemyVis`]: `HOLDS`, and in `alt` whose leg it is and how far
//! back); where a row hangs is worked out on every machine from where that man has been on ITS
//! screen, so it is never a metre off his heels, and a joiner's own legs are as heavy as the host
//! thinks they are.

use super::cut::{RinkFx, RinkFxMsg};
use super::{lay, slide::Stops};
use crate::bestiary::{turn_toward, EnemyVis, PoseMemo, SelfSteered};
use crate::config::HUG_LEAST;
use crate::content::enemies::EnemyKind;
use crate::enemies::{self, Buried, Enemy, EnemyAssets, Stunned};
use crate::events::devils::Aloft;
use crate::messages::PlayerHitMsg;
use crate::met::Who;
use crate::planet::{CurrentPlanet, PropColliders};
use crate::player::{Player, PlayerId};
use crate::remote::RemoteAstronaut;
use crate::run::{PlayerState, RunState};
use crate::sphere::{self, arc_dist, offset_dir};
use bevy::prelude::*;
use rand::Rng;
use std::collections::{HashMap, VecDeque};

/// How many come in a row, and how many of them one man can have on him.
pub const ROW: usize = 8;
/// Metres between one and the next, sliding and holding on.
const GAP: f32 = 1.35;
const HOLD_GAP: f32 = 0.78;
/// How sharply the first of them can turn (rad/s), and how much slower they are on snow.
const TURNS: f32 = 1.25;
const ON_SNOW: f32 = 0.5;
/// How near is near enough to take hold (m).
const REACH: f32 = 1.15;
/// What a stop has to take off him to shake them off (m/s); then they lie, get up, look, and come again.
const SHAKES: f32 = 2.2;
const LIES: f32 = 0.9;
const LOOKS: f32 = 2.6;
/// A whole row of them is more of a hug than anybody needs: from this many, every so often (s), this
/// much. (They do not mean it.)
const SQUEEZE: (usize, f32, f32) = (6, 1.6, 4.0);

/// `EnemyVis::state`.
pub const SLIDES: u8 = 0;
pub const HOLDS: u8 = 1;
pub const LIES_THERE: u8 = 2;
pub const STANDS: u8 = 3;

/// One step of `EnemyVis::alt` on the wire (`netenemy`: a byte for all of it).
const NOTCH: f32 = crate::config::SKIM_ALTITUDE * 1.25 / 255.0;

/// Whose leg, and how many are between him and it.
fn grip(pid: u8, slot: u8) -> f32 {
    (pid.min(7) as f32 * 16.0 + slot.min(15) as f32) * NOTCH
}

pub fn gripped(vis: &EnemyVis) -> Option<(u8, u8)> {
    let n = (vis.alt / NOTCH).round() as u8;
    (vis.state == HOLDS).then_some((n / 16, n % 16))
}

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Helper {
    /// He has brought the others.
    pub came: bool,
    /// Whom he slides after; nobody: he is the first.
    pub ahead: Option<Entity>,
    pub heading: Vec3,
    /// Seconds of whatever he is at, and until he may take hold again.
    pub t: f32,
    pub cd: f32,
}

/// What the rink's own people did (the headless tests read it; the game does not).
#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct RinkTelemetry {
    pub rows: u32,
    pub hugs: u32,
    pub most: u32,
    pub shaken: u32,
    pub squeezed: u32,
    pub bowled: u32,
    pub sprayed: u32,
    /// Of the cold light, and of what looks up (`events::{aurora, black_ice}`).
    pub frozen: u32,
    pub burst: u32,
    pub cracked: u32,
}

/// Where everybody has been on this machine, newest first: what a row of them hangs along.
#[derive(Resource, Default)]
pub struct Trails(HashMap<u8, (VecDeque<Vec3>, Vec3)>);

impl Trails {
    /// `metres` behind him, along the way he came.
    pub fn behind(&self, pid: u8, metres: f32) -> Option<(Vec3, Vec3)> {
        let (been, look) = self.0.get(&pid)?;
        let mut at = *been.front()?;
        let mut left = metres;
        for next in been.iter().skip(1) {
            let step = arc_dist(at, *next, super::RADIUS);
            if step >= left {
                let ahead = (at - *next).normalize_or_zero();
                return Some((sphere::step_toward(at, *next, left / super::RADIUS), ahead));
            }
            left -= step;
            at = *next;
        }
        // (he has not been anywhere yet: straight out behind him)
        let back = -(*look - at * look.dot(at)).normalize_or(sphere::tangent_frame(at).0);
        Some((offset_dir(at, back, left, super::RADIUS), -back))
    }
}

/// EVERY machine: he goes, and they hang on where he went.
#[allow(clippy::type_complexity)]
pub fn follow(mut trails: ResMut<Trails>, men: Query<(&PlayerId, Option<&Player>, Option<&RemoteAstronaut>), Or<(With<Player>, With<RemoteAstronaut>)>>) {
    for (id, own, far) in &men {
        let (dir, look) = match (own, far) {
            (Some(p), _) => (p.dir, p.look),
            (_, Some(r)) => (r.dir, r.facing),
            _ => continue,
        };
        let (been, faces) = trails.0.entry(id.0).or_default();
        *faces = look;
        match been.get(1) {
            Some(last) if arc_dist(*last, dir, super::RADIUS) < 0.22 => been[0] = dir,
            Some(last) if arc_dist(*last, dir, super::RADIUS) > 6.0 => {
                been.clear();
                been.push_front(dir);
            }
            _ => been.push_front(dir),
        }
        been.truncate(48);
    }
}

/// HOST: all that they do.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn waddle(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    props: Res<PropColliders>,
    assets: Option<Res<EnemyAssets>>,
    run: Res<RunState>,
    trails: Res<Trails>,
    stops: Res<Stops>,
    men: Query<(Entity, &PlayerId, &Player, &PlayerState), Without<Enemy>>,
    mut q: Query<(Entity, &mut Enemy, &mut Helper, &mut EnemyVis, Has<Stunned>), (Without<Buried>, Without<Aloft>)>,
    mut hits: MessageWriter<PlayerHitMsg>,
    mut said: MessageWriter<RinkFxMsg>,
    mut told: ResMut<RinkTelemetry>,
    mut squeeze: Local<HashMap<u8, f32>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 || q.is_empty() {
        return;
    }
    let rng = &mut rand::thread_rng();
    let up_there: Vec<_> = men.iter().filter(|(_, _, _, ps)| !ps.dead).map(|(e, id, p, _)| (e, id.0, p.dir, p.vel_t, p.height)).collect();
    // ---- who holds whom, in what order: a gap in a row closes up
    let mut held: HashMap<u8, Vec<(u8, Entity)>> = HashMap::new();
    for (id, e, _, vis, _) in &q {
        if let (Some((pid, slot)), true) = (gripped(vis), e.hp > 0.0) {
            held.entry(pid).or_default().push((slot, id));
        }
    }
    let mut slot_of: HashMap<Entity, u8> = HashMap::new();
    for row in held.values_mut() {
        row.sort_by_key(|r| r.0);
        slot_of.extend(row.iter().enumerate().map(|(i, r)| (r.1, i as u8)));
    }
    // ---- one sharp stop
    let mut off: HashMap<u8, Vec3> = HashMap::new();
    for (e, pid, _, vel, high) in &up_there {
        if held.contains_key(pid) && (stops.lost(*e) > SHAKES || *high > 3.2) {
            off.insert(*pid, *vel);
            said.write(RinkFxMsg { fx: RinkFx::Shaken { who: *pid, many: held[pid].len() as u8 }, from_wire: false });
            told.shaken += held[pid].len() as u32;
        }
    }
    let ahead: HashMap<Entity, (Vec3, u8)> = q.iter().filter(|(_, e, ..)| e.hp > 0.0).map(|(id, e, _, vis, _)| (id, (e.dir, vis.state))).collect();
    for (id, mut e, mut h, mut vis, stunned) in &mut q {
        enemies::tick_enemy(&mut e, dt);
        h.cd -= dt;
        h.t += dt;
        if h.heading == Vec3::ZERO {
            h.heading = vis.heading;
        }
        if !h.came {
            h.came = true;
            told.rows += 1;
            // the other seven come out from behind him
            if let Some(assets) = &assets {
                let sc = crate::run::scaling::Scaling::for_run(&run, up_there.len().max(1));
                let mut last = id;
                for i in 1..ROW {
                    let dir = offset_dir(e.dir, -h.heading, GAP * i as f32, super::RADIUS);
                    let next = enemies::spawn_enemy_at(&mut commands, assets, &planet, EnemyKind::Helper, dir, false, &sc, rng);
                    commands.entity(next).insert(Helper { came: true, ahead: Some(last), heading: h.heading, ..default() });
                    last = next;
                }
            }
        }
        // ---- holding on
        if let Some((pid, _)) = gripped(&vis) {
            let slot = slot_of.get(&id).copied().unwrap_or(0);
            let man = up_there.iter().find(|m| m.1 == pid);
            let spot = trails.behind(pid, 0.72 + HOLD_GAP * slot as f32);
            match (man, spot, off.get(&pid)) {
                (Some(_), Some((dir, way)), None) if !stunned && e.knock.length() < 3.0 => {
                    (e.dir, h.heading) = (dir, way);
                    e.knock = Vec3::ZERO;
                    *vis = EnemyVis { state: HOLDS, alt: grip(pid, slot), heading: way };
                }
                (_, _, why) => {
                    // past him, and over one another
                    if let Some(vel) = why {
                        let side = vel.normalize_or(h.heading).cross(e.dir) * rng.gen_range(-5.0..5.0);
                        e.knock = *vel * rng.gen_range(0.9..1.35) + side;
                    }
                    (h.t, h.cd, h.ahead) = (0.0, LIES + LOOKS + 0.5, None);
                    *vis = EnemyVis { state: LIES_THERE, alt: 0.0, heading: h.heading };
                }
            }
            continue;
        }
        let near = up_there.iter().max_by(|a, b| a.2.dot(e.dir).total_cmp(&b.2.dot(e.dir)));
        let to_him = near.map_or(h.heading, |m| (m.2 - e.dir * m.2.dot(e.dir)).normalize_or(h.heading));
        match vis.state {
            LIES_THERE | STANDS => {
                h.heading = go(&mut e, h.heading, 0.0, &props, &planet, dt);
                if h.t > LIES + LOOKS {
                    h.t = 0.0;
                    *vis = EnemyVis { state: SLIDES, alt: 0.0, heading: to_him };
                    h.heading = to_him;
                } else if h.t > LIES {
                    *vis = EnemyVis { state: STANDS, alt: 0.0, heading: to_him };
                }
                continue;
            }
            _ => {}
        }
        // ---- on their bellies
        let ice = lay::snow(e.dir) < 0.0;
        let mut speed = e.speed * (1.0 - e.slow) * if ice { 1.0 } else { ON_SNOW };
        let first = h.ahead.and_then(|a| ahead.get(&a)).filter(|(_, state)| *state == SLIDES);
        match first {
            Some((dir, _)) => {
                let gap = arc_dist(e.dir, *dir, super::RADIUS);
                let way = (*dir - e.dir * dir.dot(e.dir)).normalize_or(h.heading);
                h.heading = turn_toward(h.heading, way, e.dir, 7.0 * dt);
                speed *= (gap / GAP).clamp(0.0, 1.7);
            }
            None => {
                h.ahead = None;
                let sway = (h.t * 1.6 + e.wobble).sin() * 0.35;
                let want = Quat::from_axis_angle(e.dir, sway) * to_him;
                h.heading = turn_toward(h.heading, want, e.dir, TURNS * dt);
            }
        }
        if stunned {
            speed = 0.0;
        }
        let heading = h.heading;
        h.heading = go(&mut e, heading, speed, &props, &planet, dt);
        *vis = EnemyVis { state: SLIDES, alt: 0.0, heading: h.heading };
        if h.cd > 0.0 || stunned {
            continue;
        }
        // ---- there he is
        for (_, pid, dir, _, high) in &up_there {
            let row = held.entry(*pid).or_default();
            // (one can take hold of him, or of whoever has)
            let tail = trails.behind(*pid, HOLD_GAP * row.len() as f32).map_or(*dir, |t| t.0);
            let far = arc_dist(e.dir, *dir, super::RADIUS).min(arc_dist(e.dir, tail, super::RADIUS));
            if row.len() < ROW && *high < 1.2 && far < REACH && !off.contains_key(pid) {
                let slot = row.len() as u8;
                row.push((slot, id));
                h.t = 0.0;
                *vis = EnemyVis { state: HOLDS, alt: grip(*pid, slot), heading: h.heading };
                told.hugs += 1;
                told.most = told.most.max(slot as u32 + 1);
                said.write(RinkFxMsg { fx: RinkFx::Hugged { who: *pid, many: slot + 1 }, from_wire: false });
                break;
            }
        }
    }
    // ---- too much of a good thing
    for (victim, pid, dir, ..) in &up_there {
        let many = held.get(pid).map_or(0, |r| r.len());
        let t = squeeze.entry(*pid).or_default();
        *t = if many >= SQUEEZE.0 { *t + dt } else { 0.0 };
        if *t > SQUEEZE.1 {
            *t = 0.0;
            told.squeezed += 1;
            hits.write(PlayerHitMsg { victim: *victim, amount: SQUEEZE.2, from: planet.surface_point(*dir), attacker: None, who: Some(Who::Enemy(EnemyKind::Helper)) });
        }
    }
}

/// One step of a body that slides on its belly (`neighbours::stroll`, without the legs).
fn go(e: &mut Enemy, way: Vec3, speed: f32, props: &PropColliders, planet: &CurrentPlanet, dt: f32) -> Vec3 {
    let r = planet.surface(e.dir);
    let (mut dir, vel) = sphere::advance(e.dir, way * speed.max(0.001), r, dt);
    if e.knock.length_squared() > 0.001 {
        dir = sphere::advance(dir, e.knock, r, dt).0;
    }
    e.dir = props.resolve(dir, 0.0, e.scale * 0.4, planet.radius).unwrap_or(dir);
    (vel - e.dir * vel.dot(e.dir)).normalize_or(way)
}

/// EVERY machine, for the bodies it moves: how many hang on him.
pub fn weigh(q: Query<(&Enemy, &EnemyVis), Without<Buried>>, mut men: Query<(&PlayerId, &mut PlayerState), With<Player>>) {
    for (id, mut ps) in &mut men {
        let n = q.iter().filter(|(e, vis)| e.kind == EnemyKind::Helper && gripped(vis).is_some_and(|(pid, _)| pid == id.0)).count();
        if n > 0 {
            (ps.held, ps.holders) = (0.12, n.min(ROW) as u8);
        }
    }
}

/// EVERY machine: on their bellies, upright, or hanging on; after the crowd has been posed.
#[allow(clippy::type_complexity)]
pub fn pose(
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    trails: Res<Trails>,
    mut q: Query<(&mut Enemy, &EnemyVis, &mut PoseMemo, &mut Transform), (Without<Buried>, Without<Aloft>)>,
) {
    let (dt, now) = (time.delta_secs(), time.elapsed_secs());
    for (mut e, vis, mut memo, mut tf) in &mut q {
        if e.kind != EnemyKind::Helper {
            continue;
        }
        let mut face = if vis.heading == Vec3::ZERO { memo.heading } else { vis.heading };
        if let Some((pid, slot)) = gripped(vis) {
            if let Some((dir, way)) = trails.behind(pid, 0.72 + HOLD_GAP * slot as f32) {
                (e.dir, face) = (dir, way);
            }
        }
        let up = e.dir;
        // how far over: flat on the ice, tipped forward with both flippers round a leg, or straight up
        let (want, rate) = match vis.state {
            SLIDES => (1.42, 7.0),
            HOLDS => (0.62 + 0.05 * (now * 6.0 + e.wobble).sin(), 9.0),
            LIES_THERE => (1.50, 12.0),
            _ => (0.0, 4.5),
        };
        memo.spin += (want - memo.spin) * (1.0 - (-rate * dt).exp());
        memo.facing = if memo.facing == Vec3::ZERO { face } else { turn_toward(memo.facing, face, up, if vis.state == LIES_THERE { 9.0 } else { 14.0 } * dt) };
        let flat = (memo.spin / 1.45).clamp(0.0, 1.0);
        // (upright they stand with their feet on it; lying, half a belly over it)
        let high = e.scale * (0.6 + (0.34 - 0.6) * flat);
        let wag = match vis.state {
            SLIDES => 0.10 * (now * 5.0 + e.wobble).sin(),
            STANDS => 0.05 * (now * 2.0 + e.wobble).sin(),
            _ => 0.0,
        };
        // (whoever has been thrown goes round and round)
        let whirl = if vis.state == LIES_THERE { now * 9.0 * (e.knock.length() / 8.0).min(1.0) } else { 0.0 };
        tf.translation = planet.surface_point(up) + up * high;
        tf.rotation = sphere::frame_quat(up, memo.facing) * Quat::from_rotation_y(whirl) * Quat::from_rotation_x(-memo.spin) * Quat::from_rotation_z(wag);
        tf.scale = Vec3::splat(e.scale);
    }
}

/// Nobody brings anybody from one world to the next.
pub fn let_go(mut trails: ResMut<Trails>) {
    trails.0.clear();
}

/// Given a body when it is spawned (`bestiary::attach`).
pub fn attach(cmd: &mut bevy::ecs::system::EntityCommands, dir: Vec3, heading: Vec3) {
    cmd.insert((EnemyVis { heading, ..default() }, PoseMemo::new(dir), SelfSteered, Helper { heading, ..default() }));
}

pub fn self_check() -> Result<(), String> {
    for (pid, slot) in [(0u8, 0u8), (1, 7), (3, 4)] {
        // (as it comes out of a byte on the other side)
        let sent = (grip(pid, slot) / (NOTCH * 255.0) * 255.0).round() / 255.0 * NOTCH * 255.0;
        if gripped(&EnemyVis { state: HOLDS, alt: sent, heading: Vec3::X }) != Some((pid, slot)) {
            return Err(format!("nobody knows whose leg {pid}/{slot} is"));
        }
    }
    let least = 1.0 - crate::config::HUG_SLOW * ROW as f32;
    if least > HUG_LEAST {
        return Err("a whole row of them does not stop him".into());
    }
    let mut trails = Trails::default();
    let look = Vec3::X;
    let been: VecDeque<Vec3> = (0..40).map(|i| offset_dir(Vec3::Y, -Vec3::X, i as f32 * 0.25, super::RADIUS)).collect();
    trails.0.insert(1, (been, look));
    for m in [0.5f32, 4.0, 12.0] {
        let Some((d, way)) = trails.behind(1, m) else { return Err("nobody is behind him".into()) };
        if (arc_dist(d, Vec3::Y, super::RADIUS) - m).abs() > 0.05 || way.dot(Vec3::X) < 0.9 || d.x > 0.0 {
            return Err(format!("the row hangs in the wrong place at {m} m"));
        }
    }
    Ok(())
}
