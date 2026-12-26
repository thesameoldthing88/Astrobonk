//! PEBBLE: a glass marble, 20 m in radius, bubblegum and cream. Somebody was playing marbles with
//! worlds and lost this one behind something. (`docs/ACT_THREE.md` §5)
//!
//! Everything this world is stands in this file, and the shared tables only ask it. So far it is
//! plain: the two bands, blocks and balls to walk round, and whoever was at hand to live here.

use crate::content::enemies::{row, EnemyKind::*, SpawnEntry, NO_CAP};
use crate::content::planets::*;
use crate::gait::{Footing, Gait};
use crate::meshkit::MeshData;
use crate::relief::{Relief, Shape};
use crate::meshkit::at;
use crate::scenery::kit::{Dice, Paints};
use crate::scenery::plan::{sort, Layout, What};
use bevy::prelude::*;
use std::f32::consts::TAU;

pub const RADIUS: f32 = 20.0;

pub fn def() -> PlanetDef {
    PlanetDef {
        kind: PlanetKind::Pebble,
        name: "PEBBLE",
        desc: "Somebody is going to want this back.",
        radius: RADIUS,
        seed: 41,
        ground: Color::srgb(0.96, 0.58, 0.76),
        ground_high: Color::srgb(1.0, 0.95, 0.85),
        sky: Color::srgb(0.16, 0.07, 0.30),
        sun: Color::srgb(1.0, 0.99, 0.95),
        pots: 14,
        flora: None,
        has_earthrise: false,
        threat: 1.15,
        // a hard little lamp on a toy
        light: SkyDef { sun_lux: 6_200.0, ambient_day: 3_300.0, ambient_day_color: Color::srgb(0.90, 0.80, 1.0), axis_yaw: 1.9, declination: 0.10 },
        // it is a small place
        crowd: 380,
        stature: 0.75,
        // far enough off to have the whole of it under him
        view: 1.85,
        gait: Gait { gravity: crate::config::PLAYER_GRAVITY * 0.6, ground: Footing::FIRM, patch: None },
    }
}

pub fn look() -> ToonLook {
    ToonLook { ink: Color::srgb(0.16, 0.05, 0.20), night: Color::srgb(0.76, 0.66, 1.0), night_brightness: 1_500.0, night_ground: 0.50, saturation: 1.1, exposure: -0.7 }
}

pub fn sky() -> SkyPaint {
    SkyPaint {
        ink: 0x2A1250,
        nebula: [(0x3A1A6B, 0.42), (0x552489, 0.62), (0x7D3BB0, 0.84)],
        band: Vec3::new(0.7, 0.3, 0.6),
        stars: (0.8, 1.0),
        air_height: 1.6,
        air_thick: 0.9,
        haze: 0.35,
        air_day: 0x9A5BD6,
        air_low: 0xFFC2E8,
        air_dusk: 0xFFE27A,
        dusk: 0.7,
        air_night: 0x4A2A92,
        veil: 0.35,
        dust: 0.0,
        sun: 0xFFFFFF,
        sun_radius: 1.5,
        sun_ring: 0xFFF3B0,
        eclipse: false,
        earth_radius: 0.0,
        moon: 0,
        eyes: None,
    }
}

pub fn ground() -> GroundTones {
    GroundTones { tones: [(0xE9629F, 0.0), (0xF98DBB, 0.24), (0xFFE9CC, 0.5), (0xFFF8EA, 0.80)], lip: 0xFFFFFF, pit: 0xC44A86, glow: (0x000000, 0.0), wet: 0.0 }
}

/// Where the glass is bubblegum (under a half) and where it is cream: two bands of each, wound
/// from pole to pole.
pub fn band(d: Vec3) -> f32 {
    let pole = Vec3::new(0.38, 0.62, -0.69).normalize();
    let (t, b) = crate::sphere::tangent_frame(pole);
    let high = d.dot(pole).clamp(-1.0, 1.0).asin();
    let round = d.dot(b).atan2(d.dot(t));
    let turn = 2.0 * round + 3.4 * high + 0.35 * (3.0 * round - 4.0 * high).sin();
    0.5 + 0.48 * turn.sin()
}

/// (waves per radian, metres): a marble is round. A little is left to run over.
pub const SWELL: &[(f32, f32)] = &[(2.0, 0.16), (3.0, 0.14), (5.0, 0.08)];

pub fn land(land: &mut Relief) {
    land.put(Shape::Basin { radius: 7.5, floor: 6.0, depth: 0.0, lip: 0.0 }, Vec3::Y, Vec3::X);
    land.scatter(5, 301, 3.0, |u| Shape::Mound { radius: 3.4 + 1.6 * u, height: 0.7 + 0.5 * u });
    land.scatter(4, 302, 3.0, |u| Shape::Bowl { radius: 2.6 + 1.2 * u, depth: 0.6 + 0.4 * u, lip: 0.2 });
}

pub fn stands(l: &mut Layout) {
    let block = l.set(What::Block, (-9.0, 12.0), 20.0, 2.6, 1);
    l.name("block", block, 2.6);
    let ball = l.set(What::Marble, (10.5, 9.0), 0.0, 2.2, 2);
    l.name("marble", ball, 2.2);
    l.strew(9, &[sort(What::Block, 1.7, 2.8, 3.0), sort(What::Marble, 1.2, 2.4, 2.0)], 1, |_| true);
    l.litter(26);
}

/// A toy block, `s` metres along an edge, a little crooked where it was dropped.
pub fn block(p: &Paints, s: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    let paint = [0xFFD84A, 0x6FD3F2, 0xFF7FB2, 0x9FE07A][seed as usize % 4];
    let r = s * 0.5;
    let lean = Quat::from_euler(EulerRot::YXZ, d.range(0.0, TAU), d.range(-0.10, 0.10), d.range(-0.08, 0.08));
    let tf = Transform::from_xyz(0.0, r * 0.94, 0.0).with_rotation(lean);
    m.add_pillow(Vec3::splat(r), 9.0, 7, tf, p.lit(0xFFF4DC));
    // a coloured plate let into every side but the one it stands on
    for q in [Quat::IDENTITY, Quat::from_rotation_y(TAU * 0.25), Quat::from_rotation_y(TAU * 0.5), Quat::from_rotation_y(TAU * 0.75), Quat::from_rotation_x(-TAU * 0.25)] {
        m.add_pillow(Vec3::new(r * 0.72, r * 0.72, r * 0.05), 9.0, 5, tf * Transform::from_rotation(q) * at(Vec3::Z * r * 0.985), p.lit(paint));
    }
    m
}

/// A marble that rolled away from the others, `s` metres high.
pub fn marble(p: &Paints, s: f32, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let r = s * 0.5;
    let (a, b) = [(0x7CE0D0, 0xFFFFFF), (0xFFD84A, 0xFF8A5C), (0x9A7BFF, 0xE8DCFF)][seed as usize % 3];
    let (a, b) = (crate::scenery::kit::v3(p.lit(a)), crate::scenery::kit::v3(p.lit(b)));
    m.add_ball(Vec3::splat(r), 28, 16, at(Vec3::Y * r * 0.92), p.lit(0xFFFFFF));
    m.paint_since(0, |q, _, _| {
        let d = (q - Vec3::Y * r * 0.92) / r;
        if (3.0 * d.x.atan2(d.z) + 4.0 * d.y + seed as f32).sin() > 0.0 { a } else { b }
    });
    m
}

/// Hundreds and thousands.
pub fn litter(p: &Paints, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    for i in 0..5 + seed % 4 {
        let (a, r) = (d.range(0.0, TAU), d.range(0.1, 1.1));
        let lie = Transform::from_xyz(a.cos() * r, 0.05, a.sin() * r).with_rotation(Quat::from_rotation_y(d.range(0.0, TAU)) * Quat::from_rotation_z(TAU * 0.25));
        m.add_capsule(0.05, 0.16, lie, p.lit([0xFFD84A, 0x6FD3F2, 0xFFFFFF, 0x9A7BFF][(seed + i) as usize % 4]));
    }
    m
}

pub fn sheet(p: &Paints) -> Vec<(&'static str, MeshData)> {
    vec![("block", block(p, 2.4, 1)), ("block2", block(p, 1.8, 6)), ("marble", marble(p, 2.2, 1)), ("sprinkles", litter(p, 3))]
}

/// More of them balls, and the doll that comes in halves. Nobody shoots far on a world this round.
pub static HORDE: [SpawnEntry; 8] = [
    row(Shambler, 0.0, 1.0, NO_CAP, true),
    row(Sprinter, 90.0, 1.0, NO_CAP, true),
    row(Rollo, 120.0, 1.1, 14, true),
    row(Splitshroom, 150.0, 0.45, 14, false),
    row(Spitter, 210.0, 0.7, NO_CAP, true),
    row(BeaconTick, 240.0, 0.22, 3, false),
    row(Bruiser, 270.0, 0.8, NO_CAP, true),
    row(Ufo, 360.0, 0.8, NO_CAP, true),
];
