//! The horde's faces: what every enemy looks like and how it moves its body.

use bevy::prelude::*;

mod crowd;

pub struct HordePlugin;

impl Plugin for HordePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crowd::CrowdPlugin);
    }
}
