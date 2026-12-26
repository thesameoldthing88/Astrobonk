//! What PEBBLE is made of, for whoever has a screen: a marble, and all the other marbles.
//!
//! The ground of every world is one material (`ground.rs`) with a shader of its own for this one
//! (`marble.wgsl`), because nothing of it lies on the surface: two ribbons of colour are wound from
//! pole to pole INSIDE the glass, and slide over each other as he walks. It is told what it needs in
//! the places where the Dark Moon keeps the plates of its crust (`tell`).
//!
//! The same glass (`glass.wgsl`), in a ball of any size, is a material by itself (`BallMaterial`):
//! the ones that hang in the sky, the ones that lie about, and whatever the Hand flicks.
//!
//! And the sky itself turns, once in this game: when somebody holds the marble up to the light and
//! has a look at it from all sides (`Turned`).

use crate::content::planets::PlanetKind;
use crate::ground::GroundRoot;
use crate::meshkit::MeshData;
use crate::planet::{CurrentPlanet, StageScoped};
use crate::scenery::kit::{rgb, v3, Paints};
use crate::scenery::paints;
use crate::scenery::plan::Item;
use crate::sphere::tangent_frame;
use bevy::asset::uuid_handle;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::{Shader, ShaderRef};

/// The ground's own shader on this world (`ground.rs` puts it in the place of its own).
pub const MARBLE_SHADER: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0024");
const BALL_SHADER: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0025");
/// (a module the two of them share, and nobody draws by itself)
const GLASS_SHADER: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0124");

pub fn plugin(app: &mut App) {
    crate::toon::our_shader(app, &GLASS_SHADER, "worlds/pebble/glass.wgsl", include_str!("glass.wgsl"));
    crate::toon::our_shader(app, &MARBLE_SHADER, "worlds/pebble/marble.wgsl", include_str!("marble.wgsl"));
    crate::toon::our_shader(app, &BALL_SHADER, "worlds/pebble/ball.wgsl", include_str!("ball.wgsl"));
    app.add_plugins(MaterialPlugin::<BallMaterial>::default())
        .init_resource::<Marbles>()
        .init_resource::<Turned>()
        .add_systems(Update, (hang, roll).chain());
}

// ------------------------------------------------------------------------------ what is in it

/// `glass.wgsl`'s `Glass`: bubblegum (its shaded edge, itself, the light along its middle), cream
/// (the same three), what is at the bottom, and the one thread.
type Colours = [u32; 8];

const PEBBLE: Colours = [0xE0609C, 0xF792BE, 0xFFBEDA, 0xF3C6A4, 0xFFEACF, 0xFFF9EC, 0xA03A84, 0xFFDC46];

/// The pole of her ribbons: off to one side of where he lands, so that they cross the picture and do
/// not run down it.
const POLE: Vec3 = Vec3::new(0.38, 0.62, -0.69);
/// Two of each colour, wound this many radians on the way from one pole to the other per radian of it.
const WOUND: (f32, f32) = (2.0, 4.6);

/// What her ground is told that no other ground is (`marble.wgsl` says which place is for what).
pub fn tell(places: &mut [Vec4]) {
    let p = paints(PlanetKind::Pebble);
    let pole = POLE.normalize();
    let (side, front) = tangent_frame(pole);
    places[0] = pole.extend(WOUND.0);
    places[1] = side.extend(WOUND.1);
    places[2] = front.extend(0.0);
    places[3] = sun_axis().extend(0.0);
    for (place, hex) in places[4..].iter_mut().zip(PEBBLE) {
        *place = v3(p.lit(hex)).extend(0.0);
    }
}

/// What her sun goes round. It lies in the crash site's horizon (`daynight::sunward`), which is why
/// the window's frame is always straight.
pub fn sun_axis() -> Vec3 {
    let light = PlanetKind::Pebble.def().light;
    Quat::from_rotation_y(light.axis_yaw) * Vec3::new(1.0, 0.0, 0.35).normalize()
}

// ------------------------------------------------------------------------------ all the other ones

/// `ball.wgsl`'s `Ball`, field for field.
#[derive(Clone, Copy, ShaderType)]
pub struct BallUniform {
    glass: [Vec4; 8],
    axis: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct BallPaint {
    #[uniform(100)]
    pub ball: BallUniform,
}

impl MaterialExtension for BallPaint {
    fn fragment_shader() -> ShaderRef {
        BALL_SHADER.into()
    }
}

pub type BallMaterial = ExtendedMaterial<StandardMaterial, BallPaint>;

fn ball(colours: Colours, (arms, twist): (f32, f32), hung: bool, paint: impl Fn(u32) -> Vec3) -> BallMaterial {
    let mut glass = colours.map(|hex| paint(hex).extend(0.0));
    glass[0].w = arms;
    glass[1].w = twist;
    glass[2].w = f32::from(u8::from(hung));
    ExtendedMaterial {
        base: StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, reflectance: 0.4, ..default() },
        extension: BallPaint { ball: BallUniform { glass, axis: sun_axis().extend(1.0) } },
    }
}

/// Six kinds of glass there are, and how each is wound.
const KINDS: [(Colours, (f32, f32)); 6] = [
    // the sea, with a stripe of sand
    ([0x2C8FA6, 0x47C2C4, 0x9AEBDD, 0xD8C391, 0xFFF0C2, 0xFFFBE8, 0x1C4E86, 0xFFFFFF], (2.0, 3.6)),
    // lemonade
    ([0xE8A81E, 0xFFD02E, 0xFFE985, 0xE7D9BA, 0xFFF9E6, 0xFFFFFF, 0xB86A2A, 0xF97FB4], (3.0, 2.6)),
    // violets
    ([0x6A48C8, 0x9A78F2, 0xCDB8FF, 0xC8B8EC, 0xF1E8FF, 0xFFFFFF, 0x3B1F86, 0xFFDC46], (2.0, 5.2)),
    // one like his own
    (PEBBLE, (2.0, 4.6)),
    // mint
    ([0x2FA279, 0x6BDCA8, 0xB6F5D3, 0xE9D3E2, 0xFFF0F8, 0xFFFFFF, 0x17685E, 0xFF9CCB], (1.0, 6.4)),
    // ink
    ([0x24307E, 0x3F56C0, 0x7F97F0, 0xAFC2F2, 0xE4ECFF, 0xFFFFFF, 0x141A4E, 0xFFD02E], (3.0, 4.0)),
];

/// All the marbles there are, ready to be put somewhere.
#[derive(Resource)]
pub struct Marbles {
    /// A ball, one metre in radius.
    pub ball: Handle<Mesh>,
    /// What hangs in the sky and makes its own light, by kind.
    hung: [Handle<BallMaterial>; KINDS.len()],
    /// ...and what lies on the ground, in the light there.
    pub lying: [Handle<BallMaterial>; KINDS.len()],
}

impl FromWorld for Marbles {
    fn from_world(world: &mut World) -> Self {
        let mut m = MeshData::new();
        m.add_sphere(1.0, 4, Transform::IDENTITY, Color::WHITE);
        let ball_mesh = world.resource_mut::<Assets<Mesh>>().add(crate::scenery::mesh(m));
        let look = PlanetKind::Pebble.look();
        let p: Paints = paints(PlanetKind::Pebble);
        let mut tins = world.resource_mut::<Assets<BallMaterial>>();
        // (up there a colour is what the picture should show; down here it is paint, and the sun does the rest)
        let sky = |hex: u32| crate::toon::scene_color(Color::LinearRgba(LinearRgba::from_vec3(rgb(hex))), &look).to_vec3();
        let hung = KINDS.map(|(c, w)| tins.add(ball(c, w, true, sky)));
        let lying = KINDS.map(|(c, w)| tins.add(ball(c, w, false, |hex| v3(p.lit(hex)))));
        Self { ball: ball_mesh, hung, lying }
    }
}

/// One marble of the sky, and how it turns: an axis, radians a second.
#[derive(Component)]
struct Hung(Vec3, f32);

/// What all of them hang from, so that somebody can turn the lot.
#[derive(Component)]
struct Heavens;

/// How far round the marble has been turned by whoever is holding it up to the light: what is far
/// away goes the other way. (`bosses::hand` turns it; everybody else leaves it alone.)
#[derive(Resource, Default)]
pub struct Turned(pub Quat);

/// (which way from the core, how big in the sky (degrees from its middle to its edge), which kind).
/// Set out for the crash site: one like a harvest moon, low, ahead and to the right; the rest
/// smaller, all the way round, none of them where the sun goes by.
const SKY: [(Vec3, f32, usize); 12] = [
    (Vec3::new(0.52, -0.30, -0.80), 12.0, 0),
    (Vec3::new(-0.66, -0.44, -0.62), 5.4, 1),
    (Vec3::new(-0.16, -0.10, -0.98), 3.0, 2),
    (Vec3::new(-0.84, 0.10, -0.55), 7.0, 5),
    (Vec3::new(0.62, -0.16, 0.77), 8.6, 2),
    (Vec3::new(-0.52, -0.50, 0.70), 4.2, 4),
    (Vec3::new(0.28, -0.86, 0.43), 12.0, 1),
    (Vec3::new(0.72, 0.52, -0.46), 4.4, 4),
    (Vec3::new(-0.34, 0.78, 0.53), 6.2, 0),
    (Vec3::new(-0.60, -0.68, -0.42), 3.2, 3),
    (Vec3::new(0.32, 0.26, 0.91), 5.6, 3),
    (Vec3::new(-0.90, -0.20, 0.38), 3.6, 5),
];
/// How far off they are (m): further than anything that ever happens here.
const FAR: f32 = 420.0;

/// Hang the sky full, when a stage begins here. (Not on the chart: nothing is behind the world there.)
fn hang(mut commands: Commands, fresh: Query<(Entity, &GroundRoot), (Added<GroundRoot>, With<StageScoped>)>, marbles: Res<Marbles>, mut turned: ResMut<Turned>) {
    for (root, GroundRoot(kind)) in &fresh {
        if *kind != PlanetKind::Pebble {
            continue;
        }
        turned.0 = Quat::IDENTITY;
        commands.spawn((Heavens, Transform::IDENTITY, Visibility::Inherited, ChildOf(root))).with_children(|sky| {
            for (i, (dir, half, kind)) in SKY.into_iter().enumerate() {
                let dir = dir.normalize();
                let axis = Quat::from_axis_angle(Vec3::new(0.3, 0.2, 0.9).normalize(), i as f32 * 1.7) * Vec3::Y;
                let tf = Transform::from_translation(dir * FAR).with_rotation(Quat::from_rotation_arc(Vec3::Y, axis)).with_scale(Vec3::splat(FAR * half.to_radians().sin()));
                sky.spawn((Hung(axis, 0.05 + 0.02 * (i % 3) as f32), Mesh3d(marbles.ball.clone()), MeshMaterial3d(marbles.hung[kind].clone()), tf, NotShadowCaster, NotShadowReceiver));
            }
        });
    }
}

fn roll(time: Res<Time>, turned: Res<Turned>, mut sky: Query<&mut Transform, With<Heavens>>, mut hung: Query<(&Hung, &mut Transform), Without<Heavens>>) {
    for mut tf in &mut sky {
        if tf.rotation != turned.0 {
            tf.rotation = turned.0;
        }
    }
    for (Hung(axis, rate), mut tf) in &mut hung {
        tf.rotate(Quat::from_axis_angle(*axis, rate * time.delta_secs()));
    }
}

/// One that rolled away from the others, where the plan has it.
pub fn lay(commands: &mut Commands, root: Entity, planet: &CurrentPlanet, i: &Item) {
    let (r, seed) = (i.size * 0.5, i.seed);
    let lie = Quat::from_euler(EulerRot::YXZ, seed as f32 * 1.7, seed as f32 * 2.3, 0.4);
    let tf = Transform::from_translation(planet.surface_point(i.dir) + i.dir * r * 0.93).with_rotation(lie).with_scale(Vec3::splat(r));
    commands.queue(move |world: &mut World| {
        let Some((mesh, paint)) = world.get_resource::<Marbles>().map(|m| (m.ball.clone(), m.lying[seed as usize % KINDS.len()].clone())) else { return };
        if world.get_entity(root).is_ok() {
            world.spawn((Mesh3d(mesh), MeshMaterial3d(paint), tf, ChildOf(root)));
        }
    });
}
