//! What is drawn round them, on every machine with a picture. None of it is a rule: it reads what
//! they are up to (`EnemyVis`) and what was said about them (`NeighbourFxMsg`), and paints that.
//! What hurts wears the danger paint (`peril`); a pop, a beep or a sweet is cream and party paper.

use super::*;
use crate::bits::{Bit, Bits, Shape, CREAM, GOLD};
use crate::enemies::Boss;
use crate::fx::Shake;
use crate::peril;
use crate::prints::Tracks;
use crate::remote::RemoteAstronaut;
use std::collections::HashMap;

/// Out of a party shop: what a piñata is made of and what is in it.
const PAPER: [Vec3; 5] = [
    Vec3::new(1.0, 0.13, 0.32),
    Vec3::new(0.05, 0.62, 0.66),
    Vec3::new(1.0, 0.62, 0.05),
    Vec3::new(0.34, 0.70, 0.10),
    Vec3::new(0.62, 0.20, 0.85),
];

/// Who has been pointed at, as far as this machine has heard: for how long yet.
#[derive(Resource, Default)]
pub struct Errands(Vec<(Entity, f32)>);

/// What this machine last saw of one of them.
#[derive(Clone, Copy, Default)]
pub struct Seen {
    state: u8,
    at: Vec3,
    /// Bits that come by the second: what is left over.
    owed: f32,
}

/// So many a second, whatever the frame rate.
fn many(owed: &mut f32, rate: f32, dt: f32) -> usize {
    *owed += rate * dt;
    let n = owed.max(0.0) as usize;
    *owed -= n as f32;
    n.min(12)
}

/// EVERY machine with a picture: what was said of them.
#[allow(clippy::too_many_arguments)]
pub fn happens(
    mut said: MessageReader<NeighbourFxMsg>,
    planet: Option<Res<CurrentPlanet>>,
    mut bits: ResMut<Bits>,
    mut shake: ResMut<Shake>,
    mut errands: ResMut<Errands>,
    me: Query<&PlayerId, With<LocalPlayer>>,
    crowd: Query<(Entity, &Enemy), (Without<crate::interact::Pot>, Without<Boss>, Without<crate::bosses::Part>)>,
) {
    let Some(planet) = planet else {
        said.clear();
        return;
    };
    let (b, rng) = (&mut *bits, &mut rand::thread_rng());
    let ground = |d: Vec3| planet.surface_point(d);
    for m in said.read() {
        match m.fx {
            NeighbourFx::Opened { dir, size } => {
                // like a cork
                let big = SHROOM_SCALE[size.min(2) as usize];
                let at = ground(dir) + dir * 0.62 * big;
                b.add(Bit::new(Shape::Burst { points: 9 }, at, dir, 0.80 * big, 0.17, CREAM * 1.7));
                b.ring(ground(dir), dir, 1.7 * big, 0.34, 0.10 * big, CREAM * 1.2);
                b.dust(ground(dir), dir, Vec3::ZERO, 5, 2.2 * big, 0.17 * big);
                let paint = [Vec3::new(0.62, 0.024, 0.095), Vec3::new(0.010, 0.13, 0.21), Vec3::new(1.0, 0.86, 0.60), GOLD];
                for i in 0..(3.0 + 3.5 * big) as usize {
                    let out = (anyhow(dir, rng) + dir * rng.gen_range(0.8..1.9)) * rng.gen_range(2.6..4.6) * big.sqrt();
                    b.chip(at, dir, out, rng.gen_range(0.10..0.17) * big, paint[i % paint.len()]);
                }
            }
            NeighbourFx::Coughed { dir } => {
                b.dust(ground(dir) + dir * 0.6, dir, Vec3::ZERO, 12, 5.0, 0.34);
                b.ring(ground(dir), dir, 3.2, 0.40, 0.16, CREAM);
            }
            NeighbourFx::Burst { dir, full } => {
                // it goes off like a bag of flour
                let at = ground(dir) + dir * 1.0;
                b.add(Bit::new(Shape::Burst { points: 11 }, at, dir, 1.5 + 1.2 * full, 0.20, CREAM * 1.7));
                b.ring(ground(dir), dir, 3.0 + 4.0 * full, 0.50, 0.24, CREAM);
                b.dust(ground(dir), dir, Vec3::ZERO, 10 + (18.0 * full) as usize, 4.0 + 3.0 * full, 0.36);
                for i in 0..12 + (16.0 * full) as usize {
                    let out = (anyhow(dir, rng) + dir * rng.gen_range(0.8..2.2)) * rng.gen_range(3.0..6.0);
                    let stripe = if i % 2 == 0 { Vec3::new(0.75, 0.62, 0.42) } else { Vec3::new(0.55, 0.07, 0.05) };
                    b.chip(at, dir, out, rng.gen_range(0.13..0.26), stripe);
                }
            }
            NeighbourFx::Points { from, to } => {
                // (whoever is there now; if nobody is, somebody is on his way up, under a crack)
                let who = crowd
                    .iter()
                    .filter(|(_, e)| !matches!(e.kind, EnemyKind::StaticHerald) && e.dir.dot(from) < 0.99999)
                    .map(|(id, e)| (id, sphere::arc_dist(e.dir, to, planet.radius)))
                    .filter(|(_, arc)| *arc < 2.5)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((who, _)) = who {
                    errands.0.push((who, HERALD_POINTS + HERALD_FETCH.2));
                }
            }
            NeighbourFx::Sweet { dir } => {
                let at = ground(dir) + dir * 1.0;
                for i in 0..4 {
                    let out = (anyhow(dir, rng) + dir * rng.gen_range(1.0..2.4)) * rng.gen_range(2.0..3.6);
                    b.chip(at, dir, out, rng.gen_range(0.09..0.15), PAPER[(i + rng.gen_range(0..5)) % 5]);
                }
                b.glint(at + dir * 0.3, 0.55, 0.22, GOLD * 2.0);
            }
            NeighbourFx::PartyOver { dir, broke } => {
                let at = ground(dir) + dir * 1.1;
                let n = if broke { 46 } else { 14 };
                for i in 0..n {
                    let out = (anyhow(dir, rng) * rng.gen_range(0.4..1.3) + dir * rng.gen_range(1.0..2.4)) * rng.gen_range(2.4..5.6);
                    b.chip(at, dir, out, rng.gen_range(0.10..0.20), PAPER[i % 5]);
                }
                if broke {
                    b.add(Bit::new(Shape::Burst { points: 13 }, at, dir, 2.1, 0.22, GOLD * 2.2));
                    b.ring(ground(dir), dir, 5.0, 0.55, 0.20, GOLD * 1.6);
                    b.cheer(at, dir, 14, 6.5, GOLD * 1.8);
                } else {
                    // up, and away
                    b.dust(ground(dir), dir, Vec3::ZERO, 16, 5.0, 0.30);
                    b.ring(ground(dir), dir, 3.6, 0.40, 0.18, CREAM);
                    b.add(Bit::new(Shape::Star, at + dir * 0.8, dir, 0.7, 0.5, GOLD * 2.0).vel(dir * 2.4).spin(0.2, 3.0));
                }
            }
            NeighbourFx::Thrown { who, .. } => {
                if me.iter().any(|id| id.0 == who) {
                    shake.add(0.45);
                }
            }
            // (nothing at all: that is what is the matter with it)
            NeighbourFx::Grabbed { .. } => {}
            NeighbourFx::Unplugged { dir, many } => {
                // all of its tape at once, by the metre
                let at = ground(dir) + dir * 0.7;
                b.add(Bit::new(Shape::Burst { points: 9 }, at, dir, 1.1 + 0.06 * many as f32, 0.18, CREAM * 1.7));
                b.ring(ground(dir), dir, 2.0 + 0.16 * many as f32, 0.42, 0.14, CREAM);
                for i in 0..8 + 2 * many as usize {
                    let out = (anyhow(dir, rng) * rng.gen_range(0.5..1.4) + dir * rng.gen_range(1.0..2.8)) * rng.gen_range(2.2..4.8);
                    let col = if i % 4 == 3 { Vec3::new(0.80, 0.74, 0.60) } else { Vec3::new(0.16, 0.075, 0.045) };
                    b.chip(at, dir, out, rng.gen_range(0.10..0.21), col);
                }
            }
        }
    }
}

/// EVERY machine with a picture, every frame: what goes on as long as they do.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn show(
    time: Res<Time>,
    save: Res<crate::save::MetaSave>,
    planet: Option<Res<CurrentPlanet>>,
    mut bits: ResMut<Bits>,
    mut tracks: ResMut<Tracks>,
    mut errands: ResMut<Errands>,
    here: Query<&Player>,
    there: Query<&RemoteAstronaut>,
    lens: Query<&Transform, (With<crate::player::PlayerRig>, Without<Player>)>,
    q: Query<(Entity, &Enemy, &EnemyVis, &PoseMemo, &Transform), (Without<Player>, Without<Buried>)>,
    crowd: Query<(&Enemy, &Transform), Without<Player>>,
    mut seen: Local<HashMap<Entity, Seen>>,
) {
    let Some(planet) = planet else { return };
    if planet.is_changed() {
        seen.clear();
        errands.0.clear();
    }
    let (dt, now) = (time.delta_secs(), time.elapsed_secs_wrapped());
    if dt <= 0.0 {
        return;
    }
    let (b, a11y, rng) = (&mut *bits, &save.accessibility, &mut rand::thread_rng());
    let eye = lens.iter().next().map(|tf| tf.translation);
    let men: Vec<Vec3> = here.iter().map(|p| p.dir).chain(there.iter().map(|r| r.dir)).collect();
    let nearest = |d: Vec3| men.iter().copied().max_by(|x, y| x.dot(d).total_cmp(&y.dot(d))).unwrap_or(d);
    seen.retain(|e, _| q.contains(*e));
    // who goes round whom: chalk on the ground, or nobody knows that he is in the middle of something
    for m in &men {
        let near = |d: Vec3| nearest(d) == *m && sphere::arc_dist(d, *m, planet.radius) < ORBITER_RING * 1.6;
        let them: Vec<(f32, f32)> = q
            .iter()
            .filter(|(_, e, vis, ..)| e.kind == EnemyKind::OrbiterWisp && matches!(vis.state, wisp::CIRCLES | wisp::AIMS) && near(e.dir))
            .map(|(_, e, vis, memo, _)| (wisp::bearing(*m, e.dir), if vis.state == wisp::AIMS { (memo.age / ORBITER_AIM).clamp(0.05, 1.0) } else { 0.0 }))
            .collect();
        if !them.is_empty() {
            peril::orbit(b, &planet, *m, ORBITER_RING, &them, 1.0);
        }
    }
    for (id, e, vis, memo, tf) in &q {
        if !is_one(e.kind) {
            continue;
        }
        let up = e.dir;
        let ground = planet.surface_point(up);
        let fresh = !seen.contains_key(&id);
        let was = seen.entry(id).or_insert(Seen { state: vis.state, at: up, owed: 0.0 });
        let changed = !fresh && was.state != vis.state;
        let before = std::mem::replace(&mut was.state, vis.state);
        match e.kind {
            EnemyKind::Splitshroom => {
                if changed && before == shroom::HOPS {
                    b.dust(ground, up, Vec3::ZERO, 5, 1.8 * e.scale, 0.15 * e.scale);
                }
            }
            EnemyKind::ChorusNode => {
                let lamp = tf.transform_point(Vec3::new(-0.08, 0.0, 0.10));
                if changed {
                    // the beep goes out to whoever it is for
                    let to = flat(nearest(up) - up, up);
                    let from = Quat::from_axis_angle(up, -0.95) * to;
                    for i in 0..3 {
                        let far = 1.7 + 1.0 * i as f32;
                        b.add(Bit::new(Shape::Arc { from, sweep: 1.9, width: 0.17 }, ground, up, far, 0.50, CREAM * 1.45).after(0.085 * i as f32));
                    }
                    b.glint(lamp, 1.25, 0.34, Vec3::new(1.0, 0.16, 0.08) * 2.4);
                }
            }
            EnemyKind::OrbiterWisp => {
                let eye = tf.transform_point(Vec3::new(0.0, 0.0, -0.36));
                match vis.state {
                    wisp::AIMS => {
                        let t = (memo.age / ORBITER_AIM).clamp(0.0, 1.0);
                        b.add(Bit::new(Shape::Glint, eye, up, 0.25 + 0.75 * t * t, 1.0, b.foe * 2.2).spin(now * 2.0, 0.0).held());
                    }
                    wisp::DIZZY => {
                        if changed {
                            b.add(Bit::new(Shape::Burst { points: 7 }, tf.translation, up, 0.85, 0.16, CREAM * 1.7));
                            b.dust(ground, up, Vec3::ZERO, 7, 2.6, 0.20);
                            b.shatter(tf.translation, up, Vec3::new(0.30, 0.34, 0.42), 4);
                        }
                        let (t, o) = sphere::tangent_frame(up);
                        for i in 0..3 {
                            let a = now * 5.2 + i as f32 * TAU / 3.0;
                            let at = tf.translation + up * 0.55 * e.scale + (t * a.cos() + o * a.sin()) * 0.50 * e.scale;
                            b.add(Bit::new(Shape::Star, at, up, 0.15, 1.0, GOLD * 1.9).spin(a, 0.0).held());
                        }
                    }
                    wisp::CIRCLES if changed && before == wisp::AIMS => {
                        b.add(Bit::new(Shape::Burst { points: 6 }, eye, up, 0.55, 0.11, b.foe * 1.8));
                    }
                    _ => {}
                }
            }
            EnemyKind::Graviton if matches!(vis.state, vacuum::WINDS_UP | vacuum::BREATHES) => {
                let t = if vis.state == vacuum::BREATHES { 1.0 } else { (memo.age / VAC_WINDUP).clamp(0.0, 0.99) };
                peril::breath(b, &planet, up, vis.heading, VAC_HALF, (1.5, VAC_REACH), t, now, a11y.high_contrast);
                if t >= 1.0 {
                    draught(b, &planet, e, vis, tf, memo.age, now, &mut was.owed, dt, rng);
                }
            }
            EnemyKind::Tidewalker => {
                // it has left tracks
                let step = 0.62 * e.scale;
                let gap = sphere::arc_dist(was.at, up, planet.radius);
                if fresh || gap > 40.0 {
                    was.at = up;
                } else if gap > step {
                    let sun = b.sun.map_or(Vec3::Y, |s| s.toward);
                    for i in 0..(gap / step) as usize {
                        let d = sphere::step_toward(was.at, up, i as f32 * step / planet.radius);
                        tracks.stood(&planet, d, flat(up - d, d), 0.30 * e.scale, sun);
                    }
                    was.at = up;
                }
                if vis.state & gnome::STONE != 0 && vis.state & gnome::STONE != gnome::STONE {
                    for _ in 0..many(&mut was.owed, 22.0, dt) {
                        let high = (vis.state >> 3 & 15) as f32 / 15.0 * 2.3 * e.scale;
                        let out = anyhow(up, rng);
                        b.puff(ground + up * high + out * 0.45 * e.scale, up, out * 0.5 - up * 0.4, rng.gen_range(0.12..0.22), 0.5);
                    }
                }
            }
            EnemyKind::StaticHerald => {
                // The one cold light in the place is the one on her spectacles, at the corner of the
                // one on the right, whichever way she holds her head. It is as big in the picture from
                // the far side of a crowd as it is from here, which is how to find her again.
                if let Some(eye) = eye {
                    let head = tf.transform_point(Vec3::new(0.0, 1.10, -0.02));
                    let far = eye.distance(head);
                    let way = (eye - head).normalize_or(up);
                    let glass = head + (way * 0.40 + up.cross(way).normalize_or_zero() * 0.12 + up * 0.08) * e.scale;
                    let flick = if a11y.photosensitive { 1.0 } else { 0.92 + 0.08 * (now * 7.3 + tf.translation.x).sin() };
                    let size = (far * 0.038).clamp(0.30, 1.35) * flick;
                    b.add(Bit::new(Shape::Glint, glass, up, size, 1.0, Vec3::new(0.46, 0.74, 1.0) * 1.9).spin(0.35 + 0.05 * now, 0.0).held());
                }
                // how far it is quiet, for whoever has the sound off: a chalk line, broken like a
                // library's "please wait here"
                let me = here.iter().next().map_or(f32::MAX, |p| sphere::arc_dist(p.dir, up, planet.radius));
                let near = ((HERALD_HUSH.0 + 9.0 - me) / 7.0).clamp(0.0, 1.0);
                if near > 0.0 {
                    peril::hush(b, &planet, up, HERALD_HUSH.0, now, near);
                }
            }
            EnemyKind::GlowsporeHorror if vis.state != pinata::ROCKS => {
                if changed && vis.state == pinata::BOLTS && before == pinata::RUNS {
                    // ...and that was all you were ever going to see of it but its back
                    b.add(Bit::new(Shape::Burst { points: 9 }, ground + up * 0.4 - memo.heading, up, 0.9, 0.18, CREAM * 1.7));
                    b.dust(ground, up, -memo.heading, 14, 4.5, 0.26);
                }
                if changed && before == pinata::LEAPS {
                    b.dust(ground, up, Vec3::ZERO, 9, 3.4, 0.24);
                }
                if vis.state != pinata::RUNS {
                    // so fast that it leaves some of itself behind
                    for i in 0..4 {
                        let back = tf.translation + up * (0.75 * i as f32 - 0.9) * 0.55 * e.scale - memo.heading * 0.6;
                        let long = 2.2 + 1.3 * (now * 11.0 + i as f32 * 1.9).sin().abs();
                        b.streak(back, back - memo.heading * long, 0.10, PAPER[i % 5], 0.8);
                    }
                }
                if changed && before == pinata::ROCKS {
                    // it has seen you
                    b.add(Bit::new(Shape::Star, tf.translation + up * 1.4 * e.scale, up, 0.55, 0.5, GOLD * 2.0).vel(up * 1.6).spin(0.2, 3.0));
                    b.dust(ground, up, -memo.heading, 7, 3.0, 0.20);
                }
                for _ in 0..many(&mut was.owed, if vis.state == pinata::RUNS { 13.0 } else { 34.0 }, dt) {
                    let at = tf.translation + up * rng.gen_range(0.0..0.7) - memo.heading * 0.5;
                    let out = -memo.heading * rng.gen_range(0.4..1.6) + anyhow(up, rng) * 0.7 + up * rng.gen_range(0.3..1.4);
                    b.add(Bit::new(Shape::Chip, at, up, rng.gen_range(0.07..0.12), rng.gen_range(0.6..1.1), PAPER[rng.gen_range(0..5)]).vel(out).falls(4.0).drag(1.6).spin(rng.gen_range(0.0..TAU), 9.0).filler());
                }
            }
            _ => {}
        }
    }
    // whoever has been sent for
    errands.0.retain_mut(|(who, left)| {
        *left -= dt;
        let Ok((e, tf)) = crowd.get(*who) else { return false };
        let up = e.dir;
        if *left > HERALD_FETCH.2 {
            let t = 1.0 - (*left - HERALD_FETCH.2) / HERALD_POINTS;
            peril::sent_for(b, &planet, up, e.scale, nearest(up), t.clamp(0.0, 1.0), now, a11y.photosensitive, a11y.high_contrast);
        } else {
            // at the double
            let back = tf.rotation * Vec3::Z;
            let foot = planet.surface_point(up);
            if rng.gen_bool((26.0 * dt).min(1.0) as f64) {
                b.puff(foot + up * 0.12 + back * 0.4 * e.scale, up, back * 1.8 + up * 0.8 + anyhow(up, rng) * 0.6, rng.gen_range(0.14..0.24), 0.42);
            }
            for i in 0..3 {
                let high = up * (0.35 + 0.42 * i as f32) * e.scale;
                let wide = tf.rotation * Vec3::X * (0.42 * (i as f32 - 1.0)) * e.scale;
                let long = 0.9 + 0.5 * (now * 9.0 + i as f32 * 2.1).sin().abs();
                let head = foot + high + wide + back * 0.55 * e.scale;
                b.streak(head, head + back * long * e.scale, 0.07, CREAM, 0.55);
            }
        }
        *left > 0.0
    });
}

/// The wind that goes into a vacuum: lines of it, and the dust that comes along.
#[allow(clippy::too_many_arguments)]
fn draught(b: &mut Bits, planet: &CurrentPlanet, e: &Enemy, vis: &EnemyVis, tf: &Transform, age: f32, now: f32, owed: &mut f32, dt: f32, rng: &mut impl Rng) {
    let up = e.dir;
    let mouth = tf.transform_point(Vec3::new(0.0, 0.76, -1.16));
    let high = (mouth - planet.surface_point(up)).dot(up);
    let nose = flat(vis.heading, up);
    // where something is on its way in, so far off, that started `off` radians to one side
    let way_in = |off: f32, r: f32, lift: f32| {
        let k = (r / VAC_REACH).clamp(0.0, 1.0);
        let d = sphere::offset_dir(up, Quat::from_axis_angle(up, off * (0.25 + 0.75 * k)) * nose, 1.35 + r, planet.radius);
        let low = (1.0 - r / 5.0).clamp(0.0, 1.0);
        planet.surface_point(d) + d * (lift * (1.0 - low) + high * low * low * (3.0 - 2.0 * low))
    };
    let come = (age / 0.35).min(1.0) * ((VAC_BREATH - age) / 0.25).clamp(0.0, 1.0);
    const LINES: usize = 13;
    for i in 0..LINES {
        let own = crate::bits::hash(i as u32 * 7 + 3, 1);
        let off = ((i as f32 + 0.5) / LINES as f32 * 2.0 - 1.0) * VAC_HALF * 0.86;
        let p = (now * (0.95 + 0.35 * own) + own * 5.0).fract();
        // slow where it is caught, and faster the nearer it gets
        let head = (VAC_REACH - 1.5) * (1.0 - p * p);
        let long = 1.2 + 2.6 * p;
        let lift = 0.35 + 0.9 * crate::bits::hash(i as u32, 2);
        let fade = (p * 5.0).min(1.0) * ((1.0 - p) * 7.0).min(1.0);
        b.ribbon((0..=6).map(|k| way_in(off, (head + long * k as f32 / 6.0).min(VAC_REACH - 1.4), lift)), 0.13, CREAM * 1.15, 0.62 * fade * come);
    }
    for _ in 0..many(owed, 60.0, dt) {
        let r = rng.gen_range(3.0..VAC_REACH - 2.0);
        let off = rng.gen_range(-0.85..0.85) * VAC_HALF;
        let (from, to) = (way_in(off, r, 0.18), way_in(off, (r - 3.2).max(0.0), 0.18));
        let secs = rng.gen_range(0.32..0.5);
        let col = b.dust;
        b.add(Bit::new(Shape::Puff, from, up, rng.gen_range(0.11..0.22), secs, col * 1.25).to(col).vel((to - from) / secs).filler());
    }
}

/// EVERY machine with a picture: what is about to go down a vacuum gets long and thin first.
pub fn swallow(
    planet: Option<Res<CurrentPlanet>>,
    vacuums: Query<(&Enemy, &EnemyVis)>,
    mut crowd: Query<(&Enemy, &mut Transform), (Without<EnemyVis>, Without<Boss>, Without<crate::bosses::Part>, Without<crate::interact::Pot>, Without<Buried>)>,
) {
    let Some(planet) = planet else { return };
    for (v, vis) in &vacuums {
        if v.kind != EnemyKind::Graviton || vis.state != vacuum::BREATHES {
            continue;
        }
        for (e, mut tf) in &mut crowd {
            let arc = sphere::arc_dist(e.dir, v.dir, planet.radius);
            if e.elite || e.scale > VAC_EATS_SCALE || arc > VAC_MOUTH + 2.6 || vacuum::suction(v.dir, vis.heading, e.dir, planet.radius) <= 0.0 {
                continue;
            }
            let k = ((arc - VAC_MOUTH) / 2.6).clamp(0.0, 1.0);
            // off his feet, and up to its mouth
            let low = 1.0 - k;
            tf.scale = Vec3::splat(e.scale * (0.38 + 0.62 * k));
            tf.translation += e.dir * low * 0.75 + flat(v.dir - e.dir, e.dir) * low * 0.5;
            let spin = Quat::from_axis_angle(e.dir, low * 2.6);
            tf.rotation = spin * tf.rotation;
        }
    }
}

/// For `main.rs` alone: there is nothing here for a machine without a picture.
pub struct NeighbourShow;

impl Plugin for NeighbourShow {
    fn build(&self, app: &mut App) {
        app.init_resource::<Errands>().init_resource::<look::Unmoved>().add_systems(
            Update,
            (
                swallow.after(look::pose).before(crate::horde::act),
                look::remember.after(crate::horde::act).before(crate::events::gaze::everybody_looks),
                look::stay_put.after(crate::events::gaze::everybody_looks),
                (happens, show.run_if(crate::bosses::loud))
                    .chain()
                    .after(crate::bits::step)
                    .after(look::pose)
                    .after(peril::danger)
                    .after(crate::prints::tread)
                    .before(crate::prints::ink),
            )
                .run_if(in_state(crate::AppState::InRun)),
        );
    }
}
