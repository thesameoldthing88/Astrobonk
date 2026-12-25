//! The looks of everything the rules put on a world: the plants that bite, and whatever you
//! walk up to. The simulation spawns a bare root where the thing is (`planet::grow_flora`,
//! `interact`); this hangs a model on it, on machines that have a screen.

use super::{darkmoon, mars, mesh, paints, Tins};
use crate::content::planets::FloraStyle;
use crate::gimmicks::WorldFlora;
use crate::planet::CurrentPlanet;
use bevy::prelude::*;

pub struct DressPlugin;

impl Plugin for DressPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, flora);
    }
}

/// Leaves on the plants, as children: `gimmicks::spore_visuals` swells the roots.
fn flora(mut commands: Commands, planet: Option<Res<CurrentPlanet>>, flora: Option<Res<WorldFlora>>, tins: Res<Tins>, mut meshes: ResMut<Assets<Mesh>>) {
    let (Some(planet), Some(flora)) = (planet, flora) else { return };
    if !flora.is_changed() || flora.plants.is_empty() {
        return;
    }
    let p = paints(planet.kind);
    let kinds: Vec<Handle<Mesh>> = match flora.style {
        Some(FloraStyle::Thorns) => (1..=4).map(|s| meshes.add(mesh(mars::thorns(&p, s)))).collect(),
        Some(FloraStyle::GlowShrooms) => vec![meshes.add(mesh(darkmoon::spore_cap(&p)))],
        None => return,
    };
    for (i, plant) in flora.plants.iter().enumerate() {
        if let Ok(mut e) = commands.get_entity(plant.entity) {
            e.with_child((Mesh3d(kinds[i % kinds.len()].clone()), MeshMaterial3d(tins.made.clone()), Transform::IDENTITY));
        }
    }
}
