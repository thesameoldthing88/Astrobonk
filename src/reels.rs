//! The long recordings: a fight's worth of music, the air of a planet, a line somebody says.
//!
//! Unpacked, a minute of a whole band is ten megabytes, and nobody needs more than a handful of
//! them at a time, so they stay packed in the `bank` until the mixer reaches for one. The mixer
//! lives on the audio thread and must never wait for anything: `ask` hands it the tape if it is
//! in, and otherwise only remembers that it was asked for. Somewhere else a librarian with all
//! the time in the world (`serve`) fetches what has been asked for lately, the shortest first
//! (that is somebody waiting to speak), and puts away what nobody has touched for half a minute.
//! The librarian also does all the throwing out: letting go of twenty megabytes takes a moment,
//! and the audio thread does not have one.

use crate::bank::{bank, Label};
use crate::synth::*;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

/// Which long recording. (Looked up by name once, off the audio thread, and then only counted.)
pub type ReelId = u16;

/// All of them come out this loud on the whole, so whoever plays one can say how loud it should
/// be and mean it.
pub const EVEN: f32 = -20.0;

/// Seconds without anybody asking before one goes back on the shelf.
const KEEP: f32 = 30.0;

/// Anything recorded that is longer than this, and is not one of the effects, is a reel.
fn is_long(l: &Label) -> bool {
    const LONG: [&str; 9] = ["fight_", "boss_", "drums_", "bed_", "air_", "murmur_", "v_", "hum", "static"];
    l.name == "shop" || LONG.iter().any(|p| l.name.starts_with(p)) && l.name != "staticrise"
}

struct Slot {
    label: &'static Label,
    tape: Mutex<Option<Arc<Clip>>>,
    /// When the mixer last wanted it, by the mixer's own clock (0 is never).
    asked: AtomicU64,
    /// It would not play. Nobody should ask twice.
    broken: AtomicBool,
}

pub struct Reels {
    slots: Vec<Slot>,
    now: AtomicU64,
    bin: Mutex<Vec<Arc<Clip>>>,
}

/// Every long recording this program carries. None, from a bare checkout.
pub fn reels() -> &'static Reels {
    static REELS: OnceLock<Reels> = OnceLock::new();
    REELS.get_or_init(|| {
        let mut slots: Vec<Slot> = bank()
            .labels()
            .iter()
            .filter(|l| is_long(l))
            .map(|label| Slot { label, tape: Mutex::new(None), asked: AtomicU64::new(0), broken: AtomicBool::new(false) })
            .collect();
        slots.sort_by(|a, b| a.label.secs.total_cmp(&b.label.secs));
        Reels { slots, now: AtomicU64::new(0), bin: Mutex::default() }
    })
}

impl Reels {
    /// The `take`th recording of something, if there is one.
    pub fn find(&self, name: &str, take: usize) -> Option<ReelId> {
        let mut all: Vec<(usize, usize)> = self.slots.iter().enumerate().filter(|(_, s)| s.label.name == name).map(|(i, s)| (s.label.take, i)).collect();
        all.sort_unstable();
        all.get(take).map(|(_, i)| *i as ReelId)
    }

    /// Every take of it, in order.
    pub fn all(&self, name: &str) -> Vec<ReelId> {
        (0..bank().count(name)).filter_map(|i| self.find(name, i)).collect()
    }

    pub fn label(&self, id: ReelId) -> &'static Label {
        self.slots[id as usize].label
    }

    /// The mixer says what time it is, once a block.
    pub fn tick(&self, now: u64) {
        self.now.store(now, Relaxed);
    }

    /// Have it ready: it will be wanted soon, or is still being played.
    pub fn keep(&self, id: ReelId) {
        self.slots[id as usize].asked.store(self.now.load(Relaxed).max(1), Relaxed);
    }

    /// The tape, if it is in; if not, it soon will be. Never waits.
    pub fn ask(&self, id: ReelId) -> Option<Arc<Clip>> {
        self.keep(id);
        self.slots[id as usize].tape.try_lock().ok()?.clone()
    }

    /// Whether there is any point in waiting for it.
    pub fn hopeless(&self, id: ReelId) -> bool {
        self.slots[id as usize].broken.load(Relaxed)
    }

    /// One round of the librarian: fetch at most one tape, put away whatever is not needed.
    /// Says whether there is more to do at once. Slow; anywhere but the audio thread.
    pub fn serve(&self) -> bool {
        let now = self.now.load(Relaxed);
        let mut waiting = 0;
        for s in &self.slots {
            let asked = s.asked.load(Relaxed);
            let wanted = asked > 0 && now.saturating_sub(asked) < len(KEEP) as u64 && !s.broken.load(Relaxed);
            let is_in = s.tape.lock().is_ok_and(|t| t.is_some());
            if wanted && !is_in {
                waiting += 1;
                if waiting == 1 {
                    let made = bank().play(s.label).map(|t| {
                        let is = s.label.lufs.or(s.label.loud).unwrap_or(EVEN);
                        Arc::new(Clip::long(&t, s.label.round, db(EVEN - is)))
                    });
                    s.broken.store(made.is_none(), Relaxed);
                    if let Ok(mut t) = s.tape.lock() {
                        *t = made;
                    }
                }
            } else if !wanted && is_in {
                let old = s.tape.lock().ok().and_then(|mut t| t.take());
                if let Ok(mut bin) = self.bin.lock() {
                    bin.extend(old);
                }
            }
        }
        if let Ok(mut bin) = self.bin.lock() {
            // whoever is still playing it lets go first
            bin.retain(|t| Arc::strong_count(t) > 1);
        }
        waiting > 1
    }

    /// Hire the librarian. They stay until the game is over.
    pub fn open(&'static self) {
        if self.slots.is_empty() {
            return;
        }
        let _ = std::thread::Builder::new().name("librarian".into()).spawn(move || loop {
            if !self.serve() {
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
        });
    }

    /// Bytes unpacked at the moment.
    pub fn bytes(&self) -> usize {
        self.slots.iter().filter_map(|s| s.tape.lock().ok().and_then(|t| t.as_ref().map(|c| c.bytes()))).sum()
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }
}
