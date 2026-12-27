//! All that is seen of the ice: the sky lying on it (the uniform the ground is painted with), the
//! lines cut into it, the holes and the plates that go under, the fountain they come up in, the snow
//! his edges throw, the smoke over the hut and the score.
//!
//! Presentation, on every machine with a picture. It reads the ice (`cut::Rink`) and never writes it.

use super::cut::{Hole, Rink, HUSH, LASTS, OPEN, SKINS, UNDER};
use super::{lay, stuff};
use crate::bits::{Bit, Bits, Shape};
use crate::bosses::{resurfacer, Boss, Fight};
use crate::content::enemies::BossKind;
use crate::content::planets::PlanetKind;
use crate::events::{aurora, black_ice, Event, EventKind};
use crate::ground::{GroundMaterial, Laid};
use crate::meshkit::MeshData;
use crate::milo::{Milo, Stance};
use crate::planet::{CurrentPlanet, StageScoped};
use crate::player::{CamRig, LocalPlayer, Player, PlayerId, PlayerRig};
use crate::run::RunState;
use crate::scenery::plan::What;
use crate::scenery::SceneryRoot;
use crate::sky::{shown, Heaven, NorthernLights};
use crate::sphere::{self, tangent_frame};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, MeshTag, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;
use rand::Rng;
use std::collections::HashMap;
use std::sync::LazyLock;
use std::f32::consts::TAU;

/// How fast the nebula goes round in a second (the sky's own number), and how fast the curtains fold.
const DRIFTS: f32 = 0.0011;
const FOLDS: f32 = 0.013;

/// `ground.wgsl`'s `Ice`, field for field.
#[derive(Clone, Copy, Default, Debug, ShaderType)]
pub struct OnTheIce {
    pub heaven: Heaven,
    pub low: Vec4,
    pub high: Vec4,
    pub night: Vec4,
    pub mids: [Vec4; 2],
    pub ways: [Vec4; 2],
    pub eye: Vec4,
    pub gaze: Vec4,
}

impl OnTheIce {
    pub fn of(kind: PlanetKind) -> Self {
        if kind != PlanetKind::Brrrr9 {
            return default();
        }
        let p = kind.paint();
        let mut heaven = Heaven::of(kind);
        (heaven.stars.z, heaven.stars.w) = (DRIFTS, FOLDS);
        let r = lay::rinks();
        Self {
            heaven,
            low: shown(p.air_low, 1.0),
            high: shown(p.air_day, 1.0),
            night: shown(p.air_night, 0.0),
            mids: [r[0].mid.extend(0.0), r[1].mid.extend(0.0)],
            ways: [r[0].along.extend(0.0), r[1].along.extend(0.0)],
            eye: Vec4::Y,
            gaze: Vec4::new(0.0, 1.0, 0.0, 14.0),
        }
    }
}

/// What everybody who has a say in how the ice looks says (the events, the one who polishes it).
#[derive(Resource, Clone, PartialEq, Debug)]
pub struct IceLook {
    /// 1: nobody has ever set foot on it.
    pub perfect: f32,
    /// 1: black, and clear as glass.
    pub black: f32,
    /// How much of the floodlights is on.
    pub lamps: f32,
    /// What is looking up: where, how far open, and how long it is (m); and at whom.
    pub eye: (Vec3, f32, f32),
    pub gaze: Vec3,
    /// How much northern light there is, how far it has come down, and its blush.
    pub aurora: Vec3,
    /// What the scoreboard says instead of the score.
    pub board: Option<String>,
}

impl Default for IceLook {
    fn default() -> Self {
        Self { perfect: 0.0, black: 0.0, lamps: 1.0, eye: (Vec3::Y, 0.0, 14.0), gaze: Vec3::Y, aurora: Vec3::new(0.92, 0.0, 0.0), board: None }
    }
}

impl IceLook {
    /// The air of the place, with the floodlights as they are.
    pub fn air(&self) -> crate::events::Air {
        let k = 1.0 - self.lamps;
        if k < 0.002 {
            return default();
        }
        crate::events::Air { sun: 1.0 - 0.80 * k, light: 1.0 - 0.50 * k, tint: Vec3::new(0.42, 0.58, 1.0), share: 0.35 * k, veil: Vec3::new(0.014, 0.034, 0.075).extend(0.66 * k), shut: 0.4 * k }
    }
}

/// Whoever has a say in how the ice looks has it here, once a frame.
fn say_so(time: Res<Time>, event: Res<Event>, planet: Option<Res<CurrentPlanet>>, me: Query<&Player, With<LocalPlayer>>, rink: Res<Rink>, them: Query<(&Boss, &Fight)>, mut look: ResMut<IceLook>, mut eye: Local<Option<Vec3>>) {
    let Some(planet) = planet.filter(|p| p.kind == PlanetKind::Brrrr9) else { return };
    // (whose ice it is has a say in the lamps and in the board, for as long as it is there)
    let its = them.iter().find(|(b, _)| b.kind == BossKind::TheResurfacer).map(|(_, f)| f);
    let lamps = its.map_or(1.0, resurfacer::lamps);
    let dt = time.delta_secs();
    let mut now = IceLook {
        perfect: look.perfect + (f32::from(rink.perfect) - look.perfect) * (1.0 - (-0.9 * dt).exp()),
        lamps: look.lamps + (lamps - look.lamps).clamp(-9.0 * dt, 2.5 * dt),
        board: its.and_then(resurfacer::board),
        ..default()
    };
    now.aurora.x *= 0.45 + 0.55 * now.lamps;
    if let Some(on) = event.on(EventKind::AuroraCurtain) {
        let k = aurora::down(on);
        now.aurora = Vec3::new(0.92 + 0.30 * k, 0.85 * k, 0.0);
    }
    match event.on(EventKind::BlackIce) {
        Some(on) => {
            let k = black_ice::black(on);
            let near = me.iter().next().map_or(on.at, |p| p.dir);
            let (at, open, long) = black_ice::eye(on, *eye, near, time.delta_secs(), planet.radius);
            *eye = Some(at);
            now.black = k;
            now.eye = (at, open, long);
            // (it does not swivel: it jumps, and that takes it a fifth of a second)
            let to = black_ice::look(on).map_or(near, |l| l.0);
            let was = if look.black > 0.0 { look.gaze } else { to };
            now.gaze = was.lerp(to, 1.0 - (-16.0 * time.delta_secs()).exp()).normalize_or(to);
            now.aurora.x = 0.92 * (1.0 - 0.94 * k);
        }
        None => *eye = None,
    }
    if *look != now {
        *look = now;
    }
}

/// The sky, and the ice that shows it, as they are now.
#[allow(clippy::too_many_arguments)]
fn lay_the_sky_on_it(
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    look: Res<IceLook>,
    frame: Option<Res<crate::picture::Easel>>,
    laid: Res<Laid>,
    mut lights: ResMut<NorthernLights>,
    mut paint: ResMut<Assets<GroundMaterial>>,
    mut told: Local<Option<(Handle<GroundMaterial>, [i32; 20])>>,
) {
    let here = planet.is_some_and(|p| p.kind == PlanetKind::Brrrr9);
    let want = if here { Vec4::new(look.aurora.x, time.elapsed_secs() * FOLDS, look.aurora.y, look.aurora.z) } else { Vec4::ZERO };
    if lights.0 != want {
        lights.0 = want;
    }
    if !here {
        return;
    }
    let Some(handle) = laid.paint(PlanetKind::Brrrr9) else { return };
    // (a machine that is short of breath gets the broad strokes)
    let good = if frame.is_some_and(|f| f.share < 0.8) { 0.5 } else { 1.0 };
    let (eye, open, long) = look.eye;
    let vals = [look.perfect, look.black, look.lamps, eye.x, eye.y, eye.z, open, long, look.gaze.x, look.gaze.y, look.gaze.z, look.aurora.x, look.aurora.y, look.aurora.z, good];
    let mut now = [0i32; 20];
    for (n, v) in now.iter_mut().zip(vals) {
        *n = (v * 256.0).round() as i32;
    }
    if told.as_ref().is_some_and(|(h, t)| *h == handle.clone() && *t == now) {
        return;
    }
    let Some(m) = paint.get_mut(handle) else { return };
    let ice = &mut m.extension.ground.ice;
    ice.low.w = good;
    ice.high.w = look.lamps;
    ice.night.w = look.perfect;
    ice.mids[0].w = look.black;
    ice.eye = eye.extend(open);
    ice.gaze = look.gaze.extend(long);
    ice.heaven.aurora = Vec4::new(look.aurora.x, 0.0, look.aurora.y, look.aurora.z);
    *told = Some((handle.clone(), now));
}

// ---------------------------------------------------------------- the lines, the holes, the plates

/// What an edge has shaved off, for a while: from, to, how wide (m), when.
type Scrape = (Vec3, Vec3, f32, f32);

#[derive(Resource, Default)]
pub struct IceWork {
    lines: Handle<Mesh>,
    plates: Handle<Mesh>,
    scrapes: Vec<Scrape>,
    drawn: bool,
}

#[derive(Default)]
pub struct Ink {
    pos: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Ink {
    pub fn at(&mut self, p: Vec3, c: Vec3, a: f32) -> u32 {
        self.pos.push(p.to_array());
        self.col.push([c.x, c.y, c.z, a]);
        self.pos.len() as u32 - 1
    }
    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend([a, b, c]);
    }
    /// A stroke through `pts`, each with half its width and how strong it is there.
    fn stroke(&mut self, pts: &[(Vec3, f32, f32)], col: Vec3) {
        let mut last = None;
        for (i, (p, w, a)) in pts.iter().enumerate() {
            let along = pts[(i + 1).min(pts.len() - 1)].0 - pts[i.saturating_sub(1)].0;
            let side = along.cross(p.normalize_or(Vec3::Y)).normalize_or_zero();
            let two = (self.at(*p - side * *w, col, *a), self.at(*p + side * *w, col, *a));
            if let Some((c, d)) = last {
                self.tri(c, d, two.0);
                self.tri(two.0, d, two.1);
            }
            last = Some(two);
        }
    }
    pub fn into(self, mesh: &mut Mesh) {
        let n = self.pos.len();
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; n]);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col);
        mesh.insert_indices(Indices::U32(self.idx));
    }
}

pub fn empty() -> Mesh {
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    // (one splinter of it, down in the core: what has nothing in it is not drawn in the dark either)
    let mut ink = Ink::default();
    let o = [Vec3::ZERO, Vec3::X * 0.01, Vec3::Z * 0.01].map(|p| ink.at(p, Vec3::ONE, 1.0));
    ink.tri(o[0], o[1], o[2]);
    ink.into(&mut m);
    m
}

pub fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let work = IceWork { lines: meshes.add(empty()), plates: meshes.add(empty()), ..default() };
    let of = |blend: bool| StandardMaterial {
        unlit: true,
        cull_mode: None,
        alpha_mode: if blend { AlphaMode::Blend } else { AlphaMode::Opaque },
        depth_bias: if blend { 9.0 } else { 0.0 },
        ..default()
    };
    for (mesh, blend) in [(&work.lines, true), (&work.plates, false)] {
        commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(materials.add(of(blend))), Transform::IDENTITY, NoFrustumCulling, NotShadowCaster, NotShadowReceiver));
    }
    commands.insert_resource(work);
}

/// A polygon in triangles, whichever way round it goes and however it bends.
pub fn ears(p: &[Vec2]) -> Vec<[usize; 3]> {
    let turn = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
    let area: f32 = p.iter().zip(p.iter().cycle().skip(1)).map(|(a, b)| a.perp_dot(*b)).sum();
    let mut left: Vec<usize> = if area < 0.0 { (0..p.len()).rev().collect() } else { (0..p.len()).collect() };
    let mut out = Vec::with_capacity(p.len());
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (p[left[(i + n - 1) % n]], p[left[i]], p[left[(i + 1) % n]]);
            turn(a, b, c) > 1e-6
                && !left.iter().any(|&k| {
                    let q = p[k];
                    q != a && q != b && q != c && turn(a, b, q) >= 0.0 && turn(b, c, q) >= 0.0 && turn(c, a, q) >= 0.0
                })
        });
        // (a line that crosses itself has no ears left at some point: take what comes)
        let i = ear.unwrap_or(0);
        out.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        left.remove(i);
    }
    if left.len() == 3 {
        out.push([left[0], left[1], left[2]]);
    }
    out
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What it is painted with. Written down as it is to be SEEN, and mixed once (`toon::scene_color`):
/// a white that is only called white comes out of this world's grade as a wet grey.
struct Inks {
    cut: Vec3,
    glow: Vec3,
    frost: Vec3,
    water: Vec3,
    water_lit: Vec3,
    wall: Vec3,
    chip: Vec3,
    spray: Vec3,
}

static INKS: LazyLock<Inks> = LazyLock::new(|| {
    let look = super::look();
    let mix = |r: f32, g: f32, b: f32| crate::toon::scene_color(Color::srgb(r, g, b), &look).to_vec3();
    let (cut, frost) = (mix(0.93, 0.98, 1.0), mix(0.80, 0.90, 0.95));
    Inks {
        cut,
        glow: cut * 1.6,
        frost,
        water: mix(0.012, 0.055, 0.125),
        water_lit: mix(0.20, 0.62, 0.74),
        wall: mix(0.42, 0.82, 0.90),
        chip: mix(0.62, 0.92, 0.98),
        spray: mix(0.95, 0.98, 1.0),
    }
});

fn dice(seed: usize) -> f32 {
    ((seed as f32 * 12.9898).sin() * 43758.547).fract().abs()
}

#[allow(clippy::too_many_arguments)]
fn draw(
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    rink: Res<Rink>,
    look: Res<IceLook>,
    mut work: ResMut<IceWork>,
    mut meshes: ResMut<Assets<Mesh>>,
    men: Query<&Transform, With<Milo>>,
    cam: Query<&GlobalTransform, With<PlayerRig>>,
    them: Query<(&Boss, &Fight)>,
) {
    let planet = planet.filter(|p| p.kind == PlanetKind::Brrrr9);
    let wall = them.iter().find(|(b, _)| b.kind == BossKind::TheResurfacer).and_then(|(_, f)| Some((*f, resurfacer::wall(f)?)));
    let now = time.elapsed_secs();
    work.scrapes.retain(|s| now - s.3 < LASTS && now >= s.3);
    let any = planet.is_some() && !(wall.is_none() && rink.holes.is_empty() && work.scrapes.is_empty() && rink.tracks.values().all(|t| t.pts.is_empty()));
    if !any && !work.drawn {
        return;
    }
    work.drawn = any;
    let (mut lines, mut plates) = (Ink::default(), Ink::default());
    if let (Some(planet), true) = (planet, any) {
        let lens = cam.single().map_or(Vec3::Y * 90.0, |c| c.translation());
        let on = |d: Vec3, up: f32| planet.surface_point(d) + d * up;
        // (a line that is thinner than a dot of the screen is no line)
        let wide = |p: Vec3, w: f32| w.max(p.distance(lens) * 0.0016);
        for (a, b, w, born) in &work.scrapes {
            let k = (1.0 - (now - born) / LASTS).clamp(0.0, 1.0);
            lines.stroke(&[(on(*a, 0.012), *w, 0.30 * k), (on(*b, 0.012), *w, 0.30 * k)], INKS.frost);
        }
        for (e, t) in &rink.tracks {
            // up to the very boots of whoever is drawing it
            let boots = men.get(*e).ok().map(|tf| tf.translation.normalize_or(Vec3::Y));
            let mut run: Vec<(Vec3, f32)> = Vec::new();
            let mut flush = |run: &mut Vec<(Vec3, f32)>| {
                if run.len() > 1 {
                    // two blades, a hand apart, and what they have crushed between them
                    let mid: Vec<Vec3> = run.iter().map(|(d, _)| on(*d, 0.016)).collect();
                    let side = |i: usize| {
                        let along = mid[(i + 1).min(mid.len() - 1)] - mid[i.saturating_sub(1)];
                        along.cross(mid[i]).normalize_or_zero()
                    };
                    let fresh = |k: f32| 0.30 + 0.70 * k.powf(0.7);
                    let dust: Vec<_> = run.iter().zip(&mid).map(|((_, k), p)| (*p, 0.19, 0.20 * fresh(*k) * (k * 8.0).min(1.0))).collect();
                    lines.stroke(&dust, INKS.frost);
                    for s in [-1.0f32, 1.0] {
                        let blade: Vec<_> = run.iter().enumerate().map(|(i, (_, k))| (mid[i] + side(i) * 0.105 * s, wide(mid[i], 0.026), fresh(*k) * (k * 8.0).min(1.0))).collect();
                        lines.stroke(&blade, INKS.cut);
                    }
                }
                run.clear();
            };
            for p in &t.pts {
                if !p.joined {
                    flush(&mut run);
                }
                run.push((p.at, (1.0 - (rink.now - p.when) / LASTS).clamp(0.0, 1.0)));
            }
            if let (Some(b), Some(last)) = (boots, run.last()) {
                if last.0.dot(b) > 0.9998 && t.cutting() {
                    run.push((b, 1.0));
                }
            }
            flush(&mut run);
        }
        if let Some((f, r)) = &wall {
            snow_wall(&mut plates, &planet, f, *r, now);
        }
        for (n, h) in rink.holes.iter().enumerate() {
            hole(&mut lines, &mut plates, &planet, h, n, now, &wide, look.black);
        }
    }
    if let Some(m) = meshes.get_mut(&work.lines) {
        lines.into(m);
    }
    if let Some(m) = meshes.get_mut(&work.plates) {
        plates.into(m);
    }
}

/// What was in its tank, on its way round the world: a breaker of it, white on top and blue
/// underneath, with one place in it where it lies down and lets you over.
fn snow_wall(plates: &mut Ink, planet: &CurrentPlanet, f: &Fight, r: f32, now: f32) {
    let radius = planet.radius;
    let ang = r / radius;
    if ang > std::f32::consts::PI - 0.35 {
        return;
    }
    let from = f.mark;
    let ahead = (f.aim - from * f.aim.dot(from)).normalize_or(tangent_frame(from).0);
    let right = ahead.cross(from);
    let round = TAU * ang.sin() * radius;
    let n = ((round / 1.15) as usize).clamp(24, 230);
    // (it starts at the lip of the tank, and at the far end there is nothing left of it)
    let high = resurfacer::WALL.2 * smooth(2.0, 7.0, r) * (1.0 - smooth(radius * 2.2, radius * 2.7, r));
    // seen from the side: how far in front of its middle, how high, and what colour
    let shape: [(f32, f32, Vec3); 7] = [
        (-2.6, -0.05, INKS.frost * 0.72),
        (-1.2, 0.42, INKS.frost * 0.95),
        (-0.2, 0.92, INKS.frost * 1.12),
        (0.55, 1.0, INKS.spray),
        (0.95, 0.80, INKS.frost * 0.92),
        (0.60, 0.42, INKS.wall * 0.95),
        (0.75, -0.05, INKS.wall * 0.62),
    ];
    let half = resurfacer::RAMP.0 * 0.5;
    let mut last: Option<[u32; 7]> = None;
    for i in 0..=n {
        let k = i % n;
        let a = (k as f32 / n as f32 - 0.5) * TAU;
        let out = ahead * a.cos() + right * a.sin();
        let off = (a.sin() * ang.sin() * radius).abs() + if a.cos() < 0.0 { 1.0e3 } else { 0.0 };
        // 1: this is where one goes over
        let ramp = 1.0 - smooth(half * 0.85, half * 1.25, off);
        let wild = 0.80 + 0.32 * dice(k) + 0.10 * (now * 7.0 + k as f32 * 1.9).sin();
        let mut row = [0u32; 7];
        for (j, (s, h, c)) in shape.iter().enumerate() {
            // (the ramp comes a long way out in front of it, and is packed smooth)
            let (s, h) = ((*s + ramp * [0.0, 0.0, -0.1, 0.0, 1.0, 2.2, 3.6][j]) * (1.0 - ramp) + ramp * [-2.6, -1.2, -0.3, 0.3, 1.4, 2.6, 3.9][j], *h * wild * (1.0 - ramp) + ramp * [-0.05, 0.40, 0.78, 0.80, 0.52, 0.24, -0.03][j]);
            let t = ang + (s + 0.25 * (1.0 - ramp) * (dice(k * 7 + 3) - 0.5)) / radius;
            let d = from * t.cos() + out * t.sin();
            let col = c.lerp(INKS.spray * Vec3::new(1.0, 0.72, 0.36), 0.55 * ramp);
            row[j] = plates.at(planet.surface_point(d) + d * (h * high), col, 1.0);
        }
        if let Some(p) = last {
            for j in 0..6 {
                plates.tri(p[j], row[j], p[j + 1]);
                plates.tri(p[j + 1], row[j], row[j + 1]);
            }
        }
        last = Some(row);
    }
}

/// No edge of what covers a hole is longer than this (m).
const SHEET: f32 = 1.8;

/// One of them, from the last cut to the new ice.
#[allow(clippy::too_many_arguments)]
fn hole(lines: &mut Ink, plates: &mut Ink, planet: &CurrentPlanet, h: &Hole, n: usize, now: f32, wide: &impl Fn(Vec3, f32) -> f32, black: f32) {
    let (t, b) = tangent_frame(h.mid);
    let on = |q: Vec2, up: f32| {
        let d = (h.mid + (t * q.x + b * q.y) / planet.radius).normalize();
        planet.surface_point(d) + d * up
    };
    let len = h.flat.len();
    let rim: Vec<Vec3> = h.flat.iter().map(|q| on(*q, 0.024)).collect();
    let closed = |f: &dyn Fn(usize) -> (f32, f32)| -> Vec<(Vec3, f32, f32)> { (0..=len).map(|i| (rim[i % len], f(i).0, f(i).1)).collect() };
    let age = h.age;
    if age < HUSH + 0.25 {
        // the light runs round it, both ways from where he closed it, and then it stands and waits
        let lit = age / 0.30;
        let calm = 1.0 - smooth(HUSH, HUSH + 0.25, age);
        let beat = 0.82 + 0.18 * (age * 9.0).sin();
        let k = |i: usize| {
            let far = (i as f32 / len as f32).min(1.0 - i as f32 / len as f32) * 2.0;
            smooth(far - 0.12, far + 0.10, lit) * calm
        };
        lines.stroke(&closed(&|i| (0.42, 0.20 * k(i) * beat)), INKS.glow * 0.6);
        lines.stroke(&closed(&|i| (wide(rim[i % len], 0.060 + 0.05 * k(i)), 0.25 + 0.75 * k(i))), INKS.glow);
        // and cracks run in from it
        let run = smooth(0.26, HUSH, age);
        if run > 0.0 {
            for i in (0..len).step_by(3) {
                let (from, stop) = (h.flat[i], 0.25 + 0.6 * dice(i + n));
                let mut pts = vec![(rim[i], wide(rim[i], 0.035), 0.9 * calm)];
                for s in 1..5 {
                    let u = s as f32 / 4.0;
                    if u > run * 1.05 {
                        break;
                    }
                    let q = from * (1.0 - stop * u) + from.perp() * 0.16 * (dice(i * 7 + s) - 0.5);
                    pts.push((on(q, 0.024), wide(rim[i], 0.030) * (1.0 - 0.7 * u), 0.9 * calm));
                }
                lines.stroke(&pts, INKS.cut);
            }
        }
    }
    if age < HUSH {
        return;
    }
    // ---- water, with the thickness of the ice round it
    let gone = age - HUSH;
    let shut = smooth(HUSH + OPEN - 0.9, HUSH + OPEN + SKINS, age);
    let there = smooth(0.0, 0.16, gone) * (1.0 - smooth(0.55, 1.0, shut));
    let col = INKS.water.lerp(INKS.frost * 0.55, shut * 0.8);
    // (the world bulges: a sheet from rim to rim would lie under the ice it is a hole in)
    let mut left: Vec<[Vec2; 3]> = ears(&h.flat).iter().map(|t| t.map(|i| h.flat[i])).collect();
    while let Some([a, b, c]) = left.pop() {
        let (ab, bc, ca) = (a.distance_squared(b), b.distance_squared(c), c.distance_squared(a));
        let long = ab.max(bc).max(ca);
        if long > SHEET * SHEET {
            let (a, b, c) = if long == ab { (a, b, c) } else if long == bc { (b, c, a) } else { (c, a, b) };
            let m = (a + b) * 0.5;
            left.extend([[a, m, c], [m, b, c]]);
            continue;
        }
        let o = [a, b, c].map(|q| lines.at(on(q, 0.022), col, 0.97 * there));
        lines.tri(o[0], o[1], o[2]);
    }
    // the cut face of it, seen on the side away from the lens and guessed at on the other
    let inner: Vec<Vec3> = h.flat.iter().enumerate().map(|(i, q)| on(*q * (1.0 - (0.20 + 0.16 * dice(i * 3 + n)) / q.length().max(0.5)), 0.026)).collect();
    let lit = INKS.wall * (1.0 - 0.5 * black);
    for i in 0..len {
        let j = (i + 1) % len;
        let o = [lines.at(rim[i], lit * 1.5, there), lines.at(rim[j], lit * 1.5, there), lines.at(inner[i], lit * 0.55, there), lines.at(inner[j], lit * 0.55, there)];
        lines.tri(o[0], o[1], o[2]);
        lines.tri(o[2], o[1], o[3]);
    }
    // it has not calmed down yet
    for k in 0..3 {
        let u = (gone * 0.55 + k as f32 / 3.0).fract();
        let a = 0.42 * (1.0 - u) * smooth(0.0, 0.2, u) * there * (1.0 - smooth(2.0, 7.0, gone) * 0.75);
        let pts: Vec<_> = (0..=len)
            .map(|i| {
                let q = h.flat[i % len] * (0.12 + 0.76 * u) * (1.0 + 0.05 * (i as f32 * 1.7 + now * 5.0).sin());
                (on(q, 0.028), 0.05 + 0.05 * dice(i % len), a * (0.4 + 0.6 * dice(i % len * 5 + k)))
            })
            .collect();
        lines.stroke(&pts, INKS.water_lit * 1.6);
    }
    // a white lip where the frost has got to
    lines.stroke(&closed(&|i| (wide(rim[i % len], 0.07 + 0.05 * dice(i % len + 3)), 0.9 * (1.0 - smooth(0.8, 1.0, shut)))), INKS.frost * 1.15);
    // ---- the plates: they tip, and they go
    if gone < 1.3 {
        let many = (len / 5).clamp(4, 8);
        for k in 0..many {
            let (from, to) = (k * len / many, (k + 1) * len / many);
            let mid = h.flat[(from + to) / 2] * 0.06 * dice(k + n);
            let mut poly: Vec<Vec2> = (from..=to).map(|i| h.flat[i % len] * 0.985).collect();
            poly.push(mid);
            let c = poly.iter().sum::<Vec2>() / poly.len() as f32;
            let late = 0.16 * dice(k * 3 + n);
            let u = (gone - late).max(0.0);
            let tilt = 1.25 * smooth(0.0, 0.75, u) * (0.75 + 0.5 * dice(k * 11 + n));
            let sinks = 0.30 * u + 3.2 * u * u;
            let up = on(c, 0.0).normalize();
            let axis = {
                let out = t * c.x + b * c.y;
                up.cross(out - up * out.dot(up)).normalize_or(t)
            };
            // (its inner tip goes under, its outer edge comes up)
            let q = Quat::from_axis_angle(axis, -tilt) * Quat::from_axis_angle(up, (dice(k + 5) - 0.5) * 0.5 * u);
            let mid3 = on(c, 0.0);
            let place = |p: Vec2, d: f32| mid3 + q * (on(p, -d) - mid3) - up * (sinks - 0.10);
            let shade = INKS.frost * (0.62 + 0.30 * dice(k * 17 + n));
            let top: Vec<u32> = poly.iter().map(|p| plates.at(place(*p, 0.0), shade, 1.0)).collect();
            for [x, y, z] in ears(&poly) {
                plates.tri(top[x], top[y], top[z]);
            }
            for i in 0..poly.len() {
                let j = (i + 1) % poly.len();
                let o = [plates.at(place(poly[i], 0.0), INKS.wall * 1.3, 1.0), plates.at(place(poly[j], 0.0), INKS.wall * 1.3, 1.0), plates.at(place(poly[i], 0.30), INKS.wall * 0.5, 1.0), plates.at(place(poly[j], 0.30), INKS.wall * 0.5, 1.0)];
                plates.tri(o[0], o[1], o[2]);
                plates.tri(o[2], o[1], o[3]);
            }
        }
    }
}

// ---------------------------------------------------------------- what flies

/// Somebody on his way down.
#[derive(Component)]
struct Sinks {
    age: f32,
    from: Transform,
}


/// They look at the water, and then they are in it. (`orbit::launch` keeps them for a second and
/// sends them up on the other side.)
fn under(mut commands: Commands, time: Res<Time>, mut gone: MessageReader<crate::orbit::Gone>, rink: Res<Rink>, mut bits: ResMut<Bits>, mut q: Query<(Entity, &mut Sinks, &mut Transform)>) {
    for g in gone.read() {
        if rink.way_out(g.pos).is_none() {
            continue;
        }
        let up = g.pos.normalize_or(Vec3::Y);
        let turn = g.pos.x * 31.0 + g.pos.z * 17.0;
        let (t, b) = tangent_frame(up);
        let tf = Transform::from_translation(g.pos).with_rotation(sphere::frame_quat(up, t * turn.cos() + b * turn.sin())).with_scale(Vec3::splat(g.scale));
        commands.spawn((Sinks { age: 0.0, from: tf }, Mesh3d(g.mesh.clone()), MeshMaterial3d(g.mat.clone()), crate::horde::killed(MeshTag(g.tag.0)), tf, NotShadowCaster, StageScoped));
        if bits.len() < 1500 {
            for _ in 0..3 {
                let v = up * rand::thread_rng().gen_range(3.0..6.0) + (t * rand::thread_rng().gen_range(-1.6..1.6) + b * rand::thread_rng().gen_range(-1.6..1.6));
                bits.chip(g.pos, up, v, 0.09, INKS.chip);
            }
        }
    }
    let dt = time.delta_secs();
    for (e, mut s, mut tf) in &mut q {
        s.age += dt;
        let u = s.age;
        if u > 0.95 {
            commands.entity(e).try_despawn();
            continue;
        }
        let up = s.from.translation.normalize_or(Vec3::Y);
        *tf = s.from;
        tf.translation -= up * (0.7 * u + 2.6 * u * u);
        tf.rotation = s.from.rotation * Quat::from_rotation_z((u * 9.0).sin() * 0.22) * Quat::from_rotation_x(0.35 * u);
    }
}

/// Where it breaks, and where they come up.
fn fountains(time: Res<Time>, planet: Option<Res<CurrentPlanet>>, rink: Res<Rink>, mut bits: ResMut<Bits>, mut owed: Local<f32>) {
    let Some(planet) = planet else { return };
    let dt = time.delta_secs();
    let mut rng = rand::thread_rng();
    for h in &rink.holes {
        let was = h.age - dt;
        if was < HUSH && h.age >= HUSH {
            for (i, d) in h.ring.iter().enumerate().step_by(2) {
                let (p, inward) = (planet.surface_point(*d), (h.mid - *d * h.mid.dot(*d)).normalize_or_zero());
                bits.puff(p + *d * 0.1, *d, *d * rng.gen_range(1.4..3.4) - inward * rng.gen_range(0.2..1.6), rng.gen_range(0.22..0.40), rng.gen_range(0.4..0.7));
                if i % 4 == 0 {
                    bits.chip(p + *d * 0.1, *d, *d * rng.gen_range(3.0..6.5) + inward * rng.gen_range(-1.0..2.0), rng.gen_range(0.10..0.20), INKS.chip);
                }
            }
        }
        // ---- the fountain. As much of one as went in.
        let t = h.age - HUSH - UNDER;
        let long = 2.4;
        if h.through == 0 || !(-0.25..long).contains(&t) {
            continue;
        }
        let much = (0.55 + 0.14 * (h.through as f32).sqrt()).min(1.15);
        let up = h.exit;
        let foot = planet.surface_point(up);
        let k = smooth(-0.05, 0.22, t) * (1.0 - smooth(long * 0.55, long, t));
        // a column of light and water with a head on it, high enough to stand over the horizon
        bits.shaft(foot, 58.0 * much * smooth(-0.05, 0.45, t), 9.0 * much, Vec3::new(0.35, 0.95, 1.05), 0.34 * k);
        bits.shaft(foot, 46.0 * much * smooth(-0.05, 0.40, t), 3.6 * much, Vec3::new(1.2, 1.7, 1.8), 0.55 * k);
        *owed = (*owed + dt * 74.0 * k * much).min(12.0);
        let (x, y) = tangent_frame(up);
        while *owed >= 1.0 {
            *owed -= 1.0;
            let a = rng.gen_range(0.0..TAU);
            let out = x * a.cos() + y * a.sin();
            let v = up * rng.gen_range(20.0..40.0) * much + out * rng.gen_range(0.6..6.0);
            let size = rng.gen_range(1.6..3.6) * much;
            bits.add(Bit::new(Shape::Puff, foot + out * 0.8, up, size, rng.gen_range(1.3..2.3), INKS.spray).to(INKS.chip).vel(v).drag(0.35).falls(13.0).spin(a, 0.6));
            if rng.gen_bool(0.35) {
                bits.add(Bit::new(Shape::Chip, foot + up, up, rng.gen_range(0.55..1.2), 2.2, INKS.chip * 1.2).to(INKS.chip).vel(v * 0.9 + out * 3.0).drag(0.2).falls(15.0).spin(a, 9.0));
            }
        }
    }
}

/// How somebody was going, a frame ago.
#[derive(Clone, Copy)]
struct Was {
    vel: Vec3,
    at: Vec3,
    owed: f32,
}

/// What his edges shave off: a feather of it off the outside of a curve, and a fan as high as
/// himself when he puts both of them across.
fn spray(
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    rink: Res<Rink>,
    mut work: ResMut<IceWork>,
    mut bits: ResMut<Bits>,
    who: Query<(Entity, &Milo, &Transform), Without<crate::events::whiteout::parade::Passer>>,
    mut last: Local<HashMap<Entity, Was>>,
) {
    let Some(planet) = planet.filter(|p| p.kind == PlanetKind::Brrrr9) else {
        last.clear();
        return;
    };
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    last.retain(|e, _| who.contains(*e));
    let mut rng = rand::thread_rng();
    for (e, milo, tf) in &who {
        let g = milo.gait;
        let up = tf.translation.normalize_or(Vec3::Y);
        let ground = planet.surface_point(up);
        let was = last.insert(e, Was { vel: g.vel, at: ground, owed: 0.0 });
        let Some(was) = was.filter(|w| w.at.distance(ground) < 3.0) else { continue };
        if !g.grounded || lay::snow(up) > 0.0 || g.stance == Stance::Down || rink.water(up) {
            continue;
        }
        let speed = g.vel.length();
        let way = was.vel.normalize_or(tf.rotation * Vec3::NEG_Z);
        let right = way.cross(up);
        let pull = (g.vel - was.vel) / dt.max(1.0 / 240.0);
        let (brakes, turns) = (-pull.dot(way), pull.dot(right));
        let mut owed = was.owed;
        if g.stance == Stance::Foot && brakes > 15.0 && was.vel.length() > 2.2 {
            // ---- the hockey stop
            let k = (was.vel.length() / 12.0).min(1.3);
            owed += dt * 150.0 * k;
            while owed >= 1.0 {
                owed -= 1.0;
                let side = rng.gen_range(-1.0f32..1.0);
                let fan = way * (1.0 - 0.45 * side * side) + right * side * 0.85;
                let v = fan * rng.gen_range(4.0..9.5) * k + up * rng.gen_range(1.6..5.8) * k;
                let from = ground + way * 0.18 + right * side * 0.30 + up * 0.06;
                bits.add(Bit::new(Shape::Puff, from, up, rng.gen_range(0.13..0.34) * k.max(0.6), rng.gen_range(0.35..0.75), INKS.spray).to(INKS.frost * 0.9).vel(v).drag(1.8).falls(11.0).spin(side * 3.0, 0.0).filler());
                if rng.gen_bool(0.22) {
                    bits.add(Bit::new(Shape::Spark, from, up, 0.05, rng.gen_range(0.2..0.45), INKS.cut * 1.2).to(INKS.chip).vel(v * 1.15).drag(1.0).falls(12.0).filler());
                }
            }
            work.scrapes.push((was.at.normalize(), up, 0.34, time.elapsed_secs()));
        } else if g.stance == Stance::Foot && turns.abs() > 9.0 && speed > 4.5 {
            // ---- a curve: off the outside edge, low, behind him
            let out = -turns.signum();
            let k = (turns.abs() / 36.0).min(1.0) * (speed / 12.0).min(1.3);
            owed += dt * 58.0 * k;
            while owed >= 1.0 {
                owed -= 1.0;
                let v = right * out * rng.gen_range(1.2..4.6) * (0.5 + k) + up * rng.gen_range(0.7..2.6) * (0.4 + k) + g.vel * rng.gen_range(0.05..0.35);
                let from = ground + right * out * 0.20 + up * 0.04 - way * rng.gen_range(0.0..0.3);
                bits.add(Bit::new(Shape::Puff, from, up, rng.gen_range(0.08..0.20) * (0.7 + 0.6 * k), rng.gen_range(0.28..0.55), INKS.spray).to(INKS.frost * 0.9).vel(v).drag(1.8).falls(9.0).spin(rng.gen_range(0.0..TAU), 0.0).filler());
            }
        } else {
            owed = 0.0;
        }
        if let Some(l) = last.get_mut(&e) {
            l.owed = owed.min(20.0);
        }
    }
    let over = work.scrapes.len().saturating_sub(240);
    work.scrapes.drain(..over);
}

// ---------------------------------------------------------------- the hut and the board

#[derive(Component)]
struct Score(String);

/// Somebody has the stove on; and the board keeps the score.
#[allow(clippy::too_many_arguments)]
fn the_rink_goes_on(
    mut commands: Commands,
    time: Res<Time>,
    run: Res<RunState>,
    look: Res<IceLook>,
    planet: Option<Res<CurrentPlanet>>,
    roots: Query<&SceneryRoot, With<StageScoped>>,
    cam: Query<&GlobalTransform, With<PlayerRig>>,
    mut boards: Query<(&mut Score, &mut Mesh3d, &Transform, &mut Visibility)>,
    down: Res<crate::scenery::Down>,
    mut bits: ResMut<Bits>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut owed: Local<f32>,
) {
    let Some(planet) = planet.filter(|p| p.kind == PlanetKind::Brrrr9) else { return };
    let Some(root) = roots.iter().next() else { return };
    let stand = |i: &crate::scenery::plan::Item| Transform::from_translation(planet.surface_point(i.dir)).with_rotation(sphere::frame_quat(i.dir, -i.facing));
    let eye = cam.single().map_or(Vec3::ZERO, |c| c.translation());
    *owed += time.delta_secs() * 5.0;
    if *owed >= 1.0 {
        *owed = owed.fract();
        let mut rng = rand::thread_rng();
        for i in root.0.items.iter().filter(|i| i.what == What::Brrrr(stuff::Thing::Hut)) {
            let at = stand(i).transform_point(Vec3::new(0.72, 4.05, -0.5));
            if at.distance(eye) < 80.0 {
                let up = i.dir;
                let lean = i.facing * 0.35;
                bits.smoke(at, up, up * rng.gen_range(1.7..2.4) + lean, rng.gen_range(0.34..0.58), rng.gen_range(1.8..2.8), Vec3::splat(0.80), INKS.frost * 0.42);
            }
        }
    }
    let says = look.board.clone().unwrap_or_else(|| run.kills.min(99_999).to_string());
    if boards.is_empty() {
        let lit = materials.add(StandardMaterial { base_color: Color::linear_rgb(2.6, 1.15, 0.85), unlit: true, fog_enabled: false, ..default() });
        for i in root.0.items.iter().filter(|i| i.what == What::Brrrr(stuff::Thing::Board)) {
            commands.spawn((Score(says.clone()), Mesh3d(meshes.add(figures(&says))), MeshMaterial3d(lit.clone()), stand(i), NotShadowCaster, NotShadowReceiver, StageScoped));
        }
        return;
    }
    for (mut s, mut mesh, tf, mut shown) in &mut boards {
        // (nobody reads a lamp from behind, nor where the board has got out of the way of the lens)
        let seen = (eye - tf.translation).dot(tf.rotation * Vec3::Z) > 0.4 && !down.0.iter().any(|d| d.dot(tf.translation.normalize_or(Vec3::Y)) > 0.99999);
        shown.set_if_neq(if seen { Visibility::Inherited } else { Visibility::Hidden });
        if s.0 != says {
            s.0 = says.clone();
            mesh.0 = meshes.add(figures(&says));
        }
    }
}

fn figures(says: &str) -> Mesh {
    let mut m = MeshData::new();
    // (as big as there is room for)
    let cell = (3.6 / (says.chars().count().max(2) as f32 * 6.0 - 1.0)).min(0.30);
    stuff::say(&mut m, says, Vec2::new(1.95, stuff::FACE.0 - 0.45), cell, 0.20, Color::WHITE);
    m.build()
}

// ---------------------------------------------------------------- the lens

/// How far off the middle of the picture a hole is left alone (radians).
const BESIDE: f32 = 0.55;

/// Whoever closed a ring gets to see what came of it: the lens looks up a little and round a little,
/// as long as his own hand does not want to look at something else.
fn glance(
    time: Res<Time>,
    acts: Res<crate::input::Acts>,
    rink: Res<Rink>,
    mut rig: ResMut<CamRig>,
    me: Query<(&Player, &PlayerId), With<LocalPlayer>>,
) {
    let dt = time.delta_secs();
    let mut want = 0.0;
    if let Ok((p, id)) = me.single() {
        for h in rink.holes.iter().filter(|h| h.who == Some(id.0)) {
            let t = h.age - HUSH;
            // first of all it goes: that has to be in the picture, off to one side of it, so that whoever
            // is still pushing forward goes past it and not into it
            let breaks = t < 0.55;
            if !breaks && (h.through == 0 || t > UNDER + 2.6) {
                continue;
            }
            let at = if breaks { h.mid } else { h.exit };
            let to = (at - p.dir * at.dot(p.dir)).normalize_or_zero();
            let mut off = p.dir.dot(rig.forward.cross(to)).atan2(rig.forward.dot(to));
            if breaks {
                off -= off.clamp(-BESIDE, BESIDE);
            } else {
                want = 1.0;
            }
            if off.abs() < 2.4 && acts.look.length() < 0.002 {
                let turn = off * (1.0 - (-3.0 * dt).exp());
                rig.forward = Quat::from_axis_angle(p.dir, turn.clamp(-1.7 * dt, 1.7 * dt)) * rig.forward;
            }
        }
    }
    let k = if want > rig.glance { 3.0 } else { 1.8 };
    rig.glance += (want - rig.glance) * (1.0 - (-k * dt).exp());
}

/// Whatever the ice looked like, the next world does not.
fn forget(mut look: ResMut<IceLook>, mut work: ResMut<IceWork>, mut rig: ResMut<CamRig>) {
    *look = default();
    work.scrapes.clear();
    rig.glance = 0.0;
}

pub struct RinkShow;

impl Plugin for RinkShow {
    fn build(&self, app: &mut App) {
        app.init_resource::<IceLook>()
            .add_systems(Startup, setup)
            .add_systems(Update, (say_so.after(crate::bosses::follow_fights), lay_the_sky_on_it).chain().before(crate::sky::drive_sky))
            .add_systems(
                Update,
                (
                    (spray.after(crate::milo::animate), under, fountains, the_rink_goes_on).after(crate::bits::step).before(crate::bits::paint),
                    glance.before(crate::player::camera_rig),
                )
                    .run_if(in_state(crate::AppState::InRun)),
            )
            .add_systems(Update, draw.after(super::cut::skate).after(crate::player::player_physics))
            .add_systems(OnExit(crate::AppState::InRun), forget);
    }
}

pub fn self_check() -> Result<(), String> {
    // an L has six corners and four ears
    let l = [Vec2::ZERO, Vec2::new(2.0, 0.0), Vec2::new(2.0, 1.0), Vec2::new(1.0, 1.0), Vec2::new(1.0, 2.0), Vec2::new(0.0, 2.0)];
    let area = |t: &[Vec2]| ears(t).iter().map(|[a, b, c]| (t[*b] - t[*a]).perp_dot(t[*c] - t[*a]) * 0.5).sum::<f32>();
    let back: Vec<Vec2> = l.iter().rev().copied().collect();
    if ears(&l).len() != 4 || (area(&l) - 3.0).abs() > 1e-4 || (area(&back) - 3.0).abs() > 1e-4 {
        return Err("a hole with a corner in it is not cut out right".into());
    }
    Ok(())
}
