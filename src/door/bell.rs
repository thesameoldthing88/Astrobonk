//! What the door sounds like. Its bell first: the two notes of every front door there is, with a
//! planet to ring in.
//!
//! It is the real thing. A plunger on a spring throws itself at one steel bar and falls back
//! against another; the bars hang by the two places where they do not move, in front of a box cut to
//! their length, so the low note of each sings for seconds and everything above it is gone at once.
//! That is the *ding*. It is an ordinary doorbell in somebody's hall, and it stays one: what is not
//! ordinary is how long there is nothing else. The notes go off both ways round the world and come
//! home together ([`super::ROUND`]), dull, one half in either ear; and under the second of them the
//! world itself has begun to hum, because a ball of rock has its notes as well.
//!
//! One sound on every world and in no key but its own (`sfx::Row::tuned`), or it would not be the
//! same bell. Nobody has recorded any of these yet. No Bevy in here (`synth`).

use super::{DONG, ROUND};
use crate::synth::*;
use std::f32::consts::PI;

/// The two bars: E and the C under it. Down a third is what "somebody is at the door" sounds like,
/// from Vienna to Vermont.
const DING: f32 = 76.0;
const DEEP: f32 = 72.0;

/// How a bar rings that is free at both ends: how high, how loud and for how long. The box behind
/// it is why the first is so much longer than the rest.
const BAR: [Mode; 5] = [Mode(1.0, 1.0, 3.6), Mode(2.756, 0.40, 1.10), Mode(5.404, 0.24, 0.40), Mode(8.933, 0.13, 0.16), Mode(13.34, 0.07, 0.08)];
/// And how a planet does: the four lowest notes of a ball. (It is how they weigh them.)
const BALL: [Mode; 4] = [Mode(1.0, 1.0, 5.0), Mode(1.51, 0.55, 4.0), Mode(2.09, 0.30, 3.2), Mode(2.71, 0.12, 2.6)];

/// Noise through one band, over in `secs`.
fn tick(secs: f32, seed: u32, fc: f32, q: f32) -> Vec<f32> {
    let (mut r, mut f) = (Rand::new(seed), Svf::default());
    sound(secs, |t| f.run(r.noise(), fc, q).bp * ramp(t, 0.0004) * fall(t, secs * 0.8))
}

fn mono(x: Vec<f32>, fc: f32) -> Vec<f32> {
    let mut p = (Pole::default(), Pole::default());
    x.into_iter().map(|x| p.1.lp(p.0.lp(x, fc), fc)).collect()
}

/// One bar, and the plunger that has just hit it.
fn bar(note: f32, hard: f32, seed: u32, secs: f32) -> Take {
    let f = hz(note);
    let mut t = Take::new(secs);
    // (no bar is the same all the way through, so it is two notes a hair apart, and it breathes)
    for (off, pan, g) in [(1.0, -0.12, 0.74), (1.00045, 0.45, 0.26)] {
        t.add(&Strike { f: f * off, modes: &BAR, mallet: 0.35 / hard, drop: 0.0, drop_ms: 1.0 }.ring(secs), 0.004, g, pan);
    }
    // the plunger has a nylon tip, and the box is a box
    t.add(&tick(0.012, seed, 3100.0, 1.6), 0.0, 0.30 * hard, 0.0);
    t.add(&Strike { f: 236.0, modes: &[Mode(1.0, 1.0, 0.09), Mode(1.62, 0.5, 0.06)], mallet: 1.4, drop: 0.25, drop_ms: 9.0 }.ring(0.14), 0.0, 0.34 * hard, 0.0);
    t
}

/// Ding, dong. He throws himself at the first and only falls against the second.
fn ding_dong() -> Take {
    let mut t = Take::new(DONG + 4.0);
    t.lay(&bar(DING, 1.0, 411, 3.8), 0.0, 1.0);
    t.lay(&bar(DEEP, 0.8, 412, 4.0), DONG, 1.06);
    t
}

/// It from further off than one can see: everything above `fc` has stayed on the way.
fn dull(t: &Take, fc: f32, ear: f32) -> Take {
    let (l, r) = (mono(t.l.clone(), fc), mono(t.r.clone(), fc));
    Take { l, r }.swung(ear)
}

/// It goes off both ways round, and both halves come home, each in an ear of its own; and once
/// more, if nobody breathes.
fn round(t: &mut Take, bell: &Take, first: f32) {
    for (at, fc, g) in [(first, 1300.0, 0.20), (first + ROUND, 700.0, 0.07)] {
        for (ear, late) in [(-0.85, 0.0), (0.85, 0.047)] {
            t.lay(&dull(bell, fc, ear), at + late, g);
        }
    }
}

/// The world's own note, which has had to be woken.
fn hum(t: &mut Take, at: f32, g: f32) {
    let secs = 5.5;
    for (off, pan) in [(0.9985, -0.5), (1.0015, 0.5)] {
        let mut x = Strike { f: hz(DEEP - 24.0) * off, modes: &BALL, mallet: 6.0, drop: 0.0, drop_ms: 1.0 }.ring(secs);
        for (i, x) in x.iter_mut().enumerate() {
            *x *= ramp(i as f32 / SR, 0.9);
        }
        t.add(&x, at, g * 0.5, pan);
    }
}

/// There are no walls out here, and this is how far off they are. (A hall swallows a pure note
/// where its echoes happen to meet it upside down. Of sixty-four sizes this one lets both ring.)
fn hall(t60: f32, air: f32) -> Hall {
    Hall::new(53.0, t60, air, 51.0)
}

/// For whoever rang it.
pub fn here(_: u32) -> Take {
    let bell = ding_dong();
    let mut t = Take::new(8.0);
    t.lay(&bell, 0.0, 1.0);
    round(&mut t, &bell, ROUND);
    hum(&mut t, DONG, 0.30);
    t.verb(hall(4.6, 3400.0), 0.34, 2.0).fade(0.0, 2.5)
}

/// For whoever is anywhere else on the planet: no plunger, no box, nothing but the notes, from both
/// sides at once.
pub fn afar(_: u32) -> Take {
    let bell = ding_dong();
    let mut t = Take::new(8.0);
    for (ear, late, g) in [(-0.6, 0.0, 0.62), (0.6, 0.031, 0.55)] {
        t.lay(&dull(&bell, 2300.0, ear), late, g);
    }
    round(&mut t, &bell, ROUND);
    hum(&mut t, DONG, 0.36);
    t.verb(hall(5.2, 2600.0), 0.60, 2.0).fade(0.004, 2.5)
}

/// His thumb on the button: brass, on a spring that has done this before.
pub fn push(v: u32) -> Take {
    let mut t = Take::new(0.12);
    t.add(&tick(0.010, 431 + v, 3900.0, 2.4), 0.0, 0.7, 0.0);
    t.add(&Strike { f: 1480.0 * [1.0, 1.04, 0.97][v as usize % 3], modes: &[Mode(1.0, 1.0, 0.035), Mode(2.3, 0.5, 0.02)], mallet: 0.2, drop: 0.0, drop_ms: 1.0 }.ring(0.06), 0.002, 0.5, 0.0);
    t.add(&tick(0.008, 437 + v, 2300.0, 2.0), 0.034, 0.32, 0.0);
    t
}

/// The latch, and then a hand's breadth of hinge; and it is warm in there.
pub fn ajar(_: u32) -> Take {
    let secs = 3.4;
    let mut t = Take::new(secs);
    let knock = |f: f32, long: f32| Strike { f, modes: &[Mode(1.0, 1.0, long), Mode(1.9, 0.6, long * 0.7), Mode(3.3, 0.35, long * 0.4)], mallet: 0.5, drop: 0.12, drop_ms: 5.0 }.ring(long * 1.5);
    // two bolts: the one in the lock, the one behind the knob
    t.add(&knock(310.0, 0.11), 0.0, 0.75, -0.1);
    t.add(&tick(0.014, 451, 2500.0, 1.4), 0.0, 0.40, -0.1);
    t.add(&knock(225.0, 0.14), 0.15, 0.95, 0.0);
    t.add(&tick(0.010, 452, 1700.0, 1.4), 0.15, 0.40, 0.0);
    // a hinge does not slide, it lets go forty times a second, and what one hears is the door
    let (mut p, mut r, mut a, mut b) = (0.0f32, Rand::new(453), Svf::default(), Svf::default());
    let long = 0.95;
    let creak = sound(long + 0.05, |t| {
        let x = (t / long).min(1.0);
        let f = 36.0 + 34.0 * (x * PI).sin() + 5.0 * (x * 23.0).sin();
        p += f / SR;
        let snap = if p >= 1.0 {
            p = r.range(-0.12, 0.12);
            r.range(0.7, 1.0)
        } else {
            0.0
        };
        let y = a.run(snap * 24.0, 760.0 + 420.0 * (x * PI).sin(), 9.0).bp + 0.5 * b.run(snap * 24.0, 1720.0 + 300.0 * x, 11.0).bp;
        y * ramp(t, 0.12) * (1.0 - ramp(t - long + 0.35, 0.35))
    });
    t.add(&creak, 0.26, 0.34, 0.12);
    // light has no sound, but one would swear to it: the bell's own two notes and the fifth, breathed
    for (k, (note, g)) in [(DEEP - 12.0, 0.9), (DEEP - 5.0, 0.55), (DING, 0.30), (DEEP + 12.0, 0.10)].into_iter().enumerate() {
        let (f, mut o, mut o2) = (hz(note), Osc::at(0.2 * k as f32), Osc::at(0.7 * k as f32));
        let breath = sound(2.8, |t| (o.sine(f) * 0.7 + o2.sine(f * 1.0012) * 0.3) * ramp(t, 0.7) * fall(t - 0.7, 3.4).min(1.0));
        t.add(&breath, 0.42, 0.22 * g, [-0.3, 0.3, -0.5, 0.5][k]);
    }
    t.verb(Room::new(12.0, 1.1, 3800.0, 8.0), 0.22, 0.4).fade(0.0, 0.9)
}

/// It falls to behind him: a good door, and a small flap that has to have the last word. And if one
/// listens, both bars have felt it. (The slab alone would be a door on a big loudspeaker only: what one
/// knows a front door by on a laptop is its panels, the frame it meets, and the latch.)
pub fn shut(_: u32) -> Take {
    let mut t = Take::new(2.6);
    let slab = Strike { f: 78.0, modes: &[Mode(1.0, 1.0, 0.30), Mode(1.83, 0.55, 0.20), Mode(2.9, 0.40, 0.12)], mallet: 1.8, drop: 0.45, drop_ms: 22.0 };
    t.add(&slab.ring(0.5), 0.0, 0.62, 0.0);
    let panels = Strike { f: 268.0, modes: &[Mode(1.0, 1.0, 0.17), Mode(1.36, 0.8, 0.14), Mode(1.93, 0.6, 0.10), Mode(2.71, 0.4, 0.07), Mode(4.2, 0.25, 0.04)], mallet: 0.7, drop: 0.10, drop_ms: 9.0 };
    t.add(&panels.ring(0.3), 0.003, 0.70, -0.08);
    t.add(&tick(0.045, 461, 760.0, 0.7), 0.0, 0.80, 0.0);
    // the latch goes home a moment later: a tongue of brass in a hole in brass
    t.add(&tick(0.012, 462, 2300.0, 1.6), 0.034, 0.95, 0.05);
    t.add(&Strike { f: 1320.0, modes: &[Mode(1.0, 1.0, 0.05), Mode(1.52, 0.6, 0.04), Mode(2.31, 0.4, 0.03)], mallet: 0.25, drop: 0.0, drop_ms: 1.0 }.ring(0.08), 0.034, 0.46, 0.05);
    for (i, (at, g)) in [(0.20, 0.34), (0.335, 0.23), (0.435, 0.14), (0.51, 0.07)].into_iter().enumerate() {
        t.add(&Strike { f: 540.0 + 30.0 * i as f32, modes: &[Mode(1.0, 1.0, 0.05), Mode(2.4, 0.4, 0.03)], mallet: 0.9, drop: 0.2, drop_ms: 6.0 }.ring(0.09), at, g, 0.18);
    }
    for (note, g) in [(DEEP, 0.050), (DING, 0.034)] {
        t.add(&Strike { f: hz(note), modes: &BAR[..2], mallet: 0.8, drop: 0.0, drop_ms: 1.0 }.ring(2.5), 0.01, g, 0.0);
    }
    t.verb(Room::new(12.0, 0.9, 3200.0, 8.0), 0.16, 0.2).fade(0.0, 0.8)
}
