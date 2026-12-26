//! TIDEWALKERS: garden gnomes, four metres tall and smiling. They move in the dark, while nobody
//! looks, and never make a sound.
//!
//! It is the one thing here that is meant to frighten, so it plays fair, and everything below is
//! about that:
//! * "Nobody looks" is just that: no corner of it is in anybody's last picture, however wide that is
//!   (`lens`). A rock hides it as a hill does, so it comes from rock to rock, and stops with half a
//!   hat sticking out. A lamp in its eyes holds it a while longer, so that you can turn round and run.
//! * The first you see of one is its hat, over the edge of the world, or somebody who waits beside the
//!   chest you were going to (`night`). One that HE has never had in his picture keeps `GNOME_SHY`
//!   metres off him; that a friend of his has met it is nothing to him.
//! * While it is far off it is faster than anybody runs, or whoever keeps running would leave it
//!   behind and never know: every time he looks, it is nearer. Near him it walks.
//! * Everything within a few metres of Milo is in his picture (the camera hangs behind him), so it
//!   cannot walk up to him: it comes as far as the edge of the picture and waits there. If nobody
//!   turns round, the ground he is about to stand on says so for `GNOME_WINDUP`: step out of it, or
//!   look behind you. Do neither, and from one picture to the next it is THERE, beyond his shoulder,
//!   bent over him, and it is you it looks at. It holds him for a moment in which nothing happens.
//!   Then it shoves, and that hurts. It never takes the last of anybody. And whoever did step out of
//!   it sees who would have had him.
//! * Where the sun is it does not go, and one the sun finds is a stone for good: something to stand
//!   behind (`Stones`, on every machine).

use super::lens::{Between, Cover};
use super::*;
use crate::daynight::Sun;
use crate::enemies::{EnemyProjectile, Telegraph};
use crate::events::devils::Aloft;
use crate::net::MAX_PLAYERS;

/// `EnemyVis::state` is what its paint needs to know (`horde.wgsl`, `gnome` and `stoned`): how it
/// stands in the low three bits, how much of it is stone in the next four; and whether its hand is
/// out for somebody, on top. `heading` is the way it faces.
pub const POSE: u8 = 7;
pub const STONE: u8 = 15 << 3;
pub const REACHES: u8 = 0x80;
/// ...and how it can stand: hands folded, its head on one side, a small wave, hands at its sides and
/// leaning, hands to its mouth, and there you are.
const FOLDED: u8 = 0;
const TILTED: u8 = 1;
const WAVES: u8 = 2;
const LEANS: u8 = 3;
const GIGGLES: u8 = 4;
pub const FOUND_YOU: u8 = 5;

/// How long it has to have been in somebody's picture before it may come near him (seconds), and
/// how much of its outline.
const MET: f32 = 0.8;
const PLAINLY: usize = 5;

#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub left: f32,
    /// Whom it means (his number), and the spot it will be at.
    pub who: u8,
    pub spot: Vec3,
}

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Gnome {
    pub pose: u8,
    pub face: Vec3,
    /// How long each astronaut (by his number) has had it in his picture so far.
    pub met: [f32; MAX_PLAYERS],
    /// How long the last lamp still holds it.
    pub dazzled: f32,
    /// How far it has gone since it was last in anybody's picture, and how long that is ago.
    pub gone: f32,
    pub alone: f32,
    /// How long it has been standing just out of somebody's picture, within reach.
    pub near: f32,
    pub touch: Option<Touch>,
    /// It has got hold of somebody (a bit for each): for so long yet.
    pub grip: Option<(f32, u8)>,
    pub rest: f32,
    /// It has laid a hand on somebody. There is no taking it for a garden ornament after that.
    pub known: bool,
    /// How far the day has got with it, and past 1 how long he has been standing there.
    pub stone: f32,
}

impl Gnome {
    fn knows(&self, m: &Mark) -> bool {
        self.met.get(m.pid as usize).is_some_and(|s| *s >= MET)
    }
}

// ─── who sees it ────────────────────────────────────────────────────────────

/// The outline of one from the feet up, in its own scale: how high, and how far to one side as it is
/// looked at (`horde::neighbours`, `tidewalker`). The first is the tip of its hat, which hangs back.
const OUTLINE: [(f32, f32); 12] = [
    (2.31, 0.0),
    (1.75, 0.22),
    (1.75, -0.22),
    (1.27, 0.40),
    (1.27, -0.40),
    (1.02, 0.0),
    (0.78, 0.46),
    (0.78, -0.46),
    (0.42, 0.70),
    (0.42, -0.70),
    (0.04, 0.36),
    (0.04, -0.36),
];
/// Of those, what a lamp has to find: the hat, the face, the belly.
const FRONT: [usize; 4] = [1, 2, 5, 8];
/// ...and five balls that hold all of him, however he stands: how high, and how big. The first is his
/// hat, wherever that has gone to. They are for the edge of a picture, which can cut off a corner of
/// him with nothing of his outline in it.
const BULK: [(f32, f32); 5] = [(2.15, 0.54), (1.62, 0.44), (1.12, 0.90), (0.60, 0.80), (0.12, 0.55)];

/// One of them on its feet somewhere, as seen from `eye`.
#[derive(Clone, Copy)]
pub struct Figure {
    at: [Vec3; OUTLINE.len()],
    bulk: [(Vec3, f32); BULK.len()],
    mid: Vec3,
    scale: f32,
}

impl Figure {
    pub fn new(planet: &CurrentPlanet, up: Vec3, face: Vec3, scale: f32, eye: Vec3) -> Self {
        let foot = planet.surface_point(up);
        let side = up.cross(flat(eye - foot, up)).normalize_or(up.any_orthonormal_vector());
        let mut at = OUTLINE.map(|(high, out)| foot + up * (high * scale) + side * (out * scale));
        let mut bulk = BULK.map(|(high, size)| (foot + up * (high * scale), size * scale));
        let hangs = (face.cross(up) * 0.13 - face * 0.27) * scale;
        at[0] += hangs;
        bulk[0].0 += hangs * 0.7;
        Self { at, bulk, mid: foot + up * (1.1 * scale), scale }
    }

    /// Is any of it in this picture, as far as anybody can tell?
    fn shows(&self, v: &View, between: &Between) -> bool {
        if !self.bulk.iter().any(|(p, size)| v.frames(*p, *size)) {
            return false;
        }
        let cover = self.cover(v.eye, between);
        let edges = self.at.iter().map(|p| (*p, 0.3 * self.scale));
        self.bulk.iter().copied().chain(edges).any(|(p, size)| v.frames(p, size) && !cover.hides(v.eye, p))
    }

    /// Is so much of it plainly in it that whoever looks has met it?
    fn plain(&self, v: &View, between: &Between) -> bool {
        if self.at.iter().filter(|p| v.frames(**p, 0.0)).count() < PLAINLY {
            return false;
        }
        let cover = self.cover(v.eye, between);
        self.at.iter().filter(|p| v.frames(**p, 0.0) && !cover.may_hide(v.eye, **p)).count() >= PLAINLY
    }

    /// Does the lamp of `m` shine on it?
    fn lit(&self, m: &Mark, between: &Between) -> bool {
        let Some((way, reach)) = m.lamp else { return false };
        let lamp = m.pos + m.dir * 0.4;
        let shone = |p: Vec3| (p - lamp).length() < reach && flat(p - lamp, m.dir).angle_between(way) < 0.58;
        if !FRONT.iter().any(|i| shone(self.at[*i])) {
            return false;
        }
        let cover = self.cover(lamp, between);
        FRONT.iter().any(|i| shone(self.at[*i]) && !cover.hides(lamp, self.at[*i]))
    }

    fn cover<'a>(&self, eye: Vec3, between: &Between<'a>) -> Cover<'a> {
        between.cover(eye, self.mid, 1.3 * self.scale)
    }
}

/// Is one that stands at `up` in this picture? (For a joiner's machine: `look::pose`.)
pub fn in_picture(v: &View, up: Vec3, face: Vec3, scale: f32, between: &Between) -> bool {
    Figure::new(between.planet, up, face, scale, v.eye).shows(v, between)
}

/// How much of one is really in a picture, 0..1: by the corners of the body that is drawn, and
/// not by what the rule looks at. Nothing goes by it but the tests.
pub fn caught(v: &View, planet: &CurrentPlanet, up: Vec3, face: Vec3, scale: f32, cover: Option<&Cover>) -> f32 {
    static CORNERS: std::sync::OnceLock<Vec<Vec3>> = std::sync::OnceLock::new();
    let corners = CORNERS.get_or_init(|| {
        let all = crate::horde::corners(EnemyKind::Tidewalker);
        let n = (all.len() / 160).max(1);
        all.into_iter().step_by(n).collect()
    });
    let tf = stand(planet, up, face, scale);
    let seen = corners.iter().map(|c| tf.transform_point(*c)).filter(|p| v.frames(*p, 0.0) && !cover.is_some_and(|c| c.may_hide(v.eye, *p)));
    seen.count() as f32 / corners.len().max(1) as f32
}

// ─── where it stands ────────────────────────────────────────────────────────

/// How far behind him his lens hangs, along the ground.
fn hangs(m: &Mark) -> f32 {
    let off = m.view.eye - m.pos;
    (off - m.dir * off.dot(m.dir)).length()
}

/// From how far off it can put a hand on him: from right behind his lens, wherever that is just now.
fn reach(m: &Mark) -> f32 {
    (hangs(m) + GNOME_LENS + 1.0).clamp(GNOME_REACH, 17.0)
}

/// Whether going from `up` to `to` does not take it in front of (or into) the lens of `m`.
fn clear_of_the_lens(m: &Mark, up: Vec3, to: Vec3, radius: f32) -> bool {
    let eye = m.view.eye.normalize_or(m.dir);
    let gap = |d: Vec3| sphere::arc_dist(d, eye, radius);
    let there = gap(to);
    there > GNOME_LENS || there > gap(up)
}

/// The way on for one at `up` that wants to be at `m`: straight at him if it may (`free`), or else
/// round him, and rather towards his back than past his nose.
fn way_on(m: &Mark, up: Vec3, to: Vec3, radius: f32, free: impl Fn(Vec3) -> bool) -> Option<Vec3> {
    let from = flat(up - m.dir, m.dir);
    // (turned to the left on its way to him, it goes round him the way of the clock)
    let round = if from.cross(-m.gaze).dot(m.dir) > 0.0 { -1.0 } else { 1.0 };
    [0.0, 0.7, 1.25, 1.75, -0.8, -1.4]
        .into_iter()
        .map(|a| Quat::from_axis_angle(up, a * round) * to)
        .find(|way| free(sphere::offset_dir(up, *way, 0.8, radius)))
}

/// Where the ground is going to say so: under his boots if he stands, and if he runs, where he will be
/// when it is there. It has to be a place that he has in his picture.
fn spot(m: &Mark, planet: &CurrentPlanet, free: impl Fn(Vec3) -> bool) -> Option<Vec3> {
    let r = planet.radius;
    [1.0, 0.7, 0.4, 0.0]
        .into_iter()
        .map(|k| sphere::advance(m.dir, (m.vel * k * GNOME_WINDUP).clamp_length_max(GNOME_LEAD), r, 1.0).0)
        .find(|d| free(*d) && m.view.frames(planet.surface_point(*d) + *d * 0.2, -0.8))
}

/// Where it is all of a sudden, for whoever looks through `v`: a little further away than `over` and
/// to one side of it (`stands`, the first that will do), so that he has its face in the picture, over
/// the shoulder of whoever is there. Never between the two of them, or there would be no picture.
fn beyond(v: &View, over: Vec3, stands: &[(f32, f32)], side: f32, scale: f32, between: &Between, sun: &Sun) -> Option<Vec3> {
    let (planet, ahead) = (between.planet, v.along(over));
    let right = ahead.cross(over);
    let mut all = stands.iter().flat_map(|(far, aside)| [side, -side].map(|s| (*far, *aside * s)));
    all.find_map(|(far, aside)| {
        let way = ahead * far + right * aside;
        let at = sphere::offset_dir(over, way.normalize_or(ahead), way.length(), planet.radius);
        if !sun.is_night(at) || between.props.resolve(at, 0.0, scale * 0.4, planet.radius).is_some() {
            return None;
        }
        let face = planet.surface_point(at) + at * (1.07 * scale);
        let there = Figure::new(planet, at, -ahead, scale, v.eye);
        let good = face.distance(v.eye) > 5.0 && v.frames(face, -0.4 * scale) && !there.cover(v.eye, between).may_hide(v.eye, face);
        good.then_some(at)
    })
}

/// How it stands with him, and how the others who happen to be about stand with the two of them.
const OVER_HIM: [(f32, f32); 5] = [(1.5, 1.35), (1.1, 1.75), (2.2, 1.1), (0.4, 2.1), (2.7, 0.7)];
const THE_FAMILY: [[(f32, f32); 3]; 2] = [[(2.8, 2.7), (3.6, 2.2), (2.0, 3.3)], [(4.2, 3.1), (5.0, 2.4), (3.4, 4.2)]];

/// What its touch takes out of somebody with so much left in him: never the last of it, however
/// much worse a cursed helmet makes it.
fn blow(damage: f32, hp: f32, frail: f32) -> f32 {
    damage.min((hp - 1.0).max(0.0) / frail)
}

/// HOST: one step nearer, if nobody is looking.
#[allow(clippy::too_many_arguments)]
pub fn creep(
    mut commands: Commands,
    time: Res<Time>,
    (planet, props): (Res<CurrentPlanet>, Res<PropColliders>),
    run: Res<RunState>,
    mut astro: Astronauts,
    (mut stones, mut shift): (ResMut<Stones>, ResMut<night::NightShift>),
    mut q: Query<(Entity, &mut Enemy, &mut Gnome, &mut EnemyVis, Has<Stunned>)>,
    mut hits: MessageWriter<PlayerHitMsg>,
    mut fx: MessageWriter<NeighbourFxMsg>,
    mut told: ResMut<NeighbourTelemetry>,
    mut log: Local<bevy::platform::collections::HashMap<Entity, (u8, u8)>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 || q.is_empty() {
        return;
    }
    let sun = Sun::of(&run);
    let (marks, views) = (astro.marks(), astro.views());
    let between = Between { planet: &planet, props: &props };
    let r = planet.radius;
    let rng = &mut rand::thread_rng();
    // (who, where, and whether he is on his way as well)
    let others: Vec<(Entity, Vec3, bool)> = q.iter().filter(|(_, _, g, ..)| g.stone <= 0.0).map(|(id, e, g, ..)| (id, e.dir, g.alone > 0.0 && g.dazzled <= 0.0)).collect();
    // it has somebody, and the others would like to be in that picture, too
    let mut family: Option<(Entity, Mark, f32)> = None;
    for (id, mut e, mut g, mut vis, stunned) in &mut q {
        enemies::tick_enemy(&mut e, dt);
        // no teeth: its touch is below. And nobody pushes four metres of plaster about.
        e.contact_cd = e.contact_cd.max(0.3);
        e.knock *= 0.15;
        let up = e.dir;
        g.face = flat(g.face, up);
        if g.stone > 0.0 || !sun.is_night(up) {
            // MORNING
            let before = g.stone;
            g.stone += dt / GNOME_STONE_SECS;
            (g.touch, g.grip) = (None, None);
            let much = (g.stone.min(1.0) * 15.0) as u8;
            *vis = EnemyVis { state: g.pose | (much << 3), alt: 0.0, heading: g.face };
            if before < 1.0 && g.stone >= 1.0 {
                stones.list.push(Stone { dir: up, face: g.face, pose: g.pose, scale: e.scale });
                told.stones += 1;
            }
            // (he stands there twice for a moment, in the same place: a joiner's stone is on its way)
            if g.stone >= 1.3 {
                commands.entity(id).try_despawn();
            }
            continue;
        }
        let (face, scale) = (g.face, e.scale);
        let figure = |eye: Vec3| Figure::new(&planet, up, face, scale, eye);
        let seen = views.iter().any(|v| figure(v.eye).shows(v, &between));
        let lamps = marks.iter().filter(|m| figure(m.view.eye).lit(m, &between)).fold(0u8, |all, m| all | 1 << m.pid);
        if seen {
            for m in &marks {
                let known = g.met.get(m.pid as usize).is_none_or(|s| *s >= MET);
                if !known && figure(m.view.eye).plain(&m.view, &between) {
                    let s = &mut g.met[m.pid as usize];
                    *s += dt;
                    told.met += (*s >= MET) as u32;
                }
            }
        }
        if crate::dev_flag("--netlog") {
            // whose eyes and whose lamps, a bit for each astronaut
            let eyes = marks.iter().filter(|m| figure(m.view.eye).shows(&m.view, &between)).fold(0u8, |all, m| all | 1 << m.pid);
            if log.insert(id, (eyes, lamps)) != Some((eyes, lamps)) {
                info!("NEIGHBOUR gnome {id}: eyes {eyes:04b}, lamps {lamps:04b}");
            }
        }
        g.dazzled = if lamps != 0 { GNOME_DAZZLED } else { (g.dazzled - dt).max(0.0) };
        g.rest = (g.rest - dt).max(0.0);
        if seen || lamps != 0 {
            (g.gone, g.near, g.alone) = (0.0, 0.0, 0.0);
        } else {
            g.alone += dt;
            if g.dazzled > 0.0 {
                told.held += dt;
            }
        }
        let still = seen || g.dazzled > 0.0 || stunned;
        let from = e.dir;
        if let Some((left, who)) = g.grip {
            // the moment in which nothing happens; and then it does
            g.grip = (left > dt).then_some((left - dt, who));
            if g.grip.is_none() {
                (g.rest, g.known) = (GNOME_REST, true);
                // (whoever has blinked out of its arms by then is out of them)
                for m in marks.iter().filter(|m| who >> m.pid & 1 == 1 && sphere::arc_dist(m.dir, e.dir, r) < 5.0) {
                    let away = flat(m.dir - e.dir, m.dir);
                    let away = if away == Vec3::ZERO { g.face } else { away };
                    let amount = blow(e.damage, m.hp, m.frail);
                    astro.spared(m.entity);
                    if amount > 0.0 {
                        hits.write(PlayerHitMsg { victim: m.entity, amount, from: planet.surface_point(e.dir) + e.dir * e.scale, attacker: Some(id) });
                    }
                    astro.throw(m.entity, away * GNOME_SHOVE.0, GNOME_SHOVE.1);
                    fx.write(say(NeighbourFx::Thrown { who: m.pid, vel: away * GNOME_SHOVE.0, pop: GNOME_SHOVE.1 }));
                    told.touched += 1;
                }
            }
        } else if let Some(t) = g.touch {
            if still {
                // caught, with its hand out
                g.touch = None;
                told.withdrawn += 1;
                shift.nerve(GNOME_NERVE.2);
            } else if t.left > dt {
                g.touch = Some(Touch { left: t.left - dt, ..t });
            } else {
                (g.touch, g.near) = (None, 0.0);
                let within = |m: &&Mark| m.height < 1.8 && !m.rides && g.knows(m) && sphere::arc_dist(m.dir, t.spot, r) < GNOME_TOUCH + PLAYER_RADIUS;
                let caught: Vec<&Mark> = marks.iter().filter(within).collect();
                let whom = caught.iter().copied().max_by(|a, b| a.dir.dot(t.spot).total_cmp(&b.dir.dot(t.spot))).or(marks.iter().find(|m| m.pid == t.who));
                // (to the right of him, as he has it in his picture, or to the left)
                let side = |m: &Mark, d: Vec3| if flat(d - m.dir, m.dir).dot(m.view.along(m.dir).cross(m.dir)) < 0.0 { -1.0 } else { 1.0 };
                let place = whom.and_then(|m| {
                    let over = if caught.is_empty() { t.spot } else { m.dir };
                    beyond(&m.view, over, &OVER_HIM, side(m, up), scale, &between, &sun).map(|at| (m, at))
                });
                if let Some((m, at)) = place {
                    // THERE it is
                    e.dir = at;
                    (g.rest, g.pose, g.alone) = (GNOME_REST, FOUND_YOU, 0.0);
                    g.face = flat(m.view.eye - planet.surface_point(at), at);
                    if caught.is_empty() {
                        told.dodged += 1;
                        shift.nerve(GNOME_NERVE.1 * 0.5);
                    } else {
                        for m in &caught {
                            commands.entity(m.entity).try_insert(Held(GNOME_HOLDS));
                            astro.spare(m.entity, GNOME_HOLDS + 0.1);
                            fx.write(say(NeighbourFx::Grabbed { who: m.pid, secs: GNOME_HOLDS }));
                        }
                        g.grip = Some((GNOME_HOLDS, caught.iter().fold(0, |all, m| all | 1 << m.pid)));
                        family = Some((id, *m, side(m, at)));
                        shift.nerve(GNOME_NERVE.1);
                    }
                } else {
                    // (nowhere to stand from where he could see who it was: then it was nobody)
                    told.withdrawn += 1;
                    shift.nerve(GNOME_NERVE.2);
                }
            }
        } else if !still && g.rest <= 0.0 {
            let arc_to = |m: &Mark| sphere::arc_dist(up, m.dir, r);
            let friend = marks.iter().filter(|m| g.knows(m) && arc_to(m) < 28.0).min_by(|a, b| arc_to(a).total_cmp(&arc_to(b))).copied();
            let Some(m) = friend.or_else(|| nearest(up, &marks)) else { continue };
            let (arc, to) = (arc_to(&m), flat(m.dir - up, up));
            let known = g.knows(&m);
            if to != Vec3::ZERO {
                g.face = to;
            }
            // One behind the other. (One that he is looking at keeps nobody waiting: that is just the
            // one he should not have looked at for so long.)
            let before_it = others.iter().filter(|(o, dir, comes)| *o != id && *comes && sphere::arc_dist(*dir, m.dir, r) < arc).count();
            let stands = if known { reach(&m) - 0.5 + GNOME_ROW * before_it.min(3) as f32 } else { GNOME_SHY };
            g.near = if known && arc <= reach(&m) { g.near + dt } else { 0.0 };
            let ready = g.near > GNOME_PATIENCE && shift.dares() && m.height < 1.0 && !m.rides;
            if let Some(spot) = ready.then(|| spot(&m, &planet, |d| sun.is_night(d))).flatten() {
                g.touch = Some(Touch { left: GNOME_WINDUP, who: m.pid, spot });
                shift.nerve(GNOME_NERVE.2);
                commands.spawn((
                    enemies::telegraph_bundle(&planet, Telegraph { timer: GNOME_WINDUP, max: GNOME_WINDUP, radius: GNOME_TOUCH, damage: 0.0, dir: spot, ring: false }),
                    TelegraphOwner(id),
                ));
                told.reached += 1;
            } else if arc > stands {
                // near him it takes care not to be seen; from far off it does not mind
                let careful = known && arc < 20.0;
                let face = g.face;
                let free = |d: Vec3| {
                    // (the light it stays well out of: a gnome is a thing that stands along the edge of it)
                    sun.is_night(sphere::offset_dir(up, flat(d - up, up), 2.5, r))
                        && marks.iter().all(|k| clear_of_the_lens(k, up, d, r))
                        && !(careful && views.iter().any(|v| Figure::new(&planet, d, face, scale, v.eye).shows(v, &between)))
                };
                if let Some(way) = way_on(&m, up, to, r, free) {
                    // not through one another: they like to stand round somebody
                    let mut way = way;
                    for (o, dir, _) in &others {
                        let gap = sphere::arc_dist(up, *dir, r);
                        if *o != id && gap < 4.5 {
                            way += flat(up - *dir, up) * (4.5 - gap) * 0.5;
                        }
                    }
                    // (he runs, and it walks after him: at that distance it only has to walk)
                    let runs_off = m.vel.dot(flat(m.dir - up, m.dir)).max(0.0);
                    let pace = if arc > GNOME_HURRIES.max(stands + 1.5) { GNOME_RUNS } else { (e.speed + runs_off).min(GNOME_RUNS) };
                    let pace = pace * (1.0 - e.slow);
                    stroll(&mut e, way.normalize_or_zero(), pace, &props, &planet, dt);
                }
                let step = sphere::arc_dist(from, e.dir, r);
                told.crept += step;
                if step > 0.0 && views.iter().any(|v| caught(v, &planet, from, face, scale, Some(&between.cover(v.eye, planet.surface_point(from), 4.0))) > 0.02) {
                    told.caught_moving += step;
                }
                let first = g.gone < 1.0;
                g.gone += step;
                if first && g.gone >= 1.0 {
                    // the next time you look it stands differently, and the nearer the worse
                    let new: &[u8] = match arc {
                        x if x > 20.0 => &[FOLDED, TILTED],
                        x if x > 9.0 => &[TILTED, WAVES, LEANS],
                        _ => &[LEANS, GIGGLES],
                    };
                    let i = rng.gen_range(0..new.len());
                    g.pose = if new[i] == g.pose { new[(i + 1) % new.len()] } else { new[i] };
                }
            }
        }
        *vis = EnemyVis { state: g.pose | if g.touch.is_some() { REACHES } else { 0 }, alt: 0.0, heading: g.face };
    }
    // whoever else he knows, and nobody is looking at just then, would not miss this
    let Some((first, m, side)) = family else { return };
    let mut n = 0;
    for (id, mut e, mut g, mut vis, stunned) in &mut q {
        let asked = id != first && n < THE_FAMILY.len() && !stunned && g.stone <= 0.0 && g.alone > 0.3 && g.dazzled <= 0.0 && g.knows(&m);
        if !asked || sphere::arc_dist(e.dir, m.dir, r) > 32.0 {
            continue;
        }
        let side = if n % 2 == 0 { -side } else { side };
        if let Some(at) = beyond(&m.view, m.dir, &THE_FAMILY[n], side, e.scale, &between, &sun) {
            e.dir = at;
            (g.pose, g.rest, g.alone, g.near, g.touch) = ([WAVES, TILTED][n % 2], GNOME_REST, 0.0, 0.0, None);
            g.face = flat(m.view.eye - planet.surface_point(at), at);
            *vis = EnemyVis { state: g.pose, alt: 0.0, heading: g.face };
            told.photos += 1;
            n += 1;
        }
    }
}

/// EVERY machine: what a weapon makes of one (`Ornament`). It has to be near, and he has to have it in
/// his picture, or it must have laid a hand on somebody. (A joiner's weapons are told by the grin.)
pub fn ornament(mut commands: Commands, planet: Res<CurrentPlanet>, props: Res<PropColliders>, astro: Astronauts, q: Query<(Entity, &Enemy, &EnemyVis, Option<&Gnome>, Has<Ornament>)>) {
    let mut marks: Option<Vec<Mark>> = None;
    for (id, e, vis, g, was) in &q {
        if e.kind != EnemyKind::Tidewalker {
            continue;
        }
        let known = vis.state & POSE == FOUND_YOU || g.is_some_and(|g| g.known);
        let between = Between { planet: &planet, props: &props };
        let target = marks.get_or_insert_with(|| astro.marks()).iter().any(|m| {
            (known || sphere::arc_dist(m.dir, e.dir, planet.radius) < GNOME_SMASH) && in_picture(&m.view, e.dir, flat(vis.heading, e.dir), e.scale, &between)
        });
        if target && was {
            commands.entity(id).try_remove::<Ornament>();
        } else if !target && !was {
            commands.entity(id).try_insert(Ornament);
        }
    }
}

/// EVERY machine: a hand that is not out any more takes its warning with it. (A joiner's warning
/// gets there a moment before the news of the hand.)
pub fn withdraw(mut commands: Commands, rings: Query<(Entity, &Telegraph, &TelegraphOwner)>, gnomes: Query<(&Enemy, &EnemyVis)>) {
    for (id, t, owner) in &rings {
        let Ok((e, vis)) = gnomes.get(owner.0) else { continue };
        if e.kind == EnemyKind::Tidewalker && vis.state & REACHES == 0 && t.max - t.timer > 0.25 {
            commands.entity(id).try_despawn();
        }
    }
}

// ─── what the sun leaves of them ────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stone {
    pub dir: Vec3,
    pub face: Vec3,
    pub pose: u8,
    pub scale: f32,
}

/// Every gnome the sun has found on this world. The host's; a joiner is told with the run's snapshot
/// (`net::RunSnapMsg::stones`), so that he who comes late runs into them like everybody else.
#[derive(Resource, Default, Debug)]
pub struct Stones {
    /// Which world they stand on (run seed, stage).
    pub of: Option<(u64, usize)>,
    pub list: Vec<Stone>,
}

/// Size, pose and which way round, in one number a float carries exactly enough of: 64 steps of
/// size, 8 poses, and an angle.
const SIZES: f32 = 20.0;

impl Stones {
    pub fn to_wire(&self) -> Vec<[f32; 4]> {
        self.list
            .iter()
            .map(|s| {
                let (t, b) = sphere::tangent_frame(s.dir);
                let yaw = s.face.dot(b).atan2(s.face.dot(t)).rem_euclid(TAU).min(TAU - 1e-3);
                [s.dir.x, s.dir.y, s.dir.z, (s.scale * SIZES).round() * 64.0 + s.pose as f32 * 8.0 + yaw]
            })
            .collect()
    }

    pub fn adopt(&mut self, wire: &[[f32; 4]], of: (u64, usize)) {
        self.of = Some(of);
        self.list = wire
            .iter()
            .map(|w| {
                let dir = Vec3::new(w[0], w[1], w[2]).normalize_or(Vec3::Y);
                let (t, b) = sphere::tangent_frame(dir);
                let (size, rest) = ((w[3] / 64.0).floor(), w[3].rem_euclid(64.0));
                let (pose, yaw) = ((rest / 8.0).floor(), rest.rem_euclid(8.0));
                Stone { dir, face: t * yaw.cos() + b * yaw.sin(), pose: pose as u8 & POSE, scale: size / SIZES }
            })
            .collect();
    }
}

#[derive(Component)]
pub struct StoneGnome;

/// EVERY machine: there he stands, in the way like any other rock.
pub fn set_in_stone(
    mut commands: Commands,
    run: Res<RunState>,
    role: Res<crate::net::NetRole>,
    assets: Option<Res<EnemyAssets>>,
    planet: Res<CurrentPlanet>,
    mut stones: ResMut<Stones>,
    mut props: ResMut<PropColliders>,
    up: Query<(), With<StoneGnome>>,
) {
    let here = Some((run.run_seed, run.stage));
    if stones.of != here {
        if role.simulates() {
            *stones = Stones { of: here, list: Vec::new() };
        }
        return;
    }
    let Some(assets) = assets else { return };
    for s in stones.list.iter().skip(up.iter().count()) {
        let kind = EnemyKind::Tidewalker;
        commands.spawn((
            StoneGnome,
            crate::horde::body(assets.meshes[&kind].clone(), assets.mats[&kind].clone()),
            crate::horde::statue(s.pose),
            stand(&planet, s.dir, s.face, s.scale),
            StageScoped,
        ));
        props.0.push(crate::planet::PropCollider { dir: s.dir, radius: GNOME_STONE.0 * s.scale, height: GNOME_STONE.1 * s.scale });
    }
}

/// On its feet at `dir`, facing `face`.
pub fn stand(planet: &CurrentPlanet, dir: Vec3, face: Vec3, scale: f32) -> Transform {
    Transform::from_translation(planet.surface_point(dir) + dir * (0.6 * scale)).with_rotation(sphere::frame_quat(dir, face)).with_scale(Vec3::splat(scale))
}

/// HOST: a dust devil takes whoever is light enough. Him nobody has ever seen go anywhere.
pub fn too_heavy(taken: On<Add, Aloft>, q: Query<&Enemy>, mut commands: Commands) {
    if q.get(taken.entity).is_ok_and(|e| matches!(e.kind, EnemyKind::Tidewalker | EnemyKind::ChorusNode)) {
        commands.entity(taken.entity).try_remove::<Aloft>();
    }
}

/// He did look, and shot.
pub fn broken(gone: On<Remove, Gnome>, q: Query<&Enemy, With<Gnome>>, mut told: ResMut<NeighbourTelemetry>) {
    told.broken += q.get(gone.entity).is_ok_and(|e| e.hp <= 0.0) as u32;
}

/// EVERY machine: something to stand behind. What was shot at you stops at it.
pub fn cover(mut commands: Commands, planet: Res<CurrentPlanet>, stones: Res<Stones>, shots: Query<(Entity, &EnemyProjectile, &Transform)>) {
    if stones.list.is_empty() {
        return;
    }
    for (id, shot, tf) in &shots {
        let high = tf.translation.length() - planet.surface(shot.dir);
        let hit = stones.list.iter().find(|s| high < GNOME_STONE.1 * s.scale && sphere::arc_dist(shot.dir, s.dir, planet.radius) < GNOME_STONE.0 * s.scale + 0.2);
        if hit.is_some() {
            let (at, up) = (tf.translation, shot.dir);
            crate::fx::draw(&mut commands, move |bits| bits.shatter(at, up, Vec3::new(0.42, 0.41, 0.42), 5));
            commands.entity(id).try_despawn();
        }
    }
}

pub fn self_check() -> Result<(), String> {
    let here = Stone { dir: Vec3::new(0.3, -0.8, 0.52).normalize(), face: Vec3::ZERO, pose: WAVES, scale: 1.75 };
    let (t, b) = sphere::tangent_frame(here.dir);
    for a in [0.0, 1.0, 3.1, 6.2] {
        let s = Stone { face: t * f32::cos(a) + b * f32::sin(a), ..here };
        let mut back = Stones::default();
        back.adopt(&Stones { of: None, list: vec![s] }.to_wire(), (7, 1));
        let Some(r) = back.list.first() else { return Err("a stone gnome got lost on the wire".into()) };
        if r.pose != s.pose || (r.scale - s.scale).abs() > 0.03 || r.face.dot(s.face) < 0.999 || r.dir.dot(s.dir) < 0.99999 {
            return Err(format!("a stone gnome came over the wire as another one: {s:?} -> {r:?}"));
        }
    }
    if [(30.0, 100.0, 1.0), (30.0, 30.0, 1.0), (30.0, 31.0, 2.0), (30.0, 0.5, 2.0)].iter().any(|(d, hp, frail)| hp - blow(*d, *hp, *frail) * frail < hp.min(0.99)) {
        return Err("the touch of a gnome kills".into());
    }
    pictures()
}

/// Nobody ever sees one move, whatever he sees it on. Held against the body that is drawn, corner by
/// corner, and the game's own camera, tipped and drawn back as far as it goes.
fn pictures() -> Result<(), String> {
    let planet = CurrentPlanet::from_kind(crate::content::planets::PlanetKind::Moon);
    let whole = |p: &Vec3| BULK.iter().enumerate().any(|(i, (high, size))| {
        let hangs = if i == 0 { Vec3::new(0.13, 0.0, 0.27) * 0.7 } else { Vec3::ZERO };
        p.distance(Vec3::Y * (high - 0.6) + hangs) <= *size
    });
    if let Some(p) = crate::horde::corners(EnemyKind::Tidewalker).iter().find(|p| !whole(p)) {
        return Err(format!("some of a gnome is where nobody looks for it: {p:.2}"));
    }
    let nothing = PropColliders::default();
    let bare = Between { planet: &planet, props: &nothing };
    let (r, scale) = (planet.radius, 1.75);
    let up = Vec3::new(0.2, 0.3, 0.9).normalize();
    let pos = planet.surface_point(up) + up * (PLAYER_HEIGHT * 0.5);
    let gaze = sphere::tangent_frame(up).0;
    let look = |dist: f32, pitch: f32, fov: f32, aspect: f32| {
        let (eye, at) = crate::player::chase_pose(pos, up, gaze, dist, pitch);
        Lens::of(pos, &Transform::from_translation(eye).looking_at(at, up), fov.to_radians(), aspect).view(pos)
    };
    let mut worst = 0.0f32;
    let mut n = [0u32; 2];
    for aspect in [4.0 / 3.0, 16.0 / 9.0, 21.0 / 9.0, 32.0 / 9.0] {
        for (dist, fov) in [(CAM_DISTANCE, CAM_FOV_DEG), (CAM_DISTANCE + CAM_DISTANCE_SPEED, CAM_FOV_DEG + CAM_FOV_SPEED_DEG)] {
            for pitch in [0.12, CAM_PITCH, 1.25] {
                let v = look(dist, pitch, fov, aspect);
                for i in 0..260 {
                    // (out along a spiral, so that every distance is looked at from every side)
                    let (a, arc) = (i as f32 * 2.399, 2.2 + i as f32 * 0.17);
                    let at = sphere::offset_dir(up, Quat::from_axis_angle(up, a) * gaze, arc, r);
                    let face = flat(up - at, at);
                    let shows = in_picture(&v, at, face, scale, &bare);
                    n[shows as usize] += 1;
                    if !shows {
                        let cover = bare.cover(v.eye, planet.surface_point(at), 4.0);
                        let much = caught(&v, &planet, at, face, scale, Some(&cover));
                        worst = worst.max(much);
                        if much > 0.02 {
                            return Err(format!("a gnome walks with {:.0} % of it in a picture of {aspect:.2} (pitch {pitch}, {arc:.1} m off, {a:.1} rad round)", much * 100.0));
                        }
                    }
                }
            }
        }
    }
    if n[0] < 1000 || n[1] < 1000 {
        return Err(format!("the gnomes are hardly ever seen, or always ({n:?})"));
    }
    // what it does with that: it may stand behind his lens and is not seen there, on any screen
    let base = look(CAM_DISTANCE, CAM_PITCH, CAM_FOV_DEG, 16.0 / 9.0);
    let m = Mark {
        entity: Entity::PLACEHOLDER,
        pid: 0,
        dir: up,
        pos,
        height: 0.0,
        vel: Vec3::ZERO,
        rides: false,
        hp: 1.0,
        frail: 1.0,
        gaze,
        view: base,
        lamp: Some((gaze, FLASHLIGHT_RANGE)),
        hidden: false,
    };
    let at = |a: f32, arc: f32| sphere::offset_dir(up, Quat::from_axis_angle(up, a) * gaze, arc, r);
    let figure = |d: Vec3| Figure::new(&planet, d, flat(up - d, d), scale, base.eye);
    for aspect in [16.0 / 9.0, 32.0 / 9.0] {
        let v = look(CAM_DISTANCE, CAM_PITCH, CAM_FOV_DEG, aspect);
        if in_picture(&v, at(PI, reach(&m) - 0.5), gaze, scale, &bare) || !clear_of_the_lens(&m, at(PI, reach(&m)), at(PI, reach(&m) - 0.5), r) {
            return Err(format!("there is no room behind the lens of a {aspect:.2} picture"));
        }
    }
    if !in_picture(&base, at(0.0, 14.0), -gaze, scale, &bare) || !figure(at(0.0, 14.0)).lit(&m, &bare) || !figure(at(0.0, 14.0)).plain(&base, &bare) {
        return Err("a gnome right in front of him in the light is not seen".into());
    }
    if figure(at(PI, 14.0)).lit(&m, &bare) || figure(at(0.9, 14.0)).lit(&m, &bare) {
        return Err("his lamp shines where he does not point it".into());
    }
    if !in_picture(&base, at(0.0, 25.0), -gaze, scale, &bare) || in_picture(&base, at(0.0, 70.0), -gaze, scale, &bare) {
        return Err("a gnome is seen through the edge of the world, or not over it".into());
    }
    // a rock in between, as high as it is: neither seen nor lit; and beside the rock, both
    let rock = PropColliders(vec![crate::planet::PropCollider { dir: at(0.0, 11.0), radius: 3.0, height: 6.5 }]);
    let cluttered = Between { planet: &planet, props: &rock };
    let (behind, beside) = (at(0.0, 18.0), at(0.45, 14.0));
    if in_picture(&base, behind, -gaze, scale, &cluttered) || figure(behind).lit(&m, &cluttered) || figure(behind).plain(&base, &cluttered) {
        return Err("a gnome is seen through a rock".into());
    }
    if !in_picture(&base, beside, -gaze, scale, &cluttered) || !figure(beside).lit(&m, &cluttered) {
        return Err("a rock hides a gnome that does not stand behind it".into());
    }
    // the way to him from in front of his nose goes round him, and never through the picture
    let mut d = at(1.3, 15.0);
    for _ in 0..200 {
        let to = flat(up - d, d);
        let free = |d: Vec3| clear_of_the_lens(&m, d, d, r) && !in_picture(&base, d, flat(up - d, d), scale, &bare);
        let Some(way) = way_on(&m, d, to, r, free).filter(|_| sphere::arc_dist(d, up, r) > reach(&m) - 0.5) else { break };
        d = sphere::offset_dir(d, way, 0.2, r);
    }
    if sphere::arc_dist(d, up, r) > reach(&m) {
        return Err(format!("a gnome beside him does not find its way out of the picture to him (still {:.1} m off)", sphere::arc_dist(d, up, r)));
    }
    // wherever he runs, the spot is one he can see; and whoever it had, he has its face in the
    // picture, close by, and not between him and his lens
    let night = Sun { toward: -up, shrink: 0.0, shade: 0.0 };
    for a in [0.0, 0.8, 1.6, 2.4, PI, 4.0, 5.2] {
        let m = Mark { vel: Quat::from_axis_angle(up, a) * gaze * PLAYER_RUN_SPEED, ..m };
        let Some(s) = spot(&m, &planet, |_| true) else { return Err(format!("there is no spot for one who runs {a:.1} rad off his nose")) };
        if a == 0.0 && sphere::arc_dist(s, up, r) < 5.0 {
            return Err("the spot is where he was, and not where he is going to be".into());
        }
        for side in [-1.0, 1.0] {
            let Some(d) = beyond(&m.view, s, &OVER_HIM, side, scale, &bare, &night) else { return Err(format!("nowhere to stand over a spot {a:.1} rad off his nose")) };
            let face = planet.surface_point(d) + d * 1.07 * scale;
            if !m.view.frames(face, -0.5) || (face - m.view.eye).dot(m.view.ahead) < (planet.surface_point(s) + s - m.view.eye).dot(m.view.ahead) {
                return Err(format!("what had him {a:.1} rad off his nose is out of the picture, or in front of it"));
            }
        }
    }
    println!("  gnomes: {} places in {} pictures, at the worst {:.1} % of one in sight while it walks", n[0] + n[1], 4 * 2 * 3, worst * 100.0);
    Ok(())
}
