//! THE TRAIN. An engine, three wagons and a whistle, on one track right round the world, tilted
//! twenty degrees. It has been going round since before anybody came, and it does not stop.
//!
//! It is where the clock of the stage says it is, on every machine ([`Timetable`]): nothing of it is
//! simulated, and nothing of it goes over the wire. What it does to a body it does in one place, on
//! every machine that moves that body (`player::player_physics`, a friend's own prediction too):
//!
//! * Its track is a rail like any other (`techs`), but one without an end: it can be ground on all the
//!   way round, for ever.
//! * Whoever stands in front of it is bowled over: up, and out of its way, and a little hurt.
//! * Whoever slides into the back of it is handed up onto the roof.
//! * Its roof is ground that goes somewhere. He walks on it, jumps on it and comes down on it again,
//!   because he goes along with it until his boots are on the marble.
//! * And there is a bridge ([`GATE`]): three blocks, and just high enough for a train. Whoever rides
//!   on the roof and thinks of something else is wiped off it. (Up there the horde cannot reach him,
//!   and nobody may stay where the horde cannot reach him without doing anything for it.)
//!
//! What it does to the horde the host does ([`skittles`]).

use super::RADIUS;
use crate::bits::{self, Bits};
use crate::config::{GRIND_STEP, PLAYER_RADIUS};
use crate::content::planets::PlanetKind;
use crate::enemies::{Buried, Enemy};
use crate::meshkit::{at, MeshData};
use crate::messages::*;
use crate::net::NetRole;
use crate::planet::CurrentPlanet;
use crate::player::{LocalPlayer, Player};
use crate::run::{PlayerState, RunState};
use crate::scenery::kit::{card, circle, put, turn_x, turn_y, Glow, Paints};
use crate::sphere;
use crate::techs::MoveTech;
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Where its track passes nearest to where he lands, which way it goes there, and what is to the
/// right of that. (Seven metres off, a little to the left, and away to the right over the horizon. It
/// passes the door at the back of the world as near.)
const NEAR: Vec3 = Vec3::new(-0.16057, 0.93969, -0.30199);
const WAY: Vec3 = Vec3::new(0.88295, 0.0, -0.46947);
const RIGHT: Vec3 = Vec3::new(0.44116, 0.34202, 0.82970);

/// Once round (m), and how fast it goes (m/s): a little more than he runs, so that nobody gets away
/// from it along the rails; and a good deal less than he slides on them.
pub const LAP: f32 = TAU * RADIUS;
pub const SPEED: f32 = 9.5;
/// It comes past where he lands for the first time so many seconds after he has (and a little more, by
/// the seed): he has got up, and looked round, and is alone with it.
const FIRST: f32 = 8.0;

/// Half of how wide it is.
const HALF: f32 = 1.05;
/// Its five parts, from the tip of its nose backwards: from, to, how high (m). A wagon has the gap in
/// front of it as well: nobody falls down between two.
const CARS: [(f32, f32, f32); 5] = [(0.0, 2.35, 1.95), (2.35, 4.20, 2.90), (4.20, 8.30, 2.20), (8.30, 12.40, 2.20), (12.40, 16.50, 2.20)];
/// How long the gap is.
const GAP: f32 = 0.45;
pub const LONG: f32 = 16.5;

/// The bridge: how far along the track, half of how deep, its opening, and from where to where it is
/// in the way of whoever stands on a roof (his boots, m).
pub const GATE: f32 = 9.0;
const GATE_DEEP: f32 = 0.6;
const ARCH: f32 = 1.45;
const SPRING: f32 = 1.75;
const LINTEL: (f32, f32) = (1.75, 4.0);

/// What being in its way does: up, along, aside (m/s), and how much of him it costs.
const TOSS: (f32, f32, f32) = (11.2, 6.5, 5.0);
const BUMP: f32 = 8.0;
/// Handed up onto the roof from behind (m/s).
const LIFT: f32 = 9.4;
/// ...and what the bridge says.
const WIPE: (f32, f32, f32) = (4.6, 2.2, 5.0);
/// Seconds before it may have the same man again.
const AGAIN: f32 = 0.9;
/// What it does to somebody of the horde, before the world's own measure of them.
const BLOW: f32 = 90.0;

/// The place `s` metres along its track; and the way it goes there.
pub fn on_track(s: f32) -> Vec3 {
    let a = s / RADIUS;
    (NEAR * a.cos() + WAY * a.sin()).normalize()
}
pub fn way_at(s: f32) -> Vec3 {
    let a = s / RADIUS;
    (WAY * a.cos() - NEAR * a.sin()).normalize()
}
/// How far along its track something is, and how far to the right of it.
pub fn from_track(d: Vec3) -> (f32, f32) {
    ((d.dot(WAY).atan2(d.dot(NEAR)) * RADIUS).rem_euclid(LAP), d.dot(RIGHT).clamp(-1.0, 1.0).asin() * RADIUS)
}
/// The side of it that is its right.
pub fn beside_it() -> Vec3 {
    RIGHT
}
fn beside(s: f32, side: f32) -> Vec3 {
    let a = side / RADIUS;
    (on_track(s) * a.cos() + RIGHT * a.sin()).normalize()
}
/// `a` metres of its track, taken as the short way round.
fn short(a: f32) -> f32 {
    (a + LAP * 0.5).rem_euclid(LAP) - LAP * 0.5
}

/// Its rail, for `techs::GrindLines`: it ends where it began.
pub fn ring() -> Vec<Vec3> {
    let n = (LAP / GRIND_STEP).round() as usize;
    (0..n).map(|i| on_track(LAP * i as f32 / n as f32)).chain([on_track(0.0)]).collect()
}

// ─── the timetable ──────────────────────────────────────────────────────────

/// When it is, for the train. On the host that is the stage's clock. A friend is told that clock four
/// times a second, and late; so he counts for himself, and runs ahead by the time it takes for what he
/// does to get to the host. Then the wagon he jumps onto is under him there as well.
#[derive(Resource)]
pub struct Timetable {
    now: f32,
    told: f32,
    /// How late the first one is (s).
    late: f32,
    /// `--dev --train M`: it stands still, its nose M metres past where he lands. (For pictures.)
    parked: Option<f32>,
}

impl Default for Timetable {
    fn default() -> Self {
        let mut args = std::env::args();
        let parked = if crate::dev_mode() { args.find(|a| a == "--train").and_then(|_| args.next()).and_then(|m| m.parse().ok()) } else { None };
        Self { now: 0.0, told: 0.0, late: FIRST, parked }
    }
}

impl Timetable {
    pub fn train(&self, planet: &CurrentPlanet) -> Option<Train> {
        (planet.kind == PlanetKind::Pebble).then(|| match self.parked {
            Some(m) => Train { nose: m.rem_euclid(LAP), speed: 0.0 },
            None => Train { nose: (SPEED * (self.now - self.late)).rem_euclid(LAP), speed: SPEED },
        })
    }
}

impl Timetable {
    /// A friend on its roof is shown where he was a moment ago (`late`, seconds), and the train where it is:
    /// so he is shown as much further along as it has gone since. (He stands where he stands on it.)
    pub fn along(&self, planet: &CurrentPlanet, dir: Vec3, height: f32, late: f32) -> Vec3 {
        let Some(t) = self.train(planet).filter(|_| height > 1.3) else { return dir };
        let (s, side) = from_track(dir);
        let ease = |from: f32, to: f32, x: f32| {
            let k = ((x - from) / (to - from)).clamp(0.0, 1.0);
            k * k * (3.0 - 2.0 * k)
        };
        let back = t.behind(s);
        let aboard = ease(1.3, 1.9, height) * ease(HALF + 1.4, HALF + 0.5, side.abs()) * ease(-4.0, -1.0, back) * ease(LONG + 5.0, LONG + 2.0, back);
        (Quat::from_axis_angle(-RIGHT, t.speed * late * aboard / RADIUS) * dir).normalize()
    }
}

fn keep_time(time: Res<Time>, run: Res<RunState>, role: Res<NetRole>, link: Option<Res<bevy_replicon_renet::RenetClient>>, mut t: ResMut<Timetable>) {
    t.late = FIRST + (run.run_seed % 5) as f32 * 0.5;
    if role.simulates() {
        t.now = run.elapsed;
        return;
    }
    t.now += time.delta_secs();
    if run.elapsed == t.told {
        return;
    }
    t.told = run.elapsed;
    let off = run.elapsed + link.map_or(0.0, |l| l.rtt() as f32).min(0.4) - t.now;
    t.now += if off.abs() > 0.5 { off } else { off * 0.2 };
}

// ─── what it does to whoever is there ───────────────────────────────────────

/// The train as it is this frame.
#[derive(Clone, Copy, Debug)]
pub struct Train {
    /// How far along its track the tip of its nose is.
    pub nose: f32,
    speed: f32,
}

/// How a man stands with it (on his `techs::MoveTech`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Aboard {
    /// The last thing under his boots was its roof. He goes where it goes, in the air too, and his
    /// speed is what he does up there.
    pub on: bool,
    /// How high what he stands on is, over the ground (m). Nothing, on the ground.
    pub deck: f32,
    again: f32,
    /// How often it has bowled him over, handed him up, and how often he forgot the bridge; and how far
    /// he has ridden. (The three are what the pictures and the noises go by: [`tell`].)
    pub bowled: u32,
    pub lifted: u32,
    pub wiped: u32,
    pub rode: f32,
}

impl Train {
    /// How far behind the tip of its nose something `s` metres along the track is.
    fn behind(&self, s: f32) -> f32 {
        let b = (self.nose - s).rem_euclid(LAP);
        // (just in front of it is just in front of it, and not a lap behind)
        if b > LAP - 12.0 { b - LAP } else { b }
    }

    /// Before he takes a step: whoever is in front of it goes up; whoever slides into the back of it,
    /// too, but onto the roof.
    pub fn meets(&self, p: &mut Player, tech: &mut MoveTech, down: bool, dt: f32) {
        tech.train.again = (tech.train.again - dt).max(0.0);
        if tech.train.on && p.grounded {
            tech.train.rode += self.speed * dt;
        }
        if tech.train.again > 0.0 || down || self.speed <= 0.0 {
            return;
        }
        let (s, side) = from_track(p.dir);
        let back = self.behind(s);
        let way = way_at(s);
        if (-0.6..1.4).contains(&back) && side.abs() < HALF + 0.2 && p.height < 1.4 && !tech.train.on {
            let out = if side.abs() < 0.12 { 1.0 } else { side.signum() };
            tech.cancel_moves();
            tech.train = Aboard { again: AGAIN, bowled: tech.train.bowled + 1, ..tech.train };
            p.vel_t = way * TOSS.1 + RIGHT * out * TOSS.2;
            p.vel_t -= p.dir * p.vel_t.dot(p.dir);
            fly(p, TOSS.0);
        } else if tech.grind.is_some() && (LONG - 0.8..LONG + 0.9).contains(&back) && p.vel_t.dot(way) > self.speed * 0.5 {
            tech.cancel_moves();
            tech.train = Aboard { again: 0.3, lifted: tech.train.lifted + 1, ..tech.train };
            p.vel_t = way * p.vel_t.dot(way).max(self.speed + 2.4);
            fly(p, LIFT);
        }
    }

    /// He goes where it goes.
    pub fn carry(&self, p: &mut Player, tech: &MoveTech, dt: f32) {
        if tech.train.on {
            let q = Quat::from_axis_angle(-RIGHT, self.speed * dt / RADIUS);
            p.dir = (q * p.dir).normalize();
            p.vel_t = q * p.vel_t;
            p.facing = q * p.facing;
        }
    }

    /// After his step: what of it is under him (metres over the ground), and what of it he has walked
    /// into, which gives way to nobody.
    pub fn deck(&self, p: &mut Player, tech: &mut MoveTech) -> f32 {
        self.bridge(p, tech);
        if tech.train.again > 0.0 && !tech.train.on && p.vel_r > 0.0 {
            return 0.0; // (on his way up, past all of it)
        }
        let (s, side) = from_track(p.dir);
        let back = self.behind(s);
        const G: f32 = PLAYER_RADIUS;
        if !(-G..LONG + G).contains(&back) || side.abs() > HALF + G {
            return 0.0;
        }
        // (one can be half a boot over the edge)
        let inside = back.clamp(0.0, LONG - 0.01);
        let car = CARS.iter().find(|c| inside < c.1).unwrap_or(&CARS[4]);
        const STEP: f32 = 0.45;
        if p.height >= car.2 - STEP {
            let over = side.abs() < HALF + 0.15 && (-0.15..LONG + 0.15).contains(&back);
            return if over { car.2 } else { 0.0 };
        }
        // up here already, and the next part is higher: a wall across his way
        if p.height > 1.2 {
            let to = if back - car.0 < car.1 - back { car.0 - 0.02 } else { car.1 + 0.02 };
            p.dir = beside(self.nose - to, side);
            let way = way_at(s);
            p.vel_t -= way * p.vel_t.dot(way);
            let under = CARS.iter().find(|c| to < c.1).map_or(0.0, |c| c.2);
            return if p.height >= under - STEP { under } else { 0.0 };
        }
        // on the ground: aside, or back
        if back > LONG - 0.25 {
            p.dir = beside(self.nose - LONG - G, side);
            let way = way_at(s);
            p.vel_t -= way * p.vel_t.dot(way).max(0.0);
        } else if back > 0.0 {
            let out = if side < 0.0 { -1.0 } else { 1.0 };
            p.dir = beside(s, (HALF + G) * out);
            p.vel_t -= RIGHT * out * p.vel_t.dot(RIGHT * out).min(0.0);
        }
        0.0
    }

    /// Low bridge.
    fn bridge(&self, p: &mut Player, tech: &mut MoveTech) {
        let (s, side) = from_track(p.dir);
        let past = short(s - GATE);
        const G: f32 = PLAYER_RADIUS;
        if past.abs() > GATE_DEEP + G || side.abs() > ARCH + 1.0 || !(LINTEL.0..LINTEL.1).contains(&p.height) {
            return;
        }
        let way = way_at(s);
        let from = if tech.train.on && self.speed > 0.0 { -1.0 } else { past.signum() };
        p.dir = beside(GATE + (GATE_DEEP + G + 0.05) * from, side);
        if tech.train.on {
            tech.cancel_moves();
            tech.train = Aboard { again: 0.35, wiped: tech.train.wiped + 1, ..tech.train };
            p.vel_t = way * WIPE.1 * from;
            fly(p, WIPE.0);
        } else {
            p.vel_t -= way * p.vel_t.dot(way);
        }
    }

    /// When his boots have come down on something: is it the train, or is it the marble again?
    pub fn stands(&self, p: &mut Player, tech: &mut MoveTech, deck: f32) {
        let on = deck > 0.0;
        if on != tech.train.on {
            let (s, _) = from_track(p.dir);
            p.vel_t += way_at(s) * self.speed * if on { -1.0 } else { 1.0 };
            tech.train.on = on;
        }
        tech.train.deck = deck;
    }
}

/// Off his feet, at `up` m/s, head over heels, and whatever he had left to jump with is his again.
fn fly(p: &mut Player, up: f32) {
    p.vel_r = p.vel_r.max(up);
    p.height = p.height.max(0.05);
    p.grounded = false;
    p.rising = false;
    p.jumps_used = 0;
    p.air_jumps = p.air_jumps.wrapping_add(1);
}

// ─── the rules of it ────────────────────────────────────────────────────────

pub fn rules(app: &mut App) {
    let live = || in_state(crate::AppState::InRun).and(crate::world_live).and(resource_exists::<CurrentPlanet>);
    app.init_resource::<Timetable>()
        .add_systems(Update, keep_time.before(crate::player::player_input).run_if(live()))
        .add_systems(Update, tell.after(crate::player::player_physics).run_if(live()))
        .add_systems(Update, witness.after(keep_time).run_if(live()).run_if(|d: Option<Res<crate::net::NetDebug>>| d.is_some_and(|d| d.log)))
        .add_systems(Update, skittles.after(crate::enemies::enemy_move).run_if(live()).run_if(crate::net::is_simulating));
}

/// `--netlog`: every quarter of its round, by the clock of this machine. (Two logs side by side say whether
/// two windows show the same train.)
fn witness(planet: Res<CurrentPlanet>, t: Res<Timetable>, role: Res<NetRole>, run: Res<RunState>, mut was: Local<Option<i32>>) {
    let quarter = t.train(&planet).map(|t| (t.nose / LAP * 4.0) as i32);
    if quarter != *was {
        if let (Some(q), Some(_)) = (quarter, *was) {
            info!("TRAIN[{:?}] passes {:.0} m at {:.2} by its own clock, {:.2} by the run's", *role, LAP * q as f32 / 4.0, t.now, run.elapsed);
        }
        *was = quarter;
    }
}

/// What has just happened between it and somebody, said once: the noise and the stars on every machine
/// that moves him, and on the host what it costs.
fn tell(
    mut commands: Commands,
    planet: Res<CurrentPlanet>,
    role: Res<NetRole>,
    q: Query<(Entity, &Player, &MoveTech, Has<LocalPlayer>)>,
    mut was: Local<HashMap<Entity, [u32; 3]>>,
    mut hurt: MessageWriter<PlayerHitMsg>,
) {
    if planet.kind != PlanetKind::Pebble {
        was.clear();
        return;
    }
    for (e, p, tech, mine) in &q {
        let now = [tech.train.bowled, tech.train.lifted, tech.train.wiped];
        let old = was.insert(e, now).unwrap_or(now);
        let up = p.dir;
        let at = planet.surface_point(up) + up * (p.height + 0.8);
        let mut cost = 0.0;
        if now[0] != old[0] {
            cost = BUMP;
            commands.write_message(SfxAt::of(e, Sfx::Bonk, at));
            commands.write_message(SfxAt { pitch: -5.0, ..SfxAt::of(e, Sfx::Clack, at) });
            crate::fx::draw(&mut commands, move |b: &mut Bits| b.of(e, |b| {
                b.cheer(at, up, 7, 6.0, bits::GOLD * 1.6);
                b.dust(at - up * 0.7, up, Vec3::ZERO, 10, 5.0, 0.5);
            }));
        }
        if now[1] != old[1] {
            commands.write_message(SfxAt { pitch: 4.0, ..SfxAt::of(e, Sfx::Boing, at) });
        }
        if now[2] != old[2] {
            cost = WIPE.2;
            commands.write_message(SfxAt { pitch: 3.0, db: 2.0, ..SfxAt::of(e, Sfx::Bonk, at) });
            let at = at + up * 0.5;
            crate::fx::draw(&mut commands, move |b: &mut Bits| b.of(e, |b| b.cheer(at, up, 6, 3.4, bits::GOLD * 1.6)));
        }
        if cost > 0.0 {
            if mine {
                commands.write_message(SfxMsg(Sfx::Oof));
            }
            if role.simulates() {
                hurt.write(PlayerHitMsg { victim: e, amount: cost, from: at, attacker: None, who: None });
            }
        }
    }
}

/// HOST: the horde goes over like skittles, and there is one thing less to worry about.
#[allow(clippy::type_complexity)]
fn skittles(
    mut commands: Commands,
    time: Res<Time>,
    (planet, timetable, run): (Res<CurrentPlanet>, Res<Timetable>, Res<RunState>),
    squad: Query<&PlayerState>,
    crowd: Query<(Entity, &Enemy, &Transform), (Without<Buried>, Without<crate::interact::Pot>, Without<crate::bosses::Watches>)>,
    mut hits: MessageWriter<HitMsg>,
    mut struck: Local<HashMap<Entity, f32>>,
    mut tock: Local<f32>,
) {
    let Some(t) = timetable.train(&planet).filter(|t| t.speed > 0.0) else {
        struck.clear();
        return;
    };
    let dt = time.delta_secs();
    *tock -= dt;
    struck.retain(|_, left| {
        *left -= dt;
        *left > 0.0
    });
    let edge = ((HALF + 0.9) / RADIUS).sin();
    let blow = BLOW * crate::run::scaling::Scaling::for_run(&run, crate::run::scaling::living_party(squad.iter())).hp;
    for (e, en, tf) in &crowd {
        let off = en.dir.dot(RIGHT);
        if off.abs() > edge || struck.contains_key(&e) {
            continue;
        }
        let (s, side) = from_track(en.dir);
        let back = t.behind(s);
        let high = tf.translation.length() - planet.surface(en.dir);
        if !(-0.7..LONG - 0.3).contains(&back) || side.abs() > HALF + 0.45 * en.scale || high > 2.4 {
            continue;
        }
        struck.insert(e, 1.8);
        // the nose sends them ahead of it, its sides send them aside
        let nose = back < 2.0;
        let out = RIGHT * if side < 0.0 { -1.0 } else { 1.0 };
        let way = (way_at(s) * if nose { 0.9 } else { 0.35 } + out * if nose { 0.55 } else { 1.0 } + en.dir * 0.9).normalize_or(en.dir);
        hits.write(HitMsg { source: None, target: e, amount: blow, crit: nose, knock: way * 26.0, by: HitBy::Other });
        if *tock <= 0.0 {
            *tock = 0.07;
            commands.write_message(SfxAt { pitch: 5.0 - 3.0 * (s * 7.7).sin(), ..SfxAt::new(Sfx::Clack, tf.translation) });
        }
    }
}

// ─── what it looks like ─────────────────────────────────────────────────────

const LEMON: u32 = 0xFFD02E;
const SKY: u32 = 0x55BDF4;
const MINT: u32 = 0x55CFA0;
const VIOLET: u32 = 0x8C6CEB;
const CREAM: u32 = 0xFFF3DC;
const PLUM: u32 = 0x5B2F78;
const WOOD: u32 = 0xE9B87A;

/// The rails' gauge (half of it), and how big a wheel is.
const GAUGE: f32 = 0.42;
const WHEEL: f32 = 0.40;
/// The top of a rail, over the ground.
const RAIL: f32 = crate::config::GRIND_RAIL_LIFT - 0.02;

/// A piece of its track: wooden sleepers, and two bars like the ones on every crest, because they are
/// for the same thing. Points `from..=to` of the ring.
pub fn track(p: &Paints, planet: &CurrentPlanet, from: usize, to: usize, m: &mut MeshData) {
    let step = LAP / (LAP / GRIND_STEP).round();
    let foot = |s: f32, side: f32, up: f32| {
        let d = beside(s, side);
        d * (planet.surface(on_track(s)) + up)
    };
    let (a, b) = (from as f32 * step, to as f32 * step);
    const N: f32 = 2.0;
    let sleepers = ((b - a) / step * N).round() as i32;
    for i in 0..sleepers {
        let s = a + (i as f32 + 0.5) * step / N;
        let (d, way) = (on_track(s), way_at(s));
        let tf = at(d * planet.surface(d)).with_rotation(sphere::frame_quat(d, -way));
        let hue = if i % 2 == 0 { WOOD } else { 0xF3C78E };
        m.add_extrude(&card(1.72, 0.32, 0.09), 0.15, 0.03, tf * put(0.0, 0.055, 0.0, turn_x(-90.0)), p.lit(hue));
        for x in [-GAUGE, GAUGE] {
            m.add_lathe(&[(0.085, 0.0), (0.075, 0.035), (0.0, 0.045)], 7, tf * put(x * 1.0, 0.13, 0.0, Quat::IDENTITY), p.lit(PLUM));
        }
    }
    let n = ((b - a) / 0.5).round().max(1.0) as usize;
    for x in [-GAUGE, GAUGE] {
        // (out, up): a flat top to stand on, sides that go in under it
        let ring: [(f32, f32, u32); 5] = [(-0.055, 0.08, 0x2A9C98), (-0.065, RAIL - 0.02, 0x6FEBDA), (0.0, RAIL + 0.012, 0xE9FFF8), (0.065, RAIL - 0.02, 0x6FEBDA), (0.055, 0.08, 0x2A9C98)];
        for w in ring.windows(2) {
            let c = if (w[0].1 + w[1].1) > 2.0 * RAIL - 0.02 { 0xE9FFF8 } else { 0x46C4BB };
            let (mut v, mut nn, mut t) = (Vec::new(), Vec::new(), Vec::new());
            for i in 0..=n {
                let s = a + (b - a) * i as f32 / n as f32;
                let up = on_track(s);
                let out = (Vec2::new(w[1].1 - w[0].1, w[0].0 - w[1].0) * -1.0).normalize_or(Vec2::Y);
                // (outwards, whichever of the four it is)
                let out = if out.y < -0.2 || (out.y.abs() <= 0.2 && out.x * (w[0].0 + w[1].0) < 0.0) { -out } else { out };
                for q in w {
                    v.push(foot(s, x + q.0, q.1));
                    nn.push((RIGHT * out.x + up * out.y).normalize());
                }
                if i > 0 {
                    let k = i as u32 * 2;
                    t.extend([k - 2, k - 1, k + 1, k - 2, k + 1, k]);
                }
            }
            m.push(&v, &nn, &t, Transform::IDENTITY, p.glow(c, Glow::Steady));
        }
    }
}

/// The bridge over it: two blocks, a bent one across, and the one that is always left over on top.
pub fn bridge(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let wide = ARCH + 1.05;
    for s in [-1.0f32, 1.0] {
        let x = s * (ARCH + 0.52);
        m.add_pillow(Vec3::new(0.52, SPRING * 0.5, GATE_DEEP), 12.0, 6, at(Vec3::new(x, SPRING * 0.5, 0.0)), p.lit(SKY));
        for z in [-1.0f32, 1.0] {
            m.add_extrude(&circle(18, 0.26, 0.26), 0.08, 0.02, put(x, SPRING * 0.5, z * GATE_DEEP, if z < 0.0 { turn_y(180.0) } else { Quat::IDENTITY }), p.lit(CREAM));
        }
    }
    // the arch: a plank with a half moon out of it
    let top = LINTEL.1 - 0.02;
    let mut outline = vec![Vec2::new(-wide, SPRING), Vec2::new(-ARCH, SPRING)];
    outline.extend((1..12).map(|i| {
        let a = PI - PI * i as f32 / 12.0;
        Vec2::new(a.cos() * ARCH, SPRING + a.sin() * ARCH)
    }));
    outline.extend([Vec2::new(ARCH, SPRING), Vec2::new(wide, SPRING), Vec2::new(wide, top), Vec2::new(-wide, top)]);
    m.add_extrude(&outline, GATE_DEEP * 2.0, 0.07, Transform::IDENTITY, p.lit(LEMON));
    let line: Vec<Vec3> = (0..=16)
        .map(|i| {
            let a = PI - PI * i as f32 / 16.0;
            Vec3::new(a.cos() * (ARCH + 0.20), SPRING + a.sin() * (ARCH + 0.20), 0.0)
        })
        .collect();
    for z in [-GATE_DEEP - 0.0, GATE_DEEP] {
        m.add_tube(&line, &vec![0.055; line.len()], 6, at(Vec3::Z * z), p.lit(CREAM));
    }
    // the roof
    m.add_extrude(&[Vec2::new(-wide * 0.86, 0.0), Vec2::new(wide * 0.86, 0.0), Vec2::new(0.0, 1.15)], GATE_DEEP * 1.7, 0.08, at(Vec3::Y * top), p.lit(VIOLET));
    for z in [-1.0f32, 1.0] {
        let star: Vec<Vec2> = (0..10).map(|i| Vec2::from_angle(FRAC_PI_2 + i as f32 * PI / 5.0) * if i % 2 == 0 { 0.30 } else { 0.14 }).collect();
        m.add_extrude(&star, 0.08, 0.02, put(0.0, top + 0.40, z * GATE_DEEP * 0.86, if z < 0.0 { turn_y(180.0) } else { Quat::IDENTITY }), p.lit(LEMON));
    }
    m
}

/// Where its two pillars stand (across, along, how wide, how high), for whoever walks into them.
pub const PILLARS: [(f32, f32, f32, f32); 2] = [(-ARCH - 0.55, 0.0, 0.62, SPRING + 0.6), (ARCH + 0.55, 0.0, 0.62, SPRING + 0.6)];

/// The engine, facing +Z, its middle over the middle of its wheels.
fn engine(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (mint, deep, plum, lemon, cream) = (p.lit(MINT), p.lit(0x3BB389), p.lit(PLUM), p.lit(LEMON), p.lit(CREAM));
    // what it all stands on
    m.add_pillow(Vec3::new(0.74, 0.17, 1.96), 12.0, 6, at(Vec3::new(0.0, 0.86, -0.02)), plum);
    // the boiler, its bands, and a face without one
    let along = |z: f32, y: f32| put(0.0, y, z, turn_x(90.0));
    m.add_lathe(&[(0.0, -0.45), (0.68, -0.45), (0.68, 1.62), (0.62, 1.74), (0.0, 1.76)], 24, along(0.0, 1.42), mint);
    for z in [-0.1, 0.65, 1.38] {
        m.add_lathe(&[(0.0, z - 0.055), (0.715, z - 0.055), (0.715, z + 0.055), (0.0, z + 0.055)], 24, along(0.0, 1.42), lemon);
    }
    m.add_lathe(&[(0.0, 1.70), (0.50, 1.70), (0.50, 1.79), (0.44, 1.83), (0.0, 1.84)], 22, along(0.0, 1.42), cream);
    // its lamp, which it carries like a nose
    m.add_lathe(&[(0.0, 1.78), (0.27, 1.78), (0.30, 1.98), (0.23, 2.02), (0.0, 2.02)], 18, along(0.0, 1.46), lemon);
    m.add_ball(Vec3::new(0.215, 0.215, 0.10), 16, 8, at(Vec3::new(0.0, 1.46, 2.01)), p.glow(0xFFF6D2, Glow::Steady));
    // the chimney, wider at the top, with a brim
    m.add_lathe(&[(0.0, 2.02), (0.17, 2.02), (0.17, 2.42), (0.33, 2.80), (0.37, 2.80), (0.37, 2.94), (0.25, 2.94), (0.21, 2.74), (0.0, 2.74)], 18, at(Vec3::Z * 1.16), lemon);
    m.add_ball(Vec3::new(0.25, 0.28, 0.25), 14, 8, at(Vec3::new(0.0, 2.10, 0.36)), lemon);
    // the cab, its windows and its roof
    m.add_pillow(Vec3::new(0.86, 0.95, 0.80), 12.0, 7, at(Vec3::new(0.0, 1.78, -1.12)), deep);
    for s in [-1.0f32, 1.0] {
        let tf = put(s * 0.845, 2.04, -1.12, turn_y(90.0 * s));
        m.add_extrude(&card(0.86, 0.72, 0.16), 0.09, 0.02, tf, cream);
        m.add_extrude(&card(0.64, 0.50, 0.10), 0.13, 0.02, tf, plum);
    }
    for x in [-0.42f32, 0.42] {
        m.add_extrude(&card(0.42, 0.46, 0.10), 0.08, 0.02, at(Vec3::new(x, 2.28, -0.315)), cream);
        m.add_extrude(&card(0.29, 0.33, 0.07), 0.12, 0.02, at(Vec3::new(x, 2.28, -0.315)), plum);
    }
    m.add_pillow(Vec3::new(1.05, 0.13, 1.02), 9.0, 7, at(Vec3::new(0.0, 2.80, -1.14)), lemon);
    // what pushes cows aside: five slats, and it looks like a grin
    for i in 0..7 {
        let x = (i as f32 - 3.0) / 3.0;
        let (top, foot) = (Vec3::new(x * 0.62, 0.86, 1.86), Vec3::new(x * 0.86, 0.17, 2.34 - 0.42 * x * x));
        m.add_tube(&[top, foot], &[0.075, 0.062], 6, Transform::IDENTITY, cream);
    }
    m.add_tube(&[Vec3::new(-0.90, 0.20, 1.92), Vec3::new(-0.45, 0.17, 2.26), Vec3::new(0.0, 0.16, 2.36), Vec3::new(0.45, 0.17, 2.26), Vec3::new(0.90, 0.20, 1.92)], &[0.07; 5], 6, Transform::IDENTITY, lemon);
    m
}

/// A wagon: a box with a lid, a shape on its sides, and a lid one can stand on.
fn wagon(p: &Paints, n: usize) -> MeshData {
    let mut m = MeshData::new();
    let long = (CARS[2 + n].1 - CARS[2 + n].0 - GAP) * 0.5;
    let hue = [LEMON, SKY, VIOLET][n % 3];
    let cream = p.lit(CREAM);
    m.add_pillow(Vec3::new(0.74, 0.15, long * 0.98), 12.0, 6, at(Vec3::Y * 0.84), p.lit(PLUM));
    m.add_pillow(Vec3::new(0.96, 0.60, long), 14.0, 8, at(Vec3::Y * 1.46), p.lit(hue));
    m.add_pillow(Vec3::new(HALF + 0.03, 0.10, long + 0.07), 12.0, 8, at(Vec3::Y * 2.10), cream);
    let shape: Vec<Vec2> = match n % 3 {
        0 => (0..10).map(|i| Vec2::from_angle(FRAC_PI_2 + i as f32 * PI / 5.0) * if i % 2 == 0 { 0.34 } else { 0.16 }).collect(),
        1 => circle(18, 0.27, 0.27),
        _ => (0..3).map(|i| Vec2::from_angle(FRAC_PI_2 + i as f32 * TAU / 3.0) * 0.36 - Vec2::Y * 0.05).collect(),
    };
    // its lid, in its own colour: from the top of a jump that is all there is to be seen of it
    m.add_pillow(Vec3::new(HALF - 0.16, 0.05, long - 0.13), 12.0, 8, at(Vec3::Y * 2.18), p.lit(hue));
    let large: Vec<Vec2> = shape.iter().map(|q| *q * 1.9).collect();
    for z in [-1.02f32, 0.62] {
        m.add_extrude(&large, 0.05, 0.015, at(Vec3::new(0.0, 2.21, z + 0.2)).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)), cream);
    }
    for s in [-1.0f32, 1.0] {
        let tf = put(s * 0.955, 1.46, 0.0, turn_y(90.0 * s));
        m.add_extrude(&card(long * 1.62, 0.84, 0.16), 0.06, 0.015, tf, cream);
        for z in [-0.92f32, 0.0, 0.92] {
            m.add_extrude(&shape, 0.10, 0.02, tf * at(Vec3::X * z), p.lit(hue));
        }
    }
    // a hook to hang the next one on
    for s in [-1.0f32, 1.0] {
        m.add_tube(&[Vec3::new(0.0, 0.84, s * long * 0.96), Vec3::new(0.0, 0.80, s * (long + GAP * 0.55))], &[0.09, 0.075], 8, Transform::IDENTITY, p.lit(PLUM));
    }
    if n == 2 {
        // and at the very end of it somebody has tied a ribbon
        for s in [-1.0f32, 1.0] {
            m.add_pillow(Vec3::new(0.30, 0.17, 0.08), 3.0, 5, put(s * 0.27, 1.60, -long - 0.02, crate::scenery::kit::turn_z(14.0 * s)), p.lit(0xFF9CCB));
        }
        m.add_ball(Vec3::splat(0.12), 10, 7, at(Vec3::new(0.0, 1.60, -long - 0.07)), p.lit(0xFFC4E0));
    }
    m
}

/// Two wheels and what is between them, lying across.
fn axle(p: &Paints, hue: u32) -> MeshData {
    let mut m = MeshData::new();
    m.add_cylinder(0.075, GAUGE * 2.0 + 0.5, 8, put(-GAUGE - 0.25, 0.0, 0.0, crate::scenery::kit::turn_z(-90.0)), p.lit(PLUM));
    for s in [-1.0f32, 1.0] {
        let tf = put(s * (GAUGE + 0.17), 0.0, 0.0, crate::scenery::kit::turn_z(-90.0 * s));
        m.add_lathe(&[(0.0, -0.09), (WHEEL, -0.09), (WHEEL, 0.09), (WHEEL * 0.80, 0.11), (0.0, 0.11)], 22, tf, p.lit(CREAM));
        m.add_lathe(&[(0.0, 0.10), (WHEEL * 0.72, 0.10), (WHEEL * 0.66, 0.15), (0.0, 0.15)], 18, tf, p.lit(hue));
        // something on it that shows that it turns
        for k in 0..3 {
            let a = k as f32 / 3.0 * TAU;
            m.add_lathe(&[(0.0, 0.14), (WHEEL * 0.17, 0.14), (WHEEL * 0.15, 0.18), (0.0, 0.18)], 9, tf * at(Vec3::new(a.cos(), 0.0, a.sin()) * WHEEL * 0.42), p.lit(CREAM));
        }
        m.add_ball(Vec3::splat(WHEEL * 0.17), 9, 6, tf * at(Vec3::Y * 0.17), p.lit(PLUM));
    }
    m
}

pub fn sheet(p: &Paints) -> Vec<(&'static str, MeshData)> {
    vec![("engine", engine(p)), ("wagon", wagon(p, 0)), ("last wagon", wagon(p, 2)), ("axle", axle(p, MINT)), ("bridge", bridge(p))]
}

/// One of its four bodies: how far behind the nose its middle is, and half the way between its wheels.
#[derive(Component)]
pub(super) struct Rolling {
    mid: f32,
    half: f32,
}
/// A pair of wheels, or the rod that turns them.
#[derive(Component)]
pub(super) struct Axle {
    at: Vec3,
}
#[derive(Component)]
pub(super) struct Rod {
    at: Vec3,
}

/// Put it on the rails (`toys::hang`).
pub fn stand(commands: &mut Commands, root: Entity, tins: &crate::scenery::Tins, meshes: &mut Assets<Mesh>) {
    let p = crate::scenery::paints(PlanetKind::Pebble);
    let mut add = |m: MeshData| meshes.add(crate::scenery::mesh(m));
    let axles = [MINT, LEMON, SKY, VIOLET].map(|h| add(axle(&p, h)));
    let mut rod = MeshData::new();
    rod.add_pillow(Vec3::new(0.05, 0.075, 0.86), 9.0, 5, Transform::IDENTITY, p.lit(LEMON));
    let rod = add(rod);
    let bodies = [(CARS[0].0 + 0.05, CARS[1].1, engine(&p)), (CARS[2].0 + GAP, CARS[2].1, wagon(&p, 0)), (CARS[3].0 + GAP, CARS[3].1, wagon(&p, 1)), (CARS[4].0 + GAP, CARS[4].1, wagon(&p, 2))];
    for (n, (from, to, body)) in bodies.into_iter().enumerate() {
        let half = if n == 0 { 1.15 } else { 1.12 };
        let tin = MeshMaterial3d(tins.made.clone());
        let car = commands.spawn((Rolling { mid: (from + to) * 0.5, half }, Mesh3d(add(body)), tin.clone(), Transform::IDENTITY, Visibility::Inherited, ChildOf(root))).id();
        let feet: &[f32] = if n == 0 { &[1.22, 0.10, -1.05] } else { &[1.12, -1.12] };
        for z in feet {
            let at = Vec3::new(0.0, RAIL + WHEEL, *z);
            commands.spawn((Axle { at }, Mesh3d(axles[n].clone()), tin.clone(), Transform::from_translation(at), ChildOf(car)));
        }
        if n == 0 {
            for x in [-1.0f32, 1.0] {
                let at = Vec3::new(x * (GAUGE + 0.40), RAIL + WHEEL, -0.48);
                commands.spawn((Rod { at }, Mesh3d(rod.clone()), tin.clone(), Transform::from_translation(at), ChildOf(car)));
            }
        }
    }
}

pub fn looks(app: &mut App) {
    let here = || resource_exists::<CurrentPlanet>;
    let live = || in_state(crate::AppState::InRun).and(crate::world_live).and(resource_exists::<CurrentPlanet>);
    app.add_systems(Update, drive.after(crate::player::player_physics).run_if(here())).add_systems(Update, noise.after(drive).run_if(live()));
}

/// How high its rails are there, from the middle of the world.
fn bed(planet: &CurrentPlanet, s: f32) -> f32 {
    planet.surface(on_track(s))
}

fn drive(
    planet: Res<CurrentPlanet>,
    timetable: Res<Timetable>,
    mut cars: Query<(&Rolling, &mut Transform), (Without<Axle>, Without<Rod>)>,
    mut axles: Query<(&Axle, &mut Transform), (Without<Rolling>, Without<Rod>)>,
    mut rods: Query<(&Rod, &mut Transform), (Without<Rolling>, Without<Axle>)>,
) {
    let Some(t) = timetable.train(&planet) else { return };
    if cars.is_empty() {
        return;
    }
    let turn = t.nose / WHEEL;
    for (c, mut tf) in &mut cars {
        let s = t.nose - c.mid;
        let (a, b) = (on_track(s + c.half) * bed(&planet, s + c.half), on_track(s - c.half) * bed(&planet, s - c.half));
        // (it rocks a little: it is a toy, and nobody has screwed down the rails)
        let rock = Quat::from_rotation_z(0.012 * (s * 1.7).sin()) * Quat::from_rotation_x(0.006 * (s * 2.3 + 1.0).sin());
        *tf = Transform::from_translation((a + b) * 0.5).with_rotation(sphere::frame_quat(on_track(s), b - a) * rock);
    }
    for (x, mut tf) in &mut axles {
        *tf = Transform::from_translation(x.at).with_rotation(Quat::from_rotation_x(turn));
    }
    for (r, mut tf) in &mut rods {
        let side = if r.at.x < 0.0 { PI * 0.5 } else { 0.0 };
        tf.translation = r.at + Vec3::new(0.0, (turn + side).cos(), (turn + side).sin()) * -WHEEL * 0.42;
    }
}

/// Its smoke, the clatter of it, the light that runs along the rails ahead of it, and the whistle: it
/// is blown for whoever is near the track and has not got a train in sight.
fn noise(
    mut commands: Commands,
    time: Res<Time>,
    (planet, timetable): (Res<CurrentPlanet>, Res<Timetable>),
    me: Query<&Player, With<LocalPlayer>>,
    lens: Query<&GlobalTransform, With<Camera3d>>,
    // how far it was from him, and until the next puff (s) and the next join in the rails (m)
    (mut last, mut puff, mut clack): (Local<f32>, Local<f32>, Local<f32>),
) {
    let (Some(t), Ok(me)) = (timetable.train(&planet), me.single()) else { return };
    let (s, side) = from_track(me.dir);
    let to_him = (s - t.nose).rem_euclid(LAP);
    // half a second before its smoke comes over the edge of the world
    const CALL: f32 = 27.0;
    let calls = *last > CALL && to_him <= CALL && *last - to_him < 5.0 && side.abs() < 11.0;
    *last = to_him;
    let head = on_track(t.nose - 0.95);
    let funnel = head * (bed(&planet, t.nose - 0.95) + 3.05);
    let way = way_at(t.nose);
    if calls {
        commands.write_message(SfxAt { db: 5.0, ..SfxAt::new(Sfx::Whistle, funnel) });
        crate::fx::draw(&mut commands, move |b: &mut Bits| {
            for i in 0..6 {
                b.smoke(funnel, head, head * (6.0 + i as f32 * 1.6) + way * 5.0, 0.7 + 0.09 * i as f32, 1.0 + 0.1 * i as f32, bits::CREAM, bits::CREAM * 0.86);
            }
        });
    }
    let dt = time.delta_secs();
    *puff -= dt;
    *clack -= dt * t.speed;
    if t.speed <= 0.0 {
        return;
    }
    // a puff to every turn of the wheels, for whoever can see it
    if *puff <= 0.0 && lens.iter().any(|l| l.translation().distance_squared(funnel) < 60.0 * 60.0 && l.translation().dot(head) > RADIUS * 0.6) {
        *puff = 0.22;
        crate::fx::draw(&mut commands, move |b: &mut Bits| b.smoke(funnel, head, head * 3.4 + way * 5.5, 0.46, 0.85, bits::CREAM, bits::CREAM * 0.80));
    }
    if *clack <= 0.0 {
        *clack = 3.1;
        // (the nearest of its wheels to him)
        let near = on_track(t.nose - t.behind(s).clamp(0.0, LONG));
        commands.write_message(SfxAt::new(Sfx::Clack, near * planet.surface(near)));
    }
}

// ─── self-check ─────────────────────────────────────────────────────────────

/// The track is a circle and lies on the ground; nobody gets away from the train along it, and
/// everybody slides faster than it goes; it fits through its bridge, and he on its roof does not.
pub fn self_check() -> Result<(), String> {
    let ok = |ok: bool, what: String| if ok { Ok(()) } else { Err(format!("the train: {what}")) };
    ok(NEAR.dot(WAY).abs() < 1e-4 && (WAY.cross(NEAR) - RIGHT).length() < 1e-3, "its three directions do not stand square".into())?;
    let planet = CurrentPlanet::from_kind(PlanetKind::Pebble);
    let mut was = planet.surface(on_track(-1.0));
    for i in 0..=126 {
        let s = i as f32;
        let (on, side) = from_track(on_track(s));
        ok(short(on - s).abs() < 0.02 && side.abs() < 0.01, format!("{s} m along it is {on:.2} m along it, {side:.2} m aside"))?;
        let mid = planet.surface(on_track(s));
        ok((mid - was).abs() < 0.10, format!("the ground goes {:.2} m up or down within a metre, {s} m along it", mid - was))?;
        was = mid;
        for x in [-1.4f32, 1.4] {
            let d = planet.surface(beside(s, x)) - mid;
            ok(d.abs() < 0.16, format!("{s} m along it the ground is {d:.2} m higher at one end of a sleeper"))?;
        }
    }
    ok(SPEED > crate::config::PLAYER_RUN_SPEED * 1.05 && SPEED < crate::config::PLAYER_RUN_SPEED * crate::config::GRIND_SPEED_MULT * 0.85, format!("at {SPEED} m/s it cannot be both run from and caught up with"))?;
    let at_half = |x: f32| SPRING + (ARCH * ARCH - x * x).max(0.0).sqrt();
    ok(at_half(HALF) > CARS[1].2 - 0.2 && at_half(0.4) > 2.95, "it does not fit through its bridge".into())?;
    ok(CARS[2].2 > LINTEL.0 && CARS[2].2 < LINTEL.1 - 1.0, "whoever stands on its roof goes under the bridge".into())?;
    // and what it does to a man, a thirtieth of a second at a time
    let t = |nose: f32| Train { nose, speed: SPEED };
    let mut man = Man::new(40.0, 0.2);
    let mut nose = 30.0;
    for _ in 0..60 {
        nose += SPEED / 30.0;
        man.step(&t(nose), &planet, 1.0 / 30.0);
    }
    ok(man.tech.train.bowled == 1 && !man.tech.train.on, format!("whoever stood in front of it was bowled over {} times, and is {}", man.tech.train.bowled, if man.tech.train.on { "on it" } else { "beside it" }))?;
    // dropped onto the second wagon, he rides; and the bridge has him
    let mut man = Man::new(40.0, 0.0);
    man.p.height = 3.4;
    let mut nose = 40.0 + 10.4;
    let (mut far, from) = (0.0f32, 40.0);
    let mut s = 0.0;
    for _ in 0..(12.0 * 30.0) as usize {
        nose += SPEED / 30.0;
        man.step(&t(nose), &planet, 1.0 / 30.0);
        s = from_track(man.p.dir).0;
        if man.tech.train.on {
            // (a hair behind where he began is not a whole lap on)
            far = far.max((s - from + 1.0).rem_euclid(LAP) - 1.0);
        }
    }
    let to = (GATE - from).rem_euclid(LAP);
    ok(far > to - 3.0 && far < to + 0.5, format!("he rode {far:.1} m on its roof, and the bridge is {to:.1} m on"))?;
    ok(man.tech.train.wiped >= 1 && !man.tech.train.on && man.p.height < 0.01, format!("the bridge had him {} times, and he is {:.1} m up, {s:.1} m along", man.tech.train.wiped, man.p.height))
}

/// A man for the self-check, with only as much of his physics as the train has to do with.
struct Man {
    p: Player,
    tech: MoveTech,
}

impl Man {
    fn new(s: f32, side: f32) -> Self {
        Man { p: Player::standing(beside(s, side), way_at(s)), tech: MoveTech::default() }
    }

    /// `player_physics`, without legs.
    fn step(&mut self, t: &Train, planet: &CurrentPlanet, dt: f32) {
        let (p, tech) = (&mut self.p, &mut self.tech);
        if p.height > 0.02 + tech.train.deck || p.vel_r > 0.0 {
            p.grounded = false;
        }
        t.meets(p, tech, false, dt);
        t.carry(p, tech, dt);
        let r = planet.surface(p.dir) + p.height;
        (p.dir, p.vel_t) = sphere::advance(p.dir, p.vel_t, r, dt);
        let deck = t.deck(p, tech);
        if p.grounded && p.height > deck + 0.05 {
            p.grounded = false;
        }
        if !p.grounded {
            p.vel_r -= planet.kind.def().gait.gravity * dt;
            p.height += p.vel_r * dt;
        }
        if p.height <= deck || p.grounded {
            (p.height, p.vel_r, p.grounded) = (deck, 0.0, true);
            p.vel_t *= 0.8;
            t.stands(p, tech, deck);
        }
    }
}
