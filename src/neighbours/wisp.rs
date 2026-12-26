//! ORBITER WISP: a small round satellite with four whiskers, and the only one here who is afraid of
//! you. It goes round whoever is nearest at nine metres, as far away as he lets it be, and once a
//! lap it fires inwards. Three of them share the ring out evenly, and that is a cage.
//!
//! It hangs low and follows the ground, backwards when it is chased, and it does not look where it
//! is going: the hill behind it is the way to have it.

use super::*;
use crate::enemies::EnemyProjectile;

/// `EnemyVis::state`; `alt` is how high it hangs, `heading` where its eye points.
pub const CIRCLES: u8 = 0;
pub const AIMS: u8 = 1;
pub const DIZZY: u8 = 2;

/// How low it hangs while it sees stars.
const SUNK: f32 = 0.45;

#[derive(Component, Clone, Copy, Debug)]
pub struct Orbiter {
    /// Seconds to its next shot; how long it still takes aim; how long it still sees stars.
    pub cd: f32,
    pub aim: f32,
    pub dizzy: f32,
    pub alt: f32,
    /// How it moves (m/s, along the ground).
    pub vel: Vec3,
}

/// One lap, in seconds.
pub const LAP: f32 = TAU * ORBITER_RING / ORBITER_SPEED;

impl Orbiter {
    /// `share` of a lap until its first shot, so that three of them do not all fire at once.
    pub fn new(share: f32) -> Self {
        Self { cd: LAP * share, aim: 0.0, dizzy: 0.0, alt: ORBITER_ALTITUDE, vel: Vec3::ZERO }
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
    mut q: Query<(Entity, &mut Enemy, &mut Orbiter, &mut EnemyVis, Has<Stunned>), Without<Buried>>,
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
    for (id, mut e, mut o, mut vis, stunned) in &mut q {
        enemies::tick_enemy(&mut e, dt);
        // it never touches anybody: what it has is what it fires
        e.contact_cd = e.contact_cd.max(0.3);
        let up = e.dir;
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
                pace = (1.0 + (ahead - TAU / ring.len() as f32) * 0.35).clamp(0.72, 1.25);
            }
        }
        let inwards = ((arc - ORBITER_RING) * 1.8).clamp(-ORBITER_BACKS_OFF, e.speed);
        let round = (ORBITER_BACKS_OFF * ORBITER_BACKS_OFF - inwards * inwards).max(1.0).sqrt().min(e.speed) * pace;
        // (this way round, `bearing` grows)
        let want = to * inwards + to.cross(up) * round;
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
        if chased && (rock || climb > ORBITER_HILL) {
            // backwards into a hill
            o.dizzy = ORBITER_DIZZY;
            o.vel = -way * 2.5;
            told.bumps += 1;
            *vis = EnemyVis { state: DIZZY, alt: o.alt, heading: to };
            continue;
        }
        stroll(&mut e, way, v, &props, &planet, dt);
        told.laps += ((bearing(m.dir, e.dir) - before + PI).rem_euclid(TAU) - PI) / TAU;
        o.alt += (ORBITER_ALTITUDE - o.alt) * (1.0 - (-3.0 * dt).exp());
        o.cd -= dt;
        if o.aim > 0.0 {
            o.aim -= dt;
            if o.aim <= 0.0 {
                told.shots += 1;
                commands.spawn((
                    EnemyProjectile { dir: e.dir, heading: flat(m.dir - e.dir, e.dir), speed: ORBITER_SHOT, damage: e.damage, life: 1.9, hover: 1.0 },
                    Mesh3d(assets.proj_mesh.clone()),
                    MeshMaterial3d(assets.proj_mat.clone()),
                    Transform::from_translation(planet.surface_point(e.dir) + e.dir * o.alt),
                    StageScoped,
                ));
            }
        } else if o.cd <= 0.0 && arc < ORBITER_RING + 3.0 {
            o.cd = LAP;
            o.aim = ORBITER_AIM;
        }
        *vis = EnemyVis { state: if o.aim > 0.0 { AIMS } else { CIRCLES }, alt: o.alt, heading: flat(m.dir - e.dir, e.dir) };
    }
}

/// Where on the ring round `middle` this is.
fn bearing(middle: Vec3, at: Vec3) -> f32 {
    let (t, b) = sphere::tangent_frame(middle);
    at.dot(b).atan2(at.dot(t))
}
