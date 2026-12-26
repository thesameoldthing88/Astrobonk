//! What there is to see of a recess: whom each of them plays with, their ropes, their chalk, and the
//! ball.
//!
//! They stand where they stood, as far as the rules go (`super::spellbound`); it is their picture that
//! plays. Whoever has others round him chases them in a ring, whoever has a bit of room hops squares, and
//! everybody else has a rope. A body is one of the crowd's own: its legs go by the tag it wears
//! (`horde::Act`), and what is written here is written after `horde::act` has had its say.

use super::{ball, kicked, level, second_bell, Ball, Lane, BIG, BOUNCES, FALLS, LETS_GO, LOOKS_UP};
use crate::bits::{self, Bit, Bits, Shape};
use crate::enemies::{Boss, Buried, Enemy};
use crate::events::{gaze, ramp, roll, Beats, Event, EventKind};
use crate::foley::Going;
use crate::fx::{self, Shake};
use crate::interact::Pot;
use crate::meshkit::MeshData;
use crate::messages::{Sfx, SfxAt, SfxMsg};
use crate::netenemy::NetId;
use crate::planet::{CurrentPlanet, PropColliders, StageScoped};
use crate::player::{LocalPlayer, Player};
use crate::scenery::{mesh, paints, Tins};
use crate::sphere;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// How far round him anybody's rope and chalk are drawn (m), and how many of each at most.
const NEAR: f32 = 24.0;
const ROPES: usize = 11;
const SQUARES: usize = 7;
/// A ring of them: how wide (m), how fast (m/s), how many at most, and how far one comes for it (m).
const RING: (f32, f32, usize, f32) = (2.3, 5.2, 7, 6.0);
/// The rope goes round so often a second; and so high do they get.
const TURNS: f32 = 1.55;
const SKIPS: f32 = 0.55;
/// Squares: how far apart (m), how many, and how long one hop takes (s).
const HOPS: (f32, usize, f32) = (0.95, 5, 0.42);

pub fn register_looks(app: &mut App) {
    app.init_resource::<Games>().add_systems(
        Update,
        (
            // (`horde::act` is after everybody who puts a body where it belongs)
            pretend.after(crate::horde::act).before(gaze::everybody_looks),
            (roll_the_ball, noise).chain().after(crate::events::tick),
        )
            .run_if(in_state(crate::AppState::InRun).and(resource_exists::<CurrentPlanet>)),
    );
}

#[derive(Clone, Copy, Debug)]
enum Game {
    /// On the spot, over a rope.
    Rope,
    /// Round `mid`, `at` radians on from the first of them; the other way round, if that is minus one.
    Ring { mid: Vec3, at: f32, way: f32 },
    /// Along `way`, square by square, and back.
    Squares { way: Vec3 },
}

/// Who plays what, once a recess.
#[derive(Resource, Default)]
pub struct Games {
    seed: Option<u32>,
    who: HashMap<Entity, (Game, f32)>,
}

/// Which one it is, on every machine alike.
fn dice(id: Entity, net: Option<&NetId>, what: u32) -> f32 {
    roll(0x5EC_E55, net.map_or(id.index_u32(), |n| n.0 as u32), what)
}

/// They find each other: a ring for whoever has others round him and room for it.
fn choose(crowd: &[(Entity, Vec3, f32, f32)], props: &PropColliders, r: f32) -> HashMap<Entity, Game> {
    let mut out = HashMap::new();
    let mids: Vec<Vec3> = sphere::fib_sphere(110).filter(|m| props.resolve(*m, 0.0, RING.0 + 0.5, r).is_none()).collect();
    let mut rings: Vec<Vec<(Entity, f32)>> = vec![Vec::new(); mids.len()];
    for (id, dir, dice, _) in crowd {
        let near = mids.iter().enumerate().map(|(i, m)| (i, sphere::arc_dist(*m, *dir, r))).min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = near.filter(|(i, d)| *d < RING.3 && *dice > 0.40 && rings[*i].len() < RING.2) {
            let (x, z) = sphere::tangent_frame(mids[i]);
            let to = level(*dir, mids[i]);
            rings[i].push((*id, to.dot(z).atan2(to.dot(x))));
        }
    }
    for (i, ring) in rings.iter_mut().enumerate() {
        // (two do not make a ring)
        if ring.len() < 3 {
            continue;
        }
        ring.sort_by(|a, b| a.1.total_cmp(&b.1));
        let n = ring.len() as f32;
        for (k, (id, _)) in ring.iter().enumerate() {
            out.insert(*id, Game::Ring { mid: mids[i], at: ring[0].1 + k as f32 / n * TAU, way: if i % 2 == 0 { 1.0 } else { -1.0 } });
        }
    }
    for (id, dir, _, dice) in crowd {
        out.entry(*id).or_insert_with(|| {
            let (x, z) = sphere::tangent_frame(*dir);
            let way = x * (dice * TAU).cos() + z * (dice * TAU).sin();
            let clear = props.resolve(sphere::offset_dir(*dir, way, HOPS.0 * 2.0, r), 0.0, HOPS.0 * 2.2, r).is_none();
            if clear && *dice < 0.34 { Game::Squares { way } } else { Game::Rope }
        });
    }
    out
}

/// Where somebody at a game is, `t` seconds into it: over what, how high, looking which way, how far
/// through his stride (turns) and how fast his legs go.
fn plays(game: &Game, dir: Vec3, off: f32, t: f32, r: f32, him: Vec3) -> (Vec3, f32, Vec3, f32, f32) {
    let hop = |k: f32| 4.0 * k * (1.0 - k);
    match *game {
        Game::Rope => {
            // the rope is under him at the half of every turn, and so he had better not be
            let k = (t * TURNS + off).fract();
            let up = if (0.24..0.76).contains(&k) { hop((k - 0.24) / 0.52) * SKIPS } else { 0.0 };
            (dir, up, level(him, dir), k, 0.2)
        }
        Game::Ring { mid, at, way } => {
            let a = at + way * t * RING.1 / RING.0;
            let (x, z) = sphere::tangent_frame(mid);
            let out = x * a.cos() + z * a.sin();
            let here = sphere::offset_dir(mid, out, RING.0, r);
            let along = (z * a.cos() - x * a.sin()) * way;
            let step = (t * RING.1 / 2.4 + off).fract();
            (here, 0.16 * hop((step * 2.0).fract()), level(along, here), step, 1.2)
        }
        Game::Squares { way } => {
            let n = HOPS.1 as f32 - 1.0;
            let beat = t / HOPS.2 + off * 4.0;
            let (whole, k) = (beat.floor(), beat.fract());
            // there, and back again; and at either end a hop on the spot, to turn round
            let at = |b: f32| {
                let m = b.rem_euclid(2.0 * n + 2.0);
                if m <= n { m } else if m <= n + 1.0 { n } else { (2.0 * n + 1.0 - m).max(0.0) }
            };
            let (a, b) = (at(whole), at(whole + 1.0));
            let s = a + (b - a) * ramp(0.12, 0.80, k);
            let back = whole.rem_euclid(2.0 * n + 2.0) >= n;
            let here = sphere::offset_dir(dir, way, s * HOPS.0, r);
            (here, 0.42 * hop(k), level(if back { -way } else { way }, here), k, 0.5)
        }
    }
}

/// Every machine with a picture, after everybody who puts a body where it belongs: and this is where it
/// would rather be.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn pretend(
    mut commands: Commands,
    event: Res<Event>,
    planet: Res<CurrentPlanet>,
    props: Res<PropColliders>,
    mut games: ResMut<Games>,
    me: Query<&Player, With<LocalPlayer>>,
    mut q: Query<(Entity, &Enemy, &mut Transform, &mut MeshTag, Option<&NetId>), (Without<Boss>, Without<crate::bosses::Part>, Without<Buried>, Without<Pot>, Without<Player>)>,
) {
    let Some(on) = event.on(EventKind::Recess) else {
        if games.seed.is_some() {
            *games = Games::default();
        }
        return;
    };
    // (in, and out again: for the thing in the sky, or because somebody could not leave them alone)
    let ends = super::started(on).unwrap_or(LOOKS_UP).min(LOOKS_UP);
    if on.age < LETS_GO.0 || on.age > ends + 0.4 {
        return;
    }
    let r = planet.radius;
    if games.seed != Some(on.seed) {
        let crowd: Vec<(Entity, Vec3, f32, f32)> = q.iter().map(|(id, e, _, _, net)| (id, e.dir, dice(id, net, 1), dice(id, net, 2))).collect();
        let rise = |id: Entity| q.get(id).map_or(0.0, |(_, e, tf, ..)| (tf.translation - planet.surface_point(e.dir)).dot(e.dir));
        let who = choose(&crowd, &props, r).into_iter().map(|(id, g)| (id, (g, rise(id)))).collect();
        *games = Games { seed: Some(on.seed), who };
    }
    let him = me.iter().next().map_or(Vec3::Y, |p| p.dir);
    let (mut ropes, mut chalk): (Vec<(f32, Vec3, Vec3, f32, f32, f32)>, Vec<(f32, Vec3, Vec3)>) = (Vec::new(), Vec::new());
    for (id, e, mut tf, mut tag, net) in &mut q {
        let Some((game, rise)) = games.who.get(&id) else { continue };
        let (off, late) = (dice(id, net, 3), dice(id, net, 4));
        let t = on.age - LETS_GO.0;
        // each of them in his own time; the big ones think about it a little longer
        let from = LETS_GO.0 + (LETS_GO.1 - LETS_GO.0) * (late * 0.7 + 0.3 * (e.scale - 1.0).clamp(0.0, 1.0));
        let k = ramp(from, from + 0.45, on.age) * (1.0 - ramp(ends, ends + 0.35, on.age));
        if k <= 0.0 {
            continue;
        }
        let (dir, up, looks, step, go) = plays(game, e.dir, off, t, r, him);
        let dir = e.dir.lerp(dir, k).normalize_or(e.dir);
        let face = level(tf.rotation * Vec3::NEG_Z, dir);
        let to = if looks == Vec3::ZERO { face } else { looks };
        let base = sphere::frame_quat(dir, if face == Vec3::ZERO { to } else { face }).slerp(sphere::frame_quat(dir, to), k);
        let up = up * k * e.scale.sqrt();
        tf.translation = planet.surface_point(dir) + dir * (rise + up);
        tf.rotation = base;
        // alive, straight ahead, and whatever its legs are to do
        const PHASE: u32 = 127;
        const KEEPS: u32 = 0xFF << 24 | 3 << 14;
        let tag_now = MeshTag((tag.0 & KEEPS) | ((step.rem_euclid(1.0) * 128.0) as u32 & PHASE) | ((go * 5.0f32).round().clamp(0.0, 7.0) as u32) << 7 | ((k * 9.0) as u32) << 16);
        tag.set_if_neq(tag_now);
        let far = sphere::arc_dist(dir, him, r);
        if far < NEAR && k > 0.6 {
            match game {
                Game::Rope if e.hover <= 0.0 => ropes.push((far, tf.translation - dir * 0.6 * e.scale, to, e.scale, (t * TURNS + off).fract(), off)),
                Game::Squares { way } => chalk.push((far, e.dir, *way)),
                _ => {}
            }
        }
    }
    ropes.sort_by(|a, b| a.0.total_cmp(&b.0));
    ropes.truncate(ROPES);
    chalk.sort_by(|a, b| a.0.total_cmp(&b.0));
    chalk.truncate(SQUARES);
    let squares: Vec<Vec<Vec3>> = chalk
        .iter()
        .flat_map(|(_, dir, way)| {
            let planet = &*planet;
            (0..HOPS.1).flat_map(move |i| {
                let mid = sphere::offset_dir(*dir, *way, i as f32 * HOPS.0, r);
                let ahead = level(*way, mid);
                let side = mid.cross(ahead);
                // one, two beside each other, one: as it has been since there were pavements
                let boxes: &[f32] = if i % 2 == 1 { &[-0.46, 0.46] } else { &[0.0] };
                boxes.iter().map(move |s| {
                    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)]
                        .map(|(x, z): (f32, f32)| {
                            let d = (mid + (side * (s + x * 0.42) + ahead * z * 0.42) / r).normalize();
                            planet.surface_point(d) + d * 0.05
                        })
                        .to_vec()
                }).collect::<Vec<_>>()
            })
        })
        .collect();
    fx::draw(&mut commands, move |b: &mut Bits| {
        for (_, foot, face, s, k, off) in ropes {
            let up = foot.normalize_or(Vec3::Y);
            let side = face.cross(up).normalize_or(Vec3::X);
            // over his head at nought, under his boots at the half
            let a = k * TAU;
            let col = [bits::CREAM, bits::GOLD, Vec3::new(0.45, 0.80, 1.0)][(off * 2.99) as usize] * 1.1;
            let hands = foot + up * 0.62 * s;
            let pts: Vec<Vec3> = (0..=12)
                .map(|i| {
                    let u = i as f32 / 12.0;
                    let x = (u * 2.0 - 1.0) * 0.62 * s;
                    let far = (u * PI).sin().powf(0.6) * if a.cos() > 0.0 { 1.05 } else { 0.70 } * s;
                    hands + side * x + (up * a.cos() - face * a.sin()) * far
                })
                .collect();
            b.cord(pts, 0.045, col);
        }
        for sq in squares {
            b.ribbon(sq, 0.075, bits::CREAM * 1.05, 0.85);
        }
    });
}

// ─── the ball ───────────────────────────────────────────────────────────────

/// It, and the skin of it, which rolls.
#[derive(Component)]
pub(super) struct Round;
#[derive(Component)]
pub(super) struct Skin;

/// Rubber, lemon yellow, with a cream belt that sits crooked and a star at either end: so that it can
/// be seen rolling.
fn ball_mesh(planet: &CurrentPlanet) -> MeshData {
    let p = paints(planet.kind);
    let (lemon, cream, sky) = (p.lit(0xFFD91E), p.lit(0xFFF6E2), p.lit(0x55BDF4));
    let mut m = MeshData::new();
    m.add_ball(Vec3::splat(BIG), 44, 30, Transform::IDENTITY, lemon);
    let belt = Vec3::new(0.34, 0.94, 0.0).normalize();
    let col = |c: Color| crate::scenery::kit::v3(c);
    let (cream, sky) = (col(cream), col(sky));
    m.paint_since(0, |at, _, was| {
        let q = at.normalize_or(Vec3::Y);
        let k = q.dot(belt);
        if k.abs() < 0.20 {
            cream
        } else if k.abs() > 0.90 {
            sky
        } else {
            was
        }
    });
    m
}

/// Every machine with a picture: there is one ball, and it is where the clock says.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn roll_the_ball(
    mut commands: Commands,
    event: Res<Event>,
    lane: Res<Lane>,
    planet: Res<CurrentPlanet>,
    tins: Res<Tins>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut kept: Local<Option<Handle<Mesh>>>,
    mut round: Query<(Entity, &mut Transform), (With<Round>, Without<Skin>)>,
    mut skin: Query<&mut Transform, (With<Skin>, Without<Round>)>,
) {
    let on = event.on(EventKind::Recess);
    let now = on.and_then(|on| ball(on, &lane, planet.radius)).filter(|b| b.up < 120.0);
    let Some(b) = now else {
        for (e, _) in &round {
            commands.entity(e).despawn();
        }
        return;
    };
    let Ok((_, mut tf)) = round.single_mut() else {
        let body = kept.get_or_insert_with(|| meshes.add(mesh(ball_mesh(&planet)))).clone();
        commands
            .spawn((Round, StageScoped, Transform::from_translation(b.dir * (planet.radius + 60.0)), Visibility::default()))
            .with_children(|c| {
                c.spawn((Skin, Mesh3d(body), MeshMaterial3d(tins.made.clone()), Transform::default()));
            });
        return;
    };
    let press = 1.0 - 0.34 * b.flat;
    let wide = 1.0 + 0.20 * b.flat;
    // (it sits in the ground by as much as a thing that heavy does)
    let mid = planet.surface(b.dir) + b.up + BIG * press - 0.04;
    let frame = sphere::frame_quat(b.dir, if b.way == Vec3::ZERO { sphere::tangent_frame(b.dir).0 } else { b.way });
    *tf = Transform { translation: b.dir * mid, rotation: frame, scale: Vec3::new(wide, press, wide) };
    if let Ok(mut s) = skin.single_mut() {
        // (forward is -Z in there, and a ball that rolls forward turns over its -X side)
        s.rotation = Quat::from_rotation_x(-b.ran / BIG - b.up * 0.12) * Quat::from_rotation_z(0.4);
    }
}

/// The bells, the bounces, what it rolls over; and what flies up behind it.
#[allow(clippy::too_many_arguments)]
fn noise(
    mut commands: Commands,
    time: Res<Time>,
    going: Going,
    event: Res<Event>,
    lane: Res<Lane>,
    planet: Res<CurrentPlanet>,
    me: Query<&Player, With<LocalPlayer>>,
    mut shake: ResMut<Shake>,
    mut beats: Local<Beats>,
    (mut last, mut next): (Local<Option<Ball>>, Local<(f32, f32)>),
    mut bells: MessageWriter<SfxMsg>,
    mut out: MessageWriter<SfxAt>,
) {
    let Some(on) = event.on(EventKind::Recess).filter(|_| going.on()) else {
        *last = None;
        return;
    };
    beats.look(on);
    if beats.passed(0.05) || beats.passed(second_bell(on)) {
        bells.write(SfxMsg(Sfx::SchoolBell));
    }
    let now = ball(on, &lane, planet.radius);
    let was = std::mem::replace(&mut *last, now);
    let (Some(b), Some(me)) = (now, me.iter().next()) else { return };
    let at = planet.surface_point(b.dir);
    let near = 1.0 - (sphere::arc_dist(b.dir, me.dir, planet.radius) / 30.0).min(1.0);
    let thump = |commands: &mut Commands, hard: f32| {
        let up = b.dir;
        fx::draw(commands, move |d: &mut Bits| {
            for i in 0..(18.0 * hard) as usize {
                let a = i as f32 * 2.4;
                let (x, z) = sphere::tangent_frame(up);
                let way = x * a.cos() + z * a.sin();
                d.puff(at + way * 1.5 + up * 0.2, up, way * 7.0 * hard + up * 1.5, 0.75 * hard.sqrt(), 0.7);
            }
        });
    };
    if !b.rolls {
        // each time it comes down
        let g = planet.kind.def().gait.gravity * 1.5;
        let mut t = FALLS.1;
        for (i, high) in std::iter::once(&f32::NAN).chain(BOUNCES.iter()).enumerate().take(3) {
            if high.is_finite() {
                t += 0.09 + 2.0 * (2.0 * high / g).sqrt();
            }
            if beats.passed(t) && kicked(on).is_none_or(|k| k.1 > t) {
                let hard = [1.0, 0.62, 0.32][i];
                out.write(SfxAt { db: 3.0 - 5.0 * i as f32, pitch: i as f32 * 1.5, ..SfxAt::new(Sfx::Boing, at) });
                thump(&mut commands, hard);
                shake.add(0.42 * hard * near);
            }
        }
        return;
    }
    // off it goes
    if was.is_some_and(|w| !w.rolls) {
        out.write(SfxAt { db: 4.0, pitch: 3.0, ..SfxAt::new(Sfx::Boing, at) });
        let (up, way) = (b.dir, b.way);
        fx::draw(&mut commands, move |d: &mut Bits| {
            d.add(Bit::new(Shape::Burst { points: 9 }, at + up * BIG - way * BIG, up, 2.3, 0.22, bits::WHITE_HOT).to(bits::GOLD));
            d.cheer(at + up * BIG - way * BIG, up, 12, 7.0, bits::GOLD);
        });
        shake.add(0.30 * near);
        next.0 = 0.0;
    }
    // over a house, and down behind it
    if let Some(w) = was.filter(|w| w.rolls) {
        if w.up <= 0.02 && b.up > 0.02 {
            out.write(SfxAt { db: 0.0, pitch: 4.0, ..SfxAt::new(Sfx::Boing, at) });
        }
        if w.up > 0.02 && b.up <= 0.02 {
            out.write(SfxAt { db: 1.0, ..SfxAt::new(Sfx::Boing, at) });
            thump(&mut commands, 0.6);
            shake.add(0.25 * near);
        }
    }
    next.0 -= time.delta_secs();
    next.1 -= time.delta_secs();
    if next.0 <= 0.0 && b.up <= 0.02 {
        next.0 = 0.60;
        out.write(SfxAt::new(Sfx::Rolling, at));
    }
    if next.1 <= 0.0 && b.up <= 0.02 {
        next.1 = 0.05;
        let (up, way) = (b.dir, b.way);
        fx::draw(&mut commands, move |d: &mut Bits| {
            let side = way.cross(up) * (rand::random::<f32>() * 2.0 - 1.0);
            d.puff(at - way * 1.2 + side * 1.1 + up * 0.2, up, -way * 1.5 + side * 2.0 + up * 1.2, 0.55, 0.6);
        });
    }
}
