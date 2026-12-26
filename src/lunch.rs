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
use crate::content::items::ItemKind;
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

/// What an ordinary run is as it comes through the door to a world: its level, how much it takes before
/// he goes down ([`takes`]), and what he can do with all he has picked up ([`worth`]). Nobody thought
/// these up: bots that cannot die have walked the whole road and were asked at every door (`--headless
/// 90000 --journey --balance`; the table is in DEVLOG.md). Where the horde, a weapon or a thing gets
/// another number, they walk it again.
#[derive(Clone, Copy)]
struct Walker {
    level: u32,
    takes: f32,
    worth: f32,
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
const ROWS: [(Walker, Contents); 5] = [
    (Walker { level: 1, takes: 100.0, worth: 154.0 }, Contents { level: 1, weapon: 1, rank: 1, things: 0, gold: 0 }),
    (Walker { level: 53, takes: 380.0, worth: 7_600.0 }, Contents { level: 35, weapon: 4, rank: 6, things: 18, gold: 300 }),
    (Walker { level: 80, takes: 690.0, worth: 28_400.0 }, Contents { level: 53, weapon: 5, rank: 8, things: 37, gold: 400 }),
    (Walker { level: 100, takes: 850.0, worth: 58_000.0 }, Contents { level: 67, weapon: 6, rank: 8, things: 52, gold: 500 }),
    (Walker { level: 124, takes: 980.0, worth: 133_000.0 }, Contents { level: 83, weapon: 6, rank: 10, things: 72, gold: 600 }),
];

/// What the small things at the bottom are: so many parts of each. Half of it keeps him on his feet and
/// half of it helps him along. (No lucky dip: one thing in fourteen is cursed, so there would be a
/// cracked helmet in every box, and on his head before he had seen it.)
const BOTTOM: [(ItemKind, u32); 11] = [
    (ItemKind::SpaceBorgar, 8),
    (ItemKind::DuctTape, 3),
    (ItemKind::SlipperyVisor, 2),
    (ItemKind::MoonCheese, 2),
    (ItemKind::RocketBoots, 2),
    (ItemKind::ProteinPaste, 7),
    (ItemKind::OverclockedCpu, 3),
    (ItemKind::LaserSight, 3),
    (ItemKind::MagnetBoots, 2),
    (ItemKind::FishBowlHelmet, 1),
    (ItemKind::HeavyPayload, 1),
];

/// Does it do him no harm? (Whoever wants the others takes them himself.)
pub fn harmless(item: ItemKind) -> bool {
    !item.is_cursed() && item.def().boosts.iter().all(|(s, _)| *s != crate::stats::StatKind::Difficulty)
}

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

/// What is in it for that row of the road. Whoever packs it anew tries it first: `--headless 15000 --from
/// darkmoon --balance --lunch 6,10,160` (the level of his weapons, the rank of the tomes, the small things)
/// says what he goes through with that.
fn contents(row: usize) -> Contents {
    let it = ROWS[row.min(ROWS.len() - 1)].1;
    tried().map_or(it, |[weapon, rank, things]| Contents { weapon, rank, things, ..it })
}

fn tried() -> Option<[u32; 3]> {
    static ASKED: std::sync::OnceLock<Option<[u32; 3]>> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| {
        let args: Vec<String> = std::env::args().collect();
        // (it is for tests, and nobody's cheat)
        if !args.iter().any(|a| a == "--headless" || a == "--dev") {
            return None;
        }
        let at = args.iter().position(|a| a == "--lunch")?;
        args.get(at + 1)?.split(',').filter_map(|n| n.parse().ok()).collect::<Vec<u32>>().try_into().ok()
    })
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
fn share_out(ps: &mut PlayerState, it: Contents, save: &MetaSave, greed: u32) {
    for w in &mut ps.weapons {
        w.level = w.level.max(it.weapon);
    }
    ps.level = ps.level.max(it.level);
    ps.xp_needed = crate::run::xp_needed(ps.level);
    ps.gold += it.gold;
    let mut dealt = [0; BOTTOM.len()];
    for _ in 0..it.things {
        // (one more of whatever there is least of, for its part)
        let n = (0..BOTTOM.len()).min_by_key(|n| (dealt[*n] + 1) * 1000 / BOTTOM[*n].1).unwrap_or(0);
        dealt[n] += 1;
        let item = BOTTOM[n].0;
        let card = UpgradeOption::item(item, item.def().rarity, ps);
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
        share_out(&mut ps, contents(run.from), &save, run.greed_stacks);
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
/// front of them, and how much of other people's blows it can take.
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
    deals * takes(ps).sqrt()
}

/// How much has to be dealt out to him before he goes down: his health, what his suit lets through, what
/// misses him, and what he has let himself in for.
pub fn takes(ps: &PlayerState) -> f32 {
    ps.stats.max_hp / (ps.stats.damage_taken.max(0.1) * (1.0 - ps.effective_armor_fraction()) * (1.0 - ps.effective_evasion_fraction())).max(0.02)
}

/// Six hands of three different cards at the most, on every world he can set out from, whoever he
/// is and whatever he owns; and two thirds of the way there, not all of it, and not a tenth.
pub fn self_check() -> Result<(), String> {
    use rand::SeedableRng;
    if ROWS.len() != journey::fights().count() || COURSES.len() > 6 {
        return Err("the lunch box has not as many rows as the road, or takes too long".into());
    }
    if let Some((item, _)) = BOTTOM.iter().find(|(i, _)| !harmless(*i) || !i.def().pooled || i.def().boosts.is_empty() || i.def().max_stacks < 99) {
        return Err(format!("nobody packs {item:?} for somebody he likes"));
    }
    let mut rng = rand::rngs::StdRng::seed_from_u64(7);
    let suit = crate::content::characters::SuitKind::Buzz;
    let rich = MetaSave { unlocked_weapons: WeaponKind::BASE.into_iter().collect(), ..default() };
    for (row, (world, _)) in journey::fights().enumerate().skip(1) {
        let it = ROWS[row].1;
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
            share_out(&mut ps, it, save, 0);
            let things = ps.items.iter().map(|i| i.count()).sum::<u32>();
            if ps.level != it.level || ps.weapons.iter().any(|w| w.level != it.weapon) || ps.lent.len() < 3 || things < it.things || ps.hp != ps.stats.max_hp {
                return Err(format!("the lunch box for {world:?} left him at level {} with {:?}, {:?} and {things} things", ps.level, ps.weapons.iter().map(|w| w.level).collect::<Vec<_>>(), ps.lent));
            }
        }
        // (whoever is out there measuring is not told what he ought to find)
        let (has, foot) = (eaten(it, &rich, &mut rng), ROWS[row].0);
        let (holds, does) = (has.0 / foot.takes, has.1 / foot.worth);
        if (holds < 0.6 || !(0.55..0.8).contains(&does)) && !std::env::args().any(|a| a == "--balance") {
            return Err(format!("whoever has eaten the lunch box for {world:?} takes {:.0}% of what a walker takes and is worth {:.0}% of him", holds * 100.0, does * 100.0));
        }
    }
    Ok(())
}

/// How many are asked, whatever they took out of it.
const MEN: usize = 200;

/// What somebody takes and what he is worth who has eaten that. (The ordinary one of them: one in ten is
/// worth ten of the others, because he found the two things that go together. Nobody packs for him.)
fn eaten(it: Contents, save: &MetaSave, rng: &mut impl Rng) -> (f32, f32) {
    let mut one = || {
        let mut ps = PlayerState::new(crate::content::characters::SuitKind::Buzz, save);
        for n in 0..COURSES.len() {
            if let Some(c) = hand(n, it, &ps, save, rng).choose(rng) {
                ps.apply_upgrade(c, save, 0);
            }
        }
        share_out(&mut ps, it, save, 0);
        (takes(&ps).ln(), worth(&ps).max(1.0).ln())
    };
    let all = (0..MEN).map(|_| one()).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
    ((all.0 / MEN as f32).exp(), (all.1 / MEN as f32).exp())
}

/// For whoever changes what things are worth, or packs it anew (`--journey --balance` says it first):
/// what somebody would take and be worth with that in the box, as so much of a walker.
pub fn weigh() {
    use rand::SeedableRng;
    let mut rng = rand::rngs::StdRng::seed_from_u64(11);
    let rich = MetaSave { unlocked_weapons: WeaponKind::BASE.into_iter().collect(), ..default() };
    for (row, (world, _)) in journey::fights().enumerate().skip(1) {
        let (foot, it) = ROWS[row];
        let mut part = |it: Contents| {
            let (t, w) = eaten(it, &rich, &mut rng);
            format!("{:.0}/{:.0}%", t / foot.takes * 100.0, w / foot.worth * 100.0)
        };
        println!("  LUNCH for {world:?}, where a walker takes {:.0} and is worth {:.0}: {} as it is packed", foot.takes, foot.worth, part(it));
        for (weapon, rank) in [(4, 6), (5, 6), (5, 8), (6, 8), (6, 10)] {
            let line: Vec<String> = (0..=7).map(|n| it.things * n / 4).map(|things| format!("{things}: {}", part(Contents { weapon, rank, things, ..it }))).collect();
            println!("    weapons {weapon}, tomes {rank}, and things at the bottom  {}", line.join("  "));
        }
    }
}
