//! SETS: small stages of their own, away from the world. The title's moon, the turtle's tank,
//! the inside of the capsule, the worlds on the way home.
//!
//! A set is three things nobody else has:
//! - a **render layer** ([`TITLE`], [`TANK`], ...). Lights and cameras are given it by hand;
//!   whatever stands under an [`OnSet`] is moved onto it as it turns up, so a model built by
//!   somebody who never heard of layers (`milo::build`, `ground`, `scenery`) can be put on one.
//! - a **camera**, usually looking into a picture ([`screen`]) that some node then shows.
//! - a **look** ([`OwnLook`]): `toon` grades every camera for the world the run is on, and a
//!   kitchen on the Earth should not change colour because the last run ended on Mars.
//!
//! Presentation only: not registered in `headless.rs`.

use crate::ground::Regional;
use crate::toon::ToonInk;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::view::ColorGrading;

/// (0 is the world, `ground::SHADE_LAYER` the sun's own.)
pub const TITLE: usize = 11;
pub const TANK: usize = 12;
pub const CABIN: usize = 16;
/// The worlds on the chart: this one and one after the other, in the order of the road.
pub const WORLDS: usize = 17;
/// Where the photographs on the washing line are taken (`camp::line`).
pub const BOOTH: usize = 28;
/// The sky alone, for the title's eye that sees nothing else.
pub const HEAVENS: usize = 29;

pub struct SetsPlugin;

impl Plugin for SetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            (take_places.run_if(any_with_component::<OnSet>).before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate), hold_looks),
        );
    }
}

/// Everything that is drawn under this stands on that layer, and is never hidden for being
/// behind the world's horizon (`ground` works that out from the game's own camera, which is
/// not looking at this).
#[derive(Component)]
pub struct OnSet(pub usize);

/// (A lamp too: it shines for whoever looks at the set, and for nobody else.)
#[allow(clippy::type_complexity)]
fn take_places(
    mut commands: Commands,
    new: Query<(Entity, Has<Regional>), (Or<(With<Mesh3d>, With<PointLight>, With<SpotLight>)>, Without<RenderLayers>)>,
    up: Query<&ChildOf>,
    sets: Query<&OnSet>,
) {
    for (e, regional) in &new {
        let Some(set) = std::iter::once(e).chain(up.iter_ancestors(e)).find_map(|a| sets.get(a).ok()) else { continue };
        let mut e = commands.entity(e);
        e.insert(RenderLayers::layer(set.0));
        if regional {
            e.remove::<Regional>().insert(Visibility::Inherited);
        }
    }
}

/// A camera's own grade and ink, whatever world the run is on.
#[derive(Component, Clone, Copy)]
pub struct OwnLook {
    pub saturation: f32,
    pub exposure: f32,
    pub ink: Color,
    /// How thick the line is, in the pen's own units (`TOON_INK_PX` is 1).
    pub px: f32,
    /// Metres over which the ink gives out.
    pub fade: (f32, f32),
    /// What catches the edges: which way the light is, how strong, what colour. `None` leaves
    /// whatever `toon` worked out from the sun.
    pub rim: Option<(Vec3, f32, Color)>,
}

impl OwnLook {
    /// As a world is graded.
    pub fn of(kind: crate::content::planets::PlanetKind) -> Self {
        let l = kind.look();
        Self { saturation: l.saturation, exposure: l.exposure, ink: l.ink, px: crate::config::TOON_INK_PX, fade: (600.0, 900.0), rim: None }
    }
}

/// `toon` writes these whenever the world changes; so they are written back, last.
fn hold_looks(save: Option<Res<crate::save::MetaSave>>, mut q: Query<(&OwnLook, &mut ToonInk, &mut ColorGrading)>) {
    // (§13's thicker line is for everybody's sake, wherever the thing stands)
    let thick = if save.is_some_and(|s| s.accessibility.high_contrast) { crate::config::TOON_INK_HIGH_CONTRAST } else { 1.0 };
    for (l, mut toon, mut grade) in &mut q {
        let ink = l.ink.to_linear();
        let mut want = *toon;
        want.color = Vec4::new(ink.red, ink.green, ink.blue, 1.0);
        want.params.z = l.px * thick;
        want.fade.x = l.fade.0;
        want.fade.y = l.fade.1;
        if let Some((way, k, c)) = l.rim {
            let c = c.to_linear();
            want.rim = way.normalize_or_zero().extend(k);
            want.rim_color = Vec4::new(c.red, c.green, c.blue, 1.0);
        }
        if (want.color, want.params, want.fade, want.rim, want.rim_color) != (toon.color, toon.params, toon.fade, toon.rim, toon.rim_color) {
            *toon = want;
        }
        if grade.global.post_saturation != l.saturation || grade.global.exposure != l.exposure {
            grade.global.post_saturation = l.saturation;
            grade.global.exposure = l.exposure;
        }
    }
}

/// A picture for a camera to draw into, `w` by `h` pixels.
pub fn screen(images: &mut Assets<Image>, w: u32, h: u32) -> Handle<Image> {
    let mut image = Image::new_uninit(
        Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
        TextureDimension::D2,
        TextureFormat::Bgra8UnormSrgb,
        RenderAssetUsages::all(),
    );
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    images.add(image)
}

/// How bright a lamp has to be to light a thing `far` metres away as strongly as a sun of `lux`.
pub fn lumens(lux: f32, far: f32) -> f32 {
    lux * 4.0 * std::f32::consts::PI * far * far
}
