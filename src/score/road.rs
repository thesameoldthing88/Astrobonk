//! The scores of the worlds that came with the road, as plain as they can be and still be music:
//! the old tune in a costume, something that joins in when it gets busy, a page for the boss, and
//! that page again once The Static has the tape. Whoever dresses the world writes it a better one
//! here, in place of the one that is here; nothing else has to hear about it.

use super::*;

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

/// The tune was a waltz all along, and somebody down here knows how to skate to it.
pub(super) fn brrrr9() -> Song {
    const STEMS: [Stem; 9] = [
        stem("rim", 1.00, 0.80, 0.30, 0.00, (0.00, 1.00), 0.80, true),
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
    let [glass, bells, oom, drums, pipes, snow, dread, scrap, limp] = std::array::from_fn(|i| i as u8);
    s.song.kick = drums as usize;
    #[rustfmt::skip]
    const HAND: [(f32, [f32; 2]); 16] = [
        (48., [64., 67.]), (41., [65., 69.]), (48., [64., 67.]), (45., [64., 69.]),
        (48., [64., 67.]), (50., [62., 66.]), (43., [62., 67.]), (43., [59., 65.]),
        (48., [64., 67.]), (41., [65., 69.]), (48., [64., 67.]), (45., [64., 69.]),
        (50., [62., 69.]), (43., [62., 65.]), (43., [59., 65.]), (43., [59., 62.]),
    ];
    let waltz = |s: &mut Sheet, from: usize, bars: usize, loud: f32| {
        for bar in 0..bars {
            let (low, up) = HAND[(from + bar) % 16];
            let b = bar as f32 * 3.0;
            s.play(oom, b, -29.0 + loud, -0.2, format!("oom {low}"), || organ(low, 0.36, 0.2, 9));
            for beat in [1.0, 2.0] {
                for n in up {
                    s.play(oom, b + beat, -34.0 + loud, 0.25, format!("pah {n}"), || organ(n, 0.16, 0.5, 11));
                }
            }
            s.drum(drums, b, 0.5, "X.....", -27.0 + loud, 0.0, "kick", 1, &|_| kick(0.4));
            s.drum(drums, b, 0.5, "..x.xo", -33.0 + loud, 0.1, "brush", 2, &brush);
            s.drum(bells, b, 1.0, "xoo", -37.0 + loud, 0.45, "sleigh", 3, &sleigh);
        }
    };
    waltz(&mut s, 0, 32, 0.0);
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
    let secs = 96.0 * 60.0 / 132.0;
    let c = s.rec("snow".into(), || wind(secs / 4.0, 420.0, 2600.0, 88));
    for i in 0..4 {
        s.put(snow, i as f32 * 24.0, c, -45.0, 0.0);
    }
    s.close(96.0, 0);
    s.lift(0.0, false);
    if s.recorded {
        return s.done();
    }

    // the boss gets the chorus, and the whole of the organ
    waltz(&mut s, 8, 16, 1.5);
    for e in read(CHORUS) {
        for (up, loud) in [(0.0, -26.0), (12.0, -31.0)] {
            let c = s.voice(&PIPES, e.notes[0] + up);
            s.hold(pipes, e.at, e.len * 0.9, PIPES.release, c, loud, 0.0);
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
