//! WHAT IS IN HIS HAND, drawn small: the buttons of a pad and of a mouse, for the caps on the
//! glass (`caps.rs`). They are caps themselves, cream with an ink edge and a little depth under
//! them like the ones with letters on, and they are read at sixteen pixels: a shape that is
//! nobody else's, one solid thing in it, and nothing finer than a pixel at that size.
//!
//! No letters of any maker. The four buttons on the right are four dots with one of them filled:
//! he finds it with his thumb, whatever is printed on it. The two on each shoulder differ by their
//! shape, the low wide one and the long one.

use super::ink::*;
use super::patches::hue::*;
use crate::input::{Mark, Way};
use bevy::math::Vec2;

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// What is there and is not meant.
fn pale() -> Rgb {
    blend(CREAM, INK, 0.46)
}

/// A cap of this shape: ink all round and more of it underneath.
fn cap(b: &mut Board, shape: &dyn Fn(f32) -> Rings) {
    b.at(v(0.0, 3.0), Vec2::ONE, 0.0, |b| b.fill(&shape(0.0), INK));
    b.at(v(0.0, -2.0), Vec2::ONE, 0.0, |b| {
        b.fill(&shape(0.0), INK);
        b.solid_by(&shape(6.5), CREAM, blend(CREAM, CREAM_LOW, 0.8), v(-3.0, -5.0));
    });
}

/// A closed path, and the same with so much off its edge.
fn cut(path: &str, less: f32) -> Rings {
    let mut ring = pen(path, 2.0).remove(0).pts;
    // (where it closes it says one point twice, and a point has no edge to be moved in from)
    ring.dedup_by(|a, b| a.distance(*b) < 0.05);
    while ring.len() > 3 && ring[0].distance(ring[ring.len() - 1]) < 0.05 {
        ring.pop();
    }
    let n = ring.len();
    // (the paths run clockwise on the page, so inward is a quarter turn on from along)
    let inset = |i: usize| {
        let along = (ring[(i + 1) % n] - ring[(i + n - 1) % n]).normalize_or_zero();
        ring[i] + along.perp() * less
    };
    vec![(0..n).map(inset).collect()]
}

fn letter(b: &mut Board, w: Way, k: f32, c: Rgb) {
    let path = if w == Way::Left { "M-9 -18 L-9 16 L12 16" } else { "M-12 18 L-12 -16 L2 -16 C16 -16 16 3 2 3 L-12 3 M1 3 L13 18" };
    b.at(Vec2::ZERO, Vec2::splat(k), 0.0, |b| b.draw(path, 10.5, c));
}

/// The way as it is on a page.
fn to(w: Way) -> Vec2 {
    w.on_page()
}

/// A small solid arrowhead out from the middle.
fn arrow(b: &mut Board, w: Way, far: f32, c: Rgb) {
    let (d, side) = (to(w), to(w).perp());
    b.fill(&[vec![d * (far + 8.0), d * (far - 3.0) + side * 9.0, d * (far - 3.0) - side * 9.0]], c);
}

fn mouse(b: &mut Board, lit: Option<Mark>) {
    const BODY: &str = "M0 -45 C22 -45 31 -31 31 -10 L31 12 C31 34 20 46 0 46 C-20 46 -31 34 -31 12 L-31 -10 C-31 -31 -22 -45 0 -45 Z";
    cap(b, &|less| cut(BODY, less));
    let half = |b: &mut Board, side: f32| {
        b.within(&cut(BODY, 7.0), |b| b.fill(&[vec![v(0.0, -50.0), v(side * 50.0, -50.0), v(side * 50.0, -6.0), v(0.0, -6.0)]], INK));
    };
    match lit {
        Some(Mark::ClickLeft) => half(b, -1.0),
        Some(Mark::ClickRight) => half(b, 1.0),
        // (the two under his thumb)
        Some(Mark::ClickBack) => b.fill(&slab(v(-23.0, 14.0), v(9.0, 8.0), 4.0), INK),
        Some(Mark::ClickForward) => b.fill(&slab(v(-23.0, -3.0), v(9.0, 8.0), 4.0), INK),
        _ => {}
    }
    let wheel = lit == Some(Mark::ClickMiddle);
    b.draw("M-24 -6 L24 -6", 4.5, INK);
    if lit.is_none() || wheel {
        b.draw("M0 -40 L0 -6", 4.5, INK);
    }
    b.fill(&slab(v(0.0, -22.0), if wheel { v(9.0, 14.0) } else { v(5.5, 9.0) }, 6.0), if wheel { INK } else { blend(CREAM, INK, 0.55) });
}

pub fn draw(b: &mut Board, m: Mark) {
    let round = |r: f32| move |less: f32| disc(Vec2::ZERO, r - less);
    match m {
        Mark::Dot(w) => {
            cap(b, &round(46.0));
            b.at(v(0.0, -2.0), Vec2::ONE, 0.0, |b| {
                for o in Way::ALL.into_iter().filter(|o| *o != w) {
                    // (dark enough to be counted at 16 px: with one dot to be seen it is an eye)
                    b.fill(&disc(to(o) * 24.5, 9.0), pale());
                }
                b.fill(&disc(to(w) * 22.0, 14.5), INK);
            });
        }
        Mark::Bumper(w) => {
            // the wide one on top, rounded where the pad is
            const SHAPE: &str = "M-20 -31 L36 -31 C43 -31 46 -28 46 -21 L46 19 C46 27 43 30 36 30 L-36 30 C-43 30 -46 27 -46 19 L-46 -2 C-46 -20 -37 -31 -20 -31 Z";
            let shape = |less: f32| {
                let mut r = cut(SHAPE, less);
                if w == Way::Right {
                    r[0] = r[0].iter().rev().map(|p| v(-p.x, p.y)).collect();
                }
                r
            };
            cap(b, &shape);
            b.at(v(0.0, -2.0), Vec2::ONE, 0.0, |b| letter(b, w, 1.0, INK));
        }
        Mark::Trigger(w) => {
            // the long one behind it, that gives
            const SHAPE: &str = "M-24 -46 L24 -46 C32 -46 36 -42 36 -34 C37 -6 34 14 26 32 C21 43 12 47 0 47 C-12 47 -21 43 -26 32 C-34 14 -37 -6 -36 -34 C-36 -42 -32 -46 -24 -46 Z";
            cap(b, &|less| cut(SHAPE, less));
            b.at(v(0.0, -17.0), Vec2::ONE, 0.0, |b| letter(b, w, 1.0, INK));
            b.fill(&[vec![v(-13.0, 15.0), v(13.0, 15.0), v(0.0, 31.0)]], INK);
        }
        Mark::Stick(w) | Mark::Press(w) => {
            cap(b, &round(46.0));
            b.at(v(0.0, -2.0), Vec2::ONE, 0.0, |b| {
                let down = matches!(m, Mark::Press(_));
                if down {
                    b.fill(&disc(Vec2::ZERO, 27.0), INK);
                    letter(b, w, 0.80, CREAM);
                } else {
                    for o in Way::ALL {
                        arrow(b, o, 30.0, INK);
                    }
                    letter(b, w, 0.86, INK);
                }
            });
        }
        Mark::Cross(w) => {
            const SHAPE: &str = "M-16 -47 L16 -47 C19 -47 21 -45 21 -42 L21 -21 L42 -21 C45 -21 47 -19 47 -16 L47 16 C47 19 45 21 42 21 L21 21 L21 42 C21 45 19 47 16 47 L-16 47 C-19 47 -21 45 -21 42 L-21 21 L-42 21 C-45 21 -47 19 -47 16 L-47 -16 C-47 -19 -45 -21 -42 -21 L-21 -21 L-21 -42 C-21 -45 -19 -47 -16 -47 Z";
            cap(b, &|less| cut(SHAPE, less * 0.9));
            // (with an edge of cream left round it, or on a dark ground the cross has three arms)
            b.at(v(0.0, -2.0), Vec2::ONE, 0.0, |b| {
                let (d, side) = (to(w), to(w).perp().abs());
                b.fill(&slab(d * 21.5, d.abs() * 15.5 + side * 11.0, 3.5), INK);
            });
        }
        Mark::Menu => {
            cap(b, &|less| slab(Vec2::ZERO, v(46.0 - less, 34.0 - less), 30.0 - less));
            b.at(v(0.0, -2.0), Vec2::ONE, 0.0, |b| b.draw("M-21 -14 L21 -14 | M-21 1 L21 1 | M-21 16 L21 16", 8.5, INK));
        }
        Mark::View => {
            cap(b, &|less| slab(Vec2::ZERO, v(46.0 - less, 34.0 - less), 30.0 - less));
            b.at(v(0.0, -2.0), Vec2::ONE, 0.0, |b| {
                b.draw("M-23 -15 L6 -15 L6 7 L-23 7 Z", 6.5, INK);
                b.fill(&slab(v(9.0, 7.0), v(18.0, 14.0), 2.0), CREAM);
                b.draw("M-5 -3 L23 -3 L23 17 L-5 17 Z", 6.5, INK);
            });
        }
        Mark::Mode => {
            cap(b, &round(46.0));
            b.at(v(0.0, -2.0), Vec2::ONE, 0.0, |b| {
                b.draw("M-16 -14 C-28 2 -20 24 0 24 C20 24 28 2 16 -14", 9.0, INK);
                b.draw("M0 -28 L0 0", 9.0, INK);
            });
        }
        Mark::Mouse => mouse(b, None),
        Mark::ClickLeft | Mark::ClickRight | Mark::ClickMiddle | Mark::ClickBack | Mark::ClickForward => mouse(b, Some(m)),
    }
}
