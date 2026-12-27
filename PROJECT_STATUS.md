# ASTROBONK: project status

**The canonical status page. Update it and `DEVLOG.md` at every handoff.** The plan is `docs/DIRECTORS_CUT.md`
(what the game should be) and `docs/BUILD_PLAN.md` (the packages). The history is `DEVLOG.md`.

- **Last update:** 2026-12-27.
- **What it describes:** the branch `claude/pensive-keller-0cood4`, [pull request 1](https://github.com/thesameoldthing88/Astrobonk/pull/1).
  `main` still holds the prototype of 2026-07-26 (`99d012f`); the audit of that code is in the history of this file.

---

## 0. The short version

1. **Act I of the director's cut is finished**: small round planets, a hero with a face, a horde with faces,
   the kill that goes into orbit, recorded sound and voices, and a face of its own from the title to the receipt: a
   small moon with Milo on the edge of it, a turtle on a bad television, a wardrobe inside the capsule, a drawn map.
   **Act II is built**: the sky does something of its own twice on every planet, seven new neighbours, nine bosses, and the
   great ones are three fights each. Reviewers who did not build it are still at two of its three lanes.
2. **The game is playable from the menu to the end of a three-planet chain**, alone or with up to four players on a
   network, with a mouse and keys or with a pad. Three planets, twelve suits, 16 weapons with 16 evolutions, 39 items,
   23 tomes, 23 enemies, 8 elite kinds, 9 bosses, 6 planet events.
3. **What is missing for the whole game** (Acts III and IV, being built): one road over six worlds instead of a choice of
   planets and tiers, the crash site as a place, two more worlds, home, visible suit upgrades, about 35 quests, difficulty
   beyond the three tiers, the codex and New Game+. See section 5. (Nobody has held a real pad to it yet.)
4. **Nobody has play-tested the new build yet.** Everything below was verified by automated runs, films and photographs
   made on a virtual display, and measurements. How it feels in the hand and in the ear is for a person to say.

---

## 1. What the game is

A third-person survivors roguelite on planets small enough to run around.

- **Weapons fire themselves; movement is the skill.** Slide into a bowl, jump off its lip, float, land in the slide.
- **The planets are really small:** the Moon has a radius of 64 m, Mars 76 m, the Dark Moon 54 m (`src/content/planets.rs`).
  A lap of the Moon takes about 45 seconds. The horde comes over the horizon head first.
- **A stage** lasts 10, 9 and 8 minutes. Something happens in the sky twice (on the Moon between 8:20 and 7:20, and
  between 5:00 and 2:40), mini-bosses come at 7:00 and 2:00 on the clock, the boss at 1:30. A dead boss opens the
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
| 2 | **The planets are the levels**, a journey and not a map picked from a menu. | Runs chain Moon, Mars, Dark Moon, and the map is a line drawn home. It still offers planets and tiers; the brief for one road over six worlds is `docs/ACT_THREE.md` (P33). |
| 3 | **ONE astronaut is trying to get home to his PET TURTLE.** His suit **visibly upgrades from planet to planet.** | He is Milo, he has a face, and Dot talks to him about the turtle. The turtle himself, the way home and the visible upgrades are Act III (P33 to P35). |
| 4 | **The 12 astronauts are 12 SUITS**, with their signature weapons and passives. | Done (P32). |
| 5 | **Death sends you back to the crash site.** Suit upgrades and story persist, Hades-style. | He wakes at a crash site on every planet. The place you walk around in between runs is P33. |
| 6 | **Cartoon-spooky: funny AND frightening, E10+.** | In the horde and the neighbours, the bosses, the whiteout, the sound, the voices and The Static. |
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

| Keys | A pad | What it does |
|---|---|---|
| W A S D, mouse | left stick (or D-pad), right stick | move, look |
| Space | lower button, left trigger | jump; hold it to go higher; jump as you land to keep your speed |
| Shift, Ctrl or C | right button, right trigger | slide; in the air, slam |
| E | left button | chests, shops, shrines, the way to the next planet |
| F, Q | upper button, right bumper | flashlight; blink to the other side of the planet, with the item for it |
| 1 to 4, R, B, X | the glove; left button, upper button, left bumper | cards: pick, deal again, ban, skip |
| Esc | menu button; back is the right button | pause and settings |
| arrow keys, Enter | stick or D-pad, lower button | every page of the menus, without the mouse |

Each of them can be changed on the page HANDS of the settings (`src/input.rs` has the table, `docs/PRESENTATION.md` the
reasons).

**Tests.** `tools/dev/` has everything: `build.sh`, `smoke.sh` (six runs without a window), `win.sh` (the real game on a virtual
display, with pictures), `film.sh` (a scene as a film, with sound), `coop.sh` (two windows on one machine),
`windows.sh` (a zip for Windows, tested under wine). `--headless 1200 --feel` measures the controls, `--render-audio <dir>`
the sound, `--dev --tour full` photographs every panel. The smoke runs are not deterministic, even with `--seed`.

**Files on a player's machine:** the save is `%APPDATA%/astrobonk/save.json`, the logs are in `%APPDATA%/astrobonk/logs/`.

---

## 4. Co-op

A host plays and serves (UDP 5011, up to four players); joiners type its address. It has been run on one machine over
loopback, never on two real ones.

- **A joiner has the whole game:** moving, fighting, levelling up and picking cards without stopping anybody else, chests,
  rings, shops and the way out, every enemy, boss and warning, his friends' weapons on his screen and in his
  ear, being revived, the last picture and the receipt. He is paid his own share into his own save, may change his
  suit between two runs, and follows the host into the next one.
- **Missing for a joiner:** the boots and bodies of his friends make no sound; two computers have never tried it.
- Both programs must be the same build: the six letters beside QUIT on the title have to match. A wrong one is refused.

---

## 5. What comes next

| Act | What | Packages |
|---|---|---|
| **I. The feel, done** | every lane reviewed by an agent that did not build it, the title and the menus last; all 32 weapons filmed in a crowd and judged | P01 to P08, P10, P12, P14, P18, P22, P30 to P32, P36 to P42 |
| **II. The horde, built** | two events for every planet, the second batch of enemies, the Hollow Cosmonaut and three fights in every great boss, mini-bosses of their own (`docs/ACT_TWO.md`); the independent review of the neighbours is through, those of the events and the bosses are running | P09, P11, P13, P20 |
| **III. The way home** | one road over six worlds, a door with a bell, the crash site as a place, suit pieces you can see, Pebble and Brrrr-9, the turtle (`docs/ACT_THREE.md`) | P33, P34, P35, P15, P17, P16 |
| **IV. Tell it again** | he tells the story and exaggerates: twelve lies, your own ghost, one shared run a day; fifty-two notes on a fridge, a telescope, hats, chests you throw round the planet; performance, a last audit (`docs/ACT_FOUR.md`). Its first lane, pad and keys and rumble, is in | P16, P21, P23 to P29 |

Open defects, with stable numbers: `docs/KNOWN_ISSUES.md`.

---

## 6. Decisions only the user can make

1. **The recordings.** This repository is public and the licence does not allow handing the recordings out as files. They are
   kept out of it, so whoever builds from a fresh clone gets the synthesised sound. Making the repository private would
   let them live in it.
2. **Balance.** Every number was tuned against bots. It wants an evening with a person.
3. **A licence for the code.** There is no LICENSE file, so for now nobody else may use it.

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
