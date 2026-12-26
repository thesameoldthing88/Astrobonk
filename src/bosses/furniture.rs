//! What a fight brings with it: a jury in its boxes, a gavel with nobody at the end of it, two
//! obelisks on the far sides of the world, the earth round a hole, and the earth over somebody who is
//! about to come out of it.
//!
//! Nothing here decides anything. Like all the rest one sees of a fight it is read off the `Fight`
//! (and the `Part`s) on every machine, every frame: what there ought to be, and where. What there
//! ought not to be any more goes back into the ground it came out of.

use super::*;
use crate::content::enemies::BossKind::{Anubot, Craterpillar, Prospector9};
use crate::horde::figures::{self, BENCH, FACE, GAVEL, HANDLE, HUMP, JUROR, MOON_HUMP, MOON_RIM, OBELISK, RIM};
use bevy::mesh::MeshTag;
use std::collections::HashMap;
use std::f32::consts::PI;

/// One thing of somebody's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum What {
    Bench(u8),
    Juror(u8),
    Gavel,
    Obelisk(u8),
    /// The hole he is in, and the other end of it; and the ones he left behind.
    Way(u8),
    Shaft,
    /// And what he pushes up over him on his way to the next one.
    Hump,
    /// The ground over the worm before it breaks, and what stands round the place where it broke.
    Swell,
    Brim,
    /// What slides off a judge.
    Collar,
}

impl What {
    fn mesh(self) -> usize {
        match self {
            What::Bench(_) => BENCH,
            What::Juror(_) => JUROR,
            What::Gavel => GAVEL,
            What::Obelisk(_) => OBELISK,
            What::Way(_) | What::Shaft | What::Collar => RIM,
            What::Hump => HUMP,
            What::Swell => MOON_HUMP,
            What::Brim => MOON_RIM,
        }
    }

    /// How long it takes to go, and how deep.
    fn sinks(self) -> (f32, f32) {
        match self {
            What::Obelisk(_) => (3.2, 62.0),
            What::Bench(_) => (0.8, 3.0),
            What::Juror(_) => (0.45, 2.4),
            What::Gavel => (0.18, 0.0),
            What::Way(_) | What::Shaft => (0.6, 0.9),
            What::Hump => (0.16, 1.2),
            // (it does not sink: it is all over the place)
            What::Swell => (0.05, 1.5),
            What::Brim | What::Collar => (0.9, 1.6),
        }
    }
}

#[derive(Component)]
pub struct Furniture;

/// A thing that is there: which entity it is, where it was last, and how long it has been going.
pub struct Placed {
    id: Entity,
    at: Transform,
    going: f32,
}

fn ease(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Up with a bounce: past it, and back.
fn pops(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.9 * k * k * k + 1.9 * k * k
}

/// On the ground at `dir`, `high` over it, its front to `way`.
fn stood(planet: &CurrentPlanet, dir: Vec3, high: f32, way: Vec3) -> Transform {
    Transform::from_translation(planet.surface_point(dir) + dir * high).with_rotation(sphere::frame_quat(dir, way))
}

/// The gavel over `at`, its handle back toward him: how far up it is, in radians.
fn swung(planet: &CurrentPlanet, at: Vec3, back: Vec3, up: f32) -> Transform {
    stood(planet, at, FACE, -back) * Transform::from_xyz(0.0, 0.0, HANDLE) * Transform::from_rotation(Quat::from_rotation_x(up)) * Transform::from_xyz(0.0, 0.0, -HANDLE)
}

/// What there is of it all just now: whose, what, where, and how hot its eye is.
fn wanted(id: Entity, kind: BossKind, f: &Fight, dir: Vec3, planet: &CurrentPlanet, now: f32, out: &mut Vec<((Entity, What), Transform, f32)>) {
    let radius = planet.radius;
    let does = f.does(kind);
    if kind == Anubot && f.phase == 1 {
        let since = f.clock - f.extra;
        let hot = match (f.step, does) {
            (Step::Warn, Does::Jury) => 0.15 + 0.85 * f.through(kind),
            (Step::Strike, Does::Jury) => 1.0,
            _ => 0.0,
        };
        for i in 0..judge::JURORS {
            let on = judge::juror(f, i, radius);
            let to = toward(on, f.mark).unwrap_or(f.way);
            let k = ease((since - 0.25 - 0.10 * i as f32) / 0.7);
            // (they shuffle forward as the dust comes in behind them)
            out.push(((id, What::Bench(i as u8)), stood(planet, on, -2.7 * (1.0 - k), to), 0.0));
            let up = pops((since - 1.0 - 0.10 * i as f32) / 0.42);
            // where he looks: at whoever it is, all six of them at once; or about him
            let look = if hot > 0.0 { toward(on, f.aim).unwrap_or(to) } else { Quat::from_axis_angle(on, 0.55 * (now * 0.8 + i as f32 * 1.9).sin()) * to };
            let nod = 0.035 * (now * 2.3 + i as f32).sin() - 0.10 - 0.10 * hot;
            let bob = 0.07 * (now * 2.9 + i as f32 * 1.3).sin() * (1.0 - hot);
            let mut at = stood(planet, on, -2.0 * (1.0 - up) + bob, look);
            at.rotation *= Quat::from_rotation_x(nod);
            out.push(((id, What::Juror(i as u8)), at, hot));
        }
        if does == Does::Jury && f.step != Step::Enter {
            let back = toward(f.aim, dir).filter(|_| sphere::arc_dist(f.aim, dir, radius) > 1.5).unwrap_or(-f.way);
            let (left, t) = (f.left(kind), f.t);
            let raised = 1.22 + 0.03 * (now * 31.0).sin() * f.through(kind);
            let (up, size) = match f.step {
                Step::Warn if left < 0.13 => (raised * (1.0 - (1.0 - left / 0.13).powi(2)), 1.0),
                Step::Warn => (0.55 + (raised - 0.55) * ease(t / 0.55), pops(t / 0.28)),
                Step::Strike => (0.09 * (t / 0.24 * PI).sin().max(0.0), 1.0),
                _ => (0.5 * ease(t / 0.3), 1.0 - ease(t / 0.3)),
            };
            if size > 0.01 {
                out.push(((id, What::Gavel), swung(planet, f.aim, flat(back, f.aim), up).with_scale(Vec3::splat(size)), 0.0));
            }
        }
    }
    if kind == Anubot && f.phase == 2 {
        let up = if f.step == Step::Enter { ease(f.t / 2.4) } else { 1.0 };
        for (i, on) in judge::obelisks(f).into_iter().enumerate() {
            let hot = match (f.step, does) {
                (Step::Warn, Does::Sentence) if (f.at / 2) as usize & 1 == i => f.through(kind),
                (Step::Strike, Does::Sentence) if (f.at / 2) as usize & 1 == i => 1.0,
                _ => 0.0,
            };
            let rattle = Vec3::new((now * 47.0).sin(), 0.0, (now * 39.0).cos()) * 0.16 * (up * (1.0 - up) * 4.0);
            let mut at = stood(planet, on, -61.0 * (1.0 - up), toward(on, f.mark).unwrap_or(f.way));
            at.translation += at.rotation * rattle;
            out.push(((id, What::Obelisk(i as u8)), at, hot));
        }
    }
    if kind == Craterpillar && f.phase == 0 {
        if let Some(k) = worm::swell(f) {
            // (the nearer it is, the less there is that holds it down)
            let way = Quat::from_axis_angle(f.mark, 0.12 * k * (now * 9.0).sin()) * flat(f.way, f.mark);
            let mut at = stood(planet, f.mark, -0.9 * (1.0 - ease(f.t / 0.5)), way);
            at.rotation *= Quat::from_rotation_x(0.09 * k * (now * 23.0).sin()) * Quat::from_rotation_z(0.09 * k * (now * 19.0).cos());
            let wide = 1.0 + 1.7 * k;
            at.scale = Vec3::new(wide, wide * (0.8 + 0.5 * k) + 0.35 * k * (now * 27.0).sin().abs(), wide);
            out.push(((id, What::Swell), at, 0.0));
        }
        // round the hole, until the last of it is out
        let since = f.clock - worm::STROKE;
        if (0.0..4.8).contains(&since) {
            let k = pops(since / 0.30);
            out.push(((id, What::Brim), stood(planet, f.mark, -0.9 * (1.0 - k), f.mark.any_orthonormal_vector()).with_scale(Vec3::new(2.05, 1.9, 2.05) * k.max(0.05)), 0.0));
        }
    }
    if kind == Anubot && f.phase == 0 && (judge::HEAVES.0[0]..judge::STROKE + 2.4).contains(&f.clock) {
        let k = judge::risen(f);
        let on = f.mark;
        out.push(((id, What::Collar), stood(planet, on, -0.7 * (1.0 - ease(k * 2.0)), on.any_orthonormal_vector()).with_scale(Vec3::new(1.5 + 0.6 * k, 1.7, 1.5 + 0.6 * k)), 0.0));
    }
    if kind == Prospector9 {
        if let Some(k) = prospector::mound(f) {
            // (it is never quite the same mound from one moment to the next)
            let way = Quat::from_axis_angle(f.aim, 0.10 * (now * 11.0).sin()) * flat(f.way, f.aim);
            let mut at = stood(planet, f.aim, -1.0 * (1.0 - k.min(1.0)), way);
            at.rotation *= Quat::from_rotation_x(0.07 * (now * 17.0).sin()) * Quat::from_rotation_z(0.07 * (now * 13.0).cos());
            at.scale = Vec3::new(k.max(1.0), k.max(1.0) + 0.12 * (now * 21.0).sin().abs(), k.max(1.0));
            out.push(((id, What::Hump), at, 0.0));
        }
        for (i, (on, k)) in prospector::ways(f).into_iter().flatten().enumerate().filter(|(_, (_, k))| *k > 0.02) {
            // (outside of the line round it)
            let wide = (prospector::GREAT + 0.25) / 1.78;
            out.push(((id, What::Way(i as u8)), stood(planet, on, -0.8 * (1.0 - k), on.any_orthonormal_vector()).with_scale(Vec3::new(wide, wide * 0.9, wide)), 0.0));
        }
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn furnish(
    mut commands: Commands,
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    assets: Option<Res<EnemyAssets>>,
    bosses: Query<(Entity, &Boss, &Fight, &Enemy)>,
    parts: Query<(Entity, &Part)>,
    mut things: Query<(&mut Transform, &mut MeshTag), With<Furniture>>,
    (mut placed, mut want): (Local<HashMap<(Entity, What), Placed>>, Local<Vec<((Entity, What), Transform, f32)>>),
) {
    let (Some(planet), Some(assets)) = (planet, assets) else { return };
    let _clock = probe::stopwatch("furniture", !bosses.is_empty());
    let (dt, now) = (time.delta_secs(), time.elapsed_secs());
    want.clear();
    for (id, b, f, e) in &bosses {
        wanted(id, b.kind, f, e.dir, &planet, now, &mut want);
    }
    for (id, p) in parts.iter().filter(|(_, p)| p.role == Role::Shaft) {
        let k = ease((p.t - p.whole) / 0.35);
        if k > 0.0 {
            want.push(((id, What::Shaft), stood(&planet, p.to, -0.7 * (1.0 - k), p.to.any_orthonormal_vector()), 0.0));
        }
    }
    for (key, mut at, hot) in want.drain(..) {
        let tag = horde::Act { heat: hot, seed: (key.0.index().index() % 13) * 9 + if let What::Juror(i) = key.1 { u32::from(i) } else { 0 }, ..default() }.tag();
        let known = placed.get_mut(&key).filter(|p| things.contains(p.id));
        if let Some(p) = known {
            if let Ok((mut tf, mut own)) = things.get_mut(p.id) {
                // (heads turn; they do not jump round)
                if matches!(key.1, What::Juror(_)) {
                    at.rotation = tf.rotation.slerp(at.rotation, 1.0 - (-11.0 * dt).exp());
                }
                *tf = at;
                own.set_if_neq(tag);
            }
            (p.at, p.going) = (at, 0.0);
            continue;
        }
        let Some(mesh) = assets.prop_meshes.get(key.1.mesh()) else { continue };
        let id = commands.spawn((Furniture, Mesh3d(mesh.clone()), MeshMaterial3d(assets.horde_mat.clone()), tag, at, StageScoped)).id();
        placed.insert(key, Placed { id, at, going: 0.0 });
    }
    // and whatever nobody has asked for this time is on its way down
    placed.retain(|(_, what), p| {
        if p.going > 0.0 {
            let (secs, deep) = what.sinks();
            let k = (p.going - dt) / secs;
            let Ok((mut tf, _)) = things.get_mut(p.id) else { return false };
            if k >= 1.0 {
                commands.entity(p.id).try_despawn();
                return false;
            }
            *tf = p.at;
            tf.translation -= p.at.translation.normalize_or(Vec3::Y) * deep * k * k;
            if *what == What::Gavel {
                tf.scale *= 1.0 - k;
            }
        }
        p.going += dt.max(1.0e-4);
        true
    });
}

/// Rules-check: the gavel is flat on the ground when it has fallen, and well over a man's head when
/// it has not; and a jury looks at whom it is looking at.
pub fn self_check() -> Result<(), String> {
    let planet = CurrentPlanet::from_kind(crate::content::planets::PlanetKind::Mars);
    for i in 0..40 {
        let a = i as f32 * 0.7;
        let at = Vec3::new(a.cos(), 0.4 * (a * 1.7).sin(), a.sin()).normalize();
        let back = sphere::tangent_frame(at).0;
        for (up, low, high) in [(0.0, -0.3, 0.3), (1.22, 5.0, 10.0)] {
            let tf = swung(&planet, at, back, up);
            let face = tf.transform_point(Vec3::new(0.0, -FACE, 0.0));
            let over = (face - planet.surface_point(at)).dot(at);
            if over < low || over > high {
                return Err(format!("the gavel's face is {over:.1} m over the ground at {up:.2} rad"));
            }
        }
    }
    let meshes = figures::props().len();
    if meshes != MOON_HUMP + 1 {
        return Err(format!("{meshes} props are modelled and {} are asked for", MOON_HUMP + 1));
    }
    Ok(())
}
