//! The looks of everything the rules put on a world: the plants that bite, and whatever you
//! walk up to. The simulation spawns a bare root where the thing is (`planet::grow_flora`,
//! `interact`); this hangs a model on it, on machines that have a screen, and keeps the parts of
//! it that move in step with what the rules say. Nothing here is ever read back.

use super::kit::{turn_x, turn_y, v3, Glow, Paints};
use super::{darkmoon, helmet_of, mars, mesh, paints, things, Tins};
use crate::bestiary::MimicDisguise;
use crate::content::characters::SuitKind;
use crate::content::planets::{FloraStyle, PlanetKind};
use crate::content::Rarity;
use crate::gimmicks::WorldFlora;
use crate::ground::{seen_from, Regional};
use crate::interact::{ChargeShrine, ChestPanel, InteractKind, Interactable, Pot};
use crate::meshkit::{at, MeshData};
use crate::planet::CurrentPlanet;
use crate::player::{LocalPlayer, Player, PlayerRig};
use crate::remote::RemoteAstronaut;
use crate::run::{PlayerState, RunState};
use crate::save::MetaSave;
use crate::sphere;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::f32::consts::TAU;

pub struct DressPlugin;

impl Plugin for DressPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Wardrobe>()
            .add_systems(Update, (flora, (dress_things, dress_rings, dress_pots, (perform, shady_looks, fill_rings)).chain()))
            // the moment a thing comes into view is the moment to turn it round
            .add_systems(
                PostUpdate,
                about_face.after(crate::player::camera_rig).after(crate::photo::Posing).before(bevy::transform::TransformSystems::Propagate),
            );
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
            e.with_child((
                Mesh3d(kinds[i % kinds.len()].clone()),
                MeshMaterial3d(tins.made.clone()),
                Transform::IDENTITY,
                Regional { mid: plant.dir, reach: 0.03, tall: 2.0 },
            ));
        }
    }
}

// ------------------------------------------------------------------------------ what hangs where

/// The models of the things on this world, each made the first time one is wanted.
#[derive(Resource, Default)]
struct Wardrobe {
    kind: Option<PlanetKind>,
    made: HashMap<&'static str, Handle<Mesh>>,
}

impl Wardrobe {
    fn open(&mut self, kind: PlanetKind) {
        if self.kind != Some(kind) {
            self.kind = Some(kind);
            self.made.clear();
        }
    }
    fn get(&mut self, meshes: &mut Assets<Mesh>, name: &'static str, make: impl FnOnce(&Paints) -> MeshData) -> Handle<Mesh> {
        let kind = self.kind.unwrap_or(PlanetKind::Moon);
        self.made.entry(name).or_insert_with(|| meshes.add(mesh(make(&paints(kind))))).clone()
    }
}

/// A model on its feet: the child of a root that carries everything drawn of it. The root is
/// where the rules want it (it is what distances are measured from), a hand or two over the
/// ground and turned any old way; this puts that right.
#[derive(Component)]
struct Stand {
    dir: Vec3,
    up: Vec3,
    /// Undoes the root's own turn.
    level: Quat,
    /// How far off square-on it stands, radians.
    askew: f32,
    /// It turns whenever you are not looking, not only while you are over the horizon.
    watchful: bool,
    /// It has been near you, so it stays as it is.
    known: bool,
    seen: bool,
}

/// What a part of a model does.
#[derive(Component)]
enum Part {
    /// Lit for as long as there is something in it for you.
    Live,
    /// One of the Shady Guy's lots, there until somebody buys it.
    Goods(usize),
    /// A chest's lid (degrees open, and how fast), the loot under it, and the light round it.
    Lid(f32, f32),
    Loot,
    Seam,
    Paw,
    Door(f32),
    Swarm,
    Spark,
    Glints,
}

/// The Shady Guy's head.
#[derive(Component)]
struct Head;

/// One of the twelve posts of a charge ring, and the arc of light it lets in.
#[derive(Component)]
struct Post {
    nth: u8,
    dark: Handle<Mesh>,
    lit: Handle<Mesh>,
}
#[derive(Component)]
struct Arc(u8);

/// The colour of a thing's shaft of light. (The bible's colours, so a chest over the horizon is
/// a chest; never red or orange, which mean something else.)
fn beacon(kind: InteractKind) -> u32 {
    match kind {
        InteractKind::Chest => 0xFFDF7E,
        InteractKind::ShadyGuy => 0xB98BFF,
        InteractKind::GreedShrine => 0xF6FF9A,
        InteractKind::MagnetShrine => 0x63B4FF,
        InteractKind::Moai => 0xDCE4FF,
        InteractKind::Microwave => 0xFFF6D2,
        InteractKind::Cage => 0xD4C6FF,
        InteractKind::RewardChest | InteractKind::Hoard => 0xFFF0A8,
        // (it has a lamp)
        InteractKind::Teleporter | InteractKind::Bell => 0xFFFFFF,
    }
}

/// A shaft's light: mostly white, a breath of the colour, and not much of either. Twenty of
/// them stand on a world and none may shout, so they are all given the SAME amount of light: a
/// Moai's near-white would otherwise be three times as loud as the Shady Guy's violet.
fn veil(p: &Paints, hex: u32) -> Vec3 {
    const LUMA: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);
    let white = v3(p.glow(0xFFFFFF, Glow::Steady));
    let c = v3(p.glow(hex, Glow::Steady)).lerp(white, 0.2);
    c * (0.026 * white.dot(LUMA) / c.dot(LUMA))
}

/// How a model stands on its root.
struct Stance {
    /// How far the rules hold the root over the ground.
    over: f32,
    /// How much it leans with the ground, and how deep it has settled in it.
    lean: f32,
    sink: f32,
    /// How much of the world it takes up: metres out from its foot, metres up.
    reach: f32,
    tall: f32,
    /// How big it is, next to the model.
    size: f32,
}

impl Stance {
    fn on<'a>(&self, commands: &'a mut Commands, planet: &CurrentPlanet, root: Entity, tf: &Transform, watchful: bool) -> EntityCommands<'a> {
        let dir = tf.translation.normalize_or(Vec3::Y);
        let up = (dir - planet.terrain.slope(dir, planet.radius) * self.lean).normalize_or(dir);
        let level = tf.rotation.inverse();
        let askew = if watchful { 0.0 } else { (dir.x * 91.7 + dir.y * 47.3 + dir.z * 13.1).sin() * 0.6 };
        let foot = Transform::from_translation(level * (-dir * (self.over + self.sink)))
            .with_rotation(level * sphere::frame_quat(up, sphere::tangent_frame(dir).0))
            .with_scale(Vec3::splat(self.size));
        commands.spawn((
            Stand { dir, up, level, askew, watchful, known: false, seen: false },
            foot,
            Visibility::Inherited,
            Regional { mid: dir, reach: self.reach / planet.radius, tall: self.tall },
            ChildOf(root),
        ))
    }
}

#[allow(clippy::type_complexity)]
fn dress_things(
    mut commands: Commands,
    planet: Option<Res<CurrentPlanet>>,
    fresh: Query<(Entity, &Interactable, &Transform), Added<Interactable>>,
    save: Res<MetaSave>,
    tins: Res<Tins>,
    mut wardrobe: ResMut<Wardrobe>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(planet) = planet else { return };
    if fresh.is_empty() {
        return;
    }
    wardrobe.open(planet.kind);
    let p = paints(planet.kind);
    use InteractKind as K;
    for (root, it, tf) in &fresh {
        // (`door::look`: it stands there from the first second, whatever one can do to it)
        if matches!(it.kind, K::Bell | K::Teleporter) {
            continue;
        }
        let (over, lean, sink, reach) = match it.kind {
            K::Chest | K::RewardChest | K::Microwave => (0.25, 1.0, 0.02, 1.8),
            K::Hoard => (0.25, 1.0, 0.03, 2.6),
            K::ShadyGuy => (0.25, 0.7, 0.03, 1.6),
            K::Moai => (0.25, 0.4, 0.10, 1.6),
            _ => (0.25, 0.6, 0.0, 1.6),
        };
        let (shaft, tall, wide) = match it.kind {
            K::RewardChest => (Some(&tins.shaft), 24.0, 0.55),
            K::Hoard => (Some(&tins.shaft), 30.0, 0.80),
            _ => (Some(&tins.sign), 13.0, 0.42),
        };
        let mut get = |name: &'static str, make: &dyn Fn(&Paints) -> MeshData| wardrobe.get(&mut meshes, name, make);
        let id = Transform::IDENTITY;
        // (mesh, where, what it does, whether it is light rather than a thing)
        let mut parts: Vec<(Handle<Mesh>, Transform, Option<Part>, Option<&Handle<super::LightMaterial>>)> = Vec::new();
        match it.kind {
            K::Chest | K::RewardChest | K::Hoard => {
                let royal = it.kind != K::Chest;
                let (hull, lid, seam) = if royal { ("cache", "cache lid", "cache seam") } else { ("chest", "chest lid", "chest seam") };
                parts.push((get(hull, &|p| things::chest(p, royal).hull), id, None, None));
                parts.push((get(lid, &|p| moved(things::chest(p, royal).lid, -things::HINGE)), at(things::HINGE), Some(Part::Lid(0.0, 0.0)), None));
                parts.push((get(seam, &|p| things::chest(p, royal).seam), id, Some(Part::Seam), None));
                parts.push((get("treasure", &things::treasure), id, Some(Part::Loot), None));
                parts.push((get("glare", &|p| things::shaft(rgb_of(v3(p.glow(0xFFF1C4, Glow::Steady)) * 0.45), 0.50, 2.6)), at(Vec3::Y * 0.72), Some(Part::Loot), Some(&tins.shaft)));
            }
            K::ShadyGuy => {
                parts.push((get("shady", &things::shady), id, None, None));
                for (lot, name) in ["shady potion", "shady coins", "shady crystals"].into_iter().enumerate() {
                    parts.push((get(name, &|p| things::shady_goods(p, lot)), id, Some(Part::Goods(lot)), None));
                }
            }
            K::GreedShrine => {
                parts.push((get("greed", &things::greed), id, None, None));
                parts.push((get("greed paw", &things::greed_paw), at(things::PAW), Some(Part::Paw), None));
                parts.push((get("greed live", &things::greed_live), id, Some(Part::Live), None));
            }
            K::MagnetShrine => {
                parts.push((get("magnet", &things::magnet), id, None, None));
                parts.push((get("magnet live", &things::magnet_live), id, Some(Part::Live), Some(&tins.spark)));
                parts.push((get("magnet swarm", &things::magnet_swarm), id, Some(Part::Swarm), None));
            }
            K::Moai => {
                parts.push((get("moai", &things::moai), id, None, None));
                parts.push((get("moai live", &things::moai_live), id, Some(Part::Live), None));
            }
            K::Microwave => {
                parts.push((get("microwave", &things::microwave), id, None, None));
                parts.push((get("microwave live", &things::microwave_live), id, Some(Part::Live), None));
            }
            K::Cage => {
                parts.push((get("cage", &things::cage), id, None, None));
                parts.push((get("cage door", &things::cage_door), things::cage_hang(0.0), Some(Part::Door(0.0)), None));
                let suit = |p: &Paints| {
                    let look = SuitKind::ChimpO.look();
                    let cloth = |c: Color| rgb_of(v3(c) / p.white());
                    let mut m = things::cage_suit(p, cloth(look.suit), cloth(look.trim));
                    m.append(&helmet_of(p, SuitKind::ChimpO), things::cage_helmet().with_scale(Vec3::splat(0.95)));
                    m
                };
                parts.push((get("cage suit", &suit), id, None, None));
            }
            K::Bell | K::Teleporter => {}
        }
        if let Some(tin) = shaft {
            let light = veil(&p, beacon(it.kind)) * if matches!(it.kind, K::Hoard | K::RewardChest) { 2.4 } else { 1.0 };
            let name = match it.kind {
                K::Chest => "sign chest",
                K::ShadyGuy => "sign shady",
                K::GreedShrine => "sign greed",
                K::MagnetShrine => "sign magnet",
                K::Moai => "sign moai",
                K::Microwave => "sign microwave",
                K::Cage => "sign cage",
                K::Hoard => "sign hoard",
                K::Bell | K::Teleporter => "",
                K::RewardChest => "sign cache",
            };
            // over a thing, not through it
            let from = if matches!(it.kind, K::RewardChest | K::Hoard) { 1.3 } else { 0.0 };
            parts.push((get(name, &|_| things::shaft(rgb_of(light), wide, tall)), at(Vec3::Y * from), Some(Part::Live), Some(tin)));
        }
        // (whoever waited here had more to keep in it)
        let size = if it.kind == K::Hoard { 1.4 } else { 1.0 };
        Stance { over, lean, sink, reach, tall, size }.on(&mut commands, &planet, root, tf, it.kind == K::Moai).with_children(|s| {
            for (m, tf, part, light) in parts {
                let mut e = s.spawn((Mesh3d(m), tf));
                match light {
                    Some(tin) => e.insert(MeshMaterial3d(tin.clone())),
                    None => e.insert(MeshMaterial3d(tins.made.clone())),
                };
                if let Some(part) = part {
                    e.insert(part);
                }
            }
            if it.kind == K::ShadyGuy {
                // the bible: his hat is the colour of the best thing he has. Never miss a gold one.
                let best = it.stock.iter().map(|s| s.1).max_by_key(|r| (r.rung().is_some(), *r)).unwrap_or(Rarity::Common);
                let c = v3(best.color(save.accessibility.palette));
                let felt = p.lit(hex(c * 0.94));
                s.spawn((Head, Mesh3d(meshes.add(mesh(things::shady_head(&p, felt)))), MeshMaterial3d(tins.made.clone()), at(things::SHADY_NECK).with_rotation(turn_x(-20.0))));
            }
        });
    }
}

fn rgb_of(v: Vec3) -> Color {
    Color::linear_rgb(v.x, v.y, v.z)
}

fn hex(c: Vec3) -> u32 {
    let s = Color::linear_rgb(c.x, c.y, c.z).to_srgba().to_u8_array();
    (s[0] as u32) << 16 | (s[1] as u32) << 8 | s[2] as u32
}

fn moved(m: MeshData, by: Vec3) -> MeshData {
    let mut out = MeshData::new();
    out.append(&m, at(by));
    out
}

/// A ring of posts, each on its own bit of ground, and the circle they stand on.
fn dress_rings(
    mut commands: Commands,
    planet: Option<Res<CurrentPlanet>>,
    fresh: Query<(Entity, &Transform), Added<ChargeShrine>>,
    tins: Res<Tins>,
    mut wardrobe: ResMut<Wardrobe>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(planet) = planet else { return };
    if fresh.is_empty() {
        return;
    }
    wardrobe.open(planet.kind);
    let p = paints(planet.kind);
    let (dark, lit) = (wardrobe.get(&mut meshes, "post", |p| things::post(p, false)), wardrobe.get(&mut meshes, "post lit", |p| things::post(p, true)));
    let spark = wardrobe.get(&mut meshes, "spark", things::spark);
    let light = veil(&p, 0x7FF0DC);
    let sign = wardrobe.get(&mut meshes, "sign ring", |_| things::shaft(rgb_of(light), 0.42, 13.0));
    let (glow, faint) = (p.glow(0x8FF5E0, Glow::Steady), p.glow(0x3E9C94, Glow::Steady));
    for (root, tf) in &fresh {
        let dir = tf.translation.normalize_or(Vec3::Y);
        let home = tf.to_matrix().inverse();
        let (t, b) = sphere::tangent_frame(dir);
        let on = |a: f32, r: f32, over: f32| {
            let q = sphere::offset_dir(dir, t * a.cos() + b * a.sin(), r, planet.radius);
            planet.surface_point(q) + q * over
        };
        commands.entity(root).with_children(|c| {
            for i in 0..POSTS {
                let (a0, a1) = (i as f32 / POSTS as f32 * TAU, (i + 1) as f32 / POSTS as f32 * TAU);
                let foot = on(a0, RING_R, 0.0);
                let q = foot.normalize();
                let rot = sphere::frame_quat(q, (foot - tf.translation).normalize());
                let stood = Transform::from_matrix(home * Mat4::from_rotation_translation(rot, foot));
                let mid = q;
                c.spawn((Post { nth: i, dark: dark.clone(), lit: lit.clone() }, Mesh3d(dark.clone()), MeshMaterial3d(tins.made.clone()), stood, Regional { mid, reach: 0.01, tall: 1.0 }));
                // the line on the ground between this post and the next: always faintly there,
                // bright once its share has come in
                for (w, paint, arc) in [(0.07, faint, None), (0.12, glow, Some(Arc(i)))] {
                    let mut m = MeshData::new();
                    let n = 6;
                    for k in 0..n {
                        let (s0, s1) = (a0 + (a1 - a0) * k as f32 / n as f32, a0 + (a1 - a0) * (k + 1) as f32 / n as f32);
                        let v = [on(s0, RING_R - w, 0.06), on(s0, RING_R + w, 0.06), on(s1, RING_R + w, 0.06), on(s1, RING_R - w, 0.06)].map(|v| home.transform_point3(v));
                        m.push(&v, &[Vec3::Y; 4], &[0, 1, 2, 0, 2, 3], Transform::IDENTITY, paint);
                    }
                    let mut e = c.spawn((Mesh3d(meshes.add(mesh(m))), MeshMaterial3d(tins.twinkle.clone()), Transform::IDENTITY, Visibility::Inherited));
                    if let Some(arc) = arc {
                        e.insert((arc, Visibility::Hidden));
                    } else {
                        e.insert(Regional { mid, reach: 0.04, tall: 0.5 });
                    }
                }
            }
        });
        Stance { over: 0.2, lean: 0.0, sink: 0.0, reach: 0.6, tall: 13.0, size: 1.0 }.on(&mut commands, &planet, root, tf, false).with_children(|s| {
            s.spawn((Part::Spark, Mesh3d(spark.clone()), MeshMaterial3d(tins.made.clone()), at(Vec3::Y * 2.6)));
            s.spawn((Part::Live, Mesh3d(sign.clone()), MeshMaterial3d(tins.sign.clone()), Transform::IDENTITY));
        });
    }
}

const POSTS: u8 = 12;
/// The circle you have to stand in (`interact::charge_shrines`: 4.2 m).
const RING_R: f32 = 4.2;

fn dress_pots(
    mut commands: Commands,
    planet: Option<Res<CurrentPlanet>>,
    fresh: Query<(Entity, &Pot, &Transform), Added<Pot>>,
    tins: Res<Tins>,
    mut wardrobe: ResMut<Wardrobe>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(planet) = planet else { return };
    if fresh.is_empty() {
        return;
    }
    wardrobe.open(planet.kind);
    let looks = [
        wardrobe.get(&mut meshes, "can a", |p| things::canister(p, 0)),
        wardrobe.get(&mut meshes, "can b", |p| things::canister(p, 1)),
        wardrobe.get(&mut meshes, "can c", |p| things::canister(p, 2)),
        wardrobe.get(&mut meshes, "jar", things::jar),
    ];
    let silver = (wardrobe.get(&mut meshes, "silver", things::silver), wardrobe.get(&mut meshes, "glints", things::glints));
    for (root, pot, tf) in &fresh {
        let at = tf.translation;
        let pick = ((at.x * 3.7 + at.y * 5.3 + at.z * 7.1).sin() * 1000.0).rem_euclid(4.0) as usize;
        Stance { over: 0.3, lean: 1.0, sink: 0.03, reach: 0.6, tall: 1.2, size: 1.0 }.on(&mut commands, &planet, root, tf, false).with_children(|s| {
            s.spawn((Mesh3d(if pot.silver { silver.0.clone() } else { looks[pick].clone() }), MeshMaterial3d(tins.made.clone()), Transform::IDENTITY));
            if pot.silver {
                s.spawn((Part::Glints, Mesh3d(silver.1.clone()), MeshMaterial3d(tins.twinkle.clone()), Transform::IDENTITY));
            }
        });
    }
}

// ------------------------------------------------------------------------------ what they do

/// Seen from behind, a chest is a box. So whatever is still over the horizon stands ready to
/// face whoever comes, and stops being able to once they have. (The Moai can always.)
fn about_face(planet: Option<Res<CurrentPlanet>>, cam: Query<&Transform, (With<PlayerRig>, Without<Stand>)>, mut stands: Query<(&mut Stand, &mut Transform)>) {
    /// Metres round the planet: past this, only the light over a thing can be seen.
    const NEAR: f32 = 38.0;
    let (Some(planet), Ok(cam)) = (planet, cam.single()) else { return };
    let eye = cam.translation;
    let above = eye.normalize_or(Vec3::Y);
    for (mut s, mut tf) in &mut stands {
        let arc = above.angle_between(s.dir);
        let near = arc * planet.radius < crate::reach::share(NEAR, planet.radius);
        let to = s.dir * planet.radius - eye;
        let far = to.length();
        let sees = arc < seen_from(eye.length(), planet.radius, 3.5) && (far < 3.0 || cam.forward().dot(to / far) > 0.25);
        if (!s.known && (near || sees)) || (s.watchful && !s.seen) {
            let way = -(to - s.up * to.dot(s.up)).normalize_or(sphere::tangent_frame(s.up).0);
            let facing = Quat::from_axis_angle(s.up, s.askew) * way;
            tf.rotation = s.level * sphere::frame_quat(s.up, -facing);
        }
        if (s.known, s.seen) != (near, sees) {
            (s.known, s.seen) = (near, sees);
        }
    }
}

/// Lids, paws, doors, and the lights that go out.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn perform(
    time: Res<Time>,
    real: Res<Time<Real>>,
    run: Option<Res<RunState>>,
    hush: Res<crate::bosses::Hush>,
    me: Query<&PlayerState, With<LocalPlayer>>,
    panel: Res<ChestPanel>,
    roots: Query<(Option<&Interactable>, Option<&ChargeShrine>, Option<&MimicDisguise>)>,
    stands: Query<&ChildOf, With<Stand>>,
    mut parts: Query<(&mut Part, &ChildOf, &mut Transform, &mut Visibility, &InheritedVisibility)>,
    // (and what has the hiccups has them in the lids as well)
    (event, mut beats): (Res<crate::events::Event>, Local<crate::events::Beats>),
) {
    let t = time.elapsed_secs();
    let dt = real.delta_secs().min(0.05);
    let hic = crate::events::hiccups::pops(&event, &mut beats);
    for (mut part, on, mut tf, mut vis, seen) in &mut parts {
        // nobody is here: nothing moves (but what is hidden may have to come back)
        if !seen.get() && *vis == Visibility::Inherited {
            continue;
        }
        let root = stands.get(on.parent()).ok().map(|c| c.parent());
        let (it, ring, mimic) = root.and_then(|r| roots.get(r).ok()).unwrap_or((None, None, None));
        let spent = ring.is_some_and(|r| r.done)
            || it.is_some_and(|it| match it.kind {
                InteractKind::Microwave => run.as_ref().is_some_and(|r| r.microwave_used) && me.iter().all(|p| p.free_microwave == 0),
                InteractKind::ShadyGuy => !it.stock.is_empty() && it.stock.iter().all(|s| s.3),
                _ => it.used,
            });
        // up while somebody is looking in it, and for good once they have been
        let open = spent || (panel.open && panel.chest.is_some() && panel.chest == root);
        let mut show = |on: bool| {
            let want = if on { Visibility::Inherited } else { Visibility::Hidden };
            if *vis != want {
                *vis = want;
            }
        };
        match &mut *part {
            Part::Live => show(!spent),
            Part::Goods(lot) => show(it.is_some_and(|it| it.stock.iter().skip(*lot).step_by(3).any(|s| !s.3))),
            Part::Loot => show(open && !spent),
            Part::Seam => show(!open),
            Part::Lid(deg, speed) => {
                let want = if open { 104.0 } else { 0.0 };
                if hic && !open {
                    *speed += 1150.0;
                }
                if *deg != want || *speed != 0.0 {
                    // thrown open: past where it is going, and back
                    *speed += ((want - *deg) * 190.0 - *speed * 15.0) * dt;
                    *deg = (*deg + *speed * dt).max(0.0);
                    if (*deg - want).abs() < 0.2 && speed.abs() < 2.0 {
                        (*deg, *speed) = (want, 0.0);
                    }
                }
                let breath = mimic.map_or(0.0, |m| m.lift() * 11.0);
                let turn = turn_x(-(*deg + breath));
                if tf.rotation != turn {
                    tf.rotation = turn;
                }
            }
            Part::Paw => {
                // come in, come in; and once it has you, it has no more to say. (Nor while somebody
                // is waiting for something else than that)
                let w = (t * 3.4).sin();
                let to = if spent || hush.0 { 42.0 } else { 15.0 + 24.0 * w.signum() * w.abs().powf(0.6) };
                tf.rotation = tf.rotation.slerp(turn_x(to), (14.0 * dt).min(1.0));
            }
            Part::Door(deg) => {
                let want = if spent { 118.0 } else { 0.0 };
                if *deg != want {
                    *deg += (want - *deg) * (4.0 * dt).min(1.0);
                    if (*deg - want).abs() < 0.3 {
                        *deg = want;
                    }
                    *tf = things::cage_hang(*deg);
                }
            }
            Part::Swarm => {
                show(!spent);
                tf.rotation = Quat::from_rotation_y(t * 0.8);
                tf.translation.y = 0.06 * (t * 1.7).sin();
            }
            Part::Spark => {
                show(!spent);
                tf.translation.y = 2.6 + 0.13 * (t * 1.6).sin();
                tf.rotation = Quat::from_rotation_y(t * 1.1);
            }
            Part::Glints => tf.rotation = Quat::from_rotation_y(t * 0.45),
        }
    }
}

/// His head follows whoever is nearest, and tips back to look up at them from under the hat.
fn shady_looks(
    time: Res<Time>,
    bodies: Query<&GlobalTransform, Or<(With<Player>, With<RemoteAstronaut>)>>,
    stands: Query<&GlobalTransform, With<Stand>>,
    mut heads: Query<(&mut Transform, &ChildOf, &InheritedVisibility), With<Head>>,
) {
    let t = time.elapsed_secs();
    for (mut tf, on, seen) in &mut heads {
        let Ok(body) = stands.get(on.parent()) else { continue };
        if !seen.get() {
            continue;
        }
        let neck = body.transform_point(things::SHADY_NECK);
        let up = neck.normalize_or(Vec3::Y);
        let near = bodies.iter().map(|b| b.translation() + up * 0.6).min_by(|a, b| a.distance_squared(neck).total_cmp(&b.distance_squared(neck)));
        // otherwise he keeps an eye out
        let mut want = turn_y(38.0 * (t * 0.31).sin().powi(3)) * turn_x(-14.0);
        if let Some(n) = near.filter(|n| n.distance_squared(neck) < 16.0 * 16.0) {
            let look = body.rotation().inverse() * (n - neck).normalize_or(up);
            let yaw = look.x.atan2(look.z);
            if yaw.abs() < 2.2 {
                want = Quat::from_rotation_y(yaw.clamp(-1.3, 1.3)) * Quat::from_rotation_x(-(look.y + 0.42).clamp(0.20, 0.62));
            }
        }
        let k = (5.0 * time.delta_secs()).min(1.0);
        tf.rotation = tf.rotation.slerp(want, k);
        tf.translation.y = things::SHADY_NECK.y + 0.012 * (t * 1.9).sin();
    }
}

/// The posts light one by one as the ring fills, and the light runs on round the circle.
fn fill_rings(
    rings: Query<(&ChargeShrine, &Children)>,
    mut posts: Query<(&Post, &mut Mesh3d)>,
    mut arcs: Query<(&Arc, &mut Visibility)>,
) {
    for (ring, children) in &rings {
        let full = if ring.done { POSTS as f32 } else { ring.progress * POSTS as f32 };
        for c in children {
            if let Ok((post, mut m)) = posts.get_mut(*c) {
                let want = if full > post.nth as f32 + 0.02 { &post.lit } else { &post.dark };
                if m.0 != *want {
                    m.0 = want.clone();
                }
            } else if let Ok((arc, mut vis)) = arcs.get_mut(*c) {
                let want = if full >= arc.0 as f32 + 0.98 { Visibility::Inherited } else { Visibility::Hidden };
                if *vis != want {
                    *vis = want;
                }
            }
        }
    }
}
