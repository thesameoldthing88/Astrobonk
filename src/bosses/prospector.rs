//! PROSPECTOR-9, Mars: a drill that found something, once, and has not been able to stop since.
//! He goes down, and a mound runs after you; he comes up where you stood and leaves a shaft; and
//! every shaft breathes fire on the last beat of four, so the ground fills up with places that are
//! safe on three. At half health he drills straight through the planet and comes up on the other
//! side of it. So should you: he has run hot, and there he stands.

use super::arena::{Arena, Me};
use super::*;
use crate::content::enemies::BossKind::Prospector9;

pub const PHASES: [Phase; 2] = [
    Phase {
        name: "",
        until: 0.5,
        enter: 1.7,
        moves: &[m(Does::Follow, 0.0, 1.4, 0.0), m(Does::Dig, 0.9, 2.3, 0.0), m(Does::ComeUp, 1.15, 0.45, 2.6)],
        round: 3,
    },
    Phase {
        name: "STRAIGHT THROUGH",
        until: 0.0,
        enter: 1.8,
        moves: &[
            m(Does::Through, 1.6, 1.5, 9.0),
            m(Does::Dig, 0.8, 1.8, 0.0),
            m(Does::ComeUp, 1.0, 0.45, 1.5),
            m(Does::Dig, 0.7, 1.7, 0.0),
            m(Does::ComeUp, 1.0, 0.45, 2.4),
        ],
        round: 5,
    },
];

/// How fast the mound goes (on this side of the world), and how wide it hurts.
const MOUND: (f32, f32) = (10.5, 1.4);
const UP_R: f32 = 3.5;
const DEEP: f32 = 4.6;
/// A shaft: how wide it breathes, how high, and its beat: three of them to stand on it, and the
/// fourth to have gone.
pub const SHAFT: (f32, f32) = (2.3, 6.0);
pub const BEAT: f32 = 0.72;
pub const FIRE_SECS: f32 = 0.55;
const SHAFTS: usize = 9;
/// The great one, that goes all the way.
pub const GREAT: f32 = 3.3;

/// How far the ground is up over him, one for all of it (and more when he is about to come out of
/// it, underneath somebody).
pub fn mound(f: &Fight) -> Option<f32> {
    match (f.step, f.does(Prospector9)) {
        (Step::Strike, Does::Dig) => Some((f.t / 0.22).min(1.0)),
        (Step::Warn, Does::ComeUp) => Some(1.0 + 0.45 * f.through(Prospector9).powi(2)),
        _ => None,
    }
}

/// Is the way through the planet open, and where is this end of it?
pub fn way_through(f: &Fight) -> Option<Vec3> {
    let open = f.does(Prospector9) == Does::Through && matches!(f.step, Step::Strike | Step::Rest);
    open.then_some(f.mark)
}

/// Both ends of it, and how far open each of them is. (It falls in again when he has got his breath
/// back.)
pub fn ways(f: &Fight) -> Option<[(Vec3, f32); 2]> {
    let near = way_through(f)?;
    let ease = |k: f32| k.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * k.clamp(0.0, 1.0));
    let shuts = 1.0 - ease((f.through(Prospector9) - 0.94) / 0.06);
    let (here, there) = if f.step == Step::Strike { (ease(f.t / 0.5), ease((f.t - 0.9) / 0.4)) } else { (shuts, shuts) };
    Some([(near, here), (-near, there)])
}

pub(super) fn begin(me: &mut Me, w: &mut Arena) {
    let here = me.e.dir;
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Enter, _) if me.f.phase == 1 => w.reinforce(here, 6),
        (Step::Warn, Does::Dig | Does::Through) => me.f.mark = here,
        (Step::Strike, Does::Dig) => me.f.aim = here,
        // out on the other side of the world
        (Step::Strike, Does::Through) => me.f.aim = -me.f.mark,
        // where he comes up he leaves a hole
        (Step::Strike, Does::ComeUp) => shaft(me, w),
        _ => {}
    }
}

fn shaft(me: &Me, w: &mut Arena) {
    let mut mine: Vec<(Entity, f32)> = w.shafts.iter().filter(|(_, p)| p.boss == me.id).map(|(e, p)| (e, p.whole)).collect();
    mine.sort_by(|a, b| a.1.total_cmp(&b.1));
    // the oldest falls in
    if mine.len() >= SHAFTS {
        w.commands.entity(mine[0].0).try_despawn();
    }
    w.commands.spawn((dug(me.id, me.f.n, me.f.aim, me.f.clock), StageScoped));
}

/// A shaft. (`t` is the boss's own clock: all of them breathe together. `whole` is when it was dug.)
pub(super) fn dug(boss: Entity, idx: u8, at: Vec3, clock: f32) -> Part {
    Part { boss, idx, role: Role::Shaft, from: at, to: at, t: clock, whole: clock, high: 0.0 }
}

/// The fire that comes out of it: filling up for three beats and a bit, burning for the rest of the
/// fourth.
pub(super) fn breath(p: &Part) -> Option<Threat> {
    let bar = BEAT * 4.0;
    let (at, since) = (Shape::Disc { at: p.to, r: SHAFT.0, hole: 0.0 }, p.t - p.whole);
    let c = p.t.rem_euclid(bar);
    let quiet = bar - FIRE_SECS;
    // (a new one has a whole bar to itself first)
    if since < bar && c > quiet - 0.6 || since < bar && since < c {
        return None;
    }
    Some(if c < quiet { Threat::coming(at, quiet - c, quiet) } else { Threat::during(at) }.high(SHAFT.1).worth(0.8))
}

pub(super) fn tick(me: &mut Me, w: &mut Arena) {
    // what he has dug goes on breathing
    let mut fires: Vec<Threat> = Vec::new();
    for (_, mut p) in &mut w.shafts {
        if p.boss == me.id {
            p.t = me.f.clock;
            fires.extend(breath(&p).filter(|th| th.left <= 0.0));
        }
    }
    for th in fires {
        w.land((me.id, me.kind), me.e.damage, &th, me.f.clock, me.dt);
    }
    let Some(s) = w.nearest(me.e.dir) else { return };
    let to = me.toward(s.dir);
    let radius = w.planet.radius;
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Strike, Does::Follow) => {
            me.turn(to, 2.4);
            if w.arc(me.e.dir, s.dir) > 3.0 {
                me.go(&w.planet, me.kind.def().speed);
            }
        }
        (Step::Strike, Does::Dig) => {
            // Under the ground he follows you. (From the far side he comes straight through: a
            // mound that ran half round the world would be a minute on its way.)
            let far = w.arc(me.f.aim, s.dir);
            let pace = MOUND.0.max((far - 6.0) / me.f.left(me.kind).max(0.3));
            me.f.aim = sphere::step_toward(me.f.aim, s.dir, far.min(pace * me.dt) / radius);
            me.f.way = flat(toward(me.f.aim, s.dir).unwrap_or(me.f.way), me.f.aim);
        }
        (Step::Warn, Does::ComeUp) if me.through() < 0.38 => {
            let far = w.arc(me.f.aim, s.dir);
            me.f.aim = sphere::step_toward(me.f.aim, s.dir, far.min(7.0 * me.dt) / radius);
        }
        (Step::Rest, Does::ComeUp) => {
            me.turn(to, 1.6);
        }
        _ => {}
    }
}

/// Down into the ground, along under it, and up out of it.
pub(super) fn track(f: &Fight) -> (Option<Vec3>, f32) {
    let k = f.through(Prospector9);
    let sinks = |k: f32| -DEEP * k * k;
    match (f.step, f.does(Prospector9)) {
        // out of the ground the first time, with a jolt
        (Step::Enter, _) if f.phase == 0 => (None, -DEEP * (1.0 - (k / 0.5).min(1.0)).powi(2)),
        (Step::Warn, Does::Dig) => (Some(f.mark), sinks(k)),
        (Step::Strike, Does::Dig) => (Some(f.aim), -DEEP),
        (Step::Warn, Does::ComeUp) => (Some(f.aim), -DEEP),
        // up in a hurry, a little hop out of the hole, and down on its lip
        (Step::Strike, Does::ComeUp) => {
            let u = k * 1.4;
            (Some(f.aim), if u < 0.5 { -DEEP * (1.0 - u / 0.5) } else { 4.0 * 1.3 * ((u - 0.5) / 0.9) * (1.0 - (u - 0.5) / 0.9) })
        }
        (Step::Warn, Does::Through) => (Some(f.mark), sinks(k)),
        // (he is on his way: there is a good deal of planet)
        (Step::Strike, Does::Through) => match k < 0.6 {
            true => (Some(f.mark), -DEEP - 6.0 * k),
            false => (Some(f.aim), -DEEP * (1.0 - (k - 0.6) / 0.4)),
        },
        _ => (None, 0.0),
    }
}

/// Nose down when he digs, nose up when he comes out of it.
pub(super) fn facing(f: &Fight, up: Vec3) -> Quat {
    let base = sphere::frame_quat(up, flat(f.way, up));
    let k = f.through(Prospector9);
    let ease = |k: f32| k * k * (3.0 - 2.0 * k);
    let nose = match (f.step, f.does(Prospector9)) {
        (Step::Warn, Does::Dig | Does::Through) => -ease((k / 0.35).min(1.0)),
        (Step::Strike, Does::Dig) => 0.0,
        (Step::Strike, Does::Through) => if k < 0.6 { -1.0 } else { 1.0 },
        (Step::Warn, Does::ComeUp) => 1.0,
        (Step::Strike, Does::ComeUp) => 1.0 - ease(((k - 0.45) / 0.55).clamp(0.0, 1.0)),
        (Step::Rest, Does::Through) => 1.0 - ease((f.t / 0.5).min(1.0)),
        (Step::Enter, _) if f.phase == 0 => 1.0 - ease(((k - 0.45) / 0.4).clamp(0.0, 1.0)),
        _ => 0.0,
    };
    base * Quat::from_rotation_x(nose * 1.35)
}

pub(super) fn threats(f: &Fight, dir: Vec3, out: &mut Vec<Threat>) {
    let (left, whole) = (f.left(Prospector9), f.whole(Prospector9));
    match (f.step, f.does(Prospector9)) {
        // the mound
        (Step::Strike, Does::Dig) => out.push(Threat::during(Shape::Disc { at: dir, r: MOUND.1, hole: 0.0 }).high(1.0).worth(0.6)),
        (Step::Warn, Does::ComeUp) => out.push(Threat::once(Shape::Disc { at: f.aim, r: UP_R, hole: 0.0 }, left, whole).worth(1.3).throws(10.0, 5.0)),
        _ => {}
    }
}

/// Every machine, for the bodies it moves (the host all of them, a joiner his own): whoever steps
/// into the great shaft falls through the planet and comes up out of the other side of it.
pub fn ride(
    fights: Query<(&Boss, &Fight)>,
    planet: Res<CurrentPlanet>,
    mut people: Query<(&mut Player, Option<&PlayerState>)>,
    mut ledger: ResMut<Ledger>,
) {
    for (_, f) in fights.iter().filter(|(b, _)| b.kind == Prospector9) {
        let Some(mouth) = way_through(f) else { continue };
        for (mut p, ps) in &mut people {
            if ps.is_some_and(|ps| ps.dead) || p.height > 1.2 || sphere::arc_dist(p.dir, mouth, planet.radius) > GREAT * 0.8 {
                continue;
            }
            // he keeps the way he was going, and his feet are toward the ground there too
            let (dir, vel) = (p.dir, p.vel_t);
            let across = p.facing.cross(dir).try_normalize().unwrap_or_else(|| sphere::tangent_frame(dir).0);
            let over = Quat::from_axis_angle(across, std::f32::consts::PI);
            // (out beside him, and not on top of him)
            let off = flat(over * p.facing, -mouth);
            p.dir = sphere::offset_dir(-mouth, off, GREAT + 1.5, planet.radius);
            p.facing = flat(over * p.facing, p.dir);
            p.vel_t = flat(over * vel, p.dir) * vel.length().min(6.0);
            (p.vel_r, p.height, p.grounded, p.rising) = (RIDE_UP_VEL, 0.1, false, false);
            ledger.rode += 1;
        }
    }
}

/// The picture of the machine he sits at: it goes black as the hole swallows him, and opens on him
/// coming up out of the ground on the other side. (A camera that swings half round a world in half a
/// second shows nobody anything.)
pub fn blink(
    mut curtain: ResMut<crate::curtain::Curtain>,
    mut cam: ResMut<crate::player::CamRig>,
    fights: Query<(&Boss, &Fight)>,
    me: Query<&Player, With<crate::player::LocalPlayer>>,
    mut last: Local<Option<Vec3>>,
) {
    let Ok(p) = me.single() else {
        *last = None;
        return;
    };
    let was = last.replace(p.dir);
    let open = fights.iter().any(|(b, f)| b.kind == Prospector9 && way_through(f).is_some());
    if open && was.is_some_and(|was| was.dot(p.dir) < -0.5) {
        curtain.slam();
        // a cut, and not a journey: it stands behind him there as if it had always stood there
        cam.last_body = None;
        cam.forward = p.facing;
    }
}
