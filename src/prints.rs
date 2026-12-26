//! Where he has been. These worlds are small enough to run all the way round, so the tracks he
//! leaves are still there, going the other way, when he gets back to them.
//!
//! `tread` reads every drawn astronaut's boots (`milo::Gait`) and presses what they do into the
//! ground: prints, the trough a shell leaves, the dent of a landing. It raises the dust as well:
//! steps, jumps, landings, slides and sparks off a rail. `ink` keeps the marks in one mesh.
//!
//! Presentation only: every machine with a picture draws its own, headless never does.

use crate::bits::{Bit, Bits, Shape, GOLD, WHITE_HOT};
use crate::content::planets::PlanetKind;
use crate::milo::{Gait, Milo, Stance};
use crate::planet::CurrentPlanet;
use crate::sphere;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::Indices;
use bevy::prelude::*;
use bevy::render::render_resource::PrimitiveTopology;
use rand::Rng;
use std::collections::{HashMap, VecDeque};
use std::f32::consts::TAU;

/// Marks kept: about three minutes of one astronaut running, which is three times round.
const KEEP: usize = 900;
/// The oldest of them are on their way out.
const FADING: f32 = 0.25;

/// One mark, worked out once: its corners on the ground, and what each does to the ground's own
/// colour (more than 1 lights it, less shades it).
struct Mark {
    at: Vec<(Vec3, Vec3)>,
    idx: Vec<u32>,
    deep: f32,
}

#[derive(Resource)]
pub struct Tracks {
    marks: VecDeque<Mark>,
    mesh: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
    dirty: bool,
}

pub fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mesh = meshes.add(empty());
    let mat = materials.add(StandardMaterial {
        unlit: true,
        cull_mode: None,
        alpha_mode: AlphaMode::Multiply,
        // under every ring and every flash (`bits` is at 30)
        depth_bias: 8.0,
        ..default()
    });
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(mat.clone()),
        Transform::IDENTITY,
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
    commands.insert_resource(Tracks { marks: VecDeque::new(), mesh, mat, dirty: false });
}

fn empty() -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, Vec::<[f32; 3]>::new())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, Vec::<[f32; 3]>::new())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, Vec::<[f32; 4]>::new())
        .with_inserted_indices(Indices::U32(Vec::new()))
}

/// A patch of ground to press something into: flat, tipped the way the hill is.
struct Patch {
    mid: Vec3,
    across: Vec3,
    along: Vec3,
}

impl Patch {
    fn at(planet: &CurrentPlanet, near: Vec3, along: Vec3) -> Self {
        const REACH: f32 = 0.25;
        let up = near.normalize_or(Vec3::Y);
        let along = (along - up * along.dot(up)).normalize_or(sphere::tangent_frame(up).0);
        let across = along.cross(up);
        let mid = planet.surface_point(up);
        let to = |d: Vec3| (planet.surface_point((mid + d * REACH).normalize_or(up)) - mid) / REACH;
        Self { mid: mid + up * 0.03, across: to(across), along: to(along) }
    }
    fn on(&self, x: f32, y: f32) -> Vec3 {
        self.mid + self.across * x + self.along * y
    }
}

/// What light does over a hollow: the pressed part is in shade, the lip on the far side of the
/// lamp catches it.
const HOLLOW: Vec3 = Vec3::new(0.42, 0.42, 0.55);
const LIP: Vec3 = Vec3::new(1.42, 1.38, 1.30);

impl Mark {
    fn new(deep: f32) -> Self {
        Self { at: Vec::with_capacity(40), idx: Vec::with_capacity(96), deep }
    }
    fn blob(&mut self, on: &Patch, mid: Vec2, size: Vec2, n: u32, col: Vec3) {
        let c = self.at.len() as u32;
        self.at.push((on.on(mid.x, mid.y), col));
        for i in 0..n {
            let (y, x) = (i as f32 / n as f32 * TAU).sin_cos();
            self.at.push((on.on(mid.x + x * size.x, mid.y + y * size.y), col));
            self.idx.extend([c, c + 1 + i, c + 1 + (i + 1) % n]);
        }
    }
    /// A boot: sole and heel, each with its lit lip.
    fn boot(on: &Patch, lip: Vec2, deep: f32) -> Self {
        let mut m = Self::new(deep);
        for (mid, size, n) in [(Vec2::new(0.0, 0.075), Vec2::new(0.108, 0.135), 10), (Vec2::new(0.0, -0.135), Vec2::new(0.086, 0.066), 8)] {
            m.blob(on, mid + lip * 0.030, size + 0.012, n, LIP);
            m.blob(on, mid, size, n, HOLLOW);
        }
        m
    }
}

impl Tracks {
    /// Something heavy stood here on two feet, `size` metres long each, with its toes `along`
    /// (`neighbours::show`: nobody saw it go, but it cannot have been standing there all the time).
    pub fn stood(&mut self, planet: &CurrentPlanet, near: Vec3, along: Vec3, size: f32, sun: Vec3) {
        let on = Patch::at(planet, near, along);
        let lip = -Vec2::new(sun.dot(on.across), sun.dot(on.along)).normalize_or_zero();
        let mut m = Mark::new(0.95);
        for side in [-1.0, 1.0] {
            let mid = Vec2::new(0.52 * size * side, 0.0);
            m.blob(&on, mid + lip * 0.07 * size, Vec2::new(0.40, 0.56) * size, 12, LIP);
            m.blob(&on, mid, Vec2::new(0.36, 0.52) * size, 12, HOLLOW);
        }
        self.marks.push_back(m);
        self.dirty = true;
    }
}

/// What we last saw of somebody's boots.
#[derive(Clone, Copy)]
pub struct Seen {
    gait: Gait,
    at: Vec3,
    /// Where the last stretch of trough ended, while he is on the shell.
    trough: Option<Vec3>,
    since: f32,
}

/// Every astronaut drawn, on every machine: press the ground, raise the dust. After
/// `milo::animate` and `bits::step`.
pub fn tread(
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    mut tracks: ResMut<Tracks>,
    mut bits: ResMut<Bits>,
    // (whoever walks past in a whiteout does not tread on this world)
    who: Query<(Entity, &Milo, &Transform), Without<crate::events::whiteout::parade::Passer>>,
    mut seen: Local<HashMap<Entity, Seen>>,
) {
    let Some(planet) = planet else { return };
    if planet.is_changed() {
        tracks.marks.clear();
        tracks.dirty = true;
        seen.clear();
    }
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let mut rng = rand::thread_rng();
    let under = planet.kind.def().gait;
    seen.retain(|e, _| who.contains(*e));
    // where the light is, for the lip of a print
    let sun = bits.sun.map_or(Vec3::Y, |s| s.toward);
    for (e, milo, root) in &who {
        let g = milo.gait;
        let at = root.translation;
        let was = seen.insert(e, Seen { gait: g, at, trough: None, since: 0.0 });
        let Some(was) = was else { continue };
        // (blinked away, or built this frame: nothing happened in between)
        if was.at.distance(at) > 3.0 {
            continue;
        }
        let up = at.normalize_or(Vec3::Y);
        let ground = planet.surface_point(up);
        let speed = g.vel.length();
        let way = g.vel.normalize_or(root.rotation * Vec3::NEG_Z);
        let right = way.cross(up);
        let feet = |x: f32, y: f32| ground + right * x + way * y;
        let mut press = |near: Vec3, turn: f32, deep: f32| {
            let along = Quat::from_axis_angle(up, turn) * way;
            let on = Patch::at(&planet, near, along);
            let lip = -Vec2::new(sun.dot(on.across), sun.dot(on.along)).normalize_or_zero();
            tracks.marks.push_back(Mark::boot(&on, lip, deep));
            tracks.dirty = true;
        };
        let now = seen.get_mut(&e).unwrap();

        // ---- boots
        let (pace, on_foot) = (speed / crate::config::PLAYER_RUN_SPEED, g.grounded && matches!(g.stance, Stance::Foot));
        let half = |g: &Gait| (g.phase * 2.0).floor();
        // (ice takes no print; and a stop on it throws up what the edges of his boots shave off)
        let ice = under.under(up).rub() < 0.5;
        if ice && on_foot && speed > 2.0 && (was.gait.vel - g.vel).dot(way) > 16.0 * dt {
            for side in [-1.0, 1.0] {
                let v = way * rng.gen_range(3.0..6.5) + right * side * rng.gen_range(0.2..2.6) + up * rng.gen_range(1.4..3.4);
                bits.puff(feet(0.18 * side, 0.2) + up * 0.05, up, v, rng.gen_range(0.16..0.30), rng.gen_range(0.30..0.55));
            }
        }
        if on_foot && was.gait.grounded && speed > 0.9 && half(&g) != half(&was.gait) {
            let side = if g.phase < 0.5 { -1.0 } else { 1.0 };
            let foot = feet(0.125 * side, 0.30 * pace.min(1.0));
            if !ice {
                press(foot, -0.10 * side, 0.9);
            }
            let n = if pace > 1.25 { 2 } else { usize::from(pace > 0.6) };
            for _ in 0..n {
                let out = right * rng.gen_range(-0.7..0.7) - way * rng.gen_range(0.4..1.1) + up * rng.gen_range(0.25..0.7);
                bits.puff(foot + up * 0.05 - way * 0.12, up, out * (0.7 + 0.5 * pace), rng.gen_range(0.085..0.13) * pace.clamp(0.8, 1.6), rng.gen_range(0.24..0.42));
            }
        }

        // ---- off the ground
        if was.gait.grounded && !g.grounded && g.vel_r > 2.0 {
            for i in 0..6 {
                let out = Quat::from_axis_angle(up, (i as f32 + rng.gen_range(-0.3..0.3)) / 6.0 * TAU) * right;
                bits.puff(ground + out * 0.22, up, out * rng.gen_range(1.4..2.4) + up * rng.gen_range(0.2..0.5), rng.gen_range(0.12..0.18), rng.gen_range(0.26..0.42));
            }
        }
        if g.air_jumps != was.gait.air_jumps {
            // the pack coughs: a ring of it, and two jets
            let pack = at - up * 0.55;
            bits.add(Bit::new(Shape::Ring { width: 0.16 }, pack, up, 1.15, 0.26, WHITE_HOT).to(Vec3::new(0.35, 0.80, 1.3)));
            for i in 0..5 {
                let v = right * rng.gen_range(-1.2..1.2) - way * rng.gen_range(0.0..1.4) - up * rng.gen_range(2.5..4.5);
                bits.puff(pack + right * 0.13 * if i % 2 == 0 { 1.0 } else { -1.0 }, up, v, rng.gen_range(0.13..0.20), rng.gen_range(0.28..0.45));
            }
        }

        // ---- and back to it
        if g.landings != was.gait.landings && g.impact > 1.5 {
            let hard = ((g.impact - 3.0) / 14.0).clamp(0.0, 1.4);
            for side in [-1.0, 1.0] {
                press(feet(0.15 * side, 0.05 * side), -0.22 * side, 1.0);
            }
            let n = 4 + (9.0 * hard) as usize;
            for i in 0..n {
                let out = Quat::from_axis_angle(up, (i as f32 + rng.gen_range(-0.3..0.3)) / n as f32 * TAU) * right;
                let v = out * (1.8 + 4.2 * hard) * rng.gen_range(0.75..1.15) + g.vel * 0.22 + up * rng.gen_range(0.2..0.7);
                bits.puff(ground + out * 0.25, up, v, rng.gen_range(0.13..0.19) * (1.0 + 0.8 * hard), rng.gen_range(0.30..0.5) * (1.0 + 0.4 * hard));
            }
            if hard > 0.85 {
                let c = bits.dust * 1.1;
                bits.ring(ground, up, 1.6 + 1.6 * hard, 0.30, 0.055, c);
                for _ in 0..5 {
                    let c = bits.dust * 0.8;
                    let v = (Quat::from_axis_angle(up, rng.gen_range(0.0..TAU)) * right) * rng.gen_range(2.0..4.0) + up * rng.gen_range(3.0..5.5);
                    bits.chip(ground, up, v, rng.gen_range(0.05..0.10), c);
                }
            }
        }

        // ---- on the shell: a trough behind him, and a wake off both sides of it
        if g.stance == Stance::Slide && g.grounded {
            let from = was.trough.unwrap_or(ground);
            now.trough = Some(from);
            if was.trough.is_none() {
                for _ in 0..8 {
                    let v = way * rng.gen_range(-2.0..1.0) + right * rng.gen_range(-2.8..2.8) + up * rng.gen_range(0.4..1.6);
                    bits.puff(ground + up * 0.1, up, v, rng.gen_range(0.16..0.26), rng.gen_range(0.30..0.5));
                }
            }
            let run = ground - from;
            if run.length() > 0.42 {
                let along = run.normalize_or(way);
                let (a, b) = (Patch::at(&planet, from, along), Patch::at(&planet, ground, along));
                let mut m = Mark::new(0.72);
                for (x0, x1, col) in [(-0.27, -0.20, LIP), (-0.20, 0.20, HOLLOW * 1.18), (0.20, 0.27, LIP)] {
                    let c = m.at.len() as u32;
                    m.at.extend([(a.on(x0, 0.0), col), (a.on(x1, 0.0), col), (b.on(x0, 0.0), col), (b.on(x1, 0.0), col)]);
                    m.idx.extend([c, c + 1, c + 2, c + 2, c + 1, c + 3]);
                }
                tracks.marks.push_back(m);
                tracks.dirty = true;
                now.trough = Some(ground);
                for side in [-1.0, 1.0] {
                    let v = right * side * rng.gen_range(1.6..3.0) + up * rng.gen_range(0.9..2.0) + g.vel * rng.gen_range(0.12..0.34);
                    bits.puff(feet(0.24 * side, -0.1) + up * 0.05, up, v, rng.gen_range(0.13..0.22) * pace.clamp(0.8, 1.5), rng.gen_range(0.30..0.5));
                }
            }
        }

        // ---- a rail: sparks, the whole way
        if g.stance == Stance::Grind {
            now.since = was.since + dt * 62.0;
            while now.since >= 1.0 {
                now.since -= 1.0;
                let v = -way * rng.gen_range(1.0..7.0) + right * rng.gen_range(-2.4..2.4) + up * rng.gen_range(0.5..4.2) + g.vel * 0.35;
                bits.add(Bit::new(Shape::Spark, at - up * 0.86 + way * rng.gen_range(-0.3..0.3), up, 0.075, rng.gen_range(0.16..0.40), WHITE_HOT).to(GOLD * 1.6).vel(v).drag(1.4).falls(15.0).filler());
            }
        }
    }
    let over = tracks.marks.len().saturating_sub(KEEP);
    tracks.marks.drain(..over);
}

/// Rebuild the mesh when there is a new mark in it (a few times a second, a few thousand
/// corners). What presses regolith darker only lights up the ground of the Dark Moon.
pub fn ink(
    planet: Option<Res<CurrentPlanet>>,
    mut tracks: ResMut<Tracks>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if !tracks.dirty {
        return;
    }
    tracks.dirty = false;
    let glows = planet.as_ref().is_some_and(|p| p.kind == PlanetKind::DarkMoon);
    if let Some(mat) = materials.get(&tracks.mat) {
        let want = if glows { AlphaMode::Add } else { AlphaMode::Multiply };
        if mat.alpha_mode != want {
            if let Some(mat) = materials.get_mut(&tracks.mat) {
                mat.alpha_mode = want;
            }
        }
    }
    let n = tracks.marks.len();
    let (mut pos, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for (i, m) in tracks.marks.iter().enumerate() {
        // by its place in the queue, so nothing has to be touched to age it
        let old = (n - i) as f32 / KEEP as f32;
        let fade = ((1.0 - old) / FADING).min(1.0);
        let base = pos.len() as u32;
        for (p, c) in &m.at {
            pos.push(p.to_array());
            col.push(if glows {
                // freshest brightest: he can see the last half minute of himself
                let k = m.deep * fade * (0.16 + 0.84 * (1.0 - old * 6.0).max(0.0).powi(2));
                let lit = if c.x > 1.0 { Vec3::new(0.02, 0.16, 0.15) } else { Vec3::new(0.06, 0.95, 0.80) };
                [lit.x, lit.y, lit.z, k]
            } else {
                [c.x, c.y, c.z, m.deep * fade]
            });
        }
        idx.extend(m.idx.iter().map(|i| base + i));
    }
    let nrm = vec![[0.0f32, 1.0, 0.0]; pos.len()];
    if let Some(mesh) = meshes.get_mut(&tracks.mesh) {
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
        mesh.insert_indices(Indices::U32(idx));
    }
}

/// Leaving the run: the next one starts on clean ground.
pub fn sweep(mut tracks: ResMut<Tracks>, mut meshes: ResMut<Assets<Mesh>>) {
    tracks.marks.clear();
    tracks.dirty = false;
    if let Some(mesh) = meshes.get_mut(&tracks.mesh) {
        *mesh = empty();
    }
}
