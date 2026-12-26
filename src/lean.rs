//! A LITTLE HELP FOR A STICK. A mouse turns round and looks where it wants in one move; a thumb
//! that walks, jumps and looks has to let go of the one to do the other. So while the stick that
//! looks is at rest and he is on his way somewhere, the view leans toward the nearest trouble: it
//! never turns further than to have it in front of him, it comes and goes softly (the camera law:
//! never a snap), and the moment he touches the stick it is his alone. With trouble all round it does
//! nothing: there is no side to lean to. How much of it he gets is on the page FEEL, and none means
//! none. A mouse never gets any.
//!
//! It turns the view through `Acts::look`, as if a hand had done it, so everything the camera does
//! with a hand it does with this. (`--dev --felt` prints what it does.) Presentation only: not
//! registered in `headless.rs`, which has the self-check.

use crate::bestiary::EnemyVis;
use crate::config::*;
use crate::enemies::{Boss, Buried, Enemy};
use crate::foley::Going;
use crate::input::Acts;
use crate::interact::Pot;
use crate::planet::CurrentPlanet;
use crate::player::{camera_rig, CamRig, LocalPlayer, Player};
use crate::run::{PlayerState, RunPhase};
use crate::save::MetaSave;
use crate::sphere;
use crate::AppState;
use bevy::prelude::*;

pub struct LeanPlugin;

impl Plugin for LeanPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, lean.before(camera_rig).run_if(in_state(AppState::InRun)));
    }
}

/// One of them, as he sees it: how far round to the right it is (radians), how many metres, and how
/// much trouble.
#[derive(Clone, Copy)]
struct Trouble {
    aside: f32,
    far: f32,
    much: f32,
}

/// How fast the view should turn, radians a second to the right.
fn toward(all: impl Iterator<Item = Trouble>) -> f32 {
    let (mut pull, mut sum) = (Vec2::ZERO, 0.0);
    for t in all.filter(|t| t.far < LEAN_FAR && t.aside.abs() < LEAN_WIDE) {
        // (whoever is biting, and not the crowd on its way)
        let k = t.much / (t.far + 1.5).powi(3);
        pull += Vec2::from_angle(t.aside) * k;
        sum += k;
    }
    if sum <= 0.0 {
        return 0.0;
    }
    let aside = pull.to_angle();
    // (on every side of him is on no side of him)
    let sure = (pull.length() / sum).powi(2);
    aside.signum() * ((aside.abs() - LEAN_ENOUGH).max(0.0) * LEAN_PULL).min(LEAN_MOST) * sure
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn lean(
    time: Res<Time<Real>>,
    mut acts: ResMut<Acts>,
    save: Res<MetaSave>,
    phase: Res<RunPhase>,
    going: Going,
    rig: Res<CamRig>,
    planet: Option<Res<CurrentPlanet>>,
    me: Query<(&Player, &PlayerState), With<LocalPlayer>>,
    foes: Query<(&Enemy, Has<Boss>, Has<Buried>, Option<&EnemyVis>), Without<Pot>>,
    // how fast it turns, and how long the stick has been at rest
    mut now: Local<(f32, f32)>,
    mut told: Local<(Option<bool>, f32, f32)>,
) {
    let dt = time.delta_secs().min(0.05);
    let (mut rate, mut rest) = *now;
    rest = if acts.is_looking() || !acts.on_pad() { 0.0 } else { rest + dt };
    let on = save.hands.lean > 0.0 && rest > LEAN_REST && acts.walk().length() > 0.3 && *phase == RunPhase::Playing && going.on() && rig.glide.is_none();
    let want = match (&planet, me.single()) {
        (Some(planet), Ok((p, ps))) if on && !ps.dead && !ps.claimed => {
            let (up, ahead) = (p.dir, (rig.forward - p.dir * rig.forward.dot(p.dir)).normalize_or_zero());
            let right = ahead.cross(up);
            let seen = foes.iter().filter(|(e, _, buried, vis)| !crate::affixes::hidden(e, *buried, *vis)).map(|(e, boss, ..)| {
                let to = e.dir - up * e.dir.dot(up);
                Trouble { aside: to.dot(right).atan2(to.dot(ahead)), far: sphere::arc_dist(up, e.dir, planet.radius), much: if boss { 6.0 } else if e.elite { 2.5 } else { 1.0 } }
            });
            toward(seen) * save.hands.lean
        }
        _ => 0.0,
    };
    // his own thumb has it back at once; otherwise it comes and goes like a thought
    let secs = if rest == 0.0 { 0.05 } else { LEAN_EASE };
    rate += (want - rate) * (1.0 - (-dt / secs).exp());
    if rate.abs() < 1e-4 {
        rate = 0.0;
    }
    *now = (rate, rest);
    if rate != 0.0 && acts.on_pad() {
        acts.look.x += rate * dt;
        if *told.0.get_or_insert_with(|| crate::dev_flag("--felt")) {
            (told.1, told.2) = (told.1 + dt, told.2 + rate * dt);
            if told.1 >= 0.5 {
                info!("LEAN {:.1} degrees in half a second, of the {:.0} a second it would like", told.2.to_degrees(), want.to_degrees());
                (told.1, told.2) = (0.0, 0.0);
            }
        }
    }
}

/// It turns to where they are, no further than that, not for a crowd on every side, and never fast.
pub fn self_check() -> Result<(), String> {
    let one = |deg: f32, far: f32| Trouble { aside: deg.to_radians(), far, much: 1.0 };
    let rate = |all: &[Trouble]| toward(all.iter().copied());
    if rate(&[]) != 0.0 || rate(&[one(60.0, LEAN_FAR + 1.0)]) != 0.0 || rate(&[one(8.0, 5.0)]) != 0.0 {
        return Err("the view leans toward nothing, toward somebody over the horizon, or toward what is in front of him".into());
    }
    let (right, left) = (rate(&[one(60.0, 6.0)]), rate(&[one(-60.0, 6.0)]));
    if right <= 0.2 || (right + left).abs() > 1e-4 {
        return Err(format!("the view leans {right:.2} to the right and {left:.2} to the left"));
    }
    let ring: Vec<Trouble> = (0..36).map(|i| one(i as f32 * 10.0 - 175.0, 7.0)).collect();
    if rate(&ring).abs() > 0.05 {
        return Err(format!("with trouble all round, the view leans {:.2}", rate(&ring)));
    }
    // the near one counts, and not the crowd behind him
    let mut crowd: Vec<Trouble> = (0..20).map(|_| one(-50.0, 20.0)).collect();
    crowd.push(one(50.0, 2.0));
    if rate(&crowd) <= 0.0 {
        return Err("the view leans to the many far off, and not to the one who is biting".into());
    }
    // held to it, it ends up with him in front, and does not swing past
    let mut deg = 90.0f32;
    for _ in 0..600 {
        let r = rate(&[one(deg, 6.0)]);
        if r > LEAN_MOST + 1e-4 {
            return Err(format!("the view leans at {r:.2} radians a second"));
        }
        deg -= (r / 60.0).to_degrees();
    }
    if !(0.0..LEAN_ENOUGH.to_degrees() + 3.0).contains(&deg) {
        return Err(format!("after ten seconds the view is still {deg:.0} degrees off"));
    }
    Ok(())
}
