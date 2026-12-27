//! THE CAMP, PUT UP: every thing of it in its place, as many as there are pieces on the mast, for
//! whoever wants to stand in it (the run) or look at it from under the stars (`title`). What there is
//! is a [`House`]; a [`Yard`] with another one than it was put up from is put up anew.
//!
//! Presentation only, as is all that [`LooksPlugin`] registers: not in `headless.rs`. What is solid is the plan's
//! (`worlds::camp::stands`), and the same whatever is on the mast.

use super::looks;
use super::mast;
use super::wires;
use crate::meshkit::MeshData;
use crate::planet::CurrentPlanet;
use crate::scenery::kit::{turn_y, Paints};
use crate::scenery::{mesh, moon, Tins};
use crate::sphere;
use crate::worlds::camp::{self as ground, Spot};
use crate::worn::Parts;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;

/// What makes one camp different from another.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct House {
    /// What is on the mast: the host's.
    pub parts: Parts,
    /// The tomes on the shelf, as colours; and how many there could be.
    pub books: Vec<u32>,
    pub of: usize,
    /// How often he has woken up here.
    pub times: u32,
}

impl House {
    pub fn pieces(&self) -> usize {
        mast::count(self.parts)
    }
}

/// The root of one. (Its children are all of it.)
#[derive(Component)]
pub struct Yard {
    pub house: House,
    /// Put up: what it was put up from.
    stands: Option<House>,
    /// The cards on its line, and those who go round over it.
    pub cards: Option<usize>,
    pub ring: bool,
}

/// The one in the picture on the title page (`title`). The other one is the run's.
#[derive(Component)]
pub struct Pictured;

impl Yard {
    pub fn new(house: House) -> Self {
        Self { house, stands: None, cards: None, ring: false }
    }

    /// Everything of it stands.
    pub fn up(&self) -> bool {
        self.stands.as_ref() == Some(&self.house)
    }
}

/// A thing of it on its own feet, where it stands and life size (the title makes some of them
/// larger).
#[derive(Component, Clone, Copy)]
pub struct Stand {
    pub what: Thing,
    pub home: Transform,
    /// What it grows out of when it turns up, in its own frame: its foot, or the middle of what hangs
    /// between two others.
    pub about: Vec3,
}

impl Stand {
    /// Folded up as far as this (1: as it stands), into what it grows out of.
    pub fn grown(&self, k: f32) -> Transform {
        Transform { translation: self.home.transform_point(self.about * (1.0 - k)), rotation: self.home.rotation, scale: Vec3::splat(k) }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Thing {
    Slab,
    Shelf,
    Set,
    Chair(usize),
    Mast,
    Post,
    Dummy,
    Kettle,
    Mugs,
    Boot,
    Windmill,
    /// The washing line, and the strings of lights.
    Wires,
    Lights,
    /// What the lamp on the mast shines on.
    Beam,
    Awning,
    Lantern,
    Card(usize),
    Sock,
}

/// What a part of one does.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Does {
    /// Goes round, a little always, and more when somebody has gone by.
    Spins,
    /// Is on the mast, held at this height: knock, and it wobbles about it.
    Mast { held: f32, nth: usize },
    Flag,
    /// The lantern, and what it lights: `true` is what is there while it burns.
    Lantern(bool),
    LanternLight,
    /// The picture's own light on whoever looks at it.
    SetLight,
    /// The glass (`turtle::tube::Pane`).
    Glass,
    Dummy,
    /// Hangs from its top edge.
    Hangs(f32),
    /// A light that is only there (lumens it has when it is on).
    Light(f32),
    /// The light of the lamp on the mast, the one that one sees and the one that falls on something: which
    /// way it goes when nobody has knocked, and lumens.
    Beam(Quat, f32),
}

/// How much light a lamp here lays on the ground under it (lux), where there is not much else: a
/// string of bulbs, the one lantern, the picture on whoever sits in front of it, the lamp on the mast.
const BULBS: f32 = 2_300.0;
pub const LANTERN: f32 = 3_000.0;
pub const PICTURE: f32 = 900.0;
const ON_THE_CHAIRS: f32 = 5_200.0;

/// The world it is on, and what it is painted with.
pub struct Site<'a> {
    pub planet: &'a CurrentPlanet,
}

impl Site<'_> {
    /// So high over the ground at a spot.
    pub fn over(&self, at: Spot, high: f32) -> Vec3 {
        let dir = ground::spot(at);
        self.planet.surface_point(dir) + dir * high
    }

    /// Standing there, plumb, its front to another spot.
    pub fn stand(&self, at: Spot, to: Spot, sink: f32) -> Transform {
        let dir = ground::spot(at);
        let to = ground::spot(to);
        let facing = (to - dir * to.dot(dir)).normalize_or(sphere::tangent_frame(dir).0);
        Transform::from_translation(self.planet.surface_point(dir) - dir * sink).with_rotation(sphere::frame_quat(dir, -facing))
    }

    /// A place on the ship's hull (`scenery::moon::on_the_hull`).
    pub fn hull(&self, deg: f32, y: f32) -> Vec3 {
        let dir = ground::spot(ground::SHIP);
        let facing = Quat::from_axis_angle(dir, ground::SHIP_TURN.to_radians()) * (Vec3::Y - dir * Vec3::Y.dot(dir)).normalize_or(Vec3::Z);
        // (`scenery`: plumb, as deep as the lowest of the ground under it)
        let tf = Transform::from_translation(self.planet.surface_point(dir) - dir * 0.06).with_rotation(sphere::frame_quat(dir, -facing));
        tf.transform_point(moon::on_the_hull(deg, y))
    }

    /// Where the washing line is tied: at the ship, at the post.
    pub fn line(&self) -> [Vec3; 2] {
        let post = self.over(ground::POST, looks::POST_HIGH - 0.03);
        [self.hull(-8.0, 2.30), post]
    }
}

/// How far the washing line hangs through, with that on it.
pub const SAG: f32 = 0.20;
/// Room on it: the sock, and then the cards.
pub const CARDS: usize = 6;
pub const CARD: Vec2 = Vec2::new(0.50, 0.585);

/// Where the nth thing on the line hangs, 0..1 along it.
pub fn along_the_line(nth: usize) -> f32 {
    0.115 + 0.135 * nth as f32
}

/// The middle of a card on the line, the way it looks, and which way is up there.
pub fn card_at(site: &Site, nth: usize) -> Transform {
    let [a, b] = site.line();
    let hung = wires::hangs(a, b, SAG, along_the_line(nth + 1));
    let up = hung.normalize_or(Vec3::Y);
    let along = (b - a - up * (b - a).dot(up)).normalize_or(Vec3::X);
    // (they look back at where he comes from)
    let mut out = along.cross(up);
    if out.dot(site.over((0.0, 0.0), 0.0) - hung) < 0.0 {
        out = -out;
    }
    Transform::from_translation(hung).with_rotation(sphere::frame_quat(up, -out))
}

/// Where somebody stands who looks at the nth card and is not in the way of it: at that side of it where the
/// post is, and as near as the post lets him.
pub fn beside(site: &Site, nth: usize) -> Vec3 {
    let (card, [a, b], post) = (card_at(site, nth), site.line(), ground::spot(ground::POST));
    let along = card.rotation * Vec3::X;
    let there = |out: f32| (card.translation + along * along.dot(b - a).signum() * 0.76 + card.rotation * Vec3::Z * out).normalize_or(Vec3::Y);
    [0.50, 0.65, 0.80].map(there).into_iter().find(|at| sphere::arc_dist(*at, post, ground::RADIUS) > 0.62).unwrap_or(there(0.95))
}

/// Where the set looks.
pub fn between_the_chairs() -> Spot {
    mean(ground::SEATS[0], ground::SEATS[1])
}

const MIDDLE: Spot = (0.3, 0.4);
/// How large a circle the lamp on the mast lights, metres from its middle.
const POOL: f32 = 1.9;

pub struct Kit<'a> {
    pub meshes: &'a mut Assets<Mesh>,
    pub tins: &'a Tins,
    pub paint: Paints,
}

/// Put up everything that a camp like this one has.
pub fn put_up(commands: &mut Commands, root: Entity, house: &House, site: &Site, kit: &mut Kit) {
    let n = house.pieces();
    let (made, close) = (kit.tins.made.clone(), kit.tins.close.clone());
    let mut grown = |commands: &mut Commands, what: Thing, home: Transform, about: Vec3, parts: Vec<(MeshData, Transform, Option<Does>)>| -> Entity {
        let e = commands.spawn((Stand { what, home, about }, home, Visibility::Inherited, ChildOf(root))).id();
        for (m, tf, does) in parts {
            let m = if does == Some(Does::Glass) { m.build() } else { mesh(m) };
            let mut part = commands.spawn((Mesh3d(kit.meshes.add(m)), tf, ChildOf(e)));
            // (the glass has a paint of its own: `turtle::tube`)
            if does != Some(Does::Glass) {
                // (what the lens goes up to when he sits down is all there from close by)
                let near = matches!(what, Thing::Set | Thing::Chair(_) | Thing::Wires | Thing::Sock | Thing::Mugs);
                match what {
                    Thing::Beam => part.insert((MeshMaterial3d(kit.tins.shaft.clone()), NotShadowCaster, NotShadowReceiver)),
                    _ => part.insert(MeshMaterial3d(if near { close.clone() } else { made.clone() })),
                };
            }
            if let Some(does) = does {
                part.insert(does);
            }
        }
        e
    };
    let p = &kit.paint;
    macro_rules! stand {
        ($what:expr, $home:expr, $parts:expr $(,)?) => {
            grown(commands, $what, $home, Vec3::ZERO, $parts)
        };
        ($what:expr, $home:expr, $about:expr, $parts:expr $(,)?) => {
            grown(commands, $what, $home, $about, $parts)
        };
    }
    let id = Transform::IDENTITY;
    let still = |m: MeshData| vec![(m, id, None)];
    let light = |commands: &mut Commands, on: Entity, at: Vec3, c: Color, lumens: f32, range: f32, does: Does| {
        commands.spawn((PointLight { color: c, intensity: lumens, range, shadows_enabled: false, ..default() }, Transform::from_translation(at), does, ChildOf(on)));
    };
    let warm = Color::srgb(1.0, 0.72, 0.38);

    // ---- what is there from the first time he wakes up
    stand!(Thing::Slab, site.stand(ground::SLAB, (0.0, 3.0), 0.02), still(looks::slab(p, house.times)));
    stand!(Thing::Shelf, site.stand(ground::SHELF, (0.4, 0.4), 0.03), still(looks::shelf(p, &house.books, house.of)));
    let tv = stand!(
        Thing::Set,
        site.stand(ground::SET, between_the_chairs(), 0.02),
        vec![(looks::television(p), id, None), (looks::glass(), id, Some(Does::Glass))],
    );
    light(commands, tv, looks::PICTURE + Vec3::new(0.0, 0.05, 0.75), Color::srgb(0.55, 0.86, 1.0), 0.0, 5.5, Does::SetLight);
    let post = stand!(Thing::Post, site.stand(ground::POST, MIDDLE, 0.0), still(looks::post(p)));
    let [a, b] = site.line();
    let mut line = MeshData::new();
    wires::washing_line(&mut line, p, a, b, SAG);
    stand!(Thing::Wires, id, wires::hangs(a, b, SAG, 0.5), still(line));
    let hung = wires::hangs(a, b, SAG, along_the_line(0));
    let sock = Transform { translation: hung, rotation: card_at(site, 0).rotation, ..id };
    stand!(Thing::Sock, sock, vec![(looks::sock(p), id, Some(Does::Hangs(0.0)))]);
    stand!(Thing::Dummy, site.stand(ground::DUMMY, MIDDLE, 0.0), vec![(looks::dummy(p), id, Some(Does::Dummy))]);

    // ---- the chairs, and what else one can sit on
    let to_set = |i: usize| site.stand(ground::SEATS[i], ground::SET, 0.0);
    if n >= 1 {
        stand!(Thing::Chair(0), to_set(0), still(looks::chair(p, &looks::MINE)));
    } else {
        // (it leans there and waits; a stone does, till then)
        let set = site.stand(ground::SET, between_the_chairs(), 0.0);
        let leans = Transform::from_translation(set.transform_point(Vec3::new(-0.86, 0.0, 0.12))).with_rotation(set.rotation * turn_y(24.0));
        stand!(Thing::Chair(9), leans, still(looks::chair_folded(p)));
        stand!(Thing::Chair(0), to_set(0), still(looks::stool(p, 31)));
    }
    if n >= 5 {
        stand!(Thing::Chair(1), to_set(1), still(looks::chair(p, &looks::YOURS)));
    } else {
        stand!(Thing::Chair(1), to_set(1), still(looks::box_seat(p)));
    }
    stand!(Thing::Chair(2), to_set(2), still(looks::stool(p, 47)));
    stand!(Thing::Chair(3), to_set(3), still(looks::stool(p, 58)));

    // ---- one lamp that works sometimes; later on it is not the only one, and works
    let fork = site.stand(ground::POST, MIDDLE, 0.0);
    let hook = Transform::from_translation(fork.transform_point(Vec3::new(0.10, looks::POST_HIGH - 0.10, 0.02))).with_rotation(fork.rotation);
    let lantern = stand!(Thing::Lantern, hook, vec![(looks::lantern(p, true), id, Some(Does::Lantern(true))), (looks::lantern(p, false), id, Some(Does::Lantern(false)))]);
    light(commands, lantern, Vec3::new(0.0, -0.2, 0.25), warm, 0.0, 6.5, Does::LanternLight);
    let _ = post;

    // ---- the mast, and what is strung up to it
    let mast_at = site.stand(ground::MAST, MIDDLE, 0.0);
    let hook = site.over(ground::MAST, mast::HOOK);
    if n > 0 {
        // (it leans, as whatever one has put up by oneself)
        let leans = Transform { rotation: mast_at.rotation * Quat::from_rotation_z(-0.045), ..mast_at };
        let parts = mast::pieces(p, house.parts)
            .into_iter()
            .enumerate()
            .map(|(nth, piece)| (piece.mesh, id, Some(if piece.flag { Does::Flag } else { Does::Mast { held: piece.held, nth } })))
            .collect();
        let mast = stand!(Thing::Mast, leans, parts);
        let _ = mast;
        // the last of it: a light over two chairs
        if mast::shine(house.parts, crate::content::journey::Mast::Lamp).is_some() {
            let from = leans.transform_point(mast::LAMP - Vec3::Y * 0.10);
            let on = site.over(between_the_chairs(), 0.0);
            let far = from.distance(on);
            let aim = Transform::from_translation(from).looking_at(on, from.normalize_or(Vec3::Y));
            let lumens = crate::sets::lumens(ON_THE_CHAIRS, far);
            let beam = stand!(Thing::Beam, id, from, vec![(looks::beam(p, far, POOL), aim, Some(Does::Beam(aim.rotation, 0.0)))]);
            commands.spawn((
                SpotLight { color: Color::srgb(1.0, 0.82, 0.52), intensity: lumens, range: far + 4.0, outer_angle: (POOL / far).atan(), inner_angle: (0.55 * POOL / far).atan(), shadows_enabled: false, ..default() },
                aim,
                Does::Beam(aim.rotation, lumens),
                ChildOf(beam),
            ));
        }
    }
    let roof = site.over((0.0, 7.0), 2.78);
    let nose = site.hull(20.0, 2.38);
    let mut strings = MeshData::new();
    let mut lit: Vec<Vec3> = Vec::new();
    if n >= 1 {
        wires::lights(&mut strings, p, hook, roof, 0.55, 0);
        lit.extend(wires::glow_at(hook, roof, 0.55));
    }
    if n >= 3 {
        wires::lights(&mut strings, p, roof, nose, 0.42, 2);
        lit.extend(wires::glow_at(roof, nose, 0.42));
    }
    // ---- a roof over the books
    let (high, low, feet) = awning_over(site);
    if n >= 2 {
        let mut cloth = MeshData::new();
        wires::awning(&mut cloth, p, high, low, feet);
        stand!(Thing::Awning, id, (low[0] + low[1]) * 0.5, still(cloth));
        if n >= 3 {
            wires::lights(&mut strings, p, low[0], low[1], 0.10, 1);
            lit.extend(wires::glow_at(low[0], low[1], 0.1));
        }
    }
    if n >= 1 {
        let wires = stand!(Thing::Lights, id, (hook + roof) * 0.5, still(strings));
        for at in lit {
            let up = at.normalize_or(Vec3::Y);
            let at = at - up * 0.35;
            let lumens = crate::sets::lumens(BULBS, at.distance(site.planet.surface_point(up)));
            light(commands, wires, at, warm, lumens, 7.0, Does::Light(lumens));
        }
    }

    // ---- small things
    if n >= 2 {
        stand!(Thing::Kettle, site.stand(ground::KETTLE, MIDDLE, 0.0), vec![(looks::kettle(p), Transform::from_rotation(turn_y(-28.0)), None)]);
        stand!(Thing::Boot, site.stand(ground::BOOT, (0.4, 0.8), 0.0), still(looks::boot(p)));
    }
    if n >= 3 {
        stand!(
            Thing::Windmill,
            site.stand(ground::WINDMILL, (0.0, -2.0), 0.0),
            vec![(looks::windmill_stick(p), id, None), (looks::windmill(p), Transform::from_translation(looks::WINDMILL_HUB), Some(Does::Spins))],
        );
    }
    if n >= 4 {
        stand!(Thing::Mugs, site.stand(ground::MUGS, MIDDLE, 0.0), still(looks::mugs(p)));
    }
}

fn mean(a: Spot, b: Spot) -> Spot {
    ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5)
}

/// The awning's corners: at the ship, on its poles, and the feet of those.
fn awning_over(site: &Site) -> ([Vec3; 2], [Vec3; 2], [Vec3; 2]) {
    let feet = ground::AWNING;
    let on = |i: usize| site.over(feet[i], 2.02 + 0.10 * i as f32);
    // (behind the hole in it, which is to be seen)
    ([site.hull(146.0, 2.22), site.hull(97.0, 2.40)], [on(0), on(1)], [site.over(feet[0], 0.0), site.over(feet[1], 0.0)])
}

/// Put up what has not been put up, or not like that.
pub fn keep(mut commands: Commands, mut yards: Query<(Entity, &mut Yard)>, tins: Res<Tins>, mut meshes: ResMut<Assets<Mesh>>, mut planet: Local<Option<CurrentPlanet>>) {
    for (root, mut yard) in &mut yards {
        if yard.up() {
            continue;
        }
        let planet = planet.get_or_insert_with(|| CurrentPlanet::from_kind(crate::content::planets::PlanetKind::Camp));
        commands.entity(root).despawn_related::<Children>();
        let house = yard.house.clone();
        let mut kit = Kit { meshes: &mut meshes, tins: &tins, paint: crate::scenery::paints(crate::content::planets::PlanetKind::Camp) };
        put_up(&mut commands, root, &house, &Site { planet }, &mut kit);
        info!("CAMP put up with {} pieces, {} of {} tomes", house.pieces(), house.books.len(), house.of);
        (yard.stands, yard.cards, yard.ring) = (Some(house), None, false);
    }
}

/// All that is to be seen of a camp.
pub struct LooksPlugin;

impl Plugin for LooksPlugin {
    fn build(&self, app: &mut App) {
        use super::{alive, line, page, porch, ring, view};
        page::looks(app);
        app.init_resource::<line::Album>()
            .init_resource::<view::Lens>()
            .add_systems(Update, stand_here.before(keep).run_if(in_state(crate::AppState::InRun)).run_if(super::here).run_if(resource_equals(super::HostIsHere(true))))
            // (the one in the picture on the title page is as much alive as the other)
            .add_systems(Update, ((keep, line::hang, line::develop).chain(), alive::move_things, ring::hang, ring::turn, view::glaze, view::tune).run_if(any_with_component::<Yard>))
            .add_systems(Update, (alive::breathe, alive::knees, view::tap.after(crate::player::gather_local_input)).run_if(in_state(crate::AppState::InRun)).run_if(super::here))
            .add_systems(Update, porch::wait.run_if(in_state(crate::AppState::InRun)))
            .add_systems(Update, view::looks_up.after(crate::milo::animate).run_if(in_state(crate::AppState::InRun)).run_if(super::here))
            .add_systems(Update, view::chatter.run_if(in_state(crate::AppState::InRun).and(crate::world_live)).run_if(super::here))
            .add_systems(
                PostUpdate,
                (view::lean_in, view::light_it, alive::make_way)
                    .chain()
                    .after(crate::player::camera_rig)
                    .after(crate::photo::Posing)
                    .before(TransformSystems::Propagate)
                    .run_if(in_state(crate::AppState::InRun))
                    .run_if(super::here),
            );
    }
}

/// A camp with that on its mast, and what else this machine's man has brought to it.
pub fn house_of(parts: Parts, save: &crate::save::MetaSave) -> House {
    House { parts, books: books(save), of: crate::content::tomes::TomeKind::ALL.len(), times: save.counters.runs_started as u32 }
}

/// The camp of the run.
fn stand_here(mut commands: Commands, host: Res<super::Host>, save: Res<crate::save::MetaSave>, mut yards: Query<&mut Yard, Without<Pictured>>) {
    let house = house_of(host.0, &save);
    match yards.iter_mut().next() {
        None => {
            commands.spawn((Yard::new(house), Transform::IDENTITY, Visibility::Inherited, crate::planet::StageScoped));
        }
        Some(mut yard) => {
            if yard.house != house {
                yard.house = house;
            }
        }
    }
}

/// The backs of the tomes that are his, in the order of the table.
pub fn books(save: &crate::save::MetaSave) -> Vec<u32> {
    use crate::content::tomes::TomeKind;
    const CLOTH: [u32; 7] = [0xE8695A, 0x5CCBB0, 0xF3CC5E, 0x6C8FE0, 0xB98BE8, 0xF7ECD2, 0xF28C48];
    TomeKind::ALL.iter().enumerate().filter(|(_, t)| save.tome_levels.get(t).is_some_and(|l| *l > 0)).map(|(i, _)| CLOTH[(i * 3 + i / 7) % CLOTH.len()]).collect()
}
