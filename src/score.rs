//! The scores. One old tune, "My Bonnie Lies over the Ocean", because the turtle is called Bonk
//! and he is a very long way over an ocean. Every world plays it in a different costume, the
//! gems ring its notes as they are picked up, and nobody ever hears the end of it: wherever it
//! is sung it stops one note short ("...oh bring back my Bonkie to"), and the missing note is
//! left as a hole. Only `Tune::Home` has the last C in it.
//!
//! A score is a sheet of notes over a handful of short recordings (`band.rs` plays them), in
//! STEMS: heart, pad, bass, drums, and so on. The mixer runs all of them off one playhead and
//! only ever moves their levels: what plays with nobody about, what joins as the horde
//! thickens, what the boss brings, and what is left once The Static has the tape. A chord that
//! comes round eight times is one recording and eight notes, so a minute of music costs a few
//! megabytes and a tail can ring straight across the loop.
//!
//! A new world is a new `Tune`, a function here (or in `road.rs`, where the worlds of the road
//! have theirs), and a row in `music::world_tune`.

use crate::band::*;
use crate::bank::{self, bank};
use crate::mixer::Felt;
use crate::reels::{reels, ReelId};
use crate::sfx::{bell, bonk, brass, choir, dub, lub};
use crate::synth::*;
use std::collections::HashMap;

mod road;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tune {
    /// The menus: a music box in a big dark room.
    Title,
    Moon,
    Mars,
    DarkMoon,
    /// The end of the journey. The level does not exist yet; the piece does.
    Home,
    /// The bosses' own, where they have been recorded: the Craterpillar's and the Judge's.
    Worm,
    Judge,
    /// Along the road, and where he wakes up.
    Pebble,
    Brrrr9,
    Camp,
    /// The end of it all (`garden`): the tune on a music box with one finger, up to the note before
    /// the last. And the last line of that, for somebody who has heard it.
    OneFinger,
    LastLine,
}

impl Tune {
    pub const ALL: [Tune; 12] = [
        Tune::Title, Tune::Moon, Tune::Mars, Tune::DarkMoon, Tune::Home, Tune::Worm, Tune::Judge, Tune::Pebble, Tune::Brrrr9, Tune::Camp,
        Tune::OneFinger, Tune::LastLine,
    ];

    /// What it is called on the shelf: `fight_moon`, `bed_moon`, `drums_moon`.
    fn shelf(self) -> &'static str {
        match self {
            Tune::Title => "title",
            Tune::Moon => "moon",
            Tune::Mars => "mars",
            Tune::DarkMoon => "dark",
            Tune::Home => "home",
            Tune::Worm => "boss_worm",
            Tune::Judge => "boss_judge",
            Tune::Pebble => "pebble",
            Tune::Brrrr9 => "brrrr",
            Tune::Camp => "camp",
            Tune::OneFinger => "finger",
            Tune::LastLine => "last_line",
        }
    }

    /// Whether there is any such piece. (The bosses' are recordings and nothing else; without
    /// them each world's own score has a part for its boss.)
    pub fn exists(self) -> bool {
        !matches!(self, Tune::Worm | Tune::Judge) || bank().has(self.shelf())
    }

    /// The key it is written in: semitones above C, and whether it is the sad kind.
    fn written(self) -> (f32, bool) {
        match self {
            Tune::Mars => (2.0, true),
            Tune::DarkMoon => (0.0, true),
            Tune::Worm | Tune::Judge => bank().label(self.shelf(), 0).map_or((0.0, true), |l| (l.key.unwrap_or(0.0), l.minor)),
            _ => (0.0, false),
        }
    }

    /// How far to move everything we wrote so that it is in the key of the fight somebody else
    /// recorded for this world. A lullaby in C over a fight in A minor need not move at all:
    /// they use the same notes.
    fn moved(self) -> f32 {
        let Some(fight) = bank().label(&format!("fight_{}", self.shelf()), 0) else { return 0.0 };
        let scale = |key: f32, minor: bool| if minor { key + 3.0 } else { key };
        let (key, minor) = self.written();
        let d = scale(fight.key.unwrap_or(0.0), fight.minor) - scale(key, minor);
        (d + 6.0).rem_euclid(12.0) - 6.0
    }

    /// Semitones an effect that rings in C has to move to ring in this score, and whether it
    /// should do so with a long face.
    pub fn key(self) -> (f32, bool) {
        let (key, minor) = self.written();
        (((key + self.moved()) + 5.0).rem_euclid(12.0) - 5.0, minor)
    }

    /// Write it out and have it recorded. Takes a moment: background threads only.
    pub fn write(self) -> Song {
        let mut song = transposed(self.moved(), || match self {
            Tune::Title => title(),
            Tune::Moon => moon(),
            Tune::Mars => mars(),
            Tune::DarkMoon => dark_moon(),
            Tune::Home => home(),
            Tune::Worm => Song::piece("the Craterpillar", self),
            Tune::Judge => Song::piece("the Judge", self),
            Tune::Pebble => road::pebble(),
            Tune::Brrrr9 => road::brrrr9(),
            Tune::Camp => road::camp(),
            Tune::OneFinger => one_finger(0.0),
            Tune::LastLine => one_finger(crate::garden::evening::HURRIED - crate::garden::evening::TUNE),
        });
        (song.key, song.minor) = self.key();
        song.load(self);
        song
    }
}

// ---------------------------------------------------------------------------------------------
// What a score is made of
// ---------------------------------------------------------------------------------------------

/// A section of the band, and when it plays. The four levels are the whole of the adaptive
/// music: nobody about, the horde at full strength, the stage boss, The Static.
#[derive(Clone, Copy, Debug)]
pub struct Stem {
    pub name: &'static str,
    pub calm: f32,
    pub horde: f32,
    pub boss: f32,
    pub sour: f32,
    /// Where between nobody and everybody it starts to come in, and where it is all there.
    pub from: f32,
    pub to: f32,
    /// How far back in the hall it stands.
    pub hall: f32,
    /// Whether The Static may eat its notes.
    pub frail: bool,
    /// How far it leans back whenever the kick lands (0 not at all, 1 out of the room).
    pub pump: f32,
}

impl Stem {
    pub fn level(&self, m: &Felt) -> f32 {
        let x = ((m.heat - self.from) / (self.to - self.from).max(1e-3)).clamp(0.0, 1.0);
        let g = lerp(self.calm, self.horde, x);
        lerp(lerp(g, self.boss, m.boss), self.sour, m.sour)
    }

    const fn pumped(self, pump: f32) -> Self {
        Stem { pump, ..self }
    }
}

const fn stem(name: &'static str, calm: f32, horde: f32, boss: f32, sour: f32, heat: (f32, f32), hall: f32, frail: bool) -> Stem {
    Stem { name, calm, horde, boss, sour, from: heat.0, to: heat.1, hall, frail, pump: 0.0 }
}

/// One recording, struck once.
pub struct NoteAt {
    /// Frames from the top of the sheet.
    pub at: u32,
    pub clip: u16,
    pub stem: u8,
    pub gain: f32,
    pub pan: f32,
    /// Frames until it is let go, and how many it then takes to be gone. Zero lets it ring.
    pub hold: u32,
    pub release: u32,
}

/// A stretch of the sheet that is played through, and what follows it (itself, for a loop).
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub start: u32,
    pub end: u32,
    pub next: usize,
}

/// What a recording made in one piece is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Something to lie on, under the notes.
    Bed,
    /// A drummer who joins the lullaby when somebody comes.
    Drums,
    /// The whole band. While it plays there are no notes (`deck.rs`).
    Fight,
    /// The same, from the first bar to the last man standing.
    Boss,
}

#[derive(Clone, Copy, Debug)]
pub struct Track {
    pub role: Role,
    pub reel: ReelId,
    /// How loud, on the whole, in LUFS below the desk's zero like everything on a sheet.
    pub loud: f32,
    /// How fast it has to run to be in tune.
    pub rate: f64,
}

/// The fill that ends in the fight.
#[derive(Clone, Copy, Debug)]
pub struct Lift {
    pub clip: u16,
    pub stem: u8,
    /// Frames until the downbeat it is leading to.
    pub hit: u32,
    pub gain: f32,
}

pub struct Song {
    pub name: &'static str,
    pub clips: Vec<Clip>,
    pub notes: Vec<NoteAt>,
    pub stems: Vec<Stem>,
    /// Part 0 is where it starts. If `has_boss`, part 1 is the boss's, and part 2 is the
    /// boss's once The Static has the tape: the worst a run can get has music of its own.
    pub parts: Vec<Part>,
    pub has_boss: bool,
    /// Frames in a bar and in a beat.
    pub bar: f32,
    pub beat: f32,
    /// Semitones an effect that rings in C has to move to ring in this score, and whether it
    /// should do so with a long face.
    pub key: f32,
    pub minor: bool,
    /// What the gems ring, as (note, steps until the next): a scale out of this score to climb,
    /// then the tune itself. The first `rungs` are the scale; a streak that gets to the end
    /// goes round the tune again.
    pub ladder: Vec<(u8, u8)>,
    pub rungs: usize,
    /// The hall it is played in: seconds, and the hertz above which it goes dark.
    pub hall: (f32, f32),
    /// The stem the others lean back for.
    pub kick: usize,
    /// Decibels on the whole thing, so that every world is as loud as the next.
    pub trim: f32,
    /// What was recorded in one piece, and the fill that gets the band from the notes to it.
    pub tracks: Vec<Track>,
    pub lift: Option<Lift>,
    /// Where on page one everybody holds his breath, in frames: from here to there. Notes know
    /// how to do that by themselves; what was recorded in one piece has to be told, and so has
    /// the wind.
    pub rests: Vec<(f64, f64)>,
}

/// How loud each kind of track is.
const BED: f32 = -39.0;
const DRUMMER: f32 = -31.0;
const FIGHT: f32 = -27.0;
const BOSS: f32 = -25.5;

/// What is left of the tune when The Static has found a boss: how far in, and how far it gets.
/// The recorded bosses never knew it. Somebody else in there does.
const SCRAPS: [(f32, &str); 6] = [
    (4.0, "G5:2 E6:3 D6 C6:2 D6:3 C6 A5:2 G5:2 E5:4"),
    (14.0, "G5:2 C6:6"),
    (18.0, "A5:2 D6:6"),
    (24.0, "B5 B5 B5 B5 B5 A5 B5:2 C6:2 D6:2 E6:6"),
    (36.0, "G5:2 E6:3 D6 C6:2 C6:3 B5 C6:2 D6:8"),
    (50.0, "G5:2 C6:4 A5:2 D6:4 B5 B5 B5 B5 B5 A5 B5:6"),
];

impl Song {
    /// A score with next to nothing on the sheet: the recording is all there is, until it has
    /// The Static in it.
    fn piece(name: &'static str, tune: Tune) -> Song {
        let l = bank().label(tune.shelf(), 0);
        let bpm = l.and_then(|l| l.bpm).unwrap_or(120.0);
        let bar = l.map_or(4.0, |l| l.beats.unwrap_or(4.0) / l.bars.unwrap_or(1.0)).round().clamp(2.0, 6.0);
        let mut s = Sheet::new(name, bpm, bar, &[stem("scrap", 0.0, 0.0, 0.0, 1.0, (0.0, 1.0), 0.6, true)]);
        s.song.hall = (2.2, 4600.0);
        let (key, minor) = tune.written();
        (s.song.ladder, s.song.rungs) = ladder(key, minor);
        // the tune is in a major key, and it goes with the minor one that has the same notes
        let up = (if minor { key + 3.0 } else { key } + 6.0).rem_euclid(12.0) + 6.0;
        for (i, (at, sheet)) in SCRAPS.into_iter().enumerate() {
            for e in read(sheet) {
                let n = e.notes[0] + up;
                s.play(0, at * bar + e.at, -26.0, if i % 2 == 0 { 0.45 } else { -0.4 }, format!("box {n}"), || rusty_box(n));
            }
        }
        s.close(bar * 64.0, 0);
        s.done()
    }

    /// Everything on the shelf with this score's name on it.
    fn load(&mut self, tune: Tune) {
        // a drone is in some key or other; it is run a little faster or slower into ours
        let bend = |id: ReelId, key: f32| {
            let is = reels().label(id).key.unwrap_or(key);
            let d = (key - is + 6.0).rem_euclid(12.0) - 6.0;
            (d / 12.0).exp2() as f64
        };
        let world = tune.shelf();
        if !tune.exists() {
            return;
        }
        if matches!(tune, Tune::Worm | Tune::Judge) {
            self.tracks.extend(reels().all(world).into_iter().take(1).map(|reel| Track { role: Role::Boss, reel, loud: BOSS, rate: 1.0 }));
            return;
        }
        for (role, name, loud) in [(Role::Bed, "bed", BED), (Role::Drums, "drums", DRUMMER), (Role::Fight, "fight", FIGHT)] {
            if role == Role::Drums && !bank().has(&format!("fight_{world}")) {
                continue;
            }
            for reel in reels().all(&format!("{name}_{world}")) {
                let rate = if role == Role::Bed { bend(reel, self.key) } else { 1.0 };
                self.tracks.push(Track { role, reel, loud, rate });
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The tune
// ---------------------------------------------------------------------------------------------

/// "My Bonnie lies over the ocean, my Bonnie lies over the sea, my Bonnie lies over the ocean,
/// oh bring back my Bonnie to". Traditional.
const VERSE: &str = "G4 | E5 D5 C5 | D5 C5 A4 | G4 E4:2 | -:2 G4 | E5 D5 C5 | C5 B4 C5 | D5:3 | -:2 G4 | \
                     E5 D5 C5 | D5 C5 A4 | G4 E4:2 | -:2 G4 | A4 D5 C5 | B4 A4 B4";
/// "Bring back, bring back, oh bring back my Bonnie to me, to me. Bring back, bring back, oh
/// bring back my Bonnie to". It ends there.
const CHORUS: &str = "G4:3 | C5:3 | A4:3 | D5:3 | B4 B4 B4 | B4 A4 B4 | C5:2 D5 | E5:3 | \
                      G4:3 | C5:3 | A4:3 | D5:3 | B4 B4 B4 | B4 A4 B4";
/// "...me." Home, and nowhere else.
const LAST_NOTE: f32 = 72.0;

/// Notes that begin together.
#[derive(Clone, Debug)]
pub struct Ev {
    pub at: f32,
    pub len: f32,
    pub notes: Vec<f32>,
}

/// Read music as people type it: `E5` is a beat, `E4:2` two, `-:2` two of nothing, `A2+E3+C4`
/// a chord, and bar lines are for the reader.
pub fn read(sheet: &str) -> Vec<Ev> {
    let mut at = 0.0;
    let mut out = Vec::new();
    for word in sheet.split_whitespace().filter(|w| *w != "|") {
        let (name, len) = match word.split_once(':') {
            Some((n, l)) => (n, l.parse().unwrap_or(1.0)),
            None => (word, 1.0),
        };
        if name != "-" {
            out.push(Ev { at, len, notes: name.split('+').map(pitch).collect() });
        }
        at += len;
    }
    out
}

/// `C4` is 60, `F#3` is 54.
fn pitch(name: &str) -> f32 {
    let mut c = name.chars();
    let step = match c.next() {
        Some('C') => 0,
        Some('D') => 2,
        Some('E') => 4,
        Some('F') => 5,
        Some('G') => 7,
        Some('A') => 9,
        _ => 11,
    };
    let rest = c.as_str();
    let (bend, octave) = match rest.as_bytes().first() {
        Some(b'#') => (1, &rest[1..]),
        Some(b'b') => (-1, &rest[1..]),
        _ => (0, rest),
    };
    (step + bend + 12 * (octave.parse::<i32>().unwrap_or(4) + 1)) as f32
}

/// The same line an octave down, for whoever is doubling it.
fn down(sheet: &str) -> String {
    let lower = |c: char| c.to_digit(10).map_or(c, |d| char::from(b'0' + d.saturating_sub(1) as u8));
    // only the octave after a letter is a digit we may touch; what follows a colon is a length
    let mut out = String::with_capacity(sheet.len());
    let mut length = false;
    for c in sheet.chars() {
        length = c == ':' || (length && !c.is_whitespace() && c != '+');
        out.push(if length { c } else { lower(c) });
    }
    out
}

/// The same tune with the sun gone in: the third and the sixth go flat, the seventh does not,
/// so the note it stops on wants the last one even more.
fn darken(note: f32) -> f32 {
    match (note as i32).rem_euclid(12) {
        4 | 9 => note - 1.0,
        _ => note,
    }
}

/// A gem ladder for a key: its five-note scale from the bottom of the gems' keyboard to the top,
/// then the chorus for whoever gets that far, two octaves up: above the whistle, above the lead,
/// above every blow that lands. Nothing else in the game lives there, so a gem never has to shout.
fn ladder(key: f32, minor: bool) -> (Vec<(u8, u8)>, usize) {
    let steps: [i32; 5] = if minor { [0, 3, 5, 7, 10] } else { [0, 2, 4, 7, 9] };
    let mut all: Vec<(u8, u8)> = (86..=108u8).filter(|n| steps.contains(&(*n as i32 - key as i32).rem_euclid(12))).map(|n| (n, 1)).collect();
    let rungs = all.len();
    let shift = (key + 5.0).rem_euclid(12.0) - 5.0;
    all.extend(read(CHORUS).iter().map(|e| {
        let n = if minor { darken(e.notes[0]) } else { e.notes[0] } + 24.0 + shift;
        (n as u8, if e.len > 1.0 { 4 } else { 2 })
    }));
    (all, rungs)
}

// ---------------------------------------------------------------------------------------------
// The sheet
// ---------------------------------------------------------------------------------------------

/// Every recording is stored at this loudness, so a level on the sheet is how loud the note
/// will sound, whoever plays it.
const EVEN: f32 = -20.0;

/// Somebody who can hold a note: how to have one recorded (`make(note, seconds)` must go on
/// at full strength for all of those seconds), the stretch of it that goes round while the key
/// is down, and how long it takes to go quiet once it is not.
struct Player {
    who: &'static str,
    make: fn(f32, f32) -> Take,
    from: f32,
    end: f32,
    join: f32,
    release: f32,
}

struct Sheet {
    song: Song,
    heard: HashMap<String, u16>,
    /// Seconds at which a beat falls. A straight line for a machine, a spring for a music box.
    clock: Box<dyn Fn(f32) -> f32>,
    /// Beats from the top of the sheet to the part being written.
    top: f32,
    /// This world's fight has been recorded, so nobody has to write one: whoever would only play
    /// in a fight stays at home.
    recorded: bool,
}

impl Sheet {
    fn new(name: &'static str, bpm: f32, beats: f32, stems: &[Stem]) -> Self {
        let beat = 60.0 / bpm;
        Sheet {
            song: Song {
                name,
                clips: Vec::new(),
                notes: Vec::new(),
                stems: stems.to_vec(),
                parts: Vec::new(),
                has_boss: false,
                bar: beats * beat * SR,
                beat: beat * SR,
                key: 0.0,
                minor: false,
                ladder: Vec::new(),
                rungs: 0,
                hall: (2.6, 4200.0),
                kick: 0,
                trim: 0.0,
                tracks: Vec::new(),
                lift: None,
                rests: Vec::new(),
            },
            heard: HashMap::new(),
            clock: Box::new(move |b| b * beat),
            top: 0.0,
            recorded: false,
        }
    }

    /// A world's score: the same, and it knows whether it has to do the fighting too.
    fn world(tune: Tune, name: &'static str, bpm: f32, beats: f32, stems: &[Stem]) -> Self {
        let mut s = Self::new(name, bpm, beats, stems);
        s.recorded = bank().has(&format!("fight_{}", tune.shelf()));
        s.song.has_boss = !s.recorded;
        s
    }

    /// Nobody moves between these beats, whatever it was he was doing.
    fn hush(&mut self, rests: &[(f32, f32)]) {
        let at = |beat: f32| ((self.clock)(self.top + beat) * SR) as f64;
        let rests: Vec<(f64, f64)> = rests.iter().map(|(from, to)| (at(*from), at(*to))).collect();
        self.song.rests.extend(rests);
    }

    /// Whether anybody would ever hear this stem.
    fn sits_out(&self, stem: u8) -> bool {
        let s = &self.song.stems[stem as usize];
        self.recorded && s.calm == 0.0 && !(s.name == "dread" && !bank().has("static"))
    }

    fn stem(&self, name: &str) -> u8 {
        self.song.stems.iter().position(|s| s.name == name).unwrap_or_else(|| panic!("no stem called {name}")) as u8
    }

    /// Have something recorded, unless it already has been.
    fn rec(&mut self, name: String, play: impl FnOnce() -> Take) -> u16 {
        if let Some(c) = self.heard.get(&name) {
            return *c;
        }
        let clip = self.song.clips.len() as u16;
        self.song.clips.push(Clip::new(&play().cut_lows(28.0).trim().loud(EVEN)));
        self.heard.insert(name, clip);
        clip
    }

    /// Put a recording on the sheet at a beat of the part, this loud, this far to one side.
    fn put(&mut self, stem: u8, beat: f32, clip: u16, loud: f32, pan: f32) {
        self.put_late(stem, beat, 0.0, clip, loud, pan);
    }

    /// The same, `late` seconds behind the beat (or ahead of it).
    fn put_late(&mut self, stem: u8, beat: f32, late: f32, clip: u16, loud: f32, pan: f32) {
        self.strike((self.clock)(self.top + beat) + late, stem, clip, loud, pan);
    }

    fn play_late(&mut self, stem: u8, beat: f32, late: f32, loud: f32, pan: f32, name: String, make: impl FnOnce() -> Take) {
        if self.sits_out(stem) {
            return;
        }
        let c = self.rec(name, make);
        self.put_late(stem, beat, late, c, loud, pan);
    }

    /// Where a note should have been.
    fn put_dead(&mut self, stem: u8, beat: f32, late: f32, v: u32, loud: f32) {
        let c = self.rec(format!("dead tooth {v}"), || dead_tooth(v));
        self.put_late(stem, beat, late, c, loud, 0.3);
    }

    /// The same by the clock on the wall, for things that do not keep time.
    fn strike(&mut self, secs: f32, stem: u8, clip: u16, loud: f32, pan: f32) {
        let at = (secs.max(0.0) * SR).round() as u32;
        self.song.notes.push(NoteAt { at, clip, stem, gain: db(loud - EVEN), pan, hold: 0, release: 0 });
    }

    /// Hold a long recording down for `beats` and then let it go over `release` seconds. One
    /// recording of a pitch does for every chord it is in.
    fn hold(&mut self, stem: u8, beat: f32, beats: f32, release: f32, clip: u16, loud: f32, pan: f32) {
        self.put(stem, beat, clip, loud, pan);
        let held = (self.clock)(self.top + beat + beats) - (self.clock)(self.top + beat);
        if let Some(n) = self.song.notes.last_mut() {
            n.hold = len(held) as u32;
            n.release = len(release) as u32;
        }
    }

    /// Record something once, and play it here.
    fn play(&mut self, stem: u8, beat: f32, loud: f32, pan: f32, name: String, make: impl FnOnce() -> Take) {
        if self.sits_out(stem) {
            return;
        }
        let c = self.rec(name, make);
        self.put(stem, beat, c, loud, pan);
    }

    /// Notes for somebody who holds them down. One recording of a pitch does for every length
    /// of it. The voices of a chord fan out from `pan`, the lowest staying put.
    fn sing(&mut self, stem: u8, from: f32, sheet: &str, loud: f32, (pan, fan): (f32, f32), p: &Player) {
        if self.sits_out(stem) {
            return;
        }
        for e in read(sheet) {
            for (k, n) in e.notes.iter().enumerate() {
                let c = self.voice(p, *n);
                let side = if k == 0 { 0.0 } else { [0.5, -1.0, 1.0, -0.5][k % 4] };
                self.hold(stem, from + e.at, e.len, p.release, c, loud, pan + fan * side);
            }
        }
    }

    fn voice(&mut self, p: &Player, note: f32) -> u16 {
        let name = format!("{} {note}", p.who);
        if let Some(c) = self.heard.get(&name) {
            return *c;
        }
        let clip = self.song.clips.len() as u16;
        let take = (p.make)(note, p.end + 0.1).cut_lows(28.0).loud(EVEN);
        self.song.clips.push(Clip::held(&take, p.from, p.end, p.join));
        self.heard.insert(name, clip);
        clip
    }

    /// A phrase for somebody who does it in one breath, recorded in one piece.
    fn phrase(&mut self, stem: u8, from: f32, sheet: &str, loud: f32, pan: f32, make: &dyn Fn(&Line) -> Take) -> u16 {
        let notes = read(sheet);
        let first = notes[0].at;
        let when = |b: f32| (self.clock)(self.top + from + b) - (self.clock)(self.top + from + first);
        let mut line: Vec<(f32, f32, f32)> = notes.iter().map(|e| (when(e.at), e.notes[0], when(e.at + e.len) - when(e.at))).collect();
        for i in 1..line.len() {
            // said twice, not held twice as long
            if line[i].1 == line[i - 1].1 {
                line[i - 1].2 -= 0.075;
            }
        }
        let c = self.rec(format!("{sheet} {}", self.song.stems[stem as usize].name), || make(&line));
        self.put(stem, from + first, c, loud, pan);
        c
    }

    /// A row of drums, one letter every `step` beats: `x` is a stroke, `X` leans on it, `o`
    /// hardly touches it. Strokes go round `takes` recordings.
    fn drum(&mut self, stem: u8, from: f32, step: f32, row: &str, loud: f32, pan: f32, who: &str, takes: u32, make: &dyn Fn(u32) -> Take) {
        let mut k = 0;
        for (i, c) in row.chars().filter(|c| *c != ' ' && *c != '|').enumerate() {
            let push = match c {
                'X' => 2.0,
                'x' => 0.0,
                'o' => -6.5,
                _ => continue,
            };
            let v = k % takes;
            k += 1;
            self.play(stem, from + i as f32 * step, loud + push, pan, format!("{who} {v}"), || make(v));
        }
    }

    /// One beat of a heart, its second half `gap` beats behind the first.
    fn heart(&mut self, stem: u8, beat: f32, gap: f32, loud: f32) {
        self.play(stem, beat, loud, 0.0, "lub".into(), || Take::mono(lub()));
        self.play(stem, beat + gap, loud - 3.5, 0.0, "dub".into(), || Take::mono(dub()));
    }

    /// Everything written so far from `top` on is one part, `beats` long.
    fn close(&mut self, beats: f32, next: usize) {
        let start = ((self.clock)(self.top) * SR).round() as u32;
        self.top += beats;
        let end = ((self.clock)(self.top) * SR).round() as u32;
        self.song.parts.push(Part { start, end, next });
    }

    /// Write the fill that throws the band into the fight: a roll on the snare, the cymbal
    /// opening, and the music box running up the scale to the note it is about to be drowned on.
    fn lift(&mut self, key: f32, minor: bool) {
        let bar = self.song.bar / SR;
        if !self.recorded || !bank().has("i_roll") {
            return;
        }
        let hit = bar.max(1.2);
        let mut t = Take::new(hit + 2.4);
        let swell = bank().label("i_cymbal", 0).and_then(|l| l.hit_at).unwrap_or(0.0).min(hit);
        if let Some(c) = bank::moment("i_cymbal", 0, swell) {
            t.lay(&c.loud(-19.0), hit - swell, 1.0);
        }
        if let Some(r) = bank::any("i_roll", 0) {
            let long = (r.frames() as f32 / SR).min(hit);
            let from = r.frames() - len(long);
            let r = Take { l: r.l[from..].to_vec(), r: r.r[from..].to_vec() }.loud(-21.0);
            // it starts as if nothing were the matter
            t.lay(&r.each(|t, l, r| (l * (t / long).powf(1.6), r * (t / long).powf(1.6))).fade(0.01, 0.004), hit - long, 1.0);
        }
        let steps: [f32; 8] = if minor { [0., 2., 3., 5., 7., 8., 11., 12.] } else { [0., 2., 4., 5., 7., 9., 11., 12.] };
        for (i, n) in steps.iter().enumerate() {
            let at = hit * (0.5 + 0.0625 * i as f32);
            t.lay(&music_box(72.0 + key + n, 0.0).loud(-29.0 + 0.8 * i as f32), at, 1.0);
        }
        let clip = self.song.clips.len() as u16;
        self.song.clips.push(Clip::new(&t.fade(0.0, 0.3)));
        let stem = self.song.stems.len() as u8;
        self.song.stems.push(Stem { name: "lift", calm: 1.0, horde: 1.0, boss: 1.0, sour: 1.0, from: 0.0, to: 1.0, hall: 0.12, frail: false, pump: 0.0 });
        self.song.lift = Some(Lift { clip, stem, hit: len(hit) as u32, gain: db(-self.song.trim) });
    }

    fn done(mut self) -> Song {
        debug_assert!(self.song.notes.iter().all(|n| n.hold > 0 || !self.song.clips[n.clip as usize].is_held()), "a held note nobody lets go of");
        self.song.notes.sort_by_key(|n| n.at);
        self.song
    }
}

/// A clock that breathes: tempo as (beat, beats a minute), straight lines between, summed into
/// seconds. `start` is where beat zero falls; `sway` is a cylinder that is not quite round.
fn rubato(marks: &'static [(f32, f32)], start: f32, sway: f32) -> impl Fn(f32) -> f32 {
    const FINE: f32 = 16.0;
    const BEFORE: f32 = 2.0;
    let tempo = move |b: f32| {
        let i = marks.partition_point(|m| m.0 <= b).clamp(1, marks.len() - 1);
        let (a, z) = (marks[i - 1], marks[i]);
        lerp(a.1, z.1, ((b - a.0) / (z.0 - a.0)).clamp(0.0, 1.0)) * (1.0 + sway * (b / 6.0 * std::f32::consts::TAU).sin())
    };
    let last = marks[marks.len() - 1].0 + 24.0;
    let mut sum = vec![0.0f32];
    for i in 0..((last + BEFORE) * FINE) as usize {
        sum.push(sum[i] + 60.0 / tempo(i as f32 / FINE - BEFORE) / FINE);
    }
    let zero = sum[(BEFORE * FINE) as usize];
    move |b: f32| {
        let x = ((b + BEFORE) * FINE).max(0.0);
        let i = (x as usize).min(sum.len() - 2);
        start - zero + lerp(sum[i], sum[i + 1], x - i as f32)
    }
}

/// Nobody plays exactly on the beat. The same little error every time round, so a loop is
/// still the same loop.
fn human(k: f32, ms: f32) -> f32 {
    ((k * 12.9898).sin() * 43_758.547).fract() * ms * 0.001
}

// ---------------------------------------------------------------------------------------------
// TITLE
// ---------------------------------------------------------------------------------------------

/// Somebody winds a music box in the dark. It has been in a crash; one tooth is bent. It sets
/// off a little too fast, the way they do, and by the time it gets to "oh bring back my Bonkie
/// to" the spring is all but gone, and it stops. There is the room, and the radio nobody
/// switched off. Then somebody winds it again.
fn title() -> Song {
    const STEMS: [Stem; 3] = [
        stem("box", 1.0, 1.0, 1.0, 0.8, (0.0, 1.0), 0.95, true),
        stem("pad", 1.0, 1.0, 1.0, 0.8, (0.0, 1.0), 0.60, false),
        stem("air", 1.0, 1.0, 1.0, 1.0, (0.0, 1.0), 0.10, false),
    ];
    let mut s = Sheet::new("title", 82.0, 3.0, &STEMS);
    s.song.hall = (4.8, 2700.0);
    s.song.trim = 1.0;
    (s.song.ladder, s.song.rungs) = ladder(capo(), false);

    // the spring, after 3.4 seconds of being wound (the first note is a pickup, one beat early)
    const SPRING: [(f32, f32); 7] = [(-1.0, 90.0), (10.0, 86.0), (47.0, 80.0), (72.0, 76.0), (82.0, 66.0), (87.0, 46.0), (90.0, 30.0)];
    let clock = rubato(&SPRING, 3.4, 0.016);
    // the part starts at zero and lasts until the silence is over
    let stops = clock(90.0);
    let ends = stops + 10.5;
    s.clock = Box::new(clock);

    let (bx, pd, air) = (s.stem("box"), s.stem("pad"), s.stem("air"));
    fn tooth(s: &mut Sheet, stem: u8, beat: f32, note: f32, loud: f32) {
        let c = s.rec(format!("box {note}"), || music_box(note, 1.0));
        // low teeth to the left of the comb, high ones to the right
        let pan = ((note - 74.0) / 22.0).clamp(-0.6, 0.6);
        s.put_late(stem, beat, human(beat + note, 9.0), c, loud, pan);
    }

    // the winding
    for (i, t) in [0.12f32, 0.46, 0.80, 1.13, 1.45, 1.76].iter().enumerate() {
        let c = s.rec(format!("ratchet {}", i % 3), || ratchet(i as u32 % 3));
        s.strike(*t, bx, c, -37.0 + i as f32 * 0.6, 0.1);
    }

    // the tune, an octave up, where music boxes live
    let mut sung = read(VERSE);
    sung.iter_mut().for_each(|e| e.at -= 1.0);
    let mut chorus = read(CHORUS);
    chorus.iter_mut().for_each(|e| e.at += 48.0);
    sung.extend(chorus);
    for e in &sung {
        // stronger on the downbeat, and tiring towards the end
        let down = if e.at.rem_euclid(3.0) < 0.1 { 1.2 } else { 0.0 };
        let tired = -4.5 * ramp(e.at - 78.0, 12.0);
        tooth(&mut s, bx, e.at, e.notes[0] + 12.0, -28.5 + down + tired);
    }

    // the left hand. Sparse at first: one low tooth, one answer
    let verse = "C4 E4 G4 | C4 F4 A4 | C4 E4 A4 | B3 E4 G4 | A3 E4 A4 | F3 C4 E4 | D4 F4 A4 | G3 D4 F4 | \
                 C4 E4 G4 | A3 C4 F4 | G3 C4 E4 | Bb3 C4 E4 | A3 C4 F4 | G3 D4 F4 | A3 C4 E4 | A3 - -";
    for (i, e) in read(verse).iter().enumerate() {
        if e.at < 24.0 && i % 3 == 1 {
            continue;
        }
        tooth(&mut s, bx, e.at, e.notes[0], if i % 3 == 0 { -35.0 } else { -38.5 });
    }
    // then rocking, all the way down that chromatic stair at the end (G, F sharp, F, and the F
    // minor that gives it away)
    let rock = "C4:.5 E4:.5 G4:.5 C5:.5 G4:.5 E4:.5 | E4:.5 G4:.5 C5:.5 E5:.5 C5:.5 G4:.5 | \
                F4:.5 A4:.5 C5:.5 F5:.5 C5:.5 A4:.5 | F4:.5 A4:.5 D5:.5 F5:.5 D5:.5 A4:.5 | \
                G4:.5 B4:.5 D5:.5 G5:.5 D5:.5 B4:.5 | F4:.5 B4:.5 D5:.5 G5:.5 D5:.5 B4:.5 | \
                E4:.5 G4:.5 C5:.5 E5:.5 C5:.5 G4:.5 | A3:.5 E4:.5 A4:.5 C5:.5 A4:.5 E4:.5 | \
                G3:.5 E4:.5 G4:.5 C5:.5 G4:.5 E4:.5 | F#3:.5 C4:.5 E4:.5 A4:.5 E4:.5 C4:.5 | \
                F3:.5 C4:.5 E4:.5 A4:.5 E4:.5 C4:.5 | F3:.5 C4:.5 D4:.5 Ab4:.5 D4:.5 C4:.5 | \
                G3 D4 F4 | G3:3";
    for e in read(rock) {
        let first = e.at.rem_euclid(3.0) < 0.1;
        let tired = -5.0 * ramp(e.at - 30.0, 12.0);
        tooth(&mut s, bx, e.at + 48.0, e.notes[0], if first { -35.0 } else { -39.5 } + tired);
    }

    // the pad: nobody is playing it. It comes in under the second line and never quite leaves
    let pads = "-:12 | F2+C3+E3+A3:6 | G2+D3+F3+C4:3 | G2+D3+F3+B3:3 | C3+E3+G3:3 | C3+F3+A3:3 | C3+E3+G3:3 | Bb2+E3+G3:3 | \
                A2+F3+C4:3 | G2+F3+B3:3 | A2+E3+C4:6 | C3+G3+E4:3 | E3+G3+C4:3 | F3+A3+C4:3 | F3+A3+D4:3 | G2+F3+B3+D4:6 | \
                C3+E3+G3+C4:3 | A2+E3+G3+C4:3 | G2+E3+C4:3 | F#2+E3+A3+C4:3 | F2+E3+A3+C4:3 | F2+D3+Ab3+C4:3 | G2+D3+F3+B3:6 | G2+D3+F3+C4:5";
    const DARK_PAD: Player = Player { who: "pad", make: |n, secs| pad(n, secs + 0.6, 460.0, 31), from: 1.6, end: 5.2, join: 0.8, release: 1.8 };
    s.sing(pd, 0.0, pads, -44.0, (0.0, 0.55), &DARK_PAD);

    // the room, and the radio
    let rounds = (ends / 9.0).round();
    let secs = ends / rounds;
    let c = s.rec("crackle".into(), || crackle(secs, 411));
    for i in 0..rounds as u32 {
        s.strike(i as f32 * secs, air, c, -47.0, 0.0);
    }
    // while it is quiet, somebody far away is still sending. Four letters
    let c = s.rec("call".into(), || {
        let key = crate::sfx::morse("BONK", 0.105);
        let (mut o, mut k, mut fade) = (Osc::default(), Pole::default(), Pole::default());
        let mut r = Rand::new(5150);
        Take::mono(sound(5.2, |t| {
            let on = key.iter().any(|&(a, b)| t >= a && t < b);
            o.sine(783.99 * 0.992) * k.lp(if on { 1.0 } else { 0.0 }, 70.0) * (0.7 + 9.0 * fade.lp(r.noise(), 0.8)).clamp(0.15, 1.0)
        }))
    });
    s.strike(stops + 3.6, air, c, -48.5, -0.55);

    s.song.parts.push(Part { start: 0, end: (ends * SR) as u32, next: 0 });
    s.done()
}

// ---------------------------------------------------------------------------------------------
// THE MOON
// ---------------------------------------------------------------------------------------------

/// Lonely, then driving. A heart at rest beats once for every two of the drums, so the one can
/// turn into the other without anybody changing speed. The whole verse goes by once in a
/// minute, so slowly that it is a voice over the groove and not a song. In the gaps, from a
/// very long way off, the music box answers.
///
/// The boss gets the chorus: "bring BACK, bring BACK" is a fourth, and a fourth is a riff.
const JUNO: Player = Player { who: "pad", make: |n, secs| pad(n, secs + 0.6, 820.0, 3), from: 1.5, end: 4.0, join: 0.6, release: 0.9 };
const SECTION: Player = Player { who: "strings", make: |n, secs| strings(n, secs, 0.22, 0.7, 5), from: 0.9, end: 2.6, join: 0.4, release: 0.5 };
const HORN: Player = Player { who: "horn", make: |n, secs| brass(n, secs, 0.85, 20), from: 0.55, end: 1.5, join: 0.3, release: 0.13 };

fn moon() -> Song {
    const STEMS: [Stem; 15] = [
        //    name     calm  horde boss  sour  comes in      hall  frail
        stem("heart", 1.00, 0.00, 0.00, 0.00, (0.30, 0.55), 0.10, false),
        stem("pad", 1.00, 0.85, 0.45, 0.90, (0.20, 0.80), 0.45, false).pumped(0.62),
        stem("lead", 1.00, 1.00, 0.00, 0.90, (0.00, 1.00), 0.60, true).pumped(0.18),
        stem("far", 1.00, 0.35, 0.00, 1.00, (0.20, 0.70), 1.00, true),
        stem("arp", 0.00, 1.00, 0.70, 0.45, (0.05, 0.35), 0.35, true).pumped(0.30),
        stem("bass", 0.00, 1.00, 1.00, 0.00, (0.16, 0.42), 0.00, true).pumped(0.45),
        stem("drums", 0.00, 1.00, 1.00, 0.00, (0.34, 0.58), 0.05, false),
        stem("top", 0.00, 1.00, 1.00, 0.00, (0.55, 0.85), 0.12, true),
        stem("strings", 0.00, 1.00, 0.60, 0.40, (0.70, 1.00), 0.50, true).pumped(0.35),
        stem("riff", 0.00, 0.00, 1.00, 0.00, (0.00, 1.00), 0.06, false),
        stem("horns", 0.00, 0.00, 1.00, 0.00, (0.00, 1.00), 0.30, false),
        stem("dread", 0.00, 0.00, 0.00, 1.00, (0.00, 1.00), 0.50, false),
        // (the last three only ever play when both of them are here)
        stem("wreck", 0.00, 0.00, 0.00, 0.84, (0.00, 1.00), 0.18, true),
        stem("limp", 0.00, 0.00, 0.00, 0.84, (0.00, 1.00), 0.08, false),
        stem("scrap", 0.00, 0.00, 0.00, 1.00, (0.00, 1.00), 1.00, false),
    ];
    let mut s = Sheet::world(Tune::Moon, "the Moon", 124.0, 4.0, &STEMS);
    s.song.hall = (3.0, 4000.0);
    s.song.trim = -3.5;
    (s.song.ladder, s.song.rungs) = ladder(capo(), false);
    let [heart, pads, lead, far, arp, bass, drums, top, strs, riff, horns, dread, wreck, limp, scrap] = std::array::from_fn(|i| i as u8);
    s.song.kick = drums as usize;

    // ---- the heart, and the only two people on the line ----
    for beat in (0..128).step_by(2) {
        s.heart(heart, beat as f32, 0.62, -30.0);
    }
    const LINES: [(f32, &str); 5] = [
        (0.0, "E5:3 D5 | C5:4 | D5:3 C5 | A4:4 | G4:4 | E4:6"),
        (30.0, "G4:2 | E5:3 D5 | C5:4 | C5:2 B4:2 | C5:4 | D5:7"),
        (62.0, "G4:2 | E5:3 D5 | C5:4 | D5:3 C5 | A4:4 | G4:4 | E4:6"),
        (94.0, "G4:2 | A4:2 D5:2 | C5:4 | B4:3 A4 | B4:9"),
        (126.0, "G4:2"),
    ];
    for (i, (at, line)) in LINES.iter().enumerate() {
        let c = s.phrase(lead, *at, line, -26.0, -0.12, &|l| singer(l, 0.055, 0.42, 7 + i as u32));
        // and the same voice back from the crater wall, a beat and a half later
        s.put(lead, at + 1.5, c, -37.5, 0.65);
    }
    // (the third number is how many beats later the line is shut again. The last time that is
    // the first beat of the empty bar, where the last note of the tune should have been)
    for (at, line, until) in [(24.0, "G5 E5", 3.5), (54.0, "B5 C6 D6:2", 5.0), (87.5, "G5 E5", 3.5), (116.0, "B5:3 A5:3 B5", 8.0)] {
        for e in read(line) {
            let n = e.notes[0];
            s.play(far, at + e.at, -36.0, 0.45, format!("box {n}"), || music_box(n, 1.0));
        }
        let secs = (until + 1.5) * 60.0 / 124.0;
        s.play(far, at - 1.5, -49.0, 0.45, format!("line {until}"), || open_line(secs));
    }

    // ---- harmony: A A' B C, eight bars each, and nobody ever moves further than they must ----
    let chords = "A2+E3+B3+C4+G4:8 | F2+E3+A3+C4+G4:8 | C3+E3+G3+D4+G4:4 | E2+E3+G3+C4+G4:4 | G2+D3+G3+C4+E4:4 | G2+D3+G3+B3+D4:4 | \
                  A2+E3+B3+C4+E4:8 | F2+E3+A3+B3+E4:8 | D3+F3+A3+C4+E4:8 | G2+F3+A3+C4+D4:4 | B2+D3+G3+B3+D4:4 | \
                  F2+C3+A3+C4+E4:8 | D3+F3+A3+C4+F4:8 | E2+D3+G3+B3+G4:8 | A2+E3+A3+C4+E4:4 | G2+E3+A3+C4+E4:4 | \
                  D3+F3+A3+C4+F4:4 | F2+D3+A3+C4+F4:4 | G2+D3+A3+B3+D4:4 | G2+D3+G3+B3+D4:4 | E2+E3+A3+B3+D4:8 | E2+E3+G#3+B3+D4:4";
    s.sing(pads, 0.0, chords, -41.5, (0.0, 0.62), &JUNO);
    // the strings answer above the tune: they move while it stands still, and stand while it moves
    let sky = "-:4 | E5:2 A5:2 | A5:4 | G5:2 E5:2 | E5:4 | D5:2 C5:2 | D5:4 | D5:2 B4:2 | \
               C5:4 | E5:2 A5:2 | A5:2 B5:2 | G5:4 | F5:4 | A5:2 E5:2 | F5:4 | D5:2 G5:2 | \
               A5:4 | G5:2 A5:2 | F5:4 | E5:2 F5:2 | D5:4 | B5:2 G5:2 | A5:4 | C6:2 B5:2 | \
               A5:4 | A5:2 F5:2 | D5:4 | G5:4 | A5:8 | G#5:4";
    s.sing(strs, 0.0, sky, -35.0, (-0.45, 0.0), &SECTION);
    s.sing(strs, 0.03, &down(sky), -37.0, (0.55, 0.0), &SECTION);

    // ---- the machine underneath ----
    const ROOTS: [f32; 32] = [
        33., 33., 29., 29., 36., 28., 31., 31., 33., 33., 29., 29., 38., 38., 31., 35., //
        29., 29., 38., 38., 28., 28., 33., 31., 38., 29., 31., 31., 28., 28., 28., 28.,
    ];
    const TONES: [[f32; 4]; 32] = {
        const AM: [f32; 4] = [69., 72., 76., 83.];
        const F: [f32; 4] = [69., 72., 76., 79.];
        const C: [f32; 4] = [67., 72., 76., 79.];
        const GS: [f32; 4] = [67., 72., 74., 79.];
        const G: [f32; 4] = [67., 71., 74., 79.];
        const FL: [f32; 4] = [69., 71., 76., 81.];
        const DM: [f32; 4] = [69., 72., 77., 81.];
        const EM: [f32; 4] = [67., 71., 76., 79.];
        const A: [f32; 4] = [69., 72., 76., 81.];
        const ES: [f32; 4] = [69., 71., 76., 81.];
        const E: [f32; 4] = [68., 71., 76., 80.];
        [
            AM, AM, F, F, C, C, GS, G, AM, AM, FL, FL, DM, DM, GS, G, //
            F, F, DM, DM, EM, EM, A, A, DM, DM, G, G, ES, ES, E, E,
        ]
    };
    fn low(s: &mut Sheet, stem: u8, at: f32, note: f32, sixteenths: f32, loud: f32) {
        let held = sixteenths * 0.121 - 0.034;
        let bite = if loud > -28.5 { 0.75 } else { 0.35 };
        s.play(stem, at, loud, 0.0, format!("bass {note} {sixteenths} {bite}"), || synth_bass(note, held, bite));
    }
    for bar in 0..31 {
        let b = bar as f32 * 4.0;
        let r = ROOTS[bar];
        // walking at first, then rolling, then stumbling in threes towards the edge
        let row = match bar {
            0..=7 => "R.r.R.r.R.r.R.o.",
            8..=15 if bar % 4 == 3 => ".rrR.rrR.rrR.roo",
            8..=15 => ".rrR.rrR.rrR.rrR",
            16..=23 => ".rrR.rrR.roR.rfo",
            24..=27 => "R..R..R.r.R..R.o",
            _ => ".rrR.rrR.rrR.rrR",
        };
        for (i, c) in row.chars().enumerate() {
            let (n, loud) = match c {
                'R' => (r, -27.5),
                'r' => (r, -30.0),
                'o' => (r + 12.0, -29.0),
                'f' => (r + 7.0, -30.0),
                _ => continue,
            };
            low(&mut s, bass, b + i as f32 * 0.25, n, if bar < 8 { 2.0 } else { 1.0 }, loud);
        }
        // glass: eighths while it is lonely, sixteenths once it is not, opening all the way up
        // to the edge and shut again on the other side
        let t = TONES[bar];
        let open = [700.0, 1200.0, 2000.0, 3000.0][bar / 8];
        for i in 0..16 {
            if bar < 8 && i % 2 == 1 {
                continue;
            }
            let k = [0, 2, 1, 3, 2, 1, 0, 2, 1, 3, 2, 1, 0, 2, 3, 1][i];
            let n = t[k];
            let loud = -35.0 + if i % 4 == 0 { 1.5 } else { 0.0 } - if bar < 8 { 1.0 } else { 0.0 };
            if s.recorded {
                break;
            }
            let c = s.rec(format!("glass {n} {open}"), || synth_pluck(n, 0.42, open));
            let side = if k % 2 == 0 { -0.45 } else { 0.35 };
            s.put(arp, b + i as f32 * 0.25, c, loud, side);
            s.put(arp, b + i as f32 * 0.25 + 0.75, c, loud - 8.0, -side);
        }
        s.drum(drums, b, 0.25, "X...X...X...X...", -25.0, 0.0, "kick", 1, &|_| kick(0.55));
        s.drum(drums, b, 0.25, if bar == 30 { "....X...X.X.XXXX" } else { "....X.......X..." }, -26.0, 0.0, "snare", 2, &gated_snare);
        s.drum(top, b, 0.25, "..x...x...x...x.", -37.0, 0.2, "open hat", 2, &|v| hat(0.20, v));
        s.drum(top, b, 0.25, if bar < 16 { "x.o.x.o.x.o.x.oo" } else { "xoxoxoxoxoxoxoxo" }, -41.0, -0.25, "hat", 3, &|v| hat(0.05, v));
        if bar % 8 == 7 {
            // the fill falls down the hill, a drum for every step
            for (i, n) in [55.0, 55.0, 50.0, 50.0, 45.0, 45.0, 40.0, 40.0].iter().enumerate() {
                if bar == 7 && i < 4 {
                    continue;
                }
                s.play(top, b + 2.0 + i as f32 * 0.25, -26.0, -0.6 + 0.17 * i as f32, format!("tom {n}"), || tom(*n, 0.42, 0.5));
            }
        }
        if matches!(bar, 0 | 8 | 16 | 24) {
            s.play(top, b, -31.0, 0.0, "crash".into(), || crash(2.4, 1));
        }
    }
    // the last bar is only the heart, whoever else is here, and one breath in the dark
    s.heart(drums, 124.0, 0.62, -24.0);
    s.heart(drums, 126.0, 0.62, -24.0);
    s.play(top, 124.0, -31.0, 0.0, "crash".into(), || crash(2.4, 1));

    // what is under all of it, once The Static has the tape: two notes that should not touch
    s.sing(dread, 0.0, "A2+Bb2+E3:32 | F2+B2+E3:32 | D3+Eb3+A3:32 | E2+F3+B3:32", -36.0, (0.0, 0.5), &JUNO);
    s.close(128.0, 0);

    if !s.recorded {
        moon_boss(&mut s, [pads, arp, bass, drums, top, strs, riff, horns]);
        moon_wreck(&mut s, [lead, arp, strs, dread, wreck, limp, scrap]);
    }
    s.lift(0.0, false);
    s.done()
}

/// The boss's guitar, one letter a sixteenth: a power chord let go, one choked with the heel of
/// the hand.
fn chug(s: &mut Sheet, stem: u8, at: f32, root: f32, row: &str) {
    let cells: Vec<char> = row.chars().collect();
    for (i, c) in cells.iter().enumerate() {
        let run = cells[i + 1..].iter().take_while(|c| **c == '-').count() as f32 + 1.0;
        let (n, held, open, loud) = match c {
            'X' => (root, run * 0.121 - 0.02, 3400.0, -25.0),
            'x' => (root, 0.085, 1500.0, -29.0),
            'o' => (root + 12.0, run * 0.121 - 0.02, 3000.0, -26.0),
            _ => continue,
        };
        s.play(stem, at + i as f32 * 0.25, loud, 0.0, format!("snarl {n} {held:.2} {open}"), || snarl(n, held, open, 50));
    }
}

/// Horns, and the low ones saying the same thing an octave down from the other side.
fn horn(s: &mut Sheet, stem: u8, at: f32, sheet: &str, loud: f32) {
    s.sing(stem, at, sheet, loud, (-0.25, 0.0), &HORN);
    s.sing(stem, at, &down(sheet), loud - 1.5, (0.3, 0.0), &HORN);
}

fn moon_boss(s: &mut Sheet, [pads, arp, bass, drums, top, strs, riff, horns]: [u8; 8]) {
    // twice: "bring BACK, bring BACK, bring back my Bonnie to ..."
    const CALL: &str = "C5:3 A4 | D5:3 B4 | B4 B4 B4:2 | B4:1.5 A4:.5 B4:2";
    horn(s, horns, 0.0, CALL, -25.5);
    horn(s, horns, 16.0, "C5:3 C5 | D5:4 | E5:7 G4", -25.0);
    horn(s, horns, 32.0, CALL, -25.0);
    for (bar, root, row) in [
        (0, 36.0, "X-xxX-xxX-xxX-X-"),
        (1, 38.0, "X-xxX-xxX-xxX-X-"),
        (2, 40.0, "X-x.X-x.X-xxX-xx"),
        (3, 41.0, "X-xxX-x."),
        (4, 33.0, "X-xxX-xxX-xxX-xx"),
        (5, 43.0, "X-xxX-xxX-xxX-x."),
        (6, 40.0, "X-xxX-xxX-xxo-xx"),
        (7, 40.0, "X-----X---X-XxXx"),
        (8, 36.0, "X-xxX-xxX-xxX-X-"),
        (9, 38.0, "X-xxX-xxX-xxX-X-"),
        (10, 40.0, "X-x.X-x.X-xxX-xx"),
        (11, 41.0, "X-xxX-x."),
    ] {
        chug(s, riff, bar as f32 * 4.0, root, row);
    }
    chug(s, riff, 14.0, 43.0, "X-x.X-x.");
    chug(s, riff, 46.0, 43.0, "X-x.X-x.");
    // "...me" is a hole a whole bar wide. Then they all come back in, and they are annoyed
    s.heart(drums, 48.0, 0.62, -22.0);
    s.heart(drums, 50.0, 0.62, -22.0);
    chug(s, riff, 52.0, 40.0, "XxxxXxxxXxxxXxxx");
    chug(s, riff, 56.0, 40.0, "XxxxXxxxXxxxXxxx");
    chug(s, riff, 60.0, 40.0, "X-X-X-X-o-------");
    horn(s, horns, 52.0, "B3:4 | D4:4 | E4:3 G4", -27.0);

    // half as fast and twice as big: the verse, all of it that anyone remembers
    horn(s, horns, 64.0, "E5:2 D5 C5 | D5:2 C5 A4 | G4:2 E4:2 | -:3 G4 | E5:2 D5 C5 | C5:2 B4 C5 | D5:4 | -:3 G4", -24.5);
    for (bar, root) in [(16, 33.0), (17, 41.0), (18, 36.0), (19, 43.0), (20, 33.0), (21, 41.0), (22, 43.0)] {
        chug(s, riff, bar as f32 * 4.0, root, if bar == 19 { "X-------X-----xx" } else { "X-------------xx" });
    }
    chug(s, riff, 92.0, 40.0, "X-----X---X-X-X-");
    s.sing(pads, 64.0, "A2+E3+A3+C4+E4:4 | F2+F3+A3+C4+F4:4 | C3+E3+G3+C4+E4:4 | G2+D3+G3+B3+D4:4 | A2+E3+A3+C4+E4:4 | F2+F3+A3+C4+E4:4 | G2+D3+G3+B3+D4:4 | E2+E3+G#3+B3+D4:4", -38.0, (0.0, 0.62), &JUNO);
    s.sing(strs, 64.0, "C6:4 | A5:4 | G5:2 C6:2 | B5:4 | C6:4 | A5:2 E5:2 | B5:4 | G#5:2 B5:2", -33.0, (-0.45, 0.0), &SECTION);

    // and then the fourth itself, one step further up the wall each time, until there is no wall
    horn(s, horns, 96.0, "G4 C5:3 | A4 D5:3 | B4 E5:3 | C5 F5:3 | D5:.5 G5:1.5 D5:.5 G5:1.5 | E5:.5 G#5:1.5 E5:.5 G#5:1.5 | B5:4 | -:3 G4", -25.0);
    for (bar, root, row) in [
        (24, 36.0, "x-xxX-xxX-xxX-xx"),
        (25, 38.0, "x-xxX-xxX-xxX-xx"),
        (26, 40.0, "x-xxX-xxX-xxX-xx"),
        (27, 41.0, "x-xxX-xxX-xxX-xx"),
        (28, 43.0, "xxX-xxxxxxX-xxxx"),
        (29, 40.0, "xxX-xxxxxxX-xxxx"),
        (30, 40.0, "XxxxXxxxXxxxXxxx"),
    ] {
        chug(s, riff, bar as f32 * 4.0, root, row);
    }
    s.sing(strs, 96.0, "E5:4 | F5:4 | G5:4 | A5:4 | B5:4 | B5:4 | D6:4", -32.5, (-0.45, 0.0), &SECTION);

    const ROOTS: [f32; 32] = [
        36., 38., 28., 29., 33., 31., 28., 28., 36., 38., 28., 29., 0., 28., 28., 28., //
        33., 29., 36., 31., 33., 29., 31., 28., 36., 38., 28., 29., 31., 28., 28., 0.,
    ];
    for bar in 0..32usize {
        let b = bar as f32 * 4.0;
        let mut r = ROOTS[bar];
        let half = (16..24).contains(&bar);
        if r > 0.0 {
            for i in 0..16 {
                if i % 4 == 0 && !half {
                    continue;
                }
                if matches!(bar, 3 | 11) && i == 8 {
                    r = 31.0;
                }
                if half && i % 2 == 1 {
                    continue;
                }
                let loud = if i % 4 == 2 { -27.5 } else { -29.5 };
                let bite = if loud > -28.5 { 0.75 } else { 0.35 };
                let long = if half { 2.0 } else { 1.0 };
                let n = if i >= 14 { r + 12.0 } else { r };
                s.play(bass, b + i as f32 * 0.25, loud, 0.0, format!("bass {n} {long} {bite}"), || synth_bass(n, long * 0.121 - 0.034, bite));
            }
        }
        if bar == 12 {
            continue;
        }
        let (k, sn) = match bar {
            31 => ("X...............", "................"),
            30 => ("X.X.X.X.X.X.X.X.", "o.o.x.x.xxxxXXXX"),
            7 => ("X...X...X...X...", "....X.....X.XXXX"),
            15 => ("X...X...X...X...", "X.X.X.X.X.XXXXXX"),
            23 => ("X.....X...X.X.X.", "........X...X.X."),
            16..=22 => ("X.....X...X.....", "........X......."),
            24..=29 => ("X.x.X.x.X.x.X.x.", "....X.......X..."),
            _ => ("X...X...X...X.x.", "....X.......X..o"),
        };
        s.drum(drums, b, 0.25, k, -23.5, 0.0, "big kick", 1, &|_| kick(0.8));
        s.drum(drums, b, 0.25, sn, -24.0, 0.0, "snare", 2, &gated_snare);
        if bar < 31 {
            s.drum(top, b, 0.25, if half { "x...x...x...x..." } else { "..x...x...x...x." }, -36.0, 0.2, "open hat", 2, &|v| hat(0.20, v));
            s.drum(top, b, 0.25, if half { "..x...x...x...x." } else { "xoxoxoxoxoxoxoxo" }, -40.0, -0.25, "hat", 3, &|v| hat(0.05, v));
        }
        if bar % 4 == 0 || bar == 13 || bar == 31 {
            s.play(top, b, -29.0, 0.0, "crash".into(), || crash(2.4, 1));
        }
        if matches!(bar, 7 | 15 | 23) {
            for (i, n) in [55.0, 55.0, 50.0, 50.0, 45.0, 45.0, 40.0, 40.0].iter().enumerate() {
                s.play(top, b + 2.0 + i as f32 * 0.25, -24.5, -0.6 + 0.17 * i as f32, format!("tom {n}"), || tom(*n, 0.42, 0.5));
            }
        }
        // glass again, for the second half, running
        if (16..31).contains(&bar) {
            let t = match bar {
                16 | 20 => [69., 72., 76., 81.],
                17 | 21 => [69., 72., 77., 81.],
                18 | 24 => [67., 72., 76., 79.],
                19 | 22 | 28 => [67., 71., 74., 79.],
                25 => [69., 74., 77., 81.],
                26 => [67., 71., 76., 79.],
                27 => [69., 72., 77., 84.],
                _ => [68., 71., 76., 80.],
            };
            for i in 0..16 {
                let k = [0, 1, 2, 3, 1, 2, 3, 2, 0, 1, 2, 3, 2, 3, 2, 1][i];
                let n: f32 = t[k];
                let c = s.rec(format!("glass {n} 2000"), || synth_pluck(n, 0.42, 2000.0));
                let side = if k % 2 == 0 { -0.45 } else { 0.35 };
                s.put(arp, b + i as f32 * 0.25, c, if i % 4 == 0 { -32.5 } else { -34.0 }, side);
                s.put(arp, b + i as f32 * 0.25 + 0.75, c, -42.0, -side);
            }
        }
    }
    s.close(128.0, 1);
}

/// The boss is still up, and now The Static has the tape. The machine goes on playing the boss's
/// song and keeps losing its place in it: the riff falls over its own feet, every "BACK" slides
/// off the note it was aiming for, and the horns stick on the last word anybody here knows,
/// "to, to, to, to", like a needle in a scratch. The fourths climb the wall again and every one
/// of them has gone bad. Then it jams. And in the gaps, very small, the music box has gone on
/// without the rest of them, as far as it ever gets.
fn moon_wreck(s: &mut Sheet, [lead, arp, strs, dread, wreck, limp, scrap]: [u8; 7]) {
    s.sing(dread, 0.0, "A2+Bb2+E3:32 | F2+B2+E3:32 | D3+Eb3+A3:32 | E2+F3+B3:28", -36.0, (0.0, 0.5), &JUNO);

    // ---- "bring BACK": they get there, and cannot stay
    horn(s, wreck, 0.0, "C5:1.5 B4:1.5 A4 | D5:1.5 C#5:1.5 B4 | B4:.5 B4:.5 B4:.5 B4:.5 B4:.5 B4:.5 B4 | B4:.5 A4:.5 B4:.5 B4:.5 B4:.5 -:.5 G4", -24.5);
    horn(s, wreck, 16.0, "B4:1.5 Bb4:1.5 Ab4 | C#5:1.5 C5:1.5 Bb4 | Bb4:.5 Bb4:.5 -:.5 Bb4:.5 Bb4:.5 Bb4:.5 Bb4 | Bb4:.5 Ab4:.5 Bb4:.25 Bb4:.25 Bb4:.25 Bb4:.25 Bb4:2", -24.5);
    // and the wall. A fourth and one half step more is a tritone
    horn(s, wreck, 63.0, "G4 | C#5:3 A4 | Eb5:3 B4 | F5:3 C#5 | G5:3 D5 | G#5:1.5 D5:.5 G#5:1.5 D5:.5 | G#5:1.5 E5:.5 G#5:1.5 E5:.5 | A5:2 G#5:2", -24.5);
    for (bar, root, row) in [
        (0, 33.0, "X-xxX-xxX-xxX-xx"),
        (1, 34.0, "X-xxX-xx....X-xx"),
        (2, 40.0, "X-xxX-xxX-x....."),
        (3, 40.0, "....X-xxX-xxX-X-"),
        (4, 32.0, "X-xxX-xxX-xxX-xx"),
        (5, 33.0, "X-x.....X-xxX-xx"),
        (6, 39.0, "X-xxX-xx..xxX-xx"),
        (7, 39.0, "X-----X---------"),
        // it lies down for a while, and groans
        (8, 29.0, "X---------------"),
        (9, 29.0, "......X-------xx"),
        (10, 28.0, "X---------------"),
        (11, 28.0, "......X---x-x-xx"),
        (12, 29.0, "X-----------xxxx"),
        (13, 29.0, "X-------X-----xx"),
        (14, 28.0, "X---------x-x-x-"),
        (15, 28.0, "X-x.X-x.X-xxXxXx"),
        // and gets up
        (16, 38.0, "x-xxX-xxX-xxX-xx"),
        (17, 39.0, "x-xxX-xxX-xxX-xx"),
        (18, 41.0, "x-xxX-xxX-xxX-xx"),
        (19, 43.0, "x-xxX-xxX-xxX-xx"),
        (20, 40.0, "xxX-xxxxxxX-xxxx"),
        (21, 40.0, "xxX-xxxxxxX-xxxx"),
        (22, 40.0, "XxxxXxxxXxxxXxxx"),
        (23, 40.0, "X-X-X-X-o-------"),
    ] {
        chug(s, wreck, bar as f32 * 4.0, root, row);
    }

    // ---- the lonely voice, one line of it, from wherever it has got to
    let line = "G4:2 | A4:2 D5:2 | C5:4 | B4:3 A4 | B4:9";
    let c = s.phrase(lead, 30.0, line, -21.5, -0.12, &|l| singer(l, 0.055, 0.42, 10));
    s.put(lead, 31.5, c, -31.0, 0.65);

    // ---- glass, running, over a floor with holes in it
    #[rustfmt::skip]
    const TONES: [[f32; 4]; 16] = [
        [69., 71., 76., 81.], [69., 71., 76., 81.], [68., 71., 76., 80.], [68., 71., 76., 80.],
        [69., 71., 76., 81.], [69., 72., 76., 81.], [68., 71., 76., 80.], [68., 71., 76., 80.],
        [69., 74., 77., 81.], [69., 74., 79., 81.], [69., 72., 77., 84.], [71., 74., 79., 84.],
        [68., 71., 76., 80.], [68., 71., 76., 80.], [68., 72., 76., 81.], [68., 71., 76., 80.],
    ];
    for (i, t) in TONES.iter().enumerate() {
        for j in 0..16 {
            let k = [0, 1, 2, 3, 1, 2, 3, 2, 0, 1, 2, 3, 2, 3, 2, 1][j];
            let n = t[k];
            let c = s.rec(format!("glass {n} 2000"), || synth_pluck(n, 0.42, 2000.0));
            // (this stem is at less than half once The Static has it)
            s.put(arp, 32.0 + i as f32 * 4.0 + j as f32 * 0.25, c, if j % 4 == 0 { -25.5 } else { -27.5 }, if k % 2 == 0 { -0.45 } else { 0.35 });
        }
    }
    // two notes that should not touch, up where it hurts
    s.sing(strs, 64.0, "A5+B5:4 | B5+C6:4 | A5+B5:4 | B5+C6:4 | G#5+A5:4 | A5+B5:4 | B5+C6:8", -26.0, (0.0, 0.5), &SECTION);

    // ---- whatever is walking has hurt its foot
    for bar in 0..31usize {
        let b = bar as f32 * 4.0;
        let (k, sn, hh) = match bar {
            3 | 7 => ("X.....x...x..x..", "........X....oxX", "x...x...x......."),
            0..=7 => ("X.....x.........", "........X.......", "x...x.x.x...x..."),
            15 => ("X...X...X...X...", "o.o.x.x.xxxxXXXX", "................"),
            8..=14 => ("X.........x.....", if bar % 2 == 1 { "............X..." } else { "................" }, "x..x..x.x..x..x."),
            16..=19 => ("X...X...X...X...", "....X.......X..o", "x.x.x.x.x.x.x.x."),
            20 | 21 => ("X.x.X.x.X.x.X.x.", "....X.......X.X.", "x.x.x.x.x.x.x.x."),
            22 => ("X.x.X.x.X.x.X.x.", "o.o.x.o.x.x.X.x.", "xxxxxxxxxxxxxxxx"),
            23 => ("X...X...X.......", "xxxxXXXXX.......", "................"),
            // jammed
            24 | 26 => ("X..X..X.X..X..X.", "X..X..X.X..X..X.", "................"),
            25 => ("X..X..X.........", "X..X..X.........", "................"),
            27 => ("X..X............", "X..X............", "................"),
            28 => ("X...............", "X...............", "................"),
            _ => ("................", "................", "................"),
        };
        s.drum(limp, b, 0.25, k, -23.0, 0.0, "big kick", 1, &|_| kick(0.8));
        s.drum(limp, b, 0.25, sn, -24.0, 0.0, "snare", 2, &gated_snare);
        s.drum(limp, b, 0.25, hh, -39.0, -0.25, "hat", 3, &|v| hat(0.05, v));
        if matches!(bar, 0 | 8 | 16 | 24) {
            s.play(limp, b, -29.0, 0.0, "crash".into(), || crash(2.4, 1));
        }
    }
    for (bar, root) in [33.0f32, 34.0, 28.0, 28.0, 32.0, 33.0, 39.0, 39.0, 29.0, 29.0, 28.0, 28.0, 29.0, 29.0, 28.0, 28.0, 38.0, 39.0, 29.0, 31.0, 28.0, 28.0, 28.0, 28.0].iter().enumerate() {
        for (at, loud) in [(0.0, -26.0), (1.5, -28.5), (2.5, -28.5)] {
            s.play(limp, bar as f32 * 4.0 + at, loud, 0.0, format!("bass {root} 2 0.75"), || synth_bass(*root, 2.0 * 0.121 - 0.034, 0.75));
        }
    }
    for (bar, row) in [(24, "X--X--X-X--X--X-"), (25, "X--X--X-........"), (26, "X--X--X-X--X--X-"), (27, "X--X------......"), (28, "X-------........")] {
        chug(s, limp, bar as f32 * 4.0, 40.0, row);
        horn(s, limp, bar as f32 * 4.0, ["B4:.75 B4:.75 B4:.5 B4:.75 B4:.75 B4:.5", "B4:.75 B4:.75 B4:.5", "B4:.75 B4:.75 B4:.5 B4:.75 B4:.75 B4:.5", "B4:.75 B4:1.6", "B4:1.6"][bar - 24], -26.0);
    }
    // "bring back, bring back, oh bring back my Bonkie to"
    for e in read("G5 C6:3 | -:4 | A5 D6:3 | B5 B5 B5 B5 | A5 B5:3") {
        let n = e.notes[0];
        s.play(scrap, 101.0 + e.at, -27.0, 0.25, format!("box {n}"), || music_box(n, 1.0));
    }
    s.close(128.0, 2);
}

// ---------------------------------------------------------------------------------------------
// MARS
// ---------------------------------------------------------------------------------------------

/// Angry, on foot. A western that has lost its horse: the hooves go clip, clop, clip, and the
/// fourth one never comes. A man whistles the verse in the harmonic minor over the old Spanish
/// staircase (D, C, B flat, A), which might have been made for it. A baritone guitar has
/// something to say about that. Nobody has written the last bar of either of them.
///
/// The boss brings the posse, the trumpets and the chorus: A up to D, B flat up to E, and by
/// the time it gets to "bring back my Bonnie to" there is only a bell.
const TRUMPET: Player = Player { who: "trumpet", make: |n, secs| brass(n, secs, 1.0, 40), from: 0.55, end: 1.4, join: 0.3, release: 0.10 };

fn mars() -> Song {
    const STEMS: [Stem; 17] = [
        //    name      calm  horde boss  sour  comes in      hall  frail
        stem("wind", 1.00, 0.40, 0.25, 1.00, (0.10, 0.60), 0.15, false),
        stem("hooves", 1.00, 0.55, 0.00, 0.00, (0.30, 0.70), 0.12, false),
        stem("whistle", 1.00, 1.00, 0.00, 0.90, (0.00, 1.00), 0.75, true),
        stem("guitar", 1.00, 1.00, 1.00, 0.55, (0.00, 1.00), 0.30, true),
        stem("bell", 0.80, 1.00, 1.00, 1.00, (0.20, 0.80), 0.70, false),
        stem("toms", 0.00, 1.00, 1.00, 0.00, (0.06, 0.36), 0.10, false),
        stem("bass", 0.00, 1.00, 1.00, 0.00, (0.14, 0.42), 0.00, false),
        stem("jaw harp", 0.00, 1.00, 0.70, 0.00, (0.22, 0.45), 0.08, true),
        stem("strum", 0.00, 1.00, 0.85, 0.00, (0.32, 0.60), 0.08, true),
        stem("kit", 0.00, 1.00, 1.00, 0.00, (0.46, 0.74), 0.06, false),
        stem("posse", 0.00, 1.00, 1.00, 0.00, (0.66, 0.95), 0.25, true),
        stem("riff", 0.00, 0.00, 1.00, 0.00, (0.00, 1.00), 0.06, false),
        stem("horns", 0.00, 0.00, 1.00, 0.00, (0.00, 1.00), 0.30, false),
        stem("dread", 0.00, 0.00, 0.00, 1.00, (0.00, 1.00), 0.50, false),
        // (the last three only ever play when both of them are here)
        stem("wreck", 0.00, 0.00, 0.00, 0.80, (0.00, 1.00), 0.20, true),
        stem("limp", 0.00, 0.00, 0.00, 0.80, (0.00, 1.00), 0.10, false),
        stem("scrap", 0.00, 0.00, 0.00, 1.00, (0.00, 1.00), 0.90, false),
    ];
    let mut s = Sheet::world(Tune::Mars, "Mars", 132.0, 4.0, &STEMS);
    s.song.hall = (2.7, 4600.0);
    s.song.trim = -3.0;
    (s.song.ladder, s.song.rungs) = ladder(2.0 + capo(), true);
    let [wnd, hooves, whis, guitar, toll, toms, bass, jaw, strums, kit, posse, riff, horns, dread, wreck, limp, scrap] = std::array::from_fn(|i| i as u8);

    // ---- the chords: sixteen bars of verse, eight of something kinder, eight of verse ----
    const DM: &[f32] = &[50., 57., 62., 65.];
    const C9: &[f32] = &[48., 52., 58., 62.];
    const BB7: &[f32] = &[46., 53., 57., 62.];
    const A: &[f32] = &[45., 52., 57., 61., 64.];
    const GM6: &[f32] = &[43., 50., 55., 58., 64.];
    const A7: &[f32] = &[45., 52., 55., 61., 64.];
    const F: &[f32] = &[53., 57., 60., 65.];
    const ACS: &[f32] = &[49., 52., 57., 64.];
    const A7B9: &[f32] = &[45., 55., 58., 61., 64.];
    const C: &[f32] = &[48., 55., 60., 64.];
    const GM: &[f32] = &[43., 50., 55., 58., 62.];
    const BB: &[f32] = &[46., 53., 58., 62., 65.];
    #[rustfmt::skip]
    const CHORDS: [(&[f32], f32); 32] = [
        (DM, 38.), (C9, 36.), (BB7, 34.), (A, 33.), (DM, 38.), (GM6, 31.), (A, 33.), (A7, 33.),
        (DM, 38.), (C9, 36.), (F, 41.), (ACS, 37.), (GM6, 31.), (A7B9, 33.), (A7B9, 33.), (A7, 33.),
        (F, 41.), (C, 36.), (GM, 31.), (DM, 38.), (BB, 34.), (F, 41.), (GM, 31.), (A, 33.),
        (DM, 38.), (C9, 36.), (BB7, 34.), (F, 33.), (GM6, 31.), (A7B9, 33.), (A7B9, 33.), (A7, 33.),
    ];

    // ---- the man ----
    for (i, (at, line)) in [
        (0.0f32, "F6:1.5 E6:.5 D6:2 | E6:1.5 D6:.5 Bb5:2 | A5:1.5 F5:2.5"),
        (15.0, "A5 | F6:1.5 E6:.5 D6:2 | D6:1.5 C#6:.5 D6:2 | E6:3.5"),
        (31.0, "A5 | F6:1.5 E6:.5 D6:2 | E6:1.5 D6:.5 Bb5:2 | A5:1.5 F5:2.5"),
        (47.0, "A5 | Bb5:1.5 E6:.5 D6:2 | C#6:1.5 Bb5:.5 C#6:5"),
        (95.0, "A5 | F6:1.5 E6:.5 D6:2 | E6:1.5 D6:.5 Bb5:2 | A5:1.5 F5:2.5"),
        (111.0, "A5 | Bb5:1.5 E6:.5 D6:2 | C#6:1.5 Bb5:.5 C#6:4.5"),
        (127.0, "A5"),
    ]
    .iter()
    .enumerate()
    {
        let c = s.phrase(whis, *at, line, -28.5, 0.18, &|l| whistle(l, 11 + i as u32));
        // the canyon has heard this one before
        s.put(whis, at + 1.5, c, -40.0, -0.7);
    }

    // ---- what the guitar thinks ----
    let mut twangs = |at: f32, sheet: &str, loud: f32| {
        for e in read(sheet) {
            let n = e.notes[0];
            let long = if e.len > 1.2 { 2.2 } else { 1.1 };
            s.play(guitar, at + e.at, loud + if e.at.fract() == 0.0 { 1.0 } else { 0.0 }, -0.3, format!("twang {n} {long}"), || twang(n, long, 3, 1.6));
        }
    };
    // one low string a bar, left to look after itself
    for (bar, (_, root)) in CHORDS.iter().enumerate() {
        if !matches!(bar, 14 | 15 | 30 | 31) && !(16..24).contains(&bar) {
            twangs(bar as f32 * 4.0, &format!("{}:3.5 {}:.5", name(*root + 12.0), name(*root + 12.0)), -30.5);
        }
    }
    twangs(12.0, "-:1 E4:.5 F4:.5 E4:.5 C#4:.5 A3", -30.0);
    twangs(28.0, "-:.5 A3:.5 C#4:.5 E4:.5 G4 F4:.5 E4:.5", -30.0);
    twangs(44.0, "-:1 A4:.5 G4:.5 F4:.5 E4:.5 C#4", -30.0);
    twangs(60.0, "-:1 A3:.5 Bb3:.5 C#4:.5 D4:.5 E4:.5 G4:.5", -29.0);
    twangs(64.0, "C4:1.5 A3:.5 C4 F4 | E4:1.5 D4:.5 C4:2 | Bb3:1.5 C4:.5 D4 G4 | F4:1.5 E4:.5 D4:2 | \
                  D4:1.5 C4:.5 Bb3 D4 | C4:1.5 Bb3:.5 A3:2 | G3 A3 Bb3 D4 | C#4:3.5", -27.5);

    // ---- the rest of the town ----
    for bar in [0.0, 8.0, 16.0, 24.0, 30.0] {
        s.play(toll, bar * 4.0, -31.0, 0.35, "bell".into(), || bell(62.0, 4.2));
    }
    let secs = 128.0 * s.song.beat / SR / 6.0;
    let gust = s.rec("wind".into(), || wind(secs, 260.0, 900.0, 3));
    for i in 0..6 {
        s.put(wnd, i as f32 * 128.0 / 6.0, gust, -42.5, 0.0);
    }
    for bar in 0..32usize {
        let b = bar as f32 * 4.0;
        let (chord, root) = CHORDS[bar];
        // clip, clop, clip.
        s.drum(hooves, b, 0.5, if bar % 4 == 3 { "x.x.x..o" } else { "X.x.x..." }, -31.5, 0.25, "hoof", 4, &hoof);
        s.drum(hooves, b + 0.5, 0.5, if bar % 4 == 3 { "x.x....." } else { "x.x....." }, -33.0, 0.25, "hoof", 4, &hoof);
        if bar == 15 || bar == 31 {
            // nobody moves
            continue;
        }
        // four in the bar and three in the beat: it gallops, it just does not get anywhere
        let row = match bar % 8 {
            7 => "X.xxX.xxXxxxXxxx",
            3 => "X.xxX.xxX.xxX.X.",
            _ => "X.xxX.xxX.xxX.xx",
        };
        for (i, c) in row.chars().enumerate() {
            if c != '.' {
                let n = if bar % 8 == 7 && i >= 8 { 52.0 - ((i - 8) / 2) as f32 * 3.0 } else if i % 4 == 0 { 40.0 } else { 45.0 };
                s.play(toms, b + i as f32 * 0.25, if c == 'X' { -27.0 } else { -31.5 }, if i % 4 == 0 { -0.35 } else { 0.35 }, format!("tom {n}"), || tom(n, 0.30, 0.9));
            }
        }
        for (at, up, loud) in [(0.0, 0.0, -28.0), (1.5, 0.0, -31.0), (2.0, 7.0, -29.0), (3.5, 0.0, -31.0)] {
            let n = root + up;
            s.play(bass, b + at, loud, 0.0, format!("low {n}"), || low_string(n));
        }
        s.drum(jaw, b, 0.25, ["....x.......x.x.", "....x.....x.x..."][bar % 2], -34.0, 0.55, "jaw", 3, &|v| jaw_harp(38.0, 0.32, v));
        for (i, c) in "D.duD.duD.duD.du".chars().enumerate() {
            let (down, choke, loud) = match c {
                'D' => (true, i % 8 != 0, if i % 8 == 4 { -32.0 } else { -34.0 }),
                'd' => (true, true, -38.0),
                'u' => (false, true, -37.0),
                _ => continue,
            };
            let secs = if choke { 0.16 } else { 0.5 };
            s.play(strums, b + i as f32 * 0.25, loud, 0.0, format!("strum {chord:?} {down} {choke}"), || strum(chord, secs, down, choke, 60));
        }
        s.drum(kit, b, 0.25, "X.......X.......", -27.0, 0.0, "kick", 1, &|_| kick(0.35));
        s.drum(kit, b, 0.25, if bar % 8 == 7 { "o.xoX.xoXxxxXxxx" } else { "o.xoX.xoo.xoX.xo" }, -38.0, 0.1, "brush", 4, &brush);
        s.drum(kit, b, 0.25, "..x...x...x...x.", -41.0, -0.4, "jingle", 2, &|v| hat(0.10, 7 + v));
    }

    // ---- the posse, once there is one ----
    let blow = |s: &mut Sheet, at: f32, sheet: &str, loud: f32| s.sing(posse, at, sheet, loud, (-0.15, 0.55), &TRUMPET);
    for at in [12.0, 28.0, 44.0] {
        blow(&mut s, at, "A4+C#5:.4 -:.35 A4+C#5:.2 A4+C#5:.3 -:.25 A4+C#5:.6", -33.0);
    }
    blow(&mut s, 64.0, "A4+C5:4 | G4+C5:4 | G4+Bb4:4 | F4+A4:4 | F4+Bb4:4 | F4+A4:4 | G4+Bb4:3 D5+Bb4 | C#5+E5:3", -36.0);
    blow(&mut s, 95.0, "F4+A4 | D5+F5:1.5 C5+E5:.5 Bb4+D5:2 | C5+E5:1.5 Bb4+D5:.5 G4+Bb4:2 | F4+A4:1.5 D4+F4:2 -:.5 | -:3 F4+A4 | \
                        G4+Bb4:1.5 C5+E5:.5 Bb4+D5:2 | A4+C#5:1.5 G4+Bb4:.5 A4+C#5:5", -31.5);
    for (i, at) in [29.0f32, 31.0, 61.0, 62.0, 63.0, 69.0, 71.0, 77.0, 79.0, 85.0, 87.0, 93.0, 94.0].iter().enumerate() {
        s.play(posse, *at, -31.5, 0.0, format!("hah {}", i % 2), || shout(if i % 2 == 0 { 57.0 } else { 54.0 }, i as u32 % 2));
    }
    for at in [0.0, 32.0, 60.0, 64.0, 96.0] {
        // it takes a sixth of a second to get to the crack
        s.play_late(posse, at, -0.165, -32.0, -0.5, "whip".into(), whip);
    }
    s.sing(dread, 0.0, "D2+Eb3+A3:32 | A2+Bb2+E3:32 | D2+C#3+F3:32 | A2+Bb2+G3:32", -36.0, (0.0, 0.5), &JUNO);
    s.close(128.0, 0);

    if !s.recorded {
        mars_boss(&mut s, [guitar, toll, toms, bass, jaw, strums, kit, posse, riff, horns]);
        mars_wreck(&mut s, [wnd, guitar, toll, dread, wreck, limp, scrap]);
    }
    s.lift(2.0, true);
    s.done()
}

/// The name of a note, for the odd line that has to be worked out.
fn name(note: f32) -> String {
    let n = note as i32;
    format!("{}{}", ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"][n.rem_euclid(12) as usize], n / 12 - 1)
}

/// Trumpets, and the same an octave down for whoever has run out of lip.
fn trumpets(s: &mut Sheet, stem: u8, at: f32, sheet: &str, loud: f32) {
    s.sing(stem, at, sheet, loud, (-0.25, 0.0), &TRUMPET);
    s.sing(stem, at, &down(sheet), loud - 1.0, (0.3, 0.0), &TRUMPET);
}

/// The gallop as the boss's guitar plays it: one letter a sixteenth, `X` let go and `x` choked.
fn gallop(s: &mut Sheet, stem: u8, at: f32, root: f32, row: &str) {
    for (i, c) in row.chars().enumerate() {
        let (held, open, loud) = match c {
            'X' => (0.20, 3600.0, -26.0),
            'x' => (0.085, 1700.0, -29.5),
            _ => continue,
        };
        s.play(stem, at + i as f32 * 0.25, loud, 0.0, format!("snarl {root} {held:.2} {open}"), || snarl(root, held, open, 50));
    }
}

fn mars_boss(s: &mut Sheet, [guitar, toll, toms, bass, jaw, strums, kit, posse, riff, horns]: [u8; 10]) {
    // "bring BACK, bring BACK, bring back my Bonnie to me, to me"
    const CALL: &str = "D5:3 Bb4 | E5:3 C#5 | C#5 C#5 C#5:2 | C#5:1.5 Bb4:.5 C#5:2";
    trumpets(s, horns, 0.0, CALL, -25.5);
    trumpets(s, horns, 16.0, "D5:3 E5 | F5:4 | E5:1.5 F5:.5 E5 D5 | C#5:3 A4", -25.5);
    trumpets(s, horns, 32.0, CALL, -25.0);
    // bar thirteen: a bell, and some wind. Then a man with a jaw harp, who had not been told
    for at in [0.0, 16.0, 32.0, 48.0, 64.0, 72.0, 80.0, 88.0, 124.0] {
        s.play(toll, at, if at == 48.0 || at == 124.0 { -24.0 } else { -30.0 }, 0.3, "bell".into(), || bell(62.0, 4.2));
    }
    for (i, at) in [52.0f32, 52.75, 53.5, 54.0, 54.75, 55.0].iter().enumerate() {
        s.play(jaw, *at, -27.0, 0.2, format!("jaw {}", i % 3), || jaw_harp(38.0, 0.32, i as u32 % 3));
    }
    for (i, at) in [10.0f32, 11.0, 24.0, 25.0, 26.0, 27.0, 29.0, 31.0, 42.0, 43.0, 56.0, 57.0, 58.0, 59.0, 60.0, 61.0, 62.0, 62.5, 63.0, 63.5, 112.0, 113.0, 114.0, 115.0, 116.0, 117.0, 118.0, 119.0].iter().enumerate() {
        s.play(posse, *at, -29.0, 0.0, format!("hah {}", i % 2), || shout(if i % 2 == 0 { 57.0 } else { 54.0 }, i as u32 % 2));
    }
    // twenty paces: the guitar says the verse, low, while everybody watches everybody's hands
    for e in read("F4:1.5 E4:.5 D4:2 | E4:1.5 D4:.5 Bb3:2 | A3:1.5 F3:2.5 | -:3 A3 | F4:1.5 E4:.5 D4:2 | D4:1.5 C#4:.5 D4:2 | E4:4 | -:4") {
        let n = e.notes[0];
        let long = if e.len > 1.2 { 2.2 } else { 1.1 };
        s.play(guitar, 64.0 + e.at, -24.5, -0.2, format!("twang {n} {long}"), || twang(n, long, 3, 1.6));
        s.play(guitar, 64.0 + e.at + 0.02, -28.0, 0.5, format!("twang {} {long}", n - 12.0), || twang(n - 12.0, long, 3, 1.6));
    }
    s.sing(horns, 64.0, "A4+D5:4 | G4+C5:4 | F4+Bb4:4 | E4+A4:4 | A4+D5:4 | Bb4+D5:4 | A4+C#5:4 | G4+C#5:3", -34.0, (0.0, 0.6), &SECTION);
    // and then, all at once, everybody draws
    trumpets(s, horns, 96.0, "A4 D5:3 | Bb4 Eb5:3 | C5 F5:3 | D5 G5:3 | E5:.5 A5:1.5 E5:.5 A5:1.5 | F5:.5 Bb5:1.5 F5:.5 Bb5:1.5 | A5:4 | -:3 A4", -25.0);
    for at in [0.0, 32.0, 56.0, 64.0, 96.0] {
        let c = s.rec("whip".into(), whip);
        s.put_late(posse, at, -0.165, c, -29.0, -0.5);
    }

    const DM: &[f32] = &[50., 57., 62., 65.];
    const C: &[f32] = &[48., 55., 58., 64.];
    const A: &[f32] = &[45., 52., 57., 61., 64.];
    const BB: &[f32] = &[46., 53., 58., 62., 65.];
    const GM: &[f32] = &[43., 50., 55., 58., 62.];
    const EB: &[f32] = &[51., 58., 63., 67.];
    const F: &[f32] = &[53., 57., 60., 65.];
    #[rustfmt::skip]
    const CHORDS: [(&[f32], f32); 32] = [
        (DM, 38.), (C, 36.), (A, 33.), (A, 33.), (DM, 38.), (BB, 34.), (GM, 31.), (A, 33.),
        (DM, 38.), (C, 36.), (A, 33.), (A, 33.), (DM, 0.), (DM, 0.), (A, 33.), (A, 33.),
        (DM, 38.), (C, 36.), (BB, 34.), (A, 33.), (DM, 38.), (GM, 31.), (A, 33.), (A, 33.),
        (DM, 38.), (EB, 39.), (F, 41.), (GM, 31.), (A, 33.), (BB, 34.), (A, 33.), (A, 0.),
    ];
    for (bar, (chord, root)) in CHORDS.into_iter().enumerate() {
        let b = bar as f32 * 4.0;
        if root == 0.0 {
            continue;
        }
        let duel = (16..24).contains(&bar);
        const ROW: &str = "X.xxX.xxX.xxX.xx";
        if !duel {
            gallop(s, riff, b, root, ROW);
        }
        for (i, c) in ROW.chars().enumerate() {
            if c == '.' {
                continue;
            }
            let hard = i % 4 == 0;
            let at = b + i as f32 * 0.25;
            let n = if hard { 40.0 } else { 45.0 };
            let roll = matches!(bar, 7 | 15 | 23 | 30) && i >= 8;
            let n = if roll { 52.0 - ((i - 8) / 2) as f32 * 3.0 } else { n };
            s.play(toms, at, if hard { -25.5 } else { -30.0 } - if duel { 3.0 } else { 0.0 }, if hard { -0.35 } else { 0.35 }, format!("tom {n}"), || tom(n, 0.30, 0.9));
            if !duel || i % 8 == 0 {
                s.play(bass, at, if hard { -27.5 } else { -31.0 }, 0.0, format!("low {root}"), || low_string(root));
            }
        }
        for (i, c) in "D.duD.duD.duD.du".chars().enumerate() {
            let (down, choke, loud) = match c {
                'D' => (true, i % 8 != 0, if i % 8 == 4 { -33.0 } else { -35.0 }),
                'd' => (true, true, -38.5),
                'u' => (false, true, -37.5),
                _ => continue,
            };
            let secs = if choke { 0.16 } else { 0.5 };
            s.play(strums, b + i as f32 * 0.25, loud, 0.0, format!("strum {chord:?} {down} {choke}"), || strum(chord, secs, down, choke, 60));
        }
        let (k, sn) = match bar {
            7 | 15 | 23 => ("X...X...X...X...", "o.xoX.xoXxxxXXXX"),
            30 => ("X.X.X.X.X.X.X.X.", "XxxxXxxxXXXXXXXX"),
            16..=22 => ("X.......X.......", "o..oX..oo..oX..o"),
            _ => ("X.....x.X.....x.", "o.xoX.xoo.xoX.xo"),
        };
        s.drum(kit, b, 0.25, k, -24.5, 0.0, "big kick", 1, &|_| kick(0.65));
        s.drum(kit, b, 0.25, sn, -35.0, 0.1, "brush", 4, &brush);
        if !duel {
            s.drum(kit, b, 0.25, "....X.......X...", -26.5, 0.0, "snare", 2, &gated_snare);
        }
        if bar % 4 == 0 {
            s.play(kit, b, -30.0, 0.0, "crash".into(), || crash(2.0, 3));
        }
    }
    s.close(128.0, 1);
}

/// The boss, and The Static as well. It is noon, and the bell has been striking for some time.
/// The gallop has gone lame, the trumpets cannot hold on to a "BACK", and the word they get
/// stuck on is the same as everywhere. The man with the guitar plays on for whoever is left to
/// be shot; the posse shouts in the wrong places. Then it jams, and the one who is still
/// whistling is a long way off.
fn mars_wreck(s: &mut Sheet, [wnd, guitar, toll, dread, wreck, limp, scrap]: [u8; 7]) {
    s.sing(dread, 0.0, "D2+Eb3+A3:32 | A2+Bb2+E3:32 | D2+Eb3+Ab3:32 | A2+Bb2+C#4:28", -37.0, (0.0, 0.5), &JUNO);
    let gust = s.rec("wind".into(), || wind(9.7, 260.0, 900.0, 3));
    for i in 0..6 {
        s.put(wnd, i as f32 * 128.0 / 6.0, gust, -42.5, 0.0);
    }
    // every bar, like a clock that has lost count
    for bar in 0..32 {
        let loud = match bar {
            16..=23 if bar % 2 == 1 => continue,
            31 => -23.0,
            24..=30 => -27.0,
            _ => -29.0,
        };
        s.play(toll, bar as f32 * 4.0, loud, 0.3, "bell".into(), || bell(62.0, 4.2));
    }

    // ---- "bring BACK"
    trumpets(s, wreck, 0.0, "D5:1.5 C#5:1.5 Bb4 | E5:1.5 Eb5:1.5 C#5 | C#5:.5 C#5:.5 C#5:.5 C#5:.5 C#5:.5 C#5:.5 C#5 | C#5:.5 Bb4:.5 C#5:.5 C#5:.5 C#5:.5 -:.5 A4", -25.0);
    trumpets(s, wreck, 16.0, "C#5:1.5 C5:1.5 A4 | Eb5:1.5 D5:1.5 C5 | C5:.5 C5:.5 -:.5 C5:.5 C5:.5 C5:.5 C5 | C5:.5 A4:.5 C5:.25 C5:.25 C5:.25 C5:.25 C5:2", -25.0);
    trumpets(s, wreck, 63.0, "A4 | Eb5:3 Bb4 | E5:3 C5 | F#5:3 D5 | Ab5:3 E5 | Bb5:1.5 E5:.5 Bb5:1.5 E5:.5 | Bb5:1.5 F5:.5 Bb5:1.5 F5:.5 | B5:2 Bb5:2", -25.0);
    for (bar, root, row) in [
        (0, 38.0, "X.xxX.xxX.xxX.xx"),
        (1, 39.0, "X.xxX.xx....X.xx"),
        (2, 33.0, "X.xxX.xxX......."),
        (3, 33.0, "....X.xxX.xxX.X."),
        (4, 37.0, "X.xxX.xxX.xxX.xx"),
        (5, 38.0, "X.x.....X.xxX.xx"),
        (6, 32.0, "X.xxX.xx..xxX.xx"),
        (7, 32.0, "X.....X........."),
        (16, 38.0, "X.xxX.xxX.xxX.xx"),
        (17, 39.0, "X.xxX.xxX.xxX.xx"),
        (18, 41.0, "X.xxX.xxX.xxX.xx"),
        (19, 43.0, "X.xxX.xxX.xxX.xx"),
        (20, 33.0, "X.xxX.xxX.xxX.xx"),
        (21, 34.0, "X.xxX.xxX.xxX.xx"),
        (22, 33.0, "XxxxXxxxXxxxXxxx"),
        (23, 33.0, "X.X.X.X.X......."),
    ] {
        gallop(s, wreck, bar as f32 * 4.0, root, row);
    }

    // ---- the man with the guitar. (Half of this is lost on the way: he was never close)
    for e in read("F4:1.5 E4:.5 D4:2 | E4:1.5 Eb4:.5 Bb3:2 | A3:1.5 F3:1.5 Eb3 | -:3 A3 | F4:1.5 E4:.5 Eb4:2 | D4:1.5 C#4:.5 C4:2 | Bb3:1.5 A3:.5 Ab3:2 | A3:4") {
        let n = e.notes[0];
        let long = if e.len > 1.2 { 2.2 } else { 1.1 };
        s.play(guitar, 32.0 + e.at, -18.5, -0.2, format!("twang {n} {long}"), || twang(n, long, 3, 1.6));
        s.play(guitar, 32.0 + e.at + 0.02, -22.0, 0.5, format!("twang {} {long}", n - 12.0), || twang(n - 12.0, long, 3, 1.6));
    }
    for (i, at) in [36.0f32, 36.75, 37.5, 44.0, 44.75, 45.5, 46.25, 52.0, 52.75, 58.0, 58.5, 59.25].iter().enumerate() {
        s.play(wreck, *at, -27.5, 0.2, format!("jaw {}", i % 3), || jaw_harp(38.0, 0.32, i as u32 % 3));
    }
    for (i, at) in [6.5f32, 13.5, 22.5, 29.0, 35.5, 47.5, 55.0, 64.5, 69.5, 74.5, 77.0, 79.5, 80.5, 82.5, 84.5, 86.5, 88.0, 89.0, 90.0, 91.0].iter().enumerate() {
        s.play(wreck, *at, -29.0, if i % 2 == 0 { -0.3 } else { 0.4 }, format!("hah {}", i % 2), || shout(if i % 2 == 0 { 57.0 } else { 54.0 }, i as u32 % 2));
    }

    // ---- a horse with three legs, and the drum with nobody on it
    for bar in 0..31usize {
        let b = bar as f32 * 4.0;
        let (t, k, sn) = match bar {
            7 => ("X.xxX...XxxxXxxx", "X.......X.......", "........X..oxoxX"),
            0..=6 => ("X.xxX...X.xx....", "X.......X.......", "....x.......X..."),
            15 => ("X.xxX.xxXxxxXxxx", "X...X...X...X...", "o.o.x.x.xxxxXXXX"),
            8..=14 => ("X..x........X..x", "X...............", if bar % 2 == 1 { "............x..." } else { "................" }),
            16..=21 => ("X.xxX.xxX.xxX.xx", "X...X...X...X...", "....X..o....X.oo"),
            22 => ("XxxxXxxxXxxxXxxx", "X.x.X.x.X.x.X.x.", "o.o.x.o.x.x.X.x."),
            23 => ("X.X.X.X.X.......", "X...X...X.......", "xxxxXXXXX......."),
            24 | 26 => ("X..X..X.X..X..X.", "X..X..X.X..X..X.", "X..X..X.X..X..X."),
            25 => ("X..X..X.........", "X..X..X.........", "X..X..X........."),
            27 => ("X..X............", "X..X............", "X..X............"),
            28 => ("X...............", "X...............", "X..............."),
            _ => ("................", "................", "................"),
        };
        for (i, c) in t.chars().enumerate().filter(|(_, c)| *c != '.') {
            let n = if matches!(bar, 7 | 15) && i >= 8 { 52.0 - ((i - 8) / 2) as f32 * 3.0 } else if i % 4 == 0 { 40.0 } else { 45.0 };
            s.play(limp, b + i as f32 * 0.25, if c == 'X' { -25.0 } else { -29.5 }, if i % 4 == 0 { -0.35 } else { 0.35 }, format!("tom {n}"), || tom(n, 0.30, 0.9));
        }
        s.drum(limp, b, 0.25, k, -23.5, 0.0, "big kick", 1, &|_| kick(0.65));
        s.drum(limp, b, 0.25, sn, -26.0, 0.0, "snare", 2, &gated_snare);
        if matches!(bar, 0 | 8 | 16 | 24) {
            s.play(limp, b, -30.0, 0.0, "crash".into(), || crash(2.0, 3));
        }
    }
    for (bar, root) in [38.0f32, 39.0, 33.0, 33.0, 37.0, 38.0, 32.0, 32.0, 33.0, 33.0, 34.0, 34.0, 33.0, 33.0, 32.0, 33.0, 38.0, 39.0, 41.0, 31.0, 33.0, 34.0, 33.0, 33.0].iter().enumerate() {
        for (at, loud) in [(0.0, -26.5), (2.0, -29.0)] {
            s.play(limp, bar as f32 * 4.0 + at, loud, 0.0, format!("low {root}"), || low_string(*root));
        }
    }
    for (bar, row, call) in [
        (24, "X..X..X.X..X..X.", "C#5:.75 C#5:.75 C#5:.5 C#5:.75 C#5:.75 C#5:.5"),
        (25, "X..X..X.........", "C#5:.75 C#5:.75 C#5:.5"),
        (26, "X..X..X.X..X..X.", "C#5:.75 C#5:.75 C#5:.5 C#5:.75 C#5:.75 C#5:.5"),
        (27, "X..X............", "C#5:.75 C#5:1.6"),
        (28, "X...............", "C#5:1.6"),
    ] {
        gallop(s, limp, bar as f32 * 4.0, 33.0, row);
        trumpets(s, limp, bar as f32 * 4.0, call, -26.5);
    }
    // "bring back, bring back, oh bring back my Bonkie to". Then the bell, and it is noon again
    for (at, line) in [(101.0f32, "A5 D6:2.6"), (109.0, "Bb5 E6:2.6"), (113.0, "C#6 C#6 C#6 C#6:.9 | Bb5 C#6:3.4")] {
        s.phrase(scrap, at, line, -26.5, 0.35, &|l| whistle(l, 19));
    }
    s.close(128.0, 2);
}

// ---------------------------------------------------------------------------------------------
// THE DARK MOON
// ---------------------------------------------------------------------------------------------

/// Afraid. The same music box, found in a cellar, and the rust has got at it. It has lost the
/// tooth that plays C, which is the note nobody here can sing: wherever it should come, the pin
/// goes round and there is a tick. A choir hums chords that slide a half step sideways instead
/// of going anywhere, and a heart counts.
///
/// And then it all stops. Five times in the minute the box, the choir, the wind and the heart
/// hold their breath together, for as long as we dared, and in each hole there is one small
/// thing, which is never the thing you were waiting for. The longest is where "me" should be.
///
/// The horde brings the low strings, and the boss brings the organ: "bring BACK" as a chorale,
/// then as a toccata with the verse stamped out underneath in the pedals.
const HUM: Player = Player { who: "hum", make: |n, secs| choir(n, secs, &OO, &OO, 70), from: 1.3, end: 3.6, join: 0.6, release: 1.3 };
const WAIL: Player = Player { who: "wail", make: |n, secs| choir(n, secs, &OH, &AH, 71), from: 1.3, end: 3.0, join: 0.5, release: 0.5 };
const PIPES: Player = Player { who: "pipes", make: |n, secs| organ(n, secs, 0.8, 72), from: 0.5, end: 1.7, join: 0.3, release: 0.22 };

/// Turn the handle of that box for as long as it takes to say this much.
fn grind(s: &mut Sheet, stem: u8, at: f32, sheet: &str, loud: f32) {
    for (i, e) in read(sheet).iter().enumerate() {
        let n = e.notes[0];
        let late = human(at + e.at, 26.0);
        if n as i32 % 12 == 0 {
            s.put_dead(stem, at + e.at, late, i as u32 % 3, loud - 7.0);
        } else {
            let c = s.rec(format!("rusty {n}"), || rusty_box(n));
            s.put_late(stem, at + e.at, late, c, loud, ((n - 80.0) / 14.0).clamp(-0.6, 0.6));
        }
    }
}

fn dark_moon() -> Song {
    const STEMS: [Stem; 16] = [
        //    name     calm  horde boss  sour  comes in      hall  frail
        stem("box", 1.00, 0.85, 0.00, 0.90, (0.00, 1.00), 1.00, true),
        stem("hum", 1.00, 0.80, 0.35, 0.90, (0.20, 0.80), 0.70, false),
        stem("heart", 1.00, 0.00, 0.00, 0.00, (0.45, 0.75), 0.15, false),
        stem("cellar", 1.00, 0.50, 0.30, 1.00, (0.10, 0.60), 0.90, false),
        stem("bows", 0.00, 1.00, 1.00, 0.00, (0.06, 0.38), 0.25, true),
        stem("low", 0.00, 1.00, 0.60, 0.30, (0.16, 0.48), 0.20, false),
        stem("clock", 0.00, 1.00, 0.70, 0.50, (0.30, 0.55), 0.20, true),
        stem("drums", 0.00, 1.00, 1.00, 0.00, (0.42, 0.72), 0.20, false),
        stem("horns", 0.00, 1.00, 0.80, 0.00, (0.68, 0.95), 0.40, true),
        stem("bell", 0.55, 1.00, 1.00, 1.00, (0.30, 0.80), 0.80, false),
        stem("pipes", 0.00, 0.00, 1.00, 0.00, (0.00, 1.00), 0.45, false),
        stem("wail", 0.00, 0.00, 1.00, 0.00, (0.00, 1.00), 0.45, false),
        stem("dread", 0.00, 0.00, 0.00, 1.00, (0.00, 1.00), 0.60, false),
        // (the last three only ever play when both of them are here)
        stem("wreck", 0.00, 0.00, 0.00, 0.75, (0.00, 1.00), 0.45, true),
        stem("limp", 0.00, 0.00, 0.00, 0.75, (0.00, 1.00), 0.25, false),
        stem("scrap", 0.00, 0.00, 0.00, 1.00, (0.00, 1.00), 1.00, false),
    ];
    // (where the fight is a recording it goes twice as fast as this, exactly)
    let fight = bank().label("fight_dark", 0).and_then(|l| l.bpm).map(|b| b / 2.0);
    let mut s = Sheet::world(Tune::DarkMoon, "the Dark Moon", fight.unwrap_or(72.0), 3.0, &STEMS);
    s.song.hall = (5.6, 2600.0);
    s.song.trim = -2.0;
    (s.song.ladder, s.song.rungs) = ladder(capo(), true);
    let [bx, hums, heart, cellar, bows, lows, ticks, drums, horns, toll, pipes, wail, dread, wreck, limp, scrap] = std::array::from_fn(|i| i as u8);

    // ---- the box ----
    grind(&mut s, bx, 0.0, "Eb6 D6 C6 | D6 C6 Ab5 | G5 Eb5:2", -27.5);
    grind(&mut s, bx, 17.0, "G5 | Eb6 D6 C6 | C6 B5 C6 | D6:3", -27.5);
    // the third line never comes. One of its pins does
    grind(&mut s, bx, 33.0, "C6", -26.0);
    grind(&mut s, bx, 35.0, "G5 | Ab5 D6 C6 | B5 Ab5 B5 | C6", -27.5);
    // it has got stuck, on the note before the one it has not got, and somebody goes on winding
    grind(&mut s, bx, 48.0, "B5:3 | C6:3 | B5:2 C6 | B5 C6 B5 | C6 B5", -30.0);
    grind(&mut s, bx, 66.0, "Ab5 B5 C6 | -:2 G5", -28.5);

    // ---- the choir: nobody moves more than a step, and never the one you would like. What
    // they stop on is always a question ----
    const CUT: Player = Player { release: 0.55, ..HUM };
    s.sing(hums, 6.0, "Ab2+G3+C4+Eb4:3 | Db3+Ab3+C4+F4:3", -39.0, (0.0, 0.6), &HUM);
    s.sing(hums, 12.0, "Ab2+Ab3+B3+Eb4:2", -39.0, (0.0, 0.6), &CUT);
    s.sing(hums, 21.0, "Ab2+Eb3+C4 Ab2+Eb3+B3 Ab2+Eb3+C4 | G2+D3+B3+D4:3", -39.0, (0.0, 0.6), &HUM);
    s.sing(hums, 27.0, "G2+F3+Ab3+B3:3", -39.0, (0.0, 0.6), &CUT);
    s.sing(hums, 36.0, "F2+D3+Ab3+C4:3", -39.0, (0.0, 0.6), &HUM);
    s.sing(hums, 39.0, "G2+F3+Ab3+B3:2.7", -36.5, (0.0, 0.6), &CUT);
    // the floor goes down a half step a bar, and they all lean over to look
    for (i, chord) in ["C3+G3+C4+Eb4:3", "B2+Ab3+B3+Eb4:3", "Bb2+G3+Bb3+Eb4:3", "A2+F#3+C4+Eb4:3"].iter().enumerate() {
        s.sing(hums, 48.0 + 3.0 * i as f32, chord, -40.5 + 1.2 * i as f32, (0.0, 0.6), &HUM);
    }
    s.sing(hums, 60.0, "Ab2+F3+Ab3+C4:2", -35.5, (0.0, 0.6), &CUT);

    // ---- and here is where they all stop ----
    s.hush(&[(14.0, 17.0), (30.0, 35.0), (41.7, 48.0), (62.0, 66.0), (68.4, 71.0)]);

    // ---- the heart. It starts with a jump, and it stops before you do ----
    for (from, to) in [(0, 14), (18, 30), (36, 42)] {
        for beat in from..to {
            s.heart(heart, beat as f32, 0.40, if beat == from { -26.5 } else if beat % 3 == 0 { -29.0 } else { -31.5 });
        }
    }
    // and once it runs away: from a walk to a sprint in fifteen seconds, and then not at all
    let (mut at, mut gap) = (48.0, 1.0);
    while at < 61.8 {
        s.heart(heart, at, 0.40 * gap, -31.0 + 6.0 * (at - 48.0) / 14.0);
        at += gap;
        gap *= 0.965;
    }

    // ---- the cellar. The wind comes up under a line and has gone before the end of it ----
    let gust = s.rec("gust".into(), gust);
    s.put(cellar, 1.0, gust, -43.0, 0.0);
    s.put(cellar, 18.0, gust, -43.0, 0.0);
    for (at, beats) in [(35.0, 6.4), (55.0, 6.6)] {
        // (it is still rising when the door shuts)
        s.hold(cellar, at, beats, 0.35, gust, -41.0, 0.0);
    }
    // water, where nobody hears it, and three times where nobody hears anything else
    for (i, at) in [4.4f32, 10.1, 22.9, 28.2, 50.8, 57.3].iter().enumerate() {
        let v = i as u32 % 3;
        s.play(cellar, *at, -39.0 - (i * 5 % 4) as f32, [-0.8, 0.7, -0.3, 0.5][i % 4], format!("drip {v}"), || drip(v));
    }
    for (v, at) in [(0, 15.5f32), (1, 44.8), (2, 64.3)] {
        s.play(cellar, at, -36.0, [-0.5, 0.35, 0.6][v as usize], format!("drip {v}"), || drip(v));
    }
    for bar in [0.0, 16.0] {
        s.play(toll, bar * 3.0, -33.0, -0.3, "bell".into(), || bell(48.0, 5.0));
    }

    // ---- and what comes up the stairs ----
    #[rustfmt::skip]
    const FIGURES: [[f32; 4]; 24] = [
        [48., 55., 60., 63.], [48., 53., 56., 62.], [44., 51., 55., 60.], [49., 53., 56., 60.],
        [44., 51., 56., 59.], [43., 51., 55., 60.], [51., 55., 60., 63.], [44., 51., 56., 60.],
        [43., 50., 55., 59.], [43., 53., 56., 59.], [44., 53., 56., 60.], [49., 53., 56., 59.],
        [41., 50., 56., 60.], [43., 53., 56., 59.], [44., 51., 55., 60.], [41., 49., 56., 61.],
        [48., 55., 60., 63.], [47., 51., 56., 59.], [46., 51., 55., 58.], [45., 51., 54., 60.],
        [44., 53., 56., 60.], [43., 53., 56., 59.], [43., 53., 55., 60.], [43., 53., 56., 59.],
    ];
    for (bar, f) in FIGURES.iter().enumerate() {
        saw_away(&mut s, bows, bar as f32 * 3.0, f, 0.0);
        s.sing(lows, bar as f32 * 3.0, &format!("{}:2.8", name(f[0] - 12.0)), -30.5, (0.0, 0.0), &SECTION);
        s.drum(ticks, bar as f32 * 3.0, 0.5, "xoxoxo", -36.0, 0.4, "clock", 2, &clock);
        let b = bar as f32 * 3.0;
        let (big, small) = if matches!(bar % 4, 1 | 3) { (43.0, 36.0) } else { (36.0, 43.0) };
        s.play(drums, b, -24.5, -0.2, format!("kettle {big}"), || timpani(big));
        for (at, loud) in if bar % 4 == 3 { vec![(1.5, -29.0), (2.0, -28.0), (2.25, -29.0), (2.5, -27.0), (2.75, -25.5)] } else { vec![(1.5, -29.5), (2.5, -28.0)] } {
            s.play(drums, b + at, loud, 0.2, format!("kettle {small}"), || timpani(small));
        }
        if bar % 2 == 0 {
            s.play(drums, b, -28.0, 0.0, "deep".into(), || tom(31.0, 0.7, 0.5));
        }
    }
    // a sigh, every time the box has nothing to say
    for (bar, sheet) in [(2, "Eb4:3 | Db4:3"), (10, "C4:3 | B3:3"), (14, "Eb4:3 | Db4:3"), (18, "Eb4:3 | C4:3"), (22, "C4:3 | B3:3")] {
        s.sing(horns, bar as f32 * 3.0, sheet, -29.5, (-0.3, 0.0), &HORN);
        s.sing(horns, bar as f32 * 3.0, &down(sheet), -29.5, (0.3, 0.0), &HORN);
    }
    s.sing(dread, 0.0, "C2+Db3+G3:18 | B2+C3+F#3:18 | C2+Db3+Ab3:18 | B2+C3+G3:18", -38.0, (0.0, 0.5), &JUNO);
    s.close(72.0, 0);

    if !s.recorded {
        dark_boss(&mut s, [heart, bows, lows, ticks, drums, toll, pipes, wail, bx]);
        dark_wreck(&mut s, [hums, cellar, ticks, toll, dread, wreck, limp, scrap]);
    }
    s.lift(0.0, true);
    s.done()
}

/// Six strokes up and six back over one chord, low strings, all night.
fn saw_away(s: &mut Sheet, stem: u8, at: f32, f: &[f32; 4], loud: f32) {
    for (i, k) in [0usize, 1, 2, 1, 3, 1, 0, 1, 2, 1, 3, 2].iter().enumerate() {
        let n = f[*k];
        let push = if i % 6 == 0 { 0.0 } else if i % 3 == 0 { -2.5 } else { -5.5 };
        s.play(stem, at + i as f32 * 0.25, -28.0 + push + loud, 0.0, format!("bow {n}"), || spiccato(n, 0.10, 80));
    }
}

fn dark_boss(s: &mut Sheet, [heart, bows, lows, ticks, drums, toll, pipes, wail, bx]: [u8; 9]) {
    const CHORALE: &str = "C3+G3+C4+Eb4+G4:3 | Ab2+Eb3+C4+Eb4+Ab4+C5:3 | F2+C3+Ab3+C4+F4+Ab4:3 | G2+D3+B3+F4+G4+D5:3 | \
                           G2+D3+G3+D4+G4+B4 G3+D4+G4+B4 G3+D4+G4+B4 | G2+F3+B3+D4+F4+B4 F3+Ab3+D4+F4+Ab4 G2+F3+B3+D4+F4+B4";
    s.sing(pipes, 0.0, CHORALE, -33.0, (0.0, 0.35), &PIPES);
    s.sing(pipes, 18.0, "C3+G3+Eb4+G4+C5:2 B2+G3+D4+G4+D5 | Ab2+Ab3+C4+Eb4+Ab4+Eb5:2.6", -33.0, (0.0, 0.35), &PIPES);
    s.sing(pipes, 48.0, CHORALE, -32.5, (0.0, 0.35), &PIPES);
    // the tune on top of it, so nobody can miss it
    for at in [0.0, 48.0] {
        s.sing(wail, at, "G4:3 | C5:3 | Ab4:3 | D5:3 | B4 B4 B4 | B4 Ab4 B4", if at == 0.0 { -29.5 } else { -27.0 }, (-0.1, 0.0), &WAIL);
        s.sing(wail, at, "Eb4:3 | Eb4:3 | F4:3 | F4:3 | F4 F4 F4 | F4 D4 F4", if at == 0.0 { -33.0 } else { -30.0 }, (0.4, 0.0), &WAIL);
    }
    s.sing(wail, 18.0, "C5:2 D5 | Eb5:2.6", -29.0, (-0.1, 0.0), &WAIL);

    // the toccata. The feet have the tune
    let feet = "G2 | Eb3 D3 C3 | D3 C3 Ab2 | G2 Eb2:2 | -:2 G2 | Eb3 D3 C3 | C3 B2 C3 | D3:3 | D3:2 -";
    s.sing(pipes, 23.0, feet, -27.0, (0.0, 0.0), &PIPES);
    s.sing(lows, 23.0, feet, -27.5, (0.2, 0.0), &HORN);
    #[rustfmt::skip]
    const HANDS: [[f32; 4]; 8] = [
        [84., 79., 75., 72.], [86., 80., 77., 72.], [87., 84., 79., 75.], [84., 80., 75., 72.],
        [84., 79., 75., 72.], [84., 80., 75., 72.], [86., 83., 79., 74.], [89., 86., 83., 80.],
    ];
    for (i, h) in HANDS.iter().enumerate() {
        for (j, k) in [0usize, 1, 2, 3, 2, 1, 0, 1, 2, 3, 2, 1].iter().enumerate() {
            let mut n = h[*k];
            if i == 5 && (4..8).contains(&j) && n as i32 % 12 == 0 {
                n -= 1.0; // A flat major looks over its shoulder for one beat
            }
            let c = s.voice(&PIPES, n);
            s.hold(pipes, 24.0 + i as f32 * 3.0 + j as f32 * 0.25, 0.22, 0.08, c, if j % 6 == 0 { -31.0 } else { -33.5 }, if j % 2 == 0 { -0.4 } else { 0.4 });
        }
    }

    #[rustfmt::skip]
    const FIGURES: [[f32; 4]; 22] = [
        [48., 55., 60., 63.], [44., 51., 56., 60.], [41., 48., 53., 56.], [43., 50., 53., 59.],
        [43., 50., 55., 59.], [43., 53., 56., 59.], [48., 55., 60., 63.], [44., 51., 56., 60.],
        [48., 55., 60., 63.], [48., 53., 56., 62.], [43., 51., 55., 60.], [44., 51., 56., 60.],
        [48., 55., 60., 63.], [44., 51., 56., 60.], [43., 50., 55., 59.], [43., 53., 56., 59.],
        [48., 55., 60., 63.], [44., 51., 56., 60.], [41., 48., 53., 56.], [43., 50., 53., 59.],
        [43., 50., 55., 59.], [43., 53., 56., 59.],
    ];
    for (bar, f) in FIGURES.iter().enumerate() {
        let b = bar as f32 * 3.0;
        saw_away(s, bows, b, f, 1.5);
        s.drum(ticks, b, 0.25, "xoooxoooxooo", -35.0, 0.4, "clock", 2, &clock);
        let row: &[(f32, f32, f32)] = match bar {
            7 | 15 => &[(0.0, 36.0, -22.5), (1.0, 43.0, -26.0), (1.5, 43.0, -25.0), (2.0, 43.0, -25.0), (2.25, 43.0, -26.0), (2.5, 36.0, -24.0), (2.75, 36.0, -23.0)],
            4 | 20 => &[(0.0, 43.0, -22.5), (1.0, 43.0, -22.5), (2.0, 43.0, -22.5)],
            _ => &[(0.0, 36.0, -22.5), (1.5, 43.0, -27.0), (2.0, 36.0, -25.0), (2.5, 43.0, -26.5)],
        };
        for &(at, n, loud) in row {
            s.play(drums, b + at, loud, if n < 40.0 { -0.2 } else { 0.25 }, format!("kettle {n}"), || timpani(n));
        }
        s.play(drums, b, -24.5, 0.0, "deep".into(), || tom(31.0, 0.7, 0.5));
        if bar % 2 == 1 {
            s.play(drums, b + 1.5, -26.0, 0.0, "deep".into(), || tom(31.0, 0.7, 0.5));
        }
        if bar % 8 == 0 {
            s.play(toll, b, -27.0, -0.3, "bell".into(), || bell(48.0, 5.0));
        }
    }
    // "...to": two bars with nothing in them but the walls, a heart, and one small tick
    s.play(toll, 66.0, -26.0, -0.3, "bell".into(), || bell(48.0, 5.0));
    s.heart(heart, 67.0, 0.40, -26.0);
    s.heart(heart, 68.0, 0.40, -26.0);
    s.put_dead(bx, 69.0, 0.0, 0, -28.0);
    for (i, at) in [70.0f32, 70.25, 70.5, 70.75, 71.0, 71.25, 71.5, 71.75].iter().enumerate() {
        s.play(drums, *at, -33.0 + i as f32 * 1.3, 0.0, "kettle 43".into(), || timpani(43.0));
    }
    s.close(72.0, 1);
}

/// The wind that comes down the cellar steps: it takes six seconds to arrive, and is gone in three.
fn gust() -> Take {
    wind(9.5, 115.0, 430.0, 13).each(|t, l, r| {
        let g = ramp(t, 6.0) * (1.0 - ramp(t - 6.5, 3.0));
        (l * g, r * g)
    })
}

/// The boss, and The Static as well. Nobody is pumping the organ any more: a chord arrives, and
/// then the air goes out of it and it sinks. It sticks where everybody sticks. Something heavy
/// is on the stairs, and it drags one foot. Then the fourths, all of them bad, up a ladder of
/// minor thirds that does not lead anywhere, and one last chord that will not come out.
///
/// And when it has stopped, somebody turns the handle of the box. Both of its C's are still
/// missing: "bring" ... "bring BACK, bring back my Bonkie to" ...
fn dark_wreck(s: &mut Sheet, [hums, cellar, ticks, toll, dread, wreck, limp, scrap]: [u8; 8]) {
    s.sing(dread, 0.0, "C2+Db3+G3:18 | B2+C3+F#3:18 | C2+Db3+Ab3:12 | B2+C3+G3:14", -39.0, (0.0, 0.5), &JUNO);

    // ---- the organ, with the wind going out of it
    let sink = "C3+G3+C4+Eb4+G4:1.7 B2+F3+Ab3+D4+F4:1.2 -:.1 | Ab2+Eb3+C4+Eb4+Ab4+C5:1.7 G2+D3+B3+D4+G4+B4:1.2 -:.1 | \
                F2+C3+Ab3+C4+F4+Ab4:1.7 Eb2+B2+G3+B3+Eb4+G4:1.2 -:.1 | G2+D3+B3+F4+G4+D5:1.7 Ab2+D3+B3+F4+Ab4+C5:1.2 -:.1";
    s.sing(wreck, 0.0, sink, -34.0, (0.0, 0.35), &PIPES);
    s.sing(wreck, 0.0, "G4:1.7 F4:1.2 -:.1 | C5:1.7 B4:1.2 -:.1 | Ab4:1.7 G4:1.2 -:.1 | D5:1.7 C5:1.2 -:.1 | B4:.8 -:.2 B4:.8 -:.2 B4:.8 -:.2 | B4:.8 -:.2 Ab4:.8 -:.2 B4:.8", -28.5, (-0.1, 0.0), &WAIL);
    const STUCK: &str = "G2+D3+G3+D4+G4+B4";
    for at in [12.0f32, 13.0, 14.0, 15.0, 15.5, 16.0, 17.0, 17.25, 17.5, 17.75, 18.0] {
        s.sing(wreck, at, &format!("{STUCK}:{}", if at.fract() == 0.0 && at < 16.5 { 0.7 } else { 0.2 }), -33.5, (0.0, 0.35), &PIPES);
    }
    s.sing(wreck, 18.5, "Ab2+D3+F3+B3+D4+Ab4:2.4 G2+D3+F3+B3+D4+G4:3", -34.5, (0.0, 0.35), &PIPES);
    // the hands run upstairs. (Whoever it is keeps missing one)
    for (i, h) in [[80.0f32, 77.0, 74.0, 71.0], [83.0, 80.0, 77.0, 74.0], [86.0, 83.0, 80.0, 77.0], [89.0, 86.0, 83.0, 80.0]].iter().enumerate() {
        for (j, k) in [3usize, 2, 1, 0, 1, 2, 3, 2, 1, 0, 1, 2].iter().enumerate() {
            let c = s.voice(&PIPES, h[*k]);
            s.hold(wreck, 30.0 + i as f32 * 3.0 + j as f32 * 0.25, 0.22, 0.08, c, if j % 6 == 0 { -29.0 } else { -31.0 }, if j % 2 == 0 { -0.4 } else { 0.4 });
        }
    }
    s.sing(wreck, 41.0, "D4 | Ab4:2 F4 | B4:2 Ab4 | D5:2 B4 | Eb5:3 | D5:1.5 Ab4:.5 D5", -27.5, (-0.1, 0.0), &WAIL);
    s.sing(wreck, 42.0, "B2+F3+Ab3+D4+Ab4:3 | D3+F3+Ab3+D4+B4:3 | F3+Ab3+D4+F4+D5:3 | G2+D3+G3+B3+Eb4+Eb5:3 | Ab2+D3+Ab3+B3+F4+D5:3", -33.5, (0.0, 0.35), &PIPES);

    // ---- strings, all night, and none of them together
    #[rustfmt::skip]
    const FIGURES: [[f32; 4]; 19] = [
        [48., 55., 60., 63.], [44., 51., 56., 60.], [41., 48., 53., 56.], [43., 50., 53., 59.],
        [43., 50., 55., 59.], [43., 50., 55., 59.], [44., 50., 53., 59.], [43., 50., 53., 59.],
        [0.; 4], [0.; 4], [47., 50., 53., 56.], [47., 50., 53., 56.],
        [50., 53., 56., 59.], [50., 53., 56., 59.], [47., 53., 56., 62.], [50., 53., 56., 59.],
        [53., 56., 59., 62.], [43., 51., 55., 59.], [44., 50., 56., 59.],
    ];
    for (bar, f) in FIGURES.iter().enumerate().filter(|(_, f)| f[0] > 0.0) {
        saw_away(s, wreck, bar as f32 * 3.0, f, if bar < 14 { 0.0 } else { 2.0 });
    }
    // what they hum under their breath, in the two bars when there is nobody else
    s.sing(hums, 24.0, "C3+Db3+G3+Ab3:3 | B2+C3+F#3+G3:3", -34.0, (0.0, 0.6), &HUM);
    s.sing(hums, 42.0, "Ab2+Ab3+B3+D4:3 | B2+Ab3+B3+F4:3 | D3+Ab3+B3+F4:3 | G2+G3+B3+Eb4:3", -37.0, (0.0, 0.6), &HUM);
    let gust = s.rec("gust".into(), gust);
    for at in [18.0, 36.0, 60.0] {
        s.put(cellar, at, gust, -39.0, 0.0);
    }

    // ---- the stairs. One foot, and then the other one is brought up beside it
    for bar in 0..24usize {
        let b = bar as f32 * 3.0;
        let steps: &[(f32, f32)] = match bar {
            0..=7 => &[(0.0, -23.5), (1.5, -25.0)],
            8 | 9 => &[(0.0, -22.5), (2.0, -23.0)],
            10..=13 => &[(0.0, -23.5), (1.0, -25.0), (2.0, -24.0)],
            14..=17 => &[(0.0, -23.0), (0.75, -26.5), (1.5, -24.0), (2.25, -25.5)],
            18 => &[(0.0, -22.0), (0.75, -22.0), (1.5, -22.0)],
            19 => &[(0.0, -21.5), (0.75, -21.5)],
            20 => &[(0.0, -21.0)],
            // much nearer than it was
            23 => &[(0.0, -25.0)],
            _ => &[],
        };
        for &(at, loud) in steps {
            s.play(limp, b + at, loud, -0.2, "kettle 36".into(), || timpani(36.0));
            s.play(limp, b + at, loud - 2.5, 0.0, "deep".into(), || tom(31.0, 0.7, 0.5));
            if !matches!(bar, 14..=20) {
                s.play(limp, b + at + 0.42, loud - 7.0, 0.25, "kettle 43".into(), || timpani(43.0));
            }
        }
        // (at half strength, once The Static has the clock)
        let row = match bar {
            8 | 9 => "x.o.x.o.x.o.",
            0..=17 => "xoooxoooxooo",
            _ => "............",
        };
        s.drum(ticks, b, 0.25, row, -28.0, 0.4, "clock", 2, &clock);
        if matches!(bar, 0 | 4 | 8 | 12 | 16 | 18 | 20) {
            s.play(toll, b, -26.0, -0.3, "bell".into(), || bell(48.0, 5.0));
        }
    }
    for i in 0..12 {
        s.play(limp, 51.0 + i as f32 * 0.25, -33.0 + i as f32 * 0.9, 0.25, "kettle 43".into(), || timpani(43.0));
    }
    // the last chord, which will not come out
    for (at, long) in [(54.0f32, 0.5), (54.75, 0.5), (55.5, 0.3), (57.0, 0.5), (57.75, 0.9), (60.0, 0.6)] {
        s.sing(limp, at, &format!("{STUCK}:{long}"), -32.0, (0.0, 0.35), &PIPES);
        s.sing(limp, at, &format!("B4:{long}"), -28.0, (-0.1, 0.0), &WAIL);
    }
    grind(s, scrap, 24.0, "B5:3 | C6:2 B5", -27.0);
    grind(s, scrap, 62.0, "G5 | C6:2 Ab5 | D6:2 B5 | B5:.75 B5:.75 Ab5:.75 B5:1", -25.5);
    s.close(72.0, 2);
}

// ---------------------------------------------------------------------------------------------
// HOME
// ---------------------------------------------------------------------------------------------

/// A guitar with nylon strings, a window open on a garden, and the music box, mended. It is the
/// only place in the game where the tune is allowed to finish, and it makes you wait for it
/// once more even here: the verse still stops short. Then the whole chorus, slower and slower,
/// and "me". A pause about as long as it takes to walk across a room. One small knock on glass.
///
/// After that there are only the birds, for as long as you like.
fn home() -> Song {
    const STEMS: [Stem; 5] = [
        stem("guitar", 1.0, 1.0, 1.0, 1.0, (0.0, 1.0), 0.28, false),
        stem("box", 1.0, 1.0, 1.0, 1.0, (0.0, 1.0), 0.40, false),
        stem("strings", 1.0, 1.0, 1.0, 1.0, (0.0, 1.0), 0.45, false),
        stem("birds", 1.0, 1.0, 1.0, 1.0, (0.0, 1.0), 0.35, false),
        stem("bonk", 1.0, 1.0, 1.0, 1.0, (0.0, 1.0), 0.18, false),
    ];
    let mut s = Sheet::new("home", 92.0, 3.0, &STEMS);
    s.song.hall = (1.7, 5200.0);
    s.song.trim = 2.0;
    (s.song.ladder, s.song.rungs) = ladder(capo(), false);
    s.song.ladder.push((LAST_NOTE as u8 + 24, 4));
    let [guitar, bx, strs, garden, knock] = std::array::from_fn(|i| i as u8);
    // it breathes at the end of every line, and hardly dares to say the last one
    const BREATH: [(f32, f32); 13] = [
        (0.0, 88.0), (12.0, 94.0), (22.0, 92.0), (24.0, 86.0), (34.0, 94.0), (46.0, 90.0), (56.0, 82.0), (60.0, 90.0),
        (82.0, 92.0), (90.0, 86.0), (96.0, 74.0), (100.0, 58.0), (102.0, 40.0),
    ];
    s.clock = Box::new(rubato(&BREATH, 0.6, 0.0));

    let mut pick = |at: f32, note: f32, loud: f32, pan: f32| {
        s.play_late(guitar, at, human(at * 3.0 + note, 7.0), loud, pan, format!("nylon {note}"), || nylon(note, 2.6, 5));
    };
    // (bass, the two or three strings the fingers sit on), a bar each
    #[rustfmt::skip]
    const HAND: [(f32, [f32; 3]); 34] = [
        // four bars to get comfortable
        (48., [60., 64., 67.]), (45., [60., 64., 67.]), (41., [57., 60., 65.]), (43., [59., 62., 65.]),
        // the verse
        (48., [55., 60., 64.]), (41., [57., 60., 65.]), (48., [55., 60., 64.]), (52., [55., 60., 64.]),
        (48., [55., 60., 64.]), (50., [54., 60., 62.]), (43., [55., 59., 62.]), (41., [55., 59., 62.]),
        (52., [55., 60., 64.]), (41., [57., 60., 65.]), (43., [55., 60., 64.]), (45., [55., 60., 64.]),
        (50., [57., 60., 65.]), (43., [53., 59., 62.]), (45., [55., 60., 64.]), (43., [53., 57., 59.]),
        // the chorus
        (48., [55., 60., 64.]), (45., [55., 60., 64.]), (41., [57., 60., 65.]), (50., [57., 60., 65.]),
        (43., [53., 59., 62.]), (41., [55., 59., 62.]), (52., [55., 60., 64.]), (45., [55., 60., 64.]),
        // and once more with the floor sinking under it, a half step a bar, all the way to the door
        (48., [55., 60., 64.]), (46., [58., 60., 64.]), (45., [57., 60., 65.]), (44., [60., 62., 65.]),
        (43., [55., 59., 62.]), (43., [53., 57., 59.]),
    ];
    for (bar, (low, up)) in HAND.iter().enumerate() {
        let b = bar as f32 * 3.0;
        pick(b, *low, -31.0, -0.1);
        let soft = if bar >= 32 { -3.0 } else { 0.0 };
        if (12..32).contains(&bar) && bar % 8 != 3 {
            // rolling, once it has company
            for (i, n) in [up[0], up[2], up[1], up[2], up[0]].iter().enumerate() {
                pick(b + 0.5 + i as f32 * 0.5, *n, -37.0 + soft + if i % 2 == 1 { 1.0 } else { 0.0 }, 0.12);
            }
        } else {
            for at in [1.0, 2.0] {
                for (k, n) in up.iter().enumerate().skip(usize::from(bar % 2 == 1)) {
                    pick(b + at + 0.012 * k as f32, *n, -37.5 + soft, 0.12);
                }
            }
        }
    }
    let mut sung: Vec<(f32, f32)> = read(VERSE).iter().map(|e| (e.at + 11.0, e.notes[0])).collect();
    sung.extend(read(CHORUS).iter().map(|e| (e.at + 60.0, e.notes[0])));
    for &(at, n) in &sung {
        pick(at, n, -27.5 + if at.rem_euclid(3.0) < 0.1 { 1.0 } else { 0.0 }, 0.0);
    }
    // where the verse should have said "me": a small question instead
    for (i, n) in [64.0, 67.0, 72.0, 76.0].iter().enumerate() {
        pick(54.0 + i as f32 * 0.5, *n, -33.0, 0.1);
    }
    let end = 102.0;
    for (i, n) in [48.0f32, 52.0, 55.0, 60.0, 64.0, 67.0].iter().enumerate() {
        pick(end - 0.05 * (6 - i) as f32, *n, if i == 0 { -29.0 } else { -32.0 }, -0.3 + 0.12 * i as f32);
    }
    pick(end, LAST_NOTE, -26.0, 0.0);
    pick(end + 1.6, 76.0, -35.0, 0.2);
    pick(end + 2.0, 79.0, -36.0, 0.3);

    // the box comes in for the second half of the verse, and stays
    let mut tooth = |at: f32, n: f32, loud: f32| {
        s.play_late(bx, at, human(at + n, 5.0), loud, ((n - 80.0) / 24.0).clamp(-0.5, 0.5), format!("box {n}"), || music_box(n, 0.0));
    };
    for &(at, n) in &sung {
        if at >= 35.0 {
            tooth(at, n + 12.0, if at < 60.0 { -33.0 } else { -30.0 });
        }
    }
    for e in read("C5 G5 E5 | A4 G5 E5 | A4 F5 C5 | D5 A5 F5 | G4 F5 D5 | G4 F5 D5 | E5 G5 C6 | A4 E5 C5 | \
                   G4 E5 C5 | Bb4 E5 G5 | A4 F5 C5 | Ab4 F5 C5 | G4 F5 D5") {
        tooth(60.0 + e.at, e.notes[0], -38.5);
    }
    tooth(end, LAST_NOTE + 12.0, -28.5);
    tooth(end + 0.02, LAST_NOTE, -34.0);

    let air = "-:36 | E3+C4:3 | F3+C4:3 | G3+C4:3 | G3+C4:3 | F3+D4:3 | F3+B3:3 | E3+C4:3 | F3+B3:3 | \
               E3+G3+C4:3 | E3+A3+C4:3 | F3+A3+C4:3 | F3+A3+D4:3 | F3+G3+D4:3 | F3+G3+B3:3 | E3+G3+C4:3 | C3+G3+C4:3 | \
               G3+C4+E4:3 | G3+Bb3+E4:3 | A3+C4+F4:3 | Ab3+C4+F4:3 | G3+B3+F4:3 | G3+B3+D4+F4:3";
    s.sing(strs, 0.0, air, -40.0, (0.0, 0.55), &SOFTLY);
    s.sing(strs, 84.0, "C3:3 | Bb2:3 | A2:3 | Ab2:3 | G2:6", -38.0, (0.25, 0.0), &SOFTLY);
    // and there it is
    s.sing(strs, end, "C2+G2+C3+G3+C4+E4:1", -39.0, (0.0, 0.55), &Player { release: 2.9, ..SOFTLY });

    let at = (s.clock)(end) + 5.2;
    let c = s.rec("bonk".into(), || {
        if let Some(t) = bank::any("tank", 0) {
            return t;
        }
        let (mut a, mut b) = (Pole::default(), Pole::default());
        bonk(335.0, 1).each(|_, l, r| (a.lp(l, 2100.0), b.lp(r, 2100.0)))
    });
    s.strike(at, knock, c, -24.0, 0.1);

    // birds, all the way through and for ever after
    let long = 19.0;
    let ends = at + 6.0;
    let c = s.rec("birds".into(), || bank::any("birds", 0).unwrap_or_else(|| birds(long, 21)));
    let rounds = (ends / long).ceil();
    for i in 0..=rounds as u32 {
        s.strike(i as f32 * long, garden, c, -38.0, 0.0);
    }
    let start = (rounds * long * SR) as u32;
    s.song.parts.push(Part { start: 0, end: start, next: 1 });
    s.song.parts.push(Part { start, end: start + len(long) as u32, next: 1 });
    s.done()
}

/// The music box again, at the end: nobody has wound it. One finger and no left hand, all of the tune
/// (nobody has ever heard all of it), slower and slower; and it stops one note short, for the last
/// time. The note is somebody else's (`garden::says`), and it falls where it always should have.
///
/// `from`: seconds of it that are passed over.
fn one_finger(from: f32) -> Song {
    const STEMS: [Stem; 1] = [stem("box", 1.0, 1.0, 1.0, 1.0, (0.0, 1.0), 0.9, false)];
    let mut s = Sheet::new("one finger", 96.0, 3.0, &STEMS);
    s.song.hall = (3.4, 3600.0);
    s.song.trim = 1.0;
    (s.song.ladder, s.song.rungs) = ladder(capo(), false);
    const SPRING: [(f32, f32); 7] = [(-1.0, 92.0), (12.0, 104.0), (46.0, 98.0), (50.0, 108.0), (74.0, 104.0), (84.0, 84.0), (90.0, 44.0)];
    let free = rubato(&SPRING, 0.0, 0.012);
    // it takes as long as he does
    let (first, last) = (free(-1.0), free(90.0));
    let clock = move |b: f32| 0.35 + (free(b) - first) / (last - first) * (crate::garden::evening::TUNE_LONG - 0.35);
    let mut sung = read(VERSE);
    sung.iter_mut().for_each(|e| e.at -= 1.0);
    sung.extend(read(CHORUS).into_iter().map(|e| Ev { at: e.at + 48.0, ..e }));
    for e in &sung {
        let (at, n) = (clock(e.at) - from, e.notes[0] + 12.0);
        if at < 0.05 {
            continue;
        }
        let c = s.rec(format!("box {n}"), || music_box(n, 1.0));
        let down = if e.at.rem_euclid(3.0) < 0.1 { 1.0 } else { 0.0 };
        // (and it does not know how to get the last ones out)
        let tired = -3.5 * ramp(e.at - 78.0, 12.0);
        s.strike(at + human(e.at + n, 9.0), 0, c, -26.5 + down + tired, ((n - 80.0) / 24.0).clamp(-0.4, 0.4));
    }
    // and there it stays. (It is waiting. So is everybody)
    let end = ((crate::garden::evening::TUNE_LONG - from + 1.0) * SR) as u32;
    s.song.parts.push(Part { start: 0, end, next: 1 });
    s.song.parts.push(Part { start: end, end: end + len(30.0) as u32, next: 1 });
    s.done()
}

const SOFTLY: Player = Player { who: "softly", make: |n, secs| strings(n, secs, 0.5, 0.35, 6), from: 1.1, end: 3.0, join: 0.5, release: 0.9 };
