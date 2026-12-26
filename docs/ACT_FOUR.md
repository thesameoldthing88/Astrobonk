# Act IV: tell it again

The director's brief for the rest of P16 (things to find), P21 (quests), P23 (harder runs), what is left of P24, P25
(your own ghost), P26 (codex, hats), P27 (gamepad), P28 (performance) and the last look, P29. `GDD.md` §10 and §13 have
older versions of all of it; where they disagree, this page wins. It stands on Act III: the road, the camp, the garden.

## What this act is for

Act III has an ending, and a game with an ending gets put away. Act IV is the reason to take it out again on a
Thursday.

**The idea of the whole act: he is telling it.** After Home the title is two of them on a hill at night, and one is
telling the other how he got back. Nobody tells a story the same way twice. Every harder run is him exaggerating:
there were *more* of them, they were *this* big, there were *two*. How thick he lays it on is up to the player. Whether
he is believed is up to the turtle.

**And the idea underneath: the turtle has a story too.** It is the last thing in the game, and nobody tells you it is
there (section 9).

**One law for all of it.** Nothing in here counts days, nags, or takes anything away. No streaks, no timers on
presents, no lists of strangers who are better than you, nothing for money. Whoever comes back after a year finds
everything where he left it.

## 1. The lies (P23)

After Home there are strips of paper on the chart, in his handwriting, taped beside the road. A click makes one true, a
second makes it bigger. The little worlds on the chart answer at once: they fill up, shrink, go dark, their boss gets a
twin. No table of percentages is needed to understand any of it (it is in the tooltip for those who like one).

| Strip | Size 1 | 2 | 3 | What it is in the code |
|---|---|---|---|---|
| THERE WERE MORE OF THEM | +20 % | +40 % | +60 % | spawns and the cap |
| AND THEY WERE FAST | +8 % | +16 % | +25 % | the crowd's speed, never the bosses' warnings |
| AND THIS BIG | 1.15 | 1.3 | 1.5 | size; health +25, +50, +80 % |
| AND THERE WERE TWO OF HIM (counts 3) | | | yes | every boss and mini-boss has a brother. Their blows hit each other too. They have never got on |
| IT WAS DARK THE WHOLE TIME (counts 2) | | yes | | the sun stays down. The flashlight, lamps, eyes |
| THE MOON WAS THIS SMALL | -15 % | -25 % | | the radius of every world on the road |
| I HAD NOTHING. A SPOON. | -1 | -2 | | weapon slots. And whatever he starts with *is* a spoon now, whichever weapon it is: he swings a spoon, he fires a laser out of a spoon |
| NOBODY SOLD ME ANYTHING | +50 % | shut | | what chests cost; at 2 the Shady Guy has his shutter down and a note on it: BACK IN 5 |
| I HADN'T EATEN | -20 % | -40 % | | oxygen; at 2 healing is half |
| AND IT WAS LATE | 3/4 | 1/2 | | every clock |
| AND THE FLOOR WAS LAVA (counts 2) | | yes | | stand still for two seconds and the ground under you goes red-hot, with `peril`'s own warning first |
| AND IT WAS ME (counts 3) | | | yes | section 2 |

- The sum is **the size of the story**, from 0 to 29. He shows it on the page, live and small, the way anglers do: two
  gloves as far apart as the thing is big. The turtle sits opposite. Turtles have no eyebrows. One goes up anyway. At 29
  Milo stretches so far that he falls over backwards.
- Every point pays ten per cent more silver, on any run.
- To be **believed** it has to be the whole story, from the Moon to the door of the house. (A long evening, or a short
  one with AND IT WAS LATE.) The receipt gets the stamp BELIEVED, with the size. If he did not get that far the turtle
  has gone to sleep on the corner of it.
- **At first there are four strips.** Every story that is believed puts one more on the chart, the last of them always AND
  IT WAS ME. So the twelve come one after another over eight good evenings, and each is a new game for one.
- Every suit remembers its biggest story: two small gloves on its hook in the wardrobe, and a number.

| Biggest story, in any suit | What comes of it |
|---|---|
| 3 | THE PAPER BOAT, a hat, folded out of the receipt |
| 6 | On the television the turtle is wearing the hat of whoever told it |
| 10 | The road on the chart is drawn in gold ink from now on |
| 15 | The horn at the camp knows the fast version |
| 21 | THE CAPE. It is the parachute |
| 29 | Next to the stamp there is a small wet footprint. There is no other prize. There is nothing bigger to give |

In a squad the host tells it: everybody reads the strips at the camp, and it is believed for everyone who was there
from the Moon on.

## 2. And it was me (P25)

With that strip up, what comes at the second mini-boss's mark on every world is **the other one**: Milo, made of the snow
on a television, in the suit, the hat and with the weapons of *one of your own runs*. The tape over his head says which:
YOU, LEVEL 31. On each world a better one, and on the Dark Moon your best.

- He does what you do. He runs rings round the horde, slides, jumps, grinds the rails, and what he bonks goes into
  orbit as well.
- **The horde cannot tell you apart.** It goes for whichever of you is nearer. **Neither can the gems:** they fly to
  whichever of you is closer, and what he has picked up he keeps until he is bonked. Then it all comes out. So he is not
  one more thing that shoots at you, he is the other player in your game.
- He goes down like you do. On the Dark Moon the snow runs out of him, and there is nobody in it. An empty suit lies there
  for a moment, in your colours, and then goes up. Dot, after a while: "...That wasn't you. I'd know you."

In the code: the save keeps the last twelve runs and the best five (suit, pieces, hat, dye, weapons and levels, tomes, how
far, who got him; WHITEOUT in Act II already wants the suits). His weapons are fired by `echo.rs`, which does exactly that
for a friend; what steers him is the smoke bot's head. His blows count a third. In a squad it is the host's record.

## 3. Tuesday

"He left on Tuesday." So there is one story that everybody tells alike, and it is always Tuesday.

- One button on the title: **TUESDAY 412**. The same worlds, suit, first weapon, one thing in his pocket and three
  strips for everybody on Earth until midnight (UTC). No wardrobe, no chart, straight in, from the Moon, as far as he gets.
- As often as you like. Two results are kept, **the first go** and the best one. The first is the one to be proud of.
- Then one key, **C**, and it is in the clipboard, to send to somebody:

  ```
  ASTROBONK, Tuesday 412
  🌕🔴🔮 and then a snowman
  1,204 bonks, first go
  ```

  "and then ..." is who got him, or "and then home. he was early." No server, no table, no account: the friend is the
  table. (One crate, `arboard`, without its default features.)
- It takes the place of the daily (`save.daily_*` carries over) and of the weekly mutator.

## 4. The fridge (P21)

There is a fridge in that kitchen, and Dot sticks notes on it. The page QUESTS *is* that door: her handwriting, a paper
note for each, held by magnets (B, O, N, K, a strawberry, a very small turtle). The ship has a fridge of its own at the
camp, which hums: **E**.

- At most twelve notes at a time. When one is done a strawberry goes on it, what it was for comes out from behind it, and
  the next one is there.
- **Take one along:** a click pins a note to the glass, and it rides in the corner of the next runs with its count.
- One at the top is bigger than the others and has been there since the first day: *Come home.*
- Everybody's fridge is his own: every machine counts its own player's bonks, crits and laps; what the squad did together
  (a boss, an event) counts for everybody who was there.

The sixteen kinds that exist keep their names in the save (`Kill100` and so on) and get these words. Kinds that go with the
tiers (`ClearMoonT2`, `ClearMoonT3`) stay readable, done is done, and are not shown.

**TO DO**

| Kind | The note | What it counts | For it |
|---|---|---|---|
| `Kill100` | Bonk a hundred. Just to get it out of your system. | 100 bonks | 20 silver |
| `Pots50` | The pots aren't ours. Go on. | 50 pots | Orbital Drones |
| `Chests10` | Ten chests. Wipe your feet. | 10 chests | Rocket Pod |
| `Shrines5` | Stand in five of those circles till they've finished talking. | 5 shrines | Cryo Vent |
| `RingEarly` | Ring the bell before it rings you. | ring with five minutes left or more | 60 silver |
| `LapNoStop` | Go right round once without stopping. You'll feel better. | one circle of a world, never slower than a walk | PROPELLER CAP |
| `Level20` | Get to twenty. It's a nice round number. So are you. | level 20 in one run | 60 silver |
| `EvolveWeapon` | One of your things can turn into another thing. Find out which. | evolve a weapon | 100 silver |
| `LookInMouth` | Look a chest in the mouth. | beat a Mimic | 60 silver |
| `Gold5000` | Five thousand. You can't take it with you. Try. | 5,000 gold, all runs | BUCKET |
| `Kill1000` | A thousand. I've started a second page. | 1,000 bonks | Tesla Coil |
| `Kill10000` | Ten thousand. I've had to buy a ring binder. | 10,000 bonks | a tome slot |
| `GetHome` | Come home. | the garden | a tome slot. It gets no strawberry. It gets a muddy footprint |

**WHOSE SUIT IS THIS?** (A new save starts with BUZZ and VALENTINA. Nobody who has a suit today loses it.)

| Kind | The note | What it counts | For it |
|---|---|---|---|
| `ClearMoonT1` | There's a suit in the hold that hums. It wants the worm gone. | beat the Craterpillar | B0-NK |
| `ClearMarsT1` | She left hers at the court. They'll only give it to a winner. | beat the Judge | YUKI |
| `FreeChimp` | There's a cage on the Moon with a suit in it. And somebody in the suit. | open the cage | CHIMP-O |
| `Kill2500` | Doug says you can have his when you've done his quota. | 2,500 bonks | DOUG |
| `Crits500` | The doctor's. Only for somebody who never misses. | 500 crits in one run | DR. RETICLE |
| `Laps3` | Three times round in forty seconds. (Think small.) | three laps of a world in 40 s | SLIPSTREAM NOVA |
| `Static5` | Somebody stood in the snow for five minutes once. This was his. | 5:00 of The Static | OLD IRONCLAD |
| `Legendary20` | Twenty gold ones, out of chests. She counts. | 20 legendaries from chests, all runs | LADY FORTUNA |
| `Aura1000` | A thousand, without pointing at any of them. | 1,000 with Cryo Vent, Static Cling, Sonic Whoopee or what they become | AURORA PRIME |
| `UprightBoss3` | Three big ones, and no sliding about. Stand up straight. | three bosses without one slide | SGT. GRISTLE |

**RECIPES** (on index cards, with stains)

| Kind | The note | What it counts | For it |
|---|---|---|---|
| `Spaghetti` | SPAGHETTI. One comet. Whatever it asks for. Serve from a great height. | 300 in one run with RAGÙ RAIN | CHEF'S HAT |
| `FourCourses` | FOUR COURSES. All of them well done. | four evolved weapons at once | 250 silver |
| `JustTheOne` | SOMETHING SIMPLE. One weapon. Don't add anything. | through a door with only one weapon | 150 silver |
| `Leftovers` | LEFTOVERS. Only the plain ones. | beat a boss with six things on you and none better than common | 120 silver |
| `Sorbet` | SORBET. Forty at once. Don't let it melt. | 40 frozen at the same moment | 100 silver |
| `Popcorn` | POPCORN. One spark, the whole field. | 100 in one Spore Bloom | 120 silver |
| `Doughnuts` | DOUGHNUTS. Fifty, in a ring. | 50 into orbit in ten seconds | 100 silver |
| `BakedPotato` | BAKED POTATO. You need three. | bake one (section 7) | SAUCEPAN |

**THE NEIGHBOURS**

| Kind | The note | What it counts | For it |
|---|---|---|---|
| `Gnomes3` | Get three of those gnomes to stop it. | three turned to stone by one sunrise | 100 silver |
| `BooksBack` | Take your books back. | bonk a Static Herald inside her own quiet | 80 silver |
| `PartyLeaves` | Don't let the party leave. | get the Glowspore Horror before it is over the horizon | 120 silver |
| `PickUp` | If it rings, pick it up. | answer the Party Line | 60 silver |
| `HoldOn8` | They only want to hold on. All eight. *Nicely.* | shake off a whole row of Helpers with one stop | 80 silver |
| `Earring` | Something of mine went up the vacuum cleaner. | open a Graviton that has swallowed twenty | 100 silver. "It's an earring. It's not even my good one." |

**OUT AND ABOUT**

| Kind | The note | What it counts | For it |
|---|---|---|---|
| `HighBits` | Stand on the highest bit of every one of them and wave. I won't see. | the top of all five worlds | a song for the horn |
| `RideWind` | Ride the wind. Get off on somebody. | ten with one slam out of a dust devil | 100 silver |
| `Eclipse60` | When the light goes out, don't just stand there. | 60 in one eclipse | 100 silver |
| `BeIn` | On that marble everything comes back. Be in. | catch 25 of your own shots in one run | 120 silver |
| `AllRound` | The track goes all the way round. So can you. | grind the toy railway once round | TRAFFIC CONE |
| `InTheHole30` | Draw a circle. Put thirty in it. | 30 through one hole in the ice | 150 silver |
| `Post9` | He wrote nine. Somebody should read them. | all nine postcards | no silver. What she says to the Cosmonaut (Act III, section 8) |

**DON'T** (in capitals, underlined twice; doing it is what completes it)

| Kind | The note | What it counts | For it |
|---|---|---|---|
| `DontGnome` | DON'T touch the gnome. | **E** on one that is standing still in your light | 50 silver |
| `SurviveStatic2Min` | DON'T stay up. | 2:00 of The Static | a tome slot |
| `DontButton` | DON'T press the button. | there is a button at the camp. It clicks. A hundred times | LAMPSHADE. "What did I *say*." |
| `DontAgain` | DON'T throw it again. | throw one thing round four times and catch it four times (section 7) | 150 silver |
| `DontWave` | DON'T wave back. | stand still for three seconds in front of the Hand while it waves | 100 silver |
| `DontSpoon` | DON'T run with a spoon. | home with I HAD NOTHING at 2 | 300 silver |
| `DontWakeHim` | DON'T wake the rock. | ten seconds next to it, and then leave it be (section 7) | what it was lying on |
| `DontTurn` | *(it hangs with its face to the door)* | a click turns it over. On the back it says: "I *said*." There was nothing on the front | 1 silver |

That makes fifty-two. When there is a strawberry on every one of them the fridge can be opened. A light comes on. There is
a jar of something, half a lemon, and a photograph: Milo in a clean suit, somebody small in a cardigan, and between them,
held up to the camera like a cup, a turtle. Underneath, in pen: *Monday.* From then on it hangs at the camp on the
washing line.

### Write home

A new line on the pause table: **SEND A POSTCARD.** The world stops, the glass is empty, the mouse carries the camera
round him (never through the ground, never further than the ring), the wheel goes nearer, a click takes it. A cream
border, the world's name in his capitals, a stamp with a turtle, the postmark TUESDAY. It is saved as a picture where the
system keeps pictures (`Pictures/ASTROBONK`), and the page says so.

**It arrives.** The last four hang on the fridge between the notes, and on the television one is leaning against the tank.
(Everything it needs is there: `photo`, `farewell`'s last picture, `reel`. In a squad the world does not stop, and he
stands there with his arm out.)

## 5. The telescope (P26)

It stands at the camp, on three legs, next to the mast, and looks into **his own ring**: everybody he has ever bonked,
from near, large, asleep, going slowly round. Left and right go from one to the next, the wheel closer. Each has a
luggage label tied to a foot. On the front is what it is, by Milo, who is telling it to a turtle. **E** turns it over. On
the back is what it was, by Dot. Under that, in pencil: how many, and how many times it was the other way round. Whoever
he has not met is a black cut-out.

| | Milo | Dot |
|---|---|---|
| Shambler | He's asleep. He bumps into you, he's sorry, he does it again. | Sent out to look for somebody. Nobody told it who. |
| Sprinter | An alarm clock. You can snooze it with a wrench. | Set for seven. Nobody said of which day. |
| Bruiser | It's mostly fists. The rest is bass. | Somebody carried it up here for a party. It was early. |
| Spitter | It ate a record player. It knows one song and it throws it at you. | The record is somebody counting to ten. They sound nice. |
| UFO | One pilot. He's read the magazine. | They came to ask us something. He's forgotten what. |
| Burrower | It comes up where you *are*. It's rude. | It was looking for the other end of the cable. |
| Beamer | It looks at you for one second. Don't be there for the next one. | It listened for sixty years. The first thing it heard was you treading on something. |
| Lobber | It's a crab. It's moved into a cannon. The cannon was cheaper. | The last tenant only fired it on birthdays. |
| The Static | That's nobody. He's got my suit on. | It isn't empty. It's what is left when everybody has stopped listening. |
| Rollo | He rolls. He peeks. He wishes he hadn't. | Rolled up the day it went quiet. Looks out now and then to see if it's over. |
| Trencher | First the ground goes *mmm*. Then you're upstairs. | It used to lay telephone lines. It still does. There's nobody on them. |
| Aegis Drone | It's only frightened. Go round the back and say boo. | Made to protect somebody. It won't say that they didn't come. |
| Sunskimmer | A moth. It's got a light bulb and it wants everyone to see. | Somebody left a porch light on for it once. |
| Beacon Tick | It doesn't bite. It *tells*. | NEVER LOSE YOUR LUGGAGE AGAIN, it says underneath. |
| Mimic Chest | Chests don't have a tongue. That's how you tell. | It saw how pleased you were to see the other one. |
| Longshot Beamer Prime | It can see you from the other side. Of the *planet*. | From up there it can see our kitchen. It never said. |
| Splitshroom | There's another one inside. There's *always* another one inside. | The smallest one is holding a note. It says HELLO. |
| Chorus Node | You have. Nine. New messages. Don't play them. | All nine are the same person, saying sorry they missed you. |
| Orbiter Wisp | It goes *beep*. That's all it ever learned. | One of the first. Everybody came out into their gardens to listen. Then they went back in. |
| Graviton | They did *say* space was a vacuum. | It's looking for an earring. It has been asked to stop. |
| Tidewalkers | Don't. Look. Away. | Ours went missing in the spring. I'm not saying anything. |
| Static Herald | She goes like this. And then you can hear your own socks. | Eleven million messages overdue. She'd like them back. |
| Glowspore Horror | It's full of sweets, and it knows. | It was somebody's sixth birthday. It's still full. |
| The Wind-up | It's got a key in its back. *Don't* be helpful. | It only stops when nobody is playing. |
| The Helper | It doesn't want to hurt you. It wants to hold on. | They said they'd be back after lunch. |
| Craterpillar Jr. | That's the small one. It has a mum. | First day out. It was doing ever so well. |
| Rover Gone Wrong | Six wheels, no manners. | We told it ninety days. That was fifteen years ago. I'd be cross too. |
| The Welcome Committee | It's *very* pleased to see you. | Put up for the first landing. The first landing went somewhere else. |
| Prospector-9 | It found something once. It's all it talks about. | It was a button. It was a very nice button. |
| The Party Line | It's for you. It's *always* for you. | If you pick up, say something. It doesn't matter what. |
| The Ballerina | When the music stops, stand still. I learned that at parties. | She has never seen who winds it. |
| The Jack | You know it's coming. That's what's wrong with it. | He isn't angry. He's been folded. |
| The Balloon Dog | It squeaks. It bangs. It's furious. It's flat. | Please return to the end of the party. |
| The Goalie | You can't get anything past it. I asked for an orange one. Nothing. | Out of order since the final. Nobody has told it who won. |
| The Snowman | He throws his head. He's *so* proud of it. | Somebody built him and went in for their tea. |
| The Craterpillar | It's twelve people in a row. They sing. I don't know the words. | Each of them set out to look for the one before. |
| Judge Anubot | He said I was guilty. I said of what. He said *yes*. | He was made to weigh hearts. Nobody brought one, so he started on litter. |
| The Hand | It picked me up. It wanted to see who I belonged to. | The other one is still on him, wherever he is. I expect it waves. |
| The Resurfacer | It likes the ice. It likes the ice more than it likes anyone. | It kept it perfect. You'd only have had to come once. |
| The Cosmonaut | He's up there now. He waves. I wave. | We hear you. |
| The other one | That's me. He's got my good side. | That wasn't you. I'd know you. |

- **All the way round**, past the last of them, there is one more: very small, from behind, a white figure bent over a
  telescope. Everything comes back around. **E** bonks him, and he feels it. Label, Milo: "That's me! Hello, me." Dot:
  "That's him. He's the one I was telling you about."
- Turned up as far as it goes, it finds the Earth, and on the night side of it one small window with a light in it. When
  there is no cut-out left in the ring, somebody in that window waves with a tea towel.
- Weapons, things and tomes need no cards. They have their patches and their words on the shelf and in the hand.

## 6. Hats

At the camp there is a folding table with a cloth over it, and behind it the Shady Guy. How he got there is not a
question he answers. He sells hats, for silver. **Hats do nothing. That is what a hat is.** Everybody in the squad sees
them, his ghost wears them, the turtle borrows them (section 1), and Milo turns round in half a mirror.

| Hat | Silver | What he says about it |
|---|---|---|
| BUCKET | from the fridge | A classic. |
| TRAFFIC CONE | from the fridge | Fell off a road. |
| PROPELLER CAP | from the fridge | It turns when you run. You don't lift. Don't write to me about it. |
| SAUCEPAN | from the fridge | Careful, it's hot. |
| LAMPSHADE | from the fridge | Comes on by itself at night. |
| CHEF'S HAT | from the fridge | He does the voice. You can't stop him. |
| PAPER BOAT | a story of 3 | Not waterproof. |
| POT PLANT | 600 | One more leaf for every world. Don't water it. |
| A SMALLER HELMET | 900 | For on top of the big one. Safety. |
| TEA COSY | 1,200 | She knitted it. She doesn't know I have it. |
| JUDGE'S WIG | 2,000, once he has beaten him | Evidence. |
| BIRD'S NEST | 3,000 | There's an egg in it. I'd leave it. *(After ten runs it hatches. Something small and round sits there from then on, and ducks when he slides.)* |
| SNAIL | 4,500 | It walks about up there. When you stand still it overtakes you. |
| A SMALLER MILO | 7,500 | He does everything you do. A bit later. |
| CROWN | 20,000 | It's cardboard. You paid twenty thousand for cardboard. |
| THE TURTLE | section 9 | *(He does not say anything. He takes off his own hat.)* |

And **colours**, which are not for sale. A suit gets a star for the bonks done in it: 500, 2,000, 6,000, 15,000, 40,000.
Each star brings a dye that every suit has in its own way: INSIDE OUT (its two colours changed round), NIGHT SHIFT (ink,
with seams that glow), MINT CONDITION, BLUEPRINT (white lines on blue), GOLDEN. At three stars its own weapon starts at
level 2, at five its own talent is a quarter stronger. Nothing here is ever red: red is for danger, and for one
strawberry.

The Unlock Web of the GDD goes. Silver buys tomes and hats, and that is all it has to do.

## 7. Everything comes back around (the rest of P16)

**Throw it round.** What comes out of a chest is offered with a second button: KEEP IT, or THROW IT. Thrown, it goes off the
way he is looking, low over the ground, all the way round the planet, and twelve seconds later it comes back from
behind him, tumbling, as something else: three times in ten a grade better, four in ten the same grade, two in ten a
grade worse, and one in ten **THE POTATO**. A line on the ground and a marker on the glass say where; he has to be there and
**catch** it. Missed, it goes round again, and every lap costs it a grade. (A potato stays a potato.) Caught, it can be
thrown again. And again. In a squad a friend may catch it, and then it is his.

- **THE POTATO** does nothing. "It's a potato." Three of them in the Microwave make **THE BAKED POTATO**, a legendary: full
  oxygen, and a quarter more of everything for as long as it is hot (90 s), once on every world.
- The host carries the thing as an object with a direction, a time and a lap, and settles who caught it; it is dealt out
  as a `Gift` like everything else. Nothing cursed is ever offered to be thrown.

**The Microwave** gets a door with two buttons. TWICE: another one like it, a grade worse. PING: a grade better, or a
small black heap (half and half). Never with a legendary, except potatoes.

**A gold chest, and three elites asleep around it.** They snore in turns. Opening it takes three seconds, and it creaks
three times. At the first creak one turns over. At the last they are all sitting up and looking at whoever has his hand
on it.

**The rock.** It is a boulder like the others, except for the slippers. Hit it and he gets up: eight metres of somebody who
wants to go on sleeping. He is not angry, he is tired. He lies down on whoever is making the noise. Every ten seconds
he nods off for two. What he drops is what he was lying on.

**A bet.** A ring of chalk on the ground, with a picture in the middle of what it is. Stand in it and the Shady Guy says,
from nowhere: "Bet you can't." Thirty seconds:

| The picture | The bet |
|---|---|
| a plaster | not one scratch |
| 40 | bonk forty |
| two feet, crossed out | fifteen of the thirty seconds off the ground |
| a small dot in a ring | do not leave the ring |
| a hand, crossed out | your weapons keep quiet for twenty: only boots, slides and slams |

Won: a chest falls out of the sky, on somebody if possible. Lost: a third of your gold is gone, and he says thank you.

**Radios.** One small transistor radio on a stone on each world, playing that world's tune through a comb and paper. **E**,
and the horn at the camp knows it from then on.

**Once more round (endless).** From the second time on the door on the Dark Moon has two bells. The right-hand one says
HOME. The left one says ONCE MORE ROUND, and behind it is the Moon, with everything he carries, and *with the ring he gave
it the last time still up there*. Every lap is harder (health 2.4 times, six per cent faster, from the third on every
boss has a brother). It ends when he does. The receipt says how many times round.

## 8. Hands, and how it runs (P27, P28, what is left of P24)

**Hands.** One table of actions in the settings instead of keys all over the code (`input.rs`; whatever reads a `KeyCode`
or a mouse button today asks it), and three things on top:
- *Every key can be changed*, on a page of its own: click, press. Two on one key change places. The words on the glass
  ("[E]") follow.
- *A pad does everything*, menus too, without a mouse anywhere: stick and D-pad move one clear focus from tape to tape.
  Buttons are shown by **where** they are, four dots with one of them filled, which is right on every pad there is.
  Whichever was touched last decides what the glass shows.
- *It can be felt:* low for what hits him, short and high for what he hits, a rising hum in the four tenths of a second
  before something big comes down (a warning that works in the dark). 70 % to begin with, down to none. The camera leans
  a little toward the nearest trouble for a stick, never for a mouse; a slider.
- 40 pictures a second as a choice, and everything readable at 1280x800 at arm's length.

**How it runs.** 1,200 of the horde, a boss, an event and four friends at 60 on a five-year-old laptop without a graphics
card of its own; `picture.rs` is the net under it, not the plan. The horde's heads on the far side of the planet think
every fourth step. Nothing is allocated, laid out or uploaded in a frame in which it did not change. **F3** shows
frames, the slowest of the last second, bodies and shots. Two hours on every world with every strip up, and memory is where it
was after ten minutes. If it does stop, a window says so in plain words and where the log is.

**Easier on the eyes.** Two things the settings still owe: how thick the ink line is (three widths, every body), and LESS IN
THE PICTURE: far crowds become one soft shape without lines, small bits go, the ring thins out behind him.

**Kind.** After an hour and a half the receipt has one more line, in her hand: "It's late here. It might be late there."
After three: "I've put the big light out. You could too." Never in the middle of a run. To somebody who was away for a
month: "Oh, it's you! Nothing's changed. That's the good thing about it." And once a year, on the day of his first landing,
everybody on every world wears a paper hat. Nobody says why.

## 9. His version

*This is the last thing in the game. It is not on any list and nobody mentions it.*

When he has been believed at least once with every one of the twelve strips there is nothing left to make up. That night
the title is as always, the two of them on the hill, and Milo has fallen asleep in the middle of a sentence. Under TELL IT
AGAIN there is a small new strip, low down, in a handwriting nobody has seen before: **LET HIM TELL IT**.

It is Tuesday. A tank, from inside, at night, one warm lamp. A rock against the glass. You are a turtle.

- **W** walks. He walks like a turtle. The other key pulls in his head, and while it is in nothing in the world can happen
  to him. That is all he can do, and it is enough.
- The rock moves if he leans on it, a finger at a time. Up. Two front feet over the rim. *Plop.* The counter, the mat, the
  back of a chair with a cardigan on it, somebody small in headphones who does not turn round: "...he's landed. He's
  *landed*, do you hear me?" The green front door has a flap at the bottom. It was always exactly his size.
- Outside the grass is as high as trees. By the step there is a strawberry. He takes it.
- Then it is the hill, once round the far side of it, forty metres. A snail overtakes him. One drop of rain, as big as his
  head. The sun goes over him and it is Wednesday. And every night that he walks, one of the five small worlds up there
  has a ring round it that was not there the night before. He stops and looks at each of them. Then he goes on.
- On Sunday, a door. Far away, a voice: "...You're early." Over the edge of the hill, white, enormous, comes somebody. He
  stops. He gets down on his knees, and then on his stomach, and lays his visor in the grass, and it is as big as the sky,
  and there is a turtle in it.
- He puts down the strawberry. Nothing else happens until the player takes one more step.
- *Bonk.*

Black, and the same two words. In the morning there is one more hat on the table.

It needs no new world: the tank, the kitchen, the garden, the sky and its rings are there. It needs a turtle's walk, a
camera fifteen centimetres off the ground, and no HUD, no hint and no music until the last note. About three minutes. It
is built last, by whoever built Home.

## 10. How it is built

| Lane | Has | Mostly in |
|---|---|---|
| **Hands** | section 8, first part. Goes first and alone: it touches every page | new `input.rs`, `player`, `ui/*` |
| **Tale** | sections 1, 2, 3 and ONCE MORE ROUND | new `tale.rs`, `other_me.rs`; `director`, `enemies`, `daynight`, `ui/route` |
| **Fridge** | section 4, postcards | `content/quests.rs`, `save`, new `ui/fridge.rs`, `photo` |
| **Ring** | sections 5 and 6 | new `content/labels.rs`, `telescope.rs`, `hats.rs`; `suits`, `orbit` |
| **Round** | section 7 | `interact`, `content/items.rs`, new `round.rs`, `scenery/plan` |
| **Engine** | the rest of section 8 | `horde`, `enemies`, `picture`, `toon`, dev keys behind `--dev` |
| then **His version** | section 9 | what Home is made of |
| then **the last look** (P29) | below | |

- The strips are one `[u8; 12]` in `RunState`. It goes to a joiner with the seed, *before* he builds the world (a radius is
  part of the layout), and every rule reads it through one function of its own in `tale.rs`, never as a number in the
  middle of somebody else's code.
- Everything that is found on a world is placed by the seed whether or not this player has unlocked it (rule 5 of
  `CLAUDE.md`). A golden chest, a rock, a radio, a bet: every machine rolls all of them, then shows what applies.
- Counters are cheap, honest and in one place: a quest is a row with a counter and a number. What a joiner did is counted on
  his machine from what he sees his own man do; the host's fridge never gets a friend's strawberries.
- All words of this page are data (`content/`). New lines that are spoken go into `assets/sound/script.json` with
  `"later": true` until they are recorded.

**The last look (P29).** Fresh eyes on everything: one plays the whole of it as somebody who never heard of it, one with
a friend, one on the smallest screen with a pad, one with colour-blind eyes and the sound off. Then the papers: the
technical reference as the code is, `KNOWN_ISSUES` empty or honest, the ledger in GDD §15, a README somebody would want to
click on, credits, a licence (the user chooses). And a trailer of one minute, cut out of the game by the game
(`tools/dev/film.sh`, `reel.sh`): it begins with a turtle looking at a door.

## 11. Done when

- `--tale 29` and each strip by itself run headless to the garden, alone and with `--coop2`; `--quests` walks all fifty-two
  from nothing to a strawberry, and a save from every earlier version keeps what it had.
- Two people who start TUESDAY on two computers stand on the same worlds with the same things in their pockets.
- A run from the title to the garden and back is played with a pad, with the mouse unplugged.
- The other one is filmed doing something clever that nobody told him to do.
- 60 pictures a second in the worst minute there is, on a machine that was cheap five years ago, measured and not hoped.
- Somebody takes the fifty-second strawberry, opens the fridge, and does not say anything for a moment.
