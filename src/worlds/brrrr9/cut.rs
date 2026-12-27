//! The line his skates leave in the ice, and what happens when he closes it.
//!
//! His boots cut a bright line that stays for [`LASTS`] seconds. Come back over it, and whatever
//! stands inside the ring looks down. A breath later it goes: straight through, ordinary ones at
//! once, and a moment after that they come up over the horizon as a fountain, all the way into the
//! ring round the world. The hole is water until it has frozen over, for him as well.
//!
//! Every machine keeps the lines of everybody it draws (they are only a picture). Rings are the
//! host's: he finds them ([`skate`]), says them once ([`RinkFx::Ring`], a few dozen points), and from
//! there every machine has the same hole for the same seconds, and drops its own men into it
//! ([`dunk`], which a joiner runs for his own body as the host does for the one he keeps of him).

use super::lay;
use crate::config::*;
use crate::content::planets::PlanetKind;
use crate::enemies::{Boss, Buried, Enemy, Stunned};
use crate::messages::*;
use crate::planet::CurrentPlanet;
use crate::player::{Player, PlayerId};
use crate::remote::RemoteAstronaut;
use crate::run::{PlayerState, RunState};
use crate::sphere::{arc_dist, offset_dir, tangent_frame};
use bevy::prelude::*;
use bevy_replicon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

/// Metres between two points of the line, how many are kept, and for how long (s).
pub const STEP: f32 = 0.5;
const KEEP: usize = 288;
pub const LASTS: f32 = 12.0;
/// Slower than this his boots only stand on it (m/s).
const CUTS_AT: f32 = 2.6;
/// A ring is one from this many square metres, and up to so many metres of line round it.
const LEAST: f32 = 12.0;
const LONGEST: f32 = 90.0;
/// Coming this near to his own line closes it (m): nobody steers to a hand's breadth at a run and
/// a half, and a ring that is all but shut looks shut from where he is.
const NEAR: f32 = 1.15;
/// Points a ring crosses the wire with.
const POINTS: usize = 40;

/// Seconds from the last cut until it goes, that it is water for, and that it takes to skin over.
pub const HUSH: f32 = 0.95;
pub const OPEN: f32 = 8.0;
pub const SKINS: f32 = 1.2;
/// Seconds after it went until the first of them comes up, and how far round the world that is:
/// not on the very far side, where nobody has ever seen anything, but over the horizon he looks at.
pub const UNDER: f32 = 1.0;
pub const ROUND: f32 = 46.0;
/// What an elite loses that goes in and climbs out again.
const ELITE_LOSES: f32 = 0.34;
/// What it costs him to fall in, how long he is cold after it, and how he comes out (m/s up).
pub const COLD_DAMAGE: f32 = 10.0;
pub const COLD: f32 = 3.0;
const POPS: f32 = 9.0;

/// How long new ice stays new (s), and how wide the strip of it is to either side (m).
pub const NEW: f32 = 9.0;
pub const NEW_HALF: f32 = 2.3;

#[derive(Clone, Copy, Debug)]
pub struct Pt {
    pub at: Vec3,
    pub when: f32,
    /// He has been on the ice from the one before to this one.
    pub joined: bool,
}

/// One man's line.
#[derive(Default, Debug)]
pub struct Track {
    pub pts: VecDeque<Pt>,
    cutting: bool,
}

/// `d` on the plane that touches the world at `mid`, in metres.
fn flat(mid: Vec3, (t, b): (Vec3, Vec3), d: Vec3) -> Vec2 {
    let c = d.dot(mid).max(0.2);
    Vec2::new(d.dot(t), d.dot(b)) * super::RADIUS / c
}

fn area(p: &[Vec2]) -> f32 {
    p.iter().zip(p.iter().cycle().skip(1)).map(|(a, b)| a.perp_dot(*b)).sum::<f32>().abs() * 0.5
}

/// What a string pulled tight round them would touch.
fn hull(mut p: Vec<Vec2>) -> Vec<Vec2> {
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let mut out: Vec<Vec2> = Vec::new();
    for _ in 0..2 {
        let from = out.len();
        for &q in &p {
            while out.len() >= from + 2 && (out[out.len() - 1] - out[out.len() - 2]).perp_dot(q - out[out.len() - 1]) <= 0.0 {
                out.pop();
            }
            out.push(q);
        }
        out.pop();
        p.reverse();
    }
    out
}

/// How near `p` is to the stretch from `a` to `b`, and where on it.
fn near_to(p: Vec2, a: Vec2, b: Vec2) -> (f32, Vec2) {
    let ab = b - a;
    let q = a + ab * ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
    (p.distance(q), q)
}

fn crossing(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

impl Track {
    /// His boots are on it at this moment.
    pub fn cutting(&self) -> bool {
        self.cutting
    }

    /// He is at `d` just now, with his boots on the ice or not. The ring, if this closes one.
    pub fn lay(&mut self, d: Vec3, now: f32, cuts: bool) -> Option<Vec<Vec3>> {
        while self.pts.front().is_some_and(|p| now - p.when > LASTS || now < p.when) {
            self.pts.pop_front();
        }
        if !cuts {
            self.cutting = false;
            return None;
        }
        let last = self.pts.back().map(|p| p.at);
        let fresh = !std::mem::replace(&mut self.cutting, true);
        let step = last.map_or(f32::MAX, |l| arc_dist(l, d, super::RADIUS));
        if step < STEP {
            // (he has set down where he took off: it goes on from there)
            return None;
        }
        // (nobody skates three metres in a frame: he has been carried)
        let joined = !fresh && step < 3.0;
        self.pts.push_back(Pt { at: d, when: now, joined });
        if self.pts.len() > KEEP {
            self.pts.pop_front();
        }
        let ring = self.closed();
        if ring.is_some() {
            self.pts.clear();
            self.cutting = false;
        }
        ring
    }

    /// Whether the newest piece of the line meets an older one, with enough of a ring between them.
    fn closed(&self) -> Option<Vec<Vec3>> {
        let n = self.pts.len();
        if n < 8 || !self.pts[n - 1].joined {
            return None;
        }
        let here = self.pts[n - 1].at;
        let frame = tangent_frame(here);
        let (to, from) = (Vec2::ZERO, flat(here, frame, self.pts[n - 2].at));
        let mut long = STEP;
        let mut after = from;
        // backwards along it, as long as it hangs together
        for k in (1..n - 1).rev() {
            let p = self.pts[k];
            long += arc_dist(p.at, self.pts[k - 1].at, super::RADIUS);
            if !p.joined || long > LONGEST {
                return None;
            }
            let q = flat(here, frame, self.pts[k - 1].at);
            if k < n - 4 && p.at.dot(here) > 0.8 {
                let (off, _) = near_to(to, q, after);
                if crossing(from, to, q, after) || (off < NEAR && long > 9.0) {
                    let ring: Vec<Vec3> = self.pts.iter().skip(k).map(|p| p.at).collect();
                    let mid = ring.iter().sum::<Vec3>().normalize();
                    let f = tangent_frame(mid);
                    let on: Vec<Vec2> = ring.iter().map(|d| flat(mid, f, *d)).collect();
                    // (a line that only runs beside itself is not one yet: go on looking)
                    // (nor is going twice round something nobody fits in)
                    if area(&on) >= LEAST && area(&hull(on)) >= LEAST {
                        return Some(thin(&ring));
                    }
                }
            }
            after = q;
        }
        None
    }
}

/// The same ring in as many points as the wire takes.
fn thin(ring: &[Vec3]) -> Vec<Vec3> {
    if ring.len() <= POINTS {
        return ring.to_vec();
    }
    (0..POINTS).map(|i| ring[i * ring.len() / POINTS]).collect()
}

/// Somewhere the ice has gone, or is about to.
#[derive(Clone, Debug)]
pub struct Hole {
    pub ring: Vec<Vec3>,
    pub mid: Vec3,
    pub flat: Vec<Vec2>,
    /// Metres from the middle to the furthest of it.
    pub reach: f32,
    pub age: f32,
    /// Whose it is (his PlayerId; nobody's: it cracked by itself).
    pub who: Option<u8>,
    /// Where everything comes up again.
    pub exit: Vec3,
    /// How many have gone through it (the fountain is as high as that).
    pub through: u32,
    fell: bool,
    /// Who stands in it, and where, as long as they look at their boots.
    held: HashMap<Entity, Vec3>,
}

impl Hole {
    pub fn new(ring: Vec<Vec3>, who: Option<u8>, exit: Vec3) -> Self {
        let mid = ring.iter().sum::<Vec3>().normalize_or(Vec3::Y);
        let f = tangent_frame(mid);
        let flat_: Vec<Vec2> = ring.iter().map(|d| flat(mid, f, *d)).collect();
        let reach = flat_.iter().map(|p| p.length()).fold(0.0, f32::max);
        Self { ring, mid, flat: flat_, reach, age: 0.0, who, exit, through: 0, fell: false, held: HashMap::new() }
    }

    pub fn area(&self) -> f32 {
        area(&self.flat)
    }

    fn on(&self, d: Vec3) -> Vec2 {
        flat(self.mid, tangent_frame(self.mid), d)
    }

    pub fn holds(&self, d: Vec3) -> bool {
        if d.dot(self.mid) < 0.8 {
            return false;
        }
        let p = self.on(d);
        if p.length() > self.reach {
            return false;
        }
        let mut inside = false;
        for (a, b) in self.flat.iter().zip(self.flat.iter().cycle().skip(1)) {
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                inside = !inside;
            }
        }
        inside
    }

    /// The nearest place on its edge, and how far that is (m).
    pub fn edge(&self, d: Vec3) -> (Vec3, f32) {
        let p = self.on(d);
        let best = self.flat.iter().zip(self.flat.iter().cycle().skip(1)).map(|(a, b)| near_to(p, *a, *b)).min_by(|a, b| a.0.total_cmp(&b.0));
        let (off, q) = best.unwrap_or((0.0, p));
        let (t, b) = tangent_frame(self.mid);
        ((self.mid + (t * q.x + b * q.y) / super::RADIUS).normalize(), off)
    }

    /// It has gone, and is not ice again yet.
    pub fn water(&self) -> bool {
        (HUSH..HUSH + OPEN).contains(&self.age)
    }

    pub fn over(&self) -> bool {
        self.age > HUSH + OPEN + SKINS
    }

    /// How far a way out of here has to throw somebody to land on the ice again (m/s, along the
    /// ground), if it throws him `up` that fast.
    fn throws(&self, d: Vec3, up: f32) -> Vec3 {
        let (edge, off) = self.edge(d);
        let way = (edge - d * edge.dot(d)).normalize_or((d - self.mid * d.dot(self.mid)).normalize_or(tangent_frame(d).0));
        way * ((off + 2.2) * PLAYER_GRAVITY / (2.0 * up)).clamp(3.0, 22.0)
    }
}

/// What is told once about the ice, on every machine.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum RinkFx {
    /// Somebody (his PlayerId; 255: nobody) has closed a ring, or it cracked by itself.
    Ring { who: u8, ring: Vec<[f32; 3]>, exit: [f32; 3] },
    /// So many went through the ring whose middle this is.
    Through { mid: [f32; 3], many: u8 },
    /// Another penguin has hold of astronaut `who` (that makes so many), and: he shook them off.
    Hugged { who: u8, many: u8 },
    Shaken { who: u8, many: u8 },
}

pub const NOBODY: u8 = 255;

#[derive(Message, Clone, Debug)]
pub struct RinkFxMsg {
    pub fx: RinkFx,
    pub from_wire: bool,
}

/// The same, on its way to a joiner.
#[derive(Message, Serialize, Deserialize, Clone, Debug)]
pub struct RinkMsg(pub RinkFx);

pub fn ring_of(who: Option<u8>, ring: &[Vec3], exit: Vec3) -> RinkFxMsg {
    RinkFxMsg { fx: RinkFx::Ring { who: who.unwrap_or(NOBODY), ring: ring.iter().map(|d| d.to_array()).collect(), exit: exit.to_array() }, from_wire: false }
}

/// A round hole of `r` metres, for what cracks by itself.
pub fn round_ring(mid: Vec3, r: f32, seed: u32) -> Vec<Vec3> {
    let (t, b) = tangent_frame(mid);
    let mut d = crate::scenery::kit::Dice::new(seed);
    (0..18)
        .map(|i| {
            let a = i as f32 / 18.0 * std::f32::consts::TAU;
            offset_dir(mid, t * a.cos() + b * a.sin(), r * d.range(0.86, 1.10), super::RADIUS)
        })
        .collect()
}

/// All that is known of the ice just now.
#[derive(Resource, Default)]
pub struct Rink {
    pub tracks: HashMap<Entity, Track>,
    pub holes: Vec<Hole>,
    /// The clock the lines are kept by.
    pub now: f32,
    /// What was cut and what went, for whoever counts (`headless`, the scoreboard's friends).
    pub rings: u32,
    /// Where the Resurfacer has just been, and when: it is as smooth there as nothing else is.
    pub new_ice: VecDeque<(Vec3, f32)>,
    /// It has done all of it, one last time.
    pub perfect: bool,
    pub sunk: u32,
    pub dunked: u32,
}

impl Rink {
    /// Whether `d` is over open water.
    pub fn water(&self, d: Vec3) -> bool {
        self.holes.iter().any(|h| h.water() && h.holds(d))
    }

    /// Whoever is bonked at `pos` has gone through the ice there: where he comes up, and in how many
    /// seconds (`orbit::launch` asks, on every machine, of everybody).
    pub fn way_out(&self, pos: Vec3) -> Option<(Vec3, f32)> {
        let d = pos.normalize_or_zero();
        let h = self.holes.iter().find(|h| (HUSH - 0.35..HUSH + OPEN).contains(&h.age) && h.holds(d))?;
        // (they come one after another: that is what makes it a fountain)
        let k = (d.x * 91.7 + d.z * 57.3 + d.y * 23.1).fract().abs();
        Some((h.exit, UNDER + 1.5 * k))
    }

    /// It has just driven over `d`, with a blade `r` metres wide to either side.
    pub fn polish(&mut self, d: Vec3, r: f32) {
        self.smooth(d, r);
        if self.new_ice.back().is_none_or(|(at, _)| arc_dist(*at, d, super::RADIUS) > 0.8) {
            self.new_ice.push_back((d, self.now));
        }
        while self.new_ice.front().is_some_and(|(_, when)| self.now - when > NEW || self.now < *when) {
            self.new_ice.pop_front();
        }
    }

    /// Nothing holds there at all.
    pub fn glassy(&self, d: Vec3) -> bool {
        let near = (NEW_HALF / super::RADIUS).cos();
        self.new_ice.iter().any(|(at, when)| self.now - when < NEW && at.dot(d) > near) && lay::snow(d) < 0.0
    }

    /// Not a mark anywhere.
    pub fn clean(&mut self) {
        self.tracks.clear();
        self.new_ice.clear();
        self.perfect = true;
    }

    /// Everything somebody has scratched into the ice within `r` metres of `d` is smooth again.
    pub fn smooth(&mut self, d: Vec3, r: f32) {
        let near = (r / super::RADIUS).cos();
        for t in self.tracks.values_mut() {
            let mut gap = false;
            t.pts.retain_mut(|p| {
                let gone = p.at.dot(d) > near;
                if !gone && gap {
                    p.joined = false;
                }
                gap = gone;
                !gone
            });
        }
        self.holes.retain(|h| !(h.age > HUSH + OPEN && h.mid.dot(d) > near));
    }
}

fn here(planet: Option<Res<CurrentPlanet>>) -> bool {
    planet.is_some_and(|p| p.kind == PlanetKind::Brrrr9)
}

/// A new world has nothing cut into it.
fn fresh_ice(planet: Option<Res<CurrentPlanet>>, mut rink: ResMut<Rink>) {
    if planet.is_none() || planet.is_some_and(|p| p.is_changed()) {
        rink.tracks.clear();
        rink.holes.clear();
        rink.new_ice.clear();
        rink.perfect = false;
    }
}

/// EVERY machine, for the bodies it moves: whether what he stands on is so new that nothing holds.
fn on_new_ice(rink: Res<Rink>, mut men: Query<(&Player, &mut PlayerState)>) {
    for (p, mut ps) in &mut men {
        let now = !rink.new_ice.is_empty() && p.grounded && rink.glassy(p.dir);
        if ps.glassy != now {
            ps.glassy = now;
        }
    }
}

/// EVERY machine: whoever is on the ice draws on it; and the host sees who has closed a ring.
pub fn skate(
    time: Res<Time>,
    role: Res<crate::net::NetRole>,
    mut rink: ResMut<Rink>,
    men: Query<(Entity, Option<(&Player, &PlayerState, &PlayerId)>, Option<&RemoteAstronaut>), Or<(With<Player>, With<RemoteAstronaut>)>>,
    mut said: MessageWriter<RinkFxMsg>,
) {
    let rink = &mut *rink;
    rink.now += time.delta_secs();
    for h in &mut rink.holes {
        h.age += time.delta_secs();
    }
    rink.holes.retain(|h| !h.over());
    rink.tracks.retain(|e, _| men.contains(*e));
    let hosts = role.simulates();
    for (e, own, remote) in &men {
        let (d, speed, boots, way, pid) = match (own, remote) {
            (Some((p, ps, id)), _) => (p.dir, p.vel_t.length(), p.grounded && !ps.dead && p.slide_timer <= 0.0, p.vel_t, Some(id.0)),
            (_, Some(r)) => (r.dir, r.speed, r.grounded && !r.sliding, Vec3::ZERO, None),
            _ => continue,
        };
        let cuts = boots && speed > CUTS_AT && lay::snow(d) < 0.0 && !rink.holes.iter().any(|h| h.water() && h.holds(d));
        let now = rink.now;
        let ring = rink.tracks.entry(e).or_default().lay(d, now, cuts);
        if let (Some(ring), true, Some(pid)) = (ring, hosts, pid) {
            let mid = ring.iter().sum::<Vec3>().normalize_or(d);
            // (ahead of him, and to the side he has just drawn it on: that is where he is looking)
            let flat = |v: Vec3| (v - mid * v.dot(mid)).normalize_or_zero();
            let ahead = (flat(way) + flat(mid - d) * 0.8).normalize_or(tangent_frame(mid).0);
            said.write(ring_of(Some(pid), &ring, offset_dir(mid, ahead, ROUND, super::RADIUS)));
        }
    }
}

/// EVERY machine: a ring has been closed.
pub fn open(mut said: MessageReader<RinkFxMsg>, mut rink: ResMut<Rink>) {
    for m in said.read() {
        match &m.fx {
            RinkFx::Ring { who, ring, exit } => {
                let ring: Vec<Vec3> = ring.iter().map(|d| Vec3::from(*d).normalize_or(Vec3::Y)).collect();
                if ring.len() < 3 {
                    continue;
                }
                let hole = Hole::new(ring, (*who != NOBODY).then_some(*who), Vec3::from(*exit).normalize_or(Vec3::Y));
                if m.from_wire {
                    // (his line on this machine has not quite come round yet: it is done with all the same)
                    let mid = hole.mid;
                    let reach = hole.reach + 1.5;
                    rink.smooth(mid, reach);
                }
                rink.rings += 1;
                rink.holes.push(hole);
            }
            RinkFx::Through { mid, many } => {
                let mid = Vec3::from(*mid);
                if let Some(h) = rink.holes.iter_mut().find(|h| h.mid.dot(mid) > 0.9995) {
                    h.through += *many as u32;
                }
            }
            _ => {}
        }
    }
}

/// HOST: they look down; and then they are gone.
#[allow(clippy::type_complexity)]
pub fn go_through(
    mut commands: Commands,
    mut rink: ResMut<Rink>,
    men: Query<(Entity, &PlayerId)>,
    mut horde: Query<(Entity, &mut Enemy, Option<&mut Stunned>), (Without<Buried>, Without<Boss>, Without<crate::interact::Pot>)>,
    mut hits: MessageWriter<HitMsg>,
    mut said: MessageWriter<RinkFxMsg>,
) {
    let rink = &mut *rink;
    for h in &mut rink.holes {
        if h.age >= HUSH + OPEN {
            continue;
        }
        let goes = h.age >= HUSH && !std::mem::replace(&mut h.fell, h.age >= HUSH);
        let who = h.who.and_then(|w| men.iter().find(|(_, id)| id.0 == w)).map(|(e, _)| e);
        let mut many = 0u32;
        for (e, mut en, stunned) in &mut horde {
            // (whoever flies looks down as well, and then on)
            if en.hp <= 0.0 || en.hover > 1.2 || !h.holds(en.dir) {
                continue;
            }
            if h.age < HUSH {
                // nobody so much as shuffles
                if en.knock.length() < 2.5 {
                    en.dir = *h.held.entry(e).or_insert(en.dir);
                }
                match stunned {
                    Some(mut s) => s.secs = s.secs.max(0.15),
                    None => {
                        commands.entity(e).try_insert(Stunned { secs: 0.15 });
                    }
                }
                continue;
            }
            // whoever walks stops at the edge of it; whoever slides does not
            let slides = en.knock.length() > 2.5;
            if !goes && !slides {
                let (edge, off) = h.edge(en.dir);
                let out = (edge - en.dir * edge.dot(en.dir)).normalize_or_zero();
                en.dir = offset_dir(en.dir, out, off + 0.15, super::RADIUS);
                continue;
            }
            let by = who.map_or(HitBy::Other, HitBy::Deed);
            if en.elite {
                let out = h.throws(en.dir, POPS);
                hits.write(HitMsg { source: None, target: e, amount: en.max_hp * ELITE_LOSES, crit: false, knock: out * 1.2, by });
                let (edge, off) = h.edge(en.dir);
                let away = (edge - en.dir * edge.dot(en.dir)).normalize_or_zero();
                en.dir = offset_dir(en.dir, away, off + 0.6, super::RADIUS);
            } else {
                hits.write(HitMsg { source: None, target: e, amount: en.hp + 1.0, crit: false, knock: Vec3::ZERO, by });
                many += 1;
            }
        }
        if many > 0 {
            rink.sunk += many;
            said.write(RinkFxMsg { fx: RinkFx::Through { mid: h.mid.to_array(), many: many.min(255) as u8 }, from_wire: false });
        }
    }
}

/// EVERY machine, for each body it moves: water is water. Cold, and out again with a pop.
pub fn dunk(
    role: Res<crate::net::NetRole>,
    mut rink: ResMut<Rink>,
    planet: Res<CurrentPlanet>,
    mut men: Query<(Entity, &mut Player, &mut PlayerState)>,
    mut hits: MessageWriter<PlayerHitMsg>,
) {
    let mut fell = 0;
    for (e, mut p, mut ps) in &mut men {
        if ps.dead || !p.grounded || p.height > 0.05 {
            continue;
        }
        let Some(h) = rink.holes.iter().find(|h| h.water() && h.holds(p.dir)) else { continue };
        p.vel_t = h.throws(p.dir, POPS);
        p.vel_r = POPS;
        (p.grounded, p.height, p.rising, p.climb, p.slide_timer) = (false, 0.05, false, 0.0, 0.0);
        ps.cold = COLD;
        fell += 1;
        if role.simulates() {
            hits.write(PlayerHitMsg { victim: e, amount: COLD_DAMAGE, from: planet.surface_point(p.dir), attacker: None, who: None });
        }
    }
    rink.dunked += fell;
}

/// HOST: once, to everybody else.
fn tell(mut said: MessageReader<RinkFxMsg>, mut out: MessageWriter<ToClients<RinkMsg>>) {
    for m in said.read().filter(|m| !m.from_wire) {
        out.write(ToClients { targets: SendTargets::CLIENTS_ONLY, message: RinkMsg(m.fx.clone()) });
    }
}

/// JOINER: said again on his own machine.
fn hear(mut msgs: MessageReader<RinkMsg>, mut said: MessageWriter<RinkFxMsg>) {
    for m in msgs.read() {
        said.write(RinkFxMsg { fx: m.0.clone(), from_wire: true });
    }
}

/// The world is there and going on (`neighbours::live` says the same).
fn live(
    phase: Res<crate::run::RunPhase>,
    role: Res<crate::net::NetRole>,
    curtain: Option<Res<crate::curtain::Curtain>>,
    state: Res<State<crate::AppState>>,
    planet: Option<Res<CurrentPlanet>>,
    run: Res<RunState>,
) -> bool {
    *state.get() == crate::AppState::InRun && planet.is_some_and(|p| p.kind == PlanetKind::Brrrr9) && crate::world_live(phase, role, curtain, run)
}

/// The rules of the ice, for the game and the one without a window alike.
pub struct RinkRules;

impl Plugin for RinkRules {
    fn build(&self, app: &mut App) {
        use super::{helper, slide};
        app.init_resource::<helper::RinkTelemetry>()
            .init_resource::<helper::Trails>()
            .init_resource::<slide::Stops>()
            .add_systems(OnExit(crate::AppState::InRun), helper::let_go)
            .add_systems(
                Update,
                (
                    (helper::follow, slide::watch).after(crate::player::player_physics),
                    (helper::waddle, slide::slide).chain().after(helper::follow).after(slide::watch).after(crate::enemies::enemy_move).before(crate::bestiary::bestiary_pose).run_if(crate::net::is_simulating).run_if(crate::bosses::loud),
                    (helper::weigh, on_new_ice).before(crate::player::player_input),
                    helper::pose.after(crate::bestiary::bestiary_pose).after(helper::follow).before(crate::horde::act),
                )
                    .run_if(live),
            );
        app.init_resource::<Rink>().add_message::<RinkFxMsg>().add_systems(Update, fresh_ice.before(skate)).add_systems(
            Update,
            (
                (skate, open).chain().after(crate::player::player_physics),
                go_through.after(open).after(crate::enemies::enemy_move).before(crate::combat::apply_hits).run_if(crate::net::is_simulating),
                dunk.after(open).before(crate::combat::apply_player_hits),
                super::ears::listen.after(dunk).after(go_through),
            )
                .run_if(live),
        )
        // (whatever the state: what is held has to be let go of)
        .add_systems(PostUpdate, super::ears::hum);
    }
}

/// The lane, on the machines of a squad.
pub struct RinkWire;

impl Plugin for RinkWire {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (tell.after(go_through).run_if(crate::net::is_simulating).run_if(crate::net::is_networked), hear.before(open).run_if(crate::net::is_client))
                .run_if(in_state(crate::AppState::InRun))
                .run_if(here),
        );
    }
}

pub fn self_check() -> Result<(), String> {
    use std::f32::consts::TAU;
    let mid = lay::rinks()[0].mid;
    let (t, b) = tangent_frame(mid);
    let walk = |line: &dyn Fn(f32) -> Vec2, long: f32, speed: f32| -> (Option<(f32, Vec<Vec3>)>, Track) {
        let mut track = Track::default();
        let mut s = 0.0;
        while s < long {
            let q = line(s);
            let d = (mid + (t * q.x + b * q.y) / super::RADIUS).normalize();
            if let Some(ring) = track.lay(d, s / speed, true) {
                return (Some((s, ring)), track);
            }
            s += speed / 60.0;
        }
        (None, track)
    };
    let round = |r: f32| move |s: f32| Vec2::from_angle(s / r) * r;
    // a ring closes as he comes round, whatever his frame rate, and it is as big as he drew it
    for speed in [8.0f32, 13.0, 25.0] {
        let (ring, _) = walk(&round(4.0), 40.0, speed);
        let Some((s, ring)) = ring else { return Err(format!("a ring of four metres does not close at {speed} m/s")) };
        let h = Hole::new(ring, None, Vec3::Y);
        if (s - TAU * 4.0).abs() > 2.4 || (h.area() - 50.3).abs() > 6.0 || h.ring.len() > POINTS {
            return Err(format!("a ring of four metres closes after {s:.1} m and has {:.0} m² in {} points", h.area(), h.ring.len()));
        }
        let out = |q: Vec2| (mid + (t * q.x + b * q.y) / super::RADIUS).normalize();
        if !h.holds(mid) || !h.holds(out(Vec2::new(3.2, 0.0))) || h.holds(out(Vec2::new(4.9, 0.0))) || h.holds(-mid) {
            return Err("a ring does not know who is inside".into());
        }
        let (edge, off) = h.edge(out(Vec2::new(2.0, 0.0)));
        if (off - 2.0).abs() > 0.4 || arc_dist(edge, out(Vec2::new(4.0, 0.0)), super::RADIUS) > 0.6 {
            return Err(format!("the edge of a ring is {off:.1} m away, which is wrong"));
        }
    }
    // an eight is one the moment he crosses himself; a straight line, a small loop and a big one are not
    let eight = |s: f32| Vec2::new((s / 7.0).sin() * 7.0, (s / 3.5).sin() * 4.0);
    if walk(&eight, 60.0, 12.0).0.is_none() {
        return Err("an eight has no ring in it".into());
    }
    if walk(&|s| Vec2::new(s - 20.0, (s * 0.8).sin() * 1.5), 60.0, 12.0).0.is_some() {
        return Err("he has cut a ring going straight on".into());
    }
    if walk(&round(1.6), 30.0, 8.0).0.is_some() {
        return Err("a ring nobody fits in counts as one".into());
    }
    // (and a line that is older than it lasts is not there any more)
    if walk(&round(11.0), 160.0, 5.0).0.is_some() {
        return Err("a line is still there after it is gone".into());
    }
    // a hop leaves a gap that nothing can close
    let mut track = Track::default();
    for i in 0..200 {
        let a = i as f32 / 100.0 * TAU;
        let d = (mid + (t * a.cos() + b * a.sin()) * 5.0 / super::RADIUS).normalize();
        if track.lay(d, i as f32 * 0.02, !(40..55).contains(&(i % 100))).is_some() {
            return Err("a ring with a gap in it is closed".into());
        }
    }
    Ok(())
}
