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

#[derive(Component)]
pub struct Player {
    pub dir: Vec3,     // unit direction from planet core
    pub height: f32,   // above terrain
    pub vel_t: Vec3,   // world-space tangent velocity
    pub vel_r: f32,    // radial velocity
    pub grounded: bool,
    pub facing: Vec3,  // tangent unit vector
    pub jumps_used: i32,
    pub slide_timer: f32,
    pub slide_cd: f32,
    pub land_timer: f32, // time since landing (for bhop window)
    /// Grace after leaving footing without jumping, in which a jump still counts as from the
    /// ground. Height is terrain-relative, so walking never leaves the ground; running off
    /// the end of a Grind-Line (which rides GRIND_RAIL_LIFT above it) is what uses this.
    pub coyote: f32,
    // --- animation state (see the code-art-animation skill) ---
    pub stride: f32,     // gait phase, advanced by DISTANCE so feet don't skate
    pub gait_amp: f32,   // smoothed 0..1 blend between idle and full walk
    pub squash: f32,     // landing-squash timer (counts up to ~0.25)
    pub squash_amt: f32, // how hard the landing was
    pub lean: f32,       // smoothed lean-into-acceleration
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
    /// Edge-triggered. Carried to the host for a joiner; the local E press is still read
    /// straight from the keyboard by `interact::interact_system` until P14 routes the
    /// interactables through this.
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

/// The spotlight of an astronaut's flashlight, and whether it is lit right now.
#[derive(Component)]
pub struct FlashlightBeam {
    pub on: bool,
}

/// The glowing lens on the flashlight's body — its OWN material (one per rig), so a dark
/// lens on one astronaut leaves everyone else's lit.
#[derive(Component)]
pub struct FlashlightLens {
    pub mat: Handle<StandardMaterial>,
    pub on: bool,
}

#[derive(Component)]
pub struct PlayerRig; // camera

/// Which limb a joint drives (hero-tier rig — see the code-art-animation skill).
#[derive(Clone, Copy, PartialEq)]
pub enum Limb {
    ArmL,
    ArmR,
    LegL,
    LegR,
    Head,
    Body,
}

/// An animated joint: we always compose from `rest`, never accumulate onto the
/// live transform (the golden rule — otherwise it drifts and explodes).
#[derive(Component)]
pub struct Joint {
    pub limb: Limb,
    pub rest: Transform,
    /// smoothed drag value, used by the head/body lag layer
    pub lag: f32,
}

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
}

impl Default for CamRig {
    fn default() -> Self {
        Self { forward: Vec3::NEG_Z, pitch: 0.55, last_body: None, focus: Vec3::ZERO, glide: None, unshaken: None }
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
    // level from the very first copy of its body it receives (`coop::adopt_drop_in`).
    let vitals = crate::net::PlayerVitals {
        level: sheet.level,
        drop_level: sheet.drop_level.min(u8::MAX as u32) as u8,
        grace: sheet.grace.ceil().clamp(0.0, 255.0) as u8,
        ..Default::default()
    };

    let root = commands
        .spawn((
            Player {
                dir,
                height: 0.0,
                vel_t: Vec3::ZERO,
                vel_r: 0.0,
                grounded: true,
                facing: sphere::tangent_frame(dir).0,
                jumps_used: 0,
                slide_timer: 0.0,
                slide_cd: 0.0,
                land_timer: 10.0,
                coyote: 0.0,
                stride: 0.0,
                gait_amp: 0.0,
                squash: 1.0,
                squash_amt: 0.0,
                lean: 0.0,
            },
            sheet,
            PlayerId(id),
            InputIntent::default(),
            RigHero(character),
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
                crate::arsenal::NetWeaponVis::default(),
                bevy_replicon::prelude::Replicated,
            ),
            Transform::from_translation(pos),
            Visibility::default(),
            StageScoped,
        ))
        .insert_if(LocalPlayer, || is_local)
        .id();
    build_astronaut_rig(commands, root, meshes, materials, character.look(), is_local);
    root
}

/// Which suit an astronaut's rig was built in. Compared against the sheet by
/// `refit_astronaut_rigs`, because on a co-op host a peer is seated before its first build
/// heartbeat says which hero it plays.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub struct RigHero(pub crate::content::characters::AstronautKind);

/// Rebuild an astronaut's rig in its suit whenever the sheet's suit and the rig
/// disagree. Every child of an astronaut is rig, so the swap is clear-and-rebuild.
pub fn refit_astronaut_rigs(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(Entity, &PlayerState, &mut RigHero, Has<LocalPlayer>)>,
) {
    for (e, ps, mut rig, local) in &mut q {
        if rig.0 == ps.character {
            continue;
        }
        rig.0 = ps.character;
        commands.entity(e).despawn_related::<Children>();
        build_astronaut_rig(&mut commands, e, &mut meshes, &mut materials, ps.character.look(), local);
    }
}

/// Build the astronaut's VISUAL rig as children of `root`: torso, helmet, four animated
/// limbs, tool and flashlight. It is always Milo (locked direction #3): his body, backpack
/// and turtle-shell patch never change; `look` is the suit he wears over them, its palette,
/// trim and helmet (`suits::helmet_meshes`). Deliberately separate from `spawn_player` so a networked
/// remote player can wear the same look WITHOUT inheriting `Player`, `PlayerState` or
/// `StageScoped` — a replicated entity is owned by the server, and giving it a `Player`
/// would both stomp its network-driven transform in `player_physics` and break the many
/// `.single()` player queries across the codebase.
///
/// The meshes, and the materials that only depend on the suit's colours, are built once per
/// session and shared by every rig (L9: each astronaut, on every stage entry and every
/// re-suit, used to allocate its own eight meshes and five materials). Only the flashlight
/// lens stays per-astronaut: its glow follows that astronaut's own F switch. And only the
/// `local` astronaut's flashlight casts shadows — with four players, every teammate's beam
/// rendered its own spot shadow map on top of the sun's cascades.
pub fn build_astronaut_rig(
    commands: &mut Commands,
    root: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    look: crate::content::characters::SuitLook,
    local: bool,
) {
    let (suit_color, visor_color, trim_color) = (look.suit, look.visor, look.trim);
    let suit = rig_material(materials, RigMat::Suit, suit_color, || StandardMaterial {
        base_color: suit_color,
        perceptual_roughness: 0.7,
        ..default()
    });
    let visor = rig_material(materials, RigMat::Visor, visor_color, || StandardMaterial {
        base_color: visor_color,
        emissive: visor_color.to_linear() * 1.2,
        perceptual_roughness: 0.15,
        ..default()
    });
    let pack = rig_material(materials, RigMat::Pack, Color::WHITE, || StandardMaterial {
        base_color: Color::srgb(0.8, 0.8, 0.85),
        perceptual_roughness: 0.9,
        ..default()
    });
    let trim = rig_material(materials, RigMat::Trim, trim_color, || StandardMaterial {
        base_color: trim_color,
        perceptual_roughness: 0.45,
        metallic: 0.2,
        ..default()
    });
    // the turtle patch's colours are in its vertices
    let patch_mat = rig_material(materials, RigMat::Patch, Color::WHITE, || StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.6,
        ..default()
    });
    let torso_mesh = rig_mesh(meshes, RigMesh::Torso, astronaut_torso_mesh);
    let backpack = rig_mesh(meshes, RigMesh::Backpack, backpack_mesh);
    let style = look.helmet;
    // the helmet's three parts are built together; each handle is cached on its own
    let mut parts: Option<[Mesh; 3]> = None;
    let mut part = |i: usize| {
        let parts = parts.get_or_insert_with(|| crate::suits::helmet_meshes(style));
        std::mem::replace(&mut parts[i], Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default()))
    };
    let helmet = rig_mesh(meshes, RigMesh::HelmetShell(style), || part(0));
    let helmet_trim = rig_mesh(meshes, RigMesh::HelmetTrim(style), || part(1));
    let helmet_glow = rig_mesh(meshes, RigMesh::HelmetGlow(style), || part(2));
    let body_trim = rig_mesh(meshes, RigMesh::BodyTrim, crate::suits::body_trim_mesh);
    let arm_cuff = rig_mesh(meshes, RigMesh::ArmCuff, crate::suits::arm_cuff_mesh);
    let leg_cuff = rig_mesh(meshes, RigMesh::LegCuff, crate::suits::leg_cuff_mesh);
    let patch = rig_mesh(meshes, RigMesh::TurtlePatch, crate::suits::turtle_patch_mesh);
    let arm_mesh = rig_mesh(meshes, RigMesh::Arm, astronaut_arm_mesh);
    let leg_mesh = rig_mesh(meshes, RigMesh::Leg, astronaut_leg_mesh);
    let tool_mesh = rig_mesh(meshes, RigMesh::Tool, || Mesh::from(Cuboid::new(0.14, 0.16, 0.68)));
    let lens_mesh = rig_mesh(meshes, RigMesh::Lens, || Mesh::from(Cuboid::new(0.09, 0.09, 0.2)));
    let tool_mat = rig_material(materials, RigMat::Tool, Color::WHITE, || StandardMaterial {
        base_color: Color::srgb(0.25, 0.27, 0.32),
        perceptual_roughness: 0.5,
        metallic: 0.6,
        ..default()
    });

    commands.entity(root).with_children(|p| {
            // ---- BODY joint: torso + backpack ride here so they can bob/lean ----
            let body_rest = Transform::from_xyz(0.0, 0.0, 0.0);
            p.spawn((
                Joint { limb: Limb::Body, rest: body_rest, lag: 0.0 },
                body_rest,
                Visibility::default(),
            ))
            .with_children(|b| {
                b.spawn((
                    Mesh3d(torso_mesh),
                    MeshMaterial3d(suit.clone()),
                    Transform::IDENTITY,
                ));
                b.spawn((
                    Mesh3d(backpack),
                    MeshMaterial3d(pack),
                    Transform::from_xyz(0.0, 0.18, 0.0),
                ));
                b.spawn((RigPart::Trim, Mesh3d(body_trim), MeshMaterial3d(trim.clone()), Transform::IDENTITY));
                // Milo's mark, the same in every suit: his turtle, strapped to his back
                b.spawn((RigPart::TurtlePatch, Mesh3d(patch), MeshMaterial3d(patch_mat), Transform::from_xyz(0.0, 0.18, 0.0)));
            });

            // ---- HEAD joint: helmet + visor (gets the drag/scan layer) ----
            let head_rest = Transform::from_xyz(0.0, 0.7, 0.0);
            p.spawn((
                Joint { limb: Limb::Head, rest: head_rest, lag: 0.0 },
                head_rest,
                Visibility::default(),
            ))
            .with_children(|h| {
                h.spawn((RigPart::Helmet(style), Mesh3d(helmet), MeshMaterial3d(suit.clone()), Transform::IDENTITY));
                h.spawn((Mesh3d(helmet_trim), MeshMaterial3d(trim.clone()), Transform::IDENTITY));
                // the visor, and whatever else on this helmet glows
                h.spawn((Mesh3d(helmet_glow), MeshMaterial3d(visor), Transform::IDENTITY));
            });

            // ---- LIMB joints: arms pivot at shoulders, legs at hips ----
            for (limb, x, y, mesh, cuff) in [
                (Limb::ArmL, -0.34, 0.42, arm_mesh.clone(), arm_cuff.clone()),
                (Limb::ArmR, 0.34, 0.42, arm_mesh, arm_cuff),
                (Limb::LegL, -0.15, -0.3, leg_mesh.clone(), leg_cuff.clone()),
                (Limb::LegR, 0.15, -0.3, leg_mesh, leg_cuff),
            ] {
                // arms rest with a slight outward splay (asymmetry sells life)
                let rest = Transform::from_xyz(x, y, 0.0).with_rotation(
                    if matches!(limb, Limb::ArmL | Limb::ArmR) {
                        Quat::from_rotation_z(if x < 0.0 { 0.12 } else { -0.12 })
                    } else {
                        Quat::IDENTITY
                    },
                );
                p.spawn((
                    Joint { limb, rest, lag: 0.0 },
                    Mesh3d(mesh),
                    MeshMaterial3d(suit.clone()),
                    rest,
                ))
                .with_child((Mesh3d(cuff), MeshMaterial3d(trim.clone()), Transform::IDENTITY));
            }
            // hand tool (whatever weapon is equipped, this is its silhouette)
            p.spawn((
                Mesh3d(tool_mesh),
                MeshMaterial3d(tool_mat),
                Transform::from_xyz(0.42, 0.12, -0.28),
            ));
            // flashlight body + glowing lens, mounted on top of the tool
            let lens_mat = materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.97, 0.85),
                emissive: LinearRgba::rgb(6.0, 5.6, 4.6),
                unlit: true,
                ..default()
            });
            p.spawn((
                Mesh3d(lens_mesh),
                MeshMaterial3d(lens_mat.clone()),
                FlashlightLens { mat: lens_mat, on: true },
                Transform::from_xyz(0.42, 0.24, -0.52),
            ));
            // the beam itself: a real spotlight aimed where the astronaut faces (the
            // weapon's aim — §4 "where you aim your build is where you can see")
            p.spawn((
                FlashlightBeam { on: true },
                SpotLight {
                    color: Color::srgb(1.0, 0.96, 0.86),
                    // Tome of Nightfall scales these and the F switch darkens them
                    // (`player::sync_flashlights`)
                    intensity: FLASHLIGHT_INTENSITY,
                    range: FLASHLIGHT_RANGE,
                    radius: 0.05,
                    inner_angle: 0.22,
                    outer_angle: 0.55,
                    shadows_enabled: local,
                    ..default()
                },
                Transform::from_xyz(0.42, 0.3, -0.5)
                    .with_rotation(Quat::from_rotation_x(-0.10)),
            ));
        });
}

/// The parts of a rig that say which suit it wears (read by the headless `--suits` probe).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum RigPart {
    /// The helmet's shell, in this style.
    Helmet(crate::content::characters::Helmet),
    /// The torso's trim (its material carries the suit's trim colour).
    Trim,
    /// The turtle-shell patch every suit keeps.
    TurtlePatch,
}

/// The rig's shared meshes, one stable handle each (see `build_astronaut_rig`).
#[derive(Clone, Copy)]
enum RigMesh {
    Torso,
    Backpack,
    Arm,
    Leg,
    Tool,
    Lens,
    BodyTrim,
    ArmCuff,
    LegCuff,
    TurtlePatch,
    /// Each suit's helmet, in three parts (`suits::helmet_meshes`).
    HelmetShell(crate::content::characters::Helmet),
    HelmetTrim(crate::content::characters::Helmet),
    HelmetGlow(crate::content::characters::Helmet),
}

impl RigMesh {
    /// Its asset id's low half: a small integer per part (clear of the material keys).
    fn id(self) -> u64 {
        match self {
            RigMesh::Torso => 0,
            RigMesh::Backpack => 1,
            RigMesh::Arm => 4,
            RigMesh::Leg => 5,
            RigMesh::Tool => 6,
            RigMesh::Lens => 7,
            RigMesh::BodyTrim => 8,
            RigMesh::ArmCuff => 9,
            RigMesh::LegCuff => 10,
            RigMesh::TurtlePatch => 11,
            RigMesh::HelmetShell(h) => 100 + h as u64,
            RigMesh::HelmetTrim(h) => 200 + h as u64,
            RigMesh::HelmetGlow(h) => 300 + h as u64,
        }
    }
}

/// Which slot of the rig a shared material fills (half of its cache key; the colour is the
/// other half).
#[derive(Clone, Copy, Hash)]
enum RigMat {
    Suit,
    Visor,
    Pack,
    Tool,
    Trim,
    Patch,
}

/// The high half of the rig's shared-asset UUIDs.
const RIG_ASSET_UUID_HI: u64 = 0xA570_B0_7E_2169_0001;

fn rig_mesh(meshes: &mut Assets<Mesh>, which: RigMesh, build: impl FnOnce() -> Mesh) -> Handle<Mesh> {
    let h = Handle::Uuid(bevy::asset::uuid::Uuid::from_u64_pair(RIG_ASSET_UUID_HI, which.id()), default());
    let _ = meshes.get_or_insert_with(&h, build);
    h
}

fn rig_material(
    materials: &mut Assets<StandardMaterial>,
    which: RigMat,
    color: Color,
    build: impl FnOnce() -> StandardMaterial,
) -> Handle<StandardMaterial> {
    use std::hash::{Hash, Hasher};
    let mut key = std::collections::hash_map::DefaultHasher::new();
    which.hash(&mut key);
    color.to_srgba().to_u8_array().hash(&mut key);
    // keep clear of the mesh ids (small integers) by setting the top bit
    let h = Handle::Uuid(bevy::asset::uuid::Uuid::from_u64_pair(RIG_ASSET_UUID_HI, key.finish() | 1 << 63), default());
    let _ = materials.get_or_insert_with(&h, build);
    h
}

/// The astronaut's TORSO only — limbs are separate joint entities so they can be
/// animated (hero-tier rig, per the code-art-animation skill). Suit material
/// multiplies the vertex colors: WHITE = suit tint, darker = joints/panel.
fn astronaut_torso_mesh() -> Mesh {
    use crate::meshkit::at;
    let body = Color::WHITE;
    let joint = Color::srgb(0.5, 0.5, 0.56);
    let dark = Color::srgb(0.30, 0.30, 0.36);
    let mut m = crate::meshkit::MeshData::new();
    // torso + lower torso
    m.add_box(Vec3::new(0.5, 0.55, 0.34), at(Vec3::new(0.0, 0.2, 0.0)), body);
    m.add_box(Vec3::new(0.42, 0.32, 0.3), at(Vec3::new(0.0, -0.12, 0.0)), body);
    // chest control panel
    m.add_box(Vec3::new(0.26, 0.2, 0.05), at(Vec3::new(0.0, 0.24, -0.19)), dark);
    // neck
    m.add_cylinder(0.11, 0.14, 8, at(Vec3::new(0.0, 0.52, 0.0)), joint);
    // shoulder caps (the arm joints pivot inside these)
    for s in [-1.0, 1.0] {
        m.add_sphere(0.16, 1, at(Vec3::new(0.31 * s, 0.42, 0.0)), joint);
    }
    m.build()
}

/// One arm, built pivoting at the SHOULDER (origin) and hanging down -Y so a
/// rotation about X swings it fore-aft correctly.
fn astronaut_arm_mesh() -> Mesh {
    use crate::meshkit::at;
    let body = Color::WHITE;
    let joint = Color::srgb(0.5, 0.5, 0.56);
    let mut m = crate::meshkit::MeshData::new();
    m.add_cylinder(0.1, 0.36, 8, at(Vec3::new(0.0, -0.19, 0.0)), body); // upper arm
    m.add_sphere(0.095, 1, at(Vec3::new(0.0, -0.38, 0.0)), joint); // elbow
    m.add_cylinder(0.09, 0.34, 8, at(Vec3::new(0.0, -0.55, 0.0)), body); // forearm
    m.add_sphere(0.11, 1, at(Vec3::new(0.0, -0.75, 0.0)), joint); // glove
    m.build()
}

/// One leg, pivoting at the HIP (origin), hanging down -Y.
fn astronaut_leg_mesh() -> Mesh {
    use crate::meshkit::at;
    let body = Color::WHITE;
    let joint = Color::srgb(0.5, 0.5, 0.56);
    let dark = Color::srgb(0.30, 0.30, 0.36);
    let mut m = crate::meshkit::MeshData::new();
    m.add_cylinder(0.13, 0.36, 8, at(Vec3::new(0.0, -0.18, 0.0)), body); // thigh
    m.add_sphere(0.12, 1, at(Vec3::new(0.0, -0.37, 0.0)), joint); // knee
    m.add_cylinder(0.11, 0.32, 8, at(Vec3::new(0.0, -0.54, 0.0)), body); // shin
    m.add_box(Vec3::new(0.2, 0.13, 0.32), at(Vec3::new(0.0, -0.72, -0.06)), dark); // boot
    m.build()
}

/// Backpack: main box + two life-support tanks.
fn backpack_mesh() -> Mesh {
    use crate::meshkit::at;
    let shell = Color::WHITE;
    let tank = Color::srgb(0.7, 0.72, 0.78);
    let mut m = crate::meshkit::MeshData::new();
    m.add_box(Vec3::new(0.42, 0.52, 0.24), at(Vec3::new(0.0, 0.0, 0.34)), shell);
    for s in [-1.0, 1.0] {
        m.add_cylinder(0.09, 0.5, 8, at(Vec3::new(0.13 * s, 0.0, 0.44)), tank);
    }
    m.build()
}

/// WASD + jump + slide, in the camera's tangent frame.
/// Read the keyboard into the LOCAL astronaut's movement intent; movement, the techs and
/// the joiner's input packet all consume `InputIntent`. (Panels, E at an interactable, the
/// camera's mouse look and the `--dev` keys still read the hardware themselves.)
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
        return a;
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
    planet: Res<CurrentPlanet>,
    particles: Option<Res<crate::fx::ParticleAssets>>,
    mut sfx: MessageWriter<crate::messages::SfxMsg>,
    mut q: Query<(&mut Player, &mut PlayerState, &Transform, &InputIntent, &mut crate::techs::MoveTech)>,
) {
    for (mut p, mut run, ptf, intent, mut tech) in &mut q {
    // A downed astronaut is a Tumbling Beacon: no input moves it, only the ground
    // (`coop::tumble`) — and nobody revives themselves (§11).
    if run.dead {
        continue;
    }
    let dt = time.delta_secs();
    let wish = intent.wish;

    let speed_mult = run.move_speed_mult();
    let sliding = p.slide_timer > 0.0;
    let max_speed = PLAYER_RUN_SPEED * speed_mult * if sliding { SLIDE_BOOST } else { 1.0 };

    if wish != Vec3::ZERO {
        p.vel_t = steer(p.vel_t, wish, p.grounded, max_speed, dt);
    } else if p.grounded && !sliding && p.land_timer > BHOP_WINDOW {
        // friction
        let v = p.vel_t;
        let drop = PLAYER_FRICTION * dt;
        let l = v.length();
        p.vel_t = if l <= drop { Vec3::ZERO } else { v * ((l - drop) / l) };
    }

    // speed clamp (bhop chains keep slide speed but respect the hard cap)
    let cap = if p.grounded && !sliding && p.land_timer > BHOP_WINDOW {
        max_speed
    } else {
        PLAYER_RUN_SPEED * speed_mult * SPEED_HARD_CAP
    };
    if p.vel_t.length() > cap {
        p.vel_t = p.vel_t.normalize() * cap;
    }

    // jump
    let max_jumps = 1 + run.stats.extra_jumps;
    if intent.jump {
        let can_ground = p.grounded || p.coyote > 0.0;
        if can_ground || p.jumps_used < max_jumps {
            // successful bunny-hop: jumped inside the landing window with speed kept
            if can_ground
                && p.land_timer <= BHOP_WINDOW
                && p.vel_t.length() > PLAYER_RUN_SPEED * speed_mult * 1.05
            {
                sfx.write(crate::messages::SfxMsg(crate::messages::Sfx::Bhop));
                if let Some(pa) = &particles {
                    crate::fx::burst(
                        &mut commands,
                        pa,
                        ptf.translation - p.dir * 0.7,
                        p.dir,
                        crate::fx::Pcolor::Cyan,
                        4,
                        2.5,
                    );
                }
            }
            p.vel_r = PLAYER_JUMP_VEL * run.stats.jump_height.sqrt();
            if !can_ground {
                p.jumps_used += 1;
            } else {
                p.jumps_used = 1;
            }
            p.grounded = false;
            p.coyote = 0.0;
        }
    }

    // slide — or, in the air, the press that arms a Slam (held on, it commits in
    // `player_physics`). A rail is already a slide.
    if intent.slide && !p.grounded && tech.grind.is_none() {
        tech.slam_armed = true;
        tech.slam_hold = 0.0;
    }
    if intent.slide && p.slide_cd <= 0.0 && p.grounded && tech.grind.is_none() {
        p.slide_timer = SLIDE_TIME;
        p.slide_cd = SLIDE_COOLDOWN;
        let boost_dir = if wish != Vec3::ZERO { wish } else { p.facing };
        p.vel_t = boost_dir * max_speed.max(p.vel_t.length()).max(PLAYER_RUN_SPEED * speed_mult * SLIDE_BOOST);
        if let Passive::SlideFrenzy { secs, .. } = run.character.def().passive {
            run.frenzy_timer = secs;
        }
        // feel: whoosh + a kick of dust at the feet
        sfx.write(crate::messages::SfxMsg(crate::messages::Sfx::Slide));
        if let Some(pa) = &particles {
            crate::fx::burst(
                &mut commands,
                pa,
                ptf.translation - p.dir * 0.7,
                p.dir,
                crate::fx::Pcolor::White,
                6,
                3.0,
            );
        }
    }

    if wish != Vec3::ZERO {
        p.facing = wish;
    } else if p.vel_t.length() > 0.5 {
        p.facing = p.vel_t.normalize();
    }
    }
    let _ = planet; // used by physics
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
    p.slide_timer = (p.slide_timer - dt).max(0.0);
    p.slide_cd = (p.slide_cd - dt).max(0.0);
    p.coyote = (p.coyote - dt).max(0.0);
    p.land_timer += dt;
    tech.grind_cd = (tech.grind_cd - dt).max(0.0);
    run.frenzy_timer = (run.frenzy_timer - dt).max(0.0);
    // above base run speed? (Nova's "no cooldown while sprinting")
    run.fast_move = p.vel_t.length() > PLAYER_RUN_SPEED * run.move_speed_mult() * 1.08;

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
            let on = crate::techs::ride_rail(&mut p, &mut g, &lines, run.move_speed_mult(), dt);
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
        crate::coop::tumble(&mut p, &planet, run.claimed, dt);
    }

    if !riding {
    // Anti-Grav Boots: holding jump once the rise is spent holds the altitude — gravity
    // simply stops for as long as the airtime's budget lasts.
    procs.hovering = !p.grounded
        && intent.jump_held
        && procs.hover_left > 0.0
        && p.vel_r <= 0.0
        && !run.dead
        && run.has_item(crate::content::items::ItemKind::AntiGravBoots);
    if procs.hovering {
        procs.hover_left -= dt;
        p.vel_r = 0.0;
        telemetry.hover_secs += dt;
    } else {
        // gravity — Tome of Gravity pulls harder on the way down only, so the jump's apex
        // (the air builds' firing window) is kept and the landing comes sooner
        let fall = if p.vel_r < 0.0 { run.stats.fall_speed.max(0.1) } else { 1.0 };
        p.vel_r -= PLAYER_GRAVITY * fall * dt;
    }

    // advance over the sphere at current radius
    let r = planet.surface(p.dir) + p.height;
    let (new_dir, new_vel) = sphere::advance(p.dir, p.vel_t, r, dt);
    p.dir = new_dir;
    p.vel_t = new_vel;
    p.height += p.vel_r * dt;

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

    // Mars's thorn flora (§8): wading through a bush drags you down to THORN_SLOW of your
    // speed (`move_speed_mult`), lingering a moment after you leave it; a jump clears it.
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

    // terrain contact
    if p.height <= 0.0 {
        if !p.grounded {
            p.land_timer = 0.0;
            // landing squash scaled by impact speed [recipe R5]
            p.squash_amt = (p.vel_r.abs() * 0.022).clamp(0.05, 0.28);
            p.squash = 0.0;
            // a Slam's dive ends in its shockwave (`techs::slam_shockwave`, host)
            if let Some(bank) = tech.slam.take() {
                tech.slam_landed = Some(bank);
                tech.slams += 1;
            }
        }
        p.height = 0.0;
        p.vel_r = 0.0;
        p.grounded = true;
        p.jumps_used = 0;
        p.coyote = 0.12;
        procs.hover_left = ANTIGRAV_HOVER_SECS;
    } else if p.height > 0.02 {
        p.grounded = false;
    }

    // Slope-boost (§4 "slide accelerates downhill"): a slide rides the fall line — faster
    // down a crater wall, slower up the far rim — and keeps going as long as the ground
    // falls away ahead. Walking never feels the slope; this is the slide's alone.
    if p.grounded && p.slide_timer > 0.0 {
        let uphill = planet.terrain.slope(p.dir, planet.radius);
        let grade = uphill.length();
        if grade > 1e-4 {
            let fall = -uphill / grade;
            let sin = grade / (1.0 + grade * grade).sqrt();
            p.vel_t += fall * PLAYER_GRAVITY * sin * SLIDE_SLOPE_GAIN * dt;
            let cap = PLAYER_RUN_SPEED * run.move_speed_mult() * SPEED_HARD_CAP;
            if p.vel_t.length() > cap {
                p.vel_t = p.vel_t.normalize() * cap;
            }
            let heading_down = p.vel_t.normalize_or_zero().dot(fall);
            if grade * heading_down > SLIDE_SUSTAIN_SLOPE {
                p.slide_timer = p.slide_timer.max(0.1);
            }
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
                crate::techs::ride_rail(&mut p, &mut g, &lines, run.move_speed_mult(), 0.0);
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
    let pos = planet.surface_point(p.dir) + up * (p.height + PLAYER_HEIGHT * 0.5);
    tf.translation = pos;
    // lean: a rail's surf stance, a slide's dive forward, a Slam's head-down drop
    let lean = if tech.grind.is_some() {
        0.35
    } else if tech.slam.is_some() {
        0.6
    } else if p.slide_timer > 0.0 {
        0.9
    } else {
        0.0
    };
    tf.rotation = sphere::frame_quat(up, p.facing) * Quat::from_rotation_x(-lean);
    }
}

/// Animation STATE for one astronaut rig. Held by `Player` for the local astronaut and by
/// `RemoteAstronaut` for networked ones, so both wear the identical walk cycle.
#[derive(Default, Clone, Copy)]
pub struct RigAnim {
    pub stride: f32,
    pub gait_amp: f32,
    pub squash: f32,
    pub squash_amt: f32,
    pub lean: f32,
}

/// What the rig is DOING this frame. Locally this comes from physics; for a remote player
/// it is finite-differenced from replicated motion.
#[derive(Clone, Copy)]
pub struct RigDrive {
    pub speed: f32,
    pub grounded: bool,
    pub sliding: bool,
    pub vel_r: f32,
}

/// The astronaut animator, independent of where the motion came from.
/// Layered per the rig rule: start from each joint's REST pose, then add
/// (1) breathing idle [R1], (2) the distance-driven walk cycle [R2],
/// (3) lean-into-acceleration [R3], (4) landing squash [R5], (5) head drag.
/// Never accumulates onto live transforms.
pub fn animate_rig(
    a: &mut RigAnim,
    d: RigDrive,
    children: &Children,
    q_joints: &mut Query<(&mut Joint, &mut Transform)>,
    dt: f32,
    t: f32,
) {

    // --- drive the gait by DISTANCE travelled (feet don't skate) ---
    let speed = d.speed;
    let stride_len = 2.1;
    a.stride = (a.stride + speed * dt / stride_len * std::f32::consts::TAU) % std::f32::consts::TAU;

    // blend gait in/out smoothly (framerate-independent smoothing)
    let target_amp = if d.grounded { (speed / PLAYER_RUN_SPEED).clamp(0.0, 1.15) } else { 0.0 };
    let k = 1.0 - (-9.0 * dt).exp();
    a.gait_amp += (target_amp - a.gait_amp) * k;
    let amp = a.gait_amp;

    // sliding: tuck the limbs instead of walking
    let slide = if d.sliding { 1.0 } else { 0.0 };
    let slide_k = 1.0 - (-14.0 * dt).exp();
    a.lean += (slide - a.lean) * slide_k;
    let tuck = a.lean;

    // landing squash timer [R5]
    a.squash += dt;
    let squash_scale = if a.squash < 0.25 && a.squash_amt > 0.0 {
        let s = a.squash;
        if s < 0.07 {
            1.0 - a.squash_amt * (s / 0.07)
        } else {
            let e = (s - 0.07) / 0.18;
            // ease-out-back: overshoot slightly past 1.0 then settle
            let c1 = 1.70158;
            let c3 = c1 + 1.0;
            let eb = 1.0 + c3 * (e - 1.0).powi(3) + c1 * (e - 1.0).powi(2);
            1.0 - a.squash_amt * (1.0 - eb)
        }
    } else {
        1.0
    };

    // airborne stretch: lengthen along the fall/rise axis
    let air_stretch = if !d.grounded { 1.0 + (d.vel_r.abs() * 0.012).min(0.14) } else { 1.0 };

    let lp = a.stride; // left phase
    let rp = a.stride + std::f32::consts::PI; // right (anti-phase)
    let breath = (t * 2.1).sin();

    for child in children.iter() {
        let Ok((joint, mut tf)) = q_joints.get_mut(child) else { continue };
        // ALWAYS start from rest
        *tf = joint.rest;
        match joint.limb {
            Limb::LegL | Limb::LegR => {
                let ph = if joint.limb == Limb::LegL { lp } else { rp };
                // swing fore-aft; tuck up when sliding
                tf.rotation *= Quat::from_rotation_x(ph.sin() * 0.85 * amp - tuck * 0.9);
                // lift only during the swing half of the cycle
                tf.translation.y += ph.sin().max(0.0) * 0.15 * amp;
            }
            Limb::ArmL | Limb::ArmR => {
                // arms swing ANTI-phase to the leg on the same side
                let ph = if joint.limb == Limb::ArmL { rp } else { lp };
                tf.rotation *= Quat::from_rotation_x(ph.sin() * 0.62 * amp + tuck * 0.5);
                // subtle idle sway when standing still
                tf.rotation *= Quat::from_rotation_z((t * 1.3).sin() * 0.03 * (1.0 - amp));
            }
            Limb::Body => {
                // bob twice per cycle (lowest at each footfall) + waddle roll
                tf.translation.y += (1.0 - lp.sin().abs()) * 0.09 * amp;
                tf.rotation *= Quat::from_rotation_z((a.stride * 0.5).sin() * 0.075 * amp);
                // lean forward into the run, deeper while sliding
                tf.rotation *= Quat::from_rotation_x(-0.12 * amp - tuck * 0.5);
                // breathing [R1] + landing squash [R5] + air stretch, volume-ish preserved
                let sy = squash_scale * air_stretch * (1.0 + breath * 0.02 * (1.0 - amp));
                tf.scale = Vec3::new(1.0 / sy.sqrt(), sy, 1.0 / sy.sqrt());
            }
            Limb::Head => {
                // counter-bob so the helmet stays steadier than the body (drag layer)
                tf.translation.y += (1.0 - lp.sin().abs()) * 0.02 * amp;
                tf.rotation *= Quat::from_rotation_x(0.06 * amp + tuck * 0.35);
                // slow idle scan when standing still — a model at rest is a statue
                tf.rotation *= Quat::from_rotation_y((t * 0.55).sin() * 0.22 * (1.0 - amp));
            }
        }
    }
}

/// The astronaut animator — the code-art-animation skill made real.
/// Layered per the rig rule: start from each joint's REST pose, then add
/// (1) breathing idle [R1], (2) the distance-driven walk cycle [R2],
/// (3) lean-into-acceleration [R3], (4) landing squash [R5], (5) head drag.
/// Never accumulates onto live transforms.
pub fn animate_player(
    time: Res<Time>,
    mut q_player: Query<(&mut Player, &Children)>,
    mut q_joints: Query<(&mut Joint, &mut Transform)>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let t = time.elapsed_secs();
    for (mut p, children) in &mut q_player {
        let mut a = RigAnim {
            stride: p.stride,
            gait_amp: p.gait_amp,
            squash: p.squash,
            squash_amt: p.squash_amt,
            lean: p.lean,
        };
        let d = RigDrive {
            speed: p.vel_t.length(),
            grounded: p.grounded,
            sliding: p.slide_timer > 0.0,
            vel_r: p.vel_r,
        };
        animate_rig(&mut a, d, children, &mut q_joints, dt, t);
        // squash_amt is read-only to the animator; the impact systems own it.
        p.stride = a.stride;
        p.gait_amp = a.gait_amp;
        p.squash = a.squash;
        p.lean = a.lean;
    }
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
) {
    let Ok((pe, p, ptf, ps)) = q_player.single() else { return };
    let Ok(mut cam) = q_cam.single_mut() else { return };
    let dt = time.delta_secs();

    // FOV punch while sliding — speed you can feel
    if let Ok(mut proj) = q_proj.single_mut() {
        if let Projection::Perspective(pp) = &mut *proj {
            let base = std::f32::consts::FRAC_PI_4;
            // (a rail rides on the slide's timer, so a grind punches it too)
            let target = if p.slide_timer > 0.0 { base * 1.09 } else { base };
            let k = 1.0 - (-10.0 * time.delta_secs()).exp();
            pp.fov += (target - pp.fov) * k;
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

    let dist = CAM_DISTANCE;
    let back = -fwd * (dist * rig.pitch.cos());
    let lift = up * (dist * rig.pitch.sin() + CAM_HEIGHT * 0.4);

    // Clamp the TARGET above terrain (pre-lerp) so ground clearance is smoothed by the
    // easing instead of popping the final position.
    let mut target_pos = focus + back + lift;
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

    // Aim from the UNSHAKEN position so shake never becomes rotational jitter,
    // and never re-aim across a degenerate (near-zero) look vector.
    cam.translation = pos;
    let look_at = focus + up * 1.2 + fwd * 2.0;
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

/// Every machine: light or dark each drawn astronaut's flashlight from its switch — a body
/// this machine moves reads its own intent (the local switch, or a joiner's on the host,
/// from its input packets); a joiner's teammates read the replicated `NetTransform`. Only a
/// change is written, since a lens is a material edit. The beam's switch is recorded on
/// `FlashlightBeam::on`; the spotlight's intensity is written by `tomes::apply_flashlights`
/// (after this), which folds the switch into the Tome of Nightfall strength so one system
/// owns the number.
#[allow(clippy::type_complexity)]
pub fn sync_flashlights(
    bodies: Query<(Option<&InputIntent>, Option<&crate::net::NetTransform>)>,
    mut beams: Query<(&ChildOf, &mut FlashlightBeam)>,
    mut lenses: Query<(&ChildOf, &mut FlashlightLens)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let lit = |owner: Entity| match bodies.get(owner) {
        Ok((Some(intent), _)) => intent.light,
        Ok((None, Some(net))) => net.light,
        _ => true,
    };
    for (parent, mut beam) in &mut beams {
        let on = lit(parent.parent());
        if beam.on != on {
            beam.on = on;
        }
    }
    for (parent, mut lens) in &mut lenses {
        let on = lit(parent.parent());
        if lens.on != on {
            lens.on = on;
            if let Some(m) = materials.get_mut(&lens.mat) {
                // unlit: the base colour IS the glow, so a dark lens is a dark base
                m.base_color = if on { Color::srgb(1.0, 0.97, 0.85) } else { Color::srgb(0.18, 0.18, 0.2) };
                m.emissive = if on { LinearRgba::rgb(6.0, 5.6, 4.6) } else { LinearRgba::BLACK };
            }
        }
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
