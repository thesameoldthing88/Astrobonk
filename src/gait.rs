//! HOW HE MOVES, a row per world: what pulls him down, what his boots hold on to, how fast he can
//! turn and what a stop does. The one controller (`player`) asks for the row of whatever is under
//! his boots, on every machine that moves a body: the host for everybody, a joiner for himself,
//! with the same numbers. So whatever a world does to a man's legs is done here, or a friend's
//! screen stutters.
//!
//! A world that is two things to walk on says which is where with a pure function of the ground
//! (`Gait::patch`). It must not ask anything that two machines can disagree about for a moment.

use crate::config::*;
use crate::content::planets::PlanetKind;
use bevy::prelude::*;

/// How a body moves on a world.
#[derive(Clone, Copy)]
pub struct Gait {
    /// Metres per second, every second, straight down.
    pub gravity: f32,
    /// What there is to stand on...
    pub ground: Footing,
    /// ...and what else, and where: true where it is the other one.
    pub patch: Option<(Footing, fn(Vec3) -> bool)>,
}

/// What a pair of boots can do with what is under them. All in m/s², but for `bite` and `top`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footing {
    /// How fast a push makes him faster,
    pub push: f32,
    /// how fast it turns him, pushing across the way he is going,
    pub steer: f32,
    /// and how fast it stops him, pushing against it.
    pub brake: f32,
    /// How much harder all three hold the more he pushes against his own way.
    pub bite: f32,
    /// What standing still takes off him, and what being faster than a run does.
    pub coast: f32,
    pub drag: f32,
    /// How fast a run is here, next to a run at home.
    pub top: f32,
    /// How much of a slope he feels on his feet, as a share of what pulls him down it.
    pub fall: f32,
}

/// What the blades along his boots leave of the coast and the drag of whatever is slippery, by how
/// they shine: he slides half as far again on them.
const SHOD: f32 = 1.0 / 1.5;

impl Footing {
    /// Ordinary ground, on every world that has nothing better to do.
    pub const FIRM: Footing = Footing { push: PLAYER_ACCEL, steer: PLAYER_ACCEL, brake: PLAYER_ACCEL, bite: PLAYER_TURN_BITE, coast: PLAYER_FRICTION, drag: PLAYER_OVERSPEED_DRAG, top: 1.0, fall: 0.0 };

    /// The same under a pair of boots with something on them (`worn`; off the sheet, so every machine
    /// says the same). Firm ground does not notice.
    pub fn shod(self, worn: &crate::worn::Worn) -> Footing {
        if self.rub() < 0.5 && worn.parts.shine(crate::content::journey::Part::Blades).is_some() {
            Footing { coast: self.coast * SHOD, drag: self.drag * SHOD, ..self }
        } else {
            self
        }
    }

    /// The same where the ice is so new that nothing holds on it (`run::PlayerState::glassy`): what he
    /// has he keeps, and what he wants takes three times as long.
    pub fn glassy(self, new: bool) -> Footing {
        if !new {
            return self;
        }
        Footing { push: self.push * 0.45, steer: self.steer * 0.30, brake: self.brake * 0.30, bite: 0.0, coast: self.coast * 0.2, drag: self.drag * 0.2, ..self }
    }

    /// What a slope gives him on his feet in `dt`; `uphill` is as long as it is steep.
    pub fn downhill(&self, uphill: Vec3, gravity: f32, dt: f32) -> Vec3 {
        -uphill / (1.0 + uphill.length_squared()).sqrt() * gravity * self.fall * dt
    }

    /// What a push asks for, on the ground: `vel` is how he is going, `wish` which way he would
    /// like to (at most 1 long).
    pub fn accel(&self, vel: Vec3, wish: Vec3) -> Vec3 {
        let Some(way) = vel.try_normalize() else { return wish * self.push };
        let with = wish.dot(way);
        // plant and push: the harder the wish runs against the momentum, the more it bites
        let hold = 1.0 + self.bite * (-with).max(0.0);
        let along = if with > 0.0 { self.push } else { self.brake };
        (wish * self.steer + way * with * (along - self.steer)) * hold
    }

    /// What it asks for in the air (§4: "~60% authority, curve over a crater lip, not cheese a
    /// full 180"): PLAYER_AIR_CONTROL of what the ground down there would have given him, to curve
    /// with, but only PLAYER_AIR_BRAKE of that against his own momentum: a hop can be bent and
    /// slowed, never turned round.
    fn aloft(&self, vel: Vec3, wish: Vec3) -> Vec3 {
        let a = Footing { bite: 0.0, ..*self }.accel(vel, wish) * PLAYER_AIR_CONTROL;
        let way = vel.normalize_or_zero();
        a - way * a.dot(way).min(0.0) * (1.0 - PLAYER_AIR_BRAKE)
    }

    /// One frame of a push on `vel`. It drives him up to `drive` (his run speed, or a slide's) and
    /// steers him above it, but never ADDS to it: §4's bunny-hop "preserves momentum" and air
    /// control "curves", so speed past a run is only ever banked (by a slide, a slope, a rail) and
    /// then kept or spent. Without this, 60% air authority plus the airborne hard cap redlined
    /// every plain hop in a third of a second, and the Slam was a full bomb off flat ground.
    pub fn steer(&self, vel: Vec3, wish: Vec3, grounded: bool, drive: f32, dt: f32) -> Vec3 {
        let limit = vel.length().max(drive);
        (vel + if grounded { self.accel(vel, wish) } else { self.aloft(vel, wish) } * dt).clamp_length_max(limit)
    }

    /// What the ground takes off him, on his feet: standing still stops him, what he has too much of
    /// for a run (`run`, m/s) he loses while he goes on running, and easing off the stick (`wish` is
    /// as long as he pushes it, at most 1) is stopping, as far as he has eased it.
    pub fn slow(&self, vel: Vec3, wish: Vec3, run: f32, dt: f32) -> Vec3 {
        let v = vel.length();
        let takes = if wish == Vec3::ZERO || v <= run { self.coast } else { self.drag };
        let left = v.min((v - takes * dt).max(run * wish.length().min(1.0)));
        vel.normalize_or_zero() * left
    }

    /// How much of the usual rubbing there is between this and somebody lying on his shell.
    pub fn rub(&self) -> f32 {
        self.coast / PLAYER_FRICTION
    }
}

impl Gait {
    pub const PLAIN: Gait = Gait { gravity: PLAYER_GRAVITY, ground: Footing::FIRM, patch: None };

    /// What is under his boots there.
    pub fn under(&self, dir: Vec3) -> Footing {
        match self.patch {
            Some((other, there)) if there(dir) => other,
            _ => self.ground,
        }
    }

    /// How high a jump goes here for somebody who gets `up` m/s out of it, standing still.
    pub fn jump(&self, up: f32) -> f32 {
        up * up / (2.0 * self.gravity)
    }
}

/// Every world can be walked on, and nobody comes off one.
pub fn self_check() -> Result<(), String> {
    for kind in PlanetKind::ALL {
        let def = kind.def();
        let (g, r) = (def.gait, def.radius);
        for f in std::iter::once(g.ground).chain(g.patch.map(|p| p.0)) {
            if f.push <= 0.0 || f.brake < f.push || f.steer < f.push * 0.5 || !(0.5..=2.0).contains(&f.top) {
                return Err(format!("{kind:?}: nobody can stand on {f:?}"));
            }
            // a stop has to be possible within what he can see
            let v = PLAYER_RUN_SPEED * f.top;
            if v * v / (2.0 * f.brake * (1.0 + f.bite)) > 4.0 {
                return Err(format!("{kind:?}: a stop takes {:.1} m", v * v / (2.0 * f.brake * (1.0 + f.bite))));
            }
        }
        let high = g.jump(PLAYER_JUMP_VEL);
        if !(2.0..=r).contains(&high) {
            return Err(format!("{kind:?}: a jump goes {high:.1} m up"));
        }
    }
    // and on firm ground it is what it always was
    let (v, w) = (Vec3::new(5.0, 0.0, 0.0), Vec3::new(-0.6, 0.0, 0.8));
    let was = w * PLAYER_ACCEL * (1.0 + PLAYER_TURN_BITE * 0.6);
    if (Footing::FIRM.accel(v, w) - was).length() > 1e-3 || Footing::FIRM.accel(Vec3::ZERO, w) != w * PLAYER_ACCEL {
        return Err("he does not turn on firm ground as he used to".into());
    }
    // (half a push is half a run, and he is down to it at once)
    let half = (0..30).fold(Vec3::X * 8.5, |v, _| Footing::FIRM.slow(v, Vec3::X * 0.5, 8.5, 1.0 / 60.0)).length();
    if (half - 4.25).abs() > 0.01 {
        return Err(format!("half a push on the stick is {half:.2} m/s out of 8.5"));
    }
    // ...and on a slippery one he goes on when he lets go, and cannot turn on a coin
    let (firm, ice) = (Footing::FIRM, crate::worlds::brrrr9::ICE);
    let after = |f: &Footing, wish: Vec3| (0..30).fold(v, |v, _| f.steer(f.slow(v, wish, 8.5 * f.top, 1.0 / 60.0), wish, true, 8.5 * f.top, 1.0 / 60.0));
    if after(&firm, Vec3::ZERO).length() > 0.1 || after(&ice, Vec3::ZERO).length() < v.length() * 0.6 {
        return Err("letting go of the keys stops him on the ice, or does not on the ground".into());
    }
    if after(&ice, Vec3::Z).x < 1.0 || after(&firm, Vec3::Z).x > 0.5 {
        return Err("he turns on the ice as he does on the ground".into());
    }
    Ok(())
}
