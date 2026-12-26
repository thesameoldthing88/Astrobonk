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
pub mod dust;
pub mod kit;
mod mars;
mod moon;
pub mod plan;
mod rails;
pub mod things;

use crate::content::planets::PlanetKind;
use crate::ground::{Flame, Lamp, Lamps, Regional};
use crate::meshkit::{at, MeshData};
use crate::planet::CurrentPlanet;
use crate::player::{LocalPlayer, PlayerRig};
use crate::sky::Painted;
use crate::sphere;
use crate::techs::GrindLines;
use crate::worlds::{brrrr9, home, pebble};
use bevy::asset::{uuid_handle, RenderAssetUsages};
use bevy::light::NotShadowCaster;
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
            .add_systems(Update, (furnish, watch, pebble::toys::turn))
            .add_systems(PostUpdate, make_way.after(crate::player::camera_rig).after(crate::photo::Posing))
            .add_plugins((dress::DressPlugin, dust::DustPlugin));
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
    ducked: [Vec4; DUCKS],
    /// What it has been told of the spore bloom that is on; all nought if there is none.
    pub bloom: crate::events::bloom::looks::Told,
    /// x = nothing stands further from the lens than this, metres (`events::whiteout`: what the snow
    /// has swallowed may not stand in front of those who walk behind it). Nought: everything does.
    pub swallowed: Vec4,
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

/// Light you can see through: a shaft over something worth finding, a glint. The vertex paint is
/// the light; its alpha is how much of it.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct LightMaterial {
    /// x = what it is: 1 a hollow shaft (thin toward its edges), 2 a twinkle, 3 a spark, 4 a light
    /// that only burns; y = how much of a shaft is gone by the time you have come up to it;
    /// z = how much less of it there is just now (below nought: more).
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
    /// Marks on the ground, held a hair in front of it.
    flat: [Handle<SceneryMaterial>; PlanetKind::ALL.len()],
    /// A shaft that says where something is, and one that is still there when you get to it.
    pub sign: Handle<LightMaterial>,
    pub shaft: Handle<LightMaterial>,
    pub twinkle: Handle<LightMaterial>,
    pub spark: Handle<LightMaterial>,
}

impl Tins {
    /// What a world's own furniture is painted with, and what stands on any of them.
    pub fn of(&self, kind: PlanetKind) -> [&Handle<SceneryMaterial>; 2] {
        [&self.rock[PlanetKind::ALL.iter().position(|k| *k == kind).unwrap_or(0)], &self.made]
    }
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
                        ducked: [UPRIGHT; DUCKS],
                        bloom: default(),
                        swallowed: Vec4::ZERO,
                    },
                    noise: noise.clone(),
                },
            }
        };
        let rock = PlanetKind::ALL.map(|k| mix(k, 0.8, 0.09, 0.0));
        let (made, flat) = (mix(PlanetKind::Moon, 0.0, 0.0, 0.0), PlanetKind::ALL.map(|k| mix(k, 0.0, 0.0, 60_000.0)));
        let mut tins = world.resource_mut::<Assets<SceneryMaterial>>();
        let (rock, made, flat) = (rock.map(|m| tins.add(m)), tins.add(made), flat.map(|m| tins.add(m)));
        let mut lights = world.resource_mut::<Assets<LightMaterial>>();
        let mut light = |what: f32, fades: f32| lights.add(LightMaterial { how: Vec4::new(what, fades, 0.0, 0.0) });
        Self { rock, made, flat, sign: light(1.0, 1.0), shaft: light(1.0, 0.6), twinkle: light(2.0, 0.0), spark: light(3.0, 0.0) }
    }
}

/// A world's paints: pick a colour as the screen should show it in full sun.
pub fn paints(kind: PlanetKind) -> Paints {
    let look = kind.look();
    let rubble = match kind {
        PlanetKind::Moon => 0x8E8BB0,
        PlanetKind::Mars => 0xA55A3C,
        PlanetKind::DarkMoon => 0x65588C,
        PlanetKind::Pebble => 0xFFD9E6,
        PlanetKind::Brrrr9 => 0xF2FAFF,
        PlanetKind::Home => 0x9A8A6C,
        PlanetKind::Camp => return paints(PlanetKind::Moon),
    };
    Paints::new(kind.daylight(), rubble, move |v| crate::toon::scene_color(Color::LinearRgba(LinearRgba::from_vec3(v)), &look).to_vec3())
}

/// A finished model, its seams welded, without what only the crowd needs.
pub fn mesh(m: MeshData) -> Mesh {
    let mut mesh = numbered(m);
    mesh.remove_attribute(Mesh::ATTRIBUTE_UV_0);
    mesh
}

/// The same, still knowing which thing each corner of it is part of, and how high up (`stand`).
fn numbered(mut m: MeshData) -> Mesh {
    m.weld();
    m.build()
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
        What::Hoodoo | What::Table => Footing::Plumb(0.5 + 0.1 * s),
        What::Fin => Footing::Plumb(0.45 * s),
        What::Hand => Footing::Plumb(0.35 * s),
        What::Obelisk | What::BrokenObelisk | What::Spire => Footing::Plumb(0.17 * s),
        What::Fungus => Footing::Plumb(0.3 + 0.07 * s),
        What::Block | What::Marble | What::Letter | What::Crayon | What::Top => Footing::Plumb(0.2 * s),
        What::Wedge | What::Bridge => Footing::Plumb(0.0),
        What::Flag | What::Signpost | What::Rib | What::Lantern | What::Windmill => Footing::Plumb(0.4),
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
    /// A point of the ground itself, in its own frame: `x` m across and `z` m along from the middle of `i`,
    /// as the ground counts them (`Relief`), and `up` m over it. (With something two metres high on a world
    /// of twenty, a flat ruler is a quarter of a metre out.)
    fn over(&self, i: &Item, (x, z, up): (f32, f32, f32)) -> Vec3 {
        let r = self.planet.radius;
        let d = ((i.dir.cross(i.facing) * x + i.facing * z) / r + i.dir * (1.0 - (x * x + z * z) / (r * r)).max(0.0).sqrt()).normalize();
        self.tf.rotation.inverse() * (self.planet.surface_point(d) + d * up - self.tf.translation)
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
        What::Fin => mars::fin(p, s, i.seed),
        What::Table => mars::table(p, s, i.seed),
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
        What::Block => pebble::toys::block(p, s, i.seed),
        What::Letter => pebble::toys::letter_block(p, s, i.seed),
        What::Crayon => pebble::toys::crayon(p, s, i.seed),
        What::Windmill => pebble::toys::windmill(p, s, i.seed),
        What::Bridge => pebble::train::bridge(p),
        What::Wedge => pebble::toys::wedge(p, pebble::WEDGES[i.seed as usize % pebble::WEDGES.len()].size(), |x, z, up| site.over(i, (x, z, up))),
        // (these move, or are made of something else: `toys::hang`)
        What::Marble | What::Top => MeshData::new(),
        What::Litter => scaled(match site.planet.kind {
            PlanetKind::Moon | PlanetKind::Camp => moon::litter(p, i.seed),
            PlanetKind::Mars => mars::litter(p, i.seed),
            PlanetKind::DarkMoon => darkmoon::litter(p, i.seed),
            PlanetKind::Pebble => pebble::toys::litter(p, i.seed),
            PlanetKind::Brrrr9 => brrrr9::litter(p, i.seed),
            PlanetKind::Home => home::litter(p, i.seed),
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

/// `item`, number `id`, standing where it stands, added to a region's mesh.
fn stand(p: &Paints, planet: &CurrentPlanet, id: f32, i: &Item, into: &mut MeshData) -> Option<Loom> {
    let slope = planet.terrain.slope(i.dir, planet.radius);
    let foot = footing(i);
    let up = match foot {
        Footing::Lean(k) => (i.dir - slope * k).normalize(),
        _ => i.dir,
    };
    let mut site = Site::new(planet, i.dir, i.facing, up);
    let sunk = if let Footing::Plumb(r) = foot { (slope.length() * r).min(1.2) } else { 0.0 };
    site.tf.translation -= i.dir * sunk;
    let mut m = model(p, i, &site);
    if m.is_empty() {
        return None;
    }
    match foot {
        Footing::Feet(half) => {
            let (l, r) = (site.ground(-half, 0.0), site.ground(half, 0.0));
            m.deform_since(0, |q| Vec3::new(q.x, q.y + l + (r - l) * ((q.x / half + 1.0) * 0.5).clamp(-0.2, 1.2), q.z));
        }
        Footing::Drape if i.what != What::Chute => m.deform_since(0, |q| Vec3::new(q.x, q.y + site.ground(q.x, q.z), q.z)),
        _ => {}
    }
    m.uv_since(0, |_, q| Vec2::new(id, q.y - sunk));
    into.append(&m, site.tf);
    Loom::of(id, i, &m, site.tf)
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
}

/// The same, ready to draw: how far (radians) it reaches from the region's middle, and how high.
struct Baked {
    mesh: Mesh,
    reach: f32,
    tall: f32,
    tris: usize,
}

impl Baked {
    fn new(m: MeshData, mid: Vec3, radius: f32, build: fn(MeshData) -> Mesh) -> Option<Self> {
        if m.is_empty() {
            return None;
        }
        let (mut reach, mut tall) = (0.0f32, 0.0f32);
        for q in m.points() {
            let l = q.length();
            reach = reach.max((q / l).angle_between(mid));
            tall = tall.max(l - radius);
        }
        let (tris, mut mesh) = (m.tris(), build(m));
        // (It never changes, so the GPU may have it to itself. The hole in the paint that he is seen
        // through moves whenever he does, and whatever wears paint that changes is measured again by
        // the engine: every corner of every rock, every frame, if it can still get at them.)
        mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;
        Some(Self { reach, tall, tris, mesh })
    }
}

/// Nobody can look into anything that stands here (`MeshData::looked_into`): once every lantern
/// on the Dark Moon hung there without a roof, and every mushroom without its light.
pub fn self_check() -> Result<(), String> {
    type Sheet = fn(&Paints) -> Vec<(&'static str, MeshData)>;
    let sheets: [(PlanetKind, Sheet); 8] = [
        (PlanetKind::Moon, moon::sheet),
        (PlanetKind::Mars, mars::sheet),
        (PlanetKind::DarkMoon, darkmoon::sheet),
        (PlanetKind::Pebble, pebble::toys::sheet),
        (PlanetKind::Brrrr9, brrrr9::sheet),
        (PlanetKind::Home, home::sheet),
        (PlanetKind::Moon, things::sheet),
        (PlanetKind::Moon, crate::door::model::sheet),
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

/// Cut the plan into regions and model each (what is solid, and what is only a mark on the
/// ground); the regions are independent, so every core the machine has takes a share.
fn bake(planet: &CurrentPlanet, plan: &Plan, lines: &GrindLines) -> Vec<(Vec3, [Option<Baked>; 2], Vec<Loom>)> {
    let mids: Vec<Vec3> = sphere::fib_sphere(REGIONS).collect();
    let region = |d: Vec3| (0..REGIONS).max_by(|a, b| d.dot(mids[*a]).total_cmp(&d.dot(mids[*b]))).unwrap_or(0);
    let mut lots: Vec<Vec<(f32, &Item)>> = vec![Vec::new(); REGIONS];
    for (n, i) in plan.items.iter().enumerate() {
        lots[region(i.dir)].push((n as f32 + 1.0, i));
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
                    let looms = lots[r].iter().filter_map(|(id, i)| stand(&p, planet, *id, i, &mut piece.solid)).collect();
                    for t in plan.trails.iter().filter(|t| region(t.line[t.line.len() / 2]) == r) {
                        trail(&p, planet, t, &mut piece.flat, &mut piece.solid);
                    }
                    for (line, from, to) in &lengths[r] {
                        let open = |d: Vec3| plan.solids.iter().all(|c| sphere::arc_dist(d, c.dir, planet.radius) > c.radius + 0.7);
                        rails::lay(&p, planet, line, *from..=*to, open, &mut piece);
                    }
                    piece.flat.fade_since(0, |_| MARK);
                    let baked = [Baked::new(piece.solid, mids[r], planet.radius, numbered), Baked::new(piece.flat, mids[r], planet.radius, mesh)];
                    done.lock().unwrap().push((mids[r], baked, looms));
                }
            });
        }
    });
    done.into_inner().unwrap()
}

/// Everything here that lights the ground round it.
fn lamps(planet: &CurrentPlanet, plan: &Plan) -> Vec<Lamp> {
    let lamp = |i: &Item| match i.what {
        What::Lantern => Some(Lamp { dir: sphere::offset_dir(i.dir, i.dir.cross(i.facing), 0.86 * i.size, planet.radius), reach: 5.2, whose: Flame::Lantern }),
        // under a hat with a glow in it, a dim one: somewhere to run to in the dark
        What::Fungus if i.size > 5.0 => {
            let (hat, r) = darkmoon::fungus_hat(i.size, i.seed);
            let under = i.dir * planet.radius + sphere::frame_quat(i.dir, -i.facing) * hat;
            Some(Lamp { dir: under.normalize(), reach: r * 1.25, whose: Flame::Fungus })
        }
        _ => None,
    };
    plan.items.iter().filter_map(lamp).collect()
}

/// Stand the stage's furniture up, the moment its plan is there.
fn furnish(
    mut commands: Commands,
    fresh: Query<(Entity, &SceneryRoot), Added<SceneryRoot>>,
    (planet, lines): (Option<Res<CurrentPlanet>>, Res<GrindLines>),
    tins: Res<Tins>,
    mut lit: ResMut<Lamps>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(planet) = planet else { return };
    for (root, SceneryRoot(plan)) in &fresh {
        let began = std::time::Instant::now();
        let slot = PlanetKind::ALL.iter().position(|k| *k == planet.kind).unwrap_or(0);
        let (mut draws, mut tris, mut looms) = (0, 0, Vec::new());
        for (mid, piece, tall) in bake(&planet, plan, &lines) {
            looms.extend(tall);
            for (n, Baked { mesh, reach, tall, tris: t }) in piece.into_iter().enumerate().filter_map(|(n, b)| Some((n, b?))) {
                tris += t;
                draws += 1;
                let e = commands.spawn((Mesh3d(meshes.add(mesh)), Transform::IDENTITY, Regional { mid, reach, tall }, ChildOf(root))).id();
                match n {
                    0 => commands.entity(e).insert(MeshMaterial3d(tins.rock[slot].clone())),
                    _ => commands.entity(e).insert((MeshMaterial3d(tins.flat[slot].clone()), NotShadowCaster)),
                };
            }
        }
        commands.entity(root).insert(Looms(looms));
        lit.0 = lamps(&planet, plan);
        hatch(&mut commands, root, &planet, plan, &tins, &mut meshes);
        pebble::toys::hang(&mut commands, root, &planet, plan, &tins, &mut meshes);
        info!("SCENERY {} things, {draws} draws, {tris} triangles in {:.0} ms", plan.items.len(), began.elapsed().as_secs_f32() * 1000.0);
    }
}

// ------------------------------------------------------------------------------ out of the way

/// Something tall, the way a lens notices it: points spread over all of it.
struct Loom {
    /// Which thing it is (the shader goes by the same number), and how high it stands.
    id: f32,
    tall: f32,
    mid: Vec3,
    reach: f32,
    dots: Vec<Vec3>,
    /// The radius of what each dot stands for.
    wide: f32,
}

#[derive(Component)]
struct Looms(Vec<Loom>);

impl Loom {
    fn of(id: f32, i: &Item, m: &MeshData, tf: Transform) -> Option<Self> {
        let tall = i.what.tall(i.size);
        // (a rock with eyes would leave them hanging there)
        if tall < 2.4 || matches!(i.what, What::Watcher | What::Windmill) {
            return None;
        }
        let (mut dots, wide) = m.dots(56);
        dots.iter_mut().for_each(|d| *d = tf.transform_point(*d));
        let mid = dots.iter().sum::<Vec3>() / dots.len() as f32;
        let reach = dots.iter().map(|d| d.distance(mid)).fold(0.0, f32::max) + wide;
        Some(Self { id, tall, mid, reach, dots, wide })
    }
}

/// The picture as `in_the_way` sees it: columns, rows.
const GLANCE: (usize, usize) = (32, 18);

struct Lens {
    eye: Vec3,
    turn: Quat,
    /// Tangents of half its width and half its height.
    half: Vec2,
    /// The hero in it: right, up, and how far off.
    him: Vec3,
}

impl Lens {
    /// Across, down, in squares of the glance; and how far off.
    fn sees(&self, at: Vec3) -> Vec3 {
        let v = self.turn * (at - self.eye);
        let far = -v.z;
        let k = far.max(0.05) * 2.0;
        Vec3::new((v.x / (k * self.half.x) + 0.5) * GLANCE.0 as f32, (0.5 - v.y / (k * self.half.y)) * GLANCE.1 as f32, far)
    }

    fn fill(&self, rows: &mut [u32; GLANCE.1], q: Vec3, wide: f32) {
        let r = (wide / (q.z.max(0.3) * 2.0 * self.half.y) * GLANCE.1 as f32).max(0.71);
        let span = |c: f32, n: usize| (((c - r).ceil().max(0.0)) as usize)..(((c + r).floor() + 1.0).clamp(0.0, n as f32) as usize);
        for y in span(q.y - 0.5, GLANCE.1) {
            for x in span(q.x - 0.5, GLANCE.0) {
                let (dx, dy) = (x as f32 + 0.5 - q.x, y as f32 + 0.5 - q.y);
                if dx * dx + dy * dy <= r * r {
                    rows[y] |= 1 << x;
                }
            }
        }
    }

    /// How much of the picture `l` takes, of all that is nearer than he is; and how much of him.
    fn in_the_way(&self, l: &Loom) -> (f32, f32) {
        let mut taken = [0u32; GLANCE.1];
        for d in &l.dots {
            let q = self.sees(*d);
            if (0.1..self.him.z - 0.8).contains(&q.z) {
                self.fill(&mut taken, q, l.wide);
            }
        }
        let mut him = [0u32; GLANCE.1];
        self.fill(&mut him, self.him, 0.8);
        let count = |f: &dyn Fn(usize) -> u32| (0..GLANCE.1).map(|y| f(y).count_ones()).sum::<u32>() as f32;
        (count(&|y| taken[y]) / (GLANCE.0 * GLANCE.1) as f32, count(&|y| taken[y] & him[y]) / count(&|y| him[y]).max(1.0))
    }
}

/// How many things may be out of the way at once.
const DUCKS: usize = 4;
/// `SceneryUniform::ducked`, nobody: x = which thing, y = how much of it is still standing, m.
const UPRIGHT: Vec4 = Vec4::new(-1.0, 0.0, 0.0, 0.0);

/// One that is (or was, or is about to be) in the way.
struct Duck {
    id: f32,
    tall: f32,
    /// 1 upright .. 0 down.
    left: f32,
    /// Seconds it has been in the way (or, below nothing, out of it).
    since: f32,
}

/// Nothing tall gets to stand in front of the lens. Two things see to that:
///
/// Whatever hides HIM has a porthole cut in it at once, a cone from the eye to where he stands,
/// so running under an arch or a mushroom never loses him.
///
/// And whatever goes on taking a fifth of the picture, or him, ducks: all of it, down to a stump,
/// and up again when the view is clear. Half a mushroom with a hole in it is a worse thing to look
/// at than none. Only when it GOES ON: what sweeps by at a run is speed, and the best of it.
///
/// Only while there IS something, because a material that changes is uploaded again.
#[allow(clippy::type_complexity)]
fn make_way(
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    cam: Query<(&Transform, &Projection), With<PlayerRig>>,
    hero: Query<(&Transform, &Visibility), (With<LocalPlayer>, Without<PlayerRig>)>,
    roots: Query<(Entity, &SceneryRoot, &Looms)>,
    tins: Res<Tins>,
    mut paint: ResMut<Assets<SceneryMaterial>>,
    mut ducks: Local<Vec<Duck>>,
    mut whose: Local<Option<Entity>>,
) {
    /// How wide the cone is: a tangent, so about ten degrees either side.
    const WIDE: f32 = 0.17;
    /// How much of the picture, or of him, is too much; and what is little enough to get up again.
    const TOO_MUCH: (f32, f32) = (0.20, 0.34);
    const ENOUGH: (f32, f32) = (0.13, 0.10);
    /// Seconds: what it is given to go by itself, and how fast it goes down and comes up.
    const PATIENCE: f32 = 0.30;
    const DOWN: f32 = 0.14;
    const UP: f32 = 0.38;
    /// What is left standing, m: he can still walk into it.
    const STUMP: f32 = 0.32;
    let Some(planet) = planet else { return };
    let mut hole = Vec4::ZERO;
    let here = roots.iter().next();
    // (another world, other things with the same numbers)
    if *whose != here.map(|h| h.0) {
        *whose = here.map(|h| h.0);
        ducks.clear();
    }
    match (cam.single(), hero.single(), here) {
        (Ok((cam, Projection::Perspective(glass))), Ok((hero, seen)), Some((_, root, looms))) if *seen != Visibility::Hidden => {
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
            if root.0.items.iter().any(hides) {
                hole = at.extend(WIDE);
            }

            let half = (glass.fov * 0.5).tan();
            let mut lens = Lens { eye, turn: cam.rotation.inverse(), half: Vec2::new(half * glass.aspect_ratio, half), him: Vec3::ZERO };
            lens.him = lens.sees(at);
            let dt = time.delta_secs();
            for l in &looms.0 {
                let known = ducks.iter().position(|d| d.id == l.id);
                // (the nearest of it is nearer than he is, or it is in nobody's way)
                let (share, him) = if l.mid.distance(eye) < l.reach + lens.him.z { lens.in_the_way(l) } else { (0.0, 0.0) };
                let most = if known.is_some_and(|k| ducks[k].left < 1.0) { ENOUGH } else { TOO_MUCH };
                let bad = share > most.0 || him > most.1;
                match known {
                    Some(k) => {
                        let d = &mut ducks[k];
                        d.since = if bad { d.since.max(0.0) + dt } else { d.since.min(0.0) - dt };
                    }
                    None if bad && ducks.len() < DUCKS => ducks.push(Duck { id: l.id, tall: l.tall, left: 1.0, since: 0.0 }),
                    None => {}
                }
            }
            for d in ducks.iter_mut() {
                let lying = d.left < 1.0;
                if d.since > if lying { 0.0 } else { PATIENCE } {
                    if !lying {
                        debug!("out of the lens: {:?}", root.0.items.get(d.id as usize).map(|i| i.what));
                    }
                    d.left = (d.left - dt / DOWN).max(0.0);
                } else if d.since < -PATIENCE && lying {
                    d.left += dt / UP;
                }
            }
            ducks.retain(|d| d.left < 1.0 || d.since >= 0.0);
        }
        _ => ducks.clear(),
    }
    let mut ducked = [UPRIGHT; DUCKS];
    for (slot, d) in ducked.iter_mut().zip(ducks.iter().filter(|d| d.left < 1.0)) {
        *slot = Vec4::new(d.id, STUMP + (d.tall + 1.5 - STUMP) * d.left * d.left * (3.0 - 2.0 * d.left), 0.0, 0.0);
    }
    let slot = PlanetKind::ALL.iter().position(|k| *k == planet.kind).unwrap_or(0);
    let tin = &tins.rock[slot];
    let was = |s: &SceneryUniform| s.hero == hole && s.ducked == ducked;
    if paint.get(tin).is_some_and(|m| !was(&m.extension.scenery)) {
        if let Some(m) = paint.get_mut(tin) {
            (m.extension.scenery.hero, m.extension.scenery.ducked) = (hole, ducked);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Something `wide` across and `tall` high, `x` metres right of and `z` metres behind him.
    fn column(x: f32, z: f32, wide: f32, tall: f32) -> Loom {
        let mut m = MeshData::new();
        m.add_cylinder(wide * 0.5, tall, 12, Transform::from_xyz(x, tall * 0.5, z), Color::WHITE);
        let (dots, wide) = m.dots(56);
        Loom { id: 1.0, tall, mid: Vec3::new(x, tall * 0.5, z), reach: tall, dots, wide }
    }

    /// The game's own camera on a flat world: 6.6 m behind him, 4.5 m up.
    fn lens() -> Lens {
        let cam = Transform::from_xyz(0.0, 4.5, 6.6).looking_at(Vec3::new(0.0, 1.6, -1.5), Vec3::Y);
        let half = (58f32.to_radians() * 0.5).tan();
        let mut lens = Lens { eye: cam.translation, turn: cam.rotation.inverse(), half: Vec2::new(half * 16.0 / 9.0, half), him: Vec3::ZERO };
        lens.him = lens.sees(Vec3::Y * 0.9);
        lens
    }

    #[test]
    fn a_stem_between_us_is_in_the_way() {
        // (0.21 of the picture and the whole of him, traced ray by ray; dots leave gaps)
        let (share, him) = lens().in_the_way(&column(0.0, 3.0, 1.6, 9.0));
        assert!(him > 0.6 && (share - 0.21).abs() < 0.06, "{share} {him}");
    }

    #[test]
    fn one_at_the_lens_is_even_if_it_hides_nobody() {
        let (share, him) = lens().in_the_way(&column(2.0, 3.6, 2.2, 9.0));
        assert!(him < 0.1 && share > 0.2, "{share} {him}");
    }

    #[test]
    fn what_he_runs_past_or_toward_is_not() {
        for (x, z) in [(0.0, -3.0), (3.0, 0.5), (-7.0, 2.0), (0.0, 9.5)] {
            let (share, him) = lens().in_the_way(&column(x, z, 1.6, 9.0));
            assert!(him < 0.1 && share < 0.13, "{x} {z}: {share} {him}");
        }
    }
}
