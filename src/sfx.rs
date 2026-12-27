//! The effects: one row per sound, one recipe per row.
//!
//! The family resemblance is wood. Bonk is named after the noise his head makes on the tank
//! glass, so everything we hit with is a relative of that knock: a hit is a small dry one, a
//! kill is one that pops, a crit is the big one with a frying pan behind it. What you EARN is
//! metal and glass and in key (gems, coins, chests, levels all lean on the rising fourth of
//! "bring BACK"), and what HURTS is low, dull and close, as if heard from inside the helmet.
//! A player with their eyes shut should know which of the three just happened.
//!
//! The rows are the bank: `rows!` makes both the list of sounds and the match over them, so a
//! new `Sfx` without a row here does not compile. (Four weapons once shipped silent because
//! the bank was a list somebody had to remember.)

mod neighbours;
mod rink;

use crate::bank;
use crate::bosses::noise;
use crate::door::bell as doorbell;
use crate::config::{HITSTOP_BOSS_SECS, HITSTOP_DILATE_SECS, HITSTOP_DILATE_SPEED, HITSTOP_FREEZE_SPEED, ORBIT_HOLD, ORBIT_TWINKLE_AT};
use crate::messages::Sfx;
use crate::stings;
use crate::synth::*;

mod sky;

/// How one sound behaves in the crowd.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// How many different recordings to bake. Anything heard all the time gets several.
    pub takes: u32,
    /// How loud it sounds (`Take::loudness`), in decibels. The scores sit around -25, so a
    /// row above that is heard over the band and a row below it is part of the furniture.
    pub db: f32,
    /// How far each play may stray from pitch, in semitones either way.
    pub stray: f32,
    /// Seconds before the same sound may start again; what lands inside is swallowed.
    pub gap: f32,
    /// How many of it may ring at once.
    pub crowd: usize,
    /// Who gives way when the voices run out: higher stays. From `mixer::FRONT` up it also
    /// stands in front of the crowd, which steps back for it and cannot bury it in a riot.
    pub rank: u8,
    /// Decibels the music leans out while it speaks.
    pub duck: f32,
    /// How much of it reaches the walls of the small room, and of the hall.
    pub room: f32,
    pub hall: f32,
    /// Follows the key of the world's score, so it must not stray.
    pub tuned: bool,
}

macro_rules! rows {
    ($( $id:ident [$($shelf:literal)*] $takes:literal, $db:literal, $stray:literal, $gap:literal, $crowd:literal, $rank:literal,
        $duck:literal, $room:literal, $hall:literal, $tuned:literal, $make:expr; )*) => {
        /// Every sound there is, in table order.
        pub const ALL: &[Sfx] = &[$(Sfx::$id),*];

        pub fn row(s: Sfx) -> Row {
            match s {
                $(Sfx::$id => Row {
                    takes: $takes, db: $db, stray: $stray, gap: $gap, crowd: $crowd, rank: $rank,
                    duck: $duck, room: $room, hall: $hall, tuned: $tuned,
                },)*
            }
        }

        /// What it is called on the shelf (`bank`). More than one name is more than one family
        /// of the same sound, and `Cue::of` says which: a boot in moon dust, in grit, in moss.
        /// None at all: it is not one recording but a small piece of music, and has a recipe.
        pub fn shelf(s: Sfx) -> &'static [&'static str] {
            match s {
                $(Sfx::$id => &[$($shelf),*],)*
            }
        }

        /// The recipe: perform one take of a sound, for a world with this long a face. Slow;
        /// background threads only.
        fn make(s: Sfx, take: u32, minor: bool) -> Take {
            let make: fn(u32, bool) -> Take = match s {
                $(Sfx::$id => $make,)*
            };
            make(take, minor)
        }
    };
}

/// Seconds the world stands still when a boss is felled by somebody who is alone in it
/// (`fx::Hitstop`: frozen, and then not quite up to speed).
pub const STANDSTILL: f32 = HITSTOP_BOSS_SECS * (1.0 - HITSTOP_FREEZE_SPEED) + HITSTOP_DILATE_SECS * (1.0 - HITSTOP_DILATE_SPEED);

/// Seconds after the blow at which a felled boss lets go of the world. `orbit` holds him for a
/// third of a second, for longer if it was a crit, and alone the clock stops for a moment first.
/// So `BossDown` has three takes of everything, and `audio::hear_the_fallen` picks the one that
/// will leave with the body.
pub const LETS_GO: [f32; 3] = [ORBIT_HOLD[2], ORBIT_HOLD[2] + STANDSTILL, ORBIT_HOLD[2] * 1.5 + STANDSTILL];

/// Everything recorded for one row, family by family.
pub struct Takes {
    pub clips: Vec<Clip>,
    /// Where each family begins and ends.
    pub families: Vec<(usize, usize)>,
    /// The families are not kinds but keys: one for every way a score can be tuned.
    pub by_key: bool,
}

/// Have one row recorded: off the shelf if it is there, or else by its recipe, and if it rings in
/// key then once in every key there is a score in. (Never by playing it faster: a brass band a
/// fourth up is a brass band of mice.)
pub fn record(s: Sfx, keys: &[(f32, bool)]) -> Takes {
    let row = row(s);
    // (half a millisecond to begin in: a knife through a tape is a click)
    let finish = |t: Take| Clip::new(&t.cut_lows(34.0).trim().fade(0.0005, 0.0).loud(row.db));
    let (mut clips, mut families) = (Vec::new(), Vec::new());
    for name in shelf(s) {
        let from = clips.len();
        for i in 0..bank::bank().count(name) {
            let Some(t) = bank::bank().take(name, i) else { continue };
            if s == Sfx::BossDown {
                let hit = bank::bank().label(name, i).and_then(|l| l.hit_at).unwrap_or(0.0);
                clips.extend(LETS_GO.map(|gone| finish(stings::boss_down(&t, hit, gone))));
            } else {
                clips.push(finish(t));
            }
        }
        families.push((from, clips.len()));
    }
    if !families.is_empty() && families.iter().all(|(a, b)| b > a) {
        return Takes { clips, families, by_key: false };
    }
    (clips, families) = (Vec::new(), Vec::new());
    if row.tuned {
        for (key, minor) in keys {
            let from = clips.len();
            clips.extend((0..row.takes).map(|v| finish(transposed(*key, || make(s, v, *minor)))));
            families.push((from, clips.len()));
        }
    } else {
        // (what comes in kinds is numbered straight through, kind after kind: the recipe knows)
        for kind in 0..shelf(s).len().max(1) as u32 {
            let from = clips.len();
            clips.extend((0..row.takes).map(|v| finish(make(s, kind * row.takes + v, false))));
            families.push((from, clips.len()));
        }
    }
    Takes { clips, families, by_key: row.tuned }
}

rows! {
//  sound      [on the shelf]    takes  dB     stray  gap    crowd rank duck  room  hall  tuned  recipe
    // ---- the fight ----
    Hit        ["hit"]           6,     -28.5, 0.9,   0.045, 5,    1,   0.0,  0.30, 0.00, false, |v, _| hit(v);
    Crit       ["crit"]          5,     -17.0, 0.6,   0.060, 3,    6,   1.5,  0.45, 0.06, false, |v, _| crit(v);
    Hurt       ["hurt"]          8,     -15.0, 0.3,   0.120, 2,    9,   7.0,  0.05, 0.00, false, |v, _| hurt(v);
    Pot        ["pot"]           4,     -24.0, 0.8,   0.040, 3,    3,   0.0,  0.35, 0.02, false, |v, _| pot(v);
    BossRoar   ["roar_worm" "roar_jr" "roar_rover" "roar_judge" "roar_elite"]
                                 3,     -16.0, 0.4,   0.250, 2,    9,   5.0,  0.10, 0.22, false, |v, _| roar(v);
    Gavel      ["gavel"]         3,     -15.5, 0.3,   0.250, 1,    9,   5.0,  0.20, 0.30, false, |v, _| gavel(v);
    Slam       ["slam"]          3,     -15.0, 0.4,   0.080, 2,    7,   4.0,  0.25, 0.12, false, |v, _| slam(v);
    Comet      []                2,     -13.5, 0.2,   0.200, 2,    8,   5.0,  0.15, 0.22, false, |v, _| comet(v);
    Thorns     ["thorns"]        3,     -23.0, 0.7,   0.060, 2,    3,   0.0,  0.30, 0.00, false, |v, _| thorns(v);
    Spore      ["spore"]         3,     -26.0, 0.6,   0.080, 2,    3,   0.0,  0.20, 0.04, false, |v, _| spore(v);
    SporePop   ["sporepop"]      4,     -15.0, 0.7,   0.050, 3,    7,   0.0,  0.30, 0.05, false, |v, _| spore_pop(v);
    Whine      ["whine"]         3,     -21.0, 0.4,   0.300, 2,    8,   2.0,  0.05, 0.10, false, |v, _| whine(v);
    Chomp      ["chomp"]         3,     -17.0, 0.3,   0.100, 2,    8,   3.0,  0.35, 0.05, false, |v, _| chomp(v);
    Tag        ["tag"]           2,     -19.0, 0.0,   0.100, 2,    8,   2.0,  0.15, 0.03, false, |v, _| tag(v);
    Shield     ["shield"]        3,     -22.5, 0.6,   0.060, 2,    4,   0.0,  0.25, 0.03, false, |v, _| shield(v);
    Wheee      ["wheee"]         3,     -25.0, 1.4,   0.280, 3,    3,   0.0,  0.04, 0.16, false, |v, _| wheee(v);
    // ---- weapons with a voice of their own ----
    Pew        ["pew"]           4,     -33.0, 0.9,   0.050, 3,    1,   0.0,  0.20, 0.02, false, |v, _| pew(v);
    Rivet      ["rivet"]         4,     -32.0, 0.8,   0.050, 3,    1,   0.0,  0.25, 0.00, false, |v, _| rivet(v);
    Thwip      ["thwip"]         4,     -34.0, 1.2,   0.050, 3,    1,   0.0,  0.15, 0.00, false, |v, _| thwip(v);
    Twang      ["twang"]         3,     -31.0, 0.9,   0.080, 2,    2,   0.0,  0.20, 0.03, false, |v, _| twang(v);
    Drone      ["drone"]         4,     -36.0, 1.4,   0.060, 3,    1,   0.0,  0.15, 0.00, false, |v, _| drone(v);
    Zap        ["zap"]           4,     -31.0, 1.0,   0.050, 3,    1,   0.0,  0.25, 0.04, false, |v, _| zap(v);
    Rocket     ["rocket"]        3,     -30.0, 0.8,   0.080, 2,    2,   0.0,  0.20, 0.04, false, |v, _| rocket(v);
    Boom       ["boom"]          4,     -23.0, 0.9,   0.060, 3,    4,   0.0,  0.25, 0.10, false, |v, _| boom(v);
    Frost      ["frost"]         3,     -31.0, 0.6,   0.150, 2,    2,   0.0,  0.10, 0.08, false, |v, _| frost(v);
    Ping       ["ping"]          4,     -31.0, 1.2,   0.050, 3,    2,   0.0,  0.25, 0.06, false, |v, _| ping(v);
    Yoyo       ["yoyo"]          4,     -34.0, 1.0,   0.070, 2,    1,   0.0,  0.20, 0.00, false, |v, _| yoyo(v);
    Toll       []                2,     -20.0, 0.0,   0.200, 2,    5,   2.0,  0.05, 0.30, true,  |v, _| stings::toll(v).unwrap_or_else(|| toll(v));
    Whoopee    ["whoopee"]       5,     -20.0, 1.2,   0.080, 2,    5,   0.0,  0.45, 0.02, false, |v, _| whoopee(v);
    Splat      ["splat"]         4,     -23.0, 1.0,   0.050, 3,    3,   0.0,  0.30, 0.02, false, |v, _| splat(v);
    Discharge  ["discharge"]     3,     -19.0, 0.6,   0.080, 2,    5,   1.5,  0.20, 0.08, false, |v, _| discharge(v);
    // ---- what you earn ----
    Pickup     []                1,     -24.0, 0.0,   0.000, 8,    2,   0.0,  0.20, 0.07, true,  |_, _| gem(91.0);
    Coin       []                6,     -25.0, 0.0,   0.040, 3,    3,   0.0,  0.25, 0.05, true,  |v, _| stings::coin(v).unwrap_or_else(|| coin(v));
    LevelUp    []                4,     -18.0, 0.0,   0.200, 1,    8,   4.0,  0.10, 0.20, true,  |v, _| stings::level_up(v).unwrap_or_else(|| level_up(v));
    Boon       []                4,     -21.0, 0.0,   0.150, 2,    6,   2.0,  0.12, 0.14, true,  |v, _| stings::boon(v).unwrap_or_else(|| boon(v));
    Chest      []                3,     -20.0, 0.0,   0.200, 1,    7,   3.0,  0.35, 0.08, true,  |v, _| stings::chest(v).unwrap_or_else(|| chest(v));
    ChestPop   []                3,     -16.5, 0.0,   0.200, 1,    7,   2.0,  0.30, 0.18, true,  |v, _| stings::chest_pop(v).unwrap_or_else(|| chest_pop(v));
    Heal       []                4,     -22.5, 0.0,   0.100, 1,    5,   0.0,  0.10, 0.15, true,  |v, _| stings::heal(v).unwrap_or_else(|| heal(v));
    Evolve     []                1,     -14.0, 0.0,   0.400, 1,    9,   7.0,  0.10, 0.18, true,  |v, _| stings::evolve().unwrap_or_else(|| evolve(v));
    Shrine     []                2,     -19.0, 0.0,   0.200, 2,    6,   3.0,  0.05, 0.35, true,  |v, _| stings::shrine(v).unwrap_or_else(|| shrine(v));
    // ---- the suit, and what is printed on the inside of the visor ----
    Click      ["click"]         3,     -30.0, 0.4,   0.020, 3,    5,   0.0,  0.12, 0.00, false, |v, _| click(v);
    Hover      ["hover"]         4,     -37.0, 0.5,   0.030, 2,    5,   0.0,  0.08, 0.00, false, |v, _| hover(v);
    Deal       ["deal"]          4,     -31.0, 0.6,   0.030, 4,    5,   0.0,  0.18, 0.00, false, |v, _| deal(v);
    Pick       ["pick"]          3,     -25.0, 0.4,   0.060, 2,    6,   0.0,  0.25, 0.02, false, |v, _| pick(v);
    Deny       ["deny"]          3,     -25.0, 0.2,   0.120, 1,    6,   0.0,  0.18, 0.00, false, |v, _| deny(v);
    Tally      ["tally"]         4,     -35.0, 0.6,   0.028, 3,    5,   0.0,  0.12, 0.00, false, |v, _| tally(v);
    Stamp      ["stamp"]         3,     -21.0, 0.3,   0.120, 2,    6,   0.0,  0.30, 0.04, false, |v, _| stamp(v);
    Open       ["open"]          3,     -28.0, 0.4,   0.080, 1,    5,   0.0,  0.18, 0.00, false, |v, _| lid(v, true);
    Close      ["close"]         3,     -28.0, 0.4,   0.080, 1,    5,   0.0,  0.18, 0.00, false, |v, _| lid(v, false);
    RadioOn    ["radio_on"]      3,     -27.0, 0.3,   0.050, 1,    6,   0.0,  0.00, 0.00, false, |v, _| squelch(v, true);
    RadioOff   ["radio_off"]     3,     -28.0, 0.3,   0.050, 1,    6,   0.0,  0.00, 0.00, false, |v, _| squelch(v, false);
    Tank       ["tank"]          3,     -25.0, 0.3,   0.200, 1,    7,   0.0,  0.25, 0.05, false, |v, _| tank(v);
    // ---- getting about ----
    Teleport   ["teleport"]      1,     -18.0, 0.0,   0.200, 2,    8,   4.0,  0.10, 0.25, true,  |v, _| teleport(v);
    Slide      ["slide"]         3,     -28.0, 0.8,   0.080, 2,    2,   0.0,  0.15, 0.00, false, |v, _| slide(v);
    Bhop       ["bhop"]          3,     -31.0, 0.8,   0.040, 2,    2,   0.0,  0.20, 0.00, false, |v, _| bhop(v);
    Grind      ["grind"]         3,     -24.0, 0.7,   0.080, 2,    4,   0.0,  0.25, 0.05, false, |v, _| grind(v);
    Blink      ["blink"]         3,     -21.0, 0.5,   0.060, 2,    5,   0.0,  0.25, 0.08, false, |v, _| blink(v);
    Flashlight ["flashlight"]    2,     -28.0, 0.2,   0.060, 1,    5,   0.0,  0.20, 0.00, false, |v, _| flashlight(v);
    // ---- the sounds the game never had ----
    Kill       ["kill"]          8,     -21.0, 1.0,   0.022, 7,    3,   0.0,  0.38, 0.02, false, |v, _| kill(v);
    BigKill    ["bigkill"]       3,     -16.0, 0.5,   0.080, 2,    7,   3.0,  0.35, 0.12, false, |v, _| big_kill(v);
    Bonk       ["bonk"]          4,     -16.5, 0.5,   0.060, 2,    6,   0.0,  0.45, 0.02, false, |v, _| bonk(300.0, v);
    Step       ["step_moon" "step_mars" "step_dark"]
                                 6,     -39.0, 1.0,   0.090, 2,    0,   0.0,  0.10, 0.00, false, |v, _| step(v);
    Jump       ["jump"]          3,     -31.0, 0.7,   0.060, 1,    2,   0.0,  0.20, 0.00, false, |v, _| jump(v);
    Land       ["land"]          4,     -28.0, 0.7,   0.080, 2,    2,   0.0,  0.20, 0.00, false, |v, _| land(v);
    StaticRise ["staticrise"]    1,     -14.0, 0.0,   1.000, 1,    10,  9.0,  0.00, 0.30, false, |v, _| static_rise(v);
    BossArrive ["arrive_worm" "arrive_judge"]
                                 1,     -14.0, 0.0,   0.500, 1,    10,  8.0,  0.05, 0.30, true,  |v, _| boss_arrive(v);
    BossDown   ["down_worm" "down_judge"]
                                 1,     -14.0, 0.0,   0.500, 1,    10,  8.0,  0.10, 0.28, true,  |v, _| boss_down(v);
    Rewind     ["rewind"]        1,     -17.0, 0.0,   0.500, 1,    9,   6.0,  0.05, 0.15, false, |v, _| rewind(v);
    Whoosh     ["whoosh"]        3,     -30.0, 0.8,   0.080, 2,    2,   0.0,  0.10, 0.02, false, |v, _| whoosh(v);
    Twinkle    []                3,     -37.0, 0.0,   0.300, 2,    0,   0.0,  0.00, 0.50, true,  |v, _| stings::twinkle(v).unwrap_or_else(|| twinkle(v));
    // ---- the new neighbours (nobody has recorded these yet: `sfx/neighbours.rs`) ----
    Nest       ["nest"]          4,     -18.0, 0.5,   0.060, 3,    7,   0.0,  0.35, 0.04, false, |v, _| neighbours::nest(v);
    Beep       ["beep"]          2,     -21.0, 0.0,   0.120, 3,    7,   0.0,  0.06, 0.24, false, |v, _| neighbours::beep(v);
    Sonar      ["sonar"]         2,     -26.0, 0.0,   0.150, 3,    7,   0.0,  0.05, 0.16, false, |v, _| neighbours::sonar(v);
    Choke      ["choke"]         2,     -18.0, 0.4,   0.200, 2,    7,   0.0,  0.25, 0.06, false, |v, _| neighbours::choke(v);
    Bag        ["bag"]           2,     -15.0, 0.4,   0.200, 2,    8,   3.0,  0.30, 0.10, false, |v, _| neighbours::bag(v);
    Shush      ["shush"]         3,     -20.0, 0.3,   0.400, 1,    8,   2.0,  0.05, 0.30, false, |v, _| neighbours::shush(v);
    Sweets     ["sweets"]        4,     -24.0, 0.8,   0.070, 3,    4,   0.0,  0.30, 0.00, false, |v, _| neighbours::sweets(v);
    Giggle     ["giggle"]        3,     -21.0, 0.6,   0.300, 1,    7,   0.0,  0.05, 0.28, false, |v, _| neighbours::giggle(v);
    // ---- Milo, who has no words ----
    Hup        ["m_hup"]         1,     -30.0, 0.5,   0.300, 1,    4,   0.0,  0.10, 0.00, false, |_, _| nobody();
    Oof        ["m_oof"]         1,     -25.0, 0.4,   0.300, 1,    6,   0.0,  0.10, 0.00, false, |_, _| nobody();
    Whoa       ["m_whoa"]        1,     -26.0, 0.4,   0.300, 1,    5,   0.0,  0.10, 0.03, false, |_, _| nobody();
    Laugh      ["m_laugh"]       1,     -26.0, 0.2,   0.300, 1,    5,   0.0,  0.10, 0.00, false, |_, _| nobody();
    Gasp       ["m_gasp"]        1,     -26.0, 0.3,   0.300, 1,    6,   0.0,  0.10, 0.00, false, |_, _| nobody();
    Sigh       ["m_sigh"]        1,     -28.0, 0.2,   0.300, 1,    5,   0.0,  0.10, 0.00, false, |_, _| nobody();
    Shiver     ["m_shiver"]      1,     -28.0, 0.2,   0.300, 1,    5,   0.0,  0.10, 0.00, false, |_, _| nobody();
    Yelp       ["m_yelp"]        1,     -24.0, 0.4,   0.300, 1,    7,   0.0,  0.10, 0.00, false, |_, _| nobody();
    // ---- the sky does something (`sfx/sky.rs`) ----
    Starfall   []                3,     -25.0, 0.8,   0.080, 3,    5,   0.0,  0.10, 0.15, false, |v, _| sky::starfall(v);
    Starhit    []                2,     -17.0, 0.0,   0.080, 3,    7,   1.5,  0.20, 0.25, true,  |v, _| sky::starhit(v);
    Umbra      []                1,     -16.0, 0.0,   1.000, 1,    10,  9.0,  0.00, 0.35, true,  |v, _| sky::umbra(v);
    Diamond    []                1,     -16.0, 0.0,   1.000, 1,    10,  9.0,  0.00, 0.35, true,  |v, _| sky::diamond(v);
    Unfold     []                1,     -18.0, 0.0,   1.000, 1,    9,   5.0,  0.10, 0.30, true,  |v, _| sky::unfold(v);
    OneFinger  []                1,     -18.0, 0.0,   1.000, 1,    10,  9.0,  0.10, 0.10, true,  |_, m| sky::one_finger(m);
    LetGo      []                1,     -19.0, 0.0,   1.000, 1,    9,   4.0,  0.10, 0.35, true,  |v, _| sky::let_go(v);
    // ---- the score's own words, with the face the world has ----
    Complete   []                1,     -15.0, 0.0,   1.000, 1,    10,  9.0,  0.05, 0.25, true,  |_, m| stings::complete(m).unwrap_or_else(|| complete(m.into()));
    Death      []                1,     -18.0, 0.0,   1.000, 1,    10,  9.0,  0.05, 0.45, true,  |_, m| stings::death(m).unwrap_or_else(|| death(m.into()));
    // ---- the bosses (P13, P20). Nobody has recorded these yet: made up out of what there is ----
    PhoneRing  []                1,     -17.5, 0.0,   0.100, 2,    8,   3.0,  0.25, 0.22, false, |v, _| noise::phone(v);
    PickUp     []                2,     -20.0, 0.2,   0.200, 1,    8,   3.0,  0.10, 0.04, false, |v, _| noise::pick_up(v);
    Tread      []                3,     -14.5, 0.5,   0.200, 2,    8,   3.0,  0.10, 0.26, false, |v, _| noise::tread(v);
    Heart      []                1,     -14.0, 0.0,   0.200, 1,    9,   4.0,  0.00, 0.10, false, |v, _| noise::heart(v);
    Comb       []                1,     -19.0, 0.0,   0.060, 4,    8,   1.5,  0.08, 0.34, true,  |v, _| noise::comb(v);
    Aah        []                1,     -21.0, 0.0,   0.050, 5,    6,   0.0,  0.20, 0.20, true,  |v, _| noise::aah(v);
    Rip        []                1,     -16.0, 0.3,   0.300, 1,    9,   5.0,  0.10, 0.24, false, |v, _| noise::rip(v);
    Sob        []                3,     -21.5, 0.5,   0.300, 1,    7,   1.0,  0.30, 0.10, false, |v, _| noise::sob(v);
    // ---- the door (P33): in no key but its own, on every world (`door/bell.rs`) ----
    Doorbell   []                1,     -13.0, 0.0,   0.500, 1,    10,  12.0, 0.03, 0.06, false, |v, _| doorbell::here(v);
    BellAfar   []                1,     -15.5, 0.0,   0.500, 1,    10,  12.0, 0.00, 0.06, false, |v, _| doorbell::afar(v);
    BellPush   []                3,     -29.0, 0.2,   0.080, 2,    5,   0.0,  0.10, 0.00, false, |v, _| doorbell::push(v);
    Ajar       []                1,     -16.0, 0.0,   0.500, 1,    9,   4.0,  0.05, 0.12, false, |v, _| doorbell::ajar(v);
    DoorShut   []                1,     -16.0, 0.0,   0.500, 1,    9,   3.0,  0.10, 0.10, false, |v, _| doorbell::shut(v);
    // ---- BRRRR-9 (P17). Nobody has recorded these yet: `sfx/rink.rs` ----
    Stride     []                3,     -34.0, 0.5,   0.100, 3,    2,   0.0,  0.05, 0.10, false, |v, _| rink::stride(v);
    SkateStop  []                3,     -24.0, 0.4,   0.250, 2,    5,   0.0,  0.10, 0.14, false, |v, _| rink::stop(v);
    RingShut   []                2,     -17.0, 0.0,   0.300, 2,    9,   6.0,  0.00, 0.30, false, |v, _| rink::ring_shut(v);
    IceGoes    []                3,     -13.5, 0.4,   0.200, 2,    9,   4.0,  0.10, 0.34, false, |v, _| rink::ice_goes(v);
    Fountain   []                2,     -17.0, 0.3,   0.400, 2,    8,   2.0,  0.00, 0.40, false, |v, _| rink::fountain(v);
    Dunk       []                3,     -17.0, 0.3,   0.200, 2,    8,   1.0,  0.15, 0.10, false, |v, _| rink::dunk(v);
    Hug        []                4,     -25.0, 1.0,   0.070, 3,    6,   0.0,  0.15, 0.05, false, |v, _| rink::hug(v);
    Freeze     []                4,     -25.0, 1.5,   0.050, 4,    5,   0.0,  0.05, 0.25, false, |v, _| rink::freeze(v);
    Shatter    []                5,     -20.0, 1.2,   0.050, 4,    6,   0.0,  0.10, 0.22, false, |v, _| rink::shatter(v);
    AuroraFalls []                1,     -19.0, 0.0,   1.000, 1,    9,   5.0,  0.00, 0.45, false, |v, _| rink::aurora(v);
    LightsOut  []                1,     -17.0, 0.0,   1.000, 1,    10,   8.0,  0.05, 0.30, false, |v, _| rink::lights_out(v);
    Opens      []                1,     -14.0, 0.0,   1.000, 1,    10,   8.0,  0.00, 0.40, false, |v, _| rink::opens(v);
    Turns      []                3,     -19.0, 0.5,   0.400, 1,    9,   3.0,  0.00, 0.45, false, |v, _| rink::turns(v);
    Horn       []                2,     -13.0, 0.0,   0.300, 1,    10,   9.0,  0.05, 0.50, false, |v, _| rink::horn(v);
    BoardTick  []                2,     -24.0, 0.0,   0.200, 1,    8,   0.0,  0.05, 0.40, false, |v, _| rink::tick(v);
    Vend       []                3,     -19.0, 0.3,   0.150, 2,    7,   1.0,  0.15, 0.14, false, |v, _| rink::vend(v);
    Caught     []                4,     -24.0, 0.8,   0.050, 3,    6,   0.0,  0.15, 0.05, false, |v, _| rink::caught(v);
    SnowHead   []                3,     -16.0, 0.4,   0.150, 2,    8,   2.0,  0.10, 0.20, false, |v, _| rink::snowhead(v);
}

/// Whether it is somebody's voice, and so belongs to the slider for voices.
pub fn spoken(s: Sfx) -> bool {
    use Sfx::*;
    matches!(s, Hup | Oof | Whoa | Laugh | Gasp | Sigh | Shiver | Yelp | RadioOn | RadioOff)
}

/// Nobody has learnt to do Milo with arithmetic.
fn nobody() -> Take {
    Take::new(0.01)
}

// ---------------------------------------------------------------------------------------------
// Building blocks
// ---------------------------------------------------------------------------------------------

/// Noise through one sweeping band: the air around everything.
fn puff(secs: f32, seed: u32, band: impl Fn(f32) -> (f32, f32), env: impl Fn(f32) -> f32) -> Vec<f32> {
    let (mut rng, mut f) = (Rand::new(seed), Svf::default());
    sound(secs, |t| {
        let (fc, q) = band(t);
        f.run(rng.noise(), fc, q).bp * env(t)
    })
}

/// Noise with everything above a sweeping cutoff taken away: thumps, dust, surf.
fn rumble(secs: f32, seed: u32, cut: impl Fn(f32) -> f32, env: impl Fn(f32) -> f32) -> Vec<f32> {
    let (mut rng, mut f) = (Rand::new(seed), Svf::default());
    sound(secs, |t| f.run(rng.noise(), cut(t), 0.7).lp * env(t))
}

/// A sine that slides: pops, boings, bubbles, the weight under a blow.
fn slither(secs: f32, f: impl Fn(f32) -> f32, env: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut o = Osc::default();
    sound(secs, |t| o.sine(f(t)) * env(t))
}

/// Up in `a` seconds, then dying with `t60`.
fn thud(t: f32, a: f32, t60: f32) -> f32 {
    ramp(t, a) * fall((t - a).max(0.0), t60)
}

/// The weight of a blow: a low sine falling from `hi` to `lo`, driven hard enough that its
/// harmonics still say "heavy" through a laptop that has never heard of 50 Hz.
fn weight(secs: f32, hi: f32, lo: f32, speed: f32, t60: f32) -> Vec<f32> {
    let mut x = slither(secs, |t| lo + (hi - lo) * (-t / speed).exp(), |t| thud(t, 0.0015, t60));
    x.iter_mut().for_each(|x| *x = warm(*x * 2.2 + 0.18 * *x * x.abs()) * 0.8);
    x
}

/// A hollow thing: the cavity rings and hardly anything else does. Temple blocks, coconuts,
/// an empty helmet.
const HOLLOW: [Mode; 6] = [
    Mode(1.0, 1.0, 0.150),
    Mode(1.52, 0.22, 0.085),
    Mode(2.41, 0.62, 0.100),
    Mode(3.63, 0.38, 0.066),
    Mode(5.05, 0.22, 0.044),
    Mode(7.4, 0.12, 0.026),
];
/// A small dense block: brighter, and gone almost before it starts.
const BLOCK: [Mode; 4] = [Mode(1.0, 1.0, 0.052), Mode(2.57, 0.34, 0.034), Mode(4.21, 0.12, 0.022), Mode(6.3, 0.05, 0.014)];
/// A frying pan. Close pairs, because no pan is quite round, and the two halves beat.
const PAN: [Mode; 9] = [
    Mode(1.0, 0.55, 0.62),
    Mode(1.006, 0.45, 0.58),
    Mode(1.53, 0.60, 0.50),
    Mode(2.18, 0.70, 0.44),
    Mode(2.191, 0.40, 0.42),
    Mode(2.93, 0.45, 0.34),
    Mode(3.71, 0.35, 0.27),
    Mode(4.63, 0.22, 0.20),
    Mode(6.05, 0.14, 0.13),
];
/// Bottles, plates, pots: thin and brittle.
const GLAZE: [Mode; 6] =
    [Mode(1.0, 1.0, 0.085), Mode(1.41, 0.7, 0.070), Mode(2.09, 0.8, 0.060), Mode(2.74, 0.5, 0.045), Mode(3.9, 0.4, 0.035), Mode(5.3, 0.25, 0.025)];
/// One tooth of a music box: a bar clamped at one end, so its overtones are absurdly far away
/// and gone at once, and what is left is nearly a pure tone.
const TOOTH: [Mode; 4] = [Mode(1.0, 1.0, 1.0), Mode(2.0, 0.10, 0.5), Mode(6.27, 0.16, 0.10), Mode(17.5, 0.05, 0.02)];

fn with_t60<const N: usize>(modes: [Mode; N], k: f32) -> [Mode; N] {
    modes.map(|m| Mode(m.0, m.1, m.2 * k))
}

/// One tooth of the music box, for effects that ring in key.
fn tooth(note: f32, secs: f32) -> Vec<f32> {
    let f = hz(note);
    let t60 = secs * (880.0 / f).powf(0.35);
    Strike { f, modes: &with_t60(TOOTH, t60), mallet: 0.12, drop: 0.0, drop_ms: 1.0 }.ring(secs)
}

// ---------------------------------------------------------------------------------------------
// THE BONK, and its family
// ---------------------------------------------------------------------------------------------

/// A hollow, woody, slightly silly knock with real weight. The pitch starts a good deal too
/// high and falls into place inside a few hundredths of a second: that fall is the "b" of the
/// word, the cavity is the "o", and the small room shuts on it for the "nk".
pub fn bonk(f: f32, v: u32) -> Take {
    let mut r = Rand::new(0xB0 + v);
    let f = f * r.range(0.95, 1.06);
    let mut t = Take::new(0.42);
    // the thing it is made of
    let knock = Strike { f, modes: &HOLLOW, mallet: 0.30, drop: r.range(0.55, 0.72), drop_ms: 13.0 }.ring(0.40);
    t.add(&knock, 0.0, 1.0, 0.0);
    // it wobbles a little afterwards, the way a head does
    let phase = r.unit();
    let daze = slither(0.30, |t| f * (1.0 + 0.06 * ((t * 19.0 + phase) * std::f32::consts::TAU).sin()), |t| 0.16 * ramp(t, 0.03) * fall(t, 0.27));
    t.add(&daze, 0.012, 1.0, 0.0);
    // the "o": air slapped about inside, one vowel wide
    let (mut breath, mut throat) = (Rand::new(11 + v), Throat::default());
    let o = sound(0.12, |t| throat.say(breath.noise(), &AH, &OO, ramp(t, 0.07)) * thud(t, 0.0015, 0.085));
    t.add(&o, 0.0, 1.6, 0.0);
    // the contact itself, two milliseconds of it
    t.add(&puff(0.02, 21 + v, |_| (2700.0, 0.9), |t| thud(t, 0.0004, 0.011)), 0.0, 0.9, 0.0);
    // and the weight, which is felt rather than heard
    t.add(&weight(0.22, f * 0.80, f * 0.26, 0.020, 0.15), 0.0, 0.55, 0.0);
    t.each(|_, l, r| (warm(l * 1.2), warm(r * 1.2)))
}

/// A blow that lands. There are hundreds, so it is a polite one: a dry little tock, something
/// soft giving way under it, and the dust.
fn hit(v: u32) -> Take {
    let mut r = Rand::new(100 + v);
    let f = [810.0, 930.0, 865.0, 1010.0, 770.0, 960.0][v as usize % 6] * r.range(0.97, 1.03);
    let mut t = Take::new(0.12);
    let tock = Strike { f, modes: &BLOCK, mallet: 0.50, drop: 0.26, drop_ms: 6.0 }.ring(0.10);
    t.add(&tock, 0.0, 1.0, 0.0);
    t.add(&weight(0.07, f * 0.48, f * 0.24, 0.010, 0.042), 0.0, 0.22, 0.0);
    let dust = r.range(2600.0, 3600.0);
    t.add(&puff(0.07, 110 + v, |t| (dust * fall(t, 0.22), 0.8), |t| thud(t, 0.005, 0.050)), 0.004, 0.42, 0.0);
    t
}

/// Something comes apart. The same wood, a fourth or so below a swing's, then a bubble
/// bursting upward out of it, then the puff it leaves, which is nearly all air. Rising is what
/// makes it a pleasure: everything that hurts you falls.
fn kill(v: u32) -> Take {
    let mut r = Rand::new(200 + v);
    let f = [392.0, 440.0, 349.0, 466.0, 415.0, 330.0, 494.0, 370.0][v as usize % 8] * r.range(0.97, 1.03);
    let mut t = Take::new(0.34);
    let knock = Strike { f, modes: &with_t60(HOLLOW, 0.62), mallet: 0.30, drop: 0.45, drop_ms: 10.0 }.ring(0.20);
    t.add(&knock, 0.0, 1.0, 0.0);
    t.add(&puff(0.014, 210 + v, |_| (3000.0, 0.9), |t| thud(t, 0.0004, 0.008)), 0.0, 0.5, 0.0);
    // the bubble
    let top = r.range(2.3, 2.9);
    let low = f * 0.80;
    let pop = slither(0.078, |t| low * (1.0 + (top - 1.0) * (t / 0.058).min(1.2).powf(1.7)), |t| ramp(t, 0.012) * (1.0 - ramp(t - 0.046, 0.028)));
    t.add(&pop, 0.030, 0.66, 0.0);
    // the puff, one half of it in each ear
    let breath = r.range(3400.0, 4600.0);
    for (i, pan) in [(0u32, -0.6), (1, 0.6)] {
        t.add(&puff(0.24, 220 + v * 2 + i, |t| (breath * fall(t, 0.55), 0.7), |t| thud(t, 0.012, 0.19)), 0.080, 0.62, pan);
    }
    t.add(&weight(0.12, 210.0, 88.0, 0.015, 0.085), 0.0, 0.55, 0.0);
    t
}

/// Something small on its way to space, for nobody who has a throat to do it with: a slide
/// whistle, going away.
fn wheee(v: u32) -> Take {
    let mut r = Rand::new(250 + v);
    let (top, secs) = (r.range(1100.0, 1700.0), r.range(0.7, 1.1));
    Take::mono(slither(secs, |t| top * (1.0 - 0.62 * t / secs) * (1.0 + 0.03 * (t * 41.0).sin()), |t| 0.5 * ramp(t, 0.03) * (1.0 - ramp(t, secs)).powi(2)))
}

/// A small turtle, a pane of glass, and a very long way away.
fn tank(v: u32) -> Take {
    let mut t = Take::new(0.3);
    let glass = [Mode(1.0, 1.0, 0.085), Mode(1.83, 0.4, 0.05), Mode(3.1, 0.2, 0.03)];
    t.add(&Strike { f: [520.0, 490.0, 545.0][v as usize % 3], modes: &glass, mallet: 0.7, drop: 0.08, drop_ms: 9.0 }.ring(0.25), 0.0, 1.0, 0.0);
    t.add(&weight(0.12, 200.0, 120.0, 0.02, 0.09), 0.0, 0.4, 0.0);
    t
}

/// The big one. A bonk an octave down that lands like a dropped safe, and somewhere behind it
/// somebody has hit it with the frying pan.
fn crit(v: u32) -> Take {
    let mut r = Rand::new(300 + v);
    let f = r.range(150.0, 172.0);
    let mut t = Take::new(1.05);
    let knock = Strike { f, modes: &with_t60(HOLLOW, 1.6), mallet: 0.32, drop: 0.95, drop_ms: 16.0 }.ring(0.5);
    t.add(&knock, 0.0, 0.9, 0.0);
    t.add(&bonk(f * 2.02, v).l, 0.001, 0.85, 0.0);
    // the pan: two hands' width across, one ear each
    let pan = r.range(900.0, 1100.0);
    for (k, late, at) in [(1.0f32, 0.002f32, -0.5f32), (1.0035, 0.004, 0.5)] {
        let ring = Strike { f: pan * k, modes: &with_t60(PAN, 1.9), mallet: 0.07, drop: 0.018, drop_ms: 30.0 }.ring(1.0);
        t.add(&ring, late, 0.28, at);
    }
    t.add(&puff(0.05, 330 + v, |_| (3400.0, 0.7), |t| thud(t, 0.0004, 0.020)), 0.0, 0.9, 0.0);
    t.add(&weight(0.42, 170.0, 47.0, 0.030, 0.32), 0.0, 0.70, 0.0);
    t.each(|_, l, r| (warm(l * 1.3), warm(r * 1.3)))
}

/// Takes of `Hurt` with the suit's alarm in them. The other half are only the blow, for when
/// the alarm has just been heard (`Mixer::cue`).
pub const HURT_NEWS: usize = 4;

/// Heard from inside the helmet: a blow with no top to it, the glass humming, and one dull
/// double pulse of the suit's alarm, a tritone apart, already half swallowed.
fn hurt(v: u32) -> Take {
    let mut r = Rand::new(400 + v);
    let mut t = Take::new(0.62);
    t.add(&weight(0.50, 165.0, 46.0 + 3.0 * r.unit(), 0.030, 0.40), 0.0, 0.85, 0.0);
    // his ribs, which is as much of it as a laptop will ever say
    t.add(&weight(0.20, 460.0, 200.0, 0.018, 0.14), 0.0, 0.85, 0.0);
    t.add(&rumble(0.30, 410 + v, |t| 640.0 * fall(t, 0.35) + 110.0, |t| thud(t, 0.002, 0.17)), 0.0, 2.1, 0.0);
    // the visor takes it: a bowl of thick glass with your head in it
    let glass = Strike { f: r.range(215.0, 240.0), modes: &[Mode(1.0, 1.0, 0.24), Mode(1.52, 0.7, 0.18), Mode(2.3, 0.35, 0.12)], mallet: 1.2, drop: 0.12, drop_ms: 20.0 }.ring(0.4);
    t.add(&glass, 0.002, 0.62, 0.0);
    if (v as usize) < HURT_NEWS {
        // the alarm sits behind a hand's breadth of padding: two poles at 620 Hz
        let (mut a, mut b, mut lid) = (Osc::default(), Osc::at(0.3), Svf::default());
        let alarm = sound(0.46, |t| {
            let on = (ramp(t, 0.012) * (1.0 - ramp(t - 0.085, 0.03))).max(0.8 * ramp(t - 0.150, 0.012) * (1.0 - ramp(t - 0.215, 0.11)));
            let x = a.pulse(233.1, 0.42) + b.pulse(329.6, 0.42);
            lid.run(x, 620.0, 0.9).lp * on
        });
        t.add(&alarm, 0.065, 0.20, 0.0);
    }
    t.each(|_, l, r| (warm(l * 1.2), warm(r * 1.2)))
}

/// An elite, a miniboss: the crit's weight, the kill's pop, and a coin-bright rattle as
/// whatever it was carrying comes loose.
fn big_kill(v: u32) -> Take {
    let mut r = Rand::new(500 + v);
    let mut t = Take::new(1.1);
    t.lay(&bonk(r.range(178.0, 205.0), v), 0.0, 1.25);
    t.add(&weight(0.6, 150.0, 36.0, 0.045, 0.50), 0.0, 1.0, 0.0);
    t.add(&rumble(0.5, 510 + v, |t| 2400.0 * fall(t, 0.5) + 160.0, |t| thud(t, 0.004, 0.40)), 0.006, 0.8, 0.0);
    let pop = slither(0.16, |t| 210.0 * (1.0 + 5.2 * (t / 0.13).powf(1.8)), |t| ramp(t, 0.02) * (1.0 - ramp(t - 0.10, 0.05)));
    t.add(&pop, 0.07, 0.42, 0.0);
    for i in 0..9 {
        let f = r.range(1700.0, 4600.0);
        let bit = Strike { f, modes: &GLAZE, mallet: 0.12, drop: 0.0, drop_ms: 1.0 }.ring(0.16);
        t.add(&bit, 0.15 + 0.045 * i as f32 + r.range(0.0, 0.035), r.range(0.10, 0.24), r.range(-0.8, 0.8));
    }
    t.each(|_, l, r| (warm(l * 1.25), warm(r * 1.25)))
}

// ---------------------------------------------------------------------------------------------
// Other things that break
// ---------------------------------------------------------------------------------------------

/// A pot: one crack, then the pieces find the floor in their own time.
fn pot(v: u32) -> Take {
    let mut r = Rand::new(600 + v);
    let mut t = Take::new(0.55);
    let belly = r.range(410.0, 520.0);
    t.add(&Strike { f: belly, modes: &GLAZE, mallet: 0.25, drop: 0.15, drop_ms: 8.0 }.ring(0.2), 0.0, 0.9, 0.0);
    t.add(&puff(0.05, 610 + v, |_| (3800.0, 0.7), |t| thud(t, 0.0004, 0.030)), 0.0, 0.8, 0.0);
    let mut at = 0.012;
    for i in 0..11 {
        let f = r.range(1300.0, 4800.0);
        let shard = Strike { f, modes: &GLAZE, mallet: 0.10, drop: 0.0, drop_ms: 1.0 }.ring(0.14);
        t.add(&shard, at, r.range(0.45, 1.1) * (1.0 - i as f32 * 0.065), r.range(-0.7, 0.7));
        at += r.range(0.008, 0.055);
    }
    t.add(&rumble(0.2, 620 + v, |_| 900.0, |t| thud(t, 0.01, 0.14)), 0.03, 0.35, 0.0);
    t
}

/// The ground takes it. A crack, a floor-shaking drop, and gravel coming down around it.
fn slam(v: u32) -> Take {
    let mut r = Rand::new(700 + v);
    let mut t = Take::new(1.0);
    t.add(&weight(0.75, 135.0, 38.0, 0.055, 0.55), 0.0, 0.62, 0.0);
    // the crust breaking: the half of it that a small speaker can say
    t.add(&weight(0.24, 460.0, 140.0, 0.016, 0.15), 0.0, 0.85, 0.0);
    t.add(&puff(0.07, 710 + v, |_| (1700.0, 0.6), |t| thud(t, 0.0006, 0.04)), 0.0, 1.3, 0.0);
    t.add(&rumble(0.7, 720 + v, |t| 1900.0 * fall(t, 0.50) + 270.0, |t| thud(t, 0.006, 0.45)), 0.0, 1.0, -0.3);
    t.add(&rumble(0.7, 740 + v, |t| 1600.0 * fall(t, 0.55) + 230.0, |t| thud(t, 0.010, 0.48)), 0.004, 1.0, 0.3);
    for _ in 0..12 {
        let f = r.range(500.0, 1500.0);
        let stone = Strike { f, modes: &BLOCK, mallet: 0.3, drop: 0.1, drop_ms: 4.0 }.ring(0.07);
        t.add(&stone, r.range(0.12, 0.62), r.range(0.05, 0.16), r.range(-0.9, 0.9));
    }
    t.each(|_, l, r| (warm(l * 1.3), warm(r * 1.3)))
}

/// The comet is already here by the time anybody writes this message, so it starts with the
/// sky splitting and only then tells you it had been whistling.
fn comet(v: u32) -> Take {
    // (it is already here when the combo is cashed in: of the journey only the last moment)
    if let Some(t) = bank::moment("comet", v, 0.16) {
        return t;
    }
    let mut r = Rand::new(800 + v);
    let mut t = Take::new(1.9);
    t.add(&weight(1.2, 200.0, 36.0, 0.11, 0.95), 0.0, 0.85, 0.0);
    t.add(&puff(0.10, 811, |_| (2400.0, 0.5), |t| thud(t, 0.0008, 0.06)), 0.0, 1.1, 0.0);
    for (i, pan) in [(0u32, -0.6), (1, 0.6)] {
        t.add(&rumble(1.7, 820 + v * 7 + i, |t| 5200.0 * fall(t, 0.8) + 130.0, |t| thud(t, 0.004, 1.15)), 0.0, 0.85, pan);
    }
    // stardust: a shower of teeth from the music box, falling a fourth at a time
    let falls = [96.0, 91.0, 88.0, 86.0, 84.0, 81.0, 79.0, 76.0, 74.0, 72.0, 69.0, 67.0];
    for (i, n) in falls.iter().enumerate() {
        t.add(&tooth(*n, 0.5), 0.16 + 0.055 * i as f32 + r.range(0.0, 0.018), 0.15 * (1.0 - i as f32 * 0.045), r.range(-0.8, 0.8));
    }
    t.each(|_, l, r| (warm(l * 1.3), warm(r * 1.3)))
}

/// Walking into something sharp: three little blades, one after another.
fn thorns(v: u32) -> Take {
    let mut r = Rand::new(900 + v);
    let mut t = Take::new(0.24);
    for i in 0..3 {
        let f = r.range(1500.0, 2700.0);
        let spike = Pluck { f, t60: 0.11, bright: 0.95, pick: 0.08, hard: 12_000.0, twang: 1.2, seed: 910 + v * 3 + i }.play(0.14);
        t.add(&spike, 0.021 * i as f32 + r.range(0.0, 0.005), 0.9, [-0.4, 0.4, 0.0][i as usize]);
    }
    t.add(&puff(0.06, 930 + v, |t| (5200.0 - 30_000.0 * t, 1.4), |t| thud(t, 0.001, 0.035)), 0.0, 0.7, 0.0);
    t.add(&weight(0.09, 260.0, 130.0, 0.012, 0.05), 0.0, 0.22, 0.0);
    t
}

/// A mushroom takes a breath: something fat is swelling, and this is your warning.
fn spore(v: u32) -> Take {
    let mut r = Rand::new(1000 + v);
    let mut t = Take::new(0.6);
    let f = r.range(380.0, 470.0);
    t.add(&puff(0.55, 1010 + v, |t| (f + 1500.0 * t, 1.3), |t| ramp(t, 0.30) * (1.0 - ramp(t - 0.42, 0.12))), 0.0, 2.4, 0.0);
    let gulp = slither(0.5, |t| f * 0.36 * (1.0 + 0.9 * t), |t| ramp(t, 0.25) * (1.0 - ramp(t - 0.38, 0.11)));
    t.add(&gulp, 0.0, 0.55, 0.0);
    // rubber skin, creaking tighter
    let mut o = Osc::default();
    let mut lid = Svf::default();
    let squeak = sound(0.5, |t| lid.run(o.pulse(70.0 + 190.0 * t, 0.12), 900.0 + 900.0 * t, 5.0).bp * ramp(t, 0.3) * (1.0 - ramp(t - 0.40, 0.08)));
    t.add(&squeak, 0.0, 0.12, 0.0);
    t
}

/// And there it goes: a wet round pop, a few bubbles after it, a sigh of dust.
fn spore_pop(v: u32) -> Take {
    let mut r = Rand::new(1100 + v);
    let mut t = Take::new(0.55);
    let f = r.range(210.0, 270.0);
    t.add(&slither(0.09, |t| f * (1.0 + 3.4 * (t / 0.07).powf(1.5)), |t| thud(t, 0.002, 0.10) * (1.0 - ramp(t - 0.06, 0.03))), 0.0, 1.0, 0.0);
    t.add(&weight(0.18, 180.0, 60.0, 0.02, 0.14), 0.0, 0.8, 0.0);
    t.add(&puff(0.45, 1110 + v, |t| (1500.0 * fall(t, 0.6) + 260.0, 0.8), |t| thud(t, 0.004, 0.36)), 0.004, 0.75, 0.0);
    for i in 0..4 {
        let g = r.range(420.0, 980.0);
        let blip = slither(0.04, |t| g * (1.0 + 22.0 * t), |t| ramp(t, 0.004) * (1.0 - ramp(t - 0.02, 0.018)));
        t.add(&blip, 0.09 + 0.05 * i as f32 + r.range(0.0, 0.03), r.range(0.15, 0.32), r.range(-0.6, 0.6));
    }
    t
}

// ---------------------------------------------------------------------------------------------
// Things with teeth
// ---------------------------------------------------------------------------------------------

/// How small an animal is next to a garage, and how often in a second its cords slap shut.
#[derive(Clone, Copy)]
struct Beast(f32, f32);
const GARAGE: Beast = Beast(1.0, 27.0);

/// A throat the size of a garage. The growl is the vocal cords slapping shut thirty times a
/// second; the vowel opens and closes over it, which is what makes it an animal and not an
/// engine.
fn growl(Beast(small, flaps): Beast, secs: f32, seed: u32, pitch: impl Fn(f32) -> f32, mouth: impl Fn(f32) -> f32, env: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut r = Rand::new(seed);
    let (mut a, mut b, mut flap) = (Osc::at(r.unit()), Osc::at(r.unit()), Osc::at(r.unit()));
    let (mut throat, mut chest, mut wander) = (Throat::default(), Svf::default(), Pole::default());
    let wide: Vowel = AH.map(|(f, q, g)| (f * 0.82 * small, q * 0.6, g * if f > 1000.0 { 1.5 } else { 1.0 }));
    let shut: Vowel = OO.map(|(f, q, g)| (f * 0.80 * small, q * 0.6, g * if f > 600.0 { 1.4 } else { 1.0 }));
    sound(secs, |t| {
        let w = wander.lp(r.noise(), 24.0) * 9.0;
        let f = pitch(t) * (1.0 + 0.10 * w);
        let slap = 0.5 + 0.5 * flap.sine(flaps + 5.0 * w);
        let cords = a.saw(f) + 0.8 * b.pulse(f * 0.502, 0.35);
        let air = r.noise() * 0.35;
        let x = (cords + air) * (0.25 + 0.75 * slap * slap);
        // mostly mouth: the chest is for people with subwoofers, the vowel is for everybody
        let y = throat.say(x, &shut, &wide, mouth(t).clamp(0.0, 1.0)) + 0.22 * chest.run(x, f * 1.9, 0.9).bp;
        warm(y * 2.6) * env(t)
    })
}

/// A boss draws back to strike. Heard every few seconds in a boss fight, so it is quick, and it
/// leaves room above 1 kHz for you to hear what else is coming. Three takes from each throat, in
/// the order of the shelf (`foley::throat`): eyes shut, you know who is about to hit you.
fn roar(v: u32) -> Take {
    let (who, v) = (v / 3, v % 3);
    let mut r = Rand::new(1290 + v);
    let mut t = Take::new(1.25);
    let pick = |a: [f32; 3]| a[v as usize];
    // Up like a fist, and then all the way down: the mouth opens with it and shuts after it.
    let lunge = move |t: f32, up: f32, top: f32| 1.0 + 0.55 * ramp(t, up) - 0.75 * ramp(t - top, 0.75);
    match who {
        // the Craterpillar: a wet hose as wide as a train, and a second one an octave down for
        // the belly
        0 => {
            let base = pick([64.0, 57.0, 71.0]);
            for (i, pan, deep, g) in [(0u32, -0.5, 1.0, 1.0), (1, 0.5, 1.012, 1.0), (2, 0.0, 0.5, 0.55)] {
                let voice = growl(
                    Beast(1.0, 25.0),
                    1.1,
                    1200 + v * 10 + i,
                    |t| base * deep * lunge(t, 0.16, 0.22),
                    |t| ramp(t, 0.13) - 0.85 * ramp(t - 0.35, 0.60),
                    |t| ramp(t, 0.045) * (1.0 - ramp(t - 0.45, 0.62)),
                );
                t.add(&voice, 0.0, g, pan);
            }
            for k in 0..7 {
                let (at, f) = (0.10 + 0.11 * k as f32 + r.range(0.0, 0.05), r.range(240.0, 520.0));
                t.add(&slither(0.05, |t| f * (1.0 + 14.0 * t), |t| ramp(t, 0.006) * (1.0 - ramp(t - 0.026, 0.022))), at, r.range(0.20, 0.42), r.range(-0.7, 0.7));
            }
            t.add(&weight(0.5, 95.0, 42.0, 0.09, 0.40), 0.0, 0.45, 0.0);
        }
        // Junior: wants to be a roar, and his voice is breaking
        1 => {
            let (base, crack) = (pick([208.0, 185.0, 233.0]), pick([0.25, 0.17, 0.33]));
            for (i, pan) in [(0u32, -0.3), (1, 0.3)] {
                let voice = growl(
                    Beast(2.1, 41.0),
                    0.80,
                    1210 + v * 10 + i,
                    |t| base * lunge(t, 0.10, 0.18) * if (crack..crack + 0.085).contains(&t) { 1.75 } else { 1.0 + 0.010 * i as f32 },
                    |t| ramp(t, 0.09) - 0.7 * ramp(t - 0.40, 0.30),
                    |t| ramp(t, 0.03) * (1.0 - ramp(t - 0.42, 0.34)),
                );
                t.add(&voice, 0.0, 1.0, pan);
            }
            t.add(&weight(0.3, 190.0, 95.0, 0.05, 0.20), 0.0, 0.18, 0.0);
        }
        // the Rover: the servo takes a run at it, and then the horn, which has a flat battery
        // and only ever knew the one word
        2 => {
            let base = pick([174.6, 164.8, 185.0]);
            let (mut m, mut lid) = (Osc::default(), Svf::default());
            let servo = sound(0.24, |t| lid.run(m.pulse(150.0 + 2300.0 * t * t * 8.0, 0.3), 900.0 + 5200.0 * t, 2.2).bp * ramp(t, 0.02) * (1.0 - ramp(t - 0.17, 0.05)));
            t.add(&servo, 0.0, 0.55, 0.3);
            for (i, pan) in [(0u32, -0.4), (1, 0.4)] {
                let (mut a, mut b, mut low, mut bell, mut wob) = (Osc::at(0.2 * i as f32), Osc::default(), Osc::default(), Svf::default(), Pole::default());
                let mut n = Rand::new(1220 + v * 10 + i);
                let (mut held, mut tick) = (0.0, 0.0);
                let horn = sound(0.86, |t| {
                    let sag = 1.0 - 0.34 * ramp(t - 0.20, 0.62).powi(2) + 0.02 * wob.lp(n.noise(), 9.0) * 9.0;
                    let f = base * sag * (1.0 + 0.004 * i as f32);
                    // a tritone, because that is what the two reeds have rusted to
                    let x = a.pulse(f, 0.36) + 0.9 * b.pulse(f * 1.414, 0.36) + 0.8 * low.pulse(f * 0.5, 0.5);
                    // the chip: it gets round to it seven thousand times a second, or so
                    tick += 7200.0 / SR;
                    if tick >= 1.0 {
                        (tick, held) = (tick - 1.0, x);
                    }
                    // and towards the end it cannot hold the line
                    let gate = if t > 0.46 { 0.25 + 0.75 * ((t * 23.0).fract() < 0.55) as u8 as f32 } else { 1.0 };
                    warm(bell.run(held, 760.0 * (0.7 + 0.3 * sag), 0.9).bp * 1.5 + 0.25 * held) * gate * ramp(t, 0.012) * (1.0 - ramp(t - 0.62, 0.22))
                });
                t.add(&horn, 0.16, 0.75, pan);
            }
            t.add(&weight(0.35, 120.0, 52.0, 0.05, 0.30), 0.16, 0.55, 0.0);
        }
        // the Judge: a jackal made of iron, over a struck cauldron
        3 => {
            let base = pick([73.4, 69.3, 77.8]);
            for (i, pan) in [(0u32, -0.5), (1, 0.5)] {
                let mut iron = Osc::at(0.3 * i as f32);
                let mut voice = growl(
                    Beast(1.0, 17.0),
                    1.15,
                    1230 + v * 10 + i,
                    |t| base * lunge(t, 0.07, 0.16) * (1.0 + 0.008 * i as f32),
                    |t| ramp(t, 0.07) - 0.9 * ramp(t - 0.30, 0.55),
                    |t| ramp(t, 0.02) * (1.0 - ramp(t - 0.40, 0.70)),
                );
                voice.iter_mut().for_each(|x| *x *= 0.45 + 0.75 * iron.sine(base * 7.37));
                t.add(&voice, 0.0, 1.0, pan);
                let pot = Strike { f: base * 3.0 * (1.0 + 0.005 * i as f32), modes: &with_t60(PAN, 2.6), mallet: 0.6, drop: 0.03, drop_ms: 30.0 }.ring(1.2);
                t.add(&pot, 0.0, 0.70, -pan);
            }
            t.add(&weight(0.6, 110.0, 40.0, 0.06, 0.50), 0.0, 0.30, 0.0);
        }
        // and anybody who has been promoted: stretched rubber, with a growl inside
        _ => {
            let base = pick([92.0, 84.0, 101.0]);
            let (mut o, mut lid, mut j) = (Osc::default(), Svf::default(), Pole::default());
            let rubber = sound(0.55, |t| {
                let f = 120.0 + 420.0 * ramp(t, 0.42).powi(2) + 90.0 * j.lp(r.noise(), 60.0) * 6.0;
                lid.run(o.saw(f), 700.0 + 1500.0 * ramp(t, 0.42), 2.4).bp * ramp(t, 0.03) * (1.0 - ramp(t - 0.42, 0.10))
            });
            t.add(&rubber, 0.0, 1.15, 0.2);
            let voice = growl(Beast(1.3, 31.0), 0.75, 1240 + v * 10, |t| base * lunge(t, 0.10, 0.20), |t| ramp(t, 0.1) - 0.8 * ramp(t - 0.32, 0.3), |t| ramp(t, 0.03) * (1.0 - ramp(t - 0.36, 0.36)));
            t.add(&voice, 0.05, 0.85, -0.1);
            t.add(&weight(0.3, 130.0, 58.0, 0.05, 0.24), 0.0, 0.22, 0.0);
        }
    }
    // (they all have lungs, even the ones that have a compressor for it)
    t.add(&puff(0.9, 1250 + who * 3 + v, |t| (700.0 + 1100.0 * ramp(t, 0.15) - 1000.0 * ramp(t - 0.3, 0.5), 1.2), |t| ramp(t, 0.06) * fall((t - 0.12).max(0.0), 0.7)), 0.0, 0.40, 0.0);
    t.each(|_, l, r| (warm(l * 1.2), warm(r * 1.2)))
}

/// Something enormous has noticed you. The door of the world slams, the brass of a much worse
/// film says one word, and then it breathes in and lets you have it.
fn boss_arrive(_: u32) -> Take {
    let mut t = Take::new(3.0);
    t.add(&weight(1.6, 140.0, 38.0, 0.10, 1.2), 0.0, 0.85, 0.0);
    t.add(&puff(0.12, 1301, |_| (1500.0, 0.5), |t| thud(t, 0.0008, 0.07)), 0.0, 1.0, 0.0);
    for (i, pan) in [(0u32, -0.6), (1, 0.6)] {
        t.add(&rumble(1.6, 1302 + i, |t| 2600.0 * fall(t, 0.9) + 120.0, |t| thud(t, 0.004, 1.1)), 0.0, 0.8, pan);
        // the great iron door
        let iron = Strike { f: 233.0 * (1.0 + 0.004 * i as f32), modes: &with_t60(PAN, 2.4), mallet: 0.5, drop: 0.02, drop_ms: 40.0 }.ring(1.6);
        t.add(&iron, 0.0, 0.16, pan);
    }
    // bring BACK, down in the trombones: G to C, a fourth, bare
    for (at, notes, held) in [(0.0f32, [31.0f32, 43.0, 50.0], 0.16f32), (0.24, [36.0, 43.0, 48.0], 0.95)] {
        for (k, n) in notes.iter().enumerate() {
            t.lay(&brass(*n, held, 0.9, 1310 + k as u32), at, 0.62);
        }
    }
    for (i, pan) in [(0u32, -0.5), (1, 0.5)] {
        let voice = growl(
            GARAGE,
            1.9,
            1330 + i,
            |t| 50.0 * (1.0 + 0.9 * ramp(t, 0.45) - 1.15 * ramp(t - 0.6, 1.2)) * (1.0 + 0.012 * i as f32),
            |t| ramp(t - 0.05, 0.35) - 0.9 * ramp(t - 0.9, 0.9),
            |t| ramp(t, 0.18) * (1.0 - ramp(t - 1.0, 0.85)),
        );
        t.add(&voice, 0.85, 1.05, pan);
    }
    t.each(|_, l, r| (warm(l), warm(r)))
}

/// It is over, and it is a little undignified. One enormous bonk; half a second in which
/// something the size of a house shivers and has not understood; and then it leaves, still
/// complaining, over the edge of the world, until it is a star. (See `LETS_GO` for the clock.)
fn boss_down(v: u32) -> Take {
    let gone = LETS_GO[v as usize % 3];
    let mut t = Take::new(gone + 3.2);
    t.lay(&bonk(112.0, 2), 0.0, 1.45);
    t.add(&weight(1.1, 170.0, 30.0, 0.075, 0.95), 0.0, 1.1, 0.0);
    t.add(&puff(0.10, 1405, |_| (1600.0, 0.5), |t| thud(t, 0.0006, 0.06)), 0.0, 1.1, 0.0);
    for (i, pan) in [(0u32, -0.6), (1, 0.6)] {
        t.add(&rumble(1.1, 1410 + i, |t| 2100.0 * fall(t, 0.7) + 140.0, |t| thud(t, 0.004, 0.8)), 0.003, 0.7, pan);
    }
    for (i, pan) in [(0u32, -0.4), (1, 0.4)] {
        // the wind knocked out of it: a shut mouth, going up, as fast as the body shakes
        let choke = growl(
            GARAGE,
            gone,
            1400 + i,
            |t| 92.0 * (1.0 + 1.1 * ramp(t - 0.06, gone - 0.11)) * (1.0 + 0.07 * (t * 94.0).sin()),
            |t| 0.10 + 0.30 * ramp(t - gone + 0.25, 0.2),
            |t| ramp(t - 0.07, 0.05) * (0.7 + 0.3 * (t * 94.0).cos()) * (1.0 - ramp(t - gone + 0.09, 0.06)),
        );
        t.add(&choke, 0.0, 0.55, pan);
        // and away: all mouth, falling and dimming the way a thing does that will not be back
        let mut far = Svf::default();
        let yell = growl(
            GARAGE,
            1.05,
            1420 + i,
            |t| 212.0 * (1.0 - 0.56 * ramp(t, 1.0)) * (1.0 + 0.012 * i as f32),
            |t| 1.0 - 0.45 * ramp(t - 0.35, 0.6),
            |t| ramp(t, 0.03) * fall(t, 1.9) * (1.0 - ramp(t - 0.75, 0.28)),
        );
        let yell: Vec<f32> = yell.iter().enumerate().map(|(k, x)| far.run(*x, 6500.0 * fall(k as f32 / SR, 2.6) + 350.0, 0.7).lp).collect();
        t.add(&yell, gone, 1.1, pan * 0.6);
        let wake = puff(1.0, 1430 + i, |t| (3600.0 * fall(t, 1.5) + 420.0, 0.8), |t| ramp(t, 0.05) * fall(t, 1.6) * (1.0 - ramp(t - 0.7, 0.3)));
        t.add(&wake, gone - 0.03, 1.0, pan * 1.4);
    }
    t.add(&weight(0.4, 300.0, 70.0, 0.05, 0.30), gone, 0.8, 0.0);
    t.lay(&twinkle(1), gone + ORBIT_TWINKLE_AT, 0.5);
    // and the way home opens: the fourth again, up high, on the music box
    for (i, n) in [79.0, 84.0, 91.0].iter().enumerate() {
        t.add(&tooth(*n, 1.1), gone + 1.69 + 0.13 * i as f32, 0.22, [-0.3, 0.0, 0.3][i]);
    }
    t.each(|_, l, r| (warm(l * 1.1), warm(r * 1.1)))
}

/// The joke's last word: the thing you hit is a star now. Two of the smallest teeth in the
/// music box, a fifth apart, trembling; so high and so far off that you may have imagined it.
/// (G, C and D: they agree with every world, the happy ones and the others.)
fn twinkle(v: u32) -> Take {
    let (n, up) = [(103.0, 7.0), (108.0, 7.0), (110.0, 5.0)][v as usize % 3];
    let mut t = Take::new(0.75);
    for (note, at, g, pan) in [(n, 0.0, 1.0, -0.3), (n + up, 0.060, 0.6, 0.3)] {
        let f = hz(note);
        let x = slither(0.65, |_| f, |t| ramp(t, 0.0015) * fall(t, 0.55) * (0.72 + 0.28 * (t * 107.0).cos()));
        t.add(&x, at, g, pan);
    }
    t
}

/// A Sunskimmer tips over into its dive. A toy siren: it climbs as it falls on you.
fn whine(v: u32) -> Take {
    let mut o = Osc::default();
    let (mut m, mut lid) = (Osc::default(), Svf::default());
    let base = [520.0, 560.0, 485.0][v as usize % 3];
    let voice = sound(0.95, |t| {
        let climb = ramp(t, 0.80);
        let f = base * (1.0 + 1.35 * climb) * (1.0 + 0.018 * (t * (24.0 + 26.0 * climb)).sin());
        let push = m.sine(f * 2.0) * (0.8 + 1.4 * climb);
        let x = o.bent(f, push);
        lid.run(x, 1500.0 + 1600.0 * climb, 1.1).bp * ramp(t, 0.05) * (0.45 + 0.55 * climb) * (1.0 - ramp(t - 0.84, 0.09))
    });
    let mut t = Take::new(1.0);
    t.add(&voice, 0.0, 1.0, 0.0);
    t.add(&puff(0.95, 1510 + v, |t| (900.0 + 2400.0 * t, 1.5), |t| ramp(t, 0.8) * (1.0 - ramp(t - 0.84, 0.09))), 0.0, 0.35, 0.0);
    t
}

/// The chest had teeth. The lid comes down twice, and it swallows.
fn chomp(v: u32) -> Take {
    let mut t = Take::new(0.85);
    for (at, f, g) in [(0.0f32, 310.0f32, 1.0f32), (0.135, 265.0, 0.9)] {
        let lid = Strike { f, modes: &with_t60(HOLLOW, 0.8), mallet: 0.25, drop: 0.30, drop_ms: 7.0 }.ring(0.2);
        t.add(&lid, at, g, 0.0);
        let mut r = Rand::new(1600 + v * 3 + (at * 100.0) as u32);
        for _ in 0..5 {
            let tooth = Strike { f: r.range(1500.0, 3300.0), modes: &BLOCK, mallet: 0.1, drop: 0.0, drop_ms: 1.0 }.ring(0.06);
            t.add(&tooth, at + r.range(0.0, 0.014), 0.30 * g, r.range(-0.6, 0.6));
        }
        t.add(&weight(0.2, 190.0, 62.0, 0.018, 0.15), at, 0.9 * g, 0.0);
    }
    // glp.
    t.add(&slither(0.13, |t| 330.0 - 1500.0 * t + 9000.0 * t * t, |t| ramp(t, 0.015) * (1.0 - ramp(t - 0.085, 0.04))), 0.42, 0.55, 0.0);
    let belly = growl(GARAGE, 0.42, 1650 + v, |t| 84.0 - 50.0 * t, |t| 0.6 - 1.4 * t, |t| ramp(t, 0.05) * (1.0 - ramp(t - 0.22, 0.18)));
    t.add(&belly, 0.36, 0.40, 0.0);
    t.each(|_, l, r| (warm(l * 1.2), warm(r * 1.2)))
}

/// It has stuck a transmitter on you. A small wet stab, then two bleeps from a very cheap radio.
fn tag(v: u32) -> Take {
    let mut t = Take::new(0.46);
    t.add(&Strike { f: 900.0, modes: &BLOCK, mallet: 0.2, drop: 0.4, drop_ms: 5.0 }.ring(0.05), 0.0, 0.8, 0.0);
    let (mut o, mut lid, mut top) = (Osc::default(), Svf::default(), Pole::default());
    let bleep = sound(0.32, |t| {
        let on = (ramp(t, 0.004) * (1.0 - ramp(t - 0.070, 0.010))).max(ramp(t - 0.135, 0.004) * (1.0 - ramp(t - 0.215, 0.016)));
        let f = if t < 0.13 { 1318.5 } else { 1760.0 };
        // a speaker the size of a coin: nothing below 900, nothing above 3500
        let x = lid.run(o.pulse(f * (1.0 + 0.002 * v as f32), 0.5), 1900.0, 1.2).bp;
        warm(top.lp(x, 4200.0) * 2.0) * on
    });
    t.add(&bleep, 0.055, 0.75, 0.0);
    t
}

// ---------------------------------------------------------------------------------------------
// Weapons with a voice of their own
// ---------------------------------------------------------------------------------------------

/// A church bell: hum, prime, a MINOR third (every bell in the world has one, which is why a
/// bell always sounds sorry), fifth, nominal, and the long tail of the hum.
const BELL: [Mode; 12] = [
    Mode(0.5, 0.50, 6.5),
    Mode(1.0, 0.60, 4.4),
    Mode(1.0035, 0.34, 4.2),
    Mode(1.183, 0.70, 3.4),
    Mode(1.506, 0.34, 2.2),
    Mode(2.0, 1.00, 2.6),
    Mode(2.006, 0.42, 2.4),
    Mode(2.514, 0.45, 1.4),
    Mode(3.011, 0.55, 1.1),
    Mode(4.166, 0.42, 0.70),
    Mode(5.433, 0.28, 0.42),
    Mode(6.796, 0.18, 0.25),
];

/// The church bell, for the scores too: Mars has one.
pub fn bell(note: f32, secs: f32) -> Take {
    if let Some(t) = bank::struck("i_bell", note, secs, 0) {
        return t;
    }
    let f = hz(note);
    let mut t = Take::new(secs);
    for (d, pan) in [(0.9985, -0.35), (1.0015, 0.35)] {
        t.add(&Strike { f: f * d, modes: &BELL, mallet: 0.30, drop: 0.0, drop_ms: 1.0 }.ring(secs), 0.0, 0.5, pan);
    }
    t.add(&puff(0.03, 77, |_| (f * 6.0, 1.0), |t| thud(t, 0.0004, 0.02)), 0.0, 0.25, 0.0);
    t.fade(0.0, 0.25)
}

/// Ding, dong. A bell that size swings, and says one thing on the way out and another on the way
/// back. (The second, smaller ring the weapon draws is already in its own beating.)
fn toll(v: u32) -> Take {
    let mut t = bell(stings::SWINGS[v as usize % 2], 2.8);
    t.add(&weight(0.3, 150.0, 78.0, 0.02, 0.20), 0.0, 0.35, 0.0);
    t.fade(0.0, 0.8)
}

/// It is a whoopee cushion, and it takes its job seriously. Two rubber lips slapping together:
/// a pulse whose every beat is a slightly different length, through a very small rubber room.
fn whoopee(v: u32) -> Take {
    let mut r = Rand::new(1700 + v);
    let secs = [0.52, 0.30, 0.62, 0.40, 0.46][v as usize % 5];
    let shape = v % 5;
    let mut t = Take::new(secs + 0.05);
    let (mut a, mut lips, mut b1, mut b2, mut b3) = (Osc::default(), Pole::default(), Svf::default(), Svf::default(), Svf::default());
    let mut jitter = 0.0f32;
    let mut last = 0.0f32;
    let mut noise = Rand::new(1750 + v);
    let voice = sound(secs, |t| {
        let x = t / secs;
        let f = match shape {
            0 => 172.0 - 92.0 * x + 14.0 * (x * 21.0).sin(),
            1 => 205.0 + 150.0 * x * x,
            2 => 118.0 - 46.0 * x + 22.0 * (x * 34.0).sin() * x,
            3 => 240.0 - 130.0 * x,
            _ => 98.0 + 60.0 * (x * 9.0).sin().abs(),
        };
        let y = a.pulse(f * (1.0 + jitter), 0.16 + 0.10 * x);
        // each slap picks its own length, which is the difference between this and a trumpet
        if y > 0.5 && last <= 0.5 {
            jitter = r.noise() * (0.07 + 0.10 * x);
        }
        last = y;
        let flap = if y > 0.0 { 1.0 } else { 0.25 };
        let wet = noise.noise() * 0.30 * flap;
        let s = lips.lp(y, 2600.0) + wet;
        let body = b1.run(s, 330.0, 2.2).bp + 0.8 * b2.run(s, 860.0, 3.5).bp + 0.45 * b3.run(s, 1900.0, 3.0).bp;
        // the stutter of the last of the air
        let sputter = if x > 0.62 { (0.5 + 0.5 * ((x * secs * 23.0) * std::f32::consts::TAU).sin()).powf(0.6) } else { 1.0 };
        warm(body * 2.4) * ramp(t, 0.010) * (1.0 - ramp(t - secs * 0.86, secs * 0.13)) * sputter
    });
    t.add(&voice, 0.0, 1.0, 0.0);
    t
}

/// A dollop arriving: the slap, the thud under it, and the drips.
fn splat(v: u32) -> Take {
    let mut r = Rand::new(1800 + v);
    let mut t = Take::new(0.48);
    t.add(&rumble(0.20, 1810 + v, |t| 6500.0 * fall(t, 0.09) + 240.0, |t| thud(t, 0.0015, 0.12)), 0.0, 1.0, 0.0);
    t.add(&weight(0.16, 210.0, 70.0, 0.018, 0.11), 0.002, 0.8, 0.0);
    let f = r.range(300.0, 420.0);
    t.add(&slither(0.10, |t| f * (1.0 - 3.0 * t).max(0.3), |t| thud(t, 0.004, 0.08)), 0.0, 0.5, 0.0);
    for i in 0..5 {
        let g = r.range(480.0, 1150.0);
        let drip = slither(0.05, |t| g * (1.0 + 14.0 * t), |t| ramp(t, 0.003) * fall(t, 0.045));
        t.add(&drip, 0.07 + 0.055 * i as f32 + r.range(0.0, 0.03), r.range(0.10, 0.28), r.range(-0.6, 0.6));
    }
    t
}

/// The cheapest laser in the catalogue. In the films it was somebody hitting the stay of a radio
/// mast with a hammer: high notes run down a wire faster than low ones, so what arrives at the
/// other end is a chirp that falls.
fn pew(v: u32) -> Take {
    let mut r = Rand::new(5000 + v);
    let (top, low) = (r.range(2300.0, 2900.0), r.range(300.0, 380.0));
    let (mut o, mut m) = (Osc::default(), Osc::default());
    let mut t = Take::new(0.17);
    let wire = sound(0.16, |t| {
        let f = low + top * (-t / 0.021).exp();
        o.bent(f, m.sine(f * 1.414) * 1.1 * fall(t, 0.07)) * thud(t, 0.0012, 0.12)
    });
    t.add(&wire, 0.0, 1.0, 0.0);
    t.add(&puff(0.02, 5010 + v, |_| (3600.0, 0.9), |t| thud(t, 0.0004, 0.012)), 0.0, 0.3, 0.0);
    t
}

/// Chk, tunk: the latch, and the stud going home, and then the hose lets go of its breath.
fn rivet(v: u32) -> Take {
    let mut r = Rand::new(5100 + v);
    let mut t = Take::new(0.20);
    t.add(&Strike { f: r.range(1900.0, 2300.0), modes: &BLOCK, mallet: 0.10, drop: 0.0, drop_ms: 1.0 }.ring(0.03), 0.0, 0.5, -0.1);
    t.add(&puff(0.012, 5110 + v, |_| (4600.0, 1.0), |t| thud(t, 0.0004, 0.007)), 0.0, 0.35, 0.0);
    let stud = Strike { f: r.range(520.0, 610.0), modes: &with_t60(PAN, 0.16), mallet: 0.22, drop: 0.22, drop_ms: 6.0 }.ring(0.12);
    t.add(&stud, 0.030, 1.0, 0.0);
    t.add(&weight(0.08, 260.0, 120.0, 0.010, 0.055), 0.030, 0.45, 0.0);
    t.add(&puff(0.11, 5120 + v, |t| (5600.0 - 22_000.0 * t, 0.8), |t| ramp(t, 0.008) * fall(t, 0.085)), 0.042, 0.42, 0.15);
    t
}

/// A thin stick whipped through the air, and the steel on the end of it still humming.
fn thwip(v: u32) -> Take {
    let mut r = Rand::new(5200 + v);
    let mut t = Take::new(0.17);
    let (low, top) = (r.range(1300.0, 1700.0), r.range(4200.0, 5400.0));
    // (narrow, or it is only wind: what whistles is the stick)
    let air = |t: f32| (low + (top - low) * (ramp(t, 0.045) - 0.72 * ramp(t - 0.045, 0.05)), 3.4);
    t.add(&puff(0.13, 5210 + v, air, |t| ramp(t, 0.030).powi(2) * (1.0 - ramp(t - 0.042, 0.075))), 0.0, 1.0, 0.0);
    let steel = [Mode(1.0, 1.0, 0.075), Mode(2.76, 0.5, 0.04)];
    t.add(&Strike { f: r.range(2900.0, 3500.0), modes: &steel, mallet: 0.05, drop: 0.0, drop_ms: 1.0 }.ring(0.10), 0.040, 0.10, 0.2);
    t
}

/// Something bent goes off spinning: a ruler on the edge of a desk, and then fwip, fwip, fwip.
fn twang(v: u32) -> Take {
    let mut r = Rand::new(5300 + v);
    let mut t = Take::new(0.46);
    let f = r.range(112.0, 138.0);
    // the less of it hangs over the edge, the faster it rattles
    let (mut o, mut lid) = (Osc::default(), Svf::default());
    let ruler = sound(0.30, |t| {
        let wag = 1.0 + 0.9 * ramp(t, 0.22) + 0.07 * (t * 82.0).sin() * fall(t, 0.4);
        lid.run(o.pulse(f * wag, 0.20), 700.0 + 1500.0 * ramp(t, 0.2), 1.5).bp * thud(t, 0.0015, 0.26)
    });
    t.add(&ruler, 0.0, 1.0, 0.0);
    for i in 0..4 {
        let k = i as f32;
        let fwip = puff(0.075, 5310 + v * 5 + i, |t| (900.0 + 900.0 * ramp(t, 0.035) - 140.0 * k, 1.3), |t| (t / 0.075 * std::f32::consts::PI).sin().powi(2));
        t.add(&fwip, 0.055 + 0.088 * k, 0.9 * 0.72f32.powi(i as i32), if i % 2 == 0 { -0.45 } else { 0.45 });
    }
    t
}

/// Zip, tk. A motor the size of a grape, and then somebody's head.
fn drone(v: u32) -> Take {
    let mut r = Rand::new(5400 + v);
    let mut t = Take::new(0.12);
    let f = r.range(290.0, 370.0);
    let (mut a, mut b, mut lid) = (Osc::default(), Osc::at(0.4), Svf::default());
    let zip = sound(0.060, |t| {
        let up = ramp(t, 0.050);
        let x = f * (1.0 + 1.3 * up);
        lid.run(a.saw(x) + 0.7 * b.pulse(x * 1.51, 0.3), 1700.0 + 1500.0 * up, 2.2).bp * ramp(t, 0.012) * (1.0 - ramp(t - 0.046, 0.012))
    });
    t.add(&zip, 0.0, 0.8, 0.0);
    t.add(&Strike { f: r.range(1150.0, 1400.0), modes: &BLOCK, mallet: 0.25, drop: 0.2, drop_ms: 4.0 }.ring(0.05), 0.050, 0.9, 0.0);
    t
}

/// Bzzt: a snap, and a buzz that stutters out. One spark of what `discharge` has a bottle of.
fn zap(v: u32) -> Take {
    let mut t = Take::new(0.20);
    for (i, pan) in [(0u32, -0.35), (1, 0.35)] {
        let mut r = Rand::new(5500 + v * 5 + i);
        let (mut o, mut top) = (Osc::default(), Svf::default());
        let (mut f, mut g, mut left) = (900.0f32, 1.0f32, 0usize);
        // it takes hold, lets go, and takes hold again, twice, each time with less in it
        let grip = [(0.0f32, 1.0f32), (r.range(0.042, 0.055), 0.65), (r.range(0.088, 0.108), 0.35)];
        let arc = sound(0.17, |t| {
            if left == 0 {
                left = (r.range(0.0008, 0.0034) * SR) as usize;
                f = r.range(420.0, 3600.0);
                g = r.range(0.3, 1.0);
            }
            left -= 1;
            let held = grip.iter().filter(|(at, _)| t >= *at).map(|(at, a)| a * thud(t - at, 0.0008, 0.036)).fold(0.0, f32::max);
            top.run(o.saw(f) * g + r.noise() * 0.35 * g, 650.0, 0.8).hp * held
        });
        t.add(&arc, 0.0, 1.0, pan);
    }
    t.add(&puff(0.010, 5560 + v, |_| (5200.0, 0.8), |t| thud(t, 0.0003, 0.005)), 0.0, 1.2, 0.0);
    // (something for a laptop to hold on to)
    t.add(&weight(0.05, 420.0, 180.0, 0.010, 0.035), 0.0, 0.35, 0.0);
    t
}

/// Foomp: the cork out of a length of drainpipe, and then a breath, going away and up.
fn rocket(v: u32) -> Take {
    let mut r = Rand::new(5600 + v);
    let mut t = Take::new(0.62);
    // a pipe with one end shut has only its odd harmonics
    let pipe = [Mode(1.0, 1.0, 0.16), Mode(3.0, 0.42, 0.09), Mode(5.0, 0.18, 0.05)];
    t.add(&Strike { f: r.range(150.0, 178.0), modes: &pipe, mallet: 0.9, drop: 0.7, drop_ms: 24.0 }.ring(0.22), 0.0, 0.9, 0.0);
    t.add(&puff(0.05, 5610 + v, |t| (1500.0 * fall(t, 0.1), 0.7), |t| thud(t, 0.002, 0.04)), 0.0, 0.8, 0.0);
    for (i, pan) in [(0u32, -0.5), (1, 0.5)] {
        let breath = puff(0.55, 5620 + v * 2 + i, |t| (800.0 + 3600.0 * ramp(t, 0.42), 0.9), |t| ramp(t, 0.07) * (1.0 - ramp(t - 0.12, 0.42)).powf(1.6));
        t.add(&breath, 0.035, 0.75, pan);
    }
    t
}

/// The other end of it. A round puff that blooms, as much a paper bag as a bomb, and then
/// whatever was standing there comes down again in crumbs.
fn boom(v: u32) -> Take {
    let mut r = Rand::new(5700 + v);
    let mut t = Take::new(0.85);
    t.add(&weight(0.55, r.range(170.0, 200.0), 42.0, 0.050, 0.40), 0.0, 0.75, 0.0);
    t.add(&weight(0.18, 480.0, 190.0, 0.015, 0.10), 0.0, 0.75, 0.0);
    t.add(&puff(0.04, 5710 + v, |_| (2100.0, 0.5), |t| thud(t, 0.0008, 0.024)), 0.0, 0.9, 0.0);
    // a fireball is not one noise: it rolls over itself, slower and slower
    for (i, pan) in [(0u32, -0.5), (1, 0.5)] {
        let phase = r.unit();
        let roll = |t: f32| 0.72 + 0.28 * ((34.0 * t - 16.0 * t * t + phase) * std::f32::consts::TAU).sin();
        t.add(&rumble(0.75, 5720 + v * 2 + i, |t| 3000.0 * fall(t, 0.36) + 230.0, |t| ramp(t, 0.012) * fall(t, 0.52) * roll(t)), 0.0, 1.35, pan);
    }
    for _ in 0..8 {
        let crumb = Strike { f: r.range(600.0, 1900.0), modes: &BLOCK, mallet: 0.25, drop: 0.1, drop_ms: 4.0 }.ring(0.06);
        t.add(&crumb, r.range(0.20, 0.66), r.range(0.04, 0.13), r.range(-0.9, 0.9));
    }
    t.each(|_, l, r| (warm(l * 1.2), warm(r * 1.2)))
}

/// A gust that freezes over: a breath with no voice in it, and ice making up its mind.
fn frost(v: u32) -> Take {
    let mut r = Rand::new(5800 + v);
    let mut t = Take::new(0.66);
    for (i, pan) in [(0u32, -0.5), (1, 0.5)] {
        let gust = puff(0.50, 5810 + v * 2 + i, |t| (2200.0 + 3400.0 * ramp(t, 0.22), 1.1), |t| ramp(t, 0.09) * (1.0 - ramp(t - 0.16, 0.32)));
        t.add(&gust, 0.0, 0.8, pan);
    }
    let ice = [Mode(1.0, 1.0, 0.034), Mode(1.72, 0.6, 0.022)];
    let mut at = 0.06;
    for _ in 0..11 {
        let tick = Strike { f: r.range(2600.0, 6400.0), modes: &ice, mallet: 0.05, drop: 0.0, drop_ms: 1.0 }.ring(0.04);
        t.add(&tick, at, r.range(0.35, 1.1), r.range(-0.8, 0.8));
        at += r.range(0.012, 0.055);
    }
    t
}

/// A steel disc, ting, off a hollow helmet, and it is already somewhere else.
fn ping(v: u32) -> Take {
    let mut r = Rand::new(5900 + v);
    let mut t = Take::new(0.30);
    let f = [1480.0, 1660.0, 1560.0, 1760.0][v as usize % 4] * r.range(0.98, 1.02);
    let disc = [Mode(1.0, 1.0, 0.20), Mode(1.004, 0.6, 0.19), Mode(2.32, 0.5, 0.11), Mode(3.87, 0.25, 0.06)];
    t.add(&Strike { f, modes: &disc, mallet: 0.06, drop: 0.015, drop_ms: 12.0 }.ring(0.28), 0.0, 0.75, 0.0);
    t.add(&Strike { f: r.range(430.0, 500.0), modes: &with_t60(HOLLOW, 0.4), mallet: 0.35, drop: 0.3, drop_ms: 7.0 }.ring(0.10), 0.0, 0.7, 0.0);
    t.add(&slither(0.15, |t| f * (0.75 + 1.1 * t), |t| ramp(t, 0.02) * fall(t, 0.14)), 0.012, 0.14, 0.3);
    t
}

/// Zzz, tok, zzz: the wheel runs out along its string, finds somebody's shin, and comes home.
fn yoyo(v: u32) -> Take {
    let mut r = Rand::new(6000 + v);
    let mut t = Take::new(0.30);
    // string over an axle is a very small ratchet
    let string = |seed: u32, secs: f32, from: f32, to: f32| {
        let (mut o, mut n, mut lid) = (Osc::default(), Rand::new(seed), Svf::default());
        sound(secs, |t| {
            let x = (t / secs).min(1.0);
            let tooth = (0.5 - 0.5 * o.saw(lerp(from, to, x))).clamp(0.0, 1.0).powi(3);
            lid.run(n.noise() * tooth, 2600.0, 1.6).bp * (x * std::f32::consts::PI).sin()
        })
    };
    t.add(&string(6010 + v, 0.07, 130.0, 210.0), 0.0, 0.9, -0.15);
    t.add(&Strike { f: r.range(560.0, 680.0), modes: &with_t60(HOLLOW, 0.45), mallet: 0.30, drop: 0.30, drop_ms: 7.0 }.ring(0.12), 0.062, 1.0, 0.0);
    t.add(&string(6020 + v, 0.15, 230.0, 90.0), 0.085, 0.7, 0.15);
    t
}

/// Not that way round. The blow stops dead in a dustbin lid with a boxing glove over it, and
/// something electric in the lid takes offence.
fn shield(v: u32) -> Take {
    let mut r = Rand::new(6100 + v);
    let mut t = Take::new(0.36);
    let f = r.range(470.0, 530.0);
    t.add(&Strike { f, modes: &with_t60(PAN, 0.30), mallet: 0.42, drop: 0.10, drop_ms: 9.0 }.ring(0.30), 0.0, 0.9, 0.0);
    t.add(&weight(0.09, 0.9 * f, 0.45 * f, 0.012, 0.06), 0.0, 0.5, 0.0);
    let (mut a, mut b, hum) = (Osc::default(), Osc::default(), r.range(2150.0, 2450.0));
    t.add(&sound(0.28, |t| a.sine(hum) * b.sine(83.0) * ramp(t, 0.015) * fall(t, 0.22)), 0.012, 0.30, 0.0);
    t
}

/// Order. A hardwood mallet the size of a car, and the block it comes down on is your planet.
fn gavel(v: u32) -> Take {
    let mut r = Rand::new(6200 + v);
    let mut t = Take::new(1.0);
    let f = r.range(128.0, 146.0);
    t.add(&Strike { f, modes: &with_t60(HOLLOW, 1.9), mallet: 0.55, drop: 0.35, drop_ms: 15.0 }.ring(0.55), 0.0, 1.0, 0.0);
    // the two faces meeting, which is the part that says "order"
    t.add(&Strike { f: f * 4.4, modes: &with_t60(BLOCK, 1.3), mallet: 0.22, drop: 0.16, drop_ms: 5.0 }.ring(0.12), 0.0, 0.8, 0.0);
    t.add(&weight(0.75, 120.0, 36.0, 0.050, 0.55), 0.0, 0.6, 0.0);
    t.add(&weight(0.20, 430.0, 150.0, 0.016, 0.13), 0.0, 0.6, 0.0);
    for (i, pan) in [(0u32, -0.6), (1, 0.6)] {
        t.add(&rumble(0.7, 6210 + v * 2 + i, |t| 1300.0 * fall(t, 0.5) + 150.0, |t| thud(t, 0.006, 0.45)), 0.0, 0.7, pan);
    }
    // (it bounces)
    t.add(&Strike { f: f * 1.06, modes: &HOLLOW, mallet: 0.6, drop: 0.2, drop_ms: 10.0 }.ring(0.25), 0.19, 0.28, 0.0);
    t.each(|_, l, r| (warm(l * 1.2), warm(r * 1.2)))
}

/// Everything the capacitor was holding, at once. The pitch is thrown somewhere new two or
/// three hundred times a second, which is what an arc does.
fn discharge(v: u32) -> Take {
    let mut t = Take::new(0.62);
    for (i, pan) in [(0u32, -0.55), (1, 0.55)] {
        let mut r = Rand::new(1900 + v * 5 + i);
        let (mut o, mut top) = (Osc::default(), Svf::default());
        let (mut f, mut g, mut left) = (900.0f32, 1.0f32, 0usize);
        let arc = sound(0.50, |t| {
            if left == 0 {
                left = (r.range(0.0014, 0.0062) * SR) as usize;
                f = r.range(140.0, 2600.0) * (1.0 - 0.9 * t);
                g = r.range(0.25, 1.0);
            }
            left -= 1;
            let x = o.saw(f) * g + r.noise() * 0.28 * g;
            top.run(x, 380.0, 0.8).hp * thud(t, 0.001, 0.40)
        });
        t.add(&arc, 0.0, 1.0, pan);
    }
    let mut o = Osc::default();
    let mut m = Osc::default();
    let pew = sound(0.40, |t| {
        let f = 1900.0 * fall(t, 0.42) + 70.0;
        o.bent(f, m.sine(f * 1.5) * 2.2 * fall(t, 0.3)) * thud(t, 0.001, 0.34)
    });
    t.add(&pew, 0.0, 0.62, 0.0);
    t.add(&weight(0.4, 150.0, 48.0, 0.03, 0.30), 0.0, 0.42, 0.0);
    t.each(|_, l, r| (warm(l * 1.2), warm(r * 1.2)))
}

// ---------------------------------------------------------------------------------------------
// What you earn
// ---------------------------------------------------------------------------------------------

/// A gem: one tooth of the music box, in glass. Which tooth is the mixer's business: it knows
/// what the band is playing.
pub fn gem(note: f32) -> Take {
    if let Some(t) = bank::struck("i_glass", note, 0.8, 0) {
        return t;
    }
    let f = hz(note);
    let long = 0.50 * (1046.5 / f).powf(0.45);
    let secs = 0.55f32.min(long * 1.05);
    let mut t = Take::new(secs);
    let glass = [Mode(1.0, 1.0, long), Mode(2.0, 0.30, long * 0.50), Mode(2.756, 0.24, long * 0.36), Mode(5.40, 0.20, 0.070), Mode(8.93, 0.10, 0.030)];
    t.add(&Strike { f, modes: &glass, mallet: 0.09, drop: 0.006, drop_ms: 9.0 }.ring(secs), 0.0, 1.0, 0.0);
    // a partner a hair sharp, so it glints instead of beeping
    t.add(&Strike { f: f * 1.0028, modes: &glass[..2], mallet: 0.09, drop: 0.0, drop_ms: 1.0 }.ring(secs), 0.004, 0.35, 0.0);
    t.fade(0.0, 0.03)
}

/// A coin lands on a coin: metal first, and in the metal the rising fourth.
fn coin(v: u32) -> Take {
    let mut r = Rand::new(2000 + v);
    let mut t = Take::new(0.60);
    let rim = [Mode(1.0, 0.8, 0.10), Mode(1.37, 1.0, 0.13), Mode(1.94, 0.7, 0.09), Mode(2.61, 0.5, 0.07)];
    let f = r.range(3100.0, 3700.0);
    t.add(&Strike { f, modes: &rim, mallet: 0.05, drop: 0.0, drop_ms: 1.0 }.ring(0.16), 0.0, 0.42, -0.2);
    t.add(&Strike { f: f * 1.13, modes: &rim, mallet: 0.05, drop: 0.0, drop_ms: 1.0 }.ring(0.16), 0.058, 0.36, 0.2);
    for (at, n, held, g) in [(0.0f32, 79.0f32, 0.065f32, 0.75f32), (0.058, 84.0, 0.42, 1.0)] {
        let f = hz(n);
        let (mut o, mut m) = (Osc::default(), Osc::default());
        let ching = sound(held + 0.02, |t| o.bent(f, m.sine(f * 3.0) * 0.9 * fall(t, 0.18)) * thud(t, 0.0012, held * 1.05) * (1.0 - ramp(t - held, 0.018)));
        t.add(&ching, at, g * 0.62, 0.0);
    }
    t
}

/// One brass player: the filter opens just behind the note, which is the "blat", and the pitch
/// arrives from slightly below, which is the lip.
pub fn brass(note: f32, held: f32, bright: f32, seed: u32) -> Take {
    // the ones who hold on, or for a very short word the ones who do not
    let who = if held < 0.22 { bank::struck("i_stab", note, held + 0.2, 0) } else { bank::held("i_brass", note, held, 0.14, 0) };
    if let Some(t) = who {
        return t;
    }
    let f0 = hz(note);
    let env = Adsr::new(0.028, 0.16, 0.78, 0.13);
    let secs = held + 0.14;
    let mut t = Take::new(secs);
    let mut r = Rand::new(seed);
    for (d, pan) in [(0.9965f32, -0.55f32), (1.0, 0.0), (1.0038, 0.55)] {
        let (mut o, mut lid, mut bell) = (Osc::at(r.unit()), Ladder::default(), Svf::default());
        let late = r.range(0.0, 0.010);
        let rate = r.range(5.0, 5.8);
        let voice = sound(secs, |t| {
            let t = t - late;
            if t < 0.0 {
                return 0.0;
            }
            let lip = 1.0 - 0.045 * (-t / 0.022).exp();
            let shake = 1.0 + 0.0065 * ramp(t - 0.22, 0.25) * (t * rate * std::f32::consts::TAU).sin();
            let e = env.at(t, held);
            let x = o.saw(f0 * d * lip * shake);
            let open = ramp(t, 0.055) * (0.72 + 0.28 * fall(t, 0.5));
            let y = lid.run(x, (f0 * (1.2 + 6.5 * bright * open)).min(9000.0), 0.12);
            // the flare of the horn itself
            (y + 0.55 * bell.run(y, 1250.0, 1.3).bp) * e
        });
        t.add(&voice, 0.0, 0.42, pan);
    }
    t
}

/// A kazoo. It is a voice, a bit of paper, and complete confidence.
fn kazoo(f: impl Fn(f32) -> f32, secs: f32, env: impl Fn(f32) -> f32) -> Vec<f32> {
    let (mut o, mut paper, mut nose, mut top) = (Osc::default(), Svf::default(), Svf::default(), Pole::default());
    sound(secs, |t| {
        let x = o.saw(f(t));
        let buzz = warm(x * 4.0 + 0.6) - 0.5;
        let y = paper.run(buzz, 1050.0, 1.6).bp + 0.8 * nose.run(buzz, 2700.0, 2.6).bp;
        top.lp(y, 6000.0) * env(t)
    })
}

/// Bring BACK, bring BACK! Four notes of real, sincere brass, and a kazoo that has been waiting
/// all day for this and holds on after everybody else has stopped.
fn evolve(_: u32) -> Take {
    let mut t = Take::new(2.7);
    let beats = [(0.0f32, 67.0f32, 0.12f32), (0.165, 72.0, 0.30), (0.52, 69.0, 0.12), (0.685, 74.0, 1.05)];
    for (i, &(at, n, held)) in beats.iter().enumerate() {
        t.lay(&brass(n, held, 1.0, 2100 + i as u32), at, 1.0);
        t.lay(&brass(n - 5.0, held, 0.8, 2110 + i as u32), at, 0.60);
        t.lay(&brass(n - 12.0, held, 0.7, 2120 + i as u32), at, 0.66);
        t.lay(&brass([43.0, 48.0, 41.0, 43.0][i], held, 0.8, 2130 + i as u32), at, 0.72);
    }
    let line = |t: f32| {
        let n = if t < 0.15 {
            67.0
        } else if t < 0.50 {
            72.0
        } else if t < 0.665 {
            69.0
        } else if t < 1.98 {
            74.0
        } else {
            // the last word: it goes up, because it can
            74.0 + 12.0 * ramp(t - 1.98, 0.26)
        };
        let wide = 0.30 * ramp(t - 0.85, 0.3);
        hz(n + 0.12 + wide * (t * 6.4 * std::f32::consts::TAU).sin())
    };
    let gate = |t: f32| {
        let on = |a: f32, b: f32| ramp(t - a, 0.018) * (1.0 - ramp(t - b, 0.03));
        on(0.02, 0.14) + on(0.185, 0.47) + on(0.54, 0.655) + on(0.71, 2.22)
    };
    t.add(&kazoo(line, 2.4, gate), 0.0, 0.34, 0.12);
    // under the long note: a drum, and a cymbal that opens like a door
    t.add(&weight(0.7, 130.0, 58.0, 0.03, 0.6), 0.685, 0.9, 0.0);
    for (i, pan) in [(0u32, -0.6), (1, 0.6)] {
        let (mut r, mut f) = (Rand::new(2140 + i), Svf::default());
        let crash = sound(1.7, |t| f.run(r.noise(), 5200.0, 0.6).hp * thud(t, 0.003, 1.5));
        t.add(&crash, 0.685, 0.20, pan);
    }
    t.each(|_, l, r| (warm(l * 0.75), warm(r * 0.75)))
}

/// Up and to the right, on brass and the music box together, and what is left over keeps
/// climbing. Which floor he has got to is in `stings::FLOORS`.
fn level_up(v: u32) -> Take {
    let v = v as usize % stings::FLOORS.len();
    let (run, under, bass) = stings::FLOORS[v];
    let stay = if v == 3 { 0.62 } else { 0.42 };
    let mut t = Take::new(1.4 + stay);
    for (i, n) in run.iter().enumerate() {
        let (at, held) = (0.085 * i as f32, if i < 3 { 0.075 } else { stay });
        t.lay(&brass(*n, held, 0.75, 2200 + i as u32), at, 0.62);
        t.lay(&brass(n - 12.0, held, 0.6, 2210 + i as u32), at, 0.36);
        t.add(&tooth(n + 12.0, 0.9), at, 0.62, [-0.4, 0.4, -0.2, 0.0][i]);
    }
    for (i, n) in under.iter().enumerate() {
        t.lay(&brass(*n, stay, 0.6, 2220 + i as u32), 0.255, 0.30);
    }
    t.lay(&brass(bass, stay, 0.7, 2225), 0.255, 0.42);
    for (i, n) in stings::ABOVE[v..].iter().take(5).enumerate() {
        t.add(&tooth(*n, 0.7), 0.33 + 0.055 * i as f32, 0.30, [-0.7, 0.7, -0.4, 0.4, 0.0][i]);
    }
    let lift = |t: f32| (900.0 + 7000.0 * t, 1.1);
    t.add(&puff(0.42, 2230, lift, |t| ramp(t, 0.30) * (1.0 - ramp(t - 0.32, 0.09))), 0.0, 0.16, 0.0);
    t.add(&weight(0.25, 150.0, 65.0, 0.02, 0.2), 0.255, 0.45, 0.0);
    t
}

/// Not a level, only a present: two teeth of the music box, up a fourth, and what that shakes
/// loose. Something to put in a pocket, where the other is something to stand on.
fn boon(v: u32) -> Take {
    let v = v as usize % stings::PRESENTS.len();
    let (a, b) = stings::PRESENTS[v];
    let mut r = Rand::new(2250 + v as u32);
    let mut t = Take::new(1.2);
    t.add(&tooth(a, 0.5), 0.0, 0.70, -0.15);
    t.add(&tooth(b, 1.1), 0.090, 1.0, 0.1);
    t.add(&tooth(b + 12.0, 0.8), 0.090, 0.30, 0.3);
    for (i, n) in stings::ABOVE.iter().filter(|n| **n > b + 2.0).take(4).enumerate() {
        t.add(&tooth(*n, 0.5), 0.165 + 0.050 * i as f32 + r.range(0.0, 0.008), 0.20 - 0.03 * i as f32, if i % 2 == 0 { -0.6 } else { 0.6 });
    }
    // a small cork, so that it has a body
    t.add(&slither(0.06, |t| 330.0 * (1.0 + 2.0 * (t / 0.05).min(1.2).powf(1.4)), |t| ramp(t, 0.002) * (1.0 - ramp(t - 0.036, 0.02))), 0.0, 0.55, 0.0);
    t.add(&weight(0.10, 170.0, 88.0, 0.014, 0.08), 0.0, 0.40, 0.0);
    t
}

/// The lid. A hinge is stick and slip: it catches, lets go, catches again, faster as it opens,
/// and every little release rings the wood. Then something inside starts to glitter, climbs,
/// and stops one note short. It is waiting for you to take it.
fn chest(v: u32) -> Take {
    let mut r = Rand::new(2300 + v);
    let mut t = Take::new(1.75);
    let secs = 0.62;
    let (mut left, mut f) = (0usize, [Svf::default(); 5]);
    let hinge = sound(secs, |t| {
        let x = t / secs;
        let mut hitch = 0.0;
        if left == 0 {
            let rate = 26.0 + 78.0 * (x * 2.4).sin().abs() + 26.0 * x;
            left = (SR / rate * r.range(0.72, 1.28)) as usize;
            hitch = r.range(0.5, 1.0) * 46.0;
        }
        left -= 1;
        let bend = 1.0 + 0.16 * (x * 5.0).sin() + 0.10 * x;
        let mut y = 0.0;
        for (i, (fc, q, g)) in [(430.0, 9.0, 1.0), (770.0, 14.0, 0.9), (1240.0, 18.0, 0.8), (1990.0, 20.0, 0.5), (3050.0, 16.0, 0.25)].iter().enumerate() {
            y += f[i].run(hitch, fc * bend, *q).bp * g;
        }
        warm(y) * ramp(t, 0.05) * (1.0 - ramp(t - secs + 0.10, 0.10))
    });
    t.add(&hinge, 0.0, 0.80, -0.1);
    t.add(&Strike { f: 235.0, modes: &HOLLOW, mallet: 0.8, drop: 0.15, drop_ms: 8.0 }.ring(0.25), 0.60, 0.55, 0.1);
    for (i, n) in [79.0, 81.0, 83.0, 86.0, 88.0, 91.0, 93.0, 95.0].iter().enumerate() {
        let i = i as f32;
        t.add(&tooth(*n, 0.7), 0.52 + 0.098 * i - 0.0035 * i * i, 0.14 + 0.035 * i, if i as u32 % 2 == 0 { -0.45 } else { 0.45 });
    }
    let hush = |t: f32| (3000.0 + 3500.0 * t, 1.2);
    t.add(&puff(0.8, 2330 + v, hush, |t| ramp(t, 0.7) * (1.0 - ramp(t - 0.72, 0.07))), 0.50, 0.10, 0.0);
    t
}

/// Yours. The cork goes, and the note the chest was holding back lands on the home chord.
fn chest_pop(v: u32) -> Take {
    let mut r = Rand::new(2400 + v);
    let mut t = Take::new(1.5);
    let f = r.range(300.0, 340.0);
    t.add(&slither(0.07, |t| f * (1.0 + 2.6 * (t / 0.05).min(1.3).powf(1.4)), |t| ramp(t, 0.002) * (1.0 - ramp(t - 0.040, 0.022))), 0.0, 1.0, 0.0);
    t.add(&puff(0.05, 2410 + v, |_| (1900.0, 0.8), |t| thud(t, 0.0006, 0.03)), 0.0, 0.6, 0.0);
    t.add(&weight(0.12, 170.0, 85.0, 0.015, 0.09), 0.0, 0.6, 0.0);
    for (i, n) in [72.0, 79.0, 84.0, 91.0, 96.0].iter().enumerate() {
        t.add(&tooth(*n, 1.3), 0.045 + 0.028 * i as f32, 0.42 - 0.045 * i as f32, [0.0, -0.4, 0.4, -0.7, 0.7][i]);
    }
    t
}

/// A singing bowl with somebody humming in it: open fifths, no third, nobody's side taken.
fn shrine(v: u32) -> Take {
    let mut t = Take::new(2.4);
    let bowl = [Mode(1.0, 1.0, 2.6), Mode(1.0042, 0.8, 2.5), Mode(2.71, 0.45, 1.5), Mode(2.722, 0.3, 1.4), Mode(5.15, 0.18, 0.6), Mode(8.2, 0.07, 0.25)];
    for (n, g, pan) in [(60.0f32, 1.0f32, 0.0f32), (67.0, 0.55, -0.4), (72.0, 0.40, 0.4)] {
        t.add(&Strike { f: hz(n), modes: &bowl, mallet: 1.4, drop: 0.0, drop_ms: 1.0 }.ring(2.3), 0.012 * v as f32, g * 0.5, pan);
    }
    t.lay(&choir(60.0, 1.5, &OO, &AH, 2500 + v), 0.05, 0.42);
    t.lay(&choir(67.0, 1.4, &OO, &AH, 2510 + v), 0.14, 0.32);
    t.add(&weight(0.4, 120.0, 65.0, 0.03, 0.3), 0.0, 0.5, 0.0);
    t.fade(0.0, 0.5)
}

/// Six people holding one note, none of them quite together: that is what a choir is.
pub fn choir(note: f32, held: f32, from: &Vowel, to: &Vowel, seed: u32) -> Take {
    if let Some(t) = bank::held(if *to == AH { "i_choir" } else { "i_oo" }, note, held, 0.7, 0) {
        return t;
    }
    let f0 = hz(note);
    let env = Adsr::new(0.35, 0.8, 0.85, 0.7);
    let secs = held + 0.7;
    let mut t = Take::new(secs);
    let mut r = Rand::new(seed);
    for i in 0..6 {
        let (mut o, mut throat, mut soft) = (Osc::at(r.unit()), Throat::default(), Pole::default());
        let d = ((r.noise() * 11.0) / 1200.0).exp2();
        let (rate, phase, late) = (r.range(4.3, 5.7), r.unit(), r.range(0.0, 0.09));
        let mut air = Rand::new(seed * 31 + i);
        let voice = sound(secs, |t| {
            let shake = 1.0 + 0.0055 * ramp(t, 0.8) * ((t * rate + phase) * std::f32::consts::TAU).sin();
            let x = soft.lp(o.saw(f0 * d * shake) + air.noise() * 0.09, 2400.0);
            throat.say(x, from, to, ramp(t, held * 0.8)) * env.at(t - late, held)
        });
        t.add(&voice, 0.0, 0.40, [-0.8, 0.8, -0.45, 0.45, -0.15, 0.15][i as usize]);
    }
    t
}

/// Warm soup. Two soft notes, up a fourth, and the shoulders come down.
fn heal(v: u32) -> Take {
    let mut t = Take::new(1.0);
    for (at, n, g) in [(0.0f32, 67.0f32, 0.8f32), (0.11, 72.0, 1.0), (0.22, [79.0, 74.0][v as usize % 2], 0.5)] {
        let f = hz(n);
        let (mut a, mut b) = (Osc::default(), Osc::default());
        let hum = sound(0.7, |t| (a.tri(f) + 0.35 * b.sine(f * 2.0)) * ramp(t, 0.03) * fall(t, 0.75));
        t.add(&hum, at, g * 0.6, 0.0);
    }
    t.add(&puff(0.5, 2600 + v, |t| (900.0 + 900.0 * t, 1.0), |t| ramp(t, 0.12) * fall((t - 0.12).max(0.0), 0.4)), 0.0, 0.14, 0.0);
    t
}

/// "...to me, to me!" The middle of the chorus, which is the only hopeful place it stops:
/// C, D, and up to the third, on everything we have. It does not come home. It says when.
fn complete(minor: u32) -> Take {
    let mut t = Take::new(4.6);
    let third = if minor == 1 { 75.0 } else { 76.0 };
    let line = [(0.0f32, 67.0f32, 0.15f32), (0.18, 72.0, 0.34), (0.56, 74.0, 0.16), (0.76, third, 2.1)];
    for (i, &(at, n, held)) in line.iter().enumerate() {
        t.lay(&brass(n, held, 0.9, 2700 + i as u32), at, 0.9);
        t.lay(&brass(n - 12.0, held, 0.7, 2710 + i as u32), at, 0.6);
        t.lay(&brass([60.0, 64.0 - minor as f32, 65.0, 67.0][i], held, 0.7, 2720 + i as u32), at, 0.55);
        t.lay(&brass([48.0, 48.0, 43.0, 48.0][i], held, 0.8, 2730 + i as u32), at, 0.6);
        t.add(&tooth(n + 12.0, 1.4), at, 0.55, 0.3);
    }
    // the bells go up and out of sight
    for (i, n) in [79.0, 84.0, 86.0, 88.0 - minor as f32, 91.0, 96.0, 98.0, 100.0 - minor as f32, 103.0].iter().enumerate() {
        t.add(&tooth(*n, 1.5), 0.80 + 0.092 * i as f32, 0.34, if i % 2 == 0 { -0.6 } else { 0.6 });
    }
    t.add(&weight(0.8, 130.0, 65.4, 0.03, 0.7), 0.76, 0.9, 0.0);
    for (i, pan) in [(0u32, -0.6), (1, 0.6)] {
        let (mut r, mut f) = (Rand::new(2750 + i), Svf::default());
        t.add(&sound(2.4, |t| f.run(r.noise(), 4800.0, 0.6).hp * thud(t, 0.003, 2.2)), 0.76, 0.22, pan);
    }
    t.each(|_, l, r| (warm(l * 0.8), warm(r * 0.8))).fade(0.0, 0.6)
}

/// The first four notes, G, E, D, C, each a good deal later than the last: the music box running
/// out underneath him. The fourth one hardly makes it.
fn death(minor: u32) -> Take {
    let mut t = Take::new(6.6);
    let e = if minor == 1 { 75.0 } else { 76.0 };
    for (i, (at, n, sag, g)) in [(0.0f32, 67.0f32, 0.0f32, 1.0f32), (0.62, e, 0.12, 0.95), (1.55, 74.0, 0.45, 0.80), (3.05, 72.0, 1.30, 0.62)].iter().enumerate() {
        // the pitch goes with the spring
        let f = hz(*n);
        for (m, amp, t60, pan) in [(1.0f32, 1.0f32, 2.6f32, -0.15f32), (1.0012, 0.4, 2.4, 0.3), (2.0, 0.10, 1.0, 0.0), (6.27, 0.14, 0.12, 0.2)] {
            let x = slither(2.9, |t| f * m * (-(sag * ramp(t, 2.2)) / 12.0).exp2(), |t| ramp(t, 0.0008) * fall(t, t60));
            t.add(&x, *at, amp * g * 0.6, pan);
        }
        t.add(&Strike { f: 420.0, modes: &BLOCK, mallet: 0.5, drop: 0.1, drop_ms: 4.0 }.ring(0.06), *at, 0.16, 0.0);
        // a low hand under every other one
        if i % 2 == 0 {
            t.add(&weight(1.6, 90.0, 49.0, 0.04, 1.4), *at, 0.5, 0.0);
        }
    }
    t.lay(&choir(48.0, 3.2, &OO, &OO, 2800), 0.4, 0.22);
    t.lay(&choir(55.0, 3.0, &OO, &OO, 2810), 0.6, 0.16);
    t.fade(0.0, 1.2)
}

// ---------------------------------------------------------------------------------------------
// Getting about
// ---------------------------------------------------------------------------------------------

/// A button: a fingernail on a wooden box.
fn click(v: u32) -> Take {
    let f = [980.0, 1050.0, 930.0][v as usize % 3];
    let mut t = Take::new(0.07);
    t.add(&Strike { f, modes: &BLOCK, mallet: 0.35, drop: 0.12, drop_ms: 3.0 }.ring(0.06), 0.0, 1.0, 0.0);
    t.add(&puff(0.012, 2700 + v, |_| (3600.0, 1.0), |t| thud(t, 0.0003, 0.006)), 0.0, 0.35, 0.0);
    t
}

/// The same box, barely touched.
fn hover(v: u32) -> Take {
    Take::mono(Strike { f: [1480.0, 1400.0, 1560.0, 1440.0][v as usize % 4], modes: &BLOCK, mallet: 0.9, drop: 0.05, drop_ms: 3.0 }.ring(0.05))
}

/// A card flicked down: the edge of it leaving the thumb, and a breath of wood under it.
fn deal(v: u32) -> Take {
    let mut r = Rand::new(6300 + v);
    let mut t = Take::new(0.10);
    let edge = r.range(4200.0, 5400.0);
    t.add(&puff(0.045, 6310 + v, |t| (edge * (1.0 - 9.0 * t), 1.2), |t| ramp(t, 0.012) * (1.0 - ramp(t - 0.020, 0.022))), 0.0, 1.0, 0.0);
    t.add(&puff(0.014, 6320 + v, |_| (2300.0, 0.8), |t| thud(t, 0.0005, 0.009)), 0.034, 1.1, 0.0);
    t.add(&Strike { f: r.range(560.0, 660.0), modes: &BLOCK, mallet: 1.0, drop: 0.15, drop_ms: 4.0 }.ring(0.05), 0.034, 0.55, 0.0);
    t
}

/// Mine: a slap of card over a low knock, and then, very small, up a fourth.
fn pick(v: u32) -> Take {
    let mut r = Rand::new(6400 + v);
    let mut t = Take::new(0.22);
    let f = r.range(300.0, 335.0);
    t.add(&puff(0.022, 6410 + v, |_| (2600.0, 0.7), |t| thud(t, 0.0005, 0.013)), 0.0, 0.9, 0.0);
    t.add(&Strike { f, modes: &with_t60(HOLLOW, 0.5), mallet: 0.45, drop: 0.3, drop_ms: 7.0 }.ring(0.14), 0.0, 1.0, 0.0);
    t.add(&Strike { f: f * 3.0, modes: &BLOCK, mallet: 0.30, drop: 0.0, drop_ms: 1.0 }.ring(0.08), 0.040, 0.30, 0.0);
    t.add(&Strike { f: f * 4.0, modes: &BLOCK, mallet: 0.30, drop: 0.0, drop_ms: 1.0 }.ring(0.08), 0.098, 0.40, 0.0);
    t
}

/// Nuh-uh: two knocks on something that has been padded for the purpose, the second one lower.
fn deny(v: u32) -> Take {
    let k = [1.0, 1.05, 0.96][v as usize % 3];
    let mut t = Take::new(0.34);
    for (at, f) in [(0.0f32, 330.0f32), (0.120, 247.0)] {
        t.add(&Strike { f: f * k, modes: &with_t60(HOLLOW, 0.55), mallet: 1.1, drop: 0.12, drop_ms: 9.0 }.ring(0.18), at, 1.0, 0.0);
        let (mut o, mut lid) = (Osc::default(), Svf::default());
        let buzz = sound(0.085, |t| lid.run(o.pulse(f * k * 0.5, 0.4), 900.0, 1.0).lp * ramp(t, 0.006) * (1.0 - ramp(t - 0.050, 0.030)));
        t.add(&buzz, at, 0.40, 0.0);
    }
    t
}

/// One tooth of the ratchet.
fn tally(v: u32) -> Take {
    let mut t = Take::new(0.04);
    t.add(&Strike { f: [2250.0, 2120.0, 2380.0, 2200.0][v as usize % 4], modes: &with_t60(BLOCK, 0.32), mallet: 0.15, drop: 0.0, drop_ms: 1.0 }.ring(0.03), 0.0, 1.0, 0.0);
    t.add(&puff(0.006, 6510 + v, |_| (5000.0, 0.9), |t| thud(t, 0.0003, 0.003)), 0.0, 0.5, 0.0);
    t
}

/// Ka-thunk: the spring, and then the whole weight of the office behind it.
fn stamp(v: u32) -> Take {
    let mut r = Rand::new(6600 + v);
    let mut t = Take::new(0.32);
    t.add(&Strike { f: r.range(820.0, 940.0), modes: &BLOCK, mallet: 0.35, drop: 0.1, drop_ms: 4.0 }.ring(0.05), 0.0, 0.40, 0.0);
    t.add(&Strike { f: r.range(196.0, 222.0), modes: &with_t60(HOLLOW, 0.8), mallet: 0.8, drop: 0.35, drop_ms: 9.0 }.ring(0.2), 0.052, 1.0, 0.0);
    t.add(&weight(0.18, 250.0, 72.0, 0.016, 0.12), 0.052, 0.8, 0.0);
    t.add(&puff(0.05, 6610 + v, |_| (1300.0, 0.7), |t| thud(t, 0.0010, 0.030)), 0.052, 0.8, 0.0);
    t
}

/// A panel on a wooden rail: out, and it stops; or home, with a softer knock.
fn lid(v: u32, opens: bool) -> Take {
    let mut r = Rand::new(6700 + v + if opens { 0 } else { 50 });
    let secs = r.range(0.13, 0.17);
    let mut t = Take::new(secs + 0.16);
    let along = |t: f32| if opens { 650.0 + 2500.0 * (t / secs) } else { 2700.0 - 2000.0 * (t / secs) };
    t.add(&puff(secs, 6710 + v, |t| (along(t), 1.1), |t| ramp(t, 0.03) * (1.0 - ramp(t - secs + 0.025, 0.025))), 0.0, 0.8, 0.0);
    let (f, mallet, g) = if opens { (690.0, 0.45, 0.9) } else { (400.0, 1.0, 1.0) };
    t.add(&Strike { f: f * r.range(0.96, 1.04), modes: &with_t60(HOLLOW, 0.5), mallet, drop: 0.12, drop_ms: 6.0 }.ring(0.14), secs - 0.012, g, 0.0);
    t
}

/// The key goes down and the line crunches open; or click, and the hiss lets go.
fn squelch(v: u32, on: bool) -> Take {
    let mut t = Take::new(0.26);
    let key = Strike { f: if on { 1250.0 } else { 980.0 }, modes: &BLOCK, mallet: 0.25, drop: 0.1, drop_ms: 3.0 }.ring(0.05);
    let quiet = |_: f32| (0.0, 0.0);
    if on {
        t.add(&key, 0.0, 0.55, 0.0);
        t.add(&between_stations(0.17, 6810 + v, quiet, |t| ramp(t, 0.004) * (0.35 + 0.65 * fall(t, 0.09)) * (1.0 - ramp(t - 0.10, 0.06))), 0.022, 1.0, 0.0);
    } else {
        t.add(&between_stations(0.20, 6850 + v, quiet, |t| ramp(t, 0.003) * fall(t, 0.16)), 0.018, 0.9, 0.0);
        t.add(&key, 0.0, 0.8, 0.0);
    }
    t
}

/// Coming apart in one place and together in another: everything slides up out of the top of
/// your hearing, there is a hole, and then you are somewhere.
fn teleport(_: u32) -> Take {
    let mut t = Take::new(1.9);
    for i in 0..7 {
        let mut r = Rand::new(2800 + i);
        let mut o = Osc::at(r.unit());
        let n = [48.0, 55.0, 60.0, 67.0, 72.0, 74.0, 79.0][i as usize];
        let voice = sound(0.92, |t| {
            let x = (t / 0.86).min(1.0);
            let flutter = 0.55 + 0.45 * ((6.0 * t + 17.0 * t * t) * std::f32::consts::TAU + i as f32).sin();
            o.sine(hz(n + 31.0 * x * x * x)) * ramp(t, 0.10) * (1.0 - ramp(t - 0.82, 0.07)) * flutter
        });
        t.add(&voice, 0.0, 0.26, [-0.8, 0.8, -0.5, 0.5, -0.2, 0.2, 0.0][i as usize]);
    }
    t.add(&puff(0.9, 2810, |t| (300.0 + 7500.0 * t * t, 1.4), |t| ramp(t, 0.75) * (1.0 - ramp(t - 0.82, 0.06))), 0.0, 0.55, 0.0);
    // the far side
    t.add(&weight(0.6, 170.0, 48.0, 0.04, 0.5), 0.98, 1.0, 0.0);
    t.add(&puff(0.5, 2820, |t| (4200.0 * fall(t, 0.5) + 300.0, 0.8), |t| thud(t, 0.003, 0.4)), 0.98, 0.7, 0.0);
    for (i, n) in [72.0, 79.0, 84.0].iter().enumerate() {
        t.add(&tooth(*n, 1.0), 0.985 + 0.03 * i as f32, 0.28, [-0.4, 0.4, 0.0][i]);
    }
    t
}

/// Going down on one hip in the dust.
fn slide(v: u32) -> Take {
    let mut r = Rand::new(2900 + v);
    let mut t = Take::new(0.36);
    let top = r.range(2500.0, 3100.0);
    t.add(&puff(0.34, 2910 + v, |t| (top * fall(t, 0.75) + 420.0, 0.8), |t| ramp(t, 0.018) * fall((t - 0.018).max(0.0), 0.30)), 0.0, 1.0, 0.0);
    t.add(&weight(0.10, 170.0, 90.0, 0.012, 0.07), 0.0, 0.45, 0.0);
    t
}

/// A hop that kept its speed: a rubber heel, going up.
fn bhop(v: u32) -> Take {
    let mut r = Rand::new(3000 + v);
    let f = r.range(255.0, 300.0);
    let mut t = Take::new(0.17);
    let mut o = Osc::default();
    let boing = sound(0.15, |t| {
        let g = f * (1.0 + 1.5 * ramp(t, 0.09)) * (1.0 + 0.05 * (t * 190.0).sin() * fall(t, 0.1));
        o.tri(g) * thud(t, 0.003, 0.14)
    });
    t.add(&boing, 0.0, 1.0, 0.0);
    t.add(&puff(0.05, 3010 + v, |t| (1200.0 + 9000.0 * t, 1.0), |t| thud(t, 0.004, 0.04)), 0.0, 0.28, 0.0);
    t
}

/// Metal soles catch the rail: a bite, then sparks.
fn grind(v: u32) -> Take {
    let mut t = Take::new(0.55);
    t.add(&Strike { f: 640.0, modes: &with_t60(PAN, 0.5), mallet: 0.12, drop: 0.05, drop_ms: 8.0 }.ring(0.4), 0.0, 0.55, 0.0);
    t.lay(&scrape(0.48, 3100 + v).each(|t, l, r| (l * thud(t, 0.006, 0.45), r * thud(t, 0.006, 0.45))), 0.0, 1.0);
    t
}

/// Steel dragged along steel: a few howling bands over a rough, fast chatter.
fn scrape(secs: f32, seed: u32) -> Take {
    let mut t = Take::new(secs);
    for (i, pan) in [(0u32, -0.5), (1, 0.5)] {
        let mut r = Rand::new(seed * 3 + i);
        let mut f = [Svf::default(); 4];
        let mut chatter = Osc::at(r.unit());
        let mut wander = Pole::default();
        let voice = sound(secs, |t| {
            let w = wander.lp(r.noise(), 6.0) * 14.0;
            let bite = 0.45 + 0.55 * chatter.sine(71.0 + 16.0 * w).abs();
            let spark = if r.unit() < 0.0022 { r.noise() * 14.0 } else { 0.0 };
            let x = (r.noise() + spark) * bite;
            let k = 1.0 + 0.035 * w + 0.02 * (t * 9.0).sin();
            f[0].run(x, 1750.0 * k, 9.0).bp + 0.9 * f[1].run(x, 2980.0 * k, 12.0).bp + 0.7 * f[2].run(x, 4650.0 * k, 12.0).bp + 0.35 * f[3].run(x, 7100.0, 4.0).bp
        });
        t.add(&voice, 0.0, 0.7, pan);
    }
    t
}

/// Here, then there. A zip up, and the air closing where you were.
fn blink(v: u32) -> Take {
    let mut t = Take::new(0.42);
    let mut o = Osc::default();
    let mut lid = Svf::default();
    let base = [330.0, 370.0, 311.0][v as usize % 3];
    let zip = sound(0.10, |t| {
        let x = t / 0.085;
        lid.run(o.saw(base * (1.0 + 7.5 * x * x)), 700.0 + 6500.0 * x, 1.6).lp * ramp(t, 0.004) * (1.0 - ramp(t - 0.078, 0.018))
    });
    t.add(&zip, 0.0, 0.85, -0.35);
    t.add(&slither(0.09, |t| 1250.0 * fall(t, 0.16) + 160.0, |t| thud(t, 0.002, 0.07)), 0.095, 0.85, 0.35);
    t.add(&weight(0.18, 200.0, 62.0, 0.018, 0.14), 0.095, 0.7, 0.2);
    t.add(&puff(0.28, 3210 + v, |t| (3600.0 * fall(t, 0.35) + 500.0, 1.0), |t| thud(t, 0.003, 0.22)), 0.095, 0.45, 0.35);
    t
}

/// A big rubber switch on a big rubber torch.
fn flashlight(v: u32) -> Take {
    let mut t = Take::new(0.20);
    for (at, f, g) in [(0.0f32, 1350.0f32, 0.7f32), (0.042, 820.0, 1.0)] {
        t.add(&Strike { f: f * (1.0 + 0.03 * v as f32), modes: &BLOCK, mallet: 0.15, drop: 0.10, drop_ms: 3.0 }.ring(0.06), at, g, 0.0);
        t.add(&puff(0.012, 3310 + v, |_| (4200.0, 1.0), |t| thud(t, 0.0003, 0.007)), at, 0.4 * g, 0.0);
    }
    t.add(&slither(0.13, |t| 180.0 + 60.0 * ramp(t, 0.05), |t| ramp(t, 0.02) * fall(t, 0.12)), 0.05, 0.18, 0.0);
    t
}

/// One small boot, six times on each world, in the order of the shelf. It is the quietest thing
/// there is: heard for an hour, noticed when it is not there.
fn step(v: u32) -> Take {
    let (ground, v) = (v / 6, v % 6);
    let mut r = Rand::new(3400 + v + 40 * ground);
    let mut t = Take::new(0.14);
    match ground {
        // the Moon: powder, which gives, and closes over it
        0 => {
            t.add(&weight(0.08, 165.0, 78.0, 0.010, 0.050), 0.0, 0.42, 0.0);
            let grit = r.range(900.0, 1400.0);
            t.add(&puff(0.11, 3410 + v, |t| (grit * (1.0 - 3.0 * t), 0.8), |t| ramp(t, 0.006) * fall(t, 0.085)), 0.004, 1.5, 0.0);
            for _ in 0..7 {
                let at = r.range(0.008, 0.075);
                t.add(&puff(0.008, r.bits(), |_| (r_hz(at), 2.0), |t| thud(t, 0.0006, 0.005)), at, r.range(0.35, 0.9), 0.0);
            }
        }
        // Mars: gravel on something hard. It crunches under the heel, and again under the toe
        1 => {
            t.add(&weight(0.06, 230.0, 120.0, 0.008, 0.034), 0.0, 0.16, 0.0);
            t.add(&Strike { f: r.range(560.0, 720.0), modes: &BLOCK, mallet: 0.4, drop: 0.12, drop_ms: 4.0 }.ring(0.05), 0.0, 0.13, 0.0);
            for k in 0..20 {
                let toe = k % 3 == 0;
                let at = if toe { 0.062 + r.range(0.0, 0.040) } else { r.range(0.001, 0.045) };
                let stone = r.range(1900.0, 5200.0);
                t.add(&puff(0.007, r.bits(), |_| (stone, 3.2), |t| thud(t, 0.0004, 0.0045)), at, r.range(0.7, 1.7) * if toe { 0.7 } else { 1.0 }, r.range(-0.4, 0.4));
            }
        }
        // the Dark Moon: wet moss. It would rather keep the boot
        _ => {
            t.add(&weight(0.09, 175.0, 96.0, 0.014, 0.055), 0.0, 0.30, 0.0);
            let mud = r.range(420.0, 580.0);
            t.add(&puff(0.10, 3450 + v, |t| (mud * (1.0 + 2.6 * t), 1.6), |t| ramp(t, 0.010) * fall(t, 0.080)), 0.003, 1.7, 0.0);
            // (and lets go of it)
            let lip = r.range(520.0, 700.0);
            t.add(&puff(0.045, 3480 + v, |t| (lip * (1.0 + 30.0 * t), 3.0), |t| ramp(t, 0.010) * (1.0 - ramp(t - 0.024, 0.018))), r.range(0.050, 0.070), 0.95, 0.0);
        }
    }
    t
}

fn r_hz(x: f32) -> f32 {
    1800.0 + (x * 91_000.0) % 2400.0
}

/// Hup: the suit's little legs, and a cough from the jets.
fn jump(v: u32) -> Take {
    let mut r = Rand::new(3500 + v);
    let f = r.range(165.0, 190.0);
    let mut t = Take::new(0.24);
    let (mut o, mut up) = (Osc::default(), Osc::default());
    let spring = |t: f32| f * (1.0 + 1.1 * ramp(t, 0.12));
    t.add(&sound(0.17, |t| (0.8 * o.tri(spring(t)) + 0.6 * up.sine(2.0 * spring(t))) * ramp(t, 0.006) * fall(t, 0.16)), 0.0, 1.0, 0.0);
    t.add(&puff(0.22, 3510 + v, |t| (650.0 + 5200.0 * t, 0.9), |t| ramp(t, 0.012) * fall((t - 0.012).max(0.0), 0.16)), 0.0, 0.8, 0.0);
    t
}

/// Both boots at once, and the dust they send out.
fn land(v: u32) -> Take {
    let mut r = Rand::new(3600 + v);
    let mut t = Take::new(0.36);
    t.add(&weight(0.24, r.range(160.0, 185.0), 56.0, 0.018, 0.16), 0.0, 0.62, 0.0);
    t.add(&Strike { f: r.range(225.0, 255.0), modes: &with_t60(HOLLOW, 0.6), mallet: 0.9, drop: 0.25, drop_ms: 8.0 }.ring(0.14), 0.0, 0.60, 0.0);
    t.add(&rumble(0.32, 3610 + v, |t| 2900.0 * fall(t, 0.3) + 260.0, |t| ramp(t, 0.008) * fall(t, 0.24)), 0.004, 1.9, 0.0);
    t
}

/// Air going past a helmet.
fn whoosh(v: u32) -> Take {
    let mut r = Rand::new(3700 + v);
    let mid = r.range(700.0, 950.0);
    let mut t = Take::new(0.40);
    for (i, pan) in [(0u32, -0.6), (1, 0.6)] {
        t.add(&puff(0.38, 3710 + v * 2 + i, |t| (mid * (1.0 + 1.6 * ramp(t, 0.16) - 1.7 * ramp(t - 0.16, 0.2)), 1.1), |t| ramp(t, 0.13) * (1.0 - ramp(t - 0.15, 0.22))), 0.0, 0.7, pan);
    }
    t
}

// ---------------------------------------------------------------------------------------------
// The Static
// ---------------------------------------------------------------------------------------------

/// A radio between stations: noise squeezed through a small speaker, and the whistle of a
/// carrier sliding past underneath, as (hertz, how strong).
fn between_stations(secs: f32, seed: u32, whistle: impl Fn(f32) -> (f32, f32), env: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut r = Rand::new(seed);
    let (mut lo, mut hi, mut o, mut fade) = (Svf::default(), Svf::default(), Osc::default(), Pole::default());
    sound(secs, |t| {
        let swell = (0.55 + 6.0 * fade.lp(r.noise(), 1.4)).clamp(0.12, 1.0);
        let hiss = r.noise() * 0.55 * swell;
        let pop = if r.unit() < 0.00045 { r.noise() * 5.0 } else { 0.0 };
        let (pitch, near) = whistle(t);
        let sing = o.sine(pitch) * 0.34 * near * (1.15 - swell);
        let x = hi.run(lo.run(hiss + pop + sing, 2900.0, 0.8).lp, 420.0, 0.8).hp;
        warm(x * 1.6) * env(t)
    })
}

/// It has found your frequency. A station slides out from under you, something breathes in for
/// far too long, everything that was in tune lets go at once, and then a heart starts, and it
/// is not yours.
fn static_rise(_: u32) -> Take {
    let mut t = Take::new(4.6);
    for (i, pan) in [(0u32, -0.7), (1, 0.7)] {
        let k = 1.0 + 0.03 * i as f32;
        let lost = between_stations(2.0, 3800 + i, |t| ((2300.0 * k * fall(t, 3.0) + 260.0 * (t * 5.0).sin().abs()).max(90.0), 1.0), |t| ramp(t, 0.05) * (1.0 - ramp(t - 1.45, 0.5)));
        t.add(&lost, 0.0, 0.60, pan);
        // the breath in
        let (mut r, mut throat) = (Pink::new(3810 + i), Throat::default());
        let gasp = sound(1.75, |t| throat.say(r.next(), &OO, &EE, ramp(t, 1.6)) * ramp(t, 1.45).powi(2) * (1.0 - ramp(t - 1.62, 0.10)));
        t.add(&gasp, 0.10, 3.0, pan);
        // a cluster of wrong notes sliding off the bottom of the piano
        for (k, n) in [60.0f32, 61.0, 66.0, 67.0].iter().enumerate() {
            let mut o = Osc::at(k as f32 * 0.21 + 0.1 * i as f32);
            let mut lid = Svf::default();
            let sink = sound(2.4, |t| lid.run(o.saw(hz(n - 17.0 * ramp(t, 2.3) + 0.08 * i as f32)), 1500.0 * fall(t, 3.0) + 120.0, 0.9).lp * ramp(t, 0.01) * (1.0 - ramp(t - 0.7, 1.6)));
            t.add(&sink, 1.80, 0.16, pan);
        }
        t.add(&rumble(2.2, 3820 + i, |t| 900.0 * fall(t, 1.6) + 70.0, |t| thud(t, 0.004, 1.6)), 1.80, 1.0, pan);
    }
    t.add(&weight(2.0, 115.0, 33.0, 0.16, 1.6), 1.80, 1.0, 0.0);
    t.add(&lub(), 3.30, 1.1, 0.0);
    t.add(&dub(), 3.60, 0.9, 0.0);
    t.each(|_, l, r| (warm(l * 1.1), warm(r * 1.1))).fade(0.004, 0.3)
}

/// It does not kill him, it rewinds him: the tape catches and runs backwards, faster and faster.
fn rewind(_: u32) -> Take {
    let mut t = Take::new(1.5);
    // the tune's own notes, back to front and in a hurry
    let notes = [83.0, 81.0, 83.0, 84.0, 86.0, 81.0, 76.0, 79.0, 81.0, 84.0, 86.0, 84.0, 86.0, 88.0, 79.0, 88.0];
    let mut at = 0.0f32;
    for (i, n) in notes.iter().enumerate() {
        let speed = 1.0 + 0.09 * i as f32;
        let mut x = tooth(n + 1.6 * i as f32, 0.32 / speed);
        x.reverse();
        let e = x.len();
        for (k, s) in x.iter_mut().enumerate() {
            *s *= ramp((e - k) as f32 / SR, 0.004);
        }
        t.add(&x, at, 0.5, if i % 2 == 0 { -0.5 } else { 0.5 });
        at += 0.115 / speed;
    }
    let flutter = |t: f32| (420.0 + 2600.0 * t * t + 130.0 * (t * 120.0).sin(), 1.0);
    t.add(&between_stations(1.25, 3901, flutter, |t| ramp(t, 0.08) * (1.0 - ramp(t - 1.05, 0.18))), 0.0, 0.40, 0.0);
    t.add(&Strike { f: 300.0, modes: &HOLLOW, mallet: 0.3, drop: 0.3, drop_ms: 8.0 }.ring(0.2), 1.24, 0.7, 0.0);
    t
}

// ---------------------------------------------------------------------------------------------
// Sounds that go on
// ---------------------------------------------------------------------------------------------

/// The things that hold for as long as something is happening. The mixer fades them up and
/// down; none of them may ever have an audible seam.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// On one hip through the dust.
    Slide,
    /// Along a ringway on steel soles.
    Grind,
    /// The Static's three voices: the radio, the breathing, and (in `Studio::heart`) the heart.
    Radio,
    Breath,
    /// The Mining Laser, for as long as it is on.
    Beam,
    /// Somebody's vacuum cleaner.
    Suction,
    /// The Judge's light, coming round.
    Verdict,
    /// A dust devil, and all that goes round in it.
    Devil,
    /// The snow on an empty channel.
    Snow,
    // BRRRR-9: a pair of blades, and the machine that looks after the ice
    Glide,
    Machine,
}

impl Hold {
    pub const ALL: [Hold; 11] = [Hold::Slide, Hold::Grind, Hold::Radio, Hold::Breath, Hold::Beam, Hold::Verdict, Hold::Suction, Hold::Devil, Hold::Snow, Hold::Glide, Hold::Machine];

    pub fn db(self) -> f32 {
        match self {
            Hold::Slide => -30.0,
            Hold::Grind => -25.0,
            Hold::Radio => -30.5,
            Hold::Breath => -23.0,
            Hold::Beam => -33.0,
            Hold::Suction => -20.0,
            Hold::Verdict => -23.0,
            Hold::Devil => -23.5,
            Hold::Snow => -28.0,
            Hold::Glide => -35.0,
            Hold::Machine => -21.0,
        }
    }

    fn shelf(self) -> &'static str {
        match self {
            Hold::Slide => "hold_slide",
            Hold::Grind => "hold_grind",
            Hold::Radio => "hold_radio",
            Hold::Suction => "hold_suction",
            Hold::Breath => "hold_breath",
            Hold::Beam | Hold::Verdict => "beam",
            Hold::Devil => "hold_devil",
            Hold::Snow => "hold_snow",
            Hold::Glide => "hold_glide",
            Hold::Machine => "hold_machine",
        }
    }

    /// A whole turn of it: what comes after the last frame is the first.
    pub fn record(self) -> Take {
        bank::any(self.shelf(), 0).unwrap_or_else(|| self.improvise()).loud(self.db())
    }

    fn improvise(self) -> Take {
        match self {
            Hold::Slide => {
                let mut t = Take::new(2.6);
                for (i, pan) in [(0u32, -0.5), (1, 0.5)] {
                    let (mut n, mut f, mut g, mut w) = (Pink::new(4000 + i), Svf::default(), Svf::default(), Pole::default());
                    let mut r = Rand::new(4010 + i);
                    let dust = sound(2.6, |_| {
                        let bump = w.lp(r.noise(), 11.0) * 6.0;
                        let x = n.next();
                        let grain = if r.unit() < 0.004 { r.noise() * 1.6 } else { 0.0 };
                        (f.run(x + grain, 1150.0 * (1.0 + 0.4 * bump), 0.9).bp + 0.6 * g.run(x, 300.0, 0.8).bp) * (0.75 + 0.5 * bump)
                    });
                    t.add(&dust, 0.0, 1.0, pan);
                }
                seamless(t, 0.5)
            }
            Hold::Grind => seamless(scrape(2.4, 4100), 0.4),
            Hold::Radio => radio(),
            Hold::Breath => breath(),
            Hold::Suction => neighbours::suction(),
            Hold::Beam => seamless(zing(1.7, 220.0), 0.5),
            Hold::Verdict => seamless(zing(2.6, 98.0), 0.6),
            Hold::Devil => sky::whirl(),
            Hold::Snow => sky::snow(),
            Hold::Glide => rink::glide(),
            Hold::Machine => rink::machine(),
        }
    }
}

/// A mining laser, humming to itself while it works; an octave and more down, one that means it.
fn zing(secs: f32, root: f32) -> Take {
    let mut t = Take::new(secs);
    for (i, pan) in [(0u32, -0.4), (1, 0.4)] {
        let (mut a, mut b, mut lid) = (Osc::default(), Osc::default(), Svf::default());
        let mut r = Rand::new(4500 + i);
        t.add(&sound(secs, |t| lid.run(a.saw(root + i as f32 * 0.7) + 0.6 * b.saw(root * 1.504) + 0.3 * r.noise(), root * 6.8 + 500.0 * (t * 23.0).sin(), 2.0).bp), 0.0, 1.0, pan);
    }
    t
}

/// The heart, both halves, as many ways as there are: off the shelf, or our own.
pub fn heartbeat() -> [Vec<Take>; 2] {
    let shelf = |from: usize| (from..from + 2).filter_map(|i| bank::bank().take("heart", i)).collect::<Vec<_>>();
    let (a, b) = (shelf(0), shelf(2));
    if a.is_empty() || b.is_empty() {
        [vec![Take::mono(lub())], vec![Take::mono(dub())]]
    } else {
        [a, b]
    }
}

/// Fold the last `tail` seconds back over the beginning, so the end runs into the start with
/// nothing to hear. Equal power, because the two are strangers to each other.
pub fn seamless(t: Take, tail: f32) -> Take {
    let n = len(tail);
    let keep = t.frames() - n;
    let mut out = Take { l: t.l[..keep].to_vec(), r: t.r[..keep].to_vec() };
    for i in 0..n {
        let x = i as f32 / n as f32 * std::f32::consts::FRAC_PI_2;
        let (a, b) = (x.sin(), x.cos());
        out.l[i] = t.l[i] * a + t.l[keep + i] * b;
        out.r[i] = t.r[i] * a + t.r[keep + i] * b;
    }
    out
}

/// What is left of every signal nobody answered: hiss, carriers sliding by, and, once in a
/// while, a few bars of somebody's lullaby from a station that closed down years ago.
fn radio() -> Take {
    let secs = 17.0;
    let mut t = Take::new(secs);
    // somebody turns the dial: a carrier comes down out of the noise, through nothing, and up
    // again on its other side. (when, how long either way, from how high)
    const LEFT: [(f32, f32, f32); 2] = [(3.0, 1.7, 2300.0), (12.9, 1.2, 1700.0)];
    const RIGHT: [(f32, f32, f32); 2] = [(6.6, 0.9, 2800.0), (8.9, 2.6, 1500.0)];
    for (i, pan, passes) in [(0u32, -0.6, LEFT), (1, 0.6, RIGHT)] {
        let dial = move |t: f32| {
            let near = |p: &(f32, f32, f32)| (t - p.0).abs() / p.1;
            let p = if near(&passes[0]) < near(&passes[1]) { passes[0] } else { passes[1] };
            let x = near(&p).min(1.0);
            (60.0 + p.2 * x, 1.5 * (1.0 - x.powi(3)))
        };
        t.add(&between_stations(secs, 4200 + i, dial, |_| 1.0), 0.0, 0.8, pan);
    }
    // the lullaby: out of tune with itself, through a speaker with a hole in it
    let mut song = vec![0.0f32; len(secs)];
    let bits = [(1.2f32, 67.0f32), (1.9, 76.0), (2.62, 74.0), (3.38, 72.0), (9.6, 67.0), (10.4, 72.0), (11.3, 69.0), (12.3, 74.0)];
    for (k, (at, n)) in bits.iter().enumerate() {
        for (i, x) in tooth(n - 0.35 - 0.12 * k as f32, 1.4).iter().enumerate() {
            let j = len(*at) + i;
            if j < song.len() {
                song[j] += x;
            }
        }
    }
    let (mut lo, mut hi, mut r, mut gate) = (Svf::default(), Svf::default(), Rand::new(4250), Pole::default());
    let mut open = 1.0;
    for s in song.iter_mut() {
        if r.unit() < 0.0004 {
            open = if r.unit() < 0.45 { 0.0 } else { 1.0 };
        }
        let y = hi.run(lo.run(*s, 2100.0, 1.0).lp, 700.0, 1.0).hp;
        *s = warm(y * 3.0) * gate.lp(open, 60.0);
    }
    t.add(&song, 0.0, 0.55, 0.25);
    // and its call sign, for anybody who still reads Morse
    let mut o = Osc::default();
    let key = morse("BONK", 0.085);
    let mut k = Pole::default();
    let call = sound(4.0, |t| {
        let on = key.iter().any(|&(a, b)| t >= a && t < b);
        o.sine(1046.5 * 0.985) * k.lp(if on { 1.0 } else { 0.0 }, 90.0)
    });
    t.add(&call, 4.6, 0.055, -0.5);
    seamless(t, 1.5)
}

/// Seconds at which a telegraph key goes down and comes up again.
pub fn morse(word: &str, dot: f32) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let mut t = 0.0;
    for c in word.chars() {
        let code = match c {
            'B' => "-...",
            'O' => "---",
            'N' => "-.",
            'K' => "-.-",
            'H' => "....",
            'M' => "--",
            'E' => ".",
            _ => "",
        };
        for s in code.chars() {
            let n = if s == '-' { 3.0 } else { 1.0 };
            out.push((t, t + n * dot));
            t += (n + 1.0) * dot;
        }
        t += 2.0 * dot;
    }
    out
}

/// In through something wet, a pause, out again. Slower than you can hold your own.
fn breath() -> Take {
    let secs = 5.6;
    let mut t = Take::new(secs);
    for (i, pan) in [(0u32, -0.55), (1, 0.55)] {
        let (mut n, mut throat, mut low) = (Pink::new(4300 + i), Throat::default(), Svf::default());
        let voice = sound(secs, |t| {
            let inn = ramp(t - 0.10, 1.25) * (1.0 - ramp(t - 1.50, 0.35));
            let out = ramp(t - 2.25, 0.30) * (1.0 - ramp(t - 2.75, 2.1));
            let x = n.next();
            let a = throat.say(x, &OO, &EE, if t < 2.0 { 0.35 + 0.5 * ramp(t, 1.7) } else { 0.45 * (1.0 - ramp(t - 2.2, 2.0)) });
            a * (0.75 * inn + out) + 0.35 * low.run(x, 190.0, 1.4).bp * out
        });
        t.add(&voice, 0.0, 1.0, pan);
    }
    t.fade(0.02, 0.05)
}

/// The first half of a heartbeat: the valves shutting, low and close. The bottom of it is felt
/// more than heard. The knock on the chest wall is for everybody whose speakers do not go down
/// there, or The Static would have no heart on a laptop.
pub fn lub() -> Vec<f32> {
    beat([(96.0, 43.0, 0.030, 0.26), (440.0, 215.0, 0.016, 0.115)], 0.80, 4400, 330.0)
}

/// The second: shorter, higher, further off.
pub fn dub() -> Vec<f32> {
    beat([(122.0, 57.0, 0.022, 0.17), (560.0, 290.0, 0.013, 0.085)], 0.80, 4410, 420.0)
}

/// Two blows from the inside, the deep one and the knock (each: from, to, how fast, how long),
/// and what the flesh between them and the ear does to the noise of it.
fn beat([deep, knock]: [(f32, f32, f32, f32); 2], up: f32, seed: u32, flesh: f32) -> Vec<f32> {
    let blow = |(hi, lo, speed, t60)| weight(0.34, hi, lo, speed, t60);
    let (mut a, b) = (blow(deep), blow(knock));
    let c = puff(0.34, seed, |t| ((flesh - 700.0 * t).max(120.0), 1.2), |t| thud(t, 0.005, 0.09));
    for (x, (y, z)) in a.iter_mut().zip(b.into_iter().zip(c)) {
        *x = warm(*x + up * y + 1.6 * z);
    }
    a
}
