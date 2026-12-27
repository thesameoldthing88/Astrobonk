//! HOME: one small green hill on a summer evening, 24 m in radius. Nobody fights here
//! (`journey::nobody_fights`). (`docs/ACT_THREE.md` §7)
//!
//! What this world is stands in this file, and the shared tables only ask it: the hill, its light,
//! its paint, and where everything on it stands. What the house and the tree and the washing look
//! like is `garden::place`; what happens here is `garden`.

use crate::content::planets::*;
use crate::gait::Gait;
use crate::meshkit::MeshData;
use crate::relief::{Relief, Shape};
use crate::meshkit::at;
use crate::scenery::kit::{Dice, Paints};
use crate::scenery::plan::{Layout, What};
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
        sun: Color::srgb(1.0, 0.82, 0.54),
        pots: 0,
        flora: None,
        has_earthrise: false,
        threat: 1.0,
        // evening: the sun stays where it is, over the shoulder of whoever comes up the path
        light: SkyDef { sun_lux: 5_200.0, ambient_day: 3_600.0, ambient_day_color: Color::srgb(0.90, 0.92, 1.0), axis_yaw: 3.6, declination: 0.75 },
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
        ink: 0x5A9CDC,
        nebula: [(0x7FB6E6, 0.52), (0xF9DDBE, 0.68), (0xFFF4E2, 0.80)],
        band: Vec3::new(0.2, 0.9, 0.3),
        stars: (0.0, 0.0),
        air_height: 6.0,
        air_thick: 0.9,
        haze: 0.5,
        air_day: 0x9CCBF0,
        air_low: 0xFFDCA2,
        air_dusk: 0xFFA873,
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
    GroundTones { tones: [(0x6C9440, 0.0), (0x87AC49, 0.28), (0xA6C257, 0.46), (0xD9DB7C, 0.82)], lip: 0xF0EBA0, pit: 0x55783A, glow: (0x000000, 0.0), wet: 0.0 }
}

pub const SWELL: &[(f32, f32)] = &[(2.0, 0.30), (3.0, 0.24), (5.0, 0.10)];

pub fn land(land: &mut Relief) {
    land.put(Shape::Basin { radius: 5.0, floor: 3.5, depth: 0.0, lip: 0.0 }, Vec3::Y, Vec3::X);
    // a level place for a house
    land.put(Shape::Basin { radius: 6.5, floor: 4.6, depth: 0.0, lip: 0.0 }, crate::garden::spot(1.2, -1.6), Vec3::X);
}

pub fn stands(l: &mut Layout) {
    let door = crate::door::stands(PlanetKind::Home);
    let front = crate::door::front(PlanetKind::Home);
    l.put(What::Cottage, door, front, 1.0, 1);
    l.name("house", l.spot(1.2, 8.6), 4.7);
    // the way from where he lands to the step, a stone at a time, through a gate in a fence that is
    // two metres long
    for (i, (x, y)) in [(0.28, 1.9), (-0.22, 2.75), (0.08, 4.35), (0.30, 5.15), (-0.10, 5.95), (1.15, 6.25), (2.05, 6.18)].into_iter().enumerate() {
        l.set(What::Flagstone, (x, y), i as f32 * 47.0, 0.92 + 0.12 * (i % 3) as f32, i as u32 + 2);
    }
    let gate = l.set(What::Pickets, (0.0, 3.55), 0.0, 1.0, 1);
    l.name("fence", gate, 1.1);
    let tree = l.set(What::Oak, (-6.7, 6.2), -28.0, 1.0, 1);
    l.name("tree", tree, 6.8);
    let line = l.set(What::Washing, (8.3, 4.6), 14.0, 1.0, 1);
    l.name("washing", line, 2.2);
    let hive = l.set(What::Hive, (-4.6, -3.4), 0.0, 1.0, 1);
    l.name("hive", hive, 1.3);
    let bed = l.set(What::Bed, (6.9, 10.6), 60.0, 1.0, 1);
    l.name("bed", bed, 0.7);
    l.litter(150);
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
    let mut all = crate::garden::place::sheet(p);
    all.push(("daisies", litter(p, 2)));
    all
}
