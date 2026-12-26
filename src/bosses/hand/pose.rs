//! Where every piece of THE HAND is, in metres from the middle of the world: from its fight, the ground and
//! nothing else. So it stands in the same place on every machine, whoever draws a bead on a fingertip hits
//! the fingertip he sees, and no part of it can run late.
//!
//! It is as big as its fight needs it. On its fingertips it is forty metres long (a glove); between finger
//! and thumb, and in the fist, it is what holds the world. It is only ever changed where nobody can see it.

use super::*;
use crate::horde::toys::hand::{self as glove, FINGERS};
use std::f32::consts::{PI, TAU};

/// All of it.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// The middle of its palm; where its fingers go from there; what its back looks at.
    pub at: Vec3,
    pub ahead: Vec3,
    pub back: Vec3,
    /// How big it is, how thick its fingers are, and how far it has bent its wrist back.
    pub size: f32,
    pub thick: f32,
    pub bend: f32,
    /// Every finger, his thumb first: where it begins, its two joints, and its end.
    pub fingers: [[Vec3; 4]; 5],
}

/// So many vectors it is, for whoever eases one pose into the next (`rig`).
pub const SLOTS: usize = 24;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn ease(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// 0 before `a`, 1 after `b`.
pub fn span(t: f32, a: f32, b: f32) -> f32 {
    ease((t - a) / (b - a))
}

/// The way his thumb points when nothing asks for it, and the axis it shuts about.
fn thumb() -> (Vec3, Vec3) {
    let rest = v(-0.74, -0.10, -0.66).normalize();
    let shuts = v(0.55, -0.80, -0.20).reject_from_normalized(rest).normalize();
    (rest, shuts.cross(rest))
}

impl Pose {
    pub fn new(at: Vec3, ahead: Vec3, back: Vec3, size: f32, thick: f32, bend: f32) -> Self {
        let ahead = ahead.normalize_or(Vec3::NEG_Z);
        let back = back.reject_from_normalized(ahead).try_normalize().unwrap_or_else(|| ahead.any_orthonormal_vector());
        Self { at, ahead, back, size, thick, bend, fingers: [[at; 4]; 5] }
    }

    /// Its own axes (fingers to -Z, its back up) in the world's.
    pub fn frame(&self) -> Quat {
        let ahead = self.ahead.normalize_or(Vec3::NEG_Z);
        let back = self.back.reject_from_normalized(ahead).try_normalize().unwrap_or_else(|| ahead.any_orthonormal_vector());
        Quat::from_mat3(&Mat3::from_cols(ahead.cross(back), back, -ahead))
    }

    pub fn root(&self, i: usize) -> Vec3 {
        self.at + self.frame() * (FINGERS[i].root * self.size)
    }

    /// Put the end of that finger there, its last length coming from over there (`over`, from its end), its
    /// knuckle toward `pole`. (Cloth gives: it never comes off the hand.)
    pub fn reach(&mut self, i: usize, tip: Vec3, over: Vec3, pole: Vec3) {
        let (root, long) = (self.root(i), FINGERS[i].long);
        let j2 = tip + over.normalize_or(Vec3::Y) * long[2] * self.size;
        let give = (j2.distance(root) / ((long[0] + long[1]) * self.size * 0.985)).max(1.0) * self.size;
        let (j1, _) = rig::bend(root, j2, (long[0] * give, long[1] * give), pole);
        self.fingers[i] = [root, j1, j2, tip];
    }

    /// Shut that finger so far, length by length (radians, each on top of the one before), and hold it so far
    /// to the side of its little finger.
    pub fn shut(&mut self, i: usize, curl: [f32; 3], aside: f32) {
        let q = self.frame();
        let (rest, hinge) = if i == 0 { thumb() } else { (Vec3::NEG_Z, Vec3::X) };
        let aside = Quat::from_rotation_y(-aside);
        let (mut p, mut a) = (self.root(i), 0.0);
        self.fingers[i][0] = p;
        for k in 0..3 {
            a += curl[k];
            p += q * (aside * (Quat::from_axis_angle(hinge, -a) * rest)) * FINGERS[i].long[k] * self.size;
            self.fingers[i][k + 1] = p;
        }
    }

    pub fn tip(&self, i: usize) -> Vec3 {
        self.fingers[i][3]
    }

    /// Somewhere between this one and `to`.
    pub fn mix(&self, to: &Pose, k: f32) -> Pose {
        let (a, b) = (self.pack(), to.pack());
        Pose::unpack(&std::array::from_fn(|i| a[i].lerp(b[i], k)))
    }

    /// All of it, moved.
    pub fn moved(mut self, by: Vec3) -> Pose {
        self.at += by;
        self.fingers.iter_mut().flatten().for_each(|p| *p += by);
        self
    }

    pub fn pack(&self) -> [Vec3; SLOTS] {
        std::array::from_fn(|i| match i {
            0 => self.at,
            1 => self.ahead,
            2 => self.back,
            3 => v(self.size, self.thick, self.bend),
            _ => self.fingers[(i - 4) / 4][(i - 4) % 4],
        })
    }

    pub fn unpack(s: &[Vec3; SLOTS]) -> Pose {
        let mut p = Pose { at: s[0], ahead: s[1], back: s[2], size: s[3].x, thick: s[3].y, bend: s[3].z, fingers: [[Vec3::ZERO; 4]; 5] };
        for (i, q) in s[4..].iter().enumerate() {
            p.fingers[i / 4][i % 4] = *q;
        }
        p
    }

    /// Where its pieces are (`horde::toys::hand`).
    pub fn pieces(&self) -> [Transform; glove::COUNT] {
        let q = self.frame();
        let mut out = [Transform::from_scale(Vec3::splat(self.size)); glove::COUNT];
        out[glove::PALM] = Transform { translation: self.at, rotation: q, scale: Vec3::splat(self.size) };
        out[glove::CUFF] = Transform { translation: self.at + q * (glove::WRIST * self.size), rotation: q * Quat::from_rotation_x(-self.bend), scale: Vec3::splat(self.size) };
        for (i, f) in self.fingers.iter().enumerate() {
            let hinge = q * if i == 0 { thumb().1 } else { Vec3::X };
            for k in 0..3 {
                let along = (f[k + 1] - f[k]).normalize_or(self.ahead);
                let side = hinge.reject_from_normalized(along).try_normalize().unwrap_or_else(|| along.any_orthonormal_vector());
                // (its joints stay round, however far it is drawn out: a length is stretched, not blown up)
                let long = f[k + 1].distance(f[k]) / FINGERS[i].long[k];
                out[glove::BONE + i * 3 + k] = Transform {
                    translation: f[k],
                    rotation: Quat::from_mat3(&Mat3::from_cols(side, side.cross(along), -along)),
                    scale: v(self.thick, self.thick, long),
                };
                if k > 0 {
                    out[glove::KNUCKLE + i * 2 + k - 1] = Transform { scale: Vec3::splat(self.thick), ..out[glove::BONE + i * 3 + k] };
                }
            }
        }
        out
    }
}

/// How far the ground is from the middle of the world, over there.
pub type Floor<'a> = &'a dyn Fn(Vec3) -> f32;

/// So many metres to the right of `dir` and so many ahead of it, as one goes there.
pub fn beside(dir: Vec3, way: Vec3, (right, ahead): (f32, f32), radius: f32) -> Vec3 {
    let to = way.cross(dir) * right + way * ahead;
    to.try_normalize().map_or(dir, |h| sphere::offset_dir(dir, h, Vec2::new(right, ahead).length(), radius))
}

// ─── on its fingertips ──────────────────────────────────────────────────────

/// Where each of them stands, right of and ahead of the middle of it; when in the round of its steps each
/// goes; how many metres a round is, and for how much of it a fingertip stays down.
pub const STANDS: [(f32, f32); 5] = [(-9.4, -0.6), (-5.6, 9.3), (-1.7, 10.6), (2.5, 10.1), (7.2, 7.4)];
const GOES: [f32; 5] = [0.40, 0.0, 0.50, 0.25, 0.75];
pub const ROUND: f32 = 7.2;
const DOWN: f32 = 0.62;
/// How high it carries its palm, and how far down it looks.
const HIGH: f32 = 9.3;
const NOSE: f32 = 0.22;

/// How far over the ground that fingertip is, and how far ahead of where it stands.
pub fn stride(i: usize, walked: f32) -> (f32, f32) {
    let (c, half) = ((walked / ROUND + GOES[i]).rem_euclid(1.0), DOWN * ROUND * 0.5);
    if c < DOWN {
        (0.0, half * (1.0 - 2.0 * c / DOWN))
    } else {
        let u = (c - DOWN) / (1.0 - DOWN);
        (2.6 * (PI * u).sin(), half * (2.0 * ease(u) - 1.0))
    }
}

/// It stands over `dir` and looks along `way`, and has walked so far. `lively`: 1 while it goes. `duck`:
/// metres its palm is lower than it holds it.
pub fn crawl(dir: Vec3, way: Vec3, walked: f32, lively: f32, duck: f32, now: f32, radius: f32, floor: Floor) -> Pose {
    let g = walked / ROUND * TAU;
    let high = HIGH + lively * 0.30 * (2.0 * g).sin() + 0.14 * (now * 1.1).sin() - duck;
    let nose = NOSE + 0.02 * (now * 0.8).sin() + lively * 0.03 * (2.0 * g + 1.0).sin() + duck * 0.03;
    let (s, c) = nose.sin_cos();
    // (its sleeve hangs behind it like a tail, and wags)
    let mut p = Pose::new(dir * (floor(dir) + high), way * c - dir * s, dir * c + way * s, 1.0, 1.0, 0.55 + 0.06 * (now * 0.9).sin() + lively * 0.05 * g.sin());
    for i in 0..5 {
        let (up, on) = stride(i, walked);
        let d = beside(dir, way, (STANDS[i].0, STANDS[i].1 + on), radius);
        stand(&mut p, i, d, up * lively, dir, way, floor);
    }
    p
}

/// That fingertip on (or so far over) the ground there.
pub fn stand(p: &mut Pose, i: usize, d: Vec3, up: f32, dir: Vec3, way: Vec3, floor: Floor) {
    let tip = d * (floor(d) + up - 0.12);
    let over = d + (p.root(i) - tip).normalize_or(d) * 0.35;
    let pole = if i == 0 { dir - way.cross(dir) * 0.5 } else { dir + way * 0.25 };
    p.reach(i, tip, over, pole);
}

// ─── between finger and thumb ───────────────────────────────────────────────

/// How big it is there, and how thick.
const GRIPS: (f32, f32) = (4.4, 3.0);

/// It holds the world by the two ends of `axis`, its finger on that one and its thumb on the other, and its
/// palm lies out beyond the horizon, on the side of `to` (square to the axis). `press`: metres further in.
pub fn grip(axis: Vec3, to: Vec3, press: f32, radius: f32, now: f32) -> Pose {
    let (size, thick) = GRIPS;
    let to = to.reject_from_normalized(axis).try_normalize().unwrap_or_else(|| axis.any_orthonormal_vector());
    // Where the middle of the world is, in its own axes: under the ball of its first finger. (Worked out on
    // paper: with a tilt of an eighth of a turn both of them reach.)
    let world = v(-4.8, -6.4, -9.6);
    let s = std::f32::consts::FRAC_1_SQRT_2;
    let (right, back, ahead) = (axis.cross(to), (to + axis) * s, (axis - to) * s);
    let own = |p: Vec3| right * p.x + back * p.y - ahead * p.z;
    let mut p = Pose::new(-own(world) * size, ahead, back, size, thick, 0.20 + 0.02 * (now * 0.7).sin());
    let deep = radius - 0.5 - press;
    p.reach(1, axis * deep, own(v(0.0, 0.90, -0.436)), back + to * 0.02 * press);
    p.reach(0, -axis * deep, own(v(0.0, 0.05, 0.95)), -back - right * 0.3);
    // (the others are held off it, as one does with something small)
    let idle = 0.05 * (now * 0.6).sin();
    p.shut(2, [0.35 + idle, 0.75, 0.5], 0.02);
    p.shut(3, [0.55 + idle, 0.85, 0.6], 0.05);
    p.shut(4, [0.75 + idle, 0.90, 0.6], 0.10);
    p
}

// ─── the fist ───────────────────────────────────────────────────────────────

const HOLDS: (f32, f32) = (5.2, 2.75);
/// Where a fingertip comes down, metres north of the middle of the sky it shuts out.
pub const NORTH: f32 = 14.4;

/// How far to the side of that its fingertips stand, `k` of the way to shut.
pub fn abreast(i: usize, k: f32) -> f32 {
    if i == 0 { -15.0 + 2.0 * k } else { (i as f32 - 2.5) * (11.4 - 2.7 * k) }
}

/// The world is in it. `up` is the middle of what sky there is, `north` where its fingers come down, and it
/// is `k` of the way to shut. Of the fingers that have had enough (`open`, 0 to 1) nothing is over it.
pub fn fist(up: Vec3, north: Vec3, k: f32, open: [f32; 5], radius: f32, now: f32) -> Pose {
    let (size, thick) = HOLDS;
    let north = north.reject_from_normalized(up).try_normalize().unwrap_or_else(|| up.any_orthonormal_vector());
    let east = north.cross(up);
    let at = |n: f32, e: f32, h: f32| north * n + east * e + up * h;
    let (s, c) = 0.20f32.sin_cos();
    let mut p = Pose::new(Vec3::ZERO, at(s, 0.0, c), at(-c, 0.0, s), size, thick, 0.0);
    // its knuckles come up over the southern horizon
    let mid = (p.root(1) + p.root(4)) * 0.5;
    p.at = at(-31.0, 0.0, 9.0) - mid;
    for i in 1..5 {
        let (a, d) = (i as f32 - 2.5, [0.0, 0.0, 1.0, 0.6, -0.8][i]);
        let breath = 0.25 * (now * 0.9 + a).sin();
        let on = beside(up, north, (abreast(i, k), NORTH + d), radius);
        let shut = [p.root(i), at(-21.0 + d, a * (14.5 - 3.0 * k), 43.0 + d + breath), at(16.0 + d, a * (13.4 - 3.4 * k), 38.0 + d + breath), on * (radius - 0.3)];
        // (it stands up over the south, and there is sky where it was)
        let away = [p.root(i), at(-41.0, a * 17.0, 30.0), at(-48.0, a * 20.0, 50.0), at(-43.0, a * 22.0, 67.0)];
        let o = ease(open[i]);
        p.fingers[i] = std::array::from_fn(|j| shut[j].lerp(away[j], o));
    }
    let on = beside(up, north, (abreast(0, k), -1.5), radius);
    let shut = [p.root(0), at(-16.0, -45.0, 12.0), at(-4.0, -36.0, 35.0), on * (radius - 0.3)];
    let away = [p.root(0), at(-24.0, -58.0, -4.0), at(-26.0, -74.0, 14.0), at(-24.0, -84.0, 30.0)];
    p.fingers[0] = std::array::from_fn(|j| shut[j].lerp(away[j], ease(open[0])));
    p
}

/// Its finger `i` is off the ground where it stood, and `high` over `spot` instead (`k` of the way there).
pub fn point(p: &mut Pose, i: usize, spot: Vec3, high: f32, k: f32, up: Vec3, floor: Floor) {
    let tip = spot * (floor(spot) + high - 0.3);
    let was = p.fingers[i];
    let lean = (was[1] - tip).reject_from_normalized(spot).normalize_or_zero();
    let knee = tip + (spot + lean * 0.30).normalize() * 23.0;
    let to = [was[0], was[1] + up * (0.35 * high), knee, tip];
    p.fingers[i] = std::array::from_fn(|j| was[j].lerp(to[j], k));
}

// ─── and then ───────────────────────────────────────────────────────────────

/// The world lies on its open palm. `low`: metres it has sunk away from under it.
pub fn palm(up: Vec3, north: Vec3, low: f32, looks: Vec3, radius: f32) -> Pose {
    let north = north.reject_from_normalized(up).try_normalize().unwrap_or_else(|| up.any_orthonormal_vector());
    let (size, thick) = (4.3, 3.0);
    // (it is looking: a hair's breadth toward wherever he goes)
    let lean = Quat::from_scaled_axis(up.cross(looks) * 0.05);
    let mut p = Pose::new(north * -6.0 - north.cross(up) - up * (radius + 2.2 * size + low), lean * north, lean * -up, size, thick, -0.25);
    p.shut(1, [0.80, 0.38, 0.22], -0.34);
    p.shut(2, [0.87, 0.38, 0.20], -0.08);
    p.shut(3, [0.85, 0.38, 0.22], 0.18);
    p.shut(4, [0.87, 0.40, 0.30], 0.50);
    p.shut(0, [0.42, 0.42, 0.30], 0.0);
    p
}

/// Upright, its palm to whoever stands at `up` and looks along `way`, its wrist `far` metres ahead of him and
/// `high` over the ground under him (or under it). `wag`: how far over it leans (radians, to his right).
/// `tips`: how far over on its back.
pub fn upright(up: Vec3, way: Vec3, far: f32, high: f32, wag: f32, tips: f32, size: f32, radius: f32) -> Pose {
    let right = way.cross(up);
    let wrist = up * (radius + high) + way * far;
    let over = Quat::from_axis_angle(right, -tips);
    let (s, c) = wag.sin_cos();
    let mut p = Pose::new(Vec3::ZERO, over * (up * c + right * s), over * way, size, size, 0.0);
    p.at = wrist - p.frame() * (glove::WRIST * size);
    p.bend = 0.0;
    // (its fingers are late: that is what makes it a wave and not a sign)
    p.shut(1, [-0.02, 0.08, 0.05], -0.12);
    p.shut(2, [-0.02, 0.06, 0.04], -0.02);
    p.shut(3, [0.00, 0.08, 0.05], 0.09);
    p.shut(4, [0.02, 0.10, 0.08], 0.24);
    p.shut(0, [-0.30, -0.05, -0.05], 0.0);
    p
}
