//! What stands on the ground: the capsule he came down in, the arches, the graves, and (in
//! `scenery/dress.rs`) the looks of everything you walk up to.
//!
//! Where a thing stands is part of the rules and is decided by `scenery/plan.rs`, on every
//! machine and in the headless tests. This is the other half, for whoever has a screen. Every
//! model is made in code (`kit` is the vocabulary, `moon` / `mars` / `darkmoon` / `things` the
//! models), painted by what it should look like in the sun, and baked into a few dozen regional
//! meshes that share one material, so the whole world is a few dozen draws and the half behind
//! the horizon is none. The paint's alpha carries what `scenery.wgsl` does with it: weathered
//! rock, strata, or a light and how it behaves.

pub mod darkmoon;
pub mod dress;
pub mod kit;
mod mars;
mod moon;
pub mod plan;
mod rails;
pub mod things;

use crate::content::planets::PlanetKind;
use crate::ground::Regional;
use crate::meshkit::{at, MeshData};
use crate::planet::CurrentPlanet;
use crate::player::{LocalPlayer, PlayerRig};
use crate::sky::Painted;
use crate::sphere;
use crate::techs::GrindLines;
use bevy::asset::uuid_handle;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::{Shader, ShaderRef};
use kit::*;
use plan::{Item, Plan, TrailKind, What};

const SCENERY_SHADER: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0003");
const LIGHT_SHADER: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0004");

/// How many pieces a world's furniture is baked into. More of them is more draws, fewer is more
/// that has to be drawn for the sake of the corner of it that is in the picture.
const REGIONS: usize = 72;

pub struct SceneryPlugin;

impl Plugin for SceneryPlugin {
    fn build(&self, app: &mut App) {
        crate::toon::our_shader(app, &SCENERY_SHADER, "scenery.wgsl", include_str!("scenery.wgsl"));
        crate::toon::our_shader(app, &LIGHT_SHADER, "scenery/light.wgsl", include_str!("scenery/light.wgsl"));
        app.add_plugins((MaterialPlugin::<SceneryMaterial>::default(), MaterialPlugin::<LightMaterial>::default()))
            .init_resource::<Tins>()
            .add_systems(Update, (furnish, watch))
            .add_systems(PostUpdate, porthole.after(crate::player::camera_rig))
            .add_plugins(dress::DressPlugin);
    }
}

/// Where `spawn_stage` left the stage's plan; whoever can draw it hangs it here.
#[derive(Component)]
pub struct SceneryRoot(pub Plan);

// ------------------------------------------------------------------------------ the paint

/// `scenery.wgsl`'s `Scenery`, field for field.
#[derive(Clone, Copy, ShaderType)]
pub struct SceneryUniform {
    beds: [Vec4; 8],
    dust: Vec4,
    world: Vec4,
    hero: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct SceneryPaint {
    #[uniform(100)]
    pub scenery: SceneryUniform,
    #[texture(101, dimension = "3d")]
    #[sampler(102)]
    pub noise: Handle<Image>,
}

impl MaterialExtension for SceneryPaint {
    fn fragment_shader() -> ShaderRef {
        SCENERY_SHADER.into()
    }
    // the ink reads the prepass, so a hole has to be cut in that too
    fn prepass_fragment_shader() -> ShaderRef {
        SCENERY_SHADER.into()
    }
}

pub type SceneryMaterial = ExtendedMaterial<StandardMaterial, SceneryPaint>;

/// Light you can see through: a shaft over something worth finding, a lamp's pool on the
/// ground. The vertex paint is the light; its alpha is how much of it.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct LightMaterial {
    /// x = what it is: 0 light lying flat, 1 a hollow shaft (thin toward its edges), 2 a twinkle,
    /// 3 a spark; y = how much of a shaft is gone by the time you have come up to it.
    #[uniform(0)]
    pub how: Vec4,
}

impl Material for LightMaterial {
    fn fragment_shader() -> ShaderRef {
        LIGHT_SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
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

/// The paint tins: one set of materials for the session, whatever stands where.
#[derive(Resource)]
pub struct Tins {
    /// For what never moves: broken colour and settled dust, laid out in the world.
    rock: [Handle<SceneryMaterial>; PlanetKind::ALL.len()],
    /// For what does: the same light, nothing that would swim over it.
    pub made: Handle<SceneryMaterial>,
    /// Marks on the ground: `made`, held a hair in front of it.
    flat: Handle<SceneryMaterial>,
    pub pool: Handle<LightMaterial>,
    /// A shaft that says where something is, and one that is still there when you get to it.
    pub sign: Handle<LightMaterial>,
    pub shaft: Handle<LightMaterial>,
    pub twinkle: Handle<LightMaterial>,
    pub spark: Handle<LightMaterial>,
}

impl FromWorld for Tins {
    fn from_world(world: &mut World) -> Self {
        let noise = world.resource::<Painted>().noise.clone();
        let mix = |kind: PlanetKind, dust: f32, broken: f32, lift: f32| {
            let v = |hex: u32, w: f32| rgb(hex).extend(w);
            let p = paints(kind);
            let bed = |hex: u32, from: f32| v3(p.lit(hex)).extend(from);
            ExtendedMaterial {
                base: StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.9, reflectance: 0.35, depth_bias: lift, ..default() },
                extension: SceneryPaint {
                    scenery: SceneryUniform {
                        beds: [
                            bed(0xB9683F, 0.0),
                            bed(0xE9C898, 1.05),
                            bed(0xCB8552, 1.35),
                            bed(0x86432F, 2.2),
                            bed(0xB9683F, 2.75),
                            bed(0xF1DBB2, 3.7),
                            bed(0xCB8552, 3.95),
                            bed(0x9A5033, 4.6),
                        ],
                        dust: v(kind.ground_paint().tones[if kind == PlanetKind::DarkMoon { 1 } else { 2 }].0, dust),
                        world: Vec4::new(kind.def().radius, 5.2, broken, kind.look().night_ground),
                        hero: Vec4::ZERO,
                    },
                    noise: noise.clone(),
                },
            }
        };
        let rock = PlanetKind::ALL.map(|k| mix(k, 0.8, 0.09, 0.0));
        let (made, flat) = (mix(PlanetKind::Moon, 0.0, 0.0, 0.0), mix(PlanetKind::Moon, 0.0, 0.0, 60_000.0));
        let mut tins = world.resource_mut::<Assets<SceneryMaterial>>();
        let (rock, made, flat) = (rock.map(|m| tins.add(m)), tins.add(made), tins.add(flat));
        let mut lights = world.resource_mut::<Assets<LightMaterial>>();
        let mut light = |what: f32, fades: f32| lights.add(LightMaterial { how: Vec4::new(what, fades, 0.0, 0.0) });
        Self { rock, made, flat, pool: light(0.0, 0.0), sign: light(1.0, 1.0), shaft: light(1.0, 0.6), twinkle: light(2.0, 0.0), spark: light(3.0, 0.0) }
    }
}

/// A world's paints: pick a colour as the screen should show it in full sun.
pub fn paints(kind: PlanetKind) -> Paints {
    let look = kind.look();
    Paints::new(kind.daylight(), move |v| crate::toon::scene_color(Color::LinearRgba(LinearRgba::from_vec3(v)), &look).to_vec3())
}

/// A finished model, its seams welded, without what only the crowd needs.
pub fn mesh(mut m: MeshData) -> Mesh {
    m.weld();
    let mut mesh = m.build();
    mesh.remove_attribute(Mesh::ATTRIBUTE_UV_0);
    mesh
}

// ------------------------------------------------------------------------------ standing things up

/// How a thing meets ground that is not flat.
enum Footing {
    /// Straight up, sunk until the downhill side of its foot (metres across) is in.
    Plumb(f32),
    /// Leaning with the slope, by this much of it.
    Lean(f32),
    /// Two feet, this far either side of the middle, each on its own ground.
    Feet(f32),
    /// Every part of it lies on whatever is under it.
    Drape,
}

fn footing(i: &Item) -> Footing {
    let s = i.size;
    match i.what {
        What::PaleArch | What::RedArch | What::RootArch => Footing::Feet(plan::arch_span(s).0 * 0.5),
        What::Gate => Footing::Feet(plan::GATE_HALF),
        What::GraveyardGate => Footing::Feet(1.9),
        What::Chute | What::Debris | What::SmallBones | What::Railing | What::Litter => Footing::Drape,
        What::Lander | What::Rover | What::BirthdayRover | What::Satellite | What::GolfTee | What::GolfPin | What::LostHelmet | What::GrinHelmet => Footing::Lean(1.0),
        What::DeckChair | What::Boulders | What::Slabs | What::Crystals | What::Grave | What::WormSkull | What::Watcher => Footing::Lean(0.7),
        What::Capsule | What::OldCapsule => Footing::Plumb(1.6),
        What::Balanced => Footing::Plumb(0.30 * s),
        What::Idol => Footing::Plumb(2.6),
        What::Hoodoo => Footing::Plumb(0.5 + 0.1 * s),
        What::Hand => Footing::Plumb(0.35 * s),
        What::Obelisk | What::BrokenObelisk | What::Spire => Footing::Plumb(0.17 * s),
        What::Fungus => Footing::Plumb(0.3 + 0.07 * s),
        What::Flag | What::Signpost | What::Rib | What::Lantern => Footing::Plumb(0.4),
    }
}

/// A spot on the world with a front to it.
struct Site<'a> {
    planet: &'a CurrentPlanet,
    tf: Transform,
}

impl Site<'_> {
    fn new<'a>(planet: &'a CurrentPlanet, dir: Vec3, facing: Vec3, up: Vec3) -> Site<'a> {
        Site { planet, tf: Transform::from_translation(planet.surface_point(dir)).with_rotation(sphere::frame_quat(up, -facing)) }
    }
    /// The ground's height at (x, z) of its own frame.
    fn ground(&self, x: f32, z: f32) -> f32 {
        let d = self.tf.transform_point(Vec3::new(x, 0.0, z)).normalize();
        (self.planet.surface_point(d) - self.tf.translation).dot(self.tf.rotation * Vec3::Y)
    }
}

fn model(p: &Paints, i: &Item, site: &Site) -> MeshData {
    let s = i.size;
    // built at its own size, then brought to the one asked for
    let to_height = |m: MeshData, h: f32| {
        let top = m.points().fold(0.1f32, |a, q| a.max(q.y));
        let mut out = MeshData::new();
        out.append(&m, Transform::from_scale(Vec3::splat(h / top)));
        out
    };
    let scaled = |m: MeshData| {
        let mut out = MeshData::new();
        out.append(&m, Transform::from_scale(Vec3::splat(s)));
        out
    };
    let (span, thick) = plan::arch_span(s);
    // the suits' own helmets: one per grave, in the order of the wardrobe
    let helmet = |m: &mut MeshData, tf: Transform| {
        let kinds = crate::content::characters::SuitKind::ALL;
        m.append(&helmet_of(p, kinds[i.seed as usize % kinds.len()]), tf);
    };
    match i.what {
        What::Capsule => moon::capsule(p, false),
        What::OldCapsule => moon::capsule(p, true),
        What::Chute => moon::parachute(p, 4.0, |x, z| site.ground(x, z)),
        What::Debris => moon::debris(p),
        What::Lander => scaled(moon::lander(p)),
        What::Flag => moon::flag(p),
        What::Rover => moon::rover(p),
        What::Balanced => to_height(moon::balanced(p, i.seed), s),
        What::PaleArch => moon::arch(p, span, s, thick, i.seed),
        What::Boulders => moon::boulders(p, s, i.seed),
        What::Crystals => moon::crystals(p, s, 5 + i.seed as usize % 4, i.seed),
        What::GolfTee => moon::golf_tee(p),
        What::GolfPin => moon::golf_pin(p),
        What::DeckChair => moon::deck_chair(p),
        What::Signpost => moon::signpost(p, &[0.7, 2.5, -1.8, bearing(site, crate::daynight::earth_dir())]),
        What::Satellite => moon::satellite(p),
        What::LostHelmet => moon::lost_helmet(p, |m, tf| helmet(m, tf)),
        What::Idol => scaled(mars::idol(p)),
        What::BirthdayRover => mars::birthday_rover(p),
        What::WormSkull => scaled(mars::worm_skull(p)),
        What::Rib => mars::rib(p, s, i.seed),
        What::RedArch => mars::arch(p, span, s, thick, i.seed),
        What::Hoodoo => mars::hoodoo(p, s, i.seed),
        What::Slabs => mars::slabs(p, s, i.seed),
        What::Obelisk => mars::obelisk(p, s, true, i.seed),
        What::BrokenObelisk => mars::obelisk(p, s, false, i.seed),
        What::Gate => mars::gate(p, plan::GATE_HALF, plan::GATE_HIGH),
        What::SmallBones => scaled(mars::small_bones(p, i.seed)),
        What::Fungus => darkmoon::fungus(p, s, i.seed),
        What::Grave => {
            let mut m = darkmoon::grave(p, i.seed, i.seed);
            helmet(&mut m, darkmoon::helmet_rest(i.seed, i.seed).with_scale(Vec3::splat(0.95)));
            m
        }
        What::GraveyardGate => darkmoon::graveyard_gate(p),
        What::Railing => darkmoon::railing(p, 8, i.seed),
        What::Hand => darkmoon::hand(p, s, i.seed),
        What::RootArch => darkmoon::root_arch(p, span, s, i.seed),
        What::Lantern => scaled(darkmoon::lantern(p, i.seed)),
        What::Spire => darkmoon::spire(p, s, i.seed),
        What::GrinHelmet => scaled(darkmoon::grin_helmet(p, i.seed)),
        What::Watcher => darkmoon::watcher(p, s, i.seed),
        What::Litter => scaled(match site.planet.kind {
            PlanetKind::Moon => moon::litter(p, i.seed),
            PlanetKind::Mars => mars::litter(p, i.seed),
            PlanetKind::DarkMoon => darkmoon::litter(p, i.seed),
        }),
    }
}

/// Which way (radians round from a site's front) a far-off thing lies.
fn bearing(site: &Site, way: Vec3) -> f32 {
    let v = site.tf.rotation.inverse() * way;
    v.x.atan2(v.z)
}

/// A suit's helmet, its glass dark, painted for this world's sun. (Made to be looked at from a
/// foot away in the wardrobe; there are twenty-odd in a graveyard.)
fn helmet_of(p: &Paints, kind: crate::content::characters::SuitKind) -> MeshData {
    let mut m = MeshData::new();
    m.append(&crate::meshkit::coarsely(|| crate::suits::helmet_model(kind.look())).solid, Transform::IDENTITY);
    let k = 1.0 / p.white();
    m.paint_since(0, |_, _, c| c * k);
    m
}

/// `item`, standing where it stands, added to a region's mesh.
fn stand(p: &Paints, planet: &CurrentPlanet, i: &Item, into: &mut MeshData) {
    let slope = planet.terrain.slope(i.dir, planet.radius);
    let foot = footing(i);
    let up = match foot {
        Footing::Lean(k) => (i.dir - slope * k).normalize(),
        _ => i.dir,
    };
    let mut site = Site::new(planet, i.dir, i.facing, up);
    if let Footing::Plumb(r) = foot {
        site.tf.translation -= i.dir * (slope.length() * r).min(1.2);
    }
    let mut m = model(p, i, &site);
    match foot {
        Footing::Feet(half) => {
            let (l, r) = (site.ground(-half, 0.0), site.ground(half, 0.0));
            m.deform_since(0, |q| Vec3::new(q.x, q.y + l + (r - l) * ((q.x / half + 1.0) * 0.5).clamp(-0.2, 1.2), q.z));
        }
        Footing::Drape if i.what != What::Chute => m.deform_since(0, |q| Vec3::new(q.x, q.y + site.ground(q.x, q.z), q.z)),
        _ => {}
    }
    into.append(&m, site.tf);
}

// ------------------------------------------------------------------------------ marks on the ground

/// Points `step` metres apart along a smooth line through `via`, each with the way it goes.
fn walk(via: &[Vec3], step: f32, radius: f32) -> Vec<(Vec3, Vec3)> {
    let fine = through(via, 24);
    let mut out: Vec<(Vec3, Vec3)> = Vec::new();
    let mut left = 0.0;
    for w in fine.windows(2) {
        let (a, b) = (w[0].normalize(), w[1].normalize());
        let len = sphere::arc_dist(a, b, radius);
        while left < len {
            let d = a.lerp(b, left / len).normalize();
            let way = (b - a) - d * (b - a).dot(d);
            out.push((d, way.normalize_or(sphere::tangent_frame(d).0)));
            left += step;
        }
        left -= len;
    }
    out
}

/// A flat shape on the ground round `d`: `outline` in (right, ahead) metres.
fn decal(m: &mut MeshData, planet: &CurrentPlanet, d: Vec3, ahead: Vec3, outline: &[Vec2], c: Color) {
    let right = ahead.cross(d);
    let on = |v: Vec2| {
        let way = right * v.x + ahead * v.y;
        let q = (d * planet.radius + way).normalize();
        // (the ground is drawn to within three centimetres of where it is)
        planet.surface_point(q) + q * 0.035
    };
    let mut pts = vec![on(outline.iter().sum::<Vec2>() / outline.len() as f32)];
    pts.extend(outline.iter().map(|v| on(*v)));
    let n = outline.len() as u32;
    let up: Vec<Vec3> = pts.iter().map(|q| q.normalize()).map(|q| (q - planet.terrain.slope(q, planet.radius)).normalize()).collect();
    let tris: Vec<u32> = (0..n).flat_map(|i| [0, 1 + i, 1 + (i + 1) % n]).collect();
    m.push(&pts, &up, &tris, Transform::IDENTITY, c);
}

fn trail(p: &Paints, planet: &CurrentPlanet, t: &plan::Trail, flat: &mut MeshData, solid: &mut MeshData) {
    let ink = p.lit(0x7D7CA6);
    let deep = p.lit(0x62618F);
    match t.kind {
        TrailKind::Boots => {
            for (n, (d, way)) in walk(&t.line, 0.78, planet.radius).into_iter().enumerate() {
                let s = if n % 2 == 0 { 1.0 } else { -1.0 };
                let oval = |cy: f32, rx: f32, ry: f32| circle(8, rx, ry).into_iter().map(|v| v + Vec2::new(0.19 * s, cy)).collect::<Vec<_>>();
                decal(flat, planet, d, way, &oval(0.10, 0.125, 0.19), ink);
                decal(flat, planet, d, way, &oval(-0.21, 0.10, 0.10), ink);
                decal(flat, planet, d, way, &oval(0.13, 0.085, 0.03), deep);
                decal(flat, planet, d, way, &oval(0.02, 0.085, 0.03), deep);
            }
        }
        TrailKind::Wheels => {
            for (d, way) in walk(&t.line, 0.44, planet.radius) {
                for x in [-0.95f32, 0.95] {
                    for s in [-1.0f32, 1.0] {
                        let v = |a: f32, b: f32| Vec2::new(x + a * s, b);
                        let mut o = vec![v(0.0, 0.10), v(0.0, -0.06), v(0.24, -0.22), v(0.24, -0.06)];
                        if s < 0.0 {
                            o.reverse();
                        }
                        decal(flat, planet, d, way, &o, ink);
                    }
                }
            }
        }
        TrailKind::Skid => {
            let steps = walk(&t.line, 0.5, planet.radius);
            let n = steps.len() as f32;
            for (k, w) in steps.windows(2).enumerate() {
                let at = k as f32 / n;
                for (wide, c, seed) in [(1.9f32, ink, 0.0f32), (1.15, deep, 9.0)] {
                    let half = |i: f32, side: f32| wide * (0.45 + 0.55 * (at * 5.0).min(1.0)) * (1.0 + 0.24 * (i * 1.9 + side * 2.0 + seed).sin() + 0.12 * (i * 4.3 + side).sin());
                    let (i, j) = (k as f32, k as f32 + 1.0);
                    decal(flat, planet, w[0].0, w[0].1, &[Vec2::new(-half(i, 1.0), -0.02), Vec2::new(half(i, 2.0), -0.02), Vec2::new(half(j, 2.0), 0.52), Vec2::new(-half(j, 1.0), 0.52)], c);
                }
            }
            // and the ground it ploughed up, thrown to the sides
            let mut d = Dice::new(77);
            for (k, (dir, way)) in steps.iter().enumerate().skip(4) {
                for s in [-1.0f32, 1.0] {
                    if d.unit() < 0.45 {
                        continue;
                    }
                    let r = d.range(0.12, 0.42);
                    let q = sphere::offset_dir(*dir, dir.cross(*way) * s, d.range(1.7, 2.7), planet.radius);
                    let tf = Transform::from_translation(planet.surface_point(q) + q * r * 0.25).with_rotation(sphere::frame_quat(q, *way) * turn_y(d.range(0.0, 360.0)));
                    stone(solid, Vec3::new(r, r * 0.7, r), 8, 0.7, k as u32 * 3 + 1, tf, p.rock(0xA9A8C8));
                }
            }
        }
    }
}

// ------------------------------------------------------------------------------ baking

/// One region's furniture.
#[derive(Default)]
struct Piece {
    solid: MeshData,
    flat: MeshData,
    light: MeshData,
}

/// The same, ready to draw: how far (radians) it reaches from the region's middle, and how high.
struct Baked {
    mesh: Mesh,
    reach: f32,
    tall: f32,
    tris: usize,
}

impl Baked {
    fn new(m: MeshData, mid: Vec3, radius: f32) -> Option<Self> {
        if m.is_empty() {
            return None;
        }
        let (mut reach, mut tall) = (0.0f32, 0.0f32);
        for q in m.points() {
            let l = q.length();
            reach = reach.max((q / l).angle_between(mid));
            tall = tall.max(l - radius);
        }
        Some(Self { reach, tall, tris: m.tris(), mesh: mesh(m) })
    }
}

/// Nobody can look into anything that stands here (`MeshData::looked_into`): once every lantern
/// on the Dark Moon hung there without a roof, and every mushroom without its light.
pub fn self_check() -> Result<(), String> {
    type Sheet = fn(&Paints) -> Vec<(&'static str, MeshData)>;
    let sheets: [(PlanetKind, Sheet); 4] = [
        (PlanetKind::Moon, moon::sheet),
        (PlanetKind::Mars, mars::sheet),
        (PlanetKind::DarkMoon, darkmoon::sheet),
        (PlanetKind::Moon, things::sheet),
    ];
    let shut = |(kind, sheet): (PlanetKind, Sheet)| {
        sheet(&paints(kind)).into_iter().find_map(|(name, m)| {
            let (open, round, up) = m.looked_into();
            (open > 0.025).then(|| format!("scenery: {:.0}% of the {name} is inside out, seen from {round} degrees round and {up} up", open * 100.0))
        })
    };
    std::thread::scope(|s| {
        let looks = sheets.map(|x| s.spawn(move || shut(x)));
        looks.into_iter().find_map(|t| t.join().unwrap_or(Some("scenery: a model would not be made".into())))
    })
    .map_or(Ok(()), Err)
}

/// Steps of a Grind-Line that are laid as one length, with whatever region they are in.
const RAIL_LENGTH: usize = 9;

/// Cut the plan into regions and model each (what is solid, what is flat, what is light); the
/// regions are independent, so every core the machine has takes a share.
fn bake(planet: &CurrentPlanet, plan: &Plan, lines: &GrindLines) -> Vec<(Vec3, [Option<Baked>; 3])> {
    let mids: Vec<Vec3> = sphere::fib_sphere(REGIONS).collect();
    let region = |d: Vec3| (0..REGIONS).max_by(|a, b| d.dot(mids[*a]).total_cmp(&d.dot(mids[*b]))).unwrap_or(0);
    let mut lots: Vec<Vec<&Item>> = vec![Vec::new(); REGIONS];
    for i in &plan.items {
        lots[region(i.dir)].push(i);
    }
    // each line in lengths that share their end points: (the line, from, to)
    let mut lengths: Vec<Vec<(&crate::techs::Spine, usize, usize)>> = vec![Vec::new(); REGIONS];
    for line in &lines.spines {
        for from in (0..line.pts.len() - 1).step_by(RAIL_LENGTH) {
            let to = (from + RAIL_LENGTH).min(line.pts.len() - 1);
            lengths[region(line.pts[(from + to) / 2])].push((line, from, to));
        }
    }
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                let p = paints(planet.kind);
                loop {
                    let r = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if r >= REGIONS {
                        break;
                    }
                    let mut piece = Piece::default();
                    for i in &lots[r] {
                        stand(&p, planet, i, &mut piece.solid);
                        match i.what {
                            // solved for, not picked: on violet ground a flame's own colour turns
                            // into that of a warning, and this is the one light here that is not one
                            What::Lantern => pool(planet, sphere::offset_dir(i.dir, i.dir.cross(i.facing), 0.86 * i.size, planet.radius), 5.2, Color::linear_rgb(1.0, 0.70, 0.36), &mut piece.light),
                            // under a hat with a glow in it, a dim one: somewhere to run to in the dark
                            What::Fungus if i.size > 5.0 => {
                                let (hat, r) = darkmoon::fungus_hat(i.size, i.seed);
                                let under = i.dir * planet.radius + sphere::frame_quat(i.dir, -i.facing) * hat;
                                pool(planet, under.normalize(), r * 1.25, Color::linear_rgb(0.46, 0.13, 0.42), &mut piece.light);
                            }
                            _ => {}
                        }
                    }
                    for t in plan.trails.iter().filter(|t| region(t.line[t.line.len() / 2]) == r) {
                        trail(&p, planet, t, &mut piece.flat, &mut piece.solid);
                    }
                    for (line, from, to) in &lengths[r] {
                        let open = |d: Vec3| plan.solids.iter().all(|c| sphere::arc_dist(d, c.dir, planet.radius) > c.radius + 0.7);
                        rails::lay(&p, planet, line, *from..=*to, open, &mut piece);
                    }
                    let baked = [piece.solid, piece.flat, piece.light].map(|m| Baked::new(m, mids[r], planet.radius));
                    done.lock().unwrap().push((mids[r], baked));
                }
            });
        }
    });
    done.into_inner().unwrap()
}

/// A lamp's light on the ground round `d`, laid over it ring by ring out to `reach` metres. The
/// paint's alpha runs from 1 under the lamp to 0 at the edge; `light.wgsl` cuts it into flat steps.
fn pool(planet: &CurrentPlanet, d: Vec3, reach: f32, c: Color, m: &mut MeshData) {
    const ROUND: usize = 28;
    let (t, b) = sphere::tangent_frame(d);
    let on = |r: f32, k: usize| {
        let a = k as f32 / ROUND as f32 * std::f32::consts::TAU;
        let q = (d * planet.radius + (t * a.cos() + b * a.sin()) * r).normalize();
        planet.surface_point(q) + q * 0.05
    };
    let rings = [0.0f32, 0.19, 0.38, 0.58, 0.79, 1.0].map(|q| q * reach);
    for w in rings.windows(2) {
        for k in 0..ROUND {
            let v = [on(w[0], k), on(w[1], k), on(w[1], k + 1), on(w[0], k + 1)];
            let mark = m.mark();
            m.push(&v, &[d; 4], if t.cross(b).dot(d) > 0.0 { &[0, 1, 2, 0, 2, 3] } else { &[0, 2, 1, 0, 3, 2] }, Transform::IDENTITY, c);
            m.fade_since(mark, |n| 1.0 - w[usize::from(n == 1 || n == 2)] / rings[5]);
        }
    }
}

/// Stand the stage's furniture up, the moment its plan is there.
fn furnish(
    mut commands: Commands,
    fresh: Query<(Entity, &SceneryRoot), Added<SceneryRoot>>,
    (planet, lines): (Option<Res<CurrentPlanet>>, Res<GrindLines>),
    tins: Res<Tins>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(planet) = planet else { return };
    for (root, SceneryRoot(plan)) in &fresh {
        let began = std::time::Instant::now();
        let slot = PlanetKind::ALL.iter().position(|k| *k == planet.kind).unwrap_or(0);
        let (mut draws, mut tris) = (0, 0);
        for (mid, piece) in bake(&planet, plan, &lines) {
            for (n, Baked { mesh, reach, tall, tris: t }) in piece.into_iter().enumerate().filter_map(|(n, b)| Some((n, b?))) {
                tris += t;
                draws += 1;
                let e = commands.spawn((Mesh3d(meshes.add(mesh)), Transform::IDENTITY, Regional { mid, reach, tall }, ChildOf(root))).id();
                match n {
                    0 => commands.entity(e).insert(MeshMaterial3d(tins.rock[slot].clone())),
                    1 => commands.entity(e).insert((MeshMaterial3d(tins.flat.clone()), NotShadowCaster)),
                    _ => commands.entity(e).insert((MeshMaterial3d(tins.pool.clone()), NotShadowCaster, NotShadowReceiver)),
                };
            }
        }
        hatch(&mut commands, root, &planet, plan, &tins, &mut meshes);
        info!("SCENERY {} things, {draws} draws, {tris} triangles in {:.0} ms", plan.items.len(), began.elapsed().as_secs_f32() * 1000.0);
    }
}

/// Something tall between the camera and the hero gets a porthole cut in it, so running under
/// an arch or a mushroom never hides him: the shader leaves out whatever is inside a cone from
/// the eye to him. Only while there IS something, because a material that changes is uploaded
/// again.
fn porthole(
    planet: Option<Res<CurrentPlanet>>,
    cam: Query<&Transform, With<PlayerRig>>,
    hero: Query<(&Transform, &Visibility), (With<LocalPlayer>, Without<PlayerRig>)>,
    roots: Query<&SceneryRoot>,
    tins: Res<Tins>,
    mut paint: ResMut<Assets<SceneryMaterial>>,
) {
    /// How wide the cone is: a tangent, so about ten degrees either side.
    const WIDE: f32 = 0.17;
    let Some(planet) = planet else { return };
    let mut hole = Vec4::ZERO;
    if let (Ok(cam), Ok((hero, seen)), Some(root)) = (cam.single(), hero.single(), roots.iter().next()) {
        let (eye, at) = (cam.translation, hero.translation + hero.translation.normalize_or_zero() * 0.9);
        let hides = |i: &Item| {
            let tall = i.what.tall(i.size);
            if tall < 2.0 {
                return false;
            }
            let base = i.dir * planet.surface(i.dir);
            (0..5).any(|k| {
                let q = eye.lerp(at, k as f32 / 5.0) - base;
                let up = q.dot(i.dir);
                up < tall + 1.0 && (q - i.dir * up).length() < 0.6 * tall + 1.6
            })
        };
        if *seen != Visibility::Hidden && root.0.items.iter().any(hides) {
            hole = at.extend(WIDE);
        }
    }
    let slot = PlanetKind::ALL.iter().position(|k| *k == planet.kind).unwrap_or(0);
    let tin = &tins.rock[slot];
    if paint.get(tin).is_some_and(|m| m.extension.scenery.hero != hole) {
        if let Some(m) = paint.get_mut(tin) {
            m.extension.scenery.hero = hole;
        }
    }
}

// ------------------------------------------------------------------------------ the ones that look back

/// A rock that has noticed you. Its own body is baked with the rest; this is its eyes.
#[derive(Component)]
struct Watcher {
    /// 0 shut .. 1 wide.
    open: f32,
    /// Where it is looking, eased (its own frame).
    gaze: Vec3,
    /// Seconds to its next blink.
    blink: f32,
}

#[derive(Component)]
enum EyePart {
    Ball,
    UpperLid,
    LowerLid,
}

fn hatch(commands: &mut Commands, root: Entity, planet: &CurrentPlanet, plan: &Plan, tins: &Tins, meshes: &mut Assets<Mesh>) {
    let watchers: Vec<&Item> = plan.items.iter().filter(|i| i.what == What::Watcher).collect();
    if watchers.is_empty() {
        return;
    }
    let p = paints(planet.kind);
    let (ball, lid) = (meshes.add(mesh(darkmoon::eyeball(&p))), meshes.add(mesh(darkmoon::eyelid(&p))));
    for i in watchers {
        let slope = planet.terrain.slope(i.dir, planet.radius);
        let site = Site::new(planet, i.dir, i.facing, (i.dir - slope * 0.7).normalize());
        commands
            .spawn((Watcher { open: 0.0, gaze: Vec3::Z, blink: 1.0 + (i.seed % 40) as f32 * 0.1 }, site.tf, Visibility::Inherited, ChildOf(root)))
            .with_children(|w| {
                for s in [-1.0, 1.0] {
                    let tf = at(darkmoon::watcher_eye(i.size, s)).with_scale(Vec3::splat(i.size * 0.19));
                    for (part, mesh) in [(EyePart::Ball, &ball), (EyePart::UpperLid, &lid), (EyePart::LowerLid, &lid)] {
                        w.spawn((part, Mesh3d(mesh.clone()), MeshMaterial3d(tins.made.clone()), tf, NotShadowCaster));
                    }
                }
            });
    }
}

/// The nearest astronaut has the whole attention of every rock within `SEES`. They look away
/// for nothing, but they do blink.
fn watch(
    time: Res<Time>,
    bodies: Query<&GlobalTransform, Or<(With<crate::player::Player>, With<crate::remote::RemoteAstronaut>)>>,
    mut watchers: Query<(&mut Watcher, &GlobalTransform, &Children)>,
    mut parts: Query<(&EyePart, &mut Transform)>,
) {
    const SEES: f32 = 15.0;
    let dt = time.delta_secs();
    for (mut w, tf, children) in &mut watchers {
        let here = tf.translation();
        let near = bodies.iter().map(|b| b.translation() + here.normalize() * 1.1).min_by(|a, b| a.distance_squared(here).total_cmp(&b.distance_squared(here)));
        let seen = near.filter(|n| n.distance_squared(here) < SEES * SEES);
        w.blink -= dt;
        if w.blink < -0.16 {
            // out of step with everybody else's
            w.blink = 1.8 + (here.x * 7.3 + time.elapsed_secs() * 3.1).sin().abs() * 3.6;
        }
        let want = if seen.is_some() && w.blink > 0.0 { 1.0 } else { 0.0 };
        // opens like something heavy, shuts like something caught
        let rate = if want > w.open { 3.2 } else { 13.0 };
        let was = w.open;
        w.open += (want - w.open) * (rate * dt).min(1.0);
        if let Some(n) = seen {
            let look = tf.rotation().inverse() * (n - here).normalize();
            // eyes only turn so far in a head that cannot
            let (yaw, pitch) = (look.x.atan2(look.z.abs().max(0.05)).clamp(-0.85, 0.85), look.y.clamp(-0.35, 0.45));
            let to = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
            w.gaze = w.gaze.lerp(to, (6.0 * dt).min(1.0)).normalize_or(Vec3::Z);
        }
        if w.open < 0.002 && was < 0.002 {
            continue;
        }
        for c in children {
            let Ok((part, mut t)) = parts.get_mut(*c) else { continue };
            t.rotation = match part {
                EyePart::Ball => Quat::from_rotation_arc(Vec3::Z, w.gaze),
                EyePart::UpperLid => turn_x(-64.0 * w.open - 12.0 * w.gaze.y * w.open),
                EyePart::LowerLid => turn_x(38.0 * w.open) * turn_z(180.0),
            };
        }
    }
}
