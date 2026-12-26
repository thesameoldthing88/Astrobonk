//! The small ones. By day nobody knows how many there are: they are in the ground all over this
//! world, shut. In a bloom every one of them comes up and opens, and they are what the wave can be
//! seen running through between one big cap and the next.
//!
//! They are a few thousand flowers that never move by themselves, so they are baked into a few dozen
//! pieces like the furniture, and `bloom.wgsl` does the rest in its vertex stage out of the same
//! eight numbers everybody else goes by ([`Life`]): how far open, how bright, and how long ago the wave
//! came by. Without a bloom they are not drawn at all.

use super::looks::Life;
use crate::content::planets::FloraStyle;
use crate::events::{roll, EventKind};
use crate::gimmicks::WorldFlora;
use crate::ground::Regional;
use crate::meshkit::MeshData;
use crate::planet::{CurrentPlanet, PropColliders, StageScoped};
use crate::scenery::kit::{Glow, Paints};
use crate::scenery::paints;
use crate::sphere;
use bevy::asset::{uuid_handle, RenderAssetUsages};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError, VertexFormat};
use bevy::shader::{Shader, ShaderRef};
use std::f32::consts::TAU;

pub const SHADER: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0012");

/// xyz = the spot it grows from, w = how high up it bends, metres.
const ROOT: MeshVertexAttribute = MeshVertexAttribute::new("SproutRoot", 0x5B10_0A7E, VertexFormat::Float32x4);

/// How many patches of them there are on a world, and how many pieces they are baked into.
const PATCHES: usize = 760;
const PIECES: usize = 64;

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct SproutMaterial {
    #[uniform(0)]
    pub bloom: Life,
}

impl Material for SproutMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn prepass_fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(5),
            ROOT.at_shader_location(8),
        ])?];
        // (a petal has two sides)
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// All of this world's small ones: hidden, and shown together.
#[derive(Component)]
pub struct Meadow;

/// The one tin of paint they share.
#[derive(Resource)]
pub struct Tin(pub Handle<SproutMaterial>);

impl FromWorld for Tin {
    fn from_world(world: &mut World) -> Self {
        Self(world.resource_mut::<Assets<SproutMaterial>>().add(SproutMaterial { bloom: Life::default() }))
    }
}

/// One of them, as it stands when it is open, about a metre high.
struct Kind {
    pos: Vec<Vec3>,
    nrm: Vec<Vec3>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
    neck: f32,
}

/// `alpha`: what the shader takes a corner for. A stem, or a light.
const STEM: f32 = 0.0;
const LIGHT: f32 = 1.0;

fn stem(m: &mut MeshData, p: &Paints, high: f32, thick: f32, lean: Vec2) {
    let path: Vec<Vec3> = (0..=2).map(|i| i as f32 / 2.0).map(|t| Vec3::new(lean.x * t * t, high * t, lean.y * t * t)).collect();
    m.add_tube(&path, &[thick * 1.5, thick * 0.9, thick], 4, Transform::IDENTITY, p.glow(0x6A5C8E, Glow::Steady).with_alpha(STEM));
}

/// Rings of one colour each, from the middle out: a dish that turns up at the edge. `fine`: how many
/// corners the edge of a petal has, two or four. (There are more than two thousand of these flowers,
/// and a third of them can be seen at once: they have as few corners as nobody will miss. But where
/// two rings meet they have the very same ones: through a seam that does not quite close one sees the
/// ground, and round every pinhole in a petal there is a dot of ink.)
fn dish(m: &mut MeshData, p: &Paints, at: Vec3, r: f32, rise: f32, (petals, fine): (usize, usize), colors: &[(f32, u32)]) {
    let circle = |q: f32, n: usize, torn: bool| -> (Vec<Vec3>, Vec<Vec3>) {
        let corner = |i: usize| {
            let turn = -((i % n) as f32 / n as f32) * TAU;
            // (the last of them is cut into petals)
            let q = if torn { q * (1.0 - 0.30 * (0.5 - 0.5 * (turn * petals as f32).cos())) } else { q };
            let (x, z, steep) = (turn.cos(), turn.sin(), 3.0 * rise * q * q);
            (Vec3::new(x * q, rise * q * q * q, z * q) * r, Vec3::new(x * steep, -1.0, z * steep).normalize())
        };
        (0..=n).map(corner).unzip()
    };
    let n = petals * 2;
    let mut from = 0.0;
    for (k, (to, hex)) in colors.iter().enumerate() {
        let edge = k + 1 == colors.len();
        // corners outside for every one inside
        let step = if edge { fine / 2 } else { 1 };
        let ((mut verts, mut norms), outside) = (circle(from, n, false), circle(*to, n * step, edge));
        let first = verts.len() as u32;
        verts.extend(outside.0);
        norms.extend(outside.1);
        let mut tris = Vec::new();
        for i in 0..n as u32 {
            let (a, b, c, d) = (i, i + 1, first + i * step as u32, first + (i + 1) * step as u32);
            let mid = c + step as u32 / 2;
            if mid != c {
                tris.extend([a, mid, c]);
            }
            if from > 0.0 {
                tris.extend([a, b, mid]);
            }
            tris.extend([b, d, mid]);
        }
        m.push(&verts, &norms, &tris, Transform::from_translation(at), p.glow(*hex, Glow::Steady).with_alpha(LIGHT));
        from = *to;
    }
}

fn kinds(p: &Paints) -> Vec<Kind> {
    let mut all = Vec::new();
    let mut done = |m: MeshData, neck: f32| {
        let mesh = m.build();
        let floats3 = |a: MeshVertexAttribute| match mesh.attribute(a) {
            Some(VertexAttributeValues::Float32x3(v)) => v.iter().map(|x| Vec3::from(*x)).collect(),
            _ => Vec::new(),
        };
        let col = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
            Some(VertexAttributeValues::Float32x4(v)) => v.clone(),
            _ => Vec::new(),
        };
        let idx = mesh.indices().map(|i| i.iter().map(|x| x as u32).collect()).unwrap_or_default();
        all.push(Kind { pos: floats3(Mesh::ATTRIBUTE_POSITION), nrm: floats3(Mesh::ATTRIBUTE_NORMAL), col, idx, neck });
    };
    const HEART: u32 = 0xFFE9F4;
    const ROSE: u32 = 0xFF8AD0;
    const DEEP: u32 = 0xC23A9C;
    const LILAC: u32 = 0xB79BFF;
    // the parasol: a wide flat star on a thin neck
    let mut m = MeshData::new();
    stem(&mut m, p, 0.78, 0.030, Vec2::new(0.10, 0.04));
    dish(&mut m, p, Vec3::new(0.10, 0.78, 0.04), 0.46, 0.30, (6, 4), &[(0.26, HEART), (0.62, ROSE), (1.0, DEEP)]);
    done(m, 0.78);
    // the cup: deep, and lit from the bottom
    let mut m = MeshData::new();
    stem(&mut m, p, 0.46, 0.040, Vec2::new(-0.05, 0.06));
    dish(&mut m, p, Vec3::new(-0.05, 0.46, 0.06), 0.34, 1.05, (5, 4), &[(0.34, HEART), (0.70, LILAC), (1.0, ROSE)]);
    done(m, 0.46);
    // the tall one that is late for everything
    let mut m = MeshData::new();
    stem(&mut m, p, 1.12, 0.026, Vec2::new(0.22, -0.10));
    dish(&mut m, p, Vec3::new(0.22, 1.12, -0.10), 0.25, 0.55, (5, 4), &[(0.40, HEART), (1.0, ROSE)]);
    done(m, 1.12);
    // buttons
    let mut m = MeshData::new();
    for (x, z, r) in [(0.0, 0.0, 0.17), (0.24, 0.10, 0.12), (-0.05, 0.25, 0.10)] {
        dish(&mut m, p, Vec3::new(x, 0.10 + r * 0.4, z), r, -0.55, (4, 2), &[(0.45, HEART), (1.0, DEEP)]);
    }
    done(m, 0.10);
    all
}

/// They come with the caps, and with nothing else.
pub fn sow(
    mut commands: Commands,
    planet: Option<Res<CurrentPlanet>>,
    flora: Option<Res<WorldFlora>>,
    props: Option<Res<PropColliders>>,
    tin: Res<Tin>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (Some(planet), Some(flora)) = (planet, flora) else { return };
    if !flora.is_changed() || flora.plants.is_empty() || flora.style != Some(FloraStyle::GlowShrooms) {
        return;
    }
    let r = planet.radius;
    let seed = 0x0B10_0A11 ^ flora.plants.len() as u32;
    let kinds = kinds(&paints(EventKind::Bloom.row().world));
    let mids: Vec<Vec3> = sphere::fib_sphere(PIECES).collect();
    let mut pieces: Vec<Piece> = mids.iter().map(|_| Piece::default()).collect();
    for (i, spot) in sphere::fib_sphere(PATCHES).enumerate() {
        let i = i as u32;
        // (scattered: a planet in rows looks like a farm)
        let (t, b) = sphere::tangent_frame(spot);
        let way = roll(seed, i, 0) * TAU;
        let heart = sphere::offset_dir(spot, t * way.cos() + b * way.sin(), 3.4 * roll(seed, i, 1).sqrt(), r);
        for k in 0..1 + (roll(seed, i, 2) * 4.2) as u32 {
            let own = i * 8 + k;
            let way = roll(seed, own, 3) * TAU;
            let dir = sphere::offset_dir(heart, t * way.cos() + b * way.sin(), if k == 0 { 0.02 } else { 0.7 + 1.5 * roll(seed, own, 4) }, r);
            let taken = props.as_ref().is_some_and(|p| p.0.iter().any(|c| sphere::arc_dist(c.dir, dir, r) < c.radius + 0.35));
            if taken || dir.y > (4.5 / r).cos() {
                continue;
            }
            let kind = &kinds[[0, 0, 1, 2, 1, 3, 3][(roll(seed, own, 5) * 6.99) as usize]];
            let size = 0.55 + 0.75 * roll(seed, own, 6) * roll(seed, own, 7);
            let piece = (0..PIECES).max_by(|a, b| mids[*a].dot(dir).total_cmp(&mids[*b].dot(dir))).unwrap_or(0);
            pieces[piece].plant(kind, planet.surface_point(dir), dir, size, way * 3.0, roll(seed, own, 8));
        }
    }
    commands.spawn((Meadow, StageScoped, Transform::IDENTITY, Visibility::Hidden)).with_children(|c| {
        for (mid, piece) in mids.iter().zip(pieces) {
            if piece.idx.is_empty() {
                continue;
            }
            let reach = piece.root.iter().map(|q| Vec3::new(q[0], q[1], q[2]).normalize().angle_between(*mid)).fold(0.0f32, f32::max);
            c.spawn((
                Mesh3d(meshes.add(piece.mesh())),
                MeshMaterial3d(tin.0.clone()),
                Transform::IDENTITY,
                Regional { mid: *mid, reach, tall: 1.6 },
                NotShadowCaster,
            ));
        }
    });
}

#[derive(Default)]
struct Piece {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    own: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    root: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Piece {
    fn plant(&mut self, kind: &Kind, at: Vec3, up: Vec3, size: f32, turn: f32, own: f32) {
        let stand = Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(turn);
        let first = self.pos.len() as u32;
        self.pos.extend(kind.pos.iter().map(|p| (at + stand * (*p * size)).to_array()));
        self.nrm.extend(kind.nrm.iter().map(|n| (stand * *n).to_array()));
        self.own.extend(kind.pos.iter().map(|_| [own, size]));
        self.col.extend(&kind.col);
        self.root.extend(kind.pos.iter().map(|_| at.extend(kind.neck * size).to_array()));
        self.idx.extend(kind.idx.iter().map(|i| first + i));
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.own)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_attribute(ROOT, self.root)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}
