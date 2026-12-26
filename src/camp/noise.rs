//! What a place to sit sounds like: a canvas chair, and a mast made of other people's things. No Bevy
//! in here (`synth`).

use crate::synth::*;

/// Canvas takes his weight, and the frame says something about it.
pub fn chair(v: u32) -> Take {
    let mut t = Take::new(0.62);
    let up = [1.0, 1.06, 0.95][v as usize % 3];
    let (mut r, mut f) = (Rand::new(8101 + v * 31), Svf::default());
    let cloth = sound(0.34, |t| f.run(r.noise(), 780.0 - 420.0 * (t / 0.34), 0.8).bp * ramp(t, 0.030) * fall((t - 0.05).max(0.0), 0.24));
    t.add(&cloth, 0.0, 0.85, 0.0);
    // three joints, one after the other
    for (i, (at, hz, g)) in [(0.045, 610.0, 0.34), (0.120, 730.0, 0.22), (0.260, 520.0, 0.16)].into_iter().enumerate() {
        let (mut o, mut w) = (Osc::at(0.0), Osc::at(0.2));
        let squeak = sound(0.10, |t| o.saw(hz * up * (1.0 + 0.10 * t / 0.10 + 0.02 * w.sine(47.0))) * ramp(t, 0.012) * fall(t, 0.085));
        let mut f = Svf::default();
        let squeak: Vec<f32> = squeak.into_iter().map(|x| f.run(x, hz * 2.1, 3.5).bp).collect();
        t.add(&squeak, at, g, [-0.2, 0.25, 0.1][i]);
    }
    let legs = Strike { f: 118.0 * up, modes: &[Mode(1.0, 1.0, 0.070), Mode(2.7, 0.4, 0.035)], mallet: 1.0, drop: 0.25, drop_ms: 9.0 };
    t.add(&legs.ring(0.14), 0.035, 0.55, 0.0);
    t.fade(0.0, 0.06)
}

/// A knock on the mast: the pole, and then everything that hangs on it has its say.
pub fn clang(v: u32) -> Take {
    let mut t = Take::new(2.4);
    let up = [1.0, 0.94][v as usize % 2];
    // a flagpole is a long bell that nobody has tuned
    let pole = Strike { f: 233.0 * up, modes: &[Mode(1.0, 1.0, 0.95), Mode(2.756, 0.62, 0.60), Mode(5.40, 0.40, 0.34), Mode(8.93, 0.22, 0.18), Mode(13.3, 0.10, 0.09)], mallet: 0.30, drop: 0.03, drop_ms: 6.0 };
    t.add(&pole.ring(2.0), 0.0, 0.85, 0.0);
    let (mut r, mut f) = (Rand::new(8203 + v), Svf::default());
    t.add(&sound(0.020, |t| f.run(r.noise(), 2300.0, 0.9).bp * ramp(t, 0.0004) * fall(t, 0.016)), 0.0, 0.5, 0.0);
    // a pan off a pair of scales
    let pan = Strike { f: 587.0 * up, modes: &[Mode(1.0, 1.0, 1.10), Mode(1.52, 0.7, 0.80), Mode(2.44, 0.5, 0.52), Mode(3.9, 0.3, 0.3)], mallet: 0.25, drop: 0.0, drop_ms: 1.0 };
    t.add(&pan.ring(1.8), 0.050, 0.24, 0.35);
    // a spring, running up and down
    let (mut o, mut w) = (Osc::at(0.0), Osc::at(0.0));
    let boing = sound(1.1, |t| o.sine(196.0 * up * (1.0 + 0.42 * (-t * 3.4).exp() * w.sine(17.0 - 5.0 * t))) * ramp(t, 0.008) * fall(t, 0.95));
    t.add(&boing, 0.075, 0.26, -0.3);
    t.verb(Room::new(7.0, 0.7, 4200.0, 5.0), 0.12, 0.3).fade(0.0, 0.5)
}
