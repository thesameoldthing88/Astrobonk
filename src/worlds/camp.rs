//! THE CAMP: a small piece of the Moon, 17 m in radius, with half a ship on it. He wakes up here.
//! Nobody fights here (`journey::nobody_fights`), and no door leads here (`journey::next`).
//! (`docs/ACT_THREE.md` §3)
//!
//! Everything this world is stands in this file, and the shared tables only ask it. So far it is
//! the Moon's own ground and sky, and the ship.

use crate::content::planets::*;
use crate::relief::{Relief, Shape};
use crate::scenery::plan::{Layout, What};
use bevy::prelude::*;

pub const RADIUS: f32 = 17.0;

/// Of the Moon, by the look of it.
pub fn def() -> PlanetDef {
    PlanetDef {
        kind: PlanetKind::Camp,
        name: "THE CRASH SITE",
        desc: "Half a ship, and most of an astronaut.",
        radius: RADIUS,
        seed: 17,
        pots: 0,
        crowd: 0,
        // it is always morning at the wreck
        light: SkyDef { declination: 0.55, ..PlanetKind::Moon.def().light },
        ..PlanetKind::Moon.def()
    }
}

pub const SWELL: &[(f32, f32)] = &[(2.0, 0.22), (3.0, 0.20), (5.0, 0.12)];

pub fn land(land: &mut Relief) {
    land.put(Shape::Basin { radius: 6.5, floor: 4.5, depth: 0.25, lip: 0.3 }, Vec3::Y, Vec3::X);
    land.scatter(5, 171, 1.4, |u| Shape::Bowl { radius: 1.7 + 1.2 * u, depth: 0.45 + 0.35 * u, lip: 0.18 });
    land.scatter(16, 172, 0.8, |u| Shape::Dimple { radius: 0.6 + 0.6 * u, depth: 0.12 + 0.1 * u });
}

pub fn stands(l: &mut Layout) {
    let ship = l.set(What::Capsule, (-5.4, 5.6), -50.0, 1.0, 1);
    l.name("capsule", ship, 6.0);
    l.set(What::Debris, (-7.4, 1.6), 30.0, 1.0, 1);
    let chair = l.set(What::DeckChair, (4.2, 6.4), 180.0, 1.0, 1);
    l.name("chair", chair, 2.4);
    l.litter(18);
}
