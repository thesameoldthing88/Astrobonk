//! PEBBLE: a toy piano, a ukulele and a kazoo who have found a jug and a cardboard box, and are having
//! a very good time. It is the same old tune; it has never been in better hands, or smaller ones.
//!
//! When there is something as big as a shed looking in at them they go on playing, because nobody has
//! told them, and it joins in. It knows the tune as well. It has it four times as slow, and it is
//! looking for the end of it.
//!
//! Everything swings: the off-beats are late by the same hair everywhere, because the sheet's own clock
//! is (`LATE`), and so nobody has to write it down.

use super::*;
use crate::bank::Breath;

/// Where the second half of a beat falls: 0.5 is a machine, 0.67 is a shuffle.
const LATE: f32 = 0.61;
const BPM: f32 = 138.0;

// ---------------------------------------------------------------------------------------------
// The toys
// ---------------------------------------------------------------------------------------------

/// One key of a piano for a three year old: a steel rod in a box, and the knock of the key. Nobody has
/// ever tuned it, so every key is out by its own few cents and always by the same.
fn toy(note: f32) -> Take {
    const ROD: [Mode; 4] = [Mode(1.0, 1.0, 1.0), Mode(2.0, 0.20, 0.5), Mode(2.92, 0.45, 0.32), Mode(5.9, 0.22, 0.11)];
    const KEY: [Mode; 2] = [Mode(1.0, 1.0, 0.03), Mode(2.3, 0.6, 0.02)];
    let out = ((note * 7.0) as i32 * 31 % 17 - 8) as f32 * 0.011;
    let mut t = Take::new(1.1);
    t.add(&Strike { f: hz(note + out), modes: &ROD, mallet: 0.22, drop: 0.0, drop_ms: 1.0 }.ring(1.1), 0.0, 0.8, 0.0);
    t.add(&Strike { f: 760.0, modes: &KEY, mallet: 0.3, drop: 0.2, drop_ms: 4.0 }.ring(0.05), 0.0, 0.22, 0.0);
    t.fade(0.0, 0.05)
}

/// The four strings of a ukulele as a hand meets them: the high one is on top, which is why it smiles.
type Chord = (f32, [f32; 4]);
const C: Chord = (36.0, [67.0, 60.0, 64.0, 72.0]);
const F: Chord = (41.0, [69.0, 60.0, 65.0, 69.0]);
const G: Chord = (43.0, [67.0, 62.0, 67.0, 71.0]);
const G7: Chord = (43.0, [67.0, 62.0, 65.0, 71.0]);
const AM: Chord = (45.0, [69.0, 60.0, 64.0, 69.0]);
const A7: Chord = (45.0, [67.0, 61.0, 64.0, 69.0]);
const D7: Chord = (38.0, [69.0, 62.0, 66.0, 72.0]);
const DM: Chord = (38.0, [69.0, 62.0, 65.0, 69.0]);
const E7: Chord = (40.0, [68.0, 62.0, 64.0, 71.0]);
const EM: Chord = (40.0, [67.0, 64.0, 67.0, 71.0]);
const BB: Chord = (46.0, [70.0, 62.0, 65.0, 70.0]);

#[derive(Clone, Copy, PartialEq)]
enum Hand {
    Down,
    Up,
    /// Struck, and the same hand lies down on it at once.
    Chuck,
}

fn strummed(c: [f32; 4], hand: Hand) -> Take {
    let (secs, apart) = match hand {
        Hand::Down => (1.15, 0.0125),
        Hand::Up => (0.75, 0.0085),
        Hand::Chuck => (0.16, 0.0045),
    };
    let mut t = Take::new(secs + 0.05);
    for k in 0..4 {
        let i = if hand == Hand::Up { 3 - k } else { k };
        let f = hz(c[i]);
        let t60 = if hand == Hand::Chuck { 0.055 } else { 1.25 * (330.0 / f).powf(0.5) };
        let string = Pluck { f, t60, bright: 0.46, pick: 0.24, hard: 3300.0, twang: 0.03, seed: 61 + i as u32 }.play(secs);
        // a box about as big as a sandwich
        let mut wood = [Svf::default(); 3];
        let string: Vec<f32> = string
            .into_iter()
            .map(|s| s + wood.iter_mut().zip([(342.0, 5.0, 0.45), (585.0, 6.0, 0.35), (1010.0, 5.0, 0.22)]).map(|(w, (f, q, g))| w.run(s, f, q).bp * g).sum::<f32>())
            .collect();
        t.add(&string, apart * k as f32, if hand == Hand::Up && k > 2 { 0.22 } else { 0.42 }, -0.2 + 0.13 * i as f32);
    }
    let (mut r, mut nail) = (Rand::new(67 + hand as u32), Svf::default());
    let scrape = sound(0.05, |t| nail.run(r.noise(), if hand == Hand::Chuck { 2100.0 } else { 3400.0 }, 1.2).bp * fall(t, 0.03) * ramp(t, 0.0008));
    t.add(&scrape, 0.0, if hand == Hand::Chuck { 0.30 } else { 0.07 }, 0.0);
    let mut lid = [Pole::default(); 2];
    t.each(|_, l, r| (lid[0].lp(l, 6400.0), lid[1].lp(r, 6400.0))).cut_lows(120.0).fade(0.0006, 0.07)
}

/// One man in one place: both ears hear the same of him, and he takes half the room.
fn alone(t: Take) -> Take {
    Take::mono(t.l.iter().zip(&t.r).map(|(a, b)| (a + b) * 0.5).collect())
}

/// What is left of it a long way off, or under a floor. (And it takes a quarter of the room: a clip keeps
/// no more of itself than it has to say, and this has nothing to say up there.)
fn far_off(t: Take, fc: f32) -> Take {
    let mut ears = [[Svf::default(); 2]; 2];
    t.each(|_, l, r| {
        let [a, b] = &mut ears;
        (a.iter_mut().fold(l, |x, f| f.run(x, fc, 0.72).lp), b.iter_mut().fold(r, |x, f| f.run(x, fc, 0.72).lp))
    })
}

/// A voice, a bit of paper, and complete confidence: he slides into everything from below, and leaves
/// late.
fn kazoo(line: &Line, seed: u32) -> Take {
    let how = Breath { slide: 0.030, swell: 0.014, fade: 0.030, shake: (0.34, 6.1, 0.26), scoop: 1.6 };
    if let Some(t) = bank::sung("i_kazoo", line, how, seed) {
        return alone(t);
    }
    let end = line.iter().map(|n| n.0 + n.2).fold(0.0, f32::max) + 0.2;
    let (mut i, mut pitch, mut level, mut settled) = (0usize, line[0].1 - 1.6, 0.0f32, 0.0f32);
    let (mut o, mut paper, mut nose, mut top) = (Osc::default(), Svf::default(), Svf::default(), Pole::default());
    let dt = 1.0 / SR;
    let toward = |secs: f32| 1.0 - (-dt / secs).exp();
    let (slide, swell, fade) = (toward(how.slide), toward(how.swell), toward(how.fade));
    let x = sound(end, |t| {
        while i + 1 < line.len() && t >= line[i + 1].0 {
            i += 1;
            settled = 0.0;
        }
        let (at, note, long) = line[i];
        let on = t >= at && t < at + long;
        if level < 0.02 {
            pitch = note - how.scoop;
        }
        pitch += (note - pitch) * slide;
        level += (f32::from(u8::from(on)) - level) * if on { swell } else { fade };
        settled += dt;
        let shake = how.shake.0 * ramp(settled - how.shake.2, 0.4) * (t * how.shake.1 * std::f32::consts::TAU).sin();
        let buzz = warm(o.saw(hz(pitch + shake)) * 4.0 + 0.6) - 0.5;
        let y = paper.run(buzz, 1050.0, 1.6).bp + 0.8 * nose.run(buzz, 2700.0, 2.6).bp;
        top.lp(y, 5600.0) * level
    });
    Take::mono(x).fade(0.002, 0.03)
}

/// Blown across, not into: a cider jug, and a man with a great deal of breath.
fn jug(note: f32, held: f32) -> Take {
    let f = hz(note);
    let (mut a, mut b, mut c, mut air, mut r) = (Osc::default(), Osc::at(0.2), Osc::at(0.4), Svf::default(), Rand::new(71));
    let secs = held + 0.12;
    let x = sound(secs, |t| {
        // it goes "voomp": up into the note, and out from under it
        let bend = 1.0 - 0.13 * fall(t, 0.075) - 0.07 * ramp(t - held, 0.10);
        let on = ramp(t, 0.010) * (1.0 - ramp(t - held, 0.09));
        let puffed = 0.35 + 0.9 * fall(t, 0.07);
        let tone = a.sine(f * bend) + 0.42 * b.sine(2.0 * f * bend) + 0.20 * c.sine(3.0 * f * bend);
        warm((tone + air.run(r.noise(), f * 5.0, 1.4).bp * 0.5 * puffed) * 1.5) * on
    });
    Take::mono(x).fade(0.001, 0.02)
}

/// The cardboard box: with the heel of the hand, and with the fingers.
fn crate_(hard: bool, v: u32) -> Take {
    let mut r = Rand::new(74 + v);
    let (mut o, mut f, mut g) = (Osc::default(), Svf::default(), Svf::default());
    let wide = r.range(0.97, 1.03);
    let x = sound(if hard { 0.26 } else { 0.15 }, |t| {
        let n = r.noise();
        if hard {
            warm((o.sine(58.0 + 96.0 * (-t / 0.022).exp()) * fall(t, 0.21) + 0.34 * f.run(n, 420.0 * wide, 2.2).bp * fall(t, 0.06)) * 1.8)
        } else {
            0.55 * o.sine(196.0 * wide + 60.0 * (-t / 0.008).exp()) * fall(t, 0.06)
                + (f.run(n, 1250.0 * wide, 1.5).bp + 0.5 * g.run(n, 3900.0, 0.9).bp) * fall(t, 0.075) * ramp(t, 0.0006)
        }
    });
    Take::mono(x).fade(0.0004, 0.02)
}

/// Two spoons on a knee. The second one is always a little behind.
fn spoons(v: u32) -> Take {
    const BOWL: [Mode; 4] = [Mode(1.0, 1.0, 0.040), Mode(1.62, 0.8, 0.030), Mode(2.31, 0.6, 0.022), Mode(3.9, 0.3, 0.012)];
    let mut r = Rand::new(77 + v);
    let mut t = Take::new(0.10);
    for (at, g) in [(0.0, 0.8), (0.017, 0.5)] {
        let f = r.range(2350.0, 2750.0);
        t.add(&Strike { f, modes: &BOWL, mallet: 0.06, drop: 0.0, drop_ms: 1.0 }.ring(0.08), at, g, if at > 0.0 { 0.2 } else { -0.1 });
    }
    t.fade(0.0, 0.02)
}

/// Five people who are not musicians, and are delighted to have been asked.
fn claps(v: u32) -> Take {
    let mut r = Rand::new(81 + v);
    let mut t = Take::new(0.22);
    for i in 0..5 {
        let (at, f, pan) = (r.range(0.0, 0.021), r.range(1050.0, 1900.0), -0.7 + 0.35 * i as f32);
        let mut hand = Svf::default();
        let one = sound(0.12, |t| hand.run(r.noise(), f, 1.7).bp * (fall(t, 0.035) + 0.12 * fall(t, 0.11)) * ramp(t, 0.0005));
        t.add(&one, at, 0.8, pan);
    }
    t.fade(0.0, 0.03)
}

/// A tin of rice.
fn rice(v: u32) -> Take {
    let mut r = Rand::new(87 + v);
    let mut f = Svf::default();
    let x = sound(0.07, |t| f.run(r.noise(), 7400.0, 0.9).bp * ramp(t, 0.012) * fall(t - 0.012, 0.05));
    Take::mono(x).fade(0.0, 0.01)
}

/// A whistle with a stick in it, up or down.
fn slide(from: f32, to: f32, secs: f32) -> Take {
    let (mut o, mut two, mut air, mut r) = (Osc::default(), Osc::default(), Svf::default(), Rand::new(91));
    let x = sound(secs + 0.06, |t| {
        let way = ramp(t, secs);
        let f = hz(lerp(from, to, way * way * (3.0 - 2.0 * way)) + 0.3 * (t * 7.0 * std::f32::consts::TAU).sin() * ramp(t - 0.7 * secs, 0.1));
        let on = ramp(t, 0.02) * (1.0 - ramp(t - secs + 0.02, 0.06));
        (o.sine(f) + 0.10 * two.sine(2.0 * f) + air.run(r.noise(), f, 7.0).bp * 0.45) * on
    });
    Take::mono(x).fade(0.0, 0.02)
}

/// Somebody forty metres long, who only wants to hold it: low brass, a long way off and all round.
const GIANT: Player = Player { who: "giant", make: |n, secs| giant(n, secs), from: 0.8, end: 2.6, join: 0.5, release: 0.7 };

fn giant(note: f32, held: f32) -> Take {
    let mut t = brass(note, held, 0.34, 95);
    t.lay(&brass(note - 12.0, held, 0.50, 96), 0.02, 0.9);
    t.lay(&choir(note, held, &OO, &OH, 97), 0.0, 0.55);
    far_off(t, 2600.0)
}

/// What is under the toy box.
const UNDER: Player = Player { who: "under", make: |n, secs| far_off(pad(n, secs + 0.6, 820.0, 3), 1700.0), from: 1.5, end: 4.0, join: 0.6, release: 0.9 };

/// A foot, if a finger is a foot.
fn step(note: f32) -> Take {
    let mut t = timpani(note);
    let mut o = Osc::default();
    let under = sound(0.7, |t| warm(o.sine(34.0 + 52.0 * (-t / 0.05).exp()) * 1.7) * fall(t, 0.6) * ramp(t, 0.001));
    t.add(&under, 0.0, 0.8, 0.0);
    t
}

// ---------------------------------------------------------------------------------------------
// The sheet
// ---------------------------------------------------------------------------------------------

/// The verse as it is, and as somebody plays it who has just learnt that he can.
const PLAIN: &str = "E5:2 D5 C5 | D5:2 C5 A4 | G4:2 E4:2 | -:3 G4 | E5:2 D5 C5 | C5:2 B4 C5 | D5:4 | -:3 G4";
const RAGGED: &str = "E5:1.5 D#5:.5 D5 C5 | D5:1.5 E5:.5 C5 A4 | G4 G4:.5 F#4:.5 E4:2 | -:3 G4 | A4:1.5 G#4:.5 D5 C5 | B4:1.5 B4:.5 A4 B4";
/// Bring back, bring back, and round once more; and what everybody does instead of the last note.
const BACK: &str = "G4 C5:3 | A4 D5:3 | B4 B4 B4:2 | B4 A4 B4:2 | C5:3 D5 | E5:4 | -:4 | -:4 | G4 C5:3 | A4 D5:3 | B4 B4 B4:2 | B4 A4 B4:2";
const HAIRCUT: &str = "C5 G4:.5 G4:.5 A4 G4 | - B4";

const VERSE_A: [Chord; 8] = [C, F, C, C, C, D7, G, G7];
const VERSE_B: [Chord; 8] = [C, F, C, A7, D7, G7, C, G7];
const CHORUS_A: [Chord; 8] = [C, DM, G, G7, C, E7, F, G7];
const CHORUS_B: [Chord; 8] = [C, DM, G, G7, C, F, D7, G7];

struct Band {
    toy: u8,
    uke: u8,
    kazoo: u8,
    jug: u8,
    crate_: u8,
    spoons: u8,
    whistle: u8,
    glock: u8,
    giant: u8,
    steps: u8,
    dread: u8,
    scrap: u8,
    limp: u8,
}

impl Band {
    /// One bar of the ukulele: down, chuck and up, up and chuck and up.
    fn strum(&self, s: &mut Sheet, bar: f32, c: Chord, loud: f32) {
        for (at, hand, push) in [(0.0, Hand::Down, 1.5), (1.0, Hand::Chuck, -1.0), (1.5, Hand::Up, -2.5), (2.5, Hand::Up, -1.0), (3.0, Hand::Chuck, 0.0), (3.5, Hand::Up, -3.0)] {
            let late = human(bar * 4.0 + at * 1.7, 7.0);
            s.play_late(self.uke, bar * 4.0 + at, late, loud + push, 0.32, format!("uke {:?} {}", c.1, hand as u8), || strummed(c.1, hand));
        }
    }

    /// And one of the jug: where it stands, and where it stands on the other foot; on its way to
    /// somewhere else it runs.
    fn blow(&self, s: &mut Sheet, bar: f32, c: Chord, next: Chord, loud: f32, run: bool) {
        let b = bar * 4.0;
        let fifth = if c.0 >= 43.0 { c.0 - 5.0 } else { c.0 + 7.0 };
        const LONG: f32 = 0.40;
        const SHORT: f32 = 0.17;
        let mut line = vec![(0.0, c.0, LONG), (2.0, fifth, LONG)];
        if run {
            // a step below where he is going, and the step he forgot
            line.push((3.0, next.0 - 2.0, SHORT));
            line.push((3.5, next.0 - 1.0, SHORT));
        } else if (bar as i32) % 2 == 1 {
            line.push((3.5, fifth, SHORT));
        }
        for (at, n, held) in line {
            s.play_late(self.jug, b + at, human(b + at + n, 5.0), loud + if at == 0.0 { 1.0 } else { -0.5 }, -0.08, format!("jug {n} {held}"), || jug(n, held));
        }
    }

    fn kick(&self, s: &mut Sheet, bar: f32, row: &str, loud: f32) {
        s.drum(self.crate_, bar * 4.0, 0.5, row, loud, 0.0, "crate low", 2, &|v| crate_(true, v));
    }

    fn slap(&self, s: &mut Sheet, bar: f32, row: &str, loud: f32) {
        s.drum(self.crate_, bar * 4.0, 0.5, row, loud, 0.06, "crate high", 3, &|v| crate_(false, v));
    }

    fn rattle(&self, s: &mut Sheet, bar: f32, spoon: &str, clap: &str, loud: f32) {
        s.drum(self.spoons, bar * 4.0, 0.5, spoon, loud - 6.0, -0.45, "spoons", 4, &spoons);
        s.drum(self.spoons, bar * 4.0, 0.5, "oxoxoxox", loud - 11.0, 0.5, "rice", 3, &rice);
        s.drum(self.spoons, bar * 4.0, 0.5, clap, loud, 0.0, "claps", 4, &claps);
    }

    /// The piano, an octave up, where it lives: a tune, and a finger of the other hand under it.
    fn tinkle(&self, s: &mut Sheet, from: f32, sheet: &str, up: f32, loud: f32) {
        for e in read(sheet) {
            let n = e.notes[0] + up;
            s.play_late(self.toy, from + e.at, human(from + e.at + n, 9.0), loud, -0.22, format!("toy {n}"), || toy(n));
        }
    }

    fn hum(&self, s: &mut Sheet, from: f32, sheet: &str, loud: f32, pan: f32) {
        if !s.sits_out(self.kazoo) {
            s.phrase(self.kazoo, from, sheet, loud, pan, &|l| kazoo(l, 7));
        }
    }
}

/// A band of toys on a marble, far too cheerful for how small it is.
pub(super) fn pebble() -> Song {
    const STEMS: [Stem; 13] = [
        //    name      calm  horde boss  sour  comes in      hall  frail
        stem("toy", 1.00, 0.85, 0.75, 0.90, (0.20, 0.70), 0.28, true),
        stem("uke", 0.85, 1.00, 0.80, 0.00, (0.00, 0.40), 0.16, true),
        stem("kazoo", 0.00, 1.00, 0.90, 0.00, (0.16, 0.46), 0.18, true),
        stem("jug", 0.00, 1.00, 1.00, 0.00, (0.08, 0.34), 0.05, true),
        stem("crate", 0.00, 1.00, 1.00, 0.00, (0.24, 0.52), 0.06, false),
        stem("spoons", 0.00, 1.00, 0.85, 0.00, (0.44, 0.74), 0.12, true),
        stem("whistle", 0.00, 1.00, 0.00, 0.00, (0.66, 1.00), 0.40, true),
        stem("glock", 0.00, 1.00, 0.80, 0.00, (0.74, 1.00), 0.35, true),
        stem("giant", 0.00, 0.00, 1.00, 0.00, (0.00, 1.00), 0.60, false),
        stem("steps", 0.00, 0.00, 1.00, 0.00, (0.00, 1.00), 0.30, false),
        stem("dread", 0.00, 0.00, 0.00, 1.00, (0.00, 1.00), 0.50, false),
        // (these two only ever play when both of them are here)
        stem("scrap", 0.00, 0.00, 0.00, 1.00, (0.00, 1.00), 0.90, true),
        stem("limp", 0.00, 0.00, 0.00, 0.84, (0.00, 1.00), 0.10, false),
    ];
    let mut s = Sheet::world(Tune::Pebble, "Pebble", BPM, 4.0, &STEMS);
    s.clock = Box::new(|b| {
        let x = b - b.floor();
        let x = if x < 0.5 { x * 2.0 * LATE } else { LATE + (x - 0.5) * 2.0 * (1.0 - LATE) };
        (b.floor() + x) * 60.0 / BPM
    });
    s.song.hall = (1.3, 5400.0);
    (s.song.ladder, s.song.rungs) = ladder(capo(), false);
    let [t, uke, k, j, c, sp, whistle, glock, giant, steps, dread, scrap, limp] = std::array::from_fn(|i| i as u8);
    let band = Band { toy: t, uke, kazoo: k, jug: j, crate_: c, spoons: sp, whistle, glock, giant, steps, dread, scrap, limp };
    s.song.kick = c as usize;

    out_to_play(&mut s, &band);
    if !s.recorded {
        big_friend(&mut s, &band);
        rained_off(&mut s, &band);
    }
    s.lift(0.0, false);
    s.done()
}

/// Thirty-two bars: the verse as it is, the verse as it might be, the chorus, and the chorus with
/// everybody in it.
fn out_to_play(s: &mut Sheet, w: &Band) {
    let bars: Vec<Chord> = [VERSE_A, VERSE_B, CHORUS_A, CHORUS_B].concat();
    // (the two bars where the last note would have been are for whoever dares)
    let hole = |bar: usize| matches!(bar, 14 | 15 | 28 | 29);
    for (bar, c) in bars.iter().enumerate() {
        let b = bar as f32;
        let next = bars[(bar + 1) % 32];
        if hole(bar) {
            continue;
        }
        w.strum(s, b, *c, -32.0);
        w.blow(s, b, *c, next, -27.0, bar % 4 == 3);
        w.kick(s, b, if bar % 8 == 7 { "X...X.x." } else { "X..xX..." }, -25.5);
        w.slap(s, b, if bar % 8 == 7 { "..X..xXx" } else { "..X.o.Xo" }, -28.0);
        w.rattle(s, b, if bar % 2 == 0 { "x.xxx.xx" } else { "x.xxxxx." }, if bar < 16 { "........" } else { "..X...X." }, -30.5);
        // under the tune, where a left hand would be if it could reach
        for (at, i) in [(0.0, 1), (2.0, 2)] {
            let n = c.1[i] + 12.0;
            s.play_late(w.toy, b * 4.0 + at, human(b + at, 8.0), -36.0, -0.35, format!("toy {n}"), || toy(n));
        }
        // and all the way up, when it is really going: the chord, tipped out
        for i in 0..8 {
            let n = c.1[[1, 2, 3, 2, 0, 2, 3, 0][i]] + 24.0;
            let push = if i % 4 == 0 { 1.5 } else { 0.0 };
            s.play(w.glock, b * 4.0 + 0.5 * i as f32, -38.0 + push, if i % 2 == 0 { 0.55 } else { 0.25 }, format!("glass {n}"), || synth_pluck(n, 0.30, 5200.0));
        }
    }

    // ---- the tune ----
    w.tinkle(s, 0.0, PLAIN, 12.0, -27.0);
    w.tinkle(s, 32.0, RAGGED, 12.0, -27.0);
    w.tinkle(s, 64.0, BACK, 12.0, -27.0);
    // what he has to say about it while the piano is getting its breath back
    w.hum(s, 12.0, "G4:.5 A4:.5 C5 A4:.7", -28.0, 0.18);
    w.hum(s, 28.0, "D5:.5 E5:.5 D5:.5 B4:.5 G4:.8", -28.0, 0.18);
    // ... and then he has it, and he is not giving it back
    w.hum(s, 31.0, "G3 | E4:1.5 D#4:.5 D4 C4 | D4:1.5 E4:.5 C4 A3 | G3 G3:.5 F#3:.5 E3:1.8", -26.0, 0.10);
    w.hum(s, 47.0, "G3 | A3:1.5 G#3:.5 D4 C4 | B3:1.5 B3:.5 A3 B3:.9", -26.0, 0.10);
    w.hum(s, 64.0, "G4 C5:2.8 | A4 D5:2.8", -27.0, 0.10);
    w.hum(s, 72.0, "B4 B4 B4:1.8 | B4 A4 B4:1.8", -27.0, 0.10);
    // (he holds that one until somebody looks at him)
    w.hum(s, 80.0, "C5:3 D5 | E5:6 F5:.5 E5:.5 D5:.7", -27.0, 0.10);
    w.hum(s, 96.0, "G4 C5:2.8 | A4 D5:2.8", -26.0, 0.10);
    w.hum(s, 104.0, "B4 B4 B4:1.8 | B4 A4 B4:1.8", -26.0, 0.10);

    // ---- instead of the last note ----
    // everybody stops, and does the thing with the knock. It is the ukulele's, the piano's and the
    // jug's, and there are two notes at the end of it. There is one
    w.tinkle(s, 56.0, HAIRCUT, 12.0, -27.0);
    w.tinkle(s, 56.0, HAIRCUT, 0.0, -30.0);
    for e in read(HAIRCUT) {
        let c = match e.at {
            0.0 => C,
            2.0 => F,
            5.0 => G7,
            _ => C,
        };
        s.play_late(w.uke, 56.0 + e.at, 0.004, -30.5, 0.32, format!("uke {:?} 0", c.1), || strummed(c.1, Hand::Down));
        s.play(w.jug, 56.0 + e.at, -27.0, -0.08, format!("jug {} 0.17", e.notes[0] - 24.0), || jug(e.notes[0] - 24.0, 0.17));
        s.play(w.crate_, 56.0 + e.at, -27.0, 0.0, "crate low 0".into(), || crate_(true, 0));
    }
    // (and off we go again)
    s.play(w.whistle, 62.0, -31.0, -0.3, "slide up".into(), || slide(67.0, 91.0, 0.72));
    w.kick(s, 15.0, "......x.", -26.0);
    w.slap(s, 15.0, "....xxXX", -28.5);
    // the second time it is only hands
    w.rattle(s, 28.0, "........", "X.xxX.X.", -28.0);
    w.rattle(s, 29.0, "........", "..X.....", -28.0);
    s.drum(w.spoons, 116.0, 0.5, "....x.xx", -35.0, -0.45, "spoons", 4, &spoons);
    w.strum(s, 28.0, C, -36.0);
    s.play(w.whistle, 118.5, -31.0, 0.3, "slide down".into(), || slide(88.0, 62.0, 0.55));
    s.play(w.jug, 119.5, -26.0, -0.08, "jug 36 0.3".into(), || jug(36.0, 0.3));
    // and a run at it: whoever gets there first
    w.hum(s, 120.0, "A4:.5 B4:.5 C5:.5 D5:.5 D#5:.5 E5:.5 D5 | B4:1.5 A4:.5 B4", -27.0, 0.10);
    w.tinkle(s, 120.0, "F#5:.5 A5:.5 C6:.5 A5:.5 F#5:.5 D5:.5 F#5 | G5:.5 F5:.5 D5:.5 B4:.5 G4 G4", 0.0, -30.0);

    // ---- a man who can whistle, over the second half ----
    if !s.sits_out(w.whistle) {
        for (at, line) in [(64.0, "E5:3 D5 | F5:3 E5 | D5:2 G5:2 | F5:2 D5:1.7"), (80.0, "E5:2 G5 A5 | B5:2 G#5:1.8"), (96.0, "G5:3 E5 | A5:3 F5 | G5:2 D5:2 | F5:2 D5:1.7")] {
            s.phrase(w.whistle, at, line, -31.5, -0.45, &|l| alone(whistle(l, 9)));
        }
    }

    // ---- what is under it once The Static has the tape: nobody is playing except the piano, and
    // something it is sitting on
    s.sing(w.dread, 0.0, "C3+C#3+G3:32 | F2+B2+E3:32 | D3+Eb3+A3:32 | G2+C#3+F3:32", -37.0, (0.0, 0.5), &UNDER);
    s.close(128.0, 0);
}

/// The Hand. The band has its hands full (it does not get the joke either); over it somebody plays the
/// same tune, four times as slow, and each time he gets to the end he looks for it.
fn big_friend(s: &mut Sheet, w: &Band) {
    // "bring BACK": a bar to reach for it, three to hold it
    const SLOW: &str = "G3:4 | C4:12 | A3:4 | D4:12 | B3:4 | B3:4 | B3:8 | B3:4 | A3:4 | B3:8 | \
                        E4:8 | D4:4 | C4:4 | D4:8 | C4:4 | A3:4 | G3:8 | E3:8 | -:12 | G3:3.5";
    #[rustfmt::skip]
    const BARS: [Chord; 32] = [
        G7, C, AM, F,   F, DM, BB, G,   G, EM, E7, E7,   G7, F, EM, G7,
        C, AM, G, F,    DM, BB, F, DM,  C, EM, AM, E7,   AM, F, D7, G7,
    ];
    s.sing(w.giant, 0.0, SLOW, -25.0, (0.0, 0.0), &GIANT);
    for (bar, c) in BARS.iter().enumerate() {
        let b = bar as f32;
        // he has nothing to sing in the last four bars. He walks about. They keep very still
        let alone = bar >= 28;
        let foot = if c.0 >= 43.0 { c.0 - 12.0 } else { c.0 };
        s.play(w.steps, b * 4.0, if bar % 2 == 0 { -23.5 } else { -26.0 }, if bar % 2 == 0 { -0.2 } else { 0.2 }, format!("step {foot}"), || step(foot));
        if alone {
            s.play(w.steps, b * 4.0 + 2.0, -27.0, 0.2, format!("step {foot}"), || step(foot));
            // on tiptoe, between his feet
            for (i, at) in [1.0, 1.5, 3.0, 3.5].iter().enumerate() {
                let n = c.1[[1, 2, 3, 2][i]] + 12.0;
                s.play(w.toy, b * 4.0 + at, -29.0, -0.22, format!("toy {n}"), || toy(n));
            }
            continue;
        }
        let next = BARS[(bar + 1) % 32];
        w.strum(s, b, *c, -32.0);
        w.blow(s, b, *c, next, -26.5, bar % 2 == 1);
        w.kick(s, b, if bar % 4 == 3 { "X.X.X.xx" } else { "X.x.X.x." }, -25.0);
        w.slap(s, b, if bar % 4 == 3 { "..X..xXX" } else { "..X...Xx" }, -27.0);
        w.rattle(s, b, "xxxxxxxx", "..X...X.", -30.5);
        // the piano does what small people do next to large ones: the same, much faster
        for i in 0..8 {
            let n = c.1[[1, 2, 0, 3, 2, 0, 3, 2][i]] + 12.0 + if matches!(i, 3 | 6) { 12.0 } else { 0.0 };
            s.play_late(w.toy, b * 4.0 + 0.5 * i as f32, human(b + i as f32, 8.0), if i % 4 == 0 { -29.0 } else { -31.5 }, -0.25, format!("toy {n}"), || toy(n));
        }
    }
    // "bring back?" the kazoo asks after him each time, at his own size
    for (at, line) in [
        (8.0, "G4 C5:2.6"),
        (12.0, "G4 C5:1.4 C5:.5 C5:.7"),
        (24.0, "A4 D5:2.6"),
        (28.0, "A4 D5:1.4 D5:.5 D5:.7"),
        (40.0, "B4:.5 B4:.5 B4 B4:1.8"),
        (60.0, "B4:.5 A4:.5 B4 G4:1.6"),
        (68.0, "E5:.5 E5:.5 D5 C5:1.5"),
        (76.0, "D5:.5 D5:.5 C5 A4:1.5"),
        (92.0, "C5:.5 C5:.5 A4 G4:1.5"),
        (104.0, "E4 G4 E4:1.7"),
    ] {
        w.hum(s, at, line, -27.0, 0.15);
    }
    // glass running up behind every reach of his
    for (bar, c) in [(3, F), (7, G), (11, E7), (15, G7), (19, F), (23, DM), (27, E7)] {
        for i in 0..8 {
            let n = c.1[[1, 2, 0, 3, 1, 2, 0, 3][i]] + if i > 3 { 24.0 } else { 12.0 };
            s.play(w.glock, bar as f32 * 4.0 + 2.0 + 0.25 * i as f32, -34.0 + 0.5 * i as f32, 0.4, format!("glass {n}"), || synth_pluck(n, 0.30, 5200.0));
        }
    }
    s.close(128.0, 1);
}

/// Both of them at once: it has got into the toy box. What is left is the piano, and it is not the piano
/// that is playing it.
fn rained_off(s: &mut Sheet, w: &Band) {
    s.sing(w.dread, 0.0, "C3+C#3+G3:16 | F2+B2+E3:16 | D3+Eb3+A3:16 | G2+C#3+F3:16", -36.0, (0.0, 0.5), &UNDER);
    for (bar, (at, n)) in [(0.0, 36.0), (4.0, 36.0), (8.0, 41.0), (12.0, 40.0), (16.0, 38.0), (20.0, 39.0), (24.0, 43.0), (28.0, 42.0)].into_iter().enumerate() {
        for lap in 0..2 {
            let b = at + 32.0 * lap as f32;
            // it had two good feet when it started
            s.play(w.limp, b, -25.0, -0.08, format!("jug {n} 0.4"), || jug(n, 0.4));
            s.play(w.limp, b + 2.5, -27.0, -0.08, format!("jug {} 0.4", n + 1.0), || jug(n + 1.0, 0.4));
            s.drum(w.limp, b, 0.5, if bar % 2 == 0 { "X....x.." } else { "X....x.x" }, -24.5, 0.0, "crate low", 2, &|v| crate_(true, v));
            s.drum(w.limp, b, 0.5, "...x....", -28.0, 0.06, "crate high", 3, &|v| crate_(false, v));
        }
    }
    // the tune, on what teeth it has left
    for e in read("E5:3 D5:1.5 C5:1.5 | D5:3 C5:2 A4 | G4:3 E4:5 | -:4 | E5:3 D5:1.5 C5:1.5 | C5:3 B4:1.5 C5:1.5 | D5:7") {
        let n = e.notes[0] + 12.0;
        s.play_late(w.scrap, 2.0 + e.at, human(e.at + n, 30.0), -28.0, -0.2, format!("rust {n}"), || rusty_box(n));
    }
    // and a kazoo with nobody behind it
    for (at, line) in [(14.0, "C5:3 B4:3 Bb4:6"), (46.0, "D5:3 C#5:3 C5:4 B4:5")] {
        s.phrase(w.scrap, at, line, -30.0, 0.35, &|l| kazoo(l, 13).each(|t, a, b| (a * (1.0 - 0.75 * ramp(t, 5.0)), b * (1.0 - 0.75 * ramp(t, 5.0)))));
    }
    s.close(64.0, 2);
}
