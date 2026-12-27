//! BLACK ICE, on BRRRR-9. The light goes out of the snow, and the ice becomes as clear as glass.
//! There is an eye under it. It opens. It looks at whoever moves, and wherever it has looked for a
//! second and a half the ice cracks in a ring and goes. Then it clouds over.
//!
//! (Nobody ever says what it was. Nor does this file.)
//!
//! It does not follow, it LOOKS: from one place to the next, the way eyes do. So wherever it looks is
//! painted on the ground for as long as it does, whoever is quick is somewhere else by then, and
//! whoever skates past a crowd has it looked at for him. The host says where ([`Event::head_for`]);
//! the hole is a hole like any other (`cut::RinkFx::Ring`), and what goes through is his bonk whom
//! it was looking at.

use super::{ramp, Beats, Event, EventKind, On};
use crate::enemies::{telegraph_bundle, Boss, Buried, Enemy, Telegraph};
use crate::planet::CurrentPlanet;
use crate::player::{Player, PlayerId};
use crate::run::PlayerState;
use crate::sphere::{arc_dist, offset_dir};
use crate::worlds::brrrr9::cut::{ring_of, round_ring, RinkFxMsg, HUSH, ROUND};
use crate::worlds::brrrr9::helper::RinkTelemetry;
use crate::worlds::brrrr9::lay;
use bevy::prelude::*;

/// The second of its first look, seconds from one to the next, and how long each of them is.
const FIRST: f32 = 3.8;
const EVERY: f32 = 1.95;
pub const LOOKS: f32 = 1.5;
/// How much of the ice goes (m from the middle of it).
const REACH: f32 = 3.2;
/// Slower than this he is a rock to it (m/s), and how far it sees.
const STILL: f32 = 2.2;
const SEES: f32 = 46.0;
/// How big it is (m, corner to corner), how far in front of them it opens, and how fast it comes
/// after them down there (m/s).
const LONG: f32 = 15.0;
const AHEAD: f32 = 12.0;
const DRIFTS: f32 = 4.2;

/// How black, 0..1.
pub fn black(on: &On) -> f32 {
    ramp(0.0, on.row().warn, on.age) * ramp(0.0, on.row().out, on.left())
}

/// How far open it is: slowly, once, and it does not blink but one time.
pub fn open(on: &On) -> f32 {
    let up = ramp(1.7, 3.5, on.age) * ramp(on.row().out * 0.6, on.row().out + 0.8, on.left());
    let blink = 1.0 - ramp(0.0, 0.12, on.age - 11.2) * (1.0 - ramp(0.16, 0.36, on.age - 11.2));
    up * blink
}

/// Where it is looking, and for how long it has been.
pub fn look(on: &On) -> Option<(Vec3, f32)> {
    on.cue.map(|(d, at)| (d, on.age - at))
}

/// How much of the band has stopped.
pub fn still(on: &On) -> f32 {
    super::along(&[(0.0, 0.0), (1.2, 0.85), (on.row().secs - 2.4, 0.85), (on.row().secs, 0.0)], on.age)
}

pub fn air(on: &On) -> super::Air {
    let k = black(on);
    super::Air { sun: 1.0 - 0.80 * k, light: 1.0 - 0.42 * k, tint: Vec3::new(0.40, 0.60, 1.0), share: 0.45 * k, veil: Vec3::new(0.012, 0.030, 0.075).extend(0.70 * k), shut: 0.6 * k }
}

pub fn register(app: &mut App) {
    app.add_systems(
        Update,
        stare
            .after(super::conduct)
            .after(crate::enemies::enemy_move)
            .run_if(crate::net::is_simulating)
            .run_if(in_state(crate::AppState::InRun).and(crate::world_live)),
    );
}

/// HOST: at whom.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn stare(
    mut commands: Commands,
    mut event: ResMut<Event>,
    planet: Res<CurrentPlanet>,
    men: Query<(&Player, &PlayerState, &PlayerId)>,
    horde: Query<&Enemy, (Without<Boss>, Without<Buried>, Without<crate::interact::Pot>)>,
    mut said: MessageWriter<RinkFxMsg>,
    mut told: ResMut<RinkTelemetry>,
    mut beats: Local<Beats>,
    mut whose: Local<Option<u8>>,
) {
    let Some(on) = event.on(EventKind::BlackIce).copied() else { return };
    beats.look(&on);
    let r = planet.radius;
    let last = on.row().secs - on.row().out - LOOKS;
    let mut i = 0;
    while FIRST + i as f32 * EVERY <= last {
        let at = FIRST + i as f32 * EVERY;
        i += 1;
        if beats.passed(at) {
            // the quickest of them; and if they all stand still, whoever of the horde comes to see why
            let near = |d: Vec3| arc_dist(d, on.at, r);
            let man = men
                .iter()
                .filter(|(p, ps, _)| !ps.dead && p.vel_t.length() > STILL && near(p.dir) < SEES)
                .max_by(|a, b| a.0.vel_t.length().total_cmp(&b.0.vel_t.length()));
            let (dir, who) = match man {
                // (it looks at where he is, not at where he is going: it is old)
                Some((p, _, id)) => (offset_dir(p.dir, p.vel_t.normalize_or_zero(), p.vel_t.length() * 0.18, r), Some(id.0)),
                None => {
                    let middle = men.iter().find(|(_, ps, _)| !ps.dead).map_or(on.at, |(p, ..)| p.dir);
                    let one = horde.iter().filter(|e| e.hp > 0.0 && e.speed > 0.5 && lay::snow(e.dir) < 0.0 && arc_dist(e.dir, middle, r) > REACH + 2.0).min_by(|a, b| arc_dist(a.dir, middle, r).total_cmp(&arc_dist(b.dir, middle, r)));
                    match one {
                        Some(e) => (e.dir, men.iter().next().map(|(.., id)| id.0)),
                        None => continue,
                    }
                }
            };
            *whose = who;
            event.head_for(on.at, dir);
            if lay::snow(dir) < -0.6 {
                commands.spawn(telegraph_bundle(&planet, Telegraph { timer: LOOKS, max: LOOKS, radius: REACH, damage: 0.0, dir, ring: false }));
            }
            return;
        }
        if beats.passed(at + LOOKS - HUSH) {
            let Some((dir, _)) = on.cue else { continue };
            // (snow holds: it is only the ice that is thin)
            if lay::snow(dir) < -0.6 {
                let away = (dir - on.at * dir.dot(on.at)).normalize_or(crate::sphere::tangent_frame(dir).0);
                let way = (away - dir * away.dot(dir)).normalize_or(crate::sphere::tangent_frame(dir).0);
                said.write(ring_of(*whose, &round_ring(dir, REACH, on.seed ^ i), offset_dir(dir, way, ROUND, r)));
                told.cracked += 1;
            }
        }
    }
}

/// What it looks like from up here (`looks::IceLook`): where it lies, how far open, how long, and
/// what it looks at. It comes after them, slowly. (Every machine moves it for itself: it is only a
/// picture.)
pub fn eye(on: &On, was: Option<Vec3>, near: Vec3, dt: f32, r: f32) -> (Vec3, f32, f32) {
    let start = offset_dir(on.at, on.north, AHEAD, r);
    let at = was.unwrap_or(start);
    let to = offset_dir(near, (at - near * at.dot(near)).normalize_or(crate::sphere::tangent_frame(near).0), 9.0, r);
    let at = if on.age > 4.0 { crate::sphere::step_toward(at, to, DRIFTS * dt / r) } else { at };
    (at, open(on), LONG)
}

pub fn self_check() -> Result<(), String> {
    let row = EventKind::BlackIce.row();
    let on = |age: f32| On { kind: EventKind::BlackIce, age, seed: 1, at: Vec3::Y, north: Vec3::X, cue: None };
    if open(&on(row.warn)) > 0.15 || open(&on(FIRST)) < 0.9 || open(&on(row.secs - 0.1)) > 0.0 || black(&on(row.secs)) > 0.0 {
        return Err("black ice: it is open when it should be shut, or the other way round".into());
    }
    let many = ((row.secs - row.out - LOOKS - FIRST) / EVERY).floor() as i32 + 1;
    if many < 6 || LOOKS + 0.2 > EVERY {
        return Err(format!("black ice: it looks {many} times, and on top of itself"));
    }
    Ok(())
}
