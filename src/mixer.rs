//! The desk. Everything the game says goes through one of these, sample by sample, on the audio
//! thread: the band, the effects, the two rooms they stand in, and the limiter at the end.
//!
//! One mixer instead of one Bevy sink per sound, because the good parts need everybody in the
//! same place: the stems of a score share a single playhead (so they cannot drift apart, and
//! The Static can drag the whole tape at once), gems have to know what key the band is in, a
//! boss has to be able to lean on the music, and forty things in one frame have to be told to
//! take turns. It knows nothing about Bevy, so `ears.rs` can run it with no window and no
//! sound card and write down exactly what a player would have heard.
//!
//! The game talks to it through a bounded queue of `Cmd`s and never waits for it. On a machine
//! with no audio device nobody ever takes the mixer out of its box, the queue fills up, and
//! further commands fall on the floor: silence, and nothing else.

use crate::bank::bank;
use crate::content::planets::PlanetKind;
use crate::deck::Deck;
use crate::messages::Sfx;
use crate::reels::{reels, ReelId};
use crate::score::{Song, Tune};
use crate::sfx::{self, Hold, Takes};
use crate::synth::*;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

/// Frames mixed at a time: commands are obeyed this often, which is faster than anyone can
/// press a button.
pub const BLOCK: usize = 256;
pub type Bus = [(f32, f32); BLOCK];
pub const SILENCE: Bus = [(0.0, 0.0); BLOCK];

/// Effects that may sound at once. Past this the least important one gives up its place.
const VOICES: usize = 40;

/// The master slider ships at 0.7, and this puts THAT where a game should be: a real run comes
/// to about -24 LUFS and the band alone to 5 below it, with room above for who wants more. (The
/// loop this game was once told off for playing too loudly sat at -20 all by itself.)
const MAKEUP: f32 = 1.41;

/// From this rank up a sound does not stand in the crowd but in front of it: what is about HIM,
/// and what only happens once.
pub const FRONT: u8 = 7;
/// Decibels the crowd steps back while one of those speaks, and how many more for every rank it
/// has above that.
const STEP_BACK: (f32, f32) = (4.0, 1.5);
/// What the crowd may come to before it leans on itself, and what those in front of it may.
const LEAN: [f32; 2] = [0.24, 0.30];
/// A crowd that has been leaning this many decibels for a while is a riot. It settles back by so
/// many more, and is thinned out below so many hertz.
const RIOT: (f32, f32, f32) = (1.3, 4.0, 400.0);
/// A plain blow is one small knock at about this many hertz, and that is also where most tunes
/// live. While there is fighting the band leaves a hollow there, this wide, and hits lie in it
/// like eggs in a box. It costs the band this much of what it had just there: four decibels,
/// which nobody misses in a tune. It costs The Static far more, because that breathes for
/// minutes on end, exactly there, and he has to know all the while if he is hitting anything.
const HOLLOW: (f32, f32) = (800.0, 0.8);
const HOLLOWED: (f32, f32) = (0.37, 0.70);

/// The gems' own keyboard: one clip per semitone from here up.
const GEM_LOW: u8 = 85;
const GEMS: usize = 25;

// ---------------------------------------------------------------------------------------------
// What has been recorded so far
// ---------------------------------------------------------------------------------------------

/// Every short recording in the game, cut to size. (The long ones are `reels`.) It starts empty
/// and fills up in the background; whatever is not in it yet is simply silent, so nobody ever
/// has to wait for it.
pub struct Studio {
    takes: Vec<OnceLock<Takes>>,
    gems: OnceLock<Vec<Clip>>,
    holds: Vec<OnceLock<Clip>>,
    /// Lub, and dub, each as many ways as there are.
    heart: OnceLock<[Vec<Clip>; 2]>,
    songs: Vec<OnceLock<Song>>,
    /// Every key there is a score in: a fanfare is recorded once in each.
    keys: Vec<(f32, bool)>,
    /// Seconds it took to record all of the above, once it is.
    took: OnceLock<f32>,
}

/// One thing to record.
#[derive(Clone, Copy, Debug)]
pub enum Job {
    Effect(Sfx),
    Gems,
    Held(usize),
    Heart,
    Score(Tune),
}

impl Default for Studio {
    fn default() -> Self {
        let mut keys: Vec<(f32, bool)> = Vec::new();
        for t in Self::repertoire() {
            if !keys.contains(&t.key()) {
                keys.push(t.key());
            }
        }
        Studio {
            keys,
            takes: sfx::ALL.iter().map(|_| OnceLock::new()).collect(),
            gems: OnceLock::new(),
            holds: Hold::ALL.iter().map(|_| OnceLock::new()).collect(),
            heart: OnceLock::new(),
            songs: Tune::ALL.iter().map(|_| OnceLock::new()).collect(),
            took: OnceLock::new(),
        }
    }
}

fn place(s: Sfx) -> usize {
    // `sfx::ALL` is the table's own order; the bank is small enough to walk
    sfx::ALL.iter().position(|x| *x == s).unwrap_or(0)
}

impl Studio {
    /// Every score something in the game can put on. One that no world plays yet is not on the
    /// list, and costs nothing until a world does.
    pub fn repertoire() -> Vec<Tune> {
        let mut all = vec![Tune::Title];
        for p in PlanetKind::ALL {
            for t in [Some(crate::music::world_tune(p)), crate::music::boss_tune(p)].into_iter().flatten() {
                if !all.contains(&t) {
                    all.push(t);
                }
            }
        }
        all.extend([Tune::OneFinger, Tune::LastLine]);
        all
    }

    /// Everything the game needs recorded, in the order it will be missed: the music on the
    /// title screen and the click of its buttons first, the far side of the Moon last.
    pub fn schedule() -> Vec<Job> {
        const FIRST: [Sfx; 6] = [Sfx::Click, Sfx::Hover, Sfx::Open, Sfx::Close, Sfx::Tank, Sfx::Teleport];
        let scores: Vec<Job> = Self::repertoire().into_iter().map(Job::Score).collect();
        let mut jobs = vec![scores[0]];
        jobs.extend(FIRST.map(Job::Effect));
        jobs.push(scores[1]);
        jobs.extend([Job::Gems, Job::Heart]);
        jobs.extend(sfx::ALL.iter().filter(|s| !FIRST.contains(s)).map(|s| Job::Effect(*s)));
        jobs.extend((0..Hold::ALL.len()).map(Job::Held));
        jobs.extend(&scores[2..]);
        jobs
    }

    pub fn perform(&self, job: Job) {
        match job {
            Job::Effect(s) => {
                let _ = self.takes[place(s)].set(sfx::record(s, &self.keys));
            }
            Job::Gems => {
                // softer towards the top, where an ear is at its most ticklish
                let at = |i: usize| sfx::row(Sfx::Pickup).db - 0.16 * i as f32;
                let _ = self.gems.set((0..GEMS).map(|i| Clip::new(&sfx::gem(GEM_LOW as f32 + i as f32).loud(at(i)))).collect());
            }
            Job::Held(i) => {
                let _ = self.holds[i].set(Clip::looped(&Hold::ALL[i].record()));
            }
            Job::Heart => {
                let [lub, dub] = sfx::heartbeat();
                let beat = |v: Vec<Take>, at: f32| v.into_iter().map(|t| Clip::new(&t.trim().loud(at))).collect();
                let _ = self.heart.set([beat(lub, -20.0), beat(dub, -23.5)]);
            }
            Job::Score(t) => {
                let _ = self.songs[t as usize].set(t.write());
            }
        }
    }

    /// Work through the schedule on `hands` threads of its own and come back at once. Not
    /// Bevy's async pool: that one also compiles the render pipelines, on a small machine it
    /// is a single thread, and seconds of trombone would leave the world invisible meanwhile.
    pub fn open(self: &Arc<Self>, hands: usize) -> Vec<std::thread::JoinHandle<()>> {
        let (jobs, began) = (Arc::new(Self::schedule()), Instant::now());
        let (next, done) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        (0..hands.max(1))
            .filter_map(|i| {
                let (me, jobs, next, done) = (self.clone(), jobs.clone(), next.clone(), done.clone());
                std::thread::Builder::new()
                    .name(format!("studio {i}"))
                    .spawn(move || {
                        while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                            me.perform(*job);
                            if done.fetch_add(1, Ordering::Relaxed) + 1 == jobs.len() {
                                let _ = me.took.set(began.elapsed().as_secs_f32());
                                bank().put_away();
                            }
                        }
                    })
                    .ok()
            })
            .collect()
    }

    /// Seconds the whole of it took, once the last recording is in.
    pub fn took(&self) -> Option<f32> {
        self.took.get().copied()
    }

    pub fn effect(&self, s: Sfx) -> Option<&Takes> {
        self.takes[place(s)].get()
    }

    pub fn song(&self, t: Tune) -> Option<&Song> {
        self.songs[t as usize].get()
    }

    /// Bytes of recordings held (effects, scores).
    pub fn weight(&self) -> (usize, usize) {
        let sum = |v: &[Clip]| v.iter().map(|c| c.bytes()).sum::<usize>();
        let fx = self.takes.iter().filter_map(|t| t.get()).map(|v| sum(&v.clips)).sum::<usize>()
            + self.gems.get().map_or(0, |v| sum(v))
            + self.heart.get().map_or(0, |v| sum(&v[0]) + sum(&v[1]))
            + self.holds.iter().filter_map(|h| h.get()).map(|c| c.bytes()).sum::<usize>();
        (fx, self.songs.iter().filter_map(|s| s.get()).map(|s| sum(&s.clips)).sum())
    }
}

// ---------------------------------------------------------------------------------------------
// What the game may ask for
// ---------------------------------------------------------------------------------------------

/// How things stand, as far as the band is concerned.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Mood {
    /// 0 with nobody near, 1 with the horde at your throat.
    pub heat: f32,
    /// The stage boss is up.
    pub boss: bool,
    /// 1 once The Static has the tape.
    pub sour: f32,
    /// 1 behind a panel or a pause: the band plays on in the next room.
    pub hush: f32,
    /// 1 where a librarian can hear you (`neighbours::herald`): everything there is is behind a
    /// wall, but for his own breath and his heart.
    pub library: f32,
    /// A heart under everything: beats a minute, and how loud (0 is none).
    pub pulse: f32,
    pub fear: f32,
    /// 1 while the band has put its instruments down, because the sky is doing something
    /// (`events::Event::still`).
    pub still: f32,
}

/// One effect, placed.
#[derive(Clone, Copy, Debug)]
pub struct Cue {
    pub sfx: Sfx,
    /// Decibels on top of its row.
    pub db: f32,
    /// Semitones on top of its own stray.
    pub pitch: f32,
    pub pan: f32,
    /// Seconds from now.
    pub late: f32,
    /// Which family of it: the roar of which boss, the boot on which ground. Of a hurt, whether it
    /// was only a bite.
    pub of: u8,
    /// Which recording, for anybody who minds (only the ears do).
    pub take: Option<u8>,
}

impl Cue {
    pub fn new(sfx: Sfx) -> Self {
        Cue { sfx, db: 0.0, pitch: 0.0, pan: 0.0, late: 0.0, of: 0, take: None }
    }
}

/// Something somebody says.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub reel: ReelId,
    pub db: f32,
    pub pan: f32,
    /// Seconds from now.
    pub late: f32,
    /// Over the radio, and so with the click of somebody picking it up and putting it down.
    pub radio: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Play(Cue),
    /// A gem was picked up. Which note it rings is decided here.
    Gem { pan: f32 },
    /// Keep a held sound at this level (0 lets it go) and speed.
    Hold(Hold, f32, f32),
    /// Put a score on, or take the music off, the old one fading over this many seconds.
    Song(Option<Tune>, f32),
    Mood(Mood),
    /// The tape is grabbed and winds down to nothing over this many seconds.
    TapeStop(f32),
    /// Somebody's shop is open, and he has his own music on.
    Shop(bool),
    /// Say it. Whoever was talking stops.
    Say(Line),
    /// Stop talking.
    Quiet,
    /// The four sliders: master, music, effects, voices.
    Levels([f32; 4]),
}

/// The mood as the band feels it: everything arrives a little late, the way it does for people.
#[derive(Clone, Copy, Default)]
pub struct Felt {
    pub heat: f32,
    pub boss: f32,
    pub sour: f32,
    pub library: f32,
    pub hush: f32,
    pub still: f32,
}

// ---------------------------------------------------------------------------------------------
// The effects
// ---------------------------------------------------------------------------------------------

struct Voice {
    what: What,
    row: sfx::Row,
    pos: f64,
    rate: f64,
    gain: (f32, f32),
    /// Frames until it starts.
    wait: usize,
    /// Fading out because somebody more important needs the place.
    leaving: bool,
    /// Out of somebody's mouth, and so on the slider for that.
    spoken: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    Take(usize, usize),
    Gem(usize),
    Heart(usize, usize),
}

#[derive(Default)]
struct Held {
    pos: f64,
    level: f32,
    want: f32,
    rate: f32,
}

/// The gems' music box.
#[derive(Default)]
struct Gems {
    /// Gems that have been picked up and not rung yet, by where they were.
    queue: VecDeque<f32>,
    /// How far up the ladder this streak has climbed.
    streak: usize,
    last: u64,
    ready: u64,
}

/// Something long that goes round by itself behind everything else: the air of a place, the
/// noise of a crowd, somebody's shop.
#[derive(Default)]
struct Round {
    /// What it is playing, and what it should be playing once that has gone quiet.
    reel: Option<ReelId>,
    next: Option<ReelId>,
    tape: Option<Arc<Clip>>,
    pos: f64,
    level: f32,
}

impl Round {
    /// One block of it into `out`, on its way to `want` with `glide` a block.
    fn play(&mut self, out: &mut Bus, want: f32, glide: f32) {
        let want = if self.next == self.reel { want } else { 0.0 };
        if self.reel != self.next && self.level < 1e-3 {
            (self.reel, self.tape, self.pos, self.level) = (self.next, None, 0.0, 0.0);
        }
        let Some(id) = self.reel else { return };
        if self.tape.is_none() {
            self.tape = reels().ask(id);
        }
        let Some(tape) = &self.tape else { return };
        reels().keep(id);
        let next = self.level + (want - self.level) * glide;
        if next > 1e-4 {
            self.pos = tape.mix(out, self.pos, 1.0, (self.level, self.level), (next, next)) % tape.lap() as f64;
        }
        self.level = next;
    }
}

/// How loud those are: the air, the crowd at its thickest, The Static's own noise, the shop.
const AIR: f32 = -41.0;
const MURMUR: f32 = -38.0;
const DREAD: f32 = -32.0;
const SHOP: f32 = -29.0;
/// And whoever is talking.
const SPEECH: f32 = -20.5;

/// Where a librarian can hear you: decibels off the band, off everything else, and how high up
/// anything comes through that wall (whoever is on the radio gets a little more).
const LIBRARY: (f32, f32, f32, f32) = (5.0, 13.0, 480.0, 1500.0);

/// Somebody saying something.
struct Speaker {
    line: Line,
    tape: Option<Arc<Clip>>,
    /// Frames until the first word.
    wait: usize,
    pos: f64,
    level: f32,
    leaving: bool,
}

/// A streak is forgotten after this long without a gem.
const GEM_REST: f32 = 1.15;
/// More than this many waiting and the rest are not rung: a magnet that empties a whole planet
/// should play a tune, not an alarm that goes on after everyone has left.
const GEM_QUEUE: usize = 12;
/// The rungs of the ladder come no closer together than this, in seconds.
const GEM_GRID: f32 = 0.052;

// ---------------------------------------------------------------------------------------------
// The desk
// ---------------------------------------------------------------------------------------------

pub struct Mixer {
    studio: Arc<Studio>,
    inbox: Receiver<Cmd>,
    now: u64,
    rng: Rand,

    decks: Vec<Deck>,
    wanted: Option<(Option<Tune>, f32)>,
    mood: Mood,
    felt: Felt,
    speed: f64,
    /// Seconds a tape stop takes, while one is under way.
    stopping: Option<f32>,
    wow: f32,
    snag: f32,

    voices: Vec<Voice>,
    /// When each effect was last begun, and how loud.
    last: Vec<(u64, f32)>,
    /// When the suit's alarm last went off.
    alarm: u64,
    gems: Gems,
    held: [Held; Hold::ALL.len()],
    beat: f32,
    /// Which take of each effect was played last, so that nobody hears it twice running.
    lately: Vec<usize>,

    /// The air of every place that has any, and what its crowd sounds like all at once.
    grounds: [(Tune, Option<ReelId>, Option<ReelId>); 7],
    air: Round,
    murmur: Round,
    dread: Round,
    shop: Round,
    shopping: bool,
    /// 1 while the band has been told to be quiet so somebody can sell something.
    away: f32,
    /// Whoever is talking, and whoever they interrupted.
    speakers: [Option<Speaker>; 2],
    /// 1 while somebody is talking: everybody else takes half a step back.
    talk: f32,

    levels: [f32; 4],
    levels_now: [f32; 4],
    duck: f32,
    duck_want: f32,
    duck_hold: f32,
    blow: f32,
    /// Decibels the crowd has stepped back.
    front: f32,
    /// How hard the crowd is pressing, and how hard those in front of it are.
    press: [f32; 2],
    /// How much of a riot it has been lately, 0 to 1, and what thins it.
    riot: f32,
    thin: [Svf; 2],
    lid: [Svf; 2],
    /// The same for everything else, near a librarian: effects, and whoever is talking.
    please: [Svf; 4],
    hollow: [Hollow; 2],
    room: Room,
    hall: Hall,
    hall_is: (f32, f32),
    limiter: Limiter,

    out: Vec<(f32, f32)>,
    read: usize,
}

/// How far to turn down whatever comes to this much: not at all up to `free`, and then six
/// tenths of every decibel over it.
fn lean_on(press: &mut f32, x: (f32, f32), free: f32) -> f32 {
    let hot = x.0.abs().max(x.1.abs());
    *press += (hot - *press) * if hot > *press { 0.006 } else { 0.000_16 };
    if *press > free {
        (free / *press).powf(0.62)
    } else {
        1.0
    }
}

/// What leaves room for the blows.
#[derive(Default)]
struct Hollow([Svf; 2]);

impl Hollow {
    fn run(&mut self, x: &mut (f32, f32), g: f32, much: f32) {
        x.0 -= much * self.0[0].run_g(x.0, g, 1.0 / HOLLOW.1).bp;
        x.1 -= much * self.0[1].run_g(x.1, g, 1.0 / HOLLOW.1).bp;
    }
}

impl Mixer {
    pub fn new(studio: Arc<Studio>, inbox: Receiver<Cmd>) -> Self {
        let always = |name: &str| Round { next: reels().find(name, 0), ..Round::default() };
        Mixer {
            studio,
            inbox,
            // far enough from zero that nothing has "just" been played
            now: (SR * 60.0) as u64,
            rng: Rand::new(0xA57),
            decks: Vec::new(),
            wanted: None,
            mood: Mood::default(),
            felt: Felt::default(),
            speed: 1.0,
            stopping: None,
            wow: 0.0,
            snag: 0.0,
            voices: Vec::with_capacity(VOICES + 8),
            last: vec![(0, 0.0); sfx::ALL.len()],
            alarm: 0,
            gems: Gems::default(),
            held: Default::default(),
            beat: 0.0,
            lately: vec![usize::MAX; sfx::ALL.len()],
            // (a world that has no air of its own yet breathes a neighbour's)
            grounds: [
                (Tune::Title, "title"), (Tune::Moon, "moon"), (Tune::Mars, "mars"), (Tune::DarkMoon, "dark"),
                (Tune::Pebble, "moon"), (Tune::Brrrr9, "mars"), (Tune::Camp, "moon"),
            ]
                .map(|(t, p)| (t, reels().find(&format!("air_{p}"), 0), reels().find(&format!("murmur_{p}"), 0))),
            air: Round::default(),
            murmur: Round::default(),
            dread: always("static"),
            shop: always("shop"),
            shopping: false,
            away: 0.0,
            speakers: [None, None],
            talk: 0.0,
            levels: [0.7, 1.0, 1.0, 1.0],
            levels_now: [0.7, 1.0, 1.0, 1.0],
            duck: 0.0,
            duck_want: 0.0,
            duck_hold: 0.0,
            blow: 0.0,
            front: 0.0,
            press: [0.0; 2],
            riot: 0.0,
            thin: Default::default(),
            lid: Default::default(),
            please: Default::default(),
            hollow: Default::default(),
            room: Room::new(5.5, 0.34, 4800.0, 4.0),
            hall: Hall::new(31.0, 2.6, 4200.0, 24.0),
            hall_is: (2.6, 4200.0),
            limiter: Limiter::new(0.89, 110.0),
            out: vec![(0.0, 0.0); BLOCK],
            read: BLOCK,
        }
    }

    /// The next frame, left and right.
    pub fn frame(&mut self) -> (f32, f32) {
        if self.read == BLOCK {
            let mut out = std::mem::take(&mut self.out);
            self.block(&mut out);
            self.out = out;
            self.read = 0;
        }
        self.read += 1;
        self.out[self.read - 1]
    }

    fn obey(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Play(cue) => self.cue(cue),
            Cmd::Gem { pan } => {
                if self.gems.queue.len() < GEM_QUEUE {
                    self.gems.queue.push_back(pan);
                }
            }
            Cmd::Hold(h, level, rate) => {
                let slot = &mut self.held[Hold::ALL.iter().position(|x| *x == h).unwrap_or(0)];
                slot.want = level.clamp(0.0, 1.0);
                slot.rate = rate.clamp(0.25, 3.0);
            }
            Cmd::Song(tune, fade) => self.wanted = Some((tune, fade)),
            Cmd::Mood(m) => self.mood = m,
            Cmd::TapeStop(secs) => self.stopping = Some(secs.max(0.05)),
            Cmd::Levels(all) => self.levels = all.map(|x| x.clamp(0.0, 1.0)),
            Cmd::Shop(open) => self.shopping = open,
            Cmd::Say(line) => {
                let new = Speaker { line, tape: None, wait: len(line.late), pos: 0.0, level: 1.0, leaving: false };
                self.speakers[1] = self.speakers[0].replace(new).filter(|s| s.pos > 0.0).map(|s| Speaker { leaving: true, ..s });
            }
            Cmd::Quiet => {
                if let Some(s) = &mut self.speakers[0] {
                    s.leaving = true;
                }
            }
        }
    }

    // ---- the band -------------------------------------------------------------------------

    /// Change the record, once the one asked for has been recorded.
    fn change_song(&mut self) {
        let Some((want, fade)) = self.wanted else { return };
        if let Some(t) = want {
            let playing = self.decks.last().filter(|d| d.fade_v >= 0.0).map(|d| d.tune);
            if playing == Some(t) && self.stopping.is_none() {
                self.wanted = None;
                return;
            }
        }
        let next = match want {
            None => None,
            Some(t) => match self.studio.songs[t as usize].get().filter(|s| Deck::ready(s)) {
                Some(song) => Some(Deck::new(t, song)),
                None => return, // still being recorded: keep asking
            },
        };
        self.wanted = None;
        let v = -1.0 / (fade.max(0.01) * SR);
        for d in &mut self.decks {
            d.fade_v = d.fade_v.min(v);
        }
        if self.stopping.take().is_some() {
            // whatever was winding down has wound down
            self.decks.clear();
        }
        if let Some(d) = next {
            // a boss brings music, but not a planet
            if !matches!(d.tune, Tune::Worm | Tune::Judge) {
                let here = self.grounds.iter().find(|g| g.0 == d.tune);
                (self.air.next, self.murmur.next) = here.map_or((None, None), |g| (g.1, g.2));
            }
            self.speed = 1.0;
            self.decks.push(d);
        }
    }

    /// How fast the tape runs. Healthy, it is exactly 1 and every sample goes straight across;
    /// souring, it sags a tone, wavers, and every so often something catches it.
    fn wind(&mut self) -> f64 {
        let dt = BLOCK as f32 / SR;
        if let Some(secs) = self.stopping {
            self.speed = (self.speed - (dt / secs) as f64).max(0.0);
            return self.speed;
        }
        let sour = self.felt.sour;
        if sour < 0.002 {
            if self.speed != 1.0 {
                // come home to a whole sample, gently, so the straight road opens again
                let d = self.decks.last().map_or(0.0, |d| d.at);
                let drift = 1.0 - self.speed;
                if drift.abs() < 0.002 {
                    self.speed = 1.0;
                    let whole = (d + BLOCK as f64).round() - d;
                    return whole / BLOCK as f64;
                }
                self.speed += drift * 0.02;
            }
            return self.speed;
        }
        self.wow += dt;
        if self.snag <= 0.0 && self.rng.unit() < dt * 0.16 * sour {
            self.snag = 0.55;
        }
        self.snag = (self.snag - dt).max(0.0);
        let snag = if self.snag > 0.0 { (self.snag / 0.55 * std::f32::consts::PI).sin().powi(2) } else { 0.0 };
        let w = self.wow * std::f32::consts::TAU;
        let sag = 0.062 + 0.017 * (w * 0.23).sin() + 0.008 * (w * 0.61).sin() + 0.0025 * (w * 5.1).sin() + 0.17 * snag;
        self.speed = 1.0 - (sag * sour) as f64;
        self.speed
    }

    // ---- the effects ----------------------------------------------------------------------

    fn cue(&mut self, c: Cue) {
        if c.sfx == Sfx::Pickup {
            return self.obey(Cmd::Gem { pan: c.pan });
        }
        let i = place(c.sfx);
        let row = sfx::row(c.sfx);
        let start = self.now + len(c.late) as u64;
        // (a thing may be asked for ahead of time, and must not hold up what happens before it;
        // nor may what somebody does on the far side of the world, when this is right here)
        let (then, was) = self.last[i];
        if start.abs_diff(then) < len(row.gap) as u64 && c.db < was + 4.0 {
            return;
        }
        let studio = self.studio.clone();
        let Some(takes) = studio.takes[i].get() else { return };
        // which family: the key the band is in, or whatever kind of thing it is
        let family = if takes.by_key {
            let key = self.decks.last().and_then(|d| studio.songs[d.tune as usize].get()).map(|s| (s.key, s.minor));
            studio.keys.iter().position(|k| Some(*k) == key).unwrap_or(0)
        } else {
            c.of as usize
        };
        let Some(&(from, to)) = takes.families.get(family % takes.families.len().max(1)) else { return };
        if from == to {
            return;
        }
        let since = start.saturating_sub(then);
        self.last[i] = (start, c.db);
        let (mut pitch, mut level) = (c.pitch, c.db);
        // which of them may be heard: `any` from `first` on
        let (mut first, mut any) = (0, to - from);
        if c.take.is_none() && !takes.by_key {
            pitch += self.rng.noise() * row.stray;
            level += self.rng.noise() * 1.2;
        }
        if c.sfx == Sfx::Hurt {
            // The alarm in the suit is for news. In the middle of a beating it holds its tongue,
            // or it would be a car alarm: then there are only the blows, and the wall the band
            // goes behind is a thinner one. A bite is never news, however long it has been.
            let bite = c.of > 0;
            let news = !bite && (since > len(2.0) as u64 || start > self.alarm + len(6.0) as u64);
            if news {
                self.alarm = start;
                self.blow = 1.0;
            } else {
                self.blow = self.blow.max(if bite { 0.35 } else { 0.6 });
                level -= if bite { 3.0 } else { 1.0 };
            }
            let loud = sfx::HURT_NEWS.min(any);
            (first, any) = if news || loud == any { (0, loud) } else { (loud, any - loud) };
        }
        // A boss that strikes every two seconds roars every two seconds, and if the band stepped
        // back for each of them he would never be heard fighting to it. The first one stops the
        // room. After that he has said so: a little quieter, and over the music, not instead of it.
        let mut duck = row.duck;
        if c.sfx == Sfx::BossRoar && since < len(6.0) as u64 {
            level -= 2.5;
            duck *= 0.4;
        }
        let take = c.take.map_or_else(
            || {
                // but not the one we have just heard
                let (was, k) = (self.lately[i].wrapping_sub(first), self.rng.bits() as usize);
                first + if any > 1 && was < any { (was + 1 + k % (any - 1)) % any } else { k % any }
            },
            |t| t as usize % (to - from),
        );
        self.lately[i] = take;
        if duck > 0.0 {
            self.duck_want = self.duck_want.max(duck);
            self.duck_hold = self.duck_hold.max((takes.clips[from + take].said() as f32 / SR).min(3.5) + c.late);
        }
        self.sing(What::Take(i, from + take), row, pitch, db(level), c.pan, len(c.late));
    }

    fn sing(&mut self, what: What, row: sfx::Row, pitch: f32, level: f32, pan: f32, wait: usize) {
        // its own crowd first: the oldest of the same kind makes room for the newest
        let same = |v: &Voice| match (v.what, what) {
            (What::Take(a, _), What::Take(b, _)) => a == b,
            (What::Gem(_), What::Gem(_)) | (What::Heart(..), What::Heart(..)) => true,
            _ => false,
        };
        if self.voices.iter().filter(|v| !v.leaving && same(v)).count() >= row.crowd {
            if let Some(v) = self.voices.iter_mut().filter(|v| !v.leaving && same(v)).max_by(|a, b| a.pos.total_cmp(&b.pos)) {
                v.leaving = true;
            }
        }
        if self.voices.iter().filter(|v| !v.leaving).count() >= VOICES {
            let worst = self.voices.iter_mut().filter(|v| !v.leaving).min_by(|a, b| a.row.rank.cmp(&b.row.rank).then(b.pos.total_cmp(&a.pos)));
            match worst {
                Some(v) if v.row.rank <= row.rank => v.leaving = true,
                _ => return,
            }
        }
        let (l, r) = pan_gains(pan);
        let spoken = matches!(what, What::Take(i, _) if sfx::spoken(sfx::ALL[i]));
        self.voices.push(Voice { what, row, pos: 0.0, rate: (pitch / 12.0).exp2() as f64, gain: (level * l, level * r), wait, leaving: false, spoken });
    }

    /// Ring the next gem if its time has come. The first of a streak rings at once. After that
    /// they fall in with the band, on the finest beat an ear can count, up the world's own
    /// ladder and on into the tune, which keeps its own time: a handful of gems is a scale, a
    /// whole field of them is "bring back, bring back".
    fn ring_gems(&mut self) {
        let Some(&pan) = self.gems.queue.front() else { return };
        if self.gems.ready > self.now {
            return;
        }
        if (self.now - self.gems.last) as f32 > GEM_REST * SR {
            self.gems.streak = 0;
        }
        let studio = self.studio.clone();
        let deck = self.decks.last();
        let song = deck.and_then(|d| studio.songs[d.tune as usize].get());
        const NOBODY_PLAYING: [(u8, u8); 6] = [(88, 1), (91, 1), (93, 1), (96, 1), (98, 1), (100, 1)];
        let (ladder, rungs) = song.map_or((&NOBODY_PLAYING[..], 0), |s| (&s.ladder[..], s.rungs.min(s.ladder.len() - 1)));
        let i = self.gems.streak;
        let i = if i < ladder.len() { i } else { rungs + (i - rungs) % (ladder.len() - rungs) };
        let (note, steps) = ladder[i];
        let mut grid = song.map_or(GEM_GRID * SR, |s| s.beat) as f64;
        while grid * 0.5 >= (GEM_GRID * SR) as f64 {
            grid *= 0.5;
        }
        let wait = if self.gems.streak < 2 { 0.0 } else { deck.map_or(0.0, |d| d.until(grid)) };
        self.gems.queue.pop_front();
        self.gems.streak += 1;
        self.gems.last = self.now;
        // a little short, so the next one is waiting when its beat comes round
        self.gems.ready = self.now + (wait + grid * (steps as f64 - 0.3)) as u64;
        let row = sfx::row(Sfx::Pickup);
        // a long run sits back a little: it is a figure in the music by then
        let level = db(-3.5 * ((self.gems.streak as f32 - 6.0) / 14.0).clamp(0.0, 1.0) + self.rng.noise() * 0.8);
        let k = (note.max(GEM_LOW) - GEM_LOW) as usize;
        let pan = pan * 0.6 + 0.15 * self.rng.noise();
        self.sing(What::Gem(k.min(GEMS - 1)), row, 0.0, level, pan, wait as usize);
    }

    fn beat_heart(&mut self) {
        if self.mood.fear < 0.01 || self.mood.pulse < 1.0 {
            self.beat = 0.0;
            return;
        }
        let was = self.beat;
        self.beat += self.mood.pulse / 60.0 * BLOCK as f32 / SR;
        let level = self.mood.fear;
        let row = sfx::Row { crowd: 4, rank: 10, room: 0.0, hall: 0.03, ..sfx::row(Sfx::Hurt) };
        // the gap between the two halves hardly shortens, however fast it goes
        let second = (0.30 * self.mood.pulse / 60.0).min(0.42);
        if was == 0.0 || self.beat >= 1.0 {
            self.beat = self.beat.fract();
            let v = self.rng.bits() as usize;
            self.sing(What::Heart(0, v), row, 0.0, level, 0.0, 0);
        } else if was < second && self.beat >= second {
            let v = self.rng.bits() as usize;
            self.sing(What::Heart(1, v), row, 0.0, level, 0.0, 0);
        }
    }

    // ---- whoever is talking ---------------------------------------------------------------

    fn speak(&mut self, room: &mut Bus) -> Bus {
        let mut out = SILENCE;
        let dt = BLOCK as f32 / SR;
        let (click, vg) = (len(0.11), self.levels_now[3]);
        let mut talking = false;
        for who in 0..self.speakers.len() {
            let Some(mut s) = self.speakers[who].take() else { continue };
            // (nobody starts before the tape is in, and a line that will not play is not said)
            s.tape = s.tape.or_else(|| reels().ask(s.line.reel));
            let Some(tape) = &s.tape else {
                if !reels().hopeless(s.line.reel) && !s.leaving {
                    self.speakers[who] = Some(s);
                }
                continue;
            };
            reels().keep(s.line.reel);
            if s.pos == 0.0 && s.level == 1.0 && s.line.radio && s.wait <= click {
                // the finger on the button comes first
                s.level = 0.999;
                s.wait = click;
                self.cue(Cue { db: s.line.db, pan: s.line.pan, ..Cue::new(Sfx::RadioOn) });
            }
            talking |= !s.leaving && s.wait <= click;
            if s.wait >= BLOCK {
                s.wait -= BLOCK;
                self.speakers[who] = Some(s);
                continue;
            }
            let k = std::mem::take(&mut s.wait);
            let (l, r) = pan_gains(s.line.pan);
            let g = db(SPEECH - crate::reels::EVEN + s.line.db);
            let (a, b) = (s.level, if s.leaving { (s.level - dt / 0.06).max(0.0) } else { s.level });
            let mut dry = SILENCE;
            s.pos = tape.mix(&mut dry[k..], s.pos, 1.0, (g * l * a, g * r * a), (g * l * b, g * r * b));
            s.level = b;
            // somebody who is standing here is standing in a room
            let near = if s.line.radio { 0.0 } else { 0.10 * vg };
            for (j, x) in dry.iter().enumerate() {
                out[j] = (out[j].0 + x.0, out[j].1 + x.1);
                room[j] = (room[j].0 + near * x.0, room[j].1 + near * x.1);
            }
            if s.pos < tape.frames() as f64 && s.level > 0.0 {
                self.speakers[who] = Some(s);
            } else if s.line.radio && who == 0 {
                self.cue(Cue { db: s.line.db, pan: s.line.pan, late: 0.03, ..Cue::new(Sfx::RadioOff) });
            }
        }
        let over = if talking { 0.05 } else { 0.35 };
        self.talk += (f32::from(u8::from(talking)) - self.talk) * (1.0 - (-dt / over).exp());
        out
    }

    // ---- the desk -------------------------------------------------------------------------

    fn block(&mut self, out: &mut [(f32, f32)]) {
        while let Ok(cmd) = self.inbox.try_recv() {
            self.obey(cmd);
        }
        let dt = BLOCK as f32 / SR;
        let glide = |secs: f32| 1.0 - (-dt / secs).exp();
        self.change_song();
        let m = self.mood;
        self.felt.heat += (m.heat - self.felt.heat) * glide(0.6);
        self.felt.boss += (f32::from(u8::from(m.boss)) - self.felt.boss) * glide(0.35);
        self.felt.sour += (m.sour - self.felt.sour) * glide(1.4);
        self.felt.library += (m.library - self.felt.library) * glide(0.45);
        let quiet = self.felt.library;
        self.felt.hush += (m.hush - self.felt.hush) * glide(0.12);
        self.felt.still += (m.still - self.felt.still) * glide(0.30);

        reels().tick(self.now);
        let studio = self.studio.clone();
        let (mut music, mut hall) = (SILENCE, SILENCE);
        let speed = self.wind();
        if speed > 1e-3 {
            for d in &mut self.decks {
                if let Some(song) = studio.songs[d.tune as usize].get() {
                    d.play(song, speed, &self.felt, &mut self.rng, &mut music, &mut hall);
                }
            }
        }
        self.decks.retain(|d| d.fade > 0.0);
        if let Some(song) = self.decks.last().and_then(|d| studio.songs[d.tune as usize].get()) {
            if self.hall_is != song.hall {
                self.hall_is = song.hall;
                self.hall.tune(song.hall.0, song.hall.1);
            }
        }

        // the crowd, and whoever needs to be heard over it
        let (mut crowd, mut front, mut room) = (SILENCE, SILENCE, SILENCE);
        let (mut fx_hall, mut mouth) = (SILENCE, SILENCE);
        // what he hears of himself, which no wall is in the way of
        let mut inside = SILENCE;
        let vg = self.levels_now[3];
        self.ring_gems();
        self.beat_heart();
        let (mut ahead, stepped) = (0.0f32, db(-self.front));
        self.voices.retain_mut(|v| {
            if v.wait >= BLOCK {
                v.wait -= BLOCK;
                return !v.leaving;
            }
            let clip = match v.what {
                What::Take(i, t) => studio.takes[i].get().and_then(|c| c.clips.get(t)),
                What::Gem(i) => studio.gems.get().and_then(|c| c.get(i)),
                What::Heart(half, v) => studio.heart.get().and_then(|c| c[half].get(v % c[half].len().max(1))),
            };
            let Some(clip) = clip else { return false };
            let k = std::mem::take(&mut v.wait);
            let a = v.gain;
            let b = if v.leaving { (0.0, 0.0) } else { a };
            let mut dry = SILENCE;
            v.pos = clip.mix(&mut dry[k..], v.pos, v.rate, a, b);
            // (for as long as he speaks and not while he fades, and the heart is only felt)
            if v.row.rank >= FRONT {
                if matches!(v.what, What::Heart(..)) {
                    ahead = ahead.max(STEP_BACK.0 * 0.5);
                } else if v.pos < clip.said() as f64 {
                    ahead = ahead.max(STEP_BACK.0 + STEP_BACK.1 * (v.row.rank - FRONT) as f32);
                }
            }
            // (the rooms belong to the effects: nobody who has been told to be quiet may echo, and
            // whoever steps back takes his echoes with him)
            let (bus, echo) = if v.spoken {
                (&mut mouth, vg)
            } else if quiet > 0.01 && matches!(v.what, What::Heart(..)) {
                (&mut inside, 1.0)
            } else if v.row.rank >= FRONT {
                (&mut front, 1.0)
            } else {
                (&mut crowd, stepped)
            };
            let (near, far) = (v.row.room * echo, v.row.hall * echo);
            for (j, x) in dry.iter().enumerate() {
                bus[j].0 += x.0;
                bus[j].1 += x.1;
                room[j].0 += x.0 * near;
                room[j].1 += x.1 * near;
                fx_hall[j].0 += x.0 * far;
                fx_hall[j].1 += x.1 * far;
            }
            !v.leaving && v.pos < clip.frames() as f64
        });
        let mut wind = SILENCE;
        for (i, h) in self.held.iter_mut().enumerate() {
            let Some(clip) = studio.holds[i].get() else { continue };
            let slow = if matches!(Hold::ALL[i], Hold::Radio | Hold::Breath | Hold::Snow | Hold::Meadow) { 1.1 } else { 0.05 };
            let next = h.level + (h.want - h.level) * glide(slow);
            if next < 1e-3 && h.want == 0.0 {
                h.level = 0.0;
                continue;
            }
            // The Static stays for minutes and its recordings are seconds long. Nothing about
            // it may be regular but the heart, so the reception wanders and never comes back
            // to the same place at the same time.
            let hour = (self.now % (SR as u64 * 3600)) as f32 / SR;
            let radio = Hold::ALL[i] == Hold::Radio;
            let adrift = if radio { 0.075 * (hour * 0.137).sin() + 0.055 * (hour * 0.0593 + 1.0).sin() } else { 0.0 };
            let faint = if radio { 0.76 + 0.24 * (hour * 0.211 + 2.0).sin() } else { 1.0 };
            let rate = (h.rate.max(0.25) * (1.0 + adrift)) as f64;
            if quiet > 0.01 && Hold::ALL[i] == Hold::Breath {
                // (his own is on his side of the librarian's wall)
                h.pos = clip.mix(&mut inside, h.pos, rate, (h.level, h.level), (next, next)) % clip.lap() as f64;
                h.level = next;
                continue;
            }
            let (a, b) = (h.level * faint, next * faint);
            let into = if matches!(Hold::ALL[i], Hold::Radio | Hold::Breath | Hold::Snow | Hold::Meadow) { &mut wind } else { &mut crowd };
            h.pos = clip.mix(into, h.pos, rate, (a, a), (b, b)) % clip.lap() as f64;
            h.level = next;
        }
        let scoop = cutoff(HOLLOW.0);
        for (x, y) in wind.iter_mut().zip(&mut crowd) {
            self.hollow[1].run(x, scoop, HOLLOWED.1);
            (y.0, y.1) = (y.0 + x.0, y.1 + x.1);
        }
        // the place itself, and how many of them there are
        let mut around = SILENCE;
        let breath = self.decks.last().map_or(1.0, |d| d.breath);
        // (when the sky does something, the place holds its breath, and so do they)
        let still = self.felt.still;
        self.air.play(&mut around, db(AIR - crate::reels::EVEN) * breath * (1.0 - 0.65 * still), glide(if breath < 0.9 { 0.2 } else { 1.2 }));
        self.murmur.play(&mut around, db(MURMUR - crate::reels::EVEN) * self.felt.heat.powf(1.3) * (1.0 - still), glide(if still > 0.05 { 0.25 } else { 0.8 }));
        // what is on somebody else's radio is not on our tape
        let mut other = SILENCE;
        self.dread.play(&mut other, db(DREAD - crate::reels::EVEN) * self.felt.sour, glide(1.0));
        let shop = f32::from(u8::from(self.shopping));
        self.shop.play(&mut other, db(SHOP - crate::reels::EVEN) * shop, glide(0.25));
        if !self.shopping && self.shop.level < 1e-3 {
            // he always starts it from the top
            self.shop.pos = 0.0;
        }
        let was_away = self.away;
        self.away += (if self.shop.level > 1e-3 { shop } else { 0.0 } - self.away) * glide(0.25);
        let talk0 = self.talk;
        let mut speech = self.speak(&mut room);

        // ducking: down quickly, hold while it speaks, back up without anyone noticing
        self.duck_hold = (self.duck_hold - dt).max(0.0);
        if self.duck_hold == 0.0 {
            self.duck_want = 0.0;
        }
        let (duck0, away0) = (self.duck, db(-60.0 * was_away));
        self.duck += (self.duck_want - self.duck) * glide(if self.duck_want > self.duck { 0.015 } else { 0.55 });
        self.blow = (self.blow - dt / 0.55).max(0.0);
        let front0 = self.front;
        self.front += (ahead - self.front) * glide(if ahead > self.front { 0.02 } else { 0.25 });

        let lv0 = self.levels_now;
        for i in 0..4 {
            self.levels_now[i] += (self.levels[i] - self.levels_now[i]) * glide(0.05);
        }
        // behind a panel, or for a moment after a blow, the band is on the other side of a wall
        let wall = self.felt.hush.max(0.85 * self.blow * self.blow).max(0.36 * self.felt.sour).max(quiet);
        let open = 19_000.0 * (620.0f32 / 19_000.0).powf(wall);
        let g = (std::f32::consts::PI * (open / SR).min(0.45)).tan();
        let shut = wall > 0.003;
        let dip = HOLLOWED.0 * self.felt.heat.sqrt();
        // decibels are worked out at the ends of the block; between them a straight line will do
        let back = db(-7.0 * self.felt.hush - 34.0 * still);
        let (m0, m1) = (lv0[1] * db(-duck0 - 5.0 * talk0), self.levels_now[1] * db(-self.duck - 5.0 * self.talk));
        let (b0, b1) = (back * away0, back * db(-60.0 * self.away));
        // near a librarian the band is lower, and everything else is on the far side of a wall as
        // well. (What is said to him over the radio can still be made out)
        let (b0, b1) = (b0 * db(-LIBRARY.0 * quiet), b1 * db(-LIBRARY.0 * quiet));
        let please = |shut: f32| (std::f32::consts::PI * (19_000.0 * (shut / 19_000.0f32).powf(quiet) / SR).min(0.45)).tan();
        let (shh, mumble) = (please(LIBRARY.2), please(LIBRARY.3));
        let (dim, low) = (db(-LIBRARY.1 * quiet), db(-0.5 * LIBRARY.1 * quiet));
        // The ones that matter push the crowd back a step, not out of the door. A riot has
        // settled back by itself, and is thinner: a hundred small thumps are one enormous one,
        // and it lies exactly where a hurt does, and a heart, and the bass. So it crackles.
        let settled = RIOT.1 * self.riot;
        let (c0, c1) = (db(-front0 - settled - 2.5 * talk0), db(-self.front - settled - 2.5 * self.talk));
        let floor = cutoff(25.0 * (RIOT.2 / 25.0).powf(self.riot));
        let mut lean = 1.0;
        let step = 1.0 / BLOCK as f32;
        for j in 0..BLOCK {
            let t = j as f32 * step;
            let mg = lerp(m0, m1, t);
            let eg = lerp(lv0[2], self.levels_now[2], t);
            let vg = lerp(lv0[3], self.levels_now[3], t);
            let mut mu = music[j];
            if dip > 0.003 {
                self.hollow[0].run(&mut mu, scoop, dip);
            }
            if shut {
                mu.0 = self.lid[0].run_g(mu.0, g, 1.35).lp;
                mu.1 = self.lid[1].run_g(mu.1, g, 1.35).lp;
            }
            // our band behind its wall, and whatever else is on, which is on this side of it
            let bg = lerp(b0, b1, t);
            mu = (mu.0 * bg + other[j].0, mu.1 * bg + other[j].1);
            let (rl, rr) = self.room.run(room[j].0, room[j].1);
            let cg = lerp(c0, c1, t);
            // Too many at once: the crowd leans on itself, all of it evenly, before the limiter
            // has to. Whoever stands in front of it is not part of that. (They were, once, and
            // the bigger the riot, the smaller the one sound in it that was about him.) It is
            // measured before anybody steps back, or a leaning crowd would take most of it back.
            lean = lean_on(&mut self.press[0], (crowd[j].0 + rl, crowd[j].1 + rr), LEAN[0]);
            let own = lean_on(&mut self.press[1], front[j], LEAN[1]);
            let many = (
                self.thin[0].run_g(crowd[j].0 * cg + rl, floor, 1.41).hp * lean + around[j].0 * cg,
                self.thin[1].run_g(crowd[j].1 * cg + rr, floor, 1.41).hp * lean + around[j].1 * cg,
            );
            let mut fx = (many.0 + front[j].0 * own, many.1 + front[j].1 * own);
            if quiet > 0.003 {
                fx = (self.please[0].run_g(fx.0, shh, 1.2).lp * dim, self.please[1].run_g(fx.1, shh, 1.2).lp * dim);
                fx = (fx.0 + inside[j].0, fx.1 + inside[j].1);
                speech[j] = (self.please[2].run_g(speech[j].0, mumble, 1.2).lp * low, self.please[3].run_g(speech[j].1, mumble, 1.2).lp * low);
            }
            let echo = eg * lean.min(own) * dim;
            let send = (hall[j].0 * mg * bg + fx_hall[j].0 * echo, hall[j].1 * mg * bg + fx_hall[j].1 * echo);
            let (hl, hr) = self.hall.run(send.0, send.1);
            let master = MAKEUP * lerp(lv0[0], self.levels_now[0], t);
            let said = ((speech[j].0 + mouth[j].0) * vg, (speech[j].1 + mouth[j].1) * vg);
            let x = ((mu.0 * mg + fx.0 * eg + said.0 + hl) * master, (mu.1 * mg + fx.1 * eg + said.1 + hr) * master);
            out[j] = self.limiter.run(x);
        }
        self.riot += ((-20.0 * lean.log10() / RIOT.0).min(1.0) - self.riot) * glide(0.5);
        self.now += BLOCK as u64;
    }

    /// For the meters in `ears.rs` and the log: how many effects are sounding, how far the
    /// limiter is leaning, and what the band is playing.
    pub fn peek(&self) -> (usize, f32, Option<Tune>) {
        (self.voices.len(), self.limiter.gain(), self.decks.last().map(|d| d.tune))
    }
}
