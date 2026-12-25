//! The fanfares, for a band that has been recorded. Same tunes as ever, and they all come out of
//! the chorus: up a fourth is "bring BACK", the first four notes going down are where he dies.
//! What is new is who plays them.
//!
//! Every one of them says `None` if somebody it cannot do without has no instrument, and then
//! the synthesised one in `sfx.rs` does its best instead. They are written in C; `transposed`
//! moves the whole band to wherever the world's own music is.

use crate::bank::{any, bank, held, moment, struck};
use crate::synth::*;

/// A few bars of paper. Everybody on it says how loud he is, in decibels, and that is how loud
/// he is, whoever recorded him and however far from the microphone.
struct Page(Take);

impl Page {
    fn new(secs: f32) -> Self {
        Page(Take::new(secs))
    }

    fn put(&mut self, what: Option<Take>, at: f32, loud: f32, pan: f32) {
        if let Some(t) = what {
            self.0.lay(&t.loud(loud).swung(pan), at, 1.0);
        }
    }

    /// Struck, and left to ring for `secs` at most.
    fn hit(&mut self, who: &str, at: f32, note: f32, secs: f32, loud: f32, pan: f32) {
        self.put(struck(who, note, secs, 0), at, loud, pan);
    }

    fn hold(&mut self, who: &str, at: f32, note: f32, long: f32, loud: f32, pan: f32) {
        self.put(held(who, note, long, 0.16, 0), at, loud, pan);
    }

    /// A chord of brass: the tune on top in the middle, the rest to either side, a tuba under it.
    fn brass(&mut self, at: f32, chord: &[f32], long: f32, loud: f32) {
        for (i, n) in chord.iter().enumerate() {
            let (pan, less) = if i == 0 { (0.0, 0.0) } else { ([-0.45, 0.45, 0.0][(i - 1) % 3], 3.5) };
            if long < 0.22 {
                self.hit("i_stab", at, *n, long + 0.22, loud - less, pan);
            } else {
                // the bite of the short ones on the front of the long ones, or it never quite starts
                self.hit("i_stab", at, *n, 0.30, loud - less - 1.0, pan);
                self.hold("i_brass", at, *n, long, loud - less, pan);
            }
        }
    }

    /// The whole of a cymbal's swell, so that it breaks at `at`; or as much as there is room for.
    fn swell(&mut self, at: f32, loud: f32) {
        let hit = bank().label("i_cymbal", 0).and_then(|l| l.hit_at).unwrap_or(0.0);
        self.put(moment("i_cymbal", 0, at.min(hit)), (at - hit).max(0.0), loud, 0.0);
    }

    fn done(self, out: f32) -> Take {
        self.0.each(|_, l, r| (warm(l * 1.1), warm(r * 1.1))).fade(0.0, out)
    }
}

/// Whether the brass has turned up. Without it nothing here is a fanfare.
fn band_is_in() -> bool {
    bank().has("i_brass") && bank().has("i_stab") && bank().has("i_box")
}

/// Ba-DUMP: two kettledrums, and G, C, D and the G above on brass and the music box together.
/// The last one keeps climbing, on toys.
pub fn level_up() -> Option<Take> {
    band_is_in().then(|| {
        let mut p = Page::new(1.9);
        p.hit("i_timp", 0.17, 43.0, 0.9, -21.0, -0.1);
        p.hit("i_timp", 0.27, 48.0, 1.4, -17.0, 0.1);
        for (at, n, long) in [(0.0f32, 67.0f32, 0.08f32), (0.09, 72.0, 0.08), (0.18, 74.0, 0.08), (0.27, 79.0, 0.46)] {
            p.brass(at, &[n, n - 12.0], long, if n > 78.0 { -17.0 } else { -19.5 });
            p.hit("i_box", at, n + 12.0, 1.2, -22.0, 0.25);
        }
        // the chord it lands on
        p.brass(0.27, &[76.0, 72.0], 0.40, -23.0);
        for (i, n) in [86.0, 91.0, 96.0, 98.0, 103.0].iter().enumerate() {
            p.hit("i_glock", 0.36 + 0.062 * i as f32, *n, 1.1, -26.5, [-0.7, 0.7, -0.4, 0.4, 0.0][i]);
        }
        p.put(moment("i_cymbal", 0, 0.0), 0.27, -29.0, 0.0);
        p.done(0.4)
    })
}

/// Bring BACK, bring BACK! Four notes of real, sincere brass, and a kazoo that has been waiting
/// all day for this and holds on after everybody else has stopped.
pub fn evolve() -> Option<Take> {
    band_is_in().then(|| {
        let mut p = Page::new(3.1);
        p.brass(0.0, &[67.0, 62.0, 55.0, 43.0], 0.13, -18.0);
        p.brass(0.165, &[72.0, 67.0, 60.0, 48.0], 0.31, -16.5);
        p.brass(0.52, &[69.0, 65.0, 60.0, 41.0], 0.13, -18.0);
        p.brass(0.685, &[74.0, 71.0, 67.0, 55.0, 43.0], 1.15, -15.5);
        for (at, n) in [(0.0, 43.0), (0.165, 48.0), (0.52, 41.0), (0.685, 43.0)] {
            p.hit("i_timp", at, n, 1.6, if at > 0.6 { -17.0 } else { -20.0 }, -0.15);
        }
        p.swell(0.685, -22.0);
        let line = |t: f32| {
            let n = if t < 0.15 {
                67.0
            } else if t < 0.50 {
                72.0
            } else if t < 0.665 {
                69.0
            } else if t < 1.98 {
                74.0
            } else {
                // the last word: it goes up, because it can
                74.0 + 12.0 * ramp(t - 1.98, 0.26)
            };
            n + 0.12 + 0.34 * ramp(t - 0.85, 0.3) * (t * 6.4 * std::f32::consts::TAU).sin()
        };
        let gate = |t: f32| {
            let on = |a: f32, b: f32| ramp(t - a, 0.016) * (1.0 - ramp(t - b, 0.03));
            on(0.02, 0.14) + on(0.185, 0.47) + on(0.54, 0.655) + on(0.71, 2.24)
        };
        let kazoo = bank().kit("i_kazoo").map(|k| k.slur(2.5, line, gate));
        p.put(kazoo, 0.0, -20.5, 0.12);
        // up out of the end of it, whatever it has turned into
        for (i, n) in [91.0, 95.0, 98.0, 103.0].iter().enumerate() {
            p.hit("i_glock", 0.80 + 0.085 * i as f32, *n, 1.2, -26.0, if i % 2 == 0 { -0.5 } else { 0.5 });
        }
        p.done(0.5)
    })
}

/// "...to me, to me!" The middle of the chorus, which is the only hopeful place it stops: C, D,
/// and up to the third, on everything we have. It does not come home. It says when.
pub fn complete(minor: bool) -> Option<Take> {
    band_is_in().then(|| {
        let down = if minor { 1.0 } else { 0.0 };
        let third = 76.0 - down;
        let mut p = Page::new(5.2);
        p.brass(0.0, &[67.0, 60.0, 55.0, 48.0], 0.15, -19.0);
        p.brass(0.18, &[72.0, 64.0 - down, 60.0, 48.0], 0.35, -17.5);
        p.brass(0.56, &[74.0, 65.0, 59.0, 43.0], 0.16, -18.5);
        p.brass(0.76, &[third, 72.0, 67.0, 60.0, 48.0], 2.2, -16.0);
        for (at, n, loud) in [(0.0, 43.0, -21.0), (0.18, 48.0, -20.0), (0.56, 43.0, -20.0), (0.76, 48.0, -16.0)] {
            p.hit("i_timp", at, n, 1.6, loud, 0.1);
        }
        p.swell(0.76, -21.0);
        // the people at home, who have been told
        for (n, pan) in [(60.0, 0.0), (64.0 - down, -0.5), (67.0, 0.5), (72.0, -0.2)] {
            p.put(held("i_choir", n, 2.4, 0.9, 0), 0.72, -24.0, pan);
        }
        for (at, n) in [(0.0, 79.0), (0.18, 84.0), (0.56, 86.0), (0.76, third + 12.0)] {
            p.hit("i_box", at, n, 2.0, -23.0, 0.3);
        }
        // the bells go up and out of sight
        for (i, n) in [79.0, 84.0, 86.0, 88.0 - down, 91.0, 96.0, 98.0, 100.0 - down, 103.0].iter().enumerate() {
            p.hit("i_glock", 0.82 + 0.092 * i as f32, *n, 1.6, -26.0 - 0.3 * i as f32, if i % 2 == 0 { -0.6 } else { 0.6 });
        }
        p.done(0.9)
    })
}

/// The end of a boss. He was recorded falling over at home: whatever keeps him up goes out of
/// him, and then his head hits the floor (`hit`). Out here he gets the floor first, all of it at
/// once; hangs in the air for as long as the picture holds him there (`gone`), working it out;
/// and only then does everything go out of him, like a balloon somebody let go of, on his way to
/// being a star.
pub fn boss_down(whole: &Take, hit: f32, gone: f32) -> Take {
    let cut = len(hit).min(whole.frames());
    let part = |from: usize, to: usize| Take { l: whole.l[from..to].to_vec(), r: whole.r[from..to].to_vec() };
    let floor = part(cut, whole.frames()).fade(0.002, 0.3);
    // smaller and smaller, and the pitch goes with the distance
    let wind = part(0, cut);
    let mut away = Take::new(1.7);
    let mut at = 0.0f32;
    for i in 0..away.frames() {
        let t = i as f32 / SR;
        let k = at as usize;
        if k + 3 >= wind.frames() {
            break;
        }
        let g = 2.6 * ramp(t, 0.012) * fall(t, 2.3) * (1.0 - ramp(t - 1.2, 0.5));
        for (to, from) in [(&mut away.l, &wind.l), (&mut away.r, &wind.r)] {
            to[i] = hermite(from[k.max(1) - 1], from[k], from[k + 1], from[k + 2], at.fract()) * g;
        }
        at += 1.22 - 0.62 * ramp(t, 1.4);
    }
    let mut t = Take::new(gone + 2.6);
    t.lay(&floor, 0.0, 1.0);
    t.lay(&away, gone, 1.0);
    t.fade(0.0, 0.3)
}

/// The joke's last word: the thing you hit is a star now. Two of the smallest teeth in the music
/// box and the rim of a glass, so high and so far off that you may have imagined them. (G, C and
/// D: they agree with every world, the happy ones and the others.)
pub fn twinkle(v: u32) -> Option<Take> {
    let (n, up) = [(103.0, 7.0), (108.0, 7.0), (110.0, 5.0)][v as usize % 3];
    let mut p = Page::new(1.1);
    p.put(Some(struck("i_box", n, 0.9, v)?), 0.0, -20.0, -0.3);
    p.hit("i_glock", 0.060, n + up, 0.9, -23.0, 0.3);
    Some(p.done(0.5))
}

/// The first four notes, G, E, D, C, each a good deal later than the last: the music box running
/// out underneath him. The fourth one hardly makes it.
pub fn death(minor: bool) -> Option<Take> {
    let of_the_box = bank().kit("i_box")?;
    let mut p = Page::new(7.4);
    let e = if minor { 75.0 } else { 76.0 };
    for (i, (at, n, sag, loud)) in [(0.0f32, 67.0f32, 0.0f32, -18.0f32), (0.62, e, 0.14, -18.5), (1.55, 74.0, 0.55, -20.0), (3.05, 72.0, 1.7, -22.5)].into_iter().enumerate() {
        // the pitch goes with the spring; the octave above it gives up first
        p.put(Some(of_the_box.slur(3.4, |t| n - sag * ramp(t, 2.4), |_| 1.0)), at, loud, -0.1);
        p.put(Some(of_the_box.slur(2.4, |t| n + 12.0 - 1.4 * sag * ramp(t, 1.8), |_| 1.0)), at, loud - 9.0 - 2.0 * i as f32, 0.3);
        if i % 2 == 0 {
            p.hit("i_timp", at, 36.0, 1.8, loud - 5.0, 0.0);
        }
    }
    for (n, pan, at) in [(48.0, 0.0, 0.4), (55.0, -0.5, 0.6), (60.0, 0.5, 1.6)] {
        p.put(held("i_oo", n, 3.6 - at * 0.4, 1.4, 0), at, -29.0, pan);
    }
    p.put(held("i_strings", 36.0, 3.4, 1.6, 0), 0.5, -30.0, 0.0);
    Some(p.done(1.4))
}

/// One coin lands on another, and in the ring of it, small, the rising fourth.
pub fn coin(v: u32) -> Option<Take> {
    let metal = any("coin", v)?;
    let mut p = Page::new(0.75);
    p.put(Some(metal), 0.0, -18.0, 0.0);
    p.hit("i_glock", 0.0, 91.0, 0.14, -27.0, -0.2);
    p.hit("i_glock", 0.065, 96.0, 0.6, -25.0, 0.2);
    Some(p.done(0.1))
}

/// The lid. It catches, creaks, gives; something inside starts to glitter, climbs, and stops one
/// note short. It is waiting for you to take it.
pub fn chest(v: u32) -> Option<Take> {
    let lid = any("chest", v)?;
    let long = lid.frames() as f32 / SR;
    let mut p = Page::new(long + 0.8);
    p.put(Some(lid), 0.0, -18.0, 0.0);
    // our own glitter over its own, in the key of the world, so the answer can be right
    for (i, n) in [79.0, 81.0, 83.0, 86.0, 88.0, 91.0, 93.0, 95.0].iter().enumerate() {
        let i = i as f32;
        p.hit("i_glock", 0.42 * long + 0.098 * i - 0.0035 * i * i, *n + 12.0, 0.6, -34.0 + 0.9 * i, if i as u32 % 2 == 0 { -0.45 } else { 0.45 });
    }
    Some(p.done(0.3))
}

/// Yours. The cork goes, and the note the chest was holding back lands on the home chord.
pub fn chest_pop(v: u32) -> Option<Take> {
    let cork = any("chestpop", v)?;
    let mut p = Page::new(1.8);
    p.put(Some(cork), 0.0, -18.0, 0.0);
    for (i, n) in [72.0, 79.0, 84.0, 91.0, 96.0].iter().enumerate() {
        p.hit("i_box", 0.050 + 0.030 * i as f32, *n, 1.6, -23.0 - 1.0 * i as f32, [0.0, -0.4, 0.4, -0.7, 0.7][i]);
    }
    Some(p.done(0.4))
}

/// A bronze bowl, and somebody humming into it: open fifths, no third, nobody's side taken.
pub fn shrine(v: u32) -> Option<Take> {
    let bowl = bank().kit("shrine")?;
    let mut p = Page::new(3.4);
    p.put(Some(bowl.strike(60.0, 3.2, v as usize)), 0.0, -17.0, 0.0);
    for (n, at, loud, pan) in [(48.0, 0.05, -26.0, 0.0), (55.0, 0.16, -27.0, -0.5), (60.0, 0.30, -27.0, 0.5)] {
        p.put(held("i_oo", n, 1.7, 0.9, 0), at, loud, pan);
    }
    Some(p.done(0.7))
}

/// Three fast bites and a swallow, and two soft notes up a fourth: the shoulders come down.
pub fn heal(v: u32) -> Option<Take> {
    let bites = any("munch", v)?;
    let long = bites.frames() as f32 / SR;
    let mut p = Page::new(long + 1.1);
    p.put(Some(bites), 0.0, -20.0, 0.0);
    for (at, n, loud) in [(0.0f32, 67.0f32, -24.0f32), (0.12, 72.0, -22.0), (0.24, [79.0, 76.0][v as usize % 2], -26.0)] {
        p.hit("i_box", 0.55 * long + at, n, 1.1, loud, 0.15);
    }
    Some(p.done(0.4))
}

/// DONG. He is carrying a church bell, and he is not a large man.
pub fn toll(v: u32) -> Option<Take> {
    let kit = bank().kit("i_bell")?;
    Some(kit.strike(67.0, 3.0, v as usize).fade(0.0, 0.9))
}
