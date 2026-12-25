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

use crate::content::enemies::{BossKind, EnemyKind};
use crate::enemies::Enemy;
use crate::meshkit::{MeshData, ATTRIBUTE_LIMB};
use bevy::mesh::VertexAttributeValues::{Float32x2, Float32x3, Float32x4};
use bevy::mesh::{MeshTag, MeshVertexBufferLayoutRef};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use std::collections::HashMap;

mod acting;
pub(crate) mod bosses;
mod cast;
mod crowd;
pub mod sheets;

pub use acting::{act, come_round, overhear, Acting};

pub struct HordePlugin;

impl Plugin for HordePlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "horde.wgsl");
        app.add_plugins((MaterialPlugin::<HordeMat>::default(), crowd::CrowdPlugin));
        app.add_systems(PostUpdate, detail.run_if(resource_exists::<crate::enemies::EnemyAssets>));
    }
}

/// What the whole horde wears, every kind of it (see the module header).
pub type HordeMat = ExtendedMaterial<StandardMaterial, HordeSkin>;

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct HordeSkin {
    #[uniform(100)]
    look: Look,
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
    /// Edge light and its strength: nobody, a plain elite, then `Affix::ALL`.
    aura: [Vec4; 10],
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

const ROWS: usize = 24;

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
    /// The same vertex buffer for the main pass, the prepass and the shadow maps: Bevy's own
    /// layouts leave the limbs out of all three, and the normal out of the shadows.
    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(5),
            ATTRIBUTE_LIMB.at_shader_location(8),
        ])?];
        Ok(())
    }
}

fn shader() -> ShaderRef {
    ShaderRef::Path("embedded://astrobonk/horde.wgsl".into())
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
pub const BEADS: usize = crate::enemies::WORM_SEGMENTS;

impl Body {
    /// The same body cut half as fine, for when it is a few dozen pixels tall (`detail`).
    pub fn coarse_mesh(self) -> Mesh {
        cast::coarsely(|| self.mesh())
    }

    fn row(self) -> usize {
        match self {
            Body::Crowd(k) => k.index(),
            Body::Boss(BossKind::CraterpillarJr) => 16,
            Body::Boss(BossKind::RoverGoneWrong) => 17,
            Body::Boss(BossKind::Craterpillar) => 18,
            Body::Boss(BossKind::Anubot) => 19,
            Body::Bead(_) => 20,
        }
    }

    pub const BOSSES: [BossKind; 4] = [BossKind::CraterpillarJr, BossKind::RoverGoneWrong, BossKind::Craterpillar, BossKind::Anubot];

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
        let mut clay = self.clay();
        // (the kit leaves limbs out of a mesh nobody tagged one on; the shader wants them on all)
        clay.set_limb(crate::meshkit::LimbTag::Spin, Vec3::ZERO);
        clay.weld();
        let mut mesh = clay.build();
        let (row, out) = (self.row() as u32, outward(&mesh));
        if let Some(Float32x4(l)) = mesh.attribute_mut(ATTRIBUTE_LIMB) {
            for (v, out) in l.iter_mut().zip(out) {
                v[3] = (v[3] as u32 + 32 * row + 1024 * out) as f32;
            }
        }
        mesh
    }
}

/// A body this many pixels tall (a metre and a bit of it, on screen) or less is drawn from its
/// coarse mesh, and gets its fine one back a little above that.
const COARSE_PX: f32 = 40.0;

/// Which of its two meshes each body on the ground wears. Triangles smaller than a pixel are the
/// dearest there are, and most of a crowd is far away; how far is told in pixels, so a bigger
/// screen shows more. Elites and bosses are always worth the fine one.
fn detail(
    assets: Res<crate::enemies::EnemyAssets>,
    eye: Query<(&Camera, &GlobalTransform), With<crate::player::PlayerRig>>,
    mut q: Query<(&Enemy, &Transform, &mut Mesh3d), (With<Acting>, Without<crate::enemies::Boss>)>,
) {
    let Ok((cam, eye)) = eye.single() else { return };
    let Some(size) = cam.physical_viewport_size() else { return };
    // pixels a metre covers a metre away
    let metre = cam.clip_from_view().y_axis.y * 0.5 * size.y as f32;
    let eye = eye.translation();
    for (e, tf, mut mesh) in &mut q {
        let (Some(fine), Some(coarse)) = (assets.meshes.get(&e.kind), assets.coarse_meshes.get(&e.kind)) else { continue };
        let tall = 1.2 * tf.scale.x * metre / tf.translation.distance(eye).max(0.1);
        let far = mesh.0 == *coarse;
        let want = if !e.elite && tall < if far { COARSE_PX * 1.15 } else { COARSE_PX } { coarse } else { fine };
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
    /// Plain paint.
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
    /// Polished paint.
    Shine = 13,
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
}

impl Act {
    pub fn tag(self) -> MeshTag {
        let q = |x: f32, top: f32| (x.clamp(0.0, 1.0) * top).round() as u32;
        let (wind, amount) = if self.heat > 0.02 { (1, self.heat) } else { (0, self.bite) };
        let (elite, high) = if self.aura > 0 { (1, self.aura.min(9)) } else { (0, (self.seed >> 3) & 15) };
        MeshTag(
            ((self.phase.rem_euclid(1.0) * 128.0) as u32 & 127)
                | (((self.go * 5.0).round().clamp(0.0, 7.0) as u32) << 7)
                | (((self.turn.clamp(-1.0, 1.0) * 7.0).round() as i32 as u32 & 15) << 10)
                | (self.hit.min(3) << 14)
                | (q(amount, 31.0) << 16)
                | (wind << 21)
                | ((self.fate as u32) << 22)
                | ((self.seed & 7) << 24)
                | (elite << 27)
                | (high << 28),
        )
    }
}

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
    let mut aura = [Vec4::ZERO; 10];
    // an elite without an affix is only gold
    aura[1] = lit(Color::srgb(1.0, 0.74, 0.18), 1.7);
    for (i, a) in crate::content::enemies::Affix::ALL.into_iter().enumerate() {
        let c = a.def().aura;
        // dark hues need more light before they read as light at all
        let l = c.to_linear();
        let y = 0.21 * l.red + 0.72 * l.green + 0.07 * l.blue;
        aura[i + 2] = lit(c, (1.15 / (y + 0.35)).clamp(1.1, 2.6));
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
    let look = Look { danger: Vec4::ONE, flash: Vec4::ONE, mode: Vec4::ZERO, aura, kinds };
    let mut m = HordeMat {
        base: StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.62, reflectance: 0.35, ..default() },
        extension: HordeSkin { look },
    };
    Taste::default().paint(&mut m);
    m
}

/// The Static after dark: all but gone (§4: "you hear it before you see it").
pub fn night_material() -> HordeMat {
    let mut m = material();
    m.base.base_color = Color::WHITE.with_alpha(crate::config::GHOST_NIGHT_ALPHA);
    m.base.alpha_mode = AlphaMode::Blend;
    m
}

/// The light round an elite: its own body again, inside out and swollen by a hand's breadth or a
/// few pixels, whichever is more, so it reads from across the planet. A child of the elite;
/// `act` lights it, puts it out, and hands it the elite's tag.
#[derive(Component)]
pub struct EdgeLight;

/// What every `EdgeLight` wears: which light it is comes from the tag.
pub fn edge_material() -> HordeMat {
    let mut m = material();
    m.extension.look.mode.y = 1.0;
    m.base.cull_mode = Some(Face::Front);
    // (out of the prepass, so the ink line stays between the body and its light)
    m.base.alpha_mode = AlphaMode::Blend;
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
            Body::Crowd(_) => 1000,
            Body::Boss(_) => 3000,
            Body::Bead(_) => 900,
        };
        let verts = mesh.count_vertices();
        let coarse = b.coarse_mesh();
        let far = coarse.indices().map_or(0, |i| i.len() / 3);
        // (a Mimic is whatever the world's chest is, and there is only ever one of it)
        if matches!(b, Body::Crowd(k) if k != EnemyKind::Mimic) && far * 4 > tris * 3 {
            heavy.push(format!("{b:?} has {far} triangles far off, against {tris}"));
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
        if limb.iter().map(|l| l[3] as u32).any(|c| (c >> 5 & 31) as usize != b.row() || c & 31 > 22) {
            return Err(format!("{b:?} has a vertex tagged for something else"));
        }
        let faces = [Part::Eye, Part::Lens, Part::Clock, Part::Hole, Part::Glass, Part::Speaker, Part::Visor].map(|p| p as i32);
        if !uv.iter().any(|u| faces.contains(&(((u[0] + 2.0) * 0.25).floor() as i32))) {
            return Err(format!("{b:?} has no face"));
        }
        // (a flier may trail as low as its hover lets it)
        let hover = if let Body::Crowd(k) = b { k.def().hover / k.def().scale } else { 0.0 };
        let low = pos.iter().map(|p| p[1]).fold(f32::MAX, f32::min) + b.stands() + hover;
        if low < -0.06 {
            return Err(format!("{b:?} stands {:.2} under the ground", -low));
        }
    }
    if !heavy.is_empty() {
        return Err(heavy.join("; "));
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
