//! What BRRRR-9 sounds like. All of it is glass, except the machine, and the horn.
//!
//! Nobody has recorded any of this. What there is on the shelf that will do is laid under it, at
//! another speed (`neighbours::lent`); the rest is arithmetic.

use super::neighbours::lent;
use super::*;

/// A sheet of ice, struck: a chirp that falls, because the high part of the knock runs through it
/// faster than the low. It is the whole secret of a frozen lake.
fn chirp(secs: f32, top: f32, low: f32, speed: f32, t60: f32) -> Vec<f32> {
    let mut o = Osc::default();
    sound(secs, |t| o.bent(low + (top - low) * (-t / speed).exp(), 0.25) * thud(t, 0.0006, t60))
}

/// So many small pieces of glass, one after the other.
fn shards(t: &mut Take, r: &mut Rand, n: u32, from: f32, over: f32, (lo, hi): (f32, f32), gain: f32) {
    for i in 0..n {
        let k = i as f32 / n as f32;
        let f = r.range(lo, hi);
        let bit = Strike { f, modes: &GLAZE, mallet: 0.08, drop: 0.0, drop_ms: 1.0 }.ring(0.16);
        t.add(&bit, from + over * k * k + r.range(0.0, 0.02), r.range(0.4, 1.0) * gain * (1.0 - 0.7 * k), r.range(-0.8, 0.8));
    }
}

/// One stroke of a skate: a bite, and a long whisper.
pub(super) fn stride(v: u32) -> Take {
    let mut r = Rand::new(9100 + v);
    let mut t = Take::new(0.36);
    let f = r.range(3600.0, 4700.0);
    t.add(&puff(0.34, 9110 + v, |t| (f - 1500.0 * t / 0.34, 1.5), |t| ramp(t, 0.030) * fall((t - 0.05).max(0.0), 0.30)), 0.0, 1.0, 0.0);
    t.add(&puff(0.05, 9120 + v, |_| (2100.0, 1.0), |t| thud(t, 0.001, 0.030)), 0.0, 0.6, 0.0);
    t.add(&chirp(0.10, 2600.0, 900.0, 0.010, 0.06), 0.0, 0.10, 0.0);
    t
}

/// The hockey stop: both edges, all of it at once, and the snow it throws coming down.
pub(super) fn stop(v: u32) -> Take {
    let mut r = Rand::new(9200 + v);
    let mut t = Take::new(0.95);
    let f = r.range(2300.0, 2700.0);
    for (i, pan) in [(0u32, -0.4), (1, 0.4)] {
        let grind = puff(0.50, 9210 + v * 2 + i, |t| (f * (1.0 - 0.45 * (t / 0.45).min(1.0)), 0.8), |t| ramp(t, 0.012) * (1.0 - ramp(t - 0.20, 0.24)));
        // (the blades chatter)
        let x: Vec<f32> = grind.iter().enumerate().map(|(n, x)| x * (0.75 + 0.25 * (n as f32 / SR * (240.0 - 200.0 * n as f32 / SR) * std::f32::consts::TAU).sin())).collect();
        t.add(&x, 0.0, 1.1, pan);
        t.add(&puff(0.8, 9230 + v * 2 + i, |_| (6200.0, 0.7), |t| 0.35 * ramp(t, 0.10) * fall((t - 0.12).max(0.0), 0.6)), 0.06, 1.0, -pan);
    }
    t.add(&weight(0.16, 240.0, 90.0, 0.02, 0.11), 0.0, 0.5, 0.0);
    t
}

/// He has closed it: the light runs round, a finger round the rim of a glass, and then nothing.
/// It goes UP, and it stops before it gets there.
pub(super) fn ring_shut(v: u32) -> Take {
    let mut t = Take::new(1.15);
    let top = [1318.5, 1396.9][v as usize % 2];
    let (mut a, mut b, mut c) = (Osc::default(), Osc::at(0.3), Osc::at(0.6));
    let rim = sound(0.92, |t| {
        let f = top * (0.5 + 0.5 * ramp(t, 0.36).powf(0.6));
        let on = ramp(t, 0.05) * (1.0 - ramp(t - 0.78, 0.09));
        (a.sine(f) + 0.45 * b.sine(f * 2.003) + 0.20 * c.sine(f * 3.01)) * on * (0.80 + 0.20 * (t * 38.0).sin())
    });
    t.add(&rim, 0.0, 0.40, 0.0);
    // and under it, cracks looking for each other
    let mut r = Rand::new(9300 + v);
    for i in 0..7 {
        let at = 0.30 + 0.085 * i as f32 + r.range(-0.02, 0.02);
        t.add(&chirp(0.14, r.range(2600.0, 5200.0), r.range(500.0, 900.0), 0.012, 0.07), at, 0.16 + 0.05 * i as f32, r.range(-0.7, 0.7));
    }
    t
}

/// And there it goes: a lake breaks, and a good deal of water says "gulp".
pub(super) fn ice_goes(v: u32) -> Take {
    let mut r = Rand::new(9400 + v);
    let mut t = Take::new(1.7);
    for (at, g, pan) in [(0.0, 1.0, 0.0), (0.045, 0.7, -0.5), (0.100, 0.6, 0.5)] {
        t.add(&chirp(0.7, r.range(3800.0, 5600.0), r.range(170.0, 240.0), 0.028, 0.42), at, g, pan);
    }
    t.add(&weight(0.8, 170.0, 40.0, 0.06, 0.6), 0.0, 0.9, 0.0);
    t.add(&puff(0.08, 9410 + v, |_| (2600.0, 0.5), |t| thud(t, 0.0005, 0.045)), 0.0, 1.2, 0.0);
    shards(&mut t, &mut r, 16, 0.05, 0.9, (900.0, 3800.0), 0.35);
    // the water
    for (i, pan) in [(0u32, -0.5), (1, 0.5)] {
        t.add(&rumble(1.3, 9420 + v * 2 + i, |t| 300.0 + 2600.0 * thud(t, 0.10, 0.7), |t| ramp(t, 0.06) * fall((t - 0.10).max(0.0), 1.0)), 0.10, 1.1, pan);
    }
    for i in 0..6 {
        let g = r.range(150.0, 360.0);
        t.add(&slither(0.10, |t| g * (1.0 + 9.0 * t), |t| ramp(t, 0.012) * (1.0 - ramp(t - 0.05, 0.05))), 0.32 + 0.13 * i as f32 + r.range(0.0, 0.05), r.range(0.25, 0.5), r.range(-0.6, 0.6));
    }
    t.each(|_, l, r| (warm(l * 1.2), warm(r * 1.2)))
}

/// Over the horizon it comes up again: a geyser, and everybody in it.
pub(super) fn fountain(v: u32) -> Take {
    let mut r = Rand::new(9500 + v);
    let mut t = Take::new(2.9);
    for (i, pan) in [(0u32, -0.6), (1, 0.6)] {
        t.add(&rumble(2.6, 9510 + v * 2 + i, |t| 500.0 + 4200.0 * ramp(t, 0.5) * (1.0 - 0.6 * ramp(t - 0.9, 1.4)), |t| ramp(t, 0.16).powf(1.4) * (1.0 - ramp(t - 1.0, 1.55)).powi(2)), 0.0, 1.1, pan);
    }
    t.add(&weight(1.1, 60.0, 130.0, 0.4, 0.9), 0.02, 0.7, 0.0);
    // (upward: it is a joke, and they are on their way)
    for i in 0..5 {
        if let Some(w) = lent("wheee", v * 5 + i, r.range(-2.0, 5.0)) {
            t.lay(&w.loud(-27.0), 0.25 + 0.24 * i as f32, 0.7);
        } else {
            let top = r.range(500.0, 900.0);
            t.add(&slither(0.7, |t| top * (1.0 + 1.6 * t), |t| 0.12 * ramp(t, 0.05) * (1.0 - ramp(t, 0.7))), 0.25 + 0.24 * i as f32, 1.0, r.range(-0.7, 0.7));
        }
    }
    shards(&mut t, &mut r, 18, 0.7, 1.7, (1800.0, 5200.0), 0.16);
    t
}

/// He falls in. SPLOSH; and out again, with a pop, like a cork.
pub(super) fn dunk(v: u32) -> Take {
    let mut r = Rand::new(9600 + v);
    let mut t = Take::new(1.0);
    t.add(&weight(0.3, 220.0, 60.0, 0.03, 0.22), 0.0, 0.8, 0.0);
    for (i, pan) in [(0u32, -0.5), (1, 0.5)] {
        t.add(&rumble(0.85, 9610 + v * 2 + i, |t| 3800.0 * fall(t, 0.6) + 300.0, |t| thud(t, 0.010, 0.6)), 0.0, 1.3, pan);
    }
    t.add(&slither(0.11, |t| 260.0 * (1.0 + 4.0 * (t / 0.09).powf(1.6)), |t| ramp(t, 0.008) * (1.0 - ramp(t - 0.07, 0.03))), 0.14, 1.0, 0.0);
    for i in 0..7 {
        let g = r.range(500.0, 1500.0);
        t.add(&slither(0.05, |t| g * (1.0 + 16.0 * t), |t| ramp(t, 0.004) * (1.0 - ramp(t - 0.025, 0.02))), 0.26 + 0.07 * i as f32, r.range(0.12, 0.3), r.range(-0.7, 0.7));
    }
    t
}

/// A penguin made of plastic takes hold: a squeak, and a suction cup.
pub(super) fn hug(v: u32) -> Take {
    let mut r = Rand::new(9700 + v);
    let mut t = Take::new(0.34);
    let f = r.range(760.0, 980.0);
    let (mut o, mut lid) = (Osc::default(), Svf::default());
    let squeak = sound(0.20, |t| {
        let up = f * (1.0 + 0.55 * (t * 15.0).sin());
        lid.run(o.pulse(up, 0.22), up * 2.4, 3.0).bp * ramp(t, 0.012) * (1.0 - ramp(t - 0.13, 0.06))
    });
    t.add(&squeak, 0.0, 0.7, 0.0);
    t.add(&slither(0.06, |t| 420.0 - 3200.0 * t, |t| thud(t, 0.002, 0.05)), 0.12, 0.9, 0.0);
    t.add(&puff(0.05, 9710 + v, |_| (1500.0, 1.0), |t| thud(t, 0.001, 0.025)), 0.12, 0.5, 0.0);
    t
}

/// Somebody is ice from one moment to the next.
pub(super) fn freeze(v: u32) -> Take {
    if let Some(t) = lent("frost", v, 4.0) {
        return t;
    }
    let mut r = Rand::new(9800 + v);
    let mut t = Take::new(0.6);
    for i in 0..9 {
        t.add(&chirp(0.10, r.range(4200.0, 7200.0), r.range(1500.0, 2600.0), 0.02, 0.06), 0.026 * i as f32 + r.range(0.0, 0.012), 0.35, r.range(-0.6, 0.6));
    }
    t.add(&Strike { f: r.range(1900.0, 2300.0), modes: &with_t60(GLAZE, 3.0), mallet: 0.1, drop: 0.0, drop_ms: 1.0 }.ring(0.4), 0.18, 0.7, 0.0);
    t
}

/// And a hundred pieces.
pub(super) fn shatter(v: u32) -> Take {
    let mut r = Rand::new(9900 + v);
    let mut t = Take::new(0.85);
    t.add(&chirp(0.3, 5200.0, 420.0, 0.012, 0.16), 0.0, 0.8, 0.0);
    t.add(&puff(0.06, 9910 + v, |_| (4600.0, 0.5), |t| thud(t, 0.0005, 0.035)), 0.0, 1.0, 0.0);
    t.add(&weight(0.14, 260.0, 90.0, 0.015, 0.10), 0.0, 0.5, 0.0);
    shards(&mut t, &mut r, 20, 0.01, 0.62, (1900.0, 6200.0), 0.5);
    t
}

/// The northern lights come down: glasses, one for every fold, and a very large curtain.
pub(super) fn aurora(_: u32) -> Take {
    let mut t = Take::new(6.0);
    for (i, n) in [57.0, 64.0, 69.0, 73.0, 76.0, 80.5, 81.0].into_iter().enumerate() {
        let f = hz(n);
        let (mut a, mut b) = (Osc::default(), Osc::at(0.4));
        let at = 0.22 * i as f32;
        let rim = sound(5.6 - at, |t| {
            let on = ramp(t, 0.7) * (1.0 - ramp(t - (3.4 - at), 1.8)).max(0.0);
            (a.sine(f * (1.0 + 0.002 * (t * 5.1 + i as f32).sin())) + 0.25 * b.sine(f * 2.0)) * on * (0.8 + 0.2 * (t * (4.0 + i as f32 * 0.6)).sin())
        });
        t.add(&rim, at, 0.20, -0.7 + 0.23 * i as f32);
    }
    for (i, pan) in [(0u32, -0.7), (1, 0.7)] {
        t.add(&puff(5.0, 9930 + i, |t| (900.0 + 1500.0 * (1.0 - ramp(t, 1.8)) + 260.0 * (t * 2.1 + i as f32).sin(), 0.9), |t| 0.9 * ramp(t, 0.8) * (1.0 - ramp(t - 2.0, 2.6))), 0.0, 0.5, pan);
    }
    t
}

/// The light goes out of the snow: every lamp in the place runs down at once.
pub(super) fn lights_out(_: u32) -> Take {
    let mut t = Take::new(3.0);
    for (k, pan) in [(1.0f32, -0.4), (1.012, 0.4), (0.5, 0.0)] {
        let (mut o, mut lid) = (Osc::default(), Svf::default());
        let hum = sound(2.2, |t| {
            let f = 120.0 * k * (1.0 - 0.72 * ramp(t, 2.0));
            lid.run(o.saw(f), 260.0 + 900.0 * (1.0 - ramp(t, 1.6)), 0.9).lp * ramp(t, 0.03) * (1.0 - ramp(t, 2.1)).powf(0.7)
        });
        t.add(&hum, 0.0, 0.45, pan);
    }
    t.add(&weight(1.4, 74.0, 34.0, 0.4, 1.2), 0.25, 0.9, 0.0);
    t
}

/// Something under the ice opens. It is wet, it is very large, and it is not in any hurry.
pub(super) fn opens(_: u32) -> Take {
    let mut r = Rand::new(9950);
    let mut t = Take::new(4.2);
    // the ice above it, first
    for i in 0..5 {
        t.add(&chirp(1.1, r.range(1500.0, 2600.0), r.range(70.0, 120.0), 0.07, 0.8), 0.30 * i as f32 + r.range(0.0, 0.12), 0.5, r.range(-0.8, 0.8));
    }
    for (i, pan) in [(0u32, -0.5), (1, 0.5)] {
        t.add(&rumble(3.6, 9960 + i, |t| 90.0 + 240.0 * ramp(t, 1.8), |t| ramp(t, 1.4) * (1.0 - ramp(t - 2.0, 1.5))), 0.0, 2.2, pan);
    }
    // the lid
    let (mut o, mut lid) = (Osc::default(), Svf::default());
    let creak = sound(1.7, |t| {
        let f = 31.0 + 26.0 * ramp(t, 1.5) + 4.0 * (t * 7.0).sin();
        lid.run(o.pulse(f, 0.09), 320.0 + 260.0 * t, 5.0).bp * ramp(t, 0.3) * (1.0 - ramp(t - 1.25, 0.4))
    });
    t.add(&creak, 0.35, 0.9, 0.0);
    t.add(&weight(1.6, 58.0, 31.0, 0.5, 1.4), 1.7, 1.0, 0.0);
    t
}

/// It looks somewhere else.
pub(super) fn turns(v: u32) -> Take {
    let mut r = Rand::new(9970 + v);
    let mut t = Take::new(1.3);
    t.add(&chirp(1.0, r.range(900.0, 1500.0), r.range(52.0, 74.0), 0.09, 0.8), 0.0, 1.0, r.range(-0.4, 0.4));
    t.add(&rumble(0.9, 9980 + v, |t| 110.0 + 380.0 * thud(t, 0.08, 0.5), |t| ramp(t, 0.05) * fall((t - 0.06).max(0.0), 0.7)), 0.0, 1.6, 0.0);
    t
}

/// The horn at the end of a game that nobody came to. Three reeds, all of them a little flat, and
/// the whole of an empty hall to be heard in.
pub(super) fn horn(v: u32) -> Take {
    let secs = [1.7, 1.2][v as usize % 2];
    let mut t = Take::new(secs + 0.5);
    for (k, pan, late) in [(1.0f32, -0.4, 0.0), (1.259, 0.4, 0.015), (0.5, 0.0, 0.0), (1.498, 0.1, 0.03)] {
        let (mut a, mut b, mut bell) = (Osc::default(), Osc::at(0.4), Svf::default());
        let reed = sound(secs + 0.3, |t| {
            let blow = ramp(t, 0.05) * (1.0 - ramp(t - secs, 0.22));
            let f = 155.6 * k * (0.96 + 0.04 * ramp(t, 0.10)) * (1.0 - 0.05 * ramp(t - secs + 0.1, 0.3));
            warm(bell.run(a.pulse(f, 0.34) + 0.8 * b.pulse(f * 1.006, 0.30), 900.0 + 500.0 * blow, 1.0).bp * 2.2) * blow
        });
        t.add(&reed, late, 0.5, pan);
    }
    t.add(&weight(0.4, 130.0, 60.0, 0.05, 0.3), 0.0, 0.4, 0.0);
    t
}

/// One second less on the board: a relay as big as a fist.
pub(super) fn tick(v: u32) -> Take {
    let mut t = Take::new(0.22);
    t.add(&Strike { f: [640.0, 560.0][v as usize % 2], modes: &BLOCK, mallet: 0.2, drop: 0.2, drop_ms: 5.0 }.ring(0.10), 0.0, 1.0, 0.0);
    t.add(&Strike { f: 1900.0, modes: &GLAZE, mallet: 0.2, drop: 0.0, drop_ms: 1.0 }.ring(0.08), 0.004, 0.25, 0.0);
    t.add(&weight(0.08, 180.0, 90.0, 0.01, 0.06), 0.0, 0.5, 0.0);
    t
}

/// The drinks machine: a coin, a cog, a CLUNK, and it comes out of the flap at the bottom.
pub(super) fn vend(v: u32) -> Take {
    let mut r = Rand::new(10_000 + v);
    let mut t = Take::new(0.75);
    let coin = Strike { f: 3400.0, modes: &GLAZE, mallet: 0.08, drop: 0.0, drop_ms: 1.0 }.ring(0.14);
    t.add(&coin, 0.0, 0.35, -0.3);
    t.add(&coin, 0.07, 0.22, 0.2);
    for i in 0..4 {
        t.add(&Strike { f: r.range(420.0, 520.0), modes: &BLOCK, mallet: 0.2, drop: 0.1, drop_ms: 4.0 }.ring(0.05), 0.12 + 0.04 * i as f32, 0.35, 0.0);
    }
    t.add(&weight(0.30, 260.0, 62.0, 0.02, 0.22), 0.30, 1.0, 0.0);
    t.add(&Strike { f: r.range(230.0, 260.0), modes: &with_t60(PAN, 0.7), mallet: 0.4, drop: 0.08, drop_ms: 10.0 }.ring(0.4), 0.30, 0.7, 0.0);
    t.add(&puff(0.05, 10_010 + v, |_| (1800.0, 0.7), |t| thud(t, 0.0008, 0.03)), 0.30, 0.6, 0.0);
    t
}

/// It has caught it: leather, and a "thank you" of a bell.
pub(super) fn caught(v: u32) -> Take {
    let mut r = Rand::new(10_100 + v);
    let mut t = Take::new(0.30);
    t.add(&weight(0.12, 300.0, 120.0, 0.012, 0.08), 0.0, 1.0, 0.0);
    t.add(&puff(0.06, 10_110 + v, |_| (900.0, 0.7), |t| thud(t, 0.001, 0.04)), 0.0, 1.0, 0.0);
    t.add(&Strike { f: r.range(1500.0, 1700.0), modes: &GLAZE, mallet: 0.12, drop: 0.0, drop_ms: 1.0 }.ring(0.2), 0.02, 0.22, 0.2);
    t
}

/// Snow on snow, as heavy as a car: a head comes off, or goes on again.
pub(super) fn snowhead(v: u32) -> Take {
    let mut r = Rand::new(10_200 + v);
    let mut t = Take::new(0.8);
    t.add(&weight(0.45, 190.0, 50.0, 0.04, 0.34), 0.0, 1.0, 0.0);
    for (i, pan) in [(0u32, -0.4), (1, 0.4)] {
        t.add(&rumble(0.6, 10_210 + v * 2 + i, |t| 1500.0 * fall(t, 0.4) + 200.0, |t| thud(t, 0.008, 0.4)), 0.0, 1.3, pan);
    }
    // (it creaks, as new snow does under a boot)
    let f = r.range(180.0, 230.0);
    let (mut o, mut lid) = (Osc::default(), Svf::default());
    let creak = sound(0.24, |t| lid.run(o.pulse(f + 160.0 * t, 0.15), 1300.0, 3.0).bp * ramp(t, 0.03) * (1.0 - ramp(t - 0.15, 0.08)));
    t.add(&creak, 0.10, 0.35, 0.0);
    t
}

/// The machine that looks after it: a gas engine with a cough, a chain, and a brush going round.
/// (Five turns of the engine, and round again.)
pub(super) fn machine() -> Take {
    const TURNS: f32 = 20.0;
    const SECS: f32 = 2.5;
    let mut t = Take::new(SECS);
    let f = TURNS / SECS;
    for (i, pan) in [(0u32, -0.45), (1, 0.45)] {
        let (mut r, mut body, mut air) = (Rand::new(10_300 + i), Svf::default(), Svf::default());
        let x = sound(SECS, |t| {
            let p = (t * f + 0.03 * i as f32).fract();
            // four strokes, the third of them late
            let q = (p * 4.0).fract();
            let n = (p * 4.0) as i32;
            let puff = fall(q, 0.45) * [1.0, 0.7, 0.85, 0.62][n as usize % 4];
            let thump = (std::f32::consts::TAU * 78.0 * q / (4.0 * f)).sin() * puff;
            let brush = 0.16 * (0.6 + 0.4 * (std::f32::consts::TAU * t * 4.0 / SECS * 2.0).sin());
            warm(1.5 * thump + body.run(r.noise() * puff, 520.0, 1.4).bp * 1.6) + air.run(r.noise(), 3400.0, 0.8).bp * brush
        });
        t.add(&x, 0.0, 0.8, pan);
    }
    t
}

/// A blade on ice, for as long as he glides: next to nothing, and one would miss it.
pub(super) fn glide() -> Take {
    const SECS: f32 = 3.0;
    let mut t = Take::new(SECS);
    for (i, pan) in [(0u32, -0.3), (1, 0.3)] {
        let (mut r, mut f, mut g) = (Rand::new(10_400 + i), Svf::default(), Svf::default());
        let x = sound(SECS, |t| {
            let w = std::f32::consts::TAU * t / SECS;
            let n = r.noise();
            f.run(n, 2900.0 + 420.0 * (3.0 * w).sin(), 2.2).bp + 0.6 * g.run(n, 6400.0, 1.0).bp * (0.8 + 0.2 * (7.0 * w).sin())
        });
        t.add(&x, 0.0, 0.8, pan);
    }
    t
}
