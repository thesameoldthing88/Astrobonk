//! How the three of Brrrr-9 hold themselves (`horde::figures::icemen` has their pieces).

use super::*;
use crate::horde::figures::icemen::{keeper, machine, snowman as snow};

/// Somewhere in a frame: `p` in the space of `base`, turned by `q` there.
fn on(base: Transform, p: Vec3, q: Quat) -> Transform {
    at(base.transform_point(p), base.rotation * q)
}

// ─── the Goalie ─────────────────────────────────────────────────────────────

pub mod goal {
    use super::*;
    use BossKind::TheGoalie as Kind;

    /// Where the bottom of the cupboard is, how it leans, and where that is about (it rocks on its back).
    const AT: usize = 0;
    const TILT: usize = 1;
    /// (Forward and up, in, out to the side), about his shoulders and his hips.
    const ARMS: [usize; 2] = [2, 3];
    const LEGS: [usize; 2] = [4, 5];
    /// Its light; how far its mask is up.
    const REST: usize = 6;

    pub fn stance(f: &Fight, l: &Look) -> Stance {
        let mut s = Stance::default();
        let (t, u) = (f.t, f.through(Kind));
        let sway = (f.clock * 1.5).sin();
        // ready: low, wide, a little from foot to foot, and the glove open
        s[AT] = v(0.0, -0.16 + 0.03 * (l.now * 5.0).sin(), 0.0);
        s[TILT] = v(0.10, 0.0, 0.05 * sway);
        s[ARMS[0]] = v(0.25 + 0.08 * (l.now * 2.1).sin(), 0.10, 0.30);
        s[ARMS[1]] = v(0.10, 0.0, 0.16);
        s[LEGS[0]] = v(-0.10, 0.0, 0.26 + 0.10 * sway);
        s[LEGS[1]] = v(-0.10, 0.0, 0.26 - 0.10 * sway);
        s[REST] = v(1.0, 0.0, 0.0);
        match (f.step, f.does(Kind)) {
            (Step::Enter, _) if f.phase == 0 => {
                // it straightens its mask, and then it is ready
                let k = span(t, 0.0, 0.7);
                s[AT].y = 0.5 * (1.0 - k) * (t * 9.0).cos().abs() - 0.16 * k;
                s[REST] = v(f32::from(t > 0.5) * if (0.75..0.85).contains(&t) { 0.4 } else { 1.0 }, 0.35 * (1.0 - span(t, 0.8, 1.3)), 0.0);
                s[ARMS[0]].x += 1.7 * span(t, 0.5, 0.8) * (1.0 - span(t, 1.2, 1.5));
            }
            (Step::Enter, _) => {
                // it is written on it, you know
                let shake = knock(t - 0.2, 1.4) * (t * 17.0).sin();
                s[TILT] += v(-0.12, 0.0, 0.16 * shake);
                s[ARMS[1]].x += 1.9 * span(t, 0.1, 0.5) * (1.0 - span(t, 1.3, 1.6));
                s[REST].x = 0.55 + 0.45 * (t * 11.0).sin().abs();
            }
            // whatever comes: there is the glove
            (_, Does::Keeps) => {
                let k = l.flinch;
                s[ARMS[0]] = s[ARMS[0]].lerp(v(1.15 + 0.35 * (l.now * 23.0).sin(), 0.35, 0.35 + 0.5 * (l.now * 17.0).cos()), k);
                s[TILT].z += 0.10 * k * (l.now * 19.0).sin();
                s[REST].x = 1.0 - 0.3 * k;
            }
            (Step::Warn, Does::Serves) => {
                // it winds up with everything it has caught, and is sorry about it
                s[ARMS[0]] = v(0.25 + 2.35 * ease(u / 0.7), 0.0, 0.25);
                s[ARMS[1]] = v(0.1 + 0.8 * u, 0.0, 0.3);
                s[TILT] = v(0.10 - 0.36 * ease(u / 0.7), -0.25 * u, 0.0);
                s[AT].y = -0.16 + 0.12 * u;
                s[LEGS[0]].x = 0.5 * u;
            }
            (Step::Strike, Does::Serves) => {
                let k = ease(t / 0.12);
                s[ARMS[0]] = v(2.6 - 2.5 * k, 0.4 * k, 0.1);
                s[TILT] = v(-0.26 + 0.72 * k, 0.3 * k, 0.0);
            }
            (Step::Warn, Does::Drops) => {
                let k = ease(u / 0.6);
                s[AT].y = -0.16 + 0.75 * k * (1.0 - ease((u - 0.86) / 0.14));
                s[LEGS[0]].z = 0.26 + 0.5 * k;
                s[LEGS[1]].z = 0.26 + 0.5 * k;
                s[ARMS[0]] = v(0.4, 0.0, 0.3 + 1.0 * k);
                s[ARMS[1]] = v(0.4, 0.0, 0.3 + 0.8 * k);
            }
            // on its knees, both pads out to the sides, flat
            (Step::Strike, Does::Drops) | (Step::Rest, Does::Drops) => {
                let up = if f.step == Step::Rest { ease(u) } else { 0.0 };
                let k = 1.0 - up;
                s[AT].y = -0.16 - 0.86 * k + 0.10 * knock(t, 5.0) * k * f32::from(f.step == Step::Strike);
                s[LEGS[0]] = v(-0.10 - 0.1 * k, 0.0, 0.26 + 1.12 * k);
                s[LEGS[1]] = v(-0.10 - 0.1 * k, 0.0, 0.26 + 1.12 * k);
                s[ARMS[0]] = v(0.25, 0.0, 0.30 + 0.5 * k);
                s[TILT].x = 0.10 + 0.10 * k;
            }
            // over it goes, all of it, on its back, and rocks; its legs go on for a while
            (Step::Strike, Does::OutOfOrder) => {
                let falls = (t / 0.34).min(1.0).powi(2);
                let rocks = knock(t - 0.34, 1.7) * ((t - 0.34) * 9.0).cos();
                s[TILT] = v(-1.48 * falls - 0.16 * rocks * falls, 0.0, 0.08 * rocks);
                s[AT] = v(0.0, 0.16 * falls, 0.9 * falls);
                for (i, side) in [(0, 0.0f32), (1, 2.1)] {
                    s[LEGS[i]] = v(0.55 + 0.45 * (t * 7.0 + side).sin() * knock(t, 0.5), 0.0, 0.25);
                    s[ARMS[i]] = v(0.6 + 0.5 * (t * 6.0 + side).cos() * knock(t, 0.4), 0.0, 1.0);
                }
                // (its light goes on and off: twice, slowly)
                s[REST] = v(if t < 0.5 { 0.2 } else { 0.18 + 0.20 * (t * 5.0).sin().max(0.0) }, 0.5 * falls, 0.0);
            }
            (Step::Rest, Does::OutOfOrder) => {
                let k = 1.0 - ease(u);
                s[TILT].x = -1.48 * k;
                s[AT] = v(0.0, 0.16 * k - 0.16 * (1.0 - k) + 0.5 * k * (1.0 - k), 0.9 * k);
            }
            _ => {}
        }
        s
    }

    pub fn solve(s: &Stance, out: &mut Vec<Xf>) {
        let hull = at(s[AT], tilt(s[TILT]));
        out.clear();
        out.push(Xf::new(hull).says(s[REST].x));
        for (i, side) in [(0, -1.0f32), (1, 1.0)] {
            let a = s[ARMS[i]];
            out.push(Xf::new(on(hull, keeper::SHOULDER * v(side, 1.0, 1.0), Quat::from_rotation_z(a.z * side) * Quat::from_rotation_x(a.x) * Quat::from_rotation_y(a.y * side))));
        }
        for (i, side) in [(0, -1.0f32), (1, 1.0)] {
            let a = s[LEGS[i]];
            out.push(Xf::new(on(hull, keeper::HIP * v(side, 1.0, 1.0), Quat::from_rotation_z(a.z * side) * Quat::from_rotation_x(a.x))));
        }
        let up = s[REST].y;
        out.push(Xf::new(on(hull, keeper::BROW + v(0.0, 0.2 * up, 0.0), tilt(v(-0.9 * up, 0.0, 0.0)))));
    }
}

// ─── the Snowman ────────────────────────────────────────────────────────────

pub mod heap {
    use super::*;
    use BossKind::TheSnowman as Kind;

    /// His lowest ball: how far it is squashed, how it has rolled; the middle one: where, and its lean;
    /// his head: where, its lean; his arms.
    const SQUASH: usize = 0;
    const ROLLS: usize = 1;
    const BODY: usize = 2;
    const LEAN: usize = 3;
    const ARMS: [usize; 2] = [4, 5];
    const HEAD_LEAN: usize = 6;
    const HEAD_OFF: usize = 7;

    pub fn stance(f: &Fight, l: &Look) -> Stance {
        let mut s = Stance::default();
        let (t, u) = (f.t, f.through(Kind));
        let breath = (l.now * 1.3).sin();
        s[SQUASH] = v(1.0, 1.0, 0.0);
        s[ARMS[0]] = v(0.0, 0.0, 0.10 + 0.05 * breath);
        s[ARMS[1]] = v(0.0, 0.0, 0.10 - 0.05 * breath);
        let round = (-l.man.x).atan2(-l.man.z).clamp(-0.7, 0.7);
        s[HEAD_LEAN] = v(0.05, 0.6 * round, 0.03 * breath);
        // the bigger it is, the more it wants to go somewhere
        let heavy = (f.extra / crate::bosses::snowman::LIFTS).clamp(0.0, 1.0);
        s[HEAD_LEAN].z += 0.16 * heavy * (l.now * 2.2).sin();
        s[LEAN].z = -0.07 * heavy * (l.now * 2.2).sin();
        match (f.step, f.does(Kind)) {
            (Step::Enter, _) if f.phase == 0 => {
                // he has been a heap of snow by the side of the rink all this time
                let k = span(t, 0.0, 0.45);
                let wobble = knock(t - 0.4, 4.0) * ((t - 0.4) * 15.0).cos() * f32::from(t > 0.4);
                s[SQUASH] = v(1.5 - 0.5 * k, 0.25 + 0.75 * k + 0.14 * wobble, 0.0);
                s[HEAD_OFF].y = -1.2 * (1.0 - k) + 0.2 * wobble;
                s[ARMS[0]].z = -1.2 + 2.4 * span(t, 0.4, 0.8) - 1.1 * span(t, 1.1, 1.5);
                s[ARMS[1]].z = -1.2 + 2.4 * span(t, 0.5, 0.9) - 1.1 * span(t, 1.1, 1.5);
            }
            (Step::Enter, _) => {
                // it comes off him; he looks at where it lies, with nothing to look with
                let k = span(t, 0.3, 1.2);
                s[LEAN] = v(0.5 * k, 0.0, 0.1 * (t * 8.0).sin() * k);
                s[ARMS[0]] = v(0.9 * k, 0.0, 0.2);
                s[ARMS[1]] = v(0.9 * k, 0.0, 0.2);
            }
            (_, Does::Hops) => {
                let u = (t / 0.62).fract();
                let down = knock(u * 0.62, 9.0);
                let crouch = span(u, 0.10, 0.34) * (1.0 - span(u, 0.34, 0.42));
                s[SQUASH] = v(1.0 + 0.16 * (down + crouch), 1.0 - 0.20 * (down + crouch), 0.0);
                s[HEAD_OFF].y = -0.10 * down;
                s[ARMS[0]].z += 0.5 * (1.0 - down);
                s[ARMS[1]].z += 0.5 * (1.0 - down);
                s[HEAD_LEAN].x += 0.14 * down;
            }
            // both hands on it; off; back over his shoulder; and there it goes
            (Step::Warn, Does::Throws) => {
                let (grab, back) = (span(u, 0.0, 0.28), span(u, 0.30, 0.80));
                let go = span(u, 0.93, 1.0);
                s[ARMS[0]] = v(0.7 * grab + 1.2 * back - 2.4 * go, 0.0, 0.1 + 0.9 * grab);
                s[ARMS[1]] = v(0.7 * grab + 1.2 * back - 2.4 * go, 0.0, 0.1 + 0.9 * grab);
                s[LEAN] = v(-0.40 * back + 0.95 * go, 0.0, 0.0);
                s[HEAD_OFF] = v(0.0, 0.42 * back - 1.4 * go, 0.62 * back - 2.4 * go);
                s[HEAD_LEAN] = v(-0.5 * back, 0.0, 0.0);
                s[SQUASH] = v(1.0 + 0.08 * back, 1.0 - 0.10 * back, 0.0);
            }
            // where is it, where is it
            (Step::Strike, Does::Throws) => {
                let k = span(t, 0.3, 0.9);
                let (a, b) = ((t * 2.7).sin(), (t * 2.2 + 1.0).sin());
                s[LEAN] = v(0.55 * knock(t, 3.0) + 0.16 * k, 0.4 * a * k, 0.10 * b * k);
                s[ARMS[0]] = v((1.0 + 0.5 * a) * k, 0.5 * b * k, 0.1 + 0.4 * k);
                s[ARMS[1]] = v((1.0 - 0.5 * b) * k, 0.5 * a * k, 0.1 + 0.4 * k);
                // (that sound: he knows it. Both hands out)
                let hears = span(t, f.whole(Kind) - 1.1, f.whole(Kind) - 0.5);
                s[ARMS[0]] = s[ARMS[0]].lerp(v(1.5, 0.2, 0.3), hears);
                s[ARMS[1]] = s[ARMS[1]].lerp(v(1.5, 0.2, 0.3), hears);
            }
            (Step::Rest, Does::Throws) => {
                // caught, and back on: a pat on top of it
                let up = span(t, 0.05, 0.55);
                s[HEAD_OFF] = v(0.0, -1.2 * (1.0 - up) + 0.35 * up * (1.0 - span(t, 0.6, 0.72)), -1.3 * (1.0 - up));
                let down = knock(t - 0.72, 7.0) * f32::from(t > 0.72);
                s[SQUASH] = v(1.0 + 0.18 * down, 1.0 - 0.22 * down, 0.0);
                s[LEAN].x = 0.6 * (1.0 - up);
                s[ARMS[0]] = v(1.4 + 0.5 * up - 1.9 * span(t, 0.8, 1.2), 0.0, 0.3 + 0.4 * up);
                s[ARMS[1]] = v(1.4 + 0.5 * up - 1.9 * span(t, 0.8, 1.2), 0.0, 0.3 + 0.4 * up);
            }
            (Step::Warn, Does::Flops) => {
                let k = span(u, 0.1, 0.45);
                let air = span(u, 0.5, 0.75);
                s[SQUASH] = v(1.0 + 0.20 * k * (1.0 - air), 1.0 - 0.28 * k * (1.0 - air) + 0.12 * air, 0.0);
                s[ARMS[0]].z += 1.3 * air;
                s[ARMS[1]].z += 1.3 * air;
                s[LEAN].x = 0.35 * air;
            }
            (Step::Strike | Step::Rest, Does::Flops) => {
                let t = if f.step == Step::Rest { t + 0.25 } else { t };
                let k = knock(t, 2.6);
                s[SQUASH] = v(1.0 + 0.55 * k, 1.0 - 0.55 * k, 0.0);
                s[HEAD_OFF].y = -0.5 * k;
                s[ARMS[0]].z += 0.9 * k;
                s[ARMS[1]].z += 0.9 * k;
            }
            // up with it. Up. It will not
            (Step::Strike, Does::Tugs) => {
                let pull = (t * 2.6).sin().max(0.0);
                s[LEAN] = v(0.85 - 0.25 * pull, 0.0, 0.04 * (t * 21.0).sin() * pull);
                s[BODY] = v(0.0, -0.10 * pull, -0.15);
                s[ARMS[0]] = v(0.9, 0.0, 0.0);
                s[ARMS[1]] = v(0.9, 0.0, 0.0);
                s[SQUASH] = v(1.0 + 0.08 * pull, 1.0 - 0.10 * pull, 0.0);
                s[HEAD_LEAN] = v(-0.10 * pull, 0.0, 0.05 * (t * 21.0).sin() * pull);
            }
            (Step::Warn, Does::Tumbles) => {
                let k = ease(u);
                s[LEAN].x = -0.45 * k;
                s[SQUASH] = v(1.0 + 0.10 * k, 1.0 - 0.14 * k, 0.0);
                s[ARMS[0]] = v(-0.6 * k, 0.0, 0.8 * k);
                s[ARMS[1]] = v(-0.6 * k, 0.0, 0.8 * k);
            }
            (Step::Strike, Does::Tumbles) => {
                s[ROLLS].x = t / 0.95 * TAU * 2.0;
                s[ARMS[0]].z = 1.2;
                s[ARMS[1]].z = 1.2;
            }
            _ => {}
        }
        s
    }

    pub fn solve(f: &Fight, l: &Look, s: &Stance, out: &mut Vec<Xf>) {
        let (w, h) = (s[SQUASH].x, s[SQUASH].y);
        let glow = 0.75 + 0.25 * (l.now * 1.1).sin();
        out.clear();
        // (head over heels, about the middle of all of him)
        let whirl = if s[ROLLS].x > 0.0 {
            let c = v(0.0, 1.5, 0.0);
            Transform::from_translation(c) * Transform::from_rotation(Quat::from_rotation_x(-s[ROLLS].x)) * Transform::from_translation(-c)
        } else {
            Transform::IDENTITY
        };
        let put = |t: Transform| whirl * t;
        out.push(Xf::new(put(at(v(0.0, snow::AT.0 * h, 0.0), Quat::IDENTITY).with_scale(v(w, h, w)))));
        let waist = at(v(0.0, (snow::AT.0 + snow::R.0 * 0.62) * h, 0.0), tilt(s[LEAN]));
        let body = on(waist, v(0.0, (snow::AT.1 - snow::AT.0 - snow::R.0 * 0.62) * h, 0.0) + s[BODY], Quat::IDENTITY);
        out.push(Xf::new(put(body.with_scale(v(w.sqrt(), h.sqrt(), w.sqrt())))));
        for (i, side) in [(0, -1.0f32), (1, 1.0)] {
            let a = s[ARMS[i]];
            out.push(Xf::new(put(on(body, snow::SHOULDER * v(side, 1.0, 1.0), Quat::from_rotation_z(a.z * side) * Quat::from_rotation_x(a.x) * Quat::from_rotation_y(a.y * side)))));
        }
        let r = crate::bosses::snowman::head(f);
        let neck = on(body, v(0.0, snow::NECK * h.sqrt(), 0.0) + s[HEAD_OFF], tilt(s[HEAD_LEAN]));
        // (it sits on its neck, however large it is)
        out.push(Xf::new(on(neck, v(0.0, r * 0.80, 0.0), Quat::IDENTITY).with_scale(Vec3::splat(r))).says(glow));
    }

    /// Where his head is while it is not on him (which way is up there, how high, how it has rolled,
    /// and how large it is): out there on the line he threw it along, or in front of his feet.
    pub fn afloat(f: &Fight, l: &Look, radius: f32) -> Option<(Vec3, f32, Vec3, Quat, f32)> {
        let r = crate::bosses::snowman::head(f);
        if let Some((dir, way)) = crate::bosses::snowman::whereabouts(f, radius) {
            let gone = crate::bosses::snowman::rolled(f, radius)?;
            // (it leaves his hands two metres up, and comes home to them)
            let round = TAU * radius;
            let high = 2.4 * (1.0 - gone / 9.0).max(0.0).powi(2) + 1.6 * ((gone - round + 5.0) / 5.0).max(0.0).powi(2);
            let hops = 0.35 * (gone * 0.42).sin().abs();
            return Some((dir, r * 0.92 + high + hops, way, Quat::from_rotation_x(-(gone / r).rem_euclid(TAU)), r));
        }
        if f.phase == 1 {
            let k = if f.step == Step::Enter { (f.t / 0.55).min(1.0) } else { 1.0 };
            let pull = if f.is(Kind, Does::Tugs, Step::Strike) { (f.t * 2.6).sin().max(0.0) } else { 0.0 };
            let rolls = 0.10 * pull + 0.04 * (l.now * 1.3).sin();
            return Some((f.mark, r * 0.90 + 1.9 * (1.0 - k * k), -f.way, Quat::from_rotation_x(rolls), r));
        }
        None
    }
}

// ─── the Resurfacer ─────────────────────────────────────────────────────────

pub mod rink {
    use super::*;
    use crate::bosses::resurfacer::STROKE;
    use BossKind::TheResurfacer as Kind;

    const AT: usize = 0;
    const TILT: usize = 1;
    /// How far its tank is tipped, how far its sled is up, how hard it shakes.
    const REST: usize = 2;

    pub fn stance(f: &Fight, l: &Look) -> Stance {
        let mut s = Stance::default();
        let (t, u) = (f.t, f.through(Kind));
        // it hums, all of it; and now and then it looks about whether anybody is watching
        s[AT].y = 0.012 * (l.now * 31.0).sin();
        s[REST] = v(0.012 * (l.now * 2.3).sin().abs(), 0.0, 0.0);
        match (f.step, f.does(Kind)) {
            (Step::Enter, _) if f.phase == 0 => {
                // (there it is, on the stroke, and rocks on its springs)
                let k = knock(t - STROKE, 3.0) * ((t - STROKE) * 11.0).cos();
                s[TILT] = v(0.10 * k, 0.0, 0.03 * k);
                s[AT].y -= 0.10 * k;
                s[REST].x += 0.20 * k.max(0.0);
            }
            (Step::Enter, _) => {
                // what has it done to deserve this
                let shiver = knock(t, 0.8) * (t * 37.0).sin();
                s[TILT] = v(0.05, 0.0, 0.03 * shiver);
                s[AT].y += 0.03 * shiver.abs();
                s[REST].x += 0.10 * shiver.abs();
            }
            (Step::Warn, Does::Surge | Does::Rockets) => {
                // it sits back on its wheels, and its lid begins to rattle
                s[TILT].x = -0.10 * ease(u / 0.6);
                s[AT] += v(0.02 * (t * 53.0).sin() * u, 0.0, 0.30 * ease(u / 0.6));
                s[REST].x += 0.10 * u * (t * 40.0).sin().abs();
            }
            (Step::Strike, Does::Surge | Does::Rockets) => {
                s[TILT].x = -0.13 * knock(t, 2.5) - 0.02;
                s[AT].z = -0.25 * span(t, 0.0, 0.1);
                s[REST].x += 0.06 * (t * 33.0).sin().abs();
            }
            (Step::Rest, Does::Surge | Does::Rockets) => {
                let k = knock(t, 3.0) * (t * 10.0).cos();
                s[TILT].x = 0.12 * k;
                s[REST].x += 0.16 * span(t, 0.2, 0.5) * (1.0 - span(u, 0.85, 1.0)) * (0.8 + 0.2 * (t * 9.0).sin());
            }
            // down in front, up behind, its lid open, all four wheels going
            (Step::Strike, Does::Axle) => {
                let k = (t / 0.22).min(1.0).powi(2);
                let jerk = knock((t % 1.1) - 0.1, 5.0) * f32::from(t > 0.6) * f32::from((t % 1.1) > 0.1);
                s[TILT] = v(0.34 * k - 0.07 * jerk, 0.0, 0.05 * (t * 3.0).sin());
                s[AT] = v(0.0, -0.30 * k + 0.12 * jerk, -0.2 * k);
                s[REST] = v(-0.95 * ease(t / 0.4) + 0.05 * (t * 13.0).sin(), 0.4 * k, 0.0);
            }
            (Step::Rest, Does::Axle) => {
                let k = 1.0 - ease(u);
                s[TILT].x = 0.34 * k;
                s[AT].y = -0.30 * k + 0.35 * k * (1.0 - k) * 4.0;
                s[REST].x = -0.95 * k;
            }
            // over the front edge, and everything in it
            (Step::Warn, Does::Tips) => {
                s[REST].x = 1.05 * ease(u);
                s[TILT].x = 0.05 * ease(u) + 0.015 * (t * 40.0).sin() * u;
            }
            (Step::Strike, Does::Tips) => {
                let back = span(t, 0.7, 1.7);
                s[REST].x = (1.05 + 0.25 * knock(t, 5.0)) * (1.0 - back);
                s[TILT].x = 0.12 * knock(t, 3.0);
            }
            // empty. It slides about on its own ice, and nothing it does makes any difference
            (_, Does::Adrift) => {
                s[TILT] = v(0.05 * (t * 2.1).sin(), 0.0, 0.08 * (t * 1.7).sin());
                s[TILT].z += 0.16 * l.flinch * (l.now * 21.0).sin();
                s[AT].y += 0.05 * (t * 3.1).sin().abs();
                s[REST].x += 0.10 * (t * 5.0).sin().abs();
            }
            (Step::Strike, Does::Scored) => {
                let k = knock(t, 2.4);
                s[TILT] = v(-0.22 * k, 0.0, 0.12 * k * (t * 14.0).sin());
                s[AT].z = -0.4 * k;
                s[REST].x += 0.5 * k;
            }
            // nice ice
            (Step::Strike, Does::Clean) => {
                let nods = span(t, 3.4, 3.9) * (1.0 - span(t, 4.4, 4.9));
                s[TILT].x = 0.10 * nods;
                s[REST].x += 0.32 * nods;
            }
            _ => {}
        }
        s
    }

    pub fn solve(f: &Fight, l: &Look, s: &Stance, out: &mut Vec<Xf>) {
        // (on the bank or in the water, it leans about the ground under its middle)
        let hull = at(s[AT], tilt(v(s[TILT].x, s[TILT].y, s[TILT].z)));
        out.clear();
        let lamp = if f.phase == 1 { 1.0 } else { 0.55 + 0.45 * (l.now * 2.4).sin().max(0.0) };
        out.push(Xf::new(hull).says(lamp));
        // over its front edge (or, for whoever wants to look inside, a hand's breadth up at the front)
        let tips = s[REST].x;
        let (hinge, turn) = if tips >= 0.0 { (machine::HINGE, -tips) } else { (machine::HINGE + v(0.0, 0.0, 2.6), -tips * 0.55) };
        let base = on(hull, hinge, Quat::from_rotation_x(turn));
        out.push(Xf::new(on(base, machine::HINGE - hinge, Quat::IDENTITY)));
        let spin = match (f.step, f.does(Kind)) {
            (Step::Strike, Does::Axle) => l.now * 19.0,
            (Step::Warn, Does::Surge | Does::Rockets) => l.now * 24.0,
            _ => l.gait * TAU,
        };
        let (x, y, z) = machine::AXLE;
        for (i, (sx, sz)) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].into_iter().enumerate() {
            // (they stay on the ground, as far as there is any)
            let p = hull.transform_point(v(x * sx, y, z * sz));
            let own = p.y - s[TILT].x.min(0.0).abs() * 0.4;
            let dip = if f.does(Kind) == Does::Axle { own } else { own.lerp(y, 0.8) };
            out.push(Xf::new(at(v(p.x, dip, p.z), hull.rotation * Quat::from_rotation_x(-spin * (1.0 + 0.02 * i as f32)))));
        }
        out.push(Xf::new(on(hull, machine::SLED_AT + v(0.0, s[REST].y, 0.0), Quat::from_rotation_x(-0.5 * s[REST].y))));
    }
}

pub fn moments(kind: BossKind) -> &'static [(u8, u8, Step, f32)] {
    use Step::*;
    match kind {
        BossKind::TheGoalie => &[
            (0, 0, Enter, 0.40), (0, 0, Strike, 0.10), (0, 0, Strike, 0.60), (0, 1, Warn, 0.90), (0, 1, Strike, 0.40),
            (0, 3, Warn, 0.70), (0, 3, Strike, 0.30), (0, 4, Strike, 0.06), (0, 4, Strike, 0.40), (0, 4, Rest, 0.50),
        ],
        BossKind::TheSnowman => &[
            (0, 0, Enter, 0.15), (0, 0, Strike, 0.20), (0, 1, Warn, 0.25), (0, 1, Warn, 0.80), (0, 1, Strike, 0.30), (0, 1, Rest, 0.40),
            (0, 3, Warn, 0.85), (0, 3, Strike, 0.50), (1, 0, Strike, 0.60), (1, 1, Warn, 0.90), (1, 1, Strike, 0.35),
        ],
        _ => &[
            (0, 0, Enter, 0.47), (0, 0, Strike, 0.50), (0, 1, Warn, 0.90), (0, 1, Strike, 0.30), (0, 2, Strike, 0.50), (1, 0, Strike, 0.40),
            (2, 1, Warn, 0.95), (2, 1, Strike, 0.10), (2, 2, Strike, 0.30), (2, 3, Strike, 0.10), (2, 4, Strike, 0.80),
        ],
    }
}
