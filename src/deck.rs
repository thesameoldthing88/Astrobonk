//! One score on the machine, and the arranger who decides what happens next in it.
//!
//! A score is notes (`Song::notes`, struck one at a time) and, where the whole band has been in a
//! studio, tracks (`Song::tracks`): a drone to lie on, a drummer, and the fight itself, twice.
//! All of it hangs off one playhead, so nobody can drift and The Static can drag the entire tape.
//!
//! With notes alone the horde fades instruments in, one after another (`Stem`). With tracks there
//! is an arrangement instead, and what an arrangement is for is WHEN. Drums join the lullaby on a
//! bar line. The fight comes in on a bar line, out of a drum fill that began far enough ahead to
//! land on it, however inconvenient the moment at which somebody was surrounded. Once there has
//! been peace for a while the band stops at the end of a bar, there is a bar of nothing, and
//! then the lullaby starts again from the top, by itself. The next fight goes on from where the
//! last one broke off, not from its beginning again.

use crate::mixer::{Bus, Felt, BLOCK, SILENCE};
use crate::reels::reels;
use crate::score::{Role, Song, Tune};
use crate::synth::*;
use std::sync::Arc;

/// How near the horde has to be for the drums to join in, and how far before they give up.
const DRUMS: (f32, f32) = (0.14, 0.07);
/// The same for the fight, which wants this many seconds of peace before it believes in it.
const FIGHT: (f32, f32) = (0.40, 0.24);
const PEACE: f32 = 8.0;

/// Frames in which one recording hands over to the next at the end of its lap, and in which one
/// that starts in the middle gets going.
const CROSS: f64 = 530.0;
const BITE: f64 = 180.0;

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

/// A track that is running.
struct Spool {
    track: usize,
    role: Role,
    clip: Arc<Clip>,
    /// Where on the recording it is (before zero is the end of the lap before) at which tape time.
    from: f64,
    start: f64,
    rate: f64,
    /// Frames it takes to come up; when it has been told to go, and over how many.
    rise: f64,
    end: f64,
    fall: f64,
    veil: [Svf; 2],
}

impl Spool {
    fn at(&self, t: f64) -> f64 {
        self.from + (t - self.start) * self.rate
    }

    fn level(&self, t: f64) -> f32 {
        let up = ((t - self.start) / self.rise).clamp(0.0, 1.0) as f32;
        let down = ((self.end + self.fall - t) / self.fall).clamp(0.0, 1.0) as f32;
        // a cut is crossed by power; a long goodbye goes the way sounds go
        up.sqrt() * if self.fall > 0.2 * SR as f64 { down * down.sqrt() } else { down.sqrt() }
    }

    fn staying(&self) -> bool {
        self.end == f64::INFINITY
    }
}

/// How much of a track gets through: how loud, and the hertz above which nothing does. Drums
/// that have only just joined in are behind a door. The fight is let all the way in when it
/// lands (`news` is 1 then, and 0 a few bars later) and after that as far as there is one.
fn door(role: Role, mood: &Felt, news: f32) -> (f32, f32) {
    let heat = if mood.boss > 0.5 { 1.0 } else { mood.heat };
    let ajar = |lo: f32, hi: f32, shut: f32| {
        let x = ((heat - lo) / (hi - lo)).clamp(0.0, 1.0).max(news);
        (x, shut * (19_000.0 / shut).powf(x))
    };
    match role {
        Role::Drums => {
            let (x, open) = ajar(DRUMS.1, FIGHT.0, 900.0);
            (db(-6.0 * (1.0 - x)), open)
        }
        Role::Fight => {
            let (x, open) = ajar(FIGHT.1, 0.62, 2600.0);
            (db(-3.5 * (1.0 - x)), open)
        }
        Role::Bed | Role::Boss => (1.0, 19_000.0),
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Scene {
    /// The notes, and whatever lies under them.
    Lullaby,
    /// The fill has begun. The fight lands at this tape time.
    Lift(f64),
    Fight,
    /// It is over, and nobody has started singing again until then.
    After(f64),
}

/// One score. All its stems and tracks hang off `at`, the one playhead.
pub struct Deck {
    pub tune: Tune,
    /// Tape time since the score went on; never wraps, so a note may ring across the loop.
    pub at: f64,
    /// Which part is playing and the tape time this pass through it began.
    part: usize,
    lap: f64,
    next: usize,
    ringing: Vec<Ringing>,
    gains: Vec<f32>,
    desk: Vec<Bus>,
    pub fade: f32,
    pub fade_v: f32,
    fresh: bool,

    scene: Scene,
    spools: Vec<Spool>,
    /// Tape time of a downbeat, any of them: bar lines are counted from here.
    downbeat: f64,
    /// When the notes were told to be quiet.
    hushed: f64,
    /// When the fight last came in.
    landed: f64,
    /// Seconds nobody has been near.
    peace: f32,
    /// Which recording of the fight is next, and from which frame.
    resume: (usize, f64),
    /// 0 while everybody holds his breath (`Song::rests`), and whoever plays the wind in this
    /// place holds it with them. 1 otherwise.
    pub breath: f32,
    /// Which eighth the tape is at, whether it is still on it, and how much of it is heard.
    bite: (i64, bool, f32),
}

impl Deck {
    pub fn new(tune: Tune, song: &Song) -> Self {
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
            scene: Scene::Lullaby,
            spools: Vec::with_capacity(8),
            downbeat: 0.0,
            hushed: f64::INFINITY,
            landed: 0.0,
            peace: 0.0,
            resume: (0, 0.0),
            breath: 1.0,
            bite: (0, true, 1.0),
        }
    }

    /// Whether everything it cannot start without is in the room.
    pub fn ready(song: &Song) -> bool {
        song.tracks.iter().filter(|t| t.role == Role::Boss).all(|t| reels().hopeless(t.reel) || reels().ask(t.reel).is_some())
    }

    // ---- the arrangement --------------------------------------------------------------------

    fn put_on(&mut self, song: &Song, track: usize, clip: Arc<Clip>, from: f64, start: f64, rise: f64) {
        let t = &song.tracks[track];
        // whole frames, or a healthy tape would have to be read between its samples
        self.spools.push(Spool {
            track,
            role: t.role,
            clip,
            from: from.round(),
            start: start.round(),
            rate: t.rate,
            rise: rise.max(1.0),
            end: f64::INFINITY,
            fall: 1.0,
            veil: Default::default(),
        });
    }

    fn take_off(&mut self, role: Role, end: f64, fall: f64) {
        for s in self.spools.iter_mut().filter(|s| s.role == role && s.staying()) {
            s.end = end;
            s.fall = fall.max(1.0);
        }
    }

    fn on(&self, role: Role) -> bool {
        self.spools.iter().any(|s| s.role == role && s.staying())
    }

    /// Decide what happens in the block of tape that ends at `to`, and book it.
    fn arrange(&mut self, song: &Song, to: f64, dt: f32, mood: &Felt) {
        let secs = |s: f32| (s * SR) as f64;
        let bar = song.bar as f64;
        let downbeat = self.downbeat;
        let bar_after = |t: f64| downbeat + ((t - downbeat) / bar).ceil() * bar;
        let of = |role: Role| song.tracks.iter().enumerate().filter(move |(_, t)| t.role == role).map(|(i, _)| i);
        for t in &song.tracks {
            reels().keep(t.reel);
        }
        let heat = if mood.boss > 0.5 { 1.0 } else { mood.heat };
        let well = mood.sour < 0.3;

        if let Some(i) = of(Role::Boss).next() {
            if !self.on(Role::Boss) {
                if let Some(tape) = reels().ask(song.tracks[i].reel) {
                    self.put_on(song, i, tape, 0.0, self.at, 60.0);
                }
            }
            return;
        }
        if matches!(self.scene, Scene::Lullaby | Scene::After(_)) {
            if let (Some(i), false) = (of(Role::Bed).next(), self.on(Role::Bed)) {
                if let Some(tape) = reels().ask(song.tracks[i].reel) {
                    let from = if self.scene == Scene::Lullaby { self.at } else { self.at + 0.5 * bar };
                    self.put_on(song, i, tape, 0.0, from, secs(2.5));
                }
            }
        }
        match self.scene {
            Scene::Lullaby | Scene::After(_) => {
                if let Scene::After(until) = self.scene {
                    if to >= until {
                        self.scene = Scene::Lullaby;
                    }
                }
                if let (Some(i), Scene::Lullaby) = (of(Role::Drums).next(), self.scene) {
                    if self.on(Role::Drums) {
                        if heat < DRUMS.1 {
                            self.take_off(Role::Drums, bar_after(to), 0.5 * bar);
                        }
                    } else if heat > DRUMS.0 && well {
                        if let Some(tape) = reels().ask(song.tracks[i].reel) {
                            let at = bar_after(to + BITE);
                            let from = (at - self.lap).rem_euclid(tape.lap() as f64);
                            self.put_on(song, i, tape, from - BITE, at - BITE, BITE);
                        }
                    }
                }
                let fights: Vec<usize> = of(Role::Fight).collect();
                if heat > FIGHT.0 && well && !fights.is_empty() {
                    let i = fights[self.resume.0 % fights.len()];
                    if let Some(tape) = reels().ask(song.tracks[i].reel) {
                        let run_up = song.lift.map_or(secs(0.05), |l| l.hit as f64);
                        let lands = bar_after(to + run_up + 1.0);
                        if let Some(l) = song.lift {
                            let start = (lands - l.hit as f64).round();
                            let gone = start + song.clips[l.clip as usize].frames() as f64;
                            self.ringing.push(Ringing { clip: l.clip, stem: l.stem, start, until: gone, gone, gain: (l.gain, l.gain) });
                        }
                        let from = if self.resume.1 < tape.lap() as f64 { self.resume.1 } else { 0.0 };
                        self.put_on(song, i, tape, from - BITE, lands - BITE, BITE);
                        self.take_off(Role::Drums, lands, secs(0.04));
                        self.take_off(Role::Bed, lands, secs(0.8));
                        self.hushed = lands - secs(0.10);
                        self.landed = lands;
                        self.scene = Scene::Lift(lands);
                    }
                }
            }
            Scene::Lift(lands) => {
                if to >= lands {
                    self.scene = Scene::Fight;
                    self.downbeat = lands;
                    self.peace = 0.0;
                }
            }
            Scene::Fight => {
                let fights: Vec<usize> = of(Role::Fight).collect();
                let Some(k) = self.spools.iter().rposition(|s| s.role == Role::Fight && s.staying()) else { return };
                let lap = self.spools[k].clip.lap() as f64;
                let gone_round = (self.spools[k].at(to).max(0.0) / lap).floor() + 1.0;
                let ends = (self.spools[k].start - self.spools[k].from + gone_round * lap).round();
                if fights.len() > 1 && ends - to < secs(0.25) && ends - CROSS > to {
                    // out of the end of one recording and into the beginning of the other
                    let other = fights.iter().position(|i| *i == self.spools[k].track).map_or(0, |i| (i + 1) % fights.len());
                    if let Some(tape) = reels().ask(song.tracks[fights[other]].reel) {
                        self.spools[k].end = ends - CROSS;
                        self.spools[k].fall = CROSS;
                        self.put_on(song, fights[other], tape, -CROSS, ends - CROSS, CROSS);
                        self.downbeat = ends;
                        return;
                    }
                }
                self.peace = if heat < FIGHT.1 && well { self.peace + dt } else { 0.0 };
                if self.peace > PEACE {
                    let stop = bar_after(to);
                    // next time from the top of the next eight bars
                    let at = self.spools[k].at(stop).max(0.0) % lap;
                    let phrase = 8.0 * bar;
                    let from = (at / phrase).ceil() * phrase;
                    let which = fights.iter().position(|i| *i == self.spools[k].track).unwrap_or(0);
                    self.resume = if from + phrase > lap + 1.0 { ((which + 1) % fights.len(), 0.0) } else { (which, from) };
                    self.take_off(Role::Fight, stop, 1.5 * bar);
                    self.ringing.clear();
                    (self.part, self.next) = (0, 0);
                    self.lap = stop + 2.0 * bar;
                    self.downbeat = self.lap;
                    self.hushed = f64::INFINITY;
                    self.scene = Scene::After(self.lap);
                }
            }
        }
    }

    // ---- the notes --------------------------------------------------------------------------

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
            self.downbeat = end;
            self.part = then;
            self.next = song.notes.partition_point(|n| n.at < song.parts[then].start);
        }
    }

    /// Play one block of it into the music bus, and what the hall should hear of it into the hall.
    pub fn play(&mut self, song: &Song, speed: f64, felt: &Felt, rng: &mut Rand, music: &mut Bus, hall: &mut Bus) {
        let from = self.at;
        let to = from + speed * BLOCK as f64;
        let recorded = song.tracks.iter().any(|t| t.role == Role::Fight);
        if !song.tracks.is_empty() {
            self.arrange(song, to, BLOCK as f32 / SR, felt);
        }
        // with a fight of its own to go to, the lullaby has no need to get louder for one
        let calm = Felt { heat: 0.0, boss: 0.0, ..*felt };
        let mood = if recorded { &calm } else { felt };
        // page one is the world's, two the boss's, three the boss's when The Static is here too
        let want = match (song.has_boss, mood.boss > 0.5) {
            (false, _) => self.part,
            (true, false) => 0,
            (true, true) => (1 + usize::from(mood.sour > 0.5)).min(song.parts.len() - 1),
        };
        // The Static eats notes. Never the drums of the heart: something has to keep walking.
        let hunger = 0.34 * mood.sour;
        let until = match self.scene {
            Scene::Lift(lands) => Some(to.min(lands)),
            Scene::Fight => None,
            _ => Some(to),
        };
        if let Some(until) = until {
            self.read(song, until, want, |stem, r| hunger > 0.0 && song.stems[stem as usize].frail && r.unit() < hunger, rng);
        }

        // (with The Static in the room nobody holds his breath: it has got somebody else's)
        let here = to - self.lap;
        let still = self.scene == Scene::Lullaby && self.part == 0 && felt.sour < 0.3 && song.rests.iter().any(|r| (r.0..r.1).contains(&here));
        let breath0 = self.breath;
        self.breath += if still { -0.026 * self.breath } else { 0.006 * (1.0 - self.breath) };

        for d in &mut self.desk {
            *d = SILENCE;
        }
        let quiet = |i: usize, g: f32| g < 1e-4 && song.stems[i].level(mood) < 1e-4;
        let (desk, gains) = (&mut self.desk, &self.gains);
        self.ringing.retain(|v| {
            let k = if v.start > from { ((v.start - from) / speed).ceil() as usize } else { 0 };
            if k < BLOCK && !quiet(v.stem as usize, gains[v.stem as usize]) {
                let pos = from + k as f64 * speed - v.start;
                // a held note let go falls away as a square, which is near enough a real release
                let left = |t: f64| if t <= v.until { 1.0 } else { ((v.gone - t) / (v.gone - v.until).max(1.0)).clamp(0.0, 1.0) as f32 };
                let (a, b) = (left(from).powi(2), left(to).powi(2));
                let desk = &mut desk[v.stem as usize][k..];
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
        let lap = self.lap;
        let pump = |j: usize| {
            let p = (((from - lap + j as f64 * speed) / beat).rem_euclid(1.0)) as f32;
            if p > early {
                (p - early) / (1.0 - early)
            } else {
                (1.0 - p / 0.62).max(0.0).powi(2)
            }
        };
        let sung = |t: f64| 1.0 - (((t - self.hushed) / (0.25 * SR as f64)).clamp(0.0, 1.0) as f32);
        for (i, s) in song.stems.iter().enumerate() {
            let target = s.level(mood);
            // a stem slides in over a beat or so; the first block of a score just is
            let g0 = if self.fresh { target } else { self.gains[i] };
            let g1 = g0 + (target - g0) * if self.fresh { 1.0 } else { 0.012 };
            self.gains[i] = g1;
            let (h0, h1) = if song.lift.is_some_and(|l| l.stem as usize == i) { (1.0, 1.0) } else { (sung(from), sung(to)) };
            let (g0, g1) = (g0 * h0, g1 * h1);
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
        // Off a tape it eats eighths, one in six: they are simply not on it any more. Never the
        // first of a bar, which is what the others are missing from.
        let eighth = ((to - self.downbeat) / (0.5 * beat)).floor() as i64;
        if eighth != self.bite.0 {
            let first = eighth.rem_euclid((2.0 * song.bar / song.beat).round() as i64) == 0;
            (self.bite.0, self.bite.1) = (eighth, first || felt.sour < 0.3 || rng.unit() > 0.5 * hunger);
        }
        let bite0 = self.bite.2;
        self.bite.2 += 0.4 * (f32::from(u8::from(self.bite.1)) - bite0);
        self.roll(song, (from, to, speed), (fade0, breath0, bite0), felt, music, hall);
        self.fresh = false;
        self.at = to;
    }

    /// The tracks.
    fn roll(&mut self, song: &Song, (from, to, speed): (f64, f64, f64), (fade0, breath0, bite0): (f32, f32, f32), mood: &Felt, music: &mut Bus, hall: &mut Bus) {
        let step = 1.0 / BLOCK as f32;
        let news = (1.0 - (from - self.landed) as f32 / (8.0 * song.bar)).clamp(0.0, 1.0);
        // it brought its own room with it; The Static has a bigger one, and plays it from the far
        // end: there is a riot on, and every blow in it still has to be heard
        let wet = 0.05 + 0.25 * mood.sour;
        let far = db(-2.5 * mood.sour);
        for s in &mut self.spools {
            let k = if s.start > from { ((s.start - from) / speed).ceil() as usize } else { 0 };
            if k >= BLOCK {
                continue;
            }
            let mut dry = SILENCE;
            let mut pos = s.at(from + k as f64 * speed);
            if pos < 0.0 {
                pos += s.clip.lap() as f64;
            }
            s.clip.mix(&mut dry[k..], pos, speed * s.rate, (1.0, 1.0), (1.0, 1.0));
            let (level, open) = door(s.role, mood, news);
            let loud = db(song.tracks[s.track].loud - crate::reels::EVEN) * level * far;
            let g = cutoff(open);
            let edge = s.start + s.rise > from || s.end < to;
            let (b0, b1) = if s.role == Role::Bed { (breath0, self.breath) } else { (bite0, self.bite.2) };
            for (j, x) in dry.iter().enumerate() {
                let t = j as f32 * step;
                let mut v = loud * lerp(fade0, self.fade, t) * lerp(b0, b1, t);
                if edge {
                    v *= s.level(from + j as f64 * speed);
                }
                let mut y = *x;
                if open < 17_000.0 {
                    y = (s.veil[0].run_g(y.0, g, 1.3).lp, s.veil[1].run_g(y.1, g, 1.3).lp);
                }
                music[j].0 += y.0 * v;
                music[j].1 += y.1 * v;
                hall[j].0 += y.0 * v * wet;
                hall[j].1 += y.1 * v * wet;
            }
        }
        self.spools.retain(|s| to < s.end + s.fall);
    }

    /// Frames until the band next lands on a subdivision of `grid` frames.
    pub fn until(&self, grid: f64) -> f64 {
        let x = (self.at - self.downbeat) / grid;
        (x.ceil() - x) * grid
    }
}
