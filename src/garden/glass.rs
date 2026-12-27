//! HE HAS NO USE FOR IT ANY MORE. With his first steps in the grass the instruments come off the
//! inside of his helmet, a sticker at a time, till there is only what is outside it. What has been
//! going round his head since the Moon comes down and lies in the grass behind him, one thing after
//! the other. And he does what nobody does who has something to fight: he leans on a window, and he
//! lies down.
//!
//! Every machine does it for everybody it shows, from what it sees of them: nobody needs to be told.

use super::evening::{self as ev, smooth, Act, Evening};
use crate::armory;
use crate::content::journey;
use crate::messages::{Sfx, SfxAt, SfxMsg};
use crate::milo::{self, Milo};
use crate::planet::{CurrentPlanet, StageScoped};
use crate::player::{LocalPlayer, Player, PlayerId};
use crate::run::RunState;
use crate::sphere;
use crate::ui::hud::HudRoot;
use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.init_resource::<Stickers>()
        .add_systems(Update, (walks, peels).chain().run_if(super::at_home))
        .add_systems(Update, (bends.before(milo::animate), lays_down.after(milo::animate), lies).run_if(super::at_home.and(resource_exists::<CurrentPlanet>)));
}

/// How far he has gone over the grass (m) before the first of them lets go, how long after it each
/// of the others does, and how long one takes to come off and be gone (s).
const FIRST: f32 = 1.1;
const NEXT: f32 = 0.55;
const FALLS: f32 = 1.25;
/// And what is round his head: the first one so many seconds after his first step, the others so much
/// later each.
const LETS_GO: f32 = 0.7;
const EACH: f32 = 0.85;

/// The glass before the eyes of whoever sits at this machine.
#[derive(Resource, Default)]
pub struct Stickers {
    run: Option<u64>,
    /// Seconds since he has begun to walk.
    since: Option<f32>,
    gone: f32,
}

impl Stickers {
    /// There is something on it still.
    pub fn stick(&self, run: &RunState) -> bool {
        run.stage == journey::HOME && run.evening.act == Act::Walk && (self.run != Some(run.run_seed) || self.since.is_none_or(|s| s < 8.0 * NEXT + FALLS))
    }
}

fn walks(time: Res<Time>, run: Res<RunState>, mut s: ResMut<Stickers>, me: Query<&Player, With<LocalPlayer>>) {
    if s.run != Some(run.run_seed) {
        *s = Stickers { run: Some(run.run_seed), ..default() };
    }
    let dt = time.delta_secs();
    if let Ok(p) = me.single() {
        s.gone += p.vel_t.length() * dt;
    }
    if let Some(t) = &mut s.since {
        *t += dt;
    } else if s.gone > FIRST || run.evening.act > Act::Walk {
        s.since = Some(0.0);
    }
}

/// One after the other: a corner comes up, it hangs by the other one for a moment, and falls.
fn peels(s: Res<Stickers>, mut sfx: MessageWriter<SfxMsg>, mut heard: Local<usize>, roots: Query<&Children, With<HudRoot>>, mut q: Query<(&mut UiTransform, &ComputedNode, &InheritedVisibility)>) {
    let Some(t) = s.since else {
        *heard = 0;
        return;
    };
    for kids in &roots {
        let mut n = 0;
        for k in kids.iter() {
            let Ok((mut tf, node, seen)) = q.get_mut(k) else { continue };
            // (what is as large as the glass is the glass)
            let size = node.size() * node.inverse_scale_factor();
            if !seen.get() && tf.translation == Val2::ZERO || size.min_element() < 1.0 || size.y > 500.0 {
                continue;
            }
            let t = t - n as f32 * NEXT;
            n += 1;
            if t <= 0.0 {
                continue;
            }
            if n > *heard {
                *heard = n;
                sfx.write(SfxMsg(Sfx::Peel));
            }
            let side = if n % 2 == 0 { -1.0 } else { 1.0 };
            let lifts = smooth(0.0, 0.28, t);
            let hangs = (-(t - 0.28).max(0.0) * 5.0).exp() * ((t - 0.28).max(0.0) * 15.0).cos();
            let falls = (t - 0.50).max(0.0);
            // (about the corner it still hangs by, and not about its middle)
            let angle = side * (0.24 * lifts * (1.0 - 0.45 * hangs * f32::from(t > 0.28)) + 0.9 * falls);
            let arm = Vec2::new(size.x * 0.5 * side, size.y * 0.5).clamp(Vec2::splat(-90.0), Vec2::splat(90.0));
            let turned = Vec2::from_angle(angle).rotate(arm) - arm;
            let down = Vec2::new(26.0 * side * falls, 1500.0 * falls * falls);
            let at = turned + down;
            *tf = UiTransform { translation: Val2::px(at.x, at.y), rotation: Rot2::radians(angle), scale: Vec2::splat(1.0 + 0.05 * lifts) };
        }
    }
}

/// How far he leans on the window at `t`: he goes forward, his helmet meets the glass, and there he
/// stays till she opens it.
fn leaning(e: &Evening) -> f32 {
    if e.act != Act::Window {
        return 0.0;
    }
    let t = e.t;
    let goes = smooth(ev::KNOCK - 0.62, ev::KNOCK, t).powi(2);
    let back = (-(t - ev::KNOCK).max(0.0) * 6.0).exp() * ((t - ev::KNOCK).max(0.0) * 14.0).sin();
    0.27 * goes - 0.055 * back * f32::from(t > ev::KNOCK) - 0.27 * smooth(ev::RISES.0 + 0.5, ev::RISES.1, t)
}

/// What they do with themselves, all of them.
fn bends(time: Res<Time>, run: Res<RunState>, names: super::Names, mut q: Query<(&mut Milo, &PlayerId, Has<LocalPlayer>)>, mut down: Local<std::collections::HashMap<u8, f32>>) {
    let (e, dt) = (&run.evening, time.delta_secs());
    for (mut m, id, own) in &mut q {
        let id = PlayerId(names.of(id, own));
        let k = down.entry(id.0).or_default();
        *k = (*k + if e.lies(id.0) { dt / 1.7 } else { -dt }).clamp(0.0, 1.0);
        m.bends.prone = smooth(0.0, 1.0, *k);
        m.bends.lean = if e.at_the_window(id.0) { leaning(e) } else { 0.0 };
    }
}

/// Something of his that lies in the grass, or is on its way there.
#[derive(Component)]
struct Laid {
    from: Transform,
    to: Transform,
    t: f32,
}

/// What each of them has done about it: how far he has come, how long ago that was, and what has
/// left him.
#[derive(Default)]
struct Hands {
    run: Option<u64>,
    who: std::collections::HashMap<u8, (Vec3, f32, f32, u8)>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn lays_down(
    mut commands: Commands,
    time: Res<Time>,
    run: Res<RunState>,
    planet: Res<CurrentPlanet>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut solids: ResMut<Assets<StandardMaterial>>,
    names: super::Names,
    mut q: Query<(&mut Milo, &PlayerId, Has<LocalPlayer>, &Transform)>,
    slots: Query<&GlobalTransform>,
    mut h: Local<Hands>,
) {
    if h.run != Some(run.run_seed) {
        *h = Hands { run: Some(run.run_seed), ..default() };
    }
    let dt = time.delta_secs();
    for (mut m, id, own, tf) in &mut q {
        let id = names.of(id, own);
        let dir = tf.translation.normalize_or(Vec3::Y);
        let (was, far, since, gone) = h.who.entry(id).or_insert((dir, 0.0, 0.0, 0));
        *far += sphere::arc_dist(*was, dir, planet.radius).min(1.0);
        *was = dir;
        if *far > 0.35 || run.evening.act > Act::Walk {
            *since += dt;
        }
        // (whoever lies there has long let go of everything, wherever that was)
        if run.evening.act >= Act::Lies && *since < LETS_GO + EACH {
            *gone = u8::MAX;
        }
        // what goes round his head first, and what he has in his hand last
        let mut n = 0.0;
        for i in (1..milo::ARMS).chain([0]) {
            if *gone & 1 << i != 0 {
                n += 1.0;
                continue;
            }
            let Some((kind, slot)) = m.slot(i) else { continue };
            if *since < LETS_GO + EACH * n {
                break;
            }
            *gone |= 1 << i;
            let Ok(from) = slots.get(slot) else { break };
            let from = from.compute_transform();
            // (out of his way, with the working end somewhere else each time)
            let side = if (n as u32).is_multiple_of(2) { 1.0 } else { -1.0 };
            let right = tf.rotation * Vec3::X;
            let to = sphere::offset_dir(dir, right * side, 0.75 + 0.22 * n, planet.radius);
            let foot = planet.surface_point(to);
            let flat = sphere::frame_quat(to, sphere::tangent_frame(to).0) * Quat::from_rotation_y(n * 2.2 + 0.7) * Quat::from_rotation_x(-1.47);
            let size = if i == 0 { 1.0 } else { 0.82 };
            let model = armory::model(kind);
            let (paint, glow) = (milo::paint(&mut solids), milo::glow(&mut solids));
            let (solid, light) = (meshes.add(model.solid.build()), meshes.add(model.glow.build()));
            commands
                .spawn((
                    Laid { from, to: Transform::from_translation(foot + to * 0.09).with_rotation(flat).with_scale(Vec3::splat(size)), t: 0.0 },
                    Mesh3d(solid),
                    MeshMaterial3d(paint),
                    from,
                    Visibility::Inherited,
                    StageScoped,
                    crate::planet::Keepsake,
                ))
                .with_child((Mesh3d(light), MeshMaterial3d(glow)));
            break;
        }
        m.bends.down = *gone;
    }
}

/// It comes down like something that has been let go of by somebody who is fond of it.
fn lies(time: Res<Time>, mut placed: MessageWriter<SfxAt>, mut q: Query<(&mut Laid, &mut Transform)>) {
    for (mut l, mut tf) in &mut q {
        if l.t >= 1.0 {
            continue;
        }
        l.t = (l.t + time.delta_secs() / 1.15).min(1.0);
        if l.t >= 1.0 {
            placed.write(SfxAt { db: -5.0, pitch: 5.0, ..SfxAt::new(Sfx::Land, l.to.translation) });
        }
        let (k, down) = (smooth(0.0, 1.0, l.t), l.t * l.t);
        let up = l.to.translation.normalize_or(Vec3::Y);
        let (a, b) = (l.from.translation, l.to.translation);
        let high = (a - b).dot(up);
        let flat = (a - b) - up * high;
        *tf = Transform {
            translation: b + flat * (1.0 - k) + up * (high * (1.0 - down) + 0.35 * (l.t * std::f32::consts::PI).sin() * (1.0 - l.t)),
            rotation: l.from.rotation.slerp(l.to.rotation, k),
            scale: l.from.scale.lerp(l.to.scale, k),
        };
    }
}
