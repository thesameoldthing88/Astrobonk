//! How he skates. A push is worth a dozen steps: out to the side and back with one leg, all of him
//! over the other, and then for a long time nothing, for that is the point of it. He leans into a
//! curve as far as it asks him to; and when he wants to stop he puts both boots across, sits down
//! on nothing, and looks where the snow goes.

use super::{ease, smooth, Drive, Pose, Stance, GROUND, SOLE};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Metres he covers on a push of each leg at a run on the ice.
const STROKE: f32 = 9.5;

#[derive(Clone, Copy, Default)]
pub(super) struct Skate {
    /// All of these are eased, 0..1: on the ice, still pushing, stopping hard.
    on: f32,
    push: f32,
    stop: f32,
    /// How hard the curve pulls (+ to his right), and which shoulder goes first in a stop.
    curve: f32,
    side: f32,
}

impl Skate {
    /// How fast the cycle turns: `run` as if on foot, or long and slow. `gain` is what his speed is
    /// doing, in his own frame (m/s²).
    pub fn step(&mut self, d: &Drive, gain: Vec2, run: f32, dt: f32) -> f32 {
        let foot = d.ice && d.stance == Stance::Foot;
        let speed = d.vel.length();
        let way = d.vel.normalize_or(Vec2::Y);
        let along = gain.dot(way);
        // (in the air he keeps what he was doing on the ice)
        if d.grounded || !foot {
            ease(&mut self.on, f32::from(foot), 9.0, dt);
            ease(&mut self.push, f32::from(speed > 0.6 && along > -1.6), 5.0, dt);
            ease(&mut self.stop, f32::from(foot && along < -13.0 && speed > 0.9), if along < -13.0 { 20.0 } else { 6.5 }, dt);
        }
        // across the way he goes, seen from himself: what turns him
        let across = (gain - way * along).x.clamp(-45.0, 45.0);
        ease(&mut self.curve, if foot && d.grounded { across / 45.0 * smooth(2.0, 9.0, speed) } else { 0.0 }, 7.0, dt);
        if self.stop < 0.1 {
            self.side = if self.curve < 0.0 { -1.0 } else { 1.0 };
        }
        let pace = speed / STROKE * 0.5 + 0.35 * smooth(0.3, 2.0, speed);
        run + (pace * self.push - run) * self.on
    }

    pub fn pose(&self, p: Pose, d: &Drive, t: f32, phase: f32, pace: f32) -> Pose {
        if self.on < 1e-3 {
            return p;
        }
        let rest = Pose::REST;
        let much = smooth(0.05, 0.75, pace);
        let hard = self.push * much;
        // ---- the glide he always comes back to: low, one boot a little ahead, hands out
        let sway = (t * 1.7).sin();
        let mut g = Pose {
            hand: [Vec3::new(-0.47, -0.20 + 0.02 * sway, 0.10), Vec3::new(0.47, -0.20 - 0.02 * sway, 0.10)],
            foot: [rest.foot[0] + Vec3::new(0.035, 0.0, -0.10), rest.foot[1] + Vec3::new(-0.035, 0.0, 0.08)],
            bob: Vec3::new(0.0, -0.055, 0.0),
            body: Vec3::new(-0.24, 0.0, 0.02 * sway),
            head: Vec3::new(0.20, 0.0, 0.0),
            ..rest
        };
        // ---- a push: the one leg goes out and back and comes off the ice at the end of it
        let left = phase < 0.5;
        let u = (phase * 2.0).fract();
        let s = if left { -1.0 } else { 1.0 };
        let (goes, stays) = if left { (0, 1) } else { (1, 0) };
        let out = (PI * u.powf(0.80)).sin();
        let lift = smooth(0.52, 0.74, u) * (1.0 - smooth(0.80, 1.0, u));
        g.foot[goes] = rest.foot[goes] + Vec3::new(s * 0.33 * out - s * 0.05, 0.135 * lift, 0.32 * out * smooth(0.0, 0.6, u)) * hard + (g.foot[goes] - rest.foot[goes]) * (1.0 - hard);
        g.toe[goes] = -0.55 * lift * hard;
        g.foot[stays] = g.foot[stays].lerp(rest.foot[stays] + Vec3::new(s * 0.115, 0.0, -0.06), hard);
        // all of him over the one that stays, and across to the other
        let over = -s * out;
        g.bob += Vec3::new(over * 0.115, -0.045 * out + 0.02, 0.0) * hard;
        g.body += Vec3::new(-0.17 - 0.05 * out, over * -0.30, over * -0.16) * hard;
        g.head += Vec3::new(0.10, over * 0.26, over * 0.10) * hard;
        // arms like a speed skater's: across in front, and out behind
        let swing = (phase * TAU + 0.35).sin();
        for (i, k) in [(0usize, -1.0f32), (1, 1.0)] {
            let a = -swing * k;
            let front = a.max(0.0);
            let hand = Vec3::new(k * (0.40 - 0.30 * front), -0.20 + 0.10 * a.abs(), -0.36 * front + 0.38 * (-a).max(0.0));
            g.hand[i] = g.hand[i].lerp(hand, 0.88 * hard);
        }
        // ---- a curve lays him down on it, the inside hand all but on the ice
        let c = self.curve;
        g.whole.z -= c * 0.62;
        g.body.z += c * 0.20;
        g.head.z += c * 0.24;
        g.bob.y -= 0.05 * c.abs();
        let inside = usize::from(c > 0.0);
        let low = Vec3::new((inside as f32 * 2.0 - 1.0) * 0.50, -0.42, -0.02);
        g.hand[inside] = g.hand[inside].lerp(low, smooth(0.25, 0.8, c.abs()) * 0.85);
        // ---- the stop: side-on, both boots across, sat back against it
        if self.stop > 1e-3 {
            // (he faces where he wants to go, which is back: so the way he is going is behind him)
            let back = if d.vel.y < 0.0 { 1.0 } else { -1.0 };
            let k = self.side;
            let brake = Pose {
                hand: [Vec3::new(-0.56, 0.08, -0.12), Vec3::new(0.56, 0.02, -0.12)],
                foot: [Vec3::new(-0.225, GROUND + SOLE, -0.03), Vec3::new(0.225, GROUND + SOLE, 0.05)],
                toe: [0.22, 0.22],
                bob: Vec3::new(0.0, -0.17, 0.0),
                body: Vec3::new(-0.30, 0.22 * k * back, 0.10 * k),
                head: Vec3::new(0.12, -0.85 * k * back, 0.0),
                whole: Vec3::new(0.0, 1.45 * k, -0.42 * k * back),
                ..rest
            };
            g = g.toward(brake, self.stop);
        }
        p.toward(g, self.on)
    }
}
