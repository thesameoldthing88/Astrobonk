//! THE TITLE, as a place: the Moon itself, turning slowly under the sky, and on top of its head
//! Milo, beside what is left of his ship, with his feet over the edge, looking up at home.
//!
//! It is the game's own Moon (`ground`, `scenery`), its own sky and its own astronaut, so it
//! gets better whenever they do. Only the two of them are out of scale: this is the picture on
//! the front of the book.
//!
//! How it is lit, by whom and from where, is laid out **as seen**: [`Frame`] says where on a
//! 1280 by 720 picture the moon, the Earth and the sun belong, and two cameras are worked out
//! from that every frame.
//! - The **sky eye** stays under the stars. It has no say in how the picture is developed: it
//!   leaves its light on the plate.
//! - The **moon eye** goes slowly round the moon (and its sun goes with it), so that the moon is
//!   seen to turn while the sky stands still. It draws onto the same plate, and develops it.
//!
//! It is put up when the menus are entered and stays up behind all of them (`Shown`); a run or
//! its results take it down. What is written over it is `ui/title.rs`.
//!
//! Presentation only: not registered in `headless.rs`.

use crate::config;
use crate::content::planets::PlanetKind;
use crate::input::Acts;
use crate::meshkit::{at, tone, MeshData};
use crate::milo::{Face, MiloPart, Puppet};
use crate::planet::CurrentPlanet;
use crate::player::PlayerRig;
use crate::scenery::plan::{plan, What};
use crate::scenery::SceneryRoot;
use crate::sets::{OnSet, OwnLook, TITLE};
use crate::AppState;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::CameraOutputMode;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder};
use bevy::post_process::bloom::{Bloom, BloomPrefilter};
use bevy::prelude::*;
use bevy::render::view::Hdr;
use std::f32::consts::{PI, TAU};

pub struct TitlePlugin;

impl Plugin for TitlePlugin {
    fn build(&self, app: &mut App) {
        // (the gallery hangs its sheets where this would stand)
        if crate::dev_flag("--gallery") {
            return;
        }
        app.init_resource::<Restless>()
            .add_systems(OnEnter(AppState::MainMenu), raise)
            // (straight from the results: those pages want the sky too)
            .add_systems(OnEnter(AppState::PlanetSelect), raise)
            .add_systems(OnEnter(AppState::Tomes), raise)
            .add_systems(OnEnter(AppState::InRun), strike)
            .add_systems(OnEnter(AppState::Results), strike)
            .add_systems(Update, (restless, (show, turn, dress, mind).chain()).run_if(any_with_component::<Diorama>))
            // the rig has just been stood on its feet, like every other
            .add_systems(PostUpdate, sit.before(TransformSystems::Propagate).run_if(any_with_component::<Sitter>));
    }
}

/// Who the moon is.
const MOON: PlanetKind = PlanetKind::Moon;
/// Top to bottom.
const FOV: f32 = 42.0;
/// How far off the middle of the moon is.
const FAR: f32 = 212.0;
/// It goes this far round to either side, in degrees, and takes this long over there and back.
const SWING: (f32, f32) = (30.0, 150.0);
/// How far from the middle of its face he sits, up over the top.
const PERCH: f32 = 77.0;
/// How much bigger than life he is, and his ship.
const HIM: f32 = 20.5;
const SHIP: f32 = 9.6;

/// Where things are in the picture: directions in the camera's own frame, from places on a
/// 1280 x 720 one. (A wider window sees more sky; a narrower one, less.)
struct Frame {
    moon: Vec3,
    earth: Vec3,
    sun: Vec3,
}

/// The way to a place on the picture.
fn toward(x: f32, y: f32) -> Vec3 {
    let k = 360.0 / (FOV.to_radians() * 0.5).tan();
    Vec3::new((x - 640.0) / k, (360.0 - y) / k, -1.0)
}

impl Frame {
    fn now(lean: Vec2) -> Self {
        // (the nearer it is, the more it moves when you do)
        let earth = toward(1096.0 - lean.x * 5.0, 164.0 - lean.y * 3.5);
        Self {
            moon: toward(742.0 - lean.x * 17.0, 566.0 - lean.y * 9.0) * FAR,
            earth: earth.normalize(),
            sun: Vec3::new(-0.77, 0.54, 0.29).normalize(),
        }
    }
}

/// The two of them, the moon, its lights and both cameras are under one of these.
#[derive(Component)]
pub struct Diorama {
    /// Seconds it has been turning (it stands still while nobody can see it).
    age: f32,
    lean: Vec2,
    /// The top of its head, and which way his face is, along the ground.
    perch: Vec3,
    /// What turns the camera's frame into the moon's, before it has moved.
    square: Quat,
}

#[derive(Component)]
struct SkyEye;
#[derive(Component)]
pub struct MoonEye;
#[derive(Component)]
struct Daylight;
#[derive(Component)]
struct Homelight;
/// Everything that is not the sky.
#[derive(Component)]
struct Ground;

/// Which parts of it a screen has behind it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shown {
    All,
    /// The stars and the Earth.
    Sky,
    Nothing,
}

impl Shown {
    fn behind(state: &AppState) -> Self {
        match state {
            AppState::PlanetSelect | AppState::Tomes => Shown::Sky,
            AppState::CharSelect => Shown::Nothing,
            _ => Shown::All,
        }
    }
}

/// A turn that takes `a` to `b`, with `up_a` as near `up_b` as that leaves room for.
fn square_to(a: Vec3, up_a: Vec3, b: Vec3, up_b: Vec3) -> Quat {
    let basis = |v: Vec3, up: Vec3| {
        let v = v.normalize();
        let u = (up - v * up.dot(v)).normalize_or(v.any_orthonormal_vector());
        Mat3::from_cols(v, u, v.cross(u))
    };
    Quat::from_mat3(&(basis(b, up_b) * basis(a, up_a).transpose()))
}

pub fn raise(
    mut commands: Commands,
    up: Query<(), With<Diorama>>,
    (selected, save): (Res<crate::ui::menus::Selected>, Res<crate::save::MetaSave>),
    tins: Res<crate::scenery::Tins>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // (once he has been Home it is the garden: `garden::after`)
    if !up.is_empty() || crate::garden::after::here(&save) {
        return;
    }
    let world = CurrentPlanet::from_kind(MOON);
    let def = MOON.def();
    // whatever the last run left laid out is another world's
    commands.insert_resource(world);
    commands.insert_resource(crate::techs::GrindLines::default());

    let face = world.terrain.relief.face;
    let frame = Frame::now(Vec2::ZERO);
    let perch = Quat::from_axis_angle(face.0.cross(face.1).normalize(), PERCH.to_radians()) * face.0;
    let square = square_to(-frame.moon, Vec3::Y, face.0, face.1);
    // the ground up there: a point on it so many metres right of him and nearer than him as you
    // look at it, and the way it faces
    let right = square * Vec3::X;
    let near = right.cross(perch).normalize();
    let spot = |x: f32, z: f32| {
        let way = (near.cross(perch) * -x + near * z).normalize_or(near);
        let dir = Quat::from_axis_angle(perch.cross(way).normalize(), Vec2::new(x, z).length() / world.radius) * perch;
        let up = dir;
        let z = (near - up * near.dot(up)).normalize();
        Transform::from_translation(world.surface_point(dir)).with_rotation(Quat::from_mat3(&Mat3::from_cols(up.cross(z), up, z)))
    };

    let layer = RenderLayers::layer(TITLE);
    let root = commands
        .spawn((Diorama { age: 0.0, lean: Vec2::ZERO, perch, square }, Transform::default(), Visibility::default()))
        .id();
    let ground = commands.spawn((Ground, OnSet(TITLE), Transform::default(), Visibility::default(), ChildOf(root))).id();

    // ---- the moon, as it is, without what would give its size away or stand in his light
    commands.spawn((crate::ground::GroundRoot(MOON), Transform::IDENTITY, Visibility::Inherited, ChildOf(ground)));
    let spines = world.terrain.ridge_spines(world.radius);
    let mut full = plan(MOON, &world.terrain, world.radius, &spines, 11);
    let ship: Vec<_> = full.items.iter().filter(|i| i.what == What::Capsule).copied().collect();
    let site = spot(9.0, 0.0).translation.normalize();
    full.items.retain(|i| {
        let clear = i.dir.angle_between(site) * world.radius > 40.0;
        clear && matches!(i.what, What::Boulders | What::Crystals | What::PaleArch | What::Balanced | What::Litter | What::Lander | What::Flag)
    });
    full.trails.clear();
    commands.spawn((SceneryRoot(full), Transform::IDENTITY, Visibility::Inherited, ChildOf(ground)));

    // ---- his ship: the one from the crash site, picked up and put down here
    if let Some(item) = ship.first() {
        let home = {
            let up = item.dir;
            let z = (item.facing - up * item.facing.dot(up)).normalize_or(up.any_orthonormal_vector());
            Transform::from_translation(world.surface_point(up)).with_rotation(Quat::from_mat3(&Mat3::from_cols(up.cross(z), up, z)))
        };
        let mut here = spot(27.0, -5.0);
        here.translation -= here.rotation * Vec3::Y * 4.0;
        here.rotation *= Quat::from_rotation_y(290f32.to_radians());
        let there = here.with_scale(Vec3::splat(SHIP));
        let tf = Transform::from_matrix(there.to_matrix() * home.to_matrix().inverse());
        let only = crate::scenery::plan::Plan { items: vec![*item], ..default() };
        commands.spawn((SceneryRoot(only), tf, Visibility::Inherited, ChildOf(ground)));
        // the light that is still on inside it
        let warm = here.transform_point(Quat::from_rotation_y(62f32.to_radians()) * Vec3::new(0.0, 11.0, 26.0));
        commands.spawn((
            PointLight { color: Color::srgb(1.0, 0.66, 0.30), intensity: crate::sets::lumens(2600.0, 12.0), range: 60.0, ..default() },
            layer.clone(),
            Transform::from_translation(warm),
            ChildOf(ground),
        ));
    }

    // ---- what he sits on, and him
    let mut seat = spot(-8.0, 2.0);
    // (he looks out past your right shoulder)
    seat.rotation *= Quat::from_rotation_y(18f32.to_radians());
    commands.spawn((Mesh3d(meshes.add(crate::scenery::mesh(ledge()))), MeshMaterial3d(tins.made.clone()), seat, ChildOf(ground)));
    let suit = selected.character;
    let worn = crate::worn::Worn::of(&save, suit);
    let mut him = seat;
    him.translation += seat.rotation * Vec3::new(0.0, LEDGE.y + 0.475 * HIM, 0.0);
    him.rotation *= Quat::from_rotation_y(PI);
    him.scale = Vec3::splat(HIM);
    let sitter = commands
        .spawn((Sitter { suit, worn, limbs: None, mood: Mood::default() }, Puppet { face: Some(Face::Open), ..default() }, him, Visibility::default(), ChildOf(ground)))
        .id();
    crate::milo::build(&mut commands, sitter, &mut meshes, &mut materials, suit.look_in(worn), crate::milo::Beam::Off);

    // ---- the sun, which is where the picture wants it, and home, which shines a little
    commands.spawn((
        Daylight,
        DirectionalLight { color: def.sun, illuminance: def.light.sun_lux, shadows_enabled: true, ..default() },
        CascadeShadowConfig::from(CascadeShadowConfigBuilder { num_cascades: 1, minimum_distance: 60.0, first_cascade_far_bound: 300.0, maximum_distance: 300.0, ..default() }),
        RenderLayers::from_layers(&[TITLE, crate::ground::SHADE_LAYER]),
        Transform::default(),
        ChildOf(root),
    ));
    commands.spawn((
        Homelight,
        DirectionalLight { color: Color::srgb(0.45, 0.78, 1.0), illuminance: config::EARTHLIGHT_LUX * 8.0, shadows_enabled: false, ..default() },
        layer.clone(),
        Transform::default(),
        ChildOf(root),
    ));
    commands.spawn((crate::daynight::SunDisc, Transform::default(), Visibility::Inherited, ChildOf(root)));

    // ---- the two eyes
    let lens = Projection::from(PerspectiveProjection { fov: FOV.to_radians(), near: 0.5, far: 4000.0, ..default() });
    commands.spawn((
        SkyEye,
        Camera3d::default(),
        Camera { order: 0, output_mode: CameraOutputMode::Skip, ..default() },
        Hdr,
        Msaa::Off,
        Tonemapping::None,
        lens.clone(),
        Transform::default(),
        ChildOf(root),
    ));
    commands.spawn((
        MoonEye,
        Camera3d::default(),
        Camera { order: 1, clear_color: ClearColorConfig::None, ..default() },
        Hdr,
        Tonemapping::AcesFitted,
        Bloom {
            intensity: config::BLOOM_INTENSITY,
            prefilter: BloomPrefilter { threshold: config::BLOOM_THRESHOLD, threshold_softness: config::BLOOM_THRESHOLD_SOFTNESS },
            ..Bloom::NATURAL
        },
        crate::toon::camera_bundle(),
        AmbientLight { color: def.light.ambient_day_color, brightness: def.light.ambient_day * 0.92, ..default() },
        OwnLook::of(MOON),
        lens,
        layer,
        Transform::default(),
        ChildOf(root),
    ));
}

fn strike(mut commands: Commands, up: Query<Entity, With<Diorama>>, mut rig: Query<&mut Camera, With<PlayerRig>>) {
    for e in &up {
        commands.entity(e).despawn();
    }
    for mut c in &mut rig {
        c.is_active = true;
    }
}

/// Only what the screen in front of it leaves to be seen is drawn.
#[allow(clippy::type_complexity)]
fn show(
    state: Res<State<AppState>>,
    mut eyes: Query<(&mut Camera, Has<PlayerRig>), Or<(With<SkyEye>, With<MoonEye>, With<PlayerRig>)>>,
    mut ground: Query<&mut Visibility, With<Ground>>,
) {
    let shown = Shown::behind(state.get());
    for (mut c, game) in &mut eyes {
        let on = !game && shown != Shown::Nothing;
        if c.is_active != on {
            c.is_active = on;
        }
    }
    let want = if shown == Shown::All { Visibility::Inherited } else { Visibility::Hidden };
    for mut v in &mut ground {
        if *v != want {
            *v = want;
        }
    }
}

#[allow(clippy::type_complexity)]
fn turn(
    time: Res<Time<Real>>,
    state: Res<State<AppState>>,
    feel: Res<crate::ui::kit::Feel>,
    finger: Res<crate::ui::finger::Finger>,
    window: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut stage: Query<&mut Diorama>,
    mut placed: ParamSet<(
        Query<&mut Transform, With<SkyEye>>,
        Query<(&mut Transform, &mut OwnLook), With<MoonEye>>,
        Query<&mut Transform, With<Daylight>>,
        Query<&mut Transform, With<Homelight>>,
        Query<&mut Transform, With<crate::daynight::SunDisc>>,
        Query<&mut Transform, With<PlayerRig>>,
    )>,
) {
    let Ok(mut d) = stage.single_mut() else { return };
    let dt = time.delta_secs().min(0.1);
    d.age += dt;
    // the picture leans after whatever he points with, a little, for whoever does not mind
    let want = window
        .single()
        .ok()
        .and_then(|w| finger.pointer(w).map(|c| (c / Vec2::new(w.width().max(1.0), w.height().max(1.0)) * 2.0 - 1.0).clamp(Vec2::NEG_ONE, Vec2::ONE)))
        .unwrap_or(Vec2::ZERO)
        * feel.shake.clamp(0.0, 1.0);
    let lean = d.lean + (want - d.lean) * (1.0 - (-2.2 * dt).exp());
    d.lean = lean;
    let frame = Frame::now(lean);

    let swing = (d.age / SWING.1 * TAU).sin() * SWING.0;
    let round = Quat::from_axis_angle(d.perch, swing.to_radians()) * d.square;
    let under = {
        let home = crate::daynight::earth_dir();
        Quat::from_axis_angle(home, 0.6) * square_to(frame.earth, Vec3::Y, home, Vec3::Y)
    };
    let mut sky = Transform::from_translation(-(under * frame.moon)).with_rotation(under);
    if Shown::behind(state.get()) == Shown::Sky {
        // nothing but stars: the other way, out, from where neither the moon's own air nor the
        // Earth is in the picture (the chart has a home of its own, a good deal further off)
        let drift = Quat::from_rotation_y(0.22 * (d.age * 0.011).sin());
        sky.rotation = Transform::default().looking_to(sky.translation, under * Vec3::Y).rotation * drift;
    }
    for mut t in &mut placed.p0() {
        *t = sky;
    }
    // (the sky is painted for wherever the game's own camera is)
    for mut t in &mut placed.p5() {
        *t = sky;
    }
    for mut t in &mut placed.p4() {
        *t = Transform::from_translation(under * frame.sun * 1600.0);
    }
    for (mut t, mut look) in &mut placed.p1() {
        *t = Transform::from_translation(-(round * frame.moon)).with_rotation(round);
        look.rim = Some((round * frame.sun, config::TOON_RIM_STRENGTH, MOON.def().sun));
    }
    let shine = |v: Vec3| Transform::default().looking_to(-v, v.any_orthonormal_vector());
    for mut t in &mut placed.p2() {
        *t = shine(round * frame.sun);
    }
    for mut t in &mut placed.p3() {
        *t = shine(round * frame.earth);
    }
}

// ------------------------------------------------------------------ what he sits on

/// Half as wide, as high and as deep as the ledge is, metres.
const LEDGE: Vec3 = Vec3::new(15.0, 11.5, 12.0);

/// A block of the same rock as everything else up here, worn flat on top and hollow underneath,
/// its front (+Z) hanging over nothing.
fn ledge() -> MeshData {
    let p = crate::scenery::paints(MOON);
    let mut m = MeshData::new();
    let k = m.mark();
    crate::scenery::kit::stone(&mut m, LEDGE * Vec3::new(1.06, 1.25, 1.06), 19, 0.72, 5, at(Vec3::new(0.0, -1.0, -LEDGE.z * 0.72)), p.lit(0xA9A8CC));
    m.deform_since(k, |q| {
        let y = q.y.min(LEDGE.y - 0.35 * (1.0 - (q.x / LEDGE.x).powi(2)).max(0.0) + 0.02 * (q.y - LEDGE.y).max(0.0));
        // hollow under the front
        let t = ((LEDGE.y * 0.80 - y) / (LEDGE.y * 0.9)).clamp(0.0, 1.2);
        let ahead = ((q.z + LEDGE.z * 0.72) / LEDGE.z).max(0.0);
        Vec3::new(q.x, y, q.z - ahead * t * 9.5)
    });
    // dust on top, and dark where it goes under
    let dust = crate::scenery::kit::v3(p.lit(0xC9C7E6));
    m.paint_since(k, |q, n, c| {
        let c = c.lerp(dust, ((n.y - 0.75) / 0.2).clamp(0.0, 1.0) * 0.8);
        c * (0.62 + 0.38 * ((q.y + 1.0) / (LEDGE.y * 0.75)).clamp(0.0, 1.0))
    });
    for (x, z, r, seed) in [(-14.5, -3.0, 4.6, 8u32), (13.0, -1.0, 3.4, 13), (9.5, 4.0, 1.9, 21), (-9.0, 5.5, 1.5, 34)] {
        crate::scenery::kit::stone(&mut m, Vec3::new(r * 1.15, r * 0.9, r), 9, 0.66, seed, at(Vec3::new(x, r * 0.30, z)), tone(p.lit(0x9695BB), 1.0));
    }
    m
}

// ------------------------------------------------------------------ him

/// Nobody has touched anything for so many seconds.
#[derive(Resource, Default)]
pub struct Restless(pub f32);

fn restless(
    time: Res<Time<Real>>,
    mut quiet: ResMut<Restless>,
    acts: Res<Acts>,
    mut moved: MessageReader<bevy::window::CursorMoved>,
) {
    let touched = moved.read().count() > 0 || acts.stirred();
    quiet.0 = if touched { 0.0 } else { quiet.0 + time.delta_secs().min(0.25) };
}

#[derive(Component)]
pub struct Sitter {
    suit: crate::content::characters::SuitKind,
    worn: crate::worn::Worn,
    limbs: Option<Limbs>,
    pub mood: Mood,
}

/// Somebody who sits, wherever he is asked to, and looks there (his left, and up).
pub fn sitter(suit: crate::content::characters::SuitKind, worn: crate::worn::Worn, gaze: Vec2) -> Sitter {
    Sitter { suit, worn, limbs: None, mood: Mood { gaze, ..default() } }
}

/// The parts of the rig that sit differently.
#[derive(Clone, Copy)]
struct Limbs {
    body: Entity,
    head: Entity,
    antenna: Entity,
    hands: [Entity; 2],
    sleeves: [Entity; 2],
    boots: [Entity; 2],
    legs: [Entity; 2],
}

/// How far into each of the things he does he is, 0 to 1 (eased).
pub struct Mood {
    pub doze: f32,
    pub wave: f32,
    /// Leaning over to see his boots.
    pub down: f32,
    /// Where his face is turned: his left, and up.
    gaze: Vec2,
    /// What he is on about now, and for how much longer.
    whim: (Whim, f32),
    /// Till he would wave again.
    shy: f32,
    /// How far off his rock he is, and how fast that is changing: they are heavy letters. And
    /// how far coming down again has folded him up.
    hop: Vec2,
    sag: Vec2,
    dice: crate::scenery::kit::Dice,
    clock: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Whim {
    /// Home.
    Home,
    You,
    Boots,
    Ship,
    Wave,
    /// Something enormous is coming down over there, one piece at a time.
    Letters,
}

impl Default for Mood {
    fn default() -> Self {
        Self {
            doze: 0.0,
            wave: 0.0,
            down: 0.0,
            gaze: Vec2::new(-0.4, 0.4),
            whim: (Whim::Home, 5.0),
            shy: 3.0,
            hop: Vec2::ZERO,
            sag: Vec2::ZERO,
            dice: crate::scenery::kit::Dice::new(rand::random::<u32>() | 1),
            clock: 0.0,
        }
    }
}

/// In whatever suit is on the hook, and whatever he has put on.
fn dress(
    mut commands: Commands,
    selected: Res<crate::ui::menus::Selected>,
    save: Res<crate::save::MetaSave>,
    mut him: Query<(Entity, &mut Sitter)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (e, mut s) in &mut him {
        let want = (selected.character, crate::worn::Worn::of(&save, selected.character));
        if (s.suit, s.worn) != want {
            (s.suit, s.worn) = want;
            s.limbs = None;
            crate::milo::strip(&mut commands, e);
            crate::milo::build(&mut commands, e, &mut meshes, &mut materials, s.suit.look_in(s.worn), crate::milo::Beam::Off);
        }
    }
}

/// What he is looking at, and whether he has noticed you.
fn mind(
    time: Res<Time<Real>>,
    (quiet, finger): (Res<Restless>, Res<crate::ui::finger::Finger>),
    window: Query<&Window, With<bevy::window::PrimaryWindow>>,
    eye: Query<(&Camera, &GlobalTransform), With<MoonEye>>,
    mut thuds: MessageReader<crate::ui::logo::Thud>,
    mut him: Query<(&mut Sitter, &mut Puppet, &GlobalTransform)>,
) {
    /// This long without anybody, and his chin goes down.
    const NODS_OFF: f32 = 26.0;
    /// What pulls him back onto the rock. (More than a moon has. With less he hung over it from
    /// the first letter to the last, like something on a string.)
    const DOWN: f32 = 19.0;
    let dt = time.delta_secs().min(0.1);
    // a rattle for each of the small ones, a hop for the big ones, and the last throws him
    let thud = thuds.read().last().map(|t| (if t.last { 3.9 } else if t.heavy { 2.0 } else { 1.1 }, t.last));
    let (Ok(w), Ok((cam, eye))) = (window.single(), eye.single()) else { return };
    for (mut s, mut pup, tf) in &mut him {
        let m = &mut s.mood;
        m.clock += dt;
        m.shy -= dt;
        m.whim.1 -= dt;
        if let Some((kick, last)) = thud {
            // (it comes to him through the rock, so it only finds him while he is sitting on it)
            if m.hop.x <= 0.0 || last {
                m.hop.y = m.hop.y.max(kick);
            }
            m.whim = (Whim::Letters, 1.3);
        }
        if m.hop != Vec2::ZERO {
            m.hop.y -= DOWN * dt;
            m.hop.x += m.hop.y * dt;
            if m.hop.x <= 0.0 {
                m.sag.y -= m.hop.y * 0.75;
                m.hop = Vec2::new(0.0, if m.hop.y < -2.5 { m.hop.y * -0.30 } else { 0.0 });
            }
        }
        if m.sag != Vec2::ZERO {
            let n = (dt / 0.017).ceil().max(1.0);
            for _ in 0..n as u32 {
                m.sag.y -= (m.sag.x * 400.0 + m.sag.y * 21.0) * dt / n;
                m.sag.x += m.sag.y * dt / n;
            }
            if m.sag.x.abs() < 1e-3 && m.sag.y.abs() < 1e-2 {
                m.sag = Vec2::ZERO;
            }
        }
        let (_, facing, head) = tf.to_scale_rotation_translation();
        let head = head + facing * Vec3::Y * 0.4 * HIM;
        // the cursor, or a glove, on a sheet of glass a little in front of him
        let at = finger.pointer(w);
        let cursor = at.and_then(|c| cam.viewport_to_world(eye, c).ok()).map(|r| {
            let far = (head - r.origin).dot(*r.direction) * 0.80;
            (r.origin + r.direction * far, at.unwrap_or_default())
        });
        let near = cursor.and_then(|(_, c)| cam.world_to_viewport(eye, head).ok().map(|h| h.distance(c) / w.height().max(1.0))).unwrap_or(9.0);
        let asleep = quiet.0 > NODS_OFF;
        if asleep {
            m.whim = (Whim::Home, 1.5);
        } else if near < 0.22 && m.shy <= 0.0 && quiet.0 < 1.0 {
            m.whim = (Whim::Wave, 2.4);
            m.shy = 11.0;
        } else if m.whim.1 <= 0.0 {
            m.whim = if m.whim.0 == Whim::Letters {
                // did you see that
                (Whim::You, 2.6)
            } else if m.whim.0 != Whim::Home {
                // it always comes back to that
                (Whim::Home, m.dice.range(5.0, 11.0))
            } else {
                match (m.dice.unit() * 5.0) as u32 {
                    0 => (Whim::Boots, 2.8),
                    1 => (Whim::Ship, 2.4),
                    _ => (Whim::You, 3.2),
                }
            };
        }
        let to = |p: Vec3| {
            let v = (facing.inverse() * (p - head)).normalize_or(Vec3::NEG_Z);
            Vec2::new((-v.x).atan2(-v.z), v.y.clamp(-1.0, 1.0).asin())
        };
        // (up and to the right, as everybody in front of the picture can see, and not so far
        // round that they are left looking at the back of his head)
        let home = to(head + eye.rotation() * Vec3::new(0.80, 0.36, 0.52) * 100.0);
        let want = match m.whim.0 {
            Whim::Home => home,
            Whim::You | Whim::Wave => cursor.map_or(to(eye.translation()), |(p, _)| to(p)),
            Whim::Boots => Vec2::new(0.12, -0.75),
            Whim::Ship => Vec2::new(1.15, 0.05),
            Whim::Letters => to(head + eye.rotation() * Vec3::new(-0.86, 0.34, 0.42) * 100.0),
        };
        let want = if asleep { Vec2::new(-0.18, -0.52) } else { want.clamp(Vec2::new(-1.2, -0.8), Vec2::new(1.2, 0.62)) };
        let quick = if asleep { 0.9 } else if m.whim.0 == Whim::Letters { 11.0 } else { 4.2 };
        let g = m.gaze;
        m.gaze += (want - g) * (1.0 - (-quick * dt).exp());
        let ease = |x: &mut f32, to: f32, rate: f32| *x += (to - *x) * (1.0 - (-rate * dt).exp());
        ease(&mut m.doze, f32::from(asleep), if asleep { 0.8 } else { 5.0 });
        ease(&mut m.wave, f32::from(m.whim.0 == Whim::Wave), 7.0);
        ease(&mut m.down, f32::from(m.whim.0 == Whim::Boots), 3.2);
        let face = if m.doze > 0.55 {
            Face::Sleepy
        } else if m.wave > 0.5 {
            Face::Glee
        } else if m.whim.0 == Whim::Letters {
            Face::Fear
        } else {
            Face::Open
        };
        if pup.face != Some(face) {
            pup.face = Some(face);
        }
    }
}

/// Put him in one of his moods and keep him there a while, to be photographed (`visit.rs`).
pub fn ask(world: &mut World, mood: &str) {
    world.resource_mut::<Restless>().0 = if mood == "dozing" { 1.0e6 } else { 0.0 };
    let whim = match mood {
        "waving" => Whim::Wave,
        "boots" => Whim::Boots,
        "ship" => Whim::Ship,
        "letters" => Whim::Letters,
        _ => return,
    };
    for mut s in world.query::<&mut Sitter>().iter_mut(world) {
        s.mood.whim = (whim, 60.0);
    }
}

fn euler(v: Vec3) -> Quat {
    Quat::from_euler(EulerRot::YXZ, v.y, v.x, v.z)
}

/// Sat down. `milo::animate` has stood him up straight a moment ago; everything here is said
/// relative to that, so it does not need to know how he is made.
fn sit(mut him: Query<(&mut Sitter, &Children)>, kids: Query<&Children>, kinds: Query<&MiloPart>, mut parts: Query<&mut Transform, With<MiloPart>>) {
    for (mut s, top) in &mut him {
        if s.limbs.is_none() {
            let Some(pivot) = top.iter().find(|e| matches!(kinds.get(*e), Ok(MiloPart::Pivot))) else { continue };
            let Ok(all) = kids.get(pivot) else { continue };
            let find = |is: fn(&MiloPart) -> bool| -> Vec<Entity> { all.iter().filter(|e| kinds.get(*e).is_ok_and(is)).collect() };
            let one = |is: fn(&MiloPart) -> bool| find(is).first().copied();
            let two = |is: fn(&MiloPart) -> bool| <[Entity; 2]>::try_from(find(is)).ok();
            s.limbs = (|| {
                Some(Limbs {
                    body: one(|p| matches!(p, MiloPart::Body(_)))?,
                    head: one(|p| matches!(p, MiloPart::Head))?,
                    antenna: one(|p| matches!(p, MiloPart::Antenna))?,
                    hands: two(|p| matches!(p, MiloPart::Hand))?,
                    sleeves: two(|p| matches!(p, MiloPart::Sleeve))?,
                    boots: two(|p| matches!(p, MiloPart::Boot))?,
                    legs: two(|p| matches!(p, MiloPart::Leg))?,
                })
            })();
        }
        let Some(l) = s.limbs else { continue };
        let m = &s.mood;
        let t = m.clock;
        let breath = (t * if m.doze > 0.5 { 1.1 } else { 1.9 }).sin();
        // leaning back on his hands; or fast asleep over his knees; or seeing what his feet
        // are up to
        let up = (m.gaze.y / 0.6).clamp(-1.0, 1.0);
        let pitch = 0.20 + 0.07 * up + 0.012 * breath - 0.50 * m.doze - 0.34 * m.down;
        let torso = euler(Vec3::new(pitch, 0.22 * m.gaze.x.clamp(-1.0, 1.0), 0.03 * (t * 0.6).sin() + 0.10 * m.doze));
        let hip = Vec3::new(0.0, -0.40, 0.0);
        let Ok(was) = parts.get(l.body).copied() else { continue };
        // (his hands let go of the rock last, and his boots have further to go)
        let hop = m.hop.x;
        let sag = m.sag.x.clamp(-0.10, 0.16);
        let now = Transform::from_translation(hip + torso * -hip + Vec3::Y * (hop - 0.40 * sag)).with_rotation(torso).with_scale(Vec3::new(1.0 + 0.5 * sag, 1.0 - sag, 1.0 + 0.5 * sag));
        // from where a thing on his torso was to where it is
        let moved = now.to_matrix() * was.to_matrix().inverse();
        let carry = |tf: Transform| Transform::from_matrix(moved * tf.to_matrix());
        // where it was put a moment ago, and where it goes instead
        let mut put = |e: Entity, f: &dyn Fn(Transform) -> Transform| {
            let Ok(mut tf) = parts.get_mut(e) else { return Vec3::ZERO };
            *tf = f(*tf);
            tf.translation
        };
        put(l.body, &|_| now);
        put(l.antenna, &carry);
        let nod = 0.06 * m.doze * (t * 1.1).sin();
        let look = euler(Vec3::new(m.gaze.y * 0.92 + nod, m.gaze.x * 0.86, -0.10 * m.gaze.x + 0.22 * m.doze));
        put(l.head, &|tf| Transform::from_translation(carry(tf).translation).with_rotation(look));
        // a limb hangs down from one end of itself
        let limb = |a: Vec3, b: Vec3| {
            let d = b - a;
            Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Y, d.normalize_or(Vec3::NEG_Y))).with_scale(Vec3::new(1.0, d.length().max(0.02), 1.0))
        };
        for (i, side) in [(0usize, -1.0f32), (1, 1.0)] {
            // planted behind him, or in his lap, or in the air
            let back = Vec3::new(0.40 * side, -0.475, 0.235);
            let lap = Vec3::new(0.13 * side, -0.33, -0.30 - 0.02 * side);
            let knee = Vec3::new(0.21 * side, -0.36, -0.22);
            let mut hand = back.lerp(lap, m.doze).lerp(knee, m.down * (1.0 - m.doze)) + Vec3::Y * hop * 0.45;
            if i == 1 {
                let hi = Vec3::new(0.60 + 0.13 * (t * 11.0).sin(), 0.30 + 0.02 * (t * 22.0).cos(), -0.12);
                hand = hand.lerp(hi, m.wave);
            }
            let shoulder = put(l.sleeves[i], &|tf| limb(carry(tf).translation, hand));
            // the cuff faces the sleeve
            let up = (shoulder - hand).normalize_or(Vec3::Y);
            let x = up.cross(Vec3::Z).normalize_or(up.any_orthonormal_vector());
            put(l.hands[i], &|_| Transform::from_translation(hand).with_rotation(Quat::from_mat3(&Mat3::from_cols(x, up, x.cross(up))).normalize()));
            // his boots go on swinging whatever the rest of him is doing
            let beat = t * 2.1 + i as f32 * 2.6;
            let swing = (beat.sin() * 0.115 + 0.02) * (1.0 - 0.75 * m.doze);
            let foot = Vec3::new(0.145 * side, -0.775 + 0.05 * swing.abs() + hop * 1.35, -0.30 - swing - hop * 0.6);
            put(l.legs[i], &|tf| limb(tf.translation.with_y(-0.42 + hop), foot + Vec3::Y * 0.03));
            put(l.boots[i], &|_| Transform::from_translation(foot).with_rotation(euler(Vec3::new(0.30 + swing * 2.2, -0.16 * side, 0.0))));
        }
    }
}
