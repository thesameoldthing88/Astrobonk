//! The three of Brrrr-9: headlamps and what they look for, the one way over a wall of snow, and
//! everything that flies when something that weighs four tons does not stop in time. (The wall itself
//! is made of snow, and stands with the rest of it: `worlds::brrrr9::looks`.)

use super::*;
use crate::bosses::{resurfacer, snowman};
use crate::worlds::brrrr9::lay;

/// What the edges of this world throw up.
const SNOW: Vec3 = Vec3::new(1.12, 1.24, 1.32);
const SNOW_LOW: Vec3 = Vec3::new(0.58, 0.86, 1.0);
const LAMP: Vec3 = Vec3::new(1.75, 1.45, 0.92);
const CORAL: Vec3 = Vec3::new(1.7, 0.42, 0.30);

/// Snow, thrown.
fn flake(b: &mut Bits, at: Vec3, up: Vec3, vel: Vec3, size: f32, life: f32) {
    b.add(Bit::new(Form::Puff, at, up, size, life, SNOW).to(SNOW_LOW).vel(vel).drag(1.5).falls(9.0).spin(vel.x * 3.0, 0.0).filler());
}

/// So much of it, all the way round.
fn heap(b: &mut Bits, planet: &CurrentPlanet, at: Vec3, n: usize, out: f32, high: f32, size: f32) {
    let foot = planet.surface_point(at);
    let (x, z) = sphere::tangent_frame(at);
    for i in 0..n {
        let a = (i as f32 + hash(i, 91)) / n as f32 * TAU;
        let o = x * a.cos() + z * a.sin();
        flake(b, foot + o * 0.6 + at * 0.3, at, o * out * (0.5 + 0.8 * hash(i, 92)) + at * high * (0.3 + 0.8 * hash(i, 93)), size * (0.6 + 0.8 * hash(i, 94)), 0.6 + 0.6 * hash(i, 95));
    }
}

/// Lies under everything anybody warns of.
pub fn beneath(b: &mut Bits, planet: &CurrentPlanet, f: &Fight, dir: Vec3, taste: &Taste) {
    use BossKind::TheResurfacer as It;
    // ---- its two lamps, once the others are out
    let dark = 1.0 - resurfacer::lamps(f);
    if dark > 0.0 && !coming(It, f) && f.does(It) != Does::Axle {
        let seen = f.does(It) == Does::Hunts && f.extra > 0.5;
        headlamps(b, planet, f, dir, dark, seen);
    }
    // ---- the way over: gold, and it runs to where one jumps
    let tips = f.does(It) == Does::Tips && f.step != Step::Enter;
    if tips {
        let (from, way) = if f.step == Step::Warn { (dir, f.way) } else { (f.mark, flat(f.aim, f.mark)) };
        let r = resurfacer::wall(f).unwrap_or(2.5);
        let on = if f.step == Step::Warn { ease(f.through(It) * 1.6) } else { 1.0 };
        let half = resurfacer::RAMP.0 * 0.5;
        let far = (r + 46.0).min(planet.radius * 2.6);
        let march = if taste.calm { 0.0 } else { (taste.clock * 1.1).fract() * 3.4 };
        let mut s = (r / 3.4).ceil() * 3.4 + 3.4 - march;
        while s < far {
            let k = on * (1.0 - (s - r) / 46.0).clamp(0.0, 1.0).sqrt();
            // (it points at where one wants to be going: at the wall)
            let row = |u: f32| {
                let back = s + u.abs() * 0.95;
                [back, back + 0.75].map(|q| (on_ground(planet, beside(planet, from, way, q, u * half), 0.10), WARM * 1.15, 0.80 * k))
            };
            b.floor([row(-1.0), row(0.0), row(1.0)]);
            s += 3.4;
        }
        for side in [-1.0f32, 1.0] {
            let n = ((far - r) / 1.6) as usize;
            b.floor((0..=n).map(|i| {
                let s = r + 1.2 + i as f32 * 1.6;
                let k = 0.75 * on * (1.0 - i as f32 / n.max(1) as f32).sqrt();
                [half, half + 0.16].map(|w| (on_ground(planet, beside(planet, from, way, s, side * w), 0.10), WARM, k))
            }));
        }
    }
}

fn headlamps(b: &mut Bits, planet: &CurrentPlanet, f: &Fight, dir: Vec3, k: f32, seen: bool) {
    let (long, half) = resurfacer::BEAM;
    let col = if seen { WHITE_HOT.lerp(LAMP, 0.35) } else { LAMP };
    const COLS: usize = 10;
    const ROWS: usize = 15;
    // on the ice: two pools that run into one, soft at both sides
    for c in 0..COLS {
        let edge = |c: usize| 2.0 * c as f32 / COLS as f32 - 1.0;
        let (w0, w1) = (edge(c), edge(c + 1));
        b.floor((0..=ROWS).map(|i| {
            let u = i as f32 / ROWS as f32;
            let s = 3.2 + (long * 1.08 - 3.2) * u;
            let wide = 1.1 + s * half.tan();
            let corner = |w: f32| {
                let side = (1.0 - w.abs()).powf(0.7);
                let two = 0.72 + 0.28 * ((w.abs() - 0.45).abs() / 0.45).min(1.0).mul_add(-1.0, 1.0);
                let a = k * side * two * (1.0 - u).powf(0.8) * (u * 9.0).min(1.0) * if seen { 0.52 } else { 0.36 };
                (on_ground(planet, beside(planet, dir, f.way, s, w * wide), 0.07), col, a)
            };
            [corner(w0), corner(w1)]
        }));
    }
    // and in the air, from the glass outward: a hot core and a soft coat
    let q = sphere::frame_quat(dir, f.way);
    let across = q * Vec3::X;
    let foot = planet.surface_point(dir);
    for side in [-1.0f32, 1.0] {
        let glass = foot + q * Vec3::new(0.74 * side, 2.16, -3.0);
        for (size, alpha) in [(1.0, 0.09), (0.5, 0.12)] {
            for s in [7.0f32, 13.0] {
                b.pane((0..=6).map(|i| {
                    let u = 2.0 * i as f32 / 6.0 - 1.0;
                    let to = beside(planet, dir, f.way, s, side * 1.0 + u * s * 0.26 * size);
                    let a = alpha * k * (1.0 - u.abs()).sqrt();
                    [(glass + across * (u * 0.40 * size), col, a), (on_ground(planet, to, 0.3), col, 0.0)]
                }));
            }
        }
    }
}

/// A step has begun: what that throws up.
pub fn thrown(b: &mut Bits, planet: &CurrentPlanet, kind: BossKind, f: &Fight, dir: Vec3, lands: &mut dyn FnMut(&mut Bits, Vec3, f32, f32)) {
    let max = SHAKE_ENEMY_SLAM_MAX;
    let foot = planet.surface_point(dir);
    match (f.step, f.does(kind)) {
        // ---- the Goalie
        (Step::Strike, Does::Serves) => {
            for i in 0..8 {
                flake(b, foot + dir * 2.4 + f.way * 1.4, dir, f.way * (4.0 + 6.0 * hash(i, 3)) + dir * 2.0 * hash(i, 4), 0.26, 0.5);
            }
        }
        (Step::Strike, Does::Drops) => {
            lands(b, dir, 2.6, max * 0.8);
            heap(b, planet, dir, 26, 9.0, 3.0, 0.46);
        }
        (Step::Strike, Does::OutOfOrder) => {
            lands(b, dir, 2.4, max);
            heap(b, planet, dir, 20, 5.0, 5.0, 0.5);
            b.shatter(foot + dir * 1.8, dir, Vec3::new(1.0, 1.7, 1.9), 7);
        }
        // ---- the Snowman
        (Step::Strike, Does::Throws) => heap(b, planet, sphere::offset_dir(dir, f.way, 2.4, planet.radius), 14, 4.0, 5.0, 0.42),
        (Step::Rest, Does::Throws) => heap(b, planet, dir, 12, 3.0, 6.0, 0.5),
        (Step::Strike, Does::Flops) => {
            lands(b, dir, snowman::FLOP_R, max);
            heap(b, planet, dir, 40, 11.0, 6.0, 0.8);
        }
        (Step::Strike, Does::Tumbles) => heap(b, planet, dir, 10, 4.0, 3.0, 0.4),
        // ---- the Resurfacer
        (Step::Strike, Does::Axle) => {
            let nose = resurfacer::nose(dir, f.way, planet.radius);
            lands(b, nose, 3.0, max);
            heap(b, planet, nose, 26, 5.0, 12.0, 0.7);
        }
        (Step::Strike, Does::Surge | Does::Rockets) => heap(b, planet, sphere::offset_dir(dir, -f.way, 2.6, planet.radius), 22, 6.0, 4.0, 0.7),
        (Step::Strike, Does::Tips) => {
            lands(b, dir, 5.0, max);
            heap(b, planet, dir, 44, 12.0, 8.0, 1.1);
        }
        (Step::Strike, Does::Scored) => {
            let goal = f.aim;
            heap(b, planet, goal, 30, 6.0, 12.0, 0.8);
            b.cheer(planet.surface_point(goal) + goal * 1.5, goal, 26, 12.0, CORAL);
            b.ring(planet.surface_point(goal) + goal * 0.3, goal, 12.0, 0.7, 0.10, SNOW);
            lands(b, goal, 2.0, max);
        }
        (Step::Enter, _) if f.phase > 0 => heap(b, planet, dir, 24, 7.0, 6.0, 0.7),
        _ => {}
    }
}

/// On the stroke the lamps come on again, and there it stands, in its own steam.
pub fn arrives(b: &mut Bits, planet: &CurrentPlanet, dir: Vec3, way: Vec3) {
    heap(b, planet, dir, 40, 9.0, 5.0, 1.0);
    let foot = planet.surface_point(dir);
    let q = sphere::frame_quat(dir, way);
    for side in [-1.0f32, 1.0] {
        let glass = foot + q * Vec3::new(0.74 * side, 2.16, -3.2);
        b.glint(glass, 2.6, 0.45, LAMP * 1.6);
        for i in 0..5 {
            b.smoke(foot + q * Vec3::new(1.3 * side, 0.6, 0.6 * i as f32 - 1.2), dir, q * Vec3::new(3.0 * side, 1.4, 0.0) * (0.6 + 0.5 * hash(i, 7)), 0.7, 1.1, Vec3::splat(1.1), SNOW_LOW);
        }
    }
    b.ring(foot + dir * 0.25, dir, 12.0, 0.5, 0.06, SNOW);
}

/// What goes on for as long as they do: one of thirty a second.
#[allow(clippy::too_many_arguments)]
pub fn stirs(b: &mut Bits, planet: &CurrentPlanet, kind: BossKind, f: &Fight, dir: Vec3, out: Vec3, p: f32, q: f32) {
    let foot = planet.surface_point(dir);
    let side = f.way.cross(dir);
    let on_ice = lay::snow(dir) < 0.0;
    match (kind, f.step, f.does(kind)) {
        (BossKind::TheSnowman, Step::Strike, Does::Throws) => {
            let Some((at, way)) = snowman::whereabouts(f, planet.radius) else { return };
            let r = snowman::head(f);
            let ground = planet.surface_point(at);
            let across = way.cross(at);
            flake(b, ground - way * r * 0.6 + across * r * (p * 2.0 - 1.0), at, -way * 3.0 + across * (p * 2.0 - 1.0) * 4.0 + at * (2.0 + 4.0 * q), 0.18 + 0.30 * r * q, 0.7);
        }
        (BossKind::TheSnowman, Step::Strike, Does::Tumbles) => flake(b, foot + out * 0.8, dir, out * 2.0 - f.way * 4.0 + dir * 4.0 * q, 0.3 + 0.3 * p, 0.6),
        (BossKind::TheResurfacer, step, does) if step != Step::Enter => {
            let fast = matches!(does, Does::Surge | Does::Rockets) && step == Step::Strike;
            let drives = matches!(does, Does::Shift | Does::Hunts | Does::ToCentre | Does::Clean);
            if fast {
                for s in [-1.0f32, 1.0] {
                    let at = foot + side * s * 1.5 - f.way * (1.0 + 2.0 * p);
                    flake(b, at, dir, side * s * (4.0 + 5.0 * q) - f.way * 5.0 + dir * (2.0 + 5.0 * p), 0.30 + 0.45 * q, 0.8);
                }
            } else if drives && q < 0.35 {
                // steam off the warm water behind it
                b.smoke(foot - f.way * 3.2 + side * (p * 2.0 - 1.0) * 1.4 + dir * 0.2, dir, dir * 1.0 - f.way * 0.4, 0.34, 1.2, Vec3::splat(0.95), SNOW_LOW * 0.7);
            }
            // whatever it has run hot with comes out at the top
            if step == Step::Rest && matches!(does, Does::Surge | Does::Rockets) || does == Does::Axle {
                let at = foot + sphere::frame_quat(dir, f.way) * Vec3::new((p * 2.0 - 1.0) * 0.8, 2.2, -2.2);
                b.smoke(at, dir, dir * (2.4 + 2.0 * q) + out * 0.6, 0.42, 1.0, Vec3::splat(1.15), Vec3::splat(0.6));
            }
            if step == Step::Strike && does == Does::Axle && p < 0.5 {
                // (its front wheels are still trying)
                let at = planet.surface_point(resurfacer::nose(dir, f.way, planet.radius));
                b.chip(at + out * 0.6, dir, out * 3.0 + dir * (4.0 + 5.0 * q) + f.way * 2.0, 0.12 + 0.10 * q, SNOW_LOW);
            }
            if does == Does::Adrift {
                let v = f.mark.length();
                if on_ice && v > 5.0 && q < v / 20.0 {
                    flake(b, foot + out * 1.8, dir, out * 2.0 + f.mark * 0.3 + dir * 3.0 * p, 0.34, 0.6);
                }
            }
        }
        _ => {}
    }
}
