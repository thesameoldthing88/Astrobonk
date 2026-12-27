# ASTROBONK — Technical Reference

This is the engineering manual for the ASTROBONK codebase: how to build it, how it is wired, what every system and data type does, how the co-op protocol works on the wire, and how to extend it. It is written for a human or an AI picking the project up cold.

**Scope and ground truth.** Everything here describes the code at commit `99d012f` (2026-07-26, "Fix two live co-op bugs and make the interactable layout save-independent"). Every factual claim cites `path:line` in that tree. When this document and the code disagree, the code wins. Behaviour that was derived by reading code but never reproduced at runtime is marked *code-derived*. Line citations into other documents (`GDD.md`, `PROJECT_STATUS.md`, `DEVLOG.md`) refer to those files as committed at `99d012f`; later revisions renumber them, so read them with `git show 99d012f:PROJECT_STATUS.md` and so on.

**Companion documents.**

| Document | What it is | Status |
|---|---|---|
| `GDD.md` | The full game design document (vision, systems, content, roadmap) | Design intent as committed at `99d012f`; its "current build state" section predates the co-op work. The 2026-09-26 `PROJECT_STATUS.md` (section 0) says it is being rebuilt from `plan/` |
| `DESIGN.md` | The original Megabonk research digest and v0.1 architecture sketch | Historical |
| `PROJECT_STATUS.md` | Status page | Rewritten on 2026-09-26 alongside this document (the version committed at `99d012f` was stale after co-op Stage 5) |
| `DEVLOG.md` | Session log | Updated on 2026-09-26 with the 2026-07-26 Session 3 entries and the 2026-09-26 catch-up session (the version committed at `99d012f` stopped at 2026-07-24, session 2k) |
| `src/net.rs:1199-1262` | "NETCODE NOTES" running log | Stale after Stage 3 |
| `docs/KNOWN_ISSUES.md` | The defect tracker, with full write-ups, repros and suggested fixes; uses the same H/M IDs as section 22 | Current at `99d012f` |
| `docs/CONTENT_CATALOG_v0.1.md` | Exhaustive catalog of every piece of content with its numbers | Current at `99d012f` |
| `plan/` | The forward plan for the full game | Written separately |
| **this file** | Technical reference for the code as it is | Current at `99d012f` |

---

## Contents

1. [Quick facts](#1-quick-facts)
2. [Building and running](#2-building-and-running)
3. [Command-line flags](#3-command-line-flags)
4. [The headless smoke harness](#4-the-headless-smoke-harness)
5. [Module map](#5-module-map)
6. [App state machine, run phases and the pause model](#6-app-state-machine-run-phases-and-the-pause-model)
7. [Schedules and systems (every system)](#7-schedules-and-systems-every-system)
8. [ECS data model (every component and resource)](#8-ecs-data-model-every-component-and-resource)
9. [Local message types](#9-local-message-types)
10. [Math and world model](#10-math-and-world-model)
11. [Gameplay rules as implemented](#11-gameplay-rules-as-implemented)
12. [Seeded RNG streams and the determinism contract](#12-seeded-rng-streams-and-the-determinism-contract)
13. [Save format](#13-save-format)
14. [Co-op netcode protocol](#14-co-op-netcode-protocol)
15. [Session log format](#15-session-log-format)
16. [Rendering and asset pipeline](#16-rendering-and-asset-pipeline)
17. [Audio and music synthesis](#17-audio-and-music-synthesis)
18. [UI structure](#18-ui-structure)
19. [Performance notes and budgets](#19-performance-notes-and-budgets)
20. [Bevy 0.18 gotchas this project hit](#20-bevy-018-gotchas-this-project-hit)
21. [How to add content and systems (step by step)](#21-how-to-add-content-and-systems-step-by-step)
22. [Known defects index](#22-known-defects-index)
23. [Appendix A: tuning constants](#appendix-a-tuning-constants-srcconfigrs)
24. [Appendix B: content tables](#appendix-b-content-tables)

---

## 1. Quick facts

| Item | Value | Where |
|---|---|---|
| Genre | Third-person 3D survivors roguelite on tiny spherical planets | `GDD.md` |
| Language / engine | Rust 2021 edition, Bevy 0.18.1 | `Cargo.toml:4,7` |
| Source size | 16,042 lines across 40 `.rs` files (26 in `src/`, 8 in `src/content/`, 6 in `src/ui/`) | `src/` |
| External assets | None for the eye: every mesh, texture and letter is built in code. For the ear, one sealed file of recordings that is not in the repository (`docs/SOUND.md`); without it every sound is synthesized in code, in the background, once the game is up | `src/meshkit.rs`, `src/bank.rs`, `src/synth.rs`, `src/sfx.rs`, `src/score.rs` |
| Binary | One crate, one binary `astrobonk` (windowed game and headless smoke test in the same exe) | `src/main.rs:51-70` |
| Players | Solo, or co-op for up to 4 (`MAX_PLAYERS`); only 2 have ever been tested, and only on one PC | `src/net.rs:38` |
| Netcode | Host-authoritative listen server, bevy_replicon 0.40.4 + bevy_replicon_renet 0.16.0, renet netcode over UDP, direct IP, port 5011 | `src/net.rs:21-38` |
| Simulation clock | Variable `dt` in `Update`; there is no `FixedUpdate` simulation | `src/main.rs:184-333` |
| Enemy cap | 1200 per party-size factor (1200 solo, up to 3600 at 4 players) | `src/config.rs:30`, `src/enemies.rs:568,592` |
| Save | JSON at `%APPDATA%/astrobonk/save.json` | `src/save.rs:107-112`, `src/config.rs:65-66` (the folder on every system: `src/home.rs`) |
| Session logs | `%APPDATA%/astrobonk/logs/session-<unix-seconds>.log` (the newest twenty) | `src/playlog.rs:33-38,56-60` |
| Tests | No unit or integration tests; the headless smoke harness (section 4) is the only automated check | `src/headless.rs` |

---

## 2. Building and running

### 2.1 Toolchain

| Item | Requirement / observed | Notes |
|---|---|---|
| Rust | Stable. The dev machine builds with `rustc 1.96.0` on `stable-x86_64-pc-windows-msvc` | There is no `rust-toolchain.toml`; any recent stable that Bevy 0.18.1 accepts works |
| Target | Developed and played on Windows x86_64 (MSVC). What is Windows-only is in `src/home.rs` (no console beside the game, a message box after a crash). The same file finds the folder for saves and logs on every system | Linux and macOS builds are untested |
| C/C++ toolchain | MSVC build tools (Visual Studio Build Tools) on Windows, as for any Bevy project | |
| Cargo features | `bevy` with default features plus `wav` (`Cargo.toml:7`). Nothing needs `wav` any more: the game's sound is one `Decodable` (section 17.1) | |

### 2.2 Dependencies

| Crate | Requested (`Cargo.toml`) | Resolved (`Cargo.lock`) | Why it is here |
|---|---|---|---|
| `bevy` | `0.18.1`, features `["wav"]` | 0.18.1 | Engine |
| `serde` | `1` with `derive` | 1.0.228 | Save file and wire message derives |
| `serde_json` | `1` | 1.0.150 | Save file format |
| `rand` | `0.8` | 0.8.7 | All randomness (`StdRng` for seeded streams, `thread_rng` elsewhere) |
| `bevy_replicon` | `0.40.0` | 0.40.4 | Replication, messages, client/server state |
| `bevy_replicon_renet` | `0.16.0` | 0.16.0 | renet transport backend for replicon (pulls `renet` 2.0.0 and `renet_netcode` 2.0.0) |

**The replicon pins are load-bearing.** The next releases of `bevy_replicon` and `bevy_replicon_renet` depend on Bevy 0.19; letting cargo upgrade them links two Bevy versions into one binary (`PROJECT_STATUS.md:52-53`, commit `a0924d2`). Do not run `cargo update -p bevy_replicon` without moving the whole project to Bevy 0.19. `Cargo.lock` is committed and resolves `rand` twice (0.8.7 for this crate, 0.9.5 for a dependency); only 0.8.7 is used by our code.

### 2.3 Profiles

| Profile | Settings | Effect |
|---|---|---|
| `dev` | `opt-level = 1` for this crate; `opt-level = 3` for every dependency (`Cargo.toml:14-18`) | A playable debug build: Bevy and friends are fully optimized, our code keeps debug assertions (integer-overflow checks included) and fast incremental builds. Typical no-op rebuild about 0.4 s; the debug exe is about 98 MB |
| `release` | `lto = "thin"`, `codegen-units = 1` (`Cargo.toml:20-22`) | Ship build. Slow link, about 69 MB exe. This is what playtests should use |

Debug assertions matter: the project already hit one debug-only integer-overflow panic (crater-width hash, fixed with `wrapping_mul`, `src/sphere.rs:97`; `DEVLOG.md:332`). Always hash with `wrapping_*` arithmetic.

### 2.4 Everyday commands

| Goal | Command |
|---|---|
| Build (dev) | `cargo build` |
| Run the game (dev) | `cargo run` |
| Ship build | `cargo build --release` then run `target/release/astrobonk.exe` |
| Main smoke test | `cargo run -- --headless 2400` (or run the built exe with the same flags) |
| Boss-path smoke | `cargo run -- --headless 1200 --fast-boss` |
| Two-player host smoke | `cargo run -- --headless 2400 --coop2` |
| Two instances on one PC | Instance A: `astrobonk.exe --host --autodrop --netlog` ; instance B: `astrobonk.exe --join 127.0.0.1 --autodrop --netlog` (see 3.3) |

`cargo build` currently finishes with 0 errors and 35 warnings (unused imports and variables, never-read fields such as `Joint.lag` at `src/player.rs:100` and `PlanetDef.sky`/`meteor_showers`, and the never-called `net::disconnect` at `src/net.rs:1133`). None of the warnings is load-bearing.

### 2.5 Windows notes

| Topic | What to know |
|---|---|
| Console window | There is no `#![windows_subsystem = "windows"]` attribute, so the exe opens a console window next to the game. `info!`/`warn!` output and the `--netlog` and headless output go there. Closing the console kills the game, and on a panic the console closes too; that is why the session log file exists (section 15) |
| Locked exe | Windows locks a running `.exe`. `cargo build --release` fails to replace `target/release/astrobonk.exe` while any instance of it is running. Close the game first |
| Killing processes | Never kill the game by image name (`taskkill /IM astrobonk.exe` or `Stop-Process -Name astrobonk`). The user may have a playtest instance open. Kill only the PID you started |
| Stale binaries | Build output is not in the repository (`target/` is git-ignored), and a locally built release exe can silently lag the source: on the development machine at the time of writing, the release exe predated HEAD by 4 minutes and lacked the last commit's fixes. Rebuild before any playtest, and give both co-op machines a byte-identical exe (the protocol check does not catch field-layout changes, see 14.2) |
| Firewall | The host binds UDP `0.0.0.0:5011` (`src/net.rs:1073`). Windows Defender Firewall prompts on first host; allow it on private networks, or add an inbound UDP 5011 rule, before a two-machine test |
| LAN address | The host's menu prints the LAN IP picked by `net::local_ip()` (`src/net.rs:1051-1060`), a UDP-connect trick that sends nothing. Behind a VPN it can pick the wrong interface; use `ipconfig` to confirm. The note is currently written in the same click that leaves the main menu, so it is effectively invisible (`src/ui/menus.rs:265-270`); press BACK to see it |
| Save and logs | `%APPDATA%\astrobonk\save.json` and `%APPDATA%\astrobonk\logs\`. Delete `save.json` to start a fresh profile |
| Shells | Both PowerShell and Git Bash work. From Git Bash use forward slashes: `./target/debug/astrobonk.exe --headless 2400` |

---

## 3. Command-line flags

All flags are plain `std::env::args()` tokens; there is no argument parser. Several are re-read every frame by run conditions (`src/main.rs:164,170`), which is harmless but means the dev CLI ships in release builds.

### 3.1 Flag reference

| Flag | Argument | Mode | Effect | Read at |
|---|---|---|---|---|
| `--headless` | optional tick count, **only** the token directly after the flag; default 1500 | Headless | Runs the smoke harness instead of the game (section 4). `--headless --coop2 2400` runs 1500 ticks because `--coop2` is not a number; write `--headless 2400 --coop2` | `src/main.rs:53-54` |
| `--fast-boss` | none | Headless | Veteran tomes (Damage 20, Health 20), clock at 95 s (boss mark is 90 s), `elapsed = 570` (full late-game spawn mix); skips the zero-kill check, requires the boss to spawn | `src/main.rs:55`, `src/headless.rs:204-216,338,350` |
| `--hero` | hero name (`buzz`, `valentina`, `b0nk`/`bonk`, `yuki`, `chimpo`/`chimp`, `doug`, `reticle`, `nova`, `ironclad`, `fortuna`, `aurora`, `gristle`; case-insensitive) | Headless | Starting hero; default Buzz; unknown names fall back to Buzz | `src/main.rs:56-61`, `src/content/characters.rs:218-235` |
| `--planet` | a world: `moon`, `mars`, `pebble`, `brrrr9`, `darkmoon`, `home`, `camp` | both | Puts him down there with nothing, as a run on the Moon begins (`RunState::from` stays 0). An unknown name prints the list and stops | `PlanetKind::from_args`, `RunState::put_down` |
| `--from` | a world with a fight | both | The real thing: a run that begins there, with the lunch box and with the minutes before it already on the clock of the enemies. (Behind `--film` a **number** after `--from` is the camera's second) | the same two |
| `--seed` | `u64` | Headless | Overrides `run_seed` | `src/main.rs:67`, `src/headless.rs:210-212` |
| `--coop2` | none | Headless | Spawns a second (non-local) astronaut `PlayerId(1)`, reproducing a 2-player host without networking | `src/headless.rs:377-379` |
| `--enemydist` | none | Headless | Every 450 ticks prints a histogram of mobile-enemy distance to the nearest astronaut | `src/headless.rs:113-162,292` |
| `--autodrop` | none | Windowed | Boot straight into a run (Buzz on the Moon, or what `--planet` and `--from` say) instead of the main menu. Ignored when `--join` is present | `boot` in `src/main.rs` |
| `--host` | none | Windowed | At startup, start hosting on `--port` or 5011 (`NetRole::Host`) | `src/net.rs:1148-1157` |
| `--join` | IPv4/IPv6 address; default `127.0.0.1` if missing or unparsable | Windowed | At startup, connect to the host (`NetRole::Client`). The client waits for the host's run snapshot before entering the run | `src/net.rs:1158-1172` |
| `--port` | `u16` | Windowed | Port for `--host`/`--join`; default 5011. The menu path always uses 5011 | `src/net.rs:1149-1154,1163-1168` |
| `--botinput` | none | Windowed | Overrides the local `InputIntent` with a slow circle-strafe, so an instance walks with nobody at the keyboard | `src/net.rs:790-796,1145` |
| `--netlog` | none | Windowed | Once a second prints astronaut poses, the world-layout and interactable checksums, and stream statistics (host and client) to stdout | `src/net.rs:800-880`, `src/netenemy.rs:1269-1386` |
| `--autopick` | none | Windowed | Takes option 1 of every card panel and closes chest/shop panels immediately | `src/main.rs:166-171,455-480` |
| `--stagenow` | none | Windowed | About 20 s into the first world the host sends the squad through the door to the next | `dev_stage_now` in `src/main.rs` |
| `--render-audio` | a directory, and optionally a word | No window | Renders every sound and score to WAV files through the real mixer, writes `report.txt`, exits with status 1 if one of them would not do (section 17.6) | `src/main.rs`, `src/ears.rs` |
| `--tape` | a WAV file | Headless; windowed with `--dev` | Records what the run sounds like (section 17.6). Needs no sound card | `src/headless.rs`, `src/audio.rs` (`roll_tape`) |
| `--bossnow` | none | Windowed | On the first in-run frame (host or solo), winds the clock to 4 s before the boss's mark and marks both minibosses as spawned | `src/main.rs:504-520` |
| `--warp` (with `--dev`) | `noon`, `dusk` or `night` | Windowed | A second into the run, sets the local astronaut (host/solo only) where the sun stands high, just on the lit side of the terminator, or deep in the night, facing away from the sun — the toon look's windowed checks (section 16.9) | `dev_warp` in `src/main.rs` |

### 3.1b Flags added since (packages P05 to P42)

The comment above the code that reads a flag has the details. Flags marked *dev* need `--dev` as well; the ones
marked *headless* do nothing in a window.

| Flag | Where | What it is for |
|---|---|---|
| `--dev` | windowed | turns on the developer flags, `--seed` in a window, T (shows the first-run radio lines again) and the `CURTAIN late` log |
| `--fullscreen` | windowed | with any other argument the game opens in a window; this asks for the whole screen anyway |
| `--picture 0.72`, `--picture auto` | windowed | how many pixels the world is painted with, as a share of the window's side (`src/picture.rs`). Without it a game started with arguments paints all of them, and one that was double-clicked goes by SETTINGS > DISPLAY |
| `--suit NAME`, `--peer-suit NAME` | both | the suit to wear (`--hero` still works); the second astronaut's, with `--coop2` |
| `--feel` | headless | measures the controls (how high, how far, how fast, how soon) and fails if one leaves its range |
| `--coop4`, `--revive`, `--cascade`, `--duos`, `--dropin` | headless | a squad of four; the Beacon and a revive; STATIC CASCADE; the named combos; somebody joining late |
| `--comet-peer`, `--storm-peer` | headless | a comet combo, or the dust storm (Mars), around the second astronaut |
| `--event NAME` | both, dev in a window | `eclipse`, `stars`, `storm`, `devils`, `bloom` or `whiteout`, three seconds after every landing (section 11.15). Without `--planet` it goes to the world that has it; an unknown name prints the list and stops. Headless it is also held to its promises (`src/headless/event_probe.rs`), unless `--loose` says to leave the bots alone. `--at SECS` has it come later |
| `--journey` | headless | **the whole road**, from the Moon to the garden: a clock wound on, a bell rung on some worlds and left alone on others, every boss finished, every door gone through, and every promise of `docs/ACT_THREE.md` §1 looked at on every stop (`src/headless/road.rs`). `JOURNEY OK` or one `FAIL: the journey: ...` line for each that was not kept. Also with `--coop2` and `--coop2 --guests`, where the second astronaut rings and goes first. `--journey --balance` walks it at the game's own pace with a bot who cannot die, and prints what he holds at each door (what the lunch box is measured against) |
| `--evening` | headless, with `--planet camp` | an evening at the camp, step by step, alone or with `--coop2` (section 6.7) |
| `--skies` | headless | a whole stage with nothing asked for, on the game's own clock, turned forward where there is nothing to see: two events, each inside its window, and the boss by himself (3600 ticks are enough) |
| `--chase` | windowed, dev | this machine's own astronaut goes to where the event happens: into a devil, under a star, into the storm. With `--netlog` every machine then says once for each second of the event where everything in it is, and what became of its man (`src/events/witness.rs`). The event is put on again eight seconds after it is over, for a joiner who came late |
| `--weapons LIST`, `--items LIST`, `--tomes LIST [--tome-rank N]`, `--suits`, `--techs` | headless | puts each through its paces and fails if one does nothing (`--tomes` works in a window too, dev) |
| `--bestiary [LIST]`, `--daynight`, `--hazards`, `--minibossnow`, `--staticnow`, `--overflow` | headless | the same for enemies, the night, the ground's own dangers, mini-bosses, The Static, and a horde over the cap |
| `--choices`, `--deathsave`, `--assist`, `--balance` | headless | the card economy, the one death-save, the assists; `--balance` prints numbers and judges nothing (and says of each boss when it came, and how long it stood) |
| `--boss NAME [--phase N]` | both (windowed: dev) | that boss, in that fight, a second into the run, on his own world; a bot with an average hand of cards and good feet fights it to its end. Names: `jr rover worm welcome drill judge phone ballerina cosmonaut`. Headless it fails if the boss cannot be finished, or if nobody answered the Cosmonaut; `BOSS OK` says how long each fight took, `BOSS TALLY` what did the damage and from how far off |
| `--bare`, `--seed N`, `--mortal`, `--unhurt`, `--off METRES`, `--daft`, `--mark 1\|2`, `--timer SECS`, `--cost` | with `--boss` | the bot has only what he landed with; the same cards every time; he can die of it (headless he cannot, otherwise); nobody can (in a window); he keeps that far away; he gets out of the way of nothing; he is as strong as at the first or the second mini-boss; so much is left on the clock when a stage boss stands there (then The Static comes up); what a boss costs a frame, piece by piece |
| `--netlog` with `--boss` | windowed, dev | every step of the fight as this machine saw it begin, every throw and every beat on which the ground let go, a `BOSS LOG` line each: two logs side by side say whether two windows had the same fight |
| `--fine N` | windowed, dev | no step of the world is longer than an Nth of a second, however long a picture takes: without a graphics card the game then goes slowly, and not in strides of a quarter of a second, in which nobody is ever thrown anywhere |
| `--give LIST`, `--levelupnow`, `--evolvenow`, `--enemies LIST` | windowed, dev | weapons, three level-ups, an evolution, chosen enemies, a few seconds in |
| `--downpeer`, `--splitsquad` | windowed, dev | a teammate goes down; the squad stands at opposite poles |
| `--sun RAD`, `--sunshrink 0..1`, `--staticsoon`, `--warp noon/dusk/night` | windowed, dev | the hour, and how soon it ends |
| `--a11y LIST` | windowed, dev | accessibility settings for one run |
| `--techbot` | windowed, dev | the bot slides, slams, grinds and blinks |
| `--film bell`, `ajar`, `through`; `--photo door`, `way:60`, `hoard` | windowed, dev | the front door: he comes over the horizon and rings; it opens; he goes in. And stills of it, of the way there from so many metres off, and of the chest somebody pays out in |
| `--film SCENE`, `--photo LIST`, `--gallery SHEETS`, `--sheet LIST`, `--tour STOPS` | windowed, dev | **the ways to look at it**: scenes frame by frame, places, models, interface parts, every state of a run. The first lines of `film.rs`, `photo.rs`, `gallery.rs`, `ui/sheet.rs` and `ui/tour.rs` list what each can show. `--photo-out PREFIX` says where to put the pictures |
| `--clock`, `--without` (with `--film`) | windowed, dev | what a drawn frame of the scene costs, second by second, in the processor's time; and the scene of an event without the event, to compare it with |
| `--pad FILE` or `--pad "LINE; LINE"` | windowed, dev | a pad that is not there plays by itself (`input/robot.rs` has the words; scripts in `tools/dev/pads/`). Ends with `PAD OK`, or `PAD FAIL at` the line it could not do, and an error |
| `--reach [STOPS]` | windowed, dev | goes through every page and every tab, walks the finger to everything on it and home again, and reads whether all of it is big enough and on the glass (`input/reach.rs`). With `--autodrop` the pages of a run come first. `--reach broken` breaks two of them on purpose |
| `--felt` | windowed, dev | prints `FELT low high` whenever the motors of a pad are told something |
| `--paced [N]` | windowed, dev | SETTINGS > DISPLAY > PICTURES A SECOND counts for a game started with arguments too (or N of them a second), and it prints how long forty of them took |
| `--uistats` | windowed, dev | what the interface wrote since the last frame, so that a quiet screen can be seen to write nothing; and any words that have lost their page |
| `--crowd N`, `--bench N` and their `--crowd-…`, `--bench-…` options | windowed, dev | a crowd to look at, a crowd to time (`horde/crowd.rs`) |
| `--ghosts` | windowed, dev | asks every draw the renderer has kept from the frame before whether that body is still there, in that mesh, under that number (`ghosts.rs`). A `GHOST` line in the log is a bug, whether anybody saw it or not |
| `--bank FILE` | dev | another set of recordings for one run (section 17) |

### 3.1c The scripts in `tools/dev/`

| Script | What it does |
|---|---|
| `build.sh` | builds this checkout, leaves the program at `./.astrobonk-bin`. `QUICK=1` leaves our own code unoptimised: twice as fast to build, far too slow to judge |
| `smoke.sh` | the runs that must say PASS, the three journeys over the whole road among them (`JOBS=n`, `BIN=path`) |
| `probes.sh [outdir]` | every staged headless test, one line each (`ONLY="--guests"` for those with that in them) |
| `pace.sh <name> [runs] [args]` | how a run goes for the bot, several seeds side by side: kills, level and air by the clock |
| `win.sh SECS PREFIX [args]` | the real game on a virtual display, a screenshot every 8 s (`EVERY=n`, `SIZE=WxH`) |
| `film.sh SCENE PREFIX [args]` | a film scene, its frames, a contact sheet and a clip; `SOUND=1` records the sound too |
| `reel.sh PREFIX --visit title/5` or `--autodrop --tour cards:3` | the same of any page or any state of a run (`ui/reel.rs`); `--hands 2:Digit2,3:click@230x414` presses keys on the way |
| `coop.sh SECS PREFIX [args]` | a host and joiners over loopback (`CLIENTS=n`, `HOST_ARGS`, `JOIN_DELAY`, `CLIENT_BOT=0`, `HOST_BOT=0`; `HOST_HOME` and `CLIENT_HOME` are the saves they bring) |
| `sky_twice.sh EVENT PREFIX [SECS] [args]` | a planetary event in two windows over loopback, and the two logs held next to each other: the same event, the same second, the same places, and a joiner who went looking for a devil or a star has met it |
| `windows.sh OUT.zip` | a Windows build that can be double-clicked: built afresh, with its icon and without a console, smoke-tested under wine. `windows.sh --check` only compiles, for whatever stands under `#[cfg(windows)]` |
| `shaders.sh [OUTDIR]` | would Microsoft's old shader compiler take every shader of ours? The game writes them down (a build of its own that pretends to be a DirectX 12 machine, `src/dump.rs`: title, a run on a weak machine, every world with a fight), `tools/shaders` translates them as wgpu does and asks the real thing under wine. Before a Windows build, whenever a shader or a material has changed |
| `flashes.py FILM.mp4 ...` | does it flash? A film by `film.sh` or `reel.sh` (every picture of it, no `--every`), measured the way broadcasters do: FAIL is more than three flashes in a second over a quarter of any third of the picture, LOOK is more than two; `--strip OUT.png` shows the second in question. What merely goes past him is not a flash |
| `audio_sheet.py DIR` | pictures of what `--render-audio` made |
| `setup.sh` | the system packages all of this needs, on a bare Linux machine |

### 3.2 Flag interactions and traps

| Combination | What happens |
|---|---|
| `--host` without `--autodrop` | *Code-derived:* should panic as soon as the host is networked and no run has happened in this process, because `stream_enemies` takes a non-optional `Res<CurrentPlanet>` and `CurrentPlanet` is first inserted by `enter_run` (`src/netenemy.rs:284`, `src/main.rs:446`). Clicking HOST CO-OP in the menu before any run hits the same path |
| `--join` with `--autodrop` | `--autodrop` is ignored; the joiner enters the run only when the first `RunSnapMsg` arrives (`src/main.rs:354-376,398`) |
| Joining while the host is in its menus | The joiner builds the host's placeholder or previous world and does not rebuild when the host starts at stage 0 (bug H8, section 22). Connect after the host is in the run |
| `--stagenow` on the client | Does nothing there; the client follows the host |
| `--bossnow` and `--stagenow` on a client | No-ops; clients never own the clock (`src/main.rs:491,509`) |
| `--seed`, `--hero`, `--planet` in windowed mode | Ignored; they are read only by the headless branch |

### 3.3 Recipes

| Goal | Commands |
|---|---|
| Hear (or see) the sound | `astrobonk --render-audio out` ; `tools/dev/audio_sheet.py out` ; `astrobonk --headless 4300 --tape run.wav` |
| Walk-test input routing | A: `astrobonk.exe --host --autodrop --netlog` ; B: `astrobonk.exe --join 127.0.0.1 --autodrop --botinput --netlog`. On A, player 1's `dir` should trace B's circle while A's own astronaut stands still (`src/net.rs:1204-1215`) |
| Build-sync test (both levelling) | Add `--autopick --botinput` to both instances; without `--autopick` a bot client stalls on its first level-up panel |
| Stage-follow test | A: `--host --autodrop --stagenow --autopick --netlog` ; B: `--join 127.0.0.1 --autodrop --autopick --netlog`. About 20 s in, both should log a Moon to Mars rebuild |
| Boss lane test | Add `--bossnow` to the host |
| Layout parity check | With `--netlog`, compare `layout_sum=` and `inter_sum=` on both machines each second. `inter_sum` legitimately differs when the two saves disagree on `chimp_freed` (the cage is per-machine) |

---

## 4. The headless smoke harness

`astrobonk --headless [ticks]` (`src/main.rs:53-70`) runs `headless::run_headless` (`src/headless.rs:182-359`) instead of the game: a separate `App` with no window, no renderer, no sound card and no networking, driven by a bot, with a fixed 33 ms step. It prints a summary and exits with status 1 on failure. It is the only automated test.

### 4.1 How the headless app differs from the real one

| Aspect | Headless (`src/headless.rs`) | Real game (`src/main.rs`) |
|---|---|---|
| Plugins | `MinimalPlugins` with `ScheduleRunnerPlugin::run_once()`, `TransformPlugin`, `StatesPlugin`, `AssetPlugin` (`:191-196`) | `DefaultPlugins`, `NetPlugin`, `RemoteVisualsPlugin`, `EnemyStreamPlugin`, `PlayLogPlugin` (`:72-89`) |
| Time | `TimeUpdateStrategy::ManualDuration(33 ms)` (`:197`); the loop calls `app.update()` once per tick (`:306-313`) | Real frame time |
| Networking | None. `NetRole` does not exist; the co-op code paths are exercised only through `--coop2`'s second astronaut. Of the net module's types only the local `GrantOut` message is registered, because `pickup_update` writes it (`:238`) | Full `NetPlugin` |
| Save | `MetaSave::default()`, never loaded or written (`:203`) | Loaded at boot, written at results |
| State | `insert_state(AppState::InRun)` directly (`:304`); `headless_enter` runs at `Startup` and builds the world (`:361-382`) | Menus and `enter_run` |
| System list | A hand-maintained duplicate of the simulation (`:246-301`) with these differences: no `gather_local_input`/`player_input` (the bot writes `vel_t` directly), no `aura_follow`, `animate_player`, `interact_system`, `gem_merge`, `death_watch`, `bank_results`, UI, camera or net systems; the enemy chain and the combat chain are gated only on `playing` (no `AppState` check, no role gates); `charge_shrines`, `pickup_update`, `run_clock`, `levelup_trigger`, `comet_system` and `dust_storm_system` join the combat chain | Section 7 |
| Pause model | No `phase_time_control`, so virtual time never pauses. The bot resolves any `LevelUp`/`Modal` phase the next time `bot_drive` runs (usually the following tick, since `bot_drive` is unordered relative to `levelup_trigger`) | Section 6.3 |
| Assets | `Assets<Mesh>` and `Assets<StandardMaterial>` exist so spawn code runs unchanged; nothing renders | |

Because the list is duplicated, **any new simulation system must be added to both `src/main.rs` and `src/headless.rs`**, and any new message a simulation system writes must be `add_message`'d in both.

### 4.2 The bot

| System | Behaviour | Where |
|---|---|---|
| `bot_drive` | If the phase is `LevelUp` or `Modal`: applies option 1 of the choice panel to the **local** astronaut only (decrementing `pending_levelups` for level-ups), closes chest and shop panels, and sets `Playing`. Otherwise, for every astronaut: below 45% HP it runs directly away from the nearest non-pot enemy; above, it chases the nearest XP gem within 30 m; with neither, it wanders on a heading that rotates at 0.25 rad/s. Speed is 85% of the run speed, written straight into `Player.vel_t` and `facing` | `src/headless.rs:22-110` |
| `bot_watchdog` | Every tick: panics with `SMOKE FAIL: enemy cap breached (N)` if live `Enemy` entities exceed `ENEMY_CAP + 400`, and with `SMOKE FAIL: non-finite run state` if the local HP or the run timer is not finite. Every 300 ticks (9.9 s) prints a progress line | `src/headless.rs:164-180` |
| `enemy_distance_probe` | `--enemydist` only: histogram of mobile enemies (pots excluded) by great-circle distance to the nearest astronaut, buckets <20, <40, <60, <80, <120, <200, 200+ m | `src/headless.rs:116-162` |

The run stops early when the phase becomes `Dead` (`src/headless.rs:308-312`).

### 4.3 Output

```
ASTROBONK headless smoke: 2400 ticks @33ms hero=BUZZ planet=Moon seed=None
  t=  59s timer=540.7 lvl=2 kills=7 hp=22 enemies=173 gold=0 static=false
  ...
--- SMOKE SUMMARY ---
phase=Playing level=7 kills=155 gold=57 hp=35/106 timer=521 enemies=92 comets=2 storm[spawned=false active=false] boss_spawned=false boss_dead=false
SMOKE OK
```

Progress lines come from `bot_watchdog` (`src/headless.rs:174-179`); the summary from `src/headless.rs:327-331`. `enemies=` counts every `Enemy`, so it includes pots (60 on the Moon at the start).

### 4.4 Pass/fail rules

| Check | Fails when | Skipped when | Where |
|---|---|---|---|
| Enemy cap | Live `Enemy` count > 1600 at any tick (panic) | never | `src/headless.rs:166-169` |
| Finite state | Local HP or `RunState.timer` is NaN/infinite (panic) | never | `src/headless.rs:170-173` |
| Stuck panel | Final phase is `LevelUp` or `Modal` | never | `src/headless.rs:334-337` |
| Something died | `run.kills == 0` | `--fast-boss` | `src/headless.rs:338-341` |
| XP pipeline | Summary level < 2 while `kills > 50` | never | `src/headless.rs:342-345` |
| Spawner alive | No live `Enemy` and the boss is not dead | never | `src/headless.rs:346-349` |
| Boss path | `--fast-boss` and `boss_spawned == false`; or the boss was there and nobody was hurt by anything in the whole run (a crush at the end of a stage that touches nobody is not one) | not `--fast-boss` | `src/headless.rs` |
| Sound | The world's score was not put on, he walked without a sound, 30 kills and none was heard, or the boss or The Static came and the band did not notice; or one of the two things the bot never does (join a game, jump) went unheard in its own little test | never | `src/ears.rs` (`Heard::judge`), `audio::self_check`, `music::self_check` |

If none fail it prints `SMOKE OK` and exits 0; otherwise it prints each `FAIL: ...` line and calls `std::process::exit(1)` (`src/headless.rs:354-358`).

**Harness bug.** The summary reads the first `PlayerState` from an **unfiltered** query (`src/headless.rs:317`). With `--coop2` that can be the peer, which may have died at level 1, so the XP-pipeline check fails spuriously. The progress lines filter `With<LocalPlayer>` correctly. The fix is `query_filtered::<&PlayerState, With<LocalPlayer>>()`.

### 4.5 The smoke paths and what each proves

| Command | Proves | Does not prove | Status at `99d012f` (debug exe) |
|---|---|---|---|
| `--headless 2400` | Spawner, steering, the weapon chain, kills, drops, XP to level-ups, panel resolution, comet cash-outs, no cap breach, no NaN over about 79 s of sim time | Menus, input, rendering, audio, co-op wire, interactables other than charge shrines | Pass |
| `--headless 2400 --coop2` | Host correctness with two `Player`/`PlayerState` astronauts: shared XP, per-player targeting, run continues while one player is alive. Before Stage 3 this path showed a frozen clock and 0 kills | Anything on the wire; the second astronaut is not driven by `InputIntent` | Pass (last run as `--headless --coop2`, i.e. 1500 ticks) |
| `--headless 1200 --fast-boss` | The boss spawns at the boss mark and the late-game mix (Beamer, Lobber, UFO, Burrower) runs without panicking | That the boss can be beaten: that is `--boss NAME`, where the bot has the cards of that minute and fights it to its end | Pass |
| `--headless 1200 --fast-boss --coop2` | Same, with two astronauts | | Flaky, 1 of 3 passed, because of the summary-query bug above |
| `--headless ... --planet mars` | With `--fast-boss` added the Judge comes, on the Dark Moon the Cosmonaut (a plain 2400-tick run ends about 79 s into a 600 s stage, long before the 90 s boss mark, and before the first event) | | Pass |
| `--headless 1200 --event NAME`, also with `--coop2` | That event, from three seconds after the landing to its end, on every astronaut: each is put where it happens (section 11.15). The schedule itself is checked on 200 seeds in every smoke (`RULES`, "planetary events") | The pictures; the wire | |
| `--headless 3600 --skies` | That what the schedule promises comes true in a real stage: the run's clock, its pages, its boss | | |

### 4.6 Limitations

- **Not deterministic, even with `--seed`.** The step is a fixed 33 ms, but combat, loot, boss placement, level-up cards and the storm draw from `thread_rng` (section 12). Two runs of the same build diverge, so the smoke cannot be a before/after oracle for a refactor (`PROJECT_STATUS.md:141-144`).
- It cannot exercise `InputIntent`, `phase_time_control`, any UI, the renderer, or any network path. The sound systems do run, as far as the line to the mixer (section 17.6).
- Its system list drifts from the real one (section 4.1).

---

## 5. Module map

### 5.1 Files

| File | Lines | Role | Key items |
|---|---|---|---|
| `src/main.rs` | 536 | App assembly. Declares every module, `AppState`, the `playing` run condition, the headless branch, every system registration and its role gate (THE SWITCH), `boot`, `enter_run`, the client run-follow system and the dev systems | `AppState` `:35-44`; `playing` `:47-49`; `main` `:51-335`; `setup_camera` `:337-346`; `client_follow_host_run` `:354-376`; `boot` `:379-404`; `enter_run` `:406-449`; `dev_autopick` `:455-480`; `dev_stage_now` `:484-500`; `dev_fast_boss` `:504-520`; `clear_panels` `:523-536` |
| `src/config.rs` | 99 | Every tuning constant (movement, camera, remote smoothing, enemy cap, spawn arcs, pickups, stage marks, XP curve, chest cost, comet, save names, net streaming) | Appendix A |
| `src/headless.rs` | 382 | Smoke harness | Section 4 |
| `src/sphere.rs` | 176 | Spherical math and the analytic terrain | `hills` `:26-37`; `hash_dir` `:59-68`; `Terrain` `:72-111`; `tangent_frame` `:114-119`; `frame_quat` `:122-126`; `step_toward` `:130-137`; `advance` `:141-151`; `arc_dist` `:154-156`; `offset_dir` `:159-165`; `fib_sphere` `:168-176` |
| `src/planet.rs` | 517 | Stage world: `StageScoped`, prop colliders, `CurrentPlanet`, the terrain mesh, prop/flora/sky/sun spawning | `PropColliders::resolve` `:33-55`; `CurrentPlanet` `:59-89`; `despawn_stage` `:91-95`; `planet_mesh` `:98-130`; `spawn_stage` `:143-503`; `random_dir` `:505-517` |
| `src/toon.rs` | 440 | The toon look (P36): `ToonPlugin`, the bevy_pbr lighting patch, the ink/rim render-graph pass (`src/toon_outline.wgsl`), per-world grading, the camera bundle | Section 16.9 |
| `src/picture.rs`, `src/picture.wgsl` | | How many pixels the world is painted with. Below 100% the player's camera paints an image, and a second camera hangs it in the window and draws the page over it. AUTO watches a usual frame: longer than 20 ms, and the image gets smaller; if that does not help, it goes back | `Easel::judge`; `hang` |
| `src/meshkit.rs` | | Procedural mesh compositor (bakes primitives into one vertex-coloured `Mesh`), limb tags for GPU animation, and `icosphere()` | `MeshData`; `LimbTag`; `ATTRIBUTE_LIMB`; `icosphere` |
| `src/horde.rs`, `src/horde/` | | What every enemy and boss looks like and how it moves: models (`cast.rs`, `bosses.rs`), the shared material, the per-body tag, who is doing what (`acting.rs`), contact sheets (`sheets.rs`), a crowd to time (`crowd.rs`). Presentation only | Section 16.7; `HordeMat`; `Body`; `Act`; `act`; `dead_tag` |
| `src/horde.wgsl` | | The horde's vertex stage (main pass, prepass and shadows alike) and everything drawn on a face | Section 16.7 |
| `src/neighbours.rs`, `src/neighbours/` | | The seven of Act II (P11): one file each (`shroom`, `node`, `wisp`, `vacuum`, `gnome`, `herald`, `pinata`), who comes after dark (`night`), what a joiner is told (`wire`), how they stand (`look`), what is drawn round them (`show`), what they sound like (`noise`), their films (`film`) and the staged test (`probe`). Their rules are one plugin, `NeighbourRules`, for the game and the headless one alike | Sections 11.3, 11.5 |
| `src/player.rs` | 875 | The astronaut: components, spawning, the rig, local input gathering, movement and physics, the animator, the camera, cursor lock, per-player upkeep | Section 8; `spawn_player` `:117-175`; `build_astronaut_rig` `:183-313`; `gather_local_input` `:382-414`; `player_input` `:418-520`; `player_physics` `:523-589`; `animate_rig` `:617-706`; `camera_rig` `:747-824`; `cursor_control` `:827-839`; `player_upkeep` `:842-875` |
| `src/enemies.rs` | 1663 | The horde: components, assets, spatial hash, spawn director, steering, where each body stands (`animate_crowd`; the rest of its looks are `src/horde.rs`), every enemy attack, telegraphs | `director_spawn`; `enemy_move`; `animate_crowd` |
| `src/bosses.rs`, `src/bosses/` | | The big ones: a table of fights for each of them and the one machine that plays it. One file to a boss (`worm`, `judge`, `cosmonaut`, `welcome`, `prospector`, `party_line`, `ballerina`, `small`), and `threat` (the shapes that hurt), `arena` (the host's half), `rig` (bodies put together every frame), `paint`, `noise`, `furniture`, `wire`, `probe` | Section 11.6; `Phase`; `Move`; `Fight`; `Guard`; `threat::Shape`; `rules` and `looks` (what the two apps register) |
| `src/combat.rs` | 1024 | Player weapons (nine behaviours), projectiles, drones, beams, auras, faders, and damage resolution in both directions | `weapon_fire` `:212-577`; `apply_hits` `:877-970`; `apply_player_hits` `:973-1024` |
| `src/pickups.rs` | 404 | Drops and collection: XP gems, gold, silver, food, powerups; kill loot; gem merging | `pickup_update` `:110-234`; `kill_drops` `:296-372`; `gem_merge` `:375-404` |
| `src/interact.rs` | 551 | Interactables: pots, chests, Shady Guy, greed/magnet shrines, Moai, microwave, cage, the bell and the door, charge shrines; the seeded layout | `spawn_interactables` `:135-296`; `door::raise`; `charge_shrines` `:338-390`; `interact_system` `:394-551` |
| `src/director.rs` | 346 | Run flow: stage clock, boss marks, THE STATIC, level-up trigger, stage transitions, downed/death watch, results banking | `run_clock` `:35-115`; `levelup_trigger` `:118-143`; `stage_transition` `:147-232`; `downed_watch` `:240-252`; `death_watch` `:254-269`; `bank_results` `:272-346` |
| `src/run.rs` | 640 | Run data: `GameRng`, seeds and the daily, `RunPhase`, `RunState` (run-global), `PlayerState` (per astronaut), stat recompute, upgrade rolls, `ChoicePanel` | Section 8 |
| `src/stats.rs` | 180 | The 27-stat sheet `Stats`, `StatKind` and labels | `Stats::apply` `:103-134` |
| `src/comet.rs` | 127 | The Comet Combo (tail charge and cash-out) | `comet_system` `:33-127` |
| `src/events.rs`, `src/events/` | | What the sky does: the table of planetary events, their schedule, their dice and their wire record; one module for each (rules, looks, self-check), and `gaze` (everybody looks), `ears` (what is heard) | Section 11.15; `ROWS`; `Event`; `On`; `conduct` |
| `src/events_world.rs` | | The rules of Mars's dust storm: where it goes and whom nobody can aim at in it | `dust_storm_sim`; `InStorm` |
| `src/fx.rs` | 186 | Screenshake, hitstop, `phase_time_control` (the pause model), particles | `phase_time_control` `:47-59` |
| `src/save.rs` | 240 | `MetaSave`/`Counters`, load/migrate/save, quests | Section 13 |
| `src/tutorial.rs` | 88 | Six Mission Control radio lines for a first run | `tutorial_system` `:32-88` |
| `src/messages.rs` | 84 | Local (never networked) Bevy messages: `HitMsg`, `PlayerHitMsg`, `KillMsg`, `NumberMsg`, `BannerMsg`, `SfxMsg` | Section 9 |
| `src/synth.rs`, `src/sfx.rs`, `src/band.rs`, `src/score.rs` | 6,200 | The DSP, the 80 effects, the instruments, the five scores | Section 17 |
| `src/mixer.rs`, `src/audio.rs`, `src/music.rs`, `src/ears.rs` | 3,500 | The mixing desk, what it is told by the game, the conductor, and the tools that listen | Section 17 |
| `src/net.rs` | 1262 | Co-op core: `NetRole`, all wire types, `NetPlugin` (replicon/renet setup, channels, gates), identity, input routing, run snapshots, build sync, grant relay, seating, transport, CLI, `--netlog`; the stale NETCODE NOTES at `:1199-1262` | Section 14 |
| `src/netenemy.rs` | 1386 | `EnemyStreamPlugin`: the crowd, boss, hazard and pickup lanes (host) and the ordered client proxy chain, including client stage-follow | Section 14 |
| `src/remote.rs` | 209 | `RemoteVisualsPlugin`: client-side rigs for teammates driven by `NetTransform` | Section 14.15 |
| `src/playlog.rs` | 150 | `open`, `PlayLogPlugin`: session log file, panic hook, 5 s health line | Section 15 |
| `src/ignition.rs` | 170 | The graphics start: another driver when one refuses, and a memory of which one worked | Section 15 |
| `src/content/mod.rs` | 59 | `Rarity` (colours, names, luck-weighted roll) | `Rarity::weights` `:38-46` |
| `src/content/characters.rs` | 245 | 12 heroes: `AstronautKind`, `Passive`, `AstronautDef` | Appendix B |
| `src/content/weapons.rs` | 518 | 16 base weapons + 16 evolutions: `WeaponKind`, `Behavior`, `WeaponDef`, level scaling | Appendix B |
| `src/content/items.rs` | 249 | 22 items: `ItemKind`, `ItemDef` | Appendix B |
| `src/content/enemies.rs` | 243 | 16 enemy kinds, 9 bosses and which world they belong to, the spawn mix, elite modifiers, time scaling | Appendix B |
| `src/content/planets.rs` | | 7 worlds: `PlanetKind`, `PlanetDef`, `FloraStyle` | Appendix B |
| `src/content/journey.rs` | | **The road**: one row per stop, and `nobody_fights` | Section 6.5 |
| `src/door.rs`, `src/door/` | | The way out of every world: its bell, its lamp, who is paid what (`model`, `look`, `says`, `bell`, `film`) | Section 6.5 |
| `src/passage.rs`, `src/ui/leg.rs` | | Between two worlds: the dark, the hole for the television, the piece of the chart | Section 6.5 |
| `src/lunch.rs` | | What he is given who starts further along | Section 6.5 |
| `src/title.rs`, `src/title/flight.rs` | | The camp from under the stars, and the way down to it | Section 6.7 |
| `src/camp.rs`, `src/camp/` | | The camp: its rules; `page` the pages over it, `door` the way out, `porch` who is there; `house`, `looks`, `mast`, `wires`, `line`, `ring`, `alive`, `view` what one sees | Section 6.7 |
| `src/turtle.rs`, `src/turtle/` | | HIM, his tank and kitchen; `shots` the five between the worlds, `air` how they are shown | Section 6.7 |
| `src/parts.rs`, `src/milo/gear.rs` | | What he brought back: what it does, what it looks like | Section 6.7 |
| `src/gait.rs` | | How he moves: a row per world, and per ground on Brrrr-9 | Section 6.5 |
| `src/reach.rs` | | What a distance comes to on a world of another size | Section 6.5 |
| `src/worlds/` | | Pebble, Brrrr-9, Home and the camp, a file each: everything about that world the tables ask for | Section 6.5 |
| `src/save/ages.rs` | | One save file of every shape there has ever been, opened by the self-check | Section 13.5 |
| `src/content/quests.rs` | 84 | 16 quests: `QuestKind`, `Reward` | Appendix B |
| `src/content/tomes.rs` | 57 | 8 tomes: `TomeKind`, `TomeDef`, silver cost | Appendix B |
| `src/ui/mod.rs` | 64 | UI constants, `txt`/`overlay_root`/`button_node` helpers, `button_hover` | Section 18 |
| `src/ui/hud.rs` | 629 | In-run HUD, edge markers, banners, boss bar, comet readout, dust haze | Section 18 |
| `src/ui/menus.rs` | 815 | Main menu (tome shop, quest log, HOST/JOIN, DAILY), hero select, planet select, results, IP entry | Section 18 |
| `src/ui/panels.rs` | 586 | Modal panels: level-up/shrine/Moai/microwave cards, chest reveal, Shady Guy shop, pause | Section 18 |
| `src/ui/numbers.rs` | 163 | Pooled, merging floating damage numbers | Section 18 |
| `src/ui/settings.rs` | 204 | Settings overlay (volumes, sensitivity, shake) | Section 18 |

The table is from before the director's cut, line counts included, and lists only the oldest modules. **Every module says what
it is in its first lines** (`head -20 src/<name>.rs`), and the module map in `CLAUDE.md` lists all of them, kept up
to date with the code.

### 5.2 Plugins

| Plugin | File | Adds |
|---|---|---|
| `DefaultPlugins` (window title "ASTROBONK") | `src/main.rs:73-79` | Engine |
| `net::NetPlugin` | `src/net.rs:341-458` | `RepliconPlugins`, `RepliconRenetPlugins`, replication rules, all wire messages, identity, run sync, build sync, grants, input routing, seating, `--netlog` |
| `remote::RemoteVisualsPlugin` | `src/remote.rs:43-57` | Teammate rigs on clients |
| `netenemy::EnemyStreamPlugin` | `src/netenemy.rs:150-222` | Stream lanes and the client proxy chain |
| `toon::ToonPlugin` | `src/toon.rs` | Cel lighting patch, ink/rim pass (render app: `RenderStartup` pipeline, `InkNode` between tonemapping and FXAA), per-world grade, sun tracking. Windowed only |
| `horde::HordePlugin` | `src/horde.rs` | The horde's material and shader, the far level of detail, the `--dev --crowd` bench. Windowed only: `horde::act`, which writes the tags, is registered in `main.rs` with the other systems |
| `playlog::PlayLogPlugin` | `src/playlog.rs` | The session log's health line (the file and the panic hook are there before the app: `playlog::open`) |
| `ignition::IgnitionPlugin` | `src/ignition.rs` | Which driver draws the game, and what happens when it will not |

Everything else is registered directly in `main()` (`src/main.rs:90-333`).

### 5.3 Cross-cutting patterns a newcomer must know

| Pattern | Rule | Why |
|---|---|---|
| `InputIntent` | Hardware input and network input both write the per-astronaut `InputIntent` component (`src/player.rs:70-77`); movement reads only the component | Movement, physics and combat contain no networking code. Anything that writes intent must run `.before(send_local_input)` (`src/net.rs:433-443`) |
| `RunState` vs `PlayerState` | `RunState` is one run-global resource (clock, chain, counters). `PlayerState` is a component on every simulated astronaut (HP, build, level, gold) | Co-op: the host holds N `PlayerState`s, a client holds exactly one |
| `LocalPlayer` | Exactly one per machine. Every per-machine `.single()` (HUD, camera, panels, level-up, comet, storm haze) must filter `With<LocalPlayer>` | About 30 systems use `.single()`; a second match makes them silently return |
| Remote rigs | A teammate drawn on a client never gets `Player`, `PlayerState` or `StageScoped` (`src/remote.rs:8-19`) | `player_physics` would stomp its transform, `.single()` sites would break, and `despawn_stage` would despawn a replicated entity |
| `NetRole` gating | Anything that mutates world state, deals damage, rolls loot, changes `RunState` counters or writes the save runs `.run_if(net::is_simulating)` (Solo and Host). Visual and local systems stay ungated | THE SWITCH (section 14.13) |
| Pause | Every non-`Playing` `RunPhase` pauses `Time<Virtual>` (`src/fx.rs:47-59`) | Section 6.3 |
| `StageScoped` | Everything spawned for a stage carries it; stage changes and `OnExit(InRun)` despawn all of it, astronauts included | Carry anything you need across (sheets) before the sweep |
| Pots and bosses are `Enemy` | A pot is `Pot` + `Enemy{speed 0, contact_cd INF, hp 1}` (`src/interact.rs:164-192`); a boss is `Enemy{kind: Bruiser}` + `Boss` + `Fight` (`bosses::body_of`, `bosses::raise`) | Filter pots out (`Without<Pot>`, `speed == 0`) wherever "enemy" means horde; key boss visuals off `BossKind`, never `Enemy.kind` |
| Snapshot before mutate | Systems that loop `&mut` over enemies first copy astronaut positions into a `Vec<AstronautSnap>` (`src/player.rs:44-53`) | Bevy query conflicts (B0001) and cost |
| Taking a mesh off | `Mesh3d` goes together with its `MeshMaterial3d`, never alone (or the entity is hidden, or despawned) | Bevy 0.18 forgets a retained draw when the MATERIAL goes. A part that keeps its paint is drawn for ever, under a number that is given to whoever is spawned next, and now and then there is a grey spike right across the picture (an emptied weapon slot did it; `--ghosts` finds such things) |
| Great-circle distance | Targeting uses `sphere::arc_dist`, never `Vec3::distance`, for "who is nearest" (`src/player.rs:55-64`) | Chords under-read across the planet |

---

## 6. App state machine, run phases and the pause model

### 6.1 `AppState`

`AppState` (`src/main.rs:35-44`) is a Bevy `States` enum: `Boot` (default), `MainMenu`, `CharSelect`, `PlanetSelect`, `InRun`, `Results`.

```
Boot ──boot()──► MainMenu ──LAUNCH/HOST CO-OP──► CharSelect ──card──► PlanetSelect ──world──► InRun ──death/victory──► Results ──WAKE UP──► MainMenu
  │                 │  ▲                             │  ▲  └──daily card───────────────────────► InRun                      
  │                 │  └───────BACK──────────────────┘  └──────────BACK──────────────┘
  └──--autodrop─────┼────────────────────────────────────────────────────────────────────────► InRun
                    └──client: host's seed arrived (client_follow_host_run)───────────────────► InRun
```

| From | To | Trigger | Where |
|---|---|---|---|
| `Boot` | `MainMenu` | `boot` at `Startup` (default) | `src/main.rs:402` |
| `Boot` | `InRun` | `boot` with `--autodrop` and without `--join` | `src/main.rs:399-400` |
| `MainMenu` | `CharSelect` | LAUNCH (clears `Selected.daily`), DAILY (sets daily, the Moon), or a successful HOST CO-OP | `src/ui/menus.rs:285-299,270` |
| `MainMenu` or `Boot` | `InRun` | Client only: `RunSync.seeded` became true | `src/main.rs:354-376` |
| `CharSelect` | `PlanetSelect` | Hero card clicked (normal run) | `src/ui/menus.rs:493-495` |
| `CharSelect` | `InRun` | Hero card clicked on a daily run: builds `RunState` with the daily seed, the Moon, `is_daily` | `src/ui/menus.rs:486-492` |
| `CharSelect` | `MainMenu` | BACK | `src/ui/menus.rs:499-503` |
| `PlanetSelect` | `InRun` | SET OUT: a fresh `RunState` (new `fresh_seed`) from `Selected`, beginning on the world he chose | `src/ui/menus.rs` |
| `PlanetSelect` | `CharSelect` | BACK | `src/ui/menus.rs:598-602` |
| `InRun` | `Results` | `death_watch` 1.6 real seconds after `RunPhase::Dead` (host/solo only) | `src/director.rs:254-269` |
| `InRun` | `Results` | `stage_transition` with `journey::DONE` (he is home) | `src/director.rs` |
| `Results` | `MainMenu` | WAKE UP, Space or Enter (the camp takes it from there) | `ResultsBtn::Wake` in `src/ui/menus.rs` |
| `Results` | `InRun` | R, or AGAIN: the same suit from the same world | `ResultsBtn::Again` |

State hooks:

| Hook | Systems | Where |
|---|---|---|
| `OnEnter(MainMenu)` / `OnExit(MainMenu)` | `spawn_main_menu` / `despawn_menu` | `src/main.rs:134-135` |
| `OnEnter(CharSelect)` / `OnExit` | `spawn_char_select` / `despawn_menu` | `src/main.rs:136-137` |
| `OnEnter(PlanetSelect)` / `OnExit` | `spawn_planet_select` / `despawn_menu` | `src/main.rs:138-139` |
| `OnEnter(InRun)` | `enter_run`, `spawn_hud` (unordered) | `src/main.rs:140` |
| `OnExit(InRun)` | `despawn_stage`, `despawn_hud`, `clear_panels`; `clear_stream_indices` (`src/netenemy.rs:220`); `despawn_remote_rigs` (`src/remote.rs:55`) | |
| `OnEnter(Results)` | `bank_results.run_if(is_simulating)` then `spawn_results` (chained) | `src/main.rs:145-155` |
| `OnExit(Results)` | `despawn_menu` | `src/main.rs:156` |

`boot` (`src/main.rs:379-404`) loads `MetaSave` and inserts a **placeholder** `RunState` (Buzz on the Moon) so every `Res<RunState>` exists from the first frame; menus replace it before a run. `CurrentPlanet` is not inserted until `enter_run`, and afterwards it is never removed.

`enter_run` (`src/main.rs:406-449`) resets `Comet`, arms the tutorial (first non-daily run on a fresh save), sets `RunSync.world_built`, reseeds `GameRng` to `run_seed + stage`, builds the stage (`spawn_stage`), inserts `PropColliders`, spawns the local astronaut as `PlayerId(0)` at `Vec3::Y`, spawns the interactables from a **fresh** level-1 sheet, inserts `CurrentPlanet`, resets `Director` and sets `RunPhase::Playing`.

### 6.2 `RunPhase`

`RunPhase` (`src/run.rs:68-77`) is a plain resource, not a Bevy state: `Playing` (default), `LevelUp`, `Modal` (a non-level-up panel), `Paused`, `Dead`. It is per machine; in co-op each machine has its own.

| From | To | Trigger | Where |
|---|---|---|---|
| `Playing` | `LevelUp` | Local `PlayerState.pending_levelups > 0` | `src/director.rs:118-143` |
| `LevelUp` | `Playing` | Last pending level-up resolved (pick or skip) | `src/ui/panels.rs:244-256` |
| `Playing` | `Modal` | Charge shrine completed (blessing); chest, shop, Moai or microwave opened | `src/interact.rs:386,473,478,512,533` |
| `Modal` | `Playing` | Card picked; chest TAKE/LEAVE; shop closed | `src/ui/panels.rs:254-255,360-365,492-495` |
| `Playing` | `Paused` | Esc | `src/ui/panels.rs:524-527` |
| `Paused` | `Playing` | Esc or RESUME (unless the settings overlay is open) | `src/ui/panels.rs:568-576` |
| `Paused` | `Dead` | ABANDON RUN, once he has said yes to it (`panels::ask`; also sets `RunResult::Abandoned`, which banks like a death) | `src/ui/panels.rs` |
| `Playing` | `Dead` | Every astronaut's `PlayerState.dead` is true (host/solo) | `src/director.rs:240-252` |
| any | `Playing` | `enter_run`, `stage_transition`, `client_stage_transition`, `bank_results` | `src/main.rs:448`; `src/director.rs:231,344`; `src/netenemy.rs:832` |
| `LevelUp`/`Modal` | `Playing` | Dev: `--autopick`; headless bot | `src/main.rs:455-480`; `src/headless.rs:40-58` |

### 6.3 The pause model: `Time<Virtual>`

| Mechanism | Behaviour | Where |
|---|---|---|
| `phase_time_control` | Runs every frame in every state; acts only when `RunPhase` changed. `Playing` unpauses virtual time and resets relative speed to 1.0; **every other phase pauses it** | `src/fx.rs:47-59` |
| `hitstop_system` | While `Playing` and `Hitstop.timer > 0`, sets virtual relative speed to 0.06 and counts the timer down in **real** time; restores 1.0 afterwards. Triggers: stage-boss kill 0.25 s (`src/combat.rs:962`), comet cash-out 0.22 s (`src/comet.rs:111`), weapon evolution 0.18 s (`src/ui/panels.rs:237`) | `src/fx.rs:27-44` |
| `playing` run condition | The four gameplay chains (sets D, E, F and G in 7.2), `gem_merge` and `tutorial_system` also require `RunPhase::Playing` | `src/main.rs:47-49,213,227,247,253,259,299` |
| `dt <= 0` guards | Almost every simulation system returns early when `time.delta_secs() <= 0`, so the "always in run" consumer set (section 7.2, set I) also freezes while paused | e.g. `src/player.rs:529-532` |

Systems that deliberately use `Time<Real>` and keep running while paused: `shake_decay`, `hitstop_system`, `death_watch`, `camera_rig`, `update_numbers`, `update_banners`, `update_dust_overlay`, the sound systems (sections 17.2-17.3), `health_line` (`src/fx.rs:18,28`; `src/director.rs:257`; `src/player.rs:748`; `src/ui/numbers.rs:132`; `src/ui/hud.rs:533,600`; `src/audio.rs`; `src/music.rs`; `src/playlog.rs:89`). Everything else, including every `on_timer` run condition, uses virtual time.

**Co-op consequence.** The host's virtual clock drives the whole session: replicon's `ServerTick` runs in `FixedPostUpdate` by default (bevy_replicon 0.40.4 `ServerPlugin::default()`), which is driven by virtual time, and every host net timer (`on_timer`, `SnapClock`, the boss-lane accumulator, the id quarantine) is virtual too. A level-up panel, chest, shop, Moai, microwave, shrine blessing or Esc on the host freezes the world and every stream for all players. A client's own panel pauses only the client (its proxies stop easing; the host keeps simulating it, but its input is neutral while the panel is open, `src/net.rs:759-772`).

### 6.4 Run flows

**Start of a run (solo/host).** `planet_select_input` or `char_select_input` inserts a fresh `RunState` and sets `InRun` → `OnEnter(InRun)`: `enter_run`, `spawn_hud` → next `Update`, all chains run.

**Stage change (host/solo).** The boss falls → `run.boss_dead` → `run_clock` opens the door (`teleporter_open`) → somebody goes in: `interact_system` lays the hand, `resolve_uses` sets `PendingStage(Some(door::leads_to(..)))` (the next row of the road) → `stage_transition` puts `run.between` up and leaves the world standing while the curtain closes on the round window; `passage::carry_on` lets the dark last as long as there is something in it; then the world is taken down, every `StageScoped` entity with it, the stage fields of `RunState` are reset (`timer` from `journey::clock`), `GameRng` is seeded again, the next world is built and every astronaut respawned **with the sheet he carried** (same ids).

**Victory.** `PendingStage(Some(journey::DONE))`, which is what Home's own door says: `result = Victory`, `NextState(Results)`. What he left behind on the way is in `counters.beaten` since each boss fell (`director::put_behind`), whatever becomes of the run.

**Death.** `apply_player_hits` sets `dead` at HP ≤ 0 (`src/combat.rs:1019-1022`) → `downed_watch`: when every `Player`'s `PlayerState` is dead, `result = Death`, `RunPhase::Dead` (`src/director.rs:240-252`) → virtual time pauses → `death_watch` counts 1.6 real seconds → `Results`.

**Abandon.** Pause → ABANDON RUN → "sure?" → YES, END IT sets `result = Abandoned` and `RunPhase::Dead`, then the death path runs (`panels::pause_panel`). A joiner has no such button: his is LEAVE SESSION, and the host plays on.

**Results.** `OnExit(InRun)` despawns the stage (astronauts included) → `OnEnter(Results)`: `bank_results` (host/solo) writes counters, silver, the daily best and quests into the save and builds `ResultsData`, then `spawn_results` draws it. Because the astronauts are already gone, `bank_results` cannot find the local `PlayerState` and falls back to level 1 and gold 0 (bug H1, `src/director.rs:280`).

### 6.5 The road (Act III)

**One table.** `content/journey.rs` has a row for every place he can stand on, in the order he comes through them: the Moon, Mars, Pebble, Brrrr-9, the Dark Moon, Home, and after the end of the road the camp. A row says which world it is, how long its clock runs, who its two mini-bosses and its boss are, which piece of the mast and which piece for his suit the boss leaves, and how deep it is for the enemies. `RunState::stage` is a row, `RunState::from` the row the run began on, `journey::next(stage)` the row behind the door and `journey::DONE` the end of it all. There are no tiers and no chains.

| Question | Asked of |
|---|---|
| Where is world X on the road, what goes on there | `journey::place(world)`, `journey::fight(world)`, `journey::stop(stage)` |
| How long is the clock, when do the bosses come by themselves | `journey::clock(stage)`, `journey::marks(stage)` (70 %, 20 %, 15 %) |
| **Does anybody fight here** | `journey::nobody_fights` / `somebody_fights` as run conditions, `RunState::nobody_fights()` in the middle of something. No spawns, no weapons, no clock, no score, no HUD, no Static, no events, no conductor: whatever only makes sense in a fight asks this and keeps no list of worlds |
| How hard is it | `run::scaling::Scaling::for_run`: the minutes on the road before this world (`journey::before`), the minutes on it, and `Fight::deep` |
| Which worlds are behind him, how often did he beat whom | `counters.behind(world)` and `way_is_open()`, `counters.beaten`, `counters.golden` (beaten on a run that began on the Moon), `counters.doors` |

**A world of another size** (`reach.rs`). No distance may assume 64 m. `reach::over(metres, radius)` is for what comes over the horizon (it goes with the square root of the radius, as the horizon does), `reach::share(metres, radius)` for a part of the world, `reach::band` for a pair of the first kind, `reach::antipode` for the far side; and what is measured against a man (an arm's length, a slam, a puddle) stays in metres. All of them are 1:1 from 54 m upwards, so nothing changed on the Moon, Mars and the Dark Moon. How far off the camera is (`view`), how many of them there may be (`crowd`) and how big they are (`stature`) are columns of `PlanetDef`.

**How he moves** (`gait.rs`). `PlanetDef::gait` has the gravity and the ground under his boots (`Footing`: push, steer, brake, bite, coast, drag, top); `Gait::under(dir)` says which ground that is where he stands: on Brrrr-9 ice or, on a patch of it, snow. `player_move` on the host and the prediction on a joiner's machine ask the same function. On every world but Brrrr-9 it is `FIRM`, number for number what it always was; `--feel --planet X` measures it.

**The door** (`door.rs`, `door/`). A place of the world and not of the run: `door::stands(world)` is the far side from where he lands, the same on every machine, so there is nothing to send. It is raised with the layout (`door::raise`), its lamp comes over the horizon before it does, and its marker is on the glass from the first second. It turns its front to whoever comes, as long as he cannot see it do that (`look::turn_round`); where it stands a few steps away, it looks at him (`door::front`).

1. *Rung*: whoever holds E for `HOLD` lays a hand on `Thing::BELL`; the host writes `run.rung`, which goes to everybody with the next snapshot. For `HUSH` seconds nobody moves (`hold_still`) and nobody's weapon speaks (`no_bell_rings`); two rings run round the world, every head turns as the first comes past (`look::everybody_turns`); at `ANSWERED` the boss comes.
2. *He falls*: `pay_out` lays 60 gold for every full minute still on the clock, puts one card and one more for every two of those minutes into his chest (`run.hoard`), and the door opens a hand's breadth.
3. *Somebody goes in*: below.

**Between two worlds** (`passage.rs`). `run.between` is `Some` from the hand on the door until the curtain opens on the next world. `Part::Leaving`: he steps in, the door shuts, the curtain closes on the round window (`door::look::go_in`); the camera of everybody who is there with him turns to it (`look_round`), so the window is in the picture. `Part::Shot`: **the television** (section 6.7), `passage::shot_secs(door)` seconds long. `Part::Chart`: the next world is built and the chart draws one more piece of its dashed line over it (`ui/leg.rs`). What is on is drawn while `passage::on_air`; which door it was is in `RunState::between`, and how often he has been through it in `counters.doors`. Any key after `NOT_YET` goes on; in a squad the host's does it for all. As long as `between` is some, nothing on the world moves (`world_live`).

**Starting further along** (`lunch.rs`). `RunState::from` above 0 and a sheet of level 1 mean a lunch box: he begins to fall from high enough (`lunch::high`) for six hands of cards on the way down (two weapons, three tomes on loan, one thing out of a chest). Then the levels are shared out over what he took, and the rest lies at the bottom, as small things. What is in it is a table, `ROWS`, next to what an ordinary run holds at that door, which was measured with a bot that walks the whole road (`--headless 90000 --journey --balance`); the self-check asks that whoever has eaten it can do about two thirds (`worth`: what his weapons deal, times the root of what he can take). It is on the sheet (`PlayerState::lunch`), so everybody unpacks his own.

**A world's own module** (`worlds/pebble.rs` and so on): its radius and its row (`def`), the lay of its land (`land`), what stands on it (`stands`, `litter`), its look, sky and ground paint, and its horde. Whoever builds a world fills its file and touches no table.

**Proof.** `--headless 20000 --journey` (alone, `--coop2`, `--coop2 --guests`) walks all of it and looks at every promise on every stop; `journey`, `gait`, `reach`, `door`, `passage`, `lunch`, `worlds` and `save/ages` each have a self-check in `--headless 1`.

### 6.6 What he has on, whom he has met, and what is remembered of a run

Four paths that everything in Acts III and IV goes along. Each of them is there on every machine; whoever adds something to one
adds a value and no message.

**What he has on** (`worn.rs`). `Worn { parts, hat, dye }` is four bytes: the five pieces he brought back from the bosses, each
scuffed, clean or gold (`Parts::earned(&counters)`; ask `parts.shine(Part::Lamp)`, and `parts.plate(world)` for the shell on his
back), a hat (`content/hats.rs`) and a dye (`content/dyes.rs`).

| From | To | By |
|---|---|---|
| the save | his sheet, `PlayerState::worn` | `Worn::of(&save, suit)`; what he has not earned he does not wear, whatever the file says |
| a joiner's sheet | the host's copy of it | the handshake (`join_user_data`: he stands there in it from the first frame) and `PlayerBuildMsg::worn` |
| the host's sheets | everybody | `NetWorn`, replicated next to `NetHero` |
| any of those | the rig | `SuitKind::look_in(worn)` is the `SuitLook` that `milo::build` is given. `suit.look()` is the suit on its hook. `milo::refit` and `remote::refit_remote_rigs` build him again when the suit or what is on it changes |

What it looks like is for `milo` and `suits`. Meshes are kept by their look (`milo::look_key`): whatever of it changes a mesh has
to be in the key. What a piece DOES is asked of the sheet and never of the save, for a joiner's save is on his own machine.

**Whom he has met** (`met.rs`). `Who::{Enemy, Boss}` is anybody there is a label for. A blow says whose it is by its `attacker`,
or, where the thing that hits outlives whoever sent it, by `PlayerHitMsg::who`: a shot and a painted circle wear a `Whose`. The
sky and a mushroom are nobody. `KillMsg::who()` and `KillMsg::by` say who bonked whom. The host counts for everybody
(`met::count`; a boss counts for all who are there, and `KillMsg::in_peace` is one who was let go), tells the joiners four times a
second (`MetMsg`), and it collects in each machine's own `RunState::met`: a `Score { bonked, got_him, in_peace }` for each of
them, and `got_by`, who brought him down.

**What is remembered of a run** (`save/past.rs`). `director::bank_results` writes a `Past` on every machine, out of its own man's
last sheet (`FinalSheet`): suit, what he had on, level, weapons and tomes with their ranks, where from and where to, how many
worlds, how long, his own bonks, whether he got home and who got him. `save.runs` are the last twelve, `save.best` the best five
(home first, then worlds, level, bonks). `save.been()` is everybody he has ever been, the last of them first; of runs from before
this there is only the suit (`Past::whole` is false).

**What a suit has to show** (`save.wardrobe`, a `Hook` per suit): bonks, and with them its stars (`dyes::STARS`); the best story
that was told in it; the dye it is in. `save.hats` are his, `save.hat` is on his head, whatever the suit.

### 6.7 The title, the camp and the television (P33, P34)

**One place.** The camp is a world like the others (`journey::CAMP`, a row behind the end of the road; `worlds/camp.rs` has its
ground and where everything stands, `[right, ahead]` in metres from the slab he wakes up on). The title (`title.rs`) puts up *the same
ground, the same plan and the same things*, and looks at them from 212 of its own metres off. What could not be made out from there is
drawn larger: him, the slab, the ship, the mast (`HIM`, `SHIP`, `MAST`). The layout of the camp is drawn from seed 0, whatever the run's
seed is, or the stones would jump as the one becomes the other.

**The way down** (`title/flight.rs`, `Flight`). `Leg::Down`: 4.6 s in which one camera goes from the title's place to the one
`player::chase_pose` will work out for him, round his right side (`between`; the self-check flies it 200 pictures long: he stays 70 to
170 pixels tall and in the picture, nobody turns faster than 2.6 degrees a step, it does not go through the ship). On the way the
large things shrink to what they are (`placed`) and the small ones fold out (`turns_up` says when); his ring, which goes round the
moon below him in the title's picture so that nobody drifts by in front of him, tips up until it goes over the front door
(`camp::ring::frame`). `Leg::Landed`: the picture stands
still in front of everything, `AppState` becomes `InRun` (the curtain lets that one through, `curtain::hold_the_door`), the run's own
camp is put up behind it, and once nothing of it is still being made (`curtain::Kitchen::is_quiet`, six pictures in a row, three
seconds at most) the picture goes. Whoever asks for `Flight` takes `Option<Res<Flight>>`: there is none in the headless app and none
in the gallery. Where it cannot be flown (`Flight::may`: not on the title, no shaking, a page still up), `begin` says no and the
iris does it. The papers of the title get out of the way by themselves (`ui::title::Aside`).

**Its rules** (`camp.rs`, both apps) and its looks (`camp/house.rs`, `LooksPlugin`, windowed only).

| What | Where | On another machine |
|---|---|---|
| What one can lay a hand on | `camp::Place` (hatch, shelf, set, mast, line) and `InteractKind::Camp`; `Touched` for whoever sits at this machine | everybody opens his own pages; a knock on the mast goes round as `Owed::Knock` |
| Whose camp it is | `camp::Host(Parts)`, off what player 0 wears | off his `NetWorn`; the ring, the photographs, the books and the television are each machine's own |
| Sitting | `InputIntent::seat` says which seat he would like, `camp::sit` puts him there on every machine that moves a body | `NetTransform::sat`; two on one chair: the host knows who was first |
| The dummy | an `Enemy` that is a broken `Pot`, so nobody chases with him and nobody can kill him; `camp::spar` wakes the weapons of whoever stands within 3.4 m of him | the numbers are the business of whoever hit (`take_it`) |
| Bending over a picture | `camp::Bent` | nobody else's business |
| What there is | `house::House { parts, books, of, times }`, put up as a `Yard`; another `House`, another `Yard` | |

**The pages over it** (`camp/page.rs`). A page has two addresses: `AppState` is the title's, `camp::page::Over` the camp's.
`camp::page::Page` is up while either says so; hang an `OnEnter` or a run condition on that. `Front::state()` answers for both,
`page::shown(..)` and `page::nothing_over` are the conditions. A page is opened with `Peel::over` and shut with `Peel::back`, which knows where
it came from. The world goes on behind it; whoever has a page in front of him does not walk (`page::hold`).

**The door** (`camp/door.rs`). Alone with one world open he just goes; with a choice the chart comes first, and what he picks is said as
`There(world)`. In a squad a hand on the door is a bit in `Ready` (in `RunSnapMsg`, because the paper at the foot of everybody's
glass says it); they go when all are ready or when the host lays his hand on it twice. Then it is `PendingStage` like any other
door, with `RunState::from` set to where it leads, so the lunch box and the gold work as if the chart of the title had been used.
`camp/porch.rs` lists at the top left who is there and who is ready, and at the top right the address, for as long as there are two.

**Who goes where.**

| | |
|---|---|
| never been away (`MetaSave::has_been_away`) | LAUNCH: the Moon, through the iris |
| otherwise | GET UP: the camp, by air. WHERE TO (with more than one world open) and WARDROBE are buttons of their own |
| HOST | the session opens, and down to the camp |
| JOIN | the address, and then wherever the host is |
| WAKE UP on the receipt | the camp, for everybody. A guest may go on reading until the squad leaves the camp (`client_follow_host_run`) |
| ESC at the camp | gets him up from what he sits on or is bent over; then, alone, back to the title (iris); in a squad, the pause page |

**The television** (`turtle.rs`, `turtle/`). `TankCam::on` is a `Reel`: `Night` (the title, the receipt, the camp) or `Shot { door, take }`, one
of the five between two worlds. `shots::TABLE` has how long each is and what is said; `shots::stage` how the kitchen stands when it comes
on; and one function per shot says where everything is at every second (`Scene`), so it can be asked for any second
(`--visit shot:mars@4.5`). `shots::take` is 0 the first two times and a small variation after that. `air` shows it in the dark, over the
curtain; `shots::Left` is how he has left the tank by now, for the title and for the camp.

**What he brought back.** `parts.rs` has what the five do and what is said about them (`name`, `does`, `news`); `milo/gear.rs` what they look
like in three states of repair. Every piece is an entity of its own under the limb it hangs on, so the suit's meshes do not
know of it; `gear::sense` tells each rig what it needs (the nearest thing not found, whether a blow was overruled, whether the lamp
is spent: `VITALS_OVERRULED`, `VITALS_LAMP_OUT`), `gear::act` moves it. The lamp is a line in `items::resolve_death_save`. The shell on
his back is painted by `gear::painted`, a brush stroke at a time.

**What is said about them**, and nowhere else: a strip of gold tape on the receipt for what is new (`ui::receipt::news`), a row of five in the
wardrobe with what each does and what would make it better (`ui::wardrobe::brought`; there is no row before there is a first), and the one a
world has given up, stuck to its ticket on the chart. All three draw `Patch::Part(part, shine)`, which is a photograph of the model itself.

**Room for the lens.** The camp has a radius of seventeen metres, and the chase camera comes up against its furniture. What is
tall and stands between the lens and him folds down to a stump while it does (`camp::alive::make_way`: the shelf, the awning, the set, the dummy); a
photograph that would brush the glass is not there. What he goes up to and looks at from close by is painted with `Tins::close`:
the scenery's shader cuts everything else open where it touches the lens.

**Where the lens goes** (`camp/view.rs`). Once he sits it comes up over his shoulder, then over his head and down in front of the glass
(`Way`; in a straight line it would go in at the back of his helmet and out at the visor). Whoever bends over a picture walks a step to
one side of it (`house::beside`) and looks up at it, or his own helmet would be before it. The self-check flies the way of all four seats
past all four heads, and stands him beside all six pictures.

**How much light a lamp gives there** is said in lux on the ground (`house::BULBS`, `LANTERN`, `PICTURE`, `ON_THE_CHAIRS`; `sets::lumens` makes lumens of
it), because lumens tell nobody anything: the front door lays 3400 on its step, and a string of lights that was given what sounded like a lot laid
90, and was not to be seen. A lamp gives as much of its light as there is of the thing it belongs to (`alive::move_things`), so that nothing
comes on with a jump while the camp folds out. The last thing on the mast is a spot light and the shaft one sees of it (`looks::beam`), and it is on
the two chairs.

**Proof.** `--headless 2400 --evening --planet camp`, alone and with `--coop2`, is an evening there: he wakes on his slab, gets up, sits
down and gets up again, hits the dummy, knocks on the mast, goes to the door (in a squad he waits there for the other one) and is on the Moon.
`EVENING OK`, or a line for every step that did not come. `--journey` walks out through the five shots at the length they have, and
cuts one of them short as an impatient player would.

**To look at it**: `--planet camp --photo crash,look:television` (landmarks: slab, shelf, television, mast, line, dummy, capsule);
`--visit title,title:away,down:2.3,camp:chair,camp:picture:0,camp:dummy,camp:door,camp:wardrobe,shot:moon:3@2.5`;
`--visit camp:pieces:0,camp:pieces:5` is the camp with so many of the five on its mast; `--gallery gear`;
`tools/dev/pads/down.txt` films the way down, `lobby-host.txt` and `lobby-guest.txt` are an evening of two (`until friend` waits for somebody else
to be there, `until sat` until all of them sit: two windows are never equally quick).

---

## 7. Schedules and systems (every system)

### 7.1 Schedules used

| Schedule | Used for |
|---|---|
| `Startup` | Asset banks, the camera, the number pool, `boot`, `apply_cli_net` |
| `PreUpdate` | Client receivers of server messages, ordered `.after(ClientSystems::Receive)` so they see this frame's packets |
| `StateTransition` (Bevy-internal, between `PreUpdate` and `Update`) | `OnEnter`/`OnExit` hooks (section 6.1) |
| `Update` | Everything else in the game, including the whole simulation. There is no `FixedUpdate` game code |
| `PostUpdate` | `camera_rig`, ordered `.before(TransformSystems::Propagate)` |
| `FixedPostUpdate` | Not used by game code; replicon's `ServerTick` (replication send) runs here by default |

Separate `add_systems` calls are **unordered relative to each other** unless an explicit `.before`/`.after` or `.chain()` says otherwise. Bevy serializes systems with conflicting access, but in an ambiguous order.

### 7.2 Master system table

Role gates: **all** = no role gate; **sim** = `.run_if(net::is_simulating)`, runs in Solo and Host (`src/net.rs:460-462`); **host** = `is_hosting` (Host only, `src/net.rs:466-468`); **client** = `is_client` (`src/net.rs:463-465`); **net-host** = `is_simulating` and `is_networked` (Host only; Solo has no streams, `src/netenemy.rs:235-237`). "InRun & playing" means `in_state(AppState::InRun).and(playing)`.

**A. Startup** (`src/main.rs:119-132`, unordered tuple; plus `src/net.rs:392`)

| System | Defined | Gate | What it does |
|---|---|---|---|
| `setup_camera` | `src/main.rs:337` | all | Spawns the only camera: `Camera3d`, `Hdr`, `Bloom::NATURAL`, `Tonemapping::AcesFitted`, `PlayerRig` marker |
| `fx::setup_particles` | `src/fx.rs:98` | all | `ParticleAssets`: one 0.16 m cube mesh, 7 unlit emissive materials |
| `enemies::setup_enemy_assets` | `src/enemies.rs:366` | all | `EnemyAssets`: a mesh per kind (and a coarse one for far away), per boss and per Craterpillar segment, the one `HordeMat` they all wear, beam/projectile/ring meshes and materials |
| `combat::setup_weapon_assets` | `src/combat.rs:30` | all | `WeaponAssets`: projectile/drone/beam/sweep/aura meshes, a material and an aura material per weapon kind |
| `pickups::setup_pickup_assets` | `src/pickups.rs:48` | all | `PickupAssets`: gem, coin, food, powerup meshes and materials |
| `audio::go_on_air` | `src/audio.rs` | all | Spawns the one `AudioPlayer` the whole game is heard through (section 17.1) |
| `ui::numbers::spawn_number_pool` | `src/ui/numbers.rs:27` | all | 64 hidden damage-number text nodes, `NumberCursor` |
| `boot` | `src/main.rs:379` | all | Loads `MetaSave`, inserts a placeholder `RunState`, chooses `MainMenu` or `InRun` |
| `net::apply_cli_net` | `src/net.rs:1142` | all | Reads `--botinput`/`--netlog` into `NetDebug`; starts hosting or joining for `--host`/`--join` |

**B. Menu input** (`Update`)

| System | Defined | Condition | Gate | What it does |
|---|---|---|---|---|
| `client_follow_host_run` | `src/main.rs:354` | none (`src/main.rs:158`) | all (returns unless Client) | Pulls a seeded client from `MainMenu`/`Boot` into `InRun` |
| `main_menu_input` | `src/ui/menus.rs:216` | `MainMenu` (`src/main.rs:175`) | all | LAUNCH, DAILY, HOST/JOIN, TOMES, QUESTS, SETTINGS, QUIT; tome purchase and loadout toggles; side-panel rebuild |
| `join_panel_sync` | `src/ui/menus.rs` | `MainMenu` | all | Shows/hides the JOIN card (`title::join_card`); mirrors `CoopNote` and `JoinAddr` into text |
| `join_addr_input` | `src/ui/menus.rs` | `MainMenu` | all | Digits, dots, the colon before a port (21 characters), Backspace, Ctrl+V; Enter to join, Esc to cancel |
| `char_select_input` | `src/ui/menus.rs:474` | `CharSelect` (`src/main.rs:181`) | all | Hero pick (daily builds the run here), BACK |
| `planet_select_input` | `src/ui/menus.rs:580` | `PlanetSelect` (`src/main.rs:182`) | all | SET OUT builds a fresh `RunState`, BACK |
| `results_input` | `src/ui/menus.rs:648` | `Results` (`src/main.rs:183`) | all | Continue to the main menu |

**C. Dev systems** (`Update`)

| System | Defined | Condition | Gate | What it does |
|---|---|---|---|---|
| `dev_fast_boss` | `src/main.rs:504` | `InRun` (`src/main.rs:159`) | returns on Client | `--bossnow`: winds the clock once |
| `dev_stage_now` | `src/main.rs:484` | `InRun` and `--stagenow` in args (`src/main.rs:160-165`) | returns on Client | Requests stage 2 after 20 s of virtual time on stage 1 |
| `dev_autopick` | `src/main.rs:455` | `InRun` and `--autopick` in args (`src/main.rs:166-171`) | all | Auto-resolves card, chest and shop panels |

**D. Enemy chain** (`Update`, `.chain()`, InRun & playing; `src/main.rs:185-214`). Order is the listed order.

| # | System | Defined | Gate | What it does |
|---|---|---|---|---|
| D1 | `rebuild_hash` | `src/enemies.rs:473` | all | Rebuilds `SpatialHash` from every `Enemy` transform (pots and client proxies included) |
| D2 | `director_spawn` | `src/enemies.rs:539` | sim | Time-banked wave spawner (section 11.3) |
| D3 | `enemy_move` | `src/enemies.rs:1019` | sim | Great-circle steering, standoff/strafe for ranged kinds, separation, knockback, crowd animation. Must stay gated: proxies carry a real `Enemy` |
| D4 | the bosses (`bosses::rules`) | `src/bosses.rs` | mixed | A chain of its own between D7 and D8: `arena::run_fights` (sim: whose turn it is, and whom it lands on) or `follow_fights` (client: runs the clock on), `craterpillar_update` (every bead, on every machine), `beads_bite` and `cosmonaut::cling` (sim), `tell` (what gets through to it, and the word `Began`), `spellbound` and `hush` (every machine). Section 11.6 |
| D7 | `burrower_emerge` | `src/enemies.rs:1196` | sim | Buried timer, eruption damage, eruption ring |
| D8 | `enemy_contact` | `src/enemies.rs:1237` | sim | Melee contact hits (0.5 s per enemy) |
| D9 | `spitter_attack` | `src/enemies.rs:1274` | sim | Spitter and UFO shots |
| D10 | `beamer_attack` | `src/enemies.rs:1327` | sim | Beamer aim line (latched target) and railbolt |
| D11 | `lobber_attack` | `src/enemies.rs:1446` | sim | Mortar: landing telegraph plus arcing shell |
| D12 | `mortar_shells` | `src/enemies.rs:1499` | all | Moves shells along their arc (also animates streamed hazards on clients) |
| D13 | `enemy_projectiles` | `src/enemies.rs:1522` | all | Moves enemy shots; first astronaut touched takes the hit (damage 0 on clients) |
| D15 | `telegraphs` | `src/enemies.rs:1608` | all | Expands telegraph rings and detonates them (damage 0 on clients) |

**E. Player and weapon chain** (`Update`, `.chain()`, InRun & playing; `src/main.rs:215-228`). All ungated: on a client this is local prediction plus cosmetic weapon fire whose `HitMsg`s nothing reads.

| # | System | Defined | What it does |
|---|---|---|---|
| E1 | `gather_local_input` | `src/player.rs` | What his hands do (`input::Acts`) to the `LocalPlayer`'s `InputIntent`: camera-relative, and a small push of a stick is a small wish |
| E2 | `player_input` | `src/player.rs:418` | Intent to velocity for every `Player`: accel, friction, speed caps, jumps, bunny-hop, slide |
| E3 | `weapon_fire` | `src/combat.rs:212` | Cooldowns and firing for every living astronaut; reconciles drones and aura bubbles per (owner, weapon) |
| E4 | `projectile_move` | `src/combat.rs:580` | Moves player projectiles over the sphere; homing, boomerang return, collisions, rocket explosions |
| E5 | `drone_update` | `src/combat.rs:738` | Orbits drones around their owner and applies their hits |
| E6 | `beam_update` | `src/combat.rs:790` | Beam corridor ticks every 0.12 s |
| E7 | `aura_follow` | `src/combat.rs:841` | Moves and pulses aura bubbles |

**F. Interaction chain** (`Update`, `.chain()`, InRun & playing; `src/main.rs:229-248`)

| # | System | Defined | Gate | What it does |
|---|---|---|---|---|
| F1 | `charge_shrines` | `src/interact.rs:338` | sim | Fills charge rings by astronauts inside; blessing panel for the local player |
| F2 | `interact_system` | `src/interact.rs:394` | sim | Nearest interactable prompt and E handling, local player only; at Bevy's 16-parameter cap |
| F3 | `pickup_update` | `src/pickups.rs:110` | sim | Attraction, collection, shared XP, per-collector loot, `GrantOut` for the wire |
| F4 | `run_clock` | `src/director.rs:35` | sim | Stage clock, miniboss/boss marks, the door opening, THE STATIC |
| F5 | `levelup_trigger` | `src/director.rs:118` | all | Opens the local level-up panel when `pending_levelups > 0` |
| F6 | `debug_spawn_boss` | `src/bosses.rs` | sim, `--dev` | **DEV key B**: summons the planet's stage boss |

**G. Comet and storm** (`Update`, `(comet_system, dust_storm_system).run_if(is_simulating).chain()`, InRun & playing; `src/main.rs:249-254`)

| # | System | Defined | Gate | What it does |
|---|---|---|---|---|
| G1 | `comet_system` | `src/comet.rs:33` | sim | Comet Combo for the local player only |
| G2 | `dust_storm_system` | `src/events_world.rs:32` | sim | Mars storm lifecycle; `player_inside` for the local player only |

**H. Gem merge** (`src/main.rs:255-262`)

| System | Defined | Condition | Gate | What it does |
|---|---|---|---|---|
| `gem_merge` | `src/pickups.rs:375` | InRun & playing & `on_timer(1 s)` | sim | Above 550 gems, merges the excess plus 40 into one big gem |

**I. Consumers and always-in-run systems** (`Update`, unchained, `in_state(InRun)` only, so they also run in panel phases, where their `dt` guards stop most work; `src/main.rs:264-288`)

| System | Defined | Gate | What it does |
|---|---|---|---|
| `apply_hits` | `src/combat.rs:877` | sim | Resolves `HitMsg` on pots and enemies: damage, flash, knockback, cryo slow, lifesteal, deaths (`KillMsg`), boss death flag |
| `apply_player_hits` | `src/combat.rs:973` | sim | Resolves `PlayerHitMsg`: i-frames, evasion, armor, shield, HP, thorns, downed flag |
| `kill_drops` | `src/pickups.rs:296` | sim | Reads `KillMsg`: kill and pot counters, loot rolls |
| `fader_update` | `src/combat.rs:857` | all | Shrinks and despawns `Fader` visuals (melee sweeps, chain zaps) |
| `horde::overhear` | `src/horde/acting.rs` | client | A shot appeared: the nearest body of that kind fired it, so its proxy kicks and starts counting its cooldown |
| `horde::act` | `src/horde/acting.rs` | all | Last of all, for every body: what it is doing right now, packed into its `MeshTag` (16.7). Also the ration of hit flashes, and the light an elite wears |
| `player_physics` | `src/player.rs:523` | all | Gravity, sphere integration, prop collision, terrain contact, transform |
| `animate_player` | `src/player.rs:713` | all | Runs `animate_rig` for every `Player` |
| `player_upkeep` | `src/player.rs:842` | sim | Party difficulty, regen, i-frame/shield/powerup timers |
| `update_particles` | `src/fx.rs:164` | all | Particle motion and expiry |
| `stage_transition` | `src/director.rs:147` | all (only the host ever sets `PendingStage`) | Teleport to the next stage or victory |
| `downed_watch` | `src/director.rs:240` | sim | Run ends when every astronaut is down |
| `death_watch` | `src/director.rs:254` | sim | 1.6 real seconds after `Dead`, go to `Results` |

**J. In-run UI** (`Update`, unchained, `in_state(InRun)`; `src/main.rs:290-308`)

| System | Defined | Extra condition | What it does |
|---|---|---|---|
| `update_hud` | `src/ui/hud.rs:315` | | Timer, bonks, gold, silver, level, HP text and bar, XP bar, prompt, powerups, hurt vignette (ParamSet at the 8 cap) |
| `update_weapon_row` | `src/ui/hud.rs:385` | | Rebuilds the weapon/item tray when the weapon list changes |
| `update_boss_bar` | `src/ui/hud.rs` | | Shows the boss with the largest `max_hp`, with a mark at every line where one of his fights ends and the next begins (`bosses::marks`); nothing for one that is done fighting |
| `update_comet_hud` | `src/ui/hud.rs:547` | | Comet tail count and charge bar |
| `update_dust_overlay` | `src/ui/hud.rs:532` | | Fades the Mars haze in and out |
| `update_edge_markers` | `src/ui/hud.rs:446` | | Screen-edge squares for off-screen bosses, chests, Shady Guys, the cage, the door (its marker is there from the first second) and unfinished charge shrines |
| `tutorial_system` | `src/tutorial.rs:32` | `playing` | Mission Control lines; T replays them |
| `update_banners` | `src/ui/hud.rs:599` | | One banner at a time, 2.6 s each |
| `sync_choice_panel` | `src/ui/panels.rs:46` | | Builds the card panel when the phase or panel contents change |
| `choice_input` | `src/ui/panels.rs:139` | | Card picks (1-4 or click), R refresh, B banish, S skip |
| `chest_panel` | `src/ui/panels.rs` | | Chest reveal, once the card has turned over: TAKE IT (E, Enter or 1) / LEAVE IT (Esc or 2) |
| `shop_panel` | `src/ui/panels.rs:371` | | Shady Guy: buy with 1-3 or click, E or Esc to walk away |
| `pause_panel` | `src/ui/panels.rs` | | Esc pause, BACK TO IT, SETTINGS, ABANDON RUN; `ask` puts the question before the last one |

**K. Damage numbers** (`Update`, `(claim_numbers, update_numbers).chain()`, no state condition; `src/main.rs:309-312`)

| System | Defined | What it does |
|---|---|---|
| `claim_numbers` | `src/ui/numbers.rs:82` | Reads `NumberMsg`; merges into a live number within 1.6 m or claims the next pool slot |
| `update_numbers` | `src/ui/numbers.rs:131` | Projects numbers to the viewport, rises and fades them |

**L. Camera** (`PostUpdate`; `src/main.rs:313-318`)

| System | Defined | Condition | Ordering | What it does |
|---|---|---|---|---|
| `camera_rig` | `src/player.rs:747` | `InRun` | `.before(TransformSystems::Propagate)` | Mouse orbit chase camera, FOV punch, screenshake |

**M. Global** (`Update`, unchained, every state; `src/main.rs:320-333`)

| System | Defined | Condition / ordering | What it does |
|---|---|---|---|
| `cursor_control` | `src/player.rs:827` | | Locks and hides the cursor only in `InRun` + `Playing` |
| `shake_decay` | `src/fx.rs:18` | | Trauma decays 1.6 per real second |
| `hitstop_system` | `src/fx.rs:27` | | Hitstop slow-motion |
| `phase_time_control` | `src/fx.rs:47` | | Pauses/unpauses `Time<Virtual>` on `RunPhase` change |
| `play_sfx`, `hear_the_blows`, `hear_the_fallen`, `hear_the_wire`, `hear_body` | `src/audio.rs` | `PostUpdate`; `hear_the_wire` on a client only | Tell the desk what happened (section 17.3) |
| `conduct` | `src/music.rs` | `PostUpdate` | Tells the band what to play and how |
| `settings_panel` | `src/ui/settings.rs:85` | `.after(pause_panel)` | Settings overlay lifecycle and steppers |
| `button_hover` | `src/ui/mod.rs:55` | | Hover tint for every `Button` |

**N. NetPlugin** (`src/net.rs:343-457`)

In this table and the next two, a bare `:line` refers to the plugin's own file.

| System | Defined | Schedule | Condition | Gate | Ordering | What it does |
|---|---|---|---|---|---|---|
| `apply_cli_net` | `:1142` | `Startup` | | all | | See A |
| `send_player_build` | `:601` | `Update` | `on_timer(500 ms)` (virtual) | client | | Sends `PlayerBuildMsg` |
| `apply_player_build` | `:619` | `Update` | | host | | Applies peers' builds |
| `adopt_my_vitals` | `:583` | `Update` | | client | | Copies own hp and down flag from the host's copy |
| `relay_grants` | `:660` | `Update` | | host | | `GrantOut` to `XpGrantMsg`/`LootGrantMsg` |
| `apply_xp_grant` | `:697` | `PreUpdate` | | client | after `ClientSystems::Receive` | Shared XP onto the local sheet |
| `apply_loot_grant` | `:710` | `PreUpdate` | | client | after `ClientSystems::Receive` | Gold, food, powerups onto the local sheet |
| `push_run_snapshot` | `:496` | `Update` | `on_timer(250 ms)` | host | | Sends `RunSnapMsg` (no state gate: also sends from the menus) |
| `apply_run_snapshot` | `:521` | `PreUpdate` | | client | after `ClientSystems::Receive` | Adopts the host's run; raises `pending_stage` |
| `announce_player_ids` | `:478` | `Update` | `on_timer(500 ms)` | host | | Sends `AssignPlayerId` to each authorized client |
| `receive_player_id` | `:736` | `PreUpdate` | | client | after `ClientSystems::Receive` | Latches `MyPlayerId` |
| `report_connection` | `:1020` | `Update` | | all | | Logs client-state and peer-count changes |
| `bot_input` | `:790` | `Update` | `NetDebug.bot` | all | after `gather_local_input`, before `player_input` | `--botinput` circle-strafe |
| `log_astronauts` | `:800` | `Update` | `NetDebug.log` | all | | `--netlog` pose, checksum and invariant dump |
| `netenemy::log_stream_stats` | `src/netenemy.rs:1269` | `Update` | `NetDebug.log` | all | | `--netlog` stream statistics |
| `send_local_input` | `:749` | `Update` | | client | after `gather_local_input` and `bot_input`, before `player_input` | Sends `PlayerInputMsg` every frame |
| `seat_joining_players` | `:883` | `Update` | | host | chain 1 of 3, before `player_input` | Gives each connected client a slot and a body |
| `unseat_leaving_players` | `:954` | `Update` | | host | chain 2 of 3 | Frees slots and bodies of departed clients |
| `apply_remote_input` | `:981` | `Update` | | host | chain 3 of 3 | Routes `PlayerInputMsg` onto the peer's `InputIntent` |
| `push_net_transform` | `:1178` | `Update` | | sim | | `Player` to `NetTransform` for every astronaut |
| `push_player_vitals` | `:1188` | `Update` | | sim | | `PlayerState` to `PlayerVitals` for every astronaut |

**O. EnemyStreamPlugin** (`src/netenemy.rs:152-221`)

| System | Defined | Schedule | Gate | Ordering | What it does |
|---|---|---|---|---|---|
| `assign_net_ids` | `:240` | `Update` | net-host | | `NetId` for every `Enemy` (pots and bosses included); quarantined recycling |
| `stream_pickups` | `:602` | `Update` | net-host | | Pickup spawn/despawn events |
| `stream_hazards` | `:480` | `Update` | net-host | | `Added<EnemyProjectile/Telegraph/MortarShell>` to hazard events |
| `bosses::wire::stream` | `src/bosses/wire.rs` | `Update` | net-host | | 20 Hz boss list |
| `stream_enemies` | `:280` | `Update` | net-host | `.after(assign_net_ids)` | 15 Hz per-client crowd snapshot |
| `client_stage_transition` | `:775` | `Update` | client | client chain 1 of 8 | Rebuilds the world on a host stage change |
| `bosses::wire::receive` | `src/bosses/wire.rs` | `Update` | client | chain 2 | Boss proxies |
| `receive_pickups` | `:657` | `Update` | client | chain 3 | Loot proxies |
| `receive_hazards` | `:519` | `Update` | client | chain 4 | Hazard visuals (damage 0) |
| `receive_enemies` | `:1070` | `Update` | client | chain 5 | Crowd proxies |
| `bosses::wire::drive` | `src/bosses/wire.rs` | `Update` | client | chain 6 | Eases boss proxies |
| `drive_proxies` | `:1206` | `Update` | client | chain 7 | Eases, animates and reaps crowd proxies |
| `animate_net_pickups` | `:722` | `Update` | client | chain 8 | Bobs streamed loot and flies it to nearby astronauts (cosmetic) |
| `clear_stream_indices` | `:225` | `OnExit(InRun)` | all | | Clears the three id-to-entity maps |

The client chain has no `AppState` condition; its members tolerate a missing `CurrentPlanet` with `Option<Res<_>>`.

**P. RemoteVisualsPlugin** (`src/remote.rs:45-57`)

| System | Defined | Schedule | Condition | Gate | Ordering |
|---|---|---|---|---|---|
| `spawn_remote_rigs` | `:63` | `Update` | `InRun` | client | chain 1 of 3 |
| `drive_remote_transforms` | `:117` | `Update` | `InRun` | client | chain 2 |
| `animate_remote_rigs` | `:172` | `Update` | `InRun` | client | chain 3 |
| `despawn_remote_rigs` | `:199` | `OnExit(InRun)` | | all | |

**Q. PlayLogPlugin**

| System | Defined | Schedule | Gate | What it does |
|---|---|---|---|---|
| `health_line` | `src/playlog.rs:88` | `Update` | all | Writes a health line every 5 real seconds |
| `ignition::what_draws`, `the_first_picture` | `src/ignition.rs` | `Startup`, `Update` | all, windowed | Write into the session log which driver draws, and when the first picture was up |

### 7.3 Explicit ordering constraints (complete list)

| Constraint | Where | Why |
|---|---|---|
| Chains D, E, F, G, K | `src/main.rs:212,226,246,252,311` | Intra-frame data flow (hash before steering, input before fire, and so on) |
| `bot_input` after `gather_local_input`, before `player_input` | `src/net.rs:421-427` | The bot must overwrite the keyboard intent before movement |
| `send_local_input` after `gather_local_input` and `bot_input`, before `player_input` | `src/net.rs:433-443` | It must ship the final intent. Anything new that writes `InputIntent` must be `.before(send_local_input)` |
| `seat → unseat → apply_remote_input` chain, before `player_input` | `src/net.rs:446-452` | Remote intent lands the same frame it arrives |
| `stream_enemies` after `assign_net_ids` | `src/netenemy.rs:189-195` | Fresh ids first |
| Client chain `client_stage_transition` first | `src/netenemy.rs:196-214` | Every decode uses the new planet's radius |
| Client receivers after `ClientSystems::Receive` | `src/net.rs:371-376,400-405,412-417` | Read this frame's packets |
| `settings_panel` after `pause_panel` | `src/main.rs:330` | One Esc closes settings without also resuming |
| `camera_rig` before `TransformSystems::Propagate` | `src/main.rs:313-318` | Camera transform propagates the same frame |
| `bank_results` before `spawn_results` | `src/main.rs:145-155` | Results screen reads the fresh `ResultsData` |

### 7.4 Notable unordered pairs

| Pair | Consequence |
|---|---|
| `player_input` (E2) and `player_physics` (set I) | No explicit order; the velocity applied can lag one frame |
| Enemy chain D and weapon chain E | `rebuild_hash` may run after `projectile_move` reads the hash; a one-frame staleness |
| E/Esc handlers: `interact_system` (F2), `chest_panel`, `shop_panel`, `pause_panel` (J), `settings_panel` (M) | One key press can be handled by two systems in the same frame |
| `levelup_trigger` (F5) and `choice_input` (J) | Harmless; the panel appears one frame later at worst |
| `stream_*` (O) and the simulation | `Added<>` filters catch anything spawned since the last run, so ordering does not matter |
| `HitMsg`/`PlayerHitMsg` writers (D, E, G) and readers (I) | Messages are double-buffered, so a message written after its reader ran is read the next frame |

---

## 8. ECS data model (every component and resource)

### 8.1 Entity archetypes

| Entity | Components | Spawned by |
|---|---|---|
| Local astronaut | `Player`, `PlayerState`, `PlayerId`, `InputIntent`, `NetTransform`, `PlayerVitals`, `Replicated`, `Transform`, `Visibility`, `StageScoped`, `LocalPlayer`; rig children (section 16.6) | `player::spawn_player` `src/player.rs:117-175` |
| Peer astronaut on the host | The same without `LocalPlayer`; driven by network `InputIntent` | `seat_joining_players` `src/net.rs:883-951`; carried across stages by `stage_transition` |
| Replicated astronaut on a client | `PlayerId`, `NetTransform`, `PlayerVitals` (replicon-owned). If its id is not `MyPlayerId`, the client adds `RemoteAstronaut`, `Transform`, `Visibility` and rig children. **Never** `Player`, `PlayerState` or `StageScoped` | replicon; `spawn_remote_rigs` `src/remote.rs:63-112` |
| Enemy (host/solo) | `Enemy`, `horde::body` (`Mesh3d`, `MeshMaterial3d<HordeMat>`, `Acting`, `MeshTag`), `Transform`, `StageScoped`; `Spitter` (Spitter, UFO), `Buried` (Burrower), `Beamer`, `Lobber` by kind; `NetId` when hosting | `spawn_enemy` `src/enemies.rs:483-536` |
| Boss or miniboss (host/solo) | `Enemy{kind: Bruiser, elite: true, xp: 50}`, `Boss`, `Fight`, `Guard`, `horde::body`, `Transform`, `StageScoped`; `MinibossSlot` for the two small ones; `CraterpillarHead`, `AnubotBeam`, `Grip` by kind; `NetId` when hosting | `bosses::raise`, `bosses::body_of` in `src/bosses.rs` |
| Craterpillar bead | `CraterpillarSegment`, `Part{role: Body or Choir}`, a real `Enemy` (so it can be hit: on the string a blow at it is a blow at the head, in the choir it has health of its own), `SelfSteered`, `horde::body`, `Transform`, `StageScoped` | `worm::string` |
| A Prospector's shaft | `Part{role: Shaft}`, `StageScoped` | `prospector::dug` |
| Bodies in several pieces (the tube man, the Cosmonaut) | `rig::Piece`: children of nobody, put where they belong every frame | `src/bosses/rig.rs` |
| The court's furniture | jurors, the giant gavel, the two obelisks, the wall's rim | `src/bosses/furniture.rs` |
| Pot | `Pot`, `Enemy{speed 0, contact_cd INF, hp 1}`, mesh, material, `Transform`, `StageScoped`; `NetId` when hosting (never streamed) | `src/interact.rs:161-193` |
| Crowd proxy (client) | `Enemy{damage 0, xp 0, hp 1, max_hp 1}`, `NetEnemy`, `NetId`, `horde::body`, `Transform`, `StageScoped` | `receive_enemies` `src/netenemy.rs:1132-1160` |
| Boss proxy (client) | The same body with the same `Fight` in it, `Enemy{damage 0, hp = fraction, max_hp 1}`, `NetBoss`, `NetId` | `bosses::wire::receive` |
| Enemy hazard | `EnemyProjectile`, `Telegraph` or `MortarShell`, mesh, material, `Transform`, `StageScoped`; on a client also `NetHazard` with damage 0 | `src/enemies.rs:1223-1231,1314-1320,1386-1400,1478-1493,1578-1601`; `src/netenemy.rs:536-577` |
| Pickup | `Pickup`, mesh, material, `Transform`, `StageScoped`; `PickupNetId` when hosting and on clients | `spawn_pickup` `src/pickups.rs:73-106`; `receive_pickups` `src/netenemy.rs:691-701` |
| Interactable | `Interactable`, pedestal mesh/material, `Transform`, `StageScoped`, one child shape | `src/interact.rs:198-233,299-335` |
| Charge shrine | `ChargeShrine`, `ShrineRing`, torus mesh, material, `Transform`, `StageScoped` | `src/interact.rs:283-295` |
| Player weapon entities | `Projectile`, `Drone`, `Beam` or `AuraVis`, plus `Fader` visuals; all `StageScoped` | `weapon_fire` `src/combat.rs:212-577` |
| Particle | `Particle`, mesh, material, `Transform`, `StageScoped` | `fx::burst` `src/fx.rs:132-162` |
| Scenery | `GroundRoot`, `SceneryRoot` (their drawn pieces are children), flora, the sun's light and disc, the Moon's Earthlight; all `StageScoped` | `planet::spawn_stage` |
| Dust storm | `DustStormVis`, `Transform`, `Visibility`, `StageScoped`; on a screen its two sheets of dust are children of it (`scenery::dust`) | `raise_the_dome` in `src/events_world.rs` |
| Camera | `Camera3d`, `Hdr`, `Bloom`, `Tonemapping`, `Transform`, `PlayerRig`; lives for the whole process | `src/main.rs:337-346` |
| The desk | `AudioPlayer<Broadcast>`, `PlaybackSettings::ONCE`; one, spawned at startup and never despawned. No sound is an entity | `src/audio.rs` |
| UI trees | HUD, menus, panels, overlays, 64 damage numbers | Section 18 |

### 8.2 Gameplay components

| Component | Fields (type) and meaning | Defined |
|---|---|---|
| `Player` | `dir: Vec3` unit direction from the planet core (the position); `height: f32` above terrain; `vel_t: Vec3` world-space tangent velocity; `vel_r: f32` radial velocity; `grounded: bool`; `facing: Vec3` tangent unit vector; `jumps_used: i32`; `slide_timer`, `slide_cd`: slide state; `land_timer` time since landing (bunny-hop window); `coyote` (effectively dead: set only while grounded); animation state `stride`, `gait_amp`, `squash`, `squash_amt`, `lean` | `src/player.rs:14-33` |
| `PlayerId(u8)` | Owner slot. 0 = the host's astronaut **and** every client's own predicted astronaut; 1-3 = peers on the host. Replicated | `src/player.rs:37-38` |
| `LocalPlayer` | Marker: the one astronaut this machine drives | `src/player.rs:41-42` |
| `InputIntent` | `wish: Vec3` normalized tangent move direction; `forward: Vec3` camera forward (tangent); `jump`, `slide`, `interact: bool`. `player_input` reads only `wish`, `jump`, `slide`; nothing reads `forward` or `interact` | `src/player.rs:70-77` |
| `PlayerRig` | Marker on the camera | `src/player.rs:79-80` |
| `Joint` | `limb: Limb` (ArmL, ArmR, LegL, LegR, Head, Body); `rest: Transform` pose composed from every frame; `lag: f32` never read | `src/player.rs:83-101` |
| `PlayerState` | Per-astronaut sheet: `character: AstronautKind`; `xp`, `level`, `xp_needed`, `pending_levelups`; `gold: u64`; `weapons: Vec<WeaponInstance{kind, level, cd}>`; `items: Vec<(ItemKind, u32)>`; `stats: Stats`; `hp`, `shield`, `shield_cd`, `iframes`; `banishes` (3), `refreshes` (2, Fortuna +2); `banned_items: HashSet<ItemKind>`; `frenzy_timer` (Yuki), `fast_move` (above 1.08 x run speed), `reticle_timer` (0-1.5 s cycle); `powerups: Vec<(PowerupKind, secs)>`; `dead: bool` | `src/run.rs:138-161`; `new` at `src/run.rs:202-234` |
| `StageScoped` | Marker: despawned by `despawn_stage` and stage transitions | `src/planet.rs:13-14` |
| `Enemy` | `kind: EnemyKind`; `dir: Vec3` position; `hover` height; `speed`; `damage` (contact); `xp` drop; `hp`, `max_hp`; `elite`; `contact_cd` (0.5 s between contact hits; INF on pots); `slow` 0-0.9; `knock: Vec3` decaying tangent impulse; `flash` hit-flash 0-1; `scale`; `wobble` per-enemy phase; `stride` gait phase | `src/enemies.rs:17-37` |
| `Boss` | `kind: BossKind`; `phase: u8`, which of its fights this is; `is_done()`: there is somebody there still, and no fight in him | `src/bosses.rs` |
| `Fight` | everything that is to be known of what a boss is at: `phase`, `step` (Enter, Warn, Strike, Rest), `at` (which move of the list), `n` (how many so far), `t` (seconds into the step), `clock`, `aim`, `mark`, `way`, `extra`. It is what crosses the wire | `src/bosses.rs` |
| `Guard` | what gets through to it just now: `take`, `floor` (the phase's line: no blow goes below it), `light` (only from in there) | `src/bosses.rs` |
| `Part` | a piece of a boss that stands somewhere of its own: `boss`, `idx`, `role`, `from`, `to`, `t`, `whole`, `high` | `src/bosses.rs` |
| `Watches` | an enemy in the light of the Cosmonaut's screen: it stands there, hurts nobody, and nothing aims at it | `src/bosses/cosmonaut.rs` |
| `CraterpillarHead` | `trail: VecDeque<(Vec3, f32)>`: where the head has been and how far over the ground (or under it), newest first, one point per 0.4 m, 96 of them | `src/bosses/worm.rs` |
| `CraterpillarSegment` | `head: Entity`, `idx: usize` (0-11), `scale` (tapering) | `src/bosses/worm.rs` |
| `AnubotBeam` | `state: u8` 0 idle, 1 charging, 2 firing, and the way it points: worked out from his `Fight` every frame (`judge::follow`) for whoever wants to know | `src/bosses/judge.rs` |
| `Spitter` | `cd` shot cooldown (Spitter and UFO) | `src/enemies.rs:89-92` |
| `Beamer` | `cd`; `charging` (>0 while painting the aim line); `aim: Vec3` locked heading; `target: Option<Entity>` latched for the whole telegraph | `src/enemies.rs:95-104` |
| `AimLine` | `owner: Entity` (the Beamer) | `src/enemies.rs:107-110` |
| `Lobber` | `cd` | `src/enemies.rs:113-116` |
| `MortarShell` | `from`, `to` directions; `t` progress 0-1; `dur` flight time. Visual only; the telegraph deals the damage | `src/enemies.rs:119-125` |
| `Buried` | `timer` until eruption (1.3 s) | `src/enemies.rs:127-130` |
| `EnemyProjectile` | `dir`, `heading`, `speed`, `damage`, `life`, `hover` | `src/enemies.rs:132-140` |
| `Telegraph` | `timer`, `max`, `radius`, `damage`, `dir`, `ring` (true = only the edge band hurts) | `src/enemies.rs:145-153` |
| `horde::Acting` | What a body has in mind that its other components do not say: its eased turn, how far along a snap or a wind-up is, when it last flashed. Every machine works it out for itself | `src/horde/acting.rs` |
| `horde::EdgeLight` | Marker on the child an elite wears: the light round it, cut from its own body (`Body::edge_mesh`, 16.7) | `src/horde.rs` |
| `Projectile` | `owner: Entity` (shooter); `dir`, `heading`; `speed`; `damage`; `pierce: i32`; `life`; `size`; `kind: ProjKind` (Straight, Seek, Boomerang{age, out_time}, Rocket{aoe}); `hit_cd: HashMap<Entity, f32>` per-target re-hit cooldown (0.5 s) | `src/combat.rs:107-130` |
| `Drone` | `owner`, `weapon`, `idx`, `count`, `damage`, `radius`, `deg_per_sec`, `tick` (0.3 s after a hit) | `src/combat.rs:132-145` |
| `Beam` | `owner`, `heading`, `range`, `width`, `damage`, `ticks_left`, `tick_cd` (0.12 s) | `src/combat.rs:147-159` |
| `Fader` | `life`, `max` | `src/combat.rs:161-165` |
| `AuraVis` | `owner`, `weapon` | `src/combat.rs:167-174` |
| `Pickup` | `kind: PickupKind` (Xp(f32), Gold(u64), Silver(u64), Food, Powerup(PowerupKind)); `dir`; `flying`; `speed`; `bob` phase; `target: Option<Entity>` latched collector | `src/pickups.rs:13-32` |
| `Pot` | `broken: bool` | `src/interact.rs:20-23` |
| `Interactable` | `kind: InteractKind` (Chest, ShadyGuy, GreedShrine, MagnetShrine, Moai, Microwave, Cage, Teleporter, Bell, Hoard); `used`; `chest_item: Option<ItemKind>` (rolled on first open); `stock: Vec<(ItemKind, price, sold)>` (Shady Guy) | `src/interact.rs:25-44` |
| `ChargeShrine` | `progress` 0-1; `done` | `src/interact.rs:46-50` |
| `ShrineRing` | Marker (never queried) | `src/interact.rs:52-53` |
| `DustStormVis` | Marker on the root of the dust storm | `src/events_world.rs` |
| `Particle` | `vel`, `life`, `max_life`, `gravity` | `src/fx.rs:90-96` |
| `TutorialText` | Marker on the HUD tutorial line | `src/tutorial.rs:29-30` |

### 8.3 Networking components

| Component | Fields and meaning | Defined |
|---|---|---|
| `NetTransform` | Replicated pose: `dir: Vec3`, `height: f32`, `facing: Vec3`. Written every frame by `push_net_transform` | `src/net.rs:63-68` |
| `PlayerVitals` | Replicated: `hp`, `max_hp`, `level: u32`, `down: bool`. Written every frame by `push_player_vitals` | `src/net.rs:71-77` |
| `Replicated` (replicon) | Marks astronauts for replication | added at `src/player.rs:167` |
| `NetId(u16)` | Enemy wire id: 15-bit id (`ID_MASK 0x7FFF`) plus a flag bit (`0x8000`) used only on the wire | `src/netenemy.rs:50-54` |
| `NetEnemy` | Client crowd proxy: `target` last streamed direction, `shown` smoothed direction, `speed` derived gait speed, `last_seen` (virtual seconds) | `src/netenemy.rs:113-121` |
| `NetBoss` | Client boss proxy: where the host has it and what it is meant for there, eased to and not jumped to; the host's clock when it said so | `src/bosses/wire.rs` |
| `NetHazard` | Marker on client-built hazard visuals | `src/netenemy.rs:472-473` |
| `PickupNetId(u16)` | Pickup wire id | `src/netenemy.rs:585-586` |
| `RemoteAstronaut` | Client teammate rig state: smoothed `dir`, `height`, `facing`; derived `speed`, `vel_r`, `grounded`; `anim: RigAnim` | `src/remote.rs:30-41` |

### 8.4 UI components (markers unless noted)

| Module | Components |
|---|---|
| `src/ui/hud.rs:12-52` | `HudRoot`, `TimerText`, `KillsText`, `GoldText`, `SilverText`, `LevelText`, `XpFill`, `HpFill`, `HpText`, `WeaponRow`, `BannerText`, `PromptText`, `BossBarWrap`, `BossBarFill`, `BossBarName`, `PowerupText`, `Vignette`, `CometText`, `DustOverlay`, `EdgeMarker` |
| `src/ui/menus.rs:31-115` | `MenuRoot`, `LaunchBtn`, `TomesBtn`, `QuestsBtn`, `QuitBtn`, `SettingsBtn`, `DailyBtn`, `MenuBtn` (enum: Launch, Daily, Tomes, Quests, Settings, Quit, HostCoop, JoinCoop, JoinConfirm, JoinCancel), `CoopNoteText`, `JoinPanel`, `JoinAddrText`, `SidePanel`, `TomePlus(TomeKind)`, `TomeToggle(TomeKind)`, `CharCard(AstronautKind)`, `PlanetCard(PlanetKind, u32)`, `BackBtn`, `ContinueBtn` |
| `src/ui/panels.rs:11-43` | `ChoiceRoot`, `ChoiceCard(usize)`, `RefreshBtn`, `BanishBtn`, `SkipBtn`, `ChestRoot`, `ChestTake`, `ChestLeave`, `ShopRoot`, `ShopBuy(usize)`, `ShopClose`, `PauseRoot`, `ResumeBtn`, `AbandonBtn`, `PauseSettingsBtn` |
| `src/ui/numbers.rs:13-22` | `DamageNumber{active, world, life, max_life, value, crit, kind}` |
| `src/ui/settings.rs:68-76` | `SettingsRoot`, `SettingsStep{setting, dir}`, `SettingsClose` |

### 8.5 Resources

| Resource | Fields and meaning | Defined | Inserted |
|---|---|---|---|
| `State<AppState>` / `NextState<AppState>` | App state | `src/main.rs:35-44` | `init_state` `src/main.rs:90` |
| `RunPhase` | Playing, LevelUp, Modal, Paused, Dead | `src/run.rs:68-77` | `src/main.rs:91` |
| `RunState` | Run-global state, table 8.6 | `src/run.rs:101-133` | `boot`, menus |
| `ChoicePanel` | `title`, `options: Vec<UpgradeOption>`, `banishing`, `is_levelup` (false for shrine, Moai, microwave) | `src/run.rs:632-640` | `src/main.rs:92` |
| `GameRng(StdRng)` | Seeded spawn stream, reseeded per stage | `src/run.rs:22-35` | `src/main.rs:104` |
| `CamRig` | `forward: Vec3` persistent tangent forward (default `-Z`); `pitch` (default 0.55 rad) | `src/player.rs:103-115` | `src/main.rs:93` |
| `Shake` | `trauma` 0-1 | `src/fx.rs:7-16` | `src/main.rs:94` |
| `Hitstop` | `timer` (real seconds) | `src/fx.rs:22-25` | `src/main.rs:95` |
| `ParticleAssets` | `mesh`, `mats: Vec<(Pcolor, Handle)>` | `src/fx.rs:74-88` | `setup_particles` |
| `SpatialHash` | `map: HashMap<IVec3, Vec<(Entity, Vec3)>>` of enemies in 2.2 m world cells | `src/enemies.rs:180-205` | `src/main.rs:96` |
| `Director` | `spawn_bank` fractional spawns owed; `elite_timer` (45 s, then 40 s); `tick` batch timer | `src/enemies.rs:207-218` | `src/main.rs:97`, reset per stage |
| `EnemyAssets` | Per-kind `meshes`, `coarse_meshes`, `edge_meshes` (an elite's light) and `mats` maps (every `mats` entry is the same `horde_mat`); `boss_meshes` by `BossKind`, `bead_meshes` by segment; `rig_meshes` (the pieces of the bodies in several pieces), `prop_meshes` (the court's furniture); `horde_mat`, `ghost_night_mat`, `edge_mat`; `proj_mesh`, `proj_mat`; `ring_mesh`, `ring_mat` | `src/enemies.rs:155-174` | `setup_enemy_assets` |
| `WeaponAssets` | `proj_mesh`, `drone_mesh`, `beam_mesh`, `sweep_mesh`, `aura_mesh`; `mats` and `aura_mats` per `WeaponKind` | `src/combat.rs:18-28` | `setup_weapon_assets` |
| `PickupAssets` | Gem, coin, food and powerup meshes; `gem_mat`, `big_gem_mat` (value >= 10), `coin_mat`, `silver_mat`, `food_mat`, `power_mat` | `src/pickups.rs:34-46` | `setup_pickup_assets` |
| `PendingStage(Option<usize>)` | Requested stage index; `>= chain.len()` means victory | `src/director.rs:17-19` | `src/main.rs:98` |
| `ResultsData` | `victory`, `kills`, `level`, `gold`, `silver_earned`, `time`, `quests_completed: Vec<String>`, `daily: Option<(name, best, new_best)>` | `src/director.rs:21-32` | `src/main.rs:99`, replaced by `bank_results` |
| `InteractPrompt(Option<String>)` | HUD prompt text | `src/interact.rs:56-57` | `src/main.rs:100` |
| `ChestPanel` | `open`, `item`, `cost`, `chest: Option<Entity>` | `src/interact.rs:60-66` | `src/main.rs:101` |
| `ShopPanel` | `open`, `vendor: Option<Entity>`, `offers` | `src/interact.rs:68-74` | `src/main.rs:102` |
| `Comet` | `active`, `count` tail size, `peak`, `charge`, `break_timer`, `flash`, `fires` (lifetime cash-outs) | `src/comet.rs:15-30` | `src/main.rs:103`, reset in `enter_run` |
| `PropColliders(Vec<PropCollider{dir, radius, height}>)` | Solid props of the current stage | `src/planet.rs:19-56` | `src/main.rs:105`, replaced per stage |
| `CurrentPlanet` | `kind`, `radius`, `terrain: Terrain` | `src/planet.rs:59-89` | first by `enter_run`; never removed |
| `Tutorial` | `active`, `step` 0-6, `timer` | `src/tutorial.rs:10-15` | `src/main.rs:106` |
| `DustStorm` | `active`, `dir`, `radius` (24 m), `heading`, `timer`, `primed`, `player_inside` (local player only), `spawned_vis` | `src/events_world.rs` | `src/main.rs` |
| `events::Event` | What is on (`now()`), what is still to come, how long ago the squad landed (section 11.15) | `src/events.rs` | `EventsPlugin` |
| `events::Air`, `eclipse::Show`, `whiteout::parade::Parade` | What an event does to light and air, how the eclipse is staged on this machine, who walks by in the snow. Presentation, and nothing while there is no event | `src/events.rs`, `src/events/` | `EventLooksPlugin` |
| `SettingsOpen(bool)` | Settings overlay visible | `src/ui/settings.rs:9-10` | `src/main.rs:108` |
| `Selected` | Menu choice: `character`, `planet`, `daily` | `src/ui/menus.rs:17-29` | `src/main.rs:109` |
| `MenuTab` | None, Tomes, Quests | `src/ui/menus.rs:100-106` | `src/main.rs:110` |
| `BannerQueue` | `current: Option<(String, secs)>`, `queue: Vec<String>` | `src/ui/hud.rs:54-58` | `src/main.rs:111` |
| `JoinAddr(String, bool)` | The address being typed, and whether it is marked (the next character replaces it). Starts with `MetaSave::last_address`, or `127.0.0.1` | `src/ui/menus.rs` | `src/main.rs` |
| `JoinOpen(bool)` | IP-entry overlay visible | `src/ui/menus.rs:66-67` | `src/main.rs:173` |
| `CoopNote(String)` | Co-op status line | `src/ui/menus.rs:71-72` | `src/main.rs:174` |
| `NumberCursor(usize)` | Round-robin pool cursor | `src/ui/numbers.rs:24-25` | `spawn_number_pool` |
| `Desk` | The sending end of the queue to the mixer | `src/audio.rs` | `SoundPlugin` |
| `Rack` | The `Studio` (recordings) and the queue's far end, until somebody with a sound card takes it | `src/audio.rs` | `SoundPlugin` |
| `MetaSave` | The save file, section 13 | `src/save.rs:31-53` | `boot` |
| `GlobalAmbientLight` | Color (0.65, 0.7, 0.9), brightness 80 | Bevy | `src/main.rs:81-85` |
| `NetRole` | Solo (default), Host, Client. `simulates()` = not Client; `is_networked()` = not Solo | `src/net.rs:42-58` | `NetPlugin`; replaced by `start_host`/`start_join` |
| `RunSync` | Client: `seeded` (first snapshot arrived), `world_built` (set by `enter_run`), `pending_stage: Option<usize>` | `src/net.rs:123-131` | `src/net.rs:368` |
| `MyPlayerId(Option<u8>)` | Client: the id the host assigned | `src/net.rs:288-289` | `src/net.rs:391` |
| `PeerSlots` | Host: `map: HashMap<client Entity, u8>` | `src/net.rs:306-330` | `src/net.rs:393` |
| `NetDebug` | `bot` (`--botinput`), `log` (`--netlog`) | `src/net.rs:335-339` | `src/net.rs:420`, overwritten by `apply_cli_net` |
| `RenetServer`, `NetcodeServerTransport` / `RenetClient`, `NetcodeClientTransport` | Transport, present only while hosting / joining | renet | `start_host` / `start_join` |
| `RepliconChannels`, `State<ClientState>`, `State<ServerState>` | replicon | replicon | `RepliconPlugins` |
| `NetEnemyIds` | Host id allocator: `next`, `free`, `quarantine: VecDeque<(due, id)>` | `src/netenemy.rs:59-96` | `src/netenemy.rs:154` |
| `ClientResidency` | Host: per client entity, the set of enemy ids that client is believed to have | `src/netenemy.rs:100-101` | `src/netenemy.rs:155` |
| `SnapClock` | Host: `acc` time accumulator, `seq: u16` snapshot sequence | `src/netenemy.rs:104-108` | `src/netenemy.rs:156` |
| `NetEnemyIndex`, `NetBossIndex`, `NetPickupIndex` | Client: wire id to proxy entity | `src/netenemy.rs:123-124,136-137,593-594` | `src/netenemy.rs:157-160` |
| `PickupIds` | Host: `next: u16` (wrapping, never 0) | `src/netenemy.rs:588-591` | `src/netenemy.rs:159` |
| `NetEnemyStats` | Client receive counters: `records`, `chunks`, `bytes`, `seq_gaps`, `last_seq`, `next_print` | `src/netenemy.rs:140-148` | `src/netenemy.rs:161` |
| `PlayLog` | `path` of the session file; `next` health-line time | `src/playlog.rs` | `PlayLogPlugin::build` |

### 8.6 `RunState` fields

| Field | Meaning | Written by | In `RunSnapMsg` |
|---|---|---|---|
| `from: usize` | The row of the road (`content/journey.rs`) this run began on | `RunState::new`; leaving the camp | yes (`u8`) |
| `rung: Option<door::Rung>` | Who rang and how long ago; None as long as nobody has | `resolve_uses`, `door::listen` | yes |
| `hoard: Option<door::Hoard>` | Where the boss left his chest, and how many cards are in it | `door::pay_out` | yes |
| `between: Option<passage::Between>` | The squad is between two worlds: which door it was, where it leads, and how far they are | `stage_transition`, `passage` | yes |
| `stage: usize` | The row of the road they are on | `stage_transition`; client adopts | yes (`u8`) |
| `timer` | Stage countdown (`journey::clock`) | `run_clock` | yes |
| `elapsed` | Seconds into this stage (drives the spawn mix and scaling) | `run_clock` | yes |
| `total_elapsed` | Seconds into the run | `run_clock` | yes |
| `silver_run` | Silver earned this run | pickups, comet | yes |
| `kills` | Kills this run (pots excluded) | `kill_drops` | yes |
| `greed_stacks` | Greed shrines used (+12% difficulty, +8% luck each) | `interact_system` | **no** |
| `boss_spawned`, `boss_dead` | Stage boss flags | `run_clock`, `apply_hits`, DEV B | yes |
| `minibosses_spawned: [bool; 2]` | Miniboss marks consumed | `run_clock`, `--bossnow` | no |
| `static_active`, `static_timer` | THE STATIC and its duration | `run_clock` | yes |
| `teleporter_open` | The front door is open (the code still says teleporter; a player never reads it) | `run_clock` | yes |
| `run_seed: u64` | World seed | `new` (`fresh_seed`), daily, `--seed`, client adopts | yes |
| `is_daily` | Daily run | `char_select_input` | no |
| `microwave_used` | Microwave spent this stage | `interact_system` | no |
| `chest_opens: u32` | Drives chest price growth; **never incremented** (bug H2) | nothing | no |
| `shrines_charged` | Charge rings completed | `charge_shrines` | no |
| `pots_broken` | Pots broken | `kill_drops` | no |
| `chests_opened` | Banked into `counters.chests`; **never incremented** (H2) | nothing | no |
| `gold_collected` | Gold picked up (host-side `gold_gain` applied) | `collect` | yes |
| `evolves` | Banked into `counters.evolves`; **never incremented** (H3) | nothing | no |
| `shade: f32` | How much of the daylight an eclipse holds back, 0 to 1. `daynight::Sun` counts it in | `events::eclipse::cast_shade`, on every machine | no (worked out from the event) |
| `result: Option<RunResult>` | Victory, Death or Abandoned | `downed_watch`, `stage_transition`, ABANDON | no |
| `difficulty` | Party difficulty: max over players' `stats.difficulty` | `player_upkeep`, greed shrine | yes |
| `character` | Hero of the local player (menus, fallbacks) | `new` | no |

### 8.7 `Stats` (27 fields)

`Stats` (`src/stats.rs:38-66`) is the derived sheet, rebuilt by `PlayerState::recompute_stats` (`src/run.rs:236-275`) from defaults, equipped tomes, the hero passive, items, greed stacks and `+1 max HP per level above 1`. `recompute_stats` preserves HP as a fraction of max HP. `StatKind` (`src/stats.rs:7-35`) names the same 27 stats for boosts.

| Field | Default | Consumed by | Granted by |
|---|---|---|---|
| `max_hp` | 100 | HP cap, food heal, Gristle/Ironclad thresholds | Health tome, Space Borgar, Ironclad, +1/level |
| `regen` (HP per minute) | 0 | `player_upkeep` | Moon Cheese |
| `shield` | 0 | `apply_player_hits`, shield regen (35%/s after 5 s) | nothing |
| `armor` | 0 | `effective_armor_fraction` a/(a+100) | Duct Tape |
| `evasion` | 0 | Dodge chance e/(e+100) | Slippery Visor |
| `lifesteal` | 0 | Chance per hit to heal 1 HP | Vampire Visor |
| `thorns` | 0 | Flat damage back to the attacker of each hit that names one (contact, Burrower eruption, everything a boss lands; not shots, telegraphs or worm segments) | Thorn Plating |
| `damage` (multiplier) | 1.0 | Weapon damage | Damage tome, Protein Paste, Buzz, Gristle |
| `crit_chance` | 0.05 | Crit rolls (overcrit above 1.0) | Precision tome, Laser Sight, Reticle, B0-NK per level |
| `crit_damage` | 2.0 | Crit multiplier | Heavy Payload |
| `attack_speed` | 1.0 | Cooldown drain rate | Cooldown tome, Overclocked CPU, Valentina |
| `projectiles: i32` | 0 | Extra projectiles per volley | Splitter Chip |
| `proj_speed` | 1.0 | Projectile speed | Caffeine IV |
| `size` | 1.0 | Weapon reach/area | Fish Bowl Helmet, Aurora |
| `duration` | 1.0 | Projectile life, beam ticks | Extra Battery |
| `elite_damage` | 1.0 | Damage vs elites | nothing |
| `knockback` | 1.0 | Knockback strength | nothing |
| `move_speed` | 1.0 | Run speed | Agility tome, Rocket Boots, Nova |
| `extra_jumps: i32` | 0 | Air jumps | Chimp-O |
| `jump_height` | 1.0 | Jump velocity x sqrt | Trampoline Soles |
| `luck` | 0.0 | Rarity rolls, level-up pool | Lucky Meteorite, Cursed Moon Rock, Fortuna, greed |
| `difficulty` | 0.0 | Spawn rate and enemy HP/damage | Cursed tome, Cursed Moon Rock, greed |
| `pickup_range` (multiplier) | 1.0 | Pickup radius | Magnet Boots |
| `xp_gain` (capped at 10) | 1.0 | XP multiplier | XP tome, Star Chart |
| `gold_gain` | 1.0 | Gold pickups (host side only) | Golden tome, Golden Antenna, Doug |
| `silver_gain` | 1.0 | Silver pickups and payout | nothing |
| `chest_discount` (capped at 0.6) | 0.0 | Chest and shop prices | Space Credit Card |

---

## 9. Local message types

These are Bevy 0.18 `Message`s (the 0.18 rename of buffered events: `#[derive(Message)]`, `MessageWriter`, `MessageReader`, `add_message`). None of them crosses the network. Wire messages are in section 14.

| Message | Fields | Writers | Readers | Registered |
|---|---|---|---|---|
| `EventFxMsg` | `fx: EventFx` (a star sent down, somebody thrown by a devil), `from_wire` | `events::stars`, `events::devils`; `receive_hazards` | the same, and `stream_hazards` | `EventsPlugin` |
| `HitMsg` | `source: Option<Entity>` (the shooter; `None` = world, e.g. comet), `target: Entity`, `amount: f32` (final), `crit: bool`, `knock: Vec3` | `weapon_fire` (melee, aura, chain), `projectile_move` and `explode`, `drone_update`, `beam_update`, `comet_system`, `apply_player_hits` (thorns) | `apply_hits` | `src/messages.rs:7-17`; `src/main.rs:113` |
| `PlayerHitMsg` | `victim: Entity` (mandatory), `amount` (pre-mitigation), `from: Vec3`, `attacker: Option<Entity>`, `who: Option<met::Who>` (whose it is, where the attacker cannot say) | `bosses::arena`, `burrower_emerge`, `enemy_contact`, `enemy_projectiles`, `telegraphs` | `apply_player_hits` | `src/messages.rs:20-29`; `:114` |
| `KillMsg` | `pos`, `dir`, `kind: Option<EnemyKind>`, `boss: Option<BossKind>` (`who()` is either of them), `elite` (also true for minibosses), `xp`, `is_boss` (stage boss), `is_pot`, `by` | `apply_hits` | `kill_drops`, `met::count` | `src/messages.rs:32-41`; `:115` |
| `NumberMsg` | `pos`, `amount`, `kind: NumKind` (Hit, Crit, Heal, Dodge) | `apply_hits`, `apply_player_hits` (Dodge), `collect` (Heal) | `claim_numbers` | `src/messages.rs:43-57`; `:116` |
| `BannerMsg(String)` | Banner text | `run_clock`, `stage_transition`, `client_stage_transition`, `debug_spawn_boss`, whatever is said to `Everybody` (a boss's next fight has its name there; the boss himself is announced by his own plate, `hud::update_boss_bar`), `collect` (powerups), `charge_shrines`, `interact_system`, `comet_system`, `choice_input` (evolution) | `update_banners` | `src/messages.rs:60-61`; `:117` |
| `SfxMsg(Sfx)` | One of 80 sounds, his own or the page's: in the middle of his head | About 20 systems | `play_sfx` | `src/messages.rs`; section 17.3 |
| `SfxAt` | The same, somewhere: `at`, how loud, and `by` (whose doing it is, if anybody's) | Weapons, bosses, gimmicks | `foley::play_placed` | `src/messages.rs`; section 17.3 |
| `net::GrantOut` | `Xp(f32)` shared grant, or `Loot(PlayerId, PickupKind)` for a remote collector | `pickup_update` | `relay_grants` (host) | `src/net.rs:189-195`; `:369` |
| `AppExit` (Bevy) | | `main_menu_input` (QUIT) | Bevy | Bevy |

**Rules.** Messages are double-buffered, so a reader must tolerate entities that were despawned between write and read (`apply_player_hits` uses `get_mut(...)` with `continue`, `src/combat.rs:985-988`). On a client the damage messages are still written by the ungated local systems but never read, because `apply_hits` and `apply_player_hits` are host-only; that is intentional and cheap. The headless app registers the same messages (`src/headless.rs:238-244`).

---

## 10. Math and world model

### 10.1 Coordinates

- The planet is centred at the world origin. A surface position is a **unit direction** `dir` from the core plus a **height** above the terrain under it. Local "up" is `dir`.
- The world position of the ground under `dir` is `CurrentPlanet::surface_point(dir) = dir * surface(dir)` (`src/planet.rs:82-88`), where `surface(dir)` is the analytic terrain radius (10.4).
- The astronaut's root transform sits at `surface_point(dir) + dir * (height + PLAYER_HEIGHT * 0.5)` (`src/player.rs:583-587`). Enemies sit at `surface_point(dir) + dir * (hover + bob + 0.6 * scale)` (`src/enemies.rs:1162`).
- Everything moves by rotating its direction around the core. Nothing uses a physics engine.

| Planet | Nominal radius `R` | Circumference |
|---|---|---|
| Moon | 140 m | 880 m |
| Mars | 160 m | 1005 m |
| Dark Moon | 105 m | 660 m |

### 10.2 Frames

| Function | Definition | Where |
|---|---|---|
| `tangent_frame(up) -> (t, b)` | `helper = Y` unless `abs(up.y) >= 0.99`, then `X`; `t = normalize(helper × up)`; `b = up × t`. Stable everywhere but switches basis near the poles, so never store a frame across frames; recompute it or send the anchor it came from | `src/sphere.rs:114-119` |
| `frame_quat(up, forward) -> Quat` | Projects `forward` onto the tangent plane (fallback `t`), `right = fwd × up`, rotation with columns `(right, up, -fwd)`: local +Y becomes `up`, local -Z becomes `forward` | `src/sphere.rs:122-126` |

### 10.3 Motion on the sphere

| Function | Definition | Where |
|---|---|---|
| `advance(dir, vel, r, dt) -> (dir', vel')` | Projects `vel` onto the tangent plane (`v_t`); if it moves at all, rotates `dir` about `dir × v̂_t` by `len(v_t)·dt / r`, then re-projects `v_t` onto the new tangent plane and rescales it to the old speed. This is a first-order **parallel transport** of the velocity: speed is conserved exactly and the heading follows the great circle. `r` is the local radius, `surface(dir) + height` | `src/sphere.rs:141-151` |
| `step_toward(dir, target, angle)` | Slerps along the great circle by `min(angle / full, 1)`. Returns `dir` unchanged when `full < 1e-5` or when nearly antipodal (`full > π - 1e-4`), so callers must snap on large jumps (`src/remote.rs:137`, `src/netenemy.rs:1246`) | `src/sphere.rs:130-137` |
| `arc_dist(a, b, r)` | `angle_between(a, b) · r`: the great-circle distance. Use it for "who is nearest" | `src/sphere.rs:154-156` |
| `offset_dir(dir, heading, arc, r)` | Rotates `dir` about `dir × heading` by `arc / r`: the point `arc` metres away along `heading`. Exact inverse of the crowd-lane encoding (14.8) | `src/sphere.rs:159-165` |
| `fib_sphere(n)` | Fibonacci lattice: `y = 1 - 2(i + 0.5)/n`, azimuth `i · π(3 - √5)`; near-even points, used for rock placement | `src/sphere.rs:168-176` |
| `random_dir(rng)` | Rejection-samples the unit ball and normalizes (consumes a variable number of draws) | `src/planet.rs:505-517` |
| `hash_dir(seed, i)` | Integer xorshift-multiply hash to a unit vector; deterministic without an RNG (crater centres) | `src/sphere.rs:59-68` |

**Camera and input frames are parallel-transported too.** `CamRig.forward` is a persistent world vector. Each frame both `gather_local_input` and `camera_rig` project it onto the current tangent plane (`fwd = forward - up·(forward·up)`, fallback to `tangent_frame`), so a fixed aim stays fixed while walking and nothing flips at the poles (`src/player.rs:388-394,772-789`). Mouse X yaws `fwd` about `up` by `-dx · CAM_SENS · sensitivity`; mouse Y changes `pitch`, clamped to 0.12-1.25 rad.

### 10.4 The analytic terrain

(Sections 10.4 to 10.6 describe the worlds as rebuilt in Act I, lane I-A, not `99d012f`.)

One function describes the ground; the drawn mesh, the player's ground contact, and every placement sample it, and so does every enemy every frame. `relief::Relief::elevation(dir)` is metres over the datum and `Terrain::surface(dir, R)` the radius, a pure function of the direction made of:

- **rolling ground**, a handful of sines, and a few ridged ranges whose crests carry the Grind-Lines (which keep a height of their own, `techs::Spine::height`: what a 10 m wheel would do rolling along the crest, so straight over a crack and down into a valley);
- **marks**: shapes laid out by hand per world (`Bowl`, `Basin`, `Dimple`, `Mound`, `Mesa`, `Eye`, and trenches built of `Leg`s), each with a hard edge to its reach. A bucket grid laid round the sphere means a point only looks at the two or three that can touch it;
- on the Dark Moon, **plates**: slabs of crust with a tilt each, and a cracked seam where two meet.

The crash site (`Vec3::Y`) is always calm. Nothing people run on is steeper than about 50 degrees. The marks are constants of the world, **not** of the run seed. `slope(dir, R)` is the gradient the slide and the slopes in `player` use; `ridge` / `ridge_spines` trace the crests the Grind-Lines are laid along; `in_crater` and `relief.face` (which way the world's face looks) are for whoever places or photographs things.

| Planet | Radius | What it is to run on |
|---|---|---|
| Moon | 64 m | Three big bowls to surf, with a lip that throws you, ten medium ones, a half-pipe, dimples, long hills |
| Mars | 76 m | Ten stepped mesas, each with a ramp up one side and an edge to leave it by, and four canyons to run through |
| Dark Moon | 54 m | Tilted plates with a crack between any two, and ten almond craters with a mound for a pupil |

### 10.5 The drawn ground and the sky

`ground.rs` (windowed only) draws that function as eighty patches, cut finer where the ground bends, painted per pixel by `ground.wgsl` in the four tones of `PlanetKind::ground_paint`. Collision stays analytic; the skin is drawn to within three centimetres of it (`MISS`). All three worlds' ground is made on a side thread at startup and kept. Patches (and everything else with a `Regional`) are hidden while they are behind the horizon; a plain ball on render layer `ground::SHADE_LAYER`, which only the sun looks at, keeps the night side dark in their place.

What a lamp shows is the ground, so on the Dark Moon its light is painted into it and not laid over it: `scenery::furnish` tells the ground where the stage's lamps are (`ground::Lamps`), a small cube map says how far inside the light of one each spot is, and `ground.wgsl` cuts that into two flat steps. The seams of the crust are exact as well: a map says which four plates are nearest (`bake::crust`) and the shader works out the distance itself.

`sky.rs` paints everything past the horizon on a dome round the camera (`PlanetKind::paint`): nebula, stars, sun, the Moon's Earth, Mars's moons, the Dark Moon's eyes, and the air, by how close each ray passes to the planet.

### 10.6 Props and prop colliders

`scenery/plan.rs` decides where everything stands, on every machine and in the headless tests: landmarks by hand, the rest strewn from the stage seed, keeping clear (in this order) the drop zone, the rails, the play spaces and a lane of `SCENERY_LANE` metres between any two solid things. Each kind of thing (`What`) has its solid parts in `What::posts`; they become `PropCollider { dir, radius, height }`s, vertical cylinders on the surface. `scenery.rs` (windowed only) models the plan and bakes it into 72 regions, one mesh each for what is solid and for what lies flat.

Nothing tall may stand in front of the lens (`scenery::make_way`, after the camera). Whatever hides the hero has a cone cut out of it at once, from the eye to him. Whatever goes on taking a fifth of the picture, or a third of him, for 0.3 s ducks whole to a stump of 0.32 m, four things at most, and gets up again when the view is clear. It is only drawn that way: the collider stays. Every corner of a region's mesh carries the number of its thing and its height over the foot in UV 0, so ducking costs no entity and no draw.

`PropColliders::resolve`: for each collider the astronaut is not above (`height <= c.height`), if the great-circle distance from its centre (computed with the **nominal** radius) is below `c.radius + PLAYER_RADIUS`, the direction is pushed out along the great circle to exactly that distance. `player_physics` then removes the velocity component pointing into the prop, so the player slides along it. **Only the player collides with props.** Enemies, projectiles and pickups ignore them; interactables are placed clear of them.

### 10.7 The kinematic controller

`player_input` (`src/player.rs:418-520`), for every `Player` with an `InputIntent`:

| Step | Rule |
|---|---|
| Speed multiplier | `m = stats.move_speed × 1.5 if Speed powerup` (`src/run.rs:331-337`) |
| Max speed | `8.5·m`, ×1.65 while sliding |
| Acceleration | With input: `vel_t += wish · 55 · control · dt`, `control = 1` grounded or `0.35` airborne |
| Friction | No input, grounded, not sliding, and more than 0.16 s since landing: speed drops by `38·dt` |
| Speed cap | Grounded, not sliding, past the bunny-hop window: `max speed`. Otherwise (airborne, sliding, or within 0.16 s of landing): the hard cap `8.5·m·2.1` |
| Jump | On `intent.jump`, if grounded (or within coyote time) or `jumps_used < 1 + extra_jumps`: `vel_r = 8·√jump_height`. A ground jump within 0.16 s of landing while faster than `1.05×` run speed is a **bunny-hop** (SFX and particles) and keeps the speed |
| Slide | On `intent.slide` when grounded and `slide_cd <= 0`: `slide_timer = 0.85`, `slide_cd = 1.1`, velocity set to `max(max speed, current speed, 8.5·m·1.65)` along `wish` (or `facing`); Yuki's frenzy starts |
| Facing | `wish` if any, else the velocity direction when faster than 0.5 m/s |

`player_physics` (`src/player.rs:523-589`) then ticks timers, sets `fast_move` (> 1.08× run speed), applies gravity `22 m/s²` to `vel_r`, moves with `advance` at radius `surface(dir) + height`, integrates `height += vel_r·dt`, resolves props, and on `height <= 0` lands (squash scaled by impact speed, `jumps_used = 0`). Height is measured from the terrain under the current direction, so walking over hills needs no slope code. Both W+Space hopping and sliding reach the 2.1× cap.

### 10.8 The spatial hash

`SpatialHash` (`src/enemies.rs:180-205`) buckets every `Enemy` (pots, bosses and client proxies included) into **world-space 3D cells** of `ENEMY_SEPARATION_CELL = 2.2 m`, keyed by `floor(pos / 2.2)`. It is rebuilt each frame by `rebuild_hash` (D1). `near(pos, radius)` walks the full cube of `(2⌈radius/2.2⌉ + 1)³` cells and returns every entry in them, with no distance filter; callers check distances (all except the comet cash-out and the homing target pick, see 11.14 and 11.8). Cost per query: 27 cells for separation (radius 2.2), 3375 for comet tail and homing (radius 14), 9261 for the comet cash-out (radius 22).

### 10.9 Enemy steering

`enemy_move` (`src/enemies.rs:1019-1121`): each enemy picks the nearest living astronaut by arc distance, steps toward it along the great circle by `speed·(1 - slow)·dt / surface(dir)` radians, or, for ranged kinds (`standoff > 0`) inside their standoff arc, backs off below 65% of it and circle-strafes otherwise. It is then pushed apart from up to 6 neighbours closer than `0.9·scale + 0.6 m` (`push · 0.35 · dt`), knocked back by its decaying `knock` impulse via `advance`, and animated by `animate_crowd` (16.7). Pots (`Without<Pot>`) and buried burrowers (`Without<Buried>`) are excluded.

---

## 11. Gameplay rules as implemented

This section states the rules exactly as the code applies them. Design intent lives in `GDD.md`; where the two differ, this is what ships.

### 11.1 Stage clock and marks

| Rule | Value | Where |
|---|---|---|
| Length of a world (counting down) | Moon 600 s, Mars 540, Pebble 360, Brrrr-9 480, Dark Moon 540; none at Home and in the camp | `content/journey.rs` |
| Minibosses | When 70 % and 20 % of the clock are left, the world's own two (`Fight::minis`) | `journey::marks`; `src/director.rs` |
| Stage boss | When 15 % of the clock is left, or as soon as somebody has rung: `Fight::boss` | `journey::marks`; `door::rules` |
| Spawn anchor for bosses | The normalized centroid of all astronaut directions (downed ones included) | `src/director.rs:63-72` |
| Boss placement | `BOSS_ARRIVES_M` 30 m of arc from the anchor (the Cosmonaut a third further: he is on his way somewhere), within `BOSS_ARRIVES_WITHIN` 0.7 rad of the way the squad is looking, so that somebody sees it come | `bosses::spawn_boss` |
| The door | Stands on the far side of the world from the first second (`door::stands`), the same spot on every machine; open once `boss_dead`, news "THE DOOR IS OPEN. GO NOW, OR STAY FOR MORE." (`director::TELEPORTER_BANNER`) | `src/door.rs` |
| Rung early | Every full minute left on the clock when he falls is 60 gold, and every two of them are one more card in his chest | `door::pay_out`; `GOLD_A_MINUTE` |
| Clock at 0 | THE STATIC starts (below) | `src/director.rs:105-114` |
| `elapsed` starts again on each world | The minutes before it count on, `deep` of the row on top (`run::scaling::the_road` proves that no door is a cliff) | `src/run/scaling.rs` |

### 11.2 THE STATIC

When the timer reaches 0, `static_active` becomes true and `run_clock` thereafter only advances `static_timer`, `elapsed` and `total_elapsed` and returns early (`src/director.rs:55-59`). Consequences: no further marks, and a boss who falls during the Static opens the door all the same. The spawner emits only `Ghost` enemies at `10 + 0.15·static_timer` per second (times party scale); ghosts give no XP and drop 1 silver half the time (`src/pickups.rs:329-333`). The music detunes (section 17). `counters.static_secs_best` banks the longest single Static stretch of the run, on any stage (`RunState::static_secs_peak`, P30; it used to bank the last stage only).

### 11.3 The spawn director

`director_spawn` (`src/enemies.rs:539-626`), host/solo only:

```
anchors  = directions of every astronaut (downed ones included)
P        = [1.0, 1.75, 2.4, 3.0][clamp(players, 1, 4) - 1]                party scale
rate     = (1 + 2.1 · elapsed/60) · (1 + difficulty) · P                  normal
         = (10 + 0.15 · static_timer) · P                                 during THE STATIC
spawn_bank += rate · dt ; every 0.25 s spawn floor(spawn_bank), limited to room = floor(1200·P) - live Enemy count
```

- **Superseded by P01/P30** (the formulas above are the pre-P01 ones; `run::scaling` holds the §3 model): the cap counts the crowd only (no pots, no bosses). At the cap the overflow valve (GDD §9) dissolves crowd enemies more than `STATIC_RECYCLE_ARC` from every astronaut into The Static, farthest first, and spawns the budget over the players' horizon; what still does not fit is banked per stage in `Director::static_backlog` and drains as extra ghosts once The Static rises. `--overflow` stages it headlessly.
- Each spawn round-robins over the anchors, picks a heading (`enemies::from_where`: any side if he stands, and the faster he goes the more of them from ahead, `SPAWN_LEAN`), and places the enemy 42-58 m of arc out (over the horizon). Burrowers instead appear 9-16 m away.
- **The reception** (`enemies::receive`, once per stage, on its first live frame): `RECEPTION_PARTY` of the world's own kinds stand in a crescent 9.5-12.5 m in front of the camera and stare for a breath, and `RECEPTION_WALKERS` more are already 18-42 m out on every side. They cost the spawn bank nothing and bite at `RECEPTION_BITE`. Staged headless tests and film scenes switch it off (`headless::staged`, `film::clear_the_set`).
- The kind is uniform over `EnemyKind::mix(..)` (`src/content/enemies.rs`). Since P30 its clock is `run::scaling::mix_secs` (the 10:00 countdown position plus 60 s per chain depth), not the per-stage `elapsed`, so a chained world no longer restarts at Shamblers:

| `elapsed` (s) | Mix |
|---|---|
| 0-89 | Shambler |
| 90-179 | + Sprinter |
| 180-269 | + Spitter |
| 270-359 | + Bruiser |
| 360-449 | + UFO, Beamer |
| 450-539 | + Burrower |
| 540+ | + Lobber |

- **Who comes to which world** is `content::enemies::spawn_table` now: a row a kind, with the second of the mix clock it joins at, its weight and how many of it may be about at once. Four of the seven neighbours have rows there. One that is worth several bodies is paid for (`neighbours::costs`: a whole doll seven spawns, because it is seven bodies before it is over, a vacuum three, a node two), and whoever climbs out beside a Chorus Node was paid for as well (`Director::spawn_bank`), so the horde stays as big as the curve says. Whether it does is what `--balance` prints: `kills/s`, `lives/min` (what the blows that landed would have cost a bot that cannot die) and `to`, whose blows they were. (Lives have the luck of his cards in them: who finds health early loses fewer of them to the same blows. Times the health he has just then they are damage, and that is what two builds are compared by, with two dozen runs of each: one run is very unlike the next.)
- **After dark** (`neighbours::night::shift`, host): the gnomes, the librarian and the piñata keep to no table. Gnomes come one every 14 to 22 s to an astronaut who stands in the dark, from 4:00 on the mix clock (half that on the Dark Moon), one at a time at first and one more for every half minute of dark, five at the most; the librarian 14 s into THE STATIC, or on the Dark Moon from 3:00 on, one every minute or so; the piñata once or twice a night. They cost the bank nothing and roll dice of their own.
- **What has a hold on everybody has one on these seven, too** (`neighbours::look`). An eclipse, a whiteout, the Cosmonaut's screen and a telephone that somebody has picked up all hold the crowd with `Stunned`: a wisp hangs there and looks (`wisp::GAPES`; it sees no stars), a vacuum's breath is over, the piñata's twelve seconds stand still, and a gnome or a node does not so much as turn its head: `remember` keeps what `horde::act` told their bodies and `stay_put` puts it back after `events::gaze::everybody_looks`. A dust devil may have any of them but those two (`gnome::too_heavy`). Whoever is in one is lifted from where he stands (`afloat`, every frame, as `enemy_move` does for the crowd) and is posed by nobody until he is down (`devils::Aloft`, and `devils::Lifted` on a joiner's machine). In the Cosmonaut's silence their rules, their draught, what is painted for them and the motor stop (`bosses::loud`); only `pose` goes on, because a joiner's horde is stood up anew every frame.
- Elites: from `elapsed > 150` each spawn has a 1.2% chance, and a guaranteed elite whenever `elite_timer` (45 s, then every 40 s) expires (`src/enemies.rs:612-616`).
- All spawn-side randomness here comes from `GameRng` (section 12).

Solo at difficulty 0 this is about 10 spawns/s at 4.5 minutes and 22/s at the end of a 10-minute stage, roughly 6,900 per stage; in practice the cap is reached mid-stage. This is 15 times steeper than the GDD's `1 + 0.14t` (`GDD.md:263`); whether to keep it is a design decision.

### 11.4 Enemy scaling and elites

| Rule | Formula | Where |
|---|---|---|
| HP multiplier | `(1 + 0.22·t·max(√t, 1)·0.5 + 0.35·t) · (1 + difficulty)`, `t = elapsed/60` | `src/content/enemies.rs:238-243` |
| Damage multiplier | `(1 + 0.12·t) · (1 + 0.5·difficulty)` | same |
| Per-enemy variation | Scale ×0.92-1.1, speed ×0.9-1.15 | `src/enemies.rs:495,504` |
| Elite | HP ×8, damage ×1.8, scale ×1.65, XP ×8; keeps its own colours and wears an `EdgeLight` (16.7) | `src/content/enemies.rs:229-235`; `src/enemies.rs:495-506` |
| Party difficulty | `max` over every player's `stats.difficulty` (one Cursed build raises it for all) | `src/player.rs:851-852` |

Party size scales the spawn count (`PARTY_SPAWN_SCALE`), the crowd's HP a little (`PARTY_HP_SCALE`: 1, 1.1, 1.2, 1.3) and a boss's a good deal (`PARTY_BOSS_HP_SCALE`: 1, 1.65, 2.25, 2.85).

### 11.5 Enemy attacks

| Attacker | Behaviour | Numbers | Where |
|---|---|---|---|
| Any mover | Contact hit on the nearest astronaut inside reach | Reach `0.55·scale + 0.45 + 0.25 m`; one hit per 0.5 s per enemy | `src/enemies.rs:1237-1271` |
| Spitter | Shot when the nearest astronaut is within range | Range 20 m, cooldown 2.8 s (first 1-3 s), speed 11 m/s, life 4 s, hover 1 m | `src/enemies.rs:1274-1323` |
| UFO | Same component, faster shots | Range 15 m, cooldown 2.2 s, speed 16 m/s | same |
| Beamer | Paints an aim line at a **latched** target for 1.1 s, tracking until the last 0.25 s, then fires a railbolt | Trigger within 26 m, cooldown 4 s (first 2-4 s), bolt 40 m/s, life 1.4 s | `src/enemies.rs:1327-1443` |
| Lobber | Mortar at the target's position: a disc telegraph plus an arcing shell | Range 24 m, cooldown 4.5 s (first 2.5-5 s), flight 1.6 s, radius 3.2 m, shell peak 9 m | `src/enemies.rs:1446-1496,1499-1520` |
| Burrower | Spawns buried near the player, rumbles for 1.3 s, erupts | Eruption hits within 2.6 m | `src/enemies.rs:1196-1234` |
| Enemy projectile | Travels over the sphere; the first astronaut within √1.1 m takes it | | `src/enemies.rs:1522-1558` |
| Telegraph | Grows over its timer, then detonates | Ring: hits `0.35·r < d < r + 1`; disc: `d < r + 0.6` | `src/enemies.rs:1608-1647` |
| Splitshroom | Comes open when it dies: two at 42% of its health, and four at 18% out of those; they are in the air for 0.55 s and bite nobody before they have landed for 0.3 s | Damage 11 / 7 / 4, speed 2.5 / 3.6 / 6.4 m/s, a whole one is worth 8 xp for 112 health | `src/neighbours/shroom.rs` |
| Chorus Node | Every 4 s somebody comes out of the ground beside it, as long as anybody is within 44 m | Never hits | `node.rs` |
| Orbiter Wisp | Circles at 9 m, backs off at 7.4 m/s, takes aim for 0.7 s once a lap and fires at 13 m/s; driven into a hill or a rock it is dizzy for 1.7 s, and gets away over the top of it. Left alone it goes round the back of a rock on its ring, and over the top of one that has held it up for 1.5 s; three share the ring out within four seconds | | `wisp.rs` |
| Graviton | From 11 m: 0.9 s of filling its lungs, 3 s of breathing in (16 m, 26 degrees to either side, up to 5 m/s for a man, 7.5 for small enemies, 9 for loot); who gets as far as its mouth is bitten once and thrown out again | Holds 60 things and 8 bodies; all of it comes out when it breaks | `vacuum.rs` |
| Tidewalker | Moves at 3.4 m/s while nobody has it in his picture or his lamp on it. From the edge of the picture (9.4 m, 1.2 s) a disc under his boots for 0.9 s, radius 2.1 m; still in it, and still not looking: a shove (9 m/s) and 14 x the damage multiplier, never his last hit point. In daylight 1.4 s to stone (`gnome::Stones`): a prop collider on every machine that stops shots | | `gnome.rs` |
| Static Herald | Points for 1.5 s at the toughest of the crowd within 30 m: he comes at 2.2 times his speed (9.5 m/s at most) for 5 s. Nobody there: somebody climbs out | Within 18 m of her the desk plays everything through a wall (17.2) | `herald.rs` |
| Glowspore Horror | Runs from 20 m on, for 12 s, 7.3 m/s when you are close and slower when you are not; every blow (one in 0.12 s) knocks a sweet out, 18 at most, and 10 more when it breaks | Never hits | `pinata.rs` |
| Dust storm | Spitters, UFOs, Beamers and Lobbers do nothing while the local player is inside a storm (Beamers also drop their aim lines) | | `src/enemies.rs:1284,1342-1350,1456` |

### 11.6 Bosses

Three stage bosses with three different fights each (the Cosmonaut's fourth is not one), and two mini-bosses for every
world. What each of them is about is `docs/ACT_TWO.md` §3 and §4; the numbers are the tables at the top of each file in
`src/bosses/`.

| Boss | HP | Speed | Contact dmg | Scale | Role | File |
|---|---|---|---|---|---|---|
| Craterpillar Jr | 1100 | 3.4 | 16 | 2.6 | Moon, 7:00 | `small` |
| Rover Gone Wrong | 3000 | 5.2 | 20 | 2.2 | Moon, 2:00 | `small` |
| THE CRATERPILLAR | 9200 | 3.0 | 26 | 4.6 | Moon, stage boss: the chase, the bloom, the choir | `worm` |
| THE WELCOME COMMITTEE | 1250 | 2.4 | 18 | 2.6 | Mars, 7:00 | `welcome` |
| PROSPECTOR-9 | 1300 | 3.0 | 20 | 2.4 | Mars, 2:00 | `prospector` |
| JUDGE ANUBOT | 13000 | 3.6 | 32 | 4.2 | Mars, stage boss: the verdict, the court, the sentence | `judge` |
| THE PARTY LINE | 1600 | stands | 17 | 2.5 | Dark Moon, 7:00 | `party_line` |
| THE BALLERINA | 1250 | 6.0 | 20 | 2.6 | Dark Moon, 2:00 | `ballerina` |
| THE HOLLOW COSMONAUT | 8400 | walks | 30 | 3.4 | Dark Moon, stage boss: the long walk, nobody there, the fall, the answer | `cosmonaut` |

(`BossKind::def` in `src/content/enemies.rs`; `stage_boss(world)` and `minibosses(world)` say who belongs where.) At spawn:
HP ×`(1 + difficulty)` and a squad's share (`PARTY_BOSS_HP_SCALE`), contact damage ×`(1 + 0.5·difficulty)`, XP 50.

**One machine for all of them** (`src/bosses.rs`). A boss is a table of `Phase { name, until, enter, moves, round }`; a phase is a
list of `Move { does, warn, strike, rest }`, gone round in order; and where one of them is in that is its `Fight`. Every fight
opens with `enter` seconds (never less than a second and a half) in which nothing hurts it. Its health runs down to the phase's
`until` and no further, so nobody misses a fight; the bar has a mark at each of those lines. Fight by fight everything goes
`BOSS_ANGRIER` 1.15 harder.

| Piece | What it is |
|---|---|
| `threat::Threat` | A shape on the ground (`Disc`, with or without a hole; `Stripe`; `Wedge`; `Wave`; `Outside`; `Light`; `Flood`), how long until it is there, whether it lands once or burns while it is on, how high it reaches, what it is worth of the boss's damage, whether it throws. **The same definition is painted (`paint`, through `src/peril.rs`), dealt (`arena::land`) and dodged by the staged bot (`probe`)**, so what is painted is what hurts |
| `threats(kind, fight, ...)` | What of that there is at a given moment of a fight: a pure function, so a joiner's machine and the bot's look into the future ask the same one |
| `arena::run_fights` | HOST: whose turn it is, where it is meant for, whom it lands on: every astronaut, **and the horde** (its small fry is gone at one blow, an elite loses a fifth), by the same shapes |
| `Guard` | What gets through to it: nothing while it changes, 2.2 times as much while the worm is stuck with its back out of the ground, only from inside the light of his screen for the Cosmonaut |
| `Part` | What stands somewhere of its own: the worm's beads (`Body`: a blow at one is a blow at the head, and a wave that finds all twelve is one blow), the helmets of the choir (each with health of its own), the Prospector's shafts |
| `track`, `facing`, `rig` | Where its feet are, which way it leans, and for those that are put together out of pieces where each piece is: off the same `Fight`, on every machine |
| `Began` | The message that a step has begun: the voice (`src/voice.rs`), the camera's tilt, the log |

**What is shade** (`threat::Ground::shade`). The Judge's light stands in his lens, 4.4 m up. Whoever's chest (0.9 m over his
boots) cannot be seen from there is in the shade: either the ground is in the way, or a rock of at least 1.1 m. The beam is
painted a hand's breadth at a time by asking the same question, so the picture has a dark place in it exactly where the light
does not reach. In the third fight the only shade is his own: a strip 4.8 m wide and 15 m long straight behind him, away from
whichever pillar is burning.

**What takes hold of a body** does so on the host to all of them and on a joiner's machine to his own, from the same fight and by
the same function: `cosmonaut::fall` (on the fourth beat whoever has his feet on the ground slides toward him, up to 15 m/s for
0.62 s) and `prospector::ride` (into the great shaft and out on the other side of the planet, with a cut to black in between). A
blow that throws somebody goes through `coop::CoopFx::Shove`. The horde slides with them, and every one of it his hands close on
then takes 0.2 % of his health with it, 2 % a beat at the most (`cosmonaut::comes_down_on_him`). Every time he stops
and nobody answers it costs him 0.07 % for every second since he came (`TIRES`), so that nobody is stuck for long with a poor hand.

**Where the horde stands still** (`cosmonaut::spell`): in the light of the Cosmonaut's screen, and within ten metres of the Party
Line for as long as somebody has its receiver in his hand. Whoever of them gets in there stops and stares (`Watches`, and `Stunned` for
whatever attacks): he hurts nobody, and nothing aims at him. From in there, and from all round the Cosmonaut in the third fight,
weapons go for the boss before anybody nearer (`Limelight`, asked by `combat::weapon_fire`).

**The answer.** `Boss::is_done()`: he is there, and there is no fight in him. `Hush` stops the horde, the weapons, the stage clock,
the storms and the night on every machine for as long as he sits there (`bosses::loud` is the run condition; whatever simulates
something new has to ask it; so does whatever would turn a page over the picture: a level, a shrine, a chest). Whatever was in the air
as it began is taken out of it, theirs and ours: a beam would hang across the picture for as long as he waits (`cosmonaut::hush`; a new
kind of shot belongs on its lists). What a man wears goes where he goes, and must not ask. No warning is painted, for nothing is
coming, and The Crawl sinks back into the ground. The HUD goes past on both sides, as it does at the end of a run, only the key is left, and the radio strip is dark until he has
been answered (`cosmonaut::helmet_off`). Milo turns to him if nobody sends him anywhere (`cosmonaut::he_looks`).

Whoever stands where he is going to sit, on one of the astronauts, or between him and one of them, steps back while he turns round
(`cosmonaut::make_way`). A small boss who is still about comes down from wherever he is, does the same, and looks at him
(`arena::stand_by`); `--also NAME` puts one beside whoever `--boss` asked for. The neighbours who walk by rules of their own do not
ask `loud`: they are held (`spellbound`, `neighbours_wait`). A mate who is down is not lost meanwhile, and can be helped up. The test
holds all of them to it (`probe::stood`): nobody goes anywhere but out of the way, nobody turns up, nobody is hurt. A hand on him is
`interact::Thing` 33, on the Party Line 32; both go up the wire as any other `UseMsg`, and the host counts the first. `boss_dead` is
set when he has gone.

| Rule | Value | Where |
|---|---|---|
| Death of a stage boss | Sets `boss_dead`, shake, hitstop, 14 gold piles; its body goes up into the ring | `src/combat.rs`; `src/pickups.rs`; `src/orbit.rs` |
| Reinforcements | A ring of them as a fight begins, where the table says so (`arena::reinforce`), from the mix of that minute | `src/bosses/arena.rs` |
| Knockback on bosses | ×0.05 | `src/combat.rs` |
| The tests | `bosses::self_check` (headless RULES: nothing comes down that was not on the ground for half a second first, every table can be played, every phase ends where the next begins); `--boss NAME [--phase N]` | `src/bosses.rs`, `src/bosses/probe.rs` |

### 11.7 Damage to astronauts

`apply_player_hits` (`src/combat.rs:973-1024`), in order:

1. Skip if the victim has i-frames or HP ≤ 0.
2. Evasion: dodge with probability `evasion/(evasion + 100)`; shows DODGE.
3. Armor: `amount × (1 - a/(a + 100))`; Old Ironclad doubles `a` below 30% HP.
4. Shield absorbs first; `shield_cd = 5 s` on every hit.
5. HP loss; i-frames 0.4 s; local shake and hurt SFX.
6. Thorns: `stats.thorns` flat damage back to `attacker` if the hit named one.
7. HP ≤ 0: `dead = true`. The run ends when every astronaut is down (`downed_watch`). There is no revive.

Upkeep (`player_upkeep`, `src/player.rs:842-875`): regen `stats.regen / 60` HP per second while alive; shield refills at 35% of max per second once `shield_cd` reaches 0; powerup timers count down.

### 11.8 Weapons

`weapon_fire` (`src/combat.rs:212-577`) runs per living astronaut, per weapon:

| Quantity | Formula |
|---|---|
| Damage | `def.damage × (1 + 0.24·(level-1)) × damage_mult()` |
| Projectile count | `max(def.projectiles + extra(level) + stats.projectiles, 1)`, `extra` = 0 at levels 1-2, 1 at 3-4, 2 at 5-6, 3 at 7 |
| Size | `(1 + 0.06·(level-1)) × stats.size` |
| Cooldown | `cd -= dt × attack_speed()`; fires at `cd <= 0`, then `cd = def.cooldown` |
| Target | Nearest non-pot, non-buried enemy within 40 m (straight-line); with none, the astronaut's facing |

(`src/content/weapons.rs:494-505`.) Behaviours:

| Behaviour | Rule |
|---|---|
| `MeleeArc{arc_deg, range}` | Hits every enemy within `range·size` whose tangent direction is inside the arc (360 = all around). Knockback `9 × knockback`. Sweep visual. Once its cooldown is over it waits for somebody inside the range and then strikes at once; the other behaviours fire on the beat |
| `Shot{speed, pierce, spread_deg}` | `count` projectiles spread evenly over `spread_deg` (a single one jitters ±0.04 rad); life `2.2 × duration` |
| `Seek{speed, pierce}` | Homing: turns at rate 10 toward the nearest non-pot enemy returned by `hash.near(pos, 14)` (the cells around 14 m, with no radius check, so the pick can lie a little past 14 m); life `2.6 × duration` (`src/combat.rs:607-626`) |
| `Boomerang{speed, range}` | Pierce 999; flies out for `range/speed` s, then steers home and despawns within 1.2 m of its owner |
| `Beam{range, width}` | A corridor from the owner toward the target for `5 × duration + 1` ticks of 0.12 s |
| `Orbit{radius, deg_per_sec}` | `count` drones orbit the owner at `radius × size`; each hits what it touches, then rests 0.3 s |
| `Chain{jumps, range, link_range}` | Zaps the nearest enemy within `range`, then `jumps + count - 1` more links within `link_range` |
| `Rocket{speed, aoe}` | Spread ±0.6 rad, homing (rate 6), explodes on contact or expiry (life `4 × duration`) for `aoe × size` |
| `Aura{radius, slow}` | Every cooldown, hits every enemy within `radius × aura_scale() × size`. The per-weapon `slow` field is unused |

Projectile hits: reach `0.45·size + 0.55 + 0.5·enemy.scale`; a projectile re-hits the same target only after 0.5 s; pierce decrements per hit; knockback `heading × 4 × knockback` (`src/combat.rs:580-705`). Drones and auras are reconciled each frame per (owner, weapon), so two players with the same orbital weapon keep separate drones.

### 11.9 Damage to enemies

Crits and the elite bonus are applied by the **weapon code when it writes the `HitMsg`** (`weapon_fire` for melee, auras and chains, `projectile_move` and `explode`, `drone_update`, `beam_update`), so `HitMsg.amount` arrives final:

- **Crits** (`roll_crit`, `src/combat.rs:196-208`, called at `src/combat.rs:268,315,454,684,726,770,831`): while `chance > 0`, roll `min(chance, 1)`; each success multiplies by `crit_damage`; `chance -= 1`. So 150% crit chance is one guaranteed crit plus a 50% second one (overcrit). The comet cash-out is a fixed `crit: true` hit, and thorns never crit.
- Elite bonus: `× stats.elite_damage` against elites (always 1.0 today), same call sites.

`apply_hits` (`src/combat.rs:877-970`) then resolves each message:

- A pot breaks on any hit (`KillMsg{is_pot}`).
- Enemies lose HP, flash, take knockback (×0.05 on bosses), and if the shooter owns Cryo Vent or Absolute Zero gain `+0.25` slow (capped 0.65; slow decays 0.35 per second).
- Lifesteal: the shooter heals 1 HP with probability `lifesteal`.
- At HP ≤ 0: `KillMsg` (minibosses count as elite), despawn; a stage boss sets `boss_dead`.

### 11.10 XP and levelling

- `xp_needed(L) = 6 + 3.4·(L-1) + 0.18·(L-1)²` (`src/run.rs:387-390`): 6 at level 1, 9.6 at 2, 51.2 at 10, 135.6 at 20.
- `gain_xp(v)` adds `v × xp_gain` and can cascade several levels (`src/run.rs:348-356`).
- **XP is a shared pool on individual curves**: any collected gem grants its value to every living astronaut, each through its own `xp_gain` and thresholds (`src/pickups.rs:205-221`).
- Each level-up queues a panel on the machine that owns that astronaut (`levelup_trigger`), and `recompute_stats` adds +1 max HP per level.

### 11.11 Level-up cards

`roll_upgrades` (`src/run.rs:510-577`) always returns 4 options:

1. Up to 2 guaranteed **Evolve** cards for weapons at level 7 whose catalyst item is owned (no per-run evolution cap).
2. A pool: each non-max weapon twice (`WeaponUp`); every unlocked base weapon that fits a free slot (4 slots; a weapon and its evolution share a slot) once (`NewWeapon`); each non-banned, non-maxed item 3/2/1/1 times for Common/Rare/Epic/Legendary, each copy kept with probability 0.9 / `0.55 + 0.2L` / `0.3 + 0.25L` / `0.12 + 0.2L` (`L` = luck clamped 0-2).
3. The pool is shuffled; distinct entries fill the 4 slots; any shortfall becomes a 15-44 gold pile.

Panel controls: pick 1-4; on **level-up** panels only (not shrine, Moai or microwave panels, `src/ui/panels.rs:190-214`): **R** refresh (2 charges; Lady Fortuna refreshes free and unlimited), **B** banish (3 charges; the next pick removes that card instead of taking it, and a banished item never rolls again this run; banishing a weapon or gold card only removes it), **S** skip for +10 gold (`src/ui/panels.rs:139-256`). Rarity of a card: Evolve Legendary, NewWeapon Rare, WeaponUp Common (Epic for an evolved weapon), items their own rarity.

### 11.12 Pickups and drops

| Rule | Value | Where |
|---|---|---|
| Pickup radius | `3.2 m × pickup_range`, ×40 with Magnet | `src/run.rs:339-346` |
| Flight | Starts at 6 m/s, accelerates 60 m/s² up to 46.8 m/s, collected within 0.8 m; the target is latched | `src/pickups.rs:157-196` |
| Gold | `round(g × gold_gain)` to the collector; also `run.gold_collected` | `src/pickups.rs:254-261` |
| Silver | `round(s × silver_gain)` into `run.silver_run` | `src/pickups.rs:262-268` |
| Food | Heals 20% of max HP | `src/pickups.rs:269-276` |
| Powerups | 2x DAMAGE 20 s (damage ×2), MEGA MAGNET 12 s (pickup radius ×40), SPEED BOOST 15 s (move ×1.5); re-collecting refreshes | `src/pickups.rs:277-291`; `src/run.rs:292-346` |
| Normal kill | XP gem worth the enemy's `xp`; 7% a 1-3 gold coin; 1.2% food; 0.6% a random powerup | `src/pickups.rs:334-357` |
| Elite kill | XP gem; 4-7 gold piles of 4-9; 35% a random powerup | `src/pickups.rs:338-345` |
| Stage boss kill | Additionally 14 gold piles of 8-19 | `src/pickups.rs:359-364` |
| Pot | 12% silver (1-2), 12% food, otherwise 1-3 gold coins of 2-6 | `src/pickups.rs:308-325` |
| Static ghost kill | 50% one silver instead of an XP gem; the normal gold, food and powerup rolls still apply | `src/pickups.rs:329-357` |
| Gem cap | Every second, if more than 550 XP gems exist, the first `count - 550 + 40` in query order merge into one gem at their centroid | `src/pickups.rs:375-404` |
| Scatter | Each drop lands up to 1.2 m from the kill | `src/pickups.rs:80-85` |

### 11.13 Interactables and the in-run economy

Per stage, from the seeded layout (section 12): `def.pots` pots at least 8 m from the drop point (10% look silver, same loot), 7 chests (≥ 12 m), 2 Shady Guys with 3 pre-rolled items each (≥ 15 m), 2 Greed and 2 Magnet shrines (≥ 15 m), 1 Moai and 1 microwave (≥ 20 m), the cage (Moon only, while `chimp_freed` is false, ≥ 25 m), 5 charge rings (≥ 18 m) (`src/interact.rs:135-296`). Interaction range is 4.5 m (`INTERACT_RANGE + 1.5`, `src/interact.rs:426`).

| Interactable | Effect | Where |
|---|---|---|
| Chest | Costs `round(25 × 1.75^chest_opens × (1 - chest_discount))` gold (stuck at 25 because `chest_opens` never increments). E reveals an item rolled at the player's luck (kept for that chest); TAKE pays and adds it (ignores `max_stacks`); LEAVE keeps the chest | `src/interact.rs:440-442,466-475`; `src/ui/panels.rs:341-361` |
| Shady Guy | Shop of 3 items priced 30/60/120/240 by rarity × `(1 - chest_discount)`; sold items stay sold. Stock and prices are rolled at stage build from the sheet passed to `spawn_interactables`, so stage 1 always uses a fresh level-1 sheet (no Space Credit Card discount, no item luck) and later stages use the local carried sheet | `src/interact.rs:113-121,241-249,476-480`; `src/ui/panels.rs:449-484` |
| Greed Shrine | One use: `greed_stacks += 1` (+12% difficulty, +8% luck via `recompute_stats`) | `src/interact.rs:481-489` |
| Magnet Shrine | One use: every pickup on the planet flies to the user | `src/interact.rs:490-499` |
| Moai | One use: choose 1 of 3 items rolled at luck +0.15 | `src/interact.rs:500-514` |
| Microwave | Once per stage: choose 1 of up to 3 owned, non-maxed items to duplicate; spent even when nothing fits | `src/interact.rs:515-535` |
| Cage | Sets `counters.chimp_freed` (saved at the next save; unlocks Chimp-O through the FreeChimp quest) | `src/interact.rs:536-544` |
| Charge ring | Fills at `dt/8` per astronaut standing within 4.2 m, drains at `dt/16`; when full: 1 of 3 items at luck +0.3 for the **local** player | `src/interact.rs:338-390` |
| The bell (`Thing::BELL`) | Hold E for `door::HOLD` 1.2 s, anybody, as long as the boss has not come: he comes now | `src/interact.rs`, `src/door.rs` |
| His chest (`Thing::HOARD`) | E: as many hands of three as the boss left cards; everybody has his own (`Hands::let_go`) | `src/interact.rs` |
| The door (`Thing::WAY_OUT`) | E, once it is open: `PendingStage(journey::next(stage))` | `src/interact.rs` |

Item rolls (`roll_item`, `src/interact.rs:92-111`) pick a rarity with `Rarity::roll(luck)` (weights `[max(62 - 30l, 8), 26 + 8l, 9 + 14l, 3 + 8l]`, `l` = luck clamped 0-3, `src/content/mod.rs:38-58`), then a uniform non-banned, non-maxed item of that rarity, falling back to any non-maxed item.

### 11.14 The Comet Combo

`comet_system` (`src/comet.rs:33-127`), local player only:

- **Tail** = moving enemies within 14 m that are not ahead of the direction of travel (`dot < 0.35`).
- With tail ≥ 8 and speed > 2 m/s, `charge += tail × speed × dt`; ticks at 25/50/75%.
- At `charge ≥ 900`: every moving enemy returned by `hash.near(player, 22)` takes a critical `300 + 18 × peak_tail` hit with knockback `12 × knockback`. There is **no distance check** after the cell lookup (`src/comet.rs:97-107`), so the blast covers the whole 21×21×21-cell cube: about 22-24 m along each axis and up to about 42 m toward its corners, not a 22 m sphere. The cash-out also does `silver_run += peak_tail` and triggers shake 0.8, hitstop 0.22 s and the banner "☄ COMET xN!".
- If the tail condition fails for more than 0.7 s the combo resets with no payout.

### 11.15 The sky does something: planetary events

**The table.** `events::ROWS`: kind, world, flag, banner, seconds of warning, seconds in all, seconds of leaving, when Dot
speaks. A row's place is its wire code. `RULES` (every smoke) runs `events::self_check`: 200 seeds of stages, with bosses,
cut short, and each module's own arithmetic.

**When.** `Programme::draw` is drawn from the run's seed and the stage as the squad lands: every kind the world has, in an
order the seed decides, one in each of `WINDOWS` (shares of the stage's length, so a shorter stage has shorter windows),
the whole of it inside. `conduct` (host) begins what is due if no stage boss is alive; one that arrives in the middle of an
event sends it into its ending (`bow_out`). `clear` takes it away on every way into and out of a run, a new stage lays down
a new programme. (Nothing here draws from `run::GameRng`.)

**What there is to know about it** is `Event::now()`: an `On { kind, age, seed, at, north, cue }`. `at` is where the squad was
as it began, `north` which way the first of them was looking, and `cue` a place and a second that the host adds later: where
the bloom was set off, where the devils are heading. Everything else is worked out from that by every machine, with
`On::roll(i, what)`, which has the same dice in any order. It rides in `RunSnapMsg.event` four times a second; a joiner's
`Event::adopt` eases his clock to the host's. What cannot be worked out, because it hangs on where somebody has got to
since, is an `EventFx` on the hazard lane: a star sent down on somebody, and somebody thrown by a devil.

| Event | Rules | What else it touches |
|---|---|---|
| Eclipse | `eclipse::shade` goes into `RunState::shade`, and `daynight::Sun` counts it as night everywhere: speed, spawn band, pay, Nightfall. The horde stands still from 3.55 to 5.25 s (`Event::spellbound`, `hold_everyone`) | `eclipse::Show` stages sun and Earth for `sky`, `daynight`, `toon` (embers along the edges of things) and `ground` (the slab whose shadow is the edge of the dark) |
| Falling stars | `send_down` (host) picks a spot in somebody's picture every 1.75 to 1.05 s; thirty more fall on nobody in particular. The ring, and what it does to him, is an `enemies::Telegraph`; to the horde, `STAR_BLOW` | `pickups`: a star's gold does not fall out of anybody, and nothing pulls it in until he goes for it |
| Dust storm | `events_world`: 24 m, 26 s, 3.2 m/s; `InStorm` on every astronaut inside | `gaze::they_look_for_him` |
| Dust devils | `devils::foot(on, i, age, r)` is where the foot of each is. `sweep_players` throws whoever touches one, on the machine that moves him; the host's word (`EventFx::Tossed`) goes for a joiner who has not noticed. `ride` carries the horde up | `techs::MoveTech` `lofted`, `float`: how he falls, `DEVIL_SLAM` |
| Spore bloom | `bloom::front(since, r)` is where the wave is; the caps are the stage's own (`gimmicks::prime_spore`) | `SproutMaterial` (`bloom.wgsl`), and `life.wgsl`, by which the ground, the rocks and the big caps glow and let the wave through. Their paint is told of a bloom when it comes on and when a cap is struck (`looks::Told`), and goes by the game's clock from there: paint that is changed every frame costs the engine a round of everything that wears it |
| Whiteout | Nobody moves or hurts anybody from 3.5 to 9.7 s (`Event::truce`); nobody can aim until it lifts (`InStorm` again) | `ToonInk.snow` (`toon_outline.wgsl`), `MetaSave::been` (who walks past, and what he had on), the lens (`whiteout::lift`) |

`Air` is what the event that is on does to the light and the air of the place (`daynight` and `sky` read it; neutral while there
is none), `Event::still` how much of the band has put its instruments down, `events::ears` what hums and what rings.

**A new one:** a row at the end of `ROWS`, a variant of `EventKind`, a module with `air`, `register`, `register_looks` and
`self_check`, a line for Dot (`assets/sound/script.json`, and a rule in `voice.rs` with the flag's name), a film scene
(`film/sky.rs`) and a promise in `event_probe.rs`.

### 11.16 Hero mechanics

| Hero | Flat passive (via `recompute_stats`) | Extra mechanic | Where |
|---|---|---|---|
| Buzz | +10% damage | | `src/run.rs:248` |
| Valentina | +15% attack speed | | `src/run.rs:249` |
| B0-NK | +0.5% crit per level | | `src/run.rs:250` |
| Yuki | none | Slide grants +30% attack speed for 3 s | `src/run.rs:280-284`; `src/player.rs:495-497` |
| Chimp-O | +1 jump | | `src/run.rs:251` |
| Doug | +25% gold gain | | `src/run.rs:252` |
| Dr. Reticle | +10% crit | Guaranteed crit during the first 0.35 s of each 1.5 s cycle | `src/run.rs:305-311` |
| Slipstream Nova | +15% move speed | +1.3 attack speed while above 1.08× run speed | `src/run.rs:285-288` |
| Old Ironclad | +90 max HP | Armor doubles below 30% HP | `src/run.rs:323-329` |
| Lady Fortuna | +30% luck | 4 refreshes at start and all refreshes free | `src/run.rs:229-232`; `src/ui/panels.rs:192-196` |
| Aurora Prime | +20% size | Auras ×1.35 while above 1.08× run speed | `src/run.rs:314-320` |
| Sgt. Gristle | +15% damage | Damage ×1.4 below 50% HP | `src/run.rs:297-300` |

### 11.17 End of run: silver, counters, quests

`bank_results` (`src/director.rs:272-346`, host/solo only):

```
counters.kills += run.kills ; pots += pots_broken ; chests += chests_opened ; shrines += shrines_charged
counters.gold  += gold_collected ; evolves += run.evolves
best_level = max(best_level, local level) ; static_secs_best = max(.., static_timer) ; runs_started += 1 ; runs_won += victory
payout = silver_run + floor( (seconds/6 + kills/4 + 150 · bosses + 50 · worlds put behind him in this run + seconds of the Static)
                             × (1 + 0.05 · Golden Tome) × (1 + 0.15 · Cursed Moon Rocks) )          (director::silver_payout)
save.silver += payout
daily: if the day changed, reset daily_best; daily_best = max(daily_best, payout)
(the lessons of the first run are counted as they are given: `tutorial.rs`, `MetaSave::lessons`)
check_quests(); save()
```

A death still pays out. Quests are checked only here.

---

## 12. Seeded RNG streams and the determinism contract

### 12.1 Seeds

| Seed | Definition | Where |
|---|---|---|
| `run_seed` (normal run) | `fresh_seed()`: nanoseconds since the Unix epoch | `src/run.rs:38-43,181` |
| `run_seed` (daily) | `daily_seed(today())`: splitmix64 avalanche of the UTC day number (days since the epoch), so everyone gets the same world on the same day | `src/run.rs:46-60`; `src/ui/menus.rs:486-490` |
| Daily name | `WORDS[seed % 8]-{(seed >> 8) % 16:X}{(seed >> 3) % 16:X}`, e.g. `GRIEF-7B`; words GRIEF, HUSH, EMBER, VIGIL, DROSS, WANE, SILT, PALL | `src/run.rs:63-66` |
| `run_seed` (headless) | `fresh_seed()` or `--seed` | `src/headless.rs:209-212` |
| `run_seed` (client) | Adopted from the host's `RunSnapMsg` | `src/net.rs:528` |
| `stage_seed` | `run_seed.wrapping_add(stage)` | `src/main.rs:430`; `src/director.rs:206`; `src/netenemy.rs:804`; `src/headless.rs:369` |
| Terrain seed | A per-planet constant (Moon 7, Mars 23, Dark Moon 66) | `src/content/planets.rs:62,86,110` |

### 12.2 Streams

| # | Stream | Seeded from | Consumers, in draw order | Must match across machines? | Where |
|---|---|---|---|---|---|
| 1 | Terrain (no RNG) | Constants of the world | `relief`'s marks, sines and plates | Yes, by construction | `src/relief.rs` |
| 2 | Scenery and flora | `StdRng`s seeded from `stage_seed` and the world's seed | The strewn half of the plan, then the world's plants. Rejection-samples, but the draw count depends only on the stream | **Yes**: prop colliders, the plants the rules use, and the look of the world. Checked by `layout_sum` under `--netlog` | `src/scenery/plan.rs`; `planet::grow_flora` |
| 3 | Interactable layout | `StdRng::seed_from_u64((run_seed + stage) · 0x9e37)` (wrapping) | Pots (`place_dir`, which retries up to 40 times, then `gen_bool(0.1)` for the silver look), 7 chests, 2 Shady Guys (**3 `roll_item` stock rolls each, then `place_dir`**), 2 Greed, 2 Magnet, Moai, microwave, the cage's `place_dir` (drawn even when the cage is not spawned), 5 charge rings | **Yes**: players must stand in the same rings and chests. Checked by `inter_sum` | `src/interact.rs:147-295` |
| 4 | `GameRng` | `StdRng` reseeded to `stage_seed` on every stage build | Only `director_spawn` and the `spawn_enemy` calls it makes (heading, arc, kind, elite roll, scale, speed, wobble, stride, attack cooldowns) | No (clients do not spawn since THE SWITCH). Not reproducible run to run either, because spawns are time-banked on a variable `dt` | `src/run.rs:22-35`; `src/enemies.rs:560` |
| 5 | `rand::thread_rng()` | OS entropy | Crits, lifesteal, evasion (`src/combat.rs:229,596,751,802,890,983`); level-up cards (`src/director.rs:130`; `src/ui/panels.rs:197,248`); boss placement and add rings (`src/enemies.rs:638,736`); the storm (`src/events_world.rs:59`); particles (`src/fx.rs:141`); pickup scatter and loot (`src/pickups.rs:80,306`); shrine blessing and chest/Moai/microwave rolls (`src/interact.rs:355,418`) | No: host-authoritative results | |
| 6 | Fixed hashes | Constants | `hash_dir`; client proxy wobble `(id · 0.618034 · τ) mod τ` (`src/netenemy.rs:1150`); `synth::Rand` (fixed seeds, so every launch records bit-identical sounds; the mixer's choice of take and pitch uses it too, and never the game's rng) | n/a | |

### 12.3 The determinism contract

1. For the same `(run_seed, stage)`, the host and every client must build the **same planet, the same props and the same interactable positions**. Streams 1-3 guarantee this only if every draw sequence is independent of per-machine state.
2. **Rule:** code that consumes stream 2 or 3 must consume the same number of draws regardless of the save, the hero, the player's sheet or anything else that can differ between machines. Conditional content must still make its draws; the cage is the precedent (`src/interact.rs:263-272`).
3. **Known violation (M1).** The Shady Guy stock rolls draw from stream 3 through `roll_item`, whose `choose` over a candidate list consumes a number of words that depends on the list length (rand 0.8 rejection sampling), and the list depends on the `PlayerState` passed in (luck changes the rarity; items and bans change the length). `enter_run` passes a fresh sheet of the machine's own hero (Lady Fortuna's +0.30 luck differs), `stage_transition` passes the host's carried sheet, and `client_stage_transition` passes a fresh sheet (`src/main.rs:442`; `src/director.rs:212-216,227`; `src/netenemy.rs:827`). Everything placed after the Shady Guys (shrines, Moai, microwave, cage, charge rings) can then land in different places. The fix is to draw the stock from its own stream.
4. Nothing else needs cross-machine determinism: the spawn stream, combat and loot run only on the host and reach clients as results.
5. **Not deterministic within one machine either:** the windowed game integrates a variable `dt` (no fixed timestep), and combat, loot, boss placement, level-up cards and the storm draw from `thread_rng`. The headless smoke steps a fixed 33 ms but still diverges between runs, even with `--seed`, because of `thread_rng`. `SpatialHash` is **not** a source: `near()` looks cells up by key in a fixed x/y/z order, and each cell's list keeps the query order of `rebuild_hash` (`src/enemies.rs:190-204,473-481`); the netenemy maps use `bevy::platform` collections, which hash with a fixed seed (`src/netenemy.rs:44`).
6. Float determinism across operating systems (libm `sin`/`cos` in the terrain) is unverified. Both co-op machines should run the same exe.
7. Verification: run both instances with `--netlog` and compare `layout_sum` (props, `src/net.rs:824-834`) and `inter_sum` (interactables, `src/net.rs:839-842`) every second. `inter_sum` legitimately differs when the saves disagree on `chimp_freed`.

---

## 13. Save format

### 13.1 Location and I/O

| Item | Value | Where |
|---|---|---|
| Path | `%APPDATA%/astrobonk/save.json`; without `APPDATA` the system's own data folder. Beside it `save.json.last`, the copy from the last start, and `save.json.bak-<secs>`, one that could not be read | `src/home.rs`; `src/save.rs`; `src/config.rs` |
| Format | Pretty-printed JSON (`serde_json::to_string_pretty`) | `src/save.rs:152` |
| Write | The whole file beside it (`save.json.tmp`), then a rename over the old one | `save::MetaSave::save_to` |
| Load | Missing file: `MetaSave::default()`. One that cannot be read is set aside, and play goes on from `save.json.last`. One that can be neither read nor moved is never written over | `save::MetaSave::load_from` |
| Loaded | Once, in `boot` | `src/main.rs:380` |
| Written | `bank_results` at the end of a run, on every machine into its own save (`src/director.rs`); every settings change and on closing settings (`src/ui/settings.rs:113,125`); tome purchase and tome loadout toggle (`src/ui/menus.rs:325,338`) | |

### 13.2 `MetaSave` schema

`MetaSave` (`src/save.rs:31-53`) has a **container-level `#[serde(default)]`**: a field missing from the file takes its value from `MetaSave::default()`. Unknown fields are ignored.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `silver` | u64 | 0 | Meta currency |
| `tome_levels` | map TomeKind → u32 | empty | Tome levels bought (0-20) |
| `tome_loadout` | list of TomeKind | `["Damage", "Health", "Xp"]` | Equipped tomes (only these apply) |
| `tome_slots` | u32 | 3 | Loadout size; quests raise it, capped at 5 |
| `unlocked_chars` | set of AstronautKind | all heroes except B0nk, Yuki, ChimpO, Doug | Selectable heroes |
| `unlocked_weapons` | set of WeaponKind | Wrench, LaserPistol, RivetGun, Kunai, Boomerang, MiningLaser, MeatballComet, StaticCling, RicochetDisc, SonicWhoopee, CosmonautsBell, YoYo | Weapons that can appear as NEW cards |
| `unlocked_planets` | set of PlanetKind | Moon | What an older version gave him, and what a save has once been open to: it stays open. What is open now is worked out from `counters.beaten` (`is_open`: up to the first world he has not beaten) |
| `quests_done` | set of QuestKind | empty | Completed quests |
| `counters` | `Counters` | all zero | Lifetime counters, below |
| `volume` | f32 | 0.7 | Master volume |
| `music_volume` | f32 | 1.0 | Music slider |
| `sfx_volume` | f32 | 1.0 | SFX slider |
| `sensitivity` | f32 | 1.0 | Mouse sensitivity multiplier (0.25-3.0) |
| `hands` | `input::Habits` | as bought | What he has put on other keys (`keys`, `pad`: only what differs from `input::TABLE`, by name), what the keys of his keyboard are called, stick speed, flips, dead zone, which stick walks, PRESS ONCE, rumble, the help for a stick |
| `pace` | `pace::Pace` | the screen's own | Pictures a second |
| `shake_scale` | f32 | 1.0 | Screenshake multiplier (0-1.5) |
| `daily_day` | u64 | 0 | Day number of the last daily |
| `daily_best` | u64 | 0 | Best daily payout that day |
| `lessons` | usize | 0 | How many of the first run's lessons he has had |
| `tutorial_done` | bool | false | He has had all of them |
| `last_suit`, `last_trip`, `last_address` | options | none | What he set out in, for where, and whom he tried to join the last time; laid out for him when the game opens (`remember`) |
| `runs`, `best` | lists of `Past` | empty | The last twelve runs that ended, the newest last, and the best five, the best first (section 6.6). From `bank_results` on every machine, so a joiner's are his own. Who walks by in a WHITEOUT is `been()`; whoever has not been anybody yet sees himself |
| `last_suits` (read as `legacy_last_suits`) | list of SuitKind | empty | What there was before `runs`: `migrate_past` makes runs of them. Never written |
| `met` | map Who → `Score` | empty | Whom he has bonked, who got him, whom he let go home. The key is the name of the kind |
| `wardrobe` | map SuitKind → `Hook` | empty | What each suit has to show: `bonks`, `story`, `dyed` |
| `hats`, `hat` | set of HatKind, one of them | empty, none | His hats, and the one he has on |

### 13.3 `Counters` schema

`Counters` (`src/save.rs:14-29`) has **no `#[serde(default)]`**: every field must be present, or the whole file fails to parse and is reset. Add `#[serde(default)]` to `Counters` before adding any counter.

| Field | Type | Banked from | Used by quests |
|---|---|---|---|
| `kills` | u64 | `run.kills` | Kill100, Kill1000, Kill2500, Kill10000 |
| `pots` | u64 | `run.pots_broken` | Pots50 |
| `chests` | u64 | `run.chests_opened` (never incremented, H2) | Chests10 |
| `shrines` | u64 | `run.shrines_charged` | Shrines5 |
| `gold` | u64 | `run.gold_collected` | Gold5000 |
| `evolves` | u64 | `run.evolves` (never incremented, H3) | EvolveWeapon |
| `best_level` | u32 | max with the local level (reads 1 today, H1) | Level20 |
| `static_secs_best` | f32 | max with `static_timer` | SurviveStatic2Min |
| `runs_started` | u64 | +1 per banked run | `migrate` (veterans skip the tutorial) |
| `runs_won` | u64 | +1 per victory | none |
| `chimp_freed` | bool | set by the cage interaction | FreeChimp; hides the cage |
| `beaten` | map PlanetKind → u32 | `director::put_behind`: how often the boss of that world fell while he was there | the road quests; `behind()`, `as_far_as()`, the chart, the mast |
| `golden` | the same, on a run that began on the Moon | `put_behind` | the gold of the camp's things |
| `doors` | map PlanetKind → u32 | `passage::count_the_doors`: how often he has gone through that world's door | what the television shows |
| `best_road` | u32 | the most worlds put behind him in one run (`put_behind`) | the two quests that ask for it |
| `cleared` (read as `legacy_cleared`) | set of (PlanetKind, u32) | nothing any more: what `migrate_road` folds in | none |

### 13.4 Example

```json
{
  "silver": 521,
  "tome_levels": { "Damage": 3, "Health": 1 },
  "tome_loadout": [ "Damage", "Health", "Xp" ],
  "tome_slots": 3,
  "unlocked_chars": [ "Buzz", "Valentina", "B0nk", "Reticle", "Nova", "Ironclad", "Fortuna", "Aurora", "Gristle" ],
  "unlocked_weapons": [ "Wrench", "LaserPistol", "RivetGun", "Kunai", "Boomerang", "MiningLaser", "MeatballComet", "StaticCling", "RicochetDisc", "SonicWhoopee", "CosmonautsBell", "YoYo", "Tesla" ],
  "unlocked_planets": [ "Moon" ],
  "quests_done": [ "Kill100", "Kill1000", "ClearMoonT1" ],
  "counters": {
    "kills": 1525, "pots": 12, "chests": 0, "shrines": 0, "gold": 400, "evolves": 0,
    "best_level": 1, "static_secs_best": 0.0, "runs_started": 2, "runs_won": 1,
    "chimp_freed": false,
    "cleared": [ [ "Moon", 1 ] ]
  },
  "volume": 0.7, "music_volume": 1.0, "sfx_volume": 1.0, "sensitivity": 1.0, "shake_scale": 1.0,
  "daily_day": 0, "daily_best": 0, "tutorial_done": true
}
```

Sets and maps serialize in unspecified order. Enum values are stored **by variant name**, so renaming or removing any variant of `AstronautKind`, `WeaponKind`, `PlanetKind`, `QuestKind` or `TomeKind` makes existing saves fail to parse and reset. Adding variants is safe.

### 13.5 Migration

`migrate` (`src/save.rs:130-145`) runs after every load: it unions the default `unlocked_chars`, `unlocked_weapons` and `unlocked_planets` into the save (so new start-unlocked content appears in old saves) and sets `tutorial_done` on a save from before version 3 with a run in it. It never removes anything: Mars left the defaults on 2026-12-26 and stays open in the saves that had it; the recruits would need an explicit removal. The file carries `version` (`SAVE_VERSION`, 4). `migrate_road` folds every older `counters.cleared` into `beaten` (Moon 2 means the Moon and Mars are behind him), and one file of every shape a save has ever had is opened, migrated, written and read again by `--headless 1` (`src/save/ages.rs`).

### 13.6 Who may write the save

A client never banks a run (`bank_results.run_if(net::is_simulating)`, `src/main.rs:148-151`) and never writes stage clears (`src/netenemy.rs:771-773`), because its `RunState` is the host's. A joiner therefore earns no silver, counters or quest progress from co-op; settings and tome purchases still save locally.

---

## 14. Co-op netcode protocol

### 14.1 Architecture and roles

One machine, the **host**, is a listen server: it runs the full simulation for every astronaut (its own and each peer's) and plays at the same time. **Clients** send only input intent and their build, predict their own astronaut locally, and draw everything else from what the host streams. Auto-attacks remove the usual "did my shot hit" latency problem: the host decides every hit.

`NetRole` (`src/net.rs:42-58`) is a resource: `Solo` (default; no sockets), `Host`, `Client`. `simulates()` is true for Solo and Host; `is_networked()` is true for Host and Client.

| Concern | Solo | Host | Client |
|---|---|---|---|
| World simulation (AI, spawns, damage, loot, clock, interactions, upkeep, run end, banking) | yes | yes, for all astronauts | **no** (THE SWITCH, 14.13) |
| Own astronaut movement | yes | yes | yes, as unreconciled prediction |
| Weapon firing | yes | yes, for every astronaut | cosmetic only (hits are never applied) |
| Level-up cards | local | local (the host's own) | local (the joiner's own), reported via `PlayerBuildMsg` |
| Streams out | none | replication, run snapshot, crowd, boss, hazard, pickup, grants, identity | input, build |
| Streams in | none | input, build | everything else |
| `push_net_transform` / `push_player_vitals` | runs (harmless) | runs | off |

### 14.2 Transport and handshake

| Item | Value | Where |
|---|---|---|
| Stack | bevy_replicon 0.40.4 over bevy_replicon_renet 0.16.0 (renet 2.0.0, renet_netcode 2.0.0), UDP | `src/net.rs:20-28` |
| Security | `ServerAuthentication::Unsecure` / `ClientAuthentication::Unsecure`: no encryption, no tokens. Anyone who can reach the port and knows `PROTOCOL_ID` can join | `src/net.rs:1081,1114` |
| Port | `DEFAULT_PORT = 5011`; the host binds `0.0.0.0:5011` (CLI `--port` overrides; the menu always uses 5011) | `src/net.rs:37,1073` |
| Capacity | `max_clients = MAX_PLAYERS - 1 = 3`; slots 1-3 | `src/net.rs:38,1079` |
| Client socket | `0.0.0.0:0` (ephemeral) | `src/net.rs:1111` |
| Client id | Unix time in milliseconds at join | `src/net.rs:1115` |
| `PROTOCOL_ID` | `0xA570B0_2` = `0x0A570B02` = 173,476,610. netcode refuses a client with a different id | `src/net.rs:34-36` |
| replicon auth | Default `AuthMethod::ProtocolCheck`: the client sends a hash of the registered replication rules and message types (type names and registration order); on mismatch the server disconnects it; on match the client entity gets `AuthorizedClient` | bevy_replicon 0.40.4 `shared.rs:138-158`, `shared/protocol.rs:116-119` |
| Discovery | None. Direct IP only; the host's menu shows its LAN IP. No relay, no NAT traversal | `src/net.rs:1051-1060` |

Neither check hashes **field layouts**: two builds whose message structs differ can connect and then fail to deserialize. `PROTOCOL_ID` has not been bumped since co-op Stage 4 (commit `1e7d52f`) although seven message types were added after it. Rules: run byte-identical exes on every machine, and bump `PROTOCOL_ID` with every wire change.

Starting a session: `start_host` (`src/net.rs:1064-1094`) creates `RenetServer` with replicon's channel configs, binds the socket, creates `NetcodeServerTransport`, inserts both and sets `NetRole::Host`. `start_join` (`src/net.rs:1097-1130`) does the same with `RenetClient`/`NetcodeClientTransport` and sets `NetRole::Client` **before** the handshake completes. `disconnect` (`src/net.rs:1133-1139`) exists but is never called, so there is no way back to Solo without restarting; a failed join cannot be retried (the menu refuses a second attempt, `src/ui/menus.rs:749-752`).

### 14.3 Channels

replicon gives every registered message its own renet channel, appended after its own replication channels in registration order. Delivery modes: `Unreliable` (unreliable, unordered), `Unordered` (reliable, unordered), `Ordered` (reliable, ordered). "Independent" (`make_message_independent`) means the message is sent immediately instead of waiting for the next `ServerTick` and the replication of the tick it was written on; without it a server message is also dropped for a client that is not yet authorized.

| # | Message | Direction | Channel | Independent | Registered |
|---|---|---|---|---|---|
| 1 | `PlayerInputMsg` | client → host | Unreliable | n/a | `src/net.rs:352` |
| 2 | `PlayerBuildMsg` | client → host | Ordered | n/a | `src/net.rs:353` |
| 3 | `AssignPlayerId` | host → client | Ordered | no | `src/net.rs:362` |
| 4 | `RunSnapMsg` | host → clients | Unordered | yes | `src/net.rs:366-367` |
| 5 | `PickupEventMsg` | host → clients | Unordered | yes | `src/net.rs:377-378` |
| 6 | `XpGrantMsg` | host → clients | Unordered | yes | `src/net.rs:379-380` |
| 7 | `LootGrantMsg` | host → one client | Unordered | yes | `src/net.rs:381-382` |
| 8 | `HazardEventMsg` | host → clients | Unordered | yes | `src/net.rs:383-384` |
| 9 | `BossSnapMsg` | host → clients | Unreliable | yes | `src/net.rs:385-386` |
| 10 | `EnemySnapMsg` | host → one client | Unreliable | yes | `src/net.rs:387-390` |

The comment at `src/net.rs:363-365` sits on `RunSnapMsg` and calls it "registered LAST"; that is stale. `EnemySnapMsg` is registered last, which is what the comment's stated intent (the crowd should starve first when the link is tight) needs.

Serialization is replicon's default: serde through postcard. Integers are varints, `f32` is 4 bytes, `Vec` has a varint length prefix, and **enums are encoded by variant index**. So the variant order of `AstronautKind` and `WeaponKind` (inside `PlayerBuildMsg`) and of `HazardEvent`/`PickupEvent` is part of the wire format. The game's own wire codes (`planet_code`, `kind_code`, `boss_code`, the pickup kind byte, `LootGrantMsg.powerup`) are explicit matches so they do not shift if an enum is reordered.

**Targets.** The host never uses `SendTargets::All`: on a listen server it also writes the message into the host's own queue, so the host would apply its own snapshot or be "assigned" a client's id. It uses `SendTargets::CLIENTS_ONLY` or `SendTargets::Single(ClientId::Client(entity))` (`src/net.rs:475-477,493-495`).

### 14.4 Replicated components

Three components replicate per entity, on every astronaut (`Replicated` is inserted by `spawn_player`, `src/player.rs:167`; rules at `src/net.rs:348-350`):

| Component | Fields | Written on the host by | Read on the client by |
|---|---|---|---|
| `PlayerId` | `u8` | `spawn_player` | `spawn_remote_rigs` (skips its own id), `adopt_my_vitals` |
| `NetTransform` | `dir: Vec3`, `height: f32`, `facing: Vec3` | `push_net_transform`, every frame (`src/net.rs:1178-1186`) | `spawn_remote_rigs`, `drive_remote_transforms` |
| `PlayerVitals` | `hp`, `max_hp`, `level: u32`, `down: bool` | `push_player_vitals`, every frame (`src/net.rs:1188-1197`) | `adopt_my_vitals` (own id only). No teammate HP display exists |

Replication is sent on replicon's `ServerTick`, which runs in `FixedPostUpdate` (64 Hz by default; the game does not change `Time<Fixed>`), and therefore stops while the host's virtual time is paused. Both push systems mark the components changed every frame, so they are re-sent every tick.

### 14.5 Host-to-client messages

| Message | Fields | Sent by / rate / target | Applied by |
|---|---|---|---|
| `AssignPlayerId(u8)` | The client's slot | `announce_player_ids`, every 500 ms, `Single` to each connected **and authorized** client (`src/net.rs:478-491`). Repeated because a one-shot send before authorization can vanish | `receive_player_id` → `MyPlayerId` (`src/net.rs:736-744`) |
| `RunSnapMsg` | `run_seed: u64`, `stage: u8`, `from: u8` (rows of the road), `rung`, `hoard`, `between`, `timer`, `elapsed`, `total_elapsed`, `difficulty: f32`, `kills`, `gold_collected`, `silver_run: u64`, `static_active: bool`, `static_timer: f32`, `boss_spawned`, `boss_dead`, `teleporter_open: bool`, ..., and last `stones: Vec<[f32; 4]>`, every gnome the sun has found on this world (`gnome::Stones`: where, and in the fourth number size, pose and which way round). About 40-45 bytes of postcard payload (the seed alone is a 9-10 byte varint; the comment at `src/net.rs:98` estimates about 70) | `push_run_snapshot`, every 250 ms, `CLIENTS_ONLY`, **in any AppState** (`src/net.rs:496-517`) | `apply_run_snapshot` (14.17) |
| `EnemySnapMsg` | `seq: u16`, `chunk: u8`, `chunks: u8`, `anchor: [f32; 3]`, `n_spawn`, `n_update`, `n_despawn: u16` (per chunk), `data: Vec<u8>` (hand-packed records) | `stream_enemies`, 15 Hz, `Single` per client (14.8) | `receive_enemies` |
| `BossSnapMsg` | `bosses: Vec<BossRec>` (a `Fight` and a place: 14.9), `parts: Vec<PartRec>` (the choir, the shafts) | `bosses::wire::stream`, 20 Hz, `CLIENTS_ONLY`, sent even when empty (14.9) | `bosses::wire::receive` |
| `HazardEventMsg` | `events: Vec<HazardEvent>` (14.10) | `stream_hazards`, one message per host frame that spawned hazards, `CLIENTS_ONLY` | `receive_hazards` |
| `PickupEventMsg` | `events: Vec<PickupEvent>` (14.11) | `stream_pickups`, one message per host frame with events, `CLIENTS_ONLY` | `receive_pickups` |
| `XpGrantMsg(f32)` | Raw XP value of a collected gem | `relay_grants`, one per gem collected by anyone, `CLIENTS_ONLY` | `apply_xp_grant` |
| `LootGrantMsg` | `gold: u64`, `heal: f32` (`-1.0` means "food"), `powerup: u8` (0 none, 1 Damage2x, 2 Magnet, 3 Speed) | `relay_grants`, `Single` to the collector's client | `apply_loot_grant` |

### 14.6 Client-to-host messages

| Message | Fields | Sent by / rate | Applied by |
|---|---|---|---|
| `PlayerInputMsg` | `wish: Vec3`, `forward: Vec3`, `jump`, `slide`, `interact: bool`; about 27 bytes | `send_local_input`, **every rendered frame**. While the client's `RunPhase` is not `Playing` it sends a neutral intent (zero `wish`, false bits) instead of the stale one (`src/net.rs:749-786`) | `apply_remote_input` (14.14) |
| `PlayerBuildMsg` | `character: AstronautKind`, `level: u32`, `stats: Stats` (all 27 fields), `weapons: Vec<(WeaponKind, u32)>`; about 110 bytes | `send_player_build`, every 500 ms of the client's virtual time (so it pauses while the client has a panel open) (`src/net.rs:601-612`) | `apply_player_build` (14.16) |

### 14.7 The local grant relay

`pickup_update` knows nothing about the network. It writes the local message `GrantOut` (`src/net.rs:189-195`): `Xp(v)` for every collected gem, and `Loot(PlayerId, PickupKind)` when the collector is not the host's `LocalPlayer` (`src/pickups.rs:216,227-232`). On the host, `relay_grants` (`src/net.rs:660-694`) turns `Xp` into a `CLIENTS_ONLY` `XpGrantMsg` and `Loot` into a `LootGrantMsg` addressed through `PeerSlots::client_for(id)`. Silver is not relayed: it is run-global and rides `RunSnapMsg.silver_run`. In Solo the relay does not run and the messages are simply dropped.

On the client (`PreUpdate`, `src/net.rs:697-733`): `apply_xp_grant` calls `gain_xp(v)` on the local sheet if alive (the joiner's own `xp_gain` applies, and its own level-up panel opens); `apply_loot_grant` adds the gold amount as received. That amount is the **raw** pile value: `pickup_update` relays the unmultiplied `PickupKind::Gold(g)` (`src/pickups.rs:230`) while `collect` applies the peer's `gold_gain` only to the host-side copy (`src/pickups.rs:254-257`), so the joiner's own gold never includes any `gold_gain` (Doug, Golden Antenna, the Golden tome). It heals 20% for food, and sets a powerup with the durations duplicated from `src/pickups.rs:278-282`. Powerups never expire on a client, because the decay lives in host-only `player_upkeep`.

### 14.8 The crowd lane (enemy streaming)

A client cannot receive 1,200+ enemies as replicated entities, so the horde travels as a custom, quantized, interest-managed batch message (`src/netenemy.rs:1-28`).

**Ids.** `assign_net_ids` (`src/netenemy.rs:240-269`) gives every `Enemy` without a `NetId` a 15-bit id from `NetEnemyIds` (starts at 1, wraps back to 1, never 0; `src/netenemy.rs:59-96`). When an enemy disappears its id goes into a quarantine for `NET_ENEMY_GRACE + 0.5 = 2.5 s` before reuse, longer than the client's 2 s proxy grace, so a surviving proxy is never retargeted onto a new enemy. Live ids are tracked only from entities that already carry `NetId` (inserts are deferred commands; tracking the queued insert once released an id that was still about to be assigned and duplicated it). Pots and bosses get ids too; pots are never streamed and bosses use their id on the boss lane.

**Cadence.** `SnapClock.acc` accumulates virtual `dt`; when it reaches `1/15 s` a snapshot is built, `acc` resets to 0 and `seq` increments (wrapping `u16`) (`src/netenemy.rs:291-298`).

**Per client** (every `ConnectedClient` with `AuthorizedClient` and a slot):

1. **Anchor** = the direction of the host's copy of that client's astronaut (`PlayerId` from `PeerSlots`). Its tangent frame `(tan, bit) = tangent_frame(anchor)` is the quantization frame. The anchor itself is sent in the message, so the client decodes in exactly the frame the host used (`src/netenemy.rs:305-313`).
2. **Selection.** Skip pots and bosses. For each enemy compute `arc = arc_dist(e.dir, anchor, R)`. **Hysteresis**: an enemy not yet resident for this client enters at `arc <= IN`; a resident one stays while `arc <= OUT` (`src/netenemy.rs:324-338`).

   | Planet | IN (m) | OUT (m) |
   |---|---|---|
   | Moon | 95 | 107 |
   | Mars | 110 | 122 |
   | Dark Moon | 82 | 93 |

   (`src/config.rs:86-87`, indexed by `planet_index`, `src/netenemy.rs:1028-1035`.)
3. **Encoding** (`src/netenemy.rs:340-344`):
   ```
   c = clamp(e.dir · anchor, -1, 1)
   s = acos(c) · R                                 arc metres from the anchor
   τ = normalize(e.dir - anchor · c)               tangent direction toward the enemy
   u = s · (τ · tan) ,  v = s · (τ · bit)          arc-metre offset in the anchor's frame
   quantize(x) = clamp( (x + 128) / 256 · 65535, 0, 65535 ) as u16          step 3.9 mm
   ```
   `NET_ENEMY_RANGE = 128` must exceed every OUT radius (`src/config.rs:77`).
4. **Record kinds** (all little-endian):

   Spawn descriptor, 8 bytes, sent the first snapshot an enemy becomes resident:

   | Bytes | Content |
   |---|---|
   | 0-1 | `u16`: id (bits 0-14) with bit 15 = **elite** |
   | 2 | `kind_code` (Shambler 0, Sprinter 1, Bruiser 2, Spitter 3, UFO 4, Burrower 5, Beamer 6, Lobber 7, Ghost 8) |
   | 3 | Scale byte: `clamp((scale - 0.70) / 2.55, 0, 1) · 255`, so scale 0.70-3.25 in steps of 0.01 |
   | 4-5 | `quantize(u)` |
   | 6-7 | `quantize(v)` |

   Update, 6 bytes:

   | Bytes | Content |
   |---|---|
   | 0-1 | `u16`: id with bit 15 = **flash** (a blow landed on it, `flash > enemies::BLINK`; the blink of a field's or beam's tick stays home; near band only) |
   | 2-3 | `quantize(u)` |
   | 4-5 | `quantize(v)` |

   Despawn, 2 bytes: the id (bit 15 clear).

5. **Near band and far tier.** Resident enemies within `NET_ENEMY_NEAR_ARC = 50 m` get an update every snapshot. Beyond that, a round-robin slice: `stride = 8` if the record budget is already spent, else `clamp(far_count / (1200 - records) + 1, 4, 8)`; an enemy is sent when `(id + seq) % stride == 0`, until `NET_ENEMY_MAX_RECORDS = 1200` records. Far updates never carry the flash bit. The 1200 cap bounds only the far tier: spawn descriptors and near-band updates are never capped. They do count toward `records`, so they shrink the far budget, and once they alone reach 1200 no far update is sent at all (`src/netenemy.rs:346-390`).
6. **Despawns.** Every id in the client's residency set that was not selected this snapshot (it died or left interest) gets a despawn record and leaves the set; every selected id joins it (`src/netenemy.rs:392-404`).
7. **Chunking.** Records are packed per chunk as spawns, then updates, then despawns, splitting only on record boundaries, with at most `NET_ENEMY_CHUNK_BYTES = 1024` bytes of payload (under renet's 1200-byte slice, so an unreliable chunk is never fragmented). Each chunk carries its own counts, plus `chunk` and `chunks` (`src/netenemy.rs:406-465`). All chunks of a snapshot share `seq` and `anchor`.

**Client decode** (`receive_enemies`, `src/netenemy.rs:1070-1201`): for each chunk, decode with the chunk's anchor: `s = hypot(u, v)`, `heading = normalize(tan·u/s + bit·v/s)`, `dir = offset_dir(anchor, heading, s, R)` (or the anchor itself when `s < 1e-4`). Spawn: if the id is new, spawn a proxy (`Enemy` with damage 0, the kind's mesh and the horde's material, decoded scale, wobble hashed from the id, `NetEnemy`, `NetId`, `StageScoped`) and index it. Update: set `target`, `last_seen`, and `flash = 1` if flagged; **updates for unknown ids are ignored**. Despawn: despawn and unindex. Receive statistics count records, chunks, bytes (payload plus an estimated 29 bytes per chunk) and sequence gaps (`src/netenemy.rs:1084-1092`).

**Client drive** (`drive_proxies`, `src/netenemy.rs:1206-1266`): reap any proxy unseen for more than `NET_ENEMY_GRACE = 2 s` (virtual time); ease `shown` toward `target` along the great circle with `k = 1 - exp(-12·dt)`, snapping when the error exceeds `NET_ENEMY_SNAP_ARC = 12 m`; derive gait speed from the **chord** between smoothed positions times the local radius (angles this small quantize to zero in f32), low-passed at rate 9; decay `flash`; face the nearest astronaut (the local body or a teammate rig); animate with the same `animate_crowd` the host uses. Nothing that is not needed to draw crosses the wire: facing, wobble and stride are derived.

**What this costs.** Measured at Stage 4: 84 of 90 mobile enemies streamed, about 4.6 KB/s at 15 Hz with no sequence gaps (`PROJECT_STATUS.md:72-76`); later commits quote 3.9-4.6 KB/s. It has not been measured at the 1,200 cap. `--enemydist` showed that essentially the whole mobile horde sits within 80 m of a player (spawned at 42-58 m, steering inward), so distance culling saves little for one player; interest management pays off because each client only needs the horde near itself, pots never cross, and the far tier is thinned.

**Failure modes** (section 22): spawn descriptors are unreliable with no acknowledgement, so a lost chunk leaves an enemy invisible until it leaves and re-enters interest (M8); a host pause longer than 2 s makes the whole resident horde invisible for the same reason (H6).

### 14.9 The boss lane

Bosses ride their own lane because the crowd's records know no `BossKind`, and because the edge of the screen must point at a boss
anywhere on the planet: they are never culled. All of it is `src/bosses/wire.rs`.

- Host (`wire::stream`): twenty times a second, for every boss, a `BossRec`: its `NetId`, its kind (explicit codes 0 to 8, appended, never
  reordered), where it stands, how much of it is left, and the whole of its `Fight` (phase, step, which move, how many so far, seconds into
  it, its clock, whom it is meant for). And for whatever of it stands somewhere of its own a `PartRec`: the choir, the shafts. Sent even when
  there is nobody: an empty list is how a joiner learns that a boss is gone.
- Client (`wire::receive`, `wire::drive`): stands up the same body with the same fight in it (`bosses::raise` is the function the host uses).
  In between `follow_fights` runs its clock on; from there everything that is seen, heard and felt of it (what is painted, how it is posed,
  every sound, the ground letting go) is worked out by the code the host runs. Nothing of a boss is a streamed effect.
- What a joiner's own machine decides about a boss: nothing but his own body's prediction (section 11.6). Damage is the host's.

### 14.10 The hazard lane

Every enemy shot, telegraph and mortar is fully determined by its spawn values plus time, and the client has the same planet and `sphere` math, so one event lets it integrate the whole flight (`src/net.rs:227-236`).

- Host (`stream_hazards`, `src/netenemy.rs:480-516`): `Added<EnemyProjectile>`, `Added<Telegraph>` and `Added<MortarShell>` become events, so no spawn site needs to know about networking and any new hazard using these components streams automatically.

  | `HazardEvent` variant | Fields |
  |---|---|
  | `Projectile` | `dir`, `heading: [f32; 3]`, `speed`, `life: f32`, `style: u8` (1 when `speed > 30`: the Beamer railbolt, drawn with the ring material and stretched) |
  | `Telegraph` | `dir: [f32; 3]`, `radius`, `max: f32`, `ring: bool` |
  | `Mortar` | `from`, `to: [f32; 3]`, `dur: f32` |
  | `Neighbour` | `code: u8`, `a`, `b: [f32; 3]`, `n: u8`, `x: f32`: whatever is said once about one of the seven (`neighbours::wire`, which says it again on the joiner's machine as a `NeighbourFxMsg`): 0 a doll came open, 1 a vacuum coughed, 2 its bag burst, 3 the librarian points, 4 a sweet fell out, 5 the party is over, 6 somebody was thrown (`n` is his slot; his own machine throws his own body). `--dev --netlog` prints `NEIGHBOUR` lines on every machine, to lay side by side: a roll call every two seconds, how far each breath pulled whom, whose eyes and lamps hold a gnome, and from which side a beep came |
  | `Star` | `dir: [f32; 3]`, `secs: f32`, `big: bool` (section 11.15; its ring is a `Telegraph` of its own) |
  | `Tossed` | `owner: u8`, `who: u8`, `dir: [f32; 3]`: a devil has thrown somebody |

- Client (`receive_hazards`, `src/netenemy.rs:519-582`): spawns the same components with **damage 0**, a `NetHazard` marker and `StageScoped`; the kept-on-client integrators (`enemy_projectiles`, `telegraphs`, `mortar_shells`) animate them. Reliable delivery is deliberate: a telegraph is the tell for an attack that can kill.
- The Beamer's aim line is an event of this lane as well (`HazardEvent::AimLine`, `AimLineEnd`). What a boss does is not here: it has a lane of its own (14.9).

### 14.11 The pickup lane

An idle pickup's transform is a pure function of `(dir, time, bob)` and the fly-to-collector phase can be derived, so only spawn and despawn cross the wire (`src/net.rs:197-210`).

| `PickupEvent` variant | Fields |
|---|---|
| `Spawn` | `id: u16`, `kind: u8` (0 XP, 1 gold, 2 silver, 3 food, 4 powerup), `value: u32` (XP as `f32` bits; gold or silver amount; powerup 1 Damage2x, 2 Magnet, 3 Speed), `dir: [f32; 3]`, `bob: f32` |
| `Despawn` | `id: u16` |

- Host (`stream_pickups`, `src/netenemy.rs:602-653`): every `Pickup` without a `PickupNetId` gets the next id from `PickupIds` (wrapping `u16`, skipping 0, no collision check) and a `Spawn`; a tracked entity that no longer exists yields a `Despawn`. `gem_merge` needs no special case: it is N despawns and one spawn.
- Client (`receive_pickups`, `src/netenemy.rs:657-715`): spawns a visual `Pickup` with the right mesh and material; `animate_net_pickups` (`src/netenemy.rs:722-762`) bobs it and flies it toward any nearby astronaut purely cosmetically. Collection, XP and loot are the host's and arrive as grants (14.7). `pickup_update` must stay host-only, or a joiner would collect locally and double its XP.

### 14.12 Identity and seating

- **Slots.** `PeerSlots` maps each connected client entity to a `PlayerId` in 1-3, claiming the lowest free id; slots are reused when someone leaves (`src/net.rs:306-330`). The host's own astronaut is always 0.
- **Seating** (`seat_joining_players`, `src/net.rs:883-951`): every frame the host reconciles the set of `ConnectedClient` entities against the astronauts that exist. A new client gets a slot and a body (`spawn_player(id, run.character, is_local = false)`, the **host's** hero until the peer's first `PlayerBuildMsg`, 3.5 m from the drop point). A seated client whose body is missing (for example after the first run) is re-embodied. Seating needs `CurrentPlanet`, `RunState` and `MetaSave` to exist; it is not state-gated, so after the first run it also seats peers while the host is in menus or results.
- **Unseating** (`src/net.rs:954-976`): slots whose client entity no longer has `ConnectedClient` are freed and that `PlayerId`'s astronauts despawned. Per-client `ClientResidency` entries are not removed.
- **Identity message.** replicon 0.40 exposes no local client id, and `PlayerId` alone is ambiguous on a client: the client's own predicted astronaut is spawned as `PlayerId(0)` with `LocalPlayer`, and the host's astronaut is also `PlayerId(0)`. So the host repeats `AssignPlayerId` every 500 ms and the client latches `MyPlayerId`. Until it arrives, the client draws no teammates at all (`src/remote.rs:74-81`).
- **Invariant.** A client holds exactly one `Player` and one `PlayerState` (its own). `--netlog` prints `local_players=` and `player_states=` to check this (`src/net.rs:856-866`).

### 14.13 THE SWITCH

Commit `6367aa8` ("Co-op Stage 9") turned off every world-simulating system on clients with `.run_if(net::is_simulating)` in `src/main.rs:185-288`. The complete split:

| System | Solo/Host | Client | Why kept or gated |
|---|---|---|---|
| `rebuild_hash` | yes | yes | Cosmetic weapons (homing shots, rockets, drones) query the hash, which then holds the proxies |
| `director_spawn` | yes | **no** | The host owns the horde |
| `enemy_move` | yes | **no** | Proxies carry a real `Enemy`; local AI would fight `drive_proxies` for the transform |
| `craterpillar_update`, `bosses::tell`, `spellbound`, `hush`, `cosmonaut::fall`, `prospector::ride` | yes | yes | The body, what is painted and what takes hold of somebody are worked out from the streamed `Fight`; on a client only his own body is moved |
| `arena::run_fights`, `beads_bite`, `cosmonaut::cling` | yes | **no** (`follow_fights` instead) | The fight, and whom it hurts, are the host's |
| `burrower_emerge`, `enemy_contact`, `spitter_attack`, `beamer_attack`, `lobber_attack` | yes | **no** | Enemy behaviour and damage are the host's |
| `mortar_shells`, `enemy_projectiles`, `telegraphs` | yes | yes | Integrate streamed hazards (damage 0) |
| `gather_local_input`, `player_input`, `player_physics`, `animate_player` | yes | yes | Own-astronaut prediction |
| `weapon_fire`, `projectile_move`, `drone_update`, `beam_update`, `aura_follow` | yes | yes | Cosmetic on clients; their `HitMsg`s are never read |
| `charge_shrines`, `interact_system` | yes | **no** | Interactions are host-resolved (a joiner's E is a no-op) |
| `pickup_update`, `kill_drops`, `gem_merge` | yes | **no** | Collection and loot are the host's |
| `run_clock` | yes | **no** | The client adopts the clock from `RunSnapMsg` |
| `levelup_trigger` | yes | yes | Each machine picks its own cards |
| `debug_spawn_boss` | `--dev` | **no** | DEV key |
| `comet_system`, `dust_storm_system` | yes | **no** | Local-player systems; the joiner has no comet and no storm |
| `apply_hits`, `apply_player_hits` | yes | **no** | Damage resolution is the host's |
| `player_upkeep` | yes | **no** | Regen, shields, i-frames and powerup decay are host state; the client adopts HP |
| `stage_transition` | yes | (never triggered) | Only the host sets `PendingStage` |
| `downed_watch`, `death_watch` | yes | **no** | Run end is the host's call |
| `bank_results` | yes | **no** | A client must never bank the host's run into its own save |
| HUD, panels, camera, audio, particles, faders | yes | yes | Presentation |

What a client **does** run for the network: `apply_run_snapshot`, `receive_player_id`, `apply_xp_grant`, `apply_loot_grant`, `adopt_my_vitals`, `send_local_input`, `send_player_build`, `client_follow_host_run`, the netenemy client chain and the remote-rig systems. After THE SWITCH, `--netlog` on a client reports `local_sim=0`.

### 14.14 Input routing

`InputIntent` is the seam (`src/player.rs:66-77`): on the local machine `gather_local_input` fills it from the keyboard; on the host `apply_remote_input` fills a peer's from the wire; `player_input` consumes it identically for everyone, so movement code has no networking in it.

| Step | Rule | Where |
|---|---|---|
| Client gathers | Keyboard to the local `InputIntent` (edge bits true only on the pressed frame) | `src/player.rs:382-414` |
| Client sends | `send_local_input` runs after every intent writer (`gather_local_input`, `bot_input`) and before `player_input`, every frame; neutral while not `Playing` | `src/net.rs:433-443,749-786` |
| Host receives | `apply_remote_input`: for each `FromClient<PlayerInputMsg>`, look up the slot and **assign** `wish` and `forward`, **OR** in `jump`, `slide`, `interact` (several packets can arrive in one frame) | `src/net.rs:981-1017` |
| Host moves | `player_input` for the peer's astronaut, the same frame (the seat chain runs before it) | `src/net.rs:446-452` |

**Defect H4.** Nothing ever clears the OR-ed bits on the host, so after a joiner's first Space or slide press the host copy jumps on every landing (reaching the 2.1× cap) or slides every 1.1 s forever. The neutral intent sent during panels does not help, because OR-ing `false` clears nothing. Fix: reset the edge bits on the peer's intent each host frame before OR-ing, or after `player_input` consumes them.

**No reconciliation.** The client's predicted body and the host's copy of it are never reconciled. They even start 3.5 m apart (the client spawns itself as id 0 at `Vec3::Y`, the host seats it at an offset), and drift further with host pauses and hitstop, the H4 latch, non-expiring Speed, and frame-rate differences. The host copy is what takes hits, collects pickups and anchors interest management (H5).

### 14.15 Remote teammate visuals (client)

`RemoteVisualsPlugin` (`src/remote.rs:43-57`), InRun and Client only:

- `spawn_remote_rigs` polls (rather than reacting to `Added`) for replicated astronauts without a rig whose `PlayerId` is not `MyPlayerId`, and attaches `RemoteAstronaut`, a `Transform`, `Visibility` and the astronaut rig. The hero is not on the wire, so the suit colours come from `AstronautKind::ALL[pid % 12]` (a stable palette by slot). No `StageScoped`: the entity belongs to replicon.
- `drive_remote_transforms` eases toward `NetTransform` with `k = 1 - exp(-14·dt)` (`REMOTE_SMOOTH_RATE`), snapping beyond `REMOTE_SNAP_ARC = 8 m` or when nearly antipodal; derives speed from the chord of the smoothed direction times the local radius and `vel_r` from height changes; `grounded = height <= 0.02`.
- `animate_remote_rigs` runs the same `animate_rig` as the local astronaut. Slide state is not replicated, so teammates never tuck.
- `despawn_remote_rigs` (`OnExit(InRun)`, ungated) strips the rig and the `RemoteAstronaut` but leaves the replicated root to replicon.

### 14.16 Build sync

The host spawns a peer with a fresh level-1 sheet, the joiner picks cards on its own machine, and combat rolls use `thread_rng`, so the host cannot derive the peer's numbers; the client must report them (`src/net.rs:160-185`).

`apply_player_build` (`src/net.rs:619-657`) applies **build fields only** to the peer's host-side `PlayerState`: `character`, `level`, `stats` (the derived sheet; if `max_hp` grew, the difference is added to current HP so an upgrade does not look like damage; HP is clamped to the new max), and the weapon list (levels and membership from the client, cooldowns kept from the host copy so the heartbeat does not reset firing cadence). Never hp, shield, i-frames, powerups or `dead`, which are host-live state. The host's copy of the peer's `items` is left stale on purpose: nothing in the combat path reads items, and `recompute_stats` must never run on a peer sheet on the host because it would fold in the **host's** tomes.

### 14.17 Run sync and joining

`apply_run_snapshot` (`src/net.rs:521-555`) overwrites the client's `RunState` fields listed in 14.5 (chain only if non-empty), sets `RunSync.seeded`, and, once `RunSync.world_built` is set, raises `RunSync.pending_stage` when the snapshot's stage differs from the current one. `client_follow_host_run` (`src/main.rs:354-376`) moves a seeded client from `MainMenu`/`Boot` into `InRun`; `enter_run` then builds the world from the host's seed and chain. A client never enters a run on its own seed.

Join sequence: `start_join` (role becomes Client) → netcode handshake (the client entity gets `ConnectedClient` on the host, and the host seats it as soon as a `CurrentPlanet` exists) → replicon `ProtocolCheck` → `AuthorizedClient` → the host's snapshots, identity messages and streams reach it → the first `RunSnapMsg` sets `seeded` → the client enters `InRun`.

Defects in this path (section 22): `push_run_snapshot` sends even while the host is in its menus, so a joiner who connects then builds the placeholder or previous world and never rebuilds at stage 0 (H8); there is no run-end signal, so a client stays in `InRun` on an emptied planet when the host's run ends (H9); `RunSnapMsg` is unordered with no sequence number, so an older snapshot can briefly roll the clock back.

### 14.18 Stage-follow

A client cannot reach `stage_transition` (only the host sets `PendingStage`, whoever went in), so the stage edge in `RunSnapMsg` is its only signal. `client_stage_transition` (`src/netenemy.rs:775-840`), first in the client chain so every later decode uses the new planet's radius:

1. Take `pending_stage`; clone the local `PlayerState` (the build carries across).
2. Despawn every `StageScoped` entity (own astronaut and every proxy included) and clear the three id-to-entity indices, otherwise `receive_*` would refuse those ids for the rest of the run.
3. Reseed `GameRng`, build the new `CurrentPlanet` and scenery (`spawn_stage`), insert `PropColliders`.
4. Respawn the local astronaut as `PlayerId(0)` with the carried sheet; spawn interactables from a fresh sheet; insert `CurrentPlanet`; set `Playing`; banner "STAGE n+1 — NAME"; log `NET client rebuilt world for stage n` (`n` is the 0-based stage index).

It deliberately mirrors only the teardown and rebuild half of `stage_transition`: the victory branch and `counters.cleared` writes stay host-only. Chest and shop panels are not closed here.

### 14.19 Session lifecycle

| Event | What happens |
|---|---|
| Host clicks HOST CO-OP | `start_host` on 5011, status line, straight to hero select (`src/ui/menus.rs:258-274`). Clicking it before any run in the process should panic (H7, *code-derived*) |
| Joiner clicks JOIN CO-OP | He picks a suit, then types or pastes the address; CONNECT or Enter calls `try_join`; no state change until the seed arrives (`src/ui/menus.rs`) |
| Peer leaves | Its slot is freed and its astronaut despawned; a client that loses the host has no timeout handling beyond replicon's `ClientState` (logged) |
| Host run ends | Host goes to Results; clients get no signal (H9) |
| Role change | Impossible without restarting the process (`disconnect` is never called) |
| MAX_PLAYERS 4 | Supported by the slot table and spawn scaling; 3 and 4 players have never been run |

### 14.20 Wire-change checklist

1. Add or change the type in `src/net.rs` (`#[derive(Message, Serialize, Deserialize)]`).
2. Register it in `NetPlugin::build` with `add_server_message`/`add_client_message` and a `Channel`; add `make_message_independent` for server messages that do not depend on replicated entities.
3. Send with `CLIENTS_ONLY` or `Single`, never `All`.
4. Host sender: gate `is_hosting`, or `is_simulating` + `is_networked` in `EnemyStreamPlugin`. Client receiver: `is_client`, inside the client chain **after** `client_stage_transition`, or in `PreUpdate` after `ClientSystems::Receive`.
5. Client visuals: `StageScoped`, damage 0; clear any id map in both `clear_stream_indices` and `client_stage_transition`.
6. Use explicit wire codes for enums you encode by hand.
7. **Bump `PROTOCOL_ID`** (`src/net.rs:36`).
8. Test with two instances and `--netlog`; update this section.

---

## 15. Session log format

`playlog::open()` (`src/playlog.rs`, called first thing in `main`) opens a plain-text file a non-developer can send back after a playtest, and the panic hook that writes into it; `PlayLogPlugin` adds a line about its health every five seconds. It deliberately bypasses Bevy's tracing layer so it survives a panic.

The graphics start is the one thing that can go wrong before there is a window to say so in. `src/ignition.rs` watches it: when the start panics, the hook starts the program again and asks for the next driver (`WAYS`: whatever is best, then Vulkan, then DirectX 12 on Windows or OpenGL elsewhere; at most three tries, all in one log), and the driver that worked is remembered in `graphics.txt` beside the save. A start that never came back at all (the note still says "trying") skips that driver the next time. Off with `--dev` and whenever `WGPU_BACKEND` is set by hand.

**How long the paint takes.** Everything a fight can show is put past the lens at the title's first dark (`curtain::company`), about a hundred pipelines, and the curtain waits for them. Bevy gives that work a quarter of the cores, which on a laptop with four is one; `ignition::hands()` gives it all but one. Where DirectX 12 draws, Microsoft's old shader compiler does the work and takes many times as long as a Vulkan driver (measured under Wine on a busy machine: 14 to 29 s for the horde's one fragment shader, about a minute for everything), so there the curtain is patient (`ignition::mixes_slowly`, `curtain::PATIENCE`: it gives up only after 90 s, or 45 s in which nothing got done; elsewhere 12 s and 2.5 s), and after eight seconds the note in the dark says why. What is compiled stays compiled until the program is closed, and no longer: `wgpu` keeps nothing from one start to the next here, so such a machine pays this once per start (a cache, or shipping `dxcompiler.dll`, is Act IV's to weigh). Every shader of ours has to compile with that old compiler, or somebody has a crowd he cannot see: `tools/dev/shaders.sh` asks it about all of them, on every world, with and without a weak machine's features. The two it refuses are Bevy's own, for reflection maps it generates, which this game does not use.

| Item | Value | Where |
|---|---|---|
| File | `%APPDATA%/astrobonk/logs/session-<unix seconds>.log` (see `src/home.rs` for other systems); the directory is created if needed, and the newest twenty stay | `src/playlog.rs:33-38,54-60` |
| Opened | In `PlayLogPlugin::build`, before the app runs. The headless harness does not add the plugin, so smokes write no log | `src/playlog.rs:52-83` |
| Writes | `playlog::line(msg)` opens the file in append mode for every line, so a crash never loses a buffered tail. The path lives in a global `Mutex<Option<PathBuf>>`, so any code (and the panic hook) can log | `src/playlog.rs:31,42-48` |
| Collision | The name has one-second resolution: two instances started in the same second on one machine append to the **same** file | |

**Header** (written once):

```
=== ASTROBONK session log ===
version : 0.1.0
started : unix 1790467258
args    : target/release/astrobonk.exe --netlog

```

**Event lines** (written as they happen):

| Line | Source |
|---|---|
| `NET hosting on port 5011` | `start_host`, `src/net.rs:1092` |
| `NET joining <ip>:<port>` | `start_join`, `src/net.rs:1128` |
| `NET client state -> <Disconnected/Connecting/Connected>` | `report_connection` on every replicon `ClientState` change, `src/net.rs:1028-1035`. The client state exists in Solo too, so solo sessions log `Disconnected` once |
| `NET peers connected: <n>` | `report_connection` on the host or in solo when the peer count changes, `src/net.rs:1036-1044` |
| `NET assigned PlayerId <n>` | `receive_player_id` on a client, `src/net.rs:740` |
| `NET client rebuilt world for stage <n>` | `client_stage_transition`, `src/netenemy.rs:839`. `<n>` is the 0-based stage index (the on-screen banner shows `n + 1`) |
| `!!! PANIC !!!` block with the panic message and location | The panic hook, which then calls the previous hook, `src/playlog.rs:73-78` |

**Health line**, every 5 real seconds (the first sample is skipped), from `health_line` (`src/playlog.rs:88-133`):

```
[   35.2s] Host state=InRun me=None players=2 enemies=187 proxies=0 fps=182 hp=86/100 lvl=4 gold=12 stage=0 timer=571 kills=41
[   35.4s] Client state=InRun me=Some(1) players=1 enemies=64 proxies=64 fps=175 hp=92/100 lvl=4 gold=3 stage=0 timer=571 kills=41
[  530.4s] Solo state=Results me=None players=0 enemies=0 proxies=0 fps=240 stage=0 timer=252 kills=1525
```

| Field | Meaning |
|---|---|
| `[t]` | Real seconds since startup, right-aligned in 7 characters (`{now:7.1}`, `src/playlog.rs:117`) |
| role | `Solo`, `Host` or `Client` |
| `state=` | `AppState` |
| `me=` | `MyPlayerId` (`None` on the host and in solo) |
| `players=` | Entities with `Player` (host: every astronaut; client: 1; 0 outside a run) |
| `enemies=` | Every `Enemy`, so **pots, bosses and client proxies are included** |
| `proxies=` | Client crowd proxies (`NetEnemy`) |
| `fps=` | `1 / delta` of that single frame, not an average |
| `hp=`, `lvl=`, `gold=` | The local `PlayerState`, only when one exists |
| `stage=`, `timer=`, `kills=` | `RunState` (always present after boot; in menus it is the placeholder or the previous run) |

**Not logged:** the seed, the layout checksums, difficulty, items and weapons, comet cash-outs, shrine and chest events, seating, host stage changes, the cause of death, and results. When reading a log, look for flatlines (a proxy count stuck while `enemies=` moves on the host) rather than ratios.

---

## 16. Rendering and asset pipeline

### 16.1 Zero-asset policy

Nothing is loaded from disk: there is no `assets/` folder. The one `AssetServer` use is the toon ink shader, compiled into the binary with `embedded_asset!` (section 16.9). Meshes come from Bevy primitives (`Mesh::from(Sphere/Cuboid/Cylinder/Cone/Torus/Capsule3d)`) or the `meshkit` compositor; materials are plain `StandardMaterial`s with no textures; every sound is synthesized into an in-memory WAV (section 17); UI text uses Bevy's built-in default font. Colour comes from material base colours, vertex colours and emissive values driven through HDR bloom.

### 16.2 Camera and post-processing

| Item | Value | Where |
|---|---|---|
| Camera | One `Camera3d` for the whole process, marked `PlayerRig` | `src/main.rs:337-346` |
| HDR and bloom | `Hdr` component, `Bloom::NATURAL` at `BLOOM_INTENSITY` 0.1 (0.04 under flash reduction or photosensitivity) with a soft prefilter threshold (`BLOOM_THRESHOLD` 0.6), so only suns, stars, glows and flashes bloom | `setup_camera` in `src/main.rs`; `fx::apply_fx_settings` |
| Tonemapping | `AcesFitted` | same |
| Toon look (P36) | `toon::camera_bundle()`: `DepthPrepass` + `NormalPrepass` (read by the ink pass), `Msaa::Off` + `Fxaa`, `ShadowFilteringMethod::Hardware2x2` (crisp cel shadows), `ColorGrading`, `ToonInk`. See 16.9 | `src/toon.rs` |
| Field of view | Default perspective (π/4); widens ×1.09 while sliding, eased at rate 10 | `src/player.rs:762-770` |
| Clear colour | `ClearColor` is the stage planet's `PlanetDef.sky`, set by `toon::apply_world_look` whenever `CurrentPlanet` changes (the Moon's sky before any run) | `src/toon.rs` |
| Chase camera | Distance 7.5, height term `1.28` (`0.4 × CAM_HEIGHT`), pitch 0.12-1.25 rad (default 0.55), eased at stiffness 14 in real time; target clamped 1.2 m above terrain; looks at `player + 1.2·up + 2·forward`; aims from the unshaken position | `src/player.rs:747-824` |
| Screenshake | Positional only, applied after aiming: `trauma² × shake_scale` × a few sines along right and up. Trauma decays 1.6/s | `src/player.rs:817-823`; `src/fx.rs:7-20` |

### 16.3 Lights

| Light | Settings | Where |
|---|---|---|
| Ambient | `GlobalAmbientLight`. By night it falls whole on everybody and on whatever was made, and only the share `ToonLook::night_ground` on the ground and the rocks, so a dark night does not swallow who stands in it. Farside takes its share out of the day's part only. It is the night side's only light, re-graded per world from `PlanetKind::look()` (`night`, `night_brightness` 60-70) by `toon::apply_world_look`; dim on purpose so the night side is dark and the flashlight is the read | `src/content/planets.rs`, `src/toon.rs` |
| Sun | One `DirectionalLight` per stage, in the planet's `sun` colour at its `light.sun_lux`, shadows on in two cascades (18 and 66 m: nothing is further off than the horizon). `daynight::apply_sky` turns it round the world with the run's clock and dims it as it is eaten; `sky.rs` draws its disc | `src/planet.rs`, `src/daynight.rs` |
| Earthlight | On the Moon a second `DirectionalLight` (`EarthFill`, `EARTHLIGHT_LUX`, no shadows) from where the Earth hangs, so the near side's nights are blue and the far side's are not | `src/planet.rs` |
| Flashlight | Every astronaut rig (local, host-side peers, and client teammate rigs) carries a `SpotLight`: warm white, intensity 6,000,000, range 55 m, inner 0.22 rad, outer 0.55 rad, **shadows on** | `src/player.rs:297-311` |
| Emissive glow | Visors, pickups, projectiles, telegraphs, lamps, veins and rails rely on emissive colour plus bloom | Section 16.5 |

### 16.4 `meshkit`: the mesh compositor

`MeshData` (`src/meshkit.rs:13-173`) accumulates positions, normals, vertex colours and indices from transformed primitives and bakes them into **one** `Mesh`, so a detailed model is still one draw, and all enemies of a kind batch into one instanced draw call.

| Primitive | Signature | Notes |
|---|---|---|
| `add_box` | `(size, tf, color)` | 6 faces × 4 vertices, faceted normals |
| `add_sphere` | `(r, subdiv, tf, color)` | Icosphere, smooth normals |
| `add_ellipsoid` | `(radii, subdiv, tf, color)` | Squashed icosphere with corrected normals |
| `add_cylinder` | `(r, h, seg, tf, color)` | Along +Y, with caps |
| `add_cone` | `(r, h, seg, tf, color)` | Apex up, flat-shaded sides, base cap |
| `add_capsule` | `(r, body_h, tf, color)` | Cylinder plus two spheres |
| `build` | `() -> Mesh` | Position, normal, colour attributes, `u32` indices |
| `add_ball`, `add_lathe`, `add_tube`, `add_squircle`, `add_extrude`, `add_patch` | see each | Softer shapes: a UV sphere, a turned profile, a hose along a path, a pillow, a cut-out with a bevel, and any sheet `f(u, w)` (seen from the side d/du × d/dw points to) |
| `mark` / `paint_since` / `fade_since` | `(mark, ..)` | Shade painted over everything added since the mark |
| `uv_since` | `(mark, f)` | Face coordinates for a decal the horde's shader draws (16.7) |
| `set_limb` | `(LimbTag, joint)` | Everything added from here on belongs to that limb: writes `ATTRIBUTE_LIMB` |
| `weld` | `()` | Shares the corners no crease or seam needs apart (a quarter of the vertices, a third of a painted prop's) |
| `add_pillow` | `(radii, round, cuts, tf, color)` | `add_squircle` laid out on a box: `12·cuts²` triangles, spent on the corners. Five cuts look like the squircle's 1,280 |
| `coarsely(f)` | `-> T` | Whatever `f` models, with every round thing cut half as fine: the suits' helmets on the Dark Moon's graves |
| `looked_into` | `() -> (share, round, up)` | How much of a model's outline shows a back face first, from the worst of 32 places to stand: a profile turned from the top down, a cap nobody closed. `--rules` fails any model of the scenery above 2.5% (`scenery::self_check`) |
| `at(pos)` | helper | `Transform::from_translation` |
| `icosphere(subdiv)` | `-> (Vec<Vec3>, Vec<u32>)` | Unit icosphere, `10·4^n + 2` vertices; shared by terrain, rocks and meshkit |

**Colour convention.** Vertex colour multiplies the material's base colour: pass `Color::WHITE` for body parts (the material colour shows fully) and darker greys for accents (visors, joints, undersides), so one material per kind still reads as a detailed model. The horde goes further: its material is white and ALL its paint is in the vertices, so all sixteen kinds and four bosses share one material.

**Winding.** Every helper winds counter-clockwise seen from outside (Bevy's front face); `build_ccw` is now the same as `build`. Until P36 the ±X/±Y box faces and every cylinder and cone triangle were clockwise, so back-face culling drew those surfaces inside-out (M12). The unit test `meshkit::tests::every_shape_winds_outward` guards it (`cargo test meshkit`).

### 16.5 Materials

| Group | Settings | Where |
|---|---|---|
| The horde: every kind, boss and segment | ONE `HordeMat` (`ExtendedMaterial<StandardMaterial, HordeSkin>`): white, roughness 0.62, paint in the vertex colours, eyes and lamps drawn by the shader, everything individual in the `MeshTag`. Written only when a setting changes | `horde::material` |
| The Static after dark | The same, `AlphaMode::Blend` at `GHOST_NIGHT_ALPHA` | `horde::night_material` |
| An elite's edge light | The same table and tag in a pipeline of its own (`EDGE_LIGHT`): premultiplied, so it stays out of the prepass and the ink lies between body and light; writes depth, nearest wins | `horde::edge_material` |
| A boss's warnings and its light | `peril` and `bits`: glowing paint, drawn for one frame at a time. The Judge's light is three coats of it from his lens to the ground, left out where there is shade | `src/bosses/paint.rs` |
| Enemy projectiles, rings | Unlit magenta emissive 2.4; unlit alpha-blended red-orange rings (also the railbolt) | `src/enemies.rs:455-469` |
| Weapons | Per weapon: unlit, alpha-blend, emissive 3× its colour. Aura bubble: alpha 0.12, emissive 0.6×, double-sided, no culling | `src/combat.rs:71-94` |
| Pickups | Unlit emissive: gem green (big gem blue), coin gold, silver pale blue, food red, powerup purple | `src/pickups.rs:53-70` |
| Particles | 7 unlit emissive colours (×2.5) | `src/fx.rs:103-129` |
| Ground | `GroundMaterial` (`ExtendedMaterial<StandardMaterial, ..>`), one a world: `ground.wgsl` picks one of four flat tones per pixel from the paint map (`ground/bake.rs`: rims, rays, eyes, seams) and the shared cube of noise, then draws the small things (craterlets, grit, cracks, strata, veins) in cells round the planet. Nothing smaller than a pixel is drawn. The light on it is the same toon light as on everything else | `src/ground.rs`, `src/ground.wgsl` |
| Scenery, and all you walk up to | One set of `SceneryMaterial`s for the session (`scenery::Tins`), everything else in the vertex colours: `Paints::lit(0xRRGGBB)` is the paint that LOOKS like that in full sun, and the paint's alpha says what it does (rock, strata, a mark on the ground, steady light, blink, flicker, breathe, an eye). Shafts and sparks are `LightMaterial`: added to whatever is behind them, never in the prepass, so never inked | `src/scenery.rs`, `src/scenery/kit.rs`, `src/scenery.wgsl`, `src/scenery/light.wgsl` |
| Astronaut | Per rig: suit (roughness 0.7), emissive visor, backpack, metallic tool, unlit lens (5 materials) | `src/player.rs:191-296` |
| Dust storm | `DustMaterial`: two open sheets, one inside the other, in three flat tones cut out of the shared noise; thin near the camera, lit by the hour, never inked. Its body is heaps in Milo's own paint, inked like anything else, which make room for him (`events::storm`) | `src/scenery/dust.rs`, `dust.wgsl`, `src/events/storm.rs` |
| What lies on the ground and shines (warnings, rings, marks) | The glow sheet of `bits` is drawn whatever the depth says and settles it itself (`GlowMaterial`): ground may stand up through it by `PAINT_RISES`, a thing in front of it hides it. A hole in a warning would read as a safe place | `src/bits.rs`, `src/bits.wgsl` |

### 16.6 The astronaut rig and animation

`build_astronaut_rig` (`src/player.rs:183-313`) builds the visual as children of the astronaut root, separately from `spawn_player`, so a client can put the same look on a replicated teammate without giving it `Player`:

| Child | Content |
|---|---|
| Body joint | Torso mesh (boxes, chest panel, neck, shoulder caps) and backpack (box + two tanks) |
| Head joint (rest y = 0.7) | Helmet sphere (r 0.3) and emissive visor |
| ArmL/ArmR joints (±0.34, 0.42), splayed ±0.12 rad | Arm mesh pivoting at the shoulder, hanging down −Y |
| LegL/LegR joints (±0.15, −0.3) | Leg mesh pivoting at the hip |
| Tool | Metallic cuboid in the right hand |
| Lens | Unlit glowing cuboid |
| Flashlight | Shadowed `SpotLight` (16.3) |

Per rig: 8 meshes and 5 materials are allocated (nothing is cached) plus one shadow-casting light.

`animate_rig` (`src/player.rs:617-706`) is shared by the local astronaut (`animate_player`, drive from physics) and teammates (`animate_remote_rigs`, drive derived from replicated motion). **Rule: every joint starts from its rest pose each frame; nothing accumulates onto the live transform.** Layers:

| Layer | Rule |
|---|---|
| Gait phase | Advanced by **distance**: `stride += speed·dt / 2.1 m · 2π`, so feet never skate |
| Gait amplitude | Eases (rate 9) toward `clamp(speed / 8.5, 0, 1.15)` when grounded, 0 in the air |
| Legs | Swing `sin(phase)·0.85·amp`, anti-phase left/right, lift on the swing half; tuck while sliding |
| Arms | Swing anti-phase to the same-side leg (0.62·amp); idle sway at rest |
| Body | Bob twice per cycle, waddle roll, forward lean with speed, breathing at rest; landing squash (0.07 s compress, then ease-out-back recovery to 0.25 s, depth from impact speed) and airborne stretch; volume-preserving scale |
| Head | Counter-bob, slight pitch, slow idle scan when standing |
| Slide | Tuck blend eased at rate 14; the root also leans 0.9 rad (`src/player.rs:586-587`) |

### 16.7 The horde: models, faces, motion

Up to 1,200 characters, one draw a kind. `src/horde.rs` has the map; the parts are:

| Part | How |
|---|---|
| A model | One `Mesh` a kind (`horde/cast.rs`, `horde/bosses.rs`), built from `meshkit` shapes: feet at y = -0.6, facing -Z, +X its right hand. Each vertex carries its paint, the joint it swings about and a code in `ATTRIBUTE_LIMB.w`: `limb + 32·kind + 1024·outward` (which `LimbTag`, whose row of the material's table, and the way out of the body in 14 octahedral bits) |
| A face | Eyes, lenses, dials, visors, lamps, television snow are flat discs whose UVs say which `Part` they are and where on it; the fragment stage draws them. What is on them at any moment comes from the tag: blinks and glances from a hash of the individual, crosses for the dead, spirals for the stunned. The Static has no eyes, only two holes in the snow of its visor, and the crosses in them are of snow too |
| One of many | Size, hue and lightness from a hash of the seed. The Shambler, nearly half of any crowd, has more: the big eye on either side with the tooth and the aerial (`other_way`), one of three tempers of lid, and ten degrees of green each way |
| How a kind carries itself | A `Manner`: strides, duty, lean, waddle, squash, jaw, lids, temper, pupil. One readable row each beside its model, uploaded once as the material's table |
| What one body is doing | `Act`, packed into its 32-bit `MeshTag`: gait phase 7 bits, speed 3, turn 4, hit 2, bite or wind-up 5+1, fate 2 (alive, stunned, dead, baked), seed 3, elite 1, aura or more seed 4. (There is one Judge Anubot, so where another's seed is, his tag says how far he is bent over his bench: `Act::bow`.) (And none of the machines, bags and gnomes among the neighbours is ever an elite, so where the light would be they have a word to say, `Act::word`, 0 to 127: the number on an answering machine, how full a bag is, how a gnome stands and how much of him is stone.) What the tag rounds off goes along in the body's own scale, a thousandth of it at most (`Act::scale`, `unrounded` in the shader), or something the size of a house would turn and wind up in visible steps; a body with an even scale is exactly what its tag says. `horde::act` writes it last thing every frame, only when it changed (`Changed<MeshTag>` re-extracts that one instance and keeps its batch) |
| The pose | `pose()` in `src/horde.wgsl`. The same vertex stage runs in the main pass, the depth/normal prepass (the ink outline reads that) and the shadow maps, so a line or a shadow cannot come away from a body. `HordeSkin::specialize` gives all three the same vertex buffer |
| Where it stands | `enemies::animate_crowd`, on the CPU, for host and joiner alike: position, hop, facing. The hop is part of the simulation's position (shots are measured from there), so it stays; the shader takes it out of the picture again (`Hop`) and gives the body the bounce its own legs earn |
| Danger | A wind-up is `Act::heat`, a bite `Act::bite`; whatever is an eye, a lens or a `Part::Hot` patch goes to the palette's danger colour with it, and nothing wears that colour at rest. It is a colour on the SCREEN and not a paint: `on_screen` works it back through the world's exposure, grading and tone curve, so an eye at noon is the same red as the ring on the ground and the sun cannot wash it to salmon. A boss's comes from his own slam ring (it begins under his feet and is signed by nobody), his own burst timer or his beam |
| An elite | A child (`EdgeLight`) whose mesh is the body twelve times over, innermost first (`Body::edge_mesh`; which shell a vertex is of is its colour's alpha). The first is the body as it stands: it draws nothing and keeps its pixels, so no light ever falls between an arm and the belly behind it. Nine more swell outward, near-white where they leave the body, then the affix's aura colour (gold without one), then nothing, about 14 pixels of a 720-line picture all told; each pixel is lit by the first shell that reaches it. The light breathes. `light_of` has the colours: Leaden is an ember, Cursed-Touched a darkness with gold running in it. The body keeps its own paint but for the last sliver of its outline, and thin things (`Part::Paint` 1) keep even that |
| A bad signal | Now and then an elite's picture comes apart for a few frames: whole level slices of it are cut out of the body and its light, and the last two shells stand in for them, one pink and one blue, a little to either side. The mesh is never bent. Not in calm mode |
| A hit | White for a blow, all of it, in 0.17 s; the tick of a field or a beam (`enemies::BLINK`) only makes a body flinch. A boss, who is the size of a house and is hit all the time, only pales: by less than a fifth, for 70 ms, never his face. Nobody does it three times a second (`FLASH`, `BIG_FLASH`: not again within 340 ms; the compiler minds), because a boss may stand two thirds of the picture high, and pales by more than a tenth of what a screen can give. In photosensitivity mode everybody does it a boss's way, and the whole screen has one budget of flashes (`fx::FlashGate`) |
| What he was hit with | `horde::marks`: lightning (Tesla Coil, STORM CORE, Static Cling, FULL DISCHARGE) shows his bones for 0.34 s, two blinks of it and at most one shock in 0.95 s; cold (Cryo Vent, ABSOLUTE ZERO) leaves him in frost with snow on whatever faces up, shivering, until 1.2 s after the last tick. The tag has no bit to spare, so it is a change of material: `EnemyAssets::struck_mat` and `cold_mat` are the same shader with `Look::mode.z` at 1 and 2 (`bones` and `frosted` in `src/horde.wgsl`). Every machine works it out from its own `HitMsg`s. Not bosses, not The Static, and no bones in photosensitivity mode. A corpse goes up in its own colours, or in its frost (`orbit::launch`) |
| Room in front of the lens | `give_room` in `src/horde.wgsl`: a body nearer to the camera than 2.2 times its size (a boss: 1.4) is drawn smaller the nearer it is. The horde comes up from behind Milo, where the camera is. In the main pass and the prepass, not in the shadow maps |
| The Static after dark | Its own see-through material (`horde::night_material`, `GHOST_NIGHT_ALPHA`), swapped by `daynight::night_static`. Now and then a band of it comes through (not in calm mode), and as it bites the rims of its eyes and mouth burn in full |
| Level of detail | `horde::detail`: a body under about 40 px tall wears `coarse_meshes[&kind]`, the same model function run with every shape cut half as fine (`cast::coarsely`), and so does one well outside the picture, which is in the shadow maps still. Elites and bosses never do |
| Settings | `horde::Taste` paints the palette's danger colour, a grey flash (flash reduction) and calm snow, lamps and light (either mode) into the material |
| On a joiner | The same `act`: proxies have no weapon timers, so `overhear` starts a body's cooldown when its shot appears (a boss's when his dozen does), and bites come from being close enough |

**The dead.** `dead_tag(seed)` or `killed(tag)` on any body with a kind's mesh and `HordeMat`: crosses for eyes, slack jaw, flailing limbs; whoever owns the entity tumbles it. `baked_tag()` is for a mesh many bodies were merged into (no posing).

Bosses use the same material and tag. The Craterpillar's segments ripple (`sin(3.9t - 0.8i)`, lift `0.40·scale`, roll, yaw a quarter-phase later, squash) and walk on their head's phase, each a step behind; the Judge rears while his light warms up and shudders while it burns. He is nine metres to the tips of his ears and the camera looks down, so standing up he has no face: it is above the picture or behind the clock at every distance he fights at. So he goes down on his haunches to look at whoever is before him (`BENCH`, `STOOP` in `horde/acting.rs`: all the way within 9 m, a little less when they all but touch, or his head hides Milo), stays down while his light is lit (`LAMP_BOW`, where the light begins) and gets up to bring the gavel down. The bend is `BOW` in `horde.wgsl` and again in `horde/bosses.rs`; RULES holds the two together. He is never culled, because he leans out of his mesh's box.

**Looking at them:** `--dev --gallery horde` and its sisters (the table at the top of `src/horde/sheets.rs`: side, back, cut-outs, in the dark, elites, every light an elite can wear, moods, eighteen of a kind, dead, run and bite strips, bosses, the Judge over his bench). With `ASTROBONK_WGSL=$PWD/src` the shader is read from disk, and a face can be painted without a rebuild. **Timing them:** `--dev --autodrop --autopick --warp noon --crowd 1000 --bench 60 --photo-out out/crowd` stands a fixed crowd in front of the camera, times it and logs the draw counts off the render phases (`src/horde/crowd.rs`; `--crowd-watch` turns the camera to them, `--crowd-boss anubot` walks a boss in with them and keeps the camera on it, `--crowd-pitch 0.2` holds the camera as low as somebody who looks a boss in the face, `--bench-step 50 --bench-every 8` takes pictures along the way). `horde::self_check` (headless RULES) holds every body to its triangle budget, its feet to the ground, and the tag to its layout.

### 16.8 Effects

| Effect | Implementation | Where |
|---|---|---|
| Particles | `fx::burst` spawns `count` small cubes (not pooled, despite the module comment) with random velocity plus an up-kick, life 0.35-0.7 s, gravity 18 m/s² toward the core, shrinking; `StageScoped` | `src/fx.rs:132-186` |
| Hit flash | Two bits of the body's tag (16.7), rationed for bosses and for photosensitive viewers | `horde::act`, `horde.wgsl` |
| Faders | Melee sweeps (0.14 s) and chain zaps (0.12 s) shrink and despawn | `src/combat.rs:857-872` |
| Telegraphs | Torus rings scaled from 0.1 to the radius over the timer | `src/enemies.rs:1608-1626` |
| Hitstop | Virtual time at 6% for 0.18-0.25 s | `src/fx.rs:27-44` |
| Hurt vignette | Full-screen red with alpha `min(0.55·iframes, 0.4)` | `src/ui/hud.rs:379-381` |

---

### 16.9 The toon look (P36)

Locked direction #7. Two central mechanisms in `src/toon.rs` (`ToonPlugin`, windowed app only; presentation, never simulation, so it has no net gating and no wire path), so every mesh any system spawns is toon without touching a material site:

| Part | How | Tuning |
|---|---|---|
| Cel lighting | `patch_pbr_lighting` rewrites bevy_pbr's `bevy_pbr::lighting` shader module in `Assets<Shader>` once it has loaded (Bevy's hot-reload path recompiles every pipeline that imports it). Three anchored lines: the sun's and point/spot lights' N·L go through `toon_band` (none / mid / full), specular through `toon_spec` (a hard highlight or none), the spot cone through `toon_cone` (outer ring + core). Each anchor must match exactly once or nothing is patched and a `TOON lighting NOT applied` warning is logged; success logs `TOON lighting: bevy_pbr::lighting patched (3 sites)`. Unlit materials never run it. Pure fragment ALU: crowd enemies stay one instanced draw per kind | `TOON_BAND_*`, `TOON_SPEC_EDGE`, `TOON_CONE_*` in `config.rs` |
| Ink + rim | `InkNode`, a fullscreen render-graph pass between `Node3d::Tonemapping` and `Node3d::Fxaa` (`src/toon_outline.wgsl`, embedded). Silhouettes: second difference of reverse-Z depth relative to the pixel's depth (≈0 on any plane, however grazing). Creases: normal-prepass turn against the four neighbours. The two spare bits of that prepass say what a pixel belongs to: 1 somebody or something made, a third rock, 0 the ground; by night whoever stands on the ground gets the sky's light along his upper edge. Rim: pixels within 2-3 line widths inside a silhouette whose normal faces the sun (`track_sun` feeds the sun direction, colour and Devoured-Sun dimming). Faded out between `TOON_INK_FADE` metres, so the starfield and sun disc never ink. Line width scales with window height; ×`TOON_INK_HIGH_CONTRAST` in the §13 high-contrast mode | `TOON_INK_*`, `TOON_RIM_STRENGTH` |
| Per-world grade | `PlanetKind::look()` → `ToonLook { ink, night, night_brightness, saturation, exposure }`; `apply_world_look` applies it with `PlanetDef.sky` as the clear colour whenever `CurrentPlanet` changes (enter_run, every stage transition, host and client alike). Exhaustive match: a new planet must pick a look | `src/content/planets.rs` |
| Terrain | Four flat tones a world, chosen per pixel (16.5); normals straight from the relief, so the bands follow the lie of the land and not the triangles | `PlanetKind::ground_paint` |

Windowed checks: `--dev --warp noon|dusk|night` sets the local astronaut (host/solo) down under a high sun, just inside the terminator, or deep in the night, facing away from the sun (`dev_warp` in `src/main.rs`).

## 17. Audio and music synthesis

**Recorded first, synthesized second.** With `assets/sound/astrobonk.bank` built in (it is not in the repository: `docs/SOUND.md`), effects, instruments, bands and voices are recordings, found by name in `src/bank.rs`; the long ones stay packed until the desk reaches for them (`src/reels.rs`). Where a recording is missing, the recipe described below is used instead, so a bare checkout sounds complete. Four things exist only on top of that: `src/deck.rs` (when the drums, the band and the silence come in), `src/stings.rs` (the fanfares for a recorded band), `src/foley.rs` (weapons, blows and throats, each where it happens) and `src/voice.rs` (who speaks, when, and the captions). The interface's own sounds are tied to what makes them by `src/ui/clicks.rs`. What it should feel like is in `docs/DIRECTORS_CUT.md`; why each sound and score is the way it is, is in the comments over its recipe in `src/sfx.rs` and `src/score.rs`.

### 17.1 The path of a sound

```
game systems --SfxMsg--> audio::play_sfx ─┐
KillMsg, the streamed world, the body ────┤ audio::hear_*
RunState, RunPhase ──> music::conduct ────┴─> Desk (a queue of 512 `Cmd`s, try_send)
                                                 │   ...the audio thread from here on...
                                                 v
Studio (recordings, made once, in the background) ──> Mixer ──> Door ──> one AudioPlayer
```

| Piece | What it is |
|---|---|
| `src/synth.rs` | The DSP and nothing else: band-limited oscillators, FM, Karplus-Strong strings, modal resonators (`Strike`), noise, envelopes, a state-variable and a ladder filter, formants, saturation, chorus, a small room and a large hall, the look-ahead limiter, `Take` (stereo audio being built) and `Clip` (16-bit, ready to play), and `Door` |
| `src/sfx.rs` | One row of behaviour and one recipe per `Sfx` (the `rows!` table), and the held sounds (`Hold`) |
| `src/band.rs` | The instruments: music box, pads, basses, whistle, twang, drums, choir, organ, birds |
| `src/score.rs` | The compositions, as notes over short recordings in stems (17.4) |
| `src/mixer.rs` | `Studio` (what has been recorded so far) and `Mixer` (the desk). Knows nothing about Bevy |
| `src/audio.rs` | The Bevy side: the `Desk` resource, the systems that listen to the game, the one player |
| `src/music.rs` | The conductor: which score, how hot, the stings; and `world_tune` |
| `src/ears.rs` | `--render-audio`, `--tape`, and what the smoke heard (17.6) |

**One player, one mixer.** `SoundPlugin` spawns a single `AudioPlayer<Broadcast>` that never goes away. Its decoder owns the `Mixer`, which runs on the audio thread at 44.1 kHz stereo in blocks of 256 frames. Everything that has to know about everything else is there: all stems of a score share one playhead, gems know the key, a boss can lean on the music.

**Nothing waits.** The game only ever `try_send`s. The decoder is made on the first frame on which there is a sound card, and that is what starts the recording threads (`Studio::open`, half the cores, 1 to 4). The title's score is recorded first, so the menu has music within seconds (under 6 on four cores that were doing the work of twenty); everything takes about 10 s on four cloud cores, 25 to 40 on a crowded machine, and weighs 93 MB (131 with the recordings, which come with more takes). A song that is asked for before it is recorded starts when it is; whoever drops in faster than that is played in by the title's music box, not by nobody. **With no sound card** nobody ever makes the decoder: nothing is recorded, the queue fills, further words are dropped, and the game is silent and otherwise unaffected.

**The door.** Bevy's audio library changes sample rate by drawing straight lines, which dulls everything above a few kHz on a 48 kHz card. `synth::Door` converts to 192 kHz first with a windowed sinc (147 in, 640 out, 24 taps), and every fourth, second or single sample of that is exactly what a 48, 96 or 192 kHz card wants.

### 17.2 How an effect behaves

`sfx::row(sfx)` gives, for each code: how many takes to record, its loudness (K-weighted, like LUFS; the bands sit around -25), how far it may stray in pitch per play, the shortest gap between two of them, how many may ring at once, its rank when the 40 voices run out, how far the music ducks for it, how much of it reaches the small room and the hall, and whether it is transposed into the key of the world's score (`tuned`).

`Mixer::cue` picks a take at random (never the one it played last), moves its pitch and level a little, and drops the oldest of its kind or the least important voice if there is no room. The gap between two of a kind does not hold for one that is 4 dB nearer than the last: a friend's shot on the far side of the world must not swallow his own. Then:

- **Sounds of rank 7 and up** stand in front of the crowd: what is about him (hurt, the danger cues) and what only happens once. While one speaks (`Clip::said`: until it is 14 dB under its loudest moment for good), the crowd steps back 4 dB, and 1.5 more for every rank above 7. The crowd leans on itself before the limiter has to, and those in front are not part of that.
- **A riot** is a crowd that has been leaning for a while. It settles back another 4 dB and is thinned out from below, because a hundred small thumps lie exactly where a hurt does, and the bass. Ordinary fights do not get there.
- **Gems** do not play a take: they queue (12 at most) and ring the notes of `Song::ladder` in time with the band, first a scale out of the score, then the chorus of the tune, round and round. 1.15 s without a gem starts again at the bottom.
- **Hurt** has two halves. The alarm in the suit goes off for the first blow in 2 s, and at most every 6 s in a long beating; the takes in between are only the blow. The band goes behind a wall (a low-pass) for half a second. What took less than a tenth of what he had left is a bite, and never an alarm: only a knock on the suit, as the edges of the glass only blush (`audio::sting`, `ui::hud::sting`).
- **A boss who has roared in the last 6 s** is only reminding (`BossRoar`, every blow he winds up for): 2.5 dB quieter, and the band gives way by 2 dB instead of 5. Otherwise nobody would ever hear the music he fights to.
- **The heart** (`Mood::pulse`, `Mood::fear`) is beaten by the mixer, not by a loop, so it can quicken.
- **The library** (`Mood::library`, `LIBRARY`). Near a Static Herald everything goes behind a wall: the effects 13 dB down and through a low-pass at 480 Hz, the band 5 dB down behind the wall a page of cards puts it behind, whoever is on the radio half as far (1500 Hz); his heart and his breath have a bus of their own past it (`inside`) and stay as they were. `neighbours::noise::nerves` says how near she is, and how near a gnome stands: a gnome makes no sound, so it is his heart that quickens, more when it stands behind his back.
- **The hollow** (`HOLLOW`). A plain blow is one small knock at 800 to 1000 Hz, where most tunes live too. While there is fighting the band gives up 4 dB there, so that hits lie in it like eggs in a box. The radio and the breathing of The Static live there too, for minutes on end, and they give up 10 dB: he has to know all the while whether he is hitting anything.

### 17.3 Who says what

`SfxMsg(Sfx)` is still how any system makes a noise about HIM, on its own machine: it is played in the middle of his head. `audio::play_sfx` turns a frame's worth of them into at most one `Cue` each (ten at once are one, a little bigger). Whatever happens SOMEWHERE is an `SfxAt`, which `foley::play_placed` puts to the left or the right and further away the further it is, over the horizon included. `SfxAt::of(who, ..)` says whose doing it is as well: anything another astronaut does is 5 dB quieter than the same thing done by you, and what one astronaut does ten times in a frame is said once, by the nearest. On top of that:

| System (`PostUpdate`) | Runs | Says |
|---|---|---|
| `hear_the_blows` | every machine | `Hit`, when and where a blow lands, whatever dealt it: a foe that has been hit turns white (`Enemy::flash`, one bit of which is streamed). The ticks of fields and beams only make it blink and are not heard |
| `hear_the_fallen` | every machine | Everything that leaves the planet (`orbit::Gone`): `Kill`, placed left to right and by distance, pitched by the size of the enemy, a dozen at once merged into one crunch and three stragglers; `BigKill` for elites and minibosses; `BossDown`, in the take that lets go when the picture does (a crit holds the body longer, and so does the clock when it stops); the beads of a worm one by one; and a second later, when the body has become a star, a `Twinkle` |
| `hear_the_wire` | client | What a joiner is not told: a gem that vanishes at his feet is his, gold up is `Coin`, health up is `Heal`. (Blows are counted for him, and each is a `Hurt` like any other: `net::adopt_my_vitals`) |
| `hear_body` | every machine, local astronaut only | `Step` (from `Milo::stride`), `Jump`, `Whoosh`, `Land` (by impact), `Bonk` (a rock at a run), and the held `Slide` and `Grind` |
| `foley::hear_the_weapons` | every machine | One quiet voice per weapon as it goes off (`armory::WeaponFired`), and for those that never "fire" (the drones, the cold, the yo-yo) one at each foe they touch. On a joiner's machine a friend's weapons go off as well, for his echo (`src/echo.rs`), whenever the host counts one of his volleys. His own crits are foreseen with the rest of his blows (`combat::foresee_hits`) |
| `foley::hear_the_misses` | every machine | What came to nothing, read off the word that hangs there (`NumberMsg`): BLOCK and IMMUNE are a `Shield`, DODGE is the air of it |
| `foley::hear_the_ground`, `hear_the_bosses` | every machine | What was painted on the ground, as it comes down (`Slam`, `Boom`, `Gavel`); every roar; and the Judge's light, held for as long as it is on |
| `neighbours::noise::hear` | every machine | The seven neighbours, from where they are: a beep, a sonar, a cork, a shush, a laugh, one knock when the day has got to a gnome, and the held `Suction` for as long as a vacuum breathes in |
| `music::conduct` | every machine | `BossArrive`, `StaticRise`, `Complete`, `Rewind`, the held `Radio` and `Breath`, and the last picture of a lost run (`farewell`): his own `Bonk`, `Whoosh`, and `Death`, whose first note falls on his twinkle |

A note that is held needs a world that goes on (`foley::Going`, which is `world_live`). One that has stopped keeps its lights on and its paint on the ground: the laser would hum through a lone player's cards, and the Judge's light through the last four notes of a run.

Three things are put right on the way through `play_sfx`, so that those who say them need not know. `Chest` becomes `ChestPop` when it is said as the panel closes, and a miniboss's cache, which nobody says it for, pops when his hand closes on a card. (`Lid` remembers how far the box is: a joiner's creaks a moment before his host has dealt him what is in it.) `LevelUp` is the fanfare only when there was a level: it has four floors and climbs one with every level (`stings::FLOORS`), and anything else that says it gets `Boon`, which is smaller. A new `Sfx` needs a row in `sfx.rs` and nothing else (it does not compile without one).

### 17.4 The scores

The tune is "My Bonnie Lies over the Ocean" (traditional). **Its last note is missing** everywhere but in `Tune::Home`.

| Tune | Plays | Time | Loop | In a sentence |
|---|---|---|---|---|
| `Title` | menus, results | 3/4, winding down from 90 to 30 BPM | 85 s | A music box is wound up in the dark, runs down before the last note, and is wound again |
| `Moon` | the Moon | 4/4, 124 BPM, A minor | 62 s, boss 62 s | A heart, a pad and a lonely synth singing the verse at a sixteenth of its speed; the horde brings the groove, the boss turns the chorus's rising fourths into a riff |
| `Mars` | Mars | 4/4, 132 BPM, D minor | 58 s, boss 58 s | Three hooves, a whistler, a twangy guitar and a bell; then toms, strums and a posse; then trumpets |
| `DarkMoon` | the Dark Moon | 3/4, 72 BPM, C minor | 60 s, boss 60 s | The music box with a tooth missing and the rest of them rusty (30 to 60 cents flat, and never twice the same), a choir that never resolves, a heart, a cellar; and five times in the minute all of it stops, with one small thing in the hole. Then low strings; then a pipe organ |
| `Home` | nothing yet | 3/4, 92 BPM, C major | 95 s | Nylon guitar, the music box mended, strings, birds, the whole chorus, the last note, one small bonk |

A `Song` is a list of notes over a few dozen short recordings, sorted into `Stem`s. A stem has four levels (nobody about, the horde, the boss, The Static), the heat at which it starts and finishes coming in, how far back in the hall it stands, whether The Static may eat its notes, and how far it ducks for the kick. Levels move; the notes never stop, so stems cannot drift apart, and because a note rings over the end of a part the loop has no seam. A boss switches to the song's second part at the next bar line, and The Static on top of a boss to a third, which exists for nothing else: the riff a half step out of true and losing notes, the drone under it, scraps of the tune over it. Where the band was recorded in one piece the second and third parts are not written, and the tape itself suffers: it sags like everything else, one eighth in six is not on it any more (`Deck::bite`; never the first of a bar), and over a boss a rusty music box somewhere plays scraps of the tune (`score::SCRAPS`).

`Song::rests` is where on page one everybody holds his breath (only the Dark Moon does). The notes just leave the hole; whatever was recorded in one piece, the bed under the lullaby and the wind of the place, is told by the deck (`Deck::breath`: gone in a quarter of a second, back in a second and a half). With The Static in the room nobody stops for anything.

`Mood` is all the conductor sends: `heat` (from how many foes are close and how many there are at all: up in 1.4 s, down in 7), `boss`, `sour`, `hush` (a panel is open, the pause menu, being down), `pulse` and `fear`. `sour` is The Static: the tape runs 5 to 8 % slow and wavers, sometimes it is caught and dragged, a third of the frail notes are missing, everything loses its top, and the radio, the breathing and the heart come in.

A new world needs a `Tune`, a function in `score.rs`, and a row in `music::world_tune`, which does not compile without one. The game records only the title and the tunes in that table.

### 17.5 Levels

The three sliders are gains: master × music, master × effects, with 3 dB of make-up on the master so that the default (0.7, 1, 1) is a comfortable place to be. At the default the bands play at -30 LUFS with nobody about, -25 with a boss and -24 when The Static finds him; whole runs of the smoke's bot come to -23 to -26.5, and one that is nothing but a boss fight to -19 or -20. The limiter's ceiling is -1 dBFS; everything there is in one frame, over a boss, leans on it by 11 dB and does not clip.

### 17.6 Ears

- `astrobonk --render-audio <dir> [only]`: every take of every effect, every state of every score, gems, the heart, a scripted run on each world, a riot and a pile-up, through the real mixer, as WAV files, with a report (`report.txt`) and an exit code. It fails on a missing or silent sound, a click at either end, an offset, a clipped peak, a loop with a seam, two of hit/crit/kill/gem/hurt that sound alike, two takes that are the same recording, two different sounds that might be one, an effect a laptop's speakers would lose, an effect that matters and is buried by a band (a plain hit included), a danger cue that a riot swallows, with The Static in it or without, a band that falls silent when The Static finds the boss, a Dark Moon that never holds its breath, and a mixer that costs more than a quarter of a core. `only` narrows it to names that contain the word.
- `tools/dev/audio_sheet.py <dir>`: that directory as contact sheets of spectrograms and piano rolls.
- `astrobonk --headless N --tape <file.wav>`: the smoke's run as it would have sounded, in the game's own time.
- `astrobonk --dev --tape <file.wav>`: the same for a real run in a window, by the clock on the wall, no sound card needed, with a line in the session log every ten seconds of what was heard.
- `SOUND=1 tools/dev/film.sh <scene> <prefix>`: a scene of the real game with its sound, in step to the picture (`--film` with `--tape`, `audio::sound_film`).
- Every smoke run ends with a `SOUND OK` line and fails if the systems above were not heard. `music::self_check` plays the conductor a whole evening; `audio::self_check` has a joiner and a body go through theirs.

---

## 18. UI structure

Rewritten on 2026-12-26 for the face Act I gave the game. The header of each module says more than this section does; `src/ui/kit.rs` is the one to read before building anything.

### 18.1 Conventions

- **Everything is made of the kit** (`src/ui/kit.rs`): embroidered patches, label tape and cream paper, in Bevy UI built from code. `kit.tape`, `button`, `button_with`, `paper`, `slate`, `patch`, `print` (for reading, never under 13), `scrawl` (Milo in the margin), `punched`, `strip`, `key`, `marked_meter`, and `Tip` for whatever is said when something is pointed at. `kit.rs`, `stock.rs`, `patches.rs`, `typeface.rs` and `lettering.rs` draw all of it into memory at start-up. A patch is 128 pixels across in the atlas; where it has more than that on the screen it is drawn again at that size, by itself (`enlarge`). A picture of a material keeps clear of its own edge (a self-check looks), or it goes in steps when it lies at an angle.
- **Units.** Pages are laid out for 1280x720. `settings::full_ui_scale` multiplies the player's setting (0.75 to 1.5) by the size of the window, so 150 % is a page of 853x480 units on any screen. What does not fit is made smaller as a whole (`FitToScreen`, `fit_column`).
- **Motion** (`kit::Motion`) owns `UiTransform` and nothing else does. Layout is never animated, a text or a node is written only when it changes, and all of it goes by `Time<Real>` and by the accessibility settings.
- **Coming and going.** A page is laid out in `Update` and taken away there or at the end of the frame (`panels::clear_away`), before the kit's last touch in `PostUpdate` (`kit::LastTouch`: letters cut, numbers rolled, everything moved to its place). Whoever hangs something on a page that somebody else may take away goes after him, or lets go when it is gone (`queue_silenced`): children made for a parent that no longer stands lie in the top left corner until somebody quits.
- **Pressing.** Whatever can be pressed carries `Button` and `Tactile` (every button of the kit does). A full-screen node does NOT stop `Interaction` from reaching what lies under it (rule 12 in section 20), so whoever answers a page says whether it is the one on top. A key that has been answered is used up (`Acts::take`, `Acts::spend_all`), or the page underneath hears it too. Pages take nothing in the dark (`front::in_sight`).
- **Without a mouse** (`finger.rs`, `glove.rs`): an arrow key, a D-pad or a stick lays a finger on one of the buttons that are up, YES presses it, a hand on the mouse takes it away (a knock on the desk does not). It starts on the thing most people want (`First`) or where it was when the page was last up, and walks everywhere, the settings, the wardrobe and the chart included. A new page needs nothing done for it but a stop in `input::reach`. A question that comes up over a button leads the finger to its answer (`Finger::lead`); on the shelf whatever it is on is taken down to be read, YES leads it to the till, and an arrow back to that book (`LedFrom`). What it looks like, and why: `docs/PRESENTATION.md`, "Hands".
- **The key in a line** is the verb's name in brackets (`"[use] Open the chest"`), drawn by `caps` as the key it is on now, or as the button of the pad if that is what he has in his hand.
- **The radio keeps off everything** (`radio::room_for`): the strips go where the page has left room, and wait if it has left none. What a page's buttons and its fitted column take up is known; anything else to be read is marked with `ui::Taken`.
- **What lies over what** (`GlobalZIndex`): the picture of the world at the very back, HUD -2, damage numbers -1, the hurt vignette 5, level-up, chest and shop 10, pause 20, the JOIN card 30, a card in flight 40, settings 50, the radio 60, the finger 850, a `Tip` 900, the tape between two pages 8000, the iris and its note about 9000.

### 18.2 Pages

What a button of the front of house does is in `menus.rs` for all of them; the pages lay out and draw. `--dev --visit <stop>` photographs any page and `--autodrop --dev --tour <stop>` any state of a run (section 3.1b); `--window WxH` sets the size.

| Page | Module | What is on it | To look at it |
|---|---|---|---|
| Title | `title`, `logo` | LAUNCH; DAILY with today's name; HOST and JOIN CO-OP; TOMES with the silver, QUESTS with the count; SETTINGS, QUIT, the version; the TANK CAM. To a guest LAUNCH says WARDROBE and JOIN says LEAVE SESSION | `title`, `title:guest`, `title:quests` |
| JOIN card | `title::join_card`, `menus::join_addr_input`, `dial` | The address: digits, dots and the colon before a port, 21 characters, the last one marked so that typing replaces it; CTRL V takes the first address out of whatever was copied (`menus::address_in`), and somebody with a pad gets a label maker with twelve keys. What went wrong with the last try | `title:join`, `title:joinport` |
| Wardrobe | `wardrobe`, `cabin.rs` | Twelve suits on hooks, tried on as they are pointed at; the outline and the way to get it for one that is locked | `wardrobe:buzz`, `wardrobe:locked`, `wardrobe:daily` |
| Where to | `route`, `worlds.rs` | The road home: every world on it, a flag on each that is behind him, what waits there, and what is packed for him who starts further along. `MetaSave::is_open` says what can be set out for: up to the first he has not beaten | `where`, `where:mars`, `where:all` |
| Tomes | `shelf` | The books, what they cost, which four go along | `tomes`, `tomes:some` |
| How it went | `receipt` | REWOUND, SIGNAL CLEARED or HOME EARLY, what was won, the receipt, one big button. `CoopNote` says on it why a session ended | `results:won`, `lost`, `early`, `suits`, `guest`, `gone` |
| Settings | `settings` (the table), `console` (the panel), `hands` (its page HANDS) | GENERAL, DISPLAY, HANDS, FEEL, VISION, ASSIST. HANDS is every verb with its keys and its button: pick a line, press something. Each other setting is one row of `Setting`: its name, what it does if the name does not say it (`Setting::says`), its kind | `settings:vision` |
| Level-up, blessing, cache | `panels`, `cards`, `facts` | Up to four cards; REFRESH, BANISH and SKIP on a level-up. The numbers come from putting the real thing on a copy of the sheet; a weapon's lines are what its behaviour reads (`Behavior::many`, `bigger`), and `combat::volley_self_check` fires every weapon to see that they are | `cards`, `cards2`, `cards3`, `deal`, `banish` |
| Chest, shop | `panels` | What was in it and its price; Shady Guy's three offers | `chest`, `cursedchest`, `shop` |
| Pause | `panels`, `table` | The build as a kit on a table; BACK TO IT, SETTINGS and the way out, which asks once (`panels::ask`) | `pause` |

In co-op nothing but the player stops behind a page, and it says so (`panels::NOT_WAITING`). A man who goes down is let go of whatever he was bent over (`interact::let_go`); a hand of cards lies there again when he is up.

### 18.3 The HUD

`hud.rs` spawns it. Everything hugs an edge; the middle belongs to the planet.

| Where | What | Module |
|---|---|---|
| Top, middle | The clock, the world's name, the signal meter; under it the boss's plate and the radio | `hud`, `radio` |
| Top left | The squad: a visor, a name and a tube each | `coop_hud` |
| Top right | Bonks, gold, silver | `hud` |
| Bottom left | His face, the oxygen tube with the shield over it, power-ups | `visor`, `hud`, `chips` |
| Bottom, middle | The comet, what E would do here, the level on its patch over the XP tube | `hud`, `chips` |
| Bottom right | Weapons with pips and cooldowns, tomes, items | `tray` |
| Round the rim | What is over the horizon: what it is and how far | `markers` |
| In the world | Damage numbers: a pool of 64, one within 1.6 m joins the one before it | `numbers` |

While he is down in a squad, the way back up has the lower half to itself (`coop_hud::DownPanel`) and the tray steps aside. In large writing whatever is not needed behind a page goes (`hud::keep_panels_clear_of_hud`, `hide_mid_hud_under_panels`).

### 18.4 Controls

Every verb is a row of `input::TABLE`, and `input.rs` is the only file that reads a device (typing an address is typing,
and the `--dev` keys are nobody's business). Everybody else asks `Acts`. These are the keys as bought; all but the last six
rows can be changed on SETTINGS > HANDS.

| Keys | A pad | Verb | What it does | Asked in |
|---|---|---|---|---|
| W A S D | left stick, D-pad | `Walk` | move. A stick has a length, and so has the step | `player.rs` |
| mouse | right stick | `look` | look round | `player.rs`, `lean.rs` |
| Space | lower button, left trigger | `Jump` | jump; as he lands, hop on. Held, or PRESS ONCE | `player.rs` |
| Shift, Ctrl or C | right button, right trigger | `Slide` | slide; in the air, slam. The same | `player.rs` |
| Q, F, E | right bumper, upper button, left button | `Blink`, `Light`, `Use` | blink, lamp, use what is in front of him; E also answers a chest and shuts the shop | `player.rs`, `interact.rs`, `panels.rs` |
| Esc | menu | `Pause` | pause, and back. Esc always does | `panels.rs` |
| Enter | lower button | `Yes` | what the finger is on. Enter always does | `finger.rs` |
| Esc | right button | `Back` | back, or no. Esc always does | every page |
| 1 to 4 | (the finger) | `Card` | that one; 1 to 3 in the shop, and 1 and 2 at a chest once its card has turned over (0.5 s) | `panels.rs` |
| R, B, X | left button, upper button, left bumper | `Again`, `Ban`, `Skip` | refresh, banish, skip a level-up; `Again` rubs out on the label maker | `panels.rs`, `dial.rs` |
| Page Up; Tab, Page Down | left bumper; right bumper | `TabLeft`, `TabRight` | the pages of the settings (Shift+Tab goes back) | `settings.rs` |
| Space, Enter | menu | `Big` | the big gold button of the title, the wardrobe, the chart, the results. On the results whatever he jumps or slides with counts once the receipt is out | `menus.rs` |
| arrows | D-pad, stick | `Point` | the finger; to and fro on a line of the settings | `finger.rs`, `settings.rs` |
| any of `Jump`, `Big`, `Back` | | | the farewell: skip it, after 1.2 s | `director.rs` |
| F11, Alt+Enter | | `Screen` | window or whole screen | `screen.rs` |
| B, T | | | in a run, with `--dev`: the boss, now; the lessons from the top | `enemies.rs`, `tutorial.rs` |

A pad may be plugged in at any time and pulled out at any time (in a run the game pauses and says so); with two of them
it is the one that was touched last. What the motors do is `rumble.rs`, and none of it is called from the fight.

---

## 19. Performance notes and budgets

### 19.1 Targets and measurements

| Item | Value | Source |
|---|---|---|
| Design target (M1 exit) | 1,200 enemies at 60 fps on a mid GPU, sim tick decoupled from render | `GDD.md:1129` |
| Co-op target (M4 exit) | 2 players, full run stable at about 800 enemies over a home connection | `GDD.md:1131` |
| Measured, solo, release build | 165-190 fps while holding the 1,200 cap (level 25, 1,525 kills) | Session log of the 2026-09-26 playtest |
| Measured, crowd stream | About 3.9-4.6 KB/s per client at roughly 90 mobile enemies | Commit messages for Stages 4-6b; `PROJECT_STATUS.md:72-76` |
| Not measured | Frame time at the cap in co-op; host streaming cost at the cap; the terrain rebuild hitch; `SpatialHash` query cost; bandwidth at the cap; 3-4 players | |

Worst case for the crowd lane, if all 1,200 enemies sat in one client's 50 m near band: 1,200 × 6 B × 15 Hz ≈ 108 KB/s plus chunk headers, per client. The far-tier stride keeps the outer band cheap, but the record cap does not bound the near band (section 14.8).

### 19.2 Budgets built into the code

| Budget | Value | Where |
|---|---|---|
| Live enemies | `floor(1200 × P)`, P = 1 / 1.75 / 2.4 / 3.0 by party size; pots and bosses count; boss add rings bypass it | `src/config.rs:30`; `src/enemies.rs:568,592` |
| XP gems | 550, merged once a second (gold, silver, food piles are uncapped) | `src/config.rs:36`; `src/pickups.rs:375-404` |
| Damage numbers | Pool of 64, merged within 1.6 m | `src/config.rs:54`; `src/ui/numbers.rs:10-11` |
| Edge markers | Pool of 24 | `src/ui/hud.rs:89` |
| Crowd chunk | 1024 B payload (renet slice is 1200) | `src/config.rs:92` |
| Crowd rate | 15 Hz; boss lane 20 Hz; run snapshot 4 Hz; identity and build 2 Hz | Section 14 |
| Separation | At most 6 neighbours per enemy | `src/enemies.rs:1101-1103` |
| Weapon slots | 4 | `src/config.rs:51` |

### 19.3 Where the time goes

| Area | Cost | Where |
|---|---|---|
| Enemy rendering | One mesh per kind and ONE material for all of them; hit flashes, elites and wind-ups are bits in the `MeshTag`, so nothing ever leaves its batch. With a crowd of 1,000 the whole picture, world and all, is 10 multi-draw sets, and no mesh is drawn alone (`--bench`) | Section 16.7 |
| Crowd animation | In the vertex stage, which runs once per pass a body is in: main, prepass, the sun's two cascades and the flashlight. Far bodies, and those outside the picture, wear a mesh with fewer than half of the triangles | `pose()` in `src/horde.wgsl`; `horde::detail` |
| Spatial hash | Rebuilt every frame from every `Enemy` transform. `near()` probes a full cube of cells: 27 for separation (×1,200 enemies), 3,375 for each homing projectile, rocket and comet tail query (radius 14), 9,261 for a comet cash-out (radius 22). Clients pay this for cosmetic weapons too | `src/enemies.rs:180-205,473-481`; `src/combat.rs:610`; `src/comet.rs:62,97` |
| Weapon targeting | `nearest_enemy` scans every enemy per weapon per shot (40 m); chains scan per link; auras, melee and beams scan every enemy per tick | `src/combat.rs:177-194,432-451,259-281,305-325,823-835` |
| Enemy AI | Per enemy: nearest astronaut over all players, one `step_toward`, separation | `src/enemies.rs:1019-1121` |
| Host streaming | `stream_enemies` walks every enemy once per client per snapshot with an `acos`, so cost is O(clients × enemies) at 15 Hz | `src/netenemy.rs:304-369` |
| Terrain | Made once per session on a side thread; about a third of its eighty patches are this side of the horizon at a time | `src/ground.rs` |
| Scenery | Modelled on stage entry, on every core; 200,000 to 320,000 triangles in under a hundred regional meshes, of which a third are this side of the horizon | `src/scenery.rs` |
| Shadows | The sun plus one shadow-casting spotlight per astronaut rig (four players means four shadowed spotlights) | `src/player.rs:298-311` |
| Rig allocation | 8 meshes and 5 materials per astronaut spawn (every stage change respawns every astronaut); nothing is cached | `src/player.rs:183-313` |
| Particles | Not pooled: each burst spawns and despawns entities | `src/fx.rs:132-162` |
| Warnings on the ground | Every corner of a ring is a sounding of the land, a few hundred to a ring, every frame. Two bands that share a circle share its soundings (`Paper::slice`), and what is behind the world is not laid at all (`Bits::behind_the_world`): when every cap on the Dark Moon goes off, that is most of them | `src/peril.rs`; `src/bits.rs` |
| Spore clouds | Eight and a half thousand triangles each, and a dozen at once in a bloom: those behind the world are not drawn | `spore_visuals` in `src/gimmicks.rs` |
| Paint that changes | Whoever changes a tin of paint every frame has everything that wears it gone round every frame: section 20, no. 16 | `src/events/bloom/looks.rs`; `make_way` in `src/scenery.rs` |
| UI | `update_hud` rewrites 8 texts every frame even when unchanged | `src/ui/hud.rs:336-372` |
| Pickups | Idle pickups rewrite their transform every frame | `src/pickups.rs:197-202`; `src/netenemy.rs:755-760` |
| Replication | `push_net_transform`/`push_player_vitals` mark components changed every frame, so they are re-sent every tick | `src/net.rs:1178-1197` |
| Client upstream | One `PlayerInputMsg` per rendered frame (about 180 per second at 180 fps) | `src/net.rs:749-786` |
| Clock | Variable `dt` everywhere: simulation cost scales with frame rate, and nothing is decoupled from rendering | `src/main.rs:184-333` |

### 19.4 Practical advice

- Profile in the **release** build; the dev profile optimizes dependencies but not the game code.
- Watch `enemies=` in the session log and `SMOKE` progress lines; remember both include pots.
- If the crowd lane needs to shrink: lower `NET_ENEMY_HZ` (the proxy smoothing rate matches 15 Hz), tighten `NET_ENEMY_NEAR_ARC`, or apply the record cap to the near band.
- If frame time at the cap becomes a problem: cache the hash query results per frame for homing projectiles, restrict `near()` to a sphere, and pool particles.

---

## 20. Bevy 0.18 gotchas this project hit

| # | Gotcha | Where it bit / where it matters | What to do |
|---|---|---|---|
| 1 | **A system takes at most 16 parameters** (`impl_system_function` is implemented for 0-16 params, bevy_ecs 0.18.1 `system/function_system.rs:954`). Exceeding it is a compile error with an unhelpful trait message | At the cap: `interact_system` (16, `src/interact.rs:394-411`). Bundled with tuples to fit: `main_menu_input` (14 with a 5-tuple; it was 18 before the `MenuBtn` enum and the tuple, `DEVLOG.md:84-85`, `src/ui/menus.rs:216-238`), `netenemy::log_stream_stats` (14 with a 6-tuple, `src/netenemy.rs:1269-1292`). Near it: `choice_input`, `shop_panel`, `stage_transition`, `comet_system` (13 each) | Bundle parameters into a tuple (a tuple is one parameter and may itself hold 16), as done at `src/interact.rs:402`, `src/netenemy.rs:784`, `src/playlog.rs:93-98`; merge marker components into one enum component (`MenuBtn`); or split the system. `interact_system` must be split before it can grow |
| 2 | **A `ParamSet` holds at most 8 parameters** (`impl_param_set` for 1-8, `system/system_param.rs:748`) | `update_hud`'s text `ParamSet` has exactly 8 queries (`src/ui/hud.rs:319-328`) | Adding a ninth HUD text needs a second `ParamSet`, disjoint queries with `Without<...>` filters, or one query over an enum marker |
| 3 | **B0001 query conflicts.** Two queries in one system that can touch the same component mutably on overlapping archetypes panic at startup (Bevy error B0001) | Enemies and astronauts both have `Transform`: every enemy query with `&mut Transform` needs the player query to exclude it (`Without<Enemy>` or `Without<Player>`), e.g. `src/enemies.rs:1023-1027,1201-1203,1333-1335,1527-1528,1613-1614`; the worm needed a `ParamSet` for head `&Transform` versus segment `&mut Transform` (`src/enemies.rs:946-950`, `DEVLOG.md:266-267`); the camera query excludes the player (`src/player.rs:755-756`) | Add explicit `Without<>` filters or use a `ParamSet`. Better, snapshot the other side into a `Vec` before the mutable loop (`AstronautSnap`, `src/player.rs:44-53`), which also avoids re-querying per enemy |
| 4 | **Cursor options are a component.** In 0.18 grab mode and visibility live in a `CursorOptions` component on the window entity, not in `Window` fields | `cursor_control` (`src/player.rs:827-839`) | Query `&mut CursorOptions` with `With<PrimaryWindow>` |
| 5 | **A missing non-`Option` `Res` panics.** Parameter validation fails as "invalid" (`system/system_param.rs:780-797`) and the default error handler is `panic` (`error/handler.rs:114-125`); the game never installs another handler | `CurrentPlanet` does not exist until the first `enter_run`, so `stream_enemies` (`src/netenemy.rs:284`) can panic when hosting before any run (H7). Also: `EntityCommands::insert` on a despawned entity panics (the `stream_pickups` race) | Take `Option<Res<T>>` for anything not inserted at startup, as the client chain, seating and `play_sfx` do; or insert a default resource at startup; or gate the system on the state that guarantees it |
| 6 | **Events are "messages".** 0.18 renamed buffered events: `#[derive(Message)]`, `MessageWriter`, `MessageReader`, `app.add_message::<T>()`. They are double-buffered | `src/messages.rs`; `src/main.rs:113-118` | Readers must tolerate stale entity ids (`src/combat.rs:985-988`). Any message a system writes must be registered in both the real and the headless app |
| 7 | **Commands are deferred.** A component inserted with `Commands` is not visible to queries until the next sync point | Net id bookkeeping duplicated ids until it tracked only entities that already carry the component (`src/netenemy.rs:251-257,639-641`) | Track state from what exists, never from what you just queued |
| 8 | **State hooks run in order.** `OnExit` commands are applied before `OnEnter` of the next state | `StageScoped` astronauts are already gone in `OnEnter(Results)`, which is the cause of H1 | Copy anything needed at results time into a resource before leaving `InRun` |
| 9 | **`Res<Time>` in `Update` is virtual time, and so is `on_timer`.** Pausing `Time<Virtual>` stops them | Every net timer stops during a host panel (6.3) | Use `Res<Time<Real>>` for anything that must run while paused |
| 10 | **A `Decodable` is decoded on the audio thread, and only if there is one.** `Decodable::decoder()` runs on the first frame with a sound card and never without, so nothing the game needs may depend on it | `src/audio.rs` (`Broadcast`, `Rack`) | What it returns runs on the sound card's own thread: never block in it, never take a lock the game holds |
| 11 | **Moved or renamed APIs used here** | `bevy::post_process::bloom::Bloom`, `bevy::render::view::Hdr` (`src/main.rs:29,31`); `TransformSystems::Propagate` (`src/main.rs:317`); the `GlobalAmbientLight` resource (`src/main.rs:81`); `bevy::mesh::{Indices, PrimitiveTopology}`, `bevy::asset::RenderAssetUsages` (`src/planet.rs:6-7`); `despawn_related::<Children>()` (`src/ui/hud.rs:398`); `BorderColor::all(...)` (e.g. `src/ui/hud.rs:103`) and `border_radius` inside `Node` (`src/ui/mod.rs:43-52`); `Pickable::IGNORE` (`src/ui/hud.rs:72`); `EntityCommands::insert_if` (`src/player.rs:172`) | Check the 0.18 migration guide before copying older Bevy snippets |
| 12 | **UI interaction passes through overlays.** A full-screen node does not stop `Interaction` reaching buttons underneath | Join overlay click-through made one window both host and join (`src/ui/menus.rs:245-250`); the settings overlay still lets clicks through to the main menu | Guard handlers with the overlay's open flag, or give the overlay a blocking focus policy |
| 13 | **replicon on a listen server** | `SendTargets::All` also delivers to the host's own queue; a non-independent server message to a not-yet-authorized client is dropped; there is no local-client-id API (`src/net.rs:79-87,470-477`) | Use `CLIENTS_ONLY`/`Single`; mark stateless messages independent; send identity explicitly and repeatedly |
| 14 | **`std::collections::HashMap` iteration order is random per process** (it uses `RandomState`; `bevy::platform::collections::HashMap` uses a fixed-seed hasher instead) | Not a live determinism bug today: `SpatialHash` only does keyed lookups, and the netenemy id maps are `bevy::platform` collections (`src/netenemy.rs:44`). The one std map the simulation iterates is `want_drones` in `weapon_fire` (`src/combat.rs:232,533`), which only orders drone spawns | Do not iterate a std map where order matters; use `bevy::platform` collections, a `BTreeMap` or a sorted `Vec` |
| 15 | **Debug builds check integer overflow** | The crater-width hash panicked in dev until it used `wrapping_mul` (`src/sphere.rs:97`, `DEVLOG.md:332`) | Use `wrapping_*` in every hash |
| 16 | **`Assets::get_mut` on a material reaches everything that wears it.** The engine marks the `Mesh3d` of each of them as changed: its box is measured again (every corner of it, if the mesh is still in the processor's memory), it goes on the GPU's list again, and it is looked up again in every view | A spore bloom used to tell the Dark Moon's ground and furniture every frame how bright they were; the rock's tin is still told every frame where he is, on every world, while something stands in front of him (`scenery::make_way`) | Tell a tin that much of a world wears when something begins, and let the shader go by `globals.time` from there (`life.wgsl`). Build what never changes with `RenderAssetUsages::RENDER_WORLD`: then its box is remembered, and its corners are in memory once |

---

## 21. How to add content and systems (step by step)

General rules for every change: never rename or reorder an enum variant that is saved (section 13.4) or sent (section 14.3); add every new simulation system to **both** `src/main.rs` and `src/headless.rs`; bump `PROTOCOL_ID` (`src/net.rs:36`) whenever a wire type or an enum it carries changes; run the four smoke paths (section 4.5) before committing. In the steps below, a bare `:line` refers to the file named at the start of that step (or of the previous step).

### 21.1 Add a weapon

1. `src/content/weapons.rs`: add a `WeaponKind` variant (`:6-43`). Append; do not reorder.
2. Add its `WeaponDef` arm in `def()` (`:100-491`): `name`, `desc`, `damage`, `cooldown` (orbit weapons use 0; aura weapons use it as the tick interval), base `projectiles`, `behavior` (one of the nine `Behavior` variants, `:46-65`), `color`, `evolves_to`, `evo_item`.
3. For a base weapon, add it to `WeaponKind::BASE` (`:81-98`) and update the array length. `BASE` drives NEW-weapon cards (`src/run.rs:530-536`), catalyst hints (`src/content/weapons.rs:512-517`) and `is_evolution` (`src/content/weapons.rs:507-509`).
4. For an evolution pair, add the evolved variant too, with `evolves_to: None, evo_item: None`, and point the base weapon's `evolves_to`/`evo_item` at it and at an existing item (an item may catalyse several weapons). The Evolve card then appears on its own once the base is level 7 and the item is owned (`src/run.rs:371-384`).
5. `src/combat.rs:37-70`: add **both** variants to the list in `setup_weapon_assets`. This is required: `weapon_fire` indexes `assets.mats[&kind]` (and `aura_mats` for auras), and a missing key panics on the first shot.
6. Make it obtainable: start-unlocked by adding it to `MetaSave::default` (`src/save.rs:65-79`; `migrate` adds it to old saves), a quest `Reward::UnlockWeapon` (21.6), or a hero's starting `weapon` (starting weapons need no unlock).
7. Only if no existing behaviour fits: add a `Behavior` variant, handle it in both matches of `weapon_fire` (the early one handles `Orbit`/`Aura`; the main one at `src/combat.rs:304-500` must get an arm), put any new component and its update system into chain E (`src/main.rs:215-228`) and into `src/headless.rs:268-284`, give spawned entities an `owner` and `StageScoped`, and write `HitMsg { source: Some(owner), .. }`.
8. Co-op: `WeaponKind` travels inside `PlayerBuildMsg`, so bump `PROTOCOL_ID`. Clients fire it cosmetically with no extra work.
9. Verify: `cargo build`; `--headless 2400 --hero <a hero that starts with it>`; play it.

### 21.2 Add an item

1. `src/content/items.rs`: add an `ItemKind` variant (`:6-29`), add it to `ALL` (`:41-64`, update the length), and add its `ItemDef` arm (`:66-247`): `name`, `desc`, `rarity`, `boosts: &[(StatKind, per-stack value)]`, `max_stacks`.
2. If it only boosts existing stats, you are done: items reach gameplay only through `recompute_stats` (`src/run.rs:260-265`), and the item automatically joins level-up cards, chests, shops, the Moai and shrine blessings (they all iterate `ItemKind::ALL`).
3. For a new stat: add a `StatKind` variant (`src/stats.rs:7-35`), a `Stats` field (`:38-66`), its default (`:68-100`), an `apply` arm (`:103-134`) and a `label` arm (`:148-179`); then read the field where it should act. `Stats` travels in `PlayerBuildMsg`, so bump `PROTOCOL_ID`.
4. To make it an evolution catalyst, set a base weapon's `evo_item`; the "Evo catalyst" line appears on cards automatically (`src/run.rs:499-507`).
5. Behavioural items (procs, on-kill, conditionals) have no hook system yet. Add code where the effect happens and read `PlayerState::item_count`. On the host a peer's `items` list is stale (build sync sends derived `Stats` only), so a behavioural item needs its own field in `PlayerBuildMsg`.
6. Items are not saved, so there is no save impact.

### 21.3 Add a hero

1. `src/content/characters.rs`: add an `AstronautKind` variant (`:6-20`), add it to `ALL` (`:52-65`, update the length), add its `AstronautDef` arm (`:67-215`: `name`, `agency`, `desc`, starting `weapon`, `passive`, `passive_desc`, `suit`, `visor` colours, `unlock_desc`), a `from_name` arm for `--hero` (`:218-235`), and decide `starts_unlocked` (`:239-244`).
2. A flat passive reuses a `Passive` variant (`:23-36`). A new variant needs an arm in `recompute_stats` (`src/run.rs:247-259`; the match is exhaustive).
3. A mechanic passive is a branch keyed on `character` in the relevant `PlayerState` accessor (`attack_speed`, `damage_mult`, `crit_chance`, `aura_scale`, `effective_armor_fraction`, `move_speed_mult`, `src/run.rs:278-337`) or in the system concerned (Yuki's slide, `src/player.rs:495-497`; Fortuna's refresh, `src/ui/panels.rs:117,192-196`). The host evaluates these for peers from `PlayerBuildMsg.character`.
4. Unlock it through `starts_unlocked` (then `migrate` adds it to every old save and can never take it away) or a quest `Reward::UnlockChar`.
5. Hero select lists `ALL` automatically (`src/ui/menus.rs:426`).
6. Co-op: `AstronautKind` travels in `PlayerBuildMsg`, so bump `PROTOCOL_ID`. Teammate rig colours come from `ALL[pid % len]` (`src/remote.rs:85`) and shift when the list grows.
7. Verify: `--headless 2400 --hero <name>`.

### 21.4 Add an enemy

1. `src/content/enemies.rs`: add an `EnemyKind` variant (`:4-14`), its `EnemyDef` arm (`:40-152`: `hp`, `speed`, contact `damage`, `xp`, `scale`, `color`, `hover` (> 0 makes a flier), `standoff` (> 0 makes it hold that arc and strafe)), and add it to the `mix()` windows (`:155-167`).
2. `src/horde/cast.rs`: a model function and a `Manner` row for it (`model` and `manner` are exhaustive matches, so the compiler asks). Tag its limbs (`set_limb`), give it eyes, say how it carries itself; `--dev --gallery horde:YourKind,horde-run:YourKind,horde-cut` shows it. `horde::self_check` holds it to its budget. Add per-kind attack components in `spawn_enemy`, and what gives its attack away in `horde::act`.
3. A special attack is a new component plus a system that snapshots living astronauts first (`AstronautSnap`), targets with `nearest_astronaut`, writes `PlayerHitMsg { victim, .. }`, and spawns hazards with the existing `EnemyProjectile`, `Telegraph` or `MortarShell` components (then they stream to clients with no extra code). Register it in chain D (`src/main.rs:185-214`) with `.run_if(net::is_simulating)` and in `src/headless.rs:246-267`. A ranged attack should respect `DustStorm.player_inside`.
4. A special hop belongs to `animate_crowd` and has to be taken back out in `simulated_bob` (`horde.wgsl`); everything else about how it moves is its `Manner`.
5. Co-op: add it to `kind_code` (exhaustive, so the compiler reminds you) **and** `kind_from_code`, which silently falls back to Shambler (`src/netenemy.rs:1039-1064`). Keep `scale × 1.65 × 1.1 ≤ 3.25`, the range of the spawn descriptor's scale byte (`src/netenemy.rs:351,1119`). A new hazard type needs a `HazardEvent` variant plus `stream_hazards` and `receive_hazards` arms. Bump `PROTOCOL_ID`.
6. Verify: `--headless 1200 --fast-boss` (the full late-game mix) and `--headless 2400`.

### 21.5 Add a planet

1. `src/content/planets.rs`: add a `PlanetKind` variant, add it to `ALL`, and fill in every table the compiler then asks for: `def` (radius, sun, ambient, pots, plants), `look` (ink, night, grade), `daylight` (what white looks like in its sun: measure it in a photo), `paint` (its sky) and `ground_paint` (its four tones). Then its shape in `relief.rs` (what the ground does, and which way its face looks), its things in `scenery/plan.rs` (a handful of landmarks by hand, the rest strewn) and their models in a `scenery/` module of its own. Look at it with `--photo` (docs/PRESENTATION.md).
2. A file of its own in `src/worlds/` (look at `pebble.rs`): its radius, gravity, camera, crowd and size of enemies, the lay of its land, what stands on it, its look, its sky, its ground and its horde. The tables above only point there.
3. A row in `content/journey.rs`, where it comes on the road: clock, two mini-bosses, boss, what he leaves behind. The menus, the chart, the save, the director and the door ask that table.
4. How he moves on it, if not as everywhere: the `gait` in that row (`gait.rs`, section 6.5).
5. What its sky does twice a stage is two rows in `events::ROWS` (section 11.15, "A new one"). A world with none has none; with one it has the same one twice.
6. What it sounds like: a tune in `score/road.rs` and its row in `music::world_tune`.
7. Co-op: the codes on the wire are the order of `PlanetKind::ALL` (append, never reorder), and `NET_ENEMY_INTEREST_IN`/`OUT` have a column per world; keep OUT below `NET_ENEMY_RANGE` (128 m). There is no protocol number to bump: it is a hash of the source.
8. Save: `PlanetKind` names are stored in `counters.beaten`, `counters.doors` and `unlocked_planets`; never rename.
9. Verify: `--headless 1` (the tables), `--headless 2400 --planet <new>`, `--feel --planet <new>`, `--journey`, `--photo` in a window, and two windows with `--netlog --stagenow` and equal `layout_sum`.

### 21.6 Add a quest

1. `src/content/quests.rs`: add a `QuestKind` variant (`:7-24`), add it to `ALL` (`:43-60`, update the length), and add its `QuestDef` arm (`:62-83`): `name`, `desc`, `rewards` (`Silver(n)`, `UnlockChar`, `UnlockWeapon`, `UnlockPlanet`, `TomeSlot`).
2. `src/save.rs`: add its condition in `quest_met` (`:185-206`, exhaustive) and, for a counted quest, an arm in `quest_progress` (`:225-239`) so the quest list shows "(a/b)".
3. If it needs a new lifetime counter: **first add `#[serde(default)]` to `Counters`** (`src/save.rs:14`), or every existing save fails to parse and resets. Then add the field to `Counters`, add a per-run counter to `RunState` (`src/run.rs:101-133`, initialised in `new`), increment it in the host-side system where the event happens, and bank it in `bank_results` (`src/director.rs:283-294`).
4. Rewards are applied once by `apply_reward` (`src/save.rs:208-222`). Quests are checked only when a run is banked, never on clients.
5. The quest list iterates `ALL` automatically (`src/ui/menus.rs:399-411`); newly completed quests appear on the results screen.
6. Save: `QuestKind` names are stored in `quests_done`; never rename.

### 21.7 Add a simulation system

1. Put it in the right set in `src/main.rs` (section 7.2) and chain it if it depends on order within the frame.
2. If it changes world state, deals damage, rolls loot, changes `RunState` counters or writes the save, gate it `.run_if(net::is_simulating)`.
3. Mirror it in `src/headless.rs:246-301`.
4. Iterate every astronaut; use `.single()` with `With<LocalPlayer>` only for per-machine presentation.
5. Return early when `dt <= 0` (paused).
6. Snapshot astronauts before any `&mut` loop over enemies; add `Without<>` filters for any overlapping `Transform` access.
7. Give spawned entities `StageScoped`; use `Option<Res<CurrentPlanet>>` if it can run outside a run.
8. Count its parameters (16 maximum).
9. If clients need to see what it spawns, reuse a streamed component or add a lane (14.20).

### 21.8 Add a UI element or panel

- HUD element: a marker component in `src/ui/hud.rs`, spawned in `spawn_hud` with `Pickable::IGNORE` if it is not clickable, updated by a **new** system (the `update_hud` `ParamSet` is full).
- Modal panel: a resource with an `open` flag; open it by setting `RunPhase::Modal`; a `*_panel` system in set J that builds its tree (`GlobalZIndex(10)`), handles keys and clicks, and restores `RunPhase::Playing` on close; clear it in `clear_panels` (`src/main.rs:523-536`); make `dev_autopick` and the headless bot close it; beware E and Esc being handled twice.
- Menu button: add a `MenuBtn` variant and handle it in `main_menu_input` rather than adding a query (the system is near the parameter cap).

---

## 22. Known defects index

Confirmed by reading the code at `99d012f` (an independent audit, then re-checked for this document). Items marked *live* were also seen in a real session log; the rest are *code-derived*. IDs are stable so plans and commits can refer to them, and they match `docs/KNOWN_ISSUES.md`, which has the full write-up, repro and suggested fix for each (and numbers the low items individually).

### 22.1 High

| ID | Defect | Where | Notes |
|---|---|---|---|
| H1 | `bank_results` reads the local `PlayerState` after `OnExit(InRun)` despawned it, so level falls back to 1 and gold to 0: `best_level` stays 1, Results shows LEVEL 1 / GOLD 0, the payout loses its level term, and the Level20 quest is impossible (*live*) | `src/director.rs:274-280`; `src/main.rs:141-155` | Copy level and gold into a resource before leaving `InRun` (victory, death and abandon paths) |
| H2 | Taking a chest never increments `run.chest_opens` or `run.chests_opened`: the chest price never grows and Chests10 (and its RocketPod unlock) can never complete (*live*) | `src/ui/panels.rs:341-361`; `src/run.rs:121,124` | Regression from the co-op Stage 1 split (`35db5ff`) |
| H3 | Evolving never increments `run.evolves`; EvolveWeapon can never complete | `src/run.rs:608-617`; `src/ui/panels.rs:233-238` | Same regression |
| H4 | The host latches a peer's jump, slide and interact bits forever | `src/net.rs:1011-1013` | See 14.14 |
| H5 | The client's predicted astronaut is never reconciled with the host's copy, and they start 3.5 m apart | `src/main.rs:435`; `src/netenemy.rs:809-820`; `src/net.rs:920-931` | See 14.14 |
| H6 | A host panel or pause longer than 2 s makes the joiner's current horde permanently invisible (the client reaps unseen proxies; the host still believes they are resident and sends only updates) | `src/fx.rs:47-59`; `src/netenemy.rs:291-296,1177-1185,1238-1242` | `--autopick` hid it in every test |
| H7 | Hosting before any run in the process should panic: `stream_enemies` needs a `CurrentPlanet` that does not exist yet | `src/netenemy.rs:284`; `src/main.rs:446` | *Code-derived*. Use `Option<Res<CurrentPlanet>>` |
| H8 | A joiner who connects while the host is in its menus builds the wrong world, and no rebuild triggers when the host starts at stage 0 | `src/net.rs:394-399,531-533`; `src/main.rs:373` | Gate the snapshot on `InRun`, or rebuild on a seed/chain change |
| H9 | No run-end signal reaches clients; a client stays in `InRun` on an emptied planet | `src/net.rs:99-119`; `src/main.rs:151,284-285` | |
| H10 | Anubot's Verdict Beam and the Beamer aim line are invisible on clients, which still take their damage | `src/netenemy.rs:881-882,910-917,480-516` | The beam angle and state already stream |

### 22.2 Medium

| ID | Defect | Where |
|---|---|---|
| M1 | Interactable layout RNG can desync between machines (Shady Guy stock rolls consume a sheet-dependent number of draws) | `src/interact.rs:147,241-249`; section 12.3 |
| M2 | All 8 interactables are host-only and LocalPlayer-only and read E from the keyboard; shrine blessings go only to the host; the Magnet shrine pulls every pickup to the host | `src/main.rs:232-235`; `src/interact.rs:341,375,398,404,461,490-496` |
| M3 | (gone: the way out is a place of the world, `door::stands`, and every machine stands it up itself) | `src/door.rs` |
| M4 | Host panels, pause and hitstop freeze the world and every net timer for everyone; a charge ring completed by a peer opens a panel on the host | `src/fx.rs:27-59`; `src/interact.rs:375-386` |
| M5 | A joiner cannot pick a hero on a fresh launch; the host seats peers with the host's hero until the first build message | `src/main.rs:386-391,435`; `src/net.rs:928` |
| M6 | A joiner's powerups never expire (Speed stays ×1.5 in prediction; Magnet stays ×40) | `src/net.rs:728-731`; `src/player.rs:864-873` |
| M7 | A joiner earns no silver, counters or quest progress from co-op (intentional for now) | `src/main.rs:148-151` |
| M8 | Crowd spawn descriptors are unreliable with no acknowledgement; a lost chunk leaves enemies invisible until they re-enter interest | `src/net.rs:387`; `src/netenemy.rs:402-404` |
| M9 | `DustStorm.player_inside` tracks only the host's local player but silences ranged enemies against everyone; joiners never see the storm | `src/events_world.rs:109-117`; `src/enemies.rs:1284,1342-1350,1456` |
| M10 | `DustStorm` is never reset; on a second Mars visit in one session storms blow with no dome drawn | `src/events_world.rs:62-82`; `src/main.rs:406-449` |
| M11 | The Comet Combo exists only for the host's local player | `src/comet.rs:42,54`; `src/main.rs:249-254` |
| M12 | meshkit box sides, cylinders and cones appear wound clockwise from outside (inside-out shading under back-face culling; unobserved) | `src/meshkit.rs:44-51,83-116,126-153` |
| M13 | `Counters` lacks `#[serde(default)]`; any schema change resets the save; the write is not atomic and keeps no backup | `src/save.rs:14,118-121,154` |
| M14 | The DEV key B (boss summon) ships ungated: a progression shortcut in solo, an inert boss on a client | `src/enemies.rs:913-936`; `src/main.rs:244` |
| M15 | A teammate downed at the teleporter stays downed on every later stage; there is no revive | `src/director.rs:183-186,220-224` |
| M16 | Spawn slope and HP scaling are far from the GDD (about 15× the GDD's spawn slope; see 11.3) | `src/enemies.rs:570-576`; `src/content/enemies.rs:238-243` |
| M17 | (gone: the minutes before a world count on it, `run::scaling`) | `src/run/scaling.rs` |
| M18 | `SpatialHash::near` scans full cubes of cells (3,375 per homing projectile per frame, 9,261 per comet cash-out) | `src/enemies.rs:190-204`; `src/combat.rs:607-618` |
| M19 | ABANDON RUN leaves the PAUSED overlay (buttons included) over Results and the main menu until the next run | `src/ui/panels.rs:577-585`; `src/main.rs:523-536` |
| M20 | The HOSTING / LAN-address note is written in the same click that leaves the main menu, so it is never seen | `src/ui/menus.rs:265-270,164` |
| M21 | A failed or unreachable join cannot be retried without restarting (role set before the handshake; `disconnect` never called) | `src/net.rs:1124-1126,1133`; `src/ui/menus.rs:749-752` |
| M22 | Edge markers are missing for over-the-horizon targets that still project inside the viewport (no occlusion test) | `src/ui/hud.rs:488-499` |
| M23 | Joiner feedback is thin: no damage numbers, no hurt vignette (i-frames are not copied), no boss/Static banners or roar, no proxy hit-flash material | `src/ui/hud.rs:380`; `src/net.rs:592-593`; `src/netenemy.rs:1133-1159` |

### 22.3 Low (grouped)

| Area | Defects |
|---|---|
| Movement | W+Space hopping and sliding both reach the 2.1× cap (`src/player.rs:434-453`); jump and slide are sent only on the pressed frame over an unreliable channel (`src/player.rs:411-412`; `src/net.rs:352`); `player_input` and `player_physics` are unordered; coyote time is dead logic; `InputIntent.forward` and `.interact` are never read |
| World | `PlanetDef.sky` and `meteor_showers` unused and no `ClearColor` set; an interactable can spawn inside a boulder (`src/interact.rs:124-132`); the terrain rebuilds synchronously per stage; each rig allocates 8 meshes, 5 materials and a shadowed spotlight; Craterpillar Jr looks different on host and client (`src/enemies.rs:649-655` vs `src/netenemy.rs:923-926`); boss proxies have `max_hp` 1 so the boss-bar choice is arbitrary on clients (`src/ui/hud.rs:576-580`); buried burrowers can be hit by projectiles, drones and the comet |
| Combat | Owning any cryo weapon adds +0.25 slow to every hit and the per-weapon `slow` values are unused (`src/combat.rs:277,894-902,930-932`); the aura bubble understates the damage radius (`src/combat.rs:571,851` vs `src/combat.rs:260-265`); pots and bosses use cap slots; downed astronauts still count for party scale, spawn anchors, the boss centroid and charge rings, and still absorb enemy shots; boss HP has no party scaling and add rings bypass the cap; the record cap does not bound spawn or near-band records |
| Economy | Joiner gold ignores `gold_gain`; `greed_stacks` is not in `RunSnapMsg`; chests and the shop ignore `max_stacks`; the microwave is spent when nothing fits; `roll_item`'s fallback ignores bans (`src/interact.rs:104-110`); `static_secs_best` counts only the last stage; tutorial line 6 promises a chest drop that never happens and line 4 says "Shift"; Lady Fortuna's refreshes are unlimited; S is both "back" and "skip"; Shield, EliteDamage, Knockback and SilverGain are granted by nothing; gold, silver and food piles are uncapped |
| Netcode | A pickup collected in the frame it is first streamed can leave a ghost gem or panic on insert (`src/netenemy.rs:612-648`); `RunSnapMsg` is unordered with no sequence number; after the first run the host re-seats peers in Results and menus; ABANDON on a joiner leaves it dead until the host's next stage change; LAUNCH and DAILY are not blocked for a client; there is no teammate HP display; `push_net_transform` marks changes every frame; `PlayerInputMsg` is sent every rendered frame; `ClientResidency` leaks per departed client (`src/netenemy.rs:314`); the `u16` pickup id wraps without a collision check (`src/netenemy.rs:613`); `PROTOCOL_ID` has not been bumped since Stage 4; session log names have one-second resolution and seating is not logged |
| UI | `update_weapon_row` only watches weapons, so item changes and new runs with the same weapons show a stale tray (`src/ui/hud.rs:388-396`); E and Esc can be handled twice across panels; clicks pass through the settings overlay to the main menu (tome purchases included); `Selected.daily` can leak into a later HOST CO-OP run (`src/ui/menus.rs:258-271,286`); `button_hover` overwrites custom button colours; the main menu's SILVER header is static and a remembered `MenuTab` opens with an empty side panel; on clients shrine markers never clear and there is no teleporter marker |
| Dev and debt | T replays the tutorial in shipping builds; Mars and all six recruits start unlocked (re-gating needs a removal migration); the dev CLI ships in release and re-scans arguments every frame; the headless app duplicates the system list and its summary query is unfiltered (`src/headless.rs:317`); `--fast-boss` spawns both minibosses and the boss almost together; dead code (`Joint.lag`, `sphere::surface_radius`, `net::disconnect`, unqueried markers); `MetaSave` is cloned just to call `recompute_stats`; the Dark Moon reuses Anubot and only Mars has a planet event |

---

## Appendix A: tuning constants (`src/config.rs`)

| Constant | Value | Used for |
|---|---|---|
| `PLAYER_RUN_SPEED` | 8.5 m/s | Base run speed; also the gait normaliser |
| `PLAYER_ACCEL` | 55 m/s² | Acceleration with input |
| `PLAYER_FRICTION` | 38 m/s² | Deceleration without input |
| `PLAYER_AIR_CONTROL` | 0.35 | Acceleration factor in the air |
| `PLAYER_JUMP_VEL` | 8.0 m/s | Jump velocity (× √jump_height) |
| `PLAYER_GRAVITY` | 22 m/s² | Radial gravity |
| `PLAYER_HEIGHT` | 1.7 m | Transform offset and spawn height |
| `PLAYER_RADIUS` | 0.45 m | Prop collision and contact reach |
| `SLIDE_BOOST` | 1.65 | Slide speed multiplier |
| `SLIDE_TIME` | 0.85 s | Slide duration |
| `SLIDE_COOLDOWN` | 1.1 s | Between slides |
| `BHOP_WINDOW` | 0.16 s | After landing, speed is kept and friction skipped |
| `SPEED_HARD_CAP` | 2.1 | × run speed, the absolute cap |
| `CAM_DISTANCE` | 7.5 m | Chase distance |
| `CAM_HEIGHT` | 3.2 | Height term (×0.4) |
| `CAM_STIFFNESS` | 14 | Camera easing rate |
| `REMOTE_SMOOTH_RATE` | 14 | Teammate rig easing rate |
| `REMOTE_SNAP_ARC` | 8 m | Teammate rig snap distance |
| `CAM_SENS` | 0.0032 rad per unit of mouse motion | Mouse sensitivity (× the sensitivity setting) |
| `ENEMY_CAP` | 1200 | Live enemies per party-scale unit |
| `ENEMY_SEPARATION_CELL` | 2.2 m | Spatial hash cell and separation query radius |
| `SPAWN_ARC_MIN` / `MAX` | 42 / 58 m | Spawn distance band (over the horizon) |
| `CONTACT_TICK` | 0.5 s | Between contact hits from one enemy |
| `GEM_CAP` | 550 | XP gems before merging |
| `PICKUP_BASE_RANGE` | 3.2 m | Pickup radius (× pickup_range) |
| `PICKUP_FLY_SPEED` | 26 m/s | Pickup flight (cap is ×1.8) |
| `journey::STOPS` | 600, 540, 360, 480, 540 | How long each world lasts, in seconds (`content/journey.rs`) |
| `MINIBOSS_SHARES` | [0.70, 0.20] | How much of the clock is left when the two mini-bosses come |
| `BOSS_SHARE` | 0.15 | How much is left when the boss comes by himself |
| `XP_BASE` / `XP_PER_LEVEL` / `XP_QUAD` | 6 / 3.4 / 0.18 | XP curve |
| `CHEST_BASE_COST` / `CHEST_COST_GROWTH` | 25 / 1.75 | Chest price (growth unused, H2) |
| `WEAPON_SLOTS` | 4 | Weapon slots |
| `MAX_WEAPON_LEVEL` | 7 | Weapon level cap and evolution threshold |
| `DAMAGE_NUMBER_POOL` | 64 | Damage number pool |
| `INTERACT_RANGE` | 3.0 m | Interaction range (+1.5 in `interact_system`) |
| `WAKE_RADIUS` | 14 m | Comet tail radius |
| `COMET_MIN_TAIL` | 8 | Tail needed to charge |
| `COMET_CHARGE_GOAL` | 900 | Charge to cash out |
| `COMET_RADIUS` | 22 m | Cash-out radius |
| `COMET_GRACE` | 0.7 s | Tail dip allowed |
| `SAVE_DIR` / `SAVE_FILE` | `astrobonk` / `save.json` | Save and log location |
| `NET_ENEMY_RANGE` | 128 m | Quantization half-range |
| `NET_ENEMY_HZ` | 15 | Crowd snapshot rate |
| `NET_ENEMY_NEAR_ARC` | 50 m | Every-snapshot band |
| `NET_ENEMY_INTEREST_IN` | [95, 110, 82] m | Interest entry (Moon, Mars, Dark Moon) |
| `NET_ENEMY_INTEREST_OUT` | [107, 122, 93] m | Interest exit |
| `NET_ENEMY_MAX_RECORDS` | 1200 | Far-tier record budget |
| `NET_ENEMY_CHUNK_BYTES` | 1024 | Chunk payload limit |
| `NET_ENEMY_SMOOTH_RATE` | 12 | Proxy easing rate |
| `NET_ENEMY_SNAP_ARC` | 12 m | Proxy snap distance |
| `NET_ENEMY_GRACE` | 2 s | Unseen proxy lifetime |

Other constants live next to their code: every boss's own at the top of its file in `src/bosses/`; storm radius 24, active 26 s, gap 20 s, drift 3.2 m/s (`src/events_world.rs:27-30`); the levels of the mix (`src/mixer.rs`, `src/sfx.rs`; section 17.5); tutorial hold 5 s (`src/tutorial.rs:17`); number merge radius 1.6 m and life 0.7 s (`src/ui/numbers.rs:10-11`); `PROTOCOL_ID`, `DEFAULT_PORT` 5011, `MAX_PLAYERS` 4 (`src/net.rs:36-38`); `EliteMods` (`src/content/enemies.rs:229-235`).

---

## Appendix B: content tables

These tables summarise the content the systems above operate on. `docs/CONTENT_CATALOG_v0.1.md` is the exhaustive catalog.

### B.1 Heroes (`src/content/characters.rs`)

| Hero (`AstronautKind`) | Weapon | Passive | Unlocked |
|---|---|---|---|
| BUZZ (`Buzz`) | Wrench | +10% damage | From the start |
| VALENTINA (`Valentina`) | Laser Pistol | +15% attack speed | From the start |
| B0-NK (`B0nk`) | Rivet Gun | +0.5% crit per level | Quest One Small Bonk |
| YUKI (`Yuki`) | Kunai | Slide: +30% attack speed for 3 s | Quest Red Planet Standing |
| CHIMP-O (`ChimpO`) | Boomerang Antenna | +1 jump | Quest FreeChimp (open the Moon cage) |
| DOUG (`Doug`) | Mining Laser | +25% gold gain | Quest Kill2500 |
| DR. RETICLE (`Reticle`) | Laser Pistol | +10% crit; guaranteed-crit pulse every 1.5 s | From the start (its "500 crits" unlock text is not implemented) |
| SLIPSTREAM NOVA (`Nova`) | Cryo Vent | +15% move; +1.3 attack speed while faster than a run (`fast_move`) | From the start (unlock text not implemented) |
| OLD IRONCLAD (`Ironclad`) | Rocket Pod | +90 max HP; armor ×2 below 30% HP | From the start (unlock text not implemented) |
| LADY FORTUNA (`Fortuna`) | Boomerang Antenna | +30% luck; one free refresh at every level-up, before the run's own two | From the start (unlock text not implemented) |
| AURORA PRIME (`Aurora`) | Static Cling | +20% size; auras ×1.35 while faster than a run | From the start (unlock text not implemented) |
| SGT. GRISTLE (`Gristle`) | Sonic Whoopee | +15% damage; ×1.4 below 50% HP | From the start (unlock text not implemented) |

### B.2 Weapons (`src/content/weapons.rs:100-491`)

| Base weapon | Dmg | CD (s) | Proj | Behaviour | Evolves to (catalyst item) | Evolution: Dmg / CD / Proj / Behaviour |
|---|---|---|---|---|---|---|
| Wrench | 14 | 1.05 | 1 | Melee arc 150°, 3.4 m | MEGA WRENCH (Protein Paste) | 46 / 0.95 / 1 / melee 360°, 4.6 m |
| Laser Pistol | 10 | 0.75 | 1 | Shot 30 m/s, pierce 0, spread 5° | GATLING LASER (Overclocked CPU) | 9 / 0.11 / 1 / shot 38, pierce 1, 9° |
| Rivet Gun | 7 | 1.1 | 4 | Shot 26, pierce 0, spread 26° | RIVETER 9000 (Laser Sight) | 11 / 0.8 / 8 / shot 30, pierce 1, 40° |
| Kunai | 12 | 0.9 | 1 | Seek 24, pierce 0 | BLADE STORM (Caffeine IV) | 16 / 0.35 / 3 / seek 32, pierce 1 |
| Boomerang Antenna | 15 | 1.5 | 1 | Boomerang 22 m/s, 14 m | SATELLITE ARRAY (Golden Antenna) | 24 / 1.1 / 3 / boomerang 28, 20 m |
| Mining Laser | 8 per tick | 2.4 | 1 | Beam 16 m × 0.9 | DEATH RAY (Heavy Payload) | 18 / 1.8 / 1 / beam 26 × 2.2 |
| Orbital Drones | 11 | 0 | 2 | Orbit 3.4 m, 190°/s | DRONE SWARM (Splitter Chip) | 16 / 0 / 6 / orbit 4.4 m, 260°/s |
| Tesla Coil | 13 | 1.3 | 1 | Chain 3 jumps, 12 m, links 5 m | STORM CORE (Extra Battery) | 22 / 0.9 / 2 / chain 6, 15 m, 7 m |
| Rocket Pod | 26 | 2.1 | 1 | Rocket 14 m/s, AoE 3.6 | MIRV POD (Cursed Moon Rock) | 30 / 1.7 / 3 / rocket 17, AoE 4.6 |
| Cryo Vent | 5 per tick | 0.5 | 1 | Aura 4.2 m | ABSOLUTE ZERO (Fish Bowl Helmet) | 12 / 0.45 / 1 / aura 6.4 m |
| Meatball Comet | 22 | 1.6 | 1 | Rocket 13, AoE 3.4 | RAGÙ RAIN (Fish Bowl Helmet) | 30 / 1.2 / 3 / rocket 16, AoE 4.6 |
| Static Cling | 6 | 0.5 | 1 | Aura 3.8 m | FULL DISCHARGE (Thorn Plating) | 13 / 0.45 / 1 / aura 5.6 m |
| Ricochet Disc | 13 | 1.25 | 1 | Chain 4, 13 m, 5.5 m | THE OMNIDISC (Lucky Meteorite) | 18 / 0.95 / 2 / chain 9, 16 m, 7 m |
| Sonic Whoopee | 13 | 1.15 | 1 | Melee arc 210°, 4.0 m | THE BROWN NOTE (Rocket Boots) | 26 / 0.95 / 1 / melee 360°, 5.2 m |
| Cosmonaut's Bell | 9 | 0.9 | 1 | Aura 4.6 m | THE ANGELUS (Star Chart) | 17 / 0.8 / 1 / aura 6.2 m |
| Yo-Yo of Damocles | 12 | 0 | 2 | Orbit 2.9 m, 240°/s | SWORD-YO (Heavy Payload) | 19 / 0 / 5 / orbit 4.6 m, 300°/s |

Unlocked from the start: Wrench, Laser Pistol, Rivet Gun, Kunai, Boomerang, Mining Laser, Meatball Comet, Static Cling, Ricochet Disc, Sonic Whoopee, Cosmonaut's Bell, Yo-Yo (`src/save.rs:65-79`). By quest: Tesla (Kill1000), Drones (Pots50), Rocket Pod (Chests10), Cryo Vent (Shrines5). Rocket Pod and Cryo Vent are also Ironclad's and Nova's starting weapons.

### B.3 Items (`src/content/items.rs:66-247`)

| Item | Rarity | Per stack | Max | Catalyst for |
|---|---|---|---|---|
| Space Borgar | Common | +20 max HP | 9 | |
| Moon Cheese | Common | +12 HP/min regen | 9 | |
| Duct Tape | Common | +8 armor | 9 | |
| Slippery Visor | Rare | +8 evasion | 6 | |
| Protein Paste | Common | +10% damage | 9 | Wrench |
| Overclocked CPU | Rare | +12% attack speed | 6 | Laser Pistol |
| Fish Bowl Helmet | Rare | +12% size | 6 | Cryo Vent, Meatball Comet |
| Rocket Boots | Common | +8% move speed | 6 | Sonic Whoopee |
| Trampoline Soles | Common | +15% jump height | 4 | |
| Magnet Boots | Common | +25% pickup range | 6 | |
| Lucky Meteorite | Epic | +12% luck | 6 | Ricochet Disc |
| Space Credit Card | Rare | -10% chest and shop cost | 4 | |
| Golden Antenna | Rare | +15% gold gain | 6 | Boomerang Antenna |
| Star Chart | Rare | +10% XP gain | 6 | Cosmonaut's Bell |
| Laser Sight | Rare | +7% crit chance | 6 | Rivet Gun |
| Heavy Payload | Epic | +0.5× crit damage | 5 | Mining Laser, Yo-Yo |
| Extra Battery | Rare | +15% duration | 5 | Tesla Coil |
| Splitter Chip | Legendary | +1 projectile | 2 | Orbital Drones |
| Cursed Moon Rock | Epic | +15% difficulty, +10% luck | 5 | Rocket Pod |
| Thorn Plating | Rare | +12 thorns | 6 | Static Cling |
| Vampire Visor | Epic | +5% lifesteal | 4 | |
| Caffeine IV | Common | +15% projectile speed | 6 | Kunai |

### B.4 Enemies (`src/content/enemies.rs:40-167`)

| Enemy | HP | Speed | Contact dmg | XP | Scale | Hover | Standoff | Joins the mix at |
|---|---|---|---|---|---|---|---|---|
| Shambler | 14 | 3.1 | 5 | 1 | 1.0 | 0 | 0 | 0 s |
| Sprinter | 9 | 6.2 | 5 | 1.2 | 0.8 | 0 | 0 | 90 s |
| Spitter | 18 | 2.6 | 8 | 2 | 1.1 | 0 | 13 m | 180 s |
| Bruiser | 70 | 2.2 | 14 | 4 | 1.7 | 0 | 0 | 270 s |
| UFO | 24 | 4.5 | 7 | 2.5 | 1.0 | 4 m | 9 m | 360 s |
| Beamer | 26 | 2.8 | 14 | 3 | 1.3 | 0 | 22 m | 360 s |
| Burrower | 30 | 5.0 | 12 | 3 | 1.2 | 0 | 0 | 450 s |
| Lobber | 45 | 1.8 | 16 | 3.5 | 1.5 | 0 | 17 m | 540 s |
| Ghost ("The Static") | 20 | 5.4 | 10 | 0 (drops silver) | 1.1 | 0.6 m | 0 | THE STATIC only |

Bosses are in section 11.6.

### B.5 Planets (`src/content/planets.rs`, `src/worlds/`)

| World | Radius | Clock | Mini-bosses, boss | What is its own |
|---|---|---|---|---|
| THE MOON | 64 m | 10:00 | Craterpillar Jr., the Rover; THE CRATERPILLAR | mineral spires, Earthrise, the cage |
| MARS | 76 m | 9:00 | THE WELCOME COMMITTEE, PROSPECTOR-9; JUDGE ANUBOT | thorn shrubs, dust storms |
| PEBBLE | 20 m | 6:00 | THE BALLERINA, THE WELCOME COMMITTEE; THE CRATERPILLAR | gravity 0.6, the camera almost twice as far off, everybody three quarters of the size and at most 380 of them |
| BRRRR-9 | 58 m | 8:00 | the Rover, PROSPECTOR-9; JUDGE ANUBOT | ice, and patches of snow he can walk on |
| THE DARK MOON | 54 m | 9:00 | THE PARTY LINE, THE BALLERINA; THE HOLLOW COSMONAUT | glowing mushrooms, no Earth |
| HOME | 24 m | none | nobody | nobody fights here |
| THE CAMP | 17 m | none | nobody | a piece of the Moon with half a ship on it; off the road |

### B.6 Quests (`src/content/quests.rs:62-83`; conditions `src/save.rs:185-206`)

| Quest | Condition | Rewards |
|---|---|---|
| First Contact (`Kill100`) | 100 lifetime kills | 20 silver |
| Pest Control (`Kill1000`) | 1,000 kills | 60 silver, Tesla Coil |
| Exterminator (`Kill2500`) | 2,500 kills | 90 silver, Doug |
| Solar Defender (`Kill10000`) | 10,000 kills | 250 silver, +1 tome slot |
| Pottery Critic (`Pots50`) | 50 pots | 40 silver, Orbital Drones |
| Cache Money (`Chests10`) | 10 chests (blocked by H2) | 50 silver, Rocket Pod |
| Devout (`Shrines5`) | 5 charge rings | 50 silver, Cryo Vent |
| Space Capitalist (`Gold5000`) | 5,000 lifetime gold | 80 silver |
| Overachiever (`Level20`) | Level 20 in one run (blocked by H1) | 60 silver |
| Ascension (`EvolveWeapon`) | Evolve any weapon (blocked by H3) | 100 silver |
| Cold Case (`FreeChimp`) | Open the Moon cage | 40 silver, Chimp-O |
| Signal In The Noise (`SurviveStatic2Min`) | 120 s in THE STATIC | 150 silver, +1 tome slot |
| One Small Bonk (`ClearMoonT1`) | Beat the Craterpillar | 50 silver, B0-NK |
| One Giant Bonk (`ClearMoonT2`) | Put two worlds behind you in one run | 120 silver, a tome slot |
| The Scenic Route (`ClearMoonT3`) | Put three worlds behind you in one run | 300 silver |
| Red Planet Standing (`ClearMarsT1`) | Beat Judge Anubot | 120 silver, Yuki |

### B.7 Tomes (`src/content/tomes.rs:37-56`)

| Tome | Stat per level | Max level |
|---|---|---|
| Tome of Damage | +2% damage | 20 |
| Tome of Health | +6 max HP | 20 |
| Tome of Agility | +1.2% move speed | 20 |
| Tome of Cooldown | +1.2% attack speed | 20 |
| Tome of Precision | +0.6% crit chance | 20 |
| Golden Tome | +2% gold gain | 20 |
| Tome of XP | +1.5% XP gain | 20 |
| Cursed Tome | +2% difficulty | 20 |

Silver cost of the next level: `round(8 · l · √l)` with `l = current level + 1`: 8, 23, 42, 64, 89 for levels 1-5, 253 for level 10, 716 for level 20, 6,089 in total for one tome from 0 to 20. Only tomes in the loadout apply (default Damage, Health, XP; 3 slots, up to 5 through quests).

### B.8 Rarity (`src/content/mod.rs:11-58`)

| Rarity | Colour | Base roll weight (luck `l`, clamped 0-3) | Shop price |
|---|---|---|---|
| Common | grey | `max(62 - 30l, 8)` | 30 |
| Rare | blue | `26 + 8l` | 60 |
| Epic | purple | `9 + 14l` | 120 |
| Legendary | gold | `3 + 8l` | 240 |

