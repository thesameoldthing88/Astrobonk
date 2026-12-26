use super::planets::PlanetKind;
use crate::config::*;
use bevy::prelude::Color;
use rand::{Rng, SeedableRng};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EnemyKind {
    Shambler,
    Sprinter,
    Bruiser,
    Spitter,
    Ufo,
    Burrower,
    Beamer, // long-range railbolt sniper
    Lobber, // mortar artillery with AoE telegraph
    Ghost,  // The Static
    // ---- GDD §9 new enemies, batch 1 (P08) ----
    Rollo,       // curls up and rolls the great circle; accelerates downhill, turns wide
    Trencher,    // burrows a visible ridge to you, then an uppercut launch
    AegisDrone,  // front shield cone that tracks you slowly — flank it
    Sunskimmer,  // high kamikaze diver, whines as it commits
    BeaconTick,  // harmless touch that plants a tracker: the horde paths to you
    Mimic,       // a chest that bites, shockwaves and flees with your gold
    BeamerPrime, // elite sniper: leads its mark and fires over the curve
    // ---- the seven new neighbours (docs/ACT_TWO.md §2, `neighbours.rs`) ----
    Splitshroom,     // a nesting doll: dies in halves, seven of them in all
    ChorusNode,      // an answering machine: every four seconds a beep, and somebody climbs out
    OrbiterWisp,     // a shy satellite: circles you at nine metres and fires inward once a lap
    Graviton,        // a vacuum cleaner: breathes in gems, small enemies and you
    Tidewalker,      // a garden gnome, four metres tall: moves in the dark while nobody looks
    StaticHerald,    // a librarian: it is quiet round her, and what she points at comes
    GlowsporeHorror, // a piñata that runs away and spills sweets
    // ---- PEBBLE (P15, `worlds::pebble`) ----
    WindUp, // a tin mouse: dead straight round the world, until somebody turns its key again
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BossKind {
    CraterpillarJr, // miniboss
    RoverGoneWrong, // miniboss
    Craterpillar,   // Moon stage boss
    Anubot,         // Mars stage boss
    HollowCosmonaut,  // Dark Moon stage boss: the first man here. You do not kill him, you answer
    WelcomeCommittee, // Mars: the tube man put up for the first landing, waving ever since
    Prospector9,      // Mars: a drill that found something once and cannot stop
    PartyLine,        // Dark Moon: a telephone box, ringing. Somebody should pick up
    Ballerina,        // Dark Moon: off the music box that plays the lullaby, one arm missing
    // ---- Pebble (P15) ----
    TheJack,          // a box on two feet, and a crank nobody turns
    BalloonDog,       // eight of them, squeaking
    TheHand,          // Pebble stage boss: a white glove, forty metres of it, looking for the rest of him
}

pub struct EnemyDef {
    pub kind: EnemyKind,
    pub name: &'static str,
    pub hp: f32,
    pub speed: f32,
    pub damage: f32,
    pub xp: f32,
    pub scale: f32,
    /// What it is made of: the paint most of it wears (`horde/cast.rs`), and what flies off it.
    pub color: Color,
    /// Hover height above terrain (0 = walks).
    pub hover: f32,
    /// Preferred combat range in meters (0 = melee, beelines forever).
    pub standoff: f32,
}

impl EnemyKind {
    pub fn def(&self) -> EnemyDef {
        use EnemyKind::*;
        match self {
            Shambler => EnemyDef {
                kind: *self,
                name: "Shambler",
                hp: 14.0,
                speed: 3.1,
                damage: 5.0,
                xp: 1.0,
                scale: 1.0,
                color: Color::srgb(0.34, 0.80, 0.54),
                hover: 0.0,
                standoff: 0.0,
            },
            Sprinter => EnemyDef {
                kind: *self,
                name: "Sprinter",
                hp: 9.0,
                speed: 6.2,
                damage: 5.0,
                xp: 1.2,
                scale: 0.8,
                color: Color::srgb(1.0, 0.82, 0.14),
                hover: 0.0,
                standoff: 0.0,
            },
            Bruiser => EnemyDef {
                kind: *self,
                name: "Bruiser",
                hp: 70.0,
                speed: 2.2,
                damage: 14.0,
                xp: 4.0,
                scale: 1.7,
                color: Color::srgb(0.62, 0.20, 0.20),
                hover: 0.0,
                standoff: 0.0,
            },
            Spitter => EnemyDef {
                kind: *self,
                name: "Spitter",
                hp: 18.0,
                speed: 2.6,
                damage: 8.0,
                xp: 2.0,
                scale: 1.1,
                color: Color::srgb(0.55, 0.36, 0.88),
                hover: 0.0,
                standoff: 13.0,
            },
            Ufo => EnemyDef {
                kind: *self,
                name: "UFO",
                hp: 24.0,
                speed: 4.5,
                damage: 7.0,
                xp: 2.5,
                scale: 1.0,
                color: Color::srgb(0.46, 0.84, 0.94),
                hover: 4.0,
                standoff: 9.0,
            },
            Burrower => EnemyDef {
                kind: *self,
                name: "Burrower",
                hp: 30.0,
                speed: 5.0,
                damage: 12.0,
                xp: 3.0,
                scale: 1.2,
                color: Color::srgb(0.78, 0.56, 0.34),
                hover: 0.0,
                standoff: 0.0,
            },
            Beamer => EnemyDef {
                kind: *self,
                name: "Beamer",
                hp: 26.0,
                speed: 2.8,
                damage: 14.0,
                xp: 3.0,
                scale: 1.3,
                color: Color::srgb(1.0, 0.40, 0.66),
                hover: 0.0,
                standoff: 22.0,
            },
            Lobber => EnemyDef {
                kind: *self,
                name: "Lobber",
                hp: 45.0,
                speed: 1.8,
                damage: 16.0,
                xp: 3.5,
                scale: 1.5,
                color: Color::srgb(0.52, 0.58, 0.24),
                hover: 0.0,
                standoff: 17.0,
            },
            Ghost => EnemyDef {
                kind: *self,
                name: "The Static",
                hp: 20.0,
                speed: 5.4,
                damage: 10.0,
                xp: 0.0, // drops silver instead
                scale: 1.1,
                color: Color::srgb(0.84, 0.93, 1.0),
                hover: 0.6,
                standoff: 0.0,
            },
            // ---- batch 1 (P08): behaviour lives in `bestiary.rs`, tuning in config.rs ----
            Rollo => EnemyDef {
                kind: *self,
                name: "Rollo",
                hp: 38.0,
                speed: ROLLO_CRUISE_SPEED, // its rolling cruise; slopes push it off this
                damage: 11.0,              // at cruise; scales with how fast it is rolling
                xp: 2.5,
                scale: 1.15,
                color: Color::srgb(0.33, 0.48, 0.68),
                hover: 0.0,
                standoff: 0.0,
            },
            Trencher => EnemyDef {
                kind: *self,
                name: "Trencher",
                hp: 55.0,
                speed: 2.6, // on the surface; it tunnels at TRENCH_TUNNEL_SPEED
                damage: 15.0,
                xp: 3.5,
                scale: 1.3,
                color: Color::srgb(0.54, 0.35, 0.23),
                hover: 0.0,
                standoff: 0.0,
            },
            AegisDrone => EnemyDef {
                kind: *self,
                name: "Aegis Drone",
                hp: 45.0,
                speed: 3.3,
                damage: 9.0,
                xp: 3.0,
                scale: 1.1,
                color: Color::srgb(0.50, 0.56, 0.68),
                hover: 1.0,
                standoff: 0.0,
            },
            Sunskimmer => EnemyDef {
                kind: *self,
                name: "Sunskimmer",
                hp: 16.0,
                speed: 11.0, // high cruise; the dive is timed, not paced
                damage: 18.0, // its blast; it has no contact bite at altitude
                xp: 2.0,
                scale: 1.0,
                color: Color::srgb(0.97, 0.60, 0.20),
                hover: SKIM_ALTITUDE,
                standoff: 0.0,
            },
            BeaconTick => EnemyDef {
                kind: *self,
                name: "Beacon Tick",
                hp: 8.0,
                speed: 5.2,
                damage: 0.0, // harmless-looking: its touch plants a tracker instead
                xp: 1.0,
                scale: 0.6,
                color: Color::srgb(0.30, 0.27, 0.40),
                hover: 0.0,
                standoff: 0.0,
            },
            Mimic => EnemyDef {
                kind: *self,
                name: "Mimic Chest",
                hp: 90.0,
                speed: MIMIC_FLEE_SPEED,
                damage: 10.0,
                xp: 6.0,
                scale: 1.2,
                // the chest interactable's own gold, so the thing that jumps up IS the chest
                color: Color::srgb(0.90, 0.64, 0.20),
                hover: 0.0,
                standoff: 0.0,
            },
            BeamerPrime => EnemyDef {
                kind: *self,
                name: "Longshot Beamer Prime",
                hp: 110.0,
                speed: 2.0,
                damage: 24.0,
                xp: 9.0,
                scale: 1.6,
                color: Color::srgb(0.74, 0.12, 0.52),
                hover: 0.0,
                standoff: PRIME_STANDOFF,
            },
            // ---- the seven new neighbours: `neighbours.rs`, tuning in config.rs ----
            Splitshroom => EnemyDef {
                kind: *self,
                name: "Splitshroom",
                hp: 44.0, // of the whole one: a half has `SHROOM_HP` of that
                speed: SHROOM_SPEED[0],
                damage: SHROOM_DAMAGE[0],
                xp: SHROOM_XP[0], // nothing: the four small ones pay for all seven
                scale: SHROOM_SCALE[0],
                color: Color::srgb(0.80, 0.17, 0.34),
                hover: 0.0,
                standoff: 0.0,
            },
            ChorusNode => EnemyDef {
                kind: *self,
                name: "Chorus Node",
                hp: 60.0,
                speed: 0.1, // it goes nowhere (nought is for pots, which nobody has to fear)
                damage: 0.0,
                xp: 6.0,
                scale: 1.6,
                color: Color::srgb(0.86, 0.79, 0.62),
                hover: 0.0,
                standoff: 0.0,
            },
            OrbiterWisp => EnemyDef {
                kind: *self,
                name: "Orbiter Wisp",
                hp: 20.0,
                speed: ORBITER_SPEED,
                damage: 8.0,
                xp: 2.5,
                scale: 0.95,
                color: Color::srgb(0.80, 0.83, 0.86),
                hover: ORBITER_ALTITUDE,
                standoff: ORBITER_RING,
            },
            Graviton => EnemyDef {
                kind: *self,
                name: "Graviton",
                hp: 130.0,
                speed: 2.4,
                damage: 10.0,
                xp: 8.0,
                scale: 1.55,
                color: Color::srgb(0.24, 0.62, 0.62),
                hover: 0.0,
                standoff: 0.0,
            },
            Tidewalker => EnemyDef {
                kind: *self,
                name: "Tidewalker",
                hp: 220.0,
                speed: GNOME_SPEED,
                damage: 14.0,
                xp: 12.0,
                scale: 1.7,
                color: Color::srgb(0.24, 0.36, 0.56),
                hover: 0.0,
                standoff: 0.0,
            },
            StaticHerald => EnemyDef {
                kind: *self,
                name: "Static Herald",
                hp: 280.0,
                speed: 1.3,
                damage: 10.0,
                xp: 18.0,
                scale: 1.5,
                color: Color::srgb(0.16, 0.36, 0.32),
                hover: 0.0,
                standoff: 0.0,
            },
            GlowsporeHorror => EnemyDef {
                kind: *self,
                name: "Glowspore Horror",
                hp: 180.0,
                speed: PINATA_SPEED,
                damage: 0.0, // it only wants to go home
                xp: 6.0,     // and its sweets
                scale: 1.3,
                color: Color::srgb(1.0, 0.46, 0.68),
                hover: 0.0,
                standoff: 0.0,
            },
            WindUp => EnemyDef {
                kind: *self,
                name: "Wind-Up",
                hp: 48.0,
                speed: crate::worlds::pebble::windup::SPEED,
                damage: 14.0,
                xp: 5.0,
                scale: 1.6,
                color: Color::srgb(0.22, 0.64, 0.86),
                hover: 0.0,
                standoff: 0.0,
            },
        }
    }

    /// Every kind, in wire-code order (`netenemy::kind_code`). Asset tables and per-kind
    /// counters index by position in this list.
    pub const ALL: [EnemyKind; 24] = [
        EnemyKind::Shambler,
        EnemyKind::Sprinter,
        EnemyKind::Bruiser,
        EnemyKind::Spitter,
        EnemyKind::Ufo,
        EnemyKind::Burrower,
        EnemyKind::Beamer,
        EnemyKind::Lobber,
        EnemyKind::Ghost,
        EnemyKind::Rollo,
        EnemyKind::Trencher,
        EnemyKind::AegisDrone,
        EnemyKind::Sunskimmer,
        EnemyKind::BeaconTick,
        EnemyKind::Mimic,
        EnemyKind::BeamerPrime,
        EnemyKind::Splitshroom,
        EnemyKind::ChorusNode,
        EnemyKind::OrbiterWisp,
        EnemyKind::Graviton,
        EnemyKind::Tidewalker,
        EnemyKind::StaticHerald,
        EnemyKind::GlowsporeHorror,
        EnemyKind::WindUp,
    ];

    /// Position in [`EnemyKind::ALL`].
    pub fn index(self) -> usize {
        EnemyKind::ALL.iter().position(|k| *k == self).unwrap_or(0)
    }

    /// Kills that pay elite-grade loot without the elite affix (and its ×8 HP): the sniper
    /// the GDD calls an elite, and a mimic coughing up what it swallowed.
    pub fn elite_loot(self) -> bool {
        matches!(self, EnemyKind::BeamerPrime | EnemyKind::Mimic)
    }

    /// Fliers whose hitbox is the COLUMN under them: weapons fly at chest height, and a
    /// diver at altitude would otherwise be unhittable until it had already hit you. The
    /// spatial hash files them at the ground point under their body (`enemies::rebuild_hash`).
    pub fn column_hitbox(self) -> bool {
        matches!(self, EnemyKind::Sunskimmer | EnemyKind::AegisDrone)
    }
}

/// One row of a world's spawn table: WHEN a kind joins the stage's mix (stage seconds), how
/// often it is picked against the other joined kinds, how many may be alive at once for a
/// solo run (scaled by the party's spawn multiplier, GDD §11), and whether the elite roll
/// may promote it. P01's `run::scaling` sets HOW MANY spawn and how tough they are; this
/// table only picks WHICH kind each spawn is.
#[derive(Clone, Copy, Debug)]
pub struct SpawnEntry {
    pub kind: EnemyKind,
    pub join: f32,
    pub weight: f32,
    pub cap: u16,
    pub can_elite: bool,
}

pub const fn row(kind: EnemyKind, join: f32, weight: f32, cap: u16, can_elite: bool) -> SpawnEntry {
    SpawnEntry { kind, join, weight, cap, can_elite }
}

/// No per-kind ceiling beyond the horde's own live cap.
pub const NO_CAP: u16 = u16::MAX;

/// The built eight's §3 arc — the same join marks the global mix used, at equal weight —
/// which every world shares; each world then adds its §9 kinds.
macro_rules! classic_rows {
    () => {
        classic_rows!(1.0)
    };
    // (and how much oftener somebody comes who shoots)
    ($spitters:expr) => {
        [
            row(EnemyKind::Shambler, 0.0, 1.0, NO_CAP, true),
            row(EnemyKind::Sprinter, 90.0, 1.0, NO_CAP, true),
            row(EnemyKind::Spitter, 180.0, $spitters, NO_CAP, true),
            row(EnemyKind::Bruiser, 270.0, 1.0, NO_CAP, true),
            row(EnemyKind::Ufo, 360.0, 1.0, NO_CAP, true),
            row(EnemyKind::Beamer, 360.0, 1.0, NO_CAP, true),
            row(EnemyKind::Burrower, 450.0, 1.0, NO_CAP, true),
            row(EnemyKind::Lobber, 540.0, 1.0, NO_CAP, true),
        ]
    };
}

const fn concat<const A: usize, const B: usize, const N: usize>(a: [SpawnEntry; A], b: [SpawnEntry; B]) -> [SpawnEntry; N] {
    let mut out = [row(EnemyKind::Shambler, 0.0, 0.0, 0, false); N];
    let mut i = 0;
    while i < A {
        out[i] = a[i];
        i += 1;
    }
    let mut j = 0;
    while j < B {
        out[A + j] = b[j];
        j += 1;
    }
    out
}

/// Moon (§9): Rollo and Trencher are the Moon's; the Beacon Tick walks every world.
static MOON_TABLE: [SpawnEntry; 12] = concat(
    classic_rows!(),
    [
        row(EnemyKind::Rollo, 150.0, 0.55, 8, true),
        row(EnemyKind::BeaconTick, 240.0, 0.22, 3, false),
        row(EnemyKind::Trencher, 320.0, 0.40, 6, true),
        row(EnemyKind::ChorusNode, 300.0, 0.07, 3, false),
    ],
);
/// Mars (§9): Aegis Drones, Sunskimmers and the Longshot Beamer Prime.
static MARS_TABLE: [SpawnEntry; 13] = concat(
    classic_rows!(),
    [
        row(EnemyKind::AegisDrone, 200.0, 0.55, 10, true),
        row(EnemyKind::BeaconTick, 240.0, 0.22, 3, false),
        row(EnemyKind::Sunskimmer, 280.0, 0.40, 5, false),
        row(EnemyKind::BeamerPrime, 420.0, 0.14, 2, false),
        row(EnemyKind::OrbiterWisp, 330.0, 0.20, 5, false),
    ],
);
/// Dark Moon: the new neighbours' own street (P11), and the "Any" Beacon Tick earlier than
/// elsewhere — the last world of a chain starts hunting at once. Four of the neighbours are always
/// here; the other three come with the dark and The Static, on every world (`neighbours::night`).
/// A doll's cap counts every body that came out of one, and as each of them is seven, this little
/// weight makes a sixth of the street dolls. It is no more because a doll that stands there is one
/// body and has been paid for as seven: with a quarter of them there were too few others about, and
/// the bots had it easier than before anybody moved in. The Spitters, who hurt from behind them,
/// come a little oftener here for the same reason.
static DARK_MOON_TABLE: [SpawnEntry; 13] = concat(
    classic_rows!(1.25),
    [
        row(EnemyKind::BeaconTick, 120.0, 0.25, 3, false),
        row(EnemyKind::Splitshroom, 60.0, 0.15, 14, false),
        row(EnemyKind::OrbiterWisp, 90.0, 0.22, 5, false),
        row(EnemyKind::ChorusNode, 150.0, 0.10, 6, false),
        row(EnemyKind::Graviton, 210.0, 0.08, 2, false),
    ],
);

/// The world's spawn table. The Mimic Chest is in none of them: it is laid out with the
/// chests (`interact::spawn_interactables`), never spawned by the director.
pub fn spawn_table(planet: PlanetKind) -> &'static [SpawnEntry] {
    match planet {
        PlanetKind::Moon => &MOON_TABLE,
        PlanetKind::Mars => &MARS_TABLE,
        PlanetKind::DarkMoon => &DARK_MOON_TABLE,
        PlanetKind::Pebble => &crate::worlds::pebble::HORDE,
        PlanetKind::Brrrr9 => &crate::worlds::brrrr9::HORDE,
        // (nobody fights there)
        PlanetKind::Home | PlanetKind::Camp => &[],
    }
}

/// Pick the next spawn's kind: a weighted draw over the rows that have joined by `elapsed`
/// (stage seconds) and are under their live cap (`alive[kind.index()]` against
/// `cap × party_scale`). Exactly one `rng` draw whatever the outcome, so a cap filling up
/// never shifts the director's stream. `None` only if nothing is eligible.
pub fn pick_spawn(table: &[SpawnEntry], elapsed: f32, alive: &[u32], party_scale: f32, rng: &mut impl Rng) -> Option<SpawnEntry> {
    let roll: f32 = rng.gen_range(0.0..1.0);
    let open = |r: &&SpawnEntry| {
        r.join <= elapsed && r.weight > 0.0 && (alive.get(r.kind.index()).copied().unwrap_or(0) as f32) < live_cap(r, party_scale)
    };
    let total: f32 = table.iter().filter(open).map(|r| r.weight).sum();
    if total <= 0.0 {
        return None;
    }
    let mut at = roll * total;
    let mut last = None;
    for r in table.iter().filter(open) {
        last = Some(*r);
        if at < r.weight {
            return Some(*r);
        }
        at -= r.weight;
    }
    last
}

/// A row's live ceiling for a party (`PARTY_SPAWN_SCALE`): 5 Sunskimmers solo, 9 for two.
pub fn live_cap(r: &SpawnEntry, party_scale: f32) -> f32 {
    if r.cap == NO_CAP {
        f32::INFINITY
    } else {
        (r.cap as f32 * party_scale.max(1.0)).ceil()
    }
}

/// Headless self-check: every world's table is well-formed and fields its §9 kinds, the
/// picker honours join times, weights and caps.
pub fn table_self_check() -> Result<(), String> {
    use EnemyKind::*;
    let want: [(PlanetKind, &[EnemyKind]); 5] = [
        (PlanetKind::Moon, &[Rollo, Trencher, BeaconTick, ChorusNode]),
        (PlanetKind::Mars, &[AegisDrone, Sunskimmer, BeamerPrime, BeaconTick, OrbiterWisp]),
        (PlanetKind::DarkMoon, &[BeaconTick, Splitshroom, OrbiterWisp, ChorusNode, Graviton]),
        (PlanetKind::Pebble, &[Rollo, Splitshroom, WindUp]),
        (PlanetKind::Brrrr9, &[Rollo, AegisDrone]),
    ];
    for (planet, kinds) in want {
        let t = spawn_table(planet);
        for k in kinds {
            if !t.iter().any(|r| r.kind == *k) {
                return Err(format!("{planet:?}'s spawn table lacks {}", k.def().name));
            }
        }
        if t.iter().any(|r| matches!(r.kind, Mimic | Ghost)) {
            return Err(format!("{planet:?}: the Mimic and The Static are never director spawns"));
        }
        if t.iter().any(|r| matches!(r.kind, Tidewalker | StaticHerald | GlowsporeHorror)) {
            return Err(format!("{planet:?}: who comes with the dark is the night shift's to send"));
        }
        if t.iter().any(|r| r.weight <= 0.0 || r.cap == 0 || r.join < 0.0) {
            return Err(format!("{planet:?}: a row with no weight, no cap or a negative join"));
        }
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        let alive = vec![0u32; EnemyKind::ALL.len()];
        // the cold open is Shamblers only
        for _ in 0..200 {
            if pick_spawn(t, 10.0, &alive, 1.0, &mut rng).map(|r| r.kind) != Some(Shambler) {
                return Err(format!("{planet:?}: something besides Shamblers in the cold open"));
            }
        }
        // late in the stage every row comes up
        let mut seen = vec![0u32; EnemyKind::ALL.len()];
        for _ in 0..20_000 {
            if let Some(r) = pick_spawn(t, 599.0, &alive, 1.0, &mut rng) {
                seen[r.kind.index()] += 1;
            }
        }
        for r in t {
            if seen[r.kind.index()] == 0 {
                return Err(format!("{planet:?}: {} never picked late in the stage", r.kind.def().name));
            }
        }
        // a capped kind at its ceiling is never picked
        for r in t.iter().filter(|r| r.cap != NO_CAP) {
            let mut full = alive.clone();
            full[r.kind.index()] = live_cap(r, 1.75) as u32;
            if (0..2000).any(|_| pick_spawn(t, 599.0, &full, 1.75, &mut rng).is_some_and(|p| p.kind == r.kind)) {
                return Err(format!("{planet:?}: {} picked past its cap", r.kind.def().name));
            }
        }
    }
    Ok(())
}

/// Who comes to which world: the big one, and the two that come before him (`journey`, which also
/// says when). What each of them does is `bosses`. (Where nobody fights, nobody comes: whoever asks
/// all the same is told about the Moon.)
pub fn stage_boss(world: PlanetKind) -> BossKind {
    super::journey::fight(world).map_or(BossKind::Craterpillar, |f| f.boss)
}

pub fn minibosses(world: PlanetKind) -> [BossKind; 2] {
    super::journey::fight(world).map_or([BossKind::CraterpillarJr, BossKind::RoverGoneWrong], |f| f.minis)
}

pub struct BossDef {
    pub kind: BossKind,
    pub name: &'static str,
    pub hp: f32,
    pub speed: f32,
    pub damage: f32,
    pub scale: f32,
    pub color: Color,
    pub is_stage_boss: bool,
}

impl BossKind {
    pub fn def(&self) -> BossDef {
        use BossKind::*;
        match self {
            CraterpillarJr => BossDef {
                kind: *self,
                name: "Craterpillar Jr",
                hp: 1100.0,
                speed: 3.4,
                damage: 16.0,
                scale: 2.6,
                color: Color::srgb(0.50, 0.76, 0.95),
                is_stage_boss: false,
            },
            RoverGoneWrong => BossDef {
                kind: *self,
                name: "Rover Gone Wrong",
                hp: 3000.0,
                speed: 5.2,
                damage: 20.0,
                scale: 2.2,
                color: Color::srgb(0.90, 0.68, 0.28),
                is_stage_boss: false,
            },
            Craterpillar => BossDef {
                kind: *self,
                name: "THE CRATERPILLAR",
                hp: 9200.0,
                speed: 3.0,
                damage: 26.0,
                scale: 4.6,
                color: Color::srgb(0.93, 0.91, 0.84),
                is_stage_boss: true,
            },
            Anubot => BossDef {
                kind: *self,
                name: "JUDGE ANUBOT",
                hp: 13000.0,
                speed: 3.6,
                damage: 32.0,
                scale: 4.2,
                color: Color::srgb(0.96, 0.74, 0.28),
                is_stage_boss: true,
            },
            HollowCosmonaut => BossDef {
                kind: *self,
                name: "THE HOLLOW COSMONAUT",
                hp: 8400.0,
                speed: 3.6,
                damage: 30.0,
                scale: 3.4,
                color: Color::srgb(0.86, 0.42, 0.20),
                is_stage_boss: true,
            },
            WelcomeCommittee => BossDef {
                kind: *self,
                name: "THE WELCOME COMMITTEE",
                hp: 1250.0,
                speed: 2.4,
                damage: 18.0,
                scale: 2.6,
                color: Color::srgb(0.90, 0.16, 0.14),
                is_stage_boss: false,
            },
            Prospector9 => BossDef {
                kind: *self,
                name: "PROSPECTOR-9",
                hp: 1300.0,
                speed: 3.0,
                damage: 20.0,
                scale: 2.4,
                color: Color::srgb(0.95, 0.66, 0.16),
                is_stage_boss: false,
            },
            PartyLine => BossDef {
                kind: *self,
                name: "THE PARTY LINE",
                hp: 1600.0,
                speed: 1.0,
                damage: 17.0,
                scale: 2.5,
                color: Color::srgb(0.84, 0.12, 0.13),
                is_stage_boss: false,
            },
            Ballerina => BossDef {
                kind: *self,
                name: "THE BALLERINA",
                hp: 1250.0,
                speed: 6.0,
                damage: 20.0,
                scale: 2.6,
                color: Color::srgb(0.96, 0.72, 0.78),
                is_stage_boss: false,
            },
            // ---- Pebble (P15) ----
            TheJack => BossDef {
                kind: *self,
                name: "THE JACK",
                hp: 1400.0,
                speed: 4.0,
                damage: 21.0,
                scale: 2.6,
                color: Color::srgb(0.17, 0.32, 0.86),
                is_stage_boss: false,
            },
            BalloonDog => BossDef {
                kind: *self,
                name: "THE BALLOON DOG",
                hp: 1500.0,
                speed: 6.0,
                damage: 18.0,
                scale: 2.4,
                color: Color::srgb(0.13, 0.66, 0.98),
                is_stage_boss: false,
            },
            TheHand => BossDef {
                kind: *self,
                name: "THE HAND",
                hp: 5200.0,
                speed: 4.0,
                damage: 24.0,
                // (what its pieces are measured in is metres: `bosses::rig`)
                scale: 4.0,
                color: Color::srgb(0.97, 0.96, 0.94),
                is_stage_boss: true,
            },
        }
    }

    /// Every one of them, in the order of their numbers on the wire (`bosses::code`).
    pub const ALL: [BossKind; 12] = [
        BossKind::CraterpillarJr,
        BossKind::RoverGoneWrong,
        BossKind::Craterpillar,
        BossKind::Anubot,
        BossKind::HollowCosmonaut,
        BossKind::WelcomeCommittee,
        BossKind::Prospector9,
        BossKind::PartyLine,
        BossKind::Ballerina,
        BossKind::TheJack,
        BossKind::BalloonDog,
        BossKind::TheHand,
    ];

    /// The world it lives on.
    pub fn home(self) -> PlanetKind {
        PlanetKind::ALL.into_iter().find(|w| stage_boss(*w) == self || minibosses(*w).contains(&self)).unwrap_or(PlanetKind::Moon)
    }

    /// By whatever somebody calls it on a command line (`--boss judge`).
    pub fn called(name: &str) -> Option<BossKind> {
        let name = name.to_ascii_lowercase();
        let nick = |k: BossKind| match k {
            BossKind::CraterpillarJr => "jr",
            BossKind::RoverGoneWrong => "rover",
            BossKind::Craterpillar => "worm craterpillar",
            BossKind::Anubot => "judge anubot",
            BossKind::HollowCosmonaut => "cosmonaut hollow",
            BossKind::WelcomeCommittee => "welcome tubeman",
            BossKind::Prospector9 => "prospector drill",
            BossKind::PartyLine => "phone partyline",
            BossKind::Ballerina => "ballerina",
            BossKind::TheJack => "jack thejack",
            BossKind::BalloonDog => "dog balloon balloondog",
            BossKind::TheHand => "hand thehand glove",
        };
        Self::ALL.into_iter().find(|k| nick(*k).split(' ').any(|n| n == name))
    }
}

/// Elite modifier applied to a base enemy: bigger, tougher, shinier, generous.
pub struct EliteMods;
impl EliteMods {
    pub const HP: f32 = 8.0;
    pub const DMG: f32 = 1.8;
    pub const SCALE: f32 = 1.65;
    pub const XP: f32 = 8.0;
}

// ─── GDD §9 "Glitched" elite affixes (P10) ──────────────────────────────────

/// One stacked elite affix. What each DOES lives in `affixes.rs`, its numbers in config.rs.
/// The order is the WIRE order (`bit`, the spawn descriptor's affix byte): append only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Affix {
    Overclocked,
    Leaden,
    Warden,
    Contagious,
    Magnetar,
    Nightborne,
    Meteoric,
    CursedTouched,
}

pub struct AffixDef {
    /// Shown on the callout banner (ASCII: the UI font lacks most glyphs, L66).
    pub name: &'static str,
    /// §9's counterplay, the callout's teaching line.
    pub counterplay: &'static str,
    /// The aura colour that telegraphs it (§9 table). Never red: red is danger's alone (§13).
    pub aura: Color,
    /// Relative odds in the roll (Cursed-Touched also grows with Δ, see `roll_affixes`).
    pub weight: f32,
    /// Segments of its aura ring — the affix reads by SHAPE as well as colour (§13).
    pub ring_segments: u32,
}

impl Affix {
    pub const ALL: [Affix; 8] = [
        Affix::Overclocked,
        Affix::Leaden,
        Affix::Warden,
        Affix::Contagious,
        Affix::Magnetar,
        Affix::Nightborne,
        Affix::Meteoric,
        Affix::CursedTouched,
    ];

    pub fn index(self) -> usize {
        Affix::ALL.iter().position(|a| *a == self).unwrap_or(0)
    }

    /// Its bit in an [`AffixSet`] (and on the wire).
    pub fn bit(self) -> u8 {
        1 << self.index()
    }

    pub fn def(self) -> AffixDef {
        use Affix::*;
        let (name, counterplay, aura, weight, ring_segments) = match self {
            Overclocked => ("OVERCLOCKED", "KITE, DON'T TRADE", Color::srgb(0.95, 0.97, 1.0), 1.0, 3),
            Leaden => ("LEADEN", "BAIT THE WELL AWAY", Color::srgb(0.55, 0.36, 0.20), 1.0, 1),
            Warden => ("WARDEN", "FLANK THE CURVE", Color::srgb(0.25, 0.92, 1.0), 1.0, 4),
            Contagious => ("CONTAGIOUS", "BURST, DON'T CHIP", Color::srgb(0.35, 0.95, 0.30), 1.0, 8),
            Magnetar => ("MAGNETAR", "USE SEEKERS AND PIERCERS", Color::srgb(0.68, 0.32, 1.0), 1.0, 6),
            Nightborne => ("NIGHTBORNE", "FIGHT IT AT DAWN", Color::srgb(0.16, 0.28, 0.95), 1.0, 2),
            Meteoric => ("METEORIC", "WATCH THE SHADOW", Color::srgb(1.0, 0.55, 0.12), 1.0, 5),
            CursedTouched => ("CURSED-TOUCHED", "HIGH RISK, HIGH LOOT", Color::srgb(0.95, 0.75, 0.15), AFFIX_CURSED_WEIGHT, 12),
        };
        AffixDef { name, counterplay, aura, weight, ring_segments }
    }

    /// Can an elite of `kind` carry it? An Aegis Drone already has a front shield (and a
    /// Rollo's ball has no front, and its pace is the slope's, not a stride to overclock);
    /// the Meteoric leap needs a walker that steers with the crowd — not a roller, a
    /// burrower, a tunneller or a flier.
    pub fn allowed_on(self, kind: EnemyKind) -> bool {
        use EnemyKind::*;
        match self {
            Affix::Warden => !matches!(kind, AegisDrone | Rollo),
            Affix::Overclocked => kind != Rollo,
            Affix::Meteoric => !matches!(kind, Rollo | Burrower | Trencher) && kind.def().hover <= 0.0,
            _ => true,
        }
    }
}

/// An elite's stacked affixes, as bits of [`Affix::bit`]. The first set bit in `ALL` order
/// is its PRIMARY (the body's colour).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct AffixSet(pub u8);

impl AffixSet {
    pub const EMPTY: AffixSet = AffixSet(0);
    pub fn has(self, a: Affix) -> bool {
        self.0 & a.bit() != 0
    }
    pub fn with(self, a: Affix) -> AffixSet {
        AffixSet(self.0 | a.bit())
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub fn len(self) -> u32 {
        self.0.count_ones()
    }
    pub fn iter(self) -> impl Iterator<Item = Affix> {
        Affix::ALL.into_iter().filter(move |a| self.has(*a))
    }
    pub fn primary(self) -> Option<Affix> {
        self.iter().next()
    }
    /// "OVERCLOCKED METEORIC".
    pub fn label(self) -> String {
        self.iter().map(|a| a.def().name).collect::<Vec<_>>().join(" ")
    }
    /// §9's named nightmares.
    pub fn nickname(self) -> Option<&'static str> {
        use Affix::*;
        let pair = |a: Affix, b: Affix| self.has(a) && self.has(b);
        if pair(Overclocked, Meteoric) {
            Some("THE POGO GOBLIN")
        } else if pair(Warden, Magnetar) {
            Some("THE UNHITTABLE TURTLE")
        } else {
            None
        }
    }
    /// Parse `--affixes` names ("warden", "cursedtouched" / "cursed").
    pub fn from_names(list: &str) -> AffixSet {
        let mut set = AffixSet::EMPTY;
        for name in list.split(',').map(|s| s.trim().to_ascii_lowercase().replace(['-', '_'], "")) {
            if name == "all" {
                return AffixSet(u8::MAX);
            }
            if let Some(a) = Affix::ALL.iter().find(|a| {
                let n = a.def().name.to_ascii_lowercase().replace('-', "");
                n == name || (name.len() >= 4 && n.starts_with(&name))
            }) {
                set = set.with(*a);
            }
        }
        set
    }
}

/// Roll an elite's affixes (§9 "1-3 stacked, scaling with Difficulty/Cursed"): one, then a
/// second at `extra` and a third at `extra × AFFIX_THIRD_SHARE` (`Scaling::affix_extra`
/// carries the §3 run-time/depth/Δ shape), each drawn by weight from the affixes `kind` may
/// carry and does not have yet. Cursed-Touched's weight grows with `delta` (Δ points): the
/// Cursed items are the honeypot. Always exactly `1 + 2 + 2` draws, so the director's
/// stream never depends on which affixes came up.
pub fn roll_affixes(kind: EnemyKind, extra: f32, delta: f32, rng: &mut impl Rng) -> AffixSet {
    let more = rng.gen_range(0.0..1.0f32);
    let count = 1 + u32::from(more < extra) + u32::from(more < extra * AFFIX_THIRD_SHARE);
    let mut set = AffixSet::EMPTY;
    for i in 0..3 {
        let pick = rng.gen_range(0.0..1.0f32);
        if i >= count {
            continue;
        }
        let weight = |a: &Affix| {
            let w = a.def().weight;
            if *a == Affix::CursedTouched {
                w + AFFIX_CURSED_WEIGHT_DELTA * delta.max(0.0)
            } else {
                w
            }
        };
        let open: Vec<Affix> = Affix::ALL.into_iter().filter(|a| a.allowed_on(kind) && !set.has(*a)).collect();
        let total: f32 = open.iter().map(weight).sum();
        let mut at = pick * total;
        for a in &open {
            let w = weight(a);
            if at < w {
                set = set.with(*a);
                break;
            }
            at -= w;
        }
    }
    set
}

/// Headless self-check: the affix table and the roll.
pub fn affix_self_check() -> Result<(), String> {
    let mut rng = rand::rngs::StdRng::seed_from_u64(0xAF1);
    let mut seen = [0u32; 8];
    let mut counts = [0u32; 4];
    for i in 0..20_000 {
        let kind = EnemyKind::ALL[i % EnemyKind::ALL.len()];
        let set = roll_affixes(kind, 0.5, 0.0, &mut rng);
        if set.is_empty() || set.len() > 3 {
            return Err(format!("an elite rolled {} affixes", set.len()));
        }
        if let Some(bad) = set.iter().find(|a| !a.allowed_on(kind)) {
            return Err(format!("a {} rolled {}", kind.def().name, bad.def().name));
        }
        counts[set.len() as usize] += 1;
        for a in set.iter() {
            seen[a.index()] += 1;
        }
    }
    if let Some(i) = seen.iter().position(|n| *n == 0) {
        return Err(format!("{} never rolled", Affix::ALL[i].def().name));
    }
    if counts[2] == 0 || counts[3] == 0 {
        return Err(format!("stacks never reached 2 or 3 affixes: {counts:?}"));
    }
    // no extra chance: always exactly one; a sure one: always three
    if (0..500).any(|_| roll_affixes(EnemyKind::Shambler, 0.0, 0.0, &mut rng).len() != 1) {
        return Err("a zero extra chance still stacked affixes".into());
    }
    if (0..500).any(|_| roll_affixes(EnemyKind::Shambler, 1.0 / AFFIX_THIRD_SHARE, 0.0, &mut rng).len() != 3) {
        return Err("a sure extra chance did not stack three".into());
    }
    // the Cursed honeypot: Δ makes Cursed-Touched likelier
    let cursed = |delta: f32, rng: &mut rand::rngs::StdRng| {
        (0..6000).filter(|_| roll_affixes(EnemyKind::Shambler, 0.0, delta, rng).has(Affix::CursedTouched)).count()
    };
    let (calm, cursed_run) = (cursed(0.0, &mut rng), cursed(6.0, &mut rng));
    if cursed_run <= calm * 3 / 2 {
        return Err(format!("Cursed-Touched did not grow with Delta ({calm} -> {cursed_run} of 6000)"));
    }
    // wire bits are distinct and the names parse back
    for a in Affix::ALL {
        if AffixSet::from_names(&a.def().name.to_ascii_lowercase()) != AffixSet::EMPTY.with(a) {
            return Err(format!("--affixes cannot name {}", a.def().name));
        }
        if a.def().name.bytes().any(|b| !b.is_ascii()) || a.def().counterplay.bytes().any(|b| !b.is_ascii()) {
            return Err(format!("{}'s text is not ASCII (L66)", a.def().name));
        }
    }
    if AffixSet::EMPTY.with(Affix::Overclocked).with(Affix::Meteoric).nickname() != Some("THE POGO GOBLIN") {
        return Err("the pogo goblin went unnamed".into());
    }
    Ok(())
}
