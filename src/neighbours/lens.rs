//! What an astronaut has in his picture: from where he looks, which way and how wide, and whether
//! something that stands somewhere can be seen in it.
//!
//! The gnomes only move while nobody looks, and "nobody looks" has to be just that on every screen
//! there is: the usual one, a wide one, two of them side by side. So nobody here has an opinion about
//! how wide a picture is. Every machine that draws one hangs the lens it has really looked through on
//! its own astronaut once the frame is over (`look_through`): it is always the LAST picture that is
//! asked, and whoever was in that one keeps still until the next. A joiner sends his up
//! (`wire::LensMsg`); what his host learns too late, his own machine puts right (`look::pose`). And of
//! a man who has none (the headless game's) it is taken that he looks as the chase camera does.

use super::*;
use crate::planet::PropCollider;
use crate::player::PlayerRig;

/// The lens an astronaut looks through.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    /// Where it hangs, seen from the middle of him (along the world's axes: he takes it with him).
    pub off: Vec3,
    /// How it is held. Like every camera here it looks down its own -Z.
    pub rot: Quat,
    /// Half of the picture, across and up, a metre in front of it.
    pub half: Vec2,
}

impl Lens {
    pub fn of(pos: Vec3, cam: &Transform, fov: f32, aspect: f32) -> Self {
        let up = (fov * 0.5).tan();
        Self { off: cam.translation - pos, rot: cam.rotation, half: Vec2::new(up * aspect, up) }
    }

    /// What the chase camera makes of somebody at `pos` who looks along `gaze`.
    pub fn stand_in(pos: Vec3, up: Vec3, gaze: Vec3) -> Self {
        let (eye, at) = crate::player::chase_pose(pos, up, gaze, CAM_DISTANCE, CAM_PITCH);
        Self::of(pos, &Transform::from_translation(eye).looking_at(at, up), CAM_FOV_DEG.to_radians(), 16.0 / 9.0)
    }

    pub fn view(&self, pos: Vec3) -> View {
        View { eye: pos + self.off, right: self.rot * Vec3::X, tall: self.rot * Vec3::Y, ahead: self.rot * Vec3::NEG_Z, half: self.half }
    }
}

/// A lens where it hangs just now, and the picture in it.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: Vec3,
    /// The picture's own axes: across it, up it, and into it.
    pub right: Vec3,
    pub tall: Vec3,
    pub ahead: Vec3,
    pub half: Vec2,
}

impl View {
    /// Is any of a ball of this size about `at` (from the core) in the picture? With a size below
    /// nought: is all of one in it?
    pub fn frames(&self, at: Vec3, size: f32) -> bool {
        let to = at - self.eye;
        let far = to.dot(self.ahead);
        // (the wider the picture, the more its sides slant, and so much further along lies the ball)
        let slant = |half: f32| far.max(0.0) * half + size * (1.0 + half * half).sqrt();
        far > -size && to.dot(self.right).abs() <= slant(self.half.x) && to.dot(self.tall).abs() <= slant(self.half.y)
    }

    /// Which way it looks along the ground at `up`.
    pub fn along(&self, up: Vec3) -> Vec3 {
        // (tipped right down, "ahead" is where the top of the picture is)
        let ahead = flat(self.ahead, up);
        if ahead == Vec3::ZERO { flat(self.tall, up) } else { ahead }
    }
}

/// Can something so big round `at` (from the core) be seen in this picture, or any of it?
pub fn shows(v: &View, at: Vec3, size: f32, between: &Between) -> bool {
    v.frames(at, size) && !between.cover(v.eye, at, size).hides(v.eye, at + at.normalize_or_zero() * size)
}

/// What may stand between somebody's eye and somebody else: the ground, and everything solid on it.
pub struct Between<'a> {
    pub planet: &'a CurrentPlanet,
    pub props: &'a PropColliders,
}

/// The few things that can be in the way at all, for a man at one end and a body at the other.
pub struct Cover<'a> {
    planet: &'a CurrentPlanet,
    near: Vec<(Vec3, &'a PropCollider)>,
}

/// How much of a thing's size surely hides what is behind it (they taper, and lean, and have
/// corners off), and how much of it may.
const SURELY: f32 = 0.84;
const MAYBE: f32 = 1.12;

impl<'a> Between<'a> {
    /// ...with somebody's eye at `a`, and a body as big as `size` metres round `b`.
    pub fn cover(&self, a: Vec3, b: Vec3, size: f32) -> Cover<'a> {
        let (to, r) = (b - a, self.planet.radius);
        let long = to.length_squared().max(1e-6);
        let near = self.props.0.iter().filter(|c| {
            let mid = c.dir * (r + c.height * 0.5);
            let on = a + to * ((mid - a).dot(to) / long).clamp(0.0, 1.0);
            // (the ground is not at the same height everywhere)
            mid.distance_squared(on) < (c.radius * MAYBE + c.height * 0.5 + size + 3.0).powi(2)
        });
        Cover { planet: self.planet, near: near.map(|c| (self.planet.surface_point(c.dir), c)).collect() }
    }
}

impl Cover<'_> {
    /// Is there anything between these two for certain?
    pub fn hides(&self, a: Vec3, b: Vec3) -> bool {
        self.near.iter().any(|(foot, c)| through(a, b, *foot, c, SURELY)) || hidden(a, b, &|d| self.planet.surface(d) - 0.1)
    }

    /// Could there be?
    pub fn may_hide(&self, a: Vec3, b: Vec3) -> bool {
        self.near.iter().any(|(foot, c)| through(a, b, *foot, c, MAYBE)) || hidden(a, b, &|d| self.planet.surface(d))
    }
}

/// Does the way from `a` to `b` go through a thing that stands on `foot`, taken as half an egg of so
/// much of its size? (One he has got his lens into hides nothing.)
fn through(a: Vec3, b: Vec3, foot: Vec3, c: &PropCollider, much: f32) -> bool {
    let egg = |p: Vec3| {
        let p = p - foot;
        let high = p.dot(c.dir);
        (p - c.dir * high) / (c.radius * much) + c.dir * (high / (c.height * much))
    };
    let (from, to) = (egg(a), egg(b));
    if from.length_squared() < 1.0 {
        return false;
    }
    let way = to - from;
    let t = (-from.dot(way) / way.length_squared().max(1e-9)).clamp(0.0, 1.0);
    (from + way * t).length_squared() < 1.0
}

/// EVERY machine with a picture, when the frame is over: that was what he saw.
pub fn look_through(
    mut commands: Commands,
    cam: Query<(&Transform, &Projection), With<PlayerRig>>,
    mut me: Query<(Entity, &Transform, Option<&mut Lens>), (With<LocalPlayer>, Without<PlayerRig>)>,
) {
    let (Ok((cam, Projection::Perspective(p))), Ok((id, tf, lens))) = (cam.single(), me.single_mut()) else { return };
    let now = Lens::of(tf.translation, cam, p.fov, p.aspect_ratio);
    match lens {
        Some(mut was) => {
            was.set_if_neq(now);
        }
        None => {
            commands.entity(id).try_insert(now);
        }
    }
}

pub fn self_check() -> Result<(), String> {
    // the picture reckoned here is the one that Bevy draws
    let up = Vec3::new(0.2, 0.9, -0.3).normalize();
    let pos = up * 65.0;
    let gaze = sphere::tangent_frame(up).0;
    let lens = Lens::stand_in(pos, up, gaze);
    let mut p = PerspectiveProjection { fov: CAM_FOV_DEG.to_radians(), ..default() };
    for aspect in [4.0 / 3.0, 16.0 / 9.0, 21.0 / 9.0, 32.0 / 9.0] {
        p.aspect_ratio = aspect;
        let (eye, at) = crate::player::chase_pose(pos, up, gaze, CAM_DISTANCE, CAM_PITCH);
        let cam = Transform::from_translation(eye).looking_at(at, up);
        let clip = bevy::camera::CameraProjection::get_clip_from_view(&p) * cam.to_matrix().inverse();
        let view = Lens::of(pos, &cam, p.fov, aspect).view(pos);
        let mut n = [0u32; 2];
        for i in 0..4000u32 {
            let h = |k: u32| crate::bits::hash(i, k) * 2.0 - 1.0;
            let at = pos + Vec3::new(h(1), h(2), h(3)) * 30.0;
            let c = clip * at.extend(1.0);
            let drawn = c.w > 0.1 && (c.x / c.w).abs() <= 1.0 && (c.y / c.w).abs() <= 1.0;
            if (at - eye).dot(view.ahead) > 0.1 && drawn != view.frames(at, 0.0) {
                return Err(format!("what is drawn in a picture of {aspect:.2} and what is reckoned to be in it are two things"));
            }
            n[drawn as usize] += 1;
        }
        if n[1] < 200 {
            return Err(format!("nothing at all is in a picture of {aspect:.2} ({n:?})"));
        }
    }
    if lens.view(pos).eye.distance(pos) < 5.0 || lens.view(pos).ahead.dot(up) > -0.2 {
        return Err("a man without a lens looks as nobody does".into());
    }
    // a rock four metres high: behind it, over it, beside it
    let foot = up * 64.0;
    let rock = PropCollider { dir: up, radius: 2.0, height: 4.0 };
    let at = |out: f32, high: f32, side: f32| foot + gaze * out + up * high + gaze.cross(up) * side;
    for (a, b, hid, what) in [
        (at(-9.0, 3.0, 0.0), at(9.0, 1.0, 0.0), true, "nothing is hidden behind a rock"),
        (at(-9.0, 9.0, 0.0), at(9.0, 3.9, 0.0), false, "a rock hides what is above it"),
        (at(-9.0, 2.0, 0.0), at(9.0, 2.0, 4.6), false, "a rock hides what is beside it"),
        (at(-9.0, 2.0, 0.0), at(-3.0, 2.0, 0.0), false, "a rock hides what is in front of it"),
        (at(-0.4, 1.0, 0.0), at(9.0, 2.0, 0.0), false, "a rock hides everything from a lens that is inside it"),
    ] {
        if through(a, b, foot, &rock, SURELY) != hid {
            return Err(what.into());
        }
    }
    Ok(())
}
