//! HOW FAR IS FAR, on a world of this size.
//!
//! Every distance in `config.rs` was found by playing on worlds of 54, 64 and 76 m, and on those
//! each means what it says. On a marble of 20 m "far away" is 60 m and the horizon is at his feet,
//! so whoever uses one of them asks here first what becomes of it. There are three answers:
//!
//! - **as it is**: whatever is measured against a man. How far he can hit, how wide a blast is, how
//!   near is near enough to bite, how long a leap is. Those are not in here.
//! - [`over`]: whatever comes over the horizon, or is on its way over it. How far off that is goes
//!   with the root of the radius: an eye `h` over the ground sees √(2·R·h) of it.
//! - [`share`]: whatever means a part of the world. How far round is "the other side", how near the
//!   start is "at the start", what is too far away to matter.
//!
//! Both leave the first three worlds, and everything as big, exactly as they are.

use crate::config::*;

/// The radius (m) from which up everything means what it says: the smallest of the first three.
pub const FULL: f32 = 54.0;

fn small(radius: f32) -> f32 {
    (radius / FULL).min(1.0)
}

/// Something that comes over the horizon, `metres` off on a world where that is where it is.
pub fn over(metres: f32, radius: f32) -> f32 {
    metres * small(radius).sqrt()
}

/// A part of the way round, `metres` long on a world of the usual size.
pub fn share(metres: f32, radius: f32) -> f32 {
    metres * small(radius)
}

/// What a speed that is written as an angle has to be taken times: on a small world the same metres
/// are more of the way round.
pub fn swifter(radius: f32) -> f32 {
    1.0 / small(radius)
}

/// As far away as one can be: half way round.
pub fn antipode(radius: f32) -> f32 {
    std::f32::consts::PI * radius
}

/// So far from everybody that whoever is there may as well be nowhere, and is sent round again
/// (`enemies::director_spawn`): half the way to the other side, and never so near that somebody
/// who has only just come up is gone the next moment.
pub fn recycled(radius: f32) -> f32 {
    share(STATIC_RECYCLE_ARC, radius).max(over(SPAWN_ARC.1, radius) * 1.15)
}

/// `over`, for a band.
pub fn band((from, to): (f32, f32), radius: f32) -> (f32, f32) {
    (over(from, radius), over(to, radius))
}

/// What comes over the horizon has to come from behind it, on every world, and there has to be
/// room for it.
pub fn self_check() -> Result<(), String> {
    use crate::content::planets::PlanetKind;
    for kind in PlanetKind::ALL {
        let def = kind.def();
        let r = def.radius;
        if r >= FULL {
            if over(SPAWN_ARC.1, r) != SPAWN_ARC.1 || share(START_CLEAR_ARC, r) != START_CLEAR_ARC || recycled(r) != STATIC_RECYCLE_ARC {
                return Err(format!("{kind:?} is no small world, and its distances have shrunk"));
            }
        }
        // where he can still see the head of somebody as tall as himself, from as high as the
        // camera stands there
        let eye = CAM_LIFT + PLAYER_HEIGHT + CAM_DISTANCE * def.view * 0.42;
        let seen = r * ((r / (r + eye)).acos() + (r / (r + 1.9 * def.stature)).acos());
        let (from, to) = band(SPAWN_ARC, r);
        if crate::content::journey::fight(kind).is_none() {
            continue;
        }
        // (the biggest world there is shows a little more than that, and always has)
        if r < FULL && from < seen * 0.92 {
            return Err(format!("{kind:?}: they come up at {from:.0} m, and he can see for {seen:.0}"));
        }
        if to > antipode(r) * 0.8 {
            return Err(format!("{kind:?}: they come up at {to:.0} m, which is the other side of the world"));
        }
        if recycled(r) < to * 1.1 || recycled(r) > antipode(r) * 0.8 {
            return Err(format!("{kind:?}: whoever has just come up is taken away again, or nobody ever is ({:.0} m)", recycled(r)));
        }
    }
    Ok(())
}
