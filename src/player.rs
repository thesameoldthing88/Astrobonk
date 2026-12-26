//! The astronaut: spherical-gravity kinematic controller (walk / jump / slide / bunny-hop)
//! and the orbiting third-person camera rig.

use crate::config::*;
use crate::content::characters::Passive;
use crate::fx::Shake;
use crate::planet::{CurrentPlanet, StageScoped};
use crate::run::{PlayerState, RunPhase, RunState};
use crate::sphere;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

#[derive(Component, Clone)]
pub struct Player {
    pub dir: Vec3,     // unit direction from planet core
    pub height: f32,   // above terrain
    pub vel_t: Vec3,   // world-space tangent velocity
    pub vel_r: f32,    // radial velocity
    pub grounded: bool,
    pub facing: Vec3,  // tangent unit vector: the aim, instant
    /// The way the drawn body points: it turns after `facing`, so a flick of the stick reads
    /// as a body turning and not as a sprite flipping.
    pub look: Vec3,
    pub jumps_used: i32,
    pub slide_timer: f32,
    /// Seconds into the slide under way: past SLIDE_TIME it is coasting on the held key.
    pub slide_age: f32,
    pub slide_cd: f32,
    pub land_timer: f32, // time since landing (for bhop window)
    /// Grace after leaving footing without jumping, in which a jump still counts as from the
    /// ground (off a lip, off the end of a Grind-Line).
    pub coyote: f32,
    /// A jump and a slide pressed a moment before landing, kept until the boots touch.
    pub jump_buf: f32,
    pub slide_buf: f32,
    /// Rising on a jump the key can still cut short. A ramp's throw or an uppercut is not
    /// yours to cut.
    pub rising: bool,
    /// How fast the ground under a running body climbs (m/s, smoothed): what a lip throws
    /// it with, and what a jump off a ramp adds.
    pub climb: f32,
    /// The last touchdown's fall speed, for whoever answers it with squash, dust or a thud.
    pub impact: f32,
    /// Touchdowns, air jumps and lip throws so far: counters, so presentation sees each one
    /// once however the frames fall.
    pub landings: u32,
    pub air_jumps: u32,
    pub launches: u32,
}

impl Player {
    /// A body standing still at `dir`, facing along `facing` (or any tangent).
    pub fn standing(dir: Vec3, facing: Vec3) -> Self {
        let facing = facing.try_normalize().unwrap_or_else(|| sphere::tangent_frame(dir).0);
        Self {
            dir,
            height: 0.0,
            vel_t: Vec3::ZERO,
            vel_r: 0.0,
            grounded: true,
            facing,
            look: facing,
            jumps_used: 0,
            slide_timer: 0.0,
            slide_age: 0.0,
            slide_cd: 0.0,
            land_timer: 10.0,
            coyote: 0.0,
            jump_buf: 0.0,
            slide_buf: 0.0,
            rising: false,
            climb: 0.0,
            impact: 0.0,
            landings: 0,
            air_jumps: 0,
            launches: 0,
        }
    }
}

/// Which player this astronaut belongs to. 0 = local/host; 1.. = joined peers.
/// The netcode layer replicates inputs and state keyed on this id.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct PlayerId(pub u8);

/// Marks the astronaut this machine drives (exactly one, even in co-op).
#[derive(Component)]
pub struct LocalPlayer;

/// A cheap copy of one astronaut's position, taken once per system before any mutable
/// loop. Enemy systems iterate up to ENEMY_CAP entities, and Bevy forbids reading the
/// player query inside a `&mut` loop over an overlapping archetype (B0001) — so every
/// "who do I target?" site snapshots into a Vec first.
#[derive(Clone, Copy)]
pub struct AstronautSnap {
    pub entity: Entity,
    pub dir: Vec3,
    pub pos: Vec3,
}

/// The astronaut closest to `from_dir` along the surface.
/// GREAT-CIRCLE distance, never `Vec3::distance`: on a 105-160m planet the straight-line
/// chord badly under-reads for anything past a short hop, so two players on opposite sides
/// would compare wrongly.
pub fn nearest_astronaut(from_dir: Vec3, list: &[AstronautSnap], radius: f32) -> Option<AstronautSnap> {
    list.iter().copied().min_by(|a, b| {
        crate::sphere::arc_dist(from_dir, a.dir, radius)
            .total_cmp(&crate::sphere::arc_dist(from_dir, b.dir, radius))
    })
}

/// One frame of movement intent for an astronaut. The LOCAL player's is filled from
/// keyboard/mouse; a REMOTE player's is filled from their PlayerInputMsg on the host.
/// Movement then consumes this identically either way, so there is exactly one
/// authoritative copy of the movement rules.
///
/// Edges live one frame (`techs::consume_edge_intents` spends them after movement has).
#[derive(Component, Clone, Copy, Debug)]
pub struct InputIntent {
    pub wish: Vec3,       // desired move dir, world-space tangent, normalized
    /// Camera forward (tangent). Aim is auto-target / `Player.facing`, not this; it is the
    /// axis an Antipode Blink turns momentum about (`techs::blink_body`).
    pub forward: Vec3,
    pub jump: bool,       // edge-triggered (true only on the frame pressed)
    pub slide: bool,      // edge-triggered
    /// Edge-triggered: E, at whatever is in reach (`interact::interact_system`, on the machine
    /// it was pressed on). It does not travel: what he used does (`guests`).
    pub interact: bool,
    pub jump_held: bool,  // level: jump is down this frame (Anti-Grav Boots hover)
    pub slide_held: bool, // level: slide is down (a hold in the air commits the Slam)
    pub blink: bool,      // edge-triggered: Antipode Blink
    pub light: bool,      // state: the weapon-mounted flashlight is on
}

impl Default for InputIntent {
    fn default() -> Self {
        Self {
            wish: Vec3::ZERO,
            forward: Vec3::ZERO,
            jump: false,
            slide: false,
            interact: false,
            jump_held: false,
            slide_held: false,
            blink: false,
            // the light starts on: the night side is black beyond it (§4)
            light: true,
        }
    }
}

/// This machine's flashlight switch (F, §13). A resource rather than per-body state so it
/// survives the new body every stage builds; `gather_local_input` copies it into the local
/// intent, which carries it to the host and on to everyone's drawing of us.
#[derive(Resource)]
pub struct FlashlightSwitch(pub bool);

impl Default for FlashlightSwitch {
    fn default() -> Self {
        Self(true)
    }
}

#[derive(Component)]
pub struct PlayerRig; // camera

#[derive(Resource)]
pub struct CamRig {
    /// Persistent world-space forward (tangent to the sphere). Carried along as the
    /// player moves so a fixed aim stays fixed — no per-frame tangent-frame drift/flip.
    pub forward: Vec3,
    pub pitch: f32,
    /// The local body followed last frame and where it stood. A NEW body (each stage spawns
    /// one) is picked up as it is; the same body jumping metres in one frame was teleported.
    pub last_body: Option<(Entity, Vec3)>,
    /// The point the rig centred on last frame: the body, or partway along a glide.
    pub focus: Vec3,
    /// A teleport glide in flight: the focus it left from, seconds into it, and the axis
    /// of the great circle it sweeps along (fixed at the start — see `glide_axis`).
    pub glide: Option<(Vec3, f32, Vec3)>,
    /// Where the camera stands WITHOUT shake — what the easing follows and what it aims
    /// from. Easing from the shaken transform would feed each frame's shake into the next
    /// aim: rotational jitter, the thing the camera law forbids.
    pub unshaken: Option<Vec3>,
    /// How far into the speed range the body is (0 = a run or slower, 1 = the redline),
    /// eased: it opens the lens and lengthens the boom.
    pub rush: f32,
    /// How high over the ground the body is, eased the same way (metres).
    pub loft: f32,
    /// The way the view leads: the body's own velocity, eased (world space, m/s).
    pub lead: Vec3,
    /// The dip a hard landing gives the camera: (metres down, speed), a spring.
    pub dip: (f32, f32),
    /// How far (radians, eased by whoever sets it: `bosses::look_up`) it is tipped back, for
    /// somebody who is too tall for the picture.
    pub lift: f32,
    pub landings: u32,
}

impl Default for CamRig {
    fn default() -> Self {
        Self {
            forward: Vec3::NEG_Z,
            pitch: CAM_PITCH,
            last_body: None,
            focus: Vec3::ZERO,
            glide: None,
            unshaken: None,
            rush: 0.0,
            loft: 0.0,
            lead: Vec3::ZERO,
            dip: (0.0, 0.0),
            lift: 0.0,
            landings: 0,
        }
    }
}

/// The great circle a teleport glide from `from` to `to` sweeps along, as its axis: the
/// short way round — unless the two are (near-)antipodal, where "the short way" is any way
/// and flips with every centimetre the body moves. Then (an Antipode Blink) it goes forward
/// over the top, the way the camera was looking, which is also the way `techs::blink_body`
/// turned the astronaut's momentum. Fixed for the whole glide.
pub(crate) fn glide_axis(from: Vec3, to: Vec3, forward: Vec3) -> Vec3 {
    let (a, b) = (from.normalize_or_zero(), to.normalize_or_zero());
    let c = a.cross(b);
    // sin 3°: a jump big enough to glide at all is never this close to zero the short way
    if c.length() > 0.05 {
        return c.normalize();
    }
    let f = (forward - a * forward.dot(a)).try_normalize().unwrap_or_else(|| sphere::tangent_frame(a).0);
    a.cross(f).normalize()
}

/// Where a teleport glide's focus is, `s` (0..1, eased) of the way from `from` to `to`:
/// round the great circle about `axis` (`glide_axis`) with the radius eased, so the frame
/// sweeps over the ground instead of cutting through the planet. The body can move while
/// the glide flies, so `to` drifts off that circle a little: the drift is eased in along
/// the way, and the glide still ends on the body.
pub(crate) fn glide_point(from: Vec3, to: Vec3, s: f32, axis: Vec3) -> Vec3 {
    let (a, b) = (from.normalize_or_zero(), to.normalize_or_zero());
    // how far round the circle `to` lies, 0..2π — so a landing a hair past the antipode is
    // still reached by going forward, never by flipping back the other way round
    let bp = (b - axis * b.dot(axis)).try_normalize().unwrap_or(-a);
    let mut phi = axis.dot(a.cross(bp)).atan2(a.dot(bp));
    if phi < 0.0 {
        phi += std::f32::consts::TAU;
    }
    let end = Quat::from_axis_angle(axis, phi) * a;
    let drift = Quat::IDENTITY.slerp(Quat::from_rotation_arc(end, b), s);
    let dir = (drift * (Quat::from_axis_angle(axis, phi * s) * a)).normalize();
    dir * (from.length() + (to.length() - from.length()) * s)
}

pub fn spawn_player(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    planet: &CurrentPlanet,
    run: &RunState,
    save: &crate::save::MetaSave,
    id: u8,
    character: crate::content::characters::AstronautKind,
    is_local: bool,
    // Carried progression, when this astronaut already existed (a stage change). `None`
    // starts a fresh sheet. Without this, every player's build is wiped on teleport.
    carried: Option<PlayerState>,
) -> Entity {
    // fan players out around the drop point so they don't spawn inside each other
    let dir = if id == 0 {
        Vec3::Y
    } else {
        let (t, b) = sphere::tangent_frame(Vec3::Y);
        let a = id as f32 * 1.7;
        crate::sphere::offset_dir(Vec3::Y, (t * a.cos() + b * a.sin()).normalize(), 3.5, planet.radius)
    };
    let pos = planet.surface_point(dir) + dir * PLAYER_HEIGHT;
    // a carried sheet arrives through a teleporter: refill its per-stage grants
    let sheet = carried
        .map(|mut ps| {
            ps.enter_stage();
            ps
        })
        .unwrap_or_else(|| PlayerState::new(character, save));
    // The replicated vitals start as the sheet says, not blank: a joiner reads its drop-in
    // level from the very first copy of its body it receives (`coop::adopt_drop_in`), and what
    // it has counted of blows and dodges (`net::adopt_my_vitals`).
    let vitals = crate::net::PlayerVitals::of(&sheet);

    let root = commands
        .spawn((
            Player::standing(dir, Vec3::ZERO),
            sheet,
            PlayerId(id),
            InputIntent::default(),
            crate::milo::RigHero(character),
            crate::comet::CometState::default(),
            crate::items::ItemProcs::default(),
            crate::techs::MoveTech::default(),
            crate::arsenal::WeaponProcs::default(),
            // what crosses the wire (bundled: a flat tuple would pass Bevy's 15-element cap)
            (
                crate::net::NetTransform { dir, height: 0.0, facing: sphere::tangent_frame(dir).0, sliding: false, grinding: false, light: true },
                vitals,
                crate::net::NetHero(crate::net::hero_code(character)),
                crate::net::NetComet::default(),
                crate::net::NetItemVis::default(),
                crate::echo::NetWeaponVis::default(),
                crate::echo::NetVolleys::default(),
                bevy_replicon::prelude::Replicated,
            ),
            Transform::from_translation(pos),
            Visibility::default(),
            StageScoped,
        ))
        .insert_if(LocalPlayer, || is_local)
        .id();
    let beam = if is_local { crate::milo::Beam::Shadows } else { crate::milo::Beam::Plain };
    crate::milo::build(commands, root, meshes, materials, character.look(), beam);
    root
}

/// WASD + jump + slide, in the camera's tangent frame.
/// Read the keyboard into the LOCAL astronaut's movement intent; movement, the techs and
/// the joiner's input packet all consume `InputIntent`. (Panels, the camera's mouse look and
/// the `--dev` keys still read the hardware themselves.)
pub fn gather_local_input(
    keys: Res<ButtonInput<KeyCode>>,
    rig: Res<CamRig>,
    phase: Res<RunPhase>,
    mut light: ResMut<FlashlightSwitch>,
    mut sfx: MessageWriter<crate::messages::SfxMsg>,
    mut q: Query<(&Player, &mut InputIntent), With<LocalPlayer>>,
) {
    let Ok((p, mut intent)) = q.single_mut() else { return };
    // Behind a panel or the pause menu (only reached in co-op, where the world runs on:
    // `crate::world_live`) the keys belong to the panel — S skips a card, not a step back —
    // so the body gets a neutral intent, never the last one held. The autopilot steers it
    // from there (`coop::autopilot_local`).
    if *phase != RunPhase::Playing {
        *intent = InputIntent { forward: intent.forward, light: intent.light, ..default() };
        return;
    }
    let up = p.dir;
    let mut fwd = rig.forward - up * rig.forward.dot(up);
    if fwd.length_squared() < 1e-6 {
        fwd = sphere::tangent_frame(up).0;
    }
    let fwd = fwd.normalize();
    let right = fwd.cross(up).normalize();

    let mut wish = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        wish += fwd;
    }
    if keys.pressed(KeyCode::KeyS) {
        wish -= fwd;
    }
    if keys.pressed(KeyCode::KeyD) {
        wish += right;
    }
    if keys.pressed(KeyCode::KeyA) {
        wish -= right;
    }
    intent.wish = wish.normalize_or_zero();
    intent.forward = fwd;
    intent.jump = keys.just_pressed(KeyCode::Space);
    intent.jump_held = keys.pressed(KeyCode::Space);
    // §13 control map: Shift/Ctrl (and C, kept for the old muscle memory)
    const SLIDE_KEYS: [KeyCode; 5] = [KeyCode::ShiftLeft, KeyCode::ShiftRight, KeyCode::ControlLeft, KeyCode::ControlRight, KeyCode::KeyC];
    intent.slide = keys.any_just_pressed(SLIDE_KEYS);
    intent.slide_held = keys.any_pressed(SLIDE_KEYS);
    intent.interact = keys.just_pressed(KeyCode::KeyE);
    intent.blink = keys.just_pressed(KeyCode::KeyQ);
    if keys.just_pressed(KeyCode::KeyF) {
        light.0 = !light.0;
        sfx.write(crate::messages::SfxMsg(crate::messages::Sfx::Flashlight));
    }
    intent.light = light.0;
}

/// Acceleration a movement wish asks for. On the ground, all of it. In the air (§4 table:
/// "~60% authority — curve over a crater lip, not cheese a full 180") PLAYER_AIR_CONTROL of
/// it to curve with, but only PLAYER_AIR_BRAKE of that against your own momentum: a hop can
/// be bent and slowed, never turned round.
pub fn wish_accel(vel: Vec3, wish: Vec3, grounded: bool) -> Vec3 {
    let mut a = wish * PLAYER_ACCEL;
    if grounded {
        // plant and push: the harder the wish runs against the momentum, the more it bites
        let against = vel.try_normalize().map_or(0.0, |v| (-wish.dot(v)).max(0.0));
        return a * (1.0 + PLAYER_TURN_BITE * against);
    }
    a *= PLAYER_AIR_CONTROL;
    if let Some(v) = vel.try_normalize() {
        let back = a.dot(v);
        if back < 0.0 {
            a -= v * back * (1.0 - PLAYER_AIR_BRAKE);
        }
    }
    a
}

/// One frame of a movement wish on `vel`. A wish drives you up to `drive` (your run speed,
/// or a slide's) and steers you above it, but never ADDS to it: §4's bunny-hop "preserves
/// momentum" and air control "curves", so speed past a run is only ever banked — by a
/// slide, a slope, a rail — and then kept or spent. Without this, 60% air authority plus
/// the airborne hard cap redlined every plain hop in a third of a second (and every bhop
/// landing's window added more), and the Slam was a full bomb off flat ground.
pub fn steer(vel: Vec3, wish: Vec3, grounded: bool, drive: f32, dt: f32) -> Vec3 {
    let limit = vel.length().max(drive);
    let v = vel + wish_accel(vel, wish, grounded) * dt;
    if v.length() > limit {
        v.normalize() * limit
    } else {
        v
    }
}

/// Apply intent -> motion for EVERY astronaut we simulate (all of them on the host;
/// just the local one on a client, as prediction).
pub fn player_input(
    mut commands: Commands,
    time: Res<Time>,
    mut sfx: MessageWriter<crate::messages::SfxMsg>,
    mut q: Query<(&mut Player, &mut PlayerState, &Transform, &InputIntent, &mut crate::techs::MoveTech)>,
) {
    let dt = time.delta_secs();
    for (mut p, mut run, ptf, intent, mut tech) in &mut q {
        // A downed astronaut is a Tumbling Beacon: no input moves it, only the ground
        // (`coop::tumble`) — and nobody revives themselves (§11).
        if run.dead {
            continue;
        }
        let p = &mut *p;
        let wish = intent.wish;
        let run_speed = PLAYER_RUN_SPEED * run.move_speed_mult();
        let hard_cap = run_speed * SPEED_HARD_CAP;
        let sliding = p.slide_timer > 0.0;
        let coasting = sliding && p.slide_age >= SLIDE_TIME;
        // what a wish can drive you to; a coasting slide is steered, never driven
        let drive = match (sliding, coasting) {
            (false, _) => run_speed,
            (true, false) => run_speed * SLIDE_BOOST,
            (true, true) => 0.0,
        };

        if wish != Vec3::ZERO {
            p.vel_t = steer(p.vel_t, wish, p.grounded, drive, dt);
        }
        // Drag, on the ground and outside the bhop window (jump again inside it and the
        // speed is yours to keep): standing still stops you; too fast for a run bleeds.
        if p.grounded && !sliding && p.land_timer > BHOP_WINDOW {
            let v = p.vel_t.length();
            let slowed = if wish == Vec3::ZERO {
                (v - PLAYER_FRICTION * dt).max(0.0)
            } else {
                v.min((v - PLAYER_OVERSPEED_DRAG * dt).max(run_speed))
            };
            p.vel_t = p.vel_t.normalize_or_zero() * slowed;
        }
        p.vel_t = p.vel_t.clamp_length_max(hard_cap);

        // ---- jump: a press is kept for a moment, so one made just before landing counts
        if intent.jump {
            p.jump_buf = INPUT_BUFFER_SECS;
        }
        let can_ground = p.grounded || p.coyote > 0.0;
        // about to touch down: the buffered press waits for the ground rather than spending
        // the air jump half a boot above it
        let landing = p.vel_r < 0.0 && p.height < -p.vel_r * INPUT_BUFFER_SECS * 0.7;
        let can_air = p.jumps_used < 1 + run.stats.extra_jumps && !landing;
        if p.jump_buf > 0.0 && (can_ground || (intent.jump && can_air)) {
            p.jump_buf = 0.0;
            // successful bunny-hop: jumped inside the landing window with speed kept
            if can_ground && p.land_timer <= BHOP_WINDOW && p.vel_t.length() > run_speed * 1.05 {
                sfx.write(crate::messages::SfxMsg(crate::messages::Sfx::Bhop));
                // speed kept is worth a wink (the dust is `prints::tread`'s)
                let (at, up) = (ptf.translation - p.dir * 0.7, p.dir);
                crate::fx::draw(&mut commands, move |b| b.ring(at, up, 1.5, 0.24, 0.13, Vec3::new(0.35, 1.0, 1.3)));
            }
            p.vel_r = PLAYER_JUMP_VEL * run.stats.jump_height.sqrt();
            if can_ground {
                // a jump off a rising face takes the climb with it
                p.vel_r += p.climb.clamp(0.0, LIP_MAX_THROW) * RAMP_JUMP_KEEP;
                p.jumps_used = 1;
            } else {
                p.jumps_used = p.jumps_used.max(1) + 1;
                p.air_jumps += 1;
                // an air jump may also change its mind: it turns you toward the wish
                if wish != Vec3::ZERO {
                    p.vel_t = p.vel_t.lerp(wish * p.vel_t.length().max(run_speed * 0.8), 0.6);
                }
            }
            p.rising = true;
            p.grounded = false;
            p.coyote = 0.0;
            p.climb = 0.0;
        }

        // ---- slide — or, in the air, the press that arms a Slam (held on, it commits in
        // `player_physics`). A rail is already a slide.
        if intent.slide {
            p.slide_buf = INPUT_BUFFER_SECS;
            if !p.grounded && tech.grind.is_none() {
                tech.slam_armed = true;
                tech.slam_hold = 0.0;
            }
        }
        if p.slide_buf > 0.0 && p.grounded && tech.grind.is_none() {
            p.slide_buf = 0.0;
            let v = p.vel_t.length();
            let heading = if wish != Vec3::ZERO { wish } else { p.vel_t.try_normalize().unwrap_or(p.facing) };
            let kick = p.slide_cd <= 0.0;
            if kick {
                p.slide_cd = SLIDE_COOLDOWN;
                p.slide_age = 0.0;
                p.slide_timer = SLIDE_TIME;
                p.vel_t = heading * v.max(run_speed * SLIDE_BOOST);
                if let Passive::SlideFrenzy { secs, .. } = run.character.def().passive {
                    run.frenzy_timer = secs;
                }
                sfx.write(crate::messages::SfxMsg(crate::messages::Sfx::Slide));
            } else if !sliding && v > SLIDE_COAST_MIN {
                // pressed again before it can kick: onto the shell at the speed you have
                p.slide_age = SLIDE_TIME;
                p.slide_timer = 0.1;
            }
        }

        if wish != Vec3::ZERO {
            p.facing = wish;
        } else if p.vel_t.length() > 0.5 {
            p.facing = p.vel_t.normalize();
        }
    }
}

/// Integrate motion over the sphere, snap to terrain, drive the transform.
///
/// Also where the movement-side items, tomes and §4 movement techs live, because this runs
/// on every body a machine moves (the host: all; a client: its own, predicted) and so the
/// owner's feel and the host's truth come out of the same code: Anti-Grav Boots' hover, Tome
/// of Gravity's fall, the `airborne` / `descent_m` / `night` / `momentum` readings Icarus
/// Boots, Downhill Momentum and the Nightfall and Momentum tomes deal damage from, the
/// slide's slope-boost, the Slam's dive, and riding a Grind-Line (`techs`).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn player_physics(
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    props: Res<crate::planet::PropColliders>,
    global: Res<RunState>,
    lines: Res<crate::techs::GrindLines>,
    flora: Res<crate::gimmicks::WorldFlora>,
    (mut telemetry, mut gimmicks): (ResMut<crate::items::ItemTelemetry>, ResMut<crate::gimmicks::GimmickTelemetry>),
    mut sfx: MessageWriter<crate::messages::SfxMsg>,
    mut q: Query<(
        &mut Player,
        &mut PlayerState,
        &mut crate::items::ItemProcs,
        &mut crate::techs::MoveTech,
        &InputIntent,
        &mut Transform,
        Has<LocalPlayer>,
    )>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let sun = crate::daynight::Sun::of(&global);
    for (mut p, mut run, mut procs, mut tech, intent, mut tf, is_local) in &mut q {
        let p = &mut *p;
        p.slide_age += dt;
        p.slide_timer = (p.slide_timer - dt).max(0.0);
        p.slide_cd = (p.slide_cd - dt).max(0.0);
        p.coyote = (p.coyote - dt).max(0.0);
        p.jump_buf = (p.jump_buf - dt).max(0.0);
        p.slide_buf = (p.slide_buf - dt).max(0.0);
        p.land_timer += dt;
        tech.grind_cd = (tech.grind_cd - dt).max(0.0);
        run.frenzy_timer = (run.frenzy_timer - dt).max(0.0);
        let hard_cap = PLAYER_RUN_SPEED * run.move_speed_mult() * SPEED_HARD_CAP;
        // above base run speed? (Nova's "no cooldown while sprinting")
        run.fast_move = p.vel_t.length() > PLAYER_RUN_SPEED * run.move_speed_mult() * 1.08;
        // whoever put this body in the air (a jump, an uppercut, a drop pod) did it here
        if p.height > 0.02 || p.vel_r > 0.0 {
            p.grounded = false;
        }

        // Slam (§4 Orbital Slingshot): a slide pressed in the air arms it (`player_input`);
        // held on, it commits — the horizontal speed is banked for the shockwave and the
        // astronaut drops like a stone. Letting go or landing first disarms it.
        if tech.slam_armed {
            if !intent.slide_held || p.grounded || run.dead || tech.grind.is_some() {
                tech.slam_armed = false;
            } else {
                tech.slam_hold += dt;
                if tech.slam_hold >= SLAM_HOLD_SECS && p.height >= SLAM_MIN_HEIGHT {
                    tech.slam_armed = false;
                    tech.slam = Some(p.vel_t.length());
                    p.vel_t *= SLAM_KEEP;
                    p.vel_r = -SLAM_DIVE_SPEED;
                    p.rising = false;
                    // the dive spends the airtime: no hovering back out of it
                    procs.hover_left = 0.0;
                }
            }
        }

        // Riding a Grind-Line: footing locked to the rail. A jump (player_input gave us lift)
        // or a downed astronaut leaves it; so does running off its end, with the rail's speed.
        let mut riding = false;
        if let Some(mut g) = tech.grind {
            if p.vel_r > 0.0 || run.dead || g.spine >= lines.spines.len() {
                tech.grind = None;
                tech.grind_cd = GRIND_RECATCH_SECS;
            } else {
                let on = crate::techs::ride_rail(p, &mut g, &lines, run.move_speed_mult(), dt);
                tech.grind_m += g.speed * dt;
                tech.grind = on.then_some(g);
                if !on {
                    tech.grind_cd = GRIND_RECATCH_SECS;
                }
                procs.hover_left = ANTIGRAV_HOVER_SECS;
                riding = true;
            }
        }

        // Down: the Tumbling Beacon rolls down the fall line instead of being driven (§11).
        if run.dead {
            crate::coop::tumble(p, &planet, run.claimed, dt);
        }

        if !riding {
            // ---- gravity: what this body feels right now
            let here = planet.surface(p.dir);
            let r = here + p.height;
            let speed = p.vel_t.length();
            // Anti-Grav Boots: holding jump once the rise is spent holds the altitude —
            // gravity simply stops for as long as the airtime's budget lasts.
            procs.hovering = !p.grounded
                && intent.jump_held
                && procs.hover_left > 0.0
                && p.vel_r <= 0.0
                && !run.dead
                && run.has_item(crate::content::items::ItemKind::AntiGravBoots);
            // Tome of Gravity pulls harder on the way down only, so the jump's apex (the air
            // builds' firing window) is kept and the landing comes sooner
            let mut pull = gravity(p.vel_r, p.rising, intent.jump_held, run.stats.fall_speed.max(0.1), speed, r);
            // Out of a dust devil he comes down like a seed, until he makes up his mind to slam.
            let floats = tech.float > 0.0 && p.vel_r < 0.0 && tech.slam.is_none();
            if floats {
                tech.float -= dt;
                pull *= DEVIL_FLOAT_PULL;
            }
            if p.vel_r < -PLAYER_APEX_SPEED {
                p.rising = false;
            }

            // ---- advance over the sphere at the radius we are at
            let (new_dir, new_vel) = sphere::advance(p.dir, p.vel_t, r, dt);
            p.dir = new_dir;
            p.vel_t = new_vel;

            // solid props: push out of rocks/boulders/wrecks/beacons and kill the
            // velocity component heading into them (so you slide along, not stick).
            if let Some(fixed) = props.resolve(p.dir, p.height, PLAYER_RADIUS, planet.radius) {
                let push = (fixed - p.dir).normalize_or_zero();
                p.dir = fixed;
                if push != Vec3::ZERO {
                    let push_t = (push - p.dir * push.dot(p.dir)).normalize_or_zero();
                    let into = p.vel_t.dot(push_t);
                    if into < 0.0 {
                        p.vel_t -= push_t * into; // remove only the inward component
                    }
                }
            }

            // ---- height. The body flies on its own radius, not on the ground's: jump off
            // a crater's lip and the bowl drops away under you.
            let ground = planet.surface(p.dir);
            if p.grounded {
                let climb = (ground - here) / dt;
                let sliding = p.slide_timer > 0.0;
                match lip_throw(p.climb, climb, speed, sliding, pull) {
                    Some(throw) if !run.dead => {
                        // the ground let go: over a lip, off a mesa, down into a bowl
                        p.grounded = false;
                        p.vel_r = throw;
                        p.height = (r + throw * dt - ground).max(0.0);
                        p.coyote = 0.12;
                        p.rising = false;
                        p.climb = 0.0;
                        p.launches += 1;
                    }
                    _ => {
                        p.height = 0.0;
                        p.vel_r = 0.0;
                        p.climb += (climb - p.climb) * (1.0 - (-dt / CLIMB_SMOOTH_SECS).exp());
                    }
                }
            } else {
                if procs.hovering {
                    procs.hover_left -= dt;
                    p.vel_r = 0.0;
                    telemetry.hover_secs += dt;
                } else {
                    p.vel_r -= pull * dt;
                    if floats {
                        p.vel_r = p.vel_r.max(-DEVIL_FLOAT_FALL);
                    }
                }
                p.height = r + p.vel_r * dt - ground;
            }

            // Mars's thorn flora (§8): wading through a bush drags you down to THORN_SLOW of
            // your speed (`move_speed_mult`), lingering a moment after you leave it; a jump
            // clears it.
            if !run.dead && flora.thorn_contact(p.dir, p.height, PLAYER_RADIUS, planet.radius) {
                if run.thorned <= 0.0 {
                    gimmicks.thorn_snags += 1;
                    if is_local {
                        sfx.write(crate::messages::SfxMsg(crate::messages::Sfx::Thorns));
                    }
                }
                run.thorned = THORN_LINGER;
                gimmicks.thorn_secs += dt;
            }

            let uphill = planet.terrain.slope(p.dir, planet.radius);
            // ---- touchdown
            if p.height <= 0.0 && !p.grounded {
                p.land_timer = 0.0;
                let climb = uphill.dot(p.vel_t);
                p.impact = (climb - p.vel_r).max(0.0);
                p.landings = p.landings.wrapping_add(1);
                // Skiing: come down in a slide (still held, or pressed just now) on ground
                // that falls away, and the fall becomes speed down it.
                let slam = tech.slam.is_some();
                let shell = !slam && !run.dead && (p.slide_timer > 0.0 || intent.slide_held || p.slide_buf > 0.0);
                if shell {
                    p.vel_t = (p.vel_t + ski_kick(uphill, -p.vel_r)).clamp_length_max(hard_cap);
                    if p.slide_timer <= 0.0 && p.vel_t.length() > SLIDE_COAST_MIN {
                        p.slide_age = SLIDE_TIME;
                        p.slide_timer = 0.1;
                    }
                }
                // a Slam's dive ends in its shockwave (`techs::slam_shockwave`, host)
                if let Some(bank) = tech.slam.take() {
                    // (out of a dust devil it is worth more than anybody can run up to)
                    let best = DEVIL_SLAM_POWER * PLAYER_RUN_SPEED * run.move_speed_mult();
                    tech.slam_landed = Some(if tech.lofted { bank.max(best) } else { bank });
                    tech.slams += 1;
                }
                p.climb = uphill.dot(p.vel_t);
                p.grounded = true;
            }
            if p.grounded {
                p.height = 0.0;
                p.vel_r = 0.0;
                p.rising = false;
                p.jumps_used = 0;
                p.coyote = 0.12;
                procs.hover_left = ANTIGRAV_HOVER_SECS;
                (tech.lofted, tech.float) = (false, 0.0);
            }

            // Slope-boost (§4 "slide accelerates downhill"): a slide rides the fall line —
            // faster down a crater wall, slower up the far rim — and keeps going as long as
            // the ground falls away ahead or the key is held. Walking never feels the slope;
            // this is the slide's alone.
            if p.grounded && p.slide_timer > 0.0 {
                let grade = uphill.length();
                if grade > 1e-4 {
                    let fall = -uphill / grade;
                    let sin = grade / (1.0 + grade * grade).sqrt();
                    p.vel_t = (p.vel_t + fall * PLAYER_GRAVITY * sin * SLIDE_SLOPE_GAIN * dt).clamp_length_max(hard_cap);
                    let heading_down = p.vel_t.normalize_or_zero().dot(fall);
                    if grade * heading_down > SLIDE_SUSTAIN_SLOPE {
                        p.slide_timer = p.slide_timer.max(0.1);
                    }
                }
                if p.slide_age >= SLIDE_TIME {
                    p.vel_t *= (-SLIDE_COAST_DRAG * dt).exp();
                }
                if intent.slide_held && p.vel_t.length() > SLIDE_COAST_MIN {
                    p.slide_timer = p.slide_timer.max(0.1);
                }
            }

            // Catch a Grind-Line: slide onto a spine (or come down onto one holding slide).
            if tech.grind.is_none()
                && tech.grind_cd <= 0.0
                && tech.slam.is_none()
                && !run.dead
                && (p.slide_timer > 0.0 || intent.slide_held)
                && p.height <= GRIND_CATCH_HEIGHT
                && p.vel_r <= 0.0
            {
                if let Some(heading) = p.vel_t.try_normalize() {
                    if let Some((spine, s, sign)) = lines.catch(p.dir, heading) {
                        let mut g = crate::techs::Grind { spine, s, sign, speed: p.vel_t.length() };
                        // on the rail from this very frame, so the tuck and the footing agree
                        crate::techs::ride_rail(p, &mut g, &lines, run.move_speed_mult(), 0.0);
                        tech.grind = Some(g);
                        tech.grinds += 1;
                        if is_local {
                            sfx.write(crate::messages::SfxMsg(crate::messages::Sfx::Grind));
                        }
                    }
                }
            }
        }

        run.airborne = !p.grounded;
        if run.airborne {
            telemetry.airborne_secs += dt;
        }
        // altitude above the core, so a crater slope and a fall both count as descent
        run.descent_m = procs.track_descent(planet.surface(p.dir) + p.height, dt);
        telemetry.max_descent = telemetry.max_descent.max(run.descent_m);
        run.thorned = (run.thorned - dt).max(0.0);
        // Tome of Nightfall reads the side of the planet we stand on (the one sun, `daynight`)…
        run.night = sun.is_night(p.dir);
        // …and Tome of Momentum how long we have kept moving (airborne counts: a bunny-hop
        // chain is the purest momentum there is)
        run.momentum = if p.vel_t.length() >= MOMENTUM_MIN_SPEED && !run.dead {
            (run.momentum + dt).min(MOMENTUM_RAMP_SECS)
        } else {
            (run.momentum - dt * MOMENTUM_DRAIN).max(0.0)
        };

        let up = p.dir;
        p.look = turn_after(p.look, p.facing, up, PLAYER_TURN_EASE, dt);
        tf.translation = planet.surface_point(up) + up * (p.height + PLAYER_HEIGHT * 0.5);
        // The root only says where he stands and which way he is turned; every lean, tuck and
        // tumble is the rig's (`milo`), so the flashlight and the aim stay level through them.
        tf.rotation = sphere::frame_quat(up, p.look);
    }
}

/// The gravity a body feels, m/s². `rising` is a jump the key still holds up or cuts short;
/// `fall` is the build's own fall speed; `speed` over a world `r` from its core is lift.
fn gravity(vel_r: f32, rising: bool, held: bool, fall: f32, speed: f32, r: f32) -> f32 {
    let mut g = PLAYER_GRAVITY;
    if rising && held && vel_r.abs() < PLAYER_APEX_SPEED {
        g *= PLAYER_APEX_GRAVITY;
    } else if vel_r < 0.0 {
        g *= PLAYER_FALL_GRAVITY * fall;
    } else if rising && !held {
        g *= PLAYER_JUMP_CUT;
    }
    (g - speed * speed / r.max(1.0)).max(ORBIT_MIN_GRAVITY)
}

/// Does the ground let go of a body running over it? `was` is how fast it has been climbing
/// (m/s, smoothed), `now` how fast the ground climbs this frame. Yes, with the vertical speed
/// it leaves at, when the ground drops away faster than `pull` can follow by more than the
/// footing holds: a slide's hardly does, a run's does over anything short of an edge.
fn lip_throw(was: f32, now: f32, speed: f32, sliding: bool, pull: f32) -> Option<f32> {
    let stick = if sliding { LIP_SLIDE } else { LIP_RUN };
    // (a hill that curves away exactly as fast as a body falls lags the smoothed climb by
    // pull × the smoothing time: that much is still footing, not a lip)
    let gap = was - now - pull * CLIMB_SMOOTH_SECS;
    (speed >= LIP_MIN_SPEED && gap > stick).then(|| was.min(LIP_MAX_THROW))
}

/// The speed a landing in a slide takes from its fall: down the fall line of the ground it
/// hits, nothing on the flat.
fn ski_kick(uphill: Vec3, fall_speed: f32) -> Vec3 {
    let grade = uphill.length();
    if grade < 1e-3 {
        return Vec3::ZERO;
    }
    let sin = grade / (1.0 + grade * grade).sqrt();
    -uphill / grade * fall_speed.max(0.0) * sin * SKI_GAIN
}

/// Turn a tangent heading after another about `up`, easing at `rate` per second; a dead
/// reversal always goes the same way round.
pub(crate) fn turn_after(look: Vec3, want: Vec3, up: Vec3, rate: f32, dt: f32) -> Vec3 {
    let flat = |v: Vec3| (v - up * v.dot(up)).try_normalize();
    let Some(want) = flat(want) else { return look };
    let Some(look) = flat(look) else { return want };
    let angle = up.dot(look.cross(want)).atan2(look.dot(want));
    (Quat::from_axis_angle(up, angle * (1.0 - (-rate * dt).exp())) * look).normalize()
}

/// Where the chase camera stands and what it looks at, for a body at `focus`. Milo stands a
/// little below the middle of the frame and the horizon runs a third of the way down it: the
/// top of the picture is sky, the rest is ground with things coming over it.
pub fn chase_pose(focus: Vec3, up: Vec3, fwd: Vec3, dist: f32, pitch: f32) -> (Vec3, Vec3) {
    let eye = focus - fwd * (dist * pitch.cos()) + up * (dist * pitch.sin() + CAM_LIFT);
    (eye, focus + up * CAM_AIM_UP + fwd * CAM_AIM_AHEAD)
}

/// Mouse-orbit chase camera aligned to the local vertical.
pub fn camera_rig(
    time: Res<Time<Real>>,
    mouse: Res<AccumulatedMouseMotion>,
    mut rig: ResMut<CamRig>,
    shake: Res<Shake>,
    planet: Res<CurrentPlanet>,
    phase: Res<RunPhase>,
    save: Res<crate::save::MetaSave>,
    q_player: Query<(Entity, &Player, &Transform, &PlayerState), (With<LocalPlayer>, Without<PlayerRig>)>,
    mut q_cam: Query<&mut Transform, With<PlayerRig>>,
    mut q_proj: Query<&mut Projection, With<PlayerRig>>,
    // teammates, for a claimed astronaut's camera to follow (below)
    squad: Query<
        (&Transform, Option<&PlayerState>, Option<&crate::net::PlayerVitals>),
        (Or<(With<Player>, With<crate::remote::RemoteAstronaut>)>, Without<LocalPlayer>, Without<PlayerRig>),
    >,
    event: Res<crate::events::Event>,
) {
    use crate::events::{whiteout, EventKind};
    let Ok((pe, p, ptf, ps)) = q_player.single() else { return };
    let Ok(mut cam) = q_cam.single_mut() else { return };
    let dt = time.delta_secs();

    // Speed you can feel: past a run the lens opens and the boom lengthens, all the way to
    // the redline. Height does the same for the boom, so a leap shows you the landing.
    let run_speed = PLAYER_RUN_SPEED * ps.move_speed_mult();
    let rush = ((p.vel_t.length() / run_speed - 1.0) / (SPEED_HARD_CAP - 1.0)).clamp(0.0, 1.0);
    let ease = 1.0 - (-CAM_SPEED_EASE * dt).exp();
    // (it opens faster than it settles: a slide's kick should land with the slide)
    rig.rush += (rush - rig.rush) * if rush > rig.rush { (ease * 2.2).min(1.0) } else { ease };
    rig.loft += (p.height - rig.loft) * ease;
    if let Ok(mut proj) = q_proj.single_mut() {
        if let Projection::Perspective(pp) = &mut *proj {
            pp.fov = (CAM_FOV_DEG + CAM_FOV_SPEED_DEG * rig.rush).to_radians();
        }
    }

    // The point the rig centres on. Normally the body; after a teleport (Dead Man's
    // Tether's rewind, P06's blink, a joiner snapped by the host) it GLIDES there over
    // CAM_TELEPORT_GLIDE_SECS — re-aiming at the new spot in one frame would whip the view
    // round (camera law: never snap). Walking can't trip it: the threshold rides on speed.
    // Claimed by The Static (§11), our body is gone until the next teleporter: the camera
    // follows the nearest teammate still standing instead. The switch reads as a teleport
    // of the followed body, so it GLIDES there (camera law: never snap), and back again.
    let spectating = ps.claimed.then(|| {
        squad
            .iter()
            .filter(|(_, sps, v)| match (sps, v) {
                (Some(sps), _) => !sps.dead,
                (None, Some(v)) => !v.down,
                _ => false,
            })
            .map(|(tf, ..)| tf.translation)
            .min_by(|a, b| a.distance_squared(ptf.translation).total_cmp(&b.distance_squared(ptf.translation)))
    });
    let body = spectating.flatten().unwrap_or(ptf.translation);
    match rig.last_body {
        Some((e, last)) if e == pe => {
            let jump = sphere::arc_dist(last.normalize_or_zero(), body.normalize_or_zero(), planet.radius);
            if jump > CAM_TELEPORT_ARC + p.vel_t.length() * dt * 2.0 {
                let axis = glide_axis(rig.focus, body, rig.forward);
                rig.glide = Some((rig.focus, 0.0, axis));
            }
        }
        _ => {
            // a new body (stage start): take it where it stands, easing from wherever the
            // (possibly new) camera is
            rig.focus = body;
            rig.glide = None;
            rig.unshaken = None;
            rig.lead = Vec3::ZERO;
            rig.dip = (0.0, 0.0);
            rig.landings = p.landings;
        }
    }
    rig.last_body = Some((pe, body));
    let focus = match rig.glide {
        Some((from, t, axis)) if t + dt < CAM_TELEPORT_GLIDE_SECS => {
            let t = t + dt;
            rig.glide = Some((from, t, axis));
            let s = t / CAM_TELEPORT_GLIDE_SECS;
            glide_point(from, body, s * s * (3.0 - 2.0 * s), axis)
        }
        _ => {
            rig.glide = None;
            body
        }
    };
    let up = focus.normalize_or_zero();
    // Parallel-transport the persistent forward along the focus's move since last frame
    // (a glide can swing it far), then back onto the current tangent plane.
    let prev_up = rig.focus.normalize_or_zero();
    if prev_up != Vec3::ZERO && up != Vec3::ZERO {
        rig.forward = Quat::from_rotation_arc(prev_up, up) * rig.forward;
    }
    rig.focus = focus;

    // Keep the persistent forward on the current tangent plane
    // (as the player moves, `up` changes; keep `forward` tangent without twisting it).
    let mut fwd = rig.forward - up * rig.forward.dot(up);
    if fwd.length_squared() < 1e-6 {
        fwd = sphere::tangent_frame(up).0;
    }
    fwd = fwd.normalize();

    // Mouse turns the persistent forward directly — no per-frame basis, no pole flip.
    let sens = CAM_SENS * save.sensitivity;
    if *phase == RunPhase::Playing {
        fwd = Quat::from_axis_angle(up, -mouse.delta.x * sens) * fwd;
        fwd = (fwd - up * fwd.dot(up)).normalize();
        rig.pitch = (rig.pitch + mouse.delta.y * sens).clamp(0.12, 1.25);
    }
    rig.forward = fwd;

    // a landing with weight in it sinks the camera, on a spring
    if rig.landings != p.landings {
        rig.landings = p.landings;
        rig.dip.1 += (p.impact * CAM_DIP_PER_MS).min(CAM_DIP_MAX) * CAM_DIP_SPRING * 2.0 * save.shake_scale.min(1.0);
    }
    let (x, v) = rig.dip;
    let accel = -CAM_DIP_SPRING * CAM_DIP_SPRING * x - 1.5 * CAM_DIP_SPRING * v;
    let step = dt.min(1.0 / 30.0);
    let v = v + accel * step;
    rig.dip = (x + v * step, v);

    // the view leads the way the body is going, so there is more to see ahead than behind
    let lead_k = 1.0 - (-CAM_LEAD_EASE * dt).exp();
    let vel = if rig.glide.is_some() || ps.claimed { Vec3::ZERO } else { p.vel_t };
    rig.lead = rig.lead + (vel - rig.lead) * lead_k;
    // (less of it straight ahead, or the body sinks down the screen as it runs)
    let lead = (rig.lead - up * rig.lead.dot(up)) * CAM_LEAD_SECS;
    let lead = lead - fwd * lead.dot(fwd) * (1.0 - CAM_LEAD_AHEAD);
    let focus = focus + lead - up * rig.dip.0;

    let dist = CAM_DISTANCE + CAM_DISTANCE_SPEED * rig.rush + (rig.loft * CAM_DISTANCE_AIR).min(CAM_DISTANCE_AIR_MAX);
    // (from so high up it is the ground right under him that he has to choose from)
    let (from, to, tip) = CAM_LOFT_LOOK;
    let pitch = (rig.pitch + tip * ((rig.loft - from) / (to - from)).clamp(0.0, 1.0)).min(1.25);
    // (and when there is somebody on the horizon to look at, it looks: his hand on it still counts)
    let lift = event.on(EventKind::Whiteout).map_or(0.0, |on| whiteout::lift(on.age));
    let pitch = pitch - (pitch - 0.12).min(WHITEOUT_LIFT) * lift;
    let (mut target_pos, look_at) = chase_pose(focus, up, fwd, dist + rig.lift.min(0.25) * CAM_LIFT_BACK, pitch);

    // Clamp the TARGET above terrain (pre-lerp) so ground clearance is smoothed by the
    // easing instead of popping the final position.
    let tdir = target_pos.normalize_or_zero();
    if tdir != Vec3::ZERO {
        let min_r = planet.surface(tdir) + 1.2;
        if target_pos.length() < min_r {
            target_pos = tdir * min_r;
        }
    }

    let k = 1.0 - (-CAM_STIFFNESS * dt).exp();
    let pos = rig.unshaken.unwrap_or(cam.translation).lerp(target_pos, k);
    rig.unshaken = Some(pos);

    // (tipped back about the lens, for a giant)
    let look_at = if rig.lift.abs() > 0.001 {
        let to = look_at - pos;
        pos + Quat::from_axis_angle(to.cross(up).normalize_or(cam.right().as_vec3()), rig.lift) * to
    } else {
        look_at
    };
    // Aim from the UNSHAKEN position so shake never becomes rotational jitter,
    // and never re-aim across a degenerate (near-zero) look vector.
    cam.translation = pos;
    if (look_at - pos).length_squared() > 0.25 {
        cam.look_at(look_at, up);
    }

    // positional-only screenshake, applied after aiming (scaled by the settings slider) and
    // hard-clamped at the camera: the offset never subtends more than SHAKE_MAX_DEG about
    // the point we look at (§13), however much trauma the sources pile up
    let t = (time.elapsed_secs() % 60.0) * 33.0;
    let (right, cam_up) = (cam.right().as_vec3(), cam.up().as_vec3());
    cam.translation += crate::fx::shake_offset(shake.trauma, save.shake_scale, t, right, cam_up, (look_at - pos).length());
}

/// Lock the cursor while playing, free it for menus/panels.
pub fn cursor_control(
    phase: Res<RunPhase>,
    state: Res<State<crate::AppState>>,
    mut cursors: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let Ok(mut c) = cursors.single_mut() else { return };
    let lock = *state.get() == crate::AppState::InRun && *phase == RunPhase::Playing;
    let desired = if lock { CursorGrabMode::Locked } else { CursorGrabMode::None };
    if c.grab_mode != desired {
        c.grab_mode = desired;
        c.visible = !lock;
    }
}

/// Powerup and i-frame clocks, on EVERY machine (M6). A joiner is granted its powerups over
/// the wire (`net::apply_loot_grant`) and must run them down itself: host-only, a Speed
/// boost never ended in its prediction (drift) and a Magnet flew every gem at it for the
/// rest of the stage. Its i-frames are only its HUD's (the host's copy takes the hits).
pub fn tick_player_timers(time: Res<Time>, mut q: Query<&mut PlayerState>) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for mut ps in &mut q {
        if ps.iframes > 0.0 {
            ps.iframes = (ps.iframes - dt).max(0.0);
        }
        if ps.powerups.is_empty() {
            continue;
        }
        for pu in ps.powerups.iter_mut() {
            pu.1 -= dt;
        }
        ps.powerups.retain(|(_, t)| *t > 0.0);
    }
}

/// HP regen and shield recharge (the clocks every machine runs are `tick_player_timers`).
pub fn player_upkeep(
    time: Res<Time>,
    mut run: ResMut<RunState>,
    mut q: Query<&mut PlayerState>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    // world difficulty is the max across players (co-op: one Cursed build raises it for all)
    run.difficulty = q.iter().map(|p| p.stats.difficulty).fold(0.0f32, f32::max);
    for mut run in &mut q {
    run.reticle_timer = (run.reticle_timer + dt) % 1.5;
    if run.hp > 0.0 && !run.dead {
        let regen = run.stats.regen / 60.0;
        run.hp = (run.hp + regen * dt).min(run.stats.max_hp);
    }
    run.shield_cd = (run.shield_cd - dt).max(0.0);
    if run.shield_cd <= 0.0 && run.shield < run.stats.shield {
        run.shield = (run.shield + run.stats.shield * 0.35 * dt).min(run.stats.shield);
    }
    }
}
