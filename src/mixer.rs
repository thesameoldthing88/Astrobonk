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

use crate::content::planets::PlanetKind;
use crate::messages::Sfx;
use crate::score::{Song, Tune};
use crate::sfx::{self, Hold};
use crate::synth::*;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

/// Frames mixed at a time: commands are obeyed this often, which is faster than anyone can
/// press a button.
pub const BLOCK: usize = 256;
type Bus = [(f32, f32); BLOCK];
const SILENCE: Bus = [(0.0, 0.0); BLOCK];

/// Effects that may sound at once. Past this the least important one gives up its place.
const VOICES: usize = 40;

/// The master slider ships at 0.7, and this puts THAT where a game should be: a real run comes
/// to about -24 LUFS and the band alone to 5 below it, with room above for who wants more. (The
/// loop this game was once told off for playing too loudly sat at -20 all by itself.)
const MAKEUP: f32 = 1.41;

/// From this rank up a sound does not stand in the crowd but in front of it: what is about HIM,
/// and what only happens once.
const FRONT: u8 = 7;
/// Decibels the crowd steps back while one of those speaks, and how many more for every rank it
/// has above that.
const STEP_BACK: (f32, f32) = (4.0, 1.5);
/// What the crowd may come to before it leans on itself, and what those in front of it may.
const LEAN: [f32; 2] = [0.24, 0.30];
/// A crowd that has been leaning this many decibels for a while is a riot. It settles back by so
/// many more, and is thinned out below so many hertz.
const RIOT: (f32, f32, f32) = (1.3, 4.0, 400.0);

/// The gems' own keyboard: one clip per semitone from here up.
const GEM_LOW: u8 = 86;
const GEMS: usize = 24;

// ---------------------------------------------------------------------------------------------
// What has been recorded so far
// ---------------------------------------------------------------------------------------------

/// Every recording in the game. It starts empty and fills up in the background; whatever is
/// not in it yet is simply silent, so nobody ever has to wait for it.
pub struct Studio {
    takes: Vec<OnceLock<Vec<Clip>>>,
    gems: OnceLock<Vec<Clip>>,
    holds: Vec<OnceLock<Clip>>,
    heart: OnceLock<[Clip; 2]>,
    songs: Vec<OnceLock<Song>>,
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
        Studio {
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
    /// Everything the game needs recorded, in the order it will be missed: the music on the
    /// title screen and the click of its buttons first, the far side of the Moon last. A score
    /// that no world plays yet is not on the list, and costs nothing until one does.
    pub fn schedule() -> Vec<Job> {
        let mut jobs = vec![Job::Score(Tune::Title), Job::Effect(Sfx::Click), Job::Effect(Sfx::Teleport)];
        let worlds: Vec<Job> = PlanetKind::ALL.iter().map(|p| Job::Score(crate::music::world_tune(*p))).collect();
        jobs.push(worlds[0]);
        jobs.extend([Job::Gems, Job::Heart]);
        jobs.extend(sfx::ALL.iter().filter(|s| !matches!(s, Sfx::Click | Sfx::Teleport)).map(|s| Job::Effect(*s)));
        jobs.extend((0..Hold::ALL.len()).map(Job::Held));
        jobs.extend(&worlds[1..]);
        jobs
    }

    pub fn perform(&self, job: Job) {
        match job {
            Job::Effect(s) => {
                let _ = self.takes[place(s)].set((0..sfx::row(s).takes).map(|v| Clip::new(&sfx::record(s, v))).collect());
            }
            Job::Gems => {
                // softer towards the top, where an ear is at its most ticklish
                let at = |i: usize| sfx::row(Sfx::Pickup).db - 0.16 * i as f32;
                let _ = self.gems.set((0..GEMS).map(|i| Clip::new(&sfx::gem(GEM_LOW as f32 + i as f32).loud(at(i)))).collect());
            }
            Job::Held(i) => {
                let _ = self.holds[i].set(Clip::new(&Hold::ALL[i].record()));
            }
            Job::Heart => {
                let beat = |x: Vec<f32>, at: f32| Clip::new(&Take::mono(x).trim().loud(at));
                let _ = self.heart.set([beat(sfx::lub(), -20.0), beat(sfx::dub(), -23.5)]);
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

    pub fn effect(&self, s: Sfx) -> Option<&[Clip]> {
        self.takes[place(s)].get().map(|v| v.as_slice())
    }

    pub fn song(&self, t: Tune) -> Option<&Song> {
        self.songs[t as usize].get()
    }

    /// Bytes of recordings held (effects, scores).
    pub fn weight(&self) -> (usize, usize) {
        let sum = |v: &[Clip]| v.iter().map(|c| c.bytes()).sum::<usize>();
        let fx = self.takes.iter().filter_map(|t| t.get()).map(|v| sum(v)).sum::<usize>()
            + self.gems.get().map_or(0, |v| sum(v))
            + self.heart.get().map_or(0, |v| sum(v))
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
    /// A heart under everything: beats a minute, and how loud (0 is none).
    pub pulse: f32,
    pub fear: f32,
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
    /// Which recording, for anybody who minds (only the ears do).
    pub take: Option<u8>,
}

impl Cue {
    pub fn new(sfx: Sfx) -> Self {
        Cue { sfx, db: 0.0, pitch: 0.0, pan: 0.0, late: 0.0, take: None }
    }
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
    /// The three sliders: master, music, effects.
    Levels(f32, f32, f32),
}

// ---------------------------------------------------------------------------------------------
// The band
// ---------------------------------------------------------------------------------------------

/// A note that is sounding.
struct Ringing {
    clip: u16,
    stem: u8,
    /// Tape time at which it was struck, at which it is let go, and at which it is gone.
    start: f64,
    until: f64,
    gone: f64,
    gain: (f32, f32),
}

/// One score on the machine. All its stems hang off `at`, the one playhead.
struct Deck {
    tune: Tune,
    /// Tape time since the score went on; never wraps, so a note may ring across the loop.
    at: f64,
    /// Which part is playing and the tape time this pass through it began.
    part: usize,
    lap: f64,
    next: usize,
    ringing: Vec<Ringing>,
    gains: Vec<f32>,
    desk: Vec<Bus>,
    fade: f32,
    fade_v: f32,
    fresh: bool,
}

impl Deck {
    fn new(tune: Tune, song: &Song) -> Self {
        Deck {
            tune,
            at: 0.0,
            part: 0,
            lap: 0.0,
            next: 0,
            ringing: Vec::with_capacity(64),
            gains: vec![0.0; song.stems.len()],
            desk: vec![SILENCE; song.stems.len()],
            fade: 1.0,
            fade_v: 0.0,
            fresh: true,
        }
    }

    /// Start whatever begins before tape time `to`, turning the page when a part runs out. A
    /// change of part waits for the next bar line, and everything still ringing rings on over
    /// the join, which is all a seamless loop is.
    fn read(&mut self, song: &Song, to: f64, want: usize, drop: impl Fn(u8, &mut Rand) -> bool, rng: &mut Rand) {
        loop {
            let part = &song.parts[self.part];
            let mut end = self.lap + (part.end - part.start) as f64;
            let mut then = part.next;
            if want != self.part && want < song.parts.len() {
                let bar = song.bar as f64;
                let cut = self.lap + ((self.at - self.lap) / bar).ceil() * bar;
                if cut < end {
                    end = cut;
                }
                then = want;
            }
            while let Some(n) = song.notes.get(self.next) {
                let start = self.lap + (n.at as f64 - part.start as f64);
                if n.at >= part.end || start >= to || start >= end {
                    break;
                }
                self.next += 1;
                if !drop(n.stem, rng) {
                    let (l, r) = pan_gains(n.pan);
                    let clip = &song.clips[n.clip as usize];
                    let over = if clip.is_held() { f64::INFINITY } else { start + clip.frames() as f64 };
                    let until = if n.hold > 0 { start + n.hold as f64 } else { over };
                    let gone = if n.hold > 0 { (until + n.release as f64).min(over) } else { over };
                    self.ringing.push(Ringing { clip: n.clip, stem: n.stem, start, until, gone, gain: (n.gain * l, n.gain * r) });
                }
            }
            if to < end {
                return;
            }
            self.lap = end;
            self.part = then;
            self.next = song.notes.partition_point(|n| n.at < song.parts[then].start);
        }
    }

    fn play(&mut self, song: &Song, speed: f64, mood: &Felt, rng: &mut Rand, music: &mut Bus, hall: &mut Bus) {
        let to = self.at + speed * BLOCK as f64;
        // page one is the world's, two the boss's, three the boss's when The Static is here too
        let want = match (song.has_boss, mood.boss > 0.5) {
            (false, _) => self.part,
            (true, false) => 0,
            (true, true) => (1 + usize::from(mood.sour > 0.5)).min(song.parts.len() - 1),
        };
        // The Static eats notes. Never the drums of the heart: something has to keep walking.
        let hunger = 0.34 * mood.sour;
        self.read(song, to, want, |stem, r| hunger > 0.0 && song.stems[stem as usize].frail && r.unit() < hunger, rng);

        for d in &mut self.desk {
            *d = SILENCE;
        }
        let from = self.at;
        let quiet: Vec<bool> = song.stems.iter().zip(&self.gains).map(|(s, g)| *g < 1e-4 && s.level(mood) < 1e-4).collect();
        self.ringing.retain(|v| {
            let k = if v.start > from { ((v.start - from) / speed).ceil() as usize } else { 0 };
            if k < BLOCK && !quiet[v.stem as usize] {
                let pos = from + k as f64 * speed - v.start;
                // a held note let go falls away as a square, which is near enough a real release
                let left = |t: f64| if t <= v.until { 1.0 } else { ((v.gone - t) / (v.gone - v.until).max(1.0)).clamp(0.0, 1.0) as f32 };
                let (a, b) = (left(from).powi(2), left(to).powi(2));
                let desk = &mut self.desk[v.stem as usize][k..];
                song.clips[v.clip as usize].mix(desk, pos.max(0.0), speed, (v.gain.0 * a, v.gain.1 * a), (v.gain.0 * b, v.gain.1 * b));
            }
            to < v.gone
        });

        let fade0 = self.fade;
        self.fade = (self.fade + self.fade_v * BLOCK as f32).clamp(0.0, 1.0);
        let step = 1.0 / BLOCK as f32;
        let trim = db(song.trim);
        let kick = self.gains.get(song.kick).copied().unwrap_or(0.0);
        let beat = song.beat as f64;
        // what a compressor does when the kick lands: down just ahead of it, back by the offbeat
        const LEAN: f32 = 0.012;
        let early = 1.0 - LEAN * SR / song.beat;
        let pump = |j: usize| {
            let p = (((from - self.lap + j as f64 * speed) / beat).rem_euclid(1.0)) as f32;
            if p > early {
                (p - early) / (1.0 - early)
            } else {
                (1.0 - p / 0.62).max(0.0).powi(2)
            }
        };
        for (i, s) in song.stems.iter().enumerate() {
            let target = s.level(mood);
            // a stem slides in over a beat or so; the first block of a score just is
            let g0 = if self.fresh { target } else { self.gains[i] };
            let g1 = g0 + (target - g0) * if self.fresh { 1.0 } else { 0.012 };
            self.gains[i] = g1;
            if g0 < 1e-4 && g1 < 1e-4 {
                continue;
            }
            let dip = s.pump * kick;
            for (j, x) in self.desk[i].iter().enumerate() {
                let t = j as f32 * step;
                let mut g = lerp(g0, g1, t) * lerp(fade0, self.fade, t) * trim;
                if dip > 0.01 {
                    g *= 1.0 - dip * pump(j);
                }
                music[j].0 += x.0 * g;
                music[j].1 += x.1 * g;
                hall[j].0 += x.0 * g * s.hall;
                hall[j].1 += x.1 * g * s.hall;
            }
        }
        self.fresh = false;
        self.at = to;
    }

    /// Frames until the band next lands on a subdivision of `grid` frames.
    fn until(&self, grid: f64) -> f64 {
        let x = (self.at - self.lap) / grid;
        (x.ceil() - x) * grid
    }
}

/// The mood as the band feels it: everything arrives a little late, the way it does for people.
#[derive(Clone, Copy, Default)]
pub struct Felt {
    pub heat: f32,
    pub boss: f32,
    pub sour: f32,
    hush: f32,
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
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    Take(usize, usize),
    Gem(usize),
    Heart(usize),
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
    last: Vec<u64>,
    /// When the suit's alarm last went off.
    alarm: u64,
    gems: Gems,
    held: [Held; Hold::ALL.len()],
    beat: f32,

    levels: [f32; 3],
    levels_now: [f32; 3],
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

impl Mixer {
    pub fn new(studio: Arc<Studio>, inbox: Receiver<Cmd>) -> Self {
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
            last: vec![0; sfx::ALL.len()],
            alarm: 0,
            gems: Gems::default(),
            held: Default::default(),
            beat: 0.0,
            levels: [0.7, 1.0, 1.0],
            levels_now: [0.7, 1.0, 1.0],
            duck: 0.0,
            duck_want: 0.0,
            duck_hold: 0.0,
            blow: 0.0,
            front: 0.0,
            press: [0.0; 2],
            riot: 0.0,
            thin: Default::default(),
            lid: Default::default(),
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
            Cmd::Levels(master, music, effects) => self.levels = [master, music, effects].map(|x| x.clamp(0.0, 1.0)),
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
            Some(t) => match self.studio.songs[t as usize].get() {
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
        // (a thing may be asked for ahead of time, and must not hold up what happens before it)
        if start.abs_diff(self.last[i]) < len(row.gap) as u64 {
            return;
        }
        let studio = self.studio.clone();
        let Some(takes) = studio.takes[i].get().filter(|t| !t.is_empty()) else { return };
        let since = start.saturating_sub(std::mem::replace(&mut self.last[i], start));
        let song = self.decks.last().and_then(|d| studio.songs[d.tune as usize].get());
        let (key, minor) = song.map_or((0.0, false), |s| (s.key, s.minor));
        let (mut take, mut pitch, mut level) = (self.rng.bits() as usize % takes.len(), c.pitch, c.db);
        if row.tuned {
            pitch += key;
            if sfx::two_moods(c.sfx) {
                take = usize::from(minor).min(takes.len() - 1);
            }
        } else if c.take.is_none() {
            pitch += self.rng.noise() * row.stray;
            level += self.rng.noise() * 1.2;
        }
        if let Some(t) = c.take {
            take = t as usize % takes.len();
        }
        if row.duck > 0.0 {
            self.duck_want = self.duck_want.max(row.duck);
            self.duck_hold = self.duck_hold.max((takes[take].said() as f32 / SR).min(3.5) + c.late);
        }
        if c.sfx == Sfx::Hurt {
            // The alarm in the suit is for news. In the middle of a beating it holds its tongue,
            // or it would be a car alarm: then there are only the blows, and the wall the band
            // goes behind is a thinner one.
            let news = since > len(2.0) as u64 || start > self.alarm + len(6.0) as u64;
            if news {
                self.alarm = start;
                self.blow = 1.0;
            } else {
                self.blow = self.blow.max(0.6);
                level -= 3.0;
            }
            if c.take.is_none() {
                take = take % sfx::HURT_NEWS + if news { 0 } else { sfx::HURT_NEWS };
            }
        }
        self.sing(What::Take(i, take), row, pitch, db(level), c.pan, len(c.late));
    }

    fn sing(&mut self, what: What, row: sfx::Row, pitch: f32, level: f32, pan: f32, wait: usize) {
        // its own crowd first: the oldest of the same kind makes room for the newest
        let same = |v: &Voice| match (v.what, what) {
            (What::Take(a, _), What::Take(b, _)) => a == b,
            (What::Gem(_), What::Gem(_)) | (What::Heart(_), What::Heart(_)) => true,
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
        self.voices.push(Voice { what, row, pos: 0.0, rate: (pitch / 12.0).exp2() as f64, gain: (level * l, level * r), wait, leaving: false });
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
            self.sing(What::Heart(0), row, 0.0, level, 0.0, 0);
        } else if was < second && self.beat >= second {
            self.sing(What::Heart(1), row, 0.0, level, 0.0, 0);
        }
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
        self.felt.hush += (m.hush - self.felt.hush) * glide(0.12);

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
        let mut fx_hall = SILENCE;
        self.ring_gems();
        self.beat_heart();
        let (mut ahead, stepped) = (0.0f32, db(-self.front));
        self.voices.retain_mut(|v| {
            if v.wait >= BLOCK {
                v.wait -= BLOCK;
                return !v.leaving;
            }
            let clip = match v.what {
                What::Take(i, t) => studio.takes[i].get().and_then(|c| c.get(t)),
                What::Gem(i) => studio.gems.get().and_then(|c| c.get(i)),
                What::Heart(i) => studio.heart.get().and_then(|c| c.get(i)),
            };
            let Some(clip) = clip else { return false };
            let k = std::mem::take(&mut v.wait);
            let a = v.gain;
            let b = if v.leaving { (0.0, 0.0) } else { a };
            let mut dry = SILENCE;
            v.pos = clip.mix(&mut dry[k..], v.pos, v.rate, a, b);
            // (whoever steps back takes his echoes with him)
            let (bus, echo) = if v.row.rank >= FRONT {
                // (for as long as he speaks and not while he fades, and the heart is only felt)
                if matches!(v.what, What::Heart(..)) {
                    ahead = ahead.max(STEP_BACK.0 * 0.5);
                } else if v.pos < clip.said() as f64 {
                    ahead = ahead.max(STEP_BACK.0 + STEP_BACK.1 * (v.row.rank - FRONT) as f32);
                }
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
        for (i, h) in self.held.iter_mut().enumerate() {
            let Some(clip) = studio.holds[i].get() else { continue };
            let slow = if matches!(Hold::ALL[i], Hold::Radio | Hold::Breath) { 1.1 } else { 0.05 };
            let next = h.level + (h.want - h.level) * glide(slow);
            if next < 1e-3 && h.want == 0.0 {
                h.level = 0.0;
                continue;
            }
            let (mut j, n) = (0, clip.frames() as f64);
            // The Static stays for minutes and its recordings are seconds long. Nothing about
            // it may be regular but the heart, so the reception wanders and never comes back
            // to the same place at the same time.
            let hour = (self.now % (SR as u64 * 3600)) as f32 / SR;
            let adrift = if Hold::ALL[i] == Hold::Radio { 0.075 * (hour * 0.137).sin() + 0.055 * (hour * 0.0593 + 1.0).sin() } else { 0.0 };
            let faint = if Hold::ALL[i] == Hold::Radio { 0.76 + 0.24 * (hour * 0.211 + 2.0).sin() } else { 1.0 };
            let rate = (h.rate.max(0.25) * (1.0 + adrift)) as f64;
            let level = |j: usize| lerp(h.level, next, j as f32 / BLOCK as f32) * faint;
            while j < BLOCK {
                // walk up to the seam, then start again from the top
                let left = ((n - h.pos) / rate).ceil().max(1.0) as usize;
                let k = left.min(BLOCK - j);
                let (a, b) = (level(j), level(j + k));
                h.pos = clip.mix(&mut crowd[j..j + k], h.pos, rate, (a, a), (b, b));
                if h.pos >= n {
                    h.pos -= n;
                }
                j += k;
            }
            h.level = next;
        }

        // ducking: down quickly, hold while it speaks, back up without anyone noticing
        self.duck_hold = (self.duck_hold - dt).max(0.0);
        if self.duck_hold == 0.0 {
            self.duck_want = 0.0;
        }
        let duck0 = self.duck;
        self.duck += (self.duck_want - self.duck) * glide(if self.duck_want > self.duck { 0.015 } else { 0.55 });
        self.blow = (self.blow - dt / 0.55).max(0.0);
        let front0 = self.front;
        self.front += (ahead - self.front) * glide(if ahead > self.front { 0.02 } else { 0.25 });

        let lv0 = self.levels_now;
        for i in 0..3 {
            self.levels_now[i] += (self.levels[i] - self.levels_now[i]) * glide(0.05);
        }
        // behind a panel, or for a moment after a blow, the band is on the other side of a wall
        let wall = self.felt.hush.max(0.85 * self.blow * self.blow).max(0.36 * self.felt.sour);
        let open = 19_000.0 * (620.0f32 / 19_000.0).powf(wall);
        let g = (std::f32::consts::PI * (open / SR).min(0.45)).tan();
        let shut = wall > 0.003;
        // decibels are worked out at the ends of the block; between them a straight line will do
        let back = db(-7.0 * self.felt.hush);
        let (m0, m1) = (lv0[1] * db(-duck0) * back, self.levels_now[1] * db(-self.duck) * back);
        // The ones that matter push the crowd back a step, not out of the door. A riot has
        // settled back by itself, and is thinner: a hundred small thumps are one enormous one,
        // and it lies exactly where a hurt does, and a heart, and the bass. So it crackles.
        let settled = RIOT.1 * self.riot;
        let (c0, c1) = (db(-front0 - settled), db(-self.front - settled));
        let floor = cutoff(25.0 * (RIOT.2 / 25.0).powf(self.riot));
        let mut lean = 1.0;
        let step = 1.0 / BLOCK as f32;
        for j in 0..BLOCK {
            let t = j as f32 * step;
            let mg = lerp(m0, m1, t);
            let eg = lerp(lv0[2], self.levels_now[2], t);
            let mut mu = music[j];
            if shut {
                mu.0 = self.lid[0].run_g(mu.0, g, 1.35).lp;
                mu.1 = self.lid[1].run_g(mu.1, g, 1.35).lp;
            }
            let (rl, rr) = self.room.run(room[j].0, room[j].1);
            let cg = lerp(c0, c1, t);
            // Too many at once: the crowd leans on itself, all of it evenly, before the limiter
            // has to. Whoever stands in front of it is not part of that. (They were, once, and
            // the bigger the riot, the smaller the one sound in it that was about him.) It is
            // measured before anybody steps back, or a leaning crowd would take most of it back.
            lean = lean_on(&mut self.press[0], (crowd[j].0 + rl, crowd[j].1 + rr), LEAN[0]);
            let own = lean_on(&mut self.press[1], front[j], LEAN[1]);
            let many = (
                self.thin[0].run_g(crowd[j].0 * cg + rl, floor, 1.41).hp * lean,
                self.thin[1].run_g(crowd[j].1 * cg + rr, floor, 1.41).hp * lean,
            );
            let fx = (many.0 + front[j].0 * own, many.1 + front[j].1 * own);
            let echo = eg * lean.min(own);
            let send = (hall[j].0 * mg + fx_hall[j].0 * echo, hall[j].1 * mg + fx_hall[j].1 * echo);
            let (hl, hr) = self.hall.run(send.0, send.1);
            let master = MAKEUP * lerp(lv0[0], self.levels_now[0], t);
            let x = ((mu.0 * mg + fx.0 * eg + hl) * master, (mu.1 * mg + fx.1 * eg + hr) * master);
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
