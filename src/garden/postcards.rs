//! THE NINE POSTCARDS (`docs/ACT_THREE.md` §8). The first man up here wrote home every so often, and
//! there was no post. So he put each card under a stone, with a small lamp by it, so that whoever
//! comes for the post would see it in the dark.
//!
//! Two on each of the first four worlds, one on the Dark Moon. They lie where they have always lain,
//! on every machine the same, and everybody finds them for himself: the lamp goes out for whoever has
//! been, the card is in his own save ([`has`]), and nobody is told. Whoever has all nine has one line
//! more to hear, from her, to the man who wrote them (`voice::ANSWER`).

use super::memory::Memory;
use crate::content::planets::PlanetKind;
use crate::ground::{Flame, Lamp, Lamps, Regional};
use crate::input::{Act, Acts};
use crate::interact::InteractPrompt;
use crate::meshkit::{at, MeshData};
use crate::messages::{Sfx, SfxMsg};
use crate::planet::{CurrentPlanet, PropColliders, StageScoped};
use crate::player::{LocalPlayer, Player};
use crate::run::{PlayerState, RunPhase, RunState};
use crate::save::MetaSave;
use crate::scenery::kit::{stone, turn_x, turn_y, Dice, Glow, Paints};
use crate::scenery::{mesh, paints, Tins};
use crate::sphere;
use crate::ui::caps::Does;
use crate::ui::finger::First;
use crate::ui::kit::{self, column, row, Kit, Motion, Script, Tape, FADED, INK, PEN};
use crate::AppState;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

/// One of them: where it lies, and what is on it.
pub struct Card {
    pub world: PlanetKind,
    /// Roughly where: from the middle of the world, on the side of it where nobody lands.
    lies: Vec3,
    pub text: &'static str,
}

const fn card(world: PlanetKind, lies: Vec3, text: &'static str) -> Card {
    Card { world, lies, text }
}

/// All of them, in the order he wrote them.
pub const CARDS: [Card; 9] = [
    card(PlanetKind::Moon, Vec3::new(0.62, -0.55, 0.56), "Day 1. I have landed. Nobody answered, so I told the flag."),
    card(PlanetKind::Moon, Vec3::new(-0.70, -0.25, -0.67), "Day 4. I waved at the Earth today. I will wave again tomorrow. It is good manners to wait."),
    card(PlanetKind::Mars, Vec3::new(0.10, -0.80, -0.59), "Day 900. It is red here. I have planted the potato. We are both trying."),
    card(PlanetKind::Mars, Vec3::new(-0.86, -0.30, 0.42), "Day 1,211. A court has found me guilty of littering. It was the flag."),
    card(PlanetKind::Pebble, Vec3::new(0.35, -0.90, 0.25), "Day 5,006. A very small world. I walked round it nine times before breakfast. There is no breakfast."),
    card(PlanetKind::Pebble, Vec3::new(-0.80, -0.12, -0.58), "Day 5,007. A hand waved to me. I was so pleased that I forgot to run."),
    card(PlanetKind::Brrrr9, Vec3::new(0.74, -0.42, -0.52), "Day 12,480. The machine here will not let me write on its ice. I only wanted to write HELLO."),
    card(PlanetKind::Brrrr9, Vec3::new(-0.30, -0.72, 0.63), "Day 14,000. I said my name today, to see if it still works. It works."),
    card(PlanetKind::DarkMoon, Vec3::new(0.16, -0.97, -0.18), "Day 22,114. I am not lost. I am between two messages."),
];
/// A save that has all of them.
pub const ALL: u16 = (1 << CARDS.len()) - 1;

/// Which of them he has found, by their numbers (0 to 8, as in [`CARDS`]): for whoever has a line to
/// hang them on.
pub fn has(save: &MetaSave) -> impl Iterator<Item = usize> + '_ {
    (0..CARDS.len()).filter(|n| found(&save.home, *n))
}

pub fn found(m: &Memory, n: usize) -> bool {
    m.cards & (1 << n) != 0
}

/// How near he has to come (m), and how long a card has been in his hand before the same finger can
/// put it away.
const REACH: f32 = 1.7;
const HELD: f32 = 0.4;
/// The stone is this wide (m), and wants so much room round it.
const ROOM: f32 = 1.1;

pub fn plugin(app: &mut App) {
    app.init_resource::<Reading>()
        .add_systems(Update, (puts_out, finds.after(crate::interact::interact_system), reads).run_if(in_state(AppState::InRun)))
        .add_systems(OnExit(AppState::InRun), |mut commands: Commands, mut r: ResMut<Reading>, q: Query<Entity, With<Page>>| {
            *r = Reading::default();
            q.iter().for_each(|e| commands.entity(e).despawn());
        });
}

/// The card he has in his hand, and for how long.
#[derive(Resource, Default)]
pub struct Reading {
    pub card: Option<usize>,
    since: f32,
}

/// A stone with a card under it.
#[derive(Component)]
pub struct Post {
    pub n: usize,
    pub dir: Vec3,
}

/// The lamp beside it, while nobody has been.
#[derive(Component)]
struct Wick;

/// Where the `n`th lies: where it always has, or, if tonight something stands on it, as near as there
/// is room.
fn lies(n: usize, solid: &PropColliders, radius: f32) -> Vec3 {
    let want = CARDS[n].lies.normalize();
    let (a, b) = sphere::tangent_frame(want);
    let open = |d: Vec3| solid.0.iter().all(|c| sphere::arc_dist(c.dir, d, radius) > c.radius + ROOM);
    (0..60)
        .map(|i| {
            let (turn, out) = (i as f32 * 2.399, 0.9 * (i as f32).sqrt());
            sphere::offset_dir(want, a * turn.cos() + b * turn.sin(), out, radius)
        })
        .find(|d| open(*d))
        .unwrap_or(want)
}

/// The stone, standing on edge against another, and a corner of card.
fn post(p: &Paints, n: usize) -> MeshData {
    let mut m = MeshData::new();
    let seed = 900 + n as u32;
    let c = p.rubble();
    stone(&mut m, Vec3::new(0.42, 0.13, 0.34), 9, 0.72, seed, at(Vec3::new(0.0, 0.30, 0.0)).with_rotation(turn_x(0.42) * turn_y(0.3)), c);
    stone(&mut m, Vec3::new(0.24, 0.22, 0.20), 8, 0.72, seed + 1, at(Vec3::new(-0.08, 0.09, -0.24)), c);
    m.add_box(Vec3::new(0.24, 0.010, 0.16), at(Vec3::new(0.02, 0.055, 0.17)).with_rotation(turn_y(0.35) * turn_x(0.10)), p.lit(0xFFF6DF));
    m
}

/// A lamp the size of a jam jar. It is one.
fn jar(p: &Paints) -> (MeshData, MeshData) {
    let (mut solid, mut light) = (MeshData::new(), MeshData::new());
    let foot = Vec3::new(0.36, 0.0, 0.24);
    solid.add_cylinder(0.062, 0.022, 12, at(foot + Vec3::Y * 0.012), p.lit(0x6B5A48));
    solid.add_cylinder(0.050, 0.030, 12, at(foot + Vec3::Y * 0.168), p.lit(0xC9A45A));
    light.add_ball(Vec3::new(0.054, 0.072, 0.054), 12, 9, at(foot + Vec3::Y * 0.092), p.glow(0xFFC46B, Glow::Flicker));
    (solid, light)
}

/// Every new world gets its stones; and a lamp by each that he has not looked under.
#[allow(clippy::too_many_arguments)]
fn puts_out(
    mut commands: Commands,
    planet: Option<Res<CurrentPlanet>>,
    solid: Option<Res<PropColliders>>,
    run: Res<RunState>,
    (tins, save): (Res<Tins>, Res<MetaSave>),
    mut lamps: ResMut<Lamps>,
    mut meshes: ResMut<Assets<Mesh>>,
    here: Query<(Entity, &Post)>,
    wicks: Query<(Entity, &ChildOf), With<Wick>>,
    mut laid: Local<Option<(u64, usize)>>,
) {
    let (Some(planet), Some(solid)) = (planet, solid) else { return };
    // (somebody has been)
    for (e, of) in &wicks {
        if let Some((_, post)) = here.get(of.parent()).ok().filter(|(_, p)| found(&save.home, p.n)) {
            commands.entity(e).try_despawn();
            lamps.0.retain(|l| l.dir != lamp_of(post.dir, planet.radius));
        }
    }
    let at_ = (run.run_seed, run.stage);
    if *laid == Some(at_) || planet.kind != run.planet() || solid.0.is_empty() {
        return;
    }
    *laid = Some(at_);
    let p = paints(planet.kind);
    for (n, _) in CARDS.iter().enumerate().filter(|(_, c)| c.world == planet.kind) {
        let dir = lies(n, &solid, planet.radius);
        let mut d = Dice::new(77 + n as u32);
        let front = Quat::from_axis_angle(dir, d.range(0.0, 6.2)) * sphere::tangent_frame(dir).0;
        let stands = Transform::from_translation(planet.surface_point(dir)).with_rotation(sphere::frame_quat(dir, front));
        let near = || Regional { mid: dir, reach: 0.9 / planet.radius, tall: 0.6 };
        let id = commands.spawn((Post { n, dir }, StageScoped, stands, Visibility::Inherited)).id();
        commands.spawn((Mesh3d(meshes.add(mesh(post(&p, n)))), MeshMaterial3d(tins.made.clone()), Transform::IDENTITY, near(), ChildOf(id)));
        let (jar, light) = jar(&p);
        commands.spawn((Mesh3d(meshes.add(mesh(jar))), MeshMaterial3d(tins.made.clone()), Transform::IDENTITY, near(), ChildOf(id)));
        if !found(&save.home, n) {
            commands.spawn((Wick, Mesh3d(meshes.add(mesh(light))), MeshMaterial3d(tins.made.clone()), Transform::IDENTITY, NotShadowCaster, near(), ChildOf(id)));
            lamps.0.push(Lamp { dir: lamp_of(dir, planet.radius), reach: 2.3, whose: Flame::Lantern });
        }
        info!("POSTCARD {n} lies at {dir:?}");
    }
}

fn lamp_of(dir: Vec3, radius: f32) -> Vec3 {
    sphere::offset_dir(dir, sphere::tangent_frame(dir).0, 0.3, radius)
}

/// He stands before it.
#[allow(clippy::too_many_arguments)]
fn finds(
    planet: Option<Res<CurrentPlanet>>,
    acts: Res<Acts>,
    me: Query<(&Player, &PlayerState), With<LocalPlayer>>,
    posts: Query<&Post>,
    mut save: ResMut<MetaSave>,
    (mut prompt, mut phase, mut reading): (ResMut<InteractPrompt>, ResMut<RunPhase>, ResMut<Reading>),
    mut sfx: MessageWriter<SfxMsg>,
) {
    let (Some(planet), Ok((p, ps))) = (planet, me.single()) else { return };
    if *phase != RunPhase::Playing || ps.dead || prompt.0.is_some() {
        return;
    }
    let Some(post) = posts.iter().find(|post| !found(&save.home, post.n) && sphere::arc_dist(post.dir, p.dir, planet.radius) < REACH) else { return };
    prompt.0 = Some("[use] Look under the stone".into());
    if acts.just(Act::Use) {
        save.home.cards |= 1 << post.n;
        save.save();
        *reading = Reading { card: Some(post.n), since: 0.0 };
        *phase = RunPhase::Modal;
        prompt.0 = None;
        sfx.write(SfxMsg(Sfx::Deal));
        crate::playlog::line(format!("POSTCARD {}", post.n));
    }
}

#[derive(Component)]
struct Page;
#[derive(Component)]
struct Away;

/// The card itself: his hand, a stamp that nobody has ever cancelled, and the number of it.
#[allow(clippy::too_many_arguments)]
fn reads(
    mut commands: Commands,
    time: Res<Time<Real>>,
    kit: Option<Res<Kit>>,
    save: Res<MetaSave>,
    mut acts: ResMut<Acts>,
    (mut reading, mut phase): (ResMut<Reading>, ResMut<RunPhase>),
    pages: Query<Entity, With<Page>>,
    away: Query<&Interaction, (Changed<Interaction>, With<Away>)>,
    mut sfx: MessageWriter<SfxMsg>,
) {
    let (Some(n), Some(kit)) = (reading.card, kit) else { return };
    // (somebody has cleared the table, or the run is over)
    if *phase != RunPhase::Modal {
        reading.card = None;
        pages.iter().for_each(|e| commands.entity(e).despawn());
        return;
    }
    if pages.is_empty() {
        let many = has(&save).count();
        commands.spawn((Page, crate::ui::clicks::Opens, crate::ui::run_overlay_root(), BackgroundColor(INK.with_alpha(0.0)), kit::Dim(0.62), GlobalZIndex(10))).with_children(|p| {
            p.spawn((crate::ui::FitToScreen::Panel, Node { align_items: AlignItems::Center, ..column(16.0) })).with_children(|p| {
                p.spawn((kit.paper(Node { width: Val::Px(620.0), min_height: Val::Px(300.0), padding: UiRect::all(Val::Px(26.0)), ..row(24.0) }), Motion::slap(-0.018, 0.0))).with_children(|p| lay(p, &kit, n));
                p.spawn(row(14.0)).with_children(|p| {
                    kit.button(p, Tape::Cream, Does::Answer(Act::Use, Act::Back), "Keep it", 20.0).insert((Away, First::default()));
                    kit.tape(p, Tape::Dull, kit::whole(&format!("{many} of {}", CARDS.len())), 15.0, 0.02);
                });
            });
        });
        return;
    }
    reading.since += time.delta_secs().min(0.1);
    let pressed = away.iter().any(|i| *i == Interaction::Pressed);
    // (nobody at the keys: it is put away by itself)
    let alone = (crate::dev_flag("--autopick") || crate::dev_flag("--botinput")) && reading.since > 3.0;
    if pressed || alone || reading.since > HELD && (acts.just(Act::Use) || acts.just(Act::Back) || acts.start()) {
        acts.spend_all();
        reading.card = None;
        *phase = RunPhase::Playing;
        pages.iter().for_each(|e| commands.entity(e).despawn());
        sfx.write(SfxMsg(Sfx::Close));
    }
}

/// What is on the card `n`: also for whoever hangs them up.
pub fn lay(p: &mut kit::Nest, kit: &Kit, n: usize) {
    const WIDE: f32 = 336.0;
    // (the day stands by itself, the way one writes it)
    let (day, words) = CARDS[n].text.split_once(". ").unwrap_or(("", CARDS[n].text));
    p.spawn(Node { width: Val::Px(WIDE), justify_content: JustifyContent::Center, ..column(12.0) }).with_children(|p| {
        p.spawn(kit.print(format!("{day}."), 19.0, FADED));
        let (words, wide) = kit.typeset(Script::Hand, words, 27.0, WIDE);
        p.spawn((Text::new(words), kit.font(&kit.hand, 27.0), TextColor(PEN), Node { max_width: wide, ..default() }));
    });
    // the line down the middle, and the side nobody has ever filled in
    p.spawn((Node { width: Val::Px(2.0), align_self: AlignSelf::Stretch, ..default() }, BackgroundColor(FADED.with_alpha(0.45))));
    p.spawn(Node { flex_grow: 1.0, align_self: AlignSelf::Stretch, align_items: AlignItems::FlexEnd, justify_content: JustifyContent::SpaceBetween, ..column(10.0) }).with_children(|p| {
        p.spawn((
            Node { width: Val::Px(74.0), height: Val::Px(88.0), border: UiRect::all(Val::Px(2.5)), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..column(2.0) },
            BorderColor::all(FADED.with_alpha(0.8)),
            BackgroundColor(kit::hex(0xE9DDBE)),
            UiTransform { rotation: Rot2::radians(0.03), ..default() },
        ))
        .with_children(|p| {
            p.spawn(kit.patch(crate::ui::patches::Patch::Sign(crate::ui::patches::Sign::Rocket), 50.0));
            p.spawn(kit.print("KOSMOS", 13.0, FADED));
        });
        p.spawn(Node { width: Val::Percent(100.0), ..column(21.0) }).with_children(|p| {
            for _ in 0..4 {
                p.spawn((Node { width: Val::Percent(100.0), height: Val::Px(2.0), ..default() }, BackgroundColor(FADED.with_alpha(0.35))));
            }
        });
    });
}

/// For the tour and the finger: a card in his hand.
pub fn show(world: &mut World, n: usize) {
    *world.resource_mut::<Reading>() = Reading { card: Some(n), since: 0.0 };
    *world.resource_mut::<RunPhase>() = RunPhase::Modal;
}

pub fn self_check() -> Result<(), String> {
    use PlanetKind::*;
    for (world, many) in [(Moon, 2), (Mars, 2), (Pebble, 2), (Brrrr9, 2), (DarkMoon, 1), (Home, 0), (Camp, 0)] {
        let here: Vec<usize> = (0..CARDS.len()).filter(|n| CARDS[*n].world == world).collect();
        if here.len() != many {
            return Err(format!("postcards: {} on {world:?}, not {many}", here.len()));
        }
        let r = world.def().radius;
        for n in &here {
            // on the far side of where he lands, and not on top of the other one, with or without a
            // stone in the way
            let free = lies(*n, &PropColliders(Vec::new()), r);
            let solid = PropColliders(vec![crate::planet::PropCollider { dir: free, radius: 2.0, height: 1.0 }]);
            let moved = lies(*n, &solid, r);
            let off = sphere::arc_dist(free, moved, r);
            if free.y > 0.0 || !(3.0..8.0).contains(&off) {
                return Err(format!("postcards: number {n} lies at {free:?}, and {off:.1} m off when something stands there"));
            }
            if here.iter().any(|m| m != n && sphere::arc_dist(free, lies(*m, &PropColliders(Vec::new()), r), r) < 0.8 * r) {
                return Err(format!("postcards: the two on {world:?} lie side by side"));
            }
        }
    }
    let m = Memory { cards: ALL, ..default() };
    if (0..CARDS.len()).any(|n| !found(&m, n)) || CARDS.iter().any(|c| !c.text.is_ascii() || !c.text.starts_with("Day ")) {
        return Err("postcards: nine of them are not all of them".into());
    }
    Ok(())
}
