//! THE CAMP: a small piece of the Moon, 17 m in radius, with half a ship on it. He wakes up here.
//! Nobody fights here (`journey::nobody_fights`), and no door leads here (`journey::next`).
//! (`docs/ACT_THREE.md` §3)
//!
//! It is the picture on the title page, so it is laid out for two who look at it: whoever is far
//! out in front of it, under the stars (`title`), and whoever stands behind him (`player`). He sits
//! at the top of its head, on a slab, and looks out over its face to where the Earth is; the ship is
//! at his left, the mast at his right, and between them, in front of him, everything one would want
//! from a place to sit. The sun stands just over the edge on the ship's side and stays there: it is
//! morning at the wreck, and at the television it is still night.
//!
//! This file is the ground of it, where things are, and what is solid: the same on every machine and
//! for every save. What is on those places, and that it gets nicer, is `camp`.

use crate::content::planets::*;
use crate::relief::{Face, Relief, Shape};
use crate::scenery::plan::{sort, Layout, TrailKind, What};
use crate::sphere;
use bevy::prelude::*;

pub const RADIUS: f32 = 17.0;
/// Of the Moon that it is a piece of.
pub const SHARE: f32 = RADIUS / 64.0;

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
        // twenty-four degrees up, over the ship (`self_check` has the sum)
        light: SkyDef { axis_yaw: 3.133, declination: 1.089, ..PlanetKind::Moon.def().light },
        ..PlanetKind::Moon.def()
    }
}

/// How far he sits from the middle of the face, up over the top of it (degrees). The title's eye
/// looks straight at the middle.
pub const PERCH: f32 = 77.0;

/// Where a thing is: so many metres to the right of where he sits, and so many ahead of it.
pub type Spot = (f32, f32);

/// What he sits on: its middle. (The front edge of it is where he is.)
pub const SLAB: Spot = (0.0, -0.62);
pub const SHIP: Spot = (-6.1, 2.7);
/// The hole in its side, which is a hatch by now, and the way it opens (degrees, `Layout::set`).
pub const HATCH: Spot = (-3.55, 1.35);
pub const SHIP_TURN: f32 = -76.0;
pub const SHELF: Spot = (-5.35, -1.35);
/// The television, and what stands in front of it: a chair, the other chair, and what else there is
/// to sit on.
pub const SET: Spot = (3.5, 5.2);
pub const SEATS: [Spot; 4] = [(1.70, 3.10), (2.86, 2.50), (4.15, 2.15), (0.72, 4.05)];
pub const MAST: Spot = (5.15, 0.75);
/// The two poles of the awning. (Its other side is the ship.)
pub const AWNING: [Spot; 2] = [(-5.35, -2.75), (-3.55, -1.15)];
/// The far end of the washing line. (The near one is the ship.)
pub const POST: Spot = (-2.15, 6.75);
pub const LINE: Spot = (-3.55, 4.75);
pub const DUMMY: Spot = (4.9, -2.5);
pub const KETTLE: Spot = (0.95, 1.75);
pub const MUGS: Spot = (2.32, 3.55);
pub const BOOT: Spot = (-1.75, -1.05);
pub const WINDMILL: Spot = (-1.65, 3.55);

/// The way to a spot from the middle of the world.
pub fn spot((x, y): Spot) -> Vec3 {
    let way = Vec3::new(x, 0.0, -y);
    let arc = way.length();
    if arc < 1e-3 { Vec3::Y } else { sphere::offset_dir(Vec3::Y, way / arc, arc, RADIUS) }
}

pub const SWELL: &[(f32, f32)] = &[(2.0, 0.20), (3.0, 0.18), (5.0, 0.10), (9.0, 0.05)];

pub fn land(land: &mut Relief) {
    // the Moon's own face, looking up at where it broke off from, with him on the crown of its head
    let (s, c) = PERCH.to_radians().sin_cos();
    let mid = Vec3::new(0.0, c, -s);
    let face = Face { mid, right: Vec3::NEG_X, up: Vec3::new(0.0, s, c), radius: RADIUS };
    land.smiles(&face, SHARE);
    // where everything stands it is level
    land.put(Shape::Basin { radius: 9.6, floor: 8.4, depth: 0.10, lip: 0.0 }, Vec3::Y, Vec3::X);
    for (at, radius, depth) in [((-1.1, 1.6), 0.62, 0.09), ((2.4, -1.5), 0.85, 0.12), ((-2.6, -3.6), 1.1, 0.16), ((6.9, 3.6), 0.9, 0.13), ((0.4, 9.0), 0.8, 0.11), ((-0.4, -5.2), 0.7, 0.1)] {
        land.put(Shape::Dimple { radius, depth }, spot(at), Vec3::X);
    }
    land.scatter(8, 171, 0.8, |u| {
        let radius = 1.0 + 0.9 * u;
        Shape::Bowl { radius, depth: 0.27 * radius, lip: 0.09 * radius }
    });
    land.scatter(60, 172, 0.3, |u| {
        let radius = 0.26 + 0.44 * u * u;
        Shape::Dimple { radius, depth: 0.19 * radius }
    });
}

pub fn stands(l: &mut Layout) {
    let ship = l.set(What::Capsule, SHIP, SHIP_TURN, 1.0, 1);
    l.name("capsule", ship, 6.0);
    l.set(What::Debris, (-8.3, 5.4), 30.0, 1.0, 1);
    // (whatever the save says, a man walks round these: a chair that is folded up is not in his way)
    for (at, r, h) in SOLID {
        l.solid(spot(*at), *r, *h);
    }
    for (name, at, tall) in [("slab", SLAB, 0.6), ("shelf", SHELF, 1.7), ("television", SET, 1.6), ("mast", MAST, 5.6), ("line", LINE, 2.4), ("dummy", DUMMY, 1.8)] {
        l.name(name, spot(at), tall);
    }
    // he goes to and fro a good deal
    l.trail(TrailKind::Boots, &[(0.3, 0.8), (1.0, 2.6), (0.3, 4.6), (0.0, 6.2)]);
    l.trail(TrailKind::Boots, &[(-0.5, 0.7), (-1.6, 1.5), (-2.9, 1.5)]);
    l.trail(TrailKind::Boots, &[(4.3, 1.6), (4.0, -0.4), (4.5, -1.7)]);
    // and the rest of the Moon that came with it
    let far = [sort(What::Boulders, 0.7, 2.0, 1.0), sort(What::Crystals, 0.7, 1.5, 0.5)];
    l.strew(15, &far, 1, |i| matches!(i.what, What::Boulders | What::Crystals));
    l.litter(46);
}

/// What one cannot walk through besides the ship and the door: where, how wide, how high.
const SOLID: &[(Spot, f32, f32)] = &[(SLAB, 0.42, 0.7), ((-5.75, -1.1), 0.55, 1.9), ((-5.0, -1.75), 0.55, 1.9), (SET, 0.62, 1.7), (MAST, 0.34, 6.0), (POST, 0.16, 2.6), (DUMMY, 0.28, 1.9)];

/// The numbers above are places on a ball that has room for them.
pub fn self_check() -> Result<(), String> {
    let sun = crate::daynight::sunward(PlanetKind::Camp, 0.0);
    let up = sun.y.asin().to_degrees();
    if !(20.0..28.0).contains(&up) || sun.x > -0.85 || sun.z.abs() > 0.25 {
        return Err(format!("the camp: the sun stands {up:.0} degrees up at {sun:.2?}, and it should come in low over the ship"));
    }
    let arc = |a: Spot, b: Spot| sphere::arc_dist(spot(a), spot(b), RADIUS);
    let door = sphere::arc_dist(crate::door::stands(PlanetKind::Camp), spot(SET), RADIUS);
    if door < 2.6 {
        return Err(format!("the camp: the television stands on the doorstep ({door:.1} m)"));
    }
    for (i, a) in SEATS.iter().enumerate() {
        let to = arc(*a, SET);
        if !(1.9..3.6).contains(&to) {
            return Err(format!("the camp: seat {i} is {to:.1} m from the television"));
        }
        if let Some((_, b)) = SEATS.iter().enumerate().find(|(k, b)| *k != i && arc(*a, **b) < 1.0) {
            return Err(format!("the camp: two of them sit on each other at {a:?} and {b:?}"));
        }
    }
    Ok(())
}
