//! The curtain. A cartoon begins and ends with a black screen and a hole in it, and so does
//! everything here: the hole closes on Milo, the scenery is changed in the dark, and it opens
//! on him somewhere else.
//!
//! It is also where the machinery is hidden. The renderer builds a pipeline the first time it
//! meets a new sort of body in a new sort of paint, on another thread, and until it has, that
//! body is a hole in the picture: the first hit of a run was a black star, the first elite a
//! black shape. So while it is dark everything that can turn up in a run is led past the lens
//! once, too small to see (`Understudy`), and the hole does not open before there is nothing
//! left to build. What has been past the lens once need not come again.
//!
//! Nobody has to know about it. Menus go on calling `next.set(...)`; a change of state that
//! wants the dark is held back until it is dark (`hold_the_door`). Between two worlds it is
//! `passage` that says when: there the hole closes on the round window of the door somebody has
//! gone through, for whoever can see it, and it stays dark until they have all arrived.
//!
//! Presentation only: not registered in `headless.rs`, where everything that asks for a
//! `Curtain` finds none and does not wait.

use crate::bestiary::BestiaryAssets;
use crate::door::look::Facade;
use crate::enemies::EnemyAssets;
use crate::gimmicks::{GimmickAssets, XRayMaterial};
use crate::ground::GroundMaterial;
use crate::horde::HordeMat;
use crate::items::ItemAssets;
use crate::milo::Milo;
use crate::passage;
use crate::pickups::PickupAssets;
use crate::player::{LocalPlayer, PlayerRig};
use crate::run::RunState;
use crate::scenery::{LightMaterial, SceneryMaterial};
use crate::AppState;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::renderer::RenderAdapterInfo;
use bevy::render::{Render, RenderApp, RenderSystems};
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::Arc;

/// Real seconds from dark to nothing left of it, with a face in the hole: it opens as far as
/// him, holds a beat, and goes. (Without one it does not hold.)
const SPAN: f32 = 1.05;
const PEEK: (f32, f32) = (0.24, 0.52);
/// It closes this much faster than it opens. But at the door it takes its time: somebody has to go
/// in first (seconds), and then the hole closes on the round window, stays that small for a moment,
/// a hole in the dark that is a window, and somebody puts the light out.
const SHUT_FASTER: f32 = 1.9;
const GOES_IN: f32 = 0.55;
const SHUT_AT_THE_DOOR: f32 = SPAN / (passage::LEAVES - GOES_IN);
/// The hole he looks through, in heights of the picture.
const PEEK_R: f32 = 0.145;
/// Frames in a row without anything left to build before it is believed. (The renderer is a
/// frame or two behind, and a new mesh takes one to get there.)
const STILL_FRAMES: u32 = 5;
/// Nobody is kept in the dark longer than this, nor when nothing has moved for so long. Where the
/// paint is mixed slowly (`ignition::mixes_slowly`) it is the second pair: a crowd that bites and
/// is not there to be seen is worse than the dark.
const PATIENCE: [(f32, f32); 2] = [(12.0, 2.5), (90.0, 45.0)];
/// After this much of it, something moves in the dark.
const DOTS_AFTER: f32 = 0.7;
/// A thin line of light round the hole.
const EDGE: f32 = 6.0;
pub const INK: Color = Color::srgb(0.028, 0.020, 0.052);
const LIT: Color = Color::srgb(1.0, 0.76, 0.27);

pub struct CurtainPlugin;

impl Plugin for CurtainPlugin {
    fn build(&self, app: &mut App) {
        let kitchen = Kitchen::default();
        app.insert_resource(kitchen.clone())
            .init_resource::<Curtain>()
            .add_systems(Startup, hang)
            // (states change right after PreUpdate)
            .add_systems(PreUpdate, hold_the_door.after(crate::net::receive_run_over))
            .add_systems(Update, call_for_dark.before(crate::director::stage_transition))
            .add_systems(Update, wait_in_the_dark.after(crate::director::stage_transition))
            .add_systems(Update, (company, understudies::<StandardMaterial>, understudies::<HordeMat>, understudies::<SceneryMaterial>, understudies::<LightMaterial>, understudies::<GroundMaterial>, understudies::<XRayMaterial>).run_if(dark))
            .add_systems(Update, (understudies::<crate::bits::GlowMaterial>, understudies::<crate::scenery::dust::DustMaterial>, understudies::<crate::events::bloom::sprouts::SproutMaterial>).run_if(dark))
            .add_systems(Update, send_home.run_if(not(dark)))
            .add_systems(PostUpdate, draw.before(bevy::ui::UiSystems::Layout));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(kitchen).add_systems(Render, count.in_set(RenderSystems::Cleanup));
        }
    }
}

// ------------------------------------------------------------------------------- the machine

/// What the renderer still has on the stove. Shared with its world, which runs beside ours.
#[derive(Resource, Clone, Default)]
pub struct Kitchen(Arc<Stove>);

#[derive(Default)]
struct Stove {
    cooking: AtomicUsize,
    /// Everything it ever built.
    served: AtomicUsize,
    /// Nobody should have to wait for a dish now.
    open: AtomicBool,
}

impl Kitchen {
    /// There is nothing on it.
    pub fn is_quiet(&self) -> bool {
        self.0.cooking.load(Relaxed) == 0
    }
}

fn count(cache: Res<PipelineCache>, kitchen: Res<Kitchen>, mut late: Local<HashSet<usize>>) {
    use bevy::render::render_resource::PipelineDescriptor::*;
    let (mut left, stove) = (0, &kitchen.0);
    let grumble = crate::dev_mode() && stove.open.load(Relaxed);
    for id in cache.waiting_pipelines() {
        left += 1;
        // (`--dev`: what turned up on stage without having been past the lens)
        if grumble && late.insert(id) {
            if let Some(p) = cache.pipelines().nth(id) {
                let (label, how) = match &p.descriptor {
                    RenderPipelineDescriptor(d) => {
                        // (enough to tell one sort of body in one sort of paint from another)
                        let corners: usize = d.vertex.buffers.iter().map(|b| b.attributes.len()).sum();
                        let bias = d.depth_stencil.as_ref().map(|z| (z.depth_write_enabled, z.bias.constant));
                        (d.label.clone(), format!("{corners} attributes, {:?}, depth {bias:?}, {:?}", d.primitive.topology, d.vertex.shader_defs))
                    }
                    ComputePipelineDescriptor(d) => (d.label.clone(), String::new()),
                };
                info!("CURTAIN late: {} {how}", label.unwrap_or_default());
            }
        }
    }
    stove.cooking.store(left, Relaxed);
    stove.served.store(cache.pipelines().count().saturating_sub(left), Relaxed);
}

/// The hole in the dark.
#[derive(Resource)]
pub struct Curtain {
    /// Real seconds along the opening: 0 is dark, `SPAN` is out of the picture.
    clock: f32,
    opening: bool,
    /// The state somebody asked for, until it is dark enough to go there.
    waiting: Option<AppState>,
    /// ...and it was a joiner, on his way into his host's run.
    guest: bool,
    /// They are between two worlds (`RunState::between`).
    planet: bool,
    /// Seconds in the dark; frames in a row with nothing on the stove; what was on it and since
    /// when.
    dark: f32,
    still: u32,
    stuck: (usize, f32),
    /// There is somebody to look at, and where, as parts of the picture.
    face: bool,
    at: Vec2,
    /// The round window of the door, as long as he can see it from here: where it is, as parts of
    /// the picture, and how big, in heights of it.
    door: Option<(Vec2, f32)>,
    /// He has gone in there, and the hole closes on that window instead, and is this big.
    window: Option<f32>,
    /// Nothing is left to build. (It may still be too early to open: `passage`.)
    ready: bool,
}

impl Default for Curtain {
    fn default() -> Self {
        // the lights go up on a dark house
        Self { clock: 0.0, opening: false, waiting: None, guest: false, planet: false, dark: 0.0, still: 0, stuck: (0, 0.0), face: false, at: Vec2::splat(0.5), door: None, window: None, ready: false }
    }
}

impl Curtain {
    pub fn is_dark(&self) -> bool {
        self.clock <= 0.0 && !self.opening
    }

    /// Whoever plays alone is not hurt by what he cannot see, nor on his way out of a world.
    /// (That goes for a joiner who has just lost his host, too: the world he is leaving would
    /// otherwise begin to run itself while the hole closes.)
    pub fn holds_the_world(&self) -> bool {
        self.is_dark() || self.planet || self.waiting.is_some()
    }

    /// Whatever turns up next has been past the lens.
    pub fn is_ready(&self) -> bool {
        self.is_dark() && self.ready
    }

    /// Out of the picture altogether.
    pub fn is_gone(&self) -> bool {
        self.clock >= SPAN && self.opening
    }

    fn shut(&mut self) {
        self.opening = false;
    }

    /// Dark, now.
    pub fn slam(&mut self) {
        (self.clock, self.opening, self.dark, self.still, self.stuck, self.ready) = (0.0, false, 0.0, 0, (0, 0.0), false);
    }

    /// How far the hole reaches, given a picture this high and the distance to its furthest
    /// corner.
    fn hole(&self, high: f32, far: f32) -> f32 {
        let t = (self.clock / SPAN).clamp(0.0, 1.0);
        let ease = |x: f32| x * x * (3.0 - 2.0 * x);
        if !self.face && self.window.is_none() {
            return far * t * t;
        }
        let (a, b, peek) = (PEEK.0 / SPAN, PEEK.1 / SPAN, self.window.unwrap_or(PEEK_R) * high);
        if t < a {
            peek * ease(t / a)
        } else if t < b {
            // he is alive in there
            peek * (1.0 + 0.06 * ((t - a) / (b - a) * std::f32::consts::PI).sin())
        } else {
            let k = (t - b) / (1.0 - b);
            peek + (far - peek) * k * k
        }
    }
}

fn dark(c: Res<Curtain>) -> bool {
    c.is_dark()
}

/// Which changes of scene are made in the dark.
fn through_the_dark(from: AppState, to: AppState) -> bool {
    use AppState::*;
    match (from, to) {
        // one shot, no cut: `farewell.rs`
        (InRun, Results) => false,
        (Results | InRun, _) | (_, InRun) => true,
        _ => false,
    }
}

/// Nobody goes anywhere before it is dark. And a joiner not at all if there is nothing left to go
/// into: half a second is long enough for the host to end the run, or the session, and he would
/// come down on an empty planet, or alone in somebody else's.
fn hold_the_door(
    mut c: ResMut<Curtain>,
    state: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
    (role, sync, flight): (Res<crate::net::NetRole>, Res<crate::net::RunSync>, Option<Res<crate::title::Flight>>),
) {
    // (out of the stars and in behind his back: nothing is to be hidden, `title::flight`)
    let flown = flight.is_some_and(|f| f.is_down());
    let to = match &*next {
        NextState::Pending(s) | NextState::PendingIfNeq(s) => Some(*s),
        NextState::Unchanged => None,
    };
    let guest = *role == crate::net::NetRole::Client;
    let called_off = !(guest && sync.seeded);
    if c.waiting.is_some() && c.guest && called_off {
        c.waiting = None;
        c.opening = true;
    }
    // (asked for in the last frame, called off in this one)
    if guest && called_off && *state.get() != AppState::InRun && to == Some(AppState::InRun) {
        next.reset();
        return;
    }
    match to {
        Some(to) if through_the_dark(*state.get(), to) && !c.is_dark() && !(flown && to == AppState::InRun) => {
            c.waiting = Some(to);
            c.guest = guest && to == AppState::InRun;
            c.shut();
            next.reset();
        }
        Some(_) => {
            c.waiting = None;
            if c.is_dark() {
                c.slam();
            }
        }
        None if c.is_dark() => {
            if let Some(to) = c.waiting.take() {
                c.slam();
                next.set(to);
            }
        }
        None => {}
    }
}

/// Somebody has gone through the door: dark, please. (Nobody's world runs meanwhile, so there is
/// time to do it properly on every machine.) Whoever stands at the door sees him go in first.
fn call_for_dark(mut c: ResMut<Curtain>, run: Res<RunState>, state: Res<State<AppState>>) {
    let between = run.between.filter(|_| *state.get() == AppState::InRun);
    if between.is_some() && !c.planet {
        // (the wait begins again with the world that is put up next)
        (c.dark, c.still, c.stuck, c.ready) = (0.0, 0, (0, 0.0), false);
    }
    c.planet = between.is_some();
    if between.is_some_and(|b| c.door.is_none() || b.t >= 0.0 || b.secs() >= GOES_IN) && c.opening {
        c.shut();
    }
}

/// Up, once there is nothing left to build.
pub fn wait_in_the_dark(
    time: Res<Time<Real>>,
    (state, run): (Res<State<AppState>>, Res<RunState>),
    kitchen: Res<Kitchen>,
    card: Option<Res<RenderAdapterInfo>>,
    mut c: ResMut<Curtain>,
    cast: Query<(), With<Understudy>>,
) {
    kitchen.0.open.store(c.opening && c.clock > PEEK.0, Relaxed);
    // (the world he is leaving has nothing more to show)
    let leaving = c.planet && run.between.is_some_and(|b| b.t < 0.0);
    if !c.is_dark() || leaving || c.waiting.is_some() || *state.get() == AppState::Boot {
        return;
    }
    // (a frame that took four seconds built a planet: that is not four seconds of waiting)
    let dt = time.delta_secs().min(0.1);
    let left = kitchen.0.cooking.load(Relaxed);
    c.dark += dt;
    c.still = if left == 0 { c.still + 1 } else { 0 };
    c.stuck = if left == c.stuck.0 { (left, c.stuck.1 + dt) } else { (left, 0.0) };
    let (patience, stuck) = PATIENCE[crate::ignition::mixes_slowly(card.as_deref()) as usize];
    let tired = c.dark > patience || (left > 0 && c.stuck.1 > stuck);
    c.ready |= c.still >= STILL_FRAMES || tired;
    if c.ready && !c.planet {
        info!("CURTAIN up after {:.2} s of dark: {} built, {left} still cooking, {} understudies", c.dark, kitchen.0.served.load(Relaxed), cast.iter().count());
        (c.opening, c.ready) = (true, false);
        c.dark = 0.0;
    }
}

// ----------------------------------------------------------------------------- the company

/// Somebody who will be needed later, led past the lens in the dark.
#[derive(Component)]
pub struct Understudy;

/// Paint and vertex layout: what the renderer builds a pipeline for.
fn sort_of<M: Material>(mesh: &Handle<Mesh>, paint: &Handle<M>, meshes: &Assets<Mesh>) -> (AssetId<M>, u64) {
    let mut h = DefaultHasher::new();
    match meshes.get(mesh).and_then(|m| m.try_attributes().ok().map(|a| (m.primitive_topology(), a.map(|(a, _)| a.id).collect::<Vec<_>>()))) {
        Some((shape, ids)) => {
            format!("{shape:?}").hash(&mut h);
            for id in ids {
                format!("{id:?}").hash(&mut h);
            }
        }
        // (its corners have already gone to the renderer)
        None => mesh.id().hash(&mut h),
    }
    (paint.id(), h.finish())
}

fn past_the_lens<M: Material>(commands: &mut Commands, lens: Entity, mesh: &Handle<Mesh>, paint: &Handle<M>) {
    commands.entity(lens).with_child((
        Understudy,
        Mesh3d(mesh.clone()),
        MeshMaterial3d(paint.clone()),
        Transform::from_xyz(0.0, 0.0, -2.0).with_scale(Vec3::splat(1.0e-5)),
        NoFrustumCulling,
    ));
}

/// Everybody on stage who has not been past the lens: half of a world is behind its horizon
/// when the curtain goes up, and the other half behind the camera.
fn understudies<M: Material>(
    mut commands: Commands,
    lens: Query<Entity, With<PlayerRig>>,
    meshes: Res<Assets<Mesh>>,
    stage: Query<(&Mesh3d, &MeshMaterial3d<M>), Without<Understudy>>,
    mut seen: Local<HashSet<(AssetId<M>, u64)>>,
) {
    let Ok(lens) = lens.single() else { return };
    for (mesh, paint) in &stage {
        if seen.insert(sort_of(&mesh.0, &paint.0, &meshes)) {
            past_the_lens(&mut commands, lens, &mesh.0, &paint.0);
        }
    }
}

/// And everybody who is not on stage yet: the horde, what it throws, what it drops.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn company(
    mut commands: Commands,
    lens: Query<Entity, With<PlayerRig>>,
    meshes: Res<Assets<Mesh>>,
    (enemies, loot, items, beasts, flora): (Option<Res<EnemyAssets>>, Option<Res<PickupAssets>>, Option<Res<ItemAssets>>, Option<Res<BestiaryAssets>>, Option<Res<GimmickAssets>>),
    mut done: Local<bool>,
) {
    let Ok(lens) = lens.single() else { return };
    let (Some(enemies), Some(loot), Some(items), Some(beasts), Some(flora)) = (enemies, loot, items, beasts, flora) else { return };
    if std::mem::replace(&mut *done, true) {
        return;
    }
    let mut seen = HashSet::new();
    let bodies = enemies.meshes.values().chain(enemies.coarse_meshes.values()).chain(enemies.boss_meshes.values()).chain(&enemies.bead_meshes).chain(enemies.rig_meshes.values().flatten()).chain(&enemies.prop_meshes);
    for mesh in bodies {
        for paint in [&enemies.horde_mat, &enemies.edge_mat, &enemies.ghost_night_mat] {
            if seen.insert(sort_of(mesh, paint, &meshes)) {
                past_the_lens(&mut commands, lens, mesh, paint);
            }
        }
    }
    let mut seen = HashSet::new();
    let shots = [(&enemies.proj_mesh, &enemies.proj_mat), (&enemies.proj_outline_mesh, &enemies.outline_mat)];
    let things = [
        (&items.debris_mesh, &items.debris_mat),
        (&items.hole_mesh, &items.hole_mat),
        (&items.halo_mesh, &items.halo_mat),
        (&items.ghost_mesh, &items.ghost_mat),
        (&items.glow_mesh, &items.glow_mat),
        (&beasts.mound_mesh, &beasts.mound_mat),
        (&beasts.shadow_mesh, &beasts.shadow_mat),
        (&beasts.beacon_mesh, &beasts.beacon_mat),
    ];
    for (mesh, paint) in shots.into_iter().chain(things).chain(loot.shelf()) {
        if seen.insert(sort_of(mesh, paint, &meshes)) {
            past_the_lens(&mut commands, lens, mesh, paint);
        }
    }
    past_the_lens(&mut commands, lens, &flora.cloud_mesh, &flora.cloud_mat);
    past_the_lens(&mut commands, lens, &flora.crawl_mesh, &flora.crawl_mat);
}

/// Thank you, that will be all.
fn send_home(mut commands: Commands, cast: Query<Entity, With<Understudy>>) {
    for e in &cast {
        commands.entity(e).despawn();
    }
}

// ----------------------------------------------------------------------------- the picture

#[derive(Component)]
enum Cloth {
    /// The dark, a ring so thick that nothing is left over.
    Dark,
    Edge,
    /// One of the three that say it has not crashed.
    Dot(usize),
}

fn hang(mut commands: Commands) {
    let ring = |z: i32, col: Color| {
        (
            Node { position_type: PositionType::Absolute, border_radius: BorderRadius::MAX, ..default() },
            BorderColor::all(col),
            GlobalZIndex(z),
            Pickable::IGNORE,
        )
    };
    commands.spawn((Cloth::Dark, ring(9000, INK)));
    commands.spawn((Cloth::Edge, ring(9001, LIT)));
    for i in 0..3 {
        commands.spawn((Cloth::Dot(i), Visibility::Hidden, ring(9002, Color::NONE), BackgroundColor(LIT)));
    }
}

#[allow(clippy::type_complexity)]
fn draw(
    time: Res<Time<Real>>,
    ui_scale: Res<UiScale>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut c: ResMut<Curtain>,
    lens: Query<(&Camera, &GlobalTransform), With<PlayerRig>>,
    (me, anyone): (Query<&GlobalTransform, With<LocalPlayer>>, Query<&GlobalTransform, With<Milo>>),
    (far, sitter): (Query<(&Camera, &GlobalTransform), With<crate::title::MoonEye>>, Query<&GlobalTransform, With<crate::title::Sitter>>),
    (state, run, front): (Res<State<AppState>>, Res<RunState>, Res<Facade>),
    mut cloth: Query<(&Cloth, &mut Node, &mut Visibility, &mut BackgroundColor)>,
    mut been: Local<bool>,
) {
    let Ok(win) = windows.single() else { return };
    let dt = time.delta_secs().min(0.05);
    let faster = if c.window.is_some() { SHUT_AT_THE_DOOR } else { SHUT_FASTER };
    c.clock = if c.opening { (c.clock + dt).min(SPAN) } else { (c.clock - dt * faster).max(0.0) };
    let gone = c.is_gone();
    let size = Vec2::new(win.width(), win.height()).max(Vec2::ONE);

    // it looks at him, wherever he is; at a menu it looks at the middle. (But whoever comes back up to the
    // title from down there sees the same helmet again: only that it is a good deal further off)
    let on_stage = matches!(state.get(), AppState::InRun | AppState::Results);
    *been |= on_stage;
    let up_there = far.iter().find(|(cam, _)| cam.is_active && *been && *state.get() == AppState::MainMenu).zip(sitter.iter().next()).and_then(|((cam, cam_tf), tf)| cam.world_to_viewport(cam_tf, tf.transform_point(Vec3::Y * 0.42)).ok());
    let him = me.iter().next().or_else(|| anyone.iter().next()).filter(|_| on_stage).and_then(|tf| {
        let (cam, cam_tf) = lens.single().ok()?;
        let head = tf.translation() + tf.up() * 0.42;
        cam.world_to_viewport(cam_tf, head).ok()
    });
    let him = him.or(up_there).map(|p| p / size).filter(|p| p.min_element() > 0.05 && p.max_element() < 0.95);
    // ...and if somebody has just gone through the door, then at its window, whoever can see it
    c.door = front.window().filter(|_| on_stage).and_then(|(mid, rim)| {
        let (cam, cam_tf) = lens.single().ok()?;
        (mid.distance(cam_tf.translation()) < 22.0).then_some(())?;
        let (mid, rim) = (cam.world_to_viewport(cam_tf, mid).ok()? / size, cam.world_to_viewport(cam_tf, rim).ok()? / size);
        (mid.min_element() > 0.05 && mid.max_element() < 0.95).then_some((mid, ((rim - mid) * size).length() / size.y))
    });
    match c.door.filter(|_| !c.is_dark() && run.between.is_some_and(|b| b.t < 0.0)) {
        // (the hole does not begin to close before he is in there)
        Some((at, wide)) => (c.at, c.window) = (at, Some(wide)),
        None if c.is_dark() || c.opening => c.window = None,
        None => {}
    }
    if c.window.is_none() {
        if c.is_dark() || c.clock >= SPAN * 0.98 {
            c.face = him.is_some();
            c.at = him.unwrap_or(Vec2::splat(0.5));
        } else if let Some(p) = him {
            // (he is falling, or running: the hole goes with him)
            c.at = c.at.lerp(p, 1.0 - (-14.0 * dt).exp());
        }
    }

    let mid = c.at * size;
    let far = [Vec2::ZERO, Vec2::new(size.x, 0.0), Vec2::new(0.0, size.y), size].map(|q| q.distance(mid)).into_iter().fold(0.0, f32::max) + 12.0;
    let hole = c.hole(size.y, far);
    // Logical pixels -> UI units: UiScale multiplies every Val::Px.
    let px = 1.0 / ui_scale.0.max(0.01);
    let dots = c.is_dark() && c.dark > DOTS_AFTER && !crate::passage::shows(&run);
    for (what, mut node, mut vis, mut fill) in &mut cloth {
        let (reach, thick, seen) = match what {
            Cloth::Dark => (far + 40.0, far + 40.0 - hole, !gone),
            Cloth::Edge => (hole + EDGE, EDGE, !gone && hole > 1.0),
            Cloth::Dot(_) => (size.y * 0.011, 0.0, dots),
        };
        vis.set_if_neq(if seen { Visibility::Inherited } else { Visibility::Hidden });
        if !seen {
            continue;
        }
        let mut at = mid;
        if let Cloth::Dot(i) = what {
            // one after another, a little hop
            let beat = ((c.dark - DOTS_AFTER) * 1.4 - *i as f32 * 0.16).rem_euclid(1.0);
            let hop = (beat * 2.4).min(1.0);
            at = Vec2::new(size.x * 0.5 + (*i as f32 - 1.0) * size.y * 0.042, size.y * 0.5 - (hop * std::f32::consts::PI).sin().max(0.0) * size.y * 0.022);
            fill.0 = LIT.with_alpha(((c.dark - DOTS_AFTER) * 4.0).clamp(0.0, 1.0));
        }
        (node.left, node.top) = (Val::Px((at.x - reach) * px), Val::Px((at.y - reach) * px));
        (node.width, node.height) = (Val::Px(2.0 * reach * px), Val::Px(2.0 * reach * px));
        node.border = UiRect::all(Val::Px(thick * px));
    }
}
