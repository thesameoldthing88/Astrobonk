//! THE BALLOON DOG, Pebble: eight balloons, squeaking. It would only like to play. It comes in long
//! floating bounds, and when it is beside itself it goes round after its own tail.
//!
//! * EVERY ONE YOU POP goes off with a bang that throws everybody back, you and all of its friends; it
//!   says so first (it swells, and squeaks). After that it is smaller, and faster.
//! * AT THE LAST BUT TWO its knot comes undone, and it flies round the world for ten seconds with that
//!   noise. Then it lies there, flat. It breathes out once more.
//!
//! Its health is the air in it: an eighth to a balloon (`line`), and none of it goes below where the
//! next one bursts. `extra` counts the ones that are gone. Its body is `rig::balloon`.

use super::arena::{Arena, Me};
use super::noise::{At, Note};
use super::*;
use crate::bits::{hash, Bit, Bits, Shape as Form, CREAM, WHITE_HOT};
use crate::content::enemies::BossKind::BalloonDog;
use std::f32::consts::{PI, TAU};

const fn bound(warn: f32, rest: f32) -> Move {
    m(Does::Bound, warn, 0.10, rest)
}
const fn tail(warn: f32, strike: f32, rest: f32) -> Move {
    m(Does::Tail, warn, strike, rest)
}

/// Three bounds and the tail, at three paces: which of them goes by how many have burst (`begin`). And
/// the bang.
const PLAYS: [Move; 13] = [
    bound(1.34, 0.40), bound(1.34, 0.40), bound(1.34, 0.55), tail(0.95, 1.5, 1.9),
    bound(1.12, 0.28), bound(1.12, 0.28), bound(1.12, 0.42), tail(0.85, 1.5, 1.6),
    bound(0.94, 0.18), bound(0.94, 0.18), bound(0.94, 0.30), tail(0.75, 1.4, 1.4),
    m(Does::Pop, 0.65, 0.12, 0.55),
];
const POP: u8 = 12;

pub const PHASES: [Phase; 2] = [
    Phase { name: "", until: 0.25, enter: 2.2, moves: &PLAYS, round: 12 },
    // (it says so itself)
    Phase { name: "", until: 0.0, enter: 1.9, moves: &[m(Does::Loose, 0.9, LOOSE, FLAT)], round: 1 },
];

/// How long it flies about, how long it lies there, and when it breathes out.
pub const LOOSE: f32 = 10.0;
pub const FLAT: f32 = 4.0;
pub const SIGHS: f32 = 1.9;

/// How many of them there were, and how many of those burst before the knot goes.
const BALLOONS: f32 = 8.0;
const BURST: f32 = 6.0;

/// Where it comes down; how high it goes on the way, and what of the bound it only crouches for.
const LAND_R: f32 = 2.7;
const BOUNDS: f32 = 3.6;
pub const CROUCH: f32 = 0.26;
/// Round after its tail: how far out it sweeps, how fast, and how small the ring it runs is.
const SWEEP: f32 = 4.2;
const TURNS: f32 = 1.55;
const RING: f32 = 1.5;
/// How far the bang goes.
pub const BANG: f32 = 6.0;
/// How fast it gets away (m/s), and how near one must not be to it then.
const FAST: f32 = 22.0;
const NEAR: f32 = 1.7;

/// How many of them have burst.
pub fn burst(f: &Fight) -> usize {
    (f.extra.max(0.0) as usize).min(BURST as usize)
}

/// How big it still is.
pub fn size(f: &Fight) -> f32 {
    1.0 - 0.045 * burst(f) as f32
}

/// The share of its health at which the next one goes.
fn line(f: &Fight) -> f32 {
    let gone = burst(f) as f32;
    if gone < BURST { 1.0 - (gone + 1.0) / BALLOONS + 0.004 } else { PHASES[0].until }
}

pub(super) fn begin(me: &mut Me, w: &mut Arena) {
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Enter, _) if me.f.phase > 0 => me.f.extra = BURST,
        (Step::Warn, does @ (Does::Bound | Does::Tail)) => {
            // (its pace is how little of it there is)
            let pace = (burst(me.f) / 2).min(2) as u8;
            let at = me.f.at % 4 + 4 * pace;
            if at != me.f.at {
                me.f.call(at);
                return;
            }
            me.f.mark = me.e.dir;
            if does == Does::Bound {
                if let Some(s) = w.nearest(me.e.dir) {
                    // it is a balloon: it does not get far on one bound
                    let on = w.ahead(&s, 0.35);
                    let far = w.arc(me.e.dir, on);
                    me.f.aim = if far > 15.0 { sphere::step_toward(me.e.dir, on, 13.0 / w.planet.radius) } else { on };
                }
            }
        }
        (Step::Strike, Does::Pop) => me.f.extra = burst(me.f) as f32 + 1.0,
        // away it goes, and nobody knows where to
        (Step::Strike, Does::Loose) => {
            let way = Quat::from_axis_angle(me.e.dir, rand::thread_rng().gen_range(-0.7..0.7)) * me.f.way;
            (me.f.mark, me.f.aim) = (me.e.dir, way);
        }
        (Step::Rest, Does::Loose) => me.f.mark = me.e.dir,
        _ => {}
    }
}

pub(super) fn tick(me: &mut Me, w: &mut Arena) {
    let does = me.f.does(me.kind);
    // one of them has had enough: as soon as it is on the ground
    if me.f.phase == 0 && me.f.step != Step::Enter && does != Does::Pop && burst(me.f) < BURST as usize && me.e.hp <= me.e.max_hp * line(me.f) + 0.5 {
        let down = !matches!((me.f.step, does), (Step::Warn, Does::Bound)) || me.through() < CROUCH * 0.6;
        if down {
            me.f.call(POP);
            return;
        }
    }
    let to = w.nearest(me.e.dir).map(|s| (me.toward(s.dir), s));
    match (me.f.step, does) {
        (Step::Enter, _) | (Step::Rest, Does::Bound) | (Step::Warn, Does::Pop) => {
            if let Some((to, _)) = to {
                me.turn(to, 3.0);
            }
        }
        (Step::Warn, Does::Bound) => {
            if let Some((_, s)) = to.filter(|_| me.through() < CROUCH) {
                let on = w.ahead(&s, 0.35);
                let far = w.arc(me.f.aim, on);
                if w.arc(me.f.mark, on) < 15.0 {
                    me.f.aim = sphere::step_toward(me.f.aim, on, far.min(10.0 * me.dt) / w.planet.radius);
                }
            }
            if let Some(to) = toward(me.e.dir, me.f.aim) {
                me.turn(to, 7.0);
            }
        }
        // the air goes out of it, and there is a bar that says so
        (Step::Strike, Does::Loose) => {
            let left = PHASES[0].until * (1.0 - 0.94 * me.f.t / LOOSE);
            me.e.hp = me.e.hp.min(me.e.max_hp * left).max(1.0);
        }
        // that was all of it
        (Step::Rest, Does::Loose) if me.f.t > FLAT - 0.25 && me.e.hp > 0.0 => {
            let from = to.map(|(_, s)| s.id);
            w.hits.write(HitMsg { source: from, target: me.id, amount: me.e.max_hp, crit: false, knock: Vec3::ZERO, by: HitBy::Other });
        }
        _ => {}
    }
}

/// Where it is, so many seconds after the knot went; how high; and which way it is going.
pub fn flight(f: &Fight, radius: f32) -> (Vec3, f32, Vec3) {
    let at = |t: f32| {
        // (it splutters before it goes, and it runs out)
        let t = t.clamp(0.0, LOOSE);
        let run = t - 0.35 * (1.0 - (-t / 0.35).exp());
        let end = (t - (LOOSE - 2.4)).max(0.0);
        let far = FAST * (run - 0.21 * end * end);
        let (on, way) = walked(f.mark, f.aim, far, radius);
        let side = way.cross(on);
        let off = (6.5 * (1.9 * t).sin() + 2.8 * ((4.7 * t + 0.4).sin() - 0.4f32.sin())) * (t / 1.2).min(1.0);
        (on + side * off / radius).normalize()
    };
    let (dir, next) = (at(f.t), at(f.t + 0.05));
    let down = 1.0 - ((f.t - (LOOSE - 1.5)) / 1.5).clamp(0.0, 1.0).powi(2);
    let high = ((f.t / 0.7).min(1.0) * (2.5 + 2.1 * (2.3 * f.t + 0.6).sin() + 0.9 * (5.1 * f.t).sin()) * down).max(0.0);
    (dir, high, toward(dir, next).unwrap_or_else(|| flat(f.aim, dir)))
}

pub(super) fn track(f: &Fight, planet: &CurrentPlanet) -> (Option<Vec3>, f32) {
    match (f.step, f.does(BalloonDog)) {
        (Step::Warn, Does::Bound) => {
            // (up at once, and then it takes its time)
            let u = ((f.through(BalloonDog) - CROUCH) / (1.0 - CROUCH)).max(0.0);
            (Some(f.mark.slerp(f.aim, u * u * (3.0 - 2.0 * u)).normalize()), BOUNDS * (1.0 - (2.0 * u - 1.0).abs().powf(2.4)))
        }
        (Step::Strike, Does::Bound) => (Some(f.aim), 0.0),
        (Step::Warn | Step::Strike, Does::Tail) => {
            let (x, z) = sphere::tangent_frame(f.mark);
            let out = if f.step == Step::Warn { f.through(BalloonDog) } else { 1.0 };
            let (s, c) = round(f).sin_cos();
            (Some(sphere::offset_dir(f.mark, x * c + z * s, RING * out * out, planet.radius)), 0.0)
        }
        (Step::Strike, Does::Loose) => {
            let (dir, high, _) = flight(f, planet.radius);
            (Some(dir), high)
        }
        _ => (None, 0.0),
    }
}

/// How far round after its own tail it is.
fn round(f: &Fight) -> f32 {
    let full = TURNS * TAU;
    match f.step {
        Step::Warn => full * 0.5 * f.t * f.t / f.whole(BalloonDog).max(0.1),
        _ => full * (0.5 * f.doing(BalloonDog).warn + f.t),
    }
}

pub(super) fn facing(f: &Fight, up: Vec3, planet: &CurrentPlanet) -> Quat {
    match (f.step, f.does(BalloonDog)) {
        (Step::Warn | Step::Strike, Does::Tail) => {
            // its nose is always where its tail was just now
            let (x, z) = sphere::tangent_frame(f.mark);
            let (s, c) = round(f).sin_cos();
            sphere::frame_quat(up, flat(z * c - x * s, up))
        }
        (Step::Strike, Does::Loose) => {
            let (_, _, way) = flight(f, planet.radius);
            // (tail first, and head over heels)
            sphere::frame_quat(up, flat(way, up)) * Quat::from_rotation_x(0.9 * (f.t * 5.3).sin()) * Quat::from_rotation_z(f.t * 9.0)
        }
        _ => sphere::frame_quat(up, flat(f.way, up)),
    }
}

pub(super) fn threats(f: &Fight, dir: Vec3, planet: &CurrentPlanet, out: &mut Vec<Threat>) {
    let (left, whole) = (f.left(BalloonDog), f.whole(BalloonDog));
    match (f.step, f.does(BalloonDog)) {
        (Step::Warn, Does::Bound) => out.push(Threat::once(Shape::Disc { at: f.aim, r: LAND_R * size(f), hole: 0.0 }, left, whole).high(1.3).throws(8.0, 6.0)),
        (Step::Warn, Does::Tail) => out.push(Threat::coming(Shape::Disc { at: f.mark, r: SWEEP * size(f), hole: 0.0 }, left, whole).high(2.4)),
        (Step::Strike, Does::Tail) => out.push(Threat::during(Shape::Disc { at: f.mark, r: SWEEP * size(f), hole: 0.0 }).high(2.4).worth(0.6).throws(6.0, 9.0)),
        // It does nobody any harm. It only throws them as far as they will go
        (Step::Warn, Does::Pop) => out.push(Threat::once(Shape::Disc { at: dir, r: BANG, hole: 0.0 }, left, whole).high(7.0).worth(0.0).throws(8.5, 15.0)),
        (Step::Strike, Does::Loose) if f.t > 0.5 => {
            if flight(f, planet.radius).1 < 1.8 {
                out.push(Threat::during(Shape::Disc { at: dir, r: NEAR, hole: 0.0 }).high(1.8).worth(0.5).throws(7.0, 9.0));
            }
        }
        _ => {}
    }
}

pub(super) fn guard(f: &Fight, e: &Enemy, g: &mut Guard) {
    match f.phase {
        0 => g.floor = e.max_hp * line(f),
        // (what is left in it comes out by itself; and then there is nothing in it)
        _ if f.is(BalloonDog, Does::Loose, Step::Rest) => g.floor = 0.0,
        _ => g.floor = e.max_hp * 0.01,
    }
    g.take = match (f.step, f.does(BalloonDog)) {
        (Step::Warn | Step::Strike, Does::Pop) => 0.0,
        // (it has fallen over)
        (Step::Rest, Does::Tail) => 1.6,
        _ => 1.0,
    };
}

// ─── what one hears and sees of it ──────────────────────────────────────────

/// Seconds between one of them filling up and the next, when it comes; and the first.
pub const FILLS: (f32, f32) = (0.35, 0.17);

pub(super) fn score(f: &Fight, out: &mut Vec<Note>) {
    use At::{Aim, It};
    let whole = f.whole(BalloonDog);
    // (the less there is of it, the higher it squeaks)
    let up = 1.4 * burst(f) as f32;
    match (f.step, f.does(BalloonDog)) {
        (Step::Enter, _) if f.phase == 0 => {
            out.extend((0..8).map(|i| (FILLS.0 + FILLS.1 * i as f32, Sfx::Squeak, 2.0, -6.0 + 1.5 * i as f32, It)));
            out.push((1.85, Sfx::Boing, -3.0, 5.0, It));
        }
        // it looks round. What was that?
        (Step::Enter, _) => out.extend([(0.35, Sfx::Squeak, 2.0, 9.0, It), (0.95, Sfx::Squeak, 3.0, 12.0, It), (1.45, Sfx::Raspberry, -9.0, 9.0, It)]),
        (Step::Warn, Does::Bound) => out.extend([(0.04, Sfx::Squeak, 0.0, up - 3.0, It), (whole * CROUCH, Sfx::Boing, -4.0, 2.0 + up, It)]),
        (Step::Strike, Does::Bound) => out.extend([(0.0, Sfx::Boing, 2.0, up - 5.0, Aim), (0.02, Sfx::Slam, -9.0, 9.0, Aim), (0.07, Sfx::Squeak, 1.0, up, Aim)]),
        (Step::Warn, Does::Tail) => out.extend((0..5).map(|i| (whole * (0.1 + 0.17 * i as f32), Sfx::Squeak, 1.0, up + 1.5 * i as f32, It))),
        (Step::Strike, Does::Tail) => {
            let n = (whole / 0.22) as usize;
            out.extend((0..n).map(|i| (i as f32 * 0.22, if i % 2 == 0 { Sfx::Whoosh } else { Sfx::Squeak }, 3.0, up + (i % 3) as f32 * 2.0, It)));
        }
        (Step::Rest, Does::Tail) => out.extend([(0.15, Sfx::Boing, -2.0, up - 7.0, It), (0.7, Sfx::Squeak, -4.0, up - 5.0, It)]),
        (Step::Warn, Does::Pop) => out.extend((0..4).map(|i| (0.15 * i as f32, Sfx::Squeak, 3.0, up + 3.0 + 2.5 * i as f32, It))),
        (Step::Strike, Does::Pop) => out.extend([(0.0, Sfx::Bang, 8.0, 0.4 * up, It), (0.0, Sfx::Slam, -4.0, 6.0, It)]),
        (Step::Warn, Does::Loose) => out.extend([(0.0, Sfx::Squeak, 4.0, 13.0, It), (0.30, Sfx::Raspberry, -3.0, 5.0, It)]),
        (Step::Strike, Does::Loose) => {
            // (one breath after another, and each of them lower)
            let n = (whole / 0.62) as usize;
            out.extend((0..n).map(|i| (i as f32 * 0.62, Sfx::Raspberry, 6.0 - 3.0 * i as f32 / n as f32, 6.0 - 13.0 * i as f32 / n as f32 + (i % 3) as f32 * 1.5, It)));
        }
        (Step::Rest, Does::Loose) => out.extend([(0.0, Sfx::Slam, -11.0, 8.0, It), (SIGHS, Sfx::LastBreath, 6.0, 0.0, It)]),
        _ => {}
    }
}

/// The rubber it is made of, and how one sees that a balloon is one.
const RUBBER: Vec3 = Vec3::new(0.05, 0.62, 1.5);

/// What flies: `g` is a step of its fight.
pub(super) fn flies(b: &mut Bits, planet: &CurrentPlanet, g: &Began) -> f32 {
    let (f, up) = (&g.fight, g.dir);
    let foot = planet.surface_point(up);
    let (x, z) = sphere::tangent_frame(up);
    match (f.step, f.does(BalloonDog)) {
        (Step::Strike, Does::Bound) => {
            let foot = planet.surface_point(f.aim);
            b.ring(foot + f.aim * 0.2, f.aim, LAND_R * 1.3, 0.30, 0.10, CREAM);
            b.dust(foot, f.aim, Vec3::ZERO, 9, 4.6, 0.42);
            0.20
        }
        (Step::Strike, Does::Pop) => {
            let mid = foot + up * 1.7;
            b.add(Bit::new(Form::Burst { points: 11 }, mid, up, 4.2, 0.24, WHITE_HOT).to(CREAM));
            b.ring(foot + up * 0.3, up, BANG, 0.30, 0.16, WHITE_HOT);
            for i in 0..26u32 {
                let (a, q) = (hash(i, 31) * TAU, hash(i, 32));
                let out = (x * a.cos() + z * a.sin()) * (0.5 + 0.5 * q) + up * (hash(i, 33) * 1.4 - 0.2);
                b.add(Bit::new(Form::Chip, mid + out * 0.4, up, 0.16 + 0.26 * q * q, 0.9 + 0.7 * q, RUBBER).vel(out * (9.0 + 9.0 * q)).drag(1.8).falls(11.0).spin(a, 12.0 - 24.0 * q));
            }
            b.dust(foot, up, Vec3::ZERO, 14, 11.0, 0.5);
            0.5
        }
        (Step::Rest, Does::Tail) => {
            // round its head they go, as they do
            b.dust(foot, up, Vec3::ZERO, 6, 3.0, 0.4);
            0.12
        }
        (Step::Rest, Does::Loose) => {
            b.dust(foot, up, Vec3::ZERO, 7, 2.2, 0.4);
            0.08
        }
        _ => 0.0,
    }
}

/// What it gives off while it is at it: so many bits this frame.
pub(super) fn trails(b: &mut Bits, n: usize, rng: &mut impl Rng, e: &Enemy, f: &Fight, tf: &Transform) {
    let up = e.dir;
    for _ in 0..n {
        let a = rng.gen_range(0.0..TAU);
        let (x, z) = sphere::tangent_frame(up);
        let out = x * a.cos() + z * a.sin();
        match (f.step, f.does(BalloonDog)) {
            // all that air
            (Step::Strike, Does::Loose) => {
                let back = tf.rotation * Vec3::Z;
                b.puff(tf.translation + back * 1.4, up, back * 9.0 + out * 1.6, rng.gen_range(0.22..0.50), 0.55);
            }
            (Step::Warn, Does::Loose) if f.t > 0.3 => {
                let back = tf.rotation * Vec3::new(0.0, 0.8, 1.0);
                b.puff(tf.translation + back * 1.0 + up * 0.2, up, back * 6.0 + out, rng.gen_range(0.16..0.34), 0.45);
            }
            (Step::Rest, Does::Loose) if (SIGHS..SIGHS + 0.5).contains(&f.t) => {
                b.puff(tf.translation - up * 0.9 + out * 0.8, up, out * 0.9 + up * 0.7, 0.22, 0.9);
            }
            _ => {}
        }
    }
}

/// Rules-check: it takes eight, and the last thing it does is fly.
pub(super) fn self_check() -> Result<(), String> {
    let mut f = Fight { step: Step::Warn, ..Fight::new(Vec3::Y, Vec3::NEG_Z) };
    let mut last = 1.0;
    for gone in 0..=6 {
        f.extra = gone as f32;
        let l = line(&f);
        if l >= last || l < PHASES[0].until {
            return Err(format!("the Balloon Dog's balloon no. {} goes at {l:.3} of its health", gone + 1));
        }
        last = l;
    }
    // where it flies to is one line, and it ends on the ground
    let radius = crate::content::planets::PlanetKind::Pebble.def().radius;
    let mut g = Fight { phase: 1, at: 0, step: Step::Strike, aim: Vec3::NEG_Z, ..Fight::new(Vec3::Y, Vec3::NEG_Z) };
    let (mut was, mut went, mut low) = (Vec3::Y, 0.0, 0);
    for i in 1..=300 {
        g.t = LOOSE * i as f32 / 300.0;
        let (dir, high, way) = flight(&g, radius);
        let gone = sphere::arc_dist(was, dir, radius);
        if gone > 1.9 || !way.is_finite() || !high.is_finite() {
            return Err(format!("the Balloon Dog jumps {gone:.1} m at {:.2} s", g.t));
        }
        (was, went, low) = (dir, went + gone, low + i32::from(high < 1.8));
    }
    if went < TAU * radius || low < 60 || flight(&g, radius).1 > 0.01 {
        return Err(format!("the Balloon Dog goes {went:.0} m in all, is low for {low} of 300, and ends {:.1} m up", flight(&g, radius).1));
    }
    let _ = PI;
    Ok(())
}
