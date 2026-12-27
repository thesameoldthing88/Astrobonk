# ASTROBONK DEVLOG

## 2026-12-27 — The second recording session: the bosses, the sky, the neighbours and Dot's missing lines
What Act II had to make do with arithmetic for is recorded now, with ElevenLabs. The bank grew from 560 recordings to 796
(49.5 MB, up from 31).
- **In this build:** a sound of their own for the seven new neighbours (the gnomes keep their silence), the big ones' boots, telephone,
  music box, sobbing and heart, the six events of the sky, crockery that breaks like crockery, better strings, choir and cymbal, a
  new first piece for the Moon's fights and a new bed for Mars. All 28 lines that were only printed are spoken, the Cosmonaut's among them, and
  five of Dot's weak ones are said again.
- **Waiting in the bank:** the door, the camp, Pebble, Brrrr-9 and Home. A build that has not heard of a name does not ask for it.
- **What a player reads from a sound did not move:** three beats of the heart that climb and one that falls, the dark 1.7 s into
  the eclipse, the ground at the end of a falling star.
- **A mark that is no longer needed is a note, not a failure.** One bank serves all branches, and a line that has been recorded is
  heard whatever the script says about it.
- **Somebody who had made none of it listened to all that is new**, and sent some back. The yo-yo, forgotten twice, has its zip, tock,
  zip. The snow on a television is no longer a radio, and the dust devil no longer a clockwork: seventeen cups went round in it. The
  telephone rings twice and not once for long. Five lines are said again, one of which had a word wrong ("He stopped").
- **The big star whistled itself out 0.3 s before it was down.** It is played lower, and lower is longer, but not as long as
  somebody had guessed. The whistle ends with the ground now.
- **Not settled:** nobody has listened with ears. The scores in `docs/SOUND.md` §5 are a model's, with what is weak and what was
  never recorded.

## 2026-12-26 — Act II, lane P11: the neighbours again, after somebody else had looked
Somebody who had not made them played with the seven for a day and wrote down what is wrong with them. All of it was right.
- **The gnome never got to anybody.** Twelve evenings, 154 gnomes, not one hand on a shoulder: it walks, and he runs. (And our
  film of it had it run at 13 metres a second and be introduced already, and said so nowhere. The film cheats no more.) While
  nobody has it in his picture it is now faster than he is, down to a dozen metres; it turns up beside the chest he is about to
  stop at, or ahead of him over the edge of the world; and one he has left behind him is ahead of him again a little later. And
  no weapon goes for one until he has it in his picture and is right in front of it, or it has touched somebody: what he carries
  used to break every one of them on the horizon before he knew that there was one. It is a garden ornament, after all
  (`neighbours::Ornament`). The rules that make it fair are all still there.
- **What he sees is what the lens sees.** The rule had a number for how wide a picture is, and on a wide screen four fifths of
  a gnome could walk through the edge of it. Now it asks the lens (`neighbours::lens`), and so it does for a friend's machine,
  which sends its own and holds whatever is in its own last picture itself. A rock in between hides one, and a friend's
  introduction is not yours. A self-check stands gnomes in 24 pictures from 4:3 to 32:9 and looks for any corner of one that
  walks.
- **Its great moment is a face.** It used to stand at his shoulder, facing him, and you had its back. It stands beyond him now,
  bent over him with both hands out, and grins at YOU, bigger than he is, for half a second in which nothing happens.
- **Whoever climbs out of the ground climbs**, a head first and a look round, and does it on a friend's screen as well
  (`neighbours::climb`). He used to flash up whole for one picture, at every beep.
- **Three wisps are a cage you can see**: each draws a third of the ring round you behind it, and the one about to fire puts an
  arrow in front of it.
- **An answering machine is worth something**: a gem for every unheard message, fifteen at the most. **A piñata** that is chased
  to the end finds a gear he has not got, takes the horizon in one leap, and is gone when nobody sees it any more; it used to
  burst at arm's length like a soap bubble. **The librarian** has one cold light, on her spectacles, that says where she is from
  thirty metres off. **The danger blue** of the red-green palette has a pale rim at night: it was navy on navy.
- **The second go at the daily** started among the stones of the first. Every run starts with nobody in the garden now
  (`neighbours::begin`), and a self-check goes in twice.
- `--dev --no-neighbours` leaves the seven out of a build, and `--balance` says once a minute what the night has been up to.

## 2026-12-26 — The game follows him to his headphones
The engine opens one sound card when a game starts and never looks again: a headset pulled out was silence until the
next start, one plugged in was never used. The game holds the card itself now (`src/loudspeaker.rs`) and takes the
band along to whichever the system means, in the middle of a bar.
- **Tried on** cards that exist on paper only (`tools/dev/headphones.sh`): Linux, the card gone and back; the packed
  Windows program under Wine, headphones on and pulled out, right card heard and the other silent. It was the first
  time the Windows sound had been heard by anything at all. No real card has played it yet.
- **What it costs:** about 7 % of one core here for the whole desk. With the game given priority on a machine doing the work
  of fifteen there was not one gap in 40 s; without it there were many, on both systems.

## 2026-12-26 — Act II, lane P09: the sky does something
Twice in every stage the world puts on a scene of its own, fifteen to thirty seconds long, that changes what he
does with his feet. Six of them, two to a world, a row each in `events::ROWS`. What was decided differently from
the brief, and why, is in `docs/ACT_TWO.md` §1; how it works in `docs/TECHNICAL_REFERENCE.md` 11.15.
- **ECLIPSE.** The crowd stops and puts its heads back, and the edge of the dark runs over the ground from one side
  of the world to the other. What is left is a thin ring of fire, eyes, and copper rims; then a diamond, and it is
  day. Wherever he stands and wherever he runs, it happens over the horizon he is looking at, on every machine. It
  counts as night, for everybody, and pays once.
- **FALLING STARS.** They come over the horizon, each with its ring on the ground before it is in the picture, and
  every other one he is sent comes down where he will be if he does nothing about it. The hole it leaves is the shape of a
  star, and the one in it is worth a good part of the next chest. One that he cannot have seen, or cannot get away from,
  does no harm.
- **DUST DEVILS.** The sheriff has a hat, the tinker has all the tins, the prickly one has a flower and does not want to
  be here. The crowd goes round in them and off the top. So does he: fifteen metres up, a slow way down, and a ring that shows
  what a slam from there would come down on. It counts one and a half times. When the wind is gone, all they had lies about.
- **DUST STORM.** The old one, one in a stage now and with a body: heaps of dust that open wherever he is.
  Whoever cannot find him in there can be seen looking.
- **SPORE BLOOM.** Every fungus on the planet opens. Hit one cap and there is a breath, and then a front goes round
  the world and comes back over the other horizon, setting off every cap it goes under. When it is home, everything
  alive lights up once more and lets go of it.
- **WHITEOUT.** Television snow, fourteen metres of sight, and on the horizon, as tall as mountains, everybody he
  has ever been. They stop, and look at him. Nobody attacks. The save remembers the suits of the last twelve runs
  that ended, on every machine its own player's; whoever has none yet sees himself.
- **Who knows what:** which, since when, a seed, where, which way somebody was looking. Everything else both machines
  work out alike; only a star meant for somebody and somebody thrown go over the wire as well.
- **Ways to look at it:** `--event NAME` in a window or headless, `film.sh NAME`, `--skies` (a whole stage held to its
  programme), `tools/dev/sky_twice.sh NAME` (two windows, and their logs held next to each other).
- **What it costs**, the processor's time for a drawn frame with the event against the same second without: eclipse,
  stars and storm nothing, the whiteout 8 %, the bloom 2 to 9 %, and the devils 6 to 10 % with one of them right in front of
  the lens. (Their hats and tins throw no shadows of their own: whatever does is drawn three times.)
- **The bots** go down about as often with an event as without one (132 runs).
- **Proved:** two in a stage, inside their windows, never with a boss and never at once, on 200 seeds; the smoke matrix and
  every staged test; each of the six alone, with two headless, and in two windows over loopback: the same thing in the same
  places in the same second, and the joiner is thrown by a devil and hit by a star.
- **Not settled:** nobody has met them with a hand on the keys yet. Nothing is recorded: Dot's six lines are in print
  until January, and the sounds are recipes. All pictures and all times come from a machine without a graphics card.

## 2026-12-26 — Nobody's evening ends because somebody else has just left
Three of four films of a late run ended with the engine giving up: something was to be hung on somebody who had gone in the
same instant. Headless runs never showed it, for they have no pages, no models and no letters.
- **The culprit**: a key cap on a card, printed anew in the very frame in which the hand of cards was put away. A page's
  contents now go on a tray first (`kit::anew`, `kit::onto`); if the page has gone, they go where the tray goes, and nothing
  is left lying in the corner of the screen. All seventeen places that lay a page or a man out anew use it, with a self-check.
- **Everything else of that kind**: whatever is hung on an enemy, a shot, a drop or a friend is hung on him only if he is
  still there (hard rule 11 in CLAUDE.md, trap 17 in the technical reference).
- **And a net under it.** In the game people get, a mistake of this kind is written into the session log, once, as MISHAP,
  and the evening goes on. With `--dev`, headless and before the first picture it still falls over, so that somebody looks.
  Every test script now runs with a stack trace, and the co-op test counts a mishap as a failure.
- **A spoilt save is made good for good.** It came back from its copy, but only in memory: whoever looked at the title and
  shut the game again was a new player the next day.

## 2026-12-26 — Hands: a pad, every key where he wants it, and what can be felt (P27)
Until today the game was played with a keyboard and a mouse, and which key did what stood in fourteen files.
- **One table** (`input.rs`): everything a hand can do, what does it, and the only place that looks at a device.
  Everybody else asks whether he JUMPS. What a press has answered is used up until it is let go of: on a pad YES is the
  jump and BACK is the slide, and every bug of that kind this game ever had would have come back twice.
- **Every key can be changed** (SETTINGS, HANDS): pick a line, press something. Two on one key change places, ESC always
  pauses, one button puts everything back and brings his own again. FEEL has the speeds, both upside down if he likes, the
  dead zone with both sticks drawn as they are, and PRESS ONCE for hands that get tired.
- **The words follow his hands.** Every line names a verb (`[use] Open the chest`), and the cap shows the key as it is set,
  or the pad's button by where it is: four dots, one of them filled. The one he touched last decides; a stick that leans by
  itself has touched nothing.
- **The finger is a glove now**: his, in the colour of the suit he has on, on every page there is. Whoever joins a friend
  with a pad is handed the label maker the address comes out of.
- **It can be felt.** Heavy is what hits him, light is what he hits, and for the last 0.4 seconds before something comes
  down where he stands both motors climb. It asks what `peril` paints, so it works in the dark and with the sound off.
- **A stick gets a little help** and a mouse none. 30, 40 or 60 pictures a second, if he would rather have the battery.
- **Two tests that play.** `--dev --pad SCRIPT` is a pad that is not there and does what a thumb can; `--dev --reach` goes to
  every page, walks the finger to everything on it, reads what is written there and wants to go home again. On its first
  walk it found the tabs of the settings, which no finger could get to, and five labels too small for a handheld.
- **What the pad found** that a mouse never would: a short press moved the finger two rows on a slow machine; from the quests
  DOWN went back to QUESTS; BACK on "sure? it ends here." shut the whole pause page; a pad that went flat on the title
  stopped the next run, which he had started with his keys.
- Not proved: all of it was played with a pad that is not there. How the motors feel and whether the right stick turns the
  way a thumb expects is for somebody with a real one to say.

## 2026-12-26 — Act II, lane P11: seven new neighbours
Somebody has moved in. Each of them is a thing out of a house, a joke, a rule that follows from what the thing is for, and
somebody you do not want to meet in the dark (`src/neighbours/`, a file each; bodies in `src/horde/neighbours.rs`).
- **Splitshroom**, a nesting doll: one, two, four, and the painted smile is a little wider each time. **Chorus Node**, an
  answering machine that came down nose first: a beep from over there every four seconds, the number on its display goes
  up, and somebody climbs out of the ground beside it. **Orbiter Wisp**, a satellite with four whiskers: it keeps nine metres
  off and fires inward once a lap; three are a cage, and a cage can be walked into a hill. **Graviton**, a vacuum cleaner:
  gems, coins, small enemies and you, and all of it comes out again when it breaks. **Static Herald**, the librarian: near her
  the world is behind a wall, and what she points at, comes. **Glowspore Horror**, a piñata that runs: every blow knocks
  sweets out of it, and twelve seconds later it is over the horizon, laughing.
- **Tidewalkers**, garden gnomes four metres tall. The camera hangs behind Milo, so a thing that only moves while nobody
  looks could never have reached him: it comes to the edge of the picture and waits. If nobody turns round, the ground
  closes red under his boots; look behind you and it was only a gnome. Do not, and from one picture to the next it is there.
  It makes no sound: what you hear is his own heart. The sun turns them to stone, and a stone is something to stand behind.
- **They are paid for.** The director's clock says how big the horde is, whoever it is made of: a whole doll costs seven,
  because that is how many bodies it is before it is over, and whoever answers a node is whoever was on his way. A
  sixth of the Dark Moon's street is dolls: one that stands there is one body, so with more of them it got empty there.
- **On a friend's machine** the same bodies do the same thing: the vacuum pulls at his own body there, his own lamp holds a
  gnome, a node beeps from where it is as he stands, and a stone is in his way too, even if he joined after the sunrise.
- **They know who else lives here.** When the sky or a television has everybody staring, a wisp hangs there and looks up,
  too. A gnome does not: in a crowd that looks at the sky, one of them looks at you.
- **Somebody who was not there.** A grey spike stood about in big crowds, on some machines. The renderer forgets what it
  draws only when the MATERIAL goes: whoever takes a `Mesh3d` off a body and leaves it at that leaves a picture of it
  behind. `--dev --ghosts` counts them now.
- **Two of us had called a line `doll_1`**, so the wooden doll could get the ballerina's word, and one of the two would never
  have been recorded. Hers is `nest_1`, and no two lines or rules may share a name any more (`voice::self_check`).
- **The same curve** (bots who cannot die, one whole stage, the game before against the game with these seven, the new events and
  bosses in neither). Kills: Moon 6382 to 6434, Mars 6248 to 6282, Dark Moon 6328 to 6269. What the horde did to him, in points
  of damage: 6941 to 6463, 8442 to 8302, 9636 to 9527. That is a dozen runs of each on the first two worlds and 59 against 29 on
  the third, and one such bot is so unlike the next that the damage is give or take thirteen, thirteen and seven in a hundred. A
  thousand bodies of every kind cost no more to draw.
- **Not one of their sounds is recorded** (no credit is left until January): nine recipes in `src/sfx/neighbours.rs`, and
  seven lines that are printed until somebody says them. And nobody has met them by hand yet: only bots and films have.

## 2026-12-26 — Act II, joined: the first film from the thick of a run
The three lanes of Act II stand on one branch, and `film.sh play --late 330` shows what nobody had seen: the
Moon with five minutes left on the clock, a crowd to the horizon and everything he would own by then. It is what
the plan was after. Two things in it were wrong, and both were old.
- **He was the darkest thing in the picture.** At night and in the eclipse a white suit has no light on it, and he is
  who everybody is looking for. The bobble on his antenna is a lamp now, and comes on by itself where there is no
  sun (`milo::light_bobbles`). The light hangs over him on the side you are looking from, as it does over the star of
  a film. By day it is a bobble.
- **His burning trail was a row of targets.** The Comet Tail drew sixteen amber eight-cornered rings behind him, and a
  closed ring on the ground is where something is about to land. It is a wake now: two lines of flame that part at
  his heels, cool, break up and go out, with scorched ground between them (`peril::wake`).
- **Fire has a shape of its own** (`bits::Shape::Lick`): a tongue that snaps up, sways, and leaves off the top. What
  burned before was made of puffs of smoke, which are shaded as smoke is, and at night were olive green.
- **The roots of a Spore Bloom were confetti.** They were thinner than the grid they are read from, so the whole
  ground was strewn with bright crumbs, as loud as whatever can hurt you. They are threads now, which wander and never
  break (`thread` in `ground.wgsl`): they come creeping out of the veins and grow pale toward the tips, and the middle of
  every plate stays calm.
- **A boombox's back is as good as a wall.** The horde comes up from behind him, which is where the camera is, and
  whoever is big enough stood in front of him with all of the picture behind. A big one that gets into the line from the
  eye to him has a porthole cut in it now, as an arch has always had, ink line and all. It is only as wide as he is
  tall, so the rim of whoever is there stays, and it opens and shuts like an iris as they pass. The small ones are never
  cut (they hide his knees, and are about to bite them), nor is a boss anywhere near him. Where he stands goes round the
  material, in a buffer of sixteen bytes (`horde/sight.rs`): a material that changes every frame would have twelve
  hundred bodies looked at afresh.
- **Nobody came when a boss came.** There was a fanfare, and somebody standing on the horizon. Both great ones have an
  entrance now, and it is cut to the music: the ground swells for as long as the band builds up, and on the one great blow in it the
  worm breaks through, stands up as a tower of helmets, looks about and topples; the judge is heaved out of the
  sand in three pulls and brings his hammer down (`bosses::stroke`, `paint::arrives`). The whole planet feels it, and the
  name goes up on the blow and not before. The self-check holds the picture to the recording: a tenth of a second apart, and
  it says so. The first take was shot from thirty metres, and on a planet of this size that is behind the horizon: a mound
  nobody saw. They come up eighteen metres in front of you now, near the middle of the picture, on open ground
  (`bosses::enters_at`), and the lens leans back before the blow and not after it (`bosses::look_up`).
- **To look at it:** `film.sh play ... --late S` leaves that much on the clock, with the horde and the pockets he would
  have by then; `--unhurt` keeps him on his feet; `--give comettail` hands out items as well as weapons.

## 2026-12-26 — Act II, lane Bosses: nine of them, and one who is not your enemy
- **One machine for all** (`bosses.rs`, `bosses/`): a boss is a table of fights, a fight a list of moves, a move a warning,
  a strike and a rest. What is painted on the ground, what hurts, what a joiner sees and what the bot gets out of the way of
  are the same function of the same clock. Nothing gets through while it changes from one fight to the next, nothing
  skips one, and the bar has a mark at every line.
- **The Craterpillar:** the chase, the bloom, the choir. **Judge Anubot:** the verdict, the court, the sentence. His light is a
  light now, and shade is shade: a hill between him and you is a dark place on the ground, drawn by asking what hurts.
- **The Hollow Cosmonaut** on the Dark Moon. Eight metres, nobody in it, a television for a face. Nothing hurts him but in the
  light of his own picture, and the horde stops in it to watch. One beat in four, "down" is where he is. In the end he turns
  round to whoever is there, and sits, and everything stops: the clock, whatever was in the air, all that is written on the inside
  of a helmet; and the horde steps back, so that nobody stands between the two of them. He waits for as long as it takes, and
  whenever his telephone rings a line of light goes round the world from where he sits. Whoever gets there first answers for
  everybody.
- **Four small ones:** the Welcome Committee and Prospector-9 (whose hat comes after you by itself), the Party Line, which you
  can pick up (and then the horde stands round it and listens, too), and the Ballerina, who plays at statues.
- **Put together out of pieces every frame** (`bosses/rig.rs`): five bodies whose boots stand on the hill they are on.
- **A blow at the worm was one blow, and so was a volley at anybody:** of three rivets two came to nothing, on every
  boss. Their health is measured with a bot that has the cards of that minute and dodges like a man (`bosses/probe.rs`).
- **Straight there:** `--boss NAME [--phase N]`, headless (it has to be beaten) and with `--dev` in a window.

## 2026-12-26 — The face of the game, after three reviewers had been at it
One of them played it, two read the code: thirty-seven findings, and nearly all of them were real.
- **The radio stays off everything.** Mission Control used to print over buttons, cards and the new suit.
  The strip looks for room the page has left, and waits if there is none (`radio::room_for`, `ui::Taken`).
  The news says a thing once, what is dangerous first, and nothing that is over; and she no longer explains his
  weapon to somebody who is reading how it went (`voice::leaves_the_field`).
- **He is told:** what the ten minutes are for (the door), what silver buys, what a finished quest opened, what
  the DAILY is, why a session ended, and that the world does not wait behind a card in a squad.
- **Cards say what the gun will do.** Six weapons were promised shots they never fire. A behaviour names its own
  lines now, and a self-check fires every weapon to see whether they are true (`combat::volley_self_check`).
  Suits do too: two of them were good "while sprinting", and nothing here sprints. It is a slide, or a rail.
- **Nobody is held by a panel.** Whoever goes down over a chest or a hand of cards is let go of it, and finds the
  same cards when he is up (`interact::let_go`); the menu shuts over him too. A chest answers once its card has
  turned over.
- **One press ends nothing.** ABANDON RUN, END and LEAVE SESSION ask once, and a hitch does not eat the question.
  SPACE, which is the jump key, does nothing for the first second of the results, and after a win nothing before
  the receipt is out; ENTER goes on at once, as before.
- **No mouse needed:** the arrows lay a finger on whatever can be pressed, ENTER presses it (`ui/finger.rs`). A
  question that comes up takes the finger to its answer; on the shelf he reads along with the arrows, and ENTER
  takes the book to the till.
- **It remembers** his suit, his world and tier, his friend's address, and how many of the first run's lessons he
  has had: they go on where a short run broke off. The address can be pasted, message and all (`arboard`).
- **Mars has to be earned** on a new save, as the quest that gives it always said (SH3). Old saves keep it.
- **Markers go round what is written, and round each other.** With large writing and a boss up, one direction in
  five put its marker across something; two big ones on the same side printed BIG ONE over BIG ONE, and the door
  behind them had no marker at all. A self-check tries every direction now, with half a dozen things in it and at
  four sizes of writing (`markers::place`). While a boss is announced, what his name lies on is not shown: first
  who, then where. And he is not announced across the heading of a page: the name goes to its usual size when one
  opens.
- **His sentences break where he draws breath**, and a number stays with its unit (`kit.typeset`, `kit::whole`).
- **Nothing blinks.** Filmed frame by frame: back from the settings the whole world stood there at full
  brightness for three frames; with every card banished or bought the headline went out for one; and the strip
  lay across the menu as it shut. A page goes in the frame it is over (`panels::clear_away`), one that is laid out
  again is whole from its first frame (`kit::settled`), and the menu lies where it was when the settings go.
- **Sharp at any size.** A patch is drawn once, 128 pixels across, and the shopkeeper stood there at twice that,
  a card's picture at three times it on a 4K screen. Whatever has more pixels than that is drawn again at the size
  it has (`kit::enlarge`). And tape at an angle has a clean edge: its picture used to end where the tape did.
- **A joiner's bar** shows the boss at the door, not whoever comes first (L11). And the menu says which help is
  switched on: it always did, on a tape that hung on nothing and was never seen.
- **Colour-blind palettes:** Epic is a deep plum on paper, where its pearl could not be seen, and the oxygen tube
  has a light line where the level is.
- **To be recorded:** `first_door` ("later" in `assets/sound/script.json`). It is printed, and not spoken.
- **Verified:** smoke 6/6, RULES and GUESTS OK, 24 staged probes, a run by keys alone, host and joiner over
  loopback, every page looked at in 720p and 1080p. Not on a real graphics card, and not compiled for Windows
  since.

## 2026-12-26 — The rushes: every weapon on film, and what it does to people
Each weapon was filmed for a few seconds in the same crowd and looked at frame by frame. Most were good.
Three things were not:
- **Lightning could not be seen.** It ran from the middle of one body to the middle of the next, inside all of
  them, and what you noticed was a crowd gone white for a frame. Now it is a cartoon bolt (`Shape::Bolt`: ink,
  colour, a white wire, a side branch) that jumps from head to head, and whoever it hits shows his bones: a
  spine and ribs on a gumdrop, on an alarm clock, on a boombox with fists (`horde::marks`).
- **Cold was a carpet.** Nobody standing on it looked cold. Now they turn to ice from the field outward, snow
  lies on whatever of them faces up, and they shiver.
- **Ragu read as blood.** Dark red pools with pointed edges, in a game for everybody from ten up. Now it is
  tomato, with spaghetti in it and two leaves of basil, and it is not the orange of a warning either.
- The bones blink twice a shock and at most once a second, under the three a second that are safe for
  everybody, and not at all for whoever asked for fewer flashes.
- **Whoever stood in anything quick had no face.** A Shambler among nine discs was hit fifteen times a
  second and was white for all of it: a crowd of paper cut-outs, and strobing on top. Now a body is white for
  a tenth of a second in every third of one at most, and only flinches in between (`horde::acting`, `FLASH`).
- **Nobody had ever seen the Laser Pistol fire**, and it is the first thing two of the suits hold. Its shot
  is gone after three pictures, it starts behind his back, it was taken away a metre and a half short of
  whoever it hit, and the star that marks the hit was drawn inside him. Now the muzzle flash reaches out from
  behind him, the shot's line hangs in the air for a sixth of a second and is pulled in after it, all the way
  to the body, and the star sits on the skin, on the side it came from, as big as what it cost. The same for
  the Kunai, the Rivet Gun, the Gatling Laser and what they grow into; and the star is every weapon's.

## 2026-12-26 — The old compiler
A laptop without a Vulkan driver draws by DirectX 12, and there Microsoft's old shader compiler turns ours
into its own. Nobody had ever asked it. Asked, with every shader of all three worlds: it takes them all.
But it takes its time, half a minute for the crowd alone, and the curtain used to give up after two and a half
seconds without progress: **the first run on such a machine would have been a fight against nobody you
could see.**
- Where that compiler works the curtain waits for it (`curtain::PATIENCE`), HIM walking his little walk in the
  dark, and after eight seconds the note says why. It happens once each time the game is started, not at
  every curtain.
- Shaders were being built by one thread out of four. Now by all but one (`ignition::hands`), everywhere.
- Every act brings new shaders, so the question can be asked again at any time: `tools/dev/shaders.sh`.

## 2026-12-26 — The first second of the program
Two Windows builds had gone out, and nobody had ever opened one of them in a window: under Wine only the
smoke without a picture had run. So it was opened. No window, no message, no log, nothing: the library
picked DirectX 12, the driver gave the device up, and the program was gone before the panic hook that
would have said so existed.
- **The log and the box that apologises come first now** (`playlog::open`, before the app is built), and
  before the first picture the box talks about the graphics driver, because that is what it nearly always is.
- **There are two ways into a graphics card on Windows, and the game tries both** (`ignition.rs`): what
  falls over before the first picture starts itself again by the next way, in the same log. What worked is
  noted beside the save. A start that took the whole program with it leaves a note that says "trying", and
  the next start goes the other way.
- **Dot says so when there is no graphics card** and the processor is painting everything (`by_hand`; her
  line waits for the next recording, until then it is a caption).
- The log says which driver draws, and how long the first picture took.
- **No Windows build leaves without having shown its title** (`tools/dev/windows.sh` opens the exe in a
  window under Wine and waits for the first picture; it keeps a photograph of it).
- `film.sh ring` looked the wrong way since the ring became a collar. From where he lands it stands behind him.

## 2026-12-25 — Act I, lane I-A: the three worlds, looked at again
Somebody else went through the worlds and brought back thirteen things. All of them were real.
- **Night takes nobody away any more.** On the Moon's far side his helmet was 1.05 to 1 against the
  ground. Now the ground and the rocks keep only half of the night's light, and whoever stands on them
  keeps all of it, with the sky's own light along his upper edge: 2.8 to 1 on the same spot, and the
  ground as dark as it was. Mars's thorns, which slow you, shine a little.
- **Nothing comes up through light.** The Dark Moon's plates cut holes in lamplight and in warnings, and
  a hole in a warning reads as a safe place. Lamplight is paint in the ground now; warnings are asked
  what covers them, and ground does not count (`src/bits.wgsl`). The veins and every other edge of the
  paint are as sharp as the pixel they fall on, and by night the pools have the stars in them, where
  they used to look like pits.
- **The lens stays clear** (`scenery::make_way`): what goes on taking a fifth of the picture ducks out of
  it whole, to a stump, and gets up again. It used to get holes, like a torn vase.
- **Quieter, and more of it:** craters come in fields, big and small, old and new, not in polka dots.
  Fewer than half as many hoodoos on Mars, and between them striped fins with an eye worn through and
  tables on one leg. The light shafts are about a third of what the loudest was, and less by night.
- **The dust storm** is two torn sheets of painted dust going round, not a glass ball (`scenery/dust.rs`).
- **Fronts:** nothing solid within 2.5 m of whatever has a front to be read from, the miniboss's cache
  steps out of the rocks it falls into (L7), and the first picture of a run has room in it for each joke.
- **Seen for the first time:** a change of stage, Moon to Mars, nothing of the one left in the other
  (`film.sh curtain`); and all three worlds painted at half the screen's height, in live co-op.
- **Two builds can be timed fairly:** `--photo-time`, beside `--photo` (`tools/dev/win.sh`).
- **Verified** on the last build: smoke 6/6, RULES and FEEL OK, `--techs` on all three worlds with four seeds
  each, unit tests 13 of 13, and thirty places on three worlds looked at for what ducks out of the lens.
- **What a frame is made of** (Mars, the crash site, the software renderer, CPU a frame): about 600 ms with
  everything, 465 with ground, sky and ink on strike. The ground takes about 110 of that, the sky 80, the
  ink 65, the scenery's own shader next to nothing.
- **Not settled:** what the painted worlds cost against the plain ones this lane began with. The run that
  was to say so was cut short when the machine was restarted. None of it has run on a real graphics card.

## 2026-12-25 — The guest between two runs
- **He could go off on his own.** The new results page had AGAIN on it for everybody, and a friend who
  had joined and pressed ENTER would have built a world the host knew nothing of. His page says WARDROBE
  now, and "you go when the host goes".
- **He can change** (L67): from there, and from the title, where LAUNCH says WARDROBE while he is in
  somebody's session. The host hears of the new suit with his first heartbeat of the next run, and he is
  taken along from whatever page he is on when the host launches, the wardrobe included.
- **The version** is on the title, small, beside QUIT: two players only meet if it is the same on both.
- **A slow machine keeps its place.** netcode hung up on anybody who was quiet for 15 seconds, and a busy
  computer can take longer than that over the first frame of a world. It waits 40 now (`NET_TIMEOUT_SECS`);
  what the player is told goes by our own counts, which know a long frame from a silent host, and an
  address where nobody answers is given up after 12 seconds instead of 15.
- `--visit title:guest,wardrobe:guest,results:guest` photographs the three pages the way he sees them.

## 2026-12-25 — Lane I-E: the front of house
- **The title** (`src/title.rs`): Milo sits on the edge of a small moon beside what is left of his ship,
  kicking his feet and looking at home. He waves at a pointer that comes near, looks at his boots, and
  nods off when nobody has touched anything for half a minute. The letters of the name are heavy: each
  one that lands bounces him on his rock. The moon, its props and its sky are the game's own, so the
  title gets better whenever the world does.
- **The turtle** (`src/turtle.rs`): in the corner a television held together with tape, and a bad signal
  from a kitchen counter at night: a tank, a plastic palm, a castle, and him. He blinks, looks round,
  walks to the glass and sometimes bumps it with his head. Tap it and he notices; go on tapping and he
  goes in. `turtle::tube::television` puts the set on any page and `clear` says how good the picture is.
  His name is covered with tape, and written nowhere a player can see it.
- **The pages:** the wardrobe is the inside of the capsule, with Milo trying on whatever is pointed at;
  WHERE TO is his own drawing of the way home with the real worlds turning on it; the tomes are books
  strapped to a shelf, the quests a list pinned up with tape, the settings a control panel that shows what
  a setting does while it is changed. A run ends as REWOUND or SIGNAL CLEARED and a receipt that prints
  line by line beside the last picture, and ENTER goes again at once. Strips of tape cover the join from
  one page to the next, and while the graphics card learns to draw the game he walks along in the dark.
- **Every button, key, rule and price is as it was.** Put right on the way: L53, L54, L73, a click on the
  chart that made a new run every frame it was held, the ENTER of CONNECT that was LAUNCH as well, an
  address typed quickly on a slow machine that came out shuffled, and a key or a click in the dark before
  the first picture, which pressed a button nobody could see. The host's own address is printed large, and
  the first thing a friend types takes the place of the address that was there.
- **The HUD is painted on the inside of a helmet:** it goes on as the lights go up on a run, and when the
  run is over the camera leaves it behind with him, so nothing is written on the last picture.
- **Damage numbers in a crowd** are added up where they would touch on the glass, not where they are near
  each other on the ground: one blast in a horde used to be thirty numbers on top of one another. Long
  ones are shortened (12.4K), and a hit round the back of the world shows none.
- **Tools:** `--dev --visit title,wardrobe:locked,where:all,dark/3,...` photographs the front of house, the
  tour's last stops (`lost`, `won`, `abandoned`) the end of a run, and `--hurry` lets the motion keep up
  with a hand on a machine that draws three frames a second. `tools/dev/reel.sh <prefix> --visit title/5`
  (or `--autodrop --tour cards:3`) films any of it at a true thirty frames a second, however slow the
  machine is, with `--hands 1.6:Digit2,3:click@230x414` at the keys: the only way to judge motion here.

## 2026-12-25 — Light is light, and a bang is over before you miss anything
- **Lasers** (`bits::Stuff::Laser`): the mining laser was three hard bands inside a line of ink, and near
  the lens it was a carpet over half the picture. It is a white wire in gold and orange now, with a glow
  that ends where it stops hurting and light on the ground under it. DEATH RAY has a coil turning round
  it and leaves the ground burnt. What the horde fires keeps its ink: that one has to be seen.
- **Nothing you fire may hide what comes for you.** Lasers, clouds and stars keep to a share of the
  picture, however near the lens they are (`LASER_SHARE`, `CLOUD_SHARE`, `STAR_SHARE`, held by the
  rules-check). An explosion is fire first, then a low ring of dust with its middle open: it used to be
  half a second of brown smoke over the crowd it had been fired at.
- **Burnt ground** (`Shape::Scorch`) is darker ground, not a black hole with an outline, and it lies under
  every warning.
- **Whose is it?** Whatever is drawn for an astronaut says so (`Bits::of`): a friend's trails, fields, tolls
  and stars are all there in a thinner coat, on every machine, and the host sees only his own numbers.
- Two shaders under one number stop the game at once (`toon::our_shader`). Two lanes had just done that.

## 2026-12-25 — Act I, lane I-A: three grey domes become three places
- **Sky** (`sky.rs`): one painted dome for all of it. Gouache nebulae, three sizes of star, a toon
  sun that `daynight` can still shrink and eat, air that hugs the limb and lights up along the
  terminator, Mars's two moons, and eyes that open far away over the Dark Moon. The Moon's has the
  Earth in it, turning, with a real day and night, over the crash site.
- **Ground** (`relief.rs`, `ground.rs`): laid out to be moved over instead of scattered. Bowls to
  surf with lips that throw you, a half-pipe, mesas with a ramp up one side, canyons, tilted plates.
  From space each world is a face. Painted per pixel in four flat tones, and so is the water on the
  Dark Moon; drawn as patches, the ones behind the horizon not at all.
- **What stands on it** (`scenery/`): about four hundred things a world, landmarks by hand and the
  rest strewn from the seed, with a four-metre lane between any two. `plan` is rules and runs
  everywhere; the models bake into a hundred meshes or so. The Dark Moon's rocks watch you, and its
  giants are lamps: you run from one pool of light to the next. (`--rules` now walks round every
  model and fails it if you can see into it. Half a dozen things had faces that were never there.)
- **Rails** (`techs::Spine`): the bar runs where a big wheel would roll along the crest, over the
  cracks instead of into them. The worst kick for a rider went from about 50 g to about 2, and he
  carries the bar's climb now, so a rail that goes up throws him.
- **What you walk up to** (`scenery/things.rs`, `dress.rs`): real models and small performances for
  every interactable, pot and plant, a quiet shaft over each so it can be found over the horizon,
  twelve lamps round a charge ring that fill as it does, and a Shady Guy whose case empties as you
  buy. The Mimic is that same chest.
- **Photo mode** (`photo.rs`, `--dev --photo LIST`): the game poses its own pictures.
- **Co-op:** the layout is still a pure function of the seed on every machine; no wire change.
- **Verified:** smoke 6/6 five times running, RULES and FEEL OK, `--techs` 12 of 12, unit tests 5 of
  5, 13 warnings; host and client count the same props and the same `layout_sum` on all three worlds;
  random places, headings and hours photographed on each, and into the sun. A frame costs 5 to 19%
  more CPU in the software renderer than the grey domes did, everybody's Act I work included. Not
  seen on a real GPU yet, and that is where the sky's budget has to be measured.

## 2026-12-25 — The horde, after a stranger had looked at it
- **An independent review** went through the lane with a camera and wrote down what was wrong. This is what
  came of it.
- **An elite wears a light and no longer a border.** White-hot where it leaves the body, then the affix's
  colour, then nothing, and only ever round the outside, whatever part of the body stands in front of
  whatever other part. The body keeps its own paint. Leaden glows like an ember; Cursed-Touched is a
  darkness with gold running in it, and nobody takes it for a plain gold elite any more. When its
  signal is bad the picture is cut in level slices and shown twice, pink and blue. It used to be the body
  that was bent.
- **Danger is one colour in any weather.** By day the sun washed it out to salmon on their faces. Now the
  shader works back from what the screen should show: at noon an eye that is about to bite measures
  (248, 56, 24), and the ring on the ground at Mars noon (240, 56, 16).
- **A hit no longer hides who was hit.** Under four weapons a boss was a white statue four frames in ten.
  He pales for 60 ms now, never his face. The tick of a field makes a body flinch and nothing else, and
  with PHOTOSENSITIVITY on the whole screen shares one budget of flashes.
- **No two Shamblers are the same Shambler.** The big eye, the tooth and the aerial on either side, three
  tempers, twenty degrees of green.
- **Made again:** The Static by day (two dead holes and a slot of a mouth, which opens too far), Rollo (he peeks
  out of the slit where the curl closes) and the moth (four big wings held high, feathers for feelers).
- **Everybody can be dead and dizzy**, The Static, the pilot in his saucer and the drone behind its shield too.
- **A boss says so before his twelve shots**, and no longer rears up for an attack that is somebody else's.
- **Judge Anubot has a face.** He always had one, but he is nine metres tall and the camera looks down: it was
  above the picture, or behind the clock, for the whole of the fight. Now he goes down on his haunches and
  leans over whoever stands before him, as one does to look at a beetle, with the scales held out of the
  dust and his light coming out of the lens he looks through. He gets up only to bring the gavel down.
- **Something the size of a house moves without steps.** A tag has few bits, and every step of the Judge's
  turn threw his scales six pixels in one frame; no still showed it, consecutive frames did. A body now
  carries what its tag rounds off in its own scale, a thousandth of it at most. Turns, wind-ups and the bow
  glide, and nothing has left its batch.
- **Costs**, a thousand bodies on the Moon at noon in the software renderer, CPU a frame, mean of two
  interleaved rounds: in view 1424 ms (1723 before this round, 1080 with the old blobs), behind the
  camera 1111 (1339, 1067), on a nearly empty planet 613 (712, 648). Whoever is outside the picture wears
  the far mesh now. Nothing is ever drawn alone. (What a body carries in its scale costs nothing that can
  be measured: 1154 ms with it, 1148 without, four interleaved rounds.)
- **Not verified:** none of it has run on a real graphics card.

## 2026-12-25 — A friend's fight is on your screen too
- **Before:** the host fires for everybody, and a joiner was told only what came of it. His friend stood
  there swinging at the air, and round him things fell over.
- **The echo** (`src/echo.rs`): on a joiner's machine every teammate has a stand-in for the sheet that
  machine does not have, and the code that fires everybody's guns fires his as well. Rockets, discs,
  drones, yo-yos, beams, novas, a ghost's volley, the sound of each: whatever a weapon does in its owner's
  hands it does over there, and the next weapon we invent needs nothing.
- **It keeps no time of its own.** The host counts every volley, and the echo fires when the count goes
  up, so a friend's bell tolls when the horde flinches. (The first idea was a stand-in on its own clock.
  After a minute it would have been ringing for nobody.)
- **It costs a few bytes** a second for each man, and never a message per shot.
- **Small things next door:** loot flies to a friend on a joiner's screen (L69), spit no longer passes
  through him (L71), and the ring of a field is as wide as what it hurts, for everybody (L15). Nothing
  that flies home fills the lens on its way past it.
- **Seen in two windows,** side by side: after a minute and a half the host had counted 38 wrenches, 37
  rockets, 56 discs and 21 bells for his man, and the joiner had seen every one of them.

## 2026-12-25 — The sound goes back to its maker, and comes out braver
- **A review with instruments** of lane I-D found what a report that only asks its own questions cannot.
  Everything in it was looked at again, and the report asks those questions now.
- **The hardest moment of a run has music of its own.** When The Static found the boss, the band fell
  away to a drone. Now the riff limps on, half a step out of true and with teeth missing, and somewhere
  behind it a rusty box plays scraps of the tune. The recorded bosses get their tape chewed instead.
- **The Dark Moon is afraid.** Five times a minute everything stops, the heart and the wind too, and one
  small thing happens in the hole. The music box down there is up to half a semitone flat and does not hold
  still.
- **Every weapon, every button and every card has a voice in a bare checkout as well.** A clone without
  the recordings used to fire eleven weapons in silence; 72 of the 80 effects have a recipe now, and the
  other eight are Milo's own grunts, which nobody can synthesise. The four bosses no longer share one
  throat there, and his boots know powder from gravel from wet moss.
- **A sound is somewhere, and somebody's** (`SfxAt::of`). A co-op host heard his friend's crits, bells
  and slides from across the planet as if they were his own; now they come from where they are, and a
  friend's are quieter. A joiner hears his own weapons, his own crits, the tick that sits down on him, and
  his friend's weapons as his arm goes off (which waits for somebody to hit now, as the real one does).
- **Nobody lands in silence.** A quick thumb on a slow machine is played in by the title's music box until
  the band of that world has been recorded.
- **A bite is a bite, to the ear too.** The alarm in the suit is for a tenth of him or more.
- **Small rewards:** the level-up fanfare climbs through four floors, one a level; power-ups and cages got
  a smaller sound of their own; the cache of a miniboss finally pops.
- **A world that has stopped holds its tongue.** The Judge's light hummed through the last four notes of
  every run that ended in front of it, and a laser through every hand of cards.
- **A plain hit is heard everywhere.** On Mars it lay under the bass, and under The Static nobody could
  have told whether he was hitting anything. The desk now keeps a hollow in the music, and a deeper one
  in the noise, exactly where a wooden knock is.
- **Not verified:** still nobody has listened to any of it. It was judged by measurement and by looking
  at pictures of it.

## 2026-12-25 — The game has a face on the task bar
- **The badge** (`src/ui/badge.rs`): a mission patch with Milo behind the edge of the Moon, his lamp lit,
  and the Earth hanging out of the frame. It is drawn by the code that draws every other patch, from his
  real helmet, in seven sizes; the small ones leave out what nobody could see.
- **Where:** on the window, on the task bar, and on the Windows program itself (`build.rs`).

## 2026-12-25 — P14: a friend who joins plays the whole game
- **Before:** a joiner could walk and shoot, and that was all. Nothing that stands on the ground
  answered to his E, the card for a ring he had charged opened on the host's screen, and once The
  Static had the host nobody could take the way out.
- **Hands** (`src/interact.rs`, `src/guests.rs`): every machine lays its own man's hand on a thing.
  What the squad has between them the host settles, the first hand counts, and whoever was late gets
  his gold back. A chest holds a card for everybody and the one who opened it has the better luck; a
  ring blesses whoever stands in it; anybody can take the way out.
- **Eyes:** he sees the horde and the loot that were there before him, and a gap in the line no longer
  leaves enemies he cannot see. Chests open, rings fill and pots break for him too.
- **What he feels:** his own numbers, crits and stars the moment his blow lands on his screen, every
  blow that lands on him, the ground under a slam, and the same announcements as everybody else.
- **An ending, and his pay:** the last picture, the results, and his share of what the squad did while
  he was there, into his own save. If his line breaks he comes back to the suit he had on.
- **Decided here, as the plan's director:** that share (D5), and the GDD's rule for chests (D4).
- **Two builds meet only if they are the same code.** `PROTOCOL_ID` is a hash of the source, made at
  build time. Nobody has to remember to change it.
- **Found on the way:** a blow on a shield had a recorded sound that nothing played, and a
  won run ended with neither its fanfare nor a word from Mission Control, though both are recorded
  (L77).
- **Seen in two windows:** a whole journey over three planets, with a chest, a ring and the way out
  taken from either side; a squad that goes down, and the run after it; a friend who comes in late;
  and a host whose machine freezes. A joiner whose own machine hangs no longer blames the host (L76).
- **Then three readers went through all of it,** each looking for one kind of trouble, and three more
  checked what they had found. Twenty things came of it, among them a host who could be left on the last
  picture for good (M29), and a joiner who could be paid for a boss that was still standing. All of them
  are mended.
- **While we were at it, manners:** a save that cannot be read is set aside and the last good one taken
  (M13), only twenty session logs are kept, the Windows game brings no black console with it, and if it
  ever falls over it says so, and where the log is (`src/home.rs`).
- **Left for later:** a teammate's shots are still not drawn on a joiner's screen (done since, see above),
  and to change his suit between two runs he has to leave the session (L67).

## 2026-12-25 — It stays smooth on a slow machine, and a bite is a bite
- **The world can be painted with fewer pixels than the page** (`src/picture.rs`). A thin laptop with a
  big screen spends nearly all of a frame on the world, and the letters cost it next to nothing. So the
  world may shrink to half the screen's height, and every letter, number and card stays sharp.
- **Nobody has to know.** On AUTO the game looks at the clock: if a usual frame takes longer than 20 ms
  it paints smaller, looks again, and goes back if that was not what the machine was waiting for. It
  begins the next evening where it ended, one step sharper, in case. SETTINGS > DISPLAY > 3D RESOLUTION
  says it by hand.
- **On film:** at 72% it takes a second look to see it, at 50% the ink is a little coarse, and the
  moment it changes shows in no frame.
- **The red at the edges of the glass now says how bad it was.** Every hit used to be painted at full
  strength, so with a crowd waiting at the crash site the screen flashed red twice a second for three
  oxygen a bite. A bite is a breath of it now, and a quarter of what he had left is all of it.

## 2026-12-25 — The first minute starts in the first second
- **Measured:** every enemy comes from over the horizon, 14 to 19 seconds away on foot, so a run began
  with an empty field. Six bot runs on the Moon had 0 kills after ten seconds and one to four after
  thirty; on Mars most of them still had none after fifty.
- **The reception** (`enemies::receive`): when the iris opens there are six of them in a crescent in
  front of Milo, staring, and twelve more already on their way from all sides. They have been standing
  about for years, so for once their bite is softer. It happens on every world, with that world's own
  crowd.
- **The horde meets you where you are going** (`enemies::from_where`). A Shambler does 3 m/s and Milo
  8.5, so half of what was sent never caught up with him. The faster he runs, the more of them come
  from ahead.
- **The wrench waits for somebody to hit.** It used to swing once a second whether anyone was there or
  not, and an enemy he ran past had usually bitten him before the next swing. Now it is ready, and the
  first one inside its reach is bonked at once.
- **After** (six bot runs a world): 8 to 14 kills and the first level-up inside ten seconds on the Moon
  and Mars, the second level-up by twenty, and the bot lives as long as before on the Moon and longer
  on Mars. The Dark Moon, which nobody is meant to begin on, gives 4 to 7.
- **On film:** the iris opens on Milo looking out at us, with six of them lined up behind his back.

## 2026-12-25 — P42: everything you hear is recorded now
- **Decided by the user:** remake all the sound with ElevenLabs. It is the one exception to "everything is
  made in code", and `docs/SOUND.md` is its page: the idea, the cast, how to change a sound, and why the
  recordings themselves are not in this public repository.
- **What there is:** 560 recordings under 251 names. Thirty-nine names of things that hit, burst and
  buzz; forty-five of places, feet, coins and creatures; fourteen pieces of music (a fight, a drum
  track and a bed for every world, a fight for each boss, the title, the shop, The Static) and
  twenty-three instruments that play the tune; a hundred and twenty spoken lines and Milo's grunts, sighs and laughs. One file of 31 MB, inside
  the program.
- **Who speaks:** Dot at Mission Control, Judge Anubot, the Rover, Shady Guy, and The Static, which uses
  Dot's voice. In ten ordinary minutes about 25 lines are said, 14% of the time. Never twice running,
  never over somebody more important, and every line is on the radio strip as well (CAPTIONS).
- **How the music behaves:** it no longer fades up with the horde. Drums join the lullaby on a bar line,
  the fight lands on a bar line out of a drum fill, and when there has been peace for a while the band
  stops and the lullaby starts again from the top (`src/deck.rs`).
- **How it was judged by somebody who cannot hear:** by numbers and pictures of every take, a sound
  recogniser, and a listening model that was played the finished cuts blind and asked what they were.
  Eight effects that it called "a camera shutter" or "a zip" were recorded again.
- **Without the recordings** (a bare checkout) the game builds, passes everything and plays the
  synthesised sounds it had before.
- **Not verified:** no person has listened to any of it.

## 2026-12-25 — The game takes the whole screen
- It opens as borderless full screen; F11 or Alt+Enter gives a window back, and the choice is saved
  (`src/screen.rs`, SETTINGS > DISPLAY). A solo run pauses itself when its window loses the focus.
  None of it applies to a game started with arguments: films, bots and two windows side by side.

## 2026-12-25 — P41, lane I-C: the kill
- **Bonk them into orbit** (`src/orbit.rs`): nothing that dies disappears any more. It is held for a
  moment on the blow, knocked off the planet, tumbles up, glints, and joins the ring. By the boss the
  world wears a ring made of everything you bonked, and the results are laid over a picture of it.
- **What a hit looks like:** one particle system for every spark, puff, ember and star
  (`src/bits.rs`), every weapon's flight drawn for what it is (`src/shots.rs`), and every warning
  on the ground painted by one hand in one colour (`src/peril.rs`).
- **How a run ends** (`src/farewell.rs`): the camera leaves, the planet turns in its ring with Milo in
  front of it, asleep on nothing or standing on top.
- **The curtain** (`src/curtain.rs`): every change of scene closes and opens through a round hole, like
  the end of a cartoon, and behind it everything that will be drawn in the next scene is drawn
  once in the dark. That ended the black flashes at the first use of anything. A `--dev` run logs
  whatever still turns up late.
- **Filming it:** `tools/dev/film.sh <scene>` plays a scene at a fixed 30 frames a second however slowly
  the machine draws, with sound if asked (`SOUND=1`).

## 2026-12-25 — P38, lane I-B: Milo
- The hero is somebody: a big head, two eyes in a dark visor that blink, widen, squint and follow what is
  near, the weapon in his hand and a real swing, the rest of the arsenal floating round him, and a
  slide on the turtle shell painted on his own pack (`src/milo.rs`, `src/armory.rs`).
- Movement: a jump that is remembered when pressed too early and forgiven when pressed too late, short and
  high jumps, weight in the turns, and speed that lifts him because the planets are small. The camera
  opens up with speed. `--headless 1200 --feel` measures it at 30, 60 and 144 frames a second, and
  checks that all three feel the same.

## 2026-12-25 — Salvage: P10, P31 and P32 had been built and never landed
- Three branches of 2026-09-27 were found unmerged when the agents' weekly limit had stopped them.
  Landed: the eight **Glitched elites** (P10), the co-op world that **keeps running behind a player's
  panel** and a teleporter both can see (P31, first part), and **one astronaut with twelve suits** (P32).
  P09's lane had started too, but left nothing to find.

## 2026-12-25 — Act I: the horde gets faces
- **Who they are:** the junk that used to call out to somebody, got no answer, and grew legs. All
  sixteen kinds, the four bosses and the Craterpillar's twelve helmets are characters now
  (`src/horde/cast.rs`, `bosses.rs`): an alarm clock on two frantic legs, a boombox with fists, a
  gramophone toad, a grumpy pilot in a saucer, an astronaut made of television snow. Each reads as
  a black cut-out, everything has eyes, and nothing wears the danger colour until it means it.
- **How they move:** one material and one draw a kind however many there are. What a body is doing
  (stride, turn, bite, wind-up, hit, stunned, dead, whose elite light it wears) is 32 bits in its
  `MeshTag`, and one vertex stage poses it in the picture, the ink and the shadows alike. Feet
  match the ground, eyes lead the turn, they rear back before they bite and glow before they
  shoot. A joiner works it all out from what it already hears; nothing new is on the wire.
- **Elites** keep their own paint and wear a light round their edge in the affix's colour (gold
  without one), seen from across the planet. No more recoloured blobs, no more material swaps.
- **The dead:** `horde::dead_tag` / `killed` give any body crosses for eyes and limp limbs, for
  the orbit.
- **The Static** after dark is all but gone, until it bites: two rims and a mouth, and nobody
  round them.
- **Costs:** a crowd of a thousand takes about 14% more CPU a frame in the software renderer than
  the old blobs did (1160 to 1320 ms), with batching intact (every body in a batch, none drawn
  alone). Of that thousand, 638 stand far enough off to wear a mesh with about 40% of the
  triangles.
- **To look at it:** `--dev --gallery horde` and its sisters (`src/horde/sheets.rs`), and
  `--dev --autodrop --crowd 300 --crowd-kinds all --crowd-watch --bench 24 --photo-out out/crowd`.

## 2026-12-25 — P22 lands: a score, and a sound for everything
- **The scores:** one old tune, "My Bonnie Lies over the Ocean", in four costumes and always one
  note short: a music box running down (title); a heart and a lonely synth that the horde turns
  into a groove and the boss into a riff (Moon); a western that lost its horse (Mars); the same
  music box in a cellar with a tooth missing (Dark Moon). `Tune::Home`, the fifth, plays the last
  note, then one small bonk, and waits for its level. All stems run off one playhead, so nothing drifts.
  The Static drags the tape, eats notes and breathes. A new world is a function in `score.rs`
  and a row in `music::world_tune`.
- **The effects:** 46 codes, a row and a recipe each in `sfx.rs` (four used to be silent). A hit
  is heard when and where it lands, on every machine; a kill pops, a crit has a frying pan
  behind it, a hurt is low and behind a wall, and gems climb the world's scale and then ring its
  chorus. What leaves the planet glints a second later, and now you can hear the star. The first
  of the four notes that end a lost run is Milo's own.
- **The desk** (`mixer.rs`): one mixer on the audio thread, with 40 ranked voices, ducking, a
  room, a hall and a limiter. The crowd steps back while something that is about him speaks (a
  hurt, a boss, a warning), or a riot buries it. Everything is recorded in the background (about
  10 s on four cores, 74 MB, the title first), and not at all on a machine without a sound card.
- **Ears:** `--render-audio <dir>` writes every sound and score to WAV with a report that fails
  on clicks, clipping, seams, silence and sounds too much alike; `--tape <wav>` records a smoke,
  a windowed run or a film (`SOUND=1 tools/dev/film.sh`); `tools/dev/audio_sheet.py` draws it
  all; every smoke ends with `SOUND OK`.
- **Verified:** the report is clean: hit, crit, kill, gem and hurt are at least 13.7 dB apart
  where they are closest (two takes of one sound: 6.1 at most), the danger cues are heard over
  every world in every state and in a riot (where the first desk lost eight of thirteen; a hurt
  now stands 12 dB clear), and 66 things in one frame peak at -1 dBFS. A pitch tracker that
  has never seen the score finds 28 of the verse's 32 notes in the title, 31 on the Moon, 29 on
  Mars, all 32 at Home, and all 16 that the Dark Moon's box has left, in order. Smoke 6/6
  three times running. Taped bot runs sit near -25 LUFS at the default volume. In a window,
  without a sound card: the title, the Moon turning into Mars, and a host with a joiner, who
  hears the blows, the kills and the stars of a real fight.
- **Not verified:** nobody has listened to it; all of it was made by looking at spectrograms and
  measurements. A joiner still hears no crits, pots or boss-attack roars (M23), and teammates'
  bodies are silent.

## 2026-12-25 — Lane I-E: the face of the game (the kit, and everything in the run)
- **The kit** (`src/ui/kit.rs`, start at its header): three materials and nothing else, all made
  in code at boot. A **typeface** of our own: chunky display, open reading and handwritten faces
  drawn as pen strokes and written out as TrueType, with ink cuts for sticker lettering (L66).
  199 embroidered **patches**, the weapons and suits photographed from their real models.
  **Paper, tape and card**, with motion built in (`Motion`), and accessibility built into that.
- **In the run**: a living visor beside an oxygen tube, one lit XP tube, a clock that gets
  frightening, a tray with cooldown sweeps, a radio strip for everything anybody announces,
  markers that name what is over the horizon, the squad as helmets. Level-ups, chests and Shady
  Guy deal cards that say what would really change; pausing lays the build out on a table;
  damage numbers pop, settle and merge sooner.
- **Rules, prices, odds and keys are as they were.** One fix on the way: the key that closes a
  chest or the shop no longer also opens the next thing (L50).
- **Tools**: `--dev --sheet` photographs the kit, `--autodrop --dev --tour` any state of a run.
- **Verified:** smoke 6/6, RULES OK; every state of a run looked at at 1280x720 and the main ones
  at 1080p, a level-up at 4K, UI scale 75% and 150%, the deuteranopia palette; keys and mouse
  driven by hand; a two-window run with a joiner put down and brought back over the wire. **Still
  in the old layout** (but the new type): `menus.rs` and the settings overlay.

## 2026-09-27 — P18 lands: the §11 co-op rules
- **P18:** a downed astronaut becomes a **Tumbling Beacon** — it rolls down the terrain's fall
  line under a planet-high flare (faded near the camera) while its **Static Meter** fills; a
  teammate standing in the ring for 3 s revives it at 50% HP and gets **Hero's Adrenaline**
  (+20% speed, 5 s); a full meter means The Static claims it until the next teleporter, where it
  rejoins at 50%. The §11 party table scales crowd and boss HP; spawns anchor on standing
  astronauts. **Friendly physics** (no friendly damage): swings nudge, blasts and Slams pop,
  cryo fields chill, Tesla arcs jolt. **Drop-in**: a peer seated 20 s+ into a run falls from
  orbit at half the squad's level and fights on autopilot while idle. **STATIC CASCADE** (two
  storm-callers 120°+ apart wrap the planet in a lightning belt) and three named duos (Deep
  Freeze Protocol, Magnet Circus, Rivet & Rescue) with a squad callout on results. Squad HUD,
  Beacon edge markers, the downed player's own panel.
- **Co-op wire:** PlayerVitals carries the down/claim/meter/revive/adrenaline/chill/grace
  fields; RunSnapMsg the cascade charge and squad tally; five hazard-lane one-shots (Revived,
  Shove, Cascade, Duo, DropIn); `PROTOCOL_ID` 0xA570B0_C.
- **Reconciled on landing:** P12's `HitMsg.weapon` and P18's `HitMsg.by` answered the same
  question; one `HitBy` remains with `HitMsg::weapon()` for P12's readers. A Beacon no longer
  lifesteals from shots in flight, regenerates, or takes hits that would reset its meters.
- **Verified:** smoke 6/6; `--revive/--cascade/--duos --coop2`, `--dropin`, `--coop4`, plus
  `--weapons base|evolve`, `--bestiary all --coop2`, `--daynight --coop2`, `--hazards`,
  `--overflow` on the merged tree; a two-instance run with `--dev --downpeer` (a revive over the
  wire, then a real party wipe at 70 s).

## 2026-09-27 — P08 lands: seven new enemies and per-world spawn tables
- **P08:** the batch-1 §9 bestiary, each with its own behaviour, silhouette and one emissive
  accent: Rollo (great-circle roller that runs away downhill and bonks on walls), Trencher
  (tunnels under a ridge, uppercuts grounded astronauts), Aegis Drone (slow-turning front shield,
  10% through it, reads BLOCK), Sunskimmer (whining kamikaze diver, shootable at altitude via its
  column hitbox), Beacon Tick (6 s tracker that pulls the horde), Mimic Chest (14% of chests,
  rolled with the layout; eats the price, shockwaves, flees, refunds the payer on death), Longshot
  Beamer Prime (leads its mark; hills block the railbolt). The director draws kinds from per-world
  spawn tables; `enemies::spawn_enemy_at` is the one entry point for adds.
- **Co-op:** kind codes 9-15, a new enemy-state lane for what a client cannot derive, five
  hazard-lane events; `PROTOCOL_ID` 0xA570B0_B (after P07/P12's bumps).
- **Reconciled on landing:** P07's night pace (`Sun::enemy_speed`) and Beacon tracking combine
  in the movers; P12 stuns hold the Rollo, Trencher, Skimmer, Tick, Mimic and Aegis (a stunned
  Skimmer mid-dive pops); P12's Bell-mark crit and the Aegis block share `apply_hits`.
- **Verified:** smoke 6/6; `--bestiary all` solo and co-op; windowed `--dev --enemies all`.
- **Found:** the UI font draws the em dash as a box ("YOU □ THE HORDE") — logged as L66.

## 2026-09-27 — P12 lands: the Tier-1 weapons play as §6 describes
- **P12:** `arsenal.rs` gives the six newest weapons their own behaviours — lobbed Meatball Comet
  (RAGÙ RAIN splits x3), Static Cling's hug field (FULL DISCHARGE's periodic nova), the Ricochet
  Disc bouncing enemy to enemy and lapping the planet (THE OMNIDISC), the Whoopee's cone shove +
  stun (THE BROWN NOTE's repulsor ring), the Bell's 4 s tolls marking foes for +crit (THE
  ANGELUS's friendly wisps), the un-hit-combo Yo-Yo (SWORD-YO's garrote) with a HUD combo. The
  §12 evolution fanfare runs on every machine; §13 hitstop only on the local player's kills,
  sparse (50/90/130 ms, evolved +20 ms); the 1.8° shake clamp holds at the camera; stunned foes
  cannot attack. `--weapons base|evo|evolve|<names>` and `--dev --evolvenow` probes.
- **Reconciled/fixed on landing:** one cryo-slow path (`HitMsg.weapon`; P30's `SlowMsg` removed);
  the camera's grade comes from the toon bundle and the fanfare dips relative to it; the melee
  swing is a see-through, shadowless crescent over the arc that hit instead of a solid orange
  slab; the weapon probe judges close-range hits only on runs that brought foes into reach.
- **Verified:** smoke 6/6; `--weapons` base/evo/evolve solo and co-op, with `--fast-boss` (nova
  134 hits, repulsor 117); windowed swings (via a temporary 2 s swing life) and the fanfare;
  co-op 60 s (client 107 proxies, `local_sim=0`).

## 2026-09-27 — P07 lands: the turning sun, night rules and the world gimmicks
- **P07:** `daynight.rs` — ONE sun (`Sun::of`) replacing the fixed `sunward`/`is_night`; the host
  turns it and eats it (Devoured Sun Shard + Cursed Δ every 60 s toward night-lock), both on
  `RunSnapMsg`, clients dead-reckon; lighting follows it everywhere (a lit crash site at the
  start); night = +15% horde pace, spawns 20% closer, +25% kill Gold, the Static fading at
  night; the Moon's Earthside/Farside (Earthlight, brighter gems, +20% elites). `gimmicks.rs` —
  Mars thorn flora snags, Dark Moon spore caps (telegraphed, hazard lane), The Crawl (Static
  massing seen through the crust via an x-ray material, then erupting as The Static rises).
  Headless `--daynight` / `--hazards` probes assert the numbers.
- **Reconciled on landing:** the toon rim now follows `daynight::SunLight` (P03's stand-in sun
  is gone); `daynight::apply_sky` is the one ambient writer and its night end is P36's toon
  night fill (P07's own night ambient fields removed); `--warp` uses the live sun.
- **Fixed on landing:** the Crawl's sites lagged the clock by a frame per level-up (a level-up
  opening mid-frame stops the `playing` systems after `run_clock`), so after a few level-ups
  they were not erupting when The Static rose — pre-Static mass is now derived from the clock.
- **Verified:** smoke 6/6; `--daynight` solo/co-op, `--hazards` on Moon/Mars/Dark Moon solo and
  co-op, `--overflow`; windowed Moon (lit start) and Dark Moon; co-op 60 s, identical layouts.

## 2026-09-27 — P36 lands: the toon art style
- **P36:** `toon.rs` patches bevy_pbr's own lighting module once it loads (3 cel steps, a hard
  specular, a two-step flashlight cone) — every material in every lane gets the look with no
  per-site changes, and crowd enemies keep one draw per kind — plus one fullscreen pass between
  tonemapping and FXAA that inks silhouettes (depth second-difference) and creases (normal
  prepass) and rims sun-facing edges. Per-world `ToonLook` (ink, night fill, saturation,
  exposure, sky); stepped terrain height colours; sparer bloom; thicker ink in high-contrast.
  `--dev --warp noon|dusk|night` gives windowed checks a lit view.
- **Fixed while landing:** charge-shrine rings stood on their edge since v0.1 (an extra
  quarter-turn on top of `frame_quat`) — they now lie flat and outline the 4.2 m zone; props now
  keep 12 m (`START_CLEAR_ARC`) clear of the drop point, so a stage never opens with the camera
  inside a boulder. The sky colour has one writer (`toon::apply_world_look`). P30's meshkit
  winding fix kept over P36's duplicate.
- **Verified:** build, smoke 6/6 (incl. the winding self-check), windowed Moon/Mars/Dark Moon at
  noon, three fresh layouts with a clear start, co-op 50 s with identical layout checksums.

## 2026-09-27 — P30 lands: the solo/save/world/combat known-issues sweep
- **Context:** the second container wipe lost the first builds of P07/P08/P10/P12/P14/P22/P30/P32
  and the partial P11/P13/P36. Rebuilt with GitHub backup branches (`claude/pensive-keller-0cood4-PXX`,
  approved by the user) and a `tools/dev/` harness in the repo. Six lanes then ran until the
  account's **weekly agent limit** (resets 2026-10-02 10:00 UTC) stopped every agent mid-build;
  their work is saved on the backup branches, and the lead now lands it directly.
- **P30:** the save counters bank again (H1: `bank_results` reads a run-long snapshot of the local
  sheet; H2/H3 were already fixed by P01); the save format tolerates new counters, renamed content
  and crashes mid-write (M13); meshkit winds outward (M12 — the astronaut's backpack and limbs no
  longer render near-black in daylight); B/T dev keys need `--dev` (M14); pots are out of the cap
  and overflow dissolves far stragglers into The Static with a per-stage backlog (L16, M16, M17);
  the spatial hash scans only reachable cells (M18); ABANDON clears the pause overlay (M19);
  per-planet skies (L6); props kept clear of interactables; cached terrain and rig assets (L8/L9).
- **Verified:** build (21 warnings, none new), smoke 6/6, `--overflow` solo + co-op (4000 ticks),
  windowed solo 32 s, two-instance co-op 50 s (client 93 proxies, `seq_gaps=0`).
- **Not done:** the independent adversarial review (the agent limit hit first); the lead reviewed
  the save-format change line by line.

## 2026-09-27 — Wave 3: P05 Tomes 8 → 23 + loadout + P06 Movement techs + Antipode Blink
- **P05:** all 15 GDD §7 tomes as stat lines folded by `recompute_stats` (so a joiner's own tomes
  reach the host in `PlayerBuildMsg`), each wired to its effect site (`tomes.rs` has the table);
  10 ranks at 100·1.6^rank Silver, a 4-slot loadout (`TOME_SLOTS_MAX` 8 via quests), `MetaSave.version`
  + `migrate()` (old 20-level tomes → ceil(L/2) ranks, slots rebuilt from quests, unowned tomes
  dropped from the loadout); the TOME LIBRARY screen (`AppState::Tomes`, scrolling card grid);
  HUD CROWD/NIGHT/MOMENTUM and a pause TOMES line; Horizon calls on the pickup lane (+ HorizonSettle),
  Nightfall's beam on `NetItemVis.lamp`; Static Silver paid once at banking; Elite excludes bosses.
- **P06:** new `techs.rs` — the Slam (air slide held → dive → host shockwave that needs a ramp:
  `player::steer` lets a wish steer above run speed but never add to it), Grind-Lines traced from
  the terrain's ridge crests (one merged rail mesh, interactables kept 2.5 m clear), the Antipode
  Blink item (Q, exact antipode, momentum turned about the camera axis, HUD dial) with Boomerang
  Insurance routed through it, F flashlight, 60% air control, Shift slide, slope-boost and slide
  plow; joiner edge presses ride `PlayerInputMsg` as wrapping counts (`EdgePresses`).
- **Integration:** conflicts in 5 files (`net.rs`, `items.rs`, `player.rs`, `main.rs`, `headless.rs`).
  Both branches took `PROTOCOL_ID` 0xA570B0_7, so the merged wire is `_8`; `NetItemVis` carries
  P05's `lamp` then P06's `blink_cd`/`antipode`; netcode notes are 2g TOMES, 2h MOVEMENT TECHS.
  Cross-package fixes: both packages wrote the flashlight's intensity (P05 every frame for
  Nightfall, P06 on the F toggle), so Nightfall would have relit a beam switched off — now
  `sync_flashlights` only keeps the switch and `tomes::apply_flashlights` (ordered after it) is the
  one writer (`FlashlightBeam.on` × Flashlight stat), and the duplicate `FLASHLIGHT_INTENSITY` is
  gone. Found in review: a Dead Man's Tether rewind (or a joiner's snap to its host copy) while
  riding a rail was pulled straight back onto the rail by the next `ride_rail`, and a Slam dive
  in the air survived the teleport — `MoveTech::cancel_moves` now runs on every teleport
  (`blink_body`, `combat::move_astronaut`, `net::reconcile_own_astronaut`). Probe hardening:
  Ricochet's fast-boss check was flaky (every shot spent its pierce before coming down), so the
  probe now brings a shot the real firing path rolled a skip for to the end of its life; the
  `--techs` darkmoon co-op Slam stage could bank a dud when the flight brushed a prop; the XP
  pipeline checks skip `--staticnow` (no kill drops XP while The Static is up); the tome probe
  lays its over-the-horizon gems only for Tome of the Horizon; `--techs` with `--tomes` is refused
  (the two probes stage conflicting scenes on the same ticks).
- **Verified:** build clean (22 warnings, all pre-existing). Smoke 6/6 PASS. Every P05/P06 flag
  passes: `--tomes all` (solo, `--coop2`, fast-boss mars), rank-1 banishment/ascension/duplication,
  rank-3 horizon/ricochet, fast-boss elite/static, `--staticnow` (solo, fast-boss, co-op), rank-5
  co-op duplication/banishment; `--techs` on moon/mars/darkmoon-coop2/coop2/fast-boss-coop2
  (darkmoon repeated ×4), `--items new` (solo + co-op), `--deathsave` and `--deathsave --coop2
  --assist`. Windowed: solo 56 s clean; `--dev --tomes all --items antipodeblink,boomeranginsurance`
  with real keys — F turned the light off, Q blinked (blink_cd 11), ESC's pause panel fits the
  stats, the TOMES line and the new controls line; main menu and TOME LIBRARY render. Real co-op
  70 s: identical layout/interactable sums on both sides, client streams proxies with
  `local_sim=0`, `seq_gaps=0`, no panics.
- **Known gaps:** Nightfall reads a fixed sun until P07 (which must replace `planet::is_night`);
  Microwave Gold price/Salvage discount wait for P16; Duplication/Salvage are host-only until P14;
  Golden Tome max ×1.5 (GDD formula) vs the old ×2.0 is a design call; Antipode Blink mastery
  ladder P21/P26; antipode dial until P24's threat ring; no gamepad (P27); jump hang ~0.73 s vs
  GDD ~1.2 s; no tome/tech numbers playtested; `CLAUDE.md` module map lacks `techs`/`tomes`.

## 2026-09-27 — Wave 2: P03 Items 22 → 38 + P04 Accessibility & display settings
- **P03:** the 15 GDD §7 items (Orbital Yo-Yo, Comet Tail, The Overheat, Downhill Momentum,
  Second Astronaut, Encirclement Bonus, Icarus/Anti-Grav Boots, Little Black Hole, Dead Man's
  Tether, Cracked Helmet, The Static Radio, Widow's Ring, Signal Flare, Devoured Sun Shard) in
  every loot pool; per-copy Rarity Grades (+50% per rung over native) and the Cursed family; one
  `run::roll_item` for every loot source; ONE death-save resolver (Tether > Warden hook >
  Antipode/Boomerang hook > Widow's Ring); host-simulated items with `NetItemVis` + item events on
  the hazard lane; camera glides (never snaps) on a Tether rewind. Fixed: the teleporter never
  opened for a boss killed during The Static; a joiner's gold was sent before its Gold gain.
- **P04:** one tabbed settings panel (GENERAL/DISPLAY/VISION/ASSIST) from menu and pause;
  simulation-picked colorblind palettes for danger + rarity; danger outlines; flash reduction and
  photosensitivity that work through base color (unlit materials ignore emissive) with ONE
  screen-wide flash budget; UI scale 75–150% that fits 720p/Steam Deck; damage-number modes;
  0–100% screenshake; §13 assists (density, enemy damage, "one more chance") that flag the run
  ASSISTED and keep a separate daily board; telegraph rings lie flat and read by shape/motion;
  Burrower crack decals (on the hazard lane for joiners).
- **Integration:** conflicts in 10 files. `Rarity::color` takes the palette, and every palette
  gained a Cursed color (Standard keeps P03's static-magenta, which collapses to ΔE 3.6 against a
  grade for deuteranopes; picked by the same Machado-2009/CIELAB scoring: olive for deut/prot, min
  ΔE 40.7; violet for tritanopes, min ΔE 33.8); the VISION swatches show it. P04's photosensitive
  chain zaps were ported into P03's `fire_volley` (so Second Astronaut's ghost zaps share the
  budget too; an empty chain no longer spends it). `apply_player_hits`: damage = hit × assist ×
  Cracked Helmet's damage taken × armor; on a lethal hit the item resolver goes first and the
  revive token is the LAST link, as both packages documented. Chest/shop/pause take P04's
  fit-to-screen layout with P03's grade colors and graded lines. Both branches had taken
  `PROTOCOL_ID` 0xA570B0_5, so the merged wire is `_6`; HazardEvent keeps P03's variants, then
  P04's `Crack`, appended. Cross-package fixes: the in-run panels' bottom band now follows the
  weapon tray's real height (P03's wrapping item chips put P04's level-up status line on top of
  the second chip row at 150%), the item status line steps aside under panels like the tutorial
  line, the `--assist` probe expects Cracked Helmet's ×2, and `--deathsave` now scripts the whole
  chain (with `--coop2 --assist`: Tether → Widow's Ring → one more chance → down).
- **Verified:** build clean (24 warnings, all pre-existing). Smoke 6/6 PASS plain and with
  `--assist`. Every P03/P04 headless flag passes (ITEMS OK on moon/darkmoon/coop2, DEATHSAVE OK,
  Radio/Shard/Flare fast-boss co-op, ASSIST OK ×4), plus the new combined
  `--coop2 --deathsave --assist` (normal and fast-boss). Windowed: solo 56 s clean, main menu and
  VISION tab (6 swatches) clean; `--items new --assist --give stormcore,deathray --a11y
  deut,outline,flash,photo,ui=125,numbers=crits` ran to results with the ASSISTED RUN line and a
  spent token; level-up at 150% with 15 items sits clear of both chip rows. Real co-op 70 s:
  client streams proxies with `local_sim=0`; a 90 s co-op run with items + assists + outline/photo
  shows item events crossing the wire, both revive tokens spent after the item saves, and the
  joiner's HUD reading WIDOW +30% / TETHER SPENT / ONE MORE CHANCE: USED with the Widow halo.
- **Known gaps:** Boomerang Insurance out of the pools until P06; Warden hook (post-1.0); Sun Shard
  stand-in until P07; joiners don't see teammates' ghost/Anti-Grav volleys, damage numbers or a
  results screen; §13 enemy-outline thickness and clutter merge moved to P24; no playtest of grade
  steps, cursed rates, proc numbers or assist ranges. Seen, pre-existing (not wave 2): the
  results screen always shows LEVEL 1 / GOLD 0 and `counters.best_level` never passes 1, because
  `bank_results` (OnEnter Results) reads the LocalPlayer after `despawn_stage` (OnExit InRun) has
  removed it; some UI strings still use glyphs the font lacks.

## 2026-09-27 — Wave 1: P01 Core rules conformance + P02 Co-op client parity
- **P01:** new `run::scaling` is the one place enemy scaling is worked out (GDD §3 HP/DMG/spawn/
  elite over chain-wide `t`, depth `d`, planet threat `T`, Difficulty `Δ`; spawn rate follows the
  §3 run-arc beats and "breathes" around bosses). Choice economy: 2 free refreshes then
  15·1.5^n Gold (Fortuna always free), Skip pays XP + Gold, 3 Banish charges. Evolution cap 1
  (`evo_cap()` hook for Tome of Ascension). Guaranteed MINIBOSS CACHE after miniboss #1 (free
  pick of 3 items, replicated via `RunSnapMsg.reward_chest`). §10 Silver payout with an itemised
  results breakdown. Fixed never-incremented chest/evolve counters (Chests10 / EvolveWeapon
  quests were uncompletable). Pause screen shows threat + economy.
- **P02:** joiners get parity: per-astronaut Comet Combo (`NetComet`), Mars dust storm on clients
  (`InStorm` hides a peer from ranged enemies), Anubot beam + Beamer aim lines drawn on clients,
  teammates wear their own hero (`NetHero`, hero rides the connect token). Sessions outlive runs
  (`RunOverMsg`, `run_gen`), clean leave/end-session paths with readable reasons, soft client
  reconciliation, and fixes for the HOST CO-OP menu crash and the `--stagenow` co-op insert panic.
- **Integration:** conflicts in `enemies.rs` (imports), `headless.rs` (P01 `balance_probe` + P02
  `tally_xp`; P02's per-link XP-pipeline check kept, it already covers the fast-boss flake P01
  skipped) and `net.rs` (both added `RunSnapMsg` fields). Both packages had bumped `PROTOCOL_ID`
  to `0xA570B0_3` independently, so it is now `0xA570B0_4`. Cross-package fix: windowed
  `--bossnow` (P02) now also winds `total_elapsed`, which P01's scaling reads, so the boss
  arrives with the late-game horde at late-game HP as `--fast-boss`/`--minibossnow` already do.
- **Verified:** build clean (33 warnings, all pre-existing). Smoke matrix 6/6 PASS, plain and with
  `--choices`; every new P01/P02 headless flag passes (RULES OK, CHOICES, miniboss cache on
  moon/darkmoon/coop2, COMETPEER, STORMPEER, PEERHERO, fortuna `--choices` no longer hangs);
  `--fast-boss --coop2` 12/12. Windowed solo 56 s and main menu clean; level-up panel shows
  Refresh/Banish/Skip; solo, co-op host and co-op client pause menus show P01's threat lines
  with P02's session buttons. Real co-op 70 s: client streams proxies with `local_sim=0`;
  `--dev --minibossnow --stagenow` co-op shows the cache on both machines in the same second,
  client rebuilds stage 1 with a matching layout, the wipe ends the run and the session stays
  open; Mars `--bossnow` co-op draws the Anubot beam, aim lines and storm on both sides.
- **Known gaps:** balance not human-playtested (§3 curve is softer in late T1, harder in chained
  worlds; `--balance` probe); Silver income outpaces v0.1 sinks until P05/P21/P26; co-op client
  can't open the miniboss cache (P14); joiners bank nothing (host-only save; no owner yet);
  version mismatch shows only after the ~15 s netcode timeout; several pre-existing UI strings
  still use glyphs missing from the ASCII-only font.

Entries are newest first.
- From Session 2l on, **every commit has its own entry, tagged with its hash**, and dates are git commit dates (US Eastern).
- Sessions 1 to 1m carry their original pre-git dates (2026-07-13). git dates the first commit, 02300e3, to 2026-07-23; see the note in Session 1c. **The commit hashes are authoritative for ordering.**
- The current state of the project lives in PROJECT_STATUS.md. The verified issue list (the H/M/L IDs cited below) lives in docs/KNOWN_ISSUES.md.

## 2026-09-26 — Session 4: two months on — verified catch-up audit, the NEW CREATIVE DIRECTION, the full plan + docs, and publication on GitHub

- **Where it stood:**
  - There had been no commits since 99d012f (2026-07-26 01:23), and the working tree was clean.
  - Whether the planned 2026-07-27 two-PC coworker playtest happened is unknown. No July logs exist on this machine, and the save is fresh.
- **The user's own playtest today (solo, Moon T1, release exe):**
  - Reached **level 25 with 1,525 kills** and died about 5:50 into the stage.
  - The enemy count sat at the **1,200 cap** at about 164-187 fps.
  - Then the user clicked HOST CO-OP; the log ends hosting at CharSelect.
  - The release exe turned out to be stale (see below). None of 99d012f's fixes touch a solo run on a fresh save, so the run's data still stands.
- **Verified catch-up audit.**
  - **Method:**
    - Five subsystem readers (world, horde, economy, netcode, shell) mapped all of src/. **A verifier then re-checked every claim against the code.**
    - Separately: a build and smoke pass, a docs and history digest, and an audit of the co-op docket.
  - **Every reader's bug claim came back confirmed in code.** Several were re-scoped, and the corrections are recorded in docs/KNOWN_ISSUES.md.
  - **Build:** `cargo build` was a no-op, with **0 errors and 35 warnings**. The debug exe matches HEAD.
  - **Smokes:**
    - `--headless 2400`: pass.
    - `--headless --coop2`: pass. It ran the default 1,500 ticks, because the tick count must come directly after `--headless`.
    - `--headless 1200 --fast-boss`: pass, but weakly. The bot died at level 1 with 0 kills; the 0-kills check is skipped for fast-boss.
    - `--headless 1200 --fast-boss --coop2`: **1 of 3 passed.** The root cause is a harness bug, not only non-determinism: the summary at src/headless.rs:317 reads an unfiltered `PlayerState` query and can pick up the peer.
  - **`target/release/astrobonk.exe` is stale.** It was built at 01:19, before HEAD at 01:23, and it lacks the `inter_sum=` string that 99d012f added. Today's playtest ran on it. Rebuild before handing it to anyone.
  - **Three solo save regressions from co-op Stage 1 (35db5ff).** They hit every run played today.
    - **H1 (live):** best_level is stuck at 1. `bank_results` reads the LocalPlayer after `despawn_stage` has removed it, and the Results health line shows `players=0`.
    - **H2 (live):** chests are never counted. The save shows chests=0 although a chest was bought at about 6:58.
    - **H3:** evolutions are never counted.
    - As a result, Overachiever, Cache Money and Ascension can never complete, and the chest price never grows.
  - **Co-op findings, all derived from code:**
    - **H4:** the host latches a peer's jump, slide and interact bits forever.
    - **H5:** the joiner's predicted body is never reconciled with the host's copy.
    - **H6:** a host panel or pause longer than 2 s makes the joiner's horde permanently invisible.
    - **H7:** HOST CO-OP before any run in the process should panic.
    - **H8:** joining while the host is in its menus builds the wrong world.
    - **H9:** no run-end signal reaches a client.
    - **H10:** the Anubot beam and the Beamer aim line are invisible on the joiner.
    - **M1:** the interactable layout RNG can still desync across machines through the Shady Guy stock rolls. This contradicts the docket's "fixed two draws, so the layout is safe".
  - **Playtest signal:**
    - The spawn ramp in code, `(1 + 2.1·t/min)`, is about 15x the GDD's `(1 + 0.14t)`.
    - Overflow is discarded and nothing culls.
    - Bruisers at 5:30 double the mix's mean HP.
    - Pots occupy cap slots.
    - The run reached the cap, and the kill rate collapsed from about 8/s to about 2/s. The code does exactly what it says, so whether this curve is the design is the user's call.
  - **Corrections to the record:**
    - 99d012f's claim that the neutral intent "also stops the interact bit latching" is false, because ORing `false` clears nothing.
    - 17115e9 blamed the `--fast-boss --coop2` flake on non-determinism alone; the harness query is the real cause.
- **NEW CREATIVE DIRECTION, locked by the user.** It is recorded in PROJECT_STATUS.md §2, and nothing in src/ implements it yet:
  - Improve on Megabonk's addictive traits in every way.
  - **The planets are the levels.**
  - **One astronaut hero is trying to get home to his PET TURTLE.** His space suit **visibly upgrades from planet to planet.**
  - **The 12 existing astronauts become 12 SUITS**, keeping their signature weapons and passives.
  - **A roguelite journey:** death sends you back to the crash site, and **suit upgrades and story persist, Hades-style.**
  - **A cartoon-spooky tone**, funny AND frightening, rated E10+.
  - **A toon art style.**
- **Plan and docs, written this session:**
  - `plan/00_MASTER_PLAN.md` is the full-game plan and end goals under the new direction.
  - `plan/08_BUILD_ROADMAP.md` is the ordered roadmap from today's code to the full game.
  - GDD.md is being rebuilt from plan/ into the complete GDD.
  - `docs/TECHNICAL_REFERENCE.md`, `docs/CONTENT_CATALOG_v0.1.md` and `docs/KNOWN_ISSUES.md` capture the code as it stands.
  - README.md is the front door for the public repo.
  - **PROJECT_STATUS.md was rewritten** as the canonical status. It was frozen at co-op Stage 5 (99e768d) and still claimed "NOT yet human-playtested", a client-local horde and no PlayerBuildMsg.
  - **This DEVLOG was backfilled:**
    - it now has entries for 7a69e42 and every commit 35db5ff..99d012f (23 commits);
    - the four stale "UNCOMMITTED" notes now name the commits that landed them;
    - the stale numbers are annotated: the Craterpillar tuning, the fixed-timestep claim, MUSIC_MIX and the line count.
- **Published:** the repository is now public at https://github.com/thesameoldthing88/Astrobonk (`main`, which is 99d012f for the code). It contains all source, Cargo.toml / Cargo.lock and the design docs. `target/` is git-ignored, so the repo holds no exe.
- **Nothing in src/ changed this session, and nothing was rebuilt.** The release exe is still stale.
- **NEXT:**
  - Follow plan/08_BUILD_ROADMAP.md.
  - Until it orders otherwise, the audit recommends **Option A**: fix H1-H3, M19 and M10 plus the headless filter, gate the B and T dev keys, add `#[serde(default)]` to `Counters`, rebuild release and re-run the smokes.
  - Then **Option B**: the co-op pre-fixes H4/H7/H8/H6/M1, then docket items 2-10.
  - The details and the user's open decisions are in PROJECT_STATUS.md §9.

## 2026-07-26 01:23 — Session 3 · docket item 1: two live co-op fixes + a save-independent interactable layout (99d012f)

- **This was the first item of the Director's 10-item co-op docket**, the approved plan for getting ready for a two-PC playtest.
- **Charge shrines were silently dead in co-op.**
  - `charge_shrines` did `q_ps.single()` over every `PlayerState`. With two astronauts that returns `Err(MultipleEntities)`, so the blessing panel was skipped.
  - Meanwhile the shrine still set `done`, counted `shrines_charged`, and played the banner and SFX.
  - Fix: the query is now `With<LocalPlayer>` (src/interact.rs:341). Solo is unchanged.
- **A client re-sent its last input forever while a panel was open.**
  - `gather_local_input` stops during a panel, but `send_local_input` had no phase gate, and the host *assigns* `wish`. A joiner who was holding W when their level-up opened kept sprinting on the host.
  - Fix: the client now sends a neutral intent whenever `RunPhase != Playing` (src/net.rs:763-772).
- **The interactable layout depended on each machine's save.**
  - The cage's `place_dir` draw sat inside `if !save.counters.chimp_freed`, and `place_dir` consumes a variable number of RNG draws.
  - Skipping it shifted every later draw and moved all five charge shrines, so two players with different saves would stand in different rings.
  - Fix: the draw is now unconditional (src/interact.rs:269). The cage itself stays per-machine.
- **Added an interactable-layout checksum (`inter`, `inter_sum`) to `--netlog`**, next to the prop checksum. It reads equal across two instances (inter=20, inter_sum=-75632).
- Smoke paths pass.
- **Later, from the 2026-09-26 audit:**
  - The claim that the neutral intent "also stops the interact bit latching" is **false**. The host ORs the bits (src/net.rs:1011-1013), so a later `false` clears nothing. Jump and slide latch the same way (H4).
  - The layout fix was verified only with **one shared save**, since both instances ran on one PC.
  - `inter_sum` includes the Cage and the host-only Teleporter, so it legitimately differs between opposite `chimp_freed` saves.
  - Shady Guy stock rolls still share the placement RNG and can shift the layout (M1).
  - The release exe was built about 4 minutes **before** this commit and does not contain it.

## 2026-07-26 01:13 — Session 3 · the host shows its LAN address (bdb7cc6)

- **Why:** two PCs on one network cannot use 127.0.0.1. The joiner needs the host's LAN address.
- **What:** clicking HOST CO-OP now writes "HOSTING — tell the other player to join: <ip> (port 5011)".
- **How `local_ip()` works** (src/net.rs:1051): it uses the standard UDP trick. Connecting a datagram socket sends nothing; it only makes the OS pick the interface it would route through. It falls back to loopback when there is no route.
- **Later, from the 2026-09-26 audit (M20):** the note is written in the same click that switches to CharSelect (src/ui/menus.rs:265-270), so it is effectively never seen. `local_ip()` can also pick the wrong interface behind a VPN.

## 2026-07-26 01:02 — Session 3 · session logging for playtests (ca38187)

- **Why:** a tester who double-clicks the exe has no console, so stdout logging gives them nothing to hand back.
- **What:** `src/playlog.rs` writes plain text to `%APPDATA%/astrobonk/logs/session-<unix>.log`. It contains:
  - the version and the exact command line;
  - co-op events: hosting or joining, client state transitions, the assigned PlayerId, peer count, client stage rebuilds;
  - a **health line every 5 s**: role, state, PlayerId, players, enemies, proxies, fps, hp, level, gold, stage, timer and kills;
  - **panics**, through a panic hook.
- **Design choices:**
  - Each line opens the file afresh, so a crash never loses the tail.
  - It deliberately does not use tracing or LogPlugin.
- **Verified:** a joiner's log shows the full arc, from "NET joining" through PlayerId assignment to proxies climbing 16 → 27 → 41.
- **Later, from the 2026-09-26 audit:**
  - The health line lacks the seed, `layout_sum`, `inter_sum`, loss counts, difficulty, items, comet fires, shrine events and the cause of death.
  - `enemies=` includes pots.
  - File names have only one-second resolution.
  - Today's solo playtest log is the only one on disk.

## 2026-07-26 00:54 — Session 3 · the co-op join UI, and the click-through that made one machine host AND join (8194240)

- **Hosting and joining had been CLI-only.** The main menu now has:
  - **HOST CO-OP** and **JOIN CO-OP**;
  - an address entry pre-filled with 127.0.0.1, which accepts digits and dots only (ENTER connects, ESC cancels);
  - a status line, because a failed host on a taken port used to be completely silent.
- **The bug came from the first real (one-PC) playtest.** The logs showed one window both joining and hosting.
  - Cause: a full-screen Bevy overlay does not stop the buttons behind it from receiving `Interaction`. Pressing CONNECT also pressed HOST CO-OP underneath, and `NetRole::Client` was overwritten by `Host`.
  - Fix, in two parts: buttons outside the overlay are ignored while it is open, and HOST/JOIN refuse outright when already networked, on both the button path and the ENTER path.
- **A joiner deliberately does not pick a character or planet.** It waits for the host's seed.
- **Verified:** the roles are mutually exclusive, and the client streams normally (proxies=52, local_sim=0).
- **Later, from the 2026-09-26 audit:**
  - H7: HOST CO-OP before any run in the process should panic.
  - H8: joining while the host is in its menus builds the wrong world.
  - M21: a failed join cannot be retried without a restart.
  - M5: the joiner always plays Buzz.
  - Click-through remains a problem elsewhere: the settings overlay over the main menu can still spend Silver on tomes.

## 2026-07-25 23:47 — Session 3 · Co-op Stage 10: clients follow the host through stage changes (1ce86dc)

- **The problem:** `director::stage_transition` can never run on a client, because its only trigger is the host-only teleporter.
  - So a joiner kept the entire old planet while its HUD described the new one.
  - Its `CurrentPlanet` was never replaced, so every streamed enemy decoded against the wrong radius (Moon 140 m vs Mars 160 m).
- **The fix:**
  - `apply_run_snapshot` compares the incoming `stage` before assigning it and raises `RunSync::pending_stage`.
  - `client_stage_transition` (src/netenemy.rs:775-840) then mirrors only the teardown-and-rebuild half: the StageScoped sweep, reseed, `spawn_stage`, `spawn_interactables`, swapping `CurrentPlanet`, and respawning the local astronaut **carrying its sheet**.
  - The victory and `counters.cleared` writes stay host-only.
- **Ordering is the whole trick.** All client stream systems form one explicit chain with `client_stage_transition` first (src/netenemy.rs:200-214), and it clears the three id→entity maps in the same system.
- **Verified across a live Moon → Mars hop:**
  - host and client both show stage=1, props=259, layout_sum=9066677;
  - the client shows proxies=59 and local_sim=0;
  - the client kept lvl=2, xp=9, hp=66.
- **Harness:** `--stagenow` advances a stage about 20 s in and forces tier 3 at boot. The tier-1 chain is Moon only, so advancing from it hit the victory branch.

## 2026-07-25 18:40 — Session 3 · three breaks-co-op bugs from an adversarial audit of the switch (17115e9)

- **1. A downed client banked a full run to disk on a ~1.6 s loop.**
  - A client holds exactly one `PlayerState`, so `downed_watch`'s `all(dead)` passed the instant the joiner went down.
  - `bank_results` then wrote the host's kills and silver into the joiner's save and ran `check_quests`. `client_follow_host_run` pulled it straight back InRun, and the loop repeated.
  - Fix: `downed_watch`, `death_watch` and `bank_results` are host-only, and `client_follow_host_run` only pulls in from MainMenu or Boot.
- **2. Any trip to Results permanently emptied the client's world.**
  - `NetEnemyIndex`, `NetPickupIndex` and `NetBossIndex` survived the teardown while pointing at dead entities, so `receive_*` refused to respawn those ids ever again.
  - Fix: clear all three on `OnExit(InRun)`, and make despawns tolerate entities that are already gone.
- **3. `gem_merge` ate streamed gems.** It orphaned index entries and left a merged mega-gem that nothing could collect. Fix: `gem_merge` is host-only.
- **Verified live:** local_sim=0, proxies climbing 84 → 91, hp adopted from the host, no panics.
- **Still open at that point:** clients did not follow stage changes. Stage 10 fixed that.
- **Correction, from the 2026-09-26 audit:** this commit blamed the `--fast-boss --coop2` smoke's ~1-in-3 failure on "documented headless non-determinism". The actual root cause is the unfiltered `PlayerState` query at src/headless.rs:317, which can read the peer.

## 2026-07-25 18:22 — Session 3 · Co-op Stage 9: THE SWITCH — clients stop simulating their own world (6367aa8)

- **Until this commit, a joiner ran a full private horde alongside the streamed one.** Every lane it needed now existed, so the client's private simulation was turned off.
- **Measured:**
  - client `local_sim=0` (it simulates no enemies itself);
  - `proxies=55` (everything it draws comes from the host).
- **Gated on `net::is_simulating`** (src/main.rs:185-288): `director_spawn`, `enemy_move`, `enemy_contact`, `burrower_emerge`, the spitter/beamer/lobber attacks, `charge_shrines`, `interact_system`, `pickup_update`, `kill_drops`, `player_upkeep`, `comet_system` and `dust_storm_system`.
  - Why `enemy_move` must be gated: proxies carry a real `Enemy`, so on a client it would steer them with local AI.
- **Deliberately left running on clients:**
  - `craterpillar_update`, which places the streamed worm's segments;
  - `enemy_projectiles`, `telegraphs` and `mortar_shells`, which integrate streamed hazards;
  - `rebuild_hash`, because the client's own weapons still need a spatial index.
- **Added:**
  - `adopt_my_vitals`: the client's hp mirrors the replicated `PlayerVitals`. Verified hp tracked 92 → 81 → 75 → 69 → 58 from damage applied on the host.
  - `animate_net_pickups`: cosmetic bob and spin for streamed gems.
- **Interest management visibly paid off:** `in_interest[p0:95 p1:48]` of mobile=100.
- **Later, from the 2026-09-26 audit:**
  - With the comet and dust storm gated host-side, the joiner has no comet HUD (M11) and never sees the storm (M9).
  - Nothing reconciles the client's own predicted position with the host's copy (H5).

## 2026-07-25 16:39 — Session 3 · Co-op Stage 8: build sync — the host stops simulating a level-1 peer (9b954f1)

- **The problem:** the host spawned peers with `carried: None`, a fresh level-1 sheet built from the HOST's save and character. Card picks happen on the client and never travelled up.
  - Measured before the fix: the host held p1 at "lvl2 dmg1 weps1" indefinitely.
- **The fix: `PlayerBuildMsg`** (src/net.rs:175; Ordered, 2 Hz, ~130 B). It carries the character, level, **derived `Stats`** and (weapon, level) pairs.
  - It is the only client-to-host traffic besides input, and it is unavoidable. Combat uses `thread_rng`, so no lockstep scheme could let the host recompute the peer's numbers.
  - **It sends derived Stats, not items**, because `recompute_stats` folds in the local machine's meta tomes. The host's copy of a peer's `items` is deliberately left stale (commented at src/net.rs:643-646).
- **Three things an adversarial pass caught:**
  - **The character is not cosmetic.** It gates six hero branches the host evaluates every frame: Nova, Gristle, Reticle, Aurora, Ironclad and Yuki.
  - **Max-HP growth must add to current hp.** The client preserves hp as a fraction of max.
  - **Cooldowns are not sent.** Each existing cd is preserved by kind, or a 2 Hz heartbeat would reset them into free bursts.
  - The apply touches only client-owned fields. hp, shield, iframes, powerups and dead stay host-authoritative.
- **Added `--autopick`.** Without it, a bot-driven client stalls on its first level-up panel.
- **Verified:** the host's view of the joiner became "lvl5 dmg1.10 hp104 weps2". In another run the two players held different weapon counts (host 2, joiner 3). All smokes pass.

## 2026-07-25 15:39 — Session 3 · Co-op Stage 7: the pickups lane and the shared XP economy (c5914ca)

- **The problem:** until this commit, the joiner never gained XP and never picked a card.
- **Pickup lane:** an event lane. Only spawn and despawn cross the wire; the idle bob and the fly-to-collector motion are derived locally.
  - `gem_merge` reads as N despawns plus one spawn.
  - The lane is reliable (Unordered), because a lost despawn would leave a ghost gem forever.
- **Grants:**
  - `pickups.rs` emits a local `GrantOut`, and a relay in net.rs turns it into wire messages.
  - **XP is a shared pool**, per GDD co-op canon. It is broadcast, and each machine applies it to its own `PlayerState`, so each player still picks their own cards on their own screen.
  - **Gold, food and powerups go to the collector only** (`SendTargets::Single` via `PeerSlots::client_for`).
- **Avoided the deferred-command trap** again: pickup wire ids are tracked only from entities that actually carry the component.
- **Verified:**
  - The joiner reached level 2, with xp 5 → 8 → 9 driven purely by the host's kills.
  - Grants matched exactly: 6 emitted, 6 received.
- **Regression fixed in the same commit:** headless.rs builds its own App without NetPlugin, so `GrantOut` had to be registered there too. Otherwise every smoke panicked. This is a standing hazard of the duplicated system list.

## 2026-07-25 13:48 — Session 3 · Co-op Stage 6b: the worm gets its body back on clients (70dac72)

- **The Craterpillar had streamed as a lone head.** Its 12 segments now appear on the joiner for **zero extra bytes.**
- **How:**
  - Segments carry no `Enemy` or `Boss` and are not in the spatial hash; they are pure decoration placed from the head's trail.
  - The client attaches a `CraterpillarHead` to the boss proxy and spawns the segments. The existing `craterpillar_update` then animates them with the tuned math from 7a69e42 (whip 0.015 per segment, wave speed 3.9).
  - Segments carry damage 0, since the host resolves contact damage. They self-clean when the head goes.
- **Verified:**
  - worm_segs=12 for the whole fight, with a body spread of 7-11 m (the theoretical maximum is 13.2 m).
  - Bandwidth unchanged at **3.9-4.5 KB/s**.

## 2026-07-25 13:17 — Session 3 · Co-op Stage 6: boss and hazard lanes (4b20500)

- **Boss lane:**
  - Bosses cannot ride the crowd record. `spawn_boss` sets `Enemy.kind = Bruiser` for all four `BossKind`s and picks the mesh from `BossKind`.
  - Bosses are never interest-culled, because the HUD edge marker must point at a boss from the far side of the planet.
  - The lane uses exact f32 positions (`BossSnapMsg`, Unreliable, 20 Hz).
  - The proxy carries `Enemy{hp = streamed fraction, max_hp = 1.0}`, so `update_boss_bar` and `update_edge_markers` work unchanged.
- **Hazard lane:** an **event** lane. Each shot, ring and mortar is fully determined by its spawn conditions plus time.
  - It is reliable (Unordered), because a telegraph is the tell for the attack that kills you.
  - The host emits through `Added<T>`, so no future hazard can bypass it.
  - Client visuals carry damage 0.
- **Correctness fixes:**
  - The boss proxy's attack timers had been set to 0, which would fire every frame; they are now `INFINITY`.
  - `boss_phase_system`, `boss_attacks` and `anubot_beam_system` are host-only.
  - **`apply_hits` and `apply_player_hits` are host-only.** The client had been running its own damage against proxies whose hp is a 0..1 fraction. One local hit "killed" a boss the host still considered alive.
- **Added:** `--bossnow` (it marks the minibosses done), and boss and hazard counters in `--netlog`.
- **Verified live:** a Craterpillar proxy with the correct mesh, `bosses=1` held for the whole fight, and streamed hazards drawn on the client.
- **Not yet done at that point:**
  - the worm segments (done in 6b);
  - the Anubot Verdict Beam overlay;
  - the Beamer aim line, which needs the latched target id.
- **Later, from the 2026-09-26 audit (H10):** the boss record carries `beam_angle` and `beam_state` (src/netenemy.rs:881-882), but the client ignores them (src/netenemy.rs:910-917). The beam and the aim line are still invisible on the joiner.

## 2026-07-25 12:37 — Session 3 · docs: record Stages 4-5 and the enemy-distribution measurement (99e768d)

- Recorded the `--enemydist` finding in PROJECT_STATUS.md: excluding pots, the entire mobile horde sits within 80 m of a player, so there is no far-side horde to cull.
- **This was the last edit to PROJECT_STATUS.md until the 2026-09-26 rewrite.**

## 2026-07-25 12:37 — Session 3 · Co-op Stage 5: replicate the run so both machines build the same world (e2987e9)

- **The problem:** a joiner generated its world from its own `fresh_seed()`. Terrain matched, because it comes from the fixed per-planet seed, but every rock, pot, chest and shrine landed elsewhere.
- **`RunSnapMsg`** (src/net.rs:100-119; Unordered, 4 Hz, ~70 B, about 0.3 KB/s) carries:
  - the seed;
  - the **planet chain**, because it comes from each machine's own menu picks;
  - the clock and the shared counters.
  - It is sent `CLIENTS_ONLY`, never `All`, because `All` loops back into the host's own queue.
- **A client no longer self-starts.** `--autodrop` is ignored with `--join`, and `client_follow_host_run` enters InRun only after the seed lands.
  - The first attempt instead deferred the world build inside InRun. That panicked at once: Bevy 0.18 fails system-param validation on a missing `CurrentPlanet`.
- **`run_clock` is host-only.** A client adopts the clock instead of running a drifting copy.
- **Verified:**
  - HOST and CLIENT both showed seed=1784997367443551800, stage=0, props=196, layout_sum=14562500.
  - The clocks tracked within one snapshot.
- **Later, from the 2026-09-26 audit:**
  - `RunSnapMsg` has no sequence number and omits `greed_stacks`.
  - `push_run_snapshot` has no state gate, so a joiner who connects during the host's menus builds the wrong world (H8).
  - There is still no run-end signal (H9).

## 2026-07-25 12:03 — Session 3 · Co-op Stage 4: stream the horde to clients — the crowd lane (1e7d52f)

- **Why a custom lane:** enemies cannot replicate as entities. The cap is 1,200 per player-scale, up to 3,600 for a party of four. So the crowd rides a custom quantized, interest-managed batch message (`EnemySnapMsg`, defined in src/net.rs:273; the lane that builds and decodes it is the new src/netenemy.rs), while astronauts stay on replicon.
- **The sphere is the compression.**
  - Each record is the enemy's great-circle offset from the **receiving** client's astronaut, in arc metres, stored as two u16s over ±128 m (a 3.9 mm step).
  - An update record is 6 bytes. Decoding uses `sphere::offset_dir`, the exact inverse of the encode.
  - Facing, wobble, stride, hp and speed are derived client-side, not sent.
  - Proxies run the same `animate_crowd`, which was extracted from `enemy_move` in this commit.
- **Measured first, and it corrected the premise.** `--enemydist` showed that, excluding pots, essentially the whole mobile horde sits within 80 m of a player: enemies spawn at 42-58 m and steer inward. So the wins come from per-client locality, from pots never crossing the wire, and from a far-tier round-robin, not from far-side culling.
- **Two bugs found by measurement:**
  - **Duplicate NetIds.** Ids were recorded at insert time, but `commands.insert` is deferred, so an id was freed and handed out twice. 37 enemies were in range and only 8 streamed. Ids are now tracked only from entities that actually carry a NetId.
  - **Record counts were written on chunk 0 only**, so every later chunk was undecodable. Counts are now per chunk, and chunks split on record boundaries.
- **Verified live:**
  - The host streamed 84 of 90 mobile enemies and the client drew 87 proxies, with zero sequence gaps.
  - Bandwidth was **4.6 KB/s**.
- **PROTOCOL_ID was bumped to `0xA570B0_2`. This is the last bump to date** (src/net.rs:36), although Stages 5-8 all changed the wire.
- **At that point the client still ran its own horde alongside the streamed one** (the change was additive). THE SWITCH in Stage 9 removed it.

## 2026-07-25 10:29 — Session 3 · docs: record Stage 3 and the gaps it deliberately leaves (bf1dae0)

- Updated PROJECT_STATUS.md and the NETCODE NOTES in src/net.rs. It named the three known gaps:
  - peers get no level-up panel (closed by Stages 7-8);
  - peers cannot use interactables (**still open**);
  - the client runs its own horde (closed by Stage 9).
- **This was the last edit to the NETCODE NOTES block (src/net.rs:1199-1262).** It has been stale ever since.

## 2026-07-25 10:28 — Session 3 · Co-op Stage 3: make the HOST correct with two players (f0790a1)

- **The problem:** about 30 systems found "the player" with `.single()`. On a 2-player host that returns `Err(MultipleEntities)` and silently early-returns.
- **A classification pass found 89 affected sites.**
  - Presentation (camera, HUD, panels, tutorial, comet) now uses `With<LocalPlayer>`.
  - Per-player simulation (weapon fire, damage, pickups) now iterates.
  - Enemy targeting uses the nearest astronaut by **great-circle arc**, not `Vec3::distance`.
- **The repro came first:** `--headless --coop2`.
  - Before: timer frozen at 600, 0 kills, FAIL.
  - After: level 6, 113 kills, SMOKE OK.
- **Bugs found beyond missing damage:**
  - `run_clock`'s `.single()` sat above the clock tick, which froze the entire run.
  - `burrower_emerge`, `enemy_projectiles` and `telegraphs` leaked entities.
  - The dust-storm dome never spawned on a 2-player host.
  - `boss_phase_system` never reached its phases.
  - **A pre-existing solo bug:** `stage_transition` respawned only `PlayerId(0)` and read its sheet after the StageScoped sweep. This is why the shop rolled at zero luck and Results always showed level 1.
- **Message shapes:**
  - `PlayerHitMsg` gains a required `victim`.
  - `HitMsg` gains `source`.
  - Projectiles, drones, beams and auras gain `owner`.
  - The Beamer and pickups gain a latched `target`.
- **Co-op rules, taken from the GDD:**
  - XP is a shared pool on individual curves (GDD.md:899-900).
  - Gold, food and powerups stay individual (gold: GDD.md:901).
  - The horde scales 1.0 / 1.75 / 2.4 / 3.0 by party size.
  - Shrines charge faster with more players in them.
  - **The run ends only when every astronaut is down.**
- **Verified:** 1p and 2p smokes, both `--fast-boss` paths, and a live two-instance run.
- **Left in a safe state at that point:** no level-up panel for peers, and no interactables for peers (`interact_system` is at Bevy's 16-param cap).

## 2026-07-25 09:23 — Session 3 · docs: bring PROJECT_STATUS.md current with Stages 2a-2e (8d8ed56)

- PROJECT_STATUS.md was 12 days stale and did not mention co-op.
- It now records what was verified working, and states plainly that co-op looked right on the joiner but was **broken on the host**. The measurement: `local_players=2` kills about 30 `.single()` queries.
- It also recorded two traps:
  - the pinned replicon versions;
  - the headless smoke is non-deterministic even with a fixed seed.

## 2026-07-25 09:22 — Session 3 · Co-op Stage 2e: remote player visuals — teammates are drawn and animated (bb1c3bd)

- **New `src/remote.rs`.** Replicated astronauts arrive as bare entities (`PlayerId` + `NetTransform` + `PlayerVitals`). Each one gets the real rig, eased toward the replicated pose and animated by the same `animate_rig` as the local player.
- **THE CENTRAL RULE: a remote astronaut never gets `Player` or `PlayerState`.**
  - Otherwise `player_physics` stomps its transform.
  - It would also make about 30 `.single()` sites silently return `Err(MultipleEntities)`. Two of them fail quieter still: the Anubot beam and Craterpillar contact damage simply stop hurting you.
- **Behaviour-preserving refactors:**
  - `build_astronaut_rig()` split out of `spawn_player`;
  - `animate_rig(RigAnim, RigDrive, …)` split out of `animate_player`;
  - `camera_rig` now filters `With<LocalPlayer>`;
  - seating reconciles against missing bodies, so peers survive a stage change.
- **Identity:**
  - replicon 0.40 has no local-client-id API, and both the client's predicted body and the host's body are `PlayerId(0)`.
  - So the host sends `AssignPlayerId` on an Ordered channel every 500 ms (unauthorized clients drop messages). It is sent Single, never All.
- **Two speed-derivation traps, both silent under-estimates:**
  - integrate with the **local** surface radius, not the nominal one;
  - measure the **chord**, not `angle_between`, because f32 `acos` near 1 quantizes.
  - Derived speed now matches the host's: 8.49 vs 8.50.
- **Verified:**
  - The client builds exactly one rig, with no ghost twin: replicated=2, local_players=1, player_states=1.
  - Measured the next ticket: the host reports `local_players=2` (fixed in Stage 3).
- **Recorded:** the headless smoke is not deterministic even with `--seed`, which was confirmed by diffing two runs.
- **Still open:** remotes use a palette by slot, not their real suit (src/remote.rs:82-85), and they have no slide pose. Each rig also allocates its own meshes and a shadowed SpotLight.

## 2026-07-25 08:54 — Session 3 · Co-op Stage 2d: input routing — the client drives its astronaut on the host (6321938)

- **New `InputIntent`** (src/player.rs:71). It is written either by the keyboard (`gather_local_input`) or by the network (`apply_remote_input`). Movement, physics and combat consume it identically, so the simulation contains no net code.
- **Seating:** the host seats each connected client with a `PlayerId` and an astronaut, and routes that client's `PlayerInputMsg` onto it. Clients send intent every frame and predict locally.
- **Three bugs found while verifying:**
  - **Send ordering.** The send ran after the keyboard gather but not after the bot harness, so it shipped an empty wish. **Rule: anything that writes intent must run `.before(send_local_input)`.**
  - `player_physics` and `animate_player` were still `single_mut()`, so remote bodies never moved.
  - Seating used `Added<ConnectedClient>`, which is lost if a client connects while the host is in a menu. Seating is now state-reconciling.
- **Verified:** a bot-driven client walks a circle, and the host's copy of it traces the same path about one sample late. Solo smoke OK.
- **Added:** `--autodrop`, `--botinput` and `--netlog`.
- **Later, from the 2026-09-26 audit (H4):** `apply_remote_input` ORs the jump, slide and interact bits into the host's copy and never clears them (src/net.rs:1011-1013). After one press, the joiner's host-side body re-jumps or re-slides indefinitely.

## 2026-07-25 08:26 — Session 3 · Co-op Stage 2c: working direct-IP transport (31dd23b)

- **Host and join over UDP through renet's netcode transport**, built from the backend's bundled example rather than guessed APIs.
  - `start_host()` is a **listen server**: the host plays too.
  - Also added: `start_join()`, `disconnect()`, and the CLI flags `--host`, `--join <ip>` and `--port N`.
- **`report_connection`** logs client state transitions and the host's peer count, so a connection is verified rather than assumed.
- **Verified:** two live instances on one machine. The client went Connecting → Connected, and the host reported "peers connected: 1".
- Solo stays the default and opens no sockets.
- **Later:** `disconnect()` is still never called (a dead-code warning). A failed join cannot be retried without a restart (M21).

## 2026-07-25 08:17 — Session 3 · Co-op Stage 2b: replication layer — host-authoritative skeleton (3a1b357)

- **New `src/net.rs`:**
  - `NetRole` (Solo / Host / Client; Solo is today's behaviour with no sockets);
  - a deliberately small replication set: `PlayerId`, `NetTransform` (sphere dir + height + facing) and `PlayerVitals` (hp, level, down);
  - `PlayerInputMsg`, defined as the client-to-host intent channel.
- **A player's build stays local.** Only its visible effects cross the wire.
- Host and Solo push sim state into the replicated components every frame, so the host path is always exercised.
- Remaining work was documented in-file; that became the NETCODE NOTES.

## 2026-07-25 08:09 — Session 3 · Co-op Stage 2a: the netcode dependency de-risked + player identity (a0924d2)

- **Checked crate compatibility before building on it.**
  - bevy_replicon 0.41 pulls in Bevy 0.19, which would put two engines in one binary.
  - 0.40 targets Bevy 0.18 cleanly.
  - **Pinned `bevy_replicon = "0.40.0"`** (Cargo.lock resolves it to 0.40.4). Stage 2b added `bevy_replicon_renet = "0.16.0"` on the same reasoning.
- **Added player identity:**
  - `PlayerId(u8)`, where 0 is local/host and 1 and up are peers;
  - the `LocalPlayer` marker.
  - `spawn_player` now takes an id, a character and `is_local`, and fans extra players out around the drop point.

## 2026-07-25 05:12 — Session 3 · Co-op Stage 1: split RunState into a run-global RunState + a per-player PlayerState (35db5ff)

- **The blocker for co-op:** "there is exactly one player" was baked into 53 call sites across 8 files, and one global `RunState` mixed the clock, stage and boss flags with HP, build, level and gold.
- **After the split:**
  - `RunState` is run-global: timer, stage, chain, boss flags, THE STATIC, shared counters, seed, and aggregated difficulty (the maximum across players).
  - **`PlayerState` is a per-entity component:** hp, stats, weapons, items, level and xp, gold, powerups, and hero-passive timers. This is the GDD's co-op model, where each player owns their own build.
- **Also:**
  - i-frame checks were centralized in `apply_player_hits`;
  - `spawn_interactables` and `spawn_player` take the player's state;
  - two system tuples were split at Bevy's caps.
- **Verified:**
  - 182 compile errors went down to 0;
  - moon and mars-boss smokes are green;
  - a seeded run confirmed that XP, level, gold and item HP still accrue;
  - windowed play OK.
- **Later, from the 2026-09-26 audit: this commit introduced three save-counter regressions that are still live.**
  - **H1:** `bank_results` now reads level and gold from the LocalPlayer's `PlayerState`, which `despawn_stage` has already removed on OnExit(InRun). The save gets best_level=1.
  - **H2:** taking a chest no longer increments `chest_opens` or `chests_opened`.
  - **H3:** an evolution no longer increments `run.evolves`. The increment used to be at run.rs:593 before this commit; `apply_upgrade` now runs on `PlayerState` and never touches `RunState`.
  - Two of these were seen live in the user's save on 2026-09-26: best_level 1 and chests 0.

## 2026-07-25 00:55 — Session 2l: tune the Craterpillar — kill the floppiness (7a69e42)

- **Playtest note:** the worm read as floppy.
  - The root cause was the whip growth from Session 2k: amplitude **increasing** down the body is right for a loose rope and wrong for a muscular worm.
- **New values** (partly reverting 2k's worm numbers):
  - whip 0.06 → **0.015** per segment, so the body holds its shape;
  - lift 0.75 → **0.40**;
  - roll 0.5 → **0.26**;
  - serpentine yaw 0.28 → **0.13**;
  - squash 0.22 → **0.12**;
  - wave speed 4.6 → **3.9**, since a slower wave reads as heavier.
- **Crowd gaits stayed at 2k's exaggerated values**, because those played well.
- These worm values are the ones Stage 6b later reused for the client-side worm body.

## 2026-07-24 — Session 2k: exaggeration pass (the skill's own 1.5x rule, applied)
- Crowd gaits pushed ~2x: waddle 0.13→0.26 (Bruiser 0.20→0.34, heavy rock), inter-footfall
  bob 0.10→0.20, Sprinter hop 0.30→0.55 (a real bound), flier bank 0.10→0.22 + bigger bob,
  chase-lean 0.18→0.30 plus a new fore-aft NOD on the gait, lunge pitch 0.45→0.70 and
  lunge squash 0.12→0.22 (the attack tell now reads across a crowded screen).
- Craterpillar: lift 0.28→0.75 with a whip falloff that GROWS toward the tail, roll
  0.22→0.5, squash 0.10→0.22, and a new quarter-phase-offset YAW so the body serpentines
  side-to-side instead of only bobbing. Reads as a snake now, not a bouncing train.
  **SUPERSEDED about an hour later by 7a69e42 (Session 2l).** The worm read as floppy, so whip
  0.06→0.015/segment, lift 0.75→0.40, roll 0.5→0.26, yaw 0.28→0.13, squash 0.22→0.12,
  wave 4.6→3.9. The crowd-gait and player-gait numbers in this entry still stand.
- Player gait matched so he isn't stiff beside a livelier horde: leg swing 0.55→0.85,
  foot lift 0.09→0.15, arm swing 0.38→0.62, body bob 0.055→0.09, waddle 0.045→0.075.
- Check + fast-boss smoke green.

## 2026-07-24 — Session 2j: the HORDE and BOSSES come alive (masterclass, part 2)
- **Enemies (crowd tier — whole-transform only, so 1200 still batch to one draw call/kind):**
  new `Enemy.stride` advanced by DISTANCE travelled → waddle roll + inter-footfall bob that
  always matches real movement. Per-kind character: Sprinters *bound* (hop arc twice/stride),
  Bruisers rock heavily (0.20 waddle), fliers bank + use stacked sines instead of a gait.
  Lean into the chase; **lunge pitch + squash on a fresh contact hit** (reads as "it just
  swung at you" — an actual gameplay tell). Volume-preserved squash/stretch throughout.
- **Craterpillar:** segments now UNDULATE — a phase-lagged wave travels down the body
  (recipe R6): per-segment lift, roll into the wave, and squash on the down-beat. It ripples
  like a worm instead of sliding like a flat train.
- **Judge Anubot:** hero-tier body tell layered over enemy_move — he REARS UP as the Verdict
  Beam charges (anticipation, scaling with the windup) and lurches forward + shudders while
  it fires. His pose announces the attack, not just the light.
- All 3 smoke variants green (moon worm / mars anubot / normal), windowed render OK.

## 2026-07-24 — Session 2i: PROP COLLISION (bug: player walked through rocks)
- User-reported: props were pure visuals — only the terrain surface was solid, so the
  player walked straight through rocks/boulders/wrecks/beacons/crystals.
- Fix: new `PropCollider { dir, radius, height }` + `PropColliders` resource. `spawn_stage`
  now RETURNS the colliders it placed (rocks >1.1 scale, all boulders, wrecks, beacon
  masts, crystals); inserted as a resource at every call site (main/director/headless).
- `PropColliders::resolve()` does the push-out on the sphere's tangent plane (great-circle
  offset from the prop centre); `player_physics` applies it after the advance step and
  removes ONLY the inward velocity component, so you slide along a rock instead of sticking.
- Height-aware: props you've jumped above don't collide, so you can hop onto/over them.
- Smoke + windowed check green.
- KNOWN GAP (deliberate): enemies still ignore props — the horde flows through rocks. Fine
  for now (1200 enemies × N props is the expensive case; would need the spatial hash), but
  noted for a later pass if it reads badly.

## 2026-07-24 — Session 2h: CODE-ART MASTERCLASS + the astronaut comes alive
- Built a new chadkit skill `code-art-animation` (SKILL.md + recipes.md) — the reference
  Chad asked for: shape-language rules for composed-primitive models, animation-principles
  checklist, math toolkit (easing / springs / framerate-independent smoothing / sine
  stacking / phase waves / quaternion craft incl. our parallel-transport camera lesson /
  2-bone IK / gait / impact), three rig tiers by perf budget, review checklist, and 12
  copy-paste rigs. Mirrored into the plugin cache; memory updated.
  NOTE: chadkit is NOT a git repo — skill is on disk only (offer `git init`).
- **Proved it on ASTROBONK.** Rebuilt the astronaut from one baked static mesh into a
  HERO-TIER JOINT RIG: torso+backpack under a Body joint, helmet+visor under a Head joint,
  and 4 limb joints (arms pivot at shoulders, legs at hips) with meshes authored to hang
  from their pivots. New `Joint { limb, rest, lag }` component.
- New `animate_player` system layering the recipes, always composing from REST:
  R2 walk cycle driven by DISTANCE (stride_len 2.1m, so feet never skate) with anti-phase
  arms; body bob twice/cycle + waddle roll + run lean; R1 breathing idle (fades in as the
  gait fades out) + slow head scan at rest; R5 landing squash scaled by impact speed with
  ease-out-back settle + airborne stretch, volume-preserved; slide tuck; head counter-bob
  (drag layer). Gait amplitude smoothed with 1-exp(-rate·dt).
- Smoke green + windowed render OK.

## 2026-07-24 — Session 2g: ONBOARDING (first-run Mission-Control tutorial)
- New `tutorial.rs`: 6 diegetic radio lines from Mission Control, triggered by what the
  player is doing (move → auto-weapons → gems/level-up → slide → day/night+flashlight →
  miniboss tell). Cyan lower-third line, fade in/out, ~5s each. No modal, no wall of text.
- Fires ONLY on a brand-new player's first non-daily run (save.tutorial_done); veterans
  (any prior run) auto-skip via migrate(); marked done after the first completed run.
- DEV key T replays it (veterans can test). (Still present at 99d012f: src/tutorial.rs:42-45.) Regression smoke green, windowed render OK.
- This closes the last "first 20 minutes" gap — the game now teaches itself for a stranger,
  the prerequisite for a public demo.

## 2026-07-24 — Session 2f: DAILY SEEDED PLANET (cashing the determinism payoff)
- Course-correction (told user): combat-RNG determinism (step 1b) isn't needed for our
  host-authoritative co-op plan or a fair daily; fixed-timestep is co-op-build-time. So the
  smart continuation of the foundations work is its visible payoff — the daily planet.
  (LATER: co-op Stages 1-10 were built with NO fixed timestep. There is still no
  `FixedUpdate` anywhere in src/. Host authority, streamed state and PlayerBuildMsg made it
  unnecessary; see 9b954f1.)
- New: run::today()/daily_seed()/daily_name() (splitmix64 day-seed → "GRIEF-7B" codename).
  Main-menu DAILY button shows today's world + best; picks a hero, then drops onto a fixed
  Moon T1 built from today's SHARED seed (same world + waves for everyone). run.is_daily flag.
- Results screen shows daily score + NEW DAILY BEST; save tracks daily_day/daily_best
  (serde(default) migrates old saves).
- Refactor: collapsed 6 main-menu button queries into one MenuBtn enum query to stay under
  Bevy's 16-system-param cap (adding daily+selected pushed main_menu_input to 18).
- Validated: seeded smokes green, windowed menu renders. First feature built ON the seed
  foundation — proves it end-to-end.
- Committed in a61b927, together with Session 2e's deterministic world seed.

## 2026-07-24 — Session 2e: FOUNDATIONS step 1 — deterministic world seed (path to co-op)
- User chose "the path to co-op". Step 1 of the foundations pass: a seeded, reproducible
  world. New `run::GameRng(StdRng)` resource + `RunState.run_seed` (fresh time-seed per run,
  overridable). Reseeded per stage (run_seed + stage) in enter_run / stage_transition /
  headless_enter.
- World gen is now deterministic BY CONSTRUCTION from the seed: `spawn_stage` (prop scatter),
  `spawn_interactables` (chest/shrine layout + Shady Guy stock; LATER: placement and stock rolls
  sharing one stream is audit issue M1), and `director_spawn` (the
  whole enemy spawn stream: kinds, elite timing) all draw from seeded StdRng instead of
  thread_rng. Terrain was already seed-driven.
- Headless `--seed N` flag added; seeded + normal + Mars smokes green; windowed boot OK.
- This unlocks the DAILY SEEDED PLANET (same world for everyone) as a near-free next feature,
  and is the determinism co-op needs.
- NOT YET deterministic: in-combat rolls (crit/lifesteal/drops) still thread_rng, and dt is
  variable — full run-reproducibility needs step 1b (combat RNG) + step 2 (fixed timestep).
- Committed in a61b927, together with Session 2f's daily planet.

## 2026-07-24 — Session 2d: hero mechanic-passives, batch 2 (roster complete)
- Final three flat heroes now play by mechanic:
  - **Dr. Reticle** — +10% crit + a guaranteed-crit "focus pulse" every ~1.5s (run.reticle_timer
    ticked in upkeep; new run.crit_chance() getter; all 8 combat roll_crit sites routed through it).
  - **Lady Fortuna** — +30% luck + level-up refreshes are ALWAYS FREE (choice_input skips the
    charge for her; button shows "FREE").
  - **Aurora Prime** — +20% size + auras swell +35% while sprinting (run.aura_scale() applied in
    weapon_fire aura branch + aura_follow visual).
- All 12 heroes now have a real signature (6 built + Nova/Gristle/Ironclad + these 3).
- Smoke green for all three. Committed in a697c42 (the prior checkpoint, Sessions 2a-2c, is
  62af260). Since 35db5ff the hero-passive fields and getters (`reticle_timer`, `fast_move`,
  `crit_chance()`, `aura_scale()`) live on the per-player `PlayerState`, not `RunState`.

## 2026-07-24 — Session 2c: hero mechanic-passives (Tier 3 #8, first batch)
- Three flat-stat recruits now play differently, not just with different numbers:
  - **Slipstream Nova** — +15% move, and weapons barely cool down while she's above base
    speed (+1.3 attack speed via a new `run.fast_move` flag set in player_physics). The USP
    hero: keep sprinting to keep firing.
  - **Sgt. Gristle** — +15% dmg, and +40% MORE while below half HP (dynamic in damage_mult).
  - **Old Ironclad** — +90 HP, and armor DOUBLES below 30% HP (new effective_armor_fraction,
    used in apply_player_hits).
- Implemented as conditional layers in the effective-stat getters (attack_speed/damage_mult/
  effective_armor_fraction) rather than static recompute — clean, no per-frame recompute.
- All three smoke green. (Reticle/Fortuna/Aurora still flat for now — next batch.)
- Committed in 62af260, together with Sessions 2a (Quality & Clarity) and 2b (boss phases).

## 2026-07-24 — Session 2b: BOSS PHASES (Tier 2 #7)
- Bosses now escalate on HP thresholds (66% / 33%) via `Boss.phase` + `boss_phase_system`:
  each phase-up ENRAGES (speed ×1.28, damage ×1.22, faster attacks), fires a named banner
  (Craterpillar: BURROW BLOOM → HELMET CHOIR; Anubot: SANDSTORM COURT → FINAL JUDGMENT) +
  roar + shake, and erupts an **encirclement ring of adds** around the player (8→14, elites
  in P3). The fight visibly changes shape as you win.
- Anubot's Verdict Beam reads the phase: faster sweep, shorter telegraph, longer live
  window, shorter rest as he enrages.
- Both fast-boss smokes green, no query conflict (boss_phase_system &mut Enemy+&mut Boss
  disjoint from the read-only beam/other systems). Phase transitions validated in-game
  (bot too weak to threshold a boss).

## 2026-07-24 — Session 2a: QUALITY & CLARITY pass (lead's punch list, tier 1+2)
- **Evolution discovery:** weapon cards now show their evolution + catalyst item
  ("Evolves: MEGA WRENCH (with Protein Paste)" / "(catalyst owned!)"); item cards, chest
  reveals, and Shady Guy stock show "Evo catalyst: <weapons>" (new WeaponKind::catalyst_for
  + run::catalyst_line). The build-chase is finally legible in-game.
- **Off-screen edge markers:** 24-slot pool of colored squares hugging the screen edge,
  pointing at bosses (red), teleporter (green), chests (gold), Shady Guy (purple), charge
  shrines (cyan), the cage (brown). View-space projection w/ behind-camera flip; hidden
  when target is on-screen. On a sphere everything lives below the horizon — now findable.
- **Movement feedback:** slide = whoosh SFX + dust kick + ~9% FOV punch (smoothed);
  successful bunny-hop = "kept it!" chirp + cyan sparkle. New Sfx::Slide/Bhop.
- **Comet juice:** dedicated Sfx::Comet boom-sweep on cash-out (no more borrowed evolve
  sting), rising quarter-charge ticks, and a gold particle tail while the combo is alive.
- **Damage-number merging:** hits within 1.6m fold into one running sum (crit gold wins,
  font grows with the number, life refreshes while feeding). Swarm fights readable.
- Validated: Moon + Mars-boss smokes green, windowed render check alive.

## 2026-07-13 — Session 1m: JUDGE ANUBOT — Mars gets a unique boss
- Mars's stage boss is no longer the generic hulk. **Judge Anubot** = a jackal-headed
  rover-god (tracked chassis, riser neck, elongated jackal head + snout + pointed ears,
  glowing eyes) with a signature mechanic: the **VERDICT BEAM** — a rotating lighthouse
  railbeam. Idle → charge (dim, slow-rotating telegraph) → fire (bright, faster sweep,
  damaging) → idle. Dodge by reading the rotation and using terrain/distance. Runs on top
  of the existing boss slam/burst for a busy, distinct fight.
- New AnubotBeam + AnubotBeamVis components, anubot_beam_system (3 Transform queries made
  disjoint with explicit Without filters — no B0001), unique anubot_mesh + beam mats.
- spawn_boss now branches: worm (Craterpillar) / beam-god (Anubot) / generic hulk.
- Validated: `--headless --planet mars --fast-boss` spawns Anubot + runs the beam, no panic.
- Two worlds now genuinely differ: Moon (worm boss, craters, Earthrise) vs Mars (beam boss,
  dust storm, artillery mix). The "content variety" thesis is proven on a second rock.

## 2026-07-13 — Session 1l: MARS becomes a real world — the migrating dust storm
- Director's call (user-approved): stop polishing the Moon, prove world #2 feels different.
  Committed the whole Moon slice first (e8bd263; git dates it 2026-07-24).
- New `events_world.rs` planetary-event system. First event: Mars **MIGRATING DUST STORM** —
  a storm-cell that wanders the surface on a cycle (arrives ~10s, ~26s active, ~20s gap),
  drifting along a great circle. A translucent dust dome marks it; a screen haze fades in
  while you're inside. **Inside it, ranged enemies can't see you** — Spitters/UFOs/Lobbers
  hold fire and Beamers drop their aim lines. A mobile stealth bubble to ride or flee.
- Wired the storm-blind check into spitter/beamer/lobber attack systems; DustStorm resource
  required, so added it to headless too (+ the system) and a `--planet` smoke flag.
- Dev: Mars unlocked in default + migrate so it's selectable for playtesting. (Still unlocked
  by default at 99d012f, src/save.rs:84. Re-gating needs an explicit removal migration, because
  existing saves persist the unlock.)
- Validated: `--headless --planet mars` shows storm spawned+active, no panic; Moon unregressed.
- NEXT for Mars identity: a unique Anubot boss + maybe dust-devils; then more worlds.

## 2026-07-13 — Session 1k: balance pass v1 (weapon audit + opening pacing)
- Weapon DPS audit (all 16, level-1 single-target): arsenal is HEALTHY — single-target
  hitters (~13-17) trade crowd coverage; aura/chain/spread weapons (~10-12) trade raw DPS.
  No trap picks, no god weapon. Only clear outlier: Sonic Whoopee (low dmg AND low
  single-target while knockback doesn't kill) → damage 10→13 to join the pack.
- Opening pacing: spawn rate (1.5 + 2.1t) → (1.0 + 2.1t) so a level-1 player can learn the
  first ~2 min; mid/late ramp unchanged. Reversible if it now reads too easy early.
- Smoke bonus: runs now show comets=1 (Comet Combo cash-out confirmed end-to-end — the
  detonation screen-clears ~70 enemies). Bot survives ~70s (was ~60s).
- Balance is felt, not spreadsheet'd — this is v1; real tuning needs the player's feedback.

## 2026-07-13 — Session 1j: music → a real song (verse/chorus/beat)
- Feedback: the 8s loop felt like a clip on repeat. Rebuilt as a **32s / 16-bar** piece:
  8-bar VERSE (Am F C G ×2) then 8-bar CHORUS (C G Am F ×2) with a **lead-melody hook**
  (A-minor pentatonic, detuned-saw for thickness) — a proper song that loops every 32s.
- Added a **real beat**: kick (1, 3, +and-of-3), **snare** on 2 & 4, hats, and a crash on
  each 4-bar phrase. Drums now have a baseline (0.5 + 0.5·density) so there's ALWAYS a beat,
  harder as the swarm heats up. Arp goes 8ths→16ths in the chorus.
- New Lead stem (6 total). Adaptive mix + Static detune-flat behavior unchanged.
- Validated: 9s windowed run — synthesizes + plays clean.

## 2026-07-13 — Session 1i: settings menu + aura transparency bugfix
- **Bugfix (user-reported):** aura weapons (Cryo/Cosmonaut's Bell/Static Cling/etc.) drew a
  fully-opaque glowing sphere around the player — blinding you after picking one. Added
  faint see-through `aura_mats` (alpha 0.12, double-sided, dim emissive) used for the aura
  bubble; the projectile/impact mats stay bright.
- **Settings overlay** (`ui/settings.rs`) reachable from the main menu AND the pause menu
  (stepper rows): Master / Music / SFX volume, Mouse Sensitivity, Screen Shake. Persists to
  MetaSave on every change and applies live — sensitivity → camera, shake → shake budget,
  volumes → music/sfx. So you can now tune camera feel yourself (pause → Settings).
- MetaSave gained music_volume/sfx_volume/sensitivity/shake_scale with `#[serde(default)]`
  on the struct so older saves load without wiping progress.
- ESC ordering: settings_panel runs `.after(pause_panel)` + a guard so one ESC closes
  settings without also resuming the run.
- Smoke green; menu renders. Slice remaining: the balance pass.

## 2026-07-13 — Session 1h: adaptive music (zero-asset synthwave)
- New `music.rs` — 5 procedurally-synthesized, phase-locked looping stems (bass/pad/arp/
  drums/static), A-minor synthwave, built in-code like the SFX (no downloaded assets).
- **Adaptive:** each stem's volume is driven live by on-screen enemy density + run phase.
  Arp/drums fade in as the horde tightens; on THE STATIC the melodic stems duck under a
  noise+detuned-drone wash and everything drops to 0.92× speed ("beautiful becoming broken").
  Ducks to 35% under menus/level-up panels. Respects save.volume × MUSIC_MIX(0.55).
  (LATER: MUSIC_MIX is now 0.12, src/music.rs:18, because 100% on the slider was too loud.)
- Wired: bank built at Startup; start/stop on InRun enter/exit; update in Update.
  Bevy 0.18 note: AudioSink.set_volume/set_speed need `&mut AudioSink` in the query.
- Validated via a 10s windowed run (music inits + runs, no panic).
- NEXT: settings menu (music/SFX/sensitivity sliders) then the balance pass to finish the slice.

## 2026-07-13 — Session 1g: THE COMET COMBO (signature scored mechanic)
- Director's call (user-approved): add the game's identity-defining move. New `comet.rs` +
  `Comet` resource. Run with a horde in your wake (enemies within 14m and behind your
  heading) and a charge builds as `Σ(tail · speed · dt)`; fill it before the tail breaks
  (0.7s grace) → **cash out**: AoE detonation (300 + peak·18 dmg in 22m, big knockback),
  bonus Silver = peak, screenshake + hitstop + gold particle burst + "☄ COMET x N!" banner.
- HUD: a warm-amber "☄ xN + charge bar" under the timer that heats to white as it fills,
  then flashes on cash-out.
- Wired into game + headless schedules; reset on run start. Headless `comets=` counter added.
  Smoke green (no panic over 3000 ticks); the flee-happy test bot never sustains a tail long
  enough to fire one — a human easily will (~7s of kiting ~15 enemies). Live-play validation.
- Tuning knobs in config.rs: WAKE_RADIUS, COMET_MIN_TAIL, COMET_CHARGE_GOAL, COMET_RADIUS, COMET_GRACE.

## 2026-07-13 — Session 1f (cont): camera rework — kill the drift/flip/pop
- Playtest: camera felt unsmooth and "clicked into place, not where I aimed." Root causes:
  (1) camera forward was rebuilt each frame from `tangent_frame(p.dir)` + a yaw scalar —
  that basis twists as you move (aim drifts) and hard-flips near the poles (the "click");
  (2) ground-clearance was a hard radial snap applied AFTER the position lerp, tripped
  constantly by the new bumpier terrain.
- Fix: CamRig now stores a **persistent world-space `forward`** vector, parallel-transported
  onto the tangent plane each frame and rotated only by mouse input (no per-frame basis,
  no pole flip). player_input uses the same forward so movement matches the view. Ground
  clamp moved PRE-lerp so clearance eases in instead of popping.

## 2026-07-13 — Session 1f: MOON VERTICAL SLICE begins — the Craterpillar boss
- PM call (user-approved): stop widening, deepen the Moon T1 slice to demo quality.
  Sequence: unique boss → balance pass → foundations (determinism/fixed-step) → music+settings.
- **The Craterpillar** — the Moon stage boss is now an actual segmented worm that laps
  the tiny planet. Head = the damageable Boss (existing HP/hit systems); 12 tapering body
  segments follow the head's distance-based trail (framerate-independent) and deal contact
  damage; body vanishes when the head dies. New armored worm-head + body-segment meshes.
- Fixed a B0001 query-conflict panic (head `&Transform` vs segment `&mut Transform`) with a
  ParamSet + explicit Without filters. Logged in bevy-018-reference.
- **DEV key `B`** summons the current planet's boss on demand (so the Craterpillar is
  testable without surviving 8+ min). REMOVE BEFORE SHIP. (Still present and ungated at
  99d012f: src/enemies.rs:913-936, audit issue M14.)
- Both smoke paths green (fast-boss spawns + runs the worm; normal path unregressed).
- NEXT in the slice: balance pass (spawn curve + 16-weapon DPS parity).

## 2026-07-13 — Session 1e: visual quality pass — detailed models + richer terrain
- **New `meshkit.rs` mesh compositor** — bakes multiple primitives (box/sphere/ellipsoid/
  cylinder/cone/capsule) into ONE mesh with per-vertex color multipliers, so a detailed
  model still renders as a single instanced draw call. Moved the shared `icosphere` here.
- **Enemies** — every kind rebuilt from parts (head/limbs/plates/accents) instead of a
  bald primitive: Shambler gets arms+legs+visor, Bruiser gets shoulder plates + fists,
  UFO gets a dome + underside light ring, Lobber a mortar barrel + legs, etc. Vertex
  colors keep one readable signal color + dark accents. Still 1 mesh/1 material per kind.
- **Astronaut** — full suit mesh (torso, chest panel, shoulders, 2 arms, 2 legs, boots) +
  richer backpack (main + 2 O2 tanks); helmet/visor/tool/flashlight kept separate.
- **Bosses** — imposing generic mesh (plated shoulders, horns, back spikes, fists).
- **Terrain** — planet mesh subdiv 6→7 (4× resolution, crisper mountains/craters); 3 finer
  noise octaves added to the height field (small amplitude, movement-safe).
- **Props** — rocks now 6 angular variants w/ double-noise + non-uniform scale + a darker
  material mix; added big **boulders**, and lore props: crashed-lander **wrecks**
  (half-sunk, some are your dead prints) and radio **beacons** (mast + dish + blinking light).
- Validated: headless SMOKE OK + an 8s windowed run confirms all new meshes render.

## 2026-07-13 — Session 1d: content batch — roster 6→12 heroes, arsenal 10→16 weapons
- **6 new heroes** (all start unlocked for now; quest-gating is a follow-up): Dr. Reticle
  (+20% crit), Slipstream Nova (+20% move), Old Ironclad (+90 HP), Lady Fortuna (+30%
  luck, +2 refreshes), Aurora Prime (+25% size, sig Static Cling), Sgt. Gristle (+25%
  dmg, sig Sonic Whoopee). Added flat-stat Passive variants (CritChance/MoveSpeed/MaxHp/
  Luck/Size) — the GDD's mechanic-bending passives (poison, low-HP rage, no-cooldown-
  while-moving) stay on the backlog as new-system work.
- **6 new weapons + 6 evolutions** mapped onto existing behaviors so they ship today:
  Meatball Comet→Ragù Rain (Rocket), Static Cling→Full Discharge (Aura), Ricochet
  Disc→Omnidisc (Chain), Sonic Whoopee→Brown Note (MeleeArc), Cosmonaut's Bell→Angelus
  (Aura), Yo-Yo of Damocles→Sword-Yo (Orbit). All added to the level-up pool.
- Wired: material map (combat.rs), default unlocks (save.rs), passive→stat (run.rs).
- **Save migration on load** folds newly-default-unlocked heroes/weapons into existing
  saves so returning players get the new content without a wipe.
- Headless `--hero <name>` flag added; smoke-tested aurora/gristle/reticle/nova → all
  SMOKE OK (Reticle's crit build notably out-killed the field).

## 2026-07-13 — Session 1c: the GDD (creativity-to-a-billion pass)
- Authored **GDD.md** — the canonical design bible. Built via a 14-specialist design
  workflow + a creative-director critique pass, then synthesized into one voice.
  Golden thread: **"Everything comes back around."** Subtitle locked.
- Reconciled all canon (Tier = chain length only; Ascension Depth; Rarity Grade; single
  endgame antagonist THE FIRST ONE / superboss THE DEVOURER / Dark Moon boss THE HOLLOW
  COSMONAUT; one death-save-at-a-time rule; Antipode Blink consolidation; Gold/Silver
  only — no "Bonk Bucks"). §15 Canon Ledger holds the reconciled counts + build baseline.
- 8 "make it legendary" upgrades adopted: Comet Combo (scored lap-kill), The Static = your
  real dead runs, NG+ "The Copy," The Gardener archetype, diegetic difficulty, Antipode
  Blink, co-op opposite-pole ultimates, the Daily "GRIEF-7b."
- First git commit of the project made this session. (DATE NOTE: git dates that first commit,
  02300e3, to 2026-07-23, and e8bd263 to 2026-07-24, while Sessions 1-1m are logged as
  2026-07-13. The mismatch is unresolved; the commit hashes are authoritative.)

## 2026-07-13 — Session 1b: first playtest feedback ("looks very good") → terrain + flashlight pass
- **Flashlight**: hand-tool prop + glowing lens on every astronaut, real shadowed
  `SpotLight` (55m, warm white) aimed with facing; global ambient dimmed 140→80 so the
  night side is properly dark and the beam matters.
- **Terrain 2.0**: new `sphere::Terrain` — smooth hills + mask-gated ridged mountain
  chains + craters with raised rims (deterministic per seed). Per-planet `rugged`,
  `craters`, `crater_depth`. Same analytic field still drives mesh + collision + spawns.
- **Bigger worlds**: Moon 115→140m, Mars 130→160m, DarkMoon 90→105m; prop counts scaled,
  chests 5→7, charge shrines 4→5.
- **Flora**: per-world plant archetypes from shared primitives — Moon pale mineral
  spires, Mars rust thorn shrubs, Dark Moon glowing fungus trees.
- Fixed a debug-build integer-overflow panic in the crater-width hash (`wrapping_mul`).
- Smoke re-passed on rugged terrain (bot: 29 kills, lvl 3).
- Playtest #2: mouse-X and A/D were inverted — the sphere tangent frame's positive yaw
  turns LEFT, so mouse-right must subtract yaw; D is `+right` (fwd × up), A is `-right`.
  Handedness now verified against the frame algebra, not vibes.
- Playtest #4 request: enemies that shoot back. Added **Beamer** (long-range sniper:
  tracking aim-line for 1.1s, locks 0.25s before release, fires a 40 m/s railbolt;
  standoff 22m) and **Lobber** (artillery: mortars the player's position with a 1.6s
  full-disc landing telegraph + arcing shell visual; standoff 17m). Gave **UFOs** their
  missing zap (they previously just hovered). Generalized standoff AI: ranged kinds
  approach to preferred range, then circle-strafe / back off. Telegraph gained a
  `ring` flag (boss slam = ring band, mortar = full disc). Mix: Beamers join at 6:00
  elapsed, Lobbers at 9:00. Fast-boss smoke now uses a veteran tome loadout + late-game
  mix so the new attack paths actually run under test.
- Playtest #3: "camera freaks out when enemies get close" — contact hits pinned shake
  trauma at max AND the camera re-aimed from the shaken position, converting positional
  shake into violent rotational jitter. Fix: aim from the unshaken position (rotation is
  now rock-stable), apply shake as a small translation-only offset afterward, guard
  against degenerate look vectors, per-hit trauma 0.25→0.12, slam trauma 0.35→0.22,
  camera terrain clearance 0.6→1.2 for the new mountains.

## 2026-07-13 — Session 1: research deep-dive + full v0.1 build
- Deep research on Megabonk (Vedinad, Unity, Sept 2025, 1M+ sales/2wks): run structure
  (10:00 stages, minibosses at 7:00/2:00, boss → teleporter, Final Swarm at 0:00),
  economy (gold in-run / silver meta), full stat sheet, 21 chars / 29+ weapons /
  77+ items / 23 tomes / ~240 quests, chest & Shady Guy mechanics, movement tech
  (slide/bhop). Digest lives in DESIGN.md Part 1. (The linked devlog's YouTube CC was
  API-blocked from every route; facts sourced from wikis/Wikipedia/guides instead.)
- Designed the tiny-planet twist: analytic sphere terrain (one noise fn = collision +
  mesh + props), horizon-distance spawning, encirclement as core threat.
- Built the whole v0.1 in Bevy 0.18.1, no external assets. ~6.5k lines across 20 modules.
  (That was v0.1. At 99d012f, src/ is 16,042 lines across 40 files.)
- Headless smoke bot (`--headless`, `--fast-boss`) validates the sim: kills, XP,
  level-ups, panel resolution, boss spawn, death. Both variants SMOKE OK.
- Balance nudge post-smoke: spawn curve 2.2+2.4t → 1.5+2.2t /s, shambler dmg 6→5.
- Bevy 0.18 gotchas found (recorded in chadkit bevy-018-reference): cursor options are
  a `CursorOptions` component now (not `Window` fields); B0001 needs `Without<Player>`
  on every mut-Transform enemy query; `Volume::Linear`, runtime `AudioSource { bytes }`
  synth works; `despawn_related::<Children>()`; `BorderColor::all()`.
- NEXT: human playtest (see PROJECT_STATUS.md).
