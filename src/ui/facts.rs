//! WHAT IT DOES, IN NUMBERS. The real ones: every "before" is read off the astronaut as he
//! stands and every "after" off a copy of him that has the thing, through the same code that
//! gives it to him (`PlayerState::apply_upgrade`, `combat::weapon_numbers`), so a card cannot
//! promise what the run will not pay.
//!
//! Two more things a card does not do. It does not promise a wrench a second swing: what more
//! shots and more size are to a weapon, if they are anything, its behaviour says
//! (`Behavior::many`, `Behavior::bigger`). And it does not print a number nobody can read: armor
//! and evasion are points on a curve in there, and out here the share of a hit, or of the hits,
//! that they take away.
//!
//! Used by the level-up cards, the chest, the shop and the build sheet, and good for anything
//! else that explains a thing in plain words.

use super::patches::Patch;
use crate::combat::weapon_numbers;
use crate::content::weapons::WeaponKind;
use crate::run::{PlayerState, UpgradeOption, WeaponInstance};
use crate::save::MetaSave;
use crate::stats::{share, StatKind, Stats};

/// One number that moves.
#[derive(Clone, PartialEq, Debug)]
pub struct Change {
    pub patch: Patch,
    pub what: &'static str,
    /// Empty when there was nothing before.
    pub from: String,
    pub to: String,
    pub good: bool,
}

/// How a stat is written.
#[derive(Clone, Copy, PartialEq)]
enum As {
    /// 1.20x
    Times,
    /// 2.5x, for the big ones.
    TimesShort,
    /// 45%
    Percent,
    /// 120
    Whole,
}

impl As {
    fn write(self, v: f32) -> String {
        match self {
            As::Times => format!("{v:.2}x"),
            As::TimesShort => format!("{v:.1}x"),
            As::Percent => {
                let p = v * 100.0;
                if (p - p.round()).abs() < 0.05 {
                    format!("{p:.0}%")
                } else {
                    format!("{p:.1}%")
                }
            }
            As::Whole => format!("{v:.0}"),
        }
    }
}

/// Every line of the stat sheet: what it is called, what it is now, how it is written, and
/// whether more of it is good news.
fn sheet(s: &Stats) -> [(StatKind, &'static str, f32, As, bool); 48] {
    use As::*;
    use StatKind::*;
    [
        (MaxHp, "Max HP", s.max_hp, Whole, true),
        (Regen, "HP a minute", s.regen, Whole, true),
        (Shield, "Shield", s.shield, Whole, true),
        (Armor, "Off every hit", share(s.armor), Percent, true),
        (Evasion, "Dodges", share(s.evasion), Percent, true),
        (Lifesteal, "Lifesteal", s.lifesteal, Percent, true),
        (Thorns, "Hits back for", s.thorns, Whole, true),
        (Damage, "Damage", s.damage, Times, true),
        (AttackSpeed, "Attack speed", s.attack_speed, Times, true),
        (CritChance, "Crit chance", s.crit_chance, Percent, true),
        (CritDamage, "Crit damage", s.crit_damage, TimesShort, true),
        (Projectiles, "Extra shots", s.projectiles as f32, Whole, true),
        (ProjSpeed, "Shot speed", s.proj_speed, Times, true),
        (Size, "Size", s.size, Times, true),
        (Duration, "Duration", s.duration, Times, true),
        (EliteDamage, "Against elites", s.elite_damage, Times, true),
        (Knockback, "Knockback", s.knockback, Times, true),
        (MoveSpeed, "Move speed", s.move_speed, Times, true),
        (ExtraJumps, "Extra jumps", s.extra_jumps as f32, Whole, true),
        (JumpHeight, "Jump height", s.jump_height, Times, true),
        (Luck, "Luck", s.luck, Percent, true),
        (PickupRange, "Pickup range", s.pickup_range, Times, true),
        (XpGain, "XP", s.xp_gain, Times, true),
        (GoldGain, "Gold", s.gold_gain, Times, true),
        (SilverGain, "Silver", s.silver_gain, Times, true),
        (ChestDiscount, "Off chests", s.chest_discount, Percent, true),
        (Difficulty, "Difficulty", s.difficulty, Percent, false),
        (DamageTaken, "Damage taken", s.damage_taken, TimesShort, false),
        (Orbit, "Orbit", s.orbit, Times, true),
        (CrowdDamage, "Per foe near", s.crowd_damage, Percent, true),
        (NightDamage, "At night", s.night_damage, Percent, true),
        (Flashlight, "Flashlight", s.flashlight, Times, true),
        (FallSpeed, "Fall speed", s.fall_speed, Times, true),
        (ProcRate, "Timed items", s.proc_rate, Times, true),
        (Ricochet, "Ricochet", s.ricochet, Percent, true),
        (MomentumDamage, "At a run", s.momentum_damage, Percent, true),
        (VisorBoost, "Vampire Visor", s.visor_boost, Percent, true),
        (EliteLoot, "Elite loot", s.elite_loot, Times, true),
        (EliteDamageTaken, "From elites", s.elite_damage_taken, Times, false),
        (ExtraBanishes, "Banishes", s.extra_banishes as f32, Whole, true),
        (ExtraRefreshes, "Refreshes", s.extra_refreshes as f32, Whole, true),
        (RefreshDiscount, "Off refreshes", s.refresh_discount, Percent, true),
        (FreeMicrowave, "Free microwave", s.free_microwave as f32, Whole, true),
        (DupeKeepGrade, "True copies", s.dupe_keep_grade, Percent, true),
        (StaticSilver, "Static silver", s.static_silver, Times, true),
        (StaticDamageTaken, "From The Static", s.static_damage_taken, Times, false),
        (EvoSlots, "Evolution slots", s.evo_slots as f32, Whole, true),
        (EvoDamage, "Evolved damage", s.evo_damage, Times, true),
    ]
}

/// What is different about the second sheet.
pub fn between(a: &Stats, b: &Stats) -> Vec<Change> {
    sheet(a)
        .into_iter()
        .zip(sheet(b))
        .filter(|(x, y)| (x.2 - y.2).abs() > 1e-4)
        .map(|((kind, what, from, how, more_is_good), (_, _, to, ..))| Change { patch: Patch::Stat(kind), what, from: how.write(from), to: how.write(to), good: (to > from) == more_is_good })
        .collect()
}

/// The lines worth reading on a build sheet: the ones everybody asks after, then whatever
/// else this build has moved. The last part is whether that was good news, if it moved.
pub fn readout(s: &Stats) -> Vec<(Patch, &'static str, String, Option<bool>)> {
    use StatKind::*;
    const ALWAYS: [StatKind; 8] = [MaxHp, Damage, AttackSpeed, CritChance, MoveSpeed, Armor, Evasion, Luck];
    let plain = sheet(&Stats::default());
    let mine = sheet(s);
    let line = |i: usize| {
        let (kind, what, v, how, more_is_good) = mine[i];
        let was = plain[i].2;
        (Patch::Stat(kind), what, how.write(v), ((v - was).abs() > 1e-4).then_some((v > was) == more_is_good))
    };
    let mut out: Vec<_> = ALWAYS.iter().filter_map(|k| mine.iter().position(|m| m.0 == *k)).map(line).collect();
    out.extend((0..mine.len()).filter(|i| !ALWAYS.contains(&mine[*i].0)).map(line).filter(|l| l.3.is_some()));
    out
}

/// What one hit of a weapon does, how many it throws and how often, as he would fire it now.
fn weapon_line(ps: &PlayerState, w: &WeaponInstance) -> (f32, u32, f32, f32) {
    let (dmg, count, size) = weapon_numbers(ps, &ps.stats, w);
    (dmg, count, size, w.kind.def().cooldown / ps.attack_speed())
}

fn every(secs: f32) -> String {
    if secs < 1.0 {
        format!("{secs:.2} s")
    } else {
        format!("{secs:.1} s")
    }
}

/// A weapon nobody has yet, or one as he has it: plain numbers.
pub fn weapon_facts(ps: &PlayerState, kind: WeaponKind, level: u32) -> Vec<Change> {
    let (dmg, count, _, gap) = weapon_line(ps, &WeaponInstance { kind, level, cd: 0.0 });
    let plain = |k, what, to| Change { patch: Patch::Stat(k), what, from: String::new(), to, good: true };
    let mut out = vec![plain(StatKind::Damage, "Damage", format!("{dmg:.0}"))];
    if let Some((what, n)) = kind.def().behavior.many(count).filter(|(_, n)| *n > 1) {
        out.push(plain(StatKind::Projectiles, what, n.to_string()));
    }
    if gap > 0.05 {
        out.push(plain(StatKind::AttackSpeed, "Every", every(gap)));
    }
    out
}

fn weapon_step(ps: &PlayerState, a: &WeaponInstance, b: &WeaponInstance) -> Vec<Change> {
    let ((d0, n0, s0, g0), (d1, n1, s1, g1)) = (weapon_line(ps, a), weapon_line(ps, b));
    let mut out = Vec::new();
    let mut add = |k, what, from: String, to: String, good| {
        if from != to {
            out.push(Change { patch: Patch::Stat(k), what, from, to, good });
        }
    };
    add(StatKind::Damage, "Damage", format!("{d0:.0}"), format!("{d1:.0}"), d1 > d0);
    let (was, is) = (a.kind.def().behavior, b.kind.def().behavior);
    if let (Some((_, n0)), Some((what, n1))) = (was.many(n0), is.many(n1)) {
        add(StatKind::Projectiles, what, n0.to_string(), n1.to_string(), n1 > n0);
    }
    if let (Some(_), Some(what)) = (was.bigger(), is.bigger()) {
        add(StatKind::Size, what, format!("{s0:.2}x"), format!("{s1:.2}x"), s1 > s0);
    }
    add(StatKind::AttackSpeed, "Every", every(g0), every(g1), g1 < g0);
    out
}

/// Which of his weapons have a use for one more shot, said when it is not all of them.
pub fn shots_for(ps: &PlayerState) -> Option<String> {
    let able: Vec<&str> = ps.weapons.iter().map(|w| w.kind.def()).filter(|d| d.behavior.many(1).is_some()).map(|d| d.name).collect();
    match able.len() {
        n if n == ps.weapons.len() => None,
        0 => Some("Nothing in the bag can use it yet.".into()),
        1 => Some(format!("Only the {} can use it.", able[0])),
        n => Some(format!("For the {} and the {}.", able[..n - 1].join(", the "), able[n - 1])),
    }
}

/// What picking this would change, before and after, worked out by picking it on a copy.
pub fn changes(ps: &PlayerState, opt: &UpgradeOption, save: &MetaSave, greed: u32) -> Vec<Change> {
    match opt {
        UpgradeOption::NewWeapon(w) => weapon_facts(ps, *w, 1),
        UpgradeOption::WeaponUp(w) | UpgradeOption::Evolve(w) => {
            let Some(i) = ps.weapons.iter().position(|x| x.kind == *w) else {
                // (only a posed hand gets here: play never offers an upgrade to nothing)
                let to = if matches!(opt, UpgradeOption::Evolve(_)) { w.def().evolves_to.unwrap_or(*w) } else { *w };
                return weapon_facts(ps, to, 1);
            };
            let mut after = ps.clone();
            after.apply_upgrade(opt, save, greed);
            let mut steps = weapon_step(ps, &ps.weapons[i], &after.weapons[i]);
            if matches!(opt, UpgradeOption::Evolve(_)) {
                // A different weapon now, which starts again at level 1: its own reach and
                // its own number of shots are not the old ones made smaller. What a hit does
                // and how often it comes can be compared; the rest only if it grew.
                steps.retain(|c| c.good || matches!(c.patch, Patch::Stat(StatKind::Damage | StatKind::AttackSpeed)));
            }
            steps
        }
        UpgradeOption::Used(w, n) => weapon_facts(ps, *w, *n),
        UpgradeOption::NewItem(..) | UpgradeOption::ItemUp(..) | UpgradeOption::Lent(..) => {
            let mut after = ps.clone();
            after.apply_upgrade(opt, save, greed);
            between(&ps.stats, &after.stats)
        }
        UpgradeOption::GoldPile(n) => {
            let gold = |v: u64| super::kit::commas(v as i64);
            vec![Change { patch: Patch::Sign(super::patches::Sign::Gold), what: "Gold", from: gold(ps.gold), to: gold(ps.gold + n), good: true }]
        }
    }
}
