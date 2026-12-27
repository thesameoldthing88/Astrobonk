# The sound of ASTROBONK

A very small astronaut is a very long way from his turtle, and every dead signal in the solar system is
standing in between. **What it feels like: a music box that turned into a riot.** Funny first, then
frightening.

Everything you hear was recorded with ElevenLabs: the effects, the instruments, the bands and the voices, in two sessions
(25 and 26 December 2026). What few things were not are in section 5. The bank holds 796 recordings under 380 names, 173 of
them lines somebody says: 48 minutes, 49.5 MB.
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

1. **Asking.** `tools/sound/manifest.json` has every take that was used: the generation's id, the words it was asked for in, the
   model, its settings and its length. Models: `eleven_text_to_sound_v3`, `eleven_music_v2_5`, `eleven_v4`.
2. **Cutting.** One script per lane (`tools/sound/cut/`) cuts the whole lane from the raw takes, so it can always be cut again
   from nothing. The first session's are `fight`, `world`, `music`, `band` and `voices`; the second's are `bodies` (bosses,
   neighbours, the door, the camp, the small planet), `sky` (the six events, and the instruments and crockery that were asked for
   again), `music2` (the new worlds), `voices2` (Dot's second sitting) and `mend` (the yo-yo, and what an independent listener sent
   back). What the second session did better has left the first
   one's ledger, for `bank.py` refuses a name that stands in two. After `voices.py`, run `voices2.py`, and after everything else
   `mend.py`: they take what they replace out of the other ledgers again. The library is `kit.py`: trim, layer, shift,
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
voices in it, the smoke fails if a line in the script was never recorded and is not marked as such. Every line is also printed on the radio strip
(CAPTIONS, on by default), and without the recordings it still is.

A line that is written before anybody can record it gets `"later": true`. It is printed when its moment comes, and all there
is to hear is the button of the microphone. Once the bank has it, it is heard whether the mark is still there or not; the smoke
prints which marks can go, and `tools/sound/cut/voices.py` lists what is waiting.

**One bank for every branch.** The bank may hold names this checkout has never heard of (it holds the camp, Pebble, Brrrr-9 and
Home). Nobody asks for them, and they only wait.

**An effect that rings in the key of the score** (`tuned`) is made anew in every key by its recipe, and a name in its row would
switch that off. So `Comb` and `Aah` keep an empty pair of brackets, and their recipes ask the bank for a kit of single notes,
`comb` and `aah`, by `struck` and `held`. What is only ever heard on one world (`umbra`, `diamond`, `unfold`, `let_go`,
`one_finger`) was recorded in that world's key instead: an event that moves to another world needs a new cut.

**What a player reads from a sound** is at the same moment in the recording as in the recipe, and has to stay there: the dark
1.70 s into `umbra`; the ground at the end of `starfall`, which starts 1.05 s ahead of it (1.40 s for the big star: it is played five semitones lower, and
lower is longer); the music box in `diamond` at 1.05 and
1.62 s; the beat of `one_finger`, 0.50 s; and `big_heart`, whose every take knocks at the same pitch, because three steps
up and one down are how the Cosmonaut says what is coming. Its row must never stray.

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
- **To make it again**: fetch the takes named in the manifest from the ElevenLabs account they were made with, run the ten
  cut scripts (`voices2` after `voices`, `mend` last), then `bank.py`.

Keep a copy of the bank somewhere safe. The takes can be fetched again only from that account.

## 5. What is left

Nobody has listened to any of this with a pair of ears. Every score below is a model's, given blind, and the same file can get
two points more or less on another day.

**Never recorded.** These play from their recipes, or are printed on the radio strip, and they will do.

| What | Where | Now |
|---|---|---|
| `Stride`, `SkateStop`, `RingShut`, `IceGoes`, `Fountain`, `Dunk`, `Hug`, `Freeze`, `Shatter`, `AuroraFalls`, `LightsOut`, `Opens`, `Turns`, `Horn`, `BoardTick`, `Vend`, `Caught`, `SnowHead` | Brrrr-9, on its own branch | `sfx/rink.rs`. They were written while the second session was at work |
| `aurora_1`, `blackice_1`, `resurfacer_1`, `resurfacer_down` | Brrrr-9 | printed |
| `blackbird`, `peel`, `Pane`, `sash`, `LastNote` | Home, on its own branch | `sfx/home.rs` |
| the 32 lines `home_*`, `wake_*`, `day_1`, `hollow_cards` | Home and the mornings at the camp | printed. Record them in one sitting: it is the end of the story |
| boss music for Pebble, Brrrr-9 and the Hollow Cosmonaut | | the fight's own music, or the written page |
| the garden gnomes | | nothing, and they are never to get anything |

**Recorded, and below 7 out of 10**, or not sure. Here is where the next credits should go.

| What | Score | What is wrong with it |
|---|---|---|
| `i_stab`, `i_kick`, `i_snare` | 3 | the instruments that go with the lullaby before the band comes in are stiff and boxy. Asked again in the second session, and nothing better came |
| `i_roll` | 4 | a dull attack. The same |
| `i_oo`, `i_wood` | 5 | recognisable, not lovely. The same |
| `hold_devil` | 7 | told nothing, the listener now hears turning wind and china, and still something mechanical in it |
| `unfold` | 6 to 8 | the umbrellas are corks, to somebody who does not know |
| `aah` | 6 to 8 | the same take got both |
| `beep` (first take), `giggle` (first take), `hold_suction` | 6 | from one blind hearing among older sounds, where the old ones got 6 to 8 as well |
| `one_finger` | 6 | for its hiss, which is 11 dB lower since. Not heard again |
| `bed_title` | 5 to 7 | dull, but it beat two new ones |
| `fight_moon` (second take), `fight_pebble` (second take), `whoopee` | 5, 6, 6 | could be from any game |
| `v_stars_1` | 4 and 9 | whispered, or perfect: the two hearings do not agree |
| `v_hand_shadow_1` | 5 and 6 | the weakest of the second sitting by both |
| `v_death_1`, `v_shot_moon`, `v_rang_1` | 5 in the strict round, 8 against their older takes | the pair of scores says it: better than it was, not yet good |
| `v_death_3` | 5 | the old reading. Fourteen new ones were asked for, and it won four hearings of six |
| `v_library_1`, `v_pinata_1`, `v_nest_1`, `v_eclipse_1`, `v_whiteout_1`, and six more for the road (`start_pebble_*`, `start_brrrr_*`, `shot_dark`, `hand_comes_1`) | 6 in the strict round | good, not more |

**To listen to first**, whoever has ears: `v_hollow_answer`, because everything in the last fight leads up to it. In
`v_hollow_front` a transcriber still writes "Go around" for "Go round", in the new reading as in the old; the listening model
hears it as it is written.

`i_tuba` and `i_acc` (an accordion) were recorded and are not in the bank: no score has a part for them. `band.py` cuts
them when they are named.
