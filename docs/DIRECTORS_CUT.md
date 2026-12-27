# ASTROBONK: the Director's Cut

This is the creative plan for turning a working build into a game people remember. It sits on
top of the direction the user locked on 2026-09-26 (`PROJECT_STATUS.md` §2). `GDD.md` stays the
source for rules and numbers; where this file and the GDD disagree about how the game should
**feel, look or sound**, this file wins. `docs/BUILD_PLAN.md` keeps the package list.

## The film in one line

A very small astronaut is a very long way from his turtle, and every dead signal in the solar
system is standing in between.

**What it feels like:** a music box that turned into a riot.

**What the title means.** ASTRO is the astronaut. BONK is the turtle, named for the noise his
head makes on the tank glass when Milo comes home. The game never says so until Milo's
turtle cam finally shows the name tag. The last sound in the game is one small *bonk*.

## The honest review (2026-12-25)

The rules underneath are in good shape: sixteen weapons that behave differently, a horde of
1,200, bosses, four-player co-op, a real test harness. What the player sees, hears and touches
is a prototype.

| What I found | Why it hurts |
|---|---|
| The "tiny planets" are not tiny. The Moon is 140 m in radius, about 100 seconds to lap. The horizon barely bends. | The one idea nobody else has is not on the screen. |
| The Moon has about six objects in view. The sky is 420 white cubes on a flat colour. Chests, shops and shrines are boxes and capsules. | Nothing to look at, nowhere to want to go. |
| The hero is a dark mannequin. Every weapon is the same box, and it does not swing. | The player never feels like *someone*, or like they did the hitting. |
| The original enemies are single-colour blobs with no faces. | Nothing is funny and nothing is frightening. |
| Bodies vanish when they die. Particles are cubes. | A horde game lives on the joy of the kill. |
| No jump buffering, one fixed jump height, instant turning, a narrow 45 degree view. | It reads as stiff even when the numbers are right. |
| Every sound is one to three test tones. One 32 second loop plays everywhere. | Half of "feel" is sound. |
| The HUD is lines of debug text in the engine's default font. | It says "unfinished" every second of play. |
| There is no turtle anywhere. | There is no reason to go home. |

## Five signatures

These are the things a player tells a friend about. Every one comes out of the premise, so no
other survivors game can have them.

1. **Worlds you can run around.** The planets shrink until you feel them turn under your boots:
   a lap of the Moon is about 45 seconds. Things come over the horizon head first. Run far
   enough and you meet the tail of your own horde. Go fast enough and you start to float,
   because on a planet this small speed really is lift. A maxed-out speed build can reach orbit.
2. **Bonk them into orbit.** Nothing you kill disappears. It gets knocked off the planet,
   tumbles up, and stays up. By the boss your little world is wearing a glittering ring made of
   everything you bonked, and the results screen is a photograph of it.
3. **Milo has a face.** Two eyes in a dark visor that blink, widen, squint and go round with
   fear. The weapon is in his hand and he swings it. The rest of his arsenal floats around him
   like moons, so you can read a build at a glance. When he slides, he slides on his back, on
   the turtle shell he painted on his own pack.
4. **Bonk's lullaby.** One small tune on a music box. Every world plays it in a different
   costume, gems ring its notes when you pick them up, and nobody hears it finished until the end.
5. **The turtle cam.** A grainy feed from a tank in a kitchen a very long way away. It is on the
   title screen, it comes back between planets, and it is why you press Start again.

## The rules of the look

- **The pause test.** Freeze any random second of play. If it would not go on the store page, it is not done.
- **Shape, then colour, then detail.** Every enemy is identifiable as a black cut-out. Every
  enemy has eyes. Danger is always the same warm red-orange and nothing friendly ever uses it.
- **One light, one mood, one accent per world:**

| World | Mood | Ground | Sky | Accent |
|---|---|---|---|---|
| The Moon | lonely | silver lavender, indigo shadow | ink navy to teal, a huge blue Earth | gold foil and mint crystal |
| Mars | angry | burnt orange strata, cream bands | dusty rose haze | turquoise thorns |
| Pebble | silly | bubblegum and cream | candy violet | lemon |
| Brrrr-9 | cold | white and cyan ice | green aurora on black | hot coral |
| The Dark Moon | afraid | wet violet black | nothing, and things that blink in it | magenta fungus |
| Home | home | one small green hill | real blue, real clouds | a turtle |

- **What you see is made in code.** Meshes, textures, the typeface and the icons: it is part of the
  game's identity and part of the joke. **What you hear is recorded** (the user's decision,
  2026-12-25): effects, instruments, bands and voices, with ElevenLabs. `docs/SOUND.md` has the idea,
  the cast and how it is done. The tune, the desk and the arrangements are still the game's own.
- **Funny first, then frightening.** E10+. The jokes are in the shapes and the sounds; the fear
  is in the dark side of the planet and in what The Static is.

## The story, as small as possible

Milo's capsule went down on the Moon. The Static is what is left of every signal nobody
answered; it does not kill him, it *rewinds* him, so he always wakes at the crash site with a
little more suit than last time. Each world gives back one piece of the antenna, and each piece
makes the turtle cam a little clearer. The last world is Home: a green planet the size of a
garden, one house, one tree, no enemies. You just walk. A turtle comes over the horizon, slowly,
because he is a turtle.

## The four acts of the build

Each act ends with a build the user can play. An act is done when its scenes pass the pause
test on screen, the smoke matrix and the co-op run pass, and the act's own checks below are met.

### Act I. The first minute
The game a stranger judges us on: title screen, suit, drop, first swing, first level-up.

| Lane | What it delivers | Done when |
|---|---|---|
| **I-A World** | Planet scale, terrain built to be played on (bowls to surf, lips to launch from), a painted sky with an Earth you want to go to, a toon ground, dense set dressing, real models for the chest, shops and shrines | A lap of the Moon is 40-50 s; the horizon visibly curves in every frame; at least three landmarks in any view |
| **I-B Feel and Milo** | Jump buffering, variable jump, turn weight, speed as lift, a wider camera that opens up with speed; Milo's proportions, eyes, held weapon, swings, floating arsenal, shell slide | A minute of movement with no enemies is fun on its own |
| **I-C The kill** | Launch into orbit, the ring, a particle system that is not cubes, impact timing | The ring is visible from the ground by minute three and from space on the results screen |
| **I-D Sound** | A real desk (layers, room, ducking), every effect, instrument, band and voice recorded, the lullaby, a score for every world, gems in key, Mission Control on the radio | Eyes closed, you can tell a hit, a crit, a kill, a gem and a hurt apart |
| **I-E Face of the game** | An original typeface, mission-patch icons, a new HUD, level-up cards, the title diorama | No default font or debug text line anywhere |

**The clock of the first minute** (bot runs, Moon, Mars and Dark Moon: `enemies::receive`). The iris opens on Milo,
who is looking at us, and on six of them behind his back, who are looking at him. First bonk within four seconds of standing still, one second of running at
them. First level-up inside ten seconds, the second by twenty, the fourth card by the end of the minute. The GDD had a
minute of "I have room" here, and in practice that was fifteen seconds of an empty field and the first card at 0:35.

### Act II. The horde
Every enemy redesigned with a face and a silhouette, animated on the GPU so 1,200 of them can
run, bite and wobble; elites and bosses with entrances and presence; the Hollow Cosmonaut;
planet events; a score for every world. (Packages P09, P11, P13, P20, P22 fold in here.) The
faces, the bodies and the scores are done with Act I; the brief for the rest is `docs/ACT_TWO.md`.

### Act III. The journey
Planets in order as a journey, the crash site as a place you walk around in, suit pieces you can
see, the turtle cam, Pebble, Brrrr-9 and Home. (P15, P17, P33, P34, P35 and the story half of P16.)
The brief is `docs/ACT_THREE.md`.

### Act IV. Tell it again
He is telling the turtle how he got home, and he exaggerates: every harder run is a lie he adds. Your own ghost, one
story a day that everybody tells alike, quests as notes on a fridge, a telescope into his own ring, hats, chests you
throw round the planet and catch as something else; then gamepad, performance, balance from the user's own playtests and
a last look at everything. (P21, P23-P29 and the rest of P16. Guest rights in co-op, P14, are done.) The brief is
`docs/ACT_FOUR.md`. Its last page is the last secret of the game.

## How we work

- The director writes the brief, plays the result, and looks at the screenshots. Nothing lands
  on the strength of a report.
- About two builders at a time, on lanes that touch different files, each followed by a reviewer
  who did not write the code.
- The hard rules in `CLAUDE.md` still hold: co-op stays host-authoritative, world layout stays
  deterministic, presentation never simulates.
