//! THE TELEVISION: what he is seen on. A portable set somebody has already mended twice, stood
//! on whatever screen wants one ([`television`]), and the picture tube in it, which any node
//! may have on its own ([`Tube`]).

use super::TankCam;
use crate::ui::ink::{fatten, pen, slab, wash, Board};
use crate::ui::kit::{Feel, Kit, Motion, Nest, Tape, FADED};
use crate::ui::patches::hue::{CREAM as PAPER, GOLD, INK, PINK};
use crate::ui::stock::cut_out;
use bevy::asset::uuid_handle;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};

const CRT_SHADER: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0011");
const GLASS_SHADER: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0022");

/// `crt.wgsl`'s `Crt`: how clear, a jolt, how lost, whether to hold still; and how far it is switched
/// on.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct CrtMaterial {
    #[uniform(0)]
    pub signal: Vec4,
    #[uniform(0)]
    pub tube: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub picture: Handle<Image>,
}

impl UiMaterial for CrtMaterial {
    fn fragment_shader() -> ShaderRef {
        CRT_SHADER.into()
    }
}

/// A picture tube showing the tank. While there is one on a screen there is somebody in the
/// kitchen ([`super`] sees to that). `clear` is how good the reception is, 0 to 1; a `fine` one is so
/// large that it wants more of a picture than the others.
#[derive(Component, Clone, Copy)]
pub struct Tube {
    pub clear: f32,
    pub fine: bool,
}

/// The same on a set that stands somewhere: `crt_glass.wgsl`. (The second of `tube` is how much light it
/// gives, next to a page.)
#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct GlassMaterial {
    #[uniform(0)]
    pub signal: Vec4,
    #[uniform(0)]
    pub tube: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub picture: Handle<Image>,
}

impl Material for GlassMaterial {
    fn fragment_shader() -> ShaderRef {
        GLASS_SHADER.into()
    }
}

/// A picture tube of a set one can walk up to (`camp`): a mesh with the picture's corners in its `uv`.
/// Nobody is in the kitchen for its sake while nobody is `near`.
#[derive(Component, Clone, Copy)]
pub struct Pane {
    pub clear: f32,
    pub fine: bool,
    pub near: bool,
}

/// How bright such a glass is.
const SHINES: f32 = 1.25;

/// The glass of a whole set, where a finger can get at it.
#[derive(Component)]
pub struct Glass;

pub(super) fn plug_in(app: &mut App) {
    crate::toon::our_shader(app, &CRT_SHADER, "crt.wgsl", concat!(include_str!("../crt.wgsl"), include_str!("../crt_core.wgsl")));
    crate::toon::our_shader(app, &GLASS_SHADER, "crt_glass.wgsl", concat!(include_str!("../crt_glass.wgsl"), include_str!("../crt_core.wgsl")));
    app.add_plugins((UiMaterialPlugin::<CrtMaterial>::default(), MaterialPlugin::<GlassMaterial>::default()))
        .init_resource::<Cabinet>()
        .add_systems(PostUpdate, ((switch_on, tune).chain(), glaze));
}

/// Every new tube gets a material of its own.
fn switch_on(mut commands: Commands, tank: Res<TankCam>, mut glass: ResMut<Assets<CrtMaterial>>, new: Query<(Entity, &Tube), Without<MaterialNode<CrtMaterial>>>) {
    for (e, t) in &new {
        commands.entity(e).insert(MaterialNode(glass.add(CrtMaterial { signal: Vec4::new(t.clear, 0.0, 1.0, 0.0), tube: Vec4::X * tank.power, picture: if t.fine { &tank.fine } else { &tank.picture }.clone() })));
    }
}

fn tune(tank: Res<TankCam>, feel: Res<Feel>, tubes: Query<(&Tube, &MaterialNode<CrtMaterial>)>, mut glass: ResMut<Assets<CrtMaterial>>) {
    for (t, m) in &tubes {
        let calm = if feel.flash { 0.0 } else { 1.0 };
        let want = (Vec4::new(t.clear, tank.jolt, tank.lost, calm), Vec4::X * tank.power);
        // (asking for it mutably uploads it again)
        if glass.get(&m.0).is_some_and(|g| g.signal.distance_squared(want.0) > 1e-6 || g.tube.distance_squared(want.1) > 1e-6) {
            if let Some(g) = glass.get_mut(&m.0) {
                (g.signal, g.tube) = want;
            }
        }
    }
}

/// The same for a set that stands somewhere.
fn glaze(mut commands: Commands, tank: Res<TankCam>, feel: Res<Feel>, panes: Query<(Entity, &Pane, Option<&MeshMaterial3d<GlassMaterial>>)>, mut glass: ResMut<Assets<GlassMaterial>>) {
    for (e, p, m) in &panes {
        let picture = if p.fine { &tank.fine } else { &tank.picture };
        let calm = if feel.flash { 0.0 } else { 1.0 };
        let (signal, tube) = (Vec4::new(p.clear, tank.jolt, tank.lost, calm), Vec4::new(tank.power, SHINES, 0.0, 0.0));
        match m {
            None => {
                commands.entity(e).insert(MeshMaterial3d(glass.add(GlassMaterial { signal, tube, picture: picture.clone() })));
            }
            Some(m) => {
                if glass.get(&m.0).is_some_and(|g| g.signal.distance_squared(signal) > 1e-6 || g.tube.distance_squared(tube) > 1e-6 || g.picture != *picture) {
                    if let Some(g) = glass.get_mut(&m.0) {
                        *g = GlassMaterial { signal, tube, picture: picture.clone() };
                    }
                }
            }
        }
    }
}

/// The set itself, drawn once.
#[derive(Resource)]
pub struct Cabinet(Handle<Image>);

/// Its size on the board, and where the picture sits in it (centre, half size), units from the
/// middle.
pub const SET: Vec2 = Vec2::new(372.0, 384.0);
pub const SCREEN: (Vec2, Vec2) = (Vec2::new(-25.0, 44.0), Vec2::new(117.0, 90.0));

impl FromWorld for Cabinet {
    fn from_world(world: &mut World) -> Self {
        let b = cabinet();
        let mut image = Image::new(
            bevy::render::render_resource::Extent3d { width: b.w as u32, height: b.h as u32, depth_or_array_layers: 1 },
            bevy::render::render_resource::TextureDimension::D2,
            b.bytes(INK),
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = bevy::image::ImageSampler::linear();
        Self(world.resource_mut::<Assets<Image>>().add(image))
    }
}

fn cabinet() -> Board {
    let v = Vec2::new;
    let mut b = Board::new((SET.x * 2.0) as usize, (SET.y * 2.0) as usize, SET.x);
    let (mint, mint_low, mint_deep) = (0x5CCBB0, 0x3DA18F, 0x2C7F78);
    let mid = v(0.0, 46.0);
    let half = v(172.0, 128.0);
    // the ears, one of them mended with kitchen foil
    b.inked(4.2, INK, |b| {
        b.draw("M-18 -78 L-104 -180", 5.0, 0xD9DEE8);
        b.draw("M10 -78 L70 -172", 5.0, 0xD9DEE8);
        b.draw("P-104 -180 2.1", 5.0, 0xF4F6FA);
        b.draw("P70 -172 2.1", 5.0, 0xF4F6FA);
        b.at(v(-68.0, -137.0), Vec2::ONE, 0.86, |b| {
            b.solid_by(&cut_out(Vec2::ZERO, v(17.0, 9.0), 5.0, 1.6, 4.0), 0xE9EDF4, 0xA9B2C6, v(-2.0, -3.0));
            b.draw("M-10 -3 L-3 4 M2 -5 L9 2", 1.2, wash(0x8790A8, 0.8));
        });
        b.fill(&cut_out(v(-4.0, -84.0), v(36.0, 13.0), 10.0, 0.6, 2.0), mint_low);
    });
    // feet, the set's own shadow, the set
    for x in [-104.0, 104.0] {
        b.fill(&slab(v(x + 2.0, 178.0), v(17.0, 9.0), 6.0), INK);
    }
    b.fill(&cut_out(mid + v(5.0, 7.0), half, 40.0, 1.4, 6.0), INK);
    b.fill(&cut_out(mid, half, 40.0, 1.4, 6.0), INK);
    let body = cut_out(mid, half - 4.4, 36.0, 1.3, 6.0);
    b.fill(&body, mint_low);
    b.within(&body, |b| {
        b.fill(&cut_out(mid + v(-3.0, -4.6), half - 4.4, 36.0, 1.3, 6.0), mint);
        // a shine along the top, and where the paint has gone from the corner
        b.draw("M-128 -66 C-60 -72 30 -72 96 -68", 4.4, wash(0xFFFFFF, 0.42));
        b.draw("P116 -66 1", 4.4, wash(0xFFFFFF, 0.42));
        b.fill(&cut_out(v(158.0, 160.0), v(22.0, 15.0), 9.0, 3.0, 9.0), 0xC9D2DC);
    });
    // the mask round the tube
    let (c, h) = SCREEN;
    b.fill(&cut_out(c, h + 15.0, 34.0, 0.8, 2.0), INK);
    b.fill(&cut_out(c + v(0.0, 1.0), h + 11.0, 31.0, 0.8, 2.0), 0x3A3A66);
    b.fill(&cut_out(c + v(0.0, 2.5), h + 8.0, 29.0, 0.8, 2.0), 0x26264C);
    b.fill(&slab(c, h + 2.5, 27.0), 0x0B0B20);
    // two knobs, a grille and a lamp that says it is on
    for (y, turn) in [(-26.0f32, -0.7f32), (14.0, 1.9)] {
        let k = v(133.0, y);
        b.inked(3.4, INK, |b| b.solid_by(&crate::ui::ink::disc(k, 14.0), PAPER, 0xD9C59A, v(-2.0, -3.0)));
        b.at(k, Vec2::ONE, turn, |b| b.draw("M0 -2 L0 -10", 3.4, INK));
    }
    for i in 0..5 {
        let y = 50.0 + i as f32 * 11.0;
        b.fill(&fatten(&[v(118.0, y), v(148.0, y)], 2.6), mint_deep);
    }
    b.fill(&crate::ui::ink::disc(v(133.0, 114.0), 6.4), INK);
    b.fill(&crate::ui::ink::disc(v(133.0, 114.0), 4.0), 0xFFF0A8);
    // it was dropped. It was mended.
    b.draw("M66 -80 L74 -66 L64 -56 L76 -44 L70 -34", 2.6, INK);
    let mut strip = |at: Vec2, long: f32, turn: f32, lit: u32, low: u32| {
        b.at(at, Vec2::ONE, turn, |b| {
            let ends = |s: f32| pen(&format!("M{} -11 L{} -5 L{} 0 L{} 6 L{} 11", s * long, s * (long + 3.0), s * (long - 1.5), s * (long + 2.5), s * long), 2.0).remove(0).pts;
            let ring: Vec<Vec2> = ends(1.0).into_iter().chain(ends(-1.0).into_iter().rev()).collect();
            b.fill(&fatten(&ring.iter().copied().chain([ring[0]]).collect::<Vec<_>>(), 2.4), INK);
            b.fill(&[ring.clone()], lit);
            b.within(&[ring], |b| {
                b.fill(&slab(v(0.0, 9.0), v(long + 5.0, 3.0), 0.0), low);
                for i in 0..((long * 2.0 / 7.0) as i32) {
                    b.fill(&slab(v(-long + 4.0 + i as f32 * 7.0, 0.0), v(0.5, 12.0), 0.0), wash(low, 0.35));
                }
            });
        });
    };
    strip(v(80.0, -58.0), 34.0, 0.24, 0xE8E4DA, 0xBDB8B0);
    strip(v(-150.0, 154.0), 36.0, 0.78, GOLD, 0xD99A1E);
    strip(v(156.0, -52.0), 32.0, 0.80, PINK, 0xD4608F);
    b
}

/// Wider than this it is the only thing there is to look at.
const LARGE: f32 = 700.0;

/// The whole set, `wide` UI units across, showing him with this much of a signal. What comes
/// back is its root, to be placed.
pub fn television<'a>(p: &'a mut Nest, kit: &Kit, cabinet: &Cabinet, wide: f32, clear: f32) -> EntityCommands<'a> {
    let k = wide / SET.x;
    let px = |x: f32| Val::Px(x * k);
    let mut e = p.spawn(Node { width: px(SET.x), height: px(SET.y), flex_shrink: 0.0, ..default() });
    e.with_children(|p| {
        p.spawn((Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, kit.picture(&cabinet.0, Color::WHITE)));
        let (c, h) = SCREEN;
        let corner = c - h + SET * 0.5;
        p.spawn((Tube { clear, fine: wide > LARGE }, Glass, Interaction::default(), Node { position_type: PositionType::Absolute, left: px(corner.x), top: px(corner.y), width: px(h.x * 2.0), height: px(h.y * 2.0), ..default() }));
        // what it is
        p.spawn(Node { position_type: PositionType::Absolute, left: px(16.0), top: px(88.0), ..default() }).with_children(|p| {
            kit.tape(p, Tape::Cream, "TANK CAM", (17.0 * k).max(13.0), -0.045);
        });
        // and who that is (under a picture as large as that there are the words of whoever is speaking)
        if wide > LARGE {
            return;
        }
        p.spawn((
            Node { position_type: PositionType::Absolute, left: px(66.0), top: px(334.0), padding: UiRect { left: px(12.0), right: px(14.0), top: px(6.0), bottom: px(9.0) }, column_gap: px(6.0), align_items: AlignItems::Center, ..default() },
            kit.paper(Node::default()).1,
            Motion::tilted(0.025),
        ))
        .with_children(|p| {
            p.spawn(kit.print("NAME", (15.0 * k).max(13.0), FADED));
            p.spawn((Node { width: px(84.0), height: px(22.0), ..default() }, kit.strip(Tape::Pink), Motion::tilted(-0.05)));
            p.spawn(kit.scrawl("not yet.", (18.0 * k).max(14.0)));
        });
    });
    e
}
