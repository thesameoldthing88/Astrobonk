//! STILLS: real models, photographed for the patches that carry them.
//!
//! The icon of a weapon is the thing in his hand, so it is made from the thing in his hand:
//! `armory::model` drawn by a very small software renderer (no GPU, so it runs on the boot
//! threads with the rest of the patches), lit in the game's two tones, with an ink line
//! wherever one part stands in front of another. A teammate's visor on the HUD is made the
//! same way out of `suits::helmet_model`. Remodel either and its patch follows.

use super::ink::{linear, Board};
use super::patches::{hue, EYE_SCALE, UNITS};
use crate::armory::{self, Grip};
use crate::content::characters::SuitKind;
use crate::content::journey::Part;
use crate::content::weapons::WeaponKind;
use crate::meshkit::MeshData;
use crate::suits;
use crate::worn::Shine;
use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::prelude::*;
use std::f32::consts::PI;

/// Samples across one pixel.
const FINE: usize = 3;

struct Soup {
    pos: Vec<Vec3>,
    nrm: Vec<Vec3>,
    col: Vec<Vec3>,
    idx: Vec<u32>,
    glow: bool,
}

/// A mesh in view space: `turn` has +Y up the picture and +Z out of it.
fn soup(m: MeshData, turn: Quat, glow: bool) -> Soup {
    let mesh = m.build();
    let v3 = |a| match mesh.attribute(a) {
        Some(VertexAttributeValues::Float32x3(v)) => v.iter().map(|p| turn * Vec3::from(*p)).collect(),
        _ => Vec::new(),
    };
    let col = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
        Some(VertexAttributeValues::Float32x4(v)) => v.iter().map(|c| Vec3::new(c[0], c[1], c[2])).collect(),
        _ => Vec::new(),
    };
    let idx = match mesh.indices() {
        Some(Indices::U32(i)) => i.clone(),
        _ => Vec::new(),
    };
    Soup { pos: v3(Mesh::ATTRIBUTE_POSITION), nrm: v3(Mesh::ATTRIBUTE_NORMAL), col, idx, glow }
}

/// Where a model ended up in the picture: board units per metre, and the model's origin.
#[derive(Clone, Copy)]
pub struct Placed {
    pub scale: f32,
    pub origin: Vec2,
}

/// Photograph `parts` onto `b`, filling a circle of `reach(slenderness)` units round `at`
/// (slenderness: 0 a wand, 1 a ball). Returns the pixels to stamp, and where things are.
fn shoot(b: &Board, parts: &[Soup], units: f32, at: Vec2, reach: impl Fn(f32) -> f32, frame: Option<Placed>) -> (Vec<[f32; 4]>, Placed) {
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    let all = || parts.iter().flat_map(|s| s.pos.iter());
    for p in all() {
        (lo, hi) = (lo.min(p.truncate()), hi.max(p.truncate()));
    }
    let mid = (lo + hi) * 0.5;
    let far = all().map(|p| p.truncate().distance(mid)).fold(1e-4, f32::max);
    // how slender it is: the narrowest it looks from any side, over the longest
    let wide = (0..12)
        .map(|i| {
            let d = Vec2::from_angle(i as f32 / 12.0 * PI);
            let (a, b) = all().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.truncate().dot(d)), b.max(p.truncate().dot(d))));
            b - a
        })
        .fold(f32::MAX, f32::min);
    let placed = frame.unwrap_or_else(|| {
        let k = reach((wide / (2.0 * far)).clamp(0.0, 1.0)) / far;
        Placed { scale: k, origin: at + Vec2::new(-mid.x, mid.y) * k }
    });
    let (w, h) = (b.w * FINE, b.h * FINE);
    let px = b.w as f32 / units * FINE as f32;
    let to_px = |p: Vec3| Vec3::new((placed.origin.x + p.x * placed.scale) * px + w as f32 * 0.5, (placed.origin.y - p.y * placed.scale) * px + h as f32 * 0.5, p.z * placed.scale);

    let mut depth = vec![f32::MIN; w * h];
    let mut paint = vec![Vec3::ZERO; w * h];
    let sun = Vec3::new(-0.46, 0.72, 0.52).normalize();
    let ink = Vec3::from(linear(hue::INK));
    for s in parts {
        for t in s.idx.chunks_exact(3) {
            let [i, j, k] = [t[0] as usize, t[1] as usize, t[2] as usize];
            let (a, c, e) = (to_px(s.pos[i]), to_px(s.pos[j]), to_px(s.pos[k]));
            let area = (c - a).truncate().perp_dot((e - a).truncate());
            if area.abs() < 1e-5 {
                continue;
            }
            let x0 = a.x.min(c.x).min(e.x).floor().max(0.0) as usize;
            let y0 = a.y.min(c.y).min(e.y).floor().max(0.0) as usize;
            let x1 = (a.x.max(c.x).max(e.x).ceil().max(0.0) as usize).min(w);
            let y1 = (a.y.max(c.y).max(e.y).ceil().max(0.0) as usize).min(h);
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let wa = (c.truncate() - p).perp_dot(e.truncate() - p) / area;
                    let wc = (e.truncate() - p).perp_dot(a.truncate() - p) / area;
                    let we = 1.0 - wa - wc;
                    if wa < 0.0 || wc < 0.0 || we < 0.0 {
                        continue;
                    }
                    let z = a.z * wa + c.z * wc + e.z * we;
                    let at = y * w + x;
                    if z <= depth[at] {
                        continue;
                    }
                    depth[at] = z;
                    let col = s.col[i] * wa + s.col[j] * wc + s.col[k] * we;
                    paint[at] = if s.glow {
                        // light clips to white in a photograph; keep its hue and lift it
                        let top = col.max_element().max(1e-3);
                        (col / top.max(1.0)).lerp(Vec3::ONE, ((top - 1.0) * 0.10).clamp(0.0, 0.35))
                    } else {
                        let n = (s.nrm[i] * wa + s.nrm[j] * wc + s.nrm[k] * we).normalize_or(Vec3::Z);
                        // both sides of a thin sheet are drawn: light the one that shows
                        let n = if n.z < 0.0 { -n } else { n };
                        let l = n.dot(sun);
                        let col = col.min(Vec3::ONE);
                        match l {
                            l if l > 0.955 => col.lerp(Vec3::ONE, 0.35),
                            l if l > 0.22 => col * 1.12,
                            _ => (col * 0.60).lerp(ink, 0.16),
                        }
                    };
                }
            }
        }
    }
    // one part in front of another gets a line along its edge, drawn on the one behind
    let pen = 1.15 * px;
    let ring: Vec<(isize, isize)> = (0..12).map(|i| Vec2::from_angle(i as f32 / 12.0 * std::f32::consts::TAU) * pen).map(|v| (v.x.round() as isize, v.y.round() as isize)).collect();
    let step = 5.5;
    let mut out = vec![[0.0f32; 4]; b.w * b.h];
    for y in 0..h {
        for x in 0..w {
            let at = y * w + x;
            if depth[at] == f32::MIN {
                continue;
            }
            let behind = ring.iter().any(|(dx, dy)| {
                let (u, v) = (x as isize + dx, y as isize + dy);
                (0..w as isize).contains(&u) && (0..h as isize).contains(&v) && depth[v as usize * w + u as usize] > depth[at] + step
            });
            let c = if behind { ink } else { paint[at] };
            let d = &mut out[y / FINE * b.w + x / FINE];
            let k = 1.0 / (FINE * FINE) as f32;
            for (q, v) in [c.x, c.y, c.z, 1.0].into_iter().enumerate() {
                d[q] += v * k;
            }
        }
    }
    (out, placed)
}

/// How each weapon likes to be photographed: turned to show its good side, then leant over
/// so the long ones run corner to corner.
fn pose(kind: WeaponKind) -> (Quat, f32) {
    use WeaponKind::*;
    let turn = |y: f32, x: f32| Quat::from_rotation_x(x) * Quat::from_rotation_y(y);
    let (q, lean) = match armory::grip(kind) {
        Grip::Swing => (turn(0.5, 0.0), -0.75),
        // side-on, nose to the upper right, seen a little from above
        Grip::Aim { .. } | Grip::Shoulder => (turn(-PI * 0.5 - 0.42, 0.30), 0.42),
        Grip::Throw => (turn(0.0, 1.15), 0.5),
        Grip::Raise => (turn(0.45, 0.18), -0.16),
    };
    match kind {
        Drones | DroneSwarm => (turn(0.5, 0.25), 0.0),
        // a disc from straight above is a dinner plate
        RicochetDisc | Omnidisc => (turn(0.2, 0.72), 0.32),
        _ => (q, lean),
    }
}

/// The weapon's own portrait, over its blank patch.
pub fn weapon(b: &mut Board, kind: WeaponKind, units: f32) {
    let model = armory::model(kind);
    let (turn, lean) = pose(kind);
    let turn = Quat::from_rotation_z(lean) * turn;
    let parts = [soup(model.solid, turn, false), soup(model.glow, turn, true)];
    let reach = |slim: f32| 45.0 - 11.0 * ((slim - 0.30) / 0.5).clamp(0.0, 1.0);
    let (px, _) = shoot(b, &parts, units, Vec2::ZERO, reach, None);
    b.inked(3.0, hue::INK, |b| b.stamp(&px));
}

/// One of the five things he brought back (`milo::gear`), over its blank patch.
pub fn part(b: &mut Board, part: Part, shine: Shine, units: f32) {
    let (solid, glow, turn) = crate::milo::gear::portrait(part, shine);
    let parts = [soup(solid, turn, false), soup(glow, turn, true)];
    let (px, _) = shoot(b, &parts, units, Vec2::ZERO, |slim| 43.0 - 8.0 * slim, None);
    b.inked(3.0, hue::INK, |b| b.stamp(&px));
}

/// Where the eyes go in a helmet: the middle of the glass, its half-width and half-height, all
/// as a share of the picture.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub mid: Vec2,
    pub half: Vec2,
    /// The size of the `Patch::Eyes` picture to lay over it.
    pub eyes: f32,
}

/// Every suit is taken from the same distance, so a big hat looks big.
const HEADSHOT: Placed = Placed { scale: 74.0, origin: Vec2::new(0.0, 6.0) };

/// The head of a suit, face on, the glass empty (whoever shows it puts the eyes in, and they
/// move).
pub fn helmet(b: &mut Board, kind: SuitKind, units: f32) {
    let look = kind.look();
    let turn = Quat::from_rotation_y(PI);
    let h = suits::helmet_model(look);
    let mut parts = vec![soup(h.solid, turn, false), soup(h.glass, turn, false), soup(h.glow, turn, true)];
    if let Some((pin, ..)) = suits::loose_of(look.helmet) {
        let [solid, glow] = suits::loose_model(look);
        for (m, lit) in [(solid, false), (glow, true)] {
            let mut s = soup(m, turn, lit);
            for p in &mut s.pos {
                *p += turn * pin;
            }
            parts.push(s);
        }
    }
    let (px, _) = shoot(b, &parts, units, Vec2::ZERO, |_| 40.0, Some(HEADSHOT));
    b.inked(3.4, hue::INK, |b| b.stamp(&px));
}

/// Anybody at all, out of parts that are in place already (and whether each is a light), turned
/// to face the lens. `units` is how wide the board is.
pub fn figure(b: &mut Board, parts: Vec<(MeshData, Transform, bool)>, turn: Quat, units: f32, frame: Placed) {
    let parts: Vec<Soup> = parts
        .into_iter()
        .map(|(m, at, lit)| {
            let mut s = soup(m, Quat::IDENTITY, lit);
            s.pos.iter_mut().for_each(|p| *p = turn * at.transform_point(*p));
            s.nrm.iter_mut().for_each(|n| *n = turn * (at.rotation * *n));
            s
        })
        .collect();
    let (px, _) = shoot(b, &parts, units, Vec2::ZERO, |_| 40.0, Some(frame));
    b.inked(2.6, hue::INK, |b| b.stamp(&px));
}

/// Where the glass is on a head's patch, and how big the eyes in it are.
pub fn window(kind: SuitKind) -> Window {
    let v = suits::visor_of(kind.look().helmet);
    let k = HEADSHOT.scale / UNITS;
    Window {
        mid: Vec2::new(0.5, 0.5) + HEADSHOT.origin / UNITS + Vec2::new(0.0, -(v.y + 0.03 * v.h) * k),
        half: Vec2::new(v.w, v.h) * k,
        // `milo::animate` draws his eyes this much larger than life
        eyes: HEADSHOT.scale / EYE_SCALE * 1.22 * (v.h / 0.235).clamp(0.62, 1.0),
    }
}
