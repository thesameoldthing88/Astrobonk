//! What the new neighbours sound like (`neighbours::noise` plays them). All of these are played
//! by arithmetic until somebody records them; where there is a recording that will do, it is
//! lent to them, at another speed.

use super::*;

/// Somebody else's recording, played faster or slower by so many semitones.
pub(super) fn lent(name: &str, v: u32, semitones: f32) -> Option<Take> {
    let from = bank::any(name, v)?;
    let rate = exp2(semitones / 12.0);
    let bend = |x: &[f32]| -> Vec<f32> {
        let at = |i: isize| x.get(i.max(0) as usize).copied().unwrap_or(0.0);
        (0..(x.len() as f32 / rate) as usize)
            .map(|n| {
                let p = n as f32 * rate;
                let i = p as isize;
                hermite(at(i - 1), at(i), at(i + 1), at(i + 2), p - i as f32)
            })
            .collect()
    };
    Some(Take { l: bend(&from.l), r: bend(&from.r) })
}

/// Splitshroom: a lid that has been on for forty years comes off, and somebody was behind it.
pub(super) fn nest(v: u32) -> Take {
    let mut r = Rand::new(8100 + v);
    let mut t = Take::new(0.62);
    let f = r.range(250.0, 300.0);
    // the cork...
    t.add(&slither(0.085, |t| f * (1.0 + 3.1 * (t / 0.065).powf(1.4)), |t| thud(t, 0.0015, 0.10) * (1.0 - ramp(t - 0.055, 0.03))), 0.0, 1.0, 0.0);
    t.add(&puff(0.05, 8110 + v, |_| (2300.0, 0.6), |t| thud(t, 0.0006, 0.026)), 0.0, 0.55, 0.0);
    // ...the two halves of the shell, which are wood and empty...
    for (at, k, g, pan) in [(0.018, 1.0, 0.85, -0.35), (0.115, 1.34, 0.50, 0.40), (0.235, 1.12, 0.26, -0.15)] {
        let cup = Strike { f: 390.0 * k * r.range(0.96, 1.04), modes: &with_t60(HOLLOW, 0.75), mallet: 0.28, drop: 0.12, drop_ms: 8.0 }.ring(0.2);
        t.add(&cup, at, g, pan);
    }
    // ...and "hup", from inside
    for (at, k) in [(0.10, 1.0), (0.17, 1.19)] {
        let hup = slither(0.085, |t| 620.0 * k * (1.0 + 4.5 * t), |t| ramp(t, 0.012) * (1.0 - ramp(t - 0.045, 0.04)));
        t.add(&hup, at + r.range(0.0, 0.015), 0.22, if k > 1.0 { 0.3 } else { -0.3 });
    }
    t
}

/// Chorus Node: a button goes down, the tone, and the tape runs on for a moment.
pub(super) fn beep(v: u32) -> Take {
    let mut t = Take::new(0.86);
    let key = Strike { f: 760.0, modes: &BLOCK, mallet: 0.3, drop: 0.2, drop_ms: 5.0 }.ring(0.06);
    t.add(&key, 0.0, 0.7, 0.0);
    let (mut o, mut lid, mut top) = (Osc::default(), Svf::default(), Pole::default());
    let tone = sound(0.52, |t| {
        // forty years old, and so is its motor
        let flutter = 1.0 + 0.0045 * (t * 47.0).sin() + 0.004 * (t * 9.0 + v as f32).sin();
        let on = ramp(t, 0.006) * (1.0 - ramp(t - 0.46, 0.03));
        let x = lid.run(o.bent(985.0 * flutter, 0.55), 1500.0, 1.1).bp;
        warm(top.lp(x, 3600.0) * 2.4) * on
    });
    t.add(&tone, 0.05, 0.85, 0.0);
    // tape
    t.add(&puff(0.76, 8210 + v, |t| (3300.0 + 300.0 * (t * 31.0).sin(), 0.9), |t| 0.10 * ramp(t, 0.02) * (1.0 - ramp(t - 0.62, 0.12))), 0.04, 1.0, 0.0);
    t.add(&key, 0.70, 0.35, 0.0);
    t
}

/// Orbiter Wisp: it is measuring how far away you are. Three times, and then it knows.
pub(super) fn sonar(v: u32) -> Take {
    let mut t = Take::new(0.72);
    for (i, at) in [0.0f32, 0.27, 0.47].into_iter().enumerate() {
        let f = [1175.0, 1397.0, 1760.0][i] * (1.0 + 0.004 * v as f32);
        let (mut o, mut top) = (Osc::default(), Pole::default());
        let blip = sound(0.17, |t| {
            let on = ramp(t, 0.003) * fall((t - 0.03).max(0.0), 0.12);
            top.lp(warm(o.bent(f, 0.35 + 0.35 * i as f32) * 1.6), 4600.0) * on
        });
        t.add(&blip, at, 0.55 + 0.16 * i as f32, 0.0);
        t.add(&blip, at + 0.075, 0.14, if i % 2 == 0 { 0.6 } else { -0.6 });
    }
    t
}

/// Graviton: something the size of a coin has gone round once too often.
pub(super) fn choke(v: u32) -> Take {
    let mut r = Rand::new(8300 + v);
    let mut t = Take::new(0.95);
    let (mut o, mut lid) = (Osc::default(), Svf::default());
    let motor = sound(0.36, |t| {
        let f = 118.0 - 150.0 * t;
        let gag = 0.5 + 0.5 * (t * (62.0 + 70.0 * t)).sin();
        lid.run(warm(o.saw(f) * 1.6), 640.0 + 260.0 * gag, 1.8).bp * gag * ramp(t, 0.004) * (1.0 - ramp(t - 0.30, 0.05))
    });
    t.add(&motor, 0.0, 1.0, 0.0);
    // hh-PFFF
    t.add(&puff(0.5, 8310 + v, |t| (2600.0 * fall(t, 0.5) + 420.0, 0.75), |t| thud(t, 0.006, 0.42)), 0.31, 1.0, 0.0);
    t.add(&weight(0.22, 210.0, 70.0, 0.02, 0.16), 0.31, 0.7, 0.0);
    for i in 0..7 {
        let bit = Strike { f: r.range(900.0, 2600.0), modes: &BLOCK, mallet: 0.2, drop: 0.1, drop_ms: 3.0 }.ring(0.05);
        t.add(&bit, 0.40 + 0.055 * i as f32 + r.range(0.0, 0.03), r.range(0.10, 0.26), r.range(-0.7, 0.7));
    }
    t
}

/// Its bag: a paper bag, blown up and hit, with everybody's change in it.
pub(super) fn bag(v: u32) -> Take {
    let mut r = Rand::new(8400 + v);
    let mut t = Take::new(1.25);
    t.add(&puff(0.05, 8410 + v, |_| (1700.0, 0.4), |t| thud(t, 0.0006, 0.030)), 0.0, 1.2, 0.0);
    t.add(&weight(0.40, 260.0, 60.0, 0.030, 0.28), 0.0, 0.85, 0.0);
    for (i, pan) in [(0u32, -0.6), (1, 0.6)] {
        t.add(&puff(0.8, 8420 + v * 2 + i, |t| (3400.0 * fall(t, 0.5) + 500.0, 0.6), |t| thud(t, 0.01, 0.62)), 0.01, 0.75, pan);
    }
    for i in 0..16 {
        let f = r.range(1900.0, 5200.0);
        let coin = Strike { f, modes: &GLAZE, mallet: 0.08, drop: 0.0, drop_ms: 1.0 }.ring(0.12);
        t.add(&coin, 0.10 + 0.055 * i as f32 + r.range(0.0, 0.05), r.range(0.10, 0.30) * (1.0 - 0.045 * i as f32), r.range(-0.9, 0.9));
    }
    if let Some(b) = lent("boom", v, 5.0) {
        t.lay(&b.loud(-22.0), 0.0, 0.5);
    }
    t
}

/// Static Herald. Shhh.
pub(super) fn shush(v: u32) -> Take {
    let mut t = Take::new(1.5);
    let secs = [1.15, 0.98, 1.3][v as usize % 3];
    for (i, pan) in [(0u32, -0.25), (1, 0.25)] {
        let sh = puff(
            1.45,
            8510 + v * 2 + i,
            // (a mouth, closing round it: the hiss comes down a little as she runs out of patience)
            |t| (3300.0 - 700.0 * ramp(t, secs) + 500.0 * ramp(t, 0.12), 1.15),
            |t| ramp(t, 0.16).powf(1.6) * (0.72 + 0.28 * ramp(t, 0.5)) * (1.0 - ramp(t - secs, 0.18)).powi(2),
        );
        t.add(&sh, 0.0, 1.0, pan);
        let air = puff(1.45, 8530 + v * 2 + i, |_| (6800.0, 0.8), |t| 0.35 * ramp(t, 0.2) * (1.0 - ramp(t - secs, 0.14)));
        t.add(&air, 0.0, 1.0, -pan);
    }
    t
}

/// Glowspore Horror: hee hee hee. (Somebody else's laugh, for now, and a size too small.)
pub(super) fn giggle(v: u32) -> Take {
    // (two laughs between three takes: nobody laughs the same laugh twice)
    if let Some(ha) = lent("m_laugh", v, 6.0 + 1.5 * v as f32) {
        return ha;
    }
    let mut r = Rand::new(8600 + v);
    let mut t = Take::new(1.0);
    let mut at = 0.0;
    for i in 0..6 {
        let f = 1060.0 - 62.0 * i as f32 + r.range(-20.0, 20.0);
        let (mut o, mut mouth) = (Osc::default(), Svf::default());
        let hee = sound(0.11, |t| mouth.run(o.saw(f * (1.0 + 0.10 * (1.0 - ramp(t, 0.07)))), 2350.0, 2.4).bp * ramp(t, 0.012) * (1.0 - ramp(t - 0.055, 0.045)));
        t.add(&hee, at, 0.9 - 0.08 * i as f32, 0.0);
        at += r.range(0.115, 0.145);
    }
    t
}

/// ...and what is in it: a handful of boiled sweets in a paper donkey, and somebody's stick.
pub(super) fn sweets(v: u32) -> Take {
    let mut r = Rand::new(8700 + v);
    let mut t = Take::new(0.42);
    t.add(&puff(0.06, 8710 + v, |_| (1250.0, 0.6), |t| thud(t, 0.0008, 0.045)), 0.0, 1.0, 0.0);
    t.add(&Strike { f: r.range(300.0, 350.0), modes: &with_t60(HOLLOW, 0.5), mallet: 0.4, drop: 0.2, drop_ms: 6.0 }.ring(0.1), 0.0, 0.7, 0.0);
    let mut at = 0.03;
    for i in 0..9 {
        let hard = Strike { f: r.range(2300.0, 4600.0), modes: &BLOCK, mallet: 0.10, drop: 0.0, drop_ms: 1.0 }.ring(0.04);
        t.add(&hard, at, r.range(0.3, 0.6) * (1.0 - 0.08 * i as f32), r.range(-0.6, 0.6));
        at += r.range(0.012, 0.045);
    }
    t
}

/// Graviton again, for as long as it breathes in: a motor that is older than you are, and all
/// that air. (`Cmd::Hold`'s speed is the motor's: it starts slowly and it stops slowly.)
pub(super) fn suction() -> Take {
    const SECS: f32 = 2.4;
    let mut t = Take::new(SECS);
    for (i, pan) in [(0u32, -0.45), (1, 0.45)] {
        let (mut a, mut b, mut whine, mut body) = (Osc::default(), Osc::default(), Osc::default(), Svf::default());
        let (mut n, mut low, mut high) = (Pink::new(8800 + i), Svf::default(), Svf::default());
        let hum = sound(SECS, |t| {
            let wobble = 1.0 + 0.006 * (t * 13.0 + i as f32).sin();
            let x = a.saw(112.0 * wobble) + 0.5 * b.saw(224.7 * wobble) + 0.22 * whine.sine(1346.0 * wobble);
            body.run(warm(x), 520.0, 0.8).bp
        });
        let air = sound(SECS, |t| {
            let x = n.next();
            let gust = 0.85 + 0.15 * (t * std::f32::consts::TAU * 2.5 + 2.0 * i as f32).sin();
            (low.run(x, 640.0, 0.9).bp + 0.7 * high.run(x, 2300.0 * gust, 0.8).bp) * gust
        });
        t.add(&hum, 0.0, 0.55, pan);
        t.add(&air, 0.0, 1.5, pan);
    }
    seamless(t, 0.5)
}
