//! The loudspeaker: who holds the sound card, and what happens when it is another one.
//!
//! The engine opens the card that is the default when a game starts, and leaves it at that. Whoever
//! put his headphones on later went on hearing the laptop, and whoever pulled them out heard nothing
//! at all until he started the game again. So the engine's own player is not used. One thread here
//! has the card. A few times a second it looks whether that is still the one the system means, and
//! whether it still takes what it is given; if not, it carries the whole desk (`mixer.rs`) over to
//! the next one, in the middle of a bar if need be.
//!
//! While there is no card the desk plays to nobody, by the clock on the wall: the line from the game
//! never fills up, what was said meanwhile is over, and the band is where it would have been.
//!
//! `tools/dev/headphones.sh` does it to the real game: puts a pair on, and pulls them out.

use crate::audio::Rack;
use crate::mixer::Mixer;
use crate::synth::{Door, SR};
use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::{cpal, OutputStream, OutputStreamHandle, Source};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How often somebody looks, and how long a card may take nothing before it counts as gone (seconds).
const LOOK: f32 = 0.3;
const GONE: f32 = 2.0;
/// One that will not open is asked again after so long, then after twice that, and so on up to here.
const AGAIN: (f32, f32) = (1.0, 60.0);

// ---------------------------------------------------------------------------------------------
// What a card is given
// ---------------------------------------------------------------------------------------------

/// The desk, and the door its sound leaves by.
struct Air {
    desk: Mixer,
    door: Door,
}

/// Where the two of them stand while no card has them.
type Shelf = Arc<Mutex<Option<Box<Air>>>>;

fn take(shelf: &Shelf) -> Option<Box<Air>> {
    shelf.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// The desk in the hands of a card. Closed or broken, a card drops it, and it is on the shelf again.
struct OnAir {
    air: Option<Box<Air>>,
    shelf: Shelf,
    /// The right half of the frame the last sample was the left of. (Not a thing to take along to
    /// the next card, or left would be right there for the rest of the evening.)
    right: Option<f32>,
    /// Frames it has been asked for, round and round: a card at which this stands still is gone.
    n: u32,
    taken: Arc<AtomicU32>,
}

impl OnAir {
    fn new(shelf: &Shelf, taken: &Arc<AtomicU32>) -> Option<Self> {
        taken.store(0, Ordering::Relaxed);
        Some(OnAir { air: Some(take(shelf)?), shelf: shelf.clone(), right: None, n: 0, taken: taken.clone() })
    }
}

impl Drop for OnAir {
    fn drop(&mut self) {
        *self.shelf.lock().unwrap_or_else(PoisonError::into_inner) = self.air.take();
    }
}

impl Iterator for OnAir {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.right.take() {
            return Some(r);
        }
        let Air { desk, door } = &mut **self.air.as_mut()?;
        let (l, r) = door.next(|| desk.frame());
        self.right = Some(r);
        self.n = self.n.wrapping_add(1);
        self.taken.store(self.n, Ordering::Relaxed);
        Some(l)
    }
}

impl Source for OnAir {
    /// rodio starts its resampler afresh every this many samples, and left to itself that is
    /// every 512: a buzz. Twenty-five turns of the door's pattern is a whole number of its
    /// steps for every card there is, so nothing is bent across a join.
    fn current_frame_len(&self) -> Option<usize> {
        Some(Door::OUT * 25 * 2)
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        Door::RATE
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

// ---------------------------------------------------------------------------------------------
// The cards
// ---------------------------------------------------------------------------------------------

/// What there is to play on: the real ones, or what the self-check puts in their place.
trait Cards {
    /// One that has been opened. Dropped, it is closed.
    type Open;
    /// The one the system means just now, by its name.
    fn meant(&mut self) -> Option<String>;
    /// Open that one, or if it will not (and `any`) whichever does, and say its name. Nothing is
    /// heard on it yet.
    fn open(&mut self, any: bool) -> Option<(String, Self::Open)>;
    fn play(&mut self, on: &Self::Open, what: OnAir);
}

struct Real;

impl Cards for Real {
    type Open = (OutputStream, OutputStreamHandle);

    fn meant(&mut self) -> Option<String> {
        cpal::default_host().default_output_device()?.name().ok()
    }

    fn open(&mut self, any: bool) -> Option<(String, Self::Open)> {
        let host = cpal::default_host();
        let attempt = |d: cpal::Device| Some((d.name().ok()?, OutputStream::try_from_device(&d).ok()?));
        let first = host.default_output_device().and_then(attempt);
        if first.is_some() || !any {
            return first;
        }
        host.output_devices().ok()?.find_map(attempt)
    }

    fn play(&mut self, on: &Self::Open, what: OnAir) {
        // (if it is gone already it drops the desk, and the next look finds that nobody took any)
        let _ = on.1.play_raw(what);
    }
}

/// Whoever has the card.
struct Holder<C: Cards> {
    cards: C,
    shelf: Shelf,
    taken: Arc<AtomicU32>,
    on: Option<On<C::Open>>,
    /// How long until a card that would not open is asked again, and how long it will be after that.
    wait: f32,
    again: f32,
}

struct On<O> {
    /// (only ever dropped, and that is what closes it)
    _card: O,
    name: String,
    /// How far the count was when somebody last looked, and for how long it has not moved.
    seen: u32,
    still: f32,
}

impl<C: Cards> Holder<C> {
    fn new(cards: C, desk: Mixer) -> Self {
        let shelf = Arc::new(Mutex::new(Some(Box::new(Air { desk, door: Door::new() }))));
        Holder { cards, shelf, taken: Arc::default(), on: None, wait: 0.0, again: AGAIN.0 }
    }

    /// Look once, `dt` after the last time, and do something about it. Says so if it did.
    fn look(&mut self, dt: f32) -> Option<&'static str> {
        let meant = self.cards.meant();
        let mut gone = None;
        if let Some(on) = &mut self.on {
            let n = self.taken.load(Ordering::Relaxed);
            on.still = if n == on.seen { on.still + dt } else { 0.0 };
            on.seen = n;
            if on.still >= GONE {
                // it takes nothing any more: this closes it, and puts the desk back on the shelf
                self.on = None;
                (self.wait, self.again) = (0.0, AGAIN.0);
                gone = Some("SOUND the card is gone");
            } else if meant.is_none() || meant.as_ref() == Some(&on.name) {
                (self.wait, self.again) = (0.0, AGAIN.0);
                return None;
            }
        }
        self.wait -= dt;
        if self.wait > 0.0 {
            return gone;
        }
        // (as long as one still plays, only the one that is meant is worth changing for)
        let Some((name, card)) = self.cards.open(self.on.is_none()) else {
            // where there is none at all it costs nothing to ask
            if meant.is_some() {
                (self.wait, self.again) = (self.again, (self.again * 2.0).min(AGAIN.1));
            }
            return gone;
        };
        let moved = self.on.take().is_some() || gone.is_some();
        let Some(what) = OnAir::new(&self.shelf, &self.taken) else { return Some("SOUND nobody knows where the desk is") };
        self.cards.play(&card, what);
        self.on = Some(On { _card: card, name, seen: 0, still: 0.0 });
        Some(if moved { "SOUND on another card" } else { "SOUND on air" })
    }

    /// Nobody has a card: play to nobody for so long.
    fn alone(&self, secs: f32) {
        const NAP: f32 = 0.05;
        let from = Instant::now();
        let mut done = 0.0;
        while done < secs {
            std::thread::sleep(Duration::from_secs_f32(NAP));
            // (whoever shut his laptop overnight need not have all of it made up for)
            let now = from.elapsed().as_secs_f32().min(done + 4.0 * NAP).min(secs);
            if let Some(air) = &mut *self.shelf.lock().unwrap_or_else(PoisonError::into_inner) {
                for _ in 0..((now - done) * SR) as usize {
                    air.desk.frame();
                }
            }
            done = now;
        }
    }
}

/// Take the desk and see to it that it is heard, for as long as the game runs.
pub fn hold(rack: &Rack) {
    let Some(desk) = rack.desk() else {
        crate::playlog::line("SOUND the desk is taken");
        return;
    };
    let rack = rack.clone();
    let run = move || {
        let mut holder = Holder::new(Real, desk);
        let (mut last, mut recorded) = (Instant::now(), false);
        loop {
            let dt = last.elapsed().as_secs_f32().min(1.0);
            last = Instant::now();
            if let Some(said) = holder.look(dt) {
                crate::playlog::line(said);
            }
            if holder.on.is_none() {
                holder.alone(LOOK);
                continue;
            }
            if !recorded {
                // Only now that somebody could hear it: a machine without a card should not spend
                // ten seconds of its processor on a band.
                recorded = true;
                rack.record();
            }
            std::thread::sleep(Duration::from_secs_f32(LOOK));
        }
    };
    if std::thread::Builder::new().name("loudspeaker".into()).spawn(run).is_err() {
        crate::playlog::line("SOUND nobody to hold the card");
    }
}

// ---------------------------------------------------------------------------------------------

/// An evening with a drawer full of cards: none, one, headphones on, headphones out, one that will
/// not open.
pub fn self_check() -> Result<(), String> {
    use std::cell::RefCell;
    use std::rc::Rc;
    type Slot = Rc<RefCell<Option<OnAir>>>;
    /// What there is, what is meant, what is in the hands of which, and how often one was asked.
    #[derive(Default)]
    struct Drawer {
        there: Vec<(&'static str, bool)>,
        meant: Option<&'static str>,
        open: Vec<(&'static str, Slot)>,
        asked: u32,
    }
    #[derive(Clone, Default)]
    struct Fake(Rc<RefCell<Drawer>>);
    struct Closes(Slot);
    impl Drop for Closes {
        fn drop(&mut self) {
            self.0.borrow_mut().take();
        }
    }
    impl Cards for Fake {
        type Open = Closes;
        fn meant(&mut self) -> Option<String> {
            self.0.borrow().meant.map(String::from)
        }
        fn open(&mut self, any: bool) -> Option<(String, Closes)> {
            let mut d = self.0.borrow_mut();
            d.asked += 1;
            let will = |n: &str| d.there.iter().any(|(m, opens)| *m == n && *opens);
            let name = d.meant.filter(|m| will(m)).or_else(|| d.there.iter().find(|(_, opens)| any && *opens).map(|(n, _)| *n))?;
            let slot = Slot::default();
            d.open.push((name, slot.clone()));
            Some((name.into(), Closes(slot)))
        }
        fn play(&mut self, on: &Closes, what: OnAir) {
            *on.0.borrow_mut() = Some(what);
        }
    }
    let (_say, line) = std::sync::mpsc::sync_channel(4);
    let drawer = Fake::default();
    let mut h = Holder::new(drawer.clone(), Mixer::new(Arc::default(), line));
    // so many looks, in which every card that is still there takes what it wants
    let evening = |h: &mut Holder<Fake>, secs: f32| {
        let mut said = Vec::new();
        for _ in 0..(secs / LOOK).round() as usize {
            for (name, slot) in &drawer.0.borrow().open {
                if drawer.0.borrow().there.iter().any(|(n, _)| n == name) {
                    if let Some(air) = &mut *slot.borrow_mut() {
                        // (an odd number: it is closed in the middle of a frame)
                        air.take(31).for_each(drop);
                    }
                }
            }
            said.extend(h.look(LOOK));
        }
        let plays: Vec<&str> = drawer.0.borrow().open.iter().filter(|(_, s)| s.borrow().is_some()).map(|(n, _)| *n).collect();
        (plays.join("+"), said)
    };
    let set = |there: &[(&'static str, bool)], meant: Option<&'static str>| {
        let mut d = drawer.0.borrow_mut();
        (d.there, d.meant, d.asked) = (there.to_vec(), meant, 0);
    };
    let want = |what: &str, got: (String, Vec<&str>), on: &str, lines: &[&str]| {
        if got.0 != on || got.1 != lines {
            return Err(format!("loudspeaker, {what}: it plays on [{}] and says {:?}, and should on [{on}] and say {lines:?}", got.0, got.1));
        }
        Ok(())
    };
    const LAPTOP: (&str, bool) = ("laptop", true);
    const PHONES: (&str, bool) = ("headphones", true);
    want("nothing to play on", evening(&mut h, 60.0), "", &[])?;
    set(&[LAPTOP], Some("laptop"));
    want("a card at last", evening(&mut h, 60.0), "laptop", &["SOUND on air"])?;
    set(&[LAPTOP, PHONES], Some("headphones"));
    want("he puts his headphones on", evening(&mut h, 0.4), "headphones", &["SOUND on another card"])?;
    set(&[LAPTOP], Some("laptop"));
    want("he pulls them out", evening(&mut h, 0.4), "laptop", &["SOUND on another card"])?;
    // ...and on a system that goes on naming the one that is gone
    set(&[PHONES], Some("laptop"));
    want("a card that says nothing and takes nothing", evening(&mut h, 6.0), "headphones", &["SOUND on another card"])?;
    // the one that is meant will not open: better the wrong one than none, and he is not asked all evening
    set(&[PHONES, ("busy", false)], Some("busy"));
    want("one that somebody else has", evening(&mut h, 600.0), "headphones", &[])?;
    let asked = drawer.0.borrow().asked;
    if !(8..=20).contains(&asked) {
        return Err(format!("loudspeaker: a card that will not open is asked {asked} times in ten minutes"));
    }
    set(&[PHONES, ("busy", true)], Some("busy"));
    want("and then he may", evening(&mut h, AGAIN.1 + 1.0), "busy", &["SOUND on another card"])?;
    set(&[], None);
    want("everything out", evening(&mut h, 30.0), "", &["SOUND the card is gone"])?;
    if h.shelf.lock().map_or(true, |s| s.is_none()) {
        return Err("loudspeaker: the desk went with the card".into());
    }
    set(&[PHONES], Some("headphones"));
    want("and in again", evening(&mut h, 0.4), "headphones", &["SOUND on air"])
}
