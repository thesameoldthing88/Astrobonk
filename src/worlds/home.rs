//! HOME: one small green hill on a summer evening, 24 m in radius. Nobody fights here
//! (`journey::nobody_fights`). (`docs/ACT_THREE.md` §7)
//!
//! Everything this world is stands in this file, and the shared tables only ask it. So far it is
//! grass, daisies, a sky with clouds in it and the door, which stands open.

use crate::content::planets::*;
use crate::gait::Gait;
use crate::meshkit::MeshData;
use crate::relief::{Relief, Shape};
use crate::meshkit::at;
use crate::scenery::kit::{Dice, Paints};
use crate::scenery::plan::Layout;
use bevy::prelude::*;
use std::f32::consts::TAU;

pub const RADIUS: f32 = 24.0;

pub fn def() -> PlanetDef {
    PlanetDef {
        kind: PlanetKind::Home,
        name: "HOME",
        desc: "There is a light on.",
        radius: RADIUS,
        seed: 1,
        ground: Color::srgb(0.42, 0.66, 0.34),
        ground_high: Color::srgb(0.66, 0.82, 0.46),
        sky: Color::srgb(0.36, 0.62, 0.90),
        sun: Color::srgb(1.0, 0.86, 0.62),
        pots: 0,
        flora: None,
        has_earthrise: false,
        threat: 1.0,
        // evening: the sun stays where it is, low over the hill
        light: SkyDef { sun_lux: 5_200.0, ambient_day: 3_600.0, ambient_day_color: Color::srgb(0.90, 0.92, 1.0), axis_yaw: 0.8, declination: 1.12 },
        crowd: 0,
        stature: 1.0,
        view: 1.0,
        gait: Gait::PLAIN,
    }
}

pub fn look() -> ToonLook {
    ToonLook { ink: Color::srgb(0.07, 0.10, 0.08), night: Color::srgb(0.72, 0.78, 1.0), night_brightness: 1_700.0, night_ground: 0.62, saturation: 1.08, exposure: -0.55 }
}

pub fn sky() -> SkyPaint {
    SkyPaint {
        // (a real sky: what is nebula elsewhere is cloud here)
        ink: 0x5B9BD8,
        nebula: [(0x86B9E4, 0.50), (0xF6DCC8, 0.64), (0xFFF6EA, 0.76)],
        band: Vec3::new(0.2, 0.9, 0.3),
        stars: (0.0, 0.0),
        air_height: 6.0,
        air_thick: 0.9,
        haze: 0.5,
        air_day: 0x9CCBF0,
        air_low: 0xFFE3B8,
        air_dusk: 0xFFB27E,
        dusk: 0.9,
        air_night: 0x4A6CA8,
        veil: 0.35,
        dust: 0.0,
        sun: 0xFFF2CF,
        sun_radius: 2.6,
        sun_ring: 0xFFD79A,
        eclipse: false,
        earth_radius: 0.0,
        moon: 0,
        eyes: None,
    }
}

pub fn ground() -> GroundTones {
    GroundTones { tones: [(0x4E8A46, 0.0), (0x66A552, 0.28), (0x85BF60, 0.46), (0xB9DC82, 0.82)], lip: 0xDDF0A8, pit: 0x3E6E3C, glow: (0x000000, 0.0), wet: 0.0 }
}

pub const SWELL: &[(f32, f32)] = &[(2.0, 0.30), (3.0, 0.24), (5.0, 0.10)];

pub fn land(land: &mut Relief) {
    land.put(Shape::Basin { radius: 6.0, floor: 4.5, depth: 0.0, lip: 0.0 }, Vec3::Y, Vec3::X);
}

pub fn stands(l: &mut Layout) {
    l.litter(70);
}

/// Daisies.
pub fn litter(p: &Paints, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    for i in 0..3 + seed % 3 {
        let (a, r, h) = (d.range(0.0, TAU), d.range(0.1, 0.9), d.range(0.16, 0.30));
        let foot = Vec3::new(a.cos() * r, -0.03, a.sin() * r);
        m.add_cylinder(0.012, h, 5, at(foot + Vec3::Y * h * 0.5), p.lit(0x5E9A4C));
        let head = foot + Vec3::Y * h;
        for k in 0..6 {
            let q = Quat::from_rotation_y(k as f32 * TAU / 6.0 + i as f32);
            m.add_ball(Vec3::new(0.035, 0.012, 0.062), 8, 5, at(head + q * Vec3::Z * 0.062).with_rotation(q), p.lit(0xFFFFFF));
        }
        m.add_ball(Vec3::new(0.034, 0.024, 0.034), 8, 5, at(head + Vec3::Y * 0.008), p.lit(0xFFD257));
    }
    m
}

pub fn sheet(p: &Paints) -> Vec<(&'static str, MeshData)> {
    vec![("daisies", litter(p, 2))]
}
