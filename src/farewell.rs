//! The last picture of a run, and how the camera gets to it.
//!
//! When the last astronaut goes down, Milo is given what he has been giving everybody else: one
//! good bonk, over the horizon, a twinkle. The camera lets him go, leaves the ground, and keeps
//! going until the whole little world is in the frame with the ring he made round it. Then he
//! drifts in, turning slowly: one more thing in orbit. A run that was won ends on the ground
//! instead, low, with Milo under the arch of everything he sent up there. The results are
//! written over the picture.
//!
//! Presentation only, never in headless: the run is over before any of it starts, and nothing
//! here is read by the simulation. The place itself (`planet::Keepsake`) outlives the run for it.

use crate::bits::{self, Bit, Bits, Blow, Shape, GOLD, WHITE_HOT};
use crate::config::*;
use crate::daynight::{Sun, SunDisc, SunLight};
use crate::milo::{self, Drive, Face, Milo, Puppet};
use crate::orbit::{self, Orbit};
use crate::planet::{CurrentPlanet, Keepsake, PropColliders, StageScoped};
use crate::player::{LocalPlayer, Player, PlayerRig};
use crate::run::{PlayerState, RunPhase, RunResult, RunState};
use crate::sphere;
use crate::AppState;
use bevy::prelude::*;
use rand::Rng;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shot {
    /// The whole world from outside, and him drifting past it.
    Bonked,
    /// From the ground, with him in front of the ring.
    Won,
}

/// A place for the camera: where, which way, and how wide.
#[derive(Clone, Copy)]
struct Pose {
    eye: Vec3,
    turn: Quat,
    fov: f32,
}

struct Take {
    shot: Shot,
    age: f32,
    from: Option<Pose>,
    to: Pose,
    milo: Entity,
    /// Where he stood, and the way he was knocked.
    stand: Transform,
    way: Vec3,
    tint: Vec3,
    /// Where the sun stood, how bright; and where it should stand for the picture.
    sun: Vec3,
    lux: f32,
    key: Vec3,
    /// What has already happened: struck, left, twinkled.
    beats: u8,
}

#[derive(Resource, Default)]
pub struct Farewell(Option<Take>);

impl Farewell {
    /// Which end of the screen a page can have without standing in front of him or of the world
    /// he is leaving: the foot of it when he goes, the sky when he has won and stands under his
    /// ring. None: no picture.
    pub fn room(&self) -> Option<JustifyContent> {
        self.0.as_ref().map(|t| if t.shot == Shot::Won { JustifyContent::FlexStart } else { JustifyContent::FlexEnd })
    }
}

/// Run-condition: there is a last picture on screen.
pub fn rolling(f: Res<Farewell>) -> bool {
    f.0.is_some()
}

/// Seconds: he is struck and holds; he goes; the camera lets go of the ground; it arrives; and
/// he drifts in.
pub const HOLD: f32 = 0.17;
const RISE: (f32, f32) = (0.62, 3.25);
const DRIFT: (f32, f32) = (2.15, 5.2);

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

/// A camera turned so that `at` (a direction) lands on `ndc` in a frame this wide.
fn framed(at: Vec3, up: Vec3, ndc: Vec2, fov: f32, aspect: f32) -> Quat {
    let base = Transform::IDENTITY.looking_to(at, up).rotation;
    base * Quat::from_rotation_arc(ray(ndc, fov, aspect), Vec3::NEG_Z)
}

/// The way through a point of the frame, in the camera's own space.
fn ray(ndc: Vec2, fov: f32, aspect: f32) -> Vec3 {
    let h = (fov * 0.5).tan();
    Vec3::new(ndc.x * h * aspect, ndc.y * h, -1.0).normalize()
}

/// The whole world with its ring round its neck, looked in the face; and the way to the sun that
/// suits it, over the photographer's left shoulder.
fn from_outside(planet: &CurrentPlanet, aspect: f32) -> (Pose, Vec3) {
    let (face, brow) = planet.terrain.relief.face;
    let right = brow.cross(face);
    // not quite square on, and its head a little on one side: nothing up here is level
    let d = (face + right * 0.16).normalize();
    let north = Quat::from_axis_angle(d, -0.13) * brow;
    let fov = 0.98;
    let key = (face * 0.62 + brow * 0.52 - right * 0.58).normalize();
    (Pose { eye: d * planet.radius * 4.1, turn: framed(-d, north, Vec2::new(0.13, 0.30), fov, aspect), fov }, key)
}

/// Somewhere flat, sunlit and clear, off to one side of the ring, from which it is an arch.
/// Returns where he stands (facing the lens) and where the lens is.
fn under_the_arch(orbit: &Orbit, sun: &Sun, planet: &CurrentPlanet, props: &PropColliders, aspect: f32) -> (Transform, Pose) {
    let axis = orbit.axis();
    let u = axis.any_orthonormal_vector();
    let v = axis.cross(u);
    let clear = |d: Vec3, room: f32| props.0.iter().all(|c| sphere::arc_dist(c.dir, d, planet.radius) > c.radius + room);
    let mut best = (f32::MIN, Vec3::Y, Vec3::X);
    for side in [-1.0f32, 1.0] {
        for i in 0..120 {
            let a = i as f32 / 120.0 * TAU;
            for lat in [0.40f32, 0.47] {
                let d = ((u * a.cos() + v * a.sin()) * lat.cos() + axis * lat.sin() * side).normalize();
                // toward the ring's plane, over the ground
                let look = (-axis * side - d * (-axis * side).dot(d)).normalize_or(sphere::tangent_frame(d).0);
                let lens = sphere::offset_dir(d, -look, 3.4, planet.radius);
                let h = planet.surface(d);
                let rough: f32 = (0..8)
                    .map(|k| Quat::from_axis_angle(d, k as f32 / 8.0 * TAU) * look)
                    .map(|w| (planet.surface(sphere::offset_dir(d, w, 5.0, planet.radius)) - h).abs())
                    .sum();
                let high = d.dot(sun.toward);
                let lit = if sun.locked() { 0.0 } else { -((high - 0.45).abs() * 2.0) - (look.dot(sun.toward) + 0.35).max(0.0) };
                let score = lit * 2.0 - rough * 0.5 - if clear(d, 2.6) && clear(lens, 2.0) { 0.0 } else { 8.0 };
                if score > best.0 {
                    best = (score, d, look);
                }
            }
        }
    }
    let (_, d, look) = best;
    let spot = planet.surface_point(d) + d * PLAYER_HEIGHT * 0.5;
    let right = look.cross(d);
    let lens = sphere::offset_dir(d, (-look + right * 0.24).normalize(), 3.35, planet.radius);
    let eye = planet.surface_point(lens) + lens * 0.55;
    let fov = 1.12;
    let turn = framed((spot - eye).normalize_or(look), d, Vec2::new(-0.03, -0.36), fov, aspect);
    // he looks at whoever is holding the camera
    let toward = (eye - spot).normalize_or(-look);
    (Transform::from_translation(spot).with_rotation(sphere::frame_quat(d, toward)), Pose { eye, turn, fov })
}

type Him<'w, 's> = Query<'w, 's, (&'static Player, &'static PlayerState, &'static Transform, &'static mut Visibility), (With<LocalPlayer>, Without<PlayerRig>)>;

/// Everything a take is set up from.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Set<'w, 's> {
    commands: Commands<'w, 's>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    planet: Option<Res<'w, CurrentPlanet>>,
    props: Option<Res<'w, PropColliders>>,
    orbit: Res<'w, Orbit>,
    run: Res<'w, RunState>,
    bits: Res<'w, Bits>,
    him: Him<'w, 's>,
    cam: Query<'w, 's, (&'static Transform, &'static Projection, &'static Camera), With<PlayerRig>>,
    sun: Query<'w, 's, &'static DirectionalLight, With<SunLight>>,
}

impl Set<'_, '_> {
    fn roll(&mut self, shot: Shot) -> Option<Take> {
        let planet = *self.planet.as_deref()?;
        let (body, sheet, stand, mut seen) = self.him.single_mut().ok()?;
        let (lens, projection, camera) = self.cam.single().ok()?;
        let fov = if let Projection::Perspective(p) = projection { p.fov } else { 0.9 };
        let aspect = camera.logical_viewport_size().map_or(16.0 / 9.0, |s| s.x / s.y.max(1.0));
        let sun = Sun::of(&self.run);
        let up = body.dir;
        let ahead = Vec3::from(lens.forward());
        let way = (ahead - up * ahead.dot(up)).normalize_or(body.facing);
        let (at, to, from, key) = match shot {
            Shot::Bonked => {
                let (to, key) = from_outside(&planet, aspect);
                (*stand, to, Some(Pose { eye: lens.translation, turn: lens.rotation, fov }), key)
            }
            Shot::Won => {
                let nothing = PropColliders::default();
                let (at, to) = under_the_arch(&self.orbit, &sun, &planet, self.props.as_deref().unwrap_or(&nothing), aspect);
                (at, to, None, sun.toward)
            }
        };
        *seen = Visibility::Hidden;
        let puppet = match shot {
            Shot::Bonked => Puppet { drive: Drive { grounded: false, height: 4.0, vel_r: -1.0, ..default() }, face: Some(Face::Hurt), ..default() },
            Shot::Won => Puppet { arms: sheet.weapons.iter().take(1).map(|w| w.kind).collect(), face: Some(Face::Glee), ..default() },
        };
        let milo = self.commands.spawn((puppet, at, Visibility::default())).id();
        milo::build(&mut self.commands, milo, &mut self.meshes, &mut self.materials, sheet.character.look_in(sheet.worn), milo::Beam::Off);
        let lux = self.sun.iter().next().map_or(0.0, |l| l.illuminance);
        Some(Take { shot, age: 0.0, from, to, milo, stand: at, way, tint: self.bits.danger, sun: sun.toward, lux, key, beats: 0 })
    }
}

/// The run has just been lost: roll. (Before anything else moves this frame.)
pub fn begin(mut farewell: ResMut<Farewell>, phase: Res<RunPhase>, mut set: Set) {
    if *phase == RunPhase::Dead && farewell.0.is_none() {
        farewell.0 = set.roll(Shot::Bonked);
    }
}

/// Leaving the run for the results: a won run has not been rolled for yet. Leaving it for
/// anywhere else, there is no picture. Before `planet::despawn_stage`, which spares the place.
pub fn keep(mut farewell: ResMut<Farewell>, state: Res<State<AppState>>, mut set: Set) {
    if *state.get() != AppState::Results {
        if let Some(t) = farewell.0.take() {
            set.commands.entity(t.milo).despawn();
        }
    } else if farewell.0.is_none() && set.run.result == Some(RunResult::Victory) && set.run.stage != crate::content::journey::HOME {
        // (the garden has a last picture of its own: `garden::credits`)
        farewell.0 = set.roll(Shot::Won);
    }
}

/// Leaving the results: strike the set.
pub fn strike(mut commands: Commands, mut farewell: ResMut<Farewell>, place: Query<Entity, With<StageScoped>>) {
    if let Some(t) = farewell.0.take() {
        commands.entity(t.milo).try_despawn();
    }
    for e in &place {
        commands.entity(e).try_despawn();
    }
}

/// Move the camera and Milo. After `player::camera_rig` (which has the frame until the camera
/// leaves the ground), before the transforms are propagated.
pub fn direct(
    time: Res<Time<Real>>,
    mut farewell: ResMut<Farewell>,
    planet: Option<Res<CurrentPlanet>>,
    mut bits: ResMut<Bits>,
    mut shake: ResMut<crate::fx::Shake>,
    mut cam: Query<(&mut Transform, &mut Projection), With<PlayerRig>>,
    mut him: Query<(&mut Transform, &mut Visibility, &mut Puppet), (With<Milo>, Without<PlayerRig>)>,
    mut sun: Query<(&mut Transform, &mut DirectionalLight), (With<SunLight>, Without<PlayerRig>, Without<Milo>)>,
    mut disc: Query<(&mut Transform, &mut Visibility), (With<SunDisc>, Without<SunLight>, Without<PlayerRig>, Without<Milo>)>,
) {
    let (Some(take), Some(planet)) = (farewell.0.as_mut(), planet) else { return };
    let Ok((mut lens, mut projection)) = cam.single_mut() else { return };
    let dt = time.delta_secs().min(0.1);
    take.age += dt;
    let t = take.age;
    let mut rng = rand::thread_rng();
    let mut set_lens = |p: Pose| {
        (lens.translation, lens.rotation) = (p.eye, p.turn);
        if let Projection::Perspective(pp) = &mut *projection {
            pp.fov = p.fov;
        }
    };
    // (the first frame after it is built, he is not there yet)
    let mut milo = him.get_mut(take.milo).ok();

    if take.shot == Shot::Won {
        // a slow push in, and a breath of drift: it is a photograph, but he is alive in it
        let (r, u) = (take.to.turn * Vec3::X, take.to.turn * Vec3::Y);
        let k = 1.0 - (-t * 0.35).exp();
        let eye = take.to.eye + take.to.turn * Vec3::NEG_Z * (0.35 * k) + r * 0.05 * (t * 0.31).sin() + u * 0.03 * (t * 0.43).sin();
        set_lens(Pose { eye, ..take.to });
        if let Some((_, _, pup)) = &mut milo {
            // every so often he cannot help himself
            let hops = 1 + (t / 3.4) as u32;
            if pup.drive.level != hops {
                pup.drive.level = hops;
                let (at, up) = (take.stand.translation, take.stand.translation.normalize_or(Vec3::Y));
                bits.cheer(at - take.stand.forward() * 0.7 + up * 0.4, up, 16, 7.5, GOLD);
            }
        }
        return;
    }

    let Some(from) = take.from else { return };
    let up = take.stand.translation.normalize_or(Vec3::Y);
    let back = sphere::frame_quat(up, -take.way);

    // ---- the camera: it stays with the ground a moment, and then it goes
    let k = smooth((t - RISE.0) / (RISE.1 - RISE.0));
    if k > 0.0 {
        let (a, b) = (from.eye, take.to.eye);
        let (ra, rb) = (a.length(), b.length());
        let (da, db) = (a / ra, b / rb);
        // out faster than round, so the ground drops away before the world turns
        let out = smooth((t - RISE.0) / (RISE.1 - RISE.0) * 1.12);
        let eye = sphere::step_toward(da, db, da.angle_between(db) * k) * (ra.ln() + (rb.ln() - ra.ln()) * out).exp();
        let late = (t - RISE.1).max(0.0);
        // and then it never quite stops
        let eye = Quat::from_axis_angle(take.to.turn * Vec3::Y, 0.010 * late) * eye;
        let turn = Quat::from_axis_angle(take.to.turn * Vec3::Y, 0.010 * late) * from.turn.slerp(take.to.turn, k);
        set_lens(Pose { eye, turn, fov: from.fov + (take.to.fov - from.fov) * k });
        let (eye, turn) = (lens.translation, lens.rotation);

        // ---- the day runs on while he is gone, until the light is good; and if the sun was
        // eaten, this is where it comes back
        let day = sphere::step_toward(take.sun, take.key, take.sun.angle_between(take.key) * k);
        let lux = take.lux + (planet.kind.def().light.sun_lux - take.lux) * k;
        for (mut tf, mut light) in &mut sun {
            *tf = Transform::from_translation(day * 10.0).looking_at(Vec3::ZERO, sphere::tangent_frame(day).0);
            light.illuminance = lux;
        }
        for (mut tf, mut seen) in &mut disc {
            (tf.translation, tf.scale) = (day * 1600.0, Vec3::ONE);
            *seen = Visibility::Inherited;
        }

        // ---- he drifts in, from the edge, and never quite stops either
        let d = (t - DRIFT.0) / (DRIFT.1 - DRIFT.0);
        if d > 0.0 {
            let slow = 1.0 - (-3.6 * d).exp();
            let aspect = if let Projection::Perspective(pp) = &*projection { pp.aspect_ratio } else { 16.0 / 9.0 };
            let (start, rest) = (Vec2::new(-1.45, -0.35), Vec2::new(-0.40, 0.36));
            let ndc = start.lerp(rest, slow) + Vec2::new(0.012 * (t * 0.37).sin(), 0.022 * (t * 0.53).sin());
            let at = eye + turn * (ray(ndc, take.to.fov, aspect) * 5.6);
            let spin = 2.5 + 0.20 * t + 3.4 * (1.0 - slow);
            if let Some((tf, seen, pup)) = &mut milo {
                **seen = Visibility::Visible;
                tf.translation = at;
                tf.scale = Vec3::ONE;
                // face on, most of the way upside down
                tf.rotation = turn * Quat::from_rotation_z(spin) * Quat::from_rotation_y(PI + 0.45 * (t * 0.4).sin()) * Quat::from_rotation_x(0.22);
                pup.face = Some(Face::Out);
                // three little stars go round his head
                let (head, crown) = (tf.translation + tf.rotation * Vec3::Y * 0.42, tf.rotation * Vec3::Y);
                for i in 0..3 {
                    let a = t * 3.1 + i as f32 / 3.0 * TAU;
                    let p = head + crown * 0.52 + tf.rotation * Vec3::new(a.cos() * 0.52, 0.05 * (a * 2.0).sin(), a.sin() * 0.52);
                    bits.add(Bit::new(Shape::Burst { points: 5 }, p, up, 0.085, 1.0, GOLD * 1.7).spin(a, 0.0).held());
                }
            }
            return;
        }
    }

    // ---- him: struck, and gone, exactly like the rest of them
    let Some((tf, seen, _)) = &mut milo else { return };
    if t < HOLD {
        if take.beats == 0 {
            take.beats = 1;
            bits.star(&Blow { pos: take.stand.translation, up, way: take.way, tint: take.tint, body: WHITE_HOT, weight: 2.2, force: 1.0, crit: true });
            shake.add(0.9);
        }
        let shiver = Vec3::new(rng.gen_range(-1.0..1.0), rng.gen_range(-1.0..1.0), rng.gen_range(-1.0..1.0)) * 0.06;
        tf.translation = take.stand.translation + shiver;
        tf.rotation = back;
        tf.scale = Vec3::new(1.20, 1.10, 0.58);
        return;
    }
    let a = t - HOLD;
    if take.beats == 1 {
        take.beats = 2;
        bits.leave(&Blow { pos: take.stand.translation, up, way: take.way, tint: take.tint, body: WHITE_HOT, weight: 2.2, force: 1.0, crit: true }, planet.surface_point(up));
        shake.add(0.5);
    }
    // up and over: higher than the horde goes, because everybody is watching this one
    let way = (take.way * 0.93 + up * 0.36).normalize();
    let at = orbit::flung(take.stand.translation, way, ORBIT_SPEED[0], a);
    if a < ORBIT_TWINKLE_AT {
        tf.translation = at;
        tf.rotation = Quat::from_axis_angle(back * Vec3::X, 1.1 * a + 10.0 * (1.0 - (-1.6 * a).exp())) * back;
        let long = 1.0 + 0.9 * (-a / 0.07).exp();
        tf.scale = Vec3::new(1.0 / long.sqrt(), 1.0 / long.sqrt(), long) * (1.0 + 0.8 * a);
        let tail = orbit::flung(take.stand.translation, way, ORBIT_SPEED[0], (a - 0.17).max(0.0));
        bits.streak(at, tail, 0.42, take.tint * 2.0, 1.0);
    } else {
        if take.beats == 2 {
            take.beats = 3;
            bits.glint(at, 4.2, 0.55, bits::CREAM * 3.0);
        }
        **seen = Visibility::Hidden;
    }
}

/// Everything that stays for the picture is marked `Keepsake`; this is what the horde leaves of
/// itself, standing where it stood when it won.
pub fn statues(
    mut commands: Commands,
    farewell: Res<Farewell>,
    horde: Query<(&Mesh3d, &MeshMaterial3d<crate::horde::HordeMat>, &bevy::mesh::MeshTag, &GlobalTransform), With<crate::enemies::Enemy>>,
) {
    if farewell.0.as_ref().is_none_or(|t| t.shot != Shot::Bonked) {
        return;
    }
    for (mesh, mat, tag, at) in &horde {
        commands.spawn((mesh.clone(), mat.clone(), tag.clone(), at.compute_transform(), StageScoped, Keepsake));
    }
}

/// Rules-check: a framed thing lands where it was asked to, the far picture is taken from outside
/// the ring, and the near one from above the ground, looking at a Milo who stands on it.
pub fn self_check() -> Result<(), String> {
    for (at, ndc) in [(Vec3::X, Vec2::new(0.3, -0.4)), (Vec3::new(0.2, -0.9, 0.4).normalize(), Vec2::new(-0.7, 0.5))] {
        let q = framed(at, Vec3::Z, ndc, 1.0, 1.6);
        let v = q.inverse() * at;
        let seen = Vec2::new(v.x, v.y) / -v.z / (0.5f32.tan() * Vec2::new(1.6, 1.0));
        if v.z >= 0.0 || seen.distance(ndc) > 1e-3 {
            return Err(format!("the farewell framed {at:?} at {seen:?}, not {ndc:?}"));
        }
    }
    for kind in crate::content::planets::PlanetKind::ALL {
        let planet = CurrentPlanet::from_kind(kind);
        let orbit = Orbit::round(&planet);
        for phase in [0.0, 0.3, 0.7] {
            let sun = Sun::at(kind, phase, 0.0);
            let (far, key) = from_outside(&planet, 1.78);
            if far.eye.length() < planet.radius * (ORBIT_FAR + 1.0) || !far.turn.is_finite() {
                return Err(format!("{kind:?}: the last picture is taken from inside the ring"));
            }
            // its face in the light, and the ring's near side under its chin, not over its eyes
            let (face, brow) = planet.terrain.relief.face;
            let up = far.turn * Vec3::Y;
            let near = (far.eye - orbit.axis() * far.eye.dot(orbit.axis())).normalize() * ORBIT_NEAR;
            if key.dot(face) < 0.45 || far.eye.normalize().dot(face) < 0.9 || up.dot(brow) < 0.9 || near.dot(brow) > -0.62 {
                return Err(format!("{kind:?}: the last picture is not of its face"));
            }
            let (him, near) = under_the_arch(&orbit, &sun, &planet, &PropColliders::default(), 1.78);
            let (d, e) = (him.translation.normalize(), near.eye.normalize());
            let feet = him.translation.length() - PLAYER_HEIGHT * 0.5 - planet.surface(d);
            if near.eye.length() < planet.surface(e) + 0.3 || feet.abs() > 0.01 || (near.eye - him.translation).length() > 6.0 {
                return Err(format!("{kind:?}: the winner's picture is taken from under the ground"));
            }
        }
    }
    Ok(())
}
