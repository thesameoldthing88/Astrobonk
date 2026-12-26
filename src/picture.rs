//! THE PICTURE. How many pixels the world is painted with. The page that lies on it (every
//! letter, number and card) always has all the pixels the screen has; the world may do with fewer
//! when a machine cannot keep up, because a picture that is a little soft is a better game than
//! one that stutters. Nobody has to know about it: left alone, it looks at the clock.
//!
//! How: his camera paints a smaller image instead of the window, and a second camera, which sees
//! nothing itself, hangs that image in the window (`picture.wgsl`) and lays the page over it. The
//! image says it is as large as the window in logical pixels, so whoever asks his camera where
//! something is on the screen (numbers, markers, the iris) is told the truth without knowing.
//! With all its pixels there is no image and no second camera, and it costs nothing to have.
//!
//! `--picture 0.72` or `--picture auto` says it from outside. A game that was started with other
//! arguments has somebody taking its pictures, and paints them whole.

use crate::curtain::Curtain;
use crate::player::PlayerRig;
use crate::run::RunPhase;
use crate::save::MetaSave;
use crate::AppState;
use bevy::asset::{uuid_handle, RenderAssetUsages};
use bevy::camera::{CameraOutputMode, ImageRenderTarget, RenderTarget};
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, BlendState, Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::shader::ShaderRef;
use bevy::ui_render::prelude::{MaterialNode, UiMaterial, UiMaterialPlugin};
use bevy::window::{PrimaryWindow, WindowRef};

const ENLARGE_SHADER: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0005");

/// What the world may be painted with, as a share of the screen's width and of its height.
pub const SHARES: [f32; 5] = [1.0, 0.85, 0.72, 0.6, 0.5];

/// `MetaSave::picture` of somebody who leaves it to the clock.
pub const AUTO: f32 = 0.0;

pub struct PicturePlugin;

impl Plugin for PicturePlugin {
    fn build(&self, app: &mut App) {
        crate::toon::our_shader(app, &ENLARGE_SHADER, "picture.wgsl", include_str!("picture.wgsl"));
        app.add_plugins(UiMaterialPlugin::<Enlarge>::default())
            .insert_resource(Easel::new())
            .add_systems(OnEnter(AppState::InRun), begin)
            .add_systems(Update, (watch_the_clock.run_if(in_state(AppState::InRun)), hang).chain());
    }
}

// ------------------------------------------------------------------------ the settings page

/// The rows of the choice: the clock's, then every share.
pub const CHOICES: usize = SHARES.len() + 1;

pub fn chosen(save: &MetaSave) -> usize {
    SHARES.iter().position(|s| (s - save.picture).abs() < 0.01).map_or(0, |i| i + 1)
}

pub fn choose(save: &mut MetaSave, i: usize) {
    save.picture = match i % CHOICES {
        0 => AUTO,
        i => SHARES[i - 1],
    };
}

pub fn name(i: usize) -> String {
    match i % CHOICES {
        0 => "AUTO".into(),
        i => format!("{:.0}%", SHARES[i - 1] * 100.0),
    }
}

// ------------------------------------------------------------------------------ the clock

/// Real seconds one look at the clock takes, and the frames it has to see.
const LOOK: f32 = 1.5;
const LOOK_FRAMES: usize = 12;
/// Seconds after a change that say nothing about it.
const SETTLE: f32 = 0.6;
/// A usual frame that takes longer than this is too long; this long would be just right.
const TOO_LONG: f32 = 1.0 / 50.0;
const RIGHT: f32 = 1.0 / 62.0;
/// A smaller picture has to bring a frame down to this share of what it was, or it was not the
/// picture that this machine was waiting for.
const WORTH_IT: f32 = 0.93;

#[derive(Resource)]
struct Easel {
    /// Said from outside.
    told: Option<f32>,
    share: f32,
    /// This look: its frames, and how long it has been going on (it begins below nothing).
    frames: Vec<f32>,
    spent: f32,
    /// The share before the last step down, and what a frame took then.
    before: Option<(f32, f32)>,
    /// It has been smaller, and that was no help: leave it.
    not_it: bool,
    /// One step sharper than last time has been tried this evening.
    tried: bool,
}

impl Easel {
    fn new() -> Self {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let said = args.iter().position(|a| a == "--picture").map(|i| args.get(i + 1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(AUTO));
        let told = said.or(crate::screen::posed().then_some(1.0)).map(|s| if s == AUTO { s } else { s.clamp(0.25, 1.0) });
        Self { told, share: 1.0, frames: Vec::new(), spent: 0.0, before: None, not_it: false, tried: false }
    }

    /// Whose decision it is: a number, or the clock's.
    fn asked(&self, save: &MetaSave) -> f32 {
        self.told.unwrap_or(save.picture)
    }

    fn look_again(&mut self) {
        self.frames.clear();
        self.spent = -SETTLE;
    }

    /// One look is over and a usual frame took `took`; it was told to take `beat` at the least
    /// (`pace.rs`). What the picture should be now.
    fn judge(&mut self, took: f32, beat: f32) -> f32 {
        let (too_long, right) = (TOO_LONG.max(beat * 1.15), RIGHT.max(beat));
        if let Some((was, then)) = self.before.take() {
            if took > then * WORTH_IT {
                self.not_it = true;
                return was;
            }
        }
        let i = SHARES.iter().position(|s| *s <= self.share + 0.01).unwrap_or(0);
        if took <= too_long || self.not_it || i + 1 == SHARES.len() {
            return self.share;
        }
        self.before = Some((self.share, took));
        // (as if all of a frame were pixels: not quite so, but then there is another look)
        let want = self.share * (right / took).sqrt();
        SHARES[i + 1..].iter().copied().find(|s| *s <= want + 0.02).unwrap_or(SHARES[SHARES.len() - 1])
    }
}

/// What a frame usually takes: the longest few are somebody else's fault.
fn usual(frames: &mut [f32]) -> f32 {
    frames.sort_by(f32::total_cmp);
    let n = (frames.len() * 17 / 20).max(1);
    frames[..n].iter().sum::<f32>() / n as f32
}

/// A run begins where the last one ended; the first of an evening tries one step sharper, in case
/// this is a better machine than it was, or one that is plugged in today.
fn begin(mut e: ResMut<Easel>, save: Res<MetaSave>) {
    let e = &mut *e;
    (e.before, e.not_it) = (None, false);
    e.look_again();
    if e.asked(&save) == AUTO {
        let last = SHARES.iter().position(|s| *s <= save.picture_auto + 0.01).unwrap_or(0);
        e.share = SHARES[if e.tried { last } else { last.saturating_sub(1) }];
        e.tried = true;
    }
}

fn watch_the_clock(
    time: Res<Time<Real>>,
    phase: Res<RunPhase>,
    curtain: Res<Curtain>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut save: ResMut<MetaSave>,
    mut e: ResMut<Easel>,
) {
    let asked = e.asked(&save);
    if asked != AUTO {
        e.share = asked;
        return;
    }
    // (a page, a scene being set, a look elsewhere: none of it says anything about the picture)
    let looking = crate::screen::posed() || window.single().is_ok_and(|w| w.focused);
    if *phase != RunPhase::Playing || !curtain.is_gone() || !looking {
        e.look_again();
        return;
    }
    e.spent += time.delta_secs();
    if e.spent < 0.0 {
        return;
    }
    e.frames.push(time.delta_secs());
    if e.spent < LOOK || e.frames.len() < LOOK_FRAMES {
        return;
    }
    let took = usual(&mut e.frames);
    let share = e.judge(took, save.pace.beat().unwrap_or(0.0));
    if share == e.share {
        (e.spent, e.frames) = (0.0, Vec::new());
    } else {
        info!("PICTURE {:.0}% (it was {:.0}%, at {:.1} ms a frame)", share * 100.0, e.share * 100.0, took * 1000.0);
        e.share = share;
        e.look_again();
    }
    // what has stood one look is where the next run begins
    if e.before.is_none() && save.picture_auto != e.share {
        save.picture_auto = e.share;
        save.save();
    }
}

// -------------------------------------------------------------------------- hanging it up

/// The camera and the node that hang the image in the window.
#[derive(Component)]
pub struct Frame;

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct Enlarge {
    #[texture(0)]
    #[sampler(1)]
    picture: Handle<Image>,
}

impl UiMaterial for Enlarge {
    fn fragment_shader() -> ShaderRef {
        ENLARGE_SHADER.into()
    }
}

/// An image and the paint that shows it.
struct Canvas {
    size: UVec2,
    /// The window's height in logical pixels.
    page: f32,
    image: Handle<Image>,
    paint: Handle<Enlarge>,
}

/// Real seconds and frames the renderer gets to have a canvas ready, before anybody sees it: the
/// first of all has a shader to build.
const READY: (f32, u32) = (0.4, 3);
const READY_AGAIN: (f32, u32) = (0.0, 3);

#[derive(Default)]
struct Wall {
    hung: Option<Canvas>,
    next: Option<(Canvas, f32, u32)>,
}

fn canvas(size: UVec2, page: f32, images: &mut Assets<Image>, paints: &mut Assets<Enlarge>) -> Canvas {
    let size3 = Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 };
    let mut image = Image::new_uninit(size3, TextureDimension::D2, TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::all());
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    image.sampler = ImageSampler::linear();
    let image = images.add(image);
    let paint = paints.add(Enlarge { picture: image.clone() });
    Canvas { size, page, image, paint }
}

/// The whole window, or a dot of it in the corner: enough for the renderer to get ready by.
fn spread(whole: bool) -> Node {
    let side = if whole { Val::Percent(100.0) } else { Val::Px(1.0) };
    Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: side, height: side, ..default() }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn hang(
    mut commands: Commands,
    time: Res<Time<Real>>,
    (state, flight): (Res<State<AppState>>, Option<Res<crate::title::Flight>>),
    e: Res<Easel>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut lens: Query<(&mut RenderTarget, &mut Projection), With<PlayerRig>>,
    frame: Query<Entity, With<Frame>>,
    mut node: Query<(&mut Node, &mut MaterialNode<Enlarge>), With<Frame>>,
    mut store: (ResMut<Assets<Image>>, ResMut<Assets<Enlarge>>),
    mut wall: Local<Wall>,
) {
    let (Ok(window), Ok((mut target, mut projection))) = (window.single(), lens.single_mut()) else { return };
    let all = window.physical_size();
    if all.x == 0 || all.y == 0 {
        return;
    }
    // (nor while the title's own picture is still in front of his)
    let mine = matches!(state.get(), AppState::InRun | AppState::Results) && flight.is_none_or(|f| f.is_over());
    let share = if mine { e.share } else { 1.0 };
    if share > 0.99 {
        if !frame.is_empty() {
            for f in &frame {
                commands.entity(f).despawn();
            }
            *target = RenderTarget::Window(WindowRef::Primary);
            // (a camera only measures its target again when it hears that something changed)
            projection.set_changed();
        }
        *wall = Wall::default();
        return;
    }

    let size = (all.as_vec2() * share).round().as_uvec2().max(UVec2::ONE);
    let fits = |c: &Canvas| c.size == size && c.page == window.height();
    if !wall.next.as_ref().is_some_and(|n| fits(&n.0)) && !wall.hung.as_ref().is_some_and(&fits) {
        let new = canvas(size, window.height(), &mut store.0, &mut store.1);
        if frame.is_empty() {
            commands.spawn((
                Frame,
                Camera2d,
                // over whatever is in the window already, which for a few frames is still his
                Camera {
                    order: 1,
                    clear_color: ClearColorConfig::Custom(Color::NONE),
                    output_mode: CameraOutputMode::Write { blend_state: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING), clear_color: ClearColorConfig::Default },
                    ..default()
                },
                // (what the page is drawn on has not changed, so none of it is built twice)
                bevy::render::view::Hdr,
                Msaa::Off,
            ));
            commands.spawn((Frame, MaterialNode(new.paint.clone()), spread(false), GlobalZIndex(i32::MIN), Pickable::IGNORE));
        }
        wall.next = Some((new, 0.0, 0));
    } else if wall.hung.as_ref().is_some_and(&fits) {
        wall.next = None;
    }

    let (secs, frames) = if wall.hung.is_some() { READY_AGAIN } else { READY };
    if let Some((_, since, seen)) = &mut wall.next {
        *since += time.delta_secs().min(0.1);
        *seen += 1;
        if *since < secs || *seen <= frames {
            return;
        }
        let Ok((mut node, mut paint)) = node.single_mut() else { return };
        // the camera paints before the page is laid, so it is seen in the frame it is painted in
        let (new, ..) = wall.next.take().unwrap();
        *target = RenderTarget::Image(ImageRenderTarget { handle: new.image.clone(), scale_factor: new.size.y as f32 / new.page });
        projection.set_changed();
        *node = spread(true);
        paint.0 = new.paint.clone();
        wall.hung = Some(new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn easel(share: f32) -> Easel {
        Easel { told: Some(AUTO), share, frames: Vec::new(), spent: 0.0, before: None, not_it: false, tried: false }
    }

    /// A machine whose frame is `fixed` ms of everything else and `pixels` ms of a whole picture,
    /// and which begins no more than `pace` of them a second.
    fn settle_at(fixed: f32, pixels: f32, pace: f32) -> f32 {
        let mut e = easel(1.0);
        for _ in 0..12 {
            e.share = e.judge(((fixed + pixels * e.share * e.share) / 1000.0).max(1.0 / pace), 1.0 / pace);
        }
        e.share
    }

    fn settle(fixed: f32, pixels: f32) -> f32 {
        settle_at(fixed, pixels, f32::INFINITY)
    }

    #[test]
    fn a_machine_that_was_told_to_wait_is_not_slow() {
        assert_eq!(settle_at(6.0, 10.0, 30.0), 1.0);
        assert_eq!(settle_at(5.0, 19.0, 40.0), 1.0);
        let share = settle_at(5.0, 45.0, 40.0);
        assert!((0.55..0.85).contains(&share), "{share}");
    }

    #[test]
    fn a_machine_that_keeps_up_is_left_alone() {
        assert_eq!(settle(6.0, 10.0), 1.0);
        assert_eq!(settle(4.0, 15.0), 1.0);
    }

    #[test]
    fn a_machine_that_does_not_gets_a_smaller_picture_and_no_smaller_than_it_needs() {
        let share = settle(5.0, 28.0);
        assert!((0.55..0.9).contains(&share), "{share}");
        assert!(5.0 + 28.0 * share * share <= 20.0);
        assert_eq!(settle(5.0, 200.0), 0.5);
    }

    #[test]
    fn nobody_paints_smaller_for_nothing() {
        // the horde's arithmetic, or a battery that allows thirty frames a second
        assert_eq!(settle(33.0, 1.0), 1.0);
    }

    #[test]
    fn a_hiccup_is_not_a_slow_machine() {
        let mut frames = vec![0.0166; 80];
        frames.extend([0.4, 0.2, 0.1]);
        assert!(usual(&mut frames) < TOO_LONG);
    }

    #[test]
    fn the_settings_page_and_the_save_agree() {
        let mut save = MetaSave::default();
        assert_eq!(name(chosen(&save)), "AUTO");
        for i in 0..CHOICES {
            choose(&mut save, i);
            assert_eq!(chosen(&save), i);
        }
    }
}
