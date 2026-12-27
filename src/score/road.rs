//! The scores of the worlds that came with the road, as plain as they can be and still be music:
//! the old tune in a costume, something that joins in when it gets busy, a page for the boss, and
//! that page again once The Static has the tape. Whoever dresses the world writes it a better one
//! here, in place of the one that is here; nothing else has to hear about it.

use super::*;

/// The tune in fours, for people who march: one note short of home, like everywhere.
const MARCH: &str = "E5:2 D5 C5 | D5:2 C5 A4 | G4:2 E4:2 | -:3 G4 | E5:2 D5 C5 | C5:2 B4 C5 | D5:4 | -:3 G4 | \
                     E5:2 D5 C5 | D5:2 C5 A4 | G4:2 E4:2 | -:3 G4 | A4:2 D5 C5 | B4:2 A4 B4 | -:4 | -:4";

// ---------------------------------------------------------------------------------------------
// PEBBLE
// ---------------------------------------------------------------------------------------------

/// One key of a piano for a three year old: a steel rod in a box, and the knock of the key.
fn toy(note: f32) -> Take {
    const ROD: [Mode; 4] = [Mode(1.0, 1.0, 1.0), Mode(2.0, 0.20, 0.5), Mode(2.92, 0.45, 0.32), Mode(5.9, 0.22, 0.11)];
    const KEY: [Mode; 2] = [Mode(1.0, 1.0, 0.03), Mode(2.3, 0.6, 0.02)];
    let mut t = Take::new(1.1);
    t.add(&Strike { f: hz(note), modes: &ROD, mallet: 0.22, drop: 0.0, drop_ms: 1.0 }.ring(1.1), 0.0, 0.8, 0.0);
    t.add(&Strike { f: 760.0, modes: &KEY, mallet: 0.3, drop: 0.2, drop_ms: 4.0 }.ring(0.05), 0.0, 0.22, 0.0);
    t.fade(0.0, 0.05)
}

/// A band of toys on a marble, far too cheerful for how small it is.
pub(super) fn pebble() -> Song {
    const STEMS: [Stem; 8] = [
        stem("toy", 1.00, 1.00, 0.35, 0.00, (0.00, 1.00), 0.25, true),
        stem("uke", 1.00, 1.00, 0.80, 0.30, (0.00, 1.00), 0.20, true),
        stem("bass", 0.00, 1.00, 1.00, 0.00, (0.10, 0.40), 0.05, true),
        stem("drums", 0.00, 1.00, 1.00, 0.00, (0.25, 0.55), 0.05, false),
        stem("lead", 0.00, 0.80, 1.00, 0.00, (0.60, 1.00), 0.25, true),
        stem("dread", 0.00, 0.00, 0.00, 1.00, (0.00, 1.00), 0.50, false),
        stem("scrap", 0.00, 0.00, 0.00, 1.00, (0.00, 1.00), 1.00, false),
        stem("limp", 0.00, 0.00, 0.00, 0.80, (0.00, 1.00), 0.08, false),
    ];
    let mut s = Sheet::world(Tune::Pebble, "Pebble", 138.0, 4.0, &STEMS);
    s.song.hall = (1.4, 5200.0);
    (s.song.ladder, s.song.rungs) = ladder(capo(), false);
    let [box_, uke, bass, drums, lead, dread, scrap, limp] = std::array::from_fn(|i| i as u8);
    s.song.kick = drums as usize;
    // (what the thumb plays, what the fingers play), a bar each
    const C: (f32, [f32; 3]) = (36.0, [72.0, 76.0, 79.0]);
    const F: (f32, [f32; 3]) = (41.0, [72.0, 77.0, 81.0]);
    const G: (f32, [f32; 3]) = (43.0, [71.0, 74.0, 79.0]);
    const A: (f32, [f32; 3]) = (45.0, [72.0, 76.0, 81.0]);
    const D: (f32, [f32; 3]) = (38.0, [72.0, 74.0, 81.0]);
    const HAND: [(f32, [f32; 3]); 16] = [C, F, C, C, C, D, G, G, C, F, C, A, D, G, G, G];

    let page = |s: &mut Sheet, bars: &[(f32, [f32; 3])], kick: &str, brushes: &str| {
        for (bar, (low, up)) in bars.iter().enumerate() {
            let b = bar as f32 * 4.0;
            for (i, at) in [0.5f32, 1.5, 2.5, 3.0, 3.5].iter().enumerate() {
                for (k, n) in up.iter().enumerate() {
                    // the strings one after another, down and then up
                    let k = if i % 2 == 0 { k } else { 2 - k };
                    let late = 0.011 * k as f32 + human(b + at + n, 6.0);
                    s.play_late(uke, b + at, late, -36.0, 0.35, format!("uke {n}"), || nylon(*n, 0.5, 5));
                }
            }
            for (at, n) in [(0.0, *low), (2.0, low + 7.0)] {
                s.play(bass, b + at, -28.0, 0.0, format!("bass {n}"), || synth_bass(n, 0.24, 0.3));
            }
            s.drum(drums, b, 0.5, kick, -27.0, 0.0, "kick", 1, &|_| kick_drum());
            s.drum(drums, b, 0.5, brushes, -31.0, 0.1, "brush", 2, &brush);
        }
    };
    page(&mut s, &HAND, "X...x...", "..x...xo");
    for e in read(MARCH) {
        let n = e.notes[0] + 12.0;
        s.play_late(box_, e.at, human(e.at + n, 8.0), -28.0, -0.25, format!("toy {n}"), || toy(n));
        s.play(lead, e.at, -31.0, -0.4, format!("whistle {} {}", e.notes[0], e.len), || singer(&[(0.0, e.notes[0], e.len * 0.4)], 0.03, 0.6, 5));
    }
    s.close(64.0, 0);
    s.lift(0.0, false);
    if s.recorded {
        return s.done();
    }

    // the boss: "bring BACK, bring BACK", twice as busy, on the same toys
    const CALL: &str = "G4 C5:3 | A4 D5:3 | B4 B4 B4:2 | B4:1.5 A4:.5 B4:2 | G4 C5:3 | A4 D5:3 | B4 E5:3 | D5:4";
    const RUN: [(f32, [f32; 3]); 8] = [C, D, G, G, C, D, A, G];
    page(&mut s, &RUN, "X.x.X.x.", "..X...Xx");
    for e in read(CALL) {
        let n = e.notes[0];
        s.play(lead, e.at, -26.0, -0.2, format!("call {n} {}", e.len), || singer(&[(0.0, n, e.len * 0.4)], 0.03, 0.9, 6));
        s.play(box_, e.at, -29.0, 0.2, format!("toy {}", n + 12.0), || toy(n + 12.0));
    }
    s.close(32.0, 1);
    wreck(&mut s, dread, scrap, limp, 32.0, 2);
    s.done()
}

/// A bass drum about as big as a biscuit tin.
fn kick_drum() -> Take {
    kick(0.35)
}

// ---------------------------------------------------------------------------------------------
// BRRRR-9
// ---------------------------------------------------------------------------------------------

/// A wet finger on the rim of a glass: nothing at first, and then it is all there is.
fn rim(note: f32, secs: f32) -> Take {
    let f = hz(note);
    let (mut a, mut b, mut c) = (Osc::default(), Osc::at(0.3), Osc::at(0.6));
    let env = Adsr::new(0.22, 0.6, 0.9, 0.5);
    let x = sound(secs, |t| {
        let turn = 1.0 + 0.10 * (t * 2.3 * std::f32::consts::TAU).sin();
        (a.sine(f) + 0.24 * b.sine(f * 2.003) + 0.06 * c.sine(f * 3.01)) * turn * env.at(t, secs)
    });
    Take::mono(x)
}

/// Five small bells on a strap, none of them quite together.
fn sleigh(v: u32) -> Take {
    let mut r = Rand::new(4400 + v);
    let mut t = Take::new(0.4);
    const BALL: [Mode; 3] = [Mode(1.0, 1.0, 0.24), Mode(1.51, 0.6, 0.16), Mode(2.27, 0.35, 0.09)];
    for i in 0..5 {
        let f = r.range(3300.0, 4600.0);
        t.add(&Strike { f, modes: &BALL, mallet: 0.05, drop: 0.0, drop_ms: 1.0 }.ring(0.36), r.range(0.0, 0.030), 0.3, -0.4 + 0.2 * i as f32);
    }
    t.fade(0.0, 0.03)
}

const RIM: Player = Player { who: "rim", make: rim, from: 0.9, end: 2.6, join: 0.4, release: 0.7 };
const PIPES: Player = Player { who: "pipes", make: |n, secs| organ(n, secs, 0.7, 9), from: 0.5, end: 1.6, join: 0.3, release: 0.12 };

/// The same glass, flicked with a fingernail: an icicle, a snowflake, a star in the ice.
fn flick(note: f32) -> Take {
    const GLASS: [Mode; 4] = [Mode(1.0, 1.0, 1.0), Mode(2.32, 0.42, 0.55), Mode(4.25, 0.20, 0.30), Mode(6.63, 0.10, 0.16)];
    let mut t = Take::new(1.5);
    t.add(&Strike { f: hz(note), modes: &GLASS, mallet: 0.10, drop: 0.0, drop_ms: 1.0 }.ring(1.5), 0.0, 0.7, 0.0);
    t.fade(0.0, 0.08)
}

/// Two edges put across, on the beat: how a rink says "and".
fn scrape(v: u32) -> Take {
    wind(0.22, 3200.0, 6400.0, 610 + v).fade(0.01, 0.16)
}

/// The tune was a waltz all along, and somebody down here knows how to skate to it: a glass
/// harmonica that nobody is playing, sleigh bells, and the organ of a rink that has been shut for
/// forty years. Two times round the verse, and then out onto the open ice with the chorus, where the
/// glass sings in two voices and there is nothing under it but bells.
pub(super) fn brrrr9() -> Song {
    const STEMS: [Stem; 10] = [
        stem("rim", 1.00, 0.85, 0.35, 0.00, (0.00, 1.00), 0.80, true),
        stem("frost", 0.55, 1.00, 0.70, 0.00, (0.05, 0.50), 0.70, true),
        stem("bells", 0.80, 1.00, 1.00, 0.35, (0.00, 0.60), 0.35, false),
        stem("oom", 0.00, 1.00, 1.00, 0.00, (0.12, 0.45), 0.30, true),
        stem("drums", 0.00, 1.00, 1.00, 0.00, (0.35, 0.65), 0.08, false),
        stem("organ", 0.00, 1.00, 1.00, 0.00, (0.60, 1.00), 0.35, true),
        stem("snow", 1.00, 0.60, 0.20, 0.60, (0.20, 0.80), 0.40, false),
        stem("dread", 0.00, 0.00, 0.00, 1.00, (0.00, 1.00), 0.50, false),
        stem("scrap", 0.00, 0.00, 0.00, 1.00, (0.00, 1.00), 1.00, false),
        stem("limp", 0.00, 0.00, 0.00, 0.80, (0.00, 1.00), 0.08, false),
    ];
    let mut s = Sheet::world(Tune::Brrrr9, "Brrrr-9", 132.0, 3.0, &STEMS);
    s.song.hall = (3.4, 5600.0);
    (s.song.ladder, s.song.rungs) = ladder(capo(), false);
    let [glass, frost, bells, oom, drums, pipes, snow, dread, scrap, limp] = std::array::from_fn(|i| i as u8);
    s.song.kick = drums as usize;
    type Bar = (f32, [f32; 2]);
    #[rustfmt::skip]
    const HAND: [Bar; 16] = [
        (48., [64., 67.]), (41., [65., 69.]), (48., [64., 67.]), (45., [64., 69.]),
        (48., [64., 67.]), (50., [62., 66.]), (43., [62., 67.]), (43., [59., 65.]),
        (48., [64., 67.]), (41., [65., 69.]), (48., [64., 67.]), (45., [64., 69.]),
        (50., [62., 69.]), (43., [62., 65.]), (43., [59., 65.]), (43., [59., 62.]),
    ];
    // (the chorus walks: C, F, D and home by way of G, and stops at the door)
    #[rustfmt::skip]
    const OPEN: [Bar; 16] = [
        (48., [64., 67.]), (45., [64., 69.]), (41., [65., 69.]), (50., [62., 66.]),
        (43., [62., 67.]), (47., [62., 65.]), (48., [64., 67.]), (52., [64., 70.]),
        (48., [64., 67.]), (45., [64., 69.]), (41., [65., 69.]), (50., [62., 66.]),
        (43., [62., 67.]), (47., [62., 65.]), (43., [59., 65.]), (43., [59., 62.]),
    ];
    let waltz = |s: &mut Sheet, at: f32, hand: &[Bar], loud: f32| {
        for (bar, &(low, up)) in hand.iter().enumerate() {
            let b = at + bar as f32 * 3.0;
            s.play(oom, b, -29.0 + loud, -0.2, format!("oom {low}"), || organ(low, 0.36, 0.2, 9));
            for beat in [1.0, 2.0] {
                for n in up {
                    s.play(oom, b + beat, -34.0 + loud, 0.25, format!("pah {n}"), || organ(n, 0.16, 0.5, 11));
                }
            }
            s.drum(drums, b, 0.5, "X.....", -27.0 + loud, 0.0, "kick", 1, &|_| kick(0.4));
            s.drum(drums, b, 0.5, "..x.xo", -33.0 + loud, 0.1, "brush", 2, &brush);
            if bar % 4 == 3 {
                s.drum(drums, b, 0.5, "....X.", -36.0 + loud, -0.3, "scrape", 2, &scrape);
            }
            s.drum(bells, b, 1.0, "xoo", -37.0 + loud, 0.45, "sleigh", 3, &sleigh);
            // icicles: up the chord and over it, never the same way two bars running
            let up4 = [up[0] + 12.0, up[1] + 12.0, low % 12.0 + 84.0, up[1] + 24.0];
            for (i, k) in (if bar % 2 == 0 { [0usize, 1, 2, 3, 2, 1] } else { [2, 1, 3, 0, 1, 2] }).into_iter().enumerate() {
                if i == 0 && bar % 4 != 0 {
                    continue;
                }
                let n = up4[k];
                let t = b + 0.5 * i as f32;
                s.play_late(frost, t, human(t + n, 7.0), -38.0 + loud, if i % 2 == 0 { -0.45 } else { 0.45 }, format!("flick {n}"), || flick(n));
            }
        }
    };
    waltz(&mut s, 0.0, &HAND, 0.0);
    waltz(&mut s, 48.0, &HAND, 0.0);
    waltz(&mut s, 96.0, &OPEN, -0.5);
    // two times round: the glass alone, and then the organ on top of it, for whoever is still up
    let mut sung: Vec<Ev> = read(VERSE);
    sung.iter_mut().for_each(|e| e.at -= 1.0);
    for lap in 0..2 {
        for e in sung.iter().filter(|e| lap > 0 || e.at >= 0.0) {
            let at = lap as f32 * 48.0 + e.at;
            let c = s.voice(&RIM, e.notes[0] + 12.0);
            s.hold(glass, at, e.len, RIM.release, c, -29.0, 0.0);
            if !s.sits_out(pipes) {
                let c = s.voice(&PIPES, e.notes[0]);
                s.hold(pipes, at, e.len * 0.92, PIPES.release, c, -30.0, -0.15);
            }
        }
    }
    // and out: two glasses, a sixth apart, and the lower one comes in a breath after
    for e in read(CHORUS) {
        let bar = OPEN[(e.at / 3.0) as usize % 16];
        let n = e.notes[0] + 12.0;
        let c = s.voice(&RIM, n);
        s.hold(glass, 96.0 + e.at, e.len, RIM.release, c, -28.0, -0.25);
        if e.len >= 2.0 {
            // (the note of the chord that lies nearest under it, and not on top of it)
            let under = [bar.1[0], bar.1[1], bar.1[0] + 12.0, bar.1[1] + 12.0].into_iter().filter(|u| (3.0..=9.0).contains(&(n - u))).fold(n - 12.0, f32::max);
            let c = s.voice(&RIM, under);
            s.hold(glass, 96.0 + e.at + 0.5, e.len - 0.5, RIM.release, c, -32.0, 0.30);
        }
        if !s.sits_out(pipes) {
            let c = s.voice(&PIPES, e.notes[0]);
            s.hold(pipes, 96.0 + e.at, e.len * 0.92, PIPES.release, c, -31.0, 0.0);
        }
    }
    let secs = 144.0 * 60.0 / 132.0;
    let c = s.rec("snow".into(), || wind(secs / 6.0, 420.0, 2600.0, 88));
    for i in 0..6 {
        s.put(snow, i as f32 * 24.0, c, -45.0, 0.0);
    }
    s.close(144.0, 0);
    s.lift(0.0, false);
    if s.recorded {
        return s.done();
    }

    // the boss gets the chorus, and the whole of the organ: the hand it was always played with, a
    // stab on every "and", and its own feet going down the pedals
    waltz(&mut s, 0.0, &OPEN, 1.5);
    for e in read(CHORUS) {
        for (up, loud) in [(0.0, -26.0), (12.0, -31.0)] {
            let c = s.voice(&PIPES, e.notes[0] + up);
            s.hold(pipes, e.at, e.len * 0.9, PIPES.release, c, loud, 0.0);
        }
        if e.len >= 3.0 {
            let (_, up) = OPEN[(e.at / 3.0) as usize % 16];
            for (i, n) in [up[0], up[1], up[0] + 12.0].into_iter().enumerate() {
                let b = e.at + 1.5 + 0.5 * i as f32;
                s.play(pipes, b, -34.0, 0.4, format!("stab {n}"), || organ(n, 0.12, 0.8, 9));
            }
        }
    }
    for (bar, (low, _)) in OPEN.iter().enumerate() {
        for (i, step) in [0.0f32, 7.0, 12.0].into_iter().enumerate() {
            let n = low - 12.0 + step;
            s.play(oom, bar as f32 * 3.0 + i as f32, -31.0, 0.0, format!("pedal {n}"), || organ(n, 0.30, 0.15, 9));
        }
    }
    s.close(48.0, 1);
    wreck(&mut s, dread, scrap, limp, 48.0, 2);
    s.done()
}

// ---------------------------------------------------------------------------------------------
// THE CAMP
// ---------------------------------------------------------------------------------------------

const FAR_HORN: Player = Player { who: "far horn", make: |n, secs| brass(n, secs, 0.30, 31), from: 0.55, end: 1.5, join: 0.3, release: 0.5 };

/// Somebody two hills away has a horn and nothing to do, and he is in no hurry either.
pub(super) fn camp() -> Song {
    const STEMS: [Stem; 3] = [
        stem("horn", 1.0, 1.0, 1.0, 0.6, (0.0, 1.0), 1.00, true),
        stem("pad", 1.0, 1.0, 1.0, 0.8, (0.0, 1.0), 0.60, false),
        stem("night", 1.0, 1.0, 1.0, 1.0, (0.0, 1.0), 0.30, false),
    ];
    let mut s = Sheet::new("the camp", 63.0, 3.0, &STEMS);
    s.song.hall = (4.6, 2600.0);
    (s.song.ladder, s.song.rungs) = ladder(capo(), false);
    let [horn, pads, night] = std::array::from_fn(|i| i as u8);
    s.sing(horn, 5.0, VERSE, -33.0, (0.35, 0.0), &FAR_HORN);
    s.sing(pads, 6.0, "C3+G3+E4:6 | C3+E3+A3:3 | C3+E3+G3:3 | A2+E3+C4:3 | F2+C3+A3:3 | G2+D3+B3:6 | C3+G3+E4:6 | C3+E3+G3:6 | F2+C3+A3:3 | G2+D3+B3:6", -45.0, (0.0, 0.6), &JUNO);
    let secs = 72.0 * 60.0 / 63.0;
    let c = s.rec("night".into(), || wind(secs / 4.0, 180.0, 900.0, 77));
    for i in 0..4 {
        s.put(night, i as f32 * 18.0, c, -48.0, 0.0);
    }
    s.close(72.0, 0);
    s.done()
}

// ---------------------------------------------------------------------------------------------

/// What is left of any of them when The Static has found the boss: two notes that should not
/// touch, a heart that limps, and scraps of the tune out of a box from a cellar.
fn wreck(s: &mut Sheet, dread: u8, scrap: u8, limp: u8, beats: f32, page: usize) {
    let half = beats / 2.0;
    s.sing(dread, 0.0, &format!("A2+Bb2+E3:{half} | F2+B2+E3:{half}"), -36.0, (0.0, 0.5), &JUNO);
    for i in 0..(beats / 2.0) as u32 {
        s.heart(limp, i as f32 * 2.0, 0.7, -29.0);
    }
    for (at, line) in [(2.0, "G5:2 C6:4"), (half + 1.0, "A5:2 D6:4")] {
        for e in read(line) {
            let n = e.notes[0];
            s.play(scrap, at + e.at, -29.0, 0.4, format!("rust {n}"), || rusty_box(n));
        }
    }
    s.close(beats, page);
}
