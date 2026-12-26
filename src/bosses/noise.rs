//! What a boss sounds like: how it is told (`Began`), and the recipes for what nobody has recorded
//! yet. Every one of them is made up out of the band's own instruments, or out of something else
//! that falls over in this game, played an octave down behind a wall.

use crate::bank::{any, held, struck};
use crate::synth::*;

// ─── recipes ────────────────────────────────────────────────────────────────

/// A bell on a telephone: thin, hard, and it does not last.
const GONG: [Mode; 5] = [Mode(1.0, 1.0, 0.55), Mode(1.005, 0.6, 0.48), Mode(2.76, 0.45, 0.30), Mode(5.40, 0.28, 0.16), Mode(8.93, 0.10, 0.06)];
const BAKELITE: [Mode; 4] = [Mode(1.0, 1.0, 0.045), Mode(2.31, 0.5, 0.030), Mode(3.87, 0.3, 0.018), Mode(6.1, 0.12, 0.010)];
/// One tooth of a comb (as in `sfx`).
const TEETH: [Mode; 4] = [Mode(1.0, 1.0, 1.0), Mode(2.0, 0.10, 0.5), Mode(6.27, 0.16, 0.10), Mode(17.5, 0.05, 0.02)];

/// The weight under something: a low sine falling from `hi` to `lo`, driven hard enough that its
/// harmonics still say "heavy" through a laptop that has never heard of 50 Hz.
fn thump(secs: f32, hi: f32, lo: f32, speed: f32, t60: f32) -> Vec<f32> {
    let mut o = Osc::default();
    sound(secs, |t| {
        let x = o.sine(lo + (hi - lo) * (-t / speed).exp()) * ramp(t, 0.004) * fall(t, t60);
        warm(x * 2.6 + 0.3 * x * x.abs()) * 0.8
    })
}

/// The same thing, at another speed.
fn turned(t: &Take, rate: f32, secs: f32) -> Take {
    let mut out = Take::new((t.frames() as f32 / SR / rate).min(secs));
    for i in 0..out.frames() {
        let at = i as f32 * rate;
        let k = (at as usize).max(1);
        if k + 3 >= t.frames() {
            break;
        }
        out.l[i] = hermite(t.l[k - 1], t.l[k], t.l[k + 1], t.l[k + 2], at.fract());
        out.r[i] = hermite(t.r[k - 1], t.r[k], t.r[k + 1], t.r[k + 2], at.fract());
    }
    out
}

/// Two bells and a hammer that goes between them: two short ones and a breath. That is how it
/// rang where it comes from.
pub fn phone(v: u32) -> Take {
    let mut t = Take::new(1.55);
    for burst in 0..2 {
        for i in 0..9u32 {
            let note = [87.0, 90.0][i as usize % 2];
            let at = 0.50 * burst as f32 + 0.043 * i as f32;
            let g = if i == 0 { 1.0 } else { 0.72 };
            let pan = [-0.25, 0.25][i as usize % 2];
            t.add(&Strike { f: hz(note), modes: &GONG, mallet: 0.10, drop: 0.0, drop_ms: 1.0 }.ring(0.5), at, 0.30 * g, pan);
            if let Some(bar) = struck("i_glock", note, 0.45, v + i) {
                t.lay(&bar.loud(-24.0).swung(pan), at, 1.0);
            }
        }
        // (the box it hangs in)
        t.add(&thump(0.18, 210.0, 130.0, 0.02, 0.12), 0.50 * burst as f32, 0.20, 0.0);
    }
    t.fade(0.0, 0.2)
}

/// Off its hook; and then the line, open, and a very long way down it.
pub fn pick_up(v: u32) -> Take {
    let mut r = Rand::new(8100 + v);
    let mut t = Take::new(0.95);
    let knock = |f: f32| Strike { f, modes: &BAKELITE, mallet: 0.15, drop: 0.2, drop_ms: 5.0 }.ring(0.09);
    t.add(&knock(r.range(780.0, 860.0)), 0.0, 1.0, -0.1);
    t.add(&knock(r.range(1180.0, 1290.0)), 0.062, 0.6, 0.12);
    t.add(&Strike { f: hz(87.0), modes: &GONG, mallet: 0.4, drop: 0.0, drop_ms: 1.0 }.ring(0.3), 0.070, 0.10, 0.0);
    let (mut a, mut b, mut tone) = (Svf::default(), Svf::default(), Osc::default());
    let line = sound(0.85, |t| {
        let hiss = b.run(a.run(r.noise(), 420.0, 0.7).hp, 2600.0, 0.7).lp;
        let pop = if r.unit() > 0.9994 { r.noise() * 3.0 } else { 0.0 };
        (hiss * 0.16 + pop * 0.4 + tone.sine(425.0) * 0.055) * ramp(t, 0.03) * (1.0 - ramp(t - 0.45, 0.4))
    });
    t.add(&line, 0.10, 1.0, 0.0);
    t
}

/// A foot comes down on the other side of a wall, and it is an octave larger than any foot is.
pub fn tread(v: u32) -> Take {
    let mut r = Rand::new(8200 + v);
    let mut t = Take::new(1.7);
    if let Some(slam) = any("slam", v) {
        let (mut a, mut b) = (Pole::default(), Pole::default());
        t.lay(&turned(&slam, 0.5, 1.6).each(|_, l, r| (a.lp(l, 420.0), b.lp(r, 420.0))).loud(-13.0), 0.0, 1.0);
    }
    t.add(&thump(1.2, r.range(84.0, 92.0), 38.0, 0.05, 0.85), 0.0, 0.42, 0.0);
    // what was lying about there settles
    let mut f = Svf::default();
    let dust = sound(1.5, |t| f.run(r.noise(), 1400.0 * (-t / 0.5).exp() + 260.0, 0.7).lp * ramp(t, 0.03) * fall(t, 1.2) * 0.13);
    t.add(&dust, 0.05, 1.0, 0.0);
    t.fade(0.0, 0.3)
}

/// Lub, dub.
pub fn heart(_: u32) -> Take {
    let mut t = Take::new(0.95);
    let mut a = Pole::default();
    let mut beat = thump(0.42, 118.0, 46.0, 0.030, 0.36);
    beat.iter_mut().for_each(|x| *x = a.lp(*x, 520.0));
    t.add(&beat, 0.0, 1.0, 0.0);
    let mut a = Pole::default();
    let mut beat = thump(0.34, 150.0, 58.0, 0.026, 0.26);
    beat.iter_mut().for_each(|x| *x = a.lp(*x, 620.0));
    t.add(&beat, 0.27, 0.72, 0.0);
    // the leather of the harness, on the first of them
    let (mut r, mut f) = (Rand::new(8300), Svf::default());
    t.add(&sound(0.10, |t| f.run(r.noise(), 900.0, 2.0).bp * ramp(t, 0.004) * fall(t, 0.07) * 0.16), 0.0, 1.0, 0.0);
    t
}

/// One tooth of the comb, middle C: whoever plays it says how far up from there.
pub fn comb(v: u32) -> Take {
    let low = struck("i_box", 60.0, 2.8, v);
    let mut t = Take::new(2.8);
    match low {
        Some(x) => t.lay(&x.loud(-18.0), 0.0, 1.0),
        None => t.add(&Strike { f: hz(60.0), modes: &TEETH.map(|m| Mode(m.0, m.1, m.2 * 1.5)), mallet: 0.12, drop: 0.0, drop_ms: 1.0 }.ring(2.6), 0.0, 0.5, 0.0),
    }
    // a pin catches the tooth before it lets go of it
    let (mut r, mut f) = (Rand::new(8400 + v), Svf::default());
    t.add(&sound(0.012, |t| f.run(r.noise(), 5200.0, 1.0).bp * fall(t, 0.008)), 0.0, 0.10, 0.0);
    t.fade(0.0, 0.4)
}

/// A helmet with its mouth open: the G over middle C.
pub fn aah(v: u32) -> Take {
    if let Some(sung) = held("i_choir", 67.0, 0.30, 0.34, v) {
        return sung.fade(0.012, 0.0);
    }
    let (mut o, mut mouth, mut air) = (Osc::default(), Throat::default(), Rand::new(8500 + v));
    let f = hz(67.0);
    let line = sound(0.62, |t| {
        let shake = 1.0 + 0.012 * ramp(t - 0.12, 0.1) * (t * 6.1 * std::f32::consts::TAU).sin();
        let x = o.saw(f * shake * (1.0 - 0.05 * fall(t, 0.05))) + 0.06 * air.noise();
        mouth.say(x, &OO, &AH, ramp(t, 0.09)) * ramp(t, 0.018) * (1.0 - ramp(t - 0.28, 0.30)).powi(2)
    });
    Take::mono(line)
}

/// The air comes apart along a seam, and there is a set on the other side of it that nobody has
/// switched off.
pub fn rip(v: u32) -> Take {
    let mut r = Rand::new(8600 + v);
    let mut t = Take::new(2.3);
    let (mut f, mut gate, mut next) = (Svf::default(), 0.0f32, 0.0f32);
    let seam = sound(1.0, |t| {
        // thread after thread, faster and faster
        next -= 1.0 / SR;
        if next <= 0.0 {
            next = r.range(0.4, 1.4) / (34.0 + 210.0 * t);
            gate = 1.0;
        }
        gate *= 1.0 - 1.0 / (0.0032 * SR);
        f.run(r.noise(), 700.0 + 3600.0 * t * t, 1.3).bp * gate * ramp(t, 0.02) * (1.0 - ramp(t - 0.9, 0.1)) * 1.3
    });
    t.add(&seam, 0.0, 0.9, -0.15);
    t.add(&thump(0.9, 190.0, 40.0, 0.12, 0.7), 0.86, 0.5, 0.0);
    let (mut a, mut b, mut hum) = (Svf::default(), Svf::default(), Osc::default());
    let set = sound(1.4, |t| {
        let x = b.run(a.run(r.noise(), 500.0, 0.7).hp, 5200.0, 0.7).lp;
        (x * 0.22 + hum.saw(100.0) * 0.05) * ramp(t, 0.02) * (0.7 + 0.3 * (t * 43.0).sin()) * fall(t, 1.5)
    });
    t.add(&set, 0.88, 1.0, 0.1);
    t.fade(0.0, 0.3)
}

/// Hoo. Hoo, hoo. In a helmet that is much too large for it.
pub fn sob(v: u32) -> Take {
    let mut r = Rand::new(8700 + v);
    let top = r.range(560.0, 640.0);
    let (mut o, mut mouth) = (Osc::default(), Throat::default());
    let sobs = [(0.0, 0.26, 1.0), (0.36, 0.16, 0.7), (0.56, 0.34, 0.85)];
    let line = sound(1.05, |t| {
        let Some((at, long, loud)) = sobs.iter().copied().rev().find(|s| t >= s.0) else { return 0.0 };
        let u = (t - at) / long;
        if u > 1.0 {
            return 0.0;
        }
        // up into it, and it falls out of the end of its breath
        let f = top * (0.86 + 0.20 * (u * std::f32::consts::PI).sin() - 0.22 * u) * (1.0 + 0.03 * (t * 27.0).sin());
        mouth.say(o.saw(f) + 0.12 * r.noise(), &OO, &OH, u) * (u * std::f32::consts::PI).sin().powf(0.6) * loud
    });
    let mut t = Take::new(1.25);
    t.add(&line, 0.0, 0.8, 0.0);
    t.add(&line, 0.021, 0.3, 0.4);
    t.add(&line, 0.034, 0.22, -0.4);
    t
}
