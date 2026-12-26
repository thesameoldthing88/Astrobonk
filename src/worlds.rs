//! THE WORLDS, small enough to pin on a page: each of them as it is (`ground`, `scenery`), turning
//! under its own sun, seen by its own camera into its own picture. The way home is drawn round
//! them by `ui/route.rs`.
//!
//! They are laid one at a time while he is choosing what to wear, because the chart is next and
//! nothing much is moving in there (or when the chart opens, if he never went that way), and
//! kept until a run starts; their cameras look only while the page is open. Only the ones he has
//! met: the rest are a shape in front of the stars, and nobody has to build a world for that. A picture has
//! nothing behind the world in it, so that what is standing on the edge of it still stands
//! against the stars.
//!
//! Presentation only: not registered in `headless.rs`.
//!
//! And below it, a file each, the worlds that have one of their own: everything such a world is, for
//! the shared tables to ask (`content::planets`, `content::enemies`, `relief`, `scenery`, `ground`).
//! Those are data and rules, and every machine has them.

pub mod brrrr9;
pub mod camp;
pub mod home;
pub mod pebble;

use crate::content::journey;
use crate::content::planets::PlanetKind;
use crate::planet::CurrentPlanet;
use crate::save::MetaSave;
use crate::scenery::plan::{plan, What};
use crate::scenery::SceneryRoot;
use crate::sets::{screen, OnSet, OwnLook, WORLDS};
use crate::sky::SkyMaterial;
use crate::AppState;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::RenderTarget;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::view::Hdr;
use std::f32::consts::TAU;

pub struct WorldsPlugin;

impl Plugin for WorldsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Globes>()
            .add_systems(OnEnter(AppState::InRun), strike)
            .add_systems(OnExit(AppState::CharSelect), leave_off)
            .add_systems(OnExit(AppState::PlanetSelect), leave_off)
            .add_systems(Update, (raise.run_if(wanted), look).chain())
            .add_systems(PostUpdate, same_sky.run_if(in_state(AppState::PlanetSelect)));
    }
}

/// One for every stop of the road, the garden included.
const N: usize = journey::HOME + 1;
/// Pixels across a picture.
const PICTURE: u32 = 460;
/// How much more than the world itself is in the picture: room for what stands on it.
pub const ROOM: f32 = 1.27;
/// The picture's angle, top to bottom.
const FOV: f32 = 17.0;
/// Seconds to go round once.
const ROUND: f32 = 84.0;

#[derive(Resource)]
pub struct Globes {
    pub pictures: [Handle<Image>; N],
    /// Pointed at: it goes round faster while it is.
    pub eager: [bool; N],
    /// Which one is being laid. `N` when they all stand.
    laid: usize,
    /// Frames for which the sky may still think it is over one of them.
    busy: u8,
    turned: [f32; N],
    rush: [f32; N],
}

/// Whether he has met it: he can set out for it, or has been there.
pub fn met(save: &MetaSave, i: usize) -> bool {
    let world = journey::stop(i).world;
    if i == journey::HOME { save.counters.way_is_open() } else { save.is_open(world) }
}

impl FromWorld for Globes {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        Self { pictures: std::array::from_fn(|_| screen(&mut images, PICTURE, PICTURE)), eager: [false; N], laid: 0, busy: 0, turned: [0.0; N], rush: [1.0; N] }
    }
}

#[derive(Component)]
struct Globe;
#[derive(Component)]
struct Furniture(usize);
/// The camera, and the sun that goes with it.
#[derive(Component)]
struct Eye(usize);
#[derive(Component)]
struct Sun(usize);

/// Is it time to lay them?
fn wanted(state: Res<State<AppState>>, selected: Res<crate::ui::menus::Selected>, role: Res<crate::net::NetRole>, mut here: Local<(Option<AppState>, u32, f32)>, time: Res<Time<Real>>) -> bool {
    let now = *state.get();
    if here.0 != Some(now) {
        *here = (Some(now), 0, 0.0);
    }
    here.1 += 1;
    here.2 += time.delta_secs().min(0.1);
    match now {
        // (once the sky over the page has been seen as it is)
        AppState::PlanetSelect => here.1 > 2,
        // once he has landed in the first suit; and not for a way that does not go by the chart
        AppState::CharSelect => here.2 > 1.4 && !selected.joining && !selected.daily && *role != crate::net::NetRole::Client,
        _ => false,
    }
}

/// Somebody left while they were being laid. One without its furniture would be furnished as
/// whatever world comes next.
fn leave_off(mut commands: Commands, g: Res<Globes>, up: Query<(&ChildOf, Has<Children>), With<Furniture>>) {
    if g.laid >= N {
        return;
    }
    for (globe, furnished) in &up {
        if !furnished {
            commands.entity(globe.parent()).despawn();
        }
    }
    commands.insert_resource(CurrentPlanet::from_kind(PlanetKind::Moon));
}

/// The sky behind the page is the one over where he is, whichever world is being laid.
fn same_sky(mut g: ResMut<Globes>, mut skies: ResMut<Assets<SkyMaterial>>, mut was: Local<Option<SkyMaterial>>) {
    let g = g.bypass_change_detection();
    if g.busy == 0 {
        *was = skies.iter().next().map(|(_, s)| s.clone());
        return;
    }
    g.busy -= 1;
    if let Some(was) = &*was {
        for (_, s) in skies.iter_mut() {
            *s = was.clone();
        }
    }
}

/// One at a time, because whoever bakes the furniture asks which world it is: always the first one he
/// has met that is not standing there yet (they can become more while he looks).
fn raise(mut commands: Commands, mut g: ResMut<Globes>, save: Res<MetaSave>, up: Query<(&Furniture, Has<Children>)>) {
    let stands = |i: usize| up.iter().any(|(f, furnished)| f.0 == i && furnished);
    let i = (0..N).find(|i| met(&save, *i) && !stands(*i)).unwrap_or(N);
    if g.laid != i {
        g.laid = i;
        // (after the last, the one everybody thinks we are on)
        commands.insert_resource(CurrentPlanet::from_kind(if i < N { journey::stop(i).world } else { PlanetKind::Moon }));
    }
    if i >= N {
        return;
    }
    g.busy = 3;
    let kind = journey::stop(i).world;
    if up.iter().all(|(f, _)| f.0 != i) {
        let world = CurrentPlanet::from_kind(kind);
        commands.insert_resource(CurrentPlanet::from_kind(kind));
        commands.insert_resource(crate::techs::GrindLines::default());
        let def = kind.def();
        let layer = RenderLayers::layer(WORLDS + i);
        let spines = world.terrain.ridge_spines(world.radius);
        let mut full = plan(kind, &world.terrain, world.radius, &spines, 11);
        // (what is too small to make out would only be grit in the picture)
        full.items.retain(|t| !matches!(t.what, What::Debris | What::GolfTee | What::GolfPin | What::SmallBones | What::LostHelmet | What::Litter));
        full.trails.clear();
        commands.spawn((Globe, OnSet(WORLDS + i), Transform::default(), Visibility::default())).with_children(|p| {
            p.spawn((crate::ground::GroundRoot(kind), Transform::IDENTITY, Visibility::Inherited));
            p.spawn((Furniture(i), SceneryRoot(full), Transform::IDENTITY, Visibility::Inherited));
            p.spawn((
                Sun(i),
                DirectionalLight { color: def.sun, illuminance: def.light.sun_lux * 1.1, shadows_enabled: false, ..default() },
                layer.clone(),
                Transform::default(),
            ));
            p.spawn((
                Eye(i),
                Camera3d::default(),
                Camera { order: -10 + i as isize, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
                RenderTarget::Image(g.pictures[i].clone().into()),
                Hdr,
                Tonemapping::AcesFitted,
                Projection::from(PerspectiveProjection { fov: FOV.to_radians(), near: 1.0, far: 4000.0, ..default() }),
                crate::toon::camera_bundle(),
                AmbientLight { color: def.light.ambient_day_color, brightness: def.light.ambient_day * 0.8, ..default() },
                OwnLook { px: crate::config::TOON_INK_PX * 1.5, ..OwnLook::of(kind) },
                layer,
                Transform::default(),
            ));
        });
    }
}

fn strike(mut commands: Commands, mut g: ResMut<Globes>, up: Query<Entity, With<Globe>>) {
    for e in &up {
        commands.entity(e).despawn();
    }
    g.laid = 0;
}

fn look(
    time: Res<Time<Real>>,
    state: Res<State<AppState>>,
    mut g: ResMut<Globes>,
    mut eyes: Query<(&Eye, &mut Camera, &mut Transform, &mut OwnLook), Without<Sun>>,
    mut suns: Query<(&Sun, &mut Transform), Without<Eye>>,
) {
    if eyes.is_empty() {
        return;
    }
    let open = *state.get() == AppState::PlanetSelect;
    let dt = time.delta_secs().min(0.1);
    let g = g.bypass_change_detection();
    for (eye, mut cam, mut tf, mut look) in &mut eyes {
        if cam.is_active != open {
            cam.is_active = open;
        }
        if !open {
            continue;
        }
        let (i, kind) = (eye.0, journey::stop(eye.0).world);
        let want = if g.eager[i] { 5.0 } else { 1.0 };
        g.rush[i] += (want - g.rush[i]) * (1.0 - (-3.0 * dt).exp());
        g.turned[i] += dt / ROUND * TAU * g.rush[i];
        let world = CurrentPlanet::from_kind(kind);
        // its good side first, and its axis a little crooked, like everything
        let face = world.terrain.relief.face;
        let axis = (face.1 + face.0.cross(face.1) * 0.22 + face.0 * 0.12).normalize_or(Vec3::Y);
        let from = Quat::from_axis_angle(axis, g.turned[i] - 0.35) * (face.0 + axis * 0.10).normalize_or(Vec3::Z);
        let far = world.radius * ROOM / (FOV * 0.5).to_radians().tan();
        *tf = Transform::from_translation(from * far).looking_at(Vec3::ZERO, axis);
        let sun = tf.rotation * Vec3::new(-0.66, 0.56, 0.50).normalize();
        look.rim = Some((sun, crate::config::TOON_RIM_STRENGTH, kind.def().sun));
        for (s, mut t) in &mut suns {
            if s.0 == i {
                *t = Transform::default().looking_to(-sun, axis);
            }
        }
    }
}
