//! What PEBBLE sounds like: a toy box, tipped out on a glass floor. Nobody has recorded any of it
//! (docs/SOUND.md, section 5, says what to ask for), so it is arithmetic, with something recorded lent
//! to it wherever there is anything that will do.

use super::*;
use crate::bank::{any, struck};

const EH: Vowel = [(530.0, 6.0, 1.0), (1840.0, 10.0, 0.45), (2480.0, 12.0, 0.22)];

/// A thing with a wooden body and a hole in it, blown.
fn pipe(f: f32, secs: f32, seed: u32) -> Vec<f32> {
    let (mut o, mut two, mut rng, mut air) = (Osc::default(), Osc::default(), Rand::new(seed), Svf::default());
    sound(secs, |t| {
        // it takes a moment to speak, and sags as he runs out of breath
        let bend = 1.0 - 0.055 * fall(t, 0.05) - 0.02 * ramp(t - secs + 0.10, 0.10);
        let on = ramp(t, 0.018) * (1.0 - ramp(t - secs + 0.05, 0.05));
        (0.8 * o.sine(f * bend) + 0.16 * two.sine(f * 2.0 * bend) + air.run(rng.noise(), f * 2.1, 5.0).bp * 0.55) * on
    })
}

/// Something heavy goes into a glove, and stays there: leather, a palm, and a little ring of steel.
pub fn caught(v: u32) -> Take {
    let mut r = Rand::new(8300 + v);
    let mut t = Take::new(0.30);
    t.add(&puff(0.05, 8310 + v, |t| (2100.0 - 14_000.0 * t, 0.6), |t| thud(t, 0.0005, 0.034)), 0.0, 1.0, 0.0);
    t.add(&weight(0.15, r.range(250.0, 290.0), 105.0, 0.012, 0.09), 0.0, 0.9, 0.0);
    t.add(&Strike { f: r.range(410.0, 470.0), modes: &with_t60(HOLLOW, 0.5), mallet: 0.5, drop: 0.4, drop_ms: 9.0 }.ring(0.14), 0.0, 0.45, 0.0);
    t.add(&Strike { f: r.range(1900.0, 2300.0), modes: &with_t60(PAN, 0.5), mallet: 0.1, drop: 0.0, drop_ms: 1.0 }.ring(0.25), 0.004, 0.10, 0.0);
    t.each(|_, l, r| (warm(l * 1.4), warm(r * 1.4)))
}

/// Three wooden pipes in a block, and a child: one short, one long.
pub fn whistle(v: u32) -> Take {
    let mut t = Take::new(1.25);
    for (at, secs) in [(0.0, 0.17), (0.27, 0.72)] {
        for (i, f) in [554.4f32, 698.5, 880.0].into_iter().enumerate() {
            t.add(&pipe(f * (1.0 + 0.004 * v as f32), secs, 8330 + v * 8 + i as u32), at + 0.004 * i as f32, 0.42, [-0.25, 0.0, 0.25][i]);
        }
    }
    t
}

/// A wheel over a join in the track, and the wheel behind it.
pub fn clack(v: u32) -> Take {
    let mut r = Rand::new(8350 + v);
    let mut t = Take::new(0.26);
    for (at, k, g) in [(0.0, 1.0, 1.0), (0.105 + r.range(0.0, 0.012), 0.86, 0.75)] {
        t.add(&Strike { f: 520.0 * k * r.range(0.97, 1.03), modes: &BLOCK, mallet: 0.35, drop: 0.3, drop_ms: 6.0 }.ring(0.09), at, g, 0.0);
        t.add(&weight(0.07, 190.0 * k, 90.0, 0.01, 0.05), at, 0.5 * g, 0.0);
        t.add(&puff(0.02, 8360 + v, |_| (3600.0, 1.2), |t| thud(t, 0.0004, 0.010)), at, 0.35 * g, 0.0);
    }
    t
}

/// A brass bell with a wooden handle, and somebody who loves ringing it.
pub fn school_bell(v: u32) -> Take {
    let mut r = Rand::new(8380 + v);
    let mut t = Take::new(2.3);
    let brass = [Mode(1.0, 0.7, 0.9), Mode(2.01, 1.0, 0.7), Mode(2.76, 0.55, 0.5), Mode(4.07, 0.5, 0.34), Mode(5.43, 0.34, 0.22), Mode(8.1, 0.15, 0.10)];
    for i in 0..11 {
        // there, and back, and there: the clapper hits one side harder
        let hard = i % 2 == 0;
        let at = 0.115 * i as f32 + r.range(0.0, 0.012);
        let ring = Strike { f: if hard { 741.0 } else { 735.0 }, modes: &brass, mallet: 0.09, drop: 0.004, drop_ms: 20.0 }.ring(0.9);
        t.add(&ring, at, (if hard { 0.62 } else { 0.42 }) * (1.0 - 0.03 * i as f32), if hard { -0.3 } else { 0.3 });
    }
    t
}

/// "Hic." The whole planet has it: a voice shut off by its own throat, on top of a cork.
pub fn hic(v: u32) -> Take {
    let mut t = Take::new(0.62);
    let (mut o, mut throat) = (Osc::default(), Throat::default());
    let f0 = [205.0, 222.0, 214.0][v as usize % 3];
    let voice = sound(0.13, |t| {
        let up = f0 * (1.0 + 2.6 * (t / 0.11).powf(1.8));
        throat.say(o.pulse(up, 0.24), &EH, &EE, ramp(t, 0.09)) * ramp(t, 0.006) * (1.0 - ramp(t - 0.105, 0.008))
    });
    t.add(&voice, 0.0, 1.9, 0.0);
    // the ground is a drum with a slack skin, and it goes up and not down
    t.add(&slither(0.30, |t| 62.0 + 95.0 * (t / 0.12).min(1.0), |t| thud(t, 0.004, 0.20)), 0.0, 0.95, 0.0);
    t.add(&weight(0.20, 230.0, 80.0, 0.02, 0.13), 0.0, 0.8, 0.0);
    // the cork, once the throat has shut
    let pop = slither(0.075, |t| 330.0 * (1.0 + 3.4 * (t / 0.06).powf(1.5)), |t| ramp(t, 0.004) * (1.0 - ramp(t - 0.045, 0.03)));
    t.add(&pop, 0.112, 0.75, 0.0);
    t.each(|_, l, r| (warm(l * 1.15), warm(r * 1.15)))
}

/// Five metres of rubber ball meets the ground.
pub fn boing(v: u32) -> Take {
    let mut r = Rand::new(8420 + v);
    let mut t = Take::new(0.85);
    let f = r.range(128.0, 142.0);
    let wobble = |t: f32| 1.0 + 0.10 * fall(t, 0.4) * (t * 46.0).sin();
    t.add(&slither(0.7, |t| f * (1.0 + 0.55 * fall(t, 0.05)) * wobble(t), |t| thud(t, 0.002, 0.55)), 0.0, 1.0, 0.0);
    t.add(&slither(0.5, |t| f * 2.76 * wobble(t), |t| 0.4 * thud(t, 0.002, 0.26)), 0.0, 0.8, 0.0);
    // the skin of it, slapped
    t.add(&puff(0.06, 8430 + v, |_| (900.0, 0.8), |t| thud(t, 0.001, 0.045)), 0.0, 1.0, 0.0);
    t.each(|_, l, r| (warm(l * 1.5), warm(r * 1.5)))
}

/// Whatever sat in the box has been let out of it: a spring as thick as a leg.
pub fn sproing(v: u32) -> Take {
    let mut r = Rand::new(8450 + v);
    let mut t = Take::new(1.4);
    t.add(&weight(0.2, 210.0, 70.0, 0.02, 0.13), 0.0, 0.9, 0.0);
    // steel, wound, and it cannot make up its mind how long it is
    for (i, (k, pan)) in [(1.0f32, -0.35f32), (1.007, 0.35)].into_iter().enumerate() {
        let (mut o, mut p) = (Osc::default(), Osc::at(0.3 * i as f32));
        let f = r.range(168.0, 176.0) * k;
        let x = sound(1.3, |t| {
            let shake = (t * std::f32::consts::TAU * (11.0 + 9.0 * t)).sin();
            let bend = 1.0 + (0.62 * shake + 0.9) * fall(t, 1.15) * 0.8;
            (o.bent(f * bend, 0.55) + 0.5 * p.tri(f * 2.51 * bend)) * thud(t, 0.002, 1.0)
        });
        t.add(&x, 0.0, 0.5, pan);
    }
    // the lid
    t.add(&Strike { f: 310.0, modes: &HOLLOW, mallet: 0.3, drop: 0.4, drop_ms: 10.0 }.ring(0.25), 0.0, 0.8, 0.0);
    t
}

/// A finger along a balloon.
pub fn squeak(v: u32) -> Take {
    let mut r = Rand::new(8480 + v);
    let (from, to, secs) = (r.range(620.0, 820.0), r.range(1050.0, 1500.0), r.range(0.16, 0.30));
    let (mut o, mut lid) = (Osc::default(), Svf::default());
    let grip = r.range(38.0, 60.0);
    Take::mono(sound(secs + 0.03, |t| {
        // it sticks and slips
        let stick = 1.0 + 0.09 * (t * grip * std::f32::consts::TAU).sin().signum();
        let f = lerp(from, to, (t / secs).powf(1.4)) * stick;
        let on = ramp(t, 0.008) * (1.0 - ramp(t - secs + 0.02, 0.03));
        warm(lid.run(o.pulse(f, 0.3), 2600.0, 1.4).bp * 2.2) * on
    }))
}

/// A balloon goes off. (It is meant to make you jump.)
pub fn bang(v: u32) -> Take {
    let mut r = Rand::new(8500 + v);
    let mut t = Take::new(0.55);
    for (i, pan) in [(0u32, -0.5f32), (1, 0.5)] {
        t.add(&puff(0.10, 8510 + v * 2 + i, |t| (4200.0 - 24_000.0 * t.min(0.13), 0.5), |t| thud(t, 0.0003, 0.040)), 0.0, 1.6, pan);
    }
    t.add(&weight(0.30, r.range(300.0, 340.0), 72.0, 0.016, 0.16), 0.0, 1.1, 0.0);
    // the rags of it
    t.add(&puff(0.26, 8520 + v, |t| (1500.0 + 900.0 * (t * 120.0).sin(), 2.0), |t| 0.4 * ramp(t, 0.02) * fall(t, 0.2)), 0.05, 0.7, 0.0);
    t.each(|_, l, r| (warm(l * 1.5), warm(r * 1.5)))
}

/// The knot has come undone. (He practises this one himself: it is lent to him, faster.)
pub fn raspberry(v: u32) -> Take {
    if let Some(t) = lent("whoopee", v, 9.0) {
        return t;
    }
    let (mut o, mut lid, mut rng) = (Osc::default(), Svf::default(), Rand::new(8540 + v));
    Take::mono(sound(0.6, |t| {
        let flap = 92.0 * (1.0 + 0.35 * (t * 9.0).sin() + 0.12 * rng.noise());
        let on = ramp(t, 0.01) * (1.0 - ramp(t - 0.52, 0.07));
        warm(lid.run(o.saw(flap) * 1.5 + 0.4 * rng.noise(), 1500.0 + 700.0 * (t * 21.0).sin(), 1.6).bp * 3.0) * on
    }))
}

/// ...and it breathes out once more.
pub fn last_breath(v: u32) -> Take {
    let mut t = Take::new(1.7);
    t.add(&puff(1.6, 8560 + v, |t| (900.0 - 330.0 * t, 1.1), |t| ramp(t, 0.35) * (1.0 - ramp(t - 0.6, 1.0)).powi(2)), 0.0, 1.0, 0.0);
    // (and a very small squeak at the end of it)
    let (mut o, mut lid) = (Osc::default(), Svf::default());
    t.add(&sound(0.34, |t| lid.run(o.pulse(700.0 - 700.0 * t, 0.3), 1500.0, 1.4).bp * ramp(t, 0.05) * (1.0 - ramp(t - 0.18, 0.16))), 1.10, 0.20, 0.0);
    t
}

/// Half a second of a tin mouse at a run.
pub fn rattle(v: u32) -> Take {
    let mut r = Rand::new(8580 + v);
    let mut t = Take::new(0.52);
    for i in 0..15 {
        let f = if i % 2 == 0 { 2350.0 } else { 1980.0 } * r.range(0.96, 1.05);
        t.add(&Strike { f, modes: &GLAZE, mallet: 0.10, drop: 0.0, drop_ms: 1.0 }.ring(0.05), 0.032 * i as f32 + r.range(0.0, 0.006), r.range(0.35, 0.8), r.range(-0.3, 0.3));
    }
    t.add(&puff(0.5, 8590 + v, |_| (1300.0, 3.0), |t| 0.35 * ramp(t, 0.02) * (1.0 - ramp(t - 0.42, 0.08)) * (0.6 + 0.4 * (t * 200.0).sin())), 0.0, 1.0, 0.0);
    t
}

/// Its key goes round: five teeth, each a little stiffer than the last.
pub fn wound(v: u32) -> Take {
    let mut r = Rand::new(8600 + v);
    let mut t = Take::new(0.66);
    for i in 0..5 {
        let at = 0.085 * i as f32 + 0.004 * (i * i) as f32;
        let k = 1.0 + 0.09 * i as f32;
        t.add(&Strike { f: 880.0 * k * r.range(0.98, 1.02), modes: &GLAZE, mallet: 0.15, drop: 0.1, drop_ms: 4.0 }.ring(0.07), at, 0.8, 0.0);
        t.add(&puff(0.03, 8610 + v * 8 + i, |_| (1700.0 * k, 1.5), |t| thud(t, 0.001, 0.02)), at, 0.8, 0.0);
    }
    t
}

/// Two marbles, each as big as a shed.
pub fn tock(v: u32) -> Take {
    let mut r = Rand::new(8630 + v);
    let mut t = Take::new(0.95);
    let glass = [Mode(1.0, 1.0, 0.34), Mode(1.62, 0.7, 0.24), Mode(2.71, 0.6, 0.15), Mode(4.43, 0.35, 0.08), Mode(7.2, 0.18, 0.03)];
    let f = r.range(505.0, 560.0);
    t.add(&Strike { f, modes: &glass, mallet: 0.12, drop: 0.03, drop_ms: 8.0 }.ring(0.6), 0.0, 1.0, 0.0);
    t.add(&weight(0.35, 175.0, 52.0, 0.02, 0.24), 0.0, 1.0, 0.0);
    t.add(&puff(0.012, 8640 + v, |_| (5200.0, 0.8), |t| thud(t, 0.0002, 0.006)), 0.0, 0.7, 0.0);
    // and again, for a marble never knocks once
    t.add(&Strike { f: f * 1.02, modes: &glass, mallet: 0.12, drop: 0.0, drop_ms: 1.0 }.ring(0.3), 0.115, 0.20, 0.2);
    t.each(|_, l, r| (warm(l * 1.2), warm(r * 1.2)))
}

/// Six tenths of a second of something very round and very heavy, rolling on glass. (One follows on
/// the last while it is still dying away.)
pub fn rolling(v: u32) -> Take {
    let mut t = Take::new(0.95);
    let env = |t: f32| ramp(t, 0.22) * (1.0 - ramp(t - 0.60, 0.33));
    t.add(&rumble(0.95, 8660 + v, |t| 170.0 + 30.0 * (t * 23.0).sin(), env), 0.0, 1.7, 0.0);
    // it hums, as a glass does under a wet finger
    let (mut o, mut p) = (Osc::default(), Osc::default());
    t.add(&sound(0.95, |t| (o.sine(151.0) + 0.6 * p.sine(227.5 + 1.5 * (t * 17.0).sin())) * env(t) * (0.75 + 0.25 * (t * 31.0).sin())), 0.0, 0.34, 0.0);
    t
}

/// A glove the size of a street, tightening.
pub fn creak(v: u32) -> Take {
    let mut r = Rand::new(8690 + v);
    let secs = 0.85;
    let (mut o, mut lid) = (Osc::default(), Svf::default());
    let f = r.range(74.0, 88.0);
    let mut t = Take::new(secs + 0.1);
    // cloth that sticks and slips, further apart the harder it is held
    let x = sound(secs, |t| {
        let slip = f * (1.0 + 0.5 * t / secs) * (1.0 + 0.16 * (t * 37.0).sin());
        lid.run(o.pulse(slip, 0.08), 620.0 + 260.0 * (t * 6.0).sin(), 3.2).bp * ramp(t, 0.12) * (1.0 - ramp(t - secs + 0.25, 0.25))
    });
    t.add(&x, 0.0, 1.6, 0.0);
    t.add(&rumble(secs, 8700 + v, |_| 210.0, |t| ramp(t, 0.2) * (1.0 - ramp(t - secs + 0.3, 0.3))), 0.0, 0.9, 0.0);
    t.each(|_, l, r| (warm(l * 1.6), warm(r * 1.6)))
}

/// A fingertip as big as a car, put down as if somebody were asleep.
pub fn fingertip(v: u32) -> Take {
    let mut t = Take::new(0.6);
    if let Some(step) = any("slam", v) {
        // (the same boot as everybody's, behind a mattress)
        let mut lids = [Svf::default(), Svf::default()];
        let soft = step.each(|_, l, r| (lids[0].run(l, 240.0, 0.7).lp, lids[1].run(r, 240.0, 0.7).lp));
        t.lay(&soft.loud(-18.0), 0.0, 1.0);
    }
    t.add(&weight(0.36, 118.0, 44.0, 0.03, 0.24), 0.0, 0.55, 0.0);
    t.add(&puff(0.16, 8720 + v, |t| (720.0 - 2200.0 * t, 0.7), |t| thud(t, 0.008, 0.12)), 0.0, 0.5, 0.0);
    t
}

/// One bar of a toy piano: a steel rod and a plastic hammer, in tune with nothing but itself.
pub fn toy_note(note: f32, secs: f32, v: u32) -> Take {
    let f = hz(note);
    let rod = [Mode(1.0, 1.0, 0.75), Mode(2.76, 0.42, 0.30), Mode(5.40, 0.24, 0.13), Mode(8.93, 0.10, 0.05)];
    let mut t = Take::new(secs);
    t.add(&Strike { f: f * (1.0 + 0.0015 * (v % 3) as f32), modes: &with_t60(rod, (660.0 / f).powf(0.3)), mallet: 0.13, drop: 0.0, drop_ms: 1.0 }.ring(secs), 0.0, 1.0, 0.0);
    t.add(&Strike { f: 1150.0, modes: &BLOCK, mallet: 0.4, drop: 0.2, drop_ms: 3.0 }.ring(0.05), 0.0, 0.28, 0.0);
    t
}

/// Middle C on the toy piano, for whoever plays a tune out there (it is asked for at a pitch): with a
/// little music box behind it, so that it carries.
pub fn plink(v: u32) -> Take {
    let mut t = Take::new(1.7);
    t.lay(&toy_note(60.0, 1.6, v), 0.0, 1.0);
    t.lay(&toy_note(72.0, 1.2, v + 1), 0.004, 0.34);
    if let Some(box_) = struck("i_box", 72.0, 1.6, v) {
        t.lay(&box_.loud(-26.0), 0.0, 0.8);
    }
    t.fade(0.0, 0.3)
}

/// Whoever is tuned to the band, or the nearest thing to it there is without one.
#[allow(dead_code)]
fn bell_or(note: f32, secs: f32, v: u32) -> Take {
    struck("i_bell", note, secs, v).unwrap_or_else(|| toy_note(note, secs, v))
}

fn lent(name: &str, v: u32, semitones: f32) -> Option<Take> {
    super::neighbours::lent(name, v, semitones)
}
