//! Standing a world up: what is solid on it, its rails, its plants and its lights. The shape of
//! the ground is `relief`, its skin `ground`, what stands on it `scenery`, the sky `sky`; the
//! sun turns in `daynight`; the flora's rules (thorns, spore caps) are `gimmicks`.

use crate::content::planets::PlanetKind;
use crate::relief::Terrain;
use crate::sphere;
use bevy::camera::visibility::RenderLayers;
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder};
use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

/// Everything spawned for a stage carries this for cleanup.
#[derive(Component)]
pub struct StageScoped;

/// Part of the place itself, not of what goes on in it: it outlives a finished run for the last
/// picture (`farewell`), and goes when the results do.
#[derive(Component)]
pub struct Keepsake;

/// A solid prop you can't walk through: a vertical cylinder standing on the surface,
/// stored as a surface direction + radius (meters) + how tall it blocks. Populated at
/// stage spawn; collision is resolved on the tangent plane (see `prop_collision`).
#[derive(Clone, Copy, Debug)]
pub struct PropCollider {
    pub dir: Vec3,
    pub radius: f32,
    pub height: f32,
}

/// All solid props on the current planet. Rebuilt per stage.
#[derive(Resource, Default)]
pub struct PropColliders(pub Vec<PropCollider>);

impl PropColliders {
    /// Push a point out of any prop it's inside. Returns the corrected position
    /// direction, or None if it wasn't colliding. Works on the sphere's tangent plane.
    pub fn resolve(&self, dir: Vec3, height: f32, radius: f32, planet_r: f32) -> Option<Vec3> {
        let mut out = dir;
        let mut hit = false;
        for c in &self.0 {
            let min = c.radius + radius;
            // the chord is never longer than the arc: nearly every prop is ruled out here, and
            // this runs for every enemy against every prop
            if height > c.height || (out - c.dir).length_squared() * planet_r * planet_r > min * min {
                continue; // jumped over it, or nowhere near it
            }
            let arc = out.angle_between(c.dir) * planet_r;
            if arc < min && arc > 1e-4 {
                // push straight away from the prop centre along the great circle
                let away = (out - c.dir * out.dot(c.dir)).normalize_or_zero();
                if away != Vec3::ZERO {
                    let axis = c.dir.cross(away).normalize_or_zero();
                    if axis != Vec3::ZERO {
                        out = (Quat::from_axis_angle(axis, min / planet_r) * c.dir).normalize();
                        hit = true;
                    }
                }
            }
        }
        if hit { Some(out) } else { None }
    }
}

/// Something on this world worth walking to, by name: what the scenery put where. Photo mode
/// frames them; nothing in the rules reads it.
#[derive(Clone, Copy, Debug)]
pub struct Landmark {
    pub name: &'static str,
    pub dir: Vec3,
    /// Roughly how tall it stands, in metres.
    pub size: f32,
}

#[derive(Resource, Default)]
pub struct Landmarks(pub Vec<Landmark>);

/// The active planet parameters, sampled by every system that touches the ground.
#[derive(Resource, Clone, Copy)]
pub struct CurrentPlanet {
    pub kind: PlanetKind,
    pub radius: f32,
    pub terrain: Terrain,
}

impl CurrentPlanet {
    pub fn from_kind(kind: PlanetKind) -> Self {
        let d = kind.def();
        Self {
            kind,
            radius: d.radius,
            terrain: Terrain::new(kind, d.radius, d.seed),
        }
    }
    /// Radial distance to the terrain surface along `dir`.
    pub fn surface(&self, dir: Vec3) -> f32 {
        self.terrain.surface(dir, self.radius)
    }
    pub fn surface_point(&self, dir: Vec3) -> Vec3 {
        dir * self.surface(dir)
    }
}

/// Leaving a run takes everything it built away with it, except the place itself when there is
/// a last picture to take of it (`farewell::strike` takes that).
pub fn despawn_stage(mut commands: Commands, picture: Option<Res<crate::farewell::Farewell>>, q: Query<(Entity, Has<Keepsake>), With<StageScoped>>) {
    let posing = picture.is_some_and(crate::farewell::rolling);
    for (e, keepsake) in &q {
        if !(posing && keepsake) {
            commands.entity(e).despawn();
        }
    }
}

/// Stand the current stage up: ground, scenery, flora, rails, lights. Returns the solid props
/// and the Grind-Lines for the caller to insert as resources — after
/// `interact::spawn_interactables` has placed the stage's chests and shrines clear of both.
pub fn spawn_stage(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    planet: &CurrentPlanet,
    seed: u64,
) -> (PropColliders, crate::techs::GrindLines) {
    let def = planet.kind.def();

    // The space behind the world (L6) is set with the rest of the planet's look by
    // `toon::apply_world_look`, whenever CurrentPlanet changes.

    // The ground itself is analytic (`relief`); whoever can draw hangs a skin on it (`ground`).
    commands.spawn((crate::ground::GroundRoot(planet.kind), Transform::IDENTITY, Visibility::Inherited, StageScoped, Keepsake));

    // What stands on it is planned here, on every machine and headless, because half of it is
    // in the way; `scenery` models it wherever there is a screen.
    let spines = planet.terrain.ridge_spines(planet.radius);
    let plan = crate::scenery::plan::plan(planet.kind, &planet.terrain, planet.radius, &spines, seed);
    let colliders = plan.solids.clone();
    commands.insert_resource(Landmarks(plan.landmarks.iter().map(|&(name, dir, size)| Landmark { name, dir, size }).collect()));
    let flora = grow_flora(commands, planet, &colliders, &spines, seed);
    commands.insert_resource(flora);
    commands.spawn((crate::scenery::SceneryRoot(plan), Transform::IDENTITY, Visibility::Inherited, StageScoped, Keepsake));

    // Grind-Lines (§4): the ridged crests' exposed spines, and the rail that shows them.
    // Traced from the terrain alone, so every machine lays the same rails (CLAUDE.md rule 5).
    let lines = grind_lines(planet, &colliders, spines);
    if !lines.spines.is_empty() {
        commands.spawn((
            Mesh3d(meshes.add(rail_mesh(planet, &lines))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: crate::techs::RAIL_COLOR,
                unlit: true,
                ..default()
            })),
            Transform::IDENTITY,
            StageScoped,
            Keepsake,
        ));
    }

    // The Earth itself hangs in the painted sky (`sky.rs`); its cyan fill lights Earthside only
    // (§8 Earthside/Farside, §12 "Earthrise casts cyan fill on the night side").
    if def.has_earthrise {
        let dir = crate::daynight::earth_dir();
        commands.spawn((
            DirectionalLight {
                color: Color::srgb(0.45, 0.78, 1.0),
                illuminance: crate::config::EARTHLIGHT_LUX,
                shadows_enabled: false,
                ..default()
            },
            crate::daynight::EarthFill,
            Transform::from_translation(dir * 10.0).looking_at(Vec3::ZERO, sphere::tangent_frame(dir).0),
            StageScoped,
            Keepsake,
        ));
    }

    // Sun: key light + where its disc stands. `daynight::apply_sky` turns both with the run's sun
    // every frame (and dims and shrinks them as the sun is eaten); placed at the stage's
    // dawn here so the first frame is already lit right.
    let sun = crate::daynight::sunward(planet.kind, 0.0);
    commands.spawn((
        DirectionalLight {
            color: def.sun,
            illuminance: def.light.sun_lux,
            shadows_enabled: true,
            ..default()
        },
        crate::daynight::SunLight,
        // nothing is ever further off than the horizon, so the shadows are spent on this side of
        // it; and the sun alone sees the ball that keeps the night side dark (`ground`)
        CascadeShadowConfig::from(CascadeShadowConfigBuilder { num_cascades: 3, first_cascade_far_bound: 13.0, maximum_distance: 75.0, ..default() }),
        RenderLayers::from_layers(&[0, crate::ground::SHADE_LAYER]),
        Transform::from_translation(sun * 10.0).looking_at(Vec3::ZERO, sphere::tangent_frame(sun).0),
        StageScoped,
        Keepsake,
    ));
    // The disc is drawn by the sky, from wherever `apply_sky` puts this.
    commands.spawn((
        crate::daynight::SunDisc,
        Transform::from_translation(sun * 1600.0),
        Visibility::Inherited,
        StageScoped,
        Keepsake,
    ));

    (PropColliders(colliders), lines)
}

/// The world's own plants (§8: Mars's thorns snag, the Dark Moon's caps detonate; `gimmicks`
/// has the rules). Always `def.flora` of them, because the wire names a plant by its index;
/// clear of the drop zone, the rails and whatever is solid. The roots are bare: `scenery::dress`
/// puts the leaves on.
fn grow_flora(commands: &mut Commands, planet: &CurrentPlanet, solid: &[PropCollider], rails: &[Vec<Vec3>], seed: u64) -> crate::gimmicks::WorldFlora {
    let Some((style, count)) = planet.kind.def().flora else { return default() };
    let mut rng = StdRng::seed_from_u64(seed ^ 0xF10_4A ^ planet.terrain.seed as u64);
    let near = |a: Vec3, b: Vec3, m: f32| (a - b).length_squared() < (m / planet.radius).powi(2);
    let plants = (0..count)
        .map(|_| {
            let scale = rng.gen_range(0.7..1.6);
            let mut dir = prop_dir(&mut rng, planet);
            for _ in 0..30 {
                let crowded = solid.iter().any(|c| near(c.dir, dir, c.radius + scale + 0.6)) || rails.iter().flatten().any(|p| near(*p, dir, scale + 1.2));
                if !crowded {
                    break;
                }
                dir = prop_dir(&mut rng, planet);
            }
            let rot = sphere::frame_quat(dir, sphere::tangent_frame(dir).0) * Quat::from_rotation_y(rng.gen_range(0.0..std::f32::consts::TAU));
            let entity = commands
                .spawn((Transform::from_translation(planet.surface_point(dir)).with_rotation(rot).with_scale(Vec3::splat(scale)), Visibility::Inherited, StageScoped, Keepsake))
                .id();
            crate::gimmicks::Plant { dir, scale, entity }
        })
        .collect();
    crate::gimmicks::WorldFlora { style: Some(style), plants }
}

/// The stage's Grind-Lines: the terrain's crest spines, smoothed, and cut short of every
/// solid prop — a rail never runs through a boulder, it stops before it.
fn grind_lines(planet: &CurrentPlanet, colliders: &[PropCollider], spines: Vec<Vec<Vec3>>) -> crate::techs::GrindLines {
    use crate::config::{GRIND_MIN_LEN, GRIND_PROP_CLEARANCE, GRIND_STEP};
    let min_pts = (GRIND_MIN_LEN / GRIND_STEP) as usize + 1;
    let blocked = |d: Vec3| {
        colliders.iter().any(|c| d.dot(c.dir) > ((c.radius + GRIND_PROP_CLEARANCE) / planet.radius).cos())
    };
    let mut out: Vec<Vec<Vec3>> = Vec::new();
    for mut line in spines {
        // two passes of a 3-point average: the crest trace's cross-section search leaves a
        // few centimetres of zig-zag that a rail (and a rider's camera) would feel
        for _ in 0..2 {
            let prev = line.clone();
            for i in 1..prev.len().saturating_sub(1) {
                line[i] = (prev[i - 1] + prev[i] * 2.0 + prev[i + 1]).normalize();
            }
        }
        let mut run: Vec<Vec3> = Vec::new();
        for d in line {
            if blocked(d) {
                if run.len() >= min_pts {
                    out.push(std::mem::take(&mut run));
                }
                run.clear();
            } else {
                run.push(d);
            }
        }
        if run.len() >= min_pts {
            out.push(run);
        }
    }
    crate::techs::GrindLines::new(out, planet.radius)
}

/// The rails, as ONE mesh for the whole stage: a thin glowing bar along every spine at
/// GRIND_RAIL_LIFT over the crest, on a "vertebra" fin every few metres so it reads as the
/// ridge's own exposed spine rather than a pipe laid on the ground, and a knob at each end
/// (where a rider comes off).
fn rail_mesh(planet: &CurrentPlanet, lines: &crate::techs::GrindLines) -> Mesh {
    use crate::config::GRIND_RAIL_LIFT;
    use crate::meshkit::MeshData;
    let fin = Color::srgb(0.32, 0.5, 0.56);
    let rail = |d: Vec3| planet.surface_point(d) + d * GRIND_RAIL_LIFT;
    let mut m = MeshData::new();
    for sp in &lines.spines {
        for (i, w) in sp.pts.windows(2).enumerate() {
            let (a, b) = (rail(w[0]), rail(w[1]));
            let len = (b - a).length();
            if len < 1e-4 {
                continue;
            }
            let run = (b - a) / len;
            m.add_cylinder(
                0.075,
                len + 0.03,
                6,
                Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, run)),
                Color::WHITE,
            );
            if i % 2 == 0 {
                let up = w[0];
                let h = GRIND_RAIL_LIFT + 0.35;
                m.add_box(
                    Vec3::new(0.07, h, 0.34),
                    Transform::from_translation(planet.surface_point(up) + up * (h * 0.5 - 0.3))
                        .with_rotation(sphere::frame_quat(up, run)),
                    fin,
                );
            }
        }
        for end in [sp.pts[0], sp.pts[sp.pts.len() - 1]] {
            m.add_sphere(0.16, 1, Transform::from_translation(rail(end)), Color::WHITE);
        }
    }
    m.build()
}

/// Outside the drop zone every stage starts in (see `START_CLEAR_ARC`). A pure function of
/// the direction, so it never makes two machines' layouts diverge.
fn clear_of_start(dir: Vec3, planet: &CurrentPlanet) -> bool {
    sphere::arc_dist(dir, Vec3::Y, planet.radius) > crate::config::START_CLEAR_ARC
}

/// A random placement for a prop: uniform over the sphere, re-drawn inside the drop zone.
fn prop_dir(rng: &mut impl Rng, planet: &CurrentPlanet) -> Vec3 {
    loop {
        let d = random_dir(rng);
        if clear_of_start(d, planet) {
            return d;
        }
    }
}

pub fn random_dir(rng: &mut impl Rng) -> Vec3 {
    loop {
        let v = Vec3::new(
            rng.gen_range(-1.0..1.0),
            rng.gen_range(-1.0..1.0),
            rng.gen_range(-1.0..1.0),
        );
        let l = v.length_squared();
        if l > 0.001 && l < 1.0 {
            return v / l.sqrt();
        }
    }
}
