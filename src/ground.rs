//! The ground you see, and only the ground: `relief` decides its shape, this draws it.
//!
//! The planet's skin is eighty patches, cut fine only where the ground bends (`ground/bake.rs`),
//! so the ones over the horizon cost nothing. (The night side still has to be dark, so a plain
//! ball just under the lowest ground stands in for them where only the sun can see it.) The paint is `ground.wgsl`, an extension of the
//! standard material: it decides colour and glow, and the light on it stays the toon light, so
//! shadows, the flashlight's cone and the ink treat the ground like everything else.
//!
//! Presentation only, windowed only (`main.rs`): `spawn_stage` leaves a `GroundRoot`, and a
//! machine with a renderer lays the skin on it. Making one world's takes a noticeable moment,
//! so all of them are made on a side thread as the game starts and kept for the session.

mod bake;

use crate::content::planets::PlanetKind;
use crate::planet::CurrentPlanet;
use crate::player::PlayerRig;
use crate::sky::Painted;
use bake::{Land, CRUST_SIZE, LAMP_SIZE, PAINT_SIZE};
use bevy::asset::{uuid_handle, RenderAssetUsages};
use bevy::camera::visibility::RenderLayers;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};
use bevy::shader::{Shader, ShaderRef};
use std::sync::OnceLock;

const GROUND_SHADER: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0002");
/// The light of the front door, for every shader that draws a ground.
const DOOR_SHADER: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0125");

pub struct GroundPlugin;

impl Plugin for GroundPlugin {
    fn build(&self, app: &mut App) {
        crate::toon::our_shader(app, &DOOR_SHADER, "ground/door.wgsl", include_str!("ground/door.wgsl"));
        crate::toon::our_shader(app, &GROUND_SHADER, "ground.wgsl", include_str!("ground.wgsl"));
        app.add_plugins(MaterialPlugin::<GroundMaterial>::default())
            .init_resource::<Laid>()
            .init_resource::<Lamps>()
            .add_systems(Startup, warm_up)
            .add_systems(Update, (lay_ground, light_the_lamps).chain())
            .add_systems(PostUpdate, over_the_horizon.after(crate::player::camera_rig).after(crate::photo::Posing).before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate));
    }
}

/// Where `spawn_stage` wants the ground; whoever can draw it hangs it here.
#[derive(Component)]
pub struct GroundRoot(pub PlanetKind);

/// A drawn piece of the world, and how far round the planet it reaches: hidden while it is all
/// behind the horizon. `tall` = metres it stands over the ground.
#[derive(Component)]
pub struct Regional {
    pub mid: Vec3,
    pub reach: f32,
    pub tall: f32,
}

/// A light standing on the ground of this stage. Its light is painted into the ground, not laid
/// over it: whatever is laid over ground this broken, the ground comes up through.
#[derive(Clone, Copy)]
pub struct Lamp {
    /// The spot right under it.
    pub dir: Vec3,
    /// Metres from there to where its light ends.
    pub reach: f32,
    pub whose: Flame,
}

#[derive(Clone, Copy)]
pub enum Flame {
    /// Somebody's lantern.
    Lantern = 0,
    /// What glows under a big mushroom's hat.
    Fungus = 1,
}

/// Every lamp of this stage (`scenery::furnish` puts them up).
#[derive(Resource, Default)]
pub struct Lamps(pub Vec<Lamp>);

/// The render layer of things that throw a shadow and are never drawn. The sun looks at it; no
/// camera does.
pub const SHADE_LAYER: usize = 7;

/// Room for the plates of the crust (`Relief::plates`; the shader has the same number, and a map
/// of them has one byte each).
const PLATES: usize = 192;

#[derive(Clone, Copy, ShaderType)]
pub struct GroundUniform {
    tones: [Vec4; 4],
    lip: Vec4,
    pit: Vec4,
    glow: Vec4,
    world: Vec4,
    /// xyz = a plate's middle; the first one's w = `Relief::seam_scale` (0 = a whole crust).
    plates: [Vec4; PLATES],
    /// What it has been told of the spore bloom that is on; all nought if there is none.
    pub bloom: crate::events::bloom::looks::Told,
    /// The door on it: its lamp's light, what falls out of it, and the bell going round (`door`).
    pub door: crate::door::look::OnTheGround,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
#[bind_group_data(Stuff)]
pub struct GroundPaint {
    #[uniform(100)]
    pub ground: GroundUniform,
    #[texture(101, dimension = "3d")]
    #[sampler(102)]
    pub noise: Handle<Image>,
    #[texture(103, dimension = "cube")]
    #[sampler(104)]
    pub paint: Handle<Image>,
    // (read with the paint's sampler: a GPU that keeps to the rules has only sixteen)
    #[texture(105, dimension = "cube")]
    pub lamps: Handle<Image>,
    #[texture(106, dimension = "cube")]
    pub crust: Handle<Image>,
}

/// What a world is made of, as far as that needs a shader of its own: earth, or glass
/// (`worlds::pebble::glass`), of which nothing lies on the surface.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Stuff {
    glass: bool,
}

impl From<&GroundPaint> for Stuff {
    fn from(paint: &GroundPaint) -> Self {
        Self { glass: paint.ground.world.y == hand(PlanetKind::Pebble) }
    }
}

impl MaterialExtension for GroundPaint {
    fn specialize(_: &MaterialExtensionPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(f) = descriptor.fragment.as_mut().filter(|_| key.bind_group_data.glass) {
            f.shader = crate::worlds::pebble::glass::MARBLE_SHADER;
        }
        Ok(())
    }
    fn fragment_shader() -> ShaderRef {
        GROUND_SHADER.into()
    }
    // the ink has to know the ground from what stands on it
    fn prepass_fragment_shader() -> ShaderRef {
        GROUND_SHADER.into()
    }
}

pub type GroundMaterial = ExtendedMaterial<StandardMaterial, GroundPaint>;

fn slot(kind: PlanetKind) -> usize {
    PlanetKind::ALL.iter().position(|k| *k == kind).unwrap_or(0)
}

/// Whose hand paints it (`ground.wgsl`): the first three have one each, the camp is a piece of the
/// Moon, and the rest are flat tones with an edge to them until somebody gives them more.
fn hand(kind: PlanetKind) -> f32 {
    slot(if kind == PlanetKind::Camp { PlanetKind::Moon } else { kind }) as f32
}

/// One world's ground, made the first time anyone asks (on whichever thread that is).
fn land(kind: PlanetKind) -> &'static Land {
    static LANDS: [OnceLock<Land>; PlanetKind::ALL.len()] = [const { OnceLock::new() }; PlanetKind::ALL.len()];
    LANDS[slot(kind)].get_or_init(|| bake::bake(kind, &CurrentPlanet::from_kind(kind).terrain))
}

fn warm_up() {
    std::thread::spawn(|| {
        for kind in PlanetKind::ALL {
            land(kind);
        }
    });
}

/// The drawable half of each world's ground, once it has been handed to the renderer.
#[derive(Resource, Default)]
pub struct Laid([Option<(Vec<(Handle<Mesh>, Vec3, f32)>, Handle<GroundMaterial>)>; PlanetKind::ALL.len()]);

impl Laid {
    /// What this world's ground is painted with, if it has been laid.
    pub fn paint(&self, kind: PlanetKind) -> Option<&Handle<GroundMaterial>> {
        self.0[slot(kind)].as_ref().map(|(_, paint)| paint)
    }
}

fn lay_ground(
    mut commands: Commands,
    fresh: Query<(Entity, &GroundRoot), Added<GroundRoot>>,
    mut laid: ResMut<Laid>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<GroundMaterial>>,
    painted: Res<Painted>,
) {
    for (root, GroundRoot(kind)) in &fresh {
        let (patches, material) = laid.0[slot(*kind)].get_or_insert_with(|| {
            let land = land(*kind);
            let patches = land
                .skin
                .iter()
                .map(|p| {
                    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p.pos.clone())
                        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, p.nrm.clone())
                        .with_inserted_indices(Indices::U32(p.idx.clone()));
                    (meshes.add(mesh), p.mid, p.reach)
                })
                .collect();
            let dark = images.add(cube(1, TextureFormat::Rg8Unorm, 1, vec![0; 12]));
            let crust = images.add(match land.crust.is_empty() {
                true => cube(1, TextureFormat::Rgba8Unorm, 1, vec![0; 24]),
                false => cube(CRUST_SIZE as u32, TextureFormat::Rgba8Unorm, 1, land.crust.clone()),
            });
            (patches, materials.add(material(*kind, [images.add(paint_map(land)), painted.noise.clone(), dark, crust])))
        });
        for (mesh, mid, reach) in patches.iter() {
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::IDENTITY,
                Regional { mid: *mid, reach: *reach, tall: 6.0 },
                ChildOf(root),
            ));
        }
        // the planet's own shadow
        commands.spawn((
            Mesh3d(meshes.add(ballast(*kind))),
            MeshMaterial3d(material.clone()),
            Transform::IDENTITY,
            RenderLayers::layer(SHADE_LAYER),
            ChildOf(root),
        ));
        // ...and what goes past the sun in an eclipse, rolled up until then
        if kind.def().has_earthrise {
            commands.spawn((
                crate::events::eclipse::Blind,
                Mesh3d(meshes.add(blind())),
                MeshMaterial3d(material.clone()),
                Transform::IDENTITY,
                Visibility::Hidden,
                RenderLayers::layer(SHADE_LAYER),
                ChildOf(root),
            ));
        }
    }
}

/// A slab with straight edges, `events::eclipse::BLIND` across, flat to the sun.
fn blind() -> Mesh {
    let h = Vec3::new(crate::events::eclipse::BLIND * 0.5, 0.5, crate::events::eclipse::BLIND * 0.5);
    let (mut pos, mut nrm, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for n in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z] {
        let a = n.any_orthonormal_vector();
        let b = n.cross(a);
        let first = pos.len() as u32;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            pos.push(((n + a * x + b * y) * h).to_array());
            nrm.push(n.to_array());
        }
        idx.extend([0u32, 1, 2, 0, 2, 3].map(|i| first + i));
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_indices(Indices::U32(idx))
}

/// A ball a hand's breadth under the deepest place on the world.
fn ballast(kind: PlanetKind) -> Mesh {
    let planet = CurrentPlanet::from_kind(kind);
    let deep = crate::sphere::fib_sphere(6000).map(|d| planet.surface(d)).fold(planet.radius, f32::min) - 0.6;
    let (v, idx) = crate::meshkit::icosphere(3);
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, v.iter().map(|d| (*d * deep).to_array()).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, v.iter().map(|d| d.to_array()).collect::<Vec<_>>())
        .with_inserted_indices(Indices::U32(idx))
}

/// Paint this stage's lamplight into its ground, once both are there.
fn light_the_lamps(
    planet: Option<Res<CurrentPlanet>>,
    lamps: Res<Lamps>,
    laid: Res<Laid>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<GroundMaterial>>,
    mut due: Local<bool>,
) {
    *due |= lamps.is_changed();
    let Some(planet) = planet else { return };
    let Some((_, ground)) = laid.0[slot(planet.kind)].as_ref().filter(|_| *due) else { return };
    let Some(paint) = materials.get_mut(ground) else { return };
    *due = false;
    paint.extension.lamps = images.add(match lamps.0.is_empty() {
        true => cube(1, TextureFormat::Rg8Unorm, 1, vec![0; 12]),
        false => cube(LAMP_SIZE as u32, TextureFormat::Rg8Unorm, 1, bake::lamplight(&lamps.0, planet.radius)),
    });
}

fn paint_map(land: &Land) -> Image {
    let n = PAINT_SIZE as u32;
    cube(n, TextureFormat::Rgba8Unorm, n.ilog2() + 1, land.paint.clone())
}

/// Six faces of a picture all the way round the world, `n` texels to a side.
fn cube(n: u32, format: TextureFormat, mips: u32, data: Vec<u8>) -> Image {
    let mut image = Image::new_uninit(
        Extent3d { width: n, height: n, depth_or_array_layers: 6 },
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = mips;
    image.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

fn material(kind: PlanetKind, [paint, noise, lamps, crust]: [Handle<Image>; 4]) -> GroundMaterial {
    let g = kind.ground_paint();
    let relief = CurrentPlanet::from_kind(kind).terrain.relief;
    debug_assert!(relief.plates().len() <= PLATES);
    let mut plates = [Vec4::ZERO; PLATES];
    for (slot, at) in plates.iter_mut().zip(relief.plates()) {
        *slot = at.extend(relief.seam_scale());
    }
    if kind == PlanetKind::Pebble {
        crate::worlds::pebble::glass::tell(&mut plates);
    }
    let c = |hex: u32, w: f32| {
        let l = Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8).to_linear();
        Vec4::new(l.red, l.green, l.blue, w)
    };
    ExtendedMaterial {
        base: StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, reflectance: 0.4, ..default() },
        extension: GroundPaint {
            ground: GroundUniform {
                tones: g.tones.map(|(hex, from)| c(hex, from)),
                lip: c(g.lip, 0.0),
                pit: c(g.pit, 0.0),
                glow: c(g.glow.0, g.glow.1),
                world: Vec4::new(kind.def().radius, hand(kind), g.wet, kind.look().night_ground),
                plates,
                bloom: default(),
                door: default(),
            },
            noise,
            paint,
            lamps,
            crust,
        },
    }
}

/// How far (radians) round the planet something `tall` metres high can still show its head to
/// an eye at `eye` metres from the core. `low` = the lowest ground between them.
pub fn seen_from(eye: f32, radius: f32, tall: f32) -> f32 {
    let low = radius - 3.0;
    (low / eye.max(low + 0.1)).acos() + (low / (radius + tall)).acos()
}

/// Hide what is behind the planet. The world is so small that this is nearly everything.
fn over_the_horizon(planet: Option<Res<CurrentPlanet>>, cam: Query<&Transform, With<PlayerRig>>, mut q: Query<(&Regional, &mut Visibility)>) {
    let (Some(planet), Ok(cam)) = (planet, cam.single()) else { return };
    let eye = cam.translation.length();
    let up = cam.translation.normalize_or(Vec3::Y);
    for (r, mut vis) in &mut q {
        // a little past the horizon, so what stands there can still throw a shadow back over it
        let show = up.angle_between(r.mid) < r.reach + seen_from(eye, planet.radius, r.tall) + 0.10;
        let want = if show { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
    }
}
