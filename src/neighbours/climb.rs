//! Somebody comes up out of the ground: a Burrower, whoever answers an answering machine, and
//! whoever the librarian sends for when nobody is there. He starts where nothing of him shows, and
//! that is where he is made: he used to be made on his feet and put under a frame later, so that he
//! flashed up whole beside the node at every beep, and then climbed out.
//!
//! Every machine sees it. The host knows when he is up (`enemies::burrower_emerge`); a joiner is told
//! that somebody is on his way (`netenemy`: a bit in the byte that says who), and his own machine
//! lets him climb (`climb`).

use super::*;
use crate::netenemy::NetEnemy;
use crate::remote::RemoteAstronaut;

/// So far down he waits for somebody to move him (metres).
const DEEP: f32 = 6.0;

/// Not up here yet.
pub fn under(planet: &CurrentPlanet, dir: Vec3) -> (Buried, Transform) {
    (Buried { timer: BURROW_SECS }, Transform::from_translation(planet.surface_point(dir) - dir * DEEP))
}

/// `id` was just made, and is not up here yet. The ground cracks over him for as long as that is so.
pub fn bury(commands: &mut Commands, planet: &CurrentPlanet, id: Entity, dir: Vec3) {
    commands.entity(id).try_insert(under(planet, dir));
    enemies::spawn_crack_decal(commands, dir, BURROW_SECS);
}

/// Where he is with `left` (1..0) of the way before him, and how he holds himself; `level` is how he is
/// going to stand.
///
/// A Burrower comes drill first: it stands on its tail until it is nearly through, and tips over the
/// edge. Anybody else does it the way anybody would who is wanted on the telephone: a head, a look to
/// either side, and then he heaves the rest of himself up after it.
pub fn pose(kind: EnemyKind, planet: &CurrentPlanet, dir: Vec3, scale: f32, left: f32, level: Quat) -> Transform {
    let stands = 0.6 * scale;
    let (high, hold) = if kind == EnemyKind::Burrower {
        // (it is as long as that, drill and all)
        (stands - left * (1.10 * scale + 0.1 + stands), Quat::from_rotation_x(1.45 * (left / 0.45).min(1.0)))
    } else {
        let f = 1.0 - left;
        let part = |a: f32, b: f32| {
            let x = ((f - a) / (b - a)).clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let up = 0.64 * part(0.10, 0.30) + 0.36 * part(0.66, 0.98);
        let look = 0.75 * (part(0.28, 0.40) - 2.0 * part(0.42, 0.56) + part(0.58, 0.68));
        let heave = 0.26 * (part(0.64, 0.76) - 2.0 * part(0.76, 0.88) + part(0.88, 1.0));
        (stands - (1.0 - up) * 1.95 * scale, Quat::from_rotation_y(look) * Quat::from_rotation_z(heave))
    };
    Transform { translation: planet.surface_point(dir) + dir * high, rotation: level * hold, scale: Vec3::splat(scale) }
}

/// How he is going to stand at `dir`: with his face to the nearest of these.
pub fn facing(dir: Vec3, at: Vec3, them: impl Iterator<Item = Vec3>) -> Quat {
    let near = them.min_by(|x, y| x.distance_squared(at).total_cmp(&y.distance_squared(at)));
    let to = near.map_or(Vec3::ZERO, |p| flat(p - at, dir));
    sphere::frame_quat(dir, if to == Vec3::ZERO { sphere::tangent_frame(dir).0 } else { to })
}

/// A JOINER: up he comes. (Whom it hurts who stands on top of him is the host's to say.)
#[allow(clippy::type_complexity)]
pub fn climb(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    them: Query<&Transform, (Or<(With<Player>, With<RemoteAstronaut>)>, Without<NetEnemy>)>,
    mut q: Query<(Entity, &Enemy, &mut Buried, &mut Transform), With<NetEnemy>>,
) {
    let dt = time.delta_secs();
    // (a Trencher digs for as long as it likes, and shows where: `bestiary`)
    for (id, e, mut b, mut tf) in q.iter_mut().filter(|(_, _, b, _)| b.timer.is_finite()) {
        b.timer -= dt;
        let left = (b.timer / BURROW_SECS).clamp(0.0, 1.0);
        let level = facing(e.dir, planet.surface_point(e.dir), them.iter().map(|t| t.translation));
        *tf = pose(e.kind, &planet, e.dir, e.scale, left, level);
        if b.timer <= 0.0 {
            commands.entity(id).try_remove::<Buried>();
        }
    }
}

pub fn self_check() -> Result<(), String> {
    let planet = CurrentPlanet::from_kind(crate::content::planets::PlanetKind::DarkMoon);
    let dir = Vec3::new(-0.3, 0.5, 0.8).normalize();
    let level = sphere::frame_quat(dir, sphere::tangent_frame(dir).0);
    let ground = planet.surface(dir);
    for kind in EnemyKind::ALL.into_iter().filter(|k| *k == EnemyKind::Burrower || node::answers(*k)) {
        let (scale, corners) = (kind.def().scale * 1.1, crate::horde::corners(kind));
        let top = |left: f32| {
            let tf = pose(kind, &planet, dir, scale, left, level);
            corners.iter().map(|c| tf.transform_point(*c).dot(dir) - ground).fold(f32::MIN, f32::max)
        };
        let (start, half, end) = (top(1.0), top(0.55), top(0.0));
        if start > 0.0 {
            return Err(format!("{} sticks out of the ground by {start:.2} m before it cracks", kind.def().name));
        }
        if half < 0.12 * scale || end < half {
            return Err(format!("{} does not climb out of the ground: {start:.2}, {half:.2}, {end:.2} m", kind.def().name));
        }
        let up = pose(kind, &planet, dir, scale, 0.0, level);
        if up.translation.distance(planet.surface_point(dir) + dir * 0.6 * scale) > 0.01 || up.rotation.angle_between(level) > 0.01 {
            return Err(format!("{} is not on its feet when it is up", kind.def().name));
        }
    }
    Ok(())
}
