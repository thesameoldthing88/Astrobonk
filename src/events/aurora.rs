//! AURORA CURTAIN, on BRRRR-9. It comes down. Tall green folds stand on the ice and walk, slowly,
//! with gaps between them. Whoever is touched freezes where he stands; one more knock and he is a
//! hundred pieces, and they fly. It does a little of that to him, too, and he skates on with a cold.
//!
//! Where a fold stands follows from the event's age and seed and nothing else ([`fold`]), so every
//! machine has it in the same place, freezes the same bodies ([`Rime`]) and lets its own man be
//! touched. What a touch costs, and who goes to pieces, is the host's.

use super::{ramp, Event, EventKind, On};
use crate::bits::{Bit, Bits, Shape};
use crate::enemies::{Boss, Buried, Enemy, Stunned};
use crate::interact::Pot;
use crate::messages::{HitBy, HitMsg, PlayerHitMsg, Sfx, SfxAt};
use crate::planet::{CurrentPlanet, StageScoped};
use crate::player::{Player, PlayerRig};
use crate::run::PlayerState;
use crate::worlds::brrrr9::cut::COLD;
use crate::worlds::brrrr9::helper::RinkTelemetry;
use bevy::ecs::message::MessageCursor;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use rand::Rng;
use std::f32::consts::{PI, TAU};

/// How many of them stand round the world, how fast they walk where the squad stood (m/s), and how
/// many metres in front of it the first of them comes down.
const FOLDS: usize = 8;
const WALKS: f32 = 3.0;
const FIRST: f32 = 23.0;
/// This near to one is in it (m).
const TOUCH: f32 = 0.85;
/// Where along itself it has a gap: below this ([`gate`]).
const GAP: f32 = -0.28;
/// They stand from pole to pole, or nearly (radians).
const ENDS: f32 = 1.28;
/// How long somebody is ice, and one of the better sort.
pub const FROZEN: (f32, f32) = (4.0, 2.0);
/// What one of the better sort loses when he is knocked out of it; what it costs him, and for how
/// long it leaves him alone after it.
const ELITE_LOSES: f32 = 0.34;
const NIPS: f32 = 8.0;
const AGAIN: f32 = 1.4;

/// The three directions its map is laid out by: the axis they walk round, and the two that span
/// the way they walk.
fn map(on: &On) -> (Vec3, Vec3, Vec3) {
    (on.at.cross(on.north).normalize_or(Vec3::X), on.at, on.north)
}

/// Whether fold `i` is there at the latitude `lat`: above [`GAP`] it is.
fn gate(i: usize, lat: f32, age: f32, r: f32) -> f32 {
    let s = lat * r;
    (s / 4.6 + i as f32 * 2.1 + age * 0.10).sin() + 0.35 * (s / 1.9 + i as f32 * 4.0).sin()
}

/// The longitude of fold `i` there.
fn fold(on: &On, i: usize, lat: f32, age: f32, r: f32) -> f32 {
    let s = lat * r;
    let bends = 2.6 * (s / 8.5 + i as f32 * 1.7 + age * 0.33).sin() + 1.0 * (s / 3.7 - age * 0.62 + i as f32).sin();
    (FIRST + bends - WALKS * age) / r + i as f32 / FOLDS as f32 * TAU + on.roll(i as u32, 3) * 0.06
}

fn spot(on: &On, lat: f32, long: f32) -> Vec3 {
    let (a, u, v) = map(on);
    (a * lat.sin() + (u * long.cos() + v * long.sin()) * lat.cos()).normalize()
}

/// How far `d` is from the nearest piece of any of them (m).
pub fn near(on: &On, d: Vec3, r: f32) -> f32 {
    let (a, u, v) = map(on);
    let lat = d.dot(a).clamp(-1.0, 1.0).asin();
    if lat.abs() > ENDS {
        return f32::MAX;
    }
    let long = d.dot(v).atan2(d.dot(u));
    (0..FOLDS)
        .filter(|i| gate(*i, lat, on.age, r) > GAP)
        .map(|i| {
            let off = (long - fold(on, i, lat, on.age, r) + PI).rem_euclid(TAU) - PI;
            // (they stand askew: straight across is a little less than along the parallel)
            off.abs() * lat.cos() * r * 0.9
        })
        .fold(f32::MAX, f32::min)
}

/// The middle of a piece of the nearest of them (the staged test puts people there).
pub fn in_the_way(on: &On, r: f32) -> Vec3 {
    let lats = (-40..40).map(|i| i as f32 * 0.02);
    let there = lats.filter(|lat| gate(0, *lat, on.age, r) > GAP + 0.5).min_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(0.0);
    spot(on, there, fold(on, 0, there, on.age, r))
}

/// How far down they are, 0..1: they come down from the sky, and go up again.
pub fn down(on: &On) -> f32 {
    let row = on.row();
    ramp(0.3, row.warn, on.age).powi(2) * ramp(0.0, row.out, on.left())
}

pub fn air(on: &On) -> super::Air {
    let k = down(on);
    super::Air { sun: 1.0 - 0.45 * k, light: 1.0 - 0.10 * k, tint: Vec3::new(0.40, 1.0, 0.72), share: 0.30 * k, veil: Vec3::new(0.05, 0.30, 0.24).extend(0.45 * k), shut: 0.0 }
}

// ─── the rules ──────────────────────────────────────────────────────────────

/// He is ice. (Every machine puts it on whoever it sees touched; the host's word is what counts.)
#[derive(Component, Clone, Copy, Debug)]
pub struct Rime {
    pub left: f32,
    pub age: f32,
}

pub fn register(app: &mut App) {
    use crate::net::is_simulating;
    app.add_systems(
        Update,
        (
            freeze.after(crate::enemies::enemy_move).after(crate::netenemy::drive_proxies),
            nip.after(crate::player::player_physics).before(crate::combat::apply_player_hits),
            shatter.after(freeze).before(crate::combat::apply_hits).run_if(is_simulating),
        )
            .after(super::tick)
            .run_if(in_state(crate::AppState::InRun).and(crate::world_live)),
    );
}

/// EVERY machine: whoever stands in one stands there.
#[allow(clippy::type_complexity)]
fn freeze(
    mut commands: Commands,
    time: Res<Time>,
    role: Res<crate::net::NetRole>,
    event: Res<Event>,
    planet: Res<CurrentPlanet>,
    mut told: ResMut<RinkTelemetry>,
    mut sfx: MessageWriter<SfxAt>,
    mut q: Query<(Entity, &Enemy, &Transform, Option<&mut Rime>), (Without<Boss>, Without<Buried>, Without<Pot>, Without<crate::bosses::Part>)>,
) {
    let on = event.on(EventKind::AuroraCurtain).filter(|o| o.at_work());
    let dt = time.delta_secs();
    for (id, e, tf, rime) in &mut q {
        if let Some(mut rime) = rime {
            (rime.left, rime.age) = (rime.left - dt, rime.age + dt);
            if rime.left <= 0.0 {
                commands.entity(id).try_remove::<Rime>();
            }
            continue;
        }
        let Some(on) = on else { continue };
        if e.hover > 3.0 || e.hp <= 0.0 && role.simulates() || near(on, e.dir, planet.radius) > TOUCH + 0.3 * e.scale {
            continue;
        }
        let secs = if e.elite { FROZEN.1 } else { FROZEN.0 };
        commands.entity(id).try_insert(Rime { left: secs, age: 0.0 });
        if role.simulates() {
            commands.entity(id).try_insert(Stunned { secs });
        }
        told.frozen += 1;
        sfx.write(SfxAt { sfx: Sfx::Freeze, pos: tf.translation, db: 0.0, pitch: 3.0 - 3.0 * e.scale, by: None });
    }
}

/// HOST: one more knock.
fn shatter(mut hits: ResMut<Messages<HitMsg>>, mut seen: Local<MessageCursor<HitMsg>>, mut told: ResMut<RinkTelemetry>, mut q: Query<(&Enemy, &mut Rime)>) {
    let mut more = Vec::new();
    for m in seen.read(&hits) {
        let Ok((e, mut rime)) = q.get_mut(m.target) else { continue };
        // (what froze him does not break him as well)
        if rime.age < 0.25 || rime.left <= 0.0 || m.amount <= 0.0 || e.hp <= 0.0 {
            continue;
        }
        rime.left = 0.0;
        told.burst += 1;
        let amount = if e.elite { e.max_hp * ELITE_LOSES } else { e.hp + 1.0 };
        more.push(HitMsg { source: None, target: m.target, amount, crit: false, knock: m.knock, by: m.source.map_or(m.by, HitBy::Deed) });
    }
    for m in more {
        hits.write(m);
    }
    // (our own are not to be read again: whoever they are meant for is done with)
    seen.clear(&hits);
}

/// EVERY machine, for the bodies it moves: he goes through one himself.
fn nip(event: Res<Event>, role: Res<crate::net::NetRole>, planet: Res<CurrentPlanet>, mut men: Query<(Entity, &Player, &mut PlayerState)>, mut hits: MessageWriter<PlayerHitMsg>, mut sfx: MessageWriter<SfxAt>) {
    let Some(on) = event.on(EventKind::AuroraCurtain).filter(|o| o.at_work()) else { return };
    for (e, p, mut ps) in &mut men {
        if ps.dead || ps.cold > COLD - AGAIN || p.height > 5.0 || near(on, p.dir, planet.radius) > TOUCH {
            continue;
        }
        ps.cold = COLD;
        let at = planet.surface_point(p.dir);
        if role.simulates() {
            hits.write(PlayerHitMsg { victim: e, amount: NIPS, from: at, attacker: None, who: None });
        }
        sfx.write(SfxAt { sfx: Sfx::Freeze, pos: at, db: 3.0, pitch: -3.0, by: Some(e) });
        sfx.write(SfxAt { sfx: Sfx::Shiver, pos: at, db: 0.0, pitch: 0.0, by: Some(e) });
    }
}

// ─── what is seen of it ─────────────────────────────────────────────────────

pub fn register_looks(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        (hang.after(crate::player::camera_rig), (encase, sparkle).after(crate::bits::step).before(crate::bits::paint).after(crate::horde::act)).after(super::tick),
    );
}

#[derive(Resource)]
struct Cloth {
    mesh: Handle<Mesh>,
    ice: Handle<Mesh>,
    glass: Handle<StandardMaterial>,
    drawn: bool,
}

/// Somebody's block of it.
#[derive(Component)]
struct Block {
    of: Entity,
    at: Vec3,
    size: f32,
    age: f32,
}

const FROST: Vec3 = Vec3::new(0.80, 1.0, 1.08);

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mesh = meshes.add(crate::worlds::brrrr9::looks::empty());
    let light = materials.add(StandardMaterial { unlit: true, cull_mode: None, alpha_mode: AlphaMode::Add, fog_enabled: false, depth_bias: 12.0, ..default() });
    commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(light), Transform::IDENTITY, bevy::camera::visibility::NoFrustumCulling, NotShadowCaster, NotShadowReceiver));
    // a lump of it with a dozen faces and no two alike
    let mut m = crate::meshkit::MeshData::new();
    let rim = |i: usize, w: f32, y: f32, d: &mut crate::scenery::kit::Dice| {
        let a = i as f32 / 7.0 * TAU + d.range(-0.12, 0.12);
        Vec3::new(a.cos() * w * d.range(0.86, 1.12), y + d.range(-0.05, 0.05), a.sin() * w * d.range(0.86, 1.12))
    };
    let mut d = crate::scenery::kit::Dice::new(77);
    let rows: Vec<Vec<Vec3>> = [(0.60, -0.62), (0.74, -0.20), (0.66, 0.36), (0.34, 0.80)].iter().map(|(w, y)| (0..7).map(|i| rim(i, *w, *y, &mut d)).collect()).collect();
    let flat = |m: &mut crate::meshkit::MeshData, a: Vec3, b: Vec3, c: Vec3, shade: f32| {
        m.add_facet([a, c, b], Color::linear_rgba(0.50 * shade, 0.86 * shade, 0.96 * shade, 1.0));
    };
    for w in rows.windows(2) {
        for i in 0..7 {
            let j = (i + 1) % 7;
            let s = d.range(0.70, 1.25);
            flat(&mut m, w[0][i], w[1][i], w[1][j], s);
            flat(&mut m, w[0][i], w[1][j], w[0][j], s * d.range(0.85, 1.15));
        }
    }
    let top = Vec3::new(0.05, 1.0, 0.02);
    for i in 0..7 {
        flat(&mut m, rows[3][i], top, rows[3][(i + 1) % 7], d.range(0.9, 1.4));
    }
    let glass = materials.add(StandardMaterial { base_color: Color::srgba(0.80, 0.97, 1.0, 0.50), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.15, reflectance: 0.8, emissive: LinearRgba::rgb(0.02, 0.10, 0.12), ..default() });
    commands.insert_resource(Cloth { mesh, ice: meshes.add(m.build()), glass, drawn: false });
}

/// Rows of the cloth: how high (m), what colour and how bright.
const HEM: [(f32, Vec3, f32); 7] = [
    (0.0, Vec3::new(0.70, 1.60, 1.15), 0.62),
    (0.7, Vec3::new(0.30, 1.35, 0.70), 0.52),
    (2.4, Vec3::new(0.12, 1.10, 0.52), 0.40),
    (5.5, Vec3::new(0.08, 0.90, 0.52), 0.30),
    (10.0, Vec3::new(0.10, 0.58, 0.62), 0.20),
    (16.0, Vec3::new(0.34, 0.26, 0.74), 0.11),
    (24.0, Vec3::new(0.50, 0.16, 0.62), 0.0),
];

/// The light itself. Only what stands on this side of the horizon is made.
fn hang(
    time: Res<Time>,
    event: Res<Event>,
    planet: Option<Res<CurrentPlanet>>,
    mut cloth: ResMut<Cloth>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut bits: ResMut<Bits>,
    cam: Query<&GlobalTransform, With<PlayerRig>>,
) {
    let on = event.on(EventKind::AuroraCurtain).zip(planet);
    if on.is_none() && !cloth.drawn {
        return;
    }
    cloth.drawn = on.is_some();
    let mut ink = crate::worlds::brrrr9::looks::Ink::default();
    if let (Some((on, planet)), Ok(cam)) = (on, cam.single()) {
        let (r, lens, now) = (planet.radius, cam.translation(), time.elapsed_secs());
        let here = lens.normalize_or(Vec3::Y);
        let k = down(on);
        let lift = 46.0 * (1.0 - k).powi(2);
        let step = 0.62 / r;
        let n = (2.0 * ENDS / step) as i32;
        for i in 0..FOLDS {
            let mut last: Option<[u32; 7]> = None;
            for s in 0..=n {
                let lat = -ENDS + s as f32 * step;
                let there = ramp(GAP, GAP + 0.30, gate(i, lat, on.age, r)) * ramp(0.0, 0.12, ENDS - lat.abs());
                let d = spot(on, lat, fold(on, i, lat, on.age, r));
                let far = crate::sphere::arc_dist(d, here, r);
                // (a wall of light twenty metres high is seen from fifty)
                if there <= 0.0 || far > 62.0 {
                    last = None;
                    continue;
                }
                let foot = planet.surface_point(d) + d * (0.04 + lift);
                // it hangs in pleats, and they run along it
                let m = lat * r;
                let pleat = 0.52 + 0.30 * (m * 1.35 + (m * 0.31 + now * 0.5).sin() * 2.2 - now * 0.9).sin() + 0.18 * (m * 3.1 + now * 1.3 + i as f32).sin();
                let sway = (spot(on, lat, 0.01 + fold(on, i, lat, on.age, r)) - d).normalize_or_zero();
                // not a slab: where the lens is about to go through it, it thins out
                let close = ramp(1.5, 9.0, foot.distance(lens)) * (1.0 - ramp(44.0, 62.0, far));
                let col: [u32; 7] = std::array::from_fn(|h| {
                    let (up, c, a) = HEM[h];
                    let lean = sway * (0.10 * up * (m * 0.22 + now * 0.4 + up * 0.10).sin());
                    ink.at(foot + d * up + lean, c, a * there * close * (0.30 + 0.70 * pleat) * (0.25 + 0.75 * k))
                });
                if let Some(l) = last {
                    for h in 0..6 {
                        ink.tri(l[h], l[h + 1], col[h]);
                        ink.tri(col[h], l[h + 1], col[h + 1]);
                    }
                }
                last = Some(col);
                // what it stands on: a line nobody should be on, with teeth to either side
                if k > 0.5 && far < 40.0 {
                    let hot = bits.danger * 1.5;
                    let along = d.cross(sway).normalize_or_zero();
                    let at = |a: f32, side: f32| planet.surface_point((d + (along * a + sway * side) / r).normalize()) + d * 0.05;
                    let a = 0.85 * there * (k * 2.0 - 1.0);
                    bits.floor([[(at(-0.33, -0.10), hot, a), (at(-0.33, 0.10), hot, a)], [(at(0.33, -0.10), hot, a), (at(0.33, 0.10), hot, a)]]);
                    if s % 2 == 0 {
                        for side in [-1.0, 1.0] {
                            bits.floor([[(at(-0.26, 0.10 * side), hot, a), (at(0.26, 0.10 * side), hot, a)], [(at(0.0, TOUCH * side), hot, 0.3 * a), (at(0.0, TOUCH * side), hot, 0.3 * a)]]);
                        }
                    }
                }
            }
        }
    }
    if let Some(m) = meshes.get_mut(&cloth.mesh) {
        ink.into(m);
    }
}

/// Whoever is ice stands in a lump of it; and when he goes, so does the lump.
#[allow(clippy::type_complexity)]
fn encase(
    mut commands: Commands,
    time: Res<Time>,
    cloth: Res<Cloth>,
    mut bits: ResMut<Bits>,
    fresh: Query<(Entity, &Enemy, &Transform), (Added<Rime>, Without<Block>)>,
    bodies: Query<(&Transform, &Rime), Without<Block>>,
    mut blocks: Query<(Entity, &mut Block, &mut Transform)>,
    mut sfx: MessageWriter<SfxAt>,
) {
    let mut rng = rand::thread_rng();
    for (e, en, tf) in &fresh {
        let up = en.dir;
        let turn = Quat::from_rotation_y(rng.gen_range(0.0..TAU));
        let tf = Transform { translation: tf.translation, rotation: crate::sphere::frame_quat(up, crate::sphere::tangent_frame(up).0) * turn, scale: Vec3::splat(0.01) };
        commands.spawn((Block { of: e, at: tf.translation, size: en.scale * 0.98, age: 0.0 }, Mesh3d(cloth.ice.clone()), MeshMaterial3d(cloth.glass.clone()), tf, NotShadowCaster, StageScoped));
    }
    let dt = time.delta_secs();
    for (e, mut b, mut tf) in &mut blocks {
        b.age += dt;
        let left = bodies.get(b.of).ok().filter(|(_, r)| r.left > 0.0);
        let up = b.at.normalize_or(Vec3::Y);
        match left {
            Some((body, rime)) => {
                b.at = body.translation;
                tf.translation = b.at;
                // (it grows from the feet up, and trembles before it lets go of him by itself)
                let k = (b.age / 0.22).min(1.0);
                let shiver = if rime.left < 0.6 { 0.03 * (b.age * 34.0).sin() } else { 0.0 };
                tf.scale = b.size * Vec3::new(1.0 + shiver, k * (1.0 + 0.10 * (1.0 - k)), 1.0 - shiver);
            }
            None => {
                commands.entity(e).try_despawn();
                // ---- a hundred pieces, and they fly
                let many = if bits.len() < 900 { 34 } else if bits.len() < 1700 { 14 } else { 5 };
                let (x, y) = crate::sphere::tangent_frame(up);
                for i in 0..many {
                    let a = rng.gen_range(0.0..TAU);
                    let v = (x * a.cos() + y * a.sin()) * rng.gen_range(1.5..9.0) + up * rng.gen_range(4.0..17.0);
                    let c = FROST * rng.gen_range(0.55..1.35);
                    bits.add(Bit::new(Shape::Chip, b.at + up * rng.gen_range(-0.4..0.7) * b.size, up, rng.gen_range(0.08..0.30) * b.size, rng.gen_range(0.9..1.7), c).to(c * 0.8).vel(v).drag(0.4).falls(16.0).spin(a, rng.gen_range(-12.0..12.0)));
                    if i % 5 == 0 {
                        bits.add(Bit::new(Shape::Glint, b.at, up, rng.gen_range(0.20..0.45), rng.gen_range(0.3..0.6), FROST * 2.0).vel(v * 0.6).drag(1.0));
                    }
                }
                sfx.write(SfxAt { sfx: Sfx::Shatter, pos: b.at, db: 0.0, pitch: 2.0 - 2.0 * b.size, by: None });
            }
        }
    }
}

/// Fine ice hangs in the air under it.
fn sparkle(time: Res<Time>, event: Res<Event>, planet: Option<Res<CurrentPlanet>>, cam: Query<&GlobalTransform, With<PlayerRig>>, mut bits: ResMut<Bits>, mut owed: Local<f32>) {
    let (Some(on), Some(planet), Ok(cam)) = (event.on(EventKind::AuroraCurtain), planet, cam.single()) else { return };
    *owed += time.delta_secs() * 26.0 * down(on);
    let mut rng = rand::thread_rng();
    let ahead = cam.translation() + cam.forward() * 14.0;
    while *owed >= 1.0 {
        *owed -= 1.0;
        let d = (ahead + Vec3::new(rng.gen_range(-14.0..14.0), rng.gen_range(-14.0..14.0), rng.gen_range(-14.0..14.0))).normalize_or(Vec3::Y);
        let at = planet.surface_point(d) + d * rng.gen_range(0.5..7.0);
        bits.add(Bit::new(Shape::Glint, at, d, rng.gen_range(0.04..0.11), rng.gen_range(1.2..2.4), Vec3::new(0.5, 1.5, 1.1)).vel(d * -0.5).filler());
    }
}

// ─── self-check ─────────────────────────────────────────────────────────────

/// They come down where nobody stands, walk no faster than he walks, have gaps wide enough for him
/// and in reach, and stand where their own map says they do.
pub fn self_check() -> Result<(), String> {
    let r = EventKind::AuroraCurtain.row().world.def().radius;
    let row = EventKind::AuroraCurtain.row();
    for seed in 0..40u32 {
        let on = On { kind: EventKind::AuroraCurtain, age: row.warn, seed, at: Vec3::Y, north: Vec3::X, cue: None };
        if near(&on, on.at, r) < 9.0 {
            return Err(format!("aurora: it comes down on somebody's head ({:.1} m, seed {seed})", near(&on, on.at, r)));
        }
        for age in [2.0f32, 9.0, 20.0] {
            let on = On { age, ..on };
            for i in 0..FOLDS {
                let (mut widest, mut wall, mut gap, mut whole) = (0.0f32, 0.0f32, 0.0, 0.0);
                for s in 0..400 {
                    let lat = -0.9 + s as f32 * 0.0045;
                    let there = gate(i, lat, age, r) > GAP;
                    (gap, whole) = if there { (0.0, whole + 0.0045 * r) } else { (gap + 0.0045 * r, 0.0) };
                    (widest, wall) = (widest.max(gap), wall.max(whole));
                    if there && near(&on, spot(&on, lat, fold(&on, i, lat, age, r)), r) > 0.05 {
                        return Err("aurora: it is not where it is drawn".into());
                    }
                }
                if widest < 4.0 || wall > 34.0 {
                    return Err(format!("aurora: a fold {wall:.0} m long, with gaps of {widest:.1} m at most"));
                }
            }
        }
    }
    Ok(())
}
