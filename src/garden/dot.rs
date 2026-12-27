//! DOT. She has been a voice until now, so everybody knows her already, and this is only the rest of
//! her: small, a cardigan that has been mended, a bun with a pencil in it, headphones out of
//! somebody's flying hat, and two round glasses. Whoever looks at her sees himself in them, twice.
//!
//! She is seen from behind first, and her hands do the talking. What she does is a pure function of
//! the evening ([`pose`]), so every window on every machine shows the same woman.
//!
//! In her own frame she stands on y = 0 and looks along +Z. She is 1.28 m high with the bun.

use super::evening::{self as ev, smooth, Act, Evening};
use super::place;
use crate::meshkit::{at, tone, MeshData};
use crate::milo;
use crate::scenery::kit::*;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const SKIN: Color = Color::srgb(0.80, 0.56, 0.40);
const HAIR: Color = Color::srgb(0.90, 0.90, 0.95);
const KNIT: Color = Color::srgb(0.96, 0.70, 0.26);
const DRESS: Color = Color::srgb(0.34, 0.42, 0.70);
const TEAL: Color = Color::srgb(0.24, 0.70, 0.62);
const GOLD: Color = Color::srgb(0.93, 0.74, 0.32);
const INK: Color = Color::srgb(0.13, 0.12, 0.20);

/// Where her head sits on her, sitting down, and how much higher when she stands.
const NECK: Vec3 = Vec3::new(0.0, 0.80, 0.03);
const STANDS: f32 = 0.10;
const SHOULDER: Vec3 = Vec3::new(0.165, 0.735, 0.01);
/// Shoulder to elbow, elbow to wrist.
const ARM: (f32, f32) = (0.215, 0.215);
/// A lens, from the neck (her left; the other is its mirror), and its size.
const LENS: Vec3 = Vec3::new(0.090, 0.180, 0.186);
const LENS_R: f32 = 0.078;

/// What moves on her.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// Hip to neck, with the dress.
    Body,
    Head,
    /// The mouth shut, open, and round.
    Mouth(usize),
    /// What is in her glasses.
    Mirror(usize),
    Eye(usize),
    Lid(usize),
    Brow(usize),
    Upper(usize),
    Fore(usize),
    Hand(usize),
}

/// Where everything of hers is, this moment.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// In the house (`place`).
    pub at: Vec3,
    pub yaw: f32,
    /// How far up off the stool she is, 0 to 1; how far she leans (forward, to her left).
    pub up: f32,
    pub lean: Vec2,
    /// Her head: to her left, up, over to one side.
    pub head: Vec3,
    /// Where each wrist is, in her own frame, and which way its palm and its fingers go.
    pub hand: [Hand; 2],
    /// Eyebrows, metres up from where they are; and how open her eyes are.
    pub brow: f32,
    pub eyes: f32,
    /// How much of an astronaut there is in her glasses.
    pub mirror: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Hand {
    pub at: Vec3,
    /// Fingers along this, back of the hand toward that.
    pub along: Vec3,
    pub back: Vec3,
}

const fn hand(at: Vec3, along: Vec3, back: Vec3) -> Hand {
    Hand { at, along, back }
}

impl Hand {
    fn mix(self, o: Hand, k: f32) -> Hand {
        Hand { at: self.at.lerp(o.at, k), along: self.along.lerp(o.along, k).normalize_or(o.along), back: self.back.lerp(o.back, k).normalize_or(o.back) }
    }
    fn mirrored(self) -> Hand {
        let m = Vec3::new(-1.0, 1.0, 1.0);
        Hand { at: self.at * m, along: self.along * m, back: self.back * m }
    }
}

impl Pose {
    pub fn mix(self, o: Pose, k: f32) -> Pose {
        let f = |a: f32, b: f32| a + (b - a) * k;
        Pose {
            at: self.at.lerp(o.at, k),
            yaw: f(self.yaw, o.yaw),
            up: f(self.up, o.up),
            lean: self.lean.lerp(o.lean, k),
            head: self.head.lerp(o.head, k),
            hand: [self.hand[0].mix(o.hand[0], k), self.hand[1].mix(o.hand[1], k)],
            brow: f(self.brow, o.brow),
            eyes: f(self.eyes, o.eyes),
            mirror: f(self.mirror, o.mirror),
        }
    }
}

/// Where her stool stands, and where she stands at the window.
const STOOL: Vec3 = Vec3::new(2.30, place::FLOOR, -1.78);
const SILL: Vec3 = Vec3::new(2.40, place::FLOOR, -0.62);
/// Facing the table is facing away from the garden.
const AWAY: f32 = PI;

/// Bent over the microphone. `t` is any clock: she fiddles, she writes something down, she listens.
fn works(t: f32) -> Pose {
    let write = (t * 0.21).sin() > 0.25;
    let jot = if write { Vec3::new(0.012 * (t * 11.0).sin(), 0.0, 0.010 * (t * 7.3).cos()) } else { Vec3::ZERO };
    let nod = 0.03 * (t * 0.9).sin();
    Pose {
        at: STOOL,
        yaw: AWAY,
        up: 0.0,
        lean: Vec2::new(0.30 + 0.02 * (t * 0.7).sin(), 0.05 * (t * 0.31).sin()),
        head: Vec3::new(0.10 * (t * 0.37).sin(), -0.16 + nod, 0.05 * (t * 0.23).sin()),
        hand: [
            // (her left holds one side of the headphones when she listens hard, or lies on the table)
            if (t * 0.21).sin() < -0.55 { hand(Vec3::new(0.245, 0.96, 0.16), Vec3::new(-0.3, 0.8, 0.1), Vec3::new(1.0, 0.1, 0.0)) } else { hand(Vec3::new(0.20, 0.60, 0.40), Vec3::new(-0.35, 0.0, 1.0), Vec3::Y) },
            hand(Vec3::new(-0.15, 0.62, 0.42) + jot, Vec3::new(0.35, -0.25, 1.0), Vec3::new(-0.3, 1.0, 0.0)),
        ],
        brow: 0.0,
        eyes: 1.0,
        mirror: 1.0,
    }
}

/// On the sill, on her elbows, out in the evening.
fn leans_out(t: f32) -> Pose {
    Pose {
        at: SILL,
        yaw: 0.0,
        up: 1.0,
        lean: Vec2::new(0.42, 0.03 * (t * 0.27).sin()),
        head: Vec3::new(0.22 * (t * 0.19).sin(), 0.16 + 0.02 * (t * 0.8).sin(), 0.06 * (t * 0.23).sin()),
        hand: [hand(Vec3::new(0.10, 0.76, 0.54), Vec3::new(-1.0, 0.05, 0.15), Vec3::Y), hand(Vec3::new(-0.10, 0.785, 0.53), Vec3::new(1.0, 0.02, 0.1), Vec3::Y)],
        brow: 0.006,
        eyes: 1.0,
        mirror: 0.0,
    }
}

/// What she does, `clock` being anybody's.
pub fn pose(e: &Evening, clock: f32) -> Pose {
    if e.act == Act::Walk {
        return works(clock);
    }
    let t = if e.act == Act::Window { e.t } else { ev::FREE + 9.0 };
    let mut p = works(clock);
    // ---- the hand goes out behind her and pats the air: that of a woman who has said this a
    // hundred times today to somebody in a glass box
    let pat = smooth(ev::YES_YES - 0.55, ev::YES_YES + 0.05, t);
    if pat > 0.0 {
        let going = 1.0 - smooth(ev::STOPS - 0.05, ev::STOPS + 0.04, t);
        let beat = (((t - ev::YES_YES) * 1.75).fract() * TAU).cos();
        // (it lies open on the air where a small head would be, and does not go there any more)
        let out = hand(Vec3::new(-0.36, 0.70 + 0.035 * beat * going, -0.30), Vec3::new(-0.35, 0.10 - 0.16 * beat * going, -1.0), Vec3::new(0.0, 1.0, 0.12));
        p.hand[1] = p.hand[1].mix(out, pat);
        p.lean = p.lean.lerp(Vec2::new(0.24, 0.0), pat);
        // still talking to the table
        p.head = p.head.lerp(Vec3::new(-0.10, -0.12, 0.05), pat);
        // and then she is not
        let still = smooth(ev::STOPS, ev::STOPS + 0.35, t);
        p.head = p.head.lerp(Vec3::new(0.0, 0.03, 0.0), still);
        p.lean = p.lean.lerp(Vec2::new(0.10, 0.0), still);
        p.hand[0] = p.hand[0].mix(hand(Vec3::new(0.20, 0.60, 0.40), Vec3::new(-0.35, 0.0, 1.0), Vec3::Y), still);
        // the fingers close, slowly, on what is not there
        let gone = smooth(ev::TUESDAY + 0.7, ev::TUESDAY + 2.0, t);
        p.hand[1] = p.hand[1].mix(hand(Vec3::new(-0.27, 0.60, -0.02), Vec3::new(0.2, -0.5, -0.7), Vec3::new(-0.6, 0.5, 0.0)), gone);
        p.head.y -= 0.16 * gone;
    }
    // ---- she turns round, on the stool, which is that sort of stool
    let turn = smooth(ev::TURNS.0, ev::TURNS.1, t);
    if turn > 0.0 {
        // (her head first)
        let ahead = smooth(ev::TURNS.0 - 0.25, ev::TURNS.0 + 0.75, t);
        let lap = Pose {
            at: STOOL,
            yaw: 0.0,
            up: 0.0,
            lean: Vec2::new(0.06, 0.0),
            head: Vec3::new(0.0, 0.05, 0.0),
            hand: [hand(Vec3::new(0.10, 0.545, 0.24), Vec3::new(-0.8, -0.1, 0.5), Vec3::new(0.2, 1.0, 0.1)), hand(Vec3::new(-0.10, 0.56, 0.25), Vec3::new(0.8, -0.1, 0.5), Vec3::new(-0.2, 1.0, 0.1))],
            brow: 0.018 * smooth(ev::TURNS.1, ev::TURNS.1 + 0.3, t),
            eyes: 1.0,
            mirror: 1.0,
        };
        p = p.mix(lap, turn);
        p.head.x += 1.05 * (ahead - turn);
        // "...You're early.": it goes a little to one side, and a hand goes to her cheek
        let early = smooth(ev::EARLY - 0.35, ev::EARLY + 0.5, t);
        p.head = p.head.lerp(Vec3::new(0.06, 0.02, -0.15), early);
        p.hand[1] = p.hand[1].mix(hand(Vec3::new(-0.115, 0.865, 0.225), Vec3::new(0.25, 0.9, 0.05), Vec3::new(-0.4, 0.0, 1.0)), early);
        p.brow += 0.010 * early;
    }
    // ---- up, over to the window, and up with that
    let rises = smooth(ev::RISES.0, ev::RISES.1, t);
    if rises > 0.0 {
        let push = smooth(ev::SASH.0, ev::SASH.1, t);
        let high = 0.70 + 0.30 * push;
        let at_it = Pose {
            at: SILL,
            yaw: 0.0,
            up: 1.0,
            lean: Vec2::new(0.10 + 0.06 * push, 0.0),
            head: Vec3::new(0.0, 0.10, 0.0),
            hand: [hand(Vec3::new(0.20, high, 0.36), Vec3::new(0.0, 1.0, 0.25), Vec3::new(0.1, -0.2, -1.0)), hand(Vec3::new(-0.20, high, 0.36), Vec3::new(0.0, 1.0, 0.25), Vec3::new(-0.1, -0.2, -1.0))],
            brow: 0.008,
            eyes: 1.0,
            mirror: 1.0 - smooth(ev::SASH.0 + 0.1, ev::SASH.1, t),
        };
        p = p.mix(at_it, rises);
        // two steps, and she is not tall
        p.at.y += 0.035 * ((rises * PI * 2.0).sin().abs()) * (1.0 - push);
        let out = smooth(ev::SASH.1 + 0.05, ev::NOT_HERE + 0.3, t);
        let mut o = leans_out(clock);
        // "He went to meet you.": over the hill, that way. Or that way
        let that_way = smooth(ev::NOT_HERE + 0.9, ev::NOT_HERE + 1.5, t) - smooth(ev::NOT_HERE + 2.6, ev::NOT_HERE + 3.2, t);
        o.hand[1] = o.hand[1].mix(hand(Vec3::new(-0.38, 0.96, 0.44), Vec3::new(-0.55, 0.45, 0.8), Vec3::new(-0.3, 0.9, -0.2)), that_way);
        o.head.x -= 0.30 * that_way;
        // "I told him it's a long way.": her hands say how long
        let long = smooth(ev::LONG_WAY + 0.5, ev::LONG_WAY + 1.2, t) - smooth(ev::LONG_WAY + 2.3, ev::LONG_WAY + 2.9, t);
        let apart = hand(Vec3::new(0.30, 0.90, 0.46), Vec3::new(0.05, 0.5, 0.9), Vec3::new(1.0, 0.1, 0.0));
        o.hand = [o.hand[0].mix(apart, long), o.hand[1].mix(apart.mirrored(), long)];
        o.brow += 0.012 * long;
        // "He packed a strawberry.": and how big that was
        let big = smooth(ev::PACKED + 0.3, ev::PACKED + 0.9, t) - smooth(ev::PACKED + 2.3, ev::PACKED + 2.9, t);
        let round = hand(Vec3::new(0.075, 0.93, 0.47), Vec3::new(-0.25, 0.65, 0.75), Vec3::new(1.0, 0.15, 0.1));
        o.hand = [o.hand[0].mix(round, big), o.hand[1].mix(round.mirrored(), big)];
        o.head.z += 0.13 * big;
        p = p.mix(o, out);
    }
    // ---- and later, from the window, over the grass: one hand up, go on, go on
    if e.act == Act::Lies {
        for when in [ev::A_MINUTE, ev::ANOTHER] {
            let k = smooth(when - 0.3, when + 0.4, e.t) - smooth(when + 1.9, when + 2.6, e.t);
            p.hand[1] = p.hand[1].mix(hand(Vec3::new(-0.24, 1.00, 0.46), Vec3::new(-0.1, 1.0, 0.25 + 0.2 * (e.t * 5.0).sin()), Vec3::new(0.0, 0.2, -1.0)), k);
        }
    }
    p
}

// ------------------------------------------------------------------ what she is made of

fn body() -> MeshData {
    let mut m = MeshData::new();
    // a dress down to the slippers, and over it the cardigan
    m.add_lathe(&[(0.0, 0.02), (0.20, 0.02), (0.235, 0.05), (0.215, 0.30), (0.205, 0.50), (0.15, 0.60), (0.0, 0.62)], 22, Transform::IDENTITY, DRESS);
    m.paint_since(0, |q, _, c| {
        // (small white flowers, in rows)
        let a = q.x.atan2(q.z) * 7.0;
        if (a.sin() * (q.y * 46.0 + a * 0.5).sin()) > 0.80 { Vec3::new(0.86, 0.88, 0.96) } else { c }
    });
    let k = m.mark();
    m.add_lathe(&[(0.195, 0.36), (0.236, 0.37), (0.240, 0.42), (0.232, 0.56), (0.200, 0.69), (0.140, 0.775), (0.080, 0.81), (0.0, 0.815)], 24, Transform::IDENTITY, KNIT);
    m.deform_since(k, |q| Vec3::new(q.x, q.y, q.z * 0.88));
    m.paint_since(k, |q, n, c| {
        let hem = q.y < 0.43;
        let rib = (q.x.atan2(q.z) * if hem { 26.0 } else { 15.0 }).sin();
        // the front stands open, and one sees the dress
        if n.z > 0.35 && q.x.abs() < 0.040 + 0.05 * ((q.y - 0.36) * 1.6).max(0.0) {
            v3(DRESS)
        } else {
            c * if rib > 0.4 { 0.90 } else { 1.0 }
        }
    });
    for i in 0..3 {
        m.add_ball(Vec3::new(0.016, 0.016, 0.008), 9, 6, at(Vec3::new(-0.072, 0.46 + i as f32 * 0.09, 0.204 - i as f32 * 0.012)), Color::srgb(0.98, 0.94, 0.84));
    }
    // a patch at the back, sewn on with love and the wrong wool
    m.add_pillow(Vec3::new(0.050, 0.046, 0.010), 5.0, 3, put(0.075, 0.55, -0.200, turn_y(180.0) * turn_y(18.0) * turn_z(9.0)), TEAL);
    // a collar
    m.add_torus(0.082, 0.022, 20, 7, at(Vec3::new(0.0, 0.795, 0.004)), Color::srgb(0.98, 0.95, 0.88));
    // slippers
    for s in [-1.0f32, 1.0] {
        m.add_ball(Vec3::new(0.066, 0.045, 0.105), 12, 8, at(Vec3::new(s * 0.085, 0.042, 0.115)), Color::srgb(0.93, 0.64, 0.78));
        m.add_ball(Vec3::splat(0.028), 8, 6, at(Vec3::new(s * 0.085, 0.085, 0.175)), Color::srgb(1.0, 0.98, 0.94));
    }
    m
}

fn stool() -> MeshData {
    let mut m = MeshData::new();
    let wood = Color::srgb(0.62, 0.42, 0.26);
    m.add_lathe(&[(0.0, 0.40), (0.17, 0.40), (0.19, 0.42), (0.19, 0.445), (0.16, 0.465), (0.0, 0.47)], 20, Transform::IDENTITY, TEAL);
    m.add_cylinder(0.024, 0.36, 10, at(Vec3::Y * 0.22), wood);
    for i in 0..4 {
        let a = i as f32 * TAU / 4.0 + 0.4;
        m.add_tube(&[Vec3::Y * 0.09, Vec3::new(a.cos() * 0.20, 0.02, a.sin() * 0.20)], &[0.022, 0.018], 7, Transform::IDENTITY, wood);
    }
    m
}

/// From the neck.
fn head() -> MeshData {
    let mut m = MeshData::new();
    let c = Vec3::new(0.0, 0.185, 0.0);
    m.add_cylinder(0.052, 0.09, 12, at(Vec3::Y * 0.02), SKIN);
    let k = m.mark();
    m.add_ball(Vec3::new(0.190, 0.200, 0.180), 26, 18, at(c), SKIN);
    // cheeks: she has some, and they are warm
    m.paint_since(k, |q, _, col| {
        let w = |s: f32| (1.0 - (q - Vec3::new(s * 0.112, 0.112, 0.140)).length() / 0.066).max(0.0);
        col.lerp(Vec3::new(0.86, 0.30, 0.22), (w(1.0) + w(-1.0)) * 0.55)
    });
    for s in [-1.0f32, 1.0] {
        m.add_ball(Vec3::new(0.056, 0.044, 0.040), 12, 8, at(Vec3::new(s * 0.098, 0.118, 0.132)), Color::srgb(0.84, 0.56, 0.42));
    }
    m.add_ball(Vec3::new(0.030, 0.027, 0.032), 12, 8, at(Vec3::new(0.0, 0.140, 0.186)), Color::srgb(0.84, 0.55, 0.42));
    // hair, brushed back from a parting, into a bun; and what always comes out of it
    let k = m.mark();
    m.add_ball(Vec3::new(0.206, 0.210, 0.196), 26, 18, at(c + Vec3::new(0.0, 0.016, -0.014)), HAIR);
    m.deform_since(k, |q| {
        // (off her face)
        let v = q - c;
        let brow = v.z > 0.02 && v.y < 0.095 + 0.05 * (v.x * 9.0).cos();
        if brow { c + v * 0.86 } else { q }
    });
    m.paint_since(k, |q, _, col| if ((q.x * 64.0).sin() + (q.y * 9.0).sin() * 0.4) > 0.62 { col * 0.84 } else { col });
    let bun = Vec3::new(0.0, 0.390, -0.095);
    let k = m.mark();
    m.add_ball(Vec3::new(0.092, 0.080, 0.092), 18, 12, at(bun), HAIR);
    m.paint_since(k, |q, _, col| if ((q - bun).x.atan2((q - bun).z) * 5.0 + (q.y - bun.y) * 55.0).sin() > 0.5 { col * 0.84 } else { col });
    for (x, y, z, r) in [(0.17, 0.055, -0.03, 40.0), (-0.175, 0.07, -0.02, -50.0), (0.06, 0.33, -0.17, 160.0)] {
        let tf = put(x, y, z, turn_z(r));
        m.add_tube(&[tf.transform_point(Vec3::ZERO), tf.transform_point(Vec3::new(0.012, -0.03, 0.0)), tf.transform_point(Vec3::new(-0.006, -0.062, 0.006))], &[0.007, 0.006, 0.003], 6, Transform::IDENTITY, HAIR);
    }
    // the pencil
    let pen = Transform::from_translation(bun + Vec3::new(0.0, 0.012, 0.0)).with_rotation(turn_z(64.0) * turn_x(12.0));
    m.add_cylinder(0.0095, 0.27, 7, pen, Color::srgb(0.98, 0.78, 0.22));
    m.add_cone(0.0095, 0.026, 7, pen * at(Vec3::Y * 0.148), Color::srgb(0.94, 0.82, 0.64));
    m.add_cylinder(0.011, 0.022, 8, pen * at(Vec3::Y * -0.142), Color::srgb(0.95, 0.66, 0.76));
    // the headphones: a band over the top, and a cup on each ear as big as a saucer
    let band: Vec<Vec3> = (0..=16).map(|i| (i as f32 / 16.0 - 0.5) * PI * 1.06).map(|a| c + Vec3::new(a.sin() * 0.222, a.cos() * 0.232 - 0.006, -0.010)).collect();
    m.add_tube(&band, &vec![0.0145; band.len()], 8, Transform::IDENTITY, INK);
    let pad: Vec<Vec3> = band[4..=12].to_vec();
    m.add_tube(&pad, &vec![0.024; pad.len()], 8, Transform::IDENTITY, TEAL);
    for s in [-1.0f32, 1.0] {
        let tf = Transform::from_translation(c + Vec3::new(s * 0.198, -0.022, -0.010)).with_rotation(turn_z(-s * 90.0));
        m.add_lathe(&[(0.0, -0.012), (0.078, -0.012), (0.088, 0.006), (0.084, 0.030), (0.066, 0.046), (0.0, 0.052)], 20, tf, TEAL);
        m.add_lathe(&[(0.0, 0.040), (0.036, 0.048), (0.036, 0.056), (0.0, 0.060)], 14, tf, GOLD);
    }
    // the wire goes down her back
    m.add_tube(&through(&[c + Vec3::new(-0.20, -0.09, -0.02), Vec3::new(-0.20, -0.02, -0.06), Vec3::new(-0.13, -0.12, -0.14)], 4), &[0.0065; 9], 6, Transform::IDENTITY, INK);
    // and the glasses: two hoops, a bridge, two arms
    for s in [-1.0f32, 1.0] {
        let l = LENS * Vec3::new(s, 1.0, 1.0);
        m.add_torus(LENS_R, 0.0095, 26, 7, Transform::from_translation(l).with_rotation(lens_turn(s) * turn_x(90.0)), GOLD);
        m.add_tube(&[l + Vec3::new(s * LENS_R * 0.97, 0.008, -0.010), l + Vec3::new(s * 0.098, 0.010, -0.075), c + Vec3::new(s * 0.186, 0.0, 0.03)], &[0.0065; 3], 6, Transform::IDENTITY, GOLD);
    }
    m.add_tube(&[LENS * Vec3::new(-1.0, 1.0, 1.0) + Vec3::new(LENS_R, 0.006, 0.004), Vec3::new(0.0, LENS.y + 0.018, LENS.z + 0.012), LENS + Vec3::new(-LENS_R, 0.006, 0.004)], &[0.0075; 3], 6, Transform::IDENTITY, GOLD);
    m
}

/// Round her face a little, each.
fn lens_turn(side: f32) -> Quat {
    turn_y(side * 13.0)
}

/// What is in one of her glasses: an evening sky, the edge of a green hill, and in the middle of it a
/// small astronaut with his nose against the window.
fn mirror(side: f32) -> MeshData {
    let mut m = MeshData::new();
    let r = LENS_R - 0.004;
    let disc = |m: &mut MeshData, c: Vec2, r: f32, z: f32, squash: f32, col: Color| {
        let o: Vec<Vec3> = circle(26, r, r * squash).iter().map(|v| (*v + c).extend(z)).collect();
        let mut v = vec![c.extend(z)];
        v.extend(o);
        let n = v.len() as u32 - 1;
        let tris: Vec<u32> = (0..n).flat_map(|i| [0, 1 + i, 1 + (i + 1) % n]).collect();
        m.push(&v, &vec![Vec3::Z; v.len()], &tris, Transform::IDENTITY, col);
    };
    let k = m.mark();
    // (rings, for the sky to have an up and a down)
    let rings = 8;
    for i in 0..rings {
        let (a, b) = (i as f32 / rings as f32 * r, (i + 1) as f32 / rings as f32 * r);
        for j in 0..32 {
            let (p, q) = (j as f32 / 32.0 * TAU, (j + 1) as f32 / 32.0 * TAU);
            let at = |rad: f32, ang: f32| Vec3::new(ang.cos() * rad, ang.sin() * rad, 0.0);
            m.push(&[at(a, p), at(b, p), at(b, q), at(a, q)], &[Vec3::Z; 4], &[0, 1, 2, 0, 2, 3], Transform::IDENTITY, Color::WHITE);
        }
    }
    let (high, low, grass) = (Vec3::new(0.20, 0.44, 0.78), Vec3::new(1.05, 0.74, 0.46), Vec3::new(0.15, 0.42, 0.13));
    m.paint_faces_since(k, |q, _, _| {
        if q.y < -0.040 + q.x * q.x * -2.6 { grass } else { low.lerp(high, ((q.y + 0.035) / 0.085).clamp(0.0, 1.0)) }
    });
    // him: a round white head, a dark glass, two eyes, an antenna
    let c = Vec2::new(-side * 0.004, -0.012);
    disc(&mut m, c + Vec2::new(0.0, -0.048), 0.034, 0.0012, 0.80, Color::linear_rgb(0.86, 0.88, 0.95));
    disc(&mut m, c, 0.040, 0.0018, 1.0, Color::linear_rgb(0.98, 0.99, 1.05));
    disc(&mut m, c + Vec2::new(0.0, -0.003), 0.030, 0.0026, 0.80, Color::linear_rgb(0.035, 0.05, 0.13));
    for s in [-1.0f32, 1.0] {
        disc(&mut m, c + Vec2::new(s * 0.0115, -0.001), 0.0062, 0.0034, 1.35, Color::linear_rgb(1.15, 0.95, 0.42));
    }
    m.push(&[(c + Vec2::new(0.008, 0.036)).extend(0.001), (c + Vec2::new(0.012, 0.036)).extend(0.001), (c + Vec2::new(0.018, 0.056)).extend(0.001), (c + Vec2::new(0.015, 0.056)).extend(0.001)], &[Vec3::Z; 4], &[0, 1, 2, 0, 2, 3], Transform::IDENTITY, Color::linear_rgb(0.9, 0.9, 1.0));
    disc(&mut m, c + Vec2::new(0.0175, 0.058), 0.0055, 0.0014, 1.0, Color::linear_rgb(1.3, 0.72, 0.18));
    // a stroke of light across the whole of it
    let stroke = |x: f32, w: f32| [Vec3::new(x - w, -0.046, 0.0042), Vec3::new(x + w, -0.046, 0.0042), Vec3::new(x + w + 0.030, 0.048, 0.0042), Vec3::new(x - w + 0.030, 0.048, 0.0042)];
    m.push(&stroke(-0.052, 0.0035), &[Vec3::Z; 4], &[0, 1, 2, 0, 2, 3], Transform::IDENTITY, Color::linear_rgb(1.2, 1.2, 1.2));
    m
}

/// Behind the glass, when there is nothing in it: two eyes that have seen a good many forms.
fn eye() -> MeshData {
    let mut m = MeshData::new();
    m.add_ball(Vec3::new(0.030, 0.034, 0.008), 14, 10, Transform::IDENTITY, Color::srgb(1.0, 0.99, 0.96));
    m.add_ball(Vec3::new(0.0175, 0.0215, 0.006), 12, 8, at(Vec3::new(0.0, -0.001, 0.006)), INK);
    m.add_ball(Vec3::new(0.0062, 0.0062, 0.003), 8, 6, at(Vec3::new(0.007, 0.009, 0.0115)), Color::WHITE);
    m
}

fn lid() -> MeshData {
    let mut m = MeshData::new();
    m.add_ball(Vec3::new(0.034, 0.038, 0.013), 14, 10, Transform::IDENTITY, Color::srgb(0.76, 0.51, 0.37));
    m
}

fn brow() -> MeshData {
    let mut m = MeshData::new();
    m.add_tube(&[Vec3::new(-0.034, -0.006, 0.0), Vec3::new(0.0, 0.005, 0.004), Vec3::new(0.034, -0.007, 0.0)], &[0.006, 0.009, 0.006], 7, Transform::IDENTITY, tone(HAIR, 0.92));
    m
}

fn mouth(how: usize) -> MeshData {
    let mut m = MeshData::new();
    let lip = Color::srgb(0.62, 0.30, 0.27);
    match how {
        0 => m.add_tube(&(0..=8).map(|i| i as f32 / 4.0 - 1.0).map(|x| Vec3::new(x * 0.036, x * x * 0.013, -x * x * 0.006)).collect::<Vec<_>>(), &[0.003, 0.0048, 0.0055, 0.006, 0.006, 0.006, 0.0055, 0.0048, 0.003], 6, Transform::IDENTITY, lip),
        1 => m.add_ball(Vec3::new(0.027, 0.017, 0.006), 14, 8, at(Vec3::Y * 0.001), Color::srgb(0.40, 0.14, 0.15)),
        _ => m.add_ball(Vec3::new(0.015, 0.018, 0.006), 12, 8, at(Vec3::Y * 0.001), Color::srgb(0.40, 0.14, 0.15)),
    }
    m
}

/// One metre of sleeve, from the origin along +Y.
fn sleeve(cuff: bool) -> MeshData {
    let mut m = MeshData::new();
    let r: &[(f32, f32)] = if cuff { &[(0.0, -0.05), (0.058, 0.0), (0.056, 0.55), (0.048, 0.80), (0.056, 0.82), (0.056, 1.0), (0.0, 1.0)] } else { &[(0.0, -0.2), (0.050, -0.12), (0.066, 0.05), (0.060, 0.8), (0.056, 1.05), (0.0, 1.1)] };
    m.add_lathe(r, 14, Transform::IDENTITY, KNIT);
    m.paint_since(0, |q, _, c| if cuff && q.y > 0.81 && (q.x.atan2(q.z) * 12.0).sin() > 0.2 { c * 0.86 } else { c });
    m
}

/// A hand with four fingers and a thumb, along +Y from the wrist, its back toward -Z. (Her right one:
/// the left is its mirror.)
fn palm(side: f32) -> MeshData {
    let mut m = MeshData::new();
    m.add_ball(Vec3::new(0.036, 0.042, 0.019), 14, 10, at(Vec3::Y * 0.036), SKIN);
    for (i, long) in [0.042f32, 0.052, 0.049, 0.036].into_iter().enumerate() {
        let x = (i as f32 - 1.5) * 0.0185 * -side;
        let a = Vec3::new(x * 0.9, 0.062, 0.0);
        m.add_tube(&[a, a + Vec3::new(x * 0.10, long * 0.55, 0.004), a + Vec3::new(x * 0.12, long, 0.012)], &[0.0118, 0.0112, 0.0095], 8, Transform::IDENTITY, SKIN);
    }
    let s = side;
    m.add_tube(&[Vec3::new(s * 0.024, 0.022, 0.004), Vec3::new(s * 0.050, 0.044, 0.010), Vec3::new(s * 0.056, 0.066, 0.014)], &[0.0135, 0.0130, 0.0105], 8, Transform::IDENTITY, SKIN);
    // one ring
    if side < 0.0 {
        let x = (2.0 - 1.5) * 0.0185 * -side;
        m.add_torus(0.0126, 0.0036, 12, 5, at(Vec3::new(x * 0.95, 0.075, 0.001)), GOLD);
    }
    m
}

/// What she is drawn with, made once.
#[derive(Resource)]
pub struct Wool {
    parts: Vec<(Part, Handle<Mesh>, bool)>,
    stool: Handle<Mesh>,
    paint: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
}

impl FromWorld for Wool {
    fn from_world(world: &mut World) -> Self {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let mut add = |m: MeshData| meshes.add(crate::scenery::mesh(m));
        let mut parts = vec![(Part::Body, add(body()), false), (Part::Head, add(head()), false)];
        for i in 0..3 {
            parts.push((Part::Mouth(i), add(mouth(i)), false));
        }
        for (i, s) in [(0usize, 1.0f32), (1, -1.0)] {
            parts.extend([
                (Part::Mirror(i), add(mirror(s)), true),
                (Part::Eye(i), add(eye()), false),
                (Part::Lid(i), add(lid()), false),
                (Part::Brow(i), add(brow()), false),
                (Part::Upper(i), add(sleeve(false)), false),
                (Part::Fore(i), add(sleeve(true)), false),
                (Part::Hand(i), add(palm(-s)), false),
            ]);
        }
        let stool = add(stool());
        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
        let (paint, glow) = (milo::paint(&mut materials), milo::glow(&mut materials));
        Self { parts, stool, paint, glow }
    }
}

/// Her, wherever `Pose::at` is measured from.
#[derive(Component)]
pub struct Dot {
    /// Her own clock.
    pub clock: f32,
    /// She is saying something (0 to 1), as her mouth sees it.
    pub says: f32,
}

impl Wool {
    /// Put her (and her stool) into the house whose frame `house` is.
    pub fn dot(&self, house: &mut ChildSpawnerCommands) {
        house.spawn((Mesh3d(self.stool.clone()), MeshMaterial3d(self.paint.clone()), at(STOOL)));
        house.spawn((Dot { clock: 0.0, says: 0.0 }, Transform::default(), Visibility::Inherited)).with_children(|p| {
            for (part, mesh, lit) in &self.parts {
                p.spawn((*part, Mesh3d(mesh.clone()), MeshMaterial3d(if *lit { self.glow.clone() } else { self.paint.clone() }), Transform::default(), Visibility::Inherited));
            }
        });
    }
}

/// A bone from `a` to `b` out of something one metre long.
fn bone(a: Vec3, b: Vec3) -> Transform {
    let v = b - a;
    Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::Y, v.normalize_or(Vec3::Y))).with_scale(Vec3::new(1.0, v.length().max(0.01), 1.0))
}

/// Her elbow: between shoulder and wrist, out and down.
fn elbow(shoulder: Vec3, wrist: Vec3, side: f32) -> Vec3 {
    let v = wrist - shoulder;
    let d = v.length().min(ARM.0 + ARM.1 - 0.004);
    let along = (ARM.0 * ARM.0 - ARM.1 * ARM.1 + d * d) / (2.0 * d.max(0.01));
    let off = (ARM.0 * ARM.0 - along * along).max(0.0).sqrt();
    let dir = v.normalize_or(Vec3::Z);
    let want = Vec3::new(side * 0.65, -1.0, -0.25);
    let bend = (want - dir * want.dot(dir)).normalize_or(Vec3::NEG_Y);
    shoulder + dir * along + bend * off
}

impl Pose {
    /// Where she is in the house, and where each part of her is on her. `says`: how far open her
    /// mouth is; `blink`: how far shut her eyes are for a moment.
    fn stand(&self) -> Transform {
        Transform::from_translation(self.at).with_rotation(Quat::from_rotation_y(self.yaw))
    }

    fn of(&self, part: Part, says: f32, blink: f32) -> Transform {
        // the whole of her leans from the seat; the skirt stays where it is, near enough
        let hip = Vec3::new(0.0, 0.34, 0.0);
        let bend = Quat::from_rotation_x(self.lean.x) * Quat::from_rotation_z(-self.lean.y);
        let lift = Vec3::Y * STANDS * self.up;
        let on = |v: Vec3| hip + bend * (v - hip) + lift;
        let neck = on(NECK);
        // (her eyes stay on the level while her back does not)
        let h = self.head;
        let head_q = Quat::from_euler(EulerRot::YXZ, h.x, self.lean.x * 0.42 - h.y, h.z);
        let head = Transform::from_translation(neck).with_rotation(head_q);
        let s = |i: usize| if i == 0 { 1.0f32 } else { -1.0 };
        let shoulder = |i: usize| on(SHOULDER * Vec3::new(s(i), 1.0, 1.0));
        let wrist = |i: usize| {
            let v = self.hand[i].at + lift - shoulder(i);
            shoulder(i) + v.clamp_length_max(ARM.0 + ARM.1 - 0.006)
        };
        let lens = |i: usize| LENS * Vec3::new(s(i), 1.0, 1.0);
        match part {
            Part::Body => Transform::from_translation(hip + lift - bend * hip).with_rotation(bend).with_scale(Vec3::new(1.0, 1.0, 1.0)),
            Part::Head => head,
            Part::Mouth(i) => {
                let which = if says < 0.22 { 0 } else if says < 0.62 { 2 } else { 1 };
                let k = if i == which { 1.0 } else { 0.0 };
                let open = if i == 0 { 1.0 } else { 0.6 + 0.6 * says };
                head * put(0.0, 0.066, 0.176, turn_x(14.0)).with_scale(Vec3::new(k, k * open, k))
            }
            Part::Mirror(i) => head * Transform::from_translation(lens(i) + Vec3::Z * 0.002).with_rotation(lens_turn(s(i))).with_scale(Vec3::splat(self.mirror.max(0.0001))),
            Part::Eye(i) => head * Transform::from_translation(lens(i) - Vec3::new(s(i) * 0.012, 0.002, 0.024)).with_rotation(lens_turn(s(i))),
            Part::Lid(i) => {
                let shut = 1.0 - (1.0 - blink) * self.eyes.min(1.0) * 0.86;
                head * Transform::from_translation(lens(i) - Vec3::new(s(i) * 0.012, -0.036 * (1.0 - shut) - 0.002, 0.024)).with_rotation(lens_turn(s(i)) * Quat::from_rotation_z(-0.10 * s(i))).with_scale(Vec3::new(1.0, 0.35 + 0.65 * shut, 1.0))
            }
            Part::Brow(i) => head * Transform::from_translation(lens(i) + Vec3::new(s(i) * 0.004, LENS_R + 0.012 + self.brow, -0.010)).with_rotation(lens_turn(s(i)) * Quat::from_rotation_z(-0.12 * s(i))),
            Part::Upper(i) => bone(shoulder(i), elbow(shoulder(i), wrist(i), s(i))),
            Part::Fore(i) => bone(elbow(shoulder(i), wrist(i), s(i)), wrist(i)),
            Part::Hand(i) => {
                let y = self.hand[i].along.normalize_or(Vec3::Y);
                let z = -(self.hand[i].back - y * self.hand[i].back.dot(y)).normalize_or(y.any_orthonormal_vector());
                Transform::from_translation(wrist(i)).with_rotation(Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z)))
            }
        }
    }
}

/// Every machine: her, as the evening has her.
pub fn live(time: Res<Time<Real>>, run: Option<Res<crate::run::RunState>>, talk: Option<Res<crate::voice::Control>>, mut her: Query<(&mut Dot, &mut Transform, &Children), Without<Part>>, mut parts: Query<(&Part, &mut Transform)>) {
    let dt = time.delta_secs().min(0.1);
    let evening = run.map(|r| r.evening).unwrap_or_default();
    // (what comes over the headphones of him out there she says in here)
    let words = talk.is_some_and(|t| t.caption().is_some_and(|c| matches!(c.who, crate::voice::Who::Dot | crate::voice::Who::House | crate::voice::Who::Here)));
    for (mut dot, mut root, kids) in &mut her {
        dot.clock += dt;
        let c = dot.clock;
        let mouth = if words { (0.5 + 0.5 * (c * 11.3).sin() * (c * 7.1 + 1.0).sin() + 0.25 * (c * 3.3).sin()).clamp(0.0, 1.0) } else { 0.0 };
        dot.says += (mouth - dot.says) * (1.0 - (-22.0 * dt).exp());
        let p = pose(&evening, c);
        let blink = (1.0 - ((c % 4.7) - 0.09).abs() / 0.09).clamp(0.0, 1.0);
        *root = p.stand();
        for k in kids.iter() {
            if let Ok((part, mut tf)) = parts.get_mut(k) {
                *tf = p.of(*part, dot.says, blink);
            }
        }
    }
}

/// Nobody can look into her, and nothing of her ever leaps.
pub fn self_check() -> Result<(), String> {
    for (name, m) in [("dress", body()), ("head", head()), ("stool", stool()), ("hand", palm(1.0))] {
        let (open, round, up) = m.looked_into();
        if open > 0.03 {
            return Err(format!("Dot: {:.0}% of her {name} is inside out, seen from {round} degrees round and {up} up", open * 100.0));
        }
    }
    let mut e = Evening { act: Act::Window, ..default() };
    let mut was: Option<Vec<Vec3>> = None;
    for i in 0..(ev::FREE * 30.0) as u32 {
        e.t = i as f32 / 30.0;
        let p = pose(&e, e.t);
        let house = p.stand();
        let now: Vec<Vec3> = [Part::Head, Part::Hand(0), Part::Hand(1)].map(|x| house.transform_point(p.of(x, 0.0, 0.0).translation)).to_vec();
        if let Some(was) = &was {
            if let Some((a, b)) = was.iter().zip(&now).find(|(a, b)| a.distance(**b) > 0.16) {
                return Err(format!("Dot: at {:.2} s something of hers leaps {:.2} m", e.t, a.distance(*b)));
            }
        }
        was = Some(now);
    }
    Ok(())
}
