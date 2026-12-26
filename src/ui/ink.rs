//! INK: the drawing board every picture in the interface is made on.
//!
//! A small vector rasteriser that runs on the CPU at boot. Shapes go down flat, one over
//! another, like paint on a cel; edges are exact (the area of each pixel a shape covers, not
//! samples), and an ink outline is grown round whatever a [`Board::inked`] group happened to
//! draw, so a picture is only ever drawn once.
//!
//! Y points DOWN here (it is a screen), and a board has its own units: a patch is a hundred
//! across with the origin in the middle whatever size it is rasterised at.
//!
//! [`pen`] reads the little pen language described at the top of `lettering.rs`; the letters
//! and the pictures are drawn with the same pen.

use bevy::math::{Mat2, Vec2};

/// A colour as you would write it: `0xRRGGBB`.
pub type Rgb = u32;

/// sRGB bytes to linear light, which is where colours mix like light does.
pub fn linear(c: Rgb) -> [f32; 3] {
    [16, 8, 0].map(|s| {
        let v = ((c >> s) & 0xFF) as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    })
}

fn encode(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0 + 0.5) as u8
}

/// A colour some way toward another, mixed as light.
pub fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let (x, y) = (linear(a), linear(b));
    (0..3).fold(0, |c, i| c << 8 | encode(x[i] + (y[i] - x[i]) * t) as u32)
}

// ------------------------------------------------------------------ the pen

/// One stroke of a pen path: a line of points, and what is to be done with it.
#[derive(Clone, Default, Debug)]
pub struct Run {
    pub pts: Vec<Vec2>,
    /// The pen's size, as a share of whatever is holding it.
    pub fat: f32,
    pub closed: bool,
    pub fill: bool,
    pub knock: bool,
}

/// Follow a pen path. `square` is how square its arcs are (the exponent of a superellipse; 2
/// is a circle).
pub fn pen(path: &str, square: f32) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    let (mut fat, mut knock, mut fill) = (1.0f32, false, false);
    let mut run = Run::default();
    let mut words = path.split_ascii_whitespace().peekable();
    let mut nums: Vec<f32> = Vec::with_capacity(6);
    let lift = |run: &mut Run, out: &mut Vec<Run>| {
        if !run.pts.is_empty() {
            out.push(std::mem::take(run));
        }
    };
    while let Some(w) = words.next() {
        let (cmd, rest) = w.split_at(1);
        nums.clear();
        nums.extend(rest.parse::<f32>().ok());
        while let Some(n) = words.peek().and_then(|w| w.parse::<f32>().ok()) {
            nums.push(n);
            words.next();
        }
        let at = |i: usize| Vec2::new(nums[i], nums[i + 1]);
        match cmd {
            "M" | "P" | "|" | "K" => lift(&mut run, &mut out),
            _ => {}
        }
        if run.pts.is_empty() && matches!(cmd, "M" | "L" | "C" | "Q" | "O" | "P") {
            run = Run { fat, knock, fill: std::mem::take(&mut fill), ..Default::default() };
        }
        let from = run.pts.last().copied().unwrap_or_default();
        let steps = |a: Vec2, b: Vec2, c: Vec2, d: Vec2| ((a.distance(b) + b.distance(c) + c.distance(d)) / 34.0).ceil().clamp(6.0, 26.0) as usize;
        match cmd {
            "M" | "L" => run.pts.push(at(0)),
            "Q" => {
                let (a, b, c) = (from, at(0), at(2));
                let n = steps(a, b, b, c);
                run.pts.extend((1..=n).map(|i| i as f32 / n as f32).map(|t| a.lerp(b, t).lerp(b.lerp(c, t), t)));
            }
            "C" => {
                let (a, b, c, d) = (from, at(0), at(2), at(4));
                let n = steps(a, b, c, d);
                run.pts.extend((1..=n).map(|i| i as f32 / n as f32).map(|t| {
                    let (ab, bc, cd) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
                    ab.lerp(bc, t).lerp(bc.lerp(cd, t), t)
                }));
            }
            "O" => {
                let (c, r) = (at(0), at(2));
                let (a, b) = (nums[4].to_radians(), nums[5].to_radians());
                let e = 2.0 / square;
                let n = ((b - a).abs() / 0.17).ceil().max(3.0) as usize;
                run.pts.extend((0..=n).map(|i| {
                    let (s, k) = (a + (b - a) * i as f32 / n as f32).sin_cos();
                    c + r * Vec2::new(k.signum() * k.abs().powf(e), s.signum() * s.abs().powf(e))
                }));
            }
            "P" => {
                run.pts = vec![at(0), at(0)];
                run.fat = nums.get(2).copied().unwrap_or(1.0) * fat;
                lift(&mut run, &mut out);
            }
            "Z" => {
                run.closed = true;
                run.pts.extend(run.pts.first().copied());
                lift(&mut run, &mut out);
            }
            "W" => fat = nums[0],
            "F" => fill = true,
            "K" => knock = true,
            _ => {}
        }
    }
    lift(&mut run, &mut out);
    out
}

// ------------------------------------------------------------------ shapes

/// Closed rings of points, ready to fill.
pub type Rings = Vec<Vec<Vec2>>;

pub fn oval(c: Vec2, r: Vec2) -> Rings {
    let n = ((r.max_element() * 1.6) as usize).clamp(16, 72);
    vec![(0..n).map(|i| c + r * Vec2::from_angle(i as f32 / n as f32 * std::f32::consts::TAU)).collect()]
}

pub fn disc(c: Vec2, r: f32) -> Rings {
    oval(c, Vec2::splat(r))
}

/// A box with its corners rounded off.
pub fn slab(c: Vec2, half: Vec2, r: f32) -> Rings {
    let r = r.min(half.min_element());
    let k = half - r;
    let mut ring = Vec::with_capacity(32);
    for (i, s) in [Vec2::new(1.0, 1.0), Vec2::new(-1.0, 1.0), Vec2::new(-1.0, -1.0), Vec2::new(1.0, -1.0)].into_iter().enumerate() {
        ring.extend((0..=7).map(|j| c + k * s + r * Vec2::from_angle((i as f32 + j as f32 / 7.0) * std::f32::consts::FRAC_PI_2)));
    }
    vec![ring]
}

/// A star, or a bang: `n` points out to `r.x`, in to `r.y`, the first one straight up.
pub fn star(c: Vec2, r: Vec2, n: usize, turn: f32) -> Rings {
    let step = std::f32::consts::PI / n as f32;
    vec![(0..n * 2).map(|i| c + Vec2::from_angle(turn - std::f32::consts::FRAC_PI_2 + i as f32 * step) * if i % 2 == 0 { r.x } else { r.y }).collect()]
}

/// The outline of a fat line with round ends: one ring that never crosses itself the wrong
/// way round, so it fills clean.
pub fn fatten(pts: &[Vec2], half: f32) -> Rings {
    let mut p: Vec<Vec2> = Vec::with_capacity(pts.len());
    for q in pts {
        if p.last().is_none_or(|l| l.distance_squared(*q) > 1e-6) {
            p.push(*q);
        }
    }
    if p.len() < 2 {
        return p.first().map(|c| disc(*c, half)).unwrap_or_default();
    }
    let mut ring = Vec::with_capacity(p.len() * 3 + 24);
    let arc = |ring: &mut Vec<Vec2>, c: Vec2, a: Vec2, b: Vec2| {
        // the short way round from a to b, turning the way a side of a line turns
        let sweep = a.angle_to(b);
        let sweep = if sweep < -1e-3 { sweep + std::f32::consts::TAU } else { sweep };
        let n = (sweep.abs() / 0.35).ceil().max(1.0) as usize;
        ring.extend((0..=n).map(|i| c + Vec2::from_angle(sweep * i as f32 / n as f32).rotate(a)));
    };
    for side in 0..2 {
        if side == 1 {
            p.reverse();
        }
        for i in 0..p.len() - 1 {
            let n = (p[i + 1] - p[i]).normalize().perp() * -half;
            ring.push(p[i] + n);
            ring.push(p[i + 1] + n);
            let next = if i + 2 < p.len() { (p[i + 2] - p[i + 1]).normalize().perp() * -half } else { -n };
            if n.perp_dot(next) > 1e-3 || i + 2 == p.len() {
                arc(&mut ring, p[i + 1], n, next);
            } else {
                // the inside of a bend goes by way of the corner
                ring.push(p[i + 1]);
            }
        }
    }
    vec![ring]
}

// ------------------------------------------------------------------ the board

/// What a shape is filled with.
#[derive(Clone, Copy)]
pub struct Paint {
    pub rgb: Rgb,
    pub alpha: f32,
    /// Stitched in this direction (radians), if at all: satin catches the light in lines.
    pub thread: Option<f32>,
}

impl From<Rgb> for Paint {
    fn from(rgb: Rgb) -> Self {
        Paint { rgb, alpha: 1.0, thread: None }
    }
}

pub fn thread(rgb: Rgb, angle: f32) -> Paint {
    Paint { rgb, alpha: 1.0, thread: Some(angle) }
}

pub fn wash(rgb: Rgb, alpha: f32) -> Paint {
    Paint { rgb, alpha, thread: None }
}

/// How much of each pixel in a box a shape covers.
struct Cover {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    a: Vec<f32>,
}

pub struct Board {
    pub w: usize,
    pub h: usize,
    /// Linear light, alpha multiplied in.
    px: Vec<[f32; 4]>,
    /// Units to pixels.
    scale: f32,
    turn: Mat2,
    shift: Vec2,
    clip: Vec<Vec<f32>>,
}

impl Board {
    /// A board `w` by `h` pixels, `units` units across, the origin in the middle.
    pub fn new(w: usize, h: usize, units: f32) -> Self {
        let scale = w as f32 / units;
        Self { w, h, px: vec![[0.0; 4]; w * h], scale, turn: Mat2::from_diagonal(Vec2::splat(scale)), shift: Vec2::new(w as f32, h as f32) * 0.5, clip: Vec::new() }
    }

    /// Draw somewhere else: moved, scaled (negative flips) and turned clockwise.
    pub fn at(&mut self, p: Vec2, size: Vec2, turn: f32, f: impl FnOnce(&mut Board)) {
        let keep = (self.turn, self.shift, self.scale);
        self.shift += self.turn * p;
        self.turn = self.turn * Mat2::from_angle(turn) * Mat2::from_diagonal(size);
        self.scale *= size.abs().max_element();
        f(self);
        (self.turn, self.shift, self.scale) = keep;
    }

    fn cover(&self, rings: &[Vec<Vec2>]) -> Option<Cover> {
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        let rings: Vec<Vec<Vec2>> = rings
            .iter()
            .map(|r| {
                r.iter()
                    .map(|p| {
                        let q = self.turn * *p + self.shift;
                        (lo, hi) = (lo.min(q), hi.max(q));
                        q
                    })
                    .collect()
            })
            .collect();
        let size = Vec2::new(self.w as f32, self.h as f32);
        let (lo, hi) = (lo.floor().max(Vec2::ZERO), hi.ceil().min(size));
        if hi.x <= lo.x || hi.y <= lo.y {
            return None;
        }
        let (x, y, w, h) = (lo.x as usize, lo.y as usize, (hi.x - lo.x) as usize, (hi.y - lo.y) as usize);
        // each edge adds what it changes to its row; summing along the row gives the area
        let row = w + 2;
        let mut acc = vec![0.0f32; row * h];
        for r in &rings {
            for i in 0..r.len() {
                edge(&mut acc, row, w as f32, h, r[i] - lo, r[(i + 1) % r.len()] - lo);
            }
        }
        let mut a = vec![0.0f32; w * h];
        for j in 0..h {
            let mut sum = 0.0;
            for i in 0..w {
                sum += acc[j * row + i];
                a[j * w + i] = sum.abs().min(1.0);
            }
        }
        Some(Cover { x, y, w, h, a })
    }

    fn lay(&mut self, c: &Cover, paint: Paint) {
        let rgb = linear(paint.rgb);
        for j in 0..c.h {
            for i in 0..c.w {
                let mut a = c.a[j * c.w + i] * paint.alpha;
                if a <= 0.001 {
                    continue;
                }
                let k = (c.y + j) * self.w + c.x + i;
                for m in &self.clip {
                    a *= m[k];
                }
                let lit = match paint.thread {
                    // threads lie a couple of pixels apart whatever the size: finer than that
                    // is grey, coarser is corduroy
                    Some(th) => {
                        let (s, n) = th.sin_cos();
                        let u = ((c.x + i) as f32 * n + (c.y + j) as f32 * s) / 2.7;
                        let v = u - u.floor();
                        1.0 + 0.17 * (if v < 0.5 { v } else { 1.0 - v }) * 4.0 - 0.17
                    }
                    None => 1.0,
                };
                let d = &mut self.px[k];
                for q in 0..3 {
                    d[q] = rgb[q] * lit * a + d[q] * (1.0 - a);
                }
                d[3] = a + d[3] * (1.0 - a);
            }
        }
    }

    /// Fill rings with one flat colour.
    pub fn fill(&mut self, rings: &[Vec<Vec2>], paint: impl Into<Paint>) {
        if let Some(c) = self.cover(rings) {
            self.lay(&c, paint.into());
        }
    }

    /// Fill rings in two tones: lit from the upper left, `shade` where they turn away. This is
    /// the toon pass's one step of shadow, painted on.
    pub fn solid(&mut self, rings: &[Vec<Vec2>], lit: impl Into<Paint>, shade: Rgb) {
        self.solid_by(rings, lit, shade, Vec2::new(-4.5, -5.0));
    }

    pub fn solid_by(&mut self, rings: &[Vec<Vec2>], lit: impl Into<Paint>, shade: Rgb, off: Vec2) {
        let lit = lit.into();
        let Some(c) = self.cover(rings) else { return };
        self.lay(&c, Paint { rgb: shade, ..lit });
        let moved: Rings = rings.iter().map(|r| r.iter().map(|p| *p + off).collect()).collect();
        self.within(rings, |b| b.fill(&moved, lit));
    }

    /// Draw a pen path: filled strokes as shapes, the rest `width` units wide.
    pub fn draw(&mut self, path: &str, width: f32, paint: impl Into<Paint>) {
        let paint = paint.into();
        for run in pen(path, 2.0) {
            if run.fill {
                self.fill(&[run.pts], paint);
            } else {
                self.fill(&fatten(&run.pts, width * 0.5 * run.fat), paint);
            }
        }
    }

    /// Draw only inside a shape.
    pub fn within(&mut self, rings: &[Vec<Vec2>], f: impl FnOnce(&mut Board)) {
        let Some(c) = self.cover(rings) else { return };
        let mut mask = vec![0.0; self.w * self.h];
        for j in 0..c.h {
            let at = (c.y + j) * self.w + c.x;
            mask[at..at + c.w].copy_from_slice(&c.a[j * c.w..(j + 1) * c.w]);
        }
        self.clip.push(mask);
        f(self);
        self.clip.pop();
    }

    /// Draw a picture and put one ink line round the outside of all of it.
    pub fn inked(&mut self, width: f32, ink: Rgb, f: impl FnOnce(&mut Board)) {
        let clear = vec![[0.0; 4]; self.w * self.h];
        let under = std::mem::replace(&mut self.px, clear);
        let clip = std::mem::take(&mut self.clip);
        f(self);
        let mine = std::mem::replace(&mut self.px, under);
        self.clip = clip;
        let grown = grow(&mine, self.w, self.h, width * self.scale);
        self.lay(&Cover { x: 0, y: 0, w: self.w, h: self.h, a: grown }, ink.into());
        for (k, s) in mine.iter().enumerate() {
            if s[3] <= 0.0 {
                continue;
            }
            let m = self.clip.iter().fold(1.0, |m, c| m * c[k]);
            let d = &mut self.px[k];
            for q in 0..4 {
                d[q] = s[q] * m + d[q] * (1.0 - s[3] * m);
            }
        }
    }

    /// Put linear, alpha-multiplied pixels down over what is there (`still.rs` draws models
    /// this way).
    pub fn stamp(&mut self, px: &[[f32; 4]]) {
        for (d, s) in self.px.iter_mut().zip(px) {
            for q in 0..4 {
                d[q] = s[q] + d[q] * (1.0 - s[3]);
            }
        }
    }

    /// Another board of the same size, laid over this one so many units along.
    pub fn paste(&mut self, other: &Board, by: Vec2) {
        let (dx, dy) = ((by.x * self.scale).round() as isize, (by.y * self.scale).round() as isize);
        for y in 0..self.h as isize {
            for x in 0..self.w as isize {
                let (u, v) = (x - dx, y - dy);
                if (0..other.w as isize).contains(&u) && (0..other.h as isize).contains(&v) {
                    let s = other.px[v as usize * other.w + u as usize];
                    let d = &mut self.px[y as usize * self.w + x as usize];
                    for q in 0..4 {
                        d[q] = s[q] + d[q] * (1.0 - s[3]);
                    }
                }
            }
        }
    }

    /// Whether anything on it reaches its edge.
    pub fn runs_off(&self) -> bool {
        let (w, h) = (self.w, self.h);
        (0..w * h).any(|k| (k % w == 0 || k % w == w - 1 || k / w == 0 || k / w == h - 1) && self.px[k][3] > 0.02)
    }

    /// A board half the size (the next mip down).
    pub fn halved(&self) -> Board {
        let (w, h) = (self.w / 2, self.h / 2);
        let mut px = vec![[0.0; 4]; w * h];
        for (k, d) in px.iter_mut().enumerate() {
            let (x, y) = (k % w * 2, k / w * 2);
            for s in [y * self.w + x, y * self.w + x + 1, (y + 1) * self.w + x, (y + 1) * self.w + x + 1] {
                for q in 0..4 {
                    d[q] += self.px[s][q] * 0.25;
                }
            }
        }
        Board { w, h, px, scale: self.scale * 0.5, turn: self.turn * 0.5, shift: self.shift * 0.5, clip: Vec::new() }
    }

    /// Straight-alpha sRGB bytes, as a texture wants them. Empty pixels take `bleed`, so a
    /// filtered edge fades into the outline's colour and never into black or white.
    pub fn bytes(&self, bleed: Rgb) -> Vec<u8> {
        // the curve once, not once a pixel
        let curve: Vec<u8> = (0..4096).map(|i| encode((i as f32 + 0.5) / 4096.0)).collect();
        let empty = [(bleed >> 16) as u8, (bleed >> 8) as u8, bleed as u8, 0];
        let mut out = Vec::with_capacity(self.px.len() * 4);
        for p in &self.px {
            if p[3] < 0.002 {
                out.extend(empty);
                continue;
            }
            let k = 4095.0 / p[3];
            out.extend([curve[((p[0] * k) as usize).min(4095)], curve[((p[1] * k) as usize).min(4095)], curve[((p[2] * k) as usize).min(4095)], (p[3].min(1.0) * 255.0 + 0.5) as u8]);
        }
        out
    }
}

/// One edge's contribution to the coverage sums (signed trapezoids, a row at a time).
fn edge(acc: &mut [f32], row: usize, w: f32, h: usize, a: Vec2, b: Vec2) {
    if (a.y - b.y).abs() < 1e-7 {
        return;
    }
    let (dir, a, b) = if a.y < b.y { (1.0, a, b) } else { (-1.0, b, a) };
    let slope = (b.x - a.x) / (b.y - a.y);
    let y0 = a.y.max(0.0);
    let mut x = a.x + (y0 - a.y) * slope;
    let end = b.y.min(h as f32);
    let mut j = y0 as usize;
    while j < h && (j as f32) < end {
        let dy = ((j + 1) as f32).min(end) - (j as f32).max(y0);
        let x1 = x + slope * dy;
        let (l, r) = if x < x1 { (x, x1) } else { (x1, x) };
        let (l, r) = (l.clamp(0.0, w), r.clamp(0.0, w));
        let d = dy * dir;
        let at = j * row;
        let li = l as usize;
        let ri = r.ceil() as usize;
        if ri <= li + 1 {
            let mid = (l + r) * 0.5 - li as f32;
            acc[at + li] += d * (1.0 - mid);
            acc[at + li + 1] += d * mid;
        } else {
            let s = 1.0 / (r - l);
            let lf = l - li as f32;
            let first = 0.5 * s * (1.0 - lf) * (1.0 - lf);
            let rf = r - ri as f32 + 1.0;
            let last = 0.5 * s * rf * rf;
            acc[at + li] += d * first;
            if ri == li + 2 {
                acc[at + li + 1] += d * (1.0 - first - last);
            } else {
                let second = s * (1.5 - lf);
                acc[at + li + 1] += d * (second - first);
                for i in li + 2..ri - 1 {
                    acc[at + i] += d * s;
                }
                let sum = second + (ri - li - 3) as f32 * s;
                acc[at + ri - 1] += d * (1.0 - sum - last);
            }
            acc[at + ri] += d * last;
        }
        x = x1;
        j += 1;
    }
}

/// How much of each pixel is within `r` pixels of the picture: the exact distance to its edge,
/// two sweeps of parabolas (Felzenszwalb and Huttenlocher).
fn grow(px: &[[f32; 4]], w: usize, h: usize, r: f32) -> Vec<f32> {
    const NEVER: f32 = 1.0e9;
    let mut f: Vec<f32> = px
        .iter()
        .map(|p| match p[3] {
            a if a > 0.996 => 0.0,
            a if a < 0.004 => NEVER,
            a => (0.5 - a).max(0.0).powi(2),
        })
        .collect();
    let n = w.max(h);
    let (mut line, mut v, mut z) = (vec![0.0f32; n], vec![0usize; n], vec![0.0f32; n + 1]);
    let mut sweep = |f: &mut [f32], from: usize, step: usize, len: usize| {
        for i in 0..len {
            line[i] = f[from + i * step];
        }
        let mut k = 0usize;
        v[0] = 0;
        z[0] = -NEVER;
        z[1] = NEVER;
        for q in 1..len {
            let sq = |i: usize| (i * i) as f32;
            loop {
                let p = v[k];
                let s = ((line[q] + sq(q)) - (line[p] + sq(p))) / (2.0 * (q - p) as f32);
                if s <= z[k] && k > 0 {
                    k -= 1;
                    continue;
                }
                if s > z[k] {
                    k += 1;
                }
                v[k] = q;
                z[k] = if k == 0 { -NEVER } else { s };
                z[k + 1] = NEVER;
                break;
            }
        }
        let mut k = 0;
        for q in 0..len {
            while z[k + 1] < q as f32 {
                k += 1;
            }
            let d = q as f32 - v[k] as f32;
            f[from + q * step] = d * d + line[v[k]];
        }
    };
    for x in 0..w {
        sweep(&mut f, x, w, h);
    }
    for y in 0..h {
        sweep(&mut f, y * w, 1, w);
    }
    f.iter().map(|d| (r + 0.5 - d.sqrt()).clamp(0.0, 1.0)).collect()
}
