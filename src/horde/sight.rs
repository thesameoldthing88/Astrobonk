//! Nobody stands between the lens and him. The crowd comes up from behind, which is where the
//! camera is, and a boombox's back is as good as a wall; so a big one that gets into the line from
//! the eye to him has a porthole cut in it, just as an arch has (`scenery::make_way`): it opens and
//! shuts like an iris as they pass each other (`porthole` in horde.wgsl).
//!
//! Where he stands changes with every frame, and a material that changes is uploaded again, with
//! every body that wears it looked at afresh. So this goes round the material: one small buffer
//! which all of the horde's materials hold, and which the render world writes.

use crate::player::LocalPlayer;
use bevy::asset::uuid_handle;
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::BufferUsages;
use bevy::render::renderer::RenderQueue;
use bevy::render::storage::{GpuShaderStorageBuffer, ShaderStorageBuffer};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};

/// How wide it is when it is open, a tangent: six degrees either side of his middle is all of him,
/// and of whoever stands there enough is left to see that he does, and what he is up to. (An arch
/// may lose more: it is not going to do anything.)
const WIDE: f32 = 0.105;

/// horde.wgsl's `him`: his middle, and `WIDE` (nought: nobody is to be looked for).
pub(super) const HIM: Handle<ShaderStorageBuffer> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a1006");

#[derive(Resource, Default)]
struct Sight(Vec4);

pub(super) fn plugin(app: &mut App) {
    let mut him = ShaderStorageBuffer::from(Vec4::ZERO);
    him.buffer_description.usage |= BufferUsages::COPY_DST;
    if let Err(e) = app.world_mut().resource_mut::<Assets<ShaderStorageBuffer>>().insert(&HIM, him) {
        error!("horde: nowhere to write down where he is: {e}");
    }
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render
        .init_resource::<Sight>()
        .add_systems(ExtractSchedule, look)
        .add_systems(Render, tell.in_set(RenderSystems::PrepareResources));
}

/// Only in a run: what stands about in the front of house is looked at for its own sake.
fn look(
    mut sight: ResMut<Sight>,
    state: Extract<Res<State<crate::AppState>>>,
    him: Extract<Query<(&GlobalTransform, &InheritedVisibility), With<LocalPlayer>>>,
) {
    sight.0 = match him.single() {
        Ok((at, seen)) if seen.get() && *state.get() == crate::AppState::InRun => at.translation().extend(WIDE),
        _ => Vec4::ZERO,
    };
}

fn tell(sight: Res<Sight>, buffers: Res<RenderAssets<GpuShaderStorageBuffer>>, queue: Res<RenderQueue>) {
    if let Some(him) = buffers.get(&HIM) {
        queue.write_buffer(&him.buffer, 0, &sight.0.to_array().map(f32::to_le_bytes).concat());
    }
}
