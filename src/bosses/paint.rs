//! What is painted of a fight, and what it throws up. Everything here reads the fight (`Fight`,
//! `Part`) and never touches it, on the host and on a joiner's machine alike.
//!
//! What hurts is laid down by `peril::threat`, off the very shape that hurts. Here is what that
//! does not know: light, and what stands in its way; holes; the wall of a court; a heart; and what
//! flies about when something the size of a house comes down.
//!
//! The rule of the colours holds here as everywhere: teeth and the danger colour are a place to get
//! out of, a clean line in a cool or a warm white is a place to stand.

mod ice;

use super::cosmonaut as him;
use super::threat::along;
use super::*;
use crate::bits::{Bit, Bits, Shape as Form, CREAM, WHITE_HOT};
use crate::content::planets::PlanetKind;
use crate::fx::Shake;
use crate::peril::{self, Paper, Taste, BRIGHT, INK};
use crate::planet::{PropCollider, PropColliders};
use crate::player::LocalPlayer;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// The shade, and the light of a picture tube: what is cool is not going to hurt you.
const COOL: Vec3 = Vec3::new(0.10, 0.24, 0.58);
const TUBE: Vec3 = Vec3::new(0.60, 0.84, 1.10);
/// A light somebody left on for you.
const WARM: Vec3 = Vec3::new(1.55, 1.02, 0.46);

fn ease(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// The same colour, as something of it glows: its other shades come up, and it stays itself.
fn glowing(col: Vec3, k: f32) -> Vec3 {
    let top = col.max_element().max(1.0e-4);
    (col / top).max(Vec3::ZERO).powf(1.0 - k) * top
}

fn hash(i: usize, k: u32) -> f32 {
    crate::bits::hash(i as u32 * 97 + 13, k)
}

/// A place on a strip that leaves `from` along `way`: metres along it, metres to its right.
fn beside(planet: &CurrentPlanet, from: Vec3, way: Vec3, s: f32, off: f32) -> Vec3 {
    let across = way.cross(from).normalize_or(Vec3::X);
    (sphere::offset_dir(from, way, s, planet.radius) + across * off / planet.radius).normalize()
}

fn on_ground(planet: &CurrentPlanet, dir: Vec3, up: f32) -> Vec3 {
    dir * (planet.surface(dir) + up)
}

// ─── light, and what stands in its way ──────────────────────────────────────

/// What a lamp that stands still does not reach. For every direction from it, and every so many
/// metres out, how much taller a man would have to be to be lit there (below nought: he is). It is
/// `Ground::shade` for all of them at once, worked out when the lamp has moved.
#[derive(Default)]
pub struct Dark {
    lamp: Option<(PlanetKind, Vec3, f32)>,
    x: Vec3,
    z: Vec3,
    radius: f32,
    cells: Vec<f32>,
}

impl Dark {
    const ROUND: usize = 256;
    const OUT: usize = 46;
    const STEP: f32 = 0.78;

    fn from(&mut self, ground: Ground, at: Vec3, lamp: f32) {
        let planet = ground.planet;
        if self.lamp.is_some_and(|(kind, was, high)| kind == planet.kind && was.distance(at) * planet.radius < 0.04 && high == lamp) {
            return;
        }
        (self.x, self.z) = sphere::tangent_frame(at);
        (self.lamp, self.radius) = (Some((planet.kind, at, lamp)), planet.radius);
        let from = planet.surface(at) + lamp;
        let far = Self::STEP * Self::OUT as f32;
        let rocks: Vec<&PropCollider> = ground.rocks.iter().filter(|c| c.height >= threat::COVER && sphere::arc_dist(at, c.dir, planet.radius) < far).collect();
        self.cells.clear();
        for a in 0..Self::ROUND {
            let a = a as f32 / Self::ROUND as f32 * TAU;
            let way = self.x * a.cos() + self.z * a.sin();
            let stones: Vec<(f32, f32)> = rocks
                .iter()
                .filter_map(|c| {
                    let (s, off) = along(at, way, c.dir, planet.radius);
                    (off.abs() < c.radius && s > c.radius).then(|| (s, planet.surface(c.dir) + c.height))
                })
                .collect();
            let mut steepest = f32::MIN;
            for i in 1..=Self::OUT {
                let s = i as f32 * Self::STEP;
                let high = planet.surface(sphere::offset_dir(at, way, s, planet.radius));
                for (on, top) in stones.iter().filter(|(on, _)| *on > s - Self::STEP - 0.2 && *on <= s - 0.2) {
                    steepest = steepest.max((top - from) / on);
                }
                self.cells.push(((steepest - (high + threat::CHEST - from) / s) * s).max(-9.0));
                steepest = steepest.max((high - 0.05 - from) / s);
            }
        }
    }

    /// 0 in the light, 1 in the shade, and a hand's breadth of dusk between them.
    fn at(&self, dir: Vec3) -> f32 {
        let Some((_, at, _)) = self.lamp else { return 0.0 };
        let far = sphere::arc_dist(at, dir, self.radius) / Self::STEP - 1.0;
        let flat = dir - at * dir.dot(at);
        let a = (flat.dot(self.z).atan2(flat.dot(self.x)) / TAU).rem_euclid(1.0) * Self::ROUND as f32;
        let cell = |a: usize, i: usize| self.cells[(a % Self::ROUND) * Self::OUT + i.min(Self::OUT - 1)];
        let (a0, i0) = (a.floor(), far.max(0.0).floor());
        let (u, v) = (a - a0, (far - i0).clamp(0.0, 1.0));
        let (a0, i0) = (a0 as usize, i0 as usize);
        let row = |i: usize| cell(a0, i) * (1.0 - u) + cell(a0 + 1, i) * u;
        ease((row(i0) * (1.0 - v) + row(i0 + 1) * v) / 0.24 + 0.5)
    }
}

/// The Judge's light where it lies on the ground: it burns where it falls, and it is cool and clean
/// where something is in its way.
#[allow(clippy::too_many_arguments)]
fn lamplight(b: &mut Bits, planet: &CurrentPlanet, dark: &Dark, (at, way): (Vec3, Vec3), (start, long, half): (f32, f32, f32), (t, here): (f32, bool), turns: f32, taste: &Taste) {
    let (hot, deep) = (b.danger * BRIGHT, b.danger * 1.05);
    const COLS: usize = 7;
    const STEP: f32 = 0.5;
    let rows = ((long - start) / STEP) as usize;
    let half = if here { half } else { half * (0.28 + 0.72 * t) };
    // what it does to a piece of ground: the colour, and how much of it
    let lit = |s: f32, off: f32| {
        let shade = dark.at(beside(planet, at, way, s, off));
        let end = 1.0 - ease((s - long + 5.0) / 5.0) * 0.7;
        let core = 1.0 - (off / half).abs().powi(2);
        let burn = if here { 0.50 + 0.24 * core } else { 0.16 + 0.24 * t };
        let col = if here { glowing(hot, 0.28 + 0.36 * core * core) } else { deep };
        (col.lerp(COOL, shade), (burn * (1.0 - shade) + 0.34 * shade) * end)
    };
    let (ink, thick) = if taste.contrast { (Vec3::ONE * 1.6, 0.16) } else { (INK, 0.09) };
    for c in 0..COLS {
        let edge = |c: usize| half * (2.0 * c as f32 / COLS as f32 - 1.0);
        let (w0, w1) = (edge(c), edge(c + 1));
        b.floor((0..=rows).map(|i| {
            let s = start + i as f32 * STEP;
            let corner = |w: f32| {
                let (col, alpha) = lit(s, w);
                (on_ground(planet, beside(planet, at, way, s, w), 0.11), col, alpha)
            };
            [corner(w0), corner(w1)]
        }));
    }
    // its two edges, only where there is light to have an edge
    for side in [-1.0f32, 1.0] {
        let leads = here && side * turns > 0.0;
        let line = if leads { 0.26 } else { 0.12 };
        for (w, wide, col, k) in [(half, thick, ink, 0.75), (half - line, line, if leads { WHITE_HOT * 1.1 } else { hot }, if here { 1.0 } else { 0.35 + 0.65 * t })] {
            b.floor((0..=rows).map(|i| {
                let s = start + i as f32 * STEP;
                let on = |w: f32| beside(planet, at, way, s, side * w);
                let k = k * (1.0 - dark.at(on(w)));
                [(on_ground(planet, on(w), 0.13), col, k), (on_ground(planet, on(w + wide), 0.13), col, k)]
            }));
        }
        // which way round it is going to go
        if side * turns > 0.0 {
            let march = if taste.calm { 0.5 } else { (taste.clock * 1.6).fract() };
            for (i, s) in [7.0f32, 13.0, 19.0].into_iter().enumerate() {
                for lane in 0..2 {
                    let out = half + 0.7 + (lane as f32 + march) * 1.7;
                    let k = (1.0 - (lane as f32 + march - 0.9).abs() / 1.1).clamp(0.0, 1.0) * (1.0 - 0.18 * i as f32);
                    let wide = 0.75;
                    for (grow, col, alpha) in [(0.08, ink, 0.6), (0.0, hot, 0.95)] {
                        let row = |u: f32| {
                            let back = out - u.abs() * 0.75;
                            let on = |o: f32| on_ground(planet, beside(planet, at, way, s + u * (wide + grow), side * o), 0.12);
                            [(on(back - grow), col, alpha * k), (on(back + 0.36 + grow), col, alpha * k)]
                        };
                        b.floor([row(-1.0), row(0.0), row(1.0)]);
                    }
                }
            }
        }
    }
}

/// The light itself, from his lens to where it comes down: three coats of it one inside the other,
/// the way one paints a lighthouse. Whatever is in its way, there it ends.
#[allow(clippy::too_many_arguments)]
fn light(b: &mut Bits, planet: &CurrentPlanet, dark: &Dark, (at, way): (Vec3, Vec3), (long, half): (f32, f32), (t, here): (f32, bool)) {
    let from = planet.surface_point(at) + sphere::frame_quat(at, way) * (horde::bosses::lamp() * BossKind::Anubot.def().scale);
    let across = way.cross(at).normalize_or(Vec3::X);
    let hot = b.danger * BRIGHT;
    // (thin while he only looks for you, and then it bursts open)
    let (wide, thick) = if here { (1.0, 1.0) } else { (0.28 + 0.72 * t, 0.22 + 0.38 * t) };
    const SHEETS: [f32; 8] = [4.2, 6.0, 8.2, 11.0, 14.5, 19.0, 25.0, 32.0];
    const N: usize = 6;
    for (size, col, alpha) in [(1.0, b.danger * 1.15, 0.12), (0.60, hot, 0.14), (0.24, WHITE_HOT, 0.26)] {
        for s in SHEETS {
            let left = (1.0 - s / (long * 1.1)).max(0.0);
            b.pane((0..=N).map(|i| {
                let u = 2.0 * i as f32 / N as f32 - 1.0;
                let on = beside(planet, at, way, s, u * half * wide * size);
                let k = alpha * thick * (1.0 - dark.at(on));
                [(from + across * (u * 0.42 * size), col, k), (on_ground(planet, on, 0.2), col, k * 0.55 * left)]
            }));
        }
    }
}

/// Light from over the horizon, right across the face of the world, and the one strip of shade in
/// it. It runs along the ground like wind through grass, and stops at him.
#[allow(clippy::too_many_arguments)]
fn flood(b: &mut Bits, planet: &CurrentPlanet, pole: Vec3, (at, way): (Vec3, Vec3), (half, long): (f32, f32), (t, here): (f32, bool), left: f32, taste: &Taste) {
    let (hot, deep) = (b.danger * BRIGHT, b.danger * 1.05);
    let fire = glowing(hot, 0.45);
    const REACH: f32 = 34.0;
    let spot = |s: f32, off: f32, up: f32| on_ground(planet, beside(planet, at, way, s, off), up);
    let burn = if here { 0.52 } else { 0.05 + 0.22 * t * t };
    let last = if taste.calm || here { 0.0 } else { (1.0 - left / 0.16).clamp(0.0, 1.0) * 0.3 };
    let wash = |s: f32, off: f32| {
        let far = (s * s + off * off).sqrt() / REACH;
        ((burn + last) * (1.0 - ease((far - 0.55) / 0.45)), if here { fire } else { deep })
    };
    let lay = |b: &mut Bits, (w0, w1): (f32, f32), (s0, s1): (f32, f32)| {
        let n = ((s1 - s0) / 2.2).ceil().max(1.0) as usize;
        b.floor((0..=n).map(|i| {
            let s = s0 + (s1 - s0) * i as f32 / n as f32;
            [w0, w1].map(|w| {
                let (alpha, col) = wash(s, w);
                (spot(s, w, 0.10), col, alpha)
            })
        }));
    };
    let lanes = [half, 4.6, 7.2, 10.4, 14.4, 19.4, 26.0, REACH];
    for side in [-1.0f32, 1.0] {
        for w in lanes.windows(2) {
            lay(b, (side * w[0], side * w[1]), (-REACH, REACH));
        }
    }
    lay(b, (-half, half), (-REACH, -0.6));
    lay(b, (-half, half), (long, REACH));
    // the wind of it
    let speed = if taste.calm { 3.0 } else { 34.0 };
    for i in 0..58 {
        let off = (hash(i, 1) - 0.5) * 2.0 * REACH * 0.86;
        let run = (hash(i, 2) + taste.clock * speed / (REACH * 2.0) * (0.7 + 0.6 * hash(i, 3))).fract();
        let (head, tail) = ((run * 2.0 - 1.0) * REACH, 3.0 + 5.0 * hash(i, 4));
        let (mut a, mut z) = (head - tail, head);
        // (it stops at him, and does not begin again until his shadow ends)
        if off.abs() < half + 0.1 {
            if head < long {
                z = z.min(-0.8);
            } else {
                a = a.max(long);
            }
        }
        if z - a < 0.3 {
            continue;
        }
        let k = (1.0 - ease((off.hypot(head) / REACH - 0.6) / 0.4)) * if here { 0.95 } else { 0.12 + 0.55 * t };
        let wide = if here { 0.13 } else { 0.07 };
        b.floor((0..=3).map(|j| {
            let fade = j as f32 / 3.0;
            let (s, w) = (a + (z - a) * fade, wide * (0.3 + 0.7 * fade));
            [(spot(s, off - w, 0.14), hot.lerp(WHITE_HOT, 0.5), k * fade), (spot(s, off + w, 0.14), hot.lerp(WHITE_HOT, 0.5), k * fade)]
        }));
    }
    // It comes from up there, over the edge of the world: a fan of it to either side of him, and
    // where he stands a gap.
    let eye = planet.surface_point(pole) + pole * crate::horde::figures::EYE_HIGH;
    let toward_us = (planet.surface_point(at) - eye).normalize_or(way);
    let from = eye + toward_us * 2.6;
    let across = way.cross(at).normalize_or(Vec3::X);
    let breath = |i: usize| if taste.calm { 1.0 } else { 0.78 + 0.22 * (taste.clock * (2.3 + 0.7 * hash(i, 61)) + i as f32 * 2.4).sin() };
    let strong = if here { 0.30 } else { 0.03 + 0.15 * t * t };
    for i in 0..16 {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let n = (i / 2) as f32;
        let (near, wide) = (half + 0.5 + n * 3.4 + 1.6 * hash(i, 62), 1.5 + 1.9 * hash(i, 63));
        // (they come down before him and behind him by turns, so that it has some depth)
        let s = [-13.0, 2.0, -5.0, 9.0][i / 2 % 4];
        let k = strong * breath(i) * (1.0 - 0.07 * n);
        let row = |u: f32| {
            let off = side * (near + wide * u);
            [(from + across * (off * 0.03), glowing(hot, 0.62), k), (spot(s, off, 0.2), fire, 0.0)]
        };
        b.pane([row(0.0), row(1.0)]);
    }
    let round = (1.0 + 2.6 * t * t) * if here { 1.35 } else { 1.0 };
    b.add(Bit::new(Form::Glint, from, at, 5.0 * round, 1.0, if here { WHITE_HOT } else { hot }).held());
    // and his shadow: cool, clean, and with a line round it
    let n = 12;
    let rim = |j: usize| -0.6 + (long + 0.6) * j as f32 / n as f32;
    let round = |s: f32| half * (1.0 - ((s - long + 1.6) / 1.6).clamp(0.0, 1.0).powi(2) * 0.55);
    let deep_shade = 0.30 + 0.42 * if here { 1.0 } else { t };
    b.floor((0..=n).map(|j| [-1.0f32, 1.0].map(|u| (spot(rim(j), u * round(rim(j)), 0.12), COOL * 0.55, deep_shade))));
    let (ink, thick) = if taste.contrast { (Vec3::ONE * 1.6, 0.18) } else { (INK, 0.10) };
    for (out, wide, col, k) in [(0.0, thick, ink, 0.8), (-0.17, 0.17, TUBE * 1.1, 0.95)] {
        for side in [-1.0f32, 1.0] {
            b.floor((0..=n).map(|j| {
                let w = round(rim(j)) + out;
                [(spot(rim(j), side * w, 0.13), col, k), (spot(rim(j), side * (w + wide), 0.13), col, k)]
            }));
        }
        b.floor((0..=4).map(|j| {
            let u = (j as f32 / 2.0 - 1.0) * (round(long) + out + wide);
            [(spot(long + out, u, 0.13), col, k), (spot(long + out + wide, u, 0.13), col, k)]
        }));
    }
    // this way: into it
    if !here {
        let march = if taste.calm { 0.5 } else { (taste.clock * 1.5).fract() };
        for side in [-1.0f32, 1.0] {
            for i in 0..3 {
                let out = half + 0.8 + (2.0 - i as f32 + 1.0 - march) * 1.5;
                let k = (1.0 - (out - half - 2.6).abs() / 2.8).clamp(0.0, 1.0);
                let row = |u: f32| {
                    let back = out + u.abs() * 0.7;
                    [(spot(5.5 + u * 0.8, side * back, 0.13), TUBE * 1.2, k), (spot(5.5 + u * 0.8, side * (back + 0.34), 0.13), TUBE * 1.2, k)]
                };
                b.floor([row(-1.0), row(0.0), row(1.0)]);
            }
        }
    }
}

/// The wall of dust round a court: as high as a house, and it leans in.
fn court(b: &mut Bits, planet: &CurrentPlanet, middle: Vec3, r: f32, k: f32, taste: &Taste) {
    let on = Paper::at(planet, middle);
    let dust = b.dust;
    let clock = if taste.calm { 0.0 } else { taste.clock };
    const N: usize = 64;
    for (layer, (out, tall, speed, alpha)) in [(2.2f32, 9.0f32, 0.10f32, 0.62f32), (1.0, 6.4, -0.16, 0.55), (0.35, 3.4, 0.24, 0.50)].into_iter().enumerate() {
        let shade = dust * [0.42, 0.62, 0.86][layer];
        let at = |i: usize, up: f32| {
            let a = i as f32 / N as f32 * TAU;
            // billows: three slow waves of different lengths going round it
            let swell = 1.0 + 0.20 * (a * 5.0 + clock * speed * 9.0).sin() + 0.13 * (a * 11.0 - clock * speed * 13.0).sin() + 0.08 * (a * 23.0 + clock * 1.3).sin();
            let foot = on.spot(a, r + out + 0.9 * (swell - 1.0) + (1.0 - up) * 0.2);
            foot + foot.normalize() * (tall * swell * up * k)
        };
        for (low, top, a0, a1) in [(0.0f32, 0.45f32, 1.0f32, 0.86f32), (0.45, 0.8, 0.86, 0.42), (0.8, 1.0, 0.42, 0.0)] {
            b.pane((0..=N).map(|i| [(at(i % N, low), shade * (1.0 + 0.25 * low), alpha * a0 * k), (at(i % N, top), shade * (1.0 + 0.35 * top), alpha * a1 * k)]));
        }
    }
}

// ─── holes ──────────────────────────────────────────────────────────────────

/// A hole in the ground with nothing at the bottom of it.
fn hole(b: &mut Bits, planet: &CurrentPlanet, at: Vec3, r: f32, k: f32) {
    let on = Paper::at(planet, at);
    let lip = b.dust * 0.16;
    on.hoop(b, 0.0, r * k, Vec3::ZERO, 1.0);
    on.hoop(b, r * 0.86 * k, r * k, lip, 0.9);
}

/// What a shaft breathes.
fn fire(b: &mut Bits, planet: &CurrentPlanet, at: Vec3, r: f32, high: f32, t: f32, taste: &Taste) {
    let on = Paper::at(planet, at);
    let (cold, hot, clock) = (b.danger, b.danger * BRIGHT, if taste.calm { 0.0 } else { taste.clock });
    let foot = planet.surface_point(at);
    let rises = ease(t / 0.14);
    for (wide, tall, c0, c1, alpha) in [(0.80, 1.0, hot, cold, 0.70), (0.46, 0.74, WHITE_HOT, hot, 0.85)] {
        const N: usize = 14;
        b.pane((0..=N).map(|i| {
            let a = (i % N) as f32 / N as f32 * TAU;
            let tongue = 0.72 + 0.28 * (a * 3.0 + clock * 23.0).sin() * (a * 5.0 - clock * 17.0).cos();
            let base = on.spot(a, r * wide);
            let top = base.lerp(foot, 0.35) + at * (high * tall * rises * tongue);
            [(base, c0, alpha), (top, c1, 0.0)]
        }));
    }
    b.shaft(foot, high * 1.15 * rises, r * 1.1, hot, 0.55);
}

/// The way through: it is open, and it goes down. (At the other end of it he is the cork.)
fn way_through(b: &mut Bits, planet: &CurrentPlanet, at: Vec3, k: f32, mouth: bool, taste: &Taste) {
    if k <= 0.0 {
        return;
    }
    let r = prospector::GREAT;
    let on = Paper::at(planet, at);
    hole(b, planet, at, r, k);
    on.hoop(b, r * k, r * k + 0.10, INK, 0.8);
    b.shaft(planet.surface_point(at), 26.0, r * 0.9, CREAM, 0.20 * k);
    if !mouth {
        return;
    }
    let clock = if taste.calm { 0.0 } else { taste.clock };
    peril::whirl(b, &on, r * 0.94 * k, 0.25, 4, -clock * 1.8, CREAM * 0.9, 0.34);
    on.hoop(b, r * k - 0.20, r * k, CREAM * BRIGHT, 0.95);
    // step this way
    let march = if taste.calm { 0.5 } else { (taste.clock * 1.2).fract() };
    let fade = march.min(1.0 - march) * 2.0 * k;
    for i in 0..10 {
        let a = i as f32 / 10.0 * TAU;
        let far = r + 2.4 - 1.8 * march;
        let row = |u: f32| [0.0, 0.26].map(|w| (on.spot(a + u * 0.42 / far, far + 0.42 * u.abs() + w), CREAM * 1.5, fade));
        b.floor([row(-1.0), row(0.0), row(1.0)]);
    }
}

/// The ground gives way in lines, from where it went in to where you stand, and in a star round
/// that.
fn star_of_cracks(b: &mut Bits, planet: &CurrentPlanet, from: Vec3, to: Vec3, r: f32, t: f32) {
    let hot = b.danger * BRIGHT;
    let far = sphere::arc_dist(from, to, planet.radius);
    if let Some(way) = toward(from, to).filter(|_| far > 1.0) {
        let gone = far * ease(t / 0.62);
        for (wide, col, alpha, up) in [(0.62, INK, 0.92, 0.12), (0.22, hot, 0.95, 0.14)] {
            let n = (far / 1.3).ceil() as usize;
            let rows: Vec<_> = (0..=n)
                .map(|i| (i, far * i as f32 / n as f32))
                .take_while(|(_, s)| *s <= gone + 1.3)
                .map(|(i, s)| {
                    let s = s.min(gone);
                    // (jagged, but it goes where it is going)
                    let jag = if i == 0 || i == n { 0.0 } else { (hash(i, 5) - 0.5) * 1.5 };
                    let w = wide * 0.5 * (0.45 + 0.75 * hash(i, 6)) * ((gone - s) / 1.6 + 0.15).min(1.0);
                    [-w, w].map(|w| (on_ground(planet, beside(planet, from, way, s, jag + w), up), col, alpha))
                })
                .collect();
            b.floor(rows);
        }
    }
    let on = Paper::at(planet, to);
    let reach = r * 1.5 * ease((t - 0.35) / 0.65);
    if reach > 0.2 {
        let spin = (to.x * 37.13 + to.y * 11.7 + to.z * 91.71).fract().abs() * TAU;
        for i in 0..9 {
            let a = spin + (i as f32 + 0.5 * hash(i, 7)) / 9.0 * TAU;
            let out = reach * (0.62 + 0.38 * hash(i, 8));
            let mut way = [(a, 0.0); 6];
            for (k, w) in way.iter_mut().enumerate().skip(1) {
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                *w = (a + side * (0.07 + 0.14 * hash(i, k as u32 + 9)), out * k as f32 / 5.0);
            }
            on.crack(b, &way, 0.56, INK, 0.92);
            on.crack(b, &way, 0.20, hot, 0.95);
        }
    }
}

// ─── him ────────────────────────────────────────────────────────────────────

/// The light of his screen on the ground in front of him: whoever wants to reach him stands in it.
fn screenlight(b: &mut Bits, planet: &CurrentPlanet, (at, way, long, half): (Vec3, Vec3, f32, f32), k: f32, inside: bool, taste: &Taste) {
    let on = Paper::at(planet, at);
    let (x, z) = sphere::tangent_frame(at);
    let mid = way.dot(z).atan2(way.dot(x));
    let start = 1.6;
    let glow = if inside { 1.45 } else { 1.0 };
    // It is a test picture that lies there: seven bars of it, as pale as a set throws them, bright
    // at his feet and gone where it ends; and its two sides have no edge that would hide a step.
    const BARS: [Vec3; 7] = [
        Vec3::new(1.05, 1.05, 1.10), Vec3::new(1.05, 1.02, 0.62), Vec3::new(0.55, 1.05, 1.10), Vec3::new(0.60, 1.08, 0.70),
        Vec3::new(1.00, 0.68, 1.05), Vec3::new(0.86, 0.78, 1.10), Vec3::new(0.60, 0.74, 1.20),
    ];
    let angle = |u: f32| mid + half * u;
    let fall = |r: f32| (1.0 - (r - start) / (long - start)).max(0.0).powf(0.8) * (0.35 + 0.65 * ((r - start) / 1.5).min(1.0));
    for (i, col) in BARS.iter().enumerate() {
        let col = TUBE.lerp(*col, 0.55) * 1.25;
        let (u0, u1) = (i as f32 / 3.5 - 1.0, (i + 1) as f32 / 3.5 - 1.0);
        for (a, c, ka, kc) in if i == 0 { [(u0, u0 * 0.90, 0.0, 1.0), (u0 * 0.90, u1, 1.0, 1.0)] } else if i == 6 { [(u0, u1 * 0.90, 1.0, 1.0), (u1 * 0.90, u1, 1.0, 0.0)] } else { [(u0, u0, 1.0, 1.0), (u0, u1, 1.0, 1.0)] } {
            if a == c {
                continue;
            }
            b.floor((0..=14).map(|j| {
                let r = start + (long - start) * j as f32 / 14.0;
                let alpha = 0.36 * k * glow * fall(r);
                [(on.spot(angle(a), r), col, alpha * ka), (on.spot(angle(c), r), col, alpha * kc)]
            }));
        }
    }
    // what he sends goes out through it, line after line
    let clock = if taste.calm { 0.0 } else { taste.clock };
    for i in 0..5 {
        let r = start + (long - start) * ((i as f32 / 5.0 + clock * 0.14).fract());
        on.slice(b, (r, r + 0.16), (angle(-0.92), angle(0.92)), TUBE * 1.6, 0.42 * fall(r) * k * glow.min(1.2));
    }
}

/// Where he has torn the air open: there is nobody behind it.
fn tear(b: &mut Bits, planet: &CurrentPlanet, at: Vec3, toward_him: Vec3, k: f32, taste: &Taste) {
    if k <= 0.0 {
        return;
    }
    let foot = planet.surface_point(at);
    let across = toward_him.cross(at).normalize_or(Vec3::X);
    let frame = (taste.clock * if taste.calm { 2.0 } else { 13.0 }).floor() as usize;
    const N: usize = 16;
    // from the top down, as his hand pulls it
    let (top, low) = (7.6, 7.6 - 7.4 * ease(k));
    let edge = |i: usize, side: f32| {
        let u = i as f32 / N as f32;
        let right = (side > 0.0) as usize;
        let bulge = (PI * u).sin().max(0.0).powf(0.7) * 1.15 * ease(k * 1.3);
        let jag = if i == 0 || i == N { 0.0 } else { (hash(i * 2 + right, 21) - 0.5) * 0.7 + (hash(i * 5 + frame * 31 + right, 22) - 0.5) * 0.16 };
        let lean = 0.55 * (u - 0.5);
        foot + at * (top + (low - top) * u) + across * (side * (bulge + jag * bulge.min(1.0)) + lean)
    };
    b.pane((0..=N).map(|i| [(edge(i, -1.0), Vec3::ZERO, 0.96), (edge(i, 1.0), Vec3::ZERO, 0.96)]));
    // snow in it, and light round it
    for i in 0..26 {
        let (u, w) = (hash(i + frame * 7, 23), hash(i * 3 + frame * 11, 24));
        let row = (1.0 + u * (N as f32 - 2.0)) as usize;
        let p = edge(row, -1.0).lerp(edge(row, 1.0), 0.12 + 0.76 * w);
        let long = across * (0.05 + 0.16 * hash(i + frame, 25));
        b.pane([-1.0f32, 1.0].map(|s| [(p + long * s, TUBE, 0.7), (p + long * s + at * 0.05, TUBE, 0.7)]));
    }
    for side in [-1.0f32, 1.0] {
        for (wide, col, alpha) in [(0.34, TUBE * 0.8, 0.35), (0.10, TUBE * 2.2, 0.95)] {
            b.pane((0..=N).map(|i| {
                let p = edge(i, side);
                [(p, col, alpha), (p + across * side * wide, col, if wide > 0.2 { 0.0 } else { alpha })]
            }));
        }
    }
    Paper::at(planet, at).hoop(b, 0.0, 2.6 * ease(k), TUBE, 0.16);
}

/// One, two, three: and on four the ground lets go. A ring for the first beat, two for the second,
/// three for the third, all of them going in; and a beat before it does, every stone on the ground
/// is pointing at him.
fn heartbeat(b: &mut Bits, planet: &CurrentPlanet, f: &Fight, at: Vec3, me: Option<Vec3>, taste: &Taste) {
    let on = Paper::at(planet, at);
    let hot = b.danger * BRIGHT;
    let ink = if taste.contrast { Vec3::ONE * 1.6 } else { INK };
    let warn = f.step == Step::Warn;
    let t = if warn { f.t } else { him::BEAT * 3.0 + f.t };
    let beat = ((t / him::BEAT) as usize).min(3);
    let k = (t / him::BEAT).fract();
    if beat < 3 {
        for i in 0..=beat {
            let u = (k * 1.25 - 0.14 * i as f32).clamp(0.0, 1.0);
            if u <= 0.0 || u >= 1.0 {
                continue;
            }
            let r = 25.0 + (him::HANDS_R + 0.5 - 25.0) * ease(u);
            let alpha = (u * 6.0).min(1.0) * ((1.0 - u) * 4.0).min(1.0) * (0.45 + 0.18 * beat as f32);
            on.hoop(b, r, r + 0.10, ink, alpha * 0.8);
            on.hoop(b, r - 0.24, r, hot, alpha);
            // (what comes in has a bright edge in front, as the filling of any target does)
            on.hoop(b, r - 0.31, r - 0.24, hot.lerp(WHITE_HOT, 0.45), alpha);
        }
    }
    // the beat before, and while it goes
    let hold = match beat {
        2 => ease(k * 2.2),
        3 => 1.0 - ease((k - 0.55) / 0.35),
        _ => 0.0,
    };
    if hold > 0.0 {
        let march = match (beat, taste.calm) {
            (_, true) => 0.5,
            (3, _) => (k * 3.4).fract(),
            _ => (k * 1.5).fract(),
        };
        for ring in 0..4 {
            let r = him::HANDS_R + 2.4 + (ring as f32 + 1.0 - march) * 4.6;
            let n = (r * 0.95) as usize;
            let fade = (1.0 - (r - 14.0).abs() / 13.0).clamp(0.0, 1.0);
            for i in 0..n {
                let a = (i as f32 + 0.5 * (ring % 2) as f32) / n as f32 * TAU;
                for (grow, col, alpha) in [(0.07, ink, 0.6), (0.0, hot, 0.95)] {
                    let row = |u: f32| {
                        let (w, back) = (u * (0.62 + grow) / r, r + u.abs() * 0.62);
                        [(on.spot(a + w, back - grow), col, alpha * hold * fade), (on.spot(a + w, back + 0.30 + grow), col, alpha * hold * fade)]
                    };
                    b.floor([row(-1.0), row(0.0), row(1.0)]);
                }
            }
        }
    }
    // and under your own feet: the count, closing. When it is shut, be off the ground
    if let Some(me) = me.filter(|m| warn && sphere::arc_dist(*m, at, planet.radius) > him::HANDS_R) {
        let mine = Paper::at(planet, me);
        let u = (t / (him::BEAT * 3.0)).min(1.0);
        let r = 0.75 + 1.9 * (1.0 - u);
        mine.hoop(b, r, r + 0.07, ink, 0.7 * u);
        mine.hoop(b, r - 0.12, r, if u > 0.80 { WHITE_HOT } else { hot }, 0.35 + 0.65 * u);
    }
}

// ─── every frame ────────────────────────────────────────────────────────────

/// Everything that is laid on the ground of a fight.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn paint(
    time: Res<Time>,
    save: Res<crate::save::MetaSave>,
    planet: Option<Res<CurrentPlanet>>,
    rocks: Option<Res<PropColliders>>,
    mut bits: ResMut<Bits>,
    bosses: Query<(&Enemy, &Boss, &Fight)>,
    parts: Query<&Part>,
    me: Query<&Player, With<LocalPlayer>>,
    (mut dark, mut out, mut waited): (Local<Dark>, Local<Vec<Threat>>, Local<f32>),
) {
    let Some(planet) = planet else { return };
    let _clock = probe::stopwatch("paint", !bosses.is_empty());
    let planet: &CurrentPlanet = &planet;
    let b = &mut *bits;
    let taste = Taste::of(&save, &time);
    let me = me.single().ok();
    let ground = Ground { planet, rocks: rocks.as_ref().map_or(&[], |r| &r.0) };
    for (e, boss, f) in &bosses {
        let kind = boss.kind;
        let does = f.does(kind);
        let (t, whole) = (f.through(kind), f.whole(kind));
        out.clear();
        threats(kind, f, e.dir, planet, &mut out);
        // under everything: what is not a warning (and his light under all that anybody warns of: it
        // is only light)
        match (kind, f.step, does) {
            (BossKind::HollowCosmonaut, ..) if f.phase == 0 => {
                if let Some(light @ Shape::Wedge { at, way, long, half }) = him::screen(f, e.dir) {
                    let inside = me.is_some_and(|p| light.depth(p.dir, ground) > 0.0);
                    let on = if f.step == Step::Enter { ease(t) } else { 1.0 };
                    b.under(|b| screenlight(b, planet, (at, way, long, half), on, inside, &taste));
                }
            }
            (BossKind::HollowCosmonaut, step, _) if f.phase == 1 => {
                let k = if step == Step::Enter { (f.t - him::RIPS.0) / (him::RIPS.1 - him::RIPS.0) } else { 1.0 };
                tear(b, planet, f.aim, toward(f.aim, e.dir).unwrap_or(f.way), k.clamp(0.0, 1.0), &taste);
            }
            (BossKind::HollowCosmonaut, _, Does::Fall) if f.step != Step::Enter => heartbeat(b, planet, f, e.dir, me.map(|p| p.dir), &taste),
            (BossKind::HollowCosmonaut, ..) if f.phase == 3 => {
                let gone = him::since_answered(f);
                *waited = match (gone, does) {
                    (Some(_), _) => *waited + time.delta_secs(),
                    (_, Does::Wait) => f.t,
                    _ => 0.0,
                };
                b.under(|b| {
                    rings_out(b, planet, f.mark, *waited, *waited - gone.unwrap_or(0.0));
                    quiet_light(b, planet, f, e, &taste);
                });
            }
            (BossKind::Craterpillar, Step::Warn, Does::Bloom) => star_of_cracks(b, planet, f.mark, f.aim, 4.7, t),
            (BossKind::Prospector9, ..) => {
                for (i, (at, k)) in prospector::ways(f).into_iter().flatten().enumerate() {
                    way_through(b, planet, at, k, i == 0, &taste);
                }
            }
            (BossKind::PartyLine, Step::Strike, Does::Lit) => {
                peril::place_to_stand(b, planet, e.dir, party_line::REACH, 1.0 - t, WARM, WARM);
            }
            (BossKind::PartyLine, Step::Strike, Does::Surprised) => {
                if let Some(Shape::Disc { at, r, .. }) = party_line::earshot(f, e.dir) {
                    listening(b, planet, at, r);
                }
            }
            (BossKind::TheResurfacer, ..) => ice::beneath(b, planet, f, e.dir, &taste),
            (BossKind::Ballerina, Step::Warn, Does::Look) => gaze(b, planet, f, e.dir, t, &taste),
            _ => {}
        }
        if kind == BossKind::Anubot && f.phase == 1 {
            let k = if f.step == Step::Enter { ease(t * 1.6) } else { 1.0 };
            court(b, planet, f.mark, judge::court(f), k, &taste);
            if does == Does::Jury && f.step == Step::Warn {
                jury(b, planet, f, t);
            }
        }
        for th in out.iter() {
            match th.shape {
                Shape::Light { at, lamp, way, start, long, half } => {
                    dark.from(ground, at, lamp);
                    lamplight(b, planet, &dark, (at, way), (start, long, half), (th.told(), th.left <= 0.0), f.extra, &taste);
                    light(b, planet, &dark, (at, way), (long, half), (th.told(), th.left <= 0.0));
                }
                Shape::Flood { at, way, half, long } => flood(b, planet, judge::sentence_from(f, e.dir).0, (at, way), (half, long), (th.told(), th.left <= 0.0), th.left, &taste),
                _ => peril::threat(b, planet, th, &taste),
            }
        }
        // the wind-up of a wave shows how it is made
        if f.step == Step::Warn && matches!(does, Does::Whirl | Does::Call) {
            let col = b.danger;
            Paper::at(planet, e.dir).hoop(b, 0.0, 1.4 * ease(t * whole / 0.4), col, 0.35);
        }
    }
    for p in &parts {
        if p.role == Role::Shaft {
            let k = ease((p.t - p.whole) / 0.3);
            hole(b, planet, p.to, prospector::SHAFT.0 * 0.72, k);
        }
        let Some(th) = p.threat() else { continue };
        if p.role == Role::Shaft && th.left <= 0.0 {
            let bar = prospector::BEAT * 4.0;
            let burnt = (p.t.rem_euclid(bar) - (bar - prospector::FIRE_SECS)).max(0.0);
            fire(b, planet, p.to, prospector::SHAFT.0, prospector::SHAFT.1, burnt, &taste);
        }
        peril::threat(b, planet, &th, &taste);
    }
}

/// Six of them look at one man, and he can see that they do.
fn jury(b: &mut Bits, planet: &CurrentPlanet, f: &Fight, t: f32) {
    let to = on_ground(planet, f.aim, 0.35);
    let col = b.danger * BRIGHT;
    for i in 0..judge::JURORS {
        let dir = judge::juror(f, i, planet.radius);
        let from = on_ground(planet, dir, judge::JUROR_HIGH);
        b.streak(to, from, 0.05 + 0.10 * t, col, 0.25 + 0.55 * t);
    }
}

/// Where she is looking.
fn gaze(b: &mut Bits, planet: &CurrentPlanet, f: &Fight, at: Vec3, t: f32, taste: &Taste) {
    let on = Paper::at(planet, f.aim);
    let far = sphere::arc_dist(at, f.aim, planet.radius);
    let Some(way) = toward(at, f.aim).filter(|_| f.extra > 0.0 && far > 3.0) else {
        // nobody has moved: it goes round and round, over the ground, over you
        let round = Paper::at(planet, at);
        let a = t * 9.0;
        for (wide, alpha) in [(0.30, 0.16), (0.12, 0.26)] {
            round.slice(b, (2.4, 13.0), (a - wide, a + wide), TUBE, alpha);
        }
        return;
    };
    let hot = b.danger * BRIGHT;
    let n = (far / 1.6) as usize;
    for i in 1..n {
        let s = i as f32 * 1.6;
        let (w, alpha) = (0.10 + 0.20 * s / far, 0.55 * t + 0.25);
        b.floor([s, s + 0.8].map(|s| [-w, w].map(|o| (on_ground(planet, beside(planet, at, way, s, o), 0.12), hot, alpha))));
    }
    let r = 2.4 - 0.9 * ease(t);
    on.hoop(b, r, r + 0.08, if taste.contrast { Vec3::ONE * 1.6 } else { INK }, 0.7);
    on.hoop(b, r - 0.16, r, hot, 0.95);
}

/// The last of it: there is only what light there is.
fn quiet_light(b: &mut Bits, planet: &CurrentPlanet, f: &Fight, e: &Enemy, taste: &Taste) {
    let does = f.does(BossKind::HollowCosmonaut);
    let gone = him::since_answered(f).unwrap_or(0.0);
    let on = Paper::at(planet, sphere::offset_dir(e.dir, f.way, 3.2, planet.radius));
    // his picture, on the ground before him
    let k = match does {
        Does::Kneel if f.step == Step::Enter => 0.2,
        Does::Kneel => 0.2 + 0.8 * ease((f.through(BossKind::HollowCosmonaut) - 0.6) / 0.4),
        Does::Leave => 1.0 - ease((gone - him::LAMP) / 1.0),
        _ => 1.0,
    };
    let flicker = if taste.calm { 1.0 } else { 0.94 + 0.06 * (taste.clock * 11.0).sin() * (taste.clock * 7.3).cos() };
    pool(b, &on, 5.2, TUBE * 1.5, 0.30 * k * flicker);
    // and then his lamp: warm, and as far as it will go
    let lamp = ease((gone - him::LAMP) / 1.6) * (1.0 - ease((gone - him::LIFTS - 1.0) / 5.0));
    if lamp > 0.0 {
        pool(b, &Paper::at(planet, sphere::offset_dir(f.mark, f.way, 1.6, planet.radius)), 15.0, WARM * 2.2, 0.24 * lamp);
    }
}

/// Nothing on a glass says where he sits: the helmet is off. So whenever that telephone rings it goes out over
/// the ground as well, once round the world: one line of the light of his screen, and wherever you stand it
/// comes from him. (All through the fall they came in, his heart's. Now they go out.) `now` are the seconds
/// he has been waiting, and `until` the last of them: what was under way when he was answered goes on.
fn rings_out(b: &mut Bits, planet: &CurrentPlanet, him_at: Vec3, now: f32, until: f32) {
    /// Metres a second; how much of it is drawn, to either side of whoever looks; and how far the ground
    /// stays lit behind it.
    const PACE: f32 = 9.0;
    const WIDE: f32 = 34.0;
    const TAIL: f32 = 2.4;
    let Some(over) = b.over() else { return };
    let round = planet.radius * PI;
    let (first, every) = him::RINGS;
    let on = Paper::at(planet, him_at);
    let (x, z) = sphere::tangent_frame(him_at);
    let near = (over - him_at * over.dot(him_at)).normalize_or(x);
    let to_me = near.dot(z).atan2(near.dot(x));
    let far = sphere::arc_dist(him_at, over, planet.radius);
    let mut at = first + every * ((now - round / PACE - first) / every).ceil().max(0.0);
    while at <= until.min(now) {
        let r = (now - at) * PACE;
        at += every;
        if r < 1.0 || r > round - 4.0 || (r - far).abs() > WIDE + 6.0 {
            continue;
        }
        let alpha = 0.55 * ((r - 1.0) / 3.0).min(1.0) * ((round - 4.0 - r) / 12.0).min(1.0);
        // (metres along the line for every radian round him: near him it is a small circle, and all of it)
        let long = planet.radius * (r / planet.radius).sin();
        let half = (WIDE / long).min(PI);
        let n = (half * long / 0.65).ceil().clamp(12.0, 53.0) as usize;
        let mut lay = |from: f32, to: f32, a0: f32, a1: f32| {
            b.floor((0..=2 * n).map(|i| {
                let s = i as f32 / n as f32 - 1.0;
                let end = if half < PI { 1.0 - s.powi(4) } else { 1.0 };
                let a = to_me + s * half;
                [(on.spot(a, from), TUBE * 1.5, a0 * alpha * end), (on.spot(a, to), TUBE * 1.5, a1 * alpha * end)]
            }));
        };
        lay((r - TAIL).max(0.4), r - 0.13, 0.0, 0.32);
        lay(r - 0.13, r, 1.0, 1.0);
    }
}

/// Somebody has picked up. As far as everybody holds his breath the light from the box lies on the
/// ground, with a line round it; and the line comes in as the receiver goes back to its hook.
fn listening(b: &mut Bits, planet: &CurrentPlanet, at: Vec3, r: f32) {
    if r < 0.3 {
        return;
    }
    let on = Paper::at(planet, at);
    pool(b, &on, r, WARM * 1.7, 0.30);
    on.hoop(b, r, r + 0.075, INK, 0.7);
    on.hoop(b, r - 0.14, r, WARM * 1.2, 0.95);
}

/// A pool of light: most of it in the middle, and gone at the edge. (Bright and thin, so that the
/// ground is still the ground in it.)
fn pool(b: &mut Bits, on: &Paper, r: f32, col: Vec3, alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    let n = (12.0 + r * 5.0).min(64.0) as usize;
    let rings = (r / 1.5).ceil().max(4.0) as usize;
    let ring = |i: usize| {
        let u = i as f32 / rings as f32;
        (r * u, alpha * (1.0 - u * u) * (1.0 - u))
    };
    for i in 0..rings {
        let ((r0, a0), (r1, a1)) = (ring(i), ring(i + 1));
        b.floor((0..=n).map(|s| {
            let a = s as f32 / n as f32 * TAU;
            [(on.spot(a, r0), col, a0), (on.spot(a, r1), col, a1)]
        }));
    }
}

// ─── what flies ─────────────────────────────────────────────────────────────

/// Something very heavy came down there, `r` metres of it: the dust jumps, and so do you, the more
/// the nearer.
#[allow(clippy::too_many_arguments)]
fn thud(b: &mut Bits, shake: &mut Shake, planet: &CurrentPlanet, me: Option<Vec3>, at: Vec3, r: f32, kick: f32) {
    let foot = planet.surface_point(at);
    b.ring(foot, at, r * 1.25, 0.36, 0.16, CREAM * 0.9);
    let n = (6.0 + r * 1.6).min(16.0) as usize;
    let (x, z) = sphere::tangent_frame(at);
    for i in 0..n {
        let a = (i as f32 + hash(i, 31)) / n as f32 * TAU;
        let out = x * a.cos() + z * a.sin();
        b.puff(foot + out * r * 0.8, at, (out * (2.4 + r * 0.5) + at * 0.7) * (0.8 + 0.5 * hash(i, 32)), 0.24 + 0.055 * r, 0.42 + 0.2 * hash(i, 33));
    }
    for i in 0..(3.0 + r) as usize {
        let a = hash(i, 34) * TAU;
        let v = (x * a.cos() + z * a.sin()) * (2.0 + 3.0 * hash(i, 35)) + at * (4.0 + 5.0 * hash(i, 36));
        let col = b.dust * 0.7;
        b.chip(foot + at * 0.2, at, v, 0.10 + 0.12 * hash(i, 37), col);
    }
    b.scorch(foot, at, r * 0.7, 2.6);
    jolt(shake, planet, me, at, kick);
}

fn jolt(shake: &mut Shake, planet: &CurrentPlanet, me: Option<Vec3>, at: Vec3, kick: f32) {
    if let Some(me) = me {
        let near = (1.0 - sphere::arc_dist(me, at, planet.radius) / SHAKE_ENEMY_SLAM_FALLOFF).clamp(0.0, 1.0);
        shake.add(kick * near);
    }
}

/// A step has begun, and the one before it is over.
#[allow(clippy::too_many_arguments)]
pub fn thrown_up(
    mut began: MessageReader<Began>,
    planet: Option<Res<CurrentPlanet>>,
    mut bits: ResMut<Bits>,
    mut shake: ResMut<Shake>,
    me: Query<&Player, With<LocalPlayer>>,
    mut was: Local<HashMap<Entity, Fight>>,
) {
    let Some(planet) = planet else { return };
    let planet: &CurrentPlanet = &planet;
    let me = me.single().ok().map(|p| p.dir);
    let b = &mut *bits;
    if was.len() > 16 {
        was.clear();
    }
    for g in began.read() {
        let (f, kind) = (&g.fight, g.kind);
        let before = was.insert(g.id, *f);
        let (min, max) = (SHAKE_ENEMY_SLAM_MIN, SHAKE_ENEMY_SLAM_MAX);
        let mut lands = |b: &mut Bits, at: Vec3, r: f32, kick: f32| thud(b, &mut shake, planet, me, at, r, kick);
        match before {
            // a boot has come down; two hands have closed
            Some(w) if w.is(kind, Does::Walk, Step::Warn) => lands(b, w.aim, him::BOOT_R, max * 0.8),
            Some(w) if w.is(kind, Does::Fall, Step::Strike) && f.phase == w.phase => lands(b, g.dir, him::HANDS_R, max),
            _ => {}
        }
        if matches!(kind, BossKind::TheGoalie | BossKind::TheSnowman | BossKind::TheResurfacer) {
            ice::thrown(b, planet, kind, f, g.dir, &mut lands);
            continue;
        }
        match (f.step, f.does(kind)) {
            (Step::Strike, Does::Stomp) => lands(b, g.dir, small::STOMP_R, max),
            (Step::Strike, Does::Gavel) => lands(b, g.dir, 7.0, max),
            (Step::Strike, Does::Jury) => lands(b, f.aim, judge::JURY.0, max),
            (Step::Strike, Does::Leap) => {
                lands(b, f.aim, 4.4, max);
                b.shatter(planet.surface_point(f.aim) + f.aim * 0.4, f.aim, Vec3::new(1.5, 1.42, 1.34), 9);
            }
            (Step::Strike, Does::StandUp) => {
                lands(b, f.aim, welcome::UP_R, max);
                b.dust(planet.surface_point(f.aim), f.aim, f.aim * 6.0, 8, 3.0, 0.5);
            }
            (Step::Strike, Does::ComeUp) => {
                lands(b, f.aim, 3.5, max);
                fountain(b, planet, f.aim, 14, 11.0);
            }
            (Step::Strike, Does::Bloom) => {
                lands(b, f.aim, 4.7, max);
                fountain(b, planet, f.aim, 18, 13.0);
            }
            (Step::Strike, Does::Through) => fountain(b, planet, g.dir, 16, 9.0),
            (Step::Rest, Does::Through) => {
                lands(b, -f.mark, 4.0, max);
                fountain(b, planet, -f.mark, 20, 14.0);
            }
            (Step::Rest, Does::Hop) => lands(b, f.aim, 2.6, max * 0.8),
            (Step::Strike, Does::Slap) => {
                // all the way down the stripe, and most of it at the hand
                for i in 0..6 {
                    let s = welcome::SLAP.0 + (welcome::SLAP.1 - welcome::SLAP.0) * (i as f32 + 0.5) / 6.0;
                    let at = beside(planet, g.dir, f.way, s, 0.0);
                    b.dust(planet.surface_point(at), at, Vec3::ZERO, 2 + i / 2, 3.4, 0.30 + 0.03 * i as f32);
                }
                lands(b, beside(planet, g.dir, f.way, welcome::SLAP.1 - 1.2, 0.0), 1.6, min);
            }
            (Step::Strike, Does::Ring | Does::Call | Does::Whirl) => {
                b.dust(planet.surface_point(g.dir), g.dir, Vec3::ZERO, 9, 6.0, 0.32);
                jolt(&mut shake, planet, me, g.dir, min * 0.7);
            }
            (Step::Strike, Does::Coil) => b.dust(planet.surface_point(g.dir), g.dir, Vec3::ZERO, 6, 3.0, 0.4),
            (Step::Rest, Does::Coil) => lands(b, f.aim, 4.3, max),
            // the ground lets go of everything that is not holding on
            (Step::Strike, Does::Fall) => {
                let (x, z) = sphere::tangent_frame(g.dir);
                for i in 0..34 {
                    let n = i + f.n as usize * 40;
                    let (a, r) = (hash(n, 41) * TAU, 7.0 + 17.0 * hash(n, 42));
                    let at = sphere::offset_dir(g.dir, x * a.cos() + z * a.sin(), r, planet.radius);
                    let foot = planet.surface_point(at);
                    if let Some(to) = toward(at, g.dir) {
                        let hot = b.danger;
                        b.add(Bit::new(Form::Spark, foot + at * 0.3, at, 0.16, 0.42, WHITE_HOT).to(hot).vel(to * 26.0).drag(1.2));
                        if i % 2 == 0 {
                            let col = b.dust * 0.8;
                            b.chip(foot, at, to * 13.0 + at * 3.5, 0.16, col);
                        }
                    }
                }
                jolt(&mut shake, planet, me, g.dir, min);
            }
            (Step::Enter, _) if f.phase > 0 && kind != BossKind::HollowCosmonaut => {
                let up = g.dir;
                b.ring(planet.surface_point(up) + up * 0.3, up, 9.0, 0.6, 0.20, WHITE_HOT);
                b.dust(planet.surface_point(up), up, Vec3::ZERO, 12, 5.0, 0.42);
            }
            _ => {}
        }
    }
}

/// One of those a world belongs to is on its way up; and on the stroke it is there (`bosses::stroke`).
/// The whole planet feels it, wherever on it you stand: it is not a large one. (What is heard of it is
/// `noise`'s, and what stands about there `furniture`'s.)
pub fn arrives(
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    (mut bits, mut shake): (ResMut<Bits>, ResMut<Shake>),
    bosses: Query<(Entity, &Enemy, &Boss, &Fight)>,
    (mut was, mut owed): (Local<HashMap<Entity, f32>>, Local<f32>),
) {
    let Some(planet) = planet else { return };
    let planet: &CurrentPlanet = &planet;
    let dt = time.delta_secs();
    let b = &mut *bits;
    *owed = (*owed + dt * 30.0).min(4.0);
    let n = *owed as usize;
    *owed -= n as f32;
    let mut rng = rand::thread_rng();
    was.retain(|id, _| bosses.contains(*id));
    for (id, e, boss, f) in &bosses {
        let kind = boss.kind;
        if f.phase > 0 || f.step != Step::Enter || stroke(kind).is_none() {
            was.remove(&id);
            continue;
        }
        // (what was over before this machine looked is not made up for; and a joiner's clock is put
        // right now and then, by a hair: nothing happens twice)
        let before = *was.entry(id).or_insert(f.t - dt);
        let t = f.t.max(before);
        was.insert(id, t);
        let now = |at: f32| before < at && t >= at;
        let up = f.mark;
        let foot = planet.surface_point(up);
        let (x, z) = sphere::tangent_frame(up);
        let mut round = || {
            let a = rng.gen_range(0.0..TAU);
            (x * a.cos() + z * a.sin(), rng.gen::<f32>(), rng.gen::<f32>())
        };
        if kind == BossKind::Craterpillar {
            if let Some(k) = worm::swell(f) {
                shake.trauma = shake.trauma.max(0.14 + 0.32 * k);
                for _ in 0..n * 2 {
                    let (out, p, q) = round();
                    let edge = 1.0 + 2.2 * k;
                    b.puff(foot + out * edge, up, out * (1.6 + 2.0 * k) + up * 0.8, 0.40 + 0.50 * k * p, 0.55);
                    if q < 0.25 + 0.75 * k {
                        let col = b.dust * (0.45 + 0.4 * p);
                        b.chip(foot + out * edge * p + up * 1.6 * k, up, out * 2.5 * q + up * (3.0 + 6.0 * k * q), 0.12 + 0.22 * p * p, col);
                    }
                }
            }
            if now(worm::STROKE) {
                bursts(b, planet, up);
                shake.add(0.60);
            }
            if now(worm::TOPPLES.1) {
                thud(b, &mut shake, planet, None, e.dir, 5.0, 0.0);
                rolls_out(b, planet, e.dir, 18, 7.0, 1.0);
                shake.add(0.50);
            }
            continue;
        }
        if kind == BossKind::TheResurfacer {
            if now(resurfacer::STROKE) {
                ice::arrives(b, planet, e.dir, f.way);
                shake.add(0.55);
            }
            continue;
        }
        // The judge. Whoever pulls at him, he sheds sand for as long as he is moving
        let heaves = judge::HEAVES.0.iter().any(|at| (*at..at + judge::HEAVES.1).contains(&f.t));
        if coming(kind, f) {
            let out_of_it = judge::risen(f) * 7.4;
            for _ in 0..n * if heaves { 3 } else { 1 } {
                let (out, p, q) = round();
                let col = b.dust * (0.6 + 0.4 * p);
                b.chip(foot + out * (1.0 + q) + up * out_of_it * p.sqrt(), up, out * 1.3 + up * q, 0.10 + 0.24 * q * q, col);
                if heaves {
                    // (it runs off his shoulders, and boils up round him)
                    b.puff(foot + out * (1.2 + 0.6 * q) + up * out_of_it * (0.55 + 0.3 * p), up, out * 1.2 - up * 3.0, 0.35 + 0.35 * q, 0.55);
                    b.puff(foot + out * 2.4, up, out * (2.4 + 2.0 * p) + up * 1.2, 0.60 + 0.60 * q, 0.75);
                }
            }
        }
        if judge::HEAVES.0.into_iter().any(now) {
            fountain(b, planet, up, 22, 12.0);
            rolls_out(b, planet, up, 14, 6.0, 1.0);
            shake.add(0.34);
        }
        if now(judge::STROKE) {
            thud(b, &mut shake, planet, None, up, 5.0, 0.0);
            fountain(b, planet, up, 26, 15.0);
            rolls_out(b, planet, up, 26, 11.0, 1.35);
            shake.add(0.60);
        }
    }
}

/// The ground goes: slabs of it higher than a house, and what was between them.
fn bursts(b: &mut Bits, planet: &CurrentPlanet, at: Vec3) {
    let foot = planet.surface_point(at);
    let (x, z) = sphere::tangent_frame(at);
    for i in 0..46 {
        let a = hash(i, 61) * TAU;
        let out = x * a.cos() + z * a.sin();
        // (a few of them are big)
        let big = hash(i, 62).powi(3);
        let v = out * (2.5 + 9.0 * hash(i, 63)) + at * (10.0 + 13.0 * hash(i, 64)) * (1.0 - 0.3 * big);
        let col = b.dust * (0.42 + 0.45 * hash(i, 65));
        let slab = Bit::new(Form::Chip, foot + out * 2.4 * hash(i, 66) + at * 0.6, at, 0.20 + 0.75 * big, 1.6 + 0.8 * hash(i, 67), col);
        b.add(slab.to(col * 0.8).vel(v).drag(0.25).falls(19.0).spin(a * 3.0, (hash(i, 68) - 0.5) * 15.0));
    }
    // the dust: out over the ground, and up after them
    rolls_out(b, planet, at, 24, 10.0, 1.3);
    for i in 0..12 {
        let a = (i as f32 + hash(i, 71)) / 12.0 * TAU;
        let out = x * a.cos() + z * a.sin();
        b.puff(foot + out * 1.6 + at * 2.0 * hash(i, 75), at, out * 3.0 + at * (12.0 + 14.0 * hash(i, 76)), 1.0 + 0.8 * hash(i, 77), 1.0 + 0.5 * hash(i, 78));
    }
    b.ring(foot + at * 0.25, at, 13.0, 0.50, 0.06, CREAM * 0.9);
    b.scorch(foot, at, 4.0, 7.0);
}

/// Dust that goes out over the ground from a blow, all the way round, and lies down again.
fn rolls_out(b: &mut Bits, planet: &CurrentPlanet, at: Vec3, n: usize, speed: f32, size: f32) {
    let foot = planet.surface_point(at);
    let (x, z) = sphere::tangent_frame(at);
    for i in 0..n {
        let a = (i as f32 + hash(i, 81)) / n as f32 * TAU;
        let out = x * a.cos() + z * a.sin();
        let quick = speed * (1.0 + 0.6 * hash(i, 82));
        b.puff(foot + out * 2.4 + at * 0.4, at, out * quick + at * 1.5, size * (0.8 + 0.6 * hash(i, 83)), 0.9 + 0.5 * hash(i, 84));
    }
}

/// Earth, thrown straight up.
fn fountain(b: &mut Bits, planet: &CurrentPlanet, at: Vec3, n: usize, speed: f32) {
    let foot = planet.surface_point(at);
    let (x, z) = sphere::tangent_frame(at);
    for i in 0..n {
        let a = hash(i, 51) * TAU;
        let v = (x * a.cos() + z * a.sin()) * speed * 0.32 * hash(i, 52) + at * speed * (0.55 + 0.5 * hash(i, 53));
        let col = b.dust * (0.45 + 0.4 * hash(i, 54));
        b.chip(foot + at * 0.2, at, v, 0.16 + 0.24 * hash(i, 55), col);
    }
    b.dust(foot, at, at * speed * 0.35, n / 2, 2.6, 0.5);
}

/// What goes on for as long as something is going on: a mound that runs, a drill in the ground, a
/// boot dragging, a fan.
pub fn stirred_up(
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    mut bits: ResMut<Bits>,
    bosses: Query<(&Enemy, &Boss, &Fight, &Transform)>,
    parts: Query<&Part>,
    mut owed: Local<f32>,
) {
    let Some(planet) = planet else { return };
    let planet: &CurrentPlanet = &planet;
    let dt = time.delta_secs();
    let b = &mut *bits;
    // so many a second, whatever the frame rate
    *owed = (*owed + dt * 30.0).min(4.0);
    let n = *owed as usize;
    *owed -= n as f32;
    let mut rng = rand::thread_rng();
    for (e, boss, f, tf) in &bosses {
        let kind = boss.kind;
        let foot = planet.surface_point(e.dir);
        let (x, z) = sphere::tangent_frame(e.dir);
        for _ in 0..n {
            let a = rng.gen_range(0.0..TAU);
            let out = x * a.cos() + z * a.sin();
            let earth = b.dust * rng.gen_range(0.45..0.85);
            ice::stirs(b, planet, kind, f, e.dir, out, rng.gen(), rng.gen());
            match (kind, f.step, f.does(kind)) {
                (BossKind::Prospector9, Step::Strike, Does::Dig) => {
                    b.chip(foot + out * 0.7, e.dir, out * 2.2 + e.dir * rng.gen_range(2.0..5.0), rng.gen_range(0.10..0.24), earth);
                    b.puff(foot + out * 0.6, e.dir, out * 1.6 + e.dir * 0.8, 0.34, 0.5);
                }
                (BossKind::Prospector9, Step::Warn, Does::Dig | Does::Through) => {
                    b.chip(foot + out * 0.9, e.dir, out * 4.5 + e.dir * rng.gen_range(3.0..7.0), rng.gen_range(0.10..0.22), earth);
                }
                (BossKind::Prospector9, Step::Warn, Does::ComeUp) => {
                    let at = planet.surface_point(f.aim);
                    b.chip(at + out * rng.gen_range(0.2..2.4), f.aim, f.aim * rng.gen_range(1.0..3.0 + 4.0 * f.through(kind)), 0.14, earth);
                }
                // he has run hot
                (BossKind::Prospector9, Step::Rest, Does::Through) => {
                    b.smoke(tf.translation + e.dir * 1.2 + out * 0.5, e.dir, e.dir * 2.4 + out * 0.4, 0.40, 0.8, Vec3::splat(1.2), Vec3::splat(0.55));
                }
                (BossKind::Craterpillar, Step::Warn, Does::Bloom) if f.through(kind) < 0.9 => {
                    // it goes by under the ground
                    b.puff(foot + out * 0.6, e.dir, out * 1.8 + e.dir, 0.40, 0.5);
                }
                (BossKind::Craterpillar, Step::Strike, Does::Charge) | (BossKind::RoverGoneWrong, Step::Strike, Does::Rush) => {
                    b.puff(foot + out * 1.2, e.dir, out * 2.4 - f.way * 3.0 + e.dir * 0.6, 0.5, 0.5);
                }
                (BossKind::Craterpillar, _, Does::Stuck) => b.chip(foot + out * 1.6, e.dir, out * 2.0 + e.dir * 3.0, 0.16, earth),
                (BossKind::WelcomeCommittee, Step::Strike, Does::Snake) | (BossKind::WelcomeCommittee, Step::Warn, Does::StandUp) => {
                    b.puff(foot + out * 0.8, e.dir, out * 1.6 - f.way * 1.4 + e.dir * 0.4, 0.34, 0.45);
                }
                _ => {}
            }
        }
        // stones that have nothing to hold on to
        if let Some(gone) = him::since_answered(f).filter(|_| kind == BossKind::HollowCosmonaut).map(|t| t - him::LIFTS + 0.8) {
            if gone > 0.0 && gone < 7.0 && rng.gen::<f32>() < dt * 16.0 {
                let a = rng.gen_range(0.0..TAU);
                let at = sphere::offset_dir(e.dir, x * a.cos() + z * a.sin(), rng.gen_range(0.5..9.0), planet.radius);
                let col = b.dust * rng.gen_range(0.6..1.0);
                let stone = Bit::new(Form::Chip, planet.surface_point(at) + at * 0.1, at, rng.gen_range(0.06..0.16), 5.5, col);
                b.add(stone.vel(at * rng.gen_range(0.5..1.1)).falls(-0.45).spin(a, rng.gen_range(-1.5..1.5)));
            }
        }
    }
    for p in &parts {
        let foot = planet.surface_point(p.to);
        let hot = b.danger;
        match p.role {
            // he has come down on his note
            Role::Choir if p.from == p.to && p.t < dt => b.dust(foot, p.to, Vec3::ZERO, 4, 2.6, 0.26),
            Role::Shaft => {
                let Some(th) = p.threat() else { continue };
                if th.left <= 0.0 {
                    for _ in 0..n {
                        b.add(Bit::new(Form::Spark, foot, p.to, 0.16, 0.4, WHITE_HOT).to(hot).vel(p.to * rng.gen_range(9.0..17.0)).drag(1.4).falls(9.0).filler());
                    }
                } else if n > 0 && rng.gen::<f32>() < 0.25 + 0.6 * th.told() {
                    let (x, z) = sphere::tangent_frame(p.to);
                    let a = rng.gen_range(0.0..TAU);
                    let at = foot + (x * a.cos() + z * a.sin()) * rng.gen_range(0.0..1.2);
                    b.add(Bit::new(Form::Spark, at, p.to, 0.10, 0.5, WHITE_HOT).to(hot).vel(p.to * rng.gen_range(2.0..4.0 + 5.0 * th.told())).drag(1.4).filler());
                }
            }
            _ => {}
        }
    }
}
