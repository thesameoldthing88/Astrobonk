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
   and it keeps its face.
7. **Nothing you fire hides what comes for you.** Clouds, stars and lasers keep to a share of the
   picture however near the lens they are (`bits::CLOUD_SHARE` and its neighbours); smoke goes
   outward and leaves the middle open.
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

## Looking at it

A picture nobody looked at is not done. All of these work on a software renderer.

```bash
QUICK=1 tools/dev/build.sh                          # a minute; for looks, not for feel or speed
tools/dev/film.sh kill  /tmp/shots/kill --seed 7    # the real game at a fixed 30 fps -> mp4 + sheet
tools/dev/film.sh arms  /tmp/shots/bell --arms "cosmonautsbell"
LIMIT=400 tools/dev/film.sh death /tmp/shots/death --seed 7 --every 8
tools/dev/win.sh 60 /tmp/shots/run --dev --autodrop --botinput --autopick
./.astrobonk-bin --dev --gallery suits,faces,arms --photo-out /tmp/shots/g
```

`film.rs` lists the scenes and `gallery.rs` the sheets. A new effect gets a scene.

For the world itself there is photo mode, which poses the camera, the hero and the sun and hides
the rest. `photo.rs` lists the shots:

```bash
tools/dev/win.sh 60 /tmp/shots/moon --dev --autodrop --seed 7 --photo space,crash,play:7@dusk
tools/dev/win.sh 60 /tmp/shots/mars --dev --autodrop --planet mars --photo chest:open,look:idol
ASTROBONK_WGSL=$PWD/src ./.astrobonk-bin --dev ...   # the world's shaders from disk, no rebuild
```
