//! PATCHES: every icon in the game, as an embroidered mission patch.
//!
//! ```ignore
//! kit.patch(Patch::Item(ItemKind::MoonCheese), 40.0)   // a node; see `kit.rs`
//! ```
//!
//! One look for all of them: a thick ink edge, a rim of satin stitch, one flat field, and a
//! single bold silhouette in two or three colours with its own ink line. What a patch IS shows
//! in its shape before anything else does:
//!
//! | shape                  | what it is                                         |
//! |------------------------|----------------------------------------------------|
//! | round, stitched        | a weapon (its real model, `still.rs`) or an item   |
//! | round, scalloped, gold | an evolved weapon                                  |
//! | shield                 | a tome                                             |
//! | round, plain           | a stat: small print, read at 20 px                 |
//! | starburst              | a power-up                                         |
//! | no frame               | a currency, or something standing on the planet     |
//! | a helmet               | somebody in a suit ([`Patch::Head`]), eyes separate |
//! | cream, like a key      | what is in his hand ([`Patch::Pad`], `marks.rs`)    |
//! | a glove                | his ([`Patch::Glove`], `glove.rs`)                  |
//!
//! They are drawn once at boot into one atlas with its own mip levels ([`Sheet`]), so a 24 px
//! chip and a 120 px badge come out of the same picture; what is shown larger than that is drawn
//! again, at its size (`kit::enlarge`). Warm red is never used here: it means danger, and the two
//! patches that are a threat (`Sign::Boss`, `Sign::Elite`) are tinted by whoever shows them, from
//! the player's own palette.
//!
//! Add an icon: give the kind an arm in [`item`], [`tome`] or [`stat`] (the compiler asks),
//! drawn round the origin inside a circle of about 34 units, y down; then look at the contact
//! sheet, `--dev --sheet patches --photo-out <prefix>`, at 40 px as well as large.

use super::ink::*;
use crate::content::characters::SuitKind;
use crate::content::items::ItemKind;
use crate::content::tomes::TomeKind;
use crate::content::weapons::WeaponKind;
use crate::events::EventKind;
use crate::milo::Face;
use crate::run::PowerupKind;
use crate::stats::StatKind;
use bevy::math::Vec2;

/// A patch's pixels, across, in the atlas.
pub const CELL: usize = 128;
/// Mip levels: 128 down to 8.
const LEVELS: usize = 5;
const COLUMNS: usize = 16;
/// A patch is a hundred units across, whatever its pixels.
pub const UNITS: f32 = 100.0;

/// The colours of the programme, and what each turns to in its own shadow.
pub mod hue {
    use super::Rgb;
    pub const INK: Rgb = 0x1B1B3A;
    pub const CREAM: Rgb = 0xFFF4DC;
    pub const GOLD: Rgb = 0xFFC83D;
    pub const MINT: Rgb = 0x5BE3B0;
    pub const SKY: Rgb = 0x5CC8FF;
    pub const VIOLET: Rgb = 0x9B7BFF;
    pub const PINK: Rgb = 0xFF8FB8;

    pub const CREAM_LOW: Rgb = 0xDCC4A0;
    pub const GOLD_LOW: Rgb = 0xD98F1F;
    pub const MINT_LOW: Rgb = 0x2B9E84;
    pub const SKY_LOW: Rgb = 0x2F7FD6;
    pub const VIOLET_LOW: Rgb = 0x6243C4;
    pub const PINK_LOW: Rgb = 0xD25490;

    /// Fields: quieter, so what sits on them does not have to shout.
    pub const NIGHT: Rgb = 0x33337A;
    pub const DEEP: Rgb = 0x245C9E;
    pub const PINE: Rgb = 0x1F7A6C;
    pub const PLUM: Rgb = 0x5A3AA8;
    pub const ROSE: Rgb = 0xB04583;
    pub const BRASS: Rgb = 0xB97A1C;

    pub const STEEL: Rgb = 0xC6D0E8;
    pub const STEEL_LOW: Rgb = 0x7F8BB4;
    pub const BARK: Rgb = 0xA0633F;
    pub const BARK_LOW: Rgb = 0x6E3E30;
    pub const SHELL: Rgb = 0x7FA650;
    pub const SHELL_LOW: Rgb = 0x4F7438;
}
use hue::*;

/// Things that need a picture and are not in a content table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sign {
    Gold,
    Silver,
    Bonk,
    Xp,
    Oxygen,
    Clock,
    Evolution,
    Refresh,
    Banish,
    Skip,
    Comet,
    Radio,
    Static,
    Sos,
    Lock,
    Daily,
    Turtle,
    Rocket,
    Flag,
    Boss,
    Elite,
    Chest,
    Cache,
    Cage,
    /// The way out of every world (`door`), and the light is on.
    Door,
    Vendor,
    Shrine,
    Greed,
    Vacuum,
    Moai,
    Microwave,
    /// An empty rim of stitching in greys, to put round something (a face, a sweep).
    Hoop,
    /// Which way: a fat arrowhead pointing up, white.
    Pointer,
    /// Room in the bag for one more tome.
    Pocket,
    /// A tin somebody has packed (`lunch`).
    Lunch,
    /// What the sky is doing.
    Sky(EventKind),
}

impl Sign {
    pub const ALL: [Sign; 43] = [
        Sign::Gold, Sign::Silver, Sign::Bonk, Sign::Xp, Sign::Oxygen, Sign::Clock, Sign::Evolution, Sign::Refresh, Sign::Banish, Sign::Skip,
        Sign::Comet, Sign::Radio, Sign::Static, Sign::Sos, Sign::Lock, Sign::Daily, Sign::Turtle, Sign::Rocket, Sign::Flag, Sign::Boss,
        Sign::Elite, Sign::Chest, Sign::Cache, Sign::Cage, Sign::Door, Sign::Vendor, Sign::Shrine, Sign::Greed, Sign::Vacuum, Sign::Moai,
        Sign::Microwave, Sign::Hoop, Sign::Pointer, Sign::Pocket, Sign::Lunch,
        Sign::Sky(EventKind::Eclipse), Sign::Sky(EventKind::Stars), Sign::Sky(EventKind::Storm), Sign::Sky(EventKind::Devils),
        Sign::Sky(EventKind::Bloom), Sign::Sky(EventKind::Whiteout),
        // ---- PEBBLE (P15) ----
        Sign::Sky(EventKind::Recess), Sign::Sky(EventKind::Hiccups),
    ];
}

/// Anything with an icon.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Patch {
    Weapon(WeaponKind),
    Item(ItemKind),
    Tome(TomeKind),
    Stat(StatKind),
    Power(PowerupKind),
    Sign(Sign),
    /// A suit's helmet, glass empty (`still::window` says where the eyes go).
    Head(SuitKind),
    /// A pair of eyes, white: tint them with the visor's light.
    Eyes(Face),
    /// A button of a pad, or of a mouse (`marks.rs`; put it on the glass with `caps.rs`).
    Pad(crate::input::Mark),
    /// His glove, pointing up (`glove.rs`): the sticker it is cut out of, or the rubber, to be
    /// tinted.
    Glove { back: bool },
}

/// Every stat, in the order the enum declares them (`Patch::index` counts on it).
#[rustfmt::skip]
pub const STATS: [StatKind; 50] = {
    use StatKind::*;
    [
        MaxHp, Regen, Shield, Armor, Evasion, Lifesteal, Thorns, Damage, CritChance, CritDamage, AttackSpeed, Projectiles, ProjSpeed, Size,
        Duration, EliteDamage, Knockback, MoveSpeed, ExtraJumps, JumpHeight, Luck, Difficulty, PickupRange, XpGain, GoldGain, SilverGain,
        ChestDiscount, DamageTaken, MaxHpMult, Orbit, CrowdDamage, NightDamage, Flashlight, FallSpeed, ProcRate, Ricochet, MomentumDamage,
        VisorBoost, EliteLoot, EliteDamageTaken, ExtraBanishes, ExtraRefreshes, RefreshDiscount, FreeMicrowave, DupeKeepGrade,
        HorizonCollect, StaticSilver, StaticDamageTaken, EvoSlots, EvoDamage,
    ]
};

const POWERS: [PowerupKind; 3] = [PowerupKind::Damage2x, PowerupKind::Magnet, PowerupKind::Speed];

impl Patch {
    /// Every patch there is, in atlas order.
    pub fn all() -> Vec<Patch> {
        let weapons = (0..=u8::MAX).map_while(WeaponKind::from_code).map(Patch::Weapon);
        weapons
            .chain(ItemKind::ALL.map(Patch::Item))
            .chain(TomeKind::ALL.map(Patch::Tome))
            .chain(STATS.map(Patch::Stat))
            .chain(POWERS.map(Patch::Power))
            .chain(Sign::ALL.map(Patch::Sign))
            .chain(SuitKind::ALL.map(Patch::Head))
            .chain(Face::ALL.map(Patch::Eyes))
            .chain(crate::input::Mark::ALL.map(Patch::Pad))
            .chain([true, false].map(|back| Patch::Glove { back }))
            .collect()
    }
}

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

const O: Vec2 = Vec2::ZERO;

// ------------------------------------------------------------------ the patch itself

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Round,
    Seal,
    Shield,
    Burst,
}

impl Shape {
    /// Its edge, about 47 units out.
    fn ring(self) -> Vec<Vec2> {
        let round = |f: &dyn Fn(f32) -> f32| (0..96).map(|i| i as f32 / 96.0 * std::f32::consts::TAU).map(|a| Vec2::from_angle(a) * f(a)).collect();
        match self {
            Shape::Round => round(&|_| 46.5),
            Shape::Seal => round(&|a| 45.6 + 2.0 * (a * 14.0).cos()),
            Shape::Burst => round(&|a| 43.5 + 4.6 * ((a * 9.0).cos().abs().powf(0.7) * 2.0 - 1.0)),
            Shape::Shield => pen("M0 -47 C12 -40 26 -38 41 -40 C48 -8 42 26 0 47.5 C-42 26 -48 -8 -41 -40 C-26 -38 -12 -40 0 -47 Z", 2.0).remove(0).pts,
        }
    }
}

fn shrink(ring: &[Vec2], k: f32) -> Rings {
    vec![ring.iter().map(|p| *p * k).collect()]
}

/// Satin stitch: threads across the rim, leaning a little, light over dark.
fn stitches(b: &mut Board, ring: &[Vec2], rim: Rgb) {
    let (light, dark) = (blend(rim, 0xFFFFFF, 0.42), blend(rim, INK, 0.34));
    let len: f32 = ring.windows(2).map(|w| w[0].distance(w[1])).sum();
    let n = (len / 6.6).round() as usize;
    let (mut i, mut run) = (0, 0.0);
    for k in 0..n {
        let want = len * k as f32 / n as f32;
        while i + 2 < ring.len() && run + ring[i].distance(ring[i + 1]) < want {
            run += ring[i].distance(ring[i + 1]);
            i += 1;
        }
        let next = ring[(i + 1) % ring.len()];
        let p = ring[i].lerp(next, (want - run) / ring[i].distance(next).max(1e-3));
        // the ring runs clockwise on screen, so inward is a quarter turn on from along
        let along = (ring[(i + 2) % ring.len()] - ring[(i + ring.len() - 1) % ring.len()]).normalize_or_zero();
        let into = along.perp();
        let (a, c) = (p + into * 2.2 + along * 2.3, p + into * 6.4 - along * 2.3);
        b.fill(&fatten(&[a, c], 1.75), dark);
        b.fill(&fatten(&[a + v(-0.7, -0.7), c + v(-0.7, -0.7)], 0.95), light);
    }
}

/// The blank patch: ink edge, a rim of satin stitch in one colour, the field in another.
fn blank(b: &mut Board, shape: Shape, rim: Rgb, field: Rgb) {
    let ring = shape.ring();
    b.fill(&shrink(&ring, 1.055), INK);
    b.fill(&shrink(&ring, 0.985), rim);
    stitches(b, &ring, rim);
    b.fill(&shrink(&ring, 0.835), INK);
    b.solid_by(&shrink(&ring, 0.785), thread(field, -0.75), blend(field, INK, 0.30), v(-5.0, -6.0));
}

/// A patch with a picture on it.
fn patch(b: &mut Board, shape: Shape, rim: Rgb, field: Rgb, art: impl FnOnce(&mut Board)) {
    blank(b, shape, rim, field);
    b.inked(3.0, INK, art);
}

/// The plain round badge a stat wears: no stitching, because nobody has ever seen a stitch at
/// 20 pixels.
fn badge(b: &mut Board, field: Rgb, art: impl FnOnce(&mut Board)) {
    b.fill(&disc(O, 48.0), INK);
    b.solid_by(&disc(O, 41.5), field, blend(field, INK, 0.22), v(-6.0, -7.0));
    b.inked(4.2, INK, art);
}

// ------------------------------------------------------------------ things that turn up on
// more than one patch, each about 64 units across round the origin

impl Board {
    /// Closed pen paths, filled in two tones.
    fn toon(&mut self, path: &str, lit: Rgb, shade: Rgb) {
        for r in pen(path, 2.0) {
            self.solid(&[r.pts], lit, shade);
        }
    }

    fn line(&mut self, path: &str, width: f32, c: Rgb) {
        self.draw(path, width, c);
    }

    /// Half size, somewhere: the small second thing on a patch.
    fn small(&mut self, x: f32, y: f32, k: f32, f: impl FnOnce(&mut Board)) {
        self.at(v(x, y), Vec2::splat(k), 0.0, |b| b.inked(3.6 , INK, f));
    }

    /// The glint every soft shape gets, upper left.
    fn glint(&mut self, x: f32, y: f32, k: f32) {
        self.at(v(x, y), Vec2::splat(k), 0.0, |b| b.line("M-7 5 C-7 -1 -3 -6 4 -7", 5.0, 0xFFFFFF));
    }
}

fn heart(b: &mut Board, lit: Rgb, shade: Rgb) {
    b.toon("M0 31 C-37 8 -40 -10 -34 -21 C-27 -33 -9 -32 0 -15 C9 -32 27 -33 34 -21 C40 -10 37 8 0 31 Z", lit, shade);
    b.glint(-19.0, -13.0, 1.0);
}

fn plate(b: &mut Board, lit: Rgb, shade: Rgb) {
    b.toon("M0 -32 C11 -26 21 -25 30 -26 C34 4 25 24 0 35 C-25 24 -34 4 -30 -26 C-21 -25 -11 -26 0 -32 Z", lit, shade);
}

fn bolt(b: &mut Board, lit: Rgb, shade: Rgb) {
    b.toon("M10 -36 L-22 6 L-4 6 L-12 36 L23 -9 L5 -9 Z", lit, shade);
}

fn drop(b: &mut Board, lit: Rgb, shade: Rgb) {
    b.toon("M0 -34 C15 -10 24 2 24 13 C24 26 13 34 0 34 C-13 34 -24 26 -24 13 C-24 2 -15 -10 0 -34 Z", lit, shade);
    b.glint(-11.0, 14.0, 0.9);
}

/// The word BONK, before anyone has said it.
fn bang(b: &mut Board, points: usize, lit: Rgb, shade: Rgb) {
    b.solid(&star(O, v(36.0, 21.0), points, 0.12), lit, shade);
}

fn gem(b: &mut Board, lit: Rgb, shade: Rgb) {
    b.toon("M-16 -28 L16 -28 L31 -8 L0 32 L-31 -8 Z", lit, shade);
    b.fill(&[vec![v(-16.0, -28.0), v(16.0, -28.0), v(10.0, -8.0), v(-10.0, -8.0)]], blend(lit, 0xFFFFFF, 0.55));
    b.fill(&[vec![v(-10.0, -8.0), v(10.0, -8.0), v(0.0, 32.0)]], blend(lit, 0xFFFFFF, 0.18));
}

fn coin(b: &mut Board, lit: Rgb, shade: Rgb, mark: impl FnOnce(&mut Board)) {
    b.solid(&disc(O, 31.0), lit, shade);
    b.fill(&fatten(&oval(O, Vec2::splat(23.5)).remove(0).into_iter().chain([v(23.5, 0.0)]).collect::<Vec<_>>(), 1.7), shade);
    mark(b);
    b.glint(-20.0, -17.0, 0.7);
}

fn moon(b: &mut Board, lit: Rgb, shade: Rgb) {
    b.toon("M13 -29 C-14 -35 -34 -14 -32 9 C-30 28 -8 39 15 30 C-5 23 -12 8 -8 -8 C-5 -19 4 -26 13 -29 Z", lit, shade);
}

fn spark(b: &mut Board, c: Rgb) {
    b.fill(&star(O, v(30.0, 9.0), 4, 0.0), c);
}

fn skull(b: &mut Board, lit: Rgb, shade: Rgb) {
    b.toon("M0 -32 C21 -32 32 -18 32 0 C32 11 26 16 20 19 L20 30 L-20 30 L-20 19 C-26 16 -32 11 -32 0 C-32 -18 -21 -32 0 -32 Z", lit, shade);
    for s in [-1.0, 1.0] {
        b.fill(&oval(v(13.0 * s, 0.0), v(8.5, 10.0)), INK);
    }
    b.line("M0 12 L0 15 | M-8 29 L-8 24 | M8 29 L8 24", 4.0, INK);
}

fn crown(b: &mut Board, lit: Rgb, shade: Rgb) {
    b.toon("M-29 24 L-35 -14 L-16 3 L0 -28 L16 3 L35 -14 L29 24 Z", lit, shade);
    b.fill(&slab(v(0.0, 20.0), v(28.0, 4.5), 1.0), shade);
    for (x, y) in [(-35.0, -16.0), (0.0, -30.0), (35.0, -16.0)] {
        b.fill(&disc(v(x, y), 5.0), CREAM);
    }
    b.fill(&oval(v(0.0, 7.0), v(5.0, 6.0)), PINK);
}

fn magnet(b: &mut Board, lit: Rgb) {
    b.line("M-20 -24 L-20 5 C-20 33 20 33 20 5 L20 -24", 18.0, lit);
    for s in [-1.0, 1.0] {
        b.fill(&slab(v(20.0 * s, -25.0), v(9.5, 8.0), 1.5), CREAM);
    }
    b.line("M-13 22 C-6 29 6 29 13 22", 3.5, blend(lit, INK, 0.4));
}

/// A moon boot, toe to the right.
fn boot(b: &mut Board, lit: Rgb, shade: Rgb, sole: Rgb) {
    b.toon("M-22 -30 L8 -30 L9 -6 C25 -2 34 6 34 20 L-22 20 Z", lit, shade);
    b.fill(&slab(v(-7.0, -28.0), v(17.5, 6.0), 4.5), CREAM);
    b.fill(&slab(v(6.0, 24.0), v(30.0, 7.0), 4.5), sole);
}

/// A feathered wing, root at the right.
fn wing(b: &mut Board, lit: Rgb, shade: Rgb) {
    b.toon("M24 4 C4 -4 -8 -18 -34 -22 C-32 -8 -30 0 -22 4 C-24 6 -26 8 -26 10 C-22 17 -16 20 -10 20 C-4 26 16 26 26 18 Z", lit, shade);
    b.line("M-20 3 C-10 4 0 4 8 8 | M-9 18 C-2 17 6 16 12 15", 3.2, shade);
}

fn clover(b: &mut Board, lit: Rgb, shade: Rgb) {
    b.line("M2 6 C6 18 6 26 0 35", 6.0, shade);
    for i in 0..4 {
        b.at(O, Vec2::ONE, std::f32::consts::FRAC_PI_2 * i as f32 + 0.785, |b| {
            b.toon("M0 -3 C-19 -12 -18 -30 -7 -30 C-3 -30 0 -27 0 -23 C0 -27 3 -30 7 -30 C18 -30 19 -12 0 -3 Z", lit, shade);
        });
    }
}

fn hourglass(b: &mut Board, sand: Rgb) {
    b.toon("M-20 -26 L20 -26 C20 -10 6 -6 6 0 C6 6 20 10 20 26 L-20 26 C-20 10 -6 6 -6 0 C-6 -6 -20 -10 -20 -26 Z", CREAM, CREAM_LOW);
    b.toon("M-13 -13 L13 -13 C10 -8 3 -5 0 -1 C-3 -5 -10 -8 -13 -13 Z", sand, sand);
    b.toon("M0 7 C5 12 15 14 16 24 L-16 24 C-15 14 -5 12 0 7 Z", sand, blend(sand, INK, 0.25));
    for y in [-29.0, 29.0] {
        b.solid(&slab(v(0.0, y), v(25.0, 5.5), 3.0), BARK, BARK_LOW);
    }
}

fn watch(b: &mut Board, rim: Rgb, rim_low: Rgb) {
    b.fill(&slab(v(0.0, -31.0), v(6.0, 7.0), 2.0), rim_low);
    b.line("M22 -22 L27 -27", 8.0, rim_low);
    b.solid(&disc(v(0.0, 4.0), 28.0), rim, rim_low);
    b.solid(&disc(v(0.0, 4.0), 20.0), CREAM, CREAM_LOW);
    b.line("M0 4 L0 -9 | M0 4 L9 9", 5.0, INK);
}

fn aim(b: &mut Board, c: Rgb, dot: Rgb) {
    b.fill(&fatten(&ring_of(22.0), 3.6), c);
    b.line("M0 -35 L0 -13 | M0 35 L0 13 | M-35 0 L-13 0 | M35 0 L13 0", 6.5, c);
    b.fill(&disc(O, 6.0), dot);
}

fn ring_of(r: f32) -> Vec<Vec2> {
    let mut p = oval(O, Vec2::splat(r)).remove(0);
    p.push(p[0]);
    p.push(p[1]);
    p
}

fn arrow(b: &mut Board, lit: Rgb, shade: Rgb) {
    b.toon("M35 0 L8 -27 L8 -11 L-32 -11 L-32 11 L8 11 L8 27 Z", lit, shade);
}

fn gear(b: &mut Board, lit: Rgb, shade: Rgb, hole: Rgb) {
    let n = 8;
    let ring: Vec<Vec2> = (0..n * 4)
        .map(|i| {
            let a = (i as f32 + 0.5) / (n * 4) as f32 * std::f32::consts::TAU;
            Vec2::from_angle(a) * if i % 4 < 2 { 33.0 } else { 24.0 }
        })
        .collect();
    b.solid(&[ring], lit, shade);
    b.fill(&disc(O, 9.5), hole);
}

fn flame(b: &mut Board, lit: Rgb, shade: Rgb, heart: Rgb) {
    b.toon("M2 -37 C6 -20 26 -10 25 13 C24 28 12 35 0 35 C-13 35 -25 27 -25 12 C-25 1 -17 -4 -15 -15 C-9 -12 -6 -9 -5 -5 C2 -14 3 -24 2 -37 Z", lit, shade);
    b.fill(&[pen("M2 -4 C5 6 14 10 13 20 C12 28 6 31 0 31 C-7 31 -13 27 -13 19 C-13 12 -7 9 -6 3 C-2 6 1 4 2 -4 Z", 2.0).remove(0).pts], heart);
}

fn ghost(b: &mut Board, lit: Rgb, shade: Rgb) {
    b.toon("M-25 31 L-25 -5 C-25 -40 25 -40 25 -5 L25 31 L13 22 L0 32 L-13 22 Z", lit, shade);
    for s in [-1.0, 1.0] {
        b.fill(&oval(v(9.5 * s, -8.0), v(4.8, 7.5)), INK);
    }
}

fn sun(b: &mut Board, lit: Rgb, shade: Rgb) {
    b.solid(&star(O, v(36.0, 24.0), 12, 0.0), shade, shade);
    b.solid(&disc(O, 22.0), lit, shade);
}

fn planet(b: &mut Board, r: f32, lit: Rgb, shade: Rgb) {
    b.solid_by(&disc(O, r), lit, shade, v(-0.24, -0.27) * r);
    for (x, y, k) in [(-0.38, -0.30, 0.24), (0.34, 0.18, 0.20), (-0.18, 0.46, 0.14), (0.30, -0.50, 0.11)] {
        b.fill(&oval(v(x, y) * r, v(k, k * 0.86) * r), blend(shade, lit, 0.35));
    }
}

fn chest(b: &mut Board, body: Rgb, body_low: Rgb, band: Rgb) {
    b.toon("M-32 -4 C-32 -26 -24 -30 -14 -30 L14 -30 C24 -30 32 -26 32 -4 Z", body, body_low);
    b.solid(&slab(v(0.0, 12.0), v(32.0, 17.0), 4.0), body, body_low);
    b.fill(&slab(v(0.0, -4.0), v(33.0, 4.5), 1.0), INK);
    for s in [-1.0, 1.0] {
        b.line(&format!("M{0} -27 L{0} -8 | M{0} 2 L{0} 27", 20.0 * s), 6.5, band);
    }
    b.solid(&slab(v(0.0, 1.0), v(9.0, 9.5), 3.0), band, blend(band, INK, 0.3));
    b.line("M0 -1 L0 4", 4.5, INK);
}

/// A helmet, face on, with somebody in it.
fn helmet(b: &mut Board, shell: Rgb, shell_low: Rgb, glass: Rgb, eyes: Rgb) {
    b.solid(&oval(v(0.0, -2.0), v(33.0, 31.0)), shell, shell_low);
    b.fill(&slab(v(0.0, 2.0), v(25.5, 18.5), 15.0), INK);
    b.fill(&slab(v(0.0, 2.0), v(22.0, 15.0), 12.0), glass);
    for s in [-1.0, 1.0] {
        b.fill(&oval(v(9.0 * s, 3.0), v(4.3, 7.6)), eyes);
    }
}

/// Goggles, wrapped round.
fn visor(b: &mut Board, glass: Rgb, glass_low: Rgb, rim: Rgb) {
    let path = "M-34 -13 C-20 -21 20 -21 34 -13 C37 5 31 17 17 17 C8 17 6 9 0 9 C-6 9 -8 17 -17 17 C-31 17 -37 5 -34 -13 Z";
    let ring = pen(path, 2.0).remove(0).pts;
    b.fill(&fatten(&ring, 4.0), rim);
    b.solid(&[ring], glass, glass_low);
    b.line("M-24 -7 L-16 -10 | M-23 2 L-20 1", 4.0, 0xFFFFFF);
}

fn battery(b: &mut Board, lit: Rgb, shade: Rgb) {
    b.fill(&slab(v(0.0, -30.0), v(8.0, 6.0), 2.0), STEEL);
    b.solid(&slab(v(0.0, 3.0), v(20.0, 30.0), 6.0), lit, shade);
    b.fill(&slab(v(0.0, -17.0), v(20.0, 5.0), 0.5), STEEL);
}

fn chip(b: &mut Board, lit: Rgb, shade: Rgb) {
    for i in -1..=1 {
        let k = 13.0 * i as f32;
        b.line(&format!("M{k} -34 L{k} 34 | M-34 {k} L34 {k}"), 5.5, GOLD);
    }
    b.solid(&slab(O, v(24.0, 24.0), 5.0), lit, shade);
}

fn turtle(b: &mut Board) {
    for (x, y) in [(-19.0, 21.0), (13.0, 21.0)] {
        b.solid(&slab(v(x, y), v(6.5, 8.0), 5.0), 0xA9C46C, SHELL_LOW);
    }
    b.line("M-31 14 L-37 19", 6.0, 0xA9C46C);
    b.toon("M20 12 C22 2 24 -8 32 -9 C41 -9 43 3 36 8 C31 11 28 16 24 18 Z", 0xA9C46C, SHELL_LOW);
    b.toon("M-33 15 C-33 -12 -18 -25 -3 -25 C13 -25 27 -12 27 15 Z", SHELL, SHELL_LOW);
    b.line("M-32 15 L27 15", 5.5, CREAM);
    b.line("M-10 -9 L4 -9 L11 1 L4 12 M-10 -9 L-17 1 L-10 12 | M-10 -9 L-15 -20 | M4 -9 L9 -20 | M11 1 L24 2 | M-17 1 L-30 2", 2.6, CREAM_LOW);
    b.fill(&disc(v(35.0, -2.0), 2.3), INK);
}

// ------------------------------------------------------------------ items

fn item(b: &mut Board, k: ItemKind) {
    use ItemKind::*;
    let r = Shape::Round;
    match k {
        SpaceBorgar => patch(b, r, SKY, DEEP, |b| {
            b.toon("M-32 -6 C-32 -28 -16 -34 0 -34 C16 -34 32 -28 32 -6 Z", GOLD, GOLD_LOW);
            for (x, y) in [(-14.0, -21.0), (0.0, -26.0), (13.0, -20.0), (-3.0, -14.0)] {
                b.fill(&oval(v(x, y), v(3.4, 2.4)), CREAM);
            }
            b.line("M-32 -1 C-24 7 -20 -4 -12 2 C-6 8 0 -3 7 2 C14 8 20 -3 32 1", 7.5, MINT);
            b.solid(&slab(v(0.0, 11.0), v(32.0, 6.5), 5.0), BARK, BARK_LOW);
            b.toon("M-31 20 L31 20 C31 30 24 33 14 33 L-14 33 C-24 33 -31 30 -31 20 Z", GOLD, GOLD_LOW);
        }),
        MoonCheese => patch(b, r, GOLD, PLUM, |b| {
            b.toon("M-34 18 L-34 -2 L22 -29 C31 -22 35 -12 35 -2 L35 18 Z", GOLD, GOLD_LOW);
            b.fill(&[vec![v(-34.0, -2.0), v(22.0, -29.0), v(35.0, -3.0)]], 0xFFE487);
            for (x, y, r) in [(-18.0, 9.0, 5.5), (3.0, 8.0, 7.5), (22.0, 6.0, 4.5), (13.0, -13.0, 4.0)] {
                b.solid_by(&oval(v(x, y), v(r, r * 0.9)), GOLD_LOW, BRASS, v(1.5, 2.0));
            }
        }),
        DuctTape => patch(b, r, STEEL, ROSE, |b| {
            b.toon("M10 23 L36 23 L33 27 L36 31 L10 34 Z", STEEL, STEEL_LOW);
            b.solid(&disc(v(-2.0, 0.0), 33.0), STEEL, STEEL_LOW);
            b.fill(&fatten(&oval(v(-2.0, 0.0), Vec2::splat(24.0)).remove(0), 1.4), STEEL_LOW);
            b.fill(&disc(v(-2.0, 0.0), 16.5), INK);
            b.fill(&disc(v(-2.0, 0.0), 13.0), BARK);
            b.fill(&disc(v(-2.0, 1.5), 10.5), ROSE);
        }),
        SlipperyVisor => patch(b, r, MINT, PINE, |b| {
            b.line("M-36 21 L-14 21 | M-28 30 L2 30 | M10 26 L32 26", 5.0, CREAM);
            b.at(v(2.0, -7.0), Vec2::ONE, -0.20, |b| visor(b, SKY, SKY_LOW, CREAM));
        }),
        ProteinPaste => patch(b, r, PINK, DEEP, |b| {
            b.at(v(1.0, 2.0), Vec2::ONE, 0.42, |b| {
                b.toon("M-20 34 L-15 -14 L15 -14 L20 34 Z", CREAM, CREAM_LOW);
                b.fill(&slab(v(0.0, 32.0), v(22.0, 4.0), 1.0), STEEL_LOW);
                b.solid(&slab(v(0.0, -19.0), v(8.0, 6.0), 2.0), PINK, PINK_LOW);
                b.line("M0 -28 C-10 -31 -6 -38 2 -36", 8.0, PINK);
                // a very small dumbbell
                b.line("M-8 12 L8 12", 4.0, PINK_LOW);
                for s in [-1.0, 1.0] {
                    b.fill(&slab(v(7.0 * s, 12.0), v(2.4, 8.0), 1.6), PINK_LOW);
                    b.fill(&slab(v(11.6 * s, 12.0), v(1.7, 5.0), 1.4), PINK_LOW);
                }
            });
        }),
        OverclockedCpu => patch(b, r, VIOLET, NIGHT, |b| {
            chip(b, VIOLET, VIOLET_LOW);
            b.small(0.0, 0.0, 0.62, |b| bolt(b, GOLD, GOLD_LOW));
        }),
        FishBowlHelmet => patch(b, r, SKY, NIGHT, |b| {
            b.solid(&disc(v(0.0, -1.0), 32.0), 0xBDEBFF, 0x8FD0F5);
            b.within(&disc(v(0.0, -1.0), 29.0), |b| b.solid(&slab(v(0.0, 24.0), v(40.0, 28.0), 1.0), SKY, SKY_LOW));
            b.toon("M-15 7 C-8 -5 8 -5 14 6 L24 -3 L23 18 L14 9 C8 19 -8 19 -15 7 Z", GOLD, GOLD_LOW);
            b.fill(&disc(v(-6.0, 5.0), 2.6), INK);
            b.fill(&slab(v(0.0, 31.0), v(20.0, 5.0), 2.5), STEEL);
            b.glint(-17.0, -17.0, 1.1);
        }),
        RocketBoots => patch(b, r, CREAM, NIGHT, |b| {
            b.at(v(-13.0, 25.0), v(0.55, 0.62), 3.14, |b| flame(b, GOLD, GOLD_LOW, CREAM));
            b.at(v(2.0, -8.0), Vec2::splat(0.92), -0.12, |b| boot(b, SKY, SKY_LOW, STEEL_LOW));
        }),
        TrampolineSoles => patch(b, r, MINT, ROSE, |b| {
            b.line("M-24 9 L22 14 L-22 21 L24 26 L-20 33", 5.0, STEEL);
            b.at(v(0.0, -13.0), Vec2::splat(0.86), 0.0, |b| boot(b, MINT, MINT_LOW, CREAM));
        }),
        MagnetBoots => patch(b, r, PINK, PINE, |b| {
            b.at(v(-7.0, -6.0), Vec2::splat(0.84), 0.0, |b| boot(b, GOLD, GOLD_LOW, CREAM));
            b.small(17.0, 14.0, 0.60, |b| b.at(O, Vec2::ONE, 0.62, |b| magnet(b, PINK)));
        }),
        LuckyMeteorite => patch(b, r, VIOLET, NIGHT, |b| {
            b.line("M22 -30 L34 -36 | M29 -18 L37 -22", 5.0, VIOLET);
            b.toon("M-18 -25 L8 -30 L27 -14 L30 10 L14 29 L-12 30 L-30 12 L-30 -10 Z", 0x9A8FC4, 0x5F5490);
            b.small(-1.0, 1.0, 0.72, |b| clover(b, MINT, MINT_LOW));
        }),
        SpaceCreditCard => patch(b, r, GOLD, PINE, |b| {
            b.at(O, Vec2::ONE, -0.20, |b| {
                b.solid(&slab(O, v(34.0, 23.0), 6.0), VIOLET, VIOLET_LOW);
                b.fill(&slab(v(0.0, -11.0), v(34.0, 5.0), 0.5), INK);
                b.solid(&slab(v(-19.0, 7.0), v(8.0, 6.5), 2.0), GOLD, GOLD_LOW);
                b.line("M0 13 L8 13 | M14 13 L24 13", 4.5, CREAM);
                b.fill(&star(v(21.0, 3.0), v(6.5, 3.0), 5, 0.0), CREAM);
            });
        }),
        GoldenAntenna => patch(b, r, GOLD, NIGHT, |b| {
            b.toon("M-20 34 L20 34 L12 22 L-12 22 Z", STEEL, STEEL_LOW);
            b.line("M0 24 L0 -14", 6.5, GOLD);
            b.line("M-11 -3 L11 -3 | M-7 8 L7 8", 4.5, GOLD_LOW);
            b.line("M-14 -10 C-22 -18 -22 -28 -14 -36 | M14 -10 C22 -18 22 -28 14 -36 | M-24 -3 C-37 -16 -37 -31 -26 -42 | M24 -3 C37 -16 37 -31 26 -42", 5.0, CREAM);
            b.solid(&disc(v(0.0, -23.0), 8.5), GOLD, GOLD_LOW);
        }),
        StarChart => patch(b, r, SKY, PLUM, |b| {
            b.at(O, Vec2::ONE, 0.10, |b| {
                b.solid(&slab(O, v(28.0, 26.0), 1.5), CREAM, CREAM_LOW);
                for y in [-28.0, 28.0] {
                    b.solid(&slab(v(0.0, y), v(33.0, 5.5), 5.0), BARK, BARK_LOW);
                }
                b.line("M-18 12 L-8 -10 L7 -3 L19 -14 M7 -3 L12 13", 2.8, VIOLET_LOW);
                for (x, y, r) in [(-18.0, 12.0, 5.5), (-8.0, -10.0, 7.0), (7.0, -3.0, 5.5), (19.0, -14.0, 7.5), (12.0, 13.0, 6.0)] {
                    b.fill(&star(v(x, y), v(r, r * 0.46), 5, 0.0), GOLD_LOW);
                }
            });
        }),
        LaserSight => patch(b, r, PINK, NIGHT, |b| aim(b, CREAM, PINK)),
        HeavyPayload => patch(b, r, STEEL, ROSE, |b| {
            b.line("M-13 -12 C-17 -36 17 -36 13 -12", 8.0, STEEL);
            b.toon("M-14 -14 L14 -14 C30 -4 34 12 28 32 L-28 32 C-34 12 -30 -4 -14 -14 Z", 0x565A92, 0x34366B);
            b.solid(&star(v(0.0, 11.0), v(15.0, 8.0), 8, 0.0), GOLD, GOLD_LOW);
        }),
        ExtraBattery => patch(b, r, MINT, DEEP, |b| {
            b.at(O, Vec2::ONE, 0.16, |b| {
                battery(b, MINT, MINT_LOW);
                b.line("M-9 10 L9 10 | M0 1 L0 19", 6.5, CREAM);
            });
        }),
        SplitterChip => patch(b, r, GOLD, PLUM, |b| {
            b.solid(&slab(v(-15.0, 0.0), v(18.0, 20.0), 4.0), PINK, PINK_LOW);
            b.line("M-35 -10 L-32 -10 | M-35 0 L-32 0 | M-35 10 L-32 10", 4.5, GOLD);
            b.line("M-14 0 L2 0 L26 -24 | M2 0 L28 0 | M2 0 L26 24", 5.5, CREAM);
            for (x, y, a) in [(27.0, -25.0, -0.78), (32.0, 0.0, 0.0), (27.0, 25.0, 0.78)] {
                b.at(v(x, y), Vec2::ONE, a, |b| b.fill(&[vec![v(8.0, 0.0), v(-6.0, -9.0), v(-6.0, 9.0)]], CREAM));
            }
        }),
        CursedMoonRock => patch(b, r, 0x8C5BD6, INK, |b| {
            b.toon("M-20 -25 L6 -31 L27 -17 L32 8 L16 29 L-13 31 L-32 13 L-31 -9 Z", 0xB7B3D8, 0x6D6A9C);
            for s in [-1.0, 1.0] {
                b.fill(&oval(v(11.0 * s, -3.0), v(7.5, 8.5)), INK);
                b.fill(&disc(v(11.0 * s, -1.0), 3.0), PINK);
            }
            b.line("M-13 16 L-7 12 L-1 17 L5 12 L12 16", 4.2, INK);
            b.line("M4 -31 L-1 -22 L5 -17", 3.0, INK);
        }),
        ThornPlating => patch(b, r, STEEL, PINE, |b| {
            for i in 0..8 {
                b.at(O, Vec2::ONE, i as f32 * 0.785 + 0.39, |b| b.fill(&[vec![v(-8.0, -22.0), v(0.0, -39.0), v(8.0, -22.0)]], CREAM));
            }
            b.at(O, Vec2::splat(0.80), 0.0, |b| plate(b, STEEL, STEEL_LOW));
            b.line("M0 -18 L0 20 | M-17 -4 L17 -4", 5.0, STEEL_LOW);
        }),
        VampireVisor => patch(b, r, PINK, INK, |b| {
            b.at(v(0.0, -8.0), Vec2::splat(0.96), 0.0, |b| visor(b, 0x7A2E7E, 0x4B1D58, PINK));
            b.fill(&[vec![v(-17.0, 13.0), v(-5.0, 13.0), v(-11.0, 33.0)]], CREAM);
            b.fill(&[vec![v(17.0, 13.0), v(5.0, 13.0), v(11.0, 33.0)]], CREAM);
        }),
        CaffeineIv => patch(b, r, BARK, MINT_LOW, |b| {
            b.line("M0 20 L0 31 C0 38 12 38 14 32", 4.0, CREAM);
            b.line("M0 -36 L0 -28", 5.0, STEEL);
            b.toon("M-22 -28 L22 -28 C26 -10 20 8 6 20 L-6 20 C-20 8 -26 -10 -22 -28 Z", CREAM, CREAM_LOW);
            b.toon("M-22 -8 C-12 -3 8 -13 22 -8 C20 4 14 12 5 17 L-5 17 C-14 12 -20 4 -22 -8 Z", BARK, BARK_LOW);
            b.line("M-9 -20 L-3 -20 M0 -20 L9 -20", 4.0, STEEL_LOW);
        }),
        OrbitalYoYo => patch(b, r, VIOLET, DEEP, |b| {
            b.line("M-26 14 C-38 -14 -8 -36 17 -23", 3.6, CREAM);
            b.at(v(-7.0, 9.0), Vec2::ONE, 0.0, |b| planet(b, 17.0, STEEL, STEEL_LOW));
            b.at(v(20.0, -18.0), Vec2::ONE, 0.6, |b| {
                b.solid(&oval(v(-6.0, 0.0), v(8.0, 15.0)), PINK, PINK_LOW);
                b.solid(&oval(v(6.0, 0.0), v(8.0, 15.0)), PINK, PINK_LOW);
            });
        }),
        CometTail => patch(b, r, GOLD, NIGHT, |b| {
            b.toon("M10 -20 C-12 -22 -28 -8 -40 10 C-28 4 -24 6 -22 8 C-30 14 -34 22 -37 30 C-24 22 -16 22 -10 24 C-8 28 -10 32 -12 36 C6 30 24 16 26 2 Z", GOLD, GOLD_LOW);
            b.toon("M12 -12 C-2 -12 -12 -2 -22 10 C-10 8 -6 10 -4 16 C6 14 16 10 20 2 Z", PINK, PINK_LOW);
            b.solid(&disc(v(16.0, -13.0), 16.0), CREAM, CREAM_LOW);
        }),
        TheOverheat => patch(b, r, PINK, NIGHT, |b| {
            b.at(v(9.0, 1.0), v(0.92, 0.98), 0.0, |b| flame(b, PINK, PINK_LOW, GOLD));
            b.line("M-17 -27 L-17 12", 15.0, CREAM);
            b.solid(&disc(v(-17.0, 20.0), 13.5), PINK, PINK_LOW);
            b.line("M-17 -22 L-17 18", 6.5, PINK);
            b.line("M-11 -18 L-7 -18 | M-11 -8 L-7 -8 | M-11 2 L-7 2", 3.0, INK);
        }),
        DownhillMomentum => {
            blank(b, r, MINT, DEEP);
            b.within(&disc(O, 36.3), |b| {
                let hill = pen("M-48 -12 C-24 -10 -2 18 48 22 L48 48 L-48 48 Z", 2.0).remove(0).pts;
                b.fill(&fatten(&hill, 3.0), INK);
                b.solid(&[hill], STEEL, STEEL_LOW);
            });
            b.inked(3.0, INK, |b| {
                b.line("M-31 -23 L-17 -19 | M-22 -33 L-7 -28", 5.0, CREAM);
                b.at(v(8.0, -7.0), Vec2::splat(0.74), 0.52, |b| {
                    b.toon("M-32 14 C-32 -14 -16 -26 0 -26 C16 -26 32 -14 32 14 Z", SHELL, SHELL_LOW);
                    b.line("M-8 -10 L7 -10 L14 1 L8 12 M-8 -10 L-15 1 L-8 12 | M-8 -10 L-13 -20 | M7 -10 L12 -20", 3.4, CREAM_LOW);
                    b.line("M-32 14 L32 14", 8.0, CREAM);
                });
            });
        }
        SecondAstronaut => patch(b, r, CREAM, PLUM, |b| {
            b.at(v(13.0, -9.0), Vec2::splat(0.66), 0.14, |b| helmet(b, 0xB6A2FF, VIOLET, VIOLET_LOW, 0xE9E2FF));
            b.at(v(-10.0, 9.0), Vec2::splat(0.78), -0.08, |b| b.inked(3.6, INK, |b| helmet(b, CREAM, CREAM_LOW, NIGHT, GOLD)));
        }),
        EncirclementBonus => patch(b, r, VIOLET, PINE, |b| {
            for i in 0..6 {
                b.at(O, Vec2::ONE, i as f32 * 1.0472 + 0.5236, |b| {
                    b.solid(&[vec![v(0.0, -17.5), v(-9.5, -27.0), v(-4.5, -27.0), v(-4.5, -37.0), v(4.5, -37.0), v(4.5, -27.0), v(9.5, -27.0)]], 0xB6A2FF, VIOLET);
                });
            }
            b.at(O, Vec2::splat(0.40), 0.0, |b| helmet(b, CREAM, CREAM_LOW, NIGHT, GOLD));
        }),
        IcarusBoots => patch(b, r, SKY, BRASS, |b| {
            b.at(v(19.0, -21.0), Vec2::splat(0.44), 0.0, |b| sun(b, 0xFFE487, GOLD));
            b.at(v(8.0, 5.0), Vec2::splat(0.80), -0.18, |b| boot(b, SKY, SKY_LOW, SKY_LOW));
            b.small(-14.0, -1.0, 0.82, |b| wing(b, CREAM, CREAM_LOW));
        }),
        AntiGravBoots => patch(b, r, GOLD, PLUM, |b| {
            b.at(v(-1.0, -12.0), Vec2::splat(0.80), 0.0, |b| boot(b, VIOLET, VIOLET_LOW, MINT));
            b.line("M-22 22 L-1 14 L20 22 | M-16 33 L-1 27 L14 33", 5.0, MINT);
        }),
        LittleBlackHole => patch(b, r, GOLD, NIGHT, |b| {
            b.at(O, Vec2::ONE, -0.45, |b| {
                b.solid(&oval(O, v(38.0, 17.0)), PINK, VIOLET);
                b.fill(&oval(O, v(28.0, 10.0)), GOLD);
            });
            b.fill(&disc(O, 17.0), INK);
            b.at(O, Vec2::ONE, -0.45, |b| b.line("M-29 6 C-14 15 14 15 29 6", 5.5, GOLD));
            b.line("M-9 -11 C-4 -14 4 -14 9 -11", 2.8, VIOLET);
        }),
        DeadMansTether => patch(b, r, GOLD, DEEP, |b| {
            // a lifebelt, on a line
            b.line("M22 22 C30 30 34 24 40 32", 5.0, GOLD);
            let ring = ring_of(22.0);
            b.fill(&fatten(&ring, 9.5), CREAM_LOW);
            b.fill(&fatten(&ring.iter().map(|p| *p + v(-1.4, -1.6)).collect::<Vec<_>>(), 7.8), CREAM);
            for i in 0..4 {
                let a = i as f32 * 1.5708 + 0.785;
                let edge = |r: f32, w: f32| (0..=6).map(move |k| Vec2::from_angle(a + w * (k as f32 / 3.0 - 1.0)) * r);
                let band: Vec<Vec2> = edge(31.0, 0.30).chain(edge(13.0, -0.30)).collect();
                b.fill(&[band], if i == 0 { PINK_LOW } else { PINK });
            }
            b.fill(&fatten(&ring_of(13.2), 0.9), INK);
        }),
        CrackedHelmet => patch(b, r, 0x8C5BD6, INK, |b| {
            helmet(b, PINK, PINK_LOW, NIGHT, CREAM);
            b.line("M10 -32 L3 -20 L13 -12 L4 0 L15 10 L9 20", 3.4, INK);
            b.line("M4 0 L-6 4 | M13 -12 L22 -13", 2.8, INK);
        }),
        StaticRadio => patch(b, r, 0x8C5BD6, INK, |b| {
            b.line("M12 -14 L25 -37", 4.5, STEEL);
            b.fill(&disc(v(25.0, -37.0), 4.5), PINK);
            b.solid(&slab(v(0.0, 7.0), v(34.0, 22.0), 6.0), MINT, MINT_LOW);
            b.solid(&disc(v(-14.0, 8.0), 13.5), CREAM, CREAM_LOW);
            b.line("M-23 8 L-19 8 L-17 1 L-13 15 L-10 5 L-8 8 L-5 8", 2.8, INK);
            b.fill(&slab(v(17.0, 1.0), v(11.0, 5.0), 2.0), INK);
            b.fill(&disc(v(10.0, 17.0), 4.2), GOLD);
            b.fill(&disc(v(23.0, 17.0), 4.2), GOLD);
        }),
        WidowsRing => patch(b, r, 0x8C5BD6, INK, |b| {
            b.fill(&fatten(&oval(v(0.0, 11.0), Vec2::splat(20.0)).remove(0).into_iter().chain([v(20.0, 11.0)]).collect::<Vec<_>>(), 4.6), GOLD);
            b.at(v(0.0, -17.0), Vec2::splat(0.58), 0.0, |b| gem(b, VIOLET, VIOLET_LOW));
            b.line("M0 14 L0 22", 2.4, CREAM);
            b.fill(&oval(v(0.0, 26.0), v(4.6, 5.6)), CREAM);
            b.line("M-9 21 L-4 25 L-10 29 | M9 21 L4 25 L10 29", 2.2, CREAM);
        }),
        SignalFlare => patch(b, r, 0x8C5BD6, INK, |b| {
            b.at(v(-10.0, 14.0), Vec2::ONE, 0.62, |b| {
                b.solid(&slab(v(0.0, 6.0), v(8.0, 22.0), 2.0), PINK, PINK_LOW);
                b.fill(&slab(v(0.0, 8.0), v(8.0, 3.5), 0.5), CREAM);
            });
            b.fill(&star(v(10.0, -15.0), v(27.0, 10.0), 8, 0.2), GOLD);
            b.fill(&star(v(10.0, -15.0), v(15.0, 6.0), 8, 0.6), 0xFFFFFF);
        }),
        DevouredSunShard => patch(b, r, 0x8C5BD6, INK, |b| {
            sun(b, GOLD, GOLD_LOW);
            b.fill(&disc(v(17.0, -13.0), 21.0), INK);
            for (x, y) in [(3.0, 2.0), (-3.0, -13.0), (13.0, 9.0)] {
                b.fill(&disc(v(x, y), 6.4), INK);
            }
        }),
        BoomerangInsurance => patch(b, r, GOLD, DEEP, |b| {
            b.at(v(-5.0, 0.0), Vec2::ONE, -0.08, |b| {
                b.solid(&slab(O, v(23.0, 30.0), 2.0), CREAM, CREAM_LOW);
                b.line("M-14 -18 L6 -18 | M-14 -9 L14 -9 | M-14 0 L10 0", 3.6, STEEL_LOW);
            });
            b.small(10.0, 13.0, 0.66, |b| {
                b.line("M-28 20 C-26 -8 0 -28 28 -26", 17.0, MINT);
                b.line("M-27 18 C-25 -6 -2 -24 26 -25", 4.0, CREAM);
            });
        }),
        AntipodeBlink => patch(b, r, SKY, PLUM, |b| {
            planet(b, 21.0, STEEL, STEEL_LOW);
            b.line("M0 -18 L0 -12 | M0 -4 L0 4 | M0 12 L0 18", 5.0, MINT);
            for y in [-29.0, 29.0] {
                b.at(v(0.0, y), Vec2::splat(0.44), 0.0, |b| b.inked(4.5, INK, |b| spark(b, MINT)));
            }
        }),
    }
}

// ------------------------------------------------------------------ tomes

fn tome(b: &mut Board, k: TomeKind) {
    use TomeKind::*;
    let s = Shape::Shield;
    match k {
        Damage => patch(b, s, GOLD, ROSE, |b| {
            bang(b, 9, GOLD, GOLD_LOW);
            b.line("M0 -13 L0 3 | M0 13 L0 13", 8.5, INK);
        }),
        Health => patch(b, s, CREAM, PINE, |b| heart(b, PINK, PINK_LOW)),
        Agility => patch(b, s, SKY, NIGHT, |b| {
            b.line("M-37 -4 L-24 -4 | M-39 8 L-24 8 | M-35 20 L-22 20", 4.5, CREAM);
            b.at(v(6.0, 0.0), Vec2::splat(0.88), 0.0, |b| boot(b, SKY, SKY_LOW, CREAM));
        }),
        Cooldown => patch(b, s, MINT, DEEP, |b| watch(b, MINT, MINT_LOW)),
        Precision => patch(b, s, PINK, NIGHT, |b| {
            for (r, c) in [(31.0, CREAM), (22.0, PINK), (13.0, CREAM), (5.5, PINK)] {
                b.fill(&disc(O, r), c);
            }
            b.line("M0 0 L28 -28", 4.6, BARK);
            b.fill(&[vec![v(24.0, -30.0), v(38.0, -40.0), v(38.0, -26.0), v(30.0, -22.0)]], MINT);
        }),
        Golden => patch(b, s, GOLD, PLUM, |b| {
            for (i, y) in [23.0, 12.0, 1.0].into_iter().enumerate() {
                b.solid(&slab(v([-3.0, 3.0, -1.0][i], y), v(24.0, 7.5), 6.0), GOLD, GOLD_LOW);
                b.line(&format!("M{} {y} L{} {y}", -10.0, 8.0), 2.6, GOLD_LOW);
            }
            b.at(v(0.0, -17.0), Vec2::splat(0.62), 0.0, |b| b.inked(4.0, INK, |b| coin(b, GOLD, GOLD_LOW, |b| b.fill(&star(O, v(15.0, 7.0), 5, 0.0), CREAM))));
        }),
        Xp => patch(b, s, MINT, NIGHT, |b| gem(b, MINT, MINT_LOW)),
        Cursed => patch(b, s, 0x8C5BD6, INK, |b| skull(b, CREAM, CREAM_LOW)),
        Orbit => patch(b, s, SKY, PLUM, |b| {
            b.line("M-30 14 C-44 24 -30 26 -6 14 C24 0 44 -22 30 -24", 5.0, GOLD);
            planet(b, 21.0, SKY, SKY_LOW);
            b.line("M30 -24 C38 -26 36 -14 16 0 M-30 14 C-36 20 -30 24 -14 18", 5.0, GOLD);
            b.fill(&disc(v(31.0, -22.0), 7.0), CREAM);
        }),
        Encirclement => patch(b, s, VIOLET, DEEP, |b| {
            for i in 0..6 {
                b.at(O, Vec2::ONE, i as f32 * 1.047, |b| {
                    b.solid(&oval(v(0.0, -25.0), v(9.0, 8.0)), VIOLET, VIOLET_LOW);
                    b.fill(&disc(v(-3.0, -23.0), 1.9), INK);
                    b.fill(&disc(v(3.0, -23.0), 1.9), INK);
                });
            }
            b.solid(&disc(O, 9.5), CREAM, CREAM_LOW);
        }),
        Nightfall => patch(b, s, SKY, INK, |b| {
            b.at(v(-3.0, 0.0), Vec2::splat(0.95), 0.0, |b| moon(b, CREAM, CREAM_LOW));
            b.at(v(17.0, -10.0), Vec2::splat(0.36), 0.0, |b| spark(b, SKY));
            b.at(v(14.0, 15.0), Vec2::splat(0.24), 0.0, |b| spark(b, SKY));
        }),
        Gravity => patch(b, s, STEEL, PLUM, |b| {
            b.line("M-36 20 C-20 20 -16 32 0 32 C16 32 20 20 36 20", 5.0, STEEL);
            b.at(v(0.0, -4.0), Vec2::splat(0.82), 1.5708, |b| arrow(b, MINT, MINT_LOW));
        }),
        Swarm => patch(b, s, MINT, PINE, |b| {
            for (x, y, k, a) in [(-15.0, -13.0, 0.52, -0.3), (15.0, -8.0, 0.60, 0.2), (-5.0, 15.0, 0.66, 0.0)] {
                b.at(v(x, y), Vec2::splat(k), a, |b| {
                    b.inked(4.0, INK, |b| {
                        b.fill(&oval(v(-15.0, -11.0), v(15.0, 9.0)), CREAM);
                        b.fill(&oval(v(15.0, -11.0), v(15.0, 9.0)), CREAM);
                        b.solid(&oval(v(0.0, 6.0), v(15.0, 20.0)), GOLD, GOLD_LOW);
                        b.line("M-14 2 L14 2 | M-13 13 L13 13", 5.0, INK);
                    })
                });
            }
        }),
        Salvage => patch(b, s, STEEL, BRASS, |b| {
            gear(b, STEEL, STEEL_LOW, BRASS);
            b.small(11.0, 13.0, 0.60, |b| coin(b, GOLD, GOLD_LOW, |b| b.fill(&star(O, v(15.0, 7.0), 5, 0.0), CREAM)));
        }),
        Ricochet => patch(b, s, PINK, DEEP, |b| {
            b.line("M-32 25 L32 25", 6.0, STEEL);
            b.line("M-14 14 L-23 9 | M4 13 L13 7", 3.6, GOLD);
            b.line("M-27 -24 L-5 15 L14 -16", 7.5, CREAM);
            b.at(v(18.0, -22.0), Vec2::ONE, -1.02, |b| b.solid(&[vec![v(13.0, 0.0), v(-7.0, -13.0), v(-7.0, 13.0)]], PINK, PINK_LOW));
        }),
        Momentum => patch(b, s, CREAM, DEEP, |b| {
            b.line("M-38 -12 L-14 -18 | M-39 2 L-16 2 | M-36 16 L-12 20", 5.0, SKY);
            b.solid(&disc(v(9.0, 1.0), 23.0), CREAM, 0xA9C9E8);
            b.line("M0 -8 C4 -14 14 -14 18 -8 M4 10 C10 16 20 12 22 4", 3.4, 0xA9C9E8);
        }),
        Vampirism => patch(b, s, PINK, INK, |b| {
            b.toon(
                "M0 -11 L-4 -13 L-9 -24 L-13 -10 C-20 -18 -30 -20 -39 -14 C-33 -7 -34 2 -35 12 C-29 7 -23 8 -18 15 C-14 10 -9 12 -7 20 L0 29 \
                 L7 20 C9 12 14 10 18 15 C23 8 29 7 35 12 C34 2 33 -7 39 -14 C30 -20 20 -18 13 -10 L9 -24 L4 -13 Z",
                VIOLET, VIOLET_LOW,
            );
            for s in [-1.0, 1.0] {
                b.fill(&oval(v(4.6 * s, -3.0), v(2.8, 3.8)), CREAM);
                b.fill(&[vec![v(1.2 * s, 5.0), v(6.4 * s, 5.0), v(3.8 * s, 12.5)]], CREAM);
            }
        }),
        Elite => patch(b, s, GOLD, NIGHT, |b| crown(b, GOLD, GOLD_LOW)),
        Banishment => patch(b, s, VIOLET, ROSE, |b| {
            b.at(v(0.0, 0.0), Vec2::ONE, 0.10, |b| b.solid(&slab(O, v(20.0, 27.0), 4.0), CREAM, CREAM_LOW));
            b.fill(&fatten(&ring_of(25.0), 4.0), VIOLET);
            b.line("M-17 -17 L17 17", 8.0, VIOLET);
        }),
        Duplication => patch(b, s, MINT, PLUM, |b| {
            b.at(v(9.0, -9.0), Vec2::ONE, 0.10, |b| b.solid(&slab(O, v(17.0, 20.0), 4.0), MINT_LOW, PINE));
            b.small(-8.0, 8.0, 1.0, |b| {
                b.solid(&slab(O, v(17.0, 20.0), 4.0), MINT, MINT_LOW);
                b.line("M-7 0 L7 0 | M0 -7 L0 7", 5.5, CREAM);
            });
        }),
        Horizon => patch(b, s, GOLD, PLUM, |b| {
            b.within(&[Shape::Shield.ring().into_iter().map(|p| p * 0.78).collect()], |b| {
                b.at(v(0.0, -4.0), Vec2::splat(0.86), 0.0, |b| sun(b, GOLD, GOLD_LOW));
                b.solid(&disc(v(0.0, 56.0), 54.0), SKY, SKY_LOW);
            });
        }),
        Static => patch(b, s, STEEL, INK, |b| {
            b.line("M-12 -34 L0 -22 L12 -34", 4.5, STEEL);
            b.solid(&slab(v(0.0, 4.0), v(31.0, 25.0), 7.0), BARK, BARK_LOW);
            b.fill(&slab(v(-5.0, 4.0), v(20.0, 18.0), 6.0), 0x4B4F86);
            b.within(&slab(v(-5.0, 4.0), v(20.0, 18.0), 6.0), |b| {
                // snow
                for i in 0..46 {
                    let (x, y) = ((i * 37 % 41) as f32 - 25.0, (i * 23 % 37) as f32 - 14.0);
                    b.fill(&slab(v(x, y), v(2.6, 1.3), 0.4), if i % 3 == 0 { CREAM } else { STEEL_LOW });
                }
            });
            b.fill(&disc(v(22.0, -7.0), 4.0), GOLD);
            b.fill(&disc(v(22.0, 6.0), 4.0), CREAM);
        }),
        Ascension => patch(b, s, CREAM, PINE, |b| {
            for sx in [-1.0, 1.0] {
                b.at(v(15.0 * sx, 0.0), v(-0.66 * sx, 0.66) * v(-1.0, 1.0), 0.0, |b| wing(b, CREAM, CREAM_LOW));
            }
            b.at(v(0.0, -3.0), Vec2::splat(0.80), -1.5708, |b| b.inked(3.6, INK, |b| arrow(b, GOLD, GOLD_LOW)));
        }),
    }
}

// ------------------------------------------------------------------ stats

fn stat(b: &mut Board, k: StatKind) {
    use StatKind::*;
    // a sign in the corner: what is done to the thing in the middle
    let mark = |b: &mut Board, path: &str, c: Rgb| b.at(v(22.0, 21.0), Vec2::ONE, 0.0, |b| b.inked(4.2, INK, |b| b.line(path, 8.0, c)));
    const PLUS: &str = "M-9 0 L9 0 | M0 -9 L0 9";
    const DOWN: &str = "M0 -10 L0 8 | M-9 0 L0 10 L9 0";
    let star5 = |b: &mut Board, c: Rgb| b.fill(&star(O, v(15.0, 7.0), 5, 0.0), c);
    match k {
        MaxHp => badge(b, PINE, |b| b.at(v(0.0, 1.0), Vec2::splat(0.88), 0.0, |b| heart(b, PINK, PINK_LOW))),
        Regen => badge(b, PINE, |b| {
            b.at(v(-4.0, -3.0), Vec2::splat(0.80), 0.0, |b| heart(b, PINK, PINK_LOW));
            mark(b, PLUS, MINT);
        }),
        MaxHpMult => badge(b, INK, |b| {
            b.at(v(0.0, 1.0), Vec2::splat(0.88), 0.0, |b| heart(b, 0xB6A2FF, VIOLET_LOW));
            b.line("M2 -17 L-6 -4 L6 4 L-2 20", 4.5, INK);
        }),
        Shield => badge(b, NIGHT, |b| b.at(O, Vec2::splat(0.86), 0.0, |b| plate(b, SKY, SKY_LOW))),
        Armor => badge(b, DEEP, |b| {
            b.at(O, Vec2::splat(0.86), 0.0, |b| plate(b, STEEL, STEEL_LOW));
            b.line("M0 -20 L0 20 | M-18 -5 L18 -5", 5.5, STEEL_LOW);
        }),
        DamageTaken => badge(b, INK, |b| {
            b.at(O, Vec2::splat(0.86), 0.0, |b| plate(b, STEEL, STEEL_LOW));
            b.line("M4 -26 L-5 -8 L7 2 L-3 26", 5.5, INK);
        }),
        Evasion => badge(b, PLUM, |b| {
            b.line("M-32 -10 L-22 -10 | M-34 3 L-22 3 | M-32 16 L-22 16", 5.0, CREAM);
            b.at(v(6.0, 0.0), Vec2::splat(0.80), 0.10, |b| ghost(b, CREAM, CREAM_LOW));
        }),
        Lifesteal => badge(b, INK, |b| b.at(v(0.0, -1.0), Vec2::splat(0.86), 0.0, |b| drop(b, PINK, PINK_LOW))),
        Thorns => badge(b, PINE, |b| {
            for i in 0..8 {
                b.at(O, Vec2::ONE, i as f32 * 0.785, |b| b.fill(&[vec![v(-8.0, -14.0), v(0.0, -35.0), v(8.0, -14.0)]], CREAM));
            }
            b.solid(&disc(O, 17.0), MINT, MINT_LOW);
        }),
        Damage => badge(b, ROSE, |b| b.at(O, Vec2::splat(0.92), 0.0, |b| bang(b, 8, GOLD, GOLD_LOW))),
        CritChance => badge(b, NIGHT, |b| b.at(O, Vec2::splat(0.90), 0.0, |b| aim(b, CREAM, PINK))),
        CritDamage => badge(b, NIGHT, |b| {
            b.at(O, Vec2::splat(0.92), 0.0, |b| bang(b, 8, PINK, PINK_LOW));
            b.at(O, Vec2::splat(0.52), 0.0, |b| aim(b, CREAM, CREAM));
        }),
        AttackSpeed => badge(b, DEEP, |b| b.at(v(0.0, -2.0), Vec2::splat(0.90), 0.0, |b| watch(b, GOLD, GOLD_LOW))),
        Projectiles => badge(b, PLUM, |b| {
            for (x, y) in [(-16.0, 10.0), (0.0, -14.0), (16.0, 10.0)] {
                b.solid(&disc(v(x, y), 11.5), GOLD, GOLD_LOW);
            }
        }),
        ProjSpeed => badge(b, DEEP, |b| {
            b.line("M-32 -10 L-14 -10 | M-34 10 L-14 10", 5.5, CREAM);
            b.at(v(6.0, 0.0), Vec2::splat(0.78), 0.0, |b| arrow(b, GOLD, GOLD_LOW));
        }),
        Size => badge(b, PINE, |b| {
            b.line("M-22 -22 L22 22 M-22 22 L22 -22", 7.0, CREAM);
            b.line("M-25 -9 L-25 -25 L-9 -25 | M25 -9 L25 -25 L9 -25 | M-25 9 L-25 25 L-9 25 | M25 9 L25 25 L9 25", 7.0, CREAM);
            b.solid(&disc(O, 11.0), MINT, MINT_LOW);
        }),
        Duration => badge(b, NIGHT, |b| b.at(O, Vec2::splat(0.84), 0.0, |b| hourglass(b, GOLD))),
        EliteDamage => badge(b, ROSE, |b| b.at(v(0.0, 2.0), Vec2::splat(0.84), 0.0, |b| crown(b, GOLD, GOLD_LOW))),
        EliteLoot => badge(b, PINE, |b| {
            b.at(v(0.0, -10.0), Vec2::splat(0.62), 0.0, |b| crown(b, GOLD, GOLD_LOW));
            b.small(0.0, 18.0, 0.50, |b| chest(b, BARK, BARK_LOW, GOLD));
        }),
        EliteDamageTaken => badge(b, INK, |b| {
            b.at(v(0.0, 5.0), Vec2::splat(0.78), 0.0, |b| plate(b, STEEL, STEEL_LOW));
            b.small(0.0, -11.0, 0.52, |b| crown(b, GOLD, GOLD_LOW));
        }),
        Knockback => badge(b, BRASS, |b| {
            b.line("M27 -24 L27 24", 8.0, CREAM);
            b.at(v(-7.0, 0.0), Vec2::splat(0.74), 0.0, |b| arrow(b, CREAM, CREAM_LOW));
        }),
        MoveSpeed => badge(b, DEEP, |b| b.at(v(-1.0, 1.0), Vec2::splat(0.86), 0.0, |b| boot(b, SKY, SKY_LOW, CREAM))),
        ExtraJumps => badge(b, PINE, |b| b.line("M-19 8 L0 -10 L19 8 | M-19 26 L0 8 L19 26 | M-19 -10 L0 -28 L19 -10", 8.0, CREAM)),
        JumpHeight => badge(b, PINE, |b| {
            b.line("M-24 28 L24 28", 7.0, CREAM);
            b.at(v(0.0, -7.0), Vec2::splat(0.72), -1.5708, |b| arrow(b, MINT, MINT_LOW));
        }),
        FallSpeed => badge(b, PLUM, |b| {
            b.line("M-24 28 L24 28", 7.0, CREAM);
            b.at(v(0.0, -8.0), Vec2::splat(0.72), 1.5708, |b| arrow(b, 0xB6A2FF, VIOLET));
        }),
        Luck => badge(b, NIGHT, |b| b.at(v(0.0, -1.0), Vec2::splat(0.92), 0.0, |b| clover(b, MINT, MINT_LOW))),
        Difficulty => badge(b, INK, |b| b.at(v(0.0, 1.0), Vec2::splat(0.84), 0.0, |b| skull(b, CREAM, CREAM_LOW))),
        PickupRange => badge(b, NIGHT, |b| b.at(v(0.0, 1.0), Vec2::splat(0.86), 0.0, |b| magnet(b, PINK))),
        XpGain => badge(b, NIGHT, |b| b.at(O, Vec2::splat(0.88), 0.0, |b| gem(b, MINT, MINT_LOW))),
        GoldGain => badge(b, PLUM, |b| b.at(O, Vec2::splat(0.94), 0.0, |b| coin(b, GOLD, GOLD_LOW, |b| star5(b, CREAM)))),
        SilverGain => badge(b, DEEP, |b| b.at(O, Vec2::splat(0.94), 0.0, |b| coin(b, STEEL, STEEL_LOW, |b| b.at(O, Vec2::splat(0.42), 0.0, |b| moon(b, 0xFFFFFF, CREAM))))),
        StaticSilver => badge(b, INK, |b| {
            b.at(v(-5.0, -3.0), Vec2::splat(0.82), 0.0, |b| coin(b, STEEL, STEEL_LOW, |b| b.at(O, Vec2::splat(0.42), 0.0, |b| moon(b, 0xFFFFFF, CREAM))));
            b.small(18.0, 16.0, 0.50, |b| bolt(b, GOLD, GOLD_LOW));
        }),
        ChestDiscount => badge(b, PINE, |b| {
            b.at(v(-2.0, -3.0), Vec2::splat(0.78), 0.0, |b| chest(b, BARK, BARK_LOW, GOLD));
            mark(b, DOWN, GOLD);
        }),
        Orbit => badge(b, PLUM, |b| {
            b.line("M-28 12 C-40 22 -26 22 -4 11 C22 -1 38 -20 27 -21", 5.0, GOLD);
            planet(b, 17.0, SKY, SKY_LOW);
            b.line("M27 -21 C35 -22 32 -11 13 1", 5.0, GOLD);
            b.fill(&disc(v(28.0, -20.0), 7.5), CREAM);
        }),
        CrowdDamage => badge(b, ROSE, |b| {
            for i in 0..6 {
                b.fill(&disc(Vec2::from_angle(i as f32 * 1.047 + 0.52) * 25.0, 7.5), 0xB6A2FF);
            }
            b.solid(&disc(O, 11.0), GOLD, GOLD_LOW);
        }),
        NightDamage => badge(b, INK, |b| b.at(v(2.0, 0.0), Vec2::splat(0.88), 0.0, |b| moon(b, CREAM, CREAM_LOW))),
        Flashlight => badge(b, NIGHT, |b| {
            b.at(O, Vec2::ONE, -0.5, |b| {
                b.fill(&[vec![v(2.0, -9.0), v(33.0, -22.0), v(33.0, 22.0), v(2.0, 9.0)]], 0xFFE487);
                b.solid(&slab(v(-17.0, 0.0), v(15.0, 7.5), 3.0), STEEL, STEEL_LOW);
                b.solid(&slab(v(0.0, 0.0), v(6.0, 12.0), 3.0), STEEL, STEEL_LOW);
            });
        }),
        ProcRate => badge(b, PLUM, |b| {
            b.line("M-22 -8 C-16 -28 16 -28 23 -9 | M22 8 C16 28 -16 28 -23 9", 7.0, CREAM);
            b.fill(&[vec![v(32.0, -12.0), v(12.0, -8.0), v(25.0, 5.0)]], CREAM);
            b.fill(&[vec![v(-32.0, 12.0), v(-12.0, 8.0), v(-25.0, -5.0)]], CREAM);
            b.at(O, Vec2::splat(0.34), 0.0, |b| bolt(b, GOLD, GOLD_LOW));
        }),
        Ricochet => badge(b, DEEP, |b| {
            b.line("M-30 24 L30 24", 6.0, CREAM);
            b.line("M-25 -20 L-4 13 L15 -14", 7.0, PINK);
            b.at(v(19.0, -19.0), Vec2::ONE, -0.96, |b| b.fill(&[vec![v(10.0, 0.0), v(-6.0, -11.0), v(-6.0, 11.0)]], PINK));
        }),
        MomentumDamage => badge(b, DEEP, |b| {
            b.line("M-33 -10 L-14 -14 | M-34 3 L-15 3 | M-31 16 L-12 18", 5.0, SKY);
            b.solid(&disc(v(8.0, 1.0), 20.0), CREAM, 0xA9C9E8);
        }),
        VisorBoost => badge(b, INK, |b| {
            b.at(v(0.0, -5.0), Vec2::splat(0.86), 0.0, |b| visor(b, PINK, PINK_LOW, CREAM));
            b.fill(&[vec![v(-14.0, 13.0), v(-4.0, 13.0), v(-9.0, 28.0)]], CREAM);
            b.fill(&[vec![v(14.0, 13.0), v(4.0, 13.0), v(9.0, 28.0)]], CREAM);
        }),
        ExtraBanishes => badge(b, ROSE, |b| {
            b.fill(&fatten(&ring_of(22.0), 4.5), CREAM);
            b.line("M-15 -15 L15 15", 8.5, CREAM);
        }),
        ExtraRefreshes => badge(b, DEEP, |b| refresh(b, CREAM)),
        RefreshDiscount => badge(b, PINE, |b| {
            b.at(v(-3.0, -3.0), Vec2::splat(0.86), 0.0, |b| refresh(b, CREAM));
            mark(b, DOWN, GOLD);
        }),
        FreeMicrowave => badge(b, NIGHT, |b| b.at(O, Vec2::splat(0.86), 0.0, microwave)),
        DupeKeepGrade => badge(b, PLUM, |b| {
            b.solid(&slab(v(8.0, -7.0), v(16.0, 18.0), 4.0), MINT_LOW, PINE);
            b.small(-7.0, 7.0, 1.0, |b| b.solid(&slab(O, v(16.0, 18.0), 4.0), MINT, MINT_LOW));
            b.at(v(-7.0, 7.0), Vec2::splat(0.8), 0.0, |b| star5(b, CREAM));
        }),
        HorizonCollect => badge(b, PLUM, |b| {
            b.at(v(0.0, -4.0), Vec2::splat(0.74), 0.0, |b| sun(b, GOLD, GOLD_LOW));
            b.within(&disc(O, 38.0), |b| b.solid(&disc(v(0.0, 50.0), 46.0), SKY, SKY_LOW));
        }),
        StaticDamageTaken => badge(b, INK, |b| {
            b.at(v(-3.0, 0.0), Vec2::splat(0.82), 0.0, |b| plate(b, STEEL, STEEL_LOW));
            b.small(10.0, 4.0, 0.62, |b| bolt(b, GOLD, GOLD_LOW));
        }),
        EvoSlots => badge(b, PLUM, evolution),
        EvoDamage => badge(b, ROSE, |b| {
            b.at(O, Vec2::splat(0.94), 0.0, |b| bang(b, 9, GOLD, GOLD_LOW));
            b.at(v(0.0, -1.0), Vec2::splat(0.52), -1.5708, |b| b.inked(4.2, INK, |b| arrow(b, CREAM, CREAM_LOW)));
        }),
    }
}

// ------------------------------------------------------------------ signs and power-ups

fn refresh(b: &mut Board, c: Rgb) {
    b.line("M20 -14 C10 -30 -24 -26 -26 2 C-26 26 6 34 21 15", 8.5, c);
    b.fill(&[vec![v(30.0, -28.0), v(28.0, -3.0), v(7.0, -13.0)]], c);
}

fn evolution(b: &mut Board) {
    b.at(v(0.0, -7.0), Vec2::splat(0.74), -1.5708, |b| arrow(b, GOLD, GOLD_LOW));
    b.fill(&star(v(-22.0, 18.0), v(9.0, 4.2), 5, 0.0), CREAM);
    b.fill(&star(v(22.0, 18.0), v(9.0, 4.2), 5, 0.0), CREAM);
}

fn microwave(b: &mut Board) {
    b.solid(&slab(v(0.0, 2.0), v(35.0, 24.0), 5.0), CREAM, CREAM_LOW);
    b.fill(&slab(v(-7.0, 2.0), v(21.0, 16.0), 3.0), INK);
    b.fill(&oval(v(-7.0, 9.0), v(14.0, 5.0)), GOLD);
    b.fill(&slab(v(-7.0, 3.0), v(8.0, 6.0), 2.0), GOLD_LOW);
    for (y, c) in [(-10.0, MINT), (0.0, STEEL_LOW), (9.0, STEEL_LOW)] {
        b.fill(&disc(v(25.0, y), 3.6), c);
    }
}

fn power(b: &mut Board, k: PowerupKind) {
    match k {
        PowerupKind::Damage2x => patch(b, Shape::Burst, GOLD, ROSE, |b| {
            bang(b, 9, GOLD, GOLD_LOW);
            b.small(0.0, 0.0, 1.0, |b| b.line("M-19 -6 C-19 -19 -1 -20 -2 -7 C-3 2 -18 7 -19 15 L0 15 | M8 0 L21 15 M21 0 L8 15", 7.0, CREAM));
        }),
        PowerupKind::Magnet => patch(b, Shape::Burst, SKY, NIGHT, |b| b.at(v(0.0, 1.0), Vec2::splat(0.96), 0.0, |b| magnet(b, PINK))),
        PowerupKind::Speed => patch(b, Shape::Burst, MINT, DEEP, |b| b.at(O, Vec2::splat(0.96), 0.12, |b| bolt(b, GOLD, GOLD_LOW))),
    }
}

/// Coins, and things standing about on the planet: no frame, a fatter ink line.
fn sign(b: &mut Board, s: Sign) {
    let bare = |b: &mut Board, k: f32, f: &dyn Fn(&mut Board)| b.inked(5.0, INK, |b| b.at(O, Vec2::splat(k), 0.0, f));
    match s {
        Sign::Gold => bare(b, 1.32, &|b| coin(b, GOLD, GOLD_LOW, |b| b.fill(&star(v(0.0, 1.0), v(16.0, 7.6), 5, 0.0), CREAM))),
        Sign::Silver => bare(b, 1.32, &|b| coin(b, STEEL, STEEL_LOW, |b| b.at(v(2.0, 0.0), Vec2::splat(0.46), 0.0, |b| moon(b, 0xFFFFFF, CREAM)))),
        Sign::Bonk => bare(b, 1.16, &|b| {
            b.solid(&star(O, v(38.0, 25.0), 9, 0.1), CREAM, CREAM_LOW);
            b.solid(&star(O, v(26.0, 16.0), 9, 0.4), GOLD, GOLD_LOW);
            b.line("M0 -12 L0 3 | M0 12 L0 12", 8.0, INK);
        }),
        Sign::Xp => bare(b, 1.25, &|b| gem(b, MINT, MINT_LOW)),
        Sign::Oxygen => patch(b, Shape::Round, MINT, DEEP, |b| {
            // the tank off his back
            b.line("M0 -27 L0 -34 L14 -34", 5.0, STEEL);
            b.solid(&slab(v(0.0, 5.0), v(17.0, 29.0), 14.0), MINT, MINT_LOW);
            b.fill(&slab(v(0.0, 6.0), v(17.0, 9.0), 0.5), CREAM);
            b.fill(&fatten(&oval(v(-5.0, 6.0), v(4.2, 4.8)).remove(0), 1.4), INK);
            b.line("M5 3 C7 1 10 3 8 6 L5 10 L10 10", 2.6, INK);
        }),
        Sign::Clock => patch(b, Shape::Round, SKY, NIGHT, |b| watch(b, SKY, SKY_LOW)),
        Sign::Evolution => patch(b, Shape::Seal, GOLD, PLUM, evolution),
        Sign::Refresh => patch(b, Shape::Round, SKY, DEEP, |b| refresh(b, CREAM)),
        Sign::Banish => patch(b, Shape::Round, VIOLET, ROSE, |b| {
            b.fill(&fatten(&ring_of(24.0), 4.2), CREAM);
            b.line("M-17 -17 L17 17", 8.4, CREAM);
        }),
        Sign::Skip => patch(b, Shape::Round, GOLD, BRASS, |b| b.line("M-22 -19 L-3 0 L-22 19 | M1 -19 L20 0 L1 19", 9.0, CREAM)),
        Sign::Comet => patch(b, Shape::Round, VIOLET, NIGHT, |b| {
            b.toon("M10 -22 C-10 -20 -26 -6 -38 14 C-26 8 -20 8 -16 12 C-22 18 -26 26 -28 34 C-10 26 16 18 26 0 Z", 0xB6A2FF, VIOLET);
            b.solid(&disc(v(15.0, -13.0), 17.0), CREAM, CREAM_LOW);
        }),
        Sign::Radio => patch(b, Shape::Round, SKY, NIGHT, |b| {
            b.line("M0 4 L0 30 | M-14 32 L14 32", 6.0, STEEL);
            b.line("M-13 -9 C-19 -15 -19 -23 -13 -29 | M13 -9 C19 -15 19 -23 13 -29 | M-23 -2 C-34 -13 -34 -26 -24 -36 | M23 -2 C34 -13 34 -26 24 -36", 5.0, CREAM);
            b.solid(&disc(v(0.0, -12.0), 9.0), GOLD, GOLD_LOW);
        }),
        Sign::Static => patch(b, Shape::Round, STEEL, INK, |b| b.line("M-34 4 L-24 4 L-18 -16 L-10 22 L-2 -28 L6 18 L13 -10 L19 8 L24 2 L34 2", 5.0, CREAM)),
        Sign::Sos => patch(b, Shape::Round, GOLD, NIGHT, |b| {
            b.at(v(0.0, 8.0), Vec2::splat(0.84), 0.0, |b| {
                b.toon("M-32 16 C-32 -14 -16 -26 0 -26 C16 -26 32 -14 32 16 Z", SHELL, SHELL_LOW);
                b.line("M-31 16 L31 16", 7.0, CREAM);
                b.line("M-7 -9 L7 -9 L14 3 L7 14 M-7 -9 L-14 3 L-7 14", 2.8, CREAM_LOW);
            });
            b.line("M0 -20 L0 -31 | M-14 -18 L-20 -27 | M14 -18 L20 -27", 5.0, GOLD);
        }),
        Sign::Lock => patch(b, Shape::Round, STEEL, NIGHT, |b| {
            b.line("M-13 0 L-13 -11 C-13 -29 13 -29 13 -11 L13 0", 7.5, STEEL);
            b.solid(&slab(v(0.0, 12.0), v(22.0, 17.0), 5.0), GOLD, GOLD_LOW);
            b.line("M0 9 L0 17", 6.5, INK);
        }),
        Sign::Daily => patch(b, Shape::Round, PINK, DEEP, |b| {
            b.solid(&slab(v(0.0, 3.0), v(28.0, 27.0), 5.0), CREAM, CREAM_LOW);
            b.solid(&slab(v(0.0, -16.0), v(28.0, 8.0), 4.0), PINK, PINK_LOW);
            b.line("M-13 -28 L-13 -18 | M13 -28 L13 -18", 5.0, STEEL);
            b.fill(&star(v(0.0, 11.0), v(14.0, 6.6), 5, 0.0), GOLD_LOW);
        }),
        Sign::Turtle => patch(b, Shape::Round, SHELL, DEEP, |b| b.at(v(-1.0, 1.0), Vec2::splat(0.90), 0.0, turtle)),
        Sign::Rocket => patch(b, Shape::Round, CREAM, NIGHT, |b| {
            b.at(O, Vec2::ONE, 0.6, |b| {
                b.at(v(0.0, 29.0), v(0.42, 0.42), 3.14, |b| flame(b, GOLD, GOLD_LOW, CREAM));
                b.toon("M-10 8 L-23 24 L-10 22 Z M10 8 L23 24 L10 22 Z", PINK, PINK_LOW);
                b.toon("M0 -37 C15 -24 16 2 11 22 L-11 22 C-16 2 -15 -24 0 -37 Z", CREAM, CREAM_LOW);
                b.solid(&disc(v(0.0, -9.0), 7.0), SKY, SKY_LOW);
            });
        }),
        Sign::Flag => patch(b, Shape::Round, MINT, NIGHT, |b| {
            b.line("M-16 -31 L-16 33", 5.5, STEEL);
            b.toon("M-14 -30 C-2 -36 8 -24 28 -29 L28 -3 C8 2 -2 -10 -14 -4 Z", MINT, MINT_LOW);
        }),
        // white where the danger colour goes: whoever shows it tints it
        Sign::Boss => bare(b, 1.18, &|b| {
            b.toon("M-20 -14 C-36 -16 -38 -30 -34 -38 C-28 -28 -20 -28 -8 -26 Z", CREAM, CREAM_LOW);
            b.toon("M20 -14 C36 -16 38 -30 34 -38 C28 -28 20 -28 8 -26 Z", CREAM, CREAM_LOW);
            b.toon("M0 -30 C24 -30 32 -14 32 4 C32 24 18 34 0 34 C-18 34 -32 24 -32 4 C-32 -14 -24 -30 0 -30 Z", 0xFFFFFF, 0xC9C9D8);
            b.toon("M-25 -7 L-4 2 C-6 12 -22 12 -25 -7 Z M25 -7 L4 2 C6 12 22 12 25 -7 Z", INK, INK);
            b.line("M-16 22 L-9 17 L-3 23 L3 17 L9 23 L16 18", 4.5, INK);
        }),
        Sign::Elite => bare(b, 1.18, &|b| crown(b, 0xFFFFFF, 0xC9C9D8)),
        Sign::Chest => bare(b, 1.14, &|b| chest(b, BARK, BARK_LOW, GOLD)),
        Sign::Cache => bare(b, 1.14, &|b| chest(b, GOLD, GOLD_LOW, CREAM)),
        Sign::Cage => bare(b, 1.12, &|b| {
            b.fill(&fatten(&oval(v(0.0, -34.0), v(6.0, 6.0)).remove(0), 1.8), STEEL);
            b.toon("M-28 -6 C-28 -30 28 -30 28 -6 L28 30 L-28 30 Z", NIGHT, INK);
            b.at(v(0.0, 6.0), Vec2::splat(0.50), 0.0, |b| helmet(b, 0xB6A2FF, VIOLET, NIGHT, CREAM));
            b.line("M-27 -5 C-26 -28 26 -28 27 -5 | M-27 -6 L-27 30 | M-13 -20 L-13 30 | M0 -24 L0 30 | M13 -20 L13 30 | M27 -6 L27 30 | M-31 31 L31 31 | M-28 -5 L28 -5", 4.0, STEEL);
        }),
        Sign::Door => bare(b, 1.14, &|b| {
            b.toon("M-26 36 L-26 -20 C-26 -33 -16 -39 0 -39 C16 -39 26 -33 26 -20 L26 36 Z", CREAM, CREAM_LOW);
            b.toon("M-18 36 L-18 -17 C-18 -27 -11 -32 0 -32 C11 -32 18 -27 18 -17 L18 36 Z", 0x35A873, 0x1F7A52);
            b.fill(&disc(v(0.0, -12.0), 11.5), GOLD_LOW);
            b.fill(&disc(v(0.0, -12.0), 8.4), 0xFFF3C0);
            b.line("M0 -21 L0 -3 M-9 -12 L9 -12", 2.4, GOLD_LOW);
            b.fill(&disc(v(12.0, 9.0), 3.4), GOLD);
            b.fill(&slab(v(0.0, 26.0), v(8.5, 7.5), 2.0), 0x175E3F);
        }),
        Sign::Vendor => bare(b, 1.14, &|b| {
            b.toon("M-29 35 C-29 12 -20 5 0 5 C20 5 29 12 29 35 Z", PLUM, NIGHT);
            b.fill(&[vec![v(-9.0, 8.0), v(9.0, 8.0), v(0.0, 24.0)]], INK);
            b.solid_by(&oval(v(0.0, -5.0), v(19.0, 17.0)), 0xA9C46C, SHELL_LOW, v(-2.0, -3.0));
            b.fill(&slab(v(-8.8, -7.0), v(9.0, 5.6), 3.0), INK);
            b.fill(&slab(v(8.8, -7.0), v(9.0, 5.6), 3.0), INK);
            b.line("M-13 -9 L-9 -10 | M5 -9 L9 -10", 2.6, SKY);
            b.toon("M-8 3 C-3 6 5 6 11 1 C10 9 -4 12 -8 3 Z", CREAM, CREAM);
            b.solid(&slab(v(0.0, -18.0), v(34.0, 5.0), 4.0), BARK, BARK_LOW);
            b.toon("M-19 -20 C-19 -39 -6 -35 0 -32 C6 -35 19 -39 19 -20 Z", BARK, BARK_LOW);
            b.fill(&slab(v(0.0, -22.0), v(19.0, 3.0), 0.5), GOLD);
        }),
        Sign::Shrine => bare(b, 1.14, &|b| {
            b.line("M-30 27 C-14 36 14 36 30 27", 5.0, MINT);
            b.toon("M-15 28 L-10 -10 L10 -10 L15 28 Z", STEEL, STEEL_LOW);
            b.at(v(0.0, -20.0), Vec2::splat(0.52), 0.0, |b| gem(b, MINT, MINT_LOW));
        }),
        Sign::Greed => bare(b, 1.14, &|b| {
            b.toon("M-24 30 L-18 6 L18 6 L24 30 Z", STEEL, STEEL_LOW);
            b.at(v(0.0, -13.0), Vec2::splat(0.72), 0.0, |b| coin(b, GOLD, GOLD_LOW, |b| b.at(v(0.0, 1.0), Vec2::splat(0.46), 0.0, |b| skull(b, CREAM, CREAM_LOW))));
        }),
        Sign::Vacuum => bare(b, 1.14, &|b| {
            b.toon("M-24 30 L-18 10 L18 10 L24 30 Z", STEEL, STEEL_LOW);
            b.at(v(0.0, -11.0), Vec2::splat(0.74), 0.0, |b| magnet(b, SKY));
        }),
        Sign::Moai => bare(b, 1.12, &|b| {
            b.toon("M-18 -36 L18 -36 L22 -14 L20 14 L24 34 L-22 34 L-22 12 L-24 -14 Z", STEEL, STEEL_LOW);
            b.fill(&slab(v(-9.0, -11.0), v(7.0, 5.0), 1.0), INK);
            b.fill(&slab(v(11.0, -11.0), v(7.0, 5.0), 1.0), INK);
            b.toon("M-3 -20 L6 -20 L10 10 L-8 10 Z", STEEL, STEEL_LOW);
            b.line("M-21 -19 L20 -19", 5.0, STEEL_LOW);
            b.line("M-9 22 L12 22", 5.0, INK);
        }),
        Sign::Microwave => bare(b, 1.14, &microwave),
        Sign::Hoop => {
            b.fill(&fatten(&ring_of(43.2), 6.4), INK);
            b.fill(&fatten(&ring_of(43.4), 4.0), 0xE4E4E8);
            stitches(b, &Shape::Round.ring(), 0xE4E4E8);
        }
        Sign::Pocket => patch(b, Shape::Shield, VIOLET, NIGHT, |b| {
            b.at(v(-5.0, -5.0), Vec2::ONE, -0.12, |b| {
                b.solid(&slab(v(0.0, 0.0), v(21.0, 26.0), 4.0), VIOLET, VIOLET_LOW);
                b.line("M-14 -25 L-14 25", 4.0, VIOLET_LOW);
                b.fill(&slab(v(5.0, -9.0), v(10.0, 5.5), 2.0), CREAM);
            });
            b.inked(4.0, INK, |b| b.line("M17 6 L17 32 M4 19 L30 19", 8.5, GOLD));
        }),
        Sign::Lunch => bare(b, 1.12, &|b| {
            b.inked(4.0, INK, |b| b.line("M-12 -12 C-12 -30 12 -30 12 -12", 6.0, BARK));
            b.solid(&slab(v(0.0, 9.0), v(34.0, 23.0), 7.0), PINK, PINK_LOW);
            b.line("M-33 0 L33 0", 2.6, PINK_LOW);
            for x in [-19.0, 19.0] {
                b.solid(&slab(v(x, 1.0), v(4.0, 6.0), 1.5), GOLD, GOLD_LOW);
            }
            // (a sticker. She has a sheet of them)
            b.fill(&disc(v(0.0, 15.0), 13.0), CREAM);
            b.at(v(-1.0, 16.0), Vec2::splat(0.30), -0.1, turtle);
        }),
        Sign::Pointer => b.inked(6.0, INK, |b| b.toon("M0 -30 C6 -30 9 -26 12 -20 L31 16 C35 25 28 31 20 28 L0 19 L-20 28 C-28 31 -35 25 -31 16 L-12 -20 C-9 -26 -6 -30 0 -30 Z", 0xFFFFFF, 0xC9C9D8)),
        Sign::Sky(k) => sky(b, k),
    }
}

/// What the sky is doing (`events`).
fn sky(b: &mut Board, k: EventKind) {
    let r = Shape::Round;
    match k {
        // a black hole with a ring of fire round it, and the one diamond
        EventKind::Eclipse => patch(b, r, GOLD, NIGHT, |b| {
            b.fill(&star(O, v(36.0, 24.0), 16, 0.2), GOLD_LOW);
            b.fill(&disc(O, 26.5), CREAM);
            b.fill(&disc(O, 22.0), INK);
            b.fill(&star(v(17.0, -17.0), v(16.0, 5.0), 4, 0.0), 0xFFFFFF);
        }),
        EventKind::Stars => patch(b, r, SKY, NIGHT, |b| {
            b.line("M-29 -23 L-2 4 | M-8 -31 L9 -14 | M-33 0 L-17 16", 5.0, SKY);
            b.solid(&star(v(12.0, 13.0), v(23.0, 11.0), 5, 0.3), GOLD, GOLD_LOW);
        }),
        // the wall, leaning forward
        EventKind::Storm => patch(b, r, BRASS, 0x8E4E33, |b| {
            b.toon("M-33 25 C-40 9 -31 1 -23 2 C-27 -13 -11 -21 -3 -14 C1 -31 26 -31 26 -13 C38 -10 36 6 28 7 C35 13 33 22 27 25 Z", CREAM, CREAM_LOW);
            b.line("M-20 13 C-9 7 -4 16 6 10 | M-6 -1 C3 -6 8 2 18 -4", 4.0, BRASS);
        }),
        // three turns of it, and somebody's hat
        EventKind::Devils => patch(b, r, CREAM, 0x8E4E33, |b| {
            b.line("M-27 -7 C-14 2 14 2 27 -8 | M-19 7 C-8 14 10 14 19 6 | M-10 20 C-3 25 7 25 11 19 | M-2 32 L4 32", 7.0, CREAM);
            b.at(v(4.0, -21.0), Vec2::splat(0.62), 0.22, |b| {
                b.solid(&slab(v(0.0, 3.0), v(33.0, 5.0), 4.0), BARK, BARK_LOW);
                b.toon("M-19 1 C-19 -22 -6 -17 0 -14 C6 -17 19 -22 19 1 Z", BARK, BARK_LOW);
            });
        }),
        EventKind::Bloom => patch(b, r, PINK, PLUM, |b| {
            b.toon("M-7 4 L7 4 L11 31 L-11 31 Z", CREAM, CREAM_LOW);
            b.toon("M-29 7 C-31 -21 31 -21 29 7 C12 13 -12 13 -29 7 Z", PINK, PINK_LOW);
            for (x, y, r) in [(-14.0, -1.0, 4.6), (1.0, -7.0, 5.4), (15.0, 0.0, 4.0)] {
                b.fill(&disc(v(x, y), r), CREAM);
            }
            for (x, y, r) in [(-19.0, -24.0, 3.2), (-2.0, -31.0, 3.8), (17.0, -25.0, 3.0)] {
                b.fill(&disc(v(x, y), r), MINT);
            }
        }),
        // somebody, a long way off
        EventKind::Whiteout => patch(b, r, STEEL, STEEL_LOW, |b| {
            b.at(v(0.0, 8.0), Vec2::splat(0.72), 0.0, |b| {
                b.solid(&disc(v(0.0, -21.0), 14.0), CREAM, CREAM);
                b.toon("M-15 -8 L15 -8 L18 16 L10 16 L11 38 L2 38 L0 20 L-2 38 L-11 38 L-10 16 L-18 16 Z", CREAM, CREAM);
            });
            b.line("M-29 -12 L-21 -12 | M-24 6 L-19 6 | M19 -17 L27 -17 | M22 2 L30 2 | M-27 21 L-20 21 | M18 20 L25 20", 3.4, 0xFFFFFF);
        }),
        // ---- PEBBLE (P15) ----
        // a hand bell, and somebody who means it
        EventKind::Recess => patch(b, r, GOLD, PLUM, |b| {
            b.at(v(2.0, 1.0), Vec2::splat(0.98), 0.30, |b| {
                b.solid(&slab(v(0.0, -23.0), v(5.5, 11.0), 4.0), BARK, BARK_LOW);
                b.toon("M-9 -12 L9 -12 C12 4 17 11 23 17 L-23 17 C-17 11 -12 4 -9 -12 Z", GOLD, GOLD_LOW);
                b.solid(&slab(v(0.0, 18.5), v(25.0, 3.6), 3.0), GOLD, GOLD_LOW);
                b.fill(&disc(v(5.0, 25.5), 5.6), BRASS);
            });
            b.line("M-33 -6 C-37 3 -36 12 -31 19 | M31 -14 C36 -7 37 1 34 9", 4.2, CREAM);
        }),
        // the marble, and what is not on it any more
        EventKind::Hiccups => patch(b, r, PINK, NIGHT, |b| {
            b.fill(&disc(v(0.0, 38.0), 30.0), PINK);
            b.line("M-26 24 C-12 12 10 12 26 25", 6.0, CREAM);
            for (x, y, s, a) in [(-18.0, -8.0, 0.82, -0.35), (4.0, -19.0, 1.0, 0.18), (22.0, -4.0, 0.74, 0.5)] {
                b.at(v(x, y), Vec2::splat(s), a, |b| {
                    b.solid(&disc(v(0.0, 0.0), 9.5), MINT, PINE);
                    b.fill(&disc(v(-3.2, -1.5), 2.4), INK);
                    b.fill(&disc(v(3.2, -1.5), 2.4), INK);
                    b.line("M-7 9 L-10 15 | M7 9 L10 15", 3.6, MINT);
                });
            }
            b.line("M-19 14 L-19 7 | M4 8 L4 1 | M22 16 L22 10", 3.4, 0xFFFFFF);
        }),
    }
}

/// The frame a weapon's portrait is set in, before the portrait (`still::weapon`) goes on.
fn weapon_blank(b: &mut Board, k: WeaponKind) {
    use WeaponKind::*;
    let base = k.evolved_from().unwrap_or(k);
    let (rim, field) = match base {
        Wrench => (SKY, NIGHT),
        LaserPistol => (PINK, DEEP),
        RivetGun => (GOLD, PLUM),
        Kunai => (VIOLET, PINE),
        Boomerang => (MINT, PLUM),
        MiningLaser => (GOLD, DEEP),
        Drones => (SKY, ROSE),
        Tesla => (VIOLET, NIGHT),
        RocketPod => (CREAM, ROSE),
        CryoVent => (SKY, PLUM),
        MeatballComet => (GOLD, PINE),
        StaticCling => (PINK, NIGHT),
        RicochetDisc => (MINT, NIGHT),
        SonicWhoopee => (PINK, PINE),
        CosmonautsBell => (GOLD, NIGHT),
        _ => (VIOLET, DEEP),
    };
    if k.is_evolution() {
        blank(b, Shape::Seal, GOLD, field);
        // rays behind the grown-up version
        b.within(&disc(O, 36.0), |b| {
            for i in 0..12 {
                b.at(O, Vec2::ONE, i as f32 * 0.5236, |b| b.fill(&[vec![O, v(-5.0, -40.0), v(5.0, -40.0)]], wash(0xFFFFFF, 0.20)));
            }
        });
    } else {
        blank(b, Shape::Round, rim, field);
    }
}

/// Patch units to a metre of Milo's face, in [`Patch::Eyes`].
pub const EYE_SCALE: f32 = 240.0;
/// How far apart his eyes are drawn there, either side of the middle, metres.
pub const EYE_APART: f32 = 0.095;

/// His eyes, both of them, as somebody facing him sees them: `milo::eye_mesh`, flat. White
/// for the light, a shade under it for the eye, so a tint leaves the glint standing.
fn eyes(b: &mut Board, face: Face) {
    const LIGHT: Rgb = 0xDADADA;
    for s in [-1.0f32, 1.0] {
        // the mesh is drawn y up, in metres
        b.at(v(s * EYE_APART * EYE_SCALE, 0.0), v(EYE_SCALE, -EYE_SCALE), 0.0, |b| match face {
            Face::Open => {
                b.fill(&eye_oval(O, v(0.047, 0.083)), LIGHT);
                b.fill(&eye_oval(v(0.013, 0.036), v(0.013, 0.019)), 0xFFFFFF);
            }
            Face::Fear => {
                b.fill(&eye_oval(O, v(0.068, 0.092)), LIGHT);
                b.fill(&eye_oval(v(-0.012 * s, 0.0), v(0.019, 0.026)), INK);
            }
            Face::Grit | Face::Sleepy => {
                let lid = |x: f32| if face == Face::Grit { 0.014 + s * 0.62 * x } else { -0.012 };
                b.within(&eye_oval(O, v(0.052, 0.080)), |b| b.fill(&[vec![v(-0.1, lid(-0.1)), v(0.1, lid(0.1)), v(0.1, -0.2), v(-0.1, -0.2)]], LIGHT));
            }
            Face::Glee => {
                let arc: Vec<Vec2> = (0..=12).map(|i| (12.0 + 13.0 * i as f32).to_radians()).map(|a| v(a.cos() * 0.056, a.sin() * 0.066 - 0.030)).collect();
                b.fill(&fatten(&arc, 0.018), LIGHT);
            }
            Face::Hurt => b.fill(&fatten(&[v(0.050 * s, 0.058), v(-0.044 * s, 0.0), v(0.050 * s, -0.058)], 0.018), LIGHT),
            Face::Out => {
                for t in [-1.0, 1.0] {
                    b.fill(&fatten(&[v(-0.046, -0.054 * t), v(0.046, 0.054 * t)], 0.017), LIGHT);
                }
            }
        });
    }
}

/// `oval` picks its corners for a board in units; this is a board in metres.
fn eye_oval(c: Vec2, r: Vec2) -> Rings {
    vec![(0..40).map(|i| c + r * Vec2::from_angle(i as f32 / 40.0 * std::f32::consts::TAU)).collect()]
}

/// Draw one patch, `px` pixels across. A weapon's is only the cloth, and a head is nothing at
/// all: both are photographs of real models, laid on by whoever has the mesh kit (`still.rs`,
/// called from `kit::finish`).
pub fn draw(p: Patch, px: usize) -> Board {
    let mut b = Board::new(px, px, UNITS);
    match p {
        Patch::Weapon(k) => weapon_blank(&mut b, k),
        Patch::Item(k) => item(&mut b, k),
        Patch::Tome(k) => tome(&mut b, k),
        Patch::Stat(k) => stat(&mut b, k),
        Patch::Power(k) => power(&mut b, k),
        Patch::Sign(k) => sign(&mut b, k),
        Patch::Head(_) => {}
        Patch::Eyes(k) => eyes(&mut b, k),
        Patch::Pad(m) => super::marks::draw(&mut b, m),
        Patch::Glove { back } => super::glove::draw(&mut b, back),
    }
    b
}

// ------------------------------------------------------------------ the atlas

/// Every patch in one picture, smaller copies of itself included.
pub struct Sheet {
    pub width: u32,
    pub height: u32,
    pub levels: u32,
    /// Straight-alpha sRGB, level after level.
    pub data: Vec<u8>,
    pub order: Vec<Patch>,
}

impl Sheet {
    /// Where patch `i` is, in pixels of the largest level.
    pub fn corner(i: usize) -> Vec2 {
        Vec2::new((i % COLUMNS * CELL) as f32, (i / COLUMNS * CELL) as f32)
    }

    /// Which patch has that corner.
    pub fn index(corner: Vec2) -> usize {
        corner.y as usize / CELL * COLUMNS + corner.x as usize / CELL
    }

    /// Draw every patch, a few threads at a time. `finish` gets each board before it is filed
    /// (the weapons' portraits go on there).
    pub fn make(finish: impl Fn(Patch, &mut Board) + Sync) -> Sheet {
        let order = Patch::all();
        let (w, h) = (COLUMNS * CELL, order.len().div_ceil(COLUMNS) * CELL);
        let next = std::sync::atomic::AtomicUsize::new(0);
        let work = || {
            let mut done: Vec<(usize, Vec<Vec<u8>>)> = Vec::new();
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(p) = order.get(i) else { return done };
                let mut b = draw(*p, CELL);
                finish(*p, &mut b);
                let mut mips = Vec::with_capacity(LEVELS);
                for l in 0..LEVELS {
                    mips.push(b.bytes(INK));
                    if l + 1 < LEVELS {
                        b = b.halved();
                    }
                }
                done.push((i, mips));
            }
        };
        let crew = std::thread::available_parallelism().map_or(2, |n| n.get().clamp(1, 6));
        let drawn: Vec<(usize, Vec<Vec<u8>>)> = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..crew).map(|_| s.spawn(work)).collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect()
        });
        let mut data = Vec::new();
        for l in 0..LEVELS {
            let (lw, lh, c) = (w >> l, h >> l, CELL >> l);
            let mut level = vec![0u8; lw * lh * 4];
            for (i, mips) in &drawn {
                let (x, y) = (i % COLUMNS * c, i / COLUMNS * c);
                for row in 0..c {
                    let to = ((y + row) * lw + x) * 4;
                    level[to..to + c * 4].copy_from_slice(&mips[l][row * c * 4..(row + 1) * c * 4]);
                }
            }
            data.extend(level);
        }
        Sheet { width: w as u32, height: h as u32, levels: LEVELS as u32, data, order }
    }
}
