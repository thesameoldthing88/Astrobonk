//! HIM, out here: somebody very slow who is coming to meet whoever comes. Where he is, `evening` says
//! (every machine the same); this is what he looks like on the way. From far off there is only what
//! he carries, and it has the colour that everything on five worlds had that hurt. It is a
//! strawberry.

use super::evening::{self as ev, smooth, stopped_for, Act, Evening};
use crate::content::planets::PlanetKind;
use crate::planet::CurrentPlanet;
use crate::run::RunState;
use crate::sphere;
use crate::turtle::{self, body, tank, Turtle};
use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (comes, carries).chain().after(super::look::raise));
}

/// He, on the grass.
#[derive(Component)]
pub struct Out;

/// What he has packed. The material is its own: from far off it is one colour.
#[derive(Component)]
struct Berry(Handle<StandardMaterial>);

/// From how far (m) it is what it is, and from how far it is only red.
const KNOWN: (f32, f32) = (8.0, 13.0);
/// How big it is next to one in a tank, and how much bigger it looks as long as nobody knows.
const FAT: f32 = 1.12;
const LOOMS: f32 = 1.75;
/// Where it lies once he has put it down, in his own frame: a little to one side of where his nose
/// will be.
pub const LAID: Vec3 = Vec3::new(0.50, 0.17, 1.34);

/// How he stands at `h` (his own units become metres here; his nose goes ahead).
pub fn stands(planet: &CurrentPlanet, h: &ev::Him) -> Transform {
    let foot = planet.surface_point(h.dir);
    // he goes up and down with the ground, as something that long has to
    let ahead = planet.surface_point(sphere::offset_dir(h.dir, h.way, 0.20, planet.radius));
    let along = (ahead - foot).normalize_or(h.way);
    let up = (h.dir - along * h.dir.dot(along)).normalize_or(h.dir);
    Transform::from_translation(foot).with_rotation(sphere::frame_quat(up, -along)).with_scale(Vec3::splat(ev::SIZE))
}

#[allow(clippy::too_many_arguments)]
fn comes(
    mut commands: Commands,
    run: Option<Res<RunState>>,
    planet: Option<Res<CurrentPlanet>>,
    art: Res<turtle::Art>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut solids: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(Entity, &mut Turtle, &mut Transform), With<Out>>,
    squad: Query<&GlobalTransform, With<crate::milo::Milo>>,
) {
    let home = planet.filter(|p| p.kind == PlanetKind::Home).zip(run);
    let Some((planet, run)) = home.as_ref().filter(|(_, r)| r.evening.him.is_some()) else {
        for (e, ..) in &q {
            commands.entity(e).try_despawn();
        }
        return;
    };
    let e = &run.evening;
    let Some(him) = e.him else { return };
    if q.is_empty() {
        let id = art.turtle(&mut commands, stands(planet, &him), 41);
        let paint = solids.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.5, reflectance: 0.4, ..default() });
        commands.spawn((Berry(paint.clone()), Mesh3d(meshes.add(crate::scenery::mesh(tank::strawberry()))), MeshMaterial3d(paint), Transform::IDENTITY, ChildOf(id)));
        commands.entity(id).insert((Out, crate::planet::StageScoped));
        return;
    }
    let near = squad.iter().map(|t| t.translation()).min_by(|a, b| a.distance(planet.surface_point(him.dir)).total_cmp(&b.distance(planet.surface_point(him.dir))));
    for (_, mut t, mut tf) in &mut q {
        *tf = stands(planet, &him);
        t.steps = Some(him.steps);
        minds(&mut t, e, &tf, near);
    }
}

/// What he looks at.
fn minds(t: &mut Turtle, e: &Evening, stands: &Transform, near: Option<Vec3>) {
    // (up from where his nose is, and to his left)
    let toward = |p: Vec3| {
        let v = stands.to_matrix().inverse().transform_point3(p) - body::NAPE;
        Vec2::new(v.x.atan2(v.z).clamp(-1.2, 1.2), v.y.atan2(v.xz().length()).clamp(-0.6, 0.8))
    };
    (t.look, t.reach, t.lids, t.tilt, t.haste) = (Vec2::new(0.0, 0.10), 0.25, [1.1; 2], 0.0, 1.0);
    if let (Some(p), true) = (near, e.act != Act::Lies) {
        t.look = toward(p) * Vec2::new(0.6, 0.5);
    }
    if e.act < Act::Lies {
        return;
    }
    let now = e.t;
    let bed = e.bed.map(|(d, _)| stands.translation.length() * d + d * 0.30);
    let to_him = bed.map_or(Vec2::new(0.0, 0.05), toward);
    t.look = Vec2::new(0.0, 0.04).lerp(to_him, 0.7);
    if e.act > Act::Lies {
        (t.look, t.reach, t.lids) = (to_him, 0.55, [1.0; 2]);
        return;
    }
    match stopped_for(now) {
        // a daisy. He has never seen one from the front
        Some((0, s)) => {
            let sniff = if (1.6..2.2).contains(&s) || (2.7..3.2).contains(&s) { 0.55 } else { 0.25 };
            (t.look, t.reach, t.lids, t.tilt) = (Vec2::new(-0.55, -0.26), sniff, [1.3; 2], if s > 3.4 { -0.22 } else { 0.0 });
        }
        // whether there is anybody else who would like to know where he is going
        Some((1, s)) => t.look = if s < 2.1 { Vec2::new(0.9, 0.16) } else { Vec2::new(-0.85, 0.10) },
        // the moon: it is up there. He knows where it is
        Some((_, _)) => (t.look, t.reach, t.lids) = (Vec2::new(0.25, 0.72), 0.7, [1.25; 2]),
        None => {}
    }
    if now > ev::STANDS {
        t.look = to_him;
        t.reach = 0.1;
        let down = smooth(ev::PUTS.0, ev::PUTS.0 + 1.2, now) - smooth(ev::PUTS.1 - 0.5, ev::PUTS.1 + 0.4, now);
        // it goes down on the grass, and a nudge with it
        t.look = t.look.lerp(Vec2::new(0.42, -0.62), down);
        t.reach += 0.65 * down;
        // now there is only him
        if now > ev::LOOKS {
            let long = smooth(ev::LOOKS, ev::LOOKS + 1.5, now);
            (t.lids, t.tilt, t.reach) = ([1.0 + 0.72 * long; 2], 0.24 * (smooth(ev::LOOKS + 1.3, ev::LOOKS + 2.6, now) - smooth(ev::STEPS - 1.0, ev::STEPS, now)), 0.1 + 0.25 * long);
        }
        // one more step, and his neck a little ahead of him
        let last = smooth(ev::STEPS, ev::BONK - 0.12, now);
        t.reach += 0.30 * last;
        t.haste = 1.0 + 1.6 * last;
    }
}

/// The strawberry: in his beak, until it lies in the grass.
fn carries(
    run: Option<Res<RunState>>,
    save: Res<crate::save::MetaSave>,
    cam: Query<&GlobalTransform, With<crate::player::PlayerRig>>,
    him: Query<(&Turtle, &GlobalTransform), With<Out>>,
    mut solids: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(&Berry, &ChildOf, &mut Transform)>,
) {
    let (Some(run), Ok(cam)) = (run, cam.single()) else { return };
    let danger = save.accessibility.palette.danger().to_linear();
    for (b, of, mut tf) in &mut q {
        let Ok((t, at)) = him.get(of.parent()) else { continue };
        let e = &run.evening;
        let far = smooth(KNOWN.0, KNOWN.1, cam.translation().distance(at.translation()));
        let far = if e.act >= Act::Lies { 0.0 } else { far };
        let held = t.mouth * Transform::from_translation(Vec3::new(0.0, -0.085, body::BEAK + 0.045)).with_rotation(Quat::from_rotation_z(1.35) * Quat::from_rotation_y(0.4)).with_scale(Vec3::splat(FAT * (1.0 + (LOOMS - 1.0) * far)));
        let laid = Transform::from_translation(LAID).with_rotation(Quat::from_rotation_z(1.18) * Quat::from_rotation_y(1.0)).with_scale(Vec3::splat(FAT));
        let down = if e.act > Act::Lies { 1.0 } else if e.act == Act::Lies { smooth(ev::PUTS.0 + 1.0, ev::PUTS.0 + 1.55, e.t) } else { 0.0 };
        *tf = Transform { translation: held.translation.lerp(laid.translation, down), rotation: held.rotation.slerp(laid.rotation, down), scale: held.scale.lerp(laid.scale, down) };
        // (its own last step he takes without it: it stays where it lies)
        if e.act >= Act::Lies && down >= 1.0 {
            tf.translation.z -= ev::SHORT / ev::SIZE * if e.act > Act::Lies { 1.0 } else { smooth(ev::STEPS, ev::BONK - 0.10, e.t) };
        }
        let (base, light) = (Color::LinearRgba(LinearRgba::WHITE.with_luminance(1.0 - far)), danger * (0.9 * far));
        if let Some(m) = solids.get(&b.0) {
            if (m.emissive.red - light.red).abs() > 0.004 || m.base_color.to_linear().red.max(0.0) != base.to_linear().red {
                if let Some(m) = solids.get_mut(&b.0) {
                    (m.base_color, m.emissive) = (base, light.with_alpha(1.0));
                }
            }
        }
    }
}
