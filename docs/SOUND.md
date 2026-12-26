# The sound of ASTROBONK

A very small astronaut is a very long way from his turtle, and every dead signal in the solar system is
standing in between. **What it feels like: a music box that turned into a riot.** Funny first, then
frightening.

Everything you hear was recorded with ElevenLabs: the effects, the instruments, the bands and the voices.
The game's own desk (`src/mixer.rs`) plays it. This page says what the sounds are for, how they were made,
how to change one, and why the recordings themselves are not in the repository.

## 1. The idea

Eyes shut, a player knows which of these just happened. That is the test every sound has to pass.

| Family | What it is | Made of |
|---|---|---|
| **What you hit with** | hit, crit, bonk, kill | WOOD. The ancestor is Bonk's head on the glass of his tank. Never a sword, a gun or a film punch |
| **What you earn** | gems, coins, chests, levels | GLASS and METAL: bright, clean, small, in tune with the music |
| **What hurts you** | hurt, low health, being downed | LOW, DULL and CLOSE, heard from inside a helmet, falling in pitch |
| **Who lives here** | the horde, the bosses | TOYS WITH SOMETHING WRONG WITH THEM: rubber, springs, small throats |

Three rules keep it bearable for an hour:

- **A kill never sounds like a hit.** A hit is over in a tenth of a second. A kill pops, and the pop goes up.
- **The most frequent sound is the most polite one.** Loudness, pitch and take vary on every play.
- **Nobody interrupts anybody more important**, and small talk is rationed. Silence is part of the score.

**The tune** is "My Bonnie Lies over the Ocean" (traditional): the turtle is called Bonk, and he is over an
ocean. Every world plays it in a different costume, the gems ring its notes as they are picked up, and it always
stops one note short. Only the way home has the last note in it.

**The cast**

| Who | What they are | Voice (ElevenLabs library) |
|---|---|---|
| DOT, Mission Control | about sixty, alone on the night shift, feeding the turtle | Carol |
| THE STATIC | every signal nobody answered; it speaks in Dot's voice, and then it is wrong | Carol, bent |
| JUDGE ANUBOT | a robot jackal forty feet tall | Final Boss |
| ROVER GONE WRONG | a children's museum guide with a cracked chip | Teddy Twinkle |
| SHADY GUY | sells things from inside a long coat | Jerry B. |
| MILO | no words, ever: effort, laughs, sighs | Jordan |

## 2. From a sentence to a sound in the game

```
words ──ElevenLabs──▶ gen/<id>.mp3 ──cut/<lane>.py──▶ out/*.wav + lanes/<lane>.json ──bank.py──▶ astrobonk.bank ──build.rs──▶ the program
```

1. **Asking.** `tools/sound/manifest.json` has every take: the generation's id, the words it was asked for in, the
   model, its settings and its length. Models: `eleven_text_to_sound_v3`, `eleven_music_v2_5`, `eleven_v4`.
2. **Cutting.** One script per lane (`tools/sound/cut/`: `fight`, `world`, `music`, `band`, `voices`) cuts the whole
   lane from the raw takes, so it can always be cut again from nothing. The library is `kit.py`: trim, layer, shift,
   shorten, loop, tune, the radio, the kitchen. `Lane.put` prints a warning when a sound breaks a rule (starts late,
   clicks, hums, does not die away): fix it, never ignore it.
3. **The ledger.** `tools/sound/lanes/<lane>.json` is what the lane delivers: name, take, and the facts the game needs
   (where a loop goes round, the note an instrument plays, the tempo and key of a piece, the moment a blow lands).
4. **Sealing.** `bank.py` masters every effect for small speakers, packs everything as Ogg Vorbis into one file, and
   writes the labels in front. The game reads it with `src/bank.rs`.

### Judging without ears

Most of this was made by somebody who cannot hear. Three witnesses, and none of them is believed alone:

- **Numbers and a contact sheet** (`takes.py`, `look.py`): does it start at once, is it one event, does the pitch move
  the way it should, is there hiss under it.
- **A recogniser** (`ear.py`): a "wooden knock" that is heard as speech or a gunshot is out.
- **A listening model in a booth** (`booth.py`): takes in a numbered film, one line of judgement each, asked blind.
  Always on the finished edit. Below 7 out of 10 is not finished.

Then the game's own ears, which hear what a player hears: `--render-audio <dir> [only]` plays every effect, score and a
scripted fight on every world through the real desk, writes WAV files, and reports what is too loud, too quiet,
clipped, clicking, lost on a laptop, or too like its neighbour (`src/ears.rs`). `apart.py hit kill crit hurt` measures a
family: at least 9 dB between any two.

## 3. Changing something

**A different take of an effect.** Ask for it in ElevenLabs, put the file in `gen/`, use it in the lane's cut script, run
that script, seal. Nothing in the game changes: it takes whatever takes the bank has.

**A new effect.** A row in `src/sfx.rs` (`rows!`): its name in the bank, how many synthesised takes, its loudness, how far
its pitch strays, how often it may be heard and how many at once, its rank, how much it ducks the music, how much
room it gets, and the recipe that plays when there is no recording. The compiler insists on the recipe. More than one
name means that it comes in kinds (`BossRoar` has five throats, `Step` three grounds): the game says which with `Cue::of`,
and the recipe makes that many takes of every kind.

**Where a sound comes from in the game**

| File | What it answers to |
|---|---|
| `src/audio.rs` | the line to the desk: `SfxMsg` (his own, at once), `SfxAt` (somewhere, and `SfxAt::of` for whose doing it was: a friend's is quieter), Milo's own body, the horde's murmur |
| `src/foley.rs` | weapons as they go off, blows as they land, the bosses' throats, Milo's voice |
| `src/ui/clicks.rs` | the interface: `Rustle` ties a sound to a card, `Opens` to a panel, and buttons tick under the pointer |
| `src/music.rs`, `src/deck.rs` | which score is on, and when the drums, the band and the silence come in |
| `src/voice.rs` | who speaks, and when nobody should |

**A line of dialogue.** Add it to `assets/sound/script.json` (`id`, `who`, `text`, `how`), record exactly the `text`, cut it as
`v_<id>`, seal. Then somebody has to say it: `control.line("id")` or a moment in `cue_the_actors`. With a bank that has
voices in it, the smoke fails if a line in the script was never recorded. Every line is also printed on the radio strip
(CAPTIONS, on by default), and without the recordings it still is.

A line that is written before anybody can record it gets `"later": true`. It is printed when its moment comes, and all there
is to hear is the button of the microphone. The smoke fails if it is still marked once the bank has it, and
`tools/sound/cut/voices.py` lists what is waiting.

**A new world** needs a row in `music::world_tune`, three pieces of music (`drums_`, `fight_`, `bed_`), `air_`, `murmur_` and
`step_`. Until they exist it borrows the synthesised ones.

## 4. Why the recordings are not here

This repository is public. The licence for the recordings lets the game contain them; it does not let anybody hand
them out as files of their own. So `assets/sound/astrobonk.bank` is git-ignored and travels only inside a built game,
and what is in the repository is everything needed to make it again.

- **With the bank** in `assets/sound/`, `cargo build` puts it inside the program (`build.rs`). `--dev --bank <file>` tries
  another one without building.
- **Without it** the game builds, passes its tests and plays, on synthesised sounds: every effect, instrument and
  score has a recipe of its own (`src/sfx.rs`, `src/band.rs`, `src/score.rs`), the weapons and the buttons included.
  Only the voices are missing. Nobody can synthesise Dot, or Milo falling off something.
- **To make it again**: fetch the takes named in the manifest from the ElevenLabs account they were made with, run the five
  cut scripts, then `bank.py`.

Keep a copy of the bank somewhere safe. The takes can be fetched again only from that account.

## 5. What to record again first

The new neighbours of Act II (`src/neighbours/`) were never recorded at all: they came when the credits had gone. Theirs is arithmetic
(`src/sfx/neighbours.rs`), and a recording takes the place of each as soon as the bank has one of that name: `nest` (4 takes: a lid
that has been on for forty years, and "hup" from inside), `beep` (2: the answering machine), `sonar` (2: the little satellite, about
to fire), `choke` (2: a vacuum cleaner gets hold of something too big), `bag` (2: its bag goes), `shush` (3: a librarian), `sweets` (4),
`giggle` (3: a paper donkey who got away with it; Milo's laugh is lent to it until then) and `hold_suction`, which has to go round
without a seam. The garden gnomes have none, and are never to get one. Seven lines of the radio's wait with them
(`"later": true`): `gnome_1`, `gnome_2`, `node_1`, `vacuum_1`, `library_1`, `pinata_1` and `nest_1`.

Nothing here is broken, but these scored below 7 out of 10 in the last blind hearing, and they are where the
next credits should go.

| What | Score | What is wrong with it |
|---|---|---|
| `i_stab`, `i_kick`, `i_snare` | 3 | the instruments that go with the lullaby before the band comes in are stiff and boxy |
| `i_tuba`, `i_roll`, `i_choir` | 4 | dull attacks; the choir sounds like a keyboard |
| `i_oo`, `i_strings`, `i_acc`, `i_wood`, `i_cymbal` | 5 | recognisable, not lovely |
| `bed_mars`, `bed_title` | 4, 5 | what lies under the lullaby is dull |
| `v_boss_judge_1`, `v_mini_1`, `v_start_dark_2` | 4 | whispered, as directed, and a fight swallows a whisper: ask for quiet, not breathy |
| `v_death_1` to `v_death_3` | 5 | she reads it instead of meaning it |
| `fight_moon` (first take), `whoopee` | 6 | could be from any game |
| `pot` | unsure | the listener hears a latch or a crate giving way, never crockery. It suits a supply canister |

And these have never been recorded at all. They are synthesised, or something else played an octave down, and they will do;
but the bosses' third fights stand or fall by them, so they come before anything in the table above.

| What | What it does now | What it should be |
|---|---|---|
| `hollow_answer` | printed on the radio strip | **the first line to record in January.** Dot, close, no hurry, no hiss: *We hear you, cosmonaut. You can stop walking now.* |
| `hollow_1`, `hollow_front`, `hollow_nobody`, `hollow_fall`, `hollow_wait`, `hollow_gone` | printed | the rest of what she says to him and about him, in one sitting with the line above |
| `tube_1`, `drill_1`, `drill_through`, `phone_1`, `phone_up`, `doll_1` | printed | one line for each of the four, two for the two that need explaining |
| `Heart` | two driven sines behind a wall, and the skin they knock on (a laptop hears only that) | a heart inside a suit: three beats that climb by a tone, and one that drops. It is the only thing in the third fight that tells a player what is coming |
| `Tread` | `slam` at half speed behind a wall | an empty boot the size of a car, set down with care |
| `Comb` | `i_box` where there is one | the same music box, single teeth, wound nearly down (the Ballerina's tune, and the last thing in the game's saddest minute) |
| `PhoneRing`, `PickUp` | two struck bells; bakelite and hiss | an old wall telephone in a box; the same one, lifted, and nobody there |
| `Aah` | `i_choir` where there is one | twelve small helmets with their mouths open, one note each |
| `Rip`, `Sob` | noise, and a voice made of formants | the air tearing along a seam; something very big having a small cry |

Nor were these. They are the six things the sky does (`src/events.rs`), written when there were no credits left: every
one of them plays, from the recipe in `src/sfx/sky.rs`, and the recipe says what the recording has to do.
(The two that hum ask the bank for their names already; the others have an empty pair of brackets in their row of
`src/sfx.rs`, which is where the name goes.)

| What | Now | Ask for |
|---|---|---|
| `umbra` | arithmetic, and the recorded choir if the bank has it | eight seconds. A crowd breathing in for 1.7 s on an open fifth, then something enormous sitting down far below hearing, and one thin glass note going round and round |
| `diamond` | arithmetic and the glockenspiel | the bead of sun: one bright note on the rim of a glass, a third of a second, then a warm swell of strings that lets everybody breathe out |
| `starfall`, `starhit` | arithmetic; the hit has the recorded boom under it | one second of glass sliding down through air, cut off by the ground; and a soft round thump with a drawer of glass in it |
| `hold_devil` | filtered noise, two and a half seconds, loops | wind with crockery in it, that turns: it must loop, and take being played a fifth of an octave up and down |
| `unfold` | arithmetic | fifty-five wet umbrellas opening, one after another, further and further away |
| `let_go` | arithmetic, the recorded choir and glockenspiel if the bank has them | a planet breathing out for three seconds, and a handful of small bells going up into the air, each a little further off than the last |
| `hold_snow` | filtered noise, loops | a television after the programmes, in the next room |
| `one_finger` | arithmetic: an old upright at the other end of a long line | the lullaby on one finger, slowly, by somebody who learned it for this |
| `v_eclipse_1`, `v_stars_1`, `v_storm_1`, `v_devils_1`, `v_bloom_1`, `v_whiteout_1` | printed, not heard | Dot's six lines. Take the most time over `v_whiteout_1`: nothing dry in it |

And the front door's (`src/door/bell.rs`), which is arithmetic as well. The bell is the one sound of this game that nobody may
forget: record it only if the recording is better, and give it an afternoon.

| What | Now | Ask for |
|---|---|---|
| `Doorbell` | two steel bars and the box they hang in, then the notes coming home round the planet from both sides while the rock hums | the two strokes and nothing else: a real chime with a plunger, in a real hallway, E and the C under it, one thumb, nobody in a hurry. Dry, because what a planet does to it stays arithmetic (`bell::here`) |
| `BellAfar` | the same two, dull, one in either ear | out of the same recording |
| `Ajar`, `DoorShut` | a latch, a hinge, wood into a frame | a heavy old front door with a brass latch, opened by a hand's breadth; and pulled to behind him, without a slam |
| `BellPush` | a click | a thumb on a brass button that somebody has polished every Saturday |
| `v_rang_1`, `v_rang_early_1`, `v_lunch_1`, `v_land_pebble_1`, `v_start_pebble_1`, `v_start_pebble_2`, `v_land_brrrr_1`, `v_start_brrrr_1`, `v_start_brrrr_2` | printed, not heard | Dot's nine lines. How each is meant stands next to it in the script |

And Pebble's (P15: `src/sfx/pebble.rs`, `src/score/pebble.rs`). All of it plays, and all of it is arithmetic; each asks the bank for
its name already, so a recording takes its place the moment there is one. The band first: it is what this world *is*.

| What | Now | Ask for |
|---|---|---|
| `i_toy` (the score asks for no name yet: `score::pebble::toy`) | a steel rod and a plastic hammer, every key a few cents out in its own way | a real toy piano, one take a key, two octaves up from middle C. Do **not** tune it |
| `i_uke` (`strummed`) | plucked strings, gCEA, a hand that goes down, up and flat | a soprano ukulele: C, F, G7, Am and D7, each strummed down, up, and choked; somebody grinning |
| a jug, a wooden crate, two spoons, eight children clapping (`jug`, `crate_`, `spoons`, `claps`) | noise and formants | the things themselves, out of a kitchen |
| `fight_pebble` | the world's own band, and under it something as big as a house that plays the same tune four times as slowly and means no harm by it (tuba, low voices) | the same: 138 to the minute, the band goes on having a good time, and gets smaller as It joins in. It must be possible to feel sorry for It |
| `arrive_hand` (`bosses::stroke` is 2.4 s; the band stops the moment It is announced) | wind that gets lower, cloth that creaks, then five blows as one | a fanfare **with its hit at 2.4 s**: a slide whistle that falls for two seconds and more and lands on a whole brass band. Then one wrong note |
| `arrive_jack`, `arrive_dog` | the noise each makes | a stinger each with its hit at 0.4 s: a lid; a balloon being pulled at its neck |
| `caught` (4 takes) | leather, a palm, a ring of steel | a spanner caught in a boxing glove. It is the best sound on this world and is heard two hundred times: it has to feel like being good at something |
| `whistle` (2), `clack` (4) | three wooden pipes in a block; a wheel over a join | a child's wooden train whistle, one short one long; a toy train over a rail joint |
| `school_bell` | a brass bell on a wooden handle, two seconds | the same, across a yard, rung by somebody who loves it |
| `hic` (3) | a throat that shuts on top of a cork | **a planet has the hiccups.** Somebody enormous, embarrassed, once |
| `boing` (3) | rubber | five metres of ball meeting a floor |
| `sproing` (2) | a spring as thick as a leg | a door stop, recorded with a contact microphone, and slowed down |
| `plink` (2) | the toy piano with a music box behind it, at middle C | as `i_toy`, closer; the Jack plays his tune on it, and it is asked for at a pitch, so no vibrato |
| `squeak` (5), `bang` (3), `raspberry` (4), `last_breath` | arithmetic | one bag of long balloons and an afternoon: a finger along one, one that bursts, one let go of, and the very last air out of it, which should be a little sad |
| `rattle` (4), `wound` (3) | a tin mouse at a run; its key | a real one, on a kitchen floor |
| `tock` (3), `rolling` (3, 0.6 s, laid over one another) | glass | two glass marbles as big as sheds: big jars, slowed down |
| `creak` (3), `fingertip` (3) | rubberised cloth; a car set down carefully | a diver's glove closing on a bannister; a sandbag set down on felt |
| `v_jack_1`, `v_dog_1`, `v_dog_loose_1`, `v_recess_1`, `v_hiccups_1`, `v_windup_1`, `v_hand_shadow_1`, `v_hand_comes_1`, `v_hand_waves_1` | printed, not heard | Dot's nine lines. `v_hand_comes_1` is the only one in the game in which she is frightened, and she is not pretending; `v_hand_waves_1` begins with her noticing, and her voice changes in the middle of it |
