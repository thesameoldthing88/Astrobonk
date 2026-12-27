//! What there is to hear at Home (`garden/`), where nobody shoots: a bird, tape that lets go of glass,
//! a helmet and a window pane, a window that sticks; and the last note there is.

use super::*;

/// The blackbird in the oak. It says something short, thinks about it, and says it another way.
pub fn bird(v: u32) -> Take {
    let mut r = Rand::new(9100 + v);
    let mut t = Take::new(2.6);
    let mut o = Osc::default();
    // (one song each, in the key of the garden, more or less: a bird that is quite in tune is a flute)
    const SONGS: [&[(f32, f32, f32)]; 5] = [
        &[(91.0, 93.0, 0.17), (96.0, 95.6, 0.24), (93.0, 88.0, 0.30)],
        &[(88.0, 91.0, 0.13), (91.0, 91.0, 0.12), (98.0, 96.0, 0.33)],
        &[(96.0, 93.0, 0.22), (93.0, 95.0, 0.15), (91.0, 91.4, 0.13), (88.0, 84.0, 0.34)],
        &[(86.0, 93.0, 0.26), (95.0, 96.0, 0.30)],
        &[(93.0, 93.0, 0.10), (93.0, 93.0, 0.10), (96.0, 100.0, 0.22), (98.0, 91.0, 0.28)],
    ];
    let song = SONGS[v as usize % SONGS.len()];
    let mut at = 0.02;
    for (i, &(a, b, d)) in song.iter().enumerate() {
        let (a, b) = (a + r.range(-0.15, 0.15), b + r.range(-0.15, 0.15));
        let x = sound(d, |t| o.sine(hz(lerp(a, b, ramp(t, d))) * (1.0 + 0.004 * (t * 170.0).sin())) * ramp(t, 0.022) * (1.0 - ramp(t - d + 0.05, 0.05)));
        t.add(&x, at, 0.62 - 0.06 * i as f32, 0.0);
        at += d + r.range(0.03, 0.10);
    }
    // and the squeaky bit at the end, which is not for everybody
    let twitter = r.range(5200.0, 6400.0);
    for i in 0..3 {
        let d = 0.035;
        let f = twitter * r.range(0.82, 1.15);
        t.add(&slither(d, |t| f * (1.0 - 2.4 * t), |t| ramp(t, 0.006) * (1.0 - ramp(t - d + 0.012, 0.012))), at + 0.06 + i as f32 * 0.062, 0.11, 0.0);
    }
    // (it sits in a tree on the other side of the garden)
    t.verb(Verb::<4>::new(0.8, 0.9, 5200.0, 12.0), 0.20, 0.7)
}

/// A strip of tape comes off a pane: a long dry unwilling *krrrt*, and the paper flaps.
pub fn peel(v: u32) -> Take {
    let mut r = Rand::new(9200 + v);
    let long = r.range(0.24, 0.36);
    let mut t = Take::new(long + 0.35);
    let (mut n, mut f, mut g) = (Rand::new(9210 + v), Svf::default(), Svf::default());
    let (mut next, mut grain) = (0.0f32, 0.0f32);
    let krrt = sound(long, |s| {
        // it lets go in little jerks, faster and faster
        if s >= next {
            next = s + 0.0075 * (1.0 - 0.62 * s / long) * n.range(0.6, 1.5);
            grain = n.range(0.45, 1.0);
        }
        grain *= 0.9955;
        let x = n.noise() * grain;
        let up = 1.0 + 0.9 * (s / long);
        (f.run(x, 1900.0 * up, 1.1).bp + 0.7 * g.run(x, 4300.0 * up, 0.9).bp) * ramp(s, 0.012) * (0.55 + 0.45 * s / long) * (1.0 - ramp(s - long + 0.012, 0.012))
    });
    t.add(&krrt, 0.0, 1.0, 0.0);
    for i in 0..3 {
        t.add(&puff(0.06, 9220 + v * 4 + i, |_| (820.0 - 120.0 * i as f32, 0.7), |s| thud(s, 0.012, 0.05)), long + 0.02 + 0.085 * i as f32, 0.5 - 0.14 * i as f32, 0.0);
    }
    t
}

/// His helmet, and a kitchen window in an old frame. It is the word itself, with putty round it.
pub fn pane(_: u32) -> Take {
    let mut t = Take::new(0.8);
    t.lay(&note(67.0, 0.55), 0.0, 1.0);
    const GLASS: [Mode; 5] = [Mode(1.0, 1.0, 0.16), Mode(1.59, 0.7, 0.11), Mode(2.43, 0.45, 0.08), Mode(3.9, 0.25, 0.05), Mode(6.2, 0.12, 0.03)];
    t.add(&Strike { f: 612.0, modes: &GLASS, mallet: 0.35, drop: 0.0, drop_ms: 1.0 }.ring(0.4), 0.001, 0.34, 0.0);
    // the frame has been loose since the spring before last
    let mut r = Rand::new(9300);
    for i in 0..4 {
        t.add(&Strike { f: r.range(900.0, 1300.0), modes: &BLOCK, mallet: 0.5, drop: 0.1, drop_ms: 4.0 }.ring(0.06), 0.035 + 0.041 * i as f32, 0.16 * 0.62f32.powi(i), 0.0);
    }
    t
}

/// The window goes up: it sticks, somebody small puts her shoulder to it, and then it is easy.
pub fn sash(_: u32) -> Take {
    let mut t = Take::new(1.0);
    let (mut n, mut f, mut o) = (Pink::new(9400), Svf::default(), Osc::default());
    let slide = sound(0.62, |s| {
        let moves = if s < 0.12 { 0.35 * ramp(s, 0.02) * (1.0 - ramp(s - 0.07, 0.05)) } else { ramp(s - 0.16, 0.10) * (1.0 - ramp(s - 0.50, 0.12)) };
        (f.run(n.next(), 520.0 + 900.0 * s, 1.0).bp * 1.6 + 0.10 * o.saw(260.0 + 210.0 * s) * (0.5 + 0.5 * (s * 90.0).sin())) * moves
    });
    t.add(&slide, 0.0, 1.0, 0.0);
    // and the weight in the wall
    t.add(&weight(0.16, 210.0, 92.0, 0.014, 0.12), 0.50, 0.75, 0.0);
    t.add(&Strike { f: 340.0, modes: &BLOCK, mallet: 0.8, drop: 0.2, drop_ms: 8.0 }.ring(0.10), 0.50, 0.55, 0.0);
    t
}

/// A bonk that is a note: the wood and the hollow of every other one of them, and for once nothing
/// about it slides.
fn note(n: f32, secs: f32) -> Take {
    let f = hz(n);
    let mut t = Take::new(secs);
    const ROUND: [Mode; 6] = [Mode(1.0, 1.0, 1.5), Mode(1.52, 0.10, 0.09), Mode(2.0, 0.24, 0.55), Mode(2.41, 0.40, 0.12), Mode(3.63, 0.26, 0.08), Mode(5.05, 0.16, 0.05)];
    // (it still begins too high: that is the "b". It is over it in a hundredth of a second)
    t.add(&Strike { f, modes: &with_t60(ROUND, (secs / 1.6).min(1.0)), mallet: 0.34, drop: 0.42, drop_ms: 7.0 }.ring(secs - 0.05), 0.0, 1.0, 0.0);
    let (mut breath, mut throat) = (Rand::new(9500), Throat::default());
    let o = sound(0.12, |t| throat.say(breath.noise(), &AH, &OO, ramp(t, 0.07)) * thud(t, 0.0015, 0.085));
    t.add(&o, 0.0, 1.2, 0.0);
    t.add(&puff(0.02, 9510, |_| (2700.0, 0.9), |t| thud(t, 0.0004, 0.011)), 0.0, 0.6, 0.0);
    t.add(&weight(0.24, f * 0.5, f * 0.25, 0.020, 0.17), 0.0, 0.42, 0.0);
    t.each(|_, l, r| (warm(l * 1.1), warm(r * 1.1)))
}

/// "...me." A small hard nose on a visor. It is the note the lullaby has stopped before since the
/// first time anybody heard it; it is the last sound of the game, and it is in tune.
pub fn last_note(_: u32) -> Take {
    let mut t = Take::new(4.6);
    t.lay(&note(72.0, 1.9), 0.0, 1.0);
    // (what one hears of it inside the helmet: the bowl goes on for a while)
    t.add(&tooth(72.0, 3.6), 0.004, 0.16, -0.2);
    t.add(&tooth(84.0, 2.6), 0.004, 0.05, 0.2);
    t.fade(0.0, 1.4)
}

/// An evening: air in long grass, and the first of the crickets, a long way off.
pub fn meadow() -> Take {
    const SECS: f32 = 9.0;
    let mut t = Take::new(SECS);
    for (i, pan) in [(0u32, -0.7f32), (1, 0.7)] {
        let (mut n, mut low, mut high) = (Pink::new(9600 + i), Svf::default(), Svf::default());
        let air = sound(SECS, |s| {
            let gust = 0.62 + 0.24 * (s * 0.71 + 1.7 * i as f32).sin() + 0.14 * (s * 1.93 + 0.6 * i as f32).sin();
            let x = n.next();
            (0.8 * low.run(x, 340.0 + 160.0 * gust, 0.7).bp + 0.5 * high.run(x, 2300.0 + 900.0 * gust, 0.6).bp * gust) * gust
        });
        t.add(&air, 0.0, 1.0, pan);
        // two crickets who have not agreed on anything
        let (mut o, f, every) = (Osc::default(), [4350.0, 4810.0][i as usize], [0.94f32, 1.27][i as usize]);
        let chirp = sound(SECS, |s| {
            let k = (s + 0.4 * i as f32) % every;
            let legs = if k < 0.21 { ((k * 14.3 * std::f32::consts::PI).sin().max(0.0)).powi(2) } else { 0.0 };
            o.sine(f) * legs
        });
        t.add(&chirp, 0.0, 0.040, pan * 1.2);
    }
    seamless(t, 1.0)
}
