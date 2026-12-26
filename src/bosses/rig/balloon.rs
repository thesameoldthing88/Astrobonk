//! How THE BALLOON DOG carries itself: like something with nothing in it but air. It takes its time at
//! the top of a bound, it squashes where it comes down, and it does not know which of its legs are
//! still there.

use super::*;
use crate::bosses::balloon::{burst, size, CROUCH, FILLS, FLAT, LOOSE, SIGHS};
use crate::horde::toys::balloon::*;
use BossKind::BalloonDog as Kind;

const BODY_AT: usize = 0;
const BODY_TILT: usize = 1;
const HEAD_TILT: usize = 2;
/// Its tail: to its left, down.
const WAG: usize = 3;
/// How far forward its legs are, in front and behind; how far out to the sides.
const LEGS: usize = 4;
const SIZE: usize = 5;
/// How many of them are blown up, how far the next one is swollen, how much is left of the air.
const AIR: usize = 6;
const EARS: usize = 7;

/// How high its middle is when it stands.
const STANDS: f32 = 1.92;

/// How it stands on what it has: how high, and how it leans.
fn stood(gone: usize) -> (f32, Vec3) {
    match gone {
        0 | 1 => (STANDS, Vec3::ZERO),
        2 | 3 => (STANDS - 0.08, v(-0.07, 0.0, -0.13)),
        4 => (STANDS - 0.16, v(0.05, 0.0, 0.06)),
        5 => (1.20, v(-0.46, 0.0, -0.10)),
        _ => (THICK, Vec3::ZERO),
    }
}

pub fn stance(f: &Fight, l: &Look) -> Stance {
    let mut s = Stance::default();
    let (t, u) = (f.t, f.through(Kind));
    let gone = burst(f);
    let (high, lean) = stood(gone);
    let round = (-l.man.x).atan2(-l.man.z).clamp(-1.1, 1.1);
    let ring = |t: f32, rate: f32, hz: f32| if t < 0.0 { 0.0 } else { (-rate * t).exp() * (hz * t).cos() };
    // (it cannot keep still, and it is not heavy enough to)
    let float = (l.now * 3.1).sin();
    s[SIZE] = Vec3::ONE;
    s[BODY_AT] = v(0.0, high + 0.05 * float, 0.0);
    s[BODY_TILT] = lean + v(0.02 * float, 0.0, 0.03 * (l.now * 2.3).sin());
    s[HEAD_TILT] = v(0.04 * (l.now * 2.7).sin(), round, 0.10 * (l.now * 1.7).sin());
    s[WAG] = v(0.65 * (l.now * 11.0).sin(), 0.0, 0.0);
    s[AIR] = v(20.0, 0.0, 1.0);
    match (f.step, f.does(Kind)) {
        // somebody is blowing it up
        (Step::Enter, _) if f.phase == 0 => {
            let n = (t - FILLS.0) / FILLS.1;
            s[AIR].x = n;
            let up = span(n, 1.0, 5.0);
            s[BODY_AT].y = THICK * (0.3 + 0.7 * span(n, 0.0, 1.0)) + (STANDS - THICK) * up;
            s[BODY_TILT] = v(0.0, 0.0, 0.05 * (t * 40.0).sin() * f32::from(n > 0.0 && n < 8.0));
            // and it shakes itself, from the nose to the tail
            let shake = span(t, 1.72, 1.80) * (1.0 - span(t, 2.02, 2.18));
            s[BODY_TILT].z += 0.30 * shake * (t * 44.0).sin();
            s[HEAD_TILT].z += 0.45 * shake * (t * 44.0 + 0.9).sin();
        }
        // what was that, behind me?
        (Step::Enter, _) => {
            let looks = span(t, 0.30, 0.62) * (1.0 - span(t, 1.45, 1.8));
            s[HEAD_TILT] = v(-0.10 * looks, 2.75 * looks + round * (1.0 - looks), 0.16 * looks * (t * 9.0).sin());
            s[BODY_TILT].z += 0.05 * (t * 50.0).sin() * span(t, 1.0, 1.4);
            s[WAG] = v(0.25 * (t * 38.0).sin() * span(t, 0.8, 1.2), -0.30 * looks, 0.0);
            s[SIZE] = Vec3::splat(1.0 + 0.06 * span(t, 1.2, 1.9));
        }
        (Step::Warn, Does::Bound) => {
            let sits = (u / CROUCH).min(1.0);
            let down = (sits * PI).sin();
            let x = ((u - CROUCH) / (1.0 - CROUCH)).max(0.0);
            let air = (x * PI).sin().max(0.0);
            s[BODY_AT].y -= 0.45 * down;
            s[SIZE] = v(1.0 + 0.14 * down - 0.05 * air, 1.0 - 0.20 * down + 0.08 * air, 1.0 + 0.10 * down + 0.05 * air);
            // up on its hind legs, and down on its front ones
            s[BODY_TILT].x += -0.42 * (x * PI).cos() * f32::from(x > 0.0) - 0.10 * down;
            s[LEGS] = v(0.95 * air, -0.95 * air, 0.30 * air);
            s[EARS].x = 0.9 * air * (1.0 - x) - 0.7 * air * x;
            s[HEAD_TILT].y *= 1.0 - air;
        }
        (Step::Strike | Step::Rest, Does::Bound) => {
            let since = if f.step == Step::Strike { t } else { f.doing(Kind).strike + t };
            let k = ring(since, 6.0, 17.0);
            s[BODY_AT].y -= 0.42 * k.max(0.0);
            s[SIZE] = v(1.0 + 0.20 * k, 1.0 - 0.26 * k, 1.0 + 0.16 * k);
            s[LEGS] = v(0.30 * k, -0.30 * k, 0.45 * k);
            s[EARS].x = -0.6 * k;
        }
        (Step::Warn | Step::Strike, Does::Tail) => {
            let k = if f.step == Step::Warn { ease(u) } else { 1.0 };
            let run = (l.now * 23.0).sin();
            s[BODY_TILT] = v(0.0, 0.0, 0.34 * k) + lean;
            s[BODY_AT].y += 0.14 * k * run.abs();
            s[HEAD_TILT] = v(0.10, 1.15 * k, 0.35 * k);
            s[WAG] = v(-0.8 * k, 0.4 * k, 0.0);
            s[LEGS] = v(0.6 * k * run, -0.6 * k * run, 0.12 * k);
            s[EARS].x = -0.6 * k;
        }
        // down it goes, and it lies there with its legs out
        (Step::Rest, Does::Tail) => {
            let whole = f.whole(Kind);
            let over = span(t, 0.0, 0.22) * (1.0 - span(t, whole - 0.45, whole - 0.12));
            s[BODY_AT].y = high + (THICK + 0.10 - high) * over + 0.20 * ring(t - 0.22, 6.0, 20.0).max(0.0) * over;
            s[BODY_TILT] = lean + v(0.0, 0.0, 1.42 * over + 0.07 * ring(t - 0.22, 4.0, 18.0));
            s[LEGS] = v(0.35 * over, -0.35 * over, 0.10);
            s[HEAD_TILT] = v(0.05, 0.6 * (t * 4.3).sin() * over + round * (1.0 - over), 0.35 * (t * 4.3).cos() * over);
            s[WAG].x *= 1.0 - over;
        }
        // tight, tighter
        (Step::Warn, Does::Pop) => {
            let shivers = (t * 62.0).sin() * (0.3 + 0.7 * u);
            s[AIR].y = ease(u) + 0.10 * shivers;
            s[BODY_TILT] += v(0.03 * shivers, 0.0, 0.05 * shivers);
            s[HEAD_TILT] = v(-0.12, round + 0.10 * shivers, 0.0);
            s[SIZE] = v(1.0 + 0.05 * u, 1.0 + 0.05 * u, 1.0 + 0.05 * u);
            s[WAG].x = 0.0;
        }
        (Step::Strike | Step::Rest, Does::Pop) => {
            let since = if f.step == Step::Strike { t } else { f.doing(Kind).strike + t };
            let k = ring(since, 5.0, 19.0);
            s[SIZE] = v(1.0 - 0.18 * k, 1.0 + 0.16 * k, 1.0 - 0.18 * k);
            s[BODY_AT].y += 0.9 * knock(since, 4.0) * (1.0 - knock(since, 16.0)) * 1.6;
            s[BODY_TILT].x -= 0.35 * k;
            s[HEAD_TILT] = v(-0.35 * knock(since, 4.0), round, 0.25 * k);
        }
        (Step::Warn, Does::Loose) => {
            let shivers = (t * 66.0).sin();
            s[SIZE] = Vec3::splat(1.08 + 0.05 * u + 0.02 * shivers);
            s[BODY_AT].y += 0.55 * u * u + 0.04 * shivers;
            s[BODY_TILT] = v(-0.20 * u + 0.05 * shivers, 0.0, 0.07 * shivers);
            s[HEAD_TILT] = v(-0.2 * u, 0.0, 0.10 * shivers);
            s[WAG] = v(0.5 * (t * 47.0).sin(), -0.8 * u, 0.0);
        }
        (Step::Strike, Does::Loose) => {
            let left = 1.0 - t / LOOSE;
            let flaps = (l.now * 31.0).sin();
            // (it flies about its own middle)
            s[BODY_AT] = v(0.0, 0.6 * Kind.def().scale, 0.0);
            s[BODY_TILT] = v(0.06 * flaps, 0.08 * (l.now * 23.0).sin(), 0.0);
            s[AIR].z = 0.42 + 0.58 * left;
            s[SIZE] = v(1.0 - 0.10 * (1.0 - left), 1.0 - 0.10 * (1.0 - left), 1.12 + 0.10 * flaps * (1.0 - left));
            s[HEAD_TILT] = v(-0.30, 0.25 * flaps, 0.0);
            s[WAG] = v(0.9 * flaps, 0.9, 0.0);
        }
        // flat. It breathes out once more
        (Step::Rest, Does::Loose) => {
            let _ = FLAT;
            let breath = ((t - SIGHS) / 1.1).clamp(0.0, 1.0);
            let swells = span(t, SIGHS - 0.55, SIGHS) * (1.0 - span(t, SIGHS, SIGHS + 0.9));
            s[BODY_AT] = v(0.0, 0.3, 0.0);
            s[AIR] = v(20.0, 0.0, 0.42 * (1.0 - span(t, 0.0, 0.30)));
            s[SIZE] = v(1.0 + 0.03 * swells, 1.0 + 3.4 * swells, 1.0 + 0.03 * swells - 0.02 * breath);
            s[BODY_TILT] = Vec3::ZERO;
        }
        _ => {}
    }
    if l.flinch > 0.0 {
        s[SIZE] *= 1.0 + 0.05 * l.flinch;
    }
    s
}

pub fn solve(f: &Fight, l: &Look, s: &Stance, out: &mut Vec<Xf>) {
    let none = Vec3::splat(0.001);
    *out = vec![Xf::new(Transform::from_scale(none)); COUNT];
    let gone = burst(f);
    let air = s[AIR].z.max(0.0);
    let big = size(f) * air;
    let flat = f.is(Kind, Does::Loose, Step::Rest);
    let coming = f.phase == 0 && f.step == Step::Enter;
    // which of them are there, and how full
    let order = |piece: usize| [BODY, LEG[2], LEG[3], LEG[0], LEG[1], HEAD, EAR[0], EAR[1]].iter().position(|p| *p == piece).unwrap_or(0) as f32;
    let full = |piece: usize| {
        let i = GOES.iter().position(|p| *p == piece);
        if i.is_some_and(|i| i < gone) {
            return 0.0;
        }
        let blown = if coming {
            let k = s[AIR].x - order(piece);
            // (a breath too much, and back)
            if k <= 0.0 { 0.0 } else { (k / 0.7).min(1.0) * (1.0 + 0.30 * (-(k - 0.7).max(0.0) * 4.0).exp() * f32::from(k > 0.5)) }
        } else {
            1.0
        };
        blown * if i == Some(gone) { 1.0 + 0.75 * s[AIR].y } else { 1.0 }
    };
    let place = |tf: Transform, k: f32| Xf::new(if k * big < 0.02 { Transform::from_scale(none) } else { tf.with_scale(s[SIZE] * (k * big)) });
    let body = at(v(s[BODY_AT].x, s[BODY_AT].y * if f.is(Kind, Does::Loose, Step::Strike) { 1.0 } else { size(f) }, s[BODY_AT].z), tilt(s[BODY_TILT]));
    // (where something is twisted on to it goes with its size)
    let on = |p: Vec3| body * (p * s[SIZE] * big.max(0.01));
    let there = if flat { 0.0 } else { 1.0 };
    out[BODY] = place(body, full(BODY) * there);
    for (i, (side, front)) in [(-1.0f32, true), (1.0, true), (-1.0, false), (1.0, false)].into_iter().enumerate() {
        let swing = if front { s[LEGS].x } else { s[LEGS].y };
        let q = body.rotation * Quat::from_rotation_z(side * (0.10 + s[LEGS].z)) * Quat::from_rotation_x(swing);
        out[LEG[i]] = place(at(on(v(0.44 * side, -0.38, if front { -0.98 } else { 0.98 })), q), full(LEG[i]) * there);
    }
    let head = at(on(v(0.0, 0.40, -1.24)), body.rotation * tilt(s[HEAD_TILT]));
    out[HEAD] = place(head, full(HEAD) * there);
    for (i, side) in [(0, -1.0f32), (1, 1.0)] {
        let q = Quat::from_rotation_z(-side * (0.42 + 0.05 * (l.now * 5.0 + side).sin())) * Quat::from_rotation_x(0.35 + s[EARS].x);
        out[EAR[i]] = place(at(head * (v(0.32 * side, 1.22, 0.34) * s[SIZE] * big.max(0.01)), head.rotation * q), full(EAR[i]) * there);
    }
    out[TAIL] = place(at(on(v(0.0, 0.18, 1.36)), body.rotation * Quat::from_rotation_y(s[WAG].x) * Quat::from_rotation_x(-0.35 + s[WAG].y)), full(BODY) * there);
    // what it is without
    let skin = if flat { 1.0 - air / 0.42 * 0.7 } else if coming { 1.0 - span(s[AIR].x, 0.0, 0.8) } else { 0.0 };
    if skin > 0.02 {
        let k = if flat { 0.94 } else { 1.0 };
        out[RAG] = Xf::new(Transform::from_scale(v(k * skin, if flat { s[SIZE].y } else { 1.0 }, k * skin)));
    }
}

pub(super) fn holds(piece: usize) -> Holds {
    match piece {
        RAG => Holds::Leg,
        i if LEG.contains(&i) => Holds::Leg,
        BODY => Holds::Trunk,
        _ => Holds::Arm,
    }
}
