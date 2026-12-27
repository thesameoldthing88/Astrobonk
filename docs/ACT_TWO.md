# Act II: the horde

The director's brief for packages P09 (planet events), P11 (new enemies), P13 (stage bosses) and P20
(mini-bosses). `GDD.md` §8 and §9 have the older version of the same list; where they disagree, this
page wins. Rules of the look, the story and the tone are in `docs/DIRECTORS_CUT.md`.

## What this act is for

Act I made one minute good. Act II makes the tenth minute different from the third. Every time the player
thinks he knows this planet, somebody new comes over the horizon or the sky does something.

**The one idea behind every character:** it is a piece of junk that used to call out to somebody, got no answer,
and grew legs. So every one of them is (a) a real object, (b) a joke, (c) a mechanic that follows from what the
object is for, and (d) frightening in the dark. If (c) does not follow from (a), it is the wrong object.

**And one idea that runs through the whole act: somebody should pick up.** The mini-boss on the Dark Moon
is a telephone. The boss there has been transmitting for sixty years. You do not kill him. You answer.

## Rules for everything here

- **Seen before it is dangerous.** On a planet this small things come over the horizon at 25 to 45 m. A tall thing is
  seen early, so tall things may hit hard. A low thing must announce itself (a sound, a ridge in the ground, a light).
- **One warning, one colour.** Ground warnings go through `src/peril.rs` and nothing else is ever that colour.
- **Everything can be bonked into orbit**, and whatever hurts the player hurts the horde too: meteors, devils, spores,
  the arms of the tube man. Luring is a skill.
- **A joiner sees and hears all of it.** New enemies ride the crowd lane, bosses the boss lane, one-shots the hazard
  lane, events the run snapshot. Whatever moves a player's body has to move a joiner's predicted body too.
- **Nobody's first appearance may drop a frame.** Models, materials and shaders go into the curtain's understudies.
- **Data first.** Events, enemies and mini-bosses are rows in tables; the code reads the row.

## 1. Planet events (P09)

An event is a scene of 15 to 30 seconds that changes what you do with your feet. Each world has two. Both happen
in every stage, in an order the seed decides: one between 8:20 and 7:20 on the clock, one between 5:00 and
2:40, never while a boss is alive. (Stages shorter than ten minutes scale the windows.) Dot says one line, the
banner names it, the light or the sky changes for the whole planet two seconds before it can hurt.

| World | Event | What happens | What it asks of you |
|---|---|---|---|
| Moon | **ECLIPSE**, 24 s | The Earth slides over the sun. Everybody looks up, *even the horde*: it stands still for a second and a half with its faces to the sky. Then the light is gone, a thin ring of fire hangs round the Earth, and what is left is rims and eyes. The horde is as fast as at night. | Take the free hits. Then play by eyes and sound. |
| Moon | **FALLING STARS**, 20 s | Streaks, then rings on the ground, then impacts, about thirty over the whole planet and never fewer than one near each player every two seconds. Each leaves a star shard: gold, or once an event something better. The horde gets hit as well and flies. | The danger is where the money is. |
| Mars | **DUST STORM** (built) | As it is: a wall that wanders, and inside it nobody can aim at you. | Hide in it or outrun it. |
| Mars | **DUST DEVILS**, 25 s | Three tornadoes with hats, tins and cactuses in them wander over the hills. They pick up whatever they touch, a dozen enemies at a time. Touch one yourself and it throws you fifteen metres up, unhurt, and you float. | Ride one, look down, and slam. A slam out of a devil counts one and a half times. |
| Dark Moon | **SPORE BLOOM**, 22 s | Every fungus on the planet opens and glows. A blow on one sets it off, and it sets off its neighbours: the wave goes round the planet and comes back. | Start it when the horde is standing in it and you are not. |
| Dark Moon | **WHITEOUT**, 16 s | Snow, as on a television. You see fourteen metres. Then, along the whole horizon and as tall as mountains, everybody he has ever been walks past: one Milo for every run that ended, up to twelve, each in the suit he wore, all going the same way. (The save has to start remembering the suits of the last twelve runs.) The horde stops and watches them go. Nothing attacks for four seconds. The radio plays the tune on one finger. | Nothing. Stand there. |

`--event <name>` forces one, headless too. The state (which, since when, seed) rides the run snapshot so that both
machines work the rest out by themselves.

**As built** (`src/events.rs`, a row each in `ROWS`; a later world's RECESS or BLACK ICE is another row). Where it is not
what the table above says, this is why:

- **When.** The whole of an event lies inside its window, not only its beginning, so it is over before the next
  mini-boss. A mini-boss does not hold one up; a stage boss does, and one that is rung for early (Act III) sends it off
  at once, through its ending. What the squad's machines cannot work out from the seed is only this: where the squad was,
  and which way somebody was looking as it began. **What comes over the horizon comes over that one.**
- **Eclipse.** The sun may stand over anybody's head or under his feet, and the best thing in the sky is no use behind
  him. So for those twenty-four seconds the sky is a stage: on every machine sun and Earth come to where its own player
  looks, low over the horizon and a little to one side (the middle is where the radio is), and stay there however far he
  runs. When it is dark is the same for everybody. The ring throws a low copper light of its own, so that whoever comes
  from there has it at his back; and every edge has a rim of it. **It counts as night, everywhere:** the shadow rides on the run
  (`RunState::shade`) and `daynight::Sun` counts it in, so the horde is as fast, comes in as close and pays as well as at
  night, and whoever is on the night side already gets nothing twice. Once the sun has been eaten (Cursed Δ, the Sun
  Shard) there is nothing to cover, and stars fall instead.
- **Falling stars.** Each of the squad is sent his own, and every other one of his comes down where he will be if he does
  nothing about it, the rest where the crowd stands thickest in front of him, and all of them inside his picture: a ring
  behind his back is no warning. One that he cannot have seen, or cannot get away from, does no harm. The shard is a
  seventh of what the next chest costs; the big one, once an event, has silver in it as well. What one leaves is a hole in
  the shape of a star, which cools; not a ring, because a ring is where something is about to land.
- **Dust storm.** One in a stage now, like the others, instead of one after the other all stage long. It gets up on the
  horizon somebody is looking at and comes his way, and it has a body: heaps of dust with a line round them, which open
  wherever he is. Whoever would have liked to shoot at him can be seen looking for him.
- **Dust devils.** They come after the squad, slowly. A slam out of one does one and a half times the harm, but reaches
  only a third further (half as far again was the whole screen). He cannot be hurt for nine tenths of a second after a
  throw. The lens looks down when he is up there, and a ring shows what he would come down on. When there is no wind left,
  everything they had comes down with them and lies about for a few seconds: hats on their brims, tins on their sides,
  cactuses standing.
- **Spore bloom.** The wave itself hurts nobody: it lifts whoever it goes under. What hurts is the caps it sets off, each
  with its ring for the whole of its fuse. If nobody has dared by 6.4 seconds one goes off by itself, not beside anybody.
  The fungus drinks the daylight for as long as it is open: by full sun nobody could see that it glows. When the wave is
  home the bloom is over, however soon somebody dared: everything alive lights up once more, all over the world at the
  same moment, and lets go of it: petals, going up.
- **Whiteout.** Nothing attacks for six seconds, not four, because the last of the twelve has to have the time to stop. The
  lens goes up to look, he puts his head back too, and nobody can aim through the snow. The banner says WHITEOUT and
  explains nothing. Dot speaks when they have gone.

## 2. New neighbours (P11)

| Kind | Object | Where | What it does | The way to beat it |
|---|---|---|---|---|
| **Splitshroom** | a nesting doll in a space suit | Dark Moon, Pebble | Dies in halves: one big, two middling, four small and very fast. Each half hops out with the same painted smile, a little wider. | Kill the big one in the middle of something that explodes. |
| **Chorus Node** | an answering machine, half buried, one red light | Dark Moon, Moon | Every four seconds it beeps and somebody crawls out of the ground next to it. "You have. Nine. New messages." Low, so it is heard before it is seen; the beep comes from its direction. | Follow the beep. It cannot move. |
| **Orbiter Wisp** | a little round satellite with four whiskers | Dark Moon, Mars | Never comes closer. It circles you at nine metres and, once a lap, fires inward. Three of them make a cage. | Run under it: it is always as far away as you let it be, so back it into a hill. |
| **Graviton** | a vacuum cleaner ("everybody told you space was a vacuum") | Dark Moon, Brrrr-9 | Breathes in for three seconds: gems, coins, small enemies and you, up to five metres a second, in a cone. Its bag gets fatter. | Break it: everything it ever swallowed comes out at once, and a little more. |
| **Tidewalkers** | garden gnomes, four metres tall, smiling | any world at night | Move only in the dark, slowly, always toward you, never a sound. Your flashlight on one and it stands still. Look away and it is nearer. Sunrise turns it to stone for good, and stone is cover. | Light, or lure them round to the day side. |
| **Static Herald** | a librarian three metres tall with a finger to her lips | during The Static and on the Dark Moon | Where she stands it is quiet: within eighteen metres every sound but your own breath and heart is behind a wall (`mixer` already has the hush). She does not run. She points, and what she points at comes for you. | The crowd is deaf there too: nothing that needs a sound to warn you is about to be fair. Get her first. |
| **Glowspore Horror** | a piñata from a birthday nobody came to | Dark Moon at night, rarely anywhere | It runs away. Every blow knocks sweets out of it, which are gems. After twelve seconds it is over the horizon and gone, laughing. | Chase it through the horde. This is the greedy choice and it should feel like one. |

Spawn weights live with the others in `content/enemies.rs`. At most: 6 nodes, 5 wisps, 2 vacuums, 5 gnomes, 1 librarian, 1
piñata at a time. New kind codes are added at the end and never moved.

**As built** (`src/neighbours/`), where it came out differently from the table, and why:

- **Gnomes.** The camera hangs behind Milo, so whatever is near him is in his picture: a thing that only moves while nobody
  looks could never have got to him, and one that walks could never have caught up with somebody who runs all evening. So: it
  turns up beside something he is about to stop at (a chest, a shrine, a friend who lies there), or over the edge of the world
  ahead of him, and it is met first and frightening afterwards. While it is in nobody's picture it is faster than he is, down to
  a dozen metres; from there it walks. One that has never been in HIS picture keeps sixteen metres off him (his friend's does
  not count for him), and one that he has left behind turns up ahead of him again. It comes as far as the back of his camera, and
  waits there. If nobody turns round, a red disc closes on the ground where he is going to be for nine tenths of a second: do not
  be there, or look behind you, and nothing happens. Do neither, and from one picture to the next it stands beyond him, bent
  over his head, and looks at YOU. Nothing moves for half a second. Then it shoves. One of them does that about once a minute at
  the most, and any others he knows are in that picture, too. His weapons take it for what it looks
  like: nobody shoots at a garden ornament, and nothing that goes off beside one breaks it, until he has it in his picture and
  goes right up to it (four and a half metres), or it has laid a hand on somebody. By the fifth minute what he carries used to break every
  one of them on the horizon, and he never knew. So there it stands, and what to do about it is up to him: go and smash it, keep
  looking at it, or run and hope.
- **What is in somebody's picture** is asked of the lens he looks through and not of a number: every machine hangs its real one on its own
  astronaut (`neighbours::lens`), a joiner sends his up, so nobody ever sees one move on a wide screen either, or while the camera
  is tipped; and a joiner's machine holds what is in his own last picture, whatever the news from the host. A rock hides one (it goes
  from rock to rock), and nobody has met one that he could not have seen. A friend's eyes and a friend's lamp hold it as well as
  yours. It never takes the last of anybody; it leaves footprints; it makes no sound, so it is his own heart that notices it, and more
  when it stands behind him.
- **Whoever climbs out of the ground** (beside a node, or because the librarian wanted somebody) climbs, on every machine: a head, a
  look to either side, and then the rest of him.
- **An answering machine is worth listening to.** Broken, it pays a small gem for every message on its display, up to fifteen. So
  whether you go and see to it at two or at twelve is up to you, and to whoever has answered it by then.
- **The librarian** does not turn the world off but puts it behind a wall, the band too, and the radio halfway: Dot can still be made
  out. The one cold light in the place is on her spectacles, and as big in the picture from thirty metres as from ten. Eighteen metres are a chalk line on the ground, so that somebody who plays without sound knows it as well, and whom she
  points at wears a hoop and a lane until he sets off. If nobody is about to be pointed at, somebody climbs out.
- **The vacuum** cannot swallow a man: it bites him once and coughs him up. Small enemies (nobody taller than a man, no elites, nobody of
  the seven) are pulled harder than he is, or they would walk out of it. It fires at nobody, so standing beside it is safe.
- **The wisps** back off nearly as fast as he runs, so running after one over open ground takes all day: a rock, or a slope steeper than
  one in three, at its back is the way to have it, and it sees stars for 1.7 seconds. Left alone they find their way round the
  back of a rock on their ring, and three that came from one side are a cage four seconds later. The cage is on the ground, in chalk: each
  of them draws a third of the circle behind it, and the one that is about to fire points at him in red.
- **The piñata** is a little slower than he is for ten seconds and then all of a sudden a good deal faster. It takes the edge of the
  world in one leap, laughing, and is gone when nobody can see it any more, and not before.
- **The nesting doll** is worth what eight Shamblers are, 8 xp for 112 health all told, and all of the xp is in the four small ones.
- **What several of them cost.** The horde is as big as the director's clock says (GDD §3), whoever it is made of: a whole doll is
  paid for as the seven it will be (paid for as five, it made twelve kills in a hundred more on the Dark Moon), a vacuum as three, a
  node as two, and whoever answers a node was on his way anyhow. A sixth of the Dark Moon's street is dolls and no more: one that
  stands there is one body and has been paid for as seven, so with a quarter of them there were too few others about, and the bots had
  it easier than before anybody moved in. For a while the Spitters came a quarter oftener there to make up for it. With
  the act joined together that was too much the other way (the dolls alone cost a bot four lives in ten minutes), so they come as
  often as anywhere, and a doll hits softer the smaller it is: 11, 6, 3. The gnomes, the librarian and the piñata come on top, after dark, on a clock of their own (`neighbours::night`): they are
  few, and they are the night's.
- **Where.** The Moon gets nodes from 5:00 on, Mars wisps from 5:30, the Dark Moon dolls, wisps, nodes and vacuums from 1:00, 1:30, 2:30 and
  3:30. Pebble's dolls and Brrrr-9's vacuums come with those worlds: a row in `content::enemies::spawn_table`.
- **On a joiner's machine** the vacuum's draught runs on his own body off what he is told of the vacuum, and a shove is said to him by
  name; so neither tugs him between two truths. The stones ride the run's snapshot, so he who comes late runs into them too.
- **With the rest of the act.** What holds everybody holds them, and they look up like everybody; but a gnome does not, and an
  answering machine cannot. The dark of an eclipse is dark enough for a gnome to turn up in, and the light after it makes a stone of
  him. No dust devil carries off either of those two. In the dust and in the snow none of them can aim. In the Cosmonaut's silence all of
  them stop, the vacuum cleaner first.

## 3. Mini-bosses (P20)

Two for each world, at 7:00 and 2:00, from one table (`content/enemies.rs`): body, health, moves with their warnings,
what they drop, what Dot says.

| World | 7:00 | 2:00 |
|---|---|---|
| Moon | **CRATERPILLAR JR.** (built) | **ROVER GONE WRONG** (built) |
| Mars | **THE WELCOME COMMITTEE** | **PROSPECTOR-9** |
| Dark Moon | **THE PARTY LINE** | **THE BALLERINA** |

- **THE WELCOME COMMITTEE** is the tube man who was put up for the first landing and has been waving ever since: nine metres
  of red nylon on a fan, WELCOME down his front. He slaps with one arm (a stripe on the ground, 0.8 s), then the other,
  then whirls (a ring, jump it). At half health the fan coughs: he falls flat, slides after you like a snake, and
  stands up under you. If you stood there, you are the first guest ever to be thrown out. Everything he hits flies.
- **PROSPECTOR-9** is a drill that found something once and cannot stop. He goes down (a mound that runs), comes up and
  leaves a shaft; every shaft breathes fire on a beat of four, so the arena fills with vents that are safe on
  three. At half health he drills straight through the planet and comes up on the other side, and so should you.
- **THE PARTY LINE** is a red telephone box, ringing. It does not walk: it is here, then it rings over there. Each ring is a
  shockwave you jump. Between rings, the light in the box is on for a second and a half, and if you are beside it you can
  press E and **pick up**. Nobody is there. The box is so surprised that it stands still for five seconds. It
  teaches the one thing the next boss is about.
- **THE BALLERINA** is the figure from the music box that plays the lullaby, six metres tall, one arm missing. While the tune
  plays she turns, and her skirt is a saw you keep away from. When the tune stops, she stops, and looks for whoever is
  moving fastest: that is where she lands. Her tune gets shorter. In the last quarter it is only the first three notes.

**As built** (P20), where it is not quite what is written above, and why:

- **The Welcome Committee slaps with all of himself.** One arm of a nine metre man is a red line nobody looks at. All of him
  leans back over the far side and comes down along the stripe like a felled tree, and that can be seen from the horizon.
- **Prospector-9 keeps nine shafts**; the oldest falls in. All of them breathe together, on his own beat, and a new one is quiet
  for a bar first. When he has gone straight through he has run hot and stands there for nine seconds, on the other side of
  the world: that is what you follow him for. Whoever steps into the great shaft falls through (the picture goes black, and a
  hole opens on Milo in the air over there), and it falls in again when he has got his breath back.
- **The Party Line** can also be beaten without ever picking up. With the receiver off it takes 2.4 times as much, for five
  seconds and a half, and once somebody has done that he does it again. **And whoever of the horde is within ten metres stands
  still and listens**: they would like to know who it was, too. (So there is time to hit it, with whatever one has by seven
  minutes; and it is the first time in the game that everything goes quiet because somebody has picked up. The second time is
  the end of this act.) At half its health IT HAS YOU ON HOLD: it rings twice running, and the light is on for less long.
- **The Ballerina's tune** is sixteen notes, then eight, then three. When it stops, whoever stands still is not seen; if
  everybody does, she is lost for three seconds, and then she can be hit. (The three notes begin at 26 % and not at a quarter.)
- **They stand twenty to forty-five seconds** against a bot with the cards he has by then (`--boss NAME`). The second of
  them comes thirty seconds before the big one, so a slow player meets both. That was so before, and it is a good fright.

## 4. Stage bosses (P13)

Every boss has three phases that are three different games. A phase begins with a second and a half in which the
boss cannot be hurt and does something worth looking at.

**THE CRATERPILLAR (Moon).**
1. *The chase.* A train that never stops. Its body is a wall; jump it, or get lapped by its tail.
2. *The bloom.* It goes under. The ground cracks in lines from the pole to where you stand, and it comes up through
   the middle of them, three times, faster each time. Between them, its back is out of the ground and it is soft.
3. *The choir.* It comes apart. Twelve helmets, each with a face, bounce after you on their own and sing. The last one
   standing is the head. It cries, a little. Bonk it.

**JUDGE ANUBOT (Mars).**
1. *The verdict.* The beam turns like a lighthouse. A hill between him and you is worth more than distance.
2. *The court.* The wall of dust closes round the arena, drones take their places as a jury, and wherever the jury
   looks, the gavel falls.
3. *The sentence.* Two pillars rise at opposite ends of the world and fire across the equator; the only shade is the
   Judge's own. Fight him from inside his shadow.

**THE HOLLOW COSMONAUT (Dark Moon).** An empty suit, eight metres tall. Where the face should be there is a small
television with a test picture. He was the first man here. He has been walking and transmitting ever since, and every
few steps he stops and waits for an answer.
1. *The long walk.* He walks round the planet and never looks at you. Whatever he steps on is gone. He can only be hurt
   from in front, in the light of his own screen, so you have to run ahead of him and turn round.
2. *Nobody there.* He stops. The Static comes in early, out of a tear he makes in the air. It is not on his side: it
   goes for him as well. Every one of them you clear off his legs makes his picture a little clearer.
3. *The fall.* On his heartbeat the ground lets go: for one beat in four "down" points at him. Be in the air on that
   beat and you go where you like; be on the ground and you go to him.
4. *The answer.* At nothing left he does not die. He sits down, slowly, and his television shows a telephone. Everything on the
   planet stops. Walk up to him and press **E**. Dot says: "We hear you, cosmonaut. You can stop walking now." His lamp goes on, warm.
   He looks up, lets go of the ground, and goes up into the ring by himself, with his arms out. Then the music
   box, all of its notes but the last.

The stage clock stands still while he waits, and he waits as long as it takes. In a squad, whoever gets there first
answers for everybody. He is the reason the Dark Moon is the last world before Home. No joke in part 4.

**As built** (P13), where it is not quite what is written above, and why:

- **They come on their own stroke** (`bosses::stroke`). A stage boss's fanfare has one great blow in it, 1.6 s into the
  worm's and 2.5 s into the judge's, and up to there nobody is there. For the worm the ground swells and shakes, more and
  more; on the blow it breaks, and a tower of helmets stands in the sky; it has a look round from up there and lets itself
  fall toward whoever it has seen. The judge is pulled up out of the sand he was buried in, on his feet, in three heaves, with his
  hammer going up; it comes down on the blow, and court is in session. Whoever of the horde stood there flies. Nobody can be shot
  at before he is there, and his name is slapped onto the glass then and not before. The Cosmonaut has no fanfare and no
  stroke: he comes over the horizon, and one hears him walk.
- **The chase** is a train, a charge down a lane, and a coil: it lays itself round you and pulls tight, and you jump out over
  it. A body that is a wall needs a reason to be jumped.
- **The bloom** splits the ground in a star round where you stand, and not in lines from the pole: from the ground the pole is
  over the horizon, and what has to be read is where the lines meet. It comes over in an arc, and the third time it gets
  stuck: that is when its back is out, and 2.2 times as soft.
- **The choir** are twelve helmets on the twelve notes of the lullaby, one to a beat, each singing his as he lands, so that every
  one you bonk leaves a hole in the tune. Off the string they are two thirds of their size and sit in the round, nine metres
  out, with the lens inside the ring: at full size, all of them on one man, they were a heap with somebody under it. One
  in three comes for him on each bar, and when there are four left they all do.
- **What is shade** is one question, asked for a man and for every hand's breadth of the light that is painted: from the
  Judge's lamp, 4.4 m up, to somebody's chest, is there ground in the way, or a rock? So the hill's shadow is drawn where it is, and it is the
  darkest and coolest thing on Mars. In the third fight the only shade is a strip straight behind him, away from the pillar that
  burns.
- **The court** closes from 24 m to 15 m in half a minute; it burns whoever is outside of it. The jury are six of his drones. Their
  eyes lie on the ground as six lines that meet where the gavel falls, which is a real one, three metres wide.
- **In the Cosmonaut's light the horde stops and watches television.** Not on the page: the long walk was a fight nobody could
  see, because there was always somebody nearer to shoot at than a man of eight metres. So whoever gets into his light stops
  where he is, for as long as he is in it, hurts nobody, and is aimed at by nobody. The light is where it is safe, and where he
  can be reached; and what kills you there is his boots, which do not look. It is also the first time in the game that
  anybody of the horde is seen to want something.
- **And it wears him down.** Every time he stops and nobody answers, something goes out of him, and more every time: two percent
  after half a minute, eight after two. About one bot in fifteen comes to him with four short weapons that nobody ever bought
  anything for, and was still in front of him after three minutes; and at the end of a whole stage, with a crowd to the horizon,
  two out of four were still at it when The Static came up. Whoever can stay on his feet gets to the end of the walk, whatever
  he has in his hand; whoever has something in it hardly notices.
- **Nobody there:** nothing reaches him. Twelve of The Static hold on to his legs (more for a squad), and every one that is cleared
  off is a line of his picture; that is all that takes him through this fight.
- **The fall:** three beats that climb by a tone, with a ring on the ground that closes a third of the way on each of them, and
  on the fourth the ground slides toward him for six tenths of a second. His hands close on whoever is under him then, the
  horde as well, and all of them come down on him at once: that takes something off him every time, whatever anybody has in his
  hand. (With a wrench and a sock this fight was two minutes long. Now it is half of that, and it is won by whoever keeps on
  his feet and lets the others fall.) Every fifth bar is a rest. Whoever has a pad in his hands has that heart in them, too.
- **The answer** is one step of the same machine, "wait", with no end to it. Everything that simulates asks `bosses::loud`. First he sees
  that there is somebody, and turns round to him; then he sits, for as long as it takes; he looks up at whoever it was, and
  then at the ring; and he stays up there, a warm star among all that junk, for the rest of the stage. His last note is not
  played, as nowhere in this game.
- **And nothing stands in front of it.** The clock, the level, the weapons, the chest 45 metres off: all that is written on the inside
  of a helmet goes past, and one thing is left, which is the key. The radio says nothing until there is an answer. Whoever of the
  small ones is still about comes down and stands by. The horde steps back: for the first time that day there is an open way from
  one end of the picture to the other, and nobody in it takes his eyes off him. If nobody sends him anywhere, Milo turns to him and
  looks up as well.
- **He can be found from the other side of the world.** Whatever points at somebody is written on the helmet, and that is off. So
  whenever his telephone rings, one line of the light of his screen goes out over the ground and once round the planet: wherever
  one stands, it comes from him. All through the fall the rings came in. Now they go out.
- **They stand forty-five seconds to two minutes** against a bot with the cards he has by then.

## 5. Sound

(As planned. It was recorded on 26 December after all: `docs/SOUND.md`.)

The account's credits are used up until 11 January, apart from a couple of hundred kept for the Cosmonaut's lines. Every new
effect gets its synthesised recipe in `sfx.rs` (the compiler insists) and, where something recorded fits, that:
the ballerina is `i_box` at half speed, the party line is `i_bell`, footsteps of the Cosmonaut are `slam` an octave down behind
a wall, the welcome committee is `slide` and `whoopee`. What has to be recorded in January goes on the list in
`docs/SOUND.md`, section 5.

## 6. Done when

- Ten minutes on each world, filmed, contain two events, two mini-bosses that nobody would mix up, and a boss with
  three different fights in him.
- Every new body passes the black cut-out test next to the others (`--dev --gallery horde`).
- `--bestiary`, `--event`, and a new `--boss <name> --phase <n>` path pass headless, alone and with `--coop2`.
- Two windows over loopback: the joiner is thrown by a devil, pulled by a vacuum, slapped by the tube man, and
  can pick up both telephones.
- The smoke matrix, `--feel` and the ear report pass.
