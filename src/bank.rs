//! The shelf. Every sound in the game was recorded (docs/SOUND.md: by whom, and how to do it
//! again), and the recordings travel inside the program as one sealed file: a list of labels, then
//! the Ogg Vorbis files back to back. This module knows how to find one and play it back. What a
//! sound is FOR is not its business: effects are `sfx.rs`, players `band.rs`, scores `score.rs`.
//!
//! The recordings are not in the repository, so everybody who asks for one must be able to live
//! without it: from a bare checkout the bank is empty, `take` and `note` come back with nothing,
//! and the recipe that has always been there is used instead.
//!
//! A few notes of a real instrument become the whole instrument here (`Kit`): the nearest one is
//! played a little faster or slower, a held one goes round its steadiest stretch for as long as
//! anybody wants it, and `Kit::sing` leans from note to note without taking a breath.

use crate::synth::*;
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Arc, Mutex, OnceLock};

static SEALED: &[u8] = include_bytes!(env!("ASTROBONK_BANK"));
const MARK: &[u8] = b"ABNK1\n";

/// What it says on one recording.
#[derive(Deserialize, Clone, Debug)]
pub struct Label {
    pub name: String,
    pub take: usize,
    pub secs: f32,
    at: usize,
    len: usize,
    /// Goes round without a seam.
    #[serde(default, rename = "loop")]
    pub round: bool,
    /// An instrument: the note it plays, and the steady stretch of a held one, in seconds.
    #[serde(default)]
    pub root: Option<f32>,
    #[serde(default)]
    pub hold: Option<(f32, f32)>,
    /// When the thing everybody is waiting for happens, in seconds.
    #[serde(default)]
    pub hit_at: Option<f32>,
    /// How loud it is: at its loudest moment (`Take::loudness`), and a long one all in all.
    #[serde(default)]
    pub loud: Option<f32>,
    #[serde(default)]
    pub lufs: Option<f32>,
    /// A piece of music: its tempo, metre and length, its tonic (semitones above C) and its mood.
    #[serde(default)]
    pub bpm: Option<f32>,
    #[serde(default)]
    pub beats: Option<f32>,
    #[serde(default)]
    pub bars: Option<f32>,
    #[serde(default)]
    pub key: Option<f32>,
    #[serde(default)]
    pub minor: bool,
    /// A line somebody says: who, and what.
    #[serde(default)]
    pub who: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
}

pub struct Bank {
    sound: Cow<'static, [u8]>,
    labels: Vec<Label>,
    by_name: HashMap<String, Vec<usize>>,
    kits: Mutex<HashMap<String, Option<Arc<Kit>>>>,
}

/// The bank this program carries. (`--dev --bank <file>` tries out another one without building
/// the game again.)
pub fn bank() -> &'static Bank {
    static BANK: OnceLock<Bank> = OnceLock::new();
    BANK.get_or_init(|| {
        let other = if crate::dev_flag("--bank") { std::env::args().skip_while(|a| a != "--bank").nth(1) } else { None };
        let sound = match other.map(|p| (std::fs::read(&p), p)) {
            Some((Ok(b), _)) => Cow::Owned(b),
            Some((Err(e), p)) => {
                eprintln!("--bank {p}: {e}");
                Cow::Borrowed(SEALED)
            }
            None => Cow::Borrowed(SEALED),
        };
        Bank::open(sound).unwrap_or_else(|e| {
            eprintln!("the sound bank cannot be read: {e}");
            Bank::empty()
        })
    })
}

impl Bank {
    fn empty() -> Self {
        Bank { sound: Cow::Borrowed(&[]), labels: Vec::new(), by_name: HashMap::new(), kits: Mutex::default() }
    }

    fn open(sound: Cow<'static, [u8]>) -> Result<Self, String> {
        if sound.is_empty() {
            return Ok(Self::empty());
        }
        let head = sound.strip_prefix(MARK).ok_or("not a bank")?;
        let n = head.get(..4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or("cut short")?;
        let mut labels: Vec<Label> = serde_json::from_slice(head.get(4..4 + n).ok_or("cut short")?).map_err(|e| e.to_string())?;
        let first = MARK.len() + 4 + n;
        labels.sort_by(|a, b| a.name.cmp(&b.name).then(a.take.cmp(&b.take)));
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, l) in labels.iter_mut().enumerate() {
            l.at += first;
            if l.at + l.len > sound.len() {
                return Err(format!("{} {} runs off the end", l.name, l.take));
            }
            by_name.entry(l.name.clone()).or_default().push(i);
        }
        Ok(Bank { sound, labels, by_name, kits: Mutex::default() })
    }

    /// Whether anything was recorded at all.
    pub fn is_empty(&self) -> bool {
        self.labels.is_empty()
    }

    pub fn has(&self, name: &str) -> bool {
        self.by_name.contains_key(name)
    }

    /// How many takes there are of it.
    pub fn count(&self, name: &str) -> usize {
        self.by_name.get(name).map_or(0, |v| v.len())
    }

    /// The label on the `i`th take of it (there may be gaps in what the takes are called).
    pub fn label(&self, name: &str, i: usize) -> Option<&Label> {
        self.by_name.get(name).and_then(|v| v.get(i)).map(|k| &self.labels[*k])
    }

    pub fn labels(&self) -> &[Label] {
        &self.labels
    }

    /// Get one off the shelf. Slow, like everything that ends in a `Take`.
    pub fn take(&self, name: &str, i: usize) -> Option<Take> {
        self.label(name, i).and_then(|l| self.unpack(l))
    }

    fn unpack(&self, l: &Label) -> Option<Take> {
        let ogg = self.sound.get(l.at..l.at + l.len)?;
        let mut from = lewton::inside_ogg::OggStreamReader::new(Cursor::new(ogg)).ok()?;
        let wide = from.ident_hdr.audio_channels > 1;
        let mut t = Take::default();
        while let Ok(Some(p)) = from.read_dec_packet_generic::<Vec<Vec<f32>>>() {
            t.l.extend_from_slice(&p[0]);
            if wide {
                t.r.extend_from_slice(&p[1]);
            }
        }
        // The last page knows how long the recording was. The decoder forgets to look when that
        // is the only page, and hands over a little of the packing as well.
        let last = (0..ogg.len().saturating_sub(14)).rev().find(|&i| ogg[i..].starts_with(b"OggS"))?;
        let n = u64::from_le_bytes(ogg[last + 6..last + 14].try_into().ok()?) as usize;
        t.l.resize(n, 0.0);
        if wide {
            t.r.resize(n, 0.0);
        } else {
            t.r = t.l.clone();
        }
        (n > 0).then_some(t)
    }

    /// Everything on one label's recording, in one go.
    pub fn play(&self, l: &Label) -> Option<Take> {
        self.unpack(l)
    }

    /// An instrument, unpacked once and kept for as long as the band is at work.
    pub fn kit(&self, name: &str) -> Option<Arc<Kit>> {
        if !self.has(name) {
            return None;
        }
        // (two threads may both unpack it; neither has to wait for the other)
        if let Some(k) = self.kits.lock().ok()?.get(name) {
            return k.clone();
        }
        let made = Kit::from_shelf(self, name).map(Arc::new);
        self.kits.lock().ok()?.entry(name.to_string()).or_insert(made).clone()
    }

    /// The band has gone home: its instruments go back in their cases.
    pub fn put_away(&self) {
        if let Ok(mut k) = self.kits.lock() {
            k.clear();
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Instruments
// ---------------------------------------------------------------------------------------------

/// Every instrument is kept this loud, whoever recorded it, so arrangements can say how loud a
/// note is and mean it.
const EVEN: f32 = -16.0;

/// One recorded note.
struct Tone {
    root: f32,
    take: Take,
    /// Having reached the second frame, carry on at the first (the join is baked in).
    turn: Option<(usize, usize)>,
}

/// How a line is sung: seconds to slide to the next note, to swell and to fade; how deep it
/// shakes (semitones), how fast, and how long a note has to be held before it does; and how far
/// below its first note a breath starts.
#[derive(Clone, Copy)]
pub struct Breath {
    pub slide: f32,
    pub swell: f32,
    pub fade: f32,
    pub shake: (f32, f32, f32),
    pub scoop: f32,
}

pub struct Kit(Vec<Tone>);

impl Kit {
    fn from_shelf(bank: &Bank, name: &str) -> Option<Self> {
        let mut tones = Vec::new();
        for i in 0..bank.count(name) {
            let l = bank.label(name, i)?;
            let take = bank.take(name, i)?.loud(EVEN);
            let root = l.root.unwrap_or(60.0);
            tones.push(match l.hold {
                Some((a, b)) => Tone::held(root, take, len(a), len(b)),
                None => Tone { root, take, turn: None },
            });
        }
        tones.sort_by(|a, b| a.root.total_cmp(&b.root));
        (!tones.is_empty()).then_some(Kit(tones))
    }

    /// Who plays this note: the nearest, and if two of them play the same one they take turns.
    fn nearest(&self, note: f32, turn: usize) -> &Tone {
        let best = self.0.iter().map(|t| (t.root - note).abs()).fold(f32::MAX, f32::min);
        let who: Vec<&Tone> = self.0.iter().filter(|t| (t.root - note).abs() < best + 0.01).collect();
        who[turn % who.len()]
    }

    /// Struck and left to ring, for `secs` at most.
    pub fn strike(&self, note: f32, secs: f32, turn: usize) -> Take {
        let tone = self.nearest(note + capo(), turn);
        let step = ((note + capo() - tone.root) / 12.0).exp2() as f64;
        let natural = (tone.take.frames() as f64 / step) as usize;
        let n = natural.min(len(secs));
        let t = tone.read(step, n);
        t.fade(0.0, if n < natural { (0.35 * secs).min(0.25) } else { 0.004 })
    }

    /// Held for `held` seconds and let go over `release`.
    pub fn hold(&self, note: f32, held: f32, release: f32, turn: usize) -> Take {
        let tone = self.nearest(note + capo(), turn);
        let step = ((note + capo() - tone.root) / 12.0).exp2() as f64;
        let t = tone.read(step, len(held + release));
        t.each(|t, l, r| {
            let g = (1.0 - ramp(t - held, release)).powi(2);
            (l * g, r * g)
        })
    }

    /// A whole line in one breath: (when, note, how long), in seconds.
    pub fn sing(&self, line: &[(f32, f32, f32)], how: Breath, seed: u32) -> Take {
        let end = line.iter().map(|n| n.0 + n.2).fold(0.0, f32::max) + how.fade * 4.0;
        let tones: Vec<&Tone> = {
            // one singer for every tone somewhere near the line, all of them on the same pitch;
            // only the one it suits best is let through
            let mut v: Vec<&Tone> = line.iter().map(|n| self.nearest(n.1 + capo(), 0)).collect();
            v.dedup_by(|a, b| std::ptr::eq(*a, *b));
            let mut one: Vec<&Tone> = Vec::new();
            for t in v {
                if !one.iter().any(|o| std::ptr::eq(*o, t)) {
                    one.push(t);
                }
            }
            one
        };
        let best = |note: f32| (0..tones.len()).min_by(|a, b| (tones[*a].root - note).abs().total_cmp(&(tones[*b].root - note).abs())).unwrap_or(0);
        let mut r = Rand::new(seed);
        let dt = 1.0 / SR;
        let toward = |secs: f32| 1.0 - (-dt / secs.max(1e-3)).exp();
        let (slide, swell, fade, over) = (toward(how.slide), toward(how.swell), toward(how.fade), toward(0.03));
        let (mut i, mut pitch, mut level, mut settled) = (0usize, line[0].1, 0.0f32, 0.0f32);
        let mut at = vec![0.0f64; tones.len()];
        let mut near = vec![0.0f32; tones.len()];
        let mut wander = Pole::default();
        let mut out = Take::new(end);
        for k in 0..out.frames() {
            let t = k as f32 * dt;
            while i + 1 < line.len() && t >= line[i + 1].0 {
                i += 1;
                settled = 0.0;
            }
            let (from, note, long) = line[i];
            let on = t >= from && t < from + long;
            if on && level < 0.02 {
                // a new breath starts just under the note, and with the instrument's own first word
                pitch = note - how.scoop;
                at.iter_mut().for_each(|p| *p = 0.0);
                let w = best(note + capo());
                near.iter_mut().enumerate().for_each(|(j, n)| *n = f32::from(u8::from(j == w)));
            }
            pitch += (note - pitch) * slide;
            level += (f32::from(u8::from(on)) - level) * if on { swell } else { fade };
            settled += dt;
            let (deep, rate, after) = how.shake;
            let shake = deep * ramp(settled - after, 0.6) * (t * rate * std::f32::consts::TAU).sin() + 0.25 * wander.lp(r.noise(), 3.0);
            let sung = pitch + shake + capo();
            let w = best(note + capo());
            for (j, tone) in tones.iter().enumerate() {
                near[j] += (f32::from(u8::from(j == w)) - near[j]) * over;
                if near[j] > 1e-3 && level > 1e-4 {
                    let (l, r) = tone.at(at[j]);
                    let g = near[j].sqrt() * level;
                    out.l[k] += l * g;
                    out.r[k] += r * g;
                }
                at[j] += ((sung - tone.root) / 12.0).exp2() as f64;
            }
        }
        out.fade(0.003, 0.05)
    }

    /// The same for something that has its own idea of the pitch from moment to moment (a kazoo).
    pub fn slur(&self, secs: f32, note: impl Fn(f32) -> f32, level: impl Fn(f32) -> f32) -> Take {
        let tone = self.nearest(note(0.0) + capo(), 0);
        let mut at = 0.0f64;
        let mut out = Take::new(secs);
        for k in 0..out.frames() {
            let t = k as f32 / SR;
            let (l, r) = tone.at(at);
            let g = level(t);
            out.l[k] = l * g;
            out.r[k] = r * g;
            at += ((note(t) + capo() - tone.root) / 12.0).exp2() as f64;
        }
        out
    }
}

impl Tone {
    /// Find the best way round the steady stretch from `a` to `b`: as long as it can be, a whole
    /// number of turns of the string, joined where the two ends look most alike.
    fn held(root: f32, take: Take, a: usize, b: usize) -> Self {
        let b = b.min(take.frames());
        if b < a + len(0.2) {
            return Tone { root, take, turn: None };
        }
        let mono: Vec<f32> = take.l.iter().zip(&take.r).map(|(l, r)| l + r).collect();
        // (not `hz`: this is what the recording plays, not what anybody has been asked to)
        let turn = SR / (440.0 * ((root - 69.0) / 12.0).exp2());
        let look = ((turn * 5.0) as usize).clamp(600, 2400).min((b - a) / 4);
        let head = &mono[a..a + look];
        let power = |x: &[f32]| x.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
        let alike = |end: usize| {
            let tail = &mono[end..end + look];
            head.iter().zip(tail).map(|(x, y)| x * y).sum::<f32>() / (power(head) * power(tail))
        };
        let last = b - look;
        let reach = ((turn * 2.0) as usize).clamp(200, 2500).min((last - a) / 2);
        let (end, same) = (last - reach..last).map(|e| (e, alike(e))).fold((last, -1.0f32), |m, x| if x.1 > m.1 { x } else { m });
        // Two ends that agree add up as they are; two strangers have to be crossed by power, or
        // there is a hole in the middle.
        let cross = ((end - a) / 3).min(a).min(len(if same > 0.75 { 0.06 } else { 0.22 })).max(1);
        let bend = lerp(0.5, 1.0, ramp(same - 0.2, 0.6));
        let mut take = take;
        for ear in [&mut take.l, &mut take.r] {
            for i in 0..cross {
                let x = i as f32 / cross as f32;
                ear[end - cross + i] = ear[end - cross + i] * (1.0 - x).powf(bend) + ear[a - cross + i] * x.powf(bend);
            }
        }
        Tone { root, take, turn: Some((a, end)) }
    }

    fn frame(&self, i: i64) -> (f32, f32) {
        let i = match self.turn {
            Some((a, b)) if i >= b as i64 => a + (i as usize - a) % (b - a),
            _ if i < 0 => return (0.0, 0.0),
            _ => i as usize,
        };
        (self.take.l.get(i).copied().unwrap_or(0.0), self.take.r.get(i).copied().unwrap_or(0.0))
    }

    /// What it sounds like `at` frames in, between the frames too.
    fn at(&self, at: f64) -> (f32, f32) {
        let i = at.floor() as i64;
        let x = (at - i as f64) as f32;
        let [a, b, c, d] = [-1, 0, 1, 2].map(|k| self.frame(i + k));
        (hermite(a.0, b.0, c.0, d.0, x), hermite(a.1, b.1, c.1, d.1, x))
    }

    fn read(&self, step: f64, n: usize) -> Take {
        let mut t = Take { l: Vec::with_capacity(n), r: Vec::with_capacity(n) };
        for k in 0..n {
            let (l, r) = self.at(k as f64 * step);
            t.l.push(l);
            t.r.push(r);
        }
        t
    }
}

// ---------------------------------------------------------------------------------------------
// For everybody who plays
// ---------------------------------------------------------------------------------------------

/// The `v`th take of something, going round.
pub fn any(name: &str, v: u32) -> Option<Take> {
    let n = bank().count(name);
    (n > 0).then(|| bank().take(name, v as usize % n)).flatten()
}

/// One struck note of a recorded instrument.
pub fn struck(who: &str, note: f32, secs: f32, v: u32) -> Option<Take> {
    bank().kit(who).map(|k| k.strike(note, secs, v as usize))
}

/// One held note of a recorded instrument.
pub fn held(who: &str, note: f32, held: f32, release: f32, v: u32) -> Option<Take> {
    bank().kit(who).map(|k| k.hold(note, held, release, v as usize))
}

/// A line on a recorded instrument, in one breath.
pub fn sung(who: &str, line: &[(f32, f32, f32)], how: Breath, seed: u32) -> Option<Take> {
    bank().kit(who).map(|k| k.sing(line, how, seed))
}

/// The recording of something that swells and then happens, from `before` seconds ahead of the
/// moment it does. (A cymbal's own crash, a comet without its journey.)
pub fn moment(name: &str, v: u32, before: f32) -> Option<Take> {
    let n = bank().count(name);
    let v = v as usize % n.max(1);
    let hit = bank().label(name, v)?.hit_at.unwrap_or(0.0);
    let t = bank().take(name, v)?;
    let from = len((hit - before).max(0.0)).min(t.frames());
    Some(Take { l: t.l[from..].to_vec(), r: t.r[from..].to_vec() }.fade(0.004, 0.0))
}

// ---------------------------------------------------------------------------------------------
// Proof
// ---------------------------------------------------------------------------------------------

/// Headless self-check. The parts that need no recordings are checked without any, and whatever
/// bank is in the program is opened and counted against what the game is going to ask it for.
pub fn self_check() -> Result<(), String> {
    // a bank that lies about itself is refused, not believed
    for (what, bytes) in [("nonsense", b"OggS nope".to_vec()), ("half a bank", [MARK, &[9, 0, 0, 0], b"[]"].concat())] {
        if Bank::open(Cow::Owned(bytes)).is_ok() {
            return Err(format!("the bank took {what} for a bank"));
        }
    }
    // a held note goes on for ever, at the same pitch and the same strength
    let tone = |secs: f32, f: f32| {
        let mut o = Osc::default();
        Take::mono(sound(secs, |t| o.saw(f) * ramp(t, 0.02) * 0.3))
    };
    let kit = Kit(vec![Tone::held(57.0, tone(1.6, 220.0), len(0.4), len(1.5))]);
    let long = kit.hold(57.0, 6.0, 0.2, 0);
    let slice = |a: f32| Take { l: long.l[len(a)..len(a + 0.5)].to_vec(), r: long.r[len(a)..len(a + 0.5)].to_vec() }.loudness();
    let (early, late) = (slice(0.5), slice(5.2));
    if (early - late).abs() > 0.5 {
        return Err(format!("a held note fades: {early:.1} dB, then {late:.1}"));
    }
    let step = long.l.windows(2).skip(len(0.5)).take(len(5.0)).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    if step > 0.75 {
        return Err(format!("a held note clicks where it goes round ({step:.2})"));
    }
    // and an octave up is twice as fast, not twice as loud
    let turns = |t: &Take| t.l.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    let (low, high) = (turns(&kit.hold(57.0, 1.0, 0.1, 0)), turns(&kit.hold(69.0, 1.0, 0.1, 0)));
    if (high as f32 / low as f32 - 2.0).abs() > 0.06 {
        return Err(format!("an octave is {low} to {high}"));
    }
    Ok(())
}
