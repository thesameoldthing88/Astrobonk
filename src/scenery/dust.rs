//! Mars's dust storm (`events_world` owns it: where it is, who is hidden in it). What there is to
//! see of it: two torn sheets of dust going round at two speeds, one inside the other, open at the
//! top. A wall from outside, and from inside a room with walls: nothing hangs between the camera
//! and him, because it is thin wherever it is near.

use super::kit::{v3, Glow};
use crate::content::planets::PlanetKind;
use crate::events_world::DustStormVis;
use crate::sky::Painted;
use bevy::asset::{uuid_handle, RenderAssetUsages};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::{Shader, ShaderRef};
use std::f32::consts::TAU;

const DUST_SHADER: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0007");

pub struct DustPlugin;

impl Plugin for DustPlugin {
    fn build(&self, app: &mut App) {
        crate::toon::our_shader(app, &DUST_SHADER, "scenery/dust.wgsl", include_str!("dust.wgsl"));
        app.add_plugins(MaterialPlugin::<DustMaterial>::default()).add_systems(Update, raise);
    }
}

#[derive(Clone, Copy, ShaderType)]
pub struct DustUniform {
    /// Three flat tones, thin to thick; w = how much of what is behind it each step more hides.
    tones: [Vec4; 3],
    /// x = radians a second it goes round, y = how much of it has blown away, z = which sheet.
    how: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct DustMaterial {
    #[uniform(0)]
    dust: DustUniform,
    #[texture(1, dimension = "3d")]
    #[sampler(2)]
    noise: Handle<Image>,
}

impl Material for DustMaterial {
    fn fragment_shader() -> ShaderRef {
        DUST_SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// One sheet, for a storm a metre across: `wide` of that at the foot, `high` to the last rags of
/// it. The vertex paint is where it is in the storm, and how far up (0 foot, 1 top).
fn sheet(wide: f32, high: f32) -> Mesh {
    const ROUND: u32 = 48;
    const UP: u32 = 7;
    let (mut pos, mut nrm, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for j in 0..=UP {
        let t = j as f32 / UP as f32;
        // it starts well under the ground, which falls away round a world this small
        let (y, r) = (-0.42 + (high + 0.42) * t, wide * (0.97 + 0.12 * (t * 2.7).sin() - 0.22 * t * t * t));
        for i in 0..=ROUND {
            let a = i as f32 / ROUND as f32 * TAU;
            pos.push([a.cos() * r, y, a.sin() * r]);
            nrm.push([a.cos(), 0.0, a.sin()]);
            col.push([a.cos() * r, y, a.sin() * r, t]);
        }
    }
    for j in 0..UP {
        for i in 0..ROUND {
            let k = j * (ROUND + 1) + i;
            idx.extend([k, k + ROUND + 1, k + 1, k + 1, k + ROUND + 1, k + ROUND + 2]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

fn raise(
    mut commands: Commands,
    fresh: Query<Entity, Added<DustStormVis>>,
    painted: Res<Painted>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut dust: ResMut<Assets<DustMaterial>>,
) {
    for e in &fresh {
        let p = super::paints(PlanetKind::Mars);
        let tone = |hex: u32, hides: f32| v3(p.glow(hex, Glow::Steady)).extend(hides);
        let tones = [tone(0xF0BE86, 0.34), tone(0xDB9A62, 0.24), tone(0xBC7448, 0.16)];
        commands.entity(e).with_children(|c| {
            for (n, (wide, high, turn, open)) in [(1.0, 0.62, 0.055, 0.0), (0.76, 0.74, 0.092, 0.07)].into_iter().enumerate() {
                c.spawn((
                    Mesh3d(meshes.add(sheet(wide, high))),
                    MeshMaterial3d(dust.add(DustMaterial { dust: DustUniform { tones, how: Vec4::new(turn, open, n as f32, 0.0) }, noise: painted.noise.clone() })),
                    Transform::IDENTITY,
                    NotShadowCaster,
                    NotShadowReceiver,
                ));
            }
        });
    }
}
