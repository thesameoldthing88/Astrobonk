# ASTROBONK: project status

**The canonical status page. Update it and `DEVLOG.md` at every handoff.** The plan is `docs/DIRECTORS_CUT.md`
(what the game should be) and `docs/BUILD_PLAN.md` (the packages). The history is `DEVLOG.md`.

- **Last update:** 2026-12-25.
- **What it describes:** the branch `claude/pensive-keller-0cood4`, [pull request 1](https://github.com/thesameoldthing88/Astrobonk/pull/1).
  `main` still holds the prototype of 2026-07-26 (`99d012f`); the audit of that code is in the history of this file.

---

## 0. The short version

1. **Act I of the director's cut is built and joined**: small round planets, a hero with a face, a horde with faces,
   the kill that goes into orbit, a typeface and cards of its own, and recorded sound and voices. The title
   screen, the character select and the results page are still in the old layout; their replacement is being built.
2. **The game is playable from the menu to the end of a three-planet chain**, alone or with up to four players on a
   network. Three planets, twelve suits, 16 weapons with 16 evolutions, 39 items, 23 tomes, 16 enemies, 8 elite kinds,
   4 bosses.
3. **What is missing for the whole game** (Acts II to IV): the journey as a place (crash site, home, the turtle), two more
   worlds, planet events, most of the bosses, visible suit upgrades, about 35 quests, difficulty beyond the
   three tiers, the codex, New Game+, a gamepad, and chests, shops and shrines for players who join. See section 5.
4. **Nobody has play-tested the new build yet.** Everything below was verified by automated runs, films and photographs
   made on a virtual display, and measurements. How it feels in the hand and in the ear is for a person to say.

---

## 1. What the game is

A third-person survivors roguelite on planets small enough to run around.

- **Weapons fire themselves; movement is the skill.** Slide into a bowl, jump off its lip, float, land in the slide.
- **The planets are really small:** the Moon has a radius of 64 m, Mars 76 m, the Dark Moon 54 m (`src/content/planets.rs`).
  A lap of the Moon takes about 45 seconds. The horde comes over the horizon head first.
- **A stage** lasts 10, 9 and 8 minutes. Mini-bosses come at 7:00 and 2:00 on the clock, the boss at 1:30. A dead boss opens the
  way to the next planet. At 0:00 The Static arrives and does not stop.
- **Economy:** gems level you up (four cards; deal again, ban, skip), gold buys chests and the shop, silver stays with you
  and buys tomes.
- **Tech:** Rust, Bevy 0.18.1, `bevy_replicon` 0.40 for co-op (pinned: newer versions pull in Bevy 0.19). Everything you see
  is made in code. Everything you hear was recorded with ElevenLabs (`docs/SOUND.md`), except in a bare checkout, which
  plays its own synthesised sound.

---

## 2. Creative direction: LOCKED by the user on 2026-09-26

Where `GDD.md` or `DESIGN.md` conflicts with this section, **this section wins.**

| # | Direction | Where it stands |
|---|---|---|
| 1 | **Improve on Megabonk's addictive traits in every way.** | The loop is complete. Chests that gamble, quests and difficulty are Act IV. |
| 2 | **The planets are the levels**, a journey and not a map picked from a menu. | Runs chain Moon, Mars, Dark Moon. The menu still offers planets and tiers (P33). |
| 3 | **ONE astronaut is trying to get home to his PET TURTLE.** His suit **visibly upgrades from planet to planet.** | He is Milo, he has a face, and Dot talks to him about the turtle. The turtle himself, the way home and the visible upgrades are Act III (P33 to P35). |
| 4 | **The 12 astronauts are 12 SUITS**, with their signature weapons and passives. | Done (P32). |
| 5 | **Death sends you back to the crash site.** Suit upgrades and story persist, Hades-style. | He wakes at a crash site on every planet. The place you walk around in between runs is P33. |
| 6 | **Cartoon-spooky: funny AND frightening, E10+.** | In the horde, the sound, the voices and The Static. |
| 7 | **A toon art style.** | Done, in every material (`src/toon.rs`). |

Also locked: the tiny-planet sphere mechanics, movement as the skill, the horde and boss arc per stage, co-op as a
pillar. **2026-12-25, by the user:** all sound is recorded with ElevenLabs.

---

## 3. How to run

```
cargo run                 # the game; the dev profile is playable
cargo build --release     # full speed
```

The program opens in full screen; F11 or Alt+Enter gives a window. A fresh clone has no recordings (section 4 of
`docs/SOUND.md` says why) and plays the synthesised sound.

| Input | What it does |
|---|---|
| W A S D, mouse | move, look |
| Space | jump; hold it to go higher; jump as you land to keep your speed |
| Shift, Ctrl or C | slide; in the air, slam |
| E | chests, shops, shrines, the way to the next planet |
| F, Q | flashlight; blink to the other side of the planet, with the item for it |
| 1 to 4, R, B, S | cards: pick, deal again, ban, skip |
| Esc | pause and settings |

**Tests.** `tools/dev/` has everything: `build.sh`, `smoke.sh` (six runs without a window), `win.sh` (the real game on a virtual
display, with pictures), `film.sh` (a scene as a film, with sound), `coop.sh` (two windows on one machine),
`windows.sh` (a zip for Windows, tested under wine). `--headless 1200 --feel` measures the controls, `--render-audio <dir>`
the sound, `--dev --tour full` photographs every panel. The smoke runs are not deterministic, even with `--seed`.

**Files on a player's machine:** the save is `%APPDATA%/astrobonk/save.json`, the logs are in `%APPDATA%/astrobonk/logs/`.

---

## 4. Co-op

A host plays and serves (UDP 5011, up to four players); joiners type its address. It has been run on one machine over
loopback, never on two real ones.

- **Works for a joiner:** moving, fighting, levelling up and picking cards without stopping anybody else, his own suit, the
  comet combo, The Tumbling Beacon and being revived, following the host through stages and into his next run,
  every enemy, boss and warning, and most of the sound.
- **Missing for a joiner:** chests, shops, shrines and the other things you walk up to (P14); seeing the shots of his
  teammates; the results page and the last picture; progress of his own (the host's save banks it).
- Both programs must be the same build. A wrong one is refused.

---

## 5. What comes next

| Act | What | Packages |
|---|---|---|
| **I, being finished** | the title screen, the menus, the results page; reviews of the world, the sound, the horde and the interface | P37, P39, P40, P22 |
| **II. The horde** | two events for every planet, the second batch of enemies, the Hollow Cosmonaut and proper boss phases, mini-bosses of their own | P09, P11, P13, P20 |
| **III. The journey** | the crash site as a place, planets as levels, suit pieces you can see, the turtle and the way home, the worlds Pebble and Brrrr-9, things to find | P33, P34, P35, P15, P17, P16 |
| **IV. One more run** | chests, shops and shrines for guests, about 50 quests, difficulty beyond the tiers, codex, New Game+, gamepad, performance, a last audit | P14, P21, P23 to P29 |

Open defects, with stable numbers: `docs/KNOWN_ISSUES.md`.

---

## 6. Decisions only the user can make

1. **The recordings.** This repository is public and the licence does not allow handing the recordings out as files. They are
   kept out of it, so whoever builds from a fresh clone gets the synthesised sound. Making the repository private would
   let them live in it.
2. **Does a joiner's progress count?** Today only the host's save grows.
3. **Balance.** Every number was tuned against bots. It wants an evening with a person.

---

## 7. Learned the hard way

`CLAUDE.md` has the hard rules. These are the ones that keep costing time:

- **`headless.rs` has its own copy of the system list.** Whatever simulates, and every message it sends, goes in both.
- **Anything that changes the world is `.run_if(net::is_simulating)`.** A remote astronaut never gets `Player` or `PlayerState`, and
  every per-machine `.single()` needs `With<LocalPlayer>`.
- **No draw from the seeded random numbers may depend on this machine** (its save, its settings), or two machines build
  different worlds.
- **Whatever is drawn for the first time in the middle of a fight** makes the screen flash black while the graphics card
  gets ready. It belongs in the curtain's understudies (`src/curtain.rs`).
- **The sound desk lives on the audio thread** and must never wait, allocate much, or free anything big (`src/mixer.rs`).
- **Never kill a program by its name.** The user may be playing.
