//! TYPEFACE: real TrueType fonts, made at boot out of the pen strokes in `lettering.rs`.
//!
//! | face      | what for                                                              |
//! |-----------|-----------------------------------------------------------------------|
//! | `DISPLAY` | titles, the clock, damage numbers, buttons: fat, soft, slightly wobbly |
//! | `TEXT`    | everything you read: open and plain from 13 px up. The app's default   |
//! | `TAPE`    | the raised capitals of a label maker, set wide                         |
//! | `MILO`    | his handwriting                                                        |
//!
//! `DISPLAY` and `TEXT` also come in an INK cut: the same letters with the same advances,
//! `Cut::ink` fatter all round. Set the ink behind the colour and you have sticker lettering
//! that reads over a white moon and a black sky alike (`kit::sticker` does it for you).
//!
//! **How a letter is made.** Its strokes are laid into a distance field (soft at the joins,
//! like poured letters), the field is cut at zero for the letter and further out for its ink,
//! and the cut edge becomes the control polygon of a TrueType outline, whose quadratics round
//! it off. One field, two cuts, so the two can never disagree. The room on either side of a
//! letter is measured from its edge so that every pair holds about the same white, figures get
//! one width (clocks must not jitter), and pairs that would gape (`To`, `AV`) are kerned.
//!
//! Nothing here knows about the engine: it is bytes in, bytes out, and the smoke parses the
//! result (`self_check`).

use super::ink::pen;
use super::lettering::{self, Hand, Letter, Lines};
use bevy::math::Vec2;
use std::collections::HashMap;

/// Units to the em.
const EM: f32 = 1000.0;
/// The field's cell, and how far apart the points of an outline are.
const CELL: f32 = 10.0;
const STEP: f32 = 17.0;
/// Every face shares these, so a line of capitals sits dead centre in its line box and two
/// faces on one line share a baseline.
const ASCENT: i16 = 900;
const DESCENT: i16 = -200;

/// How a face turns pen strokes into letters.
pub struct Cut {
    pub name: &'static str,
    pub hand: Hand,
    /// Half the pen, across; and how much thinner it is down than across.
    pub pen: f32,
    pub flat: f32,
    pub cap: f32,
    pub xh: f32,
    pub asc: f32,
    pub desc: f32,
    pub wide: f32,
    /// How square a bowl is: the exponent of a superellipse (2 is an ellipse).
    pub square: f32,
    /// How far strokes melt into each other where they meet.
    pub melt: f32,
    /// How far the hand wanders, and how much it leans (sideways per up).
    pub wobble: f32,
    pub lean: f32,
    /// White beside an upright stem.
    pub gap: f32,
    /// How much fatter the ink cut is, all round (0: there is none).
    pub ink: f32,
}

pub const DISPLAY: Cut = Cut {
    name: "Bonk Display",
    hand: Hand::Display,
    pen: 86.0,
    flat: 0.84,
    cap: 700.0,
    xh: 545.0,
    asc: 745.0,
    desc: -190.0,
    wide: 1.06,
    square: 2.4,
    melt: 28.0,
    wobble: 9.0,
    lean: 0.0,
    gap: 49.0,
    ink: 64.0,
};

pub const TEXT: Cut = Cut {
    name: "Bonk Text",
    hand: Hand::Text,
    pen: 46.0,
    flat: 0.90,
    cap: 700.0,
    xh: 515.0,
    asc: 745.0,
    desc: -200.0,
    wide: 0.98,
    square: 2.12,
    melt: 10.0,
    wobble: 0.0,
    lean: 0.0,
    gap: 72.0,
    ink: 96.0,
};

pub const TAPE: Cut = Cut {
    name: "Bonk Tape",
    hand: Hand::Text,
    pen: 50.0,
    flat: 1.0,
    cap: 700.0,
    xh: 540.0,
    asc: 720.0,
    desc: -160.0,
    wide: 0.90,
    square: 2.7,
    melt: 14.0,
    wobble: 6.0,
    lean: 0.0,
    gap: 108.0,
    ink: 0.0,
};

pub const MILO: Cut = Cut {
    name: "Milo Hand",
    hand: Hand::Milo,
    pen: 37.0,
    flat: 1.0,
    cap: 670.0,
    xh: 455.0,
    asc: 730.0,
    desc: -210.0,
    wide: 0.90,
    square: 1.95,
    melt: 6.0,
    wobble: 15.0,
    lean: 0.07,
    gap: 50.0,
    ink: 0.0,
};

/// How wide every letter of a cut is, in ems.
pub type Widths = HashMap<char, f32>;

/// The files of one cut: the letters, and their ink if the cut has any.
pub struct Made {
    pub front: Vec<u8>,
    pub ink: Option<Vec<u8>>,
    pub widths: Widths,
}

// ------------------------------------------------------------------ the pen

struct Stroke {
    pts: Vec<Vec2>,
    /// The pen's size at every point, as a share of the face's.
    fat: Vec<f32>,
    fill: bool,
    knock: bool,
}

/// A steady pseudo-random number in -1..1.
fn chance(seed: u32, i: i32, j: i32) -> f32 {
    let mut h = seed ^ (i as u32).wrapping_mul(0x9E37_79B1) ^ (j as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) & 0xFFFF) as f32 / 32767.5 - 1.0
}

/// Smooth noise over the glyph, about one wave per letter: a hand that wanders, not one that
/// shakes.
fn drift(seed: u32, p: Vec2) -> Vec2 {
    let q = p / 260.0;
    let (i, j) = (q.x.floor(), q.y.floor());
    let f = q - Vec2::new(i, j);
    let u = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let at = |s: u32| {
        let c = |a: i32, b: i32| chance(seed.wrapping_add(s), i as i32 + a, j as i32 + b);
        let (lo, hi) = (c(0, 0) + (c(1, 0) - c(0, 0)) * u.x, c(0, 1) + (c(1, 1) - c(0, 1)) * u.x);
        lo + (hi - lo) * u.y
    };
    Vec2::new(at(11), at(977))
}

impl Cut {
    /// Move a drawing coordinate onto this face's lines, for a pen of half-height `h`.
    fn line(&self, lines: Lines, y: f32, h: f32) -> f32 {
        let on = |stops: &[(f32, f32)]| {
            let last = stops.len() - 1;
            if y <= stops[0].0 {
                return stops[0].1 + (y - stops[0].0);
            }
            if y >= stops[last].0 {
                return stops[last].1 + (y - stops[last].0);
            }
            let k = stops.iter().position(|s| y < s.0).unwrap_or(last).max(1);
            let (a, b) = (stops[k - 1], stops[k]);
            a.1 + (b.1 - a.1) * (y - a.0) / (b.0 - a.0)
        };
        match lines {
            Lines::Tall => on(&[(0.0, h), (700.0, self.cap - h)]),
            Lines::Small => on(&[(-200.0, self.desc + h), (0.0, h), (500.0, self.xh - h), (740.0, self.asc - h)]),
        }
    }

    /// Follow a pen path. `place` puts a drawing coordinate on the page, given the pen's
    /// half-height there.
    fn trace(&self, path: &str, place: &dyn Fn(Vec2, f32) -> Vec2) -> Vec<Stroke> {
        pen(path, self.square)
            .into_iter()
            .map(|r| Stroke {
                pts: r.pts.iter().map(|p| place(*p, self.pen * self.flat * r.fat)).collect(),
                fat: vec![r.fat; r.pts.len()],
                fill: r.fill,
                knock: r.knock,
            })
            .collect()
    }

    /// The strokes of one character, on the page but not yet spaced.
    fn strokes(&self, c: char) -> Option<(Vec<Stroke>, Lines)> {
        if let Some((_, base, accent)) = lettering::DRESSED.iter().find(|d| d.0 == c) {
            let (mut out, lines) = self.strokes(*base)?;
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for p in out.iter().flat_map(|s| &s.pts) {
                (lo, hi) = (lo.min(p.x), hi.max(p.x));
            }
            let mid = (lo + hi) * 0.5;
            let path = lettering::ACCENTS.iter().find(|a| a.0 == *accent)?.1;
            let small = Cut { pen: self.pen * 0.82, ..*self };
            let half = small.pen * self.flat;
            let top = match lines {
                Lines::Tall => self.cap,
                Lines::Small => self.xh,
            };
            let floor = *accent == ',';
            let foot = if floor { half * 0.4 } else { top + half + 26.0 };
            out.extend(small.trace(path, &|p, _| Vec2::new(mid + p.x * self.wide, foot + p.y * 0.9)).into_iter().map(|mut s| {
                s.fat.iter_mut().for_each(|f| *f *= 0.82);
                s
            }));
            return Some((out, lines));
        }
        let Letter { lines, path } = lettering::letter(c, self.hand)?;
        let seed = (c as u32).wrapping_mul(2_654_435_761) ^ 0x5EED;
        // signs and figures stand straight; letters were put down one at a time
        let tilt = if c.is_alphabetic() { self.wobble * 0.0024 * chance(seed, 3, 1) } else { 0.0 };
        let place = |p: Vec2, h: f32| {
            let q = Vec2::new(p.x * self.wide, self.line(lines, p.y, h));
            let q = q + drift(seed, q) * self.wobble;
            Vec2::new(q.x + (q.y - 300.0) * (self.lean + tilt), q.y - q.x * tilt)
        };
        let mut out = self.trace(path, &place);
        if self.hand == Hand::Milo {
            // a felt pen: it lands heavy, travels light, and lifts off
            for s in &mut out {
                let n = s.pts.len().max(2) as f32 - 1.0;
                for (i, f) in s.fat.iter_mut().enumerate() {
                    let t = i as f32 / n;
                    *f *= 1.10 - 0.26 * (t * std::f32::consts::PI).sin().max(0.0).powf(0.7) * (0.6 + 0.4 * t) - 0.10 * t;
                }
            }
        }
        Some((out, lines))
    }
}

// ------------------------------------------------------------------ the field

struct Field {
    w: usize,
    h: usize,
    at: Vec2,
    d: Vec<f32>,
}

const FAR: f32 = 1.0e6;

/// Lay the strokes into a distance field: below zero is ink.
fn field(cut: &Cut, strokes: &[Stroke]) -> Field {
    let reach = cut.pen * 1.9 + cut.ink + 3.0 * CELL;
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for p in strokes.iter().flat_map(|s| &s.pts) {
        (lo, hi) = (lo.min(*p), hi.max(*p));
    }
    let at = ((lo - reach) / CELL).floor() * CELL;
    let size = ((hi + reach - at) / CELL).ceil();
    let (w, h) = (size.x as usize + 1, size.y as usize + 1);
    let mut d = vec![FAR; w * h];
    // the pen is an ellipse: measure in a space where it is round
    let squash = Vec2::new(1.0, 1.0 / cut.flat);
    let mut one = vec![FAR; w * h];
    for s in strokes {
        one.fill(FAR);
        for (seg, fat) in s.pts.windows(2).zip(s.fat.windows(2)) {
            let (a, b) = (seg[0], seg[1]);
            let (ra, rb) = (fat[0] * cut.pen, fat[1] * cut.pen);
            let far = ra.max(rb) + cut.ink + 2.5 * CELL;
            let (l, u) = (((a.min(b) - far - at) / CELL).floor().max(Vec2::ZERO), ((a.max(b) + far - at) / CELL).ceil());
            let ab = (b - a) * squash;
            let len2 = ab.length_squared().max(1e-6);
            for j in l.y as usize..=(u.y as usize).min(h - 1) {
                let y = (at.y + j as f32 * CELL - a.y) * squash.y;
                for i in l.x as usize..=(u.x as usize).min(w - 1) {
                    let p = Vec2::new(at.x + i as f32 * CELL - a.x, y);
                    let t = (p.dot(ab) / len2).clamp(0.0, 1.0);
                    let v = (p - ab * t).length() - (ra + (rb - ra) * t);
                    let c = &mut one[j * w + i];
                    if v < *c {
                        *c = v;
                    }
                }
            }
        }
        if s.fill {
            for j in 0..h {
                let y = at.y + j as f32 * CELL;
                // where the shape's edge crosses this row
                let mut xs: Vec<f32> = s.pts.windows(2).filter(|e| (e[0].y > y) != (e[1].y > y)).map(|e| e[0].x + (e[1].x - e[0].x) * (y - e[0].y) / (e[1].y - e[0].y)).collect();
                xs.sort_by(f32::total_cmp);
                for span in xs.chunks_exact(2) {
                    for i in 0..w {
                        let x = at.x + i as f32 * CELL;
                        if x > span[0] && x < span[1] {
                            one[j * w + i] = -one[j * w + i].abs().min(200.0) - 2.0 * cut.pen * s.fat[0];
                        }
                    }
                }
            }
        }
        if s.knock {
            for (g, v) in d.iter_mut().zip(&one) {
                *g = g.max(-*v);
            }
        } else {
            for (g, v) in d.iter_mut().zip(&one) {
                let k = (cut.melt - (*g - *v).abs()).max(0.0);
                *g = g.min(*v) - k * k / (4.0 * cut.melt.max(1.0));
            }
        }
    }
    Field { w, h, at, d }
}

impl Field {
    /// The closed edges of everything below `iso`, solid ground on the right-hand side (which
    /// is the way TrueType likes them).
    fn edges(&self, iso: f32) -> Vec<Vec<Vec2>> {
        let (w, h) = (self.w, self.h);
        let v = |i: usize, j: usize| self.d[j * w + i] - iso;
        const NONE: u32 = u32::MAX;
        let mut next = vec![NONE; 2 * w * h];
        let (flat, up) = (|i: usize, j: usize| j * w + i, |i: usize, j: usize| w * h + j * w + i);
        for j in 0..h - 1 {
            for i in 0..w - 1 {
                let c = [v(i, j), v(i + 1, j), v(i + 1, j + 1), v(i, j + 1)];
                let bits = c.iter().enumerate().fold(0, |b, (k, x)| if *x < 0.0 { b | 1 << k } else { b });
                if bits == 0 || bits == 15 {
                    continue;
                }
                let (bot, right, top, left) = (flat(i, j), up(i + 1, j), flat(i, j + 1), up(i, j));
                let mut go = |a: usize, b: usize| next[b] = a as u32;
                let joined = c.iter().sum::<f32>() < 0.0;
                match bits {
                    1 => go(bot, left),
                    2 => go(right, bot),
                    3 => go(right, left),
                    4 => go(top, right),
                    5 if joined => {
                        go(bot, right);
                        go(top, left);
                    }
                    5 => {
                        go(bot, left);
                        go(top, right);
                    }
                    6 => go(top, bot),
                    7 => go(top, left),
                    8 => go(left, top),
                    9 => go(bot, top),
                    10 if joined => {
                        go(left, bot);
                        go(right, top);
                    }
                    10 => {
                        go(right, bot);
                        go(left, top);
                    }
                    11 => go(right, top),
                    12 => go(left, right),
                    13 => go(bot, right),
                    _ => go(left, bot),
                }
            }
        }
        let point = |e: usize| {
            let vertical = e >= w * h;
            let k = e % (w * h);
            let (i, j) = (k % w, k / w);
            let (a, b) = (v(i, j), if vertical { v(i, j + 1) } else { v(i + 1, j) });
            let t = (a / (a - b)).clamp(0.0, 1.0);
            let step = if vertical { Vec2::Y } else { Vec2::X };
            self.at + (Vec2::new(i as f32, j as f32) + step * t) * CELL
        };
        let mut out = Vec::new();
        for start in 0..next.len() {
            if next[start] == NONE {
                continue;
            }
            let (mut e, mut ring) = (start, Vec::new());
            while next[e] != NONE {
                ring.push(point(e));
                e = std::mem::replace(&mut next[e], NONE) as usize;
            }
            if ring.len() > 5 {
                out.push(ring);
            }
        }
        out
    }

    /// For each row, how far in from the left and from the right the ink starts.
    fn sides(&self, x0: f32, x1: f32) -> Vec<(f32, f32, f32)> {
        (0..self.h)
            .map(|j| {
                let row = &self.d[j * self.w..(j + 1) * self.w];
                let edge = |i: usize, k: usize| self.at.x + (i as f32 + (k as f32 - i as f32) * (row[i] / (row[i] - row[k]))) * CELL;
                let l = row.iter().position(|d| *d < 0.0).map(|i| if i == 0 { self.at.x } else { edge(i - 1, i) });
                let r = row.iter().rposition(|d| *d < 0.0).map(|i| if i + 1 == self.w { x1 } else { edge(i + 1, i) });
                (self.at.y + j as f32 * CELL, l.map_or(FAR, |x| x - x0), r.map_or(FAR, |x| x1 - x))
            })
            .collect()
    }
}

// ------------------------------------------------------------------ the letters

struct Glyph {
    c: char,
    advance: f32,
    front: Vec<Vec<Vec2>>,
    ink: Vec<Vec<Vec2>>,
    /// White from the left edge and to the right edge of its box, by row of `CELL` from -300.
    white: Vec<(f32, f32)>,
}

/// Points evenly along a closed edge: the control polygon of its outline.
fn even(ring: &[Vec2]) -> Vec<Vec2> {
    let n = ring.len();
    let len: f32 = (0..n).map(|i| ring[i].distance(ring[(i + 1) % n])).sum();
    let m = (len / STEP).round().max(6.0) as usize;
    let mut out = Vec::with_capacity(m);
    let (mut i, mut run) = (0, 0.0);
    for k in 0..m {
        let want = len * k as f32 / m as f32;
        while run + ring[i % n].distance(ring[(i + 1) % n]) < want {
            run += ring[i % n].distance(ring[(i + 1) % n]);
            i += 1;
        }
        let (a, b) = (ring[i % n], ring[(i + 1) % n]);
        out.push(a.lerp(b, ((want - run) / a.distance(b).max(1e-4)).clamp(0.0, 1.0)));
    }
    out
}

const ROWS: usize = 120;
const ROW0: f32 = -300.0;

fn glyph(cut: &Cut, c: char) -> Option<Glyph> {
    let (strokes, lines) = cut.strokes(c)?;
    let f = field(cut, &strokes);
    let front = f.edges(0.0);
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for p in front.iter().flatten() {
        (lo, hi) = (lo.min(*p), hi.max(*p));
    }
    // ---- the white it carries: the mean of how far its sides fall back, but only so far
    let sides = f.sides(lo.x, hi.x);
    let top = if lines == Lines::Tall { cut.cap } else { cut.xh };
    let (mut z0, mut z1) = (lo.y.max(0.0), hi.y.min(top));
    if z1 - z0 < top * 0.45 {
        (z0, z1) = (lo.y, hi.y);
    } else {
        (z0, z1) = (0.0, top);
    }
    let deep = cut.gap * 1.9;
    let zone: Vec<_> = sides.iter().filter(|s| s.0 >= z0 && s.0 <= z1).collect();
    let mean = |f: &dyn Fn(&(f32, f32, f32)) -> f32| zone.iter().map(|s| f(s).min(deep)).sum::<f32>() / zone.len().max(1) as f32;
    let (fall_l, fall_r) = (mean(&|s| s.1), mean(&|s| s.2));
    let bear = |fall: f32| (cut.gap - fall * 0.72).max(cut.gap * -0.10);
    let (l, r) = (bear(fall_l), bear(fall_r));
    let advance = (l + (hi.x - lo.x) + r).round();
    let shift = Vec2::new(l - lo.x, 0.0);
    let mut white = vec![(FAR, FAR); ROWS];
    for (y, a, b) in &sides {
        let k = ((y - ROW0) / CELL).round();
        if k >= 0.0 && (k as usize) < ROWS && *a < FAR {
            white[k as usize] = (a + l, b + r);
        }
    }
    let laid = |rings: Vec<Vec<Vec2>>| rings.iter().map(|r| even(r).into_iter().map(|p| p + shift).collect()).collect();
    Some(Glyph { c, advance, front: laid(front), ink: laid(backing(cut, &f)), white })
}

/// The ink behind a letter: a die-cut sticker has no holes in it, so its counters are inked
/// solid. That is also what keeps a cream 8 an 8 in front of a cream moon.
fn backing(cut: &Cut, f: &Field) -> Vec<Vec<Vec2>> {
    if cut.ink <= 0.0 {
        return Vec::new();
    }
    let turn = |r: &Vec<Vec2>| (0..r.len()).map(|i| r[i].perp_dot(r[(i + 1) % r.len()])).sum::<f32>();
    let mut rings = f.edges(cut.ink);
    rings.retain(|r| turn(r) < 0.0);
    rings
}

/// What a missing character looks like: a blank label. (Nothing in the game should ask for
/// one: the smoke checks every string the content tables hold.)
fn blank(cut: &Cut) -> Glyph {
    let f = field(cut, &cut.trace("W0.5 | M60 0 L340 0 L340 640 L60 640 Z", &|p, h| Vec2::new(p.x, cut.line(Lines::Tall, p.y, h))));
    let laid = |rings: Vec<Vec<Vec2>>| rings.iter().map(|r| even(r)).collect();
    Glyph { c: '\0', advance: 400.0, front: laid(f.edges(0.0)), ink: laid(backing(cut, &f)), white: vec![(FAR, FAR); ROWS] }
}

/// Pull pairs together that would leave a hole between them.
fn kerning(cut: &Cut, glyphs: &[Glyph]) -> Vec<(u16, u16, i16)> {
    let plays = |g: &&(usize, &Glyph)| g.1.c.is_alphabetic() || ".,-'’\"”:;!?".contains(g.1.c);
    let all: Vec<(usize, &Glyph)> = glyphs.iter().enumerate().collect();
    // each right-hand letter's edge, as seen by something a little above or below it
    let eased: Vec<(usize, Vec<f32>)> = all
        .iter()
        .filter(plays)
        .map(|(i, g)| {
            let n = g.white.len();
            let row = |k: usize| (-6i32..=6).filter_map(|o| g.white.get((k as i32 + o).max(0) as usize).map(|w| w.0 + (o * o) as f32 * 1.1)).fold(FAR, f32::min);
            (*i, (0..n).map(row).collect())
        })
        .collect();
    let mut out = Vec::new();
    for (i, a) in all.iter().filter(plays) {
        for (j, b) in &eased {
            let near = a.white.iter().zip(b).map(|(a, b)| a.1 + b).fold(FAR, f32::min);
            // letters that never face each other (a T and a full stop) still meet at an angle
            let near = near.min(cut.gap * 6.0);
            let slack = near - cut.gap * 2.15;
            let k = (slack * 0.62).min(cut.gap * 1.9).round();
            if k >= 7.0 {
                out.push((*i as u16, *j as u16, -k as i16));
            }
        }
    }
    out.sort_unstable();
    out
}

// ------------------------------------------------------------------ the file

#[derive(Default)]
struct Bytes(Vec<u8>);

impl Bytes {
    fn u8(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }
    fn u16(&mut self, v: u16) -> &mut Self {
        self.0.extend(v.to_be_bytes());
        self
    }
    fn i16(&mut self, v: i16) -> &mut Self {
        self.0.extend(v.to_be_bytes());
        self
    }
    fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend(v.to_be_bytes());
        self
    }
    fn many(&mut self, v: &[u16]) -> &mut Self {
        v.iter().for_each(|x| {
            self.u16(*x);
        });
        self
    }
}

/// One glyph's outline as TrueType stores it. Every point but the first of a ring is a
/// control point: the curve runs through the middles between them.
fn glyf(rings: &[Vec<Vec2>]) -> (Vec<u8>, [i16; 4], usize) {
    let mut pts: Vec<(i16, i16, bool)> = Vec::new();
    let mut ends = Vec::new();
    for r in rings {
        let on = |p: Vec2| (p.x.round() as i16, p.y.round() as i16);
        let first = on((r[0] + r[r.len() - 1]) * 0.5);
        pts.push((first.0, first.1, true));
        pts.extend(r.iter().map(|p| (on(*p).0, on(*p).1, false)));
        ends.push(pts.len() as u16 - 1);
    }
    let mut b = [i16::MAX, i16::MAX, i16::MIN, i16::MIN];
    for (x, y, _) in &pts {
        b = [b[0].min(*x), b[1].min(*y), b[2].max(*x), b[3].max(*y)];
    }
    if pts.is_empty() {
        return (Vec::new(), [0; 4], 0);
    }
    let mut o = Bytes::default();
    o.i16(rings.len() as i16);
    b.iter().for_each(|v| {
        o.i16(*v);
    });
    o.many(&ends).u16(0);
    let (mut xs, mut ys) = (Bytes::default(), Bytes::default());
    let (mut px, mut py) = (0i16, 0i16);
    for (x, y, on) in &pts {
        let mut flag = u8::from(*on);
        for (d, out, short, same) in [(x - px, &mut xs, 2u8, 16u8), (y - py, &mut ys, 4, 32)] {
            if d == 0 {
                flag |= same;
            } else if d.abs() < 256 {
                flag |= short | if d > 0 { same } else { 0 };
                out.u8(d.unsigned_abs() as u8);
            } else {
                out.i16(d);
            }
        }
        (px, py) = (*x, *y);
        o.u8(flag);
    }
    o.0.extend(xs.0);
    o.0.extend(ys.0);
    while o.0.len() % 4 != 0 {
        o.u8(0);
    }
    (o.0, b, pts.len())
}

/// Searching hints every sorted table carries.
fn search(n: u16, size: u16) -> [u16; 3] {
    let e = 15 - n.max(1).leading_zeros() as u16;
    let r = size << e;
    [r, e, (n * size).wrapping_sub(r)]
}

fn file(name: &str, glyphs: &[Glyph], kern: &[(u16, u16, i16)], ink: bool) -> Vec<u8> {
    let n = glyphs.len() as u16;
    let (mut glyf_t, mut loca, mut hmtx) = (Vec::new(), Bytes::default(), Bytes::default());
    let mut bbox = [i16::MAX, i16::MAX, i16::MIN, i16::MIN];
    let (mut most_pts, mut most_rings, mut widest) = (0, 0, 0u16);
    for g in glyphs {
        loca.u32(glyf_t.len() as u32);
        let rings = if ink { &g.ink } else { &g.front };
        let (bytes, b, pts) = glyf(rings);
        glyf_t.extend(bytes);
        if pts > 0 {
            bbox = [bbox[0].min(b[0]), bbox[1].min(b[1]), bbox[2].max(b[2]), bbox[3].max(b[3])];
        }
        (most_pts, most_rings) = (most_pts.max(pts), most_rings.max(rings.len()));
        widest = widest.max(g.advance as u16);
        hmtx.u16(g.advance as u16).i16(b[0]);
    }
    loca.u32(glyf_t.len() as u32);

    // ---- cmap: runs of neighbouring characters are runs of neighbouring glyphs, because the
    // glyphs were made in character order
    let mut runs: Vec<(u32, u32, u16)> = Vec::new();
    for (i, g) in glyphs.iter().enumerate().skip(1) {
        let c = g.c as u32;
        match runs.last_mut() {
            Some(r) if r.1 + 1 == c => r.1 = c,
            _ => runs.push((c, c, i as u16)),
        }
    }
    let low: Vec<_> = runs.iter().filter(|r| r.1 < 0xFFFF).collect();
    let seg = low.len() as u16 + 1;
    let mut four = Bytes::default();
    four.many(&[4, 16 + 8 * seg, 0, seg * 2]).many(&search(seg, 2));
    low.iter().for_each(|r| {
        four.u16(r.1 as u16);
    });
    four.many(&[0xFFFF, 0]);
    low.iter().for_each(|r| {
        four.u16(r.0 as u16);
    });
    four.u16(0xFFFF);
    low.iter().for_each(|r| {
        four.u16(r.2.wrapping_sub(r.0 as u16));
    });
    four.u16(1);
    (0..seg).for_each(|_| {
        four.u16(0);
    });
    let mut cmap = Bytes::default();
    cmap.many(&[0, 2, 3, 1]).u32(20).many(&[3, 10]).u32(20 + four.0.len() as u32);
    cmap.0.extend(&four.0);
    cmap.many(&[12, 0]).u32(16 + 12 * runs.len() as u32).u32(0).u32(runs.len() as u32);
    for r in &runs {
        cmap.u32(r.0).u32(r.1).u32(r.2 as u32);
    }

    let mut head = Bytes::default();
    head.u32(0x0001_0000).u32(0x0001_0000).u32(0).u32(0x5F0F_3CF5).u16(0x000B).u16(EM as u16);
    head.u32(0).u32(0).u32(0).u32(0);
    bbox.iter().for_each(|v| {
        head.i16(*v);
    });
    head.many(&[0, 8, 2, 1, 0]);

    let mut hhea = Bytes::default();
    hhea.u32(0x0001_0000).i16(ASCENT).i16(DESCENT).i16(0).u16(widest).i16(bbox[0]).i16(0).i16(bbox[2]);
    hhea.many(&[1, 0, 0, 0, 0, 0, 0, 0, n]);

    let mut maxp = Bytes::default();
    maxp.u32(0x0001_0000).many(&[n, most_pts as u16, most_rings as u16, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0]);

    let mut os2 = Bytes::default();
    os2.many(&[4, 500, 400, 5, 0, 650, 600, 0, 75, 650, 600, 0, 350, 60, 330, 0]);
    os2.0.extend([0u8; 10]);
    os2.u32(3).u32(0).u32(0).u32(0);
    os2.0.extend(b"BONK");
    // (regular, and the line metrics here are the ones to use)
    os2.many(&[0x40 | 0x80, 32, 0xFFFF]).i16(ASCENT).i16(DESCENT).i16(0).u16(ASCENT as u16).u16(-DESCENT as u16);
    os2.u32(1).u32(0).many(&[500, 700, 0, 32, 1]);

    let mut post = Bytes::default();
    post.u32(0x0003_0000).u32(0).i16(-120).i16(55).u32(0).u32(0).u32(0).u32(0).u32(0);

    let post_name: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let entries: [(u16, &str); 5] = [(1, name), (2, "Regular"), (3, &post_name), (4, name), (6, &post_name)];
    let (mut names, mut text) = (Bytes::default(), Bytes::default());
    names.many(&[0, entries.len() as u16, 6 + 12 * entries.len() as u16]);
    for (id, s) in entries {
        let from = text.0.len() as u16;
        s.encode_utf16().for_each(|u| {
            text.u16(u);
        });
        names.many(&[3, 1, 0x0409, id, text.0.len() as u16 - from, from]);
    }
    names.0.extend(text.0);

    let mut pairs = Bytes::default();
    let m = kern.len() as u16;
    pairs.many(&[0, 1, 0, 14 + 6 * m, 1, m]).many(&search(m, 6));
    for (a, b, k) in kern {
        pairs.u16(*a).u16(*b).i16(*k);
    }

    let mut tables: Vec<(&[u8; 4], Vec<u8>)> = vec![
        (b"OS/2", os2.0),
        (b"cmap", cmap.0),
        (b"glyf", glyf_t),
        (b"head", head.0),
        (b"hhea", hhea.0),
        (b"hmtx", hmtx.0),
        (b"kern", pairs.0),
        (b"loca", loca.0),
        (b"maxp", maxp.0),
        (b"name", names.0),
        (b"post", post.0),
    ];
    let sum = |b: &[u8]| b.chunks(4).fold(0u32, |s, c| s.wrapping_add(c.iter().enumerate().fold(0, |v, (i, x)| v | (*x as u32) << (24 - 8 * i))));
    let mut out = Bytes::default();
    let count = tables.len() as u16;
    out.u32(0x0001_0000).u16(count).many(&search(count, 16));
    let mut at = 12 + 16 * tables.len();
    let mut head_at = 0;
    for (tag, data) in &mut tables {
        out.0.extend(*tag);
        out.u32(sum(data)).u32(at as u32).u32(data.len() as u32);
        if *tag == b"head" {
            head_at = at;
        }
        while data.len() % 4 != 0 {
            data.push(0);
        }
        at += data.len();
    }
    for (_, data) in &tables {
        out.0.extend(data);
    }
    let whole = 0xB1B0_AFBAu32.wrapping_sub(sum(&out.0));
    out.0[head_at + 8..head_at + 12].copy_from_slice(&whole.to_be_bytes());
    out.0
}

/// Every character a face holds, in the order its glyphs are filed.
pub fn repertoire() -> Vec<char> {
    let mut all: Vec<char> = lettering::DRAWN.chars().chain(lettering::DRESSED.iter().map(|d| d.0)).chain([' ', '\u{a0}']).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// Make the files of one cut.
pub fn make(cut: &Cut) -> Made {
    let mut glyphs = vec![blank(cut)];
    for c in repertoire() {
        if c == ' ' || c == '\u{a0}' {
            let advance = (cut.gap * 1.5 + 150.0 * cut.wide).round();
            glyphs.push(Glyph { c, advance, front: Vec::new(), ink: Vec::new(), white: vec![(FAR, FAR); ROWS] });
        } else if let Some(g) = glyph(cut, c) {
            glyphs.push(g);
        }
    }
    // figures share one width, so a clock stands still while it runs
    let wide = glyphs.iter().filter(|g| g.c.is_ascii_digit()).map(|g| g.advance).fold(0.0, f32::max);
    for g in glyphs.iter_mut().filter(|g| g.c.is_ascii_digit()) {
        let shift = Vec2::X * ((wide - g.advance) * 0.5).round();
        g.front.iter_mut().chain(&mut g.ink).flatten().for_each(|p| *p += shift);
        g.advance = wide;
    }
    let kern = kerning(cut, &glyphs);
    Made {
        front: file(cut.name, &glyphs, &kern, false),
        ink: (cut.ink > 0.0).then(|| file(&format!("{} Ink", cut.name), &glyphs, &kern, true)),
        widths: glyphs.iter().map(|g| (g.c, g.advance / EM)).collect(),
    }
}

/// Make every face at once, one thread each: it is a tenth of a second's work, and boot is
/// waiting.
pub fn make_all() -> [Made; 4] {
    std::thread::scope(|s| {
        let jobs = [&DISPLAY, &TEXT, &TAPE, &MILO].map(|c| s.spawn(move || make(c)));
        jobs.map(|j| j.join().unwrap_or(Made { front: Vec::new(), ink: None, widths: Widths::new() }))
    })
}

/// Characters of `text` that would draw as a blank label.
pub fn missing(text: &str) -> Vec<char> {
    use std::sync::OnceLock;
    static HELD: OnceLock<HashMap<char, ()>> = OnceLock::new();
    let held = HELD.get_or_init(|| repertoire().into_iter().map(|c| (c, ())).collect());
    text.chars().filter(|c| *c != '\n' && !held.contains_key(c)).collect()
}
