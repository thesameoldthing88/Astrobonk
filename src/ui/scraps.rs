//! SCRAPS: the small drawn things that lie about the front of house and are nobody's icon: a
//! tick, a pin, an arrow out of the margin. Drawn at boot with the same pen as everything else
//! (`ink`), white where they are meant to be tinted.

use super::ink::{disc, fatten, pen, slab, wash, Board};
use super::logo::picture;
use super::patches::hue::*;
use super::stock::cut_out;
use bevy::prelude::*;

#[derive(Resource, Clone)]
pub struct Scraps {
    /// White. A felt pen, in a good mood.
    pub tick: Handle<Image>,
    /// White. From the margin to what is meant.
    pub arrow: Handle<Image>,
    /// White. Once round something.
    pub ring: Handle<Image>,
    /// A push pin.
    pub pin: Handle<Image>,
    /// Brass, screwed into the wall.
    pub hook: Handle<Image>,
    /// Holds a panel to a wall, or a strap to a shelf.
    pub screw: Handle<Image>,
    /// White. The back of a book, for binding in any cloth.
    pub spine: Handle<Image>,
    /// White. A tape going back.
    pub rewind: Handle<Image>,
    /// What comes out of a till: [`TILL`] units across, torn along the top, no end to it below.
    pub till: Handle<Image>,
}

/// How wide the till's paper is, and how much of the picture is the torn edge.
pub const TILL: f32 = 560.0;
const TORN: f32 = 26.0;

impl FromWorld for Scraps {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        let mut hang = |b: Board| images.add(picture(&b));
        Self { tick: hang(tick()), arrow: hang(arrow()), ring: hang(ring()), pin: hang(pin()), hook: hang(hook()), screw: hang(screw()), spine: hang(spine()), rewind: hang(rewind()), till: hang(till()) }
    }
}

/// Everything here but the till's paper, which has no end.
pub(super) fn cuttings() -> [(&'static str, Board); 8] {
    [("tick", tick()), ("arrow", arrow()), ("ring", ring()), ("pin", pin()), ("hook", hook()), ("screw", screw()), ("spine", spine()), ("rewind", rewind())]
}

/// `units` square, at so many pixels to the unit.
fn sheet(w: f32, h: f32, fine: f32) -> Board {
    Board::new((w * fine) as usize, (h * fine) as usize, w)
}

fn tick() -> Board {
    let mut b = sheet(40.0, 40.0, 3.0);
    b.draw("M-13 1 C-9 4 -6 8 -4 12 C0 0 7 -10 15 -15", 6.0, 0xFFFFFF);
    b
}

fn arrow() -> Board {
    let mut b = sheet(90.0, 60.0, 3.0);
    b.draw("M-38 -16 C-20 -24 14 -18 30 12", 4.2, 0xFFFFFF);
    b.draw("M13 9 C20 13 26 15 32 16 C33 8 34 2 37 -5", 4.2, 0xFFFFFF);
    b
}

fn ring() -> Board {
    let mut b = sheet(120.0, 60.0, 3.0);
    b.draw("M34 -22 C8 -30 -54 -24 -55 0 C-56 24 0 28 28 24 C58 18 60 -10 34 -20 C22 -25 4 -26 -12 -23", 3.4, 0xFFFFFF);
    b
}

fn pin() -> Board {
    let v = Vec2::new;
    let mut b = sheet(44.0, 44.0, 3.0);
    // its shadow, the needle, the head
    b.fill(&fatten(&[v(-9.0, 14.0), v(8.0, 11.0)], 4.0), wash(INK, 0.28));
    b.inked(2.6, INK, |b| {
        b.draw("M-1 3 L-9 14", 2.4, STEEL);
        b.solid_by(&disc(v(1.0, 1.0), 8.6), PINK, PINK_LOW, v(-1.6, -2.4));
        b.fill(&fatten(&[v(2.4, -1.0), v(6.0, -6.0)], 4.6), PINK);
        b.solid_by(&disc(v(7.4, -8.0), 7.0), 0xFFA9C8, PINK, v(-1.4, -2.0));
    });
    b.fill(&disc(v(5.2, -10.4), 1.9), 0xFFFFFF);
    b
}

fn hook() -> Board {
    let v = Vec2::new;
    let mut b = sheet(40.0, 40.0, 3.0);
    b.inked(2.8, INK, |b| {
        b.solid_by(&disc(v(0.0, -8.0), 7.4), BRASS, 0x9A6A2E, v(-1.4, -2.0));
        b.draw("M0 -7 C1 0 1 5 0 9 C-1 14 -8 14 -9 8", 4.6, BRASS);
    });
    b.draw("M-2.6 -10.6 L2.6 -5.4", 1.8, INK);
    b
}

fn screw() -> Board {
    let v = Vec2::new;
    let mut b = sheet(34.0, 34.0, 3.0);
    b.fill(&disc(v(1.0, 2.0), 13.0), wash(INK, 0.45));
    b.inked(2.8, INK, |b| b.solid_by(&disc(Vec2::ZERO, 11.4), STEEL, STEEL_LOW, v(-2.0, -3.0)));
    b.at(Vec2::ZERO, Vec2::ONE, 0.62, |b| {
        b.draw("M-6.5 0 L6.5 0 | M0 -6.5 L0 6.5", 3.0, INK);
    });
    b
}

/// Tinted by multiplying, so the ink stays ink and the light on it stays light.
fn spine() -> Board {
    let v = Vec2::new;
    let mut b = sheet(68.0, 204.0, 3.0);
    b.fill(&cut_out(v(0.0, 0.0), v(32.9, 100.9), 8.0, 0.7, 3.0), INK);
    let cover = cut_out(v(0.0, 0.0), v(29.9, 97.9), 6.0, 0.6, 3.0);
    b.solid_by(&cover, 0xFFFFFF, 0xC4C4D8, v(-4.0, -2.0));
    b.within(&cover, |b| {
        // a light down the round of it
        b.fill(&fatten(&[v(-19.0, -88.0), v(-19.0, 88.0)], 2.6), wash(0xFFFFFF, 0.75));
        // the bands it is sewn on
        for y in [-93.0, -36.5, 63.0, 92.0] {
            b.fill(&slab(v(0.0, y + 2.6), v(34.0, 2.6), 0.0), wash(INK, 0.30));
            b.fill(&slab(v(0.0, y), v(34.0, 2.4), 0.0), wash(0xFFFFFF, 0.55));
        }
    });
    b
}

fn rewind() -> Board {
    let mut b = sheet(92.0, 60.0, 3.0);
    for x in [-20.0, 17.0] {
        b.at(Vec2::new(x, 0.0), Vec2::ONE, 0.0, |b| {
            let t = pen("M-14 0 C-14 -4 11 -19 14 -17 C17 -15 17 15 14 17 C11 19 -14 4 -14 0 Z", 2.0).remove(0).pts;
            b.fill(&fatten(&t.iter().copied().chain([t[0]]).collect::<Vec<_>>(), 5.4), INK);
            b.fill(&[t.clone()], INK);
            b.fill(&fatten(&t.iter().copied().chain([t[0]]).collect::<Vec<_>>(), 1.6), 0xFFFFFF);
            b.fill(&[t], 0xFFFFFF);
        });
    }
    b
}

fn till() -> Board {
    let v = Vec2::new;
    let (w, h) = (TILL * 0.5 - 4.0, 44.0);
    let mut b = sheet(TILL, h * 2.0, 2.0);
    // the teeth of whatever it was torn off on
    let n = 46;
    let mut ring: Vec<Vec2> = (0..=n * 2).map(|i| v(-w + i as f32 * w / n as f32, if i % 2 == 0 { -h + 15.0 } else { -h + 7.0 })).collect();
    ring.extend([v(w, h + 20.0), v(-w, h + 20.0)]);
    let closed: Vec<Vec2> = ring.iter().copied().chain([ring[0]]).collect();
    b.at(v(4.0, 5.0), Vec2::ONE, 0.0, |b| b.fill(&fatten(&closed, 2.6), wash(INK, 0.55)));
    b.fill(&fatten(&closed, 3.0), INK);
    b.fill(&[ring], CREAM);
    b
}

impl Scraps {
    /// A length of it, however long: the torn edge keeps its size and the rest is let out.
    pub fn receipt(&self) -> ImageNode {
        let edge = Vec2::new(12.0, TORN);
        ImageNode {
            image: self.till.clone(),
            image_mode: NodeImageMode::Sliced(TextureSlicer {
                border: BorderRect { min_inset: edge * 2.0, max_inset: Vec2::new(24.0, 8.0) },
                center_scale_mode: SliceScaleMode::Stretch,
                sides_scale_mode: SliceScaleMode::Stretch,
                max_corner_scale: 0.5,
            }),
            ..default()
        }
    }
}
