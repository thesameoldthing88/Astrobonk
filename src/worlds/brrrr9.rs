//! BRRRR-9: an ice rink that came loose, and the machine that still looks after it. 58 m.
//! (`docs/ACT_THREE.md` §6)
//!
//! Everything this world is stands in this file and its folder, and the shared tables only ask it:
//! `lay` where everything is (the rinks, the lips, the snow, what is frozen in), `stuff` what stands
//! on it, `cut` the line his boots leave and what happens when he closes it, `looks` all that is
//! seen of that and of the ice. Who lives here: `helper`; who looks after it: `bosses::resurfacer`.
//!
//! What the eye takes for snow is what the boots take for snow: the paint and the footing ask the
//! same function (`lay::snow`).

use crate::config::*;
use crate::content::enemies::{row, EnemyKind::*, SpawnEntry, NO_CAP};
use crate::content::planets::*;
use crate::gait::{Footing, Gait};
use crate::relief::{Relief, Shape};
use bevy::prelude::*;

pub mod cut;
pub mod ears;
pub mod film;
pub mod helper;
pub mod lay;
pub mod looks;
pub mod slide;
pub mod stuff;

pub use stuff::{litter, sheet, stands};

pub const RADIUS: f32 = 58.0;

/// A twelfth of the usual grip, half the steering, half as fast again at the top; and pushing hard
/// against it is a hockey stop. (Pushing off is a ninth: with a twelfth, whoever had been stopped by a
/// crowd stood among them for two and a half seconds until he was a skater again.)
pub const ICE: Footing = Footing { push: PLAYER_ACCEL / 9.0, steer: PLAYER_ACCEL * 0.5, brake: 34.0, bite: 0.0, coast: PLAYER_FRICTION / 12.0, drag: PLAYER_OVERSPEED_DRAG / 12.0, top: 1.5, fall: 0.40 };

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

fn on_snow(d: Vec3) -> bool {
    lay::snow(d) > 0.0
}

pub const SWELL: &[(f32, f32)] = &[(3.0, 0.45), (5.0, 0.30), (8.0, 0.16)];

pub fn land(land: &mut Relief) {
    land.put(Shape::Basin { radius: 14.0, floor: 12.5, depth: 0.0, lip: 0.0 }, Vec3::Y, Vec3::X);
    for r in lay::rinks() {
        land.put(Shape::Basin { radius: 25.0, floor: 23.5, depth: 0.0, lip: 0.0 }, r.mid, r.along);
    }
    // what the wind has made of what the plough left: up the long side, and off
    for (at, up) in lay::lips() {
        land.put(Shape::Mesa { radius: lay::LIP.0, height: lay::LIP.1, steps: 1 }, *at, -*up);
    }
    // bowls to swing through, and the heaps that came out of them
    land.scatter(7, 402, 5.0, |u| Shape::Bowl { radius: 7.0 + 3.0 * u, depth: 1.9 + 1.2 * u, lip: 0.5 });
    land.scatter(8, 401, 4.0, |u| Shape::Mound { radius: 6.0 + 3.0 * u, height: 1.2 + 0.9 * u });
}

/// The sliders and the rollers.
pub static HORDE: [SpawnEntry; 12] = [
    row(Shambler, 0.0, 1.0, NO_CAP, true),
    row(Sprinter, 80.0, 1.2, NO_CAP, true),
    row(Rollo, 120.0, 0.9, 14, true),
    // (one of a row of eight, who brings the other seven)
    row(Helper, 150.0, 0.16, 16, false),
    row(AegisDrone, 200.0, 0.40, 8, true),
    row(Spitter, 210.0, 0.8, NO_CAP, true),
    row(BeaconTick, 240.0, 0.22, 3, false),
    row(Bruiser, 270.0, 1.0, NO_CAP, true),
    row(Ufo, 360.0, 0.8, NO_CAP, true),
    row(Beamer, 390.0, 0.7, NO_CAP, true),
    row(Graviton, 420.0, 0.06, 2, false),
    row(Lobber, 500.0, 0.9, NO_CAP, true),
];
