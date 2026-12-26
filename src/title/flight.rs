//! THE WAY DOWN out of the stars. The title and the camp are one place (`docs/ACT_THREE.md` §3), seen
//! from far and from near, and this is how one gets from the one to the other: the lens comes down,
//! round his right side, and in behind his back; and on the way everything that was drawn large for the
//! front of the book comes down to the size it is, and what is too small to be seen from the stars
//! turns up, one thing after the other, like a page in a book of paper that folds out.
//!
//! What it rests on: the title's picture stands on the camp's own ground, metre for metre (`title`). So
//! nothing has to be hidden. It is flown while the title is still the title ([`Leg::Down`]), for then
//! nobody builds anything meanwhile; at the end of it the picture stands still for a moment, exactly
//! as his own camera will see it, the run is put up behind it ([`Leg::Landed`]), and once that
//! stands and nothing of it is left to be made ready, the picture is taken away from in front of it.
//!
//! Who holds still is him: he keeps his size and his place in the picture ([`between`]), and the
//! world grows round him. The stars hardly move at all: it is the little moon that turns.
//!
//! Whoever has the shaking turned off does not want to be flown about either: he gets the iris, on
//! his helmet, and so does whoever comes from a page that this picture is not behind.

use crate::config::{CAM_DISTANCE, CAM_FOV_DEG, CAM_PITCH, PLAYER_HEIGHT};
use crate::planet::CurrentPlanet;
use crate::player::chase_pose;
use bevy::prelude::*;
use std::f32::consts::TAU;

/// Real seconds from the button to behind his back; and how much faster for whoever presses something.
pub const SECS: f32 = 4.6;
const HASTE: f32 = 3.0;
/// Frames in a row that everything has to be there and ready before the picture goes, and the seconds
/// after which it goes all the same.
const STILL: u32 = 6;
const PATIENCE: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Leg {
    /// On the way, this many seconds.
    Down(f32),
    /// There. Nothing has been missing for so many frames; it has taken so long.
    Landed(u32, f32),
}

/// Where it is, and whether there is anything to fly through.
#[derive(Resource, Default, Debug)]
pub struct Flight {
    leg: Option<Leg>,
    /// The picture is up, all of it, and nobody minds.
    can: bool,
    /// Somebody would like to be there.
    haste: f32,
    /// Kept there to be photographed (`ui::visit`).
    held: bool,
    /// The last time he came to the camp he came like this.
    pub by_air: bool,
}

impl Flight {
    pub fn may(&mut self, can: bool) {
        if self.leg.is_none() {
            self.can = can;
        }
    }

    /// Off. False: there is no way, somebody else has to see to it (the curtain).
    pub fn begin(&mut self) -> bool {
        if self.leg.is_some() {
            return true;
        }
        self.by_air = self.can;
        if self.can {
            (self.leg, self.haste, self.held) = (Some(Leg::Down(0.0)), 0.0, false);
        }
        self.can
    }

    /// Nobody is up there any more.
    pub fn is_over(&self) -> bool {
        self.leg.is_none()
    }

    /// Down, and what is in front of everything is still the picture.
    pub fn is_down(&self) -> bool {
        matches!(self.leg, Some(Leg::Landed(..)))
    }

    /// How far down: 0 under the stars, 1 behind him.
    pub fn far(&self) -> f32 {
        match self.leg {
            None => 0.0,
            Some(Leg::Down(t)) => along(t / SECS),
            Some(Leg::Landed(..)) => 1.0,
        }
    }

    /// Real seconds since the button, for whoever gets out of the way.
    pub fn since(&self) -> Option<f32> {
        match self.leg? {
            Leg::Down(t) => Some(t),
            Leg::Landed(..) => Some(SECS),
        }
    }

    /// One more moment of it. True: it is down, and the run may be put up.
    pub fn goes_on(&mut self, dt: f32, pressed: bool) -> bool {
        let Some(Leg::Down(t)) = self.leg.filter(|_| !self.held) else { return false };
        if pressed && t > 0.25 {
            self.haste = 1.0;
        }
        // (it does not jerk: it gets there sooner)
        let t = t + dt * (1.0 + (HASTE - 1.0) * self.haste);
        self.leg = Some(if t < SECS { Leg::Down(t) } else { Leg::Landed(0, 0.0) });
        t >= SECS
    }

    /// `ready`: the camp stands, he sits in it, and there is nothing left to build. True: the picture may go.
    pub fn settles(&mut self, dt: f32, ready: bool) -> bool {
        let Some(Leg::Landed(still, secs)) = &mut self.leg else { return false };
        *still = if ready { *still + 1 } else { 0 };
        *secs += dt.min(0.1);
        if *still < STILL && *secs < PATIENCE {
            return false;
        }
        self.leg = None;
        true
    }

    /// Called off, wherever it is.
    pub fn ends(&mut self) {
        (self.leg, self.can) = (None, false);
    }

    /// There, and not a moment further (`ui::visit`).
    pub fn hold(&mut self, secs: f32) {
        (self.leg, self.held, self.by_air) = (Some(Leg::Down(secs.min(SECS))), true, true);
    }
}

pub(super) fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// It gets going gently, and it takes its time over the last of it: that is where somebody sits.
fn along(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    // (the way at a speed that comes up in the first fifth and goes down over the last two)
    const UP: f32 = 0.20;
    const DOWN: f32 = 0.42;
    let all = 1.0 - 0.5 * UP - 0.5 * DOWN;
    let gone = if t < UP {
        0.5 * t * t / UP
    } else if t < 1.0 - DOWN {
        t - 0.5 * UP
    } else {
        let left = 1.0 - t;
        all - 0.5 * left * left / DOWN
    };
    gone / all
}

fn grow(a: f32, b: f32, k: f32) -> f32 {
    (a.ln() + (b.ln() - a.ln()) * k).exp()
}

/// A picture of him: from where, through which lens, and where he is in the world and how large.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: Vec3,
    pub turn: Quat,
    /// Degrees from top to bottom.
    pub fov: f32,
    pub him: Vec3,
    pub size: f32,
}

impl View {
    /// From behind him, as his own camera has it when he sits on the slab and has touched nothing.
    pub fn from_behind(planet: &CurrentPlanet) -> Self {
        let up = Vec3::Y;
        let him = up * (planet.surface(up) + PLAYER_HEIGHT * 0.5);
        let (eye, at) = chase_pose(him, up, Vec3::NEG_Z, CAM_DISTANCE * planet.kind.def().view, CAM_PITCH);
        Self { eye, turn: Transform::from_translation(eye).looking_at(at, up).rotation, fov: CAM_FOV_DEG, him, size: 1.0 }
    }
}

/// Round, up or down, and leaning, about the world's own up and down.
fn turns(q: Quat) -> [f32; 3] {
    let (round, tip, lean) = q.to_euler(EulerRot::YXZ);
    [round, tip, lean]
}

/// So far (0..1) from the one to the other. He is what it turns about.
pub fn between(a: &View, b: &View, s: f32) -> View {
    let s = s.clamp(0.0, 1.0);
    let w = smooth(s);
    let seen = |v: &View| v.turn.inverse() * (v.him - v.eye);
    let (from, to) = (seen(a), seen(b));
    let far = grow(from.length(), to.length(), s);
    let way = from.normalize().lerp(to.normalize(), w).normalize();
    let ([mut ra, pa, la], [mut rb, pb, lb]) = (turns(a.turn), turns(b.turn));
    // (by his right: over there stands the mast, and here the ship would be in the way)
    ra = ra.rem_euclid(TAU);
    rb = (rb + TAU * 0.25).rem_euclid(TAU) - TAU * 0.25;
    let round = smooth((s - 0.03) / 0.94);
    let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
    let turn = if s <= 0.0 { a.turn } else if s >= 1.0 { b.turn } else { Quat::from_euler(EulerRot::YXZ, mix(ra, rb, round), mix(pa, pb, w), mix(la, lb, w)) };
    let him = a.him.lerp(b.him, w);
    View { eye: him - turn * way * far, turn, fov: mix(a.fov, b.fov, w), him, size: grow(a.size, b.size, w) }
}

/// Something that stands there larger than it is, so far on its way to where and how it is.
pub fn placed(a: &Transform, b: &Transform, k: f32) -> Transform {
    let (ra, rb) = (a.translation.length(), b.translation.length());
    let round = Quat::IDENTITY.slerp(Quat::from_rotation_arc(a.translation / ra, b.translation / rb), k);
    Transform {
        translation: round * (a.translation / ra) * (ra + (rb - ra) * k),
        rotation: a.rotation.slerp(b.rotation, k),
        scale: Vec3::splat(grow(a.scale.x, b.scale.x, k)),
    }
}

/// How much of a thing there is that folds out from there on: past the end, and back.
pub fn folds_out(s: f32, from: f32) -> f32 {
    const LONG: f32 = 0.085;
    let t = (s - from) / LONG;
    if t <= 0.0 {
        0.0
    } else if t >= 1.0 {
        1.0
    } else {
        crate::ui::kit::overshoot(t, 1.9)
    }
}

pub fn self_check() -> Result<(), String> {
    let camp = CurrentPlanet::from_kind(crate::content::planets::PlanetKind::Camp);
    let b = View::from_behind(&camp);
    // the way there never leaves out a piece, and never goes back
    let (mut last, mut t) = (0.0, 0.0);
    while t <= 1.0 {
        let s = along(t);
        if s < last || s - last > 0.02 {
            return Err(format!("the flight: from {last:.3} to {s:.3} in one step at {t:.2}"));
        }
        (last, t) = (s, t + 0.01);
    }
    if (along(1.0) - 1.0).abs() > 1e-5 {
        return Err(format!("the flight ends at {}", along(1.0)));
    }
    for swing in [-30.0f32, 0.0, 30.0] {
        let a = super::view_from_the_stars(&camp, swing.to_radians());
        // it begins where the title was, and ends where his own camera will be
        for (s, v) in [(0.0, &a), (1.0, &b)] {
            let at = between(&a, &b, s);
            if at.eye.distance(v.eye) > 0.02 || at.turn.angle_between(v.turn) > 0.002 || (at.size - v.size).abs() > 0.01 {
                return Err(format!("the flight from {swing}: at {s} it is {:.2} m and {:.3} off", at.eye.distance(v.eye), at.turn.angle_between(v.turn)));
            }
        }
        // on the way he stays in the picture and does not change his size much; it goes round by the mast
        // and not through the ship, and never under the ground
        let mut before = a;
        for i in 1..=200 {
            let s = i as f32 / 200.0;
            let v = between(&a, &b, s);
            let him = v.turn.inverse() * (v.him - v.eye);
            let k = 360.0 / (v.fov.to_radians() * 0.5).tan();
            let at = Vec2::new(him.x / -him.z * k, him.y / -him.z * k);
            let tall = v.size * 1.25 / -him.z * k;
            if him.z >= 0.0 || at.x.abs() > 200.0 || at.y.abs() > 240.0 || !(70.0..170.0).contains(&tall) {
                return Err(format!("the flight from {swing}: at {s:.2} he is at {at:.0?} and {tall:.0} px tall"));
            }
            if s > 0.35 && s < 0.75 && v.eye.x < 1.0 {
                return Err(format!("the flight from {swing}: at {s:.2} it goes past him on the wrong side ({:.1?})", v.eye));
            }
            if v.eye.length() < camp.surface(v.eye.normalize()) + 3.0 {
                return Err(format!("the flight from {swing}: at {s:.2} it is under the ground"));
            }
            // (no more than so far round in one two-hundredth: nobody is to be thrown about)
            let turned = v.turn.angle_between(before.turn).to_degrees();
            if turned > 2.6 {
                return Err(format!("the flight from {swing}: {turned:.1} degrees in one step at {s:.2}"));
            }
            before = v;
        }
    }
    Ok(())
}
