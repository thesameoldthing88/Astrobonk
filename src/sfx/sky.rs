//! What it sounds like when the sky does something (`events.rs`), for whoever has no recordings of
//! it: arithmetic, with a recorded instrument wherever there is one for the part. The recordings were
//! made from these, second by second, and what a picture waits for is at the same moment in both: the
//! dark 1.7 seconds into `umbra`, the ground at the end of `starfall`, the beat of `one_finger`.

use super::*;
use crate::bank::{any, held, moment, struck};

/// Something with a pitch in the band, or the nearest thing to it there is without one.
fn struck_or(who: &str, note: f32, secs: f32, v: u32, loud: f32) -> Take {
    struck(who, note, secs, v).unwrap_or_else(|| Take::mono(tooth(note, secs))).loud(loud)
}

/// A star on its way down: thin glass, sliding, and the air it goes through. It falls all the way,
/// gets closer all the way, and the ground cuts it off.
pub fn starfall(v: u32) -> Take {
    const SECS: f32 = 1.05;
    let mut r = Rand::new(6100 + v);
    let top = r.range(2300.0, 2800.0);
    let near = |t: f32| ramp(t, 0.30) * (0.25 + 0.75 * t / SECS) * (1.0 - ramp(t - SECS + 0.03, 0.03));
    let mut t = Take::new(SECS + 0.05);
    for (i, pan) in [(0u32, -0.4f32), (1, 0.4)] {
        let k = 1.0 + 0.008 * i as f32;
        t.add(&slither(SECS, |t| top * k * (1.0 - 0.74 * (t / SECS).powf(1.6)), |t| 0.5 * near(t)), 0.0, 0.55, pan);
        t.add(&puff(SECS, 6110 + v * 2 + i, |t| (6200.0 * (1.0 - 0.80 * t / SECS), 1.6), |t| near(t) * ramp(t, 0.8)), 0.0, 1.0, pan);
    }
    // what comes off it on the way
    for i in 0..10 {
        let x = i as f32 / 10.0;
        let f = top * (1.9 - 1.1 * x) * r.range(0.92, 1.08);
        t.add(&slither(0.10, |_| f, |t| ramp(t, 0.002) * fall(t, 0.09)), 0.10 + 0.85 * x, r.range(0.10, 0.22), r.range(-0.8, 0.8));
    }
    t
}

/// ...and it is here: a round soft thump with a drawer full of glass in it, which goes on ringing.
pub fn starhit(v: u32) -> Take {
    let mut t = Take::new(1.9);
    t.lay(&any("boom", v).unwrap_or_else(|| boom(v)).loud(-19.0), 0.0, 1.0);
    t.add(&weight(0.5, 150.0, 40.0, 0.05, 0.42), 0.0, 0.10, 0.0);
    for (i, n) in [79.0f32, 84.0, 91.0, 96.0, 98.0, 103.0].iter().enumerate() {
        let at = [0.0, 0.015, 0.09, 0.17, 0.27, 0.38][i];
        t.lay(&struck_or("i_glock", *n, 1.3, v + i as u32, -23.0 - 1.2 * i as f32).swung(if i % 2 == 0 { -0.5 } else { 0.5 }), at, 1.0);
    }
    t.fade(0.0, 0.5)
}

/// The light goes. Everybody breathes in for as long as it takes, on a chord with no third in it,
/// so that nobody can say how it is meant. When it is dark something very big sits down, a long
/// way below hearing, and there is one note left, high up, going round the edge of a glass.
/// (It begins as they look up. The dark is 1.7 seconds in.)
pub fn umbra(_: u32) -> Take {
    const DARK: f32 = 1.70;
    let mut t = Take::new(8.4);
    // in
    let up = |t: f32| (t / DARK).clamp(0.0, 1.0).powf(1.8) * (1.0 - ramp(t - DARK, 0.10));
    for (i, (n, pan)) in [(48.0f32, 0.0f32), (55.0, -0.4), (62.0, 0.4), (67.0, 0.0)].into_iter().enumerate() {
        t.lay(&choir(n, 1.9, &OO, &OO, 6200 + i as u32).loud(-22.0).swung(pan).each(|s, l, r| (l * up(s), r * up(s))), 0.0, 1.0);
    }
    for (i, pan) in [(0u32, -0.7), (1, 0.7)] {
        let (mut n, mut throat) = (Pink::new(6210 + i), Throat::default());
        t.add(&sound(1.8, |t| throat.say(n.next(), &OO, &EE, ramp(t, DARK)) * up(t)), 0.0, 1.6, pan);
    }
    // down
    t.add(&weight(3.0, 96.0, 30.0, 0.16, 2.4), DARK, 0.42, 0.0);
    t.add(&rumble(3.2, 6220, |t| 260.0 * fall(t, 3.0) + 40.0, |t| thud(t, 0.02, 2.6)), DARK, 0.50, 0.0);
    if let Some(low) = struck("i_timp", 36.0, 2.0, 0) {
        t.lay(&low.loud(-24.0), DARK, 1.0);
    }
    // and round and round
    for (i, (n, g, pan)) in [(91.0f32, 1.0f32, -0.5f32), (98.0, 0.55, 0.5), (103.0, 0.22, 0.0)].into_iter().enumerate() {
        let f = hz(n);
        let turns = 0.31 + 0.09 * i as f32;
        for (k, lean) in [(1.0f32, 0.0f32), (1.0013, 0.3)] {
            t.add(&slither(6.2, |_| f * k, |t| ramp(t, 1.3) * (1.0 - ramp(t - 3.0, 3.1)) * (0.62 + 0.38 * ((t * turns + lean) * std::f32::consts::TAU).sin())), DARK + 0.35, 0.035 * g, pan);
        }
    }
    t.fade(0.02, 0.8)
}

/// A bead of sun: one bright note on the rim of a glass, and then, a third of a second behind it,
/// the day, with everybody singing. Always in the major, whatever this world makes of it otherwise,
/// and with "bring back" in the middle of it on the music box.
pub fn diamond(_: u32) -> Take {
    let mut t = Take::new(5.2);
    for (at, n, loud, pan) in [(0.0f32, 96.0f32, -19.0f32, 0.0f32), (0.02, 103.0, -25.0, 0.4), (0.11, 108.0, -28.0, -0.4)] {
        t.lay(&struck_or("i_glass", n, 1.6, 0, loud).swung(pan), at, 1.0);
        t.lay(&struck_or("i_glock", n, 1.8, 0, loud - 3.0).swung(-pan), at, 1.0);
    }
    // the day comes up like a tide and goes out like one
    let tide = |t: f32| ramp(t, 1.5).powf(1.4) * (1.0 - ramp(t - 2.2, 2.2));
    for (i, (n, pan)) in [(48.0f32, 0.0f32), (55.0, -0.3), (64.0, 0.4), (67.0, -0.5), (72.0, 0.2), (76.0, 0.5)].into_iter().enumerate() {
        t.lay(&choir(n, 4.0, &OO, &AH, 6300 + i as u32).loud(-25.0).swung(pan).each(|s, l, r| (l * tide(s), r * tide(s))), 0.30, 1.0);
        if let Some(bow) = held("i_strings", n, 4.0, 0.5, i as u32) {
            t.lay(&bow.loud(-25.0).swung(-pan).each(|s, l, r| (l * tide(s), r * tide(s))), 0.30, 1.0);
        }
    }
    let crash = crate::bank::bank().label("i_cymbal", 0).and_then(|l| l.hit_at).unwrap_or(0.0);
    if let Some(swell) = moment("i_cymbal", 0, 1.2f32.min(crash)) {
        t.lay(&swell.loud(-27.0), 1.62 - 1.2f32.min(crash), 1.0);
    }
    for (at, n) in [(1.05f32, 79.0f32), (1.62, 84.0)] {
        t.lay(&struck_or("i_box", n, 2.0, 0, -20.0), at, 1.0);
    }
    t.fade(0.0, 0.9)
}

/// Every cap on the planet opens at once: a great many small rubber hinges, near and far, and under
/// them a chord that ought not to be as lovely as it is.
pub fn unfold(_: u32) -> Take {
    let mut r = Rand::new(6400);
    let mut t = Take::new(3.8);
    for i in 0..14u32 {
        let far = r.unit();
        let one = any("spore", i).unwrap_or_else(|| spore(i)).loud(-21.0 - 13.0 * far).swung(r.range(-0.9, 0.9));
        t.lay(&one, 0.10 + 1.5 * far.powf(0.7) + r.range(0.0, 0.12), 1.0);
    }
    let glow = |t: f32| ramp(t, 1.5) * (1.0 - ramp(t - 1.7, 1.6));
    for (i, (n, pan)) in [(43.0f32, 0.0f32), (50.0, -0.5), (58.0, 0.5), (61.0, 0.0), (69.0, 0.3)].into_iter().enumerate() {
        t.lay(&choir(n, 3.2, &OO, &AH, 6410 + i as u32).loud(-26.0).swung(pan).each(|s, l, r| (l * glow(s), r * glow(s))), 0.15, 1.0);
    }
    // and a little light comes out
    for i in 0..9 {
        let n = [86.0f32, 91.0, 93.0, 98.0, 103.0][r.bits() as usize % 5];
        t.add(&tooth(n, 0.9), 1.1 + 0.16 * i as f32 + r.range(0.0, 0.08), r.range(0.02, 0.06), r.range(-0.9, 0.9));
    }
    t.fade(0.0, 0.6)
}

/// The wave is home, and the whole planet breathes out: the chord it opened with, the sore note in it
/// put right, going down like a chest; and what light there was goes up, one after another, each a
/// little further apart than the last and a little further away.
pub fn let_go(_: u32) -> Take {
    let mut r = Rand::new(6450);
    let mut t = Take::new(4.6);
    let out = |t: f32| ramp(t, 0.16) * (1.0 - ramp(t - 0.30, 2.6)).powf(1.5);
    for (i, (n, pan)) in [(43.0f32, 0.0f32), (50.0, -0.5), (58.0, 0.5), (62.0, 0.0), (69.0, 0.3)].into_iter().enumerate() {
        t.lay(&choir(n, 2.9, &AH, &OO, 6460 + i as u32).loud(-25.0).swung(pan).each(|s, l, r| (l * out(s), r * out(s))), 0.0, 1.0);
    }
    for (i, pan) in [(0u32, -0.6), (1, 0.6)] {
        let (mut n, mut throat) = (Pink::new(6470 + i), Throat::default());
        t.add(&sound(2.2, |t| throat.say(n.next(), &AH, &OO, ramp(t, 1.6)) * ramp(t, 0.10) * (1.0 - ramp(t - 0.2, 1.9))), 0.0, 1.1, pan);
    }
    let scale = [74.0f32, 79.0, 82.0, 86.0, 91.0, 93.0, 98.0, 103.0];
    for i in 0..15usize {
        let x = i as f32 / 14.0;
        let n = scale[(i * scale.len() / 15 + (r.bits() as usize & 1)).min(scale.len() - 1)];
        t.lay(&struck_or("i_glock", n, 1.4, i as u32, -27.0 - 13.0 * x).swung(r.range(-0.9, 0.9)), 0.12 + 1.5 * x + 1.2 * x * x + r.range(0.0, 0.05), 1.0);
    }
    t.fade(0.0, 0.9)
}

/// "My Bonnie lies over the ocean, my Bonnie lies over the sea." Somebody plays it on one finger, on
/// a piano nobody has tuned since, at the other end of a very long line. He does not play the rest.
/// (Beats, and the note; three to a bar.)
const ONE_FINGER: [(f32, f32); 17] = [
    (0.0, 67.0), (1.0, 76.0), (2.0, 74.0), (3.0, 72.0), (4.0, 74.0), (5.0, 72.0), (6.0, 69.0), (7.0, 67.0), (8.0, 64.0),
    (12.0, 67.0), (13.0, 76.0), (14.0, 74.0), (15.0, 72.0), (16.0, 72.0), (17.0, 71.0), (18.0, 72.0), (19.0, 74.0),
];
/// Seconds a beat of it takes.
const ONE_FINGER_BEAT: f32 = 0.50;

pub fn one_finger(minor: bool) -> Take {
    // an old upright: every string of it a little sharper than the one below it ought to be
    let strings = [Mode(1.0, 1.0, 2.6), Mode(1.0022, 0.55, 2.0), Mode(2.004, 0.50, 1.6), Mode(3.015, 0.34, 1.0), Mode(4.04, 0.20, 0.7), Mode(5.08, 0.11, 0.45), Mode(6.15, 0.06, 0.3)];
    let mut r = Rand::new(6500);
    let end = ONE_FINGER[ONE_FINGER.len() - 1].0 * ONE_FINGER_BEAT;
    let mut t = Take::new(end + 4.2);
    for (i, (beat, note)) in ONE_FINGER.into_iter().enumerate() {
        let note = if minor && matches!(note as i32 % 12, 4 | 9) { note - 1.0 } else { note };
        // he has to look for some of them
        let late = r.range(0.0, 0.045) + if beat % 3.0 == 0.0 { 0.02 } else { 0.0 };
        let firm = if beat % 3.0 == 1.0 { 1.0 } else { r.range(0.62, 0.82) };
        let at = beat * ONE_FINGER_BEAT + late;
        let ring = Strike { f: hz(note), modes: &strings, mallet: 0.9, drop: 0.0, drop_ms: 1.0 }.ring(if i == ONE_FINGER.len() - 1 { 4.0 } else { 1.9 });
        t.add(&ring, at, firm, 0.0);
        // the finger, and the wood under the key
        t.add(&Strike { f: 190.0, modes: &BLOCK, mallet: 0.7, drop: 0.1, drop_ms: 4.0 }.ring(0.07), at, 0.10 * firm, 0.0);
    }
    // down the line: no bottom, no top, and it comes and goes
    let (mut lo, mut hi, mut slow) = (Svf::default(), Svf::default(), Pole::default());
    let mut n = Rand::new(6510);
    t.each(|_, l, _| {
        let fades = (1.0 + 26.0 * slow.lp(n.noise(), 0.7)).clamp(0.55, 1.25);
        let x = warm(lo.run(l * 1.5, 330.0, 0.8).hp * 1.2);
        let x = hi.run(x, 2500.0, 0.9).lp * fades;
        (x, x)
    })
    .fade(0.0, 1.2)
}

/// A tall column of dust that is going round: two breaths chasing each other, and whatever it has
/// picked up, knocking.
pub fn whirl() -> Take {
    const SECS: f32 = 4.4;
    let mut t = Take::new(SECS);
    let turns = 7.0 / SECS;
    for (i, side) in [(0u32, 0.0f32), (1, 0.5)] {
        let (mut n, mut f, mut g) = (Pink::new(6600 + i), Svf::default(), Svf::default());
        let mut body = Take::new(SECS);
        let round = |t: f32| 0.5 + 0.5 * ((t * turns + side) * std::f32::consts::TAU).sin();
        let howl = sound(SECS, |t| {
            let x = n.next();
            let near = round(t);
            (f.run(x, 380.0 + 520.0 * near, 3.2).bp * 1.3 + g.run(x, 1500.0 + 1300.0 * near, 1.1).bp * 0.55) * (0.35 + 0.65 * near)
        });
        body.add(&howl, 0.0, 1.0, if i == 0 { -0.55 } else { 0.55 });
        t.lay(&body, 0.0, 1.0);
    }
    let mut r = Rand::new(6620);
    for _ in 0..15 {
        let tin = [Mode(1.0, 1.0, 0.09), Mode(1.62, 0.7, 0.06), Mode(2.71, 0.5, 0.04)];
        let f = r.range(620.0, 1500.0);
        t.add(&Strike { f, modes: &tin, mallet: 0.35, drop: 0.05, drop_ms: 5.0 }.ring(0.12), r.range(0.1, SECS - 0.8), r.range(0.02, 0.07), r.range(-0.9, 0.9));
    }
    seamless(t, 0.6)
}

/// The snow on an empty channel.
pub fn snow() -> Take {
    let mut t = Take::new(5.0);
    for (i, pan) in [(0u32, -0.8f32), (1, 0.8)] {
        let mut r = Rand::new(6700 + i);
        let (mut a, mut b, mut slow) = (Svf::default(), Svf::default(), Pole::default());
        let hiss = sound(5.0, |_| {
            let swell = 0.85 + 5.0 * slow.lp(r.noise(), 0.6);
            let x = a.run(r.noise(), 900.0, 0.7).hp;
            b.run(x, 6400.0, 0.7).lp * swell.clamp(0.6, 1.2)
        });
        t.add(&hiss, 0.0, 1.0, pan);
    }
    seamless(t, 0.8)
}
