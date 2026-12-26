//! The seven new neighbours (docs/ACT_TWO.md §2, P11). Each of them is a thing out of somebody's
//! house, and does to you what that thing is for:
//!
//! | | is | and so |
//! |---|---|---|
//! | `shroom` | a nesting doll | there is always a smaller one inside |
//! | `node` | an answering machine | beeps, and somebody comes |
//! | `wisp` | a small shy satellite | goes round you, and never comes nearer |
//! | `vacuum` | a vacuum cleaner | breathes in: gems, small enemies, you |
//! | `gnome` | a garden gnome | has not moved. Has it? |
//! | `herald` | a librarian | wants quiet, and points at who shall see to it |
//! | `pinata` | a piñata nobody hit | runs, and spills sweets |
//!
//! Built like the last seven (`bestiary`): the RULES are the host's and act for every astronaut;
//! what each is up to goes into its `EnemyVis`, which crosses on the enemy-state lane; what happens
//! once (a doll comes open, somebody is thrown) is a `NeighbourFxMsg`, said on the host and rebuilt
//! on a joiner's machine from the hazard lane (`wire`). What throws or drags an astronaut does it to
//! a joiner's own body on his own machine too, or he would be tugged back and forth between two
//! truths. What they look like is `horde/neighbours.rs`, how they stand `look`, what is drawn round
//! them `show`, what they sound like `noise`, and who comes out when it is dark `night`.

use crate::bestiary::{turn_toward, EnemyVis, PoseMemo, SelfSteered, TelegraphOwner};
use crate::config::*;
use crate::content::enemies::EnemyKind;
use crate::enemies::{self, Buried, Enemy, EnemyAssets, Stunned};
use crate::messages::*;
use crate::planet::{CurrentPlanet, PropColliders, StageScoped};
use crate::player::{InputIntent, LocalPlayer, Player, PlayerId};
use crate::run::{PlayerState, RunState};
use crate::sphere;
use bevy::ecs::system::{EntityCommands, SystemParam};
use bevy::prelude::*;
use rand::Rng;
use std::f32::consts::{PI, TAU};

use lens::{Lens, View};

pub mod climb;
pub mod film;
pub mod gnome;
pub mod herald;
pub mod lens;
pub mod look;
pub mod night;
pub mod node;
pub mod noise;
pub mod pinata;
pub mod probe;
pub mod show;
pub mod shroom;
pub mod vacuum;
pub mod wire;
pub mod wisp;

/// All seven, in the order of `EnemyKind::ALL`.
pub const KINDS: [EnemyKind; 7] = [
    EnemyKind::Splitshroom,
    EnemyKind::ChorusNode,
    EnemyKind::OrbiterWisp,
    EnemyKind::Graviton,
    EnemyKind::Tidewalker,
    EnemyKind::StaticHerald,
    EnemyKind::GlowsporeHorror,
];

pub fn is_one(kind: EnemyKind) -> bool {
    KINDS.contains(&kind)
}

/// `--dev --no-neighbours`: the game without them, which is how to find out what they do to it.
pub fn left_out() -> bool {
    static OUT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OUT.get_or_init(|| crate::dev_flag("--no-neighbours"))
}

/// What is said once about them, on every machine: here on the host, and off the hazard lane on a
/// joiner's (`from_wire`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NeighbourFx {
    /// A doll of this size came open at `dir`.
    Opened { dir: Vec3, size: u8 },
    /// A vacuum bit off more than it can chew, and coughs him up again.
    Coughed { dir: Vec3 },
    /// A vacuum broke, and its bag with it (so full, 0..1).
    Burst { dir: Vec3, full: f32 },
    /// The librarian at `from` lifts her finger: at whoever stands at `to`.
    Points { from: Vec3, to: Vec3 },
    /// A sweet was knocked out of the piñata at `dir`.
    Sweet { dir: Vec3 },
    /// The party is over: it broke, or it got away.
    PartyOver { dir: Vec3, broke: bool },
    /// Astronaut `who` (PlayerId) was thrown, along the ground and up (m/s).
    Thrown { who: u8, vel: Vec3, pop: f32 },
    /// Somebody has hold of astronaut `who`, for so long.
    Grabbed { who: u8, secs: f32 },
    /// An answering machine broke, with so many messages on it that nobody has listened to.
    Unplugged { dir: Vec3, many: u8 },
}

#[derive(Message, Clone, Copy, Debug)]
pub struct NeighbourFxMsg {
    pub fx: NeighbourFx,
    pub from_wire: bool,
}

fn say(fx: NeighbourFx) -> NeighbourFxMsg {
    NeighbourFxMsg { fx, from_wire: false }
}

/// What they actually did (host; the headless probe and the smoke read it, the game does not).
#[derive(Resource, Default, Debug)]
pub struct NeighbourTelemetry {
    pub opened: [u32; 3],
    pub hopped: u32,
    pub beeps: u32,
    pub callers: u32,
    /// Messages that came out of broken machines, a gem each.
    pub unheard: u32,
    pub laps: f32,
    pub shots: u32,
    pub bumps: u32,
    pub hops: u32,
    pub breaths: u32,
    pub dragged: f32,
    pub drag_max: f32,
    pub gems_in: u32,
    pub gems_out: u32,
    pub bodies_in: u32,
    pub bodies_out: u32,
    pub coughs: u32,
    /// Metres a gnome went while nobody looked, and while somebody did (that one stays nought:
    /// `gnome::caught` goes by the whole of its body, and not by what the rule itself looks at).
    pub crept: f32,
    pub caught_moving: f32,
    pub held: f32,
    /// Hands put out; caught at it; there, and nobody was; there, and somebody was.
    pub reached: u32,
    pub withdrawn: u32,
    pub dodged: u32,
    pub touched: u32,
    /// Others of them in the picture with it.
    pub photos: u32,
    /// Gnomes somebody has had in his picture for long enough, and those who turned up a second time.
    pub met: u32,
    pub again: u32,
    pub stones: u32,
    pub broken: u32,
    pub pointed: u32,
    pub fetched: u32,
    pub risen: u32,
    pub fetched_fastest: f32,
    pub sweets: u32,
    pub parties: u32,
    /// Piñatas that got away, and those of them who stopped being there in somebody's picture.
    pub escapes: u32,
    pub seen_off: u32,
    /// Who came with the night shift: gnomes, librarians, piñatas; and how long it was dark for them.
    pub after_dark: [u32; 3],
    pub dark: f32,
}

/// Give a freshly spawned neighbour what its rules need (`bestiary::attach`, so every way of
/// spawning one comes through here). `heading` is any way round.
pub fn attach(cmd: &mut EntityCommands, kind: EnemyKind, dir: Vec3, heading: Vec3, rng: &mut impl Rng) {
    use EnemyKind::*;
    let vis = (EnemyVis { heading, ..default() }, PoseMemo::new(dir));
    match kind {
        Splitshroom => cmd.insert((vis, shroom::Shroom::default())),
        ChorusNode => cmd.insert((vis, SelfSteered, node::Node { count: 0, cd: rng.gen_range(0.4..1.0) * NODE_EVERY })),
        OrbiterWisp => cmd.insert((vis, SelfSteered, wisp::Orbiter::new(rng.gen_range(0.25..1.0)))),
        Graviton => cmd.insert((vis, SelfSteered, vacuum::Vacuum { aim: heading, timer: rng.gen_range(0.5..2.0), ..default() })),
        Tidewalker => cmd.insert((vis, SelfSteered, gnome::Gnome { face: heading, ..default() })),
        StaticHerald => cmd.insert((vis, SelfSteered, herald::Herald { cd: rng.gen_range(1.5..3.0), ..default() })),
        GlowsporeHorror => cmd.insert((vis, SelfSteered, pinata::Pinata::default())),
        _ => cmd,
    };
}

/// What one more of `kind` costs the director beyond the one spawn he has already paid for it: a
/// whole doll is seven bodies before it is over, a vacuum is as much trouble as three. So the horde
/// stays as big and as tough as his curve says, whoever it is made of.
pub fn costs(kind: EnemyKind) -> f32 {
    match kind {
        EnemyKind::Splitshroom => 6.0,
        EnemyKind::Graviton => 2.0,
        EnemyKind::ChorusNode => 1.0,
        _ => 0.0,
    }
}

/// No more of `kind` than this are ever about at once, for one astronaut on any world.
pub fn at_most(kind: EnemyKind) -> Option<u32> {
    match kind {
        EnemyKind::Tidewalker => Some(GNOME_CAP),
        EnemyKind::StaticHerald | EnemyKind::GlowsporeHorror => Some(1),
        _ => {
            let rows = crate::content::planets::PlanetKind::ALL.into_iter().flat_map(crate::content::enemies::spawn_table);
            rows.filter(|r| r.kind == kind).map(|r| r.cap as u32).max().filter(|c| *c < u16::MAX as u32)
        }
    }
}

/// Where one of `kind` is put down, if not over the horizon with everybody else (metres).
pub fn doorstep(kind: EnemyKind) -> Option<(f32, f32)> {
    match kind {
        // it cannot come to you, so it lies where you are going, and calls
        EnemyKind::ChorusNode => Some(NODE_SPAWN_ARC),
        _ => None,
    }
}

/// Never swept up with the far stragglers when the world is full (`enemies::director_spawn`): a
/// vacuum with your gems in it does not just stop existing.
pub fn stays(kind: EnemyKind) -> bool {
    matches!(kind, EnemyKind::Graviton | EnemyKind::Tidewalker | EnemyKind::StaticHerald | EnemyKind::GlowsporeHorror)
}

// ─── what they know of an astronaut ─────────────────────────────────────────

#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub entity: Entity,
    pub pid: u8,
    pub dir: Vec3,
    pub pos: Vec3,
    pub height: f32,
    /// How fast he goes, along the ground (m/s).
    pub vel: Vec3,
    /// On a Grind-Line.
    pub rides: bool,
    pub hp: f32,
    /// How much worse than it was meant a blow is for him (a cursed helmet), one or more.
    pub frail: f32,
    /// The way his camera points (a tangent), and what he has in the picture.
    pub gaze: Vec3,
    pub view: View,
    /// The way his lamp points and how far it reaches, if it is on.
    pub lamp: Option<(Vec3, f32)>,
    /// In the dust, or in the snow of a whiteout: nobody can aim at him (`events_world::InStorm`).
    pub hidden: bool,
}

/// Every astronaut this machine moves: all of them on the host, on a joiner's only his own.
#[derive(SystemParam)]
pub struct Astronauts<'w, 's> {
    q: Query<
        'w,
        's,
        (
            Entity,
            &'static mut Player,
            &'static mut PlayerState,
            &'static PlayerId,
            &'static Transform,
            Option<&'static InputIntent>,
            Option<&'static Lens>,
            Option<&'static crate::techs::MoveTech>,
            Has<crate::events_world::InStorm>,
        ),
        Without<Enemy>,
    >,
}

impl Astronauts<'_, '_> {
    /// Those on their feet.
    pub fn marks(&self) -> Vec<Mark> {
        self.q
            .iter()
            .filter(|(_, _, ps, ..)| !ps.dead)
            .map(|(entity, p, ps, pid, tf, input, lens, tech, hidden)| {
                let gaze = gaze(p, input);
                Mark {
                    entity,
                    pid: pid.0,
                    dir: p.dir,
                    pos: tf.translation,
                    height: p.height,
                    vel: p.vel_t,
                    rides: tech.is_some_and(|t| t.grind.is_some()),
                    hp: ps.hp,
                    frail: ps.stats.damage_taken.max(1.0),
                    gaze,
                    view: lens.copied().unwrap_or_else(|| Lens::stand_in(tf.translation, p.dir, gaze)).view(tf.translation),
                    lamp: input.is_none_or(|i| i.light).then(|| (flat(p.look, p.dir), FLASHLIGHT_RANGE * (1.0 + (ps.stats.flashlight - 1.0) * 0.5))),
                    hidden,
                }
            })
            .collect()
    }

    /// Everything that anybody here is looking at: one who lies there as a Beacon has a picture, too.
    pub fn views(&self) -> Vec<View> {
        let view = |(_, p, _, _, tf, input, lens, ..): (_, &Player, _, _, &Transform, Option<&InputIntent>, Option<&Lens>, _, _)| {
            lens.copied().unwrap_or_else(|| Lens::stand_in(tf.translation, p.dir, gaze(p, input))).view(tf.translation)
        };
        self.q.iter().map(view).collect()
    }

    /// Where they lie who are not.
    pub fn down(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.q.iter().filter(|(_, _, ps, ..)| ps.dead && !ps.claimed).map(|(_, p, ..)| p.dir)
    }

    /// Nobody else gets at him for so long.
    pub fn spare(&mut self, who: Entity, secs: f32) {
        if let Ok((_, _, mut ps, ..)) = self.q.get_mut(who) {
            ps.iframes = ps.iframes.max(secs);
        }
    }

    /// ...and that is over. (What is left of a longer grace is his to keep.)
    pub fn spared(&mut self, who: Entity) {
        if let Ok((_, _, mut ps, ..)) = self.q.get_mut(who) {
            if ps.iframes < 0.15 {
                ps.iframes = 0.0;
            }
        }
    }

    pub fn throw(&mut self, who: Entity, vel: Vec3, pop: f32) {
        if let Ok((_, mut p, ..)) = self.q.get_mut(who) {
            kick(&mut p, vel, pop);
        }
    }

    /// Drag him along the ground, `to` this far (metres).
    pub fn drag(&mut self, who: Entity, to: Vec3, metres: f32, planet: &CurrentPlanet) {
        if let Ok((_, mut p, ..)) = self.q.get_mut(who) {
            let left = sphere::arc_dist(p.dir, to, planet.radius);
            p.dir = sphere::step_toward(p.dir, to, metres.min(left) / planet.surface(p.dir));
        }
    }
}

/// The way he looks, along the ground: his camera's, or for want of one his nose's.
fn gaze(p: &Player, input: Option<&InputIntent>) -> Vec3 {
    let gaze = input.map_or(Vec3::ZERO, |i| flat(i.forward, p.dir));
    if gaze == Vec3::ZERO { flat(p.look, p.dir) } else { gaze }
}

/// Every weapon he has takes a gnome for what it looks like: a garden ornament. None goes for it, and
/// nothing that goes off beside it does anything to it (`combat::Foes`, `enemies::rebuild_hash`),
/// until somebody who has it in his picture goes right up to it, or it has laid a hand on somebody
/// (`gnome::ornament`). What everybody carries by the fifth minute would have had every one of them in
/// pieces on the horizon, or behind his back, and he would never have known that there was one.
#[derive(Component)]
pub struct Ornament;

/// Somebody has got hold of him: so long yet. On every machine that moves his body.
#[derive(Component, Clone, Copy, Debug)]
pub struct Held(pub f32);

/// EVERY machine, between what he wants to do and what his body does: nothing.
pub fn held(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Player, &mut Held)>) {
    let dt = time.delta_secs();
    for (id, mut p, mut h) in &mut q {
        h.0 -= dt;
        if h.0 <= 0.0 {
            commands.entity(id).try_remove::<Held>();
            continue;
        }
        p.vel_t *= (-26.0 * dt).exp();
        p.vel_r = p.vel_r.min(0.0);
        (p.slide_timer, p.jump_buf, p.slide_buf) = (0.0, 0.0, 0.0);
    }
}

/// Off his feet: `vel` along the ground on top of what he had, `pop` upwards.
pub fn kick(p: &mut Player, vel: Vec3, pop: f32) {
    p.vel_t += vel - p.dir * vel.dot(p.dir);
    p.vel_r = p.vel_r.max(pop);
    p.grounded = false;
    p.height = p.height.max(0.05);
}

pub fn nearest(from: Vec3, marks: &[Mark]) -> Option<Mark> {
    marks.iter().copied().max_by(|a, b| a.dir.dot(from).total_cmp(&b.dir.dot(from)))
}

/// `v` along the ground at `up`, one long (nought if it pointed straight up).
pub fn flat(v: Vec3, up: Vec3) -> Vec3 {
    (v - up * v.dot(up)).normalize_or_zero()
}

/// Any way round.
fn anyhow(up: Vec3, rng: &mut impl Rng) -> Vec3 {
    let (t, b) = sphere::tangent_frame(up);
    let a = rng.gen_range(0.0..TAU);
    t * a.cos() + b * a.sin()
}

/// One step of a body that goes its own way: knocked about like anybody, out of the rocks, and its
/// legs in step with the ground it covers (`horde` reads the stride). Returns the way it went on.
fn stroll(e: &mut Enemy, way: Vec3, speed: f32, props: &PropColliders, planet: &CurrentPlanet, dt: f32) -> Vec3 {
    let r = planet.surface(e.dir);
    let (mut dir, vel) = sphere::advance(e.dir, way * speed, r, dt);
    if e.knock.length_squared() > 0.001 {
        dir = sphere::advance(dir, e.knock, r, dt).0;
    }
    e.dir = props.resolve(dir, 0.0, e.scale * 0.4, planet.radius).unwrap_or(dir);
    e.stride = (e.stride + speed * dt * crate::horde::STRIDE_RATE) % TAU;
    flat(vel, e.dir)
}

/// How far out from the core the ground is, in any direction (`CurrentPlanet::surface`).
pub type Ground<'a> = dyn Fn(Vec3) -> f32 + 'a;

/// Is anything of the ground between these two points (from the core)?
pub fn hidden(a: Vec3, b: Vec3, ground: &Ground) -> bool {
    (1..8).any(|i| {
        let p = a.lerp(b, i as f32 / 8.0);
        let r = p.length();
        r < ground(p / r)
    })
}

/// The world is there and going on: the game's own condition, which the headless one can ask too.
fn live(
    phase: Res<crate::run::RunPhase>,
    role: Res<crate::net::NetRole>,
    curtain: Option<Res<crate::curtain::Curtain>>,
    state: Res<State<crate::AppState>>,
    planet: Option<Res<CurrentPlanet>>,
) -> bool {
    *state.get() == crate::AppState::InRun && planet.is_some() && crate::world_live(phase, role, curtain)
}

/// All of them that is rules, for the game (`main.rs`) and the one without a window (`headless.rs`)
/// alike: one list, so that neither can lack what the other has.
pub struct NeighbourRules;

impl Plugin for NeighbourRules {
    fn build(&self, app: &mut App) {
        app.init_resource::<NeighbourTelemetry>()
            .init_resource::<gnome::Stones>()
            .init_resource::<night::NightShift>()
            .add_message::<NeighbourFxMsg>()
            .add_observer(shroom::comes_open)
            .add_observer(vacuum::bursts)
            .add_observer(pinata::breaks)
            .add_observer(node::unplugged)
            .add_observer(gnome::too_heavy)
            .add_observer(gnome::broken)
            .add_systems(
                Update,
                (shroom::hop, node::call, wisp::orbit, vacuum::clean, gnome::creep, herald::point, herald::hurry, pinata::run, night::shift)
                    .after(enemies::enemy_move)
                    .before(crate::bestiary::bestiary_pose)
                    .run_if(crate::net::is_simulating)
                    // (when somebody asks for silence, a vacuum cleaner is the first to be quiet)
                    .run_if(crate::bosses::loud)
                    .run_if(live),
            )
            .add_systems(
                Update,
                (
                    // a joiner is thrown by what he hears, and dragged by what he sees
                    wire::thrown.before(crate::player::player_physics).run_if(crate::net::is_client),
                    held.after(wire::thrown).after(crate::player::player_input).before(crate::player::player_physics),
                    vacuum::draught.after(wire::thrown).before(crate::player::player_physics).run_if(crate::bosses::loud),
                    climb::climb.after(crate::netenemy::drive_proxies).before(crate::horde::act).run_if(crate::net::is_client),
                    gnome::ornament.after(gnome::creep),
                    gnome::set_in_stone.after(gnome::creep),
                    gnome::cover.after(enemies::enemy_projectiles),
                    gnome::withdraw,
                    look::afloat.before(crate::bestiary::skimmer_update).run_if(crate::net::is_simulating),
                    // (it goes on when everything has stopped: a joiner's horde is stood up anew
                    // every frame, and without it a wisp would lie on the ground there)
                    look::pose.after(crate::bestiary::bestiary_pose).before(crate::horde::act),
                )
                    .run_if(live),
            )
            // (that was the picture: nobody who was in it moves before the next)
            .add_systems(Last, lens::look_through.run_if(in_state(crate::AppState::InRun)))
            // Every run has its own. The day's has the same seed however often he tries it, so the
            // seed cannot tell one try from the next: the last one's stones stood in the next one's way.
            .add_systems(OnEnter(crate::AppState::InRun), begin);
    }
}

/// A run begins: nobody of the last one is about any more.
pub fn begin(mut stones: ResMut<gnome::Stones>, mut shift: ResMut<night::NightShift>, mut told: ResMut<NeighbourTelemetry>) {
    (*stones, *shift, *told) = (default(), default(), default());
}

/// The same seed twice in one evening, as with the day's: the second time nobody has been here yet.
fn twice_the_same() -> Result<(), String> {
    use crate::AppState::{InRun, Results};
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin, NeighbourRules)).init_state::<crate::AppState>();
    let mut turn = |to: crate::AppState| {
        app.world_mut().resource_mut::<NextState<crate::AppState>>().set(to);
        app.world_mut().run_schedule(StateTransition);
        let left = (app.world().resource::<gnome::Stones>().list.len(), app.world().resource::<night::NightShift>().fresh());
        // (and an evening like any other)
        let stone = gnome::Stone { dir: Vec3::Y, face: Vec3::Z, pose: 0, scale: 1.0 };
        *app.world_mut().resource_mut::<gnome::Stones>() = gnome::Stones { of: Some((26_12_2026, 0)), list: vec![stone] };
        app.world_mut().resource_mut::<night::NightShift>().hold();
        left
    };
    for go in 1..=2 {
        let (stones, fresh) = turn(InRun);
        if stones > 0 || !fresh {
            return Err(format!("go {go} at the same seed begins with {stones} stone gnomes of the last one's (a fresh night shift: {fresh})"));
        }
        turn(Results);
    }
    Ok(())
}

/// Headless RULES.
pub fn self_check() -> Result<(), String> {
    if let Some(k) = EnemyKind::ALL.iter().find(|k| is_one(**k) != (k.index() >= 16)) {
        return Err(format!("{} is on the wrong list of neighbours", k.def().name));
    }
    twice_the_same()?;
    lens::self_check()?;
    climb::self_check()?;
    shroom::self_check()?;
    wire::self_check()?;
    node::self_check()?;
    wisp::self_check()?;
    vacuum::self_check()?;
    gnome::self_check()
}
