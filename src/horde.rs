//! The horde's faces: who the enemies are, how they carry themselves, and what a machine that
//! does not simulate them still knows to draw.
//!
//! The Static is what is left of every signal nobody answered. What stands in Milo's way is the
//! junk that used to send them: an alarm clock, a boombox, a satellite dish, a rover. Each one
//! called out to somebody, got no answer, and grew legs.
//!
//! | piece | where |
//! |---|---|
//! | who they are: one mesh each, painted, and tagged limb by limb | `horde/cast.rs`, `horde/bosses.rs` |
//! | how a kind carries itself (stride, lean, temper) | `Manner`, a row each in the same files |
//! | what one body is doing right now | [`Act`], packed into its `MeshTag` by [`act`] |
//! | the pose, and everything drawn on a face | `horde.wgsl` |
//! | contact sheets for `--gallery` | `horde/sheets.rs` |
//! | a crowd on demand, and its bench | `horde/crowd.rs` |
//! | a coarser mesh for the ones far away | [`Body::coarse_mesh`], put on by `detail` |
//!
//! **One material, one draw a kind.** Paint is in the vertex colours and the individual is in
//! the tag, so every body on the planet wears the same [`HordeMat`] and the GPU batches them
//! however many there are. A hit flash, an elite's light and a wind-up are bits in the tag,
//! never another material. The vertex stage that swings the limbs also runs in the depth/normal
//! prepass and the shadow maps, so the ink and the shadow are cut from the same pose.
//!
//! **Presentation only.** Nothing here is read by the simulation, and nothing here is on the
//! wire: a joiner works out from positions, shots and the bestiary's states what the host's
//! copy knows from its timers ([`act`], [`overhear`]).
//!
//! **The dead.** Any body can be knocked dead: give an entity the kind's mesh
//! (`EnemyAssets::meshes[&kind]`, `boss_meshes`, `bead_meshes`; `coarse_meshes[&kind]` is a third
//! of the triangles, for a whole ring of them), its material
//! (`EnemyAssets::mats[&kind]`) and [`dead_tag`]`(seed)`, or [`killed`]`(tag)` to keep the very
//! individual that was hit (its size, its hue). Eyes cross, the jaw hangs, limbs flail; whoever
//! owns the entity does the tumbling. Bodies baked into one big mesh keep the kinds' vertex
//! attributes (UV and `ATTRIBUTE_LIMB` included) and wear [`baked_tag`]: no posing, dead faces.
//! The meshes stay readable on the CPU, and their vertex colours alone are a whole paint job, so
//! a far copy in a plain white `StandardMaterial` looks right too.

use crate::content::enemies::{Affix, BossKind, EnemyKind};
use crate::enemies::Enemy;
use crate::meshkit::{MeshData, ATTRIBUTE_LIMB};
use bevy::asset::uuid_handle;
use bevy::mesh::VertexAttributeValues::{Float32x2, Float32x3, Float32x4};
use bevy::mesh::{MeshTag, MeshVertexBufferLayoutRef};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, CompareFunction, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::render::storage::ShaderStorageBuffer;
use bevy::shader::ShaderRef;
use std::collections::HashMap;

mod acting;
pub(crate) mod bosses;
mod cast;
mod neighbours;
mod crowd;
pub(crate) mod figures;
mod marks;
pub mod sheets;
mod sight;
pub(crate) mod toys;

pub use acting::{act, come_round, overhear, Acting};
pub use marks::{cold_material, marks, struck_material};

const HORDE_SHADER: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0006");

pub struct HordePlugin;

impl Plugin for HordePlugin {
    fn build(&self, app: &mut App) {
        crate::toon::our_shader(app, &HORDE_SHADER, "horde.wgsl", include_str!("horde.wgsl"));
        app.add_plugins((MaterialPlugin::<HordeMat>::default(), crowd::CrowdPlugin, sight::plugin));
        app.add_systems(PostUpdate, detail.run_if(resource_exists::<crate::enemies::EnemyAssets>));
    }
}

/// What the whole horde wears, every kind of it (see the module header).
pub type HordeMat = ExtendedMaterial<StandardMaterial, HordeSkin>;

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(Draws)]
pub struct HordeSkin {
    #[uniform(100)]
    look: Look,
    /// Where he stands, which nobody in the crowd may hide (`sight`).
    #[storage(101, read_only, visibility(vertex, fragment))]
    him: Handle<ShaderStorageBuffer>,
}

/// Bodies, or the light round one: the one thing about a horde material that is a pipeline of
/// its own.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Draws {
    light: bool,
}

impl From<&HordeSkin> for Draws {
    fn from(skin: &HordeSkin) -> Self {
        Self { light: skin.look.mode.y > 0.5 }
    }
}

/// The shader's table. Written when a setting changes, never per frame.
#[derive(ShaderType, Clone, Debug)]
struct Look {
    /// The palette's danger colour.
    danger: Vec4,
    /// The hit flash, and w = 1 while flashes are to be reduced.
    flash: Vec4,
    /// x = 1 draws a black cut-out, y = 1 an elite's `EdgeLight`.
    mode: Vec4,
    /// That light for nobody, a plain elite, then `Affix::ALL`: its colour and how heavily it
    /// hangs on the air; what it is where it leaves the body (`light_of`).
    aura: [Vec4; 10],
    heart: [Vec4; 10],
    kinds: [Row; ROWS],
}

#[derive(ShaderType, Clone, Copy, Debug, Default)]
struct Row {
    gait: Vec4,
    body: Vec4,
    limb: Vec4,
    eye: Vec4,
    white: Vec4,
    skin: Vec4,
}

/// Rows in that table: `BOSSES` for the crowd, as many again for everybody there is only one of. From
/// `RIGS` on they are put together out of pieces every frame (`bosses::rig`), all but the last.
const ROWS: usize = 64;
const BOSSES: usize = 32;
const RIGS: usize = 36;

/// ...and what a fight brings with it (a jury, a gavel: `figures::props`), under the last of those.
const PROPS: usize = 62;

/// What a vertex says of itself in one float: its limb (5 bits), whose it is, and the way out of
/// the body (14, `outward`). That and half a row is all the whole numbers a float has, so whoever
/// is in the lower half of the table is written below nought, one down, for nought has no sign.
/// `horde.wgsl` reads it back (`spelled`).
fn code(limb: u32, row: usize, out: u32) -> f32 {
    let v = (limb + 32 * (row % BOSSES) as u32 + 1024 * out) as f32;
    if row < BOSSES { v } else { -1.0 - v }
}

impl MaterialExtension for HordeSkin {
    fn vertex_shader() -> ShaderRef {
        shader()
    }
    fn fragment_shader() -> ShaderRef {
        shader()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        shader()
    }
    fn prepass_fragment_shader() -> ShaderRef {
        shader()
    }
    /// The same vertex buffer for the main pass, the prepass and the shadow maps: Bevy's own
    /// layouts leave the limbs out of all three, and the normal out of the shadows.
    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(5),
            ATTRIBUTE_LIMB.at_shader_location(8),
        ])?];
        if key.bind_group_data.light {
            // Every pixel is lit once, by the innermost shell that reaches it: the shells say how
            // near they are themselves, and only something nearer still may draw (`edge_mesh`).
            descriptor.vertex.shader_defs.push("EDGE_LIGHT".into());
            if let Some(f) = &mut descriptor.fragment {
                f.shader_defs.push("EDGE_LIGHT".into());
            }
            if let Some(d) = &mut descriptor.depth_stencil {
                d.depth_write_enabled = true;
                d.depth_compare = CompareFunction::Greater;
            }
        }
        Ok(())
    }
}

fn shader() -> ShaderRef {
    HORDE_SHADER.into()
}

/// The gait phase runs this many radians a metre (`enemies::animate_crowd`): the shader takes a
/// whole number of strides out of each turn, so feet land where the ground is.
pub const STRIDE_RATE: f32 = 2.3;

// ─── how a kind carries itself ──────────────────────────────────────────────

/// The hop `enemies::animate_crowd` puts into a body's POSITION. Shots and bites are measured
/// from there, so it stays; the shader takes it back out of the picture and gives the body the
/// bounce its own legs earn.
#[derive(Clone, Copy, PartialEq)]
enum Hop {
    /// It hovers: no ground under its feet at all.
    Air = 0,
    Crowd = 1,
    Bound = 2,
    Stomp = 3,
    /// Something else places it (`bestiary::bestiary_pose`).
    Still = 4,
}

/// How a kind carries itself: one readable row of the shader's table.
#[derive(Clone, Copy)]
struct Manner {
    /// Strides in every 2.73 m walked, at size 1 (bigger bodies take fewer).
    steps: f32,
    /// Share of a stride a foot is on the ground: under a half, it runs.
    duty: f32,
    /// How high a foot is lifted, and how high the body bounces.
    lift: f32,
    bounce: f32,
    /// Lean into a run, side-to-side waddle, squash on every footfall.
    lean: f32,
    waddle: f32,
    squash: f32,
    hop: Hop,
    arms: f32,
    /// Negative opens a lower jaw, positive lifts a lid.
    jaw: f32,
    /// How much later a leg steps the further back it is (many-legged things ripple).
    ripple: f32,
    /// Rotors, radians a second.
    spin: f32,
    /// Lid at rest (0 wide awake), its slant (+ angry, - worried), pupil size, glow.
    lid: f32,
    temper: f32,
    pupil: f32,
    glow: f32,
    /// The eye's own colour, the lid's, and how loosely its antennae whip.
    eye: Color,
    skin: Color,
    loose: f32,
    /// How much one of them differs from the next in girth, height and hue. Nobody has two of a
    /// boss.
    vary: f32,
}

impl Default for Manner {
    fn default() -> Self {
        Self {
            steps: 4.0,
            duty: 0.62,
            lift: 0.10,
            bounce: 0.03,
            lean: 0.24,
            waddle: 0.14,
            squash: 0.10,
            hop: Hop::Crowd,
            arms: 0.35,
            jaw: -0.7,
            ripple: 0.0,
            spin: 6.0,
            lid: 0.12,
            temper: 0.0,
            pupil: 0.42,
            glow: 0.85,
            eye: Color::srgb(1.0, 0.96, 0.84),
            skin: Color::srgb(0.5, 0.5, 0.5),
            loose: 1.0,
            vary: 1.0,
        }
    }
}

impl From<Manner> for Row {
    fn from(m: Manner) -> Row {
        Row {
            gait: Vec4::new(m.steps, m.duty, m.lift, m.bounce),
            body: Vec4::new(m.lean, m.waddle, m.squash, m.hop as i32 as f32),
            limb: Vec4::new(m.arms, m.jaw, m.ripple, m.spin),
            eye: Vec4::new(m.lid, m.temper, m.pupil, m.glow),
            white: lit(m.eye, m.loose),
            skin: lit(m.skin, m.vary),
        }
    }
}

/// A body the shader has a row for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    Crowd(EnemyKind),
    Boss(BossKind),
    /// A bead of the Craterpillar: there are `BEADS` different ones.
    Bead(usize),
}

/// How many different helmets the Craterpillar is strung from: every one of its segments.
pub const BEADS: usize = crate::bosses::WORM_SEGMENTS;

impl Body {
    /// The same body cut half as fine, for when it is a few dozen pixels tall (`detail`).
    pub fn coarse_mesh(self) -> Mesh {
        cast::coarsely(|| self.mesh())
    }

    /// Whose row of the shader's table it reads. (A new kind has one already; a new boss takes the
    /// next.)
    fn row(self) -> usize {
        match self {
            Body::Crowd(k) => k.index(),
            Body::Boss(BossKind::CraterpillarJr) => BOSSES,
            Body::Boss(BossKind::RoverGoneWrong) => BOSSES + 1,
            Body::Boss(BossKind::Craterpillar) => BOSSES + 2,
            Body::Boss(BossKind::Anubot) => BOSSES + 3,
            Body::Boss(BossKind::HollowCosmonaut) => BOSSES + 4,
            Body::Boss(BossKind::WelcomeCommittee) => BOSSES + 5,
            Body::Boss(BossKind::Prospector9) => BOSSES + 6,
            Body::Boss(BossKind::PartyLine) => BOSSES + 7,
            Body::Boss(BossKind::Ballerina) => BOSSES + 8,
            Body::Boss(BossKind::TheJack) => BOSSES + 9,
            Body::Boss(BossKind::BalloonDog) => BOSSES + 10,
            Body::Boss(BossKind::TheHand) => BOSSES + 11,
            Body::Bead(_) => ROWS - 1,
        }
    }

    pub const BOSSES: [BossKind; BossKind::ALL.len()] = BossKind::ALL;

    /// How far under its middle the ground is, at size 1: everybody stands 0.6 over it
    /// (`enemies::animate_crowd`) but the two that `bestiary::bestiary_pose` places.
    fn stands(self) -> f32 {
        match self {
            Body::Crowd(EnemyKind::Rollo) => 0.52,
            Body::Crowd(EnemyKind::Mimic) => 0.50,
            _ => 0.60,
        }
    }

    /// Every one of them, for the gallery and the self-check.
    pub fn all() -> Vec<Body> {
        let crowd = EnemyKind::ALL.into_iter().map(Body::Crowd);
        crowd.chain(Self::BOSSES.map(Body::Boss)).chain((0..BEADS).map(Body::Bead)).collect()
    }

    fn clay(self) -> MeshData {
        match self {
            Body::Crowd(k) => cast::model(k),
            Body::Boss(b) => bosses::model(b),
            Body::Bead(i) => bosses::bead(i),
        }
    }

    /// Its mesh, as `HordeMat` reads it: every vertex also says whose it is.
    pub fn mesh(self) -> Mesh {
        coded(self.clay(), self.row())
    }
}

/// A finished model (or a piece of one) as `HordeMat` reads it, for whoever has this row.
fn coded(mut clay: MeshData, row: usize) -> Mesh {
    // (the kit leaves limbs out of a mesh nobody tagged one on; the shader wants them on all)
    clay.set_limb(crate::meshkit::LimbTag::Spin, Vec3::ZERO);
    clay.weld();
    let mut mesh = clay.build();
    let out = outward(&mesh);
    if let Some(Float32x4(l)) = mesh.attribute_mut(ATTRIBUTE_LIMB) {
        for (v, out) in l.iter_mut().zip(out) {
            v[3] = code(v[3] as u32, row, out);
        }
    }
    mesh
}

/// How many times an elite's body is drawn round itself to make its light (`Body::edge_mesh`):
/// once as itself, to keep the light off it; nine times bigger and bigger, hot to nothing, so
/// fine a stair that nobody sees the steps; and twice more, for the picture to come apart into
/// when the signal is bad. (`horde.wgsl` counts them too.)
const SHELLS: usize = 12;

impl Body {
    /// What an [`EdgeLight`] is cut from: the body inside itself inside itself, innermost first,
    /// and in each vertex colour's alpha which of the `SHELLS` it belongs to. The ones that touch
    /// the body are cut fine; nobody sees the corners of a glow.
    pub fn edge_mesh(self) -> Mesh {
        let (fine, coarse) = (self.mesh(), self.coarse_mesh());
        // (the Mimic is the world's own chest, rivets and all)
        let close = if fine.count_vertices() > 2500 { &coarse } else { &fine };
        let mut all = close.clone();
        let mut of: Vec<f32> = vec![0.0; close.count_vertices()];
        for shell in 1..SHELLS {
            let more = if shell <= 2 { close } else { &coarse };
            all.merge(more).expect("one body, one vertex layout");
            of.extend(std::iter::repeat_n(shell as f32, more.count_vertices()));
        }
        if let Some(Float32x4(c)) = all.attribute_mut(Mesh::ATTRIBUTE_COLOR) {
            for (c, shell) in c.iter_mut().zip(of) {
                c[3] = shell;
            }
        }
        all
    }
}

/// A body this many pixels tall (a metre and a bit of it, on screen) or less is drawn from its
/// coarse mesh, and gets its fine one back a little above that.
const COARSE_PX: f32 = 40.0;
/// Nor is a fine one wasted on a body this far outside the picture (metres, on top of its own
/// reach): it is in the shadow maps still, and that is all it is in. The first is how far out it
/// is let go, the second how near it is by the time it has it back.
const OFF_STAGE: (f32, f32) = (3.0, 1.2);

/// Which of its two meshes each body on the ground wears. Triangles smaller than a pixel are the
/// dearest there are, and most of a crowd is far away or behind you; how far is told in pixels,
/// so a bigger screen shows more. Elites and bosses are always worth the fine one.
fn detail(
    assets: Res<crate::enemies::EnemyAssets>,
    eye: Query<(&Camera, &GlobalTransform), With<crate::player::PlayerRig>>,
    mut q: Query<(&Enemy, &Transform, &mut Mesh3d), (With<Acting>, Without<crate::enemies::Boss>, Without<crate::bosses::Part>)>,
) {
    let Ok((cam, eye)) = eye.single() else { return };
    let Some(size) = cam.physical_viewport_size() else { return };
    let lens = cam.clip_from_view();
    let picture = lens * eye.to_matrix().inverse();
    // pixels a metre covers a metre away
    let metre = lens.y_axis.y * 0.5 * size.y as f32;
    let eye = eye.translation();
    for (e, tf, mut mesh) in &mut q {
        let (Some(fine), Some(coarse)) = (assets.meshes.get(&e.kind), assets.coarse_meshes.get(&e.kind)) else { continue };
        let far = mesh.0 == *coarse;
        let at = picture * tf.translation.extend(1.0);
        let reach = 1.2 * tf.scale.x + if far { OFF_STAGE.1 } else { OFF_STAGE.0 };
        let seen = at.w > -reach && at.x.abs() < at.w + reach * lens.x_axis.x && at.y.abs() < at.w + reach * lens.y_axis.y;
        let tall = 1.2 * tf.scale.x * metre / tf.translation.distance(eye).max(0.1);
        let small = tall < if far { COARSE_PX * 1.15 } else { COARSE_PX };
        let want = if !e.elite && (small || !seen) { coarse } else { fine };
        if mesh.0 != *want {
            mesh.0 = want.clone();
        }
    }
}

/// Which way is away from the body at each vertex, in 14 bits: one answer for all the vertices
/// that meet at a corner, whose own normals point apart (`EdgeLight` swells the mesh by it).
fn outward(mesh: &Mesh) -> Vec<u32> {
    let (Some(Float32x3(pos)), Some(Float32x3(nrm)), Some(Float32x4(limb)), Some(tris)) =
        (mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.attribute(Mesh::ATTRIBUTE_NORMAL), mesh.attribute(ATTRIBUTE_LIMB), mesh.indices())
    else {
        return Vec::new();
    };
    let (at, up) = (|i: usize| Vec3::from(pos[i]), |i: usize| Vec3::from(nrm[i]));
    let place = |i: usize| pos[i].map(|x| (x * 1.0e3).round() as i32);
    let whose = |i: usize| limb[i].map(|x| (x * 1.0e3).round() as i32);
    let cell = |p: Vec3| (p / HAIR).floor().as_ivec3();
    let mut met: HashMap<_, Vec<usize>> = HashMap::new();
    let mut near: HashMap<IVec3, Vec<usize>> = HashMap::new();
    for i in 0..pos.len() {
        met.entry((place(i), whose(i))).or_default().push(i);
        near.entry(cell(at(i))).or_default().push(i);
    }
    // where cloth ends: an edge whose faces all lie to the same side of it, and the way past it
    let tris: Vec<usize> = tris.iter().collect();
    let mut edges: HashMap<_, Vec<Vec3>> = HashMap::new();
    for t in tris.chunks_exact(3) {
        for k in 0..3 {
            let (i, j, l) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let into = (at(l) - at(i)).reject_from(at(j) - at(i)).normalize_or_zero();
            edges.entry((place(i).min(place(j)), place(i).max(place(j)))).or_default().push(into);
        }
    }
    let mut hem: HashMap<_, Vec3> = HashMap::new();
    for ((a, b), into) in &edges {
        if into.iter().all(|v| v.dot(into[0]) > 0.3) {
            *hem.entry(*a).or_default() -= into[0];
            *hem.entry(*b).or_default() -= into[0];
        }
    }
    let away = |i: usize| {
        let (p, me) = (at(i), up(i));
        let here = &met[&(place(i), whose(i))];
        let behind = |&j: &usize| up(j).dot(me) < -0.9 && at(j).distance(p) < HAIR && whose(j) == whose(i);
        let cloth = here.iter().all(|&j| up(j).dot(me).abs() > 0.7)
            && (0..27).any(|c| near.get(&(cell(p) + IVec3::new(c % 3 - 1, c / 3 % 3 - 1, c / 9 - 1))).is_some_and(|v| v.iter().any(behind)));
        // the two sides of a cloth are a hair apart and would swell through one another: each goes
        // its own way, and where it ends both go on past the end (leaning to their own side, for
        // a hem that turns a corner is in nobody's plane)
        match hem.get(&place(i)) {
            Some(past) if cloth => (past.reject_from_normalized(me).normalize_or_zero() + me * 0.5).normalize(),
            _ => here.iter().map(|&j| up(j)).filter(|n| !cloth || n.dot(me) > 0.0).sum::<Vec3>().normalize_or(me),
        }
    };
    (0..pos.len())
        .map(|i| {
            let n = away(i);
            // octahedral, 7 bits an axis
            let n = n / (n.x.abs() + n.y.abs() + n.z.abs());
            let fold = |a: f32, b: f32| (1.0 - b.abs()) * if a >= 0.0 { 1.0 } else { -1.0 };
            let (x, y) = if n.z >= 0.0 { (n.x, n.y) } else { (fold(n.x, n.y), fold(n.y, n.x)) };
            let q = |v: f32| ((v * 0.5 + 0.5).clamp(0.0, 1.0) * 127.0).round() as u32;
            q(x) | q(y) << 7
        })
        .collect()
}

/// Two sides of the same cloth are no further apart than this.
const HAIR: f32 = 0.02;

/// What `horde.wgsl` draws on a patch of a body, four units of `uv.x` apiece (`uv.y` carries a
/// parameter the same way, and -1..1 inside each is the patch's own face).
#[derive(Clone, Copy, PartialEq)]
enum Part {
    /// Plain paint. The parameter is 1 for thin things (cloth, wings): no elite's light on them.
    Paint = 0,
    /// White, pupil, lid. The parameter says which side the nose is on: 0 to its left, 2 to its
    /// right, 1 for a lone eye.
    Eye = 1,
    /// A camera's eye: an iris that closes on you and burns as it fires.
    Lens = 2,
    /// The Sprinter's dial.
    Clock = 3,
    /// Television snow.
    Snow = 4,
    /// Nothing at all behind it.
    Hole = 5,
    /// The saucer's dome, and whoever is in it.
    Glass = 6,
    /// Running lights (0) or a level meter (1).
    Lamps = 7,
    /// Paint that heats up to the danger colour with a wind-up.
    Hot = 8,
    /// Burns all the time (0), or blinks (1).
    Bulb = 9,
    /// A paper cone with a dust cap: an eye.
    Speaker = 10,
    /// A lit edge.
    Edge = 11,
    /// A helmet's visor: the parameter says what is behind it.
    Visor = 12,
    // (the new neighbours' own, `neighbours.rs`, one picture to a parameter)
    /// A nesting doll: 0 its face, whose smile is the wider the smaller it is; 1 a row of flowers.
    Nest = 14,
    /// An answering machine: 0 the tape in its window, 1 how many messages, 2 the one light.
    Machine = 15,
    /// Down a vacuum cleaner.
    Maw = 16,
    /// A garden gnome: 0 and 2 his eyes, 1 his smile.
    Gnome = 17,
    /// A librarian: 0 and 2 her spectacles, 1 her lips.
    Specs = 18,
    /// A piñata: 0 paper fringe, 1 what somebody drew on its muzzle.
    Fringe = 19,
    /// Polished paint.
    Shine = 13,
    // (what only a body in pieces has: `horde/figures.rs`. Everybody else goes on from 14)
    /// A small television. What is on it is its piece's `own` (`figures::picture`).
    Tele = 20,
    /// A pane of a telephone box, and all that is behind it: lit by `own`.
    Booth = 21,
    /// A china eye, 0 her right one and 2 her left, as far open as `own`.
    Doll = 22,
    /// Printed on cloth: 0 a face, then W E L C O M.
    Print = 23,
    /// The links of a track, going round with the gait (the parameter: how many a turn of it).
    Tread = 24,
    /// A lamp as bright as `own` (1: in the danger colour).
    Own = 25,
}

impl Part {
    fn uv(self, param: usize, q: Vec2) -> Vec2 {
        q + 4.0 * Vec2::new(self as i32 as f32, param as f32)
    }
}

// ─── the tag ────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Fate {
    #[default]
    Alive = 0,
    Stunned = 1,
    Dead = 2,
    Baked = 3,
}

/// What one body is doing, as the shader reads it: 32 bits in its `MeshTag`.
///
/// `phase 7 | go 3 | turn 4 | hit 2 | bite or heat 5+1 | fate 2 | seed 3 | elite 1 | aura (or
/// more seed) 4`, from the low end.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Act {
    /// Turns of the gait, 0..1.
    pub phase: f32,
    /// The simulation's speed fraction, 0..1.4 (`enemies::animate_crowd`).
    pub go: f32,
    /// How far round its quarry still is, -1 (right) .. 1 (left): eyes lead, the body follows.
    pub turn: f32,
    /// 3, 2: white; 1: only the flinch.
    pub hit: u32,
    /// Rearing back (to 0.38), the snap, the follow-through (to 1). Shares its bits with `heat`,
    /// which wins.
    pub bite: f32,
    /// How far along a wind-up is.
    pub heat: f32,
    pub fate: Fate,
    /// 0 nobody, 1 a plain elite, 2.. `Affix::ALL`.
    pub aura: u32,
    /// Which individual this is, 0..127 (an elite keeps the low 3 bits).
    pub seed: u32,
    /// How far a judge is leaning over his bench: 0 he stands up straight, 1 he is bent right over
    /// you. There is one Judge Anubot, so in his tag this is where another's seed is.
    pub bow: f32,
    /// What somebody has to say for himself, 0..127, in the same place: the number on an answering
    /// machine, how full a bag is, how a gnome is standing. `horde.wgsl` knows whose is what
    /// (`decode`); none of them is ever an elite, whose light needs those bits.
    pub word: Option<u32>,
}

impl Act {
    /// Its bite or its wind-up, whichever it is (1), as the tag counts it.
    fn doing(self) -> (u32, f32) {
        let (wind, amount) = if self.heat > 0.02 { (1, self.heat) } else { (0, self.bite) };
        (wind, amount.clamp(0.0, 1.0) * 31.0)
    }

    /// The scale of a body this big. A tag has few bits, and on something the size of a house every
    /// step of them shows: one step of the Judge's turn is ten centimetres at his shoulders. So
    /// what the tag rounds off goes along in the scale, a thousandth of it at most: across for the
    /// turn (which is really `turn`), along for the bite or the wind-up, or for the bow of somebody
    /// who is doing neither. An even scale says nothing, so whoever else places a body need not know.
    pub fn scale(self, size: f32, turn: f32) -> Vec3 {
        let (doing, bow) = (self.doing().1, self.bow * 127.0);
        let along = if doing.round() > 0.0 { doing - doing.round() } else { bow - bow.round() };
        let rest = |x: f32| 1.0 + REST * x.clamp(-1.0, 1.0);
        Vec3::new(rest((turn - self.turn) * 7.0), 1.0, rest(along)) * size
    }

    pub fn tag(self) -> MeshTag {
        let (wind, amount) = self.doing();
        let own = if self.bow > 0.0 { (self.bow.min(1.0) * 127.0).round() as u32 } else { self.word.unwrap_or(self.seed) };
        let (elite, high) = if self.aura > 0 { (1, self.aura.min(9)) } else { (0, (own >> 3) & 15) };
        MeshTag(
            ((self.phase.rem_euclid(1.0) * 128.0) as u32 & 127)
                | (((self.go * 5.0).round().clamp(0.0, 7.0) as u32) << 7)
                | (((self.turn.clamp(-1.0, 1.0) * 7.0).round() as i32 as u32 & 15) << 10)
                | (self.hit.min(3) << 14)
                | ((amount.round() as u32) << 16)
                | (wind << 21)
                | ((self.fate as u32) << 22)
                | ((own & 7) << 24)
                | (elite << 27)
                | (high << 28),
        )
    }
}

/// How much of its scale a body gives away for the rest of its tag (`Act::scale`; `horde.wgsl` has
/// the same number).
const REST: f32 = 0.001;

/// The tag of a dead body: crosses for eyes, a slack jaw, limbs flailing. `seed` picks which
/// individual it was and how it flails.
pub fn dead_tag(seed: u32) -> MeshTag {
    Act { fate: Fate::Dead, seed: seed & 127, phase: (seed >> 7 & 127) as f32 / 128.0, ..default() }.tag()
}

/// The same individual as `tag`, dead: its size and hue are kept, its elite light goes out.
pub fn killed(tag: MeshTag) -> MeshTag {
    const KEEP: u32 = 127 | 0xFF << 24;
    MeshTag(tag.0 & KEEP | (Fate::Dead as u32) << 22)
}

/// A garden gnome the sun has found, standing the way he stood (`neighbours::gnome::Stone`).
pub fn statue(pose: u8) -> MeshTag {
    Act { word: Some((pose as u32 & 7) | 15 << 3), ..default() }.tag()
}

/// For a mesh many bodies were baked into: the shader leaves it exactly where it is, and draws
/// their faces dead.
pub fn baked_tag() -> MeshTag {
    Act { fate: Fate::Baked, ..default() }.tag()
}

/// Everything an entity needs to be drawn as one of the living horde.
pub fn body(mesh: Handle<Mesh>, mat: Handle<HordeMat>) -> impl Bundle {
    (Mesh3d(mesh), MeshMaterial3d(mat), Acting::default())
}

// ─── the material ───────────────────────────────────────────────────────────

/// What the viewer's settings ask of the horde's paint.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Taste {
    pub palette: crate::content::palettes::Palette,
    /// Flash reduction or photosensitivity: calmer snow, no tearing, a flash that holds still.
    pub calm: bool,
    /// Flash reduction greys the flash itself (`HIT_FLASH_GREY_REDUCED`).
    pub grey: bool,
}

impl Taste {
    pub fn of(save: &crate::save::MetaSave) -> Self {
        let a = &save.accessibility;
        Self { palette: a.palette, calm: a.flash_reduction || a.photosensitive, grey: a.flash_reduction }
    }

    /// Repaint a horde material for these settings.
    pub fn paint(self, m: &mut HordeMat) {
        let g = if self.grey { crate::config::HIT_FLASH_GREY_REDUCED } else { 1.0 };
        m.extension.look.danger = lit(self.palette.danger(), 1.0);
        m.extension.look.flash = lit(Color::srgb(g, g, g), if self.calm { 1.0 } else { 0.0 });
    }
}

/// The horde's material in the default palette. White: all the paint is on the meshes.
pub fn material() -> HordeMat {
    let (mut aura, mut heart) = ([Vec4::ZERO; 10], [Vec4::ZERO; 10]);
    // (an elite without an affix is only gold)
    let lights = std::iter::once(None).chain(Affix::ALL.map(Some)).map(light_of);
    for (i, (rim, core)) in lights.enumerate() {
        (aura[i + 1], heart[i + 1]) = (rim, core);
    }
    let mut kinds = [Row::default(); ROWS];
    for b in Body::all() {
        kinds[b.row()] = match b {
            Body::Crowd(k) => cast::manner(k),
            Body::Boss(k) => bosses::manner(k),
            Body::Bead(_) => bosses::bead_manner(),
        }
        .into();
    }
    kinds[PROPS] = figures::prop_manner().into();
    let look = Look { danger: Vec4::ONE, flash: Vec4::ONE, mode: Vec4::ZERO, aura, heart, kinds };
    let mut m = HordeMat {
        base: StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.62, reflectance: 0.35, ..default() },
        extension: HordeSkin { look, him: sight::HIM },
    };
    Taste::default().paint(&mut m);
    m
}

/// The light an affix wears (`None`: an elite with nothing wrong with it): the canon colour (§9)
/// and how heavily it hangs on the air, then what it burns at where it leaves the body.
fn light_of(affix: Option<Affix>) -> (Vec4, Vec4) {
    let c = affix.map_or(Color::srgb(1.0, 0.74, 0.18), |a| a.def().aura);
    let hot = |k: f32| lit(crate::meshkit::mix(c, Color::srgb(1.0, 0.98, 0.94), k), 0.0);
    match affix {
        // brown is not a light until it is an ember: no white in it anywhere, and smoke round it
        Some(Affix::Leaden) => (lit(Color::srgb(0.46, 0.22, 0.08), 1.5), lit(Color::srgb(1.0, 0.62, 0.22), 0.0)),
        // the one light that is a darkness, with gold running in it
        Some(Affix::CursedTouched) => (lit(c, 1.0), lit(Color::srgb(0.03, 0.02, 0.05), 1.0)),
        Some(Affix::Nightborne) => (lit(c, 1.3), hot(0.55)),
        // (white shows against anything, and as heavy as the others it is a card and not a light)
        Some(Affix::Overclocked) => (lit(c, 0.6), hot(0.75)),
        _ => (lit(c, 1.0), hot(0.75)),
    }
}

/// The Static after dark: all but gone (§4: "you hear it before you see it").
pub fn night_material() -> HordeMat {
    let mut m = material();
    m.base.base_color = Color::WHITE.with_alpha(crate::config::GHOST_NIGHT_ALPHA);
    m.base.alpha_mode = AlphaMode::Blend;
    m
}

/// The light round an elite: white-hot where it leaves the body, its affix's colour, and a
/// dozen pixels further on nothing, so it reads from across the planet. It is only ever OUTSIDE
/// the body, whatever part of it stands in front of whatever other part. A child of the elite,
/// worn as `EnemyAssets::edge_meshes`; `act` lights it, puts it out, and hands it the elite's tag.
#[derive(Component)]
pub struct EdgeLight;

/// What every `EdgeLight` wears: which light it is comes from the tag.
pub fn edge_material() -> HordeMat {
    let mut m = material();
    m.extension.look.mode.y = 1.0;
    // (cloth has only the one side)
    m.base.cull_mode = None;
    // (out of the prepass, so the ink line stays between the body and its light)
    m.base.alpha_mode = AlphaMode::Premultiplied;
    m
}

/// Black paper, for judging a silhouette (`--gallery horde-cut`).
fn cutout_material() -> HordeMat {
    let mut m = material();
    m.extension.look.mode.x = 1.0;
    m
}

fn lit(c: Color, k: f32) -> Vec4 {
    let l = c.to_linear();
    Vec4::new(l.red, l.green, l.blue, k)
}

/// Which light an elite wears.
pub fn aura_of(e: &Enemy, affixes: Option<&crate::affixes::Affixes>) -> u32 {
    match affixes.and_then(|a| a.0.primary()) {
        Some(a) => a.index() as u32 + 2,
        None => e.elite as u32,
    }
}

// ─── self-check ─────────────────────────────────────────────────────────────

/// Headless RULES: every body is built, stands on the ground, has a face, keeps to its triangle
/// budget and says what the shader expects of it; the tag packs the way it unpacks. Returns
/// what they weigh.
pub fn self_check() -> Result<String, String> {
    let mut weights: Vec<String> = Vec::new();
    let mut heavy: Vec<String> = Vec::new();
    for b in Body::all() {
        let mesh = b.mesh();
        let tris = mesh.indices().map_or(0, |i| i.len() / 3);
        let budget = match b {
            // (they come by the hundred)
            Body::Crowd(EnemyKind::Shambler | EnemyKind::Sprinter | EnemyKind::Ghost) => 540,
            // one at a time, and it has to be the world's own chest to the last rivet
            Body::Crowd(EnemyKind::Mimic) => 5200,
            // never more than a handful of these in the world
            Body::Crowd(EnemyKind::Graviton | EnemyKind::Tidewalker | EnemyKind::StaticHerald | EnemyKind::WindUp) => 1400,
            Body::Crowd(_) => 1000,
            // one at a time as well, and as high as a house
            // (and a hand as big as a street: nobody else has pieces that fill the picture)
            // (there is one of it, and at times nothing else in the picture: a round finger has to be round)
            Body::Boss(BossKind::TheHand) => 21500,
            Body::Boss(k) if crate::bosses::rig::has(k) => 9000,
            Body::Boss(_) => 3000,
            Body::Bead(_) => 900,
        };
        let verts = mesh.count_vertices();
        let coarse = b.coarse_mesh();
        let far = coarse.indices().map_or(0, |i| i.len() / 3);
        if let Body::Crowd(_) = b {
            if far * 4 > tris * 3 {
                heavy.push(format!("{b:?} has {far} triangles far off, against {tris}"));
            }
            // (`curtain` gets the light ready with a body: it has to be the same sort of mesh)
            let light = b.edge_mesh();
            let sort = |m: &Mesh| m.attributes().map(|(a, _)| a.id).collect::<Vec<_>>();
            let shells = match light.attribute(Mesh::ATTRIBUTE_COLOR) {
                Some(Float32x4(c)) => c.iter().map(|c| c[3] as usize + 1).max(),
                _ => None,
            };
            if sort(&light) != sort(&mesh) || shells != Some(SHELLS) {
                return Err(format!("{b:?} has a light of {shells:?} shells that is not cut from it"));
            }
        }
        weights.push(match b {
            Body::Crowd(k) => format!("{k:?} {tris}/{verts}, {far}/{} far", coarse.count_vertices()),
            Body::Boss(k) => format!("{k:?} {tris}/{verts}"),
            Body::Bead(i) => format!("bead {i} {tris}/{verts}"),
        });
        if tris == 0 || tris > budget {
            heavy.push(format!("{b:?} has {tris} triangles, its budget is {budget}"));
        }
        let (Some(Float32x3(pos)), Some(Float32x2(uv)), Some(Float32x4(limb))) =
            (mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.attribute(Mesh::ATTRIBUTE_UV_0), mesh.attribute(ATTRIBUTE_LIMB))
        else {
            return Err(format!("{b:?} lost a vertex attribute the shader reads"));
        };
        if pos.iter().flatten().chain(limb.iter().flatten()).any(|x| !x.is_finite()) {
            return Err(format!("{b:?} has a vertex that is nowhere"));
        }
        // (as `spelled`, `which_limb` and `which_kind` have it)
        let read = |c: f32| if c < 0.0 { ((-1.0 - c) as u32, BOSSES) } else { (c as u32, 0) };
        let limbs = |c: u32| c <= crate::meshkit::LimbTag::Odd as u32 || c >= crate::meshkit::LimbTag::Own2 as u32;
        if limb.iter().map(|l| read(l[3])).any(|(c, half)| (c >> 5 & 31) as usize + half != b.row() || !limbs(c & 31)) {
            return Err(format!("{b:?} has a vertex tagged for something else"));
        }
        let faces = [Part::Eye, Part::Lens, Part::Clock, Part::Hole, Part::Glass, Part::Speaker, Part::Visor, Part::Tele, Part::Booth, Part::Doll, Part::Print].map(|p| p as i32);
        if !uv.iter().any(|u| faces.contains(&(((u[0] + 2.0) * 0.25).floor() as i32))) {
            // (three of the new neighbours have theirs in one piece)
            let whole = [Part::Machine, Part::Gnome, Part::Specs].map(|p| p as i32);
            if !uv.iter().any(|u| whole.contains(&(((u[0] + 2.0) * 0.25).floor() as i32))) {
                return Err(format!("{b:?} has no face"));
            }
        }
        // (a flier may trail as low as its hover lets it)
        let hover = if let Body::Crowd(k) = b { k.def().hover / k.def().scale } else { 0.0 };
        let low = pos.iter().map(|p| p[1]).fold(f32::MAX, f32::min) + b.stands() + hover;
        // (and an answering machine came down nose first)
        let sunk = if let Body::Crowd(EnemyKind::ChorusNode) = b { 0.45 } else { 0.06 };
        if low < -sunk {
            return Err(format!("{b:?} stands {:.2} under the ground", -low));
        }
    }
    if !heavy.is_empty() {
        return Err(heavy.join("; "));
    }
    if Body::Crowd(EnemyKind::Shambler).row() != 0 {
        return Err("the shader's SHAMBLER is somebody else".into());
    }
    // and it counts the table as it is counted here
    let judge = Body::Boss(BossKind::Anubot).row();
    let counted = [format!("array<Kind, {ROWS}>"), format!("BOSSES: u32 = {BOSSES}u;"), format!("BEAD: u32 = {}u;", ROWS - 1), format!("JUDGE: u32 = {judge}u;"), format!("RIGS: u32 = {RIGS}u;"), format!("HAND: u32 = {}u;", Body::Boss(BossKind::TheHand).row())];
    if let Some(line) = counted.iter().find(|line| !include_str!("horde.wgsl").contains(*line)) {
        return Err(format!("the shader's table of the horde is not the one it is given: no `{line}` in it"));
    }
    let mut rows: Vec<usize> = Body::all().into_iter().filter(|b| !matches!(b, Body::Bead(i) if *i > 0)).map(Body::row).chain([PROPS]).collect();
    rows.sort_unstable();
    if EnemyKind::ALL.len() > BOSSES || rows.windows(2).any(|w| w[0] == w[1]) {
        return Err("two of the horde read the same row of the shader's table".into());
    }
    if let Some(k) = Body::BOSSES.into_iter().find(|k| crate::bosses::rig::has(*k) != (Body::Boss(*k).row() >= RIGS)) {
        return Err(format!("the shader and `bosses::rig` do not agree on who puts {k:?} together"));
    }
    // (the furthest a float has to reach: the last limb of the last row, pointing the last way)
    if code(31, ROWS - 1, 16383) != -16_777_216.0 || code(30, ROWS - 1, 16383) != -16_777_215.0 {
        return Err("a vertex has more to say than a float can hold".into());
    }
    if !include_str!("horde.wgsl").contains(&format!("const REST: f32 = {REST};")) {
        return Err("a body and the shader do not agree on what a scale leaves over".into());
    }
    let [over, back, hands, hips] = bosses::BOW;
    if !include_str!("horde.wgsl").contains(&format!("const BOW: vec4<f32> = vec4<f32>({over:.2}, {back:.2}, {hands:.2}, {hips:.2});")) {
        return Err("the Judge bows one way and his light comes out of another".into());
    }
    // the tag: what goes in comes out where the shader looks for it
    let t = Act { phase: 0.5, go: 1.0, turn: -1.0, hit: 2, bite: 1.0, seed: 0b101_1010, ..default() }.tag().0;
    let fields = (t & 127, t >> 7 & 7, t >> 10 & 15, t >> 14 & 3, t >> 16 & 31, t >> 21 & 1, t >> 22 & 3, t >> 24 & 7, t >> 27 & 1, t >> 28);
    if fields != (64, 5, 9, 2, 31, 0, 0, 0b010, 0, 0b1011) {
        return Err(format!("the tag packs to {fields:?}"));
    }
    let elite = Act { aura: 4, heat: 1.0, seed: 3, ..default() }.tag();
    if elite.0 >> 27 != 4 << 1 | 1 || elite.0 >> 21 & 1 != 1 {
        return Err("an elite's tag lost its light".into());
    }
    let (dead, k) = (dead_tag(77).0, killed(elite.clone()).0);
    if dead >> 22 & 3 != Fate::Dead as u32 || k >> 22 & 3 != Fate::Dead as u32 || k >> 24 != elite.0 >> 24 || k >> 7 & 0x7FFF != 0 {
        return Err("a dead body's tag is not dead, or not the same body".into());
    }
    if baked_tag().0 >> 22 & 3 != Fate::Baked as u32 {
        return Err("a baked body's tag would pose it a second time".into());
    }
    Ok(weights.join(", "))
}
