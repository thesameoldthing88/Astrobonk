//! The players. Each one takes a note and hands back a recording of it, dry; which hall they
//! are standing in is the mixer's business, and what they play is `score.rs`'s.
//!
//! Most of them have been in a studio: if their instrument is in the `bank`, a few real notes
//! of it become whichever note is asked for. If it is not, the player builds a toy of it out of
//! arithmetic, which is how all of them began. (Toys on purpose. This is a game about a small
//! man and a turtle: a perfect trumpet would be the wrong trumpet.)

use crate::bank::{self, Breath};
use crate::synth::*;
use std::f32::consts::TAU;

/// A melody as (when, note, how long), in seconds: what a player needs to know who does not
/// lift the bow between notes.
pub type Line = [(f32, f32, f32)];

// ---------------------------------------------------------------------------------------------
// The music box
// ---------------------------------------------------------------------------------------------

/// How far each tooth of an old comb is out of true, in cents. Always the same for the same
/// tooth, because it is the same comb. The A above middle C has been bent since before we
/// found it, and it is the "bring" of the second "bring BACK".
fn comb_wear(note: f32, wear: f32) -> f32 {
    let k = (note as i32).rem_euclid(24) as u32;
    let mut r = Rand::new(77 + k);
    let bent = if note as i32 == 69 || note as i32 == 81 { -17.0 } else { 0.0 };
    (r.noise() * 6.0 + bent) * wear
}

/// One tooth of steel, plucked by a pin, screwed to a wooden lid. `wear` 1 is a music box that
/// has been in a crash, 0 one that somebody mended.
pub fn music_box(note: f32, wear: f32) -> Take {
    if let Some(t) = bank::struck("i_box", note + comb_wear(note, wear) / 100.0, 3.0, 0) {
        return t;
    }
    tooth(note, comb_wear(note, wear), 0.55, |_| 0.0)
}

/// The same comb after a winter in a cellar. Rust is weight, and a tooth with weight on it is
/// flat. Every one of them is, but no two neighbours by the same amount, so the box is out with
/// the choir, and every step of the tune is a little too wide or a little too narrow. And it
/// does not hold still: the tape it is on has been left somewhere damp, and what is already
/// ringing droops and comes back.
pub fn rusty_box(note: f32) -> Take {
    let rust = match (note as i32).rem_euclid(12) {
        3 => 28.0,
        8 => 31.0,
        2 => 52.0,
        7 => 50.0,
        11 => 55.0,
        _ => 42.0,
    };
    let mut r = Rand::new(1306 + note as u32 * 11);
    let (start, rate) = (r.unit(), r.range(0.85, 1.25));
    // (the two halves of the tooth no longer agree either: that is the shiver in it)
    let shiver = r.range(3.2, 4.6);
    let sway = |t: f32| ramp(t, 0.35) * 13.0 * ((t * rate + start) * TAU).sin() - 9.0 * ramp(t, 1.6);
    let flat = note - rust / 100.0;
    // the box that was recorded has been looked after, so the damp gets at the recording instead
    if let (Some(mut t), Some(half)) = (bank::struck("i_box", flat, 3.0, 0), bank::struck("i_box", flat + 12.0 * (1.0 + shiver / hz(flat)).log2(), 3.0, 0)) {
        t.lay(&half, 0.0, 0.42);
        return Take { l: warp(t.l, sway), r: warp(t.r, sway) }.fade(0.0, 0.25);
    }
    tooth(note, -rust, shiver, sway)
}

/// `off` cents out of true, its two prongs beating `shiver` times a second, and `sway` cents
/// on top of that as it rings.
fn tooth(note: f32, off: f32, shiver: f32, sway: impl Fn(f32) -> f32) -> Take {
    let f = hz(note + off / 100.0);
    let long = 3.0 * (523.0 / f).powf(0.55);
    let secs = (long * 0.80).min(3.0);
    let modes = [
        Mode(1.0, 1.0, long),
        Mode(1.0 + shiver / f, 0.42, long * 0.92),
        Mode(2.003, 0.075, long * 0.35),
        Mode(3.0, 0.030, long * 0.22),
        Mode(6.267, 0.20, 0.16 * (523.0 / f).powf(0.4)),
        Mode(17.55, 0.075, 0.030),
    ];
    let mut x = warp(Strike { f, modes: &modes, mallet: 0.10, drop: 0.0035, drop_ms: 14.0 }.ring(secs), sway);
    // the lid it is screwed to, and the pin letting go
    let mut r = Rand::new(note as u32 * 7 + 3);
    let (mut box1, mut box2, mut pin) = (Svf::default(), Svf::default(), Svf::default());
    for (i, s) in x.iter_mut().enumerate().take(len(0.09)) {
        let t = i as f32 / SR;
        let n = r.noise();
        let knock = (box1.run(n, 390.0, 7.0).bp + 0.7 * box2.run(n, 910.0, 8.0).bp) * fall(t, 0.050);
        let tick = pin.run(n, 5200.0, 1.0).bp * fall(t, 0.0065);
        *s += (0.36 * knock + 0.24 * tick) * ramp(t, 0.0006);
    }
    Take::mono(x).fade(0.0, 0.25)
}

/// Play it back on a machine whose speed is this many cents out at each moment.
fn warp(x: Vec<f32>, cents: impl Fn(f32) -> f32) -> Vec<f32> {
    let at = |i: usize| x.get(i).copied().unwrap_or(0.0);
    let (mut pos, mut rate) = (0.0f64, 1.0f32);
    (0..x.len())
        .map(|i| {
            if i % 32 == 0 {
                rate = exp2(cents(i as f32 / SR) / 1200.0);
            }
            let k = pos as usize;
            let y = hermite(at(k.saturating_sub(1)), at(k), at(k + 1), at(k + 2), pos.fract() as f32);
            pos += rate as f64;
            y
        })
        .collect()
}

/// The pin comes round to where a tooth has snapped off, and strikes nothing.
pub fn dead_tooth(v: u32) -> Take {
    if let Some(t) = bank::any("deadtooth", v) {
        return t;
    }
    let mut r = Rand::new(970 + v);
    let (mut a, mut b, mut c) = (Svf::default(), Svf::default(), Svf::default());
    let stub = Strike { f: 2950.0 * r.range(0.96, 1.04), modes: &[Mode(1.0, 0.5, 0.030), Mode(1.7, 0.3, 0.020)], mallet: 0.10, drop: 0.03, drop_ms: 4.0 }.ring(0.12);
    let mut i = 0;
    Take::mono(sound(0.12, |t| {
        let n = r.noise();
        i += 1;
        (a.run(n, 390.0, 7.0).bp + 0.7 * b.run(n, 910.0, 8.0).bp) * ramp(t, 0.0006) * fall(t, 0.055) * 1.6 + 0.5 * c.run(n, 5200.0, 1.0).bp * ramp(t, 0.0003) * fall(t, 0.007) + 0.5 * stub[i - 1]
    }))
}

/// The key being wound: one click of the ratchet, and the spring taking it.
pub fn ratchet(v: u32) -> Take {
    if let Some(t) = bank::any("ratchet", v) {
        return t;
    }
    let mut r = Rand::new(900 + v);
    let mut t = Take::new(0.20);
    let pawl = Strike { f: 1450.0 * r.range(0.94, 1.06), modes: &[Mode(1.0, 1.0, 0.045), Mode(1.83, 0.7, 0.03), Mode(3.1, 0.5, 0.02)], mallet: 0.12, drop: 0.05, drop_ms: 3.0 };
    t.add(&pawl.ring(0.08), 0.0, 1.0, 0.1);
    t.add(&pawl.ring(0.06), 0.031 + 0.004 * r.unit(), 0.45, 0.1);
    let (mut n, mut f) = (Rand::new(950 + v), Svf::default());
    let spring = sound(0.17, |t| f.run(n.noise(), 520.0 + 900.0 * t, 6.0).bp * ramp(t, 0.02) * fall(t, 0.15));
    t.add(&spring, 0.0, 0.7, 0.1);
    t
}

// ---------------------------------------------------------------------------------------------
// Synthesisers
// ---------------------------------------------------------------------------------------------

/// Three slow oscillators a hair apart behind a soft filter, held down for as long as anyone
/// might want it. Four or five of these make a pad; the score lets go of them, and the width
/// comes from where it puts each voice.
pub fn pad(note: f32, secs: f32, open: f32, seed: u32) -> Take {
    if let Some(mut t) = bank::held("i_strings", note, secs - 0.5, 0.5, 0) {
        // the section, and behind it, where there are people who can sing that, somebody humming
        if note + capo() > 45.0 {
            if let Some(oo) = bank::held("i_oo", note, secs - 0.5, 0.5, 0) {
                t.lay(&oo, 0.0, 0.9);
            }
        }
        return t;
    }
    let f0 = hz(note);
    let mut r = Rand::new(seed + note as u32 * 13);
    let mut os = [(Osc::at(r.unit()), 0.0f32, 0.0f32), (Osc::at(r.unit()), -7.0, 0.0), (Osc::at(r.unit()), 7.5, 0.0)];
    let mut sub = Osc::at(r.unit());
    let (mut lid, drift, wave) = (Svf::default(), r.unit(), r.range(0.09, 0.15));
    let (mut g, mut i) = (0.0f32, 0usize);
    let x = sound(secs, |t| {
        let e = 1.0 - (1.0 - (t / 1.15).min(1.0)).powi(2);
        // everything that wanders does it slowly, so it only needs asking now and then
        if i % 64 == 0 {
            let sway = (t * wave + drift) * TAU;
            for (k, o) in os.iter_mut().enumerate() {
                o.2 = f0 * ((o.1 + 2.5 * (sway * (1.0 + 0.37 * k as f32)).sin()) / 1200.0).exp2();
            }
            g = (std::f32::consts::PI * open * (0.55 + 0.45 * e) * (1.0 + 0.16 * sway.sin()) / SR).tan();
        }
        i += 1;
        let y: f32 = os.iter_mut().map(|(o, _, f)| o.saw(*f)).sum();
        lid.run_g(y * 0.30 + 0.35 * sub.tri(f0), g, 1.33).lp * e
    });
    Take::mono(x).fade(0.0, 0.5)
}

/// The rolling bass of every film about a car and the rain. Short, dry, growls on the way in.
pub fn synth_bass(note: f32, held: f32, bite: f32) -> Take {
    if let Some(t) = bank::struck("i_bass", note, held + 0.12, 0) {
        return t;
    }
    let f = hz(note);
    let (mut a, mut b, mut c, mut lid) = (Osc::at(0.1), Osc::at(0.6), Osc::default(), Ladder::default());
    let env = Adsr::new(0.003, 0.14, 0.62, 0.045);
    let x = sound(held + 0.05, |t| {
        let y = 0.55 * a.saw(f * 1.003) + 0.45 * b.pulse(f * 0.9975, 0.42);
        let open = (f * 2.2 + 210.0) + bite * 2300.0 * fall(t, 0.20);
        let y = lid.run(y * 1.5, open, 0.30);
        (warm(y * 1.3) + 0.45 * c.sine(f)) * env.at(t, held)
    });
    Take::mono(x)
}

/// A plucked synth: two thin pulses and a filter that shuts behind them. Glass, at a distance.
pub fn synth_pluck(note: f32, ring: f32, open: f32) -> Take {
    let f = hz(note);
    let (mut a, mut b, mut lid) = (Osc::at(0.2), Osc::at(0.7), Svf::default());
    let x = sound(ring, |t| {
        let y = 0.5 * a.pulse(f * 1.002, 0.34 + 0.08 * (t * 5.0).sin()) + 0.5 * b.saw(f * 0.998);
        lid.run(y, 420.0 + f * 0.8 + open * fall(t, 0.22), 1.3).lp * ramp(t, 0.002) * fall(t, ring * 1.05)
    });
    Take::mono(x).fade(0.0, 0.03)
}

/// A singing saw: one voice that never takes a breath in the middle of a phrase. It leans into
/// each note from the last, and only shakes once it has settled. Half theremin, half lonely.
/// The chorus is what puts the lonely half on both sides of you.
pub fn singer(line: &Line, glide: f32, bright: f32, seed: u32) -> Take {
    let how = Breath { slide: glide, swell: 0.11, fade: 0.20, shake: (0.24, 5.3, 0.30), scoop: 0.5 };
    if let Some(t) = bank::sung("i_theremin", line, how, seed) {
        return t.chorus(1.6, 0.6, 0.22);
    }
    let end = line.iter().map(|n| n.0 + n.2).fold(0.0, f32::max) + 0.9;
    let mut r = Rand::new(seed);
    let (mut a, mut b, mut c, mut lid) = (Osc::default(), Osc::at(0.3), Osc::at(0.55), Svf::default());
    let (mut i, mut pitch, mut level, mut settled) = (0usize, line[0].1, 0.0f32, 0.0f32);
    let dt = 1.0 / SR;
    let (slide, swell, fade) = (1.0 - (-dt / glide).exp(), 1.0 - (-dt / 0.11).exp(), 1.0 - (-dt / 0.24).exp());
    let (mut wander, mut top) = (Pole::default(), Pole::default());
    let x = sound(end, |t| {
        while i + 1 < line.len() && t >= line[i + 1].0 {
            i += 1;
            settled = 0.0;
        }
        let (at, note, long) = line[i];
        let on = t >= at && t < at + long;
        if level < 0.02 {
            pitch = note; // a new breath starts on the note, not on the way to it
        }
        pitch += (note - pitch) * slide;
        level += (f32::from(u8::from(on)) - level) * if on { swell } else { fade };
        settled += dt;
        let shake = 0.26 * ramp(settled - 0.28, 0.7) * (t * 5.3 * TAU).sin() + 0.35 * wander.lp(r.noise(), 3.0);
        let f = hz(pitch + shake);
        let y = 0.62 * a.tri(f) + bright * (0.26 * b.saw(f * 1.004) + 0.26 * c.saw(f * 0.9965));
        top.lp(lid.run(y, 700.0 + f * (0.9 + 1.7 * level) + 1300.0 * bright * level, 0.8).lp, 4200.0) * level
    });
    Take::mono(x).chorus(2.6, 0.6, 0.38).fade(0.004, 0.1)
}

/// An open channel with nobody talking on it. The beeps are what Houston used to switch its
/// transmitters on and off from the other side of the world: 2525 hertz, a quarter of a second,
/// and somebody may speak; 2475, and nobody will. `secs` is when that second one sounds.
pub fn open_line(secs: f32) -> Take {
    // the click of the line opening, what is on it, and the click of nobody having said anything
    if let (Some(on), Some(air), Some(off)) = (bank::any("radio_on", 0), bank::any("hold_radio", 0), bank::any("radio_off", 1)) {
        let mut t = Take::new(secs + 0.45);
        t.lay(&on.loud(-20.0), 0.0, 1.0);
        let from = len(1.3 * secs).min(air.frames().saturating_sub(len(secs) + 1));
        let air = Take { l: air.l[from..].to_vec(), r: air.r[from..].to_vec() }.loud(-27.0);
        t.lay(&air.each(|t, l, r| (l * ramp(t - 0.04, 0.05) * (1.0 - ramp(t - secs + 0.03, 0.03)), r * ramp(t - 0.04, 0.05) * (1.0 - ramp(t - secs + 0.03, 0.03)))), 0.0, 1.0);
        t.lay(&off.loud(-21.0), secs, 1.0);
        return t.fade(0.0, 0.03);
    }
    const BEEP: f32 = 0.25;
    let (mut on, mut off, mut r) = (Osc::default(), Osc::default(), Pink::new(2525));
    let (mut lo, mut hi, mut fade) = (Svf::default(), Svf::default(), Pole::default());
    let mut slow = Rand::new(2475);
    let beep = |t: f32| ramp(t, 0.004) * (1.0 - ramp(t - BEEP + 0.006, 0.006));
    Take::mono(sound(secs + BEEP + 0.12, |t| {
        let line = hi.run(lo.run(r.next(), 3100.0, 0.7).lp, 340.0, 0.7).hp;
        let open = ramp(t - BEEP * 0.5, 0.03) * (1.0 - ramp(t - secs - BEEP, 0.10));
        let far = (0.75 + 5.0 * fade.lp(slow.noise(), 2.0)).clamp(0.35, 1.2);
        let end = if t > secs { off.sine(2475.0) * beep(t - secs) } else { 0.0 };
        on.sine(2525.0) * beep(t) + end + line * open * far * 0.42
    }))
    .fade(0.0, 0.03)
}

/// The boss's own guitar, which is a synthesiser with its fists up: root, fifth and octave
/// through too much drive, choked short with the heel of the hand or left to snarl.
pub fn snarl(note: f32, held: f32, open: f32, seed: u32) -> Take {
    let f = hz(note);
    let mut t = Take::new(held + 0.10);
    let env = Adsr::new(0.002, 0.22, if held < 0.16 { 0.25 } else { 0.74 }, 0.07);
    for (k, pan) in [(0u32, -0.75f32), (1, 0.75)] {
        let mut r = Rand::new(seed + k * 17 + note as u32);
        let mut os: Vec<(Osc, f32, f32)> = [(1.0, 1.0), (1.498, 0.8), (2.0, 0.6), (1.004, 0.7)].iter().map(|&(m, g)| (Osc::at(r.unit()), m * (1.0 + 0.0022 * r.noise()), g)).collect();
        let (mut lid, mut box1, mut hp) = (Ladder::default(), Svf::default(), Svf::default());
        let x = sound(held + 0.08, |t| {
            let y: f32 = os.iter_mut().map(|(o, m, g)| o.saw(f * *m) * *g).sum();
            let y = warm(y * 2.6 + 0.12);
            let y = lid.run(y, 500.0 + open * (0.45 + 0.55 * fall(t, 0.35)), 0.10);
            // a cabinet: a hump where the wood is, nothing left at the bottom but the note
            hp.run(y + 0.8 * box1.run(y, 1150.0, 1.1).bp, 62.0, 0.8).hp * env.at(t, held)
        });
        t.add(&x, 0.0, 0.7, pan);
    }
    t
}

// ---------------------------------------------------------------------------------------------
// Drums
// ---------------------------------------------------------------------------------------------

/// A kick that is mostly a small, quick fall down the stairs.
pub fn kick(hard: f32) -> Take {
    if let Some(t) = bank::any("i_kick", u32::from(hard < 0.5)) {
        return t;
    }
    let mut o = Osc::default();
    let mut r = Rand::new(5);
    let mut f = Svf::default();
    let x = sound(0.36, |t| {
        let body = o.sine(47.0 + 118.0 * (-t / 0.030).exp() + 620.0 * hard * (-t / 0.0032).exp()) * fall(t, 0.34);
        let click = f.run(r.noise(), 3400.0, 0.8).bp * fall(t, 0.008) * hard;
        warm(body * (1.5 + hard)) + 0.40 * click
    });
    Take::mono(x).fade(0.0005, 0.02)
}

/// A snare in a tiled room with somebody slamming the door on the echo. 1984, to the week.
pub fn gated_snare(v: u32) -> Take {
    if let Some(t) = bank::any("i_snare", v) {
        return t;
    }
    let mut r = Rand::new(30 + v);
    let mut t = Take::new(0.30);
    let (mut a, mut b, mut f, mut g) = (Osc::default(), Osc::default(), Svf::default(), Svf::default());
    let skin = sound(0.14, |t| (a.sine(182.0 + 90.0 * (-t / 0.012).exp()) + 0.5 * b.sine(331.0)) * fall(t, 0.10));
    let wires = sound(0.22, |t| {
        let n = r.noise();
        (f.run(n, 2100.0, 0.6).bp + 0.6 * g.run(n, 6500.0, 0.7).bp) * ramp(t, 0.0004) * fall(t, 0.17)
    });
    t.add(&skin, 0.0, 0.9, 0.0);
    t.add(&wires, 0.0, 1.0, 0.0);
    let dry = t.clone();
    let mut wet = t.verb(Room::new(12.0, 1.7, 5200.0, 3.0), 1.5, 0.12);
    for i in 0..wet.frames() {
        let gate = 1.0 - ramp(i as f32 / SR - 0.215, 0.035);
        let (dl, dr) = (dry.l.get(i).unwrap_or(&0.0), dry.r.get(i).unwrap_or(&0.0));
        wet.l[i] = warm((wet.l[i] * gate + 0.4 * dl) * 1.1);
        wet.r[i] = warm((wet.r[i] * gate + 0.4 * dr) * 1.1);
    }
    wet.trim()
}

/// A snare with no room and no manners: brushes on a crate, for people in a hurry.
pub fn brush(v: u32) -> Take {
    if let Some(t) = bank::any("i_snare", v) {
        return t;
    }
    let mut r = Rand::new(130 + v);
    let (mut a, mut f, mut g) = (Osc::default(), Svf::default(), Svf::default());
    let x = sound(0.13, |t| {
        let n = r.noise();
        let skin = a.sine(205.0 + 70.0 * (-t / 0.008).exp()) * fall(t, 0.07);
        (0.7 * skin + (f.run(n, 1700.0, 0.8).bp + 0.7 * g.run(n, 5200.0, 0.7).bp) * fall(t, 0.095)) * ramp(t, 0.0006)
    });
    Take::mono(x).fade(0.0, 0.01)
}

/// Six square waves that have never met, with everything below 7 kHz thrown away: a cymbal.
pub fn hat(ring: f32, v: u32) -> Take {
    let mut os = [205.3f32, 304.4, 369.6, 522.7, 540.0, 800.0].map(|f| (Osc::at(f * 0.013 + 0.07 * v as f32), f * 1.63));
    let (mut hp, mut hp2, mut r) = (Svf::default(), Svf::default(), Rand::new(61 + v));
    let x = sound(ring * 1.05 + 0.01, |t| {
        let y: f32 = os.iter_mut().map(|(o, f)| o.pulse(*f, 0.5)).sum::<f32>() * 0.16 + 0.5 * r.noise();
        hp2.run(hp.run(y, 7200.0, 0.8).hp, 6000.0, 0.7).hp * ramp(t, 0.0008) * fall(t, ring)
    });
    Take::mono(x).fade(0.0, 0.004)
}

/// A big thin cymbal, one ear at a time.
pub fn crash(ring: f32, seed: u32) -> Take {
    if let Some(t) = bank::moment("i_cymbal", 0, 0.0) {
        return t.fade(0.0, ring * 0.25);
    }
    let mut t = Take::new(ring);
    for (i, pan) in [(0u32, -0.7), (1, 0.7)] {
        let mut r = Rand::new(seed * 5 + i);
        let mut os = [411.0f32, 587.0, 733.0, 1033.0, 1319.0, 1777.0].map(|f| (Osc::at(r.unit()), f * (1.0 + 0.01 * i as f32)));
        let (mut hp, mut top) = (Svf::default(), Svf::default());
        let x = sound(ring, |t| {
            let y: f32 = os.iter_mut().map(|(o, f)| o.pulse(*f, 0.5)).sum::<f32>() * 0.10 + 0.8 * r.noise();
            let y = hp.run(y, 2600.0, 0.6).hp;
            (y + 0.6 * top.run(y, 7800.0, 0.8).bp) * thud2(t, 0.002, ring * 0.95)
        });
        t.add(&x, 0.0, 0.5, pan);
    }
    t.fade(0.0, ring * 0.25)
}

fn thud2(t: f32, a: f32, t60: f32) -> f32 {
    ramp(t, a) * (0.6 * fall(t, t60 * 0.45) + 0.4 * fall(t, t60))
}

/// A drum with a pitch: synth toms on the Moon, war toms on Mars.
pub fn tom(note: f32, ring: f32, skin: f32) -> Take {
    let f = hz(note);
    let mut o = Osc::default();
    let (mut r, mut lid) = (Rand::new(note as u32 + 41), Svf::default());
    let edge = Strike { f, modes: &[Mode(1.593, 0.35, ring * 0.35), Mode(2.136, 0.22, ring * 0.25), Mode(2.653, 0.14, ring * 0.18)], mallet: 1.0, drop: 0.12, drop_ms: 18.0 }.ring(ring);
    let mut i = 0;
    let x = sound(ring, |t| {
        let body = o.sine(f * (1.0 + 0.55 * (-t / 0.028).exp())) * fall(t, ring);
        let slap = lid.run(r.noise(), 1400.0, 0.7).lp * fall(t, 0.035) * skin;
        i += 1;
        warm((body + skin * edge[i - 1]) * 1.6) + 0.9 * slap
    });
    Take::mono(x).fade(0.0006, ring * 0.12)
}

/// The dungeon's kettle drum.
pub fn timpani(note: f32) -> Take {
    if let Some(t) = bank::struck("i_timp", note, 1.8, 0) {
        return t;
    }
    let f = hz(note);
    let modes = [Mode(1.0, 1.0, 1.7), Mode(1.505, 0.65, 1.2), Mode(1.98, 0.40, 0.8), Mode(2.44, 0.25, 0.5), Mode(2.98, 0.14, 0.3)];
    let mut t = Take::new(1.8);
    t.add(&Strike { f, modes: &modes, mallet: 3.0, drop: 0.045, drop_ms: 60.0 }.ring(1.8), 0.0, 1.0, 0.0);
    let (mut r, mut lid) = (Rand::new(88), Svf::default());
    t.add(&sound(0.10, |t| lid.run(r.noise(), 420.0, 0.7).lp * ramp(t, 0.003) * fall(t, 0.08)), 0.0, 1.6, 0.0);
    t.fade(0.0, 0.3)
}

/// Two bits of wood. Clip, clop. The horse is not coming back.
pub fn hoof(v: u32) -> Take {
    if let Some(t) = bank::struck("i_wood", [77.0, 72.0, 78.0, 71.0][v as usize % 4] - capo(), 0.3, 0) {
        return t;
    }
    let f = [690.0, 540.0, 720.0, 515.0][v as usize % 4];
    let modes = [Mode(1.0, 1.0, 0.055), Mode(1.9, 0.45, 0.04), Mode(3.2, 0.2, 0.025)];
    Take::mono(Strike { f, modes: &modes, mallet: 0.5, drop: 0.18, drop_ms: 5.0 }.ring(0.09))
}

/// The end of a bullwhip, breaking the sound barrier for nobody in particular.
pub fn whip() -> Take {
    let mut t = Take::new(0.42);
    let (mut r, mut f, mut g) = (Rand::new(71), Svf::default(), Svf::default());
    t.add(&sound(0.17, |t| f.run(r.noise(), 700.0 + 26_000.0 * t * t * 4.0, 2.2).bp * ramp(t, 0.15)), 0.0, 0.5, -0.4);
    let mut r = Rand::new(72);
    t.add(&sound(0.20, |t| g.run(r.noise(), 3100.0, 0.5).bp * fall(t, 0.055) * ramp(t, 0.0003)), 0.165, 2.4, 0.15);
    t
}

// ---------------------------------------------------------------------------------------------
// Strings
// ---------------------------------------------------------------------------------------------

/// The wooden box behind a plucked string: a few broad resonances mixed back in.
fn body(x: Vec<f32>, peaks: &[(f32, f32, f32)]) -> Vec<f32> {
    let mut fs = vec![Svf::default(); peaks.len()];
    x.into_iter()
        .map(|s| s + fs.iter_mut().zip(peaks).map(|(f, p)| f.run(s, p.0, p.1).bp * p.2).sum::<f32>())
        .collect()
}

/// A nylon string on a small wooden box, played with the side of the thumb.
pub fn nylon(note: f32, secs: f32, seed: u32) -> Take {
    let f = hz(note);
    let long = 2.6 * (220.0 / f).powf(0.45);
    let x = Pluck { f, t60: long, bright: 0.42, pick: 0.27, hard: 2600.0, twang: 0.05, seed }.play(secs);
    let x = body(x, &[(118.0, 5.0, 0.5), (226.0, 6.0, 0.5), (430.0, 5.0, 0.35)]);
    let mut lp = Pole::default();
    let mut dc = Pole::default();
    let x = x.into_iter().map(|s| dc.hp(lp.lp(s, 5200.0), 60.0)).collect();
    Take::mono(x).fade(0.0012, 0.12)
}

/// A steel string plucked hard, close to the bridge, on a guitar with a spring in the bottom
/// of its amplifier and the tremolo left on. It says "somebody is about to be shot".
pub fn twang(note: f32, secs: f32, seed: u32, drive: f32) -> Take {
    if let Some(t) = bank::struck("i_twang", note, secs, 0) {
        return t;
    }
    let f = hz(note);
    let long = 3.4 * (110.0 / f).powf(0.4);
    let a = Pluck { f, t60: long, bright: 0.88, pick: 0.12, hard: 7500.0, twang: 0.75, seed }.play(secs);
    let b = Pluck { f: f * 1.0025, t60: long, bright: 0.82, pick: 0.18, hard: 6000.0, twang: 0.65, seed: seed + 1 }.play(secs);
    let (mut lid, mut dc) = (Svf::default(), Pole::default());
    let mut dry: Vec<f32> = a.iter().zip(&b).map(|(x, y)| dc.hp(lid.run(warm((x + 0.7 * y) * drive), 4300.0, 1.1).lp, 70.0)).collect();
    for (i, s) in dry.iter_mut().enumerate() {
        let t = i as f32 / SR;
        *s *= 1.0 - 0.42 * ramp(t, 0.25) * (0.5 + 0.5 * (t * 5.6 * TAU).sin());
    }
    let mut t = Take::mono(dry.clone());
    let wet = spring(&dry, 0.55);
    t.add(&wet, 0.0, 0.30, 0.0);
    t.fade(0.0008, 0.15)
}

/// The thickest string of the same guitar, under a blanket. It is there for the gallop to
/// stand on. Everything above the wood of it is where blows land, and is theirs.
pub fn low_string(note: f32) -> Take {
    let (mut a, mut b) = (Svf::default(), Svf::default());
    twang(note, 0.55, 9, 2.4).each(|_, l, r| (a.run(l, 900.0, 0.8).lp, b.run(r, 900.0, 0.8).lp))
}

/// A steel coil with a guitar at one end. High notes travel along it more slowly than low
/// ones, so every echo comes back as a little falling "pew".
fn spring(x: &[f32], keep: f32) -> Vec<f32> {
    const STAGES: usize = 48;
    let mut ap = [[0.0f32; 2]; STAGES];
    let mut line = vec![0.0f32; len(0.0415)];
    let (mut w, mut lp) = (0usize, Pole::default());
    x.iter()
        .map(|s| {
            let back = line[w];
            let mut y = *s + keep * lp.lp(back, 3600.0);
            for a in ap.iter_mut() {
                // a first-order allpass: flat in level, late in the treble
                let out = -0.62 * y + a[0];
                a[0] = y + 0.62 * out;
                y = out;
            }
            line[w] = y;
            w = (w + 1) % line.len();
            y
        })
        .collect()
}

/// Six strings, one after another, and the hand that stops them.
pub fn strum(notes: &[f32], secs: f32, down: bool, choke: bool, seed: u32) -> Take {
    let mut t = Take::new(secs);
    let n = notes.len();
    for k in 0..n {
        let i = if down { k } else { n - 1 - k };
        let f = hz(notes[i]);
        let long = if choke { 0.09 } else { 1.5 * (196.0 / f).powf(0.4) };
        let x = Pluck { f, t60: long, bright: 0.80, pick: 0.14, hard: 6500.0, twang: 0.12, seed: seed + i as u32 }.play(secs);
        t.add(&body(x, &[(104.0, 4.0, 0.4), (205.0, 5.0, 0.4), (398.0, 4.0, 0.3)]), 0.0105 * k as f32, 0.4, -0.35 + 0.7 * i as f32 / n as f32);
    }
    let mut lids = [Pole::default(); 2];
    t.each(|_, l, r| (lids[0].lp(l, 6800.0), lids[1].lp(r, 6800.0))).cut_lows(80.0).fade(0.0005, 0.08)
}

/// A bow, short: three desks of low strings digging in together.
pub fn spiccato(note: f32, held: f32, seed: u32) -> Take {
    if let Some(t) = bank::struck("i_pizz", note, held + 0.35, 0) {
        return t;
    }
    let f = hz(note);
    let mut t = Take::new(held + 0.22);
    let mut r = Rand::new(seed + note as u32);
    let env = Adsr::new(0.018, 0.13, 0.42, 0.18);
    for pan in [-0.6f32, 0.0, 0.6] {
        let (mut o, mut p, mut lid) = (Osc::at(r.unit()), Osc::at(r.unit()), Svf::default());
        let d = 1.0 + 0.0042 * r.noise();
        let mut n = Rand::new(r.bits());
        let x = sound(held + 0.20, |t| {
            let y = o.saw(f * d) + 0.5 * p.saw(f * d * 1.0045) + 0.30 * n.noise() * fall(t, 0.06);
            lid.run(y, 480.0 + f * 1.8 + 1900.0 * fall(t, 0.16), 0.9).lp * env.at(t, held)
        });
        t.add(&body(x, &[(280.0, 4.0, 0.4), (520.0, 5.0, 0.3), (1300.0, 3.0, 0.25)]), 0.0, 0.4, pan);
    }
    t
}

/// A section of strings holding on: slower to speak than a synth and never quite still.
pub fn strings(note: f32, held: f32, attack: f32, bright: f32, seed: u32) -> Take {
    if let Some(t) = bank::held("i_strings", note, held, 0.75, 0) {
        return t;
    }
    let f = hz(note);
    let env = Adsr::new(attack, 1.0, 0.88, 0.75);
    let mut r = Rand::new(seed + note as u32 * 3);
    let mut os: Vec<_> = (0..5).map(|_| (Osc::at(r.unit()), r.noise() * 9.0, r.range(4.6, 6.1), r.unit())).collect();
    let (mut lid, mut top) = (Svf::default(), Pole::default());
    let x = sound(held + 0.75, |t| {
        let mut y = 0.0;
        for (o, cents, rate, ph) in os.iter_mut() {
            y += o.saw(f * ((*cents + 9.0 * ramp(t, 0.6) * ((t * *rate + *ph) * TAU).sin()) / 1200.0).exp2());
        }
        let e = env.at(t, held);
        top.lp(lid.run(y * 0.25, 600.0 + f * 1.2 + bright * 2200.0 * e, 0.7).lp, 4600.0) * e
    });
    Take::mono(body(x, &[(310.0, 3.0, 0.3), (640.0, 4.0, 0.25), (1500.0, 3.0, 0.2)]))
}

// ---------------------------------------------------------------------------------------------
// Things you blow into
// ---------------------------------------------------------------------------------------------

/// A man walking away, whistling. Nearly a sine; all the character is in the slides between
/// notes, the wobble that comes late, and the breath that never quite stops.
pub fn whistle(line: &Line, seed: u32) -> Take {
    let how = Breath { slide: 0.026, swell: 0.030, fade: 0.045, shake: (0.30, 5.9, 0.24), scoop: 0.8 };
    if let Some(t) = bank::sung("i_whistle", line, how, seed) {
        return t;
    }
    let end = line.iter().map(|n| n.0 + n.2).fold(0.0, f32::max) + 0.35;
    let mut r = Rand::new(seed);
    let (mut a, mut b, mut air, mut wander) = (Osc::default(), Osc::default(), Svf::default(), Pole::default());
    let (mut i, mut pitch, mut level, mut settled) = (0usize, line[0].1 - 1.0, 0.0f32, 0.0f32);
    let dt = 1.0 / SR;
    let slide = 1.0 - (-dt / 0.026).exp();
    let x = sound(end, |t| {
        while i + 1 < line.len() && t >= line[i + 1].0 {
            i += 1;
            settled = 0.0;
        }
        let (at, note, long) = line[i];
        let on = t >= at && t < at + long;
        if level < 0.02 {
            pitch = note - 0.8; // every breath scoops
        }
        pitch += (note - pitch) * slide;
        let k = if on { 1.0 - (-dt / 0.030).exp() } else { 1.0 - (-dt / 0.045).exp() };
        level += (f32::from(u8::from(on)) - level) * k;
        settled += dt;
        // lips dip a little at each new note instead of stopping
        let dip = 1.0 - 0.35 * fall(settled, 0.10);
        let shake = 0.34 * ramp(settled - 0.22, 0.45) * (t * 5.9 * TAU).sin() + 0.5 * wander.lp(r.noise(), 4.0);
        let f = hz(pitch + shake);
        let tone = a.sine(f) + 0.05 * b.sine(f * 2.0);
        let hiss = air.run(r.noise(), f * 1.02, 9.0).bp * 0.55 + r.noise() * 0.006;
        (tone * dip * (1.0 + 0.10 * (t * 5.9 * TAU).sin()) + hiss) * level
    });
    Take::mono(x).fade(0.004, 0.05)
}

/// The village organ, if the village were at the bottom of a well: five ranks of pipes, none
/// of them tuned by the same person, and the chiff of the air arriving.
pub fn organ(note: f32, held: f32, full: f32, seed: u32) -> Take {
    let f = hz(note);
    let mut t = Take::new(held + 0.28);
    let ranks = [(0.5f32, 0.55f32), (1.0, 1.0), (2.0, 0.75), (2.9966, 0.30), (4.0, 0.42), (5.993, 0.20), (8.0, 0.18)];
    let mut r = Rand::new(seed + note as u32);
    let env = Adsr::new(0.045, 0.3, 0.92, 0.22);
    for (i, &(m, g)) in ranks.iter().enumerate() {
        if f * m > 4300.0 {
            continue; // where a real rank of pipes doubles back too
        }
        let g = if i > 2 { g * full } else { g };
        let (mut a, mut b, mut chiff) = (Osc::at(r.unit()), Osc::at(r.unit()), Svf::default());
        let d = 1.0 + 0.0016 * r.noise();
        let (rate, ph) = (r.range(0.4, 0.9), r.unit());
        let mut n = Rand::new(r.bits());
        let edge = cutoff(f * m * 2.0);
        let mut wind = 1.0;
        let mut i = 0u32;
        let x = sound(held + 0.26, |t| {
            if i % 32 == 0 {
                wind = 1.0 + 0.0011 * ((t * rate + ph) * TAU).sin();
            }
            i += 1;
            let pipe = a.sine(f * m * d * wind) + 0.18 * b.sine(f * m * d * 2.0 * wind);
            let puff = if t < 0.2 { chiff.run_g(n.noise(), edge, 0.167).bp * 1.4 * fall(t, 0.09) } else { 0.0 };
            (pipe + puff) * env.at(t, held)
        });
        t.add(&x, 0.0, 0.32 * g, if i % 2 == 0 { -0.45 } else { 0.45 });
    }
    t
}

/// A jaw harp. One note, one spring, one very mobile mouth.
pub fn jaw_harp(note: f32, held: f32, v: u32) -> Take {
    let f = hz(note);
    let (mut o, mut throat, mut up) = (Osc::default(), Throat::default(), Svf::default());
    let x = sound(held + 0.25, |t| {
        let y = o.pulse(f * (1.0 + 0.01 * fall(t, 0.05)), 0.09);
        let mouth = 0.5 + 0.5 * ((t / held * (1.0 + 0.5 * (v % 3) as f32)) * TAU * 0.5).sin();
        (throat.say(y, &OO, &EE, mouth) + 0.5 * up.run(y, 900.0 + 1500.0 * mouth, 7.0).bp) * ramp(t, 0.002) * fall(t, held * 1.8)
    });
    Take::mono(x).fade(0.0, 0.05)
}

/// A dozen men who were told to shout one word, and meant it.
pub fn shout(note: f32, v: u32) -> Take {
    let f0 = hz(note);
    let mut t = Take::new(0.42);
    let mut r = Rand::new(600 + v);
    for _ in 0..7 {
        let (mut o, mut throat) = (Osc::at(r.unit()), Throat::default());
        let d = (r.noise() * 45.0 / 1200.0).exp2();
        let late = r.range(0.0, 0.022);
        let size = r.range(0.92, 1.12);
        let (from, to) = (EE.map(|(f, q, g)| (f * 1.7 * size, q, g)), AH.map(|(f, q, g)| (f * size, q, g)));
        let mut n = Rand::new(r.bits());
        let x = sound(0.36, |t| {
            let f = f0 * d * (1.0 + 0.16 * ramp(t, 0.05) - 0.34 * ramp(t - 0.09, 0.22));
            let y = o.saw(f) + n.noise() * (0.25 + 1.3 * fall(t, 0.05));
            warm(throat.say(y, &from, &to, 0.45 + 0.55 * ramp(t, 0.07)) * 1.7) * ramp(t, 0.010) * fall((t - 0.05).max(0.0), 0.30)
        });
        t.add(&x, late, 0.4, r.range(-0.8, 0.8));
    }
    t
}

/// A clock somebody is keeping in a drawer.
pub fn clock(v: u32) -> Take {
    if let Some(t) = bank::struck("i_wood", [88.0, 83.0][v as usize % 2] - capo(), 0.1, 0) {
        return t;
    }
    let f = [2050.0, 1560.0][v as usize % 2];
    let modes = [Mode(1.0, 1.0, 0.030), Mode(2.31, 0.5, 0.020), Mode(4.9, 0.25, 0.010)];
    Take::mono(Strike { f, modes: &modes, mallet: 0.15, drop: 0.05, drop_ms: 3.0 }.ring(0.05))
}

/// Water, one drop of it, a long way down.
pub fn drip(v: u32) -> Take {
    let f = [1180.0, 930.0, 1420.0][v as usize % 3];
    let (mut a, mut b) = (Osc::default(), Osc::default());
    let x = sound(0.14, |t| {
        a.sine(f * (1.0 + 0.55 * ramp(t, 0.05))) * ramp(t, 0.002) * fall(t, 0.075) + 0.6 * b.sine(f * 0.62 * (1.0 + 1.1 * ramp(t - 0.03, 0.05))) * ramp(t - 0.03, 0.003) * fall((t - 0.03).max(0.0), 0.05)
    });
    Take::mono(x).fade(0.0, 0.01)
}

// ---------------------------------------------------------------------------------------------
// Weather
// ---------------------------------------------------------------------------------------------

/// Wind over a plain: two bands of it, never at the same strength in both ears. Loops.
pub fn wind(secs: f32, low: f32, high: f32, seed: u32) -> Take {
    let tail = 2.0;
    let mut t = Take::new(secs + tail);
    for (i, pan) in [(0u32, -0.7), (1, 0.7)] {
        let (mut n, mut a, mut b) = (Pink::new(seed + i), Svf::default(), Svf::default());
        let p = i as f32 * 2.1;
        let x = sound(secs + tail, |t| {
            let gust = 0.5 + 0.5 * (t * 0.61 + p).sin() * (t * 0.27 + p * 1.7).cos();
            let y = n.next();
            a.run(y, low * (0.8 + 0.7 * gust), 2.2).bp * (0.35 + 0.65 * gust) + 0.30 * b.run(y, high * (0.75 + 0.6 * gust), 7.0).bp * gust * gust
        });
        t.add(&x, 0.0, 1.0, pan);
    }
    crate::sfx::seamless(t, tail)
}

/// A needle on an empty groove in a room where a radio has been left on: hiss, pops, and far
/// away, now and then, a station. Loops.
pub fn crackle(secs: f32, seed: u32) -> Take {
    let tail = 1.0;
    let mut t = Take::new(secs + tail);
    for (i, pan) in [(0u32, -0.6), (1, 0.6)] {
        let mut r = Rand::new(seed + i);
        let (mut lo, mut hi, mut o, mut fade, mut hum) = (Svf::default(), Svf::default(), Osc::default(), Pole::default(), Osc::default());
        let mut pop = 0.0f32;
        let x = sound(secs + tail, |t| {
            let near = fade.lp(r.noise(), 0.35) * 14.0;
            if r.unit() < 0.00011 {
                pop = r.range(0.25, 1.0).powi(2) * if r.unit() < 0.5 { -1.0 } else { 1.0 };
            }
            pop *= 0.72;
            let hiss = lo.run(r.noise(), 2600.0, 0.7).bp * (0.10 + 0.07 * near.clamp(-1.0, 1.0));
            let far = o.sine(880.0 + 340.0 * (t * 0.41 + i as f32).sin() + 90.0 * (t * 1.7).sin()) * 0.016 * (near - 0.4).clamp(0.0, 1.0);
            hi.run(hiss + pop + far, 240.0, 0.7).hp + 0.0035 * hum.sine(50.0)
        });
        t.add(&x, 0.0, 1.0, pan);
    }
    crate::sfx::seamless(t, tail)
}

/// Morning, somewhere with trees. Three birds who each know one sentence. Loops.
pub fn birds(secs: f32, seed: u32) -> Take {
    let mut t = Take::new(secs);
    let mut r = Rand::new(seed);
    // the blackbird, slow and sure of itself; the tit, two notes; the wren, far too much to say
    let mut at = 0.6;
    while at < secs - 3.0 {
        let who = (r.unit() * 3.0) as u32;
        let (pan, far) = (r.range(-0.9, 0.9), r.range(0.35, 1.0));
        let mut o = Osc::default();
        match who {
            0 => {
                let mut k = at;
                for _ in 0..(3 + (r.unit() * 4.0) as u32) {
                    let (a, b, d) = (r.range(1700.0, 2700.0), r.range(1700.0, 2900.0), r.range(0.09, 0.22));
                    let w = r.range(0.0, 0.03);
                    let x = sound(d, |t| o.sine(lerp(a, b, ramp(t, d)) * (1.0 + w * (t * 190.0).sin())) * ramp(t, 0.02) * (1.0 - ramp(t - d + 0.03, 0.03)));
                    t.add(&x, k, 0.55 * far, pan);
                    k += d + r.range(0.02, 0.09);
                }
            }
            1 => {
                let hi = r.range(4100.0, 4700.0);
                for i in 0..(4 + (r.unit() * 3.0) as u32) {
                    for (j, f) in [hi, hi * 0.79].iter().enumerate() {
                        let d = 0.12;
                        let x = sound(d, |t| o.sine(*f * (1.0 + 0.02 * ramp(t, d))) * ramp(t, 0.012) * (1.0 - ramp(t - 0.08, 0.035)));
                        t.add(&x, at + i as f32 * 0.33 + j as f32 * 0.155, 0.32 * far, pan);
                    }
                }
            }
            _ => {
                let (f, d) = (r.range(3600.0, 5200.0), r.range(0.5, 1.0));
                let (rate, dir) = (r.range(17.0, 25.0), r.range(-0.22, 0.22));
                let x = sound(d, |t| {
                    let tr = (t * rate).fract();
                    o.sine(f * (1.0 + dir * t / d) * (1.16 - 0.32 * tr)) * (tr * std::f32::consts::PI).sin().powi(2) * ramp(t, 0.08) * (1.0 - ramp(t - d + 0.12, 0.12))
                });
                t.add(&x, at, 0.30 * far, pan);
            }
        }
        at += r.range(0.7, 2.4);
    }
    t
}
