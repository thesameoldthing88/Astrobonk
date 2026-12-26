# Act III: the way home

The director's brief for packages P15 (Pebble), P17 (Brrrr-9), P33 (the journey and the crash site), P34 (what he
brings back), P35 (the story, Home) and the half of P16 that belongs to the story (the door, the postcards). `GDD.md`
§3, §8 and §10 have older versions of all of it; where they disagree, this page wins. The rules of the look and the
tone are in `docs/DIRECTORS_CUT.md`; Act II (`docs/ACT_TWO.md`) comes first, because its last boss opens the last
door.

## What this act is for

Act I made one minute good and Act II makes ten minutes good. Act III is the reason to play the eleventh: there is a
turtle, he is waiting, and it is possible to get there.

**The idea of the whole act: it is one road, and there are two of them on it.** While Milo comes home world by world,
the player sees, between the worlds, on a bad television, five short scenes from a kitchen. A turtle looks at a door.
A turtle knocks on the glass. A turtle moves his rock, a little further every time. Nobody says what he is doing. The
last time we look, the tank is empty. He is on his way to meet him.

**And the idea underneath: somebody picks up.** Everything on this road once called out and got no answer. Milo rings
a bell on every world, and something always answers, and it is never who he hoped. On the last world somebody is in.

## 1. The road

Tiers and picking a planet go. There is one way home and a run is one go at it.

| | World | Clock | Lap at a run | What the world is about |
|---|---|---|---|---|
| 1 | **The Moon** | 10:00 | 47 s | learning, alone |
| 2 | **Mars** | 9:00 | 56 s | anger |
| 3 | **Pebble** | 6:00 | 15 s | being silly |
| 4 | **Brrrr-9** | 8:00 | 43 s, or 24 s if you let it carry you | the cold |
| 5 | **The Dark Moon** | 9:00 | 40 s | fear |
| 6 | **Home** | none | as long as you like | |

- A run goes on until he goes down or walks in at the door. What he carries comes along from world to world, as now.
- **How hard it is goes by where you are on the road** and how long you have been on it, never by a number you picked.
- The whole road is about forty minutes, and less for somebody who rings.
- The mini-bosses come at 70 % and 20 % of a world's clock, the boss by himself at 15 % (what it is today for ten
  minutes).

### The door, and the bell

The way out is not a teleporter. It is **a front door**: green, a round window, a brass knob, a mat, and at the bottom
a flap about the size of a turtle. It stands there in the open with no house round it, on the far side of the world
from where he lands, from the first second, with a lamp over it that comes over the horizon before it does. It is the
same door on every world. He does not know where it comes from. (It is the door of the house at Home. The player finds
that out by arriving at it.) It has a bell.

- **Ring the bell** (hold **E**, 1.2 s): it is heard over the whole planet, every head turns, and the boss comes
  *now*. Nobody has to: at his mark he comes anyway. Each full minute still on the clock when he falls is paid in
  gold, and every two minutes put one more card in his chest. This is the bet that makes the second hour of the game
  different from the first: leave the Moon at 4:00 with half a build, or at 10:00 with a whole one?
- When the boss is down the lamp turns warm, the door opens a hand's breadth, and light falls out on the ground. The
  marker on the glass points to it. The clock keeps running: he may stay and earn until The Static comes.
- Going in: the iris closes on the round window. (Whatever `Teleporter` is called in the code today becomes the door.
  `Thing` numbers and the wire stay. The host picks the spot when the world is built, `RunState::teleporter_dir`, so
  nothing else is new.)
- In a squad anybody may ring, and everybody reads who is at the door.

### Getting on where you left off

A world whose boss he has beaten once, on any run, is behind him for good. The chart lets him start on **any world up
to the first one he has not beaten**. That is Hades' bargain the other way round: what stays is how far the line is
drawn.

- Whoever starts further along lands with a **lunch box** ("Dot packed it. Don't ask how it got here."): at most six
  quick choices during the fall, worth about two thirds of what an ordinary run holds at that door. (Measure it with
  the bot: `pace.sh` over the whole road, and put the table in the DEVLOG.) First two weapons out of three, then
  tomes, then one thing out of a chest; the levels are shared out over what he took.
- **He can get home that way.** All five pieces of the mast, brought back on any number of runs, open the last door. A
  child who plays one world a day gets to the turtle. Doing the whole road in one breath is for the ones who want it
  to be, and has its own mark: gold (see section 4).

### What a death is

The Static does not kill him, it rewinds him. The last picture and the receipt stay as they are. Then the big button
is **WAKE UP** and he does, at the crash site. **R** on the receipt goes straight off again with the same suit from
the same world: one more run must never be further away than one key.

### As built (P33, the ground), where it is not what stands above

- **The host picks no spot for the door.** It stands at the pole across from where he lands, on every world, always
  (`door::stands`). So there is nothing to send, a joiner's machine cannot be wrong about it, and "the far side of the
  world" is a promise and not a roll of the dice. `RunState::teleporter_dir` is gone; the `Thing` numbers stayed, and
  the bell and his chest got two of their own. In the camp and at Home, where he has come for it, it stands a few steps
  in front of him.
- **While it rings nobody shoots, he neither.** Two notes, and not a sound besides. It lasts two and a half seconds: the
  notes run round the planet as two rings on the ground, and heads turn as the first one comes past. He can walk.
- **The tomes in the lunch box are lent.** In this game a tome is bought for Silver and slotted before the drop, so one that
  he is handed on the way down is his for this run and is not written into his save.
- **Two thirds of what?** Of what he can do. A bot walked the whole road, and what it can deal and take is twice as much
  behind every door, and more: two thirds of its *cards* were a quarter of its strength, and somebody with that lies on
  his back in six seconds. So the six cards are the best part of the box (weapons one or two cards
  short of finished, tomes of a high rank), and under them lies a whole layer of small things. The table is in
  `lunch.rs`, next to the bot's. He falls from 70 m, so that the box is empty just before he is down.
- **The Static Radio** brings The Static ninety seconds early, and on every world but the Moon that is before the boss's
  own mark. So then he comes with it. (Nobody came at all, and the way out never opened: `--journey` found it.)
- **`--planet` and `--from` are two things.** The first puts him down somewhere with nothing, for tests and for looking.
  The second is what the chart does.
- **After Home there is no dark and no chart.** The last door is the end of the run, and the last picture has the camera.
- **What a mini-boss is on Pebble and on Brrrr-9** is borrowed from their neighbours on the road until those lanes have
  their own (`content/journey.rs`, `Fight::minis`).

## 2. Between the worlds: five shots

When he goes through a door the next thing on the screen is the television, on its own, in the dark. Five to seven
seconds; any key after the first second goes on (in a squad the host's key does it for all). The next world is built
behind it, so it costs nobody any time. Then the chart for a second and a half, with a new piece of the dashed line
being drawn. Then the iris.

| Door | What is on | Dot, over it |
|---|---|---|
| The Moon | Snow, and for the first time the snow clears. A tank, a lamp, a turtle. He is looking at the kitchen door. He hears the click of the line, turns his head, slowly, and looks at us. | "There. That's him. Say something to him. ... He can't hear you. Say it anyway." |
| Mars | He walks up to the glass, five steps, and bumps it with his head. A hand in a cardigan taps back from outside, twice. He bumps it twice. | "He's knocking. I think it's a question." |
| Pebble | He is pushing his rock. He puts his head against it and leans. It moves by a finger. He rests. | "He's moving his rock. He won't say why." |
| Brrrr-9 | The rock is at the wall of the tank. He is on top of it, up on two legs, his front feet over the rim. He sees that he is being watched, and stops chewing. | "...I'm sure that's nothing." |
| The Dark Moon | The lamp is on. The lid is off. The tank is empty. | Nothing. After four seconds, from the next room: "...Now where did I put him?" Click. |

They belong to the doors, so every run that gets that far sees them in order; from the third time on each has small
variations. The picture is as good as the mast (section 4). On the title and in the camp the tank is as he left it:
from Pebble on the rock has moved, and nobody mentions it.

## 3. The crash site

He wakes there after his first death; before that there is only the Moon. It is **a small piece of the Moon, 17 m in
radius**, thirteen seconds round, with half a ship on it. It is the picture on the title page: **title and camp are
one place**, seen from far and from near. The title's big button takes the camera down out of the stars and in behind
his back, he gets up, dusts his knees, and the player is walking. Escape goes back up. If that flight cannot be made
without a seam, the iris does it, on his helmet.

Every page there is keeps its place in the menus, and has a thing in the camp that opens it (**E**):

| Thing | What it is for |
|---|---|
| **The door**, with the chart pinned on it | WHERE TO. Up to six turning worlds on one dashed line, chalk round the one he starts on. Only one to choose from: no page, just go. |
| The hatch of the ship | the wardrobe |
| The shelf, strapped down | the tomes |
| **The television**, on a crate, with a folding chair | He sits down. The picture fills the glass. No button does anything except tapping on the tank. Dot talks to the turtle now and not to him. Any movement gets him up again. |
| **The mast** | what he brought back, one piece on top of the other, each still looking like the world it is from |
| The washing line | the postcards he has found (section 8), and photographs of his last runs |
| The dummy | a flight bag on a stick, in a judge's wig: hit it, it shows the numbers |

Overhead hangs his own small ring: one of everybody he has ever bonked, and in between them, large, asleep, the five
big ones. (Leave room: Act IV puts a telescope here, a small fridge, a folding table and one button that says not to
press it.)

**It gets nicer.** With every piece of the mast somebody has been busy. Nothing says so; it is just there when he
wakes up.

| Pieces | What is new at the camp |
|---|---|
| 0 | smoke, one lamp that works sometimes, the chair still folded. On the television: snow, and in it, perhaps, somebody |
| 1 | the pole, with its flag. Half the string of lights. The chair is open |
| 2 | the dish. The parachute is an awning now. A kettle. A cactus in a boot |
| 3 | the coil round the pole. All the lights. A paper windmill |
| 4 | the horn: the camp has music, thin, as from a fairground two hills away. Hot chocolate |
| 5 | the lamp on top. **A second chair.** Nobody says who it is for |

In a squad it is the host's camp and everybody walks about in it, each in his own suit with his own pieces on. That is
the lobby. Nobody has to stand in a menu to wait.

## 4. What he brings back

Every boss leaves one thing for the mast and one thing for Milo, the first time he is beaten. Both stay for good, on
every suit, and his friends see them on him.

| World | For the mast | On his suit | What it does: scuffed, clean, gold |
|---|---|---|---|
| The Moon | **the pole**, a flagpole, the flag is still on it | **THE FEELER** off the Craterpillar, springy, a light on the end, on the crown of his helmet | It leans toward the nearest thing he has not found: chests; and shrines; and postcards. It quivers when he is close. |
| Mars | **the dish**, one pan of the Judge's scales | **THE EPAULETTES**, two gavel heads, brass | *Overruled.* One blow does nothing but go *tock*. Ready again after 60 s, 45 s, 30 s. |
| Pebble | **the coil**, a spring that went down one stair too many | **THE OTHER GLOVE**, white and much too big, on his left hand | What he picks up comes from further off: 25 %, 40 %, 60 %. It waves by itself now and then. |
| Brrrr-9 | **the horn**, the rink's loudspeaker | **THE BLADES** along his boots | He slides half as far again, and cuts what he slides through. |
| The Dark Moon | **the lamp**, the one from the Cosmonaut's shoulder | **THE LAMP**, its twin, on Milo's | Once in a run, when he goes down, it comes on, and he gets up again: with 40 %, 60 %, 80 % of his air. (One more line in the one death-save resolver, `items`.) |

- **Scuffed** the first time. **Clean** when that boss has been beaten three times. **Gold** on a run that began on
  the Moon and got through that world. No shop, no currency: it is paid in doing it.
- **The shell on his back is the map.** It has one big plate and six round it, and the camera looks at it the whole
  game. Each world he has left behind is painted on one of the six, by hand, in its own colours: a crater with a
  smile, a cactus, a marble, a skate, an eye. The sixth is a green hill with a door in it. When all six are done he
  paints the one in the middle, and we see who that shell was meant to be all along.
- What he has on is already on every machine, before anything of it is drawn: `src/worn.rs` (`Parts`, five times
  scuffed, clean or gold, and the plates), four bytes beside `NetHero`, with a hat and a dye for Act IV in them. The
  meshes are kept by what they are made of (`milo::look_key`).

## 5. Pebble

*Somebody was playing marbles with worlds and lost this one behind something.*

**Look.** A glass marble, 20 m in radius. Two bands, bubblegum and cream, wind from pole to pole *inside* the glass,
and on it always sits the one white highlight that every marble in every cartoon has: a window with four panes. (It
stays under the sun. It means that there is a room.) Candy violet sky, a hard little white sun, and other marbles
hanging in it. Toys as big as houses: blocks, a top still spinning, crayons stuck in like trees, windmills that turn
when he runs past. Four letter blocks lie about: K, O, N, B. Nobody says a word about it. Accent: lemon.

**The view.** The camera stands almost twice as far off, so there is a whole world under him with the horde running
round it like a merry-go-round. Gravity is 0.6: from the top of a jump the planet fits on the screen. This is the
picture for the store page.

**What only happens here: everything comes round.** Whatever is fired flies on, low over the ground, until it meets
somebody or has been once round the world. It hits what is behind you. If it finds you again you **catch** it: a smack
in the glove, and that weapon is ready at once. So an empty lane round the planet is worth looking for.

**The train.** A toy train on one track round the world, tilted by twenty degrees, three wagons, a whistle. It bowls
over whoever stands on the rails. The track can be ground on, all the way round, for ever. He can ride on the roof.

**Who lives here.** Everybody at three quarters of the size and at most 380 at a time (it is a small place), more of
them balls and jumpers. And one of its own: **THE WIND-UP**, a tin mouse with a key in its back. It runs dead
straight, rattling, right round the world, until the key has run down. Then it stands there. Hit it from behind and it
is wound up again, and goes the other way, through all its friends.

**Events.**
- **RECESS**, 20 s. A school bell. The horde drops what it was doing and plays: some skip, some chase each other in a
  ring, some hop squares. For six seconds nobody wants anything from you unless you start it. Then a ball falls out of
  the sky, five metres across, lemon yellow. Hit it with anything and it rolls once round the world over everybody in
  its way, and comes back from behind. Second bell: they all look at you.
- **HICCUPS**, 18 s. The planet has the hiccups. Six times, on the first six notes of the tune, a ring of dust, 0.7 s,
  and whoever is standing is thrown four metres up: you, them, the lids of the chests. Whoever was already in the air
  is not. What you hit while it is up there takes double and always goes into orbit.

**Mini-bosses.** **THE JACK**: a box on two feet with a crank that turns itself. It plays the tune, faster every time,
and where the last note is missing it *springs*: twelve metres up, nine metres round. The note before the last is your
cue. Hit the crank and it plays slower. **THE BALLOON DOG**: eight balloons, squeaking. Every one you pop goes off
with a bang that throws everybody back, and it gets smaller and faster. At the last but two its knot comes undone and
it flies round the world for ten seconds with that noise. Then it lies there, flat. It breathes out once more.

**The boss: THE HAND.** A white space glove, forty metres long. Somebody lost it out of a hatch a long time ago, and
it has been looking for the rest of him ever since. It picks up everything it finds, to see. At half the clock its
shadow passes over the planet once, five fingers wide, and everybody looks up.
1. *Marbles.* It flicks marbles as big as sheds, two or three together, each down a lane that is painted on the ground
   for a second before it comes and that goes right round the world: they come past twice. In between it walks about
   on its fingertips, and can be hit.
2. *Between finger and thumb.* They come down on opposite sides of the world, and it holds the world up to the light
   and turns it: the sun wheels, every shadow runs round like the hand of a clock. Two fingertips stand in the ground
   like towers: hit them. Every four beats it squeezes, and a ring runs out from each, and the two meet half way. Jump
   both.
3. *The fist.* It closes. Night, and strips of sky between five fingers, getting narrower. Each finger takes its own
   share. When one has had enough it flies open and the light falls in. With the thumb the world lies on an open palm.
   It holds very still. It has no eyes, but it is looking. Then it **waves**, backs away into the ring, and goes on
   waving. On the inside of its cuff there is a label: IF FOUND PLEASE RETURN.

### As built (P15, Pebble), where it is not what stands above, and why

- **What comes round** (`worlds/pebble/round.rs`, one line a weapon). The wrenches are swung as anywhere, and on every swing slip
  out of his glove besides: one at a time, for half, through everybody, once round, and they always find him. The Boomerang and
  the Satellite Array do not turn back in the air, they go all the way. Rivets, bolts, kunai, rockets and the Laser Pistol's light
  fly on until they meet somebody, and are caught if he is still in their way. The Omnidisc flies its lap on every world; here it is
  caught. The Mining Laser is a ring of light round the whole planet, and shines on his own back. A meatball that has burst rolls
  on. Fields, clouds, sparks, drones, the bell, the yo-yo and the cushion do nothing of their own: they are where he is. Nobody has
  more than forty things out.
- **He cannot stay on the train.** The horde cannot reach him on the roof, and a place where nobody wants anything from him is the
  end of the game. So the track goes under a bridge of three blocks that is just high enough for a train. It wipes him off once a
  lap. Whoever sees it coming jumps over it.
- **The Wind-up goes away from whoever wound it**, and not simply the other way: then it can be aimed. That is the whole fun of it.
- **The band stops for the Jack.** He plays the tune himself, and nobody can count eight notes of one while another is being
  played. What is missing at the end of his is the note that is missing everywhere.
- **It stops for the hiccups as well.** They keep a beat of their own, two seconds and a tenth: a jump here takes a second and
  three quarters, and he has to have come down again before the next one can throw him. Six single notes, that far apart, are only a tune
  if nothing else is being played.
- **The Hand has no body to hit.** What can be hit is what it feels with, five yellow fingertips; and it is as big as each of its
  fights needs it to be, forty metres on its fingertips, a hundred and seventy round the world, and nobody ever sees it change,
  because it is out of the picture when it does. The marbles are flicked at him and not past him.
- **Before it comes, its shadow does**: over the edge of the world, fingers first, up to him and past him. There it stays for as long
  as one holds one's breath, and then it draws in to where it is going to stand. (Where it stands is behind the horizon of so
  small a world. A shadow that only lay there would be seen by nobody.)
- **It holds on.** Whatever anybody throws here comes round and finds every one of its fingers on the way: two men with a good
  hand of cards were through with the second fight in eight seconds, before the world had been turned once. So each of its fights has
  so many seconds to show what it is about, and whoever is far ahead of that hurts it less, until it has caught up. A man alone with
  an average hand never notices.
- **Nothing in the third fight is dark for its own sake.** What light there is falls through what it has not shut yet, and every finger
  that has had enough lets in a fifth of the day. The strips are real shadows of real fingers.
- **It comes up beside whatever stands about**, as near as that is to where he looks (`farewell::clear`): one waves at somebody one
  can see. And it goes over on its back while it is still near enough for its label to be read.
- **He can wave back** (`[use] Wave back`, from anywhere, by anybody, for as long as it waves). Nothing hangs on it, no quest, no
  silver, no mark on the chart. Its three waves are three notes of the tune, and the next one is his: it is only ever heard if
  somebody does. From the ring it goes on waving, in the last picture of the run as well.

## 6. Brrrr-9

*An ice rink that came loose, and the machine that still looks after it.*

**Look.** 58 m. The ice is a mirror: the stars and the green folds of the aurora are over his head *and under his
boots* (the ground asks the sky's own shader what is there, turned round), and further down there are shapes frozen
in, large ones. White and cyan, snow blown into lips and ramps, floodlight masts, goals, pennants, a fishing hut with
smoke coming out of the chimney, and a scoreboard that keeps the score: HOME 0, VISITORS and whatever you have bonked.
Accent: hot coral.

**What only happens here: you do not stop, and you draw.** On ice he glides: a twelfth of the usual grip, half the
steering, half as fast again at the top. Pushing hard against it is a hockey stop, with a fan of snow that slows
whoever gets it in the face. On snow he walks. Everybody he bonks slides three times as far, and what they slide into
falls over too, and what *that* slides into.

And his boots leave a cut in the ice, bright, for twelve seconds. **Close a ring and what is inside goes through.**
The ice breaks along the line, plates tilt, the horde looks down, and they are gone; a second later there is a
fountain of them *on the other side of the planet*, all the way up into orbit. Ordinary ones at once, elites lose a
third, bosses get stuck. The hole is water for eight seconds, for him as well (cold, 10 damage, and out again with a
pop). It is what one player tells another about this game. (His track is unit vectors half a metre apart, at most 288
of them; each new piece is tested against the old ones; a ring counts from 12 m² and up to 90 m of line; inside or
outside is decided on the tangent plane. The host does it for everybody from where they are. The ring goes over the
wire once, as at most forty points.)

**Who lives here.** The sliders and the rollers, and **THE HELPER**: the plastic penguin that children hold on to when
they learn to skate. It has been waiting for a child. They come in a row, eight behind one another, on their bellies,
and they do not bite: *they hold on*. Every one that has hold of you makes you slower, and behind you there is a queue
of penguins and behind that there is everybody else. A sharp stop shakes them off. They get up and look at you.

**Events.**
- **AURORA CURTAIN**, 24 s. It comes down. Tall green folds stand on the ice and walk, slowly, with gaps between them.
  Whoever is touched freezes for four seconds where he stands; one more knock and he is a hundred pieces, and they
  fly. It does 8 to you, and you skate on with a cold.
- **BLACK ICE**, 20 s. The light goes out of the snow and the ice becomes as clear as glass. There is an eye under it.
  It is as big as a house, it opens, and it looks at whoever moves, and wherever it has looked for a second and a half
  the ice cracks in a ring and goes. Lead its eye over the horde. Then the ice clouds over. Nobody ever says what it
  was.

**Mini-bosses.** **THE GOALIE**: a drinks machine in leg pads. It catches everything you shoot at it, politely, and
throws it back. What it cannot catch is you, or one of its own that you have knocked in its direction. **THE
SNOWMAN**: somebody built him where it is never spring. He throws his head; it rolls round the world and comes back
bigger, and he puts it on again, and after the fourth time he can no longer lift it.

**The boss: THE RESURFACER.** (The word that everybody uses for it belongs to a company, so the game never says it.
"That's an ice resurfacer. I'm not allowed to call it the other thing.") It is the loneliest machine there is: it has
kept the ice perfect for a game that nobody came to. And you are *scratching* it.
1. *The shift.* It drives its lanes, great circles, side by side. Behind it the ice is new: no grip at all, and every
   cut you made is closed. It goes out of its way to get at your marks, so **you steer it by drawing**. Cut a ring in
   front of it and its front axle goes in: four seconds, bonnet open.
2. *The buzzer.* The floodlights go out, except its own two. The scoreboard counts down from twenty, and it hunts by
   headlamp. At zero, the horn, and it goes off like a rocket, twice as fast, and cannot turn.
3. *Overtime.* It tips its tank and everything it ever scraped off goes round the world as a wall of snow, which has a
   ramp in it, because snow does. Then it is empty, and light, and slides as badly as anybody. **Bonk it into the
   goal.** Three times. The horn goes. VISITORS.

Afterwards all the ice is smooth, everywhere, without a mark. Then he moves, and there is one.

## 7. Home

No clock, no horde, no weapons, no hint that says what to do. About three minutes. Everything the player has learned
is used here for something else, and nothing is explained.

**The place.** 24 m. One small green hill, one tree with a swing, washing on a line, bees, a fence where there is
nothing to fence off, and one house: small, white, with a kitchen window that has a light in it and a dish on the roof
made out of a wok. (Build the grass, the step, the flap in the door and the kitchen so that they hold up from fifteen
centimetres above the ground: somebody else will come this way in `ACT_FOUR.md` §9.) It is a summer evening. The sky
is a real sky, with real clouds, and high up, very small, hang five worlds, each with the ring he gave it.

**The order of things.**
1. The iris opens, the round window opens, and he is standing outside a green front door which for the first time has
   a house round it. The music has stopped. A bird.
2. He walks. He can only walk. With his first steps what floats round him comes down, one weapon after another, and
   lies in the grass. The stickers peel off the glass, clock, counters, hearts, until there is nothing in the picture
   but the picture.
3. In his helmet, faint, on the radio: *"Milo? I've lost your signal. ... Milo, respond."* The nearer he comes to the
   house, the more of that voice comes from the house.
4. If he rings: it is *the* bell, the one from all the others, and everything the player has learned about it happens
   to him: the hush, the held breath. Nothing comes. From inside, over the headphones: *"Somebody get the door! I'm
   working!"* There is nobody else in there. He can ring again. *"...Somebody!"*
5. In the window: a kitchen, that lamp, an empty tank with a rock against its wall, and from behind, in a cardigan and
   headphones, bent over a microphone, somebody small. **E.** He leans forward to look, and his helmet hits the glass.
   *Bonk.*
6. She does not turn round. She puts a hand out behind her and pats the air. *"Yes, yes. He's coming. Don't look at me
   like that."* Her hand stops. Two seconds. *"...He left on Tuesday."* She turns round. We see two round glasses with
   a small astronaut in each. *"...You're early."*
7. She has the window open. *"He isn't here. He went to meet you. I told him it's a long way. He packed a
   strawberry."* That is the only hint there is.
8. He walks round the garden. Whichever way he goes, that is the way it comes from: over the horizon, low, straight at
   him, slowly, comes something **red**. In this whole game red has meant one thing. The player has no weapon.
   (Nothing friendly was ever that colour. This is what that rule was for.) It is a strawberry. Under it there is a
   turtle. (From far away it wears the danger colour of whichever palette the player has chosen; only close to is it a
   strawberry.)
9. He stops. **E**: he lies down on his stomach in the grass, visor on the ground, and the camera lies down with him.
   The turtle keeps coming. He is a turtle. From the window: *"Give him a minute."* He keeps coming. *"...Give him
   another minute."* The music box begins, by itself, the whole tune, one finger. "...oh bring back, bring back, oh
   bring back my Bonkie to". He puts down the strawberry. He looks at him. He takes one more step.
10. *Bonk.* It is the last note, it is in tune, and it is the last sound in the game.

Black. Over the left one of them the word ASTRO. Over the right one the word BONK.

**The credits** are the way back: up from the grass until the garden is a green dot, and past every world, each with
everything the player knocked into its ring, the scoreboard, the open hand (it waves), the Judge asleep, to a small
grey one with half a ship on it and two chairs. All the instruments, for the first time all of the tune.

In a squad they all walk there. He goes to whoever lies down first, and has a look at each of the others. He is not in
a hurry.

**After that** he is telling it. The title is the garden at night: the two of them on the hill, looking up at the
Moon. On the television in the corner is the camp, and the turtle sits in front of it and watches. The name tag has no
tape on it any more. The big button says **TELL IT AGAIN**. Dot says "Mission Control. *Day* shift." Everything can be
played as before; Act IV's harder runs are him exaggerating ("...and there were *two* judges").

## 8. What is said

Dot knows what happened. She has a line for the first time of everything, for who got him, and for how often. Nothing
is said twice before everything has been said once (the save remembers). At the camp she speaks once, when he wakes.
New lines are shown in writing until they are recorded (`"later": true` in `assets/sound/script.json`).

| When | Line |
|---|---|
| the first time he ever wakes | You're at the wreck. You were over there, and now you're at the wreck. ... Don't ever do that again. ... *Can* you do that again? |
| 2nd | Twice, then. Once is a mistake. Twice is a procedure. |
| 5th | I've stopped writing "deceased". It was using up the pen. |
| 10th | That's ten. I've moved you from Losses to Regulars. |
| 25th | The form only goes up to twenty-four. I've stapled on another form. |
| 50th | Fifty. I've had it framed. It's next to his tank. He likes the shiny. |
| who: the Craterpillar | Flattened by a worm. I'll put "heroically". |
| the Judge | Sentenced, were you. We'll appeal. |
| the Hand | It only wanted to hold you. That's what makes it worse. |
| the Resurfacer | On the bright side, you've never been smoother. |
| the Cosmonaut | He didn't see you. He doesn't see anybody. Go in front of him. |
| the Mimic | I did say. About the teeth. |
| a Burrower or a Trencher | You want to listen to your boots more. |
| a gnome | It was the gnome, wasn't it. It's always the gnome. |
| the Helper | Killed by a hug. I haven't got a box for that. |
| The Static | That wasn't me, on the channel. You do know that wasn't me? |
| the same one, three times running | Him again? He'll think you like him. |
| nobody was near | I looked away for one second. |
| first landing, Pebble | That isn't a planet, Milo. That's a marble. |
| Pebble | Don't run too fast. You'll catch yourself up. / I've got bigger things than that in the fridge. |
| first landing, Brrrr-9 | It's cold, it's slippery and it's very, very clean. Somebody loves that ice. |
| Brrrr-9 | You won't be able to stop. Don't try. Aim. / Skate a ring round them. Go on. I used to be good at this. |
| the Hand comes | There's a hand, Milo. There's a hand in the *sky*. |
| the Hand goes | It's waving. ... Well, wave back. |
| the Resurfacer comes | That's an ice resurfacer. I'm not allowed to call it the other thing. |
| the Resurfacer goes | And the home crowd goes ... well. It goes home. |
| he rings, first time | You rang it. Why would you ring it? |
| he rings early | You haven't even got your boots on. |
| he starts further along | I've packed you a lunch. Don't ask me how it got there. |
| a piece on the mast | Oh! Oh, that's better. I can see his feet. |
| at the television | (to the turtle) He's sitting down. He never sits down. Shall we let him? |
| boot, after Home | Mission Control. Day shift. |

**Postcards.** Nine of them, two each on the first four worlds and one on the Dark Moon, in the dark, under a stone
with a very small lamp by it. Found once, found for good, by everybody for himself. They are from somebody who was
there before. By the time we meet him, we know him.

1. Day 1. I have landed. Nobody answered, so I told the flag.
2. Day 4. I waved at the Earth today. I will wave again tomorrow. It is good manners to wait.
3. Day 900. It is red here. I have planted the potato. We are both trying.
4. Day 1,211. A court has found me guilty of littering. It was the flag.
5. Day 5,006. A very small world. I walked round it nine times before breakfast. There is no breakfast.
6. Day 5,007. A hand waved to me. I was so pleased that I forgot to run.
7. Day 12,480. The machine here will not let me write on its ice. I only wanted to write HELLO.
8. Day 14,000. I said my name today, to see if it still works. It works.
9. Day 22,114. I am not lost. I am between two messages.

Whoever has all nine hears Dot say something else when the Cosmonaut sits down: "We got your cards. All of them. You
can stop walking now."

## 9. Sound

The bell is one sound on all six worlds, and it must be the one sound that nobody forgets. Going round Pebble is a toy
piano, a kazoo and a ukulele who are having a very good time; Brrrr-9 is a glass harmonica, sleigh bells and a rink
organ; the camp is the tune from a horn two hills away; Home has no music until the end. Until the credits come back
in January the new worlds play from the instruments there are (`score.rs` is written music, not recordings), and the
new effects get their recipe in `sfx.rs`. What has to be recorded goes on the list in `docs/SOUND.md` §5. First on
that list: Home. Dot has to say "...You're early" so that nobody in the room says anything for a bit.

## 10. How it is built

**The ground first, by one pair of hands,** because everything else stands on it: `content/journey.rs` (the road as a
table: world, clock, what it leaves); `RunState::stage` is the place on the road and `from` where this run began;
tiers retire and old saves keep every world they had beaten (Moon 2 means the Moon and Mars are behind him); the four
new kinds of world (Pebble, Brrrr-9, Home, the camp) exist everywhere a planet is listed, plain but playable; every
distance that meant "on a world of about 64 m" (spawns, interest, receptions, boss arcs, the camera) follows the
radius; how he moves is a row per world and one and the same code on host and joiner; the door and its bell; the lunch
box; `--from <world>` and a headless `--journey` that goes the whole way. Then the lanes, side by side:

| Lane | Has |
|---|---|
| **The camp** | title and camp as one place, the mast, the parts, the shell, the chart, the five shots |
| **Pebble** | the world, the train, what comes round, its events, neighbours, mini-bosses, the Hand |
| **Brrrr-9** | the world, gliding, the ring in the ice, its events, neighbours, mini-bosses, the Resurfacer |
| **Home** | the garden, its three minutes, the credits, the title afterwards, everything in section 8 |

The laws of Act II hold (seen before it is dangerous; one warning, one colour; everything can be bonked into orbit; a
joiner sees and hears all of it; nobody's first appearance drops a frame; data first). And:

- **Anything that moves him is predicted.** Ice, gravity, a fountain, a train, a penguin on his leg: the same function
  with the same numbers on both machines, or a friend's screen stutters.
- **A story beat never takes the stick away in a fight, and never lasts longer than it says here.** Every one can be
  passed over the second time. Except number 10.
- What the camp and Home need of the rules (no spawns, no clock, no score, no HUD) is one run condition, not twenty.
- A joiner's pieces, plates, postcards and lines are his own and go into his own save. What the squad did while he was
  there counts for him.

## 11. Done when

- `--headless --journey` goes from the Moon to the garden, alone and with `--coop2 --guests`, and the smoke matrix,
  the staged tests and `--feel` pass on all six worlds.
- Two windows over loopback walk about in the camp together, go through a door together, and lie in the grass
  together.
- Filmed: ten minutes each of Pebble and Brrrr-9 (the cut-out test, two events, two mini-bosses, three fights in one
  boss), and the whole of Home.
- A save from every version that ever existed opens, and nobody has lost a world.
- Somebody who has never heard of this game watches number 9 without being told anything, and leans forward.
