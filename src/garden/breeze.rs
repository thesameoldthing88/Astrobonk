//! WHAT THE WIND HAS HOLD OF: grass, leaves, washing. One material whose vertex stage lets every
//! corner give by as much as is written on it (`breeze.wgsl`), so ten thousand blades cost what one
//! piece of furniture does and nobody has to be told anything each frame.

use crate::meshkit::MeshData;
use bevy::asset::uuid_handle;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::{Shader, ShaderRef};

const SHADER: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0028");

pub fn plugin(app: &mut App) {
    crate::toon::our_shader(app, &SHADER, "garden/breeze.wgsl", include_str!("breeze.wgsl"));
    app.add_plugins((MaterialPlugin::<BreezeMaterial>::default(), MaterialPlugin::<BladeMaterial>::default())).init_resource::<Cloth>();
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct Breeze {}

impl MaterialExtension for Breeze {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub type BreezeMaterial = ExtendedMaterial<StandardMaterial, Breeze>;

/// The same for a blade of grass, which nobody draws a line round: ten thousand of them in ink are a
/// scribble, and this is the first soft thing in the whole game. (The ink reads the prepass.)
#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct Blade {}

impl MaterialExtension for Blade {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(_: &MaterialExtensionPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.vertex.shader_defs.push("BLADE".into());
        Ok(())
    }
}

pub type BladeMaterial = ExtendedMaterial<StandardMaterial, Blade>;

/// The two materials of it: what has a thickness, and blades, which have none (one sees them from
/// both sides, and they are lit from above either way).
#[derive(Resource)]
pub struct Cloth {
    pub cloth: Handle<BreezeMaterial>,
    pub grass: Handle<BladeMaterial>,
}

impl FromWorld for Cloth {
    fn from_world(world: &mut World) -> Self {
        let base = StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.9, reflectance: 0.2, ..default() };
        let blades = StandardMaterial { cull_mode: None, double_sided: false, ..base.clone() };
        let grass = world.resource_mut::<Assets<BladeMaterial>>().add(ExtendedMaterial { base: blades, extension: Blade::default() });
        let cloth = world.resource_mut::<Assets<BreezeMaterial>>().add(ExtendedMaterial { base, extension: Breeze::default() });
        Self { cloth, grass }
    }
}

/// Finished, with `give(which corner, where)` metres of give on every corner and how far behind it is.
pub fn mesh(mut m: MeshData, give: impl Fn(usize, Vec3) -> Vec2) -> Mesh {
    m.uv_since(0, give);
    m.weld();
    m.build()
}
