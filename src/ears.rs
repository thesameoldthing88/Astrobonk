//! Ears for people who cannot listen: `--render-audio <dir> [only]` records every effect, every
//! state of every score, a scripted fight on each world, a riot and sixty things happening in one
//! frame, all through the REAL mixer, with no window and no sound card. It writes WAV files, and
//! a report that says what a sound engineer would have said: too loud, clipped, a click at the
//! end, off centre, or indistinguishable from the one next to it.
//!
//! `only` narrows it to what contains that word ("sfx", "music", "fight", "moon", "crit"). The
//! numbers go to stdout and `report.txt`; `tools/dev/audio_sheet.py` draws the pictures.
//!
//! `--tape <file.wav>` is the other half: what a real run sounded like, with `--headless` in the
//! game's own time, and with `--dev` in a window by the clock on the wall (`audio::roll_tape`).

use crate::content::planets::PlanetKind;
use crate::messages::Sfx;
use crate::mixer::{Cmd, Cue, Job, Mixer, Mood, Studio};
use crate::reels::reels;
use crate::run::RunState;
use crate::score::{Role, Tune};
use crate::sfx::{self, Hold};
use crate::synth::*;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write as _};
use std::path::Path;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::Arc;

/// What a recording is like, in numbers.
struct Look {
    secs: f32,
    peak: f32,
    loud: f32,
    crest: f32,
    dc: f32,
    first: f32,
    last: f32,
    /// Where the middle of its energy is, and the hertz below which nine tenths of it lies.
    centre: f32,
    top: f32,
    /// Milliseconds to its loudest moment, and from there until it is a tenth of that for good.
    rise: f32,
    hang: f32,
    /// How much of a tone it is: 1 for a flute, near 0 for a sneeze.
    tone: f32,
}

fn to_db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

/// Power spectrum of up to the first 65,536 samples, by the oldest trick in the book.
fn spectrum(x: &[f32]) -> Vec<f32> {
    let n = x.len().clamp(4096, 65_536).next_power_of_two().min(65_536);
    let (mut re, mut im) = (vec![0.0f64; n], vec![0.0f64; n]);
    for (i, s) in x.iter().take(n).enumerate() {
        re[i.reverse_bits() >> (usize::BITS - n.trailing_zeros())] = *s as f64;
    }
    let mut half = 1;
    while half < n {
        let turn = -std::f64::consts::PI / half as f64;
        for k in 0..half {
            let (s, c) = (turn * k as f64).sin_cos();
            for i in (k..n).step_by(half * 2) {
                let j = i + half;
                let (a, b) = (re[j] * c - im[j] * s, re[j] * s + im[j] * c);
                re[j] = re[i] - a;
                im[j] = im[i] - b;
                re[i] += a;
                im[i] += b;
            }
        }
        half *= 2;
    }
    (0..n / 2).map(|i| (re[i] * re[i] + im[i] * im[i]) as f32).collect()
}

fn look(t: &Take) -> Look {
    let n = t.frames().max(1);
    let mid: Vec<f32> = t.l.iter().zip(&t.r).map(|(a, b)| (a + b) * 0.5).collect();
    let peak = t.peak();
    let rms = (t.l.iter().chain(&t.r).map(|x| (x * x) as f64).sum::<f64>() / (2 * n) as f64).sqrt() as f32;
    let mean = |v: &[f32]| (v.iter().map(|x| *x as f64).sum::<f64>() / n as f64) as f32;
    let p = spectrum(&mid);
    let hz_per = SR / (p.len() * 2) as f32;
    let all: f64 = p.iter().skip(1).map(|x| *x as f64).sum::<f64>().max(1e-20);
    let centre = p.iter().enumerate().skip(1).map(|(i, x)| i as f64 * *x as f64).sum::<f64>() / all * hz_per as f64;
    let (mut run, mut top) = (0.0f64, 0.0f32);
    for (i, x) in p.iter().enumerate().skip(1) {
        run += *x as f64;
        if run >= all * 0.9 {
            top = i as f32 * hz_per;
            break;
        }
    }
    let mut peaks: Vec<f32> = p.clone();
    peaks.sort_by(|a, b| b.total_cmp(a));
    let tone = (peaks.iter().take(p.len() / 200).map(|x| *x as f64).sum::<f64>() / all) as f32;
    let win = len(0.002);
    let env: Vec<f32> = mid.chunks(win).map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt()).collect();
    let (at, most) = env.iter().enumerate().fold((0, 0.0f32), |m, (i, x)| if *x > m.1 { (i, *x) } else { m });
    // the LAST moment it is still a tenth as strong: a knock with a pop behind it is one long
    // sound, not a short one
    let hang = env.iter().rposition(|x| *x > most * 0.1).unwrap_or(at) - at;
    Look {
        secs: n as f32 / SR,
        peak: to_db(peak),
        loud: t.loudness(),
        crest: to_db(peak) - to_db(rms),
        dc: mean(&t.l).abs().max(mean(&t.r).abs()),
        first: t.l.first().unwrap_or(&0.0).abs().max(t.r.first().unwrap_or(&0.0).abs()),
        last: t.l.last().unwrap_or(&0.0).abs().max(t.r.last().unwrap_or(&0.0).abs()),
        centre: centre as f32,
        top,
        rise: at as f32 * 2.0,
        hang: hang as f32 * 2.0,
        tone,
    }
}

/// What an ear keeps of a short sound: how loud each third of an octave is, every ten
/// milliseconds for the first half second, down to 45 dB under the loudest. The overall level
/// is taken out, so two sounds cannot be told apart merely because one of them shouts.
fn image(t: &Take) -> Vec<f32> {
    const STEPS: usize = 50;
    let mid: Vec<f32> = t.l.iter().zip(&t.r).map(|(a, b)| (a + b) * 0.5).collect();
    let mut out = Vec::new();
    let mut fc = 80.0;
    while fc < 12_000.0 {
        let (mut a, mut b) = (Svf::default(), Svf::default());
        let mut slot = [0.0f32; STEPS];
        for (i, x) in mid.iter().enumerate().take(len(0.01) * STEPS) {
            let y = b.run(a.run(*x, fc, 4.0).bp, fc, 4.0).bp;
            slot[i / len(0.01)] += y * y;
        }
        out.extend(slot);
        fc *= 1.26;
    }
    let most = out.iter().fold(1e-12f32, |m, x| m.max(*x));
    out.iter().map(|x| (10.0 * (x / most + 1e-12).log10()).max(-45.0)).collect()
}

/// Power in every third of an octave from 80 Hz to 12 kHz, for each tenth of a second.
fn thirds(t: &Take) -> Vec<Vec<f32>> {
    let mid: Vec<f32> = t.l.iter().zip(&t.r).map(|(a, b)| (a + b) * 0.5).collect();
    let win = len(0.1);
    let mut out = Vec::new();
    let mut fc = 80.0;
    while fc < 12_000.0 {
        let (mut a, mut b) = (Svf::default(), Svf::default());
        let mut slot = vec![0.0f32; mid.len().div_ceil(win).max(1)];
        for (i, x) in mid.iter().enumerate() {
            let y = b.run(a.run(*x, fc, 4.0).bp, fc, 4.0).bp;
            slot[i / win] += y * y;
        }
        out.push(slot);
        fc *= 1.26;
    }
    out
}

/// Decibels between two of those, over everywhere either of them has anything to say.
fn apart(a: &[f32], b: &[f32]) -> f32 {
    let (mut sum, mut n) = (0.0, 0);
    for (x, y) in a.iter().zip(b) {
        if x.max(*y) > -40.0 {
            sum += (x - y).abs();
            n += 1;
        }
    }
    sum / n.max(1) as f32
}

/// What a laptop makes of it: two speakers the size of a coin, and nothing below 250 Hz.
fn small(t: &Take) -> Take {
    let side = |v: &[f32]| {
        let (mut a, mut b) = (Svf::default(), Svf::default());
        v.iter().map(|x| b.run(a.run(*x, 250.0, 0.6).hp, 250.0, 0.9).hp).collect()
    };
    Take { l: side(&t.l), r: side(&t.r) }
}

/// Loudness over the whole of something long, the way it is measured for broadcast: 400 ms
/// windows, silence left out, then anything 10 dB below the rest left out.
fn programme(t: &Take) -> f32 {
    let win = len(0.4);
    let blocks: Vec<f64> = (0..t.frames().saturating_sub(win))
        .step_by(win / 2)
        .map(|i| {
            let part = Take { l: t.l[i..i + win].to_vec(), r: t.r[i..i + win].to_vec() };
            10f64.powf((part.loudness_over(0.4) as f64 + 0.691) / 10.0)
        })
        .collect();
    let level = |p: f64| -0.691 + 10.0 * p.max(1e-12).log10();
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let heard: Vec<f64> = blocks.iter().copied().filter(|p| level(*p) > -70.0).collect();
    let gate = level(mean(&heard)) - 10.0;
    let heard: Vec<f64> = heard.into_iter().filter(|p| level(*p) > gate).collect();
    level(mean(&heard)) as f32
}

/// The front page of a stereo WAV file of this many frames.
fn front_page(frames: u32) -> Vec<u8> {
    let (rate, bytes) = (SR as u32, frames.saturating_mul(4));
    let mut o = Vec::with_capacity(44);
    o.extend_from_slice(b"RIFF");
    o.extend_from_slice(&bytes.saturating_add(36).to_le_bytes());
    o.extend_from_slice(b"WAVEfmt ");
    o.extend_from_slice(&16u32.to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&2u16.to_le_bytes());
    o.extend_from_slice(&rate.to_le_bytes());
    o.extend_from_slice(&(rate * 4).to_le_bytes());
    o.extend_from_slice(&4u16.to_le_bytes());
    o.extend_from_slice(&16u16.to_le_bytes());
    o.extend_from_slice(b"data");
    o.extend_from_slice(&bytes.to_le_bytes());
    o
}

fn word(x: f32) -> [u8; 2] {
    ((x.clamp(-1.0, 1.0) * 32_767.0).round() as i16).to_le_bytes()
}

pub fn wav(path: &Path, t: &Take) {
    let mut o = front_page(t.frames() as u32);
    for (l, r) in t.l.iter().zip(&t.r) {
        o.extend_from_slice(&word(*l));
        o.extend_from_slice(&word(*r));
    }
    if let Err(e) = std::fs::write(path, o) {
        eprintln!("cannot write {}: {e}", path.display());
    }
}

/// A WAV file being written while it plays (`audio::roll_tape`). It is a whole file again
/// every second, because a game run under `timeout` is not given the chance to finish one.
pub struct Tape {
    file: BufWriter<File>,
    frames: u32,
    told: u32,
}

impl Tape {
    pub fn new(path: impl AsRef<Path>) -> std::io::Result<Self> {
        let mut file = BufWriter::new(File::create(path)?);
        file.write_all(&front_page(0))?;
        Ok(Tape { file, frames: 0, told: 0 })
    }

    pub fn write(&mut self, l: f32, r: f32) {
        // (a full disk is noticed by `catch_up`, a second at most from now)
        let _ = self.file.write_all(&word(l)).and_then(|_| self.file.write_all(&word(r)));
        self.frames += 1;
    }

    pub fn catch_up(&mut self) -> std::io::Result<()> {
        if self.frames - self.told < SR as u32 {
            return Ok(());
        }
        self.finish()
    }

    fn finish(&mut self) -> std::io::Result<()> {
        self.told = self.frames;
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&front_page(self.frames))?;
        self.file.seek(SeekFrom::End(0))?;
        self.file.flush()
    }
}

impl Drop for Tape {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

/// The seconds of it spent more than `under` decibels below how loud it is as a whole: all of
/// them, and the longest stretch at a time. (Rests, that is; or a hole, where none was meant.)
fn rests(t: &Take, under: f32) -> (f32, f32) {
    let (win, least) = (len(0.1), programme(t) - under);
    let (mut all, mut run, mut longest) = (0, 0, 0);
    for i in (0..t.frames().saturating_sub(win)).step_by(win) {
        let part = Take { l: t.l[i..i + win].to_vec(), r: t.r[i..i + win].to_vec() };
        run = if part.loudness() < least { run + 1 } else { 0 };
        all += usize::from(run > 0);
        longest = longest.max(run);
    }
    (all as f32 * 0.1, longest as f32 * 0.1)
}

/// The same recording twice, as against two that are only alike.
fn same(a: &Take, b: &Take) -> bool {
    let n = a.frames().min(b.frames());
    let (mut odd, mut all) = (0.0f32, 1e-12f32);
    for i in 0..n {
        odd += (a.l[i] - b.l[i]).powi(2) + (a.r[i] - b.r[i]).powi(2);
        all += a.l[i].powi(2) + a.r[i].powi(2);
    }
    a.frames().abs_diff(b.frames()) < len(0.05) && odd < all * 1e-3
}

/// A mixer with nobody attached, and the other end of its queue.
struct Booth {
    mixer: Mixer,
    say: SyncSender<Cmd>,
    /// The hardest the limiter ever leaned, and the most effects ever sounding.
    lean: f32,
    busiest: usize,
}

impl Booth {
    fn new(studio: &Arc<Studio>) -> Self {
        let (say, inbox) = sync_channel(1024);
        let b = Booth { mixer: Mixer::new(studio.clone(), inbox), say, lean: 1.0, busiest: 0 };
        // everything at full, so the report is about the sounds and not about the sliders
        b.tell(Cmd::Levels([1.0; 4]));
        b
    }

    fn tell(&self, c: Cmd) {
        let _ = self.say.try_send(c);
    }

    fn run(&mut self, secs: f32, into: &mut Take) {
        for i in 0..len(secs) {
            let (l, r) = self.mixer.frame();
            into.l.push(l);
            into.r.push(r);
            if i % 256 == 0 {
                // nobody here is in a hurry: whatever the mixer reached for is there next time
                while reels().serve() {}
                let (voices, gain, _) = self.mixer.peek();
                self.lean = self.lean.min(gain);
                self.busiest = self.busiest.max(voices);
            }
        }
    }
}

struct Report {
    text: String,
    bad: usize,
}

impl Report {
    fn say(&mut self, line: String) {
        println!("{line}");
        let _ = writeln!(self.text, "{line}");
    }

    fn check(&mut self, ok: bool, what: String) {
        if !ok {
            self.bad += 1;
        }
        self.say(format!("{} {what}", if ok { "  ok  " } else { " FAIL " }));
    }
}

/// Render it all. True if nothing in the report is wrong.
pub fn render(dir: &str, only: Option<&str>) -> bool {
    let root = Path::new(dir);
    if let Err(e) = std::fs::create_dir_all(root) {
        eprintln!("cannot make {dir}: {e}");
        return false;
    }
    // (the next flag is not the name of anything)
    let only = only.filter(|o| !o.starts_with("--"));
    let found = std::cell::Cell::new(0);
    let wants = |name: &str| {
        let yes = only.is_none_or(|o| name.to_lowercase().contains(&o.to_lowercase()));
        found.set(found.get() + usize::from(yes));
        yes
    };
    let mut rep = Report { text: String::new(), bad: 0 };

    let studio = Arc::new(Studio::default());
    let hands = std::thread::available_parallelism().map_or(2, |n| n.get());
    let t0 = std::time::Instant::now();
    // (`pebble --alone`: that score and nothing else, for whoever is writing it. A minute, and not nine)
    let alone = only.is_some() && std::env::args().any(|a| a == "--alone");
    if alone {
        for t in Tune::ALL.into_iter().filter(|t| t.exists() && wants(&format!("music {t:?}"))) {
            studio.perform(Job::Score(t));
        }
        scores(&studio, root, &wants, &mut rep);
        return rep.bad == 0;
    }
    for h in studio.open(hands) {
        if h.join().is_err() {
            rep.check(false, "a recording thread panicked".into());
        }
    }
    let (fx, music) = studio.weight();
    rep.say(format!(
        "recorded what the game needs in {:.2} s on {hands} threads: effects {:.1} MB, scores {:.1} MB",
        t0.elapsed().as_secs_f32(),
        fx as f32 / 1e6,
        music as f32 / 1e6
    ));
    // (the synth alone is under 100, a bank of recordings brings some four hundred clips, and every world
    // along the road has a score of its own, ten more. The long ones, a fight or a bed, are unpacked
    // when they are wanted and put away after: `reels.rs`)
    rep.check(fx + music < 210_000_000, format!("all of it fits in {:.0} MB", (fx + music) as f32 / 1e6));
    // and what it does not need yet
    for t in Tune::ALL.into_iter().filter(|t| studio.song(*t).is_none()) {
        rep.say(format!("({t:?} has no world of its own yet: the game does not record it, we do)"));
        studio.perform(Job::Score(t));
    }

    effects(&studio, root, &wants, &mut rep);
    scores(&studio, root, &wants, &mut rep);
    if wants("over") {
        over(&studio, &mut rep);
    }
    if wants("riot") {
        riot(&studio, root, &mut rep);
    }
    if wants("fight") {
        fights(&studio, root, only, &mut rep);
        crowd(&studio, root, &mut rep);
    }
    if let (0, Some(o)) = (found.get(), only) {
        rep.check(false, format!("nothing here is called '{o}'"));
    }
    rep.say(if rep.bad == 0 { "AUDIO OK".into() } else { format!("AUDIO: {} PROBLEMS", rep.bad) });
    let _ = std::fs::write(root.join("report.txt"), &rep.text);
    rep.bad == 0
}

fn effects(studio: &Arc<Studio>, root: &Path, wants: &dyn Fn(&str) -> bool, rep: &mut Report) {
    rep.say(format!(
        "\n{:14}{:>5}{:>7}{:>7}{:>7}{:>7}{:>9}{:>9}{:>8}{:>8}{:>7}{:>7}{:>6}{:>8}",
        "effect", "takes", "secs", "peak", "loud", "crest", "dc", "ends", "centre", "top", "rise", "hang", "tone", "laptop"
    ));
    let mut core: Vec<(Sfx, Vec<Vec<f32>>)> = Vec::new();
    let mut cast: Vec<(String, Vec<f32>)> = Vec::new();
    for &s in sfx::ALL {
        let Some(takes) = studio.effect(s) else {
            rep.check(false, format!("{s:?} was never recorded"));
            continue;
        };
        if !wants(&format!("sfx {s:?}")) {
            continue;
        }
        if takes.clips.iter().all(|c| c.frames() < len(0.02)) {
            rep.say(format!("({s:?} is only ever a recording, and there is none)"));
            continue;
        }
        for (of, take, clip) in takes.families.iter().enumerate().flat_map(|(of, (a, b))| (*a..*b).map(move |i| (of, i - a, &takes.clips[i]))) {
            let n = takes.families[of].1 - takes.families[of].0;
            // (the second kind of a thing that comes in kinds is its number 1)
            let which = if of > 0 { format!("{s:?}{of}") } else { format!("{s:?}") };
            // the clip by itself, for what is wrong with IT
            let dry = clip.again();
            let l = look(&dry);
            let lost = small(&dry).loudness() - l.loud;
            if take == 0 && (of == 0 || !takes.by_key) {
                rep.say(format!(
                    "{:14}{n:>5}{:7.2}{:7.1}{:7.1}{:7.1}{:9.5}{:9.5}{:8.0}{:8.0}{:7.0}{:7.0}{:6.2}{lost:8.1}",
                    which,
                    l.secs,
                    l.peak,
                    l.loud,
                    l.crest,
                    l.dc,
                    l.first.max(l.last),
                    l.centre,
                    l.top,
                    l.rise,
                    l.hang,
                    l.tone
                ));
            }
            if takes.by_key && of > 0 {
                continue; // the same thing in another key
            }
            let level = db(l.peak);
            if l.loud < -60.0 {
                rep.check(false, format!("{which} take {take} is silent"));
            }
            if l.first.max(l.last) > level * 0.004 {
                rep.check(false, format!("{which} take {take} clicks at the ends ({:.4}, {:.4})", l.first, l.last));
            }
            if l.dc > level * 0.01 {
                rep.check(false, format!("{which} take {take} is off centre ({:.4})", l.dc));
            }
            if l.peak > 2.0 {
                rep.check(false, format!("{which} take {take} peaks at {:+.1} dB", l.peak));
            }
            if lost < -7.0 {
                rep.check(false, format!("{which} take {take} is all bass: a laptop loses {:.1} dB of it", -lost));
            }
            let from = takes.families[of].0;
            if let Some(i) = (0..take).find(|i| same(&takes.clips[from + i].again(), &dry)) {
                rep.check(false, format!("{which} takes {i} and {take} are one and the same"));
            }
            if take == 0 {
                cast.push((which.clone(), image(&dry)));
            }
            // and as the player hears it, in its room
            let mut b = Booth::new(studio);
            let mut out = Take::default();
            b.run(0.02, &mut out);
            out = Take::default();
            b.tell(Cmd::Play(Cue { of: of as u8, take: Some(take as u8), ..Cue::new(s) }));
            b.run(l.secs + 1.4, &mut out);
            wav(&root.join(format!("sfx_{which}_{take}.wav")), &out.trim());
            if matches!(s, Sfx::Hit | Sfx::Crit | Sfx::Kill | Sfx::Pickup | Sfx::Hurt) {
                // (a blow with the alarm in it and one without are two sounds, on purpose)
                if take == 0 || (s == Sfx::Hurt && take == sfx::HURT_NEWS) {
                    core.push((s, Vec::new()));
                }
                if let Some(c) = core.last_mut() {
                    c.1.push(image(&dry));
                }
            }
        }
    }
    for h in Hold::ALL {
        if wants(&format!("sfx hold {h:?}")) {
            let t = h.record();
            let twice = Take { l: [t.l.clone(), t.l.clone()].concat(), r: [t.r.clone(), t.r.clone()].concat() };
            let seam = (t.l[0] - t.l[t.frames() - 1]).abs();
            let usual = t.l.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
            rep.check(seam <= usual * 1.2, format!("{h:?} loops without a seam (step {seam:.4}, its own largest {usual:.4})"));
            wav(&root.join(format!("hold_{h:?}.wav")), &twice);
        }
    }
    if wants("sfx heart") {
        // by itself, from resting to running
        let mut b = Booth::new(studio);
        let mut out = Take::default();
        for i in 0..18 {
            b.tell(Cmd::Mood(Mood { fear: 1.0, pulse: 60.0 + 4.0 * i as f32, ..Mood::default() }));
            b.run(1.0, &mut out);
        }
        let lost = small(&out).loudness() - out.loudness();
        rep.check(lost > -9.0, format!("the heart is heard on a laptop, {:.1} dB down", -lost));
        wav(&root.join("heart.wav"), &out);
    }
    // Nobody in the cast may be somebody else in a hat: a row that has been given a neighbour's
    // recipe until it gets one of its own has a way of never getting it. (Two of them did sound
    // alike to begin with; these are the twelve that are closest.)
    let mut pairs: Vec<(f32, &str, &str)> = Vec::new();
    for (i, (a, x)) in cast.iter().enumerate() {
        pairs.extend(cast[..i].iter().map(|(b, y)| (apart(x, y), a.as_str(), b.as_str())));
    }
    if !pairs.is_empty() {
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let alike: Vec<String> = pairs.iter().take(12).map(|(d, a, b)| format!("{a} and {b} {d:.1}")).collect();
        rep.check(pairs[0].0 > 3.0, format!("{} sounds are {} different sounds (dB apart: {})", cast.len(), cast.len(), alike.join(", ")));
    }
    // eyes closed, you can tell the five apart: the closest any take of one gets to any take of
    // another is further than two takes of the same one usually are
    let usual = |takes: &[Vec<f32>]| {
        let mut d: Vec<f32> = takes.windows(2).map(|w| apart(&w[0], &w[1])).collect();
        d.sort_by(f32::total_cmp);
        d.get(d.len() / 2).copied().unwrap_or(0.0)
    };
    for i in 0..core.len() {
        for j in i + 1..core.len() {
            let ((a, x), (b, y)) = (&core[i], &core[j]);
            if a == b {
                continue;
            }
            let d = x.iter().flat_map(|p| y.iter().map(move |q| apart(p, q))).fold(f32::MAX, f32::min);
            let own = usual(x).max(usual(y));
            rep.check(d > own * 1.2 && d > 9.0, format!("{a:?} is not {b:?}: {d:.1} dB apart at the closest (two takes of one of them, usually {own:.1})"));
        }
    }
    // gems, one after another, on each world
    for t in Tune::ALL.into_iter().filter(|t| t.exists()) {
        if !wants(&format!("sfx gems {t:?}")) {
            continue;
        }
        let mut b = Booth::new(studio);
        b.tell(Cmd::Levels([1.0, 0.0, 1.0, 1.0]));
        b.tell(Cmd::Song(Some(t), 0.0));
        let mut out = Take::default();
        b.run(0.3, &mut out);
        for i in 0..46 {
            b.tell(Cmd::Gem { pan: ((i * 7) % 5) as f32 * 0.4 - 0.8 });
            b.run(0.12, &mut out);
        }
        b.run(1.5, &mut out);
        wav(&root.join(format!("gems_{t:?}.wav")), &out);
    }
}

/// The worlds somebody is fought on.
fn fought() -> impl Iterator<Item = PlanetKind> {
    crate::content::journey::fights().map(|(world, _)| world)
}

fn scores(studio: &Arc<Studio>, root: &Path, wants: &dyn Fn(&str) -> bool, rep: &mut Report) {
    rep.say(format!("\n{:22}{:>8}{:>8}{:>8}{:>8}{:>10}", "score", "secs", "loud", "peak", "leans", "MB"));
    let states = [
        ("calm", Mood { heat: 0.0, ..Mood::default() }),
        ("horde", Mood { heat: 1.0, ..Mood::default() }),
        ("boss", Mood { heat: 0.8, boss: true, ..Mood::default() }),
        ("static", Mood { heat: 1.0, sour: 1.0, pulse: 84.0, fear: 1.0, ..Mood::default() }),
        ("boss_static", Mood { heat: 1.0, boss: true, sour: 1.0, pulse: 84.0, fear: 1.0, ..Mood::default() }),
    ];
    for t in Tune::ALL.into_iter().filter(|t| t.exists()) {
        let Some(song) = studio.song(t) else {
            if wants(&format!("music {t:?}")) {
                rep.check(false, format!("{t:?} was never recorded"));
            }
            continue;
        };
        let has = |r: Role| song.tracks.iter().any(|t| t.role == r);
        rep.check((!song.notes.is_empty() || has(Role::Boss)) && song.notes.windows(2).all(|w| w[0].at <= w[1].at), format!("{} is written in order", song.name));
        for (name, mood) in states {
            let alone = matches!(t, Tune::Title | Tune::Home | Tune::Camp) || (has(Role::Boss) && name != "static");
            if !wants(&format!("music {t:?} {name}")) || (mood.boss && !song.has_boss) || (name != "calm" && alone) {
                continue;
            }
            let page = usize::from(mood.boss) + usize::from(mood.boss && mood.sour > 0.0);
            let part = song.parts[page.min(song.parts.len() - 1)];
            // once round, and a little over, so the join can be heard (a recorded fight is a lap
            // of each of its takes, and it takes a moment to begin)
            let laps: f32 = song.tracks.iter().filter(|t| matches!(t.role, Role::Fight | Role::Boss)).map(|t| reels().label(t.reel).secs).sum();
            let round = if has(Role::Boss) || (name != "calm" && laps > 0.0) { laps } else { (part.end - part.start) as f32 / SR };
            let secs = round + 6.0;
            let mut b = Booth::new(studio);
            b.tell(Cmd::Mood(mood));
            b.tell(Cmd::Song(Some(t), 0.0));
            if mood.sour > 0.0 {
                b.tell(Cmd::Hold(Hold::Radio, 1.0, 1.0));
                b.tell(Cmd::Hold(Hold::Breath, 1.0, 1.0));
            }
            let mut out = Take::default();
            if mood.boss {
                // let it turn the page first
                b.run(song.bar / SR + 0.05, &mut out);
                out = Take::default();
            }
            b.run(secs, &mut out);
            let bytes = song.clips.iter().map(|c| c.bytes()).sum::<usize>();
            rep.say(format!(
                "{:22}{secs:8.1}{:8.1}{:8.1}{:8.1}{:10.1}",
                format!("{} {name}", song.name),
                programme(&out),
                to_db(out.peak()),
                to_db(b.lean),
                bytes as f32 / 1e6
            ));
            if to_db(b.lean) < -1.0 {
                rep.check(false, format!("{} {name} leans on the limiter by itself", song.name));
            }
            if t == Tune::DarkMoon && name == "calm" {
                // what frightens you in a cellar is that it stops
                let (all, longest) = rests(&out, 15.0);
                rep.check(all >= 6.0 && longest >= 1.5, format!("the Dark Moon holds its breath: {all:.1} s of {secs:.0}, up to {longest:.1} at a time"));
            }
            wav(&root.join(format!("music_{t:?}_{name}.wav")), &out);
        }
    }
    // The worst moment of a run is the boss and The Static at once, and it has to have a band in
    // it: not the radio and not the heart, which are there anyway, but somebody playing. (Once
    // there was nobody. Each of the two had been told that the other had the tune.)
    for w in fought().filter(|w| wants(&format!("music {:?} boss_static", crate::music::world_tune(*w)))) {
        let on = crate::music::boss_tune(w).unwrap_or_else(|| crate::music::world_tune(w));
        let mut b = Booth::new(studio);
        let (mut before, mut after) = (Take::default(), Take::default());
        b.tell(Cmd::Mood(Mood { heat: 1.0, boss: true, ..Mood::default() }));
        b.tell(Cmd::Song(Some(on), 0.0));
        b.run(4.0, &mut Take::default());
        b.run(30.0, &mut before);
        b.tell(Cmd::Mood(Mood { heat: 1.0, boss: true, sour: 1.0, ..Mood::default() }));
        b.run(4.0, &mut Take::default());
        b.run(60.0, &mut after);
        let (was, is, hole) = (programme(&before), programme(&after), rests(&after, 20.0).1);
        rep.check(is > was - 5.0 && hole < 2.5, format!("when The Static finds the boss on {w:?} somebody plays on: {is:.1} LUFS after {was:.1}, no hole longer than {hole:.1} s"));
    }
}

/// Whether each effect can be heard OVER the band. An ear loses a sound when, in every stretch
/// of pitch the sound lives in, something else is louder; so it is enough to stand clear in a
/// couple of them, or a good deal clear in one (which is all a pure note has). The number is
/// how far the effect stands out in its second best third of an octave, or its best less six,
/// against the music on a loud beat.
fn over(studio: &Arc<Studio>, rep: &mut Report) {
    use Sfx::*;
    // what must never be missed, what should always please, and what is only there to be felt
    // (a boss arrives in silence: the band has stopped)
    let must = [Hurt, Whine, Tag, BossRoar, SporePop, Chomp, Slam, StaticRise];
    let should = [Crit, Kill, Pickup, Bonk, LevelUp, Boon, Shield, ChestPop, Heal, Coin];
    let may = [Hit, Pot, Spore];
    let alone = |cue: Cue| {
        let mut b = Booth::new(studio);
        let mut out = Take::default();
        b.run(0.02, &mut out);
        out = Take::default();
        b.tell(Cmd::Play(cue));
        // (some of them take their time)
        b.run(if cue.sfx == StaticRise { 3.6 } else { 1.2 }, &mut out);
        thirds(&out).iter().map(|v| v.iter().copied().fold(0.0f32, f32::max)).collect::<Vec<f32>>()
    };
    // Every kind there is of it: what has five throats is as clear as the least clear of them.
    // (The first floor of a level-up is the humblest: `audio::play_sfx`.)
    let shape = |s: &Sfx| {
        let kinds = studio.effect(*s).map_or(1, |t| if t.by_key { 1 } else { t.families.len() });
        let db = if *s == LevelUp { -2.0 } else { 0.0 };
        (0..kinds).map(|of| alone(Cue { take: Some(0), of: of as u8, db, ..Cue::new(*s) })).collect::<Vec<_>>()
    };
    // What it is called, how far it has to stand out, and how far with The Static and a boss both
    // there: then everybody stands closer together, and the desk makes the room (`riot`).
    let mut shapes: Vec<(String, [f32; 2], Vec<Vec<f32>>)> = Vec::new();
    shapes.extend(must.iter().map(|s| (format!("{s:?}"), [9.0, 7.5], shape(s))));
    // (only a knock on the suit, but he has to know that he is being eaten)
    shapes.push(("a bite".into(), [3.0, 1.5], vec![alone(Cue { of: 1, db: -3.0, ..Cue::new(Hurt) })]));
    shapes.extend(should.iter().map(|s| (format!("{s:?}"), [6.0; 2], shape(s))));
    // (a hit is small and polite, but it is the answer to every swing)
    shapes.extend(may.iter().map(|s| (format!("{s:?}"), [if *s == Hit { 4.0 } else { -2.0 }; 2], shape(s))));
    rep.say(format!("\n{:22}{}", "stands out by (dB)", shapes.iter().map(|(s, ..)| format!("{s:>11}")).collect::<String>()));
    for w in fought() {
        let t = crate::music::world_tune(w);
        for (name, mood) in [
            ("horde", Mood { heat: 1.0, ..Mood::default() }),
            ("boss", Mood { heat: 1.0, boss: true, ..Mood::default() }),
            ("static", Mood { heat: 1.0, sour: 1.0, pulse: 84.0, fear: 1.0, ..Mood::default() }),
            ("boss + static", Mood { heat: 1.0, boss: true, sour: 1.0, pulse: 84.0, fear: 1.0, ..Mood::default() }),
        ] {
            let mut b = Booth::new(studio);
            let on = if mood.boss { crate::music::boss_tune(w).unwrap_or(t) } else { t };
            // (into the fight first: The Static finds everybody in the middle of one)
            b.tell(Cmd::Mood(Mood { sour: 0.0, ..mood }));
            b.tell(Cmd::Song(Some(on), 0.0));
            b.run(6.0, &mut Take::default());
            b.tell(Cmd::Mood(mood));
            if mood.sour > 0.0 {
                b.tell(Cmd::Hold(Hold::Radio, 1.0, 1.0));
                b.tell(Cmd::Hold(Hold::Breath, 1.0, 1.0));
            }
            let mut bed = Take::default();
            b.run(4.0, &mut bed);
            bed = Take::default();
            b.run(26.0, &mut bed);
            let loud: Vec<f32> = thirds(&bed)
                .into_iter()
                .map(|mut v| {
                    v.sort_by(f32::total_cmp);
                    v[v.len() * 3 / 4]
                })
                .collect();
            let mut line = format!("{:22}", format!("{t:?} {name}"));
            let mut lost = Vec::new();
            for (s, need, kinds) in &shapes {
                let stands = |x: &Vec<f32>| {
                    let mut clear: Vec<f32> = x.iter().zip(&loud).map(|(a, b)| 10.0 * (a / b.max(1e-12) + 1e-9).log10()).collect();
                    clear.sort_by(|a, b| b.total_cmp(a));
                    clear[1].max(clear[0] - 6.0)
                };
                let clear = kinds.iter().map(stands).fold(f32::MAX, f32::min);
                let _ = write!(line, "{clear:11.1}");
                if clear < need[usize::from(mood.boss && mood.sour > 0.0)] {
                    lost.push(s.as_str());
                }
            }
            rep.say(line);
            rep.check(lost.is_empty(), format!("everything that matters is heard over {t:?}, {name}{}{}", if lost.is_empty() { "" } else { ", except " }, lost.join(", ")));
        }
    }
}

/// Whether what is about HIM is still heard in the middle of the maddest run on record: two bots
/// with six finished weapons each, in sounds a second as the smoke counted them. The same riot
/// is played twice, once with the cues turned down to nothing, so the difference is what each
/// cue adds to it, after everything the desk did to make room. And then all of it again with The
/// Static in the room, on the world that leaves the least.
fn riot(studio: &Arc<Studio>, root: &Path, rep: &mut Report) {
    use Sfx::*;
    let crowd = [
        (Kill, 36.0),
        (Twinkle, 18.0),
        (Hit, 11.0),
        (Pickup, 9.5),
        (Step, 9.0),
        (Coin, 8.0),
        (Crit, 6.0),
        (Splat, 5.0),
        (Whoosh, 3.0),
        (Whoopee, 1.3),
        (Toll, 0.5),
        (Heal, 0.5),
        (Discharge, 0.4),
        // (and the guns, which are worn by then: `foley::Worn`)
        (Pew, 5.0),
        (Rivet, 3.5),
        (Thwip, 4.0),
        (Zap, 2.0),
        (Rocket, 1.5),
        (Boom, 2.5),
        (Drone, 2.0),
        (Twang, 1.0),
        (Frost, 0.8),
    ];
    let gun = |s: Sfx| matches!(s, Pew | Rivet | Thwip | Zap | Rocket | Drone | Twang | Frost);
    // (hurt twice over: the second time in a beating, where there is no alarm in it)
    let cues = [Hurt, Hurt, Whine, Tag, BossRoar, BossRoar, SporePop, Chomp, Slam, Comet, StaticRise, BossArrive, LevelUp, ChestPop];
    const ROUNDS: usize = 3;
    // (in sixtieths of a second: some of them take their time, and are loudest at the end)
    let (lead, every) = (480, 222);
    let play = |aloud: bool, world: PlanetKind, sour: f32| {
        let (mut b, mut r, mut out) = (Booth::new(studio), Rand::new(4), Take::default());
        b.tell(Cmd::Mood(Mood { heat: 1.0, boss: true, sour, pulse: 84.0 * sour, fear: sour, ..Mood::default() }));
        b.tell(Cmd::Song(Some(crate::music::boss_tune(world).unwrap_or_else(|| crate::music::world_tune(world))), 0.0));
        b.tell(Cmd::Hold(Hold::Radio, sour, 1.0));
        b.tell(Cmd::Hold(Hold::Breath, sour, 1.0));
        for i in 0..lead + every * ROUNDS * cues.len() {
            for (s, often) in crowd {
                if r.unit() < often / 60.0 {
                    let (pitch, level) = if s == Kill { (r.range(-4.0, 4.0), r.range(-6.0, 0.0)) } else { (0.0, if gun(s) { -5.0 } else { 0.0 }) };
                    b.tell(Cmd::Play(Cue { pan: r.noise() * 0.8, pitch, db: level, ..Cue::new(s) }));
                }
            }
            if i >= lead {
                let (which, tick) = ((i - lead) / every % cues.len(), (i - lead) % every);
                let beating = which == 1;
                if tick == 0 && beating {
                    b.tell(Cmd::Play(Cue { db: -200.0, ..Cue::new(Hurt) }));
                }
                if tick == if beating { 30 } else { 0 } {
                    b.tell(Cmd::Play(Cue { db: if aloud { 0.0 } else { -200.0 }, ..Cue::new(cues[which]) }));
                }
            }
            b.run(1.0 / 60.0, &mut out);
        }
        (out, b.lean)
    };
    let less = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a - b).collect();
    rep.say(format!("\n{:22}{}", "out of a riot by (dB)", cues.map(|s| format!("{:>11}", format!("{s:?}"))).concat()));
    for (name, world, sour) in [("riot", PlanetKind::Moon, 0.0), ("riot_in_the_static", PlanetKind::DarkMoon, 1.0)] {
        let ((with, lean), (without, _)) = (play(true, world, sour), play(false, world, sour));
        let (cue, bed) = (thirds(&Take { l: less(&with.l, &without.l), r: less(&with.r, &without.r) }), thirds(&without));
        let (mut line, mut lost) = (format!("{:22}", format!("{world:?}{}", if sour > 0.0 { " + static" } else { "" })), Vec::new());
        for (i, s) in cues.iter().enumerate() {
            let mut heard = [0.0f32; ROUNDS];
            for (n, h) in heard.iter_mut().enumerate() {
                // in tenths of a second: each stretch of pitch at the moment the cue is loudest
                // there, against the crowd in the second around it
                let (from, to) = ((lead + every * (n * cues.len() + i)) / 6, (lead + every * (n * cues.len() + i + 1)) / 6);
                let mut clear: Vec<f32> = cue
                    .iter()
                    .zip(&bed)
                    .map(|(c, b)| {
                        let (at, most) = (from..to).fold((from, 0.0f32), |m, i| if c[i] > m.1 { (i, c[i]) } else { m });
                        let mut b = b[at.saturating_sub(5).max(from)..(at + 7).min(to)].to_vec();
                        b.sort_by(f32::total_cmp);
                        10.0 * (most / b[b.len() * 3 / 4].max(1e-12) + 1e-9).log10()
                    })
                    .collect();
                clear.sort_by(|a, b| b.total_cmp(a));
                *h = clear[1].max(clear[0] - 6.0);
            }
            heard.sort_by(f32::total_cmp);
            let _ = write!(line, "{:11.1}", heard[ROUNDS / 2]);
            if heard[ROUNDS / 2] < 6.0 {
                lost.push(format!("{s:?}"));
            }
        }
        rep.say(line);
        rep.check(lost.is_empty(), format!("everything that is about him is heard in a {}{}{}", name.replace('_', " "), if lost.is_empty() { "" } else { ", except " }, lost.join(", ")));
        let alone = Take { l: without.l[len(2.0)..len(8.0)].to_vec(), r: without.r[len(2.0)..len(8.0)].to_vec() };
        let loud = programme(&alone);
        rep.check(loud < -14.0, format!("which by itself is {loud:.1} LUFS, peaks at {:.3}, and has the limiter leaning {:.1} dB", with.peak(), to_db(lean)));
        let once = lead * len(1.0) / 60 + every * cues.len() * len(1.0) / 60;
        wav(&root.join(format!("{name}.wav")), &Take { l: with.l[..once].to_vec(), r: with.r[..once].to_vec() });
    }
}

/// A run on each world in two minutes: nobody about, then everybody, then the boss, then The
/// Static, then the end. Every cue lands where the game would have put it.
fn fights(studio: &Arc<Studio>, root: &Path, only: Option<&str>, rep: &mut Report) {
    rep.say(format!("\n{:22}{:>8}{:>8}{:>8}{:>8}{:>10}", "fight", "secs", "loud", "peak", "leans", "voices"));
    for w in fought() {
        let t = crate::music::world_tune(w);
        let theirs = crate::music::boss_tune(w);
        if only.is_some_and(|o| o.to_lowercase().contains("fight ") && !o.to_lowercase().contains(&format!("{t:?}").to_lowercase())) {
            continue;
        }
        let mut b = Booth::new(studio);
        let mut out = Take::default();
        let mut r = Rand::new(99);
        b.tell(Cmd::Song(Some(t), 0.0));
        let mut mood = Mood::default();
        let step = 1.0 / 60.0;
        let mut now = 0.0f32;
        let mut next_swing = 2.0f32;
        while now < 122.0 {
            let was = now;
            now += step;
            let at = |x: f32| was < x && now >= x;
            let heat = if now < 62.0 { ((now - 8.0) / 40.0).clamp(0.0, 1.0) } else if now < 76.0 { 0.0 } else { ((now - 76.0) / 12.0).clamp(0.0, 1.0) };
            mood.heat = heat;
            mood.boss = (46.0..62.0).contains(&now);
            mood.sour = f32::from(u8::from(now > 90.0));
            mood.fear = mood.sour;
            mood.pulse = 66.0 + (now - 90.0).max(0.0) * 1.6;
            mood.hush = f32::from(u8::from((22.0..25.0).contains(&now)));
            if now > 114.0 {
                // he is down: nothing beats any more
                mood = Mood::default();
            }
            b.tell(Cmd::Mood(mood));
            let fighting = now < 114.0 && mood.hush == 0.0;
            // (as a real run goes: a swing hits nothing, then something, then three things at once)
            if fighting && now > next_swing {
                next_swing += 0.75 - 0.35 * heat;
                b.tell(Cmd::Play(Cue { db: -5.0, pitch: 3.0, ..Cue::new(Sfx::Whoosh) }));
            }
            if fighting && r.unit() < (1.0 + 12.0 * heat) * step {
                b.tell(Cmd::Play(Cue { pan: r.noise() * 0.5, pitch: r.range(-4.0, 2.0), db: r.range(-4.0, 4.0), ..Cue::new(Sfx::Hit) }));
            }
            let kills = heat * heat * 16.0 + 0.7;
            if fighting && r.unit() < kills * step {
                b.tell(Cmd::Play(Cue { pan: r.noise() * 0.8, pitch: r.range(-4.0, 4.0), db: r.range(-6.0, 0.0), ..Cue::new(Sfx::Kill) }));
                b.tell(Cmd::Play(Cue { pan: r.noise() * 0.4, late: 0.965, ..Cue::new(Sfx::Twinkle) }));
            }
            if fighting && r.unit() < kills * 0.8 * step {
                b.tell(Cmd::Gem { pan: r.noise() * 0.5 });
            }
            if fighting && r.unit() < kills * 0.16 * step {
                b.tell(Cmd::Play(Cue::new(Sfx::Crit)));
            }
            if fighting && r.unit() < kills * 0.05 * step {
                b.tell(Cmd::Play(Cue::new(Sfx::Coin)));
            }
            for (when, what) in [
                (12.0, Sfx::Hurt),
                (16.0, Sfx::Jump),
                (16.6, Sfx::Land),
                (18.0, Sfx::Pot),
                (22.0, Sfx::LevelUp),
                (25.0, Sfx::Click),
                (28.0, Sfx::Chest),
                (30.5, Sfx::ChestPop),
                (34.0, Sfx::BigKill),
                (36.0, Sfx::Hurt),
                (40.0, Sfx::Evolve),
                (45.5, Sfx::BossArrive),
                (50.0, Sfx::BossRoar),
                (52.0, Sfx::Hurt),
                (56.5, Sfx::BossRoar),
                (57.5, Sfx::Slam),
                (62.0, Sfx::BossDown),
                (70.0, Sfx::Shrine),
                (89.5, Sfx::StaticRise),
                (97.0, Sfx::Hurt),
                (104.0, Sfx::Hurt),
                (112.0, Sfx::Hurt),
            ] {
                if at(when) {
                    b.tell(Cmd::Play(Cue::new(what)));
                }
            }
            if let Some(theirs) = theirs {
                // (as the conductor would: `Conductor::follow`)
                for (when, song, fade) in [(45.5, None, 0.5), (47.4, Some(theirs), 0.05), (62.0, None, 0.12), (66.4, Some(t), 0.3)] {
                    if at(when) {
                        b.tell(Cmd::Song(song, fade));
                    }
                }
            }
            if at(70.4) {
                // the magnet shrine: the planet gives, all at once
                for _ in 0..90 {
                    b.tell(Cmd::Gem { pan: r.noise() });
                }
            }
            if at(90.0) {
                b.tell(Cmd::Hold(Hold::Radio, 1.0, 1.0));
                b.tell(Cmd::Hold(Hold::Breath, 1.0, 1.0));
            }
            if at(114.0) {
                b.tell(Cmd::TapeStop(1.3));
                b.tell(Cmd::Hold(Hold::Radio, 0.0, 1.0));
                b.tell(Cmd::Hold(Hold::Breath, 0.0, 1.0));
                b.tell(Cmd::Play(Cue { late: 1.1, ..Cue::new(Sfx::Death) }));
            }
            b.run(step, &mut out);
        }
        rep.say(format!("{:22}{now:8.1}{:8.1}{:8.1}{:8.1}{:10}", format!("{t:?}"), programme(&out), to_db(out.peak()), to_db(b.lean), b.busiest));
        rep.check(out.peak() < 0.95, format!("the fight on {t:?} never clips (peak {:.3})", out.peak()));
        rep.check(b.lean > db(-7.0), format!("the limiter only ever leans, on {t:?} ({:.1} dB at worst)", to_db(b.lean)));
        wav(&root.join(format!("fight_{t:?}.wav")), &out);
    }
}

/// Everything there is, in one frame, on top of the boss.
fn crowd(studio: &Arc<Studio>, root: &Path, rep: &mut Report) {
    let mut b = Booth::new(studio);
    let mut out = Take::default();
    let t0 = std::time::Instant::now();
    b.tell(Cmd::Mood(Mood { heat: 1.0, boss: true, ..Mood::default() }));
    b.tell(Cmd::Song(Some(Tune::Moon), 0.0));
    b.run(3.0, &mut out);
    for _ in 0..3 {
        for s in sfx::ALL {
            b.tell(Cmd::Play(Cue::new(*s)));
        }
        for i in 0..20 {
            b.tell(Cmd::Play(Cue { late: i as f32 * 0.024, ..Cue::new(Sfx::Kill) }));
            b.tell(Cmd::Gem { pan: 0.0 });
        }
        b.run(1.0, &mut out);
    }
    b.run(2.0, &mut out);
    // it has to be done before the card asks for more, in a debug build and on a tired laptop
    let cost = t0.elapsed().as_secs_f32() / (out.frames() as f32 / SR);
    let peak = out.peak();
    rep.check(peak < 0.95, format!("{} things at once peak at {peak:.3}, the limiter leaning {:.1} dB, {} voices", sfx::ALL.len() + 20, to_db(b.lean), b.busiest));
    rep.check(cost < 0.25, format!("and take {:.1} % of one core", cost * 100.0));
    wav(&root.join("crowd.wav"), &out);
    // and the other way round, two in one breath: a friend's shot from over there, then his own
    let shot = |first: Option<f32>| {
        let (mut b, mut out) = (Booth::new(studio), Take::default());
        let pew = |db: f32| Cmd::Play(Cue { db, take: Some(0), ..Cue::new(Sfx::Pew) });
        first.into_iter().for_each(|db| b.tell(pew(db)));
        b.run(0.02, &mut out);
        b.tell(pew(0.0));
        b.run(0.5, &mut out);
        to_db(out.peak())
    };
    let (alone, after) = (shot(None), shot(Some(-19.0)));
    rep.check(after > alone - 1.0, format!("his own shot is not swallowed by one far away just before it ({after:.1} dB, {alone:.1} alone)"));
}

/// What a run asked the desk for, written down where the audio thread would have played it:
/// proof that the systems are hooked up, on a machine that has neither window nor speaker.
#[derive(Default)]
pub struct Heard {
    songs: Vec<Tune>,
    plays: HashMap<Sfx, u32>,
    gems: u32,
    heat: f32,
    boss: bool,
    hushed: bool,
    sour: bool,
    reel: Option<Box<(Booth, Tape)>>,
}

impl Heard {
    /// For the smoke. With `--tape <file.wav>` the bot's run is also mixed as it goes, in the
    /// game's own time: a minute of real play, at the volume the game ships with, in a few
    /// seconds. (`fights`, above, only imagines what a fight is like.)
    pub fn at_the_smoke() -> Self {
        let path = std::env::args().skip_while(|a| a != "--tape").nth(1);
        let reel = path.and_then(|p| {
            let studio = Arc::new(Studio::default());
            let hands = std::thread::available_parallelism().map_or(2, |n| n.get());
            studio.open(hands).into_iter().for_each(|h| drop(h.join()));
            Tape::new(p).ok().map(|tape| Box::new((Booth::new(&studio), tape)))
        });
        Heard { reel, ..Heard::default() }
    }

    /// Let this much of the run go by.
    pub fn pass(&mut self, secs: f32) {
        if let Some((booth, tape)) = self.reel.as_deref_mut() {
            for i in 0..len(secs) {
                if i % 256 == 0 {
                    while reels().serve() {}
                }
                let (l, r) = booth.mixer.frame();
                tape.write(l, r);
            }
            let _ = tape.catch_up();
        }
    }

    pub fn note(&mut self, cmd: Cmd) {
        if let Some(reel) = &self.reel {
            reel.0.tell(cmd);
        }
        match cmd {
            Cmd::Song(Some(t), _) => self.songs.push(t),
            Cmd::Song(None, fade) => self.hushed |= fade > 1.5,
            Cmd::Play(cue) => *self.plays.entry(cue.sfx).or_default() += 1,
            Cmd::Gem { .. } => self.gems += 1,
            Cmd::Mood(m) => {
                self.heat = self.heat.max(m.heat);
                self.boss |= m.boss;
                self.sour |= m.sour > 0.5;
            }
            _ => {}
        }
    }

    pub fn judge(&self, run: &RunState, world: PlanetKind) -> Result<String, String> {
        let n = |s: Sfx| self.plays.get(&s).copied().unwrap_or(0);
        let tune = crate::music::world_tune(world);
        let kills = n(Sfx::Kill) + n(Sfx::BigKill);
        // (one of them comes without a fanfare, and nobody fells him: `music::boss_of`)
        let fanfare = u32::from(crate::music::boss_of(world).is_some());
        // (`--boss` can send somebody where he does not live: he brings his own noise, whoever's band it is)
        let guest = crate::bosses::asked_for().is_some_and(|(k, _)| crate::content::journey::fight(world).is_none_or(|f| f.boss != k));
        let checks = [
            (self.songs.contains(&tune), format!("{world:?} never put on {tune:?} ({:?})", self.songs)),
            (n(Sfx::Step) > 0, "he walks without a sound".into()),
            (run.kills < 30 || kills > 0, format!("{} kills, and nobody heard one", run.kills)),
            // (for the last of them it stops playing altogether)
            (!run.boss_spawned || (n(Sfx::BossArrive) == fanfare && (self.boss || fanfare == 0 && self.hushed)), "a boss came and the band did not notice".into()),
            (!run.boss_dead || guest || n(Sfx::BossDown) == fanfare, format!("the boss fell {} times", n(Sfx::BossDown))),
            // (only of a boss: a crowd can go down without a blow, since one that kills is a kill)
            (!run.boss_dead || fanfare == 0 || n(Sfx::Hit) > 0, "the boss fell without a blow".into()),
            (!run.static_active || (n(Sfx::StaticRise) == 1 && self.sour), "The Static came and the band did not notice".into()),
        ];
        match checks.into_iter().find(|(ok, _)| !ok) {
            Some((_, what)) => Err(what),
            None => Ok(self.tally()),
        }
    }

    /// All of it in a line: the songs in order, then how often each thing was asked for.
    pub fn tally(&self) -> String {
        let mut plays: Vec<(u32, String)> = self.plays.iter().map(|(s, n)| (*n, format!("{s:?}"))).collect();
        plays.push((self.gems, "gems".into()));
        plays.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let plays: Vec<String> = plays.iter().filter(|p| p.0 > 0).map(|(n, s)| format!("{n} {s}")).collect();
        format!("{:?} heat {:.2} boss {} static {} | {}", self.songs, self.heat, self.boss, self.sour, plays.join(", "))
    }
}
