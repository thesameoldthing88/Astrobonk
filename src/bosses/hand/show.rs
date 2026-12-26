//! What there is to see of a fight with THE HAND besides the Hand: its shadow before it comes, what flies when
//! five fingers come down, its marbles, the light that falls in between two of them. All of it is read off the
//! fight, on every machine that has a picture, and changes nothing in it.
//!
//! And once, with half the clock left, long before anybody has been told anything, its shadow goes over the
//! world, five fingers wide ([`passes`]).

use super::*;
use crate::bits::{hash, Bit, Bits, Shape as Form, CREAM, WHITE_HOT};
use crate::bosses::paint::{fountain, jolt, on_ground, rolls_out, thud};
use crate::foley::Going;
use crate::fx::Shake;
use crate::messages::SfxAt;
use crate::player::LocalPlayer;
use crate::messages::Sfx;
use crate::worlds::pebble::glass::Marbles;
use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowReceiver;

/// The shade of a thing that is not there yet; and the light that comes in when it takes a finger away.
const SHADE: Vec3 = Vec3::new(0.050, 0.022, 0.110);
const LIGHT: Vec3 = Vec3::new(1.75, 1.42, 0.86);

/// What this machine has seen of it so far.
#[derive(Default)]
pub struct Was {
    id: Option<Entity>,
    stamp: Option<(u8, u8, u8, u8)>,
    t: f32,
    drum: Option<f32>,
    out: u8,
    down: [bool; 5],
}

/// Every machine: whatever comes down makes itself felt when it does.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn flies(
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    save: Res<crate::save::MetaSave>,
    (mut bits, mut shake): (ResMut<Bits>, ResMut<Shake>),
    me: Query<&Player, With<LocalPlayer>>,
    hands: Query<(Entity, &Enemy, &Boss, &Fight)>,
    going: Going,
    mut sfx: MessageWriter<SfxAt>,
    (mut was, mut owed): (Local<Was>, Local<f32>),
) {
    let Some((id, e, _, f)) = hands.iter().find(|(_, _, b, _)| b.kind == TheHand) else {
        *was = Was::default();
        return;
    };
    let (planet, b, dt): (&CurrentPlanet, _, _) = (&planet, &mut *bits, time.delta_secs());
    let r = planet.radius;
    let me = me.single().ok().map(|p| p.dir);
    let now = time.elapsed_secs_wrapped();
    // (so many a second, whatever the frame rate)
    *owed = (*owed + dt * 30.0).min(4.0);
    let n = *owed as usize;
    *owed -= n as f32;
    let first = was.id != Some(id);
    let fresh = first || was.stamp != Some(f.stamp());
    // (what was over before this machine looked is not made up for)
    let before = if fresh { (f.t - 0.25).max(-1.0e-3) } else { was.t };
    let hits = |at: f32| before < at && f.t >= at;
    let hum = going.on();
    let mut noise = |sfx_: Sfx, at: Vec3, db: f32, pitch: f32| {
        if hum {
            sfx.write(SfxAt { db, pitch, ..SfxAt::new(sfx_, at) });
        }
    };
    let (min, max) = (SHAKE_ENEMY_SLAM_MIN, SHAKE_ENEMY_SLAM_MAX);
    match f.phase {
        0 => {
            if f.step == Step::Enter {
                if f.t < STROKE {
                    shadow(b, planet, f, e.dir, f.t / STROKE);
                    // the air it pushes before it
                    let k = span(f.t, STROKE - 0.8, STROKE);
                    if k > 0.0 {
                        shake.trauma = shake.trauma.max(0.20 * k);
                        for i in 0..n * 2 {
                            let a = hash(i as u32 + (now * 97.0) as u32, 3) * TAU;
                            let (x, z) = sphere::tangent_frame(e.dir);
                            let out = x * a.cos() + z * a.sin();
                            let at = sphere::offset_dir(e.dir, out, 5.0 + 6.0 * hash(i as u32, 5), r);
                            b.puff(planet.surface_point(at), at, flat(out, at) * (5.0 + 9.0 * k) + at, 0.30 + 0.34 * k, 0.5);
                        }
                    }
                }
                if hits(STROKE) {
                    let p = pose(f, e.dir, now, r, &|d| planet.surface(d));
                    for i in 0..5 {
                        let at = p.tip(i).normalize_or(e.dir);
                        thud(b, &mut shake, planet, None, at, 2.6, 0.0);
                        fountain(b, planet, at, 7, 11.0);
                        rolls_out(b, planet, at, 9, 6.5, 0.85);
                        noise(Sfx::Fingertip, planet.surface_point(at), 6.0, -5.0 + i as f32);
                    }
                    // (and what the wind of it blows away, from under the middle of it)
                    rolls_out(b, planet, e.dir, 26, 12.0, 1.2);
                    shake.add(0.62);
                }
            }
            // its marbles come down out of the sky, are flicked, and go
            if let Some(t) = flicked(f) {
                let step = f.step;
                for (i, q) in marbles(f, r).enumerate() {
                    let foot = planet.surface_point(q.dir);
                    let lands = 0.50 + 0.13 * i as f32;
                    if step == Step::Warn && hits(lands) {
                        thud(b, &mut shake, planet, me, q.dir, 2.2, min);
                        noise(Sfx::Tock, foot, 7.0, -5.0 + 2.0 * i as f32);
                    }
                    if step == Step::Warn && hits(lands + 0.32) {
                        noise(Sfx::Tock, foot, -1.0, -2.0 + 2.0 * i as f32);
                    }
                    if step == Step::Strike && hits(q.goes) {
                        let back = foot - q.way * MARBLE + q.dir * MARBLE;
                        b.add(Bit::new(Form::Burst { points: 9 }, back, q.dir, 2.6, 0.20, WHITE_HOT).to(CREAM));
                        for j in 0..10u32 {
                            let side = q.way.cross(q.dir) * (hash(j, 11) - 0.5) * 9.0;
                            b.puff(foot - q.way * 1.2, q.dir, side - q.way * (3.0 + 6.0 * hash(j, 12)) + q.dir * 2.0, 0.55, 0.5);
                        }
                        jolt(&mut shake, planet, me, q.dir, max * 0.6);
                        noise(Sfx::Tock, foot, 9.0, -1.0 + 2.5 * i as f32);
                        noise(Sfx::Whoosh, foot, 6.0, -4.0);
                    }
                    if q.loose {
                        for j in 0..n as u32 {
                            let side = (hash(j + (t * 90.0) as u32, 13 + i as u32) - 0.5) * 2.4;
                            b.puff(foot - q.way * 1.8 + q.way.cross(q.dir) * side, q.dir, q.dir * 1.3 - q.way * 2.0, 0.42, 0.5);
                        }
                        let every = 0.34;
                        let nth = |t: f32| ((t + i as f32 * 0.11) / every).floor();
                        if nth(t) != nth(t - dt) {
                            noise(Sfx::Rolling, foot + q.dir * MARBLE, 5.0, -3.0 + 2.0 * i as f32);
                        }
                    }
                }
            }
            // four fingers, one after another
            let drum = drums(f);
            if let Some(t) = drum {
                let was = was.drum.filter(|w| *w <= t).unwrap_or(t - dt);
                for i in 1..5 {
                    if was < taps(i) && t >= taps(i) {
                        let at = tapped(f, i, r);
                        thud(b, &mut shake, planet, me, at, TAP_R, max * 0.55);
                        noise(Sfx::Fingertip, planet.surface_point(at), 8.0, 2.0 - 1.5 * i as f32);
                    }
                }
            }
            was.drum = drum;
            // and it goes on its fingertips as others go on their feet
            if f.step != Step::Enter {
                let down: [bool; 5] = std::array::from_fn(|i| pose::stride(i, f.extra).0 <= 0.0);
                for i in (0..5).filter(|i| down[*i] && !was.down[*i] && !first && (drum.is_none() || *i == 0)) {
                    let at = pose::beside(e.dir, flat(f.way, e.dir), pose::STANDS[i], r);
                    let foot = planet.surface_point(at);
                    b.dust(foot, at, Vec3::ZERO, 5, 2.4, 0.30);
                    b.ring(foot, at, 1.7, 0.24, 0.10, CREAM * 0.9);
                    jolt(&mut shake, planet, me, at, 0.07);
                    noise(Sfx::Fingertip, foot, -1.0, 3.0 - 1.4 * i as f32);
                }
                was.down = down;
            }
        }
        1 => {
            let ends = [axis(), -axis()];
            if f.step == Step::Enter && hits(PINCHES) {
                for at in ends {
                    thud(b, &mut shake, planet, None, at, 6.0, 0.0);
                    rolls_out(b, planet, at, 22, 11.0, 1.3);
                    fountain(b, planet, at, 14, 14.0);
                }
                shake.add(0.55);
            }
            // creak. Creak. Creak.
            if f.step == Step::Warn {
                for i in 0..3 {
                    if hits(BEATS * i as f32 + 0.02) {
                        for at in ends {
                            b.dust(planet.surface_point(at), at, Vec3::ZERO, 6 + 2 * i, 4.0, 0.5);
                        }
                        shake.add(0.10 + 0.05 * i as f32);
                    }
                }
            }
            if f.step == Step::Strike {
                let many = f.whole(TheHand) > CROSSES + 0.1;
                for (i, late) in [0.0, AGAIN].into_iter().enumerate() {
                    if (i == 1 && !many) || f.t < late {
                        continue;
                    }
                    if hits(late) {
                        for at in ends {
                            thud(b, &mut shake, planet, me, at, FOOT, max);
                            rolls_out(b, planet, at, 16, 13.0, 1.1);
                        }
                        shake.add(0.30);
                    }
                    // and half way they meet
                    if hits(late + meets(r)) {
                        half_way(b, planet, me);
                        shake.add(0.16);
                    }
                }
            }
        }
        2 => {
            if f.step == Step::Enter && hits(SHUTS) {
                let p = pose(f, e.dir, now, r, &|d| planet.surface(d));
                for i in 0..5 {
                    let at = p.tip(i).normalize_or(e.dir);
                    thud(b, &mut shake, planet, None, at, 3.4, 0.0);
                    rolls_out(b, planet, at, 9, 7.0, 1.0);
                }
                shake.add(0.62);
            }
            if f.step == Step::Strike && hits(0.0) && !is_out(f, finger(f)) {
                thud(b, &mut shake, planet, me, f.spot, PRESS_R, max);
                rolls_out(b, planet, f.spot, 12, 7.0, 0.9);
                noise(Sfx::Fingertip, planet.surface_point(f.spot), 10.0, -6.0);
            }
            if !first && f.out != was.out {
                shake.add(0.30);
                noise(Sfx::Comb, planet.surface_point(f.mark), 11.0, super::noise::LINE[outs(f).clamp(1, 4) as usize - 1]);
                noise(Sfx::Whoosh, planet.surface_point(f.mark), 9.0, -6.0);
            }
            if outs(f) > 0 {
                falls_in(b, planet, f, save.accessibility.photosensitive);
            }
        }
        _ => {
            // (his thumb, last of all; and somebody has waved back: that is how the line ends)
            let him = me.map_or(Vec3::Y * r, |m| planet.surface_point(m));
            if f.step == Step::Enter && hits(0.10) {
                noise(Sfx::Comb, him, 11.0, super::noise::LINE[4]);
            }
            if !first && farewell::waved(f).is_some() && was.out == f.out & !farewell::WAVED {
                noise(Sfx::Comb, him, 13.0, super::noise::LINE[8]);
            }
        }
    }
    (was.id, was.stamp, was.t, was.out) = (Some(id), Some(f.stamp()), f.t, f.out);
}

/// Seconds after a squeeze at which what runs out from either end is half way.
fn meets(radius: f32) -> f32 {
    (PI * 0.5 * radius - FOOT + 1.4) / RING.0
}

/// Two rings run into each other, all along the middle of the world: as much of that as he can see.
fn half_way(b: &mut Bits, planet: &CurrentPlanet, me: Option<Vec3>) {
    let axis = axis();
    let Some(on) = me.and_then(|m| m.reject_from_normalized(axis).try_normalize()) else { return };
    for i in 0..30u32 {
        let at = Quat::from_axis_angle(axis, (i as f32 / 29.0 - 0.5) * 2.2) * on;
        let foot = planet.surface_point(at);
        let side = if i % 2 == 0 { axis } else { -axis };
        b.puff(foot, at, at * (4.0 + 4.0 * hash(i, 21)) + side * 1.6, 0.42 + 0.3 * hash(i, 22), 0.6);
        if i % 3 == 0 {
            let col = b.dust * 0.8;
            b.chip(foot + at * 0.2, at, at * (7.0 + 4.0 * hash(i, 23)) + side * 2.0, 0.18, col);
        }
    }
}

/// Where the sky is open between two of its fingers the light comes down: right after it did, as a thing one
/// can see, and after that as what it is.
fn falls_in(b: &mut Bits, planet: &CurrentPlanet, f: &Fight, calm: bool) {
    let t = f.clock - f.when;
    if !(0.0..1.6).contains(&t) {
        return;
    }
    let north = flat(f.aim, f.mark);
    let across = pose::abreast(f.who as usize, closing(f));
    let k = span(t, 0.05, 0.40) * (1.0 - span(t, 0.7, 1.6)) * if calm { 0.6 } else { 1.0 };
    for i in 0..4 {
        let at = pose::beside(f.mark, north, (across, -8.0 + 6.5 * i as f32), planet.radius);
        b.shaft(planet.surface_point(at), 26.0, 3.6, LIGHT, 0.16 * k);
    }
    // (and what hangs about in every room, and is only seen then)
    if t < 0.9 {
        for i in 0..2u32 {
            let s = i + (t * 60.0) as u32 * 2;
            let at = pose::beside(f.mark, north, (across + 7.0 * (hash(s, 31) - 0.5), -9.0 + 22.0 * hash(s, 32)), planet.radius);
            let spot = on_ground(planet, at, 1.0 + 9.0 * hash(s, 33));
            b.add(Bit::new(Form::Glint, spot, at, 0.35, 1.3, LIGHT).vel(at * -0.7).filler());
        }
    }
}

/// Before it is there its shadow is. It comes feeling its way over the edge of the world, fingers first, up to
/// him and past him; there it stays for as long as one holds one's breath; and then it draws in, to where it is
/// going to stand.
fn shadow(b: &mut Bits, planet: &CurrentPlanet, f: &Fight, dir: Vec3, k: f32) {
    let r = planet.radius;
    let k = k.clamp(0.0, 1.0);
    let draws = ((k - 0.80) / 0.20).clamp(0.0, 1.0).powi(2);
    // (how much nearer to him than that it is, in metres)
    let near = (-8.0 + 17.4 * span(k, 0.0, 0.66)) * (1.0 - draws);
    let far = 1.0 + 0.32 * (1.0 - draws);
    let alpha = 0.66 * span(k, 0.0, 0.16);
    let way = flat(f.way, dir);
    let dir = sphere::offset_dir(dir, way * near.signum(), near.abs(), r);
    let way = flat(way, dir);
    // (one after another they reach out, and pull the rest of it along)
    let reach = |i: usize| 1.0 + 0.17 * ((k * 3.0 - 0.21 * i as f32) * TAU).sin() * (1.0 - span(k, 0.60, 0.74));
    // (metres to the right of the middle of it and ahead of it, on the ground)
    let on = |x: f32, ahead: f32| on_ground(planet, pose::beside(dir, way, (x * far, ahead * far), r), 0.10);
    let mut lay = |pts: &[(f32, f32, f32)]| {
        // (a line of places, and half as wide as that there)
        b.floor(pts.iter().enumerate().map(|(i, &(x, y, w))| {
            let (a, z) = (pts[i.saturating_sub(1)], pts[(i + 1).min(pts.len() - 1)]);
            let along = Vec2::new(z.0 - a.0, z.1 - a.1).normalize_or(Vec2::Y);
            let side = Vec2::new(along.y, -along.x) * w;
            [(on(x - side.x, y - side.y), SHADE, alpha), (on(x + side.x, y + side.y), SHADE, alpha)]
        }));
    };
    // its palm and its sleeve
    let body: Vec<(f32, f32, f32)> = (0..=16)
        .map(|i| {
            let y = 5.6 - 21.0 * i as f32 / 16.0;
            let w = match y {
                y if y > 3.6 => 5.4 * (1.0 - ((y - 3.6) / 2.3).powi(2)).max(0.0).sqrt().max(0.62),
                y if y > -4.6 => 5.4 - 0.16 * (3.6 - y),
                y => (4.1 + 0.28 * (-4.6 - y)).min(6.4),
            };
            (0.2, y, w)
        })
        .collect();
    lay(&body);
    // and what it feels with
    for (i, (x, y)) in pose::STANDS.into_iter().enumerate() {
        let from = if i == 0 { (-5.0, -1.8) } else { ((i as f32 - 2.4) * 2.7, 5.0) };
        let w = if i == 0 { 1.35 } else { 1.2 };
        let to = Vec2::new(x * 1.06, y * 1.12 * reach(i));
        let along = to - Vec2::new(from.0, from.1);
        // (a fingertip is round: the last of it is half a circle, or it looks cut out with an axe)
        let cap = (w / along.length().max(w)).min(1.0);
        let line: Vec<(f32, f32, f32)> = (0..=6)
            .map(|j| (1.0 - cap) * j as f32 / 6.0)
            .chain([0.26f32, 0.50, 0.71, 0.87, 0.97, 1.0].map(|c| 1.0 - cap * (1.0 - c)))
            .map(|u| {
                let over = ((u - 1.0 + cap) / cap).clamp(0.0, 1.0);
                (from.0 + along.x * u, from.1 + along.y * u, w * (1.0 - over * over).max(0.0).sqrt().max(0.05))
            })
            .collect();
        lay(&line);
    }
}

// ─── its marbles ────────────────────────────────────────────────────────────

/// One of them: which, and of which hand.
#[derive(Component)]
pub struct Shooter {
    of: Entity,
    i: usize,
}

/// Every machine: they are where the fight has them, and roll.
pub fn rolls_by(
    mut commands: Commands,
    planet: Res<CurrentPlanet>,
    marbles: Option<Res<Marbles>>,
    hands: Query<(Entity, &Boss, &Fight)>,
    mut q: Query<(Entity, &Shooter, &mut Transform, &mut Visibility)>,
) {
    let Some(glass) = marbles else { return };
    let hand = hands.iter().find(|(_, b, f)| b.kind == TheHand && f.phase == 0).map(|(id, _, f)| (id, f));
    let mut there = false;
    for (id, s, mut tf, mut seen) in &mut q {
        let Some((_, f)) = hand.filter(|(of, _)| *of == s.of) else {
            commands.entity(id).try_despawn();
            continue;
        };
        there = true;
        let Some(m) = super::marbles(f, planet.radius).nth(s.i) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        // (as far off as that it is one of those in the sky)
        let gone = m.high > 170.0;
        seen.set_if_neq(if gone { Visibility::Hidden } else { Visibility::Inherited });
        let axle = m.dir.cross(m.way).normalize_or(Vec3::X);
        *tf = Transform {
            translation: planet.surface_point(m.dir) + m.dir * (m.high + MARBLE * 0.96),
            rotation: Quat::from_axis_angle(axle, m.rolled / MARBLE) * sphere::frame_quat(m.dir, m.heading.reject_from_normalized(m.dir).normalize_or(m.way)),
            scale: Vec3::splat(MARBLE),
        };
    }
    if let Some((of, _)) = hand.filter(|_| !there) {
        for i in 0..3 {
            let paint = glass.lying[[0, 1, 2][i]].clone();
            commands.spawn((Shooter { of, i }, Mesh3d(glass.ball.clone()), MeshMaterial3d(paint), Transform::from_scale(Vec3::splat(0.001)), Visibility::Hidden, StageScoped));
        }
    }
}

// ─── half the clock ─────────────────────────────────────────────────────────

/// With so many seconds more than half the clock left it begins, and it takes so long.
const PASSES: (f32, f32) = (8.0, 7.0);
/// How far off it goes by, and how fast: it is never in anybody's way.
const OVER: (f32, f32) = (130.0, 13.5);

/// Seconds since its shadow began to go over the world, if it is doing that now.
pub fn passing(run: &RunState) -> Option<f32> {
    if run.planet() != PlanetKind::Pebble || run.boss_spawned {
        return None;
    }
    let half = crate::content::journey::clock(run.stage) * 0.5;
    let t = half + PASSES.0 - run.timer;
    (0.0..PASSES.1).contains(&t).then_some(t)
}

/// While it is over them, from when to when: nobody of the horde does anything but look at it.
const AWES: (f32, f32) = (2.3, 4.9);

/// Every machine: they have something to look at (`events::Event::spellbound`).
pub fn omen(run: Res<RunState>, mut event: ResMut<crate::events::Event>) {
    let awe = passing(&run).is_some_and(|t| (AWES.0..AWES.1).contains(&t));
    if event.awe != awe {
        event.awe = awe;
    }
}

/// Where it is just now, up there.
pub fn overhead(run: &RunState) -> Option<Vec3> {
    passing(run).map(|t| goes_by(run, t).translation)
}

fn goes_by(run: &RunState, t: f32) -> Transform {
    let sun = crate::daynight::Sun::of(run).toward;
    let axis = axis();
    // along the way its light goes round, so that it is not the sun that seems to have moved
    let way = axis.cross(sun).normalize_or(sun.any_orthonormal_vector());
    let on = (t - PASSES.1 * 0.5) * OVER.1;
    Transform {
        translation: sun * OVER.0 + way * on + axis * 1.5,
        // fingers first
        rotation: Quat::from_mat3(&Mat3::from_cols(way.cross(sun), sun, -way)),
        scale: Vec3::ONE,
    }
}

/// What throws it: something flat that only the sun can see.
#[derive(Component)]
pub struct Passes;

/// Every machine with a picture: it goes by between the sun and the world.
#[allow(clippy::type_complexity)]
pub fn passes(
    mut commands: Commands,
    time: Res<Time>,
    run: Res<RunState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(Entity, &mut Transform), With<Passes>>,
    going: Going,
    mut sfx: MessageWriter<crate::messages::SfxMsg>,
    mut mine: Local<Option<f32>>,
) {
    let Some(told) = passing(&run) else {
        *mine = None;
        for (id, _) in &q {
            commands.entity(id).despawn();
        }
        return;
    };
    // (a joiner hears what time it is four times a second)
    let was = *mine;
    let t = match was {
        Some(t) if (t - told).abs() < 0.6 => t + time.delta_secs() + (told - t) * (1.0 - (-2.0 * time.delta_secs()).exp()),
        _ => told,
    };
    *mine = Some(t);
    if was.is_none() && t < 1.0 && going.on() {
        sfx.write(crate::messages::SfxMsg(Sfx::Umbra));
    }
    if was.is_some_and(|w| w < AWES.0 + 0.3) && t >= AWES.0 + 0.3 && going.on() {
        sfx.write(crate::messages::SfxMsg(Sfx::Gasp));
    }
    let tf = goes_by(&run, t);
    match q.single_mut() {
        Ok((_, mut at)) => *at = tf,
        Err(_) => {
            commands.spawn((Passes, Mesh3d(meshes.add(outline())), MeshMaterial3d(mats.add(StandardMaterial::default())), tf, RenderLayers::layer(crate::ground::SHADE_LAYER), NotShadowReceiver, StageScoped));
        }
    }
}

/// Its outline, as big as it is, flat: fingers to -Z.
fn outline() -> Mesh {
    use crate::meshkit::MeshData;
    let mut m = MeshData::new();
    let white = Color::WHITE;
    let mut slab = |x: f32, z: f32, half: Vec2, turn: f32| {
        let at = Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(turn));
        m.add_box(Vec3::new(half.x * 2.0, 0.6, half.y * 2.0), at, white);
        for end in [-1.0, 1.0] {
            m.add_cylinder(half.x, 0.6, 14, at * Transform::from_xyz(0.0, 0.0, half.y * end), white);
        }
    };
    // (its palm, its sleeve, four fingers and a thumb)
    slab(0.0, 2.0, Vec2::new(6.4, 2.6), 0.0);
    slab(0.0, 14.0, Vec2::new(5.2, 7.0), 0.0);
    for (x, long, turn) in [(-5.4, 6.6, 0.16), (-1.9, 7.6, 0.05), (1.7, 7.0, -0.05), (5.2, 5.4, -0.17)] {
        slab(x - turn * long, -6.0 - long, Vec2::new(1.45, long), turn);
    }
    slab(-10.6, -2.4, Vec2::new(1.6, 5.2), 0.75);
    m.build()
}
