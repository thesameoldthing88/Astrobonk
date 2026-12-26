//! `--dev --ghosts`: is anybody drawn who is not there?
//!
//! The renderer keeps what it drew last frame and touches only what has changed. If it is not told
//! that somebody has gone, it goes on drawing his mesh under his number, the next to arrive is given
//! that number, and there is a grey spike the size of a bridge where his body meets the other's
//! shape. That is one film in ten, and gone in the next, so this does not wait to see it: every frame
//! it asks every draw that was kept whether he is still there, whether that is his mesh, and whether
//! that is his number (`GHOST ...` in the log, once for each).
//!
//! So far it has caught one: a part whose `Mesh3d` is taken off has to lose its `MeshMaterial3d`
//! with it.

use bevy::asset::UntypedAssetId;
use bevy::core_pipeline::core_3d::{AlphaMask3d, Opaque3d};
use bevy::core_pipeline::prepass::{AlphaMask3dPrepass, Opaque3dPrepass};
use bevy::pbr::{MeshInputUniform, MeshUniform, RenderMeshInstances, Shadow};
use bevy::prelude::*;
use bevy::render::batching::gpu_preprocessing::BatchedInstanceBuffers;
use bevy::render::mesh::allocator::MeshAllocator;
use bevy::render::render_phase::{BinnedPhaseItem, ViewBinnedRenderPhases};
use bevy::render::sync_world::MainEntity;
use bevy::render::{Render, RenderApp, RenderSystems};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

pub struct GhostPlugin;

impl Plugin for GhostPlugin {
    fn build(&self, app: &mut App) {
        if !crate::dev_flag("--ghosts") {
            return;
        }
        app.add_systems(Last, (measure, name_them).chain());
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, look.in_set(RenderSystems::PrepareBindGroups));
        }
        info!("GHOST hunt is on");
    }
}

/// Whoever has been caught, for the world itself to say who that is.
static CAUGHT: Mutex<Vec<(Entity, UntypedAssetId, String)>> = Mutex::new(Vec::new());

/// What every mesh looks like, taken down before its corners go to the renderer.
#[derive(Resource, Default)]
struct Looks(HashMap<UntypedAssetId, String>);

fn measure(mut commands: Commands, mut said: MessageReader<AssetEvent<Mesh>>, meshes: Res<Assets<Mesh>>, looks: Option<ResMut<Looks>>) {
    let Some(mut looks) = looks else {
        commands.init_resource::<Looks>();
        return;
    };
    for m in said.read() {
        let (AssetEvent::Added { id } | AssetEvent::Modified { id }) = m else { continue };
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(at)) = meshes.get(*id).and_then(|m| m.try_attribute_option(Mesh::ATTRIBUTE_POSITION).ok().flatten()) else { continue };
        let (lo, hi) = at.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(Vec3::from(*p)), h.max(Vec3::from(*p))));
        looks.0.insert(id.untyped(), if at.is_empty() { "an empty mesh".into() } else { format!("{} corners, {:.2} m", at.len(), hi - lo) });
    }
}

#[allow(clippy::type_complexity)]
fn name_them(looks: Option<Res<Looks>>, who: Query<(Option<&crate::enemies::Enemy>, Has<crate::milo::MiloPart>, Has<Mesh3d>)>) {
    for (e, mesh, what) in CAUGHT.lock().unwrap().drain(..) {
        let look = looks.as_ref().and_then(|l| l.0.get(&mesh).cloned()).unwrap_or_else(|| "a mesh nobody has measured".into());
        let name = match who.get(e) {
            Ok((Some(enemy), ..)) => format!("{:?}", enemy.kind),
            Ok((_, true, has)) => format!("a part of Milo's{}", if has { "" } else { ", with no mesh on" }),
            Ok((.., has)) => if has { "something" } else { "something with no mesh on" }.into(),
            Err(_) => "gone from the world".into(),
        };
        warn!("GHOST {e:?} ({name}): {what}; {look}");
    }
}

/// Says a thing once for each body, and does not go on for ever.
#[derive(Default)]
struct Told(HashSet<(&'static str, Entity)>);

impl Told {
    fn say(&mut self, sort: &'static str, who: Entity, mesh: UntypedAssetId, what: impl FnOnce() -> String) {
        if self.0.len() < 200 && self.0.insert((sort, who)) {
            CAUGHT.lock().unwrap().push((who, mesh, what()));
        }
    }
}

fn kept<P: BinnedPhaseItem>(pass: &str, phases: &ViewBinnedRenderPhases<P>, men: &RenderMeshInstances, mesh_of: impl Fn(&P::BinKey) -> UntypedAssetId, told: &mut Told) {
    for phase in phases.0.values() {
        let sets = phase.multidrawable_meshes.values().flatten();
        for (bin, who) in sets.chain(phase.batchable_meshes.iter().map(|((_, bin), who)| (bin, who))) {
            let mesh = mesh_of(bin);
            for (e, number) in who.entities() {
                match men.render_mesh_queue_data(MainEntity::from(**e)) {
                    None => told.say("gone", **e, mesh, || format!("{pass} still draws him, as number {}", **number)),
                    Some(man) if man.current_uniform_index != *number => told.say("number", **e, mesh, || format!("{pass} takes him for number {}, he is {}", **number, *man.current_uniform_index)),
                    Some(man) if man.mesh_asset_id.untyped() != mesh => told.say("mesh", **e, mesh, || format!("{pass} draws a mesh he no longer wears")),
                    _ => {}
                }
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn look(
    men: Res<RenderMeshInstances>,
    shelves: Res<MeshAllocator>,
    numbers: Res<BatchedInstanceBuffers<MeshUniform, MeshInputUniform>>,
    (opaque, mask, deep, deep_mask, shade): (
        Res<ViewBinnedRenderPhases<Opaque3d>>,
        Res<ViewBinnedRenderPhases<AlphaMask3d>>,
        Res<ViewBinnedRenderPhases<Opaque3dPrepass>>,
        Res<ViewBinnedRenderPhases<AlphaMask3dPrepass>>,
        Res<ViewBinnedRenderPhases<Shadow>>,
    ),
    mut told: Local<Told>,
) {
    kept("the opaque pass", &opaque, &men, |b| b.asset_id, &mut told);
    kept("the cut-out pass", &mask, &men, |b| b.asset_id, &mut told);
    kept("the depth pass", &deep, &men, |b| b.asset_id, &mut told);
    kept("the cut-out depth pass", &deep_mask, &men, |b| b.asset_id, &mut told);
    kept("the shadow pass", &shade, &men, |b| b.asset_id, &mut told);
    let RenderMeshInstances::GpuBuilding(all) = &*men else { return };
    let mut taken: HashMap<u32, Entity> = HashMap::with_capacity(all.len());
    for (e, man) in all.iter() {
        let (id, n, mesh) = (**e, man.current_uniform_index.get(), man.mesh_asset_id);
        if let Some(other) = taken.insert(n, id) {
            told.say("twice", id, mesh.untyped(), || format!("number {n} is {other:?}'s as well"));
        }
        let reads = numbers.current_input_buffer.get_unchecked(n).first_vertex_index;
        if let Some(lies) = shelves.mesh_vertex_slice(&mesh).map(|s| s.range).filter(|r| r.start != reads) {
            told.say("place", id, mesh.untyped(), || format!("he reads his corners from {reads}, and they lie at {lies:?}"));
        }
    }
}
