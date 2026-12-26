//! WHITEOUT.
use crate::messages::Sfx;
use bevy::prelude::*;

const HOLDS: (f32, f32) = (3.5, 7.5);

pub fn spellbound(age: f32) -> bool {
    (HOLDS.0..HOLDS.1).contains(&age)
}
pub fn still(_age: f32) -> f32 {
    0.0
}
pub fn hiss(_age: f32) -> f32 {
    0.0
}
pub const HEARD: [(f32, Sfx); 1] = [(3.3, Sfx::OneFinger)];

#[derive(Resource, Default)]
pub struct Parade {
    gaze: Option<Vec3>,
}

impl Parade {
    pub fn gaze(&self) -> Option<Vec3> {
        self.gaze
    }
}

pub fn register(_app: &mut App) {}
pub fn register_looks(app: &mut App) {
    app.init_resource::<Parade>();
}
pub fn self_check() -> Result<(), String> {
    Ok(())
}
