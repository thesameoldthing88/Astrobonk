//! MILO: the body every suit dresses, and how he moves.
//!
//! He is a big round helmet with two eyes in the glass, a small soft body, chunky gloves and
//! boots, and a turtle shell on his back. The chase camera spends the whole game looking at
//! that back, so the shell, the helmet's crown and the weapon on his shoulder do most of the
//! acting; the eyes are for whoever he runs towards.
//!
//! **How the rig works.** Nothing is a chain of joints. The hands, the boots and the head are
//! POINTS ([`Pose`]) that each stance places on its own (run, air, slide, grind, slam, down);
//! stances are blended by weight, the weapon then takes the hand it is in, and the sleeves
//! and trouser legs are soft tubes stretched to wherever the points ended up. That is what
//! lets a two-frame swing, a somersault and a landing overlap without a pose for each pair.
//!
//! **Where it runs.** One animator ([`animate`]) for the local astronaut, a host's joiners, a
//! joiner's teammates (`remote.rs`, which have no `Player`) and the menu's mannequins
//! ([`Puppet`]). It only reads the simulation and only writes the rig's own parts: the root's
//! transform stays the controller's. Meshes are built once per look and shared (L9), painted
//! in their vertices, so every astronaut in the game draws with the same three materials.

use crate::armory::{self, Grip, WeaponFired};
use crate::config::*;
use crate::content::characters::{Helmet, SuitLook, TURTLE_SCUTES, TURTLE_SHELL, TURTLE_SKIN};
use crate::content::weapons::WeaponKind;
use crate::echo::Echo;
use crate::meshkit::{at, mix, tone, MeshData};
use crate::player::Player;
use crate::remote::RemoteAstronaut;
use crate::run::PlayerState;
use crate::suits::{self, Visor, CREAM, GOLD, RUBBER, STEEL};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub mod gear;

/// The ground under his boots, in the rig's own space (the root is at his body's centre).
pub const GROUND: f32 = -PLAYER_HEIGHT * 0.5;
/// Where the soles are below an ankle.
const SOLE: f32 = 0.135;
const NECK: Vec3 = Vec3::new(0.0, 0.03, 0.0);
/// The dome's centre above the neck.
const DOME_UP: f32 = 0.355;
const SHOULDER: Vec3 = Vec3::new(0.235, -0.045, 0.01);
const HIP: Vec3 = Vec3::new(0.125, -0.42, 0.0);
/// The turtle shell: its middle, and its half-extents.
const SHELL_AT: Vec3 = Vec3::new(0.0, -0.13, 0.285);
const SHELL_R: Vec3 = Vec3::new(0.335, 0.385, 0.255);
/// How many weapons a sheet carries that can be drawn: one in the hand, the rest afloat.
pub const ARMS: usize = 6;

// ------------------------------------------------------------------ parts

/// One drawn piece of a rig. The `--suits` probe reads the kind; the animator owns the
/// transforms.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum MiloPart {
    Pivot,
    /// The body and the shell on its back, painted in this look.
    Body(SuitLook),
    Head,
    /// The helmet's painted shell, in this style.
    Helmet(Helmet),
    Eye(usize),
    Loose,
    Hand,
    Sleeve,
    Boot,
    Leg,
    Antenna,
    Jet,
    Arm,
}

#[derive(Clone, Copy)]
struct Slot {
    solid: Entity,
    glow: Entity,
}

#[derive(Clone, Copy)]
struct Parts {
    pivot: Entity,
    body: Entity,
    head: Entity,
    eyes: [Entity; 2],
    loose: Entity,
    hands: [Entity; 2],
    sleeves: [Entity; 2],
    boots: [Entity; 2],
    legs: [Entity; 2],
    antenna: Entity,
    jets: [Entity; 2],
    arms: [Slot; ARMS],
}

/// An astronaut's rig: what it wears, its pieces, and the state of its animation.
#[derive(Component)]
pub struct Milo {
    pub look: SuitLook,
    parts: Parts,
    visor: Visor,
    /// The models mounted in each slot right now.
    mounted: [Option<WeaponKind>; ARMS],
    face: Face,
    anim: Anim,
    /// What his boots are up to, for whoever follows them (`prints`).
    pub gait: Gait,
    /// Something in the world he puts out his free hand to, a doorbell for one (`door::look`): to be
    /// said again every frame, for [`animate`] takes it.
    pub wants: Option<Vec3>,
}

/// Something he does once, by itself and in its own time, whatever the rest of him is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    /// Up off whatever he sat on, and the dust off his knees.
    DustsHimself,
}

impl Gesture {
    pub fn lasts(self) -> f32 {
        match self {
            Gesture::DustsHimself => 1.9,
        }
    }
}

/// The dust off his knees: when the first pat of it lands, and how long it is from one to the next (seconds).
const PATS: (f32, f32) = (0.62, 0.213);

/// An astronaut's movement as it is drawn, in the world's own frame.
#[derive(Clone, Copy, Default)]
pub struct Gait {
    pub phase: f32,
    pub grounded: bool,
    pub stance: Stance,
    pub vel: Vec3,
    pub vel_r: f32,
    pub impact: f32,
    pub landings: u32,
    pub air_jumps: u32,
}

impl Milo {
    /// Knocked flat: he pulls everything in for so many seconds, and then he is up again.
    pub fn floor(&mut self, secs: f32) {
        self.anim.floored = secs;
    }

    pub fn does(&mut self, what: Gesture) {
        self.anim.does = Some((what, 0.0));
    }

    /// How many pats he has given his knees so far, his right hand and his left by turns.
    pub fn pats(&self) -> usize {
        match self.anim.does {
            Some((Gesture::DustsHimself, at)) if at >= PATS.0 => (((at - PATS.0) / PATS.1) as usize + 1).min(4),
            _ => 0,
        }
    }

    /// He was somebody else's picture of him till now (`title::land`): he goes on breathing where that
    /// one left off, and nobody sees him change.
    pub fn goes_on_as(&mut self, him: &Milo) {
        let (seen, shots) = (self.anim.seen, self.anim.shots);
        self.anim = Anim { seen, shots, ..him.anim };
    }

    /// The model in his hand.
    pub fn holding(&self) -> Option<WeaponKind> {
        self.mounted[0]
    }

    /// Where his run cycle is, 0..1: his left boot comes down at 0 and his right at a half,
    /// which is where `audio::hear_body` puts the footsteps.
    pub fn stride(&self) -> f32 {
        self.anim.phase
    }

    /// The one of his weapons that is a `kind`: in his hand, or on its way round his head.
    pub fn arm(&self, kind: WeaponKind) -> Option<Entity> {
        self.mounted.iter().position(|m| *m == Some(kind)).map(|i| self.parts.arms[i].solid)
    }

    /// His head, for whoever has something to show him (`events::gaze`): what turns it does so after
    /// [`animate`], which says every frame where it belongs.
    pub fn head(&self) -> Entity {
        self.parts.head
    }

    /// He sits, and has done so for a moment.
    pub fn seated(&self) -> bool {
        self.anim.sit > 0.95
    }
}

/// The spotlight of an astronaut's flashlight, and whether it is lit right now.
#[derive(Component)]
pub struct FlashlightBeam {
    pub on: bool,
}

/// The lamp on the side of the helmet: it goes dark with its owner's switch.
#[derive(Component)]
pub struct FlashlightLens {
    pub owner: Entity,
    pub on: bool,
}

/// The bobble on his antenna is a lamp, and it comes on where there is no sun ([`light_bobbles`]):
/// a white suit in the dark is the darkest thing in the picture, and he is who everybody is
/// looking for. (One of these is the bulb. The other is the light, which is not in the bulb: from
/// there it would bleach his helmet and never reach his boots. It hangs over him on the side
/// whoever is looking stands on, as the light on the star of a film does.)
#[derive(Component)]
pub struct Bobble {
    owner: Entity,
    lit: f32,
}

/// Something no simulation drives: the wardrobe's and the title's Milo, and the gallery's.
#[derive(Component, Clone, Default)]
pub struct Puppet {
    pub drive: Drive,
    pub arms: Vec<WeaponKind>,
    pub face: Option<Face>,
    /// Fire the weapon in his hand on its own cooldown, straight ahead.
    pub fires: bool,
    /// Hold one moment of the animation (portraits, the gallery's contact sheets).
    pub still: Option<Still>,
}

/// The clocks of the animation, pinned.
#[derive(Clone, Copy, Debug, Default)]
pub struct Still {
    /// Place in the run cycle, 0..1.
    pub phase: Option<f32>,
    /// The weapon in his hand: seconds since it went off, how many times it has, its cooldown.
    pub shot: Option<(f32, u32, f32)>,
    /// Seconds into the air-jump somersault.
    pub flip: Option<f32>,
    /// How deep into a heavy landing.
    pub crouch: Option<f32>,
}

// ------------------------------------------------------------------ building

const ASSET_HI: u64 = 0xA570_B07E_2169_0002;

pub(crate) fn key(part: &str, of: impl std::hash::Hash) -> bevy::asset::uuid::Uuid {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    part.hash(&mut h);
    of.hash(&mut h);
    bevy::asset::uuid::Uuid::from_u64_pair(ASSET_HI, h.finish())
}

/// A mesh every rig shares, built the first time anyone asks for it.
pub(crate) fn shared(meshes: &mut Assets<Mesh>, id: bevy::asset::uuid::Uuid, build: impl FnOnce() -> Mesh) -> Handle<Mesh> {
    let h = Handle::Uuid(id, default());
    let _ = meshes.get_or_insert_with(&h, build);
    h
}

fn shared_mat(materials: &mut Assets<StandardMaterial>, name: &str, build: impl FnOnce() -> StandardMaterial) -> Handle<StandardMaterial> {
    let h = Handle::Uuid(key(name, "material"), default());
    let _ = materials.get_or_insert_with(&h, build);
    h
}

/// Painted cloth, enamel and metal: the colours are in the vertices.
pub fn paint(materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
    shared_mat(materials, "paint", || StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.62,
        reflectance: 0.35,
        ..default()
    })
}

/// Visor glass: dark, and it takes a hard highlight.
fn glass(materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
    shared_mat(materials, "glass", || StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.10,
        reflectance: 0.75,
        ..default()
    })
}

/// Eyes, lamps, crystals, sparks: their own light, brighter than white where they should bloom.
pub fn glow(materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
    shared_mat(materials, "glow", || StandardMaterial { base_color: Color::WHITE, unlit: true, ..default() })
}

fn unlit_lamp(materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
    shared_mat(materials, "lamp off", || StandardMaterial { base_color: Color::srgb(0.16, 0.16, 0.2), unlit: true, ..default() })
}

/// Key of a look's colours and helmet. (And of whatever he has on, as soon as it is made into one
/// mesh with them: two looks with one key are drawn with the same meshes.)
fn look_key(look: &SuitLook) -> (u128, u8) {
    let c = |c: Color| u32::from_le_bytes(c.to_srgba().to_u8_array()) as u128;
    (c(look.suit) | c(look.trim) << 32 | c(look.visor) << 64, look.helmet as u8)
}

/// The mesh `MiloPart::Body` draws for a look: the `--suits` probe checks a rig against it.
pub fn body_mesh_of(look: &SuitLook) -> Handle<Mesh> {
    Handle::Uuid(key("body", look_key(look)), default())
}

/// What a rig's flashlight does.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Beam {
    /// Only the local astronaut's casts shadows: with four players, every teammate's beam
    /// rendered its own shadow map on top of the sun's cascades (L9).
    Shadows,
    Plain,
    /// On a menu's stage there is nothing to find.
    Off,
}

/// Build Milo in `look` as the children of `root`.
///
/// Deliberately separate from `player::spawn_player` so a networked teammate can wear the
/// same look WITHOUT inheriting `Player`, `PlayerState` or `StageScoped` (see `remote.rs`).
pub fn build(
    commands: &mut Commands,
    root: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    look: SuitLook,
    beam: Beam,
) {
    let (paint, glass, glow) = (paint(materials), glass(materials), glow(materials));
    let lk = look_key(&look);
    let mut helm: Option<suits::HelmetModel> = None;
    let mut part = |i: usize| {
        let h = helm.get_or_insert_with(|| suits::helmet_model(look));
        std::mem::take(match i {
            0 => &mut h.solid,
            1 => &mut h.glass,
            _ => &mut h.glow,
        })
    };
    let solid = shared(meshes, key("helmet", lk), || part(0).build());
    let visor_glass = shared(meshes, key("glass", lk), || part(1).build());
    let lights = shared(meshes, key("lights", lk), || part(2).build());
    let visor = suits::visor_of(look.helmet);
    let loose_fit = suits::loose_of(look.helmet);
    let loose_pin = loose_fit.map_or(Vec3::ZERO, |l| l.0);
    let [loose_solid, loose_glow] = [0, 1].map(|i| {
        loose_fit.map(|_| shared(meshes, key("loose", (i, lk)), || std::mem::take(&mut suits::loose_model(look)[i]).build()))
    });
    let body = shared(meshes, key("body", lk), || body_mesh(look));
    let glove = shared(meshes, key("glove", lk), || glove_mesh(look));
    // (on his left is somebody else's, if he has it)
    let left = match look.worn.parts.shine(crate::content::journey::Part::OtherGlove) {
        Some(s) => shared(meshes, key("other glove", s as u8), || gear::other_glove(s).build()),
        None => glove.clone(),
    };
    let sleeve = shared(meshes, key("sleeve", lk), || limb_mesh(look.suit, 0.084, 0.070));
    let boot = shared(meshes, key("boot", lk), || boot_mesh(look));
    let leg = shared(meshes, key("leg", lk), || limb_mesh(look.suit, 0.098, 0.082));
    let antenna = shared(meshes, key("antenna", lk), || antenna_mesh(look));
    let bulb = shared(meshes, key("bulb", 0u8), bulb_mesh);
    let jet = shared(meshes, key("jet", 0u8), jet_mesh);
    let lens = shared(meshes, key("lens", 0u8), lens_mesh);

    let mut parts = None;
    commands.entity(root).with_children(|p| {
        let mut pivot = p.spawn((MiloPart::Pivot, Transform::IDENTITY, Visibility::default()));
        let pivot_id = pivot.id();
        let mut kids = None;
        pivot.with_children(|b| {
            let mut piece = |part: MiloPart, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>| {
                b.spawn((part, Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::IDENTITY)).id()
            };
            let body = piece(MiloPart::Body(look), &body, &paint);
            let hands = [piece(MiloPart::Hand, &left, &paint), piece(MiloPart::Hand, &glove, &paint)];
            let sleeves = [piece(MiloPart::Sleeve, &sleeve, &paint), piece(MiloPart::Sleeve, &sleeve, &paint)];
            let boots = [piece(MiloPart::Boot, &boot, &paint), piece(MiloPart::Boot, &boot, &paint)];
            let legs = [piece(MiloPart::Leg, &leg, &paint), piece(MiloPart::Leg, &leg, &paint)];
            let antenna = piece(MiloPart::Antenna, &antenna, &paint);
            if beam != Beam::Off {
                b.commands().spawn((
                    ChildOf(antenna),
                    Bobble { owner: root, lit: 0.0 },
                    Mesh3d(bulb),
                    MeshMaterial3d(glow.clone()),
                    NotShadowCaster,
                    Transform::from_translation(Vec3::Y * ANTENNA).with_scale(Vec3::ZERO),
                ));
            }
            let jets = [0, 1].map(|_| {
                b.spawn((MiloPart::Jet, Mesh3d(jet.clone()), MeshMaterial3d(glow.clone()), NotShadowCaster, Transform::from_scale(Vec3::ZERO))).id()
            });
            let hold = b.spawn((MiloPart::Arm, Transform::IDENTITY, Visibility::default())).id();
            let hold_glow = b.commands().spawn((ChildOf(hold), NotShadowCaster, Transform::IDENTITY, Visibility::default())).id();

            let mut eyes = [Entity::PLACEHOLDER; 2];
            let mut loose = Entity::PLACEHOLDER;
            let head = b
                .spawn((MiloPart::Head, Transform::from_translation(NECK), Visibility::default()))
                .with_children(|h| {
                    let up = at(Vec3::Y * DOME_UP);
                    h.spawn((MiloPart::Helmet(look.helmet), Mesh3d(solid), MeshMaterial3d(paint.clone()), up));
                    h.spawn((Mesh3d(visor_glass), MeshMaterial3d(glass.clone()), up));
                    h.spawn((Mesh3d(lights), MeshMaterial3d(glow.clone()), NotShadowCaster, up));
                    for (i, eye) in eyes.iter_mut().enumerate() {
                        let mesh = shared(meshes, eye_key(Face::Open, i, &look), || eye_mesh(Face::Open, i, &look));
                        *eye = h
                            .spawn((
                                MiloPart::Eye(i),
                                Mesh3d(mesh),
                                MeshMaterial3d(glow.clone()),
                                NotShadowCaster,
                                if look.empty { Visibility::Hidden } else { Visibility::Inherited },
                                up,
                            ))
                            .id();
                    }
                    let mut l = h.spawn((MiloPart::Loose, at(Vec3::Y * DOME_UP + loose_pin), Visibility::default()));
                    if let (Some(solid), Some(light)) = (loose_solid, loose_glow) {
                        l.insert((Mesh3d(solid), MeshMaterial3d(paint.clone())));
                        l.with_child((Mesh3d(light), MeshMaterial3d(glow.clone()), NotShadowCaster, Transform::IDENTITY));
                    }
                    loose = l.id();
                    // the flashlight: a lamp clipped to the right temple
                    h.spawn((
                        FlashlightLens { owner: root, on: true },
                        Mesh3d(lens),
                        MeshMaterial3d(glow.clone()),
                        NotShadowCaster,
                        up * suits::lamp_of(look.helmet),
                    ));
                })
                .id();
            kids = Some((body, head, eyes, loose, hands, sleeves, boots, legs, antenna, jets, Slot { solid: hold, glow: hold_glow }));
        });
        // the other weapons float in the ROOT's space, so a somersault doesn't fling them
        let mut slots = Vec::with_capacity(ARMS);
        for _ in 1..ARMS {
            let solid = p.spawn((MiloPart::Arm, Transform::from_scale(Vec3::ZERO), Visibility::default())).id();
            let glow = p.commands().spawn((ChildOf(solid), NotShadowCaster, Transform::IDENTITY, Visibility::default())).id();
            slots.push(Slot { solid, glow });
        }
        // the beam itself: a real spotlight aimed where he faces (§4: "where you aim your
        // build is where you can see"). A child of the ROOT, so it never tumbles with him.
        if beam != Beam::Off {
            p.spawn((
            FlashlightBeam { on: true },
            SpotLight {
                color: Color::srgb(1.0, 0.96, 0.86),
                // the Tome of Nightfall scales these, the F switch and daylight dim them
                // (`tomes::apply_flashlights`)
                intensity: FLASHLIGHT_INTENSITY,
                range: FLASHLIGHT_RANGE,
                radius: 0.05,
                inner_angle: 0.22,
                outer_angle: 0.55,
                shadows_enabled: beam == Beam::Shadows,
                ..default()
            },
            Transform::from_xyz(0.42, 0.55, -0.62).with_rotation(Quat::from_rotation_x(-0.10)),
            ));
            p.spawn((
                Bobble { owner: root, lit: 0.0 },
                PointLight { color: Color::srgb(1.0, 0.84, 0.58), intensity: 0.0, range: BOBBLE_RANGE, shadows_enabled: false, ..default() },
                Transform::from_translation(Vec3::Y * 2.5),
            ));
        }
        if let Some((body, head, eyes, loose, hands, sleeves, boots, legs, antenna, jets, held)) = kids {
            let mut arms = [held; ARMS];
            arms[1..].copy_from_slice(&slots);
            parts = Some(Parts { pivot: pivot_id, body, head, eyes, loose, hands, sleeves, boots, legs, antenna, jets, arms });
        }
    });
    if let Some(parts) = parts {
        gear::hang(commands, root, &parts, &look, beam, meshes, (&paint, &glass, &glow));
        commands.entity(root).insert(Milo {
            look,
            parts,
            visor,
            mounted: [None; ARMS],
            face: Face::Open,
            anim: Anim::default(),
            gait: Gait::default(),
            wants: None,
        });
    }
}

/// Which suit an astronaut's rig was built in, and with what on. Compared against the sheet by
/// `refit`, because on a co-op host a peer is seated before its first build heartbeat says which
/// suit it wears.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub struct RigHero(pub crate::content::characters::SuitKind, pub crate::worn::Worn);

/// Rebuild an astronaut's rig in its suit whenever the sheet's suit and the rig disagree.
/// Every child of an astronaut is rig, so the swap is clear-and-rebuild.
pub fn refit(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(Entity, &PlayerState, &mut RigHero, Has<crate::player::LocalPlayer>)>,
) {
    for (e, ps, mut rig, local) in &mut q {
        if !rig.set_if_neq(RigHero(ps.character, ps.worn)) {
            continue;
        }
        commands.entity(e).despawn_related::<Children>();
        let beam = if local { Beam::Shadows } else { Beam::Plain };
        build(&mut commands, e, &mut meshes, &mut materials, ps.character.look_in(ps.worn), beam);
    }
}

// ------------------------------------------------------------------ modelling

/// The flashlight's lens, facing -Z from the origin.
fn lens_mesh() -> Mesh {
    let mut m = MeshData::new();
    let tf = Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2));
    m.add_lathe(&[(0.054, -0.006), (0.036, 0.008), (0.0, 0.013)], 20, tf, Color::linear_rgb(3.0, 2.8, 2.2));
    m.build()
}

/// The small soft body, its hardware, and the shell he painted.
fn body_mesh(look: SuitLook) -> Mesh {
    let mut m = MeshData::new();
    let (suit, trim) = (look.suit, look.trim);
    // a pear, a little flat front to back, shaded where the helmet and the belt sit on it
    let k = m.mark();
    m.add_lathe(
        &[(0.0, -0.515), (0.11, -0.512), (0.20, -0.485), (0.258, -0.41), (0.280, -0.31), (0.276, -0.20), (0.252, -0.10), (0.215, -0.02), (0.17, 0.03), (0.0, 0.05)],
        30,
        Transform::IDENTITY,
        suit,
    );
    m.deform_since(k, |p| Vec3::new(p.x, p.y, p.z * 0.86));
    m.paint_since(k, |p, _, c| {
        let shade = 0.74 + 0.26 * (((p.y + 0.50) / 0.16).clamp(0.0, 1.0) * ((0.06 - p.y) / 0.14).clamp(0.0, 1.0));
        c * shade
    });
    // the neck ring the helmet locks into, and the belt
    let k = m.mark();
    m.add_lathe(&[(0.18, -0.045), (0.232, -0.035), (0.248, 0.0), (0.232, 0.038), (0.17, 0.05)], 30, Transform::IDENTITY, trim);
    m.add_lathe(&[(0.262, -0.425), (0.300, -0.412), (0.306, -0.375), (0.300, -0.338), (0.262, -0.325)], 30, Transform::IDENTITY, trim);
    m.deform_since(k, |p| Vec3::new(p.x, p.y, p.z * 0.88));
    m.add_squircle(Vec3::new(0.062, 0.050, 0.026), 5.0, 2, at(Vec3::new(0.0, -0.375, -0.268)), GOLD);
    // chest box: three buttons, only one of which he understands
    m.add_squircle(Vec3::new(0.125, 0.085, 0.045), 5.0, 3, at(Vec3::new(0.0, -0.175, -0.235)), RUBBER);
    for (x, c) in [(-0.066, Color::srgb(0.42, 0.95, 0.78)), (0.0, GOLD), (0.066, Color::srgb(0.95, 0.96, 1.0))] {
        m.add_ellipsoid(Vec3::new(0.022, 0.022, 0.014), 2, at(Vec3::new(x, -0.150, -0.280)), c);
    }
    m.add_squircle(Vec3::new(0.085, 0.013, 0.010), 4.0, 1, at(Vec3::new(0.0, -0.208, -0.279)), tone(trim, 0.8));
    m.add_tube(
        &[Vec3::new(-0.11, -0.21, -0.24), Vec3::new(-0.23, -0.27, -0.19), Vec3::new(-0.305, -0.26, -0.03), Vec3::new(-0.285, -0.20, 0.13), Vec3::new(-0.20, -0.16, 0.22)],
        &[0.022; 5],
        8,
        Transform::IDENTITY,
        tone(CREAM, 0.72),
    );
    // straps over the shoulders
    for s in [-1.0, 1.0] {
        let k = m.mark();
        m.add_tube(
            &[
                Vec3::new(0.175 * s, -0.02, 0.24),
                Vec3::new(0.180 * s, 0.045, 0.12),
                Vec3::new(0.178 * s, 0.045, -0.04),
                Vec3::new(0.165 * s, -0.03, -0.175),
                Vec3::new(0.135 * s, -0.13, -0.235),
            ],
            &[0.034; 5],
            8,
            Transform::IDENTITY,
            tone(CREAM, 0.8),
        );
        let _ = k;
    }
    // the pack: a stubby core, two thruster bells, and the shell on top of it
    m.add_squircle(Vec3::new(0.255, 0.300, 0.10), 3.6, 3, at(Vec3::new(0.0, -0.13, 0.225)), RUBBER);
    for s in [-1.0, 1.0] {
        m.add_lathe(&[(0.052, -0.055), (0.070, -0.062), (0.074, -0.05), (0.050, 0.0), (0.050, 0.05), (0.0, 0.055)], 18, at(Vec3::new(0.135 * s, -0.475, 0.235)), STEEL);
    }
    turtle_shell(&mut m);
    m.build()
}

/// The turtle shell: a dark dome, seven chunky scutes sitting proud of it, a cream rim, and a
/// felt tail because it looked wrong without one. It is the thing the player looks at most in
/// the whole game.
fn turtle_shell(m: &mut MeshData) {
    let (c, r) = (SHELL_AT, SHELL_R);
    m.add_squircle(Vec3::new(r.x * 0.97, r.y * 0.97, r.z * 0.93), 2.15, 4, at(c), TURTLE_SCUTES);
    // a point on the dome over the unit disc, and the way out of it
    let dome = |u: f32, v: f32| {
        let rho2 = (u * u + v * v).min(0.93);
        let w = (1.0 - rho2).sqrt();
        let n = Vec3::new(u / r.x, v / r.y, w / r.z).normalize();
        (Vec3::new(u * r.x, v * r.y, w * r.z), n)
    };
    let inset = |poly: &[Vec2], d: f32| -> Vec<Vec2> {
        let n = poly.len();
        (0..n)
            .map(|i| {
                let (p, c, q) = (poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]);
                let (d0, d1) = ((c - p).normalize_or_zero(), (q - c).normalize_or_zero());
                let (n0, n1) = (Vec2::new(-d0.y, d0.x), Vec2::new(-d1.y, d1.x));
                let m = (n0 + n1).normalize_or(n0);
                c + m * (d / m.dot(n0).max(0.4))
            })
            .collect()
    };
    let polar = |deg: f32, rad: f32| Vec2::new(deg.to_radians().cos(), deg.to_radians().sin()) * rad;
    let mut scute = |poly: Vec<Vec2>, tint: Color| {
        // three rings and a middle: a wall, a bevel that catches the light, a soft crown
        let mid = poly.iter().copied().sum::<Vec2>() / poly.len() as f32;
        let rings: Vec<(Vec<Vec2>, f32)> =
            vec![(inset(&poly, 0.030), -0.03), (inset(&poly, 0.034), 0.012), (inset(&poly, 0.105), 0.034), (inset(&poly, 0.20), 0.040)];
        let lift = |p: Vec2, h: f32| {
            let (q, n) = dome(p.x, p.y);
            c + q + n * h
        };
        for w in rings.windows(2) {
            let ((a, ha), (b, hb)) = (&w[0], &w[1]);
            let n = a.len();
            for i in 0..n {
                let j = (i + 1) % n;
                let shade = if *hb < 0.02 { 0.62 } else if *hb < 0.036 { 0.92 } else { 1.0 };
                m.add_quad([lift(a[i], *ha), lift(a[j], *ha), lift(b[j], *hb), lift(b[i], *hb)], tone(tint, shade));
            }
        }
        let (top, h) = &rings[3];
        let peak = lift(mid, h + 0.008);
        for i in 0..top.len() {
            let j = (i + 1) % top.len();
            m.add_facet([lift(top[i], *h), lift(top[j], *h), peak], tone(tint, 1.08));
        }
    };
    // one hexagon with six neighbours. He ran out of the first green and mixed another.
    let greens = [1.0, 0.86, 1.10, 0.92, 1.06, 0.84, 1.0];
    scute((0..6).map(|i| polar(60.0 * i as f32, 0.46)).collect(), tone(TURTLE_SHELL, 1.12));
    for i in 0..6 {
        let mid = 30.0 + 60.0 * i as f32;
        let mut poly = vec![polar(mid - 30.0, 0.46)];
        poly.extend((0..=4).map(|j| polar(mid - 30.0 + 15.0 * j as f32, 0.955)));
        poly.push(polar(mid + 30.0, 0.46));
        scute(poly, tone(mix(TURTLE_SHELL, TURTLE_SKIN, 0.10 * (i % 3) as f32), greens[i + 1]));
    }
    // the rim, notched like a pie crust
    let k = m.mark();
    m.add_torus(1.0, 0.115, 48, 10, Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)), CREAM);
    m.deform_since(k, |p| {
        let rad = Vec2::new(p.x, p.y).length().max(1e-3);
        let k = 1.0 + (rad - 1.0) * 1.05;
        c + Vec3::new(p.x / rad * k * r.x, p.y / rad * k * r.y, p.z * 0.46 - 0.012)
    });
    m.paint_since(k, |p, _, col| {
        let a = ((p.y - c.y) / r.y).atan2((p.x - c.x) / r.x) / TAU * 14.0;
        if (a - a.floor() - 0.5).abs() > 0.42 { col * 0.55 } else { col }
    });
    // the tail
    m.add_tube(
        &[c + Vec3::new(0.0, -r.y * 0.96, 0.02), c + Vec3::new(0.0, -r.y * 1.10, 0.07), c + Vec3::new(0.0, -r.y * 1.16, 0.15)],
        &[0.055, 0.040, 0.006],
        10,
        Transform::IDENTITY,
        TURTLE_SKIN,
    );
}

/// A tube one metre long down -Y, from a shoulder or hip to a wrist or ankle: stretched to
/// fit each frame.
fn limb_mesh(suit: Color, top: f32, end: f32) -> Mesh {
    let mut m = MeshData::new();
    m.add_lathe(&[(end, -1.0), (end * 1.06, -0.72), ((top + end) * 0.5, -0.4), (top, 0.0), (top * 0.7, 0.10), (0.0, 0.14)], 16, Transform::IDENTITY, suit);
    let k = 0;
    m.paint_since(k, |p, _, c| c * (0.86 + 0.14 * (-p.y * 2.5).clamp(0.0, 1.0)));
    m.build()
}

/// A mitten: the origin is the middle of the palm, the wrist is +Y, the thumb is forward.
fn glove_mesh(look: SuitLook) -> Mesh {
    let mut m = MeshData::new();
    let c = mix(look.trim, CREAM, 0.05);
    m.add_squircle(Vec3::new(0.082, 0.092, 0.080), 2.5, 3, Transform::IDENTITY, c);
    m.add_squircle(Vec3::new(0.070, 0.058, 0.074), 2.6, 2, at(Vec3::new(0.0, -0.068, 0.004)), c);
    m.add_ellipsoid(Vec3::new(0.032, 0.052, 0.034), 2, Transform::from_xyz(0.0, -0.010, -0.085).with_rotation(Quat::from_rotation_x(0.55)), c);
    m.add_lathe(&[(0.062, 0.045), (0.098, 0.052), (0.106, 0.075), (0.098, 0.100), (0.062, 0.106)], 18, Transform::IDENTITY, tone(look.trim, 0.66));
    m.build()
}

/// A moon boot: the origin is the ankle, the sole is `SOLE` below it, the toe is -Z.
fn boot_mesh(look: SuitLook) -> Mesh {
    let mut m = MeshData::new();
    let c = look.trim;
    let k = m.mark();
    m.add_squircle(Vec3::new(0.112, 0.088, 0.168), 2.9, 3, at(Vec3::new(0.0, -0.045, -0.048)), c);
    m.deform_since(k, |p| Vec3::new(p.x * (1.0 + 0.10 * (-(p.z + 0.05) / 0.17).max(0.0)), p.y, p.z));
    m.add_squircle(Vec3::new(0.122, 0.034, 0.182), 4.5, 3, at(Vec3::new(0.0, -SOLE + 0.032, -0.048)), RUBBER);
    m.add_lathe(&[(0.088, -0.02), (0.100, 0.02), (0.108, 0.052), (0.116, 0.066), (0.108, 0.092), (0.070, 0.096)], 20, Transform::IDENTITY, tone(c, 0.72));
    // the lace nobody ties
    m.add_squircle(Vec3::new(0.060, 0.014, 0.016), 3.0, 1, at(Vec3::new(0.0, 0.026, -0.112)), CREAM);
    m.build()
}

/// The antenna on his pack: a coil, a whip and a bobble. (Each world gives back another piece
/// of it: Act III.) Pinned at the origin, up +Y.
fn antenna_mesh(look: SuitLook) -> Mesh {
    let mut m = MeshData::new();
    for i in 0..4 {
        m.add_torus(0.032, 0.012, 14, 6, at(Vec3::Y * (0.012 + 0.022 * i as f32)), STEEL);
    }
    m.add_tube(&[Vec3::ZERO, Vec3::Y * 0.30, Vec3::Y * ANTENNA], &[0.017, 0.014, 0.010], 8, Transform::IDENTITY, STEEL);
    m.add_ellipsoid(Vec3::splat(0.056), 2, at(Vec3::Y * ANTENNA), mix(look.trim, GOLD, 0.25));
    m.build()
}

/// What the bobble is when it is lit.
fn bulb_mesh() -> Mesh {
    let mut m = MeshData::new();
    m.add_ellipsoid(Vec3::splat(0.095), 2, Transform::IDENTITY, Color::linear_rgb(3.0, 1.7, 0.42));
    m.build()
}

/// How long the other glove waves for.
const WAVES: f32 = 1.75;

const ANTENNA: f32 = 0.66;
const ANTENNA_AT: Vec3 = Vec3::new(-0.250, 0.130, 0.360);
/// It leans out past the helmet, or nobody would ever see it.
const ANTENNA_LEAN: Vec3 = Vec3::new(-0.30, 0.90, 0.32);

/// A thruster's flame, one metre down -Y from its bell.
fn jet_mesh() -> Mesh {
    let mut m = MeshData::new();
    m.add_lathe(&[(0.0, -1.0), (0.030, -0.72), (0.052, -0.35), (0.050, -0.10), (0.036, 0.0), (0.0, 0.01)], 14, Transform::IDENTITY, Color::linear_rgb(0.25, 1.4, 1.5));
    m.add_lathe(&[(0.0, -0.62), (0.026, -0.36), (0.030, -0.12), (0.022, 0.02), (0.0, 0.025)], 12, Transform::IDENTITY, Color::linear_rgb(2.4, 3.0, 3.0));
    m.build()
}

// ------------------------------------------------------------------ the face

/// What his eyes are doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Face {
    #[default]
    Open,
    /// Small pupils in big whites.
    Fear,
    /// Lids down over something he is about to hit.
    Grit,
    /// ^ ^
    Glee,
    /// > <
    Hurt,
    /// x x
    Out,
    Sleepy,
}

impl Face {
    pub const ALL: [Face; 7] = [Face::Open, Face::Fear, Face::Grit, Face::Glee, Face::Hurt, Face::Out, Face::Sleepy];
}

/// The light his eyes are: the visor's colour, unless that is too dark to see by.
fn eye_light(look: &SuitLook) -> Color {
    let l = look.visor.to_linear();
    let lum = 0.3 * l.red + 0.6 * l.green + 0.1 * l.blue;
    let c = if lum < 0.10 && l.red.max(l.blue) < 0.4 { Color::srgb(1.0, 0.86, 0.50) } else { mix(look.visor, Color::WHITE, 0.30) };
    tone(c, 1.7)
}

fn eye_key(face: Face, side: usize, look: &SuitLook) -> bevy::asset::uuid::Uuid {
    key("eye", (face, side, u32::from_le_bytes(look.visor.to_srgba().to_u8_array())))
}

/// One eye, flat on the glass, facing -Z. Drawn as somebody facing him sees it; `side` 0 is
/// his left eye (their right).
fn eye_mesh(face: Face, side: usize, look: &SuitLook) -> Mesh {
    let mut m = MeshData::new();
    let light = eye_light(look);
    let dark = Color::srgb(0.03, 0.04, 0.08);
    let s: f32 = if side == 0 { 1.0 } else { -1.0 };
    let oval = |c: Vec2, r: Vec2, n: usize| -> Vec<Vec2> { (0..n).map(|i| i as f32 / n as f32 * TAU).map(|a| c + Vec2::new(a.cos() * r.x, a.sin() * r.y)).collect() };
    let stroke = |m: &mut MeshData, pts: &[Vec2], r: f32| {
        let path: Vec<Vec3> = pts.iter().map(|p| p.extend(0.0)).collect();
        let k = m.mark();
        m.add_tube(&path, &vec![r; path.len()], 8, Transform::IDENTITY, light);
        m.deform_since(k, |p| Vec3::new(p.x, p.y, p.z * 0.4));
    };
    match face {
        Face::Open => {
            m.add_extrude(&oval(Vec2::ZERO, Vec2::new(0.047, 0.083), 22), 0.012, 0.003, Transform::IDENTITY, light);
            m.add_extrude(&oval(Vec2::new(0.013, 0.036), Vec2::new(0.013, 0.019), 12), 0.010, 0.002, at(Vec3::Z * 0.006), Color::linear_rgb(2.6, 2.6, 2.6));
        }
        Face::Fear => {
            m.add_extrude(&oval(Vec2::ZERO, Vec2::new(0.068, 0.092), 24), 0.012, 0.003, Transform::IDENTITY, light);
            m.add_extrude(&oval(Vec2::new(-0.012 * s, 0.0), Vec2::new(0.019, 0.026), 12), 0.010, 0.002, at(Vec3::Z * 0.006), dark);
        }
        Face::Grit | Face::Sleepy => {
            // an oval with a lid over it: down toward the nose to glare, flat to doze
            let r = Vec2::new(0.052, 0.080);
            let lid = |x: f32| if face == Face::Grit { 0.014 + s * 0.62 * x } else { -0.012 };
            let mut poly: Vec<Vec2> = Vec::new();
            for p in oval(Vec2::ZERO, r, 40) {
                let y = p.y.min(lid(p.x));
                if y > -(r.y * (1.0 - (p.x / r.x).powi(2)).max(0.0).sqrt()) - 1e-4 || p.y < 0.0 {
                    let q = Vec2::new(p.x, if p.y < lid(p.x) { p.y } else { y });
                    if poly.last().is_none_or(|l| l.distance(q) > 2e-3) {
                        poly.push(q);
                    }
                }
            }
            m.add_extrude(&poly, 0.012, 0.002, Transform::IDENTITY, light);
        }
        Face::Glee => {
            let arc: Vec<Vec2> = (0..=10).map(|i| (12.0 + 156.0 * i as f32 / 10.0f32).to_radians()).map(|a| Vec2::new(a.cos() * 0.056, a.sin() * 0.066 - 0.030)).collect();
            stroke(&mut m, &arc, 0.017);
        }
        Face::Hurt => stroke(&mut m, &[Vec2::new(0.050 * s, 0.058), Vec2::new(-0.044 * s, 0.0), Vec2::new(0.050 * s, -0.058)], 0.017),
        Face::Out => {
            for t in [-1.0, 1.0] {
                stroke(&mut m, &[Vec2::new(-0.046, -0.054 * t), Vec2::new(0.046, 0.054 * t)], 0.016);
            }
        }
    }
    // turn it to face out of the visor, and curve it to the glass
    let turn = Quat::from_rotation_y(PI);
    m.deform_since(0, |p| {
        let q = turn * p;
        Vec3::new(q.x, q.y, q.z + (p.x * p.x + p.y * p.y) / 0.9)
    });
    m.build()
}

// ------------------------------------------------------------------ what he is doing

/// What his body is up to: the stance the simulation has put it in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stance {
    #[default]
    Foot,
    /// On his back, on the shell, feet first.
    Slide,
    /// Side-on along a rail.
    Grind,
    /// Coming down shell first.
    Slam,
    /// Held up by the Anti-Grav Boots.
    Hover,
    /// Down: a turtle shell with a helmet mostly pulled into it (the Tumbling Beacon).
    Down,
    /// Sat down on something [`SEAT`] metres high.
    Sit,
}

/// How high whatever he sits on is: a folding chair, a ledge. His middle is then as high over the ground
/// as it is when he stands.
pub const SEAT: f32 = 0.43;

/// Everything the animator needs to know about this frame, from wherever it came.
#[derive(Clone, Copy, Debug)]
pub struct Drive {
    /// Velocity over the ground in the body's own frame: x to its right, y the way it faces.
    pub vel: Vec2,
    /// This build's run speed: past it, he streams.
    pub run: f32,
    pub vel_r: f32,
    pub height: f32,
    pub grounded: bool,
    pub stance: Stance,
    /// Counters: each step up is one event (`player::Player`).
    pub air_jumps: u32,
    pub landings: u32,
    pub impact: f32,
    pub level: u32,
    /// 0 fine .. 1 terrified.
    pub fear: f32,
    /// Taking a hit right now.
    pub hurt: bool,
}

impl Default for Drive {
    fn default() -> Self {
        Self {
            vel: Vec2::ZERO,
            run: PLAYER_RUN_SPEED,
            vel_r: 0.0,
            height: 0.0,
            grounded: true,
            stance: Stance::Foot,
            air_jumps: 0,
            landings: 0,
            impact: 0.0,
            level: 1,
            fear: 0.0,
            hurt: false,
        }
    }
}

/// When a weapon last went off, and where it was pointed (in the body's own frame).
#[derive(Clone, Copy)]
struct Shot {
    age: f32,
    aim: Vec3,
    count: u32,
    /// Seconds until the next one, if anyone knows: swings wind up on it.
    due: f32,
    /// The weapon's own cooldown, live.
    every: f32,
    /// All the way round.
    ring: bool,
}

impl Shot {
    /// Which way this swing goes: +1 from his right hand round to his left, then back.
    fn side(&self) -> f32 {
        if self.count % 2 == 0 {
            1.0
        } else {
            -1.0
        }
    }
}

impl Default for Shot {
    fn default() -> Self {
        Self { age: 9.0, aim: Vec3::NEG_Z, count: 0, due: 9.0, every: 1.0, ring: false }
    }
}

/// Animation state. Everything here is eased or springs; nothing is read by the simulation.
#[derive(Clone, Copy)]
struct Anim {
    awake: bool,
    phase: f32,
    pace: f32,
    rush: f32,
    air: f32,
    fall: f32,
    slide: f32,
    grind: f32,
    slam: f32,
    down: f32,
    hover: f32,
    /// Forward and sideways lean, radians, and the velocity they were taken from.
    lean: Vec2,
    vel: Vec2,
    look: Vec3,
    /// Height as a spring about 1: (stretch, its speed).
    squash: (f32, f32),
    crouch: f32,
    /// Seconds since the last air jump, landing and level-up.
    flip: f32,
    glee: f32,
    ouch: f32,
    idle: f32,
    head: Vec2,
    twist: f32,
    seen: (u32, u32, u32),
    shots: [Shot; ARMS],
    blink: f32,
    seed: f32,
    /// The antenna's tip in the world, its speed, and where it was wanted last frame.
    whip: (Vec3, Vec3, Vec3),
    loose: (Vec3, Vec3, Vec3),
    /// Where that thing is, as he sees it, and how far his hand is on its way there.
    wants: (Vec3, f32),
    sit: f32,
    /// Seconds for which he lies where he fell ([`Milo::floor`]).
    floored: f32,
    /// What he is doing besides, and for how long already.
    does: Option<(Gesture, f32)>,
    /// The glove that is not his: seconds until it waves again, and since it began to.
    waves: (f32, f32),
}

impl Default for Anim {
    fn default() -> Self {
        Self {
            awake: false,
            phase: 0.0,
            pace: 0.0,
            rush: 0.0,
            air: 0.0,
            fall: 0.0,
            slide: 0.0,
            grind: 0.0,
            slam: 0.0,
            down: 0.0,
            hover: 0.0,
            lean: Vec2::ZERO,
            vel: Vec2::ZERO,
            look: Vec3::ZERO,
            squash: (0.0, 0.0),
            crouch: 0.0,
            flip: 9.0,
            glee: 9.0,
            ouch: 9.0,
            idle: 0.0,
            head: Vec2::ZERO,
            twist: 0.0,
            seen: (0, 0, 0),
            shots: [Shot::default(); ARMS],
            blink: 2.0,
            seed: 0.0,
            whip: (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO),
            loose: (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO),
            wants: (Vec3::ZERO, 0.0),
            sit: 0.0,
            floored: 0.0,
            does: None,
            waves: (9.0, 9.0),
        }
    }
}

/// Where every point of the body is, in the pivot's space.
#[derive(Clone, Copy)]
struct Pose {
    /// Hands and ankles, his left then his right.
    hand: [Vec3; 2],
    foot: [Vec3; 2],
    /// Toe up (+) or down (-), radians.
    toe: [f32; 2],
    /// The body's own small motion on the pivot.
    bob: Vec3,
    /// The torso's (pitch, yaw, roll) on the pivot; the shoulders go with it.
    body: Vec3,
    /// The head's (pitch, yaw, roll) and how far it sinks into the collar.
    head: Vec3,
    sink: f32,
    /// The whole figure: (pitch, yaw, roll) about its middle, and lift.
    whole: Vec3,
    lift: f32,
}

impl Pose {
    const REST: Pose = Pose {
        hand: [Vec3::new(-0.375, -0.325, -0.035), Vec3::new(0.375, -0.325, -0.035)],
        foot: [Vec3::new(-0.150, GROUND + SOLE, 0.0), Vec3::new(0.150, GROUND + SOLE, 0.0)],
        toe: [0.0; 2],
        bob: Vec3::ZERO,
        body: Vec3::ZERO,
        head: Vec3::ZERO,
        sink: 0.0,
        whole: Vec3::ZERO,
        lift: 0.0,
    };

    fn toward(self, o: Pose, w: f32) -> Pose {
        if w <= 1e-3 {
            return self;
        }
        let f = |a: f32, b: f32| a + (b - a) * w;
        Pose {
            hand: [self.hand[0].lerp(o.hand[0], w), self.hand[1].lerp(o.hand[1], w)],
            foot: [self.foot[0].lerp(o.foot[0], w), self.foot[1].lerp(o.foot[1], w)],
            toe: [f(self.toe[0], o.toe[0]), f(self.toe[1], o.toe[1])],
            bob: self.bob.lerp(o.bob, w),
            body: self.body.lerp(o.body, w),
            head: self.head.lerp(o.head, w),
            sink: f(self.sink, o.sink),
            whole: self.whole.lerp(o.whole, w),
            lift: f(self.lift, o.lift),
        }
    }
}

fn ease(x: &mut f32, to: f32, rate: f32, dt: f32) {
    *x += (to - *x) * (1.0 - (-rate * dt).exp());
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn turn(v: Vec3) -> Quat {
    Quat::from_euler(EulerRot::YXZ, v.y, v.x, v.z)
}

impl Anim {
    /// Move the state on by `dt`.
    fn step(&mut self, d: &Drive, look: Vec3, up: Vec3, dt: f32) {
        if !self.awake {
            // a rig built mid-game (a stage, a new suit) starts from now, not from the first
            // jump of the run
            self.awake = true;
            self.seen = (d.air_jumps, d.landings, d.level);
            self.vel = d.vel;
            self.look = look;
            self.seed = (look.x * 17.0 + look.z * 31.0 + up.x * 11.0).fract().abs();
        }
        let speed = d.vel.length();
        let pace = speed / d.run.max(0.1);
        ease(&mut self.pace, pace, 14.0, dt);
        ease(&mut self.rush, smooth(1.10, 1.9, pace), 6.0, dt);
        let on = |s: Stance| if d.stance == s { 1.0 } else { 0.0 };
        let foot_air = !d.grounded && matches!(d.stance, Stance::Foot | Stance::Hover);
        ease(&mut self.air, f32::from(foot_air), if foot_air { 22.0 } else { 26.0 }, dt);
        ease(&mut self.fall, smooth(3.0, -5.0, d.vel_r), 11.0, dt);
        ease(&mut self.slide, on(Stance::Slide), 17.0, dt);
        ease(&mut self.grind, on(Stance::Grind), 15.0, dt);
        ease(&mut self.slam, on(Stance::Slam), 24.0, dt);
        ease(&mut self.down, on(Stance::Down), if self.floored > 0.0 { 24.0 } else { 9.0 }, dt);
        ease(&mut self.hover, on(Stance::Hover), 9.0, dt);
        ease(&mut self.sit, on(Stance::Sit), 7.0, dt);

        // ---- the run cycle turns with the ground covered, so the boots do not skate
        let stride = 1.15 + 1.45 * pace.min(1.0) + 0.7 * (pace - 1.0).clamp(0.0, 1.0);
        let turning = if d.grounded { 1.0 } else { 0.30 };
        self.phase = (self.phase + speed * dt / stride * turning).fract();

        // ---- leans: into speed gained, back from speed lost, sideways into a turn
        let gain = (d.vel - self.vel) / dt.max(1e-3);
        self.vel = d.vel;
        let turned = if self.look == Vec3::ZERO { 0.0 } else { up.dot(self.look.cross(look)).clamp(-0.5, 0.5) / dt.max(1e-3) };
        self.look = look;
        ease(&mut self.lean.x, (gain.y * 0.0065).clamp(-0.30, 0.24), 9.0, dt);
        ease(&mut self.lean.y, (turned * 0.055 * pace.min(1.6)).clamp(-0.42, 0.42), 9.0, dt);

        // ---- squash: a spring that a landing kicks down and a jump pulls long
        let rest = if d.grounded { 0.0 } else { (d.vel_r.abs() * 0.011).min(0.15) };
        let sub = (dt / 0.010).ceil().clamp(1.0, 8.0);
        for _ in 0..sub as i32 {
            let h = dt / sub;
            let acc = -430.0 * (self.squash.0 - rest) - 21.0 * self.squash.1;
            self.squash.1 += acc * h;
            self.squash.0 = (self.squash.0 + self.squash.1 * h).clamp(-0.42, 0.40);
        }

        for t in [&mut self.flip, &mut self.glee, &mut self.ouch, &mut self.waves.1] {
            *t += dt;
        }
        self.waves.0 -= dt;
        // (whoever makes him run stops him dusting his knees)
        self.does = self.does.map(|(g, t)| (g, t + dt)).filter(|(g, t)| *t < g.lasts() && (*t < 0.2 || pace < 0.35) && d.grounded);
        if d.air_jumps != self.seen.0 {
            self.flip = 0.0;
        }
        if d.landings != self.seen.1 {
            self.squash.1 -= (d.impact * 0.42).min(7.5);
            self.crouch = self.crouch.max(smooth(11.0, 22.0, d.impact));
        }
        if d.level > self.seen.2 && self.seen.2 > 0 {
            self.glee = 0.0;
        }
        self.seen = (d.air_jumps, d.landings, d.level);
        if d.hurt {
            self.ouch = 0.0;
        }
        ease(&mut self.crouch, 0.0, 4.5, dt);
        self.idle = if speed < 0.4 && d.grounded && d.stance == Stance::Foot && self.shots[0].age > 2.0 { self.idle + dt } else { 0.0 };
        self.blink -= dt;
        if self.blink < -0.13 {
            self.seed = (self.seed * 7.31 + 0.37).fract();
            self.blink = 1.4 + 3.6 * self.seed;
        }
        for s in &mut self.shots {
            s.age += dt;
        }
    }

    /// One boot of the run: `f` is its place in the cycle, 0..1. Returns how far forward it
    /// is, how high, and its toe.
    fn boot(f: f32, duty: f32, reach: f32, lift: f32) -> (f32, f32, f32) {
        if f < duty {
            let u = f / duty;
            (reach * (1.0 - 2.0 * u), 0.0, 0.34 * (1.0 - u * 3.0).max(0.0) - 0.75 * smooth(0.55, 1.0, u))
        } else {
            let u = (f - duty) / (1.0 - duty);
            // the heel kicks up behind before the knee drives through
            (reach * (2.0 * smooth(0.0, 1.0, u) - 1.0), lift * (PI * u.powf(0.72)).sin(), -0.95 * (1.0 - smooth(0.10, 0.75, u)) + 0.34 * smooth(0.6, 1.0, u))
        }
    }

    fn pose(&self, d: &Drive, t: f32) -> Pose {
        let rest = Pose::REST;
        let amp = smooth(0.03, 0.40, self.pace);
        let calm = 1.0 - amp;

        // ---- on foot: breathing at one end, a sprint at the other
        let mut p = rest;
        let (stride, way) = (1.15 + 1.45 * self.pace.min(1.0), d.vel.normalize_or(Vec2::Y));
        let reach = (0.13 * stride).min(0.355) * amp;
        let duty = (2.0 * reach / stride).clamp(0.22, 0.62);
        let lift = 0.17 * amp + 0.07 * self.rush;
        let cyc = self.phase * TAU;
        for i in 0..2 {
            let f = (self.phase + 0.5 * i as f32).fract();
            let (fwd, h, toe) = Self::boot(f, duty, reach, lift);
            p.foot[i] = rest.foot[i] + Vec3::new(way.x * fwd, h, -way.y * fwd);
            p.foot[i].x *= 1.0 - 0.32 * amp;
            p.toe[i] = toe * amp;
        }
        let mid = duty * 0.5;
        let beat = ((self.phase - mid) * 2.0 * TAU).cos();
        p.bob = Vec3::new(0.0, -0.048 * beat * amp + 0.030 * amp, 0.0);
        p.body = Vec3::new(-(0.15 * amp + 0.10 * self.rush), 0.20 * amp * (cyc - 0.4).sin(), 0.075 * amp * (cyc - mid * TAU).cos());
        p.head = Vec3::new(0.09 * amp + 0.07 * self.rush, -0.10 * amp * (cyc - 0.4).sin(), -0.055 * amp * (cyc - mid * TAU).cos());
        for (i, s) in [(0usize, -1.0f32), (1, 1.0)] {
            // arms against legs, up in front and out behind
            let swing = (cyc + PI * (1.0 - i as f32)).cos();
            let front = swing.max(0.0);
            let run = Vec3::new(s * (0.355 - 0.10 * front), -0.215 + 0.135 * front - 0.02 * beat, -0.235 * swing - 0.02);
            p.hand[i] = rest.hand[i].lerp(run, amp);
            // past a run they give up pumping and stream
            let flap = 0.022 * (t * 31.0 + i as f32 * 2.0).sin();
            p.hand[i] = p.hand[i].lerp(Vec3::new(s * 0.315, -0.085 + flap, 0.375), 0.92 * self.rush);
        }
        // standing: he breathes, shifts his weight, looks about, and after a while gives up
        let breath = (t * 2.1).sin();
        p.bob.y += 0.008 * breath * calm;
        for (i, s) in [(0usize, -1.0f32), (1, 1.0)] {
            p.hand[i] += Vec3::new(s * 0.010 * breath, 0.012 * breath, 0.0) * calm;
        }
        let shift = (t * 0.55 + self.seed * 6.0).sin();
        p.bob.x += 0.018 * shift * calm;
        p.body.z += 0.030 * shift * calm;
        p.head.y += 0.34 * (t * 0.43 + self.seed * 9.0).sin() * (t * 0.17).cos() * calm;
        p.head.x += 0.05 * (t * 0.71).sin() * calm;
        let doze = smooth(9.0, 13.0, self.idle);
        p.head += Vec3::new(-0.26 - 0.05 * (t * 1.3).sin(), 0.0, 0.10) * doze;
        // sent landing: down on one hand, and up again
        let heavy = Pose {
            hand: [Vec3::new(-0.36, GROUND + 0.16, -0.34), Vec3::new(0.46, -0.10, 0.16)],
            foot: [rest.foot[0] + Vec3::new(-0.09, 0.0, -0.10), rest.foot[1] + Vec3::new(0.10, 0.0, 0.17)],
            toe: [0.0, -0.6],
            bob: Vec3::new(0.0, -0.205, 0.0),
            body: Vec3::new(-0.44, 0.0, 0.0),
            head: Vec3::new(0.36, 0.0, 0.0),
            ..rest
        };
        p = p.toward(heavy, self.crouch * calm.max(0.45));

        // ---- off the ground: a hurdler going up, a cat coming down
        let tread = cyc.sin();
        let up_pose = Pose {
            hand: [Vec3::new(-0.40, 0.02, -0.20), Vec3::new(0.42, -0.20, 0.20)],
            foot: [rest.foot[0] + Vec3::new(0.02, 0.21, -0.23), rest.foot[1] + Vec3::new(0.0, 0.05, 0.21)],
            toe: [0.10, -0.85],
            body: Vec3::new(-0.12, 0.0, 0.0),
            head: Vec3::new(0.12, 0.0, 0.0),
            ..rest
        };
        let windmill = t * 15.0;
        let flail = 0.10 * smooth(3.0, 7.0, d.height);
        let down_pose = Pose {
            hand: [
                Vec3::new(-0.49, 0.17 + 0.03 * (t * 21.0).sin() + flail * windmill.sin(), 0.03 + flail * windmill.cos()),
                Vec3::new(0.49, 0.17 + 0.03 * (t * 21.0 + 1.7).sin() + flail * (windmill + 2.0).sin(), 0.03 + flail * (windmill + 2.0).cos()),
            ],
            foot: [rest.foot[0] + Vec3::new(-0.03, 0.10 + 0.03 * tread, -0.10 - 0.09 * tread), rest.foot[1] + Vec3::new(0.03, 0.06 - 0.03 * tread, 0.05 + 0.09 * tread)],
            toe: [0.25, -0.15],
            body: Vec3::new(0.05, 0.0, 0.0),
            head: Vec3::new(-0.20, 0.0, 0.0),
            ..rest
        };
        p = p.toward(up_pose.toward(down_pose, self.fall), self.air);
        if self.hover > 1e-3 {
            let sway = (t * 2.6).sin();
            let float = Pose {
                hand: [Vec3::new(-0.47, -0.10 + 0.03 * sway, 0.02), Vec3::new(0.47, -0.10 - 0.03 * sway, 0.02)],
                foot: [rest.foot[0] + Vec3::new(0.05, 0.05, 0.03), rest.foot[1] + Vec3::new(-0.05, 0.02, 0.06)],
                toe: [-0.5, -0.6],
                bob: Vec3::new(0.0, 0.04 * sway, 0.0),
                body: Vec3::new(0.0, 0.0, 0.05 * sway),
                ..rest
            };
            p = p.toward(float, self.hover);
        }

        // ---- on the shell: flat on his back, boots in the air, looking back at you
        if self.slide > 1e-3 {
            let shake = 0.008 * (t * 47.0).sin();
            let slide = Pose {
                hand: [Vec3::new(-0.52, -0.02 + shake, -0.10), Vec3::new(0.46, 0.02 - shake, -0.12)],
                foot: [Vec3::new(-0.19, -0.60 + 0.03 * (t * 9.0).sin(), -0.24), Vec3::new(0.17, -0.63, -0.34 + 0.03 * (t * 9.0 + 1.0).sin())],
                toe: [0.45, 0.25],
                body: Vec3::ZERO,
                head: Vec3::new(0.34, 0.0, 0.0),
                whole: Vec3::new(1.27, 0.10 * (t * 5.2).sin(), 0.05 * (t * 7.7).sin()),
                lift: -0.292 + shake,
                ..rest
            };
            p = p.toward(slide, self.slide);
        }
        // ---- on a rail: a surfer who read about surfing
        if self.grind > 1e-3 {
            let w = (t * 6.1).sin();
            let ride = Pose {
                hand: [Vec3::new(-0.55, 0.02 + 0.09 * w, -0.05), Vec3::new(0.55, 0.02 - 0.09 * w, -0.05)],
                foot: [Vec3::new(-0.27, GROUND + SOLE, -0.02), Vec3::new(0.25, GROUND + SOLE, 0.02)],
                toe: [0.0, 0.0],
                bob: Vec3::new(0.0, -0.105 + 0.012 * (t * 23.0).sin(), 0.0),
                body: Vec3::new(-0.20, 0.0, 0.09 * w),
                head: Vec3::new(0.10, 1.05, 0.0),
                whole: Vec3::new(0.0, -1.18, 0.06 * w),
                ..rest
            };
            p = p.toward(ride, self.grind);
        }
        // ---- the Slam: a cannonball with a shell on it
        if self.slam > 1e-3 {
            let ball = Pose {
                hand: [Vec3::new(-0.24, -0.34, -0.30), Vec3::new(0.24, -0.34, -0.30)],
                foot: [Vec3::new(-0.13, -0.46, -0.30), Vec3::new(0.13, -0.46, -0.30)],
                toe: [0.5, 0.5],
                head: Vec3::new(-0.30, 0.0, 0.0),
                sink: 0.05,
                whole: Vec3::new(FRAC_PI_2, 0.0, 0.0),
                lift: -0.10,
                ..rest
            };
            p = p.toward(ball, self.slam);
        }
        // ---- sat down: hands on his knees, boots on the ground, and now and then a look at them
        if self.sit > 1e-3 {
            let tap = (t * 5.0).sin().max(0.0) * smooth(0.55, 0.95, (t * 0.31 + self.seed * 7.0).sin());
            let sat = Pose {
                hand: [Vec3::new(-0.225, -0.330 + 0.006 * breath, -0.285), Vec3::new(0.225, -0.330 + 0.006 * breath, -0.285)],
                foot: [Vec3::new(-0.150, GROUND + SOLE, -0.365), Vec3::new(0.150, GROUND + SOLE, -0.365)],
                toe: [0.0, 0.42 * tap],
                body: Vec3::new(0.10 + 0.010 * breath, 0.0, 0.025 * shift),
                head: Vec3::new(-0.04 + 0.04 * (t * 0.71).sin(), 0.16 * (t * 0.37 + self.seed * 9.0).sin(), 0.03 * shift),
                ..rest
            };
            p = p.toward(sat, self.sit);
        }
        // ---- the dust off his knees: bent over, one and then the other, twice; and done
        if let Some((Gesture::DustsHimself, at)) = self.does {
            let k = smooth(0.30, 0.62, at) * (1.0 - smooth(1.50, 1.85, at));
            let pat = |i: usize| {
                let u = 0.5 * ((at - PATS.0) / PATS.1 + i as f32) * TAU;
                0.075 * u.sin()
            };
            let bent = Pose {
                hand: [Vec3::new(-0.215 - pat(0).max(0.0) * 1.4, -0.475 + pat(0), -0.235), Vec3::new(0.215 + pat(1).max(0.0) * 1.4, -0.475 + pat(1), -0.235)],
                foot: [rest.foot[0] + Vec3::new(-0.015, 0.0, -0.03), rest.foot[1] + Vec3::new(0.015, 0.0, 0.05)],
                bob: Vec3::new(0.0, -0.045, 0.02),
                body: Vec3::new(-0.52, 0.10 * (at * 14.0).sin(), 0.0),
                head: Vec3::new(-0.12, 0.0, 0.0),
                ..rest
            };
            p = p.toward(bent, k);
        }
        // ---- down: what a turtle does
        if self.down > 1e-3 {
            let tucked = Pose {
                hand: [Vec3::new(-0.235, -0.20, -0.08), Vec3::new(0.235, -0.20, -0.08)],
                foot: [Vec3::new(-0.115, -0.505, -0.02), Vec3::new(0.115, -0.505, -0.02)],
                toe: [0.0; 2],
                head: Vec3::new(0.05 * (t * 1.7).sin(), 0.16 * (t * 1.1).sin(), 0.0),
                sink: 0.20,
                ..rest
            };
            p = p.toward(tucked, self.down);
        }
        p
    }

    /// The face for this moment.
    fn face(&self, d: &Drive) -> Face {
        if d.stance == Stance::Down {
            Face::Out
        } else if self.ouch < 0.32 {
            Face::Hurt
        } else if self.glee < 1.4 {
            Face::Glee
        } else if d.fear > 0.6 {
            Face::Fear
        } else if self.slide > 0.5 || self.rush > 0.7 || self.grind > 0.5 {
            Face::Glee
        } else if self.shots[0].age < 0.9 {
            Face::Grit
        } else if self.idle > 11.0 {
            Face::Sleepy
        } else {
            Face::Open
        }
    }
}

/// The rotation that stands a model's +Y along `up`, its +X as near `across` as that allows.
fn stand(up: Vec3, across: Vec3) -> Quat {
    let y = up.normalize_or(Vec3::Y);
    let x = (across - y * across.dot(y)).normalize_or(y.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))).normalize()
}

/// Where the weapon in his hand is, in the pivot's space, and what the hands do about it.
struct Hold {
    tf: Transform,
    right: Vec3,
    left: Option<Vec3>,
    /// How much of the arms' own motion this overrides, 0..1.
    grip: f32,
    /// Turn of the shoulders and head toward the work (radians about up).
    twist: f32,
    gaze: f32,
    /// Turn of the whole of him: a hammer thrower goes with the hammer.
    whirl: f32,
}

impl Anim {
    /// Hold and use `kind`. Everything is worked out in the pivot's space round the line of
    /// the last shot, so he can run one way and hit another.
    fn hold(&self, kind: WeaponKind, body: Pose, t: f32) -> Hold {
        let shot = self.shots[0];
        let yaw = shot.aim.x.atan2(-shot.aim.z); // 0 ahead, + to his right
        let toward = |a: f32| Quat::from_rotation_y(-a) * Vec3::NEG_Z;
        let pulse = 0.5 + 0.5 * (t * 2.1).sin();
        let run_hand = body.hand[1];
        match armory::grip(kind) {
            Grip::Swing => {
                // carried on the shoulder...
                let bounce = (run_hand - Pose::REST.hand[1]) * 0.22;
                let carry = Vec3::new(0.385, -0.165, -0.035) + bounce;
                let lean = Vec3::new(0.30, 0.82, 0.47 + 0.02 * pulse + bounce.y * 0.8).normalize();
                // ...then through the arc, one way and back the other
                let len = (shot.every * 0.85).clamp(0.16, 0.34);
                let u = (shot.age / len).min(1.0);
                let side = shot.side();
                let sweep = 1.0 - (1.0 - u).powi(3);
                let mut w = 1.0 - smooth(len, len + 0.24, shot.age);
                if shot.ring || matches!(kind.def().behavior, crate::content::weapons::Behavior::MeleeArc { arc_deg, .. } if arc_deg >= 359.0) {
                    // the whole way round: arms out, and hang on
                    let cock = (1.0 - smooth(0.02, 0.17, shot.due)) * (1.0 - w);
                    let k = w.max(cock);
                    let at = if cock > w { -side * PI } else { side * PI * (1.0 - 2.0 * sweep) };
                    let hand = carry.lerp(Vec3::new(0.05, -0.115, -0.40), k);
                    let axis = Vec3::new(0.06, 0.10 + 0.14 * (1.0 - u), -1.0).normalize();
                    let rot = stand(lean, Vec3::X).slerp(stand(axis, Vec3::X), k);
                    return Hold {
                        tf: Transform::from_translation(hand).with_rotation(rot),
                        right: hand,
                        left: (k > 0.3).then_some(hand + rot * Vec3::Y * 0.17),
                        grip: 1.0,
                        twist: 0.0,
                        gaze: 0.0,
                        whirl: -(at + yaw) * if cock > w { cock * 0.35 } else { w },
                    };
                }
                let mut th = side * (1.95 - 3.7 * sweep);
                // wind-up: when the next one is known to be coming
                let cock = (1.0 - smooth(0.02, 0.17, shot.due)) * (1.0 - w);
                if cock > w {
                    w = cock;
                    th = -side * 2.05;
                }
                let d = toward(yaw + th);
                let tilt = 0.24 * side;
                let across = toward(yaw + FRAC_PI_2);
                let plane = |v: Vec3| v + Vec3::Y * (v.dot(across) * tilt);
                let hand = Vec3::new(0.0, -0.115, 0.0) + plane(d) * 0.37;
                let axis = (plane(toward(yaw + th - side * 0.55 * (1.0 - u))) + Vec3::Y * 0.10).normalize();
                let at_hand = carry.lerp(hand, w);
                // carried flat side to the camera; swung edge first
                let rot = stand(lean, Vec3::X).slerp(stand(axis, toward(yaw + th + FRAC_PI_2)), w);
                let up = rot * Vec3::Y;
                Hold {
                    tf: Transform::from_translation(at_hand).with_rotation(rot),
                    right: at_hand,
                    left: (w > 0.3).then_some(at_hand + up * 0.17),
                    grip: 1.0,
                    twist: (-(yaw * 0.55 + th * 0.40) * w).clamp(-1.3, 1.3),
                    gaze: -yaw * w,
                    whirl: 0.0,
                }
            }
            Grip::Aim { two } => {
                let ready = 1.0 - smooth(1.1, 1.7, shot.age);
                let kick = (-shot.age * 15.0).exp();
                let a = (toward(yaw) + Vec3::Y * 0.04).normalize();
                let idle_dir = Vec3::new(-0.10, -0.42, -0.90).normalize();
                let dir = idle_dir.lerp(a, ready).normalize_or(a);
                let right = toward(yaw + FRAC_PI_2);
                let aimed = if two {
                    Vec3::new(0.0, -0.195, 0.0) + a * 0.34 + right * 0.16
                } else {
                    Vec3::new(0.0, -0.060, 0.0) + right * 0.27 + a * 0.36
                };
                let low = if two { Vec3::new(0.23, -0.30, -0.24) } else { Vec3::new(0.33, -0.27, -0.20) } + (run_hand - Pose::REST.hand[1]) * 0.35;
                let hand = low.lerp(aimed, ready) - dir * 0.11 * kick;
                let rot = Transform::IDENTITY.looking_to(dir, Vec3::Y).rotation * Quat::from_rotation_x(0.42 * kick);
                Hold {
                    tf: Transform::from_translation(hand).with_rotation(rot),
                    right: hand + rot * Vec3::new(0.0, -0.045, 0.02),
                    left: two.then_some(hand + rot * Vec3::new(-0.03, 0.015, -0.20)),
                    grip: 1.0,
                    twist: (-yaw * 0.55 * ready).clamp(-1.1, 1.1),
                    gaze: -yaw * ready,
                    whirl: 0.0,
                }
            }
            Grip::Throw => {
                let len = 0.30;
                let u = (shot.age / len).min(1.0);
                let w = 1.0 - smooth(len * 0.8, len + 0.22, shot.age);
                // over the shoulder and through
                let sweep = 1.0 - (1.0 - u).powi(3);
                let a = toward(yaw);
                let right = toward(yaw + FRAC_PI_2);
                let ang = 2.3 - 2.9 * sweep;
                let arc = Vec3::new(0.0, -0.02, 0.0) + right * (0.30 - 0.26 * sweep) + a * (0.42 * ang.cos()) + Vec3::Y * (0.40 * ang.sin()).max(-0.16);
                let hand = (run_hand + Vec3::new(0.02, 0.04, -0.03)).lerp(arc, w);
                // it is gone until it is nearly due again, then it is back in his hand
                let back = smooth(shot.every * 0.42, shot.every * 0.42 + 0.14, shot.age);
                let pop = back * (1.0 + 0.45 * (1.0 - smooth(shot.every * 0.42 + 0.06, shot.every * 0.42 + 0.32, shot.age)) * back);
                let dir = (Vec3::new(0.10, 0.16, -1.0)).normalize();
                Hold {
                    tf: Transform::from_translation(hand + Vec3::new(0.0, -0.01, -0.03))
                        .with_rotation(Transform::IDENTITY.looking_to(dir, Vec3::Y).rotation * Quat::from_rotation_z(-0.35))
                        .with_scale(Vec3::splat(pop.max(0.001))),
                    right: hand,
                    left: None,
                    grip: 0.25 + 0.75 * w,
                    twist: (-yaw * 0.5 * w - 0.55 * w * (1.0 - 2.0 * sweep)).clamp(-1.1, 1.1),
                    gaze: -yaw * w,
                    whirl: 0.0,
                }
            }
            Grip::Raise => {
                let w = 1.0 - smooth(0.32, 0.62, shot.age);
                let ring = (-shot.age * 4.5).exp() * (shot.age * 36.0).sin();
                let low = Vec3::new(0.375, -0.185, -0.175) + (run_hand - Pose::REST.hand[1]) * 0.35;
                let high = Vec3::new(0.40, 0.26, -0.24);
                let hand = low.lerp(high, w) + Vec3::Y * 0.05 * ring;
                let tilt = Quat::from_euler(EulerRot::YXZ, 0.0, -0.18 - 0.22 * w, -0.26 + 0.55 * ring);
                // bells hang mouth down until they are rung
                let flip = if matches!(kind, WeaponKind::CosmonautsBell | WeaponKind::Angelus) { PI * (1.0 - w) } else { 0.0 };
                Hold {
                    tf: Transform::from_translation(hand).with_rotation(tilt * Quat::from_rotation_x(flip)).with_scale(Vec3::splat(1.0 + 0.16 * (-shot.age * 7.0).exp())),
                    right: hand,
                    left: None,
                    grip: 0.85,
                    twist: (-yaw * 0.35 * w).clamp(-0.8, 0.8),
                    gaze: -yaw * w,
                    whirl: 0.0,
                }
            }
            Grip::Shoulder => {
                let ready = 1.0 - smooth(1.1, 1.8, shot.age);
                let kick = (-shot.age * 9.0).exp();
                let y = yaw.clamp(-1.0, 1.0) * ready;
                let dir = (toward(y) + Vec3::Y * (0.06 + 0.10 * (1.0 - ready))).normalize();
                let at_shoulder = Vec3::new(0.515, 0.115, 0.03) - dir * 0.17 * kick + body.bob * 0.4;
                let rot = Transform::IDENTITY.looking_to(dir, Vec3::Y).rotation * Quat::from_rotation_x(0.24 * kick);
                Hold {
                    tf: Transform::from_translation(at_shoulder).with_rotation(rot),
                    right: at_shoulder + rot * Vec3::new(-0.02, -0.185, -0.15),
                    left: None,
                    grip: 1.0,
                    twist: (-yaw * 0.45 * ready).clamp(-0.9, 0.9),
                    gaze: -yaw * ready,
                    whirl: 0.0,
                }
            }
        }
    }
}

// ------------------------------------------------------------------ the animator

/// A point on a spring in the world: it follows `want`, keeping the speed it had when `want`
/// changes its mind. Anything that jumps metres was teleported, and is put back.
fn trail(s: &mut (Vec3, Vec3, Vec3), want: Vec3, stiff: f32, damp: f32, dt: f32) -> Vec3 {
    let (mut p, mut v, last) = *s;
    if last == Vec3::ZERO || last.distance_squared(want) > 9.0 || p.distance_squared(want) > 1.0 {
        *s = (want, Vec3::ZERO, want);
        return want;
    }
    let vw = (want - last) / dt.max(1e-3);
    let sub = (dt / 0.008).ceil().clamp(1.0, 8.0);
    for i in 0..sub as i32 {
        let h = dt / sub;
        let w = last.lerp(want, (i as f32 + 1.0) / sub);
        v += ((w - p) * stiff + (vw - v) * damp) * h;
        p += v * h;
    }
    *s = (p, v, want);
    p
}

/// Turn the unit tube down -Y into one from `a` to `b`.
fn reach(a: Vec3, b: Vec3) -> Transform {
    let d = b - a;
    let len = d.length().max(0.02);
    Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Y, d / len)).with_scale(Vec3::new(1.0, len, 1.0))
}

/// What a sheet puts in his hands and round his head, and when each of it is due.
fn load(ps: &PlayerState, arms: &mut [Option<WeaponKind>; ARMS], shots: &mut [Shot; ARMS]) {
    let rate = ps.attack_speed().max(0.05);
    for ((arm, shot), w) in arms.iter_mut().zip(shots).zip(&ps.weapons) {
        *arm = Some(w.kind);
        shot.every = (w.kind.def().cooldown / rate).max(0.05);
        shot.due = w.cd / rate;
    }
}

/// Pose every astronaut drawn on this machine. After the controller and the replicated poses
/// have moved the roots, before anything reads the rig.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn animate(
    mut commands: Commands,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut fired: MessageReader<WeaponFired>,
    mut bits: Option<ResMut<crate::bits::Bits>>,
    mut q: Query<(
        Entity,
        &mut Milo,
        &Transform,
        Option<&Player>,
        Option<&PlayerState>,
        Option<&crate::techs::MoveTech>,
        Option<&crate::items::ItemProcs>,
        Option<&RemoteAstronaut>,
        Option<&crate::net::NetTransform>,
        Option<&crate::net::PlayerVitals>,
        Option<&Echo>,
        Option<&Puppet>,
    )>,
    mut parts: Query<&mut Transform, (With<MiloPart>, Without<Milo>)>,
    mut skins: Query<&mut Mesh3d, With<MiloPart>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let t = time.elapsed_secs_wrapped();
    let shots: Vec<WeaponFired> = fired.read().copied().collect();
    for (e, mut milo, root, player, sheet, tech, procs, remote, net, vitals, echo, puppet) in &mut q {
        let milo = &mut *milo;
        let (up, look) = (root.rotation * Vec3::Y, root.rotation * Vec3::NEG_Z);
        let right = root.rotation * Vec3::X;

        // ---- what he is doing, from whoever knows
        let mut arms: [Option<WeaponKind>; ARMS] = [None; ARMS];
        let mut d = Drive::default();
        if let Some(pup) = puppet {
            d = pup.drive;
            for (slot, k) in arms.iter_mut().zip(&pup.arms) {
                *slot = Some(*k);
            }
        } else if let (Some(p), Some(ps)) = (player, sheet) {
            d.vel = Vec2::new(p.vel_t.dot(right), p.vel_t.dot(look));
            d.run = PLAYER_RUN_SPEED * ps.move_speed_mult();
            d.vel_r = p.vel_r;
            d.height = p.height;
            d.grounded = p.grounded;
            d.air_jumps = p.air_jumps;
            d.landings = p.landings;
            d.impact = p.impact;
            d.level = ps.level;
            // (a revive's or a blink's longer mercy is not an ouch)
            d.hurt = ps.iframes > HIT_IFRAMES * 0.7 && ps.iframes <= HIT_IFRAMES;
            let hp = ps.hp / ps.stats.max_hp.max(1.0);
            d.fear = smooth(0.45, 0.22, hp);
            d.stance = if ps.dead {
                Stance::Down
            } else if p.sat {
                Stance::Sit
            } else if tech.is_some_and(|t| t.slam.is_some()) {
                Stance::Slam
            } else if tech.is_some_and(|t| t.grind.is_some()) {
                Stance::Grind
            } else if p.slide_timer > 0.0 {
                Stance::Slide
            } else if procs.is_some_and(|p| p.hovering) {
                Stance::Hover
            } else {
                Stance::Foot
            };
            load(ps, &mut arms, &mut milo.anim.shots);
        } else if let (Some(r), Some(nt)) = (remote, net) {
            d.vel = Vec2::new(0.0, r.speed);
            d.vel_r = r.vel_r;
            d.height = r.height;
            d.grounded = r.grounded;
            d.landings = r.landings;
            d.impact = r.impact;
            let down = vitals.is_some_and(|v| v.down);
            if let Some(v) = vitals {
                d.level = v.level;
                d.fear = smooth(0.45, 0.22, v.hp / v.max_hp.max(1.0));
            }
            d.stance = if down {
                Stance::Down
            } else if nt.sat {
                Stance::Sit
            } else if nt.grinding {
                Stance::Grind
            } else if nt.sliding {
                Stance::Slide
            } else {
                Stance::Foot
            };
            arms[0] = Some(r.hero.def().weapon);
            if let Some(echo) = echo {
                load(&echo.sheet, &mut arms, &mut milo.anim.shots);
            }
        }

        // ---- knocked flat, whatever he was at
        if milo.anim.floored > 0.0 {
            milo.anim.floored -= dt;
            d.stance = Stance::Down;
        }

        // ---- who fired. A puppet has no fight: his go off on the weapon's own clock.
        let clockwork = puppet.is_some_and(|p| p.fires) && d.stance != Stance::Down;
        for (i, kind) in arms.iter().enumerate() {
            let Some(kind) = kind else { continue };
            let shot = &mut milo.anim.shots[i];
            if let Some(f) = shots.iter().rev().find(|f| f.owner == e && f.kind == *kind) {
                let aim = root.rotation.inverse() * f.aim;
                shot.aim = Vec3::new(aim.x, 0.0, aim.z).normalize_or(Vec3::NEG_Z);
                shot.age = 0.0;
                shot.count += 1;
                shot.ring = f.ring;
                if let Some(b) = &mut bits {
                    b.of(e, |b| crate::shots::swing(b, root.translation, up, f.aim, *kind, f.reach, f.ring, shot.side()));
                }
            } else if clockwork {
                shot.every = kind.def().cooldown.max(0.25);
                shot.due = (shot.every - shot.age).max(0.0);
                if shot.age >= shot.every {
                    shot.age = 0.0;
                    shot.aim = Vec3::NEG_Z;
                    shot.count += 1;
                    if let Some(b) = &mut bits {
                        crate::shots::swing(b, root.translation, up, look, *kind, 0.0, false, shot.side());
                    }
                }
            }
        }

        milo.anim.step(&d, look, up, dt);
        milo.gait = Gait {
            phase: milo.stride(),
            grounded: d.grounded,
            stance: d.stance,
            vel: right * d.vel.x + look * d.vel.y,
            vel_r: d.vel_r,
            impact: d.impact,
            landings: d.landings,
            air_jumps: d.air_jumps,
        };
        let a = &mut milo.anim;
        if let Some(s) = puppet.and_then(|p| p.still) {
            a.phase = s.phase.unwrap_or(a.phase);
            a.flip = s.flip.unwrap_or(a.flip);
            a.crouch = s.crouch.unwrap_or(a.crouch);
            a.idle = 0.0;
            a.blink = 1.0;
            if let Some((age, count, every)) = s.shot {
                a.shots[0] = Shot { age, aim: Vec3::NEG_Z, count, due: every - age, every, ring: false };
            }
        }

        // ---- hang the right models in the slots
        for i in 0..ARMS {
            if milo.mounted[i] == arms[i] {
                continue;
            }
            milo.mounted[i] = arms[i];
            let slot = milo.parts.arms[i];
            let Some(kind) = arms[i] else {
                // (its paint too: a part that keeps it is drawn for ever, under a number that the
                // renderer has long given to whoever came next. `ghosts`)
                commands.entity(slot.solid).remove::<(Mesh3d, MeshMaterial3d<StandardMaterial>)>();
                commands.entity(slot.glow).remove::<(Mesh3d, MeshMaterial3d<StandardMaterial>)>();
                continue;
            };
            let id = |n: &str| key(n, kind.code());
            let mut model = None;
            let solid = shared(&mut meshes, id("arm"), || {
                let m = armory::model(kind);
                let solid = m.solid.build();
                model = Some(m.glow);
                solid
            });
            let light = shared(&mut meshes, id("arm glow"), || model.take().unwrap_or_else(|| armory::model(kind).glow).build());
            commands.entity(slot.solid).insert((Mesh3d(solid), MeshMaterial3d(paint(&mut materials))));
            commands.entity(slot.glow).insert((Mesh3d(light), MeshMaterial3d(glow(&mut materials))));
        }

        // ---- the pose, then the weapon takes the hands it needs
        let mut p = a.pose(&d, t);
        // (who sits down has put it away)
        let limp = a.down.max(a.slam).max(a.sit);
        let mut hold = arms[0].map(|k| a.hold(k, p, t));
        let (mut twist, mut gaze, mut whirl) = (0.0, 0.0, 0.0);
        if let Some(h) = &mut hold {
            // on his back or side-on he still works, in the same directions
            let k = 1.0 - limp;
            let recline = a.slide.max(a.grind);
            if recline > 1e-3 {
                let un = turn(p.whole).inverse();
                let mid = Vec3::new(0.0, -0.10, 0.0);
                let q = Quat::IDENTITY.slerp(un, recline);
                h.tf.translation = mid + q * (h.tf.translation - mid) + Vec3::new(0.0, 0.02, -0.06) * a.slide;
                h.tf.rotation = q * h.tf.rotation;
                h.right = mid + q * (h.right - mid) + Vec3::new(0.0, 0.02, -0.06) * a.slide;
                h.left = h.left.map(|l| mid + q * (l - mid));
            }
            p.hand[1] = p.hand[1].lerp(h.right, h.grip * k);
            if let Some(l) = h.left {
                p.hand[0] = p.hand[0].lerp(l, h.grip * k);
            }
            twist = h.twist * k;
            gaze = h.gaze * k;
            whirl = h.whirl * k * (1.0 - recline);
        }
        ease(&mut a.twist, twist, 26.0, dt);
        // ---- the glove that is not his waves at somebody. He is as surprised as anybody
        let glove = milo.look.worn.parts.shine(crate::content::journey::Part::OtherGlove).is_some();
        let free = matches!(d.stance, Stance::Foot | Stance::Sit) && d.grounded && a.does.is_none() && hold.as_ref().is_none_or(|h| h.left.is_none()) && milo.wants.is_none();
        if glove && a.waves.0 <= 0.0 && free {
            a.waves = (21.0 + 19.0 * a.seed, 0.0);
        }
        let since = a.waves.1;
        let wave = if glove && since < WAVES && free { smooth(0.0, 0.24, since) * (1.0 - smooth(WAVES - 0.22, WAVES, since)) } else { 0.0 };
        let caught = if glove { smooth(0.95, 1.15, since) * (1.0 - smooth(WAVES + 0.35, WAVES + 0.75, since)) } else { 0.0 };
        if glove {
            // (it is wider than his own, and would be in his hip)
            p.hand[0].x -= 0.045 * (1.0 - a.sit);
        }
        let gaze = (gaze + 1.05 * caught * (1.0 - a.pace.min(1.0) * 0.5)).clamp(-1.25, 1.25);
        ease(&mut a.head.y, gaze, 15.0, dt);
        p.body.y += a.twist * (1.0 - a.slide);
        p.head.y += a.head.y * (1.0 - a.slide * 0.7);

        // ---- the whole figure: leans about his boots, tumbles about his middle
        let (boots, middle) = (Vec3::new(0.0, GROUND, 0.0), Vec3::new(0.0, -0.10, 0.0));
        let standing = (1.0 - a.slide).min(1.0 - a.slam).min(1.0 - a.down);
        let lean = turn(Vec3::new(-a.lean.x, 0.0, a.lean.y) * standing);
        const FLIP: f32 = 0.44;
        let spin = if a.flip < FLIP { -TAU * (1.0 - (1.0 - a.flip / FLIP).powi(2)) } else { 0.0 };
        let shiver = if d.fear > 0.6 { 0.016 * (t * 43.0).sin() } else { 0.0 };
        let flinch = if a.ouch < 0.22 { 0.20 * (1.0 - a.ouch / 0.22) } else { 0.0 };
        let whole = Quat::from_rotation_y(whirl) * turn(p.whole + Vec3::new(flinch * 0.6, 0.0, shiver + flinch * 0.5)) * Quat::from_rotation_x(spin * standing);
        let sy = 1.0 + a.squash.0;
        let sx = 1.0 / sy.max(0.4).sqrt();
        let mut pivot = Transform::from_translation(boots + lean * (middle - boots) - lean * whole * middle + Vec3::Y * p.lift);
        pivot.rotation = lean * whole;
        // squash toward the boots, whichever way up he is
        pivot.scale = Vec3::new(sx, sy, sx);
        pivot.translation = boots + (pivot.translation - boots) * Vec3::new(1.0, sy, 1.0);

        // ---- something he puts out his free hand to
        let wants = milo.wants.take();
        if let Some(w) = wants {
            a.wants.0 = pivot.compute_affine().inverse().transform_point3(root.compute_affine().inverse().transform_point3(w));
        }
        ease(&mut a.wants.1, if wants.is_some() { standing } else { 0.0 }, 15.0, dt);

        let mut set = |e: Entity, tf: Transform| {
            if let Ok(mut x) = parts.get_mut(e) {
                *x = tf;
            }
        };
        let pt = milo.parts;
        set(pt.pivot, pivot);
        let torso_q = turn(p.body);
        // the torso turns about the hips
        let hip = Vec3::new(0.0, -0.40, 0.0);
        let on_torso = |v: Vec3| hip + torso_q * (v - hip) + p.bob;
        set(pt.body, Transform::from_translation(on_torso(Vec3::ZERO)).with_rotation(torso_q));
        let neck = on_torso(NECK) - torso_q * Vec3::Y * p.sink;
        // the head keeps its own counsel: it follows half the body's turn and none of its roll
        let head_q = turn(Vec3::new(p.body.x * 0.35 + p.head.x, p.body.y * 0.35 + p.head.y, p.body.z * 0.35 + p.head.z));
        set(pt.head, Transform::from_translation(neck).with_rotation(head_q));

        for (i, s) in [(0usize, -1.0f32), (1, 1.0)] {
            let shoulder = on_torso(Vec3::new(SHOULDER.x * s, SHOULDER.y, SHOULDER.z));
            let mut hand = p.hand[i] + p.bob * 0.7;
            if i == 0 && a.wants.1 > 1e-3 {
                hand = hand.lerp(shoulder + (a.wants.0 - shoulder).clamp_length_max(0.66), a.wants.1);
            }
            // (it stops when he looks, and stays up there a moment, as if it had nothing to do with it)
            let sway = (since.min(1.15) * 13.6).sin();
            if i == 0 && wave > 1e-3 {
                hand = hand.lerp(Vec3::new(-0.575 + 0.075 * sway, 0.275 + 0.02 * sway.abs(), -0.10) + p.bob * 0.7, wave);
            }
            set(pt.sleeves[i], reach(shoulder, hand));
            let wrist = (shoulder - hand).normalize_or(Vec3::Y);
            // the cuff faces the sleeve and the thumb leads; a hand on a weapon turns with it
            let loose = stand(wrist, wrist.cross(Vec3::Z));
            let q = match (&hold, i) {
                (Some(h), 1) if limp < 0.5 && h.grip > 0.6 => loose.slerp(h.tf.rotation, 0.6),
                // (its back to whoever is behind him, and its fingers up)
                (_, 0) if wave > 1e-3 => loose.slerp(stand(Vec3::new(0.16 - 0.42 * sway, -1.0, 0.0), Vec3::NEG_Z), wave),
                _ => loose,
            };
            set(pt.hands[i], Transform::from_translation(hand).with_rotation(q));
            let hip = Vec3::new(HIP.x * s, HIP.y, HIP.z) + p.bob;
            let foot = p.foot[i];
            set(pt.legs[i], reach(hip, foot + Vec3::Y * 0.03));
            set(pt.boots[i], Transform::from_translation(foot).with_rotation(Quat::from_euler(EulerRot::YXZ, -0.10 * s * (1.0 - a.pace.min(1.0)), p.toe[i], 0.0)));
            // the pack coughs on an air jump and purrs in a hover
            let puff = if a.flip < 0.30 { 0.95 * (1.0 - a.flip / 0.30) } else { 0.32 * a.hover };
            let flame = puff * (0.85 + 0.25 * (t * 71.0 + i as f32 * 2.1).sin());
            let bell = on_torso(Vec3::new(0.135 * s, -0.525, 0.235));
            set(pt.jets[i], Transform::from_translation(bell).with_rotation(torso_q).with_scale(Vec3::new(1.15, flame, 1.15) * f32::from(flame > 0.02)));
        }

        // ---- the weapon in his hand
        if let Some(h) = &hold {
            let mut tf = h.tf;
            tf.translation += p.bob * 0.7;
            tf.scale *= 1.0 - limp;
            set(pt.arms[0].solid, tf);
        }
        // ---- and the ones that follow him about
        let afloat = arms.iter().skip(1).flatten().count();
        let mut n = 0;
        for i in 1..ARMS {
            let slot = pt.arms[i].solid;
            if arms[i].is_none() {
                continue;
            }
            let shot = a.shots[i];
            let th = t * 0.75 + n as f32 / afloat.max(1) as f32 * TAU;
            n += 1;
            let kick = (-shot.age * 7.0).exp();
            let out = Vec3::new(th.sin(), 0.0, th.cos());
            let mut pos = out * (0.92 + 0.10 * a.rush) + Vec3::Y * (0.40 + 0.055 * (t * 1.9 + i as f32 * 1.3).sin());
            pos += shot.aim * 0.42 * kick;
            // it faces out, and snaps round to whatever it is shooting at
            let face = out.lerp(shot.aim, smooth(0.9, 0.1, shot.age)).normalize_or(out);
            let mut rot = Transform::IDENTITY.looking_to(face, Vec3::Y).rotation;
            if matches!(armory::grip(arms[i].unwrap_or(WeaponKind::Wrench)), Grip::Swing | Grip::Raise) {
                rot *= Quat::from_rotation_x(-1.6 * kick) * Quat::from_rotation_z(0.22);
            }
            let size = (0.52 + 0.16 * kick) * (1.0 - a.down.max(a.sit));
            set(slot, Transform::from_translation(pos).with_rotation(rot).with_scale(Vec3::splat(size.max(0.001))));
        }

        // ---- things that lag behind him
        let world = |v: Vec3| root.translation + root.rotation * pivot.transform_point(v);
        let base = on_torso(ANTENNA_AT);
        let straight = torso_q * ANTENNA_LEAN.normalize();
        let tip = trail(&mut a.whip, world(base + straight * ANTENNA), 520.0, 9.0, dt);
        let to_local = |w: Vec3| {
            let v = root.rotation.inverse() * (w - root.translation) - pivot.translation;
            (pivot.rotation.inverse() * v) / pivot.scale
        };
        let dir = (to_local(tip) - base).normalize_or(straight);
        let dir = straight.lerp(dir, 0.85).normalize_or(straight);
        set(pt.antenna, Transform::from_translation(base).with_rotation(Quat::from_rotation_arc(Vec3::Y, dir)));
        if let Some((pin, lie, give)) = suits::loose_of(milo.look.helmet) {
            let pin = Vec3::Y * DOME_UP + pin;
            let tip = trail(&mut a.loose, world(neck + head_q * (pin + lie * 0.30)), 160.0, 9.0, dt);
            let dir = (head_q.inverse() * (to_local(tip) - neck) - pin).normalize_or(lie);
            let swing = Quat::IDENTITY.slerp(Quat::from_rotation_arc(lie, dir), give);
            set(pt.loose, Transform::from_translation(pin).with_rotation(swing));
        }

        // ---- the face
        let face = puppet.and_then(|p| p.face).unwrap_or_else(|| a.face(&d));
        if milo.face != face {
            milo.face = face;
            for i in 0..2 {
                if let Ok(mut m) = skins.get_mut(pt.eyes[i]) {
                    m.0 = shared(&mut meshes, eye_key(face, i, &milo.look), || eye_mesh(face, i, &milo.look));
                }
            }
        }
        let shut = if a.blink < 0.0 && matches!(face, Face::Open | Face::Grit | Face::Fear) { 0.10 } else { 1.0 };
        let (dx, dy) = (
            (-a.head.y * 0.22 + 0.05 * (t * 0.9 + a.seed * 5.0).sin() * f32::from(a.idle > 0.5)).clamp(-0.24, 0.24),
            (-0.10 * a.crouch + 0.10 * a.fall * a.air * -1.0 + 0.22 * a.slide).clamp(-0.2, 0.25),
        );
        for (i, s) in [(0usize, -1.0f32), (1, 1.0)] {
            let c = milo.visor.at(0.36 * s + dx, 0.03 + dy, 0.010);
            let (ex, ey) = (milo.visor.at(0.36 * s + dx + 0.05, 0.03 + dy, 0.010) - c, milo.visor.at(0.36 * s + dx, 0.08 + dy, 0.010) - c);
            let n = ex.cross(ey).normalize_or(Vec3::Z) * -1.0;
            let n = if n.z > 0.0 { -n } else { n };
            let q = Quat::from_rotation_arc(Vec3::NEG_Z, n);
            let k = 1.22 * (milo.visor.h / 0.235).clamp(0.62, 1.0);
            set(pt.eyes[i], Transform::from_translation(Vec3::Y * DOME_UP + c).with_rotation(q).with_scale(Vec3::new(k, k * shut, 1.0)));
        }
    }
}

/// Every machine: light or dark each drawn astronaut's flashlight from its switch — a body
/// this machine moves reads its own intent (the local switch, or a joiner's on the host,
/// from its input packets); a joiner's teammates read the replicated `NetTransform`. The
/// beam's switch is recorded on `FlashlightBeam::on`; the spotlight's intensity is written by
/// `tomes::apply_flashlights` (after this), which folds the switch into the Tome of Nightfall
/// strength so one system owns the number.
#[allow(clippy::type_complexity)]
pub fn sync_flashlights(
    bodies: Query<(Option<&crate::player::InputIntent>, Option<&crate::net::NetTransform>)>,
    mut beams: Query<(&ChildOf, &mut FlashlightBeam)>,
    mut lenses: Query<(&mut FlashlightLens, &mut MeshMaterial3d<StandardMaterial>)>,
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
    for (mut lens, mut mat) in &mut lenses {
        let on = lit(lens.owner);
        if lens.on != on {
            lens.on = on;
            mat.0 = if on { glow(&mut materials) } else { unlit_lamp(&mut materials) };
        }
    }
}

/// Every machine: each astronaut's bobble comes on where the sun does not reach him (the far side,
/// the Dark Moon, an eclipse) and goes out again by day.
pub fn light_bobbles(
    time: Res<Time>,
    run: Res<crate::run::RunState>,
    bodies: Query<&Transform, Without<Bobble>>,
    eye: Query<&Transform, (With<crate::player::PlayerRig>, Without<Bobble>)>,
    mut lamps: Query<(&mut Bobble, &mut Transform, Option<&mut PointLight>)>,
) {
    let sun = crate::daynight::Sun::of(&run);
    let ease = 1.0 - (-time.delta_secs() * 4.0).exp();
    for (mut b, mut tf, light) in &mut lamps {
        let Ok(body) = bodies.get(b.owner) else { continue };
        let up = body.translation.normalize_or(Vec3::Y);
        let want = 1.0 - sun.daylight(up);
        if want < 0.002 && b.lit < 0.002 {
            continue;
        }
        b.lit += (want - b.lit) * ease;
        match light {
            Some(mut l) => {
                l.intensity = crate::sets::lumens(BOBBLE_LUX, BOBBLE_FAR) * b.lit;
                if let Some(to) = eye.iter().next().and_then(|eye| (eye.translation - body.translation).reject_from(up).try_normalize()) {
                    // (and a little to the left of the camera, or he would be as flat as a coin)
                    let at = up * 2.45 + to * 1.05 - to.cross(up) * 0.75;
                    tf.translation = body.rotation.inverse() * at;
                }
            }
            None => tf.scale = Vec3::splat(b.lit),
        }
    }
}

/// Headless self-check: the cycle's boots never go through the floor, land where they left
/// and pass each other; every face has two eyes; every grip keeps the weapon within reach.
pub fn self_check() -> Result<(), String> {
    for pace in [0.3f32, 0.7, 1.0, 1.8] {
        let mut a = Anim { awake: true, pace, rush: smooth(1.1, 1.9, pace), ..Default::default() };
        let d = Drive { vel: Vec2::new(0.0, PLAYER_RUN_SPEED * pace), ..Default::default() };
        let (mut crossed, mut last) = (0, 0.0f32);
        for i in 0..200 {
            a.phase = i as f32 / 200.0;
            let p = a.pose(&d, 1.0);
            if p.foot.iter().any(|f| f.y < GROUND + SOLE - 1e-3) {
                return Err(format!("a boot goes through the floor at pace {pace}"));
            }
            let gap = p.foot[0].z - p.foot[1].z;
            crossed += i32::from(gap * last < 0.0);
            last = if gap.abs() > 1e-4 { gap } else { last };
        }
        if crossed < 1 {
            return Err(format!("the boots never pass each other at pace {pace}"));
        }
    }
    let look = crate::content::characters::SuitKind::Buzz.look();
    for f in Face::ALL {
        for side in 0..2 {
            if eye_mesh(f, side, &look).count_vertices() < 12 {
                return Err(format!("the {f:?} face is missing an eye"));
            }
        }
    }
    for kind in WeaponKind::BASE {
        for (age, yaw) in [(0.0f32, 0.0f32), (0.05, 2.6), (0.2, -1.4), (3.0, 0.0)] {
            let mut a = Anim::default();
            a.shots[0] = Shot { age, aim: Vec3::new(yaw.sin(), 0.0, -yaw.cos()), count: 1, due: 0.4, every: 0.8, ring: false };
            let h = a.hold(kind, Pose::REST, 0.7);
            if !h.tf.rotation.is_normalized() || !h.right.is_finite() || h.right.length() > 0.95 {
                return Err(format!("{kind:?} is held {:?} from his middle", h.right));
            }
        }
    }
    Ok(())
}
