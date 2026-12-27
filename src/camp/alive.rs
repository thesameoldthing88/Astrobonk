//! What moves at the camp by itself, or because somebody has touched it. (Presentation: it reads what
//! has happened, [`Stirred`], and nothing reads it.)

use super::house::{Does, Pictured, Stand, Thing, Yard, LANTERN, PICTURE};
use super::{looks, mast, Stirred};
use crate::bits::Bits;
use crate::messages::{Sfx, SfxAt};
use crate::milo::Milo;
use crate::player::{LocalPlayer, Player, PlayerRig};
use crate::run::RunState;
use crate::turtle::TankCam;
use crate::ui::kit::Feel;
use bevy::camera::primitives::Aabb;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use std::f32::consts::TAU;

/// How far the lantern on the post is alight at a time, of the camp's clock: it works sometimes. It
/// goes out for a while, thinks about it, and comes on again at the second try. (Never faster than
/// the eye is to be asked to follow: `tools/dev/flashes.py`.)
pub fn works(t: f32) -> f32 {
    let t = t.rem_euclid(23.0);
    let ramp = |a: f32, b: f32| ((t - a) / (b - a)).clamp(0.0, 1.0);
    let on = |from: f32, till: f32| ramp(from, from + 0.12) * (1.0 - ramp(till, till + 0.35));
    // (long, a hiccup, long; a try that comes to nothing; and there it is again)
    (on(0.0, 7.4) + on(8.3, 14.2) + 0.45 * on(17.0, 17.3) + on(18.1, 23.0 - 0.36)).min(1.0)
}

#[derive(SystemParam)]
pub struct About<'w, 's> {
    time: Res<'w, Time<Real>>,
    stirred: Res<'w, Stirred>,
    feel: Option<Res<'w, Feel>>,
    cam: Option<Res<'w, TankCam>>,
    me: Query<'w, 's, (&'static Transform, &'static Player), (With<LocalPlayer>, Without<Does>, Without<Stand>)>,
}

/// What comes off his knees when he dusts them, a small cloud to a pat. (He has been sitting there for
/// some time.)
pub fn knees(him: Query<(Entity, &Milo, &Transform, &Player), With<LocalPlayer>>, mut done: Local<usize>, bits: Option<ResMut<Bits>>, mut sfx: MessageWriter<SfxAt>) {
    let (Ok((who, milo, tf, p)), Some(mut bits)) = (him.single(), bits) else { return };
    let pats = milo.pats();
    if pats > *done {
        let (up, fwd) = (p.dir, p.facing);
        let side = fwd.cross(up) * if pats % 2 == 1 { 1.0 } else { -1.0 };
        let knee = tf.translation - up * 0.42 + fwd * 0.22 + side * 0.16;
        for (out, size) in [(1.7, 0.27), (0.9, 0.18)] {
            bits.puff(knee, up, side * out + fwd * 0.5 + up * 0.35, size, 0.62);
        }
        sfx.write(SfxAt { db: -5.0, pitch: 6.0, ..SfxAt::of(who, Sfx::Step, knee) });
    }
    *done = pats;
}

/// Every part of it, every frame.
#[allow(clippy::type_complexity)]
pub fn move_things(
    about: About,
    mut wind: Local<(f32, f32)>,
    yards: Query<&Yard>,
    stands: Query<(&Stand, &GlobalTransform), Without<Does>>,
    mut parts: Query<(&Does, &ChildOf, &mut Transform, &mut Visibility, Option<&mut PointLight>, Option<&mut SpotLight>), Without<Stand>>,
) {
    let t = about.time.elapsed_secs();
    let dt = about.time.delta_secs().min(0.1);
    let calm = about.feel.as_ref().is_some_and(|f| !f.flash);
    let Some(house) = yards.iter().next().map(|y| &y.house) else { return };
    // there is no wind here. It has not been told
    let near = stands.iter().find(|(s, _)| s.what == Thing::Windmill).map_or(0.0, |(_, at)| {
        about.me.iter().map(|(tf, p)| (1.0 - tf.translation.distance(at.translation()) / 3.2).max(0.0) * p.vel_t.length() * 1.4).fold(0.0, f32::max)
    });
    wind.0 += (0.7 + near - wind.0) * (1.0 - (-dt * if near > wind.0 { 3.0 } else { 0.45 }).exp());
    wind.1 = (wind.1 + wind.0 * dt) % TAU;
    // (once there are other lights somebody has seen to that one too)
    let lantern = if house.pieces() >= 1 || calm { 1.0 } else { works(t) };
    let on = about.cam.as_ref().map_or(0.0, |c| c.power * (1.0 - 0.55 * c.lost));
    for (does, up, mut tf, mut vis, lamp, spot) in &mut parts {
        match *does {
            Does::Spins => tf.rotation = Quat::from_rotation_z(wind.1),
            Does::Mast { held, nth } => {
                let a = mast::rings(about.stirred.mast, nth);
                let q = Quat::from_rotation_z(a) * Quat::from_rotation_x(a * 0.6);
                let pivot = Vec3::Y * held;
                *tf = Transform::from_translation(pivot - q * pivot).with_rotation(q);
            }
            Does::Flag => {
                let a = 0.10 * (t * 0.31).sin() + 0.05 * (t * 0.83).sin() + 2.2 * mast::rings(about.stirred.mast, 1);
                tf.rotation = Quat::from_rotation_y(a - 0.55);
            }
            Does::Lantern(burning) => {
                vis.set_if_neq(if burning == (lantern > 0.5) { Visibility::Inherited } else { Visibility::Hidden });
            }
            Does::Hangs(own) => tf.rotation = Quat::from_rotation_x(0.05 * (t * 0.7 + own * 2.1).sin()) * Quat::from_rotation_z(0.03 * (t * 0.53 + own).sin()),
            Does::Dummy => {
                let (since, way, force) = about.stirred.dummy;
                let a = force * (-since * 2.3).exp() * (since * 11.0).cos() * if since > 3.0 { 0.0 } else { 1.0 };
                // (about its foot, away from where the blow came from)
                let own = stands.get(up.parent()).map_or(Quat::IDENTITY, |(s, _)| s.home.rotation);
                let axis = (own.inverse() * Vec3::Y.cross(way)).normalize_or(Vec3::X);
                tf.rotation = Quat::from_axis_angle(axis, a) * Quat::from_rotation_z(0.05);
            }
            // (it sways with what it hangs on)
            Does::Beam(aim, _) => {
                let a = 0.5 * mast::rings(about.stirred.mast, 4);
                tf.rotation = aim * Quat::from_rotation_y(a) * Quat::from_rotation_x(a * 0.6);
            }
            Does::LanternLight | Does::SetLight | Does::Light(_) | Does::Glass => {}
        }
        if lamp.is_none() && spot.is_none() {
            continue;
        }
        // (what is not there yet, or not all of it, gives as much less light)
        let there = stands.get(up.parent()).map_or(1.0, |(_, at)| at.scale().x.clamp(0.0, 1.0));
        let lumens = there * match *does {
            Does::LanternLight => crate::sets::lumens(LANTERN, 2.0) * lantern,
            Does::SetLight => crate::sets::lumens(PICTURE, 1.9) * on,
            Does::Light(lumens) | Does::Beam(_, lumens) => lumens,
            _ => 0.0,
        };
        let old = lamp.as_ref().map(|l| l.intensity).or(spot.as_ref().map(|l| l.intensity)).unwrap_or(0.0);
        if (old - lumens).abs() > 1.0 {
            if let Some(mut l) = lamp {
                l.intensity = lumens;
            }
            if let Some(mut l) = spot {
                l.intensity = lumens;
            }
        }
    }
}

/// Smoke off the wreck (until somebody has seen to it), steam off the kettle and the cups.
pub fn breathe(time: Res<Time>, run: Option<Res<RunState>>, bits: Option<ResMut<Bits>>, yards: Query<&Yard>, stands: Query<(&Stand, &GlobalTransform)>, mut due: Local<[f32; 3]>) {
    let (Some(mut bits), Some(run)) = (bits, run) else { return };
    if run.stage != crate::content::journey::CAMP {
        return;
    }
    let Some(house) = yards.iter().next().map(|y| &y.house) else { return };
    let dt = time.delta_secs();
    let mut every = |i: usize, secs: f32| {
        due[i] -= dt;
        if due[i] > 0.0 || dt <= 0.0 {
            return false;
        }
        due[i] = secs * (0.8 + 0.4 * rand::random::<f32>());
        true
    };
    if house.pieces() == 0 && every(0, 0.34) {
        // out of the top of it, where the parachute was
        let at = super::smokes_from();
        let up = at.normalize_or(Vec3::Y);
        let side = up.any_orthonormal_vector();
        let off = Quat::from_axis_angle(up, rand::random::<f32>() * TAU) * side;
        bits.smoke(at + off * 0.16, up, up * 1.15 + off * 0.18, 0.42 + 0.22 * rand::random::<f32>(), 3.4, Vec3::splat(0.115), Vec3::splat(0.205));
    }
    let steam = |bits: &mut Bits, at: Vec3, size: f32| {
        let up = at.normalize_or(Vec3::Y);
        bits.smoke(at, up, up * 0.42, size, 1.5, Vec3::new(0.62, 0.66, 0.78), Vec3::new(0.34, 0.36, 0.48));
    };
    if let Some((_, tf)) = stands.iter().find(|(s, _)| s.what == Thing::Kettle) {
        if every(1, 0.42) {
            steam(&mut bits, tf.transform_point(Quat::from_rotation_y((-28.0f32).to_radians()) * looks::SPOUT), 0.10);
        }
    }
    if let Some((_, tf)) = stands.iter().find(|(s, _)| s.what == Thing::Mugs) {
        if every(2, 0.7) {
            let x = if rand::random::<bool>() { Vec3::new(-0.11, 0.38, 0.03) } else { Vec3::new(0.12, 0.38, -0.04) };
            steam(&mut bits, tf.transform_point(x), 0.065);
        }
    }
}

/// Seconds: what is given to go by itself, how fast it folds up, and how fast it unfolds again; and what
/// is left standing of it (for he can still walk into it).
const PATIENCE: f32 = 0.30;
const DOWN: f32 = 0.16;
const UP: f32 = 0.40;
const STUMP: f32 = 0.16;
/// The lens has so much room round it (m), or whatever it is fills the picture; and so much from a card
/// on the washing line.
const ROOM: f32 = 2.2;
const CARD_ROOM: f32 = 1.8;

/// Whether a box is in the way of somebody who looks from here to there: `mid` and `half` are the box, and
/// everything is in the box's own frame.
fn hides(eye: Vec3, him: Vec3, mid: Vec3, half: Vec3) -> bool {
    let way = him - eye;
    let long = way.length();
    if long < 1.0 {
        return false;
    }
    // as good as in front of the glass?
    let nearest = eye.clamp(mid - half, mid + half) - eye;
    if nearest.length() < ROOM && nearest.dot(way) >= 0.0 {
        return true;
    }
    // between the two? (his own arm's length does not count: he may stand in front of it)
    let half = half + 0.15;
    let (mut from, mut till) = (0.0f32, 1.0 - 0.9 / long);
    for i in 0..3 {
        let (a, w) = (eye[i] - mid[i], way[i]);
        if w.abs() < 1e-5 {
            if a.abs() > half[i] {
                return false;
            }
            continue;
        }
        let (p, q) = ((-half[i] - a) / w, (half[i] - a) / w);
        (from, till) = (from.max(p.min(q)), till.min(p.max(q)));
    }
    from < till
}

/// Nothing tall gets to stand in front of the lens. What is built into the world ducks by itself
/// (`scenery::make_way`); this is the same, with the same patience, for what stands here on feet of
/// its own.
#[allow(clippy::type_complexity)]
pub fn make_way(
    time: Res<Time>,
    lens: Res<super::view::Lens>,
    cam: Query<&Transform, (With<PlayerRig>, Without<Stand>)>,
    me: Query<&Transform, (With<LocalPlayer>, Without<Stand>, Without<PlayerRig>)>,
    yards: Query<(), (With<Yard>, Without<Pictured>)>,
    mut stands: Query<(Entity, &Stand, &ChildOf, &Children, &mut Transform, &mut Visibility)>,
    boxes: Query<(&Aabb, &Transform), (Without<Stand>, Without<LocalPlayer>, Without<PlayerRig>)>,
    mut ducks: Local<Vec<(Entity, f32, f32)>>,
) {
    let (Ok(cam), Ok(me)) = (cam.single(), me.single()) else { return };
    let him = me.translation + me.translation.normalize_or(Vec3::Y) * 0.7;
    // (over his shoulder, or bent over a picture, the lens knows where it is going)
    let looks = lens.over <= 0.0 && lens.line <= 0.0;
    let dt = time.delta_secs().min(0.1);
    ducks.retain(|d| stands.contains(d.0));
    for (e, stand, up, kids, mut tf, mut vis) in &mut stands {
        if !yards.contains(up.parent()) {
            continue;
        }
        if matches!(stand.what, Thing::Card(_) | Thing::Sock) {
            let gone = looks && stand.home.translation.distance(cam.translation) < CARD_ROOM;
            vis.set_if_neq(if gone { Visibility::Hidden } else { Visibility::Inherited });
        }
        if !matches!(stand.what, Thing::Shelf | Thing::Awning | Thing::Set | Thing::Dummy) {
            continue;
        }
        let bad = looks
            && kids.iter().any(|k| {
                boxes.get(k).is_ok_and(|(b, own)| {
                    let into = (stand.home.to_matrix() * own.to_matrix()).inverse();
                    hides(into.transform_point3(cam.translation), into.transform_point3(him), b.center.into(), b.half_extents.into())
                })
            });
        let nth = match ducks.iter().position(|d| d.0 == e) {
            Some(n) => n,
            None if bad => {
                ducks.push((e, 0.0, 1.0));
                ducks.len() - 1
            }
            None => continue,
        };
        let (_, since, left) = &mut ducks[nth];
        *since = if bad { since.max(0.0) + dt } else { since.min(0.0) - dt };
        if *since > if *left < 1.0 { 0.0 } else { PATIENCE } {
            *left = (*left - dt / DOWN).max(0.0);
        } else if *since < -PATIENCE {
            *left = (*left + dt / UP).min(1.0);
        }
        let k = STUMP + (1.0 - STUMP) * *left * *left * (3.0 - 2.0 * *left);
        tf.set_if_neq(stand.grown(k));
        if *left >= 1.0 && *since < 0.0 {
            ducks.swap_remove(nth);
        }
    }
}

pub fn self_check() -> Result<(), String> {
    // a shelf between the lens and him, behind the lens, behind him, beside the two, and in front of the glass
    let (eye, him) = (Vec3::new(0.0, 3.0, 8.0), Vec3::new(0.0, 1.0, 0.0));
    let half = Vec3::new(0.8, 0.9, 0.3);
    for (mid, want) in [
        (Vec3::new(0.0, 1.6, 4.0), true),
        (Vec3::new(0.0, 0.9, 11.0), false),
        (Vec3::new(0.0, 0.9, -1.2), false),
        (Vec3::new(3.0, 0.9, 4.0), false),
        (Vec3::new(1.4, 2.6, 6.8), true),
        (Vec3::new(1.4, 2.6, 9.9), false),
    ] {
        if hides(eye, him, mid, half) != want {
            return Err(format!("the camp: something at {mid} is in the way of the lens: {}", !want));
        }
    }
    // the lantern: something of a night in which it is on, something in which it is not, and never
    // three changes in a second
    let (mut lit, mut was, mut turns) = (0, works(0.0) > 0.5, Vec::new());
    for i in 0..2300 {
        let t = i as f32 * 0.01;
        let now = works(t) > 0.5;
        lit += now as u32;
        if now != was {
            turns.push(t);
            was = now;
        }
    }
    if !(1000..2000).contains(&lit) {
        return Err(format!("the lantern at the camp burns {lit} of 2300 moments"));
    }
    if turns.windows(3).any(|w| w[2] - w[0] < 1.0) {
        return Err(format!("the lantern at the camp blinks: {turns:.1?}"));
    }
    Ok(())
}
