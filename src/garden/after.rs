//! AFTERWARDS. He is telling it. Once he has been Home the front page has the garden behind it, at night:
//! the two of them in the grass, the light in the kitchen, and the Moon over the roof with the ring he
//! gave it. On the television is the camp, and somebody sits in front of it and watches. (He sits in front
//! of his name as well. There is no tape over it any more.)
//!
//! It stands where the edge of the moon would (`crate::title`), on the same layer, and does what that
//! does for the pages in front of it; which of the two goes up is asked of the save, in one place
//! ([`here`]). Presentation only.

use super::look::{frame, UP_THERE};
use super::{place, spot};
use crate::content::journey;
use crate::content::planets::PlanetKind;
use crate::meshkit::at;
use crate::milo::{Face, Puppet};
use crate::planet::CurrentPlanet;
use crate::player::PlayerRig;
use crate::save::MetaSave;
use crate::scenery::plan::{plan, What};
use crate::scenery::{mesh, SceneryRoot};
use crate::sets::{screen, OnSet, OwnLook, TITLE};
use crate::sphere;
use crate::turtle::tube::{self, Cabinet, CrtMaterial};
use crate::turtle::{Art, Turtle};
use crate::ui::kit::{Kit, Motion, Nest, Tape, FADED};
use crate::AppState;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{CameraOutputMode, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::NotShadowCaster;
use bevy::post_process::bloom::{Bloom, BloomPrefilter};
use bevy::prelude::*;
use bevy::render::view::Hdr;
use std::f32::consts::PI;

/// The layers of what is on the television, and of whoever watches it.
const ON_AIR: usize = 50;
const VIEWER: usize = 51;
const FOV: f32 = 40.0;
/// How far off the Moon hangs, and how large it is there (m).
const MOON: (f32, f32) = (300.0, 34.0);

/// Whether the front page is this one.
pub fn here(save: &MetaSave) -> bool {
    save.home.times > 0
}

pub fn plugin(app: &mut App) {
    if crate::dev_flag("--gallery") {
        return;
    }
    app.init_resource::<Channel>()
        .add_systems(OnEnter(AppState::MainMenu), raise)
        .add_systems(OnEnter(AppState::PlanetSelect), raise)
        .add_systems(OnEnter(AppState::Tomes), raise)
        .add_systems(OnEnter(AppState::InRun), strike)
        .add_systems(OnEnter(AppState::Results), strike)
        .add_systems(Update, (furnish, lamps, show, dress, watches, breathes).chain().run_if(any_with_component::<Night>));
}

/// What the television shows, and who sits in front of it.
#[derive(Resource)]
pub struct Channel {
    camp: Handle<Image>,
    viewer: Handle<Image>,
    glass: Handle<CrtMaterial>,
}

impl FromWorld for Channel {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        let (camp, viewer) = (screen(&mut images, 432, 324), screen(&mut images, 420, 360));
        let mut tubes = world.resource_mut::<Assets<CrtMaterial>>();
        let glass = tubes.add(CrtMaterial { signal: Vec4::new(0.96, 0.0, 0.0, 0.0), picture: camp.clone() });
        Self { camp, viewer, glass }
    }
}

#[derive(Component)]
struct Night {
    age: f32,
    /// How much of it stands: the garden, then what is on the television.
    laid: u8,
    ground: Entity,
    suit: (crate::content::characters::SuitKind, crate::worn::Worn),
    /// Where he sits.
    seat: Transform,
    him: Option<Entity>,
}
#[derive(Component)]
struct StarEye;
#[derive(Component)]
struct GardenEye;
#[derive(Component)]
struct AirEye;
#[derive(Component)]
struct Garden(u8);
#[derive(Component)]
struct Friend;
#[derive(Component)]
struct Viewer;

/// A place in the grass so many metres to the right of where he landed and nearer the house, and what
/// stands there with its face toward `to`.
fn sits(world: &CurrentPlanet, dir: Vec3, to: Vec3) -> Transform {
    let look = (to - dir * to.dot(dir)).normalize_or(sphere::tangent_frame(dir).0);
    Transform::from_translation(world.surface_point(dir)).with_rotation(sphere::frame_quat(dir, look))
}

/// Where the Moon stands, seen from the grass: over the chimney.
fn moon(world: &CurrentPlanet) -> Vec3 {
    let up = spot(0.9, 5.2);
    let house = spot(2.4, -2.0);
    let ahead = (house - up * house.dot(up)).normalize_or(Vec3::X);
    let right = ahead.cross(up);
    up * world.radius + (ahead * 0.93 + right * 0.10 + up * 0.27).normalize() * MOON.0
}

fn raise(
    mut commands: Commands,
    up: Query<(), With<Night>>,
    save: Res<MetaSave>,
    selected: Res<crate::ui::menus::Selected>,
    art: Res<Art>,
    channel: Res<Channel>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut solids: ResMut<Assets<StandardMaterial>>,
) {
    if !here(&save) || !up.is_empty() {
        return;
    }
    let world = CurrentPlanet::from_kind(PlanetKind::Home);
    commands.insert_resource(world);
    commands.insert_resource(crate::techs::GrindLines::default());
    let layer = RenderLayers::layer(TITLE);
    let moon_at = moon(&world);
    let root = commands.spawn((Transform::default(), Visibility::default())).id();
    let ground = commands.spawn((OnSet(TITLE), Transform::default(), Visibility::default(), ChildOf(root))).id();
    let suit = (selected.character, crate::worn::Worn::of(&save, selected.character));
    // ---- the two of them
    let toward = moon_at.normalize();
    let mut seat = sits(&world, spot(0.95, 4.75), toward);
    seat.translation += seat.rotation * Vec3::Y * 0.47;
    let mut beside = sits(&world, spot(1.80, 4.70), toward);
    beside.rotation *= Quat::from_rotation_y(PI + 0.12);
    beside.scale = Vec3::splat(super::evening::SIZE);
    let friend = art.turtle(&mut commands, beside, 77);
    commands.entity(friend).insert((Friend, ChildOf(ground)));
    commands.entity(root).insert(Night { age: 0.0, laid: 0, ground, suit, seat, him: None });

    // ---- the Moon, and what went round it because of him
    let p = crate::scenery::paints(PlanetKind::Home);
    let tilt = Quat::from_rotation_arc(Vec3::Y, spot(0.9, 5.2)) * Quat::from_euler(EulerRot::YXZ, 0.6, 0.38, -0.30);
    // (it is what shines, and not what is shone upon)
    let bright = solids.add(StandardMaterial { base_color: Color::srgb(1.0, 0.96, 0.86), unlit: true, ..default() });
    let made = || MeshMaterial3d(bright.clone());
    let many = save.home.ring(UP_THERE[0].0);
    commands
        .spawn((Mesh3d(meshes.add(mesh(place::far_world(&p, 0)))), made(), Transform::from_translation(moon_at).with_rotation(tilt).with_scale(Vec3::splat(MOON.1)), NotShadowCaster, ChildOf(ground)))
        .with_children(|c| {
            c.spawn((Mesh3d(meshes.add(mesh(place::far_ring(&p, 0, many.max(200))))), made(), Transform::IDENTITY, NotShadowCaster));
        });
    // its light, which is what everything here is lit by
    let shine = |to: Vec3| Transform::default().looking_to(to, to.any_orthonormal_vector());
    let from = (toward * 0.55 + spot(-7.0, 2.0) * 0.55 + spot(0.9, 5.2) * 0.35).normalize();
    commands.spawn((DirectionalLight { color: Color::srgb(0.76, 0.83, 1.0), illuminance: 2_900.0, shadows_enabled: false, ..default() }, layer.clone(), shine(-from), ChildOf(root)));
    // what falls out of the kitchen
    let step = frame(&world, spot(place::WINDOW.x, 0.9), crate::door::front(PlanetKind::Home));
    commands.spawn((PointLight { color: Color::srgb(1.0, 0.70, 0.34), intensity: crate::sets::lumens(1900.0, 1.6), range: 10.0, ..default() }, layer.clone(), step * at(Vec3::Y * 1.3), ChildOf(root)));

    // ---- the two eyes, as the title has them
    let lens = Projection::from(PerspectiveProjection { fov: FOV.to_radians(), near: 0.05, far: 4000.0, ..default() });
    commands.spawn((crate::daynight::SunDisc, Transform::from_translation(Vec3::NEG_Y * 1600.0), Visibility::Inherited, ChildOf(root)));
    commands.spawn((StarEye, Camera3d::default(), Camera { order: 0, output_mode: CameraOutputMode::Skip, ..default() }, Hdr, Msaa::Off, Tonemapping::None, lens.clone(), Transform::default(), ChildOf(root)));
    commands.spawn((
        GardenEye,
        crate::title::MoonEye,
        Camera3d::default(),
        Camera { order: 1, clear_color: ClearColorConfig::None, ..default() },
        Hdr,
        Tonemapping::AcesFitted,
        Bloom { intensity: crate::config::BLOOM_INTENSITY, prefilter: BloomPrefilter { threshold: crate::config::BLOOM_THRESHOLD, threshold_softness: crate::config::BLOOM_THRESHOLD_SOFTNESS }, ..Bloom::NATURAL },
        crate::toon::camera_bundle(),
        AmbientLight { color: Color::srgb(0.52, 0.60, 0.94), brightness: 900.0, ..default() },
        OwnLook { saturation: 0.96, exposure: 0.0, ink: Color::srgb(0.03, 0.05, 0.12), fade: (900.0, 1200.0), rim: Some((toward, 0.55, Color::srgb(0.66, 0.80, 1.0))), ..OwnLook::of(PlanetKind::Home) },
        lens,
        layer,
        Transform::default(),
        ChildOf(root),
    ));

    // ---- whoever watches television: from behind, and cut out
    let on = RenderLayers::layer(VIEWER);
    let set = commands.spawn((OnSet(VIEWER), Transform::from_translation(Vec3::NEG_Y * 3400.0), Visibility::default(), ChildOf(root))).id();
    let viewer = art.turtle(&mut commands, Transform::default().with_rotation(Quat::from_rotation_y(PI + 0.16)), 78);
    commands.entity(viewer).insert((Viewer, ChildOf(set)));
    commands.entity(set).with_children(|p| {
        p.spawn((
            AirEye,
            Camera3d::default(),
            Camera { order: -4, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
            RenderTarget::Image(channel.viewer.clone().into()),
            Hdr,
            Tonemapping::AcesFitted,
            Projection::from(PerspectiveProjection { fov: 30f32.to_radians(), near: 0.1, far: 60.0, ..default() }),
            crate::toon::camera_bundle(),
            on.clone(),
            AmbientLight { color: Color::srgb(0.60, 0.70, 1.0), brightness: 1_500.0, ..default() },
            OwnLook { saturation: 1.08, exposure: 0.0, ink: Color::srgb(0.045, 0.05, 0.14), px: 1.3, fade: (60.0, 90.0), rim: Some((Vec3::new(-0.2, 0.5, -0.8), 0.7, Color::srgb(0.72, 0.86, 1.0))) },
            Transform::from_xyz(0.0, 2.1, 5.6).looking_at(Vec3::new(0.0, 0.62, 0.0), Vec3::Y),
        ));
        p.spawn((DirectionalLight { color: Color::srgb(1.0, 0.92, 0.80), illuminance: 3_400.0, shadows_enabled: false, ..default() }, on, Transform::default().looking_to(Vec3::new(0.55, -0.9, -0.5), Vec3::Y)));
    });
    // ---- the camp, on the air: the eye of it. (What it sees is laid in `furnish`.)
    let camp = CurrentPlanet::from_kind(journey::stop(journey::CAMP).world);
    let def = camp.kind.def();
    commands.spawn((
        AirEye,
        Camera3d::default(),
        Camera { order: -5, clear_color: ClearColorConfig::Custom(Color::srgb(0.025, 0.025, 0.075)), ..default() },
        RenderTarget::Image(channel.camp.clone().into()),
        Hdr,
        Tonemapping::AcesFitted,
        Projection::from(PerspectiveProjection { fov: 42f32.to_radians(), near: 0.1, far: 400.0, ..default() }),
        crate::toon::camera_bundle(),
        RenderLayers::layer(ON_AIR),
        AmbientLight { color: def.light.ambient_day_color, brightness: def.light.ambient_day, ..default() },
        OwnLook { px: 1.0, ..OwnLook::of(camp.kind) },
        Transform::default(),
        ChildOf(root),
    ));
}

/// One world after the other, because whoever bakes the furniture asks which one it is; and at the end
/// the stars are the Moon's, whose night has some.
#[allow(clippy::type_complexity)]
fn furnish(mut commands: Commands, mut nights: Query<(Entity, &mut Night)>, up: Query<(&Garden, Has<Children>)>, mut air: Query<(&mut Transform, &RenderLayers), With<AirEye>>) {
    let Ok((root, mut n)) = nights.single_mut() else { return };
    if n.laid >= 2 {
        return;
    }
    let (kind, layer) = if n.laid == 0 { (PlanetKind::Home, TITLE) } else { (PlanetKind::Camp, ON_AIR) };
    if let Some((_, furnished)) = up.iter().find(|(g, _)| g.0 == n.laid) {
        if furnished {
            n.laid += 1;
            if n.laid == 2 {
                commands.insert_resource(CurrentPlanet::from_kind(PlanetKind::Moon));
            }
        }
        return;
    }
    let world = CurrentPlanet::from_kind(kind);
    commands.insert_resource(CurrentPlanet::from_kind(kind));
    let spines = world.terrain.ridge_spines(world.radius);
    let mut full = plan(kind, &world.terrain, world.radius, &spines, 11);
    full.trails.clear();
    let parent = if n.laid == 0 {
        n.ground
    } else {
        // the lens stands low, on the side of the ship with the chair
        let find = |name: &str| full.landmarks.iter().find(|l| l.0 == name).map(|l| l.1);
        let ship = find("capsule").unwrap_or(Vec3::Y);
        let chair = find("chair").unwrap_or(Vec3::X);
        let mid = (ship + chair * 0.8).normalize();
        let back = (mid - ship * 1.0 + chair * 0.1).normalize_or(Vec3::X);
        let eye = (mid + back * 0.30 + mid.cross(ship).normalize_or(Vec3::Z) * 0.36).normalize();
        for (mut tf, l) in &mut air {
            if l.intersects(&RenderLayers::layer(ON_AIR)) {
                *tf = Transform::from_translation(world.surface_point(eye) + eye * 2.7).looking_at(world.surface_point(mid) + mid * 0.9, eye);
            }
        }
        let def = kind.def();
        let set = commands.spawn((OnSet(ON_AIR), Transform::default(), Visibility::default(), ChildOf(root))).id();
        let sun = (eye * 0.8 + mid.cross(ship).normalize_or(Vec3::Z) * 0.5 + back * 0.3).normalize();
        commands.spawn((DirectionalLight { color: def.sun, illuminance: def.light.sun_lux, shadows_enabled: false, ..default() }, RenderLayers::layer(ON_AIR), Transform::default().looking_to(-sun, sun.any_orthonormal_vector()), ChildOf(set)));
        set
    };
    full.items.retain(|t| t.what != What::Litter || kind == PlanetKind::Home);
    commands.spawn((crate::ground::GroundRoot(kind), Transform::IDENTITY, Visibility::Inherited, ChildOf(parent)));
    commands.spawn((Garden(n.laid), SceneryRoot(full), Transform::IDENTITY, Visibility::Inherited, ChildOf(parent), OnSet(layer)));
}

/// The lamp in the kitchen is on, and it is this kitchen it is on in (`sets` only moves what is drawn).
#[allow(clippy::type_complexity)]
fn lamps(mut commands: Commands, new: Query<Entity, (With<PointLight>, Without<RenderLayers>)>, up: Query<&ChildOf>, nights: Query<&Night>) {
    for n in &nights {
        for e in new.iter().filter(|e| up.iter_ancestors(*e).any(|a| a == n.ground)) {
            commands.entity(e).try_insert(RenderLayers::layer(TITLE));
        }
    }
}

fn strike(mut commands: Commands, up: Query<Entity, With<Night>>, mut rig: Query<&mut Camera, With<PlayerRig>>) {
    for e in &up {
        commands.entity(e).despawn();
        for mut c in &mut rig {
            c.is_active = true;
        }
    }
}

/// Only what the page in front of it leaves to be seen is drawn (as `title::show`).
#[allow(clippy::type_complexity)]
fn show(
    state: Res<State<AppState>>,
    nights: Query<&Night>,
    mut eyes: Query<(&mut Camera, Has<PlayerRig>, Has<AirEye>), Or<(With<StarEye>, With<GardenEye>, With<AirEye>, With<PlayerRig>)>>,
    mut seen: Query<&mut Visibility>,
) {
    let (all, stars) = match state.get() {
        AppState::MainMenu => (true, true),
        AppState::PlanetSelect | AppState::Tomes => (false, true),
        _ => (false, false),
    };
    for (mut c, game, air) in &mut eyes {
        let on = if game { false } else if air { all } else { stars };
        if c.is_active != on {
            c.is_active = on;
        }
    }
    for n in &nights {
        if let Ok(mut v) = seen.get_mut(n.ground) {
            v.set_if_neq(if all { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

/// He, in whatever is on the hook.
fn dress(mut commands: Commands, save: Res<MetaSave>, selected: Res<crate::ui::menus::Selected>, mut nights: Query<&mut Night>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    for mut n in &mut nights {
        let want = (selected.character, crate::worn::Worn::of(&save, selected.character));
        if n.him.is_some() && n.suit == want {
            continue;
        }
        if let Some(e) = n.him.take() {
            commands.entity(e).try_despawn();
        }
        let him = commands
            .spawn((crate::title::sitter(want.0, want.1, Vec2::new(-0.20, 0.42)), Puppet { face: Some(Face::Open), ..default() }, n.seat, Visibility::default(), ChildOf(n.ground)))
            .id();
        crate::milo::build(&mut commands, him, &mut meshes, &mut materials, want.0.look_in(want.1), crate::milo::Beam::Off);
        (n.him, n.suit) = (Some(him), want);
    }
}

/// What the two of him look at.
#[allow(clippy::type_complexity)]
fn watches(time: Res<Time<Real>>, mut q: Query<(&mut Turtle, Has<Viewer>), Or<(With<Friend>, With<Viewer>)>>) {
    let t = time.elapsed_secs();
    for (mut him, tv) in &mut q {
        // (he has seen it before. He would like to see it again)
        let (slow, now) = (0.5 + 0.5 * (t * 0.21).sin(), (t * 0.13).sin());
        if tv {
            (him.look, him.reach, him.tilt) = (Vec2::new(0.10 * now, 0.22 + 0.08 * slow), 0.45 + 0.35 * slow, 0.10 * (t * 0.17).sin());
        } else {
            // the Moon; and now and then whoever is telling it
            let aside = crate::garden::evening::smooth(0.72, 0.86, now);
            (him.look, him.reach, him.tilt) = (Vec2::new(0.95 * aside, 0.52 - 0.30 * aside), 0.5, 0.06 * now);
        }
    }
}

/// The lens: over the grass behind them. It breathes, and leans after whatever he points with.
#[allow(clippy::type_complexity)]
fn breathes(
    time: Res<Time<Real>>,
    state: Res<State<AppState>>,
    feel: Res<crate::ui::kit::Feel>,
    finger: Res<crate::ui::finger::Finger>,
    window: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut nights: Query<&mut Night>,
    mut lean: Local<Vec2>,
    mut places: ParamSet<(Query<&mut Transform, With<GardenEye>>, Query<&mut Transform, Or<(With<StarEye>, With<PlayerRig>)>>)>,
) {
    let Ok(mut n) = nights.single_mut() else { return };
    let dt = time.delta_secs().min(0.1);
    n.age += dt;
    let want = window.single().ok().and_then(|w| finger.pointer(w).map(|c| (c / Vec2::new(w.width().max(1.0), w.height().max(1.0)) * 2.0 - 1.0).clamp(Vec2::NEG_ONE, Vec2::ONE))).unwrap_or(Vec2::ZERO) * feel.shake.clamp(0.0, 1.0);
    let now = *lean + (want - *lean) * (1.0 - (-2.2 * dt).exp());
    *lean = now;
    let world = CurrentPlanet::from_kind(PlanetKind::Home);
    let foot = spot(0.72, 10.1);
    let up = foot;
    let to = world.surface_point(spot(0.74, 3.0)) + up * 1.50;
    let mut eye = Transform::from_translation(world.surface_point(foot) + up * (1.10 + 0.012 * (n.age * 0.5).sin())).looking_at(to, up);
    let shift = eye.rotation * Vec3::new(0.10 * now.x + 0.03 * (n.age * 0.11).sin(), -0.05 * now.y, 0.0);
    eye.translation += shift;
    for mut t in &mut places.p0() {
        *t = eye;
    }
    // the stars: from far out, looking away from everything (the sky is painted for wherever the game's
    // own camera is)
    let mut out = Transform::from_rotation(Quat::from_rotation_y(0.9) * Quat::from_rotation_x(0.35 - 0.01 * now.y) * Quat::from_rotation_y(-0.02 * now.x + 0.0009 * n.age));
    if *state.get() != AppState::MainMenu {
        out.rotation *= Quat::from_rotation_y(0.22 * (n.age * 0.011).sin());
    }
    out.translation = out.rotation * Vec3::NEG_Z * 900.0;
    for mut t in &mut places.p1() {
        *t = out;
    }
}

/// The set in the corner, once he has been Home: `television`, and somebody sitting in front of it.
pub fn television<'a>(p: &'a mut Nest, kit: &Kit, cabinet: &Cabinet, channel: &Channel, wide: f32) -> EntityCommands<'a> {
    let k = wide / tube::SET.x;
    let px = |x: f32| Val::Px(x * k);
    let mut e = p.spawn(Node { width: px(tube::SET.x), height: px(tube::SET.y), flex_shrink: 0.0, ..default() });
    e.with_children(|p| {
        p.spawn((Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, kit.picture(cabinet.picture(), Color::WHITE)));
        let (c, h) = tube::SCREEN;
        let corner = c - h + tube::SET * 0.5;
        p.spawn((MaterialNode(channel.glass.clone()), Node { position_type: PositionType::Absolute, left: px(corner.x), top: px(corner.y), width: px(h.x * 2.0), height: px(h.y * 2.0), ..default() }));
        p.spawn(Node { position_type: PositionType::Absolute, left: px(16.0), top: px(88.0), ..default() }).with_children(|p| {
            kit.tape(p, Tape::Cream, "CAMP CAM", (17.0 * k).max(13.0), -0.045);
        });
        // his name: there it is. (There he is, too)
        p.spawn((
            Node { position_type: PositionType::Absolute, left: px(62.0), top: px(334.0), width: px(222.0), padding: UiRect { left: px(12.0), right: px(14.0), top: px(6.0), bottom: px(9.0) }, align_items: AlignItems::Center, ..default() },
            kit.paper(Node::default()).1,
            Motion::tilted(0.025),
        ))
        .with_children(|p| {
            p.spawn(kit.print("NAME", (15.0 * k).max(13.0), FADED));
        });
        p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: px(88.0), top: px(216.0), width: px(232.0), height: px(199.0), ..default() }, ImageNode::new(channel.viewer.clone())));
    });
    e
}
