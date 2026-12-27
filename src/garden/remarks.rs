//! WHAT SHE SAYS WHEN HE WAKES UP (`docs/ACT_THREE.md` §8): once each time, and nothing twice before
//! everything has been said once. She knows how often it has been, who it was, and whether it was the
//! same one again. All of it stands in his own save (`memory`).

use super::memory::Memory;
use crate::met::Who;
use bevy::prelude::default;

/// How often he has woken up at the wreck, and what she has to say about the number.
const COUNTS: [(u32, &str); 6] = [(1, "wake_1"), (2, "wake_2"), (5, "wake_5"), (10, "wake_10"), (25, "wake_25"), (50, "wake_50")];
/// Whoever got him, by the name he has in the save (a neighbour that does not live here yet is no
/// reason to be silent about him when he does).
const WHO: [(&[&str], &str); 11] = [
    (&["Craterpillar", "CraterpillarJr"], "wake_worm"),
    (&["Anubot"], "wake_judge"),
    (&["TheHand"], "wake_hand"),
    (&["Resurfacer", "TheResurfacer"], "wake_ice"),
    (&["HollowCosmonaut"], "wake_cosmonaut"),
    (&["Mimic"], "wake_mimic"),
    (&["Burrower", "Trencher"], "wake_burrower"),
    (&["Tidewalker"], "wake_gnome"),
    (&["Helper"], "wake_helper"),
    (&["Ghost"], "wake_static"),
    (&["Nobody"], "wake_nobody"),
];
const AGAIN: &str = "wake_again";
/// And what there is to say about it at any time.
const ANY: [&str; 2] = ["rewind_1", "rewind_2"];

fn about(who: Option<Who>) -> Option<&'static str> {
    let name = who.map_or("Nobody".to_string(), String::from);
    WHO.iter().find(|(names, _)| names.contains(&name.as_str())).map(|w| w.1)
}

/// He opens his eyes: the line that is due (`voice::Control::line`), and it has been said.
pub fn wakes(m: &mut Memory, who: Option<Who>, dice: f32) -> &'static str {
    m.asleep = false;
    m.woke = m.woke.saturating_add(1);
    match who {
        Some(w) => m.by.push(w),
        None => m.by.clear(),
    }
    let over = m.by.len().saturating_sub(3);
    m.by.drain(..over);
    if let Some((_, id)) = COUNTS.iter().find(|(n, _)| *n == m.woke) {
        return id;
    }
    let three = m.by.len() == 3 && m.by.iter().all(|w| Some(*w) == who);
    let of_him = [three.then_some(AGAIN), about(who)];
    if let Some(id) = of_him.into_iter().flatten().find(|id| !m.told.contains(*id)) {
        m.told.insert(id.to_string());
        return id;
    }
    // (when there is nothing left of what goes for any time, all of it is new again)
    if ANY.iter().all(|id| m.told.contains(*id)) {
        m.told.retain(|id| !id.starts_with("wake_"));
    }
    m.next(&ANY, dice).unwrap_or(ANY[0])
}

/// A man who keeps dying of the same things: does she say all of it, and none of it twice too soon?
pub fn self_check() -> Result<(), String> {
    use crate::content::enemies::{BossKind, EnemyKind};
    let ids = COUNTS.iter().map(|c| c.1).chain(WHO.iter().map(|w| w.1)).chain([AGAIN]).chain(ANY);
    for id in ids {
        crate::voice::how_long(id).ok_or_else(|| format!("nobody has written {id:?}"))?;
    }
    let (worm, judge, gnome) = (Some(Who::Boss(BossKind::Craterpillar)), Some(Who::Boss(BossKind::Anubot)), Some(Who::Enemy(EnemyKind::Tidewalker)));
    let night = [
        (worm, "wake_1"), (worm, "wake_2"), (worm, "wake_again"), (worm, "wake_worm"), (judge, "wake_5"), (judge, "wake_judge"), (gnome, "wake_gnome"),
        (None, "wake_nobody"), (Some(Who::Enemy(EnemyKind::Ghost)), "wake_static"), (gnome, "wake_10"),
    ];
    let mut m = Memory::default();
    for (i, (who, want)) in night.into_iter().enumerate() {
        m.asleep = true;
        let said = wakes(&mut m, who, 0.3);
        if said != want || m.asleep {
            return Err(format!("he wakes up for the {}. time, after {who:?}, and she says {said:?}, not {want:?}", i + 1));
        }
    }
    // the same three again: all three have been said, so it is the ones for any time; and then the
    // others are new
    let more: Vec<&str> = [judge, gnome, judge, gnome].into_iter().map(|w| wakes(&mut m, w, 0.9)).collect();
    if more[..2].iter().any(|id| !ANY.contains(id)) || more[0] == more[1] || more[2] != "wake_judge" && more[3] != "wake_gnome" {
        return Err(format!("and then she says {more:?}"));
    }
    // everybody who has a line of his own gets it the first time it was he, by the name he has in the
    // save; and every number has its own, all the way up
    let mut nobody_yet = Vec::new();
    for (names, id) in WHO {
        let known: Vec<Who> = EnemyKind::ALL.into_iter().map(Who::Enemy).chain(BossKind::ALL.into_iter().map(Who::Boss)).filter(|w| names.contains(&String::from(*w).as_str())).collect();
        if known.is_empty() && !names.contains(&"Nobody") {
            nobody_yet.push(names[0]);
        }
        for who in known.into_iter().map(Some).chain(names.contains(&"Nobody").then_some(None)) {
            let said = wakes(&mut Memory { woke: 2, ..default() }, who, 0.5);
            if said != id {
                return Err(format!("{who:?} got him, and she says {said:?}, not {id:?}"));
            }
        }
    }
    if nobody_yet.iter().any(|n| !["TheHand", "Resurfacer", "Helper"].contains(n)) {
        return Err(format!("nobody is called {nobody_yet:?}, and she has a line about him"));
    }
    let mut m = Memory::default();
    for n in 1..=50 {
        let said = wakes(&mut m, [worm, judge, gnome, None][n % 4], 0.1);
        if COUNTS.iter().any(|(k, id)| *k as usize == n && *id != said) {
            return Err(format!("the {n}. time she says {said:?}"));
        }
    }
    Ok(())
}
