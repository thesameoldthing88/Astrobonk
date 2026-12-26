//! What there is to hear in a kitchen at three in the morning: a clock, a television that is switched on
//! and off, a stone in gravel, salad, and a small wooden flap that has just stopped swinging. No Bevy in
//! here (`synth`).

use crate::synth::*;

fn puff(secs: f32, seed: u32, fc: impl Fn(f32) -> f32, q: f32, env: impl Fn(f32) -> f32) -> Vec<f32> {
    let (mut r, mut f) = (Rand::new(seed), Svf::default());
    sound(secs, |t| f.run(r.noise(), fc(t), q).bp * env(t))
}

/// Grains: so many little cracks a second, each of them through a band of its own.
fn grains(secs: f32, seed: u32, rate: f32, band: (f32, f32), each: f32, env: impl Fn(f32) -> f32) -> Take {
    let mut r = Rand::new(seed);
    let mut t = Take::new(secs);
    let n = (secs * rate) as usize;
    for i in 0..n {
        let at = (i as f32 + r.range(0.0, 1.0)) / n as f32 * (secs - each * 2.0).max(0.01);
        let (fc, g, pan) = (r.range(band.0, band.1), r.range(0.25, 1.0) * env(at), r.range(-0.35, 0.35));
        let long = each * r.range(0.5, 1.6);
        t.add(&puff(long * 1.4, seed ^ (i as u32 * 7919 + 13), |_| fc, 1.6, |t| ramp(t, 0.0006) * fall(t, long)), at, g, pan);
    }
    t
}

/// The switch at the back of the set, the thump of the tube, and the dust on the glass as it stands up.
pub fn set_on(_: u32) -> Take {
    let mut t = Take::new(1.15);
    let clunk = Strike { f: 240.0, modes: &[Mode(1.0, 1.0, 0.070), Mode(2.31, 0.6, 0.045), Mode(4.7, 0.4, 0.020), Mode(8.3, 0.2, 0.010)], mallet: 0.35, drop: 0.16, drop_ms: 5.0 };
    t.add(&clunk.ring(0.16), 0.0, 0.9, 0.0);
    t.add(&puff(0.012, 7001, |_| 2700.0, 1.0, |t| ramp(t, 0.0004) * fall(t, 0.009)), 0.0, 0.5, 0.0);
    // the coil round the neck of it
    let mut o = Osc::at(0.0);
    t.add(&sound(0.42, |t| o.sine(94.0 - 38.0 * ramp(t, 0.22)) * ramp(t, 0.006) * fall(t, 0.40)), 0.05, 0.62, 0.0);
    // so high that only children hear it, and not for long
    let mut o = Osc::at(0.0);
    t.add(&sound(0.75, |t| o.sine(5200.0 + 2300.0 * ramp(t, 0.18)) * ramp(t, 0.10) * fall((t - 0.12).max(0.0), 0.60)), 0.06, 0.022, 0.0);
    t.lay(&grains(0.95, 7040, 46.0, (2600.0, 7200.0), 0.006, |t| fall(t, 0.85)), 0.10, 0.24);
    t.fade(0.0, 0.12)
}

/// And off again: the picture falls together, and there is somewhere for it to go.
pub fn set_off(_: u32) -> Take {
    let mut t = Take::new(0.72);
    let clunk = Strike { f: 205.0, modes: &[Mode(1.0, 1.0, 0.085), Mode(2.31, 0.6, 0.050), Mode(4.7, 0.4, 0.022), Mode(8.3, 0.2, 0.010)], mallet: 0.40, drop: 0.12, drop_ms: 5.0 };
    t.add(&clunk.ring(0.18), 0.0, 1.0, 0.0);
    t.add(&puff(0.012, 7101, |_| 2100.0, 1.0, |t| ramp(t, 0.0004) * fall(t, 0.009)), 0.0, 0.55, 0.0);
    let mut o = Osc::at(0.0);
    t.add(&sound(0.26, |t| o.sine(70.0 + 2300.0 * fall(t, 0.23).powf(0.8)) * ramp(t, 0.002) * fall(t, 0.24)), 0.012, 0.16, 0.0);
    t.lay(&grains(0.55, 7140, 40.0, (2400.0, 6400.0), 0.005, |t| fall(t, 0.45)), 0.05, 0.16);
    t.fade(0.0, 0.08)
}

/// A stone as big as he is goes a finger's breadth through wet gravel.
pub fn gravel(v: u32) -> Take {
    let secs = [1.10, 1.28, 0.98][v as usize % 3];
    // it sticks, and gives, and sticks
    let shove = |t: f32| {
        let q = t / secs;
        (q * std::f32::consts::PI).sin().max(0.0).powf(0.7) * (0.62 + 0.38 * (q * 19.0 + v as f32).sin())
    };
    let mut t = grains(secs, 7200 + v * 31, 150.0, (700.0, 2900.0), 0.011, shove);
    t.lay(&grains(secs, 7300 + v * 31, 34.0, (320.0, 760.0), 0.030, shove), 0.0, 1.25);
    let (mut n, mut f) = (Pink::new(7400 + v), Svf::default());
    t.add(&sound(secs, |t| f.run(n.next(), 128.0, 1.7).bp * shove(t)), 0.0, 1.7, 0.0);
    t.fade(0.01, 0.10)
}

/// Salad, by somebody who has all night: the bite, and what is left of it.
pub fn munch(v: u32) -> Take {
    let mut t = Take::new(0.36);
    let up = [1.0, 0.92, 1.07, 0.97][v as usize % 4];
    for (at, g, long) in [(0.0, 1.0, 0.050), (0.105, 0.55, 0.080)] {
        t.lay(&grains(long + 0.03, 7500 + v * 17 + (at * 100.0) as u32, 420.0, (1900.0 * up, 5200.0 * up), 0.0045, move |t| fall(t, long)), at, g);
        t.add(&Strike { f: 196.0 * up, modes: &[Mode(1.0, 1.0, 0.055), Mode(1.7, 0.5, 0.03)], mallet: 1.6, drop: 0.20, drop_ms: 10.0 }.ring(0.10), at, 0.55 * g, 0.0);
    }
    t.fade(0.0, 0.05)
}

/// The flap in a front door, falling back into its frame: wood on wood, and the one hinge that wants oil.
pub fn flap(v: u32) -> Take {
    let mut t = Take::new(0.46);
    let f = [392.0, 418.0, 371.0][v as usize % 3];
    let mut o = Osc::at(0.0);
    let creak = sound(0.12, |t| o.saw(430.0 + 210.0 * (t * 26.0).sin()) * ramp(t, 0.02) * (1.0 - ramp(t - 0.07, 0.05)));
    let mut s = Svf::default();
    t.add(&creak.into_iter().map(|x| s.run(x, 1750.0, 5.0).bp).collect::<Vec<_>>(), 0.0, 0.10, 0.1);
    for (at, g) in [(0.10, 1.0), (0.185, 0.34)] {
        t.add(&Strike { f, modes: &[Mode(1.0, 1.0, 0.080), Mode(1.83, 0.7, 0.050), Mode(3.1, 0.42, 0.028), Mode(5.4, 0.2, 0.014)], mallet: 0.55, drop: 0.09, drop_ms: 5.0 }.ring(0.14), at, g, 0.1);
    }
    t.verb(Room::new(7.0, 0.55, 2600.0, 9.0), 0.22, 0.25).fade(0.0, 0.10)
}

/// The clock over the sink. It has always been there, and one only hears it when nobody says anything.
pub fn clock(v: u32) -> Take {
    let mut t = Take::new(0.16);
    let f = if v.is_multiple_of(2) { 2050.0 } else { 1690.0 };
    t.add(&Strike { f, modes: &[Mode(1.0, 1.0, 0.016), Mode(1.62, 0.6, 0.010), Mode(2.9, 0.4, 0.006)], mallet: 0.12, drop: 0.0, drop_ms: 1.0 }.ring(0.05), 0.0, 1.0, 0.0);
    t.add(&Strike { f: f * 0.37, modes: &[Mode(1.0, 1.0, 0.040), Mode(2.2, 0.3, 0.02)], mallet: 0.5, drop: 0.0, drop_ms: 1.0 }.ring(0.10), 0.0006, 0.55, 0.0);
    t
}
