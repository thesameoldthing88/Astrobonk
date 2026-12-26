//! THE LUNCH BOX (`docs/ACT_THREE.md` §1). Whoever sets out from a world further along comes to it
//! with one wrench, where an ordinary run comes through the door with a bag full. So somebody has
//! packed him one: six quick choices on the way down, two weapons out of three each, three tomes on
//! loan and one thing out of a chest. Then the levels are shared out over what he took, and the rest
//! lies at the bottom, in small things. Whoever has eaten it can do two thirds of what somebody can
//! who has walked there ([`worth`]), and no more: walking is still the best way to get anywhere.
//!
//! It is every man's own (`docs/ACT_THREE.md` §10): it opens on his machine, off his save, and in a
//! squad the world runs on behind it like behind any other card, with the autopilot at his keys. How
//! far he is with it stands on his sheet, so it survives a lost connection, and nobody gets a second
//! one. A friend who drops in later has no box: he gets half the squad's levels (`coop::drop_in_level`).

use crate::config::{MAX_WEAPON_LEVEL, PLAYER_GRAVITY, TOME_MAX_RANK};
use crate::content::journey;
use crate::content::planets::PlanetKind;
use crate::content::tomes::TomeKind;
use crate::content::weapons::WeaponKind;
use crate::interact::{reward_cache_options, Hands, Table};
use crate::messages::{Sfx, SfxMsg};
use crate::net::{MyPlayerId, NetRole, PlayerVitals};
use crate::player::{LocalPlayer, Player, PlayerId};
use crate::run::{PlayerState, RunPhase, RunState, UpgradeOption};
use crate::save::MetaSave;
use bevy::prelude::*;
use rand::seq::SliceRandom;
use rand::Rng;

/// How far he is with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lunch {
    /// Nobody has looked yet whether there is one.
    #[default]
    Shut,
    /// So many hands have been laid out.
    Open(u8),
    /// It is empty, or there was none.
    Eaten,
}

/// What an ordinary run holds as it comes through the door to a world: its level, the levels of all
/// its weapons together, and how many things it has picked up. Measured with an immortal bot that
/// walks the whole road (`--headless N --journey --balance`; the table is in DEVLOG.md).
#[derive(Clone, Copy)]
struct Holds {
    level: u32,
    weapons: u32,
    things: u32,
}

/// What is in the box: his level when it is empty, the level of every weapon and the rank of the
/// tomes he took out of it, the small things at the bottom, and coins. (No weapon is finished: that is
/// what the first card down there is for.)
#[derive(Clone, Copy)]
struct Contents {
    level: u32,
    weapon: u32,
    rank: u32,
    things: u32,
    gold: u64,
}

/// By the row of the road. (He sets out from the Moon with what he has.)
const ROWS: [(Holds, Contents); 5] = [
    (Holds { level: 1, weapons: 1, things: 0 }, Contents { level: 1, weapon: 1, rank: 1, things: 0, gold: 0 }),
    (Holds { level: 53, weapons: 11, things: 52 }, Contents { level: 35, weapon: 5, rank: 6, things: 28, gold: 300 }),
    (Holds { level: 87, weapons: 17, things: 94 }, Contents { level: 58, weapon: 6, rank: 8, things: 73, gold: 400 }),
    (Holds { level: 108, weapons: 19, things: 124 }, Contents { level: 72, weapon: 6, rank: 10, things: 106, gold: 500 }),
    (Holds { level: 138, weapons: 19, things: 159 }, Contents { level: 92, weapon: 6, rank: 10, things: 138, gold: 600 }),
];

/// How high up he begins, where a body weighs what it weighs on the Moon (m): it is empty just before
/// he is down, and between two hands he sees that the ground has come nearer.
const HIGH: f32 = 70.0;
/// Seconds of falling before the lid comes off, and between two hands.
const LID: f32 = 0.30;
const NEXT: f32 = 0.12;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Course {
    Weapon,
    Tome,
    Thing,
}

const COURSES: [Course; 6] = [Course::Weapon, Course::Weapon, Course::Tome, Course::Tome, Course::Tome, Course::Thing];

/// The tomes that go in: the ones that say in one line what they do, and do it from now on.
const LOANS: [TomeKind; 10] = [
    TomeKind::Damage,
    TomeKind::Health,
    TomeKind::Agility,
    TomeKind::Cooldown,
    TomeKind::Precision,
    TomeKind::Golden,
    TomeKind::Xp,
    TomeKind::Momentum,
    TomeKind::Vampirism,
    TomeKind::Encirclement,
];

/// Whether whoever sets out in this run brings a box: it began further along than the Moon, and is
/// still where it began. (`--planet` puts a man down with nothing: a run that began on the Moon.)
pub fn packed(run: &RunState) -> bool {
    run.from > 0 && run.from < ROWS.len() && run.stage == run.from
}

/// Where he begins to fall, above a world.
pub fn high(kind: PlanetKind) -> f32 {
    HIGH * kind.def().gait.gravity / PLAYER_GRAVITY
}

/// ...and whether this man has still got all of his. (In the camp nobody opens it: `Lunch::Shut` goes
/// with him through its door.)
pub fn due(run: &RunState, ps: &PlayerState) -> bool {
    packed(run) && ps.lunch == Lunch::Shut && ps.level == 1
}

fn contents(row: usize) -> Contents {
    ROWS[row.min(ROWS.len() - 1)].1
}

/// The cards of one hand.
fn hand(n: usize, Contents { weapon, rank, .. }: Contents, ps: &PlayerState, save: &MetaSave, rng: &mut impl Rng) -> Vec<UpgradeOption> {
    let mut out: Vec<UpgradeOption> = match COURSES[n] {
        Course::Weapon => {
            let mut all: Vec<WeaponKind> =
                WeaponKind::BASE.into_iter().filter(|w| save.unlocked_weapons.contains(w) && ps.weapon_slot_free(*w) && !ps.banned_weapons.contains(w)).collect();
            all.shuffle(rng);
            all.into_iter().take(3).map(|w| UpgradeOption::Used(w, weapon)).collect()
        }
        Course::Tome => {
            let have = ps.tomes(save);
            let mut all: Vec<TomeKind> = LOANS.into_iter().filter(|t| !have.iter().any(|(h, _)| h == t)).collect();
            all.shuffle(rng);
            all.into_iter().take(3).map(|t| UpgradeOption::Lent(t, rank)).collect()
        }
        Course::Thing => reward_cache_options(ps, rng),
    };
    // (somebody who owns next to nothing yet: there are always sandwiches)
    if out.len() < 3 {
        out.extend(reward_cache_options(ps, rng));
        out.truncate(3);
    }
    out
}

/// The box is empty: the levels, over what he took, what lies at the bottom, and what all of it does
/// to him.
fn share_out(ps: &mut PlayerState, it: Contents, save: &MetaSave, greed: u32, rng: &mut impl Rng) {
    for w in &mut ps.weapons {
        w.level = w.level.max(it.weapon);
    }
    ps.level = ps.level.max(it.level);
    ps.xp_needed = crate::run::xp_needed(ps.level);
    ps.gold += it.gold;
    for _ in 0..it.things {
        let (item, grade) = crate::run::roll_item(ps, ps.stats.luck, rng);
        let card = UpgradeOption::item(item, grade, ps);
        ps.apply_upgrade(&card, save, greed);
    }
    ps.recompute_stats(save, greed);
    ps.hp = ps.stats.max_hp;
}

/// Every machine, its own man: one hand after another, until it is empty.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn unpack(
    time: Res<Time>,
    run: Res<RunState>,
    save: Res<MetaSave>,
    (role, mine, curtain): (Res<NetRole>, Res<MyPlayerId>, Option<Res<crate::curtain::Curtain>>),
    hands: Res<Hands>,
    mut table: Table,
    mut me: Query<&mut PlayerState, (With<LocalPlayer>, With<Player>)>,
    seats: Query<(&PlayerId, &PlayerVitals), Without<Player>>,
    mut sfx: MessageWriter<SfxMsg>,
    mut wait: Local<f32>,
) {
    let Ok(mut ps) = me.single_mut() else { return };
    let n = match ps.lunch {
        Lunch::Eaten => return,
        Lunch::Shut if run.nobody_fights() => return,
        Lunch::Shut => {
            // a joiner is one of those who set out if the host says he did not drop in on them
            let seated = *role != NetRole::Client || seats.iter().any(|(id, v)| mine.0 == Some(id.0) && v.drop_level == 0);
            let dropped = seats.iter().any(|(id, v)| mine.0 == Some(id.0) && v.drop_level > 0);
            if !due(&run, &ps) || dropped {
                ps.lunch = Lunch::Eaten;
            } else if seated {
                ps.lunch = Lunch::Open(0);
                *wait = LID;
            }
            return;
        }
        Lunch::Open(n) => n as usize,
    };
    if *table.phase != RunPhase::Playing || ps.dead || !hands.is_empty() || !table.hand.options.is_empty() {
        return;
    }
    // (he is to see that he is falling, and where to)
    if curtain.is_some_and(|c| !c.is_gone()) {
        return;
    }
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    if n == COURSES.len() {
        share_out(&mut ps, contents(run.from), &save, run.greed_stacks, &mut rand::thread_rng());
        ps.lunch = Lunch::Eaten;
        sfx.write(SfxMsg(Sfx::LevelUp));
        info!("LUNCH eaten: level {}, {} weapons, {} tomes on loan", ps.level, ps.weapons.len(), ps.lent.len());
        return;
    }
    if n == 0 {
        sfx.write(SfxMsg(Sfx::Chest));
    }
    let cards = hand(n, contents(run.from), &ps, &save, &mut rand::thread_rng());
    table.lay(&title(n), cards);
    ps.lunch = Lunch::Open(n as u8 + 1);
    *wait = NEXT;
}

fn title(n: usize) -> String {
    format!("LUNCH BOX: {} OF {}", n + 1, COURSES.len())
}

/// What a sheet can do, in one number: what its weapons deal in a second to whatever stands in
/// front of them, and how much it can take.
pub fn worth(ps: &PlayerState) -> f32 {
    let deals: f32 = ps
        .weapons
        .iter()
        .map(|w| {
            let (dmg, count, size) = crate::combat::weapon_numbers(ps, &ps.stats, w);
            dmg * (count as f32).sqrt() * size / w.kind.def().cooldown.max(0.2)
        })
        .sum::<f32>()
        * ps.attack_speed()
        * (1.0 + ps.crit_chance().min(1.0) * (ps.crit_damage() - 1.0));
    deals * ps.stats.max_hp.sqrt()
}

/// Six hands of three different cards at the most, on every world he can set out from, whoever he
/// is and whatever he owns; and two thirds of the way there, not all of it, and not a tenth.
pub fn self_check() -> Result<(), String> {
    use rand::SeedableRng;
    if ROWS.len() != journey::fights().count() || COURSES.len() > 6 {
        return Err("the lunch box has not as many rows as the road, or takes too long".into());
    }
    let mut rng = rand::rngs::StdRng::seed_from_u64(7);
    let suit = crate::content::characters::SuitKind::Buzz;
    let rich = MetaSave { unlocked_weapons: WeaponKind::BASE.into_iter().collect(), ..default() };
    for (row, (world, _)) in journey::fights().enumerate().skip(1) {
        let it = contents(row);
        if it.weapon >= MAX_WEAPON_LEVEL || it.rank > TOME_MAX_RANK || it.level >= ROWS[row].0.level {
            return Err(format!("the lunch box for {world:?} has more in it than fits"));
        }
        for save in [&MetaSave::default(), &rich] {
            let mut ps = PlayerState::new(suit, save);
            for n in 0..COURSES.len() {
                let cards = hand(n, it, &ps, save, &mut rng);
                let twice = cards.iter().enumerate().any(|(i, c)| cards[..i].contains(c));
                if cards.len() != 3 || twice {
                    return Err(format!("the lunch box for {world:?}: hand {n} is {cards:?}"));
                }
                ps.apply_upgrade(&cards[0], save, 0);
            }
            share_out(&mut ps, it, save, 0, &mut rng);
            let things = ps.items.iter().map(|i| i.count()).sum::<u32>();
            if ps.level != it.level || ps.weapons.iter().any(|w| w.level != it.weapon) || ps.lent.len() < 3 || things < it.things || ps.hp != ps.stats.max_hp {
                return Err(format!("the lunch box for {world:?} left him at level {} with {:?}, {:?} and {things} things", ps.level, ps.weapons.iter().map(|w| w.level).collect::<Vec<_>>(), ps.lent));
            }
        }
        let part = eaten(it, &rich, &mut rng) / walked(ROWS[row].0, &rich, &mut rng);
        if !(0.5..0.85).contains(&part) {
            return Err(format!("the lunch box for {world:?} is worth {:.0}% of an ordinary run", part * 100.0));
        }
    }
    Ok(())
}

/// How many men are asked what they are worth, and what the ordinary one of them says. (One in ten
/// is worth ten of the others: he found the two things that go together. Nobody packs for him.)
const MEN: usize = 200;

fn ordinary(mut one: impl FnMut() -> f32) -> f32 {
    ((0..MEN).map(|_| one().max(1.0).ln()).sum::<f32>() / MEN as f32).exp()
}

/// What somebody can do who has eaten that.
fn eaten(it: Contents, save: &MetaSave, rng: &mut impl Rng) -> f32 {
    ordinary(|| {
        let mut ps = PlayerState::new(crate::content::characters::SuitKind::Buzz, save);
        for n in 0..COURSES.len() {
            if let Some(c) = hand(n, it, &ps, save, rng).choose(rng) {
                ps.apply_upgrade(c, save, 0);
            }
        }
        share_out(&mut ps, it, save, 0, rng);
        worth(&ps)
    })
}

/// ...and somebody who comes on foot, with four weapons and whatever he has found.
fn walked(h: Holds, save: &MetaSave, rng: &mut impl Rng) -> f32 {
    ordinary(|| {
        let mut ps = PlayerState::new(crate::content::characters::SuitKind::Buzz, save);
        while ps.weapons.len() < 4 {
            let w = *WeaponKind::BASE.choose(rng).unwrap_or(&WeaponKind::Wrench);
            if ps.weapon_slot_free(w) {
                ps.apply_upgrade(&UpgradeOption::NewWeapon(w), save, 0);
            }
        }
        for i in 0..h.weapons.saturating_sub(4) as usize {
            let w = ps.weapons[i % 4].kind;
            ps.apply_upgrade(&UpgradeOption::WeaponUp(w), save, 0);
        }
        for _ in 0..h.things {
            let (item, grade) = crate::run::roll_item(&ps, ps.stats.luck, rng);
            let card = UpgradeOption::item(item, grade, &ps);
            ps.apply_upgrade(&card, save, 0);
        }
        ps.level = h.level;
        ps.recompute_stats(save, 0);
        worth(&ps)
    })
}

/// For whoever changes what things are worth, or packs it anew (`--journey --balance` says it first):
/// what every box would be worth with that in it, as so much of an ordinary run.
pub fn weigh() {
    use rand::SeedableRng;
    let mut rng = rand::rngs::StdRng::seed_from_u64(11);
    let rich = MetaSave { unlocked_weapons: WeaponKind::BASE.into_iter().collect(), ..default() };
    for (row, (world, _)) in journey::fights().enumerate().skip(1) {
        let (holds, it) = ROWS[row];
        let foot = walked(holds, &rich, &mut rng);
        println!("  LUNCH for {world:?}, where somebody on foot is worth {foot:.0}: {:.0}% as it is packed", eaten(it, &rich, &mut rng) / foot * 100.0);
        for (weapon, rank) in [(5, 5), (5, 8), (6, 6), (6, 8), (6, 10)] {
            let line: Vec<String> = (0..=6)
                .map(|n| holds.things * n / 6)
                .map(|things| format!("{things}: {:.0}%", eaten(Contents { weapon, rank, things, ..it }, &rich, &mut rng) / foot * 100.0))
                .collect();
            println!("    weapons {weapon}, tomes {rank}, and things at the bottom  {}", line.join("  "));
        }
    }
}
