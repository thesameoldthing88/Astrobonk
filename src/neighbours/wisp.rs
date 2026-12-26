//! ORBITER WISP: a small round satellite with four whiskers, and the only one here who is afraid of
//! you. It goes round whoever is nearest at nine metres, as far away as he lets it be, and once a
//! lap it fires inwards. Three of them share the ring out evenly, and that is a cage.
//!
//! It hangs low and follows the ground, backwards when it is chased, and it does not look where it
//! is going. It is nearly as fast as he is, so running after it over open ground takes all day: the
//! hill behind it is the way to have it.

use super::*;
use crate::enemies::EnemyProjectile;
use crate::met::{Who, Whose};
use crate::planet::PropCollider;

/// `EnemyVis::state`; `alt` is how high it hangs, `heading` where its eye points.
pub const CIRCLES: u8 = 0;
pub const AIMS: u8 = 1;
pub const DIZZY: u8 = 2;
/// It has something to look at: the sky, or somebody's television. It hangs where it is.
pub const GAPES: u8 = 3;

/// How low it hangs while it sees stars.
const SUNK: f32 = 0.45;
/// What it takes until it has had enough of a rock, and how long it is over it then (seconds).
const PATIENCE: f32 = 1.5;
const OVER_IT: f32 = 1.0;
/// How they share out the ring: so much faster for every radian more room than its share one has in
/// front of it, and no slower and no faster than this. Three that came from the same side are a
/// cage four seconds later.
const SPREAD: (f32, f32, f32) = (0.7, 0.5, 1.35);

#[derive(Component, Clone, Copy, Debug)]
pub struct Orbiter {
    /// Seconds to its next shot; how long it still takes aim; how long it still sees stars.
    pub cd: f32,
    pub aim: f32,
    pub dizzy: f32,
    pub alt: f32,
    /// How it moves (m/s, along the ground).
    pub vel: Vec3,
    /// How fed up it is with what stands in its way, and how long it still goes over the top of it.
    pub held: f32,
    pub over: f32,
}

/// One lap, in seconds.
pub const LAP: f32 = TAU * ORBITER_RING / ORBITER_SPEED;

impl Orbiter {
    /// `share` of a lap until its first shot, so that three of them do not all fire at once.
    pub fn new(share: f32) -> Self {
        Self { cd: LAP * share, aim: 0.0, dizzy: 0.0, alt: ORBITER_ALTITUDE, vel: Vec3::ZERO, held: 0.0, over: 0.0 }
    }
}

/// HOST: round and round.
#[allow(clippy::too_many_arguments)]
pub fn orbit(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    props: Res<PropColliders>,
    astro: Astronauts,
    mut q: Query<(Entity, &mut Enemy, &mut Orbiter, &mut EnemyVis, Has<Stunned>, Has<crate::bosses::Watches>), Without<Buried>>,
    sky: Res<crate::events::Event>,
    mut told: ResMut<NeighbourTelemetry>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 || q.is_empty() {
        return;
    }
    let marks = astro.marks();
    // who goes round whom, and where on his ring they are
    let mut rings: Vec<Vec<(f32, Entity)>> = vec![Vec::new(); marks.len()];
    for (id, e, o, ..) in &q {
        let Some(m) = nearest(e.dir, &marks) else { continue };
        if o.dizzy <= 0.0 && sphere::arc_dist(e.dir, m.dir, planet.radius) < ORBITER_RING * 2.0 {
            let i = marks.iter().position(|k| k.entity == m.entity).unwrap_or(0);
            rings[i].push((bearing(m.dir, e.dir), id));
        }
    }
    for (id, mut e, mut o, mut vis, stunned, watches) in &mut q {
        enemies::tick_enemy(&mut e, dt);
        // it never touches anybody: what it has is what it fires
        e.contact_cd = e.contact_cd.max(0.3);
        let up = e.dir;
        if stunned && (watches || sky.spellbound()) {
            // (it takes aim all over again, afterwards)
            (o.vel, o.aim) = (Vec3::ZERO, 0.0);
            *vis = EnemyVis { state: GAPES, alt: o.alt, heading: vis.heading };
            continue;
        }
        if stunned {
            o.dizzy = o.dizzy.max(0.2);
        }
        if o.dizzy > 0.0 {
            o.dizzy -= dt;
            o.aim = 0.0;
            o.alt += (SUNK - o.alt) * (1.0 - (-7.0 * dt).exp());
            o.vel *= (1.0 - 5.0 * dt).max(0.0);
            stroll(&mut e, o.vel.normalize_or_zero(), o.vel.length(), &props, &planet, dt);
            *vis = EnemyVis { state: DIZZY, alt: o.alt, heading: vis.heading };
            if o.dizzy <= 0.0 {
                // Once is enough: up, and over whatever that was. (It backed into the same rock again the
                // moment it could see, and as long as he stood where he was it never got away from it.)
                (o.over, o.held) = (OVER_IT, 0.0);
            }
            continue;
        }
        let Some(m) = nearest(up, &marks) else { continue };
        let arc = sphere::arc_dist(up, m.dir, planet.radius);
        let to = flat(m.dir - up, up);
        // the ring is shared out: whoever has the most room in front of him goes the fastest
        let mut pace = 1.0;
        if let Some(ring) = marks.iter().position(|k| k.entity == m.entity).map(|i| &rings[i]) {
            if ring.len() > 1 && ring.iter().any(|r| r.1 == id) {
                let here = bearing(m.dir, up);
                let ahead = ring.iter().filter(|r| r.1 != id).map(|r| (r.0 - here).rem_euclid(TAU)).fold(TAU, f32::min);
                pace = (1.0 + (ahead - TAU / ring.len() as f32) * SPREAD.0).clamp(SPREAD.1, SPREAD.2);
            }
        }
        let inwards = ((arc - ORBITER_RING) * 1.8).clamp(-ORBITER_BACKS_OFF, e.speed);
        let round = (ORBITER_BACKS_OFF * ORBITER_BACKS_OFF - inwards * inwards).max(1.0).sqrt().min(e.speed) * pace;
        // (this way round, `bearing` grows)
        let ring = to * inwards + to.cross(up) * round;
        let over = o.over > 0.0;
        let want = if inwards > -2.0 && !over { round_the_back(&props, up, m.dir, ring, e.scale * 0.4, e.speed, planet.radius) } else { ring };
        let had = o.vel - up * o.vel.dot(up);
        o.vel = had + (want - had) * (1.0 - (-5.0 * dt).exp());
        let speed = o.vel.length();
        let way = o.vel.normalize_or_zero();
        let climb = planet.terrain.slope(up, planet.radius).dot(way);
        let chased = inwards < -2.0 && speed > 3.0;
        let before = bearing(m.dir, up);
        // uphill is work
        let v = speed * (1.0 - e.slow) * (1.0 - 0.5 * climb.clamp(0.0, 1.0));
        let ahead = sphere::offset_dir(up, way, 0.6, planet.radius);
        let rock = props.resolve(ahead, 0.0, e.scale * 0.45, planet.radius).is_some();
        let nothing = PropColliders::default();
        // (up first, and then over it)
        stroll(&mut e, way, if o.over > OVER_IT * 0.8 { v * 0.2 } else { v }, if over { &nothing } else { &props }, &planet, dt);
        let went = (e.dir - up).length() * planet.radius;
        // (a rock it only grazes turns it aside, and it would scrape along it until he has caught
        // up: that is not looking where it is going, too)
        if chased && !over && (rock || went < v * dt * 0.55 || climb > ORBITER_HILL) {
            // backwards into a hill
            o.dizzy = ORBITER_DIZZY;
            (o.vel, o.held) = (-way * 2.5, 0.0);
            told.bumps += 1;
            *vis = EnemyVis { state: DIZZY, alt: o.alt, heading: to };
            continue;
        }
        told.laps += ((bearing(m.dir, e.dir) - before + PI).rem_euclid(TAU) - PI) / TAU;
        let mut hang = ORBITER_ALTITUDE;
        if over {
            // never let down into the middle of one
            let under = props.0.iter().filter(|c| gap(c, e.dir, e.scale * 0.4, planet.radius) < 0.2).map(|c| c.height).fold(0.0, f32::max);
            hang += under.min(9.0);
            o.over -= dt;
            if o.over <= 0.0 && under > 0.0 {
                o.over = dt;
            }
        } else {
            // against it, or a long way round it
            let on = (e.dir - up).dot(ring.normalize_or_zero()) * planet.radius;
            o.held = match v * dt {
                all if went < all * 0.4 => o.held + dt * 3.0,
                all if on < all * 0.25 => o.held + dt,
                _ => (o.held - dt * 0.5).max(0.0),
            };
            if o.held > PATIENCE {
                (o.held, o.over) = (0.0, OVER_IT);
                told.hops += 1;
            }
        }
        o.alt += (hang - o.alt) * (1.0 - (-dt * if over { 8.0 } else { 3.0 }).exp());
        o.cd -= dt;
        if o.aim > 0.0 {
            o.aim -= dt;
            if o.aim <= 0.0 {
                told.shots += 1;
                commands.spawn((
                    EnemyProjectile { dir: e.dir, heading: flat(m.dir - e.dir, e.dir), speed: ORBITER_SHOT, damage: e.damage, life: 1.9, hover: 1.0 },
                    Whose(Who::Enemy(e.kind)),
                    Mesh3d(assets.proj_mesh.clone()),
                    MeshMaterial3d(assets.proj_mat.clone()),
                    Transform::from_translation(planet.surface_point(e.dir) + e.dir * o.alt),
                    StageScoped,
                ));
            }
        } else if o.cd <= 0.0 && arc < ORBITER_RING + 3.0 && !m.hidden {
            o.cd = LAP;
            o.aim = ORBITER_AIM;
        }
        *vis = EnemyVis { state: if o.aim > 0.0 { AIMS } else { CIRCLES }, alt: o.alt, heading: flat(m.dir - e.dir, e.dir) };
    }
}

/// How far it is from up against a rock. (As the crow flies: so near, it is the same.)
fn gap(c: &PropCollider, at: Vec3, body: f32, radius: f32) -> f32 {
    (at - c.dir).length() * radius - c.radius - body
}

/// A rock on its ring: round the back of it. Left to itself it would be pulled back onto the ring as
/// fast as the rock turned it aside, and stand there with its whiskers against it. (Chased, it does
/// not look; and one that the ring only brushes, or a hollow between two, is what `Orbiter::over` is
/// for.)
fn round_the_back(props: &PropColliders, up: Vec3, him: Vec3, want: Vec3, body: f32, speed: f32, radius: f32) -> Vec3 {
    let mut way = want;
    let arc = sphere::arc_dist(up, him, radius);
    // (behind one rock there may be the next)
    for turn in 0..3 {
        let in_the_way = |c: &&PropCollider| {
            let far = sphere::arc_dist(him, c.dir, radius);
            gap(c, up, body, radius) < 0.7
                && way.dot(c.dir - up) > 1e-3 * speed
                && (turn > 0 || arc > far || far - c.radius - body < ORBITER_RING - 1.0)
        };
        let Some(c) = props.0.iter().filter(in_the_way).min_by(|a, b| gap(a, up, body, radius).total_cmp(&gap(b, up, body, radius))) else { break };
        // (this way round leaves the rock between him and it)
        way = up.cross(flat(up - c.dir, up)) * speed;
    }
    way
}

/// Where on the ring round `middle` this is.
fn bearing(middle: Vec3, at: Vec3) -> f32 {
    let (t, b) = sphere::tangent_frame(middle);
    at.dot(b).atan2(at.dot(t))
}

pub fn self_check() -> Result<(), String> {
    // wherever it lives there have to be hills to back it into
    for planet in crate::content::planets::PlanetKind::ALL {
        if !crate::content::enemies::spawn_table(planet).iter().any(|r| r.kind == EnemyKind::OrbiterWisp) {
            continue;
        }
        let r = planet.def().radius;
        let land = crate::relief::Terrain::new(planet, r, planet.def().seed);
        let steep = sphere::fib_sphere(2000).filter(|d| land.slope(*d, r).length() > ORBITER_HILL).count() as f32 / 2000.0;
        if steep < 0.04 {
            return Err(format!("an Orbiter Wisp on {planet:?} has nothing at its back: {:.1} % of the ground is steep enough", steep * 100.0));
        }
    }
    Ok(())
}
