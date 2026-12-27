//! HIS OWN SMALL RING, over the camp: one of everybody he has ever bonked, going round and round, and
//! in between them, large, asleep, the big ones. (`docs/ACT_THREE.md` §3) Everybody sees his own: it is
//! what is in this machine's save.

use crate::enemies::EnemyAssets;
use crate::horde;
use crate::met::Who;
use crate::save::MetaSave;
use crate::meshkit::at;
use crate::scenery::kit::{Dice, Paints};
use crate::scenery::Tins;
use crate::worlds::camp::RADIUS;
use super::house::{Pictured, Yard};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// How far out it is, of the camp's own radius.
const OUT: f32 = 1.45;
/// How far ahead of him the top of it stands (degrees from straight up), and how it leans, as rings do
/// (degrees). Over the camp it goes over the front door, for whoever looks at that. In the title's
/// picture it goes round the moon below him: nobody who is asleep drifts by in front of HIM.
const OVER_THE_DOOR: (f32, f32) = (41.0, -13.0);
const BELOW_HIM: (f32, f32) = (62.0, -4.0);
/// Once round, seconds.
const ROUND: f32 = 260.0;
/// How tall they are drawn up there, metres: somebody out of the crowd, somebody with a name of his own,
/// and one of the big ones.
const TALL: [f32; 3] = [0.86, 1.35, 2.7];

/// One of them.
#[derive(Component)]
pub struct Kept {
    /// Where on it (turns), how far off the middle of the band (metres out, metres up).
    along: f32,
    off: Vec2,
    axis: Vec3,
    spin: f32,
    size: f32,
    /// He sleeps up there: he does not tumble, he breathes.
    sleeps: bool,
}

/// What rises from somebody who is asleep.
#[derive(Component)]
pub struct Snore {
    of: Entity,
    late: f32,
}

/// The one who hangs over the door of a world is one of the big ones, and large.
fn size_of(who: Who) -> usize {
    match who {
        Who::Enemy(_) => 0,
        Who::Boss(b) if b.def().is_stage_boss => 2,
        Who::Boss(_) => 1,
    }
}

/// Who hangs there: everybody with a number against his name, in an order that is always the same.
pub fn kept(save: &MetaSave) -> Vec<Who> {
    let all: Vec<Who> = Who::all().filter(|w| save.met.get(w).is_some_and(|s| s.bonked > 0)).collect();
    let (big, mut small): (Vec<Who>, Vec<Who>) = all.into_iter().partition(|w| size_of(*w) == 2);
    // (not in the order of a list: shuffled, by a hand that always shuffles the same)
    let mut dice = Dice::new(4051);
    for i in (1..small.len()).rev() {
        small.swap(i, (dice.unit() * (i + 1) as f32) as usize % (i + 1));
    }
    // and the big ones between them, as far from each other as there is room
    let n = small.len() + big.len();
    let mut out = Vec::with_capacity(n);
    let (mut small, mut large) = (small.into_iter(), big.iter().copied().enumerate().peekable());
    for i in 0..n {
        let due = large.peek().is_some_and(|(k, _)| i >= k * n / big.len().max(1));
        let next = if due { large.next().map(|(_, w)| w).or_else(|| small.next()) } else { small.next().or_else(|| large.next().map(|(_, w)| w)) };
        out.extend(next);
    }
    out
}

/// The ring's own frame: across, and up out of it. `down`: from the title's picture (0) to the camp (1).
fn frame(down: f32) -> (Vec3, Vec3, Vec3) {
    let ((a, la), (b, lb), k) = (BELOW_HIM, OVER_THE_DOOR, super::smooth(down));
    let (s, c) = (a + (b - a) * k).to_radians().sin_cos();
    let top = Vec3::new(0.0, c, -s);
    let along = Quat::from_axis_angle(top, (la + (lb - la) * k).to_radians()) * Vec3::X;
    (top, along, top.cross(along).normalize())
}

fn place(k: &Kept, turned: f32, down: f32) -> Vec3 {
    let (top, along, out) = frame(down);
    let (s, c) = ((k.along + turned) * TAU).sin_cos();
    (top * c + along * s) * (RADIUS * OUT + k.off.x) + out * k.off.y
}

/// A Z, drawn by somebody who has not heard many.
fn zed(p: &Paints) -> crate::meshkit::MeshData {
    let mut m = crate::meshkit::MeshData::new();
    let c = p.glow(0xCFE4FF, crate::scenery::kit::Glow::Steady);
    let v = |x: f32, y: f32| Vec3::new(x, y, 0.0);
    for (a, b) in [(v(-0.5, 0.5), v(0.5, 0.5)), (v(0.5, 0.5), v(-0.5, -0.5)), (v(-0.5, -0.5), v(0.5, -0.5))] {
        m.add_tube(&[a, b], &[0.105, 0.105], 6, Transform::IDENTITY, c);
    }
    for q in [v(-0.5, 0.5), v(0.5, 0.5), v(-0.5, -0.5), v(0.5, -0.5)] {
        m.add_ball(Vec3::splat(0.105), 6, 4, at(q), c);
    }
    m
}

/// Hang them up, once a camp.
pub fn hang(mut commands: Commands, mut yards: Query<(Entity, &mut Yard)>, save: Res<MetaSave>, assets: Option<Res<EnemyAssets>>, tins: Option<Res<Tins>>, mut meshes: ResMut<Assets<Mesh>>) {
    let (Some(assets), Some(tins)) = (assets, tins) else { return };
    for (yard, mut y) in &mut yards {
        if y.up() && !std::mem::replace(&mut y.ring, true) {
            hang_over(&mut commands, yard, &save, &assets, &tins, &mut meshes);
        }
    }
}

fn hang_over(commands: &mut Commands, yard: Entity, save: &MetaSave, assets: &EnemyAssets, tins: &Tins, meshes: &mut Assets<Mesh>) {
    let who = kept(save);
    if who.is_empty() {
        return;
    }
    let n = who.len() as f32;
    let mut dice = Dice::new(977);
    let z = meshes.add(crate::scenery::mesh(zed(&crate::scenery::paints(crate::content::planets::PlanetKind::Camp))));
    for (i, w) in who.iter().enumerate() {
        let rank = size_of(*w);
        let mesh = match w {
            Who::Enemy(k) => assets.coarse_meshes.get(k).or(assets.meshes.get(k)).cloned(),
            Who::Boss(k) => assets.boss_meshes.get(k).cloned(),
        };
        let Some(mesh) = mesh else { continue };
        let kept = Kept {
            along: (i as f32 + dice.range(-0.18, 0.18)) / n,
            off: if rank == 2 { Vec2::ZERO } else { Vec2::new(dice.range(-0.9, 0.9), dice.range(-0.55, 0.55)) },
            axis: dice.dir(),
            spin: dice.range(0.10, 0.34) * if dice.unit() < 0.5 { -1.0 } else { 1.0 },
            // (a body is about one and a quarter tall)
            size: TALL[rank] / 1.25,
            sleeps: rank == 2,
        };
        let sleeps = kept.sleeps;
        let e = commands
            .spawn((kept, Mesh3d(mesh), MeshMaterial3d(assets.horde_mat.clone()), horde::dead_tag(i as u32 * 97 + 13), Transform::from_scale(Vec3::ZERO), NotShadowCaster, NotShadowReceiver, ChildOf(yard)))
            .id();
        if sleeps {
            for k in 0..3 {
                commands.spawn((Snore { of: e, late: k as f32 / 3.0 }, Mesh3d(z.clone()), MeshMaterial3d(tins.made.clone()), Transform::from_scale(Vec3::ZERO), NotShadowCaster, NotShadowReceiver, ChildOf(yard)));
            }
        }
    }
    info!("CAMP: {} of them go round overhead", who.len());
}

#[allow(clippy::type_complexity)]
pub fn turn(
    time: Res<Time<Real>>,
    mut since: Local<f32>,
    mut all: Query<(&Kept, &mut Transform)>,
    mut z: Query<(&Snore, &mut Transform), Without<Kept>>,
    eye: crate::title::Looker,
    (flight, pictured): (Option<Res<crate::title::Flight>>, Query<(), With<Pictured>>),
) {
    if all.is_empty() {
        *since = 0.0;
        return;
    }
    let t = time.elapsed_secs();
    *since += time.delta_secs().min(0.1);
    // (they were there before he looked up: not a one of them pops)
    let here = (*since / 0.8).clamp(0.0, 1.0);
    let turned = t / ROUND;
    let down = flight.filter(|_| !pictured.is_empty()).map_or(1.0, |f| f.far());
    for (k, mut tf) in &mut all {
        let at = place(k, turned, down);
        let rot = if k.sleeps {
            // on his back, his feet to where he is going, and he turns over about once a night
            let up = at.normalize();
            let on = place(k, turned + 0.01, down) - at;
            crate::sphere::frame_quat(up, on) * Quat::from_rotation_x(-PI * 0.42) * Quat::from_rotation_z(0.10 * (t * 0.21 + k.along * 9.0).sin())
        } else {
            Quat::from_axis_angle(k.axis, t * k.spin + k.along * 40.0) * Quat::from_axis_angle(k.axis.any_orthonormal_vector(), k.along * 25.0)
        };
        let breath = if k.sleeps { 1.0 + 0.022 * (t * 1.15 + k.along * 7.0).sin() } else { 1.0 };
        *tf = Transform::from_translation(at).with_rotation(rot).with_scale(Vec3::splat(k.size * breath * here));
    }
    let Some(eye) = eye.eye() else { return };
    let eye = eye.compute_transform();
    for (s, mut tf) in &mut z {
        let Ok((k, him)) = all.get(s.of) else { continue };
        let a = (t / 4.6 + s.late + k.along * 3.0).fract();
        let up = him.translation.normalize_or(Vec3::Y);
        let side = up.cross(eye.forward().as_vec3()).normalize_or(Vec3::X);
        // (they come out small, get larger as they get away, and are gone)
        let size = 0.62 * super::smooth(a * 3.0) * (1.0 - super::smooth((a - 0.72) / 0.28)) * (0.55 + 0.6 * a);
        let at = him.translation + up * (k.size * 0.55 + 2.0 * a) + side * (0.35 + 0.55 * a + 0.16 * (a * 9.0).sin());
        *tf = Transform::from_translation(at).with_rotation(eye.rotation * Quat::from_rotation_z(0.25 * (a * 5.0 + s.late * 6.0).sin())).with_scale(Vec3::splat(size * here));
    }
}

pub fn self_check() -> Result<(), String> {
    use crate::met::Score;
    // whoever he has bonked hangs there, once, and nobody else; and the big ones do not hang together
    let mut save = MetaSave::default();
    if !kept(&save).is_empty() {
        return Err("the camp's ring: somebody hangs there whom he has never met".into());
    }
    for w in Who::all() {
        save.met.insert(w, Score { bonked: 1, ..default() });
    }
    let all = kept(&save);
    let mut names: Vec<String> = all.iter().map(|w| String::from(*w)).collect();
    names.sort();
    names.dedup();
    if names.len() != Who::all().count() || all.len() != names.len() {
        return Err(format!("the camp's ring holds {} of {}", names.len(), Who::all().count()));
    }
    let big: Vec<usize> = all.iter().enumerate().filter(|(_, w)| size_of(**w) == 2).map(|(i, _)| i).collect();
    if big.windows(2).any(|w| w[1] - w[0] < 3) {
        return Err(format!("the camp's ring: the big ones lie on each other ({big:?})"));
    }
    // and nobody scrapes over the mast
    let at = |i: usize, off: f32| Kept { along: i as f32 / 240.0, off: Vec2::new(off, 0.0), axis: Vec3::Y, spin: 0.0, size: 1.0, sleeps: false };
    let low = (0..240).map(|i| place(&at(i, -0.9), 0.0, 1.0).length()).fold(f32::MAX, f32::min);
    if low < RADIUS + 5.0 {
        return Err(format!("the camp's ring goes by {:.1} m over the ground", low - RADIUS));
    }
    // from the title down to behind his back nobody of them ever comes between him and the lens, however
    // the moon is turned, nor so near to the lens that he fills it
    let camp = crate::planet::CurrentPlanet::from_kind(crate::content::planets::PlanetKind::Camp);
    let b = crate::title::flight::View::from_behind(&camp);
    for swing in [-30.0f32, 0.0, 30.0] {
        let a = crate::title::view_from_the_stars(&camp, swing.to_radians());
        for step in 0..=50 {
            let s = step as f32 / 50.0;
            let v = crate::title::flight::between(&a, &b, s);
            let seen = |p: Vec3| {
                let q = v.turn.inverse() * (p - v.eye);
                (q.truncate() / -q.z, -q.z)
            };
            let (him, his) = seen(v.him);
            for i in 0..240 {
                let p = place(&at(i, 0.0), 0.0, s);
                if p.distance(v.eye) < 3.0 * TALL[2] {
                    return Err(format!("the camp's ring: from {swing} at {s:.2} the lens goes through somebody"));
                }
                let (one, far) = seen(p);
                let apart = one.distance(him) - 0.62 * v.size / his - 0.5 * TALL[2] / far;
                if far > 0.0 && far < his && apart < 0.0 {
                    return Err(format!("the camp's ring: from {swing} at {s:.2} somebody sleeps in front of him"));
                }
            }
        }
    }
    Ok(())
}
