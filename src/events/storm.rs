//! What there is to see of the DUST STORM besides two torn sheets of dust (`scenery::dust`): it has a
//! body. Heaps of it, each with a light side, a dark one and a line round it, roll up out of the
//! ground all along its edge, climb over one another and are gone at the top. So from outside it is
//! a wall with somewhere behind it, and from inside it is a room with the wind in it. A few
//! tumbleweeds run on ahead, who have seen it before.
//!
//! A wall that hides him would hide what comes for him: it opens wherever he is, and wherever one
//! has to look to see him ([`room`]).
//!
//! Where it goes, and whom nobody can aim at in it, is `events_world`'s business; that those who
//! would have liked to are looking for him is `gaze`'s.

use super::{level, ramp, roll, Event, EventKind};
use crate::bits::{Bit, Bits, Shape};
use crate::content::planets::PlanetKind;
use crate::events_world::{DustStorm, DustStormVis};
use crate::meshkit::{at, MeshData};
use crate::milo;
use crate::planet::{CurrentPlanet, StageScoped};
use crate::player::{LocalPlayer, Player, PlayerRig};
use crate::scenery::kit::{v3, Paints};
use crate::sphere;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// One row of heaps, all the way round it.
struct Row {
    n: usize,
    /// Metres from the middle of a heap to its skin, the smallest and the biggest.
    size: (f32, f32),
    /// Where one begins and where it ends: how far out (of the storm's radius), and how high.
    out: (f32, f32),
    high: (f32, f32),
    /// Seconds from the one to the other, and how fast the row goes round, radians a second.
    secs: f32,
    turn: f32,
}

const WALL: [Row; 3] = [
    // the hem, which is always falling over its own feet
    Row { n: 24, size: (1.5, 2.5), out: (1.09, 1.00), high: (-0.2, 1.5), secs: 3.0, turn: 0.10 },
    Row { n: 28, size: (3.2, 4.6), out: (1.02, 0.97), high: (0.4, 6.2), secs: 5.2, turn: 0.07 },
    Row { n: 20, size: (2.2, 3.4), out: (0.97, 0.86), high: (5.6, 10.4), secs: 4.4, turn: 0.085 },
];
const WEEDS: usize = 5;
/// Strokes of wind in the air at once.
const GUSTS: usize = 18;

#[derive(Component)]
struct Heap {
    row: usize,
    i: usize,
}

#[derive(Component)]
struct Weed(usize);

#[derive(Resource)]
struct Store {
    heap: Handle<Mesh>,
    weed: Handle<Mesh>,
    paint: Handle<StandardMaterial>,
}

pub fn register_looks(app: &mut App) {
    app.add_systems(Startup, make).add_systems(
        Update,
        (come_and_go, billow, run_ahead, wind)
            .chain()
            .after(crate::events_world::dust_storm_visuals)
            .after(crate::bits::step)
            .before(crate::bits::paint)
            .run_if(in_state(crate::AppState::InRun).and(resource_exists::<CurrentPlanet>)),
    );
}

fn make(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let p = crate::scenery::paints(PlanetKind::Mars);
    commands.insert_resource(Store { heap: meshes.add(heap(&p).build()), weed: meshes.add(weed(&p).build()), paint: milo::paint(&mut materials) });
}

/// A big one, and three that are growing out of it.
fn heap(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    m.add_ball(Vec3::ONE, 22, 12, Transform::IDENTITY, Color::WHITE);
    for (a, up, r) in [(0.4f32, 0.50f32, 0.54f32), (2.5, 0.30, 0.60), (4.4, 0.62, 0.47)] {
        let out = Vec3::new(a.cos() * up.cos(), up.sin(), a.sin() * up.cos());
        m.add_ball(Vec3::splat(r), 14, 8, at(out * 0.74), Color::WHITE);
    }
    let [low, mid, top] = [0xA4583A, 0xD78C55, 0xF4C88F].map(|c| v3(p.lit(c)));
    m.paint_since(0, |q, _, _| {
        let k = (q.y + 0.9) / 2.0;
        low.lerp(mid, ramp(0.0, 0.5, k)).lerp(top, ramp(0.5, 0.95, k))
    });
    m
}

/// A ball of loose ends. (Few, and stout: the ink draws a line on either side of each of them, and
/// of a thin one nothing else is left.)
fn weed(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    for i in 0..8 {
        let n = i as f32;
        let turn = Quat::from_rotation_y(n * 2.399) * Quat::from_rotation_x(n * 1.13);
        let r = 0.60 + 0.40 * (n * 0.618).fract();
        let twig: Vec<Vec3> = (0..=14)
            .map(|k| {
                let a = k as f32 / 14.0 * TAU * 0.86;
                turn * (Vec3::new(a.cos(), 0.0, a.sin()) * r * (1.0 + 0.10 * (a * 5.0 + n).sin()) + Vec3::Y * 0.10 * (a * 3.0 + n).sin())
            })
            .collect();
        let radii: Vec<f32> = (0..=14).map(|k| 0.095 - 0.055 * (k as f32 / 14.0)).collect();
        m.add_tube(&twig, &radii, 5, Transform::IDENTITY, p.lit([0xE0B672, 0xC4924F, 0xF2D492][i % 3]));
    }
    m
}

/// How much of it is standing: it gets up off the ground, and lies down on it again.
fn standing(dome: Option<(&Transform, &Visibility)>) -> f32 {
    dome.filter(|(_, v)| **v != Visibility::Hidden).map_or(0.0, |(tf, _)| (tf.scale.y / tf.scale.x.max(0.01)).clamp(0.0, 1.0))
}

fn come_and_go(
    mut commands: Commands,
    event: Res<Event>,
    store: Res<Store>,
    dome: Query<(&Transform, &Visibility), With<DustStormVis>>,
    here: Query<Entity, Or<(With<Heap>, With<Weed>)>>,
) {
    let on = event.on(EventKind::Storm).is_some() || standing(dome.iter().next()) > 0.0;
    if on != here.is_empty() {
        return;
    }
    if !on {
        for e in &here {
            commands.entity(e).try_despawn();
        }
        return;
    }
    let body = |mesh: &Handle<Mesh>| (Mesh3d(mesh.clone()), MeshMaterial3d(store.paint.clone()), Transform::from_scale(Vec3::ZERO), Visibility::Hidden, StageScoped);
    for (row, r) in WALL.iter().enumerate() {
        for i in 0..r.n {
            // (a wall as wide as a town would have the whole crowd in its shade)
            commands.spawn((Heap { row, i }, body(&store.heap), NotShadowCaster));
        }
    }
    for i in 0..WEEDS {
        commands.spawn((Weed(i), body(&store.weed)));
    }
}

/// How much of a heap so `wide` there may be at `c`: none near him, and none between him and the
/// lens.
fn room(c: Vec3, wide: f32, eye: Vec3, him: Vec3) -> f32 {
    let line = him - eye;
    let k = ((c - eye).dot(line) / line.length_squared().max(1e-4)).clamp(0.0, 1.0);
    ramp(wide + 3.0, wide + 9.0, c.distance(eye + line * k))
}

#[allow(clippy::type_complexity)]
fn billow(
    time: Res<Time>,
    storm: Res<DustStorm>,
    planet: Res<CurrentPlanet>,
    dome: Query<(&Transform, &Visibility), (With<DustStormVis>, Without<Heap>)>,
    cam: Query<&Transform, (With<PlayerRig>, Without<Heap>)>,
    me: Query<&Transform, (With<LocalPlayer>, Without<PlayerRig>, Without<Heap>)>,
    mut heaps: Query<(&Heap, &mut Transform, &mut Visibility)>,
) {
    let up = standing(dome.iter().next());
    let there = up > 0.0 && storm.dir != Vec3::ZERO;
    let eye = cam.single().map_or(Vec3::ZERO, |c| c.translation);
    let him = me.iter().next().map_or(eye, |tf| tf.translation);
    let (now, r) = (time.elapsed_secs(), planet.radius);
    let ahead = level(storm.heading, storm.dir);
    for (h, mut tf, mut vis) in &mut heaps {
        if !there {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let row = &WALL[h.row];
        let who = (h.row * 64 + h.i) as u32;
        // one after another in the same place, and no two of them alike
        let life = now / (row.secs * (0.85 + 0.30 * roll(0, who, 1))) + 7.0 * roll(0, who, 2);
        let (n, k) = (life.floor() as u32, life.fract());
        let die = |what: u32| roll(n, who, what);
        let round = (h.i as f32 + 0.8 * die(3)) / row.n as f32 * TAU + now * row.turn;
        let out = Quat::from_axis_angle(storm.dir, round) * ahead;
        let (from, to) = row.out;
        let dir = sphere::offset_dir(storm.dir, out, storm.radius * (from + (to - from) * k) * (0.88 + 0.12 * up), r);
        // (it goes over a mesa like a wave over a step, and has not got time for all of it)
        let ground = r + 0.55 * (planet.surface(dir) - r);
        let (low, high) = row.high;
        // the side that comes for you is the one that is in a hurry
        let eager = 0.88 + 0.12 * round.cos();
        let size = (row.size.0 + (row.size.1 - row.size.0) * die(4)) * eager * ramp(0.0, 0.30, k) * (1.0 - ramp(0.66, 1.0, k)) * (0.30 + 0.70 * up);
        let mid = dir * (ground + (low + (high - low) * k.powf(0.85)) * up);
        tf.translation = mid;
        tf.rotation = sphere::frame_quat(dir, level(out, dir)) * Quat::from_rotation_x(0.40 - 0.95 * k) * Quat::from_rotation_y(die(5) * TAU);
        let size = size * room(mid, size, eye, him);
        tf.scale = Vec3::new(1.10, 0.90, 1.10) * size;
        vis.set_if_neq(if size > 0.05 { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// They hop along in front of it, and it never quite catches them.
fn run_ahead(
    time: Res<Time>,
    storm: Res<DustStorm>,
    planet: Res<CurrentPlanet>,
    dome: Query<(&Transform, &Visibility), (With<DustStormVis>, Without<Weed>)>,
    mut weeds: Query<(&Weed, &mut Transform, &mut Visibility)>,
) {
    let up = standing(dome.iter().next());
    let there = up > 0.0 && storm.dir != Vec3::ZERO;
    let (now, r) = (time.elapsed_secs(), planet.radius);
    let ahead = level(storm.heading, storm.dir);
    let side = ahead.cross(storm.dir);
    for (w, mut tf, mut vis) in &mut weeds {
        vis.set_if_neq(if there { Visibility::Inherited } else { Visibility::Hidden });
        if !there {
            continue;
        }
        let i = w.0 as f32;
        let aside = (i - 2.0) * 6.0 + 2.5 * (now * 0.37 + i * 1.7).sin();
        let far = (storm.radius * storm.radius - aside * aside).max(0.0).sqrt() + 4.0 + 2.4 * (now * 0.61 + i * 2.4).sin();
        let way = ahead * far + side * aside;
        let dir = sphere::offset_dir(storm.dir, way.normalize_or(ahead), way.length(), r);
        let hop = (now * (1.25 + 0.17 * (i % 2.0)) + i * 0.37).fract();
        let size = [0.78, 0.62, 0.92, 0.70, 0.84][w.0 % 5];
        tf.translation = planet.surface_point(dir) + dir * (size * 0.82 + 4.0 * hop * (1.0 - hop) * (0.55 + 0.30 * (i % 3.0)));
        tf.rotation = sphere::frame_quat(dir, level(ahead, dir)) * Quat::from_rotation_x(-now * 4.4 - i) * Quat::from_rotation_z(i);
        tf.scale = Vec3::splat(size * up);
    }
}

/// How much of the storm there is where he stands, 0..1. (The wind is ahead of the dust.)
pub fn about(storm: &DustStorm, r: f32, dir: Vec3) -> f32 {
    if !storm.active || storm.dir == Vec3::ZERO {
        return 0.0;
    }
    ramp(storm.radius + 8.0, storm.radius - 3.0, sphere::arc_dist(dir, storm.dir, r))
}

/// What it is like in there: long strokes of it, and sand.
fn wind(time: Res<Time>, storm: Res<DustStorm>, planet: Res<CurrentPlanet>, me: Query<&Player, With<LocalPlayer>>, mut owed: Local<f32>, mut bits: ResMut<Bits>) {
    let Some(p) = me.iter().next() else { return };
    let (now, dt, r) = (time.elapsed_secs(), time.delta_secs(), planet.radius);
    let k = about(&storm, r, p.dir);
    if k <= 0.0 || dt <= 0.0 {
        return;
    }
    // it goes round, and it goes somewhere
    let way = |d: Vec3| {
        let round = d.cross(-level(storm.dir, d)) * ramp(1.0, 7.0, sphere::arc_dist(d, storm.dir, r));
        level(round + storm.heading * 0.5, d)
    };
    let (t, b) = sphere::tangent_frame(p.dir);
    let there = |a: f32, far: f32| sphere::offset_dir(p.dir, t * a.cos() + b * a.sin(), far, r);
    let dust = bits.dust;
    for i in 0..GUSTS {
        let life = now / (0.70 + 0.25 * roll(1, i as u32, 0)) + 9.0 * roll(1, i as u32, 1);
        let (n, l) = (life.floor() as u32, life.fract());
        let die = |what: u32| roll(n, i as u32, what);
        let foot = there(die(2) * TAU, 2.5 + 13.5 * die(3).sqrt());
        let w = way(foot);
        let here = foot * (planet.surface(foot) + 0.4 + 4.4 * die(4) * die(4)) + w * (l - 0.5) * 16.0;
        let swell = (l * PI).sin();
        bits.streak(here, here - w * 4.2 * swell, 0.075, dust * 1.9, 0.62 * k * swell);
    }
    *owed = (*owed + dt * 22.0 * k).min(4.0);
    while *owed >= 1.0 {
        *owed -= 1.0;
        let any = rand::random::<f32>;
        let foot = there(any() * TAU, 3.0 + 11.0 * any());
        let w = way(foot);
        let from = foot * (planet.surface(foot) + 0.2 + 2.6 * any()) - w * 5.0;
        bits.add(Bit::new(Shape::Chip, from, foot, 0.05 + 0.07 * any(), 0.9, dust * (0.7 + 0.5 * any())).vel(w * (10.0 + 6.0 * any()) + foot * 1.2).falls(3.0).spin(any() * TAU, 9.0).filler());
    }
}

/// The wall is a wall wherever nobody is, and there is none of it where somebody is.
pub fn self_check() -> Result<(), String> {
    for r in &WALL {
        let apart = TAU * crate::events_world::STORM_RADIUS / r.n as f32;
        if r.size.1 * 2.0 < apart * 0.75 {
            return Err(format!("storm: one can see through a row of {} heaps", r.n));
        }
    }
    let (eye, him) = (Vec3::new(0.0, 5.0, 6.6), Vec3::Y);
    for wide in [1.5, 4.6] {
        if room(him + Vec3::X * (wide + 2.9), wide, eye, him) > 0.0 || room(eye.lerp(him, 0.5) + Vec3::Y * wide, wide, eye, him) > 0.0 {
            return Err("storm: it stands in front of him".into());
        }
        if room(him - Vec3::Z * (wide + 9.1), wide, eye, him) < 1.0 {
            return Err("storm: there is no wall where nobody is".into());
        }
    }
    Ok(())
}
