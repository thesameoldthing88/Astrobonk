//! Bodies that are put together every frame. `horde::figures` has the pieces, each stiff and about
//! its own joint; here is where every one of them is, worked out from the fight and nothing else,
//! so a joiner's machine puts the same body in the same place.
//!
//! * A pose is a function of the fight's clock ([`stance`]): a list of vectors, in metres, in the
//!   body's own space (the ground under it at nought, what it faces at -Z). There is no animation
//!   anywhere that could run late: a boot is flat on the ground on the frame its warning is over.
//! * Where one step ends and the next begins in another place, what was left of the difference is
//!   let go of over a third of a second ([`Blend`]). Nothing snaps, and nothing lags.
//! * [`solve`] hangs the pieces on it: two bones from the hip to the ankle, from the shoulder to the
//!   wrist, and for the tube man a line that his cloth is bent along ([`Line`]).
//! * The gallery hangs whole fights in a row (`horde-fight:NAME`, [`moments`]).

mod balloon;
mod glove;
mod jack;

use super::*;
use crate::horde::figures::{china, digger, hollow, kiosk, nylon};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowReceiver;
use bevy::mesh::{MeshTag, VertexAttributeValues::Float32x3};
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

/// A piece this frame. `own` is what it has to say for itself (`horde::figures`), `beat` a phase of
/// its own where everybody else's is how far they have walked.
#[derive(Clone, Copy, Debug)]
pub struct Xf {
    pub at: Transform,
    pub own: f32,
    pub beat: Option<f32>,
}

impl Xf {
    fn new(at: Transform) -> Self {
        Self { at, own: 0.0, beat: None }
    }

    fn says(self, own: f32) -> Self {
        Self { own, ..self }
    }
}

/// All of it.
#[derive(Default)]
pub struct Figure {
    pub pieces: Vec<Xf>,
    pub cloth: Option<Cloth>,
}

/// What a pose is drawn from besides the fight.
pub struct Look<'a> {
    /// Seconds, for whatever never holds still.
    pub now: f32,
    /// How much of it is left.
    pub hp: f32,
    /// It was hit just now, 1 to 0.
    pub flinch: f32,
    /// How far it has walked, in turns of the gait.
    pub gait: f32,
    /// The nearest man, and where the fight is aimed: from where it stands.
    pub man: Vec3,
    pub aim: Vec3,
    /// Where the ground is, under a place beside it.
    pub floor: &'a dyn Fn(Vec3) -> Vec3,
    /// How far something that turns has turned (`Rig::spin`).
    pub spin: f32,
    /// How far under its feet the middle of the world is.
    pub radius: f32,
}

pub fn has(kind: BossKind) -> bool {
    use BossKind::*;
    matches!(kind, HollowCosmonaut | WelcomeCommittee | Prospector9 | PartyLine | Ballerina | TheJack | BalloonDog | TheHand)
}

const N: usize = 28;
/// A pose, in as many vectors as its kind has names for.
type Stance = [Vec3; N];

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn ease(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// 0 before `a`, 1 after `b`.
fn span(t: f32, a: f32, b: f32) -> f32 {
    ease((t - a) / (b - a))
}

/// A knock at `t` = 0, dying away.
fn knock(t: f32, rate: f32) -> f32 {
    if t < 0.0 { 0.0 } else { (-rate * t).exp() }
}

/// (Forward, round to its left, over to its right), in radians.
fn tilt(a: Vec3) -> Quat {
    Quat::from_rotation_y(a.y) * Quat::from_rotation_x(-a.x) * Quat::from_rotation_z(-a.z)
}

fn at(p: Vec3, q: Quat) -> Transform {
    Transform::from_translation(p).with_rotation(q)
}

/// Two bones from `a` toward `c`, and which way the joint between them goes: where that is, and
/// where the second one ends.
pub(super) fn bend(a: Vec3, c: Vec3, (l0, l1): (f32, f32), pole: Vec3) -> (Vec3, Vec3) {
    let far = (c - a).length().clamp((l0 - l1).abs() + 0.02, (l0 + l1) * 0.999);
    let dir = (c - a).normalize_or(Vec3::NEG_Y);
    let along = (l0 * l0 - l1 * l1 + far * far) / (2.0 * far);
    let out = (l0 * l0 - along * along).max(0.0).sqrt();
    let side = pole.reject_from_normalized(dir).try_normalize().unwrap_or_else(|| dir.any_orthonormal_vector());
    (a + dir * along + side * out, a + dir * far)
}

/// A bone that hangs along -Y of whoever has `base` for a frame, laid from `a` to `b`.
fn bone(base: Quat, a: Vec3, b: Vec3) -> Transform {
    at(a, Quat::from_rotation_arc(base * Vec3::NEG_Y, (b - a).normalize_or(base * Vec3::NEG_Y)) * base)
}

/// A stance that began somewhere else, and is on its way.
#[derive(Default)]
struct Blend {
    met: Option<(u8, u8, u8, u8)>,
    last: Stance,
    off: Stance,
    t: f32,
}

impl Blend {
    fn settle(&mut self, now: Stance, stamp: (u8, u8, u8, u8), secs: f32, dt: f32) -> Stance {
        if self.met != Some(stamp) {
            self.off = if self.met.is_some() { std::array::from_fn(|i| self.last[i] - now[i]) } else { Stance::default() };
            (self.met, self.t) = (Some(stamp), 0.0);
        }
        self.t += dt;
        let k = 1.0 - ease(self.t / secs);
        self.last = std::array::from_fn(|i| now[i] + self.off[i] * k);
        self.last
    }
}

// ─── the Hollow Cosmonaut ───────────────────────────────────────────────────

mod suit {
    use super::*;
    use crate::bosses::cosmonaut::{self as walk, advance, foot, round_to, since_answered, BEAT, CLOSES, HIP, LIFTS, LOOKS, RIPS, SKY, STRIDE};
    use hollow::*;

    // what his vectors are
    const HIPS_AT: usize = 0;
    const HIPS_TILT: usize = 1;
    const CHEST_TILT: usize = 2;
    const HEAD_TILT: usize = 3;
    /// (Across, how far off the ground, along.)
    const FOOT: [usize; 2] = [4, 5];
    /// The toe, down (+) or up, of his left and his right.
    const SOLES: usize = 6;
    /// His wrists, from his chest.
    const HAND: [usize; 2] = [7, 8];
    /// How far his fingers are shut, how full his chest is, how bright his heart.
    const REST: usize = 9;
    /// His lamp, and how far his elbows are out.
    const MORE: usize = 10;

    /// How high his hips are when he stands.
    const STANDS: f32 = 3.58;
    /// He never holds his head up. He has been looking at where he puts his feet for sixty years.
    const BOWED: f32 = 0.42;

    /// Standing about.
    fn still(l: &Look) -> Stance {
        let mut s = Stance::default();
        let breath = (l.now * 0.9).sin();
        s[HIPS_AT] = v(0.0, STANDS - 0.02 * breath, 0.0);
        s[CHEST_TILT] = v(0.13 + 0.012 * breath, 0.0, 0.0);
        s[HEAD_TILT] = v(BOWED, 0.0, 0.0);
        s[FOOT[0]] = v(-1.02, 0.0, -0.16);
        s[FOOT[1]] = v(1.02, 0.0, 0.16);
        s[HAND[0]] = v(-1.66, -1.02, -0.16);
        s[HAND[1]] = v(1.66, -1.02, -0.16);
        s[REST] = v(0.25, 1.0, 0.0);
        s
    }

    /// One of his steps: `u` through it, `go` metres of it, `s` the side whose boot is in the air.
    fn walks(l: &Look, u: f32, t: f32, go: f32, s: f32) -> Stance {
        let mut p = still(l);
        let half = STRIDE * 0.5;
        let (air, down) = if s > 0.0 { (1, 0) } else { (0, 1) };
        // on the ground: it goes back under him, and its heel comes up
        p[FOOT[down]] = v(-s * HIP, 0.0, half - go + u * go);
        // in the air: from half a step behind him (or from beside him), over, and flat down on
        // exactly the ground that was painted
        let from = half - go;
        let over = from + (go + half - from) * ease(u / 0.86);
        let w = u.powf(1.45);
        let high = 1.55 * (go / STRIDE).sqrt() * (1.0 - (2.0 * w - 1.0).powi(2));
        p[FOOT[air]] = v(s * HIP, high, u * go - over);
        let (heel, pushed) = (0.52 * span(u, 0.58, 1.0), if go < STRIDE { 0.0 } else { 0.52 });
        let toe = pushed * (1.0 - span(u, 0.10, 0.45)) - 0.42 * span(u, 0.34, 0.72) * (1.0 - span(u, 0.86, 1.0));
        p[SOLES] = if s > 0.0 { v(heel, toe, 0.0) } else { v(toe, heel, 0.0) };
        // he vaults over the leg he stands on, and comes down on the other one with all he weighs
        let arch = (u * PI).sin();
        let jolt = ((t / 0.42).clamp(0.0, 1.0) * PI).sin();
        p[HIPS_AT] = v(-s * 0.26 * arch, 3.08 + 0.40 * arch - 0.20 * jolt, 0.0);
        let round = s * 0.17 * (2.0 * ease(u) - 1.0);
        p[HIPS_TILT] = v(0.04, round, s * 0.05 * arch);
        p[CHEST_TILT] = v(0.17 + 0.05 * jolt, -1.7 * round, -s * 0.05 * arch);
        p[HEAD_TILT] = v(BOWED + 0.07 * (((t - 0.10) / 0.45).clamp(0.0, 1.0) * PI).sin(), 0.5 * round, 0.0);
        // his arms are late, and heavy
        let swing = (PI * (u - 0.14)).cos();
        for (i, side) in [(0, -1.0f32), (1, 1.0)] {
            let z = side * s * swing;
            p[HAND[i]] = v(1.70 * side, -0.98 + 0.10 * z.abs(), -0.12 - 0.78 * z);
        }
        p
    }

    /// Beats of the bar he is in, for the picture and the pose alike.
    fn bar(f: &Fight) -> f32 {
        match f.step {
            Step::Warn => f.t / BEAT,
            Step::Strike if f.does(HollowCosmonaut) == Does::Fall => 3.0 + f.t / BEAT,
            _ => f.t / BEAT % 4.0,
        }
    }
    use BossKind::HollowCosmonaut;

    /// Down on the ground, his arms on his knees.
    fn sits(l: &Look) -> Stance {
        let mut s = still(l);
        let breath = (l.now * 0.7).sin();
        s[HIPS_AT] = v(0.0, 0.80, 1.05);
        s[HIPS_TILT] = v(-0.16, 0.0, 0.0);
        s[CHEST_TILT] = v(0.52 + 0.010 * breath, 0.0, 0.0);
        // (and his head goes round after whoever comes near him, as far as it does)
        let round = (-l.man.x).atan2(-l.man.z);
        let near = (1.0 - span(round.abs(), 1.9, 2.8)) * (1.0 - span(l.man.xz().length(), 14.0, 24.0));
        s[HEAD_TILT] = v(0.40, round.clamp(-0.8, 0.8) * near, 0.0);
        s[FOOT[0]] = v(-0.96, 0.0, -1.42);
        s[FOOT[1]] = v(0.92, 0.0, -1.66);
        s[HAND[0]] = v(-0.62, -0.10, -1.62);
        s[HAND[1]] = v(0.66, -0.16, -1.74);
        s[REST] = v(0.35, 1.0, 0.0);
        s
    }

    /// Up there: nothing holds him, his arms are out.
    fn flies(l: &Look, open: f32) -> Stance {
        let mut s = still(l);
        let drift = (l.now * 0.55).sin();
        s[HIPS_AT] = v(0.0, 3.7, 0.2);
        s[HIPS_TILT] = v(-0.14 + 0.03 * drift, 0.0, 0.03 * drift);
        s[CHEST_TILT] = v(-0.20, 0.0, 0.0);
        s[HEAD_TILT] = v(-0.62, 0.0, 0.0);
        s[FOOT[0]] = v(-0.74, 0.34, 0.50);
        s[FOOT[1]] = v(0.78, 0.86, 1.10);
        s[SOLES] = v(0.75, 0.95, 0.0);
        for (i, side) in [(0, -1.0f32), (1, 1.0)] {
            s[HAND[i]] = v(1.70, -0.96, -0.2).lerp(v(3.86, 1.92 + 0.08 * drift, -0.22), open) * v(side, 1.0, 1.0);
        }
        s[REST] = v(0.05, 1.0, 0.0);
        s
    }

    fn mix(a: Stance, b: Stance, k: f32) -> Stance {
        std::array::from_fn(|i| a[i].lerp(b[i], k))
    }

    pub fn stance(f: &Fight, l: &Look) -> Stance {
        let (t, u) = (f.t, f.through(HollowCosmonaut));
        let does = f.does(HollowCosmonaut);
        let mut s = still(l);
        match (f.phase, f.step, does) {
            (_, Step::Warn, Does::Walk) => return walks(l, u, t, advance(f), foot(f)),
            (0, Step::Enter, _) => {}
            // the last half of a step, and then: he puts his hand to where his ear would be
            (_, Step::Strike, Does::Listen) => {
                if f.phase == 0 && t < CLOSES {
                    let k = t / CLOSES;
                    s = closes(l, k, t, -foot(f));
                }
                let k = span(t, 0.75, 1.55) * (1.0 - span(t, 2.35, 2.95));
                s[HAND[1]] = s[HAND[1]].lerp(v(1.62, 2.30, -0.42), k);
                s[REST].x += 0.25 * k;
                s[MORE].y = k;
                s[HEAD_TILT] = v(BOWED - 0.34 * k + 0.12 * span(t, 2.4, 3.0), -0.10 * k, 0.17 * k);
                s[CHEST_TILT] += v(-0.10 * k, 0.05 * k, 0.05 * k);
            }
            (_, _, Does::Call) => {
                if f.phase == 0 && f.step == Step::Warn && t < CLOSES {
                    s = closes(l, t / CLOSES, t, -foot(f));
                }
                let (back, on, sent) = match f.step {
                    Step::Warn => (span(t, 0.30, 1.05), span(t, 0.10, 0.70), 0.0),
                    Step::Strike => (0.0, 1.0 - span(t, 0.8, 1.6), knock(t, 3.2)),
                    _ => (0.0, 0.0, 0.0),
                };
                s[HAND[1]] = s[HAND[1]].lerp(v(0.36, 0.86, -1.52 + 0.10 * sent), on);
                s[MORE].y = 0.6 * on;
                s[HIPS_AT] += v(0.0, -0.10 * back - 0.55 * sent, 0.10 * back);
                s[CHEST_TILT].x += -0.36 * back + 0.42 * sent;
                s[HEAD_TILT].x += -0.52 * back - 0.10 * sent;
                s[HAND[0]] += v(-0.5, 0.35, 0.3) * back + v(-0.7, 0.5, -0.2) * sent;
                s[REST].y += 0.03 * back;
            }
            // he takes hold of the air, and tears it down
            (1, Step::Enter, _) => {
                let up = span(t, 0.25, 1.15);
                let down = ((t - RIPS.0) / (RIPS.1 - RIPS.0)).clamp(0.0, 1.0);
                let down = down * down;
                let after = span(t, 2.15, 3.0);
                let hand = v(1.66, -1.02, -0.16).lerp(v(0.62, 3.70, -1.55), up).lerp(v(0.30, -0.30, -2.20), down);
                s[HAND[1]] = hand.lerp(asks(1.0), after);
                s[HAND[0]] = s[HAND[0]].lerp(v(-2.2, -0.10, 0.5), up * (1.0 - down)).lerp(asks(-1.0), after);
                s[REST].x = up * (1.0 - after);
                s[HIPS_AT] += v(0.0, 0.10 * up - 0.52 * down * (1.0 - after), -0.35 * up);
                s[CHEST_TILT] = v(0.10 - 0.34 * up * (1.0 - down) + 0.40 * down * (1.0 - after), -0.18 * up * (1.0 - down) + 0.16 * down * (1.0 - after), 0.0);
                s[HEAD_TILT] = v(BOWED - 0.75 * up * (1.0 - down) - 0.30 * after, 0.0, 0.0);
            }
            // "Is there somebody?"
            (1, _, _) => {
                let look = (t * 0.62).sin();
                s[HAND[0]] = asks(-1.0) + v(0.0, 0.08 * (l.now * 1.1).sin(), 0.0);
                s[HAND[1]] = asks(1.0) + v(0.0, 0.08 * (l.now * 1.1 + 1.0).sin(), 0.0);
                s[HEAD_TILT] = v(0.16 + 0.30 * span(look.abs(), 0.86, 1.0), 0.34 * look, 0.10 * (t * 0.37).sin());
                s[CHEST_TILT] = v(0.20, 0.10 * look, 0.0);
                s[HIPS_AT].z = -0.25;
            }
            // it has begun to beat
            (2, Step::Enter, _) => {
                let k = span(t, 0.2, 1.2);
                let beat = knock((t - 1.6) % BEAT, 7.0) * span(t, 1.5, 1.6);
                s[HAND[1]] = s[HAND[1]].lerp(v(-0.40, 1.15, -1.34), k);
                s[MORE].y = 0.5 * k;
                s[CHEST_TILT] = v(0.13 + 0.22 * k - 0.05 * beat, 0.0, 0.0);
                s[HEAD_TILT] = v(BOWED + 0.25 * k, 0.0, 0.0);
                s[REST] = v(0.2, 1.0 + 0.05 * beat, beat);
            }
            // three times he fills up, wider every time; and on the fourth he closes his arms
            (2, _, Does::Fall) => {
                let b = bar(f);
                let (i, x) = (b.floor(), b.fract());
                let beat = knock(x * BEAT, 6.0);
                let wide = [0.20, 0.52, 0.86, 1.0];
                let was = if i < 0.5 { 0.05 } else { wide[(i as usize - 1).min(3)] };
                let open = was + (wide[(i as usize).min(3)] - was) * ease(x / 0.45);
                let shut = if i >= 3.0 { ease((x - 0.10) / 0.80) } else { 0.0 };
                for (h, side) in [(0, -1.0f32), (1, 1.0)] {
                    let a = 0.30 + 1.42 * open;
                    let out = SHOULDER * v(side, 1.0, 1.0) + v(side * a.sin(), -a.cos(), -0.22 - 0.10 * open).normalize() * 2.70;
                    s[HAND[h]] = out.lerp(v(0.42 * side, 0.30, -2.05), shut);
                }
                s[MORE].y = shut;
                s[HIPS_AT] = v(0.0, STANDS + 0.05 * open - 0.95 * shut, 0.10 * open - 0.10 * shut);
                s[FOOT[0]] = v(-1.30, 0.0, -0.10);
                s[FOOT[1]] = v(1.30, 0.0, 0.18);
                s[CHEST_TILT] = v(0.10 - 0.26 * open - 0.06 * beat + 0.62 * shut, 0.0, 0.0);
                s[HEAD_TILT] = v(BOWED - 0.30 * open + 0.42 * shut, 0.0, 0.0);
                s[REST] = v(0.05 + 0.55 * shut, 1.0 + 0.045 * beat + 0.03 * open * (1.0 - shut), (0.25 + 0.75 * beat).max(shut));
            }
            // nothing left. He sways, and his arms come down. Then he sees that there is somebody,
            // and turns round to him: his head first, and one boot after the other
            (3, Step::Enter, _) => {
                let k = span(t, 0.1, 1.2);
                s[HIPS_AT] += v(0.16 * (t * 1.9).sin(), -0.22 * k, 0.0);
                s[HIPS_TILT] = v(0.05 * k, 0.0, 0.05 * (t * 1.9).sin());
                s[CHEST_TILT] = v(0.13 + 0.20 * k, 0.0, -0.04 * (t * 1.9).sin());
                let still_to_go = f.extra - round_to(f, t);
                let looks = span(t, 0.35, 0.95) * still_to_go.clamp(-0.85, 0.85);
                s[HEAD_TILT] = v(BOWED + 0.24 * k - 0.22 * span(t, 0.35, 0.95) * f.extra.abs().min(1.0), looks, 0.0);
                s[CHEST_TILT].y = 0.35 * looks;
                rounds(f, t, &mut s);
            }
            (3, Step::Warn, Does::Kneel) => {
                // his hand goes behind him for the ground, and his hips come down to it
                let low = still(l);
                let mut stoops = low;
                stoops[HIPS_AT] = v(0.0, 2.35, 0.75);
                stoops[HIPS_TILT] = v(0.10, 0.0, 0.10);
                stoops[CHEST_TILT] = v(0.62, -0.16, 0.10);
                stoops[HEAD_TILT] = v(0.40, 0.0, 0.0);
                stoops[HAND[1]] = v(1.70, -1.00, 0.95);
                stoops[HAND[0]] = v(-1.30, -0.72, -1.15);
                let mut lands = sits(l);
                lands[HIPS_AT].y = 0.86;
                lands[HAND[1]] = v(1.75, -0.62, 1.05);
                lands[CHEST_TILT] = v(0.30, -0.10, 0.06);
                // (his feet are there already: he sits down behind them)
                for p in [&mut stoops, &mut lands] {
                    for i in FOOT {
                        p[i] = sits(l)[i].lerp(low[i], 0.0);
                    }
                }
                let feet = span(t, 0.0, 1.1);
                s = low;
                for i in FOOT {
                    s[i] = low[i].lerp(sits(l)[i], feet);
                }
                s[FOOT[0]].y = 0.25 * (span(t, 0.0, 0.55) * PI).sin();
                s[FOOT[1]].y = 0.25 * (span(t, 0.5, 1.1) * PI).sin();
                let keep = (s[FOOT[0]], s[FOOT[1]]);
                s = mix(mix(s, stoops, span(t, 0.5, 1.9)), lands, span(t, 1.7, 2.9));
                // (the ground takes him, and there is a little of him that goes on down)
                s[HIPS_AT].y -= 0.10 * (span(t, 2.75, 3.2) * PI).sin();
                s = mix(s, sits(l), span(t, 3.2, 4.4));
                if t < 1.1 {
                    (s[FOOT[0]], s[FOOT[1]]) = keep;
                }
            }
            (3, _, Does::Wait) => s = sits(l),
            (3, _, Does::Leave) => {
                let t = since_answered(f).unwrap_or(0.0);
                let up = span(t, LIFTS - 0.5, LIFTS + 3.6);
                s = mix(sits(l), flies(l, span(t, LIFTS + 1.4, LIFTS + 5.0)), up);
                // The way he looks up: at whoever it was, first. Then at where it came from.
                let him = span(t, LOOKS, LOOKS + 1.5) * (1.0 - span(t, SKY, SKY + 1.8));
                let sky = span(t, SKY, SKY + 1.8) * (1.0 - up);
                let to = l.man - v(0.0, 3.9, -0.4);
                let (down, round) = ((-to.y).atan2(to.xz().length()), (-to.x).atan2(-to.z));
                s[HEAD_TILT] = s[HEAD_TILT].lerp(v((down - 0.36).clamp(-0.3, 0.5), round.clamp(-0.9, 0.9), 0.06), him).lerp(v(-0.92, 0.0, 0.0), sky);
                s[CHEST_TILT] = s[CHEST_TILT].lerp(v(0.42, 0.0, 0.0), him).lerp(v(0.16, 0.0, 0.0), sky);
                s[MORE].x = burns(t);
            }
            _ => {}
        }
        if l.flinch > 0.0 && f.phase < 3 {
            s[CHEST_TILT].x -= 0.05 * l.flinch;
        }
        s
    }

    /// He turns round on the spot. Whichever boot is on the ground stays where he put it, and he goes
    /// round over it; the other one is on its way to where he will be.
    fn rounds(f: &Fight, t: f32, s: &mut Stance) {
        const EVERY: f32 = 0.86;
        for (i, first) in FOOT.into_iter().zip(if f.extra > 0.0 { [0.62, 1.05] } else { [1.05, 0.62] }) {
            let u = (t - first) / EVERY;
            let (n, x) = (u.floor(), u - u.floor());
            let put = |n: f32| round_to(f, first + (n + 0.75) * EVERY);
            let (was, is) = (put(n - 1.0), put(n));
            let there = was + (is - was) * ease(x / 0.5) - round_to(f, t);
            let lift = ((is - was).abs() * 1.6).min(1.0) * ((x / 0.5).min(1.0) * PI).sin();
            s[i] = Quat::from_rotation_y(there) * s[i] + Vec3::Y * 0.42 * lift;
            s[HIPS_AT].x -= 0.12 * lift * if i == FOOT[0] { -1.0 } else { 1.0 };
        }
    }

    /// Palms up, as you ask a child.
    fn asks(side: f32) -> Vec3 {
        v(1.25 * side, 0.02, -1.72)
    }

    /// The half of a step that brings his feet together.
    fn closes(l: &Look, u: f32, t: f32, s: f32) -> Stance {
        let mut p = walks(l, 0.0, t, STRIDE, s);
        let half = STRIDE * 0.5;
        let up = still(l);
        let k = ease(u);
        let (air, down) = if s > 0.0 { (1, 0) } else { (0, 1) };
        for i in [HIPS_AT, HIPS_TILT, CHEST_TILT, HEAD_TILT, HAND[0], HAND[1]] {
            p[i] = p[i].lerp(up[i], k);
        }
        p[HIPS_AT].y += 0.14 * (u * PI).sin();
        // (he goes on half a step meanwhile: `cosmonaut::tick`)
        let to = |i: usize| up[FOOT[i]].z;
        p[FOOT[down]] = v(up[FOOT[down]].x + (-s * HIP - up[FOOT[down]].x) * (1.0 - k), 0.0, -half + u * half + to(down) * k);
        p[FOOT[air]] = v(up[FOOT[air]].x + (s * HIP - up[FOOT[air]].x) * (1.0 - k), 0.62 * (u * PI).sin(), half + u * half - (2.0 * half) * k + to(air) * k);
        p[SOLES] *= 1.0 - span(u, 0.0, 0.7);
        p
    }

    /// His lamp, once somebody has answered: on, off again, as if it could not believe it; and on.
    fn burns(t: f32) -> f32 {
        let t = t - walk::LAMP;
        if t < 0.0 {
            0.0
        } else if t < 0.5 {
            [0.55, 0.0, 0.7, 0.15, 0.8][(t * 10.0) as usize % 5]
        } else {
            0.8 + 0.2 * span(t, 0.5, 2.0)
        }
    }

    /// What is on his television, and how well it comes in (`tele` in horde.wgsl): a test picture,
    /// snow, his heart, a telephone, home, nothing.
    fn picture(f: &Fight, l: &Look) -> f32 {
        let does = f.does(HollowCosmonaut);
        let (what, clear) = match (f.phase, f.step, does) {
            (0, _, Does::Call) if f.step == Step::Strike => (0, 1.0),
            (0, ..) => (0, 0.86 - 0.5 * l.flinch),
            (1, Step::Enter, _) => if f.t > RIPS.0 && f.t < 2.6 { (1, 0.0) } else { (0, 0.45) },
            // every one that is cleared off his legs is a line of it
            (1, ..) => (0, 0.12 + 0.88 * ((walk::PHASES[0].until - l.hp) / (walk::PHASES[0].until - walk::PHASES[1].until)).clamp(0.0, 1.0)),
            (2, ..) => (2, 1.0 - 0.4 * l.flinch),
            (_, Step::Enter, _) => if f.t < 1.3 { (2, 1.0 - f.t / 1.6) } else { (5, 1.0 - span(f.t, 1.3, 2.2)) },
            (_, _, Does::Kneel) => if f.t < 3.6 { (5, 0.0) } else { (3, span(f.t, 3.6, 4.3)) },
            (_, _, Does::Wait) => (3, 1.0),
            _ => match since_answered(f).unwrap_or(0.0) {
                t if t < 0.5 => (3, 1.0),
                t if t < walk::LAMP => (5, 0.0),
                t if t < SKY + 0.6 => (0, span(t, walk::LAMP, walk::LAMP + 1.0)),
                t => (4, span(t, SKY + 0.6, SKY + 2.0)),
            },
        };
        (what * 16 + (clear * 15.0).round() as i32) as f32 / 127.0
    }

    pub fn solve(f: &Fight, l: &Look, s: &Stance, out: &mut Vec<Xf>) {
        *out = vec![Xf::new(Transform::IDENTITY); COUNT];
        let hips = at(s[HIPS_AT], tilt(s[HIPS_TILT]));
        let chest = hips * at(v(0.0, WAIST, 0.0), tilt(s[CHEST_TILT]));
        let swell = s[REST].y.max(0.5);
        out[HIPS] = Xf::new(hips);
        out[CHEST] = Xf::new(chest.with_scale(v(swell, 0.5 + 0.5 * swell, swell))).says(s[REST].z);
        let beat = matches!(f.phase, 2).then(|| if f.step == Step::Enter { 0.05 } else { (bar(f) / 4.0).fract() });
        out[HEAD] = Xf { beat, ..Xf::new(chest * at(NECK, tilt(s[HEAD_TILT]))).says(picture(f, l)) };
        out[LAMP] = Xf::new(chest * at(LAMP_AT, tilt(v(0.10, 0.0, 0.0)))).says(s[MORE].x);
        for (i, side) in [(0, -1.0f32), (1, 1.0)] {
            // a leg: from where it is hung to where the boot is
            let joint = hips * v(HIP_X * side, -0.10, 0.0);
            let p = s[FOOT[i]];
            let toe = if i == 0 { s[SOLES].x } else { s[SOLES].y };
            let ground = (l.floor)(v(p.x, 0.0, p.z));
            // it turns about its toecap, or about its heel
            let (reach, sole) = (if toe > 0.0 { 1.05 } else { -0.50 }, LEG.2);
            let (sin, cos) = toe.sin_cos();
            let ankle = ground + v(0.0, sole + p.y + reach * sin + sole * (cos - 1.0), -reach * (1.0 - cos) - sole * sin);
            let (knee, end) = bend(joint, ankle, (LEG.0, LEG.1), hips.rotation * v(0.22 * side, 0.0, -1.0));
            out[THIGH[i]] = Xf::new(bone(hips.rotation, joint, knee));
            out[SHIN[i]] = Xf::new(bone(hips.rotation, knee, end));
            out[BOOT[i]] = Xf::new(at(end, Quat::from_rotation_y(-0.10 * side) * Quat::from_rotation_x(-toe)));
            // an arm
            let shoulder = chest * (SHOULDER * v(side, 1.0, 1.0));
            let out_ = s[MORE].y;
            let pole = v(0.55 * side, -0.35, 0.9).lerp(v(1.0 * side, -0.55, 0.10), out_);
            let (elbow, wrist) = bend(shoulder, chest * s[HAND[i]], ARM, chest.rotation * pole);
            out[UPPER[i]] = Xf::new(bone(chest.rotation, shoulder, elbow));
            let fore = bone(chest.rotation, elbow, wrist);
            out[FORE[i]] = Xf::new(fore);
            if i == 1 {
                let shut = s[REST].x;
                let palm = at(wrist, fore.rotation * Quat::from_rotation_z(-0.18 - 0.25 * shut));
                out[PALM] = Xf::new(palm);
                out[FINGERS] = Xf::new(palm * at(v(0.0, -KNUCKLES, 0.0), Quat::from_rotation_z(-0.15 - 1.25 * shut)));
            }
        }
    }

    pub fn whole(l: &Look) -> Stance {
        flies(l, 1.0)
    }
}

// ─── the Welcome Committee ──────────────────────────────────────────────────

/// Points along a tube, and which way its front is at its foot: what cloth is bent along.
#[derive(Clone, Default)]
pub struct Line {
    at: Vec<Vec3>,
    turn: Vec<Quat>,
    /// How long the cloth is, from its first point to its last; how full of air it is.
    long: f32,
    full: f32,
}

impl Line {
    fn new(points: Vec<Vec3>, front: Vec3, long: f32, full: f32) -> Self {
        let n = points.len();
        let along = |i: usize| (points[(i + 1).min(n - 1)] - points[i.saturating_sub(1)]).normalize_or(Vec3::Y);
        let mut front = front;
        let mut was = along(0);
        let turn = (0..n)
            .map(|i| {
                // (carried along it, never made anew: it does not twist)
                let d = along(i);
                front = Quat::from_rotation_arc(was, d) * front;
                was = d;
                let z = -front.reject_from_normalized(d).normalize_or(d.any_orthonormal_vector());
                Quat::from_mat3(&Mat3::from_cols(d.cross(z), d, z))
            })
            .collect();
        Self { at: points, turn, long, full }
    }

    /// How it lies `y` metres up the cloth.
    fn frame(&self, y: f32) -> (Vec3, Quat) {
        let n = self.at.len() - 1;
        let k = (y / self.long).clamp(0.0, 1.0) * n as f32;
        let i = (k as usize).min(n - 1);
        let u = k - i as f32;
        let past = (y - self.long).max(0.0) + y.min(0.0);
        let q = self.turn[i].slerp(self.turn[i + 1], u);
        (self.at[i].lerp(self.at[i + 1], u) + q * Vec3::Y * past, q)
    }

    /// Where a point of the cloth goes, and how what faced one way there faces now.
    fn bend(&self, p: Vec3) -> (Vec3, Quat) {
        let (c, q) = self.frame(p.y);
        // without its breath it is a flat thing
        let k = self.full;
        (c + q * v(p.x * (1.30 - 0.30 * k), 0.0, p.z * k), q)
    }
}

/// The tube man's body and his two arms.
#[derive(Clone, Default)]
pub struct Cloth {
    body: Line,
    arms: [Line; 2],
    /// His hair, and whatever he has for hands: which way the wind is, and how strong.
    wind: Vec3,
    now: f32,
}

impl Cloth {
    fn long(&self, arms: bool) -> f32 {
        if arms { self.arms[0].long } else { self.body.long }
    }

    /// The middle of him so far up (of both his arms).
    fn spine(&self, arms: bool, k: f32) -> (Vec3, Vec3) {
        if arms { (self.arms[0].frame(k * self.arms[0].long).0, self.arms[1].frame(k * self.arms[1].long).0) } else { (self.body.frame(k * self.body.long).0, Vec3::MAX * 0.001) }
    }

    /// Where a point of him goes: of his body, or of his arms (`figures::nylon`).
    pub fn bend(&self, arms: bool, p: Vec3) -> (Vec3, Quat) {
        let (line, p) = if !arms {
            (&self.body, p)
        } else if p.x > 0.0 {
            (&self.arms[0], p - Vec3::X * 10.0)
        } else {
            (&self.arms[1], p + Vec3::X * 10.0)
        };
        let (mut at, q) = line.bend(p);
        // streamers
        let free = (p.y - line.long + 0.10).max(0.0);
        if free > 0.0 {
            let a = p.x.atan2(p.z) * 3.0;
            at += q * v((self.now * 17.0 + a - free * 5.0).sin(), 0.0, (self.now * 14.0 + a * 1.7 - free * 4.0).cos()) * 0.22 * free + self.wind * free * free;
        }
        (at, q)
    }
}

mod tube {
    use super::*;
    use crate::bosses::welcome::*;
    use nylon::*;
    use BossKind::WelcomeCommittee as Kind;

    /// Points of his spine that are his pose (`SPINE` of them), of each arm (`REACHES`), and where
    /// his fan is.
    const SPINE: usize = 11;
    const REACHES: usize = 6;
    const FAN_AT: usize = SPINE + 2 * REACHES;
    /// (Its tilt; and how full of air he is.)
    const FAN_TILT: usize = FAN_AT + 1;
    const AIR: usize = FAN_AT + 2;
    /// Which way his face is, at the foot of him.
    const FRONT: usize = FAN_AT + 3;

    /// All the way down, and a little into it.
    const FLAT: f32 = 1.64;

    /// How he stands: leaning so far (forward, round, to his right), the wave that runs up him.
    #[derive(Clone, Copy)]
    struct Stand {
        lean: f32,
        side: f32,
        curl: f32,
        round: f32,
        wave: f32,
        tall: f32,
        /// Each arm (his right first): how far up, how far forward, how much it flaps.
        arms: [Vec3; 2],
        air: f32,
        now: f32,
    }

    impl Stand {
        fn new(now: f32) -> Self {
            Self { lean: 0.0, side: 0.0, curl: 0.0, round: 0.0, wave: 1.0, tall: 1.0, arms: [v(0.75, 0.0, 1.0); 2], air: 1.0, now }
        }

        /// The line of his spine from his fan up, and of his arms.
        fn points(&self) -> Stance {
            let mut s = Stance::default();
            let mut p = Vec3::Y * (FAN_HIGH - 0.05);
            let round = Quat::from_rotation_y(self.round);
            let step = TALL * self.tall / (SPINE - 1) as f32;
            let mut frames = [(Vec3::ZERO, Quat::IDENTITY); SPINE];
            for i in 0..SPINE {
                let y = i as f32 / (SPINE - 1) as f32;
                // a wave starts at the fan and is out of the top of him a second later
                let (a, b) = ((self.now * 5.2 - y * 7.5).sin(), (self.now * 4.1 - y * 6.0 + 1.3).sin());
                let grow = (y * 1.6).min(1.0) * self.wave;
                let fwd = self.lean * (y * 3.4).min(1.0) + self.curl * y * y + 0.34 * a * grow;
                let over = self.side * (y * 2.6).min(1.0) + 0.42 * b * grow;
                let q = round * tilt(v(fwd, 0.0, over));
                s[i] = p;
                frames[i] = (p, q);
                p += q * Vec3::Y * step;
                // (there is a ground)
                p.y = p.y.max(0.42);
            }
            let shoulder = SHOULDERS / TALL * (SPINE - 1) as f32;
            let k = shoulder as usize;
            let (c, q) = (frames[k].0.lerp(frames[k + 1].0, shoulder.fract()), frames[k].1);
            for (i, side) in [(0usize, 1.0f32), (1, -1.0)] {
                let a = self.arms[i];
                let mut p = c + q * Vec3::X * side * 0.42 * self.air;
                let step = REACH / (REACHES - 1) as f32 * (0.4 + 0.6 * self.air);
                for j in 0..REACHES {
                    let y = j as f32 / (REACHES - 1) as f32;
                    s[SPINE + i * REACHES + j] = p;
                    let flap = (self.now * 7.3 + side * 1.1 - y * 6.0).sin() * a.z * (0.3 + y);
                    // up from straight out to the side, and then round to the front
                    let up = a.x + flap * 0.62;
                    let out = v(side * up.cos(), up.sin(), 0.0).lerp(v(0.12 * side, up.sin() * 0.5, -1.0), a.y).normalize_or(Vec3::Y);
                    p += q * out * step;
                    p.y = p.y.max(0.30);
                }
            }
            s[AIR] = v(self.air, 0.0, 0.0);
            s[FRONT] = round * Vec3::NEG_Z;
            s
        }
    }

    pub fn stance(f: &Fight, l: &Look, trail: &VecDeque<Vec3>) -> Stance {
        let (t, u) = (f.t, f.through(Kind));
        let mut p = Stand::new(l.now);
        let to = l.man.with_y(0.0).normalize_or(Vec3::NEG_Z);
        match (f.phase, f.step, f.does(Kind)) {
            // up out of his fan, all of him, delighted
            (0, Step::Enter, _) => {
                let up = span(t, 0.25, 1.15);
                p.tall = 0.10 + 0.90 * up + 0.10 * (up * PI).sin();
                p.air = 0.35 + 0.65 * up;
                p.wave = 1.0 + 1.1 * (1.0 - span(t, 0.8, 1.9));
                p.arms = [v(1.15 * up, 0.0, 1.6), v(1.15 * up, 0.0, 1.6)];
            }
            // the fan coughs: once, twice; he folds in the middle; and he is flat on his face
            (1, Step::Enter, _) => {
                let cough = knock((t - 0.15).abs(), 9.0) + knock((t - 0.60).abs(), 9.0);
                let out = span(t, 0.55, 1.35);
                p.air = (1.0 - 0.45 * cough - 0.62 * out).max(0.25);
                p.lean = 1.15 * span(t, 0.65, 1.25);
                p.curl = 1.5 * span(t, 0.60, 1.05) * (1.0 - 0.6 * span(t, 1.1, 1.5));
                p.wave = 0.6 * (1.0 - out);
                p.arms = [v(0.7 - 1.9 * out, 0.35 * out, 1.0 - out); 2];
                p.tall = 1.0 - 0.10 * cough;
            }
            // Up and back with the whole of him; and flat along the stripe, on the frame it is over.
            (_, Step::Warn, Does::Slap) => {
                let (s, i) = (arm(f), if arm(f) > 0.0 { 0 } else { 1 });
                let secs = f.whole(Kind);
                let left = secs - t;
                let back = span(t, 0.0, secs * 0.55);
                let down = ease(1.0 - left / 0.15).powi(2) * f32::from(left < 0.15);
                p.lean = -0.62 * back * (1.0 - down) + FLAT * down;
                p.side = 0.30 * s * back * (1.0 - down);
                p.curl = -0.55 * back * (1.0 - down) + 0.10 * down;
                p.round = 0.35 * s * back * (1.0 - down);
                p.wave = 0.65 * (1.0 - back) + 0.05;
                // (straight up over his head: it comes down with the rest of him, ahead of it)
                p.arms[i] = v(1.35, 0.0, 0.25).lerp(v(1.54, 0.0, 0.0), down);
                p.arms[1 - i] = v(0.75 - 1.5 * back, 0.0, 1.0 - 0.6 * back);
            }
            (_, Step::Strike, Does::Slap) => {
                let i = if arm(f) > 0.0 { 0 } else { 1 };
                p.lean = FLAT - 0.16 * (u * PI).sin();
                p.curl = 0.10;
                p.wave = 0.05;
                p.arms[i] = v(1.54, 0.0, 0.05);
                p.arms[1 - i] = v(-0.75, 0.0, 0.6);
            }
            (_, Step::Rest, Does::Slap) => {
                let up = ease(u);
                p.lean = FLAT * (1.0 - up);
                p.wave = up;
            }
            // wound up like a spring, and let go
            (_, Step::Warn, Does::Whirl) => {
                let k = ease(u / 0.8);
                let go = ease((u - 0.86) / 0.14);
                p.round = -2.3 * k + 2.3 * go;
                p.lean = 0.30 * k + 0.55 * go;
                p.curl = 0.5 * k;
                p.tall = 1.0 - 0.18 * k;
                p.wave = 1.0 - 0.75 * k;
                p.arms = [v(0.55 * (1.0 - k) - 0.25 * k, 0.0, 1.0 - k); 2];
            }
            (_, Step::Strike, Does::Whirl) => {
                let slow = 1.0 - (1.0 - u) * (1.0 - u);
                p.round = 2.6 * TAU * slow;
                p.lean = 0.85 * (1.0 - 0.6 * ease(u));
                p.curl = 0.5;
                p.tall = 0.82 + 0.18 * u;
                p.wave = 0.25 + 0.5 * u;
                p.arms = [v(-0.30 + 0.5 * u, 0.0, 0.2); 2];
            }
            (_, Step::Rest, Does::Whirl) => {
                // dizzy
                let k = 1.0 - ease(u);
                p.side = 0.55 * k * (t * 6.0).cos();
                p.lean = 0.35 * k * (t * 6.0).sin().abs();
                p.wave = 1.0 - 0.5 * k;
                p.arms = [v(0.75 - 1.4 * k, 0.0, 1.0); 2];
            }
            (_, Step::Warn | Step::Strike, Does::Snake) => return snake(f, l, trail),
            // all of him goes to where you were standing, and in under it
            (_, Step::Warn, Does::StandUp) => {
                let k = span(u, 0.0, 0.78);
                let mut s = heap(l, u);
                if k < 1.0 {
                    let on = slither(l, trail, 1.0 - k * 0.94, 1.0 - k);
                    s = std::array::from_fn(|i| on[i].lerp(s[i], span(k, 0.5, 1.0)));
                }
                return s;
            }
            // and up
            (_, Step::Strike, Does::StandUp) => {
                p.tall = 1.0 + 0.22 * (1.0 - u) + 0.05;
                p.wave = 0.25;
                p.arms = [v(1.35, 0.0, 0.8); 2];
            }
            (_, Step::Rest, Does::StandUp) => {
                p.wave = 1.0 + 1.2 * (1.0 - u);
                p.tall = 1.05 - 0.05 * u;
                p.arms = [v(1.15, 0.0, 1.5); 2];
            }
            // so glad you came
            _ => {
                let near = span(l.man.length(), 16.0, 6.0);
                p.lean = 0.26 * near + 0.10 * to.z.min(0.0).abs();
                p.curl = 0.35 * near;
                p.arms = [v(0.85, 0.0, 1.25), v(0.62, 0.15 * near, 1.0)];
            }
        }
        // (without all his breath he is not what he was)
        if f.phase == 1 && f.step != Step::Enter {
            p.air *= 0.90 + 0.08 * (l.now * 9.0).sin();
        }
        let mut s = p.points();
        // his fan has to come too, and does not want to
        let drags = f.is(Kind, Does::Follow, Step::Strike);
        if drags {
            let hop = (l.now * 9.0).sin();
            s[FAN_AT] = v(0.0, 0.07 * hop.max(0.0), 0.0);
            s[FAN_TILT] = v(0.05 * hop, 0.0, 0.03 * (l.now * 5.0).sin());
        }
        if f.phase == 1 && f.step == Step::Enter {
            let cough = knock((t - 0.15).abs(), 9.0) + knock((t - 0.60).abs(), 9.0);
            s[FAN_AT] = v(0.05 * (t * 60.0).sin() * cough, 0.16 * cough, 0.0);
            s[FAN_TILT] = v(-0.12 * cough, 0.0, 0.10 * (t * 40.0).sin() * cough);
        }
        s
    }

    /// Flat along the ground behind his own head, which is up, and smiling, and on its way.
    fn snake(f: &Fight, l: &Look, trail: &VecDeque<Vec3>) -> Stance {
        let coil = if f.step == Step::Warn { f.through(Kind) } else { 1.0 - span(f.t, 0.0, 0.35) };
        slither(l, trail, 1.0 - 0.55 * coil, 1.0 + 0.8 * coil)
    }

    /// `long` of him strung out over where he has been, his head `up` that much.
    fn slither(l: &Look, trail: &VecDeque<Vec3>, long: f32, up: f32) -> Stance {
        let mut s = Stance::default();
        const NECK: f32 = 2.5;
        // where he was, `d` metres back; and as much of him as that has no room for is in folds
        let back = |d: f32| -> (Vec3, bool) {
            let mut left = d;
            let mut was = Vec3::ZERO;
            for p in trail {
                let step = p.distance(was);
                if step >= left && step > 1e-4 {
                    return (was.lerp(*p, left / step), true);
                }
                (left, was) = (left - step, *p);
            }
            // (nothing behind him yet: straight back)
            let on = if trail.len() < 2 { Vec3::Z } else { (was - trail[trail.len() / 2]).with_y(0.0).normalize_or(Vec3::Z) };
            (was + on * left, trail.len() < 2)
        };
        for i in 0..SPINE {
            let y = i as f32 / (SPINE - 1) as f32;
            let d = (TALL - NECK) * (1.0 - y / 0.72).max(0.0) * long;
            let (mut p, _) = back(d);
            let (ahead, _) = back((d - 0.6).max(0.0));
            let side = (ahead - p).with_y(0.0).normalize_or(Vec3::NEG_Z).cross(Vec3::Y);
            let tail = (d / 2.0).min(1.0);
            p += side * (0.55 + 1.5 * (1.0 - long)) * (l.now * 7.0 + d * 1.5).sin() * tail;
            p.y = (l.floor)(p).y + 0.40 + 0.30 * (l.now * 8.0 + d * 1.9).sin().max(0.0) * tail;
            // up at the front end, like a cobra
            let k = ((y - 0.72) / 0.28).max(0.0);
            p += v(0.0, NECK * 0.86 * k * up, -0.55 * (k * PI * 0.8).sin());
            if i == 0 {
                s[FAN_AT] = p - Vec3::Y * p.y + Vec3::Y * ((l.floor)(p).y + 0.10 * (l.now * 13.0).sin().max(0.0));
                s[FAN_TILT] = v(-1.15, (-(ahead - p).x).atan2(-(ahead - p).z), 0.12 * (l.now * 11.0).sin());
                p.y = 0.72;
            }
            s[i] = p;
        }
        // his arms are flung back along him
        let shoulder = 0.78;
        for (i, side) in [(0usize, 1.0f32), (1, -1.0)] {
            let k = shoulder * (SPINE - 1) as f32;
            let c = s[k as usize].lerp(s[k as usize + 1], k.fract());
            for j in 0..REACHES {
                let y = j as f32 / (REACHES - 1) as f32;
                let flap = (l.now * 11.0 + side - y * 5.0).sin() * 0.35 * y;
                s[SPINE + i * REACHES + j] = c + v(side * (0.40 + 1.5 * y), (0.25 + flap - 0.7 * y).max(0.30 - c.y), 3.0 * y);
            }
        }
        s[AIR] = v(0.72, 0.0, 0.0);
        // (he fell on his face)
        s[FRONT] = Vec3::NEG_Y;
        s
    }

    /// What is left of him when he has gone in under the ground to stand up: a bulge, breathing in.
    fn heap(l: &Look, u: f32) -> Stance {
        let mut s = Stance::default();
        let big = span(u, 0.7, 1.0);
        for i in 0..SPINE {
            let y = i as f32 / (SPINE - 1) as f32;
            let a = y * TAU * 1.6 + l.now * 3.0;
            let r = (0.55 + 0.45 * big) * (1.0 - y * 0.6);
            s[i] = v(a.cos() * r, 0.85 + 0.9 * y * (0.6 + 0.6 * big) + 0.06 * (l.now * 31.0).sin() * big, a.sin() * r);
        }
        for i in 0..2 {
            for j in 0..REACHES {
                let y = j as f32 / (REACHES - 1) as f32;
                let a = y * 2.6 + i as f32 * PI + l.now * 2.0;
                s[SPINE + i * REACHES + j] = v(a.cos() * (0.5 + 0.9 * y), 0.75 - 0.4 * y, a.sin() * (0.5 + 0.9 * y));
            }
        }
        s[FAN_AT] = v(0.03 * (l.now * 70.0).sin() * big, 0.0, 0.0);
        s[AIR] = v(0.55 + 0.45 * big, 0.0, 0.0);
        s[FRONT] = Vec3::NEG_Z;
        s
    }

    pub fn solve(f: &Fight, l: &Look, s: &Stance, out: &mut Figure) {
        out.pieces = vec![Xf::new(at(s[FAN_AT], tilt(s[FAN_TILT]))), Xf::new(Transform::IDENTITY), Xf::new(Transform::IDENTITY)];
        // the face on him: delighted, until it is meant for you (`heat`); and a small round O when
        // his breath goes, or when he has let go
        let gasps = f.phase == 1 && f.step == Step::Enter || f.step == Step::Rest && f.does(Kind) == Does::Whirl;
        out.pieces[BODY].own = f32::from(gasps);
        let spine = &s[..SPINE];
        // (a curve through his points: he has no corners)
        let fine = |p: &[Vec3], n: usize| -> Vec<Vec3> {
            let last = p.len() - 1;
            (0..=n)
                .map(|i| {
                    let x = i as f32 / n as f32 * last as f32;
                    let k = (x as usize).min(last - 1);
                    let u = x - k as f32;
                    let g = |j: isize| p[(k as isize + j).clamp(0, last as isize) as usize];
                    let (a, b, c, d) = (g(-1), g(0), g(1), g(2));
                    0.5 * (2.0 * b + (c - a) * u + (2.0 * a - 5.0 * b + 4.0 * c - d) * u * u + (3.0 * b - a - 3.0 * c + d) * u * u * u)
                })
                .collect()
        };
        let air = s[AIR].x.clamp(0.15, 1.1);
        let body = Line::new(fine(spine, 30), s[FRONT].normalize_or(Vec3::NEG_Z), TALL, air);
        let arms = [0usize, 1].map(|i| {
            let p = &s[SPINE + i * REACHES..SPINE + (i + 1) * REACHES];
            Line::new(fine(p, 14), Vec3::Y, REACH, air)
        });
        out.cloth = Some(Cloth { body, arms, wind: Vec3::ZERO, now: l.now });
    }

    pub fn whole(l: &Look) -> Stance {
        let mut p = Stand::new(l.now);
        p.arms = [v(1.0, 0.0, 0.9), v(0.75, 0.0, 0.9)];
        p.points()
    }
}

// ─── Prospector-9 ───────────────────────────────────────────────────────────

mod nine {
    use super::*;
    use digger::*;
    use BossKind::Prospector9 as Kind;

    const HULL_AT: usize = 0;
    const HULL_TILT: usize = 1;
    const HAT_AT: usize = 2;
    const HAT_TILT: usize = 3;
    /// Each arm: forward, round, out.
    const ARMS: [usize; 2] = [4, 5];
    /// How tall and how wide he is just now; how brightly his lamp burns.
    const SIZE: usize = 6;

    pub fn stance(f: &Fight, l: &Look) -> Stance {
        let mut s = Stance::default();
        let (t, u) = (f.t, f.through(Kind));
        let chug = (l.now * 23.0).sin();
        s[HULL_AT] = v(0.0, 0.025 * chug, 0.0);
        s[HULL_TILT] = v(-0.05, 0.0, 0.012 * (l.now * 11.0).sin());
        s[HAT_AT] = v(0.0, 0.02 * chug.abs(), 0.0);
        s[HAT_TILT] = v(-0.16, 0.0, 0.05);
        s[SIZE] = v(1.0, 1.0, 1.0);
        // he rows himself along
        let row = (l.gait * TAU).sin();
        s[ARMS[0]] = v(0.35 + 0.60 * row, 0.0, 0.10);
        s[ARMS[1]] = v(0.35 - 0.60 * row, 0.0, 0.10);
        let tired = |s: &mut Stance, k: f32| {
            // out of puff: he heaves
            let heave = (l.now * 5.6).sin();
            s[SIZE] = v(1.0 + 0.045 * heave * k, 1.0 - 0.05 * heave * k, 1.0);
            s[HULL_TILT] = s[HULL_TILT].lerp(v(0.12, 0.0, 0.0), k);
            s[ARMS[0]] = s[ARMS[0]].lerp(v(-0.35, 0.25, 0.05), k);
            s[ARMS[1]] = s[ARMS[1]].lerp(v(-0.35, -0.25, 0.05), k);
            s[HAT_TILT] = s[HAT_TILT].lerp(v(0.24, 0.0, -0.10), k);
        };
        match (f.step, f.does(Kind)) {
            // out of the ground, both picks in the air
            (Step::Enter, _) if f.phase == 0 => {
                let up = 1.0 - span(t, 1.0, 1.7);
                (s[ARMS[0]], s[ARMS[1]]) = (v(2.3 * up + 0.3, 0.0, 0.5 * up), v(2.3 * up + 0.3, 0.0, 0.5 * up));
                s[HAT_AT].y = 0.9 * (span(t, 0.55, 1.35) * PI).sin();
            }
            // he has heard something, down there
            (Step::Enter, _) => {
                let k = span(t, 0.1, 0.6);
                let shake = (t * 34.0).sin() * 0.05 * k;
                s[HULL_TILT] = v(0.20 * k, 0.0, shake);
                s[HAT_AT].y = 0.35 * (span(t, 0.2, 0.7) * PI).sin() + 0.35 * (span(t, 0.8, 1.3) * PI).sin();
                (s[ARMS[0]], s[ARMS[1]]) = (v(1.9 * k, 0.0, 0.7 * k), v(1.9 * k, 0.0, 0.7 * k));
            }
            // up with the picks, and down into it, and in after them
            (Step::Warn, Does::Dig | Does::Through) => {
                let up = span(u, 0.0, 0.32) * (1.0 - span(u, 0.36, 0.50));
                let pulls = (t * 13.0).sin() * span(u, 0.45, 0.6);
                (s[ARMS[0]], s[ARMS[1]]) = (v(0.4 + 2.0 * up + 0.8 * pulls, 0.0, 0.25), v(0.4 + 2.0 * up - 0.8 * pulls, 0.0, 0.25));
                s[HAT_AT].y = 0.16 * (t * 26.0).sin().abs();
            }
            (Step::Strike, Does::ComeUp) => {
                (s[ARMS[0]], s[ARMS[1]]) = (v(2.5, 0.0, 0.6), v(2.5, 0.0, 0.6));
                s[HAT_AT].y = 1.0;
            }
            (Step::Rest, Does::ComeUp) => {
                s[HAT_AT].y = (1.0 - 5.0 * t - 5.5 * t * t).max(0.0) + 0.12 * (t * 14.0).sin().abs() * knock(t, 3.0);
                let hot = f.whole(Kind);
                tired(&mut s, span(t, 0.35, 0.9) * (1.0 - span(t, hot - 0.4, hot)));
            }
            (Step::Rest, Does::Through) => {
                s[HAT_AT].y = (0.7 - 4.0 * t * t).max(0.0);
                tired(&mut s, span(t, 0.2, 0.9) * (1.0 - span(t, 8.2, 9.0)));
            }
            _ => {}
        }
        s
    }

    /// Where his hat is while he is not under it: whose head it is on, how high over the ground, and
    /// how it lies. He dives out from under it, and it hangs in the air for a moment before it comes
    /// down after him; then the mound rises beneath it and goes off with it; and when he comes up it is
    /// thrown over the pithead, and lands where it belongs.
    pub fn afloat(f: &Fight, now: f32) -> Option<(Vec3, f32, Quat)> {
        let (t, u) = (f.t, f.through(Kind));
        let top = crate::horde::figures::HUMP_HIGH + 0.10;
        let rattles = |k: f32| tilt(v(0.15 * (now * 21.0).sin() * k, 0.0, 0.15 * (now * 17.0).cos() * k));
        const TIPS: f32 = 0.12;
        match (f.step, f.does(Kind)) {
            (Step::Warn, Does::Dig | Does::Through) if u > TIPS => {
                let s = (u - TIPS) / (1.0 - TIPS);
                let falls = if f.does(Kind) == Does::Dig { 6.09 } else { 9.0 };
                let sways = 0.22 * (s * 9.0).sin() * (1.0 - s);
                Some((f.mark, CROWN.y + 3.31 * s - falls * s * s, tilt(v(-0.16 * (1.0 - s), 0.0, sways))))
            }
            (Step::Strike, Does::Dig) => Some((f.aim, 0.12 + (top - 0.12) * span(t, 0.0, 0.22) + 0.09 * (now * 19.0).sin().abs(), rattles(span(t, 0.0, 0.3)))),
            (Step::Warn, Does::ComeUp) => Some((f.aim, top * (1.0 + 0.45 * u * u) + (0.09 + 0.30 * u * u) * (now * 27.0).sin().abs(), rattles(1.0 + 1.2 * u))),
            (Step::Strike, Does::ComeUp) => {
                let from = top * 1.45;
                Some((f.aim, from + 18.0 * t - (from + 8.1 - CROWN.y - 1.0) / 0.2025 * t * t, tilt(v(TAU * u, 0.0, 0.0))))
            }
            _ => None,
        }
    }

    /// Turns a second of the drill, whatever he is at.
    pub fn turns(f: &Fight) -> f32 {
        match (f.step, f.does(Kind)) {
            (Step::Warn, Does::Dig | Does::Through) | (Step::Strike, Does::Dig | Does::ComeUp | Does::Through) => 4.6,
            (Step::Warn, Does::ComeUp) => 5.5,
            (Step::Rest, _) => 0.25 + 3.0 * knock(f.t, 2.5),
            (Step::Enter, _) => 4.0,
            _ => 1.5,
        }
    }

    pub fn solve(f: &Fight, l: &Look, s: &Stance, out: &mut Vec<Xf>) {
        // (he leans and heaves about where he stands)
        let hull = at(s[HULL_AT], tilt(s[HULL_TILT])).with_scale(v(s[SIZE].x, s[SIZE].y, 1.0));
        let on = |p: Vec3, q: Quat| at(hull.transform_point(p), hull.rotation * q);
        let glow = 0.62 + 0.38 * (l.now * 2.3).sin();
        let tired = f.step == Step::Rest && f.does(Kind) != Does::Follow;
        out.clear();
        out.push(Xf::new(hull).says(glow));
        out.push(Xf::new(on(NOSE, Quat::from_rotation_z(l.spin * TAU))));
        out.push(Xf::new(on(CROWN + s[HAT_AT], tilt(s[HAT_TILT]))).says(if tired { 0.35 + 0.3 * f32::from((l.now * 3.0).sin() > 0.4) } else { 1.0 }));
        for (i, side) in [(0, -1.0f32), (1, 1.0)] {
            let a = s[ARMS[i]];
            // (forward and up is a turn about his shoulders)
            out.push(Xf::new(on(SHOULDER * v(side, 1.0, 1.0), Quat::from_rotation_z(a.z * side) * Quat::from_rotation_x(a.x) * Quat::from_rotation_y(a.y))));
        }
        out.push(Xf::new(Transform::IDENTITY));
    }
}

// ─── the Party Line ─────────────────────────────────────────────────────────

mod booth {
    use super::*;
    use kiosk::*;
    use BossKind::PartyLine as Kind;

    /// How tall and how wide; its light and its sign; the receiver's tilt, and how big it is.
    const SIZE: usize = 0;
    const LIGHTS: usize = 1;
    const CORD: usize = 2;
    const EAR: usize = 3;

    pub fn stance(f: &Fight, l: &Look) -> Stance {
        let mut s = Stance::default();
        let (t, u) = (f.t, f.through(Kind));
        let sway = (l.now * 1.7).sin();
        s[SIZE] = Vec3::ONE;
        // it watches you: rearing over the roof, both ears to you
        let round = (-l.man.x).atan2(-l.man.z).clamp(-0.9, 0.9);
        s[CORD] = v(0.06 * sway, 0.5 * round, 0.05 * (l.now * 1.1).cos());
        s[EAR] = Vec3::ONE;
        let rings = |t: f32| f32::from((t * 4.2).fract() < 0.7);
        match (f.step, f.does(Kind)) {
            (Step::Enter, _) if f.phase == 0 => {
                let k = span(t, 0.0, 0.35);
                s[SIZE] = v(k, k * (1.0 + 0.16 * knock(t - 0.3, 6.0) * ((t - 0.3) * 26.0).cos()), k);
                s[EAR] = Vec3::splat(span(t, 0.4, 1.0).max(0.01));
                s[LIGHTS] = v(0.0, rings(t), 0.0);
            }
            (Step::Enter, _) => {
                s[LIGHTS] = v(f32::from((t * 9.0).sin() > 0.2) * 0.8, rings(t * 1.6), 0.0);
                s[CORD] += v(0.35 * (t * 21.0).sin(), 0.0, 0.35 * (t * 17.0).cos());
            }
            // it rings: the sign burns, the receiver dances on its cord
            (Step::Warn, Does::Ring) => {
                s[LIGHTS] = v(0.0, 0.25 + 0.75 * rings(t) * (0.3 + 0.7 * u), 0.0);
                s[SIZE] = v(1.0 + 0.05 * u, 1.0 + 0.10 * u, 1.0 + 0.05 * u);
                s[CORD] += v(-0.40 * u + 0.16 * (t * 62.0).sin() * rings(t), 0.0, 0.16 * (t * 51.0).cos() * rings(t));
            }
            (Step::Strike, Does::Ring) => {
                let k = knock(t, 5.0);
                s[SIZE] = v(1.0 + 0.16 * k, 1.0 - 0.26 * k * (t * 13.0).cos().abs().max(0.4), 1.0 + 0.16 * k);
                s[LIGHTS] = v(0.0, 0.15, 0.0);
                s[CORD] += v(0.85 * k, 0.0, 0.0);
            }
            // the light goes on. It holds itself out to you
            (_, Does::Lit) => {
                let on = if f.step == Step::Rest { 0.0 } else { [0.9, 0.2, 1.0][((t * 14.0) as usize).min(2)] };
                s[LIGHTS] = v(on, 0.08, 0.0);
                let k = span(t, 0.05, 0.4);
                s[CORD] = v(0.70 * k, 0.75 * round, 0.05 * sway);
            }
            (Step::Warn, Does::Hop) => {
                s[SIZE] = v(1.0 + 0.10 * u, 1.0 - 0.20 * u, 1.0 + 0.10 * u);
                s[CORD].x -= 0.5 * u;
            }
            // yanked off the world like a tooth; and down it comes over there
            (Step::Strike, Does::Hop) => {
                let gone = (t / 0.13).min(1.0);
                s[SIZE] = if !party_line::away(f) { v(0.93, 1.14, 0.93) } else { v(1.0 - gone, 1.0 + 1.6 * gone * (1.0 - gone) * 2.0, 1.0 - gone).max(Vec3::splat(0.0)) };
                if party_line::away(f) && gone >= 1.0 {
                    s[SIZE] = Vec3::ZERO;
                }
                s[LIGHTS].y = 0.6;
                s[CORD].x += 0.8;
            }
            (Step::Rest, Does::Hop) => {
                let k = knock(t, 9.0);
                s[SIZE] = v(1.0 + 0.24 * k, 1.0 - 0.34 * k, 1.0 + 0.24 * k);
                s[CORD].x += 1.1 * k;
            }
            // Somebody has picked up. It cannot think what to say.
            (_, Does::Surprised) => {
                s[LIGHTS] = v(1.0, 0.0, 0.0);
                let falls = ease(t / 0.45);
                let swing = knock(t, 0.55) * (t * 3.1).cos();
                // it lets go of the receiver: that hangs down by its cord, and swings
                s[CORD] = v(0.25 * swing, 0.0, 2.75 * falls + 0.55 * swing * falls);
                s[SIZE].y = 1.0 + 0.09 * knock(t, 4.0) * (t * 19.0).cos();
            }
            _ => {}
        }
        s
    }

    pub fn solve(_: &Fight, _: &Look, s: &Stance, out: &mut Vec<Xf>) {
        let size = s[SIZE].max(Vec3::splat(0.001));
        let all = Transform::from_scale(size);
        out.clear();
        out.push(Xf::new(Transform::from_translation(all * v(0.0, MIDDLE, 0.0)).with_scale(size)).says(s[LIGHTS].x));
        out.push(Xf::new(Transform::from_translation(all * v(0.0, SIGN_AT, 0.0)).with_scale(size)).says(s[LIGHTS].y));
        let ear = (s[EAR] * size.min_element().max(size.y * 0.2)).max(Vec3::splat(0.001));
        out.push(Xf::new(at(all * HOOK, tilt(s[CORD])).with_scale(ear)));
    }
}

// ─── the Ballerina ──────────────────────────────────────────────────────────

mod doll {
    use super::*;
    use crate::bosses::ballerina::SKIRT as SAW;
    use china::*;
    use BossKind::Ballerina as Kind;

    /// Her body's tilt, her head's, where her hand is (from her chest), how wide her skirt is and
    /// how high it stands, how far open her eyes, how far up on her toe.
    const BODY_TILT: usize = 0;
    const HEAD_TILT: usize = 1;
    const HAND: usize = 2;
    const CLOTH: usize = 3;
    const MORE: usize = 4;
    const LEG_TILT: usize = 5;

    /// The skirt when she is only a dancer.
    const SMALL: f32 = 1.55;
    const OVERHEAD: Vec3 = Vec3::new(0.10, 2.92, -0.20);

    pub fn stance(f: &Fight, l: &Look) -> Stance {
        let mut s = Stance::default();
        let (t, u) = (f.t, f.through(Kind));
        // whoever she is looking at, from where she is (she turns, and he goes round her)
        let look = |to: Vec3| {
            let d = to - v(0.0, HIP + 1.9, 0.0);
            v((-d.y).atan2(d.xz().length()).clamp(-0.3, 0.55), (-d.x).atan2(-d.z).clamp(-1.35, 1.35), 0.0)
        };
        s[HAND] = OVERHEAD;
        s[CLOTH] = v(SMALL, 1.0, 0.0);
        s[HEAD_TILT] = v(0.10, 0.0, 0.0);
        match (f.step, f.does(Kind)) {
            // she comes round from very fast, and opens her eyes
            (Step::Enter, _) if f.phase == 0 => {
                s[CLOTH].x = SMALL + 1.2 * knock(t, 1.6);
                s[MORE].x = span(t, 1.2, 1.7);
            }
            // her head goes all the way round. It is that sort of doll
            (Step::Enter, _) => {
                s[HEAD_TILT] = v(0.10, TAU * span(t, 0.35, 1.25), 0.22 * (t * 31.0).sin() * (1.0 - span(t, 1.0, 1.5)));
                s[HAND] = OVERHEAD.lerp(v(1.6, 0.4, 0.1), span(t, 0.0, 0.3)).lerp(OVERHEAD, span(t, 1.2, 1.6));
                s[BODY_TILT] = v(0.10 * (t * 27.0).sin() * (1.0 - u), 0.0, 0.0);
                s[MORE].x = 1.0;
            }
            // the tune plays: her eyes are shut, her skirt stands out, and its hem is a saw
            (Step::Warn, Does::Dance) => {
                s[CLOTH] = v(SMALL + (SAW - SMALL) * ease(u), 1.0 + 1.6 * (u * PI).sin(), 0.0);
                s[MORE].x = 1.0 - span(u, 0.1, 0.5);
            }
            (Step::Strike, Does::Dance) => {
                s[CLOTH] = v(SAW * (1.0 + 0.02 * (l.now * 9.0).sin()), 1.0, 0.0);
                s[BODY_TILT] = v(0.05 * (l.now * 3.0).sin(), 0.0, 0.06);
                s[HEAD_TILT] = v(0.0, 0.0, 0.12);
            }
            // It has stopped. Who was that?
            (Step::Warn, Does::Look) => {
                let found = f.extra > 0.0;
                let k = span(t, 0.12, 0.40);
                s[MORE].x = 1.0;
                s[HEAD_TILT] = if found { look(l.aim) } else { v(0.05, 0.9 * (t * 4.0).sin(), 0.0) };
                // and she points at him
                let to = (l.aim - v(0.0, HIP + 1.3, 0.0)).normalize_or(Vec3::NEG_Z);
                let points = SHOULDER + to * 1.74;
                s[HAND] = OVERHEAD.lerp(v(1.05, -0.36, -0.10), span(t, 0.0, 0.25)).lerp(if found { points } else { v(1.2, 0.0, -0.7) }, k);
                s[CLOTH] = v(SMALL + (SAW - SMALL) * knock(t, 9.0), 1.0, 0.0);
            }
            (Step::Warn, Does::Leap) => {
                s[MORE].x = 1.0;
                s[HEAD_TILT] = v(0.35, 0.0, 0.0);
                let air = (u * PI).sin();
                s[HAND] = v(1.5, 2.2, 0.55).lerp(v(1.9, 1.4, 0.2), u);
                s[CLOTH] = v(SMALL + 0.7 * air, 1.0 + 3.2 * span(u, 0.55, 0.95), 0.0);
                s[LEG_TILT] = v(-0.30 * air, 0.0, 0.0);
            }
            (Step::Strike | Step::Rest, Does::Leap) => {
                let since = if f.step == Step::Strike { t } else { f.doing(Kind).strike + t };
                let k = knock(since, 2.4);
                // down on her toe, and it rings through all of her
                let hum = (since * 24.0).sin() * k;
                s[MORE] = v(0.8, -0.12 * knock(since, 7.0), 0.0);
                s[BODY_TILT] = v(0.22 * k + 0.07 * hum, 0.0, 0.10 * hum);
                s[HEAD_TILT] = v(0.30 * k, 0.0, 0.16 * hum);
                s[HAND] = v(1.85, 1.15 + 0.5 * hum, -0.45).lerp(v(1.45, 0.75, -0.95), span(since, 0.5, 1.4));
                s[CLOTH] = v(SMALL + 0.5 * k, 1.0 - 2.0 * k, 0.0);
            }
            // nobody. A hand over her eyes: he was here just now
            (_, Does::Lost) => {
                s[MORE].x = 0.75;
                s[HAND] = v(0.02, 1.98, -0.66);
                s[HEAD_TILT] = v(0.12, 0.25 * (t * 1.4).cos(), 0.0);
                s[BODY_TILT] = v(0.16, 0.0, 0.0);
            }
            _ => {}
        }
        s
    }

    pub fn solve(f: &Fight, l: &Look, s: &Stance, out: &mut Vec<Xf>) {
        let sinks = s[MORE].y;
        let hip = v(0.0, HIP + sinks, 0.0);
        let leg = tilt(s[LEG_TILT]);
        let body = at(hip, tilt(s[BODY_TILT]));
        *out = vec![Xf::new(Transform::IDENTITY); COUNT];
        out[LEG] = Xf::new(Transform::from_scale(v(1.0, 1.0 + sinks / HIP, 1.0)));
        out[RAISED] = Xf::new(at(hip, leg));
        out[BODICE] = Xf::new(body);
        out[HEAD] = Xf::new(body * at(NECK, tilt(s[HEAD_TILT]))).says(s[MORE].x);
        let shoulder = body * SHOULDER;
        let (elbow, wrist) = bend(shoulder, body * s[HAND], ARM, body.rotation * v(1.0, 0.15, 0.35));
        out[UPPER] = Xf::new(bone(body.rotation, shoulder, elbow));
        out[FORE] = Xf::new(bone(body.rotation, elbow, wrist));
        let r = s[CLOTH].x;
        out[SKIRT] = Xf::new((body * at(v(0.0, -0.02, 0.0), Quat::IDENTITY)).with_scale(v(r, s[CLOTH].y.max(0.2) * r.min(2.2) * 0.62, r)));
        // somebody wound her up once, and it is running out
        let left = 1.0 - 0.25 * f.phase as f32;
        out[KEY] = Xf::new(body * at(BACK, Quat::from_rotation_z(-l.spin * TAU * left)));
    }

    /// Turns a second of the key: only while the tune plays.
    pub fn turns(f: &Fight) -> f32 {
        if f.does(Kind) == Does::Dance && matches!(f.step, Step::Warn | Step::Strike) { 0.55 } else { 0.0 }
    }
}

// ─── any of them ────────────────────────────────────────────────────────────

fn stance(kind: BossKind, f: &Fight, l: &Look, trail: &VecDeque<Vec3>) -> Stance {
    match kind {
        BossKind::HollowCosmonaut => suit::stance(f, l),
        BossKind::WelcomeCommittee => tube::stance(f, l, trail),
        BossKind::Prospector9 => nine::stance(f, l),
        BossKind::PartyLine => booth::stance(f, l),
        BossKind::TheJack => jack::stance(f, l),
        BossKind::BalloonDog => balloon::stance(f, l),
        _ => doll::stance(f, l),
    }
}

fn solve(kind: BossKind, f: &Fight, l: &Look, s: &Stance) -> Figure {
    let mut out = Figure::default();
    match kind {
        BossKind::HollowCosmonaut => suit::solve(f, l, s, &mut out.pieces),
        BossKind::WelcomeCommittee => tube::solve(f, l, s, &mut out),
        BossKind::Prospector9 => nine::solve(f, l, s, &mut out.pieces),
        BossKind::PartyLine => booth::solve(f, l, s, &mut out.pieces),
        BossKind::TheJack => jack::solve(f, l, s, &mut out.pieces),
        BossKind::BalloonDog => balloon::solve(f, l, s, &mut out.pieces),
        _ => doll::solve(f, l, s, &mut out.pieces),
    }
    out
}

fn level(p: Vec3) -> Vec3 {
    p.with_y(0.0)
}
/// (a shelf is flat, or as good as)
const SHELF: f32 = 4000.0;

/// A figure on a shelf: at this moment of its fight, on a flat floor, with somebody in front of it.
pub fn posed(kind: BossKind, f: &Fight, now: f32, aim: Vec3) -> Figure {
    if kind == BossKind::TheHand {
        return glove::posed(f, now);
    }
    let l = Look { now, hp: phases(kind)[f.phase as usize].until + 0.02, flinch: 0.0, gait: now * 0.4, man: v(0.0, 0.9, -7.0), aim, floor: &level, spin: now, radius: SHELF };
    // (what a snake has behind it)
    let trail: VecDeque<Vec3> = (1..40).map(|i| i as f32 * 0.25).map(|d| v((d * 0.45).sin() * 1.2, 0.0, d)).collect();
    solve(kind, f, &l, &stance(kind, f, &l, &trail))
}

/// All in one piece, for its name in the gallery and for the ring (`horde::figures::whole`).
pub fn whole(kind: BossKind) -> Figure {
    if kind == BossKind::TheHand {
        return glove::whole();
    }
    let f = Fight { step: Step::Strike, at: if kind == BossKind::Ballerina { 1 } else { 0 }, ..Fight::new(Vec3::Y, Vec3::NEG_Z) };
    let l = Look { now: 0.4, hp: 1.0, flinch: 0.0, gait: 0.1, man: v(0.0, 0.9, -7.0), aim: v(0.0, 0.9, -7.0), floor: &level, spin: 0.1, radius: SHELF };
    match kind {
        BossKind::HollowCosmonaut => solve(kind, &f, &l, &suit::whole(&l)),
        BossKind::WelcomeCommittee => solve(kind, &f, &l, &tube::whole(&l)),
        // (over her head, on her toe)
        BossKind::Ballerina => posed(kind, &Fight { step: Step::Strike, at: 3, t: 9.0, ..f }, 0.4, v(0.0, 0.9, -7.0)),
        // (he is out of his box; and there is nothing left of it but its skin)
        BossKind::TheJack => posed(kind, &Fight { phase: 1, step: Step::Rest, at: 0, t: 1.0, ..f }, 0.4, v(0.0, 0.9, -7.0)),
        BossKind::BalloonDog => posed(kind, &Fight { phase: 1, step: Step::Rest, at: 0, t: 3.6, extra: 6.0, ..f }, 0.4, v(0.0, 0.9, -7.0)),
        _ => posed(kind, &Fight { step: Step::Strike, at: 0, t: 0.6, ..f }, 0.4, v(0.0, 0.9, -7.0)),
    }
}

/// The moments of its fights that a sheet hangs side by side: which phase, which of its moves,
/// which step, and how far through that.
pub fn moments(kind: BossKind) -> Vec<Fight> {
    use Step::*;
    if kind == BossKind::TheHand {
        return glove::moments();
    }
    let list: &[(u8, u8, Step, f32)] = match kind {
        BossKind::HollowCosmonaut => &[
            (0, 1, Warn, 0.05), (0, 1, Warn, 0.45), (0, 1, Warn, 0.99), (0, 6, Strike, 0.65), (0, 13, Warn, 0.95), (0, 13, Strike, 0.05),
            (1, 0, Enter, 0.36), (1, 0, Enter, 0.58), (1, 0, Strike, 0.30), (2, 0, Warn, 0.50), (2, 0, Warn, 0.97), (2, 0, Strike, 0.85),
            (3, 0, Warn, 0.42), (3, 0, Warn, 0.68), (3, 1, Strike, 0.0), (3, 2, Strike, 0.32), (3, 2, Strike, 0.44), (3, 2, Strike, 0.80),
        ],
        BossKind::WelcomeCommittee => &[
            (0, 0, Enter, 0.40), (0, 0, Strike, 0.30), (0, 1, Warn, 0.75), (0, 1, Warn, 0.95), (0, 1, Strike, 0.20), (0, 2, Warn, 0.75),
            (0, 5, Warn, 0.75), (0, 5, Strike, 0.12), (0, 5, Rest, 0.40), (1, 0, Enter, 0.33), (1, 0, Enter, 0.80), (1, 0, Strike, 0.50),
            (1, 1, Warn, 0.50), (1, 1, Warn, 0.95), (1, 1, Strike, 0.30),
        ],
        BossKind::Prospector9 => &[
            (0, 0, Enter, 0.55), (0, 0, Strike, 0.20), (0, 0, Strike, 0.60), (0, 1, Warn, 0.30), (0, 1, Warn, 0.70), (0, 2, Strike, 0.60),
            (0, 2, Rest, 0.08), (0, 2, Rest, 0.55), (1, 0, Enter, 0.50), (1, 0, Rest, 0.40),
        ],
        BossKind::PartyLine => &[
            (0, 0, Enter, 0.90), (0, 0, Warn, 0.30), (0, 0, Warn, 0.95), (0, 0, Strike, 0.03), (0, 0, Strike, 0.60), (0, 1, Strike, 0.60),
            (0, 2, Warn, 0.90), (0, 2, Strike, 0.80), (0, 2, Rest, 0.12), (0, 3, Strike, 0.30),
        ],
        BossKind::Ballerina => &[
            (0, 0, Warn, 0.20), (0, 0, Strike, 0.40), (0, 1, Warn, 0.12), (0, 1, Warn, 0.80), (0, 2, Warn, 0.15), (0, 2, Warn, 0.55),
            (0, 2, Warn, 0.90), (0, 2, Rest, 0.03), (0, 2, Rest, 0.60), (0, 3, Strike, 0.50), (1, 0, Enter, 0.45),
        ],
        BossKind::TheJack => &[
            (0, 0, Enter, 0.08), (0, 0, Enter, 0.60), (0, 0, Warn, 0.04), (0, 0, Warn, 0.30), (0, 0, Warn, 0.97), (0, 0, Strike, 0.60),
            (0, 0, Rest, 0.40), (0, 0, Rest, 0.94), (1, 0, Enter, 0.22), (1, 0, Warn, 0.17), (1, 1, Warn, 0.95), (1, 1, Strike, 0.60),
        ],
        BossKind::BalloonDog => &[
            (0, 0, Enter, 0.36), (0, 0, Enter, 0.99), (0, 0, Warn, 0.14), (0, 0, Warn, 0.55), (0, 0, Strike, 0.90), (0, 3, Strike, 0.40),
            (0, 3, Rest, 0.40), (0, 12, Warn, 0.95), (1, 0, Enter, 0.40), (1, 0, Warn, 0.90), (1, 0, Strike, 0.30), (1, 0, Rest, 0.80),
        ],
        _ => &[],
    };
    list.iter()
        .map(|(phase, at, step, through)| {
            let mut f = Fight { phase: *phase, at: *at, step: *step, extra: 1.0, ..Fight::new(Vec3::Y, Vec3::NEG_Z) };
            let whole = f.whole(kind);
            f.t = if whole >= FOREVER { 3.0 } else { whole * through };
            f.n = *at;
            f
        })
        .collect()
}

// ─── in the game ────────────────────────────────────────────────────────────

/// On a boss that is made of pieces: which they are, and what does not follow from its fight alone.
#[derive(Component)]
pub struct Rig {
    pieces: Vec<Entity>,
    blend: Blend,
    /// How far its drill or its key has turned.
    spin: f32,
    /// Where its feet have been, the latest first (world space).
    trail: VecDeque<Vec3>,
    room: Vec<Bulk>,
    /// The cloth of it: which piece, and how it lay before anybody bent it.
    cloth: Vec<Bolt>,
}

/// The room a piece takes up, in its own metres: a stick of so much either way from its middle, and so
/// thick (a telephone box is not a ball); and how much of the piece there is while it stands between
/// somebody and his own man (`clear`).
struct Bulk {
    mid: Vec3,
    arm: Vec3,
    thick: f32,
    now: f32,
}

impl Bulk {
    fn of(mesh: Option<&Mesh>, size: f32) -> Bulk {
        let Some(Float32x3(p)) = mesh.and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION)) else { return Bulk { mid: Vec3::ZERO, arm: Vec3::ZERO, thick: 0.0, now: 1.0 } };
        let (lo, hi) = p.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p))));
        let half = (hi - lo) * 0.5 * size;
        let axis = if half.x >= half.y.max(half.z) { Vec3::X } else if half.y >= half.z { Vec3::Y } else { Vec3::Z };
        let long = half.dot(axis);
        let thick = (half - axis * long).max_element() * 1.05;
        Bulk { mid: (lo + hi) * 0.5 * size, arm: axis * (long - thick).max(0.0), thick, now: 1.0 }
    }
}

/// How far it is from one stick to another: from `a` to `b`, and from `p` to `q`.
fn apart((a, b): (Vec3, Vec3), (p, q): (Vec3, Vec3)) -> f32 {
    let (u, v, w) = (b - a, q - p, a - p);
    let (uu, uv, vv, uw, vw) = (u.dot(u), u.dot(v), v.dot(v), u.dot(w), v.dot(w));
    let (den, on) = (uu * vv - uv * uv, |k: f32| k.clamp(0.0, 1.0));
    let mut s = if den > 1e-5 { on((uv * vw - vv * uw) / den) } else { 0.0 };
    let t = on((uv * s + vw) / vv.max(1e-5));
    s = on((uv * t - uw) / uu.max(1e-5));
    (a + u * s).distance(p + v * t)
}

struct Bolt {
    piece: usize,
    mesh: Handle<Mesh>,
    pos: Vec<Vec3>,
    nrm: Vec<Vec3>,
}

/// Somebody has come who has to be put together: his pieces are made fast to him, and the body he
/// is known by (`EnemyAssets::boss_meshes`) is put away until there is only that left of him.
pub fn dress(mut commands: Commands, assets: Option<Res<EnemyAssets>>, mut meshes: ResMut<Assets<Mesh>>, q: Query<(Entity, &Boss), Added<Boss>>) {
    let Some(assets) = assets else { return };
    for (id, b) in q.iter().filter(|(_, b)| has(b.kind)) {
        let Some(of) = assets.rig_meshes.get(&b.kind) else { continue };
        let mut cloth = Vec::new();
        let mut pieces = Vec::new();
        let size = b.kind.def().scale;
        let room = of.iter().map(|m| Bulk::of(meshes.get(m), size)).collect();
        for (i, mesh) in of.iter().enumerate() {
            let mut mesh = mesh.clone();
            if b.kind == BossKind::WelcomeCommittee && i != nylon::FAN {
                let Some(own) = meshes.get(&mesh).cloned() else { continue };
                let read = |a| match own.attribute(a) {
                    Some(Float32x3(p)) => p.iter().map(|p| Vec3::from(*p)).collect(),
                    _ => Vec::new(),
                };
                let (pos, nrm) = (read(Mesh::ATTRIBUTE_POSITION), read(Mesh::ATTRIBUTE_NORMAL));
                mesh = meshes.add(own);
                cloth.push(Bolt { piece: i, mesh: mesh.clone(), pos, nrm });
            }
            let mut piece = commands.spawn((Mesh3d(mesh), MeshMaterial3d(assets.horde_mat.clone()), MeshTag(0), Transform::default(), Visibility::Visible, NoFrustumCulling, ChildOf(id)));
            let thin = match b.kind {
                // (three sheets of it a hand's breadth apart: they would shade each other in stripes)
                BossKind::Ballerina => i == china::SKIRT,
                // (light goes through nylon. And what the shadow map makes of the dark side of anything
                // that round and that tall is a knitting pattern)
                BossKind::WelcomeCommittee => i != nylon::FAN,
                _ => false,
            };
            if thin {
                piece.insert(NotShadowReceiver);
            }
            pieces.push(piece.id());
        }
        commands.entity(id).insert((Rig { pieces, blend: Blend::default(), spin: 0.0, trail: VecDeque::new(), cloth, room }, Visibility::Hidden));
    }
}

/// How long a pose takes to become the next one.
const LETS_GO: f32 = 0.34;

/// Every frame, after everybody has been placed and has his tag: where each piece is.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn assemble(
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    eye: Query<&GlobalTransform, With<crate::player::PlayerRig>>,
    here: Query<&Player>,
    there: Query<&crate::remote::RemoteAstronaut>,
    mut q: Query<(&Enemy, &Boss, &Fight, &Transform, &MeshTag, &mut Rig)>,
    mut kids: Query<(&mut Transform, &mut MeshTag, &mut Visibility), (Without<Enemy>, Without<Player>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    tips: Query<(&Enemy, &Part), With<hand::Tip>>,
) {
    let Some(planet) = planet else { return };
    let _clock = probe::stopwatch("rig", !q.is_empty());
    let dt = time.delta_secs();
    for (e, b, f, tf, tag, mut rig) in &mut q {
        let kind = b.kind;
        let size = kind.def().scale;
        if kind == BossKind::TheHand {
            glove::hang(&mut rig, e, f, tf, tag, &planet, time.elapsed_secs_wrapped(), dt, tips.iter().map(|(e, p)| (p.idx as usize, e.flash)), &mut kids);
            continue;
        }
        // (its own space is in metres, and stands on the ground)
        let feet = tf.translation - tf.rotation * Vec3::Y * 0.6 * size;
        let back = tf.rotation.inverse();
        let from = |p: Vec3| back * (p - feet);
        let up = e.dir;
        let man = here
            .iter()
            .map(|p| planet.surface_point(p.dir) + p.dir * (p.height + 0.9))
            .chain(there.iter().map(|r| planet.surface_point(r.dir) + r.dir * 0.9))
            .min_by(|a, b| a.distance_squared(feet).total_cmp(&b.distance_squared(feet)))
            .map_or(v(0.0, 0.9, -12.0), from);
        let floor = |p: Vec3| {
            let on = (feet + tf.rotation * p).normalize_or(up);
            let q = from(planet.surface_point(on));
            // (never so far off that he does the splits over a crater)
            v(p.x, q.y.clamp(-0.9, 0.9), p.z)
        };
        let spins = match kind {
            BossKind::Prospector9 => nine::turns(f),
            BossKind::Ballerina => doll::turns(f),
            BossKind::TheJack => jack::turns(f),
            _ => 0.0,
        };
        rig.spin = (rig.spin + spins * dt) % 1000.0;
        if rig.trail.front().is_none_or(|p| p.distance(feet) > 0.25) {
            rig.trail.push_front(feet);
            rig.trail.truncate(48);
        }
        let on = |dir: Vec3| from(planet.surface_point(dir.normalize_or(up)) + dir * 0.9);
        let look = Look {
            now: time.elapsed_secs_wrapped(),
            hp: e.hp / e.max_hp.max(1.0),
            flinch: e.flash,
            gait: e.stride / TAU,
            man,
            aim: on(f.aim),
            floor: &floor,
            spin: rig.spin,
            radius: planet.surface(up),
        };
        let trail: VecDeque<Vec3> = if kind == BossKind::WelcomeCommittee { rig.trail.iter().map(|p| from(*p)).collect() } else { VecDeque::new() };
        let want = stance(kind, f, &look, &trail);
        // (what follows the ground he covered is where it is: there is nothing to ease)
        let secs = if kind == BossKind::HollowCosmonaut && f.step == Step::Enter { 0.8 } else { LETS_GO };
        let now = rig.blend.settle(want, f.stamp(), secs, dt);
        let mut figure = solve(kind, f, &look, &now);
        let away = hidden(kind, f, &planet);
        let hat = if kind == BossKind::Prospector9 { nine::afloat(f, look.now) } else { None };
        if let (Some((on, high, lies)), Some(x)) = (hat, figure.pieces.get_mut(digger::HAT)) {
            x.at = Transform::from_translation(from(planet.surface_point(on) + on * high)).with_rotation(back * sphere::frame_quat(on, flat(f.way, on)) * lies);
        }
        // Nobody stands in front of the lens: whatever of him is between it and the man it is
        // on gets out of the way (`give_room` in horde.wgsl is this for the others). His legs one
        // by one; the rest of him all together, or there would be a head up there with an arm.
        let sight = eye.single().ok().zip(here.iter().next()).map(|(eye, me)| {
            let (a, b) = (from(eye.translation()), from(planet.surface_point(me.dir) + me.dir * (me.height + 1.0)));
            (a, b - (b - a).normalize_or_zero() * 1.2)
        });
        let clear = |p: Vec3, q: Vec3, r: f32| sight.map_or(1.0, |line| ease((apart(line, (p, q)) - r) / 0.9));
        // (and what is flat, and as wide as a room, is in the way where one would have to look through
        // it: whoever stands at the hem of her skirt still sees whose it is)
        let through = |p: Vec3, r: f32| {
            sight.map_or(1.0, |(a, b)| {
                let k = (p.y - a.y) / (b.y - a.y);
                if (0.0..1.0).contains(&k) { ease(((a.lerp(b, k) - p).with_y(0.0).length() - r) / 0.9) } else { 1.0 }
            })
        };
        let rig = &mut *rig;
        let mut free: Vec<f32> = rig
            .room
            .iter()
            .zip(&figure.pieces)
            .enumerate()
            .map(|(i, (it, x))| {
                if kind == BossKind::Ballerina && i == china::SKIRT {
                    through(x.at.transform_point(it.mid), it.thick * x.at.scale.x)
                } else {
                    clear(x.at.transform_point(it.mid - it.arm), x.at.transform_point(it.mid + it.arm), it.thick)
                }
            })
            .collect();
        let trunk = free.iter().enumerate().filter(|(i, _)| holds(kind, *i) == Holds::Trunk).map(|(_, k)| *k).fold(1.0, f32::min);
        for (i, k) in free.iter_mut().enumerate().filter(|(i, _)| holds(kind, *i) != Holds::Leg) {
            *k = if holds(kind, i) == Holds::Trunk { trunk } else { k.min(trunk) };
        }
        for (it, k) in rig.room.iter_mut().zip(free) {
            it.now += (k - it.now) * (1.0 - (-9.0 * dt).exp());
        }
        for (i, piece) in rig.pieces.iter().enumerate() {
            let (Some(x), Ok((mut t, mut g, mut seen))) = (figure.pieces.get(i), kids.get_mut(*piece)) else { continue };
            let gone = away && !(hat.is_some() && i == digger::HAT);
            seen.set_if_neq(if gone { Visibility::Hidden } else { Visibility::Visible });
            // (cloth is drawn in where it is in the way, and nowhere else)
            let (c, k) = if figure.cloth.is_some() && i != nylon::FAN { (Vec3::ZERO, 1.0) } else { (rig.room[i].mid, rig.room[i].now) };
            let mid = x.at.transform_point(c);
            *t = Transform { translation: (mid + (x.at.translation - mid) * k) / size - Vec3::Y * 0.6, rotation: x.at.rotation, scale: (x.at.scale * k).max(Vec3::splat(0.001)) };
            let own = said(tag.0, x);
            if g.0 != own {
                g.0 = own;
            }
        }
        if let Some(cloth) = &figure.cloth {
            for bolt in &rig.cloth {
                let Some(mesh) = meshes.get_mut(&bolt.mesh) else { continue };
                let arms = bolt.piece == nylon::ARMS;
                let thin: Vec<f32> = (0..=20).map(|i| cloth.spine(arms, i as f32 / 20.0)).map(|(p, q)| 0.12 + 0.88 * clear(p, p, 0.8).min(clear(q, q, 0.8))).collect();
                let bent: Vec<(Vec3, Quat)> = bolt
                    .pos
                    .iter()
                    .map(|p| {
                        let p = *p * size;
                        let k = (p.y / cloth.long(arms) * 20.0).clamp(0.0, 19.99);
                        let k = thin[k as usize] + (thin[k as usize + 1] - thin[k as usize]) * k.fract();
                        let x0 = if arms { 10.0 * p.x.signum() } else { 0.0 };
                        cloth.bend(arms, v(x0 + (p.x - x0) * k, p.y, p.z * k))
                    })
                    .collect();
                if let Some(Float32x3(p)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
                    for (p, (at, _)) in p.iter_mut().zip(&bent) {
                        *p = (*at / size).to_array();
                    }
                }
                if let Some(Float32x3(n)) = mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL) {
                    for ((n, (_, q)), was) in n.iter_mut().zip(&bent).zip(&bolt.nrm) {
                        *n = (*q * *was).to_array();
                    }
                }
            }
        }
    }
}

/// Where on the piece that carries it his lamp shines.
fn shines(lamp: &Transform) -> Vec3 {
    lamp.transform_point(v(0.0, 0.0, -0.3))
}

/// Somebody has put his lamp on. It gets no smaller while he does: that is how one still sees
/// where he is, on the way up and among all the others.
pub fn his_lamp(
    time: Res<Time>,
    mut bits: ResMut<crate::bits::Bits>,
    q: Query<(&Boss, &Fight, &Transform, &Rig)>,
    there: Query<(&crate::orbit::Guest, &Transform), Without<hand::farewell::WavesOn>>,
    pieces: Query<&Transform, Without<Boss>>,
) {
    use super::cosmonaut::{since_answered, LAMP, LEAVES, LIFTS};
    let going = q.iter().filter(|(b, ..)| b.kind == BossKind::HollowCosmonaut).filter_map(|(_, f, tf, rig)| {
        let t = since_answered(f).filter(|t| *t > LAMP)?;
        let lamp = rig.pieces.get(hollow::LAMP).and_then(|p| pieces.get(*p).ok())?;
        Some((tf.transform_point(shines(lamp)), (1.5 + 3.5 * ease((t - LIFTS) / (LEAVES - LIFTS))) * ease((t - LAMP) / 0.5)))
    });
    let breath = if bits.calm { 1.0 } else { 1.0 + 0.10 * (time.elapsed_secs() * 1.3).sin() };
    for (at, size) in going.chain(there.iter().map(|(g, tf)| (tf.transform_point(g.lamp), 5.0))) {
        bits.add(crate::bits::Bit::new(crate::bits::Shape::Glint, at, at.normalize_or(Vec3::Y), size * breath, 1.0, v(3.0, 1.9, 0.75)).held());
    }
}

/// Every machine: he is up there. What he is made of stays, when whoever he was in the fight is
/// gone, with his lamp on and his arms out, for as long as there is this world. (And so is the Hand, and
/// waves.)
pub fn into_the_ring(
    mut commands: Commands,
    planet: Option<Res<CurrentPlanet>>,
    orbit: Option<Res<crate::orbit::Orbit>>,
    q: Query<(Entity, &Boss, &Fight, &Transform, &Rig)>,
    pieces: Query<&Transform, Without<Boss>>,
    time: Res<Time>,
) {
    let (Some(planet), Some(orbit)) = (planet, orbit) else { return };
    for (id, b, f, tf, rig) in &q {
        if f.is(b.kind, Does::Farewell, Step::Rest) {
            let hand = hand::pose(f, f.mark, time.elapsed_secs_wrapped(), planet.radius, &|d| planet.surface(d));
            let on = Transform::from_translation(hand.at);
            let stays = hand::farewell::WavesOn { pieces: rig.pieces.clone(), up: f.spot, since: 0.0 };
            let it = commands.spawn((orbit.receive(hand.at, Vec3::ZERO, planet.radius), stays, on, Visibility::Inherited, crate::planet::StageScoped, crate::planet::Keepsake)).id();
            commands.entity(it).add_children(&rig.pieces);
            commands.entity(id).remove::<Rig>();
            continue;
        }
        if b.kind != BossKind::HollowCosmonaut || !f.is(b.kind, Does::Leave, Step::Rest) {
            continue;
        }
        let lamp = rig.pieces.get(hollow::LAMP).and_then(|p| pieces.get(*p).ok()).map_or(Vec3::Y, shines);
        let him = commands.spawn((orbit.receive(tf.translation, lamp, planet.radius), *tf, Visibility::Inherited, crate::planet::StageScoped, crate::planet::Keepsake)).id();
        commands.entity(him).add_children(&rig.pieces);
        commands.entity(id).remove::<Rig>();
    }
}

/// What of a body holds what: what it stands on, the bulk of it, and what hangs from that.
#[derive(Clone, Copy, PartialEq)]
enum Holds {
    Leg,
    Trunk,
    Arm,
}

fn holds(kind: BossKind, piece: usize) -> Holds {
    match kind {
        BossKind::HollowCosmonaut => match piece {
            i if hollow::THIGH.contains(&i) || hollow::SHIN.contains(&i) || hollow::BOOT.contains(&i) => Holds::Leg,
            hollow::HIPS | hollow::CHEST | hollow::HEAD => Holds::Trunk,
            _ => Holds::Arm,
        },
        BossKind::WelcomeCommittee => Holds::Leg,
        BossKind::Prospector9 => match piece {
            digger::TRACKS => Holds::Leg,
            digger::HULL => Holds::Trunk,
            _ => Holds::Arm,
        },
        // (it holds its receiver out to him: that is no reason to be gone)
        BossKind::PartyLine if piece != kiosk::BOX => Holds::Arm,
        BossKind::TheJack => jack::holds(piece),
        BossKind::BalloonDog => balloon::holds(piece),
        BossKind::Ballerina => match piece {
            china::LEG => Holds::Leg,
            china::BODICE | china::HEAD => Holds::Trunk,
            _ => Holds::Arm,
        },
        _ => Holds::Trunk,
    }
}

/// A piece of cloth the way it lies, for whoever wants it only once.
pub fn bent(mesh: &Mesh, size: f32, cloth: &Cloth, piece: usize) -> Mesh {
    let mut mesh = mesh.clone();
    let Some(Float32x3(p)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) else { return mesh };
    let turns: Vec<Quat> = p
        .iter_mut()
        .map(|p| {
            let (at, q) = cloth.bend(piece == nylon::ARMS, Vec3::from(*p) * size);
            *p = (at / size).to_array();
            q
        })
        .collect();
    if let Some(Float32x3(n)) = mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL) {
        n.iter_mut().zip(turns).for_each(|(n, q)| *n = (q * Vec3::from(*n)).to_array());
    }
    mesh
}

/// Its owner's tag, with what a piece says for itself in the bits where a crowd's seed is.
pub fn said(tag: u32, x: &Xf) -> u32 {
    const OWN: u32 = 7 << 24 | 1 << 27 | 15 << 28;
    let own = (x.own.clamp(0.0, 1.0) * 127.0).round() as u32;
    let tag = tag & !OWN | (own & 7) << 24 | (own >> 3) << 28;
    match x.beat {
        Some(b) => tag & !127 | (b.rem_euclid(1.0) * 128.0) as u32 & 127,
        None => tag,
    }
}

/// Rules-check: every moment of every one of them can be put together, and none of it comes apart.
pub fn self_check() -> Result<(), String> {
    for kind in BossKind::ALL.into_iter().filter(|k| has(*k)) {
        let name = kind.def().name;
        for f in moments(kind) {
            let fig = posed(kind, &f, 1.3, v(1.0, 0.9, -8.0));
            if fig.pieces.iter().any(|x| !x.at.translation.is_finite() || !x.at.rotation.is_finite() || !x.at.scale.is_finite()) {
                return Err(format!("{name} is nowhere at {:?} of {:?}", f.step, f.does(kind)));
            }
        }
    }
    // his boots are flat on the ground, where they were painted, on the frame they land
    let kind = BossKind::HollowCosmonaut;
    for n in [1u8, 2] {
        let mut f = Fight { step: Step::Warn, at: 1, extra: n as f32, ..Fight::new(Vec3::Y, Vec3::NEG_Z) };
        f.t = f.whole(kind) - 0.001;
        let (side, i) = if cosmonaut::foot(&f) > 0.0 { (1.0, 1) } else { (-1.0, 0) };
        let p = posed(kind, &f, 0.0, Vec3::ZERO).pieces[hollow::BOOT[i]].at.translation;
        let want = v(side * cosmonaut::HIP, hollow::LEG.2, -cosmonaut::STRIDE * 0.5);
        if p.distance(want) > 0.06 {
            return Err(format!("his boot comes down at {p:.2} and not at {want:.2}"));
        }
    }
    Ok(())
}
