//! What the parts sound like, where nothing in the game sounds like that yet. No Bevy in here (`synth`).

use crate::synth::*;

fn tick(secs: f32, seed: u32, fc: f32, q: f32) -> Vec<f32> {
    let (mut r, mut f) = (Rand::new(seed), Svf::default());
    sound(secs, |t| f.run(r.noise(), fc, q).bp * ramp(t, 0.0004) * fall(t, secs * 0.8))
}

/// *Tock.* A gavel's head on a block: short, dry, brown; and a second one, because he has two. No hall
/// round it, no tail. What it says is that there is nothing more to be said.
pub fn tock(v: u32) -> Take {
    let mut t = Take::new(0.42);
    let up = [1.0, 1.035, 0.97][v as usize % 3];
    for (at, f, g, pan) in [(0.0, 512.0, 1.0, -0.16), (0.118, 556.0, 0.62, 0.20)] {
        let wood = Strike { f: f * up, modes: &[Mode(1.0, 1.0, 0.085), Mode(2.41, 0.62, 0.042), Mode(4.3, 0.34, 0.022), Mode(6.9, 0.16, 0.012)], mallet: 0.34, drop: 0.07, drop_ms: 6.0 };
        t.add(&wood.ring(0.16), at, g, pan);
        // the block it lies on, and the brass rings round the head
        t.add(&Strike { f: 171.0 * up, modes: &[Mode(1.0, 1.0, 0.070), Mode(1.9, 0.4, 0.03)], mallet: 1.1, drop: 0.30, drop_ms: 9.0 }.ring(0.13), at, g * 0.75, pan * 0.4);
        t.add(&Strike { f: 2890.0 * up, modes: &[Mode(1.0, 1.0, 0.11), Mode(1.53, 0.4, 0.07)], mallet: 0.12, drop: 0.0, drop_ms: 1.0 }.ring(0.16), at, g * 0.075, pan);
        t.add(&tick(0.009, 511 + v * 7, 2600.0, 1.1), at, g * 0.42, pan);
    }
    t.fade(0.0, 0.05)
}

/// A lamp as they have them in theatres, and on one shoulder: a knife switch that means it, the wire
/// inside that sings as it warms, and what a warm light would sound like if it did.
pub fn lamp_on(_: u32) -> Take {
    let mut t = Take::new(3.6);
    let clunk = Strike { f: 168.0, modes: &[Mode(1.0, 1.0, 0.16), Mode(2.17, 0.7, 0.10), Mode(3.6, 0.45, 0.06), Mode(6.2, 0.25, 0.03)], mallet: 0.5, drop: 0.22, drop_ms: 9.0 };
    t.add(&clunk.ring(0.34), 0.0, 1.0, -0.10);
    t.add(&tick(0.014, 541, 1900.0, 0.9), 0.0, 0.60, -0.10);
    t.add(&tick(0.010, 542, 3300.0, 1.8), 0.046, 0.30, 0.10);
    // the mains, dying down as the wire takes it up
    let (mut a, mut b, mut f) = (Osc::at(0.0), Osc::at(0.3), Svf::default());
    let hum = sound(1.9, |t| f.run(a.saw(100.0) * 0.6 + b.saw(200.3) * 0.4, 620.0 - 260.0 * (t / 1.9), 1.4).lp * ramp(t, 0.05) * fall(t, 1.7));
    t.add(&hum, 0.02, 0.30, 0.0);
    // and then it is there: a chord that was in the room all along
    for (k, (note, g)) in [(50.0f32, 0.55f32), (57.0, 0.70), (62.0, 0.80), (66.0, 0.55), (69.0, 0.42), (74.0, 0.30), (78.0, 0.16)].into_iter().enumerate() {
        let (fr, mut o, mut o2) = (hz(note), Osc::at(0.13 * k as f32), Osc::at(0.61 * k as f32));
        let warm = sound(3.2, |t| (o.sine(fr) * 0.65 + o2.sine(fr * 1.0016) * 0.35) * ramp(t, 0.10 + 0.05 * k as f32) * fall((t - 0.5).max(0.0), 2.9));
        t.add(&warm, 0.10 + 0.035 * k as f32, 0.21 * g, [-0.2, 0.25, -0.45, 0.5, -0.6, 0.6, 0.0][k]);
    }
    t.verb(Room::new(9.0, 0.8, 3600.0, 6.0), 0.20, 0.4).fade(0.0, 1.2)
}
