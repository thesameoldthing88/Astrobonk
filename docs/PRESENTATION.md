# ASTROBONK: how the picture is made

Everything between "the simulation decided" and "the player saw it". Each module explains itself
in its own header; this page says which module owns what, what may talk to what, and the rules
that keep it looking like one game. What it should *look* like is `docs/DIRECTORS_CUT.md`.

## The one rule

**The picture reads the simulation. The simulation never reads the picture.** Nothing on this
page is registered in `headless.rs`, nothing here is gated on the net role, and nothing here
rolls the seeded RNG. A joiner's machine draws the same things from what the host streams.

If a simulation system wants something drawn it does not take a renderer resource (headless has
none). It writes a message, or it hands over a closure:

```rust
crate::fx::draw(&mut commands, move |b: &mut Bits| b.boom(at, up, 4.0, tint)); // no-op in headless
```

## Who owns what

| Module | Owns | Told by |
|---|---|---|
| `toon` | Light in bands, ink, rim, each world's colour grade. A patch of Bevy's own lighting, so every lit thing is toon without asking | the planet |
| `sky` | Everything past the horizon, on a dome round the camera: nebula, stars, sun, Earth, the air that hugs the world. Reads the run's sun; paints every pixel itself | `daynight`'s `SunDisc` |
| `ground` | The planet's skin: eighty patches of mesh over `relief`, painted per pixel in flat tones. Patches behind the horizon are not drawn (`Regional`) | `GroundRoot` |
| `scenery` | What stands on it, baked into a few dozen regional meshes; the grind rails; the looks and small performances of everything you walk up to (`dress`); Mars's dust storm (`dust`); and the clear view past all of it (`make_way`) | `SceneryRoot`, `Interactable`, `Pot`, `ChargeShrine`, `DustStormVis` |
| `milo` | The body every suit dresses, its poses, its face, `Milo.gait` (what his boots are doing) | `Player`, or a `Puppet` |
| `armory` | One model per weapon, how it is held, where its barrel ends (`muzzle`) | `WeaponFired` |
| `shots` | A weapon's work once it has left the hand: what flies, its ribbon, beams, lightning, fields, swings | `Projectile`, `Beam`, `Arced`, `WeaponFired` ... |
| `bits` | Every puff, spark, star, chip, ring and stroke, in three meshes | anybody |
| `orbit` | The dead: the hold, the launch, the twinkle, and the ring they make | `Gone` |
| `horde` | Who the enemies are: their bodies, their faces, how they move, what a hit, a wind-up or a death looks like on them, what lightning and cold leave on them (`marks`), and the light round an elite. All of it posed on the GPU from the 32 bits `horde::act` writes on each body | `Enemy` and what it is about to do |
| `prints` | Boot prints, the shell's trough, step and landing dust, rail sparks | `Milo.gait` |
| `pickups` | What loot looks like, how it is thrown, bounces and is pulled in | `Pickup` |
| `events/` | What the sky does twice a stage, a module each: the show, and `Air`, the one word on what an event does to the sun, the light and the air of the place (`daynight` and `sky` read it; neutral while there is none). `gaze` is everybody looking at it | `events::Event`: which, since when, its seed |
| `input` | What a hand is doing, whatever it is holding (see "Hands") | keys, mouse, pads |
| `rumble`, `lean` | What can be felt, and the help for a stick | `PlayerState.blows`, `Shake`, `TechFxMsg`, `Gone`, `Telegraph` ... |
| `farewell` | The last picture of a run (bonked into the ring, or standing under it) | `RunPhase::Dead`, `RunResult` |
| `film`, `gallery` | Dev cameras: see "Looking at it" | flags |

## Rules of the look, in code

1. **Colour law.** What you do is cream, gold and the weapon's own colour. The warm red-orange
   (`Bits.danger`, from the palette) means *this will hurt you* and nothing friendly wears it.
   Enemy shots are magenta. Both follow the colour-blind setting, so never write the numbers.
2. **Paint does not fade.** Shapes swell, thin and vanish; they do not go transparent. Edges are
   hard. If something needs a glow, give it a second flat band, not a gradient. (The one that is
   a gradient all the same is the light round an elite, `horde::EdgeLight`: in flat bands it was a
   sticker cut out with scissors, and it has to be a light.)
3. **Ink is for things.** Lit and opaque gets a black outline for free. Smoke, dust and splashes
   are opaque with a zero normal, which the ink pass reads as *soft*: outlined in a darker shade
   of their own colour. Light (`BitSheet::Glow`) gets none.
4. **An unlit colour of 1.0 is not white.** The grade lands it near 175 of 255. Near-white wants
   about 1.7. `bits::{CREAM, WHITE_HOT, GOLD}` already account for it.
5. **Hitstop belongs to the body, not the game.** A body holds before it flies (`orbit`); the
   clock only stops for bosses and evolutions (`fx::Hitstop`).
6. **Photosensitivity.** `Bits.calm` means nothing may flicker, strobe or flash more than the
   shared gate (`fx::FlashGate`) allows. Check it before adding anything that repeats. And for
   everybody: nothing blinks three times a second. A body in the crowd is white for at most a tenth
   of a second in every third of one (`horde::act`, `FLASH`); what hits it in between makes it flinch,
   and it keeps its face. A boss only pales, and no oftener. Whatever lights up more than a corner
   of the picture is filmed and measured: `tools/dev/flashes.py` must not say FAIL.
7. **Nothing you fire hides what comes for you.** Clouds, stars and lasers keep to a share of the
   picture however near the lens they are (`bits::CLOUD_SHARE` and its neighbours); smoke goes
   outward and leaves the middle open. And whatever is his on the ground lies under the warnings:
   a `band` does that by itself, everything else is painted inside `bits.under(|b| ...)`.
8. **Budgets.** `MAX_BITS`, `MAX_STROKES`, 900 prints, one mesh each. Decorative bits are
   `.filler()`, which gives way first when the sky is full.
9. **Pick the colour the screen should show.** The sun, the exposure and the tone curve are undone
   for you: `scenery::paints(world).lit(0xRRGGBB)` is the paint that looks like that in full sun,
   `.glow(0xRRGGBB, how)` a light that looks like that day or night (`toon::scene_color`).

10. **Light on the ground is paint in the ground.** No ground here is flat enough to lay a sheet over.
   A lamp is a `ground::Lamp`; whatever moves goes on the glow sheet of `bits`, which the ground
   may poke up through without cutting it.
11. **Nothing in front of the lens.** What stands tall in `scenery/` ducks out of it by itself
   (`make_way`), and a big one of the horde has a porthole cut in it (`horde/sight.rs`, `porthole` in
   horde.wgsl). Anything else that can come between the camera and him has to think of it.
12. **What is there for three pictures has not been seen.** At 30 metres a second a shot has arrived
   after a tenth of a second, and it left from behind his back. Whatever is that quick leaves its line
   in the air a moment longer than itself (`shots::AFTERGLOW`), pulled in after it from behind, and
   lands with a star on the skin of whoever it hit, on the side it came from.
13. **What the sky does is over there.** An event comes over the horizon he is looking at and stands to
   one side of the middle, where the radio is; and whatever is as big as a house opens where he is.
14. **A great one comes on one stroke.** First there is only what comes before it: ground that swells, a
   band that builds up. Then, in a single picture, all of it: the body, the blow, the jolt under every
   pair of boots, the dust, the crowd that stood there in the air, and the name on the glass
   (`bosses::stroke`). Nothing of it trickles in early, and nobody's name is read out before he is there.

## Drawing something new

- Something that happens once: `Bit::new(shape, pos, up, size, life, colour)` with `.vel`, `.to`
  (colour at the end), `.after` (a delay), `.falls`, `.drag`, `.spin`. Ask for what you mean
  first: `hit`, `star`, `leave`, `puff`, `smoke`, `chip`, `shatter`, `ring`, `glint`, `zap`,
  `dust`, `cheer`, `boom`, `splat`, `ragu`, `scorch`. Smoke is `bits::SMOKE` or the world's own `Bits.dust`.
- Lightning is `Shape::Bolt`: ink, colour and a white wire, from head to head, never through the middle
  of a body. `Shape::Zap` is a crackle, for what is small.
- Red on the ground is dinner (`ragu`: tomato, pasta, basil) or it is danger. It is never blood.
- Something that is there while it is there: a stroke, drawn again every frame after
  `bits::step`: `ribbon`, `cord`, `band` (the edge of a field on the ground), `shaft`; `laser` with
  the `wash` it throws on the ground and, for too much of it, a `coil`; `beam` for a bolt in ink
  (theirs, and whatever has to be seen as a thing).
- Whatever belongs to one astronaut is drawn inside `bits.of(owner, |b| ...)`: a friend's comes out
  thinner on your screen, and yours on his.
- Something that stands on a world: model it in `scenery/` (y = 0 is the ground, +Z its front),
  give it a `What`, a footprint and a height in `scenery/plan.rs`, and place or strew it there.
- Something with a body: build it with `meshkit::MeshData`, share it with `milo::shared(key)`,
  paint it in its vertices and give it `milo::paint()`, so it costs no new material.
- Anything stage-scoped that should still be there behind the results is also `Keepsake`.

## Hands

Somebody can lie on a sofa with a pad and never touch anything else, and somebody left-handed can put
every key where he wants it. The words on the glass are always about what is in his hands.

**One table, one reader.** `input.rs` has every verb there is (`Act`) and what does it (`TABLE`: keys, the
mouse, a pad), looks at the devices once a frame before anybody asks, and is the only place that does.
Everybody else asks `Acts` whether he JUMPS, never whether SPACE is down. What he has changed is
`MetaSave.hands` (`Habits`), on the pages HANDS and FEEL of the settings. The bots write `InputIntent`, as
they always did, and answer a page with `Acts::poke`.

**A verb in a line is its name in brackets.** `"[use] Open the chest (25 gold)"`, `"[walk] to move."`:
`ui::caps` draws the key as it is set now, or the button of the pad, and draws it again within a frame of
him taking up the other one. Never write a letter. A cap by itself is `kit.key(p, Act::Use, size)`; all the
keys that do it, `kit.keys`. The buttons of a pad are shown by *where* they are, four dots and one of them
filled, because that is right on every pad there is; what is no button has a drawing of its own
(`ui::marks`, sheet `--dev --sheet marks`).

### The finger

There is one focus in this game and it is a glove: his, in the colour of the suit he has on, cut out like
every other sticker (`ui::glove`), with a line drawn round what it points at, by hand, that does not
quite close. It is not a frame, because a frame is what the pages are made of already: half of what lies on
them is a rectangle with an outline, and one more is not seen. A hand is. It flies from tape to tape in a
tenth of a second, a little too far and back; the line is thrown after it. On the wrist is what presses: the
lower button, or ENTER; two arrows where there is something to push to and fro; nothing where there is
only something to read.

- It is laid down by the first arrow, D-pad or stick, on the one thing most people want (`First`), or where
  it was when the page was last up. Whoever *takes up a pad* is shown where he is, and that press is no
  answer yet. The mouse moves, and it is gone.
- What a button does when it is pointed at (tips, the numbers before and after, the suit that turns round)
  it does for the glove, because the glove sets the same `Interaction`.
- The hand never lies on what is written: it comes from below on the right, or from whichever other side it
  covers the least (`glove::Side`). The line under a tape is mostly about that tape. At one line of many it
  lies flat, at the end of that line, like a hand printed in a margin.
- Where it goes is `finger::step`: the nearest thing that way, where straight on counts for more than
  near, a list is gone through first, and past the end of a page it stays. Pages lie on layers
  (`GlobalZIndex`): it only ever sees the top one.
- A line of a list is a `Spot` with `sideways`: LEFT and RIGHT move what is on it. A list longer than its
  page scrolls along; the stick that looks round turns it, too.
- YES is the lower button and BACK the right one, everywhere. The one big button of a page also answers to
  the menu button (`Act::Big`), wherever the glove is.

A new page gets a stop in `input::reach` and, if it is not obvious, a `First`; `--dev --reach` then says
whether a pad gets everywhere on it and home again.

### The pad, and why it lies like this

| | in a run | on a page |
|---|---|---|
| left stick, D-pad | walk. A small push is a small step | the glove |
| right stick | look round | turn a long list |
| lower button, **left trigger** | jump; held, higher | yes |
| right button, **right trigger** | slide; in the air, slam | back |
| left button | use | deal again |
| upper button | the lamp | never this card again |
| right bumper | blink | next page |
| left bumper | nothing | skip; page before |
| menu | pause | the big button |

The thumb that looks round is wanted on its stick all the time: half of what comes for him comes from
behind. So the two verbs a run is made of lie under the first fingers as well, where they cost no thumb, and
on the four buttons they lie next to each other, so that a thumb rolls from the jump into the slam. What is
pressed once a minute has what is left. The left bumper does nothing in a fight, which is why it is the one
that throws a hand of cards away.

- **The look.** The push is raised to the power of 1.75 (a third of the way over is a seventh of the speed: to
  aim), and at the rim it winds up in a fifth of a second to 7.3 radians a second: half a turn takes 0.6
  s, as with a mouse. A push along one axis takes a little off the other.
- **The dead zone** is 0.18 to begin with, round, and starts from nothing at its edge. New sticks come back to
  within 0.08 of the middle, worn ones to 0.15. The page FEEL shows both sticks as they are.
- **What is in his hand** is what he touched last, and a stick that leans by itself has not been touched: where
  each one lies is learned while nobody pushes it.
- **A little help** (`lean`): while the stick that looks rests and he walks, the view leans to the nearest
  trouble, never faster than 0.9 radians a second, eased in and out, and never for a mouse.

### What can be felt

`rumble` listens to what the sound and the shake listen to, and nothing in the fight knows about it. The
heavy motor is what hits him, by how much of him it takes. The light one is what he hits: a single blow is a
tap, forty a second are a purr. A slam, a ground pound and a boss that falls are a thump; a level is two small
knocks. In the 0.4 s before something comes down where he stands, both rise: it works in the dark and with
the sound off, and it is only ever for what would hit *him* (it asks the same marks `peril` draws). The one
thing in it that is somebody else's is the Cosmonaut's heart: three beats, harder every time, and on the
fourth the ground lets go (`bosses::beat`). It is
silent under every page and after the end of a run. 70 percent to begin with; nothing, if he has turned the
shake off and not said otherwise.

### One press is one answer

A key that shuts a page says nothing on the next one until it has been let go of. On a pad this matters more
than it ever did: YES is the jump and BACK is the slide. Whoever acts on a press uses it up (`Acts::take`,
`Acts::spend_all`); a page that nobody asked for does not listen to a thumb that is still jumping
(`Acts::deaf`). Each of these was a bug once, or would be one now. `tools/dev/pads/shut.txt` tries them all.

| | until now | now |
|---|---|---|
| ENTER on the finger, on a page with a big button | cleared for this frame | the press is the finger's (`take(Yes)`): the big button does not hear it |
| ESC in the settings, over the title or the pause | cleared for this frame | used up: the page under them stays |
| ESC, ENTER on the join card | cleared for this frame | used up; while he types, letters are letters and only ESC and ENTER are verbs; and who types does not point, so ENTER is CONNECT wherever the finger was |
| ALT+ENTER | ENTER cleared | a verb of its own (`Act::Screen`), and nothing else hears either key |
| two presses while a tape is going across | the first one wins (`Peel`) | the same |
| a hand of cards comes up (L31, L75) | deaf for 0.3 s, to every key | deaf for half a second to whatever he jumps, slides or blinks with, and for as long as he goes on hammering it; the figures and R, B, X count at once |
| E opens the shop, E shuts it (L50) | `put_away`: E, ESC, ENTER, 1 and 2 cleared for this frame | `spend_all`: everything pressed is used up until it is let go of; walking goes on |
| ESC shuts the shop or a chest | the same, or the pause came up behind it | the same |
| 1 answers a chest while a hand of cards waits behind it (L75) | cleared with the rest | the same, and the cards are deaf to it besides |
| YES takes a card, BACK leaves a shop | there was no pad | no jump and no slide until the button has been let go of |
| ESC on "sure? it ends here." | shut the whole pause page | a no: the question goes, the page stays |
| the last picture of a run | SPACE, ENTER, ESC after 1.2 s | JUMP, the big button, BACK after 1.2 s |
| the receipt | SPACE after it has landed, ENTER and ESC at once | whatever he jumps or slides with only after it has landed, the rest at once |

## Looking at it

A picture nobody looked at is not done. All of these work on a software renderer.

```bash
QUICK=1 tools/dev/build.sh                          # a minute; for looks, not for feel or speed
tools/dev/film.sh kill  /tmp/shots/kill --seed 7    # the real game at a fixed 30 fps -> mp4 + sheet
tools/dev/film.sh arms  /tmp/shots/bell --arms "cosmonautsbell"
LIMIT=400 tools/dev/film.sh death /tmp/shots/death --seed 7 --every 8
tools/dev/win.sh 60 /tmp/shots/run --dev --autodrop --botinput --autopick
./.astrobonk-bin --dev --gallery suits,faces,arms --photo-out /tmp/shots/g
SIZE=1280x800 tools/dev/win.sh 7200 /tmp/shots/e --dev --hurry --pad tools/dev/pads/evening.txt   # somebody plays
SIZE=1280x800 tools/dev/win.sh 7200 /tmp/shots/r --dev --autodrop --hurry --reach                 # can he get there
```

`--pad` takes a script or a line of one (`"wait 2; press south; stick left 0 1 for 1.5"`; `input::robot` has the
words) and ends with `PAD OK` or with the line it could not do. Give both of them time, they end by themselves: an
evening has taken half an hour here and all the pages an hour, on a day when the machine had others to serve.
`--reach broken` lays a button where no finger gets and shuts a door, to show that `--reach` would notice.
`--felt` prints what both motors do, `--paced 8` holds the game to eight pictures a second and counts them.

`film.rs` lists the scenes and `gallery.rs` the sheets. A new effect gets a scene.

For the world itself there is photo mode, which poses the camera, the hero and the sun and hides
the rest. `photo.rs` lists the shots:

```bash
tools/dev/win.sh 60 /tmp/shots/moon --dev --autodrop --seed 7 --photo space,crash,play:7@dusk
tools/dev/win.sh 60 /tmp/shots/mars --dev --autodrop --planet mars --photo chest:open,look:idol
ASTROBONK_WGSL=$PWD/src ./.astrobonk-bin --dev ...   # the world's shaders from disk, no rebuild
```
