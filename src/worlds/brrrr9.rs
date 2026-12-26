//! BRRRR-9: an ice rink that came loose, and the machine that still looks after it. 58 m.
//! (`docs/ACT_THREE.md` §6)
//!
//! Everything this world is stands in this file, and the shared tables only ask it. So far it is
//! plain: ice, and snow on it to stand on; and the ice is ice (`ICE`). What the eye takes for snow
//! is what the boots take for snow: the paint and the footing ask the same function (`snow`).

use crate::config::*;
use crate::content::enemies::{row, EnemyKind::*, SpawnEntry, NO_CAP};
use crate::content::planets::*;
use crate::gait::{Footing, Gait};
use crate::meshkit::MeshData;
use crate::relief::{Relief, Shape};
use crate::scenery::kit::{put, stone, turn_y, Dice, Paints};
use crate::scenery::plan::{sort, Layout, What};
use crate::sphere::hills_n;
use bevy::prelude::*;
use std::f32::consts::TAU;

pub const RADIUS: f32 = 58.0;
/// Snow round the spot where he comes down, and round the door: somewhere to stand up on (m).
const TRODDEN: f32 = 7.0;

/// A twelfth of the usual grip, half the steering, half as fast again at the top; and pushing hard
/// against it is a hockey stop.
pub const ICE: Footing = Footing { push: PLAYER_ACCEL / 12.0, steer: PLAYER_ACCEL * 0.5, brake: 34.0, bite: 0.0, coast: PLAYER_FRICTION / 12.0, drag: PLAYER_OVERSPEED_DRAG / 12.0, top: 1.5 };

pub fn def() -> PlanetDef {
    PlanetDef {
        kind: PlanetKind::Brrrr9,
        name: "BRRRR-9",
        desc: "Freshly polished. For nobody.",
        radius: RADIUS,
        seed: 99,
        ground: Color::srgb(0.62, 0.86, 0.94),
        ground_high: Color::srgb(0.95, 0.98, 1.0),
        sky: Color::srgb(0.01, 0.03, 0.05),
        sun: Color::srgb(0.96, 0.98, 1.0),
        pots: 44,
        flora: None,
        has_earthrise: false,
        threat: 1.2,
        light: SkyDef { sun_lux: 5_000.0, ambient_day: 2_500.0, ambient_day_color: Color::srgb(0.74, 0.92, 1.0), axis_yaw: 3.4, declination: 0.14 },
        crowd: usize::MAX,
        stature: 1.0,
        view: 1.0,
        gait: Gait { gravity: PLAYER_GRAVITY, ground: ICE, patch: Some((Footing::FIRM, on_snow)) },
    }
}

pub fn look() -> ToonLook {
    ToonLook { ink: Color::srgb(0.03, 0.09, 0.16), night: Color::srgb(0.58, 0.88, 0.95), night_brightness: 1_300.0, night_ground: 0.50, saturation: 1.05, exposure: -0.55 }
}

pub fn sky() -> SkyPaint {
    SkyPaint {
        ink: 0x04090F,
        nebula: [(0x06201F, 0.44), (0x0C4A3C, 0.62), (0x2AA878, 0.80)],
        band: Vec3::new(0.3, 0.8, -0.5),
        stars: (1.0, 1.0),
        air_height: 1.6,
        air_thick: 0.8,
        haze: 0.22,
        air_day: 0x1F6F7E,
        air_low: 0xA6F0E6,
        air_dusk: 0xFF9A86,
        dusk: 0.6,
        air_night: 0x0F4A4A,
        veil: 0.25,
        dust: 0.0,
        sun: 0xF4FCFF,
        sun_radius: 1.7,
        sun_ring: 0xBDF2FF,
        eclipse: false,
        earth_radius: 0.0,
        moon: 0,
        eyes: None,
    }
}

pub fn ground() -> GroundTones {
    GroundTones { tones: [(0x5FA9C4, 0.0), (0x7CC4DA, 0.22), (0x9BDDEC, 0.38), (0xF4FAFF, 0.5)], lip: 0xFFFFFF, pit: 0x4C88A6, glow: (0x000000, 0.0), wet: 0.0 }
}

/// How deep in the snow a spot is: over nought, he walks. (In something like metres near the
/// edge, so that whoever draws it can draw the edge sharp.)
pub fn snow(d: Vec3) -> f32 {
    let drifts = (hills_n(d, 4242, 9) * 0.75 + hills_n(d, 4243, 19) * 0.25) * 9.0 - 1.1;
    let home = TRODDEN - (1.0 - d.y.abs()).max(0.0).sqrt() * std::f32::consts::SQRT_2 * RADIUS;
    drifts.max(home)
}

fn on_snow(d: Vec3) -> bool {
    snow(d) > 0.0
}

/// The paint's tone there (`ground/bake.rs`): snow from a half up, and the ice in its own three.
pub fn tone(d: Vec3) -> f32 {
    let deep = snow(d);
    if deep > 0.0 { 0.5 + (deep * 0.25).min(0.4) } else { 0.5 - (-deep * 0.12).min(0.42) }
}

pub const SWELL: &[(f32, f32)] = &[(3.0, 0.45), (5.0, 0.30), (8.0, 0.16)];

pub fn land(land: &mut Relief) {
    land.put(Shape::Basin { radius: 14.0, floor: 12.5, depth: 0.0, lip: 0.0 }, Vec3::Y, Vec3::X);
    // somebody ploughed it into heaps
    land.scatter(9, 401, 7.0, |u| Shape::Mound { radius: 6.0 + 3.0 * u, height: 1.3 + 1.0 * u });
    land.scatter(5, 402, 6.0, |u| Shape::Bowl { radius: 6.0 + 4.0 * u, depth: 1.5 + 1.3 * u, lip: 0.6 });
}

pub fn stands(l: &mut Layout) {
    let shards = l.set(What::Crystals, (15.0, 13.0), 0.0, 5.0, 4);
    l.name("ice", shards, 5.0);
    let heap = l.set(What::Boulders, (-14.0, 17.0), 0.0, 4.2, 7);
    l.name("snow", heap, 4.0);
    l.strew(26, &[sort(What::Crystals, 4.0, 7.0, 2.0), sort(What::Boulders, 3.0, 4.6, 2.0)], 1, |i| i.what.tall(i.size) > 3.4);
    l.strew(24, &[sort(What::Boulders, 1.5, 2.6, 3.0), sort(What::Crystals, 1.8, 3.0, 1.6)], 1, |i| i.what.tall(i.size) > 1.2);
    l.litter(140);
}

/// What the plough left.
pub fn litter(p: &Paints, seed: u32) -> MeshData {
    let mut m = MeshData::new();
    let mut d = Dice::new(seed);
    for i in 0..2 + seed % 3 {
        let (a, r, s) = (d.range(0.0, TAU), d.range(0.05, 0.8), d.range(0.10, 0.26));
        stone(&mut m, Vec3::new(s, s * 0.7, s * 0.9), 6, 0.6, seed + i, put(a.cos() * r, s * 0.3, a.sin() * r, turn_y(a * 90.0)), p.lit([0xFFFFFF, 0xDDF2FA][(seed + i) as usize % 2]));
    }
    m
}

pub fn sheet(p: &Paints) -> Vec<(&'static str, MeshData)> {
    vec![("lumps", litter(p, 4))]
}

/// The sliders and the rollers.
pub static HORDE: [SpawnEntry; 11] = [
    row(Shambler, 0.0, 1.0, NO_CAP, true),
    row(Sprinter, 80.0, 1.2, NO_CAP, true),
    row(Rollo, 120.0, 0.9, 14, true),
    row(AegisDrone, 200.0, 0.40, 8, true),
    row(Spitter, 210.0, 0.8, NO_CAP, true),
    row(BeaconTick, 240.0, 0.22, 3, false),
    row(Bruiser, 270.0, 1.0, NO_CAP, true),
    row(Ufo, 360.0, 0.8, NO_CAP, true),
    row(Beamer, 390.0, 0.7, NO_CAP, true),
    row(Graviton, 420.0, 0.06, 2, false),
    row(Lobber, 500.0, 0.9, NO_CAP, true),
];
