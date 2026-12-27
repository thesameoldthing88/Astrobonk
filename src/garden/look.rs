//! WHAT ONE SEES OF THE GARDEN that is not a piece of furniture: the kitchen behind the window and
//! who sits in it, the leaves and the washing and the grass, a swing, a gate, bees, clouds, and very
//! high up, very small, five worlds. On machines with a screen only; nothing here is ever read back
//! by a rule. It goes up with the rest of the scenery of this world, wherever that is stood up: in a
//! run, and behind the title once he has been here.

use super::breeze::{self, Cloth};
use super::evening::{smooth, Act};
use super::{dot, place, spot};
use crate::content::planets::PlanetKind;
use crate::ground::{Flame, Lamp, Lamps, Regional};
use crate::meshkit::{at, MeshData};
use crate::planet::CurrentPlanet;
use crate::run::RunState;
use crate::save::MetaSave;
use crate::scenery::kit::{Dice, Paints};
use crate::scenery::plan::What;
use crate::scenery::{mesh, paints, LightMaterial, SceneryRoot, Tins};
use crate::sphere;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// The worlds he has come through, in that order, as they hang over the roof: which way (radians to
/// the right of straight on, and up from the level) and how large, for somebody who has just landed.
pub const UP_THERE: [(PlanetKind, f32, f32, f32); 5] = [
    (PlanetKind::Moon, -0.66, 0.150, 1.35),
    (PlanetKind::Mars, -0.40, 0.045, 1.05),
    (PlanetKind::DarkMoon, -0.13, 0.170, 0.95),
    (PlanetKind::Pebble, 0.30, 0.120, 0.72),
    (PlanetKind::Brrrr9, 0.60, 0.030, 1.00),
];
/// How far off that is meant to be (m).
const FAR: f32 = 330.0;

pub fn plugin(app: &mut App) {
    app.add_plugins(breeze::plugin)
        .init_resource::<dot::Wool>()
        .add_systems(Update, (raise.after(crate::scenery::furnish), (moves, dot::live, sashes).run_if(any_with_component::<Moves>)).chain());
}

/// Something here that moves by itself.
#[derive(Component, Clone, Copy)]
pub enum Moves {
    Swing,
    Gate,
    Bee(u32),
    /// A cloud: round which way, and how fast (radians a second).
    Cloud(Vec3, f32),
    Ring(Vec3),
    /// The two halves of the window: how far this one goes up.
    Sash(f32),
    /// The light in the kitchen.
    Lamp,
}

/// The house on this machine: its frame (`place`).
#[derive(Component)]
pub struct House;

/// The frame of something that stands plumb.
pub fn frame(planet: &CurrentPlanet, dir: Vec3, front: Vec3) -> Transform {
    Transform::from_translation(planet.surface_point(dir)).with_rotation(sphere::frame_quat(dir, -front))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn raise(
    mut commands: Commands,
    fresh: Query<(Entity, &SceneryRoot), Added<SceneryRoot>>,
    planet: Option<Res<CurrentPlanet>>,
    save: Res<MetaSave>,
    (tins, cloth, wool): (Res<Tins>, Res<Cloth>, Res<dot::Wool>),
    (mut meshes, mut lights, mut solids): (ResMut<Assets<Mesh>>, ResMut<Assets<LightMaterial>>, ResMut<Assets<StandardMaterial>>),
    mut lamps: ResMut<Lamps>,
) {
    let Some(planet) = planet.filter(|p| p.kind == PlanetKind::Home) else { return };
    let Some((root, SceneryRoot(plan))) = fresh.iter().last() else { return };
    let p = paints(PlanetKind::Home);
    let r = planet.radius;
    let made = || MeshMaterial3d(tins.made.clone());
    let wind = || MeshMaterial3d(cloth.cloth.clone());
    let find = |w: What| plan.items.iter().find(|i| i.what == w);

    // ---- the kitchen
    if let Some(i) = find(What::Cottage) {
        let house = frame(&planet, i.dir, i.facing);
        let clear = MeshMaterial3d(lights.add(LightMaterial { how: Vec4::new(4.0, 0.0, 0.0, 0.0) }));
        let (paint, glow) = (crate::milo::paint(&mut solids), crate::milo::glow(&mut solids));
        let tank = crate::turtle::tank::at_home();
        let half = place::HALF.y * 0.5;
        commands
            .spawn((House, house, Visibility::Inherited, ChildOf(root), Regional { mid: i.dir, reach: 4.4 / r, tall: 2.6 }))
            .with_children(|c| {
                c.spawn((Mesh3d(meshes.add(mesh(place::kitchen(&p)))), made()));
                c.spawn((Mesh3d(meshes.add(mesh(place::kitchen_lights(&p)))), made(), NotShadowCaster));
                let (sash, streak) = (meshes.add(mesh(place::sash(&p))), meshes.add(mesh(place::streak(&p))));
                for (y, z, up) in [(half, -0.075, 0.0), (-half, -0.035, 1.0)] {
                    c.spawn((Moves::Sash(up), Transform::from_translation(place::WINDOW + Vec3::new(0.0, y, z)), Visibility::Inherited)).with_children(|c| {
                        c.spawn((Mesh3d(sash.clone()), made()));
                        c.spawn((Mesh3d(streak.clone()), clear.clone(), at(Vec3::Z * 0.004), NotShadowCaster, NotShadowReceiver));
                    });
                }
                c.spawn((Moves::Lamp, PointLight { color: Color::srgb(1.0, 0.74, 0.40), intensity: 0.0, range: 5.4, radius: 0.0, shadows_enabled: false, ..default() }, at(place::LAMP - Vec3::Y * 0.10)));
                c.spawn((Transform::from_translation(place::TANK).with_rotation(Quat::from_rotation_y(-PI * 0.5)).with_scale(Vec3::splat(place::TANK_SIZE)), Visibility::Inherited)).with_children(|c| {
                    c.spawn((Mesh3d(meshes.add(mesh(tank.paint))), MeshMaterial3d(paint)));
                    c.spawn((Mesh3d(meshes.add(mesh(tank.glow))), MeshMaterial3d(glow), NotShadowCaster));
                });
                wool.dot(c);
            });
        // what falls out of the window onto the grass
        lamps.0.push(Lamp { dir: spot(place::WINDOW.x - 0.05, 0.75), reach: 2.7, whose: Flame::Lantern });
    }

    // ---- what the wind has hold of
    if let Some(i) = find(What::Oak) {
        let tf = frame(&planet, i.dir, i.facing);
        let near = Regional { mid: i.dir, reach: 3.6 / r, tall: 7.0 };
        commands.spawn((Mesh3d(meshes.add(breeze::mesh(place::leaves(&p), |_, q| place::leaf_gives(q)))), wind(), tf, near, ChildOf(root)));
        commands.spawn((Moves::Swing, Mesh3d(meshes.add(mesh(place::swing(&p)))), made(), tf * at(place::BOUGH) * Transform::from_rotation(Quat::from_rotation_y(0.25)), Regional { mid: i.dir, reach: 2.6 / r, tall: 3.2 }, ChildOf(root)));
    }
    if let Some(i) = find(What::Washing) {
        let tf = frame(&planet, i.dir, i.facing);
        let near = || Regional { mid: i.dir, reach: 3.6 / r, tall: 2.3 };
        commands.spawn((Mesh3d(meshes.add(mesh(place::posts(&p)))), made(), tf, near(), ChildOf(root)));
        commands.spawn((Mesh3d(meshes.add(breeze::mesh(place::washing(&p), |_, q| place::washing_gives(q)))), wind(), tf, near(), ChildOf(root)));
    }
    if let Some(i) = find(What::Pickets) {
        let tf = frame(&planet, i.dir, i.facing) * at(Vec3::new(-0.55, 0.0, 0.0));
        commands.spawn((Moves::Gate, Mesh3d(meshes.add(mesh(place::gate(&p)))), made(), tf, Regional { mid: i.dir, reach: 1.4 / r, tall: 1.2 }, ChildOf(root)));
    }
    if let Some(i) = find(What::Hive) {
        let bee = meshes.add(mesh(place::bee(&p)));
        let hive = commands.spawn((frame(&planet, i.dir, i.facing), Visibility::Inherited, Regional { mid: i.dir, reach: 4.0 / r, tall: 2.6 }, ChildOf(root))).id();
        for n in 0..6 {
            commands.spawn((Moves::Bee(n), Mesh3d(bee.clone()), made(), Transform::IDENTITY, NotShadowCaster, ChildOf(hive)));
        }
    }
    grass(&mut commands, root, &planet, &p, &cloth, &mut meshes, |d| plan.items.iter().all(|i| !matches!(i.what, What::Flagstone) || sphere::arc_dist(i.dir, d, r) > 0.52));

    // ---- over it: clouds that take their time
    let mut d = Dice::new(9);
    for n in 0..11u32 {
        let up = Quat::from_rotation_y(n as f32 * 2.399) * Vec3::new((1.0 - (n as f32 / 6.0 - 0.85).powi(2)).max(0.0).sqrt(), n as f32 / 6.0 - 0.85, 0.0).normalize_or(Vec3::Y);
        let (high, long) = (d.range(46.0, 64.0), d.range(9.0, 19.0));
        let axis = up.cross(d.dir()).normalize_or(Vec3::X);
        let tf = Transform::from_translation(up * high).with_rotation(sphere::frame_quat(up, axis));
        commands.spawn((Moves::Cloud(axis, d.range(0.0016, 0.0034)), Mesh3d(meshes.add(mesh(place::cloud(&p, long, n)))), made(), tf, NotShadowCaster, NotShadowReceiver, ChildOf(root)));
    }
    // ---- and high over that, very small, the way he has come, each with the ring he gave it
    let land = Vec3::Y;
    let ahead = crate::door::stands(PlanetKind::Home);
    let ahead = (ahead - land * ahead.dot(land)).normalize_or(Vec3::X);
    let right = ahead.cross(land);
    for (n, (world, to_right, up, size)) in UP_THERE.into_iter().enumerate() {
        let way = (ahead * to_right.cos() + right * to_right.sin()) * up.cos() + land * up.sin();
        let mid = land * r + way * FAR;
        let turn = Quat::from_rotation_arc(Vec3::Y, land) * Quat::from_euler(EulerRot::YXZ, n as f32 * 1.7, 0.42 - 0.13 * n as f32, 0.30 * (n as f32 * 2.1).sin());
        commands.spawn((Mesh3d(meshes.add(mesh(place::far_world(&p, n)))), made(), Transform::from_translation(mid).with_rotation(turn).with_scale(Vec3::splat(size * FAR * 0.0115)), NotShadowCaster, NotShadowReceiver, ChildOf(root))).with_children(|c| {
            let many = save.home.ring(world);
            if many > 0 {
                c.spawn((Moves::Ring(Vec3::Y), Mesh3d(meshes.add(mesh(place::far_ring(&p, n, many)))), made(), Transform::IDENTITY, NotShadowCaster, NotShadowReceiver));
            }
        });
    }
}

/// Grass in tufts, thicker where he comes by. Laid out by nobody's dice but its own: it stops nobody
/// and two machines need not agree about a blade.
fn grass(commands: &mut Commands, root: Entity, planet: &CurrentPlanet, p: &Paints, cloth: &Cloth, meshes: &mut Assets<Mesh>, open: impl Fn(Vec3) -> bool) {
    const PATCHES: usize = 110;
    const TUFTS: usize = 19_000;
    let r = planet.radius;
    let patch = |i: usize| {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / PATCHES as f32;
        let s = (1.0 - y * y).sqrt();
        let a = i as f32 * 2.399_963;
        Vec3::new(a.cos() * s, y, a.sin() * s)
    };
    let mids: Vec<Vec3> = (0..PATCHES).map(patch).collect();
    let mut sod: Vec<MeshData> = (0..PATCHES).map(|_| MeshData::new()).collect();
    let greens = place::greens(p);
    let house = frame(planet, crate::door::stands(PlanetKind::Home), crate::door::front(PlanetKind::Home)).to_matrix().inverse();
    let mut d = Dice::new(77);
    for _ in 0..TUFTS {
        let at = d.dir();
        let (size, thick, turn) = (d.unit(), d.unit(), d.range(0.0, TAU));
        // (in drifts: a meadow is not a lawn, and a lawn is not a carpet)
        let drift = 0.5 + 0.5 * crate::scenery::kit::wobble(at * 9.0);
        if thick > 0.35 + 0.65 * drift || !open(at) {
            continue;
        }
        let q = house.transform_point3(at * r);
        if (place::LEFT - 0.15..place::RIGHT + 0.15).contains(&q.x) && (place::BACK - 0.2..0.10).contains(&q.z) {
            continue;
        }
        let near = mids.iter().enumerate().max_by(|a, b| a.1.dot(at).total_cmp(&b.1.dot(at))).map_or(0, |m| m.0);
        let tf = Transform::from_translation(planet.surface_point(at)).with_rotation(sphere::frame_quat(at, sphere::tangent_frame(at).0) * Quat::from_rotation_y(turn));
        let high = 0.11 + 0.16 * size * size + 0.13 * drift;
        place::tuft(&mut sod[near], &greens, tf, 5 + (size * 2.0) as usize, high, &mut d);
    }
    for (mid, m) in mids.into_iter().zip(sod) {
        // the foot of a blade stays where it is
        let gives = move |_: usize, q: Vec3| Vec2::new(0.16 * (q.length() - planet.surface(q.normalize_or(Vec3::Y))).clamp(0.0, 0.4), q.x + q.z * 0.7);
        let reach = 2.0 * (4.0 / PATCHES as f32).sqrt();
        commands.spawn((Mesh3d(meshes.add(breeze::mesh(m, gives))), MeshMaterial3d(cloth.grass.clone()), Transform::IDENTITY, Regional { mid, reach, tall: 0.4 }, NotShadowCaster, ChildOf(root)));
    }
}

fn moves(time: Res<Time>, planet: Option<Res<CurrentPlanet>>, state: Option<Res<State<crate::AppState>>>, mut q: Query<(&Moves, &mut Transform, Option<&mut PointLight>)>, mut t: Local<f32>) {
    // (behind the front page it stands whatever world everybody else thinks we are on)
    if planet.is_none_or(|p| p.kind != PlanetKind::Home) && state.is_none_or(|s| *s.get() != crate::AppState::MainMenu) {
        return;
    }
    let dt = time.delta_secs();
    *t += dt;
    let t = *t;
    for (m, mut tf, light) in &mut q {
        match *m {
            Moves::Swing => {
                tf.rotation *= Quat::from_rotation_x(swung(t) - swung(t - dt));
            }
            Moves::Gate => {
                let open = |t: f32| 1.18 + 0.05 * (t * 0.7).sin() + 0.02 * (t * 1.9).sin();
                tf.rotation *= Quat::from_rotation_y(-open(t) + if t <= dt { 0.0 } else { open(t - dt) });
            }
            Moves::Bee(n) => {
                let u = t * (0.55 + 0.07 * n as f32) + n as f32 * 2.1;
                let on = |u: f32| {
                    let far = 0.55 + 0.75 * (0.5 + 0.5 * (u * 0.37).sin()) + 0.2 * n as f32;
                    Vec3::new(far * (u * 1.1).cos() + 0.12 * (u * 5.3).sin(), 0.95 + 0.42 * (u * 0.83).sin() + 0.05 * (u * 9.0).sin(), 0.35 + far * (u * 1.1).sin() + 0.10 * (u * 4.1).cos())
                };
                *tf = Transform::from_translation(on(u)).looking_at(on(u + 0.05), Vec3::Y) * Transform::from_rotation(Quat::from_rotation_y(PI));
            }
            Moves::Cloud(axis, fast) => tf.rotate_around(Vec3::ZERO, Quat::from_axis_angle(axis, fast * dt)),
            Moves::Ring(axis) => tf.rotate_local(Quat::from_axis_angle(axis, 0.05 * dt)),
            Moves::Lamp => {
                if let Some(mut l) = light {
                    let on = crate::sets::lumens(1500.0, 1.0);
                    if (l.intensity - on).abs() > 1.0 {
                        l.intensity = on;
                    }
                }
            }
            Moves::Sash(_) => {}
        }
    }
}

fn swung(t: f32) -> f32 {
    0.075 * (t * 1.92).sin() * (0.6 + 0.4 * (t * 0.13).sin())
}

/// The lower half of the window goes up behind the other. (It sticks for a moment, half way.)
fn sashes(run: Option<Res<RunState>>, mut q: Query<(&Moves, &mut Transform)>) {
    let open = run.map_or(0.0, |r| if r.evening.act == Act::Walk { 0.0 } else { r.evening.open() });
    let open = 0.55 * smooth(0.0, 0.42, open) + 0.45 * smooth(0.55, 1.0, open);
    let half = place::HALF.y * 0.5;
    for (m, mut tf) in &mut q {
        if let Moves::Sash(up) = m {
            let y = if *up > 0.0 { -half + (half * 2.0 - 0.03) * open } else { half };
            let want = place::WINDOW.y + y;
            if (tf.translation.y - want).abs() > 1e-4 {
                tf.translation.y = want;
            }
        }
    }
}
