use crate::gait::Gait;
use crate::worlds::{brrrr9, camp, home, pebble};
use bevy::prelude::{Color, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlanetKind {
    Moon,
    Mars,
    DarkMoon,
    // (each of these is a file of its own, `src/worlds/`; the tables here only ask it)
    Pebble,
    Brrrr9,
    Home,
    /// The crash site: where he wakes up. No door leads there (`journey::next`).
    Camp,
}

/// What grows on a world and has opinions about you. (What only stands there is scenery.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloraStyle {
    /// Turquoise hoops of thorn: they snag you (`gimmicks`).
    Thorns,
    /// Pale caps with something orange under the skin: they go off (`gimmicks`).
    GlowShrooms,
}

/// How a world is lit (§4 day/night, §12 "Color & lighting per world"). The sun's key light
/// sweeps the surface over a stage (`daynight`); ambient is deliberately dim so the night
/// side is dark and the flashlight earns its keep.
#[derive(Clone, Copy, Debug)]
pub struct SkyDef {
    /// Illuminance of the sun's key light (lux) on the day side.
    pub sun_lux: f32,
    /// Ambient brightness and tint with the local astronaut in full day. The deep-night end
    /// of the blend is the world's toon night fill (`ToonLook::night`, §12: the Moon's night
    /// blue-black under Earthlight, Mars's a muddy brown, the Dark Moon's near-black).
    pub ambient_day: f32,
    pub ambient_day_color: Color,
    /// Where the spin axis points: a turn about the core's Y axis (radians). The axis itself
    /// always lies in the crash site's horizon, so the sun passes over it.
    pub axis_yaw: f32,
    /// How far (radians) the sun's path leans off the equator — a pole in long twilight.
    pub declination: f32,
}

pub struct PlanetDef {
    pub kind: PlanetKind,
    pub name: &'static str,
    pub desc: &'static str,
    pub radius: f32,
    pub seed: u32,
    pub ground: Color,
    pub ground_high: Color,
    pub sky: Color,
    pub sun: Color,
    pub pots: usize,
    /// The plants the rules know about, and how many.
    pub flora: Option<(FloraStyle, usize)>,
    pub has_earthrise: bool,
    /// The §3 planet multiplier `T` on enemy HP and damage — "hotter/weirder deeper" (§8),
    /// so a world's bite matches where it sits in the campaign map.
    pub threat: f32,
    pub light: SkyDef,
    /// How many of them fit on it at once, however many have come to fight them.
    pub crowd: usize,
    /// How big whoever lives there is, next to himself on the Moon.
    pub stature: f32,
    /// How much further off the camera stands. (How far off everything else is, is asked of the
    /// radius: `reach`.)
    pub view: f32,
    /// How he moves there.
    pub gait: Gait,
}

/// A world's toon grade (locked direction #7), applied by `toon::apply_world_look` whenever
/// the stage's planet changes. Its sky, sun and ground colors stay on `PlanetDef`.
pub struct ToonLook {
    /// Ink outline color: a deep shade of the world, never pure black, never danger red.
    pub ink: Color,
    /// The night side's only light (the global ambient): tint and brightness. It is what falls
    /// on him, on the horde and on whatever was made: cold enough to feel like dread, bright
    /// enough that nobody ever turns into a hole in the picture.
    pub night: Color,
    pub night_brightness: f32,
    /// How much of that the ground and the rocks keep. A night is dark because the GROUND is,
    /// so that the flashlight cone is THE read, and so that whoever stands there stands off it.
    pub night_ground: f32,
    /// Color grading: post-tonemap saturation, so the flat cel colors pop...
    pub saturation: f32,
    /// ...and exposure (EV): cel bands light a face fully or not at all, so a bright world
    /// (the pale Moon) needs stopping down to keep its lit side from bleaching to white.
    pub exposure: f32,
}

/// How a world's sky is painted (`sky.rs`). Every colour is 0xRRGGBB as the SCREEN should show
/// it; the world's exposure and tone curve are undone before it reaches the shader.
#[derive(Clone, Copy, Debug)]
pub struct SkyPaint {
    /// The deep sky, and three tones of nebula over it with the share of the noise each starts at.
    pub ink: u32,
    pub nebula: [(u32, f32); 3],
    /// The pole of the band the stars crowd along.
    pub band: Vec3,
    /// How many stars and how bright.
    pub stars: (f32, f32),
    /// The air: how fast it thins (metres), how thick it is, its colour by day, right down on the
    /// horizon by day, along the terminator (with how strongly), and by night.
    pub air_height: f32,
    pub air_thick: f32,
    /// A high thin haze over it, that carries the horizon's colour up the sky.
    pub haze: f32,
    pub air_day: u32,
    pub air_low: u32,
    pub air_dusk: u32,
    pub dusk: f32,
    pub air_night: u32,
    /// How far a sunlit sky hides the stars, 0..1, and how much dust streaks its horizon.
    pub veil: f32,
    pub dust: f32,
    /// The drawn sun: disc, its radius (degrees), its rings; an eclipse burns only round the rim.
    pub sun: u32,
    pub sun_radius: f32,
    pub sun_ring: u32,
    pub eclipse: bool,
    /// The Earth's radius in this sky (degrees), if it is up (`PlanetDef::has_earthrise`).
    pub earth_radius: f32,
    /// Two little moons of its own (0 = none).
    pub moon: u32,
    /// Things that look back out of the dark.
    pub eyes: Option<u32>,
}

/// How a world's ground is painted (`ground.rs`), as paint: 0xRRGGBB before any light falls
/// on it, so paler and bluer than it ends up looking (each world's sun is warm and its shade
/// cool). Four flat tones, dark to light, each with where it starts on the 0..1 tone field.
#[derive(Clone, Copy, Debug)]
pub struct GroundTones {
    pub tones: [(u32, f32); 4],
    /// The line drawn along a lip, and the lit side of small things.
    pub lip: u32,
    /// The shaded side of small things, and cracks.
    pub pit: u32,
    /// What glows out of it, and how strongly.
    pub glow: (u32, f32),
    /// How much of the air its standing water shows, 0..1 (0: a dry world).
    pub wet: f32,
}

impl PlanetKind {
    /// (In this order everywhere there is a list of them: append, never reorder.)
    pub const ALL: [PlanetKind; 7] = [PlanetKind::Moon, PlanetKind::Mars, PlanetKind::DarkMoon, PlanetKind::Pebble, PlanetKind::Brrrr9, PlanetKind::Home, PlanetKind::Camp];

    /// What it is called on a command line (`--planet`, `--from`) and in the names of recordings.
    pub fn flag(self) -> &'static str {
        match self {
            PlanetKind::Moon => "moon",
            PlanetKind::Mars => "mars",
            PlanetKind::DarkMoon => "darkmoon",
            PlanetKind::Pebble => "pebble",
            PlanetKind::Brrrr9 => "brrrr9",
            PlanetKind::Home => "home",
            PlanetKind::Camp => "camp",
        }
    }

    pub fn called(name: &str) -> Option<PlanetKind> {
        PlanetKind::ALL.into_iter().find(|k| k.flag() == name)
    }

    /// The world somebody asked for, `--from` or `--planet` (what the difference is:
    /// `RunState::put_down`).
    pub fn from_args(args: &[String]) -> Option<PlanetKind> {
        PlanetKind::after(args, "--from").or_else(|| PlanetKind::after(args, "--planet"))
    }

    /// The world that stands behind this flag. (A number behind `--from` is the film camera's: the
    /// second it starts at.)
    pub fn after(args: &[String], flag: &str) -> Option<PlanetKind> {
        let name = args.iter().position(|a| a == flag).and_then(|p| args.get(p + 1)).filter(|n| n.parse::<f32>().is_err())?;
        Some(PlanetKind::called(name).unwrap_or_else(|| {
            eprintln!("{flag} {name}: there is no such world. There are: {}", PlanetKind::ALL.map(|k| k.flag()).join(", "));
            std::process::exit(2)
        }))
    }

    pub fn def(&self) -> PlanetDef {
        use PlanetKind::*;
        match self {
            Moon => PlanetDef {
                kind: *self,
                name: "THE MOON",
                desc: "Home turf. Well. Near-home turf.",
                radius: 64.0,
                seed: 7,
                ground: Color::srgb(0.54, 0.55, 0.63),
                ground_high: Color::srgb(0.78, 0.79, 0.88),
                sky: Color::srgb(0.016, 0.022, 0.06),
                sun: Color::srgb(1.0, 0.958, 0.76),
                pots: 60,
                flora: None,
                has_earthrise: true,
                threat: 1.0,
                // a warm hard sun and indigo shadows; the night is navy under Earthlight
                light: SkyDef {
                    sun_lux: 6_600.0,
                    ambient_day: 3_000.0,
                    ambient_day_color: Color::srgb(0.78, 0.81, 1.0),
                    axis_yaw: 2.84,
                    declination: 0.05,
                },
                crowd: usize::MAX,
                stature: 1.0,
                view: 1.0,
                gait: Gait::PLAIN,
            },
            Mars => PlanetDef {
                kind: *self,
                name: "MARS",
                desc: "Red, dead, and full of teeth.",
                radius: 76.0,
                seed: 23,
                ground: Color::srgb(0.74, 0.46, 0.30),
                ground_high: Color::srgb(0.88, 0.66, 0.46),
                sky: Color::srgb(0.04, 0.02, 0.045),
                sun: Color::srgb(1.0, 0.99, 0.87),
                pots: 68,
                flora: Some((FloraStyle::Thorns, 64)),
                has_earthrise: false,
                threat: 1.1,
                // the haze does the reddening: a pale sun, plum shadows, a bruised night
                light: SkyDef {
                    sun_lux: 4_900.0,
                    ambient_day: 1_600.0,
                    ambient_day_color: Color::srgb(1.0, 0.88, 0.99),
                    axis_yaw: 4.12,
                    declination: 0.12,
                },
                crowd: usize::MAX,
                stature: 1.0,
                view: 1.0,
                gait: Gait::PLAIN,
            },
            DarkMoon => PlanetDef {
                kind: *self,
                name: "THE DARK MOON",
                desc: "It was not on any chart.",
                radius: 54.0,
                seed: 66,
                ground: Color::srgb(0.20, 0.16, 0.28),
                ground_high: Color::srgb(0.36, 0.28, 0.46),
                sky: Color::srgb(0.03, 0.008, 0.055),
                sun: Color::srgb(0.94, 0.92, 1.0),
                pots: 38,
                flora: Some((FloraStyle::GlowShrooms, 55)),
                has_earthrise: false,
                threat: 1.25,
                // an eclipse for a key light, and a near-black night: the fungus IS the light
                light: SkyDef {
                    sun_lux: 3_400.0,
                    ambient_day: 1_950.0,
                    ambient_day_color: Color::srgb(0.81, 0.716, 1.0),
                    axis_yaw: 0.55,
                    declination: 0.12,
                },
                crowd: usize::MAX,
                stature: 1.0,
                view: 1.0,
                gait: Gait::PLAIN,
            },
            Pebble => pebble::def(),
            Brrrr9 => brrrr9::def(),
            Home => home::def(),
            Camp => camp::def(),
        }
    }

    /// The toon grade (see `ToonLook`). Exhaustive on purpose: a new world must pick one.
    pub fn look(&self) -> ToonLook {
        use PlanetKind::*;
        match self {
            Moon => ToonLook {
                ink: Color::srgb(0.05, 0.06, 0.15),
                night: Color::srgb(0.68, 0.76, 1.0),
                night_brightness: 1_450.0,
                night_ground: 0.42,
                saturation: 1.1,
                exposure: -0.7,
            },
            Mars => ToonLook {
                ink: Color::srgb(0.13, 0.05, 0.05),
                night: Color::srgb(0.80, 0.68, 1.0),
                night_brightness: 1_150.0,
                night_ground: 0.60,
                saturation: 1.0,
                exposure: -0.25,
            },
            DarkMoon => ToonLook {
                ink: Color::srgb(0.06, 0.02, 0.1),
                night: Color::srgb(0.735, 0.634, 1.0),
                night_brightness: 1_050.0,
                night_ground: 0.52,
                saturation: 1.05,
                exposure: -0.15,
            },
            Pebble => pebble::look(),
            Brrrr9 => brrrr9::look(),
            Home => home::look(),
            Camp => Moon.look(),
        }
    }

    /// What a white surface facing the sun sends the camera, before the tone curve: the sun and
    /// the day's ambient together, measured in a photo. Whoever mixes paint for this world
    /// (`scenery`) divides by it, so change it with `SkyDef`.
    pub fn daylight(&self) -> Vec3 {
        use PlanetKind::*;
        match self {
            Moon => Vec3::new(2.0, 1.92, 1.80),
            Mars => Vec3::new(1.60, 1.46, 1.30),
            DarkMoon => Vec3::new(1.05, 0.92, 1.40),
            // (what those three measured, and what any other sun and sky come to by the same sum)
            _ => {
                let l = self.def();
                let v = |c: Color| { let c = c.to_linear(); Vec3::new(c.red, c.green, c.blue) };
                v(l.sun) * l.light.sun_lux * 0.2145e-3 + v(l.light.ambient_day_color) * l.light.ambient_day * 0.3446e-3
            }
        }
    }

    /// The sky (see `SkyPaint`). Exhaustive on purpose: a new world must paint its own.
    pub fn paint(&self) -> SkyPaint {
        use PlanetKind::*;
        match self {
            // lonely: ink navy down to teal, and one huge blue reason to go home
            Moon => SkyPaint {
                ink: 0x0A0F2C,
                nebula: [(0x0F1A3E, 0.46), (0x182C5C, 0.68), (0x34376F, 0.88)],
                band: Vec3::new(0.55, 0.62, -0.42),
                stars: (1.0, 1.0),
                air_height: 1.7,
                air_thick: 0.95,
                haze: 0.30,
                air_day: 0x236C86,
                air_low: 0x7FD9CE,
                air_dusk: 0xF0936A,
                dusk: 0.85,
                air_night: 0x1B3A78,
                veil: 0.3,
                dust: 0.0,
                sun: 0xFFF9E4,
                sun_radius: 2.4,
                sun_ring: 0xFFDE94,
                eclipse: false,
                earth_radius: 5.8,
                moon: 0,
                eyes: None,
            },
            // angry: a dusty rose lid clamped over the world, with a cold blue sunset in it
            Mars => SkyPaint {
                ink: 0x23132F,
                nebula: [(0x301A3C, 0.42), (0x462446, 0.62), (0x62304F, 0.84)],
                band: Vec3::new(-0.3, 0.5, 0.8),
                stars: (0.75, 0.9),
                air_height: 5.0,
                air_thick: 1.0,
                haze: 0.62,
                air_day: 0xCE7F74,
                air_low: 0xF3BE98,
                air_dusk: 0x86B4D6,
                dusk: 0.6,
                air_night: 0x4A264C,
                veil: 1.0,
                dust: 0.5,
                sun: 0xFFF6EA,
                sun_radius: 1.8,
                sun_ring: 0xD3E6F2,
                eclipse: false,
                earth_radius: 0.0,
                moon: 0xD2AE94,
                eyes: None,
            },
            // afraid: nothing, and things that blink in it
            DarkMoon => SkyPaint {
                ink: 0x06030D,
                nebula: [(0x0F071C, 0.38), (0x1B0E33, 0.58), (0x2F1650, 0.80)],
                band: Vec3::new(0.2, 0.9, 0.4),
                stars: (0.35, 0.5),
                air_height: 1.8,
                air_thick: 0.9,
                haze: 0.12,
                air_day: 0x3B1D63,
                air_low: 0x7C46AE,
                air_dusk: 0x97358F,
                dusk: 0.6,
                air_night: 0x24103F,
                veil: 0.3,
                dust: 0.25,
                sun: 0xEAD8FF,
                sun_radius: 3.4,
                sun_ring: 0x7D4BD0,
                eclipse: true,
                earth_radius: 0.0,
                moon: 0,
                eyes: Some(0xDDEBB4),
            },
            Pebble => pebble::sky(),
            Brrrr9 => brrrr9::sky(),
            Home => home::sky(),
            Camp => Moon.paint(),
        }
    }

    /// The ground (see `GroundTones`). Exhaustive on purpose, like the rest.
    pub fn ground_paint(&self) -> GroundTones {
        use PlanetKind::*;
        match self {
            Moon => GroundTones {
                tones: [(0x7E80AA, 0.0), (0x9598C6, 0.27), (0xB2B5E0, 0.43), (0xE4E7F8, 0.78)],
                lip: 0xFFFFFF,
                pit: 0x6A6D99,
                glow: (0x000000, 0.0),
                wet: 0.0,
            },
            Mars => GroundTones {
                tones: [(0x8B5A51, 0.0), (0xA5725D, 0.24), (0xCA8F6B, 0.42), (0xFFD598, 0.82)],
                lip: 0xFFF4C8,
                pit: 0x6F4850,
                glow: (0x000000, 0.0),
                wet: 0.0,
            },
            DarkMoon => GroundTones {
                tones: [(0x50485E, 0.0), (0x635871, 0.28), (0x766B84, 0.48), (0x948AA6, 0.84)],
                lip: 0xC2BAF6,
                pit: 0x393146,
                glow: (0xFF3FB4, 1.7),
                wet: 1.0,
            },
            Pebble => pebble::ground(),
            Brrrr9 => brrrr9::ground(),
            Home => home::ground(),
            Camp => Moon.ground_paint(),
        }
    }
}
