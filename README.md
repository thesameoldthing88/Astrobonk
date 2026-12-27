# ASTROBONK

*One astronaut. One turtle. Some distance between them.*

![The title screen: Milo sits on the edge of a small moon, next to the word ASTROBONK. The O is a turtle's shell.](docs/pictures/title.jpg)

Milo has crashed on the Moon. At home, on a kitchen counter, next to one warm lamp, somebody is waiting for him, and
he is a turtle, so he is good at it. Between the two of them lie a few very small planets and everybody who lives there.

ASTROBONK is a survivors game in 3D, on planets you can run round in 45 seconds. Your weapons fire by themselves; you
steer. Slide into a crater, jump off its lip, float over the horde and come down on it.

| | |
|---|---|
| ![A small astronaut has just hit a boombox twice his height with a wrench. It has crosses for eyes](docs/pictures/bonk.jpg) | ![A crowd on the Moon closes in on him. Mission Control says: Suit's good. Air's good. You're the weak part.](docs/pictures/moon.jpg) |
| ![Judge Anubot looks over the crowd on Mars, with a gavel and a pair of scales](docs/pictures/judge.jpg) | ![The Dark Moon. Mission Control says: I've put my lamp on as well. It doesn't help. I just thought I would.](docs/pictures/darkmoon.jpg) |

Twice on every planet the sky has an idea of its own, and at the end of every planet somebody is waiting who is three
fights and not one.

| | |
|---|---|
| ![An eclipse: the Earth has moved in front of the sun, the ground is dark red, and the whole horde has stopped to stare](docs/pictures/eclipse.jpg) | ![The ground of the Moon bursts open and a gigantic caterpillar made of old space helmets looks down at him](docs/pictures/tower.jpg) |
| ![A snowstorm that is only bad reception. Something as tall as the sky walks through it, and it is wearing his helmet](docs/pictures/whiteout.jpg) | ![A red telephone box has come down in the middle of a crowd on the Dark Moon. It is ringing](docs/pictures/telephone.jpg) |

Whatever you hit hard enough goes **into orbit and stays there**. At the end of a run the planet has a ring, and it is
made of everybody you bonked.

![The last picture of a run: the Moon smiles and wears its ring, and he drifts past it with crosses in his visor](docs/pictures/ring.jpg)

- **Three planets** with hills that are worth something: the Moon, Mars, the Dark Moon.
- **A horde of old machines** that used to call somebody and got no answer: an alarm clock nobody turned off, a boombox with
  fists, a toad that swallowed a gramophone. They look at you, they lean into a run, and there can be 1,200 of them.
- **Seven neighbours** who are worse, because you know them: a vacuum cleaner, an answering machine, a garden gnome that
  has not moved. Has it?
- **Nine bosses**, two small ones and a great one to a planet.
- **Twelve suits** for one astronaut, 16 weapons that turn into 16 other weapons, 39 things to find, 23 tomes.
- **Up to four players.** A friend can come in at any time, use everything and be picked up again when he falls over.
- **Everything you see is made in code.** There is no model, no texture and no font file in this repository: the typeface
  is drawn by `src/ui/typeface.rs` when the game starts, and the icon on the task bar is a photograph the game took of him.
- **Everything you hear was recorded** (with ElevenLabs), and the recordings are *not* in this repository. Built from here, the
  game plays the sounds it makes up itself. [`docs/SOUND.md`](docs/SOUND.md) says why.

It is being built in four acts, and two of them stand: the game can be played from the title to the end of a journey over
three planets, with a mouse and keys or with a pad. [What is there and what is not](PROJECT_STATUS.md).

## Play it

You need [Rust](https://rustup.rs). On Ubuntu `tools/dev/setup.sh` installs the libraries as well.

```
cargo run --release
```

The first build takes a while. Then:

| keys | a pad | |
|---|---|---|
| **W A S D**, mouse | left stick, right stick | run, look |
| **Space** | lower button, or the left trigger | jump. Hold it to go higher, press it as you land to keep your speed |
| **Shift** or **Ctrl** | right button, or the right trigger | slide. In the air: slam |
| **E** | left button | chests, shops, shrines, the way out |
| **F** | upper button | flashlight |
| **Q** | right bumper | blink to the other side of the planet, once you have found the thing for it |
| **1** to **4** | stick or D-pad, lower button | pick a card (**R** deals again, **B** bans one, **X** skips: left button, upper button, left bumper) |
| **arrow keys**, **Enter** | stick or D-pad, lower button | every page of the menus (back is **Esc**, or the right button) |
| **Esc** | menu button | pause and settings |
| **F11** | | full screen or window |

Every one of them can be changed: SETTINGS, HANDS. Plug a pad in whenever you like, and the words on the screen follow
whatever you touched last. For tired hands, jump and slide can be PRESS ONCE instead of hold (SETTINGS, FEEL).

**With friends:** one of you presses HOST CO-OP and reads out the address on the screen, the others press JOIN CO-OP and
type it. Same home network, or UDP port 5011 forwarded by the host. Everybody needs the same build: the six letters
next to QUIT have to match.

**If something bothers you:** screen shake, flashes, colours for colour-blind eyes, captions, text size and a few helping
hands are all in the settings, also in the middle of a run.

## Look inside

| | |
|---|---|
| [`docs/DIRECTORS_CUT.md`](docs/DIRECTORS_CUT.md) | what this game wants to be, and the briefs for [Act II](docs/ACT_TWO.md), [Act III](docs/ACT_THREE.md) and [Act IV](docs/ACT_FOUR.md) (they give away the ending) |
| [`docs/PRESENTATION.md`](docs/PRESENTATION.md), [`docs/SOUND.md`](docs/SOUND.md) | how it looks and moves, how it sounds |
| [`CLAUDE.md`](CLAUDE.md) | the rules of the code and a map of the modules |
| [`docs/TECHNICAL_REFERENCE.md`](docs/TECHNICAL_REFERENCE.md), [`docs/KNOWN_ISSUES.md`](docs/KNOWN_ISSUES.md) | how it works, and what does not |
| [`GDD.md`](GDD.md), [`DEVLOG.md`](DEVLOG.md) | the design it started from, and everything that has happened since |

Rust and [Bevy](https://bevyengine.org) 0.18, `bevy_replicon` for the network. `tools/dev/` can play the game without a
screen, photograph it and film it.

No licence has been chosen yet.
