//! THE WAY BACK. When the garden is a green dot it goes on: past every world he came through, each with
//! everything he himself has knocked into its ring on all his runs (`Memory::rings`), to a small grey one
//! with half a ship on it and two chairs. Who made it is told on the way (`names`).
//!
//! Every world stands in the middle of its own layer, as it does on the chart and on the title, and one
//! after another gets the lens: behind it the stars, seen by an eye of their own that has turned as far
//! as the lens has. They are laid while there is nothing in the picture but stars that do not move, so
//! however long a slow machine takes over a world, nobody sees it stop.
//!
//! The receipt (`ui::receipt`) comes when he is back at the wreck, over that picture; or as soon as he
//! has asked for it twice. Presentation only: the run is over, and banked.

use super::evening::smooth;
use super::names::{self, Card};
use crate::config::*;
use crate::content::enemies::BossKind;
use crate::content::journey;
use crate::content::planets::PlanetKind;
use crate::enemies::EnemyAssets;
use crate::input::{Act, Acts};
use crate::met::Who;
use crate::meshkit::{at, MeshData};
use crate::planet::CurrentPlanet;
use crate::player::PlayerRig;
use crate::run::{RunResult, RunState};
use crate::save::MetaSave;
use crate::scenery::kit::{self as sk, Dice};
use crate::scenery::plan::{plan, What};
use crate::scenery::SceneryRoot;
use crate::sets::{OnSet, OwnLook};
use crate::sky::SkyMaterial;
use crate::ui::kit::{commas, Kit, Motion, Sticker, CREAM, GOLD};
use crate::AppState;
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::camera::CameraOutputMode;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::view::Hdr;
use std::f32::consts::{PI, TAU};

/// The way back: the road from its last world to its first, and then the wreck.
const WAY: [usize; 6] = [4, 3, 2, 1, 0, journey::CAMP];
/// Seconds of stars at the beginning (at least), to one world, and at the wreck.
const STARS: f32 = 5.4;
const EACH: f32 = 8.6;
const WRECK: f32 = 11.0;
/// The layer of the first of them; the others have the next ones (`sets` has the lower ones).
const LAYER: usize = 40;
const FOV: f32 = 0.70;
/// How many of them are really there in a ring; the dust says how many more.
const RIDERS: u32 = 460;

/// From how far one looks at the wreck in the end, m.
const LANDS: f32 = 19.0;

/// When the receipt may come.
pub const ALL: f32 = STARS + EACH * (WAY.len() - 1) as f32 + WRECK;

#[derive(Resource, Default)]
pub struct Credits {
    on: bool,
    /// Seconds: it stands at `STARS` until the last of them is laid.
    t: f32,
    /// Pictures of it so far.
    frames: u32,
    laid: usize,
    /// Which one the lens is with, and which way it looked there last.
    with: Option<(usize, Quat)>,
    /// Which way the stars are looked at.
    stars: Quat,
    sky: Option<SkyMaterial>,
    /// He would like to have his receipt: how long ago he said so first.
    asked: Option<f32>,
    /// The page has been handed over.
    done: bool,
    card: Option<usize>,
    /// Where the wreck lies on the last of them.
    ship: Vec3,
    /// And where the two chairs stand.
    chairs: Vec3,
}

impl Credits {
    /// Which end of the screen a page can have in front of the last picture (`Farewell::room`).
    pub fn room(&self) -> Option<JustifyContent> {
        self.on.then_some(JustifyContent::FlexEnd)
    }
}

/// Run condition: they are still going, and there is no receipt yet.
pub fn rolling(c: Option<Res<Credits>>) -> bool {
    c.is_some_and(|c| c.on && !c.done)
}

#[derive(Component)]
struct Struck;
#[derive(Component)]
struct World(usize);
#[derive(Component)]
struct Ring(f32);
#[derive(Component)]
struct Hand;
#[derive(Component)]
struct Eye;
#[derive(Component)]
struct StarEye;
#[derive(Component)]
struct Sun(usize);
#[derive(Component)]
struct Words;
#[derive(Component)]
struct Fades(f32, f32, Color);
#[derive(Component)]
struct Hint;
#[derive(Component)]
struct Lifts;

pub fn plugin(app: &mut App) {
    app.init_resource::<Credits>()
        .add_systems(OnEnter(AppState::Results), begin.after(crate::director::bank_results).before(crate::ui::menus::spawn_results))
        .add_systems(OnExit(AppState::Results), strike)
        .add_systems(Update, (count, lay, hold_sky, fly, turns, cards, fade, ends).chain().after(crate::ui::menus::results_input).run_if(in_state(AppState::Results)).run_if(|c: Res<Credits>| c.on));
}

fn begin(mut commands: Commands, run: Res<RunState>, mut c: ResMut<Credits>, mut rig: Query<&mut Camera, With<PlayerRig>>) {
    *c = Credits::default();
    if run.stage != journey::HOME || run.result != Some(RunResult::Victory) || crate::dev_flag("--nocredits") {
        return;
    }
    c.on = true;
    // (away from the Earth: it is not where he comes from any more)
    c.stars = Transform::default().looking_to(-crate::daynight::earth_dir(), Vec3::Y).rotation;
    // the stars over the Moon: that is where he is going
    commands.insert_resource(CurrentPlanet::from_kind(PlanetKind::Moon));
    commands.insert_resource(crate::techs::GrindLines::default());
    for mut cam in &mut rig {
        cam.is_active = false;
    }
    let lens = Projection::from(PerspectiveProjection { fov: FOV, near: 0.5, far: 4000.0, ..default() });
    commands.spawn((Struck, StarEye, Camera3d::default(), Camera { order: 0, output_mode: CameraOutputMode::Skip, ..default() }, Hdr, Msaa::Off, Tonemapping::None, lens.clone(), Transform::default()));
    // (whoever paints the sky wants a sun; it is under everything)
    commands.spawn((Struck, crate::daynight::SunDisc, Transform::from_translation(Vec3::NEG_Y * 1600.0), Visibility::Inherited));
    let def = PlanetKind::Moon.def();
    commands.spawn((
        Struck,
        Eye,
        Camera3d::default(),
        Camera { order: 1, clear_color: ClearColorConfig::None, ..default() },
        Hdr,
        Tonemapping::AcesFitted,
        crate::toon::camera_bundle(),
        AmbientLight { color: def.light.ambient_day_color, brightness: def.light.ambient_day, ..default() },
        OwnLook { fade: (2400.0, 3600.0), ..OwnLook::of(PlanetKind::Moon) },
        RenderLayers::layer(LAYER),
        lens,
        Transform::default(),
    ));
    // (the garden went out in the dark, `words`, and out of it come the stars)
    commands.spawn((Struck, Lifts, crate::film::InThePicture, Pickable::IGNORE, GlobalZIndex(1), Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(Color::BLACK)));
    commands.spawn((Struck, Words, GlobalZIndex(2), crate::film::InThePicture, Pickable::IGNORE, Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }));
}

fn strike(mut commands: Commands, mut c: ResMut<Credits>, up: Query<Entity, With<Struck>>, mut rig: Query<&mut Camera, With<PlayerRig>>) {
    if !c.on {
        return;
    }
    *c = Credits::default();
    for e in &up {
        commands.entity(e).despawn();
    }
    for mut cam in &mut rig {
        cam.is_active = true;
    }
}

fn count(time: Res<Time<Real>>, films: Option<Res<crate::film::Reel>>, mut c: ResMut<Credits>) {
    let dt = if films.is_some() { 1.0 / crate::film::FPS } else { time.delta_secs().min(0.1) };
    c.frames += 1;
    let waits = c.laid < WAY.len() && c.t + dt >= STARS - 0.1;
    if !waits {
        c.t += dt;
    }
    // (the picture behind the receipt is the wreck, however early he asked for it)
    if c.done && c.laid == WAY.len() {
        c.t = c.t.max(ALL - WRECK * 0.5);
    }
}

/// While one of them is laid, whoever paints the sky thinks we are over it.
fn hold_sky(mut c: ResMut<Credits>, mut skies: ResMut<Assets<SkyMaterial>>) {
    let c = c.bypass_change_detection();
    if c.frames <= 4 {
        c.sky = skies.iter().next().map(|(_, s)| s.clone());
    } else if c.t < STARS + 1.0 {
        if let Some(sky) = &c.sky {
            for (_, s) in skies.iter_mut() {
                *s = sky.clone();
            }
        }
    }
}

/// The colour somebody leaves in the dust.
fn tint(who: Who) -> Vec3 {
    let c = match who {
        Who::Enemy(k) => k.def().color,
        Who::Boss(_) => Color::srgb(1.0, 0.76, 0.24),
    }
    .to_linear();
    Vec3::new(c.red, c.green, c.blue)
}

/// Which way the ring lies (`orbit::Orbit::round`).
fn collar(world: &CurrentPlanet) -> Vec3 {
    let (face, brow) = world.terrain.relief.face;
    (brow * ORBIT_COLLAR.cos() + face * ORBIT_COLLAR.sin()).normalize_or(Vec3::Y)
}

/// One at a time, as on the chart (`worlds::raise`): whoever bakes the furniture asks which world it is.
#[allow(clippy::too_many_arguments)]
fn lay(
    mut commands: Commands,
    mut c: ResMut<Credits>,
    save: Res<MetaSave>,
    horde: Option<Res<EnemyAssets>>,
    tins: Res<crate::scenery::Tins>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    up: Query<(&World, Has<Children>)>,
) {
    // (four pictures for the sky to become the one it is going to be)
    if c.laid >= WAY.len() || c.frames < 5 {
        return;
    }
    let n = c.laid;
    if up.iter().any(|(w, furnished)| w.0 == n && furnished) {
        c.laid += 1;
        if c.laid == WAY.len() {
            commands.insert_resource(CurrentPlanet::from_kind(PlanetKind::Moon));
        }
        return;
    }
    if up.iter().any(|(w, _)| w.0 == n) {
        return;
    }
    let kind = journey::stop(WAY[n]).world;
    let world = CurrentPlanet::from_kind(kind);
    let (r, (face, brow)) = (world.radius, world.terrain.relief.face);
    commands.insert_resource(CurrentPlanet::from_kind(kind));
    commands.insert_resource(crate::techs::GrindLines::default());
    let spines = world.terrain.ridge_spines(r);
    let mut full = plan(kind, &world.terrain, r, &spines, 11);
    full.items.retain(|t| !matches!(t.what, What::Debris | What::GolfTee | What::GolfPin | What::SmallBones | What::LostHelmet | What::Litter) || kind == PlanetKind::Camp);
    full.trails.clear();
    if kind == PlanetKind::Camp {
        let at = |name: &str| full.landmarks.iter().find(|l| l.0 == name).map(|l| l.1);
        c.ship = at("capsule").unwrap_or(face);
        c.chairs = at("chair").unwrap_or(c.ship);
    }
    let def = kind.def();
    let set = commands.spawn((Struck, OnSet(LAYER + n), Transform::default(), Visibility::default())).id();
    commands.spawn((crate::ground::GroundRoot(kind), Transform::IDENTITY, Visibility::Inherited, ChildOf(set)));
    commands.spawn((World(n), SceneryRoot(full), Transform::IDENTITY, Visibility::Inherited, ChildOf(set)));
    commands.spawn((Sun(n), DirectionalLight { color: def.sun, illuminance: def.light.sun_lux * 1.1, shadows_enabled: false, ..default() }, RenderLayers::layer(LAYER + n), Transform::default(), ChildOf(set)));

    // ---- everybody he has put up there
    let axis = collar(&world);
    let (u, count) = (axis.any_orthonormal_vector(), save.home.ring(kind));
    let ring = commands.spawn((Ring(1.0), Transform::default(), Visibility::Inherited, ChildOf(set))).id();
    commands.entity(ring).insert(Axis(axis));
    if let (Some(horde), true) = (&horde, count > 0) {
        let mut d = Dice::new(WAY[n] as u32 * 977 + 5);
        let shown = count.min(RIDERS);
        let ones = save.home.rings.get(&kind).map(|r| r.iter().map(|(w, k)| (*w, *k)).collect::<Vec<_>>()).unwrap_or_default();
        let mut ones: Vec<(Who, u32)> = ones.into_iter().filter(|o| o.1 > 0).collect();
        ones.sort_by_key(|o| (std::cmp::Reverse(o.1), String::from(o.0)));
        // (what is as large as a man there is as large as a house on a marble)
        let fits = (r / PlanetKind::Moon.def().radius).sqrt().min(1.0);
        let mut dust = Vec3::ZERO;
        let mut moons = 0;
        for (who, k) in &ones {
            dust += tint(*who) * *k as f32 / count as f32;
            let mine = ((*k as f32 / count as f32 * shown as f32).round() as u32).max(1);
            for _ in 0..mine.min(RIDERS) {
                let a = d.range(0.0, TAU);
                let (mesh, mat, size, far, lift) = match who {
                    Who::Enemy(e) => {
                        let Some((mesh, mat)) = horde.coarse_meshes.get(e).or(horde.meshes.get(e)).zip(horde.mats.get(e)) else { continue };
                        (mesh, mat, e.def().scale * fits * d.range(1.5, 2.1), d.range(ORBIT_NEAR, ORBIT_FAR), d.range(-1.0, 1.0).powi(3) * 0.035)
                    }
                    Who::Boss(b) => {
                        let Some(mesh) = horde.boss_meshes.get(b) else { continue };
                        moons += 1;
                        (mesh, &horde.horde_mat, b.def().scale * fits * 1.3, ORBIT_FAR + 0.12 + 0.05 * (moons % 5) as f32, d.range(-0.05, 0.05))
                    }
                };
                let p = (Quat::from_axis_angle(axis, a) * u * far + axis * lift) * r;
                let q = Quat::from_axis_angle(d.dir(), d.range(0.0, TAU));
                commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), crate::horde::dead_tag(d.range(0.0, 16000.0) as u32), NotShadowCaster, Transform { translation: p, rotation: q, scale: Vec3::splat(size) }, ChildOf(ring)));
            }
        }
        let full = count as f32 / (count as f32 + 420.0);
        commands.spawn((
            Mesh3d(meshes.add(sheet(dust * 0.8 + Vec3::new(0.52, 0.48, 0.40), full * 0.75, WAY[n] as u32))),
            MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, alpha_mode: AlphaMode::Blend, double_sided: true, cull_mode: None, ..default() })),
            Transform::from_scale(Vec3::splat(r)).with_rotation(Quat::from_rotation_arc(Vec3::Y, axis)),
            NoFrustumCulling,
            NotShadowCaster,
            ChildOf(ring),
        ));
    }

    // ---- and somebody who stayed: he sleeps on Mars, and one of them waves
    let lies = |x: f32, y: f32| {
        let right = brow.cross(face);
        let up = (face + right * x + brow * y).normalize();
        let z = (face - up * face.dot(up)).normalize_or(brow);
        Transform::from_translation(world.surface_point(up)).with_rotation(Quat::from_mat3(&Mat3::from_cols(up.cross(z), up, z)))
    };
    if let (PlanetKind::Mars, Some(horde)) = (kind, &horde) {
        if let Some(mesh) = horde.boss_meshes.get(&BossKind::Anubot) {
            let size = BossKind::Anubot.def().scale * 2.7;
            let mut tf = lies(0.10, 0.34);
            // on his side, and he has taken his gavel with him
            tf.translation += tf.rotation * Vec3::Y * 0.34 * size;
            tf.rotation *= Quat::from_rotation_z(PI * 0.5) * Quat::from_rotation_y(-0.5);
            tf.scale = Vec3::splat(size);
            commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(horde.horde_mat.clone()), crate::horde::Act { fate: crate::horde::Fate::Stunned, ..default() }.tag(), tf, ChildOf(set)));
        }
    }
    if kind == PlanetKind::Pebble {
        let mut tf = lies(-0.22, 0.42);
        tf.scale = Vec3::splat(r * 0.24);
        commands.spawn((Hand, Mesh3d(meshes.add(crate::scenery::mesh(glove()))), MeshMaterial3d(tins.made.clone()), tf, ChildOf(set)));
    }
}

#[derive(Component)]
struct Axis(Vec3);

/// The dust they came up with: a flat sheet with a grain that is a different one on every world.
fn sheet(tone: Vec3, much: f32, seed: u32) -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};
    const ROWS: usize = 18;
    const SEGS: usize = 160;
    let mut d = Dice::new(seed * 31 + 3);
    let (mut pos, mut nrm, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for row in 0..=ROWS {
        let k = row as f32 / ROWS as f32;
        let (far, shade, turn) = (ORBIT_NEAR - 0.03 + (ORBIT_FAR - ORBIT_NEAR + 0.06) * k, d.range(0.35, 1.0), d.range(0.0, TAU));
        let edge = (k * 6.0).min((1.0 - k) * 6.0).min(1.0);
        for seg in 0..=SEGS {
            let a = seg as f32 / SEGS as f32 * TAU;
            pos.push([a.cos() * far, 0.0, -a.sin() * far]);
            nrm.push([0.0, 1.0, 0.0]);
            let wave = 0.62 + 0.22 * (a * 3.0 + turn).sin() + 0.16 * (a * 7.0 - turn * 2.0).sin();
            col.push([tone.x, tone.y, tone.z, much * shade * wave * edge]);
        }
    }
    let w = SEGS as u32 + 1;
    for row in 0..ROWS as u32 {
        for seg in 0..SEGS as u32 {
            let a = row * w + seg;
            idx.extend([a, a + w, a + 1, a + 1, a + w, a + w + 1]);
        }
    }
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    m.insert_indices(Indices::U32(idx));
    m
}

/// An open hand, a metre and a half of it: four fingers and a thumb in a white glove.
fn glove() -> MeshData {
    let (white, cuff) = (Color::srgb(0.95, 0.94, 0.90), Color::srgb(0.86, 0.72, 0.36));
    let mut m = MeshData::new();
    m.add_cylinder(0.24, 0.55, 16, at(Vec3::Y * 0.2), white);
    m.add_cylinder(0.31, 0.16, 16, at(Vec3::Y * 0.46), cuff);
    m.add_ball(Vec3::new(0.40, 0.42, 0.20), 20, 14, at(Vec3::Y * 0.92), white);
    let mut finger = |from: Vec3, lean: f32, long: f32, fat: f32| {
        let way = Vec3::new(lean.sin(), lean.cos(), 0.0);
        sk::strut(&mut m, from, from + way * long, fat, white);
        m.add_ball(Vec3::splat(fat * 1.06), 14, 10, at(from + way * long), white);
    };
    finger(Vec3::new(-0.27, 1.14, 0.0), -0.30, 0.42, 0.105);
    finger(Vec3::new(-0.09, 1.24, 0.0), -0.08, 0.52, 0.115);
    finger(Vec3::new(0.10, 1.24, 0.0), 0.10, 0.50, 0.115);
    finger(Vec3::new(0.28, 1.13, 0.0), 0.30, 0.40, 0.105);
    finger(Vec3::new(0.30, 0.84, 0.04), 1.05, 0.38, 0.12);
    m
}

/// Where in the picture a world is (x, y; the edges are at 1), and from how far it is seen.
struct Shot {
    eye: Vec3,
    turn: Quat,
}

fn framed(way: Vec3, up: Vec3, ndc: Vec2, aspect: f32) -> Quat {
    let h = (FOV * 0.5).tan();
    let ray = Vec3::new(ndc.x * h * aspect, ndc.y * h, -1.0).normalize();
    Transform::IDENTITY.looking_to(way, up).rotation * Quat::from_rotation_arc(ray, Vec3::NEG_Z)
}

/// The lens at the `n`th world, `u` of the way past it. They go by on the left and on the right in turn,
/// and the words stand on the other side.
fn past(n: usize, u: f32, world: &CurrentPlanet, (ship, chairs): (Vec3, Vec3), aspect: f32) -> Shot {
    let (face, brow) = world.terrain.relief.face;
    let (r, right) = (world.radius, brow.cross(face));
    let side = if n % 2 == 0 { -1.0 } else { 1.0 };
    if WAY[n] == journey::CAMP {
        // the last one does not go by. It comes, and one gets off: there is the ship, and there are
        // two chairs
        let k = 1.0 - (1.0 - (u / 0.86).min(1.0)).powi(3);
        // (between the two of them, and so that they stand next to each other)
        let ship = ship.slerp(chairs, 0.40);
        let foot = world.surface_point(ship);
        let side = brow * 0.45 + face * 0.25;
        let row = ship.cross(chairs).normalize_or(ship.any_orthonormal_vector());
        let back = row * if row.dot(side) < 0.0 { -1.0 } else { 1.0 };
        let far = ((60.0 * r).ln() * (1.0 - k) + LANDS.ln() * k).exp();
        let high = 1.05 + (0.33 - 1.05) * smooth(0.35, 1.0, k);
        let eye = foot + (ship * high.sin() + back * high.cos()) * far;
        let at = foot * smooth(12.0 * r, 1.5 * r, far) + ship * 1.5;
        return Shot { eye, turn: framed((at - eye).normalize(), ship, Vec2::new(0.0, 0.34 * smooth(0.6, 1.0, k)), aspect) };
    }
    // far off, then all at once here, and slowly by
    let v = u * 2.0 - 1.0;
    let along = 1.15 * v + if v < 0.0 { 24.0 * v.powi(5) } else { 5.5 * v.powi(5) };
    let eye = (face * 3.7 + brow * 0.75 - right * side * along) * r;
    // it stays on its side of the picture until it leaves it
    let out = smooth(0.70, 1.0, u);
    let ndc = Vec2::new(side * (0.46 + 1.75 * out), -0.02 - 0.10 * v);
    Shot { eye, turn: framed(-eye.normalize(), brow, ndc, aspect) }
}

/// Which world the lens is with, and how far past it.
fn leg(t: f32) -> Option<(usize, f32)> {
    let t = t - STARS;
    if t < 0.0 {
        return None;
    }
    let n = ((t / EACH) as usize).min(WAY.len() - 1);
    let secs = if n + 1 == WAY.len() { WRECK } else { EACH };
    Some((n, (t - n as f32 * EACH) / secs))
}

#[allow(clippy::type_complexity)]
fn fly(
    mut c: ResMut<Credits>,
    mut eye: Query<(&Camera, &mut Transform, &mut RenderLayers, &mut OwnLook, &mut AmbientLight), (With<Eye>, Without<StarEye>, Without<Sun>)>,
    mut stars: Query<&mut Transform, (Or<(With<StarEye>, With<PlayerRig>)>, Without<Eye>, Without<Sun>)>,
    mut suns: Query<(&Sun, &mut Transform), (Without<Eye>, Without<StarEye>)>,
) {
    let c = c.bypass_change_detection();
    let Ok((cam, mut tf, mut layers, mut look, mut fill)) = eye.single_mut() else { return };
    // (as long as there are only stars it waits where the first of them will be a dot)
    if let Some((n, u)) = leg(c.t.max(STARS)) {
        let kind = journey::stop(WAY[n]).world;
        let world = CurrentPlanet::from_kind(kind);
        let aspect = cam.logical_viewport_size().map_or(16.0 / 9.0, |s| s.x / s.y.max(1.0));
        let s = past(n, u, &world, (c.ship, c.chairs), aspect);
        let fresh = c.with.is_none_or(|w| w.0 != n);
        if fresh {
            *layers = RenderLayers::layer(LAYER + n);
            let def = kind.def();
            *look = OwnLook { fade: (2400.0, 3600.0), px: TOON_INK_PX * 1.2, ..OwnLook::of(kind) };
            (fill.color, fill.brightness) = (def.light.ambient_day_color, def.light.ambient_day * 0.8);
            // the light stands where it suits the world best, half way past
            let mid = past(n, 0.5, &world, (c.ship, c.chairs), aspect);
            let sun = mid.turn * Vec3::new(if n % 2 == 0 { 0.62 } else { -0.62 }, 0.56, 0.55).normalize();
            for (s, mut t) in &mut suns {
                if s.0 == n {
                    *t = Transform::default().looking_to(-sun, sun.any_orthonormal_vector());
                }
            }
            look.rim = Some((sun, TOON_RIM_STRENGTH, def.sun));
        } else if let Some((_, was)) = c.with {
            // (the stars turn as far as the lens does)
            c.stars = (c.stars * was.inverse() * s.turn).normalize();
        }
        c.with = Some((n, s.turn));
        *tf = Transform::from_translation(s.eye).with_rotation(s.turn);
    }
    for mut t in &mut stars {
        // (from far out, with the world everybody thinks we are on behind it)
        *t = Transform::from_translation(c.stars * Vec3::NEG_Z * 1200.0).with_rotation(c.stars);
    }
}

/// The rings go round, and the hand waves.
fn turns(c: Res<Credits>, mut rings: Query<(&Ring, &Axis, &mut Transform)>, mut hands: Query<&mut Transform, (With<Hand>, Without<Ring>)>, mut last: Local<f32>) {
    for (r, a, mut tf) in &mut rings {
        tf.rotation = Quat::from_axis_angle(a.0, c.t * ORBIT_TURN * r.0);
    }
    // (it is a big hand, and it is in no hurry)
    let lean = 0.34 * (c.t * TAU * 0.75).sin();
    for mut tf in &mut hands {
        tf.rotate_local_z(lean - *last);
    }
    if !hands.is_empty() {
        *last = lean;
    }
}

/// The card that belongs to a second of it: which, and from when to when.
fn card(t: f32) -> Option<(usize, Card, f32, f32)> {
    if t < STARS {
        return Some((0, names::DIRECTOR, 1.0, STARS + 0.6));
    }
    let (n, _) = leg(t)?;
    let from = STARS + n as f32 * EACH;
    if n + 1 == WAY.len() {
        return Some((n + 1, names::LAST, from + WRECK - 6.2, from + WRECK - 0.6));
    }
    Some((n + 1, names::CARDS[n], from + 1.7, from + EACH - 1.5))
}

fn cards(mut commands: Commands, mut c: ResMut<Credits>, kit: Res<Kit>, save: Res<MetaSave>, page: Query<(Entity, Option<&Children>), With<Words>>) {
    let now = card(c.t).filter(|_| !c.done);
    let which = now.as_ref().map(|n| n.0);
    if c.card == which {
        return;
    }
    c.card = which;
    let Ok((page, kids)) = page.single() else { return };
    // (the director's card is still on its way out when the first world is a dot)
    for k in kids.into_iter().flatten() {
        commands.entity(*k).try_despawn();
    }
    let Some((n, card, from, to)) = now else { return };
    let last = n == WAY.len();
    let (left, justify) = match n {
        0 => (Val::Percent(0.0), JustifyContent::Center),
        n if n == WAY.len() => (Val::Percent(0.0), JustifyContent::Center),
        // the worlds go by on the left, right, left..
        n if n % 2 == 1 => (Val::Percent(50.0), JustifyContent::Center),
        _ => (Val::Percent(0.0), JustifyContent::Center),
    };
    let wide = if n == 0 || last { 100.0 } else { 50.0 };
    crate::ui::kit::onto(&mut commands, page, |p| {
        p.spawn(Node {
            position_type: PositionType::Absolute,
            left,
            width: Val::Percent(wide),
            padding: UiRect::horizontal(Val::Px(18.0)),
            top: if last { Val::Percent(56.0) } else { Val::Percent(0.0) },
            height: if last { Val::Percent(40.0) } else { Val::Percent(100.0) },
            align_items: AlignItems::Center,
            justify_content: justify,
            ..default()
        })
        .with_children(|p| {
            p.spawn((crate::ui::FitToScreen::Panel, Node { align_items: AlignItems::Center, flex_shrink: 0.0, ..crate::ui::kit::column(26.0) })).with_children(|p| {
                for (i, (what, who)) in card.iter().enumerate() {
                    let (a, b) = (from + i as f32 * 0.75, to + i as f32 * 0.12);
                    p.spawn(Node { align_items: AlignItems::Center, ..crate::ui::kit::column(2.0) }).with_children(|p| {
                        p.spawn((Fades(a, b, CREAM), Sticker::small(*what, 26.0, CREAM.with_alpha(0.0))));
                        if who.is_empty() {
                            // somebody has to sign here
                            p.spawn((Fades(a + 0.5, b, CREAM), Node { width: Val::Px(420.0), height: Val::Px(3.0), margin: UiRect::top(Val::Px(62.0)), ..default() }, BackgroundColor(CREAM.with_alpha(0.0))));
                        } else {
                            p.spawn((Fades(a + 0.35, b, GOLD), Sticker::new(*who, if last { 58.0 } else { 40.0 }, GOLD.with_alpha(0.0))));
                        }
                    });
                }
            });
        });
        // which one it is, and how many of them he has put up there
        if (1..WAY.len()).contains(&n) {
            let kind = journey::stop(WAY[n - 1]).world;
            let up = save.home.ring(kind);
            let words = match up {
                0 => kind.def().name.to_string(),
                1 => format!("{}: one of them is still up there", kind.def().name),
                _ => format!("{}: {} of them are still up there", kind.def().name, commas(up as i64)),
            };
            p.spawn(Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), padding: UiRect::horizontal(Val::Px(40.0)), bottom: Val::Px(30.0), justify_content: if n % 2 == 1 { JustifyContent::FlexStart } else { JustifyContent::FlexEnd }, ..default() })
                .with_children(|p| {
                    p.spawn((Fades(from + 1.0, to, CREAM), Sticker::small(words, 21.0, CREAM.with_alpha(0.0))));
                });
        }
    });
    let _ = &kit;
}

fn fade(c: Res<Credits>, mut words: Query<(&Fades, Option<&mut Sticker>, Option<&mut BackgroundColor>)>, mut dark: Query<&mut BackgroundColor, (With<Lifts>, Without<Fades>)>) {
    for mut b in &mut dark {
        b.set_if_neq(BackgroundColor(Color::BLACK.with_alpha(1.0 - smooth(0.3, 2.6, c.t))));
    }
    for (f, sticker, back) in &mut words {
        let k = smooth(f.0, f.0 + 0.6, c.t) * (1.0 - smooth(f.1 - 0.6, f.1, c.t));
        // (in steps: every one of them cuts the letters anew)
        let color = f.2.with_alpha((k * 24.0).round() / 24.0);
        if let Some(mut s) = sticker {
            // (its ink goes with it, or there is a shadow of it before it comes and after it has gone)
            Sticker::paint(&mut s, color);
            let ink = crate::ui::kit::INK.with_alpha(color.alpha());
            if s.ink != ink {
                s.ink = ink;
            }
        } else if let Some(mut b) = back {
            b.set_if_neq(BackgroundColor(color));
        }
    }
}

/// He has seen it: the receipt.
fn ends(mut commands: Commands, mut c: ResMut<Credits>, acts: Res<Acts>, kit: Res<Kit>, hint: Query<Entity, With<Hint>>, time: Res<Time<Real>>) {
    if c.done {
        return;
    }
    let pressed = [Act::Big, Act::Jump, Act::Use, Act::Back].into_iter().any(|a| acts.just(a));
    let mut over = c.t >= ALL;
    match &mut c.asked {
        Some(ago) => {
            *ago += time.delta_secs().min(0.1);
            over |= pressed && *ago > 0.25;
            if *ago > 4.0 {
                c.asked = None;
                for e in &hint {
                    commands.entity(e).try_despawn();
                }
            }
        }
        None if pressed => {
            c.asked = Some(0.0);
            commands
                .spawn((Hint, Struck, Node { position_type: PositionType::Absolute, right: Val::Px(26.0), top: Val::Px(22.0), align_items: AlignItems::Center, ..crate::ui::kit::row(10.0) }, Motion::from(Vec2::new(0.0, -80.0), 0.0)))
                .with_children(|p| {
                    kit.key(p, Act::Big, 24.0);
                    p.spawn(Sticker::small("again for the receipt", 21.0, CREAM));
                });
        }
        None => {}
    }
    if over {
        c.done = true;
        for e in &hint {
            commands.entity(e).try_despawn();
        }
        commands.run_system_cached(crate::ui::menus::spawn_results);
    }
}

pub fn self_check() -> Result<(), String> {
    names::self_check()?;
    // whichever way it is flown, it never goes into a world, nor through its ring
    for n in 0..WAY.len() {
        let world = CurrentPlanet::from_kind(journey::stop(WAY[n]).world);
        for i in 0..=60 {
            let s = past(n, i as f32 / 60.0, &world, (Vec3::Y, Quat::from_rotation_x(0.4) * Vec3::Y), 1.78);
            let near = s.eye.length() / world.radius;
            if near < if WAY[n] == journey::CAMP { 1.05 } else { ORBIT_FAR + 0.4 } || !s.turn.is_finite() {
                return Err(format!("the credits fly into {:?} ({near:.1} of its radius)", world.kind));
            }
        }
        let far = past(n, 0.0, &world, (Vec3::Y, Vec3::X), 1.78).eye.length() / world.radius;
        if far < 20.0 {
            return Err(format!("{:?} is there at once instead of coming nearer ({far:.0} of its radius)", world.kind));
        }
    }
    Ok(())
}
