//! PEBBLE: a glass marble, 20 m in radius, bubblegum and cream. Somebody was playing marbles with
//! worlds and lost this one behind something. (`docs/ACT_THREE.md` §5)
//!
//! Everything this world is stands in this file and the folder of its name, and the shared tables
//! only ask it: how it is lit, how its ground goes and what lies about on it are here; `glass` is what
//! it is made of, `toys` what was left on it, `train` the one that goes round it, `round` why nothing
//! that is thrown here is ever gone.

pub mod film;
pub mod glass;
pub mod probe;
pub mod round;
pub mod toys;
pub mod train;
pub mod windup;

use crate::content::enemies::{row, EnemyKind::*, SpawnEntry, NO_CAP};
use crate::content::planets::*;
use crate::gait::{Footing, Gait};
use crate::relief::{Relief, Shape};
use crate::scenery::plan::{sort, Layout, What};
use crate::sphere::offset_dir;
use bevy::prelude::*;

pub const RADIUS: f32 = 20.0;

/// What this world does to whoever is on it: one list for both games, as the bosses' is.
pub fn rules(app: &mut App) {
    app.add_plugins((round::rules, train::rules));
}

/// ...and everything of it that needs somebody to look and to listen: the windowed game's.
pub fn looks(app: &mut App) {
    app.add_plugins((glass::plugin, train::looks, windup::looks));
}

pub fn self_check() -> Result<(), String> {
    // (all of them at once: what is wrong with a world is seldom one thing)
    let wrong: Vec<String> = [round::self_check(), train::self_check(), windup::self_check()].into_iter().filter_map(Result::err).collect();
    if wrong.is_empty() { Ok(()) } else { Err(wrong.join("; ")) }
}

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
    ToonLook { ink: Color::srgb(0.16, 0.05, 0.20), night: Color::srgb(0.76, 0.66, 1.0), night_brightness: 1_500.0, night_ground: 0.50, saturation: 1.1, exposure: -0.5 }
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

/// (waves per radian, metres): a marble is round. A little is left to run over.
pub const SWELL: &[(f32, f32)] = &[(2.0, 0.10), (3.0, 0.09), (5.0, 0.05)];

/// The place `x` metres to the right and `y` ahead of where he lands, as the ground goes.
fn spot((x, y): (f32, f32)) -> Vec3 {
    let way = Vec3::new(x, 0.0, -y);
    offset_dir(Vec3::Y, way.normalize_or(Vec3::NEG_Z), way.length(), RADIUS)
}

/// A sloping brick: where, and which way is up it (degrees round to the right from straight ahead).
#[derive(Clone, Copy)]
pub struct Ramp {
    at: (f32, f32),
    turn: f32,
    /// Long, wide, high (m).
    size: (f32, f32, f32),
}

impl Ramp {
    pub fn size(&self) -> (f32, f32) {
        (self.size.0, self.size.1)
    }
    fn way(&self, at: Vec3) -> Vec3 {
        let a = self.turn.to_radians();
        let ahead = Vec3::new(a.sin(), 0.0, -a.cos());
        (ahead - at * ahead.dot(at)).normalize_or(Vec3::X)
    }
}

/// Four of them. Up the first one runs from where he lands, and off the end of it he is over the
/// train.
pub const WEDGES: [Ramp; 4] = [
    Ramp { at: (9.5, 4.4), turn: -20.0, size: (6.8, 3.2, 1.7) },
    Ramp { at: (-26.4, -1.5), turn: 65.0, size: (6.8, 3.2, 1.7) },
    Ramp { at: (27.1, 24.1), turn: -140.0, size: (7.2, 3.4, 1.8) },
    Ramp { at: (-44.8, -22.0), turn: 20.0, size: (6.8, 3.2, 1.7) },
];

/// A marble has hardly any hills. What it has is thumb prints. (All of it keeps off the track.)
pub fn land(land: &mut Relief) {
    land.put(Shape::Basin { radius: 7.5, floor: 6.0, depth: 0.0, lip: 0.0 }, Vec3::Y, Vec3::X);
    for (at, radius, height) in [((0.8, -25.5), 3.8, 0.9), ((37.0, -1.3), 4.2, 1.0), ((18.6, -35.4), 4.4, 1.1), ((-12.2, 36.2), 4.0, 0.8), ((-38.6, 11.1), 4.6, 1.2)] {
        land.put(Shape::Mound { radius, height }, spot(at), Vec3::X);
    }
    for (at, radius, depth) in [((-32.7, 39.8), 3.2, 0.8), ((-21.0, 18.9), 3.4, 0.9), ((23.0, 6.7), 3.6, 0.9), ((-11.6, -39.8), 3.2, 0.7)] {
        land.put(Shape::Bowl { radius, depth, lip: 0.15 }, spot(at), Vec3::X);
    }
    for w in WEDGES {
        let (long, wide, high) = w.size;
        let at = spot(w.at);
        land.put(Shape::Wedge { long, wide, high }, at, w.way(at));
    }
}

/// What lies about. The four with a letter on them were dropped in this order: one on each side of
/// where he lands, one behind him, one round the back.
pub fn stands(l: &mut Layout) {
    for (i, w) in WEDGES.iter().enumerate() {
        let at = spot(w.at);
        l.put(What::Wedge, at, w.way(at), 1.0, i as u32);
    }
    for (i, (at, turn, name)) in [((-9.5, 13.0), 24.0, "letter K"), ((18.0, -8.5), -30.0, "letter O"), ((-20.0, -25.0), 15.0, "letter N"), ((22.0, 42.0), -18.0, "letter B")].into_iter().enumerate() {
        let dir = l.set(What::Letter, at, turn, 4.2, i as u32);
        l.name(name, dir, 4.2);
    }
    // three blocks over the track, just high enough for a train
    let gate = train::on_track(train::GATE);
    l.put(What::Bridge, gate, train::way_at(train::GATE), 1.0, 0);
    l.name("bridge", gate, 5.1);
    let top = l.set(What::Top, (-2.0, 24.5), 0.0, 5.4, 1);
    l.name("top", top, 5.4);
    let mill = l.set(What::Windmill, (4.0, 15.8), 14.0, 4.8, 1);
    l.name("windmill", mill, 6.4);
    l.set(What::Windmill, (-4.5, -13.0), 160.0, 4.2, 2);
    // somebody was going to draw something
    for (i, (at, size)) in [((11.5, 20.5), 8.2), ((15.0, 19.0), 5.6), ((13.2, 23.6), 6.8)].into_iter().enumerate() {
        let dir = l.set(What::Crayon, at, 0.0, size, i as u32);
        if i == 0 {
            l.name("crayons", dir, 8.2);
        }
    }
    let stack = l.set(What::Block, (-16.5, 7.0), 12.0, 4.8, 6);
    l.name("blocks", stack, 4.8);
    let ball = l.set(What::Marble, (-10.0, -4.5), 0.0, 2.1, 0);
    l.name("marble", ball, 2.1);
    l.strew(20, &[sort(What::Crayon, 5.0, 8.4, 3.0), sort(What::Windmill, 3.8, 5.2, 2.0), sort(What::Block, 2.4, 4.8, 2.4)], 1, |i| i.what.tall(i.size) > 3.0);
    l.strew(12, &[sort(What::Block, 1.3, 2.0, 2.0), sort(What::Marble, 1.2, 2.2, 3.0)], 1, |_| true);
    l.litter(40);
}

/// More of them balls, and the doll that comes in halves. Nobody shoots far on a world this round.
pub static HORDE: [SpawnEntry; 9] = [
    row(Shambler, 0.0, 1.0, NO_CAP, true),
    row(Sprinter, 90.0, 1.0, NO_CAP, true),
    row(WindUp, 75.0, 0.16, 4, false),
    row(Rollo, 120.0, 1.1, 14, true),
    row(Splitshroom, 150.0, 0.45, 14, false),
    row(Spitter, 210.0, 0.7, NO_CAP, true),
    row(BeaconTick, 240.0, 0.22, 3, false),
    row(Bruiser, 270.0, 0.8, NO_CAP, true),
    row(Ufo, 360.0, 0.8, NO_CAP, true),
];
