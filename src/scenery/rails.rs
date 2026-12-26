//! The Grind-Lines (§4): a lit bar along the crest of every ridge that has one, on whatever
//! this world would lay it on. The bar is the same everywhere, because it is the one thing up
//! here that is always on your side; it dives into the ground at both ends so that it looks
//! like something to slide onto, with arrows painted on the run-up for whoever is new.
//!
//! Where the lines go is `planet::grind_lines`, on every machine. This is only their looks.

use super::kit::*;
use super::Piece;
use crate::config::GRIND_RAIL_LIFT;
use crate::content::planets::PlanetKind;
use crate::meshkit::{at, MeshData};
use crate::planet::CurrentPlanet;
use crate::sphere;
use crate::techs::Spine;
use bevy::prelude::*;
use std::ops::RangeInclusive;

/// Half the bar's thickness, metres.
const BAR: f32 = 0.075;
/// The middle of it under a rider's boots, and so over level ground.
const UNDER: f32 = BAR - 0.02;
const HIGH: f32 = GRIND_RAIL_LIFT - UNDER;

/// What holds the bar down, every step of the line: x across, z along, the bar through (0, HIGH),
/// or `more` than that where it goes over a dip.
pub fn tie(p: &Paints, kind: PlanetKind, n: usize, more: f32) -> MeshData {
    let mut m = MeshData::new();
    match kind {
        // (no crest on any of the others is sharp enough to run a rail along; whoever gives one of
        // them a rail begins with the Moon's)
        PlanetKind::Moon | PlanetKind::Pebble | PlanetKind::Brrrr9 | PlanetKind::Home | PlanetKind::Camp => {
            // a slat out of somebody's packing case, bolted down
            m.add_extrude(&card(0.66, 0.18, 0.05), 0.07, 0.015, put(0.0, 0.04, 0.0, turn_x(-90.0)), p.lit(0xEFEDF2));
            m.add_extrude(&card(0.24, 0.15, 0.04), 0.09, 0.02, put(0.0, 0.10, 0.0, turn_x(-90.0)), p.lit(0x4A60BE));
            for x in [-0.23, 0.23] {
                m.add_lathe(&[(0.045, 0.0), (0.038, 0.030), (0.0, 0.036)], 7, put(x, 0.075, 0.0, Quat::IDENTITY), p.lit(0xF2B93B));
            }
        }
        PlanetKind::Mars => {
            // the rest of the worm: a drum of bone with a wing either side, swept back
            let (bone, dim) = (p.lit(0xF1E3C6), v3(p.lit(0xB88F72)));
            let k = m.mark();
            m.add_tube(&[Vec3::new(0.0, 0.06, -0.17), Vec3::new(0.0, 0.075, 0.0), Vec3::new(0.0, 0.06, 0.17)], &[0.10, 0.125, 0.10], 8, Transform::IDENTITY, bone);
            for s in [-1.0, 1.0] {
                m.add_tube(&[Vec3::new(0.05 * s, 0.08, 0.02), Vec3::new(0.27 * s, 0.12, -0.05), Vec3::new(0.46 * s, 0.05, -0.18)], &[0.075, 0.055, 0.022], 6, Transform::IDENTITY, bone);
            }
            m.paint_since(k, |q, _, c| dim.lerp(c, (q.y / 0.13).clamp(0.0, 1.0)));
        }
        PlanetKind::DarkMoon => {
            // two fingers of root, holding on (or reaching up for it)
            let (root, nail) = (v3(p.lit(0x584868)), v3(p.lit(0xB7A6CE)));
            let s = if n % 2 == 0 { 1.0 } else { -1.0 };
            for (s, z) in [(s, 0.11f32), (-s, -0.13)] {
                let k = m.mark();
                let via = [Vec3::new(0.46 * s, -0.08, z * 1.5), Vec3::new(0.37 * s, 0.17 + more * 0.8, z), Vec3::new(0.18 * s, 0.285 + more, z * 0.8), Vec3::new(-0.05 * s, 0.265 + more, z * 0.5)];
                m.add_tube(&through(&via, 2), &[0.085, 0.078, 0.070, 0.062, 0.054, 0.046, 0.018], 6, Transform::IDENTITY, p.lit(0x584868));
                m.paint_since(k, |q, _, _| root.lerp(nail, ((0.06 - q.x * s) / 0.10).clamp(0.0, 1.0)));
            }
        }
    }
    m
}

/// One length of a line: from one of its points to another.
pub fn lay(p: &Paints, planet: &CurrentPlanet, line: &Spine, part: RangeInclusive<usize>, open: impl Fn(Vec3) -> bool, into: &mut Piece) {
    let (from, to) = (*part.start(), *part.end());
    if line.round {
        // (the one a train goes round on: `worlds::pebble::train`)
        return crate::worlds::pebble::train::track(p, planet, from, to, &mut into.solid);
    }
    let (pts, last) = (&line.pts[from..=to], to - from);
    let run = |i: usize| {
        let (a, b) = (pts[i.saturating_sub(1)], pts[(i + 1).min(last)]);
        ((b - a) - pts[i] * (b - a).dot(pts[i])).normalize_or(sphere::tangent_frame(pts[i]).0)
    };
    let ground = |d: Vec3, h: f32| planet.surface_point(d) + d * h;
    // how much further off the ground than usual the bar is, at one of the points
    let more = |i: usize| line.height(line.at[from + i]).0 - GRIND_RAIL_LIFT - planet.terrain.relief.elevation(pts[i]);
    // (it bends between two points of the line as well)
    let half = |i: usize| (line.at[from + i / 2] + line.at[from + i.div_ceil(2)]) * 0.5;
    let mut path: Vec<Vec3> = (0..=2 * last).map(|i| line.sample(half(i)).0 * (planet.radius + line.height(half(i)).0 - UNDER)).collect();
    for (end, i, out) in [(from == 0, 0, -1.0), (to == line.pts.len() - 1, last, 1.0)] {
        if !end {
            continue;
        }
        let way = run(i) * out;
        let on = |m: f32| sphere::offset_dir(pts[i], way, m, planet.radius);
        let mut dive = [(0.35, 0.96), (0.62, 0.66), (0.80, 0.12), (0.92, -0.75)].map(|(m, h)| ground(on(m), (HIGH + more(i)) * h));
        if i == 0 {
            dive.reverse();
            path.splice(0..0, dive);
        } else {
            path.extend(dive);
        }
        let hole = on(0.80);
        into.solid.add_torus(BAR * 1.7, 0.045, 12, 6, Transform::from_translation(ground(hole, 0.01)).with_rotation(sphere::frame_quat(hole, way)), p.lit(match planet.kind {
            PlanetKind::Moon | PlanetKind::Pebble | PlanetKind::Brrrr9 | PlanetKind::Home | PlanetKind::Camp => 0x4A60BE,
            PlanetKind::Mars => 0xE6D3B2,
            PlanetKind::DarkMoon => 0x584868,
        }));
        for (n, (off, size)) in [(1.75, 1.0f32), (2.65, 0.86), (3.45, 0.72)].into_iter().enumerate() {
            let d = on(off);
            if !open(d) {
                break;
            }
            let ahead = (-way - d * (-way).dot(d)).normalize();
            // (in short pieces, or a sharp crest comes up through the middle of one)
            for (s, k) in [-1.0f32, 1.0].into_iter().flat_map(|s| (0..3).map(move |k| (s, k as f32))) {
                let v = |along: f32, up: f32| Vec2::new(along / 3.0 * 0.54 * s, up - along / 3.0 * 0.36) * size;
                let (a, b) = (k - 0.02, k + 1.02);
                super::decal(&mut into.flat, planet, d, ahead, &mirrored_if(s < 0.0, [v(a, 0.34), v(a, 0.04), v(b, 0.04), v(b, 0.34)]), p.lit([0x9FF0DE, 0x8FDDD2, 0x86C8C8][n]));
            }
        }
    }
    // cyan, like every other thing that is for going fast (never red: §12 keeps that for danger);
    // lit from inside but still round, so in flat stripes, which stay level however it bends
    for (c, arc) in [(0xE9FFF8, [-42.0f32, 0.0, 42.0]), (0x6FEBDA, [42.0, 78.0, 114.0]), (0x2A9C98, [114.0, 180.0, 246.0]), (0x6FEBDA, [246.0, 282.0, 318.0])] {
        let (mut v, mut n, mut t) = (Vec::new(), Vec::new(), Vec::new());
        for (i, q) in path.iter().enumerate() {
            let way = path[(i + 1).min(path.len() - 1)] - path[i.saturating_sub(1)];
            let side = way.cross(*q).normalize_or(Vec3::X);
            let up = side.cross(way).normalize_or(Vec3::Y);
            for a in arc.map(f32::to_radians) {
                n.push(up * a.cos() + side * a.sin());
                v.push(*q + n[n.len() - 1] * BAR);
            }
            if i > 0 {
                let b = i as u32 * 3;
                t.extend((b..b + 2).flat_map(|k| [k - 3, k - 2, k + 1, k - 3, k + 1, k]));
            }
        }
        into.solid.push(&v, &n, &t, Transform::IDENTITY, p.glow(c, Glow::Steady));
    }
    for (i, d) in pts.iter().enumerate().skip(usize::from(from > 0)) {
        into.solid.append(&tie(p, planet.kind, i, more(i)), at(ground(*d, 0.0)).with_rotation(sphere::frame_quat(*d, -run(i))));
    }
}

/// A left-hand shape wound the same way round as its right-hand twin.
fn mirrored_if(left: bool, mut outline: [Vec2; 4]) -> [Vec2; 4] {
    if left {
        outline.reverse();
    }
    outline
}
