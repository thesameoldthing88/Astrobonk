//! A save of every age: what each build that ever left one on a player's disk wrote into it, field
//! by field, and what he has to find when he opens it today. Whoever changes what is written adds
//! the shape it had before, here, as long as he can still see it in the diff.

use super::*;
use PlanetKind::{Brrrr9, Camp, DarkMoon, Home, Mars, Moon, Pebble};

/// Somebody's file, and what must be his when he comes back.
struct Age {
    /// The build it is from, and what is new in it.
    from: &'static str,
    file: String,
    silver: u64,
    behind: &'static [PlanetKind],
    golden: &'static [PlanetKind],
    road: u32,
    /// Where he can set out from.
    open: &'static [PlanetKind],
    suits: &'static [SuitKind],
    slots: u32,
    last: Option<PlanetKind>,
}

/// The twelve counters every build has had.
fn counters(cleared: &str, more: &str) -> String {
    format!(
        r#""counters": {{"kills": 4210, "pots": 61, "chests": 14, "shrines": 6, "gold": 9120, "evolves": 1, "best_level": 23,
        "static_secs_best": 131.5, "runs_started": 9, "runs_won": 4, "chimp_freed": true, {more} "cleared": {cleared}}}"#
    )
}

const WEAPONS: &str = r#""unlocked_weapons": ["Wrench", "LaserPistol", "RivetGun", "Kunai", "Boomerang", "MiningLaser", "Tesla", "Drones"]"#;
/// Six heroes, who are six suits today.
const HEROES: &str = r#""unlocked_chars": ["Buzz", "Valentina", "B0nk", "ChimpO"]"#;
const SOUND: &str = r#""volume": 0.7, "music_volume": 0.5, "sfx_volume": 0.9, "sensitivity": 1.2, "shake_scale": 1.5"#;
const DAILY: &str = r#""daily_day": 20661, "daily_best": 48210"#;
const EASE: &str = r#""assist": {"enemy_density": 1.0, "enemy_damage": 0.8, "revive_token": false}, "daily_best_assisted": 700"#;
const LOOK: &str = r#""accessibility": {"palette": "Deuteranopia", "high_contrast": true, "flash_reduction": false, "photosensitive": false, "ui_scale": 1.1, "numbers": "Merged", "number_size": 1.0}"#;

fn ages() -> Vec<Age> {
    // (from the first save to the one with ranks: levels to 20, three slots, no version)
    let first = |more: &str, planets: &str, quests: &str, cleared: &str| {
        format!(
            r#"{{"silver": 412, "tome_levels": {{"Damage": 3, "Health": 1}}, "tome_loadout": ["Damage", "Health", "Xp"], "tome_slots": 3,
            {HEROES}, {WEAPONS}, "unlocked_planets": {planets}, "quests_done": {quests}, {}, {more}}}"#,
            counters(cleared, "")
        )
    };
    // (from the ranks to the road: a version, and the suits under one name or the other)
    let later = |version: u32, suits: &str, more: &str, quests: &str, cleared: &str, count: &str| {
        format!(
            r#"{{"version": {version}, "silver": 412, "tome_levels": {{"Damage": 2, "Health": 1}}, "tome_loadout": ["Damage", "Health"], "tome_slots": 5,
            {suits}, {WEAPONS}, "unlocked_planets": ["Mars", "Moon"], "quests_done": {quests}, {}, {SOUND}, {DAILY}, {EASE}, {LOOK}, "tutorial_done": true{more}}}"#,
            counters(cleared, count)
        )
    };
    let wardrobe = r#""unlocked_suits": ["Buzz", "Valentina", "B0nk", "ChimpO", "Reticle", "Nova"]"#;
    let told = r#""furthest_secs": 1210.5, "turtle_reports": 3,"#;
    let one = r#"["Kill100", "Kill1000", "SurviveStatic2Min", "ClearMoonT1"]"#;
    let had: &[SuitKind] = &[SuitKind::Buzz, SuitKind::Valentina, SuitKind::B0nk, SuitKind::ChimpO];
    let row = |from, file, behind, golden, road, open, slots| Age { from, file, silver: 412, behind, golden, road, open, suits: had, slots, last: None };
    vec![
        // the first one there was: a tier's clear wrote itself down and, for the worlds after the
        // first, their first tier; nobody but a quest opened Mars
        row(
            "v0.1, a chain of two worlds behind him",
            first(r#""volume": 0.7"#, r#"["Moon", "Mars"]"#, r#"["Kill100", "ClearMoonT2"]"#, r#"[["Moon", 2], ["Mars", 1]]"#),
            &[Moon, Mars],
            &[Moon, Mars],
            2,
            &[Moon, Mars, Pebble],
            5,
        ),
        row("v0.1, nothing yet", first(r#""volume": 0.7"#, r#"["Moon"]"#, "[]", "[]"), &[], &[], 0, &[Moon], 4),
        // with settings; Mars was open from the start, for playtesting
        row("settings, and Mars for nothing", first(SOUND, r#"["Moon", "Mars"]"#, "[]", "[]"), &[], &[], 0, &[Moon, Mars], 4),
        row(
            "the daily",
            first(&format!("{SOUND}, {DAILY}"), r#"["Moon", "Mars"]"#, r#"["ClearMoonT1"]"#, r#"[["Moon", 1]]"#),
            &[Moon],
            &[Moon],
            1,
            &[Moon, Mars],
            4,
        ),
        // (he had gone to Mars by himself, and never beaten the Moon)
        row(
            "the first tutorial",
            first(&format!(r#"{SOUND}, {DAILY}, "tutorial_done": true"#), r#"["Moon", "Mars"]"#, r#"["ClearMarsT1"]"#, r#"[["Mars", 1]]"#),
            &[Mars],
            &[],
            1,
            &[Moon, Mars],
            4,
        ),
        row(
            "assists and accessibility",
            first(&format!(r#"{SOUND}, {DAILY}, {EASE}, {LOOK}, "tutorial_done": true"#), r#"["Moon", "Mars"]"#, r#"["ClearMoonT1", "ClearMoonT2", "ClearMoonT3"]"#, r#"[["Moon", 3], ["Mars", 1], ["DarkMoon", 1]]"#),
            &[Moon, Mars, DarkMoon],
            &[Moon, Mars, DarkMoon],
            3,
            &[Moon, Mars, Pebble, DarkMoon],
            5,
        ),
        row("version 1, ranks for levels", later(1, HEROES, "", one, r#"[["Moon", 1]]"#, ""), &[Moon], &[Moon], 1, &[Moon, Mars], 5),
        // (from here on every lower tier was written down as well)
        row(
            "version 2, a wardrobe",
            later(2, wardrobe, "", one, r#"[["Moon", 1], ["Moon", 2], ["Mars", 1]]"#, ""),
            &[Moon, Mars],
            &[Moon, Mars],
            2,
            &[Moon, Mars, Pebble],
            5,
        ),
        row(
            "voices",
            later(2, wardrobe, r#", "voice_volume": 0.8"#, one, r#"[["Moon", 1]]"#, told),
            &[Moon],
            &[Moon],
            1,
            &[Moon, Mars],
            5,
        ),
        row(
            "the whole screen",
            later(2, wardrobe, r#", "voice_volume": 0.8, "fullscreen": true"#, r#"["ClearMoonT1", "ClearMarsT1"]"#, r#"[["Moon", 1], ["Mars", 1]]"#, told),
            &[Moon, Mars],
            &[Moon],
            1,
            &[Moon, Mars, Pebble],
            5,
        ),
        row(
            "a picture as good as the machine",
            later(2, wardrobe, r#", "voice_volume": 0.8, "fullscreen": true, "picture": 0.0, "picture_auto": 0.75"#, "[]", r#"[["DarkMoon", 1]]"#, told),
            &[DarkMoon],
            &[],
            1,
            &[Moon, Mars, DarkMoon],
            5,
        ),
        row(
            "everybody he has been",
            later(2, wardrobe, r#", "picture": 1.0, "picture_auto": 1.0, "last_suits": ["Buzz", "B0nk"]"#, one, r#"[["Moon", 1], ["Moon", 2], ["Moon", 3], ["Mars", 1], ["DarkMoon", 1]]"#, told),
            &[Moon, Mars, DarkMoon],
            &[Moon, Mars, DarkMoon],
            3,
            &[Moon, Mars, Pebble, DarkMoon],
            5,
        ),
        Age {
            last: Some(Moon),
            ..row(
                "version 3, where he went last",
                later(3, wardrobe, r#", "lessons": 7, "last_suit": "B0nk", "last_trip": ["Moon", 2], "last_address": "10.0.0.7", "last_suits": ["B0nk"]"#, one, r#"[["Moon", 1]]"#, told),
                &[Moon],
                &[Moon],
                1,
                &[Moon, Mars],
                5,
            )
        },
        // (what he has beaten, where there were tiers; of the last runs still nothing but the suit)
        Age {
            last: Some(Mars),
            ..row(
                "version 4, the road",
                later(
                    4,
                    wardrobe,
                    r#", "lessons": 7, "last_suit": "B0nk", "last_trip": "Mars", "last_address": "", "last_suits": ["B0nk", "Yuki"]"#,
                    one,
                    "[]",
                    r#""beaten": {"Moon": 3, "Mars": 1}, "golden": ["Moon"], "doors": {"Moon": 2}, "best_road": 2,"#,
                ),
                &[Moon, Mars],
                &[Moon],
                2,
                &[Moon, Mars, Pebble],
                5,
            )
        },
    ]
}

/// Nobody loses anything: every old save opens, all that was behind him still is, all he could set
/// out for he still can, and it is written down in the new way for good.
pub(super) fn self_check() -> Result<(), String> {
    let all = |set: &dyn Fn(PlanetKind) -> bool| PlanetKind::ALL.into_iter().filter(|w| set(*w)).collect::<Vec<_>>();
    let sorted = |mut v: Vec<PlanetKind>| {
        v.sort_by_key(|w| PlanetKind::ALL.iter().position(|k| k == w));
        v
    };
    for a in ages() {
        let mut s: MetaSave = serde_json::from_str(&a.file).map_err(|e| format!("a save of \"{}\" does not open: {e}", a.from))?;
        s.migrate();
        // (everybody he has been is still one of the last twelve, the last of them last)
        let been: Vec<SuitKind> = s.runs.iter().map(|r| r.suit).collect();
        let was = if a.file.contains(r#""last_suits": ["Buzz", "B0nk"]"#) {
            vec![SuitKind::Buzz, SuitKind::B0nk]
        } else if a.file.contains(r#""last_suits": ["B0nk", "Yuki"]"#) {
            vec![SuitKind::B0nk, SuitKind::Yuki]
        } else if a.file.contains("last_suits") {
            vec![SuitKind::B0nk]
        } else {
            Vec::new()
        };
        if been != was || !s.best.is_empty() {
            return Err(format!("a save of \"{}\": he has been {been:?}, and was {was:?}", a.from));
        }
        let look = |s: &MetaSave| -> Result<(), String> {
            let wrong = |what: &str, is: String, want: String| Err(format!("a save of \"{}\": {what} is {is}, and was {want}", a.from));
            let (behind, golden) = (all(&|w| s.counters.behind(w)), all(&|w| s.counters.golden.contains(&w)));
            if behind != sorted(a.behind.to_vec()) {
                return wrong("what is behind him", format!("{behind:?}"), format!("{:?}", a.behind));
            }
            if golden != sorted(a.golden.to_vec()) || s.counters.best_road != a.road {
                return wrong("his best run", format!("{golden:?}, {} worlds", s.counters.best_road), format!("{:?}, {}", a.golden, a.road));
            }
            let open = all(&|w| s.is_open(w));
            if open != sorted(a.open.to_vec()) {
                return wrong("where he can set out from", format!("{open:?}"), format!("{:?}", a.open));
            }
            if s.silver != a.silver || s.counters.kills != 4210 || s.counters.runs_won != 4 || s.tome_levels.is_empty() || !s.unlocked_weapons.contains(&WeaponKind::Tesla) {
                return wrong("the rest of it", format!("{s:?}"), "more".into());
            }
            if !a.suits.iter().all(|k| s.unlocked_suits.contains(k)) || s.tome_slots != a.slots {
                return wrong("the wardrobe and the shelf", format!("{:?}, {} slots", s.unlocked_suits, s.tome_slots), format!("{:?}, {}", a.suits, a.slots));
            }
            if s.last_trip != a.last || s.version != SAVE_VERSION || !s.tutorial_done && s.counters.runs_started > 0 && a.last.is_none() {
                return wrong("where he went last", format!("{:?} (version {})", s.last_trip, s.version), format!("{:?}", a.last));
            }
            Ok(())
        };
        look(&s)?;
        // and again, from what this build writes, as often as you like
        for _ in 0..2 {
            let text = serde_json::to_string(&s).map_err(|e| e.to_string())?;
            if text.contains("\"cleared\"") || text.contains("unlocked_chars") || text.contains("last_suits") {
                return Err(format!("a save of \"{}\" is written down in the old way as well", a.from));
            }
            s = serde_json::from_str(&text).map_err(|e| format!("a save of \"{}\", written anew, does not open: {e}", a.from))?;
            s.migrate();
            look(&s)?;
        }
    }

    // The road itself: one world after the other, and from anywhere else as near as he can get.
    let mut c = MetaSave::default();
    if !c.is_open(Moon) || c.is_open(Mars) || c.is_open(Home) || c.is_open(Camp) || c.counters.way_is_open() {
        return Err("a new player finds the wrong worlds open".into());
    }
    if c.as_far_as(DarkMoon) != Moon {
        return Err("a new player who asks for the Dark Moon does not get the Moon".into());
    }
    let order: Vec<PlanetKind> = journey::fights().map(|(w, _)| w).collect();
    for (i, w) in order.iter().enumerate() {
        if !c.is_open(*w) || order.get(i + 1).is_some_and(|next| c.is_open(*next)) {
            return Err(format!("with {i} worlds behind him, {w:?} is not where he goes next"));
        }
        if c.as_far_as(Home) != *w || c.as_far_as(Moon) != Moon {
            return Err(format!("with {i} worlds behind him he does not get as far as {w:?}"));
        }
        c.counters.beaten.insert(*w, 1);
    }
    if !c.counters.way_is_open() || c.counters.worlds_behind() != order.len() || c.is_open(Home) {
        return Err("with all of them behind him the way home is not open (or the chart offers it as a start)".into());
    }
    // (somebody who has been given one that is further along keeps it, and nothing in between)
    let mut far = MetaSave::default();
    far.unlocked_planets.insert(Brrrr9);
    if !far.is_open(Brrrr9) || far.is_open(Mars) || far.as_far_as(DarkMoon) != Brrrr9 {
        return Err("a world he was given once is not his any more".into());
    }
    Ok(())
}
