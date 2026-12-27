//! WHERE ONE LOOKS FROM. Everywhere else the lens hangs behind him and above, where whoever has to
//! fight wants it. Here nobody has to see what comes from behind: it is lower and nearer, so that
//! there is a sky; it does not go through a house; and at two moments it goes where somebody goes
//! who would like to see that properly: to the kitchen window, and down into the grass.
//!
//! It never cuts and never snaps. The chase camera (`player::camera_rig`) goes on working underneath
//! all the time, and what this puts over it is weighed in and out.

use super::evening::{self as ev, smooth, Act, Evening};
use super::{place, spot};
use crate::config::CAM_FOV_DEG;
use crate::planet::CurrentPlanet;
use crate::player::{CamRig, LocalPlayer, Player, PlayerId, PlayerRig};
use crate::run::RunState;
use crate::sphere;
use bevy::prelude::*;

/// How high over the level it looks when he lands, and how far off it hangs.
const PITCH: f32 = 0.27;
const BOOM: f32 = 5.4;

pub fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        looks
            .after(crate::player::camera_rig)
            .before(crate::photo::Posing)
            // (or the glass is as wide as elsewhere in every frame in which that comes first)
            .before(bevy::camera::CameraUpdateSystems)
            .before(bevy::transform::TransformSystems::Propagate)
            .run_if(resource_exists::<CurrentPlanet>.and(super::at_home)),
    );
}

/// From here to there, that way up, and how wide (degrees from top to bottom).
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: Vec3,
    pub at: Vec3,
    pub up: Vec3,
    pub fov: f32,
}

impl View {
    pub fn mix(self, o: View, k: f32) -> View {
        // (round the outside of the world and not through it)
        let high = self.eye.length() + (o.eye.length() - self.eye.length()) * k;
        let way = self.eye.normalize_or(Vec3::Y).slerp(o.eye.normalize_or(Vec3::Y), k);
        View { eye: way * high, at: self.at.lerp(o.at, k), up: self.up.lerp(o.up, k).normalize_or(o.up), fov: self.fov + (o.fov - self.fov) * k }
    }

    /// Through these, one after the other, each with the second one is there. It comes to rest at
    /// every one of them, and has nowhere to hurry to.
    fn along(keys: &[(f32, View)], t: f32) -> View {
        let n = keys.len();
        let i = keys.iter().rposition(|k| k.0 <= t).unwrap_or(0).min(n - 1);
        let Some(next) = keys.get(i + 1) else { return keys[i].1 };
        keys[i].1.mix(next.1, smooth(keys[i].0, next.0, t))
    }
}

/// Before the door, in its frame. (`up` is the house's, and not that of wherever the lens is: a wall
/// that leans is a wall that falls.)
fn at_house(planet: &CurrentPlanet, eye: Vec3, at: Vec3, fov: f32) -> View {
    let foot = super::look::frame(planet, spot(0.0, 0.0), crate::door::front(planet.kind));
    View { eye: foot.transform_point(eye), at: foot.transform_point(at), up: foot.rotation * Vec3::Y, fov }
}

/// At the kitchen window, so many seconds after he has put his hand on the sill.
pub fn window(planet: &CurrentPlanet, t: f32) -> View {
    let w = place::WINDOW;
    let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    let keys = [
        // over his shoulder: what is there to see?
        (0.0, at_house(planet, v(w.x + 1.55, 1.80, 2.75), v(w.x - 0.05, 1.24, -0.6), 48.0)),
        (0.9, at_house(planet, v(w.x + 1.30, 1.70, 2.20), v(w.x - 0.05, 1.24, -0.8), 46.0)),
        // past his helmet: she has her back to us
        (3.2, at_house(planet, v(w.x + 0.70, 1.56, 1.42), v(w.x - 0.10, 1.13, -1.9), 44.0)),
        (ev::TUESDAY + 1.0, at_house(planet, v(w.x + 0.60, 1.50, 1.08), v(w.x - 0.12, 1.10, -1.9), 40.0)),
        // and nearer as she turns, till one sees what is in her glasses
        (ev::TURNS.1 + 0.2, at_house(planet, v(w.x + 0.42, 1.40, 0.56), v(w.x - 0.17, 1.14, -1.8), 34.0)),
        (ev::EARLY + 2.4, at_house(planet, v(w.x + 0.30, 1.35, 0.20), v(w.x - 0.18, 1.14, -1.8), 29.0)),
        // then there is a window with somebody in it, and somebody before it
        (ev::SASH.1 + 0.3, at_house(planet, v(w.x + 1.70, 1.46, 2.05), v(w.x - 0.24, 1.20, -0.1), 45.0)),
        (ev::FREE, at_house(planet, v(w.x + 1.95, 1.54, 2.45), v(w.x - 0.26, 1.20, 0.0), 46.0)),
    ];
    View::along(&keys, t)
}

/// In the grass, in the frame of whoever lay down first: to his right, up, and ahead of him. It
/// stays on his right hand side, so that he is on the left of the picture to the end, and whoever
/// comes is on the right.
pub fn grass(planet: &CurrentPlanet, e: &Evening, t: f32) -> Option<View> {
    let (dir, looks) = e.bed?;
    let r = planet.radius;
    let right = looks.cross(dir).normalize_or(Vec3::X);
    let place = |x: f32, y: f32, z: f32| {
        let way = right * x + looks * z;
        let d = sphere::offset_dir(dir, way.normalize_or(looks), way.length(), r);
        // (over the grass that is there)
        d * (planet.surface(d) + y)
    };
    let view = |eye: (f32, f32, f32), at: (f32, f32, f32), fov: f32| View { eye: place(eye.0, eye.1, eye.2), at: place(at.0, at.1, at.2), up: dir, fov };
    let keys = [
        // it lies down with him: over his shoulder, at the height of his eyes
        (0.0, view((1.10, 1.05, -1.75), (0.0, 0.42, 1.9), 48.0)),
        (3.0, view((0.86, 0.52, -1.05), (0.10, 0.36, 2.4), 46.0)),
        (12.5, view((0.98, 0.44, -0.72), (0.16, 0.34, 2.1), 42.0)),
        // and slowly round, until there are two of them
        (30.0, view((1.95, 0.40, 0.02), (0.0, 0.34, 1.35), 40.0)),
        (ev::STANDS, view((2.25, 0.40, 0.70), (0.0, 0.32, 0.78), 38.0)),
        // (and once there are, far enough round that one can see his face)
        (ev::LOOKS, view((1.98, 0.40, 1.12), (0.0, 0.33, 0.78), 36.0)),
        (ev::BONK, view((1.66, 0.38, 1.34), (0.0, 0.34, 0.74), 34.0)),
    ];
    Some(View::along(&keys, t))
}

/// How far off (m) it is when it lets go of the garden: as large as a coin on the glass.
const AWAY: f32 = 430.0;

/// Up from there: the two of them, the hill, the house with its light, and all of it, till it is a
/// green dot. One movement, which only gets faster: every second it is as many times further off.
pub fn leaves(planet: &CurrentPlanet, e: &Evening, t: f32) -> Option<View> {
    let last = grass(planet, e, ev::BONK)?;
    let (dir, looks) = e.bed?;
    let right = looks.cross(dir).normalize_or(Vec3::X);
    let mid = sphere::offset_dir(dir, looks, 0.7, planet.radius);
    let foot = mid * planet.surface(mid);
    let (from, to) = (ev::RISE.0 - 0.5, ev::OVER);
    let x = ((t - from) / (to - from)).clamp(0.0, 1.0);
    // (it takes its time to get going, and does not stop at the end)
    let k = x * x * (1.6 - 0.6 * x);
    let far = 2.6 * (AWAY / 2.6).powf(k);
    let up = 0.42 + 0.36 * smooth(0.0, 0.7, x);
    let eye = foot + (mid * up.sin() + right * up.cos()) * far;
    let at = foot * (1.0 - smooth(10.0, 90.0, far));
    let v = View { eye, at, up: mid, fov: 38.0 };
    Some(last.mix(v, smooth(0.0, 0.22, x)))
}

/// How much of the way from his head to where the lens would like to be is free: it does not hang in
/// a wall, and not in a tree.
fn free(planet: &CurrentPlanet, from: Vec3, eye: Vec3) -> f32 {
    let foot = super::look::frame(planet, spot(0.0, 0.0), crate::door::front(planet.kind)).to_matrix().inverse();
    let in_house = |p: Vec3| {
        let q = foot.transform_point3(p);
        const NEAR: f32 = 0.45;
        (place::LEFT - NEAR..place::RIGHT + NEAR).contains(&q.x) && (place::BACK - NEAR..place::FRONT + NEAR).contains(&q.z) && q.y < place::RIDGE + 0.2
    };
    // (whoever stands at the wall has it at his back: what counts is where one gets into it)
    let mut was_in = in_house(from);
    for i in 1..=24 {
        let k = i as f32 / 24.0;
        let now = in_house(from.lerp(eye, k));
        if now && !was_in {
            return ((i - 1) as f32 / 24.0).max(0.12);
        }
        was_in = now;
    }
    1.0
}

/// What this machine's lens was last at, and what of it is weighed in.
#[derive(Default)]
struct Held {
    run: Option<u64>,
    /// 0 behind him .. 1 where one ought to be, and that place.
    much: f32,
    from: Option<View>,
    boom: f32,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn looks(
    time: Res<Time>,
    run: Res<RunState>,
    planet: Res<CurrentPlanet>,
    mut rig: ResMut<CamRig>,
    names: super::Names,
    me: Query<(&Player, &PlayerId), With<LocalPlayer>>,
    mut cam: Query<(&mut Transform, &mut Projection), With<PlayerRig>>,
    mut held: Local<Held>,
) {
    let (Ok((p, id)), Ok((mut tf, mut proj))) = (me.single(), cam.single_mut()) else { return };
    let id = PlayerId(names.of(id, true));
    let dt = time.delta_secs().min(0.1);
    if held.run != Some(run.run_seed) {
        *held = Held { run: Some(run.run_seed), boom: 1.0, ..default() };
        // he lands, and there is a house, and a sky over it
        rig.pitch = PITCH;
    }
    rig.pitch = rig.pitch.clamp(0.12, 0.85);
    let e = &run.evening;
    // ---- behind him, lower than elsewhere
    let up = rig.focus.normalize_or(p.dir);
    let fwd = (rig.forward - up * rig.forward.dot(up)).normalize_or(p.facing);
    let head = rig.focus + up * 0.55;
    let want = rig.focus - fwd * (BOOM * rig.pitch.cos()) + up * (BOOM * rig.pitch.sin() + 0.75);
    let open = free(&planet, head, want);
    held.boom += (open - held.boom) * (1.0 - (-dt * if open < held.boom { 14.0 } else { 2.2 }).exp());
    let mut eye = head.lerp(want, held.boom);
    // (where there is no room behind him it looks over his head)
    eye += up * 0.9 * (1.0 - held.boom);
    let low = planet.surface(eye.normalize_or(up)) + 0.45;
    if eye.length() < low {
        eye = eye.normalize_or(up) * low;
    }
    let chase = View { eye, at: head + up * 0.35 + fwd * 3.2, up, fov: CAM_FOV_DEG };

    // ---- or where one ought to be
    let there = match e.act {
        Act::Window if e.is_there(id.0) => Some(window(&planet, e.t)),
        // (everybody sees the end of it from the same place, wherever he is)
        Act::Lies if e.is_there(id.0) || e.t > ev::STANDS - 2.0 => grass(&planet, e, e.t),
        Act::Dark | Act::Over => leaves(&planet, e, if e.act == Act::Over { ev::OVER } else { e.t }),
        _ => None,
    };
    if let Some(v) = there {
        held.from = Some(v);
    }
    let long = if e.act == Act::Lies { 2.6 } else { 1.5 };
    held.much = (held.much + if there.is_some() { dt / long } else { -dt / 1.8 }).clamp(0.0, 1.0);
    if e.act >= Act::Dark {
        held.much = 1.0;
    }
    let v = match held.from {
        Some(at) if held.much > 0.0 => chase.mix(at, smooth(0.0, 1.0, held.much)),
        _ => chase,
    };
    if held.much <= 0.0 {
        held.from = None;
    }
    tf.translation = v.eye;
    if (v.at - v.eye).length_squared() > 1e-4 {
        tf.look_at(v.at, v.up);
    }
    if let Projection::Perspective(pp) = &mut *proj {
        pp.fov = v.fov.to_radians();
    }
}

/// It never goes into the ground, and never through the wall.
pub fn self_check() -> Result<(), String> {
    for (a, b) in [(0.0, 1.0), (1.0, 0.3)] {
        let v = |x: f32| View { eye: Vec3::new(x, 25.0, 0.0), at: Vec3::Y * 24.0, up: Vec3::Y, fov: 40.0 };
        let m = v(a).mix(v(b), 0.5).eye;
        if (m.x - (a + b) * 0.5).abs() > 0.1 {
            return Err(format!("the garden's lens goes from {a} to {b} by way of {m}"));
        }
    }
    Ok(())
}
