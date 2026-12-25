//! The synthesiser. Every knock, bell, breath and trombone in the game can be grown here out of
//! arithmetic at 44.1 kHz, and is, wherever the `bank` has no recording of it.
//!
//! Two kinds of thing live here. The first is baked: oscillators, plucked strings, struck
//! wood, noise and filters that `sfx.rs` and `score.rs` turn into short clips on a background
//! thread, where a note may cost as much as it likes. The second is live: the hall, the room
//! and the limiter, which `mixer.rs` runs for every sample we ever play and which therefore
//! may cost almost nothing. No Bevy in this file (nor in the three that build on it), so the
//! whole sound of the game can be rendered to disk without opening a window (`ears.rs`).

use std::f32::consts::{PI, TAU};

/// Samples per second, everywhere: the effects, the scores and the mixer.
pub const SR: f32 = 44_100.0;

/// Seconds to samples.
pub fn len(secs: f32) -> usize {
    (secs.max(0.0) * SR).round() as usize
}

/// Two to the `x`, to six figures and in a fifth of the time. Every envelope and every bent
/// pitch asks this once a sample, and there are a few hundred million samples.
pub fn exp2(x: f32) -> f32 {
    let x = x.clamp(-126.0, 126.0);
    let i = x.floor();
    let f = x - i;
    let y = 1.0 + f * (0.693_147_2 + f * (0.240_226_5 + f * (0.055_504_1 + f * (0.009_618_1 + f * (0.001_34 + f * 0.000_164_1)))));
    f32::from_bits(((i as i32 + 127) << 23) as u32) * y
}

/// The sine of `p` whole turns, likewise.
pub fn sine(p: f32) -> f32 {
    let mut x = p - p.round();
    if x > 0.25 {
        x = 0.5 - x;
    } else if x < -0.25 {
        x = -0.5 - x;
    }
    let x = x * TAU;
    let y = x * x;
    x * (1.0 - y * (0.166_666_67 - y * (0.008_333_333 - y * (0.000_198_412_7 - y * 0.000_002_755_7))))
}

thread_local! {
    /// Semitones by which everybody who plays on this thread has been asked to transpose.
    static CAPO: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

/// How far this thread's players are transposing.
pub fn capo() -> f32 {
    CAPO.get()
}

/// Have everything that `play` records played this many semitones higher. The sheet stays as it
/// is written, so nothing that depends on which note it is (which tooth is missing, which one is
/// bent) moves with it.
pub fn transposed<T>(semitones: f32, play: impl FnOnce() -> T) -> T {
    let was = CAPO.replace(semitones);
    let t = play();
    CAPO.set(was);
    t
}

/// MIDI note number to hertz (69 is the A everyone tunes to), by way of whatever `transposed`
/// asked for. Fractions are welcome.
pub fn hz(note: f32) -> f32 {
    440.0 * exp2((note + capo() - 69.0) / 12.0)
}

/// Decibels to a plain gain.
pub fn db(x: f32) -> f32 {
    10f32.powf(x / 20.0)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// 0 to 1 over `secs`, easing at both ends.
pub fn ramp(t: f32, secs: f32) -> f32 {
    let x = (t / secs.max(1e-6)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// 1 at the start and 60 dB down after `t60` seconds: how nearly everything struck dies.
pub fn fall(t: f32, t60: f32) -> f32 {
    exp2(-9.965_78 * t / t60)
}

/// Fill `secs` seconds by asking `f` what every moment sounds like.
pub fn sound(secs: f32, mut f: impl FnMut(f32) -> f32) -> Vec<f32> {
    (0..len(secs)).map(|i| f(i as f32 / SR)).collect()
}

/// Soft saturation: tanh's shape without tanh's price. Unity slope through zero, so quiet
/// things pass untouched and only the loud ones get warm.
pub fn warm(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

// ---------------------------------------------------------------------------------------------
// Chance
// ---------------------------------------------------------------------------------------------

/// Xorshift. Seeded, cheap, and nothing whatever to do with the game's rng: no sound may ever
/// move a crater.
#[derive(Clone)]
pub struct Rand(u32);

impl Rand {
    pub fn new(seed: u32) -> Self {
        // neighbouring seeds must not start out as neighbouring noise
        let mut r = Rand(seed.wrapping_add(1).wrapping_mul(0x9E37_79B9) | 1);
        for _ in 0..4 {
            r.bits();
        }
        r
    }

    pub fn bits(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// 0 to 1.
    pub fn unit(&mut self) -> f32 {
        (self.bits() >> 8) as f32 / 16_777_216.0
    }

    /// White noise, -1 to 1.
    pub fn noise(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lerp(lo, hi, self.unit())
    }
}

/// Noise that falls 3 dB an octave: wind, surf, breath. White noise is only ever a tap.
#[derive(Clone)]
pub struct Pink {
    rng: Rand,
    b: [f32; 3],
}

impl Pink {
    pub fn new(seed: u32) -> Self {
        Pink { rng: Rand::new(seed), b: [0.0; 3] }
    }

    pub fn next(&mut self) -> f32 {
        let w = self.rng.noise();
        self.b[0] = 0.99765 * self.b[0] + w * 0.099_046;
        self.b[1] = 0.963 * self.b[1] + w * 0.296_516_4;
        self.b[2] = 0.57 * self.b[2] + w * 1.052_691_3;
        (self.b[0] + self.b[1] + self.b[2] + w * 0.1848) * 0.25
    }
}

// ---------------------------------------------------------------------------------------------
// Envelopes
// ---------------------------------------------------------------------------------------------

/// Attack, decay, sustain, release. The attack bows upward and the falls are exponential,
/// because straight lines are what makes a synth sound like a doorbell.
#[derive(Clone, Copy)]
pub struct Adsr {
    pub a: f32,
    pub d: f32,
    pub s: f32,
    pub r: f32,
}

impl Adsr {
    pub const fn new(a: f32, d: f32, s: f32, r: f32) -> Self {
        Adsr { a, d, s, r }
    }

    fn held(&self, t: f32) -> f32 {
        if t < self.a {
            let x = 1.0 - t / self.a;
            1.0 - x * x
        } else {
            self.s + (1.0 - self.s) * exp2(-6.6364 * (t - self.a) / self.d.max(1e-4))
        }
    }

    /// The level `t` seconds after the key goes down, for a key held `gate` seconds. Exactly
    /// zero once the release is over, so a note never ends on a step.
    pub fn at(&self, t: f32, gate: f32) -> f32 {
        if t < 0.0 {
            0.0
        } else if t < gate {
            self.held(t)
        } else {
            let x = 1.0 - (t - gate) / self.r.max(1e-4);
            if x <= 0.0 {
                0.0
            } else {
                self.held(gate) * x * x * x
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Oscillators
// ---------------------------------------------------------------------------------------------

/// A phase running 0 to 1. The saw and the pulse round their corners (polyBLEP), so a high
/// note does not fold back below Nyquist as a whistle nobody wrote.
#[derive(Clone, Copy, Default)]
pub struct Osc {
    p: f32,
}

fn blep(p: f32, dt: f32) -> f32 {
    if p < dt {
        let x = p / dt;
        x + x - x * x - 1.0
    } else if p > 1.0 - dt {
        let x = (p - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

impl Osc {
    /// Start partway round, so stacked voices do not all crack at once on the first sample.
    pub fn at(p: f32) -> Self {
        Osc { p: p.fract().abs() }
    }

    fn step(&mut self, f: f32) -> (f32, f32) {
        let dt = (f / SR).clamp(0.0, 0.49);
        let p = self.p;
        self.p += dt;
        if self.p >= 1.0 {
            self.p -= 1.0;
        }
        (p, dt)
    }

    pub fn sine(&mut self, f: f32) -> f32 {
        let (p, _) = self.step(f);
        sine(p)
    }

    /// A sine whose phase is pushed around by another: one operator of an FM pair. `push` is
    /// the modulator's output times the index, in radians.
    pub fn bent(&mut self, f: f32, push: f32) -> f32 {
        let (p, _) = self.step(f);
        sine(p + push / TAU)
    }

    pub fn saw(&mut self, f: f32) -> f32 {
        let (p, dt) = self.step(f);
        2.0 * p - 1.0 - blep(p, dt)
    }

    pub fn pulse(&mut self, f: f32, width: f32) -> f32 {
        let (p, dt) = self.step(f);
        let mut q = p + 1.0 - width;
        if q >= 1.0 {
            q -= 1.0;
        }
        // the difference of two saws is a pulse, and it carries no DC whatever the width
        (2.0 * p - 1.0 - blep(p, dt)) - (2.0 * q - 1.0 - blep(q, dt))
    }

    /// Naive on purpose: a triangle's corners already fall 12 dB an octave.
    pub fn tri(&mut self, f: f32) -> f32 {
        let (p, _) = self.step(f);
        1.0 - 4.0 * (p - 0.5).abs()
    }
}

// ---------------------------------------------------------------------------------------------
// Filters
// ---------------------------------------------------------------------------------------------

/// What a state-variable filter hears at once.
#[derive(Clone, Copy)]
pub struct Bands {
    pub lp: f32,
    /// Unity at the centre whatever the resonance, so a peak can be swept without a level jump.
    pub bp: f32,
    pub hp: f32,
}

/// The workhorse filter: resonant, stable however fast its cutoff is thrown about (the
/// trapezoidal form), which is what lets a wah, a formant or a roar sweep it every sample.
#[derive(Clone, Copy, Default)]
pub struct Svf {
    a: f32,
    b: f32,
}

/// The coefficient a cutoff works out to. A tangent, by continued fraction: some of these
/// filters move every sample, and nobody can hear the sixth decimal.
pub fn cutoff(fc: f32) -> f32 {
    let x = PI * (fc / SR).clamp(0.0002, 0.48);
    let y = x * x;
    x * (945.0 - y * (105.0 - y)) / (945.0 - y * (420.0 - 15.0 * y))
}

impl Svf {
    pub fn run(&mut self, x: f32, fc: f32, q: f32) -> Bands {
        self.run_g(x, cutoff(fc), 1.0 / q)
    }

    /// The same filter with its coefficients already worked out, for loops where they are fixed.
    pub fn run_g(&mut self, x: f32, g: f32, k: f32) -> Bands {
        let v1 = (self.a + g * (x - self.b)) / (1.0 + g * (g + k));
        let v2 = self.b + g * v1;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        Bands { lp: v2, bp: v1 * k, hp: x - k * v1 - v2 }
    }
}

/// Four poles with a saturating loop: the fat, slightly furry low-pass a synth bass needs. Run
/// twice per sample so the resonance stays in tune up high.
#[derive(Clone, Copy, Default)]
pub struct Ladder {
    s: [f32; 4],
    out: f32,
}

impl Ladder {
    /// `res` 0 to 1 (1 is the edge of whistling by itself).
    pub fn run(&mut self, x: f32, fc: f32, res: f32) -> f32 {
        let g = cutoff((fc * 0.5).min(0.24 * SR));
        let g = g / (1.0 + g);
        for _ in 0..2 {
            let mut y = warm(x - 4.0 * res * self.out);
            for s in &mut self.s {
                let v = (y - *s) * g;
                y = v + *s;
                *s = y + v;
            }
            self.out = y;
        }
        // resonance eats the bottom of a ladder; give some of it back
        self.out * (1.0 + 1.6 * res)
    }
}

/// One gentle pole.
#[derive(Clone, Copy, Default)]
pub struct Pole(f32);

impl Pole {
    pub fn lp(&mut self, x: f32, fc: f32) -> f32 {
        self.0 += (x - self.0) * (1.0 - exp2(-1.442_695 * TAU * fc / SR));
        self.0
    }

    pub fn hp(&mut self, x: f32, fc: f32) -> f32 {
        x - self.lp(x, fc)
    }
}

/// The three resonances that turn a buzz into a mouth: centre, sharpness, loudness.
pub type Vowel = [(f32, f32, f32); 3];
pub const AH: Vowel = [(700.0, 6.0, 1.0), (1150.0, 9.0, 0.5), (2500.0, 12.0, 0.22)];
pub const OH: Vowel = [(430.0, 6.0, 1.0), (820.0, 9.0, 0.45), (2400.0, 12.0, 0.10)];
pub const OO: Vowel = [(320.0, 5.0, 1.0), (680.0, 8.0, 0.22), (2250.0, 12.0, 0.05)];
pub const EE: Vowel = [(290.0, 6.0, 1.0), (2150.0, 12.0, 0.38), (2950.0, 14.0, 0.25)];

/// A throat: three formants in parallel, free to slide from one vowel to another. Mouths are
/// slow, so it only looks at where it is going every few samples.
#[derive(Clone, Copy, Default)]
pub struct Throat {
    f: [Svf; 3],
    shape: [(f32, f32, f32); 3],
    due: u32,
}

impl Throat {
    pub fn say(&mut self, x: f32, from: &Vowel, to: &Vowel, t: f32) -> f32 {
        if self.due == 0 {
            self.due = 16;
            for (s, (a, b)) in self.shape.iter_mut().zip(from.iter().zip(to)) {
                *s = (cutoff(lerp(a.0, b.0, t)), 1.0 / lerp(a.1, b.1, t), lerp(a.2, b.2, t));
            }
        }
        self.due -= 1;
        self.f.iter_mut().zip(&self.shape).map(|(f, s)| f.run_g(x, s.0, s.1).bp * s.2).sum()
    }
}

// ---------------------------------------------------------------------------------------------
// Things that are struck and plucked
// ---------------------------------------------------------------------------------------------

/// One way a struck thing rings: its pitch as a multiple of the lowest, how loud, and how many
/// seconds it takes to die. Wood is a few short ones, metal is many long ones, and the ratios
/// are what tells them apart.
#[derive(Clone, Copy)]
pub struct Mode(pub f32, pub f32, pub f32);

/// Something being struck.
#[derive(Clone, Copy)]
pub struct Strike<'a> {
    pub f: f32,
    pub modes: &'a [Mode],
    /// How long the mallet stays on it, in milliseconds. A soft one lingers and swallows every
    /// mode that wants to move faster than that; a hard one lets them all sing.
    pub mallet: f32,
    /// How far above `f` the pitch starts (0.5 is half as high again), and how fast it lands.
    /// The quick fall is the whole joke of a BONK.
    pub drop: f32,
    pub drop_ms: f32,
}

impl Strike<'_> {
    pub fn ring(&self, secs: f32) -> Vec<f32> {
        let n = len(secs);
        let mut out = vec![0.0f32; n];
        let contact = self.mallet * 0.001;
        for m in self.modes {
            let f = self.f * m.0;
            if f > SR * 0.45 {
                continue;
            }
            // the spectrum of a half-sine push of that length: flat, then away it goes
            let x = f * contact;
            let soft = if (x - 0.5).abs() < 0.01 { 0.785 } else { ((PI * x).cos() / (1.0 - 4.0 * x * x)).abs() };
            let g = m.1 * soft.max(0.02 / (1.0 + x));
            let mut p = 0.0f32;
            // recursions instead of two `exp`s a sample: a strike is mostly these loops
            let decay = (-6.9078 / (m.2 * SR)).exp();
            let settle = (-1.0 / (self.drop_ms.max(0.01) * 0.001 * SR)).exp();
            let (mut env, mut bend) = (g, self.drop);
            for (i, o) in out.iter_mut().enumerate() {
                if env < g * 6e-5 {
                    break; // this one is over long before the lowest is
                }
                let push = (i as f32 / SR / contact.max(1e-5)).min(1.0);
                *o += sine(p) * env * push * push * (3.0 - 2.0 * push);
                p += f * (1.0 + bend) / SR;
                p -= p.floor();
                env *= decay;
                bend *= settle;
            }
        }
        out
    }
}

/// A plucked string (Karplus-Strong): a burst of noise goes round a loop exactly one period
/// long, and every lap the loop forgets a little of the top. That is all a guitar is.
#[derive(Clone, Copy)]
pub struct Pluck {
    pub f: f32,
    /// Seconds to fall silent.
    pub t60: f32,
    /// 0 is a felt-damped harp, 1 is a new steel string.
    pub bright: f32,
    /// Where along the string it is plucked, 0 to 0.5. Near the bridge (small) is thin and
    /// angry, the middle is round and hollow.
    pub pick: f32,
    /// How hard the plectrum is: hertz where the pluck itself starts to dull.
    pub hard: f32,
    /// Extra pitch at the moment of plucking, in semitones. Twang.
    pub twang: f32,
    pub seed: u32,
}

impl Pluck {
    pub fn play(&self, secs: f32) -> Vec<f32> {
        let n = len(secs);
        let lose = lerp(0.48, 0.03, self.bright.clamp(0.0, 1.0));
        let period = SR / self.f - lose;
        let size = period as usize + 8;
        let mut rng = Rand::new(self.seed);
        // The pluck: a string pulled aside at one point and let go leaves a square step running
        // round it, as wide as the plucking point is along (that alone gives every note its
        // fundamental, where pure noise deals each string a different hand). Over it, the rasp
        // of whatever did the plucking. Both dulled by it, and with the mean taken out, because
        // a loop this lossless would carry a DC step around for seconds.
        let burst = period as usize + 1;
        let pick = self.pick.clamp(0.02, 0.5);
        let rasp = lerp(0.12, 0.34, self.bright.clamp(0.0, 1.0));
        let (mut dull, mut dull2) = (Pole::default(), Pole::default());
        let mut raw = vec![0.0f32; burst];
        for lap in 0..2 {
            // twice round, so the filters have forgotten where they started
            for (i, x) in raw.iter_mut().enumerate() {
                let step = if (i as f32) < period * pick { 1.0 - pick } else { -pick };
                let y = dull2.lp(dull.lp(step + rasp * rng.noise(), self.hard), self.hard * 1.6);
                if lap == 1 {
                    *x = y;
                }
            }
        }
        let mean = raw.iter().sum::<f32>() / burst as f32;
        let peak = raw.iter().fold(1e-6f32, |m, x| m.max((x - mean).abs()));
        let mut line = vec![0.0f32; size];
        for (i, x) in raw.iter().enumerate() {
            line[i] = (x - mean) / peak;
        }
        let lap = (-6.9078 / (self.t60 * self.f)).exp();
        let mut w = burst;
        let mut last = 0.0f32;
        let mut out = Vec::with_capacity(n);
        let bend0 = self.twang * 0.057_762;
        let settle = (-1.0 / (0.035 * SR)).exp();
        let mut bend = bend0;
        for _ in 0..n {
            // a four-point read keeps the top end when the period falls between samples; two
            // points would make every other note of the scale go dull
            let d = (period / (1.0 + bend)).max(3.0);
            bend *= settle;
            let at = w as f32 + size as f32 * 2.0 - d;
            let i = at as usize;
            let x = at - i as f32;
            let g = |k: usize| line[(i + k - 1) % size];
            let (a, b, c, e) = (g(0), g(1), g(2), g(3));
            let y = hermite(a, b, c, e, x);
            let fed = lap * ((1.0 - lose) * y + lose * last);
            last = y;
            line[w % size] = fed;
            w += 1;
            if w >= size * 2 {
                w -= size;
            }
            out.push(y);
        }
        out
    }
}

/// The value `x` of the way from `b` to `c`, on a curve that also minds `a` and `d`.
pub fn hermite(a: f32, b: f32, c: f32, d: f32, x: f32) -> f32 {
    let c1 = 0.5 * (c - a);
    let c2 = a - 2.5 * b + 2.0 * c - 0.5 * d;
    let c3 = 0.5 * (d - a) + 1.5 * (b - c);
    ((c3 * x + c2) * x + c1) * x + b
}

// ---------------------------------------------------------------------------------------------
// Takes and clips
// ---------------------------------------------------------------------------------------------

/// A stereo recording in progress.
#[derive(Clone, Default)]
pub struct Take {
    pub l: Vec<f32>,
    pub r: Vec<f32>,
}

impl Take {
    pub fn new(secs: f32) -> Self {
        Take { l: vec![0.0; len(secs)], r: vec![0.0; len(secs)] }
    }

    /// Both ears the same.
    pub fn mono(x: Vec<f32>) -> Self {
        Take { r: x.clone(), l: x }
    }

    pub fn frames(&self) -> usize {
        self.l.len()
    }

    /// Lay a mono layer in, starting `at` seconds, `pan` from -1 (left) to 1 (right). Whatever
    /// runs past the end of the take is lost.
    pub fn add(&mut self, layer: &[f32], at: f32, gain: f32, pan: f32) {
        let (gl, gr) = pan_gains(pan);
        let at = len(at);
        for (i, x) in layer.iter().enumerate().take(self.frames().saturating_sub(at)) {
            self.l[at + i] += x * gain * gl;
            self.r[at + i] += x * gain * gr;
        }
    }

    pub fn lay(&mut self, other: &Take, at: f32, gain: f32) {
        let at = len(at);
        for i in 0..other.frames().min(self.frames().saturating_sub(at)) {
            self.l[at + i] += other.l[i] * gain;
            self.r[at + i] += other.r[i] * gain;
        }
    }

    /// Run both ears through something that works one sample at a time.
    pub fn each(mut self, mut f: impl FnMut(f32, f32, f32) -> (f32, f32)) -> Self {
        for i in 0..self.frames() {
            let (l, r) = f(i as f32 / SR, self.l[i], self.r[i]);
            self.l[i] = l;
            self.r[i] = r;
        }
        self
    }

    pub fn gain(self, g: f32) -> Self {
        self.each(|_, l, r| (l * g, r * g))
    }

    /// The whole of it leaned over to one side.
    pub fn swung(self, pan: f32) -> Self {
        let (a, b) = pan_gains(pan);
        self.each(|_, l, r| (l * a, r * b))
    }

    /// Two slowly wandering copies of itself, a few milliseconds behind: one string section
    /// out of one string.
    pub fn chorus(self, depth_ms: f32, rate: f32, mix: f32) -> Self {
        let n = self.frames();
        let mut out = self.clone();
        let read = |b: &[f32], at: f32| {
            if at < 0.0 {
                return 0.0;
            }
            let i = at as usize;
            if i + 1 >= n {
                return 0.0;
            }
            lerp(b[i], b[i + 1], at - i as f32)
        };
        for i in 0..n {
            let t = i as f32 / SR;
            let w = |phase: f32| (0.009 + depth_ms * 0.001 * (0.5 + 0.5 * ((t * rate + phase) * TAU).sin())) * SR;
            let at = i as f32;
            out.l[i] += mix * (read(&self.l, at - w(0.0)) - 0.6 * read(&self.r, at - w(0.37) - 180.0));
            out.r[i] += mix * (read(&self.r, at - w(0.5)) - 0.6 * read(&self.l, at - w(0.81) - 230.0));
        }
        out
    }

    /// Stand it in a space, keeping `extra` seconds of what the walls have to say.
    pub fn verb<const N: usize>(mut self, mut space: Verb<N>, wet: f32, extra: f32) -> Self {
        let n = self.frames() + len(extra);
        self.l.resize(n, 0.0);
        self.r.resize(n, 0.0);
        self.each(|_, l, r| {
            let (a, b) = space.run(l, r);
            (l + a * wet, r + b * wet)
        })
    }

    pub fn peak(&self) -> f32 {
        self.l.iter().chain(&self.r).fold(0.0f32, |m, x| m.max(x.abs()))
    }

    /// Seconds until it has said what it has to say: the last moment it is within 14 dB of its
    /// loudest. A knock is done at once, however long it rings; a swell is not done until it is.
    pub fn speaks(&self) -> f32 {
        let power = |(l, r): (&[f32], &[f32])| l.iter().chain(r).map(|x| x * x).sum::<f32>();
        let loud: Vec<f32> = self.l.chunks(len(0.01)).zip(self.r.chunks(len(0.01))).map(power).collect();
        let most = loud.iter().fold(0.0f32, |m, x| m.max(*x));
        loud.iter().rposition(|p| *p > most * 0.04).map_or(0.0, |i| (i + 1) as f32 * 0.01)
    }

    /// How loud it SOUNDS, in decibels: the loudest tenth of a second through the curve
    /// broadcasters use for an ear (BS.1770's K weighting). Peaks lie: a click and a chord
    /// that touch the same peak are twenty decibels apart to anybody listening.
    pub fn loudness(&self) -> f32 {
        self.loudness_over(0.1)
    }

    /// The same over a window of `secs`.
    pub fn loudness_over(&self, secs: f32) -> f32 {
        let win = len(secs);
        let mut power = vec![0.0f32; self.frames()];
        for ear in [&self.l, &self.r] {
            let (mut a, mut b) = ([0.0f64; 4], [0.0f64; 4]);
            for (p, x) in power.iter_mut().zip(ear) {
                let x = *x as f64;
                // the head: 4 dB more above 1.7 kHz
                let y = 1.530_841_23 * x - 2.650_979_99 * a[0] + 1.169_079_07 * a[1] + 1.663_655_11 * a[2] - 0.712_595_43 * a[3];
                a = [x, a[0], y, a[2]];
                // and the ear gives up below 40 Hz
                let z = y - 2.0 * b[0] + b[1] + 1.989_169_67 * b[2] - 0.989_199_03 * b[3];
                b = [y, b[0], z, b[2]];
                *p += (z * z) as f32;
            }
        }
        let mut sum = 0.0f64;
        let mut best = 0.0f64;
        for i in 0..power.len() {
            sum += power[i] as f64;
            if i >= win {
                sum -= power[i - win] as f64;
            }
            best = best.max(sum);
        }
        -0.691 + 10.0 * (best / win as f64 + 1e-12).log10() as f32
    }

    /// Take out what no speaker plays and what only makes the cone sit off centre.
    pub fn cut_lows(self, fc: f32) -> Self {
        let (mut a, mut b) = (Svf::default(), Svf::default());
        self.each(|_, l, r| (a.run(l, fc, 0.7).hp, b.run(r, fc, 0.7).hp))
    }

    /// Scale it to sound `at` decibels loud. The peak lands wherever it lands.
    pub fn loud(self, at: f32) -> Self {
        let g = db(at - self.loudness());
        self.gain(g)
    }

    /// Cut the silence off the end (anything 66 dB below the peak) and close the cut with a
    /// short fade, so no clip ever ends on a step.
    pub fn trim(mut self) -> Self {
        let floor = self.peak() * db(-66.0);
        let last = (0..self.frames()).rev().find(|&i| self.l[i].abs().max(self.r[i].abs()) > floor).unwrap_or(0);
        let n = (last + 1).min(self.frames());
        self.l.truncate(n);
        self.r.truncate(n);
        self.fade(0.0, 0.004)
    }

    /// Fade in over `a` seconds and out over the last `b`.
    pub fn fade(self, a: f32, b: f32) -> Self {
        let n = self.frames() as f32 / SR;
        self.each(|t, l, r| {
            let up = if a > 0.0 { ramp(t, a) } else { 1.0 };
            let down = if b > 0.0 { ramp(n - t - 1.0 / SR, b) } else { 1.0 };
            (l * up * down, r * up * down)
        })
    }
}

/// Constant power, so a sound keeps its size as it crosses the middle.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
    (a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2)
}

/// A finished recording: 16 bits, mono when both ears agree, and never more samples than it has
/// something to say in. Nearly everything here is bright for a moment and dark for a long time
/// after (a struck tooth, a cymbal, a pad that never was), so the beginning is kept at the full
/// rate and the rest at a half or a quarter of it: the difference between a score that takes
/// thirty megabytes and one that takes six. Stored at full scale with its real loudness beside
/// it, so quiet clips do not turn to gravel.
pub struct Clip {
    reels: Vec<Reel>,
    wide: bool,
    /// Frames as played, and how many of them it speaks for (`Take::speaks`).
    frames: u32,
    said: u32,
    gain: f32,
    /// For a note that can be held for ever: having reached the second, go back to the first.
    turn: Option<(u32, u32)>,
}

/// A stretch of a clip, `from` up to `to`, with one stored frame for every `step` played. The
/// stored frames run a little past both ends, so a reader between samples always has neighbours.
struct Reel {
    from: u32,
    to: u32,
    step: u32,
    pcm: Box<[i16]>,
}

/// Stored frames before the first of a reel (there is one more than this after the last).
const PAD: usize = 2;

impl Clip {
    pub fn new(t: &Take) -> Self {
        Self::cut(t, None)
    }

    /// A note that goes on for as long as anyone holds it: from `end` seconds it carries on at
    /// `from`, over a join of `cross` seconds baked into the end.
    pub fn held(t: &Take, from: f32, end: f32, cross: f32) -> Self {
        // on multiples of four, so the coarsest reel lands on a stored frame
        let end = len(end).min(t.frames()) / 4 * 4;
        let from = (len(from) / 4 * 4).min(end / 2);
        let x = len(cross).min(from).min(end - from).max(1);
        let ear = |e: &[f32]| {
            let mut y = e[..end].to_vec();
            for i in 0..x {
                let a = i as f32 / x as f32 * PI / 2.0;
                y[end - x + i] = e[end - x + i] * a.cos() + e[from - x + i] * a.sin();
            }
            // and a little of what comes next, for whoever reads between samples at the join
            y.extend_from_slice(&e[from..from + 96]);
            y
        };
        Self::cut(&Take { l: ear(&t.l), r: ear(&t.r) }, Some((from as u32, end as u32)))
    }

    /// A whole piece that goes round: after its last frame comes its first. It has to have been
    /// recorded that way, for nothing is blended here.
    pub fn looped(t: &Take) -> Self {
        let n = t.frames();
        // and a little of the beginning again, for whoever reads between samples at the join
        let ear = |e: &[f32]| [e, &e[..n.min(96)]].concat();
        Self::cut(&Take { l: ear(&t.l), r: ear(&t.r) }, Some((0, n as u32)))
    }

    /// Minutes of a whole band, or somebody talking: nothing in it is worth weighing, and
    /// somebody is waiting. Played `gain` times as loud as it was recorded.
    pub fn long(t: &Take, round: bool, gain: f32) -> Self {
        let peak = t.peak().max(1e-6);
        let n = t.frames();
        let wide = t.l.iter().zip(&t.r).any(|(a, b)| (a - b).abs() > peak * 1e-3);
        let g = 32_000.0 / peak;
        let kept = PAD + n + 96;
        let mut pcm = Vec::with_capacity(kept * if wide { 2 } else { 1 });
        for i in 0..kept {
            // a little of the end before the beginning, and of the beginning after the end
            let at = match i {
                _ if i < PAD => round.then(|| n - PAD + i),
                _ if i - PAD < n => Some(i - PAD),
                _ => round.then(|| (i - PAD - n) % n),
            };
            let q = |e: &[f32]| at.map_or(0, |k| (e[k] * g).round() as i16);
            pcm.push(q(&t.l));
            if wide {
                pcm.push(q(&t.r));
            }
        }
        let frames = if round { n + 90 } else { n } as u32;
        let reel = Reel { from: 0, to: frames, step: 1, pcm: pcm.into() };
        Clip { reels: vec![reel], wide, frames, said: frames, gain: gain / g, turn: round.then_some((0, n as u32)) }
    }

    fn cut(t: &Take, turn: Option<(u32, u32)>) -> Self {
        let peak = t.peak().max(1e-6);
        let wide = t.l.iter().zip(&t.r).any(|(a, b)| (a - b).abs() > peak * 1e-4);
        let n = t.frames();
        // the last moment before `end` that anything above `fc` can still be heard, through a
        // filter steep enough not to mistake what is below it (eight poles, Butterworth)
        let floor = peak * db(-52.0);
        let until = |fc: f32, end: usize| {
            let g = cutoff(fc);
            let ears: &[&Vec<f32>] = if wide { &[&t.l, &t.r] } else { &[&t.l] };
            ears.iter()
                .map(|x| {
                    let mut f = [Svf::default(); 4];
                    let mut last = 0;
                    for (i, s) in x[..end].iter().enumerate() {
                        let y = f.iter_mut().zip([1.961_57, 1.662_94, 1.111_14, 0.390_18]).fold(*s, |y, (f, k)| f.run_g(y, g, k).hp);
                        if y.abs() > floor {
                            last = i + 1;
                        }
                    }
                    last
                })
                .max()
                .unwrap_or(0)
        };
        // cuts fall on multiples of four, so every rate has a sample there; a stretch too short
        // to be worth its own reel goes with the finer one before it
        let whole = |i: usize| if i + 3000 > n { n } else { i.next_multiple_of(4) };
        let dark = until(4300.0, n);
        let half = whole(until(8800.0, dark));
        let quarter = whole(dark.max(half));
        let quarter = if quarter - half < 3000 && quarter < n { half.max(quarter) } else { quarter };
        let mut thinned: Vec<(u32, usize, usize, Vec<f32>, Vec<f32>)> = Vec::new();
        for (step, from, to) in [(1u32, 0, half), (2, half, quarter), (4, quarter, n)] {
            if to > from {
                let kept = (from / step as usize) as i64 - PAD as i64..to.div_ceil(step as usize) as i64 + PAD as i64 + 1;
                thinned.push((step, from, to, thin(&t.l, step, kept.clone()), if wide { thin(&t.r, step, kept) } else { Vec::new() }));
            }
        }
        // the thinning filter may overshoot a hair past the old peak
        let top = thinned.iter().flat_map(|r| r.3.iter().chain(&r.4)).fold(1e-6f32, |m, x| m.max(x.abs()));
        let g = 32_000.0 / top;
        // round to nearest, never truncate: truncation is a bias, and a bias is a click when
        // forty clips stop at once
        let q = |x: &f32| (x * g).round() as i16;
        let reels = thinned
            .into_iter()
            .map(|(step, from, to, l, r)| {
                let pcm = if wide { l.iter().zip(&r).flat_map(|(a, b)| [q(a), q(b)]).collect() } else { l.iter().map(q).collect() };
                Reel { from: from as u32, to: to as u32, step, pcm }
            })
            .collect();
        Clip { reels, wide, frames: n as u32, said: len(t.speaks()) as u32, gain: 1.0 / g, turn }
    }

    pub fn frames(&self) -> usize {
        self.frames as usize
    }

    pub fn said(&self) -> usize {
        self.said as usize
    }

    /// Frames of the stretch that goes round; all of it, if none does.
    pub fn lap(&self) -> usize {
        self.turn.map_or(self.frames(), |(from, end)| (end - from) as usize)
    }

    /// Whether somebody has to let go of it.
    pub fn is_held(&self) -> bool {
        self.turn.is_some()
    }

    /// All of it once, as it will be heard.
    pub fn again(&self) -> Take {
        let mut out = vec![(0.0, 0.0); self.lap().max(self.frames().min(self.lap()))];
        self.mix(&mut out, 0.0, 1.0, (1.0, 1.0), (1.0, 1.0));
        Take { l: out.iter().map(|x| x.0).collect(), r: out.iter().map(|x| x.1).collect() }
    }

    pub fn bytes(&self) -> usize {
        self.reels.iter().map(|r| r.pcm.len() * 2).sum()
    }

    /// Mix it into `out` (left, right) from frame `pos`, moving `rate` frames per sample, with
    /// gains gliding from `a` to `b` across the block. Returns the position it got to.
    pub fn mix(&self, out: &mut [(f32, f32)], pos: f64, rate: f64, a: (f32, f32), b: (f32, f32)) -> f64 {
        let n = out.len();
        let Some((from, end)) = self.turn.map(|t| (t.0 as f64, t.1 as f64)) else {
            return self.once(out, pos, rate, a, b);
        };
        let g = |j: usize| {
            let x = j as f32 / n as f32;
            (lerp(a.0, b.0, x), lerp(a.1, b.1, x))
        };
        let mut j = 0;
        while j < n {
            let mut at = pos + rate * j as f64;
            if at >= end {
                at = from + (at - from) % (end - from);
            }
            let k = (((end - at) / rate).ceil().max(1.0) as usize).min(n - j);
            self.once(&mut out[j..j + k], at, rate, g(j), g(j + k));
            j += k;
        }
        pos + rate * n as f64
    }

    fn once(&self, out: &mut [(f32, f32)], pos: f64, rate: f64, a: (f32, f32), b: (f32, f32)) -> f64 {
        let n = out.len();
        let glide = ((b.0 - a.0) * self.gain / n as f32, (b.1 - a.1) * self.gain / n as f32);
        for r in &self.reels {
            // the samples of this block that fall on this reel
            let at = |frame: u32| ((frame as f64 - pos) / rate).ceil().clamp(0.0, n as f64) as usize;
            let (k0, k1) = (at(r.from), at(r.to));
            if k0 < k1 {
                let g = (a.0 * self.gain + glide.0 * k0 as f32, a.1 * self.gain + glide.1 * k0 as f32);
                r.mix(&mut out[k0..k1], pos + rate * k0 as f64, rate, g, glide, self.wide);
            }
        }
        pos + rate * n as f64
    }
}

impl Reel {
    fn mix(&self, out: &mut [(f32, f32)], pos: f64, rate: f64, g: (f32, f32), glide: (f32, f32), wide: bool) {
        let (mut gl, mut gr) = g;
        let local = pos - self.from as f64;
        if self.step == 1 && rate == 1.0 && local.fract() == 0.0 {
            // the common case by far: every note of a healthy score, straight across
            let from = local as usize + PAD;
            if wide {
                for (o, s) in out.iter_mut().zip(self.pcm[from * 2..].chunks_exact(2)) {
                    o.0 += s[0] as f32 * gl;
                    o.1 += s[1] as f32 * gr;
                    gl += glide.0;
                    gr += glide.1;
                }
            } else {
                for (o, s) in out.iter_mut().zip(&self.pcm[from..]) {
                    let x = *s as f32;
                    o.0 += x * gl;
                    o.1 += x * gr;
                    gl += glide.0;
                    gr += glide.1;
                }
            }
            return;
        }
        let mut p = local / self.step as f64 + PAD as f64;
        let v = rate / self.step as f64;
        for o in out.iter_mut() {
            let i = p as usize;
            let x = (p - i as f64) as f32;
            if wide {
                let s = &self.pcm[(i - 1) * 2..(i + 3) * 2];
                o.0 += hermite(s[0] as f32, s[2] as f32, s[4] as f32, s[6] as f32, x) * gl;
                o.1 += hermite(s[1] as f32, s[3] as f32, s[5] as f32, s[7] as f32, x) * gr;
            } else {
                let s = &self.pcm[i - 1..i + 3];
                let y = hermite(s[0] as f32, s[1] as f32, s[2] as f32, s[3] as f32, x);
                o.0 += y * gl;
                o.1 += y * gr;
            }
            gl += glide.0;
            gr += glide.1;
            p += v;
        }
    }
}

/// Every `step`th sample over `kept` (counted in what is left), after taking out what would fold
/// back: a windowed sinc, because nobody is waiting for this one. Past the ends is silence.
fn thin(x: &[f32], step: u32, kept: std::ops::Range<i64>) -> Vec<f32> {
    let n = x.len() as i64;
    if step == 1 {
        return kept.map(|i| if (0..n).contains(&i) { x[i as usize] } else { 0.0 }).collect();
    }
    let half = 14 * step as i64;
    let fc = 0.46 / step as f32;
    let mut taps: Vec<f32> = (-half..=half)
        .map(|i| {
            let t = i as f32;
            let sinc = if i == 0 { 2.0 * fc } else { (TAU * fc * t).sin() / (PI * t) };
            let w = i as f32 / (half as f32 + 1.0);
            sinc * (0.42 + 0.5 * (PI * w).cos() + 0.08 * (TAU * w).cos())
        })
        .collect();
    let sum: f32 = taps.iter().sum();
    taps.iter_mut().for_each(|w| *w /= sum);
    kept.map(|k| {
        let from = k * step as i64 - half;
        let skip = (-from).max(0);
        let to = (from + taps.len() as i64).min(n);
        if from + skip >= to {
            return 0.0;
        }
        x[(from + skip) as usize..to as usize].iter().zip(&taps[skip as usize..]).map(|(a, w)| a * w).sum()
    })
    .collect()
}

// ---------------------------------------------------------------------------------------------
// Spaces
// ---------------------------------------------------------------------------------------------

struct Line {
    buf: Vec<f32>,
    w: usize,
}

impl Line {
    fn new(n: usize) -> Self {
        Line { buf: vec![0.0; n.max(4)], w: 0 }
    }

    fn write(&mut self, x: f32) {
        self.buf[self.w] = x;
        self.w += 1;
        if self.w == self.buf.len() {
            self.w = 0;
        }
    }

    /// `d` samples ago, between samples.
    fn read(&self, d: f32) -> f32 {
        let n = self.buf.len();
        let i = d as usize;
        let x = d - i as f32;
        let back = |k: usize| {
            let at = self.w + n - 1 - k.min(n - 1);
            self.buf[if at >= n { at - n } else { at }]
        };
        lerp(back(i), back(i + 1), x)
    }
}

/// A space to stand in: `N` delays of unrelated lengths feeding each other through a matrix
/// that loses nothing, with the air taking a little top off every lap. The lengths drift by a
/// few samples, which is what keeps a long tail from ringing like a pipe. A tail needs about as
/// many seconds of delay as a sixth of its own length or some notes ring on and others do not:
/// eight lines will do for a room, a dark hall that rings for five seconds wants sixteen.
pub struct Verb<const N: usize> {
    pre: Line,
    pre_len: f32,
    smear: [Line; 4],
    lines: [Line; N],
    lens: [f32; N],
    gains: [f32; N],
    dull: [f32; N],
    keep: f32,
    drift: [f32; N],
    drift_v: [f32; N],
    low: [f32; 2],
}

pub type Room = Verb<8>;
pub type Hall = Verb<16>;

const LINE_RATIOS: [f32; 16] = [1.0, 1.553, 1.127, 1.709, 1.283, 1.861, 1.429, 2.0, 1.061, 1.629, 1.201, 1.783, 1.353, 1.931, 1.487, 2.083];
const SMEAR: [usize; 4] = [113, 173, 281, 367];

impl<const N: usize> Verb<N> {
    /// `size` is the shortest path in milliseconds (a cupboard is 3, a cathedral 45), `t60` how
    /// long it rings, `air` the hertz above which it gives up early, `pre_ms` how far off the
    /// walls are.
    pub fn new(size: f32, t60: f32, air: f32, pre_ms: f32) -> Self {
        let lens: [f32; N] = std::array::from_fn(|i| (LINE_RATIOS[i % 16] * size * 0.001 * SR).max(24.0).round() + 0.37);
        let mut v = Verb {
            pre: Line::new((pre_ms * 0.001 * SR) as usize + 8),
            pre_len: pre_ms * 0.001 * SR,
            smear: SMEAR.map(|n| Line::new(((n as f32 * (size / 30.0).clamp(0.12, 1.0)) as usize).max(5))),
            lines: lens.map(|n| Line::new(n as usize + 32)),
            lens,
            gains: [0.0; N],
            dull: [0.0; N],
            keep: 0.0,
            drift: std::array::from_fn(|i| (i as f32 * 1.3) % 7.0),
            drift_v: std::array::from_fn(|i| (0.00012 + 0.00002 * i as f32) * if i % 2 == 0 { 1.0 } else { -1.0 }),
            low: [0.0; 2],
        };
        v.tune(t60, air);
        v
    }

    /// Change how long it rings without emptying it, so one hall can serve a whole crossfade.
    pub fn tune(&mut self, t60: f32, air: f32) {
        for (g, n) in self.gains.iter_mut().zip(&self.lens) {
            *g = (-6.9078 * n / SR / t60.max(0.05)).exp();
        }
        self.keep = (-TAU * air / SR).exp();
    }

    pub fn run(&mut self, l: f32, r: f32) -> (f32, f32) {
        self.pre.write((l + r) * 0.5);
        let mut x = self.pre.read(self.pre_len);
        for s in &mut self.smear {
            // an allpass: smears a click into a puff without colouring it
            let n = s.buf.len();
            let old = s.buf[s.w];
            let fed = x + 0.62 * old;
            s.buf[s.w] = fed;
            s.w = if s.w + 1 == n { 0 } else { s.w + 1 };
            x = old - 0.62 * fed;
        }
        let side = (l - r) * 0.25;
        let mut v = [0.0f32; N];
        let (mut wet_l, mut wet_r) = (0.0, 0.0);
        for i in 0..N {
            self.drift[i] += self.drift_v[i];
            if !(0.0..=7.0).contains(&self.drift[i]) {
                self.drift_v[i] = -self.drift_v[i];
                self.drift[i] = self.drift[i].clamp(0.0, 7.0);
            }
            let y = self.lines[i].read(self.lens[i] + self.drift[i]);
            self.dull[i] = y + (self.dull[i] - y) * self.keep;
            let y = self.dull[i] * self.gains[i];
            v[i] = y;
            // odd lines to one ear, even to the other, and a little of each to both
            let y = if i % 4 < 2 { y } else { -y };
            if i % 2 == 0 {
                wet_l += y;
                wet_r += y * 0.3;
            } else {
                wet_r += y;
                wet_l -= y * 0.3;
            }
        }
        // the matrix: a Hadamard butterfly, scaled so the energy going round stays the same
        let mut step = 1;
        while step < N {
            for i in 0..N {
                if i & step == 0 {
                    let (a, b) = (v[i], v[i + step]);
                    v[i] = a + b;
                    v[i + step] = a - b;
                }
            }
            step *= 2;
        }
        let even = 1.0 / (N as f32).sqrt();
        for (i, (line, y)) in self.lines.iter_mut().zip(&v).enumerate() {
            line.write(y * even + if i % 2 == 0 { x + side } else { x - side });
        }
        // a room never booms below the note that was played in it
        self.low[0] += (wet_l - self.low[0]) * 0.009;
        self.low[1] += (wet_r - self.low[1]) * 0.009;
        let out = 0.99 * even;
        ((wet_l - self.low[0]) * out, (wet_r - self.low[1]) * out)
    }
}

// ---------------------------------------------------------------------------------------------
// The last thing before the speakers
// ---------------------------------------------------------------------------------------------

const LIMIT_BLOCK: usize = 64;

/// A look-ahead limiter. It hears everything a millisecond and a half early, so it can lean out
/// of the way before a peak lands instead of flattening it: the gain glides between block
/// corners, and each corner already obeys the loudest thing on either side of it.
pub struct Limiter {
    ceiling: f32,
    /// How much of the way back to unity it travels per block.
    release: f32,
    held: [[(f32, f32); LIMIT_BLOCK]; 2],
    need: [f32; 2],
    gain: f32,
    at: usize,
    out: [(f32, f32); LIMIT_BLOCK],
}

impl Limiter {
    pub fn new(ceiling: f32, release_ms: f32) -> Self {
        Limiter {
            ceiling,
            release: 1.0 - (-(LIMIT_BLOCK as f32) / (release_ms * 0.001 * SR)).exp(),
            held: [[(0.0, 0.0); LIMIT_BLOCK]; 2],
            need: [1.0; 2],
            gain: 1.0,
            at: 0,
            out: [(0.0, 0.0); LIMIT_BLOCK],
        }
    }

    /// How hard it is working right now (1 is not at all).
    pub fn gain(&self) -> f32 {
        self.gain
    }

    pub fn run(&mut self, x: (f32, f32)) -> (f32, f32) {
        let y = self.out[self.at];
        self.held[1][self.at] = x;
        self.at += 1;
        if self.at == LIMIT_BLOCK {
            self.at = 0;
            let peak = self.held[1].iter().fold(0.0f32, |m, s| m.max(s.0.abs()).max(s.1.abs()));
            self.need[1] = if peak > self.ceiling { self.ceiling / peak } else { 1.0 };
            let corner = (self.gain + (1.0 - self.gain) * self.release).min(self.need[0]).min(self.need[1]);
            let step = (corner - self.gain) / LIMIT_BLOCK as f32;
            for i in 0..LIMIT_BLOCK {
                let g = self.gain + step * (i + 1) as f32;
                self.out[i] = (self.held[0][i].0 * g, self.held[0][i].1 * g);
            }
            self.gain = corner;
            self.held[0] = self.held[1];
            self.need[0] = self.need[1];
        }
        y
    }
}

// ---------------------------------------------------------------------------------------------
// Out of the door
// ---------------------------------------------------------------------------------------------

/// Points of the curve drawn through the samples, for each sample that leaves.
const TAPS: usize = 24;

/// From the 44.1 kHz everything is made in to whatever the sound card runs at. The library
/// under Bevy would do it, but by drawing straight lines from sample to sample (which takes
/// the shine off a music box) and with a tick at the seams on some cards. This draws the curve
/// that was there, at 192 kHz: four samples for every one of a 48 kHz card, two for a 96, one
/// for a 192, so all the library has left to do is to pick every so-manieth.
pub struct Door {
    /// The filter at each of the places a new sample can fall between two old ones.
    bank: Vec<[f32; TAPS]>,
    past: [(f32, f32); TAPS],
    at: usize,
}

impl Door {
    pub const RATE: u32 = 192_000;
    /// 147 frames in make 640 out, and then the pattern starts again.
    const IN: usize = 147;
    pub const OUT: usize = 640;

    pub fn new() -> Self {
        // a sinc that shuts at 20.5 kHz, under a Blackman window
        let shut = 20_500.0 / SR;
        let bank = (0..Self::OUT)
            .map(|p| {
                let frac = p as f32 / Self::OUT as f32;
                let mut row = [0.0f32; TAPS];
                for (k, c) in row.iter_mut().enumerate() {
                    // (the newest sample is the last one)
                    let x = k as f32 - (TAPS / 2 - 1) as f32 - frac;
                    let sinc = if x.abs() < 1e-5 { 2.0 * shut } else { (TAU * shut * x).sin() / (std::f32::consts::PI * x) };
                    let w = (x / (TAPS / 2) as f32).clamp(-1.0, 1.0) * std::f32::consts::PI;
                    *c = sinc * (0.42 + 0.5 * w.cos() + 0.08 * (2.0 * w).cos());
                }
                // every place lets the same amount through, or a held note would hum
                let sum: f32 = row.iter().sum();
                row.map(|c| c / sum)
            })
            .collect();
        Door { bank, past: [(0.0, 0.0); TAPS], at: 0 }
    }

    pub fn next(&mut self, mut feed: impl FnMut() -> (f32, f32)) -> (f32, f32) {
        self.at += Self::IN;
        if self.at >= Self::OUT {
            self.at -= Self::OUT;
            self.past.copy_within(1.., 0);
            self.past[TAPS - 1] = feed();
        }
        self.bank[self.at].iter().zip(&self.past).fold((0.0, 0.0), |(l, r), (c, x)| (l + c * x.0, r + c * x.1))
    }
}
