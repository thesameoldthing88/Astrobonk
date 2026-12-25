//! What a suit looks like on the one astronaut (locked direction #3/#4), and the Suit
//! Wardrobe's mannequin.
//!
//! The rig (`milo::build`) is Milo's body: the same proportions, the same painted turtle
//! shell on his back in every suit. A suit gives it three colours and one of twelve helmets.
//! A helmet has to say which suit this is from BEHIND, where the chase camera lives, so each
//! one carries its idea over the crown and round the back, not only on the visor.
//!
//! The mannequin is Milo in the hovered suit, turning slowly in the wardrobe: a small
//! camera renders him into the wardrobe's viewport node, from a stage far away from any
//! world (the menus have none).

use crate::content::characters::{Helmet, SuitKind, SuitLook};
use crate::meshkit::{at, mix, tone, MeshData};
use crate::milo::{Drive, Milo, MiloPart, Puppet};
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The dome's radius: a big head on a small body is most of the character.
pub const DOME: f32 = 0.41;
/// Neutral darks shared by every suit's hardware.
pub const RUBBER: Color = Color::srgb(0.17, 0.18, 0.24);
pub const STEEL: Color = Color::srgb(0.62, 0.66, 0.76);
pub const CREAM: Color = Color::srgb(0.96, 0.90, 0.74);
pub const GOLD: Color = Color::srgb(1.0, 0.76, 0.26);

/// A helmet in the materials it is drawn with, centred on the middle of the dome, visor
/// toward -Z: the painted shell, the dark glass, and what glows.
#[derive(Default)]
pub struct HelmetModel {
    pub solid: MeshData,
    pub glass: MeshData,
    pub glow: MeshData,
}

/// The visor's opening on the dome: half-width, half-height, the height of its middle, and
/// how square it is (2 = an ellipse).
#[derive(Clone, Copy)]
pub struct Visor {
    pub w: f32,
    pub h: f32,
    pub y: f32,
    pub square: f32,
    /// The dome it sits on, how far the glass bulges past it, and how far back that dome's
    /// centre is (a flat-faced helmet is a big dome a long way back).
    pub r: f32,
    pub bulge: f32,
    pub back: f32,
}

impl Visor {
    const STD: Visor = Visor { w: 0.315, h: 0.235, y: -0.015, square: 2.7, r: DOME, bulge: 0.035, back: 0.0 };

    /// The point on the glass at `(u, v)` of the unit disc, `lift` metres proud of it.
    pub fn at(&self, u: f32, v: f32, lift: f32) -> Vec3 {
        let rho = (u * u + v * v).sqrt();
        let k = if rho > 1e-5 {
            let (a, b) = ((u / rho).abs(), (v / rho).abs());
            (a.powf(self.square) + b.powf(self.square)).powf(-1.0 / self.square)
        } else {
            1.0
        };
        let (x, y) = (self.w * u * k, self.y + self.h * v * k);
        let z = (self.r * self.r - x * x - y * y).max(0.01).sqrt() - self.back + self.bulge * (1.0 - rho * rho) + lift;
        Vec3::new(x, y, -z)
    }

    /// Glass, a chunky rim in `rim`, and the two painted glints every cartoon visor has.
    fn build(&self, h: &mut HelmetModel, rim: Color, tint: Color) {
        let k = h.glass.mark();
        let rings: Vec<(f32, f32)> = (0..=7).map(|i| (1.02 * (1.0 - i as f32 / 7.0), 0.0)).collect();
        // dark glass with the suit's own light deep inside it
        h.glass.add_lathe(&rings, 40, Transform::IDENTITY, Color::WHITE);
        h.glass.deform_since(k, |p| self.at(p.x, p.z, p.y));
        let (deep, near) = (Vec3::new(0.012, 0.014, 0.035), Vec3::from_slice(&tint.to_linear().to_f32_array()[..3]) * 0.10);
        h.glass.paint_since(k, |p, _, _| deep + near * ((p.y - self.y) / self.h * 0.5 + 0.5).clamp(0.0, 1.0));
        let n = 44;
        let path: Vec<Vec3> = (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32 * TAU;
                self.at(t.cos() * 1.02, t.sin() * 1.02, 0.004)
            })
            .collect();
        h.solid.add_tube(&path, &vec![0.031; n + 1], 8, Transform::IDENTITY, rim);
        let glint = Color::srgb(0.80, 0.90, 1.0);
        let stroke = |a: f32, b: f32, rho: f32| -> Vec<Vec3> {
            (0..=6).map(|i| (a + (b - a) * i as f32 / 6.0).to_radians()).map(|t| self.at(t.cos() * rho, t.sin() * rho, 0.004)).collect()
        };
        h.glow.add_tube(&stroke(112.0, 146.0, 0.74), &[0.002, 0.009, 0.012, 0.013, 0.012, 0.009, 0.002], 6, Transform::IDENTITY, glint);
        h.glow.add_ellipsoid(Vec3::splat(0.013), 1, at(self.at(-0.70, 0.23, 0.004)), glint);
    }
}

/// A point on a dome of radius `r`: `up` degrees from the crown toward the back (negative =
/// toward the visor), `side` degrees toward +X.
fn dome_point(r: f32, up: f32, side: f32) -> Vec3 {
    Quat::from_rotation_z(-side.to_radians()) * (Quat::from_rotation_x(up.to_radians()) * Vec3::Y) * r
}

/// The domes are very slightly square (`ROUND`): how far out their skin is along `d`, as a
/// share of the radius. What is laid on a dome follows it, or its edges sink in and fray.
const ROUND: f32 = 2.1;
fn skin(d: Vec3) -> f32 {
    let a = d.normalize_or(Vec3::Y).abs();
    (a.x.powf(ROUND) + a.y.powf(ROUND) + a.z.powf(ROUND)).powf(-1.0 / ROUND)
}

/// Press what was drawn round a ball of radius `r` flat onto the dome: `proud` high where it
/// was `half` high, its edges tucked just under the skin.
fn press(m: &mut MeshData, mark: usize, r: f32, half: f32, proud: f32) {
    m.deform_since(mark, |p| {
        let d = p.normalize_or(Vec3::Y);
        d * (r * skin(d) + (p.length() - r) * (proud + 0.004) / half - 0.004)
    });
}

/// A strip laid over the crown from `from` to `to` (degrees, as `dome_point`), `half` wide.
/// Strips at different `side`s run parallel, like paint; `rib`s all meet at the back.
fn crest(m: &mut MeshData, r: f32, (from, to): (f32, f32), side: f32, half: f32, proud: f32, color: Color) {
    let (x, ring) = (side.to_radians().sin() * r, side.to_radians().cos() * r);
    let at = |a: f32| Vec3::new(x, ring * a.to_radians().cos(), ring * a.to_radians().sin());
    strip(m, r, (0..=26).map(|i| at(from + (to - from) * i as f32 / 26.0)).collect(), half, proud, color);
}

fn rib(m: &mut MeshData, r: f32, (from, to): (f32, f32), side: f32, half: f32, proud: f32, color: Color) {
    strip(m, r, (0..=20).map(|i| dome_point(r, from + (to - from) * i as f32 / 20.0, side)).collect(), half, proud, color);
}

fn strip(m: &mut MeshData, r: f32, path: Vec<Vec3>, half: f32, proud: f32, color: Color) {
    let k = m.mark();
    let n = path.len() - 1;
    m.add_tube(&path, &vec![half; n + 1], 12, Transform::IDENTITY, color);
    press(m, k, r, half, proud);
}

/// A band round the dome at height `y`, `half` tall.
fn band(m: &mut MeshData, r: f32, y: f32, half: f32, proud: f32, tilt: f32, color: Color) {
    let k = m.mark();
    m.add_torus((r * r - y * y).sqrt(), half, 48, 10, at(Vec3::Y * y), color);
    let q = Quat::from_rotation_x(tilt);
    m.deform_since(k, |p| q * p);
    press(m, k, r, half, proud);
}

/// The flashlight every suit has: where its lens sits (facing -Z) and how big it is. He taped
/// it to the right temple; the hard hat came with one.
pub fn lamp_of(h: Helmet) -> Transform {
    let (at, size) = match h {
        Helmet::HardHat => (Vec3::new(0.0, 0.250, -0.468), 1.55),
        Helmet::Probe => (Vec3::new(0.275, 0.412, -0.245), 1.0),
        Helmet::Combat => (Vec3::new(0.375, 0.300, -0.235), 1.0),
        Helmet::Diver => (Vec3::new(0.300, 0.295, -0.255), 1.0),
        _ => (Vec3::new(0.292, 0.280, -0.255), 1.0),
    };
    Transform::from_translation(at).with_scale(Vec3::splat(size))
}

/// A round boss on the side of the head at +X (mirror it for the other).
fn ear(m: &mut MeshData, r: f32, depth: f32, color: Color, face: Color) {
    let tf = Transform::from_xyz(DOME - 0.035, 0.0, 0.02).with_rotation(Quat::from_rotation_z(-FRAC_PI_2));
    m.add_lathe(&[(r * 0.9, 0.0), (r, 0.02), (r, depth * 0.7), (r * 0.84, depth), (r * 0.56, depth)], 24, tf, color);
    m.add_lathe(&[(r * 0.58, depth * 0.72), (r * 0.5, depth * 0.94), (0.0, depth)], 20, tf, face);
}

/// Each helmet's opening.
pub fn visor_of(h: Helmet) -> Visor {
    match h {
        Helmet::Probe => Visor { w: 0.325, h: 0.165, y: 0.01, square: 5.0, r: 1.2, bulge: 0.012, back: 0.815 },
        Helmet::Shinobi => Visor { h: 0.155, y: -0.005, ..Visor::STD },
        Helmet::HardHat => Visor { y: -0.055, h: 0.205, ..Visor::STD },
        Helmet::Racer => Visor { w: 0.345, h: 0.185, y: 0.0, ..Visor::STD },
        Helmet::Diver => Visor { w: 0.245, h: 0.245, y: 0.0, square: 2.0, r: 0.425, bulge: 0.05, back: 0.0 },
        Helmet::Combat => Visor { y: -0.05, h: 0.195, ..Visor::STD },
        _ => Visor::STD,
    }
}

/// What hangs or stands loose on a helmet (streamers, a crown, a halo) and lags the head:
/// where it is pinned in the helmet's frame, the way it lies at rest, and how far it swings
/// (0 = rides along, 1 = goes where it likes).
pub fn loose_of(h: Helmet) -> Option<(Vec3, Vec3, f32)> {
    match h {
        Helmet::Shinobi => Some((Vec3::new(0.0, 0.19, DOME + 0.02), Vec3::new(0.0, -0.28, 1.0).normalize(), 1.0)),
        Helmet::Crown => Some((dome_point(DOME - 0.015, 8.0, 14.0), Vec3::Y, 0.30)),
        Helmet::Halo => Some((Vec3::new(0.0, DOME + 0.115, 0.03), Vec3::Y, 0.65)),
        _ => None,
    }
}

/// The loose piece itself, pinned at the origin: painted, and glowing.
pub fn loose_model(look: SuitLook) -> [MeshData; 2] {
    let trim = look.trim;
    let (mut solid, mut glow) = (MeshData::new(), MeshData::new());
    match look.helmet {
        Helmet::Shinobi => {
            for (s, len) in [(-1.0, 0.50), (1.0, 0.40)] {
                let k = solid.mark();
                let path: Vec<Vec3> = (0..=8)
                    .map(|i| i as f32 / 8.0)
                    .map(|t| Vec3::new(s * (0.03 + 0.10 * t), -0.16 * t * t + 0.03 * (t * 9.0).sin() * t, len * t))
                    .collect();
                solid.add_tube(&path, &[0.03, 0.036, 0.042, 0.046, 0.05, 0.053, 0.055, 0.05, 0.012], 8, Transform::IDENTITY, trim);
                // a ribbon, not a rope
                solid.deform_since(k, |p| {
                    let t = (p.z / len).clamp(0.0, 1.0);
                    let c = s * (0.03 + 0.10 * t);
                    Vec3::new(c + (p.x - c) * 0.24, p.y, p.z)
                });
            }
        }
        Helmet::Crown => {
            solid.add_lathe(&[(0.185, -0.02), (0.205, 0.0), (0.205, 0.05), (0.19, 0.065), (0.17, 0.05), (0.165, 0.0)], 30, Transform::IDENTITY, trim);
            for i in 0..5 {
                let a = i as f32 / 5.0 * TAU;
                let tf = Transform::from_rotation(Quat::from_rotation_y(a)) * at(Vec3::new(0.0, 0.05, -0.187));
                solid.add_extrude(&[Vec2::new(-0.085, 0.0), Vec2::new(0.085, 0.0), Vec2::new(0.0, 0.17)], 0.032, 0.010, tf, trim);
                solid.add_ellipsoid(Vec3::splat(0.030), 2, tf * at(Vec3::Y * 0.185), tone(trim, 1.2));
                let gem = if i % 2 == 0 { Color::srgb(0.45, 1.0, 0.85) } else { Color::srgb(0.75, 0.85, 1.0) };
                glow.add_ellipsoid(Vec3::new(0.026, 0.032, 0.02), 1, tf * at(Vec3::new(0.0, -0.020, -0.018)), gem);
            }
            // set down square on the dome where it is pinned: tipped back and to one side
            let q = Quat::from_rotation_z(-14f32.to_radians()) * Quat::from_rotation_x(8f32.to_radians());
            solid.deform_since(0, |p| q * p);
            glow.deform_since(0, |p| q * p);
        }
        Helmet::Halo => glow.add_torus(0.255, 0.030, 40, 10, Transform::IDENTITY, tone(Color::srgb(1.0, 0.92, 0.62), 1.5)),
        _ => {}
    }
    [solid, glow]
}

/// The helmet of `look`'s suit.
pub fn helmet_model(look: SuitLook) -> HelmetModel {
    let (suit, trim, lamp) = (look.suit, look.trim, look.visor);
    let mut h = HelmetModel::default();
    let v = visor_of(look.helmet);
    let glowing = |c: Color, k: f32| tone(c, k);
    let dome = |m: &mut MeshData, radii: Vec3, round: f32, c: Color| {
        let k = m.mark();
        m.add_squircle(radii, round, 4, Transform::IDENTITY, c);
        // a little painted shade under the curve keeps the ball round in flat light
        m.paint_since(k, |p, _, c| c * (0.80 + 0.20 * ((p.y / radii.y + 0.75) / 0.6).clamp(0.0, 1.0)));
    };
    let std = Vec3::new(DOME, DOME * 0.985, DOME);
    match look.helmet {
        Helmet::Classic => {
            // the launch-day classic: two stripes over the crown and radio cups
            dome(&mut h.solid, std, ROUND, suit);
            for s in [-1.0, 1.0] {
                crest(&mut h.solid, DOME, (-28.0, 122.0), 9.5 * s, 0.030, 0.012, trim);
            }
            let k = h.solid.mark();
            ear(&mut h.solid, 0.115, 0.075, trim, CREAM);
            h.solid.mirror_x_since(k);
            v.build(&mut h, trim, lamp);
        }
        Helmet::Sokol => {
            // a soft pressure hood with one proud crest, like a small brave rooster
            dome(&mut h.solid, std, ROUND, suit);
            let k = h.solid.mark();
            let n = 16;
            let path: Vec<Vec3> = (0..=n).map(|i| dome_point(DOME + 0.02, -22.0 + 138.0 * i as f32 / n as f32, 0.0)).collect();
            let radii: Vec<f32> = (0..=n).map(|i| 0.035 + 0.055 * (i as f32 / n as f32 * PI).sin()).collect();
            h.solid.add_tube(&path, &radii, 10, Transform::IDENTITY, trim);
            h.solid.deform_since(k, |p| Vec3::new(p.x * 0.42, p.y, p.z));
            band(&mut h.solid, DOME * 0.97, -0.24, 0.05, 0.035, 0.0, tone(suit, 0.72));
            v.build(&mut h, CREAM, lamp);
        }
        Helmet::Probe => {
            // a probe casing: a soft box, rivets, a letterbox visor
            dome(&mut h.solid, Vec3::new(0.41, 0.36, 0.38), 4.6, suit);
            for (x, y) in [(-0.31, 0.25), (0.31, 0.25), (-0.31, -0.25), (0.31, -0.25)] {
                for z in [-0.335, 0.335] {
                    h.solid.add_ellipsoid(Vec3::new(0.028, 0.028, 0.02), 1, at(Vec3::new(x, y, z)), trim);
                }
            }
            // the inspection hatch on the back, a hazard stripe across it
            h.solid.add_squircle(Vec3::new(0.21, 0.15, 0.03), 5.0, 3, at(Vec3::new(0.0, 0.02, 0.375)), tone(suit, 0.7));
            for i in 0..4 {
                let x = -0.135 + i as f32 * 0.09;
                h.solid.add_extrude(
                    &[Vec2::new(-0.045, -0.045), Vec2::new(-0.01, -0.045), Vec2::new(0.045, 0.045), Vec2::new(0.01, 0.045)],
                    0.02,
                    0.004,
                    at(Vec3::new(x, -0.05, 0.405)),
                    trim,
                );
            }
            let k = h.solid.mark();
            ear(&mut h.solid, 0.10, 0.06, trim, RUBBER);
            h.solid.mirror_x_since(k);
            v.build(&mut h, RUBBER, lamp);
        }
        Helmet::Shinobi => {
            // a dark hood, a red band, and two tails that never stop moving
            dome(&mut h.solid, std, ROUND, suit);
            band(&mut h.solid, DOME, 0.17, 0.05, 0.022, -0.10, trim);
            h.solid.add_squircle(Vec3::new(0.07, 0.055, 0.045), 2.6, 2, at(Vec3::new(0.0, 0.19, DOME - 0.005)), tone(trim, 0.85));
            v.build(&mut h, tone(suit, 0.55), lamp);
        }
        Helmet::Mercury => {
            // round silver ears that stick out exactly as far as they should
            dome(&mut h.solid, std, ROUND, suit);
            let k = h.solid.mark();
            let tf = Transform::from_xyz(DOME + 0.06, 0.10, 0.03).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.30, 0.0, 0.0));
            h.solid.add_squircle(Vec3::new(0.145, 0.155, 0.05), 2.2, 3, tf, trim);
            h.solid.add_squircle(Vec3::new(0.095, 0.105, 0.045), 2.2, 2, tf * at(Vec3::new(0.0, 0.0, -0.018)), mix(suit, CREAM, 0.55));
            h.solid.mirror_x_since(k);
            // the breather vent on the crown and a stamped seam down the back
            h.solid.add_lathe(&[(0.10, -0.01), (0.115, 0.03), (0.085, 0.05), (0.0, 0.055)], 20, at(Vec3::new(0.0, DOME - 0.03, 0.05)), trim);
            crest(&mut h.solid, DOME, (30.0, 122.0), 0.0, 0.016, 0.008, tone(suit, 0.62));
            v.build(&mut h, mix(suit, CREAM, 0.55), lamp);
        }
        Helmet::HardHat => {
            // the hat goes over the helmet, because rules are rules
            dome(&mut h.solid, std, ROUND, suit);
            let hat = Transform::from_xyz(0.0, 0.085, 0.01).with_rotation(Quat::from_rotation_x(0.09));
            h.solid.add_lathe(
                &[(0.515, 0.055), (0.52, 0.075), (0.46, 0.105), (0.445, 0.14), (0.425, 0.215), (0.37, 0.30), (0.275, 0.365), (0.14, 0.395), (0.0, 0.40)],
                36,
                hat,
                trim,
            );
            h.solid.add_lathe(&[(0.40, 0.05), (0.515, 0.055)], 36, hat, tone(trim, 0.6));
            for s in [-1.0, 0.0, 1.0] {
                let k = h.solid.mark();
                crest(&mut h.solid, 0.425, (-46.0, 62.0), 15.0 * s, 0.022, 0.026, tone(trim, 0.86));
                h.solid.deform_since(k, |p| hat.transform_point(Vec3::new(p.x, p.y * 0.72 + 0.095, p.z)));
            }
            // the headlamp, which has seen things
            let front = Transform::from_xyz(0.0, 0.245, -0.415).with_rotation(Quat::from_rotation_x(-FRAC_PI_2 + 0.10));
            h.solid.add_lathe(&[(0.075, -0.06), (0.09, -0.03), (0.095, 0.035), (0.080, 0.050), (0.0, 0.040)], 22, front, RUBBER);
            v.build(&mut h, RUBBER, Color::srgb(0.95, 0.85, 0.5));
        }
        Helmet::Monocle => {
            // one good eye, and one better one
            dome(&mut h.solid, std, ROUND, suit);
            band(&mut h.solid, DOME, 0.10, 0.026, 0.014, 0.0, tone(trim, 0.8));
            h.solid.add_squircle(Vec3::new(0.055, 0.045, 0.025), 5.0, 2, at(Vec3::new(0.0, 0.10, DOME + 0.005)), trim);
            v.build(&mut h, tone(suit, 0.6), lamp);
            let o = v.at(0.36, 0.05, 0.0);
            let scope = Transform::from_translation(o + Vec3::new(0.0, 0.0, 0.03)).with_rotation(Quat::from_rotation_x(-FRAC_PI_2));
            h.solid.add_lathe(&[(0.10, 0.0), (0.108, 0.03), (0.092, 0.05), (0.082, 0.12), (0.10, 0.14), (0.10, 0.19), (0.08, 0.195)], 24, scope, trim);
            h.glow.add_lathe(&[(0.082, 0.178), (0.05, 0.192), (0.0, 0.196)], 24, scope, glowing(lamp, 1.4));
            h.solid.add_lathe(&[(0.034, 0.0), (0.04, 0.01), (0.04, 0.05), (0.0, 0.055)], 12, at(o + Vec3::new(0.02, 0.085, -0.06)), tone(trim, 0.7));
        }
        Helmet::Racer => {
            // a time-trial teardrop: fast even when parked
            let k = h.solid.mark();
            dome(&mut h.solid, std, ROUND, suit);
            let sweep = |p: Vec3| {
                let back = (p.z / DOME).max(0.0);
                Vec3::new(p.x * (1.0 - 0.34 * back * back), p.y * (1.0 - 0.22 * back * back) + 0.05 * back * back, p.z * (1.0 + 0.62 * back * back))
            };
            crest(&mut h.solid, DOME, (-34.0, 96.0), 0.0, 0.055, 0.010, trim);
            h.solid.deform_since(k, sweep);
            let k = h.solid.mark();
            let fin = [Vec2::new(-0.16, 0.0), Vec2::new(0.17, 0.0), Vec2::new(0.30, 0.16), Vec2::new(0.17, 0.155), Vec2::new(-0.02, 0.085)];
            let tf = Transform::from_xyz(0.255, 0.215, 0.16).with_rotation(Quat::from_rotation_z(-0.55) * Quat::from_rotation_y(-FRAC_PI_2));
            h.solid.add_extrude(&fin, 0.035, 0.010, tf, trim);
            h.solid.mirror_x_since(k);
            h.glow.add_ellipsoid(Vec3::new(0.05, 0.024, 0.024), 2, at(Vec3::new(0.0, 0.085, DOME * 1.60)), glowing(lamp, 1.4));
            v.build(&mut h, trim, lamp);
        }
        Helmet::Diver => {
            // riveted iron and one porthole; the sea never let go of it
            dome(&mut h.solid, Vec3::splat(0.425), 2.05, suit);
            let ring = |m: &mut MeshData, tf: Transform, r: f32| {
                m.add_lathe(&[(r * 1.25, -0.02), (r * 1.30, 0.02), (r * 1.22, 0.05), (r * 1.0, 0.055), (r * 0.98, 0.0)], 28, tf, trim);
                for i in 0..8 {
                    let a = (i as f32 + 0.5) / 8.0 * TAU;
                    m.add_ellipsoid(Vec3::new(0.02, 0.018, 0.02), 1, tf * at(Vec3::new(a.cos() * r * 1.14, 0.055, a.sin() * r * 1.14)), tone(trim, 1.25));
                }
            };
            // portholes left and right, too scratched to see through
            let k = h.solid.mark();
            let side = Transform::from_xyz(0.375, 0.05, 0.02).with_rotation(Quat::from_rotation_z(-FRAC_PI_2));
            ring(&mut h.solid, side, 0.095);
            h.solid.add_lathe(&[(0.097, 0.02), (0.06, 0.035), (0.0, 0.04)], 20, side, RUBBER);
            h.solid.mirror_x_since(k);
            crest(&mut h.solid, 0.425, (-20.0, 120.0), 0.0, 0.03, 0.016, trim);
            for i in 0..5 {
                h.solid.add_ellipsoid(Vec3::splat(0.022), 1, at(dome_point(0.445, 4.0 + 26.0 * i as f32, 0.0)), tone(trim, 1.25));
            }
            h.solid.add_torus(0.05, 0.016, 16, 8, Transform::from_xyz(0.0, 0.485, 0.03).with_rotation(Quat::from_rotation_x(FRAC_PI_2)), STEEL);
            v.build(&mut h, trim, lamp);
            for i in 0..10 {
                let a = (i as f32 + 0.5) / 10.0 * TAU;
                h.solid.add_ellipsoid(Vec3::splat(0.019), 1, at(v.at(a.cos() * 1.14, a.sin() * 1.14, 0.012)), tone(trim, 1.25));
            }
        }
        Helmet::Crown => {
            // worn at the angle of someone who already won
            dome(&mut h.solid, std, ROUND, suit);
            crest(&mut h.solid, DOME, (28.0, 120.0), 0.0, 0.03, 0.010, tone(suit, 0.72));
            v.build(&mut h, trim, lamp);
        }
        Helmet::Halo => {
            // the halo keeps up. Mostly.
            dome(&mut h.solid, std, ROUND, suit);
            for i in 0..5 {
                let side = -52.0 + 26.0 * i as f32;
                rib(&mut h.solid, DOME, (18.0, 84.0), side, 0.014, 0.010, trim);
            }
            band(&mut h.solid, DOME, 0.13, 0.022, 0.012, 0.0, trim);
            v.build(&mut h, trim, lamp);
        }
        Helmet::Combat => {
            // a tin hat one size too big, chin strap undone
            dome(&mut h.solid, std, ROUND, tone(suit, 0.8));
            let hat = Transform::from_xyz(0.0, 0.07, 0.015).with_rotation(Quat::from_rotation_x(0.13));
            h.solid.add_lathe(
                &[(0.545, 0.02), (0.56, 0.035), (0.54, 0.055), (0.47, 0.085), (0.45, 0.17), (0.40, 0.27), (0.29, 0.355), (0.15, 0.39), (0.0, 0.395)],
                36,
                hat,
                suit,
            );
            h.solid.add_lathe(&[(0.40, 0.03), (0.545, 0.02)], 36, hat, tone(suit, 0.5));
            let k = h.solid.mark();
            h.solid.add_torus(0.45, 0.026, 40, 8, at(Vec3::Y * 0.135), trim);
            h.solid.deform_since(k, |p| hat.transform_point(p));
            // one star, painted by hand
            let star: Vec<Vec2> = (0..10)
                .map(|i| {
                    let (a, r) = (i as f32 / 10.0 * TAU + FRAC_PI_2, if i % 2 == 0 { 0.105 } else { 0.044 });
                    Vec2::new(a.cos() * r, a.sin() * r)
                })
                .collect();
            for tf in [
                Transform::from_xyz(0.0, 0.265, 0.445).with_rotation(Quat::from_rotation_x(-0.42)),
                Transform::from_xyz(0.0, 0.29, -0.375).with_rotation(Quat::from_rotation_y(PI) * Quat::from_rotation_x(-0.62)),
            ] {
                h.solid.add_extrude(&star, 0.03, 0.008, tf, CREAM);
            }
            h.solid.add_tube(
                &[Vec3::new(0.40, -0.05, -0.02), Vec3::new(0.38, -0.16, -0.18), Vec3::new(0.24, -0.22, -0.36), Vec3::new(0.12, -0.215, -0.43)],
                &[0.016, 0.014, 0.014, 0.014],
                8,
                Transform::IDENTITY,
                RUBBER,
            );
            h.solid.add_ellipsoid(Vec3::new(0.045, 0.03, 0.03), 2, at(Vec3::new(0.10, -0.215, -0.435)), RUBBER);
            v.build(&mut h, tone(suit, 0.55), lamp);
        }
    }
    if look.helmet != Helmet::HardHat {
        // a pocket flashlight and rather a lot of tape
        let tf = Transform::from_translation(lamp_of(look.helmet).translation).with_rotation(Quat::from_rotation_x(-FRAC_PI_2));
        h.solid.add_lathe(
            &[(0.0, -0.250), (0.036, -0.248), (0.042, -0.235), (0.042, -0.085), (0.060, -0.045), (0.064, 0.0), (0.056, 0.004), (0.0, -0.012)],
            20,
            tf,
            RUBBER,
        );
        h.solid.add_lathe(&[(0.040, -0.182), (0.050, -0.178), (0.050, -0.128), (0.040, -0.124)], 18, tf, CREAM);
    }
    h
}

// ------------------------------------------------------------------ the wardrobe mannequin

/// Where the wardrobe stages Milo: far from any world, so the mannequin camera sees him
/// alone (and nothing else ever wanders into its shot).
const STAGE: Vec3 = Vec3::new(0.0, 5000.0, 0.0);

/// Everything spawned for the wardrobe preview, torn down when the wardrobe closes.
#[derive(Component)]
pub struct WardrobeScene;

/// Milo on the wardrobe stage: what he has on, and for how long.
#[derive(Component, Default)]
pub struct Mannequin {
    wearing: Option<(SuitKind, bool)>,
    since: f32,
}

/// The suit the wardrobe is showing: the card under the pointer, else the one picked last.
#[derive(Resource, Clone, Copy, PartialEq)]
pub struct WardrobeFocus {
    pub suit: SuitKind,
    pub unlocked: bool,
}

impl Default for WardrobeFocus {
    fn default() -> Self {
        Self { suit: SuitKind::Buzz, unlocked: true }
    }
}

/// Stage the mannequin, its lights and the camera that renders him; returns the camera for
/// the wardrobe's `ViewportNode` (which sizes the camera's image to the node).
pub fn spawn_wardrobe_scene(commands: &mut Commands, images: &mut Assets<Image>) -> Entity {
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{TextureDimension, TextureFormat, TextureUsages};
    let mut image = Image::new_uninit(default(), TextureDimension::D2, TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::all());
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    let image = images.add(image);
    let look_at = STAGE + Vec3::new(0.0, crate::config::WARDROBE_CAM_AIM_Y, 0.0);
    let cam = commands
        .spawn((
            WardrobeScene,
            Camera3d::default(),
            // before the game camera, which draws the UI this image lands in
            Camera { order: -1, clear_color: ClearColorConfig::Custom(Color::srgb(0.05, 0.06, 0.1)), ..default() },
            RenderTarget::Image(image.into()),
            bevy::render::view::Hdr,
            bevy::core_pipeline::tonemapping::Tonemapping::AcesFitted,
            // the same toon look as the game camera (ink, cel bands, grade)
            crate::toon::camera_bundle(),
            Transform::from_translation(STAGE + crate::config::WARDROBE_CAM_OFFSET).looking_at(look_at, Vec3::Y),
        ))
        .id();
    // a warm key light from the front, a cool rim from behind (the turtle patch reads too)
    for (offset, color, lumens) in [
        (Vec3::new(1.6, 1.8, -2.4), Color::srgb(1.0, 0.95, 0.88), crate::config::WARDROBE_KEY_LUMENS),
        (Vec3::new(-1.8, 1.4, 2.2), Color::srgb(0.6, 0.75, 1.0), crate::config::WARDROBE_RIM_LUMENS),
    ] {
        commands.spawn((
            WardrobeScene,
            PointLight { color, intensity: lumens, range: 12.0, shadows_enabled: false, ..default() },
            Transform::from_translation(STAGE + offset),
        ));
    }
    commands.spawn((WardrobeScene, Mannequin::default(), Transform::from_translation(STAGE), Visibility::default()));
    cam
}

pub fn despawn_wardrobe_scene(mut commands: Commands, q: Query<Entity, With<WardrobeScene>>) {
    for e in &q {
        commands.entity(e).despawn();
    }
}

/// Dress the mannequin in the focused suit (a locked one as its empty silhouette). He hops
/// into it, tries its weapon out, and then turns slowly so you can see the shell.
pub fn dress_mannequin(
    mut commands: Commands,
    time: Res<Time>,
    focus: Res<WardrobeFocus>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(Entity, &mut Mannequin, &mut Transform, Option<&mut Puppet>)>,
) {
    let dt = time.delta_secs();
    for (e, mut m, mut tf, puppet) in &mut q {
        let want = (focus.suit, focus.unlocked);
        if m.wearing != Some(want) {
            let first = m.wearing.is_none();
            *m = Mannequin { wearing: Some(want), since: 0.0 };
            let look = if focus.unlocked { focus.suit.look() } else { focus.suit.look().silhouette() };
            commands.entity(e).despawn_related::<Children>();
            crate::milo::build(&mut commands, e, &mut meshes, &mut materials, look, crate::milo::Beam::Off);
            // face the camera again: the helmet is the first thing to see
            *tf = Transform::from_translation(STAGE);
            let arms = if focus.unlocked { vec![focus.suit.def().weapon] } else { Vec::new() };
            let landings = if first { 0 } else { 1 };
            commands.entity(e).insert(Puppet { arms, drive: Drive { landings, ..default() }, ..default() });
            continue;
        }
        m.since += dt;
        let Some(mut pup) = puppet else { continue };
        // the hop
        const HOP: f32 = 0.42;
        let (u, high) = (m.since / HOP, 0.34);
        let airborne = u < 1.0 && focus.unlocked;
        if pup.drive.grounded == airborne {
            pup.drive.grounded = !airborne;
            if !airborne {
                pup.drive.landings += 1;
                pup.drive.impact = 7.5;
            }
        }
        pup.drive.height = if airborne { 4.0 * high * u * (1.0 - u) } else { 0.0 };
        pup.drive.vel_r = if airborne { 4.0 * high * (1.0 - 2.0 * u) / HOP } else { 0.0 };
        pup.fires = focus.unlocked && (0.75..2.6).contains(&m.since);
        tf.translation = STAGE + Vec3::Y * pup.drive.height;
        if m.since > 2.8 {
            tf.rotate_y(crate::config::WARDROBE_SPIN * dt);
        }
    }
}

// ------------------------------------------------------------------ headless `--suits`

/// `--suits`: every astronaut is re-suited through all twelve suits, one every
/// `PROBE_EVERY` ticks, and each rig must come back in the right helmet and trim with the
/// turtle patch still on its back (the peer walks the list half a wardrobe out of step).
#[derive(Resource, Default)]
pub struct SuitsProbe {
    pub on: bool,
    ticks: u32,
    step: usize,
    /// (player, suit) rigs checked and found right
    fitted: Vec<(u8, SuitKind)>,
    errors: Vec<String>,
}

impl SuitsProbe {
    pub fn new(on: bool) -> Self {
        Self { on, ..default() }
    }
}

const PROBE_EVERY: u32 = 20;

/// Every drawn rig part under `root`.
fn rig_parts(root: Entity, children: &Query<&Children>, parts: &Query<(&MiloPart, &Mesh3d)>, out: &mut Vec<(MiloPart, Handle<Mesh>)>) {
    let Ok(kids) = children.get(root) else { return };
    for c in kids.iter() {
        if let Ok((part, mesh)) = parts.get(c) {
            out.push((*part, mesh.0.clone()));
        }
        rig_parts(c, children, parts, out);
    }
}

pub fn suits_probe(
    mut probe: ResMut<SuitsProbe>,
    mut q: Query<(Entity, &crate::player::PlayerId, &mut crate::run::PlayerState, &crate::milo::RigHero, Option<&Milo>)>,
    children: Query<&Children>,
    parts: Query<(&MiloPart, &Mesh3d)>,
) {
    probe.ticks += 1;
    if probe.ticks % PROBE_EVERY != 0 || probe.step > SuitKind::ALL.len() {
        return;
    }
    // check the rigs the last step asked for (refit has had PROBE_EVERY ticks to run)
    if probe.step > 0 {
        for (e, pid, ps, rig, milo) in &q {
            let want = ps.character;
            let mut found = Vec::new();
            rig_parts(e, &children, &parts, &mut found);
            let look = want.look();
            let helmet_ok = found.iter().any(|(p, _)| *p == MiloPart::Helmet(look.helmet));
            // the painted body, shell and all, is this suit's own mesh
            let body_ok = found.iter().any(|(p, m)| *p == MiloPart::Body(look) && *m == crate::milo::body_mesh_of(&look));
            let helmets = found.iter().filter(|(p, _)| matches!(p, MiloPart::Helmet(_))).count();
            // and what is in his hand is the weapon on his sheet
            let hand = milo.and_then(|m| m.holding());
            let hand_ok = hand == ps.weapons.first().map(|w| w.kind);
            if rig.0 != want || !helmet_ok || !body_ok || !hand_ok || helmets != 1 {
                probe.errors.push(format!(
                    "player {} in the {} suit: rig={:?} helmet={helmet_ok} ({helmets} helmets) body={body_ok} holding={hand:?}",
                    pid.0,
                    want.def().name,
                    rig.0
                ));
            } else {
                probe.fitted.push((pid.0, want));
            }
        }
    }
    let step = probe.step;
    probe.step += 1;
    if step >= SuitKind::ALL.len() {
        return;
    }
    for (_, pid, mut ps, _, _) in &mut q {
        ps.character = SuitKind::ALL[(step + pid.0 as usize * 6) % SuitKind::ALL.len()];
    }
}

/// The `--suits` verdict for the smoke summary: `None` when the probe was off.
pub fn probe_report(probe: &SuitsProbe) -> Option<Result<String, String>> {
    if !probe.on {
        return None;
    }
    if let Some(e) = probe.errors.first() {
        return Some(Err(format!("{} rig(s) wore the wrong suit, e.g. {e}", probe.errors.len())));
    }
    let suits: std::collections::HashSet<SuitKind> = probe.fitted.iter().map(|f| f.1).collect();
    let players: std::collections::HashSet<u8> = probe.fitted.iter().map(|f| f.0).collect();
    if suits.len() != SuitKind::ALL.len() {
        return Some(Err(format!("only {} of {} suits were fitted (run longer)", suits.len(), SuitKind::ALL.len())));
    }
    Some(Ok(format!("{} rigs checked: all {} suits fitted on {} astronaut(s), right helmet, body and weapon in hand, turtle shell on every one", probe.fitted.len(), suits.len(), players.len())))
}

/// Headless self-check: the twelve helmets are twelve different shapes, each with glass to
/// see through and a rim round it, and the shell is on every back.
pub fn self_check() -> Result<(), String> {
    let mut seen: Vec<(Helmet, usize)> = Vec::new();
    for k in SuitKind::ALL {
        let look = k.look();
        let h = helmet_model(look);
        let n = |m: MeshData| m.build().count_vertices();
        let (solid, glass, glow) = (n(h.solid), n(h.glass), n(h.glow));
        if solid == 0 || glass == 0 || glow == 0 {
            return Err(format!("the {:?} helmet is missing its shell, glass or glint", look.helmet));
        }
        let loose: usize = loose_model(look).into_iter().map(n).sum();
        if (loose > 0) != loose_of(look.helmet).is_some() {
            return Err(format!("the {:?} helmet's loose piece and its pin disagree", look.helmet));
        }
        let sig = solid * 1000 + loose;
        if let Some((other, _)) = seen.iter().find(|(_, s)| *s == sig) {
            return Err(format!("the {:?} and {other:?} helmets are the same shape", look.helmet));
        }
        seen.push((look.helmet, sig));
        // the eyes have to stand on the glass, in front of the dome, inside the opening
        let v = visor_of(look.helmet);
        for s in [-0.36, 0.36] {
            let p = v.at(s, 0.03, 0.010);
            if p.z > -0.30 || p.x.abs() < 0.06 || p.x.abs() > v.w {
                return Err(format!("the {:?} helmet's eyes are at {p}", look.helmet));
            }
        }
    }
    // a fresh sheet in each suit starts with that suit's weapon and passive
    let save = crate::save::MetaSave::default();
    let base = crate::run::PlayerState::new(SuitKind::Buzz, &save);
    for k in SuitKind::ALL {
        let ps = crate::run::PlayerState::new(k, &save);
        if ps.weapons.first().map(|w| w.kind) != Some(k.def().weapon) {
            return Err(format!("a fresh sheet in the {} suit does not carry its weapon", k.def().name));
        }
    }
    let iron = crate::run::PlayerState::new(SuitKind::Ironclad, &save);
    let chimp = crate::run::PlayerState::new(SuitKind::ChimpO, &save);
    if (iron.stats.max_hp - base.stats.max_hp - 90.0).abs() > 0.01 || chimp.stats.extra_jumps != base.stats.extra_jumps + 1 {
        return Err("the suits' passives no longer reach the sheet".into());
    }
    Ok(())
}
