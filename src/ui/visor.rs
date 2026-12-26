//! VISORS: a small living head in a suit's helmet, eyes in the glass.
//!
//! Milo's own portrait on the HUD, his crewmates' in co-op, and anywhere else somebody should
//! be looking out at you (`Visor::new(suit, size)` is all it takes). The helmet is a photograph
//! of the real one (`still::helmet`); the eyes are the shapes of `milo::Face`, and they blink,
//! wander and look where they are told.

use super::kit::{Kit, Large, Motion};
use super::patches::Patch;
use super::still;
use crate::content::characters::SuitKind;
use crate::milo::Face;
use bevy::prelude::*;

#[derive(Component)]
#[require(Node, Motion)]
pub struct Visor {
    pub suit: SuitKind,
    pub face: Face,
    /// Where he is looking, -1..1 each way.
    pub gaze: Vec2,
    pub size: f32,
    /// Nobody home (claimed by The Static, or a suit on a hook).
    pub empty: bool,
    /// Seconds to the next blink; below zero, his eyes are shut.
    blink: f32,
    /// Where his gaze has got to.
    eyes_at: Vec2,
    parts: Option<Parts>,
    worn: Option<(SuitKind, Face, bool)>,
}

struct Parts {
    head: Entity,
    glass: Entity,
    eyes: Entity,
}

impl Visor {
    pub fn new(suit: SuitKind, size: f32) -> Self {
        Self { suit, face: Face::Open, gaze: Vec2::ZERO, size, empty: false, blink: 1.0, eyes_at: Vec2::ZERO, parts: None, worn: None }
    }
}

/// The light his eyes are: the visor's own colour, or amber where that is too dark to see by
/// (as `milo::eye_light`).
fn eye_light(suit: SuitKind) -> Color {
    let look = suit.look();
    let l = look.visor.to_linear();
    let lum = 0.3 * l.red + 0.6 * l.green + 0.1 * l.blue;
    let c = if lum < 0.10 && l.red.max(l.blue) < 0.4 { Color::srgb(1.0, 0.86, 0.50) } else { look.visor.mix(&Color::WHITE, 0.38) };
    let l = c.to_linear();
    let k = 1.25 / l.red.max(l.green).max(l.blue).max(0.05);
    Color::linear_rgb(l.red * k, l.green * k, l.blue * k)
}

#[allow(clippy::type_complexity)]
pub fn animate_visors(
    mut commands: Commands,
    kit: Res<Kit>,
    time: Res<Time<Real>>,
    mut q: Query<(Entity, &mut Visor, &mut Node)>,
    mut parts: Query<(&mut Node, Option<&mut ImageNode>, &mut UiTransform, &mut Visibility), Without<Visor>>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs().min(0.05));
    for (e, mut v, mut own) in &mut q {
        let v = v.bypass_change_detection();
        let win = still::window(v.suit);
        let s = v.size;
        let Some(p) = &v.parts else {
            // dress it: the head, and the eyes behind their window
            let fill = |s: f32| Node { position_type: PositionType::Absolute, width: Val::Px(s), height: Val::Px(s), ..default() };
            (own.width, own.height, own.flex_shrink) = (Val::Px(s), Val::Px(s), 0.0);
            let mut dressed = Parts { head: e, glass: e, eyes: e };
            commands.entity(e).with_children(|p| {
                dressed.head = p.spawn((fill(s), kit.patch_image(Patch::Head(v.suit)), Large(Patch::Head(v.suit)), UiTransform::default())).id();
                let glass = Node { overflow: Overflow::clip(), ..fill(1.0) };
                dressed.glass = p
                    .spawn((glass, UiTransform::default()))
                    .with_children(|g| {
                        dressed.eyes = g.spawn((fill(1.0), kit.patch_image(Patch::Eyes(v.face)), UiTransform::default())).id();
                    })
                    .id();
            });
            v.parts = Some(dressed);
            continue;
        };
        let worn = (v.suit, v.face, v.empty);
        if v.worn != Some(worn) {
            let Ok([mut head, mut glass, mut eyes]) = parts.get_many_mut([p.head, p.glass, p.eyes]) else { continue };
            if let Some(img) = &mut head.1 {
                **img = kit.patch_image(Patch::Head(v.suit));
                commands.entity(p.head).insert(Large(Patch::Head(v.suit)));
            }
            (glass.0.left, glass.0.top) = (Val::Px((win.mid.x - win.half.x) * s), Val::Px((win.mid.y - win.half.y) * s));
            (glass.0.width, glass.0.height) = (Val::Px(win.half.x * 2.0 * s), Val::Px(win.half.y * 2.0 * s));
            *glass.3 = if v.empty { Visibility::Hidden } else { Visibility::Inherited };
            let w = win.eyes * s;
            (eyes.0.width, eyes.0.height) = (Val::Px(w), Val::Px(w));
            (eyes.0.left, eyes.0.top) = (Val::Px(win.half.x * s - w * 0.5), Val::Px(win.half.y * s - w * 0.5));
            if let Some(img) = &mut eyes.1 {
                **img = kit.patch_image(Patch::Eyes(v.face));
                img.color = eye_light(v.suit);
            }
            v.worn = Some(worn);
        }
        // eyes that move and shut
        v.blink -= dt;
        if v.blink < -0.13 {
            // somewhere between one and five seconds, never twice the same
            let n = ((t * 7.13 + e.index_u32() as f32 * 1.7).sin() * 43_758.547).fract().abs();
            v.blink = 1.4 + 3.6 * n;
        }
        let shut = v.blink < 0.0 && matches!(v.face, Face::Open | Face::Grit | Face::Fear);
        let drift = Vec2::new((t * 0.9 + e.index_u32() as f32).sin() * 0.10, (t * 0.7).cos() * 0.05);
        let k = 1.0 - (-9.0 * dt).exp();
        v.eyes_at += (v.gaze.clamp(Vec2::NEG_ONE, Vec2::ONE) + drift - v.eyes_at) * k;
        if let Ok((_, _, mut tf, _)) = parts.get_mut(p.eyes) {
            let new = UiTransform {
                translation: Val2::px(v.eyes_at.x * win.half.x * s * 0.30, v.eyes_at.y * win.half.y * s * 0.30),
                scale: Vec2::new(1.0, if shut { 0.12 } else { 1.0 }),
                rotation: Rot2::IDENTITY,
            };
            if *tf != new {
                *tf = new;
            }
        }
    }
}
