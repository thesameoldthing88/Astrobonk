# ASTROBONK — working notes for Claude

Megabonk-style 3D survivors roguelite on tiny spherical planets. Rust + **Bevy 0.18.1**. Everything
you SEE is made in code (procedural meshes in `meshkit.rs`). Everything you HEAR is recorded with
ElevenLabs (the user's decision, 2026-12-25) and sealed into `assets/sound/astrobonk.bank`, which is NOT
in this public repository; without it every sound falls back to its synthesised recipe. `docs/SOUND.md`.
Design bible: `GDD.md` (§15 Canon Ledger wins on conflicts). Build plan: `docs/BUILD_PLAN.md`.
Status/history: `PROJECT_STATUS.md`, `DEVLOG.md`, and the NETCODE NOTES at the bottom of `src/net.rs`.

**Creative direction (locked by the user 2026-09-26, wins over the 2026-07 GDD):** one astronaut going
home to his pet turtle; the 12 astronauts are 12 suits; the planets are the levels; death returns you
to the crash site with Hades-style persistence; cartoon-spooky tone (E10+); toon art style. See
`PROJECT_STATUS.md` §2 and `docs/BUILD_PLAN.md`. **The plan being built now is the director's cut:
`docs/DIRECTORS_CUT.md`** (four acts; the briefs for the next three are `docs/ACT_TWO.md`,
`ACT_THREE.md` and `ACT_FOUR.md`), with how things look and move in `docs/PRESENTATION.md` and how they
sound in `docs/SOUND.md`. Verified defects with stable IDs:
`docs/KNOWN_ISSUES.md` (mark an item fixed there when you fix it). How the code works:
`docs/TECHNICAL_REFERENCE.md`.

## Build & verify
- `cargo build` — must stay free of **errors**; don't add new warnings in code you touch.
- **`cargo run -- --headless 1` before every push, however small the change.** It runs every self-check, and
  they pin words too: what a card promises, what a menu says, what things cost.
- Headless smoke (no window; prints `SMOKE OK`/`SMOKE FAIL`):
  `cargo run -- --headless 2400`, `--headless 1200 --fast-boss`, `--headless 2400 --coop2`,
  `--headless 1200 --fast-boss --planet mars|darkmoon`, `--headless 1200 --fast-boss --coop2`.
  One boss, fought to its end by a bot with an average hand: `--headless 6000 --boss <name> [--phase N] [--coop2]`
  (`jr rover worm welcome drill judge phone ballerina cosmonaut`); how long it took is in the `BOSS OK` line.
  Useful flags: `--hero <name>`, `--seed N`, `--planet <name>`. Add a flag when a new feature
  needs a smoke path (e.g. `--event <name>`, `--ascension N`).
- **Linux/cloud test harness (`tools/dev/`):** `setup.sh` installs the system libraries plus a virtual
  display and software Vulkan (re-run it after a container is re-provisioned); `build.sh` builds
  the current checkout (worktrees share one target dir) and puts a stripped binary at
  `./.astrobonk-bin`; `smoke.sh` runs the smoke matrix, `probes.sh` every staged test, `pace.sh`
  puts several bots' runs side by side; `win.sh <secs> <prefix> [args]` runs the
  REAL windowed game on a virtual display with screenshots every 8 s; `coop.sh <secs> <prefix>`
  runs a host and a client over loopback. Look at the screenshots — they are the only visual check. `flashes.py FILM` says whether a film flashes
  more than anybody may be shown.
- What stands under `#[cfg(windows)]` is compiled by nobody here: after touching it, or a crate it calls,
  run `tools/dev/windows.sh --check` (two minutes). And a shader or material that is new or changed has to get past
  Microsoft's old compiler as well: `tools/dev/shaders.sh`.
- The smoke is NOT deterministic even with `--seed`; never use it as a before/after oracle.
- Set `APPDATA` to a temp dir when running tests (any system), or logs and saves land in the real
  profile (`home.rs`: `~/.local/share/astrobonk` on Linux).
- Two-instance co-op (needs a display): `--host --autodrop --botinput --netlog` and
  `--join 127.0.0.1 --autodrop --botinput --netlog`. Also `--autopick`, `--bossnow`, `--stagenow`;
  with `--dev`: `--errands` (the bots go from one usable thing to the next), `--wayout SECS`, `--tier N`,
  `--doom SECS` (the squad goes down), `--again` (another run ten seconds after the results).
  A guest's whole evening, headless: `--headless 2400 --coop2 --guests`.

## Hard rules (each one has already cost a debug cycle)
1. **`headless.rs` builds its own App with a DUPLICATED system/resource/message list.** Every new
   system, resource and message must be registered in BOTH `main.rs` and `headless.rs`
   (headless omits rendering/UI-only systems). A missing message registration panics every
   smoke path.
2. **Bevy limits:** a system may take at most 16 params — group extras into tuples
   `(ResMut<A>, ResMut<B>)` or a `#[derive(SystemParam)]`. `add_systems` tuples max out at 20
   elements — split into another `add_systems` call. Two queries touching the same component
   with `&mut` need disjoint `Without<…>` filters or a `ParamSet` (B0001 panic otherwise).
3. **Bevy 0.18 API:** buffered events are `Message` (`#[derive(Message)]`, `add_message`,
   `MessageWriter::write`, `MessageReader::read`). Cursor options are a `CursorOptions`
   component. `despawn_related::<Children>()`, `BorderColor::all()`, `Volume::Linear`.
   `AudioSink` setters need `&mut AudioSink`.
4. **Co-op model = host-authoritative listen server** (`net::NetRole`: Solo | Host | Client).
   Solo behaves as its own host (`is_simulating` is true). Any system that SIMULATES (spawns,
   damages, rolls loot, advances timers, resolves interactables) must be gated
   `.run_if(net::is_simulating)`. Clients only draw what the host streams.
   - Anything new that a client must SEE needs a wire path: crowd enemies ride
     `netenemy.rs` (6-byte records; new `EnemyKind`s need `kind_code`/`kind_from_code`),
     bosses the boss lane, one-shot attacks the hazard EVENT lane, loot the pickup lane,
     run-global state `RunSnapMsg` (4 Hz). Wire codes are explicit and must never be reordered.
     (Nothing to bump: `net::PROTOCOL_ID` is a hash of the source, so two different builds never meet.)
   - What happens to the world, and not to one man, is said to `messages::Everybody` (a line across
     every helmet, a jolt under every pair of boots), never with a `BannerMsg` on the host alone.
   - A hand on a thing (`interact`): every machine lays its own player's; the host settles what the
     squad has between them (`resolve_uses`), and each machine deals with its own man's share, off his
     own sheet. A new thing needs a number (`interact::Thing`) and nothing else to be usable by a joiner.
   - Per-player state lives on the astronaut as `run::PlayerState`; run-global state is the
     `run::RunState` resource. Presentation queries use `With<LocalPlayer>`; simulation
     iterates ALL astronauts; enemies target the nearest astronaut by great-circle arc
     (`player::nearest_astronaut`). Never use `.single()` on `Player`/`PlayerState` in
     simulation code — it silently fails with 2+ players.
   - Remote astronauts on a client NEVER get `Player`/`PlayerState` (see `remote.rs` header). What a
     client knows of a teammate's sheet is his `echo::Echo`; whose shot something is, ask `echo::Sheets`.
   - Things indexed by planet (`PlanetKind::ALL`, `NET_ENEMY_INTEREST_IN/OUT`, `planet_code`,
     `netenemy::planet_index`) must all be extended together when a planet is added.
   - Everybody's save is his own. `bank_results` runs on every machine, off its own player's sheet
     and what the squad did while he was there (`RunState::earned`); nothing of the host's save or
     sheet may get into a joiner's.
5. **Determinism of the world:** world gen draws from `run::GameRng` (seeded per stage). Every
   draw must be UNCONDITIONAL on per-machine state (save progress, settings), or the two
   machines' layouts diverge (the cage bug). Put per-machine differences after the draws.
6. **Sphere math:** positions are unit `dir` + height; distances are great-circle arcs
   (`sphere::arc_dist`), never `Vec3::distance`, for gameplay ranges.
7. **Save compatibility:** `save::MetaSave` uses `#[serde(default)]`; new fields must default
   sensibly and `migrate()` must fold new default unlocks into old saves.
8. Content is data: add heroes/weapons/items/tomes/enemies/planets/quests in `src/content/`
   tables; tuning numbers go in `config.rs`.
9. Camera law (GDD §4/§13): never snap, aim from the unshaken position, total shake offset is
   clamped; the player is never knocked back by chip damage.
10. Dev-only keys/flags must not ship active in a normal build (gate behind `--dev`).
11. **Whoever is given something may be gone by the time it is carried out.** For an enemy, a shot, a drop, a
   page: `try_insert`, `try_despawn`, `queue_silenced`, never `insert` or `with_children` (the engine ends the
   game over the one, and the other leaves orphans). What is on a page is laid out anew with `kit::anew` and added
   to with `kit::onto`; a man is undressed with `milo::strip`. A player's evening outlives it (`playlog::mishap`);
   a test does not, and that is on purpose. After a windowed test `grep MISHAP` in its log.

## Module map
`sphere` math · `relief` the lay of the land (`Terrain::surface`: the mesh AND the collision, so
cheap and pure) · `planet` stands a stage up: solid props, rails, plants, sun · `scenery::plan` WHERE
everything stands (every machine, headless too) · `player` controller+camera+rig ·
`enemies` horde/hazards · `bosses` the big ones, a table of fights each and one machine that plays them (`bosses/`:
a file to a boss; `threat` what is painted on the ground IS what hurts there; `arena` the host's half; `rig` bodies put
together every frame; `paint`, `noise`, `wire`, `probe`) · `combat` weapons/damage · `pickups` drops/magnet ·
`run` run+player state, upgrade/loot rolls, item grades · `items` what the §7 items DO (procs,
cursed levers, the one death-save resolver) · `arsenal` the six later weapons · `techs` slam, rails,
blink · `bestiary` the seven later enemies · `neighbours` the seven after those: a file each, `night` who comes
after dark, `wire` what a joiner is told, and their rules are ONE plugin for both apps · `affixes` elites · `daynight` + `gimmicks` what each world does to
you · `stats` the sheet · `tutorial` a first run's radio · `coop` §11 Tumbling Beacon/revive/drop-in/friendly
physics · `guests` a joiner's hands and ears over the wire · `duos` STATIC CASCADE + named duo combos · `director` clock/stages/results · `interact`
chests/shrines/vendors · `events` what the sky does twice a stage: the table of planetary events, their
schedule and their dice (a new one is a row in `ROWS` and a module; `events_world` is the storm's rules) · `comet` Comet Combo · `content/`
data tables · `save` meta save (`save/past` what is remembered of a run) · `worn` what he has on besides the suit, and how everybody's
machine knows · `met` whom he has bonked, and who got him · `home` the folder it lives in, and a double-clicked game's manners · `ignition` which
graphics driver draws it, and what happens when that one will not · `net` transport/replication · `netenemy` horde/boss/hazard/pickup
streaming · `remote` teammate rigs · `echo` a teammate's weapons on a joiner's screen, fired by the code that
fires everybody's · `playlog` session log · `headless` smoke bot.

What you see (presentation: it reads the game and never changes it, and only what has a self-check or
sends a message is registered in `headless`): `toon` the toon look (cel-lighting
patch of bevy_pbr, ink/rim pass, per-world grade) · `ground` the painted skin over the relief · `scenery/`
what stands on it, with `things`+`dress` for all you walk up to · `sky` all that is beyond it: nebula,
stars, sun, Earth, air · `milo` the man every suit dresses, and how he moves · `armory` what he carries and the word that it went off · `horde` the
enemies' faces, on the GPU · `shots` weapons in flight · `bits` every spark, puff and star · `orbit` everything
you bonk leaves, and the ring it makes · `peril` every warning painted on the ground, by one hand · `prints`
his tracks · `fx` shake and hitstop · `events/` what an event looks and sounds like, one
module each, `gaze` everybody looking at it, `witness` two machines comparing notes (`tools/dev/sky_twice.sh`) · `farewell` the run's last picture · `screen` the window (F11, and a
run that waits when you look away) · `picture` how many pixels the world gets on a slow machine (the page over it
keeps them all) · `curtain` the iris between scenes, and getting ready in the dark:
**whatever is drawn for the first time in a fight belongs in its understudies.**
Looking at it: `photo`, `film`, `gallery` (`--dev`; `tools/dev/win.sh`, `film.sh`) · `ghosts` (`--dev --ghosts`)
whether anybody is drawn who is not there.

Home (`garden/`, the last level, and all that comes of it): `evening` the ten beats as ONE clock, the same on every
machine (the host's, `RunState::evening`; every number of the timing is there) · `place` + `look` what stands in the garden, `breeze`
what the wind has hold of · `dot` HER · `him` who comes over the hill, and what he carries · `glass` what comes off the glass and lies
down in the grass · `lens` · `says` who says what when · `words` two words on black · `credits` the way back (`names`: the
one table of names) · `after` the title once he has been here · `memory` what the save keeps of it · `remarks` what she says when he
wakes · `postcards` nine of them, under nine stones · `film` (`tools/dev/film.sh home ...`).

What the front of house looks into: `sets` small stages away from the world, with a layer, a light and a
look of their own · `title` the edge of the moon he sits on · `turtle` HIM, his tank, and a bad signal
(`turtle::tube::television` puts the set on any page; `clear` is how good the picture is; **his name is
written nowhere a player can see it**) · `cabin` the inside of the capsule, where the mannequin stands ·
`worlds` the planets on the chart. A new world, suit or tome needs nothing done here.

What you hear: `bank` the recordings by name · `reels` the long ones · `sfx` one row per effect · `band`,
`score`, `stings` players, scores, fanfares · `deck` when the band comes in · `music` which score is on ·
`mixer` the desk, on the audio thread, which must never wait · `audio` the line to it · `foley` weapons, blows
and throats where they happen · `voice` who speaks, and when nobody should · `synth` the recipes underneath ·
`ears` (`--render-audio`) for those who cannot listen.

`ui/`, front to back. **`kit` is the way in: read its header before building any screen.**
Making: `lettering` the pen strokes of every letter · `typeface` strokes to TrueType, in memory ·
`ink` a CPU drawing board · `patches` every icon, and the atlas · `clicks` its sounds, tied to what makes them · `still` CPU photographs of
models, for icons · `badge` the game's own icon (window, task bar, .exe: `--dev --badge assets/icon/astrobonk.ico`) · `stock` paper, tape, card, bursts · `kit` fonts, patches and materials as
functions, plus motion (`Motion`), stickers, meters, tooltips.
In the run: `hud` portrait/oxygen/XP/clock/tally/boss/prompt · `visor` a living helmet · `tray`
weapons, tomes, items · `chips` power-ups, comet, dial, assists · `radio` banners and Mission
Control · `markers` what is over the horizon · `coop_hud` the squad · `numbers` damage numbers ·
`cards` a hand of cards · `facts` before and after numbers · `panels` level-up/chest/shop/pause:
their input · `table` what the pause menu looks like.
Front of house (`front` registers it and has what its pages share): `menus` what every button out there
does, and nothing else · `title` the list, the quests, the way into somebody's run; `logo` its letters ·
`wardrobe` · `route` where to · `shelf` tomes · `receipt` how it went · `settings` the table of what can be
set, `console` the panel it is set on · `scraps` small drawings nobody's icon · `peel` tape across the join
between two pages · `dark` somebody to look at while the curtain is shut.
Looking: `sheet` (`--dev --sheet ...`) photographs the kit, `tour` (`--autodrop --dev --tour ...`) any state of
a live run and its end (`lost`, `won`, `abandoned`), `visit` (`--dev --visit title,wardrobe:locked,where:all,...`)
the front of house; `--hurry` lets the motion keep up with a hand (`xdotool`) where a frame takes half a second ·
`reel` (`tools/dev/reel.sh`) films the stops of either at a true 30 fps, with somebody at the keys.

## Git
Work on the branch you are told to. Commit messages: imperative subject, a body explaining
WHY, and end with the attribution lines given in the task prompt. Never commit `target/`,
`.astrobonk-bin`, or `astrobonk/` (test logs).
