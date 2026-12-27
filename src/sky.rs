//! The painted sky: one material on one fullscreen triangle behind the world (`sky.wgsl`).
//!
//! A third of every frame on a planet this small is sky, so it is a painting, not a backdrop:
//! gouache nebulae in a few flat steps, stars that twinkle, an atmosphere that glows along the
//! horizon and wraps the whole planet in a halo from space, a drawn sun, and whatever hangs
//! over each world. Over the Moon that is the Earth, where the turtle is, with one light left on.
//!
//! The sun is `daynight`'s, not ours: `apply_sky` turns, shrinks and hides the `SunDisc`, and
//! this reads it from there. The Earth's spin comes from the same streamed `sun_phase`, so two
//! machines look up at the same Earth. The rest (which patch of dark opens its eyes, when a star
//! falls) is each machine's own and touches nothing.
//!
//! Presentation only, and it needs a renderer: `main.rs` adds this plugin, `headless.rs` does not.

mod atlas;

pub use atlas::noise_block;

use crate::content::planets::PlanetKind;
use crate::daynight::{self, SunDisc};
use crate::planet::CurrentPlanet;
use crate::player::PlayerRig;
use crate::run::RunState;
use crate::sphere;
use bevy::asset::{uuid_handle, RenderAssetUsages};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::{Shader, ShaderRef};
use rand::Rng;

const SKY_SHADER: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0001");
const HEAVENS: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0026");

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        crate::toon::our_shader(app, &HEAVENS, "heavens.wgsl", include_str!("heavens.wgsl"));
        crate::toon::our_shader(app, &SKY_SHADER, "sky.wgsl", include_str!("sky.wgsl"));
        app.add_plugins(MaterialPlugin::<SkyMaterial>::default())
            .init_resource::<Painted>()
            .init_resource::<NorthernLights>()
            .add_systems(Startup, hang_sky)
            .add_systems(Update, drive_sky.after(daynight::apply_sky));
    }
}

/// The noise block, shared with whatever else paints from it (`ground`).
#[derive(Resource)]
pub struct Painted {
    pub noise: Handle<Image>,
}

impl FromWorld for Painted {
    fn from_world(world: &mut World) -> Self {
        Self { noise: world.resource_mut::<Assets<Image>>().add(noise_block()) }
    }
}

/// `heavens.wgsl`'s `Heaven`, field for field: all that is behind the air of a world. The sky is
/// painted with it, and so is the ice of BRRRR-9, which shows it to him upside down.
#[derive(Clone, Copy, Default, Debug, ShaderType)]
pub struct Heaven {
    pub ink: Vec4,
    pub paint: [Vec4; 3],
    pub band: Vec4,
    pub stars: Vec4,
    /// x = how much northern light there is (nought: none, ever), y = the hour, z = how far it has
    /// come down, w = how much of a blush it has.
    pub aurora: Vec4,
    pub grade: Vec4,
}

/// How far the nebulas have drifted `now` seconds into the session.
fn drift(now: f32) -> f32 {
    now * 0.0011
}

impl Heaven {
    pub fn of(kind: PlanetKind) -> Self {
        let (look, p) = (kind.look(), kind.paint());
        Self {
            ink: shown(p.ink, 0.0),
            paint: p.nebula.map(|(hex, from)| shown(hex, from)),
            band: p.band.normalize().extend(0.34),
            stars: Vec4::new(p.stars.0, p.stars.1, 0.0, 0.0),
            aurora: Vec4::ZERO,
            grade: Vec4::new(look.saturation, 2f32.powf(look.exposure), 0.0, 0.0),
        }
    }

    /// As it is now.
    pub fn now(self, now: f32, lights: Vec4) -> Self {
        Self { ink: self.ink.truncate().extend(drift(now)), aurora: lights, ..self }
    }
}

/// A colour as the screen should show it: the shader mixes them the way paint mixes and undoes the
/// grade once, at the end.
pub fn shown(hex: u32, w: f32) -> Vec4 {
    Vec4::new((hex >> 16 & 255) as f32 / 255.0, (hex >> 8 & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0, w)
}

/// `sky.wgsl`'s `Sky`, field for field.
#[derive(Clone, Copy, Default, ShaderType)]
pub struct SkyUniform {
    sun: Vec4,
    sun_disc: Vec4,
    sun_ring: Vec4,
    air: Vec4,
    air_day: Vec4,
    air_low: Vec4,
    air_dusk: Vec4,
    air_night: Vec4,
    pub deep: Heaven,
    earth: Vec4,
    earth_x: Vec4,
    earth_y: Vec4,
    earth_z: Vec4,
    earth_paint: [Vec4; 10],
    moons: [Vec4; 2],
    moon_paint: Vec4,
    eyes: [Vec4; EYES],
    gaze: [Vec4; EYES],
    eye_paint: Vec4,
    streak: [Vec4; 2],
    // an eclipse (`events::eclipse`): all of it nothing while there is none
    eclipse: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct SkyMaterial {
    #[uniform(0)]
    pub sky: SkyUniform,
    #[texture(1, dimension = "3d")]
    #[sampler(2)]
    pub noise: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    pub earth: Handle<Image>,
}

impl Material for SkyMaterial {
    fn vertex_shader() -> ShaderRef {
        SKY_SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        SKY_SHADER.into()
    }
    // never in the prepass: depth 0 is how the ink pass knows sky from world
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// The northern lights as they are just now (`Heaven::aurora`): whoever's world has them keeps this
/// (`worlds::brrrr9`), and everybody else's is nought.
#[derive(Resource, Default, Clone, Copy)]
pub struct NorthernLights(pub Vec4);

#[derive(Component)]
pub struct Sky;

fn hang_sky(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
    painted: Res<Painted>,
) {
    let mut triangle = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    triangle.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[-1.0f32, -1.0, 0.0], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0]]);
    commands.spawn((
        Sky,
        Mesh3d(meshes.add(triangle)),
        MeshMaterial3d(materials.add(SkyMaterial {
            sky: SkyUniform::default(),
            noise: painted.noise.clone(),
            earth: images.add(atlas::earth_map()),
        })),
        // its corners are the screen's, wherever the camera is
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
        Visibility::Hidden,
    ));
}

/// The part of the uniform that is the world's own paint.
fn paint_world(kind: PlanetKind) -> SkyUniform {
    let p = kind.paint();
    let c = shown;
    // sea deep, sea, shallows, forest, grass, sand, ice, cloud, night, rim
    let earth = [0x1D55B4, 0x2F86DE, 0x63D3DC, 0x3B9A5B, 0x8CCB5C, 0xF0CF86, 0xE6F3FA, 0xF6FAFC, 0x101F4C, 0xA8ECFF];
    SkyUniform {
        sun_disc: c(p.sun, p.sun_radius.to_radians()),
        sun_ring: c(p.sun_ring, f32::from(u8::from(p.eclipse))),
        air_day: c(p.air_day, p.veil),
        air_low: c(p.air_low, p.dust),
        air_dusk: c(p.air_dusk, p.dusk),
        air_night: c(p.air_night, p.haze),
        deep: Heaven::of(kind),
        earth_paint: earth.map(|hex| c(hex, 0.0)),
        moon_paint: c(p.moon, 0.0),
        eye_paint: c(p.eyes.unwrap_or(0), f32::from(u8::from(p.eyes.is_some()))),
        ..default()
    }
}

/// How many pairs of eyes can be open at once.
const EYES: usize = 4;

/// Something in the dark. Opens, looks somewhere else, notices you, and closes, sooner if you
/// look straight back at it.
#[derive(Clone, Copy, Default)]
struct Watcher {
    dir: Vec3,
    size: f32,
    tilt: f32,
    /// Seconds until it opens (negative = open for that long).
    wait: f32,
    stay: f32,
    /// Where it glances first, before it finds you.
    aside: Vec2,
    stared: f32,
}

impl Watcher {
    /// Somewhere the camera can see but is not looking: off to the side, low in the sky.
    fn settle(&mut self, cam: &GlobalTransform, wait: f32) {
        let mut rng = rand::thread_rng();
        let up = cam.translation().normalize_or(Vec3::Y);
        let fwd = cam.forward().as_vec3();
        let flat = (fwd - up * fwd.dot(up)).normalize_or(sphere::tangent_frame(up).0);
        let side = if rng.gen_bool(0.5) { 1.0 } else { -1.0 } * rng.gen_range(0.26f32..0.85);
        let out = Quat::from_axis_angle(up, side) * flat;
        let rise = rng.gen_range(-0.26f32..0.05);
        *self = Watcher {
            dir: (out * rise.cos() + up * rise.sin()).normalize(),
            size: rng.gen_range(0.007..0.017),
            tilt: rng.gen_range(-0.22..0.22),
            wait,
            stay: rng.gen_range(3.5..7.5),
            aside: Vec2::new(if rng.gen_bool(0.5) { 0.42 } else { -0.42 }, rng.gen_range(-0.05..0.12)),
            stared: 0.0,
        };
    }

    /// How far open, and where the pupils point.
    fn look(&self) -> (f32, Vec2) {
        let t = -self.wait;
        if t <= 0.0 || t >= self.stay {
            return (0.0, Vec2::ZERO);
        }
        let ramp = |from: f32, over: f32| ((t - from) / over).clamp(0.0, 1.0);
        // a slow, sleepy open; one blink as it notices; then shut
        let blink = 1.0 - (1.0 - ((t - self.stay * 0.55).abs() / 0.13).min(1.0));
        let open = ramp(0.0, 1.1) * (1.0 - ramp(self.stay - 0.22, 0.22)) * blink;
        (open, self.aside * (1.0 - ramp(self.stay * 0.55, 0.1)))
    }
}

#[derive(Default)]
pub struct SkyLife {
    /// Which world `base` was painted for.
    kind: Option<PlanetKind>,
    base: SkyUniform,
    eyes: [Watcher; EYES],
    /// A falling star: from, to, seconds in, seconds long (0 = none), wait for the next.
    star: (Vec3, Vec3, f32, f32),
    next_star: f32,
}

/// The Earth's axes over the Moon: leaning like the real one, turned so that home (`sky.wgsl`)
/// faces the crash site as each stage opens and comes round again as it ends.
fn earth_axes(earth: Vec3, phase: f32) -> [Vec3; 3] {
    let up = (Vec3::Y - earth * earth.y).normalize_or(Vec3::Z);
    let north = Quat::from_axis_angle(earth, -0.30) * (up + earth * -0.22).normalize();
    // the meridian that faces us with no spin on it
    let us = (-earth - north * north.dot(-earth)).normalize_or(Vec3::X);
    let spin = Quat::from_axis_angle(north, phase - daynight::EARTH_HOME_LON);
    let x = spin * us;
    [x, north, x.cross(north)]
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_sky(
    time: Res<Time>,
    run: Option<Res<RunState>>,
    planet: Option<Res<CurrentPlanet>>,
    disc: Query<(&Transform, &Visibility), (With<SunDisc>, Without<Sky>)>,
    cam: Query<&GlobalTransform, With<PlayerRig>>,
    mut sky: Query<(&MeshMaterial3d<SkyMaterial>, &mut Visibility), With<Sky>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
    (show, air, lights): (Res<crate::events::eclipse::Show>, Res<crate::events::Air>, Res<NorthernLights>),
    mut life: Local<SkyLife>,
) {
    let Ok((handle, mut vis)) = sky.single_mut() else { return };
    // a stage stands exactly while its sun does
    let (Some(run), Some(planet), Ok((sun, sun_vis)), Ok(cam)) = (run, planet, disc.single(), cam.single()) else {
        if *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
        return;
    };
    if *vis == Visibility::Hidden {
        *vis = Visibility::Inherited;
    }
    let dt = time.delta_secs();
    let now = time.elapsed_secs();
    if life.kind != Some(planet.kind) {
        life.kind = Some(planet.kind);
        life.base = paint_world(planet.kind);
    }
    let p = planet.kind.paint();
    let toward = sun.translation.normalize_or(Vec3::Y);
    let whole = if *sun_vis == Visibility::Hidden { 0.0 } else { sun.scale.x };

    let mut s = life.base;
    s.sun = toward.extend(whole);
    // (an event may lay a colour of its own over all of the air)
    if air.veil.w > 0.0 {
        for tone in [&mut s.air_day, &mut s.air_low, &mut s.air_dusk, &mut s.air_night] {
            *tone = tone.truncate().lerp(air.veil.truncate(), air.veil.w).extend(tone.w);
        }
    }
    // from space the air is drawn deeper than it is, or the halo would be a hair
    let away = ((cam.translation().length() - planet.radius - 12.0) / 90.0).clamp(0.0, 1.0);
    s.air = Vec4::new(planet.radius, p.air_height.lerp(p.air_height.max(4.2), away), p.air_thick, run.sun_shrink.min(0.99));
    s.deep = s.deep.now(now, lights.0);

    if daynight::has_farside(planet.kind) {
        let (earth, swell, turned) = if show.on > 0.0 { (show.earth, show.swell, show.turned) } else { (daynight::earth_dir(), 1.0, run.sun_phase) };
        s.earth = earth.extend(p.earth_radius.to_radians() * swell);
        s.eclipse = Vec4::new(show.on, show.ring, show.diamond, show.dark);
        s.deep.stars.y *= 1.0 + 0.35 * show.dark;
        let [x, y, z] = earth_axes(earth, turned);
        // the weather goes round a little faster than the ground; home's light breathes
        let breath = (now * 0.9).sin() * 0.5 + 0.5;
        s.earth_x = x.extend(run.sun_phase * 0.03);
        s.earth_y = y.extend(breath * breath);
        s.earth_z = z.extend(0.0);
    }
    if p.moon != 0 {
        // Phobos hurries, Deimos dawdles: they pass each other over a stage
        let ring = |lean: f32, a: f32, size: f32| {
            let axis = Quat::from_rotation_z(lean) * Vec3::Y;
            let from = Quat::from_rotation_z(lean) * Vec3::NEG_Z;
            (Quat::from_axis_angle(axis, a) * from).extend(size)
        };
        s.moons = [ring(0.12, 0.42 + run.sun_phase * 1.7, 0.036), ring(-0.2, -0.35 + run.sun_phase * 0.45, 0.017)];
    }

    if p.eyes.is_some() {
        let ahead = cam.forward().as_vec3();
        for (i, w) in life.eyes.iter_mut().enumerate() {
            if w.dir == Vec3::ZERO {
                w.settle(cam, 3.0 + i as f32 * 4.0);
            }
            w.wait -= dt;
            // stared at, it shuts
            let open = -w.wait;
            w.stared = if open > 0.0 && ahead.dot(w.dir) > 0.985 { w.stared + dt } else { 0.0 };
            if w.stared > 0.6 {
                w.stay = w.stay.min(open + 0.22);
            }
            if open >= w.stay {
                let wait = rand::thread_rng().gen_range(4.0..13.0);
                w.settle(cam, wait);
            }
            let (lid, look) = w.look();
            s.eyes[i] = w.dir.extend(lid * (1.0 - air.shut));
            s.gaze[i] = Vec4::new(look.x, look.y, w.size, w.tilt);
        }
    }

    if p.stars.1 > 0.0 && p.eyes.is_none() {
        life.next_star -= dt;
        if life.next_star <= 0.0 {
            let mut rng = rand::thread_rng();
            life.next_star = rng.gen_range(9.0..24.0);
            // across the part of the sky in front of the camera, never up out of the ground
            let up = cam.translation().normalize_or(Vec3::Y);
            let f = cam.forward().as_vec3();
            let r = cam.right().as_vec3();
            let from = (f + r * rng.gen_range(-0.7..0.7) + up * rng.gen_range(0.3..0.55)).normalize();
            let to = (from + r * rng.gen_range(-0.4f32..0.4) - up * rng.gen_range(0.10..0.2)).normalize();
            life.star = (from, to, 0.0, rng.gen_range(0.5..0.9));
        }
        let (from, to, ref mut t, long) = life.star;
        if long > 0.0 {
            *t += dt;
            let k = *t / long;
            if k < 1.4 {
                let head = from.lerp(to, k.min(1.0)).normalize();
                let tail = from.lerp(to, (k - 0.45).max(0.0)).normalize();
                s.streak = [head.extend((1.4 - k).min(1.0)), tail.extend(0.0)];
            }
        }
    }

    if let Some(m) = materials.get_mut(&handle.0) {
        m.sky = s;
    }
}
