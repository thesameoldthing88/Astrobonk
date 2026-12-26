//! How THE JACK carries himself: a box that hops from note to note and is wound a little tighter with
//! each of the last three; a spring that is laid along a line, wherever that goes (up; or along the
//! ground, which on a world this size is a bend); and a head that has seen it all before.

use super::*;
use crate::bosses::jack::{beat, knocked, note, ARRIVES, JAB, TUNE, WALKS};
use crate::horde::toys::jack::*;
use BossKind::TheJack as Kind;

const BOX_AT: usize = 0;
const BOX_TILT: usize = 1;
const SIZE: usize = 2;
const FEET: [usize; 2] = [3, 4];
/// How far the lid is up, how far askew.
const LID_UP: usize = 5;
/// How high his neck is over the floor of the box; how far along the ground.
const OUT: usize = 6;
/// The top of the spring, to one side and to the back.
const SWAY: usize = 7;
const HEAD_TILT: usize = 8;
const CRANKED: usize = 9;

/// The floor of the box, over its bottom.
const FLOOR: f32 = 0.30;
/// How far out he looks when there is no lid; and how far out he comes.
const PEERS: f32 = 3.0;
const HIGH: f32 = 11.4;

pub fn stance(f: &Fight, l: &Look) -> Stance {
    let mut s = Stance::default();
    let (t, u) = (f.t, f.through(Kind));
    let loose = f.phase > 0;
    s[SIZE] = Vec3::ONE;
    for (i, side) in [(0, -1.0), (1, 1.0)] {
        s[FEET[i]] = v(HIP_X * side, 0.0, -0.08);
    }
    let round = (-l.man.x).atan2(-l.man.z).clamp(-1.5, 1.5);
    s[HEAD_TILT] = v(0.10 + 0.05 * (l.now * 1.9).sin(), round, 0.06 * (l.now * 1.3).sin());
    if loose {
        s[OUT].x = PEERS;
        s[LID_UP] = v(2.5 + 0.05 * (l.now * 2.2).sin(), 0.16, 0.0);
        s[SWAY] = v(0.20 * (l.now * 1.7).sin(), 0.0, 0.14 * (l.now * 2.3).cos());
    }
    let ring = |t: f32, rate: f32, hz: f32| if t < 0.0 { 0.0 } else { (-rate * t).exp() * (hz * t).cos() };
    match (f.step, f.does(Kind)) {
        // a present. It falls out of nowhere, and has legs; the crank begins to go round; somebody looks out
        (Step::Enter, _) if !loose => {
            let falls = (t / ARRIVES).min(1.0);
            let legs = span(t, 0.70, 0.86);
            let land = ring(t - ARRIVES, 7.0, 21.0);
            let pop = ring(t - 0.84, 8.0, 24.0);
            s[BOX_AT].y = 12.0 * (1.0 - falls * falls) - LEGS * (1.0 - legs);
            s[SIZE] = v(1.0 + 0.16 * land + 0.05 * pop, 1.0 - 0.24 * land - 0.10 * pop, 1.0 + 0.16 * land + 0.05 * pop);
            for i in FEET {
                s[i] *= 0.6 + 0.4 * legs;
                s[i].y = s[BOX_AT].y.max(0.0);
            }
            let looks = span(t, 1.12, 1.32) * (1.0 - span(t, 1.66, 1.72));
            s[LID_UP].x = 0.52 * looks + 0.10 * ring(t - 1.74, 9.0, 30.0).abs();
            s[OUT].x = 1.05 * looks;
            s[HEAD_TILT] = v(-0.05, 0.75 * (span(t, 1.36, 1.44) - 2.0 * span(t, 1.50, 1.56)) * looks, 0.0);
        }
        // up, and the lid with him
        (Step::Enter, _) => {
            let up = span(t, 0.28, 0.36);
            s[LID_UP] = v(2.5 * up + 0.35 * ring(t - 0.36, 3.0, 17.0), 0.16 * up, 0.0);
            s[OUT].x = PEERS * up + 3.4 * ring(t - 0.36, 1.9, 9.0).max(-0.5) * up;
            s[SWAY] = v((t * 6.0).sin(), 0.0, 0.7 * (t * 4.7).cos()) * 1.1 * knock(t - 0.36, 0.9) * up;
            s[HEAD_TILT].y = round + TAU * span(t, 0.9, 1.6);
            s[SIZE].y = 1.0 - 0.22 * span(t, 0.0, 0.26) * (1.0 - up);
        }
        (Step::Warn, Does::Tune) => {
            let (i, q) = note(f);
            let gap = beat(f);
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let struck = knock(q * gap, 8.0);
            if i < WALKS {
                let air = (q / 0.62).min(1.0);
                let down = knock((q - 0.62) * gap, 9.0) * f32::from(q >= 0.62);
                let arc = (air * PI).sin();
                s[BOX_TILT] = v(0.13 * (air * TAU).sin(), 0.0, side * 0.15 * arc);
                s[SIZE] = v(1.0 + 0.09 * down - 0.04 * arc, 1.0 - 0.17 * down + 0.07 * arc, 1.0 + 0.09 * down - 0.04 * arc);
                // (his feet are thrown out in front of him, one and then the other)
                for (n, k) in FEET.into_iter().enumerate() {
                    let mine = if (n == 0) == (side > 0.0) { 1.0 } else { 0.45 };
                    s[k].z -= 0.55 * mine * arc;
                    s[k].y = 0.26 * mine * arc;
                }
                s[LID_UP].x += if loose { 0.12 * arc } else { 0.10 * down };
                if loose {
                    s[OUT].x += 0.38 * arc - 0.30 * down;
                }
                s[HEAD_TILT].z += 0.20 * side * arc;
            } else {
                // the last three. He has stopped, and there is less and less room in there
                let n = (i.min(TUNE.len() - 1) - WALKS) as f32;
                let tight = (n + ease(q / 0.35)) / (TUNE.len() - WALKS) as f32;
                let shivers = 0.030 * tight * (t * 57.0).sin();
                s[SIZE] = v(1.0 + 0.10 * tight + 0.03 * struck, 1.0 - 0.20 * tight - 0.05 * struck, 1.0 + 0.10 * tight + 0.03 * struck);
                s[BOX_TILT] = v(0.0, 0.0, shivers);
                s[FEET[0]].x -= 0.14 * tight;
                s[FEET[1]].x += 0.14 * tight;
                if loose {
                    s[OUT].x = PEERS + (0.55 - PEERS) * tight;
                    s[SWAY] *= 1.0 - tight;
                    s[HEAD_TILT] = v(-0.10 * tight, round, shivers * 4.0);
                } else {
                    // (the lid says so too)
                    s[LID_UP].x = (0.10 + 0.24 * tight) * struck + 0.05 * tight * (t * 57.0).sin().abs();
                }
            }
            if knocked(f) {
                s[CRANKED].x = 13.0 * knock(t, 2.6);
                s[BOX_TILT].z += 0.24 * ring(t, 6.0, 21.0);
            }
        }
        (Step::Strike, Does::Tune) => {
            let from = if loose { 0.55 } else { 0.0 };
            s[OUT].x = from + (HIGH - from) * (1.0 - (-t * 19.0).exp() * (t * 15.0).cos());
            s[LID_UP] = if loose { s[LID_UP] } else { v(2.35 * (1.0 - (-t * 26.0).exp() * (t * 20.0).cos()), 0.0, 0.0) };
            let kick = knock(t, 7.0);
            s[SIZE] = v(1.0 + 0.16 * kick, 1.0 - 0.26 * kick, 1.0 + 0.16 * kick);
            s[SWAY] = v(0.55 * (t * 11.0).sin(), 0.0, 0.4 * (t * 9.0).cos()) * span(t, 0.05, 0.3);
            // (he would like to know whom he got)
            s[HEAD_TILT] = v(0.55 * span(t, 0.18, 0.4), round, 0.0);
            s[CRANKED].x = -30.0 * t;
        }
        (Step::Rest, Does::Tune) => {
            let whole = f.whole(Kind);
            let falls = span(t, 0.05, 0.85);
            let low = 3.6;
            let mut h = HIGH + (low - HIGH) * falls + 1.5 * ring(t - 0.55, 1.7, 8.0) * falls;
            let dizzy = 1.0 - span(t, whole - 0.75, whole - 0.3);
            s[SWAY] = v((t * 5.0).sin() * 1.25, 0.0, (t * 4.1).cos() * 1.0) * (0.35 + 0.65 * knock(t, 0.5)) * dizzy;
            s[HEAD_TILT] = v(0.25 + 0.20 * (t * 5.0).cos() * dizzy, round * (1.0 - dizzy) + 0.5 * (t * 2.6).sin() * dizzy, 0.42 * (t * 5.0).sin() * dizzy);
            let inn = span(t, whole - 0.55, whole - 0.14);
            h += (if loose { PEERS } else { 0.0 } - h) * inn;
            s[OUT].x = h;
            if !loose {
                s[LID_UP].x = 2.35 * (1.0 - span(t, whole - 0.20, whole - 0.02).powi(2)) + 0.08 * (t * 5.0).sin() * dizzy;
            }
        }
        // sideways: he leans back for it
        (Step::Warn, Does::Jab) => {
            let (_, q) = note(f);
            let struck = knock(q * beat(f), 8.0);
            let back = ease(u);
            s[OUT].x = PEERS - 0.9 * back;
            s[SWAY] = v(0.0, 0.0, 1.55 * back + 0.10 * struck);
            s[BOX_TILT] = v(-0.20 * back - 0.05 * struck, 0.0, 0.02 * u * (t * 57.0).sin());
            s[HEAD_TILT] = v(0.05 - 0.10 * back, 0.0, 0.0);
            s[SIZE] = v(1.0, 1.0 - 0.07 * struck, 1.0);
        }
        (Step::Strike, Does::Jab) => {
            s[OUT] = v(PEERS, (JAB.0 - 0.8) * (1.0 - (-t * 21.0).exp()), 0.0);
            s[BOX_TILT] = v(0.26 * (1.0 - (-t * 30.0).exp()), 0.0, 0.0);
            s[SWAY] = Vec3::ZERO;
            s[HEAD_TILT] = Vec3::ZERO;
        }
        (Step::Rest, Does::Jab) => {
            let whole = f.whole(Kind);
            let home = span(t, 0.12, (whole * 0.7).min(0.75));
            s[OUT] = v(PEERS + 0.8 * ring(t - 0.6, 2.4, 9.0), (JAB.0 - 0.8) * (1.0 - home), 0.0);
            s[BOX_TILT] = v(0.26 * (1.0 - home) - 0.14 * ring(t - 0.6, 3.0, 10.0), 0.0, 0.0);
            s[HEAD_TILT] = v(0.0, round * home, 0.30 * ring(t - 0.5, 2.0, 11.0));
        }
        _ => {}
    }
    if l.flinch > 0.0 {
        s[BOX_TILT].x -= 0.05 * l.flinch;
        s[SWAY].z += 0.35 * l.flinch * f32::from(s[OUT].x > 1.5);
    }
    s
}

/// Metres along the ground in front of it, so high over that: where that is, on a world as round as
/// this one, and which way is up there.
fn over_ground(l: &Look, far: f32, high: f32) -> (Vec3, Vec3) {
    let a = far / l.radius;
    let up = v(0.0, a.cos(), -a.sin());
    (up * (l.radius + high) - Vec3::Y * l.radius, up)
}

pub fn solve(_: &Fight, l: &Look, s: &Stance, out: &mut Vec<Xf>) {
    *out = vec![Xf::new(Transform::IDENTITY); COUNT];
    let size = s[SIZE].max(Vec3::splat(0.2));
    let case = at(s[BOX_AT] + Vec3::Y * LEGS, tilt(s[BOX_TILT])).with_scale(size);
    out[BOX] = Xf::new(case);
    out[LID] = Xf::new(case * at(HINGE, Quat::from_rotation_z(s[LID_UP].y) * Quat::from_rotation_x(s[LID_UP].x)));
    out[CRANK] = Xf::new(case * at(AXLE, Quat::from_rotation_x(-l.spin * TAU + s[CRANKED].x)));
    for (i, k) in SHOE.into_iter().enumerate() {
        let p = s[FEET[i]];
        let droop = (p.y * 1.1).min(0.5);
        out[k] = Xf::new(at((l.floor)(v(p.x, 0.0, p.z)) + Vec3::Y * p.y, Quat::from_rotation_x(-droop)));
    }
    // the line the spring lies along: up out of the box, or out over its edge and away
    let root = case * v(0.0, FLOOR, 0.0);
    let tip = case.rotation * (Vec3::Y * s[OUT].x) + s[SWAY];
    let up = |k: f32| root + case.rotation * (Vec3::Y * s[OUT].x * k) + (s[SWAY] * k * k) * v(1.0, 0.0, 1.0) + Vec3::Y * s[SWAY].y * k;
    let far = s[OUT].y;
    let flat = ease(far / 3.0);
    let along = |k: f32| {
        // (a corner, round the edge of the box, and then the ground)
        let (over, first) = (case * v(0.0, TALL + 0.9, -0.5), 2.4f32.min(far));
        let turn = first + 1.6;
        let x = k * (far + 1.6);
        if x < turn {
            let q = x / turn;
            let end = over_ground(l, first, 2.05).0;
            root * (1.0 - q) * (1.0 - q) + over * 2.0 * q * (1.0 - q) + end * q * q
        } else {
            let gone = x - 1.6;
            over_ground(l, gone, 2.05 - 1.05 * ease((gone - first) / (far - first).max(0.1))).0
        }
    };
    let line = |k: f32| up(k).lerp(along(k), flat);
    for i in 0..COILS {
        let (a, b) = (line(i as f32 / COILS as f32), line((i + 1) as f32 / COILS as f32));
        let long = (b - a).length().max(0.01);
        // (a spring that is pulled out gets thinner, and one that is not is as wide as the box)
        let wide = (1.24 - 0.26 * long / LENGTH).clamp(0.7, 1.24);
        out[COIL + i] = Xf::new(at(a, Quat::from_rotation_arc(Vec3::Y, (b - a).normalize_or(Vec3::Y))).with_scale(v(wide, long / LENGTH, wide)));
    }
    let neck = line(1.0);
    // which way his head is up: as the spring goes, but he keeps it more or less level
    let lean = Quat::from_rotation_arc(Vec3::Y, (Vec3::Y * (2.0 + s[OUT].x) + tip * v(1.0, 0.0, 1.0)).normalize_or(Vec3::Y));
    let there = Quat::from_rotation_arc(Vec3::Y, over_ground(l, far, 0.0).1);
    // (folded up, while he is in there)
    let fits = 0.52 + 0.48 * span(s[OUT].x.max(far), 0.6, 2.2);
    out[HEAD] = Xf::new(at(neck, lean.slerp(there, flat) * tilt(s[HEAD_TILT])).with_scale(Vec3::splat(fits)));
}

/// Turns a second: half a turn to a note, and it whirrs when he goes.
pub fn turns(f: &Fight) -> f32 {
    match (f.step, f.does(Kind)) {
        (Step::Warn, _) => 0.5 / beat(f),
        (Step::Enter, _) => if f.t > 1.0 { 0.6 } else { 0.0 },
        (Step::Rest, _) => 0.12,
        _ => 0.0,
    }
}

pub(super) fn holds(piece: usize) -> Holds {
    match piece {
        i if SHOE.contains(&i) => Holds::Leg,
        BOX => Holds::Trunk,
        _ => Holds::Arm,
    }
}
