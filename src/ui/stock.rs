//! STOCK: the materials the interface is made of, before anything is made of them.
//!
//! Paper with an ink edge and a hard little shadow, embossed label tape, the stitching round a
//! card, the rubber stamp, the glow and the snow. Pictures only: `kit.rs` turns them into
//! nodes. Everything is drawn at twice the size it is used at ([`FINE`]) on a 1280x720 screen,
//! so it still holds an edge at 4K. Nothing may reach the edge of its own picture (a self-check
//! looks): that edge is the node's, and goes in steps as soon as the thing lies at an angle, which
//! here is nearly always.
//!
//! What a palette may recolour (tape, card trims, glows) is drawn in greys and tinted by the
//! node that shows it: white comes out as the colour itself, grey as its shade, ink stays ink.

use super::ink::*;
use super::lettering::{self, Hand};
use super::patches::hue::*;
use bevy::math::Vec2;

/// Pixels to a UI unit.
pub const FINE: f32 = 2.0;

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// Repeatable odds and ends (never the game's own rng: this is wallpaper).
struct Dice(u32);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
    fn span(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.roll()
    }
}

/// A rounded box as somebody with scissors would cut it: never quite straight, never crooked
/// enough to notice.
pub fn cut_out(c: Vec2, half: Vec2, r: f32, wobble: f32, seed: f32) -> Rings {
    let ring = slab(c, half, r).remove(0);
    let mut out: Vec<Vec2> = Vec::new();
    let mut run = 0.0;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        let len = a.distance(b);
        let n = (len / 9.0).ceil().max(1.0) as usize;
        for k in 0..n {
            let p = a.lerp(b, k as f32 / n as f32);
            let s = run + len * k as f32 / n as f32;
            let out_way = (p - c).normalize_or_zero();
            out.push(p + out_way * wobble * ((s * 0.041 + seed).sin() * 0.6 + (s * 0.097 + seed * 2.3).sin() * 0.4));
        }
        run += len;
    }
    vec![out]
}

/// Specks and fibres: paper is never one colour.
fn grain(b: &mut Board, half: Vec2, n: usize, dice: &mut Dice) {
    for i in 0..n {
        let p = v(dice.span(-half.x, half.x), dice.span(-half.y, half.y));
        let a = dice.span(0.0, 6.28);
        let l = dice.span(0.6, 3.4);
        let c = if i % 3 == 0 { wash(0xFFFFFF, 0.55) } else { wash(BARK, dice.span(0.05, 0.13)) };
        b.fill(&fatten(&[p, p + Vec2::from_angle(a) * l], dice.span(0.25, 0.55)), c);
    }
}

/// Paper: a nine-slice. [`PAPER`] is how much of each side is corner, in pixels.
pub const PAPER: f32 = 52.0;
/// How far its shadow falls, UI units: the paper sits this much in from its right and bottom.
pub const DROP: Vec2 = Vec2::new(3.0, 4.0);

fn sheet_of(fill: Rgb, shade: Rgb, lines: bool) -> Board {
    let mut b = Board::new(256, 256, 128.0);
    let half = v(61.2, 60.7);
    let c = v(-1.5, -2.0);
    b.fill(&cut_out(c + DROP, half, 17.0, 0.7, 1.0), INK);
    b.fill(&cut_out(c, half, 17.0, 0.7, 1.0), INK);
    let inner = cut_out(c, half - 3.0, 14.0, 0.6, 1.0);
    b.fill(&inner, shade);
    // the lit part of the sheet: a darker lip shows along the bottom and right
    b.within(&inner, |b| b.fill(&cut_out(c + v(-1.3, -1.7), half - 3.0, 14.0, 0.6, 1.0), fill));
    if lines {
        let mut dice = Dice(7);
        b.within(&inner, |b| grain(b, half, 210, &mut dice));
    }
    b
}

pub fn paper() -> Board {
    sheet_of(CREAM, CREAM_LOW, true)
}

/// The same sheet in night colours: what a readout sits on when it must not glare.
pub fn slate() -> Board {
    sheet_of(0x2A2A55, 0x20204A, false)
}

/// Label tape: a nine-slice in greys. Glossy plastic, an ink edge, ends cut by hand.
pub const TAPE: Vec2 = Vec2::new(26.0, 26.0);

pub fn tape() -> Board {
    let mut b = Board::new(168, 72, 84.0);
    let end = |x: f32, s: f32| [v(x, -13.5), v(x + 1.6 * s, -6.0), v(x - 0.6 * s, 0.0), v(x + 1.2 * s, 7.0), v(x + 0.2 * s, 13.5)];
    let ring = |grow: f32| {
        let mut p: Vec<Vec2> = end(36.0, 1.0).to_vec();
        p.extend(end(-38.0, 1.0).into_iter().rev());
        fatten(&p.iter().copied().chain([p[0]]).collect::<Vec<_>>(), grow).into_iter().chain([p]).collect::<Vec<_>>()
    };
    let lay = |b: &mut Board, d: Vec2, grow: f32, c: Paint| b.at(d, Vec2::ONE, 0.0, |b| ring(grow).into_iter().for_each(|r| b.fill(&[r], c)));
    lay(&mut b, v(1.4, 1.6), 2.4, INK.into());
    lay(&mut b, v(0.0, 0.0), 2.4, INK.into());
    let face = ring(0.01).pop().map(|r| vec![r]).unwrap_or_default();
    b.fill(&face, 0xEDEDED);
    b.within(&face, |b| {
        // the roller leaves the edges low and a shine along the top
        b.fill(&slab(v(0.0, 12.4), v(60.0, 2.6), 0.0), 0xBDBDC6);
        b.fill(&slab(v(0.0, -9.4), v(60.0, 1.5), 0.0), 0xFFFFFF);
        b.fill(&slab(v(0.0, -13.2), v(60.0, 1.4), 0.0), 0xCFCFD6);
    });
    b
}

/// How much of the marker's line is its corners, pixels.
pub const LASSO: Vec2 = Vec2::new(44.0, 44.0);

/// A line drawn round something with a fat marker, in one go: its corners are not all alike, and
/// where it closes it has gone a little too far both ways.
pub fn lasso() -> Board {
    let mut b = Board::new(104, 104, 52.0);
    b.inked(2.1, INK, |b| {
        b.draw("M20.4 -25 C19.6 -12 20.2 -2 20 5 C19.8 15 15 20 4 20 L-9 20 C-16.5 20 -20 16 -20 8 L-20 -5 C-20 -15 -15 -20 -6 -20 L6 -20 C13 -20 19 -20.6 25 -22", 4.6, CREAM);
    });
    b
}

/// A card's size, UI units, and where its window sits (centre, half size) from the middle.
pub const CARD: Vec2 = Vec2::new(244.0, 372.0);
pub const WINDOW: (Vec2, Vec2) = (Vec2::new(0.0, -102.0), Vec2::new(94.0, 58.0));

/// The sheet every card is cut from: paper, with a window for the patch.
pub fn card() -> Board {
    let mut b = Board::new((CARD.x * FINE) as usize, (CARD.y * FINE) as usize, CARD.x);
    let half = CARD * 0.5 - v(5.0, 6.0);
    let c = v(-2.0, -2.5);
    b.fill(&cut_out(c + v(4.0, 5.5), half, 19.0, 1.0, 3.0), INK);
    b.fill(&cut_out(c, half, 19.0, 1.0, 3.0), INK);
    let inner = cut_out(c, half - 3.6, 15.5, 0.9, 3.0);
    b.fill(&inner, CREAM_LOW);
    b.within(&inner, |b| b.fill(&cut_out(c + v(-1.4, -1.8), half - 3.6, 15.5, 0.9, 3.0), CREAM));
    let mut dice = Dice(41);
    b.within(&inner, |b| grain(b, half, 900, &mut dice));
    b
}

/// How a rarity is sewn on: more work for the better ones, and something wrong with the
/// cursed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trim {
    Running,
    Double,
    Satin,
    Royal,
    Wound,
}

impl Trim {
    pub const ALL: [Trim; 5] = [Trim::Running, Trim::Double, Trim::Satin, Trim::Royal, Trim::Wound];
}

/// Walk a closed ring, calling `f` every `step` units with the point, the way along and the
/// distance walked.
fn along(ring: &[Vec2], step: f32, mut f: impl FnMut(Vec2, Vec2, f32)) {
    let len: f32 = (0..ring.len()).map(|i| ring[i].distance(ring[(i + 1) % ring.len()])).sum();
    let n = (len / step).round().max(1.0) as usize;
    let (mut i, mut run) = (0, 0.0);
    for k in 0..n {
        let want = len * k as f32 / n as f32;
        while i + 1 < ring.len() && run + ring[i].distance(ring[i + 1]) < want {
            run += ring[i].distance(ring[i + 1]);
            i += 1;
        }
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        f(a.lerp(b, ((want - run) / a.distance(b).max(1e-3)).clamp(0.0, 1.0)), (b - a).normalize_or_zero(), want);
    }
}

/// A card's stitching and the field in its window, in greys.
pub fn trim(t: Trim) -> Board {
    let mut b = Board::new((CARD.x * FINE) as usize, (CARD.y * FINE) as usize, CARD.x);
    let c = v(-2.0, -2.5);
    let half = CARD * 0.5 - v(5.0, 6.0) - 3.6;
    const MID: Rgb = 0xE2E2E2;
    const LOW: Rgb = 0x8E8E96;
    // the window: a field of flat thread, darker toward the bottom so the patch stands off it
    let (wc, wh) = WINDOW;
    let field = cut_out(wc + c * 0.4, wh, 12.0, 0.8, 5.0);
    b.fill(&cut_out(wc + c * 0.4, wh + 3.2, 14.5, 0.8, 5.0), INK);
    b.fill(&field, thread(0xB4B4BE, -0.75));
    b.within(&field, |b| {
        let at = wc + c * 0.4;
        match t {
            // rays for the ones worth stopping at
            Trim::Royal | Trim::Satin => {
                let n = if t == Trim::Royal { 16 } else { 10 };
                for i in 0..n {
                    b.at(at, Vec2::ONE, i as f32 / n as f32 * 6.2832 + 0.1, |b| {
                        let w = 150.0 * (3.1416 / n as f32 * 0.5).tan();
                        b.fill(&[vec![Vec2::ZERO, v(-w, -150.0), v(w, -150.0)]], thread(0xFAFAFA, -0.75));
                    });
                }
            }
            Trim::Wound => {
                for i in 0..5 {
                    b.fill(&fatten(&ring_at(at, 24.0 + 22.0 * i as f32, 0.10 * i as f32), 2.4), LOW);
                }
            }
            _ => b.fill(&disc(at, 47.0), thread(0xD6D6DE, -0.75)),
        }
        b.fill(&fatten(&cut_out(at + v(0.0, -2.0), wh + 1.5, 13.0, 0.8, 5.0).remove(0), 3.0), wash(INK, 0.16));
    });
    // the edge
    let inset = |d: f32| cut_out(c, half - d, (15.5 - d * 0.7).max(5.0), 0.9, 3.0).remove(0);
    let dash = |b: &mut Board, ring: &[Vec2], step: f32, len: f32, w: f32, lit: Rgb| {
        along(ring, step, |p, d, _| {
            b.fill(&fatten(&[p - d * len * 0.5 + v(0.5, 0.8), p + d * len * 0.5 + v(0.5, 0.8)], w * 0.5), LOW);
            b.fill(&fatten(&[p - d * len * 0.5, p + d * len * 0.5], w * 0.5), lit);
        });
    };
    let satin = |b: &mut Board, d: f32, w: f32| {
        b.fill(&fatten(&closed(inset(d + w * 0.5)), w * 0.5 + 1.6), INK);
        b.fill(&fatten(&closed(inset(d + w * 0.5)), w * 0.5), MID);
        along(&inset(d + w * 0.5), 4.6, |p, dir, _| {
            let n = dir.perp() * (w * 0.5 - 0.4);
            let (p0, p1) = (p - n + dir * 1.8, p + n - dir * 1.8);
            b.fill(&fatten(&[p0, p1], 1.15), LOW);
            b.fill(&fatten(&[p0 + v(-0.6, -0.6), p1 + v(-0.6, -0.6)], 0.75), 0xFFFFFF);
        });
    };
    match t {
        Trim::Running => dash(&mut b, &inset(7.0), 13.0, 6.5, 2.6, MID),
        Trim::Double => {
            dash(&mut b, &inset(5.0), 12.0, 7.0, 2.6, MID);
            dash(&mut b, &inset(10.0), 12.0, 7.0, 2.6, MID);
        }
        Trim::Satin => satin(&mut b, 0.8, 7.5),
        Trim::Royal => {
            satin(&mut b, 0.8, 8.5);
            dash(&mut b, &inset(14.5), 11.0, 6.0, 2.2, MID);
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let at = c + (half - 7.5) * v(sx, sy);
                b.at(at, Vec2::ONE, 0.18 * sx * sy, |b| {
                    b.inked(2.2, INK, |b| b.solid_by(&star(Vec2::ZERO, v(12.5, 6.0), 5, 0.0), 0xFFFFFF, 0xB8B8C0, v(-1.0, -1.2)));
                });
            }
        }
        Trim::Wound => {
            // sewn shut in a hurry
            let mut dice = Dice(5);
            along(&inset(7.0), 14.0, |p, d, _| {
                let n = d.perp();
                let (a, l) = (dice.span(-0.35, 0.35), dice.span(4.2, 6.4));
                let q = Vec2::from_angle(a).rotate(n) * l + d * 2.0;
                let r = Vec2::from_angle(-a).rotate(n) * l - d * 2.0;
                for (o, c) in [(v(0.5, 0.9), LOW), (Vec2::ZERO, MID)] {
                    b.fill(&fatten(&[p - q + o, p + q + o], 1.25), c);
                    b.fill(&fatten(&[p - r + o, p + r + o], 1.25), c);
                }
            });
            b.fill(&fatten(&closed(inset(7.0)), 0.7), LOW);
        }
    }
    b
}

fn closed(mut ring: Vec<Vec2>) -> Vec<Vec2> {
    ring.extend_from_within(..1);
    ring
}

fn ring_at(c: Vec2, r: f32, turn: f32) -> Vec<Vec2> {
    (0..=48).map(|i| i as f32 / 48.0 * 6.2832 + turn).map(|a| c + Vec2::from_angle(a) * r * (1.0 + 0.05 * (a * 5.0 + r).sin())).collect()
}

/// The back of a card, seen for a tenth of a second while it turns over.
pub fn card_back() -> Board {
    let mut b = Board::new((CARD.x * FINE) as usize, (CARD.y * FINE) as usize, CARD.x);
    let half = CARD * 0.5 - v(5.0, 6.0);
    let c = v(-2.0, -2.5);
    b.fill(&cut_out(c + v(4.0, 5.5), half, 19.0, 1.0, 3.0), INK);
    b.fill(&cut_out(c, half, 19.0, 1.0, 3.0), INK);
    let inner = cut_out(c, half - 3.6, 15.5, 0.9, 3.0);
    b.fill(&inner, CREAM);
    let cloth = cut_out(c, half - 12.0, 11.0, 0.9, 3.0);
    b.fill(&cloth, thread(0x2E5FA8, -0.75));
    b.within(&cloth, |b| {
        for i in 0..14 {
            for j in 0..20 {
                let p = v((i as f32 - 6.5) * 18.0 + if j % 2 == 0 { 9.0 } else { 0.0 }, (j as f32 - 9.5) * 19.0);
                b.fill(&star(p, v(3.0, 1.2), 4, 0.0), 0x5C8FD8);
            }
        }
    });
    b
}

// ------------------------------------------------------------------ words, cut into things

/// Set a word on the board in one of the three hands. `place` is given the distance along the
/// line and returns where the letter's foot goes and which way it leans; `size` is the height
/// of a capital. Returns the length of the line.
pub fn write(b: &mut Board, text: &str, hand: Hand, size: f32, pen_width: f32, gap: f32, paint: impl Into<Paint>, place: impl Fn(f32) -> (Vec2, f32)) -> f32 {
    let paint = paint.into();
    let k = size / 700.0;
    let mut x = 0.0;
    for ch in text.chars() {
        let Some(l) = lettering::letter(ch, hand) else {
            x += size * 0.42;
            continue;
        };
        let runs = pen(l.path, 2.3);
        let (lo, hi) = runs.iter().flat_map(|r| &r.pts).fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
        let wide = (hi - lo) * k;
        let (at, lean) = place(x + wide * 0.5);
        b.at(at, v(k, -k), lean, |b| {
            for r in &runs {
                let pts: Vec<Vec2> = r.pts.iter().map(|p| *p - v((lo + hi) * 0.5, 0.0)).collect();
                if r.fill {
                    b.fill(&[pts], paint);
                } else {
                    b.fill(&fatten(&pts, pen_width / k * 0.5 * r.fat), paint);
                }
            }
        });
        x += wide + pen_width + gap;
    }
    x - gap - pen_width
}

/// How long that line will be.
pub fn length(text: &str, hand: Hand, size: f32, pen_width: f32, gap: f32) -> f32 {
    let mut none = Board::new(1, 1, 1.0);
    write(&mut none, text, hand, size, pen_width, gap, INK, |_| (v(1e5, 1e5), 0.0))
}

/// The rubber stamp that says yes. (Whose approval it is, he never says.) White: tinted.
pub fn stamp() -> Board {
    let mut b = Board::new(256, 256, 128.0);
    let c = 0xFFFFFF;
    let ring = |r: f32| closed(oval(Vec2::ZERO, Vec2::splat(r)).remove(0));
    b.fill(&fatten(&ring(58.0), 2.6), c);
    b.fill(&fatten(&ring(37.0), 1.5), c);
    for (word, top) in [("TURTLE", true), ("APPROVED", false)] {
        let (size, fat, gap) = (11.5, 3.4, 2.6);
        let r = if top { 42.0 } else { 53.0 };
        let mid = length(word, Hand::Text, size, fat, gap) * 0.5;
        write(&mut b, word, Hand::Text, size, fat, gap, c, |x| {
            let a = (x - mid) / 47.0;
            if top { (v(a.sin(), -a.cos()) * r, a) } else { (v(a.sin(), a.cos()) * r, -a) }
        });
    }
    for s in [-1.0, 1.0] {
        b.fill(&star(v(47.5 * s, 0.0), v(4.4, 2.0), 5, 0.0), c);
    }
    // the turtle, from above
    let shell = pen("M0 -21 C15 -21 20 -10 20 2 C20 16 11 24 0 24 C-11 24 -20 16 -20 2 C-20 -10 -15 -21 0 -21 Z", 2.0).remove(0).pts;
    for (x, y, a) in [(-19.0, -11.0, -0.8), (19.0, -11.0, 0.8), (-17.0, 17.0, -2.3), (17.0, 17.0, 2.3)] {
        b.at(v(x, y), Vec2::ONE, a, |b| b.fill(&oval(v(0.0, -3.0), v(4.4, 7.0)), c));
    }
    b.fill(&oval(v(0.0, -26.5), v(7.0, 7.4)), c);
    b.fill(&fatten(&closed(shell.clone()), 1.4), c);
    b.within(&[shell], |b| {
        for path in ["M0 -11 L10 -5 L10 7 L0 13 L-10 7 L-10 -5 Z", "M0 -11 L0 -26 | M10 -5 L22 -12 | M10 7 L22 13 | M0 13 L0 26 | M-10 7 L-22 13 | M-10 -5 L-22 -12"] {
            b.draw(path, 2.6, c);
        }
    });
    b
}

/// The bang behind a big number, in greys.
pub fn burst() -> Board {
    let mut b = Board::new(192, 192, 100.0);
    b.inked(3.4, INK, |b| b.fill(&star(Vec2::ZERO, v(44.0, 29.0), 11, 0.1), 0xFFFFFF));
    b.fill(&star(Vec2::ZERO, v(31.0, 20.0), 11, 0.25), 0xD2D2D8);
    b
}

/// Light, going out from a point. White, tinted.
pub fn rays() -> (u32, u32, Vec<u8>) {
    const N: usize = 320;
    let mut out = Vec::with_capacity(N * N * 4);
    for y in 0..N {
        for x in 0..N {
            let p = (v(x as f32, y as f32) + 0.5) / N as f32 * 2.0 - 1.0;
            let r = p.length().max(1e-3);
            // twelve of them, soft at the sides and gone before the edge of the picture
            let u = (p.y.atan2(p.x) / 6.2832 * 12.0 + 12.0).fract();
            let side = (0.235 - (u - 0.5).abs()) * r * 6.2832 / 12.0 * N as f32 * 0.5;
            let k = (side * 0.5 + 0.5).clamp(0.0, 1.0) * (1.0 - r).max(0.0).powf(0.85);
            out.extend([255, 255, 255, (k * 255.0) as u8]);
        }
    }
    (N as u32, N as u32, out)
}

/// A television with nothing on, seen only out of the corners of the eyes: the middle of the
/// glass is where he is looking, and noise over that would be noise over the game.
pub fn snow(seed: u32) -> (u32, u32, Vec<u8>) {
    let (w, h) = (320usize, 180usize);
    let mut n = seed | 1;
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            n ^= n << 13;
            n ^= n >> 17;
            n ^= n << 5;
            let p = v((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32) * 2.0 - 1.0;
            let r = (p.x.abs().powf(3.0) + p.y.abs().powf(3.0)).powf(1.0 / 3.0);
            let k = ((r - 0.62) / 0.55).clamp(0.0, 1.0);
            let lit = (n >> 24) as f32 / 255.0;
            // fewer flecks as well as fainter ones towards the middle
            let a = if lit > 1.0 - 0.6 * k { k * k * (0.35 + 0.65 * lit) } else { 0.0 };
            out.extend([255, 255, 255, (a * 255.0) as u8]);
        }
    }
    (w as u32, h as u32, out)
}

/// Dark at the edges of the glass and clear in the middle, 16:9. White, tinted; the alpha is
/// the picture.
pub fn edges() -> (u32, u32, Vec<u8>) {
    let (w, h) = (192usize, 108usize);
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let p = v((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32) * 2.0 - 1.0;
            // a visor's opening, not a television's
            let r = (p.x.abs().powf(3.4) + p.y.abs().powf(3.4)).powf(1.0 / 3.4);
            let k = ((r - 0.74) / 0.44).clamp(0.0, 1.0);
            out.extend([255, 255, 255, (k * k * (3.0 - 2.0 * k) * 255.0) as u8]);
        }
    }
    (w as u32, h as u32, out)
}
