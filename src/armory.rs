//! What Milo carries: one model per weapon, how he holds it, and the message that says it
//! went off.
//!
//! The first weapon on the sheet is in his hand; the rest float round him like moons
//! (`milo::animate`), so a build can be read at a glance. Presentation only: the hits are
//! `combat::weapon_fire`'s, which writes [`WeaponFired`] so the hand, the recoil and the
//! swing happen on the frame the hit does.
//!
//! Every model stands in its grip's own frame (see [`Grip`]), about life size for a man 1.7 m
//! tall with a head like that. Colours are baked; what glows is a second mesh.

use crate::content::weapons::WeaponKind;
use crate::meshkit::{at, mix, tone, MeshData};
use crate::suits::{CREAM, GOLD, RUBBER, STEEL};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// A weapon went off: whose, which, and the way it was aimed (world space, tangent).
#[derive(Message, Clone, Copy)]
pub struct WeaponFired {
    pub owner: Entity,
    pub kind: WeaponKind,
    pub aim: Vec3,
    /// A swing: how far out it hit, metres (0 for anything else).
    pub reach: f32,
    /// All the way round (Anti-Grav Boots, off the ground).
    pub ring: bool,
}

/// A friend's weapon went off on a joiner's screen. Nobody there fires it: his arm goes through the
/// motions on the weapon's own clock (`milo::animate`), and this is for whoever listens.
#[derive(Message, Clone, Copy)]
pub struct Mimed {
    pub owner: Entity,
    pub kind: WeaponKind,
}

/// Lightning jumped from `owner` along `path` (the first point is where they stand). `held`: out
/// of the weapon itself, wherever that is being held up.
#[derive(Message, Clone)]
pub struct Arced {
    pub owner: Entity,
    pub kind: WeaponKind,
    pub path: Vec<Vec3>,
    pub held: bool,
}

/// How a weapon is held, and so how it stands in its own frame (the hand is the origin).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    /// Swung in both hands and carried on the shoulder: the business end is up +Y.
    Swing,
    /// Aimed: barrel along -Z. `two` = big enough to need the other hand under it.
    Aim { two: bool },
    /// Leaves the hand and turns up in it again: flat in XZ, thrown toward -Z.
    Throw,
    /// Held up and rung, squeezed, shaken or waved: upright, +Y.
    Raise,
    /// Rides on the shoulder, barrel along -Z.
    Shoulder,
}

pub fn grip(kind: WeaponKind) -> Grip {
    use WeaponKind::*;
    match kind {
        Wrench | MegaWrench => Grip::Swing,
        LaserPistol => Grip::Aim { two: false },
        RivetGun | GatlingLaser | Riveter9000 | MiningLaser | DeathRay | CryoVent | AbsoluteZero | BrownNote => Grip::Aim { two: true },
        Kunai | BladeStorm | Boomerang | SatelliteArray | RicochetDisc | Omnidisc | YoYo | SwordYo => Grip::Throw,
        MeatballComet | RaguRain | Tesla | StormCore | StaticCling | FullDischarge | SonicWhoopee | CosmonautsBell | Angelus | Drones | DroneSwarm => Grip::Raise,
        RocketPod | MirvPod => Grip::Shoulder,
    }
}

/// Where a weapon lets go of what it fires, in its grip's frame.
pub fn muzzle(kind: WeaponKind) -> Vec3 {
    use WeaponKind::*;
    match kind {
        LaserPistol | RivetGun | Riveter9000 => Vec3::new(0.0, 0.09, -0.46),
        GatlingLaser => Vec3::new(0.0, 0.10, -0.70),
        MiningLaser | DeathRay => Vec3::new(0.0, 0.10, -0.56),
        CryoVent | AbsoluteZero => Vec3::new(0.0, 0.10, -0.32),
        BrownNote => Vec3::new(0.0, 0.10, -0.40),
        RocketPod | MirvPod => Vec3::new(0.0, 0.0, -0.46),
        Tesla => Vec3::new(0.0, 0.55, 0.0),
        StormCore => Vec3::new(0.0, 0.36, 0.0),
        StaticCling => Vec3::new(0.0, 0.34, 0.0),
        FullDischarge => Vec3::new(0.0, 0.58, 0.0),
        MeatballComet => Vec3::new(0.0, 0.66, 0.0),
        RaguRain => Vec3::new(0.0, 0.45, 0.0),
        _ => Vec3::ZERO,
    }
}

/// A weapon's painted mesh and its glowing one.
pub struct Model {
    pub solid: MeshData,
    pub glow: MeshData,
}

const WOOD: Color = Color::srgb(0.62, 0.40, 0.24);
const TAPE: Color = Color::srgb(0.95, 0.66, 0.24);
const BRASS: Color = Color::srgb(0.86, 0.62, 0.28);

/// Turn a +Y model part to point along -Z (barrels, nozzles, lenses).
fn fwd(pos: Vec3) -> Transform {
    Transform::from_translation(pos).with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
}

/// A pistol grip and trigger guard under a body at the origin.
fn pistol_grip(m: &mut MeshData, c: Color) {
    let tf = Transform::from_xyz(0.0, -0.035, 0.02).with_rotation(Quat::from_rotation_x(0.28));
    m.add_squircle(Vec3::new(0.034, 0.095, 0.045), 3.4, 2, tf, c);
}

/// A handle up +Y from `y0` to `y1`.
fn handle(m: &mut MeshData, y0: f32, y1: f32, r: f32, c: Color) {
    m.add_lathe(&[(0.0, y0 - r * 0.6), (r * 0.8, y0 - r * 0.4), (r, y0), (r * 0.92, (y0 + y1) * 0.5), (r, y1), (0.0, y1)], 14, Transform::IDENTITY, c);
}

pub fn model(kind: WeaponKind) -> Model {
    use WeaponKind::*;
    let sig = kind.def().color;
    let (mut m, mut g) = (MeshData::new(), MeshData::new());
    let lit = |k: f32| tone(sig, k);
    match kind {
        Wrench | MegaWrench => {
            // far too big for any bolt on the ship
            let big = kind == MegaWrench;
            let metal = if big { mix(GOLD, STEEL, 0.15) } else { STEEL };
            let k = m.mark();
            m.add_squircle(Vec3::new(0.052, 0.40, 0.036), 3.2, 3, at(Vec3::Y * 0.34), metal);
            // a groove down the handle, painted in the maker's colour
            m.add_squircle(Vec3::new(0.026, 0.25, 0.041), 3.4, 2, at(Vec3::Y * 0.34), if big { RUBBER } else { tone(metal, 0.55) });
            // the open jaw
            let jaw: Vec<Vec2> = {
                let mut v: Vec<Vec2> = Vec::new();
                for i in 0..=20 {
                    let a = (118.0 + 304.0 * i as f32 / 20.0f32).to_radians();
                    v.push(Vec2::new(a.cos() * 0.215, a.sin() * 0.205));
                }
                v.extend([Vec2::new(0.075, 0.075), Vec2::new(0.062, 0.005), Vec2::new(0.0, -0.035), Vec2::new(-0.062, 0.005), Vec2::new(-0.075, 0.075)]);
                v
            };
            m.add_extrude(&jaw, 0.125, 0.028, Transform::from_xyz(0.0, 0.86, 0.0).with_rotation(Quat::from_rotation_z(-0.26)), metal);
            // the ring end
            m.add_torus(0.078, 0.036, 22, 10, Transform::from_xyz(0.0, -0.12, 0.0).with_rotation(Quat::from_rotation_x(FRAC_PI_2)), metal);
            for i in 0..5 {
                m.add_torus(0.044, 0.017, 14, 6, Transform::from_xyz(0.0, 0.0 + 0.042 * i as f32, 0.0).with_scale(Vec3::new(1.12, 1.0, 0.86)), TAPE);
            }
            if big {
                m.deform_since(k, |p| Vec3::new(p.x * 1.32, p.y * 1.22, p.z * 1.42));
                for s in [-1.0, 1.0] {
                    let tf = Transform::from_xyz(0.17 * s, 0.86, 0.11).with_rotation(Quat::from_rotation_x(FRAC_PI_2));
                    m.add_lathe(&[(0.0, -0.06), (0.05, -0.04), (0.045, 0.03), (0.07, 0.09)], 14, tf, RUBBER);
                    g.add_lathe(&[(0.062, 0.075), (0.03, 0.12), (0.0, 0.20)], 12, tf, lit(1.5));
                }
                g.add_squircle(Vec3::new(0.016, 0.24, 0.066), 3.0, 2, at(Vec3::Y * 0.42), lit(1.3));
            }
        }
        LaserPistol => {
            // every ray gun on every lunchbox
            pistol_grip(&mut m, RUBBER);
            m.add_squircle(Vec3::new(0.065, 0.075, 0.135), 2.4, 3, at(Vec3::new(0.0, 0.085, -0.03)), CREAM);
            m.add_lathe(&[(0.045, 0.0), (0.040, 0.06), (0.030, 0.22), (0.030, 0.30)], 16, fwd(Vec3::new(0.0, 0.09, -0.12)), CREAM);
            for (i, r) in [0.092, 0.076, 0.060].into_iter().enumerate() {
                m.add_lathe(&[(r * 0.8, -0.010), (r, 0.0), (r * 0.8, 0.010)], 22, fwd(Vec3::new(0.0, 0.09, -0.19 - 0.065 * i as f32)), sig);
            }
            let fin = [Vec2::new(-0.10, 0.0), Vec2::new(0.09, 0.0), Vec2::new(0.13, 0.12), Vec2::new(0.05, 0.10)];
            m.add_extrude(&fin, 0.022, 0.006, Transform::from_xyz(0.0, 0.145, 0.0).with_rotation(Quat::from_rotation_y(-FRAC_PI_2)), sig);
            g.add_ellipsoid(Vec3::splat(0.043), 2, at(Vec3::new(0.0, 0.09, -0.445)), lit(1.7));
        }
        GatlingLaser => {
            pistol_grip(&mut m, RUBBER);
            m.add_squircle(Vec3::new(0.115, 0.125, 0.20), 3.0, 3, at(Vec3::new(0.0, 0.10, 0.03)), CREAM);
            m.add_lathe(&[(0.13, -0.02), (0.145, 0.0), (0.13, 0.03)], 24, fwd(Vec3::new(0.0, 0.10, -0.17)), sig);
            for i in 0..6 {
                let a = i as f32 / 6.0 * TAU;
                let o = Vec3::new(a.cos() * 0.075, 0.10 + a.sin() * 0.075, -0.15);
                m.add_lathe(&[(0.026, 0.0), (0.024, 0.46), (0.032, 0.48), (0.032, 0.52)], 10, fwd(o), STEEL);
                g.add_ellipsoid(Vec3::splat(0.022), 1, at(o + Vec3::new(0.0, 0.0, -0.53)), lit(1.8));
            }
            m.add_lathe(&[(0.105, -0.015), (0.115, 0.0), (0.105, 0.015)], 24, fwd(Vec3::new(0.0, 0.10, -0.50)), RUBBER);
        }
        RivetGun | Riveter9000 => {
            // site-issue yellow, a drum of rivets on top
            let two = kind == Riveter9000;
            pistol_grip(&mut m, RUBBER);
            let body = if two { mix(sig, RUBBER, 0.12) } else { sig };
            m.add_squircle(Vec3::new(if two { 0.135 } else { 0.085 }, 0.095, 0.21), 4.2, 3, at(Vec3::new(0.0, 0.09, -0.04)), body);
            for i in 0..3 {
                m.add_squircle(Vec3::new(if two { 0.139 } else { 0.089 }, 0.098, 0.014), 6.0, 2, at(Vec3::new(0.0, 0.09, 0.05 + 0.045 * i as f32)), RUBBER);
            }
            let barrels: &[f32] = if two { &[-0.07, 0.07] } else { &[0.0] };
            for x in barrels {
                m.add_lathe(&[(0.062, 0.0), (0.062, 0.15), (0.048, 0.16), (0.048, 0.22), (0.030, 0.225), (0.0, 0.17)], 18, fwd(Vec3::new(*x, 0.09, -0.23)), STEEL);
                g.add_lathe(&[(0.030, 0.221), (0.0, 0.226)], 14, fwd(Vec3::new(*x, 0.09, -0.23)), lit(1.3));
            }
            let drum = Transform::from_xyz(0.0, 0.235, -0.04).with_rotation(Quat::from_rotation_z(FRAC_PI_2));
            m.add_lathe(&[(0.0, -0.065), (0.10, -0.06), (0.11, -0.04), (0.11, 0.04), (0.10, 0.06), (0.0, 0.065)], 22, drum, RUBBER);
            for i in 0..6 {
                let a = i as f32 / 6.0 * TAU;
                for s in [-1.0, 1.0] {
                    m.add_ellipsoid(Vec3::new(0.022, 0.012, 0.022), 1, drum * at(Vec3::new(a.cos() * 0.068, 0.064 * s, a.sin() * 0.068)), STEEL);
                }
            }
        }
        Kunai | BladeStorm => {
            let blade = |m: &mut MeshData, tf: Transform| {
                // a leaf of steel with a ridge: two halves of a diamond section
                let (tip, shoulder, tang) = (Vec3::new(0.0, 0.0, -0.52), 0.075, Vec3::new(0.0, 0.0, -0.10));
                for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
                    let (a, b, c) = (tip, Vec3::new(shoulder * sx, 0.0, -0.21), Vec3::new(0.0, 0.026 * sy, -0.22));
                    let shade = if sx * sy > 0.0 { 1.0 } else { 0.72 };
                    m.add_tri(a, b, c, tf, tone(STEEL, 1.15 * shade));
                    m.add_tri(tang, b, c, tf, tone(STEEL, 0.9 * shade));
                }
                m.add_lathe(&[(0.022, 0.0), (0.024, 0.20)], 10, tf * fwd(Vec3::new(0.0, 0.0, 0.10)), Color::srgb(0.86, 0.20, 0.30));
                m.add_torus(0.040, 0.013, 16, 8, tf * at(Vec3::new(0.0, 0.0, 0.14)), STEEL);
            };
            if kind == Kunai {
                blade(&mut m, Transform::IDENTITY);
            } else {
                for a in [-0.55f32, 0.0, 0.55] {
                    blade(&mut m, Transform::from_rotation(Quat::from_rotation_y(a)) * at(Vec3::new(0.0, 0.0, -0.05)));
                    let q = Quat::from_rotation_y(a);
                    g.add_ellipsoid(Vec3::new(0.012, 0.012, 0.15), 1, Transform::from_translation(q * Vec3::new(0.0, 0.03, -0.34)).with_rotation(q), lit(1.5));
                }
            }
        }
        Boomerang => {
            // painted by hand, badly, with love
            let k = m.mark();
            let arm: Vec<Vec3> = (0..=12)
                .map(|i| i as f32 / 12.0 * 2.0 - 1.0)
                .map(|t| Vec3::new(0.40 * t, 0.0, 0.34 * t.abs().powf(1.35) - 0.16))
                .collect();
            let radii: Vec<f32> = (0..=12).map(|i| i as f32 / 12.0 * 2.0 - 1.0).map(|t: f32| 0.085 - 0.022 * t.abs()).collect();
            m.add_tube(&arm, &radii, 12, Transform::IDENTITY, CREAM);
            m.deform_since(k, |p| Vec3::new(p.x, p.y * 0.40, p.z));
            let (c, stripe) = (Vec3::from_slice(&sig.to_linear().to_f32_array()[..3]), 0.40);
            m.paint_since(k, |p, _, old| if (p.x.abs() / 0.40 * 5.0).fract() < stripe && p.x.abs() > 0.05 { c } else { old });
        }
        SatelliteArray => {
            // a boomerang that joined the space programme
            m.add_squircle(Vec3::new(0.085, 0.085, 0.11), 3.4, 2, Transform::IDENTITY, GOLD);
            for s in [-1.0, 1.0] {
                m.add_squircle(Vec3::new(0.17, 0.010, 0.095), 7.0, 3, at(Vec3::new(0.30 * s, 0.0, 0.0)), Color::srgb(0.16, 0.26, 0.62));
                for i in 0..3 {
                    m.add_box(Vec3::new(0.010, 0.026, 0.20), at(Vec3::new((0.20 + 0.10 * i as f32) * s, 0.0, 0.0)), STEEL);
                }
            }
            m.add_lathe(&[(0.0, 0.0), (0.075, 0.015), (0.13, 0.06), (0.14, 0.075), (0.12, 0.06), (0.0, 0.02)], 24, fwd(Vec3::new(0.0, 0.03, -0.11)), CREAM);
            g.add_ellipsoid(Vec3::splat(0.032), 1, at(Vec3::new(0.0, 0.03, -0.20)), lit(1.7));
        }
        MiningLaser | DeathRay => {
            // a drill that got ideas
            let ray = kind == DeathRay;
            pistol_grip(&mut m, RUBBER);
            let shell = if ray { Color::srgb(0.26, 0.24, 0.32) } else { TAPE };
            m.add_lathe(&[(0.0, -0.22), (0.075, -0.20), (0.105, -0.13), (0.115, 0.0), (0.115, 0.12), (0.095, 0.17), (0.095, 0.22), (0.075, 0.24)], 24, fwd(Vec3::new(0.0, 0.10, -0.02)), shell);
            for i in 0..3 {
                m.add_torus(0.112, 0.016, 26, 8, fwd(Vec3::new(0.0, 0.10, -0.02 - 0.05 * i as f32)), RUBBER);
            }
            let claws = if ray { 4 } else { 3 };
            for i in 0..claws {
                let q = Quat::from_rotation_z(i as f32 / claws as f32 * TAU + 0.5);
                let p = [Vec3::new(0.0, 0.085, -0.22), Vec3::new(0.0, 0.135, -0.34), Vec3::new(0.0, 0.105, -0.46), Vec3::new(0.0, 0.050, -0.52)];
                let path: Vec<Vec3> = p.iter().map(|p| q * *p + Vec3::Y * 0.10).collect();
                m.add_tube(&path, &[0.030, 0.028, 0.022, 0.008], 8, Transform::IDENTITY, STEEL);
            }
            let r = if ray { 0.085 } else { 0.062 };
            g.add_lathe(&[(0.0, -r * 1.6), (r, -r * 0.4), (r * 0.9, r * 0.5), (0.0, r * 1.9)], 6, fwd(Vec3::new(0.0, 0.10, -0.40)), lit(1.7));
            m.add_tube(&[Vec3::new(0.09, 0.13, 0.08), Vec3::new(0.19, 0.05, 0.05), Vec3::new(0.13, -0.05, -0.05), Vec3::new(0.06, 0.02, -0.12)], &[0.018; 4], 8, Transform::IDENTITY, RUBBER);
        }
        Drones | DroneSwarm => {
            // the remote control, and its two sticks
            let k = m.mark();
            m.add_squircle(Vec3::new(0.17, 0.10, 0.045), 3.6, 3, at(Vec3::Y * 0.09), Color::srgb(0.30, 0.34, 0.46));
            for s in [-1.0, 1.0] {
                m.add_lathe(&[(0.030, 0.0), (0.012, 0.02), (0.012, 0.055), (0.026, 0.065), (0.0, 0.085)], 12, fwd(Vec3::new(0.085 * s, 0.10, -0.04)), CREAM);
            }
            m.deform_since(k, |p| p);
            let whips: &[f32] = if kind == DroneSwarm { &[-0.11, 0.11] } else { &[0.11] };
            for x in whips {
                m.add_tube(&[Vec3::new(*x, 0.17, 0.0), Vec3::new(*x * 1.15, 0.42, 0.02)], &[0.010, 0.007], 6, Transform::IDENTITY, STEEL);
                g.add_ellipsoid(Vec3::splat(0.028), 1, at(Vec3::new(*x * 1.15, 0.44, 0.02)), lit(1.7));
            }
            g.add_squircle(Vec3::new(0.045, 0.030, 0.012), 4.0, 2, at(Vec3::new(0.0, 0.13, -0.045)), lit(1.2));
        }
        Tesla | StormCore => {
            handle(&mut m, -0.09, 0.12, 0.034, RUBBER);
            if kind == Tesla {
                m.add_lathe(&[(0.088, 0.11), (0.10, 0.13), (0.052, 0.17), (0.044, 0.44), (0.030, 0.46)], 18, Transform::IDENTITY, STEEL);
                for i in 0..6 {
                    m.add_torus(0.062 - 0.003 * i as f32, 0.017, 20, 8, at(Vec3::Y * (0.18 + 0.045 * i as f32)), BRASS);
                }
                g.add_ellipsoid(Vec3::splat(0.078), 2, at(Vec3::Y * 0.53), lit(1.6));
            } else {
                m.add_lathe(&[(0.10, 0.11), (0.12, 0.13), (0.07, 0.17), (0.0, 0.18)], 18, Transform::IDENTITY, BRASS);
                g.add_ellipsoid(Vec3::splat(0.125), 3, at(Vec3::Y * 0.36), lit(1.6));
                for q in [Quat::IDENTITY, Quat::from_rotation_z(1.05), Quat::from_rotation_z(-1.05)] {
                    m.add_torus(0.185, 0.014, 32, 8, Transform::from_xyz(0.0, 0.36, 0.0).with_rotation(q * Quat::from_rotation_x(0.35)), BRASS);
                }
            }
        }
        RocketPod | MirvPod => {
            // rides on the shoulder and looks at things for him
            let nose = |m: &mut MeshData, o: Vec3, r: f32| {
                m.add_lathe(&[(r, 0.0), (r * 0.92, 0.05), (r * 0.6, 0.12), (0.0, 0.17)], 16, fwd(o), Color::srgb(0.95, 0.94, 0.90));
                m.add_lathe(&[(r * 0.63, 0.115), (r * 0.36, 0.15), (0.0, 0.175)], 16, fwd(o + Vec3::new(0.0, 0.0, -0.002)), sig);
            };
            if kind == RocketPod {
                m.add_lathe(&[(0.115, -0.34), (0.150, -0.32), (0.150, -0.26), (0.130, -0.24), (0.130, 0.30), (0.152, 0.32), (0.152, 0.40), (0.118, 0.40), (0.112, 0.20), (0.0, 0.20)], 26, fwd(Vec3::ZERO), Color::srgb(0.36, 0.42, 0.56));
                m.add_torus(0.134, 0.016, 28, 8, fwd(Vec3::new(0.0, 0.0, 0.08)), CREAM);
                nose(&mut m, Vec3::new(0.0, 0.0, -0.26), 0.092);
            } else {
                m.add_squircle(Vec3::new(0.20, 0.20, 0.34), 5.5, 3, Transform::IDENTITY, Color::srgb(0.36, 0.42, 0.56));
                for (x, y) in [(-0.09, 0.09), (0.09, 0.09), (-0.09, -0.09), (0.09, -0.09)] {
                    m.add_torus(0.080, 0.014, 22, 8, fwd(Vec3::new(x, y, -0.335)), CREAM);
                    nose(&mut m, Vec3::new(x, y, -0.28), 0.062);
                }
            }
            m.add_squircle(Vec3::new(0.030, 0.055, 0.055), 4.0, 2, at(Vec3::new(0.0, 0.19, -0.10)), RUBBER);
            g.add_ellipsoid(Vec3::new(0.020, 0.020, 0.010), 1, at(Vec3::new(0.0, 0.205, -0.155)), Color::srgb(0.5, 1.5, 1.2));
            g.add_lathe(&[(0.08, 0.0), (0.04, 0.02), (0.0, 0.03)], 16, Transform::from_xyz(0.0, 0.0, 0.335).with_rotation(Quat::from_rotation_x(FRAC_PI_2)), lit(1.0));
        }
        CryoVent | AbsoluteZero => {
            // the airlock heater, wired backwards
            pistol_grip(&mut m, RUBBER);
            m.add_lathe(&[(0.0, -0.20), (0.07, -0.185), (0.092, -0.11), (0.092, 0.06), (0.066, 0.11), (0.060, 0.16), (0.098, 0.25), (0.128, 0.29), (0.122, 0.30), (0.05, 0.20), (0.0, 0.18)], 24, fwd(Vec3::new(0.0, 0.10, -0.02)), Color::srgb(0.90, 0.95, 1.0));
            for i in 0..2 {
                m.add_torus(0.094, 0.015, 26, 8, fwd(Vec3::new(0.0, 0.10, 0.02 + 0.075 * i as f32)), sig);
            }
            g.add_lathe(&[(0.095, 0.262), (0.05, 0.235), (0.0, 0.225)], 20, fwd(Vec3::new(0.0, 0.10, -0.02)), lit(1.3));
            m.add_lathe(&[(0.0, -0.13), (0.050, -0.115), (0.055, 0.09), (0.030, 0.12), (0.0, 0.125)], 16, at(Vec3::new(0.0, 0.285, 0.04)).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)), sig);
            if kind == AbsoluteZero {
                for i in 0..9 {
                    let a = i as f32 / 9.0 * TAU;
                    let (s, c) = a.sin_cos();
                    let l = if i % 2 == 0 { 0.17 } else { 0.10 };
                    g.add_cone(0.028, l, 6, Transform::from_translation(Vec3::new(c * 0.13, 0.10 + s * 0.13, -0.30)).with_rotation(Quat::from_rotation_arc(Vec3::Y, Vec3::new(c, s, -0.9).normalize())), lit(1.2));
                }
            }
        }
        MeatballComet | RaguRain => {
            let meatball = |m: &mut MeshData, o: Vec3, r: f32| {
                let k = m.mark();
                m.add_ellipsoid(Vec3::splat(r), 3, at(o), Color::srgb(0.50, 0.27, 0.17));
                m.deform_since(k, |p| {
                    let d = p - o;
                    let n = (d.x * 71.0).sin() * (d.y * 63.0 + 1.3).sin() * (d.z * 67.0 + 2.1).sin();
                    o + d * (1.0 + 0.10 * n)
                });
            };
            if kind == MeatballComet {
                // Nonna's ladle
                handle(&mut m, -0.10, 0.50, 0.024, STEEL);
                for i in 0..4 {
                    m.add_torus(0.027, 0.012, 12, 6, at(Vec3::Y * (-0.06 + 0.035 * i as f32)), Color::srgb(0.86, 0.24, 0.24));
                }
                m.add_lathe(&[(0.0, 0.47), (0.10, 0.49), (0.155, 0.555), (0.175, 0.63), (0.160, 0.63), (0.10, 0.56), (0.0, 0.54)], 24, Transform::IDENTITY, STEEL);
                m.add_lathe(&[(0.150, 0.600), (0.0, 0.605)], 24, Transform::IDENTITY, Color::srgb(0.80, 0.20, 0.12));
                meatball(&mut m, Vec3::Y * 0.655, 0.115);
            } else {
                m.add_lathe(&[(0.0, 0.06), (0.21, 0.07), (0.235, 0.10), (0.235, 0.40), (0.255, 0.42), (0.255, 0.45), (0.225, 0.45), (0.215, 0.38), (0.0, 0.38)], 30, Transform::IDENTITY, Color::srgb(0.86, 0.24, 0.24));
                g.add_lathe(&[(0.216, 0.405), (0.10, 0.425), (0.0, 0.415)], 26, Transform::IDENTITY, Color::srgb(0.95, 0.30, 0.10));
                for (x, z, r) in [(-0.07, 0.05, 0.085), (0.09, -0.02, 0.075), (-0.02, -0.10, 0.065)] {
                    meatball(&mut m, Vec3::new(x, 0.43, z), r);
                }
                for s in [-1.0, 1.0] {
                    m.add_torus(0.055, 0.018, 16, 8, Transform::from_xyz(0.25 * s, 0.32, 0.0).with_rotation(Quat::from_rotation_x(FRAC_PI_2)), RUBBER);
                }
                handle(&mut m, -0.10, 0.09, 0.034, WOOD);
            }
        }
        StaticCling => {
            // a lint roller, for lint with a pulse
            handle(&mut m, -0.11, 0.11, 0.036, Color::srgb(0.36, 0.30, 0.62));
            m.add_tube(&[Vec3::Y * 0.10, Vec3::Y * 0.18, Vec3::new(0.15, 0.21, 0.0), Vec3::new(0.19, 0.27, 0.0), Vec3::new(0.19, 0.34, 0.0)], &[0.014; 5], 8, Transform::IDENTITY, STEEL);
            let roll = Transform::from_xyz(0.0, 0.34, 0.0).with_rotation(Quat::from_rotation_z(FRAC_PI_2));
            m.add_lathe(&[(0.0, -0.17), (0.085, -0.165), (0.098, -0.15), (0.098, 0.15), (0.085, 0.165), (0.0, 0.17)], 24, roll, mix(CREAM, sig, 0.35));
            for i in 0..22 {
                let (a, y) = (i as f32 * 2.399, -0.13 + 0.26 * ((i as f32 * 0.618).fract()));
                let d = Vec3::new(a.cos(), 0.0, a.sin());
                let tf = roll * Transform::from_translation(Vec3::Y * y + d * 0.115).with_rotation(Quat::from_rotation_arc(Vec3::Y, (d + Vec3::Y * 0.5 * (a * 3.0).sin()).normalize()));
                m.add_cone(0.017, 0.075, 5, tf, mix(sig, Color::WHITE, 0.3));
            }
            for (p, s) in [(Vec3::new(-0.15, 0.50, 0.03), 0.030), (Vec3::new(0.06, 0.53, -0.04), 0.022), (Vec3::new(0.17, 0.49, 0.05), 0.018)] {
                g.add_ellipsoid(Vec3::new(s * 0.55, s * 1.5, s * 0.55), 1, at(p).with_rotation(Quat::from_rotation_z(p.x * 5.0)), lit(1.7));
            }
        }
        FullDischarge => {
            handle(&mut m, -0.11, 0.10, 0.036, RUBBER);
            m.add_squircle(Vec3::new(0.15, 0.20, 0.10), 4.6, 3, at(Vec3::Y * 0.29), Color::srgb(0.36, 0.30, 0.62));
            m.add_squircle(Vec3::new(0.154, 0.06, 0.104), 4.8, 3, at(Vec3::Y * 0.36), CREAM);
            for s in [-1.0, 1.0] {
                m.add_lathe(&[(0.038, 0.48), (0.038, 0.53), (0.026, 0.54), (0.0, 0.545)], 14, at(Vec3::new(0.085 * s, 0.0, 0.0)), BRASS);
            }
            let bolt = [Vec2::new(0.012, 0.10), Vec2::new(-0.052, -0.01), Vec2::new(-0.008, -0.01), Vec2::new(-0.018, -0.10), Vec2::new(0.052, 0.018), Vec2::new(0.010, 0.018)];
            g.add_extrude(&bolt, 0.014, 0.003, Transform::from_xyz(0.0, 0.25, -0.106).with_rotation(Quat::from_rotation_y(PI)), lit(1.5));
            g.add_tube(&[Vec3::new(-0.085, 0.56, 0.0), Vec3::new(-0.04, 0.64, 0.02), Vec3::new(0.01, 0.59, -0.01), Vec3::new(0.05, 0.65, 0.0), Vec3::new(0.085, 0.56, 0.0)], &[0.012, 0.016, 0.014, 0.016, 0.012], 6, Transform::IDENTITY, lit(1.8));
        }
        RicochetDisc | Omnidisc => {
            let r = if kind == Omnidisc { 0.29 } else { 0.235 };
            m.add_lathe(&[(0.0, -0.022), (r * 0.62, -0.024), (r * 0.9, -0.030), (r, -0.008), (r, 0.010), (r * 0.9, 0.030), (r * 0.62, 0.034), (r * 0.55, 0.026), (0.0, 0.028)], 36, at(Vec3::new(0.0, 0.0, -r * 0.8)), CREAM);
            g.add_torus(r * 0.80, 0.015, 40, 8, at(Vec3::new(0.0, 0.028, -r * 0.8)), lit(1.5));
            m.add_lathe(&[(r * 0.40, 0.024), (r * 0.36, 0.044), (0.0, 0.050)], 28, at(Vec3::new(0.0, 0.0, -r * 0.8)), RUBBER);
            if kind == Omnidisc {
                for i in 0..6 {
                    let a = i as f32 / 6.0 * TAU;
                    let d = Vec3::new(a.cos(), 0.0, a.sin());
                    g.add_cone(0.045, 0.13, 4, Transform::from_translation(Vec3::new(0.0, 0.0, -r * 0.8) + d * (r + 0.05)).with_rotation(Quat::from_rotation_arc(Vec3::Y, d)), lit(1.3));
                }
            }
        }
        SonicWhoopee => {
            // classified
            let k = m.mark();
            let pink = Color::srgb(0.98, 0.46, 0.60);
            m.add_squircle(Vec3::new(0.225, 0.225, 0.085), 2.1, 3, at(Vec3::Y * 0.30), pink);
            m.add_torus(0.225, 0.014, 36, 8, Transform::from_xyz(0.0, 0.30, 0.0).with_rotation(Quat::from_rotation_x(FRAC_PI_2)), tone(pink, 0.72));
            m.add_tube(&[Vec3::Y * 0.10, Vec3::Y * 0.02, Vec3::Y * -0.06, Vec3::Y * -0.12], &[0.062, 0.040, 0.044, 0.066], 14, Transform::IDENTITY, tone(pink, 0.86));
            m.deform_since(k, |p| if p.y < 0.08 { Vec3::new(p.x * 1.15, p.y, p.z * 0.7) } else { p });
            // the face someone drew on it
            for s in [-1.0, 1.0] {
                m.add_ellipsoid(Vec3::new(0.018, 0.030, 0.012), 1, at(Vec3::new(0.068 * s, 0.345, -0.078)), RUBBER);
                m.add_ellipsoid(Vec3::new(0.018, 0.030, 0.012), 1, at(Vec3::new(0.068 * s, 0.345, 0.078)), RUBBER);
            }
            for z in [-0.083, 0.083] {
                let smile: Vec<Vec3> = (0..=8).map(|i| (200.0 + 140.0 * i as f32 / 8.0f32).to_radians()).map(|a| Vec3::new(a.cos() * 0.075, 0.300 + a.sin() * 0.060, z * 0.98)).collect();
                m.add_tube(&smile, &[0.009; 9], 6, Transform::IDENTITY, RUBBER);
            }
        }
        BrownNote => {
            // the instrument they buried
            pistol_grip(&mut m, RUBBER);
            m.add_lathe(&[(0.030, -0.22), (0.045, -0.20), (0.030, -0.17), (0.034, 0.05), (0.055, 0.18), (0.11, 0.30), (0.23, 0.38), (0.25, 0.385), (0.235, 0.375), (0.10, 0.27), (0.0, 0.16)], 30, fwd(Vec3::new(0.0, 0.10, -0.02)), BRASS);
            m.add_torus(0.115, 0.026, 28, 10, Transform::from_xyz(0.0, 0.10, 0.02).with_rotation(Quat::from_rotation_z(FRAC_PI_2)), BRASS);
            for i in 0..3 {
                m.add_lathe(&[(0.022, 0.0), (0.022, 0.07), (0.028, 0.075), (0.0, 0.09)], 12, at(Vec3::new(0.0, 0.13, 0.08 - 0.055 * i as f32)), CREAM);
            }
        }
        CosmonautsBell | Angelus => {
            let holy = kind == Angelus;
            let metal = if holy { GOLD } else { BRASS };
            // held by the handle, mouth down once he raises it: modelled mouth up
            handle(&mut m, -0.12, 0.10, 0.030, WOOD);
            m.add_lathe(&[(0.0, 0.10), (0.055, 0.105), (0.105, 0.15), (0.125, 0.24), (0.145, 0.33), (0.205, 0.41), (0.215, 0.435), (0.190, 0.43), (0.125, 0.33), (0.10, 0.20), (0.0, 0.16)], 30, Transform::IDENTITY, metal);
            m.add_torus(0.152, 0.012, 30, 8, at(Vec3::Y * 0.335), tone(metal, 0.7));
            m.add_ellipsoid(Vec3::splat(0.045), 2, at(Vec3::new(0.03, 0.44, 0.0)), RUBBER);
            if holy {
                let k = m.mark();
                for i in 0..3 {
                    let f = i as f32;
                    let feather = [Vec2::new(0.0, -0.030), Vec2::new(0.16 - 0.03 * f, -0.010), Vec2::new(0.22 - 0.035 * f, 0.045), Vec2::new(0.10, 0.040), Vec2::new(0.0, 0.030)];
                    m.add_extrude(&feather, 0.018, 0.005, Transform::from_xyz(0.12, 0.27 - 0.052 * f, 0.0).with_rotation(Quat::from_rotation_z(0.55 - 0.34 * f)), CREAM);
                }
                m.mirror_x_since(k);
                g.add_torus(0.21, 0.013, 36, 8, at(Vec3::Y * 0.50), lit(1.6));
            }
        }
        YoYo | SwordYo => {
            let r = 0.155;
            let o = Vec3::new(0.0, -0.02, -0.20);
            let roll = Transform::from_translation(o).with_rotation(Quat::from_rotation_z(FRAC_PI_2));
            for s in [-1.0, 1.0] {
                let tf = roll * Transform::from_rotation(if s > 0.0 { Quat::IDENTITY } else { Quat::from_rotation_x(PI) });
                m.add_lathe(&[(0.02, 0.012), (r * 0.88, 0.018), (r, 0.040), (r * 0.92, 0.075), (r * 0.55, 0.092), (0.0, 0.094)], 28, tf, sig);
                m.add_lathe(&[(r * 0.52, 0.090), (r * 0.40, 0.104), (0.0, 0.110)], 24, tf, CREAM);
            }
            m.add_tube(&[o + Vec3::new(0.0, 0.0, 0.03), Vec3::new(0.0, 0.03, -0.08), Vec3::new(0.0, 0.03, 0.02)], &[0.007; 3], 6, Transform::IDENTITY, CREAM);
            let n = if kind == SwordYo { 6 } else { 8 };
            for i in 0..n {
                let a = i as f32 / n as f32 * TAU;
                let d = Vec3::new(0.0, a.cos(), a.sin());
                let tf = Transform::from_translation(o + d * r).with_rotation(Quat::from_rotation_arc(Vec3::Y, d));
                if kind == SwordYo {
                    m.add_extrude(&[Vec2::new(-0.030, 0.0), Vec2::new(0.030, 0.0), Vec2::new(0.024, 0.16), Vec2::new(0.0, 0.21), Vec2::new(-0.024, 0.16)], 0.018, 0.005, tf * Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_2)), STEEL);
                } else {
                    m.add_cone(0.024, 0.085, 6, tf * at(Vec3::Y * 0.035), STEEL);
                }
            }
        }
    }
    Model { solid: m, glow: g }
}

/// Headless self-check: every weapon has a model with something to look at, small enough to
/// hold.
pub fn self_check() -> Result<(), String> {
    for kind in WeaponKind::BASE.iter().flat_map(|k| [Some(*k), k.def().evolves_to]).flatten() {
        let mesh = model(kind).solid.build();
        if mesh.count_vertices() < 60 {
            return Err(format!("{kind:?} has no model to hold"));
        }
        let far = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|a| a.as_float3())
            .map(|p| p.iter().map(|v| Vec3::from(*v).length()).fold(0.0f32, f32::max))
            .unwrap_or(f32::NAN);
        if !(0.15..=1.6).contains(&far) {
            return Err(format!("{kind:?}'s model reaches {far:.2} m from the hand"));
        }
    }
    Ok(())
}
